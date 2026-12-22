//! Informática: las piezas, los archivos, la red, la seguridad y el teclado (preguntas escritas en `datos/informatica.txt`), y números binarios y programas
//! cortos hechos al momento: el propio programa los ejecuta para saber lo que escriben.
use crate::{act, cuestiones, di, escribe, numeros, Actividad, Azar, Dibujo, Pregunta, Responde};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub const DATOS: &str = include_str!("datos/informatica.txt");
pub const ACTIVIDADES: &[Actividad] = &[
    act("inf.partes", "Las piezas del ordenador", "Parts of the computer", 8, 14),
    act("inf.archivos", "Archivos y carpetas", "Files and folders", 8, 14),
    act("inf.seguridad", "Seguridad en Internet", "Staying safe online", 8, 14),
    act("inf.teclado", "El teclado", "The keyboard", 8, 14),
    act("inf.programas", "Lee el programa", "Read the program", 9, 14),
    act("inf.binario", "Números binarios", "Binary numbers", 10, 14),
];
#[derive(Clone, Debug)]
enum Orden { Pon(char, i64), Suma(char, i64), Resta(char, i64), Por(char, i64), Repite(i64, Vec<Orden>), Si(char, i64, Vec<Orden>, Vec<Orden>) }
use Orden::*;
fn ejecuta(o: &[Orden], v: &mut [i64; 2]) {
    let i = |c: &char| (*c == 'b') as usize;
    for x in o { match x { Pon(c, n) => v[i(c)] = *n, Suma(c, n) => v[i(c)] += n, Resta(c, n) => v[i(c)] -= n, Por(c, n) => v[i(c)] *= n, Repite(n, d) => for _ in 0..*n { ejecuta(d, v); }, Si(c, n, a, b) => if v[i(c)] > *n { ejecuta(a, v) } else { ejecuta(b, v) } } }
}
fn escribe_programa(o: &[Orden], es: bool, dentro: usize, t: &mut Vec<String>) {
    let s = " ".repeat(dentro * 4);
    for x in o { match x {
        Pon(c, n) => t.push(format!("{s}{c} = {n}")), Suma(c, n) => t.push(format!("{s}{c} = {c} + {n}")), Resta(c, n) => t.push(format!("{s}{c} = {c} - {n}")), Por(c, n) => t.push(format!("{s}{c} = {c} × {n}")),
        Repite(n, d) => { t.push(if es { format!("{s}repite {n} veces:") } else { format!("{s}repeat {n} times:") }); escribe_programa(d, es, dentro + 1, t); }
        Si(c, n, a, b) => { t.push(if es { format!("{s}si {c} es mayor que {n}:") } else { format!("{s}if {c} is greater than {n}:") }); escribe_programa(a, es, dentro + 1, t); if !b.is_empty() { t.push(format!("{s}{}", di(es, "si no:", "else:"))); escribe_programa(b, es, dentro + 1, t); } }
    } }
}
pub fn pregunta(a: &str, edad: u32, nivel: u32, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let k = edad + nivel;
    match a {
        "partes" => cuestiones::una(DATOS, "par", edad, es, r),
        "archivos" => cuestiones::una(DATOS, if edad >= 9 && r.n(2) == 0 { "red" } else { "arc" }, edad, es, r),
        "seguridad" => cuestiones::una(DATOS, "seg", edad, es, r),
        "teclado" => cuestiones::una(DATOS, "tec", edad, es, r),
        "programas" => {
            let (x, y) = (r.entre(1, 9), r.entre(2, 6));
            let n = r.entre(2, 5);
            let o = match if k < 10 { r.n(2) } else if k < 12 { r.n(4) } else { 2 + r.n(4) } {
                0 => alloc::vec![Pon('a', x), Suma('a', y)],
                1 => alloc::vec![Pon('a', x + 10), Resta('a', y), Suma('a', n)],
                2 => alloc::vec![Pon('a', x), Repite(n, alloc::vec![Suma('a', y)])],
                3 => alloc::vec![Pon('a', x), Si('a', 5, alloc::vec![Suma('a', 10)], alloc::vec![Resta('a', 1)])],
                4 => alloc::vec![Pon('a', x), Pon('b', y), Repite(n, alloc::vec![Suma('a', 2), Suma('b', 1)]), Si('b', 7, alloc::vec![Pon('a', 0)], Vec::new())],
                _ => alloc::vec![Pon('a', r.entre(1, 3)), Repite(n.min(4), alloc::vec![Por('a', 2), Si('a', 10, alloc::vec![Resta('a', 5)], Vec::new())])],
            };
            let mut v = [0i64; 2];
            ejecuta(&o, &mut v);
            let mut t = Vec::new();
            escribe_programa(&o, es, 0, &mut t);
            t.push(di(es, "escribe a", "print a").to_string());
            // paso a paso, lo que vale a
            let mut paso = [0i64; 2];
            let mut vale = Vec::new();
            for x in &o { match x { Repite(n, d) => for _ in 0..*n { ejecuta(d, &mut paso); vale.push(paso[0]); }, x => { ejecuta(core::slice::from_ref(x), &mut paso); vale.push(paso[0]); } } }
            vale.dedup();
            Some(Pregunta { pide: di(es, "¿Qué escribe este programa?", "What does this program print?").to_string(), grande: String::new(), dibujo: Dibujo::Programa(t), responde: escribe(v[0]), explica: format!("a: {}", vale.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")) })
        }
        "binario" => {
            let bits = if k < 12 { 4 } else { 6 + (k > 13) as u32 * 2 };
            let n = r.entre(1, (1 << bits) - 1);
            let b = format!("{n:b}");
            let suma: Vec<String> = (0..8).rev().filter(|i| n >> i & 1 == 1).map(|i| (1 << i).to_string()).collect();
            let explica = format!("{} = {n}", suma.join(" + "));
            if r.n(2) == 0 { Some(Pregunta { pide: di(es, "¿Qué número es? Suma las casillas que tienen un 1.", "Which number is it? Add up the boxes with a 1.").to_string(), grande: String::new(), dibujo: Dibujo::Bits(n as u8), responde: if k < 12 { numeros(n, &[n + 1, n * 2 % 255, n - 1, b.len() as i64], false, r) } else { escribe(n) }, explica }) }
            else { Some(Pregunta { pide: di(es, "Escríbelo en binario, con unos y ceros", "Write it in binary, with ones and zeros").to_string(), grande: n.to_string(), dibujo: Dibujo::Nada, responde: Responde::Escribe { vale: (b.len()..=8).map(|w| format!("{n:0w$b}")).collect() }, explica: format!("{explica}: {b}") }) }
        }
        _ => None,
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn los_programas_se_ejecutan_bien() {
        let mut v = [0; 2];
        ejecuta(&[Pon('a', 3), Repite(4, std::vec![Suma('a', 2)]), Si('a', 10, std::vec![Resta('a', 1)], std::vec![Pon('a', 0)])], &mut v);
        assert_eq!(v[0], 10);
        let mut t = Vec::new();
        escribe_programa(&[Repite(2, std::vec![Suma('a', 1)])], true, 0, &mut t);
        assert_eq!(t, ["repite 2 veces:", "    a = a + 1"]);
        let mut r = Azar::nuevo(9);
        for _ in 0..500 { let p = pregunta("binario", 14, 2, true, &mut r).unwrap(); if let Dibujo::Bits(b) = p.dibujo { assert_eq!(p.responde.buena(), b.to_string()); } else { assert_eq!(i64::from_str_radix(&p.responde.buena(), 2).unwrap().to_string(), p.grande); assert!(p.responde.acierta(&p.responde.buena())); } }
        assert!(!Responde::Escribe { vale: std::vec!["101".into()] }.acierta("1010"));
    }
}
