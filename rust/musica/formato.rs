//! Qué hay dentro de un archivo de sonido, mirando solo el principio: de qué clase es, a qué frecuencia va, cuánto dura y por dónde se salta.
use alloc::boxed::Box;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clase { Mp3, Wav }
#[derive(Clone, Debug)]
pub struct Formato {
    pub clase: Clase,
    pub hz: u32,
    pub canales: u8,
    /// Bits por muestra de un WAV; los de coma flotante son 32 con `coma`.
    pub bits: u8,
    pub coma: bool,
    pub kbps: u32,
    /// Dónde empieza el sonido, y cuántos bytes son.
    pub desde: u64,
    pub bytes: u64,
    /// Cuántas muestras (de todos los canales a la vez) hay en total.
    pub muestras: u64,
    /// Un MP3 de velocidad variable: por qué byte (sobre 256) va cada centésima parte.
    pub indice: Option<Box<[u8; 100]>>,
}
fn n16(b: &[u8], i: usize) -> u32 { b.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as u32) }
fn n32(b: &[u8], i: usize) -> u32 { n16(b, i) | n16(b, i + 2) << 16 }
fn g32(b: &[u8], i: usize) -> u32 { n32(b, i).swap_bytes() }

/// La cabecera de un cuadro MP3 (de las capas I, II y III).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cuadro { pub largo: usize, pub hz: u32, pub canales: u8, pub muestras: u32, pub kbps: u32, mpeg1: bool }
pub fn cuadro(b: &[u8]) -> Option<Cuadro> {
    const V1: [[u16; 14]; 3] = [[32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448], [32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384], [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320]];
    const V2: [[u16; 14]; 2] = [[32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256], [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]];
    let h = b.get(..4)?;
    if h[0] != 0xFF || h[1] & 0xE0 != 0xE0 { return None; }
    let (version, capa, kb, fr) = (h[1] >> 3 & 3, 4 - (h[1] >> 1 & 3) as usize, (h[2] >> 4) as usize, (h[2] >> 2 & 3) as usize);
    if version == 1 || capa == 4 || kb == 0 || kb == 15 || fr == 3 { return None; }
    let mpeg1 = version == 3;
    let hz = [44100, 48000, 32000][fr] >> if mpeg1 { 0 } else if version == 2 { 1 } else { 2 };
    let kbps = if mpeg1 { V1[capa - 1][kb - 1] } else { V2[(capa > 1) as usize][kb - 1] } as u32;
    let (sobra, muestras) = ((h[2] >> 1 & 1) as u32, if capa == 1 { 384 } else if capa == 3 && !mpeg1 { 576 } else { 1152 });
    let largo = if capa == 1 { (12000 * kbps / hz + sobra) * 4 } else { muestras / 8 * kbps * 1000 / hz + sobra };
    Some(Cuadro { largo: largo as usize, hz, canales: if h[3] >> 6 == 3 { 1 } else { 2 }, muestras, kbps, mpeg1 })
}
/// Lo que ocupa la etiqueta ID3 del principio, si la hay.
pub fn largo_id3(b: &[u8]) -> Option<u64> {
    let h = b.get(..10).filter(|h| h.starts_with(b"ID3") && h[6..].iter().all(|&x| x < 128))?;
    Some(h[6..10].iter().fold(0u64, |a, &x| a << 7 | x as u64) + 10 + if h[5] & 16 != 0 { 10 } else { 0 })
}

impl Formato {
    /// Un WAV, por el principio del archivo (con unos KB basta) y su tamaño.
    pub fn wav(b: &[u8], tam: u64) -> Option<Formato> {
        if !b.starts_with(b"RIFF") || b.get(8..12)? != b"WAVE" { return None; }
        let (mut o, mut f) = (12, None);
        while o + 8 <= b.len() {
            let (n, d) = (n32(b, o + 4) as usize, o + 8);
            if &b[o..o + 4] == b"fmt " && n >= 16 {
                let mut tipo = n16(b, d);
                if tipo == 0xFFFE { tipo = n16(b, d + 24); } // el formato extendido dice el de verdad más adelante
                f = Some((tipo, n16(b, d + 2), n32(b, d + 4), n16(b, d + 14)));
            } else if &b[o..o + 4] == b"data" {
                let (tipo, canales, hz, bits) = f?;
                if !(tipo == 1 && matches!(bits, 8 | 16 | 24 | 32) || tipo == 3 && bits == 32) || canales == 0 || canales > 8 || !(4000..=384000).contains(&hz) { return None; }
                // si se cortó la grabación, el tamaño está a cero o es mayor que el archivo
                let hay = tam.saturating_sub(d as u64);
                let cuadro = (canales * bits / 8) as u64;
                let bytes = if n == 0 { hay } else { hay.min(n as u64) } / cuadro * cuadro;
                return Some(Formato { clase: Clase::Wav, hz, canales: canales as u8, bits: bits as u8, coma: tipo == 3, kbps: (hz as u64 * cuadro * 8 / 1000) as u32, desde: d as u64, bytes, muestras: bytes / cuadro, indice: None });
            }
            o = d.checked_add(n)?.checked_add(n & 1)?;
        }
        None
    }
    /// Un MP3: `b` son los bytes que siguen a la etiqueta ID3 (unos KB), que están en `desde`.
    pub fn mp3(b: &[u8], desde: u64, tam: u64) -> Option<Formato> {
        // el primer cuadro al que sigue otro igual: un 0xFF suelto no engaña
        let (ini, c) = (0..b.len().saturating_sub(4)).find_map(|i| {
            let c = cuadro(&b[i..])?;
            let sigue = b.get(i + c.largo..).filter(|r| r.len() >= 4);
            (c.largo > 4 && sigue.is_none_or(|r| cuadro(r).is_some_and(|d| d.hz == c.hz && d.muestras == c.muestras))).then_some((i, c))
        })?;
        let (desde, r) = (desde + ini as u64, &b[ini..]);
        let mut f = Formato { clase: Clase::Mp3, hz: c.hz, canales: c.canales, bits: 16, coma: false, kbps: c.kbps, desde, bytes: tam.saturating_sub(desde), muestras: 0, indice: None };
        // la cabecera de Xing (o de LAME) dentro del primer cuadro, que no suena; o la de Fraunhofer
        let x = 4 + match (c.mpeg1, c.canales) { (true, 2) => 32, (true, _) | (false, 2) => 17, _ => 9 };
        let mut cuadros = 0;
        if matches!(r.get(x..x + 4), Some(b"Xing" | b"Info")) {
            let (q, mut o) = (g32(r, x + 4), x + 8);
            if q & 1 != 0 { cuadros = g32(r, o); o += 4; }
            if q & 2 != 0 { o += 4; }
            if q & 4 != 0 { f.indice = r.get(o..o + 100).and_then(|t| <[u8; 100]>::try_from(t).ok()).map(Box::new); }
            f.desde += c.largo as u64;
        } else if r.get(36..40) == Some(b"VBRI") {
            cuadros = g32(r, 50);
            f.desde += c.largo as u64;
        }
        f.bytes = tam.saturating_sub(f.desde);
        if cuadros > 0 {
            f.muestras = cuadros as u64 * c.muestras as u64;
            f.kbps = ((f.bytes * 8 * f.hz as u64 / f.muestras + 500) / 1000) as u32;
        } else {
            // sin ella: la media de los cuadros que se ven (si todos van igual, exacto)
            let (mut o, mut n, mut m) = (0, 0u64, 0u64);
            while let Some(d) = r.get(o..).and_then(cuadro) {
                if o + d.largo > r.len() && n > 0 { break; }
                (o, n, m) = (o + d.largo, n + d.largo as u64, m + d.muestras as u64);
            }
            f.muestras = f.bytes * m / n.max(1);
            f.kbps = ((n * 8 * f.hz as u64 / m.max(1) + 500) / 1000) as u32;
        }
        Some(f)
    }
    pub fn ms(&self) -> u64 { self.muestras * 1000 / self.hz.max(1) as u64 }
    /// En qué byte del archivo está ese momento.
    pub fn byte_de(&self, ms: u64) -> u64 {
        let total = self.ms().max(1);
        let ms = ms.min(total);
        if self.clase == Clase::Wav {
            let c = self.canales as u64 * self.bits as u64 / 8;
            return self.desde + (ms * self.hz as u64 / 1000).min(self.muestras) * c;
        }
        if let Some(t) = &self.indice {
            let (k, resto) = ((ms * 100 / total).min(99) as usize, ms * 100 % total);
            let (a, b) = (t[k] as u64, if k < 99 { t[k + 1] as u64 } else { 256 });
            return self.desde + (a * total + b.saturating_sub(a) * resto) * self.bytes / 256 / total;
        }
        self.desde + self.bytes * ms / total
    }
    /// Una muestra de un WAV, entre -1 y 1.
    pub fn muestra(&self, b: &[u8]) -> f32 {
        match (self.bits, self.coma) {
            (8, _) => (b[0] as f32 - 128.0) / 128.0,
            (16, _) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            (24, _) => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8388608.0,
            (_, false) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2147483648.0,
            _ => { let v = f32::from_le_bytes([b[0], b[1], b[2], b[3]]); if v.is_finite() { v.clamp(-4.0, 4.0) } else { 0.0 } }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn wav(tipo: u16, canales: u16, hz: u32, bits: u16, datos: u32, extra: &[u8]) -> Vec<u8> {
        let mut o = b"RIFF\0\0\0\0WAVE".to_vec();
        o.extend(extra);
        o.extend(b"fmt \x10\0\0\0");
        o.extend(tipo.to_le_bytes()); o.extend(canales.to_le_bytes()); o.extend(hz.to_le_bytes()); o.extend((hz * (canales * bits / 8) as u32).to_le_bytes());
        o.extend((canales * bits / 8).to_le_bytes()); o.extend(bits.to_le_bytes()); o.extend(b"data"); o.extend(datos.to_le_bytes());
        o
    }
    #[test]
    fn wav_de_todas_clases() {
        let f = Formato::wav(&wav(1, 2, 44100, 16, 176400, b"LIST\x03\0\0\0abc\0"), 200_000).unwrap();
        assert_eq!((f.hz, f.canales, f.bits, f.ms(), f.desde, f.kbps), (44100, 2, 16, 1000, 56, 1411));
        assert_eq!(f.byte_de(500), 56 + 88200);
        let f = Formato::wav(&wav(1, 1, 48000, 24, 0, b""), 44 + 144_001).unwrap(); // una grabación que se quedó a medias
        assert_eq!((f.ms(), f.bytes), (1000, 144_000));
        assert!((f.muestra(&[0, 0, 0xC0]) + 0.5).abs() < 1e-6 && Formato::wav(&wav(3, 2, 48000, 32, 800, b""), 844).unwrap().coma);
        for (t, c, h, b) in [(2, 2, 44100, 16), (1, 0, 44100, 16), (1, 2, 100, 16), (1, 2, 44100, 12)] { assert!(Formato::wav(&wav(t, c, h, b, 100, b""), 1000).is_none()); }
        let b = wav(1, 2, 44100, 16, 8, b"");
        for n in 0..b.len() - 8 { assert!(Formato::wav(&b[..n], 1000).is_none()); }
    }
    /// Cuadros de 128 kbps a 44.100 Hz en estéreo: 417 bytes.
    fn cuadros(n: usize, h2: u8) -> Vec<u8> {
        let mut o = Vec::new();
        for _ in 0..n { let k = o.len(); o.extend([0xFF, 0xFB, h2, 0]); let l = cuadro(&o[k..]).unwrap().largo; o.resize(k + l, 0); }
        o
    }
    #[test]
    fn mp3_fijo_y_variable() {
        assert_eq!(cuadro(&[0xFF, 0xFB, 0x90, 0]).unwrap(), Cuadro { largo: 417, hz: 44100, canales: 2, muestras: 1152, kbps: 128, mpeg1: true });
        assert_eq!(cuadro(&[0xFF, 0xF3, 0x84, 0xC0]).unwrap(), Cuadro { largo: 192, hz: 24000, canales: 1, muestras: 576, kbps: 64, mpeg1: false });
        assert!(cuadro(&[0xFF, 0xFF, 0xFF, 0xFF]).is_none() && cuadro(&[0xFF, 0xFB]).is_none());
        let mut b = vec![0, 0xFF, 0xFB, 0x90, 0, 7]; // basura delante, con un cuadro de mentira
        b.extend(cuadros(10, 0x90));
        let f = Formato::mp3(&b, 100, 100 + 6 + 417 * 1000).unwrap();
        assert_eq!((f.desde, f.kbps, f.muestras, f.ms()), (106, 128, 1_152_000, 26122));
        assert_eq!(f.byte_de(13061), 106 + 417 * 500);
        // con cabecera de Xing: 2.000 cuadros y un índice en línea recta
        let mut x = cuadros(4, 0x90);
        x[36..44].copy_from_slice(b"Xing\0\0\0\x05");
        x[44..48].copy_from_slice(&2000u32.to_be_bytes());
        for i in 0..100 { x[48 + i] = (i * 256 / 100) as u8; }
        let f = Formato::mp3(&x, 0, 417 + 500_000).unwrap();
        assert_eq!((f.desde, f.muestras, f.ms()), (417, 2_304_000, 52244));
        let m = f.byte_de(26122) as i64 - 417 - 250_000;
        assert!(m.abs() < 3000, "{m}");
        assert!(f.byte_de(0) == 417 && f.byte_de(99_999_999) <= 417 + 500_000);
        assert_eq!(largo_id3(b"ID3\x03\0\0\0\0\x02\x01"), Some(267));
    }
}
