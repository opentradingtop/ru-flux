//! Las preguntas escritas una a una (`datos/*.txt`). Cada renglón: `tema|edad|pregunta|buena;mala;mala;mala|explicación|question|right;wrong;…|explanation|Frage|richtig;falsch;…|Erklärung`.
use crate::{opciones, Azar, Dibujo, Habla, Pregunta};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub struct Cuestion<'a> { pub edad: u32, es: [&'a str; 3], en: [&'a str; 3], de: [&'a str; 3] }
pub fn lee<'a>(t: &'a str, tema: &str) -> Vec<Cuestion<'a>> {
    t.lines().filter_map(|l| {
        let p: Vec<&str> = l.split('|').collect();
        (p.len() == 11 && p[0] == tema).then(|| Cuestion { edad: p[1].parse().unwrap_or(8), es: [p[2], p[3], p[4]], en: [p[5], p[6], p[7]], de: [p[8], p[9], p[10]] })
    }).collect()
}
/// Una de las de su edad: se prefieren las más cercanas.
pub fn una(t: &str, tema: &str, edad: u32, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let v: Vec<Cuestion> = lee(t, tema).into_iter().filter(|c| c.edad <= edad).collect();
    if v.is_empty() { return None; }
    let cerca = (1..=6).map(|atras| v.iter().filter(|c| c.edad + atras >= edad).collect::<Vec<_>>()).find(|v| v.len() >= 6);
    let c = match &cerca { Some(k) if r.n(5) > 0 => *r.elige(k), _ => r.elige(&v) };
    let [q, o, e] = match idi { Habla::Es => c.es, Habla::En => c.en, Habla::De => c.de };
    let mut o = o.split(';').map(String::from);
    let buena = o.next()?;
    let mut malas: Vec<String> = o.collect();
    r.baraja(&mut malas);
    Some(Pregunta { pide: q.to_string(), grande: String::new(), dibujo: Dibujo::Nada, responde: opciones(buena, malas, r), explica: e.to_string() })
}
#[cfg(test)]
mod pruebas {
    /// Que ningún renglón esté mal escrito: los que no lo están son una cuestión, un comentario o de otra clase conocida.
    #[test]
    fn renglones() {
        for (n, t, otras) in [("informatica", crate::informatica::DATOS, &["pal"][..]), ("geografia", crate::geografia::DATOS, &["pais", "com", "prov", "ban", "ciu"][..])] {
            for l in t.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
                let p: std::vec::Vec<&str> = l.split('|').collect();
                if otras.contains(&p[0]) { continue; }
                assert_eq!(p.len(), 11, "{n}: {l}");
                assert!((8..=14).contains(&p[1].parse::<u32>().unwrap()), "{l}");
                for o in [p[3], p[6], p[9]] { let v: std::vec::Vec<&str> = o.split(';').collect(); assert!(v.len() >= 2 && v.iter().enumerate().all(|(i, x)| !x.is_empty() && !v[..i].contains(x)), "{l}"); }
                assert!([p[6], p[9]].iter().all(|o| o.split(';').count() == p[3].split(';').count()), "{l}");
                assert!(!p[4].is_empty() && !p[7].is_empty() && !p[8].is_empty() && !p[10].is_empty(), "{l}");
            }
        }
    }
}
