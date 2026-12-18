//! La imagen de Ru Flux, dibujada por el propio sistema a cualquier tamaño y con bordes suaves: el símbolo (el zunzún de
//! ZunzúnOS, en verde azulado, con las alas en cobre y en movimiento), el nombre y el fondo del escritorio.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub struct Lienzo<'a> { px: &'a mut [u32], ancho: usize, alto: usize }
pub struct Colores {
    /// El fondo, de arriba abajo.
    pub arriba: u32,
    pub abajo: u32,
    /// Las alas y la estela (claro y oscuro), y el cuerpo.
    pub cobre: u32,
    pub cobre2: u32,
    pub agua: u32,
    pub agua2: u32,
    pub letra: u32,
}
impl Colores {
    /// Los de Ru Flux sobre el fondo de otro tema: más oscuros si el fondo es claro, y más claros sobre un color vivo.
    pub fn sobre(arriba: u32, abajo: u32) -> Colores {
        let luz = [16, 8, 0].iter().map(|s| abajo >> s & 255).sum::<u32>() / 3;
        let c = Colores { arriba, abajo, ..RU_FLUX };
        match luz {
            0..70 => c,
            70..150 => Colores { cobre: 0xFFEDD5, cobre2: 0xFDBA74, agua: 0xFFFFFF, agua2: 0xA5F3FC, letra: 0xFFFFFF, ..c },
            _ => Colores { cobre: RU_FLUX.cobre2, cobre2: 0x7C2D12, agua: 0x0891B2, agua2: 0x155E75, letra: 0x1F2937, ..c },
        }
    }
}
pub const RU_FLUX: Colores = Colores { arriba: 0x060A17, abajo: 0x0F2A43, cobre: 0xFDBA74, cobre2: 0xC2410C, agua: 0x67E8F9, agua2: 0x0E7490, letra: 0xF1F5F9 };

// ------------------------------------------------------------------- cuentas (sin biblioteca de matemáticas)
fn raiz(v: f32) -> f32 {
    if v <= 0.0 {
        return 0.0;
    }
    let mut r = f32::from_bits((v.to_bits() >> 1) + 0x1FBD_1DF5); // aproximación, y dos pasos de Newton
    r = 0.5 * (r + v / r);
    0.5 * (r + v / r)
}
/// Seno de un ángulo dado en vueltas (1 = 360 grados).
fn seno(vueltas: f32) -> f32 {
    let mut x = vueltas - vueltas as i32 as f32;
    if x < 0.0 {
        x += 1.0;
    }
    let (x, s) = if x < 0.5 { (x, 1.0) } else { (x - 0.5, -1.0) };
    let p = x * (0.5 - x); // Bhaskara: error menor de 0,002
    s * 16.0 * p / (1.25 - 4.0 * p)
}
fn mezcla(a: u32, b: u32, t: f32) -> u32 {
    let t = (t.clamp(0.0, 1.0) * 256.0) as u32;
    let c = |s: u32| (((a >> s & 255) * (256 - t) + (b >> s & 255) * t) >> 8) << s;
    c(16) | c(8) | c(0)
}

type Punto = (f32, f32, f32); // x, y y grosor (radio)

impl<'a> Lienzo<'a> {
    /// `px` son al menos `ancho * alto` puntos, fila a fila.
    pub fn nuevo(px: &'a mut [u32], ancho: usize, alto: usize) -> Option<Self> {
        (ancho > 0 && alto > 0 && ancho <= 16384 && alto <= 16384 && px.len() >= ancho * alto).then_some(Lienzo { px, ancho, alto })
    }
    fn pon(&mut self, x: usize, y: usize, color: u32, alfa: f32) {
        if x < self.ancho && let Some(p) = self.px.get_mut(y * self.ancho + x) {
            *p = mezcla(*p, color, alfa);
        }
    }
    /// Un trazo que pasa por `p`, con el grosor y el color cambiando de un extremo al otro.
    fn trazo(&mut self, p: &[Punto], c1: u32, c2: u32, alfa: f32) {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y, r) in p {
            (x0, y0, x1, y1) = (x0.min(x - r), y0.min(y - r), x1.max(x + r), y1.max(y + r));
        }
        let dentro = |v: f32, max: usize| v.clamp(0.0, max as f32) as usize;
        let tramos = p.len().saturating_sub(1).max(1) as f32;
        for py in dentro(y0 - 1.0, self.alto)..dentro(y1 + 2.0, self.alto) {
            for px in dentro(x0 - 1.0, self.ancho)..dentro(x1 + 2.0, self.ancho) {
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                let (mut mejor, mut donde) = (f32::MAX, 0.0);
                for (i, q) in p.windows(2).enumerate() {
                    let (a, b) = (q[0], q[1]);
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let l = dx * dx + dy * dy;
                    let t = if l > 0.0 { (((fx - a.0) * dx + (fy - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
                    let (ex, ey) = (fx - a.0 - dx * t, fy - a.1 - dy * t);
                    let d = raiz(ex * ex + ey * ey) - (a.2 + (b.2 - a.2) * t);
                    if d < mejor {
                        (mejor, donde) = (d, (i as f32 + t) / tramos);
                    }
                }
                if mejor < 0.5 {
                    self.pon(px, py, mezcla(c1, c2, donde), alfa * (0.5 - mejor).min(1.0));
                }
            }
        }
    }
    /// Curva con un punto de control; `r` son los grosores al principio, en medio y al final.
    #[allow(clippy::too_many_arguments)]
    fn curva(&mut self, en: &Marco, a: (f32, f32), m: (f32, f32), b: (f32, f32), r: [f32; 3], c1: u32, c2: u32) {
        let mut p = [(0.0, 0.0, 0.0); 49]; // con menos tramos se notan los empalmes
        for (i, q) in p.iter_mut().enumerate() {
            let t = i as f32 / 48.0;
            let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
            let g = if t < 0.5 { r[0] + (r[1] - r[0]) * t * 2.0 } else { r[1] + (r[2] - r[1]) * (t * 2.0 - 1.0) };
            *q = en.punto(a.0 * u + m.0 * v + b.0 * w, a.1 * u + m.1 * v + b.1 * w, g);
        }
        self.trazo(&p, c1, c2, 1.0);
    }
    fn recta(&mut self, en: &Marco, a: (f32, f32), b: (f32, f32), g: f32, c: u32) {
        self.trazo(&[en.punto(a.0, a.1, g), en.punto(b.0, b.1, g)], c, c, 1.0);
    }

    /// El símbolo en un cuadrado de `lado` puntos con la esquina en (x, y).
    pub fn simbolo(&mut self, x: i32, y: i32, lado: i32, c: &Colores) {
        let en = Marco { x: x as f32, y: y as f32, e: lado.max(1) as f32 };
        let g = if lado < 40 { 1.35 } else { 1.0 }; // en pequeño, trazos más gruesos: si no, desaparecen
        // las alas: tres plumas barridas hacia atrás
        for (m, b, r) in [((0.36, 0.40), (0.02, 0.43), 0.030), ((0.36, 0.30), (0.05, 0.22), 0.036), ((0.42, 0.20), (0.19, 0.03), 0.042)] {
            self.curva(&en, (0.53, 0.50), m, b, [r * g, r * g, 0.006 * g], c.cobre2, c.cobre);
        }
        // la cola, el cuerpo, la cabeza y el pico
        self.curva(&en, (0.40, 0.72), (0.30, 0.84), (0.13, 0.91), [0.026 * g, 0.018 * g, 0.005 * g], c.agua2, c.agua2);
        self.curva(&en, (0.40, 0.72), (0.34, 0.86), (0.23, 0.98), [0.026 * g, 0.018 * g, 0.005 * g], c.agua2, c.agua2);
        self.curva(&en, (0.645, 0.365), (0.64, 0.60), (0.36, 0.775), [0.085, 0.088, 0.020], c.agua, c.agua2);
        self.curva(&en, (0.70, 0.345), (0.84, 0.29), (0.985, 0.17), [0.030 * g, 0.014 * g, 0.006 * g], c.agua, c.agua);
        if lado >= 40 {
            let ojo = en.punto(0.668, 0.345, 0.016);
            self.trazo(&[ojo, ojo], c.arriba, c.arriba, 1.0);
        }
    }

    /// El nombre, con letras de trazo redondo dibujadas aquí; `alto` es el de las mayúsculas. Devuelve lo que ocupa a lo ancho.
    pub fn nombre(&mut self, x: i32, y: i32, alto: i32, c1: u32, c2: u32) -> i32 {
        let mut en = Marco { x: x as f32, y: y as f32, e: alto.max(1) as f32 };
        let g = 0.075;
        for (letra, avance) in [(b'R', 0.80), (b'u', 0.98), (b'F', 0.70), (b'l', 0.32), (b'u', 0.74), (b'x', 0.60)] {
            let c = if letra == b'R' || en.x < x as f32 + 0.9 * en.e { c1 } else { c2 };
            match letra {
                b'R' => {
                    self.recta(&en, (g, g), (g, 1.0 - g), g, c);
                    let mut p = [(0.0, 0.0, 0.0); 15];
                    p[0] = en.punto(g, g, g);
                    p[14] = en.punto(g, 0.56, g);
                    for (i, q) in p[1..14].iter_mut().enumerate() {
                        let v = i as f32 / 24.0; // media vuelta
                        *q = en.punto(0.34 + 0.2425 * seno(v), 0.3175 - 0.2425 * seno(v + 0.25), g);
                    }
                    self.trazo(&p, c, c, 1.0);
                    self.recta(&en, (0.36, 0.56), (0.60, 1.0 - g), g, c);
                }
                b'F' => {
                    self.recta(&en, (g, g), (g, 1.0 - g), g, c);
                    self.recta(&en, (g, g), (0.56, g), g, c);
                    self.recta(&en, (g, 0.50), (0.46, 0.50), g, c);
                }
                b'l' => self.recta(&en, (g, g), (g, 1.0 - g), g, c),
                b'u' => {
                    let mut p = [(0.0, 0.0, 0.0); 15];
                    p[0] = en.punto(g, 0.34, g);
                    p[14] = en.punto(0.525, 0.34, g);
                    for (i, q) in p[1..14].iter_mut().enumerate() {
                        let v = i as f32 / 24.0;
                        *q = en.punto(0.30 - 0.225 * seno(v + 0.25), 0.70 + 0.225 * seno(v), g);
                    }
                    self.trazo(&p, c, c, 1.0);
                    self.recta(&en, (0.525, 0.34), (0.525, 1.0 - g), g, c);
                }
                _ => {
                    self.recta(&en, (g, 0.34), (0.505, 1.0 - g), g, c);
                    self.recta(&en, (0.505, 0.34), (g, 1.0 - g), g, c);
                }
            }
            en.x += avance * en.e;
        }
        (en.x - x as f32) as i32
    }

    /// El fondo del escritorio: degradado, la estela y, abajo a la derecha, el símbolo con el nombre. `barra` son los
    /// puntos que tapa la barra por abajo.
    pub fn fondo(&mut self, barra: i32, c: &Colores) {
        self.degradado(c);
        let (w, h) = (self.ancho as i32, self.alto as i32 - barra);
        let lado = (w.min(h) * 30 / 100).clamp(24, 420);
        let (x, y) = (w - lado - lado * 45 / 100, h - lado - lado * 62 / 100);
        self.estela(x as f32 + lado as f32 * 0.30, y as f32 + lado as f32 * 0.34, lado as f32, c);
        self.simbolo(x, y, lado, c);
        let alto = lado * 20 / 100;
        let ancho = alto * 414 / 100; // lo que ocupa el nombre
        self.nombre(x + (lado - ancho) / 2, y + lado + lado * 12 / 100, alto, c.cobre, c.letra);
    }
    pub fn degradado(&mut self, c: &Colores) {
        const TRAMA: [u32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5]; // para que no se vean franjas
        let (w, h) = (self.ancho, self.alto);
        for (y, fila) in self.px.chunks_mut(w).take(h).enumerate() {
            for (x, p) in fila.iter_mut().enumerate() {
                // algo en diagonal: más claro hacia abajo a la derecha
                let t = ((y * 3 * w + x * h) * 1024 / (4 * w * h)) as u32;
                let d = TRAMA[(y & 3) * 4 + (x & 3)] * 64;
                let m = |s: u32| (((c.arriba >> s & 255) * (1024 - t) + (c.abajo >> s & 255) * t + d) >> 10) << s;
                *p = m(16) | m(8) | m(0);
            }
        }
    }
    /// Líneas que salen de las alas y se abren hacia la izquierda.
    fn estela(&mut self, x0: f32, y0: f32, lado: f32, c: &Colores) {
        const LINEAS: usize = 34;
        let (w, alto) = (x0.max(1.0), self.alto as f32);
        for k in 0..LINEAS {
            let f = k as f32 / (LINEAS - 1) as f32; // 0 la de arriba, 1 la de abajo
            let color = if f < 0.5 { mezcla(c.cobre, c.cobre2, f * 2.0) } else { mezcla(c.cobre2, c.agua2, f * 2.0 - 1.0) };
            let mut antes = y0 + (f - 0.5) * lado * 0.2;
            for x in (0..x0 as usize).rev() {
                let s = (w - x as f32) / w; // 0 en el ala, 1 en el borde izquierdo
                let abre = s * s * (3.0 - 2.0 * s);
                let y = y0 + (f - 0.5) * (lado * 0.2 + alto * 0.62 * abre) + seno(0.42 * s + 0.16 * f + 0.5) * alto * 0.15 * abre + s * alto * 0.02;
                let alfa = 0.34 * (s * 6.0).min(1.0) * (1.0 - 0.78 * s);
                // una línea de un punto de grueso, también cuando sube o baja deprisa
                let (a, b) = (antes.min(y) - 0.5, antes.max(y) + 0.5);
                for py in a.max(0.0) as usize..(b.max(0.0) as usize + 1).min(self.alto) {
                    let cubre = ((py as f32 + 1.0).min(b) - (py as f32).max(a)).clamp(0.0, 1.0);
                    self.pon(x, py, color, alfa * cubre / (b - a).max(1.0));
                }
                antes = y;
            }
        }
    }
}

struct Marco { x: f32, y: f32, e: f32 }
impl Marco {
    fn punto(&self, x: f32, y: f32, r: f32) -> Punto { (self.x + x * self.e, self.y + y * self.e, (r * self.e).max(0.5)) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn guarda(nombre: &str, px: &[u32], w: usize, h: usize) {
        if let Ok(d) = std::env::var("VER") {
            let mut o = format!("P6\n{w} {h}\n255\n").into_bytes();
            o.extend(px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
            std::fs::write(format!("{d}/{nombre}.ppm"), o).unwrap();
        }
    }
    #[test]
    fn cuentas() {
        for i in 0..4000 {
            let v = i as f32 * 0.37;
            assert!((raiz(v) - v.sqrt()).abs() <= 0.002 * v.sqrt().max(0.01), "raiz({v})");
            let a = (i as f32 - 2000.0) / 333.0;
            assert!((seno(a) - (a * std::f32::consts::TAU).sin()).abs() < 0.004, "seno({a})");
        }
        assert_eq!(mezcla(0x123456, 0xFFFFFF, 0.0), 0x123456);
        assert_eq!(mezcla(0x123456, 0xABCDEF, 1.0), 0xABCDEF);
    }
    #[test]
    fn cabe_en_cualquier_pantalla() {
        for (w, h) in [(1, 1), (7, 3), (3, 900), (480, 320), (1024, 600), (1366, 768), (2560, 1440)] {
            let mut px = vec![0xDEAD_BEEF; w * h + 5];
            Lienzo::nuevo(&mut px, w, h).unwrap().fondo(36, &RU_FLUX);
            assert!(px[..w * h].iter().all(|p| p >> 24 == 0), "{w}x{h}: punto sin pintar");
            assert!(px[w * h..].iter().all(|p| *p == 0xDEAD_BEEF), "{w}x{h}: pinta fuera");
            guarda(&format!("fondo-{w}x{h}"), &px, w, h);
        }
        assert!(Lienzo::nuevo(&mut [0; 10], 5, 3).is_none());
    }
    #[test]
    fn simbolo_y_nombre() {
        let (w, h) = (900, 420);
        let mut px = vec![0x0F172A; w * h];
        let mut l = Lienzo::nuevo(&mut px, w, h).unwrap();
        l.simbolo(20, 20, 320, &RU_FLUX);
        for (i, s) in [16, 20, 24, 32, 48, 64, 96].into_iter().enumerate() {
            l.simbolo(380 + i as i32 * 70, 20, s, &RU_FLUX);
        }
        assert_eq!(l.nombre(380, 160, 100, RU_FLUX.cobre, RU_FLUX.letra), 414);
        l.nombre(380, 300, 24, RU_FLUX.cobre, RU_FLUX.letra);
        l.nombre(520, 300, 14, RU_FLUX.cobre, RU_FLUX.letra);
        // medio fuera por cada lado no rompe nada
        for (x, y) in [(-200, -200), (850, 380), (-5000, 10), (10, 9000)] {
            l.simbolo(x, y, 300, &RU_FLUX);
        }
        guarda("marca", &px, w, h);
        assert!(px.iter().filter(|p| **p != 0x0F172A).count() > 10_000);
    }
}
