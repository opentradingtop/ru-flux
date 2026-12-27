//! El documento vivo: junta árbol, estilos, colocación y dibujo, y atiende ratón, teclado y tiempo.
use crate::anima::*;
use crate::arma::*;
use crate::base::*;
use crate::caja::*;
use crate::css::*;
use crate::dom::*;
use crate::estilo::*;
use crate::fuentes::*;
use crate::lista::*;
use crate::pinta::*;
use crate::props::*;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Un desplazamiento suave en marcha.
struct Corre {
    n: Id,
    de: (f32, f32),
    a: (f32, f32),
    t0: f64,
}
/// Una letra que pide la página con @font-face.
#[derive(Clone, Debug, PartialEq)]
pub struct PideLetra {
    pub nombre: String,
    pub peso: u16,
    pub cursiva: bool,
    pub src: Rc<str>,
}
pub struct Documento {
    pub d: Dom,
    pub c: Cascada,
    pub fu: Fuentes,
    pub mapas: Vec<Mapa>,
    pub mapas_libres: Vec<u32>,
    pub ctx_libres: Vec<u32>,
    pub g: Guardado,
    pub pin: Pincel,
    pub pin2: Pincel,
    pub ctxs: Vec<crate::lienzo::Ctx>,
    pub letras_ctx: BTreeMap<String, Rc<Estilo>>,
    pub dibujos: BTreeMap<(u32, u32, u32), Rc<Lienzo>>,
    /// Lienzos pintados desde el último cuadro.
    pub tocados: Vec<u32>,
    pub an: Anima,
    pub w: f32,
    pub h: f32,
    /// Cuántos puntos de la ventana mide uno de la página (el aumento).
    pub esc: f32,
    pub t: f64,
    /// Lo pintado.
    pub sal: Lienzo,
    pub l: Lista,
    pub vent: (Desborda, Desborda),
    vent_de: Id,
    pub oscuro: bool,
    pub impresa: bool,
    /// Algo ha cambiado y hay que mirar si se repinta.
    pub sucio: bool,
    pub todo: bool,
    /// Hay que volver a calcular el sitio de las cajas en la ventana.
    pub movido: bool,
    pub hojas_link: BTreeMap<Id, Rc<str>>,
    leidas: BTreeMap<Id, (u64, Rc<Hoja>)>,
    pub letras: Vec<PideLetra>,
    pedidas: Vec<PideLetra>,
    corre: Vec<Corre>,
    pub foco: Id,
    pub encima: Id,
    pub pulsado: Id,
    pub elec: Option<((Id, u32), (Id, u32))>,
    pub cursor: bool,
    pub flota: Option<crate::flota::Flota>,
    pub fondo_de: Id,
    /// La ventana (ancho, alto, aumento y desplazamiento) mientras se imprime.
    antes: Option<(f32, f32, f32, f32, f32)>,
}
/// Calcula de nuevas los estilos de un árbol entero.
pub fn estilos_de(d: &mut Dom, c: &mut Cascada, i: Id, pe: &Rc<Estilo>) {
    let e = Rc::new(c.calcula(d, i, pe, Falso::No).unwrap_or_default());
    d[i].estilo = Some(e.clone());
    let mut h = d[i].prim;
    while h != 0 {
        if d[h].tipo == Tipo::Elem {
            estilos_de(d, c, h, &e);
        }
        h = d[h].sig;
    }
}
/// Lo que sale de `content`, si no lleva cuentas.
fn contenido(d: &Dom, i: Id, v: &[Trozo], cuentas: &[(Rc<str>, i32, Id)]) -> String {
    let mut s = String::new();
    for t in v {
        match t {
            Trozo::Txt(x) => s.push_str(x),
            Trozo::Attr(n) => if let Some(a) = d.at.hay(n) && let Some(v) = d.attr(i, a) { s.push_str(v) },
            Trozo::Cuenta(n, t) => s.push_str(&cifra(cuentas.iter().rfind(|c| c.0 == *n).map_or(0, |c| c.1), *t)),
            Trozo::Cuentas(n, sep, t) => {
                let v: Vec<String> = cuentas.iter().filter(|c| c.0 == *n).map(|c| cifra(c.1, *t)).collect();
                s.push_str(&v.join(sep));
            }
            Trozo::Img(_) => {}
        }
    }
    s
}
impl Documento {
    pub fn nuevo(fu: Fuentes, w: f32, h: f32) -> Documento {
        let mut d = Dom::default();
        let c = Cascada::nueva(&mut d.at);
        Documento {
            d,
            c,
            fu,
            mapas: alloc::vec![Mapa::default()],
            mapas_libres: Vec::new(),
            ctx_libres: Vec::new(),
            g: Guardado::default(),
            pin: Pincel::default(),
            pin2: Pincel::default(),
            ctxs: Vec::new(),
            letras_ctx: BTreeMap::new(),
            dibujos: BTreeMap::new(),
            tocados: Vec::new(),
            an: Anima::default(),
            w,
            h,
            esc: 1.0,
            t: 0.0,
            sal: Lienzo::nuevo(Ent4::n(0, 0, w as i32, h as i32)),
            l: Lista::default(),
            vent: (Desborda::Visible, Desborda::Visible),
            vent_de: 0,
            oscuro: false,
            impresa: false,
            sucio: true,
            todo: true,
            movido: true,
            hojas_link: BTreeMap::new(),
            leidas: BTreeMap::new(),
            letras: Vec::new(),
            pedidas: Vec::new(),
            corre: Vec::new(),
            foco: 0,
            encima: 0,
            pulsado: 0,
            elec: None,
            cursor: true,
            flota: None,
            fondo_de: 0,
            antes: None,
        }
    }
    pub fn analiza(&mut self, s: &str) {
        let doc = self.d.doc;
        if !crate::html::con_doctype(s) {
            self.c.antigua(&mut self.d.at);
        }
        crate::html::analiza(&mut self.d, s, doc, false);
        self.d.hojas = true;
        self.sucio = true;
    }
    /// La ventana en puntos: lo que se pinta.
    fn pant(&self) -> Ent4 { Ent4::n(0, 0, (self.w * self.esc).redondo() as i32, (self.h * self.esc).redondo() as i32) }
    /// `w` y `h`, en puntos de la ventana; `esc`, el aumento.
    pub fn mide(&mut self, w: f32, h: f32, esc: f32) {
        let (w, h) = (w / esc, h / esc);
        if (w, h, esc) == (self.w, self.h, self.esc) {
            return;
        }
        (self.w, self.h, self.esc) = (w, h, esc);
        self.sal = Lienzo::nuevo(self.pant());
        self.todo = true;
        self.sucio = true;
        self.movido = true;
        let doc = self.d.doc;
        let r = self.d.raiz();
        self.d[doc].est |= MAQUETA;
        if r != 0 {
            // vh, vw y los % de la ventana cambian con ella
            self.d.sucia(r, ESTILO | MAQUETA);
        }
    }
    // ---- imprimir ----
    /// Coloca la página para una hoja de `w` por `h` (con `esc` puntos por cada uno suyo) y dice lo que mide de alto.
    /// Con `w` 0 vuelve a la ventana de antes.
    pub fn imprime(&mut self, w: f32, h: f32, esc: f32) -> f32 {
        let doc = self.d.doc;
        if w <= 0.0 {
            if let Some((w, h, esc, x, y)) = self.antes.take() {
                self.impresa = false;
                self.mide(w, h, esc);
                self.al_dia();
                (self.d[doc].sx, self.d[doc].sy) = (x, y);
                (self.movido, self.sucio, self.todo) = (true, true, true);
            }
            return 0.0;
        }
        if self.antes.is_none() {
            let p = self.pant();
            self.antes = Some((p.x1 as f32, p.y1 as f32, self.esc, self.d[doc].sx, self.d[doc].sy));
        }
        self.impresa = true;
        self.flota = None;
        self.mide(w * esc, h * esc, esc);
        (self.d[doc].sx, self.d[doc].sy) = (0.0, 0.0);
        self.al_dia();
        self.d[doc].caja.ch
    }
    /// Pinta la hoja que empieza a la altura `y`.
    pub fn hoja_en(&mut self, y: f32) {
        let doc = self.d.doc;
        self.d[doc].sy = y;
        (self.movido, self.sucio, self.todo) = (true, true, true);
        self.cuadro(self.t);
    }
    // ---- hojas de estilo ----
    fn hojas(&mut self) {
        self.d.hojas = false;
        let mut v = Vec::new();
        let mut j = self.d.doc;
        let doc = self.d.doc;
        while j != 0 {
            let t = self.d[j].tag;
            let link = t == LINK && self.d.attr(j, REL).is_some_and(|r| r.split_ascii_whitespace().any(|x| x.eq_ignore_ascii_case("stylesheet")));
            if self.d[j].tipo == Tipo::Elem && (t == STYLE || link) && !self.d.tiene(j, DISABLED) {
                let s: Rc<str> = if t == STYLE { self.d.texto_de(j).into() } else { self.hojas_link.get(&j).cloned().unwrap_or_else(|| "".into()) };
                let me = self.d.attr(j, MEDIA).cloned();
                let mut h = Huella::default();
                h.s(s.as_bytes());
                h.s(me.as_ref().map_or("", |m| m).as_bytes());
                let x = match self.leidas.get(&j) {
                    Some((k, x)) if *k == h.0 => x.clone(),
                    _ => {
                        let mut x = Hoja::default();
                        match &me {
                            Some(m) if !m.trim().is_empty() && &**m != "all" => x.lee(&mut self.d.at, &alloc::format!("@media {m} {{{s}\n}}")),
                            _ => x.lee(&mut self.d.at, &s),
                        }
                        let x = Rc::new(x);
                        self.leidas.insert(j, (h.0, x.clone()));
                        x
                    }
                };
                v.push(x);
            }
            j = self.d.sigue(j, doc);
        }
        for h in &v {
            for f in &h.fuentes {
                let p = PideLetra { nombre: f.nombre.clone(), peso: f.peso.0, cursiva: f.cursiva, src: match f.src.first() {
                    Some(s) => s.clone(),
                    None => continue,
                } };
                if !self.pedidas.contains(&p) {
                    self.pedidas.push(p.clone());
                    self.letras.push(p);
                }
            }
        }
        self.c.pon(v);
        let r = self.d.raiz();
        if r != 0 {
            self.d.sucia(r, ESTILO | MAQUETA);
        }
    }
    /// Al llegar una letra nueva cambia lo que mide todo.
    pub fn letras_nuevas(&mut self) {
        for n in self.d.n.iter_mut().filter(|n| n.tipo != Tipo::Libre) {
            n.est |= MAQUETA;
        }
        self.todo = true;
        self.sucio = true;
    }
    // ---- estilos ----
    pub fn estilos(&mut self) {
        if self.d.hojas {
            self.hojas();
        }
        if self.c.pon_medio(Medio { w: self.w, h: self.h, oscuro: self.oscuro, impresa: self.impresa }) {
            let r = self.d.raiz();
            if r != 0 {
                self.d.sucia(r, ESTILO | MAQUETA);
            }
        }
        let s = core::mem::take(&mut self.d.sueltos);
        if !s.is_empty() {
            if self.c.tiene {
                let r = self.d.raiz();
                if r != 0 {
                    self.d.sucia(r, ESTILO);
                }
            } else if self.c.posicion || self.c.hermanos {
                let mut s = s;
                s.sort_unstable();
                s.dedup();
                for p in s {
                    if !self.d.vale(p) {
                        continue;
                    }
                    if self.c.posicion && self.d[p].tipo == Tipo::Elem {
                        self.d[p].est |= ESTILO_YO;
                        self.d.sucia(p, ESTILO_DENTRO);
                    }
                    let mut h = self.d[p].prim;
                    while h != 0 {
                        if self.d[h].tipo == Tipo::Elem {
                            self.d.sucia(h, ESTILO);
                        }
                        h = self.d[h].sig;
                    }
                }
            }
        }
        let (doc, r) = (self.d.doc, self.d.raiz());
        if r == 0 {
            return;
        }
        if self.d[r].est & (ESTILO | ESTILO_YO | ESTILO_DENTRO) != 0 {
            let ini: Rc<Estilo> = Rc::default();
            self.repasa(r, &ini, false);
            let e = self.d[r].estilo.clone().unwrap_or_default();
            if e.tam != self.c.rem {
                // los rem cuentan con la letra de <html>
                self.c.rem = e.tam;
                self.c.olvida();
                self.repasa(r, &ini, true);
            }
            if self.c.contadores || self.d.cuentas {
                let mut v = Vec::new();
                self.cuenta(r, &mut v);
            }
        }
        self.d[doc].est &= !(ESTILO | ESTILO_DENTRO | ESTILO_YO);
    }
    fn repasa(&mut self, i: Id, pe: &Rc<Estilo>, forzado: bool) {
        let est = self.d[i].est;
        self.d[i].est &= !(ESTILO | ESTILO_YO | ESTILO_DENTRO);
        let todo = forzado || est & ESTILO != 0;
        let mut baja = todo;
        let nuevo = self.d[i].estilo.is_none();
        let mut era_nada = false;
        if todo || est & ESTILO_YO != 0 || nuevo {
            era_nada = self.d[i].estilo.as_ref().is_none_or(|e| e.display == Display::Nada);
            let mut e = self.c.calcula(&mut self.d, i, pe, Falso::No).unwrap_or_default();
            if self.d[i].tag == BODY || self.d[i].padre == self.d.doc {
                // lo que se desborda en <html> o en <body> es cosa de la ventana
                let raiz = self.d[i].padre == self.d.doc;
                if raiz {
                    self.vent = (e.desborda_x, e.desborda_y);
                    (e.desborda_x, e.desborda_y) = (Desborda::Visible, Desborda::Visible);
                } else if self.vent == (Desborda::Visible, Desborda::Visible) || self.vent_de == i {
                    self.vent = (e.desborda_x, e.desborda_y);
                    self.vent_de = i;
                    (e.desborda_x, e.desborda_y) = (Desborda::Visible, Desborda::Visible);
                }
            }
            let n = self.an.ajusta(&mut self.d, &mut self.c, i, e, pe, self.t);
            let a = self.d[i].estilo.clone();
            let her = a.as_ref().is_none_or(|a| !n.hereda_igual(a));
            let f = a.as_ref().is_some_and(|a| {
                let q = |d: Display| matches!(d, Display::Flex | Display::LineaFlex | Display::Grid | Display::LineaGrid);
                q(a.display) != q(n.display)
            });
            baja |= her || f || era_nada;
            if pon_estilo(&mut self.d, i, n) {
                self.sucio = true;
            }
            // pon_estilo marca a los hijos, pero aquí ya se va a pasar por ellos
        }
        let Some(e) = self.d[i].estilo.clone() else { return };
        if e.display == Display::Nada && !self.d[i].svg {
            return;
        }
        if todo || est & ESTILO_YO != 0 || baja {
            self.falsos(i, &e);
        }
        if baja || est & ESTILO_DENTRO != 0 {
            let mut h = self.d[i].prim;
            while h != 0 {
                if self.d[h].tipo == Tipo::Elem {
                    let q = &self.d[h];
                    if baja || q.est & (ESTILO | ESTILO_YO | ESTILO_DENTRO) != 0 || q.estilo.is_none() {
                        self.repasa(h, &e, baja);
                    }
                }
                h = self.d[h].sig;
            }
        }
        let _ = era_nada;
    }
    /// ::before y ::after.
    fn falsos(&mut self, i: Id, e: &Rc<Estilo>) {
        for (f, antes) in [(Falso::Antes, true), (Falso::Despues, false)] {
            let q = self.c.calcula(&mut self.d, i, e, f);
            let act = if antes { self.d[i].antes } else { self.d[i].despues };
            let q = q.filter(|q| q.display != Display::Nada && matches!(q.contenido, Contenido::De(_)));
            let Some(q) = q else {
                if act != 0 {
                    if antes { self.d[i].antes = 0 } else { self.d[i].despues = 0 }
                    self.an.olvida(act);
                    self.d.libera(act);
                    self.d.sucia(i, MAQUETA);
                }
                continue;
            };
            let Contenido::De(v) = q.contenido.clone() else { continue };
            let n = if act != 0 { act } else {
                let n = self.d.crea(Tipo::Falso);
                self.d[n].padre = i;
                if antes { self.d[i].antes = n } else { self.d[i].despues = n }
                self.d.sucia(i, MAQUETA);
                n
            };
            if v.iter().any(|t| matches!(t, Trozo::Cuenta(..) | Trozo::Cuentas(..))) {
                self.d.cuentas = true;
            } else {
                let s = contenido(&self.d, i, &v, &[]);
                self.pon_falso(n, &s);
            }
            if let Some(Trozo::Img(u)) = v.first() {
                let h = self.d[n].prim;
                if h == 0 || self.d[h].tag != IMG {
                    let im = self.d.elem("img", false);
                    self.d.mete(n, im, 0);
                    let u = u.clone();
                    self.d[im].mapa = self.imagen_de(&u);
                    self.d[im].estilo = Some(Rc::new(Estilo { display: Display::LineaBloque, ..q.hijo() }));
                }
            }
            let q = self.an.ajusta(&mut self.d, &mut self.c, n, q, e, self.t);
            if pon_estilo(&mut self.d, n, q) {
                self.sucio = true;
            }
            self.d[n].est &= !(ESTILO | ESTILO_YO | ESTILO_DENTRO);
        }
    }
    fn pon_falso(&mut self, n: Id, s: &str) {
        let h = self.d[n].prim;
        if s.is_empty() {
            if h != 0 && self.d[h].tipo == Tipo::Texto {
                self.d.libera(h);
            }
        } else if h != 0 && self.d[h].tipo == Tipo::Texto {
            self.d.pon_texto(h, s);
        } else if h == 0 {
            let t = self.d.texto(s);
            self.d.mete(n, t, 0);
        }
    }
    /// Los contadores de CSS, en el orden del documento.
    fn cuenta(&mut self, i: Id, v: &mut Vec<(Rc<str>, i32, Id)>) {
        let Some(e) = self.d[i].estilo.clone() else { return };
        if e.display == Display::Nada {
            return;
        }
        let p = self.d[i].padre;
        let aplica = |e: &Estilo, v: &mut Vec<(Rc<str>, i32, Id)>, p: Id| {
            for (n, k) in &e.cont_reset.0 {
                v.retain(|c| !(c.0 == *n && c.2 == p));
                v.push((n.clone(), k.unwrap_or(0), p));
            }
            for (n, k) in &e.cont_mas.0 {
                match v.iter_mut().rfind(|c| c.0 == *n) {
                    Some(c) => c.1 += k.unwrap_or(1),
                    None => v.push((n.clone(), k.unwrap_or(1), p)),
                }
            }
        };
        aplica(&e, v, p);
        let falso = |s: &mut Self, f: Id, v: &mut Vec<(Rc<str>, i32, Id)>| {
            if f != 0 && let Some(e) = s.d[f].estilo.clone() {
                aplica(&e, v, i);
                if let Contenido::De(t) = &e.contenido && t.iter().any(|t| matches!(t, Trozo::Cuenta(..) | Trozo::Cuentas(..))) {
                    let s2 = contenido(&s.d, i, t, v);
                    s.pon_falso(f, &s2);
                }
            }
        };
        falso(self, self.d[i].antes, v);
        let mut h = self.d[i].prim;
        while h != 0 {
            if self.d[h].tipo == Tipo::Elem && !self.d[h].svg {
                self.cuenta(h, v);
            }
            h = self.d[h].sig;
        }
        falso(self, self.d[i].despues, v);
        v.retain(|c| c.2 != i);
    }
    // ---- colocación ----
    pub fn maqueta(&mut self) {
        let doc = self.d.doc;
        if self.d[doc].est & MAQUETA != 0 {
            let mapas = &self.mapas;
            let nat = |k: u32| mapas.get(k as usize).filter(|m| k != 0 && m.hay).map(|m| (m.w, m.h));
            Maq { d: &mut self.d, fu: &mut self.fu, mapas: &nat, vw: self.w, vh: self.h, abs: Vec::new(), flotes: Vec::new(), orig: (0.0, 0.0), baja_dentro: 0.0 }.todo();
            // lo que no se ha colocado (lo escondido) pierde lo que tuviera guardado
            for n in self.d.n.iter_mut().filter(|n| n.est & MAQUETA != 0) {
                n.est &= !MAQUETA;
                n.caja.olvida();
            }
            self.sucio = true;
            self.movido = true;
            self.limita(doc);
        }
        if self.movido {
            situa(&mut self.d, doc, self.w, self.h);
            self.movido = false;
        }
    }
    /// Pone al día estilos y colocación (lo pide JavaScript al medir algo).
    pub fn al_dia(&mut self) {
        self.estilos();
        self.maqueta();
    }
    // ---- desplazamiento ----
    /// Hasta dónde se puede desplazar algo.
    pub fn tope(&self, i: Id) -> (f32, f32) {
        let c = &self.d[i].caja;
        if i == self.d.doc {
            return ((c.cw - self.w).max(0.0), (c.ch - self.h).max(0.0));
        }
        ((c.cw - (c.w - c.bor[1] - c.bor[3])).max(0.0), (c.ch - (c.h - c.bor[0] - c.bor[2])).max(0.0))
    }
    fn limita(&mut self, i: Id) {
        let _ = i;
        for k in 0..self.d.n.len() as u32 {
            if self.d[k].tipo != Tipo::Libre && (self.d[k].sx != 0.0 || self.d[k].sy != 0.0) {
                let (mx, my) = self.tope(k);
                let n = &mut self.d[k];
                (n.sx, n.sy) = (n.sx.clamp(0.0, mx), n.sy.clamp(0.0, my));
            }
        }
    }
    /// Lleva el desplazamiento de `i` a (x, y).
    pub fn desplaza(&mut self, i: Id, x: f32, y: f32, suave: bool) -> bool {
        let (mx, my) = self.tope(i);
        let (x, y) = (x.clamp(0.0, mx).redondo(), y.clamp(0.0, my).redondo());
        self.corre.retain(|c| c.n != i);
        let n = &mut self.d[i];
        if (n.sx, n.sy) == (x, y) {
            return false;
        }
        if suave {
            self.corre.push(Corre { n: i, de: (n.sx, n.sy), a: (x, y), t0: self.t });
        } else {
            (n.sx, n.sy) = (x, y);
            self.d.movidos.push(i);
            self.movido = true;
        }
        self.sucio = true;
        true
    }
    /// La rueda: mueve lo primero que pueda moverse desde `i` hacia arriba.
    pub fn rueda(&mut self, i: Id, dx: f32, dy: f32) -> bool {
        let mut p = i;
        let doc = self.d.doc;
        while p != 0 {
            let e = estilo_de(&self.d, p);
            let (px, py) = if p == doc {
                let o = |d: Desborda| !matches!(d, Desborda::Oculto | Desborda::Corta);
                (o(self.vent.0), o(self.vent.1))
            } else if self.d[p].tipo == Tipo::Elem {
                (e.mueve_x(), e.mueve_y())
            } else {
                (false, false)
            };
            if px || py {
                let (mx, my) = self.tope(p);
                let (sx, sy) = self.destino_de(p);
                let (x, y) = (if px { (sx + dx).clamp(0.0, mx) } else { sx }, if py { (sy + dy).clamp(0.0, my) } else { sy });
                if (x, y) != (sx, sy) {
                    return self.desplaza(p, x, y, false);
                }
            }
            p = if p == doc { 0 } else if e.posicion == Posicion::Fija { 0 } else { self.d[p].padre };
        }
        false
    }
    fn destino_de(&self, i: Id) -> (f32, f32) { self.corre.iter().find(|c| c.n == i).map_or((self.d[i].sx, self.d[i].sy), |c| c.a) }
    /// Desplaza lo que haga falta para que se vea `i`. `donde`: 0 arriba, 1 centro, 2 abajo, 3 lo justo.
    pub fn enseña(&mut self, i: Id, donde: u8, suave: bool) {
        self.al_dia();
        let doc = self.d.doc;
        let mut r = self.rect(i);
        let mut p = self.d[i].padre;
        while p != 0 {
            let e = estilo_de(&self.d, p);
            if p == doc || self.d[p].tipo == Tipo::Elem && e.oculto() {
                let v = if p == doc { Caj::n(0.0, 0.0, self.w, self.h) } else {
                    let c = &self.d[p].caja;
                    Caj::n(c.ax, c.ay, c.w, c.h).mete(c.bor)
                };
                let (sx, sy) = (self.d[p].sx, self.d[p].sy);
                let eje = |a: f32, t: f32, v0: f32, v: f32, modo: u8| match modo {
                    0 => a - v0,
                    1 => a - v0 - (v - t) / 2.0,
                    2 => a + t - v0 - v,
                    _ => if a < v0 { a - v0 } else if a + t > v0 + v { (a + t - v0 - v).min(a - v0) } else { 0.0 },
                };
                let y = sy + eje(r.y, r.h, v.y, v.h, donde);
                let x = sx + eje(r.x, r.w, v.x, v.w, 3);
                let (mx, my) = self.tope(p);
                let (x, y) = (x.clamp(0.0, mx), y.clamp(0.0, my));
                r.x -= x - sx;
                r.y -= y - sy;
                self.desplaza(p, x, y, suave || e.suave);
            }
            p = if p == doc { 0 } else { self.d[p].padre };
        }
    }
    /// La caja de un elemento en la ventana, con giros y todo.
    pub fn rect(&self, i: Id) -> Caj {
        let d = &self.d;
        if !d.vale(i) || i == 0 {
            return Caj::default();
        }
        if d[i].svg && d[i].tag != SVG || d[i].svg && d[d[i].padre].svg {
            return crate::svg::rect(d, i);
        }
        let c = &d[i].caja;
        if !c.hay || d[i].estilo.as_ref().is_none_or(|e| e.display == Display::Nada) {
            return Caj::default();
        }
        // si algo de arriba está escondido, no ocupa nada
        let mut p = d[i].padre;
        while p != 0 {
            if d[p].tipo == Tipo::Elem && d[p].estilo.as_ref().is_none_or(|e| e.display == Display::Nada) {
                return Caj::default();
            }
            p = d[p].padre;
        }
        self.matriz_de(i).caja(Caj::n(c.ax, c.ay, c.w, c.h))
    }
    /// Los giros y escalas que llevan de la colocación a la pantalla.
    pub fn matriz_de(&self, i: Id) -> Af {
        let mut m = Af::ID;
        let mut p = i;
        while p != 0 {
            if let Some(e) = &self.d[p].estilo && e.con_tf() && !(e.display == Display::Linea) {
                let c = &self.d[p].caja;
                let (ox, oy) = (c.ax + e.origen_t.0.o0(Some(c.w)), c.ay + e.origen_t.1.o0(Some(c.h)));
                let t = e.traslada.matriz(c.w, c.h).por(&e.rota.matriz(c.w, c.h)).por(&e.escalado.matriz(c.w, c.h)).por(&e.transforma.matriz(c.w, c.h));
                m = Af::mueve(ox, oy).por(&t).por(&Af::mueve(-ox, -oy)).por(&m);
            }
            p = self.d[p].padre;
        }
        m
    }
    // ---- cuadro ----
    /// ¿Hay algo en marcha que pida otro cuadro?
    pub fn vivo(&self) -> bool { !self.tocados.is_empty() || self.sucio || self.todo || !self.corre.is_empty() || self.an.vivo(&self.d) }
    /// Pone todo al día en el momento `t` (segundos) y repinta lo que haya cambiado. Devuelve los trozos.
    pub fn cuadro(&mut self, t: f64) -> Vec<Ent4> {
        self.t = t;
        if self.an.hay() && self.an.paso(&mut self.d, t) {
            self.sucio = true;
        }
        for c in core::mem::take(&mut self.corre) {
            if !self.d.vale(c.n) {
                continue;
            }
            let k = ((t - c.t0) / 0.32).clamp(0.0, 1.0) as f32;
            let q = 1.0 - (1.0 - k) * (1.0 - k) * (1.0 - k);
            let n = &mut self.d[c.n];
            n.sx = (c.de.0 + (c.a.0 - c.de.0) * q).redondo();
            n.sy = (c.de.1 + (c.a.1 - c.de.1) * q).redondo();
            self.d.movidos.push(c.n);
            self.sucio = true;
            self.movido = true;
            if k < 1.0 {
                self.corre.push(c);
            }
        }
        if !self.sucio && !self.todo && self.d[self.d.doc].est & (ESTILO_DENTRO | ESTILO | MAQUETA) == 0 && !self.d.hojas && self.d.sueltos.is_empty() {
            return self.solo_lienzos();
        }
        self.tocados.clear();
        self.al_dia();
        self.sucio = false;
        let elec = self.eleccion();
        let (vw, vh, pant) = (self.w, self.h, self.pant());
        let mut a = Arma::nueva(&mut self.d, &mut self.c, &mut self.fu, &mut self.mapas, &mut self.g, vw, vh);
        a.elec = elec;
        a.cursor = self.cursor;
        a.vent = self.vent;
        a.impresa = self.impresa;
        a.aumenta(self.esc, pant);
        a.pagina();
        if let Some(f) = &self.flota {
            a.flotante(f);
        }
        self.fondo_de = a.fondo_de;
        let l = core::mem::take(&mut a.l);
        let v = if self.todo { alloc::vec![pant] } else { l.agranda(l.danos(&self.l), pant) };
        self.todo = false;
        self.l = l;
        self.repinta(&v);
        v
    }
    /// Lo único que ha cambiado son dibujos de <canvas>: basta repintar dónde están.
    fn solo_lienzos(&mut self) -> Vec<Ent4> {
        let t = core::mem::take(&mut self.tocados);
        if t.is_empty() {
            return Vec::new();
        }
        let v = self.l.cambia_mapas(&t, &self.mapas);
        let v = self.l.agranda(v, self.pant());
        self.repinta(&v);
        v
    }
    fn repinta(&mut self, v: &[Ent4]) {
        for e in v {
            self.pin.empieza(core::mem::take(&mut self.sal), *e);
            let papel = if self.oscuro_de_verdad() { 0xff12_1212 } else { 0xffff_ffff };
            self.pin.rect(Caj::n(e.x0 as f32, e.y0 as f32, (e.x1 - e.x0) as f32, (e.y1 - e.y0) as f32), &Pintura::Color(papel));
            self.l.pinta(&mut self.pin, &mut self.fu, &self.mapas, *e);
            self.sal = self.pin.acaba();
        }
    }
    /// La página pide fondo oscuro (`color-scheme: dark`).
    fn oscuro_de_verdad(&self) -> bool {
        let r = self.d.raiz();
        r != 0 && self.d[r].estilo.as_ref().is_some_and(|e| { let s = &*e.esquema; s.contains("dark") && (self.oscuro || !s.contains("light")) })
    }
    // ---- imágenes ----
    pub fn imagen_de(&mut self, u: &Rc<str>) -> u32 {
        if let Some(m) = self.g.urls.get(u) {
            return *m;
        }
        self.mapas.push(Mapa::default());
        let m = self.mapas.len() as u32 - 1;
        self.g.urls.insert(u.clone(), m);
        self.g.pide.push((m, u.clone()));
        m
    }
    /// Llega una imagen ya descifrada.
    pub fn pon_imagen(&mut self, m: u32, w: i32, h: i32, px: Vec<u32>) {
        let Some(x) = self.mapas.get_mut(m as usize) else { return };
        (x.w, x.h, x.hay, x.svg) = (w as f32, h as f32, w > 0 && h > 0, None);
        x.falla = !x.hay;
        x.ver += 1;
        x.l = Rc::new(Lienzo { w, h, ox: 0, oy: 0, px });
        self.llego(m);
    }
    pub fn pon_dibujo(&mut self, m: u32, s: &str) {
        let (w, h) = crate::svg::medidas(s);
        let Some(x) = self.mapas.get_mut(m as usize) else { return };
        (x.w, x.h, x.hay, x.svg) = (w, h, true, Some(s.into()));
        x.ver += 1;
        self.llego(m);
    }
    fn llego(&mut self, m: u32) {
        for i in 1..self.d.n.len() as u32 {
            if self.d[i].mapa == m && self.d[i].tipo == Tipo::Elem {
                self.d.sucia(i, MAQUETA);
            }
        }
        self.sucio = true;
    }
    /// Un lienzo nuevo para un <canvas>.
    pub fn lienzo_nuevo(&mut self, w: i32, h: i32) -> u32 {
        let (w, h) = (w.clamp(0, 8192), h.clamp(0, 8192));
        let m = Mapa { l: Rc::new(Lienzo::nuevo(Ent4::n(0, 0, w, h))), w: w as f32, h: h as f32, hay: true, ver: 1, ..Mapa::default() };
        match self.mapas_libres.pop() {
            Some(k) => {
                self.mapas[k as usize] = m;
                k
            }
            None => {
                self.mapas.push(m);
                self.mapas.len() as u32 - 1
            }
        }
    }
    /// Un lienzo que ya no usa nadie: su sitio y los de sus contextos quedan para otros.
    pub fn suelta_mapa(&mut self, m: u32) {
        if m == 0 || m as usize >= self.mapas.len() || self.mapas_libres.contains(&m) {
            return;
        }
        self.mapas[m as usize] = Mapa::default();
        self.mapas_libres.push(m);
        for k in 0..self.ctxs.len() {
            if self.ctxs[k].mapa == m {
                self.ctxs[k].vacia();
                self.ctx_libres.push(k as u32);
            }
        }
    }
    // ---- ratón ----
    /// El elemento que hay bajo un punto de la ventana.
    pub fn en(&self, x: f32, y: f32) -> Id { self.l.en(x * self.esc, y * self.esc) }
    fn marca(&mut self, i: Id, e: u32, pon: bool) {
        let mut p = i;
        while p != 0 {
            if self.d[p].tipo == Tipo::Elem {
                if pon { self.d[p].est |= e } else { self.d[p].est &= !e }
            }
            p = self.d[p].padre;
        }
    }
    fn avisa(&mut self, a: Id, b: Id, e: u32) {
        // solo los que cambian de verdad: los que están en una cadena y no en la otra
        let cadena = |d: &Dom, mut i: Id| {
            let mut v = Vec::new();
            while i != 0 {
                v.push(i);
                i = d[i].padre;
            }
            v
        };
        let (x, y) = (if self.d.vale(a) { cadena(&self.d, a) } else { Vec::new() }, cadena(&self.d, b));
        for i in x.iter().filter(|i| !y.contains(i)).chain(y.iter().filter(|i| !x.contains(i))) {
            self.c.estado(&mut self.d, *i, e);
        }
        self.sucio = true;
    }
    pub fn pon_encima(&mut self, i: Id) {
        let a = self.encima;
        if a == i {
            return;
        }
        if self.d.vale(a) {
            self.marca(a, ENCIMA, false);
        }
        self.marca(i, ENCIMA, true);
        self.encima = i;
        self.avisa(a, i, ENCIMA);
    }
    pub fn pon_pulsado(&mut self, i: Id) {
        let a = self.pulsado;
        if a == i {
            return;
        }
        if self.d.vale(a) {
            self.marca(a, PULSADO, false);
        }
        self.marca(i, PULSADO, true);
        self.pulsado = i;
        self.avisa(a, i, PULSADO);
    }
    pub fn pon_foco(&mut self, i: Id, tecla: bool) {
        let a = self.foco;
        if a == i {
            return;
        }
        if self.d.vale(a) && a != 0 {
            self.d[a].est &= !(FOCO | FOCO_TECLA);
            self.marca(a, FOCO_DENTRO, false);
            self.c.estado(&mut self.d, a, FOCO | FOCO_TECLA);
        }
        self.foco = i;
        if i != 0 {
            let t = tecla || self.d.se_escribe(i);
            self.d[i].est |= FOCO | if t { FOCO_TECLA } else { 0 };
            self.marca(i, FOCO_DENTRO, true);
            self.c.estado(&mut self.d, i, FOCO | FOCO_TECLA);
            if self.d.se_escribe(i) {
                self.d.campo(i);
            }
        }
        self.avisa(a, i, FOCO_DENTRO);
    }
    /// Marca o desmarca una casilla; en los botones de radio, quita a los demás de su grupo.
    pub fn pon_marcado(&mut self, i: Id, si: bool) {
        let radio = self.d.attr(i, TYPE).is_some_and(|t| t.eq_ignore_ascii_case("radio"));
        if radio && si && let Some(n) = self.d.attr(i, NAME).cloned() && !n.is_empty() {
            let f = self.d.arriba(i, FORM);
            let raiz = if f != 0 { f } else { self.d.doc };
            let mut j = raiz;
            while j != 0 {
                if j != i && self.d.es(j, INPUT) && self.d[j].est & MARCADO != 0 && self.d.attr(j, NAME) == Some(&n) && self.d.attr(j, TYPE).is_some_and(|t| t.eq_ignore_ascii_case("radio")) {
                    self.d[j].est &= !MARCADO;
                    self.c.estado(&mut self.d, j, MARCADO);
                }
                j = self.d.sigue(j, raiz);
            }
        }
        let e = self.d[i].est;
        self.d[i].est = (if si { e | MARCADO } else { e & !MARCADO }) & !DUDA | TOCADO;
        self.c.estado(&mut self.d, i, MARCADO | DUDA);
        self.sucio = true;
    }
    pub fn cursor_en(&self, i: Id) -> Cursor {
        if i == 0 {
            return Cursor::Auto;
        }
        let e = estilo_de(&self.d, i);
        if e.cursor == Cursor::Auto && self.d.se_escribe(i) { Cursor::Texto } else { e.cursor }
    }
    // ---- elegir texto ----
    /// La letra más cercana a un punto: caja con líneas y sitio en su texto.
    pub fn letra_en(&mut self, x: f32, y: f32) -> Option<(Id, u32)> {
        let mut n = self.en(x, y);
        // la caja con texto más cercana dentro de lo señalado
        let mut mejor: Option<(f32, Id, usize)> = None;
        let mut vueltas = 0;
        while n != 0 && mejor.is_none() && vueltas < 6 {
            let mut j = n;
            while j != 0 {
                let c = &self.d[j].caja;
                if self.d[j].estilo.as_ref().is_some_and(|e| e.display == Display::Nada) {
                    j = self.d.salta(j, n);
                    continue;
                }
                for (k, l) in c.lineas.iter().enumerate() {
                    let y0 = c.ay - self.d[j].sy + l.y;
                    let dy = if y < y0 { y0 - y } else if y > y0 + l.h { y - y0 - l.h } else { 0.0 };
                    let dx = if x < c.ax { c.ax - x } else if x > c.ax + c.w { x - c.ax - c.w } else { 0.0 };
                    let q = dy * 3.0 + dx;
                    if l.f.iter().any(|f| f.k == 0 && f.fin > f.ini) && mejor.is_none_or(|m| q < m.0) {
                        mejor = Some((q, j, k));
                    }
                }
                j = self.d.sigue(j, n);
            }
            n = self.d[n].padre;
            vueltas += 1;
        }
        let (_, j, k) = mejor?;
        let l = self.d[j].caja.lineas[k].clone();
        let t = self.d[j].caja.texto.clone();
        let ox = self.d[j].caja.ax - self.d[j].sx;
        let mut r = None;
        for f in l.f.iter().filter(|f| f.k == 0) {
            if r.is_none() || x >= ox + f.x {
                let e = estilo_de(&self.d, self.d[f.n].padre);
                let c = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
                let mut q = ox + f.x;
                let mut p = f.ini as usize;
                for ch in t[f.ini as usize..f.fin as usize].chars() {
                    let mut b = [0u8; 4];
                    let w = self.fu.ancho(&c, ch.encode_utf8(&mut b), e.tam, e.sep_letra);
                    if q + w / 2.0 > x {
                        break;
                    }
                    q += w;
                    p += ch.len_utf8();
                }
                r = Some(p as u32);
            }
        }
        r.map(|p| (j, p))
    }
    fn eleccion(&self) -> Option<Eleccion> {
        let (a, b) = self.elec?;
        if a == b || !self.d.vale(a.0) || !self.d.vale(b.0) {
            return None;
        }
        let gira = if a.0 == b.0 { a.1 > b.1 } else { self.d.va_antes(b.0, a.0) };
        Some(if gira { Eleccion { a: b, b: a } } else { Eleccion { a, b } })
    }
    /// El texto elegido, con sus saltos de línea.
    pub fn elegido(&self) -> String {
        let Some(e) = self.eleccion() else { return String::new() };
        let mut s = String::new();
        let doc = self.d.doc;
        let mut j = e.a.0;
        while j != 0 {
            let c = &self.d[j].caja;
            if self.d[j].tipo != Tipo::Texto && c.hay && !c.lineas.is_empty() && estilo_de(&self.d, j).display != Display::Nada && self.d.dentro_eleccion(j, e.a.0, e.b.0) {
                let ini = if j == e.a.0 { e.a.1 } else { 0 };
                let fin = if j == e.b.0 { e.b.1 } else { c.texto.len() as u32 };
                if !s.is_empty() && !s.ends_with('\n') {
                    s.push('\n');
                }
                for (k, l) in c.lineas.iter().enumerate() {
                    let _ = k;
                    for f in l.f.iter().filter(|f| f.k == 0) {
                        let (a, b) = (f.ini.max(ini), f.fin.min(fin));
                        if a < b && let Some(t) = c.texto.get(a as usize..b as usize) {
                            s.push_str(t);
                        }
                    }
                    if !s.ends_with([' ', '\n']) && k + 1 < c.lineas.len() {
                        s.push(' ');
                    }
                }
            }
            if j == e.b.0 {
                break;
            }
            j = self.d.sigue(j, doc);
        }
        s.trim_end().to_string()
    }
    /// Elige la palabra que hay en un sitio.
    pub fn elige_palabra(&mut self, p: (Id, u32)) {
        let t = self.d[p.0].caja.texto.clone();
        let (a, b) = palabra(&t, p.1 as usize);
        self.elec = Some(((p.0, a as u32), (p.0, b as u32)));
        self.sucio = true;
    }
}
/// Principio y fin de la palabra que hay en `k`.
pub fn palabra(t: &str, k: usize) -> (usize, usize) {
    let l = |c: char| c.is_alphanumeric() || c == '_';
    let k = k.min(t.len());
    let mut a = k;
    for (i, c) in t[..k].char_indices().rev() {
        if !l(c) {
            break;
        }
        a = i;
    }
    let mut b = k;
    for c in t[k..].chars() {
        if !l(c) {
            break;
        }
        b += c.len_utf8();
    }
    if a == b && b < t.len() {
        b += t[b..].chars().next().map_or(0, |c| c.len_utf8());
    }
    (a, b)
}
