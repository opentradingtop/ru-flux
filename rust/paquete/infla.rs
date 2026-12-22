//! Descomprimir gzip (deflate, RFC 1951 y 1952) sin guardar entero lo que sale: va saliendo a trozos.
use crate::{Error, Res};
use alloc::vec;
use alloc::vec::Vec;

const RAPIDA: u32 = 10;
/// Códigos de Huffman: los de hasta 10 bits salen de una tabla; los más largos, que son raros, contando.
struct Codigos { tabla: [u16; 1 << RAPIDA], cuantos: [u16; 16], orden: [u16; 288] }
impl Codigos {
    const fn vacio() -> Codigos { Codigos { tabla: [0; 1 << RAPIDA], cuantos: [0; 16], orden: [0; 288] } }
    fn de(&mut self, largos: &[u8]) -> Res<()> {
        self.cuantos = [0; 16];
        for l in largos {
            self.cuantos[*l as usize] += 1;
        }
        self.cuantos[0] = 0;
        let (mut hueco, mut sitio, mut codigo) = (1i32, [0u16; 16], [0u32; 16]);
        for l in 1..16 {
            hueco = hueco * 2 - self.cuantos[l] as i32;
            if hueco < 0 {
                return Err(Error::Formato);
            }
            sitio[l] = sitio[l - 1] + self.cuantos[l - 1];
            codigo[l] = (codigo[l - 1] + self.cuantos[l - 1] as u32) << 1;
        }
        self.tabla.fill(0);
        for (s, l) in largos.iter().enumerate().filter(|(_, l)| **l > 0) {
            let n = *l as usize;
            self.orden[sitio[n] as usize] = s as u16;
            sitio[n] += 1;
            let c = codigo[n];
            codigo[n] += 1;
            if n as u32 <= RAPIDA {
                let mut i = (c.reverse_bits() >> (32 - n)) as usize;
                while i < 1 << RAPIDA {
                    self.tabla[i] = (s as u16) << 4 | n as u16;
                    i += 1 << n;
                }
            }
        }
        Ok(())
    }
}
struct Bits<'a> { e: &'a [u8], p: usize, b: u64, n: u32 }
impl Bits<'_> {
    /// Deja al menos 56 bits a mano. Pasado el final entran ceros, y `p` sigue contando: así se sabe que faltaba.
    #[inline(always)]
    fn llena(&mut self) {
        if let Some(c) = self.e.get(self.p..self.p + 8) {
            self.b |= u64::from_le_bytes(c.try_into().unwrap_or([0; 8])) << self.n;
            self.p += ((63 - self.n) >> 3) as usize;
            self.n |= 56;
        } else {
            while self.n < 56 {
                self.b |= (self.e.get(self.p).copied().unwrap_or(0) as u64) << self.n;
                self.p += 1;
                self.n += 8;
            }
        }
    }
    #[inline(always)]
    fn quita(&mut self, n: u32) -> u32 {
        let v = self.b as u32 & ((1u64 << n) - 1) as u32;
        self.b >>= n;
        self.n -= n;
        v
    }
    fn pide(&mut self, n: u32) -> u32 { self.llena(); self.quita(n) }
    #[inline(always)]
    fn simbolo(&mut self, c: &Codigos) -> Res<usize> {
        let t = c.tabla[(self.b & ((1 << RAPIDA) - 1)) as usize];
        if t != 0 {
            self.quita(t as u32 & 15);
            return Ok((t >> 4) as usize);
        }
        let (mut codigo, mut primero, mut i) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            codigo |= self.quita(1) as i32;
            let k = c.cuantos[l] as i32;
            if codigo - k < primero {
                return Ok(c.orden[(i + codigo - primero) as usize] as usize);
            }
            i += k;
            primero = (primero + k) << 1;
            codigo <<= 1;
        }
        Err(Error::Formato)
    }
    /// Por donde va, contando solo lo gastado.
    fn sitio(&self) -> usize { self.p - (self.n >> 3) as usize }
}
const LARGO: [(u16, u8); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2),
    (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0),
];
const LEJOS: [(u16, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6),
    (193, 6), (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12),
    (12289, 12), (16385, 13), (24577, 13),
];
const VENTANA: usize = 32768;
const TROZO: usize = 1 << 18;

/// Un miembro gzip de `e`: da a `sal` lo que va saliendo y devuelve cuánto ocupaba comprimido.
pub fn gz(e: &[u8], sal: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<usize> {
    if e.len() < 18 || e[..3] != [0x1F, 0x8B, 8] {
        return Err(Error::Formato);
    }
    let (que, mut p) = (e[3], 10);
    if que & 4 != 0 {
        p += 2 + u16::from_le_bytes([e[10], e[11]]) as usize;
    }
    for bit in [8, 16] {
        if que & bit != 0 {
            p += e.get(p..).and_then(|r| r.iter().position(|c| *c == 0)).ok_or(Error::Lectura)? + 1;
        }
    }
    if que & 2 != 0 {
        p += 2;
    }
    let (q, total) = deflate(e.get(p..).ok_or(Error::Lectura)?, sal)?;
    let fin = e.get(p + q + 4..p + q + 8).ok_or(Error::Lectura)?;
    if fin != (total as u32).to_le_bytes() {
        return Err(Error::Suma);
    }
    Ok(p + q + 8)
}
/// Devuelve cuánto ocupaba y cuánto ha salido.
fn deflate(e: &[u8], sal: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<(usize, u64)> {
    let mut b = Bits { e, p: 0, b: 0, n: 0 };
    let mut o: Vec<u8> = vec![0; VENTANA + TROZO + 512];
    // lo que hay en `o`: desde `ini` está sin dar; lo de antes es la ventana
    let (mut ini, mut n, mut total) = (0usize, 0usize, 0u64);
    let (mut letras, mut lejos) = (Codigos::vacio(), Codigos::vacio());
    macro_rules! vacia {
        () => {
            total += (n - ini) as u64;
            sal(&o[ini..n])?;
            let k = n.min(VENTANA);
            o.copy_within(n - k..n, 0);
            (ini, n) = (k, k);
        };
    }
    loop {
        let ultimo = b.pide(1) == 1;
        match b.quita(2) {
            0 => {
                let q = b.n & 7;
                b.quita(q);
                let mut p = b.sitio();
                let c = e.get(p..p + 4).ok_or(Error::Lectura)?;
                let mut l = u16::from_le_bytes([c[0], c[1]]) as usize;
                if u16::from_le_bytes([c[2], c[3]]) != !(l as u16) {
                    return Err(Error::Formato);
                }
                p += 4;
                let mut d = e.get(p..p + l).ok_or(Error::Lectura)?;
                (b.p, b.b, b.n) = (p + l, 0, 0);
                while l > 0 {
                    let k = l.min(VENTANA + TROZO - n);
                    o[n..n + k].copy_from_slice(&d[..k]);
                    (n, l, d) = (n + k, l - k, &d[k..]);
                    if n >= VENTANA + TROZO {
                        vacia!();
                    }
                }
            }
            t @ (1 | 2) => {
                let mut l = [0u8; 320];
                let (nl, nd) = if t == 1 {
                    l[..144].fill(8);
                    l[144..256].fill(9);
                    l[256..280].fill(7);
                    l[280..288].fill(8);
                    l[288..318].fill(5);
                    (288, 30)
                } else {
                    let (nl, nd, nc) = (b.pide(5) as usize + 257, b.pide(5) as usize + 1, b.pide(4) as usize + 4);
                    if nl > 286 || nd > 30 {
                        return Err(Error::Formato);
                    }
                    for i in [16usize, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(nc) {
                        l[i] = b.pide(3) as u8;
                    }
                    letras.de(&l[..19])?;
                    l.fill(0);
                    let mut i = 0;
                    while i < nl + nd {
                        b.llena();
                        let (v, k) = match b.simbolo(&letras)? {
                            s @ 0..=15 => (s as u8, 1),
                            16 if i == 0 => return Err(Error::Formato),
                            16 => (l[i - 1], 3 + b.quita(2)),
                            17 => (0, 3 + b.quita(3)),
                            _ => (0, 11 + b.quita(7)),
                        };
                        let hasta = i + k as usize;
                        if hasta > nl + nd {
                            return Err(Error::Formato);
                        }
                        l[i..hasta].fill(v);
                        i = hasta;
                    }
                    (nl, nd)
                };
                letras.de(&l[..nl])?;
                lejos.de(&l[nl..nl + nd])?;
                loop {
                    b.llena();
                    let mut s = b.simbolo(&letras)?;
                    // hasta tres letras con los mismos bits: 3 * 15 y aún queda para el siguiente
                    let mut k = 0;
                    while s < 256 && k < 2 {
                        o[n] = s as u8;
                        n += 1;
                        k += 1;
                        s = b.simbolo(&letras)?;
                    }
                    if s < 256 {
                        o[n] = s as u8;
                        n += 1;
                    } else if s == 256 {
                        break;
                    } else {
                        b.llena();
                        let (l0, x) = *LARGO.get(s - 257).ok_or(Error::Formato)?;
                        let l = l0 as usize + b.quita(x as u32) as usize;
                        let (d0, x) = *LEJOS.get(b.simbolo(&lejos)?).ok_or(Error::Formato)?;
                        let d = d0 as usize + b.quita(x as u32) as usize;
                        if d > n {
                            return Err(Error::Formato);
                        }
                        if d >= l {
                            o.copy_within(n - d..n - d + l, n);
                        } else {
                            for i in n..n + l {
                                o[i] = o[i - d];
                            }
                        }
                        n += l;
                    }
                    if n >= VENTANA + TROZO {
                        vacia!();
                    }
                    if b.p > e.len() + 16 {
                        return Err(Error::Lectura);
                    }
                }
            }
            _ => return Err(Error::Formato),
        }
        if ultimo {
            break;
        }
    }
    total += (n - ini) as u64;
    sal(&o[ini..n])?;
    let p = b.sitio();
    if p > e.len() { Err(Error::Lectura) } else { Ok((p, total)) }
}
/// Todos los miembros seguidos, a la memoria.
pub fn todo(mut e: &[u8]) -> Res<Vec<u8>> {
    let mut o = Vec::new();
    while !e.is_empty() {
        let n = gz(e, &mut |b| { o.extend_from_slice(b); Ok(()) })?;
        e = &e[n..];
    }
    Ok(o)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    // python3: gzip.compress(b"hola hola hola hola, Ru Flux\n" * 3, 9, mtime=0)
    const HOLA: &[u8] = &[
        0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xff, 0xcb, 0xc8, 0xcf, 0x49, 0x54, 0xc8, 0x40, 0x21, 0x74, 0x14,
        0x82, 0x4a, 0x15, 0xdc, 0x72, 0x4a, 0x2b, 0xb8, 0x32, 0xc8, 0x96, 0x04, 0x00, 0xbd, 0x39, 0xc2, 0x2c, 0x57, 0x00, 0x00,
        0x00,
    ];
    /// Sin comprimir, a trozos: lo que hace falta para probar las ventanas sin otro compresor.
    fn guardado(d: &[u8]) -> Vec<u8> {
        let mut o = alloc::vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
        let mut t = d.chunks(60000).peekable();
        while let Some(c) = t.next() {
            o.push(t.peek().is_none() as u8);
            o.extend_from_slice(&(c.len() as u16).to_le_bytes());
            o.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
            o.extend_from_slice(c);
        }
        o.extend_from_slice(&[0; 4]);
        o.extend_from_slice(&(d.len() as u32).to_le_bytes());
        o
    }
    #[test]
    fn conocido() { assert_eq!(todo(HOLA).unwrap(), "hola hola hola hola, Ru Flux\n".repeat(3).as_bytes()); }
    #[test]
    fn varios_miembros() {
        let d: Vec<u8> = (0..700_000u32).map(|i| (i.wrapping_mul(i) >> 7) as u8).collect();
        let mut e = guardado(&d);
        let n = e.len();
        assert_eq!(todo(&e).unwrap(), d);
        e.extend_from_slice(&guardado(b"otro"));
        assert_eq!(gz(&e, &mut |_| Ok(())).unwrap(), n);
        assert!(todo(&e).unwrap().ends_with(b"otro"));
    }
    #[test]
    fn estropeados() {
        assert!(todo(&HOLA[..20]).is_err());
        assert!(todo(b"no es un gzip, es otra cosa").is_err());
        for i in 10..HOLA.len() {
            let mut m = HOLA.to_vec();
            m[i] ^= 0x55;
            let _ = todo(&m);
            let _ = todo(&HOLA[..i]);
        }
    }
}
