//! DOCX (Word): escribir y leer. Se guarda con estilos de verdad (Título 1 es «heading 1», como en Word), listas con
//! numeración, tablas, imágenes, enlaces, cabecera y pie con el número de página, el índice como un campo TOC (Word lo
//! actualiza al abrir) y los campos de formulario como controles de contenido. Al leer se entiende lo mismo y lo más
//! corriente de lo que escriben Word, LibreOffice y Google Docs.
use crate::comun::*;
use crate::doc::*;
use crate::maqueta::Titulo;
use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::{format, vec};
use ru_oficina::mates::Mates;
use ru_oficina::xml::{Lector, Pieza, atributo, escapa};
use ru_oficina::zip::{self, Zip};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn id_estilo(e: Estilo) -> &'static str {
    match e {
        Estilo::Normal => "Normal",
        Estilo::Titulo => "Title",
        Estilo::Subtitulo => "Subtitle",
        Estilo::T1 => "Heading1",
        Estilo::T2 => "Heading2",
        Estilo::T3 => "Heading3",
        Estilo::Cita => "Quote",
        Estilo::Codigo => "Codigo",
    }
}
fn nombre_estilo(e: Estilo) -> &'static str {
    match e {
        Estilo::Normal => "Normal",
        Estilo::Titulo => "Title",
        Estilo::Subtitulo => "Subtitle",
        Estilo::T1 => "heading 1",
        Estilo::T2 => "heading 2",
        Estilo::T3 => "heading 3",
        Estilo::Cita => "Quote",
        Estilo::Codigo => "Código",
    }
}

fn esc(s: &str) -> String {
    let mut o = String::new();
    escapa(&mut o, s);
    o
}

/// Las propiedades de letra que cambian respecto a `base`.
fn rpr(f: &Formato, base: &Formato) -> String {
    let mut s = String::new();
    if f.familia != base.familia {
        let n = f.familia.nombre();
        s += &format!("<w:rFonts w:ascii=\"{n}\" w:hAnsi=\"{n}\" w:cs=\"{n}\"/>");
    }
    if f.negrita != base.negrita {
        s += if f.negrita { "<w:b/><w:bCs/>" } else { "<w:b w:val=\"0\"/><w:bCs w:val=\"0\"/>" };
    }
    if f.cursiva != base.cursiva {
        s += if f.cursiva { "<w:i/><w:iCs/>" } else { "<w:i w:val=\"0\"/><w:iCs w:val=\"0\"/>" };
    }
    if f.tachado {
        s += "<w:strike/>";
    }
    if f.color != base.color {
        s += &format!("<w:color w:val=\"{}\"/>", hex(f.color));
    }
    if (f.tam - base.tam).abs() > 0.01 {
        let m = (f.tam * 2.0).redondo() as i64;
        s += &format!("<w:sz w:val=\"{m}\"/><w:szCs w:val=\"{m}\"/>");
    }
    if f.subrayado {
        s += "<w:u w:val=\"single\"/>";
    }
    if f.fondo != SIN {
        s += &format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", hex(f.fondo));
    }
    if f.alto != 0 {
        s += if f.alto > 0 { "<w:vertAlign w:val=\"superscript\"/>" } else { "<w:vertAlign w:val=\"subscript\"/>" };
    }
    if s.is_empty() { s } else { format!("<w:rPr>{s}</w:rPr>") }
}

fn texto_run(t: &str) -> String {
    let mut o = String::new();
    let mut tramo = String::new();
    let suelta = |o: &mut String, tramo: &mut String| {
        if !tramo.is_empty() {
            *o += "<w:t xml:space=\"preserve\">";
            escapa(o, tramo);
            *o += "</w:t>";
            tramo.clear();
        }
    };
    for c in t.chars() {
        match c {
            '\t' => {
                suelta(&mut o, &mut tramo);
                o += "<w:tab/>";
            }
            LINEA => {
                suelta(&mut o, &mut tramo);
                o += "<w:br/>";
            }
            c => tramo.push(c),
        }
    }
    suelta(&mut o, &mut tramo);
    o
}

/// Una parte del documento (el cuerpo, la cabecera o el pie) con sus relaciones.
struct Parte<'a> {
    d: &'a Documento,
    rels: Vec<(String, &'static str, String, bool)>,
    medios: &'a mut Vec<(String, Vec<u8>)>,
    numeros: &'a mut Vec<u32>,
    ids: &'a mut u32,
    titulos: &'a [Titulo],
    util: f32,
}

impl Parte<'_> {
    fn rel(&mut self, tipo: &'static str, destino: String, externo: bool) -> String {
        if let Some(r) = self.rels.iter().find(|r| r.1 == tipo && r.2 == destino) {
            return r.0.clone();
        }
        let id = format!("rId{}", 100 + self.rels.len());
        self.rels.push((id.clone(), tipo, destino, externo));
        id
    }
    fn campo(&mut self, o: &mut String, k: &Campo, f: &Formato, base: &Formato) {
        let r = rpr(f, base);
        let tipo = match k.tipo {
            TipoCampo::Texto => "texto",
            TipoCampo::Casilla => "casilla",
            TipoCampo::Opcion => "opcion",
            TipoCampo::Lista => "lista",
            TipoCampo::Firma => "firma",
        };
        let opcion = if k.tipo == TipoCampo::Opcion { k.opciones.first().cloned().unwrap_or_default() } else { String::new() };
        let etiqueta = format!("ruflux|{tipo}|{}|{}|{}|{}", dec(k.ancho), dec(k.alto), k.nombre.replace('|', "/"), opcion.replace('|', "/"));
        *self.ids += 1;
        *o += &format!("<w:sdt><w:sdtPr>{r}<w:alias w:val=\"{}\"/><w:tag w:val=\"{}\"/><w:id w:val=\"{}\"/>", esc(&k.nombre), esc(&etiqueta), *self.ids);
        let vacio = k.valor.is_empty() && matches!(k.tipo, TipoCampo::Texto | TipoCampo::Lista | TipoCampo::Firma);
        if vacio {
            *o += "<w:showingPlcHdr/>";
        }
        let contenido = match k.tipo {
            TipoCampo::Casilla | TipoCampo::Opcion => {
                let (si, no) = if k.tipo == TipoCampo::Casilla { ("2612", "2610") } else { ("25C9", "25CB") };
                *o += &format!(
                    "<w14:checkbox><w14:checked w14:val=\"{}\"/><w14:checkedState w14:val=\"{si}\" w14:font=\"MS Gothic\"/><w14:uncheckedState w14:val=\"{no}\" w14:font=\"MS Gothic\"/></w14:checkbox>",
                    k.marcada as u8
                );
                let c = char::from_u32(u32::from_str_radix(if k.marcada { si } else { no }, 16).unwrap_or(0x2610)).unwrap_or('?');
                format!("<w:r><w:rPr><w:rFonts w:ascii=\"MS Gothic\" w:eastAsia=\"MS Gothic\" w:hAnsi=\"MS Gothic\"/></w:rPr><w:t>{c}</w:t></w:r>")
            }
            TipoCampo::Lista => {
                *o += "<w:dropDownList>";
                for x in &k.opciones {
                    *o += &format!("<w:listItem w:displayText=\"{0}\" w:value=\"{0}\"/>", esc(x));
                }
                *o += "</w:dropDownList>";
                format!("<w:r>{r}{}</w:r>", texto_run(if vacio { "__________" } else { &k.valor }))
            }
            _ => {
                *o += "<w:text/>";
                let t = if vacio { if k.tipo == TipoCampo::Firma { "______________________" } else { "__________" } } else { &k.valor };
                format!("<w:r>{r}{}</w:r>", texto_run(t))
            }
        };
        *o += &format!("</w:sdtPr><w:sdtContent>{contenido}</w:sdtContent></w:sdt>");
    }
    fn imagen(&mut self, o: &mut String, i: &Imagen) {
        let ext = if i.es_jpeg() { "jpeg" } else { "png" };
        let n = self.medios.len() + 1;
        let nombre = format!("imagen{n}.{ext}");
        self.medios.push((nombre.clone(), (*i.datos).clone()));
        let rid = self.rel("http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", format!("media/{nombre}"), false);
        let (cx, cy) = ((i.ancho * 12700.0) as i64, (i.alto * 12700.0) as i64);
        *self.ids += 1;
        let id = *self.ids;
        *o += &format!(
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Imagen {id}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"{nombre}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
        );
    }
    /// El índice: un control de contenido con el campo TOC y lo que vale ahora.
    fn indice(&mut self, o: &mut String) {
        let pos = twips(self.util);
        let ini = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> TOC \\o \"1-3\" \\h \\z \\u </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>";
        let fin = "<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>";
        *o += "<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val=\"Table of Contents\"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent>";
        if self.titulos.is_empty() {
            *o += &format!("<w:p>{ini}<w:r><w:t>Índice</w:t></w:r>{fin}</w:p>");
        }
        for (k, t) in self.titulos.iter().enumerate() {
            *o += &format!(
                "<w:p><w:pPr><w:pStyle w:val=\"TOC{}\"/><w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"{pos}\"/></w:tabs></w:pPr>{}<w:hyperlink w:anchor=\"_TocRu{k}\" w:history=\"1\"><w:r>{}</w:r><w:r><w:tab/></w:r><w:r><w:t>{}</w:t></w:r></w:hyperlink>{}</w:p>",
                t.nivel.clamp(1, 3),
                if k == 0 { ini } else { "" },
                texto_run(&t.texto),
                t.pagina + 1,
                if k + 1 == self.titulos.len() { fin } else { "" }
            );
        }
        *o += "</w:sdtContent></w:sdt>";
    }
    fn parrafo(&mut self, o: &mut String, p: &Parrafo, numero: Option<u32>, marca: Option<usize>) {
        let d = self.d;
        if p.letras.len() == 1 && matches!(d.obj(p.letras[0].c), Some(Objeto::Indice)) {
            return self.indice(o);
        }
        let base = p.estilo.formato();
        *o += "<w:p><w:pPr>";
        if p.estilo != Estilo::Normal {
            *o += &format!("<w:pStyle w:val=\"{}\"/>", id_estilo(p.estilo));
        }
        if p.salto {
            *o += "<w:pageBreakBefore/>";
        }
        if p.lista != Lista::Nada {
            let num = if p.lista == Lista::Vinetas { 1 } else { numero.unwrap_or(2) };
            *o += &format!("<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{num}\"/></w:numPr>", p.nivel.min(8));
        }
        if p.interlineado != 115 {
            *o += &format!("<w:spacing w:line=\"{}\" w:lineRule=\"auto\"/>", p.interlineado as u32 * 240 / 100);
        }
        let (_, _, s) = p.estilo.espacios();
        if p.lista != Lista::Nada {
            let izq = twips(s + p.sangria) + (p.nivel.min(8) as i64 + 1) * 360;
            *o += &format!("<w:ind w:left=\"{izq}\" w:hanging=\"360\"/>");
        } else if p.sangria > 0.0 {
            *o += &format!("<w:ind w:left=\"{}\"/>", twips(s + p.sangria));
        }
        match p.alin {
            Alin::Izq => {}
            Alin::Centro => *o += "<w:jc w:val=\"center\"/>",
            Alin::Dcha => *o += "<w:jc w:val=\"right\"/>",
            Alin::Just => *o += "<w:jc w:val=\"both\"/>",
        }
        *o += &rpr(&d.fmt(p.vacio), &base);
        *o += "</w:pPr>";
        if let Some(k) = marca {
            *o += &format!("<w:bookmarkStart w:id=\"{k}\" w:name=\"_TocRu{k}\"/>");
        }
        for t in trozos(p) {
            match t {
                Trozo::Texto(f, s) => {
                    let fm = d.fmt(f);
                    let run = format!("<w:r>{}{}</w:r>", rpr(&fm, &base), texto_run(&s));
                    match d.enlaces.get((fm.enlace as usize).wrapping_sub(1)) {
                        Some(u) if fm.enlace > 0 => {
                            let rid = self.rel("http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink", u.clone(), true);
                            *o += &format!("<w:hyperlink r:id=\"{rid}\">{run}</w:hyperlink>");
                        }
                        _ => *o += &run,
                    }
                }
                Trozo::Objeto(f, c) => {
                    let fm = d.fmt(f);
                    match d.obj(c) {
                        Some(Objeto::Campo(k)) => self.campo(o, k, &fm, &base),
                        Some(Objeto::Imagen(i)) => self.imagen(o, i),
                        Some(Objeto::Pagina) => *o += &format!("<w:fldSimple w:instr=\" PAGE \"><w:r>{}<w:t>1</w:t></w:r></w:fldSimple>", rpr(&fm, &base)),
                        Some(Objeto::Paginas) => *o += &format!("<w:fldSimple w:instr=\" NUMPAGES \"><w:r>{}<w:t>1</w:t></w:r></w:fldSimple>", rpr(&fm, &base)),
                        _ => {}
                    }
                }
            }
        }
        if let Some(k) = marca {
            *o += &format!("<w:bookmarkEnd w:id=\"{k}\"/>");
        }
        *o += "</w:p>";
    }
    /// Los párrafos, con las tablas y la numeración de las listas.
    fn parrafos(&mut self, o: &mut String, ps: &[Parrafo], cuerpo: bool) {
        let mut lista_num: Option<u32> = None;
        let mut i = 0;
        while i < ps.len() {
            if ps[i].celda.is_some() && cuerpo {
                let (b, filas, cols) = tabla_en(ps, i);
                let ancho = twips(self.util) / cols as i64;
                *o += "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>";
                for lado in ["top", "left", "bottom", "right", "insideH", "insideV"] {
                    *o += &format!("<w:{lado} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"7F7F7F\"/>");
                }
                *o += "</w:tblBorders><w:tblLayout w:type=\"fixed\"/><w:tblCellMar><w:left w:w=\"80\" w:type=\"dxa\"/><w:right w:w=\"80\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid>";
                for _ in 0..cols {
                    *o += &format!("<w:gridCol w:w=\"{ancho}\"/>");
                }
                *o += "</w:tblGrid>";
                for f in 0..filas {
                    *o += "<w:tr>";
                    for c in 0..cols {
                        *o += &format!("<w:tc><w:tcPr><w:tcW w:w=\"{ancho}\" w:type=\"dxa\"/></w:tcPr>");
                        let dentro: Vec<&Parrafo> = ps[i..b].iter().filter(|p| p.celda.is_some_and(|x| x.fila as usize == f && x.col as usize == c)).collect();
                        if dentro.is_empty() {
                            *o += "<w:p/>";
                        }
                        let mut n: Option<u32> = None;
                        for p in dentro {
                            if p.lista == Lista::Numeros && n.is_none() {
                                self.numeros.push(1);
                                n = Some(self.numeros.len() as u32 + 1);
                            }
                            self.parrafo(o, p, n, None);
                        }
                        *o += "</w:tc>";
                    }
                    *o += "</w:tr>";
                }
                *o += "</w:tbl>";
                i = b;
                lista_num = None;
                continue;
            }
            let p = &ps[i];
            match p.lista {
                Lista::Nada => lista_num = None,
                Lista::Numeros if lista_num.is_none() => {
                    self.numeros.push(1);
                    lista_num = Some(self.numeros.len() as u32 + 1);
                }
                _ => {}
            }
            let marca = if cuerpo { self.titulos.iter().position(|t| t.p == i) } else { None };
            self.parrafo(o, p, lista_num, marca);
            i += 1;
        }
    }
}

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" mc:Ignorable=\"w14\"";

fn rels_xml(rels: &[(String, &'static str, String, bool)]) -> String {
    let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"{REL}\">");
    let _ = R;
    for (id, tipo, destino, externo) in rels {
        s += &format!("<Relationship Id=\"{id}\" Type=\"{tipo}\" Target=\"{}\"{}/>", esc(destino), if *externo { " TargetMode=\"External\"" } else { "" });
    }
    s + "</Relationships>"
}

fn estilos_xml() -> String {
    let n = Formato::default();
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles xmlns:w=\"{W}\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"{0}\" w:eastAsia=\"{0}\" w:hAnsi=\"{0}\" w:cs=\"{0}\"/><w:sz w:val=\"{1}\"/><w:szCs w:val=\"{1}\"/><w:lang w:val=\"es-ES\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>",
        n.familia.nombre(),
        (n.tam * 2.0) as i64
    );
    for e in ESTILOS {
        let f = e.formato();
        let (antes, despues, izq) = e.espacios();
        let mut ppr = format!("<w:spacing w:before=\"{}\" w:after=\"{}\"{}/>", twips(antes), twips(despues), if e == Estilo::Codigo { " w:line=\"240\" w:lineRule=\"auto\"" } else { "" });
        if izq > 0.0 {
            ppr += &format!("<w:ind w:left=\"{}\" w:right=\"{}\"/>", twips(izq), twips(izq));
        }
        if e.nivel() > 0 && e != Estilo::Titulo {
            ppr = format!("<w:keepNext/><w:keepLines/>{ppr}<w:outlineLvl w:val=\"{}\"/>", e.nivel() - 1);
        }
        let defecto = if e == Estilo::Normal { " w:default=\"1\"" } else { "" };
        let basado = if e == Estilo::Normal { String::new() } else { "<w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/>".into() };
        s += &format!(
            "<w:style w:type=\"paragraph\"{defecto} w:styleId=\"{}\"><w:name w:val=\"{}\"/>{basado}<w:qFormat/><w:pPr>{ppr}</w:pPr>{}</w:style>",
            id_estilo(e),
            nombre_estilo(e),
            rpr(&f, &n)
        );
    }
    for k in 1..=3 {
        s += &format!("<w:style w:type=\"paragraph\" w:styleId=\"TOC{k}\"><w:name w:val=\"toc {k}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"60\"/><w:ind w:left=\"{}\"/></w:pPr></w:style>", (k - 1) * 280);
    }
    s += "<w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:rPr><w:color w:val=\"1155CC\"/><w:u w:val=\"single\"/></w:rPr></w:style>";
    s + "</w:styles>"
}

fn numeracion_xml(numeros: usize) -> String {
    let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"{W}\">");
    let vinetas = ["\u{2022}", "\u{25e6}", "\u{25aa}"];
    s += "<w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>";
    for k in 0..9 {
        s += &format!(
            "<w:lvl w:ilvl=\"{k}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\" w:hint=\"default\"/></w:rPr></w:lvl>",
            vinetas[k % 3],
            (k + 1) * 360
        );
    }
    s += "</w:abstractNum><w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>";
    for k in 0..9 {
        let fmt = ["decimal", "lowerLetter", "lowerRoman"][k % 3];
        s += &format!(
            "<w:lvl w:ilvl=\"{k}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{fmt}\"/><w:lvlText w:val=\"%{}.\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
            k + 1,
            (k + 1) * 360
        );
    }
    s += "</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>";
    for n in 0..numeros {
        s += &format!("<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"1\"/></w:lvlOverride></w:num>", n + 2);
    }
    s + "</w:numbering>"
}

/// El DOCX del documento. `titulos` (de las páginas ya hechas) da el índice tal como está ahora.
pub fn guarda(d: &Documento, titulos: &[Titulo]) -> Vec<u8> {
    let h = d.hoja;
    let util = h.ancho - h.margenes[1] - h.margenes[3];
    let mut medios = Vec::new();
    let mut numeros = Vec::new();
    let mut ids = 0u32;
    let mut cuerpo = String::new();
    let mut rels = vec![
        ("rId1".to_string(), "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles", "styles.xml".to_string(), false),
        ("rId2".to_string(), "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering", "numbering.xml".to_string(), false),
        ("rId3".to_string(), "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings", "settings.xml".to_string(), false),
    ];
    let mut bordes: Vec<(&str, String, Vec<(String, &'static str, String, bool)>)> = Vec::new();
    for (nombre, ps) in [("header1", &d.cabecera), ("footer1", &d.pie)] {
        if ps.iter().all(|p| p.letras.is_empty()) {
            continue;
        }
        let mut x = Parte { d, rels: Vec::new(), medios: &mut medios, numeros: &mut numeros, ids: &mut ids, titulos, util };
        let mut o = String::new();
        x.parrafos(&mut o, ps, false);
        let rels = x.rels;
        bordes.push((nombre, o, rels));
    }
    {
        let mut x = Parte { d, rels: Vec::new(), medios: &mut medios, numeros: &mut numeros, ids: &mut ids, titulos, util };
        x.parrafos(&mut cuerpo, &d.cuerpo, true);
        rels.extend(x.rels);
    }
    let mut sect = String::from("<w:sectPr>");
    for (nombre, _, _) in &bordes {
        let (tipo, etiqueta) = if nombre.starts_with('h') { ("header", "headerReference") } else { ("footer", "footerReference") };
        let id = format!("rId{}", if tipo == "header" { 4 } else { 5 });
        rels.push((id.clone(), if tipo == "header" { "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" } else { "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" }, format!("{nombre}.xml"), false));
        sect += &format!("<w:{etiqueta} w:type=\"default\" r:id=\"{id}\"/>");
    }
    sect += &format!(
        "<w:pgSz w:w=\"{}\" w:h=\"{}\"/><w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"{}\" w:footer=\"{}\" w:gutter=\"0\"/></w:sectPr>",
        twips(h.ancho),
        twips(h.alto),
        twips(h.margenes[0]),
        twips(h.margenes[1]),
        twips(h.margenes[2]),
        twips(h.margenes[3]),
        twips(h.margenes[0] * 0.5),
        twips(h.margenes[2] * 0.5)
    );
    let documento = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document {NS}><w:body>{cuerpo}{sect}</w:body></w:document>");
    let hay_indice = d.cuerpo.iter().any(|p| p.letras.iter().any(|c| matches!(d.obj(c.c), Some(Objeto::Indice))));
    let ajustes = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"{W}\">{}<w:defaultTabStop w:val=\"720\"/><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>",
        if hay_indice { "<w:updateFields w:val=\"true\"/>" } else { "" }
    );
    let mut tipos = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/><Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/><Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>");
    for (nombre, _, _) in &bordes {
        let t = if nombre.starts_with('h') { "header" } else { "footer" };
        tipos += &format!("<Override PartName=\"/word/{nombre}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{t}+xml\"/>");
    }
    tipos += "</Types>";
    let raiz = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>";
    let core = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>",
        esc(&d.titulo),
        esc(&d.autor)
    );
    let mut z = Zip::default();
    z.pon("[Content_Types].xml", tipos.as_bytes());
    z.pon("_rels/.rels", raiz.as_bytes());
    z.pon("docProps/core.xml", core.as_bytes());
    z.pon("word/document.xml", documento.as_bytes());
    z.pon("word/_rels/document.xml.rels", rels_xml(&rels).as_bytes());
    z.pon("word/styles.xml", estilos_xml().as_bytes());
    z.pon("word/numbering.xml", numeracion_xml(numeros.len()).as_bytes());
    z.pon("word/settings.xml", ajustes.as_bytes());
    for (nombre, o, r) in &bordes {
        let raiz = if nombre.starts_with('h') { "w:hdr" } else { "w:ftr" };
        z.pon(&format!("word/{nombre}.xml"), format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<{raiz} {NS}>{o}</{raiz}>").as_bytes());
        if !r.is_empty() {
            z.pon(&format!("word/_rels/{nombre}.xml.rels"), rels_xml(r).as_bytes());
        }
    }
    for (nombre, datos) in &medios {
        z.pon(&format!("word/media/{nombre}"), datos);
    }
    z.fin()
}

// =====================================================================================================================
// Leer

#[derive(Clone)]
struct EstiloW {
    estilo: Estilo,
    f: Formato,
    alin: Option<Alin>,
    num: Option<(String, u8)>,
    interlineado: Option<u16>,
    basado: Option<String>,
    nombre: String,
    /// Lo que pone en las letras (para mezclarlo con el de su base).
    rpr: String,
    ppr: String,
}

/// Lo que dice un `w:rPr` (como texto, para poder aplicarlo encima de otro formato).
fn aplica_rpr(f: &mut Formato, xml: &str) {
    let mut en_rpr_cambio = 0;
    for p in Lector::nuevo(xml) {
        let Pieza::Abre { nombre, atributos: a, vacia } = p else {
            if let Pieza::Cierra("w:rPrChange") = p {
                en_rpr_cambio = 0;
            }
            continue;
        };
        if nombre == "w:rPrChange" && !vacia {
            en_rpr_cambio = 1;
        }
        if en_rpr_cambio > 0 {
            continue;
        }
        let val = atributo(a, "w:val");
        let si = || !matches!(val.as_deref(), Some("0") | Some("false") | Some("off") | Some("none"));
        match nombre {
            "w:rFonts" => {
                if let Some(n) = atributo(a, "w:ascii").or_else(|| atributo(a, "w:hAnsi")) {
                    f.familia = Familia::parecida(&n);
                } else if atributo(a, "w:asciiTheme").is_some() {
                    f.familia = Familia::Sans;
                }
            }
            "w:b" => f.negrita = si(),
            "w:i" => f.cursiva = si(),
            "w:strike" | "w:dstrike" => f.tachado = si(),
            "w:u" => f.subrayado = si(),
            "w:color" => f.color = val.as_deref().and_then(color_de).unwrap_or(0),
            "w:sz" => {
                if let Some(v) = val.and_then(|v| v.parse::<f32>().ok()) {
                    f.tam = (v / 2.0).clamp(1.0, 400.0);
                }
            }
            "w:highlight" => {
                f.fondo = match val.as_deref().unwrap_or("none") {
                    "yellow" => 0xFFFF00,
                    "green" => 0x00FF00,
                    "cyan" => 0x00FFFF,
                    "magenta" => 0xFF00FF,
                    "blue" => 0x0000FF,
                    "red" => 0xFF0000,
                    "darkBlue" => 0x000080,
                    "darkCyan" => 0x008080,
                    "darkGreen" => 0x008000,
                    "darkMagenta" => 0x800080,
                    "darkRed" => 0x800000,
                    "darkYellow" => 0x808000,
                    "darkGray" => 0x808080,
                    "lightGray" => 0xC0C0C0,
                    "black" => 0x000000,
                    "white" => 0xFFFFFF,
                    _ => SIN,
                }
            }
            "w:shd" => {
                if let Some(c) = atributo(a, "w:fill").as_deref().and_then(color_de).filter(|c| *c != 0xFFFFFF) {
                    f.fondo = c;
                }
            }
            "w:vertAlign" => {
                f.alto = match val.as_deref() {
                    Some("superscript") => 1,
                    Some("subscript") => -1,
                    _ => 0,
                }
            }
            _ => {}
        }
    }
}

fn parse_alin(v: &str) -> Option<Alin> {
    Some(match v {
        "left" | "start" => Alin::Izq,
        "center" => Alin::Centro,
        "right" | "end" => Alin::Dcha,
        "both" | "distribute" | "thaiDistribute" => Alin::Just,
        _ => return None,
    })
}

/// Lo que dice un `w:pPr` que sirva a un estilo: alineación, lista e interlineado.
fn aplica_ppr(e: &mut EstiloW, xml: &str) {
    let mut ilvl = 0u8;
    let mut num = None;
    for p in Lector::nuevo(xml) {
        if let Pieza::Abre { nombre, atributos: a, .. } = p {
            match nombre {
                "w:jc" => {
                    if let Some(x) = atributo(a, "w:val").as_deref().and_then(parse_alin) {
                        e.alin = Some(x)
                    }
                }
                "w:ilvl" => ilvl = atributo(a, "w:val").and_then(|v| v.parse().ok()).unwrap_or(0),
                "w:numId" => num = atributo(a, "w:val"),
                "w:spacing" => {
                    if atributo(a, "w:lineRule").is_none_or(|r| r == "auto")
                        && let Some(l) = atributo(a, "w:line").and_then(|v| v.parse::<u32>().ok())
                    {
                        e.interlineado = Some((l * 100 / 240).clamp(80, 300) as u16);
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(n) = num {
        e.num = Some((n, ilvl));
    }
}

/// Saca de `xml` el trozo de dentro de la primera etiqueta `nombre` (sin ella), si la hay.
fn dentro<'a>(xml: &'a str, nombre: &str) -> Option<&'a str> {
    let a = format!("<{nombre}");
    let mut desde = 0;
    loop {
        let i = desde + xml[desde..].find(&a)?;
        let resto = &xml[i + a.len()..];
        if resto.starts_with(|c: char| c == '>' || c == '/' || c.is_whitespace()) {
            let f = resto.find('>')?;
            if resto[..f].ends_with('/') {
                return Some("");
            }
            let cuerpo = &resto[f + 1..];
            let fin = cuerpo.find(&format!("</{nombre}>")).unwrap_or(cuerpo.len());
            return Some(&cuerpo[..fin]);
        }
        desde = i + a.len();
    }
}

fn lee_estilos(xml: &str) -> (Formato, Option<u16>, BTreeMap<String, EstiloW>) {
    let mut base = Formato { familia: Familia::Serif, tam: 10.0, ..Formato::default() };
    let mut inter = None;
    if let Some(dd) = dentro(xml, "w:docDefaults") {
        if let Some(r) = dentro(dd, "w:rPrDefault") {
            aplica_rpr(&mut base, r);
        }
        if let Some(p) = dentro(dd, "w:pPrDefault") {
            let mut e = EstiloW { estilo: Estilo::Normal, f: base, alin: None, num: None, interlineado: None, basado: None, nombre: String::new(), rpr: String::new(), ppr: String::new() };
            aplica_ppr(&mut e, p);
            inter = e.interlineado;
        }
    }
    let mut m: BTreeMap<String, EstiloW> = BTreeMap::new();
    let mut resto = xml;
    while let Some(i) = resto.find("<w:style ") {
        let r = &resto[i..];
        let f = r.find("</w:style>").map_or(r.len(), |f| f + 10);
        let trozo = &r[..f];
        resto = &r[f.min(r.len())..];
        let cab = &trozo[..trozo.find('>').unwrap_or(trozo.len())];
        if atributo(cab, "w:type").as_deref() != Some("paragraph") {
            continue;
        }
        let Some(id) = atributo(cab, "w:styleId") else { continue };
        let nombre = dentro(trozo, "w:name").map(|_| ()).and_then(|_| {
            let k = trozo.find("<w:name ")?;
            atributo(&trozo[k..k + trozo[k..].find('>')?], "w:val")
        });
        let basado = trozo.find("<w:basedOn ").and_then(|k| atributo(&trozo[k..k + trozo[k..].find('>').unwrap_or(0)], "w:val"));
        let rpr = trozo.find("<w:rPr").and_then(|k| trozo[k..].find("</w:rPr>").map(|f| String::from(&trozo[k..k + f + 8]))).unwrap_or_default();
        let ppr = trozo.find("<w:pPr").and_then(|k| trozo[k..].find("</w:pPr>").map(|f| String::from(&trozo[k..k + f + 8]))).unwrap_or_default();
        let nombre = nombre.unwrap_or_else(|| id.clone());
        m.insert(id, EstiloW { estilo: Estilo::Normal, f: base, alin: None, num: None, interlineado: None, basado, nombre, rpr, ppr });
    }
    // cada estilo, con lo de su base primero
    let ids: Vec<String> = m.keys().cloned().collect();
    let mut hechos: BTreeMap<String, EstiloW> = BTreeMap::new();
    for id in ids {
        let mut cadena = vec![id.clone()];
        let mut k = id.clone();
        while let Some(b) = m.get(&k).and_then(|e| e.basado.clone()) {
            if cadena.contains(&b) || cadena.len() > 12 || !m.contains_key(&b) {
                break;
            }
            cadena.push(b.clone());
            k = b;
        }
        let mut e = m[&id].clone();
        let mut f = base;
        let mut x = EstiloW { alin: None, num: None, interlineado: None, ..e.clone() };
        for c in cadena.iter().rev() {
            aplica_rpr(&mut f, &m[c].rpr);
            aplica_ppr(&mut x, &m[c].ppr);
        }
        e.f = f;
        e.alin = x.alin;
        e.num = x.num;
        e.interlineado = x.interlineado;
        // cuál de los nuestros es: por el nombre, o por el de su base
        let mut estilo = Estilo::Normal;
        for c in &cadena {
            let n = m[c].nombre.to_lowercase();
            let id = c.to_lowercase();
            let s = match (n.as_str(), id.as_str()) {
                ("title", _) | (_, "title") | (_, "titulo") => Some(Estilo::Titulo),
                ("subtitle", _) | (_, "subtitle") | (_, "subttulo") => Some(Estilo::Subtitulo),
                ("heading 1", _) | (_, "heading1") | (_, "ttulo1") => Some(Estilo::T1),
                ("heading 2", _) | (_, "heading2") | (_, "ttulo2") => Some(Estilo::T2),
                ("heading 3", _) | (_, "heading3") | (_, "ttulo3") => Some(Estilo::T3),
                ("quote", _) | ("intense quote", _) | (_, "quote") | (_, "cita") => Some(Estilo::Cita),
                ("código", _) | ("codigo", _) | ("html preformatted", _) | ("source code", _) | ("preformatted text", _) => Some(Estilo::Codigo),
                _ if n.starts_with("heading ") => Some(Estilo::T3),
                _ => None,
            };
            if let Some(s) = s {
                estilo = s;
                break;
            }
        }
        e.estilo = estilo;
        hechos.insert(id, e);
    }
    (base, inter, hechos)
}

/// numId → si cada nivel es de viñetas.
fn lee_numeracion(xml: &str) -> BTreeMap<String, [bool; 9]> {
    let mut abstractos: BTreeMap<String, [bool; 9]> = BTreeMap::new();
    let mut resto = xml;
    while let Some(i) = resto.find("<w:abstractNum ") {
        let r = &resto[i..];
        let f = r.find("</w:abstractNum>").map_or(r.len(), |f| f + 16);
        let trozo = &r[..f];
        resto = &r[f.min(r.len())..];
        let cab = &trozo[..trozo.find('>').unwrap_or(0)];
        let Some(id) = atributo(cab, "w:abstractNumId") else { continue };
        let mut v = [false; 9];
        let mut nivel = 0usize;
        for p in Lector::nuevo(trozo) {
            if let Pieza::Abre { nombre, atributos: a, .. } = p {
                match nombre {
                    "w:lvl" => nivel = atributo(a, "w:ilvl").and_then(|x| x.parse().ok()).unwrap_or(0).min(8),
                    "w:numFmt" => v[nivel] = matches!(atributo(a, "w:val").as_deref(), Some("bullet") | Some("none")),
                    _ => {}
                }
            }
        }
        abstractos.insert(id, v);
    }
    let mut m = BTreeMap::new();
    let mut resto = xml;
    while let Some(i) = resto.find("<w:num ") {
        let r = &resto[i..];
        let f = r.find("</w:num>").map_or(r.len(), |f| f + 8);
        let trozo = &r[..f];
        resto = &r[f.min(r.len())..];
        let cab = &trozo[..trozo.find('>').unwrap_or(0)];
        let Some(id) = atributo(cab, "w:numId") else { continue };
        if let Some(k) = trozo.find("<w:abstractNumId ")
            && let Some(a) = atributo(&trozo[k..k + trozo[k..].find('>').unwrap_or(0)], "w:val")
            && let Some(v) = abstractos.get(&a)
        {
            m.insert(id, *v);
        }
    }
    m
}

fn lee_rels(z: &[u8], nombre: &str) -> BTreeMap<String, (String, bool)> {
    let mut m = BTreeMap::new();
    let Some(x) = zip::saca(z, nombre) else { return m };
    let x = String::from_utf8_lossy(&x).into_owned();
    for p in Lector::nuevo(&x) {
        if let Pieza::Abre { nombre: "Relationship", atributos: a, .. } = p
            && let (Some(id), Some(t)) = (atributo(a, "Id"), atributo(a, "Target"))
        {
            m.insert(id, (t, atributo(a, "TargetMode").is_some_and(|m| m == "External")));
        }
    }
    m
}

/// Lo que se va montando de un campo (los antiguos de Word con `w:fldChar` o un control de contenido).
#[derive(Default, Clone)]
struct CampoW {
    instr: String,
    separado: bool,
    nombre: String,
    casilla: Option<bool>,
    lista: Vec<String>,
    lista_ok: bool,
    valor: String,
}

#[derive(Default, Clone)]
struct ControlW {
    tag: String,
    alias: String,
    tipo: u8, // 0 ninguno, 1 texto, 2 casilla, 3 lista, 4 fecha, 9 índice
    marcada: bool,
    opciones: Vec<String>,
    marcador: bool,
    valor: String,
    en_pr: bool,
    profundidad: usize,
}

struct Leer<'a> {
    z: &'a [u8],
    dir: String,
    rels: BTreeMap<String, (String, bool)>,
    estilos: &'a BTreeMap<String, EstiloW>,
    base: Formato,
    inter: u16,
    nums: &'a BTreeMap<String, [bool; 9]>,
    lee: LeeImagen<'a>,
    d: &'a mut Documento,
    max_img: f32,
    salida: Vec<Parrafo>,
    pila: Vec<(Parrafo, Option<(String, u8)>, Formato)>,
    tablas: Vec<(u32, u16, u16)>,
    nueva_tabla: u32,
    saltar: Option<(String, usize)>,
    campos: Vec<CampoW>,
    controles: Vec<ControlW>,
    /// 1 si se está dentro de un campo TOC, 2 si de un control de contenido de índice.
    en_indice: u8,
    descarta: bool,
    salto_siguiente: bool,
    hoja: Option<Hoja>,
    cabecera: Option<String>,
    pie: Option<String>,
}

impl Leer<'_> {
    fn estilo(&self, id: Option<&str>) -> EstiloW {
        id.and_then(|i| self.estilos.get(i)).cloned().unwrap_or_else(|| {
            self.estilos.values().find(|e| e.nombre == "Normal").cloned().unwrap_or(EstiloW {
                estilo: Estilo::Normal,
                f: self.base,
                alin: None,
                num: None,
                interlineado: None,
                basado: None,
                nombre: String::new(),
                rpr: String::new(),
                ppr: String::new(),
            })
        })
    }
    fn letra(&mut self, c: char, f: Formato) {
        if self.en_indice > 0 || self.descarta {
            return;
        }
        // dentro de un control de formulario o de un campo, el texto es su valor
        if let Some(k) = self.controles.iter_mut().rev().find(|k| k.tipo > 0) {
            if k.tipo != 9 {
                k.valor.push(c);
            }
            return;
        }
        if let Some(k) = self.campos.last_mut() {
            let i = k.instr.trim_start().to_uppercase();
            if i.starts_with("FORMTEXT") || i.starts_with("FORMDROPDOWN") {
                k.valor.push(c);
                return;
            }
            if i.starts_with("PAGE") || i.starts_with("NUMPAGES") || i.starts_with("FORMCHECKBOX") || i.starts_with("TOC") || i.starts_with("SECTIONPAGES") {
                return;
            }
        }
        if let Some((p, _, _)) = self.pila.last_mut() {
            let n = self.d.formato(f);
            p.letras.push(Car { c, f: n });
        }
    }
    fn objeto(&mut self, o: Objeto, f: Formato) {
        if self.en_indice > 0 || self.descarta {
            return;
        }
        if self.pila.is_empty() {
            self.abre_parrafo();
        }
        let c = self.d.objeto(o);
        let n = self.d.formato(f);
        if let Some((p, _, _)) = self.pila.last_mut() {
            p.letras.push(Car { c, f: n });
        }
    }
    fn abre_parrafo(&mut self) {
        let e = self.estilo(None);
        let mut p = Parrafo::nuevo(e.estilo);
        p.interlineado = e.interlineado.unwrap_or(self.inter);
        p.vacio = self.d.formato(e.f);
        p.salto = core::mem::take(&mut self.salto_siguiente);
        if let Some(&(t, f, c)) = self.tablas.first() {
            p.celda = Some(Celda { tabla: t, fila: f.saturating_sub(1), col: c.saturating_sub(1) });
        }
        self.pila.push((p, None, e.f));
    }
    fn cierra_parrafo(&mut self) {
        let Some((mut p, num, _)) = self.pila.pop() else { return };
        if self.descarta {
            self.descarta = false;
            return;
        }
        // lo de dentro del índice sobra (menos el párrafo que lo tiene)
        if self.en_indice > 0 && !p.letras.iter().any(|c| matches!(self.d.obj(c.c), Some(Objeto::Indice))) {
            return;
        }
        if let Some((id, nivel)) = num
            && let Some(v) = self.nums.get(&id)
        {
            p.lista = if v[nivel.min(8) as usize] { Lista::Vinetas } else { Lista::Numeros };
            p.nivel = nivel.min(8);
            if id == "0" {
                p.lista = Lista::Nada;
            }
        }
        if p.lista != Lista::Nada {
            p.sangria = 0.0;
        }
        self.salida.push(p);
    }
    fn formato_run(&self) -> Formato {
        self.pila.last().map_or(self.base, |(_, _, b)| *b)
    }
    /// Una imagen de `rid`, con su tamaño en puntos si se sabe.
    fn pon_imagen(&mut self, rid: &str, tam: Option<(f32, f32)>) {
        let Some((destino, false)) = self.rels.get(rid).cloned() else { return };
        let ruta = if let Some(r) = destino.strip_prefix('/') { String::from(r) } else { format!("{}{}", self.dir, destino) };
        let ruta = normaliza(&ruta);
        let Some(datos) = zip::saca(self.z, &ruta) else { return };
        let img = imagen(datos, self.lee, tam, self.max_img);
        let f = self.formato_run();
        self.objeto(Objeto::Imagen(img), f);
    }
    fn lee(&mut self, xml: &str) {
        let mut f = self.base;
        let mut en_run = false;
        let mut en_rpr = String::new();
        let mut capturando_rpr: usize = 0;
        let mut capturando_ppr: usize = 0;
        let mut ppr = String::new();
        let mut en_t = false;
        let mut en_instr = false;
        let mut enlace: u16 = 0;
        let mut pila_enlaces: Vec<u16> = Vec::new();
        let mut extension: Option<(f32, f32)> = None;
        let mut blip: Option<String> = None;
        let mut vml: Option<(f32, f32)> = None;
        let mut capturar_ffdata = false;
        for pieza in Lector::nuevo(xml) {
            // saltando un trozo entero
            if let Some((n, prof)) = self.saltar.as_mut() {
                match &pieza {
                    Pieza::Abre { nombre, vacia: false, .. } if nombre == n => *prof += 1,
                    Pieza::Cierra(c) if c == n => {
                        *prof -= 1;
                        if *prof == 0 {
                            self.saltar = None;
                        }
                    }
                    _ => {}
                }
                continue;
            }
            // dentro de un rPr o un pPr: se guarda el texto para leerlo de una vez al cerrar
            if capturando_rpr > 0 || capturando_ppr > 0 {
                let destino = if capturando_ppr > 0 { &mut ppr } else { &mut en_rpr };
                match &pieza {
                    Pieza::Abre { nombre, atributos, vacia } => {
                        *destino += &format!("<{nombre}{atributos}{}>", if *vacia { "/" } else { "" });
                        if !vacia && (*nombre == "w:rPr" || *nombre == "w:pPr") {
                            if capturando_ppr > 0 { capturando_ppr += 1 } else { capturando_rpr += 1 }
                        }
                    }
                    Pieza::Cierra(n) => {
                        *destino += &format!("</{n}>");
                        if *n == "w:rPr" || *n == "w:pPr" {
                            if capturando_ppr > 0 { capturando_ppr -= 1 } else { capturando_rpr -= 1 }
                            if capturando_ppr == 0 && capturando_rpr == 0 {
                                if *n == "w:pPr" {
                                    self.aplica_ppr_parrafo(&ppr);
                                } else {
                                    f = self.formato_run();
                                    aplica_rpr(&mut f, &en_rpr);
                                    f.enlace = enlace;
                                }
                            } else if *n == "w:pPr" && capturando_ppr == 0 {
                                self.aplica_ppr_parrafo(&ppr);
                            }
                        }
                    }
                    Pieza::Texto(_) => {}
                }
                continue;
            }
            match pieza {
                Pieza::Abre { nombre, atributos: a, vacia } => match nombre {
                    "w:p" => {
                        self.abre_parrafo();
                        if vacia {
                            self.cierra_parrafo();
                        }
                    }
                    "w:pPr" if !vacia => {
                        capturando_ppr = 1;
                        ppr.clear();
                        ppr += "<w:pPr>";
                    }
                    "w:r" if !vacia => {
                        en_run = true;
                        f = self.formato_run();
                        f.enlace = enlace;
                    }
                    "w:rPr" if !vacia && en_run => {
                        capturando_rpr = 1;
                        en_rpr.clear();
                        en_rpr += "<w:rPr>";
                    }
                    "w:t" if !vacia => en_t = true,
                    "w:instrText" if !vacia => en_instr = true,
                    "w:tab" if en_run => self.letra('\t', f),
                    "w:br" | "w:cr" if en_run => {
                        if atributo(a, "w:type").as_deref() == Some("page") {
                            // salto de página: lo que sigue va en un párrafo nuevo, en otra hoja
                            if let Some((p, n, q)) = self.pila.pop() {
                                let mut sig = p.hermano();
                                sig.salto = true;
                                let num = n.clone();
                                self.pila.push((p, n, q));
                                self.cierra_parrafo();
                                self.pila.push((sig, num, q));
                            }
                        } else {
                            self.letra(LINEA, f);
                        }
                    }
                    "w:noBreakHyphen" => self.letra('-', f),
                    "w:sym" => {
                        if let Some(c) = atributo(a, "w:char").and_then(|c| u32::from_str_radix(&c, 16).ok()).and_then(char::from_u32).filter(|c| (*c as u32) < 0xF000) {
                            self.letra(c, f);
                        }
                    }
                    "w:del" | "w:moveFrom" | "mc:Fallback" | "w:footnoteReference" | "w:endnoteReference" | "w:commentReference" | "w:delText" | "wp:docPr" | "w:sdtEndPr" if !vacia => {
                        self.saltar = Some((String::from(nombre), 1));
                    }
                    "w:hyperlink" if !vacia => {
                        pila_enlaces.push(enlace);
                        if let Some((u, true)) = atributo(a, "r:id").and_then(|r| self.rels.get(&r).cloned()) {
                            self.d.enlaces.push(u);
                            enlace = self.d.enlaces.len().min(u16::MAX as usize) as u16;
                        }
                    }
                    "w:fldSimple" => {
                        let instr = atributo(a, "w:instr").unwrap_or_default().trim().to_uppercase();
                        let fs = self.formato_run();
                        if instr.starts_with("PAGE") {
                            self.objeto(Objeto::Pagina, fs);
                        } else if instr.starts_with("NUMPAGES") || instr.starts_with("SECTIONPAGES") {
                            self.objeto(Objeto::Paginas, fs);
                        }
                        if !vacia && (instr.starts_with("PAGE") || instr.starts_with("NUMPAGES") || instr.starts_with("SECTIONPAGES")) {
                            self.saltar = Some((String::from("w:fldSimple"), 1));
                        }
                    }
                    "w:fldChar" => match atributo(a, "w:fldCharType").as_deref() {
                        Some("begin") => {
                            self.campos.push(CampoW::default());
                            capturar_ffdata = !vacia;
                        }
                        Some("separate") => {
                            self.empieza_resultado(f);
                            if let Some(k) = self.campos.last_mut() {
                                k.separado = true;
                            }
                        }
                        Some("end") => {
                            if let Some(k) = self.campos.last()
                                && !k.separado
                            {
                                self.empieza_resultado(f);
                            }
                            self.acaba_campo(f);
                        }
                        _ => {}
                    },
                    "w:name" if capturar_ffdata => {
                        if let Some(k) = self.campos.last_mut() {
                            k.nombre = atributo(a, "w:val").unwrap_or_default();
                        }
                    }
                    "w:checkBox" if capturar_ffdata => {
                        if let Some(k) = self.campos.last_mut() {
                            k.casilla = Some(false);
                        }
                    }
                    "w:default" | "w:checked" if capturar_ffdata => {
                        if let Some(k) = self.campos.last_mut()
                            && k.casilla.is_some()
                        {
                            let v = atributo(a, "w:val");
                            let si = nombre == "w:checked" && !matches!(v.as_deref(), Some("0") | Some("false"));
                            let def = nombre == "w:default" && v.as_deref() == Some("1");
                            if nombre == "w:checked" {
                                k.casilla = Some(si);
                            } else if def && k.casilla == Some(false) {
                                k.casilla = Some(true);
                            }
                        }
                    }
                    "w:listEntry" if capturar_ffdata => {
                        if let Some(k) = self.campos.last_mut() {
                            k.lista.push(atributo(a, "w:val").unwrap_or_default());
                            k.lista_ok = true;
                        }
                    }
                    "w:sdt" if !vacia => {
                        let prof = self.pila.len();
                        self.controles.push(ControlW { en_pr: false, profundidad: prof, ..Default::default() });
                    }
                    "w:sdtPr" if !vacia => {
                        if let Some(k) = self.controles.last_mut() {
                            k.en_pr = true;
                        }
                    }
                    "w:tag" | "w:alias" | "w:text" | "w14:checkbox" | "w14:checked" | "w:dropDownList" | "w:comboBox" | "w:listItem" | "w:date" | "w:showingPlcHdr" | "w:docPartGallery"
                        if self.controles.last().is_some_and(|k| k.en_pr) =>
                    {
                        let k = self.controles.last_mut().unwrap();
                        match nombre {
                            "w:tag" => k.tag = atributo(a, "w:val").unwrap_or_default(),
                            "w:alias" => k.alias = atributo(a, "w:val").unwrap_or_default(),
                            "w:text" | "w:date" => k.tipo = 1,
                            "w14:checkbox" => k.tipo = 2,
                            "w14:checked" => k.marcada = matches!(atributo(a, "w14:val").as_deref(), Some("1") | Some("true")),
                            "w:dropDownList" | "w:comboBox" => k.tipo = 3,
                            "w:listItem" => k.opciones.push(atributo(a, "w:displayText").or_else(|| atributo(a, "w:value")).unwrap_or_default()),
                            "w:showingPlcHdr" => k.marcador = true,
                            _ => {
                                if atributo(a, "w:val").is_some_and(|v| v.starts_with("Table of Contents")) {
                                    k.tipo = 9;
                                }
                            }
                        }
                    }
                    "w:tbl" if !vacia => {
                        if self.tablas.is_empty() {
                            self.nueva_tabla += 1;
                        }
                        let t = self.tablas.first().map_or(self.nueva_tabla, |x| x.0);
                        self.tablas.push((t, 0, 0));
                    }
                    "w:tr" if !vacia => {
                        if let Some(x) = self.tablas.last_mut() {
                            x.1 += 1;
                            x.2 = 0;
                        }
                    }
                    "w:tc" if !vacia => {
                        if let Some(x) = self.tablas.last_mut() {
                            x.2 += 1;
                        }
                    }
                    "w:gridSpan" => {
                        let n: u16 = atributo(a, "w:val").and_then(|v| v.parse().ok()).unwrap_or(1);
                        if let Some(x) = self.tablas.last_mut() {
                            x.2 += n.saturating_sub(1);
                        }
                    }
                    "wp:extent" => {
                        let cx: f32 = atributo(a, "cx").and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        let cy: f32 = atributo(a, "cy").and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        extension = Some((cx / 12700.0, cy / 12700.0));
                    }
                    "a:blip" => blip = atributo(a, "r:embed"),
                    "v:shape" => vml = atributo(a, "style").map(|s| estilo_vml(&s)),
                    "v:imagedata" => {
                        if let Some(r) = atributo(a, "r:id") {
                            self.pon_imagen(&r, vml);
                        }
                    }
                    "w:sectPr" if !vacia => {
                        // un salto de sección dentro del texto: lo que sigue va en otra hoja
                        if !self.pila.is_empty() {
                            self.salto_siguiente = true;
                        }
                    }
                    "w:pgSz" => {
                        let h = self.hoja.get_or_insert(A4);
                        if let Some(w) = atributo(a, "w:w").and_then(|v| v.parse::<f32>().ok()) {
                            h.ancho = (w / 20.0).clamp(144.0, 3000.0);
                        }
                        if let Some(v) = atributo(a, "w:h").and_then(|v| v.parse::<f32>().ok()) {
                            h.alto = (v / 20.0).clamp(144.0, 3000.0);
                        }
                    }
                    "w:pgMar" => {
                        let h = self.hoja.get_or_insert(A4);
                        for (k, n) in ["w:top", "w:right", "w:bottom", "w:left"].iter().enumerate() {
                            if let Some(v) = atributo(a, n).and_then(|v| v.parse::<f32>().ok()) {
                                h.margenes[k] = (v.abs() / 20.0).clamp(0.0, 400.0);
                            }
                        }
                    }
                    "w:headerReference" | "w:footerReference" => {
                        if atributo(a, "w:type").is_none_or(|t| t == "default")
                            && let Some(r) = atributo(a, "r:id")
                        {
                            if nombre == "w:headerReference" {
                                self.cabecera = Some(r);
                            } else {
                                self.pie = Some(r);
                            }
                        }
                    }
                    _ => {}
                },
                Pieza::Cierra(n) => match n {
                    "w:p" => self.cierra_parrafo(),
                    "w:r" => en_run = false,
                    "w:t" => en_t = false,
                    "w:instrText" => en_instr = false,
                    "w:hyperlink" => enlace = pila_enlaces.pop().unwrap_or(0),
                    "w:fldChar" => capturar_ffdata = false,
                    "w:sdtPr" => {
                        if let Some(k) = self.controles.last_mut() {
                            k.en_pr = false;
                            if k.tipo == 9 && self.en_indice == 0 {
                                // el índice entero se cambia por el nuestro
                                let fi = self.formato_run();
                                let cerrar = self.pila.is_empty();
                                self.objeto(Objeto::Indice, fi);
                                if cerrar {
                                    self.cierra_parrafo();
                                }
                                self.en_indice = 2;
                            }
                        }
                    }
                    "w:sdt" => {
                        if let Some(k) = self.controles.pop() {
                            if k.tipo == 9 {
                                if self.en_indice == 2 {
                                    self.en_indice = 0;
                                }
                            } else if k.tipo > 0 {
                                self.pon_control(k, f);
                            }
                        }
                    }
                    "w:tbl" => {
                        self.tablas.pop();
                    }
                    "w:drawing" => {
                        if let Some(r) = blip.take() {
                            self.pon_imagen(&r, extension);
                        }
                        extension = None;
                    }
                    "v:shape" => vml = None,
                    _ => {}
                },
                Pieza::Texto(t) => {
                    if en_instr {
                        if let Some(k) = self.campos.last_mut() {
                            k.instr += &t;
                        }
                    } else if en_t {
                        for c in t.chars() {
                            if c != '\r' && c != '\n' {
                                self.letra(c, f);
                            }
                        }
                    }
                }
            }
        }
        while !self.pila.is_empty() {
            self.cierra_parrafo();
        }
    }
    fn aplica_ppr_parrafo(&mut self, ppr: &str) {
        let estilos = self.estilos;
        let id = ppr.find("<w:pStyle ").and_then(|k| atributo(&ppr[k..k + ppr[k..].find('>').unwrap_or(0)], "w:val"));
        let e = id.as_deref().and_then(|i| estilos.get(i)).cloned().unwrap_or_else(|| self.estilo(None));
        let mut x = e.clone();
        x.alin = None;
        x.num = None;
        x.interlineado = None;
        aplica_ppr(&mut x, ppr);
        let mut vacio = e.f;
        if let Some(r) = dentro(ppr, "w:rPr") {
            aplica_rpr(&mut vacio, &format!("<w:rPr>{r}</w:rPr>"));
        }
        let salto = ppr.contains("<w:pageBreakBefore") && !ppr.contains("<w:pageBreakBefore w:val=\"0\"") && !ppr.contains("<w:pageBreakBefore w:val=\"false\"");
        let sangria = ppr.find("<w:ind ").map_or(0.0, |k| {
            let a = &ppr[k..k + ppr[k..].find('>').unwrap_or(0)];
            atributo(a, "w:left").or_else(|| atributo(a, "w:start")).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) / 20.0
        });
        let inter = self.inter;
        let Some((p, num, base)) = self.pila.last_mut() else { return };
        *base = e.f;
        p.estilo = e.estilo;
        p.alin = x.alin.or(e.alin).unwrap_or_default();
        p.interlineado = x.interlineado.or(e.interlineado).unwrap_or(inter);
        p.salto |= salto;
        let (_, _, s) = e.estilo.espacios();
        p.sangria = (sangria - s).max(0.0);
        *num = x.num.or(e.num);
        p.vacio = self.d.formato(vacio);
    }
    fn empieza_resultado(&mut self, f: Formato) {
        let Some(k) = self.campos.last() else { return };
        let i = k.instr.trim().to_uppercase();
        if i.starts_with("TOC") && self.en_indice == 0 {
            self.objeto(Objeto::Indice, f);
            self.en_indice = 1;
        }
    }
    fn acaba_campo(&mut self, f: Formato) {
        let Some(k) = self.campos.pop() else { return };
        let i = k.instr.trim().to_uppercase();
        if i.starts_with("TOC") {
            if self.en_indice == 1 {
                self.en_indice = 0;
                // si el índice acabó en otro párrafo, ese sobra
                if self.pila.last().is_some_and(|(p, _, _)| !p.letras.iter().any(|c| matches!(self.d.obj(c.c), Some(Objeto::Indice)))) {
                    self.descarta = true;
                }
            }
        } else if i.starts_with("PAGE") {
            self.objeto(Objeto::Pagina, f);
        } else if i.starts_with("NUMPAGES") || i.starts_with("SECTIONPAGES") {
            self.objeto(Objeto::Paginas, f);
        } else if i.starts_with("FORMCHECKBOX") {
            let mut c = Campo::nuevo(TipoCampo::Casilla, &k.nombre);
            c.marcada = k.casilla.unwrap_or(false);
            self.objeto(Objeto::Campo(c), f);
        } else if i.starts_with("FORMTEXT") || i.starts_with("FORMDROPDOWN") {
            let mut c = Campo::nuevo(if k.lista_ok { TipoCampo::Lista } else { TipoCampo::Texto }, &k.nombre);
            let v = k.valor.trim_matches(|c: char| c == '\u{2002}' || c == ' ');
            c.valor = if v.chars().all(|c| c == '_') { String::new() } else { v.into() };
            c.opciones = k.lista;
            self.objeto(Objeto::Campo(c), f);
        }
    }
    fn pon_control(&mut self, k: ControlW, f: Formato) {
        let partes: Vec<&str> = k.tag.split('|').collect();
        let mut c = if partes.len() >= 5 && partes[0] == "ruflux" {
            let tipo = match partes[1] {
                "casilla" => TipoCampo::Casilla,
                "opcion" => TipoCampo::Opcion,
                "lista" => TipoCampo::Lista,
                "firma" => TipoCampo::Firma,
                _ => TipoCampo::Texto,
            };
            let mut c = Campo::nuevo(tipo, partes[4]);
            if let (Ok(w), Ok(h)) = (partes[2].parse::<f32>(), partes[3].parse::<f32>()) {
                c.ancho = w.clamp(4.0, 2000.0);
                c.alto = h.clamp(4.0, 2000.0);
            }
            if tipo == TipoCampo::Opcion {
                c.opciones = vec![partes.get(5).copied().unwrap_or("").into()];
            }
            c
        } else {
            let tipo = match k.tipo {
                2 => TipoCampo::Casilla,
                3 => TipoCampo::Lista,
                _ => TipoCampo::Texto,
            };
            let nombre = if k.alias.is_empty() { k.tag.clone() } else { k.alias.clone() };
            Campo::nuevo(tipo, &nombre)
        };
        c.marcada = k.marcada;
        if c.tipo == TipoCampo::Lista && c.opciones.is_empty() {
            c.opciones = k.opciones;
        }
        let v = k.valor.trim();
        if k.marcador || v.chars().all(|c| c == '_') {
            if !k.marcador || v.chars().any(|c| c != '_') {
                c.ayuda = if v.chars().all(|c| c == '_') { String::new() } else { v.into() };
            } else {
                c.ayuda = String::new();
            }
        } else if matches!(c.tipo, TipoCampo::Texto | TipoCampo::Lista) {
            c.valor = v.into();
        }
        let _ = k.profundidad;
        self.objeto(Objeto::Campo(c), f);
        if self.pila.len() == 1 && self.tablas.is_empty() && k.profundidad == 0 {
            // un control suelto fuera de párrafo: va en el suyo
        }
    }
}

/// "width:120pt;height:40pt" (o en px, in, cm).
fn estilo_vml(s: &str) -> (f32, f32) {
    let mut w = 0.0;
    let mut h = 0.0;
    for parte in s.split(';') {
        let mut kv = parte.splitn(2, ':');
        let (k, v) = (kv.next().unwrap_or("").trim(), kv.next().unwrap_or("").trim());
        let (num, unidad) = v.split_at(v.find(|c: char| c.is_alphabetic()).unwrap_or(v.len()));
        let n: f32 = num.trim().parse().unwrap_or(0.0);
        let pt = match unidad {
            "in" => n * 72.0,
            "cm" => n * 72.0 / 2.54,
            "mm" => n * 72.0 / 25.4,
            "px" => n * 0.75,
            _ => n,
        };
        match k {
            "width" => w = pt,
            "height" => h = pt,
            _ => {}
        }
    }
    (w, h)
}

/// "word/../media/x.png" → "media/x.png".
fn normaliza(r: &str) -> String {
    let mut v: Vec<&str> = Vec::new();
    for p in r.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                v.pop();
            }
            p => v.push(p),
        }
    }
    v.join("/")
}

/// Lee un DOCX.
pub fn abre(z: &[u8], lee: LeeImagen) -> Option<Documento> {
    let doc = zip::saca(z, "word/document.xml")?;
    let doc = String::from_utf8_lossy(&doc).into_owned();
    let estilos_xml = zip::saca(z, "word/styles.xml").map(|x| String::from_utf8_lossy(&x).into_owned()).unwrap_or_default();
    let (base, inter, estilos) = lee_estilos(&estilos_xml);
    let nums = zip::saca(z, "word/numbering.xml").map(|x| lee_numeracion(&String::from_utf8_lossy(&x))).unwrap_or_default();
    let mut d = Documento::nuevo();
    d.cuerpo.clear();
    d.formatos.clear();
    let mut l = Leer {
        z,
        dir: "word/".into(),
        rels: lee_rels(z, "word/_rels/document.xml.rels"),
        estilos: &estilos,
        base,
        inter: inter.unwrap_or(100),
        nums: &nums,
        lee,
        d: &mut d,
        max_img: 451.0,
        salida: Vec::new(),
        pila: Vec::new(),
        tablas: Vec::new(),
        nueva_tabla: 0,
        saltar: None,
        campos: Vec::new(),
        controles: Vec::new(),
        en_indice: 0,
        descarta: false,
        salto_siguiente: false,
        hoja: None,
        cabecera: None,
        pie: None,
    };
    l.lee(&doc);
    let cuerpo = core::mem::take(&mut l.salida);
    let hoja = l.hoja.unwrap_or(A4);
    l.max_img = (hoja.ancho - hoja.margenes[1] - hoja.margenes[3]).max(72.0);
    let mut bordes = Vec::new();
    for rid in [l.cabecera.clone(), l.pie.clone()] {
        let Some((destino, _)) = rid.and_then(|r| l.rels.get(&r).cloned()) else {
            bordes.push(Vec::new());
            continue;
        };
        let ruta = normaliza(&format!("word/{destino}"));
        let Some(x) = zip::saca(z, &ruta) else {
            bordes.push(Vec::new());
            continue;
        };
        let x = String::from_utf8_lossy(&x).into_owned();
        let nombre = ruta.rsplit('/').next().unwrap_or("");
        let antes = core::mem::replace(&mut l.rels, lee_rels(z, &format!("word/_rels/{nombre}.rels")));
        l.lee(&x);
        l.rels = antes;
        bordes.push(core::mem::take(&mut l.salida));
    }
    drop(l);
    d.cuerpo = cuerpo;
    d.hoja = hoja;
    let mut b = bordes.into_iter();
    d.cabecera = b.next().unwrap_or_default();
    d.pie = b.next().unwrap_or_default();
    for p in d.cabecera.iter_mut().chain(d.pie.iter_mut()) {
        p.celda = None;
        p.salto = false;
    }
    if let Some(core) = zip::saca(z, "docProps/core.xml") {
        let c = String::from_utf8_lossy(&core).into_owned();
        d.titulo = dentro(&c, "dc:title").map(ru_oficina::xml::sin_entidades).unwrap_or_default();
        d.autor = dentro(&c, "dc:creator").map(ru_oficina::xml::sin_entidades).unwrap_or_default();
    }
    if d.cuerpo.is_empty() {
        let p = d.parrafo(Estilo::Normal);
        d.cuerpo.push(p);
    }
    if d.formatos.is_empty() {
        d.formato(Formato::default());
    }
    // una tabla sin celdas con párrafos no puede quedar al final: detrás, uno normal
    if d.cuerpo.last().is_some_and(|p| p.celda.is_some()) {
        let p = d.parrafo(Estilo::Normal);
        d.cuerpo.push(p);
    }
    Some(d)
}
