//! Lo que se pone encima de un PDF que no tiene campos (un cuestionario normal o escaneado): texto donde se pulse, marcas
//! ✓ y ✗, y la firma. Van como anotaciones con su apariencia, como las de Vista Previa: se ven e imprimen en cualquier
//! lector, y en Acrobat se pueden mover o borrar.
use crate::documento::Documento;
use crate::escribir::num;
use crate::firma::Firma;
use crate::formulario::{forma, letra_obj};
use crate::objeto::{Dic, Obj};
use crate::texto::{a_pdf, a_winansi, de_pdf, Letra};
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub enum Contenido {
    /// Texto, con su tamaño en puntos.
    Texto(String, f64),
    /// ✓ (sí) o ✗ (no).
    Marca(bool),
    Firma(Firma),
}

/// Una nota en una página: su sitio son fracciones de la página tal como se ve (desde arriba a la izquierda).
#[derive(Clone, Debug, PartialEq)]
pub struct Nota {
    pub pagina: usize,
    pub u: f64,
    pub v: f64,
    /// Ancho en fracción del ancho de la página que se ve; el alto sale del contenido.
    pub ancho: f64,
    pub contenido: Contenido,
}

/// Azul de bolígrafo para la firma y el texto.
pub const TINTA: &[u8] = b"0.05 0.1 0.35";

fn lineas(t: &str) -> Vec<Vec<u8>> {
    t.split('\n').map(a_winansi).collect()
}

/// Alto de la nota en puntos, según su contenido y su ancho en puntos.
pub fn alto(c: &Contenido, ancho_pt: f64) -> f64 {
    match c {
        Contenido::Texto(t, tam) => (lineas(t).len().max(1) as f64 * tam * 1.2 + tam * 0.3).max(*tam),
        Contenido::Marca(_) => ancho_pt,
        Contenido::Firma(f) => ancho_pt * f.proporcion(),
    }
}

/// Ancho natural de un texto (para que la caja se ajuste a lo escrito), en fracción del ancho de la página.
pub fn ancho_texto(doc: &mut Documento, pagina: usize, t: &str, tam: f64) -> f64 {
    let (w, _) = doc.tamano_visto(pagina);
    let mayor = lineas(t).iter().map(|l| Letra::Helvetica.mide(l, tam)).fold(0.0, f64::max);
    ((mayor + tam * 0.4) / w).clamp(0.01, 1.0)
}

/// Rectángulo de la nota en coordenadas del PDF, y su tamaño tal como se ve.
pub fn rectangulo(doc: &mut Documento, n: &Nota) -> ([f64; 4], f64, f64) {
    let (w, h) = doc.tamano_visto(n.pagina);
    let ancho = n.ancho * w;
    let alto = alto(&n.contenido, ancho);
    let (x0, y0) = doc.a_pdf(n.pagina, n.u, n.v);
    let (x1, y1) = doc.a_pdf(n.pagina, n.u + n.ancho, n.v + alto / h);
    ([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)], ancho, alto)
}

/// Fecha en el formato de PDF: `D:20261215093000`.
pub fn fecha_pdf(f: [u32; 6]) -> Vec<u8> {
    let mut b = b"D:".to_vec();
    for (i, v) in f.iter().enumerate() {
        let c = if i == 0 { 4 } else { 2 };
        let mut t = Vec::new();
        crate::escribir::entero(&mut t, *v as i64);
        for _ in t.len()..c {
            b.push(b'0');
        }
        b.extend_from_slice(&t);
    }
    b
}

/// Pone la nota en el documento como anotación. `id` la distingue de las demás (/NM) y `fecha` es la de ahora.
pub fn pon(doc: &mut Documento, n: &Nota, id: u32, fecha: [u32; 6]) -> Option<u32> {
    let &pag = doc.paginas().get(n.pagina)?;
    let (rect, ancho, alto) = rectangulo(doc, n);
    let (_, giro) = doc.caja(n.pagina);
    let mut c = Vec::new();
    let mut rec = Dic::nuevo();
    let mut a = Dic::nuevo().con(b"Type", Obj::nombre(b"Annot"));
    match &n.contenido {
        Contenido::Texto(t, tam) => {
            c.extend_from_slice(b"/Tx BMC\nq BT\n/RF ");
            num(&mut c, *tam);
            c.extend_from_slice(b" Tf ");
            c.extend_from_slice(TINTA);
            c.extend_from_slice(b" rg\n");
            let mut y_ant = 0.0;
            for (i, l) in lineas(t).iter().enumerate() {
                let y = alto - tam * 0.15 - (i + 1) as f64 * tam * 1.2 + tam * 0.25;
                num(&mut c, if i == 0 { tam * 0.2 } else { 0.0 });
                c.push(b' ');
                num(&mut c, y - y_ant);
                c.extend_from_slice(b" Td ");
                crate::escribir::escribe(&mut c, &Obj::Cadena(l.clone()));
                c.extend_from_slice(b" Tj\n");
                y_ant = y;
            }
            c.extend_from_slice(b"ET Q\nEMC\n");
            let f = letra_obj(doc, Letra::Helvetica);
            rec.pon(b"Font", Obj::Dic(Dic::nuevo().con(b"RF", f)));
            let mut da = b"/Helv ".to_vec();
            num(&mut da, *tam);
            da.extend_from_slice(b" Tf ");
            da.extend_from_slice(TINTA);
            da.extend_from_slice(b" rg");
            a.pon(b"Subtype", Obj::nombre(b"FreeText"));
            a.pon(b"Contents", Obj::Cadena(a_pdf(t)));
            a.pon(b"DA", Obj::Cadena(da));
            a.pon(b"BS", Obj::Dic(Dic::nuevo().con(b"W", Obj::Entero(0))));
        }
        Contenido::Marca(si) => {
            let s = ancho;
            c.extend_from_slice(b"q 1 J 1 j ");
            c.extend_from_slice(TINTA);
            c.extend_from_slice(b" RG ");
            num(&mut c, (s * 0.12).max(0.6));
            c.extend_from_slice(b" w\n");
            let puntos: &[(f64, f64, bool)] = if *si {
                &[(0.12, 0.5, true), (0.4, 0.18, false), (0.88, 0.88, false)]
            } else {
                &[(0.18, 0.18, true), (0.82, 0.82, false), (0.18, 0.82, true), (0.82, 0.18, false)]
            };
            for &(x, y, m) in puntos {
                num(&mut c, x * s);
                c.push(b' ');
                num(&mut c, y * s);
                c.extend_from_slice(if m { b" m\n" } else { b" l\n" });
            }
            c.extend_from_slice(b"S Q\n");
            a.pon(b"Subtype", Obj::nombre(b"Stamp"));
            a.pon(b"Contents", Obj::Cadena(a_pdf(if *si { "\u{2713}" } else { "\u{2717}" })));
        }
        Contenido::Firma(f) => {
            let mut color = TINTA.to_vec();
            color.extend_from_slice(b" RG");
            c = f.a_pdf(ancho, alto, &color);
            a.pon(b"Subtype", Obj::nombre(b"Stamp"));
            a.pon(b"Name", Obj::nombre(b"RuFluxFirma"));
            a.pon(b"Contents", Obj::Cadena(a_pdf("Firma")));
        }
    }
    let ap = doc.nuevo(forma(ancho, alto, giro, c, rec));
    a.pon(b"Rect", Obj::lista_num(&rect));
    a.pon(b"F", Obj::Entero(4));
    a.pon(b"P", Obj::Ref(pag, doc.generacion(pag)));
    // con la fecha, para que no se repita en otra sesión con el mismo archivo
    let [an, me, di, ho, mi, se] = fecha;
    a.pon(b"NM", Obj::Cadena(alloc::format!("RuFlux-{an:04}{me:02}{di:02}{ho:02}{mi:02}{se:02}-{id}").into_bytes()));
    a.pon(b"M", Obj::Cadena(fecha_pdf(fecha)));
    a.pon(b"AP", Obj::Dic(Dic::nuevo().con(b"N", ap)));
    let r = doc.nuevo(Obj::Dic(a));
    anade_a_pagina(doc, pag, r.clone());
    r.como_ref()
}

/// Añade una anotación a la lista /Annots de la página (que puede ser un objeto aparte).
fn anade_a_pagina(doc: &mut Documento, pag: u32, r: Obj) {
    let mut p = doc.obj(pag);
    let Some(d) = p.como_dic_mut() else { return };
    match d.get(b"Annots").cloned() {
        Some(Obj::Ref(n, _)) => {
            let mut l = match doc.obj(n) {
                Obj::Lista(l) => l,
                _ => Vec::new(),
            };
            l.push(r);
            doc.pon(n, Obj::Lista(l));
        }
        Some(Obj::Lista(mut l)) => {
            l.push(r);
            d.pon(b"Annots", Obj::Lista(l));
            doc.pon(pag, p);
        }
        _ => {
            d.pon(b"Annots", Obj::Lista(alloc::vec![r]));
            doc.pon(pag, p);
        }
    }
}

// -------------------------------------------------------------------- las que ya estaban en el PDF

/// Qué es una anotación que ya estaba en el PDF.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clase {
    /// Texto (FreeText): se mueve, se quita y, si se cambia el texto, se pone de nuevo con la letra de Ru Flux.
    Texto,
    /// ✓ (sí) o ✗ (no) de Ru Flux.
    Marca(bool),
    /// Un sello: una firma (de Ru Flux o de otro programa) o una imagen. Se mueve y cambia de tamaño.
    Firma,
    /// Lo demás (subrayados, dibujos, notas de papel): solo se quita.
    Otra,
}

/// Una anotación que ya estaba en el PDF al abrirlo: puesta por Ru Flux en otra sesión o por otro programa.
#[derive(Clone, Debug, PartialEq)]
pub struct Previa {
    pub obj: u32,
    pub pagina: usize,
    /// Rectángulo en coordenadas del PDF: x0, y0, x1, y1.
    pub rect: [f64; 4],
    pub clase: Clase,
    pub texto: String,
    /// Tamaño de la letra, si es texto.
    pub tam: f64,
}

/// Las que se pueden quitar: las de marcar y escribir. Los campos, los enlaces y las ventanitas de las notas, no.
const QUITABLES: &[&[u8]] = &[
    b"FreeText", b"Stamp", b"Ink", b"Square", b"Circle", b"Line", b"Polygon", b"PolyLine", b"Text", b"Highlight", b"Underline",
    b"StrikeOut", b"Squiggly", b"Caret",
];

fn tam_da(da: &[u8]) -> Option<f64> {
    let s = core::str::from_utf8(da).ok()?;
    let t: Vec<&str> = s.split_ascii_whitespace().collect();
    let i = t.iter().position(|x| *x == "Tf")?;
    t.get(i.checked_sub(1)?)?.parse::<f64>().ok().filter(|x| *x > 0.0 && *x < 200.0)
}

/// Las anotaciones de marcar y escribir que ya tiene el documento, página a página.
pub fn previas(doc: &mut Documento) -> Vec<Previa> {
    let mut v = Vec::new();
    let paginas = doc.paginas().to_vec();
    for (pagina, p) in paginas.iter().enumerate() {
        let d = doc.obj(*p);
        for a in doc.lista(d.como_dic().and_then(|d| d.get(b"Annots"))) {
            let Some(obj) = a.como_ref() else { continue };
            let Some(an) = doc.obj(obj).como_dic().cloned() else { continue };
            let Some(sub) = an.nombre(b"Subtype").map(|x| x.to_vec()) else { continue };
            if !QUITABLES.contains(&sub.as_slice()) || an.entero(b"F").unwrap_or(0) & 2 != 0 {
                continue;
            }
            let r: Vec<f64> = doc.lista(an.get(b"Rect")).iter().filter_map(Obj::num).collect();
            if r.len() != 4 || v.iter().any(|x: &Previa| x.obj == obj) {
                continue;
            }
            let texto = an.get(b"Contents").and_then(Obj::como_cadena).map(de_pdf).unwrap_or_default();
            let de_ru = an.get(b"NM").and_then(Obj::como_cadena).is_some_and(|n| n.starts_with(b"RuFlux-"));
            let clase = match sub.as_slice() {
                b"FreeText" => Clase::Texto,
                b"Stamp" if de_ru && texto == "\u{2713}" => Clase::Marca(true),
                b"Stamp" if de_ru && texto == "\u{2717}" => Clase::Marca(false),
                b"Stamp" => Clase::Firma,
                _ => Clase::Otra,
            };
            let tam = an.get(b"DA").and_then(Obj::como_cadena).and_then(tam_da).unwrap_or(12.0);
            v.push(Previa { obj, pagina, rect: [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])], clase, texto, tam });
        }
    }
    v
}

/// Dónde se ve un rectángulo del PDF en su página: u, v, ancho y alto en fracciones, desde arriba a la izquierda.
pub fn se_ve(doc: &mut Documento, pagina: usize, r: [f64; 4]) -> [f64; 4] {
    let (u0, v0) = doc.de_pdf(pagina, r[0], r[1]);
    let (u1, v1) = doc.de_pdf(pagina, r[2], r[3]);
    [u0.min(u1), v0.min(v1), (u1 - u0).abs(), (v1 - v0).abs()]
}

/// El rectángulo del PDF que se ve en `u`,`v` con ancho `w` y el alto que le toque para no deformarse respecto a `r`.
pub fn movido(doc: &mut Documento, pagina: usize, r: [f64; 4], u: f64, v: f64, w: f64) -> [f64; 4] {
    let [_, _, w0, h0] = se_ve(doc, pagina, r);
    let h = if w0 > 0.0 { h0 * w / w0 } else { h0 };
    let (x0, y0) = doc.a_pdf(pagina, u, v);
    let (x1, y1) = doc.a_pdf(pagina, u + w, v + h);
    [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]
}

/// Cambia de sitio (o de tamaño) una anotación: su apariencia se ajusta sola al rectángulo nuevo.
pub fn recoloca(doc: &mut Documento, obj: u32, rect: [f64; 4]) {
    let mut o = doc.obj(obj);
    if let Some(d) = o.como_dic_mut() {
        d.pon(b"Rect", Obj::lista_num(&rect));
        doc.pon(obj, o);
    }
}

/// Quita la anotación `obj` de su página (y su ventanita, si la tiene). En el archivo sigue estando el original.
pub fn quita(doc: &mut Documento, pagina: usize, obj: u32) {
    let Some(&pag) = doc.paginas().get(pagina) else { return };
    let ventanita = doc.obj(obj).como_dic().and_then(|d| d.get(b"Popup")).and_then(Obj::como_ref);
    let fuera = |l: Vec<Obj>| -> Vec<Obj> { l.into_iter().filter(|o| o.como_ref().is_none_or(|r| r != obj && Some(r) != ventanita)).collect() };
    let mut p = doc.obj(pag);
    let Some(d) = p.como_dic_mut() else { return };
    match d.get(b"Annots").cloned() {
        Some(Obj::Ref(n, _)) => {
            let l = match doc.obj(n) {
                Obj::Lista(l) => l,
                _ => return,
            };
            doc.pon(n, Obj::Lista(fuera(l)));
        }
        Some(Obj::Lista(l)) => {
            d.pon(b"Annots", Obj::Lista(fuera(l)));
            doc.pon(pag, p);
        }
        _ => {}
    }
}
