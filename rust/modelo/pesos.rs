//! Los pesos vienen comprimidos: cada número ocupa entre 4 y 8 bits, en bloques que comparten una escala. Aquí está cómo son
//! esos bloques y la única cuenta que importa: multiplicar una fila de pesos por un vector y sumar. En eso se va casi todo el
//! tiempo, así que en los procesadores de Intel y AMD va de 16 en 16 números (SSSE3, lo tienen todos desde 2008).
use crate::mates::de_medio;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo { F32, F16, BF16, Q4, Q8, Q4K, Q5K, Q6K }
impl Tipo {
    /// Los números con los que se escriben en el archivo.
    pub fn de(n: u32) -> Option<Tipo> {
        Some(match n {
            0 => Tipo::F32,
            1 => Tipo::F16,
            2 => Tipo::Q4,
            8 => Tipo::Q8,
            12 => Tipo::Q4K,
            13 => Tipo::Q5K,
            14 => Tipo::Q6K,
            30 => Tipo::BF16,
            _ => return None,
        })
    }
    /// Cuántos números lleva cada bloque, y cuántos bytes ocupa.
    pub const fn bloque(self) -> (usize, usize) {
        match self {
            Tipo::F32 => (1, 4),
            Tipo::F16 | Tipo::BF16 => (1, 2),
            Tipo::Q4 => (32, 18),
            Tipo::Q8 => (32, 34),
            Tipo::Q4K => (256, 144),
            Tipo::Q5K => (256, 176),
            Tipo::Q6K => (256, 210),
        }
    }
    pub const fn bytes(self, n: usize) -> usize {
        let (v, b) = self.bloque();
        n / v * b
    }
}
#[inline]
fn medio(b: &[u8]) -> f32 { de_medio(u16::from_le_bytes([b[0], b[1]])) }

/// Un vector preparado para multiplicarlo por muchas filas: en enteros de 8 bits, con una escala cada 256 números y la suma de
/// cada 16.
#[derive(Default)]
pub struct Entrada { pub f: Vec<f32>, pub q: Vec<i8>, pub escala: Vec<f32>, pub sumas: Vec<i16> }
impl Entrada {
    pub fn pon(&mut self, x: &[f32]) {
        self.f.clear();
        self.f.extend_from_slice(x);
        self.q.clear();
        self.escala.clear();
        self.sumas.clear();
        for t in x.chunks(256) {
            let mayor = t.iter().fold(0f32, |m, v| m.max(v.abs()));
            let (e, inv) = if mayor > 0.0 { (mayor / 127.0, 127.0 / mayor) } else { (0.0, 0.0) };
            self.escala.push(e);
            self.q.extend(t.iter().map(|v| redondea(v * inv)));
        }
        self.sumas.extend(self.q.chunks(16).map(|c| c.iter().map(|v| *v as i16).sum::<i16>()));
    }
}
#[inline]
fn redondea(v: f32) -> i8 { (v + if v < 0.0 { -0.5 } else { 0.5 }) as i32 as i8 }

/// Las 8 escalas y los 8 mínimos de un bloque de 256, de 6 bits cada uno.
fn escalas_k(b: &[u8]) -> ([u8; 8], [u8; 8]) {
    let (mut e, mut m) = ([0; 8], [0; 8]);
    for i in 0..4 {
        e[i] = b[i] & 63;
        m[i] = b[i + 4] & 63;
        e[i + 4] = b[i + 8] & 15 | b[i] >> 6 << 4;
        m[i + 4] = b[i + 8] >> 4 | b[i + 4] >> 6 << 4;
    }
    (e, m)
}
/// Los 256 números de un bloque, sin escala.
fn enteros(t: Tipo, b: &[u8], o: &mut [u8; 256]) {
    match t {
        Tipo::Q4K => for (q, o) in b[16..144].chunks_exact(32).zip(o.chunks_exact_mut(64)) {
            for i in 0..32 {
                o[i] = q[i] & 15;
                o[i + 32] = q[i] >> 4;
            }
        },
        Tipo::Q5K => {
            let alto = &b[16..48];
            for (k, (q, o)) in b[48..176].chunks_exact(32).zip(o.chunks_exact_mut(64)).enumerate() {
                for i in 0..32 {
                    o[i] = q[i] & 15 | (alto[i] >> (2 * k) & 1) << 4;
                    o[i + 32] = q[i] >> 4 | (alto[i] >> (2 * k + 1) & 1) << 4;
                }
            }
        }
        _ => for (k, o) in o.chunks_exact_mut(128).enumerate() {
            let (q, alto) = (&b[k * 64..k * 64 + 64], &b[128 + k * 32..160 + k * 32]);
            for i in 0..32 {
                o[i] = q[i] & 15 | (alto[i] & 3) << 4;
                o[i + 32] = q[i + 32] & 15 | (alto[i] >> 2 & 3) << 4;
                o[i + 64] = q[i] >> 4 | (alto[i] >> 4 & 3) << 4;
                o[i + 96] = q[i + 32] >> 4 | (alto[i] >> 6) << 4;
            }
        },
    }
}
/// Una fila entera en números normales.
pub fn abre(t: Tipo, b: &[u8], o: &mut [f32]) {
    let (n, k) = t.bloque();
    for (b, o) in b.chunks_exact(k).zip(o.chunks_exact_mut(n)) {
        match t {
            Tipo::F32 => o[0] = f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            Tipo::F16 => o[0] = medio(b),
            Tipo::BF16 => o[0] = f32::from_bits((u16::from_le_bytes([b[0], b[1]]) as u32) << 16),
            Tipo::Q4 => {
                let e = medio(b);
                for i in 0..16 {
                    o[i] = e * ((b[i + 2] & 15) as i32 - 8) as f32;
                    o[i + 16] = e * ((b[i + 2] >> 4) as i32 - 8) as f32;
                }
            }
            Tipo::Q8 => {
                let e = medio(b);
                for i in 0..32 {
                    o[i] = e * b[i + 2] as i8 as f32;
                }
            }
            Tipo::Q4K | Tipo::Q5K => {
                let (e, m, (es, mi)) = (medio(b), medio(&b[2..]), escalas_k(&b[4..16]));
                let mut q = [0; 256];
                enteros(t, b, &mut q);
                for i in 0..256 {
                    o[i] = e * es[i / 32] as f32 * q[i] as f32 - m * mi[i / 32] as f32;
                }
            }
            Tipo::Q6K => {
                let e = medio(&b[208..]);
                let mut q = [0; 256];
                enteros(t, b, &mut q);
                for i in 0..256 {
                    o[i] = e * b[192 + i / 16] as i8 as f32 * (q[i] as i32 - 32) as f32;
                }
            }
        }
    }
}

/// Una fila de pesos por un vector. `b` tiene justo los bytes de `x.q.len()` números.
#[inline]
pub fn por(t: Tipo, b: &[u8], x: &Entrada) -> f32 {
    #[cfg(target_arch = "x86_64")]
    if rapido() {
        // SEGURIDAD: se acaba de mirar que el procesador lo tiene.
        return unsafe { intel::por(t, b, x) };
    }
    por_a_mano(t, b, x)
}
/// La misma fila por cuatro vectores.
#[inline]
pub fn por4(t: Tipo, b: &[u8], x: [&Entrada; 4]) -> [f32; 4] {
    #[cfg(target_arch = "x86_64")]
    if matches!(t, Tipo::Q4K | Tipo::Q5K | Tipo::Q6K) && rapido() {
        // SEGURIDAD: se acaba de mirar que el procesador lo tiene.
        return unsafe { intel::por_k(t, b, x) };
    }
    x.map(|x| por(t, b, x))
}
/// Vale para cualquier procesador.
pub fn por_a_mano(t: Tipo, b: &[u8], x: &Entrada) -> f32 {
    let (n, k) = t.bloque();
    if n == 1 {
        return por_decimales(t, b, &x.f);
    }
    let mut s = 0.0;
    for (i, (b, q)) in b.chunks_exact(k).zip(x.q.chunks_exact(n)).enumerate() {
        let e = x.escala[i * n / 256];
        s += e * match t {
            Tipo::Q4 => medio(b) * (0..16).map(|i| ((b[i + 2] & 15) as i32 - 8) * q[i] as i32 + ((b[i + 2] >> 4) as i32 - 8) * q[i + 16] as i32).sum::<i32>() as f32,
            Tipo::Q8 => medio(b) * b[2..].iter().zip(q).map(|(a, b)| *a as i8 as i32 * *b as i32).sum::<i32>() as f32,
            _ => {
                let mut v = [0; 256];
                enteros(t, b, &mut v);
                let suma = |i: usize, n: usize| v[i..i + n].iter().zip(&q[i..i + n]).map(|(a, b)| *a as i32 * *b as i32).sum::<i32>();
                let su = &x.sumas[i * 16..i * 16 + 16];
                if t == Tipo::Q6K {
                    let es = &b[192..208];
                    medio(&b[208..]) * (0..16).map(|j| es[j] as i8 as i32 * (suma(j * 16, 16) - 32 * su[j] as i32)).sum::<i32>() as f32
                } else {
                    let (es, mi) = escalas_k(&b[4..16]);
                    medio(b) * (0..8).map(|j| es[j] as i32 * suma(j * 32, 32)).sum::<i32>() as f32
                        - medio(&b[2..]) * (0..8).map(|j| mi[j] as i32 * (su[2 * j] as i32 + su[2 * j + 1] as i32)).sum::<i32>() as f32
                }
            }
        };
    }
    s
}
fn por_decimales(t: Tipo, b: &[u8], x: &[f32]) -> f32 {
    let mut s = [0f32; 8];
    let k = t.bloque().1;
    for (b, x) in b.chunks(k * 8).zip(x.chunks(8)) {
        let mut v = [0f32; 8];
        abre(t, b, &mut v);
        for i in 0..x.len() {
            s[i] += v[i] * x[i];
        }
    }
    s.iter().sum()
}
/// Dos listas de decimales, multiplicadas y sumadas.
pub fn por_iguales(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0f32; 8];
    for (a, b) in a.chunks(8).zip(b.chunks(8)) {
        for i in 0..a.len().min(b.len()) {
            s[i] += a[i] * b[i];
        }
    }
    s.iter().sum()
}
/// Dos listas de enteros de 8 bits (entre -127 y 127), de 32 en 32 como mucho cada suma.
#[inline]
pub fn por_bytes(a: &[i8], b: &[i8]) -> i32 {
    #[cfg(target_arch = "x86_64")]
    if rapido() {
        // SEGURIDAD: se acaba de mirar que el procesador lo tiene.
        return unsafe { intel::por_bytes(a, b) };
    }
    a.iter().zip(b).map(|(a, b)| *a as i32 * *b as i32).sum()
}

#[cfg(target_arch = "x86_64")]
fn rapido() -> bool {
    use core::sync::atomic::{AtomicU8, Ordering::Relaxed};
    static HAY: AtomicU8 = AtomicU8::new(0);
    match HAY.load(Relaxed) {
        0 => {
            let si = core::arch::x86_64::__cpuid(1).ecx >> 9 & 1 != 0;
            HAY.store(if si { 1 } else { 2 }, Relaxed);
            si
        }
        n => n == 1,
    }
}
#[cfg(target_arch = "x86_64")]
mod intel {
    use super::*;
    use core::arch::x86_64::*;
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn pon(b: &[u8]) -> __m128i {
        let b: &[u8; 16] = b[..16].try_into().unwrap();
        // SEGURIDAD: son 16 bytes, y esta orden no pide que estén alineados.
        unsafe { _mm_loadu_si128(b.as_ptr().cast()) }
    }
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn pon_i(b: &[i8]) -> __m128i {
        let b: &[i8; 16] = b[..16].try_into().unwrap();
        // SEGURIDAD: igual.
        unsafe { _mm_loadu_si128(b.as_ptr().cast()) }
    }
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn suma4(v: __m128i) -> i32 {
        let v = _mm_add_epi32(v, _mm_shuffle_epi32(v, 0b01_00_11_10));
        _mm_cvtsi128_si32(_mm_add_epi32(v, _mm_shuffle_epi32(v, 0b10_11_00_01)))
    }
    #[target_feature(enable = "ssse3")]
    pub fn por_bytes(a: &[i8], b: &[i8]) -> i32 {
        let (mut s, uno) = (_mm_setzero_si128(), _mm_set1_epi16(1));
        let (ra, rb) = (a.chunks_exact(16), b.chunks_exact(16));
        let resto: i32 = ra.remainder().iter().zip(rb.remainder()).map(|(a, b)| *a as i32 * *b as i32).sum();
        for (a, b) in ra.zip(rb) {
            let (a, b) = (pon_i(a), pon_i(b));
            s = _mm_add_epi32(s, _mm_madd_epi16(_mm_maddubs_epi16(_mm_sign_epi8(a, a), _mm_sign_epi8(b, a)), uno));
        }
        suma4(s) + resto
    }
    #[target_feature(enable = "ssse3")]
    pub fn por(t: Tipo, b: &[u8], x: &Entrada) -> f32 {
        let (n, k) = t.bloque();
        let (quince, uno) = (_mm_set1_epi8(15), _mm_set1_epi16(1));
        let mut s = 0.0;
        match t {
            Tipo::Q4 => for (i, (b, q)) in b.chunks_exact(k).zip(x.q.chunks_exact(n)).enumerate() {
                let v = pon(&b[2..]);
                let (ocho, a) = (_mm_set1_epi8(8), _mm_sub_epi8(_mm_and_si128(v, quince), _mm_set1_epi8(8)));
                let c = _mm_sub_epi8(_mm_and_si128(_mm_srli_epi16(v, 4), quince), ocho);
                let (q0, q1) = (pon_i(q), pon_i(&q[16..]));
                let r = _mm_add_epi16(_mm_maddubs_epi16(_mm_sign_epi8(a, a), _mm_sign_epi8(q0, a)), _mm_maddubs_epi16(_mm_sign_epi8(c, c), _mm_sign_epi8(q1, c)));
                s += x.escala[i / 8] * medio(b) * suma4(_mm_madd_epi16(r, uno)) as f32;
            },
            Tipo::Q8 => for (i, (b, q)) in b.chunks_exact(k).zip(x.q.chunks_exact(n)).enumerate() {
                let mut t = _mm_setzero_si128();
                for j in 0..2 {
                    let (a, q) = (pon(&b[2 + 16 * j..]), pon_i(&q[16 * j..]));
                    t = _mm_add_epi32(t, _mm_madd_epi16(_mm_maddubs_epi16(_mm_sign_epi8(a, a), _mm_sign_epi8(q, a)), uno));
                }
                s += x.escala[i / 8] * medio(b) * suma4(t) as f32;
            },
            Tipo::Q4K | Tipo::Q5K | Tipo::Q6K => s = por_k(t, b, [x])[0],
            _ => return por_decimales(t, b, &x.f),
        }
        s
    }
    /// Los bloques de 256, por `N` vectores a la vez: abrir los pesos cuesta casi tanto como multiplicarlos, y así se abren una vez.
    #[target_feature(enable = "ssse3")]
    pub fn por_k<const N: usize>(t: Tipo, b: &[u8], x: [&Entrada; N]) -> [f32; N] {
        let k = t.bloque().1;
        let (quince, tres, cero) = (_mm_set1_epi8(15), _mm_set1_epi8(3), _mm_setzero_si128());
        let mut s = [0.0; N];
        let t6 = t == Tipo::Q6K;
        for (i, b) in b.chunks_exact(k).enumerate() {
            let mut suma = [cero; N];
            // lo que hay que restar sale de las sumas de cada 16; `r` son los 16 factores
            let (e, menos, r);
            if t6 {
                let es = pon(&b[192..]);
                r = [_mm_srai_epi16(_mm_unpacklo_epi8(cero, es), 8), _mm_srai_epi16(_mm_unpackhi_epi8(cero, es), 8)];
                e = medio(&b[208..]);
                menos = 0.0;
                for j in 0..2 {
                    let l = [pon(&b[64 * j..]), pon(&b[64 * j + 16..]), pon(&b[64 * j + 32..]), pon(&b[64 * j + 48..])];
                    let h = [pon(&b[128 + 32 * j..]), pon(&b[144 + 32 * j..])];
                    let une = |bajo: __m128i, alto: __m128i| _mm_or_si128(_mm_and_si128(bajo, quince), _mm_slli_epi16(_mm_and_si128(alto, tres), 4));
                    let v = [
                        une(l[0], h[0]),
                        une(l[1], h[1]),
                        une(l[2], _mm_srli_epi16(h[0], 2)),
                        une(l[3], _mm_srli_epi16(h[1], 2)),
                        une(_mm_srli_epi16(l[0], 4), _mm_srli_epi16(h[0], 4)),
                        une(_mm_srli_epi16(l[1], 4), _mm_srli_epi16(h[1], 4)),
                        une(_mm_srli_epi16(l[2], 4), _mm_srli_epi16(h[0], 6)),
                        une(_mm_srli_epi16(l[3], 4), _mm_srli_epi16(h[1], 6)),
                    ];
                    for (m, v) in v.into_iter().enumerate() {
                        let es = _mm_set1_epi16(b[192 + 8 * j + m] as i8 as i16);
                        for (s, x) in suma.iter_mut().zip(x) {
                            *s = _mm_add_epi32(*s, _mm_madd_epi16(_mm_maddubs_epi16(v, pon_i(&x.q[256 * i + 128 * j + 16 * m..])), es));
                        }
                    }
                }
            } else {
                let (es, mi) = escalas_k(&b[4..16]);
                let mut dobles = [0u8; 16];
                (0..8).for_each(|j| (dobles[2 * j], dobles[2 * j + 1]) = (mi[j], mi[j]));
                let d = pon(&dobles);
                r = [_mm_unpacklo_epi8(d, cero), _mm_unpackhi_epi8(d, cero)];
                e = medio(b);
                menos = medio(&b[2..]);
                let cinco = t == Tipo::Q5K;
                let datos = if cinco { &b[48..176] } else { &b[16..144] };
                for j in 0..4 {
                    let (v0, v1) = (pon(&datos[32 * j..]), pon(&datos[32 * j + 16..]));
                    let mut v = [_mm_and_si128(v0, quince), _mm_and_si128(v1, quince), _mm_and_si128(_mm_srli_epi16(v0, 4), quince), _mm_and_si128(_mm_srli_epi16(v1, 4), quince)];
                    if cinco {
                        let (h0, h1, c) = (pon(&b[16..]), pon(&b[32..]), _mm_cvtsi32_si128(2 * j as i32));
                        let (h0, h1) = (_mm_srl_epi16(h0, c), _mm_srl_epi16(h1, c));
                        let (b0, b1) = (_mm_set1_epi8(1), _mm_set1_epi8(2));
                        v[0] = _mm_or_si128(v[0], _mm_slli_epi16(_mm_and_si128(h0, b0), 4));
                        v[1] = _mm_or_si128(v[1], _mm_slli_epi16(_mm_and_si128(h1, b0), 4));
                        v[2] = _mm_or_si128(v[2], _mm_slli_epi16(_mm_and_si128(h0, b1), 3));
                        v[3] = _mm_or_si128(v[3], _mm_slli_epi16(_mm_and_si128(h1, b1), 3));
                    }
                    let (e0, e1) = (_mm_set1_epi16(es[2 * j] as i16), _mm_set1_epi16(es[2 * j + 1] as i16));
                    for (s, x) in suma.iter_mut().zip(x) {
                        let q: &[i8; 64] = x.q[256 * i + 64 * j..][..64].try_into().unwrap();
                        let a = _mm_add_epi16(_mm_maddubs_epi16(v[0], pon_i(q)), _mm_maddubs_epi16(v[1], pon_i(&q[16..])));
                        let c = _mm_add_epi16(_mm_maddubs_epi16(v[2], pon_i(&q[32..])), _mm_maddubs_epi16(v[3], pon_i(&q[48..])));
                        *s = _mm_add_epi32(*s, _mm_add_epi32(_mm_madd_epi16(a, e0), _mm_madd_epi16(c, e1)));
                    }
                }
            }
            for ((s, x), t) in s.iter_mut().zip(x).zip(suma) {
                let su: &[i16; 16] = x.sumas[16 * i..][..16].try_into().unwrap();
                // SEGURIDAD: son 16 números de 16 bits; esta orden no pide que estén alineados.
                let su = unsafe { [_mm_loadu_si128(su.as_ptr().cast()), _mm_loadu_si128(su.as_ptr().add(8).cast())] };
                let resta = suma4(_mm_add_epi32(_mm_madd_epi16(r[0], su[0]), _mm_madd_epi16(r[1], su[1])));
                // con los de 6 bits se resta en enteros, que es exacto
                let t = suma4(t) - if t6 { 32 * resta } else { 0 };
                *s += x.escala[i] * (e * t as f32 - menos * resta as f32);
            }
        }
        s
    }
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    pub fn azar(s: &mut u64) -> u32 {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        (*s >> 20) as u32
    }
    /// Lo rápido y lo hecho a mano dan lo mismo, y los dos se parecen a la cuenta con decimales.
    #[test]
    fn todas_las_formas() {
        let mut s = 88172645463325252;
        for t in [Tipo::F32, Tipo::F16, Tipo::BF16, Tipo::Q4, Tipo::Q8, Tipo::Q4K, Tipo::Q5K, Tipo::Q6K] {
            for vuelta in 0..60 {
                let n = 256 * (1 + vuelta % 5);
                let mut b: Vec<u8> = (0..t.bytes(n)).map(|_| azar(&mut s) as u8).collect();
                // escalas razonables: medios números entre 0.001 y 1
                let (_, k) = t.bloque();
                for c in b.chunks_exact_mut(k) {
                    let h = |s: &mut u64| (0x1500 + azar(s) % 0x2700) as u16;
                    match t {
                        Tipo::F32 => c.copy_from_slice(&((azar(&mut s) % 2000) as f32 / 1000.0 - 1.0).to_le_bytes()),
                        Tipo::F16 => c.copy_from_slice(&h(&mut s).to_le_bytes()),
                        Tipo::BF16 => c.copy_from_slice(&0x3F20u16.to_le_bytes()),
                        Tipo::Q6K => c[208..].copy_from_slice(&h(&mut s).to_le_bytes()),
                        Tipo::Q4K | Tipo::Q5K => { c[..2].copy_from_slice(&h(&mut s).to_le_bytes()); c[2..4].copy_from_slice(&h(&mut s).to_le_bytes()) }
                        _ => c[..2].copy_from_slice(&h(&mut s).to_le_bytes()),
                    }
                }
                let x: Vec<f32> = (0..n).map(|_| azar(&mut s) as f32 / u32::MAX as f32 * 4096.0 - 0.5).collect();
                let mut e = Entrada::default();
                e.pon(&x);
                let mut v = std::vec![0f32; n];
                abre(t, &b, &mut v);
                let (de_verdad, mano, rapida) = (por_iguales(&v, &x) as f64, por_a_mano(t, &b, &e) as f64, por(t, &b, &e) as f64);
                let talla = v.iter().zip(&x).map(|(a, b)| (a * b).abs() as f64).sum::<f64>().max(1e-9);
                assert!((mano - rapida).abs() / talla < 1e-6, "{t:?}: a mano {mano}, rápida {rapida}");
                let mut otra = Entrada::default();
                otra.pon(&x.iter().rev().copied().collect::<Vec<_>>());
                let cuatro = por4(t, &b, [&e, &otra, &e, &otra]);
                assert!(cuatro[0] as f64 == rapida && cuatro[2] as f64 == rapida && cuatro[1] == por(t, &b, &otra) && cuatro[1] == cuatro[3], "{t:?}: de cuatro en cuatro");
                assert!((de_verdad - mano).abs() / talla < 0.01, "{t:?}: con decimales {de_verdad}, con enteros {mano}");
            }
        }
        for n in [32, 64, 80, 128, 7] {
            let f = |s: &mut u64| (0..n).map(|_| (azar(s) % 255) as i32 as i16 - 127).map(|v| v as i8).collect::<Vec<i8>>();
            let (a, b) = (f(&mut s), f(&mut s));
            assert_eq!(por_bytes(&a, &b), a.iter().zip(&b).map(|(a, b)| *a as i32 * *b as i32).sum::<i32>());
        }
    }
}
