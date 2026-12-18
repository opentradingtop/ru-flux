//! Dibujar letras suavizadas: cada contorno se convierte en un mapa de cobertura (cuánto tapa la letra cada punto de la
//! pantalla, de 0 a 255) sumando el área que deja cada línea a su derecha. Los mapas se guardan para no repetirlos.
use crate::ttf::Trazo;
use crate::mates::Mates;
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

/// Un glifo ya dibujado: su cobertura y dónde va respecto al punto de la línea base.
#[derive(Clone, Debug, Default)]
pub struct Mapa {
    pub ancho: usize,
    pub alto: usize,
    pub izq: i32,
    pub arriba: i32,
    pub a: Vec<u8>,
}

struct Lienzo {
    w: usize,
    h: usize,
    a: Vec<f32>,
}
impl Lienzo {
    fn suma(&mut self, fila: usize, x: i32, v: f32) {
        let x = x.clamp(0, self.w as i32 + 1) as usize;
        if let Some(c) = self.a.get_mut(fila * (self.w + 2) + x) {
            *c += v;
        }
    }
    /// Una línea del contorno, en puntos de la pantalla con la y hacia abajo.
    fn linea(&mut self, p0: [f32; 2], p1: [f32; 2]) {
        if (p0[1] - p1[1]).abs() < 1e-6 {
            return;
        }
        let (dir, p0, p1) = if p0[1] < p1[1] { (1.0, p0, p1) } else { (-1.0, p1, p0) };
        let dxdy = (p1[0] - p0[0]) / (p1[1] - p0[1]);
        let mut x = p0[0];
        let y0 = p0[1].max(0.0);
        if p0[1] < 0.0 {
            x -= p0[1] * dxdy;
        }
        let ymax = (p1[1].techo() as usize).min(self.h);
        for y in (y0 as usize)..ymax {
            let dy = ((y + 1) as f32).min(p1[1]) - (y as f32).max(p0[1]);
            let xn = x + dxdy * dy;
            let d = dy * dir;
            let (x0, x1) = if x < xn { (x, xn) } else { (xn, x) };
            let (x0f, x1c) = (x0.suelo(), x1.techo());
            let (x0i, x1i) = (x0f as i32, x1c as i32);
            if x1i <= x0i + 1 {
                let xm = 0.5 * (x + xn) - x0f;
                self.suma(y, x0i, d - d * xm);
                self.suma(y, x0i + 1, d * xm);
            } else {
                let s = 1.0 / (x1 - x0);
                let fr0 = x0 - x0f;
                let a0 = 0.5 * s * (1.0 - fr0) * (1.0 - fr0);
                let fr1 = x1 - x1c + 1.0;
                let am = 0.5 * s * fr1 * fr1;
                self.suma(y, x0i, d * a0);
                if x1i == x0i + 2 {
                    self.suma(y, x0i + 1, d * (1.0 - a0 - am));
                } else {
                    let a1 = s * (1.5 - fr0);
                    self.suma(y, x0i + 1, d * (a1 - a0));
                    for xi in x0i + 2..x1i - 1 {
                        self.suma(y, xi, d * s);
                    }
                    let a2 = a1 + (x1i - x0i - 3) as f32 * s;
                    self.suma(y, x1i - 1, d * (1.0 - a2 - am));
                }
                self.suma(y, x1i, d * am);
            }
            x = xn;
        }
    }
}

/// Dibuja un contorno (en unidades de la letra, y hacia arriba) a `escala` puntos de pantalla por unidad, corrido `dx`
/// puntos a la derecha (para colocar las letras con precisión de un cuarto de punto).
pub fn dibuja(trazos: &[Trazo], escala: f32, dx: f32) -> Mapa {
    let pon = |p: [f32; 2]| [p[0] * escala + dx, -p[1] * escala];
    let mut caja = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for t in trazos {
        let pts: &[[f32; 2]] = match t {
            Trazo::Linea(a, b) => &[*a, *b],
            Trazo::Curva(a, b, c) => &[*a, *b, *c],
        };
        for p in pts {
            let q = pon(*p);
            caja = [caja[0].min(q[0]), caja[1].min(q[1]), caja[2].max(q[0]), caja[3].max(q[1])];
        }
    }
    if trazos.is_empty() || !(caja[2] - caja[0]).is_finite() || caja[2] - caja[0] > 4000.0 || caja[3] - caja[1] > 4000.0 {
        return Mapa::default();
    }
    let (izq, arriba) = (caja[0].suelo() as i32, caja[1].suelo() as i32);
    let (w, h) = ((caja[2].techo() as i32 - izq + 1) as usize, (caja[3].techo() as i32 - arriba + 1) as usize);
    let mut l = Lienzo { w, h, a: vec![0.0; (w + 2) * h + 1] };
    let rel = |p: [f32; 2]| {
        let q = pon(p);
        [q[0] - izq as f32, q[1] - arriba as f32]
    };
    for t in trazos {
        match *t {
            Trazo::Linea(a, b) => l.linea(rel(a), rel(b)),
            Trazo::Curva(a, c, b) => {
                let (a, c, b) = (rel(a), rel(c), rel(b));
                let (ex, ey) = (a[0] - 2.0 * c[0] + b[0], a[1] - 2.0 * c[1] + b[1]);
                let n = 1 + ((3.0 * (ex * ex + ey * ey)).raiz().raiz() as usize).min(64);
                let mut p = a;
                for k in 1..=n {
                    let t = k as f32 / n as f32;
                    let u = 1.0 - t;
                    let q = [u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]];
                    l.linea(p, q);
                    p = q;
                }
            }
        }
    }
    let mut a = vec![0u8; w * h];
    for y in 0..h {
        let mut acc = 0.0f32;
        for x in 0..w {
            acc += l.a[y * (w + 2) + x];
            a[y * w + x] = (acc.abs().min(1.0) * 255.0 + 0.5) as u8;
        }
    }
    Mapa { ancho: w, alto: h, izq, arriba, a }
}

/// Mezcla `c` sobre `fondo` con opacidad `a` (0 a 255). Los colores van como 0xRRGGBB.
pub fn mezcla(fondo: u32, c: u32, a: u32) -> u32 {
    if a >= 255 {
        return c;
    }
    let canal = |s: u32| {
        let (f, t) = ((fondo >> s) & 255, (c >> s) & 255);
        ((f * (255 - a) + t * a + 127) / 255) << s
    };
    canal(16) | canal(8) | canal(0)
}

/// Un trozo de pantalla donde se dibuja: los puntos, cuántos hay por fila, y el rectángulo que se puede tocar.
pub struct Lamina<'a> {
    pub px: &'a mut [u32],
    pub paso: usize,
    pub recorte: [i32; 4],
}
impl Lamina<'_> {
    /// Pone el mapa con su esquina en `x`,`y`.
    pub fn mapa(&mut self, m: &Mapa, x: i32, y: i32, color: u32) {
        let [rx0, ry0, rx1, ry1] = self.recorte;
        for fy in 0..m.alto as i32 {
            let py = y + fy;
            if py < ry0 || py >= ry1 {
                continue;
            }
            for fx in 0..m.ancho as i32 {
                let px = x + fx;
                if px < rx0 || px >= rx1 {
                    continue;
                }
                let a = m.a[(fy as usize) * m.ancho + fx as usize] as u32;
                if a > 0 && let Some(p) = self.px.get_mut(py as usize * self.paso + px as usize) {
                    *p = mezcla(*p, color, a);
                }
            }
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let [rx0, ry0, rx1, ry1] = self.recorte;
        for py in y.max(ry0)..(y + h).min(ry1) {
            for px in x.max(rx0)..(x + w).min(rx1) {
                if let Some(p) = self.px.get_mut(py as usize * self.paso + px as usize) {
                    *p = color;
                }
            }
        }
    }
    /// Un rectángulo medio transparente (la selección, el resaltado).
    pub fn velo(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, a: u32) {
        let [rx0, ry0, rx1, ry1] = self.recorte;
        for py in y.max(ry0)..(y + h).min(ry1) {
            for px in x.max(rx0)..(x + w).min(rx1) {
                if let Some(p) = self.px.get_mut(py as usize * self.paso + px as usize) {
                    *p = mezcla(*p, color, a);
                }
            }
        }
    }
}

/// Los glifos ya dibujados, por letra, glifo, tamaño (en cuartos de punto) y desplazamiento (en cuartos de punto).
#[derive(Default)]
pub struct Memoria {
    m: BTreeMap<(u8, u32, u32, u8), Mapa>,
    bytes: usize,
}
impl Memoria {
    pub fn da(&mut self, clave: (u8, u32, u32, u8), hacer: impl FnOnce() -> Mapa) -> &Mapa {
        if self.bytes > 24 << 20 {
            self.m.clear();
            self.bytes = 0;
        }
        if !self.m.contains_key(&clave) {
            let m = hacer();
            self.bytes += m.a.len() + 64;
            self.m.insert(clave, m);
        }
        &self.m[&clave]
    }
}
