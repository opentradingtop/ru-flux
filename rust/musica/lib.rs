//! Lo que necesita el reproductor de música sin tocar ni la pantalla ni la tarjeta de sonido: reconocer un WAV o un MP3 y saber cuánto dura, leer
//! sus etiquetas, ecualizar, cambiar de frecuencia, medir el espectro, y llevar la biblioteca y la lista. Con pruebas en el Mac (`make rp-musica`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
extern crate alloc;
pub mod biblioteca;
pub mod espectro;
pub mod etiquetas;
pub mod filtro;
pub mod formato;
#[path = "../comun/llano.rs"]
mod llano;
pub mod lista;
pub mod mate;
