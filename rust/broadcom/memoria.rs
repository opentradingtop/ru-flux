//! La memoria de calibración de la tarjeta (la SPROM): 220 palabras que graba el fabricante con su dirección, lo que puede emitir
//! cada antena y cómo está hecha la placa. Aquí se comprueba y se entiende; nunca se escribe en ella.
use crate::radio::{Ficha, Lado};

pub const PALABRAS: usize = 220;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Todo ceros o todo unos: ahí no hay memoria.
    Vacia,
    /// La suma de comprobación que lleva escrita y la que sale.
    Suma(u8, u8),
    /// Una versión que no es la de estas tarjetas.
    Version(u8),
}

pub struct Memoria {
    pub version: u8,
    pub placa: u16,
    pub mac: [u8; 6],
    pub pais: [u8; 2],
    pub ficha: Ficha,
    /// Las antenas que hay, y con cuáles se envía y se recibe (un bit cada una).
    pub antenas: u8,
    pub envia: u8,
    pub recibe: u8,
    /// Qué conmutador de antenas lleva.
    pub conmutador: u8,
    /// Lo que gana cada antena, en cuartos de decibelio.
    pub ganancia: [i8; 2],
    /// Cuántos grados tiene que cambiar para que convenga calibrar otra vez.
    pub grados: u8,
}

/// Suma de comprobación de lo que hay antes del último byte.
fn suma(p: &[u16]) -> u8 {
    let bytes = p.iter().flat_map(|w| w.to_le_bytes()).take(p.len() * 2 - 1);
    !bytes.fold(0xffu8, |s, b| (0..8).fold(s ^ b, |s, _| if s & 1 != 0 { s >> 1 ^ 0xab } else { s >> 1 }))
}

pub fn entiende(p: &[u16; PALABRAS]) -> Result<Memoria, Error> {
    if p.iter().all(|&w| w == 0) || p.iter().all(|&w| w == 0xffff) {
        return Err(Error::Vacia);
    }
    let [version, escrita] = p[PALABRAS - 1].to_le_bytes();
    let sale = suma(p);
    if sale != escrita {
        return Err(Error::Suma(escrita, sale));
    }
    if !(8..=9).contains(&version) {
        return Err(Error::Version(version));
    }
    // las direcciones van en bytes, como en las hojas del fabricante
    let en = |b: usize| p[b / 2];
    let par = |b: usize| en(b).to_le_bytes();
    let largo = |b: usize| en(b) as u32 | (en(b + 2) as u32) << 16;
    // una particularidad sin grabar es que no la tiene
    let grabada = |v: u32| if v == u32::MAX { 0 } else { v };
    let mut mac = [0; 6];
    for (k, m) in mac.chunks_mut(2).enumerate() {
        m.copy_from_slice(&en(0x8c + 2 * k).to_be_bytes());
    }
    let frontal = en(0xae);
    let lado = [0xc0, 0xe0].map(|b| Lado { tope: par(b)[0], curva: [en(b + 2) as i16, en(b + 4) as i16, en(b + 6) as i16] });
    // decibelios en los seis bits de abajo y cuartos en los dos de arriba; sin grabar, 2 dB
    let ganancia = par(0x9e).map(|g| if g == 0xff { 8 } else { (g << 2 | g >> 6) as i8 });
    let cadenas = en(0xa2);
    Ok(Memoria {
        version,
        placa: en(0x82),
        mac,
        pais: en(0x92).to_be_bytes(),
        antenas: par(0x9c)[0],
        envia: (cadenas & 0xf) as u8,
        recibe: (cadenas >> 4 & 0xf) as u8,
        conmutador: (cadenas >> 8) as u8,
        ganancia,
        grados: match par(0xbc)[0] {
            g @ 1..=64 => g,
            _ => 40,
        },
        ficha: Ficha {
            placa: grabada(largo(0x84)),
            placa2: grabada(largo(0x88)),
            medida_directa: frontal & 1 != 0,
            amplificador: (frontal >> 1 & 3) as u8,
            rango_medida: (frontal >> 3 & 0x1f) as u8,
            aislamiento: (frontal >> 8 & 7) as u8,
            antenas: (frontal >> 11) as u8,
            temp_ajuste: par(0xb2)[0],
            resta_cck: en(0x140),
            resta_ofdm: largo(0x142),
            resta_mcs: core::array::from_fn(|k| en(0x152 + 2 * k)),
            resta_cdd: (en(0x192) & 0xf) as u8,
            resta_stbc: (en(0x194) & 0xf) as u8,
            resta_40: (en(0x196) & 0xf) as u8,
            lado,
        },
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn una() -> [u16; PALABRAS] {
        let mut p = [0xffffu16; PALABRAS];
        for (b, v) in [
            (0x82, 0x1305), (0x84, 0x1201), (0x86, 0), (0x88, 0x0602), (0x8a, 0), (0x8c, 0x0011), (0x8e, 0x2233), (0x90, 0x4455), (0x92, 0x5830),
            (0x9c, 0x0303), (0x9e, 0x42ff), (0xa2, 0x0233), (0xae, 0x1f15), (0xb2, 0x7821), (0xbc, 0x0114), (0xc0, 0x324a), (0xc2, 0xfe90), (0xc4, 0x16f0),
            (0xc6, 0xfa80), (0xe0, 0x324c), (0xe2, 0xfe91), (0xe4, 0x16f1), (0xe6, 0xfa81), (0x140, 0x1100), (0x142, 0x4444), (0x144, 0x8866), (0x152, 0x2222),
            (0x160, 0x7777), (0x192, 0x0031), (0x194, 0x0042), (0x196, 0x0053), (0x1b6, 0x0008),
        ] {
            p[b / 2] = v;
        }
        p[PALABRAS - 1] |= (suma(&p) as u16) << 8;
        p
    }
    #[test]
    fn se_entiende() {
        // los primeros valores de la tabla de esta suma, que son conocidos
        assert_eq!([1u8, 2, 0x80].map(|b| (0..8).fold(b, |s, _| if s & 1 != 0 { s >> 1 ^ 0xab } else { s >> 1 })), [0xf7, 0xb9, 0xab]);
        let m = entiende(&una()).ok().unwrap();
        assert_eq!((m.version, m.mac, &m.pais, m.placa), (8, [0, 0x11, 0x22, 0x33, 0x44, 0x55], b"X0", 0x1305));
        assert_eq!((m.antenas, m.envia, m.recibe, m.conmutador, m.ganancia, m.grados), (3, 3, 3, 2, [8, 9], 20));
        let f = m.ficha;
        assert_eq!((f.placa, f.placa2, f.medida_directa, f.amplificador, f.rango_medida, f.aislamiento, f.antenas), (0x1201, 0x602, true, 2, 2, 7, 3));
        assert_eq!((f.lado[0].tope, f.lado[1].curva), (0x4a, [-367, 0x16f1, -1407]));
        assert_eq!((f.resta_ofdm, f.resta_mcs[0], f.resta_mcs[7], f.resta_cdd, f.resta_stbc, f.resta_40, f.temp_ajuste), (0x8866_4444, 0x2222, 0x7777, 1, 2, 3, 0x21));
    }
    #[test]
    fn mala_no_vale() {
        assert_eq!(entiende(&[0xffff; PALABRAS]).err(), Some(Error::Vacia));
        assert_eq!(entiende(&[0; PALABRAS]).err(), Some(Error::Vacia));
        let mut p = una();
        p[70] ^= 0x10;
        assert!(matches!(entiende(&p).err(), Some(Error::Suma(a, b)) if a != b));
        let mut p = una();
        p[PALABRAS - 1] = 4;
        p[PALABRAS - 1] |= (suma(&p) as u16) << 8;
        assert_eq!(entiende(&p).err(), Some(Error::Version(4)));
    }
}
