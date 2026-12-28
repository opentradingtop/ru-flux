//! Del texto HTML al árbol: perdona lo mismo que los navegadores en lo que se usa de verdad (etiquetas sin cerrar, tablas sin
//! tbody, atributos sin comillas...).
use crate::dom::*;
use alloc::string::String;
use alloc::vec::Vec;

const SIN_FIN: &[Atomo] = &[BR, HR, IMG, INPUT, META, LINK, BASE, COL, WBR, SOURCE, AREA, EMBED, TRACK, PARAM];
const EN_HEAD: &[Atomo] = &[TITLE, META, LINK, STYLE, SCRIPT, BASE, NOSCRIPT, TEMPLATE];
const CIERRA_P: &[Atomo] = &[DIV, P, UL, OL, DL, H1, H2, H3, H4, H5, H6, TABLE, SECTION, ARTICLE, HEADER, FOOTER, MAIN, NAV, ASIDE, FIGURE, FIGCAPTION, ADDRESS, BLOCKQUOTE, PRE, FORM, FIELDSET, HR, DETAILS, SUMMARY, DIALOG, CENTER];

struct Lector<'a> {
    b: &'a [u8],
    s: &'a str,
    i: usize,
    /// XML: los nombres, tal cual.
    xml: bool,
}
/// Las entidades con nombre que se ven en las páginas.
const ENTIDADES: &[(&str, &str)] = &[
    ("amp", "&"), ("lt", "<"), ("gt", ">"), ("quot", "\""), ("apos", "'"), ("nbsp", "\u{a0}"), ("copy", "©"), ("reg", "®"), ("trade", "™"), ("hellip", "…"), ("mdash", "—"), ("ndash", "–"),
    ("lsquo", "‘"), ("rsquo", "’"), ("ldquo", "“"), ("rdquo", "”"), ("laquo", "«"), ("raquo", "»"), ("lsaquo", "‹"), ("rsaquo", "›"), ("bull", "•"), ("middot", "·"), ("deg", "°"), ("plusmn", "±"), ("times", "×"), ("divide", "÷"), ("frac12", "½"), ("frac14", "¼"), ("frac34", "¾"),
    ("larr", "←"), ("uarr", "↑"), ("rarr", "→"), ("darr", "↓"), ("harr", "↔"), ("lArr", "⇐"), ("rArr", "⇒"), ("hArr", "⇔"), ("crarr", "↵"), ("check", "✓"), ("cross", "✗"), ("star", "☆"), ("starf", "★"), ("hearts", "♥"), ("spades", "♠"), ("clubs", "♣"), ("diams", "♦"),
    ("aacute", "á"), ("eacute", "é"), ("iacute", "í"), ("oacute", "ó"), ("uacute", "ú"), ("Aacute", "Á"), ("Eacute", "É"), ("Iacute", "Í"), ("Oacute", "Ó"), ("Uacute", "Ú"), ("ntilde", "ñ"), ("Ntilde", "Ñ"), ("uuml", "ü"), ("Uuml", "Ü"), ("iquest", "¿"), ("iexcl", "¡"), ("ordf", "ª"), ("ordm", "º"),
    ("agrave", "à"), ("egrave", "è"), ("ograve", "ò"), ("ccedil", "ç"), ("Ccedil", "Ç"), ("auml", "ä"), ("ouml", "ö"), ("szlig", "ß"), ("ecirc", "ê"), ("acirc", "â"), ("ocirc", "ô"), ("euro", "€"), ("pound", "£"), ("yen", "¥"), ("cent", "¢"), ("sect", "§"), ("para", "¶"), ("dagger", "†"), ("permil", "‰"),
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("Delta", "Δ"), ("epsilon", "ε"), ("theta", "θ"), ("lambda", "λ"), ("mu", "μ"), ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"), ("Sigma", "Σ"), ("tau", "τ"), ("phi", "φ"), ("omega", "ω"), ("Omega", "Ω"), ("micro", "µ"),
    ("infin", "∞"), ("asymp", "≈"), ("ne", "≠"), ("le", "≤"), ("ge", "≥"), ("sum", "∑"), ("prod", "∏"), ("radic", "√"), ("part", "∂"), ("int", "∫"), ("minus", "−"), ("sup2", "²"), ("sup3", "³"), ("sup1", "¹"), ("ensp", "\u{2002}"), ("emsp", "\u{2003}"), ("thinsp", "\u{2009}"), ("zwj", "\u{200d}"), ("zwnj", "\u{200c}"), ("shy", "\u{ad}"), ("prime", "′"), ("Prime", "″"), ("not", "¬"), ("isin", "∈"), ("lceil", "⌈"), ("rceil", "⌉"), ("lfloor", "⌊"), ("rfloor", "⌋"), ("loz", "◊"), ("lang", "⟨"), ("rang", "⟩"), ("lbrace", "{"), ("rbrace", "}"), ("lbrack", "["), ("rbrack", "]"), ("num", "#"), ("dollar", "$"), ("percnt", "%"), ("ast", "*"), ("lowbar", "_"), ("vert", "|"), ("bsol", "\\"), ("sol", "/"), ("commat", "@"), ("Tab", "\t"), ("NewLine", "\n"), ("phone", "☎"),
];
pub fn entidades(t: &str) -> String {
    if !t.contains('&') {
        return t.into();
    }
    let mut r = String::with_capacity(t.len());
    let mut q = t;
    while let Some(p) = q.find('&') {
        r.push_str(&q[..p]);
        q = &q[p..];
        let b = q.as_bytes();
        if b.get(1) == Some(&b'#') {
            let hex = matches!(b.get(2), Some(b'x' | b'X'));
            let ini = if hex { 3 } else { 2 };
            let fin = ini + b[ini.min(b.len())..].iter().take_while(|c| if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() }).count();
            if fin > ini && let Some(c) = u32::from_str_radix(&q[ini..fin], if hex { 16 } else { 10 }).ok().and_then(char::from_u32) {
                r.push(if c == '\0' { '\u{fffd}' } else { c });
                q = &q[fin + (b.get(fin) == Some(&b';')) as usize..];
                continue;
            }
        } else {
            let fin = 1 + b[1..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
            let n = &q[1..fin];
            if let Some((_, v)) = ENTIDADES.iter().find(|e| e.0 == n) && (b.get(fin) == Some(&b';') || matches!(n, "amp" | "lt" | "gt" | "quot" | "nbsp" | "copy" | "reg")) {
                r.push_str(v);
                q = &q[fin + (b.get(fin) == Some(&b';')) as usize..];
                continue;
            }
        }
        r.push('&');
        q = &q[1..];
    }
    r.push_str(q);
    r
}
/// SVG distingue mayúsculas en algunos nombres; el analizador de HTML los arregla.
fn nombre_svg(n: &str) -> &str {
    const V: &[&str] = &["linearGradient", "radialGradient", "clipPath", "foreignObject", "textPath", "viewBox", "preserveAspectRatio", "gradientUnits", "gradientTransform", "animateTransform", "animateMotion", "patternUnits", "patternTransform", "spreadMethod", "clipPathUnits", "markerWidth", "markerHeight", "refX", "refY", "markerUnits", "stdDeviation", "feGaussianBlur", "feMerge", "feMergeNode", "feDropShadow", "feOffset", "feColorMatrix", "feBlend", "feComposite", "feFlood", "attributeName", "repeatCount", "pathLength", "startOffset", "textLength"];
    V.iter().find(|v| v.eq_ignore_ascii_case(n)).copied().unwrap_or(n)
}
enum Pieza<'a> {
    Texto(&'a str),
    Abre { n: String, a: Vec<(String, String)>, solo: bool },
    Cierra(String),
    Coment(&'a str),
    Fin,
}
impl<'a> Lector<'a> {
    fn nombre(&self, n: &str) -> String { if self.xml { n.into() } else { n.to_ascii_lowercase() } }
    fn hasta(&self, q: &str) -> usize { self.s[self.i..].find(q).map_or(self.b.len(), |p| self.i + p) }
    fn pieza(&mut self) -> Pieza<'a> {
        let b = self.b;
        if self.i >= b.len() {
            return Pieza::Fin;
        }
        if b[self.i] != b'<' || !matches!(b.get(self.i + 1), Some(c) if c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?')) {
            let ini = self.i;
            self.i += 1;
            while self.i < b.len() && !(b[self.i] == b'<' && matches!(b.get(self.i + 1), Some(c) if c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?'))) {
                self.i += 1;
            }
            return Pieza::Texto(&self.s[ini..self.i]);
        }
        match b[self.i + 1] {
            b'!' if self.s[self.i..].starts_with("<!--") => {
                let ini = self.i + 4;
                self.i = ini.min(b.len());
                let f = self.hasta("-->");
                self.i = (f + 3).min(b.len());
                Pieza::Coment(self.s.get(ini..f).unwrap_or(""))
            }
            b'!' | b'?' => {
                if self.s[self.i..].starts_with("<![CDATA[") {
                    let ini = self.i + 9;
                    let f = self.hasta("]]>");
                    self.i = (f + 3).min(b.len());
                    return Pieza::Texto(self.s.get(ini..f).unwrap_or(""));
                }
                self.i = (self.hasta(">") + 1).min(b.len());
                self.pieza()
            }
            b'/' => {
                let ini = self.i + 2;
                let f = self.hasta(">");
                self.i = (f + 1).min(b.len());
                let n = self.s.get(ini..f).unwrap_or("").trim();
                Pieza::Cierra(self.nombre(n.split(|c: char| c.is_ascii_whitespace() || c == '/').next().unwrap_or("")))
            }
            _ => {
                self.i += 1;
                let ini = self.i;
                while self.i < b.len() && !b[self.i].is_ascii_whitespace() && !matches!(b[self.i], b'>' | b'/') {
                    self.i += 1;
                }
                let n = self.nombre(&self.s[ini..self.i]);
                let mut a: Vec<(String, String)> = Vec::new();
                let mut solo = false;
                loop {
                    while self.i < b.len() && (b[self.i].is_ascii_whitespace() || b[self.i] == b'/') {
                        solo = b[self.i] == b'/';
                        self.i += 1;
                    }
                    if self.i >= b.len() {
                        break;
                    }
                    if b[self.i] == b'>' {
                        self.i += 1;
                        break;
                    }
                    solo = false;
                    let k = self.i;
                    self.i += 1;
                    while self.i < b.len() && !b[self.i].is_ascii_whitespace() && !matches!(b[self.i], b'>' | b'/' | b'=') {
                        self.i += 1;
                    }
                    let nombre = self.nombre(&self.s[k..self.i]);
                    let mut j = self.i;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    let mut v = String::new();
                    if b.get(j) == Some(&b'=') {
                        j += 1;
                        while j < b.len() && b[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        if let Some(q @ (b'"' | b'\'')) = b.get(j) {
                            let f = b[j + 1..].iter().position(|c| c == q).map_or(b.len(), |p| p + j + 1);
                            v = entidades(&self.s[j + 1..f]);
                            self.i = (f + 1).min(b.len());
                        } else {
                            let m = j;
                            while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                                j += 1;
                            }
                            v = entidades(&self.s[m..j]);
                            self.i = j;
                        }
                    }
                    if !a.iter().any(|x| x.0 == nombre) {
                        a.push((nombre, v));
                    }
                }
                Pieza::Abre { n, a, solo }
            }
        }
    }
}

/// Analiza `s` y cuelga lo que salga de `raiz`. Con `trozo` (innerHTML) no añade html, head ni body.
/// Si la página empieza por `<!doctype>` (delante solo puede haber espacios y comentarios).
pub fn con_doctype(s: &str) -> bool {
    let mut t = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    while let Some(r) = t.strip_prefix("<!--") {
        t = r.split_once("-->").map_or("", |x| x.1).trim_start();
    }
    t.get(..9).is_some_and(|x| x.eq_ignore_ascii_case("<!doctype"))
}
pub fn analiza(d: &mut Dom, s: &str, raiz: Id, trozo: bool) {
    let mut l = Lector { b: s.as_bytes(), s, i: 0, xml: false };
    let mut pila: Vec<Id> = alloc::vec![raiz];
    let (mut html, mut head, mut body) = (0, 0, 0);
    let svg_fuera = d[raiz].svg && d[raiz].tag != FOREIGNOBJECT;
    if !trozo {
        html = d.elem("html", false);
        d.mete(raiz, html, 0);
        head = d.elem("head", false);
        d.mete(html, head, 0);
        pila.push(html);
        pila.push(head);
    }
    let abre_body = |d: &mut Dom, pila: &mut Vec<Id>, body: &mut Id| {
        if *body == 0 {
            *body = d.elem("body", false);
            d.mete(html, *body, 0);
        }
        pila.clear();
        pila.extend([raiz, html, *body]);
    };
    // el código de <script> y <style> va tal cual hasta su cierre
    loop {
        let act = *pila.last().unwrap_or(&raiz);
        let en_head = !trozo && act == head;
        match l.pieza() {
            Pieza::Fin => break,
            Pieza::Coment(c) => {
                let n = d.crea(Tipo::Coment);
                d[n].texto = c.into();
                d.mete(act, n, 0);
            }
            Pieza::Texto(t) => {
                if en_head || !trozo && body == 0 {
                    if t.trim().is_empty() {
                        continue;
                    }
                    abre_body(d, &mut pila, &mut body);
                }
                let act = *pila.last().unwrap_or(&raiz);
                if matches!(d[act].tag, TABLE | TBODY | THEAD | TFOOT | TR | COLGROUP) && t.trim().is_empty() && d[act].tipo == Tipo::Elem {
                    continue;
                }
                let t = entidades(t);
                let u = d[act].ult;
                if u != 0 && d[u].tipo == Tipo::Texto {
                    d[u].texto.push_str(&t);
                } else {
                    let n = d.texto(&t);
                    d.mete(act, n, 0);
                }
            }
            Pieza::Cierra(n) => {
                if matches!(&*n, "br" | "p") && !pila.iter().any(|i| d.at.txt(d[*i].tag).as_ref() == n) {
                    if en_head {
                        continue;
                    }
                    let e = d.elem(&n, false);
                    d.mete(act, e, 0);
                    continue;
                }
                if matches!(&*n, "html" | "body") {
                    continue;
                }
                if n == "head" {
                    if trozo {
                        // un documento entero colgado de un trozo (DOMParser)
                        if let Some(p) = pila.iter().rposition(|i| d[*i].tag == HEAD) {
                            pila.truncate(p);
                        }
                    } else if body == 0 {
                        pila.truncate(2);
                    }
                    continue;
                }
                let Some(p) = pila.iter().rposition(|i| d[*i].tipo == Tipo::Elem && d.at.txt(d[*i].tag).eq_ignore_ascii_case(&n)) else { continue };
                // un cierre suelto dentro de una celda no cierra la tabla de fuera
                let barrera = pila.iter().rposition(|i| matches!(d[*i].tag, TD | TH | TABLE | TEMPLATE | BUTTON) && d[*i].tipo == Tipo::Elem).unwrap_or(0);
                if p < barrera && !matches!(&*n, "table" | "tr" | "tbody" | "thead" | "tfoot" | "template" | "td" | "th") {
                    continue;
                }
                if p >= if trozo { 1 } else { 3 } {
                    pila.truncate(p);
                }
            }
            Pieza::Abre { n, a, solo } => {
                let svg = n == "svg" || {
                    let x = &d[act];
                    x.svg && x.tag != FOREIGNOBJECT || act == raiz && svg_fuera
                };
                let nombre: &str = if svg { nombre_svg(&n) } else { &n };
                let tag = d.at.da(nombre);
                if !trozo {
                    let pega = |d: &mut Dom, i: Id, a: &[(String, String)]| for (k, v) in a {
                        let k = d.at.da(k);
                        if !d.tiene(i, k) {
                            d.pon_attr(i, k, Some(v));
                        }
                    };
                    match tag {
                        HTML => {
                            pega(d, html, &a);
                            continue;
                        }
                        HEAD => continue,
                        BODY => {
                            abre_body(d, &mut pila, &mut body);
                            pega(d, body, &a);
                            continue;
                        }
                        _ => {}
                    }
                    if body == 0 && !EN_HEAD.contains(&tag) && pila.len() <= 3 {
                        abre_body(d, &mut pila, &mut body);
                    }
                    if body == 0 && pila.len() == 2 {
                        pila.push(head);
                    }
                }
                if !svg {
                    cierres(d, &mut pila, tag, if trozo { 1 } else { 3 });
                }
                let mut act = *pila.last().unwrap_or(&raiz);
                // tbody que falta
                if tag == TR && d.es(act, TABLE) {
                    let t = d.elem("tbody", false);
                    d.mete(act, t, 0);
                    pila.push(t);
                    act = t;
                }
                let e = d.elem(nombre, svg);
                for (k, v) in &a {
                    let k = d.at.da(if svg { nombre_svg(k) } else { k });
                    d.pon_attr(e, k, Some(v));
                }
                d.mete(act, e, 0);
                if svg && solo || !svg && SIN_FIN.contains(&tag) {
                    continue;
                }
                if matches!(tag, SCRIPT | STYLE | TITLE | TEXTAREA | IFRAME) && !(svg && tag == TITLE) || tag == NOSCRIPT {
                    let ini = l.i;
                    let mut f = ini;
                    loop {
                        match l.s[f..].find("</") {
                            None => {
                                f = l.b.len();
                                break;
                            }
                            Some(p) => {
                                f += p;
                                let r = &l.b[f + 2..];
                                if r.len() >= n.len() && r[..n.len()].eq_ignore_ascii_case(n.as_bytes()) && !r.get(n.len()).is_some_and(|c| c.is_ascii_alphanumeric()) {
                                    break;
                                }
                                f += 2;
                            }
                        }
                    }
                    let mut t = &l.s[ini..f];
                    l.i = f;
                    l.i = (l.hasta(">") + 1).min(l.b.len());
                    if tag == NOSCRIPT {
                        continue;
                    }
                    if tag == TEXTAREA {
                        t = t.strip_prefix('\n').unwrap_or(t);
                    }
                    if !t.is_empty() {
                        let t: String = if matches!(tag, TITLE | TEXTAREA) { entidades(t) } else { t.into() };
                        let x = d.texto(&t);
                        d.mete(e, x, 0);
                    }
                    continue;
                }
                if tag == PRE && l.b.get(l.i) == Some(&b'\n') {
                    l.i += 1;
                }
                pila.push(e);
            }
        }
    }
    if !trozo && body == 0 {
        abre_body(d, &mut pila, &mut body);
    }
}
/// Cierra lo que la etiqueta nueva cierra sola.
fn cierres(d: &Dom, pila: &mut Vec<Id>, tag: Atomo, min: usize) {
    let mut hasta = |cierra: &[Atomo], para: &[Atomo]| {
        for k in (min..pila.len()).rev() {
            let t = d[pila[k]].tag;
            if cierra.contains(&t) {
                pila.truncate(k);
                return;
            }
            if para.contains(&t) {
                return;
            }
        }
    };
    match tag {
        LI => hasta(&[LI], &[UL, OL, TABLE, TD, DIV, SECTION]),
        DT | DD => hasta(&[DT, DD], &[DL, TABLE, TD]),
        OPTION => hasta(&[OPTION], &[SELECT, OPTGROUP, DATALIST]),
        OPTGROUP => hasta(&[OPTGROUP], &[SELECT]),
        TR => hasta(&[TR], &[TABLE, TBODY, THEAD, TFOOT]),
        TD | TH => hasta(&[TD, TH], &[TR, TABLE]),
        TBODY | THEAD | TFOOT => hasta(&[TBODY, THEAD, TFOOT, CAPTION, COLGROUP], &[TABLE]),
        _ => {}
    }
    if CIERRA_P.contains(&tag) {
        hasta(&[P], &[BUTTON, TD, TH, TABLE, DIV, LI, SVG]);
    }
}
/// XML (DOMParser, documentos de Office...): cada etiqueta con su nombre exacto y sin arreglos.
pub fn analiza_xml(d: &mut Dom, s: &str, raiz: Id) {
    let mut l = Lector { b: s.as_bytes(), s, i: 0, xml: true };
    let mut pila: Vec<Id> = alloc::vec![raiz];
    loop {
        let act = *pila.last().unwrap_or(&raiz);
        match l.pieza() {
            Pieza::Fin => break,
            Pieza::Coment(c) => {
                let n = d.crea(Tipo::Coment);
                d[n].texto = c.into();
                d.mete(act, n, 0);
            }
            // fuera de la raíz solo hay espacios
            Pieza::Texto(t) if act != raiz => {
                let n = d.texto(&entidades(t));
                d.mete(act, n, 0);
            }
            Pieza::Texto(_) => {}
            Pieza::Cierra(n) => if let Some(k) = pila.iter().rposition(|i| *i != raiz && d.at.txt(d[*i].tag)[..] == *n) {
                pila.truncate(k);
            },
            Pieza::Abre { n, a, solo } => {
                let e = d.elem(&n, true);
                for (k, v) in a {
                    let k = d.at.da(&k);
                    d.pon_attr(e, k, Some(&v));
                }
                d.mete(act, e, 0);
                if !solo {
                    pila.push(e);
                }
            }
        }
    }
}
/// De un nodo a su HTML.
pub fn escribe(d: &Dom, i: Id, fuera: bool, r: &mut String) {
    let n = &d[i];
    match n.tipo {
        Tipo::Texto => {
            if matches!(d[n.padre].tag, SCRIPT | STYLE) && n.padre != 0 {
                r.push_str(&n.texto);
            } else {
                escapa(&n.texto, false, r);
            }
        }
        Tipo::Coment => {
            r.push_str("<!--");
            r.push_str(&n.texto);
            r.push_str("-->");
        }
        _ => {
            let e = fuera && n.tipo == Tipo::Elem;
            if e {
                r.push('<');
                r.push_str(d.at.txt(n.tag));
                for (a, v) in &n.attrs {
                    r.push(' ');
                    r.push_str(d.at.txt(*a));
                    r.push_str("=\"");
                    escapa(v, true, r);
                    r.push('"');
                }
                r.push('>');
                if SIN_FIN.contains(&n.tag) && !n.svg {
                    return;
                }
            }
            for h in d.hijos(i) {
                escribe(d, h, true, r);
            }
            if e {
                r.push_str("</");
                r.push_str(d.at.txt(n.tag));
                r.push('>');
            }
        }
    }
}
fn escapa(t: &str, attr: bool, r: &mut String) {
    for c in t.chars() {
        match c {
            '&' => r.push_str("&amp;"),
            '\u{a0}' => r.push_str("&nbsp;"),
            '<' if !attr => r.push_str("&lt;"),
            '>' if !attr => r.push_str("&gt;"),
            '"' if attr => r.push_str("&quot;"),
            c => r.push(c),
        }
    }
}
