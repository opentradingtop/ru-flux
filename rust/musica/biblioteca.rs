//! La biblioteca: todo lo que suena en el equipo, con sus datos, y las formas de verlo (grabaciones, artistas, discos, favoritas...).
use crate::etiquetas::Etiquetas;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cmp::Ordering;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Pista { pub ruta: String, pub tam: u64, pub fecha: u64, pub ms: u64, pub kbps: u32, pub titulo: String, pub artista: String, pub album: String, pub genero: String, pub anio: u16, pub n: u16, pub favorita: bool, pub veces: u32, /** cuándo se oyó por última vez */ pub oida: u64 }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Vista { Todo, Grabaciones, Musica, Favoritas, Oidas, Artistas, Discos, Carpetas }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Orden { Titulo, Artista, Disco, Duracion, Fecha }

pub use crate::llano::llano;
impl Pista {
    pub fn nueva(ruta: &str, tam: u64, fecha: u64, ms: u64, kbps: u32, e: Etiquetas) -> Pista {
        let e = e.completa(crate::etiquetas::del_nombre(ruta));
        Pista { ruta: ruta.into(), tam, fecha, ms, kbps, titulo: e.titulo, artista: e.artista, album: e.album, genero: e.genero, anio: e.anio, n: e.pista, ..Pista::default() }
    }
    /// Lo que se ha grabado con la Grabadora o de la Radio (o está en una carpeta de grabaciones).
    pub fn es_grabacion(&self) -> bool { self.ruta.to_ascii_uppercase().contains("/GRABACIONES/") }
    pub fn carpeta(&self) -> &str { self.ruta.rsplit_once('/').map_or("", |c| c.0) }
    pub fn nombre(&self) -> String { if self.artista.is_empty() { self.titulo.clone() } else { format!("{} - {}", self.artista, self.titulo) } }
    pub fn linea(&self) -> String {
        let l = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", l(&self.ruta), self.tam, self.fecha, self.ms, self.kbps, l(&self.titulo), l(&self.artista), l(&self.album), l(&self.genero), self.anio, self.n, self.favorita as u8, self.veces, self.oida)
    }
    pub fn de_linea(t: &str) -> Option<Pista> {
        let c: Vec<&str> = t.split('\t').collect();
        if c.len() < 14 || !c[0].starts_with('/') { return None; }
        let n = |i: usize| c[i].parse::<u64>().ok();
        Some(Pista { ruta: c[0].into(), tam: n(1)?, fecha: n(2)?, ms: n(3)?, kbps: n(4)? as u32, titulo: c[5].into(), artista: c[6].into(), album: c[7].into(), genero: c[8].into(), anio: n(9)? as u16, n: n(10)? as u16, favorita: n(11)? != 0, veces: n(12)? as u32, oida: n(13)? })
    }
}
/// Compara como lo haría una persona: sin acentos ni mayúsculas, y «2» antes que «10».
pub fn compara(a: &str, b: &str) -> Ordering {
    let (a, b) = (llano(a), llano(b));
    let (mut a, mut b) = (a.as_str(), b.as_str());
    loop {
        let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else { return a.len().cmp(&b.len()) };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let n = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
            let (i, j) = (n(a), n(b));
            let (p, q) = (a[..i].trim_start_matches('0'), b[..j].trim_start_matches('0'));
            let o = p.len().cmp(&q.len()).then(p.cmp(q));
            if o != Ordering::Equal { return o; }
            (a, b) = (&a[i..], &b[j..]);
        } else {
            if x != y { return x.cmp(&y); }
            (a, b) = (&a[x.len_utf8()..], &b[y.len_utf8()..]);
        }
    }
}
fn entra(p: &Pista, v: Vista) -> bool {
    match v { Vista::Todo | Vista::Carpetas => true, Vista::Grabaciones => p.es_grabacion(), Vista::Musica | Vista::Artistas | Vista::Discos => !p.es_grabacion(), Vista::Favoritas => p.favorita, Vista::Oidas => p.veces > 0 }
}
/// De qué grupo es (artista, disco o carpeta), según lo que se mira.
pub fn grupo(p: &Pista, v: Vista) -> &str { match v { Vista::Artistas => &p.artista, Vista::Discos => &p.album, Vista::Carpetas => p.carpeta(), _ => "" } }
/// Los grupos que hay, ordenados, con cuántas pistas tiene cada uno. Los que no se saben van al final.
pub fn grupos(b: &[Pista], v: Vista) -> Vec<(String, usize)> {
    let mut o: Vec<(String, usize)> = Vec::new();
    for g in b.iter().filter(|p| entra(p, v)).map(|p| grupo(p, v)) { match o.iter_mut().find(|x| x.0 == g) { Some(x) => x.1 += 1, None => o.push((g.to_string(), 1)) } }
    o.sort_by(|a, b| a.0.is_empty().cmp(&b.0.is_empty()).then_with(|| compara(&a.0, &b.0)));
    o
}
/// Qué pistas se ven y en qué orden. `busca` son palabras sueltas: tienen que estar todas, en cualquier sitio.
pub fn elige(b: &[Pista], v: Vista, de: Option<&str>, busca: &str, orden: Orden, al_reves: bool) -> Vec<usize> {
    let q = llano(busca);
    let q: Vec<&str> = q.split_whitespace().collect();
    let mut o: Vec<usize> = (0..b.len()).filter(|&i| {
        let p = &b[i];
        entra(p, v) && de.is_none_or(|g| grupo(p, v) == g) && (q.is_empty() || { let t = llano(&format!("{} {} {} {} {} {}", p.titulo, p.artista, p.album, p.genero, p.anio, p.ruta)); q.iter().all(|w| t.contains(w)) })
    }).collect();
    let disco = |a: &Pista, b: &Pista| compara(&a.album, &b.album).then(a.n.cmp(&b.n)).then_with(|| compara(&a.titulo, &b.titulo));
    o.sort_by(|&i, &j| {
        let (x, y) = (&b[i], &b[j]);
        let c = match (v, orden) {
            (Vista::Oidas, Orden::Titulo) => y.veces.cmp(&x.veces).then(y.oida.cmp(&x.oida)),
            (Vista::Grabaciones, Orden::Titulo) => y.fecha.cmp(&x.fecha).then_with(|| compara(&y.titulo, &x.titulo)), // lo último que se grabó, arriba
            (Vista::Discos, Orden::Titulo) if de.is_some() => disco(x, y),
            (_, Orden::Titulo) => compara(&x.titulo, &y.titulo),
            (_, Orden::Artista) => compara(&x.artista, &y.artista).then_with(|| disco(x, y)),
            (_, Orden::Disco) => disco(x, y),
            (_, Orden::Duracion) => x.ms.cmp(&y.ms),
            (_, Orden::Fecha) => y.fecha.cmp(&x.fecha),
        };
        let c = if al_reves { c.reverse() } else { c };
        c.then(x.ruta.cmp(&y.ruta))
    });
    o
}
/// Las carpetas donde no hay música que buscar.
pub fn salta(nombre: &str) -> bool { nombre.starts_with('.') || ["ZUNZUN", "ZUNZUN-PUNTOS", "EFI", "PROGRAMAS", "BOOT", "WINDOWS", "SYSTEM VOLUME INFORMATION", "$RECYCLE.BIN", "FIREFOX", "FORENSE"].iter().any(|x| nombre.eq_ignore_ascii_case(x)) }
pub fn suena(nombre: &str) -> bool { let n = nombre.to_ascii_lowercase(); !n.starts_with('.') && [".mp3", ".wav", ".mp2"].iter().any(|e| n.ends_with(e)) }

#[cfg(test)]
mod pruebas {
    use super::*;
    fn p(ruta: &str, titulo: &str, artista: &str, album: &str, n: u16) -> Pista { Pista { ruta: ruta.into(), titulo: titulo.into(), artista: artista.into(), album: album.into(), n, ..Pista::default() } }
    #[test]
    fn se_guarda_y_se_lee() {
        let mut a = Pista::nueva("/sys/M/03 - Eva - Luz\tnueva.mp3", 12, 34, 5600, 128, Etiquetas::default());
        assert_eq!((a.artista.as_str(), a.titulo.as_str(), a.n), ("Eva", "Luz\tnueva", 3));
        (a.favorita, a.veces, a.oida, a.album, a.anio) = (true, 7, 99, "Disco\n1".into(), 2020);
        let b = Pista::de_linea(a.linea().trim_end_matches('\n')).unwrap();
        assert_eq!((b.titulo.as_str(), b.album.as_str(), b.veces, b.favorita, b.ms), ("Luz nueva", "Disco 1", 7, true, 5600));
        assert!(Pista::de_linea("x\ty").is_none() && Pista::de_linea(&"a\t".repeat(14)).is_none());
    }
    #[test]
    fn vistas_orden_y_busqueda() {
        let mut b = [p("/sys/M/a.mp3", "Canción 10", "Peña", "Uno", 2), p("/sys/M/b.mp3", "cancion 2", "Peña", "Uno", 1), p("/sys/DOCS/GRABACIONES/voz-1.wav", "voz-1", "", "", 0), p("/usb/c.mp3", "Árbol", "Eva", "", 0)];
        b[2].fecha = 5;
        (b[3].favorita, b[3].veces) = (true, 3);
        let e = |v, g, q, o, r| elige(&b, v, g, q, o, r);
        assert_eq!(e(Vista::Todo, None, "", Orden::Titulo, false), [3, 1, 0, 2]);
        assert_eq!(e(Vista::Todo, None, "", Orden::Titulo, true), [2, 0, 1, 3]);
        assert_eq!(e(Vista::Grabaciones, None, "", Orden::Titulo, false), [2]);
        assert_eq!(e(Vista::Musica, None, "PENA cancion", Orden::Artista, false), Vec::<usize>::new()); // la ñ es otra letra
        assert_eq!(e(Vista::Musica, None, "peña CANCIÓN", Orden::Artista, false), [1, 0]);
        assert_eq!(e(Vista::Discos, Some("Uno"), "", Orden::Titulo, false), [1, 0]);
        assert_eq!((e(Vista::Favoritas, None, "", Orden::Titulo, false), e(Vista::Oidas, None, "", Orden::Titulo, false)), (vec![3], vec![3]));
        assert_eq!(grupos(&b, Vista::Artistas), [("Eva".to_string(), 1), ("Peña".to_string(), 2)]);
        assert_eq!(grupos(&b, Vista::Discos), [("Uno".to_string(), 2), (String::new(), 1)]);
        assert_eq!(compara("pista 09b", "Pista 9a"), Ordering::Greater);
        assert!(salta(".PAPELERA") && salta("zunzun") && !salta("Musica") && suena("A.MP3") && !suena("a.txt"));
    }
}
