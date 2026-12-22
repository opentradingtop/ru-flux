//! Lo que cierra el llavero: HMAC-SHA-256, scrypt (RFC 7914) para sacar la llave del PIN y ChaCha20 (RFC 8439) para cifrar.
use crate::sumas::Sha256;
use alloc::vec;
use alloc::vec::Vec;

pub struct Hmac { dentro: Sha256, fuera: Sha256 }
impl Hmac {
    pub fn nuevo(k: &[u8]) -> Hmac {
        let mut b = [0u8; 64];
        if k.len() > 64 { b[..32].copy_from_slice(&Sha256::de(k)); } else { b[..k.len()].copy_from_slice(k); }
        let (mut dentro, mut fuera) = (Sha256::default(), Sha256::default());
        dentro.mas(&b.map(|x| x ^ 0x36));
        fuera.mas(&b.map(|x| x ^ 0x5C));
        Hmac { dentro, fuera }
    }
    pub fn mas(mut self, d: &[u8]) -> Hmac { self.dentro.mas(d); self }
    pub fn fin(mut self) -> [u8; 32] { self.fuera.mas(&self.dentro.fin()); self.fuera.fin() }
}
pub fn hmac(k: &[u8], m: &[u8]) -> [u8; 32] { Hmac::nuevo(k).mas(m).fin() }
/// PBKDF2 de una sola vuelta, que es como la usa scrypt.
fn estira(k: &[u8], sal: &[u8], o: &mut [u8]) {
    for (i, c) in o.chunks_mut(32).enumerate() { c.copy_from_slice(&Hmac::nuevo(k).mas(sal).mas(&(i as u32 + 1).to_be_bytes()).fin()[..c.len()]); }
}
fn salsa8(b: &mut [u32; 16]) {
    let mut x = *b;
    for _ in 0..4 {
        for [a, b, c, d] in [[0, 4, 8, 12], [5, 9, 13, 1], [10, 14, 2, 6], [15, 3, 7, 11], [0, 1, 2, 3], [5, 6, 7, 4], [10, 11, 8, 9], [15, 12, 13, 14]] {
            x[b] ^= x[a].wrapping_add(x[d]).rotate_left(7);
            x[c] ^= x[b].wrapping_add(x[a]).rotate_left(9);
            x[d] ^= x[c].wrapping_add(x[b]).rotate_left(13);
            x[a] ^= x[d].wrapping_add(x[c]).rotate_left(18);
        }
    }
    for (b, x) in b.iter_mut().zip(x) { *b = b.wrapping_add(x); }
}
type Trozo = [u32; 16];
fn revuelve(b: &[Trozo], o: &mut [Trozo]) {
    let (n, mut x) = (b.len(), b[b.len() - 1]);
    for (i, t) in b.iter().enumerate() {
        for (x, t) in x.iter_mut().zip(t) { *x ^= t; }
        salsa8(&mut x);
        o[i / 2 + (i % 2) * n / 2] = x;
    }
}
/// scrypt: cuesta `128 * r * 2^log_n` bytes de memoria, y eso es lo que frena a quien quiera probar todos los PIN con muchas máquinas a la vez.
pub fn scrypt(clave: &[u8], sal: &[u8], log_n: u32, r: usize, p: usize, o: &mut [u8]) {
    let (n, l) = (1usize << log_n, 2 * r);
    let mut b = vec![0u8; 128 * r * p];
    estira(clave, sal, &mut b);
    let mut v: Vec<Trozo> = vec![[0; 16]; n * l];
    let (mut x, mut y): (Vec<Trozo>, Vec<Trozo>) = (vec![[0; 16]; l], vec![[0; 16]; l]);
    for parte in b.chunks_exact_mut(128 * r) {
        for (x, c) in x.as_flattened_mut().iter_mut().zip(parte.as_chunks::<4>().0) { *x = u32::from_le_bytes(*c); }
        for v in v.chunks_exact_mut(l) { v.copy_from_slice(&x); revuelve(&x, &mut y); core::mem::swap(&mut x, &mut y); }
        for _ in 0..n {
            let j = x[l - 1][0] as usize & (n - 1);
            for (x, v) in x.as_flattened_mut().iter_mut().zip(v[j * l..(j + 1) * l].as_flattened()) { *x ^= v; }
            revuelve(&x, &mut y);
            core::mem::swap(&mut x, &mut y);
        }
        for (x, c) in x.as_flattened().iter().zip(parte.as_chunks_mut::<4>().0) { *c = x.to_le_bytes(); }
    }
    estira(clave, &b, o);
}
/// Cifra o descifra en el sitio.
pub fn chacha20(k: &[u8; 32], unico: &[u8; 12], desde: u32, d: &mut [u8]) {
    let mut e = [0u32; 16];
    e[..4].copy_from_slice(&[0x61707865, 0x3320646e, 0x79622d32, 0x6b206574]);
    for (e, c) in e[4..12].iter_mut().zip(k.as_chunks::<4>().0) { *e = u32::from_le_bytes(*c); }
    for (e, c) in e[13..].iter_mut().zip(unico.as_chunks::<4>().0) { *e = u32::from_le_bytes(*c); }
    for (i, d) in d.chunks_mut(64).enumerate() {
        e[12] = desde.wrapping_add(i as u32);
        let mut x = e;
        for _ in 0..10 {
            for [a, b, c, d] in [[0, 4, 8, 12], [1, 5, 9, 13], [2, 6, 10, 14], [3, 7, 11, 15], [0, 5, 10, 15], [1, 6, 11, 12], [2, 7, 8, 13], [3, 4, 9, 14]] {
                x[a] = x[a].wrapping_add(x[b]); x[d] = (x[d] ^ x[a]).rotate_left(16);
                x[c] = x[c].wrapping_add(x[d]); x[b] = (x[b] ^ x[c]).rotate_left(12);
                x[a] = x[a].wrapping_add(x[b]); x[d] = (x[d] ^ x[a]).rotate_left(8);
                x[c] = x[c].wrapping_add(x[d]); x[b] = (x[b] ^ x[c]).rotate_left(7);
            }
        }
        for (j, d) in d.iter_mut().enumerate() { *d ^= x[j / 4].wrapping_add(e[j / 4]).to_le_bytes()[j % 4]; }
    }
}
/// Compara sin que el tiempo diga en qué byte dejan de ser iguales.
pub fn iguales(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && core::hint::black_box(a.iter().zip(b).fold(0, |s, (a, b)| s | (a ^ b))) == 0 }
/// Deja a cero lo que ya no hace falta.
pub fn olvida(b: &mut [u8]) { b.fill(0); core::hint::black_box(&b); }

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::format;
    fn hex(b: &[u8]) -> std::string::String { b.iter().map(|b| format!("{b:02x}")).collect() }
    #[test]
    fn los_vectores_de_las_normas() {
        // RFC 4231, casos 2 y 6
        assert_eq!(hex(&hmac(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        assert_eq!(hex(&hmac(&[0xAA; 131], b"Test Using Larger Than Block-Size Key - Hash Key First")), "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54");
        // RFC 7914, apartado 12
        let mut o = [0u8; 64];
        scrypt(b"", b"", 4, 1, 1, &mut o);
        assert_eq!(hex(&o), "77d6576238657b203b19ca42c18a0497f16b4844e3074ae8dfdffa3fede21442fcd0069ded0948f8326a753a0fc81f17e8d3e0fb2e0d3628cf35e20c38d18906");
        scrypt(b"password", b"NaCl", 10, 8, 16, &mut o);
        assert_eq!(hex(&o), "fdbabe1c9d3472007856e7190d01e9fe7c6ad7cbc8237830e77376634b3731622eaf30d92e22a3886ff109279d9830dac727afb94a83ee6d8360cbdfa2cc0640");
        scrypt(b"pleaseletmein", b"SodiumChloride", 14, 8, 1, &mut o);
        assert_eq!(hex(&o), "7023bdcb3afd7348461c06cd81fd38ebfda8fbba904f8e3ea9b543f6545da1f2d5432955613f0fcf62d49705242a9af9e61e85dc0d651e40dfcf017b45575887");
        // RFC 8439, 2.4.2
        let k: [u8; 32] = core::array::from_fn(|i| i as u8);
        let mut d = *b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let antes = d;
        chacha20(&k, &[0, 0, 0, 0, 0, 0, 0, 0x4A, 0, 0, 0, 0], 1, &mut d);
        assert_eq!(hex(&d), "6e2e359a2568f98041ba0728dd0d6981e97e7aec1d4360c20a27afccfd9fae0bf91b65c5524733ab8f593dabcd62b3571639d624e65152ab8f530c359f0861d807ca0dbf500d6a6156a38e088a22b65e52bc514d16ccf806818ce91ab77937365af90bbf74a35be6b40b8eedf2785e42874d");
        chacha20(&k, &[0, 0, 0, 0, 0, 0, 0, 0x4A, 0, 0, 0, 0], 1, &mut d);
        assert_eq!(d, antes);
        assert!(iguales(b"abc", b"abc") && !iguales(b"abc", b"abd") && !iguales(b"abc", b"ab"));
    }
}
