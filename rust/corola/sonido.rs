//! El sonido de las apps (Web Audio): nodos unidos entre sí que se calculan de 128 en 128 muestras, en estéreo.
//! Se tira de la salida hacia atrás; lo que está callado no se calcula, y lo que ya no usa nadie se suelta solo.
use crate::base::*;
use alloc::vec::Vec;

pub const B: usize = 128;
type Bloque = [[f32; B]; 2];
const CALLADO: Bloque = [[0.0; B]; 2];
/// Clases de nodo, como las pide `app.js`.
pub mod t {
    pub const SALIDA: u32 = 0;
    pub const GANANCIA: u32 = 1;
    pub const OSCILADOR: u32 = 2;
    pub const TROZO: u32 = 3;
    pub const FILTRO: u32 = 4;
    pub const ANALIZA: u32 = 5;
    pub const REPARTE: u32 = 6;
    pub const RETRASO: u32 = 7;
    pub const COMPRIME: u32 = 8;
    pub const CURVA: u32 = 9;
    pub const SALA: u32 = 10;
    pub const CONSTANTE: u32 = 11;
    pub const PARTE: u32 = 12; // ChannelSplitter
    pub const JUNTA: u32 = 13; // ChannelMerger
    pub const ENTRA: u32 = 14; // lo que llega de fuera: micrófono, ScriptProcessor
    pub const SACA: u32 = 15; // lo que se lleva fuera: grabar, ScriptProcessor
    pub const IIR: u32 = 16;
}
#[derive(Clone, Copy)]
enum Cambio {
    Pon(f32),
    Recta(f32),
    Expo(f32),
    Hacia(f32, f32),
    Curva(u32, f32), // cuál de las curvas y cuánto dura
}
#[derive(Default)]
pub struct Param {
    v: f32,
    ev: Vec<(f64, Cambio)>,
    curvas: Vec<Vec<f32>>,
    /// valor y momento desde el que se cuenta el cambio siguiente
    v0: f32,
    t0: f64,
    unidos: Vec<(u32, u8)>,
}
impl Param {
    fn n(v: f32) -> Param { Param { v, v0: v, ..Param::default() } }
    /// El valor en un momento, según lo programado.
    fn en(&mut self, t: f64) -> f32 {
        while let Some(&(te, c)) = self.ev.first() {
            let sig = self.ev.get(1).copied();
            match c {
                Cambio::Pon(v) if te <= t => {
                    (self.v0, self.t0, self.v) = (v, te, v);
                    self.ev.remove(0);
                }
                Cambio::Recta(v) => {
                    if t >= te {
                        (self.v0, self.t0, self.v) = (v, te, v);
                        self.ev.remove(0);
                        continue;
                    }
                    let d = te - self.t0;
                    self.v = if d <= 0.0 { v } else { self.v0 + (v - self.v0) * ((t - self.t0) / d).clamp(0.0, 1.0) as f32 };
                    return self.v;
                }
                Cambio::Expo(v) => {
                    if t >= te {
                        (self.v0, self.t0, self.v) = (v, te, v);
                        self.ev.remove(0);
                        continue;
                    }
                    let d = te - self.t0;
                    self.v = if d <= 0.0 { v } else if self.v0 * v <= 0.0 { self.v0 } else { self.v0 * potencia(v / self.v0, ((t - self.t0) / d).clamp(0.0, 1.0) as f32) };
                    return self.v;
                }
                Cambio::Hacia(v, tau) if te <= t => {
                    // dura hasta el cambio siguiente
                    let fin = sig.map_or(t, |s| if matches!(s.1, Cambio::Recta(_) | Cambio::Expo(_)) { te } else { s.0.min(t) });
                    let f = |x: f64, v0: f32| if tau <= 0.0 { v } else { v + (v0 - v) * exp2(-((x - te) / tau as f64) as f32 * core::f32::consts::LOG2_E) };
                    let v0 = if self.t0 < te { self.v } else { self.v0 };
                    if self.t0 < te {
                        (self.v0, self.t0) = (self.v, te);
                    }
                    self.v = f(fin.max(te), v0);
                    if sig.is_some_and(|s| s.0 <= t) {
                        (self.v0, self.t0) = (self.v, fin);
                        self.ev.remove(0);
                        continue;
                    }
                    if (self.v - v).abs() < 1e-6 && sig.is_none() {
                        (self.v, self.v0, self.t0) = (v, v, t);
                        self.ev.remove(0);
                    }
                    return self.v;
                }
                Cambio::Curva(k, d) if te <= t => {
                    let c = &self.curvas[k as usize];
                    let p = ((t - te) as f32 / d.max(1e-6)).min(1.0) * (c.len().max(1) - 1) as f32;
                    let i = p as usize;
                    let a = c.get(i).copied().unwrap_or(0.0);
                    self.v = a + (c.get(i + 1).copied().unwrap_or(a) - a) * (p - i as f32);
                    if t < te + d as f64 {
                        return self.v;
                    }
                    (self.v0, self.t0) = (self.v, te + d as f64);
                    self.ev.remove(0);
                }
                _ => return self.v,
            }
        }
        self.v
    }
    pub fn orden(&mut self, op: u32, v: f32, te: f64, x: f32, ahora: f64, curva: &[f32]) {
        let te = if te.is_finite() { te.max(0.0) } else { 0.0 };
        if self.ev.is_empty() {
            (self.v0, self.t0) = (self.v, ahora);
        }
        let mete = |s: &mut Self, c: Cambio| {
            let k = s.ev.iter().position(|e| e.0 > te).unwrap_or(s.ev.len());
            s.ev.insert(k, (te, c));
        };
        match op {
            0 => {
                self.ev.clear();
                (self.v, self.v0, self.t0) = (v, v, ahora);
            }
            1 => mete(self, Cambio::Pon(v)),
            2 => mete(self, Cambio::Recta(v)),
            3 => mete(self, Cambio::Expo(v)),
            4 => mete(self, Cambio::Hacia(v, x)),
            5 => {
                self.curvas.push(curva.to_vec());
                mete(self, Cambio::Curva(self.curvas.len() as u32 - 1, x));
            }
            6 => self.ev.retain(|e| e.0 < te),
            _ => {
                let a = self.en(ahora);
                let q = if te <= ahora { a } else { a };
                self.ev.retain(|e| e.0 < te);
                mete(self, Cambio::Pon(q));
            }
        }
    }
}
/// Transformada rápida de Fourier compleja, en el sitio.
pub fn fft(re: &mut [f32], im: &mut [f32], inv: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1;
        }
        j |= b;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut l = 2;
    while l <= n {
        let a = core::f64::consts::TAU / l as f64 * if inv { 1.0 } else { -1.0 };
        let (wr, wi) = (seno64(a + core::f64::consts::FRAC_PI_2), seno64(a));
        for i in (0..n).step_by(l) {
            let (mut cr, mut ci) = (1.0f64, 0.0f64);
            for k in i..i + l / 2 {
                let q = k + l / 2;
                let (x, y) = (re[q] * cr as f32 - im[q] * ci as f32, re[q] * ci as f32 + im[q] * cr as f32);
                (re[q], im[q]) = (re[k] - x, im[k] - y);
                (re[k], im[k]) = (re[k] + x, im[k] + y);
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        l <<= 1;
    }
    if inv {
        re.iter_mut().chain(im.iter_mut()).for_each(|v| *v /= n as f32);
    }
}
/// Un tramo de una convolución: trozos de `n` muestras, cada uno en frecuencia.
struct Tramo {
    n: usize,
    h: Vec<(Vec<f32>, Vec<f32>)>,
    x: Vec<(Vec<f32>, Vec<f32>)>,
    p: usize,
    ent: Vec<f32>,
    ant: Vec<f32>,
    sal: Vec<f32>,
}
impl Tramo {
    fn nuevo(n: usize, h: &[f32]) -> Tramo {
        let f = |c: &[f32]| {
            let mut re = c.to_vec();
            re.resize(2 * n, 0.0);
            let mut im = alloc::vec![0.0; 2 * n];
            fft(&mut re, &mut im, false);
            (re, im)
        };
        let h: Vec<_> = h.chunks(n).map(f).collect();
        Tramo { n, x: h.iter().map(|_| (alloc::vec![0.0; 2 * n], alloc::vec![0.0; 2 * n])).collect(), h, p: 0, ent: Vec::new(), ant: alloc::vec![0.0; n], sal: alloc::vec![0.0; n] }
    }
    /// Mete muestras; cuando junta `n`, calcula las `n` siguientes de salida.
    fn mete(&mut self, e: &[f32]) -> bool {
        self.ent.extend_from_slice(e);
        if self.ent.len() < self.n || self.h.is_empty() {
            return false;
        }
        let n = self.n;
        let mut re = core::mem::take(&mut self.ant);
        re.extend_from_slice(&self.ent);
        self.ant = core::mem::take(&mut self.ent);
        let mut im = alloc::vec![0.0; 2 * n];
        fft(&mut re, &mut im, false);
        let m = self.h.len();
        self.p = (self.p + m - 1) % m;
        self.x[self.p] = (re, im);
        let (mut re, mut im) = (alloc::vec![0.0f32; 2 * n], alloc::vec![0.0f32; 2 * n]);
        // la señal es real: basta la mitad de las frecuencias
        for k in 0..m {
            let (a, b) = (&self.x[(self.p + k) % m], &self.h[k]);
            let (ar, ai, br, bi) = (&a.0[..n + 1], &a.1[..n + 1], &b.0[..n + 1], &b.1[..n + 1]);
            for (i, (r, j)) in re[..n + 1].iter_mut().zip(im[..n + 1].iter_mut()).enumerate() {
                *r += ar[i] * br[i] - ai[i] * bi[i];
                *j += ar[i] * bi[i] + ai[i] * br[i];
            }
        }
        for i in 1..n {
            (re[2 * n - i], im[2 * n - i]) = (re[i], -im[i]);
        }
        fft(&mut re, &mut im, true);
        self.sal.copy_from_slice(&re[n..]);
        true
    }
}
#[derive(Default)]
struct Trozo {
    c: Vec<Vec<f32>>,
    hz: f32,
}
enum Que {
    Salida,
    Ganancia,
    Oscilador { clase: u32, fase: f64, tabla: Vec<f32>, tri: f32 },
    Trozo { d: Trozo, pos: f64, bucle: bool, ini: f64, fin: f64, queda: f64, desde: f64, listo: bool },
    Filtro { clase: u32, z: [[f32; 4]; 2] },
    Analiza { v: Vec<f32>, p: usize, suave: f32, prev: Vec<f32>, n: usize, bloque: u64 },
    Reparte,
    Retraso { v: [Vec<f32>; 2], p: usize },
    Comprime { env: f32, red: f32, v: [Vec<f32>; 2], p: usize },
    Curva { c: Vec<f32>, sobre: u32 },
    Sala { t: Vec<(Tramo, Option<Tramo>)>, normal: bool, espera: Vec<Vec<f32>> },
    Constante,
    Parte,
    Junta,
    Entra { cola: [Vec<f32>; 2], p: usize, vacio: u32 },
    Saca { cola: [Vec<f32>; 2] },
    Iir { b: Vec<f32>, a: Vec<f32>, x: [Vec<f32>; 2], y: [Vec<f32>; 2] },
}
struct Nodo {
    q: Que,
    p: Vec<Param>,
    /// quién entra: nodo, canal de salida (255: todos) y canal de entrada (255: todos)
    ent: Vec<(u32, u8, u8)>,
    sal: Bloque,
    suena: bool,
    mono: bool,
    bloque: u64,
    haciendo: bool,
    empieza: f64,
    para: f64,
    acabado: bool,
    cola: u32,
    olvidado: bool,
}
pub struct Sonido {
    pub hz: f32,
    pub n: u64, // bloques hechos
    v: Vec<Option<Nodo>>,
    libres: Vec<u32>,
    pub acabados: Vec<u32>,
    hondo: u32, // cuántos nodos se están calculando, uno dentro de otro
}
/// Lo más larga que puede ser una cadena de nodos: cada eslabón gasta pila (la del hilo de sonido la pone `pl_son`).
const HONDO: u32 = 600;
/// Los parámetros de cada clase, por orden, con lo que valen al principio.
fn de_serie(k: u32) -> &'static [f32] {
    match k {
        t::GANANCIA | t::CONSTANTE => &[1.0],
        t::OSCILADOR => &[440.0, 0.0],
        t::TROZO => &[1.0, 0.0],
        t::FILTRO => &[350.0, 0.0, 1.0, 0.0],
        t::REPARTE | t::RETRASO => &[0.0],
        t::COMPRIME => &[-24.0, 30.0, 12.0, 0.003, 0.25],
        _ => &[],
    }
}
fn db(v: f32) -> f32 { potencia(10.0, v / 20.0) }
fn a_db(v: f32) -> f32 { if v <= 1e-10 { -200.0 } else { log2(v) * 6.020_6 } }

impl Sonido {
    pub fn nuevo(hz: f32) -> Sonido {
        let mut s = Sonido { hz, n: 0, v: Vec::new(), libres: Vec::new(), acabados: Vec::new(), hondo: 0 };
        s.nodo(t::SALIDA, 0.0);
        s
    }
    pub fn ahora(&self) -> f64 { self.n as f64 * B as f64 / self.hz as f64 }
    pub fn nodo(&mut self, k: u32, x: f32) -> u32 {
        let q = match k {
            t::SALIDA => Que::Salida,
            t::OSCILADOR => Que::Oscilador { clase: 0, fase: 0.0, tabla: Vec::new(), tri: 0.0 },
            t::TROZO => Que::Trozo { d: Trozo::default(), pos: 0.0, bucle: false, ini: 0.0, fin: 0.0, queda: f64::INFINITY, desde: 0.0, listo: false },
            t::FILTRO => Que::Filtro { clase: 0, z: [[0.0; 4]; 2] },
            t::ANALIZA => Que::Analiza { v: alloc::vec![0.0; 32768], p: 0, suave: 0.8, prev: Vec::new(), n: 2048, bloque: u64::MAX },
            t::REPARTE => Que::Reparte,
            t::RETRASO => {
                let n = (x.clamp(0.0, 180.0) * self.hz) as usize + 2 * B;
                Que::Retraso { v: [alloc::vec![0.0; n], alloc::vec![0.0; n]], p: 0 }
            }
            t::COMPRIME => {
                let n = (0.006 * self.hz) as usize;
                Que::Comprime { env: 1.0, red: 0.0, v: [alloc::vec![0.0; n], alloc::vec![0.0; n]], p: 0 }
            }
            t::CURVA => Que::Curva { c: Vec::new(), sobre: 1 },
            t::SALA => Que::Sala { t: Vec::new(), normal: true, espera: Vec::new() },
            t::CONSTANTE => Que::Constante,
            t::PARTE => Que::Parte,
            t::JUNTA => Que::Junta,
            t::ENTRA => Que::Entra { cola: Default::default(), p: 0, vacio: 0 },
            t::SACA => Que::Saca { cola: Default::default() },
            t::IIR => Que::Iir { b: alloc::vec![1.0], a: alloc::vec![1.0], x: Default::default(), y: Default::default() },
            _ => Que::Ganancia,
        };
        let n = Nodo { q, p: de_serie(k).iter().map(|v| Param::n(*v)).collect(), ent: Vec::new(), sal: CALLADO, suena: false, mono: true, bloque: 0, haciendo: false, empieza: f64::INFINITY, para: f64::INFINITY, acabado: false, cola: 0, olvidado: false };
        match self.libres.pop() {
            Some(i) => {
                self.v[i as usize] = Some(n);
                i
            }
            None => {
                self.v.push(Some(n));
                self.v.len() as u32 - 1
            }
        }
    }
    fn m(&mut self, i: u32) -> Option<&mut Nodo> { self.v.get_mut(i as usize)?.as_mut() }
    /// Une la salida de `a` con `b` (o con uno de sus parámetros, si `p` >= 0).
    pub fn une(&mut self, a: u32, sale: u8, b: u32, entra: u8, p: i32) {
        if self.m(a).is_none() {
            return;
        }
        let Some(n) = self.m(b) else { return };
        if p >= 0 {
            if let Some(q) = n.p.get_mut(p as usize) && !q.unidos.contains(&(a, sale)) {
                q.unidos.push((a, sale));
            }
        } else if !n.ent.contains(&(a, sale, entra)) {
            n.ent.push((a, sale, entra));
        }
    }
    /// Separa `a` de `b` (de todos, si `b` < 0).
    pub fn separa(&mut self, a: u32, b: i32, p: i32) {
        for (k, n) in self.v.iter_mut().enumerate() {
            let Some(n) = n.as_mut().filter(|_| b < 0 || b as usize == k) else { continue };
            if p < 0 {
                n.ent.retain(|e| e.0 != a);
            }
            for (j, q) in n.p.iter_mut().enumerate() {
                if b < 0 || p == j as i32 {
                    q.unidos.retain(|e| e.0 != a);
                }
            }
        }
    }
    pub fn param(&mut self, i: u32, p: u32, op: u32, v: f32, te: f64, x: f32, curva: &[f32]) {
        let ah = self.ahora();
        if let Some(q) = self.m(i).and_then(|n| n.p.get_mut(p as usize)) {
            q.orden(op, v, te, x, ah, curva);
        }
    }
    pub fn valor(&self, i: u32, p: u32) -> f32 {
        let Some(Some(n)) = self.v.get(i as usize) else { return 0.0 };
        if let Que::Comprime { red, .. } = &n.q && p == 5 {
            return *red;
        }
        n.p.get(p as usize).map_or(0.0, |q| q.v)
    }
    /// Lo demás de cada nodo, por número.
    pub fn ajusta(&mut self, i: u32, que: u32, x: f64) {
        let Some(n) = self.m(i) else { return };
        match (&mut n.q, que) {
            (Que::Oscilador { clase, .. }, 0) | (Que::Filtro { clase, .. }, 0) => *clase = x as u32,
            (Que::Trozo { bucle, .. }, 0) => *bucle = x != 0.0,
            (Que::Trozo { ini, .. }, 1) => *ini = x,
            (Que::Trozo { fin, .. }, 2) => *fin = x,
            (Que::Analiza { n, .. }, 0) => *n = (x as usize).clamp(32, 32768).next_power_of_two(),
            (Que::Analiza { suave, .. }, 1) => *suave = x as f32,
            (Que::Curva { sobre, .. }, 0) => *sobre = x as u32,
            (Que::Sala { normal, .. }, 0) => *normal = x != 0.0,
            (Que::Entra { cola, p, .. }, 0) => (*cola, *p) = (Default::default(), 0),
            _ => {}
        }
    }
    /// Las muestras de un canal: el sonido de un BufferSource, la respuesta de una sala, una curva o una onda.
    pub fn datos(&mut self, i: u32, canal: u32, d: &[f32], hz: f32) {
        let ahz = self.hz;
        let Some(n) = self.m(i) else { return };
        match &mut n.q {
            Que::Trozo { d: tr, listo, .. } => {
                if canal == 0 {
                    tr.c.clear();
                }
                tr.c.push(d.to_vec());
                (tr.hz, *listo) = (hz, true);
            }
            Que::Curva { c, .. } => *c = d.to_vec(),
            Que::Sala { t, normal, espera } => {
                if canal == 0 {
                    espera.clear();
                }
                // a la frecuencia de la salida
                let k = hz / ahz;
                espera.push(if (k - 1.0).abs() < 1e-3 { d.to_vec() } else { (0..(d.len() as f32 / k) as usize).map(|j| lee(d, j as f64 * k as f64)).collect() });
                let e: f32 = espera.iter().flatten().map(|v| v * v).sum::<f32>() / espera.iter().map(|c| c.len()).sum::<usize>().max(1) as f32;
                let g = if *normal { (1.0 / e.raiz().max(0.000_125)) * db(-58.0) } else { 1.0 };
                *t = espera.iter().map(|c| {
                    let c: Vec<f32> = c.iter().map(|v| v * g).collect();
                    let k = c.len().min(1024);
                    (Tramo::nuevo(B, &c[..k]), (c.len() > 1024).then(|| Tramo::nuevo(1024, &c[1024..])))
                }).collect();
            }
            // una onda a partir de sus armónicos: primero los cosenos y luego los senos
            Que::Oscilador { tabla, clase, .. } => {
                if canal == 0 {
                    *tabla = d.to_vec();
                    return;
                }
                let re = core::mem::take(tabla);
                let mut o = alloc::vec![0.0f32; 2048];
                for (k, s) in o.iter_mut().enumerate() {
                    let f = k as f64 / 2048.0 * core::f64::consts::TAU;
                    for h in 1..d.len().min(256) {
                        let a = f * h as f64;
                        *s += re.get(h).copied().unwrap_or(0.0) * seno64(a + core::f64::consts::FRAC_PI_2) as f32 + d[h] * seno64(a) as f32;
                    }
                }
                let m = o.iter().fold(1e-9f32, |m, v| m.max(v.abs()));
                if hz != 0.0 {
                    o.iter_mut().for_each(|v| *v /= m);
                }
                (*tabla, *clase) = (o, 4);
            }
            Que::Iir { b, a, .. } => {
                if canal == 0 { *b = d.to_vec() } else { *a = d.to_vec() }
                if canal != 0 && a[0] != 0.0 {
                    let a0 = a[0];
                    b.iter_mut().chain(a.iter_mut()).for_each(|v| *v /= a0);
                }
            }
            _ => {}
        }
    }
    pub fn empieza(&mut self, i: u32, t: f64, desde: f64, dura: f64) {
        let ah = self.ahora();
        let Some(n) = self.m(i) else { return };
        n.empieza = t.max(ah);
        n.acabado = false;
        if let Que::Trozo { desde: d, queda, pos, d: tr, .. } = &mut n.q {
            *d = desde.max(0.0);
            *queda = if dura >= 0.0 { dura } else { f64::INFINITY };
            *pos = *d * tr.hz as f64;
        }
    }
    pub fn para(&mut self, i: u32, t: f64) {
        let ah = self.ahora();
        if let Some(n) = self.m(i) {
            n.para = t.max(ah);
        }
    }
    /// JavaScript ya no lo tiene: se suelta en cuanto deje de sonar.
    pub fn olvida(&mut self, i: u32) {
        if i != 0 && let Some(n) = self.m(i) {
            n.olvidado = true;
        }
    }
    fn limpia(&mut self) {
        loop {
            let mut algo = false;
            for k in 1..self.v.len() {
                let Some(n) = &self.v[k] else { continue };
                let fuente = matches!(n.q, Que::Oscilador { .. } | Que::Trozo { .. } | Que::Constante);
                let sobra = n.olvidado && !matches!(n.q, Que::Entra { .. } | Que::Saca { .. }) && if fuente { n.acabado || n.empieza == f64::INFINITY } else { n.ent.is_empty() && n.cola == 0 };
                if sobra {
                    self.v[k] = None;
                    self.libres.push(k as u32);
                    self.separa(k as u32, -1, -1);
                    algo = true;
                }
            }
            if !algo {
                break;
            }
        }
    }
    /// Para un nodo que saca sonido fuera: lo que lleva guardado (estéreo entrelazado).
    pub fn saca(&mut self, i: u32, o: &mut [f32]) -> usize {
        let Some(Nodo { q: Que::Saca { cola }, .. }) = self.m(i) else { return 0 };
        let n = (o.len() / 2).min(cola[0].len());
        for k in 0..n {
            (o[2 * k], o[2 * k + 1]) = (cola[0][k], cola[1][k]);
        }
        cola.iter_mut().for_each(|c| {
            c.drain(..n);
        });
        n
    }
    /// Sonido que llega de fuera (`canales` entrelazados).
    pub fn mete(&mut self, i: u32, d: &[f32], canales: usize) {
        let hz = self.hz as usize;
        let Some(Nodo { q: Que::Entra { cola, p, .. }, .. }) = self.m(i) else { return };
        if *p > 0 {
            cola.iter_mut().for_each(|c| {
                c.drain(..*p);
            });
            *p = 0;
        }
        for m in d.chunks_exact(canales.max(1)) {
            cola[0].push(m[0]);
            cola[1].push(m[canales.max(1) - 1]);
        }
        // si nadie lo gasta, no se guarda más de un segundo
        if cola[0].len() > hz {
            let k = cola[0].len() - hz / 4;
            cola.iter_mut().for_each(|c| {
                c.drain(..k);
            });
        }
    }
    pub fn pendiente(&self, i: u32) -> usize {
        match self.v.get(i as usize) {
            Some(Some(Nodo { q: Que::Entra { cola, p, .. }, .. })) => cola[0].len() - p,
            Some(Some(Nodo { q: Que::Saca { cola }, .. })) => cola[0].len(),
            _ => 0,
        }
    }
    /// Lo que mide un analizador: 0 las muestras, 1 las frecuencias en decibelios.
    pub fn analiza(&mut self, i: u32, que: u32, o: &mut [f32]) {
        let ahora = self.n;
        let Some(Nodo { q: Que::Analiza { v, p, suave, prev, n, bloque }, .. }) = self.m(i) else { return };
        let (n, l) = (*n, v.len());
        let de = |k: usize| v[(*p + l - n + k) % l];
        if que == 0 {
            o.iter_mut().enumerate().take(n).for_each(|(k, s)| *s = de(k));
            return;
        }
        if *bloque != ahora || prev.len() != n / 2 {
            *bloque = ahora;
            let a = core::f32::consts::TAU / n as f32;
            let mut re: Vec<f32> = (0..n).map(|k| de(k) * (0.42 - 0.5 * coseno(a * k as f32) + 0.08 * coseno(2.0 * a * k as f32))).collect();
            let mut im = alloc::vec![0.0; n];
            fft(&mut re, &mut im, false);
            prev.resize(n / 2, 0.0);
            for k in 0..n / 2 {
                prev[k] = prev[k] * *suave + hipot(re[k], im[k]) / n as f32 * (1.0 - *suave);
            }
        }
        o.iter_mut().zip(prev.iter()).for_each(|(s, v)| *s = a_db(*v));
    }
    /// Calcula lo siguiente: estéreo entrelazado, en múltiplos de 128 muestras.
    pub fn pinta(&mut self, o: &mut [f32]) {
        for c in o.chunks_exact_mut(2 * B) {
            self.n += 1;
            let t0 = (self.n - 1) as f64 * B as f64 / self.hz as f64;
            self.haz(0, t0);
            for k in 1..self.v.len() {
                if matches!(&self.v[k], Some(Nodo { q: Que::Analiza { .. } | Que::Saca { .. }, .. })) {
                    self.haz(k as u32, t0);
                }
            }
            // los que suenan sin estar unidos a nada también acaban
            for k in 1..self.v.len() {
                if matches!(&self.v[k], Some(x) if x.bloque != self.n && !x.acabado && x.empieza.is_finite()) {
                    self.haz(k as u32, t0);
                }
            }
            if let Some(Some(n)) = self.v.first() {
                for k in 0..B {
                    (c[2 * k], c[2 * k + 1]) = if n.suena { (n.sal[0][k], n.sal[1][k]) } else { (0.0, 0.0) };
                }
            }
            if self.n % 64 == 0 {
                self.limpia();
            }
        }
    }
    fn haz(&mut self, i: u32, t0: f64) {
        let ahora = self.n;
        match self.v.get(i as usize) {
            Some(Some(n)) if n.bloque != ahora && !n.haciendo && self.hondo < HONDO => {}
            _ => return,
        }
        let Some(mut n) = self.v[i as usize].take() else { return };
        self.hondo += 1;
        // mientras tanto queda en su sitio lo último que sonó, por si el camino da la vuelta
        let hueco = Nodo { q: Que::Ganancia, p: Vec::new(), ent: Vec::new(), sal: n.sal, suena: n.suena, mono: n.mono, bloque: n.bloque, haciendo: true, empieza: 0.0, para: 0.0, acabado: false, cola: 0, olvidado: false };
        self.v[i as usize] = Some(hueco);
        // un retraso largo da primero lo guardado, y así puede ir en círculo
        let hz = self.hz;
        let primero = matches!(n.q, Que::Retraso { .. }) && n.p[0].unidos.is_empty() && n.p[0].ev.is_empty() && n.p[0].v * hz >= B as f32;
        if primero {
            let Que::Retraso { v, p } = &n.q else { unreachable!() };
            let l = v[0].len();
            let d = (n.p[0].v as f64 * hz as f64).min((l - B - 1) as f64);
            for c in 0..2 {
                for k in 0..B {
                    n.sal[c][k] = lee_vuelta(&v[c], (*p + k) as f64 + l as f64 - d);
                }
            }
            n.suena = n.cola > 0;
            if let Some(Some(h)) = self.v.get_mut(i as usize) {
                (h.sal, h.suena, h.mono, h.bloque) = (n.sal, n.suena, false, ahora);
            }
        }
        let (e, hay, mono) = self.junta(&n.ent, t0, matches!(n.q, Que::Junta));
        // parámetros: fijo en el bloque si no hay nada programado
        let mut pv: Vec<Result<f32, [f32; B]>> = Vec::with_capacity(n.p.len());
        for p in &mut n.p {
            let un = !p.unidos.is_empty();
            if !un && p.ev.is_empty() {
                pv.push(Ok(p.v));
                continue;
            }
            let mut x = [0.0; B];
            let con_ev = !p.ev.is_empty();
            for (k, s) in x.iter_mut().enumerate() {
                *s = if con_ev { p.en(t0 + k as f64 / hz as f64) } else { p.v };
            }
            if un {
                let l: Vec<(u32, u8, u8)> = p.unidos.iter().map(|u| (u.0, u.1, 255)).collect();
                let (m, hay, mono) = self.junta(&l, t0, false);
                if hay {
                    x.iter_mut().enumerate().for_each(|(k, s)| *s += if mono { m[0][k] } else { (m[0][k] + m[1][k]) * 0.5 });
                }
            }
            pv.push(Err(x));
        }
        let pr = |j: usize, k: usize| match &pv[j] {
            Ok(v) => *v,
            Err(x) => x[k],
        };
        let fijo = |j: usize| pv[j].is_ok();
        n.mono = mono;
        // cuándo empieza y acaba una fuente dentro del bloque
        let (mut k0, mut k1) = (0, B);
        if matches!(n.q, Que::Oscilador { .. } | Que::Trozo { .. } | Que::Constante) {
            let f = |t: f64| if t.is_finite() { ((t - t0) * hz as f64 + 0.5).clamp(0.0, B as f64) as usize } else { B };
            (k0, k1) = (f(n.empieza), f(n.para));
            n.suena = k0 < k1 && !n.acabado;
            if n.suena && (k0 > 0 || k1 < B) {
                n.sal = CALLADO;
            }
            if n.empieza.is_finite() && k1 < B && !n.acabado {
                n.acabado = true;
                self.acabados.push(i);
            }
            if !n.suena {
                k0 = k1;
            }
        }
        match &mut n.q {
            Que::Salida | Que::Junta => (n.sal, n.suena) = (e, hay),
            Que::Parte => (n.sal, n.suena, n.mono) = (e, hay, false),
            Que::Ganancia => {
                n.suena = hay;
                if hay {
                    if let Ok(g) = pv[0] {
                        n.suena = g != 0.0;
                        for c in 0..if mono { 1 } else { 2 } {
                            n.sal[c].iter_mut().zip(&e[c]).for_each(|(o, x)| *o = x * g);
                        }
                    } else {
                        for c in 0..if mono { 1 } else { 2 } {
                            (0..B).for_each(|k| n.sal[c][k] = e[c][k] * pr(0, k));
                        }
                    }
                    if mono {
                        n.sal[1] = n.sal[0];
                    }
                }
            }
            Que::Constante => {
                for k in k0..k1 {
                    n.sal[0][k] = pr(0, k);
                }
                n.sal[1] = n.sal[0];
                n.mono = true;
            }
            Que::Oscilador { clase, fase, tabla, tri } => {
                n.mono = true;
                let det = |k: usize| if fijo(1) && pr(1, 0) == 0.0 { 1.0 } else { exp2(pr(1, k) / 1200.0) };
                let d0 = det(0);
                for k in k0..k1 {
                    let f = pr(0, k) * if fijo(1) { d0 } else { det(k) };
                    let dt = (f / hz).clamp(-0.5, 0.5);
                    let p = *fase as f32;
                    // los saltos, redondeados para que no suenen a lata (polyBLEP)
                    let blep = |mut t: f32| {
                        let d = dt.abs().max(1e-9);
                        if t < d {
                            t /= d;
                            t + t - t * t - 1.0
                        } else if t > 1.0 - d {
                            t = (t - 1.0) / d;
                            t * t + t + t + 1.0
                        } else {
                            0.0
                        }
                    };
                    let cuadra = |p: f32| {
                        let q = if p < 0.5 { p + 0.5 } else { p - 0.5 };
                        (if p < 0.5 { 1.0 } else { -1.0 }) + blep(p) - blep(q)
                    };
                    n.sal[0][k] = match clase {
                        0 => seno64(*fase * core::f64::consts::TAU) as f32,
                        1 => cuadra(p),
                        2 => {
                            let q = if p < 0.5 { p + 0.5 } else { p - 0.5 };
                            2.0 * q - 1.0 - blep(q)
                        }
                        3 => {
                            let q = p + 0.25;
                            let q = q - q.floor_();
                            *tri = 0.0;
                            1.0 - 4.0 * (q - 0.5).abs()
                        }
                        _ => if tabla.is_empty() { 0.0 } else { lee_vuelta(tabla, *fase * tabla.len() as f64) },
                    };
                    *fase += dt as f64;
                    *fase -= if *fase >= 1.0 { 1.0 } else if *fase < 0.0 { -1.0 } else { 0.0 };
                }
                n.sal[1] = n.sal[0];
            }
            Que::Trozo { d, pos, bucle, ini, fin, queda, listo, .. } => {
                if !*listo {
                    k0 = k1;
                    n.suena = false;
                }
                let l = d.c.first().map_or(0, |c| c.len()) as f64;
                n.mono = d.c.len() < 2;
                let (a, b) = if *bucle && *fin > *ini { (*ini * d.hz as f64, (*fin * d.hz as f64).min(l)) } else { (0.0, l) };
                let mut acaba = l == 0.0 && *listo && n.suena;
                for k in k0..k1 {
                    if acaba {
                        break;
                    }
                    let paso = (pr(0, k) * if fijo(1) && pr(1, 0) == 0.0 { 1.0 } else { exp2(pr(1, k) / 1200.0) }) as f64;
                    n.sal[0][k] = lee_bucle(&d.c[0], *pos, *bucle, a, b);
                    if d.c.len() > 1 {
                        n.sal[1][k] = lee_bucle(&d.c[1], *pos, *bucle, a, b);
                    }
                    *pos += paso * (d.hz / hz) as f64;
                    if *bucle && b > a {
                        if *pos >= b && paso > 0.0 {
                            *pos = a + (*pos - a) % (b - a);
                        } else if *pos < a && paso < 0.0 {
                            *pos += b - a;
                        }
                    }
                    *queda -= paso.abs() / hz as f64;
                    acaba = *queda <= 0.0 || !*bucle && (*pos >= l || *pos < 0.0);
                    if acaba {
                        for q in k + 1..B {
                            (n.sal[0][q], n.sal[1][q]) = (0.0, 0.0);
                        }
                    }
                }
                if acaba && !n.acabado {
                    n.acabado = true;
                    self.acabados.push(i);
                }
                if n.mono {
                    n.sal[1] = n.sal[0];
                }
            }
            Que::Filtro { clase, z } => {
                n.cola = if hay { 64 } else { n.cola.saturating_sub(1) };
                n.suena = n.cola > 0;
                if n.suena {
                    let quieto = (0..4).all(fijo);
                    let mut q = biquad(*clase, pr(0, 0) * exp2(pr(1, 0) / 1200.0), pr(2, 0), pr(3, 0), hz);
                    for k in 0..B {
                        if !quieto && k % 8 == 0 {
                            q = biquad(*clase, pr(0, k) * exp2(pr(1, k) / 1200.0), pr(2, k), pr(3, k), hz);
                        }
                        for c in 0..if mono && z[0] == z[1] { 1 } else { 2 } {
                            let (x, w) = (if hay { e[c][k] } else { 0.0 }, &mut z[c]);
                            let y = q[0] * x + q[1] * w[0] + q[2] * w[1] - q[3] * w[2] - q[4] * w[3];
                            let y = if y.abs() < 1e-20 { 0.0 } else { y };
                            *w = [x, w[0], y, w[2]];
                            n.sal[c][k] = y;
                        }
                        if mono && (z[0] == z[1] || k == 0) {
                            z[1] = z[0];
                            n.sal[1][k] = n.sal[0][k];
                        }
                    }
                }
            }
            Que::Iir { b, a, x, y } => {
                n.cola = if hay { 256 } else { n.cola.saturating_sub(1) };
                n.suena = n.cola > 0;
                if n.suena {
                    for c in 0..2 {
                        x[c].resize(b.len(), 0.0);
                        y[c].resize(a.len(), 0.0);
                        for k in 0..B {
                            x[c].rotate_right(1);
                            x[c][0] = if hay { e[c][k] } else { 0.0 };
                            let v = b.iter().zip(&x[c]).map(|(p, q)| p * q).sum::<f32>() - a[1..].iter().zip(&y[c]).map(|(p, q)| p * q).sum::<f32>();
                            y[c].rotate_right(1);
                            y[c][0] = v;
                            n.sal[c][k] = v;
                        }
                    }
                }
            }
            Que::Analiza { v, p, .. } => {
                (n.sal, n.suena) = (e, hay);
                let l = v.len();
                for k in 0..B {
                    v[*p] = if hay { (e[0][k] + e[1][k]) * 0.5 } else { 0.0 };
                    *p = (*p + 1) % l;
                }
            }
            Que::Reparte => {
                n.suena = hay;
                n.mono = false;
                if hay {
                    for k in 0..B {
                        let x = pr(0, k).clamp(-1.0, 1.0);
                        let (l, r) = (e[0][k], e[1][k]);
                        let a = if mono { (x + 1.0) * 0.5 } else if x <= 0.0 { x + 1.0 } else { x } * core::f32::consts::FRAC_PI_2;
                        let (gl, gr) = (coseno(a), seno(a));
                        (n.sal[0][k], n.sal[1][k]) = if mono { (l * gl, l * gr) } else if x <= 0.0 { (l + r * gl, r * gr) } else { (l * gl, r + l * gr) };
                    }
                }
            }
            Que::Retraso { v, p } => {
                let l = v[0].len();
                n.cola = if hay { (l / B) as u32 + 1 } else { n.cola.saturating_sub(1) };
                n.mono = false;
                for c in 0..2 {
                    for k in 0..B {
                        v[c][(*p + k) % l] = if hay { e[c][k] } else { 0.0 };
                    }
                }
                if !primero {
                    n.suena = n.cola > 0;
                    if n.suena {
                        for k in 0..B {
                            let d = (pr(0, k) as f64 * hz as f64).clamp(0.0, (l - B - 1) as f64);
                            for c in 0..2 {
                                n.sal[c][k] = lee_vuelta(&v[c], (*p + k) as f64 + l as f64 - d);
                            }
                        }
                    }
                }
                *p = (*p + B) % l;
            }
            Que::Comprime { env, red, v, p } => {
                n.cola = if hay { 32 } else { n.cola.saturating_sub(1) };
                n.suena = n.cola > 0;
                let (um, rod, ra) = (pr(0, 0), pr(1, 0).max(0.0), pr(2, 0).max(1.0));
                // ganancia (en dB) para un nivel dado
                let curva = |x: f32| {
                    let d = x - um;
                    if d <= 0.0 { x } else if d < rod && rod > 0.0 { x + (1.0 / ra - 1.0) * d * d / (2.0 * rod) } else { um + rod + (1.0 / ra - 1.0) * rod * 0.5 + (d - rod) / ra }
                };
                let sube = db(-curva(0.0) * 0.6);
                let co = |s: f32| exp2(-core::f32::consts::LOG2_E / (s.max(0.0005) * hz));
                let (at, rel) = (co(pr(3, 0)), co(pr(4, 0)));
                let l = v[0].len();
                for k in 0..B {
                    let (a, b) = if hay { (e[0][k], e[1][k]) } else { (0.0, 0.0) };
                    let x = a_db(a.abs().max(b.abs()));
                    let g = if x > um { db(curva(x) - x) } else { 1.0 };
                    let c = if g < *env { at } else { rel };
                    *env = g + (*env - g) * c;
                    (n.sal[0][k], n.sal[1][k]) = (v[0][*p] * *env * sube, v[1][*p] * *env * sube);
                    (v[0][*p], v[1][*p]) = (a, b);
                    *p = (*p + 1) % l;
                }
                *red = a_db(*env);
            }
            Que::Curva { c, .. } => {
                n.suena = hay;
                if hay {
                    let m = c.len();
                    for q in 0..2 {
                        for k in 0..B {
                            n.sal[q][k] = if m == 0 { e[q][k] } else { lee(c, ((e[q][k].clamp(-1.0, 1.0) + 1.0) * 0.5 * (m - 1) as f32) as f64) };
                        }
                    }
                }
            }
            Que::Sala { t, .. } => {
                let largo = t.iter().map(|x| x.0.h.len() + x.1.as_ref().map_or(0, |y| y.h.len() * 1024 / B)).max().unwrap_or(0) as u32 + 16;
                n.cola = if hay { largo } else { n.cola.saturating_sub(1) };
                n.suena = n.cola > 0 && !t.is_empty();
                n.mono = false;
                if n.suena {
                    let e = if hay { e } else { CALLADO };
                    // una respuesta por canal (o la misma para los dos)
                    let un = t.len() < 2;
                    for c in 0..2 {
                        if un && c == 1 {
                            n.sal[1] = n.sal[0];
                            break;
                        }
                        let m: [f32; B] = core::array::from_fn(|k| if un { (e[0][k] + e[1][k]) * 0.5 } else { e[c][k] });
                        let (a, b) = &mut t[c];
                        a.mete(&m);
                        n.sal[c].copy_from_slice(&a.sal);
                        if let Some(b) = b {
                            let p = b.ent.len();
                            (0..B).for_each(|k| n.sal[c][k] += b.sal[p + k]);
                            b.mete(&m);
                        }
                    }
                }
            }
            Que::Entra { cola, p, vacio } => {
                let q = cola[0].len() - *p;
                n.mono = false;
                // si se queda sin nada, espera a tener un poco antes de seguir
                if q < B || *vacio > 0 && q < 4 * B {
                    *vacio = 1;
                    n.suena = false;
                } else {
                    *vacio = 0;
                    n.suena = true;
                    for c in 0..2 {
                        n.sal[c].copy_from_slice(&cola[c][*p..*p + B]);
                    }
                    *p += B;
                }
            }
            Que::Saca { cola } => {
                (n.sal, n.suena) = (e, hay);
                for c in 0..2 {
                    if hay { cola[c].extend_from_slice(&e[c]) } else { cola[c].extend_from_slice(&CALLADO[0]) }
                    if cola[c].len() > 20 * hz as usize {
                        cola[c].drain(..hz as usize);
                    }
                }
            }
        }
        n.bloque = ahora;
        n.haciendo = false;
        self.hondo -= 1;
        self.v[i as usize] = Some(n);
    }
    /// Suma lo que entra. Con `aparte`, cada entrada va a su canal.
    fn junta(&mut self, ent: &[(u32, u8, u8)], t0: f64, aparte: bool) -> (Bloque, bool, bool) {
        let (mut r, mut hay, mut mono) = (CALLADO, false, true);
        for (a, sale, entra) in ent {
            self.haz(*a, t0);
            let Some(Some(x)) = self.v.get(*a as usize) else { continue };
            if !x.suena {
                continue;
            }
            let (x0, x1) = if *sale == 255 { (&x.sal[0], &x.sal[1]) } else { (&x.sal[(*sale as usize).min(1)], &x.sal[(*sale as usize).min(1)]) };
            if aparte && *entra != 255 {
                r[(*entra as usize).min(1)].iter_mut().zip(x0).for_each(|(o, v)| *o += v);
                mono = false;
            } else {
                r[0].iter_mut().zip(x0).for_each(|(o, v)| *o += v);
                r[1].iter_mut().zip(x1).for_each(|(o, v)| *o += v);
                mono &= x.mono || *sale != 255;
            }
            hay = true;
        }
        (r, hay, mono)
    }
}
trait Suelo {
    fn floor_(self) -> Self;
}
impl Suelo for f32 {
    fn floor_(self) -> f32 {
        let t = self as i32 as f32;
        if t > self { t - 1.0 } else { t }
    }
}
fn lee(v: &[f32], p: f64) -> f32 {
    let i = p as usize;
    let a = v.get(i).copied().unwrap_or(0.0);
    let b = v.get(i + 1).copied().unwrap_or(a);
    a + (b - a) * (p - i as f64) as f32
}
fn lee_vuelta(v: &[f32], p: f64) -> f32 {
    let i = p as usize;
    let a = v[i % v.len()];
    a + (v[(i + 1) % v.len()] - a) * (p - i as f64) as f32
}
fn lee_bucle(v: &[f32], p: f64, bucle: bool, a: f64, b: f64) -> f32 {
    if p < 0.0 {
        return 0.0;
    }
    let i = p as usize;
    let x = v.get(i).copied().unwrap_or(0.0);
    let j = if bucle && (i + 1) as f64 >= b { a as usize } else { i + 1 };
    let y = v.get(j).copied().unwrap_or(if bucle { x } else { 0.0 });
    x + (y - x) * (p - i as f64) as f32
}
/// Los números de un filtro de dos polos (b0, b1, b2, a1, a2), como los define Web Audio.
fn biquad(clase: u32, f: f32, q: f32, g: f32, hz: f32) -> [f32; 5] {
    let f = f.clamp(0.0, hz * 0.4999);
    let w = core::f32::consts::TAU * f / hz;
    let (s, c) = (seno(w), coseno(w));
    let a = potencia(10.0, g / 40.0);
    let ql = db(q);
    let al = s / (2.0 * if clase < 2 { ql } else { q.max(0.0001) });
    let als = s / 2.0 * 1.414_213_5;
    let r = a.raiz();
    let (b, d) = match clase {
        0 => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]),
        1 => ([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]),
        2 => ([al, 0.0, -al], [1.0 + al, -2.0 * c, 1.0 - al]),
        3 => ([a * (a + 1.0 - (a - 1.0) * c + 2.0 * r * als), 2.0 * a * (a - 1.0 - (a + 1.0) * c), a * (a + 1.0 - (a - 1.0) * c - 2.0 * r * als)], [a + 1.0 + (a - 1.0) * c + 2.0 * r * als, -2.0 * (a - 1.0 + (a + 1.0) * c), a + 1.0 + (a - 1.0) * c - 2.0 * r * als]),
        4 => ([a * (a + 1.0 + (a - 1.0) * c + 2.0 * r * als), -2.0 * a * (a - 1.0 + (a + 1.0) * c), a * (a + 1.0 + (a - 1.0) * c - 2.0 * r * als)], [a + 1.0 - (a - 1.0) * c + 2.0 * r * als, 2.0 * (a - 1.0 - (a + 1.0) * c), a + 1.0 - (a - 1.0) * c - 2.0 * r * als]),
        5 => ([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a]),
        6 => ([1.0, -2.0 * c, 1.0], [1.0 + al, -2.0 * c, 1.0 - al]),
        _ => ([1.0 - al, -2.0 * c, 1.0 + al], [1.0 + al, -2.0 * c, 1.0 - al]),
    };
    [b[0] / d[0], b[1] / d[0], b[2] / d[0], d[1] / d[0], d[2] / d[0]]
}
/// Cuánto deja pasar un filtro a una frecuencia (para dibujar su curva).
pub fn respuesta(clase: u32, p: [f32; 4], hz: f32, f: f32) -> (f32, f32) {
    let q = biquad(clase, p[0] * exp2(p[1] / 1200.0), p[2], p[3], hz);
    let w = core::f32::consts::TAU * f / hz;
    let (c1, s1, c2, s2) = (coseno(w), -seno(w), coseno(2.0 * w), -seno(2.0 * w));
    let (nr, ni) = (q[0] + q[1] * c1 + q[2] * c2, q[1] * s1 + q[2] * s2);
    let (dr, di) = (1.0 + q[3] * c1 + q[4] * c2, q[3] * s1 + q[4] * s2);
    (hipot(nr, ni) / hipot(dr, di), atan2(ni, nr) - atan2(di, dr))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    extern crate std;
    // una cadena más larga que el tope no puede agotar la pila que el lanzador da al hilo de sonido (4 MB)
    #[test]
    fn cadena_larga() {
        let h = std::thread::Builder::new().stack_size(4 << 20).spawn(|| {
            let mut s = Sonido::nuevo(48000.0);
            let c = s.nodo(t::CONSTANTE, 0.0);
            s.empieza(c, 0.0, 0.0, 0.0);
            let mut p = c;
            for _ in 0..1000 {
                let g = s.nodo(t::GANANCIA, 0.0);
                s.une(p, 255, g, 255, -1);
                p = g;
            }
            s.une(p, 255, 0, 255, -1);
            for _ in 0..4 {
                s.haz(0, 0.0);
                s.n += 1;
            }
            assert_eq!(s.hondo, 0);
        });
        h.unwrap().join().unwrap();
    }
}
