//! El dibujo de <canvas>: las órdenes de CanvasRenderingContext2D sobre el pincel.
use crate::base::*;
use crate::camino::*;
use crate::css::{Decl, declara, trocea};
use crate::doc::*;
use crate::pinta::*;
use crate::props::*;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone)]
enum Tinta {
    Color(Color),
    Grad(Rc<Grad>),
    /// Imagen, cómo se repite (0 todo, 1 a lo ancho, 2 a lo alto, 3 no) y su matriz.
    Trama(u32, u8, Af),
}
#[derive(Clone)]
struct Estado {
    m: Af,
    f: Tinta,
    s: Tinta,
    alfa: f32,
    modo: Modo,
    pl: Pluma,
    som: (Color, f32, f32, f32),
    letra: Rc<Estilo>,
    sep: f32,
    alinea: u8,
    base: u8,
    suave: bool,
    filtro: Rc<[Filtro]>,
    lim: Option<Ent4>,
    rec: Vec<Recorte>,
}
pub struct Ctx {
    /// El lienzo donde pinta.
    pub mapa: u32,
    e: Estado,
    pila: Vec<Estado>,
    /// El trazado en marcha, ya en puntos del lienzo.
    c: Camino,
    otros: Vec<Camino>,
}
/// Las órdenes, con el número que usa JavaScript.
pub mod o {
    pub const GUARDA: u32 = 0;
    pub const REPONE: u32 = 1;
    pub const ESCALA: u32 = 2;
    pub const GIRA: u32 = 3;
    pub const MUEVE: u32 = 4;
    pub const MULTIPLICA: u32 = 5;
    pub const MATRIZ: u32 = 6;
    pub const EMPIEZA: u32 = 10;
    pub const CIERRA: u32 = 11;
    pub const VE: u32 = 12;
    pub const LINEA: u32 = 13;
    pub const CUAD: u32 = 14;
    pub const CUBICA: u32 = 15;
    pub const ARCOA: u32 = 16;
    pub const RECT: u32 = 17;
    pub const ARCO: u32 = 18;
    pub const ELIPSE: u32 = 19;
    pub const REDONDO: u32 = 20;
    pub const SVG: u32 = 21;
    pub const APARTA: u32 = 22;
    pub const RECUPERA: u32 = 23;
    pub const RELLENA: u32 = 30;
    pub const TRAZA: u32 = 31;
    pub const RECORTA: u32 = 32;
    pub const FRECT: u32 = 33;
    pub const SRECT: u32 = 34;
    pub const BORRA: u32 = 35;
    pub const EN_CAMINO: u32 = 36;
    pub const EN_TRAZO: u32 = 37;
    pub const COLOR_F: u32 = 50;
    pub const COLOR_S: u32 = 51;
    pub const GRAD_F: u32 = 52;
    pub const GRAD_S: u32 = 53;
    pub const ALFA: u32 = 54;
    pub const MODO: u32 = 55;
    pub const ANCHO: u32 = 56;
    pub const PUNTA: u32 = 57;
    pub const JUNTA: u32 = 58;
    pub const PICO: u32 = 59;
    pub const RAYAS: u32 = 60;
    pub const DESFASE: u32 = 61;
    pub const SOM_COLOR: u32 = 62;
    pub const SOM_BLUR: u32 = 63;
    pub const SOM_X: u32 = 64;
    pub const SOM_Y: u32 = 65;
    pub const LETRA: u32 = 66;
    pub const ALINEA: u32 = 67;
    pub const BASE: u32 = 68;
    pub const SUAVE: u32 = 69;
    pub const FILTRO: u32 = 70;
    pub const SEP: u32 = 71;
    pub const TRAMA_F: u32 = 72;
    pub const TRAMA_S: u32 = 73;
    pub const TEXTO_F: u32 = 80;
    pub const TEXTO_S: u32 = 81;
    pub const MIDE: u32 = 82;
    pub const IMAGEN: u32 = 90;
}
fn cx0() -> Cx { Cx { em: 10.0, rem: 16.0, vw: 0.0, vh: 0.0, lh: 12.0, color: 0xff00_0000 } }
impl Estado {
    fn nuevo(letra: Rc<Estilo>) -> Estado {
        Estado {
            m: Af::ID,
            f: Tinta::Color(0xff00_0000),
            s: Tinta::Color(0xff00_0000),
            alfa: 1.0,
            modo: Modo::Encima,
            pl: Pluma::default(),
            som: (0, 0.0, 0.0, 0.0),
            letra,
            sep: 0.0,
            alinea: 0,
            base: 0,
            suave: true,
            filtro: [].into(),
            lim: None,
            rec: Vec::new(),
        }
    }
}
/// Lo que se va a dibujar, en puntos del lienzo.
enum Que<'a> {
    Rect(Caj),
    Camino(&'a [Quebrada], bool),
    Trazo(&'a [Quebrada], &'a Pluma),
    Texto(&'a str, f32, f32, Af),
    Imagen(Rc<Lienzo>, Caj, Caj, bool),
}
impl Documento {
    pub fn ctx_nuevo(&mut self, mapa: u32) -> u32 {
        let l = self.letra_ctx("10px sans-serif").unwrap_or_default();
        let x = Ctx { mapa, e: Estado::nuevo(l), pila: Vec::new(), c: Camino::default(), otros: Vec::new() };
        if let Some(k) = self.ctx_libres.pop() {
            self.ctxs[k as usize] = x;
            return k;
        }
        self.ctxs.push(x);
        self.ctxs.len() as u32 - 1
    }
    /// Cambia el tamaño de un lienzo: queda en blanco y con todo como al principio.
    pub fn lienzo_mide(&mut self, mapa: u32, w: i32, h: i32) {
        let (w, h) = (w.clamp(0, 8192), h.clamp(0, 8192));
        let Some(m) = self.mapas.get_mut(mapa as usize) else { return };
        let l = Rc::make_mut(&mut m.l);
        if (l.w, l.h) == (w, h) {
            l.px.fill(0);
        } else {
            *l = Lienzo::nuevo(Ent4::n(0, 0, w, h));
        }
        (m.w, m.h) = (w as f32, h as f32);
        self.toca_mapa(mapa);
        let letra = self.letra_ctx("10px sans-serif").unwrap_or_default();
        for c in self.ctxs.iter_mut().filter(|c| c.mapa == mapa) {
            c.e = Estado::nuevo(letra.clone());
            c.pila.clear();
            c.c = Camino::default();
        }
    }
    pub fn toca_mapa(&mut self, m: u32) {
        if let Some(x) = self.mapas.get_mut(m as usize) {
            x.ver = x.ver.wrapping_add(1);
            if !self.tocados.contains(&m) {
                self.tocados.push(m);
            }
        }
    }
    fn letra_ctx(&mut self, s: &str) -> Option<Rc<Estilo>> {
        if let Some(e) = self.letras_ctx.get(s) {
            return Some(e.clone());
        }
        let mut v: Vec<Decl> = Vec::new();
        declara(&mut self.d.at, "font", s, false, &mut v);
        if v.is_empty() {
            return None;
        }
        let p = Rc::new(Estilo { tam: 10.0, ..Estilo::default() });
        let mut e = (*p).clone();
        let l: Vec<&Decl> = v.iter().collect();
        self.c.aplica(&mut self.d, &mut e, &p, &l);
        let e = Rc::new(e);
        if self.letras_ctx.len() > 200 {
            self.letras_ctx.clear();
        }
        self.letras_ctx.insert(s.into(), e.clone());
        Some(e)
    }
    /// Un color escrito en CSS (lo usan los degradados del canvas).
    pub fn color_css(&self, s: &str) -> Option<Color> { color(&trocea(s.trim()), &cx0()) }
    pub fn ctx(&mut self, n: u32, op: u32, a: &[f64], s: &str) -> f64 {
        let Some(mut c) = self.ctxs.get_mut(n as usize).map(|c| core::mem::replace(c, Ctx { mapa: 0, e: c.e.clone(), pila: Vec::new(), c: Camino::default(), otros: Vec::new() })) else { return 0.0 };
        let r = self.ctx_(&mut c, op, a, s);
        self.ctxs[n as usize] = c;
        r
    }
    fn ctx_(&mut self, c: &mut Ctx, op: u32, a: &[f64], s: &str) -> f64 {
        let v = |k: usize| a.get(k).copied().unwrap_or(0.0) as f32;
        let bien = |n: usize| a.len() >= n && a[..n].iter().all(|x| x.is_finite());
        let e = &mut c.e;
        // el punto donde va el trazado, para las curvas que siguen desde él
        let junta = |c: &mut Camino, m: &Af, f: &mut dyn FnMut(&mut Camino)| {
            let mut t = Camino::default();
            let con = !c.vacio();
            if con {
                if let Some(i) = m.inversa() {
                    let p = i.punto(c.fin[0], c.fin[1]);
                    t.mueve(p[0], p[1]);
                } else {
                    return;
                }
            }
            f(&mut t);
            if con {
                t.t.remove(0);
            }
            let ini = c.ini;
            c.anade(&t, m);
            if con {
                c.ini = ini;
            }
        };
        match op {
            o::GUARDA => {
                let e = c.e.clone();
                c.pila.push(e);
            }
            o::REPONE => if let Some(e) = c.pila.pop() { c.e = e },
            o::ESCALA if bien(2) => e.m = e.m.por(&Af::escala(v(0), v(1))),
            o::GIRA if bien(1) => e.m = e.m.por(&Af::gira(v(0))),
            o::MUEVE if bien(2) => e.m = e.m.por(&Af::mueve(v(0), v(1))),
            o::MULTIPLICA if bien(6) => e.m = e.m.por(&Af([v(0), v(1), v(2), v(3), v(4), v(5)])),
            o::MATRIZ if bien(6) => e.m = Af([v(0), v(1), v(2), v(3), v(4), v(5)]),
            o::EMPIEZA => c.c = Camino { t: { let mut t = core::mem::take(&mut c.c.t); t.clear(); t }, ..Camino::default() },
            o::CIERRA => c.c.cierra(),
            o::VE if bien(2) => {
                let p = e.m.punto(v(0), v(1));
                c.c.mueve(p[0], p[1]);
            }
            o::LINEA if bien(2) => {
                let p = e.m.punto(v(0), v(1));
                c.c.linea(p[0], p[1]);
            }
            o::CUAD if bien(4) => {
                let (p, q) = (e.m.punto(v(0), v(1)), e.m.punto(v(2), v(3)));
                c.c.cuad(p[0], p[1], q[0], q[1]);
            }
            o::CUBICA if bien(6) => {
                let (p, q, r) = (e.m.punto(v(0), v(1)), e.m.punto(v(2), v(3)), e.m.punto(v(4), v(5)));
                c.c.cubica(p[0], p[1], q[0], q[1], r[0], r[1]);
            }
            o::ARCOA if bien(5) => {
                if c.c.vacio() {
                    let p = e.m.punto(v(0), v(1));
                    c.c.mueve(p[0], p[1]);
                }
                junta(&mut c.c, &e.m, &mut |t| t.arco_a(v(0), v(1), v(2), v(3), v(4)));
            }
            o::RECT if bien(4) => {
                let mut t = Camino::default();
                t.rect(v(0), v(1), v(2), v(3));
                c.c.anade(&t, &e.m);
            }
            o::ARCO if bien(5) && v(2) >= 0.0 => junta(&mut c.c, &e.m, &mut |t| t.elipse(v(0), v(1), v(2), v(2), 0.0, v(3), v(4), v(5) != 0.0)),
            o::ELIPSE if bien(7) && v(2) >= 0.0 && v(3) >= 0.0 => junta(&mut c.c, &e.m, &mut |t| t.elipse(v(0), v(1), v(2), v(3), v(4), v(5), v(6), v(7) != 0.0)),
            o::REDONDO if bien(4) => {
                let (mut x, mut y, mut w, mut h) = (v(0), v(1), v(2), v(3));
                if w < 0.0 {
                    (x, w) = (x + w, -w);
                }
                if h < 0.0 {
                    (y, h) = (y + h, -h);
                }
                let r = match a.len() {
                    0..=4 => [0.0; 4],
                    5 => [v(4); 4],
                    6 => [v(4), v(5), v(4), v(5)],
                    7 => [v(4), v(5), v(6), v(5)],
                    _ => [v(4), v(5), v(6), v(7)],
                };
                let mut t = Camino::default();
                t.redondo(Caj::n(x, y, w, h), r.map(|x| x.max(0.0)));
                c.c.anade(&t, &e.m);
            }
            o::SVG => c.c.anade(&de_svg(s), &e.m),
            o::APARTA => c.otros.push(core::mem::take(&mut c.c)),
            o::RECUPERA => c.c = c.otros.pop().unwrap_or_default(),
            o::RELLENA => {
                let q = c.c.quebradas(&Af::ID);
                let t = c.e.f.clone();
                self.dibuja(c, Que::Camino(&q, v(0) != 0.0), &t);
            }
            o::TRAZA => {
                let q = c.c.quebradas(&Af::ID);
                let t = c.e.s.clone();
                let pl = c.pluma();
                self.dibuja(c, Que::Trazo(&q, &pl), &t);
            }
            o::RECORTA => {
                let q = c.c.quebradas(&Af::ID);
                let todo = self.mapas.get(c.mapa as usize).map(|m| m.l.caja()).unwrap_or_default();
                let lim = c.e.lim.unwrap_or(todo);
                // un rectángulo en puntos justos no necesita máscara
                if let [l] = &q[..] && (l.p.len() == 4 || l.p.len() == 5 && l.p[4] == l.p[0]) {
                    let p = &l.p;
                    let justo = |v: f32| (v - v.redondo()).abs() < 0.01;
                    let recto = (p[0][1] == p[1][1] && p[1][0] == p[2][0] && p[2][1] == p[3][1] && p[3][0] == p[0][0]) || (p[0][0] == p[1][0] && p[1][1] == p[2][1] && p[2][0] == p[3][0] && p[3][1] == p[0][1]);
                    if recto && p.iter().all(|p| justo(p[0]) && justo(p[1])) {
                        let r = caja_de(&q);
                        c.e.lim = Some(lim.corta(&r));
                        return 0.0;
                    }
                }
                self.pin2.empieza(Lienzo { px: Vec::new(), w: todo.x1, h: todo.y1, ox: 0, oy: 0 }, lim);
                let m = self.pin2.mascara(&q, v(0) != 0.0);
                if let Recorte::Mascara { r, .. } = &m {
                    c.e.lim = Some(lim.corta(r));
                }
                c.e.rec.push(m);
            }
            o::FRECT if bien(4) => {
                let t = c.e.f.clone();
                let r = Caj::n(v(0).min(v(0) + v(2)), v(1).min(v(1) + v(3)), v(2).abs(), v(3).abs());
                if c.e.m.recta() {
                    let r = c.e.m.caja(r);
                    self.dibuja(c, Que::Rect(r), &t);
                } else {
                    let mut p = Camino::default();
                    p.rect(r.x, r.y, r.w, r.h);
                    let q = p.quebradas(&c.e.m);
                    self.dibuja(c, Que::Camino(&q, false), &t);
                }
            }
            o::SRECT if bien(4) => {
                let t = c.e.s.clone();
                let mut p = Camino::default();
                p.rect(v(0), v(1), v(2), v(3));
                let q = p.quebradas(&c.e.m);
                let pl = c.pluma();
                self.dibuja(c, Que::Trazo(&q, &pl), &t);
            }
            o::BORRA if bien(4) => {
                let r = Caj::n(v(0).min(v(0) + v(2)), v(1).min(v(1) + v(3)), v(2).abs(), v(3).abs());
                let Some(l) = self.saca(c.mapa) else { return 0.0 };
                self.abre(c, l);
                if c.e.m.recta() {
                    self.pin2.borra(c.e.m.caja(r));
                } else {
                    let mut p = Camino::default();
                    p.rect(r.x, r.y, r.w, r.h);
                    let q = p.quebradas(&c.e.m);
                    self.pin2.modo = Modo::Copia;
                    self.pin2.relleno(&q, false, &Pintura::Color(0));
                }
                self.cierra(c.mapa);
            }
            o::EN_CAMINO if bien(2) => return crate::lista::dentro(&c.c.quebradas(&Af::ID), v(0), v(1)) as u32 as f64,
            o::EN_TRAZO if bien(2) => {
                let g = (c.pluma().ancho / 2.0).max(0.5);
                for q in c.c.quebradas(&Af::ID) {
                    let n = q.p.len();
                    for k in 0..if q.cerrada { n } else { n.saturating_sub(1) } {
                        let (p, r) = (q.p[k], q.p[(k + 1) % n]);
                        let d = [r[0] - p[0], r[1] - p[1]];
                        let l = d[0] * d[0] + d[1] * d[1];
                        let t = if l > 0.0 { (((v(0) - p[0]) * d[0] + (v(1) - p[1]) * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
                        if hipot(p[0] + d[0] * t - v(0), p[1] + d[1] * t - v(1)) <= g {
                            return 1.0;
                        }
                    }
                }
            }
            o::COLOR_F | o::COLOR_S => {
                let Some(x) = color(&trocea(s.trim()), &cx0()) else { return 0.0 };
                let x = if x == ACTUAL { 0xff00_0000 } else { x };
                if op == o::COLOR_F { e.f = Tinta::Color(x) } else { e.s = Tinta::Color(x) }
                return x as f64;
            }
            // tipo (0 lineal, 1 circular, 2 cónico), seis medidas y pares de sitio y color
            o::GRAD_F | o::GRAD_S if a.len() >= 7 => {
                let mut p: Vec<(f32, Color)> = a[7..].chunks_exact(2).map(|x| (x[0] as f32, x[1] as u32)).collect();
                p.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
                let f = match a[0] as u32 {
                    0 => Forma::Lineal([v(1), v(2)], [v(3), v(4)]),
                    1 => Forma::Circulos([v(1), v(2)], v(3), [v(4), v(5)], v(6)),
                    _ => Forma::Conico([v(2), v(3)], v(1) + PI / 2.0),
                };
                let g = Tinta::Grad(Rc::new(Grad { f, p, repite: false }));
                if op == o::GRAD_F { e.f = g } else { e.s = g }
            }
            o::TRAMA_F | o::TRAMA_S if a.len() >= 2 => {
                let m = if a.len() >= 8 { Af([v(2), v(3), v(4), v(5), v(6), v(7)]) } else { Af::ID };
                let g = Tinta::Trama(a[0] as u32, a[1] as u8, m);
                if op == o::TRAMA_F { e.f = g } else { e.s = g }
            }
            o::ALFA if bien(1) && (0.0..=1.0).contains(&v(0)) => e.alfa = v(0),
            o::MODO => e.modo = Modo::de(s),
            o::ANCHO if bien(1) && v(0) > 0.0 => e.pl.ancho = v(0),
            o::PUNTA => e.pl.punta = [Punta::Corta, Punta::Redonda, Punta::Cuadrada][(v(0) as usize).min(2)],
            o::JUNTA => e.pl.junta = [Junta::Pico, Junta::Redonda, Junta::Bisel][(v(0) as usize).min(2)],
            o::PICO if bien(1) && v(0) > 0.0 => e.pl.pico = v(0),
            o::RAYAS => if a.iter().all(|x| x.is_finite() && *x >= 0.0) {
                e.pl.rayas = a.iter().map(|x| *x as f32).collect();
                if a.len() % 2 == 1 {
                    e.pl.rayas.extend(a.iter().map(|x| *x as f32));
                }
                if e.pl.rayas.iter().sum::<f32>() <= 0.0 {
                    e.pl.rayas.clear();
                }
            },
            o::DESFASE if bien(1) => e.pl.desfase = v(0),
            o::SOM_COLOR => if let Some(x) = color(&trocea(s.trim()), &cx0()) { e.som.0 = if x == ACTUAL { 0xff00_0000 } else { x } },
            o::SOM_BLUR if bien(1) && v(0) >= 0.0 => e.som.1 = v(0),
            o::SOM_X if bien(1) => e.som.2 = v(0),
            o::SOM_Y if bien(1) => e.som.3 = v(0),
            o::LETRA => {
                if let Some(x) = self.letra_ctx(s) {
                    c.e.letra = x;
                    return 1.0;
                }
            }
            o::ALINEA => e.alinea = v(0) as u8,
            o::BASE => e.base = v(0) as u8,
            o::SUAVE => e.suave = v(0) != 0.0,
            o::FILTRO => {
                let mut x = Estilo::default();
                x.pon(P::FiltroR, &trocea(s), &cx0());
                e.filtro = x.filtro.0.iter().cloned().collect();
            }
            o::SEP => e.sep = v(0),
            o::TEXTO_F | o::TEXTO_S if bien(2) => {
                let s: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
                let l = c.e.letra.clone();
                let cara = self.fu.cara(&l.familia, l.peso.0, l.cursiva);
                let w = self.fu.ancho(&cara, &s, l.tam, c.e.sep);
                let (asc, desc, _) = self.fu.medidas(&cara, l.tam);
                let max = a.get(2).map_or(f32::INFINITY, |x| *x as f32);
                let k = if w > max && w > 0.0 { max.max(0.0) / w } else { 1.0 };
                let x = v(0) - match c.e.alinea {
                    1 => w * k / 2.0,
                    2 => w * k,
                    _ => 0.0,
                };
                let y = v(1) + match c.e.base {
                    1 => asc,
                    2 => asc * 0.8,
                    3 => (asc - desc) / 2.0,
                    4 | 5 => -desc,
                    _ => 0.0,
                };
                let m = c.e.m.por(&Af::mueve(x, y)).por(&Af::escala(k, 1.0));
                if op == o::TEXTO_F {
                    let t = c.e.f.clone();
                    self.dibuja(c, Que::Texto(&s, w, asc, m), &t);
                } else {
                    let mut p = Camino::default();
                    let (mut x, mut i) = (0.0, 0);
                    while i < s.len() {
                        let g = self.fu.signo(&cara, &s[i..]);
                        i += s[i..].chars().take(1 + g.mas as usize).map(|c| c.len_utf8()).sum::<usize>();
                        if g.g != 0 {
                            p.anade(&glifo_camino(&self.fu, g.f, g.g, l.tam), &m.por(&Af::mueve(x, 0.0)));
                        }
                        x += g.av * l.tam + if g.av > 0.0 { c.e.sep } else { 0.0 };
                    }
                    let q = p.quebradas(&Af::ID);
                    let pl = c.pluma();
                    let t = c.e.s.clone();
                    self.dibuja(c, Que::Trazo(&q, &pl), &t);
                }
            }
            // 0 ancho, 1 izquierda, 2 derecha, 3 sube, 4 baja, 5 sube la letra, 6 baja la letra
            o::MIDE => {
                let l = c.e.letra.clone();
                let cara = self.fu.cara(&l.familia, l.peso.0, l.cursiva);
                let k = v(0) as u32;
                let w = self.fu.ancho(&cara, s, l.tam, c.e.sep);
                if k == 0 {
                    return w as f64;
                }
                let (asc, desc, _) = self.fu.medidas(&cara, l.tam);
                let dy = match c.e.base {
                    1 => asc,
                    2 => asc * 0.8,
                    3 => (asc - desc) / 2.0,
                    4 | 5 => -desc,
                    _ => 0.0,
                };
                let dx = match c.e.alinea {
                    1 => w / 2.0,
                    2 => w,
                    _ => 0.0,
                };
                if k >= 5 {
                    return if k == 5 { asc - dy } else { desc + dy } as f64;
                }
                let (mut x, mut i) = (0.0, 0);
                let mut r: Option<Caj> = None;
                while i < s.len() {
                    let g = self.fu.signo(&cara, &s[i..]);
                    i += s[i..].chars().take(1 + g.mas as usize).map(|c| c.len_utf8()).sum::<usize>();
                    if g.g != 0 {
                        let p = glifo_camino(&self.fu, g.f, g.g, l.tam);
                        if !p.vacio() {
                            let q = p.caja();
                            let q = Caj::n(q.x + x, q.y, q.w, q.h);
                            r = Some(r.map_or(q, |r| r.une(&q)));
                        }
                    }
                    x += g.av * l.tam + if g.av > 0.0 { c.e.sep } else { 0.0 };
                }
                let r = r.unwrap_or_default();
                return match k {
                    1 => dx - r.x,
                    2 => r.x + r.w - dx,
                    3 => -r.y - dy,
                    _ => r.y + r.h + dy,
                } as f64;
            }
            // imagen, parte de ella y dónde
            o::IMAGEN if bien(9) => {
                let (mut s, mut d) = (Caj::n(v(1), v(2), v(3), v(4)), Caj::n(v(5), v(6), v(7), v(8)));
                let Some(m) = self.mapas.get(a[0] as usize).filter(|m| m.hay) else { return 0.0 };
                let svg = m.svg.clone();
                let l = match svg {
                    None => m.l.clone(),
                    Some(t) => {
                        // un dibujo se pinta al tamaño justo
                        let k = (d.w.abs() / s.w.max(0.01) * c.e.m.aumento()).clamp(0.05, 8.0);
                        let (w, h) = ((m.w * k).techo().max(1.0), (m.h * k).techo().max(1.0));
                        s = Caj::n(s.x * k, s.y * k, s.w * k, s.h * k);
                        let clave = (a[0] as u32, w as u32, h as u32);
                        match self.dibujos.get(&clave) {
                            Some(l) => l.clone(),
                            None => {
                                let l = Rc::new(crate::svg::a_lienzo(&t, w, h, &mut self.fu));
                                if self.dibujos.len() > 64 {
                                    self.dibujos.clear();
                                }
                                self.dibujos.insert(clave, l.clone());
                                l
                            }
                        }
                    }
                };
                if d.w < 0.0 {
                    d = Caj::n(d.x + d.w, d.y, -d.w, d.h);
                }
                if d.h < 0.0 {
                    d = Caj::n(d.x, d.y + d.h, d.w, -d.h);
                }
                let suave = c.e.suave;
                self.dibuja(c, Que::Imagen(l, s, d, suave), &Tinta::Color(0xff00_0000));
            }
            _ => {}
        }
        0.0
    }
    fn saca(&mut self, mapa: u32) -> Option<Lienzo> {
        let m = self.mapas.get_mut(mapa as usize)?;
        Some(core::mem::take(Rc::make_mut(&mut m.l)))
    }
    fn abre(&mut self, c: &Ctx, l: Lienzo) {
        let lim = c.e.lim.unwrap_or(l.caja());
        self.pin2.empieza(l, lim);
        for r in &c.e.rec {
            self.pin2.recorta_con(r);
        }
    }
    fn cierra(&mut self, mapa: u32) {
        let l = self.pin2.acaba();
        if let Some(m) = self.mapas.get_mut(mapa as usize) {
            *Rc::make_mut(&mut m.l) = l;
        }
        self.toca_mapa(mapa);
    }
    fn dibuja(&mut self, c: &Ctx, q: Que, t: &Tinta) {
        let e = &c.e;
        let p = match t {
            Tinta::Color(x) => Pintura::Color(*x),
            Tinta::Grad(g) => Pintura::Grad(g.clone(), e.m),
            Tinta::Trama(n, rep, m) => {
                let Some(x) = self.mapas.get(*n as usize).filter(|m| m.hay) else { return };
                Pintura::Imagen(x.l.clone(), e.m.por(m), true, *rep != 3)
            }
        };
        // la caja de lo dibujado, para no gastar de más en sombras y mezclas
        let caja = match &q {
            Que::Rect(r) => r.entera(),
            Que::Camino(v, _) => caja_de(v).crece(1),
            Que::Trazo(v, pl) => caja_de(v).crece((pl.ancho * if pl.junta == Junta::Pico { 3.0 } else { 1.0 }) as i32 + 2),
            Que::Texto(_, w, asc, m) => m.caja(Caj::n(-asc * 0.3, -asc * 1.2, w + asc * 0.6, asc * 1.9)).entera(),
            Que::Imagen(_, _, d, _) => e.m.caja(*d).entera(),
        };
        let Some(l) = self.saca(c.mapa) else { return };
        self.abre(c, l);
        let som = e.som.0 >> 24 != 0 && (e.som.1 > 0.0 || e.som.2 != 0.0 || e.som.3 != 0.0);
        let capa = som || !e.filtro.is_empty() || !matches!(e.modo, Modo::Encima) && e.modo.todo();
        if capa {
            let mut fi: Vec<Filtro> = e.filtro.to_vec();
            if som {
                fi.push(Filtro::Sombra(e.som.2, e.som.3, e.som.1, e.som.0));
            }
            let r = if e.modo.todo() { self.pin2.lim } else { caja.crece(crate::lista::sale_filtro(&fi)) };
            self.pin2.capa(r);
            self.trabaja(e, &q, &p);
            self.pin2.saca_capa(e.alfa, &fi, e.modo);
        } else {
            self.pin2.op = e.alfa;
            self.pin2.modo = e.modo;
            self.trabaja(e, &q, &p);
        }
        self.cierra(c.mapa);
    }
    fn trabaja(&mut self, e: &Estado, q: &Que, p: &Pintura) {
        match q {
            Que::Rect(r) => self.pin2.rect(*r, p),
            Que::Camino(v, par) => self.pin2.relleno(v, *par, p),
            Que::Trazo(v, pl) => self.pin2.trazo(v, pl, p),
            Que::Texto(s, _, _, m) => {
                let l = &e.letra;
                let cara = self.fu.cara(&l.familia, l.peso.0, l.cursiva);
                self.pin2.texto(&mut self.fu, &cara, s, 0.0, 0.0, l.tam, e.sep, m, p);
            }
            Que::Imagen(l, s, d, suave) => self.pin2.imagen(l, *s, *d, &e.m, *suave),
        }
    }
    /// getImageData: rojo, verde, azul y alfa de una zona.
    pub fn lee_puntos(&self, mapa: u32, x: i32, y: i32, w: i32, h: i32, sal: &mut [u8]) {
        let Some(m) = self.mapas.get(mapa as usize) else { return };
        for (k, q) in sal.chunks_exact_mut(4).enumerate().take((w.max(0) as usize) * (h.max(0) as usize)) {
            let c = despremul(m.l.da(x + k as i32 % w, y + k as i32 / w));
            q.copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8]);
        }
    }
    /// putImageData: `w` × `h` puntos en (x, y), de los que solo vale la parte `p`.
    pub fn pon_puntos(&mut self, mapa: u32, x: i32, y: i32, w: i32, h: i32, p: Ent4, dat: &[u8]) {
        if w <= 0 || h <= 0 || dat.len() < w as usize * h as usize * 4 {
            return;
        }
        let Some(m) = self.mapas.get_mut(mapa as usize) else { return };
        let l = Rc::make_mut(&mut m.l);
        let p = p.corta(&Ent4::n(0, 0, w, h)).corta(&Ent4::n(-x, -y, l.w - x, l.h - y));
        if p.vacia() {
            return;
        }
        for j in p.y0..p.y1 {
            let a = ((y + j) * l.w + x + p.x0) as usize;
            let b = ((j * w + p.x0) * 4) as usize;
            let n = (p.x1 - p.x0) as usize;
            for (d, s) in l.px[a..a + n].iter_mut().zip(dat[b..b + n * 4].chunks_exact(4)) {
                let c = (s[3] as u32) << 24 | (s[0] as u32) << 16 | (s[1] as u32) << 8 | s[2] as u32;
                *d = if s[3] == 255 { c } else { premul(c) };
            }
        }
        self.toca_mapa(mapa);
    }
}
impl Ctx {
    pub fn vacia(&mut self) {
        self.mapa = 0;
        (self.pila, self.c, self.otros) = (Vec::new(), Camino::default(), Vec::new());
    }
    /// La pluma en puntos del lienzo.
    fn pluma(&self) -> Pluma {
        let k = self.e.m.aumento();
        let p = &self.e.pl;
        Pluma { ancho: p.ancho * k, rayas: p.rayas.iter().map(|x| x * k).collect(), desfase: p.desfase * k, ..p.clone() }
    }
    pub fn matriz(&self) -> [f32; 6] { self.e.m.0 }
}
