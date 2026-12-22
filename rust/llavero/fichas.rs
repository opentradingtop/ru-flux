//! Las fichas del llavero, y cómo se buscan, se juntan y se repasan.
use crate::claves::fuerza;
use crate::llano::llano;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Ficha { pub nombre: String, pub web: String, pub usuario: String, pub clave: String, pub notas: String, pub creada: u64, pub cambiada: u64, pub favorita: bool, /** las claves que tuvo antes, de la más nueva a la más vieja */ pub antes: Vec<(u64, String)> }
fn mete(o: &mut String, s: &str) { for c in s.chars() { match c { '\\' => o.push_str("\\\\"), '\t' => o.push_str("\\t"), '\n' => o.push_str("\\n"), '\r' => {} c => o.push(c) } } o.push('\t'); }
fn saca(s: &str) -> String {
    let (mut o, mut i) = (String::with_capacity(s.len()), s.chars());
    while let Some(c) = i.next() { o.push(if c == '\\' { match i.next() { Some('t') => '\t', Some('n') => '\n', Some(c) => c, None => break } } else { c }); }
    o
}
/// El sitio de una dirección: «https://www.ejemplo.com/entrar» → «ejemplo.com».
pub fn sitio(web: &str) -> String {
    let s = web.trim();
    let s = s.split_once("://").map_or(s, |x| x.1);
    let s = s.split(['/', '?', '#']).next().unwrap_or("");
    let s = s.rsplit_once('@').map_or(s, |x| x.1).to_lowercase();
    let s = s.strip_suffix(":443").or(s.strip_suffix(":80")).unwrap_or(&s);
    s.strip_prefix("www.").unwrap_or(s).into()
}
impl Ficha {
    pub fn linea(&self, o: &mut String) {
        for s in [&self.nombre, &self.web, &self.usuario, &self.clave, &self.notas] { mete(o, s); }
        for n in [self.creada, self.cambiada, self.favorita as u64] { mete(o, &alloc::format!("{n}")); }
        for (t, c) in &self.antes { mete(o, &alloc::format!("{t}")); mete(o, c); }
        o.push('\n');
    }
    pub fn de_linea(l: &str) -> Option<Ficha> {
        let mut c = l.split('\t');
        let mut s = || c.next().map(saca);
        let mut f = Ficha { nombre: s()?, web: s()?, usuario: s()?, clave: s()?, notas: s()?, creada: s()?.parse().ok()?, cambiada: s()?.parse().ok()?, favorita: s()? == "1", antes: Vec::new() };
        while let (Some(t), Some(c)) = (s(), s()) { f.antes.push((t.parse().ok()?, c)); }
        Some(f)
    }
    pub fn titulo(&self) -> String { if !self.nombre.trim().is_empty() { self.nombre.trim().into() } else if !self.web.is_empty() { sitio(&self.web) } else { self.usuario.clone() } }
    /// Cambia la clave y guarda la que había (las cinco últimas).
    pub fn pon_clave(&mut self, c: &str, ahora: u64) {
        if self.clave == c { return; }
        if !self.clave.is_empty() { self.antes.insert(0, (self.cambiada, core::mem::take(&mut self.clave))); self.antes.truncate(5); }
        (self.clave, self.cambiada) = (c.into(), ahora);
    }
}
/// Las que tienen todas las palabras, por nombre y con las favoritas delante.
pub fn busca(f: &[Ficha], q: &str) -> Vec<usize> {
    let q = llano(q);
    let q: Vec<&str> = q.split_whitespace().collect();
    let mut o: Vec<(bool, String, usize)> = f.iter().enumerate().filter(|(_, f)| { let t = llano(&[&f.nombre, &f.web, &f.usuario, &f.notas].map(String::as_str).join(" ")); q.iter().all(|w| t.contains(w)) }).map(|(i, f)| (!f.favorita, llano(&f.titulo()), i)).collect();
    o.sort();
    o.into_iter().map(|x| x.2).collect()
}
/// Junta las que vienen de fuera. Devuelve (nuevas, con la clave cambiada, que ya estaban).
pub fn junta(f: &mut Vec<Ficha>, nuevas: Vec<Ficha>, ahora: u64) -> (usize, usize, usize) {
    let mut n = (0, 0, 0);
    for x in nuevas {
        let igual = |y: &&mut Ficha| y.usuario == x.usuario && if x.web.is_empty() { y.web.is_empty() && y.nombre == x.nombre } else { sitio(&y.web) == sitio(&x.web) };
        match f.iter_mut().find(igual) {
            Some(y) if y.clave == x.clave => n.2 += 1,
            // manda la que se cambió más tarde
            Some(y) if x.cambiada != 0 && x.cambiada < y.cambiada => { if !y.antes.iter().any(|a| a.1 == x.clave) { y.antes.push((x.cambiada, x.clave)); y.antes.truncate(5); } n.2 += 1; }
            Some(y) => { y.pon_clave(&x.clave, if x.cambiada != 0 { x.cambiada } else { ahora }); n.1 += 1; }
            None => { f.push(Ficha { creada: if x.creada != 0 { x.creada } else { ahora }, cambiada: if x.cambiada != 0 { x.cambiada } else { ahora }, ..x }); n.0 += 1; }
        }
    }
    n
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Aviso { Repetida, Debil, Vieja }
/// Las claves que convendría cambiar: las que valen para más de un sitio, las fáciles de adivinar y las de hace más de dos años.
pub fn repasa(f: &[Ficha], ahora: u64) -> Vec<(usize, Aviso)> {
    let mut o = Vec::new();
    for (i, x) in f.iter().enumerate().filter(|(_, x)| !x.clave.is_empty()) {
        if f.iter().enumerate().any(|(j, y)| j != i && y.clave == x.clave && (sitio(&y.web) != sitio(&x.web) || x.web.is_empty())) { o.push((i, Aviso::Repetida)); }
        else if fuerza(&x.clave) < 45 { o.push((i, Aviso::Debil)); }
        else if ahora > x.cambiada + 2 * 365 * 86400 { o.push((i, Aviso::Vieja)); }
    }
    o.sort_by_key(|x| x.1);
    o
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    pub fn f(web: &str, u: &str, c: &str, t: u64) -> Ficha { Ficha { web: web.into(), usuario: u.into(), clave: c.into(), cambiada: t, creada: t, ..Ficha::default() } }
    #[test]
    fn van_y_vuelven() {
        let x = Ficha { nombre: "Banco\tdel\\Norte".into(), web: "https://b.es".into(), usuario: "ñandú".into(), clave: "a\\n\t\"".into(), notas: "una\ny otra\n".into(), creada: 5, cambiada: 9, favorita: true, antes: alloc::vec![(3, "vie\tja".into()), (1, String::new())] };
        let mut o = String::new();
        x.linea(&mut o);
        assert_eq!(o.matches('\n').count(), 1);
        assert_eq!(Ficha::de_linea(o.trim_end_matches('\n')), Some(x));
        assert_eq!(Ficha::de_linea("solo\tdos"), None);
        assert_eq!(["https://www.Ejemplo.com/entrar?a=1", "ejemplo.com:443", "http://yo@ejemplo.com#x"].map(sitio), ["ejemplo.com"; 3]);
    }
    #[test]
    fn juntar_no_repite_ni_pierde() {
        let mut v = alloc::vec![f("https://a.com/x", "yo", "uno", 100)];
        assert_eq!(junta(&mut v, alloc::vec![f("http://www.a.com", "yo", "uno", 0), f("a.com", "otro", "dos", 0), f("a.com", "yo", "tres", 0), f("a.com", "yo", "vieja", 50)], 200), (1, 1, 2));
        assert_eq!((v.len(), v[0].clave.as_str(), v[0].cambiada), (2, "tres", 200));
        assert_eq!(v[0].antes, [(100, "uno".into()), (50, "vieja".into())]);
        for i in 0..9 { v[0].pon_clave(&alloc::format!("{i}"), 300 + i); }
        assert_eq!((v[0].antes.len(), v[0].antes[0].1.as_str()), (5, "7"));
    }
    #[test]
    fn se_buscan_y_se_repasan() {
        let mut v = alloc::vec![f("zeta.com", "ana", "Tr3nHx!9kQz2Lm", 1_000_000_000), f("alfa.com", "ana", "1234", 1_000_000_000), f("beta.com", "Ánge", "1234", 1_000_000_000), f("uno.com", "x", "abc123", 1_000_000_000)];
        v[0].favorita = true;
        assert_eq!(busca(&v, ""), [0, 1, 2, 3]);
        assert_eq!(busca(&v, "ANGE com"), [2]);
        assert_eq!(repasa(&v, 1_000_000_100), [(1, Aviso::Repetida), (2, Aviso::Repetida), (3, Aviso::Debil)]);
        assert_eq!(repasa(&v[..1], 1_100_000_000), [(0, Aviso::Vieja)]);
    }
}
