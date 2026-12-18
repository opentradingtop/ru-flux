//! Imágenes en grises y sumas de rectángulos.

#[derive(Clone, Copy)]
pub struct Gris<'a> { p: &'a [u8], w: usize, h: usize }
impl<'a> Gris<'a> {
    /// `None`: los puntos no son `w` por `h`, o es demasiado grande o pequeña.
    pub fn nueva(p: &'a [u8], w: usize, h: usize) -> Option<Gris<'a>> {
        ((16..=4096).contains(&w) && (16..=4096).contains(&h) && p.len() == w * h).then_some(Gris { p, w, h })
    }
    pub fn ancho(&self) -> i32 { self.w as i32 }
    pub fn alto(&self) -> i32 { self.h as i32 }
    /// Una fila entera.
    pub fn fila(&self, y: usize) -> &'a [u8] { &self.p[y * self.w..][..self.w] }
    /// El brillo de un punto; fuera de la imagen, el del borde.
    pub fn en(&self, x: i32, y: i32) -> i32 {
        let (x, y) = (x.clamp(0, self.ancho() - 1) as usize, y.clamp(0, self.alto() - 1) as usize);
        self.p[y * self.w + x] as i32
    }
    /// El brillo, por 256, entre cuatro puntos. El sitio va en 1/256 de punto.
    pub fn entre(&self, x: i32, y: i32) -> i32 {
        let (a, b, kx, ky) = (x >> 8, y >> 8, x & 255, y & 255);
        let fila = |y| self.en(a, y) * (256 - kx) + self.en(a + 1, y) * kx;
        (fila(b) * (256 - ky) + fila(b + 1) * ky) >> 8
    }
}

/// El brillo de una imagen YUY2: uno de cada dos bytes.
pub fn de_yuy2(b: &[u8], o: &mut [u8]) -> bool {
    if b.len() != o.len() * 2 {
        return false;
    }
    b.chunks_exact(2).zip(o).for_each(|(p, s)| *s = p[0]);
    true
}
/// El brillo de puntos 0xRRGGBB.
pub fn de_puntos(b: &[u32], o: &mut [u8]) {
    b.iter().zip(o).for_each(|(p, s)| *s = (((p >> 16 & 255) * 77 + (p >> 8 & 255) * 150 + (p & 255) * 29) >> 8) as u8);
}
/// La mitad de grande: cada punto, la media de cuatro.
pub fn mitad(g: Gris, o: &mut [u8]) -> bool {
    let (w, h) = (g.w / 2, g.h / 2);
    if o.len() != w * h {
        return false;
    }
    for (y, fila) in o.chunks_exact_mut(w).enumerate() {
        let (a, b) = (&g.p[y * 2 * g.w..][..w * 2], &g.p[(y * 2 + 1) * g.w..][..w * 2]);
        for ((s, p), q) in fila.iter_mut().zip(a.chunks_exact(2)).zip(b.chunks_exact(2)) {
            *s = ((p[0] as u32 + p[1] as u32 + q[0] as u32 + q[1] as u32 + 2) / 4) as u8;
        }
    }
    true
}
