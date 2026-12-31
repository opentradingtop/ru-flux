//! El librillo para el diálogo Imprimir, que todavía está en C (`user/lib/zprint.c`).
#![no_std]
use ru_librillo::{cara, caras, sitio, Pasada};
extern crate ru_programa;

/// Igual que en `user/lib/zprint.h`: 0, todo; 1, los anversos; 2, los dorsos; 3, los dorsos empezando por la última hoja.
fn pasada(p: i32) -> Pasada {
    match p { 1 => Pasada::Anversos, 2 => Pasada::Dorsos { al_reves: false }, 3 => Pasada::Dorsos { al_reves: true }, _ => Pasada::Todo }
}
#[unsafe(no_mangle)]
extern "C" fn librillo_caras(paginas: i32, p: i32) -> i32 { caras(paginas.max(0) as u32, pasada(p)) as i32 }
/// Las dos páginas de la cara `i`, la izquierda en los 16 bits de arriba y la derecha en los de abajo (0, en blanco).
#[unsafe(no_mangle)]
extern "C" fn librillo_cara(paginas: i32, p: i32, i: i32) -> u32 {
    cara(paginas.clamp(0, 0xFFFF) as u32, pasada(p), i.max(0) as u32).map_or(0, |c| c.izquierda << 16 | c.derecha)
}
/// Escala, x e y de la página en su mitad.
/// # Safety
/// `o` tiene sitio para tres números.
#[unsafe(no_mangle)]
unsafe extern "C" fn librillo_sitio(hw: f64, hh: f64, pw: f64, ph: f64, escrito: f64, numera: i32, derecha: i32, o: *mut f64) {
    let s = sitio((hw, hh), (pw, ph), escrito, numera != 0, derecha != 0);
    // SEGURIDAD: lo asegura quien llama.
    unsafe { o.cast::<[f64; 3]>().write([s.escala, s.x, s.y]) }
}
