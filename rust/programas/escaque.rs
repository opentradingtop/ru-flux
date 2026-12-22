//! ESCAQUE, el ajedrez con entrenador y tutorial de Tony Fluxá, como programa del sistema: no necesita Firefox ni Internet.
//! Las reglas, el motor, el entrenador, las lecciones y el dibujo de las piezas están en `rust/ajedrez`; aquí, la ventana.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::ffi::CString;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use ru_ajedrez::entrenador::{avisos, juzga, Aviso, Clase, Dicho, Frase};
use ru_ajedrez::lecciones::{en_su_idioma, lecciones, rellena, sin_dibujos, texto, Flecha, Leccion, Marca, Tres, IDIOMAS};
use ru_ajedrez::piezas::{a_poligono, dibuja as dibuja_pieza, raiz};
use ru_ajedrez::{nombre, piensa, Fin, Mov, Piensa, Pos, MATE, NIVELES};
use ru_programa::*;

const FONDO: u32 = 0x090C14;
const TARJETA: u32 = 0x141A2E;
const TARJETA2: u32 = 0x0F1424;
const RAYA: u32 = 0x273152;
const LETRA: u32 = 0xECEFF8;
const GRIS: u32 = 0x9AA6C6;
const AMBAR: u32 = 0xFFB300;
const COBRE: u32 = 0xFF6B2C;
const AGUA: u32 = 0x00F5D4;
const ROJO: u32 = 0xFF3B5C;
const VIOLETA: u32 = 0xA66BFF;
const LIMA: u32 = 0xB6FF3B;
const TINTA: u32 = 0x1A0D00;
const CABECERA: i32 = 50;
const GUARDADO: &core::ffi::CStr = c"/sys/ZUNZUN/ESCAQUE.TXT";
const PIEZAS: &[u8; 12] = b"KQRBNPkqrbnp";

fn color(c: char) -> u32 {
    match c { 't' => AGUA, 'r' => ROJO, 'v' => VIOLETA, _ => AMBAR }
}
fn tono(c: Clase) -> u32 {
    match c { Clase::Excelente => AGUA, Clase::Buena | Clase::Oportunidad => LIMA, Clase::Imprecision => AMBAR, Clase::Error => COBRE, Clase::Grave | Clase::Alerta => ROJO, Clase::Nota => VIOLETA }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Accion { Pestana(bool), Idioma(usize), Nueva(bool), Nivel, Entrenador, Riesgos, Sonido, Pista, Deshacer, Girar, Casilla(u8), Corona(u8), Elige, Leccion(i32), Ayuda, Solucion, Reinicia, Paso(i32) }
#[derive(Clone, Copy)]
struct Zona { x: i32, y: i32, w: i32, h: i32, a: Accion }
/// Lo que toca en el tutorial dentro de un momento.
enum Luego { Repon, Resuelve, Sigue(Vec<&'static str>) }
#[derive(Clone, Copy, PartialEq)]
enum Estado { Espera, Mal, Hecha, Demo }
struct Baila { m: Mov, t0: u64 }

struct Juego {
    v: Ventana,
    idioma: usize,
    tutorial: bool,
    nivel: usize,
    entrena: bool,
    riesgos: bool,
    sonido: bool,
    // la partida
    p: Pos,
    soy: bool,
    girado: bool,
    sans: Vec<String>,
    fin: Option<Fin>,
    pista: Option<Flecha>,
    dicho: Dicho,
    diario: Vec<Aviso>,
    nota: i32,
    // lo que se tiene cogido
    elegida: Option<u8>,
    destinos: Vec<Mov>,
    coronas: Vec<Mov>,
    cogida: bool,
    ya_estaba: bool,
    raton: (i32, i32),
    // el tutorial
    lec: Vec<Leccion>,
    lista: Tres,
    puntos: Vec<Tres>,
    l: usize,
    lp: Pos,
    lgirado: bool,
    paso: usize,
    estado: Estado,
    fallos: u32,
    ayudas: u32,
    flecha: Option<Flecha>,
    dice: Option<(char, String)>,
    hechas: u32,
    luego: Option<(u64, Luego)>,
    // la pantalla
    zonas: Vec<Zona>,
    piezas: Vec<Vec<u32>>,
    lado: i32,
    tx: i32,
    ty: i32,
    baila: Option<Baila>,
    rueda: i32,
    tope: i32,
    pensando: bool,
    cola: Vec<Evento>,
    mirado: u64,
    pintado: u64,
    tarda: u64,
    azar: u64,
}

impl Juego {
    fn t(&self, k: &'static str) -> &'static str {
        texto(k, self.idioma)
    }
    fn tres(&self, t: &Tres) -> String {
        sin_dibujos(t[self.idioma], self.idioma)
    }
    fn tablero(&self) -> &Pos {
        if self.tutorial { &self.lp } else { &self.p }
    }
    fn al_reves(&self) -> bool {
        if self.tutorial { self.lgirado } else { self.girado }
    }

    // ------------------------------------------------------------------ dibujo
    fn texto(&mut self, x: i32, y: i32, t: &str, c: u32) {
        self.v.escribe(x, y, t, c);
    }
    fn negrita(&mut self, x: i32, y: i32, t: &str, c: u32) {
        self.v.escribe_negrita(x, y, t, c);
    }
    fn boton(&mut self, (x, y, w): (i32, i32, i32), t: &str, clase: char, a: Accion, corte: (i32, i32)) {
        let h = 30;
        let encima = (x..x + w).contains(&self.raton.0) && (y..y + h).contains(&self.raton.1);
        let (c1, c2, borde, letra) = match clase {
            'p' => (AMBAR, COBRE, None, TINTA),
            'v' => (TARJETA, TARJETA, Some(VIOLETA), 0xD9C4FF),
            'x' => (TARJETA2, TARJETA2, Some(RAYA), 0x5B6688), // apagado
            't' => (TARJETA, TARJETA, Some(AGUA), AGUA),
            _ => (TARJETA, TARJETA, Some(if encima { AMBAR } else { RAYA }), LETRA),
        };
        let luz = |c| if encima && clase != 'x' { mezcla(c, 0xFFFFFF, 28) } else { c };
        self.v.cuadro((x, y, w, h), 8, luz(c1), luz(c2), borde, corte);
        self.texto(x + (w - letras(t) * 8) / 2, y + 7, t, letra);
        if clase != 'x' && y + h > corte.0 && y < corte.1 { self.zonas.push(Zona { x, y, w, h, a }); }
    }
    fn interruptor(&mut self, x: i32, y: i32, t: &str, si: bool, a: Accion) {
        let todo = (0, self.v.alto());
        self.v.cuadro((x, y + 4, 34, 18), 9, if si { AGUA } else { 0x2A3150 }, if si { AGUA } else { 0x2A3150 }, None, todo);
        self.v.cuadro((x + if si { 18 } else { 2 }, y + 6, 14, 14), 7, if si { 0x04261F } else { 0xCDD3EA }, if si { 0x04261F } else { 0xCDD3EA }, None, todo);
        self.texto(x + 42, y + 5, t, LETRA);
        self.zonas.push(Zona { x, y, w: 44 + letras(t) * 8, h: 26, a });
    }
    fn medidas(&mut self) {
        let (w, h) = (self.v.ancho(), self.v.alto());
        let lado = ((h - CABECERA - 12 - 14 - 34 - 12) / 8).min((w - 16 - 22 - 20 - 372) / 8).clamp(30, 120);
        self.tx = 16 + 22;
        self.ty = CABECERA + 12;
        if lado != self.lado || self.piezas.is_empty() {
            self.lado = lado;
            self.piezas = PIEZAS.iter().map(|&p| dibuja_pieza(p, lado as usize)).collect();
        }
    }
    fn sitio(&self, s: u8) -> (i32, i32) {
        let s = if self.al_reves() { 63 - s } else { s } as i32;
        (self.tx + (s & 7) * self.lado, self.ty + (s >> 3) * self.lado)
    }
    fn casilla_en(&self, x: i32, y: i32) -> Option<u8> {
        let (i, j) = (x - self.tx, y - self.ty);
        if i < 0 || j < 0 || i >= self.lado * 8 || j >= self.lado * 8 { return None; }
        let s = (j / self.lado * 8 + i / self.lado) as u8;
        Some(if self.al_reves() { 63 - s } else { s })
    }
    fn pieza(&mut self, p: u8, x: i32, y: i32) {
        let (Some(k), l) = (PIEZAS.iter().position(|&q| q == p), self.lado) else { return };
        let dibujo = &self.piezas[k];
        let (px, an, al) = self.v.puntos();
        for j in y.max(0)..(y + l).min(al as i32) {
            for i in x.max(0)..(x + l).min(an as i32) {
                let c = dibujo[((j - y) * l + i - x) as usize];
                if c >> 24 != 0 { let q = &mut px[j as usize * an + i as usize]; *q = mezcla(*q, c & 0xFFFFFF, c >> 24); }
            }
        }
    }
    /// Pinta por encima, punto a punto, con un color y cuánto tapa (0 a 1) según el sitio dentro del cuadro.
    fn encima(&mut self, (x, y, w, h): (i32, i32, i32, i32), c: u32, f: impl Fn(f32, f32) -> f32) {
        let (px, an, al) = self.v.puntos();
        for j in y.max(0)..(y + h).min(al as i32) {
            for i in x.max(0)..(x + w).min(an as i32) {
                let k = (f((i - x) as f32 + 0.5, (j - y) as f32 + 0.5) * 255.0).clamp(0.0, 255.0) as u32;
                if k > 0 { let q = &mut px[j as usize * an + i as usize]; *q = mezcla(*q, c, k); }
            }
        }
    }
    fn aro(&mut self, s: u8, c: u32, radio: f32, grueso: f32, fuerza: f32) {
        let ((x, y), l) = (self.sitio(s), self.lado);
        let m = l as f32 / 2.0;
        self.encima((x, y, l, l), c, |i, j| { let d = raiz((i - m) * (i - m) + (j - m) * (j - m)); fuerza * (grueso / 2.0 + 0.5 - (d - radio * m).max(radio * m - d)).clamp(0.0, 1.0) });
    }
    fn flecha_en(&mut self, (a, b, c): Flecha) {
        let (l, (x1, y1), (x2, y2)) = (self.lado as f32, self.sitio(a), self.sitio(b));
        let (x1, y1, x2, y2) = (x1 as f32 + l / 2.0, y1 as f32 + l / 2.0, x2 as f32 + l / 2.0, y2 as f32 + l / 2.0);
        let (dx, dy) = (x2 - x1, y2 - y1);
        let largo = raiz(dx * dx + dy * dy);
        if largo < 1.0 { return; }
        let (ux, uy) = (dx / largo, dy / largo);
        let en = |d: f32, k: f32| (x1 + ux * d - uy * k, y1 + uy * d + ux * k);
        let (ini, punta, cuello) = (0.18 * l, largo - 0.12 * l, largo - 0.52 * l);
        let p = [en(ini, 0.075 * l), en(cuello, 0.075 * l), en(cuello, 0.24 * l), en(punta, 0.0), en(cuello, -0.24 * l), en(cuello, -0.075 * l), en(ini, -0.075 * l)];
        // solo se mira el trozo de tablero por el que pasa
        let borde = |f: fn(f32, f32) -> f32, k: fn(&(f32, f32)) -> f32| p.iter().map(k).reduce(f).unwrap_or(0.0) as i32;
        let (tx, ty) = (borde(f32::min, |q| q.0) - 3, borde(f32::min, |q| q.1) - 3);
        let caja = (tx, ty, borde(f32::max, |q| q.0) + 4 - tx, borde(f32::max, |q| q.1) + 4 - ty);
        for (gordo, col, f) in [(1.2, 0x000000, 0.35), (0.0, color(c), 0.85)] {
            self.encima(caja, col, |i, j| f * (0.5 - a_poligono(&p, i + tx as f32, j + ty as f32) + gordo).clamp(0.0, 1.0));
        }
    }
    fn senales(&self) -> (Vec<Marca>, Vec<Flecha>, Vec<(u8, u32)>) {
        let (mut m, mut f, mut r) = (Vec::new(), Vec::new(), Vec::new());
        if !self.tutorial {
            if self.riesgos && self.fin.is_none() {
                r.extend(self.p.sueltas(self.soy).iter().map(|h| (h.s, ROJO)));
                r.extend(self.p.sueltas(!self.soy).iter().map(|h| (h.s, LIMA)));
            }
            f.extend(self.pista);
            return (m, f, r);
        }
        let l = &self.lec[self.l];
        if self.estado == Estado::Demo {
            let s = self.paso.checked_sub(1).map(|k| &l.pasos[k]);
            m.extend(s.map(|s| &s.marcas).filter(|x| !x.is_empty()).unwrap_or(&l.marcas));
            f.extend(s.map_or(&l.flechas, |s| &s.flechas));
        } else {
            m.extend(&l.marcas);
            if self.estado != Estado::Hecha {
                f.extend(&l.flechas);
                if self.ayudas > 0 { m.extend(l.pista.map(|s| (s, 'v'))); }
            }
            f.extend(self.flecha);
        }
        (m, f, r)
    }
    fn dibuja_tablero(&mut self) {
        let (l, l8) = (self.lado, self.lado * 8);
        let (marcas, flechas, aros) = self.senales();
        let p = self.tablero().clone();
        let ultima = p.ultima();
        let jaque = p.en_jaque().then(|| p.rey(p.blancas));
        let baila = self.baila.as_ref().map(|b| (b.m, (ahora_ms().saturating_sub(b.t0) as f32 / 150.0).min(1.0)));
        let (tx, ty, todo) = (self.tx, self.ty, (0, self.v.alto()));
        self.v.cuadro((tx - 4, ty - 4, l8 + 8, l8 + 8), 6, 0x3B2414, 0x3B2414, Some(0x7A4520), todo);
        for s in 0..64u8 {
            let ((x, y), claro) = (self.sitio(s), (s & 7) + (s >> 3) & 1 == 0);
            let mut c = if claro { 0xFFE2A1 } else { 0xE0782F };
            if ultima.is_some_and(|m| m.de == s || m.a == s) { c = mezcla(c, 0xFFEC00, 107); }
            if self.elegida == Some(s) { c = mezcla(c, AGUA, 140); }
            self.v.rect(x, y, l, l, c);
            if let Some(m) = marcas.iter().rev().find(|m| m.0 == s) {
                let k = color(m.1);
                self.v.rect(x, y, l, l, mezcla(c, k, 110));
                self.encima((x, y, l, l), mezcla(k, 0x000000, 30), |i, j| if i.min(j).min(l as f32 - i).min(l as f32 - j) < 3.0 { 0.9 } else { 0.0 });
            }
            if jaque == Some(s) { let m = l as f32 / 2.0; self.encima((x, y, l, l), 0xFF2846, |i, j| 0.95 - raiz((i - m) * (i - m) + (j - m) * (j - m)) / m * 0.95); }
            if let Some(a) = aros.iter().find(|a| a.0 == s) { self.aro(s, a.1, 0.86, l as f32 * 0.055, 1.0); }
            let (n, tinta) = (nombre(s), if claro { 0xB0561A } else { 0xFFF2D6 });
            let v = if self.al_reves() { 63 - s } else { s };
            if l >= 44 {
                if v >= 56 { self.texto(x + l - 10, y + l - 16, core::str::from_utf8(&n[..1]).unwrap_or(""), tinta); }
                if v & 7 == 0 { self.texto(x + 2, y + 1, core::str::from_utf8(&n[1..]).unwrap_or(""), tinta); }
            }
            self.zonas.push(Zona { x, y, w: l, h: l, a: Accion::Casilla(s) });
        }
        // las piezas; la que se mueve y la que se lleva cogida, al final, por encima de todas
        let llevada = if self.cogida { self.elegida } else { None };
        for s in 0..64u8 {
            let q = p.b[s as usize];
            if q == 0 || llevada == Some(s) || baila.is_some_and(|(m, _)| m.a == s) { continue; }
            let (x, y) = self.sitio(s);
            self.pieza(q, x, y);
        }
        for m in core::mem::take(&mut self.destinos) {
            let come = p.b[m.a as usize] != 0 || m.tipo == b'e';
            let (r, g) = if come { (0.86, l as f32 * 0.07) } else { (0.13, l as f32 * 0.13) };
            self.aro(m.a, 0x141428, r, g, 0.5);
            self.destinos.push(m);
        }
        if let Some((m, k)) = baila {
            let ((x1, y1), (x2, y2), k) = (self.sitio(m.de), self.sitio(m.a), k * (2.0 - k));
            if m.come != 0 && k < 0.6 && m.tipo != b'e' { self.pieza(m.come, x2, y2); }
            self.pieza(p.b[m.a as usize], x1 + ((x2 - x1) as f32 * k) as i32, y1 + ((y2 - y1) as f32 * k) as i32);
        }
        for f in flechas { self.flecha_en(f); }
        if let Some(s) = llevada { let (x, y) = self.raton; self.pieza(p.b[s as usize], x - l / 2, y - l / 2); }
        // la barra que dice quién va ganando
        if !self.tutorial {
            let k = (self.nota.clamp(-1500, 1500) as f32) / 280.0;
            // 1/(1+e^-k), con e^x por partes: solo es un dibujo
            let e = { let mut e = 1.0 + -k / 64.0; for _ in 0..6 { e *= e; } e };
            let blanco = ((l8 as f32) / (1.0 + e)) as i32;
            self.v.rect(14, ty, 14, l8, 0x1B1B22);
            self.v.rect(14, if self.girado { ty } else { ty + l8 - blanco }, 14, blanco, 0xFFF4DC);
            self.v.rect(14, ty + l8 / 2, 14, 1, COBRE);
        }
        if !self.coronas.is_empty() {
            let a = l * 5 / 4;
            self.encima((tx, ty, l8, l8), 0x05070E, |_, _| 0.78);
            let (x0, y0) = (tx + (l8 - a * 4 - 30) / 2, ty + (l8 - a) / 2);
            for (k, m) in self.coronas.clone().into_iter().enumerate() {
                let x = x0 + k as i32 * (a + 10);
                self.v.cuadro((x, y0, a, a), 10, 0xFFE2A1, 0xFFE2A1, Some(AMBAR), todo);
                self.pieza(if p.blancas { m.corona & !32 } else { m.corona }, x + (a - l) / 2, y0 + (a - l) / 2);
                self.zonas.insert(0, Zona { x, y: y0, w: a, h: a, a: Accion::Corona(m.corona) });
            }
        } else if let (false, Some(_), None) = (self.tutorial, self.fin, &self.baila) {
            let t = self.como_acaba();
            let w = letras(t) * 8 + 48;
            self.v.cuadro((tx + (l8 - w) / 2, ty + l8 / 2 - 24, w, 48), 12, AMBAR, COBRE, None, todo);
            self.negrita(tx + (l8 - w) / 2 + 24, ty + l8 / 2 - 8, t, TINTA);
        }
    }
    fn como_acaba(&self) -> &'static str {
        self.t(match self.fin { Some(Fin::Mate) if self.p.blancas == self.soy => "mateLose", Some(Fin::Mate) => "mateWin", Some(Fin::Ahogado) => "stalemate", Some(Fin::Cincuenta) => "fifty", Some(Fin::Triple) => "threefold", _ => "insufficient" })
    }
    fn dibuja_estado(&mut self) {
        let (x, y, w) = (14, self.ty + self.lado * 8 + 12, self.lado * 8 + self.tx - 10);
        self.v.cuadro((x, y, w, 32), 10, TARJETA, TARJETA, Some(RAYA), (0, self.v.alto()));
        let (mut izq, mut c) = (self.t("turnYou"), LETRA);
        let der = if self.tutorial {
            (izq, c) = (self.t(if self.lp.blancas != (self.estado == Estado::Mal) { "wtm" } else { "btm" }), AMBAR);
            format!("{} / {}", self.l + 1, self.lec.len())
        } else {
            if self.fin.is_some() { (izq, c) = (self.como_acaba(), AMBAR) } else if self.pensando { izq = self.t(if self.p.blancas == self.soy { "thinking" } else { "analysing" }) }
            format!("{}: {} · {}", self.t("you"), self.t(if self.soy { "white" } else { "black" }), self.t(["levels.0", "levels.1", "levels.2", "levels.3", "levels.4"][self.nivel]))
        };
        let mut xt = x + 14;
        if !self.tutorial && self.pensando {
            // un punto que da vueltas
            let k = (ahora_ms() / 120 % 8) as usize;
            let (dx, dy) = [(0, -6), (4, -4), (6, 0), (4, 4), (0, 6), (-4, 4), (-6, 0), (-4, -4)][k];
            self.v.circulo(xt + 6 + dx, y + 16 + dy, 2, VIOLETA);
            xt += 22;
        } else if !self.tutorial && self.fin.is_none() && self.p.en_jaque() {
            let t = self.t("check");
            self.negrita(xt, y + 8, t, ROJO);
            xt += letras(t) * 8 + 10;
        }
        self.texto(xt, y + 8, izq, c);
        if xt + letras(izq) * 8 + letras(&der) * 8 + 24 < x + w { self.texto(x + w - 14 - letras(&der) * 8, y + 8, &der, GRIS); }
    }
    fn dibuja_cabecera(&mut self) {
        let (w, todo) = (self.v.ancho(), (0, self.v.alto()));
        self.v.rect(0, 0, w, CABECERA, 0x0B0F1B);
        self.v.rect(0, CABECERA - 1, w, 1, RAYA);
        self.v.cuadro((12, 7, 36, 36), 10, AMBAR, COBRE, None, todo);
        let caballo = dibuja_pieza(b'n', 34);
        let (px, an, _) = self.v.puntos();
        for (k, &c) in caballo.iter().enumerate() {
            let q = &mut px[(8 + k / 34) * an + 13 + k % 34];
            *q = mezcla(*q, c & 0xFFFFFF, c >> 24);
        }
        for (k, c) in "ESCAQUE".chars().enumerate() {
            let tono = if k < 4 { mezcla(AMBAR, COBRE, k as u32 * 64) } else { mezcla(COBRE, VIOLETA, (k as u32 - 3) * 85) };
            if let Ok(s) = CString::new(c.to_string()) { self.v.grande(58 + k as i32 * 18, 9, &s, tono, 2); }
        }
        let mut x = 200;
        for (t, tut) in [("tabPlay", false), ("tabTut", true)] {
            let (n, s) = (self.t(t), self.tutorial == tut);
            let a = letras(n) * 8 + 28;
            self.boton((x, 10, a), n, if s { 'p' } else { ' ' }, Accion::Pestana(tut), todo);
            x += a + 8;
        }
        let sub = self.t("sub");
        if x + 16 + letras(sub) * 8 < w - 140 { self.texto(x + 12, 17, sub, GRIS); }
        for (k, t) in IDIOMAS.iter().enumerate() {
            self.boton((w - 132 + k as i32 * 41, 10, 36), t, if self.idioma == k { 't' } else { ' ' }, Accion::Idioma(k), todo);
        }
    }
    /// El panel de la derecha: dónde empieza, y su ancho.
    fn panel(&self) -> (i32, i32) {
        let x = self.tx + self.lado * 8 + 20;
        (x, self.v.ancho() - x - 14)
    }
    fn dibuja_partida(&mut self) {
        let ((x, w), h, todo) = (self.panel(), self.v.alto(), (0, self.v.alto()));
        let mut y = CABECERA + 12;
        // los botones que no caben en una fila pasan a la siguiente
        let filas = |l: &[i32]| -> Vec<(i32, i32)> { let (mut a, mut b) = (0, 0); l.iter().map(|&n| { if a > 0 && a + n > w - 28 { (a, b) = (0, b + 1); } let r = (a, b); a += n + 8; r }).collect() };
        let t = [self.t("coach"), self.t("risks"), self.t("sound")];
        let sitio = filas(&t.map(|t| letras(t) * 8 + 50));
        let alto_t = 28 * (sitio[2].1 + 1);
        let alto = 14 + 38 + 38 + alto_t + 24 + 44;
        self.v.cuadro((x, y, w, alto), 12, TARJETA, TARJETA2, Some(RAYA), todo);
        let (x1, w1, mut y1) = (x + 14, w - 28, y + 14);
        let m = (w1 - 8) / 2;
        self.boton((x1, y1, m), self.t("newW"), 'p', Accion::Nueva(true), todo);
        self.boton((x1 + m + 8, y1, m), self.t("newB"), 'p', Accion::Nueva(false), todo);
        y1 += 38;
        let nivel = self.t(["levels.0", "levels.1", "levels.2", "levels.3", "levels.4"][self.nivel]);
        self.boton((x1, y1, w1), nivel, ' ', Accion::Nivel, todo);
        self.v.rect(x1 + w1 - 22, y1 + 13, 9, 1, GRIS);
        for k in 1..5 { self.v.rect(x1 + w1 - 22 + k, y1 + 13 + k, 9 - 2 * k, 1, GRIS); }
        y1 += 38;
        for (k, (si, a)) in [(self.entrena, Accion::Entrenador), (self.riesgos, Accion::Riesgos), (self.sonido, Accion::Sonido)].into_iter().enumerate() {
            self.interruptor(x1 + sitio[k].0, y1 + sitio[k].1 * 28, t[k], si, a);
        }
        y1 += alto_t;
        let mut xl = x1;
        for (k, c) in [("lgRisk", ROJO), ("lgOpp", LIMA)] {
            let t = self.t(k);
            if xl + 14 + letras(t) * 8 > x + w - 4 { break; }
            self.v.circulo(xl + 5, y1 + 9, 4, c);
            self.texto(xl + 14, y1 + 1, t, GRIS);
            xl += letras(t) * 8 + 28;
        }
        y1 += 24;
        let m = (w1 - 16) / 3;
        let (puede, hay) = (self.puede(), self.p.jugadas() > 0);
        self.boton((x1, y1, m), self.t("hint"), if puede { 'v' } else { 'x' }, Accion::Pista, todo);
        self.boton((x1 + m + 8, y1, m), self.t("undo"), if hay { ' ' } else { 'x' }, Accion::Deshacer, todo);
        self.boton((x1 + 2 * m + 16, y1, m), self.t("flip"), ' ', Accion::Girar, todo);
        y += alto + 10;
        // las jugadas: las últimas que caben
        let caben = (((h - y) * 2 / 5 - 38) / 17).clamp(2, 12);
        let alto = 38 + caben * 17;
        self.v.cuadro((x, y, w, alto), 12, TARJETA, TARJETA2, Some(RAYA), todo);
        self.texto(x + 14, y + 9, self.t("moves"), GRIS);
        let n = self.sans.len();
        let desde = (n.div_ceil(2) as i32 - caben).max(0) as usize;
        for (f, k) in (desde..n.div_ceil(2)).enumerate() {
            let yy = y + 30 + f as i32 * 17;
            self.texto(x + 14, yy, &format!("{:>3}.", k + 1), GRIS);
            for q in 0..2 {
                let Some(s) = self.sans.get(k * 2 + q) else { break };
                let s = en_su_idioma(s, self.idioma);
                self.texto(x + 60 + q as i32 * 110, yy, &s, if k * 2 + q + 1 == n { AMBAR } else { LETRA });
            }
        }
        y += alto + 10;
        // lo que dice el entrenador, lo último arriba
        let alto = h - 12 - y;
        if alto < 60 { return; }
        self.v.cuadro((x, y, w, alto), 12, TARJETA, TARJETA2, Some(RAYA), todo);
        self.texto(x + 14, y + 9, self.t("coachLog"), GRIS);
        let (arriba, abajo) = (y + 30, y + alto - 8);
        self.v.recorta(x, arriba, w, abajo - arriba);
        let mut yy = arriba - self.rueda;
        if self.diario.is_empty() { self.v.parrafo(x + 14, yy, w - 28, self.t("emptyFeed"), GRIS); }
        for a in self.diario.clone() {
            let mut t = String::from(a.clase.texto(self.idioma));
            let marca = letras(&t);
            let resto: Vec<String> = core::iter::once(match a.jugada.split_once(' ') { Some((n, s)) => format!("{n} {}", en_su_idioma(s, self.idioma)), None => String::new() }).chain(a.frases.iter().map(|f| f.escrita(self.idioma))).filter(|s| !s.is_empty()).collect();
            t.push_str("  ");
            t.push_str(&resto.join(" "));
            let lineas: Vec<String> = parte(&t, (w - 44) / 8).into_iter().map(String::from).collect();
            let al = lineas.len() as i32 * 17 + 10;
            if yy + al > arriba && yy < abajo {
                let c = tono(a.clase);
                self.v.cuadro((x + 12, yy, w - 24, al), 6, 0x1B2238, 0x1B2238, None, (arriba, abajo));
                self.v.rect(x + 12, yy, 4, al, c);
                for (k, l) in lineas.iter().enumerate() {
                    let yl = yy + 5 + k as i32 * 17;
                    self.texto(x + 24, yl, l, LETRA);
                    if k == 0 { let t: String = l.chars().take(marca as usize).collect(); self.negrita(x + 24, yl, &t, c); }
                }
            }
            yy += al + 7;
        }
        self.tope = (yy + self.rueda - arriba - (abajo - arriba)).max(0);
        self.v.sin_recorte();
    }
    fn dibuja_leccion(&mut self) {
        let ((x, w), h) = (self.panel(), self.v.alto());
        let corte = (CABECERA, h);
        self.v.recorta(0, corte.0, self.v.ancho(), corte.1 - corte.0);
        let (mut y, x1, w1) = (CABECERA + 12 - self.rueda, x + 14, w - 28);
        let (i, n) = (self.l, self.lec.len());
        // cuál, y cuántas van
        self.v.cuadro((x, y, w, 92), 12, TARJETA, TARJETA2, Some(RAYA), corte);
        self.boton((x1, y + 14, 34), "<", if i > 0 { ' ' } else { 'x' }, Accion::Leccion(-1), corte);
        self.boton((x1 + w1 - 34, y + 14, 34), ">", if i + 1 < n { ' ' } else { 'x' }, Accion::Leccion(1), corte);
        let titulo = self.titulo(i);
        let corto: String = titulo.chars().take(((w1 - 100) / 8).max(1) as usize).collect();
        self.boton((x1 + 42, y + 14, w1 - 84), &corto, ' ', Accion::Elige, corte);
        let hechas = self.hechas.count_ones() as i32;
        self.v.cuadro((x1, y + 52, w1, 6), 3, 0x232A45, 0x232A45, None, corte);
        if hechas > 0 { self.v.cuadro((x1, y + 52, w1 * hechas / n as i32, 6), 3, AGUA, VIOLETA, None, corte); }
        let t = rellena("progress", self.idioma, &[('n', &hechas.to_string()), ('t', &n.to_string())]);
        self.texto(x1, y + 66, &t, GRIS);
        y += 102;
        // la lección. Primero se mide, para saber cuánto ocupa su tarjeta
        let l = &self.lec[i];
        let demo = self.estado == Estado::Demo;
        let (clase, titulo, idea, riesgo) = (l.clase, self.tres(&l.titulo), self.tres(&l.idea), self.tres(&l.riesgo));
        let tarea = if !demo { self.tres(&l.tarea) } else if self.paso > 0 { self.tres(&l.pasos[self.paso - 1].texto) } else { self.t("demoIntro").replace('▶', ">") };
        let dice = self.dice.clone();
        let (pasos, caja) = (l.pasos.len(), w1 - 24);
        let lineas = |t: &str, w: i32| parte(t, w / 8).len() as i32 * 17;
        let alto_tarea = 34 + lineas(&tarea, caja) + dice.as_ref().map_or(0, |d| lineas(&d.1, caja - 16) + 8);
        let alto = 42 + lineas(&titulo, w1) + 6 + lineas(&idea, w1) + 10 + alto_tarea + 10 + 34 + lineas(&riesgo, caja) + 56;
        self.v.cuadro((x, y, w, alto), 12, TARJETA, TARJETA2, Some(RAYA), corte);
        let (nc, c) = match clase { 's' => ("cat.s", AMBAR), 't' => ("cat.t", 0xC9A8FF), _ => ("cat.r", 0xFF8EA2) };
        let t = self.t(nc);
        self.v.cuadro((x1, y + 12, letras(t) * 8 + 20, 22), 11, mezcla(TARJETA, c, 40), mezcla(TARJETA, c, 40), Some(mezcla(TARJETA, c, 130)), corte);
        self.texto(x1 + 10, y + 15, t, c);
        let mut y1 = y + 42;
        for t in parte(&titulo, w1 / 8) { self.negrita(x1, y1, t, 0xFFFFFF); y1 += 17; }
        y1 = self.v.parrafo(x1, y1 + 6, w1, &idea, 0xDDE3F4) + 10;
        let c = if demo { AMBAR } else { AGUA };
        self.v.cuadro((x1, y1, w1, alto_tarea), 10, mezcla(TARJETA, c, 20), mezcla(TARJETA, c, 20), Some(mezcla(TARJETA, c, 90)), corte);
        self.negrita(x1 + 12, y1 + 8, self.t(if demo { "stepL" } else { "taskL" }), c);
        let mut y2 = self.v.parrafo(x1 + 12, y1 + 28, caja, &tarea, LETRA);
        if let Some((k, t)) = dice {
            y2 += 8;
            let c = match k { 'n' => ROJO, 'o' => LIMA, _ => AGUA };
            self.negrita(x1 + 12, y2, if k == 'n' { "x" } else { "√" }, c);
            self.v.parrafo(x1 + 28, y2, caja - 16, &t, c);
        }
        y1 += alto_tarea + 10;
        let al = 34 + lineas(&riesgo, caja);
        self.v.cuadro((x1, y1, w1, al), 10, mezcla(TARJETA, ROJO, 23), mezcla(TARJETA, ROJO, 23), Some(mezcla(TARJETA, ROJO, 90)), corte);
        self.negrita(x1 + 12, y1 + 8, self.t("riskL"), ROJO);
        self.v.parrafo(x1 + 12, y1 + 28, caja, &riesgo, LETRA);
        y1 += al + 12;
        let sigue = i + 1 < n;
        if demo {
            self.boton((x1, y1, 40), "|<", if self.paso > 0 { ' ' } else { 'x' }, Accion::Paso(-1000), corte);
            self.boton((x1 + 48, y1, 40), "<", if self.paso > 0 { ' ' } else { 'x' }, Accion::Paso(-1), corte);
            let t = format!("{} / {}", self.paso, pasos);
            self.texto(x1 + 122 - letras(&t) * 4, y1 + 7, &t, AMBAR);
            self.boton((x1 + 156, y1, 50), ">", if self.paso < pasos { 'p' } else { 'x' }, Accion::Paso(1), corte);
            if self.paso == pasos && sigue { let t = self.t("nextL"); let a = (letras(t) * 8 + 16).min(w1 - 214); self.boton((x1 + w1 - a, y1, a), t, 'p', Accion::Leccion(1), corte); }
        } else if self.estado == Estado::Hecha {
            let m = (w1 - 8) / 2;
            self.boton((x1, y1, m), self.t("reset"), ' ', Accion::Reinicia, corte);
            if sigue { self.boton((x1 + m + 8, y1, m), self.t("nextL"), 'p', Accion::Leccion(1), corte); }
        } else {
            let (m, c) = ((w1 - 16) / 3, self.estado == Estado::Espera);
            self.boton((x1, y1, m), self.t("hint"), if c { 'v' } else { 'x' }, Accion::Ayuda, corte);
            self.boton((x1 + m + 8, y1, m), self.t("solution"), if c { ' ' } else { 'x' }, Accion::Solucion, corte);
            self.boton((x1 + 2 * m + 16, y1, m), self.t("reset"), ' ', Accion::Reinicia, corte);
        }
        y += alto + 10;
        let puntos: Vec<String> = self.puntos.iter().enumerate().map(|(k, p)| format!("{}. {}", k + 1, self.tres(p))).collect();
        let lista = self.tres(&self.lista);
        let alto = 40 + lineas(&lista, w1) - 17 + puntos.iter().map(|p| lineas(p, w1) + 4).sum::<i32>() + 8;
        self.v.cuadro((x, y, w, alto), 12, TARJETA, TARJETA2, Some(RAYA), corte);
        let mut y1 = y + 12;
        for t in parte(&lista, w1 / 8) { self.negrita(x1, y1, t, AMBAR); y1 += 17; }
        y1 += 8;
        for p in &puntos { y1 = self.v.parrafo(x1, y1, w1, p, 0xDDE3F4) + 4; }
        self.tope = (y + alto + 12 + self.rueda - h).max(0);
        self.v.sin_recorte();
    }
    fn dibuja(&mut self) {
        self.medidas();
        self.zonas.clear();
        let (w, h) = (self.v.ancho(), self.v.alto());
        let t0 = ahora_ms();
        self.v.empieza(0);
        self.v.degradado(0, 0, w, h, 0x151022, FONDO);
        if self.tutorial { self.dibuja_leccion() } else { self.dibuja_partida() }
        self.dibuja_tablero();
        self.dibuja_estado();
        self.dibuja_cabecera();
        if self.tope > 0 {
            // hay más abajo: una barrita dice cuánto
            let (arriba, alto) = (CABECERA + 4, h - CABECERA - 8);
            let largo = alto * alto / (alto + self.tope);
            self.v.cuadro((w - 7, arriba + (alto - largo) * self.rueda / self.tope, 4, largo), 2, RAYA, RAYA, None, (0, h));
        }
        self.v.presenta();
        self.pintado = ahora_ms();
        self.tarda = self.tarda.max(self.pintado - t0);
    }

    // ------------------------------------------------------------------ sonido, y lo que queda guardado
    fn suena(&self, k: char) {
        if !self.sonido { return; }
        let (hz, sube, fuerza) = match k { 'c' => (250.0, 0.0, 5200.0), 'j' => (720.0, 0.0, 5200.0), 'n' => (150.0, 0.0, 2600.0), 'o' => (880.0, 440.0, 5200.0), 'f' => (330.0, 0.0, 5200.0), _ => (440.0f32, 0.0f32, 5200.0f32) };
        let (n, mut fase, mut o) = (48 * 200, 0.0f32, Vec::with_capacity(48 * 200 * 2));
        let mut vol = fuerza;
        for i in 0..n {
            fase += (hz + sube * (i as f32 / 7200.0).min(1.0)) / 48000.0;
            if fase >= 1.0 { fase -= 1.0; }
            let onda = if k == 'n' { 2.0 * fase - 1.0 } else { 1.0 - 4.0 * (fase - 0.5).max(0.5 - fase) };
            vol *= 0.99965; // se apaga solo
            let m = (onda * vol * (i as f32 / 300.0).min(1.0) * ((n - i) as f32 / 480.0).min(1.0)) as i16;
            o.extend([m, m]);
        }
        suena(&o);
    }
    fn guarda(&self) {
        let hechas: Vec<&str> = self.lec.iter().enumerate().filter(|(k, _)| self.hechas >> k & 1 != 0).map(|(_, l)| l.id).collect();
        let jugadas: Vec<String> = self.p.todas().map(|m| m.uci()).collect();
        let t = format!("idioma={}\nnivel={}\nentrenador={}\nriesgos={}\nsonido={}\nleccion={}\nhechas={}\nblancas={}\njugadas={}\n", self.idioma, self.nivel, self.entrena as u8, self.riesgos as u8, self.sonido as u8, self.lec[self.l].id, hechas.join(" "), self.soy as u8, jugadas.join(" "));
        guarda(GUARDADO, t.as_bytes());
    }
    fn recuerda(&mut self) {
        let Some(t) = lee(GUARDADO).and_then(|b| String::from_utf8(b).ok()) else { return };
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            let n: usize = v.parse().unwrap_or(0);
            match k {
                "idioma" => self.idioma = n.min(2),
                "nivel" => self.nivel = n.min(4),
                "entrenador" => self.entrena = n == 1,
                "riesgos" => self.riesgos = n == 1,
                "sonido" => self.sonido = n == 1,
                "leccion" => self.l = self.lec.iter().position(|l| l.id == v).unwrap_or(0),
                "hechas" => self.hechas = self.lec.iter().enumerate().filter(|(_, l)| v.split(' ').any(|x| x == l.id)).map(|(k, _)| 1 << k).sum(),
                "blancas" => (self.soy, self.girado) = (n == 1, n != 1),
                "jugadas" => for u in v.split_whitespace() {
                    let Some(m) = self.p.halla(u) else { break };
                    self.sans.push(self.p.san(m));
                    self.p.juega(m);
                },
                _ => {}
            }
        }
        self.fin = self.p.fin();
    }

    // ------------------------------------------------------------------ la partida
    /// ¿Se puede mover ahora?
    fn puede(&self) -> bool {
        if self.tutorial { self.estado == Estado::Espera } else { !self.pensando && self.fin.is_none() && self.p.blancas == self.soy }
    }
    fn suelta(&mut self) {
        (self.elegida, self.cogida) = (None, false);
        self.destinos.clear();
        self.coronas.clear();
    }
    fn apunta(&mut self, a: Aviso) {
        self.diario.insert(0, a);
        self.diario.truncate(40);
        self.rueda = 0;
    }
    fn nueva(&mut self, blancas: bool) {
        self.suelta();
        (self.p, self.soy, self.girado, self.fin, self.pista, self.nota, self.baila) = (Pos::nueva(), blancas, !blancas, None, None, 0, None);
        self.sans.clear();
        self.diario.clear();
        self.dicho = Dicho::default();
        self.apunta(Aviso::nuevo(Clase::Nota, Frase::sola("newGameMsg")));
        self.guarda();
        anota(if blancas { c"[prueba] escaque: nueva partida, blancas" } else { c"[prueba] escaque: nueva partida, negras" });
    }
    fn suena_jugada(&self, p: &Pos, m: Mov) {
        self.suena(if p.en_jaque() { 'j' } else if m.come != 0 { 'c' } else { 'm' });
    }
    fn mueve(&mut self, m: Mov) {
        self.sans.push(self.p.san(m));
        self.p.juega(m);
        self.pista = None;
        self.baila = if self.cogida { None } else { Some(Baila { m, t0: ahora_ms() }) };
        self.suelta();
        self.suena_jugada(&self.p, m);
        self.fin = self.p.fin();
        if self.fin.is_some() {
            let gano = self.fin == Some(Fin::Mate) && self.p.blancas != self.soy;
            self.nota = if self.fin != Some(Fin::Mate) { 0 } else if self.p.blancas { -MATE } else { MATE };
            let clave = match self.fin { Some(Fin::Mate) if gano => "mateWin", Some(Fin::Mate) => "mateLose", Some(Fin::Ahogado) => "stalemate", Some(Fin::Cincuenta) => "fifty", Some(Fin::Triple) => "threefold", _ => "insufficient" };
            self.apunta(Aviso::nuevo(if gano { Clase::Excelente } else { Clase::Nota }, Frase::sola(clave)));
            self.suena(if gano { 'o' } else { 'f' });
            self.registra(&format!("fin {:?}, {}", self.fin, if gano { "gana quien juega" } else { "no gana" }));
        }
    }
    fn registra(&self, t: &str) {
        if let Ok(s) = CString::new(format!("[prueba] escaque: {t}")) { anota(&s); }
    }
    /// Mientras piensa: la ventana sigue viva. `None` si hay que dejarlo (lo que se ha pedido queda en la cola).
    fn atiende(&mut self) -> Option<u64> {
        let t = ahora_ms();
        if t < self.mirado + 12 { return Some(t); }
        self.mirado = t;
        while let Some(e) = self.v.espera(0) {
            let que = if e.tipo == PULSA { self.zona(e.x, e.y) } else { None };
            match (e.tipo, que) {
                (PULSA, Some(a @ (Accion::Girar | Accion::Sonido | Accion::Riesgos | Accion::Entrenador | Accion::Idioma(_)))) => { self.haz(a); self.dibuja(); }
                (PULSA, None | Some(Accion::Casilla(_) | Accion::Pista)) => {}
                (CERRAR | PULSA, _) => { self.cola.push(e); return None; }
                (TECLA, _) if e.letra == 27 || e.letra == 26 => { self.cola.push(e); return None; }
                (MUEVE, _) => self.raton = (e.x, e.y),
                (RUEDA, _) => self.gira_rueda(e.tecla as i32),
                (REDIBUJA | CAMBIA, _) => self.dibuja(),
                _ => {}
            }
        }
        if self.baila.is_some() || t > self.pintado + 120 { self.anima(); self.dibuja(); }
        Some(t)
    }
    fn anima(&mut self) {
        if self.baila.as_ref().is_some_and(|b| ahora_ms() > b.t0 + 150) { self.baila = None; }
    }
    fn juego_yo(&mut self, m: Mov) {
        let antes = self.p.clone();
        self.mueve(m);
        self.guarda();
        if self.fin.is_some() || !self.entrena { return; }
        self.pensando = true;
        self.dibuja();
        let mut dicho = self.dicho.clone();
        let r = juzga(&antes, m, &mut dicho, &mut || self.atiende());
        (self.pensando, self.dicho) = (false, dicho);
        if let Some((a, n)) = r {
            self.registra(&format!("jugada {} {:?}", a.jugada, a.clase));
            self.nota = n;
            self.apunta(a);
        }
    }
    fn juega_el_motor(&mut self) {
        let mut o = NIVELES[self.nivel];
        if self.p.num <= 4 && o.ruido == 0 { o.ruido = 14; } // que no abra siempre igual
        self.pensando = true;
        self.dibuja();
        let (t0, p, mut azar) = (ahora_ms(), self.p.clone(), self.azar);
        let mut r = piensa(&p, o, &mut azar, &mut || self.atiende());
        self.azar = azar;
        while r.m.is_some() && ahora_ms() < t0 + 380 {
            if self.atiende().is_none() { r.m = None; }
            duerme(10);
        }
        self.pensando = false;
        let Some(m) = r.m else { return };
        let san = self.p.san(m);
        self.registra(&format!("motor {san} nota {} fondo {} posiciones {} en {} ms", r.nota, r.prof, r.nodos, ahora_ms() - t0));
        self.nota = if p.blancas { r.nota } else { -r.nota };
        self.mueve(m);
        if self.fin.is_none() && self.entrena {
            for a in avisos(&mut self.p).into_iter().rev() { self.apunta(a); }
        }
        self.guarda();
    }
    fn pide_pista(&mut self) {
        if !self.puede() { return; }
        self.pensando = true;
        self.dibuja();
        let (p, mut azar) = (self.p.clone(), self.azar);
        let r = piensa(&p, Piensa { prof: 4, ms: 2000, ruido: 0 }, &mut azar, &mut || self.atiende());
        self.pensando = false;
        if let Some(m) = r.m {
            self.pista = Some((m.de, m.a, 'v'));
            let san = self.p.san(m);
            self.registra(&format!("pista {san}"));
            self.apunta(Aviso::nuevo(Clase::Nota, Frase::con("hintMsg", san)));
        }
    }
    fn deshace(&mut self) {
        if !self.p.atras() { return; }
        while self.p.blancas != self.soy && self.p.atras() {}
        self.sans.truncate(self.p.jugadas());
        (self.fin, self.pista, self.baila) = (None, None, None);
        self.suelta();
        self.guarda();
        self.registra(&format!("deshecho, quedan {}", self.sans.len()));
    }

    // ------------------------------------------------------------------ el tutorial
    fn titulo(&self, i: usize) -> String {
        format!("{}{}. {}", if self.hechas >> i & 1 != 0 { "√ " } else { "" }, i + 1, self.tres(&self.lec[i].titulo))
    }
    fn abre_leccion(&mut self, i: usize) {
        self.l = i.min(self.lec.len() - 1);
        let l = &self.lec[self.l];
        self.lp = Pos::de(l.fen);
        let demo = !l.pasos.is_empty();
        (self.lgirado, self.estado) = (!demo && !self.lp.blancas, if demo { Estado::Demo } else { Estado::Espera });
        (self.paso, self.fallos, self.ayudas, self.flecha, self.dice, self.luego, self.baila, self.rueda) = (0, 0, 0, None, None, None, None, 0);
        self.suelta();
        self.registra(&format!("leccion {} {}", self.l + 1, self.lec[self.l].id));
    }
    fn hecha(&mut self) {
        if self.hechas >> self.l & 1 == 0 {
            self.hechas |= 1 << self.l;
            self.guarda();
            self.registra(&format!("leccion {} hecha", self.lec[self.l].id));
        }
    }
    fn demo(&mut self, cuanto: i32) {
        let l = &self.lec[self.l];
        if l.pasos.is_empty() { return; }
        let n = (self.paso as i32 + cuanto).clamp(0, l.pasos.len() as i32) as usize;
        let mut p = Pos::de(l.fen);
        for s in &l.pasos[..n] {
            if let Some(m) = p.halla(s.m) { p.juega(m); }
        }
        let (avanza, ultimo) = (n > self.paso, n == l.pasos.len());
        (self.lp, self.paso) = (p, n);
        if let (true, Some(m)) = (avanza, self.lp.ultima()) {
            self.baila = Some(Baila { m, t0: ahora_ms() });
            self.suena_jugada(&self.lp, m);
        }
        if ultimo { self.hecha(); }
    }
    fn prueba(&mut self, m: Mov) {
        let l = &self.lec[self.l];
        let u = m.uci();
        let mut p = self.lp.clone();
        p.juega(m);
        let bien = if l.mate { p.fin() == Some(Fin::Mate) } else { l.vale.contains(&u.as_str()) };
        self.flecha = None;
        self.baila = if self.cogida { None } else { Some(Baila { m, t0: ahora_ms() }) };
        self.suena_jugada(&p, m);
        if bien {
            let principal = l.mate || l.vale.first() == Some(&u.as_str()) || l.otra.is_none();
            self.dice = Some(if principal { ('s', self.tres(&l.bien)) } else { ('o', self.tres(l.otra.as_ref().unwrap_or(&l.bien))) });
            self.luego = l.sigue.iter().find(|s| s.0 == u).map(|s| (ahora_ms() + 800, Luego::Sigue(s.1.clone())));
            self.estado = Estado::Hecha;
            self.suena('o');
            self.lp = p;
            self.hecha();
        } else {
            self.fallos += 1;
            self.estado = Estado::Mal;
            self.suena('n');
            let mut t = if p.fin() == Some(Fin::Ahogado) { self.t("stalemated").to_string() } else if let Some(x) = p.mate_en_una() { rellena("allowsMate", self.idioma, &[('m', &en_su_idioma(&p.san(x), self.idioma))]) } else { self.t(if l.mate { "notMate" } else { "tryAgain" }).to_string() };
            if self.fallos >= 2 && self.ayudas == 0 { t.push(' '); t.push_str(self.t("tryHint")); }
            self.registra(&format!("leccion {}: {u} no es", l.id));
            self.dice = Some(('n', t));
            self.lp = p;
            self.luego = Some((ahora_ms() + 1700, Luego::Repon));
        }
        self.suelta();
    }
    fn toca_ya(&mut self) {
        match self.luego.take() {
            Some((t, x)) if ahora_ms() < t => self.luego = Some((t, x)),
            Some((_, Luego::Repon)) => { self.lp.atras(); self.estado = Estado::Espera; self.dibuja(); }
            Some((_, Luego::Resuelve)) => { let u = self.lec[self.l].vale[0]; if let Some(m) = self.lp.halla(u) { self.prueba(m); } self.dibuja(); }
            Some((_, Luego::Sigue(mut v))) => {
                if v.is_empty() { return; }
                if let Some(m) = self.lp.halla(v.remove(0)) {
                    self.lp.juega(m);
                    self.baila = Some(Baila { m, t0: ahora_ms() });
                    self.suena_jugada(&self.lp, m);
                    self.luego = Some((ahora_ms() + 800, Luego::Sigue(v)));
                }
                self.dibuja();
            }
            None => {}
        }
    }

    // ------------------------------------------------------------------ ratón y teclado
    fn zona(&self, x: i32, y: i32) -> Option<Accion> {
        self.zonas.iter().find(|z| (z.x..z.x + z.w).contains(&x) && (z.y..z.y + z.h).contains(&y)).map(|z| z.a)
    }
    fn gira_rueda(&mut self, n: i32) {
        self.rueda = (self.rueda - n * 40).clamp(0, self.tope);
        self.dibuja();
    }
    /// Juega a esa casilla con la pieza elegida, si vale. Si es una coronación, antes hay que decir cuál.
    fn a_casilla(&mut self, s: u8) -> bool {
        let v: Vec<Mov> = self.destinos.iter().filter(|m| m.a == s).copied().collect();
        match v.len() {
            0 => return false,
            1 => self.jugada(v[0]),
            _ => { self.suelta(); self.coronas = v; }
        }
        true
    }
    fn jugada(&mut self, m: Mov) {
        if self.tutorial { self.prueba(m) } else { self.juego_yo(m) }
    }
    fn haz(&mut self, a: Accion) {
        let coronas = core::mem::take(&mut self.coronas);
        match a {
            Accion::Pestana(t) => {
                self.suelta();
                (self.tutorial, self.rueda) = (t, 0);
                self.abre_leccion(self.l);
            }
            Accion::Idioma(i) => { self.idioma = i; self.dice = None; self.guarda(); }
            Accion::Nueva(b) => self.nueva(b),
            Accion::Nivel => {
                let t: Vec<CString> = ["levels.0", "levels.1", "levels.2", "levels.3", "levels.4"].iter().filter_map(|k| CString::new(self.t(k)).ok()).collect();
                let (x, _) = self.panel();
                if let Some(k) = self.v.menu(x + 14, CABECERA + 96, &t.iter().map(|s| s.as_c_str()).collect::<Vec<_>>()) { self.nivel = k; self.guarda(); self.registra(&format!("nivel {}", k + 1)); }
            }
            Accion::Elige => {
                let t: Vec<CString> = (0..self.lec.len()).filter_map(|i| CString::new(self.titulo(i)).ok()).collect();
                let (x, _) = self.panel();
                if let Some(k) = self.v.menu(x + 56, CABECERA + 58, &t.iter().map(|s| s.as_c_str()).collect::<Vec<_>>()) { self.abre_leccion(k); self.guarda(); }
            }
            Accion::Entrenador => { self.entrena = !self.entrena; self.guarda(); }
            Accion::Riesgos => { self.riesgos = !self.riesgos; self.guarda(); }
            Accion::Sonido => { self.sonido = !self.sonido; self.guarda(); }
            Accion::Pista => self.pide_pista(),
            Accion::Deshacer => self.deshace(),
            Accion::Girar => self.girado = !self.girado,
            Accion::Corona(c) => if let Some(m) = coronas.into_iter().find(|m| m.corona == c) { self.jugada(m); },
            Accion::Leccion(n) => { self.abre_leccion((self.l as i32 + n).max(0) as usize); self.guarda(); }
            Accion::Ayuda => {
                self.ayudas += 1;
                if self.ayudas >= 2 { self.flecha = self.lp.halla(self.lec[self.l].vale[0]).map(|m| (m.de, m.a, 'v')); }
            }
            Accion::Solucion => {
                self.flecha = self.lp.halla(self.lec[self.l].vale[0]).map(|m| (m.de, m.a, 't'));
                self.luego = Some((ahora_ms() + 900, Luego::Resuelve));
            }
            Accion::Reinicia => self.abre_leccion(self.l),
            Accion::Paso(n) => self.demo(n),
            Accion::Casilla(s) => {
                if !self.puede() || self.a_casilla(s) { return; }
                let (p, me) = (self.tablero().b[s as usize], self.tablero().blancas);
                if p != 0 && p.is_ascii_uppercase() == me {
                    self.ya_estaba = self.elegida == Some(s);
                    let v = if self.tutorial { self.lp.legales() } else { self.p.legales() };
                    self.destinos = v.into_iter().filter(|m| m.de == s).collect();
                    (self.elegida, self.cogida) = (Some(s), true);
                } else {
                    self.suelta();
                }
            }
        }
    }
    /// Un evento. `false` si hay que cerrar.
    fn evento(&mut self, e: Evento) -> bool {
        match e.tipo {
            CERRAR => { self.registra(&format!("lo que mas ha tardado en pintarse: {} ms", self.tarda)); return false }
            PULSA if e.boton & 1 != 0 => {
                self.raton = (e.x, e.y);
                match self.zona(e.x, e.y) { Some(a) => self.haz(a), None => self.suelta() }
                self.dibuja();
            }
            SUELTA if self.cogida => {
                // se ha llevado arrastrando, o era una pulsación: entonces se queda elegida
                let s = self.casilla_en(e.x, e.y);
                if s.is_some() && s == self.elegida {
                    self.cogida = false;
                    if self.ya_estaba { self.suelta(); }
                } else if !s.is_some_and(|s| self.a_casilla(s)) {
                    self.cogida = false;
                }
                self.dibuja();
            }
            MUEVE => {
                let antes = self.zona(self.raton.0, self.raton.1);
                self.raton = (e.x, e.y);
                let ahora = self.zona(e.x, e.y);
                if self.cogida || (antes != ahora && ![antes, ahora].iter().all(|a| matches!(a, None | Some(Accion::Casilla(_))))) { self.dibuja(); }
            }
            RUEDA => self.gira_rueda(e.tecla as i32),
            TECLA => {
                match (e.letra, e.tecla) {
                    (27, _) if self.elegida.is_none() && self.coronas.is_empty() => {
                        let mut c = e;
                        c.tipo = CERRAR;
                        return self.evento(c);
                    }
                    (27, _) => self.suelta(),
                    (26, _) if !self.tutorial => self.deshace(),
                    (_, 0x4F) if self.tutorial => self.demo(1),
                    (_, 0x50) if self.tutorial => self.demo(-1),
                    _ => return true,
                }
                self.dibuja();
            }
            REDIBUJA | CAMBIA => { self.rueda = 0; self.dibuja(); }
            _ => {}
        }
        true
    }
}

#[unsafe(no_mangle)]
extern "C" fn main(a: *const core::ffi::c_char) -> i32 {
    let s = Sistema::lee();
    let Some(v) = Ventana::nueva(c"ESCAQUE", (s.ancho as i32 - 24).clamp(640, 1040), (s.alto as i32 - 104).clamp(420, 690), CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let (lec, lista, puntos) = lecciones();
    let mut j = Juego {
        v, idioma: !en_espanol() as usize, tutorial: false, nivel: 2, entrena: true, riesgos: true, sonido: true,
        p: Pos::nueva(), soy: true, girado: false, sans: Vec::new(), fin: None, pista: None, dicho: Dicho::default(), diario: Vec::new(), nota: 0,
        elegida: None, destinos: Vec::new(), coronas: Vec::new(), cogida: false, ya_estaba: false, raton: (0, 0),
        lp: Pos::nueva(), lec, lista, puntos, l: 0, lgirado: false, paso: 0, estado: Estado::Espera, fallos: 0, ayudas: 0, flecha: None, dice: None, hechas: 0, luego: None,
        zonas: Vec::new(), piezas: Vec::new(), lado: 0, tx: 0, ty: 0, baila: None, rueda: 0, tope: 0, pensando: false, cola: Vec::new(), mirado: 0, pintado: 0, tarda: 0, azar: ahora_ms() ^ (fecha()[5] as u64) << 32,
    };
    j.recuerda();
    if j.p.jugadas() == 0 { j.apunta(Aviso::nuevo(Clase::Nota, Frase::sola("newGameMsg"))); }
    if argumentos(a).starts_with("tutorial") { j.haz(Accion::Pestana(true)); }
    j.dibuja();
    let (x, y) = j.v.en_pantalla(j.tx, j.ty);
    j.registra(&format!("abierto, tablero en {x},{y} de {}, {} jugadas", j.lado, j.p.jugadas()));
    loop {
        if !j.cola.is_empty() {
            let e = j.cola.remove(0);
            if !j.evento(e) { return 0; }
            continue;
        }
        if !j.tutorial && j.fin.is_none() && j.p.blancas != j.soy {
            j.juega_el_motor();
            j.dibuja();
            continue;
        }
        let ms = if j.baila.is_some() { 12 } else if j.luego.is_some() { 50 } else { -1 };
        if let Some(e) = j.v.espera(ms) && !j.evento(e) { return 0; }
        if j.baila.is_some() { j.anima(); j.dibuja(); }
        j.toca_ya();
    }
}
