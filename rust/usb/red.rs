//! Red por USB: el móvil Android (RNDIS), los adaptadores de la norma (CDC-ECM) y el iPhone. Cómo va metida cada trama en lo que
//! cruza el cable.
use crate::descriptores::TipoRed;
use crate::u32_en;

/// Lo más grande que mide una trama de red.
pub const TRAMA: usize = 1514;
/// Lo que hay que dejar delante y detrás de una trama al mandarla.
pub const SOBRA: usize = 44 + TRAMA;

/// Mete la trama `t` en `b` como la espera el aparato. Devuelve cuánto hay que mandar, o 0 si no cabe.
pub fn envuelve(tipo: TipoRed, t: &[u8], b: &mut [u8]) -> usize {
    let (delante, n) = match tipo {
        TipoRed::Rndis => (44, 44 + t.len()),
        TipoRed::Ecm => (0, t.len()),
        TipoRed::Iphone => (0, TRAMA), // siempre del mismo tamaño, con ceros detrás
    };
    let Some(b) = b.get_mut(..n).filter(|_| t.len() <= TRAMA) else { return 0 };
    b.fill(0);
    b[delante..delante + t.len()].copy_from_slice(t);
    if tipo == TipoRed::Rndis {
        for (i, v) in [(0, 1), (4, n as u32), (8, 36), (12, t.len() as u32)] {
            b[i..i + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    n
}
/// La trama que empieza en `desde` y dónde empieza la siguiente. Una trama vacía es basura que hay que saltar; `None`, que ya
/// no queda nada.
pub fn saca(tipo: TipoRed, b: &[u8], desde: usize) -> Option<(&[u8], usize)> {
    let r = b.get(desde..).filter(|r| !r.is_empty())?;
    let sana = |t: Option<&'_ [u8]>| -> usize { t.map_or(0, |t| if t.len() <= TRAMA { t.len() } else { 0 }) };
    match tipo {
        TipoRed::Ecm => Some((&r[..sana(Some(r))], b.len())),
        TipoRed::Iphone => {
            let t = r.get(2..); // dos bytes de relleno para que la cabecera IP quede alineada
            Some((&t.unwrap_or(&[])[..sana(t)], b.len()))
        }
        TipoRed::Rndis => {
            let (que, n, sitio, largo) = (u32_en(r, 0), u32_en(r, 4) as usize, u32_en(r, 8) as usize, u32_en(r, 12) as usize);
            if que != 1 || n < 44 || n > r.len() {
                return Some((&[], b.len()));
            }
            let t = sitio.checked_add(8).and_then(|a| r[..n].get(a..a.checked_add(largo)?));
            Some((&t.unwrap_or(&[])[..sana(t)], desde + n))
        }
    }
}

/// Las órdenes del protocolo RNDIS. `numero` sirve para reconocer la respuesta.
pub struct Mensaje { b: [u8; 76], n: usize }
impl Mensaje {
    fn de(n: usize, campos: &[(usize, u32)]) -> Mensaje {
        let mut b = [0; 76];
        for (i, v) in campos {
            b[*i..i + 4].copy_from_slice(&v.to_le_bytes());
        }
        Mensaje { b, n }
    }
    pub fn bytes(&self) -> &[u8] { &self.b[..self.n] }
    pub fn hola(numero: u32, cabe: u32) -> Mensaje { Mensaje::de(24, &[(0, 2), (4, 24), (8, numero), (12, 1), (20, cabe)]) }
    /// Pregunta la dirección de red.
    pub fn mac(numero: u32) -> Mensaje { Mensaje::de(76, &[(0, 4), (4, 76), (8, numero), (12, 0x0101_0101), (16, 48), (20, 20)]) }
    /// Que deje pasar las tramas.
    pub fn abre(numero: u32) -> Mensaje { Mensaje::de(32, &[(0, 5), (4, 32), (8, numero), (12, 0x0001_010E), (16, 4), (20, 20), (28, 0x0B)]) }
    /// `Some(bien)` si `r` es la respuesta a esta orden.
    pub fn respondido(&self, r: &[u8]) -> Option<bool> {
        (u32_en(r, 0) == u32_en(&self.b, 0) | 0x8000_0000 && u32_en(r, 8) == u32_en(&self.b, 8)).then(|| u32_en(r, 12) == 0)
    }
}
/// La dirección de red que viene en la respuesta a `Mensaje::mac`.
pub fn mac_de(r: &[u8]) -> Option<[u8; 6]> {
    let (n, sitio) = (u32_en(r, 16), u32_en(r, 20) as usize);
    let m = r.get(sitio.checked_add(8)?..)?.get(..6)?;
    (n >= 6).then(|| [m[0], m[1], m[2], m[3], m[4], m[5]])
}
/// La dirección de red escrita en un texto del aparato: doce cifras hexadecimales en UTF-16.
pub fn mac_de_texto(r: &[u8]) -> Option<[u8; 6]> {
    let mut m = [0; 6];
    let cifra = |i: usize| (*r.get(2 + i * 2)? as char).to_digit(16).map(|d| d as u8);
    for (i, b) in m.iter_mut().enumerate() {
        *b = cifra(i * 2)? << 4 | cifra(i * 2 + 1)?;
    }
    Some(m)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use TipoRed::*;
    #[test]
    fn ida_y_vuelta() {
        for tipo in [Rndis, Ecm] {
            for n in [1, 60, 1514] {
                let t: Vec<u8> = (0..n).map(|i| i as u8).collect();
                let mut b = [9; SOBRA];
                let k = envuelve(tipo, &t, &mut b);
                assert_eq!(saca(tipo, &b[..k], 0), Some((&t[..], k)));
                assert_eq!(saca(tipo, &b[..k], k), None);
            }
            assert_eq!(envuelve(tipo, &[0; 1515], &mut [0; 4000]), 0);
        }
        let mut b = [9; SOBRA];
        assert_eq!(envuelve(Iphone, &[1; 60], &mut b), 1514);
        assert_eq!((b[59], b[60], b[1513]), (1, 0, 0));
        assert_eq!(saca(Iphone, &[0, 0, 5, 6], 0), Some((&[5, 6][..], 4)));
    }
    #[test]
    fn varias_tramas_juntas() {
        let (mut b, mut k) = (vec![0; 4000], 0);
        for n in [60, 100, 1514] {
            k += envuelve(Rndis, &vec![n as u8; n], &mut b[k..]);
        }
        let (mut i, mut v) = (0, vec![]);
        while let Some((t, sig)) = saca(Rndis, &b[..k], i) {
            v.push(t.len());
            assert!(sig > i);
            i = sig;
        }
        assert_eq!(v, [60, 100, 1514]);
    }
    #[test]
    fn basura() {
        let mut n = 7u64;
        for _ in 0..200_000 {
            let mut b: Vec<u8> = (0..60).map(|_| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; n as u8 }).collect();
            b[..4].copy_from_slice(&[1, 0, 0, 0]);
            if n & 1 << 30 != 0 { b[5..8].fill(0); b[9..12].fill(0); b[13..16].fill(0) }
            for t in [Rndis, Ecm, Iphone] {
                let mut i = 0;
                while let Some((_, s)) = saca(t, &b, i) { assert!(s > i); i = s }
            }
            mac_de(&b);
            mac_de_texto(&b);
        }
    }
    #[test]
    fn direcciones() {
        let t: Vec<u8> = [26, 3].into_iter().chain("02aBcD0f1E99".bytes().flat_map(|c| [c, 0])).collect();
        assert_eq!(mac_de_texto(&t), Some([2, 0xAB, 0xCD, 0x0F, 0x1E, 0x99]));
        assert_eq!(mac_de_texto(&t[..20]), None);
        let m = Mensaje::hola(3, 16384);
        let mut r = [0; 52];
        (r[0], r[3], r[8]) = (2, 0x80, 3);
        assert_eq!(m.respondido(&r), Some(true));
        r[12] = 1;
        assert_eq!(m.respondido(&r), Some(false));
        r[8] = 4;
        assert_eq!(m.respondido(&r), None, "es la de otra orden");
    }
}
