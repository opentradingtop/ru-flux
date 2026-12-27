//! Lo básico: cuentas con decimales (sin biblioteca estándar), matrices, cajas y colores.
pub use ru_oficina::mates::Mates;

pub const PI: f32 = core::f32::consts::PI;

pub fn seno(x: f32) -> f32 { seno64(x as f64) as f32 }
pub fn coseno(x: f32) -> f32 { seno64(x as f64 + core::f64::consts::FRAC_PI_2) as f32 }
pub fn seno64(x: f64) -> f64 {
    if !x.is_finite() || x.abs() > 1e12 {
        return 0.0;
    }
    let t = core::f64::consts::TAU;
    let mut x = x - ((x / t) as i64 as f64) * t;
    if x > core::f64::consts::PI {
        x -= t;
    } else if x < -core::f64::consts::PI {
        x += t;
    }
    if x > core::f64::consts::FRAC_PI_2 {
        x = core::f64::consts::PI - x;
    } else if x < -core::f64::consts::FRAC_PI_2 {
        x = -core::f64::consts::PI - x;
    }
    let q = x * x;
    x * (1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0 * (1.0 - q / 72.0 * (1.0 - q / 110.0 * (1.0 - q / 156.0))))))
}
pub fn tangente(x: f32) -> f32 {
    let c = coseno(x);
    if c.abs() < 1e-6 { 1e6 } else { seno(x) / c }
}
/// Ángulo del punto (x, y), entre -PI y PI.
pub fn atan2(y: f32, x: f32) -> f32 {
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let (ax, ay) = (x.abs(), y.abs());
    let (mi, ma) = (ax.min(ay), ax.max(ay));
    let a = mi / ma;
    // se dobla el ángulo hacia el origen dos veces y ahí la serie acierta de sobra
    let b = a / (1.0 + (1.0 + a * a).raiz());
    let c = b / (1.0 + (1.0 + b * b).raiz());
    let s = c * c;
    let mut r = 4.0 * c * (1.0 - s * (1.0 / 3.0 - s * (0.2 - s * (1.0 / 7.0 - s / 9.0))));
    if ay > ax {
        r = PI / 2.0 - r;
    }
    if x < 0.0 {
        r = PI - r;
    }
    if y < 0.0 { -r } else { r }
}
pub fn potencia(x: f32, y: f32) -> f32 {
    if x <= 0.0 {
        return if y == 0.0 { 1.0 } else { 0.0 };
    }
    exp2(log2(x) * y)
}
pub fn log2(x: f32) -> f32 {
    let b = x.to_bits();
    let e = ((b >> 23) as i32 - 127) as f32;
    let m = f32::from_bits((b & 0x7f_ffff) | 0x3f80_0000);
    let t = (m - core::f32::consts::SQRT_2) / (m + core::f32::consts::SQRT_2);
    let q = t * t;
    e + 0.5 + t * (2.0 + q * (2.0 / 3.0 + q * (0.4 + q * (2.0 / 7.0)))) * core::f32::consts::LOG2_E
}
pub fn exp2(x: f32) -> f32 {
    let x = x.clamp(-126.0, 127.0);
    let e = x.suelo();
    let f = (x - e) * core::f32::consts::LN_2;
    let p = 1.0 + f * (1.0 + f * (0.5 + f * (1.0 / 6.0 + f * (1.0 / 24.0 + f * (1.0 / 120.0 + f / 720.0)))));
    p * f32::from_bits(((e as i32 + 127) as u32) << 23)
}
pub fn hipot(a: f32, b: f32) -> f32 { (a * a + b * b).raiz() }

/// Matriz afín: x' = a·x + c·y + e, y' = b·x + d·y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Af(pub [f32; 6]);
impl Default for Af {
    fn default() -> Af { Af::ID }
}
impl Af {
    pub const ID: Af = Af([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    pub fn mueve(x: f32, y: f32) -> Af { Af([1.0, 0.0, 0.0, 1.0, x, y]) }
    pub fn escala(x: f32, y: f32) -> Af { Af([x, 0.0, 0.0, y, 0.0, 0.0]) }
    pub fn gira(a: f32) -> Af {
        let (s, c) = (seno(a), coseno(a));
        Af([c, s, -s, c, 0.0, 0.0])
    }
    /// Primero `o` y después `self`.
    pub fn por(&self, o: &Af) -> Af {
        let (m, n) = (&self.0, &o.0);
        Af([
            m[0] * n[0] + m[2] * n[1],
            m[1] * n[0] + m[3] * n[1],
            m[0] * n[2] + m[2] * n[3],
            m[1] * n[2] + m[3] * n[3],
            m[0] * n[4] + m[2] * n[5] + m[4],
            m[1] * n[4] + m[3] * n[5] + m[5],
        ])
    }
    pub fn punto(&self, x: f32, y: f32) -> [f32; 2] {
        let m = &self.0;
        [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
    }
    pub fn det(&self) -> f32 { self.0[0] * self.0[3] - self.0[1] * self.0[2] }
    pub fn inversa(&self) -> Option<Af> {
        let d = self.det();
        if d.abs() < 1e-9 || !d.is_finite() {
            return None;
        }
        let m = &self.0;
        Some(Af([m[3] / d, -m[1] / d, -m[2] / d, m[0] / d, (m[2] * m[5] - m[3] * m[4]) / d, (m[1] * m[4] - m[0] * m[5]) / d]))
    }
    pub fn recta(&self) -> bool { self.0[1].abs() < 1e-5 && self.0[2].abs() < 1e-5 && self.0[0] > 0.0 && self.0[3] > 0.0 }
    pub fn solo_mueve(&self) -> bool { self.recta() && (self.0[0] - 1.0).abs() < 1e-5 && (self.0[3] - 1.0).abs() < 1e-5 }
    /// Cuánto agranda, de media.
    pub fn aumento(&self) -> f32 { self.det().abs().raiz() }
    pub fn caja(&self, r: Caj) -> Caj {
        let p = [self.punto(r.x, r.y), self.punto(r.x + r.w, r.y), self.punto(r.x, r.y + r.h), self.punto(r.x + r.w, r.y + r.h)];
        let (mut a, mut b, mut c, mut d) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for q in p {
            a = a.min(q[0]);
            b = b.min(q[1]);
            c = c.max(q[0]);
            d = d.max(q[1]);
        }
        Caj { x: a, y: b, w: c - a, h: d - b }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caj {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Caj {
    pub fn n(x: f32, y: f32, w: f32, h: f32) -> Caj { Caj { x, y, w, h } }
    pub fn dentro(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn crece(&self, d: f32) -> Caj { Caj { x: self.x - d, y: self.y - d, w: (self.w + 2.0 * d).max(0.0), h: (self.h + 2.0 * d).max(0.0) } }
    pub fn mete(&self, l: [f32; 4]) -> Caj { Caj { x: self.x + l[3], y: self.y + l[0], w: (self.w - l[1] - l[3]).max(0.0), h: (self.h - l[0] - l[2]).max(0.0) } }
    pub fn une(&self, o: &Caj) -> Caj {
        if self.w <= 0.0 || self.h <= 0.0 {
            return *o;
        }
        if o.w <= 0.0 || o.h <= 0.0 {
            return *self;
        }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Caj { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y }
    }
    /// La caja de puntos de pantalla que la contiene.
    pub fn entera(&self) -> Ent4 {
        let l = |v: f32| v.clamp(-30000.0, 30000.0);
        Ent4 { x0: l(self.x).suelo() as i32, y0: l(self.y).suelo() as i32, x1: l(self.x + self.w).techo() as i32, y1: l(self.y + self.h).techo() as i32 }
    }
}
/// Caja de puntos enteros: de (x0, y0) a (x1, y1), sin incluir el último.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ent4 {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}
impl Ent4 {
    pub fn n(x0: i32, y0: i32, x1: i32, y1: i32) -> Ent4 { Ent4 { x0, y0, x1, y1 } }
    pub fn vacia(&self) -> bool { self.x1 <= self.x0 || self.y1 <= self.y0 }
    pub fn corta(&self, o: &Ent4) -> Ent4 { Ent4 { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) } }
    pub fn une(&self, o: &Ent4) -> Ent4 {
        if self.vacia() {
            *o
        } else if o.vacia() {
            *self
        } else {
            Ent4 { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
        }
    }
    pub fn crece(&self, d: i32) -> Ent4 { Ent4 { x0: self.x0 - d, y0: self.y0 - d, x1: self.x1 + d, y1: self.y1 + d } }
    pub fn area(&self) -> i64 { if self.vacia() { 0 } else { (self.x1 - self.x0) as i64 * (self.y1 - self.y0) as i64 } }
}

/// Colores: 0xAARRGGBB sin premultiplicar.
pub type Color = u32;
pub const NEGRO: Color = 0xff00_0000;
pub const NADA: Color = 0;
pub fn alfa(c: Color) -> u32 { c >> 24 }
pub fn con_alfa(c: Color, a: f32) -> Color { (c & 0xff_ffff) | (((c >> 24) as f32 * a.clamp(0.0, 1.0) + 0.5) as u32) << 24 }
pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    let q = |v: f32| (v.clamp(0.0, 255.0) + 0.5) as u32;
    q(a * 255.0) << 24 | q(r) << 16 | q(g) << 8 | q(b)
}
fn d255(v: u32) -> u32 { (v + 128 + ((v + 128) >> 8)) >> 8 }
pub fn premul(c: Color) -> u32 {
    let a = c >> 24;
    match a {
        255 => c,
        0 => 0,
        _ => a << 24 | d255((c >> 16 & 255) * a) << 16 | d255((c >> 8 & 255) * a) << 8 | d255((c & 255) * a),
    }
}
pub fn despremul(c: u32) -> Color {
    let a = c >> 24;
    if a == 255 || a == 0 {
        return if a == 0 { 0 } else { c };
    }
    let f = |v: u32| ((v * 255 + a / 2) / a).min(255);
    a << 24 | f(c >> 16 & 255) << 16 | f(c >> 8 & 255) << 8 | f(c & 255)
}
/// Multiplica los cuatro canales por `a` (0 a 256).
#[inline(always)]
pub fn atenua(c: u32, a: u32) -> u32 { ((c & 0xff_00ff) * a >> 8 & 0xff_00ff) | ((c >> 8 & 0xff_00ff) * a & 0xff00_ff00) }
/// Pone `s` (premultiplicado) encima de `d` (premultiplicado).
#[inline(always)]
pub fn encima(d: u32, s: u32) -> u32 {
    let i = 256 - (s >> 24) - (s >> 31);
    s.wrapping_add(atenua(d, i))
}
pub fn mezcla_color(a: Color, b: Color, t: f32) -> Color {
    // se mezcla premultiplicado, como piden las transiciones y los degradados
    let (aa, ab) = ((a >> 24) as f32, (b >> 24) as f32);
    let al = aa + (ab - aa) * t;
    if al <= 0.0 {
        return 0;
    }
    let f = |s: u32| {
        let (x, y) = ((a >> s & 255) as f32 * aa, (b >> s & 255) as f32 * ab);
        ((x + (y - x) * t) / al).clamp(0.0, 255.0)
    };
    rgba(f(16), f(8), f(0), al / 255.0)
}
pub fn hsl(h: f32, s: f32, l: f32, a: f32) -> Color {
    let h = h - (h / 360.0).suelo() * 360.0;
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let f = |n: f32| {
        let k = n + h / 30.0;
        let k = k - (k / 12.0).suelo() * 12.0;
        l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    rgba(f(0.0) * 255.0, f(8.0) * 255.0, f(4.0) * 255.0, a)
}
/// Número entero de 64 bits que resume unos datos (para saber si algo cambió).
#[derive(Clone, Copy)]
pub struct Huella(pub u64);
impl Default for Huella {
    fn default() -> Self { Huella(0xcbf2_9ce4_8422_2325) }
}
impl Huella {
    pub fn u(&mut self, v: u64) { self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95); }
    pub fn f(&mut self, v: f32) { self.u(v.to_bits() as u64) }
    pub fn s(&mut self, v: &[u8]) {
        for c in v.chunks(8) {
            let mut b = [0u8; 8];
            b[..c.len()].copy_from_slice(c);
            self.u(u64::from_le_bytes(b));
        }
        self.u(v.len() as u64);
    }
}
