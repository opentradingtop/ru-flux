//! Tarjetas vCard (RFC 2426 y 6350, y las 2.1 de los móviles viejos): lo que exportan Android, iPhone, Google, Outlook y WhatsApp.
//! Se guarda en vCard 3.0, que lo leen todos. Lo que no se entiende de una tarjeta se conserva y se vuelve a escribir tal cual.
use crate::libreta::{Contacto, Fecha, Tipo};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn de_b64(s: &str) -> Vec<u8> {
    let (mut o, mut a, mut n) = (Vec::new(), 0u32, 0);
    for v in s.bytes().filter_map(|b| B64.iter().position(|&x| x == b)) { a = a << 6 | v as u32; n += 6; if n >= 8 { n -= 8; o.push((a >> n) as u8); } }
    o
}
fn a_b64(b: &[u8]) -> String {
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for t in b.chunks(3) {
        let v = (t[0] as u32) << 16 | (*t.get(1).unwrap_or(&0) as u32) << 8 | *t.get(2).unwrap_or(&0) as u32;
        for k in 0..4 { o.push(if k > t.len() { '=' } else { B64[(v >> (18 - 6 * k) & 63) as usize] as char }); }
    }
    o
}
/// Los bytes del archivo, en texto: UTF-8, UTF-16 con marca, o si no, letra a letra (Windows de antes).
pub fn a_texto(b: &[u8]) -> String {
    match b {
        [0xFF, 0xFE, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xFE, 0xFF, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => core::str::from_utf8(b).map_or_else(|_| b.iter().map(|&c| c as char).collect(), Into::into),
    }
}
/// Una línea: nombre en mayúsculas, sus parámetros y el valor sin descifrar del todo.
struct Linea<'a> { cruda: &'a str, grupo: &'a str, nombre: String, params: Vec<String>, valor: String }
fn quita_barras(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut i = s.chars();
    while let Some(c) = i.next() { if c == '\\' { match i.next() { Some('n' | 'N') => o.push('\n'), Some(c) => o.push(c), None => {} } } else { o.push(c); } }
    o
}
fn pon_barras(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() { match c { '\\' | ',' | ';' => { o.push('\\'); o.push(c); } '\n' => o.push_str("\\n"), '\r' => {} c => o.push(c) } }
    o
}
/// Las partes de un valor con puntos y coma (N, ADR, ORG).
fn partes(s: &str) -> Vec<String> {
    let (mut o, mut a, mut barra) = (Vec::new(), String::new(), false);
    for c in s.chars() { if barra { a.push('\\'); a.push(c); barra = false; } else if c == '\\' { barra = true; } else if c == ';' { o.push(quita_barras(&core::mem::take(&mut a)).trim().into()); } else { a.push(c); } }
    o.push(quita_barras(&a).trim().into());
    o
}
fn linea(l: &str) -> Option<Linea<'_>> {
    let mut comillas = false;
    let p = l.char_indices().find(|&(_, c)| { if c == '"' { comillas = !comillas; } c == ':' && !comillas })?.0;
    let (cab, valor) = (&l[..p], &l[p + 1..]);
    let mut c = cab.split(';');
    let n = c.next()?.trim();
    let (grupo, n) = n.split_once('.').unwrap_or(("", n));
    let params: Vec<String> = c.map(|p| p.trim().replace('"', "").to_uppercase()).collect();
    let mut valor: String = valor.into();
    if params.iter().any(|p| p.contains("QUOTED-PRINTABLE")) {
        let (b, mut o, mut i) = (valor.as_bytes(), Vec::new(), 0);
        while i < b.len() {
            let h = |k: usize| b.get(i + k).and_then(|c| (*c as char).to_digit(16));
            if b[i] == b'=' && let (Some(a), Some(z)) = (h(1), h(2)) { o.push((a * 16 + z) as u8); i += 3; } else { o.push(b[i]); i += 1; }
        }
        valor = a_texto(&o).replace("\r\n", "\n").replace('\n', "\\n");
    }
    Some(Linea { cruda: l, grupo, nombre: n.to_uppercase(), params, valor })
}
/// Deshace los dobleces: las líneas que siguen en la de abajo.
fn alisa(t: &str) -> Vec<String> {
    let mut o: Vec<String> = Vec::new();
    let mut qp = false;
    for l in t.split('\n') {
        let l = l.strip_suffix('\r').unwrap_or(l);
        if qp && let Some(u) = o.last_mut() { u.pop(); u.push_str(l); }
        else if let (Some(r), Some(u)) = (l.strip_prefix([' ', '\t']), o.last_mut()) { u.push_str(r); }
        else { o.push(l.into()); }
        qp = o.last().is_some_and(|u| u.ends_with('=') && u.split(':').next().unwrap_or("").to_uppercase().contains("QUOTED-PRINTABLE"));
    }
    o
}
fn fecha(s: &str) -> Option<Fecha> {
    let s = s.split('T').next()?.trim();
    let n: Vec<u32> = s.bytes().filter(u8::is_ascii_digit).map(|c| (c - b'0') as u32).collect();
    let (a, md) = if s.starts_with("--") { (0, &n[..]) } else { (n.get(..4)?.iter().fold(0, |a, b| a * 10 + b), n.get(4..)?) };
    let (m, d) = (md.first()? * 10 + md.get(1)?, md.get(2)? * 10 + md.get(3)?);
    // el iPhone pone 1604 cuando no se sabe el año
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some(Fecha { ano: if a == 1604 { 0 } else { a }, mes: m, dia: d })
}
fn tipo(p: &[String]) -> Tipo {
    let hay = |s: &str| p.iter().any(|p| p.strip_prefix("TYPE=").unwrap_or(p).split(',').any(|x| x == s));
    if hay("CELL") || hay("IPHONE") { Tipo::Movil } else if hay("FAX") { Tipo::Fax } else if hay("WORK") { Tipo::Trabajo } else if hay("HOME") { Tipo::Casa } else { Tipo::Otro }
}
/// Todas las tarjetas de un archivo.
pub fn lee(t: &str) -> Vec<Contacto> {
    let (mut o, mut c, mut hondo) = (Vec::new(), None::<Contacto>, 0);
    let mut grupos: Vec<String> = Vec::new();
    for l in alisa(t.strip_prefix('\u{FEFF}').unwrap_or(t)) {
        let Some(l) = linea(&l) else { continue };
        let v = || quita_barras(&l.valor).trim().to_string();
        match (l.nombre.as_str(), &mut c) {
            ("BEGIN", None) if l.valor.trim().eq_ignore_ascii_case("VCARD") => { c = Some(Contacto::default()); grupos.clear(); hondo = 0; }
            ("BEGIN", Some(c)) => { hondo += 1; c.otras.push(l.cruda.into()); }
            ("END", Some(c)) if hondo > 0 => { hondo -= 1; c.otras.push(l.cruda.into()); }
            ("END", Some(_)) => {
                let Some(mut x) = c.take() else { continue };
                // los letreros que el iPhone pone a lo que ya se ha leído
                x.otras.retain(|o| !o.split_once('.').is_some_and(|(g, r)| r.to_uppercase().starts_with("X-ABLABEL") && grupos.iter().any(|x| x == g)));
                if x.nombre.is_empty() { x.nombre = [&x.empresa, x.telefonos.first().map_or(&x.empresa, |t| &t.1), x.correos.first().unwrap_or(&x.empresa)].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_default(); }
                if x.partido == parte(&x.nombre) || x.partido.bytes().all(|b| b == b';') { x.partido.clear(); }
                if x.senas == format!(";;{};;;;", pon_barras(&x.direccion)) { x.senas.clear(); }
                if !x.nombre.is_empty() { o.push(x); }
            }
            (_, None) => {}
            (n, Some(c)) => {
                let mut mia = true;
                match n {
                    _ if hondo > 0 => mia = false,
                    "VERSION" | "PRODID" | "REV" => {}
                    "FN" => c.nombre = v(),
                    "N" => {
                        let p = partes(&l.valor);
                        let g = |i: usize| p.get(i).cloned().unwrap_or_default();
                        let s = [g(3), g(1), g(2), g(0), g(4)].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
                        if c.nombre.is_empty() { c.nombre = s; }
                        c.partido = p.iter().map(|p| pon_barras(p)).collect::<Vec<_>>().join(";");
                    }
                    "TEL" => { let s = v(); let s = s.strip_prefix("tel:").unwrap_or(&s); if !s.is_empty() && !c.telefonos.iter().any(|t| t.1 == s) { c.telefonos.push((tipo(&l.params), s.into())); } }
                    "EMAIL" => { let s = v(); if !s.is_empty() && !c.correos.iter().any(|t| t.eq_ignore_ascii_case(&s)) { c.correos.push(s); } }
                    "ORG" if c.empresa.is_empty() => c.empresa = partes(&l.valor).into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
                    "ADR" if c.direccion.is_empty() => {
                        // la calle va delante del número, el piso y lo demás; el código postal, delante de la ciudad
                        let p = partes(&l.valor);
                        let g = |i: usize| p.get(i).map(|s| s.replace('\n', ", ")).unwrap_or_default();
                        c.direccion = [g(2), g(1), g(0), [g(5), g(3)].join(" ").trim().into(), g(4), g(6)].into_iter().filter(|s: &String| !s.is_empty()).collect::<Vec<_>>().join(", ");
                        c.senas = p.iter().map(|p| pon_barras(p)).collect::<Vec<_>>().join(";");
                    }
                    "BDAY" if c.cumple.is_none() => { c.cumple = fecha(&l.valor); mia = c.cumple.is_some(); }
                    "NOTE" if c.notas.is_empty() => c.notas = v(),
                    "UID" if c.uid.is_empty() => c.uid = v(),
                    "PHOTO" if c.foto.is_empty() && (l.params.iter().any(|p| p == "ENCODING=B" || p == "ENCODING=BASE64" || p == "BASE64") || l.valor.starts_with("data:")) => { c.foto = de_b64(l.valor.split_once(',').map_or(l.valor.as_str(), |x| x.1)); }
                    "X-RUFLUX-RED" => c.red = v(),
                    "X-RUFLUX-FAVORITO" => c.favorito = true,
                    _ => mia = false,
                }
                if mia { if !l.grupo.is_empty() { grupos.push(l.grupo.into()); } }
                // se guarda como vino, salvo que estuviera en la forma de los móviles viejos
                else if l.params.iter().any(|p| p.contains("QUOTED-PRINTABLE")) { c.otras.push(format!("{}:{}", l.nombre, l.valor)); }
                else { c.otras.push(l.cruda.into()); }
            }
        }
    }
    o
}
/// El nombre partido: la primera palabra es el nombre; lo demás, los apellidos.
fn parte(s: &str) -> String { let (a, b) = s.split_once(' ').unwrap_or((s, "")); format!("{};{};;;", pon_barras(b.trim()), pon_barras(a)) }
fn pon(o: &mut String, l: &str) {
    // 75 bytes por línea, sin partir una letra
    let mut n = 0;
    for c in l.chars() { if n + c.len_utf8() > 74 { o.push_str("\r\n "); n = 1; } o.push(c); n += c.len_utf8(); }
    o.push_str("\r\n");
}
/// Una tarjeta vCard 3.0.
pub fn escribe(o: &mut String, c: &Contacto) {
    pon(o, "BEGIN:VCARD");
    pon(o, "VERSION:3.0");
    let campo = |o: &mut String, n: &str, v: &str| if !v.is_empty() { pon(o, &format!("{n}:{}", pon_barras(v))) };
    campo(o, "FN", &c.nombre);
    pon(o, &format!("N:{}", if c.partido.is_empty() { parte(&c.nombre) } else { c.partido.clone() }));
    for (t, n) in &c.telefonos { campo(o, match t { Tipo::Movil => "TEL;TYPE=CELL", Tipo::Casa => "TEL;TYPE=HOME", Tipo::Trabajo => "TEL;TYPE=WORK", Tipo::Fax => "TEL;TYPE=FAX", Tipo::Otro => "TEL" }, n); }
    for m in &c.correos { campo(o, "EMAIL;TYPE=INTERNET", m); }
    campo(o, "ORG", &c.empresa);
    if !c.senas.is_empty() { pon(o, &format!("ADR:{}", c.senas)); } else if !c.direccion.is_empty() { pon(o, &format!("ADR:;;{};;;;", pon_barras(&c.direccion))); }
    if let Some(f) = c.cumple { pon(o, &if f.ano == 0 { format!("BDAY:--{:02}{:02}", f.mes, f.dia) } else { format!("BDAY:{:04}-{:02}-{:02}", f.ano, f.mes, f.dia) }); }
    campo(o, "NOTE", &c.notas);
    if !c.foto.is_empty() { pon(o, &format!("PHOTO;ENCODING=b;TYPE={}:{}", if c.foto.starts_with(b"\x89PNG") { "PNG" } else { "JPEG" }, a_b64(&c.foto))); }
    campo(o, "X-RUFLUX-RED", &c.red);
    if c.favorito { pon(o, "X-RUFLUX-FAVORITO:1"); }
    for l in &c.otras { pon(o, l); }
    campo(o, "UID", &c.uid);
    pon(o, "END:VCARD");
}
pub fn archivo(v: &[Contacto]) -> String { let mut o = String::new(); for c in v { escribe(&mut o, c); } o }

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::vec;
    #[test]
    fn la_de_un_android() {
        let v = lee("BEGIN:VCARD\r\nVERSION:2.1\r\nN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:N=C3=BA=C3=B1ez;Mar=C3=ADa;;;\r\nFN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:Mar=C3=ADa N=\r\n=C3=BA=C3=B1ez\r\nTEL;CELL;PREF:+34600112233\r\nTEL;HOME:952 00 11 22\r\nEMAIL;HOME:maria@correo.example\r\nPHOTO;ENCODING=BASE64;JPEG:/9j/4AAQ\r\n SkZJRg==\r\n\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:2.1\r\nTEL;CELL:1004\r\nEND:VCARD\r\n");
        assert_eq!(v.len(), 2);
        let c = &v[0];
        assert_eq!((c.nombre.as_str(), &c.telefonos, &c.correos), ("María Núñez", &vec![(Tipo::Movil, "+34600112233".into()), (Tipo::Casa, "952 00 11 22".into())], &vec![String::from("maria@correo.example")]));
        assert_eq!(c.foto, b"\xff\xd8\xff\xe0\x00\x10JFIF");
        assert_eq!(v[1].nombre, "1004");
        assert_eq!(lee(&archivo(&v)), v);
    }
    #[test]
    fn la_de_un_iphone() {
        let t = "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Apple Inc.//iOS 26//EN\r\nN:García López;Ana;;Dra.;\r\nFN:Dra. Ana García López\r\nORG:Clínica\\, S.L.;Urgencias\r\nEMAIL;type=INTERNET;type=WORK;type=pref:ana@clinica.example\r\nitem1.TEL;type=pref:600 11 22 33\r\nitem1.X-ABLabel:_$!<Mobile>!$_\r\nTEL;type=IPHONE;type=CELL;type=VOICE:611 22 33 44\r\nitem2.ADR;type=HOME:;2º B;Calle Mayor\\, 3;Málaga;;29001;España\r\nitem2.X-ABADR:es\r\nitem3.URL:https\\://clinica.example\r\nitem3.X-ABLabel:_$!<HomePage>!$_\r\nBDAY;X-APPLE-OMIT-YEAR=1604:1604-02-29\r\nNOTE:Primera\\nsegunda\\, y tercera\r\nEND:VCARD\r\n";
        let v = lee(t);
        let c = &v[0];
        assert_eq!((c.nombre.as_str(), c.empresa.as_str(), c.direccion.as_str(), c.notas.as_str()), ("Dra. Ana García López", "Clínica, S.L., Urgencias", "Calle Mayor, 3, 2º B, 29001 Málaga, España", "Primera\nsegunda, y tercera"));
        assert_eq!(c.telefonos, [(Tipo::Otro, "600 11 22 33".into()), (Tipo::Movil, "611 22 33 44".into())]);
        assert_eq!(c.cumple, Some(Fecha { ano: 0, mes: 2, dia: 29 }));
        // lo que no se entiende sigue ahí, con su letrero
        assert_eq!(c.otras, ["item2.X-ABADR:es", "item3.URL:https\\://clinica.example", "item3.X-ABLabel:_$!<HomePage>!$_"]);
        let e = archivo(&v);
        assert!(e.contains("N:García López;Ana;;Dra.;\r\n") && e.contains("ADR:;2º B;Calle Mayor\\, 3;Málaga;;29001;España\r\n") && e.split("\r\n").all(|l| l.len() <= 75));
        assert_eq!(lee(&e), v);
    }
    #[test]
    fn la_cuatro_y_las_rotas() {
        let v = lee("\u{FEFF}BEGIN:VCARD\nVERSION:4.0\nFN:Bob\nTEL;VALUE=uri;TYPE=\"voice,cell\":tel:+1-555-123-4567\nPHOTO:data:image/png;base64,iVBORw0KGgo=\nBDAY:19801224\nIMPP:xmpp:bob@example\nEND:VCARD\n");
        assert_eq!((v[0].telefonos[0].0, v[0].telefonos[0].1.as_str(), v[0].cumple, v[0].foto.starts_with(b"\x89PNG")), (Tipo::Movil, "+1-555-123-4567", Some(Fecha { ano: 1980, mes: 12, dia: 24 }), true));
        for t in ["", "BEGIN:VCARD", "END:VCARD", "BEGIN:VCARD\nFN:x", "hola\n mundo\n", "BEGIN:VCARD\nEND:VCARD\n", "BEGIN:VCARD\nBDAY:xx\nTEL:\nN:\nADR:;\nEND:VCARD", ":::\nBEGIN:VCARD\nN;ENCODING=QUOTED-PRINTABLE:=C3=\nEND:VCARD"] { assert!(lee(t).is_empty(), "{t}"); }
        assert_eq!(a_texto(b"Mu\xf1oz"), "Muñoz");
        assert_eq!(a_texto(b"\xff\xfeA\0"), "A");
    }
    #[test]
    fn da_igual_por_donde_se_parta() {
        let c = Contacto { nombre: "ñ".repeat(90), notas: "línea, con; todo \\ y\nmás".repeat(9), foto: (0..=255u8).collect(), ..Contacto::default() };
        let e = archivo(core::slice::from_ref(&c));
        assert!(e.split("\r\n").all(|l| l.len() <= 75));
        let v = lee(&e);
        assert_eq!((v[0].nombre.as_str(), v[0].notas.as_str(), &v[0].foto), (c.nombre.as_str(), c.notas.as_str(), &c.foto));
    }
}
