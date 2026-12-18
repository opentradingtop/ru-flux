//! Descomprimir lo que guardan los PDF modernos: Flate (zlib y deflate, RFC 1950 y 1951) con los predictores PNG, y las
//! codificaciones de texto ASCIIHex y ASCII85. Sigue el modelo de `puff.c` de Mark Adler: lento pero corto y fácil de
//! revisar, y aquí solo pasan por él las tablas y los flujos de objetos, que son pequeños.
use crate::objeto::{Dic, Obj};
use alloc::vec::Vec;

struct Bits<'a> {
    d: &'a [u8],
    p: usize,
    b: u32,
    n: u32,
}

impl Bits<'_> {
    fn bits(&mut self, n: u32) -> Option<u32> {
        while self.n < n {
            let c = *self.d.get(self.p)?;
            self.p += 1;
            self.b |= (c as u32) << self.n;
            self.n += 8;
        }
        let v = self.b & ((1u32 << n) - 1);
        self.b = if n == 32 { 0 } else { self.b >> n };
        self.n -= n;
        Some(v)
    }
}

/// Código de Huffman canónico: cuántos símbolos hay de cada longitud y los símbolos en orden.
struct Huff {
    cuenta: [u16; 16],
    simbolo: [u16; 288],
}

fn huff(longs: &[u8]) -> Huff {
    let mut h = Huff { cuenta: [0; 16], simbolo: [0; 288] };
    for &l in longs {
        h.cuenta[l as usize & 15] += 1;
    }
    let mut offs = [0u16; 16];
    for l in 1..15 {
        offs[l + 1] = offs[l] + h.cuenta[l];
    }
    for (s, &l) in longs.iter().enumerate() {
        if l != 0 {
            let o = &mut offs[l as usize & 15];
            if let Some(x) = h.simbolo.get_mut(*o as usize) {
                *x = s as u16;
            }
            *o += 1;
        }
    }
    h
}

fn decodifica(b: &mut Bits, h: &Huff) -> Option<u16> {
    let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
    for l in 1..16 {
        code |= b.bits(1)? as i32;
        let count = h.cuenta[l] as i32;
        if code - count < first {
            return h.simbolo.get((index + (code - first)) as usize).copied();
        }
        index += count;
        first += count;
        first <<= 1;
        code <<= 1;
    }
    None
}

const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] =
    [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn codigos(b: &mut Bits, o: &mut Vec<u8>, lc: &Huff, dc: &Huff, limite: usize) -> Option<()> {
    loop {
        let s = decodifica(b, lc)? as usize;
        if s < 256 {
            o.push(s as u8);
        } else if s == 256 {
            return Some(());
        } else {
            let s = s - 257;
            if s >= 29 {
                return None;
            }
            let largo = LBASE[s] as usize + b.bits(LEXT[s] as u32)? as usize;
            let ds = decodifica(b, dc)? as usize;
            if ds >= 30 {
                return None;
            }
            let dist = DBASE[ds] as usize + b.bits(DEXT[ds] as u32)? as usize;
            if dist > o.len() {
                return None;
            }
            for _ in 0..largo {
                let c = o[o.len() - dist];
                o.push(c);
            }
        }
        if o.len() > limite {
            return None;
        }
    }
}

fn bloques(b: &mut Bits, o: &mut Vec<u8>, limite: usize) -> Option<()> {
    loop {
        let ultimo = b.bits(1)?;
        match b.bits(2)? {
            0 => {
                // guardado tal cual: se descarta lo que queda del byte
                b.b = 0;
                b.n = 0;
                let p = b.p;
                let l = *b.d.get(p)? as usize | (*b.d.get(p + 1)? as usize) << 8;
                let nl = *b.d.get(p + 2)? as usize | (*b.d.get(p + 3)? as usize) << 8;
                if l != !nl & 0xffff {
                    return None;
                }
                let datos = b.d.get(p + 4..p + 4 + l)?;
                o.extend_from_slice(datos);
                b.p = p + 4 + l;
            }
            1 => {
                let mut l = [0u8; 288];
                for (i, x) in l.iter_mut().enumerate() {
                    *x = match i {
                        0..=143 => 8,
                        144..=255 => 9,
                        256..=279 => 7,
                        _ => 8,
                    };
                }
                let lc = huff(&l);
                let dc = huff(&[5u8; 30]);
                codigos(b, o, &lc, &dc, limite)?;
            }
            2 => {
                let nlen = b.bits(5)? as usize + 257;
                let ndist = b.bits(5)? as usize + 1;
                let ncode = b.bits(4)? as usize + 4;
                if nlen > 286 || ndist > 30 {
                    return None;
                }
                const ORDEN: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut l = [0u8; 320];
                for &i in ORDEN.iter().take(ncode) {
                    l[i] = b.bits(3)? as u8;
                }
                let cc = huff(&l[..19]);
                let mut i = 0;
                let mut l2 = [0u8; 320];
                while i < nlen + ndist {
                    let s = decodifica(b, &cc)?;
                    if s < 16 {
                        l2[i] = s as u8;
                        i += 1;
                        continue;
                    }
                    let (v, rep) = match s {
                        16 => {
                            if i == 0 {
                                return None;
                            }
                            (l2[i - 1], 3 + b.bits(2)? as usize)
                        }
                        17 => (0, 3 + b.bits(3)? as usize),
                        _ => (0, 11 + b.bits(7)? as usize),
                    };
                    if i + rep > nlen + ndist {
                        return None;
                    }
                    for x in &mut l2[i..i + rep] {
                        *x = v;
                    }
                    i += rep;
                }
                if l2[256] == 0 {
                    return None;
                }
                let lc = huff(&l2[..nlen]);
                let dc = huff(&l2[nlen..nlen + ndist]);
                codigos(b, o, &lc, &dc, limite)?;
            }
            _ => return None,
        }
        if ultimo == 1 {
            return Some(());
        }
    }
}

/// Descomprime zlib o deflate a secas. Si los datos se cortan o están dañados, devuelve lo que salió y `false`.
pub fn inflar(d: &[u8], limite: usize) -> (Vec<u8>, bool) {
    let mut ini = 0;
    if d.len() >= 2 && d[0] & 0x0f == 8 && ((d[0] as u32) << 8 | d[1] as u32) % 31 == 0 {
        ini = if d[1] & 0x20 != 0 { 6 } else { 2 };
    }
    let mut b = Bits { d, p: ini.min(d.len()), b: 0, n: 0 };
    let mut o = Vec::new();
    let ok = bloques(&mut b, &mut o, limite).is_some();
    (o, ok)
}

/// Descomprime deflate a secas, sin mirar si hay cabecera de zlib (los ZIP la llevan siempre así).
pub fn inflar_crudo(d: &[u8], limite: usize) -> (Vec<u8>, bool) {
    let mut b = Bits { d, p: 0, b: 0, n: 0 };
    let mut o = Vec::new();
    let ok = bloques(&mut b, &mut o, limite).is_some();
    (o, ok)
}

/// Deshace los predictores de /DecodeParms: 2 (TIFF, solo 8 bits) y 10 a 15 (PNG).
pub fn predictor(d: Vec<u8>, p: Option<&Dic>) -> Vec<u8> {
    let Some(p) = p else { return d };
    let pred = p.entero(b"Predictor").unwrap_or(1);
    if pred < 2 {
        return d;
    }
    let colores = p.entero(b"Colors").unwrap_or(1).clamp(1, 32) as usize;
    let bpc = p.entero(b"BitsPerComponent").unwrap_or(8).clamp(1, 16) as usize;
    let columnas = p.entero(b"Columns").unwrap_or(1).clamp(1, 1 << 20) as usize;
    let bpp = (colores * bpc).div_ceil(8).max(1);
    let fila = (colores * bpc * columnas).div_ceil(8);
    if pred == 2 {
        let mut d = d;
        if bpc == 8 {
            for r in d.chunks_mut(fila) {
                for i in bpp..r.len() {
                    r[i] = r[i].wrapping_add(r[i - bpp]);
                }
            }
        }
        return d;
    }
    let mut o = Vec::with_capacity(d.len());
    let mut previa = alloc::vec![0u8; fila];
    for trozo in d.chunks(fila + 1) {
        let (&tipo, datos) = match trozo.split_first() {
            Some(x) => x,
            None => break,
        };
        let mut r = alloc::vec![0u8; fila];
        r[..datos.len()].copy_from_slice(datos);
        for i in 0..fila {
            let a = if i >= bpp { r[i - bpp] as i32 } else { 0 };
            let b = previa[i] as i32;
            let c = if i >= bpp { previa[i - bpp] as i32 } else { 0 };
            let x = r[i] as i32;
            r[i] = match tipo {
                1 => x + a,
                2 => x + b,
                3 => x + (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    x + if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => x,
            } as u8;
        }
        o.extend_from_slice(&r);
        previa = r;
    }
    o
}

fn ascii_hex(d: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(d.len() + 2);
    v.push(b'<');
    v.extend_from_slice(d);
    if !d.contains(&b'>') {
        v.push(b'>');
    }
    match crate::objeto::Lector::nuevo(&v, 0).objeto() {
        Some(Obj::Cadena(c)) => c,
        _ => Vec::new(),
    }
}

fn ascii85(d: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(d.len() * 4 / 5 + 4);
    let mut g = [0u32; 5];
    let mut n = 0;
    let mut i = 0;
    if d.starts_with(b"<~") {
        i = 2;
    }
    while i < d.len() {
        let c = d[i];
        i += 1;
        if c == b'~' {
            break;
        }
        if c == b'z' && n == 0 {
            o.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        if !(b'!'..=b'u').contains(&c) {
            continue;
        }
        g[n] = (c - b'!') as u32;
        n += 1;
        if n == 5 {
            let v = g.iter().fold(0u32, |a, &x| a.wrapping_mul(85).wrapping_add(x));
            o.extend_from_slice(&v.to_be_bytes());
            n = 0;
        }
    }
    if n > 1 {
        for x in g.iter_mut().skip(n) {
            *x = 84;
        }
        let v = g.iter().fold(0u32, |a, &x| a.wrapping_mul(85).wrapping_add(x));
        o.extend_from_slice(&v.to_be_bytes()[..n - 1]);
    }
    o
}

/// Los datos de un flujo sin filtros, si se saben quitar todos; `limite` corta archivos hechos para llenar la memoria.
pub fn datos_flujo(d: &Dic, datos: &[u8], limite: usize) -> Option<Vec<u8>> {
    let filtros: Vec<&[u8]> = match d.get(b"Filter") {
        Some(Obj::Nombre(n)) => alloc::vec![n.as_slice()],
        Some(Obj::Lista(l)) => l.iter().filter_map(Obj::como_nombre).collect(),
        _ => Vec::new(),
    };
    let parms = d.get(b"DecodeParms").or_else(|| d.get(b"DP"));
    let mut v = datos.to_vec();
    for (i, f) in filtros.iter().enumerate() {
        let p = match parms {
            Some(Obj::Lista(l)) => l.get(i).and_then(Obj::como_dic),
            Some(o) => o.como_dic(),
            None => None,
        };
        v = match *f {
            b"FlateDecode" | b"Fl" => predictor(inflar(&v, limite).0, p),
            b"ASCIIHexDecode" | b"AHx" => ascii_hex(&v),
            b"ASCII85Decode" | b"A85" => ascii85(&v),
            _ => return None,
        };
    }
    Some(v)
}
