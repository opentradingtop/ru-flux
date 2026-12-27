//! Los protocolos USB, sin tocar ningún aparato: qué dice un dispositivo de sí mismo, qué cuentan teclados, ratones y mandos,
//! cómo se habla con los discos, las tarjetas de red y los puertos serie. Todo lo que llega del cable puede venir mal, así que
//! aquí no hay `unsafe` ni accesos sin comprobar. Se prueba en el Mac (`make rust-probar`), y los teclados y ratones, además,
//! contra el código en C. El enlace con los controladores está en `rust/nucleo/usb/`.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
pub mod apple;
pub mod descriptores;
pub mod disco;
pub mod hid;
pub mod red;
pub mod serie;
pub mod termios;
pub mod v4l2;
pub mod video;

/// Una orden de control: lo que va en los 8 bytes del principio.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Orden { pub tipo: u8, pub que: u8, pub valor: u16, pub indice: u16 }
impl Orden {
    pub const fn nueva(tipo: u8, que: u8, valor: u16, indice: u16) -> Self { Orden { tipo, que, valor, indice } }
    /// Los datos vienen del aparato.
    pub fn entra(&self) -> bool { self.tipo & 0x80 != 0 }
    pub fn bytes(&self, n: u16) -> [u8; 8] {
        let ([v0, v1], [i0, i1], [n0, n1]) = (self.valor.to_le_bytes(), self.indice.to_le_bytes(), n.to_le_bytes());
        [self.tipo, self.que, v0, v1, i0, i1, n0, n1]
    }
}

/// Qué ha pasado con una transferencia que no ha ido bien.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fallo {
    /// El aparato ya no está.
    Ido,
    /// No ha contestado a tiempo.
    Tarde,
    /// El aparato dice que no (o que espere a que se le quite la parada).
    Parado,
    /// Errores en el cable.
    Cable,
    /// Lo pedido no cabe o no tiene sentido.
    Malo,
}
pub type Resultado<T> = Result<T, Fallo>;

/// Por donde se mandan las órdenes de control. La hace el núcleo; en las pruebas, un aparato de mentira.
pub trait Control {
    /// Manda la orden con esos datos.
    fn manda(&mut self, o: Orden, datos: &[u8]) -> Resultado<()>;
    /// Manda la orden y deja en `datos` lo que conteste; devuelve cuánto.
    fn pide(&mut self, o: Orden, datos: &mut [u8]) -> Resultado<usize>;
}

/// Entero de 16 o 32 bits en un sitio; si no llega, cero.
pub(crate) fn u16_en(b: &[u8], i: usize) -> u16 { b.get(i..i + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]])) }
pub(crate) fn u32_en(b: &[u8], i: usize) -> u32 { b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])) }

/// Lista corta de tamaño fijo. Lo que no cabe se queda fuera.
#[derive(Clone, Copy)]
pub struct Lista<T: Copy, const N: usize> { v: [Option<T>; N], n: usize }
impl<T: Copy, const N: usize> Lista<T, N> {
    pub const fn nueva() -> Self { Lista { v: [None; N], n: 0 } }
    pub fn pon(&mut self, t: T) -> bool {
        let cabe = self.n < N;
        if cabe {
            self.v[self.n] = Some(t);
            self.n += 1;
        }
        cabe
    }
    pub fn cuantos(&self) -> usize { self.n }
    pub fn iter(&self) -> impl Iterator<Item = &T> { self.v.iter().flatten() }
    pub fn ultimo(&mut self) -> Option<&mut T> { self.n.checked_sub(1).and_then(|i| self.v[i].as_mut()) }
}
