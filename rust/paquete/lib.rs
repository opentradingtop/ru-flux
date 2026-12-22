//! Poner al día un programa de Linux empaquetado (`.zpk`) sin salir de Ru Flux: con los paquetes de Alpine Linux, que es de
//! donde salió, y sin tocar los datos del usuario, que no están en el paquete. Se comprueba la firma del índice (`indice`), con
//! él cada paquete descargado (`apk`), y se escribe un `.zpk` nuevo (`rehace`) en el que lo que no cambia se copia tal cual.
//! Escrito desde cero; no depende del sistema y se prueba en el Mac (`tools/pruebas/paquete`). Lo que ve el programa «Actualizar
//! Firefox», que está en C (`user/apps/renueva.c`), es `rust/paquete/c.rs`.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
pub mod apk;
pub mod indice;
pub mod infla;
pub mod lz4;
pub mod rehace;
pub mod sumas;
pub mod tar;
pub mod zpk;

/// Lo que puede fallar, para decirlo con palabras.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Error {
    /// No se pudo leer, o el archivo está cortado.
    Lectura = 1,
    /// No se pudo escribir (el disco está lleno o falla).
    Escritura = 2,
    /// No es lo que se esperaba, o Alpine ha cambiado la forma de sus paquetes.
    Formato = 3,
    /// La firma no es de Alpine.
    Firma = 4,
    /// La descarga no coincide con lo que dice el índice.
    Suma = 5,
    /// Un paquete necesita otro que no está en el índice.
    Falta = 6,
    /// Lo ha parado el usuario.
    Parado = 7,
}
pub type Res<T> = Result<T, Error>;

/// De donde se lee: un archivo del disco, o la memoria en las pruebas.
pub trait Lee {
    fn lee(&mut self, desde: u64, b: &mut [u8]) -> bool;
    fn largo(&self) -> u64;
}
/// A donde se escribe, seguido; `en` corrige algo que ya se escribió.
pub trait Escribe {
    fn pon(&mut self, b: &[u8]) -> bool;
    fn en(&mut self, desde: u64, b: &[u8]) -> bool;
}
