//! LUMEN sin internet: ejecuta en el procesador del equipo modelos de lenguaje en formato GGUF, los que se comparten en
//! Hugging Face. Motor propio, escrito desde cero: leer el archivo (`gguf`), los pesos comprimidos (`pesos`), partir el texto
//! en fichas (`fichas`), la red (`red`), la conversación (`charla`) y saber de antemano si un modelo cabe y a qué velocidad irá
//! (`cabe`). No usa la gráfica. No depende del sistema: se prueba en el Mac con modelos de verdad (`tools/pruebas/modelo`).
//! Lo que ve LUMEN, que está en C, es `rust/modelo/c.rs`.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
pub mod cabe;
pub mod charla;
pub mod cuadrilla;
pub mod fichas;
pub mod gguf;
pub mod mates;
pub mod pesos;
pub mod red;

/// Lo que puede fallar, para decirlo con palabras en LUMEN.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Error {
    /// No se pudo leer, o el archivo está cortado.
    Lectura = 1,
    /// No es un GGUF, o está mal hecho.
    Formato = 2,
    /// Es de un tipo de red que aún no se sabe ejecutar.
    OtroTipo = 3,
    /// Los pesos están comprimidos de una forma que no se sabe leer.
    OtrosPesos = 4,
    /// No hay memoria bastante.
    Memoria = 5,
    /// Lo ha parado el usuario.
    Parado = 6,
}
