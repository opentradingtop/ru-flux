//! Hojas de estilo: piezas (tokens), reglas, selectores, @media, @keyframes y @font-face.
use crate::camino::numero;
use crate::dom::*;
use crate::props::P;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Id(Rc<str>),
    Fun(Rc<str>),
    Num(f32),
    Pct(f32),
    Dim(f32, Uni),
    Hash(Rc<str>),
    Txt(Rc<str>),
    Url(Rc<str>),
    Coma,
    Barra,
    Esp,
    Abre,
    Cierra,
    Otro(char),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uni {
    Px,
    Em,
    Rem,
    Vw,
    Vh,
    Vmin,
    Vmax,
    Ch,
    Ex,
    Lh,
    Fr,
    Deg,
    Rad,
    Turn,
    Grad,
    S,
    Ms,
    Pt,
    Pc,
    Cm,
    Mm,
    In,
    Cqw,
    X,
}
fn unidad(u: &str) -> Option<Uni> {
    let mut b = [0u8; 6];
    if u.len() > 6 {
        return None;
    }
    for (i, c) in u.bytes().enumerate() {
        b[i] = c.to_ascii_lowercase();
    }
    Some(match &b[..u.len()] {
        b"px" => Uni::Px,
        b"em" => Uni::Em,
        b"rem" => Uni::Rem,
        b"vw" | b"dvw" | b"svw" | b"lvw" | b"vi" => Uni::Vw,
        b"vh" | b"dvh" | b"svh" | b"lvh" | b"vb" => Uni::Vh,
        b"vmin" | b"dvmin" => Uni::Vmin,
        b"vmax" | b"dvmax" => Uni::Vmax,
        b"ch" => Uni::Ch,
        b"ex" => Uni::Ex,
        b"lh" | b"rlh" => Uni::Lh,
        b"fr" => Uni::Fr,
        b"deg" => Uni::Deg,
        b"rad" => Uni::Rad,
        b"turn" => Uni::Turn,
        b"grad" => Uni::Grad,
        b"s" => Uni::S,
        b"ms" => Uni::Ms,
        b"pt" => Uni::Pt,
        b"pc" => Uni::Pc,
        b"cm" => Uni::Cm,
        b"mm" => Uni::Mm,
        b"in" => Uni::In,
        b"cqw" | b"cqi" => Uni::Cqw,
        b"x" | b"dppx" => Uni::X,
        _ => return None,
    })
}
fn nom(c: u8) -> bool { c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'\\') || c >= 128 }
/// Quita las barras de escape de un nombre.
fn limpia(s: &str) -> String {
    if !s.contains('\\') {
        return s.into();
    }
    let mut r = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            r.push(c);
            continue;
        }
        let mut v = 0u32;
        let mut n = 0;
        while n < 6 && let Some(h) = it.peek().and_then(|c| c.to_digit(16)) {
            v = v * 16 + h;
            n += 1;
            it.next();
        }
        if n > 0 {
            if it.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                it.next();
            }
            r.push(char::from_u32(v).unwrap_or('\u{fffd}'));
        } else if let Some(c) = it.next() && c != '\n' {
            r.push(c);
        }
    }
    r
}
/// Trocea un valor. Los espacios seguidos quedan en uno, y se quitan los que no separan nada.
pub fn trocea(s: &str) -> Vec<Tok> {
    let b = s.as_bytes();
    let mut r: Vec<Tok> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if !matches!(r.last(), None | Some(Tok::Esp | Tok::Coma | Tok::Fun(_) | Tok::Abre)) {
                r.push(Tok::Esp);
            }
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i = s[i + 2..].find("*/").map_or(b.len(), |p| i + p + 4);
            continue;
        }
        let quita = |r: &mut Vec<Tok>| if r.last() == Some(&Tok::Esp) { r.pop(); };
        match c {
            b'"' | b'\'' => {
                let mut j = i + 1;
                while j < b.len() && b[j] != c {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                let j = j.min(b.len());
                r.push(Tok::Txt(limpia(s.get(i + 1..j).unwrap_or("")).into()));
                i = j + 1;
            }
            b',' => {
                quita(&mut r);
                r.push(Tok::Coma);
                i += 1;
            }
            b'(' => {
                r.push(Tok::Abre);
                i += 1;
            }
            b')' => {
                quita(&mut r);
                r.push(Tok::Cierra);
                i += 1;
            }
            b'/' => {
                r.push(Tok::Barra);
                i += 1;
            }
            b'#' => {
                let mut j = i + 1;
                while j < b.len() && nom(b[j]) {
                    j += 1;
                }
                r.push(Tok::Hash(s[i + 1..j].into()));
                i = j;
            }
            _ => {
                let sig = b.get(i + 1).copied().unwrap_or(0);
                let num = c.is_ascii_digit() || c == b'.' && sig.is_ascii_digit() || matches!(c, b'+' | b'-') && (sig.is_ascii_digit() || sig == b'.' && b.get(i + 2).is_some_and(|c| c.is_ascii_digit()));
                // en calc(1px +2px) el signo pegado va con el número, como dice la norma
                if num && let Some((v, mut n)) = numero(&b[i..]) {
                    // "1em" no es un exponente
                    if let Some(p) = b[i..i + n].iter().position(|c| matches!(c, b'e' | b'E')) && !b[i + p + 1..i + n].iter().any(|c| c.is_ascii_digit()) {
                        n = p;
                    }
                    i += n;
                    if b.get(i) == Some(&b'%') {
                        r.push(Tok::Pct(v));
                        i += 1;
                        continue;
                    }
                    let mut j = i;
                    while j < b.len() && b[j].is_ascii_alphabetic() {
                        j += 1;
                    }
                    if j > i {
                        r.push(match unidad(&s[i..j]) {
                            Some(u) => Tok::Dim(v, u),
                            None => Tok::Otro('?'),
                        });
                        i = j;
                    } else {
                        r.push(Tok::Num(v));
                    }
                } else if nom(c) && !(c == b'-' && !nom(sig)) {
                    let mut j = i;
                    while j < b.len() && nom(b[j]) {
                        j += if b[j] == b'\\' && j + 1 < b.len() { 1 + s[j + 1..].chars().next().map_or(1, |c| c.len_utf8()) } else { 1 };
                    }
                    let n = limpia(&s[i..j]);
                    if b.get(j) == Some(&b'(') {
                        let l = n.to_ascii_lowercase();
                        i = j + 1;
                        if l == "url" {
                            while i < b.len() && b[i].is_ascii_whitespace() {
                                i += 1;
                            }
                            let u = if let Some(q @ (b'"' | b'\'')) = b.get(i) {
                                let f = b[i + 1..].iter().position(|c| c == q).map_or(b.len(), |p| i + 1 + p);
                                let u = &s[i + 1..f];
                                i = f;
                                u
                            } else {
                                let f = s[i..].find(')').map_or(b.len(), |p| i + p);
                                let u = s[i..f].trim();
                                i = f;
                                u
                            };
                            i = s.get(i..).and_then(|t| t.find(')')).map_or(b.len(), |p| i + p + 1);
                            r.push(Tok::Url(u.into()));
                        } else {
                            r.push(Tok::Fun(l.into()));
                        }
                    } else {
                        r.push(Tok::Id(n.into()));
                        i = j;
                    }
                } else {
                    let ch = s[i..].chars().next().unwrap_or(' ');
                    r.push(Tok::Otro(ch));
                    i += ch.len_utf8();
                }
            }
        }
    }
    while r.last() == Some(&Tok::Esp) {
        r.pop();
    }
    r
}
/// Parte por comas (o por espacios) sin entrar en los paréntesis.
pub fn parte(t: &[Tok], sep: Tok) -> Vec<&[Tok]> {
    let (mut r, mut n, mut ini) = (Vec::new(), 0, 0);
    for (i, x) in t.iter().enumerate() {
        match x {
            Tok::Fun(_) | Tok::Abre => n += 1,
            Tok::Cierra => n -= 1,
            _ if n == 0 && *x == sep => {
                r.push(recorta(&t[ini..i]));
                ini = i + 1;
            }
            _ => {}
        }
    }
    r.push(recorta(&t[ini..]));
    r.retain(|x| !x.is_empty());
    r
}
pub fn recorta(mut t: &[Tok]) -> &[Tok] {
    while let Some((Tok::Esp, r)) = t.split_first() {
        t = r;
    }
    while let Some((Tok::Esp, r)) = t.split_last() {
        t = r;
    }
    t
}
/// Si `t` es justo una función, su nombre y lo de dentro.
pub fn funcion(t: &[Tok]) -> Option<(&str, &[Tok])> {
    let Tok::Fun(n) = t.first()? else { return None };
    if t.last() == Some(&Tok::Cierra) { Some((n, &t[1..t.len() - 1])) } else { Some((n, &t[1..])) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Decl {
    pub p: P,
    pub v: Rc<[Tok]>,
    pub imp: bool,
    /// Lleva var(): hay que sustituir antes de entenderlo.
    pub var: bool,
    /// En las propias (--x) y en las abreviadas con var(): su nombre.
    pub n: Atomo,
}
/// Lee las declaraciones de un bloque (o de un atributo style).
pub fn declaraciones(at: &mut Atomos, s: &str) -> Vec<Decl> {
    let mut r = Vec::new();
    for (n, v, imp) in por_piezas(s) {
        declara(at, n, v, imp, &mut r);
    }
    r
}
/// Nombre, valor y si es importante de cada declaración.
pub fn por_piezas(s: &str) -> Vec<(&str, &str, bool)> {
    let mut r = Vec::new();
    for d in trozos(s, b';') {
        let Some(p) = d.find(':') else { continue };
        let mut v = d[p + 1..].trim();
        let mut imp = false;
        if let Some(q) = v.rfind('!') && v[q + 1..].trim().eq_ignore_ascii_case("important") {
            v = v[..q].trim_end();
            imp = true;
        }
        r.push((d[..p].trim(), v, imp));
    }
    r
}
pub fn declara(at: &mut Atomos, n: &str, v: &str, imp: bool, r: &mut Vec<Decl>) {
    if n.is_empty() || n.starts_with('*') {
        return;
    }
    let t = trocea(v);
    let var = t.iter().any(|x| matches!(x, Tok::Fun(f) if &**f == "var" || &**f == "env"));
    if let Some(x) = n.strip_prefix("--") && !x.is_empty() {
        let n = at.da(n);
        r.push(Decl { p: P::Propia, v: t.into(), imp, var, n });
        return;
    }
    if t.is_empty() {
        return;
    }
    let n = n.to_ascii_lowercase();
    if var {
        let a = at.da(&n);
        r.push(Decl { p: P::Abreviada, v: t.into(), imp, var, n: a });
    } else {
        crate::props::expande(&n, &t, &mut |p, v| r.push(Decl { p, v: v.into(), imp, var: false, n: 0 }));
    }
}
/// Parte un texto por `sep` sin entrar en paréntesis, llaves, comillas ni comentarios.
fn trozos(s: &str, sep: u8) -> Vec<&str> {
    let b = s.as_bytes();
    let (mut r, mut ini, mut n, mut i) = (Vec::new(), 0, 0i32, 0);
    while i < b.len() {
        match b[i] {
            b'(' | b'{' | b'[' => n += 1,
            b')' | b'}' | b']' => n -= 1,
            b'\\' => i += 1,
            b'/' if b.get(i + 1) == Some(&b'*') => i = s[i + 2..].find("*/").map_or(b.len(), |p| i + p + 3),
            q @ (b'"' | b'\'') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            c if c == sep && n <= 0 => {
                r.push(&s[ini..i]);
                ini = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if ini < s.len() {
        r.push(&s[ini..]);
    }
    r
}

// ---------- selectores ----------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Une {
    Dentro,
    Hijo,
    Junto,
    Tras,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cond {
    Tag(Atomo),
    Id(Atomo),
    Clase(Atomo),
    Attr(Atomo, u8, Rc<str>, bool),
    Estado(u32),
    Raiz,
    Primero,
    Ultimo,
    Unico,
    Vacio,
    /// a·n + b, contando desde el final y solo los del mismo tipo.
    Nth(i32, i32, bool, bool),
    No(Rc<[Sel]>),
    Es(Rc<[Sel]>),
    Tiene(Rc<[(Une, Sel)]>),
    Desactivado,
    Activado,
    Enlace,
    Dudosa,
    Sitio,
    ConPista,
    Obligado,
    Invalido,
    Valido,
    SoloLee,
    Nunca,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Falso {
    #[default]
    No,
    Antes,
    Despues,
    Pista,
    Barra,
    BarraTirador,
    Seleccion,
    Marca,
    Pulgar,
    Riel,
    ProgFondo,
    ProgValor,
    Otro,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sel {
    /// De derecha a izquierda: el propio elemento y luego lo que tiene que haber alrededor.
    pub c: Vec<(Option<Une>, Vec<Cond>)>,
    pub esp: u32,
    pub falso: Falso,
}
struct LSel<'a> {
    b: &'a [u8],
    s: &'a str,
    i: usize,
}
impl LSel<'_> {
    fn blancos(&mut self) -> bool {
        let i = self.i;
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
        self.i > i
    }
    fn nombre(&mut self) -> String {
        let i = self.i;
        while let Some(c) = self.b.get(self.i).filter(|c| nom(**c)) {
            self.i += if *c == b'\\' { 1 + self.s[self.i + 1..].chars().next().map_or(0, |c| c.len_utf8()) } else { 1 };
        }
        limpia(&self.s[i..self.i.min(self.b.len())])
    }
    fn parentesis(&mut self) -> &str {
        // ya en el (
        let ini = self.i + 1;
        let mut n = 0;
        while self.i < self.b.len() {
            match self.b[self.i] {
                b'(' => n += 1,
                b')' => {
                    n -= 1;
                    if n == 0 {
                        break;
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
        let f = self.i.min(self.b.len());
        self.i += 1;
        &self.s[ini.min(f)..f]
    }
}
fn nth(s: &str) -> Option<(i32, i32)> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    match &*s {
        "odd" => return Some((2, 1)),
        "even" => return Some((2, 0)),
        _ => {}
    }
    let Some((a, b)) = s.split_once('n') else { return s.parse().ok().map(|b| (0, b)) };
    let a = match a {
        "" | "+" => 1,
        "-" => -1,
        a => a.trim_start_matches('+').parse().ok()?,
    };
    Some((a, if b.is_empty() { 0 } else { b.trim_start_matches('+').parse().ok()? }))
}
/// Lista de selectores separados por comas. Los que no se entienden se saltan (`None` si no queda ninguno).
pub fn selectores(at: &mut Atomos, s: &str) -> Option<Vec<Sel>> {
    let v: Vec<Sel> = trozos(s, b',').iter().filter_map(|x| selector(at, x.trim())).collect();
    if v.is_empty() { None } else { Some(v) }
}
pub fn selector(at: &mut Atomos, s: &str) -> Option<Sel> {
    if s.is_empty() {
        return None;
    }
    let mut l = LSel { b: s.as_bytes(), s, i: 0 };
    let mut r = Sel::default();
    let mut c: Vec<(Option<Une>, Vec<Cond>)> = Vec::new();
    let mut une = None;
    loop {
        l.blancos();
        let mut v: Vec<Cond> = Vec::new();
        let ini = l.i;
        while let Some(b) = l.b.get(l.i).copied() {
            match b {
                b'*' => l.i += 1,
                b'#' => {
                    l.i += 1;
                    v.push(Cond::Id(at.da(&l.nombre())));
                    r.esp += 1 << 20;
                }
                b'.' => {
                    l.i += 1;
                    let n = l.nombre();
                    if n.is_empty() {
                        return None;
                    }
                    v.push(Cond::Clase(at.da(&n)));
                    r.esp += 1 << 10;
                }
                b'[' => {
                    l.i += 1;
                    l.blancos();
                    let n = l.nombre();
                    l.blancos();
                    let mut op = 0u8;
                    let mut val = String::new();
                    let mut sin = false;
                    if l.b.get(l.i) != Some(&b']') {
                        op = *l.b.get(l.i)?;
                        l.i += if op == b'=' { 1 } else { 2 };
                        l.blancos();
                        if let Some(q @ (b'"' | b'\'')) = l.b.get(l.i).copied() {
                            let f = l.b[l.i + 1..].iter().position(|c| *c == q)? + l.i + 1;
                            val = limpia(&s[l.i + 1..f]);
                            l.i = f + 1;
                        } else {
                            val = l.nombre();
                        }
                        l.blancos();
                        if matches!(l.b.get(l.i), Some(b'i' | b'I')) {
                            sin = true;
                            l.i += 1;
                            l.blancos();
                        }
                    }
                    if l.b.get(l.i) != Some(&b']') {
                        return None;
                    }
                    l.i += 1;
                    v.push(Cond::Attr(at.da(&n), op, val.into(), sin));
                    r.esp += 1 << 10;
                }
                b':' => {
                    l.i += 1;
                    let dos = l.b.get(l.i) == Some(&b':');
                    if dos {
                        l.i += 1;
                    }
                    let n = l.nombre().to_ascii_lowercase();
                    let arg: Option<String> = if l.b.get(l.i) == Some(&b'(') { Some(l.parentesis().trim().into()) } else { None };
                    if dos || matches!(&*n, "before" | "after") {
                        r.falso = match &*n {
                            "before" => Falso::Antes,
                            "after" => Falso::Despues,
                            "placeholder" | "-webkit-input-placeholder" => Falso::Pista,
                            "-webkit-scrollbar" => Falso::Barra,
                            "-webkit-scrollbar-thumb" => Falso::BarraTirador,
                            "selection" => Falso::Seleccion,
                            "-webkit-slider-thumb" => Falso::Pulgar,
                            "-webkit-slider-runnable-track" => Falso::Riel,
                            "-webkit-progress-bar" => Falso::ProgFondo,
                            "-webkit-progress-value" => Falso::ProgValor,
                            "marker" => Falso::Marca,
                            _ => Falso::Otro,
                        };
                        r.esp += 1;
                        continue;
                    }
                    let mut esp = 1 << 10;
                    let sub = |at: &mut Atomos| arg.as_ref().and_then(|a| selectores(at, a));
                    v.push(match &*n {
                        "hover" => Cond::Estado(ENCIMA),
                        "active" => Cond::Estado(PULSADO),
                        "focus" => Cond::Estado(FOCO),
                        "focus-visible" => Cond::Estado(FOCO_TECLA),
                        "focus-within" => Cond::Estado(FOCO_DENTRO),
                        "checked" => Cond::Estado(MARCADO | ELEGIDO),
                        "fullscreen" | "-webkit-full-screen" => Cond::Estado(COMPLETO),
                        "modal" => Cond::Estado(MODAL),
                        "indeterminate" => Cond::Dudosa,
                        "disabled" => Cond::Desactivado,
                        "enabled" => Cond::Activado,
                        "root" => Cond::Raiz,
                        "scope" => Cond::Sitio,
                        "first-child" => Cond::Primero,
                        "last-child" => Cond::Ultimo,
                        "only-child" => Cond::Unico,
                        "empty" => Cond::Vacio,
                        "link" | "any-link" => Cond::Enlace,
                        "placeholder-shown" => Cond::ConPista,
                        "required" => Cond::Obligado,
                        "invalid" | "user-invalid" | "out-of-range" => Cond::Invalido,
                        "valid" | "in-range" => Cond::Valido,
                        "read-only" => Cond::SoloLee,
                        "open" => Cond::Attr(OPEN, 0, "".into(), false),
                        "popover-open" => Cond::Attr(at.da("_pop"), 0, "".into(), false),
                        "first-of-type" => Cond::Nth(0, 1, false, true),
                        "last-of-type" => Cond::Nth(0, 1, true, true),
                        "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
                            let (a, b) = nth(arg.as_ref()?.split(" of ").next()?)?;
                            Cond::Nth(a, b, n.contains("last"), n.ends_with("type"))
                        }
                        "not" | "is" | "where" | "matches" | "-webkit-any" => {
                            let x = sub(at)?;
                            esp = if n == "where" { 0 } else { x.iter().map(|s| s.esp).max().unwrap_or(0) };
                            if n == "not" { Cond::No(x.into()) } else { Cond::Es(x.into()) }
                        }
                        "has" => {
                            let mut x = Vec::new();
                            for t in trozos(arg.as_ref()?, b',') {
                                let t = t.trim();
                                let (u, t) = match t.as_bytes().first()? {
                                    b'>' => (Une::Hijo, &t[1..]),
                                    b'+' => (Une::Junto, &t[1..]),
                                    b'~' => (Une::Tras, &t[1..]),
                                    _ => (Une::Dentro, t),
                                };
                                x.push((u, selector(at, t.trim())?));
                            }
                            esp = x.iter().map(|s| s.1.esp).max().unwrap_or(0);
                            Cond::Tiene(x.into())
                        }
                        "visited" | "target" | "autofill" | "-webkit-autofill" | "lang" | "dir" | "-moz-focusring" | "picture-in-picture" => Cond::Nunca,
                        "defined" => continue,
                        _ => return None,
                    });
                    r.esp += esp;
                }
                b if nom(b) => {
                    let n = l.nombre();
                    v.push(Cond::Tag(at.da(&n)));
                    r.esp += 1;
                }
                b'&' => l.i += 1,
                _ => break,
            }
        }
        if l.i == ini {
            return None;
        }
        c.push((une, v));
        let b = l.blancos();
        une = match l.b.get(l.i) {
            None => break,
            Some(b'>') => Some(Une::Hijo),
            Some(b'+') => Some(Une::Junto),
            Some(b'~') => Some(Une::Tras),
            _ if b => {
                une = Some(Une::Dentro);
                continue;
            }
            _ => return None,
        };
        l.i += 1;
    }
    c.reverse();
    // lo más barato primero
    for (_, v) in c.iter_mut() {
        v.sort_by_key(|c| match c {
            Cond::Id(_) => 0,
            Cond::Clase(_) => 1,
            Cond::Tag(_) => 2,
            Cond::Estado(_) => 3,
            Cond::Tiene(_) => 9,
            Cond::No(_) | Cond::Es(_) => 8,
            _ => 5,
        });
    }
    r.c = c;
    Some(r)
}

// ---------- hojas ----------
#[derive(Clone, Debug)]
pub struct Regla {
    pub sel: Sel,
    pub d: Rc<Vec<Decl>>,
    pub orden: u32,
    /// Índice en `Hoja::medios` + 1; 0 si vale siempre.
    pub medio: u16,
}
#[derive(Clone, Debug, Default)]
pub struct Marcos {
    pub n: Atomo,
    pub m: Vec<(f32, Rc<Vec<Decl>>)>,
}
#[derive(Clone, Debug)]
pub struct CaraFuente {
    pub nombre: String,
    pub peso: (u16, u16),
    pub cursiva: bool,
    pub src: Vec<Rc<str>>,
    pub medio: u16,
}
#[derive(Default)]
pub struct Hoja {
    pub reglas: Vec<Regla>,
    pub medios: Vec<(u16, String)>,
    pub marcos: Vec<Marcos>,
    pub fuentes: Vec<CaraFuente>,
    pub importa: Vec<String>,
}
fn sin_comentarios(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    let mut q = s;
    while let Some(p) = q.find("/*") {
        r.push_str(&q[..p]);
        r.push(' ');
        q = q[p + 2..].split_once("*/").map_or("", |x| x.1);
    }
    r.push_str(q);
    r.replace("<!--", "").replace("-->", "")
}
impl Hoja {
    pub fn lee(&mut self, at: &mut Atomos, s: &str) {
        let s = sin_comentarios(s);
        self.bloque(at, &s, 0, "");
    }
    fn bloque(&mut self, at: &mut Atomos, s: &str, medio: u16, padre: &str) {
        let b = s.as_bytes();
        let mut i = 0;
        let mut propias = String::new();
        while i < b.len() {
            // hasta la { o el ;
            let ini = i;
            let mut n = 0i32;
            while i < b.len() {
                match b[i] {
                    b'(' | b'[' => n += 1,
                    b')' | b']' => n -= 1,
                    b'\\' => i += 1,
                    q @ (b'"' | b'\'') => {
                        i += 1;
                        while i < b.len() && b[i] != q && b[i] != b'\n' {
                            i += if b[i] == b'\\' { 2 } else { 1 };
                        }
                    }
                    b'{' | b'}' => break,
                    // fuera de las llaves, solo las @reglas acaban en ;
                    b';' if n <= 0 && (!padre.is_empty() || s[ini..i].trim_start().starts_with('@')) => break,
                    _ => {}
                }
                i += 1;
            }
            let cab = s.get(ini..i.min(b.len())).unwrap_or("").trim();
            if i >= b.len() || b[i] != b'{' {
                if let Some(r) = cab.strip_prefix("@import") {
                    if let Some(Tok::Url(u) | Tok::Txt(u)) = trocea(r).first() {
                        self.importa.push(u[..].into());
                    }
                } else if !cab.is_empty() && !cab.starts_with('@') && !padre.is_empty() {
                    propias.push_str(cab);
                    propias.push(';');
                }
                i += 1;
                continue;
            }
            // el cuerpo, hasta su }
            let ini = i + 1;
            let mut n = 0;
            while i < b.len() {
                match b[i] {
                    b'{' => n += 1,
                    b'}' => {
                        n -= 1;
                        if n == 0 {
                            break;
                        }
                    }
                    b'\\' => i += 1,
                    q @ (b'"' | b'\'') => {
                        i += 1;
                        while i < b.len() && b[i] != q && b[i] != b'\n' {
                            i += if b[i] == b'\\' { 2 } else { 1 };
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            let cuerpo = s.get(ini..i.min(b.len())).unwrap_or("");
            i += 1;
            if let Some(r) = cab.strip_prefix('@') {
                let (n, arg) = r.split_at(r.find(|c: char| c.is_whitespace() || c == '(').unwrap_or(r.len()));
                match n {
                    "media" => {
                        self.medios.push((medio, arg.trim().into()));
                        let m = self.medios.len() as u16;
                        self.bloque(at, cuerpo, m, padre);
                    }
                    "supports" if arg.trim_start().starts_with("not") => {}
                    "supports" | "layer" | "scope" | "document" => self.bloque(at, cuerpo, medio, padre),
                    "container" => {
                        self.medios.push((medio, arg.trim().trim_start_matches(|c| c != '(').into()));
                        let m = self.medios.len() as u16;
                        self.bloque(at, cuerpo, m, padre);
                    }
                    "keyframes" | "-webkit-keyframes" => self.fotogramas(at, arg.trim(), cuerpo),
                    "font-face" => self.fuente(cuerpo, medio),
                    _ => {}
                }
                continue;
            }
            let sel: String = if padre.is_empty() {
                cab.into()
            } else {
                // reglas anidadas: & es el selector de fuera
                let mut v = Vec::new();
                for p in trozos(padre, b',') {
                    for h in trozos(cab, b',') {
                        let h = h.trim();
                        v.push(if h.contains('&') { h.replace('&', p.trim()) } else { alloc::format!("{} {}", p.trim(), h) });
                    }
                }
                v.join(",")
            };
            if cuerpo.contains('{') {
                self.bloque(at, cuerpo, medio, &sel);
                continue;
            }
            self.regla(at, &sel, cuerpo, medio);
        }
        if !propias.is_empty() {
            self.regla(at, padre, &propias, medio);
        }
    }
    fn regla(&mut self, at: &mut Atomos, sel: &str, cuerpo: &str, medio: u16) {
        let Some(v) = selectores(at, sel) else { return };
        let d = Rc::new(declaraciones(at, cuerpo));
        if d.is_empty() {
            return;
        }
        for sel in v {
            let orden = self.reglas.len() as u32;
            self.reglas.push(Regla { sel, d: d.clone(), orden, medio });
        }
    }
    fn fotogramas(&mut self, at: &mut Atomos, n: &str, cuerpo: &str) {
        let n = at.da(n.trim_matches(|c| c == '"' || c == '\''));
        let mut m = Marcos { n, m: Vec::new() };
        for t in cuerpo.split('}') {
            let Some((k, d)) = t.split_once('{') else { continue };
            let d = Rc::new(declaraciones(at, d));
            for k in k.split(',') {
                let p = match k.trim() {
                    "from" => 0.0,
                    "to" => 1.0,
                    k => match k.strip_suffix('%').and_then(|v| numero(v.as_bytes())) {
                        Some(v) => v.0 / 100.0,
                        None => continue,
                    },
                };
                m.m.push((p, d.clone()));
            }
        }
        m.m.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.marcos.retain(|x| x.n != n);
        self.marcos.push(m);
    }
    fn fuente(&mut self, cuerpo: &str, medio: u16) {
        let mut f = CaraFuente { nombre: String::new(), peso: (400, 400), cursiva: false, src: Vec::new(), medio };
        for d in trozos(cuerpo, b';') {
            let Some((n, v)) = d.split_once(':') else { continue };
            let t = trocea(v);
            match n.trim() {
                "font-family" => if let Some(Tok::Txt(x) | Tok::Id(x)) = t.first() { f.nombre = x[..].into() },
                "font-weight" => {
                    let p = |t: Option<&Tok>| match t {
                        Some(Tok::Num(v)) => Some(*v as u16),
                        Some(Tok::Id(b)) if &**b == "bold" => Some(700),
                        Some(Tok::Id(_)) => Some(400),
                        _ => None,
                    };
                    let a = p(t.first()).unwrap_or(400);
                    f.peso = (a, p(t.get(2)).unwrap_or(a));
                }
                "font-style" => f.cursiva = matches!(t.first(), Some(Tok::Id(x)) if &**x != "normal"),
                "src" => f.src = t.iter().filter_map(|x| if let Tok::Url(u) = x { Some(u.clone()) } else { None }).collect(),
                _ => {}
            }
        }
        if !f.nombre.is_empty() && !f.src.is_empty() {
            self.fuentes.push(f);
        }
    }
    /// Qué @media se cumplen ahora.
    pub fn cumplen(&self, m: &Medio) -> Vec<bool> {
        let mut r: Vec<bool> = Vec::with_capacity(self.medios.len());
        for (p, q) in &self.medios {
            let ok = (*p == 0 || r[*p as usize - 1]) && m.cumple(q);
            r.push(ok);
        }
        r
    }
}
/// Lo que se pregunta en los @media.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Medio {
    pub w: f32,
    pub h: f32,
    pub oscuro: bool,
    pub impresa: bool,
}
impl Medio {
    pub fn cumple(&self, q: &str) -> bool { trozos(&q.to_ascii_lowercase(), b',').iter().any(|x| self.una(x.trim())) }
    fn una(&self, q: &str) -> bool {
        let (no, q) = match q.strip_prefix("not ") {
            Some(r) => (true, r.trim()),
            None => (false, q.strip_prefix("only ").unwrap_or(q)),
        };
        let mut ok = true;
        let mut o = false;
        for (k, t) in partes_medio(q).into_iter().enumerate() {
            let v = match t {
                "and" => {
                    o = false;
                    continue;
                }
                "or" => {
                    o = true;
                    continue;
                }
                "all" | "" => true,
                "screen" => !self.impresa,
                "print" => self.impresa,
                "not" => continue,
                t => match t.strip_prefix('(') {
                    Some(r) => {
                        let r = r.strip_suffix(')').unwrap_or(r).trim();
                        if r.starts_with('(') || r.starts_with("not ") { self.cumple(r) } else { self.dato(r) }
                    }
                    None => false,
                },
            };
            ok = if k == 0 { v } else if o { ok || v } else { ok && v };
        }
        ok != no
    }
    fn dato(&self, q: &str) -> bool {
        let px = |s: &str| -> Option<f32> {
            match *trocea(s.trim()).first()? {
                Tok::Dim(v, Uni::Em | Uni::Rem) => Some(v * 16.0),
                Tok::Dim(v, _) | Tok::Num(v) => Some(v),
                _ => None,
            }
        };
        if let Some(p) = q.find(['<', '>']) {
            // (400px <= width < 800px)
            let mide = |s: &str| match s.trim() {
                "width" | "inline-size" => Some(self.w),
                "height" | "block-size" => Some(self.h),
                s => px(s),
            };
            let op = |s: &str| (s.as_bytes()[0] == b'<', s.as_bytes().get(1) == Some(&b'='));
            let (a, r) = q.split_at(p);
            let (men, ig) = op(r);
            let r = &r[1 + ig as usize..];
            let comp = |a: Option<f32>, b: Option<f32>, men: bool, ig: bool| matches!((a, b), (Some(a), Some(b)) if if men { a < b } else { a > b } || ig && a == b);
            return match r.find(['<', '>']) {
                Some(p2) => {
                    let (b, c) = r.split_at(p2);
                    let (m2, i2) = op(c);
                    comp(mide(a), mide(b), men, ig) && comp(mide(b), mide(&c[1 + i2 as usize..]), m2, i2)
                }
                None => comp(mide(a), mide(r), men, ig),
            };
        }
        let (n, v) = q.split_once(':').map_or((q, ""), |(a, b)| (a.trim(), b.trim()));
        match n {
            "min-width" | "min-device-width" => px(v).is_some_and(|x| self.w >= x),
            "max-width" | "max-device-width" => px(v).is_some_and(|x| self.w <= x),
            "min-height" => px(v).is_some_and(|x| self.h >= x),
            "max-height" => px(v).is_some_and(|x| self.h <= x),
            "width" => v.is_empty() || px(v) == Some(self.w),
            "height" => v.is_empty() || px(v) == Some(self.h),
            "orientation" => (v == "landscape") == (self.w >= self.h),
            "prefers-color-scheme" => (v == "dark") == self.oscuro,
            "prefers-reduced-motion" => v == "no-preference",
            "prefers-contrast" | "prefers-reduced-transparency" => v == "no-preference",
            "hover" | "any-hover" => v == "hover" || v.is_empty(),
            "pointer" | "any-pointer" => v == "fine" || v.is_empty(),
            "display-mode" => v == "standalone",
            "min-resolution" | "-webkit-min-device-pixel-ratio" | "min-device-pixel-ratio" => px(v).is_some_and(|x| x <= 1.0),
            "max-resolution" => px(v).is_some_and(|x| x >= 1.0),
            "color" | "grid" | "scripting" | "update" => n != "grid",
            "min-aspect-ratio" | "max-aspect-ratio" => {
                let r = v.split_once('/').and_then(|(a, b)| Some(px(a)? / px(b)?)).or(px(v)).unwrap_or(1.0);
                if n.starts_with("min") { self.w / self.h >= r } else { self.w / self.h <= r }
            }
            _ => false,
        }
    }
}
fn partes_medio(q: &str) -> Vec<&str> {
    let (mut r, mut n, mut ini) = (Vec::new(), 0, 0);
    for (i, c) in q.char_indices() {
        match c {
            '(' => {
                if n == 0 && !q[ini..i].trim().is_empty() {
                    r.push(q[ini..i].trim());
                    ini = i;
                }
                n += 1;
            }
            ')' => {
                n -= 1;
                if n == 0 {
                    r.push(q[ini..=i].trim());
                    ini = i + 1;
                }
            }
            c if n == 0 && c.is_whitespace() => {
                if !q[ini..i].trim().is_empty() {
                    r.push(q[ini..i].trim());
                }
                ini = i + 1;
            }
            _ => {}
        }
    }
    if !q[ini.min(q.len())..].trim().is_empty() {
        r.push(q[ini..].trim());
    }
    r
}

// ---------- ¿este elemento cumple el selector? ----------
impl Dom {
    pub fn cumple(&self, i: Id, s: &Sel, sitio: Id) -> bool { s.falso == Falso::No && self.cadena(i, s, 0, sitio) }
    pub fn cumple_alguno(&self, i: Id, s: &[Sel], sitio: Id) -> bool { s.iter().any(|s| self.cumple(i, s, sitio)) }
    /// Sin mirar si es de ::before y compañía.
    pub fn cumple_base(&self, i: Id, s: &Sel) -> bool { self.cadena(i, s, 0, 0) }
    fn cadena(&self, i: Id, s: &Sel, k: usize, sitio: Id) -> bool {
        if !s.c[k].1.iter().all(|c| self.cond(i, c, sitio)) {
            return false;
        }
        // la unión con lo de su izquierda está guardada en este mismo trozo
        let Some(u) = s.c[k].0 else { return true };
        match u {
            Une::Hijo => {
                let p = self[i].padre;
                p != 0 && self[p].tipo == Tipo::Elem && self.cadena(p, s, k + 1, sitio)
            }
            Une::Dentro => {
                let mut p = self[i].padre;
                while p != 0 && self[p].tipo == Tipo::Elem {
                    if self.cadena(p, s, k + 1, sitio) {
                        return true;
                    }
                    p = self[p].padre;
                }
                false
            }
            Une::Junto => {
                let a = self.ant_elem(i);
                a != 0 && self.cadena(a, s, k + 1, sitio)
            }
            Une::Tras => {
                let mut a = self.ant_elem(i);
                while a != 0 {
                    if self.cadena(a, s, k + 1, sitio) {
                        return true;
                    }
                    a = self.ant_elem(a);
                }
                false
            }
        }
    }
    pub fn desactivado(&self, i: Id) -> bool {
        if !matches!(self[i].tag, INPUT | BUTTON | SELECT | TEXTAREA | OPTION | FIELDSET | OPTGROUP) {
            return false;
        }
        if self.tiene(i, DISABLED) {
            return true;
        }
        let f = self.arriba(self[i].padre, FIELDSET);
        f != 0 && self.tiene(f, DISABLED)
    }
    fn cond(&self, i: Id, c: &Cond, sitio: Id) -> bool {
        let n = &self[i];
        if n.tipo != Tipo::Elem {
            return false;
        }
        match c {
            Cond::Tag(t) => n.tag == *t || n.svg && self.at.txt(n.tag).eq_ignore_ascii_case(self.at.txt(*t)) || !n.svg && self.at.txt(*t).bytes().any(|b| b.is_ascii_uppercase()) && self.at.txt(*t).eq_ignore_ascii_case(self.at.txt(n.tag)),
            Cond::Id(t) => n.id == *t && *t != 0,
            Cond::Clase(t) => n.clases.contains(t),
            Cond::Estado(e) => n.est & e != 0,
            Cond::Attr(a, op, v, sin) => {
                let Some(x) = self.attr(i, *a) else { return false };
                let (mut x2, mut v2) = (String::new(), String::new());
                let (x, v): (&str, &str) = if *sin {
                    x2.push_str(&x.to_ascii_lowercase());
                    v2.push_str(&v.to_ascii_lowercase());
                    (&x2, &v2)
                } else {
                    (x, v)
                };
                match op {
                    0 => true,
                    b'=' => x == v,
                    b'~' => x.split_ascii_whitespace().any(|p| p == v),
                    b'^' => !v.is_empty() && x.starts_with(v),
                    b'$' => !v.is_empty() && x.ends_with(v),
                    b'*' => !v.is_empty() && x.contains(v),
                    b'|' => x == v || x.strip_prefix(v).is_some_and(|r| r.starts_with('-')),
                    _ => false,
                }
            }
            Cond::Raiz => self[n.padre].tipo == Tipo::Doc,
            Cond::Sitio => if sitio == 0 || sitio == self.doc { self[n.padre].tipo == Tipo::Doc } else { i == sitio },
            Cond::Primero => self.ant_elem(i) == 0,
            Cond::Ultimo => self.sig_elem(i) == 0,
            Cond::Unico => self.ant_elem(i) == 0 && self.sig_elem(i) == 0,
            Cond::Vacio => !self.hijos(i).any(|h| self[h].tipo == Tipo::Elem || self[h].tipo == Tipo::Texto && !self[h].texto.is_empty()),
            Cond::Nth(a, b, fin, tipo) => {
                let mut k = 1;
                let mut j = i;
                loop {
                    j = if *fin { self.sig_elem(j) } else { self.ant_elem(j) };
                    if j == 0 {
                        break;
                    }
                    if !*tipo || self[j].tag == n.tag {
                        k += 1;
                    }
                }
                if *a == 0 { k == *b } else { (k - b) % a == 0 && (k - b) / a >= 0 }
            }
            Cond::No(s) => !s.iter().any(|s| self.cadena(i, s, 0, sitio)),
            Cond::Es(s) => s.iter().any(|s| self.cadena(i, s, 0, sitio)),
            Cond::Tiene(v) => v.iter().any(|(u, s)| match u {
                Une::Junto => {
                    let j = self.sig_elem(i);
                    j != 0 && self.cadena(j, s, 0, sitio)
                }
                Une::Tras => {
                    let mut j = self.sig_elem(i);
                    while j != 0 {
                        if self.cadena(j, s, 0, sitio) {
                            return true;
                        }
                        j = self.sig_elem(j);
                    }
                    false
                }
                Une::Hijo => self.elementos(i).any(|j| self.cadena(j, s, 0, sitio)),
                Une::Dentro => {
                    let mut j = self.sigue(i, i);
                    while j != 0 {
                        if self[j].tipo == Tipo::Elem && self.cadena(j, s, 0, sitio) {
                            return true;
                        }
                        j = self.sigue(j, i);
                    }
                    false
                }
            }),
            Cond::Desactivado => self.desactivado(i),
            Cond::Activado => matches!(n.tag, INPUT | BUTTON | SELECT | TEXTAREA | OPTION | FIELDSET) && !self.desactivado(i),
            Cond::Enlace => n.tag == A && self.tiene(i, HREF),
            Cond::Dudosa => n.est & DUDA != 0,
            Cond::ConPista => self.tiene(i, PLACEHOLDER) && self.valor(i).is_empty(),
            Cond::Obligado => self.tiene(i, REQUIRED),
            Cond::Invalido => matches!(n.tag, INPUT | SELECT | TEXTAREA) && !self.valido(i),
            Cond::Valido => matches!(n.tag, INPUT | SELECT | TEXTAREA) && self.valido(i),
            Cond::SoloLee => !matches!(n.tag, INPUT | TEXTAREA) || self.tiene(i, READONLY),
            Cond::Nunca => false,
        }
    }
    /// El valor de un campo, como lo ve JavaScript.
    pub fn valor(&self, i: Id) -> String {
        let n = &self[i];
        match n.tag {
            SELECT => {
                let o = self.elegida(i);
                if o == 0 { String::new() } else { self.valor(o) }
            }
            OPTION => self.attr(i, VALUE).map_or_else(|| self.texto_de(i).split_whitespace().collect::<Vec<_>>().join(" "), |v| v[..].into()),
            _ => match &n.campo {
                Some(c) if n.est & TOCADO != 0 => c.valor.clone(),
                _ if n.tag == TEXTAREA => self.texto_de(i),
                _ => self.attr(i, VALUE).map_or(String::new(), |v| v[..].into()),
            },
        }
    }
    pub fn opciones(&self, s: Id) -> Vec<Id> {
        let mut v = Vec::new();
        let mut j = self.sigue(s, s);
        while j != 0 {
            if self.es(j, OPTION) {
                v.push(j);
            }
            j = self.sigue(j, s);
        }
        v
    }
    /// La opción elegida de un <select>.
    pub fn elegida(&self, s: Id) -> Id {
        let v = self.opciones(s);
        if let Some(o) = v.iter().find(|o| self[**o].est & ELEGIDO != 0) {
            return *o;
        }
        if self[s].est & TOCADO != 0 {
            return 0;
        }
        if let Some(o) = v.iter().rfind(|o| self.tiene(**o, SELECTED)) {
            return *o;
        }
        if self.tiene(s, MULTIPLE) || self.num(s, SIZE).unwrap_or(1.0) > 1.0 {
            return 0;
        }
        v.iter().find(|o| !self.tiene(**o, DISABLED)).copied().unwrap_or(0)
    }
    pub fn valido(&self, i: Id) -> bool {
        let v = self.valor(i);
        if self.tiene(i, REQUIRED) && (v.is_empty() || matches!(self.attr(i, TYPE).map(|t| &**t), Some("checkbox" | "radio")) && self[i].est & MARCADO == 0) {
            return false;
        }
        if v.is_empty() {
            return true;
        }
        match self.attr(i, TYPE).map(|t| &**t) {
            Some("email") => v.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.')),
            Some("url") => v.contains(':'),
            Some("number" | "range") => match numero(v.as_bytes()) {
                Some((x, _)) => self.num(i, MIN).is_none_or(|m| x >= m) && self.num(i, MAX).is_none_or(|m| x <= m),
                None => false,
            },
            _ => true,
        }
    }
}
