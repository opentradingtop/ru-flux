//! Campos de formulario: cómo se ven y cómo se escribe en ellos.
use crate::arma::*;
use crate::base::*;
use crate::caja::*;
use crate::camino::*;
use crate::css::Falso;
use crate::dom::*;
use crate::fuentes::*;
use crate::pinta::*;
use crate::props::*;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub const ACENTO: Color = 0xff3b_82f6;
impl Dom {
    pub fn tipo_campo(&self, i: Id) -> &str {
        match self[i].tag {
            INPUT => self.attr(i, TYPE).map_or("text", |t| t),
            TEXTAREA => "textarea",
            SELECT => "select",
            _ => "",
        }
    }
    /// Campos en los que se escribe.
    pub fn se_escribe(&self, i: Id) -> bool {
        match self[i].tag {
            TEXTAREA => true,
            INPUT => !matches!(&*self.tipo_campo(i).to_ascii_lowercase(), "checkbox" | "radio" | "range" | "color" | "file" | "button" | "submit" | "reset" | "image" | "hidden"),
            _ => false,
        }
    }
    /// Los que se pintan por su cuenta en vez de con sus hijos.
    pub fn reemplaza(&self, i: Id, e: &Estilo) -> bool {
        let n = &self[i];
        if n.tipo != Tipo::Elem {
            return false;
        }
        if n.tag == SVG {
            return true;
        }
        if n.tag == INPUT && e.apariencia == Apariencia::Nada && matches!(self.attr(i, TYPE).map(|t| &**t), Some("checkbox" | "radio")) {
            return false;
        }
        !n.svg && matches!(n.tag, IMG | CANVAS | VIDEO | AUDIO | IFRAME | INPUT | SELECT | TEXTAREA | PROGRESS | METER | EMBED | OBJECT)
    }
    /// El campo de `i`, con su valor de ahora.
    pub fn campo(&mut self, i: Id) -> &mut Campo {
        if self[i].campo.is_none() {
            let v = self.valor(i);
            let n = v.len();
            self[i].campo = Some(alloc::boxed::Box::new(Campo { valor: v, cursor: n, ancla: n, ..Campo::default() }));
        } else if self[i].est & TOCADO == 0 {
            let v = self.valor(i);
            if let Some(c) = &mut self[i].campo && c.valor != v {
                (c.cursor, c.ancla) = (v.len(), v.len());
                c.valor = v;
            }
        }
        self[i].campo.as_mut().unwrap()
    }
    /// Cambia el valor (desde JavaScript o al elegir).
    pub fn pon_valor(&mut self, i: Id, v: &str) {
        if self[i].tag == SELECT {
            let ops = self.opciones(i);
            let q = ops.iter().copied().find(|o| self.valor(*o) == v).unwrap_or(0);
            return self.elige(i, q);
        }
        let v: String = if self[i].tag == INPUT { v.replace(['\n', '\r'], "") } else { v.into() };
        let v = match self.tipo_campo(i) {
            "range" => {
                let (a, b, p) = self.escala(i);
                ajusta_paso(numero(v.trim().as_bytes()).map_or((a + b) / 2.0, |x| x.0), a, b, p)
            }
            "number" if !v.is_empty() && numero(v.trim().as_bytes()).is_none() => String::new(),
            _ => v,
        };
        let igual = self.valor(i) == v;
        let c = self.campo(i);
        if !igual {
            (c.cursor, c.ancla, c.desp) = (v.len(), v.len(), 0.0);
        }
        c.valor = v;
        self[i].est |= TOCADO;
        if !igual && self[i].tag == TEXTAREA {
            self.sucia(i, MAQUETA);
        }
    }
    pub fn elige(&mut self, s: Id, o: Id) {
        for x in self.opciones(s) {
            self[x].est &= !ELEGIDO;
        }
        if o != 0 {
            self[o].est |= ELEGIDO;
        }
        self[s].est |= TOCADO;
    }
    /// De dónde a dónde va una barra, y de cuánto en cuánto.
    pub fn escala(&self, i: Id) -> (f32, f32, f32) {
        let a = self.num(i, MIN).unwrap_or(0.0);
        let b = self.num(i, MAX).unwrap_or(100.0).max(a);
        let p = match self.attr(i, STEP).map(|s| &**s) {
            Some("any") => 0.0,
            _ => self.num(i, STEP).filter(|p| *p > 0.0).unwrap_or(1.0),
        };
        (a, b, p)
    }
}
/// Un valor puesto en su paso más cercano, escrito sin decimales de más.
pub fn ajusta_paso(v: f32, a: f32, b: f32, p: f32) -> String {
    let v = v.clamp(a, b) as f64;
    if p <= 0.0 {
        return corto(v, 6);
    }
    let (p, a, b) = (decimal(p), decimal(a), decimal(b));
    let k = (v - a) / p;
    let k = if k >= 0.0 { (k + 0.5) as i64 } else { (k - 0.5) as i64 } as f64;
    let mut q = a + k * p;
    if q > b + 1e-9 {
        q -= p;
    }
    let mut n = 0;
    let (mut x, mut y) = (p, a.abs());
    while n < 8 && ((x - (x + 1e-9) as i64 as f64).abs() > 1e-6 || (y - (y + 1e-9) as i64 as f64).abs() > 1e-6) {
        x *= 10.0;
        y *= 10.0;
        n += 1;
    }
    corto(q, n)
}
/// Un f32 escrito a mano (0.1, 0.05) pasado a f64 sin la basura del final.
fn decimal(v: f32) -> f64 { alloc::format!("{v}").parse().unwrap_or(v as f64) }
fn corto(v: f64, n: usize) -> String {
    let s = alloc::format!("{v:.n$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
/// Parte un texto en renglones que quepan en `w`.
pub fn parte_lineas(fu: &mut Fuentes, cara: &Rc<Cara>, s: &str, w: f32, tam: f32, sep: f32, parte: bool) -> Vec<(usize, usize)> {
    let mut r = Vec::new();
    let mut ini = 0;
    for l in s.split('\n') {
        let fin = ini + l.len();
        if !parte || l.is_empty() {
            r.push((ini, fin));
            ini = fin + 1;
            continue;
        }
        let mut a = ini;
        let (mut x, mut esp) = (0.0, None);
        let mut k = ini;
        for c in l.chars() {
            let mut b = [0u8; 4];
            let cw = fu.ancho(cara, c.encode_utf8(&mut b), tam, sep);
            if x + cw > w + 0.01 && k > a && c != ' ' {
                let q = match esp {
                    Some(e) if e > a => e,
                    _ => k,
                };
                r.push((a, q));
                a = q;
                x = fu.ancho(cara, &s[a..k], tam, sep);
                esp = None;
            }
            x += cw;
            k += c.len_utf8();
            if c == ' ' || c == '-' {
                esp = Some(k);
            }
        }
        r.push((a, fin));
        ini = fin + 1;
    }
    r
}
/// Lo que hace falta para colocar el texto de un campo.
pub struct Escrito {
    pub cara: Rc<Cara>,
    pub t: String,
    pub l: Vec<(usize, usize)>,
    pub lh: f32,
    pub sube: f32,
    pub caja: Caj,
    pub tam: f32,
    pub sep: f32,
    pub dx: f32,
}
pub fn alto_renglon(fu: &Fuentes, e: &Estilo, cara: &Cara) -> (f32, f32) {
    let (a, b, n) = fu.medidas(cara, e.tam);
    let lh = match e.alto_linea {
        Alto::Num(k) => k * e.tam,
        Alto::Px(v) => v,
        Alto::Normal => n,
    };
    (lh, (lh - a - b) / 2.0 + a)
}
pub fn escrito(d: &Dom, fu: &mut Fuentes, i: Id, e: &Estilo, r: Caj, valor: &str) -> Escrito {
    let tapa = d.tipo_campo(i) == "password";
    escrito_en(d, fu, i, e, r, valor, tapa)
}
fn escrito_en(d: &Dom, fu: &mut Fuentes, i: Id, e: &Estilo, r: Caj, valor: &str, tapa: bool) -> Escrito {
    let cara = fu.cara(&e.familia, e.peso.0, e.cursiva);
    let (lh, sube) = alto_renglon(fu, e, &cara);
    let area = d[i].tag == TEXTAREA;
    let t: String = if tapa { valor.chars().map(|_| '•').collect() } else { valor.into() };
    let parte = area && !d.attr(i, WRAP).is_some_and(|w| &**w == "off") && !matches!(e.blancos, Blancos::Pre | Blancos::Seguido);
    let l = if area { parte_lineas(fu, &cara, &t, r.w, e.tam, e.sep_letra, parte) } else { alloc::vec![(0, t.len())] };
    let sube = if area { sube } else { (r.h - lh) / 2.0 + sube };
    let mut dx = 0.0;
    if !area {
        let w = fu.ancho(&cara, &t, e.tam, e.sep_letra);
        dx = match e.alinea_t {
            AlineaTexto::Centro => ((r.w - w) / 2.0).max(0.0),
            AlineaTexto::Der | AlineaTexto::Fin => (r.w - w - 1.0).max(0.0),
            _ => 0.0,
        };
    }
    Escrito { cara, t, l, lh, sube, caja: r, tam: e.tam, sep: e.sep_letra, dx }
}
impl Escrito {
    /// Renglón y x de una letra.
    pub fn sitio(&self, fu: &mut Fuentes, k: usize) -> (usize, f32) {
        let n = self.l.iter().rposition(|l| l.0 <= k).unwrap_or(0);
        let (a, b) = self.l[n];
        (n, self.dx + fu.ancho(&self.cara, &self.t[a..k.min(b).max(a)], self.tam, self.sep))
    }
    /// Qué letra hay en un renglón a esa x.
    pub fn letra(&self, fu: &mut Fuentes, n: usize, x: f32) -> usize {
        let (a, b) = self.l[n.min(self.l.len() - 1)];
        let mut q = self.dx;
        let mut k = a;
        for c in self.t[a..b].chars() {
            let mut z = [0u8; 4];
            let w = fu.ancho(&self.cara, c.encode_utf8(&mut z), self.tam, self.sep);
            if q + w / 2.0 > x {
                break;
            }
            q += w;
            k += c.len_utf8();
        }
        k
    }
}
/// Con puntos en vez de letras (contraseñas) los sitios cambian de medida.
pub fn a_puntos(v: &str, k: usize) -> usize { v[..k].chars().count() * '•'.len_utf8() }
pub fn de_puntos(v: &str, k: usize) -> usize { v.char_indices().nth(k / '•'.len_utf8()).map_or(v.len(), |x| x.0) }

impl Arma<'_> {
    pub fn campo(&mut self, i: Id, e: &Rc<Estilo>, r: Caj) {
        let tag = self.d[i].tag;
        let tipo = self.d.tipo_campo(i).to_ascii_lowercase();
        let nativo = e.apariencia != Apariencia::Nada;
        let apagado = self.d.desactivado(i);
        let ac = if e.acento >> 24 != 0 { e.acento } else { ACENTO };
        let ac = if apagado { 0xffb0_b0b0 } else { ac };
        match (tag, &*tipo) {
            (INPUT, "checkbox" | "radio") => {
                let m = self.d[i].est;
                let (si, duda) = (m & MARCADO != 0, m & DUDA != 0);
                let radio = &*tipo == "radio";
                let l = r.w.min(r.h);
                let q = Caj::n(r.x + (r.w - l) / 2.0, r.y + (r.h - l) / 2.0, l, l);
                let rad = [if radio { l / 2.0 } else { l * 0.2 }; 4];
                if si || duda && !radio {
                    self.rect(q, rad, Pintura::Color(ac));
                    if radio {
                        let p = q.crece(-l * 0.3);
                        self.rect(q.crece(-(l * 0.12).max(1.0)), [l; 4], Pintura::Color(0xffff_ffff));
                        self.rect(p.crece(l * 0.06), [l; 4], Pintura::Color(ac));
                    } else if duda {
                        self.rect(Caj::n(q.x + l * 0.22, q.y + l * 0.42, l * 0.56, l * 0.16), [0.0; 4], Pintura::Color(0xffff_ffff));
                    } else {
                        let mut c = Camino::default();
                        c.mueve(q.x + l * 0.22, q.y + l * 0.52);
                        c.linea(q.x + l * 0.42, q.y + l * 0.72);
                        c.linea(q.x + l * 0.78, q.y + l * 0.3);
                        self.trazo(&c, &Pluma { ancho: l * 0.14, ..Pluma::default() }, Pintura::Color(0xffff_ffff));
                    }
                } else {
                    self.rect(q, rad, Pintura::Color(if apagado { 0xffc8_c8c8 } else { 0xff76_7676 }));
                    self.rect(q.crece(-1.0), rad.map(|v| (v - 1.0).max(0.0)), Pintura::Color(0xffff_ffff));
                }
            }
            (INPUT, "range") => self.barra(i, e, r, ac, nativo),
            (INPUT, "color") => {
                let v = self.d.valor(i);
                let c = hexa(v.trim_start_matches('#')).unwrap_or(NEGRO);
                self.rect(r.crece(-2.0), [2.0; 4], Pintura::Color(c | 0xff00_0000));
            }
            (INPUT, "button" | "submit" | "reset") => {
                let t = etiqueta_boton(self.d, i);
                let ca = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
                let w = self.fu.ancho(&ca, &t, e.tam, e.sep_letra);
                let (lh, sube) = alto_renglon(self.fu, e, &ca);
                self.texto(&ca, &t, r.x + (r.w - w) / 2.0, r.y + (r.h - lh) / 2.0 + sube, e.tam, e.sep_letra, w, Pintura::Color(e.color));
            }
            (INPUT, "file") => {
                let ca = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
                let b = crate::di(ELEGIR);
                let w = self.fu.ancho(&ca, b, e.tam, 0.0);
                let (lh, sube) = alto_renglon(self.fu, e, &ca);
                let q = Caj::n(r.x, r.y, w + 14.0, r.h);
                self.rect(q, [3.0; 4], Pintura::Color(0xff76_7676));
                self.rect(q.crece(-1.0), [2.0; 4], Pintura::Color(0xffef_efef));
                let y = r.y + (r.h - lh) / 2.0 + sube;
                self.texto(&ca, b, r.x + 7.0, y, e.tam, 0.0, w, Pintura::Color(NEGRO));
                let t = self.d[i].campo.as_ref().map_or(String::new(), |c| c.valor.clone());
                let t = if t.is_empty() { crate::di(NINGUNO).into() } else { t };
                let wt = self.fu.ancho(&ca, &t, e.tam, 0.0);
                self.texto(&ca, &t, q.x + q.w + 6.0, y, e.tam, 0.0, wt, Pintura::Color(e.color));
            }
            (INPUT, "image") => {}
            (SELECT, _) => self.lista_campo(i, e, r, nativo),
            (PROGRESS, _) => {
                let (v, m) = (self.d.num(i, VALUE), self.d.num(i, MAX).unwrap_or(1.0).max(0.0001));
                let f = self.c.calcula(self.d, i, e, Falso::ProgFondo);
                let b = self.c.calcula(self.d, i, e, Falso::ProgValor);
                let rad = |e: &Option<Estilo>| e.as_ref().map_or([r.h / 2.0; 4], |e| radios(e, r.w, r.h));
                let cf = f.as_ref().map_or(if nativo { 0xffe0_e0e0 } else { e.fondo }, |e| e.fondo);
                self.rect(r, rad(&f), Pintura::Color(cf));
                let q = Caj::n(r.x, r.y, r.w * (v.unwrap_or(0.3) / m).clamp(0.0, 1.0), r.h);
                match &b {
                    Some(b) => self.pinta_caja(b, q, [0.0; 4], [0.0; 4], radios(b, q.w, q.h)),
                    None => self.rect(q, [r.h / 2.0; 4], Pintura::Color(ac)),
                }
            }
            (METER, _) => {
                let (a, b) = (self.d.num(i, MIN).unwrap_or(0.0), self.d.num(i, MAX).unwrap_or(1.0));
                let v = self.d.num(i, VALUE).unwrap_or(0.0);
                self.rect(r, [r.h / 2.0; 4], Pintura::Color(0xffe0_e0e0));
                let malo = self.d.num(i, LOW).is_some_and(|l| v < l) || self.d.num(i, HIGH).is_some_and(|l| v > l);
                let k = ((v - a) / (b - a).max(0.0001)).clamp(0.0, 1.0);
                self.rect(Caj::n(r.x, r.y, r.w * k, r.h), [r.h / 2.0; 4], Pintura::Color(if malo { 0xffe0_a020 } else { 0xff30_a050 }));
            }
            (INPUT | TEXTAREA, _) => self.escritura(i, e, r, &tipo, nativo),
            (IFRAME | EMBED | OBJECT, _) => self.rect(r, [0.0; 4], Pintura::Color(0xffff_ffff)),
            (AUDIO, _) => {
                self.rect(r, [r.h / 2.0; 4], Pintura::Color(0xfff1_f3f4));
                let (cy, x) = (r.y + r.h / 2.0, r.x + r.h * 0.45);
                let mut c = Camino::default();
                c.mueve(x, cy - 6.0);
                c.linea(x + 10.0, cy);
                c.linea(x, cy + 6.0);
                c.cierra();
                self.camino(&c, false, Pintura::Color(0xff20_2020));
                self.rect(Caj::n(x + 24.0, cy - 2.0, (r.w - r.h - 40.0).max(0.0), 4.0), [2.0; 4], Pintura::Color(0xffc0_c0c0));
            }
            _ => {}
        }
    }
    fn barra(&mut self, i: Id, e: &Rc<Estilo>, r: Caj, ac: Color, nativo: bool) {
        let (a, b, _) = self.d.escala(i);
        let v = numero(self.d.valor(i).trim().as_bytes()).map_or((a + b) / 2.0, |x| x.0).clamp(a, b);
        let k = if b > a { (v - a) / (b - a) } else { 0.0 };
        let pul = self.c.calcula(self.d, i, e, Falso::Pulgar);
        let riel = self.c.calcula(self.d, i, e, Falso::Riel);
        let (pw, ph) = match &pul {
            Some(p) => (p.ancho.da(Some(r.w)).unwrap_or(16.0), p.alto.da(Some(r.h)).unwrap_or(16.0)),
            None => (16.0, 16.0),
        };
        let (pw, ph) = match &pul {
            Some(p) if !p.con_borde => {
                let b = p.bordes();
                (pw + b[1] + b[3], ph + b[0] + b[2])
            }
            _ => (pw, ph),
        };
        let vertical = r.h > r.w * 1.5 && self.d.attr(i, STYLE).is_some_and(|s| s.contains("vertical"));
        if vertical {
            let g = 6.0f32.min(r.w);
            let cx = r.x + r.w / 2.0;
            let y = r.y + (r.h - ph) * (1.0 - k) + ph / 2.0;
            self.rect(Caj::n(cx - g / 2.0, r.y, g, r.h), [g / 2.0; 4], Pintura::Color(0xffd0_d0d0));
            self.rect(Caj::n(cx - g / 2.0, y, g, r.y + r.h - y), [g / 2.0; 4], Pintura::Color(ac));
            self.rect(Caj::n(cx - pw / 2.0, y - ph / 2.0, pw, ph), [ph / 2.0; 4], Pintura::Color(ac));
            return;
        }
        let x = r.x + (r.w - pw) * k;
        let cy = r.y + r.h / 2.0;
        if let Some(q) = &riel {
            let h = q.alto.da(Some(r.h)).unwrap_or(r.h.min(6.0));
            let c = Caj::n(r.x, cy - h / 2.0, r.w, h);
            self.pinta_caja(q, c, q.bordes(), [0.0; 4], radios(q, c.w, c.h));
        } else if nativo {
            let g = 6.0f32.min(r.h);
            self.rect(Caj::n(r.x, cy - g / 2.0, r.w, g), [g / 2.0; 4], Pintura::Color(0xffd0_d0d0));
            self.rect(Caj::n(r.x, cy - g / 2.0, x + pw / 2.0 - r.x, g), [g / 2.0; 4], Pintura::Color(ac));
        }
        let q = Caj::n(x, cy - ph / 2.0, pw, ph);
        match &pul {
            Some(p) => {
                self.pinta_caja(p, q, p.bordes(), [0.0; 4], radios(p, q.w, q.h));
            }
            None => self.rect(q, [ph / 2.0; 4], Pintura::Color(ac)),
        }
        // el tirador puede salirse de la caja: que también se pueda coger
        self.toca(i, Caj::n(r.x, q.y.min(r.y), r.w, q.h.max(r.h)), [0.0; 4], None);
    }
    fn lista_campo(&mut self, i: Id, e: &Rc<Estilo>, r: Caj, nativo: bool) {
        let ca = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
        let (lh, sube) = alto_renglon(self.fu, e, &ca);
        if self.d.tiene(i, MULTIPLE) || self.d.num(i, SIZE).unwrap_or(1.0) > 1.0 {
            self.recorta(r, [0.0; 4]);
            let mut y = r.y - self.d[i].sy;
            for o in self.d.opciones(i) {
                let t = etiqueta_opcion(self.d, o);
                let si = self.d[o].est & ELEGIDO != 0 || self.d.elegida(i) == o;
                if si {
                    self.rect(Caj::n(r.x, y, r.w, lh + 2.0), [0.0; 4], Pintura::Color(ACENTO));
                }
                let w = self.fu.ancho(&ca, &t, e.tam, 0.0);
                self.texto(&ca, &t, r.x + 3.0, y + 1.0 + sube, e.tam, 0.0, w, Pintura::Color(if si { 0xffff_ffff } else { e.color }));
                y += lh + 2.0;
            }
            self.suelta();
            return;
        }
        let o = self.d.elegida(i);
        let t = if o != 0 { etiqueta_opcion(self.d, o) } else { String::new() };
        let w = self.fu.ancho(&ca, &t, e.tam, e.sep_letra);
        let hueco = if nativo { 18.0 } else { 0.0 };
        let q = Caj::n(r.x, r.y, (r.w - hueco).max(0.0), r.h);
        let sale = w > q.w + 0.5;
        if sale {
            self.recorta(q, [0.0; 4]);
        }
        let x = match e.alinea_t {
            AlineaTexto::Centro => q.x + ((q.w - w) / 2.0).max(0.0),
            AlineaTexto::Der | AlineaTexto::Fin => q.x + (q.w - w).max(0.0),
            _ => q.x,
        };
        self.texto(&ca, &t, x, r.y + (r.h - lh) / 2.0 + sube, e.tam, e.sep_letra, w, Pintura::Color(e.color));
        if sale {
            self.suelta();
        }
        if nativo {
            let (cx, cy) = (r.x + r.w - 9.0, r.y + r.h / 2.0);
            let mut c = Camino::default();
            c.mueve(cx - 4.0, cy - 2.0);
            c.linea(cx, cy + 2.5);
            c.linea(cx + 4.0, cy - 2.0);
            self.trazo(&c, &Pluma { ancho: 1.6, ..Pluma::default() }, Pintura::Color(e.color));
        }
    }
    fn escritura(&mut self, i: Id, e: &Rc<Estilo>, r: Caj, tipo: &str, nativo: bool) {
        let foco = self.d[i].est & FOCO != 0;
        let v = self.d.valor(i);
        let mut r = r;
        if nativo && matches!(tipo, "date" | "time" | "datetime-local" | "month" | "week") {
            // un dibujito de calendario o de reloj a la derecha
            let l = 12.0;
            let (x, y) = (r.x + r.w - l - 2.0, r.y + (r.h - l) / 2.0);
            let mut c = Camino::default();
            if tipo == "time" {
                c.elipse(x + l / 2.0, y + l / 2.0, l / 2.0, l / 2.0, 0.0, 0.0, 2.0 * PI, false);
                c.mueve(x + l / 2.0, y + 2.5);
                c.linea(x + l / 2.0, y + l / 2.0);
                c.linea(x + l * 0.75, y + l * 0.6);
            } else {
                c.redondo(Caj::n(x, y + 1.0, l, l - 1.0), [2.0; 4]);
                c.mueve(x, y + 4.5);
                c.linea(x + l, y + 4.5);
            }
            self.trazo(&c, &Pluma { ancho: 1.3, ..Pluma::default() }, Pintura::Color(e.color));
            r.w = (r.w - l - 6.0).max(0.0);
        }
        let ve = visto(&v, tipo);
        let w = escrito(self.d, self.fu, i, e, r, &ve);
        let area = self.d[i].tag == TEXTAREA;
        let c = &self.d[i].caja;
        let marco = Caj::n(c.ax, c.ay, c.w, c.h).mete(c.bor);
        self.recorta(if area { marco } else { Caj::n(r.x - 1.0, marco.y, r.w + 2.0, marco.h) }, [0.0; 4]);
        let (desp, sy) = (self.d[i].campo.as_ref().map_or(0.0, |c| if foco { c.desp } else { 0.0 }), self.d[i].sy);
        if v.is_empty() && let Some(p) = self.d.attr(i, PLACEHOLDER).cloned() {
            let (mut col, mut tam) = (con_alfa(e.color, 0.55), e.tam);
            if let Some(q) = self.c.calcula(self.d, i, e, Falso::Pista) {
                col = if q.color == e.color { con_alfa(q.color, q.opacidad * 0.55) } else { con_alfa(q.color, q.opacidad) };
                tam = q.tam;
            }
            let q = Estilo { tam, ..(**e).clone() };
            let z = escrito_en(self.d, self.fu, i, &q, r, &p, false);
            for (n, (a, b)) in z.l.iter().enumerate() {
                let t = &p[*a..*b];
                let wt = self.fu.ancho(&z.cara, t, tam, e.sep_letra);
                self.texto(&z.cara, t, r.x + z.dx, r.y + z.sube + n as f32 * z.lh, tam, e.sep_letra, wt, Pintura::Color(col));
            }
        }
        let pun = tipo == "password";
        let (cur, anc) = self.d[i].campo.as_ref().map_or((0, 0), |c| (c.cursor.min(v.len()), c.ancla.min(v.len())));
        let (cur, anc) = if pun { (a_puntos(&v, cur), a_puntos(&v, anc)) } else { (cur, anc) };
        let (ox, oy) = (r.x - desp, r.y - sy);
        let col = e.col(e.tinta_t);
        for (n, (a, b)) in w.l.iter().enumerate() {
            let y = oy + n as f32 * w.lh;
            if area && (y > marco.y + marco.h || y + w.lh < marco.y) {
                continue;
            }
            if foco && cur != anc && ve.len() == v.len() {
                let (p, q) = (cur.min(anc).max(*a), cur.max(anc).min(*b));
                if p < q || p == q && cur.min(anc) < *b && cur.max(anc) > *b {
                    let x0 = self.fu.ancho(&w.cara, &w.t[*a..p], e.tam, e.sep_letra);
                    let x1 = self.fu.ancho(&w.cara, &w.t[*a..q], e.tam, e.sep_letra);
                    let yy = if area { y } else { y + w.sube - self.fu.medidas(&w.cara, e.tam).0 };
                    self.rect(Caj::n(ox + w.dx + x0, yy, (x1 - x0).max(4.0), w.lh), [0.0; 4], Pintura::Color(0x663b_82f6));
                }
            }
            let t = &w.t[*a..*b];
            let wt = self.fu.ancho(&w.cara, t, e.tam, e.sep_letra);
            self.texto(&w.cara, t, ox + w.dx, y + w.sube, e.tam, e.sep_letra, wt, Pintura::Color(col));
        }
        if foco && self.cursor && !self.d.tiene(i, READONLY) && ve.len() == v.len() {
            let (n, x) = w.sitio(self.fu, cur);
            let (a, b, _) = self.fu.medidas(&w.cara, e.tam);
            let y = oy + n as f32 * w.lh + w.sube - a;
            self.rect(Caj::n((ox + x).redondo(), y.redondo(), 1.0, (a + b).redondo()), [0.0; 4], Pintura::Color(col | 0xff00_0000));
        }
        self.suelta();
    }
}
pub const ELEGIR: [&str; 3] = ["Elegir archivo", "Choose file", "Datei auswählen"];
pub const NINGUNO: [&str; 3] = ["Ningún archivo elegido", "No file chosen", "Keine Datei ausgewählt"];
/// Cómo se enseña un valor: las fechas, a la manera de cada idioma.
pub fn visto(v: &str, tipo: &str) -> String {
    let fecha = |f: &str| {
        let mut p = f.split('-');
        match (p.next(), p.next(), p.next()) {
            (Some(a), Some(m), Some(d)) => match crate::idioma() {
                1 => alloc::format!("{m}/{d}/{a}"),
                2 => alloc::format!("{d}.{m}.{a}"),
                _ => alloc::format!("{d}/{m}/{a}"),
            },
            _ => f.into(),
        }
    };
    match tipo {
        "date" => if v.is_empty() { crate::di(["dd/mm/aaaa", "mm/dd/yyyy", "tt.mm.jjjj"]).into() } else { fecha(v) },
        "datetime-local" => if v.is_empty() { crate::di(["dd/mm/aaaa, --:--", "mm/dd/yyyy, --:--", "tt.mm.jjjj, --:--"]).into() } else { v.split_once('T').map_or(v.into(), |(a, b)| alloc::format!("{}, {}", fecha(a), &b[..b.len().min(5)])) },
        "time" if v.is_empty() => "--:--".into(),
        "month" => if v.is_empty() { crate::di(["mm/aaaa", "mm/yyyy", "mm.jjjj"]).into() } else { v.split_once('-').map_or(v.into(), |(a, m)| alloc::format!("{m}{}{a}", crate::di(["/", "/", "."]))) },
        _ => v.into(),
    }
}
