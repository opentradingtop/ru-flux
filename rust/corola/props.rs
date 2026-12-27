//! Las propiedades de CSS: la tabla con todas, los tipos de valor y cómo se despliegan las abreviadas (margin, background, flex...).
use crate::base::*;
use crate::css::*;
use crate::dom::Atomo;
use crate::pinta::{Filtro, Modo};
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Con qué se miden las unidades relativas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cx {
    pub em: f32,
    pub rem: f32,
    pub vw: f32,
    pub vh: f32,
    pub lh: f32,
    pub color: Color,
}
/// Largo ya calculado, salvo lo que dependa de la caja de fuera.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum L {
    #[default]
    Auto,
    Px(f32),
    Pct(f32),
    /// puntos + parte de la caja (calc)
    Mix(f32, f32),
    Calc(Rc<Cal>),
    MinC,
    MaxC,
    Fit,
    Nada,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cal {
    Lin(f32, f32),
    Mas(Rc<Cal>, Rc<Cal>),
    Por(Rc<Cal>, f32),
    Menor(Vec<Rc<Cal>>),
    Mayor(Vec<Rc<Cal>>),
}
impl Cal {
    fn da(&self, b: f32) -> f32 {
        match self {
            Cal::Lin(p, q) => p + q * b,
            Cal::Mas(x, y) => x.da(b) + y.da(b),
            Cal::Por(x, k) => x.da(b) * k,
            Cal::Menor(v) => v.iter().map(|x| x.da(b)).fold(f32::MAX, f32::min),
            Cal::Mayor(v) => v.iter().map(|x| x.da(b)).fold(f32::MIN, f32::max),
        }
    }
}
impl L {
    pub const CERO: L = L::Px(0.0);
    /// En puntos, si se puede saber (`b`: la medida de fuera).
    pub fn da(&self, b: Option<f32>) -> Option<f32> {
        match self {
            L::Px(v) => Some(*v),
            L::Pct(p) => Some(p * b?),
            L::Mix(v, p) => Some(v + p * b?),
            L::Calc(c) => Some(c.da(b?)),
            _ => None,
        }
    }
    pub fn o0(&self, b: Option<f32>) -> f32 { self.da(Some(b.unwrap_or(0.0))).unwrap_or(0.0) }
    pub fn es_auto(&self) -> bool { matches!(self, L::Auto) }
    pub fn con_pct(&self) -> bool { matches!(self, L::Pct(_) | L::Mix(..) | L::Calc(_)) }
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Alto {
    #[default]
    Normal,
    Num(f32),
    Px(f32),
}
/// currentcolor: se cambia por el color del elemento al usarlo.
pub const ACTUAL: Color = 1;

pub trait Valor: Sized + Clone {
    fn de(t: &[Tok], cx: &Cx) -> Option<Self>;
    fn mezcla(a: &Self, b: &Self, t: f32) -> Self { if t < 0.5 { a.clone() } else { b.clone() } }
}
fn uno(t: &[Tok]) -> Option<&Tok> { t.first() }
pub fn px(v: f32, u: Uni, cx: &Cx) -> Option<f32> {
    Some(match u {
        Uni::Px => v,
        Uni::Em => v * cx.em,
        Uni::Rem => v * cx.rem,
        Uni::Vw | Uni::Cqw => v * cx.vw / 100.0,
        Uni::Vh => v * cx.vh / 100.0,
        Uni::Vmin => v * cx.vw.min(cx.vh) / 100.0,
        Uni::Vmax => v * cx.vw.max(cx.vh) / 100.0,
        Uni::Ch => v * cx.em * 0.556,
        Uni::Ex => v * cx.em * 0.52,
        Uni::Lh => v * cx.lh,
        Uni::Pt => v * 4.0 / 3.0,
        Uni::Pc => v * 16.0,
        Uni::Cm => v * 37.795,
        Uni::Mm => v * 3.7795,
        Uni::In => v * 96.0,
        _ => return None,
    })
}
/// calc(): sumas, productos y min/max/clamp. Lo que sea un número sin unidad vuelve en `.1`.
struct Cuenta<'a> {
    t: &'a [Tok],
    i: usize,
    cx: &'a Cx,
}
type Dato = (Rc<Cal>, bool);
impl Cuenta<'_> {
    fn esp(&mut self) {
        while self.t.get(self.i) == Some(&Tok::Esp) {
            self.i += 1;
        }
    }
    fn suma(&mut self) -> Option<Dato> {
        let mut a = self.producto()?;
        loop {
            self.esp();
            let k = match self.t.get(self.i) {
                Some(Tok::Otro('+')) => 1.0,
                Some(Tok::Otro('-')) => -1.0,
                // "a -b": el signo iba pegado al número
                Some(Tok::Num(v) | Tok::Pct(v) | Tok::Dim(v, _)) if *v < 0.0 => {
                    let b = self.producto()?;
                    a = (mas(&a.0, &b.0, 1.0), a.1);
                    continue;
                }
                _ => break,
            };
            self.i += 1;
            let b = self.producto()?;
            a = (mas(&a.0, &b.0, k), a.1 && b.1);
        }
        Some(a)
    }
    fn producto(&mut self) -> Option<Dato> {
        let mut a = self.factor()?;
        loop {
            self.esp();
            let div = match self.t.get(self.i) {
                Some(Tok::Otro('*')) => false,
                Some(Tok::Barra) => true,
                _ => break,
            };
            self.i += 1;
            let b = self.factor()?;
            let n = |d: &Dato| if let (Cal::Lin(v, p), true) = (&*d.0, d.1) && *p == 0.0 { Some(*v) } else { None };
            a = if div {
                (por(&a.0, 1.0 / n(&b)?), a.1)
            } else if let Some(k) = n(&b) {
                (por(&a.0, k), a.1)
            } else {
                (por(&b.0, n(&a)?), b.1)
            };
        }
        Some(a)
    }
    fn factor(&mut self) -> Option<Dato> {
        self.esp();
        let t = self.t.get(self.i)?;
        self.i += 1;
        let l = |a, b| Rc::new(Cal::Lin(a, b));
        Some(match t {
            Tok::Num(v) => (l(*v, 0.0), true),
            Tok::Pct(v) => (l(0.0, v / 100.0), false),
            Tok::Dim(v, u) => (l(px(*v, *u, self.cx).or_else(|| angulo(*v, *u)).or(tiempo(*v, *u))?, 0.0), false),
            Tok::Otro('-') => {
                let a = self.factor()?;
                (por(&a.0, -1.0), a.1)
            }
            Tok::Otro('+') => self.factor()?,
            Tok::Id(n) if &**n == "pi" => (l(PI, 0.0), true),
            Tok::Id(n) if &**n == "infinity" => (l(1e9, 0.0), true),
            Tok::Abre => {
                let a = self.suma()?;
                self.cierra();
                a
            }
            Tok::Fun(f) => {
                let f = f.clone();
                let mut v = Vec::new();
                loop {
                    v.push(self.suma()?);
                    self.esp();
                    if self.t.get(self.i) == Some(&Tok::Coma) {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                self.cierra();
                let num = v.iter().all(|x| x.1);
                let c: Vec<Rc<Cal>> = v.iter().map(|x| x.0.clone()).collect();
                let k = |i: usize| c.get(i).map_or(0.0, |x| x.da(0.0));
                let r = match &*f {
                    "calc" | "-webkit-calc" => c.first()?.clone(),
                    "min" => junta(c, true),
                    "max" => junta(c, false),
                    "clamp" if c.len() == 3 => junta(alloc::vec![c[0].clone(), junta(alloc::vec![c[1].clone(), c[2].clone()], true)], false),
                    "sin" => l(seno(k(0)), 0.0),
                    "cos" => l(coseno(k(0)), 0.0),
                    "tan" => l(tangente(k(0)), 0.0),
                    "sqrt" => l(k(0).raiz(), 0.0),
                    "abs" => l(k(0).abs(), 0.0),
                    "pow" => l(potencia(k(0), k(1)), 0.0),
                    "round" => l((k(0) / k(1).max(1e-6)).redondo() * k(1), 0.0),
                    "mod" | "rem" => l(k(0) - (k(0) / k(1)).suelo() * k(1), 0.0),
                    _ => return None,
                };
                (r, num || matches!(&*f, "sin" | "cos" | "tan"))
            }
            _ => return None,
        })
    }
    fn cierra(&mut self) {
        self.esp();
        if self.t.get(self.i) == Some(&Tok::Cierra) {
            self.i += 1;
        }
    }
}
fn mas(a: &Rc<Cal>, b: &Rc<Cal>, k: f32) -> Rc<Cal> {
    match (&**a, &**b) {
        (Cal::Lin(p, q), Cal::Lin(r, s)) => Rc::new(Cal::Lin(p + k * r, q + k * s)),
        _ => Rc::new(Cal::Mas(a.clone(), por(b, k))),
    }
}
fn por(a: &Rc<Cal>, k: f32) -> Rc<Cal> {
    match &**a {
        Cal::Lin(p, q) => Rc::new(Cal::Lin(p * k, q * k)),
        _ => Rc::new(Cal::Por(a.clone(), k)),
    }
}
fn junta(v: Vec<Rc<Cal>>, menor: bool) -> Rc<Cal> {
    if v.iter().all(|x| matches!(&**x, Cal::Lin(_, q) if *q == 0.0)) {
        let it = v.iter().map(|x| x.da(0.0));
        return Rc::new(Cal::Lin(if menor { it.fold(f32::MAX, f32::min) } else { it.fold(f32::MIN, f32::max) }, 0.0));
    }
    Rc::new(if menor { Cal::Menor(v) } else { Cal::Mayor(v) })
}
fn cuenta(t: &[Tok], cx: &Cx) -> Option<Dato> { Cuenta { t, i: 0, cx }.factor() }
fn angulo(v: f32, u: Uni) -> Option<f32> {
    Some(match u {
        Uni::Deg => v * PI / 180.0,
        Uni::Rad => v,
        Uni::Turn => v * 2.0 * PI,
        Uni::Grad => v * PI / 200.0,
        _ => return None,
    })
}
fn tiempo(v: f32, u: Uni) -> Option<f32> {
    Some(match u {
        Uni::S => v,
        Uni::Ms => v / 1000.0,
        _ => return None,
    })
}
pub fn ang(t: &[Tok], cx: &Cx) -> Option<f32> {
    match uno(t)? {
        Tok::Dim(v, u) => angulo(*v, *u),
        Tok::Num(v) => Some(*v * if *v == 0.0 { 1.0 } else { PI / 180.0 }),
        Tok::Fun(_) => cuenta(t, cx).map(|x| x.0.da(0.0)),
        _ => None,
    }
}
impl Valor for L {
    fn de(t: &[Tok], cx: &Cx) -> Option<L> {
        Some(match uno(t)? {
            Tok::Num(v) => L::Px(*v),
            Tok::Dim(v, u) => L::Px(px(*v, *u, cx)?),
            Tok::Pct(v) => L::Pct(v / 100.0),
            Tok::Fun(f) if &**f == "fit-content" => L::Fit,
            Tok::Fun(_) => match &*cuenta(t, cx)?.0 {
                Cal::Lin(p, 0.0) => L::Px(*p),
                Cal::Lin(p, q) => if *p == 0.0 { L::Pct(*q) } else { L::Mix(*p, *q) },
                c => L::Calc(Rc::new(c.clone())),
            },
            Tok::Id(s) => match &**s {
                "auto" | "normal" | "content" | "from-font" => L::Auto,
                "none" => L::Nada,
                "min-content" | "-webkit-min-content" => L::MinC,
                "max-content" | "-webkit-max-content" => L::MaxC,
                "fit-content" | "-moz-fit-content" | "-webkit-fit-content" => L::Fit,
                "stretch" | "-webkit-fill-available" => L::Pct(1.0),
                "left" | "top" => L::Pct(0.0),
                "center" => L::Pct(0.5),
                "right" | "bottom" => L::Pct(1.0),
                "thin" => L::Px(1.0),
                "medium" => L::Px(3.0),
                "thick" => L::Px(5.0),
                _ => return None,
            },
            _ => return None,
        })
    }
    fn mezcla(a: &L, b: &L, t: f32) -> L {
        let l = |x: &L| match x {
            L::Px(v) => Some((*v, 0.0)),
            L::Pct(p) => Some((0.0, *p)),
            L::Mix(v, p) => Some((*v, *p)),
            _ => None,
        };
        match (l(a), l(b)) {
            (Some(x), Some(y)) => {
                let (p, q) = (x.0 + (y.0 - x.0) * t, x.1 + (y.1 - x.1) * t);
                if q == 0.0 { L::Px(p) } else if p == 0.0 { L::Pct(q) } else { L::Mix(p, q) }
            }
            _ => if t < 0.5 { a.clone() } else { b.clone() },
        }
    }
}
impl Valor for f32 {
    fn de(t: &[Tok], cx: &Cx) -> Option<f32> {
        match uno(t)? {
            Tok::Num(v) => Some(*v),
            Tok::Pct(v) => Some(v / 100.0),
            Tok::Dim(v, u) => px(*v, *u, cx).or_else(|| tiempo(*v, *u)),
            Tok::Fun(_) => cuenta(t, cx).map(|x| x.0.da(1.0)),
            Tok::Id(s) => match &**s {
                "infinite" => Some(f32::INFINITY),
                "normal" | "none" | "auto" => Some(0.0),
                "thin" => Some(1.0),
                "medium" => Some(3.0),
                "thick" => Some(5.0),
                _ => None,
            },
            _ => None,
        }
    }
    fn mezcla(a: &f32, b: &f32, t: f32) -> f32 { if a.is_finite() && b.is_finite() { a + (b - a) * t } else { *b } }
}
impl Valor for i32 {
    fn de(t: &[Tok], cx: &Cx) -> Option<i32> {
        match uno(t)? {
            Tok::Id(s) if &**s == "none" => Some(0),
            _ => f32::de(t, cx).map(|v| v.redondo() as i32),
        }
    }
    fn mezcla(a: &i32, b: &i32, t: f32) -> i32 { (*a as f32 + (*b - *a) as f32 * t).redondo() as i32 }
}
/// z-index y aspect-ratio: `auto` o un número.
impl Valor for Option<f32> {
    fn de(t: &[Tok], cx: &Cx) -> Option<Option<f32>> {
        let v = parte(t, Tok::Esp);
        let v: Vec<&[Tok]> = v.into_iter().filter(|x| !matches!(x[0], Tok::Id(_))).collect();
        let p = parte(t, Tok::Barra);
        if p.len() == 2 {
            let ult = parte(p[0], Tok::Esp);
            return Some(Some(f32::de(ult.last()?, cx)? / f32::de(p[1], cx)?.max(1e-6)));
        }
        Some(match v.first() {
            Some(x) => Some(f32::de(x, cx)?),
            None => None,
        })
    }
}
const NOMBRES: &[(&str, u32)] = &[
    ("aliceblue", 0xf0f8ff), ("antiquewhite", 0xfaebd7), ("aqua", 0x00ffff), ("aquamarine", 0x7fffd4), ("azure", 0xf0ffff), ("beige", 0xf5f5dc), ("bisque", 0xffe4c4), ("black", 0), ("blanchedalmond", 0xffebcd), ("blue", 0x0000ff), ("blueviolet", 0x8a2be2), ("brown", 0xa52a2a), ("burlywood", 0xdeb887), ("cadetblue", 0x5f9ea0), ("chartreuse", 0x7fff00), ("chocolate", 0xd2691e), ("coral", 0xff7f50), ("cornflowerblue", 0x6495ed), ("cornsilk", 0xfff8dc), ("crimson", 0xdc143c), ("cyan", 0x00ffff),
    ("darkblue", 0x00008b), ("darkcyan", 0x008b8b), ("darkgoldenrod", 0xb8860b), ("darkgray", 0xa9a9a9), ("darkgrey", 0xa9a9a9), ("darkgreen", 0x006400), ("darkkhaki", 0xbdb76b), ("darkmagenta", 0x8b008b), ("darkolivegreen", 0x556b2f), ("darkorange", 0xff8c00), ("darkorchid", 0x9932cc), ("darkred", 0x8b0000), ("darksalmon", 0xe9967a), ("darkseagreen", 0x8fbc8f), ("darkslateblue", 0x483d8b), ("darkslategray", 0x2f4f4f), ("darkturquoise", 0x00ced1), ("darkviolet", 0x9400d3), ("deeppink", 0xff1493), ("deepskyblue", 0x00bfff), ("dimgray", 0x696969), ("dimgrey", 0x696969), ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222), ("floralwhite", 0xfffaf0), ("forestgreen", 0x228b22), ("fuchsia", 0xff00ff), ("gainsboro", 0xdcdcdc), ("ghostwhite", 0xf8f8ff), ("gold", 0xffd700), ("goldenrod", 0xdaa520), ("gray", 0x808080), ("grey", 0x808080), ("green", 0x008000), ("greenyellow", 0xadff2f), ("honeydew", 0xf0fff0), ("hotpink", 0xff69b4), ("indianred", 0xcd5c5c), ("indigo", 0x4b0082), ("ivory", 0xfffff0), ("khaki", 0xf0e68c), ("lavender", 0xe6e6fa), ("lawngreen", 0x7cfc00), ("lemonchiffon", 0xfffacd), ("lightblue", 0xadd8e6), ("lightcoral", 0xf08080), ("lightcyan", 0xe0ffff), ("lightgray", 0xd3d3d3), ("lightgrey", 0xd3d3d3), ("lightgreen", 0x90ee90), ("lightpink", 0xffb6c1), ("lightsalmon", 0xffa07a), ("lightseagreen", 0x20b2aa), ("lightskyblue", 0x87cefa), ("lightslategray", 0x778899), ("lightsteelblue", 0xb0c4de), ("lightyellow", 0xffffe0), ("lime", 0x00ff00), ("limegreen", 0x32cd32), ("linen", 0xfaf0e6),
    ("magenta", 0xff00ff), ("maroon", 0x800000), ("mediumaquamarine", 0x66cdaa), ("mediumblue", 0x0000cd), ("mediumorchid", 0xba55d3), ("mediumpurple", 0x9370db), ("mediumseagreen", 0x3cb371), ("mediumslateblue", 0x7b68ee), ("mediumspringgreen", 0x00fa9a), ("mediumturquoise", 0x48d1cc), ("mediumvioletred", 0xc71585), ("midnightblue", 0x191970), ("mintcream", 0xf5fffa), ("mistyrose", 0xffe4e1), ("moccasin", 0xffe4b5), ("navajowhite", 0xffdead), ("navy", 0x000080), ("oldlace", 0xfdf5e6), ("olive", 0x808000), ("olivedrab", 0x6b8e23), ("orange", 0xffa500), ("orangered", 0xff4500), ("orchid", 0xda70d6),
    ("palegoldenrod", 0xeee8aa), ("palegreen", 0x98fb98), ("paleturquoise", 0xafeeee), ("palevioletred", 0xdb7093), ("papayawhip", 0xffefd5), ("peachpuff", 0xffdab9), ("peru", 0xcd853f), ("pink", 0xffc0cb), ("plum", 0xdda0dd), ("powderblue", 0xb0e0e6), ("purple", 0x800080), ("rebeccapurple", 0x663399), ("red", 0xff0000), ("rosybrown", 0xbc8f8f), ("royalblue", 0x4169e1), ("saddlebrown", 0x8b4513), ("salmon", 0xfa8072), ("sandybrown", 0xf4a460), ("seagreen", 0x2e8b57), ("seashell", 0xfff5ee), ("sienna", 0xa0522d), ("silver", 0xc0c0c0), ("skyblue", 0x87ceeb), ("slateblue", 0x6a5acd), ("slategray", 0x708090), ("slategrey", 0x708090), ("snow", 0xfffafa), ("springgreen", 0x00ff7f), ("steelblue", 0x4682b4),
    ("tan", 0xd2b48c), ("teal", 0x008080), ("thistle", 0xd8bfd8), ("tomato", 0xff6347), ("turquoise", 0x40e0d0), ("violet", 0xee82ee), ("wheat", 0xf5deb3), ("white", 0xffffff), ("whitesmoke", 0xf5f5f5), ("yellow", 0xffff00), ("yellowgreen", 0x9acd32),
    ("canvas", 0xffffff), ("canvastext", 0), ("buttonface", 0xefefef), ("buttontext", 0), ("field", 0xffffff), ("fieldtext", 0), ("highlight", 0x3478f6), ("highlighttext", 0xffffff), ("linktext", 0x0000ee), ("graytext", 0x808080),
];
pub fn hexa(h: &str) -> Option<Color> {
    let v = u32::from_str_radix(h, 16).ok()?;
    let d = |x: u32| x << 4 | x;
    Some(match h.len() {
        3 => 0xff00_0000 | d(v >> 8 & 15) << 16 | d(v >> 4 & 15) << 8 | d(v & 15),
        4 => d(v & 15) << 24 | d(v >> 12 & 15) << 16 | d(v >> 8 & 15) << 8 | d(v >> 4 & 15),
        6 => 0xff00_0000 | v,
        8 => v << 24 | v >> 8,
        _ => return None,
    })
}
pub fn color(t: &[Tok], cx: &Cx) -> Option<Color> {
    match uno(t)? {
        Tok::Hash(h) => hexa(h),
        Tok::Id(n) => {
            let n = n.to_ascii_lowercase();
            match &*n {
                "transparent" => Some(0),
                "currentcolor" => Some(ACTUAL),
                _ => NOMBRES.iter().find(|x| x.0 == n).map(|x| 0xff00_0000 | x.1),
            }
        }
        Tok::Fun(_) => {
            let (f, d) = funcion(t)?;
            if f == "color-mix" {
                let v = parte(d, Tok::Coma);
                let lee = |t: &[Tok]| -> Option<(Color, Option<f32>)> {
                    let (mut c, mut p) = (None, None);
                    for x in parte(t, Tok::Esp) {
                        match x[0] {
                            Tok::Pct(v) => p = Some(v / 100.0),
                            _ => c = Some(color(x, cx)?),
                        }
                    }
                    let c = c?;
                    Some((if c == ACTUAL { cx.color } else { c }, p))
                };
                let (a, b) = (lee(v.get(1)?)?, lee(v.get(2)?)?);
                let (pa, pb) = match (a.1, b.1) {
                    (Some(x), Some(y)) => (x, y),
                    (Some(x), None) => (x, 1.0 - x),
                    (None, Some(y)) => (1.0 - y, y),
                    _ => (0.5, 0.5),
                };
                let s = (pa + pb).max(1e-6);
                return Some(con_alfa(mezcla_color(a.0, b.0, pb / s), s.min(1.0)));
            }
            if f == "light-dark" {
                return color(parte(d, Tok::Coma).first()?, cx);
            }
            // rgb(from ...) no se usa; lo demás son números separados por comas, espacios o /
            let mut v: Vec<(f32, u8)> = Vec::new();
            let mut i = 0;
            while i < d.len() {
                match &d[i] {
                    Tok::Num(x) => v.push((*x, 0)),
                    Tok::Pct(x) => v.push((*x / 100.0, 1)),
                    Tok::Dim(x, u) => v.push((angulo(*x, *u)? * 180.0 / PI, 0)),
                    Tok::Id(_) => v.push((0.0, 0)),
                    Tok::Fun(_) => {
                        let mut n = 0;
                        let ini = i;
                        while i < d.len() {
                            match d[i] {
                                Tok::Fun(_) | Tok::Abre => n += 1,
                                Tok::Cierra => n -= 1,
                                _ => {}
                            }
                            if n == 0 {
                                break;
                            }
                            i += 1;
                        }
                        let c = cuenta(&d[ini..=i.min(d.len() - 1)], cx)?;
                        match &*c.0 {
                            Cal::Lin(a, 0.0) => v.push((*a, 0)),
                            c => v.push((c.da(1.0), 1)),
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            if v.len() < 3 {
                return None;
            }
            let a = v.get(3).map_or(1.0, |x| x.0);
            let n = |i: usize, k: f32| if v[i].1 == 1 { v[i].0 * k } else { v[i].0 };
            Some(match f {
                "rgb" | "rgba" => rgba(n(0, 255.0), n(1, 255.0), n(2, 255.0), a),
                "hsl" | "hsla" => hsl(v[0].0, if v[1].1 == 1 { v[1].0 } else { v[1].0 / 100.0 }, if v[2].1 == 1 { v[2].0 } else { v[2].0 / 100.0 }, a),
                "oklch" | "oklab" => {
                    let l = v[0].0;
                    let (x, y) = if f == "oklch" {
                        let (c, h) = (n(1, 0.4), v[2].0 * PI / 180.0);
                        (c * coseno(h), c * seno(h))
                    } else {
                        (n(1, 0.4), n(2, 0.4))
                    };
                    let c = |v: f32| v * v * v;
                    let (p, q, r) = (c(l + 0.396_337_78 * x + 0.215_803_76 * y), c(l - 0.105_561_346 * x - 0.063_854_17 * y), c(l - 0.089_484_18 * x - 1.291_485_5 * y));
                    let g = |v: f32| 255.0 * if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * potencia(v, 1.0 / 2.4) - 0.055 };
                    rgba(g(4.076_741_7 * p - 3.307_711_6 * q + 0.230_969_94 * r), g(-1.268_438 * p + 2.609_757_4 * q - 0.341_319_4 * r), g(-0.004_196_086_3 * p - 0.703_418_6 * q + 1.707_614_7 * r), a)
                }
                _ => return None,
            })
        }
        _ => None,
    }
}
impl Valor for Color {
    fn de(t: &[Tok], cx: &Cx) -> Option<Color> { color(t, cx) }
    fn mezcla(a: &Color, b: &Color, t: f32) -> Color { mezcla_color(*a, *b, t) }
}
impl Valor for Alto {
    fn de(t: &[Tok], cx: &Cx) -> Option<Alto> {
        Some(match uno(t)? {
            Tok::Id(_) => Alto::Normal,
            Tok::Num(v) => Alto::Num(*v),
            Tok::Pct(v) => Alto::Px(v / 100.0 * cx.em),
            Tok::Dim(v, u) => Alto::Px(px(*v, *u, cx)?),
            Tok::Fun(_) => {
                let c = cuenta(t, cx)?;
                if c.1 { Alto::Num(c.0.da(0.0)) } else { Alto::Px(c.0.da(cx.em)) }
            }
            _ => return None,
        })
    }
    fn mezcla(a: &Alto, b: &Alto, t: f32) -> Alto {
        match (a, b) {
            (Alto::Num(x), Alto::Num(y)) => Alto::Num(x + (y - x) * t),
            (Alto::Px(x), Alto::Px(y)) => Alto::Px(x + (y - x) * t),
            _ => if t < 0.5 { *a } else { *b },
        }
    }
}
impl<T: Valor + PartialEq> Valor for Rc<[T]> {
    fn de(t: &[Tok], cx: &Cx) -> Option<Self> {
        if let [Tok::Id(n)] = t && &**n == "none" && T::de(t, cx).is_none() {
            return Some(Rc::from([]));
        }
        parte(t, Tok::Coma).into_iter().map(|x| T::de(x, cx)).collect::<Option<Vec<T>>>().map(|v| v.into())
    }
    fn mezcla(a: &Self, b: &Self, t: f32) -> Self {
        if a.len() == b.len() && a != b {
            a.iter().zip(b.iter()).map(|(x, y)| T::mezcla(x, y, t)).collect()
        } else if t < 0.5 { a.clone() } else { b.clone() }
    }
}
impl Valor for Rc<str> {
    fn de(t: &[Tok], _: &Cx) -> Option<Self> {
        let mut s = String::new();
        for x in t {
            match x {
                Tok::Id(n) | Tok::Txt(n) => s.push_str(n),
                Tok::Esp => s.push(' '),
                Tok::Num(n) => s.push_str(&n.to_string()),
                _ => return None,
            }
        }
        Some(s.into())
    }
}
impl Valor for bool {
    fn de(t: &[Tok], _: &Cx) -> Option<bool> { if let Tok::Id(n) = uno(t)? { Some(matches!(&**n, "paused" | "italic" | "oblique" | "fixed" | "collapse" | "border-box" | "hidden" | "isolate" | "evenodd" | "all-small-caps" | "small-caps" | "smooth" | "break-word" | "anywhere" | "break-all")) } else { None } }
}

macro_rules! claves {
    ($($t:ident { $d:ident $(= $ds:literal)?, $($s:literal => $v:ident),* $(,)? })*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub enum $t { #[default] $d, $($v),* }
        impl Valor for $t {
            fn de(t: &[Tok], _: &Cx) -> Option<$t> {
                let Tok::Id(n) = uno(t)? else { return None };
                Some(match &*n.to_ascii_lowercase() { $($s => $t::$v,)* $($ds => $t::$d,)? _ => return None })
            }
        }
    )*};
}
claves! {
    Display { Linea = "inline", "none" => Nada, "block" => Bloque, "inline-block" => LineaBloque, "flex" => Flex, "inline-flex" => LineaFlex, "grid" => Grid, "inline-grid" => LineaGrid, "table" => Tabla, "inline-table" => LineaTabla, "table-row" => Fila, "table-cell" => Celda, "table-row-group" => Grupo, "table-header-group" => GrupoCab, "table-footer-group" => GrupoPie, "table-column" => Columna, "table-column-group" => GrupoCol, "table-caption" => Titulo, "contents" => Contenido, "list-item" => Lista, "flow-root" => Raiz, "-webkit-box" => Caja, "-webkit-flex" => FlexW, "-webkit-inline-flex" => LineaFlexW }
    Posicion { Normal = "static", "relative" => Relativa, "absolute" => Absoluta, "fixed" => Fija, "sticky" => Pegada, "-webkit-sticky" => PegadaW }
    Desborda { Visible = "visible", "hidden" => Oculto, "clip" => Corta, "auto" => Auto, "scroll" => Mueve, "overlay" => Encima }
    EstiloBorde { Nada = "none", "hidden" => Oculto, "solid" => Liso, "dashed" => Rayas, "dotted" => Puntos, "double" => Doble, "groove" => Surco, "ridge" => Relieve, "inset" => Hundido, "outset" => Saliente, "auto" => Auto, "wavy" => Onda }
    Alinea { Normal = "normal", "auto" => Auto, "stretch" => Estira, "start" => Ini, "flex-start" => FIni, "self-start" => SIni, "end" => Fin, "flex-end" => FFin, "self-end" => SFin, "center" => Centro, "baseline" => Base, "space-between" => Entre, "space-around" => Alrededor, "space-evenly" => Igual, "left" => Izq, "right" => Der }
    AlineaTexto { Ini = "start", "left" => Izq, "center" => Centro, "right" => Der, "end" => Fin, "justify" => Justo, "-webkit-center" => CentroW, "-webkit-right" => DerW, "match-parent" => Padre }
    Caso { Igual = "none", "uppercase" => Mayus, "lowercase" => Minus, "capitalize" => Inicial }
    Blancos { Normal = "normal", "nowrap" => Seguido, "pre" => Pre, "pre-wrap" => PreParte, "pre-line" => PreLinea, "break-spaces" => PreParteE }
    Direccion { Fila = "row", "row-reverse" => FilaR, "column" => Columna, "column-reverse" => ColumnaR }
    Envuelve { No = "nowrap", "wrap" => Si, "wrap-reverse" => Reves }
    FlujoGrid { Fila = "row", "column" => Columna, "dense" => Densa }
    Vertical { Base = "baseline", "middle" => Medio, "top" => Arriba, "bottom" => Abajo, "text-top" => TextoArriba, "text-bottom" => TextoAbajo, "sub" => Sub, "super" => Super }
    Cursor { Auto = "auto", "default" => Flecha, "pointer" => Mano, "text" => Texto, "move" => Mueve, "grab" => Agarra, "grabbing" => Agarrando, "crosshair" => Cruz, "not-allowed" => Prohibido, "wait" => Espera, "progress" => Progreso, "help" => Ayuda, "none" => Nada, "col-resize" => Ancho, "ew-resize" => AnchoE, "e-resize" => AnchoD, "w-resize" => AnchoI, "row-resize" => Alto, "ns-resize" => AltoN, "n-resize" => AltoA, "s-resize" => AltoB, "nwse-resize" => Esquina, "nesw-resize" => Esquina2, "se-resize" => EsquinaS, "zoom-in" => LupaMas, "zoom-out" => LupaMenos, "all-scroll" => Todo, "cell" => Celda, "copy" => Copia }
    Visible { Si = "visible", "hidden" => No, "collapse" => Plegada }
    Toca { Auto = "auto", "none" => No, "all" => Todo, "visiblePainted" => Pintado, "stroke" => Trazo, "fill" => Relleno }
    ListaTipo { Punto = "disc", "none" => Nada, "circle" => Circulo, "square" => Cuadro, "decimal" => Numero, "decimal-leading-zero" => Numero0, "lower-alpha" => Letra, "lower-latin" => LetraL, "upper-alpha" => LetraM, "upper-latin" => LetraML, "lower-roman" => Romano, "upper-roman" => RomanoM, "disclosure-closed" => Cerrado, "disclosure-open" => Abierto }
    Ajuste { Llena = "fill", "contain" => Cabe, "cover" => Cubre, "none" => Nada, "scale-down" => Menor }
    Flota { No = "none", "left" => Izq, "right" => Der, "inline-start" => Ini, "inline-end" => Fin }
    Limpia { No = "none", "left" => Izq, "right" => Der, "both" => Las2 }
    Caja { Borde = "border-box", "padding-box" => Relleno, "content-box" => Contenido, "text" => Texto }
    Sentido { Normal = "normal", "reverse" => Reves, "alternate" => Alterna, "alternate-reverse" => AlternaR }
    Rellena { No = "none", "forwards" => Fin, "backwards" => Ini, "both" => Las2 }
    Ancla { Ini = "start", "middle" => Medio, "end" => Fin }
    PuntaL { Corta = "butt", "round" => Redonda, "square" => Cuadrada }
    JuntaL { Pico = "miter", "round" => Redonda, "bevel" => Bisel }
    Apariencia { Auto = "auto", "none" => Nada, "textfield" => Campo, "button" => Boton, "menulist" => Lista }
    Estira { No = "none", "both" => Las2, "vertical" => Alto, "horizontal" => Ancho }
    BaseSvg { Auto = "auto", "middle" => Medio, "central" => Central, "hanging" => Colgada, "text-before-edge" => Arriba, "alphabetic" => Alfabetica, "text-after-edge" => Abajo, "ideographic" => Ideo }
    Parte { Normal = "normal", "break-all" => Todo, "keep-all" => Junta, "break-word" => Palabra }
}
impl Display {
    /// Los nombres antiguos y los de siempre son lo mismo.
    pub fn de_verdad(self) -> Display {
        match self {
            Display::FlexW => Display::Flex,
            Display::LineaFlexW => Display::LineaFlex,
            Display::Caja => Display::Raiz,
            d => d,
        }
    }
    pub fn en_linea(self) -> bool { matches!(self, Display::Linea | Display::LineaBloque | Display::LineaFlex | Display::LineaGrid | Display::LineaTabla) }
    pub fn bloque(self) -> Display {
        match self {
            Display::Linea | Display::LineaBloque => Display::Bloque,
            Display::LineaFlex => Display::Flex,
            Display::LineaGrid => Display::Grid,
            Display::LineaTabla => Display::Tabla,
            d => d,
        }
    }
}
/// Subrayado, tachado y raya por encima, a la vez.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rayado(pub u8);
impl Valor for Rayado {
    fn de(t: &[Tok], _: &Cx) -> Option<Rayado> {
        let mut r = 0;
        for x in t {
            if let Tok::Id(n) = x {
                r |= match &**n {
                    "underline" => 1,
                    "line-through" => 2,
                    "overline" => 4,
                    _ => 0,
                };
            }
        }
        Some(Rayado(r))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Mezcla(pub Modo);
impl Valor for Mezcla {
    fn de(t: &[Tok], _: &Cx) -> Option<Mezcla> { if let Tok::Id(n) = uno(t)? { Some(Mezcla(Modo::de(n))) } else { None } }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Img {
    #[default]
    Nada,
    Url(Rc<str>),
    Grad(Rc<GradCss>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum FormaCss {
    /// Ángulo como en CSS (0 hacia arriba) o hacia una esquina (x, y en -1, 0, 1).
    Angulo(f32),
    Esquina(f32, f32),
    /// Círculo o elipse, tamaño (0 lado cercano, 1 esquina cercana, 2 lado lejano, 3 esquina lejana), medidas y centro.
    Radial(bool, u8, Option<(L, L)>, L, L),
    Conico(f32, L, L),
}
#[derive(Clone, Debug, PartialEq)]
pub struct GradCss {
    pub f: FormaCss,
    pub p: Vec<(Color, L)>,
    pub repite: bool,
}
fn posicion(t: &[Tok], cx: &Cx) -> Option<(L, L)> {
    let v = parte(t, Tok::Esp);
    let id = |x: &[Tok]| if let [Tok::Id(n)] = x { Some(n.clone()) } else { None };
    let vert = |x: &[Tok]| id(x).is_some_and(|n| matches!(&*n, "top" | "bottom"));
    let hor = |x: &[Tok]| id(x).is_some_and(|n| matches!(&*n, "left" | "right"));
    match v.len() {
        0 => None,
        1 if vert(v[0]) => Some((L::Pct(0.5), L::de(v[0], cx)?)),
        1 => Some((L::de(v[0], cx)?, L::Pct(0.5))),
        2 if vert(v[0]) || hor(v[1]) => Some((L::de(v[1], cx)?, L::de(v[0], cx)?)),
        2 => Some((L::de(v[0], cx)?, L::de(v[1], cx)?)),
        _ => {
            // right 10px bottom 20px
            let (mut x, mut y) = (L::Pct(0.5), L::Pct(0.5));
            let mut i = 0;
            while i < v.len() {
                let n = id(v[i]);
                let d = v.get(i + 1).filter(|q| id(q).is_none()).and_then(|q| L::de(q, cx));
                let val = |d: &Option<L>, fin: bool| match (d, fin) {
                    (Some(L::Px(p)), true) => L::Mix(-p, 1.0),
                    (Some(L::Pct(p)), true) => L::Pct(1.0 - p),
                    (Some(l), _) => l.clone(),
                    (None, f) => L::Pct(f as u8 as f32),
                };
                match n.as_deref() {
                    Some("left") => x = val(&d, false),
                    Some("right") => x = val(&d, true),
                    Some("top") => y = val(&d, false),
                    Some("bottom") => y = val(&d, true),
                    _ => {}
                }
                i += if d.is_some() { 2 } else { 1 };
            }
            Some((x, y))
        }
    }
}
impl Valor for Img {
    fn de(t: &[Tok], cx: &Cx) -> Option<Img> {
        match uno(t)? {
            Tok::Url(u) => return Some(Img::Url(u.clone())),
            Tok::Id(n) if &**n == "none" => return Some(Img::Nada),
            _ => {}
        }
        let (f, d) = funcion(t)?;
        if f == "image-set" || f == "-webkit-image-set" {
            return Img::de(&d[..1], cx);
        }
        let repite = f.contains("repeating");
        let v = parte(d, Tok::Coma);
        let mut i = 0;
        let prim = *v.first()?;
        let es_color = |t: &[Tok]| color(parte(t, Tok::Esp).first().unwrap_or(&t), cx).is_some();
        let forma = if f.ends_with("linear-gradient") {
            let viejo = f.starts_with("-webkit");
            if let Some(a) = ang(prim, cx).filter(|_| matches!(prim[0], Tok::Dim(..) | Tok::Num(_) | Tok::Fun(_)) && !es_color(prim)) {
                i = 1;
                FormaCss::Angulo(if viejo { PI / 2.0 - a } else { a })
            } else if !es_color(prim) {
                i = 1;
                let (mut x, mut y) = (0.0, 0.0);
                for q in prim {
                    if let Tok::Id(n) = q {
                        match &**n {
                            "left" => x = -1.0,
                            "right" => x = 1.0,
                            "top" => y = -1.0,
                            "bottom" => y = 1.0,
                            _ => {}
                        }
                    }
                }
                if viejo { FormaCss::Esquina(-x, -y) } else { FormaCss::Esquina(x, y) }
            } else {
                FormaCss::Angulo(PI)
            }
        } else {
            let conico = f.ends_with("conic-gradient");
            if !conico && !f.ends_with("radial-gradient") {
                return None;
            }
            let (mut cir, mut tam, mut med, mut cen, mut a0) = (false, 3u8, None, (L::Pct(0.5), L::Pct(0.5)), 0.0);
            if !es_color(prim) {
                i = 1;
                let w = parte(prim, Tok::Esp);
                let at = w.iter().position(|x| matches!(x, [Tok::Id(n)] if &**n == "at"));
                if let Some(p) = at {
                    let mut q: Vec<Tok> = Vec::new();
                    for x in &w[p + 1..] {
                        q.extend_from_slice(x);
                        q.push(Tok::Esp);
                    }
                    cen = posicion(recorta(&q), cx)?;
                }
                let mut m: Vec<L> = Vec::new();
                let mut k = 0;
                let w = &w[..at.unwrap_or(w.len())];
                while k < w.len() {
                    match &w[k][0] {
                        Tok::Id(n) => match &**n {
                            "circle" => cir = true,
                            "ellipse" => {}
                            "closest-side" => tam = 0,
                            "closest-corner" => tam = 1,
                            "farthest-side" => tam = 2,
                            "from" => {
                                a0 = ang(w.get(k + 1)?, cx)?;
                                k += 1;
                            }
                            _ => {}
                        },
                        _ => m.push(L::de(w[k], cx)?),
                    }
                    k += 1;
                }
                if let Some(x) = m.first() {
                    cir |= m.len() == 1;
                    med = Some((x.clone(), m.get(1).unwrap_or(x).clone()));
                }
            }
            if conico { FormaCss::Conico(a0, cen.0, cen.1) } else { FormaCss::Radial(cir, tam, med, cen.0, cen.1) }
        };
        let mut p: Vec<(Color, L)> = Vec::new();
        for x in &v[i..] {
            let w = parte(x, Tok::Esp);
            let Some(c) = color(w[0], cx) else { continue };
            let c = if c == ACTUAL { cx.color } else { c };
            let l = |t: &[Tok]| -> Option<L> {
                match t[0] {
                    Tok::Dim(v, u) => angulo(v, u).map(|a| L::Pct(a / (2.0 * PI))).or_else(|| px(v, u, cx).map(L::Px)),
                    _ => L::de(t, cx),
                }
            };
            p.push((c, w.get(1).and_then(|t| l(t)).unwrap_or(L::Auto)));
            if let Some(t) = w.get(2) {
                p.push((c, l(t)?));
            }
        }
        if p.is_empty() {
            return None;
        }
        Some(Img::Grad(Rc::new(GradCss { f: forma, p, repite })))
    }
    fn mezcla(a: &Img, b: &Img, t: f32) -> Img {
        match (a, b) {
            (Img::Grad(x), Img::Grad(y)) if x.p.len() == y.p.len() && core::mem::discriminant(&x.f) == core::mem::discriminant(&y.f) => {
                let f = if let (FormaCss::Angulo(p), FormaCss::Angulo(q)) = (&x.f, &y.f) { FormaCss::Angulo(p + (q - p) * t) } else { y.f.clone() };
                Img::Grad(Rc::new(GradCss { f, repite: y.repite, p: x.p.iter().zip(&y.p).map(|(m, n)| (mezcla_color(m.0, n.0, t), L::mezcla(&m.1, &n.1, t))).collect() }))
            }
            _ => if t < 0.5 { a.clone() } else { b.clone() },
        }
    }
}
/// Dos largos: background-position, transform-origin, border-spacing...
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Par(pub L, pub L);
impl Valor for Par {
    fn de(t: &[Tok], cx: &Cx) -> Option<Par> { posicion(t, cx).map(|(a, b)| Par(a, b)) }
    fn mezcla(a: &Par, b: &Par, t: f32) -> Par { Par(L::mezcla(&a.0, &b.0, t), L::mezcla(&a.1, &b.1, t)) }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Tam {
    #[default]
    Auto,
    Cubre,
    Cabe,
    De(L, L),
}
impl Valor for Tam {
    fn de(t: &[Tok], cx: &Cx) -> Option<Tam> {
        if let Tok::Id(n) = uno(t)? {
            match &**n {
                "cover" => return Some(Tam::Cubre),
                "contain" => return Some(Tam::Cabe),
                _ => {}
            }
        }
        let v = parte(t, Tok::Esp);
        let a = L::de(v.first()?, cx)?;
        Some(Tam::De(a, v.get(1).map_or(Some(L::Auto), |x| L::de(x, cx))?))
    }
    fn mezcla(a: &Tam, b: &Tam, t: f32) -> Tam {
        match (a, b) {
            (Tam::De(x, y), Tam::De(z, w)) => Tam::De(L::mezcla(x, z, t), L::mezcla(y, w, t)),
            _ => if t < 0.5 { a.clone() } else { b.clone() },
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Repite(pub u8, pub u8);
impl Valor for Repite {
    fn de(t: &[Tok], _: &Cx) -> Option<Repite> {
        let f = |t: &[Tok]| match t {
            [Tok::Id(n)] => match &**n {
                "no-repeat" => Some(1),
                "repeat" | "round" | "space" => Some(0),
                "repeat-x" => Some(2),
                "repeat-y" => Some(3),
                _ => None,
            },
            _ => None,
        };
        let v = parte(t, Tok::Esp);
        let a = f(v.first()?)?;
        Some(match a {
            2 => Repite(0, 1),
            3 => Repite(1, 0),
            a => Repite(a, v.get(1).map_or(Some(a), |x| f(x))?),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Sombra {
    pub x: f32,
    pub y: f32,
    pub b: f32,
    pub e: f32,
    pub c: Color,
    pub dentro: bool,
}
impl Valor for Sombra {
    fn de(t: &[Tok], cx: &Cx) -> Option<Sombra> {
        let mut s = Sombra { c: ACTUAL, ..Sombra::default() };
        let mut n = 0;
        for x in parte(t, Tok::Esp) {
            if let [Tok::Id(k)] = x && &**k == "inset" {
                s.dentro = true;
            } else if let Some(c) = color(x, cx) {
                s.c = c;
            } else {
                let v = L::de(x, cx)?.da(None)?;
                match n {
                    0 => s.x = v,
                    1 => s.y = v,
                    2 => s.b = v.max(0.0),
                    _ => s.e = v,
                }
                n += 1;
            }
        }
        if n < 2 {
            return None;
        }
        if s.c == ACTUAL {
            s.c = cx.color;
        }
        Some(s)
    }
    fn mezcla(a: &Sombra, b: &Sombra, t: f32) -> Sombra {
        let f = |x: f32, y: f32| x + (y - x) * t;
        Sombra { x: f(a.x, b.x), y: f(a.y, b.y), b: f(a.b, b.b), e: f(a.e, b.e), c: mezcla_color(a.c, b.c, t), dentro: b.dentro }
    }
}
/// Las sombras se mezclan aunque un lado no tenga ninguna.
pub fn mezcla_sombras(a: &Rc<[Sombra]>, b: &Rc<[Sombra]>, t: f32) -> Rc<[Sombra]> {
    (0..a.len().max(b.len())).map(|i| match (a.get(i), b.get(i)) {
        (Some(x), Some(y)) => Sombra::mezcla(x, y, t),
        (Some(x), None) => Sombra::mezcla(x, &Sombra { dentro: x.dentro, ..Sombra::default() }, t),
        (_, y) => {
            let y = y.copied().unwrap_or_default();
            Sombra::mezcla(&Sombra { dentro: y.dentro, ..Sombra::default() }, &y, t)
        }
    }).collect()
}
#[derive(Clone, Debug, PartialEq)]
pub enum Tf {
    Mueve(L, L),
    Escala(f32, f32),
    Gira(f32),
    GiraX(f32),
    GiraY(f32),
    Sesga(f32, f32),
    Matriz([f32; 6]),
    Nada,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tfs(pub Vec<Tf>);
impl Valor for Tfs {
    fn de(t: &[Tok], cx: &Cx) -> Option<Tfs> {
        if let [Tok::Id(_)] = t {
            return Some(Tfs::default());
        }
        let mut r = Vec::new();
        for x in parte(t, Tok::Esp).iter().flat_map(|x| pegadas(x)) {
            let (f, d) = funcion(x)?;
            let a = parte(d, Tok::Coma);
            let l = |i: usize| a.get(i).map_or(Some(L::CERO), |x| L::de(x, cx));
            let n = |i: usize| a.get(i).and_then(|x| f32::de(x, cx));
            let g = |i: usize| a.get(i).and_then(|x| ang(x, cx));
            r.push(match f {
                "translate" | "translate3d" => Tf::Mueve(l(0)?, l(1)?),
                "translatex" => Tf::Mueve(l(0)?, L::CERO),
                "translatey" => Tf::Mueve(L::CERO, l(0)?),
                "scale" | "scale3d" => Tf::Escala(n(0)?, n(1).unwrap_or(n(0)?)),
                "scalex" => Tf::Escala(n(0)?, 1.0),
                "scaley" => Tf::Escala(1.0, n(0)?),
                "rotate" | "rotatez" => Tf::Gira(g(0)?),
                "rotatex" => Tf::GiraX(g(0)?),
                "rotatey" => Tf::GiraY(g(0)?),
                "rotate3d" => {
                    let (x, y, z, v) = (n(0)?, n(1)?, n(2)?, g(3)?);
                    if z.abs() >= x.abs().max(y.abs()) { Tf::Gira(v * if z < 0.0 { -1.0 } else { 1.0 }) } else if x.abs() > y.abs() { Tf::GiraX(v) } else { Tf::GiraY(v) }
                }
                "skew" => Tf::Sesga(g(0)?, g(1).unwrap_or(0.0)),
                "skewx" => Tf::Sesga(g(0)?, 0.0),
                "skewy" => Tf::Sesga(0.0, g(0)?),
                "matrix" => Tf::Matriz([n(0)?, n(1)?, n(2)?, n(3)?, n(4)?, n(5)?]),
                "matrix3d" => Tf::Matriz([n(0)?, n(1)?, n(4)?, n(5)?, n(12)?, n(13)?]),
                _ => Tf::Nada,
            });
        }
        Some(Tfs(r))
    }
    fn mezcla(a: &Tfs, b: &Tfs, t: f32) -> Tfs {
        let neutra = |x: &Tf| match x {
            Tf::Mueve(..) => Tf::Mueve(L::CERO, L::CERO),
            Tf::Escala(..) => Tf::Escala(1.0, 1.0),
            Tf::Gira(_) => Tf::Gira(0.0),
            Tf::GiraX(_) => Tf::GiraX(0.0),
            Tf::GiraY(_) => Tf::GiraY(0.0),
            Tf::Sesga(..) => Tf::Sesga(0.0, 0.0),
            Tf::Matriz(_) => Tf::Matriz([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
            Tf::Nada => Tf::Nada,
        };
        let f = |x: &f32, y: &f32| x + (y - x) * t;
        let n = a.0.len().max(b.0.len());
        let mut r = Vec::with_capacity(n);
        for i in 0..n {
            let (x, y) = match (a.0.get(i), b.0.get(i)) {
                (Some(x), Some(y)) => (x.clone(), y.clone()),
                (Some(x), None) => (x.clone(), neutra(x)),
                (None, Some(y)) => (neutra(y), y.clone()),
                _ => break,
            };
            r.push(match (&x, &y) {
                (Tf::Mueve(p, q), Tf::Mueve(u, v)) => Tf::Mueve(L::mezcla(p, u, t), L::mezcla(q, v, t)),
                (Tf::Escala(p, q), Tf::Escala(u, v)) => Tf::Escala(f(p, u), f(q, v)),
                (Tf::Gira(p), Tf::Gira(u)) => Tf::Gira(f(p, u)),
                (Tf::GiraX(p), Tf::GiraX(u)) => Tf::GiraX(f(p, u)),
                (Tf::GiraY(p), Tf::GiraY(u)) => Tf::GiraY(f(p, u)),
                (Tf::Sesga(p, q), Tf::Sesga(u, v)) => Tf::Sesga(f(p, u), f(q, v)),
                (Tf::Matriz(p), Tf::Matriz(u)) => Tf::Matriz(core::array::from_fn(|i| f(&p[i], &u[i]))),
                _ => return if t < 0.5 { a.clone() } else { b.clone() },
            });
        }
        Tfs(r)
    }
}
/// "a(1)b(2)" sin espacio en medio: se separan las funciones.
fn pegadas(t: &[Tok]) -> Vec<&[Tok]> {
    let (mut r, mut n, mut ini) = (Vec::new(), 0, 0);
    for (i, x) in t.iter().enumerate() {
        match x {
            Tok::Fun(_) | Tok::Abre => n += 1,
            Tok::Cierra => {
                n -= 1;
                if n == 0 {
                    r.push(&t[ini..=i]);
                    ini = i + 1;
                }
            }
            _ => {}
        }
    }
    if ini < t.len() {
        r.push(&t[ini..]);
    }
    r
}
impl Tfs {
    /// La matriz para una caja de w × h, alrededor de (0, 0).
    pub fn matriz(&self, w: f32, h: f32) -> Af {
        let mut m = Af::ID;
        for t in &self.0 {
            m = m.por(&match t {
                Tf::Mueve(x, y) => Af::mueve(x.o0(Some(w)), y.o0(Some(h))),
                Tf::Escala(x, y) => Af::escala(*x, *y),
                Tf::Gira(a) => Af::gira(*a),
                Tf::GiraX(a) => Af::escala(1.0, coseno(*a)),
                Tf::GiraY(a) => Af::escala(coseno(*a), 1.0),
                Tf::Sesga(x, y) => Af([1.0, tangente(*y), tangente(*x), 1.0, 0.0, 0.0]),
                Tf::Matriz(m) => Af(*m),
                Tf::Nada => Af::ID,
            });
        }
        m
    }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Filtros(pub Vec<Filtro>);
impl Valor for Filtros {
    fn de(t: &[Tok], cx: &Cx) -> Option<Filtros> {
        if let [Tok::Id(_)] = t {
            return Some(Filtros::default());
        }
        let mut r = Vec::new();
        for x in parte(t, Tok::Esp).iter().flat_map(|x| pegadas(x)) {
            let Some((f, d)) = funcion(x) else { continue };
            let k = if d.is_empty() { 1.0 } else { ang(d, cx).filter(|_| f == "hue-rotate").or_else(|| f32::de(d, cx)).unwrap_or(0.0) };
            let lum = [0.2126, 0.7152, 0.0722];
            let sat = |s: f32| {
                let mut m = [0.0; 12];
                for (i, q) in m.iter_mut().enumerate() {
                    if i % 4 < 3 {
                        *q = lum[i % 4] * (1.0 - s) + if i / 4 == i % 4 { s } else { 0.0 };
                    }
                }
                m
            };
            r.push(match f {
                "blur" => Filtro::Desenfoca(if d.is_empty() { 0.0 } else { k }),
                "opacity" => Filtro::Opacidad(k),
                "brightness" => Filtro::Matriz([k, 0.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 0.0, k, 0.0]),
                "contrast" => {
                    let c = 0.5 - 0.5 * k;
                    Filtro::Matriz([k, 0.0, 0.0, c, 0.0, k, 0.0, c, 0.0, 0.0, k, c])
                }
                "invert" => {
                    let q = 1.0 - 2.0 * k;
                    Filtro::Matriz([q, 0.0, 0.0, k, 0.0, q, 0.0, k, 0.0, 0.0, q, k])
                }
                "saturate" => Filtro::Matriz(sat(k)),
                "grayscale" => Filtro::Matriz(sat(1.0 - k.min(1.0))),
                "sepia" => {
                    let s = 1.0 - k.min(1.0);
                    let m = [0.393, 0.769, 0.189, 0.349, 0.686, 0.168, 0.272, 0.534, 0.131];
                    Filtro::Matriz(core::array::from_fn(|i| if i % 4 == 3 { 0.0 } else { m[i / 4 * 3 + i % 4] * (1.0 - s) + if i / 4 == i % 4 { s } else { 0.0 } }))
                }
                "hue-rotate" => {
                    let (c, s) = (coseno(k), seno(k));
                    Filtro::Matriz([
                        0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928, 0.0,
                        0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283, 0.0,
                        0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072, 0.0,
                    ])
                }
                "drop-shadow" => {
                    let s = Sombra::de(d, cx)?;
                    Filtro::Sombra(s.x, s.y, s.b * 2.0, s.c)
                }
                _ => continue,
            });
        }
        Some(Filtros(r))
    }
    fn mezcla(a: &Filtros, b: &Filtros, t: f32) -> Filtros {
        let n = a.0.len().max(b.0.len());
        const ID: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        Filtros((0..n).map(|i| {
            let f = |x: f32, y: f32| x + (y - x) * t;
            match (a.0.get(i), b.0.get(i)) {
                (Some(Filtro::Desenfoca(x)), Some(Filtro::Desenfoca(y))) => Filtro::Desenfoca(f(*x, *y)),
                (Some(Filtro::Desenfoca(x)), None) => Filtro::Desenfoca(f(*x, 0.0)),
                (None, Some(Filtro::Desenfoca(y))) => Filtro::Desenfoca(f(0.0, *y)),
                (x, y) if matches!((x, y), (Some(Filtro::Matriz(_)) | None, Some(Filtro::Matriz(_)) | None)) => {
                    let m = |z: Option<&Filtro>| if let Some(Filtro::Matriz(m)) = z { *m } else { ID };
                    let (p, q) = (m(x), m(y));
                    Filtro::Matriz(core::array::from_fn(|k| f(p[k], q[k])))
                }
                (Some(Filtro::Sombra(x, y, b1, c)), Some(Filtro::Sombra(u, v, b2, d))) => Filtro::Sombra(f(*x, *u), f(*y, *v), f(*b1, *b2), mezcla_color(*c, *d, t)),
                (Some(Filtro::Sombra(x, y, b1, c)), None) => Filtro::Sombra(*x, *y, *b1, con_alfa(*c, 1.0 - t)),
                (None, Some(Filtro::Sombra(x, y, b1, c))) => Filtro::Sombra(*x, *y, *b1, con_alfa(*c, t)),
                (x, y) => y.or(x).cloned().unwrap_or(Filtro::Opacidad(1.0)),
            }
        }).collect())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curva {
    Bez(f32, f32, f32, f32),
    Pasos(i32, bool),
}
impl Default for Curva {
    fn default() -> Self { Curva::Bez(0.25, 0.1, 0.25, 1.0) }
}
impl Valor for Curva {
    fn de(t: &[Tok], cx: &Cx) -> Option<Curva> {
        if let Some((f, d)) = funcion(t) {
            let v = parte(d, Tok::Coma);
            let n = |i: usize| v.get(i).and_then(|x| f32::de(x, cx));
            return match f {
                "cubic-bezier" => Some(Curva::Bez(n(0)?, n(1)?, n(2)?, n(3)?)),
                "steps" => Some(Curva::Pasos((n(0)? as i32).max(1), matches!(v.get(1), Some([Tok::Id(x)]) if x.contains("start")))),
                "linear" => Some(Curva::Bez(0.0, 0.0, 1.0, 1.0)),
                _ => None,
            };
        }
        let Tok::Id(n) = uno(t)? else { return None };
        Some(match &**n {
            "ease" => Curva::default(),
            "linear" => Curva::Bez(0.0, 0.0, 1.0, 1.0),
            "ease-in" => Curva::Bez(0.42, 0.0, 1.0, 1.0),
            "ease-out" => Curva::Bez(0.0, 0.0, 0.58, 1.0),
            "ease-in-out" => Curva::Bez(0.42, 0.0, 0.58, 1.0),
            "step-start" => Curva::Pasos(1, true),
            "step-end" => Curva::Pasos(1, false),
            _ => return None,
        })
    }
}
impl Curva {
    pub fn da(&self, x: f32) -> f32 {
        match *self {
            Curva::Pasos(n, ini) => ((x * n as f32).suelo() + if ini { 1.0 } else { 0.0 }).min(n as f32) / n as f32,
            Curva::Bez(a, b, c, d) => {
                if x <= 0.0 || x >= 1.0 || a == b && c == d {
                    return x.clamp(0.0, 1.0);
                }
                let f = |t: f32, p: f32, q: f32| {
                    let u = 1.0 - t;
                    3.0 * u * u * t * p + 3.0 * u * t * t * q + t * t * t
                };
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..18 {
                    let m = (lo + hi) / 2.0;
                    if f(m, a, c) < x { lo = m } else { hi = m }
                }
                f((lo + hi) / 2.0, b, d)
            }
        }
    }
}
/// Una pista de grid: lo menos y lo más que mide.
#[derive(Clone, Debug, PartialEq)]
pub enum Med {
    L(L),
    Fr(f32),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Pista {
    Una(Med, Med),
    /// repeat(auto-fill | auto-fit, ...): si es auto-fit y las pistas.
    Auto(bool, Vec<(Med, Med)>),
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pistas(pub Vec<Pista>, pub Vec<(Rc<str>, i32)>);
impl Valor for Pistas {
    fn de(t: &[Tok], cx: &Cx) -> Option<Pistas> {
        fn med(t: &[Tok], cx: &Cx) -> Option<Med> {
            match uno(t)? {
                Tok::Dim(v, Uni::Fr) => Some(Med::Fr(*v)),
                _ => L::de(t, cx).map(Med::L),
            }
        }
        fn pista(t: &[Tok], cx: &Cx) -> Option<(Med, Med)> {
            if let Some(("minmax", d)) = funcion(t) {
                let v = parte(d, Tok::Coma);
                return Some((med(v.first()?, cx)?, med(v.get(1)?, cx)?));
            }
            if let Some(("fit-content", d)) = funcion(t) {
                return Some((Med::L(L::Auto), med(d, cx)?));
            }
            Some(match med(t, cx)? {
                Med::Fr(f) => (Med::L(L::Auto), Med::Fr(f)),
                m => (m.clone(), m),
            })
        }
        let mut r = Pistas::default();
        if let [Tok::Id(n)] = t && matches!(&**n, "none" | "subgrid") {
            return Some(r);
        }
        fn lista(t: &[Tok], cx: &Cx, r: &mut Pistas) -> Option<()> {
            // los nombres entre corchetes
            let mut lim: Vec<Tok> = Vec::new();
            let mut nombres = false;
            for x in t {
                match x {
                    Tok::Otro('[') => nombres = true,
                    Tok::Otro(']') => {
                        nombres = false;
                        lim.push(Tok::Esp);
                    }
                    Tok::Id(n) if nombres => {
                        let k = parte(recorta(&lim), Tok::Esp).len() as i32 + r.0.len() as i32 + 1;
                        r.1.push((n.clone(), k));
                    }
                    _ if nombres => {}
                    x => lim.push(x.clone()),
                }
            }
            for x in parte(&lim, Tok::Esp) {
                if let Some(("repeat", d)) = funcion(x) {
                    let c = d.iter().position(|x| *x == Tok::Coma)?;
                    let dentro = recorta(&d[c + 1..]);
                    match recorta(&d[..c]) {
                        [Tok::Num(n)] => for _ in 0..(*n as usize).min(200) {
                            lista(dentro, cx, r)?;
                        },
                        [Tok::Id(n)] => r.0.push(Pista::Auto(&**n == "auto-fit", parte(dentro, Tok::Esp).into_iter().filter(|x| x[0] != Tok::Otro('[')).map(|x| pista(x, cx)).collect::<Option<Vec<_>>>()?)),
                        q => for _ in 0..(f32::de(q, cx)? as usize).min(200) {
                            lista(dentro, cx, r)?;
                        },
                    }
                } else {
                    let (a, b) = pista(x, cx)?;
                    r.0.push(Pista::Una(a, b));
                }
            }
            Some(())
        }
        lista(t, cx, &mut r)?;
        Some(r)
    }
    fn mezcla(a: &Pistas, b: &Pistas, t: f32) -> Pistas {
        if a.0.len() != b.0.len() {
            return if t < 0.5 { a.clone() } else { b.clone() };
        }
        let m = |x: &Med, y: &Med| match (x, y) {
            (Med::Fr(p), Med::Fr(q)) => Med::Fr(p + (q - p) * t),
            (Med::L(p), Med::L(q)) => Med::L(L::mezcla(p, q, t)),
            _ => y.clone(),
        };
        Pistas(a.0.iter().zip(&b.0).map(|(x, y)| if let (Pista::Una(p, q), Pista::Una(u, v)) = (x, y) { Pista::Una(m(p, u), m(q, v)) } else { y.clone() }).collect(), b.1.clone())
    }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Areas(pub Vec<Vec<Rc<str>>>);
impl Valor for Areas {
    fn de(t: &[Tok], _: &Cx) -> Option<Areas> { Some(Areas(t.iter().filter_map(|x| if let Tok::Txt(s) = x { Some(s.split_ascii_whitespace().map(|p| p.into()).collect()) } else { None }).collect())) }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Raya {
    #[default]
    Auto,
    N(i32),
    Abarca(i32),
    Nombre(Rc<str>),
}
impl Valor for Raya {
    fn de(t: &[Tok], _: &Cx) -> Option<Raya> {
        let v = parte(t, Tok::Esp);
        Some(match v.first()? {
            [Tok::Num(n)] => Raya::N(*n as i32),
            [Tok::Id(n)] if &**n == "auto" => Raya::Auto,
            [Tok::Id(n)] if &**n == "span" => if let Some([Tok::Num(n)]) = v.get(1) { Raya::Abarca((*n as i32).max(1)) } else { Raya::Abarca(1) },
            [Tok::Id(n)] => Raya::Nombre(n.clone()),
            _ => return None,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Trozo {
    Txt(Rc<str>),
    Attr(Rc<str>),
    Cuenta(Rc<str>, ListaTipo),
    Cuentas(Rc<str>, Rc<str>, ListaTipo),
    Img(Rc<str>),
}
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Contenido {
    #[default]
    Normal,
    Nada,
    De(Rc<[Trozo]>),
}
impl Valor for Contenido {
    fn de(t: &[Tok], cx: &Cx) -> Option<Contenido> {
        if let [Tok::Id(n)] = t {
            match &**n {
                "none" => return Some(Contenido::Nada),
                "normal" => return Some(Contenido::Normal),
                _ => {}
            }
        }
        let mut r = Vec::new();
        // lo que va tras la barra es el texto para lectores de pantalla
        let t = parte(t, Tok::Barra).into_iter().next()?;
        for x in parte(t, Tok::Esp) {
            r.push(match &x[0] {
                Tok::Txt(s) => Trozo::Txt(s.clone()),
                Tok::Url(s) => Trozo::Img(s.clone()),
                Tok::Id(n) => Trozo::Txt(match &**n {
                    "open-quote" => "“",
                    "close-quote" => "”",
                    _ => return None,
                }.into()),
                Tok::Fun(_) => {
                    let (f, d) = funcion(x)?;
                    let v = parte(d, Tok::Coma);
                    let n = Rc::<str>::de(v.first()?, cx)?;
                    match f {
                        "attr" => Trozo::Attr(n),
                        "counter" => Trozo::Cuenta(n, v.get(1).and_then(|x| ListaTipo::de(x, cx)).unwrap_or(ListaTipo::Numero)),
                        "counters" => Trozo::Cuentas(n, Rc::<str>::de(v.get(1)?, cx)?, v.get(2).and_then(|x| ListaTipo::de(x, cx)).unwrap_or(ListaTipo::Numero)),
                        _ => return None,
                    }
                }
                _ => return None,
            });
        }
        Some(Contenido::De(r.into()))
    }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Contadores(pub Vec<(Rc<str>, Option<i32>)>);
impl Valor for Contadores {
    fn de(t: &[Tok], _: &Cx) -> Option<Contadores> {
        let mut r: Vec<(Rc<str>, Option<i32>)> = Vec::new();
        for x in t {
            match x {
                Tok::Id(n) if &**n == "none" => {}
                Tok::Id(n) => r.push((n.clone(), None)),
                Tok::Num(v) => r.last_mut()?.1 = Some(*v as i32),
                _ => {}
            }
        }
        Some(Contadores(r))
    }
}
/// clip-path.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Corte {
    #[default]
    No,
    Poligono(Vec<(L, L)>),
    Circulo(Option<L>, L, L),
    Elipse(L, L, L, L),
    Mete([L; 4], [L; 4]),
    Camino(Rc<str>),
    Url(Rc<str>),
}
impl Valor for Corte {
    fn de(t: &[Tok], cx: &Cx) -> Option<Corte> {
        if let Tok::Url(u) = uno(t)? {
            return Some(Corte::Url(u.clone()));
        }
        let Some((f, d)) = funcion(t) else { return Some(Corte::No) };
        let w = parte(d, Tok::Esp);
        let at = w.iter().position(|x| matches!(x, [Tok::Id(n)] if &**n == "at"));
        let cen = |p: Option<usize>| match p {
            Some(p) if p + 2 < w.len() => Some((L::de(w[p + 1], cx)?, L::de(w[p + 2], cx)?)),
            Some(p) => Some((L::de(w.get(p + 1)?, cx)?, L::Pct(0.5))),
            None => Some((L::Pct(0.5), L::Pct(0.5))),
        };
        Some(match f {
            "polygon" => Corte::Poligono(parte(d, Tok::Coma).into_iter().filter(|x| !matches!(x, [Tok::Id(_)])).map(|x| posicion(x, cx)).collect::<Option<_>>()?),
            "circle" => {
                let c = cen(at)?;
                Corte::Circulo(if at == Some(0) || w.is_empty() { None } else { L::de(w[0], cx).filter(|x| *x != L::Auto) }, c.0, c.1)
            }
            "ellipse" => {
                let c = cen(at)?;
                Corte::Elipse(L::de(w.first()?, cx)?, L::de(w.get(1)?, cx)?, c.0, c.1)
            }
            "inset" => {
                let r = w.iter().position(|x| matches!(x, [Tok::Id(n)] if &**n == "round"));
                let cuatro = |v: &[&[Tok]]| -> Option<[L; 4]> {
                    let l = v.iter().map(|x| L::de(x, cx)).collect::<Option<Vec<L>>>()?;
                    let g = |i: usize| l.get(i).cloned();
                    let a = g(0)?;
                    let b = g(1).unwrap_or(a.clone());
                    let c = g(2).unwrap_or(a.clone());
                    Some([a, b.clone(), c, g(3).unwrap_or(b)])
                };
                Corte::Mete(cuatro(&w[..r.unwrap_or(w.len())])?, match r {
                    Some(r) => cuatro(&w[r + 1..])?,
                    None => [L::CERO, L::CERO, L::CERO, L::CERO],
                })
            }
            "path" => if let Some(Tok::Txt(s)) = d.iter().find(|x| matches!(x, Tok::Txt(_))) { Corte::Camino(s.clone()) } else { return None },
            _ => return None,
        })
    }
    fn mezcla(a: &Corte, b: &Corte, t: f32) -> Corte {
        let m = |x: &L, y: &L| L::mezcla(x, y, t);
        match (a, b) {
            (Corte::Poligono(x), Corte::Poligono(y)) if x.len() == y.len() => Corte::Poligono(x.iter().zip(y).map(|(p, q)| (m(&p.0, &q.0), m(&p.1, &q.1))).collect()),
            (Corte::Circulo(Some(x), c, d), Corte::Circulo(Some(y), e, f)) => Corte::Circulo(Some(m(x, y)), m(c, e), m(d, f)),
            (Corte::Mete(x, r), Corte::Mete(y, s)) => Corte::Mete(core::array::from_fn(|i| m(&x[i], &y[i])), core::array::from_fn(|i| m(&r[i], &s[i]))),
            _ => if t < 0.5 { a.clone() } else { b.clone() },
        }
    }
}
/// fill y stroke de SVG.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Tinta {
    #[default]
    Nada,
    Color(Color),
    Url(Rc<str>),
}
impl Valor for Tinta {
    fn de(t: &[Tok], cx: &Cx) -> Option<Tinta> {
        match uno(t)? {
            Tok::Url(u) => Some(Tinta::Url(u.clone())),
            Tok::Id(n) if &**n == "none" => Some(Tinta::Nada),
            _ => color(t, cx).map(Tinta::Color),
        }
    }
    fn mezcla(a: &Tinta, b: &Tinta, t: f32) -> Tinta { if let (Tinta::Color(x), Tinta::Color(y)) = (a, b) { Tinta::Color(mezcla_color(*x, *y, t)) } else if t < 0.5 { a.clone() } else { b.clone() } }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Rayas(pub Vec<f32>);
impl Valor for Rayas {
    fn de(t: &[Tok], cx: &Cx) -> Option<Rayas> {
        Some(Rayas(parte(t, Tok::Coma).iter().flat_map(|x| parte(x, Tok::Esp)).filter_map(|x| if let Tok::Id(_) = x[0] { None } else { f32::de(x, cx) }).collect()))
    }
    fn mezcla(a: &Rayas, b: &Rayas, t: f32) -> Rayas { if a.0.len() == b.0.len() { Rayas(a.0.iter().zip(&b.0).map(|(x, y)| x + (y - x) * t).collect()) } else { b.clone() } }
}
/// Vertical-align: palabra o largo.
#[derive(Clone, Debug, PartialEq)]
pub enum Sube {
    V(Vertical),
    L(L),
}
impl Default for Sube {
    fn default() -> Self { Sube::V(Vertical::Base) }
}
impl Valor for Sube {
    fn de(t: &[Tok], cx: &Cx) -> Option<Sube> { Vertical::de(t, cx).map(Sube::V).or_else(|| L::de(t, cx).map(Sube::L)) }
}
/// overflow del texto: si acaba en puntos suspensivos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Puntos(pub bool);
impl Valor for Puntos {
    fn de(t: &[Tok], _: &Cx) -> Option<Puntos> { Some(Puntos(matches!(uno(t)?, Tok::Id(n) if &**n == "ellipsis"))) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Peso(pub u16);
impl Valor for Peso {
    fn de(t: &[Tok], cx: &Cx) -> Option<Peso> {
        Some(Peso(match uno(t)? {
            Tok::Id(n) => match &**n {
                "normal" => 400,
                "bold" | "bolder" => 700,
                "lighter" => 300,
                _ => return None,
            },
            _ => f32::de(t, cx)?.clamp(1.0, 1000.0) as u16,
        }))
    }
}

pub type Vars = BTreeMap<Atomo, Rc<[Tok]>>;

macro_rules! propiedades {
    ($($v:ident $c:ident : $t:ty = $i:expr, $h:literal $m:literal $n:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum P { Propia, Abreviada, $($v),* }
        #[derive(Clone, Debug, PartialEq)]
        pub struct Estilo {
            pub vars: Rc<Vars>,
            $(pub $c: $t),*
        }
        impl P {
            pub const TODAS: &'static [P] = &[$(P::$v),*];
            pub fn de(n: &str) -> Option<P> { match n { $($n => Some(P::$v),)* _ => None } }
            pub fn nombre(self) -> &'static str { match self { $(P::$v => $n,)* _ => "" } }
            pub fn heredada(self) -> bool { match self { $(P::$v => $h,)* _ => false } }
            /// Si al cambiar hay que volver a colocar las cajas.
            pub fn maqueta(self) -> bool { match self { $(P::$v => $m,)* _ => true } }
        }
        impl Default for Estilo {
            fn default() -> Self { Estilo { vars: Rc::new(Vars::new()), $($c: $i),* } }
        }
        impl Estilo {
            /// El estilo del que parte un hijo: lo heredado y, en lo demás, los valores iniciales.
            pub fn hijo(&self) -> Estilo { Estilo { vars: self.vars.clone(), $($c: if $h { self.$c.clone() } else { $i }),* } }
            pub fn pon(&mut self, p: P, t: &[Tok], cx: &Cx) {
                match p { $(P::$v => if let Some(x) = <$t as Valor>::de(t, cx) { self.$c = x },)* _ => {} }
            }
            pub fn copia(&mut self, p: P, o: &Estilo) { match p { $(P::$v => self.$c = o.$c.clone(),)* _ => {} } }
            pub fn igual(&self, p: P, o: &Estilo) -> bool { match p { $(P::$v => self.$c == o.$c,)* _ => true } }
            pub fn mezcla(&mut self, p: P, a: &Estilo, b: &Estilo, t: f32) { match p { $(P::$v => self.$c = <$t as Valor>::mezcla(&a.$c, &b.$c, t),)* _ => {} } }
            /// Si todo lo que heredan los hijos es igual.
            pub fn hereda_igual(&self, o: &Estilo) -> bool { (Rc::ptr_eq(&self.vars, &o.vars) || self.vars == o.vars) $(&& (!$h || self.$c == o.$c))* }
            /// (hay que colocar, hay que pintar) para pasar de `o` a este.
            pub fn cambia(&self, o: &Estilo) -> (bool, bool) {
                let (mut m, mut p) = (false, false);
                $(if self.$c != o.$c { if $m { m = true } else { p = true } })*
                (m, m || p)
            }
        }
    };
}
fn rc<T: Clone>(v: &[T]) -> Rc<[T]> { Rc::from(v) }
// nombre en Rust, campo, tipo, valor inicial, ¿se hereda?, ¿cambia la colocación?, nombre en CSS
propiedades! {
    Color color: Color = NEGRO, true false "color";
    TamLetra tam: f32 = 16.0, true true "font-size";
    Familia familia: Rc<[Rc<str>]> = rc(&["sans-serif".into()]), true true "font-family";
    PesoLetra peso: Peso = Peso(400), true true "font-weight";
    Cursiva cursiva: bool = false, true true "font-style";
    AltoLinea alto_linea: Alto = Alto::Normal, true true "line-height";
    SepLetra sep_letra: f32 = 0.0, true true "letter-spacing";
    SepPalabra sep_palabra: f32 = 0.0, true true "word-spacing";
    AlineaT alinea_t: AlineaTexto = AlineaTexto::Ini, true true "text-align";
    CasoT caso: Caso = Caso::Igual, true true "text-transform";
    BlancosT blancos: Blancos = Blancos::Normal, true true "white-space";
    Sangria sangria: L = L::Px(0.0), true true "text-indent";
    ParteP parte_p: Parte = Parte::Normal, true true "word-break";
    ParteL parte_l: bool = false, true true "overflow-wrap";
    TamTab tab: f32 = 8.0, true true "tab-size";
    Visibilidad visible: Visible = Visible::Si, true false "visibility";
    CursorR cursor: Cursor = Cursor::Auto, true false "cursor";
    TipoLista lista: ListaTipo = ListaTipo::Punto, true false "list-style-type";
    PosLista lista_dentro: Rc<str> = "outside".into(), true true "list-style-position";
    TocaR toca: Toca = Toca::Auto, true false "pointer-events";
    SeleccionaR selecciona: Rc<str> = "auto".into(), true false "user-select";
    Junta junta: bool = false, true true "border-collapse";
    SepBorde sep_borde: Par = Par(L::Px(0.0), L::Px(0.0)), true true "border-spacing";
    SombraT sombra_t: Rc<[Sombra]> = rc(&[]), true false "text-shadow";
    TintaT tinta_t: Color = ACTUAL, true false "-webkit-text-fill-color";
    Acento acento: Color = 0, true false "accent-color";
    Esquema esquema: Rc<str> = "normal".into(), true false "color-scheme";
    LadoTitulo lado_titulo: Rc<str> = "top".into(), true true "caption-side";
    Relleno_ relleno_svg: Tinta = Tinta::Color(NEGRO), true false "fill";
    Trazo_ trazo: Tinta = Tinta::Nada, true false "stroke";
    AnchoTrazo ancho_trazo: L = L::Px(1.0), true false "stroke-width";
    PuntaTrazo punta: PuntaL = PuntaL::Corta, true false "stroke-linecap";
    JuntaTrazo junta_l: JuntaL = JuntaL::Pico, true false "stroke-linejoin";
    PicoTrazo pico: f32 = 4.0, true false "stroke-miterlimit";
    RayasTrazo rayas: Rayas = Rayas(Vec::new()), true false "stroke-dasharray";
    DesfaseTrazo desfase: f32 = 0.0, true false "stroke-dashoffset";
    OpRelleno op_relleno: f32 = 1.0, true false "fill-opacity";
    OpTrazo op_trazo: f32 = 1.0, true false "stroke-opacity";
    ReglaRelleno regla: bool = false, true false "fill-rule";
    AnclaTexto ancla: Ancla = Ancla::Ini, true false "text-anchor";
    BaseDom base_svg: BaseSvg = BaseSvg::Auto, true false "dominant-baseline";
    Versalitas versalitas: bool = false, true true "font-variant";
    DisplayR display: Display = Display::Linea, false true "display";
    PosicionR posicion: Posicion = Posicion::Normal, false true "position";
    Arriba arriba: L = L::Auto, false true "top";
    Derecha derecha: L = L::Auto, false true "right";
    Abajo abajo: L = L::Auto, false true "bottom";
    Izquierda izquierda: L = L::Auto, false true "left";
    FlotaR flota: Flota = Flota::No, false true "float";
    LimpiaR limpia: Limpia = Limpia::No, false true "clear";
    Ancho ancho: L = L::Auto, false true "width";
    Alto_ alto: L = L::Auto, false true "height";
    MinAncho min_ancho: L = L::Auto, false true "min-width";
    MinAlto min_alto: L = L::Auto, false true "min-height";
    MaxAncho max_ancho: L = L::Nada, false true "max-width";
    MaxAlto max_alto: L = L::Nada, false true "max-height";
    MarArriba mar_arriba: L = L::Px(0.0), false true "margin-top";
    MarDerecha mar_derecha: L = L::Px(0.0), false true "margin-right";
    MarAbajo mar_abajo: L = L::Px(0.0), false true "margin-bottom";
    MarIzquierda mar_izquierda: L = L::Px(0.0), false true "margin-left";
    RelArriba rel_arriba: L = L::Px(0.0), false true "padding-top";
    RelDerecha rel_derecha: L = L::Px(0.0), false true "padding-right";
    RelAbajo rel_abajo: L = L::Px(0.0), false true "padding-bottom";
    RelIzquierda rel_izquierda: L = L::Px(0.0), false true "padding-left";
    BorArriba bor_arriba: f32 = 3.0, false true "border-top-width";
    BorDerecha bor_derecha: f32 = 3.0, false true "border-right-width";
    BorAbajo bor_abajo: f32 = 3.0, false true "border-bottom-width";
    BorIzquierda bor_izquierda: f32 = 3.0, false true "border-left-width";
    EstArriba est_arriba: EstiloBorde = EstiloBorde::Nada, false true "border-top-style";
    EstDerecha est_derecha: EstiloBorde = EstiloBorde::Nada, false true "border-right-style";
    EstAbajo est_abajo: EstiloBorde = EstiloBorde::Nada, false true "border-bottom-style";
    EstIzquierda est_izquierda: EstiloBorde = EstiloBorde::Nada, false true "border-left-style";
    ColArriba col_arriba: Color = ACTUAL, false false "border-top-color";
    ColDerecha col_derecha: Color = ACTUAL, false false "border-right-color";
    ColAbajo col_abajo: Color = ACTUAL, false false "border-bottom-color";
    ColIzquierda col_izquierda: Color = ACTUAL, false false "border-left-color";
    Rad0 rad0: L = L::Px(0.0), false false "border-top-left-radius";
    Rad1 rad1: L = L::Px(0.0), false false "border-top-right-radius";
    Rad2 rad2: L = L::Px(0.0), false false "border-bottom-right-radius";
    Rad3 rad3: L = L::Px(0.0), false false "border-bottom-left-radius";
    BordeImg borde_img: Img = Img::Nada, false false "border-image-source";
    CajaDe con_borde: bool = false, false true "box-sizing";
    DesbordaX desborda_x: Desborda = Desborda::Visible, false true "overflow-x";
    DesbordaY desborda_y: Desborda = Desborda::Visible, false true "overflow-y";
    ZIndex z: Option<f32> = None, false false "z-index";
    DirFlex dir_flex: Direccion = Direccion::Fila, false true "flex-direction";
    EnvuelveR envuelve: Envuelve = Envuelve::No, false true "flex-wrap";
    ReparteX reparte_x: Alinea = Alinea::Normal, false true "justify-content";
    ReparteY reparte_y: Alinea = Alinea::Normal, false true "align-content";
    AlineaHijos alinea_hijos: Alinea = Alinea::Normal, false true "align-items";
    AlineaYo alinea_yo: Alinea = Alinea::Auto, false true "align-self";
    JustoHijos justo_hijos: Alinea = Alinea::Normal, false true "justify-items";
    JustoYo justo_yo: Alinea = Alinea::Auto, false true "justify-self";
    Crece crece: f32 = 0.0, false true "flex-grow";
    Encoge encoge: f32 = 1.0, false true "flex-shrink";
    BaseFlex base_flex: L = L::Auto, false true "flex-basis";
    Orden orden: i32 = 0, false true "order";
    HuecoY hueco_y: L = L::Px(0.0), false true "row-gap";
    HuecoX hueco_x: L = L::Px(0.0), false true "column-gap";
    Columnas columnas: Pistas = Pistas::default(), false true "grid-template-columns";
    Filas filas: Pistas = Pistas::default(), false true "grid-template-rows";
    AreasR areas: Areas = Areas::default(), false true "grid-template-areas";
    ColAuto col_auto: Pistas = Pistas::default(), false true "grid-auto-columns";
    FilaAuto fila_auto: Pistas = Pistas::default(), false true "grid-auto-rows";
    FlujoG flujo_g: FlujoGrid = FlujoGrid::Fila, false true "grid-auto-flow";
    ColIni col_ini: Raya = Raya::Auto, false true "grid-column-start";
    ColFin col_fin: Raya = Raya::Auto, false true "grid-column-end";
    FilaIni fila_ini: Raya = Raya::Auto, false true "grid-row-start";
    FilaFin fila_fin: Raya = Raya::Auto, false true "grid-row-end";
    FondoColor fondo: Color = 0, false false "background-color";
    FondoImg fondo_img: Rc<[Img]> = rc(&[]), false false "background-image";
    FondoPos fondo_pos: Rc<[Par]> = rc(&[Par(L::Pct(0.0), L::Pct(0.0))]), false false "background-position";
    FondoTam fondo_tam: Rc<[Tam]> = rc(&[Tam::Auto]), false false "background-size";
    FondoRep fondo_rep: Rc<[Repite]> = rc(&[Repite(0, 0)]), false false "background-repeat";
    FondoFijo fondo_fijo: Rc<[bool]> = rc(&[false]), false false "background-attachment";
    FondoClip fondo_clip: Rc<[Caja]> = rc(&[Caja::Borde]), false false "background-clip";
    FondoOrigen fondo_origen: Rc<[Caja]> = rc(&[Caja::Relleno]), false false "background-origin";
    SombraC sombra: Rc<[Sombra]> = rc(&[]), false false "box-shadow";
    Opacidad opacidad: f32 = 1.0, false false "opacity";
    Transforma transforma: Tfs = Tfs::default(), false false "transform";
    Traslada traslada: Tfs = Tfs::default(), false false "translate";
    Rota rota: Tfs = Tfs::default(), false false "rotate";
    Escalado escalado: Tfs = Tfs::default(), false false "scale";
    OrigenT origen_t: Par = Par(L::Pct(0.5), L::Pct(0.5)), false false "transform-origin";
    FiltroR filtro: Filtros = Filtros::default(), false false "filter";
    Cristal cristal: Filtros = Filtros::default(), false false "backdrop-filter";
    MezclaR mezcla_m: Mezcla = Mezcla(Modo::Encima), false false "mix-blend-mode";
    Aisla aisla: bool = false, false false "isolation";
    AnchoContorno ancho_contorno: f32 = 3.0, false false "outline-width";
    EstContorno est_contorno: EstiloBorde = EstiloBorde::Nada, false false "outline-style";
    ColContorno col_contorno: Color = ACTUAL, false false "outline-color";
    SepContorno sep_contorno: f32 = 0.0, false false "outline-offset";
    RayadoR rayado: Rayado = Rayado(0), false false "text-decoration-line";
    ColRayado col_rayado: Color = ACTUAL, false false "text-decoration-color";
    EstRayado est_rayado: EstiloBorde = EstiloBorde::Liso, false false "text-decoration-style";
    GrosorRayado grosor_rayado: L = L::Auto, false false "text-decoration-thickness";
    SepRayado sep_rayado: L = L::Auto, true false "text-underline-offset";
    PuntosT puntos: Puntos = Puntos(false), false true "text-overflow";
    AlineaV alinea_v: Sube = Sube::V(Vertical::Base), false true "vertical-align";
    ContenidoR contenido: Contenido = Contenido::Normal, false true "content";
    Proporcion proporcion: Option<f32> = None, false true "aspect-ratio";
    AjusteR ajuste: Ajuste = Ajuste::Llena, false false "object-fit";
    PosObjeto pos_objeto: Par = Par(L::Pct(0.5), L::Pct(0.5)), false false "object-position";
    EstiraR estira: Estira = Estira::No, false false "resize";
    CorteR corte: Corte = Corte::No, false false "clip-path";
    MascaraR mascara: Rc<[Img]> = rc(&[]), false false "mask-image";
    ContReset cont_reset: Contadores = Contadores::default(), false true "counter-reset";
    ContMas cont_mas: Contadores = Contadores::default(), false true "counter-increment";
    AparienciaR apariencia: Apariencia = Apariencia::Auto, false true "appearance";
    Lineas lineas: i32 = 0, false true "-webkit-line-clamp";
    ColumnasT columnas_t: i32 = 0, false true "column-count";
    MuevePagina suave: bool = false, false false "scroll-behavior";
    AnchoBarra ancho_barra: Rc<str> = "auto".into(), false false "scrollbar-width";
    ColorParada color_parada: Color = NEGRO, false false "stop-color";
    OpParada op_parada: f32 = 1.0, false false "stop-opacity";
    ImagenPix pixeles: Rc<str> = "auto".into(), true false "image-rendering";
    TrProp tr_prop: Rc<[Rc<str>]> = rc(&["all".into()]), false false "transition-property";
    TrDur tr_dur: Rc<[f32]> = rc(&[0.0]), false false "transition-duration";
    TrRet tr_ret: Rc<[f32]> = rc(&[0.0]), false false "transition-delay";
    TrCurva tr_curva: Rc<[Curva]> = rc(&[Curva::Bez(0.25, 0.1, 0.25, 1.0)]), false false "transition-timing-function";
    AnNombre an_nombre: Rc<[Rc<str>]> = rc(&[]), false false "animation-name";
    AnDur an_dur: Rc<[f32]> = rc(&[0.0]), false false "animation-duration";
    AnRet an_ret: Rc<[f32]> = rc(&[0.0]), false false "animation-delay";
    AnCurva an_curva: Rc<[Curva]> = rc(&[Curva::Bez(0.25, 0.1, 0.25, 1.0)]), false false "animation-timing-function";
    AnVeces an_veces: Rc<[f32]> = rc(&[1.0]), false false "animation-iteration-count";
    AnSentido an_sentido: Rc<[Sentido]> = rc(&[Sentido::Normal]), false false "animation-direction";
    AnRellena an_rellena: Rc<[Rellena]> = rc(&[Rellena::No]), false false "animation-fill-mode";
    AnPausa an_pausa: Rc<[bool]> = rc(&[false]), false false "animation-play-state";
}
impl Estilo {
    pub fn col(&self, c: Color) -> Color { if c == ACTUAL { self.color } else { c } }
    pub fn bordes(&self) -> [f32; 4] {
        let f = |w: f32, e: EstiloBorde| if matches!(e, EstiloBorde::Nada | EstiloBorde::Oculto) { 0.0 } else if w > 0.0 && w < 1.0 { 1.0 } else { w.suelo() };
        [f(self.bor_arriba, self.est_arriba), f(self.bor_derecha, self.est_derecha), f(self.bor_abajo, self.est_abajo), f(self.bor_izquierda, self.est_izquierda)]
    }
    pub fn fuera(&self) -> bool { matches!(self.posicion, Posicion::Absoluta | Posicion::Fija) }
    pub fn pegada(&self) -> bool { matches!(self.posicion, Posicion::Pegada | Posicion::PegadaW) }
    pub fn con_tf(&self) -> bool { !(self.transforma.0.is_empty() && self.traslada.0.is_empty() && self.rota.0.is_empty() && self.escalado.0.is_empty()) }
    /// Si encierra a sus hijos con posición (para `position: absolute`).
    pub fn encierra(&self) -> bool { self.posicion != Posicion::Normal || self.con_tf() || !self.filtro.0.is_empty() || !self.cristal.0.is_empty() }
    /// Si pinta sus hijos en un montón aparte.
    pub fn aparte(&self) -> bool { self.opacidad < 1.0 || self.con_tf() || !self.filtro.0.is_empty() || !self.cristal.0.is_empty() || self.z.is_some() && self.posicion != Posicion::Normal || matches!(self.posicion, Posicion::Fija) || self.pegada() || self.mezcla_m.0 != Modo::Encima || self.aisla || self.corte != Corte::No || !self.mascara.is_empty() }
    pub fn mueve_x(&self) -> bool { matches!(self.desborda_x, Desborda::Auto | Desborda::Mueve | Desborda::Encima) }
    pub fn mueve_y(&self) -> bool { matches!(self.desborda_y, Desborda::Auto | Desborda::Mueve | Desborda::Encima) }
    pub fn recorta(&self) -> bool { self.desborda_x != Desborda::Visible || self.desborda_y != Desborda::Visible }
    pub fn oculto(&self) -> bool { matches!(self.desborda_y, Desborda::Oculto | Desborda::Auto | Desborda::Mueve | Desborda::Encima) || matches!(self.desborda_x, Desborda::Oculto | Desborda::Auto | Desborda::Mueve | Desborda::Encima) }
}

// ---------- abreviadas ----------
fn id(s: &str) -> Tok { Tok::Id(s.into()) }
fn es(t: &[Tok], s: &str) -> bool { matches!(t, [Tok::Id(n)] if n.eq_ignore_ascii_case(s)) }
const CX: Cx = Cx { em: 16.0, rem: 16.0, vw: 1000.0, vh: 1000.0, lh: 16.0, color: NEGRO };
fn lados(t: &[Tok]) -> Option<[&[Tok]; 4]> {
    let v = parte(t, Tok::Esp);
    let a = *v.first()?;
    let b = *v.get(1).unwrap_or(&a);
    let c = *v.get(2).unwrap_or(&a);
    Some([a, b, c, *v.get(3).unwrap_or(&b)])
}
/// Convierte una declaración en propiedades sueltas.
pub fn expande(n: &str, t: &[Tok], f: &mut dyn FnMut(P, &[Tok])) {
    let n = n.strip_prefix("-webkit-").filter(|x| !matches!(*x, "text-fill-color" | "line-clamp" | "box-orient" | "text-stroke")).or(n.strip_prefix("-moz-")).unwrap_or(n);
    let global = matches!(t, [Tok::Id(x)] if matches!(&**x, "inherit" | "initial" | "unset" | "revert"));
    let varias = |f: &mut dyn FnMut(P, &[Tok]), ps: &[P], t: &[Tok]| for p in ps { f(*p, t) };
    let bordes = [[P::BorArriba, P::EstArriba, P::ColArriba], [P::BorDerecha, P::EstDerecha, P::ColDerecha], [P::BorAbajo, P::EstAbajo, P::ColAbajo], [P::BorIzquierda, P::EstIzquierda, P::ColIzquierda]];
    // las lógicas (inline, block) son las de siempre: solo se escribe de izquierda a derecha
    let cuatro = |f: &mut dyn FnMut(P, &[Tok]), ps: [P; 4]| if global { varias(f, &ps, t) } else if let Some(l) = lados(t) { for i in 0..4 { f(ps[i], l[i]) } };
    let dos = |f: &mut dyn FnMut(P, &[Tok]), a: P, b: P| {
        let v = parte(t, Tok::Esp);
        if let Some(x) = v.first() {
            f(a, x);
            f(b, v.get(1).unwrap_or(x));
        }
    };
    match n {
        "margin" => cuatro(f, [P::MarArriba, P::MarDerecha, P::MarAbajo, P::MarIzquierda]),
        "padding" => cuatro(f, [P::RelArriba, P::RelDerecha, P::RelAbajo, P::RelIzquierda]),
        "inset" => cuatro(f, [P::Arriba, P::Derecha, P::Abajo, P::Izquierda]),
        "border-width" => cuatro(f, bordes.map(|b| b[0])),
        "border-style" => cuatro(f, bordes.map(|b| b[1])),
        "border-color" => cuatro(f, bordes.map(|b| b[2])),
        "border-radius" => {
            let v = parte(t, Tok::Barra);
            if let Some(l) = v.first().and_then(|t| lados(t)) {
                for (i, p) in [P::Rad0, P::Rad1, P::Rad2, P::Rad3].into_iter().enumerate() {
                    f(p, l[i]);
                }
            }
        }
        "margin-inline" => dos(f, P::MarIzquierda, P::MarDerecha),
        "margin-block" => dos(f, P::MarArriba, P::MarAbajo),
        "padding-inline" => dos(f, P::RelIzquierda, P::RelDerecha),
        "padding-block" => dos(f, P::RelArriba, P::RelAbajo),
        "inset-inline" => dos(f, P::Izquierda, P::Derecha),
        "inset-block" => dos(f, P::Arriba, P::Abajo),
        "margin-inline-start" | "margin-start" => f(P::MarIzquierda, t),
        "margin-inline-end" | "margin-end" => f(P::MarDerecha, t),
        "margin-block-start" => f(P::MarArriba, t),
        "margin-block-end" => f(P::MarAbajo, t),
        "padding-inline-start" => f(P::RelIzquierda, t),
        "padding-inline-end" => f(P::RelDerecha, t),
        "padding-block-start" => f(P::RelArriba, t),
        "padding-block-end" => f(P::RelAbajo, t),
        "inset-inline-start" => f(P::Izquierda, t),
        "inset-inline-end" => f(P::Derecha, t),
        "inline-size" => f(P::Ancho, t),
        "block-size" => f(P::Alto_, t),
        "min-inline-size" => f(P::MinAncho, t),
        "max-inline-size" => f(P::MaxAncho, t),
        "border" | "border-top" | "border-right" | "border-bottom" | "border-left" | "border-inline-start" | "border-inline-end" | "border-block-start" | "border-block-end" | "border-inline" | "border-block" | "outline" => {
            let (mut w, mut e, mut c): (Vec<Tok>, Vec<Tok>, Vec<Tok>) = (alloc::vec![id("medium")], alloc::vec![id("none")], alloc::vec![id("currentcolor")]);
            for x in parte(t, Tok::Esp) {
                if global {
                    (w, e, c) = (x.to_vec(), x.to_vec(), x.to_vec());
                } else if EstiloBorde::de(x, &CX).is_some() {
                    e = x.to_vec();
                } else if color(x, &CX).is_some() {
                    c = x.to_vec();
                } else if f32::de(x, &CX).is_some() {
                    w = x.to_vec();
                }
            }
            if n == "outline" {
                f(P::AnchoContorno, &w);
                f(P::EstContorno, &e);
                f(P::ColContorno, &c);
                return;
            }
            let q: &[usize] = match n {
                "border" => &[0, 1, 2, 3],
                "border-top" | "border-block-start" => &[0],
                "border-right" | "border-inline-end" => &[1],
                "border-bottom" | "border-block-end" => &[2],
                "border-inline" => &[1, 3],
                "border-block" => &[0, 2],
                _ => &[3],
            };
            for i in q {
                f(bordes[*i][0], &w);
                f(bordes[*i][1], &e);
                f(bordes[*i][2], &c);
            }
            if n == "border" {
                f(P::BordeImg, &[id("none")]);
            }
        }
        "background" => {
            let ps = [P::FondoImg, P::FondoPos, P::FondoTam, P::FondoRep, P::FondoFijo, P::FondoOrigen, P::FondoClip];
            if global {
                f(P::FondoColor, t);
                return varias(f, &ps, t);
            }
            let mut r: [Vec<Tok>; 7] = Default::default();
            let mut col = alloc::vec![id("transparent")];
            for (k, capa) in parte(t, Tok::Coma).into_iter().enumerate() {
                let mut d: [Vec<Tok>; 7] = [alloc::vec![id("none")], alloc::vec![Tok::Pct(0.0), Tok::Esp, Tok::Pct(0.0)], alloc::vec![id("auto")], alloc::vec![id("repeat")], alloc::vec![id("scroll")], alloc::vec![id("padding-box")], alloc::vec![id("border-box")]];
                let mut barra = false;
                let (mut pos, mut tam, mut rep): (Vec<Tok>, Vec<Tok>, Vec<Tok>) = Default::default();
                let mut cajas = 0;
                let sep: Vec<Tok> = capa.iter().flat_map(|x| if *x == Tok::Barra { alloc::vec![Tok::Esp, Tok::Barra, Tok::Esp] } else { alloc::vec![x.clone()] }).collect();
                for x in parte(&sep, Tok::Esp) {
                    if let [Tok::Barra] = x {
                        barra = true;
                    } else if Img::de(x, &CX).is_some() {
                        d[0] = x.to_vec();
                    } else if let Some(c) = Caja::de(x, &CX) {
                        if cajas == 0 && c != Caja::Texto {
                            d[5] = x.to_vec();
                        }
                        d[6] = x.to_vec();
                        cajas += 1;
                    } else if Repite::de(x, &CX).is_some() {
                        rep.extend_from_slice(x);
                        rep.push(Tok::Esp);
                    } else if es(x, "fixed") || es(x, "scroll") || es(x, "local") {
                        d[4] = x.to_vec();
                    } else if color(x, &CX).is_some() {
                        col = x.to_vec();
                    } else if barra {
                        tam.extend_from_slice(x);
                        tam.push(Tok::Esp);
                    } else {
                        pos.extend_from_slice(x);
                        pos.push(Tok::Esp);
                    }
                }
                for (i, v) in [(1, pos), (2, tam), (3, rep)] {
                    if !v.is_empty() {
                        d[i] = recorta(&v).to_vec();
                    }
                }
                for (a, b) in r.iter_mut().zip(d) {
                    if k > 0 {
                        a.push(Tok::Coma);
                    }
                    a.extend(b);
                }
            }
            f(P::FondoColor, &col);
            for (p, v) in ps.iter().zip(&r) {
                f(*p, v);
            }
        }
        "font" => {
            let v = parte(t, Tok::Esp);
            if v.len() < 2 {
                return;
            }
            let (mut ini, mut k) = (Vec::new(), 0);
            for (i, x) in v.iter().enumerate() {
                if matches!(x[0], Tok::Dim(..) | Tok::Pct(_) | Tok::Fun(_)) || matches!(&x[0], Tok::Id(n) if matches!(&**n, "small" | "medium" | "large" | "smaller" | "larger" | "x-large" | "xx-large" | "x-small" | "xx-small")) {
                    k = i;
                    break;
                }
                ini.push(*x);
            }
            f(P::PesoLetra, &[id("normal")]);
            f(P::Cursiva, &[id("normal")]);
            for x in ini {
                if es(x, "italic") || es(x, "oblique") {
                    f(P::Cursiva, x);
                } else if !es(x, "normal") && Peso::de(x, &CX).is_some() {
                    f(P::PesoLetra, x);
                }
            }
            // tamaño[/alto] familias: puede venir todo pegado a la barra
            let mut resto: Vec<Tok> = Vec::new();
            for x in &v[k..] {
                resto.extend_from_slice(x);
                resto.push(Tok::Esp);
            }
            let b = resto.iter().position(|x| *x == Tok::Barra);
            let tam = parte(&resto[..b.unwrap_or(resto.len())], Tok::Esp);
            let Some(x) = tam.first() else { return };
            f(P::TamLetra, x);
            let largo = x.len();
            let fam = match b {
                Some(b) => {
                    let w = recorta(&resto[b + 1..]);
                    let h = parte(w, Tok::Esp);
                    let Some(h) = h.first() else { return };
                    f(P::AltoLinea, h);
                    recorta(&w[h.len()..])
                }
                None => {
                    f(P::AltoLinea, &[id("normal")]);
                    recorta(&resto[largo..])
                }
            };
            if !fam.is_empty() {
                f(P::Familia, fam);
            }
        }
        "flex" => {
            let v = parte(t, Tok::Esp);
            let (g, s, b): (Tok, Tok, Vec<Tok>) = if es(t, "none") {
                (Tok::Num(0.0), Tok::Num(0.0), alloc::vec![id("auto")])
            } else if es(t, "auto") {
                (Tok::Num(1.0), Tok::Num(1.0), alloc::vec![id("auto")])
            } else if es(t, "initial") {
                (Tok::Num(0.0), Tok::Num(1.0), alloc::vec![id("auto")])
            } else {
                let mut nums = Vec::new();
                let mut b = None;
                for x in v {
                    match x {
                        [Tok::Num(n)] if nums.len() < 2 => nums.push(*n),
                        x => b = Some(x.to_vec()),
                    }
                }
                let hay = !nums.is_empty();
                (Tok::Num(*nums.first().unwrap_or(&1.0)), Tok::Num(*nums.get(1).unwrap_or(&1.0)), b.unwrap_or(if hay { alloc::vec![Tok::Pct(0.0)] } else { alloc::vec![id("auto")] }))
            };
            f(P::Crece, &[g]);
            f(P::Encoge, &[s]);
            f(P::BaseFlex, &b);
        }
        "flex-flow" => for x in parte(t, Tok::Esp) {
            f(if Direccion::de(x, &CX).is_some() { P::DirFlex } else { P::EnvuelveR }, x);
        },
        "gap" | "grid-gap" => dos(f, P::HuecoY, P::HuecoX),
        "grid-row-gap" => f(P::HuecoY, t),
        "grid-column-gap" => f(P::HuecoX, t),
        "place-content" => dos(f, P::ReparteY, P::ReparteX),
        "place-items" => dos(f, P::AlineaHijos, P::JustoHijos),
        "place-self" => dos(f, P::AlineaYo, P::JustoYo),
        "overflow" => dos(f, P::DesbordaX, P::DesbordaY),
        "grid-column" | "grid-row" => {
            let v = parte(t, Tok::Barra);
            let (a, b) = if n == "grid-column" { (P::ColIni, P::ColFin) } else { (P::FilaIni, P::FilaFin) };
            if let Some(x) = v.first() {
                f(a, x);
                f(b, v.get(1).copied().unwrap_or(if matches!(x, [Tok::Id(n)] if &**n != "auto") { x } else { &x[..0] }));
                if v.len() < 2 && !matches!(x, [Tok::Id(n)] if &**n != "auto") {
                    f(b, &[id("auto")]);
                }
            }
        }
        "grid-area" => {
            let v = parte(t, Tok::Barra);
            let au = [id("auto")];
            let g = |i: usize, de: usize| v.get(i).copied().or_else(|| v.get(de).copied().filter(|x| matches!(x, [Tok::Id(n)] if &**n != "auto")));
            for (i, p, de) in [(0, P::FilaIni, 0), (1, P::ColIni, 0), (2, P::FilaFin, 0), (3, P::ColFin, if v.len() > 1 { 1 } else { 0 })] {
                f(p, g(i, de).unwrap_or(&au));
            }
        }
        "grid-template" | "grid" => {
            let v = parte(t, Tok::Barra);
            if t.iter().any(|x| matches!(x, Tok::Txt(_))) {
                // "a b" 40px "c d" / 1fr 2fr
                let mut filas: Vec<Tok> = Vec::new();
                let mut ultima = false;
                for x in parte(v[0], Tok::Esp) {
                    if let [Tok::Txt(_)] = x {
                        if ultima {
                            filas.extend([id("auto"), Tok::Esp]);
                        }
                        ultima = true;
                    } else {
                        filas.extend_from_slice(x);
                        filas.push(Tok::Esp);
                        ultima = false;
                    }
                }
                if ultima {
                    filas.push(id("auto"));
                }
                f(P::AreasR, v[0]);
                f(P::Filas, recorta(&filas));
            } else if let Some(x) = v.first() {
                f(P::Filas, x);
            }
            if let Some(x) = v.get(1) {
                f(P::Columnas, x);
            }
        }
        "list-style" => for x in parte(t, Tok::Esp) {
            if es(x, "inside") || es(x, "outside") {
                f(P::PosLista, x);
            } else {
                f(P::TipoLista, x);
            }
        },
        "text-decoration" => {
            f(P::RayadoR, t);
            f(P::EstRayado, &[id("solid")]);
            f(P::ColRayado, &[id("currentcolor")]);
            for x in parte(t, Tok::Esp) {
                if Rayado::de(x, &CX).is_some_and(|r| r.0 != 0) || es(x, "none") {
                } else if EstiloBorde::de(x, &CX).is_some() {
                    f(P::EstRayado, x);
                } else if color(x, &CX).is_some() {
                    f(P::ColRayado, x);
                } else {
                    f(P::GrosorRayado, x);
                }
            }
        }
        "transition" | "animation" => {
            let tr = n == "transition";
            let mut r: [Vec<Tok>; 8] = Default::default();
            for (k, capa) in parte(t, Tok::Coma).into_iter().enumerate() {
                let mut d: [Vec<Tok>; 8] = [alloc::vec![id(if tr { "all" } else { "none" })], alloc::vec![Tok::Num(0.0)], alloc::vec![Tok::Num(0.0)], alloc::vec![id("ease")], alloc::vec![Tok::Num(1.0)], alloc::vec![id("normal")], alloc::vec![id("none")], alloc::vec![id("running")]];
                let mut tiempos = 0;
                for x in parte(capa, Tok::Esp) {
                    let i = if matches!(x[0], Tok::Dim(_, Uni::S | Uni::Ms)) || matches!(&x[0], Tok::Fun(f) if &**f == "calc") {
                        tiempos += 1;
                        tiempos
                    } else if Curva::de(x, &CX).is_some() {
                        3
                    } else if tr {
                        0
                    } else if matches!(x[0], Tok::Num(_)) || es(x, "infinite") {
                        4
                    } else if Sentido::de(x, &CX).is_some() {
                        5
                    } else if Rellena::de(x, &CX).is_some_and(|r| r != Rellena::No) {
                        6
                    } else if es(x, "paused") || es(x, "running") {
                        7
                    } else {
                        0
                    };
                    d[i.min(7)] = x.to_vec();
                }
                for (a, b) in r.iter_mut().zip(d) {
                    if k > 0 {
                        a.push(Tok::Coma);
                    }
                    a.extend(b);
                }
            }
            let ps: &[P] = if tr { &[P::TrProp, P::TrDur, P::TrRet, P::TrCurva] } else { &[P::AnNombre, P::AnDur, P::AnRet, P::AnCurva, P::AnVeces, P::AnSentido, P::AnRellena, P::AnPausa] };
            for (p, v) in ps.iter().zip(&r) {
                f(*p, v);
            }
        }
        "mask" => for x in parte(t, Tok::Esp) {
            if Img::de(x, &CX).is_some() {
                f(P::MascaraR, x);
            }
        },
        "word-wrap" => f(P::ParteL, t),
        "columns" => if let Some(x) = parte(t, Tok::Esp).into_iter().find(|x| matches!(x[0], Tok::Num(_))) { f(P::ColumnasT, x) },
        "font-variant-caps" => f(P::Versalitas, t),
        "border-image" => f(P::BordeImg, parte(t, Tok::Esp).into_iter().find(|x| Img::de(x, &CX).is_some()).unwrap_or(t)),
        "background-position-x" | "background-position-y" | "text-wrap" => {}
        _ => if let Some(p) = P::de(n) { f(p, t) },
    }
}
