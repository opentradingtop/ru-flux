//! PDF hecho aquí desde cero, sin bibliotecas de fuera: leer un PDF, rellenar sus formularios, escribir y firmar encima, y
//! guardarlo añadiendo los cambios al final (el original queda intacto dentro, como hace Acrobat). Es el primer trozo del
//! PDF que pasa a Rust; dibujar las páginas sigue siendo cosa de `user/lib/zpdf.c`.
//!
//! Sin `unsafe`. Se prueba en el Mac (`make rust-probar`), y lo que guarda se comprueba además con PDFKit, el motor de
//! Vista Previa (`tools/pruebas/pdf/prueba.sh`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
extern crate alloc;
pub mod anchos;
pub mod documento;
pub mod escribir;
pub mod firma;
pub mod formulario;
pub mod inflar;
pub mod notas;
pub mod objeto;
pub mod texto;
#[cfg(test)]
mod pruebas;

pub use documento::Documento;
