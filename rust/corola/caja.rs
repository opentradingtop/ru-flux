//! Colocar: el tamaño y el sitio de cada caja (bloques y líneas de texto; flex, grid y tablas están en rejilla.rs).
use crate::base::*;
use crate::dom::*;
use crate::fuentes::{Cara, Fuentes};
use crate::props::*;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

/// Sitio que hay para una caja: medido, lo menos posible o lo que quiera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Esp {
    Px(f32),
    Min,
    Max,
}
impl Esp {
    pub fn px(self) -> f32 {
        match self {
            Esp::Px(v) => v,
            Esp::Min => 0.0,
            Esp::Max => 1e7,
        }
    }
    pub fn def(self) -> Option<f32> { if let Esp::Px(v) = self { Some(v) } else { None } }
    pub fn menos(self, d: f32) -> Esp { if let Esp::Px(v) = self { Esp::Px((v - d).max(0.0)) } else { self } }
}
/// Lo que se le dice a una caja al colocarla: medidas impuestas (con borde), sitio, y medidas de la caja de fuera para los %.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ent {
    pub w: Option<f32>,
    pub h: Option<f32>,
    pub dw: Esp,
    pub pw: Option<f32>,
    pub ph: Option<f32>,
    /// Es la colocación de verdad (y no una medida).
    pub fin: bool,
    /// Sus márgenes no se juntan con los de dentro.
    pub raiz: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sal {
    pub w: f32,
    pub h: f32,
    /// Altura de la primera línea base, desde el borde de arriba (NaN si no hay).
    pub base: f32,
    pub mt: Marg,
    pub mb: Marg,
}
/// Márgenes que se juntan: el mayor de los positivos y el menor de los negativos.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Marg(pub f32, pub f32);
impl Marg {
    pub fn de(v: f32) -> Marg { Marg(v.max(0.0), v.min(0.0)) }
    pub fn con(self, o: Marg) -> Marg { Marg(self.0.max(o.0), self.1.min(o.1)) }
    pub fn da(self) -> f32 { self.0 + self.1 }
}
/// Un trozo de línea: texto, o una caja metida en la línea.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frag {
    pub n: Id,
    /// 0 texto, 1 caja, 2 empieza un elemento, 3 acaba, 4 marca de sitio de algo con posición.
    pub k: u8,
    pub ini: u32,
    pub fin: u32,
    pub x: f32,
    pub w: f32,
    /// Línea base, contada desde el borde de arriba de la caja que lo contiene.
    pub y: f32,
    pub sube: f32,
    pub baja: f32,
    /// Hueco de más en cada espacio (texto justificado).
    pub just: f32,
}
#[derive(Clone, Debug, Default)]
pub struct Linea {
    pub y: f32,
    pub h: f32,
    pub f: Vec<Frag>,
}
#[derive(Default)]
pub struct Caja {
    pub hay: bool,
    /// Respecto a qué caja van x e y (a su borde).
    pub cont: Id,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub bor: [f32; 4],
    pub rel: [f32; 4],
    pub mar: [f32; 4],
    /// Hasta dónde llega lo de dentro (para el desplazamiento).
    pub cw: f32,
    pub ch: f32,
    pub lineas: Vec<Linea>,
    pub texto: Rc<str>,
    /// Los trozos de un elemento en línea: x, y, w, h y si es el primero o el último.
    pub trozos: Vec<(Caj, bool, bool)>,
    /// Sitio donde habría caído si no tuviera `position: absolute`.
    pub est: (f32, f32),
    pub cont_est: Id,
    pub escapan: Vec<Id>,
    /// Bordes que no se pintan porque los pone la celda de al lado.
    pub sin: u8,
    memo: Vec<(Ent, Sal)>,
    hecho: Option<(Ent, Sal)>,
    /// Sitio en la ventana (se calcula al pintar).
    pub ax: f32,
    pub ay: f32,
    pub pega: (f32, f32),
}
#[derive(Clone, Copy)]
pub struct Flote {
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    izq: bool,
}
impl Caja {
    /// Olvida lo medido: habrá que colocarla de nuevo.
    pub fn olvida(&mut self) {
        self.memo.clear();
        self.hecho = None;
    }
}
pub struct Medidas {
    pub bor: [f32; 4],
    pub rel: [f32; 4],
    pub w: Option<f32>,
    pub h: Option<f32>,
    pub min_w: f32,
    pub max_w: f32,
    pub min_h: f32,
    pub max_h: f32,
    pub bx: f32,
    pub by: f32,
}
pub struct Maq<'a> {
    pub d: &'a mut Dom,
    pub fu: &'a mut Fuentes,
    /// Medidas propias de imágenes, vídeos y lienzos, por número de mapa.
    pub mapas: &'a dyn Fn(u32) -> Option<(f32, f32)>,
    pub vw: f32,
    pub vh: f32,
    pub abs: Vec<Id>,
    pub flotes: Vec<Flote>,
    pub orig: (f32, f32),
    pub baja_dentro: f32,
}
pub fn estilo_de(d: &Dom, mut i: Id) -> Rc<Estilo> {
    while i != 0 {
        if let Some(e) = &d[i].estilo {
            return e.clone();
        }
        i = d[i].padre;
    }
    Rc::default()
}
enum Hijo {
    Bloque(Id),
    Linea(Vec<Id>),
    Abs(Id),
    Flota(Id),
}

impl Maq<'_> {
    pub fn est(&self, i: Id) -> Rc<Estilo> { estilo_de(self.d, i) }
    /// Coloca todo el documento en la ventana.
    pub fn todo(&mut self) {
        let r = self.d.raiz();
        if r == 0 {
            return;
        }
        let doc = self.d.doc;
        let e = self.est(r);
        self.d[doc].est &= !MAQUETA;
        let (vw, vh) = (self.vw, self.vh);
        self.abs.clear();
        let c = &mut self.d[doc].caja;
        (c.w, c.h, c.hay, c.cw, c.ch) = (vw, vh, true, 0.0, 0.0);
        if e.display == Display::Nada {
            self.d[r].caja.hay = false;
            return;
        }
        let m = self.margenes(&e, Some(vw));
        let w = e.ancho.da(Some(vw)).unwrap_or(vw - m[1] - m[3]);
        let ancho = if e.ancho.es_auto() { Some(w) } else { None };
        let s = self.pon(r, Ent { w: ancho, h: None, dw: Esp::Px(vw), pw: Some(vw), ph: Some(vh), fin: true, raiz: true });
        let x = if e.mar_izquierda.es_auto() && e.mar_derecha.es_auto() { ((vw - s.w) / 2.0).max(0.0) } else { m[3] };
        self.sitio(r, doc, x, m[0]);
        self.absolutos(doc);
        let (mut cw, mut ch) = (0.0f32, m[0] + s.h + m[2]);
        let c = &self.d[r].caja;
        cw = cw.max(c.x + c.w).max(c.x + c.bor[3] + c.cw);
        ch = ch.max(c.y + c.bor[0] + c.ch);
        // lo que sobresale con position: absolute también cuenta
        let d = &mut self.d[doc].caja;
        d.cw = d.cw.max(cw);
        d.ch = d.ch.max(ch);
    }
    pub fn sitio(&mut self, i: Id, cont: Id, x: f32, y: f32) {
        let c = &mut self.d[i].caja;
        (c.cont, c.x, c.y) = (cont, x, y);
        c.trozos.clear();
        // position: relative se corre desde su sitio sin mover a los demás
        let e = self.est(i);
        if e.posicion == Posicion::Relativa {
            let (pw, ph) = {
                let p = &self.d[cont].caja;
                ((p.w - p.bor[1] - p.bor[3] - p.rel[1] - p.rel[3]).max(0.0), (p.h - p.bor[0] - p.bor[2] - p.rel[0] - p.rel[2]).max(0.0))
            };
            let (dx, dy) = corrida(&e, pw, ph);
            let c = &mut self.d[i].caja;
            c.x += dx;
            c.y += dy;
        }
    }
    pub fn margenes(&self, e: &Estilo, pw: Option<f32>) -> [f32; 4] { [e.mar_arriba.o0(pw), e.mar_derecha.o0(pw), e.mar_abajo.o0(pw), e.mar_izquierda.o0(pw)] }
    pub fn medidas(&self, i: Id, e: &Estilo, n: &Ent) -> Medidas {
        let mut bor = e.bordes();
        let sin = self.d[i].caja.sin;
        for (k, b) in bor.iter_mut().enumerate() {
            if sin >> k & 1 != 0 {
                *b = 0.0;
            }
        }
        let rel = [e.rel_arriba.o0(n.pw).max(0.0), e.rel_derecha.o0(n.pw).max(0.0), e.rel_abajo.o0(n.pw).max(0.0), e.rel_izquierda.o0(n.pw).max(0.0)];
        let (bx, by) = (bor[1] + bor[3] + rel[1] + rel[3], bor[0] + bor[2] + rel[0] + rel[2]);
        let ax = |v: Option<f32>| v.map(|v| if e.con_borde { v.max(bx) } else { v.max(0.0) + bx });
        let ay = |v: Option<f32>| v.map(|v| if e.con_borde { v.max(by) } else { v.max(0.0) + by });
        let mut w = ax(e.ancho.da(n.pw));
        let mut h = ay(e.alto.da(n.ph));
        let (min_w, max_w) = (ax(e.min_ancho.da(n.pw)).unwrap_or(0.0).max(bx), ax(e.max_ancho.da(n.pw)).unwrap_or(f32::MAX));
        let (min_h, max_h) = (ay(e.min_alto.da(n.ph)).unwrap_or(0.0).max(by), ay(e.max_alto.da(n.ph)).unwrap_or(f32::MAX));
        w = w.map(|v| v.min(max_w).max(min_w));
        h = h.map(|v| v.min(max_h).max(min_h));
        if let Some(r) = e.proporcion && r > 0.0 {
            let (kx, ky) = if e.con_borde { (0.0, 0.0) } else { (bx, by) };
            let (tw, th) = (n.w.or(w), n.h.or(h));
            if let (Some(tw), None) = (tw, th) {
                h = Some((((tw - kx) / r) + ky).min(max_h).max(min_h));
            } else if let (None, Some(th)) = (tw, th) {
                w = Some((((th - ky) * r) + kx).min(max_w).max(min_w));
            }
        }
        Medidas { bor, rel, w, h, min_w, max_w, min_h, max_h, bx, by }
    }
    /// Coloca (o mide) una caja. Lo ya hecho con las mismas medidas no se repite.
    pub fn pon(&mut self, i: Id, n: Ent) -> Sal {
        if self.d[i].est & MAQUETA != 0 {
            self.d[i].est &= !MAQUETA;
            let c = &mut self.d[i].caja;
            c.memo.clear();
            c.hecho = None;
        }
        let libre = self.flotes.is_empty();
        if libre {
            let c = &self.d[i].caja;
            if n.fin {
                if let Some((k, s)) = &c.hecho && *k == n {
                    let s = *s;
                    let v = c.escapan.clone();
                    self.abs.extend(v);
                    return s;
                }
            } else if let Some((_, s)) = c.memo.iter().find(|(k, _)| *k == n) {
                return *s;
            } else if let Some((k, s)) = &c.hecho && (Ent { fin: false, ..*k }) == n {
                return *s;
            }
        }
        let antes = self.abs.len();
        let e = self.est(i);
        let (dentro_f, orig) = (core::mem::take(&mut self.flotes), self.orig);
        let raiz = n.raiz || !matches!(e.display, Display::Bloque | Display::Lista) || e.recorta() || e.flota != Flota::No || e.fuera();
        if !raiz {
            self.flotes = dentro_f.clone();
        }
        let s = match self.tipo_caja(i, &e) {
            0 => self.reemplazada(i, &e, n),
            1 => self.flex(i, &e, n),
            2 => self.grid(i, &e, n),
            3 => self.tabla(i, &e, n),
            _ => self.bloque(i, &e, Ent { raiz, ..n }),
        };
        if raiz {
            self.flotes = dentro_f;
        }
        self.orig = orig;
        if n.fin {
            let m = self.medidas(i, &e, &n);
            let mar = self.margenes(&e, n.pw);
            let c = &mut self.d[i].caja;
            (c.hay, c.w, c.h, c.bor, c.rel, c.mar) = (true, s.w, s.h, m.bor, m.rel, mar);
            if self.abs.len() > antes {
                self.abs_en_linea(i, antes);
            }
            if e.encierra() {
                // los hijos con posición que esperaban a su caja
                let mios: Vec<Id> = self.abs.split_off(antes);
                let fuera_t = !e.con_tf() && e.filtro.0.is_empty() && e.cristal.0.is_empty();
                let (quedan, siguen): (Vec<Id>, Vec<Id>) = mios.into_iter().partition(|a| !(fuera_t && self.est(*a).posicion == Posicion::Fija));
                self.coloca_abs(i, &quedan);
                self.abs.extend(siguen);
            }
            self.d[i].caja.escapan = self.abs[antes..].to_vec();
            self.extiende(i, &e);
        }
        let c = &mut self.d[i].caja;
        if n.fin {
            c.hecho = if libre { Some((n, s)) } else { None };
        } else if libre {
            if c.memo.len() > 12 {
                c.memo.clear();
            }
            c.memo.push((n, s));
        }
        s
    }
    fn tipo_caja(&self, i: Id, e: &Estilo) -> u8 {
        if self.d.reemplaza(i, e) {
            return 0;
        }
        match e.display {
            Display::Flex | Display::LineaFlex => 1,
            Display::Grid | Display::LineaGrid => 2,
            Display::Tabla | Display::LineaTabla => 3,
            _ => 4,
        }
    }
    /// Hasta dónde llega el contenido, para saber cuánto se puede desplazar.
    fn extiende(&mut self, i: Id, e: &Estilo) {
        let c = &self.d[i].caja;
        let (mut cw, mut ch) = ((c.w - c.bor[1] - c.bor[3]).max(0.0), (c.h - c.bor[0] - c.bor[2]).max(0.0));
        let (bl, bt, pr, pb, pt) = (c.bor[3], c.bor[0], c.rel[1], c.rel[2], c.rel[0]);
        if self.d[i].tag == TEXTAREA {
            // el texto escrito, aunque no quepa
            let v = self.d.valor(i);
            let r = Caj::n(0.0, 0.0, c.w, c.h).mete(c.bor).mete(c.rel);
            let w = crate::campo::escrito(self.d, self.fu, i, e, r, &v);
            ch = ch.max(w.l.len() as f32 * w.lh + pt + pb);
        }
        for l in &self.d[i].caja.lineas {
            ch = ch.max(l.y + l.h - bt + if e.recorta() { pb } else { 0.0 });
            if let Some(f) = l.f.last() {
                cw = cw.max(f.x + f.w - bl + if e.recorta() { pr } else { 0.0 });
            }
        }
        let mut j = self.d.sigue(i, i);
        // solo las cajas colocadas respecto a esta
        while j != 0 {
            let n = &self.d[j];
            let q = &n.caja;
            if n.estilo.as_ref().is_none_or(|e| e.display == Display::Nada) {
                j = self.d.salta(j, i);
                continue;
            }
            if q.cont == i && q.hay {
                let es = n.estilo.as_ref().unwrap();
                let (mr, mb) = if e.recorta() && !es.fuera() { (q.mar[1].max(0.0) + pr, q.mar[2].max(0.0) + pb) } else { (0.0, 0.0) };
                if es.posicion != Posicion::Fija {
                    let (mut r, mut b) = (q.x + q.w - bl + mr, q.y + q.h - bt + mb);
                    if !es.recorta() {
                        r = r.max(q.x + q.bor[3] + q.cw - bl);
                        b = b.max(q.y + q.bor[0] + q.ch - bt);
                    }
                    cw = cw.max(r);
                    ch = ch.max(b);
                }
                j = self.d.salta(j, i);
                continue;
            }
            j = self.d.sigue(j, i);
        }
        let c = &mut self.d[i].caja;
        (c.cw, c.ch) = (cw, ch);
    }
    pub fn absolutos(&mut self, i: Id) {
        let v = core::mem::take(&mut self.abs);
        self.coloca_abs(i, &v);
    }
    /// Los que tienen por caja un elemento en línea (`position: relative` en un <span>).
    fn abs_en_linea(&mut self, i: Id, antes: usize) {
        for a in self.abs.split_off(antes) {
            let mut p = self.d[a].padre;
            let mut cb = 0;
            while p != i && p != 0 {
                if self.d[p].estilo.as_ref().is_some_and(|e| e.display == Display::Linea && e.encierra()) && !self.d[p].caja.trozos.is_empty() {
                    cb = p;
                    break;
                }
                p = self.d[p].padre;
            }
            if cb == 0 || self.est(a).posicion == Posicion::Fija { self.abs.push(a) } else { self.coloca_abs(cb, &[a]) }
        }
    }
    fn coloca_abs(&mut self, cb: Id, v: &[Id]) {
        for a in v {
            let e = self.est(*a);
            let doc = self.d.doc;
            let fija = e.posicion == Posicion::Fija;
            let c = &self.d[cb].caja;
            let (px, py, pw, ph) = (c.bor[3], c.bor[0], (c.w - c.bor[1] - c.bor[3]).max(0.0), (c.h - c.bor[0] - c.bor[2]).max(0.0));
            // el sitio que tendría sin posición, visto desde esta caja
            let (mut sx, mut sy) = self.d[*a].caja.est;
            let mut p = self.d[*a].caja.cont_est;
            let en_linea = !self.d[cb].caja.trozos.is_empty();
            let tope = if en_linea { self.d[cb].caja.cont } else { cb };
            while p != tope && p != 0 && p != doc {
                let c = &self.d[p].caja;
                sx += c.x;
                sy += c.y;
                p = c.cont;
            }
            if en_linea {
                sx -= self.d[cb].caja.x;
                sy -= self.d[cb].caja.y;
            }
            let (l, r, t, b) = (e.izquierda.da(Some(pw)), e.derecha.da(Some(pw)), e.arriba.da(Some(ph)), e.abajo.da(Some(ph)));
            let m = self.margenes(&e, Some(pw));
            let mut n = Ent { w: None, h: None, dw: Esp::Px((pw - l.unwrap_or(0.0) - r.unwrap_or(0.0) - m[1] - m[3]).max(0.0)), pw: Some(pw), ph: Some(ph), fin: false, raiz: true };
            let propia = self.tipo_caja(*a, &e) == 0 && self.d[*a].tag != SVG || e.proporcion.is_some() && e.alto.da(Some(ph)).is_some();
            let med = self.medidas(*a, &e, &n);
            if e.ancho.es_auto() && !propia && let (Some(l), Some(r)) = (l, r) {
                n.w = Some((pw - l - r - m[1] - m[3]).min(med.max_w).max(med.min_w));
            }
            if e.alto.es_auto() && !propia && !(e.proporcion.is_some() && (n.w.is_some() || med.w.is_some())) && let (Some(t), Some(b)) = (t, b) {
                n.h = Some((ph - t - b - m[0] - m[2]).min(med.max_h).max(med.min_h));
            }
            n.fin = true;
            let s = self.pon(*a, n);
            let eje = |ini: Option<f32>, fin: Option<f32>, tam: f32, w: f32, m0: f32, m1: f32, a0: bool, a1: bool, est: f32| match (ini, fin) {
                (Some(i), Some(f)) => {
                    let libre = tam - i - f - w - m0 - m1;
                    match (a0, a1) {
                        (true, true) => i + (libre / 2.0).max(0.0),
                        (true, false) => i + libre,
                        _ => i + m0,
                    }
                }
                (Some(i), None) => i + m0,
                (None, Some(f)) => tam - f - w - m1,
                _ => est + m0,
            };
            let x = eje(l, r, pw, s.w, m[3], m[1], e.mar_izquierda.es_auto(), e.mar_derecha.es_auto(), sx - px) + px;
            let y = eje(t, b, ph, s.h, m[0], m[2], e.mar_arriba.es_auto(), e.mar_abajo.es_auto(), sy - py) + py;
            self.sitio(*a, cb, x, y);
            if cb == doc && !fija {
                let c = &self.d[*a].caja;
                let (r, b) = (c.x + c.w.max(c.cw), c.y + c.h.max(c.ch));
                let d = &mut self.d[doc].caja;
                d.cw = d.cw.max(r);
                d.ch = d.ch.max(b);
            }
        }
    }
    /// Los hijos que hacen caja, con ::before y ::after, y abriendo los `display: contents`.
    pub fn hijos(&self, i: Id) -> Vec<Id> {
        let mut r = Vec::new();
        self.hijos_en(i, &mut r);
        r
    }
    fn hijos_en(&self, i: Id, r: &mut Vec<Id>) {
        let n = &self.d[i];
        if n.antes != 0 {
            r.push(n.antes);
        }
        for h in self.d.hijos(i) {
            let x = &self.d[h];
            match x.tipo {
                Tipo::Texto => if !x.texto.is_empty() { r.push(h) },
                Tipo::Elem => match x.estilo.as_ref().map(|e| e.display) {
                    None | Some(Display::Nada | Display::Columna | Display::GrupoCol) => {}
                    Some(Display::Contenido) => self.hijos_en(h, r),
                    _ => r.push(h),
                },
                _ => {}
            }
        }
        if n.despues != 0 {
            r.push(n.despues);
        }
    }
    pub fn blanco(&self, i: Id) -> bool { self.d[i].tipo == Tipo::Texto && self.d[i].texto.bytes().all(|b| b.is_ascii_whitespace()) }
    fn grupos(&self, i: Id) -> Vec<Hijo> {
        let mut r: Vec<Hijo> = Vec::new();
        let mut l: Vec<Id> = Vec::new();
        let cierra = |l: &mut Vec<Id>, r: &mut Vec<Hijo>| {
            let nada = l.iter().all(|x| self.blanco(*x) && !matches!(self.est(*x).blancos, Blancos::Pre | Blancos::PreParte | Blancos::PreParteE));
            if nada { l.clear() } else { r.push(Hijo::Linea(core::mem::take(l))) }
        };
        for h in self.hijos(i) {
            let x = &self.d[h];
            if x.tipo == Tipo::Texto {
                l.push(h);
                continue;
            }
            let e = self.est(h);
            if e.fuera() {
                if l.is_empty() { r.push(Hijo::Abs(h)) } else { l.push(h) }
            } else if e.flota != Flota::No {
                if l.iter().all(|x| self.blanco(*x)) { r.push(Hijo::Flota(h)) } else { l.push(h) }
            } else if e.display.en_linea() {
                // un elemento en línea con bloques dentro se trata como bloque
                if e.display == Display::Linea && x.tag != BR && x.tipo == Tipo::Elem && !x.svg && self.tipo_caja(h, &e) != 0 && self.lleva_bloques(h) {
                    cierra(&mut l, &mut r);
                    r.push(Hijo::Bloque(h));
                } else {
                    l.push(h);
                }
            } else {
                cierra(&mut l, &mut r);
                r.push(Hijo::Bloque(h));
            }
        }
        cierra(&mut l, &mut r);
        r
    }
    fn lleva_bloques(&self, i: Id) -> bool {
        self.d.elementos(i).any(|h| {
            let e = self.est(h);
            e.display != Display::Nada && !e.fuera() && e.flota == Flota::No && (!e.display.en_linea() || e.display == Display::Linea && self.tipo_caja(h, &e) != 0 && self.lleva_bloques(h))
        })
    }

    fn bloque(&mut self, i: Id, e: &Rc<Estilo>, n: Ent) -> Sal {
        let m = self.medidas(i, e, &n);
        let mar = self.margenes(e, n.pw);
        let alto = n.h.or(m.h);
        let ph = alto.map(|h| (h - m.by).max(0.0));
        let ancho = match n.w.or(m.w) {
            Some(w) => w,
            None => {
                let c = |s: &mut Self, q: Esp| s.flujo(i, e, q, ph, false, &m, n.raiz).0 + m.bx;
                let w = match (&e.ancho, n.dw) {
                    (L::MinC, _) | (_, Esp::Min) if e.ancho != L::MaxC => c(self, Esp::Min),
                    (L::MaxC, _) | (_, Esp::Max) => c(self, Esp::Max),
                    (_, Esp::Px(a)) => {
                        let mx = c(self, Esp::Max);
                        if mx <= a { mx } else { c(self, Esp::Min).max(a) }
                    }
                    _ => c(self, Esp::Max),
                };
                w.techo_fino().min(m.max_w).max(m.min_w)
            }
        };
        let base_y = core::mem::take(&mut self.baja_dentro);
        self.orig = (self.orig.0 + m.bor[3] + m.rel[3], self.orig.1 + m.bor[0] + m.rel[0]);
        if n.fin {
            let c = &mut self.d[i].caja;
            c.lineas.clear();
            (c.bor, c.rel, c.w, c.h) = (m.bor, m.rel, ancho, alto.unwrap_or(0.0));
        }
        let mut dy = if e.display == Display::Celda { base_y } else { 0.0 };
        let pide_h = alto.unwrap_or(m.min_h);
        if self.d[i].tag == BUTTON && pide_h > m.by {
            let f = self.flujo(i, e, Esp::Px((ancho - m.bx).max(0.0)), ph, false, &m, true);
            dy = ((pide_h - m.by - f.1) / 2.0).max(0.0);
        }
        self.baja_dentro = dy;
        let f = self.flujo(i, e, Esp::Px((ancho - m.bx).max(0.0)), ph, n.fin, &m, n.raiz);
        self.baja_dentro = 0.0;
        let h = n.h.unwrap_or_else(|| m.h.unwrap_or(f.1 + m.by).min(m.max_h).max(m.min_h));
        let junta_a = !n.raiz && m.bor[0] == 0.0 && m.rel[0] == 0.0;
        let junta_b = !n.raiz && m.bor[2] == 0.0 && m.rel[2] == 0.0 && alto.is_none();
        let (mut mt, mut mb) = (Marg::de(mar[0]), Marg::de(mar[2]));
        if junta_a {
            mt = mt.con(f.3);
        }
        if junta_b && h <= f.1 + m.by + 0.01 {
            mb = mb.con(f.4);
        }
        Sal { w: ancho, h, base: if f.2.is_nan() { f32::NAN } else { f.2 + m.bor[0] + m.rel[0] + dy }, mt, mb }
    }
    /// Coloca lo de dentro de un bloque. Devuelve ancho y alto del contenido, línea base, y los márgenes que salen por arriba y por abajo.
    fn flujo(&mut self, i: Id, e: &Rc<Estilo>, esp: Esp, ph: Option<f32>, fin: bool, m: &Medidas, raiz: bool) -> (f32, f32, f32, Marg, Marg) {
        let g = self.grupos(i);
        let (ox, oy) = (m.bor[3] + m.rel[3], m.bor[0] + m.rel[0] + self.baja_dentro);
        self.baja_dentro = 0.0;
        let mio = self.orig;
        let nf = self.flotes.len();
        let cw = esp.px();
        let pw = esp.def();
        let junta_a = !raiz && m.bor[0] == 0.0 && m.rel[0] == 0.0;
        let junta_b = !raiz && m.bor[2] == 0.0 && m.rel[2] == 0.0 && ph.is_none();
        let (mut y, mut ancho, mut base) = (0.0f32, 0.0f32, f32::NAN);
        let mut pend = Marg::default();
        let mut sale = Marg::default();
        let mut primero = true;
        let mut texto = String::new();
        let mut lineas = Vec::new();
        let mut maximo = if e.lineas > 0 { e.lineas as usize } else { usize::MAX };
        for h in g {
            match h {
                Hijo::Abs(a) => if fin {
                    let c = &mut self.d[a].caja;
                    c.est = (ox, oy + y + if primero && junta_a { 0.0 } else { pend.da() });
                    c.cont_est = i;
                    self.abs.push(a);
                },
                Hijo::Flota(a) => {
                    let w = self.flota(a, i, y + pend.da(), cw, esp, mio, (ox, oy), fin);
                    ancho = if esp == Esp::Max { ancho + w } else { ancho.max(w) };
                }
                Hijo::Bloque(a) => {
                    let ea = self.est(a);
                    if ea.limpia != Limpia::No {
                        let b = self.flotes[nf.min(self.flotes.len())..].iter().chain(self.flotes[..nf.min(self.flotes.len())].iter()).filter(|f| ea.limpia == Limpia::Las2 || (ea.limpia == Limpia::Izq) == f.izq).map(|f| f.y1 - mio.1).fold(0.0, f32::max);
                        if b > y + pend.da() {
                            y = b;
                            pend = Marg::default();
                            primero = false;
                        }
                    }
                    let ma = self.margenes(&ea, pw);
                    let sep = ma[1] + ma[3];
                    let mut n = Ent { w: None, h: None, dw: esp.menos(sep), pw, ph, fin, raiz: false };
                    let t = self.tipo_caja(a, &ea);
                    if let Esp::Px(w) = esp && ea.ancho.es_auto() && t != 0 && t != 3 && !(ea.proporcion.is_some() && ea.alto.da(ph).is_some()) {
                        let q = self.medidas(a, &ea, &n);
                        n.w = Some((w - sep).min(q.max_w).max(q.min_w));
                    }
                    let y0 = y + if primero && junta_a { 0.0 } else { pend.con(Marg::de(ma[0])).da() };
                    self.orig = (mio.0 + ma[3], mio.1 + y0);
                    // un bloque que hace grupo aparte se aparta de los flotantes
                    let mut corre = 0.0;
                    if !self.flotes.is_empty() && (ea.recorta() || t != 4 || ea.display == Display::Raiz) {
                        let (l, r) = self.hueco(mio, y0, 1.0, cw);
                        corre = l;
                        if let Some(w) = n.w {
                            n.w = Some(w.min((r - l - sep).max(0.0)));
                        }
                        n.dw = Esp::Px((r - l - sep).max(0.0));
                    }
                    let s = self.pon(a, n);
                    self.orig = mio;
                    let vacia = s.h == 0.0 && self.d[a].tag != HR;
                    let (mt, mb) = (s.mt, s.mb);
                    if vacia && t == 4 && !ea.recorta() {
                        pend = pend.con(mt).con(mb);
                        if fin {
                            self.sitio(a, i, ox + ma[3], oy + y + if primero && junta_a { 0.0 } else { pend.da() });
                        }
                        continue;
                    }
                    pend = pend.con(mt);
                    if primero && junta_a { sale = sale.con(pend) } else { y += pend.da() }
                    primero = false;
                    ancho = ancho.max(s.w + sep);
                    if base.is_nan() && !s.base.is_nan() {
                        base = y + s.base;
                    }
                    if fin {
                        let libre = cw - s.w - sep;
                        let x = match (ea.mar_izquierda.es_auto(), ea.mar_derecha.es_auto()) {
                            (true, true) => (libre / 2.0).max(0.0),
                            (true, false) => libre.max(0.0),
                            _ if e.alinea_t == AlineaTexto::CentroW => ma[3] + (libre / 2.0).max(0.0),
                            _ => ma[3] + corre,
                        };
                        self.sitio(a, i, ox + x, oy + y);
                    }
                    y += s.h;
                    pend = mb;
                }
                Hijo::Linea(v) => {
                    if maximo == 0 {
                        continue;
                    }
                    y += pend.da();
                    pend = Marg::default();
                    primero = false;
                    let r = self.renglones(i, e, &v, esp, (ox, oy + y), y, mio, fin, &mut texto, &mut lineas, maximo);
                    if maximo != usize::MAX {
                        maximo = maximo.saturating_sub(r.3);
                    }
                    ancho = ancho.max(r.0);
                    if base.is_nan() {
                        base = r.2 + y;
                    }
                    y += r.1;
                }
            }
        }
        // los flotantes de un grupo aparte lo estiran
        if raiz {
            for f in &self.flotes[nf.min(self.flotes.len())..] {
                y = y.max(f.y1 - mio.1);
            }
        }
        if fin {
            let c = &mut self.d[i].caja;
            c.lineas = lineas;
            c.texto = texto.as_str().into();
        }
        let mut baja = Marg::default();
        if primero && junta_a {
            sale = sale.con(pend);
            if junta_b {
                baja = pend;
            }
        } else if junta_b {
            baja = pend;
        } else {
            y += pend.da();
        }
        (ancho, y.max(0.0), base, sale, baja)
    }
    /// De dónde a dónde queda libre una línea entre los flotantes.
    fn hueco(&self, mio: (f32, f32), y: f32, h: f32, cw: f32) -> (f32, f32) {
        let (mut l, mut r) = (0.0f32, cw);
        for f in &self.flotes {
            if f.y1 - mio.1 > y && f.y0 - mio.1 < y + h {
                if f.izq { l = l.max(f.x1 - mio.0) } else { r = r.min(f.x0 - mio.0) }
            }
        }
        (l, r)
    }
    fn flota(&mut self, a: Id, i: Id, y: f32, cw: f32, esp: Esp, mio: (f32, f32), o: (f32, f32), fin: bool) -> f32 {
        let e = self.est(a);
        let m = self.margenes(&e, esp.def());
        let s = self.pon(a, Ent { w: None, h: None, dw: esp.menos(m[1] + m[3]), pw: esp.def(), ph: None, fin, raiz: true });
        let (w, h) = (s.w + m[1] + m[3], s.h + m[0] + m[2]);
        if !matches!(esp, Esp::Px(_)) {
            return w;
        }
        let izq = matches!(e.flota, Flota::Izq | Flota::Ini);
        let mut y = y;
        let mut k = 0;
        let (l, r) = loop {
            let (l, r) = self.hueco(mio, y, h.max(1.0), cw);
            if r - l >= w - 0.5 || k > 50 || !self.flotes.iter().any(|f| f.y1 - mio.1 > y) {
                break (l, r);
            }
            y = self.flotes.iter().map(|f| f.y1 - mio.1).filter(|v| *v > y).fold(f32::MAX, f32::min);
            k += 1;
        };
        let x = if izq { l } else { r - w };
        self.flotes.push(Flote { x0: x + mio.0, x1: x + w + mio.0, y0: y + mio.1, y1: y + h + mio.1, izq });
        if fin {
            self.sitio(a, i, o.0 + x + m[3], o.1 + y + m[0]);
        }
        w
    }

    /// Reparte un trozo de texto y cajas en renglones. `o` es dónde empieza dentro de la caja `i`. Devuelve (ancho, alto, línea base, renglones).
    pub fn renglones(&mut self, i: Id, e: &Rc<Estilo>, v: &[Id], esp: Esp, o: (f32, f32), y0: f32, mio: (f32, f32), fin: bool, texto: &mut String, sal: &mut Vec<Linea>, maximo: usize) -> (f32, f32, f32, usize) {
        let mut r = Renglon::nuevo(self, i, e, esp, o, y0, mio, fin, maximo);
        r.texto = core::mem::take(texto);
        if e.display == Display::Lista && &*e.lista_dentro == "inside" && e.lista != ListaTipo::Nada && sal.is_empty() {
            r.x += e.tam * 1.1;
        }
        let s = e.sangria.o0(esp.def());
        r.x += s;
        for x in v {
            r.nodo(*x);
        }
        r.oportunidad();
        r.fin_linea(true);
        let (w, h, b, n) = (r.ancho, r.y - y0, r.base, r.nl);
        let (t, l) = (core::mem::take(&mut r.texto), core::mem::take(&mut r.lineas));
        *texto = t;
        sal.extend(l);
        (w, h, b, n)
    }
    /// Lo que mide por sí misma una imagen, un campo... (ancho, alto, proporción)
    pub fn natural(&mut self, i: Id, e: &Estilo) -> (Option<f32>, Option<f32>, Option<f32>) {
        let n = &self.d[i];
        let tag = n.tag;
        match tag {
            CANVAS => {
                let (w, h) = (self.d.num(i, WIDTH).unwrap_or(300.0), self.d.num(i, HEIGHT).unwrap_or(150.0));
                (Some(w), Some(h), if h > 0.0 { Some(w / h) } else { None })
            }
            SVG => {
                let v = self.d.attr(i, VIEWBOX).map(|v| crate::svg::numeros(v)).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
                let r = v.map(|v| v[2] / v[3]);
                (if r.is_some() { None } else { Some(300.0) }, if r.is_some() { None } else { Some(150.0) }, r)
            }
            IFRAME | EMBED | OBJECT => (Some(300.0), Some(150.0), None),
            AUDIO => (Some(300.0), Some(40.0), None),
            IMG | VIDEO => match (self.mapas)(n.mapa) {
                Some((w, h)) => (Some(w), Some(h), if h > 0.0 { Some(w / h) } else { None }),
                None if tag == VIDEO => (Some(300.0), Some(150.0), Some(2.0)),
                None => {
                    let t = self.d.attr(i, ALT).cloned().unwrap_or_default();
                    if t.is_empty() {
                        return (Some(0.0), Some(0.0), None);
                    }
                    let c = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
                    (Some(self.fu.ancho(&c, &t, e.tam, 0.0)), Some(e.tam * 1.2), None)
                }
            },
            PROGRESS | METER => (Some(160.0), Some(16.0), None),
            _ => {
                let c = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
                let lh = self.alto_linea(e, &c);
                let cero = self.fu.ancho(&c, "0", e.tam, e.sep_letra);
                match tag {
                    TEXTAREA => (Some(self.d.num(i, COLS).unwrap_or(20.0) * cero + 16.0), Some(self.d.num(i, ROWS).unwrap_or(2.0) * lh), None),
                    SELECT => {
                        let ops = self.d.opciones(i);
                        let mut w = 0.0f32;
                        for o in &ops {
                            let t = self.etiqueta_opcion(*o);
                            w = w.max(self.fu.ancho(&c, &t, e.tam, e.sep_letra));
                        }
                        let filas = self.d.num(i, SIZE).unwrap_or(if self.d.tiene(i, MULTIPLE) { 4.0 } else { 1.0 });
                        (Some(w + if e.apariencia == Apariencia::Nada { 0.0 } else { 20.0 }), Some(if filas > 1.0 { filas * (lh + 2.0) } else { lh.max(e.tam * 1.2) }), None)
                    }
                    _ => match self.d.attr(i, TYPE).map(|t| t.to_ascii_lowercase()).as_deref() {
                        Some("button" | "submit" | "reset") => {
                            let t = self.etiqueta_boton(i);
                            (Some(self.fu.ancho(&c, &t, e.tam, e.sep_letra)), Some(lh), None)
                        }
                        Some("file") => (Some(self.fu.ancho(&c, &alloc::format!("{}  {}", crate::di(crate::campo::ELEGIR), crate::di(crate::campo::NINGUNO)), e.tam, 0.0) + 20.0), Some(lh + 6.0), None),
                        Some("image") => (Some(24.0), Some(24.0), None),
                        Some("date" | "month" | "week") => (Some(cero * 14.0), Some(lh), None),
                        Some("time") => (Some(cero * 9.0), Some(lh), None),
                        Some("datetime-local") => (Some(cero * 20.0), Some(lh), None),
                        Some("number") => (Some(self.d.num(i, SIZE).unwrap_or(20.0) * cero), Some(lh), None),
                        Some("checkbox" | "radio") => (Some(13.0), Some(13.0), None),
                        Some("range") => (Some(129.0), Some(16.0), None),
                        _ => (Some(self.d.num(i, SIZE).unwrap_or(20.0) * cero), Some(lh), None),
                    },
                }
            }
        }
    }
    pub fn etiqueta_boton(&self, i: Id) -> String { etiqueta_boton(self.d, i) }
    pub fn etiqueta_opcion(&self, i: Id) -> String { etiqueta_opcion(self.d, i) }
    pub fn alto_linea(&self, e: &Estilo, c: &Cara) -> f32 {
        match e.alto_linea {
            Alto::Num(n) => n * e.tam,
            Alto::Px(v) => v,
            Alto::Normal => self.fu.medidas(c, e.tam).2,
        }
    }
    fn reemplazada(&mut self, i: Id, e: &Rc<Estilo>, n: Ent) -> Sal {
        let m = self.medidas(i, e, &n);
        let (nw, nh, mut pr) = self.natural(i, e);
        if let Some(r) = e.proporcion {
            pr = Some(r);
        }
        let (mut w, mut h) = (n.w.or(m.w).map(|v| v - m.bx), n.h.or(m.h).map(|v| v - m.by));
        let auto = (w.is_none(), h.is_none());
        match (w, h, pr) {
            (Some(a), None, Some(r)) => h = Some(a / r),
            (None, Some(b), Some(r)) => w = Some(b * r),
            (None, None, Some(r)) => {
                let a = nw.or(nh.map(|b| b * r)).unwrap_or(match n.dw {
                    Esp::Px(v) => (v - m.bx).max(0.0),
                    _ => 300.0,
                });
                w = Some(a);
                h = Some(nh.filter(|_| nw.is_some() && e.proporcion.is_none()).unwrap_or(a / r));
            }
            _ => {}
        }
        let (mut w, mut h) = (w.or(nw).unwrap_or(300.0) + m.bx, h.or(nh).unwrap_or(150.0) + m.by);
        // al recortar por un lado, el otro sigue la proporción
        if n.w.is_none() {
            let w2 = w.min(m.max_w).max(m.min_w);
            if w2 != w && auto.1 && n.h.is_none() && let Some(r) = pr {
                h = (w2 - m.bx) / r + m.by;
            }
            w = w2;
        }
        if n.h.is_none() {
            let h2 = h.min(m.max_h).max(m.min_h);
            if h2 != h && auto.0 && n.w.is_none() && let Some(r) = pr {
                w = ((h2 - m.by) * r + m.bx).min(m.max_w).max(m.min_w);
            }
            h = h2;
        }
        // lo que mide un tanto por ciento de lo de fuera no puede ensancharlo
        if n.dw == Esp::Min && n.w.is_none() && n.pw.is_none() && (e.ancho.con_pct() || e.max_ancho.con_pct()) {
            w = m.min_w;
        }
        let mar = self.margenes(e, n.pw);
        let base = if matches!(self.d[i].tag, INPUT | SELECT) {
            let c = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
            let (a, b, _) = self.fu.medidas(&c, e.tam);
            if matches!(self.d.attr(i, TYPE).map(|t| &**t), Some("checkbox" | "radio" | "range" | "color" | "image")) { h } else { m.bor[0] + m.rel[0] + (h - m.by - a - b) / 2.0 + a }
        } else {
            f32::NAN
        };
        if n.fin {
            // lo de dentro no se coloca aquí, pero ya no está pendiente
            let mut j = self.d.sigue(i, i);
            while j != 0 {
                self.d[j].est &= !MAQUETA;
                j = self.d.sigue(j, i);
            }
        }
        Sal { w, h, base, mt: Marg::de(mar[0]), mb: Marg::de(mar[2]) }
    }
}
pub fn etiqueta_boton(d: &Dom, i: Id) -> String {
    match d.attr(i, VALUE) {
        Some(v) => v[..].into(),
        None => match d.attr(i, TYPE).map(|t| &**t) {
            Some("submit") => crate::di(["Enviar", "Submit", "Absenden"]).into(),
            Some("reset") => crate::di(["Restablecer", "Reset", "Zurücksetzen"]).into(),
            _ => String::new(),
        },
    }
}
pub fn etiqueta_opcion(d: &Dom, i: Id) -> String {
    if let Some((_, v)) = d[i].attrs.iter().find(|a| &**d.at.txt(a.0) == "label") {
        return v[..].into();
    }
    d.texto_de(i).split_whitespace().collect::<Vec<_>>().join(" ")
}
pub fn corrida(e: &Estilo, pw: f32, ph: f32) -> (f32, f32) {
    let x = e.izquierda.da(Some(pw)).or_else(|| e.derecha.da(Some(pw)).map(|v| -v)).unwrap_or(0.0);
    let y = e.arriba.da(Some(ph)).or_else(|| e.abajo.da(Some(ph)).map(|v| -v)).unwrap_or(0.0);
    (x, y)
}
pub trait Fino {
    fn techo_fino(self) -> f32;
}
impl Fino for f32 {
    /// Un pelo por encima, para que al volver a medir con ese ancho no salte una palabra.
    fn techo_fino(self) -> f32 { ((self * 64.0).techo() + 1.0) / 64.0 }
}

/// Va llenando renglones.
struct Renglon<'a, 'b> {
    m: &'a mut Maq<'b>,
    i: Id,
    e: Rc<Estilo>,
    esp: Esp,
    o: (f32, f32),
    mio: (f32, f32),
    fin: bool,
    maximo: usize,
    texto: String,
    lineas: Vec<Linea>,
    act: Vec<Frag>,
    uni: Vec<Frag>,
    /// Ancho de lo que no se puede partir, y del espacio con que acaba.
    uw: f32,
    ucola: f32,
    x: f32,
    cola: f32,
    y: f32,
    ancho: f32,
    base: f32,
    nl: usize,
    abiertos: Vec<Id>,
    /// El último carácter fue un espacio que se junta con el siguiente.
    esp_ant: bool,
    base0: (f32, f32),
    yini: f32,
}
impl<'a, 'b> Renglon<'a, 'b> {
    fn nuevo(m: &'a mut Maq<'b>, i: Id, e: &Rc<Estilo>, esp: Esp, o: (f32, f32), y: f32, mio: (f32, f32), fin: bool, maximo: usize) -> Self {
        let c = m.fu.cara(&e.familia, e.peso.0, e.cursiva);
        let base0 = sube_baja(m, e, &c);
        Renglon { m, i, e: e.clone(), esp, o: (o.0, o.1 - y), mio, fin, maximo, texto: String::new(), lineas: Vec::new(), act: Vec::new(), uni: Vec::new(), uw: 0.0, ucola: 0.0, x: 0.0, cola: 0.0, y, ancho: 0.0, base: f32::NAN, nl: 0, abiertos: Vec::new(), esp_ant: true, base0, yini: y }
    }
    fn nodo(&mut self, i: Id) {
        if self.nl >= self.maximo {
            return;
        }
        let n = &mut self.m.d[i];
        if n.tipo == Tipo::Texto {
            n.est &= !MAQUETA;
            return self.escribe(i);
        }
        let e = self.m.est(i);
        if e.fuera() {
            let x = self.x + self.uw;
            self.uni.push(Frag { n: i, k: 4, x, ..Frag::default() });
            return;
        }
        if e.flota != Flota::No {
            // va a la altura del renglón en que aparece
            let y = self.y;
            let (cw, esp, mio, o, fin, c) = (self.esp.px(), self.esp, self.mio, self.o, self.fin, self.i);
            let w = self.m.flota(i, c, y, cw, esp, mio, o, fin);
            self.ancho = self.ancho.max(w);
            return;
        }
        if n_es(self.m.d, i, BR) {
            self.m.d[i].est &= !MAQUETA;
            self.uni.push(Frag { n: i, k: 5, ..Frag::default() });
            if self.fin {
                let c = &mut self.m.d[i].caja;
                (c.hay, c.cont, c.w, c.h) = (true, self.i, 0.0, 0.0);
                c.est = (self.o.0 + self.x, self.o.1 + self.y);
            }
            self.oportunidad();
            self.fin_linea(false);
            self.esp_ant = true;
            return;
        }
        if n_es(self.m.d, i, WBR) {
            return self.oportunidad();
        }
        if e.display != Display::Linea || self.m.tipo_caja(i, &e) == 0 {
            let pw = self.esp.def();
            let mar = self.m.margenes(&e, pw);
            let dw = self.esp.menos(mar[1] + mar[3]);
            let ph = None;
            let s = self.m.pon(i, Ent { w: None, h: None, dw, pw, ph, fin: self.fin, raiz: true });
            let (h, base) = (s.h, if s.base.is_nan() || e.recorta() && !matches!(self.m.d[i].tag, INPUT | SELECT | BUTTON) { s.h + mar[2] } else { s.base });
            if self.parte_aqui() {
                self.oportunidad();
            }
            self.uni.push(Frag { n: i, k: 1, w: s.w + mar[1] + mar[3], sube: base + mar[0], baja: h - base + mar[2], ..Frag::default() });
            self.uw += self.ucola + s.w + mar[1] + mar[3];
            self.ucola = 0.0;
            self.esp_ant = false;
            if self.parte_aqui() {
                self.oportunidad();
            }
            return;
        }
        // un elemento en línea: sus bordes y rellenos ocupan sitio
        self.m.d[i].est &= !MAQUETA;
        if self.fin {
            let c = &mut self.m.d[i].caja;
            c.trozos.clear();
            c.cont = self.i;
            c.hay = true;
            c.lineas.clear();
        }
        let pw = self.esp.def();
        let b = e.bordes();
        let mar = self.m.margenes(&e, pw);
        let rel = [e.rel_arriba.o0(pw), e.rel_derecha.o0(pw), e.rel_abajo.o0(pw), e.rel_izquierda.o0(pw)];
        if self.fin {
            let c = &mut self.m.d[i].caja;
            (c.bor, c.rel, c.mar) = (b, rel, mar);
        }
        let w = mar[3] + b[3] + rel[3];
        self.mete(Frag { n: i, k: 2, w, ..Frag::default() });
        self.abiertos.push(i);
        for h in self.m.hijos(i) {
            self.nodo(h);
        }
        self.abiertos.pop();
        let w = mar[1] + b[1] + rel[1];
        self.mete(Frag { n: i, k: 3, w, ..Frag::default() });
    }
    fn parte_aqui(&self) -> bool {
        let p = self.abiertos.last().copied().unwrap_or(self.i);
        !matches!(self.m.est(p).blancos, Blancos::Seguido | Blancos::Pre)
    }
    fn mete(&mut self, f: Frag) {
        // el espacio de antes deja de ser el final
        if f.w != 0.0 {
            self.uw += self.ucola;
            self.ucola = 0.0;
        }
        self.uw += f.w;
        self.uni.push(f);
    }
    fn escribe(&mut self, i: Id) {
        let p = self.m.d[i].padre;
        let e = self.m.est(p);
        let cara = self.m.fu.cara(&e.familia, e.peso.0, e.cursiva);
        let t = core::mem::take(&mut self.m.d[i].texto);
        let junta = matches!(e.blancos, Blancos::Normal | Blancos::Seguido | Blancos::PreLinea);
        let saltos = matches!(e.blancos, Blancos::Pre | Blancos::PreParte | Blancos::PreParteE | Blancos::PreLinea);
        let parte = !matches!(e.blancos, Blancos::Seguido | Blancos::Pre);
        let todo = e.parte_p == Parte::Todo;
        let (sube, baja) = sube_baja(self.m, &e, &cara);
        let b = t.as_bytes();
        let mut k = 0;
        let mut inicial = true;
        while k < b.len() {
            if self.nl >= self.maximo {
                break;
            }
            let c = b[k];
            if c == b'\n' && saltos {
                self.oportunidad();
                self.fin_linea(false);
                self.esp_ant = junta;
                k += 1;
                continue;
            }
            if matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 12) {
                if junta {
                    while k < b.len() && matches!(b[k], b' ' | b'\t' | b'\r' | 12) || k < b.len() && b[k] == b'\n' && !saltos {
                        k += 1;
                    }
                    inicial = true;
                    if self.esp_ant {
                        continue;
                    }
                    self.esp_ant = true;
                    let w = self.m.fu.ancho(&cara, " ", e.tam, e.sep_letra) + e.sep_palabra;
                    self.palabra(i, " ", w, sube, baja, true, false);
                    if parte {
                        self.oportunidad();
                    }
                } else {
                    let w = self.m.fu.ancho(&cara, " ", e.tam, e.sep_letra) + e.sep_palabra;
                    if c == b'\t' {
                        let tab = (e.tab.max(1.0) * w).max(1.0);
                        let x = self.x + self.uw + self.ucola;
                        let hasta = ((x / tab).suelo() + 1.0) * tab;
                        let n = ((hasta - x) / w).redondo().max(1.0) as usize;
                        for _ in 0..n {
                            self.palabra(i, " ", w, sube, baja, false, false);
                        }
                    } else if c == b' ' {
                        self.palabra(i, " ", w, sube, baja, false, false);
                    }
                    k += 1;
                    if parte && !(k < b.len() && b[k] == b' ') {
                        self.oportunidad();
                    }
                    self.esp_ant = false;
                    inicial = true;
                }
                continue;
            }
            // una palabra: hasta el siguiente espacio o sitio por donde se pueda partir
            let ini = k;
            while k < b.len() && !matches!(b[k], b' ' | b'\t' | b'\n' | b'\r' | 12) {
                if b[k] < 128 {
                    k += 1;
                    if todo || b[k - 1] == b'-' && k - ini > 1 && k < b.len() && b[k].is_ascii_alphabetic() {
                        break;
                    }
                } else {
                    let c = t[k..].chars().next().unwrap_or(' ');
                    let cjk = matches!(c as u32, 0x2e80..=0x9fff | 0xac00..=0xd7af | 0xff00..=0xffef);
                    if cjk && k > ini {
                        break;
                    }
                    k += c.len_utf8();
                    if cjk || todo || matches!(c, '\u{200b}' | '—' | '–') {
                        break;
                    }
                }
            }
            self.esp_ant = false;
            let pal = &t[ini..k];
            match e.caso {
                Caso::Igual => {
                    let w = self.m.fu.ancho(&cara, pal, e.tam, e.sep_letra);
                    self.palabra(i, pal, w, sube, baja, false, true);
                }
                q => {
                    let s: String = match q {
                        Caso::Mayus => pal.chars().flat_map(|c| if c == 'ß' { 'ß'.to_lowercase().collect::<Vec<char>>() } else { c.to_uppercase().collect() }).collect(),
                        Caso::Minus => pal.to_lowercase(),
                        _ if inicial => {
                            let mut it = pal.chars();
                            it.next().map_or(String::new(), |c| c.to_uppercase().chain(it).collect())
                        }
                        _ => pal.into(),
                    };
                    let w = self.m.fu.ancho(&cara, &s, e.tam, e.sep_letra);
                    self.palabra(i, &s, w, sube, baja, false, true);
                }
            }
            inicial = false;
            if parte && k < b.len() && !matches!(b[k], b' ' | b'\t' | b'\n' | b'\r' | 12) {
                self.oportunidad();
            }
        }
        self.m.d[i].texto = t;
    }
    fn palabra(&mut self, i: Id, t: &str, w: f32, sube: f32, baja: f32, cola: bool, _pal: bool) {
        let ini = self.texto.len() as u32;
        self.texto.push_str(t);
        let fin = self.texto.len() as u32;
        if cola {
            self.ucola += w;
        } else {
            self.uw += self.ucola + w;
            self.ucola = 0.0;
        }
        if let Some(f) = self.uni.last_mut() && f.k == 0 && f.n == i && f.fin == ini {
            f.fin = fin;
            f.w += w;
            return;
        }
        self.uni.push(Frag { n: i, k: 0, ini, fin, w, sube, baja, ..Frag::default() });
    }
    fn limites(&self) -> (f32, f32) {
        match self.esp {
            Esp::Px(w) if !self.m.flotes.is_empty() => self.m.hueco(self.mio, self.y, self.base0.0 + self.base0.1, w),
            q => (0.0, q.px()),
        }
    }
    /// Aquí se puede partir la línea: lo acumulado pasa al renglón si cabe, y si no al siguiente.
    fn oportunidad(&mut self) {
        if self.uni.is_empty() {
            return;
        }
        let (l, r) = self.limites();
        let cabe = r - l;
        let algo = self.act.iter().any(|f| matches!(f.k, 0 | 1) || f.w != 0.0);
        if algo && self.x + self.cola + self.uw > cabe + 0.02 && self.uni.iter().any(|f| matches!(f.k, 0 | 1)) {
            let solo_esp = self.uw <= 0.0;
            if !solo_esp {
                self.fin_linea(false);
                if self.nl >= self.maximo {
                    self.uni.clear();
                    return;
                }
            }
        }
        // una palabra más larga que el renglón: solo se parte si lo permite el estilo
        let (l, r) = self.limites();
        let mut cabe = r - l;
        if self.uw > cabe + 0.02 && cabe < 1e6 && !self.m.flotes.is_empty() && self.act.iter().all(|f| f.k > 1) {
            // debajo de los flotantes hay más sitio
            for _ in 0..20 {
                let (l, r) = self.limites();
                cabe = r - l;
                if self.uw <= cabe {
                    break;
                }
                let (mio, y) = (self.mio, self.y);
                let s = self.m.flotes.iter().map(|f| f.y1 - mio.1).filter(|v| *v > y).fold(f32::MAX, f32::min);
                if s == f32::MAX {
                    break;
                }
                self.y = s;
            }
        }
        if self.uw > cabe + 0.02 && self.esp != Esp::Max {
            let rompe = self.uni.iter().any(|f| f.k == 0 && {
                let e = self.m.est(self.m.d[f.n].padre);
                (e.parte_l && self.esp != Esp::Min || e.parte_p == Parte::Todo || e.parte_p == Parte::Palabra) && !matches!(e.blancos, Blancos::Seguido | Blancos::Pre)
            });
            if rompe {
                return self.a_trozos(cabe);
            }
        }
        self.pasa();
    }
    fn pasa(&mut self) {
        // un espacio al empezar el renglón no cuenta
        let vacio = !self.act.iter().any(|f| matches!(f.k, 0 | 1));
        let mut x = self.x + self.cola;
        let mut u = core::mem::take(&mut self.uni);
        for f in u.iter_mut() {
            if vacio && f.k == 0 && self.uw <= 0.0 && self.ucola > 0.0 && self.texto.get(f.ini as usize..f.fin as usize) == Some(" ") {
                f.w = 0.0;
                f.fin = f.ini;
                self.ucola = 0.0;
            }
            f.x = x;
            x += f.w;
        }
        for f in u {
            if let Some(a) = self.act.last_mut() && a.k == 0 && f.k == 0 && a.n == f.n && a.fin == f.ini {
                a.fin = f.fin;
                a.w += f.w;
            } else {
                self.act.push(f);
            }
        }
        self.x = x - self.ucola;
        self.cola = self.ucola;
        (self.uw, self.ucola) = (0.0, 0.0);
    }
    fn a_trozos(&mut self, cabe: f32) {
        let u = core::mem::take(&mut self.uni);
        let cola = self.ucola;
        (self.uw, self.ucola) = (0.0, 0.0);
        for f in u {
            if f.k != 0 {
                self.uw += f.w;
                self.uni.push(f);
                continue;
            }
            let e = self.m.est(self.m.d[f.n].padre);
            let cara = self.m.fu.cara(&e.familia, e.peso.0, e.cursiva);
            let t: String = self.texto[f.ini as usize..f.fin as usize].into();
            let mut p = f.ini;
            for c in t.chars() {
                let mut b = [0u8; 4];
                let w = self.m.fu.ancho(&cara, c.encode_utf8(&mut b), e.tam, e.sep_letra);
                if self.x + self.cola + self.uw + w > cabe && self.x + self.uw > 0.0 {
                    self.pasa();
                    self.fin_linea(false);
                    if self.nl >= self.maximo {
                        return;
                    }
                }
                let q = p + c.len_utf8() as u32;
                self.uw += w;
                match self.uni.last_mut() {
                    Some(g) if g.k == 0 && g.n == f.n && g.fin == p => {
                        g.fin = q;
                        g.w += w;
                    }
                    _ => self.uni.push(Frag { ini: p, fin: q, w, ..f }),
                }
                p = q;
            }
        }
        if cola > 0.0 {
            self.uw -= cola;
            self.ucola = cola;
        }
        self.pasa();
    }
    fn fin_linea(&mut self, ultima: bool) {
        let mut f = core::mem::take(&mut self.act);
        let hay = f.iter().any(|f| matches!(f.k, 0 | 1 | 5) || f.w > 0.0);
        if ultima && !hay {
            // solo quedan marcas: van al final, sin renglón propio
            if self.fin {
                let (x, y) = (self.o.0 + self.x, self.o.1 + self.y);
                for q in f.iter().filter(|q| q.k == 4) {
                    let c = &mut self.m.d[q.n].caja;
                    c.est = (x, y);
                    c.cont_est = self.i;
                    self.m.abs.push(q.n);
                }
                self.trozos(&f, 0.0, y, (0.0, 0.0));
            }
            return;
        }
        let (l, r) = self.limites();
        let cabe = r - l;
        // el espacio del final no se ve ni cuenta
        if self.cola > 0.0 {
            if let Some(q) = f.iter_mut().rev().find(|q| q.k == 0) && self.texto[..q.fin as usize].ends_with(' ') && q.fin > q.ini {
                q.fin -= 1;
                q.w -= self.cola;
                let (x1, d) = (q.x, self.cola);
                for g in f.iter_mut().filter(|g| g.x > x1) {
                    g.x -= d;
                }
            }
        }
        let ancho = self.x;
        self.ancho = self.ancho.max(ancho + l);
        self.nl += 1;
        // puntos suspensivos: porque no cabe, o porque es el último renglón permitido
        let corta = self.nl >= self.maximo && !(ultima && self.uni.is_empty());
        if self.fin && self.esp.def().is_some() && (self.e.puntos.0 && self.e.recorta() && ancho > cabe + 0.5 || corta && self.maximo != usize::MAX) {
            let e = self.e.clone();
            let cara = self.m.fu.cara(&e.familia, e.peso.0, e.cursiva);
            let w = self.m.fu.ancho(&cara, "…", e.tam, 0.0);
            let lim = (cabe - w).max(0.0);
            let mut fin = 0.0;
            let mut nodo = 0;
            let mut sb = (0.0, 0.0);
            f.retain_mut(|q| {
                if q.k == 2 || q.k == 3 {
                    return true;
                }
                if q.x >= lim {
                    return false;
                }
                if q.x + q.w > lim {
                    if q.k != 0 {
                        return false;
                    }
                    let es = self.m.est(self.m.d[q.n].padre);
                    let ca = self.m.fu.cara(&es.familia, es.peso.0, es.cursiva);
                    let t = &self.texto[q.ini as usize..q.fin as usize];
                    let (mut x, mut n) = (0.0, 0);
                    for c in t.chars() {
                        let mut b = [0u8; 4];
                        let cw = self.m.fu.ancho(&ca, c.encode_utf8(&mut b), es.tam, es.sep_letra);
                        if q.x + x + cw > lim {
                            break;
                        }
                        x += cw;
                        n += c.len_utf8();
                    }
                    q.fin = q.ini + n as u32;
                    q.w = x;
                }
                fin = q.x + q.w;
                if q.k == 0 {
                    nodo = q.n;
                    sb = (q.sube, q.baja);
                }
                true
            });
            if nodo == 0 && let Some(q) = f.iter().find(|q| q.k == 0) {
                nodo = q.n;
                sb = (q.sube, q.baja);
            }
            if nodo != 0 {
                let ini = self.texto.len() as u32;
                self.texto.push('…');
                f.push(Frag { n: nodo, k: 0, ini, fin: self.texto.len() as u32, x: fin, w, sube: sb.0, baja: sb.1, ..Frag::default() });
            }
        }
        // alto del renglón: cada trozo sube y baja lo suyo respecto a la línea base
        let (mut sube, mut baja) = self.base0;
        let mut pila: Vec<(f32, Rc<Estilo>)> = Vec::new();
        // los elementos que seguían abiertos del renglón anterior
        let mut previos: Vec<Id> = self.lineas_abiertas(&f);
        for i in &previos {
            let (dy, e) = self.corre_base(*i, &pila);
            pila.push((dy, e));
        }
        let mut raros: Vec<usize> = Vec::new();
        for k in 0..f.len() {
            let q = f[k];
            match q.k {
                2 => {
                    let (dy, e) = self.corre_base(q.n, &pila);
                    let c = self.m.fu.cara(&e.familia, e.peso.0, e.cursiva);
                    let (s, b) = sube_baja(self.m, &e, &c);
                    sube = sube.max(s - dy);
                    baja = baja.max(b + dy);
                    pila.push((dy, e));
                }
                3 => {
                    pila.pop();
                }
                0 => {
                    let dy = pila.last().map_or(0.0, |p| p.0);
                    f[k].y = dy;
                    sube = sube.max(q.sube - dy);
                    baja = baja.max(q.baja + dy);
                }
                1 => {
                    let e = self.m.est(q.n);
                    let pe = pila.last().map_or(self.e.clone(), |p| p.1.clone());
                    let pdy = pila.last().map_or(0.0, |p| p.0);
                    let h = q.sube + q.baja;
                    let dy = match &e.alinea_v {
                        Sube::V(Vertical::Arriba | Vertical::Abajo) => {
                            raros.push(k);
                            continue;
                        }
                        Sube::V(Vertical::Medio) => {
                            let c = self.m.fu.cara(&pe.familia, pe.peso.0, pe.cursiva);
                            pdy - self.m.fu.alto_x(&c, pe.tam) / 2.0 + q.sube - h / 2.0
                        }
                        Sube::V(Vertical::TextoArriba) => pdy - pe.tam * 0.9 + q.sube,
                        Sube::V(Vertical::TextoAbajo) => pdy + pe.tam * 0.22 - q.baja,
                        a => pdy + sube_v(a, &pe, self.alto(&e)),
                    };
                    f[k].y = dy;
                    sube = sube.max(q.sube - dy);
                    baja = baja.max(q.baja + dy);
                }
                _ => {}
            }
        }
        for k in &raros {
            let h = f[*k].sube + f[*k].baja;
            if h > sube + baja {
                if self.m.est(f[*k].n).alinea_v == Sube::V(Vertical::Arriba) { baja = h - sube } else { sube = h - baja }
            }
        }
        for k in &raros {
            f[*k].y = if self.m.est(f[*k].n).alinea_v == Sube::V(Vertical::Arriba) { f[*k].sube - sube } else { baja - f[*k].baja };
        }
        let alto = sube + baja;
        if self.base.is_nan() {
            self.base = self.y - self.yini + sube;
        }
        if self.fin {
            let libre = (cabe - ancho).max(0.0);
            let dx = l + match self.e.alinea_t {
                AlineaTexto::Centro | AlineaTexto::CentroW => libre / 2.0,
                AlineaTexto::Der | AlineaTexto::Fin | AlineaTexto::DerW => libre,
                _ => 0.0,
            };
            let dx = if cabe > 1e6 { 0.0 } else { dx };
            if self.e.alinea_t == AlineaTexto::Justo && !ultima && libre > 0.0 && !f.iter().any(|q| q.k == 5) {
                let n: usize = f.iter().filter(|q| q.k == 0).map(|q| self.texto[q.ini as usize..q.fin as usize].matches(' ').count()).sum();
                if n > 0 {
                    let j = libre / n as f32;
                    let mut mas = 0.0;
                    for q in f.iter_mut() {
                        q.x += mas;
                        if q.k == 0 {
                            let k = self.texto[q.ini as usize..q.fin as usize].matches(' ').count() as f32;
                            q.just = j;
                            q.w += j * k;
                            mas += j * k;
                        }
                    }
                }
            }
            let (ox, oy) = (self.o.0 + dx, self.o.1 + self.y);
            for q in f.iter_mut() {
                q.x += ox;
                q.y += oy + sube;
            }
            for q in &f {
                match q.k {
                    1 => {
                        let e = self.m.est(q.n);
                        let mar = self.m.margenes(&e, self.esp.def());
                        self.m.sitio(q.n, self.i, q.x + mar[3], q.y - q.sube + mar[0]);
                    }
                    4 => {
                        let c = &mut self.m.d[q.n].caja;
                        c.est = (q.x, oy);
                        c.cont_est = self.i;
                        self.m.abs.push(q.n);
                    }
                    _ => {}
                }
            }
            self.trozos(&f, ox, oy + sube, (ox, ox + ancho));
            self.lineas.push(Linea { y: oy, h: alto, f });
        }
        previos.clear();
        self.y += alto;
        self.x = 0.0;
        self.cola = 0.0;
    }
    fn alto(&self, e: &Estilo) -> f32 {
        match e.alto_linea {
            Alto::Num(n) => n * e.tam,
            Alto::Px(v) => v,
            _ => e.tam * 1.2,
        }
    }
    /// Qué elementos en línea venían ya abiertos cuando empezó este renglón.
    fn lineas_abiertas(&self, f: &[Frag]) -> Vec<Id> {
        let mut r = self.abiertos.clone();
        // los que se abren en este renglón (o en lo que aún no ha entrado) no venían de antes
        for q in f.iter().chain(&self.uni) {
            if q.k == 2 {
                r.retain(|x| *x != q.n);
            }
        }
        // y los que se han cerrado en él, sí
        let mut cerrados: Vec<Id> = Vec::new();
        for q in f {
            if q.k == 3 && !f.iter().any(|z| z.k == 2 && z.n == q.n) {
                cerrados.insert(0, q.n);
            }
        }
        for q in &self.uni {
            if q.k == 3 && !f.iter().chain(&self.uni).any(|z| z.k == 2 && z.n == q.n) {
                r.push(q.n);
            }
        }
        r.extend(cerrados);
        r
    }
    fn corre_base(&self, i: Id, pila: &[(f32, Rc<Estilo>)]) -> (f32, Rc<Estilo>) {
        let e = self.m.est(i);
        let (pdy, pe) = pila.last().map_or((0.0, self.e.clone()), |p| (p.0, p.1.clone()));
        let dy = match &e.alinea_v {
            Sube::V(Vertical::Medio) => -pe.tam * 0.26 + e.tam * 0.34,
            a => sube_v(a, &pe, self.alto(&e)),
        };
        (pdy + dy, e)
    }
    /// Guarda en cada elemento en línea la caja que le toca en este renglón.
    fn trozos(&mut self, f: &[Frag], ox: f32, base: f32, lim: (f32, f32)) {
        let mut ab: Vec<(Id, f32, bool, f32)> = Vec::new();
        let mut pila: Vec<(f32, Rc<Estilo>)> = Vec::new();
        for i in self.lineas_abiertas(f) {
            let (dy, e) = self.corre_base(i, &pila);
            ab.push((i, if lim.0 != 0.0 { lim.0 } else { ox }, false, dy));
            pila.push((dy, e));
        }
        let mut fuera: Vec<(Id, Caj, bool, bool)> = Vec::new();
        let caja = |s: &Self, i: Id, x0: f32, x1: f32, dy: f32| {
            let e = s.m.est(i);
            let c = &s.m.d[i].caja;
            let (a, b) = s.medida(&e);
            let y = base + dy - a - c.rel[0] - c.bor[0];
            Caj::n(x0, y, (x1 - x0).max(0.0), a + b + c.rel[0] + c.rel[2] + c.bor[0] + c.bor[2])
        };
        for q in f {
            match q.k {
                2 => {
                    let (dy, e) = self.corre_base(q.n, &pila);
                    let m = self.m.d[q.n].caja.mar[3];
                    ab.push((q.n, q.x + m, true, dy));
                    pila.push((dy, e));
                }
                3 => {
                    pila.pop();
                    if let Some(p) = ab.iter().rposition(|a| a.0 == q.n) {
                        let (i, x0, prim, dy) = ab.remove(p);
                        let m = self.m.d[i].caja.mar[1];
                        fuera.push((i, caja(self, i, x0, q.x + q.w - m, dy), prim, true));
                    }
                }
                _ => {}
            }
        }
        for (i, x0, prim, dy) in ab {
            fuera.push((i, caja(self, i, x0, lim.1, dy), prim, false));
        }
        for (i, r, p, u) in fuera {
            let c = &mut self.m.d[i].caja;
            c.trozos.push((r, p, u));
            let t = c.trozos.iter().fold(Caj::default(), |a, b| if a.w == 0.0 && a.h == 0.0 { b.0 } else { a.une(&b.0) });
            (c.x, c.y, c.w, c.h) = (t.x, t.y, t.w, t.h);
        }
    }
    fn medida(&self, e: &Estilo) -> (f32, f32) {
        // la letra ya está resuelta de antes: aquí basta con buscarla
        match self.m.fu.ya(&e.familia, e.peso.0, e.cursiva) {
            Some(c) => {
                let m = self.m.fu.medidas(&c, e.tam);
                (m.0, m.1)
            }
            None => (e.tam * 0.9, e.tam * 0.22),
        }
    }
}
fn n_es(d: &Dom, i: Id, t: Atomo) -> bool { d.es(i, t) && !d[i].svg }
fn sube_v(a: &Sube, p: &Estilo, lh: f32) -> f32 {
    match a {
        Sube::V(Vertical::Sub) => p.tam * 0.2,
        Sube::V(Vertical::Super) => -p.tam * 0.33,
        Sube::L(l) => -l.o0(Some(lh)),
        _ => 0.0,
    }
}
/// Lo que una línea de esta letra sube y baja, con el hueco del alto de línea repartido.
fn sube_baja(m: &Maq, e: &Estilo, c: &Cara) -> (f32, f32) {
    let (a, b, n) = m.fu.medidas(c, e.tam);
    let lh = match e.alto_linea {
        Alto::Num(k) => k * e.tam,
        Alto::Px(v) => v,
        Alto::Normal => n,
    };
    let h = (lh - a - b) / 2.0;
    (a + h, b + h)
}
