//! Los contactos: buscar, ordenar y juntar los que llegan de fuera con los que ya están, sin perder nada.
use crate::llano::llano;
use crate::telefono::mismo;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tipo { #[default] Movil, Casa, Trabajo, Fax, Otro }
/// Un cumpleaños; el año, 0 si no se sabe.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fecha { pub ano: u32, pub mes: u32, pub dia: u32 }
impl Fecha {
    /// «4/5/1990», «4-5», «1990-05-04».
    pub fn lee(s: &str) -> Option<Fecha> {
        let v: Vec<u32> = s.trim().trim_start_matches('-').split(['/', '-', '.', ' ']).filter(|x| !x.is_empty()).map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let (ano, mes, dia) = match v[..] { [a, m, d] if a > 31 => (a, m, d), [d, m, a] => (if a < 100 { if a > 30 { 1900 + a } else { 2000 + a } } else { a }, m, d), [d, m] => (0, m, d), _ => return None };
        ((1..=12).contains(&mes) && (1..=31).contains(&dia) && (ano == 0 || (1850..2200).contains(&ano))).then_some(Fecha { ano, mes, dia })
    }
    pub fn escribe(self) -> String { if self.ano == 0 { format!("{:02}/{:02}", self.dia, self.mes) } else { format!("{:02}/{:02}/{}", self.dia, self.mes, self.ano) } }
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Contacto {
    pub nombre: String, pub telefonos: Vec<(Tipo, String)>, pub correos: Vec<String>, pub empresa: String, pub direccion: String, pub cumple: Option<Fecha>, pub notas: String,
    /// el equipo de la Red local que usa (su identificador)
    pub red: String,
    pub favorito: bool,
    pub foto: Vec<u8>,
    /// como venían partidos el nombre y la dirección en la tarjeta, para devolverlos igual mientras no se cambien
    pub partido: String, pub senas: String,
    pub uid: String,
    /// las líneas de la tarjeta que no se entienden
    pub otras: Vec<String>,
}
impl Contacto {
    pub fn pon_nombre(&mut self, s: &str) { if self.nombre != s { self.nombre = s.into(); self.partido.clear(); } }
    pub fn pon_direccion(&mut self, s: &str) { if self.direccion != s { self.direccion = s.into(); self.senas.clear(); } }
    /// «AG»: las letras de su redondel.
    pub fn iniciales(&self) -> String {
        let mut p = self.nombre.split_whitespace().filter_map(|p| p.chars().find(|c| c.is_alphanumeric()));
        [p.next(), p.next()].into_iter().flatten().flat_map(char::to_uppercase).collect()
    }
}
/// Por nombre, los favoritos delante. Da la posición de cada uno.
pub fn busca(v: &[Contacto], que: &str) -> Vec<usize> {
    let q = llano(que);
    let q: Vec<&str> = q.split_whitespace().collect();
    let cifras = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let num = cifras(que);
    let es_num = num.len() >= 3 && !que.chars().any(char::is_alphabetic);
    let mut o: Vec<(bool, String, usize)> = v.iter().enumerate().filter(|(_, c)| {
        if es_num && c.telefonos.iter().any(|t| cifras(&t.1).contains(&num)) { return true; }
        let t = llano(&format!("{} {} {} {} {}", c.nombre, c.empresa, c.correos.join(" "), c.direccion, c.notas));
        q.iter().all(|q| t.contains(q))
    }).map(|(i, c)| (!c.favorito, llano(&c.nombre), i)).collect();
    o.sort();
    o.into_iter().map(|x| x.2).collect()
}
/// ¿Es la misma persona? El mismo nombre; o el mismo teléfono o correo y alguna palabra del nombre en común (en una casa todos comparten el fijo).
fn el_mismo(a: &Contacto, b: &Contacto, pais: &str) -> bool {
    if !a.uid.is_empty() && a.uid == b.uid { return true; }
    let (x, y) = (llano(&a.nombre), llano(&b.nombre));
    if x == y { return true; }
    let comun = x.split_whitespace().any(|p| p.chars().count() > 2 && y.split_whitespace().any(|q| q == p));
    comun && (a.telefonos.iter().any(|t| b.telefonos.iter().any(|u| mismo(&t.1, &u.1, pais))) || a.correos.iter().any(|m| b.correos.iter().any(|n| m.eq_ignore_ascii_case(n))))
}
/// Mete los de `nuevos` en `v`: los que ya estaban ganan lo que les faltara, y no pierden ni cambian nada. Da cuántos nuevos, cuántos completados y cuántos iguales.
pub fn junta(v: &mut Vec<Contacto>, nuevos: Vec<Contacto>, pais: &str) -> (usize, usize, usize) {
    let mut r = (0, 0, 0);
    for n in nuevos {
        let Some(c) = v.iter_mut().find(|c| el_mismo(c, &n, pais)) else { v.push(n); r.0 += 1; continue };
        let antes = c.clone();
        for t in n.telefonos { if !c.telefonos.iter().any(|x| mismo(&x.1, &t.1, pais)) { c.telefonos.push(t); } }
        for m in n.correos { if !c.correos.iter().any(|x| x.eq_ignore_ascii_case(&m)) { c.correos.push(m); } }
        if c.direccion.is_empty() { (c.direccion, c.senas) = (n.direccion, n.senas); }
        for (a, b) in [(&mut c.empresa, n.empresa), (&mut c.red, n.red), (&mut c.uid, n.uid)] { if a.is_empty() { *a = b; } }
        if !n.notas.is_empty() && !c.notas.contains(&n.notas) { if !c.notas.is_empty() { c.notas.push('\n'); } c.notas.push_str(&n.notas); }
        if c.cumple.is_none() || c.cumple.is_some_and(|f| f.ano == 0 && n.cumple.is_some_and(|g| (g.mes, g.dia) == (f.mes, f.dia))) { c.cumple = n.cumple.or(c.cumple); }
        if c.foto.is_empty() { c.foto = n.foto; }
        for l in n.otras { if !c.otras.contains(&l) { c.otras.push(l); } }
        if *c == antes { r.2 += 1; } else { r.1 += 1; }
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::vec;
    fn c(n: &str, t: &str, m: &str) -> Contacto { Contacto { nombre: n.into(), telefonos: if t.is_empty() { vec![] } else { vec![(Tipo::Movil, t.into())] }, correos: if m.is_empty() { vec![] } else { vec![m.into()] }, ..Contacto::default() } }
    #[test]
    fn busca_como_se_escriba() {
        let mut v = vec![c("Pepe Núñez", "600 11 22 33", ""), c("Ana García", "+34611223344", "ana@x.example"), c("Zoe", "", "")];
        v[2].favorito = true;
        assert_eq!((busca(&v, ""), busca(&v, "GARCIA"), busca(&v, "nun pep"), busca(&v, "0112"), busca(&v, "x.example"), busca(&v, "nadie")), (vec![2, 1, 0], vec![1], vec![], vec![0], vec![1], vec![]));
        assert_eq!((v[1].iniciales(), v[2].iniciales()), ("AG".into(), "Z".into()));
    }
    #[test]
    fn junta_sin_perder_nada() {
        let mut v = vec![c("Ana García", "600112233", ""), c("Casa Pepe", "952001122", "")];
        v[0].notas = "mía".into();
        let mut n = c("ana garcia", "+34 600 11 22 33", "ana@x.example");
        n.notas = "otra".into();
        n.empresa = "Clínica".into();
        let r = junta(&mut v, vec![n.clone(), c("Luisa", "952 00 11 22", ""), c("Pepe Ruiz", "952001122", "pepe@x.example"), n], "ES");
        assert_eq!((r, v.len()), ((1, 2, 1), 3));
        assert_eq!((v[0].nombre.as_str(), v[0].telefonos.len(), v[0].notas.as_str(), v[0].empresa.as_str(), v[0].correos.len()), ("Ana García", 1, "mía\notra", "Clínica", 1));
        assert_eq!((v[1].nombre.as_str(), v[1].correos.len(), v[2].nombre.as_str()), ("Casa Pepe", 1, "Luisa"));
    }
    #[test]
    fn fechas() {
        for (s, r) in [("4/5/1990", "04/05/1990"), ("4-5", "04/05"), ("1990-05-04", "04/05/1990"), ("04.05.90", "04/05/1990"), ("1/1/05", "01/01/2005"), ("--05-04", "05/04")] { assert_eq!(Fecha::lee(s).map(Fecha::escribe).as_deref(), Some(r), "{s}"); }
        for s in ["", "hoy", "32/1", "1/13", "5", "1/2/3/4", "1/1/1500"] { assert_eq!(Fecha::lee(s), None, "{s}"); }
    }
}
