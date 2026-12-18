//! Lo que comparten los formatos: colores, medidas, imágenes y cómo partir un párrafo en trozos del mismo formato.
use crate::doc::*;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::format;
use ru_oficina::mates::Mates;

/// Lee una imagen (PNG, JPEG...): los puntos y su ancho y alto. La da la ventana (en Ru Flux, las de `user/lib`).
pub type LeeImagen<'a> = &'a dyn Fn(&[u8]) -> Option<(Vec<u32>, u32, u32)>;

pub fn hex(c: u32) -> String { format!("{:06X}", c & 0xFF_FFFF) }
/// `RRGGBB` o `#RRGGBB`.
pub fn color_de(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}
pub fn twips(pt: f32) -> i64 { (pt * 20.0).redondo() as i64 }
/// Un número con hasta dos decimales, sin ceros de más.
pub fn dec(v: f32) -> String {
    let c = (v * 100.0).redondo() as i64;
    let (e, f) = (c / 100, (c % 100).abs());
    let signo = if c < 0 && e == 0 { "-" } else { "" };
    if f == 0 { format!("{signo}{e}") } else if f % 10 == 0 { format!("{signo}{e}.{}", f / 10) } else { format!("{signo}{e}.{f:02}") }
}

/// Una imagen a partir del archivo: si se puede leer, con sus puntos; el tamaño, el que se pida o el suyo a 96 ppp, sin
/// pasar de `max` puntos de ancho.
pub fn imagen(datos: Vec<u8>, lee: LeeImagen, tam: Option<(f32, f32)>, max: f32) -> Imagen {
    let (px, w, h) = lee(&datos).unwrap_or((Vec::new(), 0, 0));
    let (mut ancho, mut alto) = tam.filter(|t| t.0 > 0.5 && t.1 > 0.5).unwrap_or((w as f32 * 0.75, h as f32 * 0.75));
    if ancho < 1.0 || alto < 1.0 {
        (ancho, alto) = (72.0, 72.0);
    }
    if ancho > max {
        alto = alto * max / ancho;
        ancho = max;
    }
    Imagen { datos: Rc::new(datos), px: Rc::new(px), px_ancho: w, px_alto: h, ancho, alto }
}

/// Un trozo seguido de letras con el mismo formato, o un objeto.
pub enum Trozo {
    Texto(u16, String),
    Objeto(u16, char),
}
pub fn trozos(p: &Parrafo) -> Vec<Trozo> {
    let mut v: Vec<Trozo> = Vec::new();
    for c in &p.letras {
        if objeto_de(c.c).is_some() {
            v.push(Trozo::Objeto(c.f, c.c));
            continue;
        }
        match v.last_mut() {
            Some(Trozo::Texto(f, t)) if *f == c.f => t.push(c.c),
            _ => v.push(Trozo::Texto(c.f, c.c.into())),
        }
    }
    v
}

/// Los párrafos de cada tabla: (primero, último + 1, filas, columnas).
pub fn tabla_en(ps: &[Parrafo], i: usize) -> (usize, usize, usize) {
    let t = ps[i].celda.map_or(0, |c| c.tabla);
    let mut b = i;
    while b < ps.len() && ps[b].celda.is_some_and(|c| c.tabla == t) {
        b += 1;
    }
    let filas = ps[i..b].iter().filter_map(|p| p.celda.map(|c| c.fila as usize)).max().unwrap_or(0) + 1;
    let cols = ps[i..b].iter().filter_map(|p| p.celda.map(|c| c.col as usize)).max().unwrap_or(0) + 1;
    (b, filas, cols)
}

/// El texto de un objeto cuando se escribe como texto (número de página, campos...).
pub fn texto_objeto(o: &Objeto) -> String {
    match o {
        Objeto::Campo(k) => match k.tipo {
            TipoCampo::Casilla | TipoCampo::Opcion => (if k.marcada { "\u{2612}" } else { "\u{2610}" }).into(),
            TipoCampo::Firma => "______________________".into(),
            _ if k.valor.is_empty() => "__________".into(),
            _ => k.valor.clone(),
        },
        Objeto::Pagina => "1".into(),
        Objeto::Paginas => "1".into(),
        _ => String::new(),
    }
}
