//! Inglés: palabras, números, verbos irregulares, gramática, frases que ordenar, falsos amigos y lecturas. Los datos, en `datos/ingles.txt`.
use crate::{act, di, opciones, Actividad, Azar, Dibujo, Habla, Pregunta, Responde};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub const DATOS: &str = include_str!("datos/ingles.txt");
pub const ACTIVIDADES: &[Actividad] = &[
    act("ing.palabras", "Palabras", "Words", "Wörter", 8, 14),
    act("ing.escribe", "Escribe en inglés", "Write it in English", "Schreib auf Englisch", 8, 14),
    act("ing.numeros", "Los números", "Numbers", "Die Zahlen", 8, 11),
    act("ing.gramatica", "Gramática", "Grammar", "Grammatik", 8, 14),
    act("ing.frases", "Ordena la frase", "Put it in order", "Bring den Satz in Ordnung", 8, 14),
    act("ing.lectura", "Lee y contesta", "Read and answer", "Lies und antworte", 8, 14),
    act("ing.verbos", "Verbos irregulares", "Irregular verbs", "Unregelmäßige Verben", 10, 14),
    act("ing.falsos", "Falsos amigos", "False friends", "Falsche Freunde", 11, 14),
];
/// Los renglones de una clase, partidos.
pub(crate) fn de<'a>(t: &'a str, clase: &str, campos: usize) -> Vec<Vec<&'a str>> { t.lines().map(|l| l.split('|').collect::<Vec<_>>()).filter(|p| p.len() == campos && p[0] == clase).collect() }
/// Los de su edad o de menos, con preferencia por los más cercanos.
pub(crate) fn para<'a, 'b>(v: &'b [Vec<&'a str>], columna: usize, edad: u32, r: &mut Azar) -> Vec<&'b Vec<&'a str>> {
    let e = |p: &Vec<&str>| p[columna].parse::<u32>().unwrap_or(8);
    if r.n(5) > 0 { for atras in 1..=4 { let cerca: Vec<_> = v.iter().filter(|p| e(p) <= edad && e(p) + atras >= edad).collect(); if cerca.len() >= 8 { return cerca; } } }
    v.iter().filter(|p| e(p) <= edad).collect()
}
/// Uno al azar de los de su edad.
pub(crate) fn uno<'a, 'b>(v: &'b [Vec<&'a str>], edad: u32, r: &mut Azar) -> &'b Vec<&'a str> { let c = para(v, 1, edad, r); c[r.n(c.len())] }
/// En qué columna está la palabra que hay que decir en inglés: en español, y en alemán para quien habla alemán.
fn suya(idi: Habla) -> usize { if idi == Habla::De { 5 } else { 3 } }
/// (tema, palabra, inglés). Las que se escriben igual en los dos idiomas (Hand, Arm) no sirven para preguntar.
pub fn palabras(edad: u32, idi: Habla) -> Vec<(&'static str, &'static str, &'static str)> { todas(idi).iter().filter(|p| p[1].parse::<u32>().is_ok_and(|e| e <= edad)).map(|p| (p[2], p[suya(idi)], p[4].split('/').next().unwrap_or(p[4]))).collect() }
fn todas(idi: Habla) -> Vec<Vec<&'static str>> { let c = suya(idi); de(DATOS, "pal", 6).into_iter().filter(|p| !p[4].split('/').any(|w| w.to_lowercase() == p[c].to_lowercase())).collect() }
pub fn numero(n: u32) -> String {
    const U: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const D: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match n { 0..=19 => U[n as usize].to_string(), 20..=99 => if n % 10 == 0 { D[n as usize / 10].to_string() } else { format!("{}-{}", D[n as usize / 10], U[n as usize % 10]) }, 100..=999 => if n % 100 == 0 { format!("{} hundred", U[n as usize / 100]) } else { format!("{} hundred and {}", U[n as usize / 100], numero(n % 100)) }, _ => if n % 1000 == 0 { format!("{} thousand", numero(n / 1000)) } else if n % 1000 < 100 { format!("{} thousand and {}", numero(n / 1000), numero(n % 1000)) } else { format!("{} thousand {}", numero(n / 1000), numero(n % 1000)) } }
}
pub(crate) fn ordena(frase: &str, pide: &str, grande: String, explica: String, r: &mut Azar) -> Pregunta {
    let bien: Vec<String> = frase.split(' ').map(String::from).collect();
    let mut piezas = bien.clone();
    while piezas == bien { r.baraja(&mut piezas); }
    Pregunta { pide: pide.to_string(), grande, dibujo: Dibujo::Nada, responde: Responde::Ordena { bien, piezas }, explica }
}
/// Una pregunta sobre un texto: `lec|clave|edad|texto` y `q|clave|pregunta|buena;mala;mala`.
pub(crate) fn lectura(datos: &'static str, edad: u32, r: &mut Azar) -> Option<Pregunta> {
    let t = de(datos, "lec", 4);
    let t: Vec<_> = t.iter().filter(|p| p[2].parse::<u32>().is_ok_and(|e| e <= edad.max(9))).collect();
    // de los tres más altos de su edad casi siempre
    let t = if t.len() > 3 && r.n(5) > 0 { *r.elige(&t[t.len() - 3..]) } else { *r.elige(&t) };
    let q: Vec<_> = de(datos, "q", 4).into_iter().filter(|q| q[1] == t[1]).collect();
    let q = r.elige(&q);
    let mut o = q[3].split(';').map(String::from);
    let buena = o.next()?;
    let explica = buena.clone();
    Some(Pregunta { pide: q[2].to_string(), grande: String::new(), dibujo: Dibujo::Lectura(t[3]), responde: opciones(buena, o.collect(), r), explica })
}
pub fn pregunta(a: &str, edad: u32, nivel: u32, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let nada = |pide: String, grande: String, responde: Responde, explica: String| Some(Pregunta { pide, grande, dibujo: Dibujo::Nada, responde, explica });
    let (todas, su) = (todas(idi), suya(idi));
    match a {
        "palabras" => {
            let p = uno(&todas, edad, r);
            let al_reves = r.n(2) == 0;
            let en = |p: &Vec<&str>| if al_reves { p[su] } else { p[4].split('/').next().unwrap_or("") }.to_string();
            // las malas, del mismo tema si se puede
            let mut m: Vec<String> = todas.iter().filter(|x| x[2] == p[2] && x[su] != p[su] && x[1].parse::<u32>().is_ok_and(|e| e <= edad + 1)).map(en).collect();
            r.baraja(&mut m);
            let grande = if al_reves { p[4].split('/').next().unwrap_or("") } else { p[su] }.to_string();
            nada(if al_reves { di(idi, "¿Qué significa?", "What does it mean?", "Was bedeutet das?") } else { di(idi, "¿Cómo se dice en inglés?", "How do you say it in English?", "Wie heißt das auf Englisch?") }.to_string(), grande, opciones(en(p), m, r), format!("{} = {}", p[su], p[4].replace('/', ", ")))
        }
        "escribe" => {
            let p = uno(&todas, edad, r);
            nada(di(idi, "Escríbelo en inglés", "Write it in English", "Schreib es auf Englisch").to_string(), p[su].to_string(), Responde::Escribe { vale: p[4].split('/').map(String::from).collect() }, format!("{} = {}", p[su], p[4].replace('/', ", ")))
        }
        "numeros" => {
            let hasta = match edad + nivel { 0..=8 => 30, 9 => 100, 10 => 1000, _ => 9999 };
            let n = r.entre(if hasta > 100 { 20 } else { 1 }, hasta) as u32;
            let mut m = Vec::new();
            for x in [n + 10, n.saturating_sub(10), n + 1, n * 10 % 10000, n + 100, if n > 12 && n < 20 { (n - 10) * 10 } else if n % 10 == 0 && n > 20 && n < 100 { n / 10 + 10 } else { n + 2 }] { if x != n && x > 0 { m.push(x); } }
            r.baraja(&mut m);
            if r.n(2) == 0 { nada(di(idi, "¿Qué número es?", "Which number is it?", "Welche Zahl ist das?").to_string(), numero(n), opciones(n.to_string(), m.iter().map(|x| x.to_string()).collect(), r), format!("{} = {n}", numero(n))) }
            else { nada(di(idi, "¿Cómo se dice?", "How do you say it?", "Wie sagt man das?").to_string(), n.to_string(), opciones(numero(n), m.iter().map(|&x| numero(x)).collect(), r), format!("{n} = {}", numero(n))) }
        }
        "gramatica" => {
            let v = de(DATOS, "gra", 7);
            let g = uno(&v, edad, r);
            let mut o = g[3].split(';').map(String::from);
            let b = o.next()?;
            nada(di(idi, "¿Qué falta en la frase?", "What is missing?", "Was fehlt im Satz?").to_string(), g[2].to_string(), opciones(b, o.collect(), r), g[[4, 5, 6][idi as usize]].to_string())
        }
        "frases" => { let v = de(DATOS, "fra", 5); let f = uno(&v, edad, r); Some(ordena(f[2], di(idi, "Pon las palabras en orden", "Put the words in order", "Bring die Wörter in die richtige Reihenfolge"), match idi { Habla::Es => f[3], Habla::En => "", Habla::De => f[4] }.to_string(), f[2].to_string(), r)) }
        "lectura" => lectura(DATOS, edad, r),
        "verbos" => {
            let v = de(DATOS, "irr", 7);
            let i = uno(&v, edad, r);
            let parte = edad + nivel >= 12 && r.n(2) == 0;
            let vale: Vec<String> = i[if parte { 4 } else { 3 }].split('/').map(String::from).collect();
            let pide = if parte { di(idi, "Escribe el participio (I have...)", "Write the past participle (I have...)", "Schreib das Partizip (I have...)") } else { di(idi, "Escribe el pasado (Yesterday I...)", "Write the past (Yesterday I...)", "Schreib die Vergangenheit (Yesterday I...)") };
            nada(pide.to_string(), match idi { Habla::Es => format!("{} ({})", i[2], i[5]), Habla::En => i[2].to_string(), Habla::De => format!("{} ({})", i[2], i[6]) }, Responde::Escribe { vale }, format!("{} - {} - {}", i[2], i[3], i[4]))
        }
        "falsos" => {
            // cada idioma tiene los suyos
            let v = if idi == Habla::De { de(DATOS, "fad", 4) } else { de(DATOS, "fal", 5) };
            let f = uno(&v, edad, r);
            let mut o = f[3].split(';').map(String::from);
            let b = o.next()?;
            let engano = o.clone().next().unwrap_or_default();
            let explica = match idi { Habla::Es => format!("{} es «{b}», no «{engano}».", f[2]), Habla::En => format!("{}: {}.", f[2], f[4]), Habla::De => format!("{} heißt „{b}“, nicht „{engano}“.", f[2]) };
            nada(di(idi, "Cuidado, se parece a otra. ¿Qué significa?", "Careful, it looks like another word. What does it mean?", "Vorsicht, es ähnelt einem anderen Wort. Was bedeutet es?").to_string(), f[2].to_string(), opciones(b, o.collect(), r), explica)
        }
        _ => None,
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn numeros() { for (n, t) in [(13, "thirteen"), (30, "thirty"), (45, "forty-five"), (100, "one hundred"), (219, "two hundred and nineteen"), (1000, "one thousand"), (2024, "two thousand and twenty-four"), (9999, "nine thousand nine hundred and ninety-nine")] { assert_eq!(numero(n), t); } }
    #[test]
    fn los_datos_estan_bien_escritos() {
        let (mut es, mut al) = (HashSet::new(), HashSet::new());
        for l in DATOS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let p: Vec<&str> = l.split('|').collect();
            let campos = match p[0] { "pal" => 6, "irr" | "gra" => 7, "lec" | "q" | "fad" => 4, "fra" | "fal" => 5, x => panic!("{x}: {l}") };
            assert!(p.len() == campos && p.iter().all(|c| !c.is_empty() && c.trim() == *c), "{l}");
            if p[0] == "pal" { assert!(es.insert(p[3]) && al.insert(p[5]), "repetida: {l}"); }
            if let "gra" | "fal" | "fad" | "q" = p[0] { let v: Vec<&str> = p[3].split(';').collect(); assert!(v.len() >= 3 && v.iter().collect::<HashSet<_>>().len() == v.len(), "{l}"); }
            if p[0] == "gra" { assert_eq!(p[2].matches("___").count(), 1, "{l}"); }
            if p[0] == "q" { assert!(DATOS.contains(&format!("lec|{}|", p[1])), "{l}"); }
        }
        // dos palabras inglesas iguales en el mismo tema darían dos respuestas buenas
        let mut v = HashSet::new();
        for p in de(DATOS, "pal", 6) { for e in p[4].split('/') { assert!(v.insert((p[2], e)), "{p:?}"); } }
    }
}
