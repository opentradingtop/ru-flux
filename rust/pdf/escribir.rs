//! Escribir objetos de PDF y guardar los cambios como "actualización incremental": se añaden al final del archivo, con su
//! propia tabla de referencias que apunta a la anterior. El original queda intacto dentro, byte a byte, como hace Acrobat
//! al rellenar o firmar: así no se estropea nada que Ru Flux no entienda, y una firma con certificado anterior sigue valiendo.
use crate::documento::{Documento, Lugar};
use crate::objeto::{es_delimitador, Dic, Obj};
use alloc::vec::Vec;

/// Un número con hasta 4 decimales, sin ceros de sobra: `12`, `0.5`, `-3.1416`.
pub fn num(b: &mut Vec<u8>, v: f64) {
    let v = if v.is_finite() { v } else { 0.0 };
    let neg = v < 0.0;
    let m = (if neg { -v } else { v }) * 10000.0 + 0.5;
    let m = if m >= 9.0e18 { 9.0e18 } else { m } as u64;
    let (ent, mut dec) = (m / 10000, m % 10000);
    if neg && m > 0 {
        b.push(b'-');
    }
    entero(b, ent as i64);
    if dec > 0 {
        b.push(b'.');
        let mut cifras = 4;
        while dec % 10 == 0 {
            dec /= 10;
            cifras -= 1;
        }
        let mut t = [b'0'; 4];
        for i in (0..cifras).rev() {
            t[i] = b'0' + (dec % 10) as u8;
            dec /= 10;
        }
        b.extend_from_slice(&t[..cifras]);
    }
}

pub fn entero(b: &mut Vec<u8>, v: i64) {
    if v < 0 {
        b.push(b'-');
    }
    let mut u = v.unsigned_abs();
    let mut t = [0u8; 20];
    let mut i = t.len();
    loop {
        i -= 1;
        t[i] = b'0' + (u % 10) as u8;
        u /= 10;
        if u == 0 {
            break;
        }
    }
    b.extend_from_slice(&t[i..]);
}

fn nombre(b: &mut Vec<u8>, n: &[u8]) {
    b.push(b'/');
    for &c in n {
        if c <= 32 || c >= 127 || c == b'#' || es_delimitador(c) {
            b.push(b'#');
            b.push(b"0123456789ABCDEF"[(c >> 4) as usize]);
            b.push(b"0123456789ABCDEF"[(c & 15) as usize]);
        } else {
            b.push(c);
        }
    }
}

fn cadena(b: &mut Vec<u8>, s: &[u8]) {
    // con bytes raros (UTF-16, binario), en hexadecimal: no hay que pensar en finales de línea
    if s.iter().any(|&c| c < 32 || c >= 127) {
        b.push(b'<');
        for &c in s {
            b.push(b"0123456789ABCDEF"[(c >> 4) as usize]);
            b.push(b"0123456789ABCDEF"[(c & 15) as usize]);
        }
        b.push(b'>');
        return;
    }
    b.push(b'(');
    for &c in s {
        if c == b'(' || c == b')' || c == b'\\' {
            b.push(b'\\');
        }
        b.push(c);
    }
    b.push(b')');
}

pub fn escribe(b: &mut Vec<u8>, o: &Obj) {
    match o {
        Obj::Nulo => b.extend_from_slice(b"null"),
        Obj::Logico(x) => b.extend_from_slice(if *x { b"true" } else { b"false" }),
        Obj::Entero(i) => entero(b, *i),
        Obj::Real(r) => num(b, *r),
        Obj::Cadena(s) => cadena(b, s),
        Obj::Nombre(n) => nombre(b, n),
        Obj::Lista(l) => {
            b.push(b'[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    b.push(b' ');
                }
                escribe(b, x);
            }
            b.push(b']');
        }
        Obj::Dic(d) => dic(b, d),
        Obj::Ref(n, g) => {
            entero(b, *n as i64);
            b.push(b' ');
            entero(b, *g as i64);
            b.extend_from_slice(b" R");
        }
        Obj::Flujo(d, datos) => {
            let mut d = d.clone();
            d.pon(b"Length", Obj::Entero(datos.len() as i64));
            dic(b, &d);
            b.extend_from_slice(b"\nstream\n");
            b.extend_from_slice(datos);
            b.extend_from_slice(b"\nendstream");
        }
    }
}

fn dic(b: &mut Vec<u8>, d: &Dic) {
    b.extend_from_slice(b"<<");
    for (k, v) in &d.0 {
        nombre(b, k);
        b.push(b' ');
        escribe(b, v);
    }
    b.extend_from_slice(b">>");
}

/// Una fila de la tabla de referencias: dónde está el objeto.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fila {
    Libre,
    Archivo(usize, u16),
    Flujo(u32, u32),
}

/// El archivo entero: el original y, si hay cambios, la actualización al final. Si las tablas del original estaban rotas,
/// la nueva tabla lo recoge todo (vale aunque la anterior esté mal).
pub fn guarda(doc: &mut Documento) -> Vec<u8> {
    let mut b = doc.datos.clone();
    if doc.cambios.is_empty() {
        return b;
    }
    if !b.ends_with(b"\n") && !b.ends_with(b"\r") {
        b.push(b'\n');
    }
    let cambios: Vec<(u32, Obj)> = doc.cambios.iter().map(|(n, o)| (*n, o.clone())).collect();
    let mut filas: Vec<(u32, Fila)> = Vec::new();
    for (n, o) in &cambios {
        let g = doc.generacion(*n);
        filas.push((*n, Fila::Archivo(b.len(), g)));
        entero(&mut b, *n as i64);
        b.push(b' ');
        entero(&mut b, g as i64);
        b.extend_from_slice(b" obj\n");
        escribe(&mut b, o);
        b.extend_from_slice(b"\nendobj\n");
    }
    let mut t = Dic::nuevo();
    for k in [&b"Root"[..], b"Info", b"ID", b"Encrypt"] {
        if let Some(v) = doc.trailer.get(k) {
            t.pon(k, v.clone());
        }
    }
    let previa = if doc.rehecho { None } else { Some(doc.ultima_tabla as i64) };
    match previa {
        Some(p) => t.pon(b"Prev", Obj::Entero(p)),
        None => {
            filas.push((0, Fila::Libre));
            for (n, l) in doc.lugares_todos() {
                if !doc.cambios.contains_key(&n) && n > 0 {
                    match l {
                        Lugar::Archivo(p, g) => filas.push((n, Fila::Archivo(p, g))),
                        Lugar::Flujo(s, i) => filas.push((n, Fila::Flujo(s, i))),
                        Lugar::Libre => {}
                    }
                }
            }
        }
    }
    let en_flujo = doc.tabla_en_flujo || filas.iter().any(|f| matches!(f.1, Fila::Flujo(..)));
    let pos = b.len();
    if en_flujo {
        // tabla en flujo, como las de PDF 1.5: números de 1, 4 y 2 bytes, sin comprimir
        let n = doc.siguiente;
        filas.push((n, Fila::Archivo(pos, 0)));
        filas.sort();
        let mut indice = Vec::new();
        let mut datos = Vec::new();
        for tramo in tramos(&filas) {
            indice.push(Obj::Entero(tramo[0].0 as i64));
            indice.push(Obj::Entero(tramo.len() as i64));
            for &(_, f) in tramo {
                let (tipo, a, g) = match f {
                    Fila::Libre => (0u8, 0u32, 65535u16),
                    Fila::Archivo(p, g) => (1, p as u32, g),
                    Fila::Flujo(s, i) => (2, s, i as u16),
                };
                datos.push(tipo);
                datos.extend_from_slice(&a.to_be_bytes());
                datos.extend_from_slice(&g.to_be_bytes());
            }
        }
        t.pon(b"Type", Obj::nombre(b"XRef"));
        t.pon(b"Size", Obj::Entero(n as i64 + 1));
        t.pon(b"W", Obj::Lista(alloc::vec![Obj::Entero(1), Obj::Entero(4), Obj::Entero(2)]));
        t.pon(b"Index", Obj::Lista(indice));
        entero(&mut b, n as i64);
        b.extend_from_slice(b" 0 obj\n");
        escribe(&mut b, &Obj::Flujo(t, datos));
        b.extend_from_slice(b"\nendobj\n");
    } else {
        filas.sort();
        b.extend_from_slice(b"xref\n");
        for tramo in tramos(&filas) {
            entero(&mut b, tramo[0].0 as i64);
            b.push(b' ');
            entero(&mut b, tramo.len() as i64);
            b.push(b'\n');
            for &(_, f) in tramo {
                let (p, g, tipo) = match f {
                    Fila::Archivo(p, g) => (p, g, b'n'),
                    _ => (0, 65535, b'f'),
                };
                ceros(&mut b, p as i64, 10);
                b.push(b' ');
                ceros(&mut b, g as i64, 5);
                b.push(b' ');
                b.push(tipo);
                b.extend_from_slice(b"\r\n");
            }
        }
        t.pon(b"Size", Obj::Entero(doc.siguiente as i64));
        b.extend_from_slice(b"trailer\n");
        escribe(&mut b, &Obj::Dic(t));
        b.push(b'\n');
    }
    b.extend_from_slice(b"startxref\n");
    entero(&mut b, pos as i64);
    b.extend_from_slice(b"\n%%EOF\n");
    b
}

fn ceros(b: &mut Vec<u8>, v: i64, cifras: usize) {
    let mut l = Vec::new();
    entero(&mut l, v);
    for _ in l.len()..cifras {
        b.push(b'0');
    }
    b.extend_from_slice(&l);
}

/// Trozos de números seguidos: cada uno es una sección de la tabla.
fn tramos<T>(s: &[(u32, T)]) -> Vec<&[(u32, T)]> {
    let mut v = Vec::new();
    let mut ini = 0;
    for i in 1..=s.len() {
        if i == s.len() || s[i].0 != s[i - 1].0 + 1 {
            if i > ini {
                v.push(&s[ini..i]);
            }
            ini = i;
        }
    }
    v
}
