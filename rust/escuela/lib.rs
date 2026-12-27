//! La Escuela: ejercicios de matemáticas, inglés, lengua, geografía e informática para niños de 8 a 14 años, y juegos didácticos. Aquí solo está lo que se
//! pregunta y las reglas, sin pantalla, con pruebas en el Mac; la ventana es `rust/programas/escuela.rs`. Los textos están en `datos/`, escritos para Ru Flux.
#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
#[cfg(test)]
extern crate std;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
pub mod cifras;
pub mod cuestiones;
pub mod geografia;
pub mod informatica;
pub mod ingles;
pub mod juegos;
pub mod lengua;
pub mod mapa;
pub mod mates;
pub mod robot;

/// El idioma en que se pregunta.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Habla { Es, En, De }
impl Habla {
    pub const TODAS: [Habla; 3] = [Habla::Es, Habla::En, Habla::De];
    /// La coma de los decimales.
    pub fn coma(self) -> char { if self == Habla::En { '.' } else { ',' } }
}
/// Números al azar (xorshift). La semilla la da quien llama: con la misma salen las mismas preguntas.
pub struct Azar(u64);
impl Azar {
    pub fn nuevo(s: u64) -> Azar { Azar(s | 1) }
    pub fn n(&mut self, hasta: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % hasta.max(1) as u64) as usize
    }
    /// De `a` a `b`, los dos incluidos.
    pub fn entre(&mut self, a: i64, b: i64) -> i64 { a + self.n((b - a + 1).max(1) as usize) as i64 }
    pub fn elige<'a, T>(&mut self, v: &'a [T]) -> &'a T { &v[self.n(v.len())] }
    pub fn baraja<T>(&mut self, v: &mut [T]) { for i in (1..v.len()).rev() { v.swap(i, self.n(i + 1)); } }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Responde {
    /// elegir una; `bien` es su sitio
    Opciones { textos: Vec<String>, bien: usize },
    /// escribirla; vale cualquiera de estas
    Escribe { vale: Vec<String> },
    /// poner las piezas en orden
    Ordena { bien: Vec<String>, piezas: Vec<String> },
    /// tocar un sitio del mapa: longitud y latitud, y a cuántos grados se da por bueno
    Mapa { espana: bool, lon: f32, lat: f32, lejos: f32 },
}
#[derive(Clone, Debug, PartialEq)]
pub enum Dibujo {
    Nada,
    Reloj { h: u32, m: u32 },
    /// tantas partes pintadas de tantas; en círculo o en barra
    Fraccion { n: u32, d: u32, circulo: bool },
    /// un polígono regular de esos lados
    Poligono(u32),
    /// un rectángulo con sus medidas escritas
    Rectangulo { a: u32, b: u32 },
    /// un triángulo: base y altura, y si es rectángulo
    Triangulo { b: u32, h: u32, recto: bool },
    Circulo { r: u32 },
    Bandera(&'static str),
    /// ocho casillas de unos y ceros
    Bits(u8),
    /// un río en el mapa de España
    Rio(usize),
    /// renglones de un programa
    Programa(Vec<String>),
    /// un texto para leer
    Lectura(&'static str),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Pregunta { pub pide: String, /** lo que va en letra grande */ pub grande: String, pub dibujo: Dibujo, pub responde: Responde, pub explica: String }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Materia { Mates, Ingles, Lengua, Geografia, Informatica, Juegos }
impl Materia {
    /// Por el nombre con que se ha abierto el programa.
    pub fn de(nombre: &str) -> Option<Materia> { Some(match nombre { "mates" => Materia::Mates, "ingles" => Materia::Ingles, "lengua" => Materia::Lengua, "geografia" => Materia::Geografia, "informatica" => Materia::Informatica, "didacticos" => Materia::Juegos, _ => return None }) }
    pub fn actividades(self) -> &'static [Actividad] { match self { Materia::Mates => mates::ACTIVIDADES, Materia::Ingles => ingles::ACTIVIDADES, Materia::Lengua => lengua::ACTIVIDADES, Materia::Geografia => geografia::ACTIVIDADES, Materia::Informatica => informatica::ACTIVIDADES, Materia::Juegos => juegos::ACTIVIDADES } }
}
/// Un ejercicio o un juego. Los juegos llevan `juego`; los ejercicios, preguntas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Actividad { pub id: &'static str, /** en español, en inglés y en alemán */ pub nombre: [&'static str; 3], pub desde: u32, pub hasta: u32, pub juego: Option<juegos::Juego> }
pub(crate) const fn act(id: &'static str, es: &'static str, en: &'static str, de: &'static str, desde: u32, hasta: u32) -> Actividad { Actividad { id, nombre: [es, en, de], desde, hasta, juego: None } }

/// Una pregunta de esa actividad. `nivel` va de 0 a 2: sube con los aciertos seguidos.
pub fn pregunta(id: &str, edad: u32, nivel: u32, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let (m, a) = id.split_once('.')?;
    Some(match m { "mat" => mates::pregunta(a, edad, nivel, idi, r), "ing" => ingles::pregunta(a, edad, nivel, idi, r), "len" => lengua::pregunta(a, edad, nivel, idi, r), "geo" => geografia::pregunta(a, edad, nivel, idi, r), "inf" => informatica::pregunta(a, edad, nivel, idi, r), _ => return None }?)
}
/// La frase en su idioma.
pub fn di<'a>(idi: Habla, a: &'a str, b: &'a str, c: &'a str) -> &'a str { [a, b, c][idi as usize] }
/// Opciones barajadas: la buena y hasta tres malas distintas.
pub(crate) fn opciones(buena: String, malas: Vec<String>, r: &mut Azar) -> Responde {
    let mut t: Vec<String> = Vec::new();
    for m in malas { if m != buena && !t.contains(&m) && t.len() < 3 { t.push(m); } }
    let bien = r.n(t.len() + 1);
    t.insert(bien, buena);
    Responde::Opciones { textos: t, bien }
}
/// Un número con sus parecidos: los fallos típicos y, si faltan, los de al lado.
pub(crate) fn numeros(buena: i64, malas: &[i64], negativos: bool, r: &mut Azar) -> Responde {
    let mut m: Vec<i64> = malas.iter().copied().filter(|&x| x != buena && (negativos || x >= 0)).collect();
    r.baraja(&mut m);
    let mut paso = 1;
    while m.len() < 6 { let v = if r.n(2) == 0 { buena + paso } else { buena - paso }; if (negativos || v >= 0) && !m.contains(&v) && v != buena { m.push(v); } paso = paso % 12 + 1; }
    opciones(buena.to_string(), m.iter().map(|x| x.to_string()).collect(), r)
}
pub(crate) fn escribe(n: i64) -> Responde { Responde::Escribe { vale: alloc::vec![n.to_string()] } }
/// Para comparar lo escrito: sin espacios de más, en minúsculas y con la coma como punto si es un número. Las tildes cuentan.
fn igualado(t: &str) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | ' ' | '/' | ':')) {
        let u: String = t.chars().filter(|c| *c != ' ').map(|c| if c == ',' { '.' } else { c }).collect();
        // 07:05 y 7:05, 3.50 y 3.5
        let u = if u.contains(':') { u.trim_start_matches('0').to_string() } else if u.contains('.') { u.trim_end_matches('0').trim_end_matches('.').to_string() } else { u };
        return if u.is_empty() { "0".to_string() } else if u.starts_with(':') || u.starts_with('.') { alloc::format!("0{u}") } else { u };
    }
    t.trim_end_matches(['.', '!', '?']).trim_start_matches(['¡', '¿']).to_string()
}
impl Responde {
    pub fn acierta(&self, t: &str) -> bool {
        match self { Responde::Escribe { vale } => { let t = igualado(t); !t.is_empty() && vale.iter().any(|v| igualado(v) == t) } Responde::Opciones { textos, bien } => textos.get(*bien).is_some_and(|b| b == t), Responde::Ordena { bien, .. } => bien.join(" ") == t, Responde::Mapa { .. } => false }
    }
    pub fn buena(&self) -> String {
        match self { Responde::Escribe { vale } => vale.first().cloned().unwrap_or_default(), Responde::Opciones { textos, bien } => textos.get(*bien).cloned().unwrap_or_default(), Responde::Ordena { bien, .. } => bien.join(" "), Responde::Mapa { .. } => String::new() }
    }
}
/// Estrellas de una tanda de diez: 3 si no se falla ninguna, 2 con ocho o nueve, 1 con seis o siete.
pub fn estrellas(bien: u32, total: u32) -> u32 { if total == 0 { 0 } else if bien >= total { 3 } else if bien * 10 >= total * 8 { 2 } else if bien * 10 >= total * 6 { 1 } else { 0 } }

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;
    const TODAS: [Materia; 6] = [Materia::Mates, Materia::Ingles, Materia::Lengua, Materia::Geografia, Materia::Informatica, Materia::Juegos];
    /// Miles de preguntas de cada clase, en los tres idiomas y a todas las edades: que se puedan contestar y que no haya dos respuestas buenas.
    fn se_pueden_contestar(m: Materia) {
        let mut ids = HashSet::new();
        { for a in m.actividades() {
            assert!((8..=14).contains(&a.desde) && a.desde <= a.hasta && a.hasta <= 14 && a.nombre.iter().all(|n| !n.is_empty()), "{a:?}");
            if a.juego.is_some() { continue; }
            assert!(ids.insert(a.id), "repetida {}", a.id);
            for edad in a.desde..=a.hasta { for nivel in 0..3 { for idi in Habla::TODAS {
                let mut r = Azar::nuevo((edad * 31 + nivel) as u64 * 7919 + idi as u64);
                let mut vistas = HashSet::new();
                for _ in 0..120 {
                    let p = pregunta(a.id, edad, nivel, idi, &mut r).unwrap_or_else(|| panic!("{} no da preguntas a los {edad}", a.id));
                    assert!(!p.pide.is_empty(), "{}", a.id);
                    match &p.responde {
                        Responde::Opciones { textos, bien } => {
                            assert!(textos.len() >= 2 && textos.len() <= 4 && *bien < textos.len(), "{}: {p:?}", a.id);
                            assert_eq!(textos.iter().collect::<HashSet<_>>().len(), textos.len(), "{}: opciones repetidas {p:?}", a.id);
                            assert!(textos.iter().all(|t| !t.is_empty()), "{p:?}");
                        }
                        Responde::Escribe { vale } => assert!(!vale.is_empty() && p.responde.acierta(&vale[0]), "{p:?}"),
                        Responde::Ordena { bien, piezas } => { let (mut x, mut y) = (bien.clone(), piezas.clone()); x.sort(); y.sort(); assert!(x == y && bien.len() > 1 && (bien != piezas), "{p:?}"); }
                        Responde::Mapa { espana, lon, lat, lejos } => { let m = mapa::Marco::de(*espana, 700.0, 400.0); let (x, y) = m.punto(*lon, *lat); assert!((0.0..=700.0).contains(&x) && (0.0..=400.0).contains(&y) && *lejos > 0.0, "{p:?}"); }
                    }
                    vistas.insert(std::format!("{}{}{:?}{}", p.pide, p.grande, p.dibujo, p.explica));
                }
                assert!(vistas.len() >= 5, "{}: a los {edad} se repite mucho ({})", a.id, vistas.len());
            } } }
        } }
    }
    #[test]
    fn mates_se_puede_contestar() { se_pueden_contestar(Materia::Mates); }
    #[test]
    fn ingles_se_puede_contestar() { se_pueden_contestar(Materia::Ingles); }
    #[test]
    fn lengua_se_puede_contestar() { se_pueden_contestar(Materia::Lengua); }
    #[test]
    fn geografia_se_puede_contestar() { se_pueden_contestar(Materia::Geografia); }
    #[test]
    fn informatica_se_puede_contestar() { se_pueden_contestar(Materia::Informatica); }
    /// A cada edad, en cada materia, tiene que haber donde elegir.
    #[test]
    fn hay_donde_elegir() {
        for m in TODAS { for e in 8..=14 { assert!(m.actividades().iter().filter(|a| a.desde <= e && e <= a.hasta).count() >= 4, "{m:?} a los {e}"); } }
    }
    #[test]
    fn se_comparan_bien() {
        let v = |b: &str, t: &str| Responde::Escribe { vale: std::vec![b.into()] }.acierta(t);
        assert!(v("3.5", "3,50") && v("7:05", "07:05") && v("0:30", "00:30") && v("12", " 12 ") && v("Went", "went.") && v("0.5", ".5") && v("100", "100") && v("0", "0"));
        assert!(!v("cantó", "canto") && !v("12", "") && !v("12", "120") && !v("10", "1"));
        assert_eq!((estrellas(10, 10), estrellas(8, 10), estrellas(6, 10), estrellas(5, 10), estrellas(0, 0)), (3, 2, 1, 0, 0));
    }
}
