//! Dibujos SVG: formas, trazos, textos, degradados, flechas y recortes.
use crate::arma::*;
use crate::base::*;
use crate::caja::estilo_de;
use crate::camino::*;
use crate::css::Falso;
use crate::dom::*;
use crate::estilo::*;
use crate::fuentes::*;
use crate::lista::*;
use crate::pinta::*;
use crate::props::*;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

/// Los números de una lista separada por comas o espacios.
pub fn numeros(s: &str) -> Vec<f32> {
    let b = s.as_bytes();
    let (mut r, mut k) = (Vec::new(), 0);
    while k < b.len() {
        match numero(&b[k..]) {
            Some((v, n)) if n > 0 => {
                r.push(v);
                k += n;
            }
            _ => k += 1,
        }
    }
    r
}
/// El atributo transform: translate(…) rotate(…)…
pub fn matriz(s: &str) -> Af {
    let mut m = Af::ID;
    for x in s.split(')') {
        let Some((f, a)) = x.split_once('(') else { continue };
        let v = numeros(a);
        let g = |k: usize, z: f32| v.get(k).copied().unwrap_or(z);
        let grados = PI / 180.0;
        m = m.por(&match f.trim_matches(|c: char| c == ',' || c.is_whitespace()) {
            "translate" => Af::mueve(g(0, 0.0), g(1, 0.0)),
            "scale" => Af::escala(g(0, 1.0), g(1, g(0, 1.0))),
            "rotate" => Af::mueve(g(1, 0.0), g(2, 0.0)).por(&Af::gira(g(0, 0.0) * grados)).por(&Af::mueve(-g(1, 0.0), -g(2, 0.0))),
            "skewX" => Af([1.0, 0.0, tangente(g(0, 0.0) * grados), 1.0, 0.0, 0.0]),
            "skewY" => Af([1.0, tangente(g(0, 0.0) * grados), 0.0, 1.0, 0.0, 0.0]),
            "matrix" if v.len() >= 6 => Af([v[0], v[1], v[2], v[3], v[4], v[5]]),
            _ => Af::ID,
        });
    }
    m
}
/// Cómo encaja un viewBox en una caja.
fn encaja(vb: &[f32], par: &str, r: Caj) -> Af {
    let (kx, ky) = (r.w / vb[2], r.h / vb[3]);
    if par.contains("none") {
        return Af::mueve(r.x, r.y).por(&Af::escala(kx, ky)).por(&Af::mueve(-vb[0], -vb[1]));
    }
    let k = if par.contains("slice") { kx.max(ky) } else { kx.min(ky) };
    let f = |a: &str, b: &str, l: f32| if par.contains(a) { 0.0 } else if par.contains(b) { l } else { l / 2.0 };
    let x = r.x + f("xMin", "xMax", r.w - vb[2] * k);
    let y = r.y + f("YMin", "YMax", r.h - vb[3] * k);
    Af::mueve(x, y).por(&Af::escala(k, k)).por(&Af::mueve(-vb[0], -vb[1]))
}
#[derive(Clone)]
struct Contexto {
    /// Medidas del dibujo, para los tantos por ciento.
    w: f32,
    h: f32,
    /// Dentro de un <use>: los estilos se calculan con los del que lo usa.
    fresco: bool,
    hondo: u8,
}
impl Dom {
    /// Un largo de SVG: número, o tanto por ciento de `t`.
    fn lon(&self, i: Id, a: Atomo, t: f32) -> Option<f32> {
        let s = self.attr(i, a)?.trim();
        let v = numero(s.as_bytes())?;
        Some(match &s[v.1..] {
            "%" => v.0 * t / 100.0,
            "em" | "rem" => v.0 * 16.0,
            _ => v.0,
        })
    }
    fn destino(&self, i: Id) -> Id { self.attr(i, HREF).or_else(|| self.attr(i, XHREF)).and_then(|h| h.strip_prefix('#')).map_or(0, |h| self.con_id(h)) }
}
fn forma(d: &Dom, i: Id, c: &Contexto) -> Option<Camino> {
    let mut p = Camino::default();
    let q = hipot(c.w, c.h) / core::f32::consts::SQRT_2;
    let x = |a: Atomo| d.lon(i, a, c.w).unwrap_or(0.0);
    let y = |a: Atomo| d.lon(i, a, c.h).unwrap_or(0.0);
    match d[i].tag {
        PATH => p = de_svg(d.attr(i, D)?),
        RECT => {
            let r = Caj::n(x(X), y(Y), x(WIDTH), y(HEIGHT));
            if r.w <= 0.0 || r.h <= 0.0 {
                return None;
            }
            let (rx, ry) = (d.lon(i, RX, c.w), d.lon(i, RY, c.h));
            let k = rx.or(ry).unwrap_or(0.0).min(r.w / 2.0).min(r.h / 2.0).max(0.0);
            if k > 0.0 { p.redondo(r, [k; 4]) } else { p.rect(r.x, r.y, r.w, r.h) }
        }
        CIRCLE => {
            let r = d.lon(i, R, q).unwrap_or(0.0);
            if r <= 0.0 {
                return None;
            }
            p.elipse(x(CX), y(CY), r, r, 0.0, 0.0, 2.0 * PI, false);
            p.cierra();
        }
        ELLIPSE => {
            let (a, b) = (x(RX), y(RY));
            if a <= 0.0 || b <= 0.0 {
                return None;
            }
            p.elipse(x(CX), y(CY), a, b, 0.0, 0.0, 2.0 * PI, false);
            p.cierra();
        }
        LINE => {
            p.mueve(x(X1), y(Y1));
            p.linea(x(X2), y(Y2));
        }
        POLYLINE | POLYGON => {
            let v = numeros(d.attr(i, POINTS)?);
            for (k, q) in v.chunks_exact(2).enumerate() {
                if k == 0 { p.mueve(q[0], q[1]) } else { p.linea(q[0], q[1]) }
            }
            if d[i].tag == POLYGON {
                p.cierra();
            }
        }
        _ => return None,
    }
    Some(p)
}
/// Una franja de `g` de ancho alrededor de unas líneas, para poder señalarlas.
fn banda(q: &[Quebrada], g: f32) -> Vec<Quebrada> {
    let mut r = Vec::new();
    for l in q {
        let n = l.p.len();
        for k in 0..if l.cerrada { n } else { n.saturating_sub(1) } {
            let (a, b) = (l.p[k], l.p[(k + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = hipot(dx, dy);
            if l < 0.01 {
                continue;
            }
            let (nx, ny) = (-dy / l * g / 2.0, dx / l * g / 2.0);
            r.push(Quebrada { p: alloc::vec![[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]], cerrada: true });
        }
    }
    r
}
impl Arma<'_> {
    /// Un <svg> dentro de la página, en la caja `r`.
    pub fn svg(&mut self, i: Id, r: Caj) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let e = self.est(i);
        let corta = e.recorta();
        if corta {
            self.recorta(r, [0.0; 4]);
        }
        let vb = self.d.attr(i, VIEWBOX).map(|v| numeros(v)).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
        let par = self.d.attr(i, PRESERVEASPECTRATIO).cloned().unwrap_or_default();
        let (m, w, h) = match &vb {
            Some(v) => (encaja(v, &par, r), v[2], v[3]),
            None => (Af::mueve(r.x, r.y), r.w, r.h),
        };
        let c = Contexto { w, h, fresco: false, hondo: 0 };
        self.con_matriz(m, |s| {
            for h in s.d.elementos(i).collect::<Vec<_>>() {
                s.svg_nodo(h, &e, &c);
            }
        });
        if corta {
            self.suelta();
        }
    }
    fn svg_nodo(&mut self, i: Id, pe: &Rc<Estilo>, c: &Contexto) {
        let tag = self.d[i].tag;
        if c.hondo > 24 || matches!(tag, DEFS | SYMBOL | CLIPPATH | MASK | LINEARGRADIENT | RADIALGRADIENT | PATTERN | MARKER | TITLE | FILTER | STYLE | SCRIPT) {
            return;
        }
        let e = if c.fresco || self.d[i].estilo.is_none() { Rc::new(self.c.calcula(self.d, i, pe, Falso::No).unwrap_or_default()) } else { self.est(i) };
        if e.display == Display::Nada || e.opacidad <= 0.0 {
            return;
        }
        let mut m = Af::ID;
        if e.con_tf() {
            let (ox, oy) = (e.origen_t.0.o0(Some(c.w)), e.origen_t.1.o0(Some(c.h)));
            let (w, h) = (c.w, c.h);
            let caja = self.d.attr(i, STYLE).is_some_and(|s| s.contains("fill-box")) || self.caja_propia(i, c).is_some() && matches!((&e.origen_t.0, &e.origen_t.1), (L::Pct(_), L::Pct(_)));
            let (ox, oy) = if caja && let Some(b) = self.caja_propia(i, c) { (b.x + e.origen_t.0.o0(Some(b.w)), b.y + e.origen_t.1.o0(Some(b.h))) } else { (ox, oy) };
            m = Af::mueve(ox, oy).por(&e.traslada.matriz(w, h)).por(&e.rota.matriz(w, h)).por(&e.escalado.matriz(w, h)).por(&e.transforma.matriz(w, h)).por(&Af::mueve(-ox, -oy));
        } else if let Some(t) = self.d.attr(i, TRANSFORM) {
            m = matriz(t);
        }
        if m.det().abs() < 1e-12 {
            return;
        }
        self.con_matriz(m, |s| s.svg_dentro(i, &e, c));
    }
    /// La caja que ocupa una forma sencilla, sin giros.
    fn caja_propia(&self, i: Id, c: &Contexto) -> Option<Caj> { propia(self.d, i, c) }
    fn svg_dentro(&mut self, i: Id, e: &Rc<Estilo>, c: &Contexto) {
        let tag = self.d[i].tag;
        let hijos = |s: &Self| s.d.elementos(i).collect::<Vec<_>>();
        // opacidad, filtros y recortes del grupo
        let simple = !matches!(tag, G | A | USE | SVG | TEXT | IMAGE) && (e.relleno_svg == Tinta::Nada || e.trazo == Tinta::Nada);
        let mut op = e.opacidad;
        let mut filtros = e.filtro.0.clone();
        let mut brillo = false;
        if filtros.is_empty() && let Some(f) = self.d.attr(i, FILTER).cloned() {
            (filtros, brillo) = self.filtro_svg(&f);
        }
        let k = self.m.aumento();
        for f in filtros.iter_mut() {
            match f {
                Filtro::Desenfoca(b) => *b *= k,
                Filtro::Sombra(x, y, b, _) => {
                    *x *= k;
                    *y *= k;
                    *b *= k;
                }
                _ => {}
            }
        }
        let corte = match (&e.corte, self.d.attr(i, CLIPPATH).cloned()) {
            (Corte::Url(u), _) => Some(u.clone()),
            (_, Some(u)) => Some(u),
            _ => None,
        }.and_then(|u| self.corte_svg(&u, i, c));
        if let Some(p) = &corte {
            self.recorta_c(p, false);
        }
        if brillo {
            // resplandor: lo mismo difuminado, y encima el dibujo
            let f: Rc<[Filtro]> = filtros.clone().into();
            self.abre_capa(&f, op);
            self.svg_forma(i, e, c, 1.0, hijos(self));
            self.cierra_capa(f, op, e.mezcla_m.0);
            filtros.clear();
        }
        let capa = !filtros.is_empty() || op < 1.0 && !simple || e.mezcla_m.0 != Modo::Encima;
        if capa {
            let f: Rc<[Filtro]> = filtros.into();
            self.abre_capa(&f, op);
            self.svg_forma(i, e, c, 1.0, hijos(self));
            self.cierra_capa(f, op, e.mezcla_m.0);
        } else {
            if !simple {
                op = 1.0;
            }
            self.svg_forma(i, e, c, op, hijos(self));
        }
        if corte.is_some() {
            self.suelta();
        }
    }
    fn svg_forma(&mut self, i: Id, e: &Rc<Estilo>, c: &Contexto, op: f32, hijos: Vec<Id>) {
        let c2 = Contexto { hondo: c.hondo + 1, ..c.clone() };
        match self.d[i].tag {
            G | A => for h in hijos {
                self.svg_nodo(h, e, &c2);
            },
            SVG => {
                let r = Caj::n(self.d.lon(i, X, c.w).unwrap_or(0.0), self.d.lon(i, Y, c.h).unwrap_or(0.0), self.d.lon(i, WIDTH, c.w).unwrap_or(c.w), self.d.lon(i, HEIGHT, c.h).unwrap_or(c.h));
                self.vista(i, e, r, c, hijos);
            }
            USE => {
                let t = self.d.destino(i);
                if t == 0 || t == i || self.d.dentro_de(i, t) {
                    return;
                }
                let (x, y) = (self.d.lon(i, X, c.w).unwrap_or(0.0), self.d.lon(i, Y, c.h).unwrap_or(0.0));
                let c3 = Contexto { fresco: true, ..c2 };
                let tt = self.d[t].tag;
                if tt == SYMBOL || tt == SVG {
                    let r = Caj::n(x, y, self.d.lon(i, WIDTH, c.w).unwrap_or(c.w), self.d.lon(i, HEIGHT, c.h).unwrap_or(c.h));
                    // el símbolo también puede traer su propio estilo
                    let es = Rc::new(self.c.calcula(self.d, t, e, Falso::No).unwrap_or_default());
                    let h = self.d.elementos(t).collect();
                    self.vista(t, &es, r, &c3, h);
                } else {
                    self.con_matriz(Af::mueve(x, y), |s| s.svg_nodo(t, e, &c3));
                }
                if self.se_toca(i, e) && let Some(b) = self.caja_propia(t, c) {
                    self.toca(i, Caj::n(b.x + x, b.y + y, b.w, b.h), [0.0; 4], None);
                }
            }
            TEXT => self.svg_texto(i, e, c),
            IMAGE => {
                let Some(u) = self.d.attr(i, HREF).or_else(|| self.d.attr(i, XHREF)).cloned() else { return };
                let m = self.mapa_de(&u);
                let Some((w, h)) = self.mapas.get(m as usize).filter(|x| x.hay).map(|x| (x.w, x.h)) else { return };
                let r = Caj::n(self.d.lon(i, X, c.w).unwrap_or(0.0), self.d.lon(i, Y, c.h).unwrap_or(0.0), self.d.lon(i, WIDTH, c.w).unwrap_or(w), self.d.lon(i, HEIGHT, c.h).unwrap_or(h));
                let par = self.d.attr(i, PRESERVEASPECTRATIO).cloned().unwrap_or_default();
                let d = encaja(&[0.0, 0.0, w, h], &par, r).caja(Caj::n(0.0, 0.0, w, h));
                if let Some(l) = self.lienzo_de(m, d.w, d.h) {
                    let s = Caj::n(0.0, 0.0, l.w as f32, l.h as f32);
                    self.imagen(l, s, d, true);
                }
                self.toca(i, r, [0.0; 4], None);
            }
            FOREIGNOBJECT => {}
            _ => self.svg_pinta(i, e, c, op),
        }
    }
    fn vista(&mut self, i: Id, e: &Rc<Estilo>, r: Caj, c: &Contexto, hijos: Vec<Id>) {
        let vb = self.d.attr(i, VIEWBOX).map(|v| numeros(v)).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
        let par = self.d.attr(i, PRESERVEASPECTRATIO).cloned().unwrap_or_default();
        let (m, w, h) = match &vb {
            Some(v) => (encaja(v, &par, r), v[2], v[3]),
            None => (Af::mueve(r.x, r.y), r.w, r.h),
        };
        let c2 = Contexto { w, h, hondo: c.hondo + 1, ..c.clone() };
        self.con_matriz(m, |s| for h in hijos {
            s.svg_nodo(h, e, &c2);
        });
    }
    /// Los trazos de una forma ya en puntos de pantalla; se guardan de un cuadro a otro.
    fn quebradas_de(&mut self, i: Id, c: &Contexto) -> Option<Rc<Vec<Quebrada>>> {
        let mut h = Huella::default();
        self.m.0.iter().for_each(|v| h.f(*v));
        h.f(c.w);
        h.f(c.h);
        for (a, v) in &self.d[i].attrs {
            if !matches!(*a, CLASS | STYLE | ID) {
                h.u(*a as u64);
                h.s(v.as_bytes());
            }
        }
        if !c.fresco && let Some((k, q)) = self.g.caminos.get(&i) && *k == h.0 {
            return Some(q.clone());
        }
        let p = forma(self.d, i, c)?;
        let q = Rc::new(p.quebradas(&self.m));
        if !c.fresco {
            if self.g.caminos.len() > 20000 {
                self.g.caminos.clear();
            }
            self.g.caminos.insert(i, (h.0, q.clone()));
        }
        Some(q)
    }
    fn svg_pinta(&mut self, i: Id, e: &Rc<Estilo>, c: &Contexto, op: f32) {
        let Some(q) = self.quebradas_de(i, c) else { return };
        if e.visible != Visible::Si {
            return;
        }
        let k = self.m.aumento();
        let ancho = {
            let a = e.ancho_trazo.o0(Some(c.w));
            if self.d[i].attrs.iter().any(|a| &**self.d.at.txt(a.0) == "vector-effect") { a / k.max(1e-6) } else { a }
        };
        let r = caja_de(&q);
        if r.crece((ancho * k * 3.0) as i32 + 8).corta(&self.vis).vacia() {
            return;
        }
        let relleno = if self.d[i].tag == LINE { None } else { self.tinta(&e.relleno_svg.clone(), e, e.op_relleno * op, i, c) };
        let trazo = if ancho > 0.0 { self.tinta(&e.trazo.clone(), e, e.op_trazo * op, i, c) } else { None };
        if let Some(p) = &relleno {
            self.pon(Que::Camino(q.clone(), e.regla, p.clone()), r.crece(1));
        }
        if let Some(p) = &trazo {
            let mut rayas = e.rayas.0.clone();
            let mut desfase = e.desfase;
            if !rayas.is_empty() {
                if let Some(pl) = self.d[i].attrs.iter().find(|a| &**self.d.at.txt(a.0) == "pathLength").and_then(|a| numero(a.1.as_bytes())).filter(|v| v.0 > 0.0) {
                    let f = forma(self.d, i, c).map_or(1.0, |f| f.largo()) / pl.0;
                    rayas.iter_mut().for_each(|v| *v *= f);
                    desfase *= f;
                }
                if rayas.len() % 2 == 1 {
                    let v = rayas.clone();
                    rayas.extend(v);
                }
                if rayas.iter().sum::<f32>() <= 0.0 {
                    rayas.clear();
                }
            }
            let pl = Pluma {
                ancho,
                punta: match e.punta {
                    PuntaL::Corta => Punta::Corta,
                    PuntaL::Redonda => Punta::Redonda,
                    PuntaL::Cuadrada => Punta::Cuadrada,
                },
                junta: match e.junta_l {
                    JuntaL::Pico => Junta::Pico,
                    JuntaL::Redonda => Junta::Redonda,
                    JuntaL::Bisel => Junta::Bisel,
                },
                pico: e.pico,
                rayas,
                desfase,
            };
            self.trazo_q(q.clone(), &pl, p.clone());
            self.flechas(i, e, &q, ancho * k, c);
        }
        if self.se_toca(i, e) {
            if relleno.is_some() || e.toca == Toca::Todo || e.toca == Toca::Relleno {
                self.toca(i, Caj::default(), [0.0; 4], Some(q));
            } else if trazo.is_some() {
                let b = Rc::new(banda(&q, (ancho * k).max(5.0)));
                self.toca(i, Caj::default(), [0.0; 4], Some(b));
            }
        }
    }
    /// marker-start, marker-mid y marker-end.
    fn flechas(&mut self, i: Id, e: &Rc<Estilo>, q: &Rc<Vec<Quebrada>>, g: f32, c: &Contexto) {
        for (a, donde) in [(MARKERSTART, 0u8), (MARKERMID, 1), (MARKEREND, 2)] {
            let Some(u) = self.d.attr(i, a).cloned() else { continue };
            let m = self.d.con_id(u.trim().trim_start_matches("url(").trim_end_matches(')').trim_matches(|c| c == '"' || c == '\'').trim_start_matches('#'));
            if m == 0 {
                continue;
            }
            let mut v: Vec<([f32; 2], [f32; 2])> = Vec::new();
            for l in q.iter() {
                let n = l.p.len();
                if n < 2 {
                    continue;
                }
                match donde {
                    0 => v.push((l.p[0], [l.p[1][0] - l.p[0][0], l.p[1][1] - l.p[0][1]])),
                    2 => v.push((l.p[n - 1], [l.p[n - 1][0] - l.p[n - 2][0], l.p[n - 1][1] - l.p[n - 2][1]])),
                    _ => v.extend((1..n - 1).map(|k| (l.p[k], [l.p[k + 1][0] - l.p[k - 1][0], l.p[k + 1][1] - l.p[k - 1][1]]))),
                }
            }
            if donde != 1 && v.len() > 1 {
                v = if donde == 0 { alloc::vec![v[0]] } else { alloc::vec![v[v.len() - 1]] };
            }
            let (mw, mh) = (self.d.lon(m, MARKERWIDTH, 1.0).unwrap_or(3.0), self.d.lon(m, MARKERHEIGHT, 1.0).unwrap_or(3.0));
            let (rx, ry) = (self.d.num(m, REFX).unwrap_or(0.0), self.d.num(m, REFY).unwrap_or(0.0));
            let usa = self.d.attr(m, MARKERUNITS).is_none_or(|u| &**u != "userSpaceOnUse");
            let esc = if usa { g } else { self.m.aumento() };
            let vb = self.d.attr(m, VIEWBOX).map(|v| numeros(v)).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0).unwrap_or_else(|| alloc::vec![0.0, 0.0, mw, mh]);
            let k = (mw / vb[2]).min(mh / vb[3]) * esc;
            let ori = self.d.attr(m, ORIENT).cloned().unwrap_or_else(|| "0".into());
            for (p, d) in v {
                let a = if ori.starts_with("auto") { atan2(d[1], d[0]) + if donde == 0 && ori.contains("reverse") { PI } else { 0.0 } } else { numero(ori.as_bytes()).map_or(0.0, |v| v.0) * PI / 180.0 };
                let mm = Af::mueve(p[0], p[1]).por(&Af::gira(a)).por(&Af::escala(k, k)).por(&Af::mueve(-rx, -ry));
                let (om, oi) = (self.m, self.mi);
                self.m = mm;
                let c2 = Contexto { fresco: true, hondo: c.hondo + 1, w: vb[2], h: vb[3] };
                // las flechas no heredan de la línea, pero sí su color si lo piden
                let base = Rc::new(self.c.calcula(self.d, m, e, Falso::No).map(|mut x| {
                    x.relleno_svg = Tinta::Color(NEGRO);
                    x.trazo = Tinta::Nada;
                    x.rayas = Rayas::default();
                    x.ancho_trazo = L::Px(1.0);
                    x
                }).unwrap_or_default());
                for h in self.d.elementos(m).collect::<Vec<_>>() {
                    self.svg_nodo(h, &base, &c2);
                }
                self.m = om;
                self.mi = oi;
            }
        }
    }
    fn tinta(&mut self, t: &Tinta, e: &Rc<Estilo>, op: f32, i: Id, c: &Contexto) -> Option<Pintura> {
        match t {
            Tinta::Nada => None,
            Tinta::Color(x) => {
                let x = con_alfa(e.col(*x), op);
                if x >> 24 == 0 { None } else { Some(Pintura::Color(x)) }
            }
            Tinta::Url(u) => {
                let g = self.d.con_id(u.trim_start_matches('#'));
                if g == 0 { None } else { self.degradado(g, op, i, c) }
            }
        }
    }
    fn degradado(&mut self, g: Id, op: f32, i: Id, c: &Contexto) -> Option<Pintura> {
        if self.d[g].tag == PATTERN {
            return self.trama(g, i, c);
        }
        if !matches!(self.d[g].tag, LINEARGRADIENT | RADIALGRADIENT) {
            return None;
        }
        // puede tomar las paradas y las medidas de otro
        let mut cad = alloc::vec![g];
        while cad.len() < 6 {
            let s = self.d.destino(cad[cad.len() - 1]);
            if s == 0 || cad.contains(&s) {
                break;
            }
            cad.push(s);
        }
        let mut p: Vec<(f32, Color)> = Vec::new();
        for x in &cad {
            let v: Vec<Id> = self.d.elementos(*x).filter(|h| self.d.es(*h, STOP)).collect();
            if v.is_empty() {
                continue;
            }
            let mut min = 0.0f32;
            for h in v {
                let e = if self.d[h].estilo.is_some() { estilo_de(self.d, h) } else {
                    let pe = estilo_de(self.d, i);
                    Rc::new(self.c.calcula(self.d, h, &pe, Falso::No).unwrap_or_default())
                };
                let o = self.d.lon(h, OFFSET, 1.0).unwrap_or(0.0).clamp(0.0, 1.0).max(min);
                min = o;
                p.push((o, con_alfa(e.col(e.color_parada), e.op_parada * op)));
            }
            break;
        }
        if p.is_empty() {
            return None;
        }
        let d = &*self.d;
        let busca = |a: Atomo| cad.iter().find_map(|x| d.attr(*x, a).cloned());
        let usuario = busca(GRADIENTUNITS).is_some_and(|u| &*u == "userSpaceOnUse");
        let (tw, th) = if usuario { (c.w, c.h) } else { (1.0, 1.0) };
        let lon = |a: Atomo, t: f32, z: f32| cad.iter().find_map(|x| d.lon(*x, a, t)).unwrap_or(z);
        let mut m = self.m;
        if !usuario {
            let b = self.caja_propia(i, c)?;
            if b.w <= 0.0 && b.h <= 0.0 {
                return None;
            }
            m = m.por(&Af::mueve(b.x, b.y)).por(&Af::escala(b.w.max(1e-4), b.h.max(1e-4)));
        }
        if let Some(t) = busca(GRADIENTTRANSFORM) {
            m = m.por(&matriz(&t));
        }
        let f = if d[g].tag == LINEARGRADIENT {
            Forma::Lineal([lon(X1, tw, 0.0), lon(Y1, th, 0.0)], [lon(X2, tw, tw), lon(Y2, th, 0.0)])
        } else {
            let (cx, cy, r) = (lon(CX, tw, tw * 0.5), lon(CY, th, th * 0.5), lon(R, tw, tw * 0.5));
            let (fx, fy) = (lon(FX, tw, cx), lon(FY, th, cy));
            if fx == cx && fy == cy { Forma::Radial([cx, cy], [r, r]) } else { Forma::Circulos([fx, fy], 0.0, [cx, cy], r) }
        };
        let repite = busca(SPREADMETHOD).is_some_and(|s| &*s != "pad");
        Some(Pintura::Grad(Rc::new(Grad { f, p, repite }), m))
    }
    fn trama(&mut self, g: Id, i: Id, c: &Contexto) -> Option<Pintura> {
        let usuario = self.d.attr(g, PATTERNUNITS).is_some_and(|u| &**u == "userSpaceOnUse");
        let (x, y, w, h) = if usuario {
            (self.d.lon(g, X, c.w).unwrap_or(0.0), self.d.lon(g, Y, c.h).unwrap_or(0.0), self.d.lon(g, WIDTH, c.w)?, self.d.lon(g, HEIGHT, c.h)?)
        } else {
            let b = self.caja_propia(i, c)?;
            (b.x + self.d.lon(g, X, 1.0).unwrap_or(0.0) * b.w, b.y + self.d.lon(g, Y, 1.0).unwrap_or(0.0) * b.h, self.d.lon(g, WIDTH, 1.0)? * b.w, self.d.lon(g, HEIGHT, 1.0)? * b.h)
        };
        let k = self.m.aumento();
        let (pw, ph) = ((w * k).redondo().clamp(1.0, 1024.0), (h * k).redondo().clamp(1.0, 1024.0));
        let mut hu = Huella(g as u64 + 5_000_000);
        [x, y, w, h, pw, ph].iter().for_each(|v| hu.f(*v));
        let mut t = String::new();
        crate::html::escribe(self.d, g, false, &mut t);
        hu.s(t.as_bytes());
        let l = match self.g.teselas.get(&hu.0) {
            Some(l) => l.clone(),
            None => {
                // se pinta una vez aparte y luego se repite
                let caja = Ent4::n(0, 0, pw as i32, ph as i32);
                let mut a = Arma::nueva(self.d, self.c, self.fu, self.mapas, self.g, pw, ph);
                a.m = Af::escala(pw / w, ph / h);
                let e = estilo_de(a.d, g);
                let c2 = Contexto { w, h, fresco: true, hondo: c.hondo + 1 };
                let vb = a.d.attr(g, VIEWBOX).map(|v| numeros(v)).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
                if let Some(v) = vb {
                    a.m = a.m.por(&encaja(&v, "", Caj::n(0.0, 0.0, w, h)));
                }
                for n in a.d.elementos(g).collect::<Vec<_>>() {
                    a.svg_nodo(n, &e, &c2);
                }
                let li = core::mem::take(&mut a.l);
                let mut pn = Pincel::default();
                pn.empieza(Lienzo::nuevo(caja), caja);
                li.pinta(&mut pn, self.fu, self.mapas, caja);
                let l = Rc::new(pn.acaba());
                self.g.teselas.insert(hu.0, l.clone());
                l
            }
        };
        let mut m = self.m;
        if let Some(t) = self.d[g].attrs.iter().find(|a| &**self.d.at.txt(a.0) == "patternTransform") {
            m = m.por(&matriz(&t.1));
        }
        Some(Pintura::Imagen(l, m.por(&Af::mueve(x, y)).por(&Af::escala(w / pw, h / ph)), true, true))
    }
    /// Los filtros de <filter> que se saben hacer: difuminar y sombra. Dice también si encima va el dibujo sin tocar.
    fn filtro_svg(&self, u: &str) -> (Vec<Filtro>, bool) {
        let f = self.d.con_id(u.trim().trim_start_matches("url(").trim_end_matches(')').trim_matches(|c| c == '"' || c == '\'').trim_start_matches('#'));
        let (mut r, mut junta) = (Vec::new(), false);
        if f == 0 {
            return (r, false);
        }
        for h in self.d.elementos(f) {
            let at = |n: &str| self.d[h].attrs.iter().find(|a| &**self.d.at.txt(a.0) == n).map(|a| a.1.clone());
            let num = |n: &str, z: f32| at(n).and_then(|v| numero(v.as_bytes())).map_or(z, |v| v.0);
            match &**self.d.at.txt(self.d[h].tag) {
                "feGaussianBlur" => r.push(Filtro::Desenfoca(num("stdDeviation", 0.0))),
                "feDropShadow" => {
                    let c = at("flood-color").and_then(|c| color(&crate::css::trocea(&c), &Cx { em: 16.0, rem: 16.0, vw: 0.0, vh: 0.0, lh: 16.0, color: NEGRO })).unwrap_or(NEGRO);
                    r.push(Filtro::Sombra(num("dx", 2.0), num("dy", 2.0), num("stdDeviation", 2.0), con_alfa(c, num("flood-opacity", 1.0))));
                }
                "feMerge" | "feBlend" | "feComposite" => junta = true,
                _ => {}
            }
        }
        junta &= r.iter().any(|f| matches!(f, Filtro::Desenfoca(_)));
        (r, junta)
    }
    fn corte_svg(&mut self, u: &str, i: Id, c: &Contexto) -> Option<Camino> {
        let k = self.d.con_id(u.trim().trim_start_matches("url(").trim_end_matches(')').trim_matches(|c| c == '"' || c == '\'').trim_start_matches('#'));
        if k == 0 || self.d[k].tag != CLIPPATH {
            return None;
        }
        let mut m = Af::ID;
        if self.d.attr(k, CLIPPATHUNITS).is_some_and(|u| &**u == "objectBoundingBox") {
            let b = self.caja_propia(i, c)?;
            m = Af::mueve(b.x, b.y).por(&Af::escala(b.w, b.h));
        }
        let mut p = Camino::default();
        for h in self.d.elementos(k) {
            let h2 = if self.d[h].tag == USE { self.d.destino(h) } else { h };
            if h2 != 0 && let Some(f) = forma(self.d, h2, c) {
                let t = self.d.attr(h, TRANSFORM).map_or(Af::ID, |t| matriz(t));
                p.anade(&f, &m.por(&t));
            }
        }
        Some(p)
    }
    fn svg_texto(&mut self, i: Id, e: &Rc<Estilo>, c: &Contexto) {
        struct Trozo {
            t: String,
            e: Rc<Estilo>,
            n: Id,
            x: Option<f32>,
            y: Option<f32>,
            dx: f32,
            dy: f32,
        }
        fn junta(s: &mut Arma, i: Id, e: &Rc<Estilo>, c: &Contexto, v: &mut Vec<Trozo>, ini: &mut (Option<f32>, Option<f32>, f32, f32)) {
            // las medidas en «em» son de la letra del propio texto (el truco de los iconos con un emoji: y=".9em")
            let prim = |s: &Arma, a: Atomo, t: f32| match s.d.attr(i, a).filter(|t| t.trim().ends_with("em") && !t.trim().ends_with("rem")).and_then(|t| numero(t.trim().as_bytes())) {
                Some(v) => Some(v.0 * e.tam),
                None => s.d.lon(i, a, t),
            };
            if let Some(x) = prim(s, X, c.w) {
                ini.0 = Some(x);
            }
            if let Some(y) = prim(s, Y, c.h) {
                ini.1 = Some(y);
            }
            let em = |s: &Arma, a: Atomo| s.d.attr(i, a).and_then(|t| numero(t.trim().as_bytes()).map(|v| if t.trim().ends_with("em") { v.0 * e.tam } else { v.0 })).unwrap_or(0.0);
            ini.2 += em(s, DX);
            ini.3 += em(s, DY);
            for h in s.d.hijos(i).collect::<Vec<_>>() {
                if s.d[h].tipo == Tipo::Texto {
                    let crudo = s.d[h].texto.clone();
                    let mut t = String::new();
                    let mut esp = v.last().is_none_or(|x: &Trozo| x.t.ends_with(' '));
                    for ch in crudo.chars() {
                        if ch.is_ascii_whitespace() {
                            if !esp {
                                t.push(' ');
                            }
                            esp = true;
                        } else {
                            t.push(ch);
                            esp = false;
                        }
                    }
                    if t.is_empty() {
                        continue;
                    }
                    let q = core::mem::take(ini);
                    v.push(Trozo { t, e: e.clone(), n: i, x: q.0, y: q.1, dx: q.2, dy: q.3 });
                } else if matches!(s.d[h].tag, TSPAN | A | TEXTPATH) {
                    let eh = if c.fresco || s.d[h].estilo.is_none() { Rc::new(s.c.calcula(s.d, h, e, Falso::No).unwrap_or_default()) } else { s.est(h) };
                    if eh.display != Display::Nada {
                        junta(s, h, &eh, c, v, ini);
                    }
                }
            }
        }
        let mut v = Vec::new();
        junta(self, i, e, c, &mut v, &mut (Some(0.0), Some(0.0), 0.0, 0.0));
        if let Some(u) = v.last_mut() {
            u.t.truncate(u.t.trim_end().len());
        }
        let anchos: Vec<f32> = v.iter().map(|t| {
            let ca = self.fu.cara(&t.e.familia, t.e.peso.0, t.e.cursiva);
            self.fu.ancho(&ca, &t.t, t.e.tam, t.e.sep_letra)
        }).collect();
        let (mut x, mut y) = (0.0, 0.0);
        let mut k = 0;
        while k < v.len() {
            // un tramo: hasta el siguiente que diga su propia x
            let mut z = k + 1;
            while z < v.len() && v[z].x.is_none() {
                z += 1;
            }
            x = v[k].x.unwrap_or(x);
            let tot: f32 = (k..z).map(|j| anchos[j] + v[j].dx).sum();
            x -= match v[k].e.ancla {
                Ancla::Ini => 0.0,
                Ancla::Medio => tot / 2.0,
                Ancla::Fin => tot,
            };
            for j in k..z {
                let t = &v[j];
                y = t.y.unwrap_or(y) + t.dy;
                x += t.dx;
                let ca = self.fu.cara(&t.e.familia, t.e.peso.0, t.e.cursiva);
                let (a, b, _) = self.fu.medidas(&ca, t.e.tam);
                let baja = match t.e.base_svg {
                    BaseSvg::Medio => self.fu.alto_x(&ca, t.e.tam) / 2.0,
                    BaseSvg::Central => (a - b) / 2.0,
                    BaseSvg::Colgada => a * 0.8,
                    BaseSvg::Arriba => a,
                    BaseSvg::Abajo | BaseSvg::Ideo => -b,
                    _ => 0.0,
                };
                let te = t.e.clone();
                if te.visible == Visible::Si {
                    if let Some(p) = self.tinta(&te.relleno_svg.clone(), &te, te.op_relleno * if t.n == i { 1.0 } else { te.opacidad }, i, c) {
                        self.texto(&ca, &t.t, x, y + baja, te.tam, te.sep_letra, anchos[j], p);
                    }
                    if self.se_toca(t.n, &te) {
                        self.toca(t.n, Caj::n(x, y + baja - a, anchos[j], a + b), [0.0; 4], None);
                    }
                }
                x += anchos[j];
            }
            k = z;
        }
    }
}
/// Lo que mide por sí mismo un dibujo SVG suelto.
pub fn medidas(t: &str) -> (f32, f32) {
    let cab = &t[t.find("<svg").unwrap_or(0)..];
    let cab = &cab[..cab.find('>').unwrap_or(cab.len())];
    let at = |n: &str| -> Option<&str> {
        let p = cab.find(&alloc::format!(" {n}="))? + n.len() + 2;
        let c = cab[p..].chars().next()?;
        cab[p + 1..].split(c).next()
    };
    let num = |n: &str| at(n).filter(|v| !v.contains('%')).and_then(|v| numero(v.trim().as_bytes())).map(|v| v.0);
    let vb = at("viewBox").map(numeros).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    match (num("width"), num("height"), vb) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, Some(v)) => (w, w * v[3] / v[2]),
        (None, Some(h), Some(v)) => (h * v[2] / v[3], h),
        (_, _, Some(v)) => (v[2], v[3]),
        (w, h, _) => (w.unwrap_or(300.0), h.unwrap_or(150.0)),
    }
}
/// Pinta un SVG suelto (una imagen de fondo, un <img>) en un lienzo de w × h.
pub fn a_lienzo(t: &str, w: f32, h: f32, fu: &mut Fuentes) -> Lienzo {
    let caja = Ent4::n(0, 0, w as i32, h as i32);
    let mut d = Dom::default();
    let mut c = Cascada::nueva(&mut d.at);
    let doc = d.doc;
    crate::html::analiza(&mut d, &t[t.find("<svg").unwrap_or(0)..], doc, true);
    let r = d.elementos(doc).find(|i| d.es(*i, SVG)).unwrap_or(0);
    let mut l = Lienzo::nuevo(caja);
    if r == 0 {
        return l;
    }
    let mut hojas = Vec::new();
    let mut j = d.sigue(r, r);
    while j != 0 {
        if d.es(j, STYLE) {
            let mut x = crate::css::Hoja::default();
            let s = d.texto_de(j);
            x.lee(&mut d.at, &s);
            hojas.push(Rc::new(x));
        }
        j = d.sigue(j, r);
    }
    c.pon(hojas);
    crate::doc::estilos_de(&mut d, &mut c, r, &Rc::default());
    let (mut mapas, mut g) = (alloc::vec![Mapa::default()], Guardado::default());
    let mut a = Arma::nueva(&mut d, &mut c, fu, &mut mapas, &mut g, w, h);
    a.svg(r, Caj::n(0.0, 0.0, w, h));
    let li = core::mem::take(&mut a.l);
    let mut pn = Pincel::default();
    pn.empieza(core::mem::take(&mut l), caja);
    li.pinta(&mut pn, fu, &mapas, caja);
    pn.acaba()
}
/// De las medidas de un elemento a la ventana, y el tamaño del dibujo que lo lleva.
fn camino_a_ventana(d: &Dom, i: Id) -> Option<(Af, Contexto)> {
    let mut m = Af::ID;
    let mut p = i;
    // el <svg> de fuera y las medidas de su dibujo
    let mut raiz = 0;
    while p != 0 && d[p].svg {
        if d[p].tag == SVG {
            raiz = p;
        }
        p = d[p].padre;
    }
    if raiz == 0 {
        return None;
    }
    let k = &d[raiz].caja;
    let r = Caj::n(k.ax, k.ay, k.w, k.h).mete(k.bor).mete(k.rel);
    let vb = d.attr(raiz, VIEWBOX).map(|v| numeros(v)).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    let par = d.attr(raiz, PRESERVEASPECTRATIO).cloned().unwrap_or_default();
    let (mv, w, h) = match &vb {
        Some(v) => (encaja(v, &par, r), v[2], v[3]),
        None => (Af::mueve(r.x, r.y), r.w, r.h),
    };
    let mut q = i;
    while q != raiz && q != 0 {
        if let Some(e) = &d[q].estilo && e.con_tf() {
            let (ox, oy) = (e.origen_t.0.o0(Some(w)), e.origen_t.1.o0(Some(h)));
            m = Af::mueve(ox, oy).por(&e.traslada.matriz(w, h)).por(&e.rota.matriz(w, h)).por(&e.escalado.matriz(w, h)).por(&e.transforma.matriz(w, h)).por(&Af::mueve(-ox, -oy)).por(&m);
        } else if let Some(t) = d.attr(q, TRANSFORM) {
            m = matriz(t).por(&m);
        }
        q = d[q].padre;
    }
    Some((mv.por(&m), Contexto { w, h, fresco: false, hondo: 0 }))
}
/// La caja en la ventana de algo que va dentro de un <svg>.
pub fn rect(d: &Dom, i: Id) -> Caj {
    let Some((m, c)) = camino_a_ventana(d, i) else { return Caj::default() };
    propia(d, i, &c).map_or(Caj::default(), |b| m.caja(b))
}
/// getScreenCTM: del dibujo a la ventana.
pub fn a_ventana(d: &Dom, i: Id) -> Af { camino_a_ventana(d, i).map_or(Af::ID, |x| x.0) }
/// El camino de una figura (getTotalLength y getPointAtLength).
pub fn trazado(d: &Dom, i: Id) -> Camino { forma(d, i, &Contexto { w: 100.0, h: 100.0, fresco: false, hondo: 0 }).unwrap_or_default() }
/// getBBox: la caja en las medidas del dibujo.
pub fn bbox(d: &Dom, i: Id) -> Caj { propia(d, i, &Contexto { w: 100.0, h: 100.0, fresco: false, hondo: 0 }).unwrap_or_default() }
fn propia(d: &Dom, i: Id, c: &Contexto) -> Option<Caj> {
    if d[i].tag == TEXT || d[i].tag == TSPAN {
        // a ojo: sin las letras a mano no se puede afinar más
        let e = d[i].estilo.clone().unwrap_or_default();
        let n = d.texto_junto(i).chars().count() as f32;
        let w = n * e.tam * 0.55;
        let x = d.lon(i, X, c.w).unwrap_or(0.0) - match e.ancla {
            Ancla::Ini => 0.0,
            Ancla::Medio => w / 2.0,
            Ancla::Fin => w,
        };
        return Some(Caj::n(x, d.lon(i, Y, c.h).unwrap_or(0.0) - e.tam * 0.8, w, e.tam));
    }
    if matches!(d[i].tag, G | SVG | USE | A) {
        let mut r: Option<Caj> = None;
        for h in d.elementos(i) {
            if let Some(q) = propia(d, h, c) {
                let q = d.attr(h, TRANSFORM).map_or(q, |t| matriz(t).caja(q));
                r = Some(r.map_or(q, |r| r.une(&q)));
            }
        }
        return r;
    }
    forma(d, i, c).map(|p| p.caja())
}
