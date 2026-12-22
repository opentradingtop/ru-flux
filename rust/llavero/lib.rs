//! El llavero de contraseñas: el cifrado, las fichas, el generador y lo que entra de otros programas. Sin `unsafe` y con pruebas en el Mac.
#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
#[cfg(test)]
extern crate std;
#[path = "../paquete/sumas.rs"]
#[allow(dead_code)]
mod sumas;
#[path = "../comun/llano.rs"]
mod llano;
#[path = "../comun/tabla.rs"]
mod tabla;
pub mod caja;
pub mod cifra;
pub mod claves;
pub mod csv;
pub mod fichas;
