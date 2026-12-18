//! ODT (LibreOffice, OpenDocument): escribir y leer. Los estilos con los nombres de LibreOffice («Heading 1»...), listas,
//! tablas, imágenes, enlaces, cabecera y pie con el número de página, el índice como un índice de verdad y los campos de
//! formulario como campos de entrada y listas desplegables.
use crate::comun::*;
use crate::doc::*;
use crate::maqueta::Titulo;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use ru_oficina::xml::{Hijo, Nodo, arbol, atributo, escapa};
use ru_oficina::zip::{self, Zip};

const NS: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" office:version=\"1.3\"";

fn nombre_estilo(e: Estilo) -> &'static str {
    match e {
        Estilo::Normal => "Standard",
        Estilo::Titulo => "Title",
        Estilo::Subtitulo => "Subtitle",
        Estilo::T1 => "Heading_20_1",
        Estilo::T2 => "Heading_20_2",
        Estilo::T3 => "Heading_20_3",
        Estilo::Cita => "Quotations",
        Estilo::Codigo => "Preformatted_20_Text",
    }
}
fn visible_estilo(e: Estilo) -> &'static str {
    match e {
        Estilo::Normal => "Standard",
        Estilo::Titulo => "Title",
        Estilo::Subtitulo => "Subtitle",
        Estilo::T1 => "Heading 1",
        Estilo::T2 => "Heading 2",
        Estilo::T3 => "Heading 3",
        Estilo::Cita => "Quotations",
        Estilo::Codigo => "Preformatted Text",
    }
}
fn esc(s: &str) -> String {
    let mut o = String::new();
    escapa(&mut o, s);
    o
}
fn pt(v: f32) -> String { format!("{}pt", dec(v)) }

/// Las propiedades de letra que cambian respecto a `base`.
fn props_texto(f: &Formato, base: &Formato) -> String {
    let mut s = String::new();
    if f.familia != base.familia {
        s += &format!(" style:font-name=\"{0}\" fo:font-family=\"'{0}'\"", f.familia.nombre());
    }
    if (f.tam - base.tam).abs() > 0.01 {
        s += &format!(" fo:font-size=\"{}\"", pt(f.tam));
    }
    if f.negrita != base.negrita {
        s += if f.negrita { " fo:font-weight=\"bold\"" } else { " fo:font-weight=\"normal\"" };
    }
    if f.cursiva != base.cursiva {
        s += if f.cursiva { " fo:font-style=\"italic\"" } else { " fo:font-style=\"normal\"" };
    }
    if f.subrayado {
        s += " style:text-underline-style=\"solid\" style:text-underline-width=\"auto\" style:text-underline-color=\"font-color\"";
    }
    if f.tachado {
        s += " style:text-line-through-style=\"solid\"";
    }
    if f.color != base.color {
        s += &format!(" fo:color=\"#{}\"", hex(f.color).to_lowercase());
    }
    if f.fondo != SIN {
        s += &format!(" fo:background-color=\"#{}\"", hex(f.fondo).to_lowercase());
    }
    if f.alto != 0 {
        s += if f.alto > 0 { " style:text-position=\"super 58%\"" } else { " style:text-position=\"sub 58%\"" };
    }
    s
}

#[derive(Default)]
struct Registro {
    textos: Vec<String>,
    parrafos: Vec<(String, String)>,
    medios: Vec<(String, Vec<u8>)>,
    tablas: Vec<(usize, f32)>,
}
impl Registro {
    fn texto(&mut self, props: String) -> String {
        let i = self.textos.iter().position(|x| *x == props).unwrap_or_else(|| {
            self.textos.push(props);
            self.textos.len() - 1
        });
        format!("T{}", i + 1)
    }
    fn parrafo(&mut self, padre: &str, props: String, texto: String) -> String {
        let clave = (String::from(padre), format!("{props}|{texto}"));
        let i = self.parrafos.iter().position(|x| *x == clave).unwrap_or_else(|| {
            self.parrafos.push(clave);
            self.parrafos.len() - 1
        });
        format!("P{}", i + 1)
    }
    fn automaticos(&self) -> String {
        let mut s = String::new();
        for (i, t) in self.textos.iter().enumerate() {
            s += &format!("<style:style style:name=\"T{}\" style:family=\"text\"><style:text-properties{t}/></style:style>", i + 1);
        }
        for (i, (padre, props)) in self.parrafos.iter().enumerate() {
            let (pp, tp) = props.split_once('|').unwrap_or((props, ""));
            s += &format!("<style:style style:name=\"P{}\" style:family=\"paragraph\" style:parent-style-name=\"{padre}\"><style:paragraph-properties{pp}/>", i + 1);
            if !tp.is_empty() {
                s += &format!("<style:text-properties{tp}/>");
            }
            s += "</style:style>";
        }
        for (k, (cols, ancho)) in self.tablas.iter().enumerate() {
            let n = k + 1;
            s += &format!("<style:style style:name=\"Tabla{n}\" style:family=\"table\"><style:table-properties style:width=\"{}\" table:align=\"left\"/></style:style>", pt(*ancho));
            s += &format!("<style:style style:name=\"Tabla{n}.A\" style:family=\"table-column\"><style:table-column-properties style:column-width=\"{}\"/></style:style>", pt(ancho / *cols as f32));
            s += &format!("<style:style style:name=\"Tabla{n}.C\" style:family=\"table-cell\"><style:table-cell-properties fo:padding=\"4pt\" fo:border=\"0.5pt solid #7f7f7f\"/></style:style>");
        }
        s
    }
}

struct Escribe<'a> {
    d: &'a Documento,
    r: Registro,
    titulos: &'a [Titulo],
    util: f32,
}

impl Escribe<'_> {
    fn texto(o: &mut String, t: &str, inicio: &mut bool) {
        let mut espacios = 0;
        let suelta = |o: &mut String, n: &mut usize, inicio: bool| {
            if *n == 0 {
                return;
            }
            let (primero, resto) = if inicio { (0, *n) } else { (1, *n - 1) };
            if primero == 1 {
                o.push(' ');
            }
            if resto > 0 {
                *o += &format!("<text:s text:c=\"{resto}\"/>");
            }
            *n = 0;
        };
        for c in t.chars() {
            if c == ' ' {
                espacios += 1;
                continue;
            }
            suelta(o, &mut espacios, *inicio);
            *inicio = false;
            match c {
                '\t' => *o += "<text:tab/>",
                LINEA => *o += "<text:line-break/>",
                c => {
                    let mut b = [0u8; 4];
                    escapa(o, c.encode_utf8(&mut b));
                }
            }
        }
        suelta(o, &mut espacios, *inicio);
        if espacios == 0 && !t.is_empty() {
            *inicio = false;
        }
    }
    fn campo(&mut self, o: &mut String, k: &Campo) {
        let tipo = match k.tipo {
            TipoCampo::Texto => "texto",
            TipoCampo::Casilla => "casilla",
            TipoCampo::Opcion => "opcion",
            TipoCampo::Lista => "lista",
            TipoCampo::Firma => "firma",
        };
        let opcion = if k.tipo == TipoCampo::Opcion { k.opciones.first().cloned().unwrap_or_default() } else { String::new() };
        let etiqueta = format!("ruflux|{tipo}|{}|{}|{}|{}", dec(k.ancho), dec(k.alto), k.nombre.replace('|', "/"), opcion.replace('|', "/"));
        let valor = match k.tipo {
            TipoCampo::Casilla => (if k.marcada { "\u{2612}" } else { "\u{2610}" }).into(),
            TipoCampo::Opcion => (if k.marcada { "\u{25C9}" } else { "\u{25CB}" }).into(),
            _ => texto_objeto(&Objeto::Campo(k.clone())),
        };
        if k.tipo == TipoCampo::Lista {
            *o += &format!("<text:drop-down text:name=\"{}\">", esc(&etiqueta));
            for x in &k.opciones {
                *o += &format!("<text:label text:value=\"{}\"{}/>", esc(x), if *x == k.valor { " text:current-selected=\"true\"" } else { "" });
            }
            *o += &format!("{}</text:drop-down>", esc(&valor));
        } else {
            *o += &format!("<text:text-input text:description=\"{}\">{}</text:text-input>", esc(&etiqueta), esc(&valor));
        }
    }
    fn imagen(&mut self, o: &mut String, i: &Imagen) {
        let ext = if i.es_jpeg() { "jpg" } else { "png" };
        let n = self.r.medios.len() + 1;
        let nombre = format!("Pictures/imagen{n}.{ext}");
        self.r.medios.push((nombre.clone(), (*i.datos).clone()));
        *o += &format!(
            "<draw:frame draw:name=\"Imagen{n}\" text:anchor-type=\"as-char\" svg:width=\"{}\" svg:height=\"{}\" draw:z-index=\"0\"><draw:image xlink:href=\"{nombre}\" xlink:type=\"simple\" xlink:show=\"embed\" xlink:actuate=\"onLoad\"/></draw:frame>",
            pt(i.ancho),
            pt(i.alto)
        );
    }
    fn indice(&mut self, o: &mut String) {
        *o += "<text:table-of-content text:protected=\"true\" text:name=\"Índice\"><text:table-of-content-source text:outline-level=\"3\"><text:index-title-template/>";
        for k in 1..=3 {
            *o += &format!("<text:table-of-content-entry-template text:outline-level=\"{k}\" text:style-name=\"Contents_20_{k}\"><text:index-entry-link-start/><text:index-entry-text/><text:index-entry-tab-stop style:type=\"right\" style:leader-char=\".\"/><text:index-entry-page-number/><text:index-entry-link-end/></text:table-of-content-entry-template>");
        }
        *o += "</text:table-of-content-source><text:index-body>";
        for t in self.titulos {
            *o += &format!("<text:p text:style-name=\"Contents_20_{}\">", t.nivel.clamp(1, 3));
            let mut ini = true;
            Self::texto(o, &t.texto, &mut ini);
            *o += &format!("<text:tab/>{}</text:p>", t.pagina + 1);
        }
        if self.titulos.is_empty() {
            *o += "<text:p text:style-name=\"Contents_20_1\"/>";
        }
        *o += "</text:index-body></text:table-of-content>";
    }
    fn parrafo(&mut self, o: &mut String, p: &Parrafo) {
        let d = self.d;
        if p.letras.len() == 1 && matches!(d.obj(p.letras[0].c), Some(Objeto::Indice)) {
            return self.indice(o);
        }
        let base = p.estilo.formato();
        let mut pp = String::new();
        if p.salto {
            pp += " fo:break-before=\"page\"";
        }
        match p.alin {
            Alin::Izq => {}
            Alin::Centro => pp += " fo:text-align=\"center\"",
            Alin::Dcha => pp += " fo:text-align=\"end\"",
            Alin::Just => pp += " fo:text-align=\"justify\"",
        }
        if p.interlineado != 115 {
            pp += &format!(" fo:line-height=\"{}%\"", p.interlineado);
        }
        let (_, _, s) = p.estilo.espacios();
        if p.sangria > 0.0 && p.lista == Lista::Nada {
            pp += &format!(" fo:margin-left=\"{}\"", pt(s + p.sangria));
        }
        let tp = props_texto(&d.fmt(p.vacio), &base);
        let nombre = if pp.is_empty() && tp.is_empty() { String::from(nombre_estilo(p.estilo)) } else { self.r.parrafo(nombre_estilo(p.estilo), pp, tp) };
        let (etiqueta, extra) = match p.estilo.nivel() {
            n if n > 0 && p.estilo != Estilo::Titulo => ("text:h", format!(" text:outline-level=\"{n}\"")),
            _ => ("text:p", String::new()),
        };
        *o += &format!("<{etiqueta} text:style-name=\"{nombre}\"{extra}>");
        let mut inicio = true;
        for t in trozos(p) {
            match t {
                Trozo::Texto(f, s) => {
                    let fm = d.fmt(f);
                    let props = props_texto(&Formato { enlace: 0, ..fm }, &base);
                    let enlace = d.enlaces.get((fm.enlace as usize).wrapping_sub(1)).filter(|_| fm.enlace > 0);
                    if let Some(u) = enlace {
                        *o += &format!("<text:a xlink:type=\"simple\" xlink:href=\"{}\">", esc(u));
                    }
                    if props.is_empty() {
                        Self::texto(o, &s, &mut inicio);
                    } else {
                        let n = self.r.texto(props);
                        *o += &format!("<text:span text:style-name=\"{n}\">");
                        Self::texto(o, &s, &mut inicio);
                        *o += "</text:span>";
                    }
                    if enlace.is_some() {
                        *o += "</text:a>";
                    }
                }
                Trozo::Objeto(f, c) => {
                    inicio = false;
                    let fm = d.fmt(f);
                    let props = props_texto(&fm, &base);
                    let span = !props.is_empty();
                    if span {
                        let n = self.r.texto(props);
                        *o += &format!("<text:span text:style-name=\"{n}\">");
                    }
                    match d.obj(c) {
                        Some(Objeto::Campo(k)) => self.campo(o, k),
                        Some(Objeto::Imagen(i)) => self.imagen(o, i),
                        Some(Objeto::Pagina) => *o += "<text:page-number text:select-page=\"current\">1</text:page-number>",
                        Some(Objeto::Paginas) => *o += "<text:page-count>1</text:page-count>",
                        _ => {}
                    }
                    if span {
                        *o += "</text:span>";
                    }
                }
            }
        }
        *o += &format!("</{etiqueta}>");
    }
    fn parrafos(&mut self, o: &mut String, ps: &[Parrafo], tablas: bool) {
        let mut i = 0;
        // la lista abierta: tipo y niveles abiertos
        let mut abierta: Option<(Lista, usize)> = None;
        let cierra = |o: &mut String, abierta: &mut Option<(Lista, usize)>| {
            if let Some((_, n)) = abierta.take() {
                for _ in 0..n {
                    *o += "</text:list-item></text:list>";
                }
            }
        };
        while i < ps.len() {
            let p = &ps[i];
            if p.celda.is_some() && tablas {
                cierra(o, &mut abierta);
                let (b, filas, cols) = tabla_en(ps, i);
                self.r.tablas.push((cols, self.util));
                let n = self.r.tablas.len();
                *o += &format!("<table:table table:name=\"Tabla{n}\" table:style-name=\"Tabla{n}\"><table:table-column table:style-name=\"Tabla{n}.A\" table:number-columns-repeated=\"{cols}\"/>");
                for f in 0..filas {
                    *o += "<table:table-row>";
                    for c in 0..cols {
                        *o += &format!("<table:table-cell table:style-name=\"Tabla{n}.C\" office:value-type=\"string\">");
                        let dentro: Vec<Parrafo> = ps[i..b].iter().filter(|p| p.celda.is_some_and(|x| x.fila as usize == f && x.col as usize == c)).map(|p| Parrafo { celda: None, ..p.clone() }).collect();
                        if dentro.is_empty() {
                            *o += "<text:p/>";
                        }
                        self.parrafos(o, &dentro, false);
                        *o += "</table:table-cell>";
                    }
                    *o += "</table:table-row>";
                }
                *o += "</table:table>";
                i = b;
                continue;
            }
            if p.lista == Lista::Nada {
                cierra(o, &mut abierta);
                self.parrafo(o, p);
                i += 1;
                continue;
            }
            let nivel = p.nivel.min(8) as usize + 1;
            match abierta {
                Some((l, n)) if l == p.lista || n > 1 => {
                    if nivel > n {
                        for _ in n..nivel {
                            *o += "<text:list><text:list-item>";
                        }
                    } else {
                        for _ in nivel..n {
                            *o += "</text:list-item></text:list>";
                        }
                        *o += "</text:list-item><text:list-item>";
                    }
                    abierta = Some((l, nivel));
                }
                _ => {
                    cierra(o, &mut abierta);
                    let estilo = if p.lista == Lista::Vinetas { "L1" } else { "L2" };
                    *o += &format!("<text:list text:style-name=\"{estilo}\"><text:list-item>");
                    for _ in 1..nivel {
                        *o += "<text:list><text:list-item>";
                    }
                    abierta = Some((p.lista, nivel));
                }
            }
            self.parrafo(o, p);
            i += 1;
        }
        cierra(o, &mut abierta);
    }
}

fn estilos_lista() -> String {
    let mut s = String::from("<text:list-style style:name=\"L1\">");
    let v = ["\u{2022}", "\u{25e6}", "\u{25aa}"];
    for k in 0..9 {
        s += &format!(
            "<text:list-level-style-bullet text:level=\"{}\" text:bullet-char=\"{}\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"{2}\" fo:text-indent=\"-18pt\" fo:margin-left=\"{2}\"/></style:list-level-properties></text:list-level-style-bullet>",
            k + 1,
            v[k % 3],
            pt((k + 1) as f32 * 18.0)
        );
    }
    s += "</text:list-style><text:list-style style:name=\"L2\">";
    for k in 0..9 {
        s += &format!(
            "<text:list-level-style-number text:level=\"{}\" style:num-suffix=\".\" style:num-format=\"{}\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"{2}\" fo:text-indent=\"-18pt\" fo:margin-left=\"{2}\"/></style:list-level-properties></text:list-level-style-number>",
            k + 1,
            ["1", "a", "i"][k % 3],
            pt((k + 1) as f32 * 18.0)
        );
    }
    s + "</text:list-style>"
}

/// El ODT del documento.
pub fn guarda(d: &Documento, titulos: &[Titulo]) -> Vec<u8> {
    let h = d.hoja;
    let util = h.ancho - h.margenes[1] - h.margenes[3];
    let mut x = Escribe { d, r: Registro::default(), titulos, util };
    let mut cuerpo = String::new();
    x.parrafos(&mut cuerpo, &d.cuerpo, true);
    let mut cab = String::new();
    let mut pie = String::new();
    if d.cabecera.iter().any(|p| !p.letras.is_empty()) {
        x.parrafos(&mut cab, &d.cabecera, false);
    }
    if d.pie.iter().any(|p| !p.letras.is_empty()) {
        x.parrafos(&mut pie, &d.pie, false);
    }
    let auto = x.r.automaticos();
    let fuentes = "<office:font-face-decls><style:font-face style:name=\"Arial\" svg:font-family=\"Arial\" style:font-family-generic=\"swiss\"/><style:font-face style:name=\"Times New Roman\" svg:font-family=\"'Times New Roman'\" style:font-family-generic=\"roman\"/><style:font-face style:name=\"Courier New\" svg:font-family=\"'Courier New'\" style:font-family-generic=\"modern\"/></office:font-face-decls>";
    let contenido = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content {NS}>{fuentes}<office:automatic-styles>{auto}{}</office:automatic-styles><office:body><office:text>{cuerpo}</office:text></office:body></office:document-content>",
        estilos_lista()
    );
    let n = Formato::default();
    let mut nombrados = format!(
        "<style:default-style style:family=\"paragraph\"><style:paragraph-properties fo:margin-top=\"0pt\" fo:margin-bottom=\"8pt\" fo:line-height=\"115%\"/><style:text-properties style:font-name=\"{0}\" fo:font-family=\"{0}\" fo:font-size=\"{1}\" fo:language=\"es\" fo:country=\"ES\"/></style:default-style>",
        n.familia.nombre(),
        pt(n.tam)
    );
    for e in ESTILOS {
        let (antes, despues, izq) = e.espacios();
        let padre = if e == Estilo::Normal { String::new() } else { " style:parent-style-name=\"Standard\" style:next-style-name=\"Standard\"".into() };
        let nivel = if e.nivel() > 0 && e != Estilo::Titulo { format!(" style:default-outline-level=\"{}\"", e.nivel()) } else { String::new() };
        let mut pp = format!(" fo:margin-top=\"{}\" fo:margin-bottom=\"{}\"", pt(antes), pt(despues));
        if izq > 0.0 {
            pp += &format!(" fo:margin-left=\"{0}\" fo:margin-right=\"{0}\"", pt(izq));
        }
        if e.nivel() > 0 {
            pp += " fo:keep-with-next=\"always\"";
        }
        if e == Estilo::Codigo {
            pp += " fo:line-height=\"100%\"";
        }
        nombrados += &format!(
            "<style:style style:name=\"{}\" style:display-name=\"{}\" style:family=\"paragraph\"{padre}{nivel}><style:paragraph-properties{pp}/><style:text-properties{}/></style:style>",
            nombre_estilo(e),
            visible_estilo(e),
            props_texto(&e.formato(), &n)
        );
    }
    for k in 1..=3 {
        nombrados += &format!(
            "<style:style style:name=\"Contents_20_{k}\" style:display-name=\"Contents {k}\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:margin-left=\"{}\" fo:margin-bottom=\"3pt\"><style:tab-stops><style:tab-stop style:position=\"{}\" style:type=\"right\" style:leader-style=\"dotted\" style:leader-text=\".\"/></style:tab-stops></style:paragraph-properties></style:style>",
            pt((k - 1) as f32 * 14.0),
            pt(util - (k - 1) as f32 * 14.0)
        );
    }
    let mut maestra = String::from("<style:master-page style:name=\"Standard\" style:page-layout-name=\"pm1\">");
    if !cab.is_empty() {
        maestra += &format!("<style:header>{cab}</style:header>");
    }
    if !pie.is_empty() {
        maestra += &format!("<style:footer>{pie}</style:footer>");
    }
    maestra += "</style:master-page>";
    let alto_borde = |m: f32| pt((m * 0.5).max(12.0));
    let estilos = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-styles {NS}>{fuentes}<office:styles>{nombrados}</office:styles><office:automatic-styles>{auto}{}<style:page-layout style:name=\"pm1\"><style:page-layout-properties fo:page-width=\"{}\" fo:page-height=\"{}\" fo:margin-top=\"{}\" fo:margin-right=\"{}\" fo:margin-bottom=\"{}\" fo:margin-left=\"{}\"/><style:header-style><style:header-footer-properties fo:min-height=\"0pt\" fo:margin-bottom=\"{}\"/></style:header-style><style:footer-style><style:header-footer-properties fo:min-height=\"0pt\" fo:margin-top=\"{}\"/></style:footer-style></style:page-layout></office:automatic-styles><office:master-styles>{maestra}</office:master-styles></office:document-styles>",
        estilos_lista(),
        pt(h.ancho),
        pt(h.alto),
        pt(if cab.is_empty() { h.margenes[0] } else { h.margenes[0] * 0.5 }),
        pt(h.margenes[1]),
        pt(if pie.is_empty() { h.margenes[2] } else { h.margenes[2] * 0.5 }),
        pt(h.margenes[3]),
        alto_borde(h.margenes[0]),
        alto_borde(h.margenes[2]),
    );
    let meta = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-meta {NS}><office:meta><meta:generator>Ru Flux Escritor</meta:generator><dc:title>{}</dc:title><meta:initial-creator>{}</meta:initial-creator></office:meta></office:document-meta>",
        esc(&d.titulo),
        esc(&d.autor)
    );
    let mut manifiesto = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.3\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/><manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/><manifest:file-entry manifest:full-path=\"meta.xml\" manifest:media-type=\"text/xml\"/>");
    for (nombre, _) in &x.r.medios {
        let tipo = if nombre.ends_with(".jpg") { "image/jpeg" } else { "image/png" };
        manifiesto += &format!("<manifest:file-entry manifest:full-path=\"{nombre}\" manifest:media-type=\"{tipo}\"/>");
    }
    manifiesto += "</manifest:manifest>";
    let mut z = Zip::default();
    z.pon("mimetype", b"application/vnd.oasis.opendocument.text");
    z.pon("META-INF/manifest.xml", manifiesto.as_bytes());
    z.pon("content.xml", contenido.as_bytes());
    z.pon("styles.xml", estilos.as_bytes());
    z.pon("meta.xml", meta.as_bytes());
    for (nombre, datos) in &x.r.medios {
        z.pon(nombre, datos);
    }
    z.fin()
}

// =====================================================================================================================
// Leer

/// "2.54cm", "1in", "12pt", "120%" (de `base`)...
pub fn medida(s: &str, base: f32) -> Option<f32> {
    let s = s.trim();
    let i = s.find(|c: char| c.is_alphabetic() || c == '%').unwrap_or(s.len());
    let n: f32 = s[..i].trim().parse().ok()?;
    Some(match &s[i..] {
        "pt" | "" => n,
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "in" | "inch" => n * 72.0,
        "pc" => n * 12.0,
        "px" => n * 0.75,
        "%" => base * n / 100.0,
        _ => return None,
    })
}

#[derive(Clone, Default)]
struct EstiloO {
    padre: Option<String>,
    nombre: String,
    texto: String,
    parrafo: String,
    lista: Option<String>,
    nivel: u8,
}

fn lee_estilos(n: &Nodo, m: &mut BTreeMap<String, EstiloO>, listas: &mut BTreeMap<String, [bool; 9]>) {
    for s in n.nodos() {
        match s.nombre.as_str() {
            "style:style" => {
                let Some(nombre) = s.atr("style:name") else { continue };
                let e = EstiloO {
                    padre: s.atr("style:parent-style-name"),
                    nombre: s.atr("style:display-name").unwrap_or_else(|| nombre.replace("_20_", " ")),
                    texto: s.hijo("style:text-properties").map(|x| x.atributos.clone()).unwrap_or_default(),
                    parrafo: s.hijo("style:paragraph-properties").map(|x| x.atributos.clone()).unwrap_or_default(),
                    lista: s.atr("style:list-style-name"),
                    nivel: s.atr("style:default-outline-level").and_then(|v| v.parse().ok()).unwrap_or(0),
                };
                m.insert(nombre, e);
            }
            "text:list-style" => {
                let Some(nombre) = s.atr("style:name") else { continue };
                let mut v = [false; 9];
                for l in s.nodos() {
                    let k: usize = l.atr("text:level").and_then(|x| x.parse().ok()).unwrap_or(1);
                    if (1..=9).contains(&k) {
                        v[k - 1] = l.nombre != "text:list-level-style-number";
                    }
                }
                listas.insert(nombre, v);
            }
            _ => {}
        }
    }
}

fn aplica_texto(f: &mut Formato, a: &str) {
    if let Some(v) = atributo(a, "style:font-name").or_else(|| atributo(a, "fo:font-family")) {
        f.familia = Familia::parecida(v.trim_matches('\''));
    }
    if let Some(t) = atributo(a, "fo:font-size").and_then(|v| medida(&v, f.tam)) {
        f.tam = t.clamp(1.0, 400.0);
    }
    if let Some(v) = atributo(a, "fo:font-weight") {
        f.negrita = v == "bold" || v.parse::<u32>().is_ok_and(|n| n >= 600);
    }
    if let Some(v) = atributo(a, "fo:font-style") {
        f.cursiva = v == "italic" || v == "oblique";
    }
    if let Some(v) = atributo(a, "style:text-underline-style") {
        f.subrayado = v != "none";
    }
    if let Some(v) = atributo(a, "style:text-line-through-style") {
        f.tachado = v != "none";
    }
    if let Some(c) = atributo(a, "fo:color").as_deref().and_then(color_de) {
        f.color = c;
    }
    if let Some(v) = atributo(a, "fo:background-color") {
        f.fondo = color_de(&v).unwrap_or(SIN);
    }
    if let Some(v) = atributo(a, "style:text-position") {
        let p = v.split_whitespace().next().unwrap_or("0");
        f.alto = if p == "super" || p.trim_end_matches('%').parse::<f32>().is_ok_and(|x| x > 0.0) {
            1
        } else if p == "sub" || p.trim_end_matches('%').parse::<f32>().is_ok_and(|x| x < 0.0) {
            -1
        } else {
            0
        };
    }
}

struct Leer<'a> {
    z: &'a [u8],
    estilos: BTreeMap<String, EstiloO>,
    listas: BTreeMap<String, [bool; 9]>,
    base: Formato,
    lee: LeeImagen<'a>,
    d: &'a mut Documento,
    max_img: f32,
    tablas: u32,
}

impl Leer<'_> {
    /// La cadena de un estilo, del más lejano al propio.
    fn cadena(&self, nombre: &str) -> Vec<EstiloO> {
        let mut v = Vec::new();
        let mut k = Some(String::from(nombre));
        while let Some(n) = k {
            let Some(e) = self.estilos.get(&n) else { break };
            if v.len() > 12 {
                break;
            }
            v.push(e.clone());
            k = e.padre.clone();
        }
        v.reverse();
        v
    }
    fn formato_de(&self, nombre: &str, f0: Formato) -> Formato {
        let mut f = f0;
        for e in self.cadena(nombre) {
            aplica_texto(&mut f, &e.texto);
        }
        f
    }
    /// Un párrafo nuevo con su estilo.
    fn parrafo_de(&mut self, n: &Nodo) -> (Parrafo, Formato, Option<String>) {
        let nombre = n.atr("text:style-name").unwrap_or_default();
        let cadena = self.cadena(&nombre);
        let mut estilo = Estilo::Normal;
        for e in cadena.iter().rev() {
            let s = match e.nombre.to_lowercase().as_str() {
                "title" | "título" => Some(Estilo::Titulo),
                "subtitle" | "subtítulo" => Some(Estilo::Subtitulo),
                "heading 1" => Some(Estilo::T1),
                "heading 2" => Some(Estilo::T2),
                "heading 3" | "heading 4" | "heading 5" | "heading 6" => Some(Estilo::T3),
                "quotations" | "cita" => Some(Estilo::Cita),
                "preformatted text" | "source text" => Some(Estilo::Codigo),
                _ => None,
            };
            if let Some(s) = s {
                estilo = s;
                break;
            }
        }
        // un estilo de título con otro nombre: por su nivel en el esquema
        if estilo == Estilo::Normal && let Some(k) = cadena.iter().rev().map(|e| e.nivel).find(|k| *k > 0) {
            estilo = [Estilo::T1, Estilo::T2, Estilo::T3][(k as usize - 1).min(2)];
        }
        if n.nombre == "text:h" && estilo.nivel() == 0 {
            estilo = match n.atr("text:outline-level").and_then(|v| v.parse::<u8>().ok()).unwrap_or(1) {
                1 => Estilo::T1,
                2 => Estilo::T2,
                _ => Estilo::T3,
            };
        }
        let mut f = self.base;
        let mut p = Parrafo::nuevo(estilo);
        p.interlineado = 100;
        let mut lista = None;
        for e in &cadena {
            aplica_texto(&mut f, &e.texto);
            let a = &e.parrafo;
            if let Some(v) = atributo(a, "fo:text-align") {
                p.alin = match v.as_str() {
                    "center" => Alin::Centro,
                    "end" | "right" => Alin::Dcha,
                    "justify" => Alin::Just,
                    _ => Alin::Izq,
                };
            }
            if let Some(v) = atributo(a, "fo:line-height").filter(|v| v.ends_with('%')) {
                p.interlineado = v.trim_end_matches('%').parse::<f32>().map_or(100, |x| x.clamp(80.0, 300.0) as u16);
            }
            if atributo(a, "fo:break-before").as_deref() == Some("page") {
                p.salto = true;
            }
            if let Some(m) = atributo(a, "fo:margin-left").and_then(|v| medida(&v, 0.0)) {
                p.sangria = (m - estilo.espacios().2).max(0.0);
            }
            if e.lista.is_some() {
                lista = e.lista.clone();
            }
        }
        // el formato de las letras sin estilo propio es el del estilo del párrafo, aunque no venga entero
        p.vacio = self.d.formato(f);
        (p, f, lista)
    }
    fn pon(&mut self, p: &mut Parrafo, c: char, f: &Formato) {
        let n = self.d.formato(*f);
        p.letras.push(Car { c, f: n });
    }
    fn objeto(&mut self, p: &mut Parrafo, o: Objeto, f: &Formato) {
        let c = self.d.objeto(o);
        self.pon(p, c, f);
    }
    /// Lo de dentro de un párrafo.
    fn linea(&mut self, n: &Nodo, p: &mut Parrafo, f: Formato) {
        for h in &n.hijos {
            match h {
                Hijo::Texto(t) => {
                    for c in t.chars() {
                        if c.is_whitespace() {
                            if p.letras.last().is_some_and(|x| x.c != ' ') {
                                self.pon(p, ' ', &f);
                            }
                        } else {
                            self.pon(p, c, &f);
                        }
                    }
                }
                Hijo::Nodo(x) => match x.nombre.as_str() {
                    "text:span" => {
                        let g = x.atr("text:style-name").map_or(f, |s| self.formato_de(&s, f));
                        self.linea(x, p, g);
                    }
                    "text:a" => {
                        let mut g = f;
                        if let Some(u) = x.atr("xlink:href") {
                            self.d.enlaces.push(u);
                            g.enlace = self.d.enlaces.len().min(u16::MAX as usize) as u16;
                        }
                        self.linea(x, p, g);
                    }
                    "text:s" => {
                        let k: usize = x.atr("text:c").and_then(|v| v.parse().ok()).unwrap_or(1).min(200);
                        for _ in 0..k {
                            self.pon(p, ' ', &f);
                        }
                    }
                    "text:tab" => self.pon(p, '\t', &f),
                    "text:line-break" => self.pon(p, LINEA, &f),
                    "text:page-number" => self.objeto(p, Objeto::Pagina, &f),
                    "text:page-count" => self.objeto(p, Objeto::Paginas, &f),
                    "text:note" | "office:annotation" | "office:annotation-end" | "text:bookmark" | "text:bookmark-start" | "text:bookmark-end" | "text:soft-page-break" | "text:reference-mark-start" | "text:reference-mark-end" | "draw:control" => {}
                    "draw:frame" => {
                        if let Some(i) = x.busca("draw:image")
                            && let Some(r) = i.atr("xlink:href")
                            && let Some(datos) = zip::saca(self.z, r.trim_start_matches("./"))
                        {
                            let w = x.atr("svg:width").and_then(|v| medida(&v, 0.0));
                            let h = x.atr("svg:height").and_then(|v| medida(&v, 0.0));
                            let img = imagen(datos, self.lee, w.zip(h), self.max_img);
                            self.objeto(p, Objeto::Imagen(img), &f);
                        } else if let Some(t) = x.busca("draw:text-box") {
                            let texto = t.texto();
                            for c in texto.chars() {
                                self.pon(p, c, &f);
                            }
                        }
                    }
                    "text:text-input" | "text:drop-down" => {
                        let etiqueta = x.atr(if x.nombre == "text:drop-down" { "text:name" } else { "text:description" }).unwrap_or_default();
                        let partes: Vec<&str> = etiqueta.split('|').collect();
                        let texto = x.texto();
                        let mut k = if partes.len() >= 5 && partes[0] == "ruflux" {
                            let tipo = match partes[1] {
                                "casilla" => TipoCampo::Casilla,
                                "opcion" => TipoCampo::Opcion,
                                "lista" => TipoCampo::Lista,
                                "firma" => TipoCampo::Firma,
                                _ => TipoCampo::Texto,
                            };
                            let mut k = Campo::nuevo(tipo, partes[4]);
                            if let (Ok(w), Ok(h)) = (partes[2].parse::<f32>(), partes[3].parse::<f32>()) {
                                k.ancho = w.clamp(4.0, 2000.0);
                                k.alto = h.clamp(4.0, 2000.0);
                            }
                            if tipo == TipoCampo::Opcion {
                                k.opciones = vec![partes.get(5).copied().unwrap_or("").into()];
                            }
                            k
                        } else {
                            Campo::nuevo(if x.nombre == "text:drop-down" { TipoCampo::Lista } else { TipoCampo::Texto }, &etiqueta)
                        };
                        match k.tipo {
                            TipoCampo::Casilla | TipoCampo::Opcion => k.marcada = texto.contains('\u{2612}') || texto.contains('\u{25C9}'),
                            TipoCampo::Firma => {}
                            _ => {
                                if !texto.chars().all(|c| c == '_' || c.is_whitespace()) {
                                    k.valor = texto.trim().into();
                                }
                            }
                        }
                        if k.tipo == TipoCampo::Lista && x.nombre == "text:drop-down" {
                            k.opciones = x.nodos().filter(|l| l.nombre == "text:label").filter_map(|l| l.atr("text:value")).collect();
                            if let Some(s) = x.nodos().find(|l| l.atr("text:current-selected").as_deref() == Some("true")).and_then(|l| l.atr("text:value")) {
                                k.valor = s;
                            }
                        }
                        self.objeto(p, Objeto::Campo(k), &f);
                    }
                    _ => self.linea(x, p, f),
                },
            }
        }
    }
    /// Los párrafos de un trozo del documento.
    fn bloque(&mut self, n: &Nodo, salida: &mut Vec<Parrafo>, lista: Option<(Lista, u8)>, celda: Option<Celda>, estilo_lista: Option<String>) {
        for x in n.nodos() {
            match x.nombre.as_str() {
                "text:p" | "text:h" => {
                    let (mut p, f, l) = self.parrafo_de(x);
                    self.linea(x, &mut p, f);
                    // quita los espacios del final que deja el XML con sangrías
                    while p.letras.last().is_some_and(|c| c.c == ' ') && x.hijos.iter().rev().find_map(|h| if let Hijo::Texto(t) = h { Some(t.ends_with(char::is_whitespace)) } else { None }).unwrap_or(false) {
                        p.letras.pop();
                    }
                    if let Some((t, nivel)) = lista {
                        p.lista = t;
                        p.nivel = nivel;
                        p.sangria = 0.0;
                    } else if let Some(nombre) = l.as_ref().filter(|_| x.atr("text:outline-level").is_none())
                        && let Some(v) = self.listas.get(nombre)
                    {
                        p.lista = if v[0] { Lista::Vinetas } else { Lista::Numeros };
                    }
                    p.celda = celda;
                    salida.push(p);
                }
                "text:list" => {
                    let estilo = x.atr("text:style-name").or_else(|| estilo_lista.clone());
                    let nivel = lista.map_or(0, |(_, n)| n + 1).min(8);
                    let vinetas = estilo.as_ref().and_then(|e| self.listas.get(e)).is_none_or(|v| v[nivel as usize]);
                    let t = if vinetas { Lista::Vinetas } else { Lista::Numeros };
                    for item in x.nodos() {
                        if item.nombre == "text:list-item" || item.nombre == "text:list-header" {
                            let nivel_item = if lista.is_some() { nivel } else { 0 };
                            self.bloque(item, salida, Some((t, nivel_item)), celda, estilo.clone());
                        }
                    }
                }
                "table:table" => {
                    if celda.is_some() {
                        // una tabla dentro de una celda: su texto va en la celda
                        let mut dentro = Vec::new();
                        self.filas(x, &mut dentro, None);
                        for mut p in dentro {
                            p.celda = celda;
                            salida.push(p);
                        }
                        continue;
                    }
                    self.tablas += 1;
                    let t = self.tablas;
                    let mut fila = 0u16;
                    self.filas(x, salida, Some((t, &mut fila)));
                }
                "text:table-of-content" => {
                    let mut p = Parrafo::nuevo(Estilo::Normal);
                    p.interlineado = 100;
                    p.vacio = self.d.formato(self.base);
                    let f = self.base;
                    self.objeto(&mut p, Objeto::Indice, &f);
                    p.celda = celda;
                    salida.push(p);
                }
                "text:section" | "text:list-item" | "text:list-header" | "office:text" | "text:index-body" => self.bloque(x, salida, lista, celda, estilo_lista.clone()),
                "text:alphabetical-index" | "text:illustration-index" | "text:table-index" | "text:object-index" | "text:user-index" | "text:bibliography" | "text:tracked-changes" | "text:sequence-decls" | "text:variable-decls" | "office:forms" | "text:user-field-decls" => {}
                _ => {}
            }
        }
    }
    /// Las filas de una tabla. Con `t`, cada celda es una celda nuestra; sin él, todo va seguido.
    fn filas(&mut self, n: &Nodo, salida: &mut Vec<Parrafo>, mut t: Option<(u32, &mut u16)>) {
        for x in n.nodos() {
            match x.nombre.as_str() {
                "table:table-row" => {
                    let mut col = 0u16;
                    let fila = t.as_ref().map_or(0, |(_, f)| **f);
                    for c in x.nodos() {
                        let n: u16 = c.atr("table:number-columns-repeated").and_then(|v| v.parse().ok()).unwrap_or(1).min(64);
                        let span: u16 = c.atr("table:number-columns-spanned").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
                        match c.nombre.as_str() {
                            "table:table-cell" => {
                                for _ in 0..n {
                                    let celda = t.as_ref().map(|(id, _)| Celda { tabla: *id, fila, col: col.min(19) });
                                    let antes = salida.len();
                                    self.bloque(c, salida, None, celda, None);
                                    if salida.len() == antes && celda.is_some() {
                                        let mut p = Parrafo::nuevo(Estilo::Normal);
                                        p.interlineado = 100;
                                        p.vacio = self.d.formato(self.base);
                                        p.celda = celda;
                                        salida.push(p);
                                    }
                                    col += span;
                                }
                            }
                            "table:covered-table-cell" => {}
                            _ => {}
                        }
                    }
                    if let Some((_, f)) = t.as_mut() {
                        **f += 1;
                    }
                }
                "table:table-header-rows" | "table:table-rows" | "table:table-row-group" => {
                    let t2 = t.as_mut().map(|(id, f)| (*id, &mut **f));
                    self.filas(x, salida, t2);
                }
                _ => {}
            }
        }
    }
}

/// Lee un ODT.
pub fn abre(z: &[u8], lee: LeeImagen) -> Option<Documento> {
    let contenido = String::from_utf8_lossy(&zip::saca(z, "content.xml")?).into_owned();
    let estilos_xml = zip::saca(z, "styles.xml").map(|x| String::from_utf8_lossy(&x).into_owned()).unwrap_or_default();
    let ce = arbol(&contenido);
    let se = arbol(&estilos_xml);
    let mut nombrados = BTreeMap::new();
    let mut listas = BTreeMap::new();
    let mut base = Formato { familia: Familia::Serif, tam: 12.0, ..Formato::default() };
    let raiz_s = se.hijo("office:document-styles");
    if let Some(s) = raiz_s.and_then(|r| r.hijo("office:styles")) {
        lee_estilos(s, &mut nombrados, &mut listas);
        if let Some(t) = s.nodos().find(|x| x.nombre == "style:default-style" && x.atr("style:family").as_deref() == Some("paragraph")).and_then(|x| x.hijo("style:text-properties")) {
            aplica_texto(&mut base, &t.atributos);
        }
    }
    let mut auto_s = nombrados.clone();
    let mut listas_s = listas.clone();
    if let Some(a) = raiz_s.and_then(|r| r.hijo("office:automatic-styles")) {
        lee_estilos(a, &mut auto_s, &mut listas_s);
    }
    let raiz_c = ce.hijo("office:document-content")?;
    let mut estilos = nombrados.clone();
    if let Some(a) = raiz_c.hijo("office:automatic-styles") {
        lee_estilos(a, &mut estilos, &mut listas);
    }
    // la hoja
    let mut hoja = A4;
    let maestra = raiz_s.and_then(|r| r.hijo("office:master-styles")).and_then(|m| m.nodos().find(|x| x.atr("style:name").as_deref() == Some("Standard")).or_else(|| m.hijo("style:master-page")));
    if let Some(m) = maestra
        && let Some(pl) = m.atr("style:page-layout-name")
        && let Some(l) = raiz_s.and_then(|r| r.hijo("office:automatic-styles")).and_then(|a| a.nodos().find(|x| x.nombre == "style:page-layout" && x.atr("style:name").as_deref() == Some(pl.as_str())))
        && let Some(pr) = l.hijo("style:page-layout-properties")
    {
        if let Some(w) = pr.atr("fo:page-width").and_then(|v| medida(&v, 0.0)) {
            hoja.ancho = w.clamp(144.0, 3000.0);
        }
        if let Some(h) = pr.atr("fo:page-height").and_then(|v| medida(&v, 0.0)) {
            hoja.alto = h.clamp(144.0, 3000.0);
        }
        for (k, n) in ["fo:margin-top", "fo:margin-right", "fo:margin-bottom", "fo:margin-left"].iter().enumerate() {
            if let Some(v) = pr.atr(n).and_then(|v| medida(&v, 0.0)) {
                hoja.margenes[k] = v.clamp(0.0, 400.0);
            }
        }
        // con cabecera o pie, el margen de verdad incluye su sitio
        let hs = l.hijo("style:header-style").and_then(|x| x.hijo("style:header-footer-properties"));
        let fs = l.hijo("style:footer-style").and_then(|x| x.hijo("style:header-footer-properties"));
        if m.hijo("style:header").is_some() {
            hoja.margenes[0] += hs.and_then(|x| x.atr("fo:min-height")).and_then(|v| medida(&v, 0.0)).unwrap_or(0.0).max(12.0) + hs.and_then(|x| x.atr("fo:margin-bottom")).and_then(|v| medida(&v, 0.0)).unwrap_or(0.0);
        }
        if m.hijo("style:footer").is_some() {
            hoja.margenes[2] += fs.and_then(|x| x.atr("fo:min-height")).and_then(|v| medida(&v, 0.0)).unwrap_or(0.0).max(12.0) + fs.and_then(|x| x.atr("fo:margin-top")).and_then(|v| medida(&v, 0.0)).unwrap_or(0.0);
        }
    }
    let mut d = Documento::nuevo();
    d.cuerpo.clear();
    d.formatos.clear();
    d.hoja = hoja;
    let util = (hoja.ancho - hoja.margenes[1] - hoja.margenes[3]).max(72.0);
    let mut cuerpo = Vec::new();
    let mut cab = Vec::new();
    let mut pie = Vec::new();
    {
        let mut l = Leer { z, estilos, listas, base, lee, d: &mut d, max_img: util, tablas: 0 };
        if let Some(t) = raiz_c.hijo("office:body").and_then(|b| b.hijo("office:text")) {
            l.bloque(t, &mut cuerpo, None, None, None);
        }
        l.estilos = auto_s;
        l.listas = listas_s;
        if let Some(m) = maestra {
            if let Some(h) = m.hijo("style:header") {
                l.bloque(h, &mut cab, None, None, None);
            }
            if let Some(h) = m.hijo("style:footer") {
                l.bloque(h, &mut pie, None, None, None);
            }
        }
    }
    d.cuerpo = cuerpo;
    d.cabecera = cab;
    d.pie = pie;
    if let Some(m) = zip::saca(z, "meta.xml") {
        let m = arbol(&String::from_utf8_lossy(&m));
        d.titulo = m.busca("dc:title").map(|x| x.texto()).unwrap_or_default();
        d.autor = m.busca("meta:initial-creator").or_else(|| m.busca("dc:creator")).map(|x| x.texto()).unwrap_or_default();
    }
    if d.formatos.is_empty() {
        d.formato(Formato::default());
    }
    if d.cuerpo.last().is_none_or(|p| p.celda.is_some()) {
        let p = d.parrafo(Estilo::Normal);
        d.cuerpo.push(p);
    }
    Some(d)
}
