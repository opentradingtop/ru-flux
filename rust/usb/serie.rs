//! Puertos serie por USB: el de un GPS, un módem, un Arduino... Los hay que siguen la norma (CDC) y otros cuatro chips que van a
//! su manera. Aquí está cómo se arranca cada uno y cómo se le ponen la velocidad y las señales.
use crate::descriptores::Serie;
use crate::{Control, Fallo, Orden, Resultado};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chip {
    Cdc,
    /// Prolific. Los nuevos (serie G) no necesitan el saludo de los anteriores.
    Pl2303 { viejo: bool },
    Cp210x,
    Ch340,
    /// `varios`: tiene más de un puerto. `nuevo`: lleva el final de la velocidad en otro sitio.
    Ftdi { varios: bool, nuevo: bool },
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paridad { Ninguna, Impar, Par, Marca, Espacio }
/// Cómo van los datos por el cable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Linea { pub baudios: u32, pub bits: u8, pub paridad: Paridad, pub dos_paradas: bool }
impl Linea {
    /// La de casi todos los GPS.
    pub const fn de(baudios: u32) -> Linea { Linea { baudios, bits: 8, paridad: Paridad::Ninguna, dos_paradas: false } }
    /// Los 7 bytes de la norma.
    fn cdc(&self) -> [u8; 7] {
        let b = self.baudios.to_le_bytes();
        [b[0], b[1], b[2], b[3], if self.dos_paradas { 2 } else { 0 }, self.paridad as u8, self.bits]
    }
}

impl Chip {
    /// Los chips que no dicen lo que son se conocen por su fabricante y su modelo.
    pub fn de_id(fabricante: u16, modelo: u16, version: u16) -> Option<Chip> {
        Some(match (fabricante, modelo) {
            (0x067B, 0x23A3 | 0x23B3 | 0x23C3 | 0x23D3 | 0x23E3 | 0x23F3) => Chip::Pl2303 { viejo: false },
            (0x067B, 0x2303 | 0x2304) => Chip::Pl2303 { viejo: version < 0x0300 },
            (0x10C4, 0xEA60..=0xEA63 | 0xEA70 | 0xEA71 | 0x80A9) => Chip::Cp210x,
            (0x1A86, 0x7523 | 0x7522 | 0x5523 | 0xE523) | (0x4348, 0x5523) => Chip::Ch340,
            (0x0403, 0x6001) => Chip::Ftdi { varios: false, nuevo: false },
            (0x0403, 0x6014 | 0x6015) => Chip::Ftdi { varios: false, nuevo: true },
            (0x0403, 0x6010 | 0x6011) => Chip::Ftdi { varios: true, nuevo: true },
            _ => return None,
        })
    }
    pub fn nombre(&self) -> &'static str {
        match self { Chip::Cdc => "CDC", Chip::Pl2303 { .. } => "PL2303", Chip::Cp210x => "CP210x", Chip::Ch340 => "CH340", Chip::Ftdi { .. } => "FTDI" }
    }
    /// Cómo se llama en Linux el controlador de cada uno: hay programas que lo miran.
    pub fn en_linux(&self) -> &'static str {
        match self { Chip::Cdc => "cdc_acm", Chip::Pl2303 { .. } => "pl2303", Chip::Cp210x => "cp210x", Chip::Ch340 => "ch341-uart", Chip::Ftdi { .. } => "ftdi_sio" }
    }
    /// Deja el chip listo. Después hay que ponerle la línea y las señales.
    pub fn arranca(&self, s: &Serie, c: &mut impl Control) -> Resultado<()> {
        let n = s.control as u16;
        match self {
            Chip::Cdc | Chip::Pl2303 { viejo: false } => Ok(()),
            Chip::Pl2303 { viejo: true } => {
                // el saludo que espera el chip: lecturas y escrituras de sus registros, en este orden
                const SALUDO: [(bool, u16, u16); 11] = [(true, 0x8484, 0), (false, 0x0404, 0), (true, 0x8484, 0), (true, 0x8383, 0), (true, 0x8484, 0), (false, 0x0404, 1), (true, 0x8484, 0), (true, 0x8383, 0), (false, 0, 1), (false, 1, 0), (false, 2, 0x44)];
                for (lee, valor, indice) in SALUDO {
                    if lee { c.pide(Orden::nueva(0xC0, 1, valor, indice), &mut [0])?; } else { c.manda(Orden::nueva(0x40, 1, valor, indice), &[])? }
                }
                Ok(())
            }
            Chip::Cp210x => c.manda(Orden::nueva(0x41, 0, 1, n), &[]),
            Chip::Ch340 => {
                c.pide(Orden::nueva(0xC0, 0x5F, 0, 0), &mut [0; 2])?;
                c.manda(Orden::nueva(0x40, 0xA1, 0, 0), &[])
            }
            Chip::Ftdi { .. } => {
                c.manda(Orden::nueva(0x40, 0, 0, self.puerta(s)), &[])?;
                c.manda(Orden::nueva(0x40, 9, 16, self.puerta(s)), &[]) // entrega lo que tenga cada 16 ms
            }
        }
    }
    pub fn linea(&self, s: &Serie, l: &Linea, c: &mut impl Control) -> Resultado<()> {
        if !(50..=12_000_000).contains(&l.baudios) || !(5..=8).contains(&l.bits) {
            return Err(Fallo::Malo);
        }
        let (n, p) = (s.control as u16, l.paridad as u16);
        match self {
            Chip::Cdc => tolera(c.manda(Orden::nueva(0x21, 0x20, 0, n), &l.cdc())),
            Chip::Pl2303 { .. } => c.manda(Orden::nueva(0x21, 0x20, 0, n), &l.cdc()),
            Chip::Cp210x => {
                c.manda(Orden::nueva(0x41, 0x1E, 0, n), &l.baudios.to_le_bytes())?;
                c.manda(Orden::nueva(0x41, 3, (l.bits as u16) << 8 | p << 4 | if l.dos_paradas { 2 } else { 0 }, n), &[])
            }
            Chip::Ch340 => {
                let v = ch340_divisor(l.baudios).ok_or(Fallo::Malo)?;
                c.manda(Orden::nueva(0x40, 0x9A, 0x1312, v | 0x80), &[])?;
                let paridad = [0, 0x08, 0x18, 0x28, 0x38][p as usize];
                c.manda(Orden::nueva(0x40, 0x9A, 0x2518, 0xC0 | paridad | if l.dos_paradas { 4 } else { 0 } | (l.bits - 5) as u16), &[])
            }
            Chip::Ftdi { nuevo, .. } => {
                let d = ftdi_divisor(l.baudios).ok_or(Fallo::Malo)?;
                let alto = (d >> 16) as u16;
                c.manda(Orden::nueva(0x40, 3, d as u16, if *nuevo { alto << 8 | self.puerta(s) } else { alto }), &[])?;
                c.manda(Orden::nueva(0x40, 4, l.bits.max(7) as u16 | p << 8 | if l.dos_paradas { 2 << 11 } else { 0 }, self.puerta(s)), &[])
            }
        }
    }
    /// DTR (hay alguien escuchando) y RTS (puede mandar). Muchos GPS no mandan nada hasta ver DTR.
    pub fn senales(&self, s: &Serie, dtr: bool, rts: bool, c: &mut impl Control) -> Resultado<()> {
        let (d, r, n) = (dtr as u16, rts as u16, s.control as u16);
        match self {
            Chip::Cdc => tolera(c.manda(Orden::nueva(0x21, 0x22, d | r << 1, n), &[])),
            Chip::Pl2303 { .. } => c.manda(Orden::nueva(0x21, 0x22, d | r << 1, n), &[]),
            Chip::Cp210x => c.manda(Orden::nueva(0x41, 7, d | r << 1 | 0x0300, n), &[]),
            Chip::Ch340 => c.manda(Orden::nueva(0x40, 0xA4, !(d << 5 | r << 6), 0), &[]),
            Chip::Ftdi { .. } => {
                c.manda(Orden::nueva(0x40, 1, d | 0x0100, self.puerta(s)), &[])?;
                c.manda(Orden::nueva(0x40, 1, r << 1 | 0x0200, self.puerta(s)), &[])
            }
        }
    }
    /// Los FTDI de varios puertos los numeran desde 1; el de uno solo usa el 0.
    fn puerta(&self, s: &Serie) -> u16 { if matches!(self, Chip::Ftdi { varios: true, .. }) { s.datos as u16 + 1 } else { 0 } }
    /// Deja en `b` solo los datos, y devuelve cuántos: los FTDI ponen dos bytes de estado al principio de cada paquete.
    pub fn limpia(&self, paquete: u16, b: &mut [u8]) -> usize {
        if !matches!(self, Chip::Ftdi { .. }) {
            return b.len();
        }
        let (paso, mut n) = ((paquete as usize).max(3), 0);
        for i in (0..b.len()).step_by(paso) {
            let (a, z) = (i + 2, (i + paso).min(b.len()));
            if a < z {
                b.copy_within(a..z, n);
                n += z - a;
            }
        }
        n
    }
}

/// Los de la norma pueden no tener velocidad ni señales (un GPS no va por ningún cable serie de verdad) y decir que no a esas órdenes:
/// no es motivo para no usarlos.
fn tolera(r: Resultado<()>) -> Resultado<()> { if r == Err(Fallo::Parado) { Ok(()) } else { r } }

/// Va a 48 MHz partido por 8, 64, 512 o 4096 (o la mitad) y por un número de 2 a 256: se prueban todos y gana el más cercano.
fn ch340_divisor(b: u32) -> Option<u16> {
    let mut mejor: Option<(u64, u16)> = None;
    for (parte, medio) in [(3u32, 0u32), (3, 1), (2, 0), (2, 1), (1, 0), (1, 1), (0, 0), (0, 1)] {
        let reloj = 48_000_000u64 >> (12 - 3 * parte - medio);
        let d = (reloj + b as u64 / 2) / b as u64;
        if !(2..=256).contains(&d) {
            continue;
        }
        let error = (reloj * 1000 / d).abs_diff(b as u64 * 1000);
        if mejor.is_none_or(|m| error < m.0) {
            mejor = Some((error, ((256 - d) as u16) << 8 | (medio as u16) << 2 | parte as u16));
        }
    }
    mejor.filter(|m| m.0 <= b as u64 * 30).map(|m| m.1) // más de un 3 % de error no se entendería
}
/// Va a 3 MHz partido por un número con octavos, que se codifican en un orden propio.
fn ftdi_divisor(b: u32) -> Option<u32> {
    const OCTAVOS: [u32; 8] = [0, 3, 2, 4, 1, 5, 6, 7];
    let d = (48_000_000u64 / b.max(1) as u64).div_ceil(2) as u32; // en octavos
    match d {
        0..8 => None,
        8 => Some(0),
        12 => Some(1),
        _ => (d >> 3 < 0x4000).then(|| d >> 3 | OCTAVOS[(d & 7) as usize] << 14),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::descriptores::{funciones, pruebas::ublox, Clase, Par, Punto};
    const FTDI: Chip = Chip::Ftdi { varios: false, nuevo: false };
    #[derive(Default)]
    struct Apunta(Vec<(Orden, Vec<u8>)>);
    impl Control for Apunta {
        fn manda(&mut self, o: Orden, d: &[u8]) -> Resultado<()> { assert!(!o.entra()); self.0.push((o, d.to_vec())); Ok(()) }
        fn pide(&mut self, o: Orden, d: &mut [u8]) -> Resultado<usize> { assert!(o.entra()); self.0.push((o, vec![])); Ok(d.len()) }
    }
    fn serie(chip: Chip, datos: u8, viene: u8, va: u8) -> Serie {
        let p = |num, entra| Punto { num, entra, clase: Clase::Masiva, paquete: 64, cada: 0 };
        Serie { chip, control: datos, datos, par: Par { viene: p(viene, true), va: p(va, false) } }
    }
    #[test]
    fn norma() {
        let f = funciones(&ublox(), (0x1546, 0x01A7), 0x100);
        let s = f.series.iter().next().unwrap();
        let mut a = Apunta::default();
        s.chip.arranca(s, &mut a).unwrap();
        s.chip.linea(s, &Linea::de(9600), &mut a).unwrap();
        s.chip.senales(s, true, true, &mut a).unwrap();
        assert_eq!(a.0, [(Orden::nueva(0x21, 0x20, 0, 0), vec![0x80, 0x25, 0, 0, 0, 0, 8]), (Orden::nueva(0x21, 0x22, 3, 0), vec![])]);
    }
    #[test]
    fn sin_velocidad() {
        struct No(Fallo);
        impl Control for No {
            fn manda(&mut self, _: Orden, _: &[u8]) -> Resultado<()> { Err(self.0) }
            fn pide(&mut self, _: Orden, _: &mut [u8]) -> Resultado<usize> { Err(self.0) }
        }
        let pon = |chip: Chip, f| { let s = serie(chip, 0, 1, 2); (chip.linea(&s, &Linea::de(9600), &mut No(f)), chip.senales(&s, true, true, &mut No(f))) };
        assert_eq!(pon(Chip::Cdc, Fallo::Parado), (Ok(()), Ok(())));
        assert_eq!(pon(Chip::Cdc, Fallo::Ido), (Err(Fallo::Ido), Err(Fallo::Ido)));
        assert_eq!(pon(Chip::Cp210x, Fallo::Parado), (Err(Fallo::Parado), Err(Fallo::Parado)));
    }
    #[test]
    fn velocidades_del_ch340() {
        let real = |v: u16| { let (ps, f, d) = (v as u32 & 3, v as u32 >> 2 & 1, 256 - (v as u32 >> 8)); (48_000_000 >> (12 - 3 * ps - f)) / d };
        for b in [300, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600] {
            let r = real(ch340_divisor(b).unwrap());
            assert!(r.abs_diff(b) * 100 <= b * 3, "{b}: {r}");
        }
        assert_eq!((ch340_divisor(9600), ch340_divisor(115200)), (Some(0xB202), Some(0xCC03)));
        assert!(ch340_divisor(20).is_none());
    }
    #[test]
    fn velocidades_de_ftdi() {
        // los valores que da el fabricante
        assert_eq!([300, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600].map(|b| ftdi_divisor(b).unwrap()),
            [0x2710, 0x4E2, 0x271, 0x4138, 0x809C, 0xC04E, 0xC034, 0x1A, 0x0D, 0x4006, 0x8003]);
        assert_eq!((ftdi_divisor(3_000_000), ftdi_divisor(2_000_000), ftdi_divisor(12_000_000)), (Some(0), Some(1), None));
    }
    #[test]
    fn estado_de_ftdi() {
        let mut b: Vec<u8> = vec![1, 0x60];
        b.extend([b'a'; 62]);
        b.extend([1, 0x60, b'b', b'c']);
        let n = FTDI.limpia(64, &mut b);
        assert_eq!((n, b[61], &b[62..64]), (64, b'a', &b"bc"[..]));
        assert_eq!(FTDI.limpia(64, &mut [1, 0x60]), 0);
        assert_eq!(Chip::Cdc.limpia(64, &mut [1, 0x60]), 2);
    }
    #[test]
    fn todos_los_chips() {
        for chip in [Chip::Cdc, Chip::Pl2303 { viejo: true }, Chip::Pl2303 { viejo: false }, Chip::Cp210x, Chip::Ch340, FTDI, Chip::Ftdi { varios: true, nuevo: true }] {
            let s = serie(chip, 0, 1, 2);
            let mut a = Apunta::default();
            chip.arranca(&s, &mut a).unwrap();
            for paridad in [Paridad::Ninguna, Paridad::Impar, Paridad::Par, Paridad::Marca, Paridad::Espacio] {
                for bits in 5..=8 {
                    chip.linea(&s, &Linea { baudios: 4800, bits, paridad, dos_paradas: true }, &mut a).unwrap();
                }
            }
            chip.senales(&s, true, false, &mut a).unwrap();
            assert_eq!(chip.linea(&s, &Linea::de(0), &mut a), Err(Fallo::Malo), "{chip:?}");
        }
let ultima = |chip: Chip, datos| { let mut a = Apunta::default(); chip.linea(&serie(chip, datos, 1, 2), &Linea::de(460_800), &mut a).unwrap(); a.0[0].0.indice };
        assert_eq!((ultima(FTDI, 0), ultima(Chip::Ftdi { varios: true, nuevo: true }, 1)), (0, 2));
        assert_eq!((ultima(FTDI, 0), ftdi_divisor(1_000_000)), (0, Some(3)));
    }
}
