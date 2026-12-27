//! El pincel: pinta coberturas con color, degradado o imagen sobre un lienzo, con recortes, capas, sombras y desenfoques.
use crate::base::*;
use crate::camino::*;
use crate::fuentes::{Cara, Fuentes};
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

/// Puntos en 0xAARRGGBB premultiplicado; (ox, oy) es dónde cae su esquina.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lienzo {
    pub w: i32,
    pub h: i32,
    pub ox: i32,
    pub oy: i32,
    pub px: Vec<u32>,
}
impl Lienzo {
    pub fn nuevo(r: Ent4) -> Lienzo {
        let (w, h) = ((r.x1 - r.x0).max(0), (r.y1 - r.y0).max(0));
        Lienzo { w, h, ox: r.x0, oy: r.y0, px: vec![0; w as usize * h as usize] }
    }
    pub fn caja(&self) -> Ent4 { Ent4::n(self.ox, self.oy, self.ox + self.w, self.oy + self.h) }
    pub fn da(&self, x: i32, y: i32) -> u32 { if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.px[(y * self.w + x) as usize] } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Forma {
    /// De (x0, y0) a (x1, y1).
    Lineal([f32; 2], [f32; 2]),
    /// Centro y radios.
    Radial([f32; 2], [f32; 2]),
    /// Dos círculos, como en canvas.
    Circulos([f32; 2], f32, [f32; 2], f32),
    /// Centro y ángulo de salida.
    Conico([f32; 2], f32),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Grad {
    pub f: Forma,
    pub p: Vec<(f32, Color)>,
    pub repite: bool,
}
/// Con qué se pinta.
#[derive(Clone)]
pub enum Pintura {
    Color(Color),
    Grad(Rc<Grad>, Af),
    /// Imagen, dónde se pone (de puntos de la imagen a puntos de pantalla), si se suaviza y si se repite.
    Imagen(Rc<Lienzo>, Af, bool, bool),
}
enum Lista<'a> {
    Color(u32),
    Grad { t: Vec<u32>, i: Af, f: Forma, rep: bool },
    Imagen { l: &'a Lienzo, i: Af, suave: bool, rep: bool },
    Nada,
}
impl Pintura {
    fn lista(&self, op: f32) -> Lista<'_> {
        match self {
            Pintura::Color(c) => Lista::Color(premul(con_alfa(*c, op))),
            Pintura::Grad(g, m) => match m.inversa() {
                Some(i) => Lista::Grad { t: tabla(g, op), i, f: g.f, rep: g.repite },
                None => Lista::Nada,
            },
            Pintura::Imagen(l, m, suave, rep) => match m.inversa() {
                Some(i) if l.w > 0 && l.h > 0 => Lista::Imagen { l, i, suave: *suave, rep: *rep },
                _ => Lista::Nada,
            },
        }
    }
}
const N: usize = 1023;
fn tabla(g: &Grad, op: f32) -> Vec<u32> {
    let mut t = vec![0u32; N + 1];
    if g.p.is_empty() {
        return t;
    }
    let mut k = 0;
    for (i, c) in t.iter_mut().enumerate() {
        let x = i as f32 / N as f32;
        while k + 1 < g.p.len() && g.p[k + 1].0 <= x {
            k += 1;
        }
        let a = g.p[k];
        let col = if x <= a.0 || k + 1 >= g.p.len() {
            a.1
        } else {
            let b = g.p[k + 1];
            mezcla_color(a.1, b.1, if b.0 > a.0 { (x - a.0) / (b.0 - a.0) } else { 1.0 })
        };
        *c = premul(con_alfa(col, op));
    }
    t
}
/// Lo que ha salido al pedir una fila.
enum Fila {
    Igual(u32),
    Varia,
}
/// Raíz cuadrada rápida, sin divisiones ni ramas, para que el compilador haga varias a la vez.
#[inline(always)]
fn raiz_rapida(x: f32) -> f32 {
    let mut y = f32::from_bits(0x5f37_59dfu32.wrapping_sub(x.to_bits() >> 1));
    y *= 1.5 - 0.5 * x * y * y;
    y *= 1.5 - 0.5 * x * y * y;
    x * y
}
impl Lista<'_> {
    /// Los colores de una fila desde (x0, y).
    fn fila(&self, x0: i32, y: i32, s: &mut [u32]) -> Fila {
        let (fx, fy) = (x0 as f32 + 0.5, y as f32 + 0.5);
        match self {
            Lista::Color(c) => return Fila::Igual(*c),
            Lista::Nada => return Fila::Igual(0),
            Lista::Grad { t, i, f: Forma::Lineal(a, b), rep } => {
                let d = [b[0] - a[0], b[1] - a[1]];
                let q = d[0] * d[0] + d[1] * d[1];
                if q <= 0.0 {
                    return Fila::Igual(t[N]);
                }
                let [px, py] = i.punto(fx, fy);
                let v0 = ((px - a[0]) * d[0] + (py - a[1]) * d[1]) / q;
                let dv = (i.0[0] * d[0] + i.0[1] * d[1]) / q;
                let n = |v: f32| (if *rep { v - v.suelo() } else { v.clamp(0.0, 1.0) } * N as f32 + 0.5) as usize & N;
                if (dv * s.len() as f32).abs() * (N as f32) < 0.5 || !*rep && (v0 >= 1.0 && dv >= 0.0 || v0 <= 0.0 && dv <= 0.0) {
                    return Fila::Igual(t[n(v0)]);
                }
                if *rep {
                    s.iter_mut().enumerate().for_each(|(k, o)| *o = t[n(v0 + dv * k as f32)]);
                } else {
                    // en coma fija: de 0 a N con 16 bits de decimales
                    let (mut v, dv) = ((v0 as f64 * N as f64 * 65536.0) as i64 + 32768, (dv as f64 * N as f64 * 65536.0) as i64);
                    for o in s.iter_mut() {
                        *o = t[(v >> 16).clamp(0, N as i64) as usize & N];
                        v = v.wrapping_add(dv);
                    }
                }
            }
            Lista::Grad { t, i, f: Forma::Radial(c, r), rep: false } => {
                let [px, py] = i.punto(fx, fy);
                let (rx, ry) = (1.0 / r[0].max(1e-4), 1.0 / r[1].max(1e-4));
                let (qx, qy, dx, dy) = ((px - c[0]) * rx, (py - c[1]) * ry, i.0[0] * rx, i.0[1] * ry);
                if dy == 0.0 && qy.abs() >= 1.0 {
                    return Fila::Igual(t[N]);
                }
                // de 16 en 16: primero las distancias (varias a la vez) y luego los colores
                let mut k0 = 0u32;
                for o in s.chunks_mut(16) {
                    let mut ix = [0u32; 16];
                    for (k, q) in ix.iter_mut().enumerate() {
                        let k = (k0 + k as u32) as f32;
                        let (x, y) = (qx + dx * k, qy + dy * k);
                        *q = (raiz_rapida((x * x + y * y).clamp(1e-12, 1.0)) * N as f32 + 0.5) as u32;
                    }
                    o.iter_mut().zip(ix).for_each(|(o, q)| *o = t[q as usize & N]);
                    k0 += 16;
                }
            }
            Lista::Imagen { l, i, rep, .. } if i.0[1] == 0.0 && i.0[2] == 0.0 && (i.0[0] - 1.0).abs() < 1e-5 && {
                let [px, py] = i.punto(fx, fy);
                (px - 0.5 - (px - 0.5).redondo()).abs() < 0.01 && (py - 0.5 - (py - 0.5).redondo()).abs() < 0.01
            } => {
                // sin escalar y en puntos justos: se copia
                let [px, py] = i.punto(fx, fy);
                let (x, y) = ((px - 0.5).redondo() as i32, (py - 0.5).redondo() as i32);
                let y = if *rep { y.rem_euclid(l.h) } else { y.clamp(0, l.h - 1) };
                let f = &l.px[(y * l.w) as usize..((y + 1) * l.w) as usize];
                if x >= 0 && x as usize + s.len() <= f.len() {
                    s.copy_from_slice(&f[x as usize..x as usize + s.len()]);
                } else if *rep {
                    let mut x = x.rem_euclid(l.w) as usize;
                    let mut s = s;
                    while !s.is_empty() {
                        let n = s.len().min(f.len() - x);
                        let (o, q) = s.split_at_mut(n);
                        o.copy_from_slice(&f[x..x + n]);
                        (s, x) = (q, 0);
                    }
                } else {
                    s.iter_mut().enumerate().for_each(|(k, o)| *o = f[(x + k as i32).clamp(0, l.w - 1) as usize]);
                }
            }
            Lista::Imagen { l, i, suave: true, rep } if i.0[1] == 0.0 && i.0[2] == 0.0 => {
                // escalada pero recta: las dos filas de la imagen son las mismas para todos
                let [px, py] = i.punto(fx, fy);
                let (qx, qy) = (px - 0.5, if *rep { py - 0.5 } else { (py - 0.5).clamp(0.0, (l.h - 1) as f32) });
                let y0 = qy.suelo() as i32;
                let v = ((qy - y0 as f32) * 256.0) as u32;
                let fil = |y: i32| { let y = if *rep { y.rem_euclid(l.h) } else { y.min(l.h - 1) }; &l.px[(y * l.w) as usize..((y + 1) * l.w) as usize] };
                let (f0, f1) = (fil(y0), fil(y0 + 1));
                let (mut x, dx, m) = ((qx as f64 * 65536.0) as i64, (i.0[0] as f64 * 65536.0) as i64, ((l.w - 1) as i64) << 16);
                let vuelta = (l.w as i64) << 16;
                if *rep {
                    x = x.rem_euclid(vuelta);
                }
                for o in s.iter_mut() {
                    let q = if *rep { x } else { x.clamp(0, m) };
                    let (a, u) = ((q >> 16) as usize, (q >> 8 & 255) as u32);
                    let b = if a + 1 < f0.len() { a + 1 } else if *rep { 0 } else { a };
                    let (g, h) = (atenua(f0[a], 256 - u) + atenua(f0[b], u), atenua(f1[a], 256 - u) + atenua(f1[b], u));
                    *o = atenua(g, 256 - v) + atenua(h, v);
                    x = x.wrapping_add(dx);
                    if *rep && !(0..vuelta).contains(&x) {
                        x = x.rem_euclid(vuelta);
                    }
                }
            }
            _ => s.iter_mut().enumerate().for_each(|(k, o)| *o = self.da(x0 + k as i32, y)),
        }
        Fila::Varia
    }
    #[inline]
    fn da(&self, x: i32, y: i32) -> u32 {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        match self {
            Lista::Color(c) => *c,
            Lista::Nada => 0,
            Lista::Grad { t, i, f, rep } => {
                let [px, py] = i.punto(fx, fy);
                let mut v = match f {
                    Forma::Lineal(a, b) => {
                        let d = [b[0] - a[0], b[1] - a[1]];
                        let q = d[0] * d[0] + d[1] * d[1];
                        if q <= 0.0 { 1.0 } else { ((px - a[0]) * d[0] + (py - a[1]) * d[1]) / q }
                    }
                    Forma::Radial(c, r) => hipot((px - c[0]) / r[0].max(1e-4), (py - c[1]) / r[1].max(1e-4)),
                    Forma::Circulos(c0, r0, c1, r1) => {
                        let (dx, dy, dr) = (c1[0] - c0[0], c1[1] - c0[1], r1 - r0);
                        let (qx, qy) = (px - c0[0], py - c0[1]);
                        let a = dx * dx + dy * dy - dr * dr;
                        let b = qx * dx + qy * dy + r0 * dr;
                        let c = qx * qx + qy * qy - r0 * r0;
                        if a.abs() < 1e-6 {
                            if b.abs() < 1e-6 { return 0 } else { c / (2.0 * b) }
                        } else {
                            let d = b * b - a * c;
                            if d < 0.0 {
                                return 0;
                            }
                            let (s, u) = ((b + d.raiz()) / a, (b - d.raiz()) / a);
                            let (g, m) = (s.max(u), s.min(u));
                            if r0 + g * dr >= 0.0 { g } else if r0 + m * dr >= 0.0 { m } else { return 0 }
                        }
                    }
                    Forma::Conico(c, a) => {
                        let v = (atan2(px - c[0], -(py - c[1])) - a) / (2.0 * PI);
                        v - v.suelo()
                    }
                };
                if *rep {
                    v -= v.suelo();
                }
                t[(v.clamp(0.0, 1.0) * N as f32 + 0.5) as usize & N]
            }
            Lista::Imagen { l, i, suave, rep } => {
                let [px, py] = i.punto(fx, fy);
                let lee = |mut x: i32, mut y: i32| {
                    if *rep {
                        x = x.rem_euclid(l.w);
                        y = y.rem_euclid(l.h);
                    } else {
                        x = x.clamp(0, l.w - 1);
                        y = y.clamp(0, l.h - 1);
                    }
                    l.px[(y * l.w + x) as usize]
                };
                if !*suave {
                    return lee(px.suelo() as i32, py.suelo() as i32);
                }
                let (qx, qy) = (px - 0.5, py - 0.5);
                let (x0, y0) = (qx.suelo(), qy.suelo());
                let (u, v) = (((qx - x0) * 256.0) as u32, ((qy - y0) * 256.0) as u32);
                let (x0, y0) = (x0 as i32, y0 as i32);
                if u | v == 0 {
                    return lee(x0, y0);
                }
                let a = atenua(lee(x0, y0), 256 - u) + atenua(lee(x0 + 1, y0), u);
                let b = atenua(lee(x0, y0 + 1), 256 - u) + atenua(lee(x0 + 1, y0 + 1), u);
                atenua(a, 256 - v) + atenua(b, v)
            }
        }
    }
}

/// Cómo se junta lo pintado con lo que había (globalCompositeOperation y mix-blend-mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Modo {
    #[default]
    Encima,
    Dentro,
    Fuera,
    Sobre,
    Debajo,
    DestDentro,
    DestFuera,
    DestSobre,
    Suma,
    Copia,
    Xor,
    Multiplica,
    Trama,
    Superpone,
    Oscurece,
    Aclara,
    Diferencia,
    Exclusion,
    LuzFuerte,
    LuzSuave,
    Sobreexpone,
    Subexpone,
}
impl Modo {
    pub fn de(s: &str) -> Modo {
        match s {
            "source-in" => Modo::Dentro,
            "source-out" => Modo::Fuera,
            "source-atop" => Modo::Sobre,
            "destination-over" => Modo::Debajo,
            "destination-in" => Modo::DestDentro,
            "destination-out" => Modo::DestFuera,
            "destination-atop" => Modo::DestSobre,
            "lighter" | "plus-lighter" => Modo::Suma,
            "copy" => Modo::Copia,
            "xor" => Modo::Xor,
            "multiply" => Modo::Multiplica,
            "screen" => Modo::Trama,
            "overlay" => Modo::Superpone,
            "darken" => Modo::Oscurece,
            "lighten" => Modo::Aclara,
            "difference" => Modo::Diferencia,
            "exclusion" => Modo::Exclusion,
            "hard-light" => Modo::LuzFuerte,
            "soft-light" => Modo::LuzSuave,
            "color-dodge" => Modo::Sobreexpone,
            "color-burn" => Modo::Subexpone,
            _ => Modo::Encima,
        }
    }
    pub fn nombre(self) -> &'static str {
        match self {
            Modo::Encima => "source-over",
            Modo::Dentro => "source-in",
            Modo::Fuera => "source-out",
            Modo::Sobre => "source-atop",
            Modo::Debajo => "destination-over",
            Modo::DestDentro => "destination-in",
            Modo::DestFuera => "destination-out",
            Modo::DestSobre => "destination-atop",
            Modo::Suma => "lighter",
            Modo::Copia => "copy",
            Modo::Xor => "xor",
            Modo::Multiplica => "multiply",
            Modo::Trama => "screen",
            Modo::Superpone => "overlay",
            Modo::Oscurece => "darken",
            Modo::Aclara => "lighten",
            Modo::Diferencia => "difference",
            Modo::Exclusion => "exclusion",
            Modo::LuzFuerte => "hard-light",
            Modo::LuzSuave => "soft-light",
            Modo::Sobreexpone => "color-dodge",
            Modo::Subexpone => "color-burn",
        }
    }
    /// Los que también borran donde no se pinta.
    pub fn todo(self) -> bool { matches!(self, Modo::Dentro | Modo::Fuera | Modo::DestDentro | Modo::DestSobre | Modo::Copia) }
}
fn compone(d: u32, s: u32, m: Modo) -> u32 {
    let (sa, da) = (s >> 24, d >> 24);
    let e = |a: u32| a + (a >> 7);
    let porter = |fa: u32, fb: u32| {
        let (x, y) = (atenua(s, e(fa)), atenua(d, e(fb)));
        let f = |k: u32| ((x >> k & 255) + (y >> k & 255)).min(255) << k;
        f(24) | f(16) | f(8) | f(0)
    };
    match m {
        Modo::Encima => encima(d, s),
        Modo::Dentro => porter(da, 0),
        Modo::Fuera => porter(255 - da, 0),
        Modo::Sobre => porter(da, 255 - sa),
        Modo::Debajo => porter(255 - da, 255),
        Modo::DestDentro => porter(0, sa),
        Modo::DestFuera => porter(0, 255 - sa),
        Modo::DestSobre => porter(255 - da, sa),
        Modo::Suma => porter(255, 255),
        Modo::Copia => s,
        Modo::Xor => porter(255 - da, 255 - sa),
        _ => {
            if sa == 0 {
                return d;
            }
            let (us, ud) = (despremul(s), despremul(d));
            let mut r = (sa + da - (sa * da + 127) / 255) << 24;
            for k in [16, 8, 0] {
                let (cs, cb) = ((us >> k & 255) as f32 / 255.0, (ud >> k & 255) as f32 / 255.0);
                let dura = |s: f32, b: f32| if s <= 0.5 { 2.0 * s * b } else { 1.0 - 2.0 * (1.0 - s) * (1.0 - b) };
                let b = match m {
                    Modo::Multiplica => cs * cb,
                    Modo::Trama => cs + cb - cs * cb,
                    Modo::Superpone => dura(cb, cs),
                    Modo::Oscurece => cs.min(cb),
                    Modo::Aclara => cs.max(cb),
                    Modo::Diferencia => (cs - cb).abs(),
                    Modo::Exclusion => cs + cb - 2.0 * cs * cb,
                    Modo::LuzFuerte => dura(cs, cb),
                    Modo::LuzSuave => (1.0 - 2.0 * cs) * cb * cb + 2.0 * cs * cb,
                    Modo::Sobreexpone => if cb <= 0.0 { 0.0 } else if cs >= 1.0 { 1.0 } else { (cb / (1.0 - cs)).min(1.0) },
                    _ => if cb >= 1.0 { 1.0 } else if cs <= 0.0 { 0.0 } else { 1.0 - ((1.0 - cb) / cs).min(1.0) },
                };
                let (a, z) = (sa as f32 / 255.0, da as f32 / 255.0);
                let v = a * (1.0 - z) * cs + a * z * b + (1.0 - a) * z * cb;
                r |= ((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32) << k;
            }
            r
        }
    }
}

/// `atenua` y `encima` escritas para el compilador: sin comprobaciones que estorben al hacer varios puntos a la vez.
#[inline(always)]
fn por(c: u32, a: u32) -> u32 { ((c & 0xff_00ff).wrapping_mul(a) >> 8 & 0xff_00ff) | ((c >> 8 & 0xff_00ff).wrapping_mul(a) & 0xff00_ff00) }
#[inline(always)]
fn sobre(d: u32, s: u32) -> u32 { s.wrapping_add(por(d, 256u32.wrapping_sub(s >> 24).wrapping_sub(s >> 31))) }
#[derive(Clone, Copy)]
enum Colores<'a> {
    Uno(u32),
    Fila(&'a [u32]),
}
/// Recorte: solo se pinta dentro (o fuera, si `al_reves`).
#[derive(Clone)]
pub enum Recorte {
    Redondo { r: Caj, rad: [f32; 4], al_reves: bool },
    Mascara { r: Ent4, a: Rc<Vec<u8>> },
}
impl Recorte {
    fn aplica(&self, y: i32, x0: i32, c: &mut [u8]) {
        match self {
            Recorte::Redondo { r, rad, al_reves } => {
                let fy = y as f32 + 0.5;
                let dentro_y = (fy + 0.5 - r.y).min(r.y + r.h - fy + 0.5).clamp(0.0, 1.0);
                // de dónde a dónde está seguro dentro, sin mirar punto a punto
                // cuánto se mete la curva de una esquina a esta altura: lo más (para lo seguro dentro) y lo menos (para lo seguro fuera)
                let mete = |rad: f32, d: f32| if d >= rad { 0.0 } else { rad - (rad * rad - (rad - d.max(0.0)) * (rad - d.max(0.0))).raiz() };
                let (arr, aba) = (fy - r.y, r.y + r.h - fy);
                let lado = |s: usize, i: usize, q: f32| mete(rad[s], arr + q).max(mete(rad[i], aba + q));
                let (a, b) = ((r.x + lado(0, 3, -0.6)).techo() as i32 + 1, (r.x + r.w - lado(1, 2, -0.6)).suelo() as i32 - 1);
                let n = c.len() as i32;
                if dentro_y <= 0.0 {
                    if !*al_reves {
                        c.fill(0);
                    }
                    return;
                }
                // tres partes: el borde de la izquierda, el centro y el borde de la derecha; más allá de los bordes no hay nada
                let (ea, eb) = (((r.x + lado(0, 3, 0.6)).suelo() as i32 - 1 - x0).clamp(0, n), ((r.x + r.w - lado(1, 2, 0.6)).techo() as i32 + 1 - x0).clamp(0, n));
                let (ca, cb) = ((a - x0).clamp(ea, eb), (b.max(a) - x0).clamp(ea, eb));
                let mut borde = |de: i32, a: i32| {
                    for i in de..a {
                        let v = &mut c[i as usize];
                        if *v != 0 {
                            let k = cubre(r, rad, (x0 + i) as f32 + 0.5, fy);
                            *v = (*v as f32 * if *al_reves { 1.0 - k } else { k } + 0.5) as u8;
                        }
                    }
                };
                borde(ea, ca);
                borde(cb, eb);
                if *al_reves {
                    if dentro_y >= 1.0 {
                        c[ca as usize..cb as usize].fill(0);
                    } else {
                        c[ca as usize..cb as usize].iter_mut().for_each(|v| *v = (*v as f32 * (1.0 - dentro_y) + 0.5) as u8);
                    }
                } else {
                    c[..ea as usize].fill(0);
                    c[eb as usize..].fill(0);
                    if dentro_y < 1.0 {
                        c[ca as usize..cb as usize].iter_mut().for_each(|v| *v = (*v as f32 * dentro_y + 0.5) as u8);
                    }
                }
            }
            Recorte::Mascara { r, a } => {
                let (w, n) = (r.x1 - r.x0, c.len() as i32);
                let (i, j) = ((r.x0 - x0).clamp(0, n), (r.x1 - x0).clamp(0, n));
                if y < r.y0 || y >= r.y1 || i >= j {
                    c.fill(0);
                    return;
                }
                c[..i as usize].fill(0);
                c[j as usize..].fill(0);
                let o = ((y - r.y0) * w + x0 + i - r.x0) as usize;
                for (v, m) in c[i as usize..j as usize].iter_mut().zip(&a[o..o + (j - i) as usize]) {
                    let q = *v as u32 * *m as u32 + 128;
                    *v = (q + (q >> 8) >> 8) as u8;
                }
            }
        }
    }
}
/// Cuánto cubre un rectángulo redondeado el punto cuyo centro es (x, y).
fn cubre(r: &Caj, rad: &[f32; 4], x: f32, y: f32) -> f32 {
    let (izq, arr) = (x - r.x, y - r.y);
    let (der, aba) = (r.w - izq, r.h - arr);
    let borde = (izq + 0.5).min(der + 0.5).min(1.0).max(0.0) * (arr + 0.5).min(aba + 0.5).min(1.0).max(0.0);
    let q = if arr < rad[0] && izq < rad[0] {
        (rad[0], rad[0] - izq, rad[0] - arr)
    } else if arr < rad[1] && der < rad[1] {
        (rad[1], rad[1] - der, rad[1] - arr)
    } else if aba < rad[2] && der < rad[2] {
        (rad[2], rad[2] - der, rad[2] - aba)
    } else if aba < rad[3] && izq < rad[3] {
        (rad[3], rad[3] - izq, rad[3] - aba)
    } else {
        return borde;
    };
    (q.0 - hipot(q.1, q.2) + 0.5).clamp(0.0, 1.0)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filtro {
    Desenfoca(f32),
    /// Matriz de color 3 × 4 (r, g, b y constante), en partes de 1.
    Matriz([f32; 12]),
    Opacidad(f32),
    Sombra(f32, f32, f32, Color),
}

#[derive(Default)]
pub struct Pincel {
    pub tramo: Tramo,
    capas: Vec<Lienzo>,
    pub lim: Ent4,
    formas: Vec<Recorte>,
    pila: Vec<(Ent4, usize)>,
    guardadas: Vec<Vec<Recorte>>,
    tmp: Vec<u8>,
    fila: Vec<u32>,
    sombras: BTreeMap<[u32; 7], Rc<(i32, i32, Vec<u8>)>>,
    pub modo: Modo,
    pub op: f32,
}
impl Pincel {
    /// Empieza a pintar en `l`, solo dentro de `r`.
    pub fn empieza(&mut self, l: Lienzo, r: Ent4) {
        self.capas.clear();
        self.formas.clear();
        self.pila.clear();
        self.guardadas.clear();
        self.lim = r.corta(&l.caja());
        self.capas.push(l);
        self.modo = Modo::Encima;
        self.op = 1.0;
    }
    pub fn acaba(&mut self) -> Lienzo {
        while self.capas.len() > 1 {
            self.saca_capa(1.0, &[], Modo::Encima);
        }
        self.capas.pop().unwrap_or_default()
    }
    pub fn recorta(&mut self, r: Caj, rad: [f32; 4]) {
        self.pila.push((self.lim, self.formas.len()));
        self.lim = self.lim.corta(&r.entera());
        let recto = rad.iter().all(|v| *v <= 0.0);
        let justo = |v: f32| (v - v.redondo()).abs() < 0.02;
        if !recto || !(justo(r.x) && justo(r.y) && justo(r.x + r.w) && justo(r.y + r.h)) {
            self.formas.push(Recorte::Redondo { r, rad: ajusta_radios(r, rad), al_reves: false });
        }
    }
    pub fn recorta_fuera(&mut self, r: Caj, rad: [f32; 4]) {
        self.pila.push((self.lim, self.formas.len()));
        self.formas.push(Recorte::Redondo { r, rad: ajusta_radios(r, rad), al_reves: true });
    }
    pub fn recorta_camino(&mut self, q: &[Quebrada], par: bool) {
        self.pila.push((self.lim, self.formas.len()));
        let m = self.mascara(q, par);
        if let Recorte::Mascara { r, .. } = &m {
            self.lim = self.lim.corta(r);
        }
        self.formas.push(m);
    }
    /// Pone un recorte ya hecho (los guarda el canvas entre dibujos).
    pub fn recorta_con(&mut self, m: &Recorte) {
        self.pila.push((self.lim, self.formas.len()));
        if let Recorte::Mascara { r, .. } = m {
            self.lim = self.lim.corta(r);
        }
        self.formas.push(m.clone());
    }
    pub fn mascara(&mut self, q: &[Quebrada], par: bool) -> Recorte {
        let r = caja_de(q).corta(&self.lim);
        let r = if r.vacia() { Ent4::n(self.lim.x0, self.lim.y0, self.lim.x0, self.lim.y0) } else { r };
        let w = (r.x1 - r.x0) as usize;
        let mut a = vec![0u8; w * (r.y1 - r.y0) as usize];
        self.tramo.abre(r);
        self.tramo.relleno(q);
        self.tramo.cierra(par, |y, x, c| {
            let o = (y - r.y0) as usize * w + (x - r.x0) as usize;
            a[o..o + c.len()].copy_from_slice(c);
        });
        Recorte::Mascara { r, a: Rc::new(a) }
    }
    pub fn suelta(&mut self) {
        if let Some((l, n)) = self.pila.pop() {
            self.lim = l;
            self.formas.truncate(n);
        }
    }
    /// Una capa aparte (opacidad de grupo, filtros...) que ocupa `r`.
    pub fn capa(&mut self, r: Ent4) {
        let r = r.corta(&self.lim);
        self.pila.push((self.lim, self.formas.len()));
        self.capas.push(Lienzo::nuevo(if r.vacia() { Ent4::n(0, 0, 0, 0) } else { r }));
        self.pila.push((self.lim, self.formas.len()));
        self.lim = r;
        // los recortes de fuera se aplican al juntar la capa, no dentro
        let f = core::mem::take(&mut self.formas);
        self.guardadas.push(f);
    }
    pub fn saca_capa(&mut self, op: f32, filtros: &[Filtro], modo: Modo) {
        if self.capas.len() < 2 {
            return;
        }
        let Some(mut l) = self.capas.pop() else { return };
        self.formas = self.guardadas.pop().unwrap_or_default();
        self.pila.pop();
        self.suelta();
        let mut op = op;
        for f in filtros {
            match f {
                Filtro::Opacidad(o) => op *= o,
                Filtro::Sombra(dx, dy, b, c) => {
                    let mut s = l.clone();
                    let p = premul(*c);
                    s.px.iter_mut().for_each(|v| *v = atenua(p, (*v >> 24) + (*v >> 31)));
                    desenfoca(&mut s, *b);
                    s.ox += *dx as i32;
                    s.oy += *dy as i32;
                    let (w, h) = (l.w, l.h);
                    for y in 0..h {
                        for x in 0..w {
                            let q = &mut l.px[(y * w + x) as usize];
                            let d = s.da(x - *dx as i32, y - *dy as i32);
                            *q = encima(d, *q);
                        }
                    }
                }
                _ => filtra(&mut l, f),
            }
        }
        self.pon_lienzo(&l, op, modo);
    }
    /// Pone un lienzo donde le toca, con los recortes de ahora.
    pub fn pon_lienzo(&mut self, l: &Lienzo, op: f32, modo: Modo) {
        let r = l.caja().corta(&self.lim);
        if r.vacia() {
            return;
        }
        let (om, oo) = (self.modo, self.op);
        self.modo = modo;
        self.op = op;
        let lleno = vec![255u8; (r.x1 - r.x0) as usize];
        for y in r.y0..r.y1 {
            self.tira(y, r.x0, &lleno, |x, n| {
                let o = ((y - l.oy) * l.w + x - l.ox) as usize;
                Colores::Fila(&l.px[o..o + n])
            });
        }
        self.modo = om;
        self.op = oo;
    }
    /// Lo que se ve detrás de un cristal: filtra lo ya pintado dentro de la caja.
    pub fn cristal(&mut self, r: Caj, rad: [f32; 4], filtros: &[Filtro]) {
        let e = r.entera().corta(&self.lim);
        let Some(c) = self.capas.last() else { return };
        let e = e.corta(&c.caja());
        if e.vacia() {
            return;
        }
        let mut l = Lienzo::nuevo(e);
        for y in e.y0..e.y1 {
            let o = ((y - c.oy) * c.w + e.x0 - c.ox) as usize;
            let d = ((y - e.y0) * l.w) as usize;
            l.px[d..d + l.w as usize].copy_from_slice(&c.px[o..o + l.w as usize]);
        }
        filtros.iter().for_each(|f| filtra(&mut l, f));
        self.recorta(r, rad);
        self.pon_lienzo(&l, 1.0, Modo::Encima);
        self.suelta();
    }
    /// Una fila de cobertura `cob` desde x0, con los colores de `l`.
    fn tiras(&mut self, y: i32, x0: i32, cob: &[u8], l: &Lista) {
        let mut fila = core::mem::take(&mut self.fila);
        self.tira(y, x0, cob, |x, n| {
            if fila.len() < n {
                fila.resize(n, 0);
            }
            match l.fila(x, y, &mut fila[..n]) {
                Fila::Igual(c) => Colores::Uno(c),
                Fila::Varia => Colores::Fila(&fila[..n]),
            }
        });
        self.fila = fila;
    }
    /// Lo mismo, con los colores que diga `f` para el trozo que de verdad se ve (desde dónde y cuántos).
    fn tira<'a>(&mut self, y: i32, x0: i32, cob: &[u8], f: impl FnOnce(i32, usize) -> Colores<'a>) {
        let (a, b) = (x0.max(self.lim.x0), (x0 + cob.len() as i32).min(self.lim.x1));
        if y < self.lim.y0 || y >= self.lim.y1 || a >= b {
            return;
        }
        let mut cob = &cob[(a - x0) as usize..(b - x0) as usize];
        let mut tmp = core::mem::take(&mut self.tmp);
        if !self.formas.is_empty() {
            tmp.clear();
            tmp.extend_from_slice(cob);
            for r in &self.formas {
                r.aplica(y, a, &mut tmp);
            }
            cob = &tmp;
        }
        if let Some(i) = cob.iter().position(|v| *v != 0) && let Some(c) = self.capas.last_mut() {
            let j = cob.iter().rposition(|v| *v != 0).unwrap_or(i) + 1;
            let (cob, a) = (&cob[i..j], a + i as i32);
            let op = (self.op.clamp(0.0, 1.0) * 256.0) as u32;
            let lleno = op == 256 && cob.iter().fold(255, |a, v| a & *v) == 255;
            let o = ((y - c.oy) * c.w + a - c.ox) as usize;
            let d = &mut c.px[o..o + cob.len()];
            // sin ramas por punto, para que se hagan varios a la vez
            let k = |v: u8| ((v as u32 + (v as u32 >> 7)) * op) >> 8;
            match (f(a, cob.len()), self.modo) {
                (Colores::Uno(0), Modo::Encima) => {}
                (Colores::Uno(s), Modo::Encima) if lleno && s >> 24 == 255 => d.fill(s),
                (Colores::Uno(s), Modo::Encima) if lleno => {
                    let i = 256 - (s >> 24) - (s >> 31);
                    d.iter_mut().for_each(|p| *p = s.wrapping_add(por(*p, i)));
                }
                (Colores::Uno(s), Modo::Encima) => d.iter_mut().zip(cob).for_each(|(p, v)| *p = sobre(*p, por(s, k(*v)))),
                (Colores::Fila(s), Modo::Encima) if lleno => d.iter_mut().zip(s).for_each(|(p, s)| *p = sobre(*p, *s)),
                (Colores::Fila(s), Modo::Encima) => d.iter_mut().zip(s).zip(cob).for_each(|((p, s), v)| *p = sobre(*p, por(*s, k(*v)))),
                (s, modo) => {
                    for (i, (p, v)) in d.iter_mut().zip(cob).enumerate() {
                        if *v == 0 {
                            continue;
                        }
                        let s = atenua(match s { Colores::Uno(c) => c, Colores::Fila(f) => f[i] }, op);
                        let r = compone(*p, s, modo);
                        let k = *v as u32 + (*v as u32 >> 7);
                        *p = if k >= 256 { r } else { atenua(r, k) + atenua(*p, 256 - k) };
                    }
                }
            }
        }
        self.tmp = tmp;
    }
    fn visible(&self, p: &Pintura) -> bool { !matches!(p, Pintura::Color(c) if c >> 24 == 0) || self.modo != Modo::Encima }
    pub fn rect(&mut self, r: Caj, p: &Pintura) {
        if !(r.w > 0.0 && r.h > 0.0) || !self.visible(p) {
            return;
        }
        let e = r.entera().corta(&self.lim);
        if e.vacia() {
            return;
        }
        let l = p.lista(1.0);
        let borde = |a: f32, b: f32, v: i32| ((v as f32 + 1.0).min(b) - (v as f32).max(a)).clamp(0.0, 1.0);
        // lo más corriente: color liso, sin recortes y en puntos justos
        if let Lista::Color(c) = l && self.formas.is_empty() && self.modo == Modo::Encima && self.op >= 1.0 && c >> 24 == 255 {
            let justo = |v: f32| (v - v.redondo()).abs() < 0.002;
            if justo(r.x) && justo(r.y) && justo(r.x + r.w) && justo(r.y + r.h) {
                if let Some(d) = self.capas.last_mut() {
                    for y in e.y0..e.y1 {
                        let o = ((y - d.oy) * d.w - d.ox) as isize;
                        d.px[(o + e.x0 as isize) as usize..(o + e.x1 as isize) as usize].fill(c);
                    }
                }
                return;
            }
        }
        let fila: Vec<f32> = (e.x0..e.x1).map(|x| borde(r.x, r.x + r.w, x)).collect();
        let mut cob: Vec<u8> = Vec::with_capacity(fila.len());
        let mut antes = -1.0;
        for y in e.y0..e.y1 {
            let v = borde(r.y, r.y + r.h, y);
            if v != antes {
                cob.clear();
                cob.extend(fila.iter().map(|f| (f * v * 255.0 + 0.5) as u8));
                antes = v;
            }
            self.tiras(y, e.x0, &cob, &l);
        }
    }
    pub fn redondo(&mut self, r: Caj, rad: [f32; 4], p: &Pintura) {
        if rad.iter().all(|v| *v <= 0.0) {
            return self.rect(r, p);
        }
        self.recorta(r, rad);
        let e = r.entera();
        // el borde ya lo suaviza el recorte
        self.rect(Caj::n(e.x0 as f32, e.y0 as f32, (e.x1 - e.x0) as f32, (e.y1 - e.y0) as f32), p);
        self.suelta();
    }
    pub fn relleno(&mut self, q: &[Quebrada], par: bool, p: &Pintura) {
        if !self.visible(p) {
            return;
        }
        let r = caja_de(q).crece(1).corta(&self.lim);
        if r.vacia() {
            return;
        }
        let mut t = core::mem::take(&mut self.tramo);
        t.abre(r);
        t.relleno(q);
        let l = p.lista(1.0);
        t.cierra(par, |y, x, c| self.tiras(y, x, c, &l));
        self.tramo = t;
    }
    pub fn trazo(&mut self, q: &[Quebrada], pl: &Pluma, p: &Pintura) {
        if !self.visible(p) || !(pl.ancho > 0.0) {
            return;
        }
        let m = pl.ancho * if pl.junta == Junta::Pico { pl.pico.min(6.0) } else { 1.0 };
        let r = caja_de(q).crece(m as i32 + 2).corta(&self.lim);
        if r.vacia() {
            return;
        }
        // las líneas de menos de un punto se pintan de un punto y más claras
        let (pl2, k) = if pl.ancho < 1.0 { (Pluma { ancho: 1.0, ..pl.clone() }, pl.ancho.max(0.15)) } else { (pl.clone(), 1.0) };
        let mut t = core::mem::take(&mut self.tramo);
        t.abre(r);
        t.trazo(q, &pl2);
        let l = p.lista(1.0);
        let op = self.op;
        self.op = op * k;
        t.cierra(false, |y, x, c| self.tiras(y, x, c, &l));
        self.op = op;
        self.tramo = t;
    }
    /// Borra todo lo de alrededor cuando el modo de mezcla lo pide.
    pub fn limpia_fuera(&mut self, r: Caj) {
        if !self.modo.todo() {
            return;
        }
        let l = self.lim;
        let e = r.entera();
        let m = self.modo;
        self.modo = Modo::Copia;
        let c = |a: i32, b: i32, c: i32, d: i32| Caj::n(a as f32, b as f32, (c - a) as f32, (d - b) as f32);
        for q in [c(l.x0, l.y0, l.x1, e.y0), c(l.x0, e.y1, l.x1, l.y1), c(l.x0, e.y0, e.x0, e.y1), c(e.x1, e.y0, l.x1, e.y1)] {
            self.rect(q, &Pintura::Color(0));
        }
        self.modo = m;
    }
    /// Borra (deja transparente) una caja.
    pub fn borra(&mut self, r: Caj) {
        let (m, o) = (self.modo, self.op);
        self.modo = Modo::Copia;
        self.op = 1.0;
        self.rect(r, &Pintura::Color(0));
        self.modo = m;
        self.op = o;
    }
    /// Sombra de una caja: por fuera, o por dentro si `dentro`.
    pub fn sombra(&mut self, r: Caj, rad: [f32; 4], dx: f32, dy: f32, b: f32, ext: f32, col: Color, dentro: bool) {
        if col >> 24 == 0 {
            return;
        }
        let rad = ajusta_radios(r, rad);
        let d = if dentro { -ext } else { ext };
        let s = Caj { x: r.x + dx, y: r.y + dy, w: r.w, h: r.h }.crece(d);
        if !dentro && (s.w <= 0.0 || s.h <= 0.0) {
            return;
        }
        let rs = rad.map(|v| if v > 0.0 || d < 0.0 { (v + d).max(0.0) } else { 0.0 });
        let p = Pintura::Color(col);
        if dentro {
            self.recorta(r, rad);
            if b < 0.5 {
                self.recorta_fuera(s, rs);
                self.rect(r.crece(1.0), &p);
                self.suelta();
            } else {
                let m = self.mancha(s, rs, b);
                self.pon_mancha(&m, s, b, &p, Some(r));
            }
            self.suelta();
        } else {
            self.recorta_fuera(r, rad);
            if b < 0.5 {
                self.redondo(s, rs, &p);
            } else {
                let m = self.mancha(s, rs, b);
                self.pon_mancha(&m, s, b, &p, None);
            }
            self.suelta();
        }
    }
    /// La mancha difuminada de un rectángulo redondeado, hecha pequeña: el centro y los lados se estiran al ponerla.
    fn mancha(&mut self, r: Caj, rad: [f32; 4], b: f32) -> Rc<(i32, i32, Vec<u8>)> {
        let m = (b * 1.5).techo() as i32 + 1;
        let lado = rad.iter().fold(0.0f32, |a, v| a.max(*v)).techo() as i32 + 2 * m + 2;
        let (w, h) = ((r.w.redondo() as i32).min(2 * lado).max(1), (r.h.redondo() as i32).min(2 * lado).max(1));
        let clave = [w as u32, h as u32, b.to_bits(), rad[0].to_bits(), rad[1].to_bits(), rad[2].to_bits(), rad[3].to_bits()];
        if let Some(x) = self.sombras.get(&clave) {
            return x.clone();
        }
        if self.sombras.len() > 200 {
            self.sombras.clear();
        }
        let (tw, th) = (w + 2 * m, h + 2 * m);
        let mut a = vec![0u8; (tw * th) as usize];
        let q = Caj::n(m as f32, m as f32, w as f32, h as f32);
        let rad = ajusta_radios(q, rad);
        for y in 0..th {
            for x in 0..tw {
                a[(y * tw + x) as usize] = (cubre(&q, &rad, x as f32 + 0.5, y as f32 + 0.5) * 255.0) as u8;
            }
        }
        desenfoca_a(&mut a, tw as usize, th as usize, b * 0.5);
        let x = Rc::new((tw, th, a));
        self.sombras.insert(clave, x.clone());
        x
    }
    fn pon_mancha(&mut self, m: &(i32, i32, Vec<u8>), r: Caj, b: f32, p: &Pintura, dentro: Option<Caj>) {
        let mg = (b * 1.5).techo() as i32 + 1;
        let (x0, y0) = (r.x.redondo() as i32 - mg, r.y.redondo() as i32 - mg);
        let (w, h) = (r.w.redondo().max(1.0) as i32 + 2 * mg, r.h.redondo().max(1.0) as i32 + 2 * mg);
        let todo = Ent4::n(x0, y0, x0 + w, y0 + h);
        let e = match dentro {
            Some(q) => q.entera().corta(&self.lim),
            None => todo.corta(&self.lim),
        };
        if e.vacia() {
            return;
        }
        let lee = |v: i32, l: i32, n: i32| if v < 0 || v >= l { -1 } else if v < n / 2 { v } else if v >= l - (n - n / 2) { n - (l - v) } else { n / 2 };
        let xs: Vec<i32> = (e.x0..e.x1).map(|x| lee(x - x0, w, m.0)).collect();
        let l = p.lista(1.0);
        let mut c: Vec<u8> = Vec::with_capacity(xs.len());
        let mut antes = -2;
        for y in e.y0..e.y1 {
            let f = lee(y - y0, h, m.1);
            if f != antes {
                antes = f;
                c.clear();
                c.extend(xs.iter().map(|x| {
                    let v = if f < 0 || *x < 0 { 0 } else { m.2[(f * m.0 + x) as usize] };
                    if dentro.is_some() { 255 - v } else { v }
                }));
            }
            self.tiras(y, e.x0, &c, &l);
        }
    }
    /// Escribe un texto con la línea base en (x, y). `m` lleva de las medidas del texto a la pantalla.
    pub fn texto(&mut self, fu: &mut Fuentes, cara: &Rc<Cara>, t: &str, x: f32, y: f32, tam: f32, sep: f32, m: &Af, p: &Pintura) {
        let fijo = m.recta() && (m.0[0] - m.0[3]).abs() < 1e-3;
        let k = m.0[0];
        let (mut cx, mut i) = (x, 0);
        while i < t.len() {
            let s = fu.signo(cara, &t[i..]);
            i += t[i..].chars().take(1 + s.mas as usize).map(|c| c.len_utf8()).sum::<usize>();
            if s.g != 0 {
                let capas: Option<Vec<(u16, Color)>> = fu.capas_de(s.f, s.g).map(|c| c.to_vec());
                let neg = cara.negrita && cara.f.first() == Some(&s.f);
                let q = m.punto(cx, y);
                match &capas {
                    Some(c) => for (g, col) in c {
                        let col = if let Pintura::Color(t) = p { con_alfa(*col, (*t >> 24) as f32 / 255.0) } else { *col };
                        self.glifo(fu, s.f, *g as u32, q, tam, m, fijo, k, false, &Pintura::Color(col));
                    },
                    None => self.glifo(fu, s.f, s.g, q, tam, m, fijo, k, neg, p),
                }
            }
            if s.av > 0.0 {
                cx += s.av * tam + sep;
            }
        }
    }
    fn glifo(&mut self, fu: &mut Fuentes, f: u16, g: u32, q: [f32; 2], tam: f32, m: &Af, fijo: bool, k: f32, neg: bool, p: &Pintura) {
        let px = tam * k;
        if fijo && px <= 160.0 {
            if px < 1.0 || q[0] > self.lim.x1 as f32 + px || q[0] < self.lim.x0 as f32 - 3.0 * px || q[1] < self.lim.y0 as f32 - px || q[1] > self.lim.y1 as f32 + 2.0 * px {
                return;
            }
            let xi = q[0].suelo();
            let sub = if px < 40.0 { ((q[0] - xi) * 4.0) as u8 & 3 } else { 0 };
            let mp = fu.glifo(f, g, px, sub, neg);
            let (x0, y0) = (xi as i32 + mp.izq, q[1].redondo() as i32 + mp.arriba);
            let l = p.lista(1.0);
            for (i, c) in mp.a.chunks_exact(mp.ancho.max(1)).enumerate() {
                self.tiras(y0 + i as i32, x0, c, &l);
            }
        } else {
            let c = glifo_camino(fu, f, g, tam);
            let mm = Af([m.0[0], m.0[1], m.0[2], m.0[3], q[0], q[1]]);
            self.relleno(&c.quebradas(&mm), false, p);
        }
    }
    /// Una imagen en la caja `r` (en las medidas de `m`), tomando de ella la parte `s`.
    pub fn imagen(&mut self, l: &Rc<Lienzo>, s: Caj, r: Caj, m: &Af, suave: bool) {
        if s.w <= 0.0 || s.h <= 0.0 || r.w == 0.0 || r.h == 0.0 {
            return;
        }
        let im = m.por(&Af::mueve(r.x, r.y)).por(&Af::escala(r.w / s.w, r.h / s.h)).por(&Af::mueve(-s.x, -s.y));
        // si se encoge mucho se promedia antes, para que no salgan dientes
        let (mut l, mut im) = (l.clone(), im);
        let mut n = 0;
        while suave && im.aumento() < 0.6 && l.w > 1 && l.h > 1 && n < 6 {
            l = Rc::new(mitad(&l));
            im = im.por(&Af::escala(2.0, 2.0));
            n += 1;
        }
        let p = Pintura::Imagen(l, im, suave, false);
        if m.recta() {
            self.rect(m.caja(r), &p);
        } else {
            let mut c = Camino::default();
            c.rect(r.x, r.y, r.w, r.h);
            self.relleno(&c.quebradas(m), false, &p);
        }
    }
}
/// El contorno de un glifo a `tam` puntos, con el origen en la línea base.
pub fn glifo_camino(fu: &Fuentes, f: u16, g: u32, tam: f32) -> Camino {
    use ru_oficina::ttf::Trazo;
    let (t, u) = fu.contorno(f, g);
    let k = tam / u;
    let mut c = Camino::default();
    let q = |p: [f32; 2]| [p[0] * k, -p[1] * k];
    let mut fin = [f32::NAN; 2];
    for x in t {
        let a = match x {
            Trazo::Linea(a, _) | Trazo::Curva(a, _, _) => q(a),
        };
        if a != fin {
            if !fin[0].is_nan() {
                c.cierra();
            }
            c.mueve(a[0], a[1]);
        }
        fin = match x {
            Trazo::Linea(_, b) => {
                let b = q(b);
                c.linea(b[0], b[1]);
                b
            }
            Trazo::Curva(_, k, b) => {
                let (k, b) = (q(k), q(b));
                c.cuad(k[0], k[1], b[0], b[1]);
                b
            }
        };
    }
    if !fin[0].is_nan() {
        c.cierra();
    }
    c
}
pub fn caja_de(q: &[Quebrada]) -> Ent4 {
    let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in q.iter().flat_map(|l| &l.p) {
        for i in 0..2 {
            a[i] = a[i].min(p[i]);
            b[i] = b[i].max(p[i]);
        }
    }
    if a[0] > b[0] { Ent4::default() } else { Caj { x: a[0], y: a[1], w: b[0] - a[0], h: b[1] - a[1] }.entera() }
}
/// La imagen a la mitad de tamaño.
pub fn mitad(l: &Lienzo) -> Lienzo {
    let (w, h) = ((l.w / 2).max(1), (l.h / 2).max(1));
    let mut r = Lienzo { w, h, ox: 0, oy: 0, px: Vec::with_capacity((w * h) as usize) };
    for y in 0..h {
        for x in 0..w {
            let q = [l.da(2 * x, 2 * y), l.da(2 * x + 1, 2 * y), l.da(2 * x, 2 * y + 1), l.da(2 * x + 1, 2 * y + 1)];
            let f = |m: u32, s: u32| q.iter().map(|v| (v >> s) & m).sum::<u32>();
            r.px.push(((f(0xff_00ff, 0) + 0x2_0002) >> 2 & 0xff_00ff) | ((f(0xff_00ff, 8) + 0x2_0002) >> 2 & 0xff_00ff) << 8);
        }
    }
    r
}
fn filtra(l: &mut Lienzo, f: &Filtro) {
    match f {
        Filtro::Desenfoca(b) => desenfoca(l, *b * 2.0),
        Filtro::Matriz(m) => for p in l.px.iter_mut() {
            if *p >> 24 == 0 {
                continue;
            }
            let c = despremul(*p);
            let (r, g, b) = ((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32);
            let q = |i: usize| m[i] * r + m[i + 1] * g + m[i + 2] * b + m[i + 3] * 255.0;
            *p = premul((c & 0xff00_0000) | (rgba(q(0), q(4), q(8), 0.0) & 0xff_ffff));
        },
        _ => {}
    }
}
/// Tres pasadas de media que imitan un desenfoque gaussiano. `b` es el de CSS para sombras: el doble de la desviación.
/// Los grandes se hacen en pequeño y se amplían: sale lo mismo a la vista y cuesta muchísimo menos.
pub fn desenfoca(l: &mut Lienzo, b: f32) {
    let (w, h) = (l.w as usize, l.h as usize);
    if b < 0.3 || w == 0 || h == 0 {
        return;
    }
    let (mut s, mut f) = (b * 0.5, 1usize);
    while s >= 4.0 && f < 32 && w / f > 1 && h / f > 1 {
        s *= 0.5;
        f *= 2;
    }
    if f == 1 {
        return desenfoca_px(&mut l.px, w, h, s.min(60.0));
    }
    let (qw, qh) = (w.div_ceil(f), h.div_ceil(f));
    let mut q = vec![0u32; qw * qh];
    // cada punto pequeño es la media de su cuadro
    let mut su = vec![[0u32; 4]; qw];
    for (y, o) in q.chunks_exact_mut(qw).enumerate() {
        su.fill([0; 4]);
        let filas = (y * f + f).min(h) - y * f;
        for f0 in l.px[y * f * w..(y * f + filas) * w].chunks_exact(w) {
            for (t, c) in su.iter_mut().zip(f0.chunks(f)) {
                let (mut x, mut z) = (0u32, 0u32);
                for p in c {
                    x = x.wrapping_add(p & 0xff_00ff);
                    z = z.wrapping_add(p >> 8 & 0xff_00ff);
                }
                t[0] += x & 0xffff;
                t[1] += z & 0xffff;
                t[2] += x >> 16;
                t[3] += z >> 16;
            }
        }
        for (x, (o, t)) in o.iter_mut().zip(&su).enumerate() {
            let n = (((x * f + f).min(w) - x * f) * filas) as u32;
            let m = |v: u32| (v + n / 2) / n;
            *o = m(t[3]) << 24 | m(t[2]) << 16 | m(t[1]) << 8 | m(t[0]);
        }
    }
    desenfoca_px(&mut q, qw, qh, s.min(60.0));
    // y se amplía, primero a lo ancho y luego mezclando las dos filas
    let ancha = |y: usize, o: &mut [u32]| {
        let e = &q[y * qw..(y + 1) * qw];
        for (x, o) in o.iter_mut().enumerate() {
            let v = ((2 * x + 1) * 128 / f).saturating_sub(128);
            let (a, u) = (v >> 8, (v & 255) as u32);
            let (p, r) = (e[a.min(qw - 1)], e[(a + 1).min(qw - 1)]);
            *o = por(p, 256 - u) + por(r, u);
        }
    };
    let (mut f0, mut f1, mut cual) = (vec![0u32; w], vec![0u32; w], usize::MAX);
    for (y, o) in l.px.chunks_exact_mut(w).enumerate() {
        let v = ((2 * y + 1) * 128 / f).saturating_sub(128);
        let (a, u) = ((v >> 8).min(qh - 1), (v & 255) as u32);
        if a != cual {
            if cual != usize::MAX && a == cual + 1 {
                core::mem::swap(&mut f0, &mut f1);
            } else {
                ancha(a, &mut f0);
            }
            ancha((a + 1).min(qh - 1), &mut f1);
            cual = a;
        }
        o.iter_mut().zip(&f0).zip(&f1).for_each(|((o, p), r)| *o = por(*p, 256 - u).wrapping_add(por(*r, u)));
    }
}
fn desenfoca_px(px: &mut [u32], w: usize, h: usize, s: f32) {
    let mut sal = vec![0u32; w];
    let mut copia: Vec<u32> = Vec::new();
    let (mut t0, mut t1) = (vec![0u32; w], vec![0u32; w]);
    for r in radios(s) {
        if r == 0 {
            continue;
        }
        for f in px.chunks_exact_mut(w) {
            media(f, &mut sal, r);
            f.copy_from_slice(&sal);
        }
        // a lo alto, fila a fila: las sumas de todas las columnas van a la vez (dos canales en cada número)
        copia.clear();
        copia.extend_from_slice(px);
        let fila = |y: isize| { let y = y.clamp(0, h as isize - 1) as usize; &copia[y * w..(y + 1) * w] };
        t0.fill(0);
        t1.fill(0);
        for y in -(r as isize)..=(r as isize) {
            for ((a, b), p) in t0.iter_mut().zip(t1.iter_mut()).zip(fila(y)) {
                *a = a.wrapping_add(p & 0xff_00ff);
                *b = b.wrapping_add(p >> 8 & 0xff_00ff);
            }
        }
        let inv = (1u32 << 16) / (2 * r as u32 + 1);
        let m = |v: u32| (v & 0xffff).wrapping_mul(inv).wrapping_add(0x8000) >> 16 | (v >> 16).wrapping_mul(inv).wrapping_add(0x8000) & 0xffff_0000;
        for (y, o) in px.chunks_exact_mut(w).enumerate() {
            let (e, q) = (fila(y as isize + r as isize + 1), fila(y as isize - r as isize));
            for ((((o, a), b), e), q) in o.iter_mut().zip(t0.iter_mut()).zip(t1.iter_mut()).zip(e).zip(q) {
                *o = m(*a) | m(*b) << 8;
                *a = a.wrapping_add(e & 0xff_00ff).wrapping_sub(q & 0xff_00ff);
                *b = b.wrapping_add(e >> 8 & 0xff_00ff).wrapping_sub(q >> 8 & 0xff_00ff);
            }
        }
    }
}
fn radios(s: f32) -> [usize; 3] {
    let d = (s * 1.879_971 + 0.5).suelo().max(1.0) as usize;
    [d / 2, d / 2, (d + 1) / 2]
}
fn media(e: &[u32], s: &mut [u32], r: usize) {
    let n = e.len();
    let k = 2 * r + 1;
    let inv = (1u32 << 16) / k as u32;
    let (mut a, mut b, mut c, mut d) = (0u32, 0, 0, 0);
    let da = |i: isize| e[i.clamp(0, n as isize - 1) as usize];
    let mut mas = |v: u32, q: bool| {
        let f = |t: &mut u32, x: u32| if q { *t += x } else { *t -= x };
        f(&mut a, v >> 24);
        f(&mut b, v >> 16 & 255);
        f(&mut c, v >> 8 & 255);
        f(&mut d, v & 255);
        (a * inv + 0x8000) >> 16 << 24 | (b * inv + 0x8000) >> 16 << 16 | (c * inv + 0x8000) >> 16 << 8 | (d * inv + 0x8000) >> 16
    };
    let mut v = 0;
    for i in -(r as isize)..=(r as isize) {
        v = mas(da(i), true);
    }
    for i in 0..n as isize {
        s[i as usize] = v;
        mas(da(i + r as isize + 1), true);
        v = mas(da(i - r as isize), false);
    }
}
fn desenfoca_a(a: &mut [u8], w: usize, h: usize, s: f32) {
    let mut sal = vec![0u8; w.max(h)];
    let mut col = vec![0u8; h];
    let m = |e: &[u8], o: &mut [u8], r: usize| {
        let k = (2 * r + 1) as u32;
        let mut t = 0u32;
        let da = |i: isize| if i < 0 || i >= e.len() as isize { 0 } else { e[i as usize] as u32 };
        for i in 0..=r as isize {
            t += da(i);
        }
        for (i, q) in o.iter_mut().enumerate() {
            *q = (t / k) as u8;
            t = t + da(i as isize + r as isize + 1) - da(i as isize - r as isize);
        }
    };
    for r in radios(s) {
        for f in a.chunks_exact_mut(w) {
            m(f, &mut sal[..w], r);
            f.copy_from_slice(&sal[..w]);
        }
        for x in 0..w {
            for y in 0..h {
                col[y] = a[y * w + x];
            }
            m(&col, &mut sal[..h], r);
            for y in 0..h {
                a[y * w + x] = sal[y];
            }
        }
    }
}
