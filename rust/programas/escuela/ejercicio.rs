//! Una tanda de diez preguntas: se enseña la pregunta con su dibujo, se contesta (eligiendo, escribiendo, ordenando o tocando el mapa) y se explica.
use super::*;
use crate::mapas::Mapa;
use crate::teclas::*;
use ru_escuela::{mapa, pregunta, Dibujo, Pregunta, Responde};

const CUANTAS: usize = 10;
const A_OPCION: i32 = 0;
const A_PIEZA: i32 = 100;
const A_QUITA: i32 = 200;
const A_VALE: i32 = 300;
const A_SIGUE: i32 = 301;
const A_OTRA: i32 = 302;
pub struct Tanda {
    id: &'static str,
    p: Pregunta,
    hechas: Vec<bool>,
    seguidas: i32,
    escrito: Casilla,
    /// las piezas puestas, por su sitio en la lista
    orden: Vec<usize>,
    elegida: Option<usize>,
    tocado: Option<(f32, f32)>,
    /// contestada: si está bien
    dicho: Option<bool>,
    pasa: u64,
    fin: bool,
    ultimas: Vec<String>,
    mapa: Mapa,
    /// en las pruebas se dice una vez dónde cae el sitio que se pregunta
    avisado: bool,
}
impl Tanda {
    pub fn nueva(id: &'static str, m: &mut Mando) -> Tanda {
        let vacia = Pregunta { pide: String::new(), grande: String::new(), dibujo: Dibujo::Nada, responde: Responde::Escribe { vale: Vec::new() }, explica: String::new() };
        let mut t = Tanda { id, p: vacia, hechas: Vec::new(), seguidas: 0, escrito: Casilla::default(), orden: Vec::new(), elegida: None, tocado: None, dicho: None, pasa: 0, fin: false, ultimas: Vec::new(), mapa: Mapa::default(), avisado: false };
        t.otra(m);
        t
    }
    fn otra(&mut self, m: &mut Mando) {
        // que no salga otra vez una de las que ya han salido en esta tanda
        for _ in 0..40 {
            let Some(p) = pregunta(self.id, m.edad, m.nivel, m.idi, &mut m.azar) else { break };
            let k = format!("{}{}{:?}{}", p.pide, p.grande, p.dibujo, p.explica);
            let nueva = !self.ultimas.contains(&k);
            self.p = p;
            if nueva { self.ultimas.push(k); break; }
        }
        self.escrito.t.clear();
        self.orden.clear();
        (self.elegida, self.tocado, self.dicho, self.pasa, self.avisado) = (None, None, None, 0, false);
        let espana = matches!(self.p.responde, Responde::Mapa { espana: true, .. }) || matches!(self.p.dibujo, Dibujo::Rio(_));
        if self.mapa.espana != espana { self.mapa = Mapa::nuevo(espana); }
        let clase = match &self.p.responde { Responde::Opciones { bien, .. } => format!("opcion {bien}"), Responde::Escribe { .. } => "escribe".into(), Responde::Ordena { piezas, .. } => format!("ordena {}", piezas.join("|")), Responde::Mapa { lon, lat, .. } => format!("mapa {lon} {lat}") };
        m.anota(&format!("clase {clase}"));
        m.anota(&format!("buena {}", self.p.responde.buena()));
        m.anota(&format!("pide {} | {}", self.p.pide, self.p.grande));
        m.anota(&format!("dibujo {:?}", self.p.dibujo));
        m.anota(&format!("pregunta {} de {}, nivel {}", self.hechas.len() + 1, self.id, m.nivel));
    }
    fn contesta(&mut self, bien: bool, m: &mut Mando) {
        self.dicho = Some(bien);
        self.hechas.push(bien);
        m.suena(if bien { 'b' } else { 'm' });
        // tres seguidas suben de nivel; dos fallos seguidos, bajan
        self.seguidas = if bien { self.seguidas.max(0) + 1 } else { self.seguidas.min(0) - 1 };
        if self.seguidas >= 3 && m.nivel < 2 { m.nivel += 1; self.seguidas = 0; }
        if self.seguidas <= -2 && m.nivel > 0 { m.nivel -= 1; self.seguidas = 0; }
        self.pasa = if bien { ahora_ms() + 1600 } else { 0 };
        m.anota(&format!("contestada {}", if bien { "bien" } else { "mal" }));
    }
    fn sigue(&mut self, m: &mut Mando) {
        if self.hechas.len() >= CUANTAS {
            self.fin = true;
            let b = self.hechas.iter().filter(|x| **x).count() as u32;
            m.apunta = Some((estrellas(b, CUANTAS as u32), b));
            m.suena('f');
        } else { self.otra(m); }
    }
    fn comprueba(&mut self, m: &mut Mando) {
        if self.dicho.is_some() { return; }
        match &self.p.responde {
            Responde::Escribe { .. } => if !self.escrito.t.trim().is_empty() { let b = self.p.responde.acierta(&self.escrito.t); self.contesta(b, m); },
            Responde::Ordena { piezas, .. } if self.orden.len() == piezas.len() => { let t = self.orden.iter().map(|&i| piezas[i].as_str()).collect::<Vec<_>>().join(" "); let b = self.p.responde.acierta(&t); self.contesta(b, m); }
            Responde::Mapa { lon, lat, lejos, .. } => if let Some(g) = self.tocado { let b = mapa::lejos(g, (*lon, *lat)) <= *lejos; self.contesta(b, m); },
            _ => {}
        }
    }
    /// El dibujo de la pregunta, en ese hueco.
    fn dibuja_eso(&mut self, l: &mut Lienzo, m: &Mando, (x, y, w, h): (i32, i32, i32, i32)) {
        let c = m.color;
        let claro = mezcla(0xFFFFFF, c, 40);
        let (cx, cy) = ((x + w / 2) as f32, (y + h / 2) as f32);
        // el seno y el coseno, con ángulos en vueltas, empezando por arriba y como el reloj
        let en = |v: f32, r: f32| { let (s, k) = seno_coseno(v); (cx + r * s, cy - r * k) };
        match &self.p.dibujo {
            Dibujo::Nada => {}
            Dibujo::Reloj { h: ho, m: mi } => {
                let r = (h.min(w) / 2 - 4) as f32;
                l.v.bola(cx, cy, r, c);
                l.v.bola(cx, cy, r - 5.0, 0xFFFFFF);
                for i in 0..60 { let v = i as f32 / 60.0; let g = i % 5 == 0; l.v.trazo(en(v, r - 9.0), en(v, r - if g { 17.0 } else { 12.0 }), if g { 2.6 } else { 1.2 }, GRIS); }
                for i in 1..=12 { let p = en(i as f32 / 12.0, r - 29.0); let t = i.to_string(); let k = (r as i32 / 6).clamp(12, 24); l.centrado(p.0 as i32 - 20, p.1 as i32 - k * 6 / 10, 40, &t, k, TINTA, 1); }
                let mv = *mi as f32 / 60.0;
                l.v.trazo((cx, cy), en((*ho as f32 % 12.0 + mv) / 12.0, r * 0.5), 7.0, TINTA);
                l.v.trazo((cx, cy), en(mv, r * 0.76), 4.0, c);
                l.v.bola(cx, cy, 6.0, TINTA);
            }
            Dibujo::Fraccion { n, d, circulo } => {
                if *circulo {
                    let r = (h.min(w) / 2 - 6) as f32;
                    l.v.bola(cx, cy, r + 2.0, GRIS);
                    l.v.bola(cx, cy, r, 0xFFFFFF);
                    let mut p = alloc::vec![(cx, cy)];
                    let v = *n as f32 / *d as f32;
                    for i in 0..=96 { p.push(en(v * i as f32 / 96.0, r)); }
                    l.v.poligono(&p, c);
                    for i in 0..*d { l.v.trazo((cx, cy), en(i as f32 / *d as f32, r), 2.4, GRIS); }
                } else {
                    let (a, b) = ((w - 60).min(560) / *d as i32, h.min(90));
                    let x0 = x + (w - a * *d as i32) / 2;
                    for i in 0..*d as i32 { l.marco(x0 + i * a, y + (h - b) / 2, a + 2, b, 2, if i < *n as i32 { c } else { 0xFFFFFF }, GRIS); }
                }
            }
            Dibujo::Poligono(n) => { let r = (h.min(w) / 2 - 6) as f32; let g = if n % 2 == 0 { 0.5 / *n as f32 } else { 0.0 }; let p: Vec<(f32, f32)> = (0..*n).map(|i| en(i as f32 / *n as f32 + g, r)).collect(); l.v.poligono(&p, claro); for i in 0..p.len() { l.v.trazo(p[i], p[(i + 1) % p.len()], 4.0, c); } }
            Dibujo::Rectangulo { a, b } => {
                let k = ((w - 160) as f32 / *a as f32).min((h - 34) as f32 / *b as f32).min(40.0);
                let (rw, rh) = ((*a as f32 * k) as i32, (*b as f32 * k) as i32);
                let (rx, ry) = (x + (w - rw) / 2, y + (h - 24 - rh) / 2);
                l.v.rect(rx, ry, rw, rh, c);
                l.v.rect(rx + 3, ry + 3, rw - 6, rh - 6, claro);
                l.centrado(rx, ry + rh + 4, rw, &format!("{a} cm"), 17, TINTA, 1);
                l.v.rotulo(rx + rw + 10, ry + rh / 2 - 10, &format!("{b} cm"), 17, TINTA, 1);
            }
            Dibujo::Triangulo { b, h: al, recto } => {
                let k = ((w - 160) as f32 / *b as f32).min((h - 34) as f32 / *al as f32).min(60.0);
                let (bw, bh) = (*b as f32 * k, *al as f32 * k);
                let (x0, y1) = (cx - bw / 2.0, cy - 12.0 + bh / 2.0);
                let pico = if *recto { x0 } else { x0 + bw * 0.62 };
                let p = [(x0, y1), (x0 + bw, y1), (pico, y1 - bh)];
                l.v.poligono(&p, claro);
                for i in 0..3 { l.v.trazo(p[i], p[(i + 1) % 3], 4.0, c); }
                if *recto { l.v.trazo((x0 + 14.0, y1), (x0 + 14.0, y1 - 14.0), 2.0, GRIS); l.v.trazo((x0 + 14.0, y1 - 14.0), (x0, y1 - 14.0), 2.0, GRIS); } else { let mut q = y1; while q > y1 - bh + 6.0 { l.v.trazo((pico, q), (pico, (q - 6.0).max(y1 - bh)), 2.0, GRIS); q -= 12.0; } }
                l.centrado(x0 as i32, y1 as i32 + 5, bw as i32, &format!("{b} cm"), 17, TINTA, 1);
                let t = format!("{al} cm");
                if *recto { l.v.rotulo(x0 as i32 - ancho_rotulo(&t, 17, 1) - 9, (y1 - bh / 2.0) as i32 - 10, &t, 17, TINTA, 1); } else { l.v.rotulo(pico as i32 + 7, (y1 - bh * 0.4) as i32 - 10, &t, 17, TINTA, 1); }
            }
            Dibujo::Circulo { r: ra } => { let r = (h.min(w) / 2 - 8) as f32; l.v.bola(cx, cy, r, c); l.v.bola(cx, cy, r - 4.0, claro); l.v.trazo((cx, cy), (cx + r - 2.0, cy), 3.0, GRIS); l.v.bola(cx, cy, 5.0, GRIS); l.centrado(cx as i32, cy as i32 - 26, r as i32, &format!("{ra} cm"), 17, TINTA, 1); }
            Dibujo::Bandera(t) => {
                let bh = h.min(230);
                let bw = (bh * 3 / 2).min(w);
                let (bx, by) = (x + (w - bw) / 2, y + (h - bh) / 2);
                l.v.rect(bx - 2, by - 2, bw + 4, bh + 4, 0xB6C2D1);
                bandera(l, t, bx, by, bw, bh);
            }
            Dibujo::Bits(b) => {
                let a = ((w - 40) / 8).min(78);
                let x0 = x + (w - a * 8) / 2;
                let y0 = y + (h - a - 26) / 2;
                for i in 0..8 { let v = 128 >> i; let si = b & v as u8 != 0; let bx = x0 + i * a; l.centrado(bx, y0, a, &v.to_string(), 16, SUAVE, 0); l.marco(bx + 3, y0 + 24, a - 6, a - 6, 8, if si { c } else { 0xFFFFFF }, GRIS); l.centrado(bx + 3, y0 + 24 + a / 2 - 3 - a * 3 / 10, a - 6, if si { "1" } else { "0" }, a / 2, if si { 0xFFFFFF } else { SUAVE }, 1); }
            }
            Dibujo::Rio(i) => { let i = *i; self.mapa.dibuja(l, x, y, w, h); self.mapa.rios(l, i); }
            Dibujo::Programa(v) => {
                let k = if v.len() as i32 * 26 + 20 <= h { 19 } else { ((h - 20) / v.len().max(1) as i32 * 10 / 14).max(11) };
                let paso = k * 14 / 10;
                let bw = v.iter().map(|t| ancho_rotulo(t, k, 2)).max().unwrap_or(0) + 48;
                let bh = v.len() as i32 * paso + 20;
                let (bx, by) = (x + (w - bw) / 2, y + (h - bh) / 2);
                l.cuadro(bx, by, bw, bh, 10, 0x1E293B);
                for (i, t) in v.iter().enumerate() { l.v.rotulo(bx + 24, by + 10 + i as i32 * paso, t, k, if t.trim_start().contains(':') { 0xFCD34D } else { 0xE2E8F0 }, 2); }
            }
            Dibujo::Lectura(t) => {
                let mut k = 19;
                while k > 12 && l.renglones(t, k, 0, w - 48).len() as i32 * (k * 13 / 10) + 24 > h { k -= 1; }
                let n = l.renglones(t, k, 0, w - 48).len() as i32;
                let bh = n * (k * 13 / 10) + 24;
                l.marco(x, y, w, bh, 10, 0xFFFBEB, 0xF1DFA8);
                l.parrafo(x + 24, y + 12, w - 48, t, k, TINTA, 0, false);
            }
        }
    }
}
/// Seno y coseno de un ángulo contado en vueltas.
pub fn seno_coseno(v: f32) -> (f32, f32) {
    let mut a = v - (v as i32) as f32;
    if a < 0.0 { a += 1.0; }
    let cuarto = |t: f32| { let x = t * core::f32::consts::FRAC_PI_2; let q = x * x; (x * (1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0 * (1.0 - q / 72.0)))), 1.0 - q / 2.0 * (1.0 - q / 12.0 * (1.0 - q / 30.0 * (1.0 - q / 56.0)))) };
    let t = a * 4.0;
    let (s, c) = cuarto(t - (t as i32) as f32);
    match t as i32 & 3 { 0 => (s, c), 1 => (c, -s), 2 => (-s, -c), _ => (-c, s) }
}
fn bandera(l: &mut Lienzo, t: &str, x: i32, y: i32, w: i32, h: i32) {
    let mut p = t.split(' ');
    let clase = p.next().unwrap_or("");
    let v: Vec<(u32, i32)> = p.map(|s| { let (c, g) = s.split_once(':').unwrap_or((s, "1")); (u32::from_str_radix(c, 16).unwrap_or(0), g.parse().unwrap_or(1)) }).collect();
    let total: i32 = v.iter().map(|q| q.1).sum::<i32>().max(1);
    match clase {
        "h" | "v" => { let mut n = 0; for (c, g) in &v { if clase == "h" { let (a, b) = (h * n / total, h * (n + g) / total); l.v.rect(x, y + a, w, b - a, *c); } else { let (a, b) = (w * n / total, w * (n + g) / total); l.v.rect(x + a, y, b - a, h, *c); } n += g; } }
        "n" if v.len() >= 2 => { l.v.rect(x, y, w, h, v[0].0); let (g, cx) = (h / 6, x + w * 36 / 100); if let Some(f) = v.get(2) { let b = g * 2; l.v.rect(cx - b / 2, y, b, h, f.0); l.v.rect(x, y + (h - b) / 2, w, b, f.0); } l.v.rect(cx - g / 2, y, g, h, v[1].0); l.v.rect(x, y + (h - g) / 2, w, g, v[1].0); }
        "o" if v.len() >= 2 => { l.v.rect(x, y, w, h, v[0].0); l.v.bola((x + w / 2) as f32, (y + h / 2) as f32, h as f32 * 0.3, v[1].0); }
        _ => {}
    }
}
impl Juega for Tanda {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        if self.fin {
            let b = self.hechas.iter().filter(|x| **x).count() as u32;
            let e = estrellas(b, CUANTAS as u32);
            l.tarjeta(w / 2 - 230, h / 2 - 150, 460, 330, None);
            l.centrado(0, h / 2 - 126, w, match e { 3 => m.di("¡Perfecto!", "Perfect!", "Perfekt!"), 2 => m.di("¡Muy bien!", "Very good!", "Sehr gut!"), 1 => m.di("¡Bien!", "Good!", "Gut!"), _ => m.di("Sigue practicando", "Keep practising", "Weiter üben") }, 34, m.color, 1);
            for k in 0..3 { l.estrella((w / 2 + (k - 1) * 90) as f32, (h / 2 - 28) as f32, 38.0, e > k as u32); }
            let t = match m.idi { Habla::Es => format!("{b} de {CUANTAS} bien"), Habla::En => format!("{b} out of {CUANTAS}"), Habla::De => format!("{b} von {CUANTAS} richtig") };
            l.centrado(0, h / 2 + 32, w, &t, 22, TINTA, 1);
            l.boton_lleno(w / 2 - 150, h / 2 + 90, 300, 46, m.di("Otra vez", "Again", "Noch einmal"), 19, m.color, A_OTRA);
            return;
        }
        // las diez
        for i in 0..CUANTAS { let c = match self.hechas.get(i) { Some(true) => VERDE, Some(false) => ROJO, None if i == self.hechas.len() => m.color, None => 0xC9D3E0 }; l.v.bola((w - 22 - (CUANTAS - 1 - i) as i32 * 20) as f32, 72.0, if i == self.hechas.len() { 7.5 } else { 6.0 }, c); }
        let (x, y0, an) = (16, 96, w - 32);
        l.tarjeta(x, y0, an, h - y0 - 14, None);
        let (ix, iw) = (x + 24, an - 48);
        let mut y = l.parrafo(ix, y0 + 14, iw, &self.p.pide, if self.p.pide.chars().count() > 130 { 18 } else { 21 }, TINTA, 1, true) + 4;
        if !self.p.grande.is_empty() { let mut k = 40; while k > 18 && ancho_rotulo(&self.p.grande, k, 1) > iw { k -= 1; } l.centrado(ix, y + 2, iw, &self.p.grande, k, m.color, 1); y += k * 13 / 10 + 4; }
        // abajo, lo que se dice al contestar
        let pie = h - 14 - 66;
        if let Some(b) = self.dicho {
            let c = if b { VERDE } else { ROJO };
            l.cuadro(x + 8, pie, an - 16, 58, 10, mezcla(0xFFFFFF, c, 30));
            let buena = self.p.responde.buena();
            let t = if b { m.di("¡Bien!", "Right!", "Richtig!").to_string() } else if buena.is_empty() { m.di("Era aquí.", "It was here.", "Es war hier.").to_string() } else { match m.idi { Habla::Es => format!("Era: {buena}"), Habla::En => format!("It was: {buena}"), Habla::De => format!("Es war: {buena}") } };
            let ancho = an - 190;
            let mut k = 18;
            while k > 12 && ancho_rotulo(&t, k, 1) > ancho { k -= 1; }
            l.v.rotulo(x + 22, pie + 6, &t, k, c, 1);
            if self.p.explica != buena { let mut k = 15; while k > 10 && ancho_rotulo(&self.p.explica, k, 0) > ancho { k -= 1; } l.v.rotulo(x + 22, pie + 32, &self.p.explica, k, TINTA, 0); }
            l.boton_lleno(x + an - 156, pie + 10, 136, 38, m.di("Siguiente", "Next", "Weiter"), 16, c, A_SIGUE);
        }
        // cómo se contesta, y el dibujo en lo que queda
        let libre = self.dicho.is_none();
        match self.p.responde.clone() {
            Responde::Opciones { textos, bien } => {
                let dibujo_grande = !matches!(self.p.dibujo, Dibujo::Nada);
                // en una fila, de dos en dos o una por renglón: lo que quepa sin encoger la letra
                let caben = |n: i32| textos.iter().all(|t| ancho_rotulo(t, 18, 1) <= (iw - (n - 1) * 10) / n - 50);
                let n = textos.len() as i32;
                let cols = if (n == 3 || dibujo_grande) && caben(n) { n } else if n != 3 && caben(2) { 2 } else { 1 };
                let largas = cols == 1;
                let filas = (textos.len() as i32 + cols - 1) / cols;
                let bh = if largas { 40 } else { 50 };
                let alto = filas * (bh + 8);
                let oy = if dibujo_grande { pie - alto - 4 } else { (y + (pie - y - alto) / 2).max(y) };
                if dibujo_grande { self.dibuja_eso(l, m, (ix, y + 4, iw, oy - y - 12)); }
                let bw = (iw - (cols - 1) * 10) / cols;
                for (i, t) in textos.iter().enumerate() {
                    let (bx, by) = (ix + i as i32 % cols * (bw + 10), oy + i as i32 / cols * (bh + 8));
                    let e = libre && l.encima(bx, by, bw, bh);
                    let (f, b, c) = if libre { if e { (m.color, m.color, 0xFFFFFF) } else { (0xFFFFFF, mezcla(0xFFFFFF, m.color, 130), TINTA) } } else if i == bien { (VERDE, VERDE, 0xFFFFFF) } else if self.elegida == Some(i) { (ROJO, ROJO, 0xFFFFFF) } else { (0xFFFFFF, RAYA, SUAVE) };
                    l.boton_de((bx, by, bw, bh), t, if largas { 17 } else { 20 }, f, b, c, if libre { A_OPCION + i as i32 } else { -1 });
                    l.v.rotulo(bx + 9, by + bh / 2 - 7, &(i + 1).to_string(), 12, if libre && !e { SUAVE } else { c }, 0);
                }
            }
            Responde::Escribe { .. } => {
                let hay = !matches!(self.p.dibujo, Dibujo::Nada);
                let oy = if hay { pie - 62 } else { (y + (pie - y - 54) / 2).max(y) };
                if hay { self.dibuja_eso(l, m, (ix, y + 4, iw, oy - y - 14)); }
                let c = match self.dicho { Some(true) => VERDE, Some(false) => ROJO, None => m.color };
                let bw = (iw - 170).min(420);
                let bx = ix + (iw - bw - 160) / 2;
                self.escrito.dibuja(l, bx, oy, bw, 52, c);
                if libre { l.boton_lleno(bx + bw + 12, oy + 4, 148, 44, m.di("Comprobar", "Check", "Prüfen"), 17, m.color, A_VALE); }
            }
            Responde::Ordena { piezas, .. } => {
                // arriba, lo que se va poniendo; abajo, lo que queda
                l.marco(ix, y + 10, iw, 104, 10, 0xF8FAFC, RAYA);
                let fila = |l: &mut Lienzo, v: &[usize], y0: i32, a: i32, lleno: bool| {
                    let (mut px, mut py) = (ix + 12, y0);
                    for (k, &i) in v.iter().enumerate() {
                        let t = &piezas[i];
                        let bw = ancho_rotulo(t, 19, 1) + 26;
                        if px + bw > ix + iw - 8 { px = ix + 12; py += 46; }
                        let a = if libre { a + if a == A_QUITA { k as i32 } else { i as i32 } } else { -1 };
                        if lleno { l.boton_de((px, py, bw, 38), t, 19, mezcla(0xFFFFFF, m.color, 34), m.color, TINTA, a); } else { l.boton(px, py, bw, 38, t, 19, m.color, a); }
                        px += bw + 8;
                    }
                };
                fila(l, &self.orden, y + 20, A_QUITA, true);
                let quedan: Vec<usize> = (0..piezas.len()).filter(|i| !self.orden.contains(i)).collect();
                fila(l, &quedan, y + 132, A_PIEZA, false);
                if libre && quedan.is_empty() { l.boton_lleno(ix + (iw - 180) / 2, y + 140, 180, 46, m.di("Comprobar", "Check", "Prüfen"), 18, m.color, A_VALE); }
                if self.orden.is_empty() { l.centrado(ix, y + 50, iw, m.di("Pulsa las palabras de abajo. Empieza por la que lleva mayúscula.", "Click the words below. Begin with the one with a capital letter.", "Klicke unten auf die Wörter. Beginne mit dem großgeschriebenen."), 16, SUAVE, 0); }
            }
            Responde::Mapa { lon, lat, .. } => {
                let mh = if libre { h - 14 - y - 14 } else { pie - y - 8 };
                self.mapa.dibuja(l, ix, y + 4, iw, mh);
                if !core::mem::replace(&mut self.avisado, true) { let p = self.mapa.punto((lon, lat)); m.anota(&format!("sitio {},{}", p.0 as i32, p.1 as i32)); }
                if let Some(g) = self.tocado { self.mapa.chincheta(l, g, if self.dicho == Some(false) { ROJO } else { VERDE }); }
                if self.dicho == Some(false) { self.mapa.chincheta(l, (lon, lat), VERDE); }
            }
        }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) {
        match a {
            A_SIGUE if self.dicho.is_some() => self.sigue(m),
            A_OTRA => { self.fin = false; self.hechas.clear(); self.ultimas.clear(); self.seguidas = 0; self.otra(m); }
            _ if self.dicho.is_some() || self.fin => {}
            A_VALE => self.comprueba(m),
            A_OPCION..A_PIEZA => { if let Responde::Opciones { bien, .. } = &self.p.responde { let b = *bien as i32 == a; self.elegida = Some(a as usize); self.contesta(b, m); } }
            A_PIEZA..A_QUITA => { let i = (a - A_PIEZA) as usize; if !self.orden.contains(&i) { self.orden.push(i); } }
            A_QUITA..A_VALE => { let k = (a - A_QUITA) as usize; if k < self.orden.len() { self.orden.remove(k); } }
            _ => {}
        }
    }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool {
        if self.fin { if intro(e) { self.pulsa(A_OTRA, m); return true; } return false; }
        if self.dicho.is_some() { if intro(e) || e.letra == 32 { self.sigue(m); return true; } return false; }
        match &self.p.responde {
            Responde::Opciones { textos, .. } => { let n = (e.letra as i32) - '1' as i32; if (0..textos.len() as i32).contains(&n) { self.pulsa(A_OPCION + n, m); return true; } false }
            Responde::Escribe { .. } => { if intro(e) { self.comprueba(m); return true; } self.escrito.tecla(e, 40) }
            Responde::Ordena { .. } => { if intro(e) { self.comprueba(m); return true; } if e.tecla == BORRA { self.orden.pop(); return true; } false }
            _ => false,
        }
    }
    fn raton(&mut self, que: u32, x: i32, y: i32, m: &mut Mando) -> bool {
        if que != PULSA || self.dicho.is_some() || self.fin || !matches!(self.p.responde, Responde::Mapa { .. }) { return false; }
        let Some(g) = self.mapa.grados(x, y) else { return false };
        self.tocado = Some(g);
        self.comprueba(m);
        true
    }
    fn tic(&mut self, ahora: u64, m: &mut Mando) -> bool { if self.pasa > 0 && ahora > self.pasa && !self.fin { self.pasa = 0; self.sigue(m); return true; } false }
    fn ritmo(&self) -> i64 { if self.pasa > 0 { 100 } else { 1000 } }
}
