//! El Escritor de Ru Flux: un procesador de textos que se ve como quedará en papel. El documento, la edición, las páginas,
//! el dibujo y los formatos (DOCX, ODT, PDF, TXT, Markdown, HTML, RTF). Sin `unsafe`; se prueba en el Mac. La ventana, los
//! menús y los diálogos están en `user/apps/escritor.c`, que llega aquí por `c.rs` (otra pieza, la única con `unsafe`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
extern crate alloc;
pub mod comun;
pub mod doc;
pub mod docx;
pub mod editor;
pub mod maqueta;
pub mod odt;
pub mod pdf;
pub mod pinta;
pub mod texto;
#[cfg(test)]
mod pruebas;
