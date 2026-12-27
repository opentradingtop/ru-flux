//! El árbol del documento: elementos, textos y sus atributos, y las operaciones para moverlos.
use crate::base::Color;
use crate::caja::Caja;
use crate::css::Decl;
use crate::estilo::Estilo;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

/// Número de nodo; 0 es ninguno.
pub type Id = u32;
/// Palabra guardada una sola vez (nombres de etiqueta, clases, atributos).
pub type Atomo = u32;

macro_rules! conocidos {
    ($($n:ident $s:literal)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u32)]
        enum Num { CERO, $($n),* }
        $(pub const $n: Atomo = Num::$n as u32;)*
        const PRIMEROS: &[&str] = &["", $($s),*];
    };
}
conocidos! {
    HTML "html" HEAD "head" BODY "body" TITLE "title" META "meta" LINK "link" STYLE "style" SCRIPT "script" BASE "base" NOSCRIPT "noscript" TEMPLATE "template"
    DIV "div" SPAN "span" P "p" A "a" B "b" I "i" U "u" S "s" EM "em" STRONG "strong" SMALL "small" SUB "sub" SUP "sup" CODE "code" PRE "pre" KBD "kbd" SAMP "samp" VAR "var" MARK "mark" DEL "del" INS "ins" Q "q" CITE "cite" DFN "dfn" ABBR "abbr" TIME "time"
    H1 "h1" H2 "h2" H3 "h3" H4 "h4" H5 "h5" H6 "h6" UL "ul" OL "ol" LI "li" DL "dl" DT "dt" DD "dd" BLOCKQUOTE "blockquote" HR "hr" BR "br" WBR "wbr"
    TABLE "table" THEAD "thead" TBODY "tbody" TFOOT "tfoot" TR "tr" TD "td" TH "th" CAPTION "caption" COL "col" COLGROUP "colgroup"
    FORM "form" INPUT "input" BUTTON "button" SELECT "select" OPTION "option" OPTGROUP "optgroup" TEXTAREA "textarea" LABEL "label" FIELDSET "fieldset" LEGEND "legend" DATALIST "datalist" OUTPUT "output" PROGRESS "progress" METER "meter"
    IMG "img" CANVAS "canvas" VIDEO "video" AUDIO "audio" SOURCE "source" IFRAME "iframe" OBJECT "object" EMBED "embed" PICTURE "picture" TRACK "track" MAP "map" AREA "area" PARAM "param"
    DETAILS "details" SUMMARY "summary" DIALOG "dialog" SECTION "section" ARTICLE "article" HEADER "header" FOOTER "footer" MAIN "main" NAV "nav" ASIDE "aside" FIGURE "figure" FIGCAPTION "figcaption" ADDRESS "address" CENTER "center"
    SVG "svg" G "g" PATH "path" RECT "rect" CIRCLE "circle" ELLIPSE "ellipse" LINE "line" POLYLINE "polyline" POLYGON "polygon" TEXT "text" TSPAN "tspan" TEXTPATH "textPath" DEFS "defs" USE "use" SYMBOL "symbol" STOP "stop" LINEARGRADIENT "linearGradient" RADIALGRADIENT "radialGradient" PATTERN "pattern" CLIPPATH "clipPath" MASK "mask" IMAGE "image" FOREIGNOBJECT "foreignObject" FILTER "filter" MARKER "marker" ANIMATE "animate" ANIMATETRANSFORM "animateTransform"
    ID "id" CLASS "class" HREF "href" SRC "src" TYPE "type" VALUE "value" CHECKED "checked" DISABLED "disabled" SELECTED "selected" HIDDEN "hidden" OPEN "open" WIDTH "width" HEIGHT "height" PLACEHOLDER "placeholder" COLSPAN "colspan" ROWSPAN "rowspan" ROWS "rows" COLS "cols" SIZE "size" MULTIPLE "multiple" READONLY "readonly" MIN "min" MAX "max" STEP "step" START "start" NAME "name" FOR "for" TABINDEX "tabindex" CONTENTEDITABLE "contenteditable" VIEWBOX "viewBox" XHREF "xlink:href" D "d" CX "cx" CY "cy" R "r" RX "rx" RY "ry" X "x" Y "y" X1 "x1" Y1 "y1" X2 "x2" Y2 "y2" POINTS "points" TRANSFORM "transform" DX "dx" DY "dy" OFFSET "offset" MAXLENGTH "maxlength" ALIGN "align" BGCOLOR "bgcolor" ALT "alt" REQUIRED "required" DRAGGABLE "draggable" PRESERVEASPECTRATIO "preserveAspectRatio" GRADIENTUNITS "gradientUnits" GRADIENTTRANSFORM "gradientTransform" FX "fx" FY "fy" ACCEPT "accept" CONTROLS "controls" TARGET "target" DOWNLOAD "download" ACTION "action" MARKERSTART "marker-start" MARKEREND "marker-end" MARKERMID "marker-mid" MARKERWIDTH "markerWidth" MARKERHEIGHT "markerHeight" REFX "refX" REFY "refY" ORIENT "orient" MARKERUNITS "markerUnits" PATTERNUNITS "patternUnits" SPREADMETHOD "spreadMethod" CLIPPATHUNITS "clipPathUnits" LIST "list" BORDER "border" INDETERMINATE "indeterminate" AUTOFOCUS "autofocus" SPELLCHECK "spellcheck" WRAP "wrap" LOW "low" HIGH "high" LANG "lang" MEDIA "media" REL "rel"
}
pub struct Atomos {
    m: BTreeMap<Rc<str>, Atomo>,
    v: Vec<Rc<str>>,
}
impl Default for Atomos {
    fn default() -> Self {
        let mut a = Atomos { m: BTreeMap::new(), v: Vec::new() };
        for s in PRIMEROS {
            a.da(s);
        }
        a
    }
}
impl Atomos {
    pub fn da(&mut self, s: &str) -> Atomo {
        if let Some(i) = self.m.get(s) {
            return *i;
        }
        let r: Rc<str> = s.into();
        self.v.push(r.clone());
        self.m.insert(r, self.v.len() as u32 - 1);
        self.v.len() as u32 - 1
    }
    pub fn hay(&self, s: &str) -> Option<Atomo> { self.m.get(s).copied() }
    pub fn txt(&self, a: Atomo) -> &Rc<str> { &self.v[a as usize] }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tipo {
    #[default]
    Libre,
    Elem,
    Texto,
    Coment,
    Doc,
    Trozo,
    /// ::before y ::after: no están en la lista de hijos.
    Falso,
}
// estado de un nodo
pub const ENCIMA: u32 = 1; // :hover
pub const PULSADO: u32 = 2; // :active
pub const FOCO: u32 = 4;
pub const MARCADO: u32 = 8; // :checked
pub const ESTILO: u32 = 16; // hay que recalcular su estilo y el de lo que lleva dentro
pub const ESTILO_DENTRO: u32 = 32; // algún descendiente lo necesita
pub const MAQUETA: u32 = 64; // hay que volver a colocarlo
pub const DUDA: u32 = 128; // casilla ni marcada ni sin marcar
pub const FOCO_TECLA: u32 = 256;
pub const TOCADO: u32 = 512; // el usuario cambió su valor
pub const ELEGIDO: u32 = 1024; // <option> elegida
pub const FOCO_DENTRO: u32 = 2048;
pub const MODAL: u32 = 4096;
pub const LISTO: u32 = 8192; // <script> ya ejecutado
pub const ESTILO_YO: u32 = 1 << 15; // solo su propio estilo
pub const COMPLETO: u32 = 16384; // :fullscreen
pub const CON_JS: u32 = 1 << 16; // JavaScript tiene un objeto suyo: no se puede soltar

/// Lo que guarda un campo de formulario.
#[derive(Clone, Debug, Default)]
pub struct Campo {
    pub valor: String,
    pub cursor: usize,
    pub ancla: usize,
    pub desp: f32,
    pub color: Color,
    pub archivos: u32,
    /// Para deshacer y rehacer: texto, ancla y cursor.
    pub atras: Vec<(String, usize, usize)>,
    pub luego: Vec<(String, usize, usize)>,
    /// Dónde quedó el cursor al escribir la última letra.
    pub junto: usize,
}
/// Una declaración escrita en el propio elemento.
#[derive(Clone, Debug)]
pub struct Puesta {
    pub n: Rc<str>,
    pub v: Rc<str>,
    pub imp: bool,
    pub d: Rc<Vec<Decl>>,
}
#[derive(Default)]
pub struct Nodo {
    pub tipo: Tipo,
    pub padre: Id,
    pub prim: Id,
    pub ult: Id,
    pub ant: Id,
    pub sig: Id,
    pub tag: Atomo,
    pub svg: bool,
    pub attrs: Vec<(Atomo, Rc<str>)>,
    pub texto: String,
    pub id: Atomo,
    pub clases: Vec<Atomo>,
    pub linea: Vec<Puesta>,
    pub estilo: Option<Rc<Estilo>>,
    pub antes: Id,
    pub despues: Id,
    pub est: u32,
    pub campo: Option<Box<Campo>>,
    pub caja: Caja,
    pub sx: f32,
    pub sy: f32,
    pub mapa: u32,
}
pub struct Dom {
    pub n: Vec<Nodo>,
    libres: Vec<Id>,
    pub at: Atomos,
    pub por_id: BTreeMap<Atomo, Vec<Id>>,
    pub doc: Id,
    pub sueltos: Vec<Id>,
    /// Hay hojas de estilo nuevas, quitadas o cambiadas.
    pub hojas: bool,
    /// Algún `content` lleva cuentas.
    pub cuentas: bool,
    /// Los que se han desplazado, para avisar.
    pub movidos: Vec<Id>,
}
impl Default for Dom {
    fn default() -> Self {
        let mut d = Dom { n: Vec::new(), libres: Vec::new(), at: Atomos::default(), por_id: BTreeMap::new(), doc: 0, sueltos: Vec::new(), hojas: false, cuentas: false, movidos: Vec::new() };
        d.n.push(Nodo::default());
        d.doc = d.crea(Tipo::Doc);
        d
    }
}
impl core::ops::Index<Id> for Dom {
    type Output = Nodo;
    fn index(&self, i: Id) -> &Nodo { &self.n[i as usize] }
}
impl core::ops::IndexMut<Id> for Dom {
    fn index_mut(&mut self, i: Id) -> &mut Nodo { &mut self.n[i as usize] }
}
impl Dom {
    pub fn crea(&mut self, tipo: Tipo) -> Id {
        let nodo = Nodo { tipo, est: ESTILO | MAQUETA, ..Nodo::default() };
        if let Some(i) = self.libres.pop() {
            self.n[i as usize] = nodo;
            i
        } else {
            self.n.push(nodo);
            self.n.len() as u32 - 1
        }
    }
    pub fn vale(&self, i: Id) -> bool { self.n.get(i as usize).is_some_and(|n| n.tipo != Tipo::Libre) }
    pub fn elem(&mut self, tag: &str, svg: bool) -> Id {
        let t = self.at.da(tag);
        let i = self.crea(Tipo::Elem);
        self[i].tag = t;
        self[i].svg = svg;
        i
    }
    pub fn texto(&mut self, t: &str) -> Id {
        let i = self.crea(Tipo::Texto);
        self[i].texto = t.into();
        i
    }
    pub fn es(&self, i: Id, tag: Atomo) -> bool { self[i].tag == tag && self[i].tipo == Tipo::Elem }
    pub fn hijos(&self, i: Id) -> Hijos<'_> { Hijos { d: self, i: self[i].prim } }
    /// El siguiente en el orden del documento, sin salir de `raiz`.
    pub fn sigue(&self, i: Id, raiz: Id) -> Id {
        if self[i].prim != 0 {
            return self[i].prim;
        }
        self.salta(i, raiz)
    }
    /// Lo mismo, pero sin entrar en los hijos de `i`.
    pub fn salta(&self, mut i: Id, raiz: Id) -> Id {
        while i != raiz && i != 0 {
            if self[i].sig != 0 {
                return self[i].sig;
            }
            i = self[i].padre;
        }
        0
    }
    pub fn raiz(&self) -> Id { self.hijos(self.doc).find(|i| self[*i].tipo == Tipo::Elem).unwrap_or(0) }
    pub fn hijo(&self, i: Id, tag: Atomo) -> Id { self.hijos(i).find(|x| self.es(*x, tag)).unwrap_or(0) }
    pub fn cuerpo(&self) -> Id { self.hijo(self.raiz(), BODY) }
    pub fn en_documento(&self, mut i: Id) -> bool {
        while i != 0 {
            if i == self.doc {
                return true;
            }
            i = self[i].padre;
        }
        false
    }
    pub fn dentro_de(&self, mut i: Id, a: Id) -> bool {
        while i != 0 {
            if i == a {
                return true;
            }
            i = self[i].padre;
        }
        false
    }
    fn apunta(&mut self, i: Id, pon: bool) {
        // los id del documento, para buscarlos deprisa
        let mut j = i;
        while j != 0 {
            if matches!(self[j].tag, STYLE | LINK) {
                self.hojas = true;
            }
            let a = self[j].id;
            if a != 0 {
                let v = self.por_id.entry(a).or_default();
                v.retain(|x| *x != j);
                if pon {
                    v.push(j);
                }
            }
            j = self.sigue(j, i);
        }
    }
    pub fn con_id(&self, s: &str) -> Id {
        let Some(v) = self.at.hay(s).and_then(|a| self.por_id.get(&a)) else { return 0 };
        match v.len() {
            0 => 0,
            1 => v[0],
            // hay varios con el mismo id: vale el primero del documento
            _ => {
                let mut i = self.doc;
                while i != 0 {
                    if v.contains(&i) {
                        return i;
                    }
                    i = self.sigue(i, self.doc);
                }
                0
            }
        }
    }
    /// Quita el nodo de donde esté.
    pub fn quita(&mut self, i: Id) {
        let (p, a, s) = (self[i].padre, self[i].ant, self[i].sig);
        if p == 0 {
            return;
        }
        if self.en_documento(p) {
            self.apunta(i, false);
        }
        if a != 0 { self[a].sig = s } else { self[p].prim = s }
        if s != 0 { self[s].ant = a } else { self[p].ult = a }
        let n = &mut self[i];
        (n.padre, n.ant, n.sig) = (0, 0, 0);
        self.hojas |= self[p].tag == STYLE;
        self.sucia(p, MAQUETA);
        self.hijos_cambian(p);
    }
    /// Pone `i` dentro de `p`, delante de `ref_` (0: al final).
    pub fn mete(&mut self, p: Id, i: Id, ref_: Id) -> bool {
        if i == p || self.dentro_de(p, i) || i == ref_ && self[i].padre == p {
            return i == ref_;
        }
        self.quita(i);
        let r = if ref_ != 0 && self[ref_].padre == p { ref_ } else { 0 };
        let a = if r != 0 { self[r].ant } else { self[p].ult };
        {
            let n = &mut self[i];
            n.padre = p;
            n.ant = a;
            n.sig = r;
        }
        if a != 0 { self[a].sig = i } else { self[p].prim = i }
        if r != 0 { self[r].ant = i } else { self[p].ult = i }
        if self.en_documento(p) {
            self.apunta(i, true);
        }
        self.hojas |= self[p].tag == STYLE;
        self.sucia(i, ESTILO | MAQUETA);
        self.hijos_cambian(p);
        true
    }
    /// Al cambiar los hijos pueden cambiar :first-child, :nth-child, :empty... de los hermanos.
    fn hijos_cambian(&mut self, p: Id) { self.sueltos.push(p); }
    /// Marca un nodo como pendiente y avisa a los de arriba.
    pub fn sucia(&mut self, i: Id, que: u32) {
        self[i].est |= que;
        let mut p = self[i].padre;
        while p != 0 {
            let mut m = 0;
            if que & (ESTILO | ESTILO_DENTRO) != 0 {
                m |= ESTILO_DENTRO;
            }
            if que & MAQUETA != 0 {
                m |= MAQUETA;
            }
            if self[p].est & m == m {
                break;
            }
            self[p].est |= m;
            p = self[p].padre;
        }
    }
    /// Suelta la memoria de un árbol que ya no está en el documento.
    pub fn libera(&mut self, i: Id) {
        if i == 0 || !self.vale(i) {
            return;
        }
        let mut pend = alloc::vec![i];
        self.quita(i);
        while let Some(j) = pend.pop() {
            let mut h = self[j].prim;
            while h != 0 {
                pend.push(h);
                h = self[h].sig;
            }
            for f in [self[j].antes, self[j].despues] {
                if f != 0 {
                    pend.push(f);
                }
            }
            self[j] = Nodo::default();
            self.libres.push(j);
        }
    }
    pub fn vacia(&mut self, p: Id) -> Vec<Id> {
        let v: Vec<Id> = self.hijos(p).collect();
        for i in &v {
            self.quita(*i);
        }
        v
    }
    pub fn attr(&self, i: Id, a: Atomo) -> Option<&Rc<str>> { self[i].attrs.iter().find(|x| x.0 == a).map(|x| &x.1) }
    pub fn tiene(&self, i: Id, a: Atomo) -> bool { self.attr(i, a).is_some() }
    pub fn num(&self, i: Id, a: Atomo) -> Option<f32> { crate::camino::numero(self.attr(i, a)?.trim().as_bytes()).map(|x| x.0) }
    fn lee_linea(&mut self, i: Id) {
        let s = self.attr(i, STYLE).cloned().unwrap_or_default();
        let mut l: Vec<Puesta> = Vec::new();
        for (n, v, imp) in crate::css::por_piezas(&s) {
            self.mete_linea(&mut l, n, v, imp);
        }
        self[i].linea = l;
    }
    fn mete_linea(&mut self, l: &mut Vec<Puesta>, n: &str, v: &str, imp: bool) -> bool {
        let mut d = Vec::new();
        crate::css::declara(&mut self.at, n, v, imp, &mut d);
        if d.is_empty() || v.contains("NaN") || v.contains("undefined") {
            return false;
        }
        let n: Rc<str> = if n.starts_with("--") { n.into() } else { n.to_ascii_lowercase().into() };
        l.retain(|x| x.n != n);
        l.push(Puesta { n, v: v.into(), imp, d: Rc::new(d) });
        true
    }
    /// element.style: pone (o quita, con el valor vacío) una declaración.
    pub fn pon_linea(&mut self, i: Id, n: &str, v: &str, imp: bool) {
        let v = v.trim();
        let mut l = core::mem::take(&mut self[i].linea);
        if v.is_empty() {
            let antes = l.len();
            let dentro = alloc::format!("{n}-");
            l.retain(|x| &*x.n != n && !(!n.starts_with("--") && x.n.starts_with(&*dentro)));
            if l.len() == antes {
                self[i].linea = l;
                return;
            }
        } else if l.last().is_some_and(|x| &*x.n == n && &*x.v == v && x.imp == imp) || l.iter().any(|x| &*x.n == n && &*x.v == v && x.imp == imp) && !n.contains('-') {
            self[i].linea = l;
            return;
        } else if !self.mete_linea(&mut l, n, v, imp) {
            self[i].linea = l;
            return;
        }
        let mut s = String::new();
        for x in &l {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(&x.n);
            s.push_str(": ");
            s.push_str(&x.v);
            s.push_str(if x.imp { " !important;" } else { ";" });
        }
        self[i].linea = l;
        match self[i].attrs.iter().position(|x| x.0 == STYLE) {
            Some(p) => self[i].attrs[p].1 = s.into(),
            None => self[i].attrs.push((STYLE, s.into())),
        }
        self[i].est |= if n.starts_with("--") { ESTILO } else { ESTILO_YO };
        let p = self[i].padre;
        if p != 0 {
            self.sucia(p, ESTILO_DENTRO);
        }
    }
    pub fn pon_attr(&mut self, i: Id, a: Atomo, v: Option<&str>) {
        let p = self[i].attrs.iter().position(|x| x.0 == a);
        match (p, v) {
            (Some(p), Some(v)) => {
                if *self[i].attrs[p].1 == *v {
                    return;
                }
                self[i].attrs[p].1 = v.into();
            }
            (None, Some(v)) => self[i].attrs.push((a, v.into())),
            (Some(p), None) => {
                self[i].attrs.remove(p);
            }
            _ => return,
        }
        if a == ID {
            let doc = self.en_documento(i);
            if doc && self[i].id != 0 {
                let k = self[i].id;
                if let Some(l) = self.por_id.get_mut(&k) {
                    l.retain(|x| *x != i);
                }
            }
            let k = v.filter(|v| !v.is_empty()).map_or(0, |v| self.at.da(v));
            self[i].id = k;
            if doc && k != 0 {
                self.por_id.entry(k).or_default().push(i);
            }
        } else if a == CLASS {
            let c: Vec<Atomo> = v.unwrap_or("").split_ascii_whitespace().map(|c| self.at.da(c)).collect();
            if self[i].clases == c {
                return;
            }
            self[i].clases = c;
        } else if a == STYLE {
            self.lee_linea(i);
        } else if a == CHECKED && self[i].est & TOCADO == 0 {
            let e = self[i].est;
            self[i].est = if v.is_some() { e | MARCADO } else { e & !MARCADO };
        }
        self.hojas |= matches!(self[i].tag, STYLE | LINK);
        let que = if self[i].svg || !matches!(a, ID | CLASS | HREF | TITLE) { ESTILO | MAQUETA } else { ESTILO };
        self.sucia(i, que);
    }
    pub fn texto_de(&self, i: Id) -> String {
        if matches!(self[i].tipo, Tipo::Texto | Tipo::Coment) {
            return self[i].texto.clone();
        }
        let mut s = String::new();
        let mut j = self.sigue(i, i);
        while j != 0 {
            if self[j].tipo == Tipo::Texto {
                s.push_str(&self[j].texto);
            }
            j = self.sigue(j, i);
        }
        s
    }
    pub fn pon_texto(&mut self, i: Id, t: &str) {
        if self[i].texto != t {
            self[i].texto = t.into();
            let p = self[i].padre;
            self.hojas |= self[p].tag == STYLE;
            self.sucia(i, MAQUETA);
        }
    }
    pub fn copia(&mut self, i: Id, honda: bool) -> Id {
        let o = &self[i];
        let (tipo, tag, svg, attrs, texto, id, clases, linea, est, campo) = (o.tipo, o.tag, o.svg, o.attrs.clone(), o.texto.clone(), o.id, o.clases.clone(), o.linea.clone(), o.est, o.campo.clone());
        let c = self.crea(tipo);
        let n = &mut self[c];
        (n.tag, n.svg, n.attrs, n.texto, n.id, n.clases, n.linea, n.campo) = (tag, svg, attrs, texto, id, clases, linea, campo);
        n.est |= est & (MARCADO | ELEGIDO | TOCADO);
        if honda {
            let h: Vec<Id> = self.hijos(i).collect();
            for x in h {
                let y = self.copia(x, true);
                self.mete(c, y, 0);
            }
        }
        c
    }
    /// Los elementos que se ven como hijos (los de los <template> no cuentan).
    pub fn elementos(&self, i: Id) -> impl Iterator<Item = Id> + '_ { self.hijos(i).filter(|x| self[*x].tipo == Tipo::Elem) }
    pub fn ant_elem(&self, mut i: Id) -> Id {
        loop {
            i = self[i].ant;
            if i == 0 || self[i].tipo == Tipo::Elem {
                return i;
            }
        }
    }
    pub fn sig_elem(&self, mut i: Id) -> Id {
        loop {
            i = self[i].sig;
            if i == 0 || self[i].tipo == Tipo::Elem {
                return i;
            }
        }
    }
    pub fn arriba(&self, mut i: Id, tag: Atomo) -> Id {
        while i != 0 && !self.es(i, tag) {
            i = self[i].padre;
        }
        i
    }
}
pub struct Hijos<'a> {
    d: &'a Dom,
    i: Id,
}
impl Iterator for Hijos<'_> {
    type Item = Id;
    fn next(&mut self) -> Option<Id> {
        if self.i == 0 {
            return None;
        }
        let i = self.i;
        self.i = self.d[i].sig;
        Some(i)
    }
}
