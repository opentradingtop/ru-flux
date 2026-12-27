//! Sacar del controlador de Broadcom para Linux el programa que corre dentro de su tarjeta WiFi BCM4322 (la de los MacBook de 2008 a
//! 2010). Es de Broadcom y no se puede repartir con Ru Flux: cada uno lo baja para su equipo, como hace Debian. Llega en un
//! `.tar.bz2` de 13 MB, y dentro hay un archivo objeto con el programa y los valores de sus registros. Aquí se descomprime (`bz2`), se
//! busca ese archivo (`Tar`), se sacan los tres trozos (`objeto`) y se ponen en la forma en la que los usa Linux (`forma`), la misma que
//! saca `b43-fwcutter`. Solo vale si al final son, byte a byte, los que conoce Ru Flux (`rust/broadcom/programa.rs`).
//! Escrito desde cero; no depende del sistema.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::vec::Vec;
pub mod bz2;
#[path = "../broadcom/programa.rs"]
pub mod programa;
#[path = "../paquete/sumas.rs"]
pub mod sumas;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Error {
    /// Está cortado, estropeado o no es lo que se esperaba.
    Formato = 1,
    /// Es un archivo de los que se entienden, pero no lleva dentro lo que se busca.
    Falta = 2,
    /// Lo lleva, pero es de otra versión: no es el que Ru Flux conoce.
    Otro = 3,
    /// Lo ha parado el usuario.
    Parado = 4,
}
pub type Res<T> = Result<T, Error>;
/// Lo que se busca dentro del `.tar`.
const OBJETO: &[u8] = b"/linux/wl_apsta.o";
/// Los tres trozos del archivo objeto, en el orden de `programa::JUEGOS[0]`.
const TROZOS: [&[u8]; 3] = [b"d11ucode16_mimo", b"d11n0initvals16", b"d11n0bsinitvals16"];
/// Ese archivo mide tres megas y pico.
const TOPE: usize = 32 << 20;

fn n16(b: &[u8], o: usize) -> Res<usize> { b.get(o..o + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).ok_or(Error::Formato) }
fn n32(b: &[u8], o: usize) -> Res<usize> { b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize).ok_or(Error::Formato) }

/// Un `.tar` que va llegando a trozos: se queda con el archivo que se busca.
#[derive(Default)]
struct Tar { cab: Vec<u8>, faltan: usize, relleno: usize, dentro: bool, pub sale: Vec<u8>, pub ya: bool }
impl Tar {
    fn mas(&mut self, mut d: &[u8]) -> Res<()> {
        while !d.is_empty() && !self.ya {
            if self.faltan > 0 {
                let n = self.faltan.min(d.len());
                if self.dentro {
                    self.sale.extend_from_slice(&d[..n]);
                }
                self.faltan -= n;
                d = &d[n..];
                self.ya = self.dentro && self.faltan == 0;
                continue;
            }
            if self.relleno > 0 {
                let n = self.relleno.min(d.len());
                self.relleno -= n;
                d = &d[n..];
                continue;
            }
            let n = (512 - self.cab.len()).min(d.len());
            self.cab.extend_from_slice(&d[..n]);
            d = &d[n..];
            if self.cab.len() < 512 {
                return Ok(());
            }
            self.cabecera()?;
            self.cab.clear();
        }
        Ok(())
    }
    fn cabecera(&mut self) -> Res<()> {
        let c = &self.cab;
        if c.iter().all(|&x| x == 0) {
            return Ok(()); // el final
        }
        // la suma de la cabecera, con los ocho bytes donde va escrita como si fueran espacios
        let octal = |t: &[u8]| t.iter().skip_while(|c| **c == b' ').take_while(|c| (b'0'..=b'7').contains(c)).fold(0usize, |n, c| n.saturating_mul(8).saturating_add((c - b'0') as usize));
        let suma: usize = c.iter().enumerate().map(|(i, &x)| if (148..156).contains(&i) { 32 } else { x as usize }).sum();
        if suma != octal(&c[148..156]) {
            return Err(Error::Formato);
        }
        let nombre = c[..100].split(|x| *x == 0).next().unwrap_or(&[]);
        self.faltan = octal(&c[124..136]);
        self.relleno = self.faltan.wrapping_neg() % 512;
        self.dentro = matches!(c[156], 0 | b'0') && nombre.ends_with(OBJETO) && self.faltan > 0;
        if self.dentro && self.faltan > TOPE { Err(Error::Formato) } else { Ok(()) }
    }
}

/// Los trozos que se buscan en un archivo objeto (ELF de 32 bits, sin enlazar).
fn objeto(b: &[u8]) -> Res<[&[u8]; 3]> {
    if b.get(..6) != Some(b"\x7fELF\x01\x01") {
        return Err(Error::Formato);
    }
    let (donde, mide, n) = (n32(b, 32)?, n16(b, 46)?, n16(b, 48)?);
    if mide < 40 {
        return Err(Error::Formato);
    }
    // de una sección: el campo `que` (1 el tipo, 4 dónde empieza, 5 cuánto mide, 6 con cuál va)
    let sec = |i: usize, que: usize| if i < n { n32(b, donde.checked_add(i * mide + que * 4).ok_or(Error::Formato)?) } else { Err(Error::Formato) };
    let mut sale: [Option<&[u8]>; 3] = [None; 3];
    for t in (0..n).filter(|&i| sec(i, 1) == Ok(2)) {
        let (de, largo, letras) = (sec(t, 4)?, sec(t, 5)?, sec(sec(t, 6)?, 4)?);
        for o in (0..largo / 16).map(|k| de.checked_add(k * 16)) {
            let o = o.ok_or(Error::Formato)?;
            let (nombre, valor, largo, s) = (n32(b, o)?, n32(b, o + 4)?, n32(b, o + 8)?, n16(b, o + 14)?);
            if largo == 0 || s == 0 || s >= n || sec(s, 1)? == 8 {
                continue;
            }
            let Some(t) = letras.checked_add(nombre).and_then(|p| b.get(p..)) else { continue };
            for (q, x) in TROZOS.iter().zip(&mut sale) {
                if t.starts_with(q) && t.get(q.len()) == Some(&0) {
                    let a = sec(s, 4)?.checked_add(valor).ok_or(Error::Formato)?;
                    *x = Some(b.get(a..a.checked_add(largo).ok_or(Error::Formato)?).ok_or(Error::Formato)?);
                }
            }
        }
    }
    match sale {
        [Some(a), Some(b), Some(c)] => Ok([a, b, c]),
        _ => Err(Error::Falta),
    }
}
/// Las instrucciones: palabras de 32 bits, al revés de como van en el controlador, y delante qué es, la versión 1 y cuántos bytes hay.
fn instrucciones(t: &[u8]) -> Res<Vec<u8>> {
    let mut o = b"u\x01\0\0".to_vec();
    o.extend((t.len() as u32).to_be_bytes());
    let (p, resto) = t.as_chunks::<4>();
    o.extend(p.iter().flat_map(|w| [w[3], w[2], w[1], w[0]]));
    if resto.is_empty() && !p.is_empty() { Ok(o) } else { Err(Error::Formato) }
}
/// Los valores: cada uno es registro, tamaño y valor, hasta una marca. En el archivo, el tamaño va en el bit de arriba del registro.
fn valores(t: &[u8]) -> Res<Vec<u8>> {
    let (mut o, mut n) = (b"i\x01\0\0\0\0\0\0".to_vec(), 0u32);
    for e in t.as_chunks::<8>().0 {
        let (r, m) = (u16::from_le_bytes([e[0], e[1]]), u16::from_le_bytes([e[2], e[3]]));
        if r == 0xffff {
            o[4..8].copy_from_slice(&n.to_be_bytes());
            return Ok(o);
        }
        match m {
            4 => { o.extend((r | 0x8000).to_be_bytes()); o.extend([e[7], e[6], e[5], e[4]]) }
            2 => { o.extend(r.to_be_bytes()); o.extend([e[5], e[4]]) }
            _ => return Err(Error::Formato),
        }
        n += 1;
    }
    Err(Error::Formato)
}
/// De un archivo objeto, los tres del programa, si son los que se conocen.
pub fn del_objeto(b: &[u8]) -> Res<[Vec<u8>; 3]> {
    let [i, v, w] = objeto(b)?;
    let sale = [instrucciones(i)?, valores(v)?, valores(w)?];
    let bien = sale.iter().zip(programa::JUEGOS[0].archivos).all(|(d, a)| sumas::Sha256::de(d) == a.1);
    if bien { Ok(sale) } else { Err(Error::Otro) }
}
/// De lo que se haya bajado o elegido: el `.tar.bz2`, o el archivo objeto que lleva dentro. `sigue` dice por dónde va (en milésimas) y para si
/// contesta que no.
pub fn saca(b: &[u8], mut sigue: impl FnMut(u32) -> bool) -> Res<[Vec<u8>; 3]> {
    if !b.starts_with(b"BZh") {
        return del_objeto(b);
    }
    let mut t = Tar::default();
    bz2::abre(b, |d, por| {
        t.mas(d)?;
        if !sigue((por as u64 * 1000 / b.len() as u64) as u32) { Err(Error::Parado) } else { Ok(!t.ya) }
    })?;
    if t.ya { del_objeto(&t.sale) } else { Err(Error::Falta) }
}

#[cfg(test)]
mod pruebas;
