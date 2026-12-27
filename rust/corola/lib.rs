//! Corola: el motor que enseña una aplicación hecha en HTML como un programa del sistema, sin navegador.
//! Lee el HTML y el CSS, coloca, pinta y anima; el JavaScript lo pone Colibrí desde fuera (ver c.rs).
#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod anima;
pub mod arma;
pub mod base;
pub mod caja;
pub mod calcula;
pub mod campo;
pub mod camino;
pub mod css;
pub mod doc;
pub mod dom;
pub mod edita;
pub mod estilo;
pub mod flota;
pub mod foto;
pub mod instala;
pub mod fuentes;
pub mod html;
pub mod js;
pub mod lienzo;
pub mod lista;
pub mod pinta;
pub mod props;
pub mod rejilla;
pub mod sonido;
pub mod svg;

/// El idioma de lo que escribe el propio motor (botones de archivo, fechas, calendario): 0 español, 1 inglés, 2 alemán.
static IDIOMA: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
pub fn pon_idioma(n: u8) { IDIOMA.store(n.min(2), core::sync::atomic::Ordering::Relaxed); }
pub fn idioma() -> u8 { IDIOMA.load(core::sync::atomic::Ordering::Relaxed) }
pub fn di(t: [&'static str; 3]) -> &'static str { t[idioma() as usize] }
