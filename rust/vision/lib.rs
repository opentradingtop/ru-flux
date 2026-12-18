//! Las imágenes de la cámara, sin tocar ningún aparato: pasarlas a los colores de la pantalla, encajarlas en un hueco y completar los
//! JPEG que vienen sin sus tablas. Sin `unsafe` y con pruebas en el Mac (`make rust-probar`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

/// Pasa una imagen YUY2 (dos bytes por punto: el brillo de cada uno y el color de cada dos) a puntos 0xRRGGBB. Con `espejo`, del revés:
/// así se ve uno como en un espejo. `false`: alguno de los dos sitios no mide lo que debe.
pub fn yuy2(b: &[u8], ancho: usize, espejo: bool, o: &mut [u32]) -> bool {
    if ancho == 0 || !ancho.is_multiple_of(2) || o.len() * 2 != b.len() || !o.len().is_multiple_of(ancho) {
        return false;
    }
    for (fila, sale) in b.chunks_exact(ancho * 2).zip(o.chunks_exact_mut(ancho)) {
        for (p, s) in fila.as_chunks::<4>().0.iter().zip(sale.as_chunks_mut::<2>().0) {
            let (u, v) = (p[1] as i32 - 128, p[3] as i32 - 128);
            *s = [p[0], p[2]].map(|y| {
                let y = (y as i32 - 16).max(0) * 298 + 128;
                let c = |x: i32| (x >> 8).clamp(0, 255) as u32;
                c(y + 409 * v) << 16 | c(y - 100 * u - 208 * v) << 8 | c(y + 516 * u)
            });
        }
        if espejo {
            sale.reverse();
        }
    }
    true
}

/// Un hueco de la pantalla: dónde empieza, dentro de los puntos de la ventana, y cuánto mide.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hueco { pub x: usize, pub y: usize, pub w: usize, pub h: usize }
impl Hueco {
    /// El sitio más grande, centrado, donde cabe una imagen de `w` por `h` sin deformarla.
    pub fn para(&self, w: usize, h: usize) -> Hueco {
        if w == 0 || h == 0 {
            return Hueco { w: 0, h: 0, ..*self };
        }
        let (a, b) = if self.w * h <= self.h * w { (self.w, self.w * h / w) } else { (self.h * w / h, self.h) };
        Hueco { x: self.x + (self.w - a) / 2, y: self.y + (self.h - b) / 2, w: a, h: b }
    }
}
/// Dibuja una imagen de `w` puntos de ancho en un hueco de la ventana, que tiene `paso` de ancho, agrandándola o encogiéndola. Lo que
/// se salga de la ventana no se dibuja.
pub fn encaja(im: &[u32], w: usize, sale: &mut [u32], paso: usize, en: Hueco) {
    if w == 0 || im.len() < w || paso == 0 || en.w == 0 || en.h == 0 || en.x + en.w > paso {
        return;
    }
    let h = im.len() / w;
    // en 256 partes de punto: entre qué dos se cae y cuánto de cada uno
    let sitio = |i: usize, de: usize, a: usize| { let p = (((i * 2 + 1) * de * 128) / a).saturating_sub(128); (p / 256, (p / 256 + 1).min(de - 1), (p % 256) as u32) };
    let mezcla = |a: u32, b: u32, k: u32| {
        let m = |t: u32| ((a >> t & 0xFF00FF) * (256 - k) + (b >> t & 0xFF00FF) * k) >> 8 & 0xFF00FF;
        m(0) | (m(8) & 0xFF) << 8
    };
    for (j, fila) in sale.chunks_exact_mut(paso).skip(en.y).take(en.h).enumerate() {
        let (y0, y1, ky) = sitio(j, h, en.h);
        let (a, b) = (&im[y0 * w..][..w], &im[y1 * w..][..w]);
        for (i, p) in fila[en.x..en.x + en.w].iter_mut().enumerate() {
            let (x0, x1, kx) = sitio(i, w, en.w);
            *p = if kx | ky == 0 { a[x0] & 0xFFFFFF } else { mezcla(mezcla(a[x0], a[x1], kx), mezcla(b[x0], b[x1], kx), ky) };
        }
    }
}

/// Las tablas de Huffman de ejemplo de la norma JPEG (anexo K), que son las que se dan por sabidas en el vídeo.
const TABLAS: [u8; 432] = [
    0xFF, 0xC4, 0x00, 0x1F, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02,
    0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05,
    0x04, 0x04, 0x00, 0x00, 0x01, 0x7D, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71,
    0x14, 0x32, 0x81, 0x91, 0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17, 0x18,
    0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53,
    0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x83,
    0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9,
    0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6,
    0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
    0xFF, 0xC4, 0x00, 0x1F, 0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02,
    0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x11, 0x00, 0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05,
    0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22,
    0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0, 0x15, 0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25,
    0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A,
    0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A,
    0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7,
    0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4,
    0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
];
/// Cuánto sitio hace falta para `con_tablas`.
pub const fn sitio_con_tablas(n: usize) -> usize { n + TABLAS.len() }
/// Copia un JPEG añadiéndole las tablas si no las trae, como pasa con muchas cámaras. Devuelve cuánto ocupa, o 0 si no es un JPEG o no cabe.
pub fn con_tablas(j: &[u8], o: &mut [u8]) -> usize {
    if !j.starts_with(&[0xFF, 0xD8]) {
        return 0;
    }
    let (mut p, mut faltan) = (2, true);
    while let Some(&[0xFF, que, a, b]) = j.get(p..p + 4) {
        faltan &= que != 0xC4;
        if que == 0xDA {
            break;
        }
        p += 2 + u16::from_be_bytes([a, b]) as usize;
    }
    if p >= j.len() {
        return 0;
    }
    let trozos: [&[u8]; 3] = [&j[..p], if faltan { &TABLAS } else { &[] }, &j[p..]];
    let n: usize = trozos.iter().map(|t| t.len()).sum();
    if n > o.len() {
        return 0;
    }
    trozos.iter().fold(0, |k, t| { o[k..k + t.len()].copy_from_slice(t); k + t.len() })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(a: u32, b: u32) -> bool { (0..3).all(|k| (a >> (k * 8) & 255).abs_diff(b >> (k * 8) & 255) <= 3) }
    #[test]
    fn colores() {
        // las barras de siempre: blanco, amarillo, cian, verde, magenta, rojo, azul y negro
        for (yuv, rgb) in [((235, 128, 128), 0xFFFFFF), ((210, 16, 146), 0xFFFF00), ((170, 166, 16), 0x00FFFF), ((145, 54, 34), 0x00FF00), ((106, 202, 222), 0xFF00FF), ((81, 90, 240), 0xFF0000), ((41, 240, 110), 0x0000FF), ((16, 128, 128), 0)] {
            let mut o = [0; 2];
            assert!(yuy2(&[yuv.0, yuv.1, yuv.0, yuv.2], 2, false, &mut o));
            assert!(o.iter().all(|p| cerca(*p, rgb)), "{yuv:?}: {o:06x?} y no {rgb:06x}");
        }
        // ni con los valores más raros se sale de su sitio
        for k in 0..=255u8 { let mut o = [0; 2]; assert!(yuy2(&[k, 255 - k, 255, k], 2, false, &mut o)); assert!(o.iter().all(|p| *p <= 0xFFFFFF)); }
    }
    #[test]
    fn espejo_y_medidas() {
        let b: Vec<u8> = (0..4).flat_map(|i| [16 + i * 20, 128, 26 + i * 20, 128]).collect();
        let (mut a, mut e) = ([0; 8], [0; 8]);
        assert!(yuy2(&b, 4, false, &mut a) && yuy2(&b, 4, true, &mut e));
        assert_eq!([a[3], a[2], a[1], a[0], a[7], a[6], a[5], a[4]], e);
        for (n, w, m) in [(16, 3, 8), (16, 0, 8), (15, 4, 8), (16, 4, 7), (16, 6, 8)] { assert!(!yuy2(&b[..n], w, false, &mut a[..m]), "{n} {w} {m}") }
    }
    #[test]
    fn huecos() {
        let h = Hueco { x: 10, y: 20, w: 640, h: 480 };
        assert_eq!(h.para(640, 480), h);
        assert_eq!(h.para(1280, 720), Hueco { x: 10, y: 80, w: 640, h: 360 });
        assert_eq!(h.para(100, 400), Hueco { x: 270, y: 20, w: 120, h: 480 });
        assert_eq!(h.para(0, 4).w, 0);
    }
    #[test]
    fn encajar() {
        let im: Vec<u32> = (0..12).map(|i| i * 0x070503).collect(); // 4 x 3
        // al mismo tamaño, igual, y sin tocar lo de alrededor
        let mut v = vec![0xABCDEF; 7 * 6];
        encaja(&im, 4, &mut v, 7, Hueco { x: 2, y: 1, w: 4, h: 3 });
        for y in 0..6 { for x in 0..7 { assert_eq!(v[y * 7 + x], if (2..6).contains(&x) && (1..4).contains(&y) { im[(y - 1) * 4 + x - 2] } else { 0xABCDEF }) } }
        // un color liso sigue liso a cualquier tamaño, y lo intermedio queda entre los dos
        for (w, h) in [(1, 1), (3, 2), (7, 6), (5, 1)] { let mut v = vec![0; 42]; encaja(&[0x8040FF; 12], 4, &mut v, 7, Hueco { x: 0, y: 0, w, h }); assert!((0..h).all(|y| v[y * 7..][..w].iter().all(|p| *p == 0x8040FF)), "{w}x{h}"); }
        let mut v = vec![0; 8];
        encaja(&[0x000000, 0xFFFFFF], 2, &mut v, 8, Hueco { x: 0, y: 0, w: 8, h: 1 });
        assert!(v.windows(2).all(|p| p[0] <= p[1]) && v[0] == 0 && v[7] > 0xF00000, "{v:06x?}");
        // huecos que no caben: ni se cuelga ni se sale
        encaja(&im, 4, &mut v, 8, Hueco { x: 3, y: 0, w: 8, h: 1 });
        encaja(&im, 4, &mut v, 8, Hueco { x: 0, y: 5, w: 8, h: 9 });
        encaja(&im, 4, &mut v, 8, Hueco { x: 0, y: 0, w: 8, h: 9 });
    }
    #[test]
    fn tablas() {
        let trozo = |m: u8, d: &[u8]| { let mut v = vec![0xFF, m]; v.extend((d.len() as u16 + 2).to_be_bytes()); v.extend(d); v };
        let datos = [trozo(0xDA, &[1, 2, 3]), vec![9, 0xFF, 0xC4, 8, 0xFF, 0xD9]].concat();
        let sin = [vec![0xFF, 0xD8], trozo(0xE0, &[7; 20]), trozo(0xDB, &[5; 65]), datos.clone()].concat();
        let con = [&sin[..sin.len() - datos.len()], &TABLAS, &datos].concat();
        let mut o = vec![0; sitio_con_tablas(con.len())];
        assert_eq!(con_tablas(&sin, &mut o), con.len());
        assert_eq!(o[..con.len()], con);
        // si las trae, se queda como está
        assert_eq!(con_tablas(&con, &mut o), con.len());
        assert_eq!(o[..con.len()], con);
        // cortado, sin sitio o cualquier otra cosa
        assert_eq!((con_tablas(&sin, &mut [0; 100]), con_tablas(&sin[1..], &mut o), con_tablas(&[], &mut o), con_tablas(&[0xFF, 0xD8], &mut o)), (0, 0, 0, 0));
        for i in 0..sin.len() { con_tablas(&sin[..i], &mut o); }
    }
}
