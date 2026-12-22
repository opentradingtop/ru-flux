//! SHA-1 y SHA-256 (las sumas que usa Alpine) y base64.
use alloc::string::String;
use alloc::vec::Vec;

/// Lo común de las dos: juntar bloques de 64 bytes y el relleno del final.
struct Bloques { b: [u8; 64], n: usize, total: u64 }
impl Bloques {
    const fn nuevo() -> Bloques { Bloques { b: [0; 64], n: 0, total: 0 } }
    fn mas(&mut self, mut d: &[u8], mut f: impl FnMut(&[u8; 64])) {
        self.total += d.len() as u64;
        if self.n > 0 {
            let c = d.len().min(64 - self.n);
            self.b[self.n..self.n + c].copy_from_slice(&d[..c]);
            self.n += c;
            d = &d[c..];
            if self.n < 64 {
                return;
            }
            f(&self.b);
            self.n = 0;
        }
        let (enteros, resto) = d.as_chunks::<64>();
        for x in enteros {
            f(x);
        }
        self.b[..resto.len()].copy_from_slice(resto);
        self.n = resto.len();
    }
    fn fin(&mut self, mut f: impl FnMut(&[u8; 64])) {
        let bits = self.total * 8;
        self.b[self.n] = 0x80;
        self.b[self.n + 1..].fill(0);
        if self.n >= 56 {
            f(&self.b);
            self.b.fill(0);
        }
        self.b[56..].copy_from_slice(&bits.to_be_bytes());
        f(&self.b);
    }
}
fn palabras<const N: usize>(b: &[u8; 64]) -> [u32; N] {
    let mut w = [0; N];
    for (x, c) in w.iter_mut().zip(b.as_chunks::<4>().0) {
        *x = u32::from_be_bytes(*c);
    }
    w
}

pub struct Sha1 { h: [u32; 5], q: Bloques }
impl Default for Sha1 {
    fn default() -> Self { Sha1 { h: [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0], q: Bloques::nuevo() } }
}
impl Sha1 {
    pub fn mas(&mut self, d: &[u8]) { let h = &mut self.h; self.q.mas(d, |b| sha1_bloque(h, b)); }
    pub fn fin(mut self) -> [u8; 20] {
        let h = &mut self.h;
        self.q.fin(|b| sha1_bloque(h, b));
        let mut o = [0; 20];
        for (c, x) in o.as_chunks_mut::<4>().0.iter_mut().zip(self.h) {
            *c = x.to_be_bytes();
        }
        o
    }
    pub fn de(d: &[u8]) -> [u8; 20] { let mut s = Sha1::default(); s.mas(d); s.fin() }
}
fn sha1_bloque(h: &mut [u32; 5], b: &[u8; 64]) {
    let mut w: [u32; 80] = palabras(b);
    for i in 16..80 {
        w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
    }
    let [mut a, mut c, mut d, mut e, mut g] = *h;
    for (i, x) in w.iter().enumerate() {
        let (f, k) = match i / 20 {
            0 => (c & d | !c & e, 0x5A827999),
            1 => (c ^ d ^ e, 0x6ED9EBA1),
            2 => (c & d | c & e | d & e, 0x8F1BBCDC),
            _ => (c ^ d ^ e, 0xCA62C1D6u32),
        };
        let t = a.rotate_left(5).wrapping_add(f).wrapping_add(g).wrapping_add(k).wrapping_add(*x);
        (g, e, d, c, a) = (e, d, c.rotate_left(30), a, t);
    }
    for (x, y) in h.iter_mut().zip([a, c, d, e, g]) {
        *x = x.wrapping_add(y);
    }
}

pub struct Sha256 { h: [u32; 8], q: Bloques }
impl Default for Sha256 {
    fn default() -> Self {
        Sha256 { h: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], q: Bloques::nuevo() }
    }
}
impl Sha256 {
    pub fn mas(&mut self, d: &[u8]) { let h = &mut self.h; self.q.mas(d, |b| sha256_bloque(h, b)); }
    pub fn fin(mut self) -> [u8; 32] {
        let h = &mut self.h;
        self.q.fin(|b| sha256_bloque(h, b));
        let mut o = [0; 32];
        for (c, x) in o.as_chunks_mut::<4>().0.iter_mut().zip(self.h) {
            *c = x.to_be_bytes();
        }
        o
    }
    pub fn de(d: &[u8]) -> [u8; 32] { let mut s = Sha256::default(); s.mas(d); s.fin() }
}
/// Las constantes: la parte fraccionaria de la raíz cúbica de los 64 primeros primos.
const K: [u32; 64] = {
    let (mut k, mut n, mut p) = ([0u32; 64], 0, 2u128);
    while n < 64 {
        let mut d = 2;
        while d * d <= p && p % d != 0 {
            d += 1;
        }
        if d * d > p {
            // el mayor r con r^3 <= p * 2^96: la raíz cúbica de p con 32 bits detrás de la coma
            let (mut r, mut bit) = (0u128, 1u128 << 35);
            while bit > 0 {
                let t = r | bit;
                if t * t * t <= p << 96 {
                    r = t;
                }
                bit >>= 1;
            }
            k[n] = r as u32;
            n += 1;
        }
        p += 1;
    }
    k
};
fn sha256_bloque(h: &mut [u32; 8], b: &[u8; 64]) {
    let mut w: [u32; 64] = palabras(b);
    for i in 16..64 {
        let (x, y) = (w[i - 15], w[i - 2]);
        let (s0, s1) = (x.rotate_right(7) ^ x.rotate_right(18) ^ x >> 3, y.rotate_right(17) ^ y.rotate_right(19) ^ y >> 10);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let mut v = *h;
    for i in 0..64 {
        let [a, b, c, d, e, f, g, z] = v;
        let t1 = z
            .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
            .wrapping_add(e & f ^ !e & g)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let t2 = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add(a & b ^ a & c ^ b & c);
        v = [t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g];
    }
    for (x, y) in h.iter_mut().zip(v) {
        *x = x.wrapping_add(y);
    }
}

pub fn de_base64(s: &str) -> Option<Vec<u8>> {
    let (mut o, mut v, mut n) = (Vec::new(), 0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let x = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        v = v << 6 | x as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            o.push((v >> n) as u8);
        }
    }
    Some(o)
}
pub fn hex(b: &[u8]) -> String {
    let mut s = String::new();
    for x in b {
        for y in [x >> 4, x & 15] {
            s.push(char::from_digit(y as u32, 16).unwrap_or('0'));
        }
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn sumas_conocidas() {
        assert_eq!(hex(&Sha1::de(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(hex(&Sha1::de(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(&Sha256::de(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(&Sha256::de(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        // de una vez y a trozos de cualquier tamaño, lo mismo
        let t: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
        for paso in [1, 3, 55, 56, 63, 64, 65, 200] {
            let (mut a, mut b) = (Sha1::default(), Sha256::default());
            for c in t.chunks(paso) {
                a.mas(c);
                b.mas(c);
            }
            assert_eq!((a.fin(), b.fin()), (Sha1::de(&t), Sha256::de(&t)));
        }
    }
    #[test]
    fn base64() {
        assert_eq!(de_base64("UnUgRmx1eA==").unwrap(), b"Ru Flux");
        assert_eq!(de_base64("+NpOzWsLJKE6StTmKk0gjGuFwEs=").unwrap().len(), 20);
        assert!(de_base64("a*b").is_none());
    }
}
