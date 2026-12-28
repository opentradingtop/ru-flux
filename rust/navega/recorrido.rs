//! Por dónde ha pasado una pestaña: atrás y adelante. Una página puede apuntar varias direcciones sin volver a cargarse (`history.pushState`, `#algo`):
//! esas comparten documento, y entre ellas no se carga nada, se le dice a la página que cambie.
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub struct Paso { pub url: String, pub titulo: String, /** qué documento, de los que ha abierto la pestaña */ pub doc: u32, /** su número dentro del documento */ pub k: u32, /** dónde se quedó */ pub y: i32 }
#[derive(Clone, Default, Debug)]
pub struct Recorrido { pub v: Vec<Paso>, pub i: usize }
#[derive(Debug, PartialEq)]
pub enum Salto { /** el documento sigue vivo: que vaya a esa */ Dentro { k: u32, url: String }, /** hay que cargarla otra vez */ Carga { url: String, y: i32 } }
impl Recorrido {
    pub fn aqui(&self) -> Option<&Paso> { self.v.get(self.i) }
    pub fn aqui_mut(&mut self) -> Option<&mut Paso> { self.v.get_mut(self.i) }
    pub fn hay_atras(&self) -> bool { self.i > 0 }
    pub fn hay_adelante(&self) -> bool { self.i + 1 < self.v.len() }
    /// Un documento nuevo.
    pub fn carga(&mut self, url: &str, doc: u32, reemplaza: bool) {
        let p = Paso { url: url.to_string(), titulo: String::new(), doc, k: 0, y: 0 };
        if reemplaza && !self.v.is_empty() { self.v[self.i] = p; return; }
        if !self.v.is_empty() { self.v.truncate(self.i + 1); }
        self.v.push(p);
        if self.v.len() > 60 { self.v.remove(0); }
        self.i = self.v.len() - 1;
    }
    /// El documento de ahora apunta una dirección más.
    pub fn pon(&mut self, k: u32, url: &str) {
        let Some(a) = self.aqui() else { return };
        let (doc, titulo) = (a.doc, a.titulo.clone());
        self.v.truncate(self.i + 1);
        self.v.push(Paso { url: url.to_string(), titulo, doc, k, y: 0 });
        if self.v.len() > 60 { self.v.remove(0); }
        self.i = self.v.len() - 1;
    }
    /// Se mueve `n` pasos (negativo, atrás). `None` si no hay tantos.
    pub fn salta(&mut self, n: i32) -> Option<Salto> {
        let j = usize::try_from(self.i as i64 + n as i64).ok().filter(|&j| j < self.v.len() && j != self.i)?;
        let viejo = self.v[self.i].doc;
        self.i = j;
        let p = &self.v[j];
        Some(if p.doc == viejo { Salto::Dentro { k: p.k, url: p.url.clone() } } else { Salto::Carga { url: p.url.clone(), y: p.y } })
    }
    /// Se ha vuelto a cargar la de ahora: es otro documento.
    pub fn renueva(&mut self, doc: u32) { if let Some(p) = self.aqui_mut() { p.doc = doc; p.k = 0; } }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test] fn paseo() {
        let mut r = Recorrido::default();
        assert!(r.salta(-1).is_none());
        r.carga("a", 1, false);
        r.pon(1, "a#x");
        r.pon(2, "a#y");
        r.carga("b", 2, false);
        assert_eq!(r.salta(-1), Some(Salto::Carga { url: "a#y".into(), y: 0 }));
        r.renueva(3);
        assert_eq!(r.salta(-1), Some(Salto::Carga { url: "a#x".into(), y: 0 }), "el documento 1 ya no vive");
        r.renueva(4);
        assert!(r.hay_atras() && r.hay_adelante());
        r.pon(1, "a#z");
        assert_eq!((r.v.len(), r.hay_adelante()), (3, false));
        assert_eq!(r.salta(-1), Some(Salto::Dentro { k: 0, url: "a#x".into() }));
        assert_eq!(r.salta(5), None);
        r.carga("c", 5, true);
        assert_eq!((r.aqui().unwrap().url.as_str(), r.v.len()), ("c", 3));
    }
    #[test] fn tope() { let mut r = Recorrido::default(); for i in 0..200 { r.carga("a", i, false); r.pon(1, "a#"); } assert_eq!((r.v.len(), r.i), (60, 59)); }
}
