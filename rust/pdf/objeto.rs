//! Los objetos de PDF (números, cadenas, nombres, listas, diccionarios, referencias y flujos) y cómo se leen de los bytes
//! del archivo. El lector es tolerante, como los de verdad: un PDF dañado da lo que se pueda leer, nunca un cuelgue.
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub enum Obj {
    Nulo,
    Logico(bool),
    Entero(i64),
    Real(f64),
    Cadena(Vec<u8>),
    Nombre(Vec<u8>),
    Lista(Vec<Obj>),
    Dic(Dic),
    Ref(u32, u16),
    /// Diccionario y datos tal como están en el archivo, todavía comprimidos.
    Flujo(Dic, Vec<u8>),
}

/// Diccionario: guarda el orden en que venía, para que lo reescrito se parezca a lo leído.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Dic(pub Vec<(Vec<u8>, Obj)>);

impl Dic {
    pub fn nuevo() -> Dic {
        Dic(Vec::new())
    }
    pub fn get(&self, k: &[u8]) -> Option<&Obj> {
        self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    pub fn pon(&mut self, k: &[u8], v: Obj) {
        match self.0.iter_mut().find(|(n, _)| n == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k.to_vec(), v)),
        }
    }
    pub fn quita(&mut self, k: &[u8]) {
        self.0.retain(|(n, _)| n != k)
    }
    /// Para escribir diccionarios seguidos: `Dic::nuevo().con(b"Type", Obj::nombre(b"Annot"))`.
    pub fn con(mut self, k: &[u8], v: Obj) -> Dic {
        self.pon(k, v);
        self
    }
    pub fn nombre(&self, k: &[u8]) -> Option<&[u8]> {
        self.get(k).and_then(Obj::como_nombre)
    }
    pub fn num(&self, k: &[u8]) -> Option<f64> {
        self.get(k).and_then(Obj::num)
    }
    pub fn entero(&self, k: &[u8]) -> Option<i64> {
        self.get(k).and_then(Obj::entero)
    }
}

impl Obj {
    pub fn nombre(n: &[u8]) -> Obj {
        Obj::Nombre(n.to_vec())
    }
    pub fn cadena(c: &[u8]) -> Obj {
        Obj::Cadena(c.to_vec())
    }
    pub fn lista_num(v: &[f64]) -> Obj {
        Obj::Lista(v.iter().map(|&x| if x == (x as i64) as f64 { Obj::Entero(x as i64) } else { Obj::Real(x) }).collect())
    }
    pub fn num(&self) -> Option<f64> {
        match *self {
            Obj::Entero(i) => Some(i as f64),
            Obj::Real(r) => Some(r),
            _ => None,
        }
    }
    pub fn entero(&self) -> Option<i64> {
        match *self {
            Obj::Entero(i) => Some(i),
            Obj::Real(r) if r > -9.0e15 && r < 9.0e15 => Some(r as i64),
            _ => None,
        }
    }
    pub fn es_nombre(&self, n: &[u8]) -> bool {
        matches!(self, Obj::Nombre(x) if x == n)
    }
    pub fn como_nombre(&self) -> Option<&[u8]> {
        match self {
            Obj::Nombre(x) => Some(x),
            _ => None,
        }
    }
    pub fn como_cadena(&self) -> Option<&[u8]> {
        match self {
            Obj::Cadena(x) => Some(x),
            _ => None,
        }
    }
    pub fn como_lista(&self) -> Option<&[Obj]> {
        match self {
            Obj::Lista(x) => Some(x),
            _ => None,
        }
    }
    /// El diccionario de un diccionario o de un flujo.
    pub fn como_dic(&self) -> Option<&Dic> {
        match self {
            Obj::Dic(d) | Obj::Flujo(d, _) => Some(d),
            _ => None,
        }
    }
    pub fn como_dic_mut(&mut self) -> Option<&mut Dic> {
        match self {
            Obj::Dic(d) | Obj::Flujo(d, _) => Some(d),
            _ => None,
        }
    }
    pub fn como_ref(&self) -> Option<u32> {
        match *self {
            Obj::Ref(n, _) => Some(n),
            _ => None,
        }
    }
}

pub fn es_blanco(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}
pub fn es_delimitador(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}
fn es_normal(c: u8) -> bool {
    !es_blanco(c) && !es_delimitador(c)
}
fn hex(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Hasta dónde se anidan listas y diccionarios: más es un archivo hecho para tumbar al lector.
const PROFUNDIDAD: u32 = 64;

pub struct Lector<'a> {
    pub b: &'a [u8],
    pub p: usize,
    /// Dónde empezaban los datos del último flujo leído.
    pub inicio_flujo: usize,
}

impl<'a> Lector<'a> {
    pub fn nuevo(b: &'a [u8], p: usize) -> Lector<'a> {
        Lector { b, p: p.min(b.len()), inicio_flujo: 0 }
    }
    /// Salta espacios y comentarios.
    pub fn blancos(&mut self) {
        loop {
            while self.p < self.b.len() && es_blanco(self.b[self.p]) {
                self.p += 1;
            }
            if self.p < self.b.len() && self.b[self.p] == b'%' {
                while self.p < self.b.len() && self.b[self.p] != b'\n' && self.b[self.p] != b'\r' {
                    self.p += 1;
                }
            } else {
                return;
            }
        }
    }
    /// Una palabra suelta: `obj`, `R`, `true`, un número…
    pub fn palabra(&mut self) -> &'a [u8] {
        self.blancos();
        let i = self.p;
        while self.p < self.b.len() && es_normal(self.b[self.p]) {
            self.p += 1;
        }
        &self.b[i..self.p]
    }
    pub fn mira_palabra(&mut self) -> &'a [u8] {
        let p = self.p;
        let w = self.palabra();
        self.p = p;
        w
    }
    pub fn entero(&mut self) -> Option<i64> {
        let p = self.p;
        let w = self.palabra();
        match numero(w) {
            Some(Obj::Entero(i)) => Some(i),
            _ => {
                self.p = p;
                None
            }
        }
    }
    /// Lee un objeto; `None` si no hay uno válido aquí.
    pub fn objeto(&mut self) -> Option<Obj> {
        self.objeto_en(0)
    }
    fn objeto_en(&mut self, prof: u32) -> Option<Obj> {
        self.blancos();
        if self.p >= self.b.len() || prof > PROFUNDIDAD {
            return None;
        }
        match self.b[self.p] {
            b'/' => {
                self.p += 1;
                Some(Obj::Nombre(self.nombre()))
            }
            b'(' => {
                self.p += 1;
                Some(Obj::Cadena(self.literal()))
            }
            b'<' if self.b.get(self.p + 1) == Some(&b'<') => {
                self.p += 2;
                let d = self.diccionario(prof)?;
                Some(self.quizas_flujo(d))
            }
            b'<' => {
                self.p += 1;
                Some(Obj::Cadena(self.hexadecimal()))
            }
            b'[' => {
                self.p += 1;
                let mut v = Vec::new();
                loop {
                    self.blancos();
                    if self.p >= self.b.len() {
                        return Some(Obj::Lista(v));
                    }
                    if self.b[self.p] == b']' {
                        self.p += 1;
                        return Some(Obj::Lista(v));
                    }
                    match self.objeto_en(prof + 1) {
                        Some(o) => v.push(o),
                        // algo que no es un objeto dentro de la lista: se salta
                        None => {
                            if self.palabra().is_empty() {
                                self.p += 1;
                            }
                        }
                    }
                }
            }
            c if es_normal(c) => {
                let p = self.p;
                let w = self.palabra();
                match w {
                    b"true" => Some(Obj::Logico(true)),
                    b"false" => Some(Obj::Logico(false)),
                    b"null" => Some(Obj::Nulo),
                    _ => {
                        let n = numero(w);
                        if let Some(Obj::Entero(a)) = n {
                            // ¿es "n g R"?
                            let q = self.p;
                            if let Some(g) = self.entero() {
                                if self.palabra() == b"R" && (0..=u32::MAX as i64).contains(&a) && (0..=65535).contains(&g) {
                                    return Some(Obj::Ref(a as u32, g as u16));
                                }
                            }
                            self.p = q;
                        }
                        if n.is_none() {
                            self.p = p;
                        }
                        n
                    }
                }
            }
            _ => None,
        }
    }
    fn nombre(&mut self) -> Vec<u8> {
        let mut v = Vec::new();
        while self.p < self.b.len() && es_normal(self.b[self.p]) {
            let c = self.b[self.p];
            self.p += 1;
            if c == b'#' && self.p + 1 < self.b.len() {
                if let (Some(a), Some(b)) = (hex(self.b[self.p]), hex(self.b[self.p + 1])) {
                    v.push(a << 4 | b);
                    self.p += 2;
                    continue;
                }
            }
            v.push(c);
        }
        v
    }
    fn literal(&mut self) -> Vec<u8> {
        let mut v = Vec::new();
        let mut nivel = 1;
        while self.p < self.b.len() {
            let c = self.b[self.p];
            self.p += 1;
            match c {
                b'\\' => {
                    let Some(&e) = self.b.get(self.p) else { break };
                    self.p += 1;
                    match e {
                        b'n' => v.push(b'\n'),
                        b'r' => v.push(b'\r'),
                        b't' => v.push(b'\t'),
                        b'b' => v.push(8),
                        b'f' => v.push(12),
                        b'\r' => {
                            if self.b.get(self.p) == Some(&b'\n') {
                                self.p += 1;
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut n = (e - b'0') as u32;
                            for _ in 0..2 {
                                match self.b.get(self.p) {
                                    Some(&d @ b'0'..=b'7') => {
                                        n = n * 8 + (d - b'0') as u32;
                                        self.p += 1;
                                    }
                                    _ => break,
                                }
                            }
                            v.push(n as u8);
                        }
                        _ => v.push(e),
                    }
                }
                b'(' => {
                    nivel += 1;
                    v.push(c);
                }
                b')' => {
                    nivel -= 1;
                    if nivel == 0 {
                        break;
                    }
                    v.push(c);
                }
                b'\r' => {
                    v.push(b'\n');
                    if self.b.get(self.p) == Some(&b'\n') {
                        self.p += 1;
                    }
                }
                _ => v.push(c),
            }
        }
        v
    }
    fn hexadecimal(&mut self) -> Vec<u8> {
        let mut v = Vec::new();
        let mut medio: Option<u8> = None;
        while self.p < self.b.len() {
            let c = self.b[self.p];
            self.p += 1;
            if c == b'>' {
                break;
            }
            if let Some(h) = hex(c) {
                match medio.take() {
                    Some(a) => v.push(a << 4 | h),
                    None => medio = Some(h),
                }
            }
        }
        if let Some(a) = medio {
            v.push(a << 4);
        }
        v
    }
    fn diccionario(&mut self, prof: u32) -> Option<Dic> {
        let mut d = Dic::nuevo();
        loop {
            self.blancos();
            if self.p >= self.b.len() {
                return Some(d);
            }
            if self.b[self.p] == b'>' {
                self.p += if self.b.get(self.p + 1) == Some(&b'>') { 2 } else { 1 };
                return Some(d);
            }
            if self.b[self.p] != b'/' {
                // basura donde iba una clave: se salta un objeto o una palabra
                if self.objeto_en(prof + 1).is_none() && self.palabra().is_empty() {
                    self.p += 1;
                }
                continue;
            }
            self.p += 1;
            let k = self.nombre();
            self.blancos();
            if self.b.get(self.p) == Some(&b'>') {
                d.pon(&k, Obj::Nulo);
                continue;
            }
            let v = match self.objeto_en(prof + 1) {
                Some(v) => v,
                None => {
                    // una palabra desconocida como valor (pasa en PDF dañados): se toma como nulo
                    if self.palabra().is_empty() {
                        self.p += 1;
                    }
                    Obj::Nulo
                }
            };
            d.pon(&k, v);
        }
    }
    /// Después de un diccionario puede venir `stream`: entonces es un flujo. La longitud se toma de /Length si es un número
    /// y cuadra con `endstream`; si no, se busca `endstream`.
    fn quizas_flujo(&mut self, d: Dic) -> Obj {
        let p = self.p;
        if self.palabra() != b"stream" {
            self.p = p;
            return Obj::Dic(d);
        }
        if self.b.get(self.p) == Some(&b'\r') {
            self.p += 1;
        }
        if self.b.get(self.p) == Some(&b'\n') {
            self.p += 1;
        }
        let ini = self.p;
        self.inicio_flujo = ini;
        let datos = match d.entero(b"Length") {
            Some(n) if n >= 0 && cuadra(self.b, ini, n as usize) => {
                self.p = ini + n as usize;
                &self.b[ini..ini + n as usize]
            }
            _ => {
                let fin = busca(self.b, b"endstream", ini).unwrap_or(self.b.len());
                self.p = fin;
                let mut f = fin;
                if f > ini && self.b[f - 1] == b'\n' {
                    f -= 1;
                }
                if f > ini && self.b[f - 1] == b'\r' {
                    f -= 1;
                }
                &self.b[ini..f]
            }
        };
        let v = datos.to_vec();
        let q = self.p;
        if self.palabra() != b"endstream" {
            self.p = q;
        }
        Obj::Flujo(d, v)
    }
}

/// ¿Termina un flujo de `n` bytes que empieza en `ini` con `endstream`?
pub fn cuadra(b: &[u8], ini: usize, n: usize) -> bool {
    let Some(mut p) = ini.checked_add(n) else { return false };
    if p > b.len() {
        return false;
    }
    while p < b.len() && es_blanco(b[p]) {
        p += 1;
    }
    b[p..].starts_with(b"endstream")
}

pub fn busca(b: &[u8], aguja: &[u8], desde: usize) -> Option<usize> {
    if aguja.is_empty() || desde >= b.len() {
        return None;
    }
    b[desde..].windows(aguja.len()).position(|w| w == aguja).map(|i| i + desde)
}
pub fn busca_atras(b: &[u8], aguja: &[u8]) -> Option<usize> {
    b.windows(aguja.len()).rposition(|w| w == aguja)
}

/// Un número de PDF: `12`, `-3`, `+.5`, `4.`; también los que escriben mal algunos programas, como `--2`.
pub fn numero(w: &[u8]) -> Option<Obj> {
    let mut i = 0;
    let mut neg = false;
    while i < w.len() && (w[i] == b'-' || w[i] == b'+') {
        neg ^= w[i] == b'-';
        i += 1;
    }
    let mut ent: f64 = 0.0;
    let mut e: i64 = 0;
    let mut cabe = true;
    let mut cifras = 0;
    while i < w.len() && w[i].is_ascii_digit() {
        let d = (w[i] - b'0') as i64;
        ent = ent * 10.0 + d as f64;
        match e.checked_mul(10).and_then(|x| x.checked_add(d)) {
            Some(x) => e = x,
            None => cabe = false,
        }
        i += 1;
        cifras += 1;
    }
    if i == w.len() {
        if cifras == 0 {
            return None;
        }
        return Some(if cabe { Obj::Entero(if neg { -e } else { e }) } else { Obj::Real(if neg { -ent } else { ent }) });
    }
    if w[i] != b'.' {
        return None;
    }
    i += 1;
    let mut f = 0.1;
    while i < w.len() && w[i].is_ascii_digit() {
        ent += (w[i] - b'0') as f64 * f;
        f /= 10.0;
        i += 1;
        cifras += 1;
    }
    if i != w.len() || cifras == 0 {
        return None;
    }
    Some(Obj::Real(if neg { -ent } else { ent }))
}
