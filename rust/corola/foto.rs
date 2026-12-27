//! Imágenes con su transparencia: leer PNG, GIF (el primer cuadro) e ICO, escribir PNG, y comprimir o descomprimir (deflate, zlib, gzip).
//! Los puntos van en 0xAARRGGBB, sin multiplicar por la transparencia. El JPEG lo lee la biblioteca del sistema.
use alloc::vec;
use alloc::vec::Vec;
use ru_oficina::encoger::{deflate, zlib};
use ru_oficina::zip::crc32;

/// Ancho, alto y puntos.
pub type Foto = (usize, usize, Vec<u32>);
const TOPE: usize = 1 << 28;

fn be32(b: &[u8], i: usize) -> Option<usize> { Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize) }
fn le16(b: &[u8], i: usize) -> Option<usize> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize) }
fn le32(b: &[u8], i: usize) -> Option<usize> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize) }

pub fn lee(b: &[u8]) -> Option<Foto> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => png(b),
        [b'G', b'I', b'F', b'8', ..] => gif(b),
        [0, 0, 1 | 2, 0, ..] => ico(b),
        _ => None,
    }
}

// ---- PNG ----
const PASOS: [(usize, usize, usize, usize); 7] = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)];

pub fn png(b: &[u8]) -> Option<Foto> {
    let (mut w, mut h, mut prof, mut tipo, mut entre) = (0, 0, 0usize, 0u8, false);
    let (mut datos, mut pal, mut tr): (Vec<u8>, &[u8], &[u8]) = (Vec::new(), &[], &[]);
    let mut p = 8;
    while let Some(n) = be32(b, p) {
        let q = b.get(p + 4..p + 8)?;
        // lo último puede venir cortado: se aprovecha lo que haya
        let c = b.get(p + 8..(p + 8).checked_add(n)?.min(b.len()))?;
        match q {
            b"IHDR" => (w, h, prof, tipo, entre) = (be32(c, 0)?, be32(c, 4)?, *c.get(8)? as usize, *c.get(9)?, *c.get(12)? != 0),
            b"PLTE" => pal = c,
            b"tRNS" => tr = c,
            b"IDAT" => datos.extend_from_slice(c),
            b"IEND" => break,
            _ => {}
        }
        p += 12 + n;
    }
    let canales = match tipo { 0 | 3 => 1, 2 => 3, 4 => 2, 6 => 4, _ => return None };
    if w == 0 || h == 0 || w.checked_mul(h)? > TOPE / 4 || !matches!(prof, 1 | 2 | 4 | 8 | 16) || prof < 8 && canales > 1 {
        return None;
    }
    let bits = canales * prof;
    let ancho = |w: usize| (w * bits).div_ceil(8);
    let pasos: Vec<(usize, usize, usize, usize)> = if entre { PASOS.to_vec() } else { vec![(0, 0, 1, 1)] };
    let mide = |t: usize, ini: usize, salto: usize| (t + salto - 1).saturating_sub(ini) / salto;
    let total: usize = pasos.iter().map(|s| { let (a, l) = (mide(w, s.0, s.2), mide(h, s.1, s.3)); if a == 0 { 0 } else { (ancho(a) + 1) * l } }).sum();
    let mut d = infla(&datos, total, 1)?;
    d.resize(total, 0);
    let mut o = vec![0u32; w * h];
    let bpp = (bits / 8).max(1);
    let un = |l: &[u8], i: usize| -> u32 {
        match prof {
            8 => l[i] as u32,
            16 => l[i * 2] as u32,
            _ => (l[i * prof / 8] >> (8 - prof - i * prof % 8)) as u32 & ((1 << prof) - 1),
        }
    };
    let gris = |v: u32| if prof < 8 { v * 255 / ((1 << prof) - 1) } else { v };
    // el color que se declara transparente, en los que no llevan transparencia propia
    let clave = |k: usize| tr.get(k * 2..k * 2 + 2).map(|t| if prof == 16 { t[0] as u32 } else { t[1] as u32 });
    let mut ini = 0;
    for (x0, y0, dx, dy) in pasos {
        let (a, l) = (mide(w, x0, dx), mide(h, y0, dy));
        if a == 0 {
            continue;
        }
        let st = ancho(a);
        let mut antes = vec![0u8; st];
        for y in 0..l {
            let f = d[ini];
            let fila = &mut d[ini + 1..ini + 1 + st];
            desfiltra(f, fila, &antes, bpp);
            antes.copy_from_slice(fila);
            ini += st + 1;
            let linea = &mut o[(y0 + y * dy) * w..][..w];
            for x in 0..a {
                let c = |k: usize| un(&antes, x * canales + k);
                linea[x0 + x * dx] = match tipo {
                    3 => {
                        let i = c(0) as usize;
                        let q = pal.get(i * 3..i * 3 + 3).unwrap_or(&[0, 0, 0]);
                        (*tr.get(i).unwrap_or(&255) as u32) << 24 | (q[0] as u32) << 16 | (q[1] as u32) << 8 | q[2] as u32
                    }
                    0 => {
                        let v = c(0);
                        (if clave(0) == Some(v) { 0 } else { 0xff00_0000 }) | gris(v) * 0x10101
                    }
                    4 => c(1) << 24 | c(0) * 0x10101,
                    2 => (if clave(0) == Some(c(0)) && clave(1) == Some(c(1)) && clave(2) == Some(c(2)) { 0 } else { 0xff00_0000 }) | c(0) << 16 | c(1) << 8 | c(2),
                    _ => c(3) << 24 | c(0) << 16 | c(1) << 8 | c(2),
                };
            }
        }
    }
    Some((w, h, o))
}
fn desfiltra(f: u8, l: &mut [u8], antes: &[u8], bpp: usize) {
    for x in 0..l.len() {
        let (a, c) = if x >= bpp { (l[x - bpp] as i32, antes[x - bpp] as i32) } else { (0, 0) };
        let b = antes[x] as i32;
        let p = match f {
            1 => a,
            2 => b,
            3 => (a + b) / 2,
            4 => {
                let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
                if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
            }
            _ => return,
        };
        l[x] = l[x].wrapping_add(p as u8);
    }
}
/// Un PNG. Si no hay nada transparente, sin ese canal.
pub fn hace_png(w: usize, h: usize, px: &[u32]) -> Vec<u8> {
    let alfa = px.iter().any(|p| p >> 24 != 255);
    let n = if alfa { 4 } else { 3 };
    let mut crudo = Vec::with_capacity((w * n + 1) * h);
    let (mut fila, mut antes) = (vec![0u8; w * n], vec![0u8; w * n]);
    for l in px.chunks_exact(w.max(1)).take(h) {
        for (o, p) in fila.chunks_exact_mut(n).zip(l) {
            let [a, r, g, b] = p.to_be_bytes();
            o[..3].copy_from_slice(&[r, g, b]);
            if alfa {
                o[3] = a;
            }
        }
        // el filtro que deje los números más pequeños, entre no hacer nada, restar el de la izquierda y restar el de arriba
        let coste = |f: u8| -> u32 { (0..fila.len()).map(|i| (resta(f, &fila, &antes, i, n) as i8).unsigned_abs() as u32).sum() };
        let f = (0..3u8).min_by_key(|f| coste(*f)).unwrap_or(0);
        crudo.push(f);
        crudo.extend((0..fila.len()).map(|i| resta(f, &fila, &antes, i, n)));
        core::mem::swap(&mut fila, &mut antes);
    }
    let mut o = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut trozo = |q: &[u8; 4], d: &[u8]| {
        o.extend((d.len() as u32).to_be_bytes());
        let i = o.len();
        o.extend(q);
        o.extend(d);
        let c = crc32(&o[i..]);
        o.extend(c.to_be_bytes());
    };
    let mut c = Vec::new();
    c.extend((w as u32).to_be_bytes());
    c.extend((h as u32).to_be_bytes());
    c.extend([8, if alfa { 6 } else { 2 }, 0, 0, 0]);
    trozo(b"IHDR", &c);
    trozo(b"IDAT", &zlib(&crudo));
    trozo(b"IEND", &[]);
    o
}
fn resta(f: u8, l: &[u8], antes: &[u8], i: usize, n: usize) -> u8 {
    match f {
        1 if i >= n => l[i].wrapping_sub(l[i - n]),
        2 => l[i].wrapping_sub(antes[i]),
        _ => l[i],
    }
}

// ---- GIF ----
pub fn gif(b: &[u8]) -> Option<Foto> {
    let (w, h, f) = (le16(b, 6)?, le16(b, 8)?, *b.get(10)?);
    if w == 0 || h == 0 || w * h > TOPE / 4 {
        return None;
    }
    let mut p = 13;
    let mut comun: &[u8] = &[];
    if f & 0x80 != 0 {
        let n = 3usize << ((f & 7) + 1);
        comun = b.get(p..p + n)?;
        p += n;
    }
    let mut hueco = None;
    let mut o = vec![0u32; w * h];
    loop {
        match *b.get(p)? {
            0x21 => {
                if b.get(p + 1) == Some(&0xf9) && b.get(p + 3)? & 1 != 0 {
                    hueco = b.get(p + 6).copied();
                }
                p += 2;
                while *b.get(p)? != 0 {
                    p += b[p] as usize + 1;
                }
                p += 1;
            }
            0x2c => break,
            _ => return Some((w, h, o)),
        }
    }
    let (x0, y0, iw, ih, f) = (le16(b, p + 1)?, le16(b, p + 3)?, le16(b, p + 5)?, le16(b, p + 7)?, *b.get(p + 9)?);
    p += 10;
    let mut pal = comun;
    if f & 0x80 != 0 {
        let n = 3usize << ((f & 7) + 1);
        pal = b.get(p..p + n)?;
        p += n;
    }
    let min = (*b.get(p)? as u32).clamp(1, 11);
    p += 1;
    let mut d = Vec::new();
    while let Some(&n) = b.get(p) {
        if n == 0 {
            break;
        }
        d.extend_from_slice(b.get(p + 1..p + 1 + n as usize).unwrap_or(&[]));
        p += n as usize + 1;
    }
    let v = lzw(&d, min, iw * ih);
    // las filas, seguidas o en cuatro vueltas
    let orden: Vec<usize> = if f & 0x40 != 0 { [(0, 8), (4, 8), (2, 4), (1, 2)].iter().flat_map(|&(a, s)| (a..ih).step_by(s)).collect() } else { (0..ih).collect() };
    for (l, y) in v.chunks(iw.max(1)).zip(orden) {
        for (x, i) in l.iter().enumerate() {
            if Some(*i) != hueco && x0 + x < w && y0 + y < h && let Some(c) = pal.get(*i as usize * 3..*i as usize * 3 + 3) {
                o[(y0 + y) * w + x0 + x] = 0xff00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
            }
        }
    }
    Some((w, h, o))
}
fn lzw(d: &[u8], min: u32, tope: usize) -> Vec<u8> {
    let (limpia, fin) = (1usize << min, (1usize << min) + 1);
    let mut tabla: Vec<(u16, u8, u8)> = Vec::with_capacity(4096); // de quién sigue, su letra y la primera de todas
    let empieza = |t: &mut Vec<(u16, u8, u8)>| { t.clear(); t.extend((0..limpia + 2).map(|i| (u16::MAX, i as u8, i as u8))); };
    empieza(&mut tabla);
    let (mut acc, mut n, mut mide, mut antes) = (0u32, 0, min + 1, None::<usize>);
    let mut o: Vec<u8> = Vec::with_capacity(tope.min(1 << 24));
    let mut pila = Vec::new();
    for x in d {
        acc |= (*x as u32) << n;
        n += 8;
        while n >= mide {
            let c = (acc & ((1 << mide) - 1)) as usize;
            acc >>= mide;
            n -= mide;
            if c == limpia {
                empieza(&mut tabla);
                (mide, antes) = (min + 1, None);
                continue;
            }
            if c == fin || o.len() >= tope {
                return o;
            }
            if let Some(a) = antes && tabla.len() < 4096 {
                let letra = if c < tabla.len() { tabla[c].2 } else { tabla[a].2 };
                tabla.push((a as u16, letra, tabla[a].2));
            }
            if c >= tabla.len() {
                return o;
            }
            let mut k = c;
            loop {
                pila.push(tabla[k].1);
                if tabla[k].0 == u16::MAX {
                    break;
                }
                k = tabla[k].0 as usize;
            }
            o.extend(pila.drain(..).rev());
            antes = Some(c);
            if tabla.len() == 1 << mide && mide < 12 {
                mide += 1;
            }
        }
    }
    o
}

// ---- ICO ----
pub fn ico(b: &[u8]) -> Option<Foto> {
    let n = le16(b, 4)?;
    // la más grande, y de esas la de más colores
    let i = (0..n.min(64)).filter(|i| b.len() >= 22 + i * 16).max_by_key(|i| { let e = 6 + i * 16; let l = b[e] as usize; (if l == 0 { 256 } else { l }, le16(b, e + 6)) })?;
    let e = 6 + i * 16;
    let (tam, sitio) = (le32(b, e + 8)?, le32(b, e + 12)?);
    let d = b.get(sitio..sitio.checked_add(tam)?.min(b.len()))?;
    if d.starts_with(&[0x89, b'P']) {
        return png(d);
    }
    // un BMP sin su cabecera, con el doble de alto: debajo va la máscara
    let (w, h, bits) = (le32(d, 4)?, le32(d, 8)? / 2, le16(d, 14)?);
    if w == 0 || h == 0 || w > 1024 || h > 1024 {
        return None;
    }
    let colores = if bits <= 8 { match le32(d, 32)? { 0 => 1usize << bits, n => n.min(256) } } else { 0 };
    let (pal, st) = (le32(d, 0)?, (w * bits).div_ceil(32) * 4);
    let (px, mst) = (pal + colores * 4, w.div_ceil(32) * 4);
    let masc = px + st * h;
    let mut o = vec![0u32; w * h];
    let mut algo = false;
    for y in 0..h {
        for x in 0..w {
            let f = px + (h - 1 - y) * st;
            let c = match bits {
                32 => le32(d, f + x * 4)? as u32,
                24 => 0xff00_0000 | *d.get(f + x * 3 + 2)? as u32 * 65536 + *d.get(f + x * 3 + 1)? as u32 * 256 + *d.get(f + x * 3)? as u32,
                1 | 4 | 8 => {
                    let i = (*d.get(f + x * bits / 8)? >> (8 - bits - x * bits % 8)) as usize & ((1 << bits) - 1);
                    0xff00_0000 | le32(d, pal + i * 4)? as u32
                }
                _ => return None,
            };
            algo |= c >> 24 != 0;
            o[y * w + x] = c;
        }
    }
    let tapa = |x: usize, y: usize| d.get(masc + (h - 1 - y) * mst + x / 8).is_some_and(|m| m >> (7 - x % 8) & 1 != 0);
    if bits < 32 || !algo {
        for y in 0..h {
            for x in 0..w {
                let p = &mut o[y * w + x];
                *p = if tapa(x, y) { 0 } else { *p | 0xff00_0000 };
            }
        }
    }
    Some((w, h, o))
}

// ---- comprimir ----
/// `que`: 0 deflate a secas, 1 zlib, 2 gzip. `tope`: hasta dónde (0: lo normal).
pub fn infla(b: &[u8], tope: usize, que: u8) -> Option<Vec<u8>> {
    let tope = if tope == 0 { TOPE } else { tope };
    let ini = match que {
        1 if b.len() > 2 && b[0] & 15 == 8 && (b[0] as u32 * 256 + b[1] as u32).is_multiple_of(31) => 2,
        1 | 2 if que == 1 || b.get(..3) != Some(&[0x1f, 0x8b, 8]) => return None,
        2 => {
            let (f, mut p) = (*b.get(3)?, 10);
            if f & 4 != 0 {
                p += 2 + le16(b, p)?;
            }
            for k in [8, 16] {
                if f & k != 0 {
                    p += b.get(p..)?.iter().position(|c| *c == 0)? + 1;
                }
            }
            p + if f & 2 != 0 { 2 } else { 0 }
        }
        _ => 0,
    };
    let (v, bien) = ru_oficina::zip::infla(b.get(ini..)?, tope);
    (bien || !v.is_empty()).then_some(v)
}
pub fn encoge(b: &[u8], que: u8) -> Vec<u8> {
    match que {
        1 => zlib(b),
        2 => {
            let mut o = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
            o.extend(deflate(b));
            o.extend(crc32(b).to_le_bytes());
            o.extend((b.len() as u32).to_le_bytes());
            o
        }
        _ => deflate(b),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::vec::Vec;
    fn dibujo(w: usize, h: usize, alfa: bool) -> Vec<u32> { (0..w * h).map(|i| (if alfa { (i * 7 % 256) as u32 } else { 255 }) << 24 | (i as u32).wrapping_mul(2_654_435) & 0xff_ffff).collect() }
    #[test]
    fn png_ida_y_vuelta() {
        for (w, h, a) in [(1, 1, false), (17, 9, true), (64, 64, false), (300, 5, true)] {
            let p = dibujo(w, h, a);
            assert!(lee(&hace_png(w, h, &p)) == Some((w, h, p)), "{w}x{h}");
        }
    }
    #[test]
    fn png_cortado_o_malo() {
        let b = hace_png(40, 40, &dibujo(40, 40, true));
        for n in 0..b.len() {
            let _ = lee(&b[..n]);
        }
        for i in 0..b.len() {
            let mut c = b.clone();
            c[i] ^= 0x55;
            let _ = lee(&c);
        }
    }
    #[test]
    fn gif_pequeno() {
        // 2x2: rojo, transparente, transparente, rojo
        let b = [&b"GIF89a"[..], &[2, 0, 2, 0, 0x80, 0, 0, 255, 0, 0, 0, 0, 255], &[0x21, 0xf9, 4, 1, 0, 0, 1, 0], &[0x2c, 0, 0, 0, 0, 2, 0, 2, 0, 0], &[2, 3, 0x44, 0x02, 0x05, 0], &[0x3b]].concat();
        let (w, h, p) = lee(&b).unwrap();
        assert_eq!((w, h), (2, 2));
        assert!(p[0] == 0xffff_0000 && p[1] == 0, "{p:x?}");
        for n in 0..b.len() {
            let _ = lee(&b[..n]);
        }
    }
    #[test]
    fn compresiones() {
        let d: Vec<u8> = (0..5000u32).map(|i| (i * i / 77) as u8).collect();
        for q in 0..3 {
            assert!(infla(&encoge(&d, q), 0, q).as_deref() == Some(&d[..]), "{q}");
        }
        assert!(infla(b"nada", 0, 2).is_none() && infla(b"nada", 0, 1).is_none());
    }
}
