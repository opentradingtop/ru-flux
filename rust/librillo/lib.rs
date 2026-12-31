//! El librillo: qué páginas van en cada cara de cada hoja para que, al doblar el montón por la mitad, se lea en orden, y dónde cae cada una.
//! Está pensado para impresoras que solo imprimen por una cara: primero salen todos los anversos y, con las mismas hojas otra vez en la bandeja,
//! los dorsos. Sin `unsafe`, sin pedir memoria y con pruebas en el Mac; `c.rs` es lo que ve el diálogo Imprimir.
#![no_std]
#![forbid(unsafe_code)]
#[cfg(test)]
extern crate std;

/// Lo que se imprime en una pasada.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pasada {
    /// Anverso y dorso de cada hoja, seguidos: para guardarlo en PDF, y es lo que enseña la vista previa.
    Todo,
    Anversos,
    /// `al_reves`: la última hoja, primero. Es lo que toca cuando las hojas salen boca abajo y se vuelven a poner tal como han salido.
    Dorsos { al_reves: bool },
}
/// Una cara de una hoja: la página de la izquierda y la de la derecha (desde 1; 0, en blanco).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cara { pub izquierda: u32, pub derecha: u32, pub dorso: bool }

/// Las hojas que hacen falta: en cada una caben cuatro páginas.
pub fn hojas(paginas: u32) -> u32 { paginas.div_ceil(4) }
/// ¿Hay algo que imprimir por detrás? Con una sola página, no.
pub fn hay_dorsos(paginas: u32) -> bool { paginas > 1 }
/// Cuántas caras salen en esa pasada.
pub fn caras(paginas: u32, p: Pasada) -> u32 {
    match p {
        Pasada::Todo => hojas(paginas).saturating_mul(2),
        Pasada::Anversos => hojas(paginas),
        Pasada::Dorsos { .. } => if hay_dorsos(paginas) { hojas(paginas) } else { 0 },
    }
}
/// La cara número `i` (desde 0) de la pasada.
pub fn cara(paginas: u32, p: Pasada, i: u32) -> Option<Cara> {
    if i >= caras(paginas, p) { return None; }
    let h = hojas(paginas);
    let (hoja, dorso) = match p {
        Pasada::Todo => (i / 2, i % 2 == 1),
        Pasada::Anversos => (i, false),
        Pasada::Dorsos { al_reves } => (if al_reves { h - 1 - i } else { i }, true),
    };
    // la hoja 0 es la de fuera: por delante lleva la portada a la derecha y la contraportada a la izquierda
    let (baja, alta) = (hoja * 2 + 1 + dorso as u32, h * 4 - hoja * 2 - dorso as u32);
    let hay = |n: u32| if n <= paginas { n } else { 0 };
    Some(if dorso { Cara { izquierda: hay(baja), derecha: hay(alta), dorso } } else { Cara { izquierda: hay(alta), derecha: hay(baja), dorso } })
}

/// Lo que se deja libre abajo para el número, en puntos (1/72 de pulgada).
pub const PIE: f64 = 24.0;
/// Dónde va cada página en su mitad de la hoja: lo que se encoge y su esquina de arriba a la izquierda.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sitio { pub escala: f64, pub x: f64, pub y: f64 }
/// `hoja`: ancho y alto de la hoja apaisada. `pagina`: los de la página, y hasta dónde llega lo que lleva escrito (contando desde arriba).
/// Si se numera y lo escrito llegaría al número, la página se encoge un poco más para dejarle sitio.
pub fn sitio(hoja: (f64, f64), pagina: (f64, f64), escrito: f64, numera: bool, derecha: bool) -> Sitio {
    let (medio, alto) = (hoja.0 / 2.0, hoja.1);
    let (w, h) = (pagina.0.max(1.0), pagina.1.max(1.0));
    let cabe = |alto: f64| (medio / w).min(alto / h);
    let (mut e, mut a) = (cabe(alto), alto);
    if numera && (alto - h * e) / 2.0 + escrito.min(h) * e > alto - PIE { a = alto - PIE; e = cabe(a); }
    Sitio { escala: e, x: if derecha { medio } else { 0.0 } + (medio - w * e) / 2.0, y: (a - h * e) / 2.0 }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::vec::Vec;
    fn todas(n: u32, p: Pasada) -> Vec<(u32, u32)> { (0..caras(n, p)).map(|i| cara(n, p, i).unwrap()).map(|c| (c.izquierda, c.derecha)).collect() }

    #[test]
    fn ocho_paginas_en_dos_hojas() {
        assert_eq!(todas(8, Pasada::Todo), [(8, 1), (2, 7), (6, 3), (4, 5)]);
        assert_eq!(todas(8, Pasada::Anversos), [(8, 1), (6, 3)]);
        assert_eq!(todas(8, Pasada::Dorsos { al_reves: false }), [(2, 7), (4, 5)]);
        assert_eq!(todas(8, Pasada::Dorsos { al_reves: true }), [(4, 5), (2, 7)]);
    }
    #[test]
    fn lo_que_falta_queda_en_blanco_al_final() {
        assert_eq!(todas(5, Pasada::Todo), [(0, 1), (2, 0), (0, 3), (4, 5)]);
        assert_eq!(todas(1, Pasada::Todo), [(0, 1), (0, 0)]);
        assert_eq!(todas(1, Pasada::Dorsos { al_reves: true }), []);
        assert_eq!(todas(2, Pasada::Dorsos { al_reves: true }), [(2, 0)]);
        assert_eq!((caras(0, Pasada::Todo), cara(0, Pasada::Anversos, 0)), (0, None));
    }
    /// Se hace de verdad: imprimir los anversos, darle la vuelta al montón, imprimir los dorsos, doblar y leer.
    #[test]
    fn doblado_se_lee_en_orden() {
        for n in 1..=200 {
            // salen boca abajo y cada hoja cae encima de la anterior; puestas en la bandeja tal cual, la primera que entra es la de encima: la última
            let mut monton: Vec<(Cara, Option<Cara>)> = (0..caras(n, Pasada::Anversos)).map(|i| (cara(n, Pasada::Anversos, i).unwrap(), None)).collect();
            for i in 0..caras(n, Pasada::Dorsos { al_reves: true }) {
                let c = cara(n, Pasada::Dorsos { al_reves: true }, i).unwrap();
                assert!(c.dorso);
                monton.iter_mut().rev().nth(i as usize).unwrap().1 = Some(c);
            }
            let nada = Cara { izquierda: 0, derecha: 0, dorso: true };
            let hojas: Vec<(Cara, Cara)> = monton.iter().map(|(a, d)| (*a, d.unwrap_or(nada))).collect();
            // doblado: la mitad derecha de cada anverso y, detrás de ella, la izquierda del dorso; después, de dentro a fuera, la otra mitad
            let mut lee: Vec<u32> = hojas.iter().flat_map(|(a, d)| [a.derecha, d.izquierda]).collect();
            lee.extend(hojas.iter().rev().flat_map(|(a, d)| [d.derecha, a.izquierda]));
            let espero: Vec<u32> = (1..=hojas.len() as u32 * 4).map(|k| if k <= n { k } else { 0 }).collect();
            assert_eq!(lee, espero, "con {n} páginas");
        }
    }
    #[test]
    fn a4_en_a5() {
        let (a4, tumbada) = ((595.28, 841.89), (841.89, 595.28));
        let s = sitio(tumbada, a4, 780.0, true, true);
        assert!((s.escala - 0.7071).abs() < 0.0005 && (s.x - 420.945).abs() < 0.2 && s.y.abs() < 0.2, "{s:?}");
        // un PDF que llega hasta abajo deja sitio para el número, y sin número ocupa la mitad entera
        let s = sitio(tumbada, a4, 841.89, true, false);
        assert!(s.y >= 0.0 && s.y + 841.89 * s.escala <= 595.28 - PIE + 1e-6 && s.x > 0.0, "{s:?}");
        assert!(sitio(tumbada, a4, 841.89, false, false).escala > 0.7070);
    }
    #[test]
    fn nada_se_sale_de_su_mitad() {
        for hoja in [(841.89, 595.28), (792.0, 612.0)] {
            for p in [(595.28, 841.89), (841.89, 595.28), (612.0, 792.0), (300.0, 3000.0), (0.0, 0.0)] {
                for (num, der) in [(false, false), (false, true), (true, false), (true, true)] {
                    let s = sitio(hoja, p, p.1, num, der);
                    let x0 = if der { hoja.0 / 2.0 } else { 0.0 };
                    let (w, h) = (p.0.max(1.0) * s.escala, p.1.max(1.0) * s.escala);
                    assert!(s.escala > 0.0 && s.x >= x0 - 1e-6 && s.x + w <= x0 + hoja.0 / 2.0 + 1e-6 && s.y >= -1e-6 && s.y + h <= hoja.1 + 1e-6, "{hoja:?} {p:?} {s:?}");
                }
            }
        }
    }
}
