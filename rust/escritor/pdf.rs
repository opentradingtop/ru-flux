//! Exportar a PDF: cada hoja como se ve en pantalla. Las letras van como las básicas de PDF (Helvetica, Times y Courier,
//! que miden lo mismo que las del sistema) si todo lo escrito con ellas cabe en WinAnsi; si no, se mete el archivo de la
//! letra. Los campos son campos de formulario de verdad (se pueden rellenar y firmar en cualquier lector), los títulos son
//! marcadores, las líneas del índice llevan a su página y los enlaces se pueden pulsar.
use crate::comun::*;
use crate::doc::*;
use crate::maqueta::{Linea, Maqueta, tam_visto};
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use core::fmt::Write;
use ru_oficina::encoger::zlib;
use ru_oficina::letras::{Letras, SIMBOLOS};
use ru_pdf::escribir::escribe;
use ru_pdf::objeto::{Dic, Obj};
use ru_pdf::texto::{a_pdf, winansi};

const ESTANDAR: [[&str; 4]; 3] = [
    ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Helvetica-BoldOblique"],
    ["Times-Roman", "Times-Bold", "Times-Italic", "Times-BoldItalic"],
    ["Courier", "Courier-Bold", "Courier-Oblique", "Courier-BoldOblique"],
];

fn n(v: f32) -> String { dec(v) }
fn rgb(c: u32) -> String { format!("{} {} {}", n(((c >> 16) & 255) as f32 / 255.0), n(((c >> 8) & 255) as f32 / 255.0), n((c & 255) as f32 / 255.0)) }
fn nombre(s: &str) -> Obj { Obj::Nombre(s.as_bytes().to_vec()) }
fn r(k: u32) -> Obj { Obj::Ref(k, 0) }
fn cadena_pdf(s: &str) -> Obj { Obj::Cadena(a_pdf(s)) }
fn dic(v: Vec<(&str, Obj)>) -> Obj {
    let mut d = Dic::nuevo();
    for (k, x) in v {
        d.pon(k.as_bytes(), x);
    }
    Obj::Dic(d)
}
fn flujo(v: Vec<(&str, Obj)>, datos: &[u8], comprimir: bool) -> Obj {
    let mut d = Dic::nuevo();
    for (k, x) in v {
        d.pon(k.as_bytes(), x);
    }
    if comprimir && datos.len() > 64 {
        d.pon(b"Filter", nombre("FlateDecode"));
        Obj::Flujo(d, zlib(datos))
    } else {
        Obj::Flujo(d, datos.to_vec())
    }
}
fn texto_pdf(b: &[u8]) -> String {
    let mut o = Vec::new();
    escribe(&mut o, &Obj::Cadena(b.to_vec()));
    String::from_utf8_lossy(&o).into_owned()
}
/// Una cadena WinAnsi para escribir con una letra básica.
fn ansi(s: &str) -> String { texto_pdf(&s.chars().map(winansi).collect::<Vec<u8>>()) }

struct Pdf {
    objs: Vec<Option<Obj>>,
}
impl Pdf {
    fn nuevo(&mut self) -> u32 {
        self.objs.push(None);
        self.objs.len() as u32
    }
    fn pon(&mut self, k: u32, o: Obj) { self.objs[k as usize - 1] = Some(o); }
    fn mete(&mut self, o: Obj) -> u32 {
        let k = self.nuevo();
        self.pon(k, o);
        k
    }
    fn bytes(&self, raiz: u32, info: u32) -> Vec<u8> {
        let mut b = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut pos = Vec::new();
        for (i, o) in self.objs.iter().enumerate() {
            pos.push(b.len());
            b.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            escribe(&mut b, o.as_ref().unwrap_or(&Obj::Nulo));
            b.extend_from_slice(b"\nendobj\n");
        }
        let x = b.len();
        b.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", self.objs.len() + 1).as_bytes());
        for p in pos {
            b.extend_from_slice(format!("{p:010} 00000 n \n").as_bytes());
        }
        b.extend_from_slice(format!("trailer\n<</Size {} /Root {raiz} 0 R /Info {info} 0 R>>\nstartxref\n{x}\n%%EOF\n", self.objs.len() + 1).as_bytes());
        b
    }
}

/// Qué letras se usan y cómo van.
struct Letreros<'a> {
    l: &'a Letras,
    /// Por letra: los glifos usados (con su carácter) y si todo cabe en WinAnsi.
    glifos: Vec<BTreeMap<u32, char>>,
    ansi: Vec<bool>,
    usada: Vec<bool>,
}
impl Letreros<'_> {
    fn apunta(&mut self, f: &Formato, t: &str) {
        for c in t.chars() {
            if let Some((i, g)) = self.l.glifo(f.familia, f.negrita, f.cursiva, c) {
                self.usada[i] = true;
                self.glifos[i].entry(g).or_insert(c);
                if winansi(c) == b'?' && c != '?' {
                    self.ansi[i] = false;
                }
            }
        }
    }
    fn estandar(&self, i: usize) -> bool { i < SIMBOLOS && self.ansi[i] }
    /// Los trozos de `t` por letra: (letra, texto ya codificado para el PDF).
    fn trozos(&self, f: &Formato, t: &str) -> Vec<(usize, String)> {
        let mut v: Vec<(usize, Vec<char>, Vec<u32>)> = Vec::new();
        for c in t.chars() {
            let Some((i, g)) = self.l.glifo(f.familia, f.negrita, f.cursiva, c) else { continue };
            match v.last_mut() {
                Some((k, cs, gs)) if *k == i => {
                    cs.push(c);
                    gs.push(g);
                }
                _ => v.push((i, vec![c], vec![g])),
            }
        }
        v.into_iter()
            .map(|(i, cs, gs)| {
                let s = if self.estandar(i) {
                    texto_pdf(&cs.iter().map(|c| winansi(*c)).collect::<Vec<u8>>())
                } else {
                    let mut s = String::from("<");
                    for g in gs {
                        let _ = write!(s, "{g:04X}");
                    }
                    s + ">"
                };
                (i, s)
            })
            .collect()
    }
}

/// Lo que va en cada hoja.
struct Hoja {
    c: String,
    anotaciones: Vec<u32>,
}

struct Exporta<'a> {
    p: Pdf,
    d: &'a Documento,
    q: &'a Maqueta,
    le: Letreros<'a>,
    alto: f32,
    paginas: Vec<u32>,
    imagenes: Vec<(*const Vec<u8>, u32)>,
    campos: Vec<u32>,
    radios: BTreeMap<String, (u32, Vec<u32>, String)>,
    nombres: Vec<String>,
    helv: u32,
    zadb: u32,
}

impl Exporta<'_> {
    fn escribe(&self, h: &mut Hoja, f: &Formato, t: &str, x: f32, y: f32) {
        let tam = tam_visto(f);
        let mut x = x;
        for (i, s) in self.le.trozos(f, t) {
            let _ = writeln!(h.c, "BT /F{i} {} Tf {} rg 1 0 0 1 {} {} Tm {s} Tj ET", n(tam), rgb(f.color), n(x), n(self.alto - y));
            // lo que avanza este trozo (para el siguiente)
            x += t.chars().filter(|c| self.le.l.glifo(f.familia, f.negrita, f.cursiva, *c).is_some_and(|(k, _)| k == i)).map(|c| self.le.l.ancho(f.familia, f.negrita, f.cursiva, c, tam)).sum::<f32>();
        }
    }
    fn caja(&self, h: &mut Hoja, x: f32, y: f32, w: f32, alto: f32, c: u32) {
        let _ = writeln!(h.c, "{} rg {} {} {} {} re f", rgb(c), n(x), n(self.alto - y - alto), n(w), n(alto));
    }
    fn imagen(&mut self, i: &Imagen) -> Option<u32> {
        let clave = Rc::as_ptr(&i.datos);
        if let Some((_, k)) = self.imagenes.iter().find(|(p, _)| *p == clave) {
            return Some(*k);
        }
        let obj = if i.es_jpeg() {
            let (w, h, comp) = sof(&i.datos)?;
            let espacio = match comp {
                1 => "DeviceGray",
                4 => "DeviceCMYK",
                _ => "DeviceRGB",
            };
            let mut v = vec![("Type", nombre("XObject")), ("Subtype", nombre("Image")), ("Width", Obj::Entero(w as i64)), ("Height", Obj::Entero(h as i64)), ("ColorSpace", nombre(espacio)), ("BitsPerComponent", Obj::Entero(8)), ("Filter", nombre("DCTDecode"))];
            if comp == 4 {
                v.push(("Decode", Obj::lista_num(&[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0])));
            }
            flujo(v, &i.datos, false)
        } else {
            if i.px.is_empty() {
                return None;
            }
            let mut rgb = Vec::with_capacity(i.px.len() * 3);
            for c in i.px.iter() {
                rgb.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]);
            }
            flujo(
                vec![("Type", nombre("XObject")), ("Subtype", nombre("Image")), ("Width", Obj::Entero(i.px_ancho as i64)), ("Height", Obj::Entero(i.px_alto as i64)), ("ColorSpace", nombre("DeviceRGB")), ("BitsPerComponent", Obj::Entero(8))],
                &rgb,
                true,
            )
        };
        let k = self.p.mete(obj);
        self.imagenes.push((clave, k));
        Some(k)
    }
    fn nombre_unico(&mut self, n: &str) -> String {
        let base: String = if n.trim().is_empty() { format!("Campo{}", self.nombres.len() + 1) } else { n.replace('.', "_") };
        let mut x = base.clone();
        let mut k = 2;
        while self.nombres.contains(&x) {
            x = format!("{base}_{k}");
            k += 1;
        }
        self.nombres.push(x.clone());
        x
    }
    fn apariencia(&mut self, w: f32, h: f32, contenido: &str) -> u32 {
        let recursos = dic(vec![("Font", dic(vec![("Helv", r(self.helv)), ("ZaDb", r(self.zadb))]))]);
        self.p.mete(flujo(vec![("Type", nombre("XObject")), ("Subtype", nombre("Form")), ("BBox", Obj::lista_num(&[0.0, 0.0, w as f64, h as f64])), ("Resources", recursos)], contenido.as_bytes(), false))
    }
    /// Un campo del formulario en su sitio: `x`, arriba y abajo en puntos de la hoja.
    fn campo(&mut self, h: &mut Hoja, pagina: u32, k: &Campo, f: &Formato, x: f32, arriba: f32) {
        let (w, alto) = (k.ancho, k.alto);
        let rect = Obj::lista_num(&[x as f64, (self.alto - arriba - alto) as f64, (x + w) as f64, (self.alto - arriba) as f64]);
        let fondo = "0.86 0.906 0.969 rg";
        let tam = f.tam.min(alto - 4.0).max(4.0);
        let base = vec![("Type", nombre("Annot")), ("Subtype", nombre("Widget")), ("Rect", rect), ("F", Obj::Entero(4)), ("P", r(pagina))];
        let mk = dic(vec![("BG", Obj::lista_num(&[0.86, 0.906, 0.969])), ("BC", Obj::lista_num(&[0.49, 0.61, 0.78]))]);
        match k.tipo {
            TipoCampo::Texto | TipoCampo::Lista => {
                let nombre_c = self.nombre_unico(&k.nombre);
                let ap = self.apariencia(w, alto, &format!("{fondo} 0 0 {} {} re f /Tx BMC q BT /Helv {} Tf 0 g 2 {} Td {} Tj ET Q EMC", n(w), n(alto), n(tam), n((alto - tam * 0.72) / 2.0), ansi(&k.valor)));
                let mut v = base;
                v.push(("T", cadena_pdf(&nombre_c)));
                v.push(("V", cadena_pdf(&k.valor)));
                v.push(("DA", Obj::Cadena(format!("/Helv {} Tf 0 g", n(tam)).into_bytes())));
                v.push(("MK", mk));
                v.push(("AP", dic(vec![("N", r(ap))])));
                if !k.ayuda.is_empty() {
                    v.push(("TU", cadena_pdf(&k.ayuda)));
                }
                if k.tipo == TipoCampo::Lista {
                    v.push(("FT", nombre("Ch")));
                    v.push(("Ff", Obj::Entero(131072)));
                    v.push(("Opt", Obj::Lista(k.opciones.iter().map(|o| cadena_pdf(o)).collect())));
                } else {
                    v.push(("FT", nombre("Tx")));
                }
                let c = self.p.mete(dic(v));
                self.campos.push(c);
                h.anotaciones.push(c);
            }
            TipoCampo::Casilla | TipoCampo::Opcion => {
                let radio = k.tipo == TipoCampo::Opcion;
                let valor: String = {
                    let v: String = k.opciones.first().map(|s| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()).unwrap_or_default();
                    if !radio { "Yes".into() } else if v.is_empty() { format!("Opcion{}", self.nombres.len() + self.radios.len() + 1) } else { v }
                };
                let marca = if radio { "l" } else { "4" };
                let tam_m = (w.min(alto) * 0.8).max(4.0);
                let si = self.apariencia(w, alto, &format!("{fondo} 0 0 {} {} re f 0.49 0.61 0.78 RG 0.8 w 0.4 0.4 {} {} re S q BT /ZaDb {} Tf 0 g {} {} Td ({marca}) Tj ET Q", n(w), n(alto), n(w - 0.8), n(alto - 0.8), n(tam_m), n((w - tam_m * 0.75) / 2.0), n((alto - tam_m * 0.7) / 2.0)));
                let no = self.apariencia(w, alto, &format!("{fondo} 0 0 {} {} re f 0.49 0.61 0.78 RG 0.8 w 0.4 0.4 {} {} re S", n(w), n(alto), n(w - 0.8), n(alto - 0.8)));
                let estado = if k.marcada { valor.as_str() } else { "Off" };
                let mut v = base;
                v.push(("AS", nombre(estado)));
                v.push(("MK", dic(vec![("BG", Obj::lista_num(&[0.86, 0.906, 0.969])), ("BC", Obj::lista_num(&[0.49, 0.61, 0.78])), ("CA", Obj::Cadena(marca.as_bytes().to_vec()))])));
                let mut aps = Dic::nuevo();
                aps.pon(valor.as_bytes(), r(si));
                aps.pon(b"Off", r(no));
                v.push(("AP", dic(vec![("N", Obj::Dic(aps))])));
                v.push(("DA", Obj::Cadena(b"/ZaDb 0 Tf 0 g".to_vec())));
                if radio {
                    let grupo = if k.nombre.trim().is_empty() { String::from("Opciones") } else { k.nombre.replace('.', "_") };
                    let padre = match self.radios.get(&grupo) {
                        Some(x) => x.0,
                        None => {
                            let p = self.p.nuevo();
                            let nom = self.nombre_unico(&grupo);
                            self.radios.insert(grupo.clone(), (p, Vec::new(), nom));
                            self.campos.push(p);
                            p
                        }
                    };
                    v.push(("Parent", r(padre)));
                    let c = self.p.mete(dic(v));
                    let g = self.radios.get_mut(&grupo).unwrap();
                    g.1.push(c);
                    if k.marcada {
                        g.2 = format!("{}\u{0}{valor}", g.2.split('\u{0}').next().unwrap_or(""));
                    }
                    h.anotaciones.push(c);
                } else {
                    let nombre_c = self.nombre_unico(&k.nombre);
                    v.push(("FT", nombre("Btn")));
                    v.push(("T", cadena_pdf(&nombre_c)));
                    v.push(("V", nombre(estado)));
                    let c = self.p.mete(dic(v));
                    self.campos.push(c);
                    h.anotaciones.push(c);
                }
            }
            TipoCampo::Firma => {
                let nombre_c = self.nombre_unico(&k.nombre);
                // la raya y el letrero se ven aunque el lector no sepa de firmas
                self.caja(h, x, arriba + alto - 0.75, w, 0.75, 0x404040);
                let etiqueta = if k.nombre.is_empty() { String::from("Firma") } else { format!("Firma: {}", k.nombre) };
                let _ = writeln!(h.c, "BT /FH 7 Tf 0.5 0.5 0.5 rg 1 0 0 1 {} {} Tm {} Tj ET", n(x + 2.0), n(self.alto - arriba - alto + 3.0), ansi(&etiqueta));
                let ap = self.apariencia(w, alto, "");
                let mut v = base;
                v.push(("FT", nombre("Sig")));
                v.push(("T", cadena_pdf(&nombre_c)));
                v.push(("AP", dic(vec![("N", r(ap))])));
                let c = self.p.mete(dic(v));
                self.campos.push(c);
                h.anotaciones.push(c);
            }
        }
    }
    fn enlace(&mut self, h: &mut Hoja, x0: f32, y0: f32, x1: f32, y1: f32, accion: Obj) {
        let rect = Obj::lista_num(&[x0 as f64, (self.alto - y1) as f64, x1 as f64, (self.alto - y0) as f64]);
        let (k, v) = match accion {
            Obj::Lista(_) => ("Dest", accion),
            a => ("A", a),
        };
        let a = self.p.mete(dic(vec![("Type", nombre("Annot")), ("Subtype", nombre("Link")), ("Rect", rect), ("Border", Obj::lista_num(&[0.0, 0.0, 0.0])), (k, v)]));
        h.anotaciones.push(a);
    }
    fn destino(&self, pagina: usize, y: f32) -> Obj { Obj::Lista(vec![r(self.paginas[pagina.min(self.paginas.len() - 1)]), nombre("XYZ"), Obj::Nulo, Obj::Real((self.alto - y + 6.0) as f64), Obj::Nulo]) }
    fn linea(&mut self, h: &mut Hoja, pagina: u32, l: &Linea) {
        let d = self.d;
        let Some(p) = d.parte(l.parte).get(l.p) else { return };
        let base = l.y + l.base;
        if let Some(k) = l.indice {
            let Some(t) = self.q.titulos.get(k) else { return };
            let mut f = d.fmt(p.vacio);
            f.negrita = t.nivel == 1;
            let num = format!("{}", l.numero);
            let wn: f32 = num.chars().map(|c| self.le.l.ancho(f.familia, f.negrita, f.cursiva, c, f.tam)).sum();
            let wt: f32 = t.texto.chars().map(|c| self.le.l.ancho(f.familia, f.negrita, f.cursiva, c, f.tam)).sum();
            self.escribe(h, &f, &t.texto, l.x, base);
            let xn = l.x + l.ancho - wn;
            self.escribe(h, &f, &num, xn, base);
            let mut x = l.x + wt + 4.0;
            while x < xn - 4.0 {
                self.caja(h, x, base - 1.0, 0.7, 0.7, 0x606060);
                x += 4.0;
            }
            let dest = self.destino(t.pagina, t.y);
            self.enlace(h, l.x, l.y, l.x + l.ancho, l.y + l.alto, dest);
            return;
        }
        if let Some((t, mx, f)) = &l.marca {
            let f = Formato { subrayado: false, tachado: false, fondo: SIN, ..d.fmt(*f) };
            self.escribe(h, &f, t, *mx, base);
        }
        // primero los fondos, después las letras y las rayas
        for i in l.ini..l.fin {
            let c = p.letras[i];
            let f = d.fmt(c.f);
            if f.fondo != SIN && c.c != LINEA {
                let (x0, x1) = (l.x + l.xs[i - l.ini], l.x + l.xs[i - l.ini + 1]);
                self.caja(h, x0, l.y, x1 - x0, l.alto, f.fondo);
            }
        }
        let justificada = p.alin == Alin::Just;
        let mut trozo = String::new();
        let mut ini = l.ini;
        let mut fmt_trozo = 0u16;
        let mut enlaces: Vec<(f32, f32, u16)> = Vec::new();
        let mut i = l.ini;
        while i <= l.fin {
            let c = p.letras.get(i).copied().filter(|_| i < l.fin);
            let corta = match c {
                None => true,
                Some(c) => c.f != fmt_trozo || objeto_de(c.c).is_some() || c.c == '\t' || c.c == LINEA || (justificada && c.c == ' '),
            };
            if corta && !trozo.is_empty() {
                let f = d.fmt(fmt_trozo);
                let x = l.x + l.xs[ini - l.ini];
                let b = match f.alto {
                    1 => base - f.tam * 0.33,
                    -1 => base + f.tam * 0.15,
                    _ => base,
                };
                self.escribe(h, &f, &trozo, x, b);
                trozo.clear();
            }
            let Some(c) = c else { break };
            let f = d.fmt(c.f);
            let (x0, x1) = (l.x + l.xs[i - l.ini], l.x + l.xs[i - l.ini + 1]);
            if f.subrayado || f.tachado {
                let g = (f.tam / 16.0).max(0.5);
                if f.subrayado {
                    self.caja(h, x0, base + f.tam * 0.12, x1 - x0, g, f.color);
                }
                if f.tachado {
                    self.caja(h, x0, base - f.tam * 0.27, x1 - x0, g, f.color);
                }
            }
            if f.enlace > 0 {
                match enlaces.last_mut() {
                    Some(e) if e.2 == f.enlace && (e.1 - x0).abs() < 0.5 => e.1 = x1,
                    _ => enlaces.push((x0, x1, f.enlace)),
                }
            }
            if let Some(o) = d.obj(c.c) {
                let o = o.clone();
                match &o {
                    Objeto::Imagen(img) => {
                        if let Some(k) = self.imagen(img) {
                            let _ = writeln!(h.c, "q {} 0 0 {} {} {} cm /Im{k} Do Q", n(img.ancho), n(img.alto), n(x0), n(self.alto - base));
                        }
                    }
                    Objeto::Campo(k) => self.campo(h, pagina, k, &f, x0, base - (k.alto - 3.0)),
                    Objeto::Pagina => self.escribe(h, &f, &format!("{}", l.numero), x0, base),
                    Objeto::Paginas => self.escribe(h, &f, &format!("{}", self.q.paginas), x0, base),
                    Objeto::Indice => {}
                }
                i += 1;
                ini = i;
                continue;
            }
            if trozo.is_empty() {
                ini = i;
                fmt_trozo = c.f;
            }
            if !(c.c == '\t' || c.c == LINEA || (justificada && c.c == ' ')) {
                trozo.push(c.c);
            } else {
                ini = i + 1;
            }
            i += 1;
        }
        for (x0, x1, k) in enlaces {
            if let Some(u) = d.enlaces.get(k as usize - 1) {
                let a = dic(vec![("S", nombre("URI")), ("URI", Obj::Cadena(u.as_bytes().to_vec()))]);
                self.enlace(h, x0, l.y, x1, l.y + l.alto, a);
            }
        }
    }
    /// Lo que se usa de cada letra, antes de escribir nada.
    fn repasa(&mut self) {
        let d = self.d;
        for l in &self.q.lineas {
            let Some(p) = d.parte(l.parte).get(l.p) else { continue };
            if let Some(k) = l.indice {
                if let Some(t) = self.q.titulos.get(k) {
                    let mut f = d.fmt(p.vacio);
                    f.negrita = t.nivel == 1;
                    self.le.apunta(&f, &t.texto);
                    self.le.apunta(&f, "0123456789");
                }
                continue;
            }
            if let Some((t, _, f)) = &l.marca {
                self.le.apunta(&d.fmt(*f), t);
            }
            for c in &p.letras[l.ini..l.fin] {
                let f = d.fmt(c.f);
                match d.obj(c.c) {
                    Some(Objeto::Pagina) | Some(Objeto::Paginas) => self.le.apunta(&f, "0123456789"),
                    Some(_) => {}
                    None if c.c == LINEA || c.c == '\t' => {}
                    None => {
                        let mut b = [0u8; 4];
                        self.le.apunta(&f, c.c.encode_utf8(&mut b));
                    }
                }
            }
        }
    }
    /// Las letras que se usan, como recursos.
    fn letras(&mut self) -> Dic {
        let mut fuentes = Dic::nuevo();
        fuentes.pon(b"FH", r(self.helv));
        for i in 0..self.le.usada.len() {
            if !self.le.usada[i] {
                continue;
            }
            let k = if self.le.estandar(i) {
                self.p.mete(dic(vec![("Type", nombre("Font")), ("Subtype", nombre("Type1")), ("BaseFont", nombre(ESTANDAR[i / 4][i % 4])), ("Encoding", nombre("WinAnsiEncoding"))]))
            } else {
                let Some(letra) = self.le.l.letra(i) else { continue };
                let u = letra.unidades;
                let nombre_l = format!("RuFlux{i}");
                let archivo = self.p.mete(flujo(vec![("Length1", Obj::Entero(letra.datos().len() as i64))], letra.datos(), true));
                let desc = self.p.mete(dic(vec![
                    ("Type", nombre("FontDescriptor")),
                    ("FontName", nombre(&nombre_l)),
                    ("Flags", Obj::Entero(32)),
                    ("FontBBox", Obj::lista_num(&[-600.0, -300.0, 1600.0, 1100.0])),
                    ("ItalicAngle", Obj::Entero(if i % 4 >= 2 { -12 } else { 0 })),
                    ("Ascent", Obj::Entero((letra.sube * 1000.0 / u) as i64)),
                    ("Descent", Obj::Entero((letra.baja * 1000.0 / u) as i64)),
                    ("CapHeight", Obj::Entero((letra.sube * 1000.0 / u) as i64)),
                    ("StemV", Obj::Entero(80)),
                    ("FontFile2", r(archivo)),
                ]));
                let mut anchos = Vec::new();
                for g in self.le.glifos[i].keys() {
                    anchos.push(Obj::Entero(*g as i64));
                    anchos.push(Obj::Lista(vec![Obj::Entero((letra.avance(*g) * 1000.0 / u) as i64)]));
                }
                let cid = self.p.mete(dic(vec![
                    ("Type", nombre("Font")),
                    ("Subtype", nombre("CIDFontType2")),
                    ("BaseFont", nombre(&nombre_l)),
                    ("CIDSystemInfo", dic(vec![("Registry", Obj::Cadena(b"Adobe".to_vec())), ("Ordering", Obj::Cadena(b"Identity".to_vec())), ("Supplement", Obj::Entero(0))])),
                    ("FontDescriptor", r(desc)),
                    ("W", Obj::Lista(anchos)),
                    ("CIDToGIDMap", nombre("Identity")),
                ]));
                let mut cmap = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
                let pares: Vec<(&u32, &char)> = self.le.glifos[i].iter().collect();
                for bloque in pares.chunks(100) {
                    let _ = writeln!(cmap, "{} beginbfchar", bloque.len());
                    for (g, c) in bloque {
                        let mut u = [0u16; 2];
                        let hexes: String = c.encode_utf16(&mut u).iter().map(|x| format!("{x:04X}")).collect();
                        let _ = writeln!(cmap, "<{g:04X}> <{hexes}>");
                    }
                    cmap += "endbfchar\n";
                }
                cmap += "endcmap\nCMapName currentdict /CIDResource defineresource pop\nend\nend\n";
                let tu = self.p.mete(flujo(vec![], cmap.as_bytes(), true));
                self.p.mete(dic(vec![("Type", nombre("Font")), ("Subtype", nombre("Type0")), ("BaseFont", nombre(&nombre_l)), ("Encoding", nombre("Identity-H")), ("DescendantFonts", Obj::Lista(vec![r(cid)])), ("ToUnicode", r(tu))]))
            };
            fuentes.pon(format!("F{i}").as_bytes(), r(k));
        }
        fuentes
    }
    /// Los marcadores: los títulos, cada uno dentro del anterior de nivel más alto.
    fn marcadores(&mut self) -> Option<u32> {
        let t = &self.q.titulos;
        if t.is_empty() {
            return None;
        }
        let raiz = self.p.nuevo();
        let ids: Vec<u32> = t.iter().map(|_| self.p.nuevo()).collect();
        let mut padre: Vec<Option<usize>> = vec![None; t.len()];
        let mut pila: Vec<usize> = Vec::new();
        for (k, x) in t.iter().enumerate() {
            while pila.last().is_some_and(|&j| t[j].nivel >= x.nivel) {
                pila.pop();
            }
            padre[k] = pila.last().copied();
            pila.push(k);
        }
        let hijos = |p: Option<usize>| -> Vec<usize> { (0..t.len()).filter(|k| padre[*k] == p).collect() };
        let descendientes = |k: usize| -> usize {
            let mut n = 0;
            for j in k + 1..t.len() {
                let mut a = padre[j];
                let mut dentro = false;
                while let Some(x) = a {
                    if x == k {
                        dentro = true;
                        break;
                    }
                    a = padre[x];
                }
                if dentro {
                    n += 1;
                }
            }
            n
        };
        for (k, x) in t.iter().enumerate() {
            let hermanos = hijos(padre[k]);
            let pos = hermanos.iter().position(|j| *j == k).unwrap_or(0);
            let mut v = vec![("Title", cadena_pdf(&x.texto)), ("Parent", r(padre[k].map_or(raiz, |p| ids[p]))), ("Dest", self.destino(x.pagina, x.y))];
            if pos > 0 {
                v.push(("Prev", r(ids[hermanos[pos - 1]])));
            }
            if pos + 1 < hermanos.len() {
                v.push(("Next", r(ids[hermanos[pos + 1]])));
            }
            let h = hijos(Some(k));
            if let (Some(a), Some(b)) = (h.first(), h.last()) {
                v.push(("First", r(ids[*a])));
                v.push(("Last", r(ids[*b])));
                v.push(("Count", Obj::Entero(descendientes(k) as i64)));
            }
            self.p.pon(ids[k], dic(v));
        }
        let arriba = hijos(None);
        self.p.pon(raiz, dic(vec![("Type", nombre("Outlines")), ("First", r(ids[arriba[0]])), ("Last", r(ids[*arriba.last().unwrap()])), ("Count", Obj::Entero(t.len() as i64))]));
        Some(raiz)
    }
}

/// Ancho, alto y componentes de un JPEG.
fn sof(d: &[u8]) -> Option<(u32, u32, u8)> {
    let mut i = 2;
    while i + 9 < d.len() {
        if d[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = d[i + 1];
        if matches!(m, 0xC0..=0xCF) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
            let h = (d[i + 5] as u32) << 8 | d[i + 6] as u32;
            let w = (d[i + 7] as u32) << 8 | d[i + 8] as u32;
            return Some((w, h, d[i + 9]));
        }
        if m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) || m == 0xFF {
            i += 2 - (m == 0xFF) as usize;
            continue;
        }
        let largo = (*d.get(i + 2)? as usize) << 8 | *d.get(i + 3)? as usize;
        i += 2 + largo;
    }
    None
}

/// El PDF del documento, con las páginas ya hechas.
pub fn exporta(l: &Letras, d: &Documento, q: &Maqueta) -> Vec<u8> {
    let nl = 13;
    let mut x = Exporta {
        p: Pdf { objs: Vec::new() },
        d,
        q,
        le: Letreros { l, glifos: vec![BTreeMap::new(); nl], ansi: vec![true; nl], usada: vec![false; nl] },
        alto: d.hoja.alto,
        paginas: Vec::new(),
        imagenes: Vec::new(),
        campos: Vec::new(),
        radios: BTreeMap::new(),
        nombres: Vec::new(),
        helv: 0,
        zadb: 0,
    };
    let catalogo = x.p.nuevo();
    let arbol = x.p.nuevo();
    let info = x.p.mete(dic(vec![("Title", cadena_pdf(&d.titulo)), ("Author", cadena_pdf(&d.autor)), ("Producer", Obj::Cadena(b"Ru Flux Escritor".to_vec())), ("Creator", Obj::Cadena(b"Ru Flux Escritor".to_vec()))]));
    x.helv = x.p.mete(dic(vec![("Type", nombre("Font")), ("Subtype", nombre("Type1")), ("BaseFont", nombre("Helvetica")), ("Encoding", nombre("WinAnsiEncoding"))]));
    x.zadb = x.p.mete(dic(vec![("Type", nombre("Font")), ("Subtype", nombre("Type1")), ("BaseFont", nombre("ZapfDingbats"))]));
    let paginas = q.paginas.max(1);
    x.paginas = (0..paginas).map(|_| x.p.nuevo()).collect();
    x.repasa();
    let fuentes = x.letras();
    let mut hojas: Vec<Hoja> = Vec::new();
    for pag in 0..paginas {
        let mut h = Hoja { c: String::new(), anotaciones: Vec::new() };
        for ra in q.rayas.iter().filter(|r| r.pagina == pag) {
            let _ = writeln!(h.c, "{} RG {} w {} {} m {} {} l S", rgb(ra.color), n(ra.grosor), n(ra.a[0]), n(x.alto - ra.a[1]), n(ra.b[0]), n(x.alto - ra.b[1]));
        }
        let lineas: Vec<&Linea> = q.lineas.iter().filter(|l| l.pagina == pag).collect();
        let pr = x.paginas[pag];
        for l in lineas {
            x.linea(&mut h, pr, l);
        }
        hojas.push(h);
    }
    let mut ims = Dic::nuevo();
    for (_, k) in &x.imagenes {
        ims.pon(format!("Im{k}").as_bytes(), r(*k));
    }
    let recursos = x.p.mete(dic(vec![("Font", Obj::Dic(fuentes)), ("XObject", Obj::Dic(ims)), ("ProcSet", Obj::Lista(vec![nombre("PDF"), nombre("Text"), nombre("ImageB"), nombre("ImageC")]))]));
    for (pag, h) in hojas.into_iter().enumerate() {
        let c = x.p.mete(flujo(vec![], h.c.as_bytes(), true));
        let mut v = vec![("Type", nombre("Page")), ("Parent", r(arbol)), ("MediaBox", Obj::lista_num(&[0.0, 0.0, d.hoja.ancho as f64, d.hoja.alto as f64])), ("Resources", r(recursos)), ("Contents", r(c))];
        if !h.anotaciones.is_empty() {
            v.push(("Annots", Obj::Lista(h.anotaciones.iter().map(|a| r(*a)).collect())));
        }
        let k = x.paginas[pag];
        x.p.pon(k, dic(v));
    }
    // los grupos de opciones
    let radios: Vec<(u32, Vec<u32>, String)> = x.radios.values().cloned().collect();
    for (p, hijos, nombre_v) in radios {
        let mut partes = nombre_v.split('\u{0}');
        let nom = partes.next().unwrap_or("Opciones");
        let valor = partes.next().unwrap_or("Off");
        x.p.pon(p, dic(vec![("FT", nombre("Btn")), ("Ff", Obj::Entero(49152)), ("T", cadena_pdf(nom)), ("V", nombre(valor)), ("Kids", Obj::Lista(hijos.iter().map(|k| r(*k)).collect()))]));
    }
    let lista_paginas = Obj::Lista(x.paginas.iter().map(|k| r(*k)).collect());
    x.p.pon(arbol, dic(vec![("Type", nombre("Pages")), ("Kids", lista_paginas), ("Count", Obj::Entero(paginas as i64))]));
    let marcadores = x.marcadores();
    let mut cat = vec![("Type", nombre("Catalog")), ("Pages", r(arbol)), ("Lang", Obj::Cadena(b"es".to_vec()))];
    if let Some(m) = marcadores {
        cat.push(("Outlines", r(m)));
        cat.push(("PageMode", nombre("UseOutlines")));
    }
    if !x.campos.is_empty() {
        let (h, z) = (x.helv, x.zadb);
        cat.push((
            "AcroForm",
            dic(vec![
                ("Fields", Obj::Lista(x.campos.iter().map(|k| r(*k)).collect())),
                ("DA", Obj::Cadena(b"/Helv 0 Tf 0 g".to_vec())),
                ("DR", dic(vec![("Font", dic(vec![("Helv", r(h)), ("ZaDb", r(z))]))])),
            ]),
        ));
    }
    x.p.pon(catalogo, dic(cat));
    x.p.bytes(catalogo, info)
}
