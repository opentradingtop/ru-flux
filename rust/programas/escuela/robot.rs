//! El juego del robot: a la izquierda el tablero; a la derecha los bloques y el programa que se va escribiendo.
use super::*;
use crate::teclas::*;
use ru_escuela::robot::{corre, cuantos, Acaba, Bloque, Cuadro, NIVELES};

const A_PON: i32 = 0;
const A_LINEA: i32 = 100;
const A_MENOS: i32 = 200;
const A_MAS: i32 = 300;
const A_NIVEL: i32 = 400;
const A_ANDA: i32 = 500;
const A_QUITA: i32 = 501;
const A_VACIA: i32 = 502;
const A_SIGUIENTE: i32 = 503;
const PASO: u64 = 260;
pub struct ElRobot { k: usize, hechos: usize, p: Vec<Bloque>, /** dónde entra el siguiente */ aqui: usize, anda: Option<(Vec<Cuadro>, Acaba, usize, u64)>, dice: Option<Acaba>, /** el último recorrido: el robot se queda donde acabó hasta que se toque algo */ quedo: Vec<Cuadro> }
impl ElRobot {
    pub fn nuevo(m: &mut Mando) -> ElRobot {
        let hechos = (m.record as usize).min(NIVELES.len());
        let r = ElRobot { k: hechos.min(NIVELES.len() - 1), hechos, p: Vec::new(), aqui: 0, anda: None, dice: None, quedo: Vec::new() };
        r.di_nivel(m);
        r
    }
    fn di_nivel(&self, m: &Mando) { m.anota(&format!("robot nivel {}", self.k + 1)); }
    fn pon(&mut self, b: Bloque) {
        if cuantos(&self.p) >= NIVELES[self.k].limite { return; }
        self.p.insert(self.aqui, b);
        self.aqui += 1;
        if matches!(b, Bloque::Repite(_) | Bloque::Mientras) { self.p.insert(self.aqui, Bloque::Fin); }
        self.dice = None;
    }
    /// Quita el bloque de antes del cursor; si abre o cierra, con su pareja, y lo de dentro se queda.
    fn quita(&mut self) {
        if self.aqui == 0 { return; }
        let i = self.aqui - 1;
        let abre = |b: Bloque| matches!(b, Bloque::Repite(_) | Bloque::Mientras);
        let mut otro = None;
        let mut n = 0;
        if abre(self.p[i]) { for (j, b) in self.p.iter().enumerate().skip(i) { if abre(*b) { n += 1; } else if *b == Bloque::Fin { n -= 1; if n == 0 { otro = Some(j); break; } } } }
        else if self.p[i] == Bloque::Fin { for j in (0..=i).rev() { if self.p[j] == Bloque::Fin { n += 1; } else if abre(self.p[j]) { n -= 1; if n == 0 { otro = Some(j); break; } } } }
        let (a, b) = match otro { Some(j) => (i.max(j), Some(i.min(j))), None => (i, None) };
        self.p.remove(a);
        if let Some(b) = b { self.p.remove(b); }
        self.aqui = b.map_or(i, |b| if b < i { i - 1 } else { i });
        self.dice = None;
    }
    fn cambia(&mut self, k: usize, m: &Mando) { self.k = k; self.p.clear(); (self.aqui, self.anda, self.dice) = (0, None, None); self.di_nivel(m); }
    fn arranca(&mut self, m: &Mando) {
        if self.anda.is_some() { self.anda = None; return; }
        if self.p.is_empty() { return; }
        let (v, a) = corre(&NIVELES[self.k], &self.p);
        m.anota(&format!("robot acaba {a:?} en {} pasos", v.len()));
        self.dice = None;
        self.anda = Some((v, a, 0, ahora_ms()));
    }
    fn nombre(b: Bloque, m: &Mando) -> String {
        match b { Bloque::Avanza => m.di("Avanza", "Forward", "Vorwärts").into(), Bloque::Izquierda => m.di("Gira a la izquierda", "Turn left", "Nach links drehen").into(), Bloque::Derecha => m.di("Gira a la derecha", "Turn right", "Nach rechts drehen").into(), Bloque::Repite(n) => match m.idi { Habla::Es => format!("Repite {n} veces"), Habla::En => format!("Repeat {n} times"), Habla::De => format!("Wiederhole {n}-mal") }, Bloque::Mientras => m.di("Mientras haya camino", "While the way is clear", "Solange der Weg frei ist").into(), Bloque::Fin => m.di("fin", "end", "Ende").into() }
    }
}
fn color_de(b: Bloque) -> u32 { match b { Bloque::Avanza => 0x2563EB, Bloque::Izquierda | Bloque::Derecha => 0x7C3AED, Bloque::Repite(_) | Bloque::Mientras => 0xC2570C, Bloque::Fin => 0x94A3B8 } }
/// El robot, mirando hacia `mira`.
fn robot(l: &mut Lienzo, x: f32, y: f32, r: f32, mira: u8, c: u32) {
    let (dx, dy) = [(0.0f32, -1.0f32), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][mira as usize & 3];
    l.v.bola(x, y, r * 0.86, mezcla(c, 0, 60));
    l.v.bola(x, y, r * 0.74, c);
    // el morro, y los dos ojos a los lados de hacia donde mira
    l.v.poligono(&[(x + dx * r * 1.02, y + dy * r * 1.02), (x + dx * r * 0.62 - dy * r * 0.36, y + dy * r * 0.62 + dx * r * 0.36), (x + dx * r * 0.62 + dy * r * 0.36, y + dy * r * 0.62 - dx * r * 0.36)], ORO);
    for s in [-1.0f32, 1.0] { let (ox, oy) = (x + dx * r * 0.22 - dy * s * r * 0.32, y + dy * r * 0.22 + dx * s * r * 0.32); l.v.bola(ox, oy, r * 0.19, 0xFFFFFF); l.v.bola(ox + dx * r * 0.06, oy + dy * r * 0.06, r * 0.09, TINTA); }
}
impl Juega for ElRobot {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando) {
        let (w, h) = (l.w, l.h);
        let nv = &NIVELES[self.k];
        // los niveles
        let n = NIVELES.len() as i32;
        let paso = ((w - 330) / n).min(34);
        for i in 0..n {
            let (x, y) = (w - 14 - (n - i) * paso, 58);
            let puede = i as usize <= self.hechos;
            let sel = i as usize == self.k;
            let f = if sel { m.color } else if (i as usize) < self.hechos { VERDE } else if puede { 0xFFFFFF } else { 0xDDE4ED };
            l.boton_de((x, y, paso - 3, 28), &(i + 1).to_string(), 13, f, if puede { m.color } else { RAYA }, if f == 0xFFFFFF { m.color } else if puede { 0xFFFFFF } else { 0x94A3B8 }, if puede { A_NIVEL + i } else { -1 });
        }
        // el tablero
        let (tx, ty, tw, th) = (14, 96, w * 46 / 100, h - 110);
        l.tarjeta(tx, ty, tw, th, None);
        let yb = l.parrafo(tx + 14, ty + 10, tw - 28, nv.dice[m.idi as usize], 15, TINTA, 0, true) + 4;
        let pie = 62;
        let c = ((tw - 24) / nv.ancho()).min((ty + th - pie - yb) / nv.alto()).clamp(18, 74);
        let (ox, oy) = (tx + (tw - c * nv.ancho()) / 2, yb + ((ty + th - pie - yb - c * nv.alto()) / 2).max(0));
        let v: &[Cuadro] = match &self.anda { Some((v, _, i, _)) => &v[..=(*i).min(v.len() - 1)], None if self.dice.is_some() => &self.quedo, None => &[] };
        let cuadro = v.last().copied();
        let r = cuadro.map_or_else(|| nv.sale(), |q| q.robot);
        let cogidas: Vec<(i32, i32)> = v.iter().filter(|q| q.coge).map(|q| (q.robot.x, q.robot.y)).collect();
        // con qué se ha chocado
        let choque = if self.dice == Some(Acaba::Choca) { let (dx, dy) = [(0, -1), (1, 0), (0, 1), (-1, 0)][r.mira as usize & 3]; Some((r.x + dx, r.y + dy)) } else { None };
        for y in 0..nv.alto() { for x in 0..nv.ancho() {
            let (px, py) = (ox + x * c, oy + y * c);
            let q = nv.casilla(x, y);
            let (mx, my) = ((px + c / 2) as f32, (py + c / 2) as f32);
            if q == b'#' { l.cuadro(px + 1, py + 1, c - 2, c - 2, 5, 0x64748B); l.cuadro(px + 4, py + 4, c - 8, c / 5, 3, 0x7C8CA3); continue; }
            l.marco(px + 1, py + 1, c - 2, c - 2, 5, 0xF1F5F9, RAYA);
            if q == b'M' { let u = c as f32 / 10.0; l.v.trazo((mx - 2.0 * u, my - 3.2 * u), (mx - 2.0 * u, my + 3.2 * u), u.max(2.0) * 0.8, TINTA); l.v.poligono(&[(mx - 2.0 * u, my - 3.2 * u), (mx + 3.0 * u, my - 1.6 * u), (mx - 2.0 * u, my)], VERDE); }
            if q == b'*' && !cogidas.contains(&(x, y)) { l.estrella(mx, my, c as f32 * 0.34, true); }
        } }
        if let Some((x, y)) = choque { let (mx, my, u) = ((ox + x * c + c / 2) as f32, (oy + y * c + c / 2) as f32, c as f32 * 0.24); let u = if x < 0 || y < 0 || x >= nv.ancho() || y >= nv.alto() { u * 0.8 } else { u }; l.v.trazo((mx - u, my - u), (mx + u, my + u), 5.0, ROJO); l.v.trazo((mx + u, my - u), (mx - u, my + u), 5.0, ROJO); }
        robot(l, (ox + r.x * c + c / 2) as f32, (oy + r.y * c + c / 2) as f32, c as f32 * 0.42, r.mira, 0x0891B2);
        if let Some(a) = self.dice {
            let ultimo = self.k + 1 == NIVELES.len();
            let (t, k) = match a { Acaba::Llega if ultimo => (m.di("¡Has terminado todos los niveles!", "You have finished every level!", "Du hast alle Stufen geschafft!"), VERDE), Acaba::Llega => (m.di("¡Lo ha conseguido!", "It did it!", "Er hat es geschafft!"), VERDE), Acaba::Choca => (m.di("Se ha chocado con un muro. Mira dónde.", "It bumped into a wall. See where.", "Er ist gegen eine Wand gestoßen. Schau, wo."), ROJO), Acaba::NoLlega => (m.di("El programa se ha acabado antes de llegar o faltan estrellas.", "The program ended too soon, or some stars are missing.", "Das Programm war zu früh zu Ende, oder es fehlen Sterne."), ROJO), Acaba::Eterno => (m.di("El robot da vueltas sin parar.", "The robot goes round for ever.", "Der Roboter läuft endlos im Kreis."), ROJO), Acaba::MalEscrito => (m.di("Falta cerrar un bloque.", "A block is not closed.", "Ein Block ist nicht geschlossen."), ROJO) };
            let sigue = a == Acaba::Llega && !ultimo;
            let py = ty + th - pie + 6;
            l.cuadro(tx + 8, py, tw - 16, 48, 9, mezcla(0xFFFFFF, k, 32));
            let aw = tw - 32 - if sigue { 124 } else { 0 };
            let v = l.renglones(t, 14, 1, aw);
            for (i, r) in v.iter().take(2).enumerate() { l.v.rotulo(tx + 18, py + if v.len() > 1 { 6 } else { 15 } + i as i32 * 18, r, 14, k, 1); }
            if sigue { l.boton_lleno(tx + tw - 132, py + 7, 116, 34, m.di("Siguiente", "Next", "Weiter"), 15, VERDE, A_SIGUIENTE); }
        }
        // los bloques que hay
        let (bx, bw) = (tx + tw + 12, (w * 19 / 100).clamp(118, 180));
        l.v.rotulo(bx, 98, m.di("Bloques", "Blocks", "Blöcke"), 15, SUAVE, 1);
        let lleno = cuantos(&self.p) >= nv.limite;
        let hay = [(Bloque::Avanza, 0), (Bloque::Izquierda, 0), (Bloque::Derecha, 0), (Bloque::Repite(3), 1), (Bloque::Mientras, 2)];
        let mut y = 120;
        for (i, (b, desde)) in hay.iter().enumerate() {
            if *desde > nv.bloques { continue; }
            let t = match b { Bloque::Avanza => m.di("↑ Avanza", "↑ Forward", "↑ Vorwärts"), Bloque::Izquierda => m.di("← Gira", "← Turn", "← Drehen"), Bloque::Derecha => m.di("Gira →", "Turn →", "Drehen →"), Bloque::Repite(_) => m.di("Repite", "Repeat", "Wiederhole"), _ => m.di("Mientras haya camino", "While clear", "Solange frei") };
            let k = if lleno { 0xB9C4D3 } else { color_de(*b) };
            l.boton_lleno(bx, y, bw, 36, t, 15, k, if lleno { -1 } else { A_PON + i as i32 });
            y += 42;
        }
        y += 8;
        l.boton(bx, y, bw, 30, m.di("Quitar bloque", "Remove block", "Block entfernen"), 13, GRIS, A_QUITA);
        l.boton(bx, y + 35, bw, 30, m.di("Empezar de nuevo", "Start again", "Neu anfangen"), 13, GRIS, A_VACIA);
        l.boton_lleno(bx, h - 14 - 46, bw, 46, if self.anda.is_some() { m.di("Parar", "Stop", "Stopp") } else { m.di("En marcha", "Go", "Los") }, 18, if self.anda.is_some() { ROJO } else { VERDE }, A_ANDA);
        // el programa
        let (px, pw) = (bx + bw + 12, w - 14 - bx - bw - 12);
        l.v.rotulo(px, 98, m.di("Tu programa", "Your program", "Dein Programm"), 15, SUAVE, 1);
        let t = format!("{} / {}", cuantos(&self.p), nv.limite);
        l.v.rotulo(px + pw - ancho_rotulo(&t, 15, 1), 98, &t, 15, if lleno { ROJO } else { SUAVE }, 1);
        l.marco(px, 120, pw, h - 134, 10, 0xFFFFFF, RAYA);
        let alto = ((h - 134 - 20) / (self.p.len().max(1) as i32)).min(30);
        let mut den = 0;
        let ahora = cuadro.map_or(usize::MAX, |q| q.bloque);
        if self.p.is_empty() { l.parrafo(px + 10, 134, pw - 20, m.di("Pulsa los bloques en el orden en que el robot los tiene que hacer.", "Click the blocks in the order the robot has to do them.", "Klicke die Blöcke in der Reihenfolge an, in der der Roboter sie ausführen soll."), 14, SUAVE, 0, false); }
        for (i, b) in self.p.iter().enumerate() {
            if *b == Bloque::Fin { den -= 1; }
            let (x, y) = (px + 10 + den * 16, 128 + i as i32 * alto);
            let an = px + pw - 10 - x;
            let c = color_de(*b);
            let (f, lt) = if i == ahora { (ORO, TINTA) } else if *b == Bloque::Fin { (0xEEF2F7, SUAVE) } else { (c, 0xFFFFFF) };
            l.cuadro(x, y, an, alto - 3, 6, f);
            l.zona(x, y, an, alto, A_LINEA + i as i32);
            let k = (alto - 12).clamp(9, 14);
            let con = matches!(b, Bloque::Repite(_));
            let t = Self::nombre(*b, m);
            let mut kk = k;
            while kk > 8 && ancho_rotulo(&t, kk, 1) > an - 14 - if con { 44 } else { 0 } { kk -= 1; }
            l.v.rotulo(x + 8, y + (alto - 3 - kk) / 2 - 1, &t, kk, lt, 1);
            if con { for (q, (s, a)) in [("-", A_MENOS), ("+", A_MAS)].iter().enumerate() { let xx = x + an - 44 + q as i32 * 21; l.cuadro(xx, y + 3, 19, alto - 9, 4, 0xFFFFFF); l.centrado(xx, y + (alto - 3 - k) / 2 - 1, 19, s, k, c, 1); l.zona(xx, y, 20, alto, a + i as i32); } }
            // el cursor: detrás de esta línea entra el siguiente
            if i + 1 == self.aqui && self.anda.is_none() { l.v.rect(px + 6, y + alto - 3, pw - 12, 2, ROJO); }
            if matches!(b, Bloque::Repite(_) | Bloque::Mientras) { den += 1; }
        }
        if self.aqui == 0 && !self.p.is_empty() && self.anda.is_none() { l.v.rect(px + 6, 125, pw - 12, 2, ROJO); }
    }
    fn pulsa(&mut self, a: i32, m: &mut Mando) {
        match a {
            A_ANDA => { self.arranca(m); return; }
            A_SIGUIENTE => { let k = (self.k + 1).min(NIVELES.len() - 1); self.cambia(k, m); return; }
            A_NIVEL..A_ANDA => { self.cambia((a - A_NIVEL) as usize, m); return; }
            _ if self.anda.is_some() => return,
            A_PON..A_LINEA => self.pon([Bloque::Avanza, Bloque::Izquierda, Bloque::Derecha, Bloque::Repite(3), Bloque::Mientras][(a - A_PON) as usize % 5]),
            A_LINEA..A_MENOS => self.aqui = ((a - A_LINEA) as usize + 1).min(self.p.len()),
            A_MENOS..A_NIVEL => { let (i, d) = if a < A_MAS { (a - A_MENOS, -1) } else { (a - A_MAS, 1) }; if let Some(Bloque::Repite(n)) = self.p.get_mut(i as usize) { *n = (*n as i32 + d).clamp(2, 9) as u8; } }
            A_QUITA => self.quita(),
            A_VACIA => { self.p.clear(); (self.aqui, self.dice) = (0, None); }
            _ => {}
        }
        m.suena('t');
    }
    fn tecla(&mut self, e: &Evento, m: &mut Mando) -> bool {
        if intro(e) { if self.dice == Some(Acaba::Llega) && self.k + 1 < NIVELES.len() { self.pulsa(A_SIGUIENTE, m); } else { self.arranca(m); } return true; }
        if self.anda.is_some() { return false; }
        let nv = &NIVELES[self.k];
        match e.tecla {
            K_UP => self.pon(Bloque::Avanza), K_LEFT => self.pon(Bloque::Izquierda), K_RIGHT => self.pon(Bloque::Derecha), K_DOWN => self.aqui = (self.aqui + 1).min(self.p.len()), BORRA => self.quita(),
            _ => match letra(e) {
                Some('r') if nv.bloques >= 1 => self.pon(Bloque::Repite(3)),
                Some('m' | 'w') if nv.bloques >= 2 => self.pon(Bloque::Mientras),
                Some(c @ '2'..='9') => match self.p.get_mut(self.aqui.wrapping_sub(1)) { Some(Bloque::Repite(n)) => *n = c as u8 - b'0', _ => return false },
                _ => return false,
            },
        }
        true
    }
    fn tic(&mut self, ahora: u64, m: &mut Mando) -> bool {
        let Some((v, a, i, t)) = &mut self.anda else { return false };
        if ahora < *t + PASO { return false; }
        *t = ahora;
        if *i + 1 < v.len() { *i += 1; if v[*i].coge { m.suena('b'); } return true; }
        let a = *a;
        self.quedo = core::mem::take(v);
        self.dice = Some(a);
        if a == Acaba::Llega {
            m.suena('f');
            self.hechos = self.hechos.max(self.k + 1);
            m.apunta = Some((match self.hechos { 0..=4 => 0, 5..=9 => 1, 10..=14 => 2, _ => 3 }, self.hechos as u32));
            m.nivel = 0;
        } else { m.suena('m'); }
        self.anda = None;
        true
    }
    fn ritmo(&self) -> i64 { if self.anda.is_some() { 60 } else { 1000 } }
}
