//! Texto: las cadenas de texto de PDF (PDFDocEncoding o UTF-16) y la codificación WinAnsi de las letras básicas, con sus
//! anchos para medir y partir líneas.
use crate::anchos;
use alloc::string::String;
use alloc::vec::Vec;

/// PDFDocEncoding de 0x80 a 0xA0 (0x9F no existe).
const PDFDOC_80: [u16; 33] = [
    0x2022, 0x2020, 0x2021, 0x2026, 0x2014, 0x2013, 0x0192, 0x2044, 0x2039, 0x203A, 0x2212, 0x2030, 0x201E, 0x201C, 0x201D, 0x2018,
    0x2019, 0x201A, 0x2122, 0xFB01, 0xFB02, 0x0141, 0x0152, 0x0160, 0x0178, 0x017D, 0x0131, 0x0142, 0x0153, 0x0161, 0x017E, 0xFFFD,
    0x20AC,
];
/// PDFDocEncoding de 0x18 a 0x1F: acentos sueltos.
const PDFDOC_18: [u16; 8] = [0x02D8, 0x02C7, 0x02C6, 0x02D9, 0x02DD, 0x02DB, 0x02DA, 0x02DC];
/// WinAnsi de 0x80 a 0x9F (0 = no existe).
const WINANSI_80: [u16; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019,
    0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

/// Una cadena de texto de PDF (nombres de campos, valores, títulos) como texto normal.
pub fn de_pdf(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF {
        let u: Vec<u16> = b[2..].chunks(2).map(|c| (c[0] as u16) << 8 | *c.get(1).unwrap_or(&0) as u16).collect();
        return char::decode_utf16(u).map(|r| r.unwrap_or('\u{FFFD}')).collect();
    }
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
        let u: Vec<u16> = b[2..].chunks(2).map(|c| *c.get(1).unwrap_or(&0) as u16 * 256 | c[0] as u16).collect();
        return char::decode_utf16(u).map(|r| r.unwrap_or('\u{FFFD}')).collect();
    }
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&b[3..]).into_owned();
    }
    b.iter()
        .map(|&c| {
            let u = match c {
                0x18..=0x1F => PDFDOC_18[(c - 0x18) as usize],
                0x80..=0xA0 => PDFDOC_80[(c - 0x80) as usize],
                _ => c as u16,
            };
            char::from_u32(u as u32).unwrap_or('\u{FFFD}')
        })
        .collect()
}

fn a_pdfdoc(c: char) -> Option<u8> {
    let u = c as u32;
    match u {
        0x09 | 0x0A | 0x0D | 0x20..=0x7E | 0xA1..=0xAC | 0xAE..=0xFF => Some(u as u8),
        _ => {
            if let Some(i) = PDFDOC_80.iter().position(|&x| x as u32 == u && x != 0xFFFD) {
                return Some(0x80 + i as u8);
            }
            PDFDOC_18.iter().position(|&x| x as u32 == u).map(|i| 0x18 + i as u8)
        }
    }
}

/// Texto normal como cadena de texto de PDF: PDFDocEncoding si se puede (lo lee cualquier programa), si no UTF-16.
pub fn a_pdf(s: &str) -> Vec<u8> {
    if let Some(v) = s.chars().map(a_pdfdoc).collect::<Option<Vec<u8>>>() {
        return v;
    }
    let mut v = alloc::vec![0xFE, 0xFF];
    for u in s.encode_utf16() {
        v.extend_from_slice(&u.to_be_bytes());
    }
    v
}

/// Una letra en WinAnsi; lo que no está se cambia por `?`.
pub fn winansi(c: char) -> u8 {
    let u = c as u32;
    match u {
        0x20..=0x7E | 0xA0..=0xFF => u as u8,
        0x2212 => b'-',
        0x2002..=0x200B => b' ',
        _ => WINANSI_80.iter().position(|&x| x != 0 && x as u32 == u).map(|i| 0x80 + i as u8).unwrap_or(b'?'),
    }
}

pub fn a_winansi(s: &str) -> Vec<u8> {
    s.chars().filter(|&c| c != '\n' && c != '\r').map(winansi).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Letra {
    Helvetica,
    HelveticaNegrita,
    Times,
    TimesNegrita,
    Courier,
}

impl Letra {
    /// Nombre de la letra en el PDF.
    pub fn nombre(self) -> &'static [u8] {
        match self {
            Letra::Helvetica => b"Helvetica",
            Letra::HelveticaNegrita => b"Helvetica-Bold",
            Letra::Times => b"Times-Roman",
            Letra::TimesNegrita => b"Times-Bold",
            Letra::Courier => b"Courier",
        }
    }
    /// La que más se parece a la que pide un formulario por su nombre.
    pub fn parecida(base: &[u8]) -> Letra {
        let t = |a: &[u8]| base.windows(a.len()).any(|w| w.eq_ignore_ascii_case(a));
        let negrita = t(b"bold") || t(b"black") || t(b"heavy");
        if t(b"cour") || t(b"mono") {
            Letra::Courier
        } else if t(b"times") || t(b"serif") && !t(b"sans") || t(b"roman") || t(b"georgia") {
            if negrita { Letra::TimesNegrita } else { Letra::Times }
        } else if negrita {
            Letra::HelveticaNegrita
        } else {
            Letra::Helvetica
        }
    }
    /// Ancho de un carácter WinAnsi, en milésimas del tamaño.
    pub fn ancho(self, c: u8) -> u32 {
        if c < 32 {
            return 0;
        }
        let i = (c - 32) as usize;
        match self {
            Letra::Helvetica => anchos::HELVETICA[i] as u32,
            Letra::HelveticaNegrita => anchos::HELVETICA_NEGRITA[i] as u32,
            Letra::Times => anchos::TIMES[i] as u32,
            Letra::TimesNegrita => anchos::TIMES_NEGRITA[i] as u32,
            Letra::Courier => 600,
        }
    }
    /// Ancho de un texto WinAnsi a un tamaño dado, en puntos.
    pub fn mide(self, t: &[u8], tam: f64) -> f64 {
        t.iter().map(|&c| self.ancho(c)).sum::<u32>() as f64 * tam / 1000.0
    }
}

/// Parte un texto en líneas que quepan en `ancho` puntos: por palabras, y una palabra que no cabe sola, por letras.
pub fn parte(t: &str, letra: Letra, tam: f64, ancho: f64) -> Vec<Vec<u8>> {
    let mut lineas = Vec::new();
    for parrafo in t.split('\n') {
        let p = a_winansi(parrafo);
        let mut linea: Vec<u8> = Vec::new();
        for palabra in p.split(|&c| c == b' ') {
            let mut prueba = linea.clone();
            if !prueba.is_empty() {
                prueba.push(b' ');
            }
            prueba.extend_from_slice(palabra);
            if letra.mide(&prueba, tam) <= ancho || linea.is_empty() && letra.mide(palabra, tam) <= ancho {
                linea = prueba;
                continue;
            }
            if !linea.is_empty() {
                lineas.push(core::mem::take(&mut linea));
            }
            // la palabra sola no cabe: se parte por letras
            for &c in palabra {
                linea.push(c);
                if letra.mide(&linea, tam) > ancho && linea.len() > 1 {
                    let ultima = linea.pop().unwrap_or(b' ');
                    lineas.push(core::mem::take(&mut linea));
                    linea.push(ultima);
                }
            }
        }
        lineas.push(linea);
    }
    lineas
}
