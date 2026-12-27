//! Los juegos didácticos, sin pantalla: la palabra secreta, las parejas, la sopa de letras y la mecanografía. El robot y las cifras tienen su archivo.
use crate::ingles::{self, de};
use crate::{geografia, Actividad, Azar, Habla};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub const DATOS: &str = include_str!("datos/palabras.txt");
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Juego { Robot, Rapido, Parejas, Palabra, Sopa, Cifras, Mecano, Explorador }
const fn j(id: &'static str, es: &'static str, en: &'static str, de: &'static str, juego: Juego) -> Actividad { Actividad { id, nombre: [es, en, de], desde: 8, hasta: 14, juego: Some(juego) } }
pub const ACTIVIDADES: &[Actividad] = &[
    j("jue.robot", "Programa el robot", "Program the robot", "Programmiere den Roboter", Juego::Robot),
    j("jue.rapido", "Cálculo contra reloj", "Maths against the clock", "Rechnen gegen die Uhr", Juego::Rapido),
    j("jue.parejas", "Parejas", "Matching pairs", "Paare finden", Juego::Parejas),
    j("jue.palabra", "La palabra secreta", "The secret word", "Das geheime Wort", Juego::Palabra),
    j("jue.sopa", "Sopa de letras", "Word search", "Wörtersuche", Juego::Sopa),
    j("jue.cifras", "Cifras", "Number target", "Zahlenziel", Juego::Cifras),
    j("jue.mecano", "Mecanografía", "Touch typing", "Tippen lernen", Juego::Mecano),
    j("jue.explorador", "Explorador del mundo", "World explorer", "Weltentdecker", Juego::Explorador),
];
/// Sin tildes y en minúsculas; la ñ se queda, y las letras alemanas también si se escribe en alemán.
pub fn llana_de(t: &str, idi: Habla) -> String { if idi == Habla::De { t.to_lowercase() } else { llana(t) } }
pub fn llana(t: &str) -> String { t.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).collect() }

// ------------------------------------------------------------------ la palabra secreta
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Letra { Bien, Esta, No }
/// Las palabras de cinco letras de ese idioma, hasta esa edad.
pub fn secretas(edad: u32, idi: Habla) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for p in de(DATOS, ["es", "en", "de"][idi as usize], 3) { if p[1].parse::<u32>().is_ok_and(|e| e <= edad) { for w in p[2].split(' ') { let w = llana(w); if w.chars().count() == 5 && !v.contains(&w) { v.push(w); } } } }
    v
}
pub fn compara(secreta: &str, intento: &str) -> Vec<Letra> {
    let s: Vec<char> = secreta.chars().collect();
    let t: Vec<char> = intento.chars().collect();
    let mut r: Vec<Letra> = t.iter().enumerate().map(|(i, c)| if s.get(i) == Some(c) { Letra::Bien } else { Letra::No }).collect();
    // las que quedan sin acertar se gastan de una en una
    let mut quedan: Vec<char> = s.iter().enumerate().filter(|(i, c)| t.get(*i) != Some(c)).map(|x| *x.1).collect();
    for i in 0..t.len() { if r[i] == Letra::No { if let Some(k) = quedan.iter().position(|c| *c == t[i]) { quedan.swap_remove(k); r[i] = Letra::Esta; } } }
    r
}
// ------------------------------------------------------------------ parejas
#[derive(Clone, Debug, PartialEq)]
pub struct Carta { pub texto: String, pub pareja: usize }
/// Las barajas: 0 el idioma de uno e inglés, 1 multiplicaciones, 2 países y capitales, 3 contrarios (en español).
pub const BARAJAS: [[&str; 4]; 3] = [["Inglés", "Tablas", "Capitales", "Contrarios"], ["English", "Tables", "Capitals", "Opposites"], ["Englisch", "Einmaleins", "Hauptstädte", "Gegenteile"]];
pub fn parejas(baraja: usize, cuantas: usize, edad: u32, idi: Habla, r: &mut Azar) -> Vec<Carta> {
    let mut v: Vec<(String, String)> = match baraja {
        0 => ingles::palabras(edad, idi).into_iter().map(|p| (p.1.to_string(), p.2.to_string())).collect(),
        1 => { let mut v = Vec::new(); for a in 2..=(if edad < 10 { 9 } else { 12i64 }) { for b in a..=10 { v.push((format!("{a} × {b}"), (a * b).to_string())); } } v }
        2 => de(geografia::DATOS, "pais", 11).iter().filter(|p| p[2] != p[4] && p[1].parse::<u32>().is_ok_and(|e| e <= edad)).map(|p| (p[geografia::PAIS[idi as usize]].to_string(), p[geografia::CAPITAL[idi as usize]].to_string())).collect(),
        _ => de(crate::lengua::DATOS, "ant", 4).iter().filter(|p| p[1].parse::<u32>().is_ok_and(|e| e <= edad)).map(|p| (p[2].to_string(), p[3].to_string())).collect(),
    };
    r.baraja(&mut v);
    // que quepan en la carta y que ninguna valga para dos
    let mut c: Vec<Carta> = Vec::new();
    for (a, b) in v { if c.len() == cuantas * 2 { break; } if a.chars().count() <= 14 && b.chars().count() <= 14 && a != b && !c.iter().any(|x| x.texto == a || x.texto == b) { let k = c.len() / 2; c.push(Carta { texto: a, pareja: k }); c.push(Carta { texto: b, pareja: k }); } }
    r.baraja(&mut c);
    c
}
// ------------------------------------------------------------------ sopa de letras
#[derive(Clone, Debug)]
pub struct Sopa { pub lado: usize, pub letras: Vec<char>, pub tema: String, /** la palabra y las casillas de su principio y su final */ pub palabras: Vec<(String, usize, usize)> }
/// Las direcciones, de más fácil a más difícil: derecha, abajo, en diagonal y al revés.
const HACIA: [(i32, i32); 8] = [(1, 0), (0, 1), (1, 1), (1, -1), (-1, 0), (0, -1), (-1, -1), (-1, 1)];
pub fn sopa(edad: u32, idi: Habla, r: &mut Azar) -> Sopa {
    let t = de(DATOS, "sopa", 8);
    let t: Vec<_> = t.iter().filter(|p| p[1].parse::<u32>().is_ok_and(|e| e <= edad)).collect();
    let t = r.elige(&t);
    let (lado, dirs, cuantas) = match edad { 0..=9 => (10, 2, 6), 10 | 11 => (12, 4, 8), _ => (12, 8, 9) };
    let abc: Vec<char> = ["AAEEIOOUBCDFGHJLMNÑPRSTVZ", "AAEEIOOUBCDFGHJKLMNPRSTWY", "AAEEEIOUÄÖÜBCDFGHKLMNPRSTWZ"][idi as usize].chars().collect();
    loop {
        let mut v: Vec<Vec<char>> = t[[4, 5, 7][idi as usize]].split(' ').map(|w| w.chars().collect()).filter(|w: &Vec<char>| w.len() <= lado).collect();
        r.baraja(&mut v);
        v.truncate(cuantas);
        let mut c: Vec<Option<char>> = alloc::vec![None; lado * lado];
        let mut p = Vec::new();
        // las largas primero, que son las que peor caben
        v.sort_by_key(|w| core::cmp::Reverse(w.len()));
        for w in &v {
            for _ in 0..200 {
                let (dx, dy) = HACIA[r.n(dirs)];
                let (x, y, n) = (r.n(lado) as i32, r.n(lado) as i32, w.len() as i32 - 1);
                let l = lado as i32;
                if !(0..l).contains(&(x + dx * n)) || !(0..l).contains(&(y + dy * n)) { continue; }
                let en = |i: i32| ((y + dy * i) * l + x + dx * i) as usize;
                if (0..=n).any(|i| c[en(i)].is_some_and(|k| k != w[i as usize])) { continue; }
                for i in 0..=n { c[en(i)] = Some(w[i as usize]); }
                p.push((w.iter().collect::<String>(), en(0), en(n)));
                break;
            }
        }
        if p.len() < v.len() { continue; }
        let s = Sopa { lado, letras: c.iter().map(|x| x.unwrap_or_else(|| *r.elige(&abc))).collect(), tema: t[[2, 3, 6][idi as usize]].to_string(), palabras: p };
        // que ninguna salga dos veces por casualidad
        if s.palabras.iter().all(|w| s.veces(&w.0) == 1) { return s; }
    }
}
impl Sopa {
    /// Las letras que hay de una casilla a otra, si están en línea.
    pub fn entre(&self, a: usize, b: usize) -> Option<(String, Vec<usize>)> {
        let l = self.lado as i32;
        let (x0, y0, x1, y1) = (a as i32 % l, a as i32 / l, b as i32 % l, b as i32 / l);
        let (dx, dy) = (x1 - x0, y1 - y0);
        if dx != 0 && dy != 0 && dx.abs() != dy.abs() { return None; }
        let n = dx.abs().max(dy.abs());
        let v: Vec<usize> = (0..=n).map(|i| ((y0 + dy.signum() * i) * l + x0 + dx.signum() * i) as usize).collect();
        Some((v.iter().filter_map(|&i| self.letras.get(i)).collect(), v))
    }
    fn veces(&self, w: &str) -> usize {
        let (l, n) = (self.lado as i32, w.chars().count() as i32 - 1);
        let mut c = 0;
        for a in 0..self.letras.len() { for (dx, dy) in HACIA { let (x, y) = (a as i32 % l + dx * n, a as i32 / l + dy * n); if (0..l).contains(&x) && (0..l).contains(&y) && self.entre(a, (y * l + x) as usize).is_some_and(|e| e.0 == w) { c += 1; } } }
        c
    }
}
// ------------------------------------------------------------------ mecanografía
pub const LECCIONES: usize = 5;
pub fn mecano(leccion: usize, idi: Habla) -> Vec<&'static str> { let l = (leccion.clamp(1, LECCIONES)).to_string(); de(DATOS, "mec", 5).iter().filter(|p| p[1] == l).map(|p| p[2 + idi as usize]).collect() }
/// Con qué dedo va una letra (en el teclado alemán, la Z y la Y están cambiadas): 0 meñique izquierdo ... 3 índice izquierdo, 4 índice derecho ... 7 meñique derecho, 8 los pulgares.
pub fn dedo(c: char, idi: Habla) -> usize {
    let c = c.to_lowercase().next().unwrap_or(' ');
    match if idi == Habla::De { match c { 'z' => 'y', 'y' => 'z', c => c } } else { c } { 'q' | 'a' | 'z' | '1' | 'á' => 0, 'w' | 's' | 'x' | '2' => 1, 'e' | 'd' | 'c' | '3' | 'é' => 2, 'r' | 'f' | 'v' | 't' | 'g' | 'b' | '4' | '5' => 3, 'y' | 'h' | 'n' | 'u' | 'j' | 'm' | '6' | '7' | 'ú' => 4, 'i' | 'k' | ',' | '8' | 'í' => 5, 'o' | 'l' | '.' | '9' | 'ó' => 6, ' ' => 8, _ => 7 }
}
/// Palabras por minuto (cinco letras cuentan como una palabra) y aciertos en tanto por ciento.
pub fn marca(letras: u32, fallos: u32, ms: u64) -> (u32, u32) { ((letras as u64 * 12000 / ms.max(1)) as u32, if letras + fallos == 0 { 100 } else { letras * 100 / (letras + fallos) }) }

#[cfg(test)]
mod pruebas {
    use super::*;
    use Letra::*;
    #[test]
    fn palabra_secreta() {
        assert_eq!(compara("perro", "perro"), [Bien; 5]);
        assert_eq!(compara("perro", "ropas"), [Esta, Esta, Esta, No, No]);
        assert_eq!(compara("queso", "seses"), [Esta, Esta, No, No, No].map(|x| x)); // una s y una e: la segunda ya no cuenta
        assert_eq!(compara("apple", "paper"), [Esta, Esta, Bien, Esta, No]);
        for e in 8..=14 { for idi in Habla::TODAS { let v = secretas(e, idi); assert!(v.len() >= 30, "{e} {idi:?}: {}", v.len()); assert!(v.iter().all(|w| w.chars().all(|c| c.is_ascii_lowercase() || c == 'ñ'))); } }
    }
    #[test]
    fn cartas() {
        let mut r = Azar::nuevo(3);
        for idi in Habla::TODAS { for b in 0..4 { for n in [6, 8, 10] { for e in [8, 11, 14] { for _ in 0..40 {
            let c = parejas(b, n, e, idi, &mut r);
            assert_eq!(c.len(), n * 2, "{b} {n} {e}");
            for k in 0..n { assert_eq!(c.iter().filter(|x| x.pareja == k).count(), 2); }
            let mut t: Vec<&String> = c.iter().map(|x| &x.texto).collect(); t.sort(); t.dedup(); assert_eq!(t.len(), n * 2, "{c:?}");
        } } } } }
    }
    #[test]
    fn sopas() {
        let mut r = Azar::nuevo(8);
        for e in 8..=14 { for idi in Habla::TODAS { for _ in 0..25 {
            let s = sopa(e, idi, &mut r);
            assert!(s.palabras.len() >= 6 && s.letras.len() == s.lado * s.lado);
            for (w, a, b) in &s.palabras { assert_eq!(&s.entre(*a, *b).unwrap().0, w); }
        } } }
        let s = sopa(8, Habla::Es, &mut r);
        assert!(s.entre(0, 12).is_none() && s.entre(0, 11).is_some() && s.entre(0, 0).is_some());
    }
    #[test]
    fn teclas() {
        for l in 1..=LECCIONES { for idi in Habla::TODAS { assert!(mecano(l, idi).len() >= 3); } }
        assert_eq!((dedo('a', Habla::Es), dedo('F', Habla::En), dedo('j', Habla::De), dedo('ñ', Habla::Es), dedo(' ', Habla::Es)), (0, 3, 4, 7, 8));
        assert_eq!((dedo('z', Habla::Es), dedo('z', Habla::De), dedo('Y', Habla::De), dedo('ö', Habla::De)), (0, 4, 0, 7));
        assert_eq!(marca(50, 0, 60_000), (10, 100));
        assert_eq!(marca(0, 0, 0), (0, 100));
    }
}
