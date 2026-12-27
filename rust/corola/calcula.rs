//! Los valores de estilo ya calculados, en texto: lo que da getComputedStyle.
use crate::base::*;
use crate::css::*;
use crate::doc::*;
use crate::dom::*;
use crate::props::*;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

fn num(v: f32) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
pub fn color_texto(c: Color) -> String {
    let (r, g, b) = (c >> 16 & 255, c >> 8 & 255, c & 255);
    if c >> 24 == 255 { format!("rgb({r}, {g}, {b})") } else { format!("rgba({r}, {g}, {b}, {})", num(((c >> 24) as f32 / 255.0 * 1000.0).redondo() / 1000.0)) }
}
/// Vuelve a escribir un valor troceado.
pub fn a_texto(t: &[Tok]) -> String {
    let mut s = String::new();
    for x in t {
        match x {
            Tok::Id(n) => s.push_str(n),
            Tok::Fun(n) => {
                s.push_str(n);
                s.push('(');
            }
            Tok::Num(v) => s.push_str(&num(*v)),
            Tok::Pct(v) => {
                s.push_str(&num(*v));
                s.push('%');
            }
            Tok::Dim(v, u) => {
                s.push_str(&num(*v));
                s.push_str(&format!("{u:?}").to_ascii_lowercase());
            }
            Tok::Hash(h) => {
                s.push('#');
                s.push_str(h);
            }
            Tok::Txt(x) => {
                s.push('"');
                s.push_str(x);
                s.push('"');
            }
            Tok::Url(u) => s.push_str(&format!("url(\"{u}\")")),
            Tok::Coma => s.push_str(", "),
            Tok::Barra => s.push('/'),
            Tok::Esp => s.push(' '),
            Tok::Abre => s.push('('),
            Tok::Cierra => s.push(')'),
            Tok::Otro(c) => s.push(*c),
        }
    }
    s
}
/// Las palabras que puede valer una propiedad: se prueba cuál da lo mismo que hay.
fn palabras(p: P) -> &'static [&'static str] {
    match p {
        P::DisplayR => &["block", "none", "inline", "flex", "inline-block", "grid", "inline-flex", "inline-grid", "list-item", "table", "inline-table", "table-row", "table-cell", "table-row-group", "table-header-group", "table-footer-group", "table-caption", "contents"],
        P::PosicionR => &["static", "relative", "absolute", "fixed", "sticky"],
        P::Visibilidad => &["visible", "hidden", "collapse"],
        P::AlineaT => &["start", "left", "center", "right", "end", "justify"],
        P::DesbordaX | P::DesbordaY => &["visible", "hidden", "auto", "scroll", "clip"],
        P::BlancosT => &["normal", "nowrap", "pre", "pre-wrap", "pre-line", "break-spaces"],
        P::CasoT => &["none", "uppercase", "lowercase", "capitalize"],
        P::CursorR => &["auto", "default", "pointer", "text", "move", "grab", "grabbing", "crosshair", "not-allowed", "wait", "none", "ew-resize", "ns-resize", "nwse-resize", "nesw-resize", "col-resize", "row-resize", "help", "zoom-in", "zoom-out", "progress", "copy"],
        P::FlotaR => &["none", "left", "right"],
        P::LimpiaR => &["none", "left", "right", "both"],
        P::CajaDe => &["content-box", "border-box"],
        P::DirFlex => &["row", "column", "row-reverse", "column-reverse"],
        P::EnvuelveR => &["nowrap", "wrap", "wrap-reverse"],
        P::ReparteX | P::ReparteY | P::AlineaHijos | P::AlineaYo | P::JustoHijos | P::JustoYo => &["normal", "auto", "flex-start", "flex-end", "center", "space-between", "space-around", "space-evenly", "stretch", "baseline", "start", "end"],
        P::TocaR => &["auto", "none"],
        P::EstArriba | P::EstDerecha | P::EstAbajo | P::EstIzquierda | P::EstContorno => &["none", "solid", "dashed", "dotted", "double", "inset", "outset", "groove", "ridge", "hidden"],
        P::AjusteR => &["fill", "contain", "cover", "none", "scale-down"],
        P::RayadoR => &["none", "underline", "line-through", "overline"],
        P::Cursiva => &["normal", "italic"],
        P::TipoLista => &["disc", "none", "circle", "square", "decimal"],
        P::ParteP => &["normal", "break-all", "keep-all", "break-word"],
        P::ParteL => &["normal", "anywhere"],
        P::MezclaR => &["normal", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn", "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity"],
        P::Aisla => &["auto", "isolate"],
        P::EstiraR => &["none", "both", "horizontal", "vertical"],
        P::PuntosT => &["clip", "ellipsis"],
        P::AparienciaR => &["auto", "none"],
        P::MuevePagina => &["auto", "smooth"],
        P::Junta => &["separate", "collapse"],
        _ => &[],
    }
}
impl Documento {
    /// El valor calculado de una propiedad. `falso`: 0 el elemento, 1 ::before, 2 ::after.
    pub fn calculado(&mut self, i: Id, n: &str, falso: u32) -> String {
        self.al_dia();
        let i = match falso {
            1 => self.d[i].antes,
            2 => self.d[i].despues,
            _ => i,
        };
        if i == 0 || !self.d.en_documento(if falso != 0 { self.d[i].padre } else { i }) {
            return String::new();
        }
        // dentro de algo escondido no se guardan estilos: se calculan al vuelo
        let e = match self.d[i].estilo.clone() {
            Some(e) if self.d[i].est & (ESTILO | ESTILO_YO) == 0 => e,
            _ => self.estilo_suelto(i),
        };
        if n.starts_with("--") {
            return self.d.at.hay(n).and_then(|a| e.vars.get(&a)).map_or(String::new(), |t| a_texto(t));
        }
        let k = &self.d[i].caja;
        let ve = k.hay && e.display != Display::Nada && self.d[i].tipo == Tipo::Elem;
        match n {
            "width" if ve && e.display != Display::Linea => return format!("{}px", num(if e.con_borde { k.w } else { k.w - k.bor[1] - k.bor[3] - k.rel[1] - k.rel[3] })),
            "height" if ve && e.display != Display::Linea => return format!("{}px", num(if e.con_borde { k.h } else { k.h - k.bor[0] - k.bor[2] - k.rel[0] - k.rel[2] })),
            "padding" | "margin" | "border-width" | "border-radius" | "gap" | "overflow" | "border-color" | "border-style" | "inset" => {
                let l: &[&str] = match n {
                    "padding" => &["padding-top", "padding-right", "padding-bottom", "padding-left"],
                    "margin" => &["margin-top", "margin-right", "margin-bottom", "margin-left"],
                    "inset" => &["top", "right", "bottom", "left"],
                    "border-width" => &["border-top-width", "border-right-width", "border-bottom-width", "border-left-width"],
                    "border-color" => &["border-top-color", "border-right-color", "border-bottom-color", "border-left-color"],
                    "border-style" => &["border-top-style", "border-right-style", "border-bottom-style", "border-left-style"],
                    "border-radius" => &["border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius"],
                    "gap" => &["row-gap", "column-gap"],
                    _ => &["overflow-x", "overflow-y"],
                };
                let v: Vec<String> = l.iter().map(|x| self.calculado(i, x, 0)).collect();
                return match &v[..] {
                    v if v.iter().all(|x| *x == v[0]) => v[0].clone(),
                    [a, b, c, d] if a == c && b == d => format!("{a} {b}"),
                    v => v.join(" "),
                };
            }
            "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => {
                let l = if n == "border" { "border-top" } else { n };
                return ["width", "style", "color"].map(|x| self.calculado(i, &format!("{l}-{x}"), 0)).join(" ");
            }
            "background" => return self.calculado(i, "background-color", 0),
            "font" => return format!("{} {}px {}", e.peso.0, num(e.tam), self.calculado(i, "font-family", 0)),
            "font-family" => return e.familia.iter().map(|f| if f.contains(' ') { format!("\"{f}\"") } else { f.to_string() }).collect::<Vec<_>>().join(", "),
            "direction" => return "ltr".into(),
            "line-height" => return match e.alto_linea {
                Alto::Num(k) => format!("{}px", num(k * e.tam)),
                Alto::Px(v) => format!("{}px", num(v)),
                Alto::Normal => "normal".into(),
            },
            "z-index" => return e.z.map_or("auto".into(), num),
            "transform" => {
                if e.transforma.0.is_empty() {
                    return "none".into();
                }
                return format!("matrix({})", e.transforma.matriz(k.w, k.h).0.map(num).join(", "));
            }
            _ => {}
        }
        let Some(p) = P::de(n) else { return String::new() };
        for w in palabras(p) {
            let mut x = Estilo::default();
            x.pon(p, &[Tok::Id((*w).into())], &self.c.cx(e.tam, e.tam * 1.2, e.color));
            if x.igual(p, &e) {
                return (*w).into();
            }
        }
        let l = |v: &L| match v {
            L::Px(v) => format!("{}px", num(*v)),
            L::Pct(v) => format!("{}%", num(*v * 100.0)),
            L::Nada => "none".into(),
            _ => "auto".into(),
        };
        let b = e.bordes();
        let px = |v: f32| format!("{}px", num(v));
        let seg = |v: &[f32]| v.iter().map(|x| format!("{}s", num(*x))).collect::<Vec<_>>().join(", ");
        match p {
            P::Color => color_texto(e.color),
            P::FondoColor => color_texto(e.fondo),
            P::ColArriba => color_texto(e.col(e.col_arriba)),
            P::ColDerecha => color_texto(e.col(e.col_derecha)),
            P::ColAbajo => color_texto(e.col(e.col_abajo)),
            P::ColIzquierda => color_texto(e.col(e.col_izquierda)),
            P::ColContorno => color_texto(e.col(e.col_contorno)),
            P::TamLetra => px(e.tam),
            P::PesoLetra => format!("{}", e.peso.0),
            P::Opacidad => num(e.opacidad),
            P::BorArriba => px(b[0]),
            P::BorDerecha => px(b[1]),
            P::BorAbajo => px(b[2]),
            P::BorIzquierda => px(b[3]),
            P::MarArriba => if ve { px(k.mar[0]) } else { l(&e.mar_arriba) },
            P::MarDerecha => if ve { px(k.mar[1]) } else { l(&e.mar_derecha) },
            P::MarAbajo => if ve { px(k.mar[2]) } else { l(&e.mar_abajo) },
            P::MarIzquierda => if ve { px(k.mar[3]) } else { l(&e.mar_izquierda) },
            P::RelArriba => if ve { px(k.rel[0]) } else { l(&e.rel_arriba) },
            P::RelDerecha => if ve { px(k.rel[1]) } else { l(&e.rel_derecha) },
            P::RelAbajo => if ve { px(k.rel[2]) } else { l(&e.rel_abajo) },
            P::RelIzquierda => if ve { px(k.rel[3]) } else { l(&e.rel_izquierda) },
            P::Arriba => l(&e.arriba),
            P::Derecha => l(&e.derecha),
            P::Abajo => l(&e.abajo),
            P::Izquierda => l(&e.izquierda),
            P::Ancho => l(&e.ancho),
            P::Alto_ => l(&e.alto),
            P::MinAncho => l(&e.min_ancho),
            P::MinAlto => l(&e.min_alto),
            P::MaxAncho => l(&e.max_ancho),
            P::MaxAlto => l(&e.max_alto),
            P::Rad0 => l(&e.rad0),
            P::Rad1 => l(&e.rad1),
            P::Rad2 => l(&e.rad2),
            P::Rad3 => l(&e.rad3),
            P::HuecoX => l(&e.hueco_x),
            P::HuecoY => l(&e.hueco_y),
            P::SepLetra => if e.sep_letra == 0.0 { "normal".into() } else { px(e.sep_letra) },
            P::Crece => num(e.crece),
            P::Encoge => num(e.encoge),
            P::Orden => format!("{}", e.orden),
            P::TrDur => seg(&e.tr_dur),
            P::TrRet => seg(&e.tr_ret),
            P::AnDur => seg(&e.an_dur),
            P::AnRet => seg(&e.an_ret),
            P::AnNombre => if e.an_nombre.is_empty() { "none".into() } else { e.an_nombre.join(", ") },
            P::FondoImg | P::SombraC | P::FiltroR | P::Cristal | P::SombraT => "none".into(),
            _ => String::new(),
        }
    }
    fn estilo_suelto(&mut self, i: Id) -> alloc::rc::Rc<Estilo> {
        let p = self.d[i].padre;
        let pe = if p == 0 || self.d[p].tipo != Tipo::Elem {
            alloc::rc::Rc::default()
        } else if let Some(e) = &self.d[p].estilo && self.d[p].est & (ESTILO | ESTILO_YO) == 0 {
            e.clone()
        } else {
            self.estilo_suelto(p)
        };
        alloc::rc::Rc::new(self.c.calcula(&mut self.d, i, &pe, Falso::No).unwrap_or_default())
    }
}
