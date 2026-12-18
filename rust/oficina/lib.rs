//! Lo que comparten el Escritor, la Hoja y Presentar: las letras TrueType del sistema y cómo dibujarlas suavizadas, ZIP y
//! XML (para DOCX, XLSX, PPTX y los de OpenDocument). Sin `unsafe` y sin nada de fuera; se prueba en el Mac.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
extern crate alloc;
pub mod dibujo;
pub mod encoger;
pub mod letras;
pub mod mates;
pub mod ttf;
pub mod xml;
pub mod zip;
#[cfg(test)]
mod pruebas;
