//! La lista de lo que va a sonar: en orden o al azar, repitiendo o no; se guarda como M3U, que la entienden todos los reproductores.
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub struct Entrada { pub ruta: String, pub nombre: String, pub ms: u64, id: u32 }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Repite { #[default] No, Todo, Una }
#[derive(Default)]
pub struct Lista { pub v: Vec<Entrada>, pub actual: Option<usize>, pub azar: bool, pub repite: Repite, oidas: Vec<u32>, cuenta: u32 }
impl Lista {
    pub fn mete(&mut self, ruta: &str, nombre: &str, ms: u64) -> usize {
        self.cuenta += 1;
        self.v.push(Entrada { ruta: ruta.into(), nombre: nombre.into(), ms, id: self.cuenta });
        self.v.len() - 1
    }
    pub fn vacia(&mut self) { self.v.clear(); self.oidas.clear(); self.actual = None; }
    /// Empieza a sonar esa.
    pub fn pon(&mut self, i: usize) {
        let Some(e) = self.v.get(i) else { return };
        self.actual = Some(i);
        if self.oidas.last() != Some(&e.id) { self.oidas.push(e.id); }
        if self.oidas.len() > 5000 { self.oidas.drain(..1000); }
    }
    /// La que viene detrás. `sola`: ha acabado la anterior, y no es que alguien haya pulsado el botón.
    pub fn siguiente(&mut self, sola: bool, azar: u32) -> Option<usize> {
        if self.v.is_empty() { return None; }
        if sola && self.repite == Repite::Una && let Some(i) = self.actual { return Some(i); }
        if self.azar {
            let mut faltan: Vec<usize> = (0..self.v.len()).filter(|&i| !self.oidas.contains(&self.v[i].id)).collect();
            if faltan.is_empty() {
                if sola && self.repite == Repite::No { return None; }
                self.oidas.clear();
                faltan = (0..self.v.len()).filter(|&i| Some(i) != self.actual || self.v.len() == 1).collect(); // que no repita la que acaba de sonar
            }
            return Some(faltan[azar as usize % faltan.len()]);
        }
        let i = self.actual.map_or(0, |i| i + 1);
        if i < self.v.len() { Some(i) } else if self.repite == Repite::Todo || !sola { Some(0) } else { None }
    }
    pub fn anterior(&mut self) -> Option<usize> {
        if self.azar {
            self.oidas.pop();
            while let Some(id) = self.oidas.pop() { if let Some(i) = self.v.iter().position(|e| e.id == id) { return Some(i); } }
            return self.actual;
        }
        match self.actual { Some(0) | None => if self.v.is_empty() { None } else if self.repite == Repite::Todo { Some(self.v.len() - 1) } else { Some(0) }, Some(i) => Some(i - 1) }
    }
    pub fn quita(&mut self, i: usize) {
        if i >= self.v.len() { return; }
        self.v.remove(i);
        self.actual = match self.actual { Some(a) if a > i => Some(a - 1), Some(a) if a == i => if i > 0 { Some(i - 1) } else { None }, a => a };
    }
    /// Lleva la entrada `i` al sitio `j`.
    pub fn mueve(&mut self, i: usize, j: usize) {
        if i >= self.v.len() || j >= self.v.len() { return; }
        let id = self.actual.map(|a| self.v[a].id);
        let e = self.v.remove(i);
        self.v.insert(j, e);
        self.actual = id.and_then(|id| self.v.iter().position(|e| e.id == id));
    }
    pub fn ms(&self) -> u64 { self.v.iter().map(|e| e.ms).sum() }
    pub fn m3u(&self) -> String {
        let mut o = String::from("#EXTM3U\n");
        for e in &self.v { o.push_str(&format!("#EXTINF:{},{}\n{}\n", e.ms.div_ceil(1000), e.nombre.replace(['\n', '\r'], " "), e.ruta)); }
        o
    }
    /// Añade lo que haya en un M3U que está en `carpeta` (las rutas pueden ir desde ella).
    pub fn mete_m3u(&mut self, t: &str, carpeta: &str) -> usize {
        let (mut n, mut dicho) = (0, None);
        for l in t.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some(x) = l.strip_prefix("#EXTINF:") {
                dicho = x.split_once(',').map(|(s, n)| (s.split_whitespace().next().and_then(|s| s.parse::<i64>().ok()).unwrap_or(0).max(0) as u64 * 1000, n.trim().to_string()));
            } else if !l.starts_with('#') {
                let l = l.replace('\\', "/");
                let mut r = if l.starts_with('/') { l } else { format!("{carpeta}/{l}") };
                while let Some(i) = r.find("/../") { let a = r[..i].rfind('/').unwrap_or(0); r.replace_range(a..i + 3, ""); }
                let r = r.replace("/./", "/");
                let (ms, nombre) = dicho.take().unwrap_or((0, String::new()));
                let nombre = if nombre.is_empty() { let e = crate::etiquetas::del_nombre(&r); if e.artista.is_empty() { e.titulo } else { format!("{} - {}", e.artista, e.titulo) } } else { nombre };
                self.mete(&r, &nombre, ms);
                n += 1;
            }
        }
        n
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn lista(n: usize) -> Lista { let mut l = Lista::default(); for i in 0..n { l.mete(&format!("/m/{i}.mp3"), &format!("T{i}"), 1000); } l }
    #[test]
    fn en_orden_y_repitiendo() {
        let mut l = lista(3);
        assert_eq!(l.siguiente(true, 0), Some(0));
        l.pon(2);
        assert_eq!((l.siguiente(true, 0), l.siguiente(false, 0), l.anterior()), (None, Some(0), Some(1)));
        l.repite = Repite::Todo;
        assert_eq!(l.siguiente(true, 0), Some(0));
        l.repite = Repite::Una;
        assert_eq!((l.siguiente(true, 0), l.siguiente(false, 0)), (Some(2), Some(0)));
        l.pon(0);
        l.repite = Repite::No;
        assert_eq!(l.anterior(), Some(0));
        assert_eq!(Lista::default().siguiente(false, 3), None);
    }
    #[test]
    fn al_azar_no_repite_hasta_acabar() {
        let mut l = lista(20);
        l.azar = true;
        let mut s = 12345u32;
        let mut oidas = Vec::new();
        while let Some(i) = l.siguiente(true, s) { l.pon(i); oidas.push(i); s = s.wrapping_mul(1103515245).wrapping_add(12345); assert!(oidas.len() <= 20); }
        let mut o = oidas.clone();
        o.sort_unstable();
        assert_eq!(o, (0..20).collect::<Vec<_>>());
        assert_eq!(l.anterior(), Some(oidas[18])); // y hacia atrás, por donde ha venido
        l.repite = Repite::Todo;
        l.pon(oidas[19]);
        l.oidas = l.v.iter().map(|e| e.id).collect();
        for s in 0..50 { let mut m = lista(2); m.azar = true; m.repite = Repite::Todo; m.pon(0); m.pon(1); assert_eq!(m.siguiente(true, s), Some(0)); }
    }
    #[test]
    fn mover_quitar_y_guardar() {
        let mut l = lista(4);
        l.pon(1);
        l.mueve(1, 3);
        assert_eq!((l.actual, l.v[3].nombre.as_str()), (Some(3), "T1"));
        l.quita(0);
        assert_eq!((l.actual, l.v.len(), l.ms()), (Some(2), 3, 3000));
        l.quita(2);
        assert_eq!(l.actual, Some(1));
        let t = l.m3u();
        let mut m = Lista::default();
        assert_eq!(m.mete_m3u(&t, "/x"), 2);
        assert_eq!(m.v.iter().map(|e| (&e.ruta, &e.nombre, e.ms)).collect::<Vec<_>>(), l.v.iter().map(|e| (&e.ruta, &e.nombre, e.ms)).collect::<Vec<_>>());
        m.vacia();
        assert_eq!(m.mete_m3u("\u{feff}#EXTM3U\r\n..\\Otros\\Eva - Luz.mp3\r\n./a.mp3\n", "/usb/Listas"), 2);
        assert_eq!((m.v[0].ruta.as_str(), m.v[0].nombre.as_str(), m.v[1].ruta.as_str()), ("/usb/Otros/Eva - Luz.mp3", "Eva - Luz", "/usb/Listas/a.mp3"));
    }
}
