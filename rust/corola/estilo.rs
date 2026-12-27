//! La cascada: qué reglas tocan a cada elemento y qué estilo le queda.
use crate::base::*;
pub use crate::props::Estilo;
use crate::css::*;
use crate::dom::*;
use crate::props::*;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

/// Pendiente solo él; los de dentro, si cambia algo que heredan.

/// Dónde aparece un estado (:hover, :checked...) en los selectores: qué más pide ese trozo y a quién alcanza.
struct Sensible {
    c: Vec<Cond>,
    e: u32,
    /// 0 a él mismo, 1 a los de dentro, 2 a los hermanos.
    alcance: u8,
}
#[derive(Default)]
pub struct Cascada {
    pub hojas: Vec<Rc<Hoja>>,
    medios: Vec<Vec<bool>>,
    por_id: BTreeMap<Atomo, Vec<(u16, u32)>>,
    por_clase: BTreeMap<Atomo, Vec<(u16, u32)>>,
    por_tag: BTreeMap<Atomo, Vec<(u16, u32)>>,
    todos: Vec<(u16, u32)>,
    sensibles: Vec<Sensible>,
    pub hermanos: bool,
    pub posicion: bool,
    pub tiene: bool,
    pub barras: bool,
    pub contadores: bool,
    pub medio: Medio,
    pub rem: f32,
    vars: BTreeMap<(usize, usize), (Rc<[Tok]>, Rc<Vars>, Rc<Vec<Decl>>)>,
    inicial: Option<Rc<Estilo>>,
}
const TAMS: &[(&str, f32)] = &[("xx-small", 9.0), ("x-small", 10.0), ("small", 13.0), ("medium", 16.0), ("large", 18.0), ("x-large", 24.0), ("xx-large", 32.0), ("xxx-large", 48.0)];

impl Cascada {
    pub fn nueva(at: &mut Atomos) -> Cascada {
        let mut c = Cascada { rem: 16.0, ..Cascada::default() };
        let mut h = Hoja::default();
        h.lee(at, include_str!("base.css"));
        c.hojas.push(Rc::new(h));
        c.inicial = Some(Rc::new(Estilo::default()));
        c.indexa();
        c
    }
    /// Página antigua, sin `<!doctype>`: los campos de texto cuentan el relleno y el borde dentro de su ancho.
    pub fn antigua(&mut self, at: &mut Atomos) {
        let mut h = Hoja::default();
        h.lee(at, concat!(include_str!("base.css"), "input,textarea{box-sizing:border-box}"));
        self.hojas[0] = Rc::new(h);
        self.indexa();
    }
    /// Cambia las hojas de la página (la primera es siempre la del sistema).
    pub fn pon(&mut self, h: Vec<Rc<Hoja>>) {
        self.hojas.truncate(1);
        self.hojas.extend(h);
        self.indexa();
    }
    /// Con otra ventana pueden cumplirse otros @media. Dice si algo cambió.
    pub fn pon_medio(&mut self, m: Medio) -> bool {
        self.medio = m;
        let v: Vec<Vec<bool>> = self.hojas.iter().map(|h| h.cumplen(&m)).collect();
        if v != self.medios {
            self.indexa();
            return true;
        }
        false
    }
    fn indexa(&mut self) {
        self.medios = self.hojas.iter().map(|h| h.cumplen(&self.medio)).collect();
        self.por_id.clear();
        self.por_clase.clear();
        self.por_tag.clear();
        self.todos.clear();
        self.sensibles.clear();
        self.vars.clear();
        (self.hermanos, self.posicion, self.tiene, self.barras, self.contadores) = (false, false, false, false, false);
        for (hi, h) in self.hojas.iter().enumerate() {
            for (ri, r) in h.reglas.iter().enumerate() {
                if r.medio != 0 && !self.medios[hi][r.medio as usize - 1] {
                    continue;
                }
                let k = (hi as u16, ri as u32);
                let c = &r.sel.c[0].1;
                let mejor = c.iter().find(|x| matches!(x, Cond::Id(_))).or_else(|| c.iter().find(|x| matches!(x, Cond::Clase(_)))).or_else(|| c.iter().find(|x| matches!(x, Cond::Tag(_))));
                match mejor {
                    Some(Cond::Id(a)) => self.por_id.entry(*a).or_default().push(k),
                    Some(Cond::Clase(a)) => self.por_clase.entry(*a).or_default().push(k),
                    Some(Cond::Tag(a)) => self.por_tag.entry(*a).or_default().push(k),
                    _ => self.todos.push(k),
                }
                if matches!(r.sel.falso, Falso::Barra | Falso::BarraTirador) {
                    self.barras = true;
                }
                if r.d.iter().any(|d| matches!(d.p, P::ContReset | P::ContMas)) {
                    self.contadores = true;
                }
                mira(&r.sel, 0, &mut self.sensibles, &mut self.hermanos, &mut self.posicion, &mut self.tiene);
            }
        }
    }
    /// A quién hay que repasar cuando a `i` le cambia el estado `e`.
    pub fn estado(&self, d: &mut Dom, i: Id, e: u32) {
        if d[i].tipo != Tipo::Elem {
            return;
        }
        if self.tiene {
            let r = d.raiz();
            d.sucia(r, ESTILO);
            return;
        }
        let (mut yo, mut dentro, mut her) = (false, false, false);
        for s in self.sensibles.iter().filter(|s| s.e & e != 0) {
            let q = Sel { c: alloc::vec![(None, s.c.clone())], esp: 0, falso: Falso::No };
            if d.cumple_base(i, &q) {
                match s.alcance {
                    0 => yo = true,
                    1 => dentro = true,
                    _ => her = true,
                }
            }
        }
        if her {
            let mut j = d.sig_elem(i);
            while j != 0 {
                d.sucia(j, ESTILO);
                j = d.sig_elem(j);
            }
        }
        if dentro {
            d.sucia(i, ESTILO);
        } else if yo {
            d[i].est |= ESTILO_YO;
            d.sucia(i, ESTILO_DENTRO);
        }
    }
    fn junta(&self, d: &Dom, i: Id, falso: Falso, r: &mut Vec<(u32, u32, u16, u32)>) {
        let n = &d[i];
        let mut mira = |v: &Vec<(u16, u32)>| for (h, k) in v {
            let g = &self.hojas[*h as usize].reglas[*k as usize];
            if g.sel.falso == falso && d.cumple_base(i, &g.sel) {
                r.push((if *h == 0 { 0 } else { 1 << 30 | g.sel.esp }, if *h == 0 { g.sel.esp << 8 } else { (*h as u32) << 20 } + g.orden, *h, *k));
            }
        };
        if n.id != 0 && let Some(v) = self.por_id.get(&n.id) {
            mira(v);
        }
        for c in &n.clases {
            if let Some(v) = self.por_clase.get(c) {
                mira(v);
            }
        }
        if let Some(v) = self.por_tag.get(&n.tag) {
            mira(v);
        }
        if n.svg && let Some(a) = d.at.hay(&d.at.txt(n.tag).to_ascii_lowercase()) && a != n.tag && let Some(v) = self.por_tag.get(&a) {
            mira(v);
        }
        mira(&self.todos);
        r.sort_unstable();
    }
    pub fn cx(&self, em: f32, lh: f32, color: Color) -> Cx { Cx { em, rem: self.rem, vw: self.medio.w, vh: self.medio.h, lh, color } }
    /// El estilo de `i` (o de su ::before, ::after...) dentro de un padre con estilo `p`.
    pub fn calcula(&mut self, d: &mut Dom, i: Id, p: &Rc<Estilo>, falso: Falso) -> Option<Estilo> {
        let mut v = Vec::new();
        self.junta(d, i, falso, &mut v);
        if falso != Falso::No && v.is_empty() {
            return None;
        }
        let bloques: Vec<(bool, Rc<Vec<Decl>>)> = v.iter().map(|(_, _, h, k)| (*h == 0, self.hojas[*h as usize].reglas[*k as usize].d.clone())).collect();
        let mut e = p.hijo();
        let atr = if falso == Falso::No { atributos(d, i) } else { Vec::new() };
        let linea: Vec<Rc<Vec<Decl>>> = if falso == Falso::No { d[i].linea.iter().map(|x| x.d.clone()).collect() } else { Vec::new() };
        // de menos a más fuerza
        let mut o: Vec<&Decl> = Vec::with_capacity(48);
        o.extend(bloques.iter().filter(|b| b.0).flat_map(|b| b.1.iter()));
        o.extend(atr.iter());
        o.extend(bloques.iter().filter(|b| !b.0).flat_map(|b| b.1.iter()).filter(|x| !x.imp));
        o.extend(linea.iter().flat_map(|l| l.iter()).filter(|x| !x.imp));
        o.extend(bloques.iter().filter(|b| !b.0).flat_map(|b| b.1.iter()).filter(|x| x.imp));
        o.extend(linea.iter().flat_map(|l| l.iter()).filter(|x| x.imp));
        self.aplica(d, &mut e, p, &o);
        self.arregla(d, i, &mut e, p, falso);
        Some(e)
    }
    fn arregla(&self, d: &Dom, i: Id, e: &mut Estilo, p: &Estilo, falso: Falso) {
        e.display = e.display.de_verdad();
        if falso == Falso::No && d[d[i].padre].tipo == Tipo::Doc || e.fuera() || e.flota != Flota::No || matches!(p.display, Display::Flex | Display::LineaFlex | Display::Grid | Display::LineaGrid) {
            if e.display != Display::Contenido {
                e.display = e.display.bloque();
            }
        }
        // si un lado se mueve, el otro no puede quedar a la vista
        if e.desborda_x != Desborda::Visible && e.desborda_y == Desborda::Visible && e.desborda_x != Desborda::Corta {
            e.desborda_y = Desborda::Auto;
        }
        if e.desborda_y != Desborda::Visible && e.desborda_x == Desborda::Visible && e.desborda_y != Desborda::Corta {
            e.desborda_x = Desborda::Auto;
        }
    }
    /// Pone unas declaraciones, por orden, sobre `e`.
    pub fn aplica(&mut self, d: &mut Dom, e: &mut Estilo, p: &Rc<Estilo>, o: &[&Decl]) {
        // primero las propias (--x): las demás pueden usarlas
        if o.iter().any(|x| x.p == P::Propia) {
            let mut vars = (*p.vars).clone();
            let mut mias: Vec<Atomo> = Vec::new();
            for x in o.iter().filter(|x| x.p == P::Propia) {
                match &*x.v {
                    [Tok::Id(k)] if &**k == "inherit" || &**k == "unset" => {
                        if let Some(v) = p.vars.get(&x.n) {
                            vars.insert(x.n, v.clone());
                        }
                    }
                    [Tok::Id(k)] if &**k == "initial" => {
                        vars.remove(&x.n);
                    }
                    _ => {
                        vars.insert(x.n, x.v.clone());
                        if x.var && !mias.contains(&x.n) {
                            mias.push(x.n);
                        }
                    }
                }
            }
            for n in mias {
                if let Some(v) = vars.get(&n).cloned() {
                    match sustituye(&d.at, &v, &vars, 0) {
                        Some(r) => vars.insert(n, r.into()),
                        None => vars.remove(&n),
                    };
                }
            }
            e.vars = if vars == *p.vars { p.vars.clone() } else { Rc::new(vars) };
        }
        let listas: Vec<Option<Rc<Vec<Decl>>>> = o.iter().map(|x| if x.var && x.p == P::Abreviada { Some(self.con_vars(d, x, &e.vars)) } else { None }).collect();
        let mut plano: Vec<&Decl> = Vec::with_capacity(o.len() + 8);
        for (x, l) in o.iter().zip(&listas) {
            match l {
                Some(l) => plano.extend(l.iter()),
                None if x.p != P::Propia => plano.push(x),
                _ => {}
            }
        }
        let ini = self.inicial.clone().unwrap_or_default();
        // tamaño de letra y color antes que nada: los demás se miden con ellos
        let cxp = self.cx(p.tam, 1.2 * p.tam, p.color);
        for x in plano.iter().filter(|x| x.p == P::TamLetra) {
            if let Some(v) = tam_letra(&x.v, p.tam, &cxp) {
                e.tam = v.clamp(0.0, 2000.0);
            }
        }
        for x in plano.iter().filter(|x| x.p == P::Color) {
            if let Some(c) = global(&x.v) {
                e.color = if c == 1 { ini.color } else { p.color };
            } else if let Some(c) = color(&x.v, &cxp) {
                e.color = if c == ACTUAL { p.color } else { c };
            }
        }
        let mut cx = self.cx(e.tam, 1.2 * e.tam, e.color);
        for x in plano.iter().filter(|x| x.p == P::AltoLinea) {
            e.pon(P::AltoLinea, &x.v, &cx);
        }
        cx.lh = match e.alto_linea {
            Alto::Num(n) => n * e.tam,
            Alto::Px(v) => v,
            _ => 1.2 * e.tam,
        };
        for x in &plano {
            if matches!(x.p, P::TamLetra | P::Color) {
                continue;
            }
            match global(&x.v) {
                Some(0) => e.copia(x.p, p),
                Some(1) => e.copia(x.p, &ini),
                Some(_) => e.copia(x.p, if x.p.heredada() { p } else { &ini }),
                None => e.pon(x.p, &x.v, &cx),
            }
        }
    }
    /// Al cambiar los rem no vale lo ya resuelto.
    pub fn olvida(&mut self) { self.vars.clear(); }
    /// Los fotogramas de una animación (@keyframes).
    pub fn marcos(&self, n: Atomo) -> Option<Vec<(f32, Rc<Vec<Decl>>)>> { self.hojas.iter().rev().find_map(|h| h.marcos.iter().rfind(|m| m.n == n).map(|m| m.m.clone())) }
    /// Qué propiedades tocan unas declaraciones.
    pub fn props(&mut self, d: &mut Dom, l: &[Decl], e: &Estilo) -> Vec<P> {
        let mut r = Vec::new();
        for x in l {
            match x.p {
                P::Propia => {}
                P::Abreviada => r.extend(self.con_vars(d, x, &e.vars).iter().map(|y| y.p)),
                p => r.push(p),
            }
        }
        r
    }
    fn con_vars(&mut self, d: &mut Dom, x: &Decl, vars: &Rc<Vars>) -> Rc<Vec<Decl>> {
        let k = (Rc::as_ptr(&x.v) as *const Tok as usize, Rc::as_ptr(vars) as usize);
        if let Some(r) = self.vars.get(&k) {
            return r.2.clone();
        }
        let mut r = Vec::new();
        if let Some(t) = sustituye(&d.at, &x.v, vars, 0) && !t.is_empty() {
            expande(d.at.txt(x.n), &t, &mut |p, v| r.push(Decl { p, v: v.into(), imp: x.imp, var: false, n: 0 }));
        }
        let r = Rc::new(r);
        if self.vars.len() > 20000 {
            self.vars.clear();
        }
        self.vars.insert(k, (x.v.clone(), vars.clone(), r.clone()));
        r
    }
}
/// 0 inherit, 1 initial, 2 unset o revert.
fn global(t: &[Tok]) -> Option<u8> {
    let [Tok::Id(n)] = t else { return None };
    match &**n {
        "inherit" => Some(0),
        "initial" => Some(1),
        "unset" | "revert" | "revert-layer" => Some(2),
        _ => None,
    }
}
fn tam_letra(t: &[Tok], p: f32, cx: &Cx) -> Option<f32> {
    if let [Tok::Id(n)] = t {
        return match &**n {
            "smaller" => Some(p / 1.2),
            "larger" => Some(p * 1.2),
            "inherit" | "unset" => Some(p),
            "initial" => Some(16.0),
            n => TAMS.iter().find(|x| x.0 == n).map(|x| x.1),
        };
    }
    L::de(t, cx)?.da(Some(p))
}
/// Cambia cada var(--x, reserva) por su valor.
fn sustituye(at: &Atomos, t: &[Tok], vars: &Vars, hondo: u32) -> Option<Vec<Tok>> {
    if hondo > 12 {
        return None;
    }
    let mut r = Vec::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        let Tok::Fun(f) = &t[i] else {
            r.push(t[i].clone());
            i += 1;
            continue;
        };
        if &**f != "var" && &**f != "env" {
            r.push(t[i].clone());
            i += 1;
            continue;
        }
        let ini = i + 1;
        let mut n = 0;
        while i < t.len() {
            match t[i] {
                Tok::Fun(_) | Tok::Abre => n += 1,
                Tok::Cierra => n -= 1,
                _ => {}
            }
            i += 1;
            if n == 0 {
                break;
            }
        }
        let d = &t[ini..i.max(ini + 1) - 1];
        let c = d.iter().position(|x| *x == Tok::Coma);
        let valor = match recorta(&d[..c.unwrap_or(d.len())]) {
            [Tok::Id(n)] => at.hay(n).and_then(|a| vars.get(&a)),
            _ => None,
        };
        let s = match (valor, c) {
            (Some(v), _) => sustituye(at, v, vars, hondo + 1),
            (None, Some(c)) => sustituye(at, recorta(&d[c + 1..]), vars, hondo + 1),
            _ => None,
        }?;
        r.extend(s);
    }
    Some(r)
}
fn mira(s: &Sel, fuera: u8, r: &mut Vec<Sensible>, her: &mut bool, pos: &mut bool, tiene: &mut bool) {
    let mut alc = fuera;
    for (u, c) in &s.c {
        for x in c {
            match x {
                Cond::Estado(e) => r.push(Sensible { c: c.iter().filter(|x| !matches!(x, Cond::Estado(_))).cloned().collect(), e: *e, alcance: alc }),
                Cond::Dudosa => r.push(Sensible { c: Vec::new(), e: DUDA, alcance: alc }),
                Cond::ConPista | Cond::Invalido | Cond::Valido => r.push(Sensible { c: c.iter().filter(|x| !matches!(x, Cond::ConPista | Cond::Invalido | Cond::Valido)).cloned().collect(), e: TOCADO, alcance: alc }),
                Cond::Primero | Cond::Ultimo | Cond::Unico | Cond::Vacio | Cond::Nth(..) => *pos = true,
                Cond::Tiene(_) => *tiene = true,
                Cond::No(v) | Cond::Es(v) => for q in v.iter() {
                    mira(q, alc, r, her, pos, tiene);
                },
                _ => {}
            }
        }
        match u {
            Some(Une::Junto | Une::Tras) => {
                *her = true;
                alc = 2;
            }
            Some(_) => alc = alc.max(1),
            None => {}
        }
    }
}
/// Los atributos que hacen de estilo (width, bgcolor, los de SVG...).
/// Los atributos de un SVG que son también propiedades de estilo.
fn de_dibujo(k: &str) -> bool {
    matches!(k, "fill" | "stroke" | "stroke-width" | "stroke-linecap" | "stroke-linejoin" | "stroke-miterlimit" | "stroke-dasharray" | "stroke-dashoffset" | "fill-opacity" | "stroke-opacity" | "opacity" | "fill-rule" | "text-anchor" | "dominant-baseline" | "font-size" | "font-family" | "font-weight" | "font-style" | "letter-spacing" | "color" | "display" | "visibility" | "stop-color" | "stop-opacity" | "clip-path" | "filter" | "pointer-events")
}
fn atributos(d: &mut Dom, i: Id) -> Vec<Decl> {
    let mut r = Vec::new();
    let n = &d[i];
    if n.attrs.is_empty() {
        return r;
    }
    // en un dibujo, fill="var(--color)" también vale
    if n.svg {
        for (a, v) in n.attrs.iter().filter(|(a, v)| v.contains("var(") && de_dibujo(d.at.txt(*a))) {
            r.push(Decl { p: P::Abreviada, v: trocea(v).into(), imp: false, var: true, n: *a });
        }
    }
    let mut pon = |n: &str, v: &str| expande(n, &trocea(v), &mut |p, t| r.push(Decl { p, v: t.into(), imp: false, var: false, n: 0 }));
    if n.svg {
        for (a, v) in &n.attrs {
            let k: &str = d.at.txt(*a);
            if de_dibujo(k) && !v.contains("var(") {
                pon(k, v);
            }
        }
        if n.tag == SVG && d[n.padre].svg {
            return r;
        }
    }
    if matches!(n.tag, IMG | CANVAS | VIDEO | IFRAME | TABLE | TD | TH | COL | SVG | HR | EMBED | OBJECT | INPUT) {
        for (a, p) in [(WIDTH, "width"), (HEIGHT, "height")] {
            if let Some(v) = d.attr(i, a) && !(n.tag == CANVAS || n.tag == INPUT && !matches!(d.attr(i, TYPE).map(|t| &**t), Some("image"))) {
                let v = v.trim();
                if v.ends_with(|c: char| c.is_ascii_digit()) { pon(p, &alloc::format!("{v}px")) } else { pon(p, v) }
            }
        }
    }
    if let Some(v) = d.attr(i, BGCOLOR) {
        pon("background-color", v);
    }
    if let Some(v) = d.attr(i, ALIGN) && !n.svg {
        if n.tag == IMG || n.tag == TABLE && &**v != "center" {
            pon("float", v);
        } else if n.tag == TABLE {
            pon("margin", "0 auto");
        } else {
            pon("text-align", v);
        }
    }
    let t: &str = d.at.txt(n.tag);
    if n.tag == TABLE {
        if let Some(b) = d.num(i, BORDER) && b > 0.0 {
            pon("border", &alloc::format!("{b}px outset #808080"));
        }
        for (a, v) in &n.attrs {
            if &**d.at.txt(*a) == "cellspacing" {
                pon("border-spacing", &alloc::format!("{v}px"));
            }
        }
    }
    if matches!(n.tag, TD | TH) {
        let ta = d.arriba(n.padre, TABLE);
        if ta != 0 {
            if d.num(ta, BORDER).is_some_and(|b| b > 0.0) {
                pon("border", "1px inset #808080");
            }
            for (a, v) in &d[ta].attrs {
                if &**d.at.txt(*a) == "cellpadding" {
                    pon("padding", &alloc::format!("{v}px"));
                }
            }
        }
        for (a, v) in &n.attrs {
            if &**d.at.txt(*a) == "valign" {
                pon("vertical-align", v);
            }
        }
    }
    if t == "font" {
        for (a, v) in &n.attrs {
            match &**d.at.txt(*a) {
                "color" => pon("color", v),
                "face" => pon("font-family", v),
                "size" => pon("font-size", ["10px", "10px", "13px", "16px", "18px", "24px", "32px", "48px"].get(v.trim().parse::<usize>().unwrap_or(3)).unwrap_or(&"16px")),
                _ => {}
            }
        }
    }
    r
}
/// El texto de una cuenta: 3, iii, c...
pub fn cifra(n: i32, t: ListaTipo) -> String {
    use alloc::string::ToString;
    let letra = |mayus: bool| {
        let (mut s, mut k) = (Vec::new(), n);
        while k > 0 {
            k -= 1;
            s.push((if mayus { b'A' } else { b'a' } + (k % 26) as u8) as char);
            k /= 26;
        }
        s.iter().rev().collect::<String>()
    };
    match t {
        ListaTipo::Numero0 => if (0..10).contains(&n) { alloc::format!("0{n}") } else { n.to_string() },
        ListaTipo::Letra | ListaTipo::LetraL => letra(false),
        ListaTipo::LetraM | ListaTipo::LetraML => letra(true),
        ListaTipo::Romano | ListaTipo::RomanoM => {
            let mut s = String::new();
            let mut k = n;
            for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
                while k >= v {
                    s.push_str(r);
                    k -= v;
                }
            }
            if t == ListaTipo::RomanoM { s.to_ascii_uppercase() } else { s }
        }
        ListaTipo::Punto => "•".into(),
        ListaTipo::Circulo => "◦".into(),
        ListaTipo::Cuadro => "▪".into(),
        ListaTipo::Cerrado => "▸".into(),
        ListaTipo::Abierto => "▾".into(),
        ListaTipo::Nada => String::new(),
        ListaTipo::Numero => n.to_string(),
    }
}
