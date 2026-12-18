//! Formularios de PDF (AcroForm): qué campos hay, dónde está cada uno y qué valor tienen, y cambiarlos junto con su
//! apariencia (lo que se ve), para que cualquier lector los muestre igual sin tener que recalcular nada.
use crate::documento::Documento;
use crate::escribir::{escribe, num};
use crate::objeto::{Dic, Lector, Obj};
use crate::texto::{a_pdf, a_winansi, de_pdf, parte, Letra};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    Texto,
    Casilla,
    Opcion,
    Lista,
    Desplegable,
    Firma,
    Boton,
}

/// Lo que se ve de un campo en una página. Un campo puede salir en varios sitios (por ejemplo, el nombre en cada hoja).
#[derive(Clone, Debug)]
pub struct Widget {
    pub obj: u32,
    /// Página (desde 0); `usize::MAX` si no se sabe.
    pub pagina: usize,
    /// Rectángulo en coordenadas del PDF: x0, y0, x1, y1.
    pub rect: [f64; 4],
    /// Nombre del estado "marcado" de una casilla u opción.
    pub encendido: Vec<u8>,
    pub giro: i64,
}

#[derive(Clone, Debug)]
pub struct Campo {
    pub nombre: String,
    pub tipo: Tipo,
    pub obj: u32,
    pub widgets: Vec<Widget>,
    pub banderas: u32,
    pub max: u32,
    /// Valor que se guarda y texto que se ve.
    pub opciones: Vec<(String, String)>,
    pub da: Vec<u8>,
    pub alineado: i64,
    /// La explicación del campo (/TU), si la tiene.
    pub ayuda: String,
    v_heredado: Option<Obj>,
    /// Otros campos con el mismo nombre (así guardan algunos programas los grupos de opciones): cambian a la vez.
    pub iguales: Vec<u32>,
}

impl Campo {
    pub fn solo_lectura(&self) -> bool {
        self.banderas & 1 != 0
    }
    pub fn obligatorio(&self) -> bool {
        self.banderas & 2 != 0
    }
    pub fn multilinea(&self) -> bool {
        self.tipo == Tipo::Texto && self.banderas & (1 << 12) != 0
    }
    pub fn clave(&self) -> bool {
        self.tipo == Tipo::Texto && self.banderas & (1 << 13) != 0
    }
    /// Una casilla por letra (NIF, códigos): el ancho se reparte en `max` partes.
    pub fn peine(&self) -> bool {
        self.tipo == Tipo::Texto && self.banderas & (1 << 24) != 0 && self.max > 0 && !self.multilinea()
    }
    pub fn editable(&self) -> bool {
        self.tipo == Tipo::Desplegable && self.banderas & (1 << 18) != 0
    }
}

#[derive(Clone, Default)]
struct Herencia {
    ft: Option<Vec<u8>>,
    ff: Option<i64>,
    v: Option<Obj>,
    da: Option<Vec<u8>>,
    q: Option<i64>,
    max: Option<i64>,
    opt: Option<Obj>,
}

/// El diccionario /AcroForm del documento, si tiene formulario.
pub fn acroform(doc: &mut Documento) -> Option<Dic> {
    let c = doc.catalogo();
    doc.dic(c.get(b"AcroForm"))
}

/// ¿Es un formulario XFA (el de Adobe LiveCycle)? Si además no tiene campos normales, Ru Flux no puede rellenarlo.
pub fn es_xfa(doc: &mut Documento) -> bool {
    acroform(doc).is_some_and(|a| a.get(b"XFA").is_some())
}

/// Qué página tiene cada anotación (por número de objeto).
fn anotaciones_por_pagina(doc: &mut Documento) -> BTreeMap<u32, usize> {
    let mut m = BTreeMap::new();
    let paginas: Vec<u32> = doc.paginas().to_vec();
    for (i, p) in paginas.iter().enumerate() {
        let d = doc.obj(*p);
        let annots = doc.lista(d.como_dic().and_then(|d| d.get(b"Annots")));
        for a in annots {
            if let Some(n) = a.como_ref() {
                m.entry(n).or_insert(i);
            }
        }
    }
    m
}

/// Todos los campos que se pueden rellenar, en el orden del formulario. También los que no están en la lista del
/// formulario pero sí en las páginas (PDFKit, por ejemplo, no hace la lista), como hacen Vista Previa y Acrobat.
pub fn campos(doc: &mut Documento) -> Vec<Campo> {
    let af = acroform(doc).unwrap_or_default();
    let paginas = anotaciones_por_pagina(doc);
    let base = Herencia { da: af.get(b"DA").and_then(Obj::como_cadena).map(|x| x.to_vec()), q: af.entero(b"Q"), ..Default::default() };
    let raiz = doc.lista(af.get(b"Fields"));
    let mut vistos = alloc::collections::BTreeSet::new();
    let mut v = recorre(doc, raiz, &base, &paginas, &mut vistos);
    // widgets sueltos: se sube por /Parent hasta el campo de arriba
    let mut sueltos = Vec::new();
    for (&w, _) in paginas.iter() {
        if vistos.contains(&w) {
            continue;
        }
        let Obj::Dic(d) = doc.obj(w) else { continue };
        if d.nombre(b"Subtype") != Some(b"Widget") {
            continue;
        }
        let mut arriba = w;
        for _ in 0..32 {
            match doc.obj(arriba).como_dic().and_then(|d| d.get(b"Parent")).and_then(Obj::como_ref) {
                Some(p) if !vistos.contains(&p) => arriba = p,
                _ => break,
            }
        }
        if !sueltos.iter().any(|o: &Obj| o.como_ref() == Some(arriba)) {
            sueltos.push(Obj::Ref(arriba, 0));
        }
    }
    if !sueltos.is_empty() {
        let mas = recorre(doc, sueltos, &base, &paginas, &mut vistos);
        v.extend(mas);
    }
    // los que se llaman igual son el mismo campo
    let mut juntos: Vec<Campo> = Vec::new();
    for c in v {
        match juntos.iter_mut().find(|x| x.nombre == c.nombre && x.tipo == c.tipo) {
            Some(x) => {
                x.iguales.push(c.obj);
                x.widgets.extend(c.widgets);
                if x.v_heredado.is_none() {
                    x.v_heredado = c.v_heredado;
                }
            }
            None => juntos.push(c),
        }
    }
    juntos
}

fn recorre(
    doc: &mut Documento,
    raiz: Vec<Obj>,
    base: &Herencia,
    paginas: &BTreeMap<u32, usize>,
    vistos: &mut alloc::collections::BTreeSet<u32>,
) -> Vec<Campo> {
    let mut v = Vec::new();
    let pags: Vec<u32> = doc.paginas().to_vec();
    let mut pila: Vec<(Obj, String, Herencia, u32)> = raiz.into_iter().rev().map(|o| (o, String::new(), base.clone(), 0)).collect();
    while let Some((o, padre, h, prof)) = pila.pop() {
        let Some(n) = o.como_ref() else { continue };
        if !vistos.insert(n) || prof > 32 || v.len() > 20_000 {
            continue;
        }
        let Obj::Dic(d) = doc.obj(n) else { continue };
        let t = d.get(b"T").and_then(Obj::como_cadena).map(de_pdf);
        let nombre = match (&t, padre.is_empty()) {
            (Some(t), true) => t.clone(),
            (Some(t), false) => alloc::format!("{padre}.{t}"),
            (None, _) => padre.clone(),
        };
        let mut h = h;
        if let Some(x) = d.nombre(b"FT") {
            h.ft = Some(x.to_vec());
        }
        if let Some(x) = d.entero(b"Ff") {
            h.ff = Some(x);
        }
        if let Some(x) = d.get(b"V") {
            h.v = Some(doc.resuelve(x));
        }
        if let Some(x) = d.get(b"DA").and_then(Obj::como_cadena) {
            h.da = Some(x.to_vec());
        }
        if let Some(x) = d.entero(b"Q") {
            h.q = Some(x);
        }
        if let Some(x) = d.get(b"MaxLen") {
            h.max = doc.resuelve(x).entero();
        }
        if let Some(x) = d.get(b"Opt") {
            h.opt = Some(doc.resuelve(x));
        }
        let hijos = doc.lista(d.get(b"Kids"));
        let mut con_nombre = Vec::new();
        let mut widgets = Vec::new();
        for k in &hijos {
            let Some(kn) = k.como_ref() else { continue };
            match doc.obj(kn) {
                Obj::Dic(kd) if kd.get(b"T").is_some() => con_nombre.push(k.clone()),
                Obj::Dic(_) => {
                    vistos.insert(kn);
                    widgets.push(kn)
                }
                _ => {}
            }
        }
        for k in con_nombre.into_iter().rev() {
            pila.push((k, nombre.clone(), h.clone(), prof + 1));
        }
        if hijos.is_empty() && (d.nombre(b"Subtype") == Some(b"Widget") || d.get(b"Rect").is_some()) {
            widgets.push(n);
        }
        if widgets.is_empty() {
            continue;
        }
        let ff = h.ff.unwrap_or(0).clamp(0, u32::MAX as i64) as u32;
        let tipo = match h.ft.as_deref() {
            Some(b"Tx") => Tipo::Texto,
            Some(b"Btn") if ff & (1 << 16) != 0 => Tipo::Boton,
            Some(b"Btn") if ff & (1 << 15) != 0 => Tipo::Opcion,
            Some(b"Btn") => Tipo::Casilla,
            Some(b"Ch") if ff & (1 << 17) != 0 => Tipo::Desplegable,
            Some(b"Ch") => Tipo::Lista,
            Some(b"Sig") => Tipo::Firma,
            _ => continue,
        };
        let mut ws = Vec::new();
        for w in widgets {
            let Obj::Dic(wd) = doc.obj(w) else { continue };
            let r: Vec<f64> = doc.lista(wd.get(b"Rect")).iter().filter_map(Obj::num).collect();
            if r.len() < 4 {
                continue;
            }
            let rect = [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])];
            let pagina = match paginas.get(&w) {
                Some(&p) => p,
                None => wd.get(b"P").and_then(Obj::como_ref).and_then(|p| pags.iter().position(|&x| x == p)).unwrap_or(usize::MAX),
            };
            let mk = doc.dic(wd.get(b"MK")).unwrap_or_default();
            let giro = mk.entero(b"R").unwrap_or(0).rem_euclid(360) / 90 * 90;
            let mut encendido = Vec::new();
            if matches!(tipo, Tipo::Casilla | Tipo::Opcion) {
                let ap = doc.dic(wd.get(b"AP")).unwrap_or_default();
                for k in [&b"N"[..], b"D"] {
                    if let Some(nd) = doc.dic(ap.get(k)) {
                        if let Some((nombre, _)) = nd.0.iter().find(|(x, _)| x != b"Off") {
                            encendido = nombre.clone();
                            break;
                        }
                    }
                }
                if encendido.is_empty() {
                    encendido = b"Yes".to_vec();
                }
            }
            ws.push(Widget { obj: w, pagina, rect, encendido, giro });
        }
        if ws.is_empty() {
            continue;
        }
        let mut opciones = Vec::new();
        if let Some(Obj::Lista(l)) = &h.opt {
            for x in l {
                match doc.resuelve(x) {
                    Obj::Cadena(s) => opciones.push((de_pdf(&s), de_pdf(&s))),
                    Obj::Lista(par) if par.len() >= 2 => {
                        let a = par[0].como_cadena().map(de_pdf).unwrap_or_default();
                        let b = par[1].como_cadena().map(de_pdf).unwrap_or_default();
                        opciones.push((a, b));
                    }
                    _ => {}
                }
            }
        }
        let ayuda = d.get(b"TU").and_then(Obj::como_cadena).map(de_pdf).unwrap_or_default();
        v.push(Campo {
            nombre: if nombre.is_empty() { alloc::format!("campo {n}") } else { nombre },
            tipo,
            obj: n,
            widgets: ws,
            banderas: ff,
            max: h.max.unwrap_or(0).clamp(0, 10_000) as u32,
            opciones,
            da: h.da.clone().unwrap_or_else(|| b"/Helv 0 Tf 0 g".to_vec()),
            alineado: h.q.unwrap_or(0),
            ayuda,
            v_heredado: h.v.clone(),
            iguales: Vec::new(),
        });
    }
    v
}

fn valor_v(doc: &mut Documento, c: &Campo) -> Option<Obj> {
    let d = doc.obj(c.obj);
    match d.como_dic().and_then(|d| d.get(b"V")) {
        Some(v) => Some(doc.resuelve(v)),
        None => c.v_heredado.clone(),
    }
}

/// El texto de un campo de texto o de lista (lo que se ve, no el valor interno).
pub fn texto(doc: &mut Documento, c: &Campo) -> String {
    let t = match valor_v(doc, c) {
        Some(Obj::Cadena(s)) => de_pdf(&s),
        Some(Obj::Nombre(s)) => String::from_utf8_lossy(&s).into_owned(),
        Some(Obj::Lista(l)) => l.iter().filter_map(Obj::como_cadena).map(de_pdf).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    };
    match c.opciones.iter().find(|o| o.0 == t) {
        Some(o) => o.1.clone(),
        None => t,
    }
}

/// ¿Está marcado el widget `w` de una casilla u opción?
pub fn marcada(doc: &mut Documento, c: &Campo, w: usize) -> bool {
    let Some(wg) = c.widgets.get(w) else { return false };
    let d = doc.obj(wg.obj);
    if let Some(a) = d.como_dic().and_then(|d| d.nombre(b"AS")) {
        return a != b"Off" && a == wg.encendido.as_slice();
    }
    matches!(valor_v(doc, c), Some(Obj::Nombre(v)) if v == wg.encendido)
}

/// Cambia un diccionario guardado como objeto `n`.
fn cambia(doc: &mut Documento, n: u32, f: impl FnOnce(&mut Dic)) {
    let mut o = doc.obj(n);
    if let Some(d) = o.como_dic_mut() {
        f(d);
        doc.pon(n, o);
    }
}

/// Si el formulario también es XFA, se le quita esa parte al rellenar: si no, Acrobat seguiría mostrando los datos viejos.
fn quita_xfa(doc: &mut Documento) {
    let Some(raiz) = doc.num_catalogo() else { return };
    let c = doc.catalogo();
    match c.get(b"AcroForm") {
        Some(Obj::Ref(n, _)) => {
            let n = *n;
            if doc.obj(n).como_dic().is_some_and(|d| d.get(b"XFA").is_some()) {
                cambia(doc, n, |d| d.quita(b"XFA"));
            }
        }
        Some(Obj::Dic(af)) if af.get(b"XFA").is_some() => cambia(doc, raiz, |d| {
            if let Some(Obj::Dic(af)) = d.0.iter_mut().find(|(k, _)| k == b"AcroForm").map(|x| &mut x.1) {
                af.quita(b"XFA");
            }
        }),
        _ => {}
    }
}

/// Si el documento no tiene la lista del formulario (/AcroForm), se le pone al rellenarlo: Acrobat no ve los campos sin ella.
fn asegura_acroform(doc: &mut Documento) {
    let Some(raiz) = doc.num_catalogo() else { return };
    if doc.catalogo().get(b"AcroForm").is_some() {
        return;
    }
    let mut arriba: Vec<Obj> = Vec::new();
    for c in campos(doc) {
        for &n in core::iter::once(&c.obj).chain(&c.iguales) {
            let mut t = n;
            for _ in 0..32 {
                match doc.obj(t).como_dic().and_then(|d| d.get(b"Parent")).and_then(Obj::como_ref) {
                    Some(p) => t = p,
                    None => break,
                }
            }
            if !arriba.iter().any(|x| x.como_ref() == Some(t)) {
                arriba.push(Obj::Ref(t, doc.generacion(t)));
            }
        }
    }
    let helv = letra_obj(doc, Letra::Helvetica);
    let af = Dic::nuevo()
        .con(b"Fields", Obj::Lista(arriba))
        .con(b"DA", Obj::cadena(b"/Helv 0 Tf 0 g"))
        .con(b"DR", Obj::Dic(Dic::nuevo().con(b"Font", Obj::Dic(Dic::nuevo().con(b"Helv", helv)))));
    let r = doc.nuevo(Obj::Dic(af));
    cambia(doc, raiz, |d| d.pon(b"AcroForm", r));
}

/// Escribe en un campo de texto (o elige por texto en una lista). Devuelve `false` si el campo no se puede cambiar.
pub fn pon_texto(doc: &mut Documento, c: &Campo, s: &str) -> bool {
    if c.solo_lectura() || !matches!(c.tipo, Tipo::Texto | Tipo::Desplegable | Tipo::Lista) {
        return false;
    }
    let mut s: String = s.into();
    if c.tipo == Tipo::Texto && !c.multilinea() {
        s = s.replace(['\n', '\r'], " ");
    }
    if c.max > 0 && c.tipo == Tipo::Texto {
        s = s.chars().take(c.max as usize).collect();
    }
    // en una lista se guarda el valor de la opción, y se ve su texto
    let (valor, visto) = match c.opciones.iter().position(|o| o.1 == s || o.0 == s) {
        Some(i) if c.tipo != Tipo::Texto => (c.opciones[i].0.clone(), c.opciones[i].1.clone()),
        _ => (s.clone(), s),
    };
    let elegido = c.opciones.iter().position(|o| o.0 == valor);
    for &n in core::iter::once(&c.obj).chain(&c.iguales) {
        cambia(doc, n, |d| {
            d.pon(b"V", Obj::Cadena(a_pdf(&valor)));
            if c.tipo == Tipo::Lista {
                match elegido {
                    Some(i) => d.pon(b"I", Obj::Lista(alloc::vec![Obj::Entero(i as i64)])),
                    None => d.quita(b"I"),
                }
            }
        });
    }
    for w in &c.widgets {
        let ap = if c.tipo == Tipo::Lista { apariencia_lista(doc, c, w, elegido) } else { apariencia_texto(doc, c, w, &visto) };
        let r = doc.nuevo(ap);
        cambia(doc, w.obj, |d| {
            d.pon(b"AP", Obj::Dic(Dic::nuevo().con(b"N", r)));
        });
    }
    quita_xfa(doc);
    asegura_acroform(doc);
    true
}

/// Marca o desmarca una casilla, o elige una opción (el widget `w` de un grupo de opciones).
pub fn pon_marca(doc: &mut Documento, c: &Campo, w: usize, si: bool) -> bool {
    if c.solo_lectura() || !matches!(c.tipo, Tipo::Casilla | Tipo::Opcion) || w >= c.widgets.len() {
        return false;
    }
    if !si && c.tipo == Tipo::Opcion && c.banderas & (1 << 14) != 0 {
        return false;
    }
    let nombre: Vec<u8> = if si { c.widgets[w].encendido.clone() } else { b"Off".to_vec() };
    for &n in core::iter::once(&c.obj).chain(&c.iguales) {
        cambia(doc, n, |d| d.pon(b"V", Obj::Nombre(nombre.clone())));
    }
    for wg in &c.widgets {
        let on = si && wg.encendido == nombre;
        let tiene_ap = {
            let d = doc.obj(wg.obj);
            let ap = doc.dic(d.como_dic().and_then(|d| d.get(b"AP")));
            let n = doc.dic(ap.as_ref().and_then(|a| a.get(b"N")));
            n.is_some_and(|n| n.get(&wg.encendido).is_some())
        };
        let nueva = if tiene_ap { None } else { Some(apariencias_marca(doc, c, wg)) };
        cambia(doc, wg.obj, |d| {
            d.pon(b"AS", Obj::Nombre(if on { wg.encendido.clone() } else { b"Off".to_vec() }));
            if let Some(ap) = nueva {
                d.pon(b"AP", ap);
            }
        });
    }
    quita_xfa(doc);
    asegura_acroform(doc);
    true
}

/// Elige la opción `i` de una lista o desplegable.
pub fn pon_opcion(doc: &mut Documento, c: &Campo, i: usize) -> bool {
    match c.opciones.get(i) {
        Some(o) => {
            let t = o.1.clone();
            pon_texto(doc, c, &t)
        }
        None => false,
    }
}

/// Letra, tamaño y color que pide el campo (/DA: por ejemplo `/Helv 10 Tf 0 0 1 rg`).
fn lee_da(doc: &mut Documento, da: &[u8]) -> (Letra, f64, Vec<u8>) {
    let mut pila: Vec<Obj> = Vec::new();
    let (mut letra, mut tam, mut color) = (Vec::new(), 0.0, b"0 g".to_vec());
    let mut l = Lector::nuevo(da, 0);
    loop {
        l.blancos();
        if l.p >= da.len() {
            break;
        }
        if let Some(o) = l.objeto() {
            pila.push(o);
            continue;
        }
        let op = l.palabra();
        if op.is_empty() {
            l.p += 1;
            continue;
        }
        let n = pila.len();
        match op {
            b"Tf" if n >= 2 => {
                letra = pila[n - 2].como_nombre().unwrap_or(b"Helv").to_vec();
                tam = pila[n - 1].num().unwrap_or(0.0);
            }
            b"g" | b"rg" | b"k" => {
                let k = match op {
                    b"g" => 1,
                    b"rg" => 3,
                    _ => 4,
                };
                if n >= k {
                    color.clear();
                    for x in &pila[n - k..] {
                        num(&mut color, x.num().unwrap_or(0.0));
                        color.push(b' ');
                    }
                    color.extend_from_slice(op);
                }
            }
            _ => {}
        }
        pila.clear();
    }
    // el nombre de la letra se busca en los recursos del formulario (/DR) para saber cuál es de verdad
    let af = acroform(doc).unwrap_or_default();
    let dr = doc.dic(af.get(b"DR")).unwrap_or_default();
    let fuentes = doc.dic(dr.get(b"Font")).unwrap_or_default();
    let base = doc.dic(fuentes.get(&letra)).and_then(|f| f.nombre(b"BaseFont").map(|x| x.to_vec())).unwrap_or(letra);
    (Letra::parecida(&base), tam, color)
}

/// Un objeto de letra básica con codificación WinAnsi, compartido por todas las apariencias de esta sesión.
pub fn letra_obj(doc: &mut Documento, l: Letra) -> Obj {
    if let Some(&n) = doc.letras.get(l.nombre()) {
        return Obj::Ref(n, 0);
    }
    let d = Dic::nuevo()
        .con(b"Type", Obj::nombre(b"Font"))
        .con(b"Subtype", Obj::nombre(b"Type1"))
        .con(b"BaseFont", Obj::nombre(l.nombre()))
        .con(b"Encoding", Obj::nombre(b"WinAnsiEncoding"));
    let r = doc.nuevo(Obj::Dic(d));
    if let Some(n) = r.como_ref() {
        doc.letras.insert(l.nombre().to_vec(), n);
    }
    r
}

/// Un "Form XObject": el dibujo que se pone en el sitio del campo o de la nota.
pub fn forma(ancho: f64, alto: f64, giro: i64, contenido: Vec<u8>, recursos: Dic) -> Obj {
    let m: [f64; 4] = match giro {
        90 => [0.0, 1.0, -1.0, 0.0],
        180 => [-1.0, 0.0, 0.0, -1.0],
        270 => [0.0, -1.0, 1.0, 0.0],
        _ => [1.0, 0.0, 0.0, 1.0],
    };
    let mut d = Dic::nuevo()
        .con(b"Type", Obj::nombre(b"XObject"))
        .con(b"Subtype", Obj::nombre(b"Form"))
        .con(b"BBox", Obj::lista_num(&[0.0, 0.0, ancho, alto]));
    if giro != 0 {
        d.pon(b"Matrix", Obj::lista_num(&[m[0], m[1], m[2], m[3], 0.0, 0.0]));
    }
    d.pon(b"Resources", Obj::Dic(recursos));
    Obj::Flujo(d, contenido)
}

fn color_mk(c: &mut Vec<u8>, l: &[Obj], relleno: bool) -> bool {
    let v: Vec<f64> = l.iter().filter_map(Obj::num).collect();
    let op: &[u8] = match (v.len(), relleno) {
        (1, true) => b"g",
        (1, false) => b"G",
        (3, true) => b"rg",
        (3, false) => b"RG",
        (4, true) => b"k",
        (4, false) => b"K",
        _ => return false,
    };
    for x in v {
        num(c, x);
        c.push(b' ');
    }
    c.extend_from_slice(op);
    c.push(b'\n');
    true
}

/// Fondo y borde que pide el widget (/MK), y el grosor del borde.
fn fondo(doc: &mut Documento, w: &Widget, c: &mut Vec<u8>, ancho: f64, alto: f64) -> f64 {
    let wd = doc.obj(w.obj);
    let wd = wd.como_dic().cloned().unwrap_or_default();
    let mk = doc.dic(wd.get(b"MK")).unwrap_or_default();
    let bs = doc.dic(wd.get(b"BS")).unwrap_or_default();
    let mut grueso = bs.num(b"W").unwrap_or(1.0).clamp(0.0, 10.0);
    if let Some(Obj::Lista(bg)) = mk.get(b"BG") {
        if color_mk(c, bg, true) {
            c.extend_from_slice(b"0 0 ");
            num(c, ancho);
            c.push(b' ');
            num(c, alto);
            c.extend_from_slice(b" re f\n");
        }
    }
    match mk.get(b"BC") {
        Some(Obj::Lista(bc)) if grueso > 0.0 && color_mk(c, bc, false) => {
            num(c, grueso);
            c.extend_from_slice(b" w ");
            for v in [grueso / 2.0, grueso / 2.0, ancho - grueso, alto - grueso] {
                num(c, v);
                c.push(b' ');
            }
            c.extend_from_slice(b"re S\n");
        }
        _ => grueso = 0.0,
    }
    grueso
}

fn medidas(w: &Widget) -> (f64, f64) {
    let (rw, rh) = (w.rect[2] - w.rect[0], w.rect[3] - w.rect[1]);
    if w.giro % 180 == 90 { (rh, rw) } else { (rw, rh) }
}

fn texto_en(c: &mut Vec<u8>, x: f64, y: f64, t: &[u8]) {
    num(c, x);
    c.push(b' ');
    num(c, y);
    c.extend_from_slice(b" Td ");
    escribe(c, &Obj::Cadena(t.to_vec()));
    c.extend_from_slice(b" Tj\n");
}

/// La apariencia de un campo de texto o desplegable con el texto `s`.
pub fn apariencia_texto(doc: &mut Documento, campo: &Campo, w: &Widget, s: &str) -> Obj {
    let (ancho, alto) = medidas(w);
    let (letra, tam_da, color) = lee_da(doc, &campo.da);
    let mut c = Vec::new();
    let borde = fondo(doc, w, &mut c, ancho, alto);
    let margen = borde + 2.0;
    let util = (ancho - 2.0 * margen).max(1.0);
    let visto: String = if campo.clave() { s.chars().map(|_| '*').collect() } else { s.into() };
    c.extend_from_slice(b"/Tx BMC\nq\n");
    for v in [borde + 1.0, borde + 1.0, (ancho - 2.0 * borde - 2.0).max(0.0), (alto - 2.0 * borde - 2.0).max(0.0)] {
        num(&mut c, v);
        c.push(b' ');
    }
    c.extend_from_slice(b"re W n\nBT\n/RF ");
    let alinea = |tw: f64| match campo.alineado {
        1 => margen + (util - tw) / 2.0,
        2 => margen + util - tw,
        _ => margen,
    };
    let mut cuerpo = Vec::new();
    let tam;
    if campo.multilinea() {
        let mut t = if tam_da > 0.0 { tam_da } else { 12.0 };
        let mut lineas = parte(&visto, letra, t, util);
        while tam_da <= 0.0 && t > 4.0 && lineas.len() as f64 * t * 1.15 > alto - 2.0 * margen {
            t -= 0.5;
            lineas = parte(&visto, letra, t, util);
        }
        tam = t;
        let mut y = alto - margen - t * 0.9;
        let mut x_ant = 0.0;
        let mut y_ant = 0.0;
        for l in lineas {
            let x = alinea(letra.mide(&l, t));
            texto_en(&mut cuerpo, x - x_ant, y - y_ant, &l);
            x_ant = x;
            y_ant = y;
            y -= t * 1.15;
        }
    } else {
        let t = a_winansi(&visto);
        let mut tm = if tam_da > 0.0 { tam_da } else { ((alto - 2.0 * margen) / 1.15).min(12.0).max(4.0) };
        if campo.peine() {
            let celda = ancho / campo.max as f64;
            if tam_da <= 0.0 {
                tm = tm.min(celda * 0.9);
            }
            let y = ((alto - tm * 0.718) / 2.0).max(1.0);
            let mut x_ant = 0.0;
            for (i, &ch) in t.iter().enumerate().take(campo.max as usize) {
                let x = i as f64 * celda + (celda - letra.mide(&[ch], tm)) / 2.0;
                texto_en(&mut cuerpo, x - x_ant, if i == 0 { y } else { 0.0 }, &[ch]);
                x_ant = x;
            }
        } else {
            let tw = letra.mide(&t, tm);
            if tam_da <= 0.0 && tw > util {
                tm = (tm * util / tw).max(4.0);
            }
            let y = ((alto - tm * 0.718) / 2.0).max(1.0);
            texto_en(&mut cuerpo, alinea(letra.mide(&t, tm)), y, &t);
        }
        tam = tm;
    }
    num(&mut c, tam);
    c.extend_from_slice(b" Tf ");
    c.extend_from_slice(&color);
    c.push(b'\n');
    c.extend_from_slice(&cuerpo);
    c.extend_from_slice(b"ET\nQ\nEMC\n");
    let f = letra_obj(doc, letra);
    let rec = Dic::nuevo().con(b"Font", Obj::Dic(Dic::nuevo().con(b"RF", f)));
    forma(ancho, alto, w.giro, c, rec)
}

/// La apariencia de una lista: todas las opciones, con la elegida resaltada.
fn apariencia_lista(doc: &mut Documento, campo: &Campo, w: &Widget, elegido: Option<usize>) -> Obj {
    let (ancho, alto) = medidas(w);
    let (letra, tam_da, color) = lee_da(doc, &campo.da);
    let tam = if tam_da > 0.0 { tam_da } else { 10.0 };
    let mut c = Vec::new();
    let borde = fondo(doc, w, &mut c, ancho, alto);
    let paso = tam * 1.15;
    c.extend_from_slice(b"/Tx BMC\nq\n");
    for v in [borde, borde, ancho - 2.0 * borde, alto - 2.0 * borde] {
        num(&mut c, v);
        c.push(b' ');
    }
    c.extend_from_slice(b"re W n\n");
    // que la elegida se vea aunque esté abajo
    let caben = (((alto - 2.0 * borde) / paso) as usize).max(1);
    let primera = elegido.map(|e| e.saturating_sub(caben - 1)).unwrap_or(0);
    if let Some(e) = elegido {
        let y = alto - borde - (e - primera + 1) as f64 * paso;
        c.extend_from_slice(b"0.6 0.75 0.95 rg\n");
        for v in [borde, y, ancho - 2.0 * borde, paso] {
            num(&mut c, v);
            c.push(b' ');
        }
        c.extend_from_slice(b"re f\n");
    }
    c.extend_from_slice(b"BT\n/RF ");
    num(&mut c, tam);
    c.extend_from_slice(b" Tf ");
    c.extend_from_slice(&color);
    c.push(b'\n');
    let mut y_ant = 0.0;
    let mut primera_linea = true;
    for (i, o) in campo.opciones.iter().enumerate().skip(primera).take(caben + 1) {
        let y = alto - borde - (i - primera + 1) as f64 * paso + tam * 0.25;
        texto_en(&mut c, if primera_linea { borde + 2.0 } else { 0.0 }, y - y_ant, &a_winansi(&o.1));
        y_ant = y;
        primera_linea = false;
    }
    c.extend_from_slice(b"ET\nQ\nEMC\n");
    let f = letra_obj(doc, letra);
    let rec = Dic::nuevo().con(b"Font", Obj::Dic(Dic::nuevo().con(b"RF", f)));
    forma(ancho, alto, w.giro, c, rec)
}

/// Apariencias de una casilla que no traía las suyas: ✓ dibujada (o un punto, si es una opción) y vacía.
fn apariencias_marca(doc: &mut Documento, campo: &Campo, w: &Widget) -> Obj {
    let (ancho, alto) = medidas(w);
    let mut vacia = Vec::new();
    fondo(doc, w, &mut vacia, ancho, alto);
    let mut llena = vacia.clone();
    let lado = ancho.min(alto);
    let (cx, cy) = (ancho / 2.0, alto / 2.0);
    if campo.tipo == Tipo::Opcion {
        // un círculo con cuatro curvas
        let r = lado * 0.25;
        let k = r * 0.5523;
        let p = |c: &mut Vec<u8>, v: &[f64], op: &[u8]| {
            for x in v {
                num(c, *x);
                c.push(b' ');
            }
            c.extend_from_slice(op);
            c.push(b'\n');
        };
        llena.extend_from_slice(b"0 g\n");
        p(&mut llena, &[cx + r, cy], b"m");
        p(&mut llena, &[cx + r, cy + k, cx + k, cy + r, cx, cy + r], b"c");
        p(&mut llena, &[cx - k, cy + r, cx - r, cy + k, cx - r, cy], b"c");
        p(&mut llena, &[cx - r, cy - k, cx - k, cy - r, cx, cy - r], b"c");
        p(&mut llena, &[cx + k, cy - r, cx + r, cy - k, cx + r, cy], b"c");
        llena.extend_from_slice(b"f\n");
    } else {
        let s = lado * 0.8;
        let (x0, y0) = (cx - s / 2.0, cy - s / 2.0);
        llena.extend_from_slice(b"0 G 1 J 1 j ");
        num(&mut llena, (s * 0.12).max(0.8));
        llena.extend_from_slice(b" w\n");
        for (i, (a, b)) in [(0.15, 0.5), (0.4, 0.2), (0.85, 0.85)].iter().enumerate() {
            num(&mut llena, x0 + a * s);
            llena.push(b' ');
            num(&mut llena, y0 + b * s);
            llena.extend_from_slice(if i == 0 { b" m\n" } else { b" l\n" });
        }
        llena.extend_from_slice(b"S\n");
    }
    let si = doc.nuevo(forma(ancho, alto, w.giro, llena, Dic::nuevo()));
    let no = doc.nuevo(forma(ancho, alto, w.giro, vacia, Dic::nuevo()));
    let mut n = Dic::nuevo();
    n.pon(&w.encendido, si);
    n.pon(b"Off", no);
    Obj::Dic(Dic::nuevo().con(b"N", Obj::Dic(n)))
}
