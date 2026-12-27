//! Trazados: líneas y curvas, su relleno y su trazo con grosor, y el paso a cobertura de puntos con bordes suaves.
use crate::base::*;
use alloc::vec;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tr {
    M([f32; 2]),
    L([f32; 2]),
    Q([f32; 2], [f32; 2]),
    C([f32; 2], [f32; 2], [f32; 2]),
    Z,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Camino {
    pub t: Vec<Tr>,
    pub ini: [f32; 2],
    pub fin: [f32; 2],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Punta {
    #[default]
    Corta,
    Redonda,
    Cuadrada,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Junta {
    #[default]
    Pico,
    Redonda,
    Bisel,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Pluma {
    pub ancho: f32,
    pub punta: Punta,
    pub junta: Junta,
    pub pico: f32,
    pub rayas: Vec<f32>,
    pub desfase: f32,
}
impl Default for Pluma {
    fn default() -> Self { Pluma { ancho: 1.0, punta: Punta::Corta, junta: Junta::Pico, pico: 10.0, rayas: Vec::new(), desfase: 0.0 } }
}

/// Una línea quebrada, abierta o cerrada.
pub struct Quebrada {
    pub p: Vec<[f32; 2]>,
    pub cerrada: bool,
}

impl Camino {
    pub fn vacio(&self) -> bool { self.t.is_empty() }
    pub fn mueve(&mut self, x: f32, y: f32) {
        self.t.push(Tr::M([x, y]));
        self.ini = [x, y];
        self.fin = [x, y];
    }
    pub fn linea(&mut self, x: f32, y: f32) {
        if self.t.is_empty() {
            return self.mueve(x, y);
        }
        self.t.push(Tr::L([x, y]));
        self.fin = [x, y];
    }
    pub fn cuad(&mut self, a: f32, b: f32, x: f32, y: f32) {
        if self.t.is_empty() {
            self.mueve(a, b);
        }
        self.t.push(Tr::Q([a, b], [x, y]));
        self.fin = [x, y];
    }
    pub fn cubica(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        if self.t.is_empty() {
            self.mueve(a, b);
        }
        self.t.push(Tr::C([a, b], [c, d], [x, y]));
        self.fin = [x, y];
    }
    pub fn cierra(&mut self) {
        if !self.t.is_empty() {
            self.t.push(Tr::Z);
            self.fin = self.ini;
        }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.mueve(x, y);
        self.linea(x + w, y);
        self.linea(x + w, y + h);
        self.linea(x, y + h);
        self.cierra();
    }
    /// Rectángulo de esquinas redondas: radios en el orden de CSS (arriba-izquierda, arriba-derecha, abajo-derecha, abajo-izquierda).
    pub fn redondo(&mut self, r: Caj, rad: [f32; 4]) {
        let rad = ajusta_radios(r, rad);
        if rad.iter().all(|v| *v <= 0.0) {
            return self.rect(r.x, r.y, r.w, r.h);
        }
        self.redondo2(r, rad, rad);
    }
    /// Con un radio a lo ancho y otro a lo alto en cada esquina.
    pub fn redondo2(&mut self, r: Caj, h: [f32; 4], v: [f32; 4]) {
        const K: f32 = 0.447_715_25;
        let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
        self.mueve(x0 + h[0], y0);
        self.linea(x1 - h[1], y0);
        self.cubica(x1 - h[1] * K, y0, x1, y0 + v[1] * K, x1, y0 + v[1]);
        self.linea(x1, y1 - v[2]);
        self.cubica(x1, y1 - v[2] * K, x1 - h[2] * K, y1, x1 - h[2], y1);
        self.linea(x0 + h[3], y1);
        self.cubica(x0 + h[3] * K, y1, x0, y1 - v[3] * K, x0, y1 - v[3]);
        self.linea(x0, y0 + v[0]);
        self.cubica(x0, y0 + v[0] * K, x0 + h[0] * K, y0, x0 + h[0], y0);
        self.cierra();
    }
    /// Arco de elipse con centro, radios, giro y ángulos; `anti` gira al revés. Une con una línea si ya había trazado.
    pub fn elipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, giro: f32, a0: f32, a1: f32, anti: bool) {
        if ![cx, cy, rx, ry, a0, a1].iter().all(|v| v.is_finite()) {
            return;
        }
        let dos = 2.0 * PI;
        let mut d = a1 - a0;
        if !anti && d >= dos || anti && -d >= dos {
            d = if anti { -dos } else { dos };
        } else {
            d -= (d / dos).suelo() * dos;
            if anti && d > 0.0 {
                d -= dos;
            }
        }
        let (cg, sg) = (coseno(giro), seno(giro));
        let p = |a: f32| {
            let (x, y) = (rx * coseno(a), ry * seno(a));
            [cx + x * cg - y * sg, cy + x * sg + y * cg]
        };
        let v = |a: f32| {
            let (x, y) = (-rx * seno(a), ry * coseno(a));
            [x * cg - y * sg, x * sg + y * cg]
        };
        let q = p(a0);
        if self.t.is_empty() {
            self.mueve(q[0], q[1]);
        } else {
            self.linea(q[0], q[1]);
        }
        let n = ((d.abs() / (PI / 2.0)).techo() as i32).clamp(1, 4);
        let paso = d / n as f32;
        let k = 4.0 / 3.0 * tangente(paso / 4.0);
        let mut a = a0;
        for _ in 0..n {
            let b = a + paso;
            let (p0, v0, p1, v1) = (p(a), v(a), p(b), v(b));
            self.cubica(p0[0] + k * v0[0], p0[1] + k * v0[1], p1[0] - k * v1[0], p1[1] - k * v1[1], p1[0], p1[1]);
            a = b;
        }
    }
    /// arcTo de canvas: redondea la esquina (x1, y1) camino de (x2, y2).
    pub fn arco_a(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, r: f32) {
        if self.t.is_empty() {
            self.mueve(x1, y1);
        }
        let [x0, y0] = self.fin;
        let (a, b) = ([x0 - x1, y0 - y1], [x2 - x1, y2 - y1]);
        let (la, lb) = (hipot(a[0], a[1]), hipot(b[0], b[1]));
        let cr = a[0] * b[1] - a[1] * b[0];
        if la < 1e-6 || lb < 1e-6 || cr.abs() < 1e-6 || r <= 0.0 {
            return self.linea(x1, y1);
        }
        let (ua, ub) = ([a[0] / la, a[1] / la], [b[0] / lb, b[1] / lb]);
        let co = (ua[0] * ub[0] + ua[1] * ub[1]).clamp(-1.0, 1.0);
        let d = r * ((1.0 + co) / (1.0 - co)).raiz();
        let (p, q) = ([x1 + ua[0] * d, y1 + ua[1] * d], [x1 + ub[0] * d, y1 + ub[1] * d]);
        let m = [ua[0] + ub[0], ua[1] + ub[1]];
        let lm = hipot(m[0], m[1]).max(1e-6);
        let h = hipot(r, d);
        let c = [x1 + m[0] / lm * h, y1 + m[1] / lm * h];
        self.elipse(c[0], c[1], r, r, 0.0, atan2(p[1] - c[1], p[0] - c[0]), atan2(q[1] - c[1], q[0] - c[0]), cr > 0.0);
    }
    pub fn anade(&mut self, o: &Camino, m: &Af) {
        for t in &o.t {
            let f = |p: &[f32; 2]| m.punto(p[0], p[1]);
            self.t.push(match t {
                Tr::M(p) => Tr::M(f(p)),
                Tr::L(p) => Tr::L(f(p)),
                Tr::Q(a, p) => Tr::Q(f(a), f(p)),
                Tr::C(a, b, p) => Tr::C(f(a), f(b), f(p)),
                Tr::Z => Tr::Z,
            });
        }
        self.ini = m.punto(o.ini[0], o.ini[1]);
        self.fin = m.punto(o.fin[0], o.fin[1]);
    }
    pub fn caja(&self) -> Caj {
        let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
        let mut v = |p: &[f32; 2]| {
            for i in 0..2 {
                a[i] = a[i].min(p[i]);
                b[i] = b[i].max(p[i]);
            }
        };
        for t in &self.t {
            match t {
                Tr::M(p) | Tr::L(p) => v(p),
                Tr::Q(p, q) => {
                    v(p);
                    v(q)
                }
                Tr::C(p, q, r) => {
                    v(p);
                    v(q);
                    v(r)
                }
                Tr::Z => {}
            }
        }
        if a[0] > b[0] { Caj::default() } else { Caj { x: a[0], y: a[1], w: b[0] - a[0], h: b[1] - a[1] } }
    }
    /// Pasa las curvas a líneas, ya con la matriz puesta.
    pub fn quebradas(&self, m: &Af) -> Vec<Quebrada> {
        let mut r: Vec<Quebrada> = Vec::new();
        let mut p: Vec<[f32; 2]> = Vec::new();
        let mut ini = [0.0; 2];
        for t in &self.t {
            match t {
                Tr::M(a) => {
                    if !p.is_empty() {
                        r.push(Quebrada { p: core::mem::take(&mut p), cerrada: false });
                    }
                    ini = m.punto(a[0], a[1]);
                    p.push(ini);
                }
                Tr::Z => {
                    if !p.is_empty() {
                        r.push(Quebrada { p: core::mem::take(&mut p), cerrada: true });
                    }
                }
                _ => {
                    if p.is_empty() {
                        p.push(ini);
                    }
                    let a = p[p.len() - 1];
                    match t {
                        Tr::L(b) => p.push(m.punto(b[0], b[1])),
                        Tr::Q(c, b) => {
                            let (c, b) = (m.punto(c[0], c[1]), m.punto(b[0], b[1]));
                            let e = hipot(a[0] - 2.0 * c[0] + b[0], a[1] - 2.0 * c[1] + b[1]);
                            let n = 1 + ((e * 1.5).raiz() as usize).min(60);
                            for k in 1..=n {
                                let t = k as f32 / n as f32;
                                let u = 1.0 - t;
                                p.push([u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]]);
                            }
                        }
                        Tr::C(c, d, b) => {
                            let (c, d, b) = (m.punto(c[0], c[1]), m.punto(d[0], d[1]), m.punto(b[0], b[1]));
                            let e = hipot(a[0] - 2.0 * c[0] + d[0], a[1] - 2.0 * c[1] + d[1]).max(hipot(c[0] - 2.0 * d[0] + b[0], c[1] - 2.0 * d[1] + b[1]));
                            let n = 1 + ((e * 4.0).raiz() as usize).min(100);
                            for k in 1..=n {
                                let t = k as f32 / n as f32;
                                let u = 1.0 - t;
                                let (x, y, z, w) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                                p.push([x * a[0] + y * c[0] + z * d[0] + w * b[0], x * a[1] + y * c[1] + z * d[1] + w * b[1]]);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if !p.is_empty() {
            r.push(Quebrada { p, cerrada: false });
        }
        r
    }
    pub fn largo(&self) -> f32 {
        self.quebradas(&Af::ID).iter().map(|q| {
            let mut s: f32 = q.p.windows(2).map(|w| hipot(w[1][0] - w[0][0], w[1][1] - w[0][1])).sum();
            if q.cerrada && let (Some(a), Some(b)) = (q.p.first(), q.p.last()) {
                s += hipot(a[0] - b[0], a[1] - b[1]);
            }
            s
        }).sum()
    }
    /// El punto a distancia `d` del comienzo.
    pub fn punto_en(&self, mut d: f32) -> [f32; 2] {
        let mut u = [0.0; 2];
        for q in self.quebradas(&Af::ID) {
            for w in q.p.windows(2) {
                let l = hipot(w[1][0] - w[0][0], w[1][1] - w[0][1]);
                if d <= l && l > 0.0 {
                    let t = d / l;
                    return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
                }
                d -= l;
                u = w[1];
            }
        }
        u
    }
}
/// Recorta los radios para que quepan en la caja.
pub fn ajusta_radios(r: Caj, mut rad: [f32; 4]) -> [f32; 4] {
    for v in rad.iter_mut() {
        *v = v.max(0.0);
    }
    let mut k = 1.0f32;
    for (s, l) in [(rad[0] + rad[1], r.w), (rad[2] + rad[3], r.w), (rad[1] + rad[2], r.h), (rad[3] + rad[0], r.h)] {
        if s > l && s > 0.0 {
            k = k.min(l.max(0.0) / s);
        }
    }
    if k < 1.0 {
        rad.iter_mut().for_each(|v| *v *= k);
    }
    rad
}

/// Pasa contornos a cobertura. Suma el área que cada línea deja a su derecha y solo mira los puntos que toca, así una línea
/// fina de lado a lado cuesta poco.
#[derive(Default)]
pub struct Tramo {
    a: Vec<f32>,
    w: usize,
    h: usize,
    ox: i32,
    oy: i32,
    filas: Vec<(i32, i32)>,
    cob: Vec<u8>,
}
impl Tramo {
    /// Prepara para dibujar dentro de `r` (lo de fuera no se pinta, pero cuenta).
    pub fn abre(&mut self, r: Ent4) {
        self.w = (r.x1 - r.x0).max(0) as usize;
        self.h = (r.y1 - r.y0).max(0) as usize;
        self.ox = r.x0;
        self.oy = r.y0;
        let n = (self.w + 2) * self.h;
        if self.a.len() < n {
            self.a.resize(n, 0.0);
        }
        self.filas.clear();
        self.filas.resize(self.h, (i32::MAX, -1));
    }
    #[inline(always)]
    fn suma(&mut self, y: usize, x: i32, v: f32) {
        self.a[y * (self.w + 2) + x as usize] += v;
    }
    pub fn linea(&mut self, p0: [f32; 2], p1: [f32; 2]) {
        let (ox, oy) = (self.ox as f32, self.oy as f32);
        let (p0, p1) = ([p0[0] - ox, p0[1] - oy], [p1[0] - ox, p1[1] - oy]);
        if !(p0[1] != p1[1]) || !(p0[0] + p1[0] + p0[1] + p1[1]).is_finite() {
            return;
        }
        let (dir, p0, p1) = if p0[1] < p1[1] { (1.0, p0, p1) } else { (-1.0, p1, p0) };
        if p1[1] <= 0.0 || p0[1] >= self.h as f32 {
            return;
        }
        let dxdy = (p1[0] - p0[0]) / (p1[1] - p0[1]);
        let w = self.w as f32;
        let mut x = p0[0];
        if p0[1] < 0.0 {
            x -= p0[1] * dxdy;
        }
        let ymax = (p1[1].techo() as usize).min(self.h);
        for y in (p0[1].max(0.0) as usize)..ymax {
            let dy = ((y + 1) as f32).min(p1[1]) - (y as f32).max(p0[1]);
            let xn = x + dxdy * dy;
            let d = dy * dir;
            let (x0, x1) = if x < xn { (x, xn) } else { (xn, x) };
            x = xn;
            if x0 >= w {
                continue; // a la derecha del todo: no deja nada dentro
            }
            let f = &mut self.filas[y];
            if x1 <= 0.0 {
                f.0 = 0;
                f.1 = f.1.max(0);
                self.suma(y, 0, d);
                continue;
            }
            if x0 < 0.0 || x1 > w {
                // se sale por un lado: se parte en trozos rectos y se recorta
                f.0 = f.0.min(x0.max(0.0) as i32);
                f.1 = f.1.max((x1.min(w).techo() as i32).min(self.w as i32));
                let l = (x1 - x0).max(1e-6);
                let mut resto = d;
                if x0 < 0.0 {
                    let q = d * (-x0 / l).min(1.0);
                    self.suma(y, 0, q);
                    resto -= q;
                }
                let (a, b) = (x0.max(0.0), x1.min(w));
                let dentro = d * ((b - a) / l);
                if x1 > w {
                    resto = dentro;
                }
                if b > a {
                    self.tira(y, a, b, resto);
                }
                continue;
            }
            f.0 = f.0.min(x0 as i32);
            f.1 = f.1.max((x1.suelo() as i32 + 1).min(self.w as i32));
            self.tira(y, x0, x1, d);
        }
    }
    fn tira(&mut self, y: usize, x0: f32, x1: f32, d: f32) {
        let (x0f, x1c) = (x0.suelo(), x1.techo());
        let (x0i, x1i) = (x0f as i32, x1c as i32);
        if x1i <= x0i + 1 {
            let xm = 0.5 * (x0 + x1) - x0f;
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
    }
    /// Pieza convexa, siempre con el mismo sentido: así las que se montan suman en vez de anularse.
    pub fn convexa(&mut self, p: &[[f32; 2]]) {
        let n = p.len();
        let a: f32 = (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum();
        for i in 0..n {
            let (u, v) = (p[i], p[(i + 1) % n]);
            if a >= 0.0 { self.linea(u, v) } else { self.linea(v, u) }
        }
    }
    pub fn relleno(&mut self, q: &[Quebrada]) {
        for l in q {
            for w in l.p.windows(2) {
                self.linea(w[0], w[1]);
            }
            if let (Some(a), Some(b)) = (l.p.last(), l.p.first()) {
                self.linea(*a, *b);
            }
        }
    }
    /// Recorre las filas con algo que pintar: `f(y, x0, coberturas)`. Deja el acumulador limpio.
    pub fn cierra(&mut self, par: bool, mut f: impl FnMut(i32, i32, &[u8])) {
        let mut cob = core::mem::take(&mut self.cob);
        for y in 0..self.h {
            let (x0, x1) = self.filas[y];
            if x1 < 0 || x0 > x1 {
                continue;
            }
            let base = y * (self.w + 2);
            let mut acc = 0.0f32;
            cob.clear();
            let (x0, x1) = (x0.max(0) as usize, (x1 as usize).min(self.w + 1));
            for x in x0..=x1 {
                let c = &mut self.a[base + x];
                acc += *c;
                *c = 0.0;
                let v = if par {
                    let t = acc.abs() * 0.5;
                    let t = (t - t.suelo()) * 2.0;
                    if t > 1.0 { 2.0 - t } else { t }
                } else {
                    acc.abs().min(1.0)
                };
                if x < self.w {
                    cob.push((v * 255.0 + 0.5) as u8);
                }
            }
            if x1 + 1 < self.w + 2 {
                self.a[base + x1 + 1] = 0.0;
            }
            // lo que queda abierto por la derecha llega hasta el borde
            let v = if par { let t = acc.abs() * 0.5; let t = (t - t.suelo()) * 2.0; if t > 1.0 { 2.0 - t } else { t } } else { acc.abs().min(1.0) };
            if v > 0.004 {
                cob.resize(self.w - x0.min(self.w), (v * 255.0 + 0.5) as u8);
            }
            if !cob.is_empty() {
                f(self.oy + y as i32, self.ox + x0 as i32, &cob);
            }
        }
        self.cob = cob;
    }
    /// Añade el trazo de unas líneas quebradas (ya en puntos de pantalla) con la pluma dada.
    pub fn trazo(&mut self, q: &[Quebrada], pl: &Pluma) {
        let r = pl.ancho * 0.5;
        if !(r > 0.0) {
            return;
        }
        for l in q {
            let mut p: Vec<[f32; 2]> = Vec::with_capacity(l.p.len() + 1);
            for v in &l.p {
                if p.last().is_none_or(|u| (u[0] - v[0]).abs() + (u[1] - v[1]).abs() > 0.01) {
                    p.push(*v);
                }
            }
            let mut cer = l.cerrada;
            if cer && p.len() > 1 {
                let (a, b) = (p[0], p[p.len() - 1]);
                if (a[0] - b[0]).abs() + (a[1] - b[1]).abs() <= 0.01 {
                    p.pop();
                }
            }
            if p.len() == 1 {
                match pl.punta {
                    Punta::Redonda => self.disco(p[0], r),
                    Punta::Cuadrada => self.convexa(&[[p[0][0] - r, p[0][1] - r], [p[0][0] + r, p[0][1] - r], [p[0][0] + r, p[0][1] + r], [p[0][0] - r, p[0][1] + r]]),
                    _ => {}
                }
                continue;
            }
            if p.len() < 3 {
                cer = false;
            }
            let s: f32 = pl.rayas.iter().sum();
            if s > 0.05 && pl.rayas.iter().all(|v| *v >= 0.0) {
                if cer {
                    p.push(p[0]);
                }
                for t in rayas(&p, &pl.rayas, pl.desfase) {
                    self.tubo(&t, false, r, pl);
                }
            } else {
                self.tubo(&p, cer, r, pl);
            }
        }
    }
    fn disco(&mut self, c: [f32; 2], r: f32) {
        let n = ((r * 6.0).raiz() as usize * 2 + 6).min(48);
        let v: Vec<[f32; 2]> = (0..n).map(|i| {
            let a = i as f32 / n as f32 * 2.0 * PI;
            [c[0] + r * coseno(a), c[1] + r * seno(a)]
        }).collect();
        self.convexa(&v);
    }
    fn tubo(&mut self, p: &[[f32; 2]], cer: bool, r: f32, pl: &Pluma) {
        let n = p.len();
        if n < 2 {
            return;
        }
        let ns = if cer { n } else { n - 1 };
        let dir: Vec<[f32; 2]> = (0..ns).map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let l = hipot(b[0] - a[0], b[1] - a[1]).max(1e-6);
            [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
        }).collect();
        for i in 0..ns {
            let (mut a, mut b, d) = (p[i], p[(i + 1) % n], dir[i]);
            if !cer && pl.punta == Punta::Cuadrada {
                if i == 0 {
                    a = [a[0] - d[0] * r, a[1] - d[1] * r];
                }
                if i == ns - 1 {
                    b = [b[0] + d[0] * r, b[1] + d[1] * r];
                }
            }
            let nn = [-d[1] * r, d[0] * r];
            self.convexa(&[[a[0] + nn[0], a[1] + nn[1]], [b[0] + nn[0], b[1] + nn[1]], [b[0] - nn[0], b[1] - nn[1]], [a[0] - nn[0], a[1] - nn[1]]]);
        }
        if !cer && pl.punta == Punta::Redonda && r > 0.4 {
            self.disco(p[0], r);
            self.disco(p[n - 1], r);
        }
        if r < 0.45 {
            return; // en líneas finas las juntas no se ven
        }
        for i in 0..n {
            if !cer && (i == 0 || i == n - 1) {
                continue;
            }
            let (d0, d1, c) = (dir[(i + ns - 1) % ns], dir[i % ns], p[i]);
            let cr = d0[0] * d1[1] - d0[1] * d1[0];
            let pe = d0[0] * d1[0] + d0[1] * d1[1];
            if cr.abs() < 0.02 && pe > 0.0 {
                continue;
            }
            let s = if cr > 0.0 { -1.0 } else { 1.0 };
            let a = [c[0] - d0[1] * r * s, c[1] + d0[0] * r * s];
            let b = [c[0] - d1[1] * r * s, c[1] + d1[0] * r * s];
            match pl.junta {
                Junta::Redonda => self.cuna(c, a, b, r),
                _ => {
                    // el pico mide r / cos(mitad del giro)
                    let k = ((1.0 + pe) * 0.5).max(0.0).raiz();
                    if pl.junta == Junta::Pico && k > 1e-3 && 1.0 / k <= pl.pico {
                        let m = [a[0] + b[0] - 2.0 * c[0], a[1] + b[1] - 2.0 * c[1]];
                        let l = hipot(m[0], m[1]).max(1e-6);
                        let q = [c[0] + m[0] / l * r / k, c[1] + m[1] / l * r / k];
                        self.convexa(&[c, a, q, b]);
                    } else {
                        self.convexa(&[c, a, b]);
                    }
                }
            }
        }
    }
    fn cuna(&mut self, c: [f32; 2], a: [f32; 2], b: [f32; 2], r: f32) {
        let a0 = atan2(a[1] - c[1], a[0] - c[0]);
        let mut d = atan2(b[1] - c[1], b[0] - c[0]) - a0;
        if d > PI {
            d -= 2.0 * PI;
        } else if d < -PI {
            d += 2.0 * PI;
        }
        let n = 1 + (d.abs() * r.raiz()) as usize;
        let mut v = vec![c, a];
        for i in 1..n {
            let t = a0 + d * i as f32 / n as f32;
            v.push([c[0] + r * coseno(t), c[1] + r * seno(t)]);
        }
        v.push(b);
        self.convexa(&v);
    }
}
fn rayas(p: &[[f32; 2]], pat: &[f32], desf: f32) -> Vec<Vec<[f32; 2]>> {
    let mut pat: Vec<f32> = pat.to_vec();
    if pat.len() % 2 == 1 {
        let c = pat.clone();
        pat.extend(c);
    }
    let s: f32 = pat.iter().sum();
    let mut d = desf - (desf / s).suelo() * s;
    let mut i = 0;
    while d >= pat[i] {
        d -= pat[i];
        i = (i + 1) % pat.len();
        if d <= 0.0 && pat[i] > 0.0 {
            break;
        }
    }
    let mut queda = pat[i] - d;
    let mut r: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut act: Vec<[f32; 2]> = if i % 2 == 0 { vec![p[0]] } else { Vec::new() };
    for w in p.windows(2) {
        let l = hipot(w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let mut x = 0.0;
        while l - x > queda && r.len() < 20000 {
            x += queda;
            let t = x / l;
            let q = [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
            if i % 2 == 0 {
                act.push(q);
                r.push(core::mem::take(&mut act));
            } else {
                act = vec![q];
            }
            i = (i + 1) % pat.len();
            queda = pat[i].max(0.001);
        }
        queda -= l - x;
        if i % 2 == 0 {
            act.push(w[1]);
        }
    }
    if act.len() > 1 {
        r.push(act);
    }
    r
}

/// Trazado de SVG (atributo d).
pub fn de_svg(d: &str) -> Camino {
    let b = d.as_bytes();
    let mut c = Camino::default();
    let (mut i, mut cmd) = (0usize, 0u8);
    let mut ctrl = [0.0f32; 2];
    let mut antes = 0u8;
    fn salta(b: &[u8], i: &mut usize) {
        while *i < b.len() && (b[*i].is_ascii_whitespace() || b[*i] == b',') {
            *i += 1;
        }
    }
    fn num(b: &[u8], i: &mut usize) -> Option<f32> {
        salta(b, i);
        let (v, n) = numero(&b[*i..])?;
        *i += n;
        Some(v)
    }
    fn bandera(b: &[u8], i: &mut usize) -> Option<bool> {
        salta(b, i);
        let v = *b.get(*i)?;
        *i += 1;
        Some(v == b'1')
    }
    let mut paso = || -> Option<()> {
        loop {
            salta(b, &mut i);
            let x = *b.get(i)?;
            if x.is_ascii_alphabetic() {
                cmd = x;
                i += 1;
            } else if cmd == 0 {
                return None;
            }
            let rel = cmd.is_ascii_lowercase();
            let [ox, oy] = if rel { c.fin } else { [0.0; 2] };
            let u = cmd.to_ascii_uppercase();
            match u {
                b'M' => {
                    let (x, y) = (num(b, &mut i)?, num(b, &mut i)?);
                    c.mueve(ox + x, oy + y);
                    cmd = if rel { b'l' } else { b'L' };
                }
                b'L' => {
                    let (x, y) = (num(b, &mut i)?, num(b, &mut i)?);
                    c.linea(ox + x, oy + y);
                }
                b'H' => {
                    let x = num(b, &mut i)?;
                    let y = c.fin[1];
                    c.linea(ox + x, y);
                }
                b'V' => {
                    let y = num(b, &mut i)?;
                    let x = c.fin[0];
                    c.linea(x, oy + y);
                }
                b'C' | b'S' => {
                    let p1 = if u == b'C' {
                        [ox + num(b, &mut i)?, oy + num(b, &mut i)?]
                    } else if matches!(antes, b'C' | b'S') {
                        [2.0 * c.fin[0] - ctrl[0], 2.0 * c.fin[1] - ctrl[1]]
                    } else {
                        c.fin
                    };
                    let p2 = [ox + num(b, &mut i)?, oy + num(b, &mut i)?];
                    let p = [ox + num(b, &mut i)?, oy + num(b, &mut i)?];
                    ctrl = p2;
                    c.cubica(p1[0], p1[1], p2[0], p2[1], p[0], p[1]);
                }
                b'Q' | b'T' => {
                    let p1 = if u == b'Q' {
                        [ox + num(b, &mut i)?, oy + num(b, &mut i)?]
                    } else if matches!(antes, b'Q' | b'T') {
                        [2.0 * c.fin[0] - ctrl[0], 2.0 * c.fin[1] - ctrl[1]]
                    } else {
                        c.fin
                    };
                    let p = [ox + num(b, &mut i)?, oy + num(b, &mut i)?];
                    ctrl = p1;
                    c.cuad(p1[0], p1[1], p[0], p[1]);
                }
                b'A' => {
                    let (rx, ry, g) = (num(b, &mut i)?, num(b, &mut i)?, num(b, &mut i)?);
                    let (gr, ba) = (bandera(b, &mut i)?, bandera(b, &mut i)?);
                    let p = [ox + num(b, &mut i)?, oy + num(b, &mut i)?];
                    arco_svg(&mut c, rx, ry, g * PI / 180.0, gr, ba, p);
                }
                b'Z' => {
                    c.cierra();
                    antes = b'Z';
                    // tras cerrar tiene que venir otra orden
                    salta(b, &mut i);
                    if !b.get(i)?.is_ascii_alphabetic() {
                        return None;
                    }
                    let f = c.fin;
                    if !matches!(b[i], b'M' | b'm' | b'Z' | b'z') {
                        c.mueve(f[0], f[1]);
                    }
                    continue;
                }
                _ => return None,
            }
            antes = u;
        }
    };
    paso();
    c
}
/// Arco de SVG: de extremos a centro.
fn arco_svg(c: &mut Camino, rx: f32, ry: f32, g: f32, grande: bool, barrido: bool, p: [f32; 2]) {
    let p0 = c.fin;
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 || p0 == p {
        return c.linea(p[0], p[1]);
    }
    let (co, se) = (coseno(g), seno(g));
    let (dx, dy) = ((p0[0] - p[0]) / 2.0, (p0[1] - p[1]) / 2.0);
    let (x1, y1) = (co * dx + se * dy, -se * dx + co * dy);
    let l = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if l > 1.0 {
        rx *= l.raiz();
        ry *= l.raiz();
    }
    let n = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let k = (n / (rx * rx * y1 * y1 + ry * ry * x1 * x1)).max(0.0).raiz() * if grande == barrido { -1.0 } else { 1.0 };
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (co * cx1 - se * cy1 + (p0[0] + p[0]) / 2.0, se * cx1 + co * cy1 + (p0[1] + p[1]) / 2.0);
    let a0 = atan2((y1 - cy1) / ry, (x1 - cx1) / rx);
    let a1 = atan2((-y1 - cy1) / ry, (-x1 - cx1) / rx);
    c.elipse(cx, cy, rx, ry, g, a0, a1, !barrido);
    if let Some(Tr::C(_, _, q)) = c.t.last_mut() {
        *q = p;
    }
    c.fin = p;
}
/// Lee un número como los de CSS y SVG al principio de `b`: su valor y lo que ocupa.
pub fn numero(b: &[u8]) -> Option<(f32, usize)> {
    let mut i = 0;
    let mut neg = false;
    if matches!(b.first(), Some(b'+' | b'-')) {
        neg = b[0] == b'-';
        i = 1;
    }
    let (mut v, mut n, mut e) = (0u64, 0, 0i32);
    while let Some(c) = b.get(i).filter(|c| c.is_ascii_digit()) {
        if v < 1 << 58 { v = v * 10 + (c - b'0') as u64 } else { e += 1 }
        i += 1;
        n += 1;
    }
    if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(|c| c.is_ascii_digit()) || n > 0 && b.get(i) == Some(&b'.') && !b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
        i += 1;
        while let Some(c) = b.get(i).filter(|c| c.is_ascii_digit()) {
            if v < 1 << 58 {
                v = v * 10 + (c - b'0') as u64;
                e -= 1;
            }
            i += 1;
            n += 1;
        }
    }
    if n == 0 {
        return None;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        let mut s = 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            if b[j] == b'-' {
                s = -1;
            }
            j += 1;
        }
        if b.get(j).is_some_and(|c| c.is_ascii_digit()) {
            let mut x = 0i32;
            while let Some(c) = b.get(j).filter(|c| c.is_ascii_digit()) {
                x = (x * 10 + (c - b'0') as i32).min(99);
                j += 1;
            }
            e += s * x;
            i = j;
        }
    }
    let mut f = v as f64;
    for _ in 0..e.unsigned_abs().min(80) {
        if e > 0 { f *= 10.0 } else { f /= 10.0 }
    }
    Some((if neg { -f } else { f } as f32, i))
}
