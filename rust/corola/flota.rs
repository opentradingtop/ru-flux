//! Lo que se abre por encima de la página: listas de <select>, calendario, hora y colores.
use crate::arma::*;
use crate::base::*;
use crate::camino::*;
use crate::caja::etiqueta_opcion;
use crate::doc::*;
use crate::dom::*;
use crate::pinta::*;
use crate::props::hexa;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
struct Fila {
    o: Id,
    t: String,
    grupo: bool,
    off: bool,
}
#[derive(Clone, Debug, PartialEq)]
enum Que {
    Lista { f: Vec<Fila>, sel: usize, desp: f32 },
    /// Mes que se ve y fecha elegida; con hora si el campo la lleva.
    Fecha { a: i32, m: i32, dia: Option<(i32, i32, i32)>, hora: Option<(i32, i32)>, mes: bool },
    Hora { h: i32, m: i32 },
    /// Tono (0..360), saturación y brillo (0..1).
    Color { h: f32, s: f32, v: f32, coge: u8 },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Flota {
    pub n: Id,
    pub r: Caj,
    q: Que,
    raton: (f32, f32),
}
const ALTO: f32 = 26.0;
const PAPEL: Color = 0xff24_2830;
const BORDE: Color = 0xff43_4a57;
const TINTA: Color = 0xffee_f1f6;
const TENUE: Color = 0xff93_9cab;
const ELEGIDO_C: Color = 0xff3b_82f6;
const MESES: [[&str; 3]; 12] = [
    ["Enero", "January", "Januar"], ["Febrero", "February", "Februar"], ["Marzo", "March", "März"], ["Abril", "April", "April"],
    ["Mayo", "May", "Mai"], ["Junio", "June", "Juni"], ["Julio", "July", "Juli"], ["Agosto", "August", "August"],
    ["Septiembre", "September", "September"], ["Octubre", "October", "Oktober"], ["Noviembre", "November", "November"], ["Diciembre", "December", "Dezember"],
];
const DIAS: [[&str; 3]; 7] = [["L", "Mo", "Mo"], ["M", "Tu", "Di"], ["X", "We", "Mi"], ["J", "Th", "Do"], ["V", "Fr", "Fr"], ["S", "Sa", "Sa"], ["D", "Su", "So"]];
fn dias_mes(a: i32, m: i32) -> i32 {
    match m {
        2 => if a % 4 == 0 && a % 100 != 0 || a % 400 == 0 { 29 } else { 28 },
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
/// Día de la semana, con el lunes como 0.
fn semana(a: i32, m: i32, d: i32) -> i32 {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { a - 1 } else { a };
    (y + y / 4 - y / 100 + y / 400 + t[(m - 1) as usize] + d + 6).rem_euclid(7)
}
fn hsv(h: f32, s: f32, v: f32) -> Color {
    let f = |n: f32| {
        let k = (n + h / 60.0) % 6.0;
        (v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0
    };
    rgba(f(5.0), f(3.0), f(1.0), 1.0)
}
fn a_hsv(c: Color) -> (f32, f32, f32) {
    let (r, g, b) = ((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let (x, n) = (r.max(g).max(b), r.min(g).min(b));
    let d = x - n;
    let h = if d <= 0.0 { 0.0 } else if x == r { 60.0 * ((g - b) / d) } else if x == g { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) };
    (if h < 0.0 { h + 360.0 } else { h }, if x > 0.0 { d / x } else { 0.0 }, x)
}
/// Nada, gastado, valor cambiado (y sigue abierto), valor decidido (y se cierra).
pub const F_NADA: u32 = 0;
pub const F_GASTA: u32 = 1;
pub const F_CAMBIA: u32 = 2;
pub const F_DECIDE: u32 = 3;
impl Documento {
    /// Abre lo que toque para el campo `n`. `hoy`: año, mes, día, hora y minuto.
    pub fn abre_flota(&mut self, n: Id, hoy: [i32; 5]) -> bool {
        self.al_dia();
        let c = self.rect(n);
        let v = self.d.valor(n);
        let num = |s: Option<&str>| s.and_then(|s| s.trim().parse::<i32>().ok());
        let hora = |s: &str| {
            let mut p = s.split(':');
            Some((num(p.next())?, num(p.next())?))
        };
        let tipo = self.d.tipo_campo(n).to_ascii_lowercase();
        let (q, w, h) = match &*tipo {
            "select" => {
                let mut f = Vec::new();
                let mut j = self.d.sigue(n, n);
                while j != 0 {
                    if self.d.es(j, OPTGROUP) {
                        f.push(Fila { o: j, t: self.d.attr(j, LABEL).map_or(String::new(), |l| l[..].into()), grupo: true, off: true });
                    } else if self.d.es(j, OPTION) && !self.d.tiene(j, HIDDEN) {
                        f.push(Fila { o: j, t: etiqueta_opcion(&self.d, j), grupo: false, off: self.d.desactivado(j) });
                    }
                    j = self.d.sigue(j, n);
                }
                if f.is_empty() {
                    return false;
                }
                let e = self.d.elegida(n);
                let sel = f.iter().position(|x| x.o == e).unwrap_or(usize::MAX);
                let cara = self.fu.cara(&letra(), 400, false);
                let ancho = f.iter().map(|x| self.fu.ancho(&cara, &x.t, 13.0, 0.0)).fold(0.0f32, f32::max) + 40.0;
                let h = f.len() as f32 * ALTO + 8.0;
                (Que::Lista { f, sel, desp: 0.0 }, ancho.max(c.w).min(self.w - 8.0), h)
            }
            "date" | "datetime-local" | "month" => {
                let (f, h) = v.split_once('T').map_or((&v[..], None), |(a, b)| (a, hora(b)));
                let mut p = f.split('-');
                let (a, m, d) = (num(p.next()), num(p.next()), num(p.next()));
                let dia = if let (Some(a), Some(m)) = (a, m) { Some((a, m.clamp(1, 12), d.unwrap_or(1))) } else { None };
                let hora = if tipo == "datetime-local" { Some(h.unwrap_or((hoy[3], hoy[4]))) } else { None };
                (Que::Fecha { a: dia.map_or(hoy[0], |d| d.0), m: dia.map_or(hoy[1], |d| d.1), dia, hora, mes: tipo == "month" }, 232.0, if tipo == "month" { 150.0 } else if hora.is_some() { 262.0 } else { 226.0 })
            }
            "time" => {
                let (h, m) = hora(&v).unwrap_or((hoy[3], hoy[4]));
                (Que::Hora { h, m }, 150.0, 96.0)
            }
            "color" => {
                let (h, s, x) = a_hsv(hexa(v.trim_start_matches('#')).unwrap_or(0xff00_0000));
                (Que::Color { h, s, v: x, coge: 0 }, 220.0, 206.0)
            }
            _ => return false,
        };
        let max = self.h - 8.0;
        let h = h.min(max);
        // debajo si cabe; si no, donde haya más sitio
        let (abajo, arriba) = (self.h - (c.y + c.h) - 6.0, c.y - 6.0);
        let (y, h) = if h <= abajo { (c.y + c.h + 2.0, h) } else if h <= arriba { (c.y - h - 2.0, h) } else if abajo >= arriba && abajo > 120.0 { (c.y + c.h + 2.0, abajo) } else if arriba > 120.0 { (4.0, arriba) } else { (4.0, h) };
        let x = c.x.min(self.w - w - 4.0).max(4.0);
        let mut f = Flota { n, r: Caj::n(x.redondo(), y.redondo(), w.redondo(), h.redondo()), q, raton: (-1.0, -1.0) };
        if let Que::Lista { sel, desp, f: v } = &mut f.q && *sel < v.len() {
            let tope = (v.len() as f32 * ALTO + 8.0 - h).max(0.0);
            *desp = (*sel as f32 * ALTO - h / 2.0).clamp(0.0, tope);
        }
        self.flota = Some(f);
        self.sucio = true;
        true
    }
    pub fn cierra_flota(&mut self) {
        if self.flota.take().is_some() {
            self.sucio = true;
        }
    }
    fn valor_flota(&mut self, f: &Flota) {
        let v = match &f.q {
            Que::Lista { f: v, sel, .. } => {
                if let Some(x) = v.get(*sel) {
                    let o = x.o;
                    self.d.elige(f.n, o);
                }
                return;
            }
            Que::Fecha { dia: Some((a, m, _)), mes: true, .. } => alloc::format!("{a:04}-{m:02}"),
            Que::Fecha { dia: Some((a, m, d)), hora, .. } => alloc::format!("{a:04}-{m:02}-{d:02}{}", hora.map_or(String::new(), |(h, m)| alloc::format!("T{h:02}:{m:02}"))),
            Que::Fecha { .. } => String::new(),
            Que::Hora { h, m } => alloc::format!("{h:02}:{m:02}"),
            Que::Color { h, s, v, .. } => alloc::format!("#{:06x}", hsv(*h, *s, *v) & 0xff_ffff),
        };
        self.d.pon_valor(f.n, &v);
    }
    /// Ratón: `fase` 0 mueve, 1 pulsa, 2 suelta, 3 rueda (en `dy`).
    pub fn flota_raton(&mut self, x: f32, y: f32, fase: u32, dy: f32) -> u32 {
        let Some(mut f) = self.flota.take() else { return F_NADA };
        let dentro = f.r.dentro(x, y);
        let (px, py) = (x - f.r.x, y - f.r.y);
        let r = f.r;
        f.raton = (px, py);
        let mut sal = if dentro { F_GASTA } else { F_NADA };
        let vuelta = |v: i32, n: i32| v.rem_euclid(n);
        match &mut f.q {
            Que::Lista { f: v, sel, desp } => {
                let tope = (v.len() as f32 * ALTO + 8.0 - r.h).max(0.0);
                if fase == 3 {
                    *desp = (*desp + dy).clamp(0.0, tope);
                }
                let k = ((py + *desp - 4.0) / ALTO).suelo();
                if dentro && k >= 0.0 && (k as usize) < v.len() && !v[k as usize].off {
                    if fase == 2 {
                        *sel = k as usize;
                        sal = F_DECIDE;
                    }
                }
            }
            Que::Fecha { a, m, dia, hora, mes } => {
                if fase == 1 && dentro {
                    let paso = if *mes { 12 } else { 1 };
                    let mut n = *a * 12 + *m - 1;
                    if py < 30.0 {
                        if px < 34.0 {
                            n -= paso;
                        } else if px > r.w - 34.0 {
                            n += paso;
                        }
                        (*a, *m) = (n.div_euclid(12), n.rem_euclid(12) + 1);
                    } else if *mes {
                        let k = ((py - 34.0) / 28.0) as i32 * 3 + (px / (r.w / 3.0)) as i32;
                        if (0..12).contains(&k) {
                            *dia = Some((*a, k + 1, 1));
                            sal = F_DECIDE;
                        }
                    } else if py > 52.0 && py < 52.0 + 6.0 * 28.0 {
                        let d = ((py - 52.0) / 28.0) as i32 * 7 + ((px - 4.0) / 32.0).clamp(0.0, 6.0) as i32 - semana(*a, *m, 1) + 1;
                        if d >= 1 && d <= dias_mes(*a, *m) {
                            *dia = Some((*a, *m, d));
                            sal = if hora.is_some() { F_CAMBIA } else { F_DECIDE };
                        }
                    } else if let Some((h, mi)) = hora && py > 220.0 {
                        match (px / (r.w / 5.0)) as i32 {
                            0 => *h = vuelta(*h - 1, 24),
                            1 => *h = vuelta(*h + 1, 24),
                            3 => *mi = vuelta(*mi - 5, 60),
                            4 => *mi = vuelta(*mi + 5, 60),
                            _ => {}
                        }
                        sal = if dia.is_some() { F_CAMBIA } else { F_GASTA };
                    }
                }
            }
            Que::Hora { h, m } => if dentro && (fase == 1 || fase == 3) {
                let mas = if fase == 3 { if dy < 0.0 { 1 } else { -1 } } else if py < 32.0 { 1 } else if py > 64.0 { -1 } else { 0 };
                if mas != 0 {
                    if px < r.w / 2.0 { *h = vuelta(*h + mas, 24) } else { *m = vuelta(*m + mas, 60) }
                    sal = F_CAMBIA;
                }
            },
            Que::Color { h, s, v, coge } => {
                if fase == 1 && dentro {
                    *coge = if py < 142.0 { 1 } else if py < 166.0 { 2 } else { 3 };
                }
                let k = ((px - 10.0) / (r.w - 20.0)).clamp(0.0, 1.0);
                match *coge {
                    1 if fase < 2 => {
                        *s = k;
                        *v = 1.0 - ((py - 10.0) / 126.0).clamp(0.0, 1.0);
                        sal = F_CAMBIA;
                    }
                    2 if fase < 2 => {
                        *h = k * 359.9;
                        sal = F_CAMBIA;
                    }
                    3 if fase == 1 => {
                        (*h, *s, *v) = a_hsv(MUESTRAS[(k * 9.99) as usize]);
                        sal = F_CAMBIA;
                    }
                    _ => {}
                }
                if fase == 2 {
                    *coge = 0;
                }
            }
        }
        self.sucio = true;
        if sal >= F_CAMBIA {
            self.valor_flota(&f);
        }
        if sal != F_DECIDE && (dentro || fase != 1) {
            self.flota = Some(f);
        }
        sal
    }
    pub fn flota_tecla(&mut self, k: &str) -> u32 {
        let Some(mut f) = self.flota.take() else { return F_NADA };
        self.sucio = true;
        let mut sal = F_GASTA;
        let alto = f.r.h;
        match k {
            "Escape" | "Tab" => return F_GASTA,
            "Enter" | " " => {
                self.valor_flota(&f);
                return F_DECIDE;
            }
            _ => {}
        }
        let (dx, dy) = match k {
            "ArrowLeft" => (-1, 0),
            "ArrowRight" => (1, 0),
            "ArrowUp" => (0, -1),
            "ArrowDown" => (0, 1),
            _ => (0, 0),
        };
        match &mut f.q {
            Que::Lista { f: v, sel, desp } => {
                let n = v.len();
                let mut q = if *sel < n { *sel as i32 } else { -1 };
                let mas = if k == "Home" { q = -1; 1 } else if k == "End" { q = n as i32; -1 } else { dx + dy };
                if mas != 0 {
                    loop {
                        q += mas;
                        if q < 0 || q >= n as i32 {
                            break;
                        }
                        if !v[q as usize].off {
                            *sel = q as usize;
                            break;
                        }
                    }
                } else if k.chars().count() == 1 {
                    let l = k.to_lowercase();
                    let ini = if *sel < n { *sel + 1 } else { 0 };
                    if let Some(j) = (0..n).map(|j| (ini + j) % n).find(|j| !v[*j].off && v[*j].t.to_lowercase().starts_with(&l)) {
                        *sel = j;
                    }
                }
                let y = *sel as f32 * ALTO;
                if *sel < n {
                    *desp = desp.min(y).max(y + ALTO + 8.0 - alto).max(0.0);
                }
                f.raton = (-1.0, -1.0);
            }
            Que::Fecha { a, m, dia, mes, .. } if dx != 0 || dy != 0 => {
                let (mut y, mut n, mut d) = dia.unwrap_or((*a, *m, 1));
                if *mes {
                    let t = y * 12 + n - 1 + dx + dy * 3;
                    (y, n) = (t.div_euclid(12), t.rem_euclid(12) + 1);
                } else {
                    d += dx + dy * 7;
                    if d < 1 {
                        (y, n) = if n == 1 { (y - 1, 12) } else { (y, n - 1) };
                        d += dias_mes(y, n);
                    } else if d > dias_mes(y, n) {
                        d -= dias_mes(y, n);
                        (y, n) = if n == 12 { (y + 1, 1) } else { (y, n + 1) };
                    }
                }
                *dia = Some((y, n, d));
                (*a, *m) = (y, n);
                sal = F_CAMBIA;
            }
            Que::Hora { h, m } => {
                *h = (*h - dy).rem_euclid(24);
                *m = (*m + dx).rem_euclid(60);
                sal = F_CAMBIA;
            }
            _ => {}
        }
        if sal == F_CAMBIA {
            self.valor_flota(&f);
        }
        self.flota = Some(f);
        sal
    }
}
const MUESTRAS: [Color; 10] = [0xff00_0000, 0xffff_ffff, 0xff80_8080, 0xffef_4444, 0xfff9_7316, 0xffea_b308, 0xff22_c55e, 0xff06_b6d4, 0xff3b_82f6, 0xffa8_55f7];
fn letra() -> Rc<[Rc<str>]> { [Rc::from("sans-serif")].into() }
impl Arma<'_> {
    fn rotulo(&mut self, t: &str, x: f32, y: f32, tam: f32, peso: u16, alinea: u8, c: Color) {
        let ca = self.fu.cara(&letra(), peso, false);
        let w = self.fu.ancho(&ca, t, tam, 0.0);
        let x = match alinea {
            1 => x - w / 2.0,
            2 => x - w,
            _ => x,
        };
        self.texto(&ca, t, x.redondo(), y, tam, 0.0, w, Pintura::Color(c));
    }
    fn pico(&mut self, x: f32, y: f32, dx: f32, dy: f32, c: Color) {
        let mut p = Camino::default();
        if dx != 0.0 {
            p.mueve(x - dx * 2.0, y - 4.0);
            p.linea(x + dx * 2.0, y);
            p.linea(x - dx * 2.0, y + 4.0);
        } else {
            p.mueve(x - 4.0, y - dy * 2.0);
            p.linea(x, y + dy * 2.0);
            p.linea(x + 4.0, y - dy * 2.0);
        }
        self.trazo(&p, &Pluma { ancho: 1.6, ..Pluma::default() }, Pintura::Color(c));
    }
    pub fn flotante(&mut self, f: &Flota) {
        let r = f.r;
        self.sombra(r, [8.0; 4], &crate::props::Sombra { x: 0.0, y: 8.0, b: 24.0, e: 0.0, c: 0x8000_0000, dentro: false }, 0x8000_0000);
        self.rect(r, [8.0; 4], Pintura::Color(BORDE));
        self.rect(r.crece(-1.0), [7.0; 4], Pintura::Color(PAPEL));
        let (rx, ry) = f.raton;
        match &f.q {
            Que::Lista { f: v, sel, desp } => {
                self.recorta(r.crece(-1.0), [7.0; 4]);
                for (k, x) in v.iter().enumerate() {
                    let y = r.y + 4.0 + k as f32 * ALTO - desp;
                    if y + ALTO < r.y || y > r.y + r.h {
                        continue;
                    }
                    let enc = !x.off && ry + desp - 4.0 >= k as f32 * ALTO && ry + desp - 4.0 < (k + 1) as f32 * ALTO && rx >= 0.0 && rx < r.w;
                    if k == *sel || enc {
                        self.rect(Caj::n(r.x + 4.0, y, r.w - 8.0, ALTO), [5.0; 4], Pintura::Color(if k == *sel { ELEGIDO_C } else { 0xff35_3b47 }));
                    }
                    self.rotulo(&x.t, r.x + if x.grupo { 10.0 } else { 14.0 }, y + 17.0, 13.0, if x.grupo { 700 } else { 400 }, 0, if x.off { TENUE } else { TINTA });
                }
                let total = v.len() as f32 * ALTO + 8.0;
                if total > r.h + 1.0 {
                    let h = (r.h * r.h / total).max(20.0);
                    self.rect(Caj::n(r.x + r.w - 7.0, r.y + 2.0 + (r.h - 4.0 - h) * desp / (total - r.h), 4.0, h), [2.0; 4], Pintura::Color(0x80ff_ffff));
                }
                self.suelta();
            }
            Que::Fecha { a, m, dia, hora, mes } => {
                let t = if *mes { alloc::format!("{a}") } else { alloc::format!("{} {a}", crate::di(MESES[(*m - 1) as usize])) };
                self.rotulo(&t, r.x + r.w / 2.0, r.y + 21.0, 13.0, 700, 1, TINTA);
                self.pico(r.x + 17.0, r.y + 16.0, -1.0, 0.0, TINTA);
                self.pico(r.x + r.w - 17.0, r.y + 16.0, 1.0, 0.0, TINTA);
                if *mes {
                    for k in 0..12 {
                        let w = r.w / 3.0;
                        let c = Caj::n(r.x + (k % 3) as f32 * w + 3.0, r.y + 34.0 + (k / 3) as f32 * 28.0, w - 6.0, 26.0);
                        let si = dia.is_some_and(|d| d.0 == *a && d.1 == k + 1);
                        if si || c.dentro(rx + r.x, ry + r.y) {
                            self.rect(c, [5.0; 4], Pintura::Color(if si { ELEGIDO_C } else { 0xff35_3b47 }));
                        }
                        let corto: String = crate::di(MESES[k as usize]).chars().take(3).collect();
                        self.rotulo(&corto, c.x + c.w / 2.0, c.y + 17.0, 12.0, 400, 1, TINTA);
                    }
                    return;
                }
                for (k, d) in DIAS.iter().enumerate() {
                    self.rotulo(crate::di(*d), r.x + 20.0 + k as f32 * 32.0, r.y + 46.0, 11.0, 400, 1, TENUE);
                }
                let ini = semana(*a, *m, 1);
                for d in 1..=dias_mes(*a, *m) {
                    let k = d - 1 + ini;
                    let c = Caj::n(r.x + 4.0 + (k % 7) as f32 * 32.0, r.y + 52.0 + (k / 7) as f32 * 28.0, 32.0, 28.0).crece(-1.0);
                    let si = *dia == Some((*a, *m, d));
                    if si || c.dentro(rx + r.x, ry + r.y) {
                        self.rect(c, [6.0; 4], Pintura::Color(if si { ELEGIDO_C } else { 0xff35_3b47 }));
                    }
                    self.rotulo(&alloc::format!("{d}"), c.x + c.w / 2.0, c.y + 18.0, 12.0, 400, 1, TINTA);
                }
                if let Some((h, mi)) = hora {
                    let y = r.y + 240.0;
                    let w = r.w / 5.0;
                    self.rotulo(&alloc::format!("{h:02}:{mi:02}"), r.x + r.w / 2.0, y + 5.0, 14.0, 700, 1, TINTA);
                    for (k, d) in [(0.0, -1.0), (1.0, 1.0), (3.0, -1.0), (4.0, 1.0)] {
                        self.pico(r.x + w * (k + 0.5), y, d, 0.0, TINTA);
                    }
                }
            }
            Que::Hora { h, m } => {
                for (k, v) in [h, m].iter().enumerate() {
                    let x = r.x + r.w * (0.25 + 0.5 * k as f32);
                    self.pico(x, r.y + 18.0, 0.0, -1.0, TINTA);
                    self.rotulo(&alloc::format!("{v:02}"), x, r.y + 55.0, 22.0, 700, 1, TINTA);
                    self.pico(x, r.y + r.h - 16.0, 0.0, 1.0, TINTA);
                }
                self.rotulo(":", r.x + r.w / 2.0, r.y + 53.0, 20.0, 700, 1, TENUE);
            }
            Que::Color { h, s, v, .. } => {
                let q = Caj::n(r.x + 10.0, r.y + 10.0, r.w - 20.0, 126.0);
                let g = |a: [f32; 2], b: [f32; 2], p: Vec<(f32, Color)>| Pintura::Grad(Rc::new(Grad { f: Forma::Lineal(a, b), p, repite: false }), Af::ID);
                self.rect(q, [4.0; 4], g([q.x, 0.0], [q.x + q.w, 0.0], alloc::vec![(0.0, 0xffff_ffff), (1.0, hsv(*h, 1.0, 1.0))]));
                self.rect(q, [4.0; 4], g([0.0, q.y], [0.0, q.y + q.h], alloc::vec![(0.0, 0), (1.0, 0xff00_0000)]));
                let (x, y) = (q.x + s * q.w, q.y + (1.0 - v) * q.h);
                self.rect(Caj::n(x - 6.0, y - 6.0, 12.0, 12.0), [6.0; 4], Pintura::Color(0xffff_ffff));
                self.rect(Caj::n(x - 4.5, y - 4.5, 9.0, 9.0), [4.5; 4], Pintura::Color(hsv(*h, *s, *v)));
                let b = Caj::n(q.x, r.y + 148.0, q.w, 12.0);
                self.rect(b, [6.0; 4], g([b.x, 0.0], [b.x + b.w, 0.0], (0..=6).map(|k| (k as f32 / 6.0, hsv(k as f32 * 59.99, 1.0, 1.0))).collect()));
                let x = b.x + h / 360.0 * b.w;
                self.rect(Caj::n(x - 3.0, b.y - 3.0, 6.0, 18.0), [3.0; 4], Pintura::Color(0xffff_ffff));
                for (k, c) in MUESTRAS.iter().enumerate() {
                    let w = q.w / 10.0;
                    self.rect(Caj::n(q.x + k as f32 * w + 1.0, r.y + 172.0, w - 2.0, 22.0), [3.0; 4], Pintura::Color(*c));
                }
            }
        }
    }
}
