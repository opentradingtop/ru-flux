//! Letras: las del sistema, las que trae la propia app (@font-face con los datos dentro) y los emojis en color. Elige con qué
//! letra se escribe cada carácter, mide el texto y guarda los glifos ya dibujados.
use crate::base::*;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use ru_oficina::dibujo::{Mapa, dibuja};
use ru_oficina::ttf::{Letra, Trazo};

pub struct Fuente {
    pub l: Letra,
    pub nombre: String,
    pub peso: u16,
    pub cursiva: bool,
    pub propia: bool,
    ascii: [(u16, f32); 128],
    color: Option<Capas>,
    ligas: BTreeMap<u16, Vec<(Vec<u16>, u16)>>,
}
/// Glifos en color: cada uno es una pila de glifos de un solo color.
struct Capas {
    base: BTreeMap<u16, (u16, u16)>,
    capas: Vec<(u16, Color)>,
}
/// Las letras con que se escribe un texto, por orden de preferencia.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Cara {
    pub f: Vec<u16>,
    pub negrita: bool,
}
#[derive(Default)]
pub struct Fuentes {
    pub v: Vec<Fuente>,
    caras: BTreeMap<(Rc<[Rc<str>]>, u16, bool), Rc<Cara>>,
    glifos: BTreeMap<(u16, u32, u16, u8, bool), Rc<Mapa>>,
    peso_glifos: usize,
    lejos: BTreeMap<(usize, char), (u16, u32)>,
}
fn u16_(d: &[u8], i: usize) -> usize { d.get(i..i + 2).map_or(0, |b| (b[0] as usize) << 8 | b[1] as usize) }
fn u32_(d: &[u8], i: usize) -> usize { u16_(d, i) << 16 | u16_(d, i + 2) }
fn tabla(d: &[u8], n: &[u8; 4]) -> Option<usize> {
    (0..u16_(d, 4)).map(|i| 12 + i * 16).find(|o| d.get(*o..*o + 4) == Some(n)).map(|o| u32_(d, o + 8))
}
fn capas(d: &[u8]) -> Option<Capas> {
    let (c, p) = (tabla(d, b"COLR")?, tabla(d, b"CPAL")?);
    let (nb, ob, ol, nl) = (u16_(d, c + 2), u32_(d, c + 4), u32_(d, c + 8), u16_(d, c + 12));
    let (oc, prim) = (u32_(d, p + 8), u16_(d, p + 12));
    let base = (0..nb).map(|i| c + ob + i * 6).map(|o| (u16_(d, o) as u16, (u16_(d, o + 2) as u16, u16_(d, o + 4) as u16))).collect();
    let capas = (0..nl).map(|i| c + ol + i * 4).map(|o| {
        let q = u16_(d, o + 2);
        let b = p + oc + (prim + q) * 4;
        let col = if q == 0xffff { NEGRO } else { d.get(b..b + 4).map_or(NEGRO, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) };
        (u16_(d, o) as u16, col)
    }).collect();
    Some(Capas { base, capas })
}
/// Ligaduras (GSUB de tipo 4): las usan las banderas y los emojis compuestos.
fn ligas(d: &[u8]) -> BTreeMap<u16, Vec<(Vec<u16>, u16)>> {
    let mut r: BTreeMap<u16, Vec<(Vec<u16>, u16)>> = BTreeMap::new();
    let Some(g) = tabla(d, b"GSUB") else { return r };
    let ll = g + u16_(d, g + 8);
    for i in 0..u16_(d, ll) {
        let l = ll + u16_(d, ll + 2 + i * 2);
        let tipo = u16_(d, l);
        for j in 0..u16_(d, l + 4) {
            let mut s = l + u16_(d, l + 6 + j * 2);
            let mut t = tipo;
            if t == 7 {
                t = u16_(d, s + 2);
                s += u32_(d, s + 4);
            }
            if t != 4 {
                continue;
            }
            let cob = s + u16_(d, s + 2);
            let mut primeros: Vec<u16> = Vec::new();
            if u16_(d, cob) == 1 {
                primeros.extend((0..u16_(d, cob + 2)).map(|k| u16_(d, cob + 4 + k * 2) as u16));
            } else {
                for k in 0..u16_(d, cob + 2) {
                    let o = cob + 4 + k * 6;
                    primeros.extend(u16_(d, o) as u16..=u16_(d, o + 2) as u16);
                }
            }
            for k in 0..u16_(d, s + 4).min(primeros.len()) {
                let c = s + u16_(d, s + 6 + k * 2);
                for m in 0..u16_(d, c) {
                    let x = c + u16_(d, c + 2 + m * 2);
                    let n = u16_(d, x + 2);
                    r.entry(primeros[k]).or_default().push(((1..n).map(|q| u16_(d, x + 2 + q * 2) as u16).collect(), u16_(d, x) as u16));
                }
            }
        }
    }
    r.values_mut().for_each(|v| v.sort_by_key(|x| core::cmp::Reverse(x.0.len())));
    r
}
/// Los caracteres antiguos que por defecto se ven como emoji.
fn emoji(c: char) -> bool {
    let c = c as u32;
    c >= 0x1f000 && !(0x1f650..0x1f680).contains(&c) && !(0x1f780..0x1f7e0).contains(&c) && !(0x1f800..0x1f900).contains(&c)
        || matches!(c, 0x231a | 0x231b | 0x23e9..=0x23ec | 0x23f0 | 0x23f3 | 0x25fd | 0x25fe | 0x2614 | 0x2615 | 0x2648..=0x2653 | 0x267f | 0x2693
            | 0x26a1 | 0x26aa | 0x26ab | 0x26bd | 0x26be | 0x26c4 | 0x26c5 | 0x26ce | 0x26d4 | 0x26ea | 0x26f2 | 0x26f3 | 0x26f5 | 0x26fa | 0x26fd
            | 0x2705 | 0x270a | 0x270b | 0x2728 | 0x274c | 0x274e | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b | 0x2b1c | 0x2b50 | 0x2b55)
}
/// Un carácter ya resuelto: letra, glifo, cuánto avanza (en partes del cuerpo) y cuántos caracteres más se lleva.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Signo {
    pub f: u16,
    pub g: u32,
    pub av: f32,
    pub mas: u8,
}

impl Fuentes {
    pub fn pon(&mut self, nombre: &str, peso: u16, cursiva: bool, propia: bool, datos: Vec<u8>) -> bool {
        let Some(l) = Letra::abre(datos) else { return false };
        let mut ascii = [(0u16, 0.0f32); 128];
        for (i, a) in ascii.iter_mut().enumerate().skip(32) {
            let g = l.glifo(i as u8 as char);
            *a = (g as u16, l.avance(g) / l.unidades);
        }
        let color = capas(l.datos());
        let ligas = if color.is_some() { ligas(l.datos()) } else { BTreeMap::new() };
        self.v.push(Fuente { l, nombre: nombre.to_ascii_lowercase(), peso, cursiva, propia, ascii, color, ligas });
        self.caras.clear();
        self.lejos.clear();
        true
    }
    pub fn vacia_propias(&mut self) {
        self.v.retain(|f| !f.propia);
        self.caras.clear();
        self.lejos.clear();
        self.glifos.clear();
    }
    fn mejor(&self, nombre: &str, peso: u16, cursiva: bool) -> Option<u16> {
        self.v.iter().enumerate().filter(|(_, f)| f.nombre == nombre).min_by_key(|(_, f)| {
            // como CSS: si se pide fina, antes las más finas; si se pide gruesa, antes las más gruesas
            let d = f.peso as i32 - peso as i32;
            let lado = if peso >= 600 && d < 0 || peso < 500 && d > 0 { 1000 } else { 0 };
            d.abs() + lado + if f.cursiva != cursiva { 5000 } else { 0 }
        }).map(|(i, _)| i as u16)
    }
    /// Las letras para una lista de familias de CSS, con su grosor e inclinación.
    pub fn cara(&mut self, fam: &Rc<[Rc<str>]>, peso: u16, cursiva: bool) -> Rc<Cara> {
        let clave = (fam.clone(), peso, cursiva);
        if let Some(c) = self.caras.get(&clave) {
            return c.clone();
        }
        let mut f: Vec<u16> = Vec::new();
        let mut mete = |i: Option<u16>| if let Some(i) = i && !f.contains(&i) { f.push(i) };
        let mut mono = false;
        for n in fam.iter() {
            let n = n.to_ascii_lowercase();
            if let Some(i) = self.mejor(&n, peso, cursiva) {
                mete(Some(i));
                continue;
            }
            let g = if ["mono", "courier", "consol", "menlo", "fira code", "hack"].iter().any(|x| n.contains(x)) {
                mono = true;
                "mono"
            } else if n == "serif" || ["georgia", "times", "garamond", "palatino", "cambria", "playfair", "merriweather", "lora", "ui-serif", "baskerville", "crimson", "newsreader", "fraunces", "source serif"].iter().any(|x| n.contains(x)) {
                "serif"
            } else if ["sans-serif", "system-ui", "arial", "helvetica", "segoe ui", "roboto", "inter", "-apple-system", "ui-sans-serif", "verdana", "tahoma"].contains(&&*n) {
                "sans"
            } else {
                continue;
            };
            mete(self.mejor(g, peso, cursiva));
        }
        mete(self.mejor(if mono { "mono" } else { "sans" }, peso, cursiva));
        for r in ["simbolos", "signos", "emoji", "sans"] {
            mete(self.mejor(r, 400, false));
        }
        let negrita = f.first().and_then(|i| self.v.get(*i as usize)).is_some_and(|x| peso >= 600 && x.peso < 600);
        let c = Rc::new(Cara { f, negrita });
        self.caras.insert(clave, c.clone());
        c
    }
    /// La cara ya resuelta antes, sin cambiar nada.
    pub fn ya(&self, fam: &Rc<[Rc<str>]>, peso: u16, cursiva: bool) -> Option<Rc<Cara>> { self.caras.get(&(fam.clone(), peso, cursiva)).cloned() }
    /// El primer carácter de `t` con su letra y su glifo.
    pub fn signo(&mut self, cara: &Rc<Cara>, t: &str) -> Signo {
        let mut it = t.chars();
        let c = it.next().unwrap_or(' ');
        let prim = cara.f.first().copied().unwrap_or(0);
        if (c as u32) < 128 {
            let Some(f) = self.v.get(prim as usize) else { return Signo { f: 0, g: 0, av: 0.5, mas: 0 } };
            let (g, av) = f.ascii[c as usize & 127];
            if g != 0 || c < ' ' {
                return Signo { f: prim, g: g as u32, av, mas: 0 };
            }
        }
        if matches!(c, '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}' | '\u{2060}' | '\u{feff}' | '\u{ad}' | '\u{300}'..='\u{36f}' | '\u{20e3}') {
            return Signo { f: prim, g: 0, av: 0.0, mas: 0 };
        }
        let sig = it.next().unwrap_or(' ');
        let quiere = emoji(c) && sig != '\u{fe0e}' || sig == '\u{fe0f}';
        let clave = (Rc::as_ptr(cara) as usize ^ if quiere { 1 } else { 0 }, c);
        let (f, g) = match self.lejos.get(&clave) {
            Some(x) => *x,
            None => {
                let c2 = match c {
                    '\u{a0}' | '\u{202f}' | '\u{2002}'..='\u{200a}' => ' ',
                    '\u{2011}' => '-',
                    _ => c,
                };
                let mut r = (prim, 0);
                let em = |f: &Fuente| f.color.is_some();
                if quiere && let Some((i, g)) = cara.f.iter().filter(|i| em(&self.v[**i as usize])).map(|i| (*i, self.v[*i as usize].l.glifo(c2))).find(|x| x.1 != 0) {
                    r = (i, g);
                } else if let Some((i, g)) = cara.f.iter().filter_map(|i| Some((*i, self.v.get(*i as usize)?.l.glifo(c2)))).find(|x| x.1 != 0) {
                    r = (i, g);
                }
                self.lejos.insert(clave, r);
                r
            }
        };
        let Some(fu) = self.v.get(f as usize) else { return Signo { f, g, av: 0.5, mas: 0 } };
        let (mut g, mut mas) = (g, 0u8);
        if fu.color.is_some() && g != 0 {
            // banderas, tonos de piel y emojis compuestos
            let mut sigs: Vec<(u16, u8)> = Vec::new();
            for (k, x) in t.chars().skip(1).take(9).enumerate() {
                if x == '\u{fe0f}' {
                    continue;
                }
                let q = fu.l.glifo(x);
                if q == 0 {
                    break;
                }
                sigs.push((q as u16, k as u8 + 1));
            }
            if let Some(l) = fu.ligas.get(&(g as u16)) && let Some((n, r)) = l.iter().find(|(n, _)| n.len() <= sigs.len() && n.iter().zip(&sigs).all(|(a, b)| *a == b.0)) {
                g = *r as u32;
                mas = if n.is_empty() { 0 } else { sigs[n.len() - 1].1 };
            }
        }
        Signo { f, g, av: if g == 0 && c.is_whitespace() { 0.25 } else { fu.l.avance(g) / fu.l.unidades }, mas }
    }
    /// Lo que mide un texto a `tam` puntos, con `sep` puntos más tras cada letra.
    pub fn ancho(&mut self, cara: &Rc<Cara>, t: &str, tam: f32, sep: f32) -> f32 {
        let mut s = 0.0;
        let b = t.as_bytes();
        let prim = cara.f.first().copied().unwrap_or(0) as usize;
        let mut i = 0;
        while i < b.len() {
            if b[i] < 128 && let Some(f) = self.v.get(prim) && f.ascii[b[i] as usize].0 != 0 {
                s += f.ascii[b[i] as usize].1 * tam + sep;
                i += 1;
                continue;
            }
            let x = self.signo(cara, &t[i..]);
            if x.av > 0.0 {
                s += x.av * tam + sep;
            }
            let mut n = t[i..].chars();
            i += n.by_ref().take(1 + x.mas as usize).map(|c| c.len_utf8()).sum::<usize>();
        }
        s
    }
    /// Cuánto sube, cuánto baja y lo que mide una línea normal.
    pub fn medidas(&self, cara: &Cara, tam: f32) -> (f32, f32, f32) {
        match cara.f.first().and_then(|i| self.v.get(*i as usize)) {
            Some(f) => {
                let k = tam / f.l.unidades;
                (f.l.sube * k, -f.l.baja * k, (f.l.sube - f.l.baja + f.l.entre.max(0.0)) * k)
            }
            None => (tam * 0.9, tam * 0.25, tam * 1.15),
        }
    }
    /// Lo que sube una x minúscula, más o menos.
    pub fn alto_x(&self, cara: &Cara, tam: f32) -> f32 {
        cara.f.first().and_then(|i| self.v.get(*i as usize)).and_then(|f| f.l.caja(f.l.glifo('x')).map(|c| c[3] / f.l.unidades * tam)).unwrap_or(tam * 0.5)
    }
    pub fn capas_de(&self, f: u16, g: u32) -> Option<&[(u16, Color)]> {
        let c = self.v.get(f as usize)?.color.as_ref()?;
        let (a, n) = c.base.get(&(g as u16))?;
        c.capas.get(*a as usize..*a as usize + *n as usize)
    }
    pub fn contorno(&self, f: u16, g: u32) -> (Vec<Trazo>, f32) { self.v.get(f as usize).map_or((Vec::new(), 1.0), |x| (x.l.contorno(g), x.l.unidades)) }
    /// El glifo ya dibujado a `px` puntos de cuerpo, corrido `sub` cuartos de punto.
    pub fn glifo(&mut self, f: u16, g: u32, px: f32, sub: u8, negrita: bool) -> Rc<Mapa> {
        let clave = (f, g, (px * 4.0 + 0.5) as u16, sub, negrita);
        if let Some(m) = self.glifos.get(&clave) {
            return m.clone();
        }
        if self.peso_glifos > 24 << 20 {
            self.glifos.clear();
            self.peso_glifos = 0;
        }
        let (t, u) = self.contorno(f, g);
        let mut m = dibuja(&t, clave.2 as f32 / 4.0 / u, sub as f32 / 4.0);
        if negrita && m.ancho > 0 {
            // la letra no trae negrita: se engorda corriéndola un poco
            let e = (px / 22.0).max(0.6);
            let (n, fr) = (e as usize, e - e as usize as f32);
            let w = m.ancho + n + 1;
            let mut a = alloc::vec![0u8; w * m.alto];
            for y in 0..m.alto {
                let s = &m.a[y * m.ancho..(y + 1) * m.ancho];
                for (x, v) in s.iter().enumerate() {
                    for k in 0..=n {
                        let p = &mut a[y * w + x + k];
                        *p = (*p).max(*v);
                    }
                    let p = &mut a[y * w + x + n + 1];
                    *p = (*p).max((*v as f32 * fr) as u8);
                }
            }
            m = Mapa { ancho: w, a, ..m };
        }
        self.peso_glifos += m.a.len() + 64;
        let m = Rc::new(m);
        self.glifos.insert(clave, m.clone());
        m
    }
}
