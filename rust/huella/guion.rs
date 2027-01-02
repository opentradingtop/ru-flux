//! Lo que hay que decirle al lector, y lo que contesta. Tiene tres canales: por uno van las órdenes y las tablas, por otro llegan las
//! respuestas y por el tercero, los datos (también las líneas de la huella).
use crate::datos::{Datos, PREPARA as P};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paso {
    /// Una orden de un byte.
    Orden(u8),
    /// Una tabla del archivo.
    Tabla(u8),
    /// Tiene que contestar que bien: dos ceros.
    Bien,
    /// Contesta algo, de este tamaño como mucho, que da igual lo que sea.
    Algo(u16),
    /// Manda datos que no hacen falta.
    Sobra(u32),
}
use Paso::*;

/// Al empezar a usarlo.
pub const INICIO: &[Paso] = &[
    Orden(0x01), Algo(64),
    Orden(0x19), Algo(64), Algo(64),
    Tabla(0), Algo(64),
    Tabla(1), Algo(64),
    Tabla(2), Bien,
    Orden(0x01), Algo(64),
    Orden(0x1A), Bien,
    Tabla(3), Bien,
    Tabla(4), Bien, Sobra(256), Sobra(64),
    Orden(0x1A), Bien,
    Tabla(5), Bien,
    Orden(0x01), Algo(64),
    Tabla(6), Bien, Sobra(17216), Sobra(32),
    Tabla(7), Bien, Sobra(45056),
    Tabla(8), Bien, Sobra(16896),
    Tabla(9), Bien, Sobra(4928),
    Tabla(10), Bien, Sobra(5632),
    Tabla(11), Bien, Sobra(5632),
    Tabla(12), Bien, Sobra(3328), Sobra(64),
    Tabla(13), Bien,
    Orden(0x1A), Bien,
    Tabla(3), Bien,
    Tabla(14), Bien, Sobra(4800),
    Orden(0x1A), Bien,
    Tabla(2), Bien,
    Orden(0x27), Algo(64),
    Orden(0x1A), Bien,
    Tabla(15), Bien,
    Tabla(16), Algo(2368), Algo(64), Sobra(4800),
    Tabla(17), Bien,
    Tabla(18), Bien,
];
/// Antes de cada lectura. La primera orden para la que hubiera, y el lector manda lo que le quedaba.
pub const LECTURA: &[Paso] = &[
    Orden(0x04), Sobra(64), Sobra(84032), Bien,
    Orden(0x1A), Bien,
    Tabla(P), Bien,
    Orden(0x1A), Bien,
    Tabla(P + 1), Bien,
    Tabla(P + 2), Algo(2368), Algo(64), Sobra(4800),
    Tabla(P + 3), Bien,
    Tabla(P + 4), Bien,
];
/// Lo más que se recibe de una vez.
pub const MAYOR: usize = 84032;

/// Los tres canales. Al recibir, `None` es que no ha llegado nada a tiempo.
pub trait Cable {
    type Fallo: Copy + core::fmt::Debug;
    fn manda(&mut self, d: &[u8]) -> Result<(), Self::Fallo>;
    /// Espera algo de `n` bytes como mucho: cuánto ha llegado, y lo primero.
    fn recibe(&mut self, datos: bool, n: usize) -> Result<Option<(usize, [u8; 2])>, Self::Fallo>;
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mal<F> {
    Cable(F),
    /// No contesta.
    Callado,
    /// Contesta otra cosa: cuántos bytes, y los dos primeros.
    DiceNo(usize, [u8; 2]),
    /// Al archivo le falta una tabla.
    SinTabla,
}
/// Sigue un guion. Si algo sale mal, en qué paso (desde 1) y qué. Los datos que sobran y no llegan solo se cuentan: es lo que devuelve si
/// todo va bien.
pub fn sigue<C: Cable>(c: &mut C, d: &Datos, guion: &[Paso]) -> Result<usize, (usize, Mal<C::Fallo>)> {
    let mut sin_llegar = 0;
    for (i, p) in guion.iter().enumerate() {
        let r = match *p {
            Orden(o) => c.manda(&[o]).map_err(Mal::Cable),
            Tabla(t) => d.tabla(t).ok_or(Mal::SinTabla).and_then(|t| c.manda(t).map_err(Mal::Cable)),
            Bien | Algo(_) => match c.recibe(false, if let Algo(n) = *p { n as usize } else { 64 }) {
                Ok(Some((2, [0, 0]))) => Ok(()),
                Ok(Some((n, v))) => if *p == Bien { Err(Mal::DiceNo(n, v)) } else { Ok(()) },
                Ok(None) => Err(Mal::Callado),
                Err(e) => Err(Mal::Cable(e)),
            },
            Sobra(n) => match c.recibe(true, n as usize) {
                Ok(v) => { sin_llegar += v.is_none() as usize; Ok(()) }
                Err(e) => Err(Mal::Cable(e)),
            },
        };
        r.map_err(|e| (i + 1, e))?;
    }
    Ok(sin_llegar)
}
