//! Comprimir con deflate (lo que usan ZIP, PNG y PDF): repeticiones de hasta 32 KB atrás y los códigos fijos. No comprime
//! tanto como zlib, pero le anda cerca en texto y XML, y es corto y seguro.
use alloc::vec::Vec;

const LARGO: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LARGO_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

struct Bits {
    o: Vec<u8>,
    acc: u64,
    n: u32,
}
impl Bits {
    /// `n` bits, el menos significativo primero.
    fn pon(&mut self, v: u32, n: u32) {
        self.acc |= (v as u64) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.o.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// Un código de Huffman: se escribe empezando por el bit más significativo.
    fn codigo(&mut self, c: u32, n: u32) {
        let mut r = 0;
        for i in 0..n {
            r |= ((c >> i) & 1) << (n - 1 - i);
        }
        self.pon(r, n);
    }
    fn literal(&mut self, v: u32) {
        match v {
            0..=143 => self.codigo(0x30 + v, 8),
            144..=255 => self.codigo(0x190 + v - 144, 9),
            256..=279 => self.codigo(v - 256, 7),
            _ => self.codigo(0xC0 + v - 280, 8),
        }
    }
    fn copia(&mut self, largo: usize, dist: usize) {
        let i = LARGO.iter().rposition(|b| *b as usize <= largo).unwrap_or(0);
        self.literal(257 + i as u32);
        self.pon((largo - LARGO[i] as usize) as u32, LARGO_EXTRA[i] as u32);
        let k = DIST.iter().rposition(|b| *b as usize <= dist).unwrap_or(0);
        self.codigo(k as u32, 5);
        self.pon((dist - DIST[k] as usize) as u32, DIST_EXTRA[k] as u32);
    }
}

/// Deflate sin cabecera (para ZIP).
pub fn deflate(d: &[u8]) -> Vec<u8> {
    const VENTANA: usize = 32768;
    const HASH: usize = 1 << 15;
    let mut b = Bits { o: Vec::with_capacity(d.len() / 2 + 16), acc: 0, n: 0 };
    b.pon(1, 1); // último bloque
    b.pon(1, 2); // códigos fijos
    let mut cabeza = alloc::vec![usize::MAX; HASH];
    let mut prev = alloc::vec![usize::MAX; VENTANA];
    let hash = |i: usize| -> usize { ((d[i] as usize) << 10 ^ (d[i + 1] as usize) << 5 ^ d[i + 2] as usize) & (HASH - 1) };
    let mut i = 0;
    let mete = |i: usize, cabeza: &mut Vec<usize>, prev: &mut Vec<usize>| {
        if i + 2 < d.len() {
            let h = hash(i);
            prev[i % VENTANA] = cabeza[h];
            cabeza[h] = i;
        }
    };
    while i < d.len() {
        let mut mejor = (0usize, 0usize);
        if i + 2 < d.len() {
            let mut j = cabeza[hash(i)];
            let mut intentos = 48;
            let max = (d.len() - i).min(258);
            while j != usize::MAX && i - j <= VENTANA && intentos > 0 && j < i {
                if d[j + mejor.0.min(max - 1)] == d[i + mejor.0.min(max - 1)] {
                    let mut k = 0;
                    while k < max && d[j + k] == d[i + k] {
                        k += 1;
                    }
                    if k > mejor.0 {
                        mejor = (k, i - j);
                        if k == max {
                            break;
                        }
                    }
                }
                let siguiente = prev[j % VENTANA];
                if siguiente == usize::MAX || siguiente >= j {
                    break;
                }
                j = siguiente;
                intentos -= 1;
            }
        }
        if mejor.0 >= 3 {
            b.copia(mejor.0, mejor.1);
            for k in i..i + mejor.0 {
                mete(k, &mut cabeza, &mut prev);
            }
            i += mejor.0;
        } else {
            b.literal(d[i] as u32);
            mete(i, &mut cabeza, &mut prev);
            i += 1;
        }
    }
    b.literal(256);
    if b.n > 0 {
        b.o.push(b.acc as u8);
    }
    b.o
}

/// Con la cabecera y la suma de zlib (para PDF y PNG).
pub fn zlib(d: &[u8]) -> Vec<u8> {
    let mut o = alloc::vec![0x78, 0x01];
    o.extend(deflate(d));
    let (mut a, mut b) = (1u32, 0u32);
    for c in d.chunks(5552) {
        for x in c {
            a += *x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    o.extend_from_slice(&((b << 16) | a).to_be_bytes());
    o
}
