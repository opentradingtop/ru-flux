//! Los formatos de texto: TXT, Markdown, HTML y RTF para guardar; TXT, Markdown y los libros del Escritor de antes
//! (`.zes`) para abrir.
use crate::comun::*;
use crate::doc::*;
use crate::maqueta::{Titulo, numero_lista};
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use core::fmt::Write;
use ru_oficina::xml::escapa;

fn esc(s: &str) -> String {
    let mut o = String::new();
    escapa(&mut o, s);
    o
}

/// El texto de un párrafo, con los objetos como texto.
fn plano(d: &Documento, p: &Parrafo, titulos: &[Titulo]) -> String {
    let mut s = String::new();
    for c in &p.letras {
        match d.obj(c.c) {
            Some(Objeto::Indice) => {
                for t in titulos {
                    let _ = writeln!(s, "{}{}\t{}", "  ".repeat(t.nivel.saturating_sub(1) as usize), t.texto, t.pagina + 1);
                }
            }
            Some(o) => s += &texto_objeto(o),
            None if c.c == LINEA => s.push('\n'),
            None => s.push(c.c),
        }
    }
    s
}

/// Recorre los párrafos con la marca de lista de cada uno (viñeta o número).
fn con_marcas(ps: &[Parrafo]) -> Vec<String> {
    let mut cuenta = [0usize; 9];
    ps.iter()
        .map(|p| {
            let n = p.nivel.min(8) as usize;
            match p.lista {
                Lista::Nada => {
                    cuenta = [0; 9];
                    String::new()
                }
                Lista::Vinetas => String::from("\u{2022}"),
                Lista::Numeros => {
                    cuenta[n] += 1;
                    cuenta[n + 1..].iter_mut().for_each(|c| *c = 0);
                    numero_lista(cuenta[n], n as u8)
                }
            }
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------------------ TXT
pub fn a_txt(d: &Documento, titulos: &[Titulo]) -> String {
    let mut o = String::new();
    let marcas = con_marcas(&d.cuerpo);
    let mut i = 0;
    while i < d.cuerpo.len() {
        let p = &d.cuerpo[i];
        if p.celda.is_some() {
            let (b, filas, cols) = tabla_en(&d.cuerpo, i);
            for f in 0..filas {
                let celdas: Vec<String> = (0..cols)
                    .map(|c| d.cuerpo[i..b].iter().filter(|p| p.celda.is_some_and(|x| x.fila as usize == f && x.col as usize == c)).map(|p| plano(d, p, titulos)).collect::<Vec<_>>().join(" "))
                    .collect();
                o += &celdas.join("\t");
                o.push('\n');
            }
            o.push('\n');
            i = b;
            continue;
        }
        if p.salto && !o.is_empty() {
            o.push('\u{c}');
        }
        if p.lista != Lista::Nada {
            o += &"    ".repeat(p.nivel as usize);
            o += &marcas[i];
            o.push(' ');
        }
        let t = plano(d, p, titulos);
        o += &t;
        o.push('\n');
        if p.estilo.nivel() > 0 && !t.is_empty() {
            let raya = if p.estilo.nivel() == 1 { '=' } else { '-' };
            o.extend(core::iter::repeat_n(raya, t.chars().count()));
            o.push('\n');
        }
        if p.lista == Lista::Nada {
            o.push('\n');
        }
        i += 1;
    }
    o
}

// ------------------------------------------------------------------------------------------------------- Markdown
fn md_escapa(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '#' | '|' | '<' | '>') {
            o.push('\\');
        }
        o.push(c);
    }
    o
}
fn md_parrafo(d: &Documento, p: &Parrafo, titulos: &[Titulo]) -> String {
    let mut o = String::new();
    for t in trozos(p) {
        match t {
            Trozo::Texto(f, s) => {
                let fm = d.fmt(f);
                if p.estilo == Estilo::Codigo {
                    o += &s;
                    continue;
                }
                let (lim, fin) = (s.len() - s.trim_start().len(), s.trim_end().len());
                let (a, medio, z) = (&s[..lim], &s[lim..fin.max(lim)], &s[fin.max(lim)..]);
                let mut m = md_escapa(medio).replace(LINEA, "  \n").replace('\t', "    ");
                if !medio.is_empty() {
                    let titulo = p.estilo.nivel() > 0;
                    if fm.negrita && !titulo && fm.cursiva {
                        m = format!("***{m}***");
                    } else if fm.negrita && !titulo {
                        m = format!("**{m}**");
                    } else if fm.cursiva && p.estilo != Estilo::Cita {
                        m = format!("*{m}*");
                    }
                    if fm.tachado {
                        m = format!("~~{m}~~");
                    }
                    if fm.alto == 1 {
                        m = format!("<sup>{m}</sup>");
                    } else if fm.alto == -1 {
                        m = format!("<sub>{m}</sub>");
                    }
                    if let Some(u) = d.enlaces.get((fm.enlace as usize).wrapping_sub(1)).filter(|_| fm.enlace > 0) {
                        m = format!("[{m}]({u})");
                    }
                }
                o += a;
                o += &m;
                o += z;
            }
            Trozo::Objeto(_, c) => match d.obj(c) {
                Some(Objeto::Indice) => {
                    for t in titulos {
                        let _ = writeln!(o, "{}- {}", "  ".repeat(t.nivel.saturating_sub(1) as usize), md_escapa(&t.texto));
                    }
                }
                Some(Objeto::Imagen(_)) => o += "![imagen]()",
                Some(x) => o += &md_escapa(&texto_objeto(x)),
                None => {}
            },
        }
    }
    o
}
pub fn a_md(d: &Documento, titulos: &[Titulo]) -> String {
    let mut o = String::new();
    let mut i = 0;
    let ps = &d.cuerpo;
    while i < ps.len() {
        let p = &ps[i];
        if p.celda.is_some() {
            let (b, filas, cols) = tabla_en(ps, i);
            for f in 0..filas {
                o.push('|');
                for c in 0..cols {
                    let t: Vec<String> = ps[i..b].iter().filter(|p| p.celda.is_some_and(|x| x.fila as usize == f && x.col as usize == c)).map(|p| md_parrafo(d, p, titulos).replace('\n', " ")).collect();
                    let _ = write!(o, " {} |", t.join(" "));
                }
                o.push('\n');
                if f == 0 {
                    o += "|";
                    o += &" --- |".repeat(cols);
                    o.push('\n');
                }
            }
            o.push('\n');
            i = b;
            continue;
        }
        if p.estilo == Estilo::Codigo {
            o += "```\n";
            while i < ps.len() && ps[i].estilo == Estilo::Codigo && ps[i].celda.is_none() {
                o += &plano(d, &ps[i], titulos);
                o.push('\n');
                i += 1;
            }
            o += "```\n\n";
            continue;
        }
        let t = md_parrafo(d, p, titulos);
        match p.estilo {
            Estilo::Titulo | Estilo::T1 => o += "# ",
            Estilo::Subtitulo | Estilo::T2 => o += "## ",
            Estilo::T3 => o += "### ",
            Estilo::Cita => o += "> ",
            _ => {}
        }
        match p.lista {
            Lista::Vinetas => o += &format!("{}- ", "  ".repeat(p.nivel as usize)),
            Lista::Numeros => o += &format!("{}1. ", "   ".repeat(p.nivel as usize)),
            Lista::Nada => {}
        }
        o += &t;
        o.push('\n');
        let sigue_lista = p.lista != Lista::Nada && ps.get(i + 1).is_some_and(|q| q.lista != Lista::Nada && q.celda.is_none());
        if !sigue_lista {
            o.push('\n');
        }
        i += 1;
    }
    o
}

// ----------------------------------------------------------------------------------------------------------- HTML
fn base64(d: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                o.push(A[(v >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                o.push('=');
            }
        }
    }
    o
}
fn html_parrafo(d: &Documento, p: &Parrafo, titulos: &[Titulo]) -> String {
    let base = p.estilo.formato();
    let mut o = String::new();
    for t in trozos(p) {
        match t {
            Trozo::Texto(f, s) => {
                let fm = d.fmt(f);
                let mut estilo = String::new();
                if fm.familia != base.familia {
                    let _ = write!(estilo, "font-family:'{}';", fm.familia.nombre());
                }
                if (fm.tam - base.tam).abs() > 0.01 {
                    let _ = write!(estilo, "font-size:{}pt;", dec(fm.tam));
                }
                if fm.color != base.color {
                    let _ = write!(estilo, "color:#{};", hex(fm.color));
                }
                if fm.fondo != SIN {
                    let _ = write!(estilo, "background:#{};", hex(fm.fondo));
                }
                let mut m = esc(&s).replace(LINEA, "<br>").replace('\t', "&emsp;");
                if !estilo.is_empty() {
                    m = format!("<span style=\"{estilo}\">{m}</span>");
                }
                if fm.negrita != base.negrita {
                    m = if fm.negrita { format!("<b>{m}</b>") } else { format!("<span style=\"font-weight:normal\">{m}</span>") };
                }
                if fm.cursiva != base.cursiva {
                    m = if fm.cursiva { format!("<i>{m}</i>") } else { format!("<span style=\"font-style:normal\">{m}</span>") };
                }
                if fm.subrayado {
                    m = format!("<u>{m}</u>");
                }
                if fm.tachado {
                    m = format!("<s>{m}</s>");
                }
                if fm.alto == 1 {
                    m = format!("<sup>{m}</sup>");
                } else if fm.alto == -1 {
                    m = format!("<sub>{m}</sub>");
                }
                if let Some(u) = d.enlaces.get((fm.enlace as usize).wrapping_sub(1)).filter(|_| fm.enlace > 0) {
                    m = format!("<a href=\"{}\">{m}</a>", esc(u));
                }
                o += &m;
            }
            Trozo::Objeto(_, c) => match d.obj(c) {
                Some(Objeto::Imagen(i)) => {
                    let tipo = if i.es_jpeg() { "image/jpeg" } else { "image/png" };
                    let _ = write!(o, "<img src=\"data:{tipo};base64,{}\" style=\"width:{}pt;height:{}pt\" alt=\"\">", base64(&i.datos), dec(i.ancho), dec(i.alto));
                }
                Some(Objeto::Campo(k)) => match k.tipo {
                    TipoCampo::Casilla => {
                        let _ = write!(o, "<input type=\"checkbox\" name=\"{}\"{}>", esc(&k.nombre), if k.marcada { " checked" } else { "" });
                    }
                    TipoCampo::Opcion => {
                        let v = k.opciones.first().cloned().unwrap_or_default();
                        let _ = write!(o, "<input type=\"radio\" name=\"{}\" value=\"{}\"{}>", esc(&k.nombre), esc(&v), if k.marcada { " checked" } else { "" });
                    }
                    TipoCampo::Lista => {
                        let _ = write!(o, "<select name=\"{}\">", esc(&k.nombre));
                        for x in &k.opciones {
                            let _ = write!(o, "<option{}>{}</option>", if *x == k.valor { " selected" } else { "" }, esc(x));
                        }
                        o += "</select>";
                    }
                    TipoCampo::Firma => {
                        let _ = write!(o, "<span class=\"firma\">{}</span>", esc(&k.nombre));
                    }
                    TipoCampo::Texto => {
                        let _ = write!(o, "<input type=\"text\" name=\"{}\" value=\"{}\" placeholder=\"{}\" style=\"width:{}pt\">", esc(&k.nombre), esc(&k.valor), esc(&k.ayuda), dec(k.ancho));
                    }
                },
                Some(Objeto::Indice) => {
                    o += "<nav class=\"indice\">";
                    for (n, t) in titulos.iter().enumerate() {
                        let _ = write!(o, "<div class=\"n{}\"><a href=\"#t{n}\">{}</a></div>", t.nivel, esc(&t.texto));
                    }
                    o += "</nav>";
                }
                Some(x) => o += &esc(&texto_objeto(x)),
                None => {}
            },
        }
    }
    o
}
pub fn a_html(d: &Documento, titulos: &[Titulo]) -> String {
    let n = Formato::default();
    let mut o = format!(
        "<!doctype html>\n<html lang=\"es\"><head><meta charset=\"utf-8\"><title>{}</title><style>\nbody{{max-width:{}pt;margin:40px auto;padding:0 20px;font-family:'{}',sans-serif;font-size:{}pt;line-height:1.4;color:#000}}\nh1,h2,h3{{color:#1F3864}} .titulo{{font-size:26pt;margin:0 0 6pt}} .subtitulo{{font-size:15pt;color:#595959}}\nblockquote{{font-family:'Times New Roman',serif;font-style:italic;color:#404040}} pre{{font-family:'Courier New',monospace}}\ntable{{border-collapse:collapse;width:100%}} td{{border:0.5pt solid #7f7f7f;padding:4pt;vertical-align:top}}\n.salto{{break-before:page}} .indice a{{text-decoration:none;color:inherit}} .indice .n2{{margin-left:14pt}} .indice .n3{{margin-left:28pt}}\n.firma{{display:inline-block;width:200pt;border-bottom:1px solid #404040;color:#7f7f7f;font-size:7pt}}\n</style></head><body>\n",
        esc(if d.titulo.is_empty() { "Documento" } else { &d.titulo }),
        dec(d.hoja.ancho - d.hoja.margenes[1] - d.hoja.margenes[3]),
        n.familia.nombre(),
        dec(n.tam)
    );
    let ps = &d.cuerpo;
    let mut i = 0;
    let mut listas: Vec<Lista> = Vec::new();
    let cierra_listas = |o: &mut String, listas: &mut Vec<Lista>, hasta: usize| {
        while listas.len() > hasta {
            *o += if listas.pop() == Some(Lista::Numeros) { "</li></ol>" } else { "</li></ul>" };
        }
    };
    while i < ps.len() {
        let p = &ps[i];
        if p.celda.is_some() {
            cierra_listas(&mut o, &mut listas, 0);
            let (b, filas, cols) = tabla_en(ps, i);
            o += "<table>";
            for f in 0..filas {
                o += "<tr>";
                for c in 0..cols {
                    o += "<td>";
                    for q in ps[i..b].iter().filter(|p| p.celda.is_some_and(|x| x.fila as usize == f && x.col as usize == c)) {
                        let _ = write!(o, "<p style=\"margin:0\">{}</p>", html_parrafo(d, q, titulos));
                    }
                    o += "</td>";
                }
                o += "</tr>";
            }
            o += "</table>\n";
            i = b;
            continue;
        }
        let nivel = if p.lista == Lista::Nada { 0 } else { p.nivel as usize + 1 };
        if nivel < listas.len() || (nivel > 0 && nivel == listas.len() && listas.last() != Some(&p.lista)) {
            let hasta = if nivel == listas.len() { nivel - 1 } else { nivel };
            cierra_listas(&mut o, &mut listas, hasta);
        }
        if nivel > 0 {
            if nivel == listas.len() {
                o += "</li>";
            }
            while listas.len() < nivel {
                o += if p.lista == Lista::Numeros { "<ol>" } else { "<ul>" };
                listas.push(p.lista);
                if listas.len() < nivel {
                    o += "<li>";
                }
            }
            o += "<li>";
        }
        let mut estilo = String::new();
        match p.alin {
            Alin::Centro => estilo += "text-align:center;",
            Alin::Dcha => estilo += "text-align:right;",
            Alin::Just => estilo += "text-align:justify;",
            Alin::Izq => {}
        }
        if p.sangria > 0.0 {
            let _ = write!(estilo, "margin-left:{}pt;", dec(p.sangria));
        }
        let mut clase = String::from(if p.salto { " class=\"salto\"" } else { "" });
        let marca = titulos.iter().position(|t| t.p == i).map(|k| format!(" id=\"t{k}\"")).unwrap_or_default();
        let (abre, cierra) = match p.estilo {
            Estilo::Titulo => {
                clase = String::from(if p.salto { " class=\"titulo salto\"" } else { " class=\"titulo\"" });
                ("h1", "h1")
            }
            Estilo::Subtitulo => {
                clase = String::from(" class=\"subtitulo\"");
                ("p", "p")
            }
            Estilo::T1 => ("h1", "h1"),
            Estilo::T2 => ("h2", "h2"),
            Estilo::T3 => ("h3", "h3"),
            Estilo::Cita => ("blockquote", "blockquote"),
            Estilo::Codigo => ("pre", "pre"),
            Estilo::Normal => ("p", "p"),
        };
        let st = if estilo.is_empty() { String::new() } else { format!(" style=\"{estilo}\"") };
        let cuerpo = html_parrafo(d, p, titulos);
        if nivel > 0 {
            o += &cuerpo;
        } else {
            let _ = writeln!(o, "<{abre}{clase}{marca}{st}>{}</{cierra}>", if cuerpo.is_empty() { "<br>".into() } else { cuerpo });
        }
        i += 1;
    }
    cierra_listas(&mut o, &mut listas, 0);
    o + "\n</body></html>\n"
}

// ------------------------------------------------------------------------------------------------------------ RTF
fn rtf_texto(o: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '\\' | '{' | '}' => {
                o.push('\\');
                o.push(c);
            }
            '\t' => *o += "\\tab ",
            LINEA => *o += "\\line ",
            c if (c as u32) < 128 => o.push(c),
            c => {
                let mut u = [0u16; 2];
                for x in c.encode_utf16(&mut u) {
                    let _ = write!(o, "\\u{}?", *x as i16);
                }
            }
        }
    }
}
pub fn a_rtf(d: &Documento, titulos: &[Titulo]) -> Vec<u8> {
    let mut colores: Vec<u32> = vec![0];
    for f in &d.formatos {
        for c in [f.color, f.fondo] {
            if c != SIN && !colores.contains(&c) {
                colores.push(c);
            }
        }
    }
    let mut o = String::from("{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0\\fswiss Arial;}{\\f1\\froman Times New Roman;}{\\f2\\fmodern Courier New;}}\n{\\colortbl;");
    for c in &colores {
        let _ = write!(o, "\\red{}\\green{}\\blue{};", (c >> 16) & 255, (c >> 8) & 255, c & 255);
    }
    o += "}\n";
    let h = d.hoja;
    let tw = |v: f32| twips(v);
    let _ = writeln!(o, "\\paperw{}\\paperh{}\\margt{}\\margr{}\\margb{}\\margl{}", tw(h.ancho), tw(h.alto), tw(h.margenes[0]), tw(h.margenes[1]), tw(h.margenes[2]), tw(h.margenes[3]));
    let color = |c: u32| colores.iter().position(|x| *x == c).unwrap_or(0) + 1;
    let familia = |f: Familia| match f {
        Familia::Sans => 0,
        Familia::Serif => 1,
        Familia::Mono => 2,
    };
    let marcas = con_marcas(&d.cuerpo);
    let parrafo = |o: &mut String, p: &Parrafo, marca: &str, en_tabla: bool| {
        *o += "\\pard\\plain";
        if en_tabla {
            *o += "\\intbl";
        }
        if p.salto {
            *o += "\\pagebb";
        }
        match p.alin {
            Alin::Centro => *o += "\\qc",
            Alin::Dcha => *o += "\\qr",
            Alin::Just => *o += "\\qj",
            Alin::Izq => {}
        }
        let (antes, despues, izq) = p.estilo.espacios();
        let mut sangria = izq + p.sangria;
        if p.lista != Lista::Nada {
            sangria += (p.nivel as f32 + 1.0) * 18.0;
            let _ = write!(o, "\\fi-360");
        }
        let _ = write!(o, "\\li{}\\sb{}\\sa{}\\sl{}\\slmult1", twips(sangria), twips(antes), twips(despues), p.interlineado as u32 * 240 / 100);
        if p.estilo.nivel() > 0 {
            let _ = write!(o, "\\outlinelevel{}", p.estilo.nivel() - 1);
        }
        *o += " ";
        if !marca.is_empty() {
            let f = d.fmt(p.letras.first().map_or(p.vacio, |c| c.f));
            let _ = write!(o, "{{\\f{}\\fs{} ", familia(f.familia), (f.tam * 2.0) as i64);
            rtf_texto(o, marca);
            *o += "\\tab}";
        }
        for t in trozos(p) {
            let (f, s) = match t {
                Trozo::Texto(f, s) => (f, s),
                Trozo::Objeto(f, c) => match d.obj(c) {
                    Some(Objeto::Imagen(i)) => {
                        let tipo = if i.es_jpeg() { "\\jpegblip" } else { "\\pngblip" };
                        let _ = write!(o, "{{\\pict{tipo}\\picwgoal{}\\pichgoal{} ", twips(i.ancho), twips(i.alto));
                        for b in i.datos.iter() {
                            let _ = write!(o, "{b:02x}");
                        }
                        *o += "}";
                        continue;
                    }
                    Some(Objeto::Pagina) => {
                        *o += "{\\field{\\*\\fldinst PAGE}{\\fldrslt 1}}";
                        continue;
                    }
                    Some(Objeto::Paginas) => {
                        *o += "{\\field{\\*\\fldinst NUMPAGES}{\\fldrslt 1}}";
                        continue;
                    }
                    Some(Objeto::Indice) => {
                        for t in titulos {
                            rtf_texto(o, &format!("{}{}\t{}", "    ".repeat(t.nivel.saturating_sub(1) as usize), t.texto, t.pagina + 1));
                            *o += "\\line ";
                        }
                        continue;
                    }
                    Some(x) => (f, texto_objeto(x)),
                    None => continue,
                },
            };
            let fm = d.fmt(f);
            let _ = write!(o, "{{\\f{}\\fs{}", familia(fm.familia), (fm.tam * 2.0).round_() as i64);
            if fm.negrita {
                *o += "\\b";
            }
            if fm.cursiva {
                *o += "\\i";
            }
            if fm.subrayado {
                *o += "\\ul";
            }
            if fm.tachado {
                *o += "\\strike";
            }
            if fm.alto == 1 {
                *o += "\\super";
            } else if fm.alto == -1 {
                *o += "\\sub";
            }
            if fm.color != 0 {
                let _ = write!(o, "\\cf{}", color(fm.color));
            }
            if fm.fondo != SIN {
                let _ = write!(o, "\\chcbpat{}\\highlight{}", color(fm.fondo), color(fm.fondo));
            }
            *o += " ";
            rtf_texto(o, &s);
            *o += "}";
        }
    };
    let ps = &d.cuerpo;
    let mut i = 0;
    while i < ps.len() {
        if ps[i].celda.is_some() {
            let (b, filas, cols) = tabla_en(ps, i);
            let ancho = twips(h.ancho - h.margenes[1] - h.margenes[3]) / cols as i64;
            for f in 0..filas {
                o += "\\trowd\\trgaph80";
                for c in 0..cols {
                    let _ = write!(o, "\\clbrdrt\\brdrs\\brdrw10\\clbrdrl\\brdrs\\brdrw10\\clbrdrb\\brdrs\\brdrw10\\clbrdrr\\brdrs\\brdrw10\\cellx{}", ancho * (c as i64 + 1));
                }
                o += "\n";
                for c in 0..cols {
                    let dentro: Vec<&Parrafo> = ps[i..b].iter().filter(|p| p.celda.is_some_and(|x| x.fila as usize == f && x.col as usize == c)).collect();
                    for (k, p) in dentro.iter().enumerate() {
                        parrafo(&mut o, p, "", true);
                        if k + 1 < dentro.len() {
                            o += "\\par ";
                        }
                    }
                    if dentro.is_empty() {
                        o += "\\pard\\intbl ";
                    }
                    o += "\\cell\n";
                }
                o += "\\row\n";
            }
            o += "\\pard\n";
            i = b;
            continue;
        }
        parrafo(&mut o, &ps[i], &marcas[i], false);
        o += "\\par\n";
        i += 1;
    }
    o += "}\n";
    o.into_bytes()
}
trait Redondo {
    fn round_(self) -> f32;
}
impl Redondo for f32 {
    fn round_(self) -> f32 { ru_oficina::mates::Mates::redondo(self) }
}

// ----------------------------------------------------------------------------------------------------------- Abrir
/// Un texto plano: cada línea, un párrafo (una línea en blanco separa párrafos si el texto viene partido en líneas).
pub fn de_txt(t: &str) -> Documento {
    let mut d = Documento::nuevo();
    d.cuerpo.clear();
    let t = t.strip_prefix('\u{feff}').unwrap_or(t).replace("\r\n", "\n").replace('\r', "\n");
    for (k, trozo) in t.split('\u{c}').enumerate() {
        for (j, l) in trozo.split('\n').enumerate() {
            let mut p = d.escribe(Estilo::Normal, l);
            p.salto = k > 0 && j == 0;
            d.cuerpo.push(p);
        }
    }
    while d.cuerpo.len() > 1 && d.cuerpo.last().is_some_and(|p| p.letras.is_empty()) {
        d.cuerpo.pop();
    }
    if d.cuerpo.is_empty() {
        let p = d.parrafo(Estilo::Normal);
        d.cuerpo.push(p);
    }
    d
}

/// Lo de dentro de una línea de Markdown: **negrita**, *cursiva*, ~~tachado~~, `código` y [enlaces](url).
fn md_linea(d: &mut Documento, p: &mut Parrafo, t: &str) {
    let base = d.fmt(p.vacio);
    let c: Vec<char> = t.chars().collect();
    let (mut neg, mut cur, mut tach, mut codigo) = (false, false, false, false);
    let mut enlace_ini: Option<usize> = None;
    let mut i = 0;
    let pon = |d: &mut Documento, p: &mut Parrafo, ch: char, neg: bool, cur: bool, tach: bool, codigo: bool| {
        let f = Formato { negrita: base.negrita || neg, cursiva: base.cursiva || cur, tachado: tach, familia: if codigo { Familia::Mono } else { base.familia }, ..base };
        let n = d.formato(f);
        p.letras.push(Car { c: ch, f: n });
    };
    while i < c.len() {
        let ch = c[i];
        let sig = c.get(i + 1).copied();
        if codigo && ch != '`' {
            pon(d, p, ch, neg, cur, tach, true);
            i += 1;
            continue;
        }
        match ch {
            '\\' if sig.is_some() => {
                pon(d, p, sig.unwrap(), neg, cur, tach, codigo);
                i += 2;
                continue;
            }
            '`' => codigo = !codigo,
            '*' | '_' if sig == Some(ch) => {
                neg = !neg;
                i += 2;
                continue;
            }
            '*' | '_' if (ch == '*' || i == 0 || !c[i - 1].is_alphanumeric()) && (cur || sig.is_some_and(|s| !s.is_whitespace())) => cur = !cur,
            '~' if sig == Some('~') => {
                tach = !tach;
                i += 2;
                continue;
            }
            '[' => {
                enlace_ini = Some(p.letras.len());
            }
            ']' if enlace_ini.is_some() && sig == Some('(') => {
                let resto: String = c[i + 2..].iter().collect();
                if let Some(f) = resto.find(')') {
                    let url = String::from(&resto[..f]);
                    d.enlaces.push(url);
                    let k = d.enlaces.len() as u16;
                    for x in &mut p.letras[enlace_ini.unwrap()..] {
                        let fm = Formato { enlace: k, ..d.fmt(x.f) };
                        x.f = d.formato(fm);
                    }
                    i += 2 + resto[..f].chars().count() + 1;
                    enlace_ini = None;
                    continue;
                }
                pon(d, p, ch, neg, cur, tach, codigo);
            }
            _ => pon(d, p, ch, neg, cur, tach, codigo),
        }
        i += 1;
    }
}

pub fn de_md(t: &str) -> Documento {
    let mut d = Documento::nuevo();
    d.cuerpo.clear();
    let t = t.replace("\r\n", "\n");
    let lineas: Vec<&str> = t.split('\n').collect();
    let mut i = 0;
    let mut tabla = 0u32;
    let mut vacio_antes = true;
    while i < lineas.len() {
        let l = lineas[i];
        let s = l.trim_start();
        let sangria = l.len() - s.len();
        if s.starts_with("```") {
            i += 1;
            while i < lineas.len() && !lineas[i].trim_start().starts_with("```") {
                let p = d.escribe(Estilo::Codigo, lineas[i]);
                d.cuerpo.push(p);
                i += 1;
            }
            i += 1;
            continue;
        }
        if s.is_empty() {
            vacio_antes = true;
            i += 1;
            continue;
        }
        // una tabla: | a | b | y debajo | --- | --- |
        if s.starts_with('|') && lineas.get(i + 1).is_some_and(|x| x.trim().starts_with('|') && x.contains("---")) {
            tabla += 1;
            let mut fila = 0u16;
            let mut k = i;
            while k < lineas.len() && lineas[k].trim_start().starts_with('|') {
                if k != i + 1 {
                    let celdas: Vec<&str> = lineas[k].trim().trim_matches('|').split('|').collect();
                    for (col, c) in celdas.iter().enumerate().take(20) {
                        let mut p = d.parrafo(Estilo::Normal);
                        p.interlineado = 100;
                        md_linea(&mut d, &mut p, c.trim());
                        p.celda = Some(Celda { tabla, fila, col: col as u16 });
                        d.cuerpo.push(p);
                    }
                    fila += 1;
                }
                k += 1;
            }
            i = k;
            continue;
        }
        let (estilo, resto) = if let Some(r) = s.strip_prefix("### ") {
            (Estilo::T3, r)
        } else if let Some(r) = s.strip_prefix("## ") {
            (Estilo::T2, r)
        } else if let Some(r) = s.strip_prefix("# ") {
            (Estilo::T1, r)
        } else if let Some(r) = s.strip_prefix("> ") {
            (Estilo::Cita, r)
        } else {
            (Estilo::Normal, s)
        };
        let mut p = d.parrafo(estilo);
        let mut texto = resto;
        if estilo == Estilo::Normal {
            if let Some(r) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")).or_else(|| s.strip_prefix("+ ")) {
                p.lista = Lista::Vinetas;
                texto = r;
            } else if let Some(k) = s.find(". ").filter(|k| *k > 0 && *k < 4 && s[..*k].chars().all(|c| c.is_ascii_digit())) {
                p.lista = Lista::Numeros;
                texto = &s[k + 2..];
            }
            if p.lista != Lista::Nada {
                p.nivel = (sangria / 2).min(8) as u8;
            }
        }
        // un párrafo de Markdown sigue en la línea siguiente si no hay línea en blanco
        if p.lista == Lista::Nada && estilo == Estilo::Normal && !vacio_antes && let Some(ultimo) = d.cuerpo.last_mut() && ultimo.estilo == Estilo::Normal && ultimo.lista == Lista::Nada && ultimo.celda.is_none() {
            let mut q = core::mem::take(ultimo);
            let f = q.letras.last().map_or(q.vacio, |c| c.f);
            q.letras.push(Car { c: ' ', f });
            md_linea(&mut d, &mut q, texto.trim_end());
            *d.cuerpo.last_mut().unwrap() = q;
            i += 1;
            continue;
        }
        let duro = texto.ends_with("  ");
        md_linea(&mut d, &mut p, texto.trim_end());
        if duro {
            let f = p.letras.last().map_or(p.vacio, |c| c.f);
            p.letras.push(Car { c: LINEA, f });
        }
        d.cuerpo.push(p);
        vacio_antes = estilo != Estilo::Normal;
        i += 1;
    }
    if d.cuerpo.last().is_none_or(|p| p.celda.is_some()) {
        let p = d.parrafo(Estilo::Normal);
        d.cuerpo.push(p);
    }
    d
}

/// Un libro del Escritor de antes: el título, y cada sección con su nombre como título 1.
pub fn de_zes(t: &str) -> Option<Documento> {
    let resto = t.strip_prefix("ZESCRITOR1\n")?;
    let (titulo, secciones) = resto.split_once('\n').unwrap_or((resto, ""));
    let mut d = Documento::nuevo();
    d.cuerpo.clear();
    d.titulo = titulo.into();
    if !titulo.is_empty() {
        let p = d.escribe(Estilo::Titulo, titulo);
        d.cuerpo.push(p);
    }
    let mut primera = true;
    for s in secciones.split('\u{1e}').skip(1) {
        let (nombre, texto) = s.split_once('\n').unwrap_or((s, ""));
        if texto.trim().is_empty() {
            continue;
        }
        let mut h = d.escribe(Estilo::T1, nombre);
        h.salto = !primera || !titulo.is_empty();
        primera = false;
        d.cuerpo.push(h);
        for l in texto.split('\n') {
            let p = d.escribe(Estilo::Normal, l);
            d.cuerpo.push(p);
        }
    }
    if d.cuerpo.is_empty() {
        let p = d.parrafo(Estilo::Normal);
        d.cuerpo.push(p);
    }
    Some(d)
}
