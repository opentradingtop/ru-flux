//! WiFi: lo que no depende de la tarjeta. El cifrado de WPA2, el índice del firmware de Intel, las órdenes de su programa,
//! las tramas 802.11, el saludo de las claves y la estación que entra en una red y se queda. Sin `unsafe` y con pruebas en el
//! Mac; la parte que toca la tarjeta está en `rust/nucleo/wifi.rs`.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod cifra;
pub mod estado;
pub mod firmware;
pub mod modelos;
pub mod ordenes;
pub mod ordenes7;
pub mod simulada;
pub mod tramas;
pub mod wpa;
