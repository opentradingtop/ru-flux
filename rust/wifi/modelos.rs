//! Las tarjetas Intel que sabe llevar el controlador, y en qué se diferencian. Todas hablan casi igual (son de la misma familia),
//! pero cada una lleva su programa y su manera de encenderse. Las diferencias se han sacado leyendo el controlador `iwn` de
//! OpenBSD (licencia ISC); la tabla y el código son propios.
use core::ffi::CStr;

/// La generación del chip (lo que la tarjeta dice de sí misma en HW_REV, bits 4 a 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Serie {
    /// Centrino Wireless-N 1000.
    S1000 = 6,
    /// 6200 y 6300.
    S6000 = 7,
    /// 6205.
    S6005 = 11,
}
#[derive(Debug)]
pub struct Modelo {
    pub ids: [u16; 2],
    pub nombre: &'static str,
    /// Como sale en Ajustes, en la red.
    pub tipo: &'static CStr,
    pub serie: Serie,
    /// El programa de Intel que carga, dentro de `ZUNZUN/FIRMWARE/`, su versión y su huella SHA-256.
    pub archivo: &'static str,
    pub version: &'static str,
    pub huella: [u8; 32],
    /// Las antenas (de envío, de recepción), si lo que dice la memoria de la tarjeta no vale.
    pub antenas: Option<(u8, u8)>,
    /// Usa solo el amplificador de dentro (la 6200).
    pub amplificador: bool,
}
const H6205: [u8; 32] = [
    0x9c, 0x43, 0x5c, 0x7f, 0x41, 0x3f, 0xf2, 0xff, 0x13, 0x20, 0x60, 0x4c, 0x68, 0xbe, 0xb6, 0xe8, 0x23, 0x9b, 0xb9, 0x35, 0x22, 0xdc, 0x4b,
    0x7c, 0x02, 0xc8, 0xcc, 0x94, 0xa3, 0x93, 0xd8, 0x8a,
];
const H1000: [u8; 32] = [
    0x8e, 0x5f, 0xae, 0x67, 0xb9, 0xb8, 0x4d, 0x90, 0xfd, 0x80, 0x6f, 0xb9, 0x07, 0x70, 0x7a, 0xf0, 0xed, 0xe4, 0x79, 0x35, 0x18, 0x48, 0x54,
    0x7f, 0xbe, 0x8c, 0xdf, 0x1d, 0x74, 0x00, 0x5f, 0x2b,
];
const H6000: [u8; 32] = [
    0x5b, 0xab, 0xe5, 0x9e, 0xda, 0x10, 0x22, 0xa4, 0x5b, 0x2a, 0xe0, 0x46, 0x0e, 0x13, 0x30, 0x2e, 0xff, 0x0b, 0x35, 0x75, 0xb7, 0x76, 0xe8,
    0x6f, 0xa6, 0x8e, 0x50, 0xdf, 0xce, 0x62, 0xf9, 0x4f,
];
pub static MODELOS: [Modelo; 4] = [
    Modelo {
        ids: [0x0082, 0x0085], nombre: "Centrino Advanced-N 6205", tipo: c"WiFi Intel 6205", serie: Serie::S6005,
        archivo: "iwlwifi-6000g2a-6.ucode", version: "18.168.6.1", huella: H6205, antenas: None, amplificador: false,
    },
    Modelo {
        ids: [0x0083, 0x0084], nombre: "Centrino Wireless-N 1000", tipo: c"WiFi Intel 1000", serie: Serie::S1000,
        archivo: "iwlwifi-1000-5.ucode", version: "39.31.5.1", huella: H1000, antenas: None, amplificador: false,
    },
    Modelo {
        ids: [0x422b, 0x4238], nombre: "Centrino Ultimate-N 6300", tipo: c"WiFi Intel 6300", serie: Serie::S6000,
        archivo: "iwlwifi-6000-4.ucode", version: "9.221.4.1", huella: H6000, antenas: None, amplificador: false,
    },
    Modelo {
        ids: [0x422c, 0x4239], nombre: "Centrino Advanced-N 6200", tipo: c"WiFi Intel 6200", serie: Serie::S6000,
        archivo: "iwlwifi-6000-4.ucode", version: "9.221.4.1", huella: H6000, antenas: Some((6, 6)), amplificador: true,
    },
];
/// La tarjeta con esos números de PCI, si es una de las que se saben llevar.
pub fn de(fabricante: u16, aparato: u16) -> Option<&'static Modelo> {
    if fabricante != 0x8086 { None } else { MODELOS.iter().find(|m| m.ids.contains(&aparato)) }
}
impl Modelo {
    /// La memoria de dentro (OTP) no se deja leer directamente: hay que seguir una cadena de bloques hasta el bueno.
    pub fn otp_en_cadena(&self) -> bool { self.serie == Serie::S1000 }
    /// Hay que ajustar el oscilador al encenderla.
    pub fn pon_oscilador(&self) -> bool { self.serie == Serie::S1000 }
    /// Hay que fijar la tensión de su regulador (1,32 V): la 1000 se cuelga sin esto.
    pub fn fija_tension(&self) -> bool { self.serie == Serie::S1000 }
    /// Guarda copia de sus registros mientras duerme.
    pub fn registros_en_sombra(&self) -> bool { self.serie != Serie::S1000 }
    /// Pide el ajuste del sensor de temperatura y la calibración continua.
    pub fn ajustes_6005(&self) -> bool { self.serie == Serie::S6005 }
    /// Dónde se guarda un resultado de la calibración según su código, si hay que devolvérselo al programa normal.
    pub fn sitio_calibracion(&self, codigo: u8) -> Option<usize> {
        match codigo {
            9 => Some(1),
            11 => Some(2),
            17 if self.serie == Serie::S1000 => Some(3),
            16 => Some(4),
            _ => None,
        }
    }
}
/// Bloques que tiene como mucho la cadena de la memoria de la 1000.
pub const BLOQUES_OTP: usize = 3;
/// Sigue la cadena de bloques de la memoria de la 1000: cada uno empieza diciendo dónde está el siguiente, y el último está vacío.
/// Los datos buenos están en el penúltimo, tras esa palabra. `lee` da la palabra de una dirección.
pub fn base_otp<E>(mut lee: impl FnMut(u32) -> Result<u16, E>) -> Result<Option<u32>, E> {
    let (mut antes, mut aqui) = (0u32, 0u32);
    for k in 0..BLOQUES_OTP {
        let sigue = lee(aqui)?;
        if sigue == 0 {
            return Ok(if k == 0 { None } else { Some(antes + 1) });
        }
        antes = aqui;
        aqui = sigue as u32;
    }
    Ok(None)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn cual() {
        assert_eq!(de(0x8086, 0x0085).unwrap().serie, Serie::S6005);
        assert_eq!(de(0x8086, 0x0084).unwrap().archivo, "iwlwifi-1000-5.ucode"); // la del ThinkPad Edge
        assert_eq!(de(0x8086, 0x4238).unwrap().tipo, c"WiFi Intel 6300");
        assert!(de(0x8086, 0x1502).is_none() && de(0x10ec, 0x0085).is_none());
        let mut ids: std::vec::Vec<u16> = MODELOS.iter().flat_map(|m| m.ids).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), MODELOS.len() * 2);
        assert!(MODELOS.iter().all(|m| m.archivo.len() <= 40));
    }
    #[test]
    fn calibracion() {
        let (mil, dos) = (de(0x8086, 0x0084).unwrap(), de(0x8086, 0x0085).unwrap());
        assert_eq!([8, 9, 11, 16, 17].map(|c| mil.sitio_calibracion(c)), [None, Some(1), Some(2), Some(4), Some(3)]);
        assert_eq!([8, 9, 11, 16, 17].map(|c| dos.sitio_calibracion(c)), [None, Some(1), Some(2), Some(4), None]);
    }
    #[test]
    fn cadena_otp() {
        // memoria: dirección -> palabra
        let con = |m: &'static [(u32, u16)]| base_otp::<()>(|a| Ok(m.iter().find(|x| x.0 == a).map_or(0, |x| x.1))).unwrap();
        assert_eq!(con(&[(0, 0x100)]), Some(1)); // un bloque con datos y el vacío
        assert_eq!(con(&[(0, 0x100), (0x100, 0x200)]), Some(0x101));
        assert_eq!(con(&[]), None); // nada escrito
        assert_eq!(con(&[(0, 0x100), (0x100, 0x200), (0x200, 0x300)]), None); // no acaba
        assert_eq!(base_otp(|_| Err(5)), Err(5));
    }
    /// Los archivos de Intel de verdad, si se dice en qué carpeta están (no van en el proyecto).
    #[test]
    fn los_de_intel() {
        let Ok(d) = std::env::var("RU_FIRMWARES") else { return };
        for m in &MODELOS {
            let b = std::fs::read(std::format!("{d}/{}", m.archivo)).unwrap();
            let f = crate::firmware::lee(&b).unwrap();
            let v = crate::firmware::version(f.version);
            assert_eq!(std::format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3]), m.version);
            assert!(f.normal.vale() && f.inicio.vale() && f.ganancia.is_some());
        }
    }
}
