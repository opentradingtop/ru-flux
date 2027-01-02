//! El lector de huella Validity VFS5011 (138a:0011), de los de deslizar el dedo: qué hay que decirle, cómo manda lo que ve y cómo se hace
//! una imagen con ello. Sin tocar ningún aparato, sin `unsafe`, sin memoria dinámica y sin decimales, que el núcleo no usa; con pruebas en
//! el Mac (`make rust-probar`).
//!
//! El fabricante no publica nada. Cómo funciona se sabe por lo que han averiguado otros; el código es nuestro. Lo que no se puede escribir
//! aquí son las tablas que el lector pide al encenderse: van en un archivo aparte, como el programa de la tarjeta WiFi (`datos`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
pub mod datos;
pub mod guion;
pub mod imagen;
pub mod lineas;
pub mod mentira;
#[cfg(test)]
mod pruebas;
