//! Las pestañas que había abiertas, para volver a ellas: una línea por pestaña (`*` en la que se veía), con su dirección y su título.
use crate::campo;
use crate::direccion::parte;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Guardada { pub url: String, pub titulo: String, pub fija: bool }
pub fn texto(v: &[Guardada], activa: usize) -> String { v.iter().enumerate().map(|(i, g)| format!("{}{}\t{}\t{}\n", if i == activa { "*" } else { "-" }, if g.fija { "f" } else { "" }, campo(&g.url), campo(&g.titulo))).collect() }
pub fn lee(t: &str) -> (Vec<Guardada>, usize) {
    let (mut v, mut a) = (Vec::new(), 0);
    for l in t.lines().take(200) {
        let mut c = l.split('\t');
        let (Some(m), Some(u)) = (c.next(), c.next()) else { continue };
        if parte(u).is_none() && !u.starts_with("flamboyan:") { continue; }
        if m.starts_with('*') { a = v.len(); }
        v.push(Guardada { url: u.to_string(), titulo: c.next().unwrap_or("").to_string(), fija: m.ends_with('f') });
    }
    (v, a)
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test] fn ida_y_vuelta() {
        let v = [Guardada { url: "https://a.es/".into(), titulo: "A\tb".into(), fija: true }, Guardada { url: "flamboyan:inicio".into(), ..Default::default() }];
        let (w, a) = lee(&texto(&v, 1));
        assert_eq!((w.len(), a, w[0].titulo.as_str(), w[0].fija, w[1].fija), (2, 1, "A b", true, false));
        assert_eq!(lee("basura\n*\tjavascript:1\n"), (Vec::new(), 0));
    }
}
