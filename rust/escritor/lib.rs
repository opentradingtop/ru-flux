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

/// El idioma de lo que escribe el propio Escritor en la hoja: 0 español, 1 inglés, 2 alemán.
static IDIOMA: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
pub fn pon_idioma(n: u8) { IDIOMA.store(n.min(2), core::sync::atomic::Ordering::Relaxed); }
/// El letrero de un hueco para firmar.
pub(crate) fn letrero_firma(nombre: &str) -> alloc::string::String {
    let f = ["Firma", "Signature", "Unterschrift"][IDIOMA.load(core::sync::atomic::Ordering::Relaxed) as usize];
    if nombre.is_empty() { f.into() } else { alloc::format!("{f}: {nombre}") }
}
#[cfg(test)]
mod pruebas;
