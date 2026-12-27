//! El WiFi de los MacBook de 2008 a 2010: la tarjeta Broadcom BCM4322. Aquí está todo lo que se puede pensar sin tocar la máquina
//! (encender su radio, ajustarla, cómo van las tramas); quien la toca es el núcleo, en `nucleo/brcm.rs`.
#![no_std]
#![forbid(unsafe_code)]
#[cfg(test)]
extern crate std;

/// Si se sabe llevar la tarjeta con esos números de PCI: las dos son la BCM4322 (la segunda, solo de 2,4 GHz).
pub fn se_sabe(fabricante: u16, aparato: u16) -> bool {
    fabricante == 0x14e4 && matches!(aparato, 0x432b | 0x432c)
}

mod calibra;
mod curva;
#[cfg(test)]
mod pruebas;
pub mod memoria;
mod potencia;
pub mod programa;
pub mod radio;
pub mod ritmo;
mod tablas;
pub mod tramas;
