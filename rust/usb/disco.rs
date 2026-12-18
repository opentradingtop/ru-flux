//! Discos y memorias USB: los sobres en los que viajan las órdenes SCSI (Bulk-Only Transport).
use crate::{u32_en, Fallo, Resultado};

pub const SOBRE: usize = 31;
pub const RESPUESTA: usize = 13;

/// El sobre con una orden. `n` son los bytes de datos que siguen, y `entra` si vienen del disco.
pub fn sobre(numero: u32, n: u32, entra: bool, orden: &[u8]) -> [u8; SOBRE] {
    let mut w = [0; SOBRE];
    w[..4].copy_from_slice(b"USBC");
    w[4..8].copy_from_slice(&numero.to_le_bytes());
    w[8..12].copy_from_slice(&n.to_le_bytes());
    w[12] = if entra { 0x80 } else { 0 };
    let k = orden.len().min(16);
    w[14] = k as u8;
    w[15..15 + k].copy_from_slice(&orden[..k]);
    w
}
/// Si la respuesta es la de esa orden, si el disco la ha cumplido y cuántos bytes se han quedado sin pasar.
pub fn respuesta(r: &[u8], numero: u32) -> Resultado<(bool, u32)> {
    if r.len() < RESPUESTA || &r[..4] != b"USBS" || u32_en(r, 4) != numero || r[12] > 1 {
        return Err(Fallo::Malo);
    }
    Ok((r[12] == 0, u32_en(r, 8)))
}

pub const LISTO: [u8; 6] = [0; 6];
pub const QUIEN: [u8; 6] = [0x12, 0, 0, 0, 36, 0];
pub const QUE_PASA: [u8; 6] = [3, 0, 0, 0, 18, 0];
pub const MEDIDA: [u8; 10] = [0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0];
/// La medida de los discos de más de 2 TB.
pub const MEDIDA16: [u8; 16] = [0x9E, 0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 0, 0];
pub const VACIA: [u8; 10] = [0x35, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// Leer o escribir `n` sectores desde el `lba`. Devuelve la orden y cuánto mide.
pub fn mueve(escribe: bool, lba: u64, n: u32) -> ([u8; 16], usize) {
    let mut o = [0; 16];
    if let (Ok(l), Ok(k)) = (u32::try_from(lba), u16::try_from(n)) {
        o[0] = if escribe { 0x2A } else { 0x28 };
        o[2..6].copy_from_slice(&l.to_be_bytes());
        o[7..9].copy_from_slice(&k.to_be_bytes());
        (o, 10)
    } else {
        o[0] = if escribe { 0x8A } else { 0x88 };
        o[2..10].copy_from_slice(&lba.to_be_bytes());
        o[10..14].copy_from_slice(&n.to_be_bytes());
        (o, 16)
    }
}
/// (sectores, bytes por sector) de la respuesta corta. `None`: el disco es tan grande que hay que preguntar con `MEDIDA16`.
pub fn medida(r: &[u8; 8]) -> Option<(u64, u32)> {
    let (ultimo, tam) = (u32::from_be_bytes([r[0], r[1], r[2], r[3]]), u32::from_be_bytes([r[4], r[5], r[6], r[7]]));
    (ultimo != u32::MAX).then_some((ultimo as u64 + 1, tam))
}
pub fn medida16(r: &[u8; 32]) -> (u64, u32) {
    let mut u = [0; 8];
    u.copy_from_slice(&r[..8]);
    (u64::from_be_bytes(u).saturating_add(1), u32::from_be_bytes([r[8], r[9], r[10], r[11]]))
}
/// El sector tiene un tamaño que el sistema sabe manejar.
pub fn sector_vale(n: u32) -> bool { n.is_power_of_two() && (512..=4096).contains(&n) }
/// Fabricante y modelo, sin los espacios de relleno ni bytes raros.
pub fn modelo(r: &[u8; 36]) -> ([u8; 24], usize) {
    let mut m = [0; 24];
    for (a, b) in m.iter_mut().zip(&r[8..32]) {
        *a = if (0x20..0x7F).contains(b) { *b } else { b' ' };
    }
    let n = m.iter().rposition(|c| *c != b' ').map_or(0, |i| i + 1);
    (m, n)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn sobres() {
        let w = sobre(7, 512, true, &mueve(false, 0x1234_5678, 1).0[..10]);
        assert_eq!(w, *b"USBC\x07\0\0\0\0\x02\0\0\x80\0\x0A\x28\0\x12\x34\x56\x78\0\0\x01\0\0\0\0\0\0\0");
        let mut r = *b"USBS\x07\0\0\0\0\0\0\0\0";
        assert_eq!(respuesta(&r, 7), Ok((true, 0)));
        assert_eq!(respuesta(&r, 8), Err(Fallo::Malo), "la respuesta de otra orden no vale");
        r[12] = 1;
        assert_eq!(respuesta(&r, 7), Ok((false, 0)));
        r[12] = 2;
        assert!(respuesta(&r, 7).is_err() && respuesta(&r[..12], 7).is_err());
    }
    #[test]
    fn discos_grandes() {
        assert_eq!(medida(&[0, 0, 7, 255, 0, 0, 2, 0]), Some((2048, 512)));
        assert_eq!(medida(&[255, 255, 255, 255, 0, 0, 2, 0]), None);
        let mut r = [0; 32];
        r[..12].copy_from_slice(&[0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 16, 0]);
        assert_eq!(medida16(&r), ((1 << 32) + 1, 4096));
        assert_eq!(mueve(true, u32::MAX as u64, 1).1, 10);
        let (o, n) = mueve(true, 1 << 32, 8);
        assert_eq!((n, o[0], &o[2..10], &o[10..14]), (16, 0x8A, &[0, 0, 0, 1, 0, 0, 0, 0][..], &[0, 0, 0, 8][..]));
    }
    #[test]
    fn nombres() {
        let mut r = [b' '; 36];
        r[8..20].copy_from_slice(b"Flash   Di\x01k");
        let (m, n) = modelo(&r);
        assert_eq!(&m[..n], b"Flash   Di k");
    }
}
