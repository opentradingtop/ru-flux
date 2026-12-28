//! Lo que se elige una vez: para todo el navegador y para cada sitio.
use crate::barra::BUSCADORES;
use crate::campo;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub struct Ajustes {
    pub buscador: usize,
    /** no pedir nada a los rastreadores */ pub rastreo: bool,
    /** sin galletas de los sitios que salen dentro de otro */ pub terceros: bool,
    /** qué se abre al pulsar la casa; vacío, la página de inicio */ pub inicio: String,
    /** al abrir, las pestañas de la última vez */ pub restaura: bool,
    pub historial: bool,
    /** la barra de los marcadores */ pub barra: bool,
    pub guiones: bool,
    /** al cerrar, borrar las galletas y los datos de los sitios */ pub limpia: bool,
}
impl Default for Ajustes { fn default() -> Ajustes { Ajustes { buscador: 0, rastreo: true, terceros: true, inicio: String::new(), restaura: false, historial: true, barra: true, guiones: true, limpia: false } } }
impl Ajustes {
    /// Cambia uno por su nombre. `false` si no existe o el valor no vale.
    pub fn pon(&mut self, k: &str, v: &str) -> bool {
        let si = v == "1";
        match k {
            "buscador" => match BUSCADORES.iter().position(|b| b.nombre == v) { Some(i) => self.buscador = i, None => return false },
            "inicio" => self.inicio = if v.len() <= 2000 { campo(v.trim()) } else { return false },
            _ if v != "0" && v != "1" => return false,
            "rastreo" => self.rastreo = si, "terceros" => self.terceros = si, "restaura" => self.restaura = si, "historial" => self.historial = si,
            "barra" => self.barra = si, "guiones" => self.guiones = si, "limpia" => self.limpia = si,
            _ => return false,
        }
        true
    }
    pub fn lee(t: &str) -> Ajustes { let mut a = Ajustes::default(); for l in t.lines() { if let Some((k, v)) = l.split_once('=') { a.pon(k, v); } } a }
    pub fn texto(&self) -> String {
        let mut o = format!("buscador={}\ninicio={}\n", BUSCADORES[self.buscador.min(BUSCADORES.len() - 1)].nombre, self.inicio);
        for (k, v) in [("rastreo", self.rastreo), ("terceros", self.terceros), ("restaura", self.restaura), ("historial", self.historial), ("barra", self.barra), ("guiones", self.guiones), ("limpia", self.limpia)] { o.push_str(&format!("{k}={}\n", v as u8)); }
        o
    }
}
/// Lo que se ha dicho de un sitio. `permisos`: bits 0-2 cámara, micrófono y avisos permitidos; 4-6, los mismos, que no.
#[derive(Clone, Debug, PartialEq)]
pub struct Sitio { pub host: String, pub zoom: i32, pub permisos: u32, /** con los rastreadores */ pub sin_escudo: bool, pub sin_guiones: bool }
impl Sitio { fn nada(&self) -> bool { self.zoom == 100 && self.permisos == 0 && !self.sin_escudo && !self.sin_guiones } }
#[derive(Default)]
pub struct Sitios { pub v: Vec<Sitio> }
impl Sitios {
    pub fn de(&self, h: &str) -> Sitio { self.v.iter().find(|s| s.host == h).cloned().unwrap_or(Sitio { host: h.to_string(), zoom: 100, permisos: 0, sin_escudo: false, sin_guiones: false }) }
    pub fn cambia(&mut self, h: &str, f: impl FnOnce(&mut Sitio)) {
        let mut s = self.de(h);
        f(&mut s);
        self.v.retain(|x| x.host != h);
        if !s.nada() { self.v.push(s); }
    }
    pub fn lee(t: &str) -> Sitios { Sitios { v: t.lines().filter_map(|l| { let mut c = l.split('\t'); Some(Sitio { host: c.next().filter(|h| !h.is_empty())?.to_string(), zoom: c.next()?.parse::<i32>().ok()?.clamp(30, 300), permisos: c.next()?.parse::<u32>().ok()? & 0x77, sin_escudo: c.next()? == "1", sin_guiones: c.next()? == "1" }) }).collect() } }
    pub fn texto(&self) -> String { self.v.iter().map(|s| format!("{}\t{}\t{}\t{}\t{}\n", s.host, s.zoom, s.permisos, s.sin_escudo as u8, s.sin_guiones as u8)).collect() }
}
/// Los pasos del zoom.
pub const ZOOM: [i32; 13] = [30, 50, 67, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];
pub fn otro_zoom(z: i32, mas: bool) -> i32 { if mas { ZOOM.iter().copied().find(|&x| x > z).unwrap_or(300) } else { ZOOM.iter().rev().copied().find(|&x| x < z).unwrap_or(30) } }
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test] fn ajustes() {
        let mut a = Ajustes::default();
        assert!(a.pon("buscador", "Mojeek") && a.pon("limpia", "1") && a.pon("inicio", " https://a.es/\n") && !a.pon("buscador", "Nada") && !a.pon("limpia", "si") && !a.pon("x", "1"));
        assert_eq!(Ajustes::lee(&a.texto()), a);
        assert_eq!(Ajustes::lee("rastreo=quizás\nbasura\nx=1"), Ajustes::default());
    }
    #[test] fn sitios() {
        let mut s = Sitios::default();
        s.cambia("a.es", |x| x.zoom = 125);
        s.cambia("b.es", |x| { x.permisos = 0x21; x.sin_escudo = true; });
        assert_eq!(Sitios::lee(&s.texto()).v, s.v);
        s.cambia("a.es", |x| x.zoom = 100);
        assert_eq!((s.v.len(), s.de("a.es").zoom, s.de("b.es").sin_escudo), (1, 100, true));
        assert!(Sitios::lee("a.es\tx\t1\t1\t1\n\t100\t0\t0\t0\nb").v.is_empty());
        assert_eq!((otro_zoom(100, true), otro_zoom(100, false), otro_zoom(300, true), otro_zoom(30, false)), (110, 90, 300, 30));
    }
}
