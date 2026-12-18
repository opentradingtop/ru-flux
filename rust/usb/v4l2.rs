//! Lo que un programa de Linux le pregunta a una cámara (V4L2, `linux/videodev2.h`), sin tocar ninguna: entender cada pregunta y preparar
//! la respuesta en los mismos bytes. Solo lo que hace falta para pedir imágenes por memoria compartida, que es como las piden los
//! navegadores. Escrito a partir de la documentación pública de la interfaz.
use crate::video::{Formato, Tamano};

/// Los números de las órdenes: llevan dentro el sentido y lo que mide cada estructura.
pub mod orden {
    const fn n(sentido: u32, medida: u32, cual: u32) -> u32 { sentido << 30 | medida << 16 | (b'V' as u32) << 8 | cual }
    pub const QUE_SABE: u32 = n(2, 104, 0);
    pub const FORMATOS: u32 = n(3, 64, 2);
    pub const DI_FORMATO: u32 = n(3, 208, 4);
    pub const PON_FORMATO: u32 = n(3, 208, 5);
    pub const PIDE_MEMORIA: u32 = n(3, 20, 8);
    pub const DI_SITIO: u32 = n(3, 88, 9);
    pub const ENTREGA: u32 = n(3, 88, 15);
    pub const RECOGE: u32 = n(3, 88, 17);
    pub const EMPIEZA: u32 = n(1, 4, 18);
    pub const PARA: u32 = n(1, 4, 19);
    pub const DI_RITMO: u32 = n(3, 204, 21);
    pub const PON_RITMO: u32 = n(3, 204, 22);
    pub const ENTRADAS: u32 = n(3, 80, 26);
    pub const DI_ENTRADA: u32 = n(2, 4, 38);
    pub const PON_ENTRADA: u32 = n(3, 4, 39);
    pub const PRUEBA_FORMATO: u32 = n(3, 208, 64);
    pub const TAMANOS: u32 = n(3, 44, 74);
    pub const RITMOS: u32 = n(3, 52, 75);
    /// Cuántos bytes lleva una orden, y si vuelve con respuesta.
    pub const fn medida(o: u32) -> usize { (o >> 16 & 0x3FFF) as usize }
    pub const fn responde(o: u32) -> bool { o >> 31 == 1 }
}
/// La estructura más grande de todas.
pub const LARGO: usize = 208;
/// Cuántas imágenes puede tener a la vez un programa.
pub const SITIOS: usize = 8;
/// Vídeo que entra, el único que hay aquí.
const CAPTURA: u32 = 1;
const COMPARTIDA: u32 = 1;

/// Los bytes de una orden. Fuera de sitio no se lee ni se escribe nada.
pub struct Papel<'a>(pub &'a mut [u8]);
impl Papel<'_> {
    pub fn lee(&self, i: usize) -> u32 { self.0.get(i..i + 4).and_then(|b| b.try_into().ok()).map_or(0, u32::from_le_bytes) }
    pub fn pon(&mut self, i: usize, v: u32) { if let Some(b) = self.0.get_mut(i..i + 4) { b.copy_from_slice(&v.to_le_bytes()) } }
    fn pon64(&mut self, i: usize, v: u64) { if let Some(b) = self.0.get_mut(i..i + 8) { b.copy_from_slice(&v.to_le_bytes()) } }
    /// Un texto en un hueco de `n`, siempre acabado en cero.
    fn texto(&mut self, i: usize, n: usize, t: &str) {
        if let Some(b) = self.0.get_mut(i..i + n) {
            b.fill(0);
            let mut k = t.len().min(n - 1);
            while !t.is_char_boundary(k) { k -= 1 }
            b[..k].copy_from_slice(&t.as_bytes()[..k]);
        }
    }
    fn borra_desde(&mut self, i: usize) { if let Some(b) = self.0.get_mut(i..) { b.fill(0) } }
}

pub fn cuatro_letras(f: Formato) -> u32 { u32::from_le_bytes(match f { Formato::Yuy2 => *b"YUYV", Formato::Mjpeg => *b"MJPG" }) }
pub fn formato(l: u32) -> Option<Formato> { [Formato::Yuy2, Formato::Mjpeg].into_iter().find(|f| cuatro_letras(*f) == l) }

/// Qué cámara es. `donde` la distingue de otra igual.
pub fn que_sabe(p: &mut Papel, producto: &str, donde: &str) {
    p.borra_desde(0);
    p.texto(0, 16, "uvcvideo");
    p.texto(16, 32, producto);
    p.texto(48, 32, donde);
    p.pon(80, 6 << 16 | 1 << 8);
    const CAPTURA_Y_MEMORIA: u32 = 1 | 1 << 26;
    p.pon(84, CAPTURA_Y_MEMORIA | 1 << 31);
    p.pon(88, CAPTURA_Y_MEMORIA);
}
/// El formato número tantos de los que hay.
pub fn formatos<'a>(p: &mut Papel, tamanos: impl Iterator<Item = &'a Tamano>) -> bool {
    let mut hay = [false; 2];
    tamanos.for_each(|t| hay[(t.formato == Formato::Yuy2) as usize] = true);
    let Some(f) = [Formato::Mjpeg, Formato::Yuy2].into_iter().zip(hay).filter(|x| x.1).nth(p.lee(0) as usize).map(|x| x.0).filter(|_| p.lee(4) == CAPTURA) else { return false };
    p.borra_desde(8);
    let jpeg = f == Formato::Mjpeg;
    p.pon(8, jpeg as u32);
    p.texto(12, 32, if jpeg { "Motion-JPEG" } else { "YUYV 4:2:2" });
    p.pon(44, cuatro_letras(f));
    true
}
/// Describe un tamaño.
pub fn pon_formato(p: &mut Papel, t: &Tamano) {
    p.borra_desde(8);
    let jpeg = t.formato == Formato::Mjpeg;
    for (i, v) in [(0, CAPTURA), (8, t.ancho as u32), (12, t.alto as u32), (16, cuatro_letras(t.formato)), (20, 1), (24, if jpeg { 0 } else { t.ancho as u32 * 2 }), (28, t.tope() as u32), (32, if jpeg { 7 } else { 8 })] {
        p.pon(i, v);
    }
}
/// El tamaño más parecido al que se pide, en ese mismo formato.
pub fn elige<'a>(p: &Papel, tamanos: impl Iterator<Item = &'a Tamano>) -> Option<Tamano> {
    let (f, w, h) = (formato(p.lee(16)).filter(|_| p.lee(0) == CAPTURA)?, p.lee(8).min(0xFFFF), p.lee(12).min(0xFFFF));
    tamanos.filter(|t| t.formato == f).min_by_key(|t| w.abs_diff(t.ancho as u32) + h.abs_diff(t.alto as u32)).copied()
}
/// El tamaño número tantos de un formato.
pub fn tamanos<'a>(p: &mut Papel, t: impl Iterator<Item = &'a Tamano>) -> bool {
    let (i, f) = (p.lee(0), formato(p.lee(4)));
    let Some(t) = t.filter(|t| Some(t.formato) == f).nth(i as usize) else { return false };
    p.borra_desde(8);
    for (i, v) in [(8, 1), (12, t.ancho as u32), (16, t.alto as u32)] {
        p.pon(i, v);
    }
    true
}
/// El ritmo número tantos de un tamaño.
pub fn ritmos<'a>(p: &mut Papel, mut t: impl Iterator<Item = &'a Tamano>) -> bool {
    let (i, f, w, h) = (p.lee(0), formato(p.lee(4)), p.lee(8), p.lee(12));
    let Some(r) = t.find(|t| Some(t.formato) == f && (t.ancho as u32, t.alto as u32) == (w, h)).and_then(|t| t.ritmos.como_lista().get(i as usize).copied()) else { return false };
    p.borra_desde(16);
    p.pon(16, 1);
    p.pon(20, r);
    p.pon(24, 10_000_000);
    true
}
/// Cada cuánto se quiere una imagen, en unidades de 100 ns. 0: no lo dice.
pub fn ritmo(p: &Papel) -> u32 {
    let (a, b) = (p.lee(12) as u64, p.lee(16) as u64);
    if a == 0 || b == 0 { 0 } else { (a * 10_000_000 / b).min(u32::MAX as u64) as u32 }
}
pub fn pon_ritmo(p: &mut Papel, r: u32) -> bool {
    if p.lee(0) != CAPTURA {
        return false;
    }
    p.borra_desde(4);
    for (i, v) in [(4, 0x1000), (12, r), (16, 10_000_000), (24, 4)] {
        p.pon(i, v);
    }
    true
}
pub fn entrada(p: &mut Papel) -> bool {
    if p.lee(0) != 0 {
        return false;
    }
    p.borra_desde(4);
    p.texto(4, 32, "Camera 1");
    p.pon(36, 2);
    true
}
/// Cuántos sitios se quieren; se le dan entre dos y ocho. `Some(0)`: devolver los que tenía.
pub fn pide_memoria(p: &mut Papel) -> Option<usize> {
    if p.lee(4) != CAPTURA || p.lee(8) != COMPARTIDA {
        return None;
    }
    let n = match p.lee(0) { 0 => 0, n => (n as usize).clamp(2, SITIOS) };
    p.pon(0, n as u32);
    p.pon(12, 1);
    p.pon(16, 0);
    Some(n)
}
/// Si una orden sobre un sitio está bien puesta, y cuál es.
pub fn sitio(p: &Papel, hay: usize) -> Option<usize> { (p.lee(4) == CAPTURA && (p.lee(0) as usize) < hay).then_some(p.lee(0) as usize) }
pub fn de_memoria(p: &Papel) -> bool { p.lee(4) == CAPTURA && p.lee(60) == COMPARTIDA }

/// Los sitios de un programa: cuáles ha entregado para que se llenen, por orden.
#[derive(Default)]
pub struct Cola { orden: [u8; SITIOS], n: usize }
impl Cola {
    pub fn hay(&self) -> bool { self.n != 0 }
    pub fn tiene(&self, i: usize) -> bool { self.orden[..self.n].contains(&(i as u8)) }
    /// `false`: ya estaba.
    pub fn mete(&mut self, i: usize) -> bool {
        let bien = i < SITIOS && self.n < SITIOS && !self.tiene(i);
        if bien {
            self.orden[self.n] = i as u8;
            self.n += 1;
        }
        bien
    }
    pub fn saca(&mut self) -> Option<usize> {
        let i = *self.orden[..self.n].first()?;
        self.orden.copy_within(1..self.n, 0);
        self.n -= 1;
        Some(i as usize)
    }
    pub fn vacia(&mut self) { self.n = 0 }
}
/// Lo que hay en un sitio. `llena`: cuánto ocupa la imagen, su número y cuándo llegó, en microsegundos.
pub fn pon_sitio(p: &mut Papel, i: usize, cada: usize, entregado: bool, llena: Option<(usize, u32, u64)>) {
    p.borra_desde(0);
    for (k, v) in [(0, i as u32), (4, CAPTURA), (12, 0x2001 | (entregado as u32) << 1), (16, 1), (60, COMPARTIDA), (64, (i * cada) as u32), (72, cada as u32)] {
        p.pon(k, v);
    }
    if let Some((n, num, us)) = llena {
        p.pon(8, n as u32);
        p.pon64(24, us / 1_000_000);
        p.pon64(32, us % 1_000_000);
        p.pon(56, num);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn camara() -> crate::video::Video { crate::video::camara(&crate::video::pruebas::portatil()).unwrap() }
    fn papel(v: &[(usize, u32)]) -> [u8; LARGO] {
        let mut b = [0xAA; LARGO];
        let mut p = Papel(&mut b);
        v.iter().for_each(|(i, v)| p.pon(*i, *v));
        b
    }
    #[test]
    fn numeros_de_las_ordenes() {
        // los de linux/videodev2.h en 64 bits
        assert_eq!([orden::QUE_SABE, orden::FORMATOS, orden::PON_FORMATO, orden::PIDE_MEMORIA, orden::DI_SITIO, orden::ENTREGA, orden::RECOGE, orden::EMPIEZA, orden::PON_RITMO, orden::PRUEBA_FORMATO, orden::TAMANOS, orden::RITMOS],
            [0x80685600, 0xC0405602, 0xC0D05605, 0xC0145608, 0xC0585609, 0xC058560F, 0xC0585611, 0x40045612, 0xC0CC5616, 0xC0D05640, 0xC02C564A, 0xC034564B]);
        assert!(orden::medida(orden::PON_FORMATO) == 208 && orden::responde(orden::QUE_SABE) && !orden::responde(orden::EMPIEZA));
    }
    #[test]
    fn preguntas_de_un_navegador() {
        let c = camara();
        let t = || c.tamanos.iter();
        let mut b = papel(&[]);
        que_sabe(&mut Papel(&mut b[..104]), "Cámara con un nombre larguísimo de verdad, más de la cuenta", "usb-1");
        assert!(b.starts_with(b"uvcvideo\0") && b[47] == 0 && core::str::from_utf8(&b[16..47]).is_ok() && b[104] == 0xAA);
        assert_eq!(Papel(&mut b).lee(88) & (1 | 1 << 26), 1 | 1 << 26);
        // los formatos, hasta que no hay más; y los tamaños y ritmos de cada uno
        let mut vistos = 0;
        for i in 0..5 {
            let mut b = papel(&[(0, i), (4, 1)]);
            if !formatos(&mut Papel(&mut b[..64]), t()) { break }
            let f = Papel(&mut b).lee(44);
            for k in 0.. {
                let mut b = papel(&[(0, k), (4, f)]);
                if !tamanos(&mut Papel(&mut b[..44]), t()) { break }
                let p = Papel(&mut b);
                let (w, h) = (p.lee(12), p.lee(16));
                let mut b = papel(&[(0, 0), (4, f), (8, w), (12, h)]);
                assert!(ritmos(&mut Papel(&mut b[..52]), t()) && b[52] == 0xAA);
                let mut q = papel(&[(0, 1), (8, w + 3), (12, h), (16, f)]);
                let e = elige(&Papel(&mut q), t()).unwrap();
                assert_eq!((e.ancho as u32, e.alto as u32, cuatro_letras(e.formato)), (w, h, f));
                pon_formato(&mut Papel(&mut q), &e);
                assert_eq!(Papel(&mut q).lee(28) as usize, e.tope());
                vistos += 1;
            }
        }
        assert_eq!(vistos, c.tamanos.cuantos());
        // lo que no hay
        assert!(elige(&Papel(&mut papel(&[(0, 1), (8, 640), (12, 480), (16, u32::from_le_bytes(*b"NV12"))])), t()).is_none());
        assert!(elige(&Papel(&mut papel(&[(0, 2), (8, 640), (12, 480), (16, cuatro_letras(Formato::Yuy2))])), t()).is_none());
        assert!(!formatos(&mut Papel(&mut papel(&[(0, 0), (4, 2)])), t()));
        assert!(!tamanos(&mut Papel(&mut papel(&[(0, 0), (4, 77)])), t()));
    }
    #[test]
    fn ritmo_y_memoria() {
        assert_eq!([(1, 30), (0, 30), (1, 0), (u32::MAX, 1)].map(|(a, b)| ritmo(&Papel(&mut papel(&[(12, a), (16, b)])))), [333_333, 0, 0, u32::MAX]);
        let pide = |n| { let mut b = papel(&[(0, n), (4, 1), (8, 1)]); (pide_memoria(&mut Papel(&mut b[..20])), Papel(&mut b).lee(0)) };
        assert_eq!([pide(0), pide(1), pide(4), pide(900)], [(Some(0), 0), (Some(2), 2), (Some(4), 4), (Some(8), 8)]);
        assert!(pide_memoria(&mut Papel(&mut papel(&[(0, 4), (4, 1), (8, 2)]))).is_none()); // memoria del programa: no
        assert_eq!((sitio(&Papel(&mut papel(&[(0, 3), (4, 1)])), 4), sitio(&Papel(&mut papel(&[(0, 4), (4, 1)])), 4)), (Some(3), None));
        let mut b = papel(&[]);
        pon_sitio(&mut Papel(&mut b[..88]), 2, 4096, false, Some((1234, 7, 5_000_009)));
        let p = Papel(&mut b);
        assert_eq!([0, 8, 24, 32, 56, 64, 72].map(|i| p.lee(i)), [2, 1234, 5, 9, 7, 8192, 4096]);
        assert!(p.lee(88) == 0xAAAA_AAAA && p.lee(206) == 0);
    }
    #[test]
    fn cola_por_orden() {
        let mut c = Cola::default();
        assert!(c.saca().is_none() && !c.hay() && !c.mete(8));
        assert!(c.mete(2) && c.mete(0) && !c.mete(2) && c.mete(7));
        assert_eq!([c.saca(), c.saca()], [Some(2), Some(0)]);
        assert!(c.mete(2) && c.tiene(7));
        assert_eq!([c.saca(), c.saca(), c.saca()], [Some(7), Some(2), None]);
        assert!((0..8).all(|i| c.mete(i)) && !c.mete(3));
        c.vacia();
        assert!(!c.hay());
    }
}
