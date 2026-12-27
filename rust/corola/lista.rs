//! La lista de dibujo: lo que hay que pintar, ya en puntos de pantalla. Comparándola con la anterior se sabe qué trozos cambian.
use crate::base::*;
use crate::camino::*;
use crate::dom::Id;
use crate::fuentes::*;
use crate::pinta::*;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec::Vec;

/// Una imagen, o el lienzo de un canvas.
#[derive(Clone, Default)]
pub struct Mapa {
    pub l: Rc<Lienzo>,
    /// Cambia cada vez que se pinta en él.
    pub ver: u32,
    pub w: f32,
    pub h: f32,
    pub hay: bool,
    pub falla: bool,
    /// Si es un dibujo SVG, su texto: se pinta al tamaño que haga falta.
    pub svg: Option<Rc<str>>,
}
#[derive(Clone)]
pub enum Que {
    Rect(Caj, [f32; 4], Pintura, Modo),
    Camino(Rc<Vec<Quebrada>>, bool, Pintura),
    Trazo(Rc<Vec<Quebrada>>, Pluma, Pintura),
    /// Caja, radios, (x, y, difuminado, extensión), color y si va por dentro.
    Sombra(Caj, [f32; 4], [f32; 4], Color, bool),
    /// Texto, sitio, cuerpo, separación, matriz y tinta.
    Texto(Rc<Cara>, Rc<str>, [f32; 2], f32, f32, Af, Pintura),
    Imagen(Rc<Lienzo>, Caj, Caj, Af, bool),
    Mapa(u32, Caj, Caj, Af, bool),
    Recorta(Caj, [f32; 4]),
    RecortaC(Rc<Vec<Quebrada>>, bool),
    Suelta,
    Capa,
    SacaCapa(f32, Rc<[Filtro]>, Modo),
    Cristal(Caj, [f32; 4], Rc<[Filtro]>),
}
#[derive(Clone)]
pub struct Orden {
    pub q: Que,
    /// Lo que puede manchar.
    pub r: Ent4,
    pub h: u64,
    /// Para recortes y capas: dónde se cierran.
    pub fin: u32,
}
/// Algo que se puede señalar con el ratón.
#[derive(Clone)]
pub struct Diana {
    pub n: Id,
    pub r: Caj,
    pub rad: [f32; 4],
    pub m: u32,
    pub vis: Ent4,
    pub c: Option<Rc<Vec<Quebrada>>>,
}
#[derive(Default)]
pub struct Lista {
    pub o: Vec<Orden>,
    pub toc: Vec<Diana>,
    pub ms: Vec<Af>,
}
fn pon_pintura(h: &mut Huella, p: &Pintura) {
    match p {
        Pintura::Color(c) => h.u(*c as u64),
        Pintura::Grad(g, m) => {
            h.u(7);
            for (x, c) in &g.p {
                h.f(*x);
                h.u(*c as u64);
            }
            match g.f {
                Forma::Lineal(a, b) | Forma::Radial(a, b) => [a[0], a[1], b[0], b[1]].iter().for_each(|v| h.f(*v)),
                Forma::Circulos(a, r, b, s) => [a[0], a[1], r, b[0], b[1], s].iter().for_each(|v| h.f(*v)),
                Forma::Conico(a, r) => [a[0], a[1], r].iter().for_each(|v| h.f(*v)),
            }
            m.0.iter().for_each(|v| h.f(*v));
        }
        Pintura::Imagen(l, m, ..) => {
            h.u(Rc::as_ptr(l) as usize as u64);
            m.0.iter().for_each(|v| h.f(*v));
        }
    }
}
fn pon_caja(h: &mut Huella, r: &Caj) { [r.x, r.y, r.w, r.h].iter().for_each(|v| h.f(*v)); }
fn pon_quebradas(h: &mut Huella, q: &[Quebrada]) {
    for l in q {
        h.u(l.cerrada as u64 + 2);
        l.p.iter().for_each(|p| {
            h.f(p[0]);
            h.f(p[1]);
        });
    }
}
fn pon_filtros(h: &mut Huella, f: &[Filtro]) {
    for x in f {
        match x {
            Filtro::Desenfoca(b) => h.f(*b),
            Filtro::Matriz(m) => m.iter().for_each(|v| h.f(*v)),
            Filtro::Opacidad(o) => h.f(*o + 9.0),
            Filtro::Sombra(x, y, b, c) => {
                [*x, *y, *b].iter().for_each(|v| h.f(*v));
                h.u(*c as u64);
            }
        }
    }
}
impl Que {
    pub fn huella(&self, mapas: &[Mapa]) -> u64 {
        let mut h = Huella::default();
        match self {
            Que::Rect(r, rad, p, m) => {
                h.u(1 + ((*m as u64) << 8));
                pon_caja(&mut h, r);
                rad.iter().for_each(|v| h.f(*v));
                pon_pintura(&mut h, p);
            }
            Que::Camino(c, par, p) => {
                h.u(2 + *par as u64 * 100);
                pon_quebradas(&mut h, c);
                pon_pintura(&mut h, p);
            }
            Que::Trazo(c, pl, p) => {
                h.u(3);
                pon_quebradas(&mut h, c);
                h.f(pl.ancho);
                h.f(pl.desfase);
                pl.rayas.iter().for_each(|v| h.f(*v));
                h.u(pl.punta as u64 * 8 + pl.junta as u64);
                pon_pintura(&mut h, p);
            }
            Que::Sombra(r, rad, v, c, d) => {
                h.u(4 + *d as u64 * 100);
                pon_caja(&mut h, r);
                rad.iter().chain(v).for_each(|v| h.f(*v));
                h.u(*c as u64);
            }
            Que::Texto(c, t, p, tam, sep, m, q) => {
                h.u(5);
                h.u(Rc::as_ptr(c) as usize as u64);
                h.s(t.as_bytes());
                [p[0], p[1], *tam, *sep].iter().chain(&m.0).for_each(|v| h.f(*v));
                pon_pintura(&mut h, q);
            }
            Que::Imagen(l, s, r, m, _) => {
                h.u(6);
                h.u(Rc::as_ptr(l) as usize as u64);
                pon_caja(&mut h, s);
                pon_caja(&mut h, r);
                m.0.iter().for_each(|v| h.f(*v));
            }
            Que::Mapa(n, s, r, m, _) => {
                h.u(7);
                h.u(*n as u64);
                h.u(mapas.get(*n as usize).map_or(0, |x| x.ver) as u64);
                pon_caja(&mut h, s);
                pon_caja(&mut h, r);
                m.0.iter().for_each(|v| h.f(*v));
            }
            Que::Recorta(r, rad) => {
                h.u(8);
                pon_caja(&mut h, r);
                rad.iter().for_each(|v| h.f(*v));
            }
            Que::RecortaC(c, par) => {
                h.u(9 + *par as u64 * 100);
                pon_quebradas(&mut h, c);
            }
            Que::Suelta => h.u(10),
            Que::Capa => h.u(11),
            Que::SacaCapa(o, f, m) => {
                h.u(12 + ((*m as u64) << 8));
                h.f(*o);
                pon_filtros(&mut h, f);
            }
            Que::Cristal(r, rad, f) => {
                h.u(13);
                pon_caja(&mut h, r);
                rad.iter().for_each(|v| h.f(*v));
                pon_filtros(&mut h, f);
            }
        }
        h.0
    }
}
/// Cuánto se sale lo pintado por culpa de un filtro.
pub fn sale_filtro(f: &[Filtro]) -> i32 {
    f.iter().map(|f| match f {
        Filtro::Desenfoca(b) => (b * 3.0) as i32 + 2,
        Filtro::Sombra(x, y, b, _) => (x.abs().max(y.abs()) + b * 3.0) as i32 + 2,
        _ => 0,
    }).sum()
}
impl Lista {
    /// Los lienzos `t` se han vuelto a pintar: dónde se ven.
    pub fn cambia_mapas(&mut self, t: &[u32], mapas: &[Mapa]) -> Vec<Ent4> {
        let mut v = Vec::new();
        for o in self.o.iter_mut() {
            if let Que::Mapa(n, ..) = &o.q && t.contains(n) {
                o.h = o.q.huella(mapas);
                v.push(o.r);
            }
        }
        v
    }
    /// Qué trozos de pantalla cambian respecto a la lista anterior.
    pub fn danos(&self, a: &Lista) -> Vec<Ent4> {
        let (n, v) = (&self.o, &a.o);
        let mut i = 0;
        while i < n.len() && i < v.len() && n[i].h == v[i].h {
            i += 1;
        }
        let (mut fn_, mut fv) = (n.len(), v.len());
        while fn_ > i && fv > i && n[fn_ - 1].h == v[fv - 1].h {
            fn_ -= 1;
            fv -= 1;
        }
        let mut c: BTreeMap<u64, i32> = BTreeMap::new();
        for x in &v[i..fv] {
            *c.entry(x.h).or_default() += 1;
        }
        let mut r: Vec<Ent4> = Vec::new();
        let mete = |r: &mut Vec<Ent4>, e: Ent4| if !e.vacia() { r.push(e) };
        for x in &n[i..fn_] {
            match c.get_mut(&x.h) {
                Some(k) if *k > 0 => *k -= 1,
                _ => mete(&mut r, x.r),
            }
        }
        for x in v[i..fv].iter().rev() {
            if let Some(k) = c.get_mut(&x.h) && *k > 0 {
                *k -= 1;
                mete(&mut r, x.r);
            }
        }
        if r.is_empty() && fn_ > i && fn_ - i == fv - i {
            // lo mismo, en otro orden
            for x in &n[i..fn_] {
                mete(&mut r, x.r);
            }
        }
        r
    }
    /// Junta los trozos que se pisan y los agranda si tocan algo que depende de lo de alrededor.
    pub fn agranda(&self, mut v: Vec<Ent4>, todo: Ent4) -> Vec<Ent4> {
        let deps: Vec<Ent4> = self.o.iter().filter(|o| match &o.q {
            Que::Cristal(_, _, f) => !f.is_empty(),
            Que::SacaCapa(_, f, _) => sale_filtro(f) > 0,
            _ => false,
        }).map(|o| o.r).collect();
        v.iter_mut().for_each(|e| *e = e.corta(&todo));
        v.retain(|e| !e.vacia());
        loop {
            let mut otra = false;
            for e in v.iter_mut() {
                for d in &deps {
                    let c = e.corta(d);
                    if !c.vacia() && c != *d {
                        let u = e.une(&d.corta(&todo));
                        if u != *e {
                            *e = u;
                            otra = true;
                        }
                    }
                }
            }
            // juntar los que se pisan o casi
            let mut i = 0;
            while i < v.len() {
                let mut j = i + 1;
                while j < v.len() {
                    let u = v[i].une(&v[j]);
                    let toca = !v[i].corta(&v[j]).vacia();
                    if toca || u.area() * 10 < (v[i].area() + v[j].area()) * 13 {
                        v[i] = u;
                        v.swap_remove(j);
                        otra = true;
                        j = i + 1;
                    } else {
                        j += 1;
                    }
                }
                i += 1;
            }
            if v.len() > 12 {
                let u = v.iter().fold(v[0], |a, b| a.une(b));
                v = alloc::vec![u];
                otra = true;
            }
            if !otra {
                return v;
            }
        }
    }
    /// Pinta lo que caiga dentro de `lim` (el pincel ya está empezado).
    pub fn pinta(&self, pin: &mut Pincel, fu: &mut Fuentes, mapas: &[Mapa], lim: Ent4) {
        let mut i = 0;
        while i < self.o.len() {
            let o = &self.o[i];
            let fuera = o.r.corta(&lim).vacia();
            if fuera {
                match o.q {
                    Que::Recorta(..) | Que::RecortaC(..) | Que::Capa => {
                        i = o.fin.max(i as u32) as usize + 1;
                        continue;
                    }
                    Que::Suelta | Que::SacaCapa(..) => {}
                    _ => {
                        i += 1;
                        continue;
                    }
                }
            }
            match &o.q {
                Que::Rect(r, rad, p, m) => {
                    let a = pin.modo;
                    pin.modo = *m;
                    pin.redondo(*r, *rad, p);
                    pin.modo = a;
                }
                Que::Camino(c, par, p) => pin.relleno(c, *par, p),
                Que::Trazo(c, pl, p) => pin.trazo(c, pl, p),
                Que::Sombra(r, rad, v, c, d) => pin.sombra(*r, *rad, v[0], v[1], v[2], v[3], *c, *d),
                Que::Texto(c, t, p, tam, sep, m, q) => pin.texto(fu, c, t, p[0], p[1], *tam, *sep, m, q),
                Que::Imagen(l, s, r, m, suave) => pin.imagen(l, *s, *r, m, *suave),
                Que::Mapa(n, s, r, m, suave) => if let Some(x) = mapas.get(*n as usize) { pin.imagen(&x.l, *s, *r, m, *suave) },
                Que::Recorta(r, rad) => pin.recorta(*r, *rad),
                Que::RecortaC(c, par) => pin.recorta_camino(c, *par),
                Que::Suelta => pin.suelta(),
                Que::Capa => pin.capa(o.r),
                Que::SacaCapa(op, f, m) => pin.saca_capa(*op, f, *m),
                Que::Cristal(r, rad, f) => pin.cristal(*r, *rad, f),
            }
            i += 1;
        }
    }
    /// Lo que hay debajo de un punto.
    pub fn en(&self, x: f32, y: f32) -> Id {
        for t in self.toc.iter().rev() {
            let (xi, yi) = (x.suelo() as i32, y.suelo() as i32);
            if xi < t.vis.x0 || xi >= t.vis.x1 || yi < t.vis.y0 || yi >= t.vis.y1 {
                continue;
            }
            let Some(m) = self.ms.get(t.m as usize).and_then(|m| m.inversa()) else { continue };
            let [px, py] = m.punto(x, y);
            if let Some(c) = &t.c {
                if dentro(c, x, y) {
                    return t.n;
                }
                continue;
            }
            if !t.r.dentro(px, py) {
                continue;
            }
            // las esquinas redondeadas no cuentan
            let (l, a, d, b) = (px - t.r.x, py - t.r.y, t.r.x + t.r.w - px, t.r.y + t.r.h - py);
            let q = t.rad;
            let fuera = |r: f32, u: f32, v: f32| u < r && v < r && hipot(r - u, r - v) > r + 0.5;
            if fuera(q[0], l, a) || fuera(q[1], d, a) || fuera(q[2], d, b) || fuera(q[3], l, b) {
                continue;
            }
            return t.n;
        }
        0
    }
}
/// Si el punto cae dentro del dibujo (contando vueltas).
pub fn dentro(q: &[Quebrada], x: f32, y: f32) -> bool {
    let mut n = 0;
    for l in q {
        for k in 0..l.p.len() {
            let (a, b) = (l.p[k], l.p[(k + 1) % l.p.len()]);
            if (a[1] <= y) != (b[1] <= y) && x < a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) {
                n += if a[1] < b[1] { 1 } else { -1 };
            }
        }
    }
    n != 0
}
