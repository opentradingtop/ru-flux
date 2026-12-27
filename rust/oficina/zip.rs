//! ZIP, para DOCX, ODT, XLSX y el resto: leer lo que hay dentro (guardado o comprimido) y escribir uno nuevo, sin
//! comprimir (así lo pide ODT para su primer archivo y lo admiten todos).
use alloc::string::String;
use alloc::vec::Vec;

fn u16_(d: &[u8], i: usize) -> usize { d.get(i..i + 2).map_or(0, |b| b[0] as usize | (b[1] as usize) << 8) }
fn u32_(d: &[u8], i: usize) -> usize { d.get(i..i + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) }

/// Los nombres de lo que hay dentro, con dónde está cada cosa.
pub fn indice(z: &[u8]) -> Vec<(String, usize)> {
    let mut v = Vec::new();
    let Some(fin) = (0..z.len().saturating_sub(21)).rev().take(70_000).find(|&i| z[i..i + 4] == [0x50, 0x4b, 5, 6]) else { return v };
    let (n, mut p) = (u16_(z, fin + 10), u32_(z, fin + 16));
    for _ in 0..n {
        if z.get(p..p + 4) != Some(&[0x50, 0x4b, 1, 2]) {
            break;
        }
        let (ln, le, lc) = (u16_(z, p + 28), u16_(z, p + 30), u16_(z, p + 32));
        if let Some(nombre) = z.get(p + 46..p + 46 + ln) {
            v.push((String::from_utf8_lossy(nombre).into_owned(), p));
        }
        p += 46 + ln + le + lc;
    }
    v
}

/// Lo que hay dentro con ese nombre, descomprimido (hasta 64 MB).
pub fn saca(z: &[u8], nombre: &str) -> Option<Vec<u8>> {
    let (_, c) = indice(z).into_iter().find(|(n, _)| n == nombre)?;
    let (metodo, tam, local) = (u16_(z, c + 10), u32_(z, c + 20), u32_(z, c + 42));
    if z.get(local..local + 4) != Some(&[0x50, 0x4b, 3, 4]) {
        return None;
    }
    let ini = local + 30 + u16_(z, local + 26) + u16_(z, local + 28);
    let datos = z.get(ini..ini.checked_add(tam)?)?;
    match metodo {
        0 => Some(datos.to_vec()),
        8 => Some(ru_pdf::inflar::inflar_crudo(datos, 64 << 20).0),
        _ => None,
    }
}

/// Descomprime deflate a secas, hasta `tope`; y si ha llegado bien al final.
pub fn infla(d: &[u8], tope: usize) -> (Vec<u8>, bool) { ru_pdf::inflar::inflar_crudo(d, tope) }

pub fn crc32(d: &[u8]) -> u32 {
    let mut t = [0u32; 256];
    for (i, e) in t.iter_mut().enumerate() {
        let mut v = i as u32;
        for _ in 0..8 {
            v = if v & 1 != 0 { 0xEDB8_8320 ^ (v >> 1) } else { v >> 1 };
        }
        *e = v;
    }
    !d.iter().fold(!0u32, |c, &b| t[((c ^ b as u32) & 255) as usize] ^ (c >> 8))
}

/// Un ZIP nuevo, archivo a archivo.
#[derive(Default)]
pub struct Zip {
    d: Vec<u8>,
    central: Vec<u8>,
    n: u16,
}
impl Zip {
    /// Añade un archivo, comprimido si así ocupa menos (el `mimetype` de los ODT va siempre sin comprimir).
    pub fn pon(&mut self, nombre: &str, datos: &[u8]) {
        let crc = crc32(datos);
        let local = self.d.len() as u32;
        let comprimido = if nombre == "mimetype" || datos.len() < 64 { None } else { Some(crate::encoger::deflate(datos)).filter(|c| c.len() < datos.len()) };
        let (metodo, guardado): (u8, &[u8]) = match &comprimido {
            Some(c) => (8, c),
            None => (0, datos),
        };
        let cabeza = |b: &mut Vec<u8>, central: bool| {
            b.extend_from_slice(if central { &[0x50, 0x4b, 1, 2, 20, 0] } else { &[0x50, 0x4b, 3, 4] });
            b.extend_from_slice(&[20, 0, 0, 8, metodo, 0, 0, 0, 0x21, 0]); // versión, UTF-8, método, fecha 1/1/1980
            b.extend_from_slice(&crc.to_le_bytes());
            b.extend_from_slice(&(guardado.len() as u32).to_le_bytes());
            b.extend_from_slice(&(datos.len() as u32).to_le_bytes());
            b.extend_from_slice(&(nombre.len() as u16).to_le_bytes());
            b.extend_from_slice(&[0, 0]);
            if central {
                b.extend_from_slice(&[0; 10]); // comentario, disco, atributos
                b.extend_from_slice(&local.to_le_bytes());
            }
            b.extend_from_slice(nombre.as_bytes());
        };
        cabeza(&mut self.d, false);
        self.d.extend_from_slice(guardado);
        cabeza(&mut self.central, true);
        self.n += 1;
    }
    pub fn fin(mut self) -> Vec<u8> {
        let (dc, tc) = (self.d.len() as u32, self.central.len() as u32);
        self.d.extend_from_slice(&self.central);
        self.d.extend_from_slice(&[0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
        self.d.extend_from_slice(&self.n.to_le_bytes());
        self.d.extend_from_slice(&self.n.to_le_bytes());
        self.d.extend_from_slice(&tc.to_le_bytes());
        self.d.extend_from_slice(&dc.to_le_bytes());
        self.d.extend_from_slice(&[0, 0]);
        self.d
    }
}
