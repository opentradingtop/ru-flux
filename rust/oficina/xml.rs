//! XML lo justo para DOCX y ODT: ir pieza a pieza (etiquetas que abren y cierran, y texto), sin montar el árbol.
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, PartialEq, Clone)]
pub enum Pieza<'a> {
    /// `<nombre atributos>`; `vacia` si es `<nombre/>`.
    Abre { nombre: &'a str, atributos: &'a str, vacia: bool },
    Cierra(&'a str),
    Texto(String),
}

/// Quita `&amp;` y el resto, también los números (`&#233;`, `&#xE9;`).
pub fn sin_entidades(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]);
        r = &r[i..];
        let Some(f) = r.find(';').filter(|f| *f < 12) else {
            o.push('&');
            r = &r[1..];
            continue;
        };
        let e = &r[1..f];
        let c = match e {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            _ if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                o.push(c);
                r = &r[f + 1..];
            }
            None => {
                o.push('&');
                r = &r[1..];
            }
        }
    }
    o.push_str(r);
    o
}

/// Para meter texto en XML.
pub fn escapa(o: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => o.push(c),
        }
    }
}

/// El valor de un atributo (`w:val="..."`), si está.
pub fn atributo(atributos: &str, nombre: &str) -> Option<String> {
    let mut r = atributos;
    loop {
        let i = r.find(nombre)?;
        let antes = r[..i].chars().last();
        let despues = r[i + nombre.len()..].trim_start();
        if antes.is_none_or(|c| c.is_whitespace()) && let Some(d) = despues.strip_prefix('=') {
            let d = d.trim_start();
            let q = d.chars().next()?;
            if q == '"' || q == '\'' {
                let f = d[1..].find(q)?;
                return Some(sin_entidades(&d[1..1 + f]));
            }
        }
        r = &r[i + nombre.len()..];
    }
}

pub struct Lector<'a> {
    s: &'a str,
    i: usize,
}
impl<'a> Lector<'a> {
    pub fn nuevo(s: &'a str) -> Self { Lector { s, i: 0 } }
}
impl<'a> Iterator for Lector<'a> {
    type Item = Pieza<'a>;
    fn next(&mut self) -> Option<Pieza<'a>> {
        loop {
            let r = self.s.get(self.i..)?;
            if r.is_empty() {
                return None;
            }
            if !r.starts_with('<') {
                let f = r.find('<').unwrap_or(r.len());
                self.i += f;
                return Some(Pieza::Texto(sin_entidades(&r[..f])));
            }
            if let Some(c) = r.strip_prefix("<![CDATA[") {
                let f = c.find("]]>").unwrap_or(c.len());
                self.i += 9 + f + 3;
                return Some(Pieza::Texto(c[..f].into()));
            }
            let (salta, fin) = if r.starts_with("<!--") { (4, "-->") } else if r.starts_with("<?") { (2, "?>") } else if r.starts_with("<!") { (2, ">") } else { (0, "") };
            if salta > 0 {
                self.i += r[salta..].find(fin).map_or(r.len(), |f| salta + f + fin.len());
                continue;
            }
            // la etiqueta acaba en el primer '>' que no esté entre comillas
            let b = r.as_bytes();
            let mut k = 1;
            let mut q = 0u8;
            while k < b.len() {
                match b[k] {
                    b'"' | b'\'' if q == 0 => q = b[k],
                    c if c == q => q = 0,
                    b'>' if q == 0 => break,
                    _ => {}
                }
                k += 1;
            }
            let dentro = &r[1..k.min(r.len())];
            self.i += (k + 1).min(r.len());
            if let Some(n) = dentro.strip_prefix('/') {
                return Some(Pieza::Cierra(n.trim()));
            }
            let vacia = dentro.ends_with('/');
            let dentro = dentro.trim_end_matches('/');
            let f = dentro.find(|c: char| c.is_whitespace()).unwrap_or(dentro.len());
            return Some(Pieza::Abre { nombre: &dentro[..f], atributos: &dentro[f..], vacia });
        }
    }
}

/// Las piezas de todo el texto.
pub fn piezas(s: &str) -> Vec<Pieza<'_>> { Lector::nuevo(s).collect() }

/// Un árbol pequeño, para los XML que se leen mejor así (ODT).
#[derive(Debug, Clone, Default)]
pub struct Nodo {
    pub nombre: String,
    pub atributos: String,
    pub hijos: Vec<Hijo>,
}
#[derive(Debug, Clone)]
pub enum Hijo {
    Nodo(Nodo),
    Texto(String),
}
impl Nodo {
    pub fn atr(&self, n: &str) -> Option<String> { atributo(&self.atributos, n) }
    /// Los hijos que son etiquetas.
    pub fn nodos(&self) -> impl Iterator<Item = &Nodo> {
        self.hijos.iter().filter_map(|h| match h {
            Hijo::Nodo(n) => Some(n),
            _ => None,
        })
    }
    pub fn hijo(&self, n: &str) -> Option<&Nodo> { self.nodos().find(|x| x.nombre == n) }
    /// El primer descendiente con ese nombre.
    pub fn busca(&self, n: &str) -> Option<&Nodo> {
        for h in self.nodos() {
            if h.nombre == n {
                return Some(h);
            }
            if let Some(x) = h.busca(n) {
                return Some(x);
            }
        }
        None
    }
    /// Todo el texto de dentro.
    pub fn texto(&self) -> String {
        let mut s = String::new();
        for h in &self.hijos {
            match h {
                Hijo::Texto(t) => s.push_str(t),
                Hijo::Nodo(n) => s.push_str(&n.texto()),
            }
        }
        s
    }
}
/// El árbol de un XML (la raíz es un nodo sin nombre con todo dentro).
pub fn arbol(s: &str) -> Nodo {
    let mut pila: Vec<Nodo> = alloc::vec![Nodo::default()];
    for p in Lector::nuevo(s) {
        match p {
            Pieza::Abre { nombre, atributos, vacia } => {
                let n = Nodo { nombre: nombre.into(), atributos: atributos.into(), hijos: Vec::new() };
                if vacia {
                    if let Some(t) = pila.last_mut() {
                        t.hijos.push(Hijo::Nodo(n));
                    }
                } else if pila.len() < 200 {
                    pila.push(n);
                }
            }
            Pieza::Cierra(_) => {
                if pila.len() > 1 {
                    let n = pila.pop().unwrap();
                    if let Some(t) = pila.last_mut() {
                        t.hijos.push(Hijo::Nodo(n));
                    }
                }
            }
            Pieza::Texto(t) => {
                if let Some(x) = pila.last_mut() {
                    x.hijos.push(Hijo::Texto(t));
                }
            }
        }
    }
    while pila.len() > 1 {
        let n = pila.pop().unwrap();
        if let Some(t) = pila.last_mut() {
            t.hijos.push(Hijo::Nodo(n));
        }
    }
    pila.pop().unwrap_or_default()
}
