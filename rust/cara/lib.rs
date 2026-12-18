//! Reconocer una cara, hecho aquí desde cero y sin tocar ningún aparato: encontrarla en la imagen de la cámara, describirla con números
//! y decir cuánto se parecen dos descripciones. No es una red neuronal: son sumas con unos pesos, aprendidos una vez en el Mac con dos
//! colecciones de fotos hechas para investigar (`tools/pruebas/cara`). Aquí solo están esos pesos, ninguna foto. Sin `unsafe`, sin memoria
//! dinámica y sin decimales, que el núcleo no usa; con pruebas en el Mac (`make rust-probar`).
//!
//! Sirve para no tener que escribir el PIN, no para sustituirlo: una cámara corriente no ve el relieve, y una foto buena puede engañarla.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
pub mod alta;
pub mod busca;
pub mod ficha;
pub mod imagen;
pub mod mirada;
pub mod parpadeo;
pub mod rasgos;
pub mod trazos;
#[cfg(test)]
mod mentira;
#[cfg(test)]
mod pruebas;
