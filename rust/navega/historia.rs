//! El historial: por dónde se ha ido, cuántas veces y cuándo. La barra ofrece primero lo que más se usa últimamente.
use crate::direccion::parte;
use crate::{campo, llano};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

const TOPE: usize = 4000;
#[derive(Clone, Debug, PartialEq)]
pub struct Visita { pub url: String, pub titulo: String, pub veces: u32, /** segundos desde 1970 */ pub ultima: u64, /** las que se escribieron en la barra */ pub tecleada: u32 }
#[derive(Default)]
pub struct Historia { pub v: Vec<Visita>, pub cambiada: bool }
/// Sin lo de detrás de la almohadilla: es la misma página.
fn misma(u: &str) -> &str { u.split('#').next().unwrap_or(u) }
impl Historia {
    /// Una línea por página: dirección, título, veces, última y tecleadas.
    pub fn lee(t: &str) -> Historia {
        let v = t.lines().filter_map(|l| { let mut c = l.split('\t'); Some(Visita { url: c.next()?.to_string(), titulo: c.next()?.to_string(), veces: c.next()?.parse().ok()?, ultima: c.next()?.parse().ok()?, tecleada: c.next()?.parse().ok()? }) }).filter(|v| parte(&v.url).is_some()).take(TOPE).collect();
        Historia { v, cambiada: false }
    }
    pub fn texto(&self) -> String { self.v.iter().map(|v| format!("{}\t{}\t{}\t{}\t{}\n", campo(&v.url), campo(&v.titulo), v.veces, v.ultima, v.tecleada)).collect() }
    pub fn apunta(&mut self, url: &str, ahora: u64, tecleada: bool) {
        let u = misma(url);
        if parte(u).is_none() || u.len() > 2000 { return; }
        self.cambiada = true;
        let mut x = match self.v.iter().position(|v| v.url == u) { Some(i) => self.v.remove(i), None => Visita { url: u.to_string(), titulo: String::new(), veces: 0, ultima: 0, tecleada: 0 } };
        x.veces = x.veces.saturating_add(1);
        x.ultima = ahora;
        x.tecleada += tecleada as u32;
        self.v.insert(0, x);
        self.v.truncate(TOPE);
    }
    pub fn titula(&mut self, url: &str, titulo: &str) {
        if let Some(v) = self.v.iter_mut().find(|v| v.url == misma(url)) && v.titulo != titulo { v.titulo = titulo.to_string(); self.cambiada = true; }
    }
    pub fn olvida(&mut self, url: &str) { let n = self.v.len(); self.v.retain(|v| v.url != url); self.cambiada |= n != self.v.len(); }
    pub fn olvida_desde(&mut self, desde: u64) { let n = self.v.len(); self.v.retain(|v| v.ultima < desde); self.cambiada |= n != self.v.len(); }
    /// Lo que más se usa: cuentan las veces, y más si fue hace poco o si se escribió.
    fn puntos(v: &Visita, ahora: u64) -> u64 {
        let dias = ahora.saturating_sub(v.ultima) / 86400;
        let k = match dias { 0..4 => 100, 4..14 => 70, 14..31 => 50, 31..90 => 30, _ => 10 };
        (v.veces.min(200) as u64 + v.tecleada.min(100) as u64 * 3) * k
    }
    /// Las que casan con lo escrito: todas sus palabras, en la dirección o en el título, sin mirar acentos.
    pub fn busca(&self, t: &str, ahora: u64, tope: usize) -> Vec<&Visita> {
        let t = llano(t);
        let p: Vec<&str> = t.split_whitespace().collect();
        if p.is_empty() { return Vec::new(); }
        let mut o: Vec<(u64, &Visita)> = self.v.iter().filter_map(|v| {
            let u = llano(&v.url);
            let u = u.split_once("://").map_or(u.as_str(), |x| x.1);
            let u = u.strip_prefix("www.").unwrap_or(u);
            let ti = llano(&v.titulo);
            if !p.iter().all(|p| u.contains(p) || ti.contains(p)) { return None; }
            let k = if u.starts_with(p[0]) { 20 } else if u.contains(&format!(".{}", p[0])) || ti.starts_with(p[0]) { 4 } else { 1 };
            Some((Self::puntos(v, ahora) * k, v))
        }).collect();
        o.sort_by_key(|x| core::cmp::Reverse(x.0));
        o.into_iter().take(tope).map(|x| x.1).collect()
    }
    /// Los sitios más visitados, uno por sitio, con la página de cada uno que más se abre.
    pub fn mejores(&self, ahora: u64, tope: usize) -> Vec<&Visita> {
        let mut v: Vec<&Visita> = self.v.iter().collect();
        v.sort_by_key(|v| core::cmp::Reverse(Self::puntos(v, ahora)));
        let (mut o, mut hay): (Vec<&Visita>, Vec<String>) = (Vec::new(), Vec::new());
        for x in v {
            let Some(d) = parte(&x.url) else { continue };
            if hay.contains(&d.host) { continue; }
            hay.push(d.host);
            o.push(x);
            if o.len() == tope { break; }
        }
        o
    }
    /// Para acabar lo que se escribe: la dirección que más se usa de las que empiezan así (`wik` → `wikipedia.org/`).
    pub fn completa(&self, t: &str, ahora: u64) -> Option<String> {
        if t.len() < 2 || t.contains([' ', '/']) { return None; }
        let t = t.to_lowercase();
        self.v.iter().filter_map(|v| { let d = parte(&v.url)?; let h = d.host.strip_prefix("www.").unwrap_or(&d.host).to_string(); (h.starts_with(&t) && d.puerto == if d.segura { 443 } else { 80 }).then(|| (Self::puntos(v, ahora), h)) }).max_by_key(|x| x.0).map(|x| x.1)
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    const D: u64 = 86400;
    fn h() -> Historia {
        let mut h = Historia::default();
        for (u, n, t) in [("https://www.ejemplo.es/", 5, 100 * D), ("https://es.wikipedia.org/wiki/Gato", 1, 100 * D), ("https://ejemplo.es/otra?x=1", 1, 50 * D), ("https://wiki.casa.es/", 9, 2 * D)] { for _ in 0..n { h.apunta(u, t, false); } }
        h.titula("https://es.wikipedia.org/wiki/Gato", "Gato: la enciclopedia");
        h
    }
    #[test] fn ida_y_vuelta() { let a = h(); let b = Historia::lee(&a.texto()); assert_eq!(a.v, b.v); assert!(Historia::lee("x\ny\tz\n\thttp\t1").v.is_empty()); }
    #[test] fn cuenta() { let mut h = h(); let n = h.v.len(); h.apunta("https://www.ejemplo.es/#abajo", 101 * D, true); assert_eq!((h.v.len(), h.v[0].veces, h.v[0].tecleada), (n, 6, 1)); h.apunta("flamboyan:inicio", 1, true); h.apunta("javascript:1", 1, true); assert_eq!(h.v.len(), n); }
    #[test] fn buscar() {
        let h = h();
        assert_eq!(h.busca("ENCICLOPEDIA gato", 101 * D, 5).len(), 1);
        assert_eq!(h.busca("ejemplo", 101 * D, 5)[0].url, "https://www.ejemplo.es/");
        assert_eq!(h.busca("wiki", 101 * D, 5).len(), 2);
        assert!(h.busca(" ", 0, 5).is_empty() && h.busca("nada", 0, 5).is_empty());
        assert_eq!(h.completa("ej", 101 * D).as_deref(), Some("ejemplo.es"));
        assert_eq!(h.completa("e", 101 * D), None);
        assert_eq!(h.mejores(101 * D, 2).len(), 2);
    }
    #[test] fn olvidar() { let mut h = h(); h.olvida_desde(60 * D); assert_eq!(h.v.len(), 2); h.olvida("https://wiki.casa.es/"); assert_eq!(h.v.len(), 1); }
    #[test] fn tope() { let mut h = Historia::default(); for i in 0..TOPE + 50 { h.apunta(&format!("https://a.es/{i}"), i as u64, false); } assert_eq!(h.v.len(), TOPE); assert_eq!(h.v[0].url, format!("https://a.es/{}", TOPE + 49)); }
}
