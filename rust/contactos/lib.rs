//! La libreta de contactos: tarjetas vCard, teléfonos y las tablas de Google y Outlook. Sin `unsafe` y con pruebas en el Mac.
#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
#[cfg(test)]
extern crate std;
#[path = "../comun/llano.rs"]
mod llano;
#[path = "../comun/tabla.rs"]
mod tabla;
pub mod libreta;
pub mod telefono;
pub mod vcard;
pub mod csv;
pub use llano::llano;
