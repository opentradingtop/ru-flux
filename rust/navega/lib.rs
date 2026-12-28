//! Lo que piensa Flamboyán, el navegador: qué se ha escrito en la barra, las direcciones, el historial, los marcadores y por dónde ha pasado cada pestaña.
//! Sin `unsafe`, sin ventanas y con pruebas (`make rust-probar`). La ventana está en `rust/programas/flamboyan.rs`.
#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
#[cfg(test)]
extern crate std;
#[path = "../comun/llano.rs"]
mod llano;
pub mod ajustes;
pub mod barra;
pub mod direccion;
pub mod historia;
pub mod marcadores;
pub mod recorrido;
pub mod sesion;
pub use llano::llano;

/// Un campo de los archivos: sin tabuladores ni saltos de línea.
pub(crate) fn campo(s: &str) -> alloc::string::String { s.chars().map(|c| if c < ' ' { ' ' } else { c }).collect() }
/// Lo que se escribe dentro de una página.
pub fn escapa(s: &str) -> alloc::string::String {
    let mut o = alloc::string::String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c { '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"), '"' => o.push_str("&quot;"), '\'' => o.push_str("&#39;"), _ => o.push(c) }
    }
    o
}
