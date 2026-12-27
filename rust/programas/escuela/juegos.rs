//! Los demás juegos: cálculo contra reloj, parejas, la palabra secreta, sopa de letras, cifras, mecanografía y el explorador del mundo.
use super::*;
use crate::mapas::Mapa;
use crate::teclas::*;
use ru_escuela::juegos::{compara, dedo, llana, marca, mecano, parejas, secretas, sopa, Carta, Juego, Letra, Sopa, BARAJAS, LECCIONES};
use ru_escuela::{cifras, geografia, mapa, pregunta, Pregunta, Responde};

const A_OTRA: i32 = 9000;
const A_CAMBIA: i32 = 9100;
pub fn nuevo(k: Juego, m: &mut Mando) -> Box<dyn Juega> {
    match k {
        Juego::Robot => Box::new(robot::ElRobot::nuevo(m)),
        Juego::Rapido => Box::new(Rapido::nuevo(m)),
        Juego::Parejas => Box::new(Parejas::nuevo(0, m)),
        Juego::Palabra => Box::new(Palabra::nuevo(m.idi, m)),
        Juego::Sopa => Box::new(LaSopa::nuevo(m.idi, m)),
        Juego::Cifras => Box::new(Cifras::nuevo(m)),
        Juego::Mecano => Box::new(Mecano::nuevo((m.nivel as usize + 1).min(LECCIONES), m)),
        Juego::Explorador => Box::new(Explorador::nuevo(false, m)),
    }
}
/// El final de un juego: un cartel con las estrellas y lo conseguido.
fn cartel(l: &mut Lienzo, m: &Mando, est: u32, t: &str, otra: &str) {
    let (w, h) = (l.w, l.h);
    l.tarjeta(w / 2 - 220, h / 2 - 120, 440, 270, Some(m.color));
    for k in 0..3 { l.estrella((w / 2 + (k - 1) * 76) as f32, (h / 2 - 66) as f32, 31.0, est > k as u32); }
    l.parrafo(w / 2 - 200, h / 2 - 16, 400, t, 21, TINTA, 1, true);
    l.boton_lleno(w / 2 - 130, h / 2 + 88, 260, 44, otra, 18, m.color, A_OTRA);
}
/// Unas pestañas a la derecha del título para cambiar de baraja, idioma o lección.
fn pestanas(l: &mut Lienzo, m: &Mando, v: &[&str], sel: usize) {
    let mut x = l.w - 14;
    for (i, t) in v.iter().enumerate().rev() {
        let an = ancho_rotulo(t, 13, 1) + 20;
        x -= an;
        let s = i == sel;
        l.boton_de((x, 59, an, 26), t, 13, if s { m.color } else { 0xFFFFFF }, m.color, if s { 0xFFFFFF } else { m.color }, A_CAMBIA + i as i32);
        x -= 6;
    }
}

// ------------------------------------------------------------------ cálculo contra reloj
struct Rapido { p: Option<Pregunta>, hasta: u64, puntos: u32, dicho: Option<(bool, usize, u64)>, fin: Option<u32>, seg: u64 }
const MINUTO: u64 = 60_000;
impl Rapido {
    fn nuevo(m: &mut Mando) -> Rapido { let mut r = Rapido { p: None, hasta: 0, puntos: 0, dicho: None, fin: None, seg: 0 }; r.otra(m); r }
    fn otra(&mut self, m: &mut Mando) {
        for i in 0..200 { let id = if (m.azar.n(2) + i) % 2 == 0 { "mat.calculo" } else { "mat.tablas" }; if let Some(p) = pregunta(id, m.edad, (self.puntos / 8).min(2), m.idi, &mut m.azar) && matches!(p.responde, Responde::Opciones { .. }) && !p.grande.is_empty() { self.p = Some(p); break; } }
        if let Some(Pregunta { grande, responde: Responde::Opciones { bien, .. }, .. }) = &self.p { m.anota(&format!("rapido {grande} opcion {bien}")); }
    }
}
impl Juega for Rapido {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        if let Some(e) = self.fin { let t = match m.idi { Habla::Es => format!("{} aciertos en un minuto", self.puntos), Habla::En => format!("{} right in one minute", self.puntos), Habla::De => format!("{} richtig in einer Minute", self.puntos) }; cartel(l, m, e, &t, m.di("Otra vez", "Again", "Noch einmal")); return; }
        l.tarjeta(16, 96, w - 32, h - 110, None);
        // el tiempo, en una barra que se va gastando; empieza con la primera respuesta
        let queda = if self.hasta == 0 { MINUTO } else { self.hasta.saturating_sub(ahora_ms()) };
        let an = w - 80;
        l.cuadro(40, 114, an, 14, 7, 0xE2E8F0);
        l.cuadro(40, 114, ((an as u64 * queda / MINUTO) as i32).max(14), 14, 7, if queda < 10_000 { ROJO } else { m.color });
        l.v.rotulo(40, 136, &format!("{} s", queda.div_ceil(1000)), 18, GRIS, 1);
        let t = format!("{} {}", m.di("Aciertos:", "Right:", "Richtig:"), self.puntos);
        l.v.rotulo(w - 40 - ancho_rotulo(&t, 18, 1), 136, &t, 18, VERDE, 1);
        let Some(Pregunta { grande, responde: Responde::Opciones { textos, bien }, .. }) = &self.p else { return };
        l.centrado(16, 96 + (h - 110) / 4, w - 32, grande, 56, TINTA, 1);
        let (bw, bh) = ((w - 32 - 60) / 2, ((h - 110) / 5).min(74));
        for (i, t) in textos.iter().enumerate() {
            let (x, y) = (16 + 24 + (i as i32 % 2) * (bw + 12), h - 34 - bh * 2 - 10 + (i as i32 / 2) * (bh + 10));
            let e = self.dicho.is_none() && l.encima(x, y, bw, bh);
            let (f, b, c) = match self.dicho { Some(_) if i == *bien => (VERDE, VERDE, 0xFFFFFF), Some((false, k, _)) if k == i => (ROJO, ROJO, 0xFFFFFF), _ if e => (m.color, m.color, 0xFFFFFF), _ => (0xFFFFFF, mezcla(0xFFFFFF, m.color, 130), TINTA) };
            l.boton_de((x, y, bw, bh), t, 28, f, b, c, if self.dicho.is_none() { i as i32 } else { -1 });
            l.v.rotulo(x + 9, y + bh / 2 - 7, &(i + 1).to_string(), 12, SUAVE, 0);
        }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) {
        if a == A_OTRA { *self = Rapido::nuevo(m); return; }
        if self.fin.is_some() || self.dicho.is_some() { return; }
        let ahora = ahora_ms();
        if self.hasta == 0 { self.hasta = ahora + MINUTO; }
        if let Some(Pregunta { responde: Responde::Opciones { textos, bien }, .. }) = &self.p && (a as usize) < textos.len() {
            let b = a as usize == *bien;
            if b { self.puntos += 1; }
            m.suena(if b { 'b' } else { 'm' });
            self.dicho = Some((b, a as usize, ahora + if b { 180 } else { 1300 }));
        }
    }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool {
        if self.fin.is_some() { if intro(e) { self.pulsa(A_OTRA, m); return true; } return false; }
        let n = e.letra as i32 - '1' as i32;
        if (0..4).contains(&n) { self.pulsa(n, m); return true; }
        false
    }
    fn tic(&mut self, ahora: u64, m: &mut Mando) -> bool {
        if self.fin.is_some() { return false; }
        if self.hasta > 0 && ahora >= self.hasta { let e = match self.puntos { 0..=6 => 0, 7..=13 => 1, 14..=20 => 2, _ => 3 }; self.fin = Some(e); m.apunta = Some((e, self.puntos)); m.suena('f'); return true; }
        if self.dicho.is_some_and(|d| ahora >= d.2) { self.dicho = None; self.otra(m); return true; }
        let s = ahora / 250;
        core::mem::replace(&mut self.seg, s) != s && self.hasta > 0
    }
    fn ritmo(&self) -> i64 { if self.fin.is_none() && self.hasta > 0 { 60 } else { 1000 } }
}

// ------------------------------------------------------------------ parejas
struct Parejas { baraja: usize, c: Vec<Carta>, hechas: Vec<bool>, vistas: Vec<usize>, tapa: u64, intentos: u32, fin: Option<u32> }
impl Parejas {
    fn nuevo(baraja: usize, m: &mut Mando) -> Parejas {
        let c = parejas(baraja, match m.edad { 0..=9 => 6, 10 | 11 => 8, _ => 10 }, m.edad, m.idi, &mut m.azar);
        m.anota(&format!("parejas {}", c.iter().map(|x| x.pareja.to_string()).collect::<Vec<_>>().join(" ")));
        Parejas { baraja, hechas: alloc::vec![false; c.len()], c, vistas: Vec::new(), tapa: 0, intentos: 0, fin: None }
    }
}
impl Juega for Parejas {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        let v: Vec<&str> = BARAJAS[m.idi as usize].to_vec();
        pestanas(l, m, &v, self.baraja);
        let n = self.c.len() as i32;
        let cols = if n == 20 { 5 } else { 4 };
        let filas = (n + cols - 1) / cols;
        let (cw, ch) = ((w - 28 - (cols - 1) * 10) / cols, (h - 14 - 126 - (filas - 1) * 10) / filas);
        let hechas = self.hechas.iter().filter(|x| **x).count() / 2;
        let t = match m.idi { Habla::Es => format!("Busca las cartas que van juntas.  Parejas: {hechas} de {}  Intentos: {}", n / 2, self.intentos), Habla::En => format!("Find the cards that go together.  Pairs: {hechas} of {}  Tries: {}", n / 2, self.intentos), Habla::De => format!("Finde die Karten, die zusammengehören.  Paare: {hechas} von {}  Versuche: {}", n / 2, self.intentos) };
        l.v.rotulo(18, 97, &t, 15, GRIS, 0);
        for i in 0..self.c.len() {
            let (x, y) = (14 + i as i32 % cols * (cw + 10), 124 + i as i32 / cols * (ch + 10));
            let abierta = self.hechas[i] || self.vistas.contains(&i);
            if abierta {
                let c = if self.hechas[i] { VERDE } else if self.vistas.len() == 2 { ROJO } else { m.color };
                l.marco(x, y, cw, ch, 10, if self.hechas[i] { 0xECFDF3 } else { 0xFFFFFF }, c);
                let t = &self.c[i].texto;
                let mut k = 26;
                while k > 11 && ancho_rotulo(t, k, 1) > cw - 14 { k -= 1; }
                l.centrado(x, y + (ch - k) / 2 - 2, cw, t, k, if self.hechas[i] { VERDE } else { TINTA }, 1);
            } else {
                let e = l.encima(x, y, cw, ch);
                l.cuadro(x, y, cw, ch, 10, if e { mezcla(m.color, 0xFFFFFF, 50) } else { m.color });
                l.marco(x + 5, y + 5, cw - 10, ch - 10, 7, if e { mezcla(m.color, 0xFFFFFF, 50) } else { m.color }, mezcla(m.color, 0xFFFFFF, 110));
                l.estrella((x + cw / 2) as f32, (y + ch / 2) as f32, (ch.min(cw) as f32 * 0.2).min(20.0), true);
                l.zona(x, y, cw, ch, i as i32);
            }
        }
        if let Some(e) = self.fin { let t = match m.idi { Habla::Es => format!("¡Todas! En {} intentos", self.intentos), Habla::En => format!("All of them! In {} tries", self.intentos), Habla::De => format!("Alle! In {} Versuchen", self.intentos) }; cartel(l, m, e, &t, m.di("Otra vez", "Again", "Noch einmal")); }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) {
        if a == A_OTRA { *self = Parejas::nuevo(self.baraja, m); return; }
        if a >= A_CAMBIA { *self = Parejas::nuevo((a - A_CAMBIA) as usize, m); return; }
        let i = a as usize;
        if self.fin.is_some() || self.vistas.len() == 2 || i >= self.c.len() || self.hechas[i] || self.vistas.contains(&i) { return; }
        self.vistas.push(i);
        m.suena('t');
        if self.vistas.len() < 2 { return; }
        self.intentos += 1;
        let (a, b) = (self.vistas[0], self.vistas[1]);
        if self.c[a].pareja != self.c[b].pareja { self.tapa = ahora_ms() + 1200; return; }
        (self.hechas[a], self.hechas[b]) = (true, true);
        self.vistas.clear();
        m.suena('b');
        if self.hechas.iter().all(|x| *x) {
            let n = self.c.len() as u32 / 2;
            let e = if self.intentos * 10 <= n * 17 { 3 } else if self.intentos * 10 <= n * 24 { 2 } else { 1 };
            self.fin = Some(e);
            m.apunta = Some((e, n * 100 / self.intentos.max(1)));
            m.suena('f');
        }
    }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool { if self.fin.is_some() && intro(e) { self.pulsa(A_OTRA, m); return true; } false }
    fn tic(&mut self, ahora: u64, _: &mut Mando) -> bool { if self.vistas.len() == 2 && ahora >= self.tapa { self.vistas.clear(); return true; } false }
    fn ritmo(&self) -> i64 { if self.vistas.len() == 2 { 100 } else { 1000 } }
}

// ------------------------------------------------------------------ la palabra secreta
struct Palabra { idi: Habla, secreta: String, puestas: Vec<(String, Vec<Letra>)>, va: Casilla, fin: Option<u32> }
const AMARILLO: u32 = 0xD19A00;
const NO: u32 = 0x7A8798;
fn color_letra(l: Letra) -> u32 { match l { Letra::Bien => VERDE, Letra::Esta => AMARILLO, Letra::No => NO } }
impl Palabra {
    fn nuevo(idi: Habla, m: &mut Mando) -> Palabra { let v = secretas(m.edad, idi); let s = m.azar.elige(&v).clone(); m.anota(&format!("secreta {s}")); Palabra { idi, secreta: s, puestas: Vec::new(), va: Casilla::default(), fin: None } }
    fn prueba(&mut self, m: &mut Mando) {
        if self.va.t.chars().count() != 5 { return; }
        let t = core::mem::take(&mut self.va.t);
        let r = compara(&self.secreta, &t);
        let bien = r.iter().all(|x| *x == Letra::Bien);
        self.puestas.push((t, r));
        let n = self.puestas.len() as u32;
        if bien || n == 6 { let e = if !bien { 0 } else if n <= 3 { 3 } else if n <= 5 { 2 } else { 1 }; self.fin = Some(e); m.apunta = Some((e, if bien { 7 - n } else { 0 })); m.suena(if bien { 'f' } else { 'm' }); } else { m.suena('t'); }
    }
}
impl Juega for Palabra {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        pestanas(l, m, &["Español", "English", "Deutsch"], self.idi as usize);
        l.centrado(0, 96, w, m.di("Verde: en su sitio. Amarillo: está, pero en otro sitio. Gris: no está. Las tildes no cuentan.", "Green: right place. Yellow: wrong place. Grey: not in the word.", "Grün: am richtigen Platz. Gelb: an einem anderen Platz. Grau: kommt nicht vor."), if w < 760 { 12 } else { 14 }, GRIS, 0);
        let filas: &[&str] = match self.idi { Habla::Es => &["qwertyuiop", "asdfghjklñ", "<zxcvbnm>"], Habla::En => &["qwertyuiop", "asdfghjkl", "<zxcvbnm>"], Habla::De => &["qwertzuiop", "asdfghjkl", "<yxcvbnm>"] };
        let kh = ((h - 122) / 11).clamp(28, 44);
        let c = ((h - 122 - 3 * (kh + 5) - 22) / 6 - 5).clamp(26, 58);
        let x0 = (w - 5 * (c + 5) + 5) / 2;
        for f in 0..6usize {
            let y = 118 + f as i32 * (c + 5);
            let (t, r): (Vec<char>, Option<&Vec<Letra>>) = match self.puestas.get(f) { Some((t, r)) => (t.chars().collect(), Some(r)), None if f == self.puestas.len() => (self.va.t.chars().collect(), None), None => (Vec::new(), None) };
            for i in 0..5usize {
                let x = x0 + i as i32 * (c + 5);
                let k = r.map(|r| color_letra(r[i]));
                l.marco(x, y, c, c, 7, k.unwrap_or(0xFFFFFF), k.unwrap_or(if t.get(i).is_some() { m.color } else { 0xC3CEDC }));
                if let Some(q) = t.get(i) { let s: String = q.to_uppercase().collect(); l.centrado(x, y + c / 5 - 1, c, &s, c * 6 / 10, if r.is_some() { 0xFFFFFF } else { TINTA }, 1); }
            }
        }
        // el teclado, con lo que ya se sabe de cada letra
        let kw = ((w - 40) / 10 - 5).min(58);
        for (f, t) in filas.iter().enumerate() {
            let n = t.chars().count() as i32;
            let mut x = (w - n * (kw + 5) + 5) / 2;
            let y = h - 12 - (3 - f as i32) * (kh + 5);
            for q in t.chars() {
                let sabe = self.puestas.iter().flat_map(|(t, r)| t.chars().zip(r)).filter(|(k, _)| *k == q).map(|x| *x.1).fold(None, |a, b| match (a, b) { (Some(Letra::Bien), _) | (_, Letra::Bien) => Some(Letra::Bien), (Some(Letra::Esta), _) | (_, Letra::Esta) => Some(Letra::Esta), _ => Some(Letra::No) });
                let s = match q { '<' => "←".to_string(), '>' => "OK".to_string(), q => q.to_uppercase().collect() };
                let (f, c) = match sabe { Some(k) => (color_letra(k), 0xFFFFFF), None if q == '>' => (m.color, 0xFFFFFF), None => (0xFFFFFF, TINTA) };
                l.boton_de((x, y, kw, kh), &s, 17, f, if f == 0xFFFFFF { 0xC3CEDC } else { f }, c, q as i32);
                x += kw + 5;
            }
        }
        if let Some(e) = self.fin { let s = self.secreta.to_uppercase(); let t = if e > 0 { match m.idi { Habla::Es => format!("¡Sí! Era {s}"), Habla::En => format!("Yes! It was {s}"), Habla::De => format!("Ja! Es war {s}") } } else { match m.idi { Habla::Es => format!("Era {s}. ¡A por otra!"), Habla::En => format!("It was {s}. Try another!"), Habla::De => format!("Es war {s}. Auf zum nächsten!") } }; cartel(l, m, e, &t, m.di("Otra palabra", "Another word", "Neues Wort")); }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) {
        if a >= A_CAMBIA { *self = Palabra::nuevo(Habla::TODAS[(a - A_CAMBIA) as usize % 3], m); return; }
        if a == A_OTRA { *self = Palabra::nuevo(self.idi, m); return; }
        if self.fin.is_some() { return; }
        match char::from_u32(a as u32) { Some('<') => { self.va.t.pop(); } Some('>') => self.prueba(m), Some(c) if self.va.t.chars().count() < 5 => self.va.t.push(c), _ => {} }
    }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool {
        if self.fin.is_some() { if intro(e) { self.pulsa(A_OTRA, m); return true; } return false; }
        if intro(e) { self.prueba(m); return true; }
        if e.tecla == BORRA { self.va.t.pop(); return true; }
        let Some(c) = letra(e) else { return false };
        for c in llana(&c.to_string()).chars() { if (c.is_ascii_lowercase() || (c == 'ñ' && self.idi == Habla::Es)) && self.va.t.chars().count() < 5 { self.va.t.push(c); } }
        true
    }
}

// ------------------------------------------------------------------ sopa de letras
struct LaSopa { idi: Habla, s: Sopa, halladas: Vec<bool>, desde: Option<usize>, encima: Option<usize>, arrastra: bool, sitio: (i32, i32, i32), empieza: u64, fin: Option<(u32, u64)> }
impl LaSopa {
    fn nuevo(idi: Habla, m: &mut Mando) -> LaSopa {
        let s = sopa(m.edad, idi, &mut m.azar);
        m.anota(&format!("sopa lado {}: {}", s.lado, s.palabras.iter().map(|p| format!("{} {} {}", p.0, p.1, p.2)).collect::<Vec<_>>().join(", ")));
        LaSopa { idi, halladas: alloc::vec![false; s.palabras.len()], s, desde: None, encima: None, arrastra: false, sitio: (0, 0, 1), empieza: ahora_ms(), fin: None }
    }
    fn casilla(&self, x: i32, y: i32) -> Option<usize> { let (x0, y0, c) = self.sitio; let n = self.s.lado as i32; (x >= x0 && y >= y0 && x < x0 + n * c && y < y0 + n * c).then(|| ((y - y0) / c * n + (x - x0) / c) as usize) }
    fn mira(&mut self, a: usize, b: usize, m: &mut Mando) {
        let i = self.s.palabras.iter().position(|p| (p.1, p.2) == (a, b) || (p.1, p.2) == (b, a));
        let Some(i) = i.filter(|&i| !self.halladas[i]) else { return };
        self.halladas[i] = true;
        m.suena('b');
        if self.halladas.iter().all(|x| *x) {
            let s = (ahora_ms() - self.empieza) / 1000;
            let por = s / self.halladas.len() as u64;
            let e = if por <= 15 { 3 } else if por <= 30 { 2 } else { 1 };
            self.fin = Some((e, s));
            m.apunta = Some((e, (self.halladas.len() as u64 * 600 / s.max(10)) as u32));
            m.suena('f');
        }
    }
}
impl Juega for LaSopa {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        pestanas(l, m, &["Español", "English", "Deutsch"], self.idi as usize);
        let n = self.s.lado as i32;
        let c = ((h - 96 - 30) / n).min((w - 230) / n);
        let (x0, y0) = (22, 100 + (h - 126 - c * n) / 2);
        self.sitio = (x0, y0, c);
        l.tarjeta(x0 - 8, y0 - 8, c * n + 16, c * n + 16, None);
        let medio = |i: usize| ((x0 + i as i32 % n * c + c / 2) as f32, (y0 + i as i32 / n * c + c / 2) as f32);
        for (p, si) in self.s.palabras.iter().zip(&self.halladas) { if *si { l.v.trazo(medio(p.1), medio(p.2), c as f32 * 0.78, 0xBBE7C9); } }
        if let (Some(a), Some(b)) = (self.desde, self.encima.or(self.desde)) { let b = if self.s.entre(a, b).is_some() { b } else { a }; l.v.trazo(medio(a), medio(b), c as f32 * 0.78, 0xFDE08A); }
        for (i, q) in self.s.letras.iter().enumerate() { let p = medio(i); l.centrado(p.0 as i32 - c / 2, p.1 as i32 - c * 35 / 100, c, &q.to_string(), c * 6 / 10, TINTA, 1); }
        let x = x0 + c * n + 28;
        let an = w - x - 14;
        let mut y = l.parrafo(x, 100, an, &self.s.tema, 21, m.color, 1, false) + 4;
        y = l.parrafo(x, y, an, m.di("Arrastra de la primera letra a la última, o pulsa una y luego la otra.", "Drag from the first letter to the last, or click one and then the other.", "Ziehe vom ersten bis zum letzten Buchstaben oder klicke erst den einen, dann den anderen an."), 14, SUAVE, 0, false) + 8;
        let paso = ((h - 20 - y) / self.s.palabras.len() as i32).min(28);
        for (p, si) in self.s.palabras.iter().zip(&self.halladas) { let k = 17.min(paso - 4); let a = l.v.rotulo(x + 4, y, &p.0, k, if *si { VERDE } else { TINTA }, 1); if *si { l.v.rect(x + 2, y + k * 6 / 10, a + 4, 2, VERDE); } y += paso; }
        if let Some((e, s)) = self.fin { let t = match m.idi { Habla::Es => format!("¡Todas! En {s} segundos"), Habla::En => format!("All of them! In {s} seconds"), Habla::De => format!("Alle! In {s} Sekunden") }; cartel(l, m, e, &t, m.di("Otra sopa", "Another one", "Neues Rätsel")); }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) { if a >= A_CAMBIA { *self = LaSopa::nuevo(Habla::TODAS[(a - A_CAMBIA) as usize % 3], m); } else if a == A_OTRA { *self = LaSopa::nuevo(self.idi, m); } }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool { if self.fin.is_some() && intro(e) { self.pulsa(A_OTRA, m); return true; } false }
    fn raton(&mut self, que: u32, x: i32, y: i32, m: &mut Mando) -> bool {
        if self.fin.is_some() { return false; }
        let k = self.casilla(x, y);
        match que {
            PULSA => match (self.desde, k) { (Some(a), Some(b)) if a != b => { self.mira(a, b, m); (self.desde, self.encima) = (None, None); } _ => { self.desde = k; self.encima = k; self.arrastra = k.is_some(); } },
            MUEVE => { if self.desde.is_none() || k == self.encima { return false; } self.encima = k; }
            SUELTA => { if !self.arrastra { return false; } self.arrastra = false; if let (Some(a), Some(b)) = (self.desde, k) && a != b { self.mira(a, b, m); (self.desde, self.encima) = (None, None); } }
            _ => return false,
        }
        true
    }
}

// ------------------------------------------------------------------ cifras
struct Cifras { r: cifras::Reto, v: Vec<Option<i64>>, atras: Vec<(Vec<Option<i64>>, String)>, una: Option<usize>, op: Option<char>, ronda: u32, bien: u32, /** acertada o enseñada */ dicho: Option<bool>, avisa: bool, fin: Option<u32> }
const OPS: [char; 4] = ['+', '-', '×', ':'];
const RONDAS: u32 = 5;
impl Cifras {
    fn nuevo(m: &mut Mando) -> Cifras { let r = Self::reto(m); Cifras { v: r.fichas.iter().map(|x| Some(*x)).collect(), r, atras: Vec::new(), una: None, op: None, ronda: 1, bien: 0, dicho: None, avisa: false, fin: None } }
    fn reto(m: &mut Mando) -> cifras::Reto { let r = cifras::nuevo(m.edad, m.nivel, &mut m.azar); m.anota(&format!("cifras {:?} meta {}: {}", r.fichas, r.meta, r.solucion.iter().map(|s| format!("{}{}{}={}", s.0, s.1, s.2, s.3)).collect::<Vec<_>>().join(", "))); r }
    fn ficha(&mut self, i: usize, m: &mut Mando) {
        let Some(Some(b)) = self.v.get(i).copied() else { return };
        self.avisa = false;
        let (Some(j), Some(op)) = (self.una, self.op) else { self.una = Some(i); return };
        if i == j { self.una = None; self.op = None; return; }
        let a = self.v[j].unwrap_or(0);
        let Some(z) = cifras::opera(a, op, b) else { self.avisa = true; self.op = None; m.suena('m'); return };
        self.atras.push((self.v.clone(), format!("{a} {op} {b} = {z}")));
        self.v[j] = None;
        self.v[i] = Some(z);
        (self.una, self.op) = (Some(i), None);
        m.suena('t');
        if z == self.r.meta { self.dicho = Some(true); self.bien += 1; m.suena('b'); }
    }
    fn sigue(&mut self, m: &mut Mando) {
        if self.ronda == RONDAS { let e = estrellas(self.bien, RONDAS); self.fin = Some(e); m.nivel = if self.bien == RONDAS { (m.nivel + 1).min(2) } else if self.bien < 2 { m.nivel.saturating_sub(1) } else { m.nivel }; m.apunta = Some((e, self.bien)); m.suena('f'); return; }
        let (ronda, bien) = (self.ronda + 1, self.bien);
        *self = Cifras { ronda, bien, ..Cifras::nuevo(m) };
    }
}
const C_OP: i32 = 100;
const C_ATRAS: i32 = 200;
const C_RINDE: i32 = 201;
const C_SIGUE: i32 = 202;
impl Juega for Cifras {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        if let Some(e) = self.fin { let t = match m.idi { Habla::Es => format!("{} de {RONDAS} conseguidas", self.bien), Habla::En => format!("{} out of {RONDAS}", self.bien), Habla::De => format!("{} von {RONDAS} geschafft", self.bien) }; cartel(l, m, e, &t, m.di("Otra vez", "Again", "Noch einmal")); return; }
        let t = match m.idi { Habla::Es => format!("Ronda {} de {RONDAS}", self.ronda), Habla::En => format!("Round {} of {RONDAS}", self.ronda), Habla::De => format!("Runde {} von {RONDAS}", self.ronda) };
        l.v.rotulo(w - 20 - ancho_rotulo(&t, 16, 1), 63, &t, 16, GRIS, 1);
        l.tarjeta(16, 96, w - 32, h - 110, None);
        l.centrado(16, 106, w - 32, m.di("Llega a este número con las fichas. Cada una se usa una sola vez.", "Reach this number with the tiles. Each one is used only once.", "Erreiche diese Zahl mit den Steinen. Jeder darf nur einmal benutzt werden."), 15, GRIS, 0);
        l.cuadro(w / 2 - 90, 130, 180, 66, 12, 0x1E293B);
        l.centrado(w / 2 - 90, 138, 180, &self.r.meta.to_string(), 46, 0xFCD34D, 2);
        let n = self.v.len() as i32;
        let a = ((w - 100) / n - 10).min(92);
        let x0 = (w - n * (a + 10) + 10) / 2;
        let ah = (a * 7 / 10).min((h - 330).max(40));
        for i in 0..self.v.len() {
            let (x, y) = (x0 + i as i32 * (a + 10), 210);
            let Some(q) = self.v[i] else { l.marco(x, y, a, ah, 10, 0xF4F7FB, RAYA); continue };
            let sel = self.una == Some(i);
            let e = l.encima(x, y, a, ah) && self.dicho.is_none();
            l.boton_de((x, y, a, ah), &q.to_string(), 27, if sel { m.color } else if e { mezcla(0xFFFFFF, m.color, 40) } else { 0xFFFFFF }, m.color, if sel { 0xFFFFFF } else { TINTA }, if self.dicho.is_none() { i as i32 } else { -1 });
        }
        let y = 210 + ah + 12;
        for (i, o) in OPS.iter().enumerate() { let sel = self.op == Some(*o); let puede = self.una.is_some() && self.dicho.is_none(); let c = if puede { 0x0F766E } else { 0xB9C4D3 }; l.boton_de((w / 2 - 134 + i as i32 * 68, y, 60, 42), &o.to_string(), 26, if sel { c } else { 0xFFFFFF }, c, if sel { 0xFFFFFF } else { c }, if puede { C_OP + i as i32 } else { -1 }); }
        // las cuentas que se van haciendo, o la solución
        let yc = y + 52;
        let cuentas: Vec<String> = if self.dicho == Some(false) { self.r.solucion.iter().map(|s| format!("{} {} {} = {}", s.0, s.1, s.2, s.3)).collect() } else { self.atras.iter().map(|x| x.1.clone()).collect() };
        let t = cuentas.join("     ");
        let mut k = 19;
        while k > 12 && ancho_rotulo(&t, k, 1) > w - 70 { k -= 1; }
        l.centrado(16, yc, w - 32, &t, k, if self.dicho == Some(false) { ROJO } else { TINTA }, 1);
        let yb = h - 66;
        match self.dicho {
            Some(b) => { l.v.rotulo(40, yb + 8, if b { m.di("¡Conseguido!", "You did it!", "Geschafft!") } else { m.di("Se podía así.", "It could be done like this.", "So wäre es gegangen.") }, 20, if b { VERDE } else { ROJO }, 1); l.boton_lleno(w - 196, yb, 156, 42, m.di("Siguiente", "Next", "Weiter"), 17, if b { VERDE } else { m.color }, C_SIGUE); }
            None => {
                l.boton(40, yb, 150, 38, m.di("Deshacer", "Undo", "Rückgängig"), 15, GRIS, C_ATRAS);
                l.boton(w - 230, yb, 190, 38, m.di("Ver la solución", "Show the solution", "Lösung zeigen"), 15, GRIS, C_RINDE);
                if self.avisa { l.centrado(196, yb + 10, w - 432, m.di("Esa cuenta no sale entera", "That is not a whole number", "Das ergibt keine ganze Zahl"), 14, ROJO, 1); }
            }
        }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) {
        match a {
            A_OTRA => *self = Cifras::nuevo(m),
            C_SIGUE => self.sigue(m),
            _ if self.dicho.is_some() || self.fin.is_some() => {}
            C_ATRAS => { if let Some((v, _)) = self.atras.pop() { self.v = v; } (self.una, self.op, self.avisa) = (None, None, false); }
            C_RINDE => { self.dicho = Some(false); m.suena('m'); }
            C_OP..C_ATRAS => { if self.una.is_some() { self.op = OPS.get((a - C_OP) as usize).copied(); } }
            _ => self.ficha(a as usize, m),
        }
    }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool {
        if intro(e) { if self.fin.is_some() { self.pulsa(A_OTRA, m); } else if self.dicho.is_some() { self.sigue(m); } else { return false; } return true; }
        if e.tecla == BORRA { self.pulsa(C_ATRAS, m); return true; }
        let i = match letra(e) { Some('+') => 0, Some('-') => 1, Some('*' | 'x' | 'X') => 2, Some(':' | '/') => 3, _ => return false };
        self.pulsa(C_OP + i, m);
        true
    }
}

// ------------------------------------------------------------------ mecanografía
struct Mecano { lec: usize, v: Vec<&'static str>, k: usize, puestas: Vec<char>, fallo: bool, letras: u32, fallos: u32, empieza: u64, fin: Option<(u32, u32, u32)> }
const DEDOS: [u32; 9] = [0xDB2777, 0xEA580C, 0xCA8A04, 0x16A34A, 0x0891B2, 0x2563EB, 0x7C3AED, 0xBE123C, 0x64748B];
/// Cómo sale lo que no está en una tecla a la vista: mayúsculas, tildes y signos.
fn pista(c: char, idi: Habla) -> Option<&'static str> {
    let es = idi == Habla::Es;
    Some(match c {
        c if idi == Habla::De => match c {
            '?' => "? ist rechts neben der 0, mit Umschalt.",
            '!' => "! ist auf der Taste 1, mit Umschalt.",
            ':' | ';' => "Umschalt und der Punkt (:) oder das Komma (;).",
            c if c.is_uppercase() => "Großbuchstabe: Halte Umschalt mit dem kleinen Finger der anderen Hand.",
            _ => return None,
        },
        'á' | 'é' | 'í' | 'ó' | 'ú' if es => "Tilde: pulsa la tecla ´ (a la derecha de la Ñ) y después la vocal.",
        'ü' if es => "Diéresis: Mayús y la tecla ´ (a la derecha de la Ñ), y después la u.",
        '¿' => "¿ está dos teclas a la derecha del 0, con Mayús.",
        '¡' => "¡ está dos teclas a la derecha del 0.",
        '?' if es => "? está a la derecha del 0, con Mayús.",
        '!' if es => "! está en la tecla del 1, con Mayús.",
        ':' | ';' if es => "Mayús con el punto (:) o con la coma (;).",
        '?' => "? is Shift and the key next to the right Shift key.",
        '!' => "! is Shift and 1.",
        '\'' => "The apostrophe is to the right of the ; key.",
        c if c.is_uppercase() => if es { "Mayúscula: mantén Mayús con el meñique de la otra mano." } else { "Capital letter: hold Shift with your other little finger." },
        _ => return None,
    })
}
impl Mecano {
    fn nuevo(lec: usize, m: &mut Mando) -> Mecano {
        let mut v = mecano(lec, m.idi);
        if lec > 1 { m.azar.baraja(&mut v); }
        v.truncate(3);
        m.anota(&format!("mecano leccion {lec}: {}", v.join(" / ")));
        Mecano { lec, v, k: 0, puestas: Vec::new(), fallo: false, letras: 0, fallos: 0, empieza: 0, fin: None }
    }
    fn toca(&self) -> Option<char> { self.v.get(self.k).and_then(|t| t.chars().nth(self.puestas.len())) }
}
impl Juega for Mecano {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        let n: Vec<String> = (1..=LECCIONES).map(|i| i.to_string()).collect();
        let n: Vec<&str> = n.iter().map(|x| x.as_str()).collect();
        pestanas(l, m, &n, self.lec - 1);
        if let Some((e, ppm, por)) = self.fin { let t = match m.idi { Habla::Es => format!("{ppm} palabras por minuto\n{por} % de aciertos"), Habla::En => format!("{ppm} words per minute\n{por} % right"), Habla::De => format!("{ppm} Wörter pro Minute\n{por} % richtig") }; cartel(l, m, e, &t, if e >= 2 && self.lec < LECCIONES { m.di("Siguiente lección", "Next lesson", "Nächste Lektion") } else { m.di("Otra vez", "Again", "Noch einmal") }); return; }
        l.tarjeta(16, 96, w - 32, h - 110, None);
        let ayuda = self.toca().and_then(|c| pista(c, m.idi));
        l.centrado(16, 104, w - 32, ayuda.unwrap_or(m.di("Escribe sin mirar las teclas. Los índices descansan en la F y la J.", "Type without looking at the keys. Your index fingers rest on F and J.", "Tippe, ohne auf die Tasten zu schauen. Die Zeigefinger ruhen auf F und J.")), if w < 760 { 13 } else { 15 }, if ayuda.is_some() { m.color } else { SUAVE }, ayuda.is_some() as i32);
        // las frases: la que toca, en grande y de ancho fijo
        let largo = self.v.iter().map(|t| t.chars().count()).max().unwrap_or(1) as i32;
        let k = ((w - 80) * 10 / largo / 6).clamp(13, 27);
        let paso = ancho_rotulo("n", k, 2).max(1);
        for (i, t) in self.v.iter().enumerate() {
            let y = 130 + i as i32 * (k * 3 / 2);
            let x0 = (w - t.chars().count() as i32 * paso) / 2;
            for (j, c) in t.chars().enumerate() {
                let x = x0 + j as i32 * paso;
                let (toca, ya) = (i == self.k && j == self.puestas.len(), i < self.k || (i == self.k && j < self.puestas.len()));
                if toca { l.cuadro(x - 1, y - 2, paso + 2, k * 13 / 10 + 2, 4, if self.fallo { ROJO } else { m.color }); }
                l.v.rotulo(x, y, &c.to_string(), k, if toca { 0xFFFFFF } else if ya { 0x86B894 } else if i == self.k { TINTA } else { 0x94A3B8 }, 2);
            }
        }
        // el teclado con los colores de los dedos
        let filas: [&str; 4] = match m.idi { Habla::Es => ["1234567890", "qwertyuiop", "asdfghjklñ", "zxcvbnm,.-"], Habla::En => ["1234567890", "qwertyuiop", "asdfghjkl;", "zxcvbnm,./"], Habla::De => ["1234567890ß", "qwertzuiopü", "asdfghjklöä", "yxcvbnm,.-"] };
        let y0 = 130 + 3 * (k * 3 / 2) + 6;
        let largas = filas.iter().map(|f| f.chars().count()).max().unwrap_or(10) as i32;
        let kh = ((h - 26 - y0) / 5 - 5).clamp(18, 46);
        let kw = ((w - 150) / largas - 5).min(62);
        let toca = self.toca();
        // las mayúsculas y las tildes, por su tecla
        let base = toca.and_then(|c| if m.idi == Habla::Es { llana(&c.to_string()).chars().next() } else { c.to_lowercase().next() });
        let x0 = (w - largas * (kw + 5) - 40) / 2;
        for (f, t) in filas.iter().enumerate() {
            for (i, c) in t.chars().enumerate() {
                let (x, y) = (x0 + i as i32 * (kw + 5) + f as i32 * 13, y0 + f as i32 * (kh + 5));
                let d = DEDOS[dedo(c, m.idi).min(8)];
                let es = base == Some(c);
                l.marco(x, y, kw, kh, 6, if es { d } else { mezcla(0xFFFFFF, d, 36) }, d);
                let s = if c == 'ß' { c.to_string() } else { c.to_uppercase().collect() };
                let g = (kh * 5 / 10).min(20);
                l.centrado(x, y + (kh - g) / 2 - 1, kw, &s, g, if es { 0xFFFFFF } else { TINTA }, 1);
                if matches!(c, 'f' | 'j') { l.v.rect(x + kw / 2 - 6, y + kh - 5, 12, 2, if es { 0xFFFFFF } else { TINTA }); }
            }
        }
        let y = y0 + 4 * (kh + 5);
        let es = base == Some(' ');
        l.marco(x0 + 2 * (kw + 5), y, 6 * (kw + 5), kh.min(h - 22 - y), 6, if es { DEDOS[8] } else { mezcla(0xFFFFFF, DEDOS[8], 36) }, DEDOS[8]);
        if self.empieza > 0 { let (p, a) = marca(self.letras, self.fallos, ahora_ms() - self.empieza); let t = match m.idi { Habla::Es => format!("{p} p/m   {a} %"), Habla::En => format!("{p} wpm   {a} %"), Habla::De => format!("{p} W/min   {a} %") }; l.v.rotulo(330.min(w / 2 - 60), 64, &t, 15, GRIS, 1); }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) {
        if a >= A_CAMBIA { *self = Mecano::nuevo((a - A_CAMBIA) as usize + 1, m); }
        else if a == A_OTRA { let n = if self.fin.is_some_and(|f| f.0 >= 2) { (self.lec + 1).min(LECCIONES) } else { self.lec }; *self = Mecano::nuevo(n, m); }
    }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool {
        if self.fin.is_some() { if intro(e) { self.pulsa(A_OTRA, m); return true; } return false; }
        let (Some(c), Some(t)) = (letra(e), self.toca()) else { return false };
        if self.empieza == 0 { self.empieza = ahora_ms(); }
        if c != t { if !self.fallo { self.fallos += 1; } self.fallo = true; m.suena('m'); return true; }
        self.fallo = false;
        self.letras += 1;
        self.puestas.push(c);
        if self.toca().is_none() { self.k += 1; self.puestas.clear(); if self.k < self.v.len() { m.suena('t'); } }
        if self.k >= self.v.len() {
            let (p, a) = marca(self.letras, self.fallos, ahora_ms() - self.empieza);
            let e = if a >= 97 { 3 } else if a >= 92 { 2 } else if a >= 85 { 1 } else { 0 };
            self.fin = Some((e, p, a));
            // se recuerda por qué lección se va
            m.nivel = if e >= 2 { self.lec as u32 } else { self.lec as u32 - 1 }.min(2);
            m.apunta = Some((e, p));
            m.suena('f');
        }
        true
    }
}

// ------------------------------------------------------------------ explorador del mundo
struct Explorador { avisado: bool, mapa: Mapa, sitios: Vec<(String, f32, f32)>, k: usize, puntos: u32, dicho: Option<((f32, f32), u32, u32)>, fin: Option<u32> }
const VIAJES: usize = 8;
impl Explorador {
    fn nuevo(espana: bool, m: &mut Mando) -> Explorador {
        let mut v = geografia::sitios(espana, m.edad, m.idi);
        m.azar.baraja(&mut v);
        v.truncate(VIAJES);
        let e = Explorador { avisado: false, mapa: Mapa::nuevo(espana), sitios: v, k: 0, puntos: 0, dicho: None, fin: None };
        e.di(m);
        e
    }
    fn di(&self, m: &Mando) { if let Some(s) = self.sitios.get(self.k) { m.anota(&format!("explorador {} {} {}", s.0, s.1, s.2)); } }
    fn sigue(&mut self, m: &mut Mando) {
        if self.dicho.take().is_none() { return; }
        self.k += 1;
        if self.k < self.sitios.len() { self.avisado = false; self.di(m); return; }
        let por = self.puntos / self.sitios.len().max(1) as u32;
        let e = match por { 90.. => 3, 75..=89 => 2, 55..=74 => 1, _ => 0 };
        self.fin = Some(e);
        m.apunta = Some((e, self.puntos));
        m.suena('f');
    }
}
impl Juega for Explorador {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        pestanas(l, m, &[m.di("Mundo", "World", "Welt"), m.di("España", "Spain", "Spanien")], self.mapa.espana as usize);
        if let Some(e) = self.fin { let t = match m.idi { Habla::Es => format!("{} puntos de {}", self.puntos, self.sitios.len() * 100), Habla::En => format!("{} points out of {}", self.puntos, self.sitios.len() * 100), Habla::De => format!("{} von {} Punkten", self.puntos, self.sitios.len() * 100) }; cartel(l, m, e, &t, m.di("Otro viaje", "Another trip", "Neue Reise")); return; }
        let Some(s) = self.sitios.get(self.k) else { return };
        l.tarjeta(14, 96, w - 28, 44, None);
        let t = match self.dicho { None => match m.idi { Habla::Es => format!("¿Dónde está {}?", s.0), Habla::En => format!("Where is {}?", s.0), Habla::De => format!("Wo ist {}?", s.0) }, Some((_, km, p)) => match m.idi { Habla::Es => format!("{}: a unos {km} km. +{p} puntos", s.0), Habla::En => format!("{}: about {km} km away. +{p} points", s.0), Habla::De => format!("{}: etwa {km} km entfernt. +{p} Punkte", s.0) } };
        let mut k = 20;
        while k > 12 && ancho_rotulo(&t, k, 1) > w - 260 { k -= 1; }
        l.v.rotulo(30, 96 + (44 - k) / 2 - 1, &t, k, TINTA, 1);
        let r = format!("{} / {}    {}", self.k + 1, self.sitios.len(), self.puntos);
        if self.dicho.is_some() { l.boton_lleno(w - 150, 101, 126, 34, m.di("Siguiente", "Next", "Weiter"), 15, m.color, 1); } else { l.v.rotulo(w - 32 - ancho_rotulo(&r, 16, 1), 109, &r, 16, GRIS, 1); }
        self.mapa.dibuja(l, 14, 150, w - 28, h - 164);
        if !core::mem::replace(&mut self.avisado, true) { let p = self.mapa.punto((s.1, s.2)); m.anota(&format!("sitio {},{}", p.0 as i32, p.1 as i32)); }
        if let Some((g, ..)) = self.dicho { let (a, b) = (self.mapa.punto(g), self.mapa.punto((s.1, s.2))); l.v.trazo(a, b, 2.0, ROJO); self.mapa.chincheta(l, g, ROJO); self.mapa.chincheta(l, (s.1, s.2), VERDE); }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) { if a >= A_CAMBIA { *self = Explorador::nuevo(a == A_CAMBIA + 1, m); } else if a == A_OTRA { *self = Explorador::nuevo(self.mapa.espana, m); } else if a == 1 { self.sigue(m); } }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool { if !intro(e) && e.letra != 32 { return false; } if self.fin.is_some() { self.pulsa(A_OTRA, m); } else { self.sigue(m); } true }
    fn raton(&mut self, que: u32, x: i32, y: i32, m: &mut Mando) -> bool {
        if que != PULSA || self.dicho.is_some() || self.fin.is_some() { return false; }
        let (Some(g), Some(s)) = (self.mapa.grados(x, y), self.sitios.get(self.k)) else { return false };
        let d = mapa::lejos(g, (s.1, s.2));
        // en España los sitios están mucho más juntos
        let (libre, cuesta) = if self.mapa.espana { (0.35, 22.0) } else { (3.0, 2.2) };
        let p = (100.0 - (d - libre).max(0.0) * cuesta).clamp(0.0, 100.0) as u32;
        self.puntos += p;
        self.dicho = Some((g, (d * 111.0 / 10.0) as u32 * 10, p));
        m.suena(if p >= 50 { 'b' } else { 'm' });
        true
    }
}
