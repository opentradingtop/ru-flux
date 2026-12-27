//! Arma la lista de dibujo recorriendo las cajas en el orden en que se ven: fondos, contenido y lo que va por encima.
use crate::base::*;
use crate::caja::*;
use crate::camino::*;
use crate::css::Falso;
use crate::dom::*;
use crate::estilo::*;
use crate::fuentes::*;
use crate::lista::*;
use crate::pinta::*;
use crate::props::*;
use crate::props::Caja as Cual;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Cosas que se guardan de un cuadro a otro.
#[derive(Default)]
pub struct Guardado {
    pub teselas: BTreeMap<u64, Rc<Lienzo>>,
    pub caminos: BTreeMap<Id, (u64, Rc<Vec<Quebrada>>)>,
    pub urls: BTreeMap<Rc<str>, u32>,
    /// Imágenes que hay que traer.
    pub pide: Vec<(u32, Rc<str>)>,
}
/// Texto elegido con el ratón: caja y letra donde empieza y donde acaba, en el orden del documento.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Eleccion {
    pub a: (Id, u32),
    pub b: (Id, u32),
}
pub struct Arma<'a> {
    pub d: &'a mut Dom,
    pub c: &'a mut Cascada,
    pub fu: &'a mut Fuentes,
    pub mapas: &'a mut Vec<Mapa>,
    pub g: &'a mut Guardado,
    pub vw: f32,
    pub vh: f32,
    pub l: Lista,
    pub m: Af,
    pub mi: u32,
    /// Lo que se ve ahora mismo, en puntos de pantalla.
    pub vis: Ent4,
    pila: Vec<(usize, Ent4, u64)>,
    hash: u64,
    /// Opacidad de los elementos en línea que llevan al texto.
    op: f32,
    pub elec: Option<Eleccion>,
    dentro_elec: bool,
    /// Se está parpadeando el cursor.
    pub cursor: bool,
    /// El fondo de la página lo pone este elemento.
    pub fondo_de: Id,
    /// Cómo se desborda la ventana.
    pub vent: (Desborda, Desborda),
    pub impresa: bool,
}
/// Dónde queda cada caja en la ventana, con los desplazamientos y lo pegado.
pub fn situa(d: &mut Dom, i: Id, vw: f32, vh: f32) {
    let n = &d[i];
    if n.tipo == Tipo::Texto || n.tipo == Tipo::Coment {
        return;
    }
    let e = n.estilo.clone();
    if let Some(e) = &e && e.display == Display::Nada {
        return;
    }
    if n.tipo == Tipo::Doc {
        let c = &mut d[i].caja;
        (c.ax, c.ay, c.w, c.h, c.pega) = (0.0, 0.0, vw, vh, (0.0, 0.0));
    } else if n.caja.hay {
        let c = &n.caja;
        let (p, fija) = (&d[c.cont], e.as_ref().is_some_and(|e| e.posicion == Posicion::Fija) && c.cont == d.doc);
        let (sx, sy) = if fija { (0.0, 0.0) } else { (p.sx, p.sy) };
        let (mut x, mut y) = (p.caja.ax + c.x - sx, p.caja.ay + c.y - sy);
        let mut pega = (0.0, 0.0);
        if let Some(e) = &e {
            if e.pegada() {
                pega = pegado(d, i, e, x, y);
            } else if e.display == Display::Celda {
                // si lo pegado es su fila o su cabecera, van con ella
                let mut q = n.padre;
                while q != 0 && d[q].estilo.as_ref().is_some_and(|e| matches!(e.display, Display::Fila | Display::Grupo | Display::GrupoCab | Display::GrupoPie)) {
                    pega.0 += d[q].caja.pega.0;
                    pega.1 += d[q].caja.pega.1;
                    q = d[q].padre;
                }
            }
        }
        x += pega.0;
        y += pega.1;
        let c = &mut d[i].caja;
        (c.ax, c.ay, c.pega) = (x, y, pega);
    }
    if d[i].tag == SVG && d[i].svg {
        return;
    }
    let (a, z) = (d[i].antes, d[i].despues);
    if a != 0 {
        situa(d, a, vw, vh);
    }
    let mut h = d[i].prim;
    while h != 0 {
        situa(d, h, vw, vh);
        h = d[h].sig;
    }
    if z != 0 {
        situa(d, z, vw, vh);
    }
}
/// Cuánto se corre algo con `position: sticky`.
fn pegado(d: &Dom, i: Id, e: &Estilo, x: f32, y: f32) -> (f32, f32) {
    let mut s = d[i].padre;
    while s != d.doc && s != 0 && !d[s].estilo.as_ref().is_some_and(|e| e.oculto()) {
        s = d[s].padre;
    }
    let q = &d[s].caja;
    let (vx, vy) = (q.ax + q.bor[3], q.ay + q.bor[0]);
    let (vw, vh) = (q.w - q.bor[1] - q.bor[3], q.h - q.bor[0] - q.bor[2]);
    let c = &d[i].caja;
    let p = &d[c.cont];
    let k = &p.caja;
    let es_doc = c.cont == d.doc;
    let (x0, y0) = (k.ax + k.bor[3] + k.rel[3] - p.sx, k.ay + k.bor[0] + k.rel[0] - p.sy);
    let (x1, y1) = (x0 + (k.w - k.bor[1] - k.bor[3] - k.rel[1] - k.rel[3]).max(k.cw - k.rel[1] - k.rel[3]), y0 + if es_doc { k.ch } else { (k.h - k.bor[0] - k.bor[2] - k.rel[0] - k.rel[2]).max(if d[c.cont].estilo.as_ref().is_some_and(|e| e.oculto()) { k.ch - k.rel[0] - k.rel[2] } else { 0.0 }) });
    let eje = |ini: Option<f32>, fin: Option<f32>, p: f32, t: f32, v0: f32, v: f32, c0: f32, c1: f32, m0: f32, m1: f32| {
        let mut q = p;
        if let Some(f) = fin {
            q = q.min((v0 + v - f - t).max(c0 + m0));
        }
        if let Some(i) = ini {
            q = q.max((v0 + i).min(c1 - t - m1));
        }
        if ini.is_some() && fin.is_none() { q.max(p) - p } else { q - p }
    };
    (
        eje(e.izquierda.da(Some(vw)), e.derecha.da(Some(vw)), x, c.w, vx, vw, x0, x1, c.mar[3], c.mar[1]),
        eje(e.arriba.da(Some(vh)), e.abajo.da(Some(vh)), y, c.h, vy, vh, y0, y1, c.mar[0], c.mar[2]),
    )
}
/// Los hijos que se ven, abriendo los `display: contents`.
fn vistos(d: &Dom, i: Id, r: &mut Vec<Id>) {
    let n = &d[i];
    if n.antes != 0 {
        r.push(n.antes);
    }
    for h in d.hijos(i) {
        let x = &d[h];
        if x.tipo != Tipo::Elem {
            continue;
        }
        match x.estilo.as_ref().map(|e| e.display) {
            None | Some(Display::Nada) => {}
            Some(Display::Contenido) => vistos(d, h, r),
            _ => r.push(h),
        }
    }
    if n.despues != 0 {
        r.push(n.despues);
    }
}
pub fn radios(e: &Estilo, w: f32, h: f32) -> [f32; 4] {
    let m = w.min(h);
    let f = |l: &L| match l {
        L::Px(v) => *v,
        L::Pct(p) => p * m,
        l => l.o0(Some(m)),
    }.max(0.0);
    ajusta_radios(Caj::n(0.0, 0.0, w, h), [f(&e.rad0), f(&e.rad1), f(&e.rad2), f(&e.rad3)])
}
/// El hueco de dentro de un borde redondeado: cada esquina pierde lo que mida el borde a cada lado.
fn dentro_redondo(c: &mut Camino, ri: Caj, rad: [f32; 4], b: [f32; 4]) {
    let f = |k: usize, w: usize| if rad[k] > b[w] { rad[k] - b[w] } else { 0.0 };
    let h = [f(0, 3), f(1, 1), f(2, 1), f(3, 3)];
    let v = [f(0, 0), f(1, 0), f(2, 2), f(3, 2)];
    let n = |k: usize, x: f32, y: f32| if x <= 0.0 || y <= 0.0 { (0.0, 0.0) } else { let _ = k; (x, y) };
    let q: [(f32, f32); 4] = core::array::from_fn(|k| n(k, h[k], v[k]));
    c.redondo2(ri, q.map(|x| x.0), q.map(|x| x.1));
}
fn menos(r: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let f = |r: f32, a: f32, b: f32| (r - a.max(b)).max(0.0);
    [f(r[0], b[0], b[3]), f(r[1], b[0], b[1]), f(r[2], b[2], b[1]), f(r[3], b[2], b[3])]
}

impl<'a> Arma<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn nueva(d: &'a mut Dom, c: &'a mut Cascada, fu: &'a mut Fuentes, mapas: &'a mut Vec<Mapa>, g: &'a mut Guardado, vw: f32, vh: f32) -> Arma<'a> {
        let mut l = Lista::default();
        l.ms.push(Af::ID);
        Arma { d, c, fu, mapas, g, vw, vh, l, m: Af::ID, mi: 0, vis: Ent4::n(0, 0, vw as i32, vh as i32), pila: Vec::new(), hash: 0, op: 1.0, elec: None, dentro_elec: false, cursor: false, fondo_de: 0, vent: (Desborda::Visible, Desborda::Visible), impresa: false }
    }
    /// Todo `e` veces más grande, en una ventana que mide `vis` puntos.
    pub fn aumenta(&mut self, e: f32, vis: Ent4) {
        self.m = Af::escala(e, e);
        self.l.ms[0] = self.m;
        self.vis = vis;
    }
    pub fn est(&self, i: Id) -> Rc<Estilo> { estilo_de(self.d, i) }
    // ---- poner órdenes en la lista ----
    pub fn pon(&mut self, q: Que, r: Ent4) {
        let r = r.corta(&self.vis);
        if r.vacia() {
            return;
        }
        let mut h = Huella(self.hash);
        h.u(q.huella(self.mapas));
        self.l.o.push(Orden { q, r, h: h.0, fin: 0 });
    }
    fn abre(&mut self, q: Que, r: Ent4, mas: u64) {
        let mut h = Huella(self.hash);
        h.u(q.huella(self.mapas));
        h.u(mas);
        self.pila.push((self.l.o.len(), self.vis, self.hash));
        self.vis = self.vis.corta(&r);
        self.hash = h.0;
        self.l.o.push(Orden { q, r: self.vis, h: h.0, fin: 0 });
    }
    fn cierra(&mut self, q: Que) {
        let Some((i, v, h)) = self.pila.pop() else { return };
        let r = self.l.o[i].r;
        let mut hh = Huella(h);
        hh.u(q.huella(self.mapas));
        if matches!(q, Que::SacaCapa(..)) {
            // al cambiar algo de la capa entera cambian todos los de dentro: aquí basta con su sitio
            hh.u(self.l.o[i].h);
        }
        self.l.o[i].fin = self.l.o.len() as u32;
        self.l.o.push(Orden { q, r, h: hh.0, fin: 0 });
        self.vis = v;
        self.hash = h;
        // un recorte sin nada dentro sobra
        if self.l.o.len() == i + 2 {
            self.l.o.truncate(i);
        }
    }
    pub fn recorta(&mut self, r: Caj, rad: [f32; 4]) {
        if self.m.recta() {
            let q = self.m.caja(r);
            let k = self.m.0[0];
            self.abre(Que::Recorta(q, rad.map(|v| v * k)), q.entera(), 0);
        } else {
            let mut c = Camino::default();
            c.redondo(r, rad);
            self.recorta_c(&c, false);
        }
    }
    pub fn recorta_c(&mut self, c: &Camino, par: bool) {
        let q = Rc::new(c.quebradas(&self.m));
        let r = caja_de(&q);
        self.abre(Que::RecortaC(q, par), r, 0);
    }
    pub fn suelta(&mut self) { self.cierra(Que::Suelta) }
    /// Una capa que ocupa todo lo que se ve, con sus filtros.
    pub fn abre_capa(&mut self, f: &Rc<[Filtro]>, op: f32) {
        let h = Que::SacaCapa(op, f.clone(), Modo::Encima).huella(self.mapas);
        let v = self.vis;
        self.abre(Que::Capa, v, h);
    }
    pub fn cierra_capa(&mut self, f: Rc<[Filtro]>, op: f32, m: Modo) { self.cierra(Que::SacaCapa(op, f, m)) }
    /// Una caja lisa o con esquinas, con la pintura que sea.
    pub fn rect(&mut self, r: Caj, rad: [f32; 4], p: Pintura) { self.rect_m(r, rad, p, Modo::Encima) }
    fn rect_m(&mut self, r: Caj, rad: [f32; 4], p: Pintura, modo: Modo) {
        if !(r.w > 0.0 && r.h > 0.0) || modo == Modo::Encima && matches!(p, Pintura::Color(c) if c >> 24 == 0) {
            return;
        }
        if self.m.recta() {
            let q = self.m.caja(r);
            let k = self.m.0[0];
            self.pon(Que::Rect(q, rad.map(|v| v * k), p, modo), q.entera());
        } else {
            let mut c = Camino::default();
            c.redondo(r, rad);
            self.camino(&c, false, p);
        }
    }
    pub fn camino(&mut self, c: &Camino, par: bool, p: Pintura) {
        if matches!(p, Pintura::Color(c) if c >> 24 == 0) {
            return;
        }
        let q = Rc::new(c.quebradas(&self.m));
        let r = caja_de(&q).crece(1);
        self.pon(Que::Camino(q, par, p), r);
    }
    pub fn trazo(&mut self, c: &Camino, pl: &Pluma, p: Pintura) {
        let q = Rc::new(c.quebradas(&self.m));
        self.trazo_q(q, pl, p);
    }
    pub fn trazo_q(&mut self, q: Rc<Vec<Quebrada>>, pl: &Pluma, p: Pintura) {
        if matches!(p, Pintura::Color(c) if c >> 24 == 0) {
            return;
        }
        let k = self.m.aumento();
        let pl = Pluma { ancho: pl.ancho * k, rayas: pl.rayas.iter().map(|v| v * k).collect(), desfase: pl.desfase * k, ..pl.clone() };
        let m = pl.ancho * if pl.junta == Junta::Pico { pl.pico.min(6.0) } else { 1.0 };
        let r = caja_de(&q).crece(m as i32 + 2);
        self.pon(Que::Trazo(q, pl, p), r);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn texto(&mut self, cara: &Rc<Cara>, t: &str, x: f32, y: f32, tam: f32, sep: f32, w: f32, p: Pintura) {
        if t.is_empty() || matches!(p, Pintura::Color(c) if c >> 24 == 0) {
            return;
        }
        let r = self.m.caja(Caj::n(x - tam * 0.3, y - tam * 1.15, w + tam * 0.6, tam * 1.6)).entera();
        if r.corta(&self.vis).vacia() {
            return;
        }
        self.pon(Que::Texto(cara.clone(), t.into(), [x, y], tam, sep, self.m, p), r);
    }
    pub fn toca(&mut self, n: Id, r: Caj, rad: [f32; 4], c: Option<Rc<Vec<Quebrada>>>) {
        let q = match &c {
            Some(c) => caja_de(c),
            None => self.m.caja(r).entera(),
        };
        let vis = q.corta(&self.vis);
        if !vis.vacia() {
            self.l.toc.push(Diana { n, r, rad, m: self.mi, vis, c });
        }
    }
    fn pon_m(&mut self, m: Af) {
        self.m = m;
        self.l.ms.push(m);
        self.mi = self.l.ms.len() as u32 - 1;
    }
    /// Pinta con un ajuste de posición propio y luego lo deja como estaba.
    pub fn con_matriz(&mut self, m: Af, f: impl FnOnce(&mut Self)) {
        let (a, ai) = (self.m, self.mi);
        self.pon_m(a.por(&m));
        f(self);
        self.m = a;
        self.mi = ai;
    }

    // ---- la página ----
    pub fn pagina(&mut self) {
        let d = &*self.d;
        let (doc, r) = (d.doc, d.raiz());
        if r == 0 {
            return;
        }
        // el fondo de la página cubre la ventana entera
        let e = self.est(r);
        if e.display == Display::Nada {
            return;
        }
        let b = d.cuerpo();
        let con = |e: &Estilo| e.fondo >> 24 != 0 || e.fondo_img.iter().any(|i| *i != Img::Nada);
        self.fondo_de = if con(&e) { r } else if b != 0 && con(&self.est(b)) { b } else { 0 };
        let todo = Caj::n(0.0, 0.0, self.vw, self.vh);
        self.toca(r, todo, [0.0; 4], None);
        if self.fondo_de != 0 {
            let f = self.est(self.fondo_de);
            let c = &self.d[r].caja;
            let caja = Caj::n(c.ax, c.ay, c.w, c.h);
            self.fondos_de(&f, caja, [0.0; 4], [0.0; 4], [0.0; 4], Some(todo));
        }
        let c = &self.d[doc].caja;
        let (ch, cw) = (c.ch, c.cw);
        self.monton(r, true);
        if !self.impresa {
            self.barras_de(doc, r, todo, cw, ch, self.vent);
        }
    }
    /// Dibuja el elemento entero, con sus capas, giros y recortes.
    fn monton(&mut self, i: Id, ctx: bool) {
        let e = self.est(i);
        let c = &self.d[i].caja;
        let r = Caj::n(c.ax, c.ay, c.w, c.h);
        let (m0, mi0) = (self.m, self.mi);
        if e.con_tf() {
            let (ox, oy) = (r.x + e.origen_t.0.o0(Some(r.w)), r.y + e.origen_t.1.o0(Some(r.h)));
            let t = e.traslada.matriz(r.w, r.h).por(&e.rota.matriz(r.w, r.h)).por(&e.escalado.matriz(r.w, r.h)).por(&e.transforma.matriz(r.w, r.h));
            let m = m0.por(&Af::mueve(ox, oy)).por(&t).por(&Af::mueve(-ox, -oy));
            if m.det().abs() < 1e-9 {
                return;
            }
            self.pon_m(m);
        }
        let n0 = self.pila.len();
        let grupo = e.opacidad < 1.0 || !e.filtro.0.is_empty() || e.mezcla_m.0 != Modo::Encima || e.mascara.iter().any(|m| *m != Img::Nada);
        if e.opacidad <= 0.0 {
            // no se ve, pero se puede señalar
            if e.visible == Visible::Si && self.se_toca(i, &e) {
                self.toca(i, r, radios(&e, r.w, r.h), None);
            }
            self.m = m0;
            self.mi = mi0;
            return;
        }
        let mut corta = false;
        if grupo {
            let f: Rc<[Filtro]> = e.filtro.0.clone().into();
            let mut x = self.extension(i, &e);
            x = self.m.caja(x);
            let s = sale_filtro(&f);
            let mut h = Huella::default();
            h.u(Que::SacaCapa(e.opacidad, f.clone(), e.mezcla_m.0).huella(self.mapas));
            if s > 0 {
                // lo de fuera de la ventana también se difumina hacia dentro
                let v = self.vis;
                self.abre(Que::Capa, x.entera().crece(s), h.0);
                self.vis = v.crece(0).corta(&x.entera().crece(s));
            } else {
                self.abre(Que::Capa, x.entera(), h.0);
            }
        }
        if let Some(c) = self.corte(&e.corte, r) {
            self.recorta_c(&c.0, c.1);
            corta = true;
        }
        self.todo(i, ctx);
        if corta {
            self.suelta();
        }
        if grupo {
            for q in e.mascara.iter() {
                if let Img::Grad(g) = q {
                    let p = Pintura::Grad(Rc::new(self.grad(g, r, e.color)), self.m);
                    self.rect_m(r, [0.0; 4], p, Modo::DestDentro);
                }
            }
            let f: Rc<[Filtro]> = e.filtro.0.clone().into();
            while self.pila.len() > n0 + 1 {
                self.suelta();
            }
            self.cierra(Que::SacaCapa(e.opacidad, f, e.mezcla_m.0));
        }
        self.m = m0;
        self.mi = mi0;
    }
    /// Hasta dónde puede manchar un elemento con todo lo que lleva dentro.
    fn extension(&self, i: Id, e: &Estilo) -> Caj {
        let c = &self.d[i].caja;
        let mut r = Caj::n(c.ax, c.ay, c.w, c.h);
        if !e.recorta() {
            r = r.une(&Caj::n(c.ax + c.bor[3], c.ay + c.bor[0], c.cw, c.ch));
            // las cajas con posición o giradas pueden caer por cualquier lado
            let mut j = self.d.sigue(i, i);
            while j != 0 {
                let n = &self.d[j];
                let Some(q) = &n.estilo else {
                    j = self.d.salta(j, i);
                    continue;
                };
                if n.tipo == Tipo::Elem && q.display == Display::Nada || n.svg {
                    j = self.d.salta(j, i);
                    continue;
                }
                if n.caja.hay {
                    let mut k = Caj::n(n.caja.ax, n.caja.ay, n.caja.w, n.caja.h);
                    if q.con_tf() {
                        k = k.crece(k.w.max(k.h));
                    }
                    if !q.sombra.is_empty() {
                        k = k.crece(q.sombra.iter().filter(|s| !s.dentro).map(|s| s.b * 1.5 + s.e.max(0.0) + s.x.abs().max(s.y.abs())).fold(0.0, f32::max));
                    }
                    r = r.une(&k);
                }
                j = self.d.sigue(j, i);
            }
        }
        for s in e.sombra.iter().filter(|s| !s.dentro) {
            r = r.une(&Caj::n(c.ax + s.x, c.ay + s.y, c.w, c.h).crece(s.b * 1.5 + s.e.max(0.0) + 1.0));
        }
        for s in e.sombra_t.iter() {
            r = r.une(&Caj::n(c.ax + s.x, c.ay + s.y, c.w, c.h).crece(s.b * 1.5 + 1.0));
        }
        r.crece(e.ancho_contorno + e.sep_contorno.max(0.0) + e.tam * 0.4)
    }
    fn corte(&self, c: &Corte, r: Caj) -> Option<(Camino, bool)> {
        let mut p = Camino::default();
        let (w, h) = (Some(r.w), Some(r.h));
        match c {
            Corte::No | Corte::Url(_) => return None,
            Corte::Poligono(v) => {
                for (k, (x, y)) in v.iter().enumerate() {
                    let (x, y) = (r.x + x.o0(w), r.y + y.o0(h));
                    if k == 0 { p.mueve(x, y) } else { p.linea(x, y) }
                }
                p.cierra();
            }
            Corte::Circulo(a, x, y) => {
                let (cx, cy) = (x.o0(w), y.o0(h));
                let a = match a {
                    Some(a) => a.o0(Some(hipot(r.w, r.h) / core::f32::consts::SQRT_2)),
                    None => cx.min(cy).min(r.w - cx).min(r.h - cy),
                };
                p.elipse(r.x + cx, r.y + cy, a, a, 0.0, 0.0, 2.0 * PI, false);
            }
            Corte::Elipse(a, b, x, y) => p.elipse(r.x + x.o0(w), r.y + y.o0(h), a.o0(w), b.o0(h), 0.0, 0.0, 2.0 * PI, false),
            Corte::Mete(l, q) => {
                let m = [l[0].o0(h), l[1].o0(w), l[2].o0(h), l[3].o0(w)];
                p.redondo(r.mete(m), [q[0].o0(w), q[1].o0(w), q[2].o0(w), q[3].o0(w)]);
            }
            Corte::Camino(d) => p.anade(&de_svg(d), &Af::mueve(r.x, r.y)),
        }
        Some((p, false))
    }
    /// ¿Hace montón aparte dentro de `p`?
    fn apartado(&self, i: Id) -> Option<(f32, bool)> {
        let e = self.d[i].estilo.as_ref()?;
        if e.display == Display::Linea && !self.en_bloque(i) {
            return None;
        }
        let hijo = e.z.is_some() && e.posicion == Posicion::Normal && {
            let p = self.d[i].padre;
            matches!(self.est(p).display, Display::Flex | Display::LineaFlex | Display::Grid | Display::LineaGrid)
        };
        if e.posicion != Posicion::Normal || hijo || e.aparte() { Some((e.z.unwrap_or(0.0), hijo || e.aparte())) } else { None }
    }
    /// Un elemento en línea que al colocar acabó siendo un bloque (o que es una caja en sí mismo).
    fn en_bloque(&self, i: Id) -> bool { self.d[i].caja.trozos.is_empty() && self.d[i].caja.hay && (self.d[i].caja.w > 0.0 || self.d[i].caja.h > 0.0) }
    /// Los que van por encima (o por debajo) dentro del montón de `i`.
    fn recoge(&self, i: Id, r: &mut Vec<(f32, Id)>) {
        let mut v = Vec::new();
        vistos(self.d, i, &mut v);
        for h in v {
            if self.d[h].tag == SVG && self.d[h].svg && self.apartado(h).is_none() {
                continue;
            }
            match self.apartado(h) {
                Some((z, true)) => r.push((z, h)),
                Some((z, false)) => {
                    r.push((z, h));
                    self.recoge(h, r);
                }
                None => self.recoge(h, r),
            }
        }
    }
    fn todo(&mut self, i: Id, ctx: bool) {
        let e = self.est(i);
        let c = &self.d[i].caja;
        let r = Caj::n(c.ax, c.ay, c.w, c.h);
        let mut v = Vec::new();
        if ctx {
            self.recoge(i, &mut v);
            v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
        }
        self.fondo(i, &e);
        let abre = self.abre_corte(i, &e);
        for (_, n) in v.iter().filter(|x| x.0 < 0.0) {
            self.suelto(*n, i);
        }
        self.fondos(i);
        self.flujo(i);
        for (_, n) in v.iter().filter(|x| x.0 >= 0.0) {
            self.suelto(*n, i);
        }
        if abre {
            self.suelta();
        }
        let c = &self.d[i].caja;
        let (cw, ch) = (c.cw, c.ch);
        if i != self.d.raiz() {
            self.barras_de(i, i, r, cw, ch, (e.desborda_x, e.desborda_y));
        }
        self.contorno(&e, r);
    }
    fn abre_corte(&mut self, i: Id, e: &Estilo) -> bool {
        let c = &self.d[i].caja;
        if !e.recorta() || !c.trozos.is_empty() || i == self.d.raiz() {
            return false;
        }
        let r = Caj::n(c.ax, c.ay, c.w, c.h);
        let b = c.bor;
        let mut q = r.mete(b);
        if e.desborda_x == Desborda::Visible {
            (q.x, q.w) = (-1e5, 2e5);
        }
        if e.desborda_y == Desborda::Visible {
            (q.y, q.h) = (-1e5, 2e5);
        }
        self.recorta(q, menos(radios(e, r.w, r.h), b));
        true
    }
    /// Algo colocado aparte: hay que ponerle los recortes de las cajas que lo contienen.
    fn suelto(&mut self, n: Id, ctx: Id) {
        let mut v = Vec::new();
        let mut p = self.d[n].caja.cont;
        while p != ctx && p != 0 && p != self.d.doc {
            if self.est(p).recorta() {
                v.push(p);
            }
            p = self.d[p].caja.cont;
        }
        let mut k = 0;
        for p in v.iter().rev() {
            let e = self.est(*p);
            if self.abre_corte(*p, &e) {
                k += 1;
            }
        }
        if !self.vis.vacia() {
            let ctx = self.apartado(n).is_some_and(|a| a.1);
            self.monton(n, ctx);
        }
        for _ in 0..k {
            self.suelta();
        }
    }
    /// ¿Merece la pena mirar dentro? (lo que queda fuera de la ventana no se pinta)
    fn a_la_vista(&self, i: Id, e: &Estilo) -> bool {
        let c = &self.d[i].caja;
        let mut r = Caj::n(c.ax, c.ay, c.w, c.h);
        if !e.recorta() {
            r = r.une(&Caj::n(c.ax + c.bor[3], c.ay + c.bor[0], c.cw, c.ch));
        }
        let mut m = 40.0f32;
        for s in e.sombra.iter() {
            m = m.max(s.b * 1.5 + s.e.max(0.0) + s.x.abs().max(s.y.abs()));
        }
        !self.m.caja(r.crece(m)).entera().corta(&self.vis).vacia()
    }
    fn es_reemplazada(&self, i: Id) -> bool { self.d[i].tipo == Tipo::Elem && self.d[i].estilo.as_ref().is_some_and(|e| self.d.reemplaza(i, e)) }
    /// Primera vuelta: los fondos de los bloques.
    fn fondos(&mut self, i: Id) {
        if self.es_reemplazada(i) {
            return;
        }
        let mut v = Vec::new();
        vistos(self.d, i, &mut v);
        for h in v {
            let e = self.est(h);
            if e.flota != Flota::No && !e.fuera() || self.apartado(h).is_some() || e.display.en_linea() && !(e.display == Display::Linea && self.en_bloque(h) && !self.es_reemplazada(h)) || !self.a_la_vista(h, &e) {
                continue;
            }
            self.fondo(h, &e);
            let a = self.abre_corte(h, &e);
            self.fondos(h);
            if a {
                self.suelta();
            }
        }
    }
    /// Segunda vuelta: flotantes, texto y lo que va en las líneas.
    fn flujo(&mut self, i: Id) {
        if self.es_reemplazada(i) {
            return self.reemplazada(i);
        }
        let e = self.est(i);
        if e.display == Display::Lista {
            self.marca(i, &e);
        }
        let mut v = Vec::new();
        vistos(self.d, i, &mut v);
        let mut enlinea = false;
        for h in v {
            let e = self.est(h);
            let linea = e.display.en_linea() && !(e.display == Display::Linea && self.en_bloque(h) && !self.es_reemplazada(h));
            enlinea |= linea;
            if linea && e.flota == Flota::No || self.apartado(h).is_some() || !self.a_la_vista(h, &e) {
                continue;
            }
            if e.flota != Flota::No {
                self.todo(h, false);
                continue;
            }
            let a = self.abre_corte(h, &e);
            self.flujo(h);
            if a {
                self.suelta();
            }
            let c = &self.d[h].caja;
            let (r, cw, ch) = (Caj::n(c.ax, c.ay, c.w, c.h), c.cw, c.ch);
            self.barras_de(h, h, r, cw, ch, (e.desborda_x, e.desborda_y));
            self.contorno(&e, r);
        }
        let _ = enlinea;
        self.lineas(i, &e);
    }
    fn lineas(&mut self, i: Id, e: &Rc<Estilo>) {
        let ls = core::mem::take(&mut self.d[i].caja.lineas);
        if ls.is_empty() {
            return;
        }
        let texto = self.d[i].caja.texto.clone();
        let c = &self.d[i].caja;
        let (ox, oy) = (c.ax - self.d[i].sx, c.ay - self.d[i].sy);
        for l in &ls {
            // las líneas que no se ven no cuestan nada
            let r = self.m.caja(Caj::n(ox - 2000.0, oy + l.y - 60.0, 1e5, l.h + 120.0)).entera();
            if r.corta(&self.vis).vacia() {
                self.avanza_eleccion(i, l);
                continue;
            }
            for f in l.f.iter().filter(|f| f.k == 2) {
                self.fondo_linea(f.n, i);
            }
            for f in &l.f {
                match f.k {
                    1 => if self.apartado(f.n).is_none() {
                        let ef = self.est(f.n);
                        if self.a_la_vista(f.n, &ef) {
                            let op = self.op;
                            self.op = 1.0;
                            self.todo(f.n, false);
                            self.op = op;
                        }
                    },
                    0 => self.trozo_texto(i, e, f, &texto, ox, oy, l),
                    _ => {}
                }
            }
        }
        // los elementos que venían de renglones que no se ven también tienen fondo
        self.d[i].caja.lineas = ls;
    }
    fn avanza_eleccion(&mut self, _i: Id, _l: &Linea) {}
    /// Opacidad y corrimiento que ponen los elementos en línea entre `n` y su bloque.
    fn de_linea(&self, mut n: Id, bloque: Id) -> (f32, f32, f32) {
        let (mut op, mut dx, mut dy) = (1.0, 0.0, 0.0);
        while n != bloque && n != 0 {
            if let Some(e) = &self.d[n].estilo && e.display == Display::Linea {
                op *= e.opacidad;
                if e.posicion == Posicion::Relativa {
                    let c = &self.d[bloque].caja;
                    let q = corrida(e, c.w, c.h);
                    dx += q.0;
                    dy += q.1;
                }
            }
            n = self.d[n].padre;
        }
        (op, dx, dy)
    }
    fn fondo_linea(&mut self, n: Id, bloque: Id) {
        let e = self.est(n);
        if e.visible != Visible::Si {
            return;
        }
        let (op, dx, dy) = self.de_linea(n, bloque);
        let b = &self.d[bloque];
        let (ox, oy) = (b.caja.ax - b.sx + dx, b.caja.ay - b.sy + dy);
        let tr = self.d[n].caja.trozos.clone();
        let bor = self.d[n].caja.bor;
        let toca = self.se_toca(n, &e);
        for (r, prim, ult) in tr {
            let r = Caj::n(r.x + ox, r.y + oy, r.w, r.h);
            let mut b = bor;
            let mut rad = radios(&e, r.w, r.h);
            if !prim {
                b[3] = 0.0;
                (rad[0], rad[3]) = (0.0, 0.0);
            }
            if !ult {
                b[1] = 0.0;
                (rad[1], rad[2]) = (0.0, 0.0);
            }
            if op < 1.0 {
                let mut q = (*e).clone();
                q.fondo = con_alfa(q.fondo, op);
                self.pinta_caja(&q, r, b, [0.0; 4], rad);
            } else {
                self.pinta_caja(&e, r, b, [0.0; 4], rad);
            }
            if toca {
                self.toca(n, r, rad, None);
            }
            self.contorno(&e, r);
        }
    }
    pub fn se_toca(&self, n: Id, e: &Estilo) -> bool { e.toca != Toca::No && e.visible == Visible::Si && self.d[n].tipo != Tipo::Libre }
    #[allow(clippy::too_many_arguments)]
    fn trozo_texto(&mut self, i: Id, eb: &Rc<Estilo>, f: &Frag, texto: &Rc<str>, ox: f32, oy: f32, l: &Linea) {
        let p = self.d[f.n].padre;
        let e = self.est(p);
        if e.visible != Visible::Si || f.fin <= f.ini {
            return;
        }
        let t = &texto[f.ini as usize..f.fin as usize];
        let (op, dx, dy) = self.de_linea(p, i);
        let (x, y) = (ox + f.x + dx, oy + f.y + dy);
        let cara = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
        let sep = e.sep_letra;
        if e.selecciona.as_ref() != "none" && let Some(q) = self.elec {
            self.eleccion(i, f, t, x, oy + l.y + dy, l.h, &e, &cara, &q);
        }
        let mut tinta = con_alfa(e.col(e.tinta_t), op * self.op);
        let mut pin = Pintura::Color(tinta);
        if tinta >> 24 == 0 && let Some(q) = self.tinta_de_fondo(p) {
            pin = q;
            tinta = NEGRO;
        }
        for s in e.sombra_t.iter().rev() {
            let c = con_alfa(e.col(s.c), op);
            if s.b < 1.0 {
                self.palabras(&cara, t, x + s.x, y + s.y, &e, f, Pintura::Color(c));
            } else {
                // difuminada: se pinta en una capa aparte
                let r = self.m.caja(Caj::n(x + s.x, y + s.y - e.tam, f.w, e.tam * 1.4).crece(s.b * 1.5)).entera();
                let fi: Rc<[Filtro]> = [Filtro::Desenfoca(s.b * 0.5 * self.m.aumento())].into();
                let v = self.vis;
                self.abre(Que::Capa, r, 77 + s.b.to_bits() as u64);
                self.palabras(&cara, t, x + s.x, y + s.y, &e, f, Pintura::Color(c));
                self.cierra(Que::SacaCapa(1.0, fi, Modo::Encima));
                self.vis = v;
            }
        }
        let rayas = self.rayados(p, i);
        for (r, c, est, g, sepr, tam, _) in rayas.iter().filter(|r| r.0 != 2) {
            let _ = r;
            let dy = if *r == 1 { sepr.unwrap_or(tam * 0.11) + g / 2.0 } else { -tam * 0.86 };
            self.raya(x, y + dy, f.w, *g, *est, con_alfa(*c, op));
        }
        let _ = (sep, tinta, eb);
        self.palabras(&cara, t, x, y, &e, f, pin);
        for (_, c, est, g, _, tam, _) in rayas.iter().filter(|r| r.0 == 2) {
            self.raya(x, y - tam * 0.29, f.w, *g, *est, con_alfa(*c, op));
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn palabras(&mut self, cara: &Rc<Cara>, t: &str, x: f32, y: f32, e: &Estilo, f: &Frag, p: Pintura) {
        if f.just == 0.0 && e.sep_palabra == 0.0 {
            return self.texto(cara, t, x, y, e.tam, e.sep_letra, f.w, p);
        }
        let esp = self.fu.ancho(cara, " ", e.tam, e.sep_letra) + e.sep_palabra + f.just;
        let mut x = x;
        for (k, w) in t.split(' ').enumerate() {
            if k > 0 {
                x += esp;
            }
            let a = self.fu.ancho(cara, w, e.tam, e.sep_letra);
            self.texto(cara, w, x, y, e.tam, e.sep_letra, a, p.clone());
            x += a;
        }
    }
    /// Subrayados y tachados que tocan a este texto: los suyos y los de quien lo contiene.
    fn rayados(&self, mut n: Id, bloque: Id) -> Vec<(u8, Color, EstiloBorde, f32, Option<f32>, f32, Id)> {
        let mut r = Vec::new();
        let mut dentro = true;
        while n != 0 && n != self.d.doc {
            let Some(e) = &self.d[n].estilo else { break };
            if e.rayado.0 != 0 && (dentro || e.display != Display::Linea) {
                for b in [1u8, 2, 4] {
                    if e.rayado.0 & b != 0 {
                        let g = match &e.grosor_rayado {
                            L::Auto => (e.tam / 14.0).max(1.0),
                            l => l.o0(Some(e.tam)).max(1.0),
                        };
                        let sep = if let L::Auto = e.sep_rayado { None } else { Some(e.sep_rayado.o0(Some(e.tam))) };
                        r.push((b, e.col(if e.col_rayado == ACTUAL { e.tinta_t } else { e.col_rayado }), e.est_rayado, g.redondo().max(1.0), sep, e.tam, n));
                    }
                }
            }
            if n == bloque {
                dentro = false;
            }
            if e.display != Display::Linea && e.display != Display::Bloque && e.display != Display::Lista || e.fuera() || e.flota != Flota::No {
                break;
            }
            n = self.d[n].padre;
        }
        r
    }
    fn raya(&mut self, x: f32, y: f32, w: f32, g: f32, est: EstiloBorde, c: Color) {
        let y = y.redondo();
        match est {
            EstiloBorde::Onda => {
                let mut p = Camino::default();
                let (a, paso) = (g.max(1.0) * 1.2, g.max(1.0) * 3.0);
                p.mueve(x, y);
                let mut q = 0.0;
                let mut s = 1.0;
                while q < w {
                    p.cuad(x + q + paso / 2.0, y + a * 1.6 * s, x + q + paso, y);
                    q += paso;
                    s = -s;
                }
                self.trazo(&p, &Pluma { ancho: g, ..Pluma::default() }, Pintura::Color(c));
            }
            EstiloBorde::Puntos | EstiloBorde::Rayas => {
                let mut p = Camino::default();
                p.mueve(x, y + g / 2.0);
                p.linea(x + w, y + g / 2.0);
                let k = if est == EstiloBorde::Puntos { 1.0 } else { 3.0 };
                self.trazo(&p, &Pluma { ancho: g, rayas: vec![g * k, g * k.max(1.5)], ..Pluma::default() }, Pintura::Color(c));
            }
            EstiloBorde::Doble => {
                self.rect(Caj::n(x, y, w, g), [0.0; 4], Pintura::Color(c));
                self.rect(Caj::n(x, y + 2.0 * g, w, g), [0.0; 4], Pintura::Color(c));
            }
            _ => self.rect(Caj::n(x, y, w, g), [0.0; 4], Pintura::Color(c)),
        }
    }
    /// `background-clip: text`: el texto transparente se pinta con el fondo de quien lo pide.
    fn tinta_de_fondo(&mut self, mut n: Id) -> Option<Pintura> {
        while n != 0 && n != self.d.doc {
            let e = self.est(n);
            if e.fondo_clip.contains(&Cual::Texto) {
                let c = &self.d[n].caja;
                let r = if let Some((t, _, _)) = c.trozos.first() {
                    let b = &self.d[c.cont];
                    Caj::n(t.x + b.caja.ax - b.sx, t.y + b.caja.ay - b.sy, t.w, t.h)
                } else {
                    Caj::n(c.ax, c.ay, c.w, c.h)
                };
                for g in e.fondo_img.iter() {
                    if let Img::Grad(g) = g {
                        return Some(Pintura::Grad(Rc::new(self.grad(g, r, e.color)), self.m));
                    }
                }
                return if e.fondo >> 24 != 0 { Some(Pintura::Color(e.fondo)) } else { None };
            }
            n = self.d[n].padre;
        }
        None
    }
    #[allow(clippy::too_many_arguments)]
    fn eleccion(&mut self, i: Id, f: &Frag, t: &str, x: f32, y: f32, h: f32, e: &Estilo, cara: &Rc<Cara>, q: &Eleccion) {
        let (en_a, en_b) = (q.a.0 == i, q.b.0 == i);
        let dentro = self.d.dentro_eleccion(i, q.a.0, q.b.0);
        if !dentro {
            return;
        }
        let ini = if en_a { q.a.1.max(f.ini) } else { f.ini };
        let fin = if en_b { q.b.1.min(f.fin) } else { f.fin };
        if ini >= fin {
            return;
        }
        let corta = |k: u32| {
            let mut k = (k - f.ini) as usize;
            while !t.is_char_boundary(k) {
                k -= 1;
            }
            k
        };
        let a = self.fu.ancho(cara, &t[..corta(ini)], e.tam, e.sep_letra);
        let b = self.fu.ancho(cara, &t[..corta(fin)], e.tam, e.sep_letra);
        self.rect(Caj::n(x + a, y, b - a, h), [0.0; 4], Pintura::Color(0x593b_82f6));
    }
    /// El punto o el número de un elemento de lista.
    fn marca(&mut self, i: Id, e: &Rc<Estilo>) {
        if e.lista == ListaTipo::Nada || e.visible != Visible::Si {
            return;
        }
        let mut col = e.color;
        let mut tam = e.tam;
        if let Some(q) = self.c.calcula(self.d, i, e, Falso::Marca) {
            col = q.color;
            tam = q.tam;
        }
        let c = &self.d[i].caja;
        let (ax, ay) = (c.ax, c.ay);
        let cara = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
        // a la altura de la primera línea que haya dentro
        let mut base = None;
        let mut n = i;
        while n != 0 {
            if let Some(l) = self.d[n].caja.lineas.first() {
                if let Some(f) = l.f.iter().find(|f| f.k == 0) {
                    base = Some(self.d[n].caja.ay + f.y);
                }
                break;
            }
            n = self.d.elementos(n).next().unwrap_or(0);
        }
        let (a, b, _) = self.fu.medidas(&cara, e.tam);
        let lh = match e.alto_linea {
            Alto::Num(k) => k * e.tam,
            Alto::Px(v) => v,
            Alto::Normal => a + b,
        };
        let y = base.unwrap_or(ay + c.bor[0] + c.rel[0] + (lh - a - b) / 2.0 + a);
        let fuera = &*e.lista_dentro != "inside";
        let x0 = ax + c.bor[3] + c.rel[3];
        let p = Pintura::Color(col);
        let medio = y - e.tam * 0.33;
        let r = tam * 0.18;
        let cx = if fuera { ax - tam * 0.62 } else { x0 + tam * 0.35 };
        match e.lista {
            ListaTipo::Punto => self.rect(Caj::n(cx - r, medio - r, 2.0 * r, 2.0 * r), [r; 4], p),
            ListaTipo::Circulo => {
                let mut q = Camino::default();
                q.elipse(cx, medio, r, r, 0.0, 0.0, 2.0 * PI, false);
                self.trazo(&q, &Pluma::default(), p);
            }
            ListaTipo::Cuadro => self.rect(Caj::n((cx - r).redondo(), (medio - r).redondo(), (2.0 * r).redondo(), (2.0 * r).redondo()), [0.0; 4], p),
            ListaTipo::Cerrado | ListaTipo::Abierto => {
                let mut q = Camino::default();
                let k = tam * 0.3;
                let v = if e.lista == ListaTipo::Cerrado { [(-0.6, -1.0), (0.9, 0.0), (-0.6, 1.0)] } else { [(-1.0, -0.6), (1.0, -0.6), (0.0, 0.9)] };
                for (j, (a, b)) in v.iter().enumerate() {
                    if j == 0 { q.mueve(cx + a * k, medio + b * k) } else { q.linea(cx + a * k, medio + b * k) }
                }
                q.cierra();
                self.camino(&q, false, p);
            }
            t => {
                let n = self.numero(i);
                let s = alloc::format!("{}.", cifra(n, t));
                let w = self.fu.ancho(&cara, &s, tam, 0.0);
                let x = if fuera { ax - w - tam * 0.4 } else { x0 };
                self.texto(&cara, &s, x, y, tam, 0.0, w, p);
            }
        }
    }
    fn numero(&self, i: Id) -> i32 {
        let ol = self.d[i].padre;
        let mut n = self.d.num(ol, START).unwrap_or(1.0) as i32 - 1;
        for h in self.d.elementos(ol).filter(|h| self.d.es(*h, LI)) {
            n = self.d.num(h, VALUE).map_or(n + 1, |v| v as i32);
            if h == i {
                break;
            }
        }
        n
    }

    // ---- fondos, bordes y sombras ----
    fn fondo(&mut self, i: Id, e: &Rc<Estilo>) {
        let c = &self.d[i].caja;
        if !c.hay || !c.trozos.is_empty() {
            return;
        }
        let (r, b, rel) = (Caj::n(c.ax, c.ay, c.w, c.h), c.bor, c.rel);
        let rad = radios(e, r.w, r.h);
        if e.visible != Visible::Si {
            return;
        }
        if i == self.fondo_de {
            let mut q = (**e).clone();
            q.fondo = 0;
            q.fondo_img = Rc::from([]);
            self.pinta_caja(&q, r, b, rel, rad);
        } else {
            self.pinta_caja(e, r, b, rel, rad);
        }
        if self.se_toca(i, e) {
            self.toca(i, r, rad, None);
        }
    }
    pub fn pinta_caja(&mut self, e: &Estilo, r: Caj, b: [f32; 4], rel: [f32; 4], rad: [f32; 4]) {
        for s in e.sombra.iter().rev().filter(|s| !s.dentro) {
            self.sombra(r, rad, s, e.col(s.c));
        }
        if !e.cristal.0.is_empty() {
            let q = self.m.caja(r);
            let k = self.m.aumento();
            let f: Rc<[Filtro]> = e.cristal.0.iter().map(|f| if let Filtro::Desenfoca(b) = f { Filtro::Desenfoca(b * k) } else { f.clone() }).collect();
            self.pon(Que::Cristal(q, rad.map(|v| v * k), f), q.entera());
        }
        self.fondos_de(e, r, b, rel, rad, None);
        let ri = r.mete(b);
        for s in e.sombra.iter().rev().filter(|s| s.dentro) {
            self.sombra(ri, menos(rad, b), s, e.col(s.c));
        }
        self.bordes(e, r, b, rad);
    }
    pub fn sombra(&mut self, r: Caj, rad: [f32; 4], s: &Sombra, c: Color) {
        if c >> 24 == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let c = con_alfa(c, self.op);
        if self.m.recta() {
            let k = self.m.0[0];
            let q = self.m.caja(r);
            let v = [s.x * k, s.y * k, s.b * k, s.e * k];
            let man = if s.dentro { q } else { Caj::n(q.x + v[0], q.y + v[1], q.w, q.h).crece(v[2] * 1.5 + v[3].max(0.0) + 2.0) };
            self.pon(Que::Sombra(q, rad.map(|v| v * k), v, c, s.dentro), man.entera());
        } else if !s.dentro {
            // girada: se pinta la silueta en una capa y se difumina
            let q = Caj::n(r.x + s.x, r.y + s.y, r.w, r.h).crece(s.e);
            let b = s.b * 0.5 * self.m.aumento();
            let fi: Rc<[Filtro]> = [Filtro::Desenfoca(b)].into();
            let man = self.m.caja(q).crece(b * 3.0 + 2.0).entera();
            self.abre(Que::Capa, man, 78 + b.to_bits() as u64);
            let mut p = Camino::default();
            p.redondo(q, rad);
            self.camino(&p, false, Pintura::Color(c));
            self.cierra(Que::SacaCapa(1.0, fi, Modo::Encima));
        }
    }
    /// Color e imágenes de fondo. `lienzo`: se pinta en esa caja aunque se mida con `r` (el fondo de la página).
    fn fondos_de(&mut self, e: &Estilo, r: Caj, b: [f32; 4], rel: [f32; 4], rad: [f32; 4], lienzo: Option<Caj>) {
        fn el<T: Clone>(v: &[T], k: usize, z: T) -> T { if v.is_empty() { z } else { v[k % v.len()].clone() } }
        let clip = |c: Cual| match c {
            Cual::Borde | Cual::Texto => (r, rad),
            Cual::Relleno => (r.mete(b), menos(rad, b)),
            Cual::Contenido => (r.mete(b).mete(rel), menos(menos(rad, b), rel)),
        };
        let n = e.fondo_img.len();
        let uc = el(&e.fondo_clip, n.saturating_sub(1), Cual::Borde);
        if e.fondo >> 24 != 0 && uc != Cual::Texto {
            let (q, ra) = clip(uc);
            let q = lienzo.unwrap_or(q);
            self.rect(q, ra, Pintura::Color(con_alfa(e.fondo, self.op)));
        }
        for k in (0..n).rev() {
            let img = e.fondo_img[k].clone();
            if img == Img::Nada {
                continue;
            }
            let c = el(&e.fondo_clip, k, Cual::Borde);
            if c == Cual::Texto {
                continue;
            }
            let (mut q, ra) = clip(c);
            let fijo = el(&e.fondo_fijo, k, false);
            let mut o = if fijo { Caj::n(0.0, 0.0, self.vw, self.vh) } else { clip(el(&e.fondo_origen, k, Cual::Relleno)).0 };
            if let Some(l) = lienzo {
                q = l;
                if o.h < 1.0 {
                    o.h = l.h;
                }
            }
            let rep = el(&e.fondo_rep, k, Repite(0, 0));
            let pos = el(&e.fondo_pos, k, Par::default());
            // medidas propias: los degradados no tienen
            let (nat, mapa) = match &img {
                Img::Url(u) => {
                    let m = self.mapa_de(u);
                    let x = &self.mapas[m as usize];
                    if !x.hay {
                        continue;
                    }
                    (Some((x.w, x.h)), m)
                }
                _ => (None, 0),
            };
            let (mut tw, mut th) = match (el(&e.fondo_tam, k, Tam::Auto), nat) {
                (Tam::Auto, None) => (o.w, o.h),
                (Tam::Auto, Some(n)) => n,
                (Tam::Cubre | Tam::Cabe, None) => (o.w, o.h),
                (Tam::Cubre, Some(n)) => {
                    let k = (o.w / n.0.max(1.0)).max(o.h / n.1.max(1.0));
                    (n.0 * k, n.1 * k)
                }
                (Tam::Cabe, Some(n)) => {
                    let k = (o.w / n.0.max(1.0)).min(o.h / n.1.max(1.0));
                    (n.0 * k, n.1 * k)
                }
                (Tam::De(a, b), n) => match (a.da(Some(o.w)), b.da(Some(o.h)), n) {
                    (Some(a), Some(b), _) => (a, b),
                    (Some(a), None, Some(n)) => (a, a * n.1 / n.0.max(0.01)),
                    (None, Some(b), Some(n)) => (b * n.0 / n.1.max(0.01), b),
                    (Some(a), None, None) => (a, o.h),
                    (None, Some(b), None) => (o.w, b),
                    (_, _, Some(n)) => n,
                    _ => (o.w, o.h),
                },
            };
            if !(tw > 0.0 && th > 0.0) {
                continue;
            }
            if tw >= 1.0 && th >= 1.0 && nat.is_none() && (tw - tw.redondo()).abs() < 0.2 && (th - th.redondo()).abs() < 0.2 {
                (tw, th) = (tw.redondo(), th.redondo());
            }
            let (px, py) = (o.x + sitio_fondo(&pos.0, o.w, tw), o.y + sitio_fondo(&pos.1, o.h, th));
            let baldosa = Caj::n(px, py, tw, th);
            let cubre_x = rep.0 == 1 || px <= q.x + 0.01 && px + tw >= q.x + q.w - 0.01;
            let cubre_y = rep.1 == 1 || py <= q.y + 0.01 && py + th >= q.y + q.h - 0.01;
            match &img {
                Img::Grad(g) if cubre_x && cubre_y => {
                    let p = Pintura::Grad(Rc::new(self.grad(g, baldosa, e.color)), self.m);
                    let todo = px <= q.x + 0.01 && py <= q.y + 0.01 && px + tw >= q.x + q.w - 0.01 && py + th >= q.y + q.h - 0.01;
                    if todo {
                        self.rect(q, ra, p);
                    } else {
                        self.recorta(q, ra);
                        self.rect(baldosa, [0.0; 4], p);
                        self.suelta();
                    }
                }
                Img::Grad(g) => {
                    // se hace una baldosa y se repite
                    let k = self.m.aumento().max(0.01);
                    let (bw, bh) = ((tw * k).redondo().clamp(1.0, 2048.0), (th * k).redondo().clamp(1.0, 2048.0));
                    let gr = Rc::new(self.grad(g, Caj::n(0.0, 0.0, tw, th), e.color));
                    let ma = Af::escala(bw / tw, bh / th);
                    let mut h = Huella::default();
                    pon_grad(&mut h, &gr, &ma);
                    h.f(bw);
                    h.f(bh);
                    let l = match self.g.teselas.get(&h.0) {
                        Some(l) => l.clone(),
                        None => {
                            let mut pn = Pincel::default();
                            let c = Ent4::n(0, 0, bw as i32, bh as i32);
                            pn.empieza(Lienzo::nuevo(c), c);
                            pn.rect(Caj::n(0.0, 0.0, bw, bh), &Pintura::Grad(gr, ma));
                            let l = Rc::new(pn.acaba());
                            if self.g.teselas.len() > 200 {
                                self.g.teselas.clear();
                            }
                            self.g.teselas.insert(h.0, l.clone());
                            l
                        }
                    };
                    self.baldosas(l, baldosa, q, ra, rep, tw / bw, th / bh);
                }
                Img::Url(_) => {
                    let suave = !matches!(&*e.pixeles, "pixelated" | "crisp-edges");
                    let Some(l) = self.lienzo_de(mapa, tw, th) else { continue };
                    if cubre_x && cubre_y {
                        self.recorta(q, ra);
                        let s = Caj::n(0.0, 0.0, l.w as f32, l.h as f32);
                        self.imagen(l, s, baldosa, suave);
                        self.suelta();
                    } else {
                        let (lw, lh) = (l.w as f32, l.h as f32);
                        self.baldosas(l, baldosa, q, ra, rep, tw / lw, th / lh);
                    }
                }
                Img::Nada => {}
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn baldosas(&mut self, l: Rc<Lienzo>, b: Caj, q: Caj, rad: [f32; 4], rep: Repite, kx: f32, ky: f32) {
        let mut z = q;
        if rep.0 == 1 {
            (z.x, z.w) = (b.x.max(q.x), (b.x + b.w).min(q.x + q.w) - b.x.max(q.x));
        }
        if rep.1 == 1 {
            (z.y, z.h) = (b.y.max(q.y), (b.y + b.h).min(q.y + q.h) - b.y.max(q.y));
        }
        if z.w <= 0.0 || z.h <= 0.0 {
            return;
        }
        let m = self.m.por(&Af::mueve(b.x, b.y)).por(&Af::escala(kx, ky));
        let justo = |v: f32| (v - v.redondo()).abs() < 0.01;
        let suave = !(m.solo_mueve() && justo(m.0[4]) && justo(m.0[5]));
        let p = Pintura::Imagen(l, m, suave, true);
        if z == q {
            self.rect(q, rad, p);
        } else {
            self.recorta(q, rad);
            self.rect(z, [0.0; 4], p);
            self.suelta();
        }
    }
    pub fn imagen(&mut self, l: Rc<Lienzo>, s: Caj, r: Caj, suave: bool) {
        let e = self.m.caja(r).entera();
        self.pon(Que::Imagen(l, s, r, self.m, suave), e);
    }
    /// Número de la imagen de una dirección; si es nueva, se pide.
    pub fn mapa_de(&mut self, u: &Rc<str>) -> u32 {
        if let Some(m) = self.g.urls.get(u) {
            return *m;
        }
        self.mapas.push(Mapa::default());
        let m = self.mapas.len() as u32 - 1;
        self.g.urls.insert(u.clone(), m);
        self.g.pide.push((m, u.clone()));
        m
    }
    /// Los puntos de una imagen; los dibujos SVG se hacen a la medida.
    pub fn lienzo_de(&mut self, m: u32, w: f32, h: f32) -> Option<Rc<Lienzo>> {
        let x = self.mapas.get(m as usize)?;
        if !x.hay {
            return None;
        }
        let Some(t) = x.svg.clone() else { return Some(x.l.clone()) };
        let k = self.m.aumento().max(0.05);
        let (pw, ph) = ((w * k).techo().clamp(1.0, 4096.0), (h * k).techo().clamp(1.0, 4096.0));
        let mut hu = Huella(m as u64 + 1000);
        hu.f(pw);
        hu.f(ph);
        if let Some(l) = self.g.teselas.get(&hu.0) {
            return Some(l.clone());
        }
        let l = Rc::new(crate::svg::a_lienzo(&t, pw, ph, self.fu));
        self.g.teselas.insert(hu.0, l.clone());
        Some(l)
    }
    /// Un degradado de CSS puesto en la caja `r`.
    pub fn grad(&self, g: &GradCss, r: Caj, _color: Color) -> Grad {
        let (forma, largo) = match &g.f {
            FormaCss::Angulo(_) | FormaCss::Esquina(..) => {
                let (dx, dy) = match g.f {
                    FormaCss::Angulo(a) => (seno(a), -coseno(a)),
                    FormaCss::Esquina(x, y) if x == 0.0 || y == 0.0 => (x, y),
                    // hacia una esquina: la línea del 50 % pasa por las otras dos
                    FormaCss::Esquina(x, y) => {
                        let l = hipot(r.w, r.h).max(0.001);
                        (x * r.h / l, y * r.w / l)
                    }
                    _ => (0.0, 1.0),
                };
                let l = (r.w * dx).abs() + (r.h * dy).abs();
                let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                (Forma::Lineal([cx - dx * l / 2.0, cy - dy * l / 2.0], [cx + dx * l / 2.0, cy + dy * l / 2.0]), l)
            }
            FormaCss::Radial(cir, tam, med, x, y) => {
                let (px, py) = (x.o0(Some(r.w)), y.o0(Some(r.h)));
                let (l, d, a, b) = (px.abs(), (r.w - px).abs(), py.abs(), (r.h - py).abs());
                let (rx, ry) = match med {
                    Some((a, _)) if *cir => {
                        let v = a.o0(Some(r.w));
                        (v, v)
                    }
                    Some((a, b)) => (a.o0(Some(r.w)), b.o0(Some(r.h))),
                    None => {
                        let (nx, ny, fx, fy) = (l.min(d), a.min(b), l.max(d), a.max(b));
                        match (tam, cir) {
                            (0, true) => (nx.min(ny), nx.min(ny)),
                            (2, true) => (fx.max(fy), fx.max(fy)),
                            (1, true) => (hipot(nx, ny), hipot(nx, ny)),
                            (_, true) => (hipot(fx, fy), hipot(fx, fy)),
                            (0, _) => (nx, ny),
                            (2, _) => (fx, fy),
                            (1, _) => (nx * core::f32::consts::SQRT_2, ny * core::f32::consts::SQRT_2),
                            _ => (fx * core::f32::consts::SQRT_2, fy * core::f32::consts::SQRT_2),
                        }
                    }
                };
                (Forma::Radial([r.x + px, r.y + py], [rx.max(0.01), ry.max(0.01)]), rx.max(0.01))
            }
            FormaCss::Conico(a, x, y) => (Forma::Conico([r.x + x.o0(Some(r.w)), r.y + y.o0(Some(r.h))], *a), 1.0),
        };
        let mut p: Vec<(Option<f32>, Color)> = g.p.iter().map(|(c, l)| (l.da(Some(largo)).map(|v| v / largo.max(0.001)), *c)).collect();
        if let Some(x) = p.first_mut() && x.0.is_none() {
            x.0 = Some(0.0);
        }
        if let Some(x) = p.last_mut() && x.0.is_none() {
            x.0 = Some(1.0);
        }
        // los que no dicen dónde van se reparten
        let mut i = 0;
        let mut min = f32::MIN;
        while i < p.len() {
            if let Some(v) = p[i].0 {
                min = min.max(v);
                p[i].0 = Some(min);
                i += 1;
                continue;
            }
            let j = (i..p.len()).find(|k| p[*k].0.is_some()).unwrap_or(p.len() - 1);
            let (a, b) = (min, p[j].0.unwrap_or(1.0).max(min));
            let n = (j - i + 1) as f32;
            for k in i..j {
                p[k].0 = Some(a + (b - a) * (k - i + 1) as f32 / n);
            }
            i = j;
        }
        let mut f = forma;
        let mut p: Vec<(f32, Color)> = p.iter().map(|(a, c)| (a.unwrap_or(0.0), *c)).collect();
        // repetido, o con paradas fuera de 0..1: se ajusta la línea a lo que ocupan
        let (a, b) = (p[0].0, p[p.len() - 1].0);
        if (g.repite || a < 0.0 || b > 1.0) && b > a {
            match &mut f {
                Forma::Lineal(x, y) => {
                    let (o, d) = (*x, [y[0] - x[0], y[1] - x[1]]);
                    *x = [o[0] + d[0] * a, o[1] + d[1] * a];
                    *y = [o[0] + d[0] * b, o[1] + d[1] * b];
                    p.iter_mut().for_each(|v| v.0 = (v.0 - a) / (b - a));
                }
                Forma::Radial(_, r) if a.abs() < 1e-6 || !g.repite => {
                    r[0] *= b;
                    r[1] *= b;
                    p.iter_mut().for_each(|v| v.0 /= b);
                }
                Forma::Conico(..) if g.repite => {
                    // se escriben las vueltas que hagan falta
                    let n = p.clone();
                    let paso = b - a;
                    let mut k = paso;
                    while k < 1.0 && p.len() < 2000 {
                        p.extend(n.iter().map(|v| (v.0 + k, v.1)));
                        k += paso;
                    }
                }
                _ => {}
            }
        }
        Grad { f, p, repite: g.repite && !matches!(f, Forma::Conico(..)) }
    }
    fn bordes(&mut self, e: &Estilo, r: Caj, b: [f32; 4], rad: [f32; 4]) {
        if b.iter().all(|v| *v <= 0.0) || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        // un degradado por borde (`border-image`): sin esquinas redondas, y en lugar del color
        if let Img::Grad(g) = &e.borde_img {
            let p = Pintura::Grad(Rc::new(self.grad(g, r, e.color)), self.m);
            for q in [Caj::n(r.x, r.y, r.w, b[0]), Caj::n(r.x, r.y + r.h - b[2], r.w, b[2]), Caj::n(r.x, r.y + b[0], b[3], r.h - b[0] - b[2]), Caj::n(r.x + r.w - b[1], r.y + b[0], b[1], r.h - b[0] - b[2])] {
                if q.w > 0.0 && q.h > 0.0 {
                    self.rect(q, [0.0; 4], p.clone());
                }
            }
            return;
        }
        let col = [e.col_arriba, e.col_derecha, e.col_abajo, e.col_izquierda].map(|c| con_alfa(e.col(c), self.op));
        let est = [e.est_arriba, e.est_derecha, e.est_abajo, e.est_izquierda];
        let ri = r.mete(b);
        let recto = rad.iter().all(|v| *v <= 0.0);
        let igual = |k: usize| b[k] <= 0.0 || (col[k], est[k]) == (col[(0..4).find(|k| b[*k] > 0.0).unwrap_or(0)], est[(0..4).find(|k| b[*k] > 0.0).unwrap_or(0)]);
        let uno = (0..4).all(igual);
        let k0 = (0..4).find(|k| b[*k] > 0.0).unwrap_or(0);
        let liso = |e: EstiloBorde| matches!(e, EstiloBorde::Liso | EstiloBorde::Auto);
        if uno && liso(est[k0]) {
            let p = Pintura::Color(col[k0]);
            if recto {
                self.rect(Caj::n(r.x, r.y, r.w, b[0]), [0.0; 4], p.clone());
                self.rect(Caj::n(r.x, r.y + r.h - b[2], r.w, b[2]), [0.0; 4], p.clone());
                self.rect(Caj::n(r.x, r.y + b[0], b[3], r.h - b[0] - b[2]), [0.0; 4], p.clone());
                self.rect(Caj::n(r.x + r.w - b[1], r.y + b[0], b[1], r.h - b[0] - b[2]), [0.0; 4], p);
                return;
            }
            let mut c = Camino::default();
            c.redondo(r, rad);
            if ri.w > 0.0 && ri.h > 0.0 {
                dentro_redondo(&mut c, ri, rad, b);
            }
            return self.camino(&c, true, p);
        }
        if uno && matches!(est[k0], EstiloBorde::Rayas | EstiloBorde::Puntos) && b.iter().all(|v| *v == b[k0]) {
            let g = b[k0];
            let mut c = Camino::default();
            let q = r.crece(-g / 2.0);
            let rm = rad.map(|v| (v - g / 2.0).max(0.0));
            let puntos = est[k0] == EstiloBorde::Puntos;
            c.redondo(q, rm);
            let largo = c.largo();
            let paso = if puntos { g * 2.0 } else { g * if g < 3.0 { 5.0 } else { 3.6 } };
            let paso = largo / (largo / paso).redondo().max(1.0);
            let pl = if puntos && g > 1.5 { Pluma { ancho: g, punta: Punta::Redonda, rayas: vec![0.01, paso - 0.01], ..Pluma::default() } } else { Pluma { ancho: g, rayas: vec![paso * if puntos { 0.5 } else { 0.6 }, paso * if puntos { 0.5 } else { 0.4 }], ..Pluma::default() } };
            return self.trazo(&c, &pl, Pintura::Color(col[k0]));
        }
        // cada lado por su cuenta, con las esquinas cortadas en diagonal
        let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
        let q = |k: usize| -> [[f32; 2]; 4] {
            let (a, c) = (ri.x + ri.w, ri.y + ri.h);
            match k {
                0 => [[x0, y0], [x1, y0], [a, ri.y], [ri.x, ri.y]],
                1 => [[x1, y0], [x1, y1], [a, c], [a, ri.y]],
                2 => [[x1, y1], [x0, y1], [ri.x, c], [a, c]],
                _ => [[x0, y1], [x0, y0], [ri.x, ri.y], [ri.x, c]],
            }
        };
        for k in 0..4 {
            if b[k] <= 0.0 || col[k] >> 24 == 0 {
                continue;
            }
            let claro = |c: Color, f: f32| mezcla_color(c, if f > 0.0 { 0xffff_ffff } else { (c & 0xff00_0000) | 0x30_3030 }, f.abs());
            let c = match est[k] {
                EstiloBorde::Hundido | EstiloBorde::Surco => if k == 0 || k == 3 { claro(col[k], -0.4) } else { claro(col[k], 0.35) },
                EstiloBorde::Saliente | EstiloBorde::Relieve => if k == 0 || k == 3 { claro(col[k], 0.35) } else { claro(col[k], -0.4) },
                _ => col[k],
            };
            if recto {
                let v = [Caj::n(x0, y0, r.w, b[0]), Caj::n(x1 - b[1], y0, b[1], r.h), Caj::n(x0, y1 - b[2], r.w, b[2]), Caj::n(x0, y0, b[3], r.h)][k];
                match est[k] {
                    EstiloBorde::Rayas | EstiloBorde::Puntos => {
                        let g = b[k];
                        let mut p = Camino::default();
                        if k % 2 == 0 {
                            p.mueve(v.x, v.y + g / 2.0);
                            p.linea(v.x + v.w, v.y + g / 2.0);
                        } else {
                            p.mueve(v.x + g / 2.0, v.y);
                            p.linea(v.x + g / 2.0, v.y + v.h);
                        }
                        let s = if est[k] == EstiloBorde::Puntos { g } else { g * 3.0 };
                        self.trazo(&p, &Pluma { ancho: g, rayas: vec![s, s.max(g * 2.0).min(s * 1.2)], ..Pluma::default() }, Pintura::Color(c));
                    }
                    EstiloBorde::Doble if b[k] >= 3.0 => {
                        let g = (b[k] / 3.0).redondo().max(1.0);
                        let (u, w) = if k % 2 == 0 { (Caj { h: g, ..v }, Caj { y: v.y + v.h - g, h: g, ..v }) } else { (Caj { w: g, ..v }, Caj { x: v.x + v.w - g, w: g, ..v }) };
                        self.rect(u, [0.0; 4], Pintura::Color(c));
                        self.rect(w, [0.0; 4], Pintura::Color(c));
                    }
                    _ => {
                        let vecinos = [(k + 1) % 4, (k + 3) % 4].iter().any(|j| b[*j] > 0.0);
                        if !vecinos {
                            self.rect(v, [0.0; 4], Pintura::Color(c));
                        } else {
                            let t = q(k);
                            let mut p = Camino::default();
                            p.mueve(t[0][0], t[0][1]);
                            t[1..].iter().for_each(|z| p.linea(z[0], z[1]));
                            p.cierra();
                            self.camino(&p, false, Pintura::Color(c));
                        }
                    }
                }
                continue;
            }
            // con esquinas redondas: el anillo, recortado a su lado
            let t = q(k);
            let (mx, my) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            let g = b[k].max(1.0);
            let mut p = Camino::default();
            // el lado llega hasta el centro para no comerse las curvas
            let hondo = rad.iter().fold(0.0f32, |a, v| a.max(*v)).max(g);
            let dir = |a: [f32; 2], c: [f32; 2]| {
                let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
                if dx == 0.0 && dy == 0.0 {
                    return [mx, my];
                }
                let l = hondo * 1.5 / dx.abs().max(dy.abs()).max(0.01);
                [a[0] + dx * l, a[1] + dy * l]
            };
            p.mueve(t[0][0], t[0][1]);
            p.linea(t[1][0], t[1][1]);
            let (u, w) = (dir(t[1], t[2]), dir(t[0], t[3]));
            p.linea(u[0], u[1]);
            p.linea(w[0], w[1]);
            p.cierra();
            self.recorta_c(&p, false);
            let mut a = Camino::default();
            a.redondo(r, rad);
            if ri.w > 0.0 && ri.h > 0.0 {
                dentro_redondo(&mut a, ri, rad, b);
            }
            self.camino(&a, true, Pintura::Color(c));
            self.suelta();
        }
    }
    fn contorno(&mut self, e: &Estilo, r: Caj) {
        if matches!(e.est_contorno, EstiloBorde::Nada | EstiloBorde::Oculto) || e.ancho_contorno <= 0.0 || e.visible != Visible::Si {
            return;
        }
        let g = e.ancho_contorno;
        let q = r.crece(e.sep_contorno + g / 2.0);
        let rad = radios(e, r.w, r.h).map(|v| if v > 0.0 { (v + e.sep_contorno + g / 2.0).max(0.0) } else { 0.0 });
        let mut c = Camino::default();
        c.redondo(q, rad);
        let ra = match e.est_contorno {
            EstiloBorde::Rayas => vec![g * 3.0, g * 2.0],
            EstiloBorde::Puntos => vec![g, g],
            _ => Vec::new(),
        };
        self.trazo(&c, &Pluma { ancho: g, rayas: ra, ..Pluma::default() }, Pintura::Color(e.col(e.col_contorno)));
    }
    /// Barras de desplazamiento, finas y por encima del contenido.
    fn barras_de(&mut self, i: Id, ei: Id, r: Caj, cw: f32, ch: f32, o: (Desborda, Desborda)) {
        let mueve = |d: Desborda| matches!(d, Desborda::Auto | Desborda::Mueve | Desborda::Encima);
        let doc = i == self.d.doc;
        let e = self.est(ei);
        let c = &self.d[i].caja;
        let q = if doc { r } else { r.mete(c.bor) };
        let (vy, vx) = (ch > q.h + 1.0 && (mueve(o.1) || doc && o.1 == Desborda::Visible), cw > q.w + 1.0 && (mueve(o.0) || doc && o.0 == Desborda::Visible));
        if !vy && !vx || &*e.ancho_barra == "none" || q.h < 20.0 || e.visible != Visible::Si {
            return;
        }
        let (mut g, mut tinta, mut fondo, mut rad) = (if &*e.ancho_barra == "thin" { 6.0 } else { 8.0 }, 0x8080_8080u32, 0u32, 4.0);
        if self.c.barras {
            if let Some(b) = self.c.calcula(self.d, ei, &e, Falso::Barra) {
                if b.display == Display::Nada || b.ancho == L::Px(0.0) {
                    return;
                }
                if let L::Px(w) = b.ancho {
                    g = w.min(16.0);
                }
                fondo = b.fondo;
            }
            if let Some(b) = self.c.calcula(self.d, ei, &e, Falso::BarraTirador) {
                if b.fondo >> 24 != 0 {
                    tinta = b.fondo;
                }
                rad = b.rad0.o0(Some(g));
            }
        }
        let (sx, sy) = (self.d[i].sx, self.d[i].sy);
        if vy {
            let t = (q.h * q.h / ch).max(24.0).min(q.h);
            let y = q.y + (q.h - t) * (sy / (ch - q.h)).clamp(0.0, 1.0);
            self.rect(Caj::n(q.x + q.w - g, q.y, g, q.h), [0.0; 4], Pintura::Color(fondo));
            self.rect(Caj::n(q.x + q.w - g + 1.0, y + 1.0, g - 2.0, t - 2.0), [rad.min((g - 2.0) / 2.0); 4], Pintura::Color(tinta));
        }
        if vx {
            let t = (q.w * q.w / cw).max(24.0).min(q.w);
            let x = q.x + (q.w - t) * (sx / (cw - q.w)).clamp(0.0, 1.0);
            self.rect(Caj::n(q.x, q.y + q.h - g, q.w, g), [0.0; 4], Pintura::Color(fondo));
            self.rect(Caj::n(x + 1.0, q.y + q.h - g + 1.0, t - 2.0, g - 2.0), [rad.min((g - 2.0) / 2.0); 4], Pintura::Color(tinta));
        }
    }

    // ---- imágenes, lienzos y campos ----
    fn reemplazada(&mut self, i: Id) {
        let e = self.est(i);
        if e.visible != Visible::Si {
            return;
        }
        let n = &self.d[i];
        let c = &n.caja;
        let r = Caj::n(c.ax, c.ay, c.w, c.h).mete(c.bor).mete(c.rel);
        let (tag, mapa) = (n.tag, n.mapa);
        let rad = menos(menos(radios(&e, c.w, c.h), c.bor), c.rel);
        match tag {
            IMG | VIDEO | CANVAS | IFRAME => {
                let x = self.mapas.get(mapa as usize).filter(|_| mapa != 0);
                let Some((w, h)) = x.filter(|x| x.hay).map(|x| (x.w, x.h)) else {
                    if tag == IMG && let Some(t) = self.d.attr(i, ALT).cloned() && !t.is_empty() {
                        let ca = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
                        let a = self.fu.medidas(&ca, e.tam).0;
                        self.texto(&ca, &t, r.x, r.y + a, e.tam, 0.0, r.w, Pintura::Color(e.color));
                    }
                    if tag == VIDEO {
                        self.rect(r, rad, Pintura::Color(NEGRO));
                    } else if tag == IFRAME {
                        self.campo(i, &e, r);
                    }
                    return;
                };
                if w <= 0.0 || h <= 0.0 {
                    return;
                }
                let aj = match e.ajuste {
                    Ajuste::Llena => (r.w, r.h),
                    a => {
                        let (cabe, cubre) = ((r.w / w).min(r.h / h), (r.w / w).max(r.h / h));
                        let k = match a {
                            Ajuste::Cabe => cabe,
                            Ajuste::Cubre => cubre,
                            Ajuste::Nada => 1.0,
                            _ => cabe.min(1.0),
                        };
                        (w * k, h * k)
                    }
                };
                let d = Caj::n(r.x + sitio_fondo(&e.pos_objeto.0, r.w, aj.0), r.y + sitio_fondo(&e.pos_objeto.1, r.h, aj.1), aj.0, aj.1);
                let sale = d.w > r.w + 0.5 || d.h > r.h + 0.5 || rad.iter().any(|v| *v > 0.0);
                if sale {
                    self.recorta(r, rad);
                }
                let suave = !matches!(&*e.pixeles, "pixelated" | "crisp-edges");
                if matches!(tag, CANVAS | VIDEO | IFRAME) {
                    let q = self.m.caja(d).entera();
                    self.pon(Que::Mapa(mapa, Caj::n(0.0, 0.0, w, h), d, self.m, suave), q);
                } else if let Some(l) = self.lienzo_de(mapa, d.w, d.h) {
                    let s = Caj::n(0.0, 0.0, l.w as f32, l.h as f32);
                    self.imagen(l, s, d, suave);
                }
                if sale {
                    self.suelta();
                }
            }
            SVG => self.svg(i, r),
            _ => self.campo(i, &e, r),
        }
    }
}
/// Dónde cae algo de `t` puntos en un hueco de `w`: los tantos por ciento cuentan sobre lo que sobra.
fn sitio_fondo(l: &L, w: f32, t: f32) -> f32 { l.o0(Some(w - t)) }
fn pon_grad(h: &mut Huella, g: &Grad, m: &Af) { h.u(Que::Rect(Caj::default(), [0.0; 4], Pintura::Grad(Rc::new(g.clone()), *m), Modo::Encima).huella(&[])) }
impl Dom {
    /// Si la caja `i` cae entre `a` y `b` en el orden del documento.
    pub fn dentro_eleccion(&self, i: Id, a: Id, b: Id) -> bool {
        if i == a || i == b {
            return true;
        }
        self.va_antes(a, i) && self.va_antes(i, b)
    }
    /// Si `a` aparece antes que `b` en el documento.
    pub fn va_antes(&self, a: Id, b: Id) -> bool {
        let camino = |mut i: Id| {
            let mut v = Vec::new();
            while i != 0 {
                v.push(i);
                i = self[i].padre;
            }
            v.reverse();
            v
        };
        let (x, y) = (camino(a), camino(b));
        let k = x.iter().zip(&y).take_while(|(p, q)| p == q).count();
        match (x.get(k), y.get(k)) {
            (None, Some(_)) => true,
            (Some(_), None) | (None, None) => false,
            (Some(p), Some(q)) => {
                let mut j = self[*p].sig;
                while j != 0 {
                    if j == *q {
                        return true;
                    }
                    j = self[j].sig;
                }
                false
            }
        }
    }
    pub fn texto_junto(&self, i: Id) -> String { self.texto_de(i).split_whitespace().collect::<Vec<_>>().join(" ") }
}
