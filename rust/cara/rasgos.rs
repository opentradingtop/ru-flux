//! Describir una cara con números. La cara ya derecha (`busca::derecha`) se resume en 200: cada uno es una suma de sus trazos con unos pesos
//! aprendidos (`quien.bin`, `tools/pruebas/cara/quien.rs`) para que cambien de una persona a otra y no con la luz o el gesto.
use crate::busca::{derecha, Cara, DERECHA};
use crate::imagen::Gris;
use crate::trazos::por;

/// Lo que ocupa una descripción: un número de -127 a 127 en cada byte.
pub const N: usize = 200;
pub type Rasgos = [u8; N];

/// Lo aprendido: por cada número, los pesos, lo que se resta y la escala.
#[derive(Clone, Copy)]
pub struct Quien<'a> { b: &'a [u8] }
impl<'a> Quien<'a> {
    pub const MIDE: usize = N * (DERECHA + 8);
    pub const fn de(b: &'a [u8]) -> Option<Quien<'a>> { if b.len() == Self::MIDE { Some(Quien { b }) } else { None } }
    pub fn rasgos(&self, t: &[i16; DERECHA]) -> Rasgos {
        let mide = (por(t, t).max(1) as u32).isqrt() as i64;
        let (mut v, mut q) = ([0i64; N], 0i64);
        for (v, f) in v.iter_mut().zip(self.b.chunks_exact(DERECHA + 8)) {
            let (w, r) = f.split_at(DERECHA);
            let s = w.iter().zip(t).fold(0i32, |s, (w, t)| s + (*w as i8) as i32 * *t as i32);
            let [resta, escala] = [0, 4].map(|i| i32::from_le_bytes([r[i], r[i + 1], r[i + 2], r[i + 3]]) as i64);
            *v = ((s as i64 * 4096 / mide - resta) * escala) >> 16;
            q += *v * *v;
        }
        // todas miden lo mismo: 600, que con 200 números da unos 42 a cada uno
        let q = (q as u64).isqrt().max(1) as i64;
        core::array::from_fn(|i| (v[i] * 600 / q).clamp(-127, 127) as i8 as u8)
    }
}
static BYTES: [u8; Quien::MIDE] = *include_bytes!("quien.bin");
pub static QUIEN: Quien = Quien { b: &BYTES };
/// La descripción de la cara `c` de una imagen.
pub fn describe(g: Gris, c: &Cara) -> Rasgos { QUIEN.rasgos(&derecha(g, c)) }
/// Cuánto se parecen dos descripciones, de 0 a 1000. `None`: alguna no mide lo que debe.
pub fn parecido(a: &[u8], b: &[u8]) -> Option<i32> {
    if a.len() != N || b.len() != N {
        return None;
    }
    let por = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| (*a as i8) as i64 * (*b as i8) as i64).sum::<i64>();
    let m = ((por(a, a) * por(b, b)) as u64).isqrt().max(1) as i64;
    Some((por(a, b) * 1000 / m).clamp(0, 1000) as i32)
}
