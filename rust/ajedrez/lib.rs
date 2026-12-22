//! ESCAQUE, el ajedrez con entrenador de Tony Fluxá, pasado de JavaScript a Rust: las reglas y el motor aquí, lo que dice el
//! entrenador en `entrenador`, las lecciones y los textos en `lecciones`. Juega igual que el original: `tools/pruebas/ajedrez`
//! los compara posición a posición.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
pub mod entrenador;
pub mod lecciones;
pub mod piezas;

pub const INICIO: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
pub const MATE: i32 = 100_000;
const SIN_FIN: i32 = 10_000_000;

/// Lo que vale una pieza, en centésimas de peón. Sirven las letras de los dos colores.
pub fn valor(p: u8) -> i32 {
    match p | 32 { b'p' => 100, b'n' => 320, b'b' => 330, b'r' => 500, b'q' => 900, b'k' => 20000, _ => 0 }
}
/// Las casillas van de 0 (a8) a 63 (h1), fila a fila, como se ve el tablero desde las blancas.
pub fn nombre(s: u8) -> [u8; 2] {
    [b'a' + (s & 7), b'8' - (s >> 3)]
}
pub fn casilla(n: &str) -> Option<u8> {
    match n.as_bytes() { [f @ b'a'..=b'h', r @ b'1'..=b'8', ..] => Some((b'8' - r) * 8 + f - b'a'), _ => None }
}

/// Una jugada. `tipo`: 0 normal, `d` peón dos pasos, `e` al paso, `c` enroque.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Mov { pub de: u8, pub a: u8, pub pieza: u8, pub come: u8, pub corona: u8, pub tipo: u8, nota: i32 }
impl Mov {
    /// Como la escriben los programas de ajedrez: `e2e4`, `e7e8q`.
    pub fn uci(&self) -> String {
        let (a, b) = (nombre(self.de), nombre(self.a));
        [a[0], a[1], b[0], b[1], self.corona].iter().filter(|&&c| c != 0).map(|&c| c as char).collect()
    }
}
#[derive(Clone, Copy)]
struct Antes { m: Mov, cr: u8, ep: i8, medias: u16 }

/// Una partida: el tablero (0 si la casilla está vacía) y cómo se ha llegado hasta aquí.
#[derive(Clone)]
pub struct Pos { pub b: [u8; 64], pub blancas: bool, cr: u8, ep: i8, medias: u16, pub num: u32, rey: [u8; 2], jugadas: Vec<Antes>, repes: Vec<[u8; 67]> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fin { Mate, Ahogado, Cincuenta, Insuficiente, Triple }
/// Una pieza que se puede perder: atacada y sin defensa, o atacada por otra que vale menos.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Suelta { pub s: u8, pub pieza: u8, vale: i32 }

const DIRS: [(i8, i8); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
const SALTOS: [(i8, i8); 8] = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)];
/// Desde cada casilla: cuántas hay hasta el borde en cada dirección, y adónde salta el caballo y va el rey (64: fuera).
struct Tablas { borde: [[u8; 8]; 64], salta: [[u8; 8]; 64], rey: [[u8; 8]; 64] }
const PASO: [i8; 8] = [1, -1, 8, -8, 9, -7, 7, -9];
static T: Tablas = tablas();
const fn tablas() -> Tablas {
    let mut t = Tablas { borde: [[0; 8]; 64], salta: [[64; 8]; 64], rey: [[64; 8]; 64] };
    let mut s = 0;
    while s < 64 {
        let (f, r) = ((s & 7) as i8, (s >> 3) as i8);
        let (mut d, mut ns, mut nr) = (0, 0, 0);
        while d < 8 {
            let (mut x, mut y, mut n) = (f + DIRS[d].0, r + DIRS[d].1, 0);
            while x >= 0 && x < 8 && y >= 0 && y < 8 {
                if n == 0 {
                    t.rey[s][nr] = (y * 8 + x) as u8;
                    nr += 1;
                }
                n += 1;
                x += DIRS[d].0;
                y += DIRS[d].1;
            }
            t.borde[s][d] = n;
            let (x, y) = (f + SALTOS[d].0, r + SALTOS[d].1);
            if x >= 0 && x < 8 && y >= 0 && y < 8 {
                t.salta[s][ns] = (y * 8 + x) as u8;
                ns += 1;
            }
            d += 1;
        }
        s += 1;
    }
    t
}
fn blanca(p: u8) -> bool {
    p.is_ascii_uppercase()
}
fn quita_enroque(s: u8) -> u8 {
    match s { 60 => 12, 56 => 13, 63 => 14, 4 => 3, 0 => 7, 7 => 11, _ => 15 }
}

impl Pos {
    pub fn nueva() -> Pos {
        Pos::de(INICIO)
    }
    /// Una posición escrita en FEN. Lo que esté mal se toma como vacío.
    pub fn de(fen: &str) -> Pos {
        let mut p = fen.split_whitespace();
        let (mut b, mut s) = ([0u8; 64], 0);
        for c in p.next().unwrap_or("").bytes().filter(|&c| c != b'/') {
            match c {
                b'1'..=b'8' => s += (c - b'0') as usize,
                _ if s < 64 => { b[s] = c; s += 1 }
                _ => {}
            }
        }
        let blancas = p.next() != Some("b");
        let c = p.next().unwrap_or("-");
        let tiene = |l: char, r: usize, t: usize, n: u8| if c.contains(l) && b[r] == (if n < 4 { b'K' } else { b'k' }) && b[t] == (if n < 4 { b'R' } else { b'r' }) { n } else { 0 };
        let cr = tiene('K', 60, 63, 1) | tiene('Q', 60, 56, 2) | tiene('k', 4, 7, 4) | tiene('q', 4, 0, 8);
        let ep = p.next().and_then(casilla).map_or(-1, |s| s as i8);
        let medias = p.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let num = p.next().and_then(|x| x.parse().ok()).unwrap_or(1);
        let busca = |k| b.iter().position(|&x| x == k).unwrap_or(0) as u8;
        let mut p = Pos { b, blancas, cr, ep, medias, num, rey: [busca(b'K'), busca(b'k')], jugadas: Vec::new(), repes: Vec::new() };
        p.repes.push(p.clave());
        p
    }
    pub fn fen(&self) -> String {
        let mut o = String::new();
        for r in 0..8 {
            let mut vacias = 0u8;
            for f in 0..8 {
                let x = self.b[r * 8 + f];
                if x == 0 {
                    vacias += 1;
                    continue;
                }
                if vacias > 0 { o.push((b'0' + vacias) as char); }
                vacias = 0;
                o.push(x as char);
            }
            if vacias > 0 { o.push((b'0' + vacias) as char); }
            if r < 7 { o.push('/'); }
        }
        o.push_str(if self.blancas { " w " } else { " b " });
        for (k, c) in "KQkq".chars().enumerate() {
            if self.cr >> k & 1 != 0 { o.push(c); }
        }
        if self.cr == 0 { o.push('-'); }
        o.push(' ');
        if self.ep >= 0 { nombre(self.ep as u8).iter().for_each(|&c| o.push(c as char)) } else { o.push('-') }
        let _ = core::fmt::Write::write_fmt(&mut o, format_args!(" {} {}", self.medias, self.num));
        o
    }
    fn clave(&self) -> [u8; 67] {
        let mut k = [0; 67];
        k[..64].copy_from_slice(&self.b);
        (k[64], k[65], k[66]) = (self.blancas as u8, self.cr, self.ep as u8);
        k
    }
    pub fn rey(&self, blancas: bool) -> u8 {
        self.rey[!blancas as usize]
    }
    /// La primera pieza que se encuentra en una dirección, y a cuántas casillas.
    fn mira(&self, s: u8, d: usize) -> u8 {
        let mut t = s as i8;
        for _ in 0..T.borde[s as usize][d] {
            t += PASO[d];
            if self.b[t as usize] != 0 { return self.b[t as usize]; }
        }
        0
    }
    fn peon_ataca(&self, s: u8, blancas: bool) -> bool {
        let (f, r, b) = (s & 7, s >> 3, &self.b);
        if blancas { r < 7 && (f > 0 && b[s as usize + 7] == b'P' || f < 7 && b[s as usize + 9] == b'P') } else { r > 0 && (f > 0 && b[s as usize - 9] == b'p' || f < 7 && b[s as usize - 7] == b'p') }
    }
    fn hay(&self, l: &[u8; 8], p: u8) -> bool {
        l.iter().take_while(|&&t| t < 64).any(|&t| self.b[t as usize] == p)
    }
    /// ¿Ataca ese color la casilla?
    pub fn atacada(&self, s: u8, blancas: bool) -> bool {
        let c = |p: u8| if blancas { p & !32 } else { p };
        if self.peon_ataca(s, blancas) || self.hay(&T.salta[s as usize], c(b'n')) || self.hay(&T.rey[s as usize], c(b'k')) { return true; }
        (0..8).any(|d| { let x = self.mira(s, d); x != 0 && (x == c(b'q') || x == c(if d < 4 { b'r' } else { b'b' })) })
    }
    /// Lo que vale la pieza más barata de ese color que ataca la casilla (0 si ninguna).
    fn mas_barata(&self, s: u8, blancas: bool) -> i32 {
        let c = |p: u8| if blancas { p & !32 } else { p };
        if self.peon_ataca(s, blancas) { return 100; }
        let mut m = if self.hay(&T.salta[s as usize], c(b'n')) { 320 } else { i32::MAX };
        for d in 0..8 {
            let x = self.mira(s, d);
            if x != 0 && (x == c(b'q') || x == c(if d < 4 { b'r' } else { b'b' })) { m = m.min(valor(x)); }
        }
        if m < i32::MAX { m } else if self.hay(&T.rey[s as usize], c(b'k')) { 20000 } else { 0 }
    }
    pub fn en_jaque(&self) -> bool {
        self.atacada(self.rey(self.blancas), !self.blancas)
    }
    /// Todas las jugadas (o solo las capturas y coronaciones), sin mirar si dejan al rey en jaque.
    fn genera(&self, capturas: bool, o: &mut Vec<Mov>) {
        let (b, w) = (&self.b, self.blancas);
        for s in 0..64u8 {
            let p = b[s as usize];
            if p == 0 || blanca(p) != w { continue; }
            let m = Mov { de: s, pieza: p, ..Mov::default() };
            match p | 32 {
                b'p' => {
                    let (paso, corona, salida) = if w { (-8i8, 0, 6) } else { (8, 7, 1) };
                    let uno = (s as i8 + paso) as u8;
                    if uno >= 64 { continue; } // un peón en la última fila: posición imposible
                    let fila = uno >> 3;
                    let mut pon = |m: Mov| if fila == corona { b"qrbn".iter().for_each(|&c| o.push(Mov { corona: c, ..m })) } else { o.push(m) };
                    if b[uno as usize] == 0 && (!capturas || fila == corona) {
                        pon(Mov { a: uno, ..m });
                        let dos = (uno as i8 + paso) as u8;
                        if fila != corona && s >> 3 == salida && b[dos as usize] == 0 { pon(Mov { a: dos, tipo: b'd', ..m }); }
                    }
                    for (hay, a) in [(s & 7 > 0, uno.wrapping_sub(1)), (s & 7 < 7, uno + 1)] {
                        if !hay { continue; }
                        let x = b[a as usize];
                        if x != 0 && blanca(x) != w { pon(Mov { a, come: x, ..m }); } else if x == 0 && a as i8 == self.ep { pon(Mov { a, come: if w { b'p' } else { b'P' }, tipo: b'e', ..m }); }
                    }
                }
                c @ (b'n' | b'k') => {
                    for &a in (if c == b'n' { &T.salta } else { &T.rey })[s as usize].iter().take_while(|&&t| t < 64) {
                        let x = b[a as usize];
                        if (x != 0 && blanca(x) == w) || (capturas && x == 0) { continue; }
                        o.push(Mov { a, come: x, ..m });
                    }
                    if c == b'k' && !capturas && s == if w { 60 } else { 4 } {
                        let (cr, torre) = if w { (self.cr, b'R') } else { (self.cr >> 2, b'r') };
                        let libre = |l: &[u8]| l.iter().all(|&t| b[t as usize] == 0);
                        let quieto = |l: [u8; 3]| l.iter().all(|&t| !self.atacada(t, !w));
                        if cr & 1 != 0 && libre(&[s + 1, s + 2]) && b[s as usize + 3] == torre && quieto([s, s + 1, s + 2]) { o.push(Mov { a: s + 2, tipo: b'c', ..m }); }
                        if cr & 2 != 0 && libre(&[s - 1, s - 2, s - 3]) && b[s as usize - 4] == torre && quieto([s, s - 1, s - 2]) { o.push(Mov { a: s - 2, tipo: b'c', ..m }); }
                    }
                }
                c => {
                    for d in (if c == b'b' { 4 } else { 0 })..(if c == b'r' { 4 } else { 8 }) {
                        let mut t = s as i8;
                        for _ in 0..T.borde[s as usize][d] {
                            t += PASO[d];
                            let x = b[t as usize];
                            if x != 0 {
                                if blanca(x) != w { o.push(Mov { a: t as u8, come: x, ..m }); }
                                break;
                            }
                            if !capturas { o.push(Mov { a: t as u8, ..m }); }
                        }
                    }
                }
            }
        }
    }
    fn torre_del_enroque(a: u8) -> (usize, usize) {
        match a { 62 => (63, 61), 58 => (56, 59), 6 => (7, 5), _ => (0, 3) }
    }
    fn haz(&mut self, m: Mov) {
        let w = self.blancas;
        self.jugadas.push(Antes { m, cr: self.cr, ep: self.ep, medias: self.medias });
        self.b[m.a as usize] = if m.corona == 0 { m.pieza } else if w { m.corona & !32 } else { m.corona };
        self.b[m.de as usize] = 0;
        match m.tipo {
            b'e' => self.b[if w { m.a + 8 } else { m.a - 8 } as usize] = 0,
            b'c' => { let (x, y) = Self::torre_del_enroque(m.a); self.b[y] = self.b[x]; self.b[x] = 0; }
            _ => {}
        }
        if m.pieza | 32 == b'k' { self.rey[!w as usize] = m.a; }
        self.cr &= quita_enroque(m.de) & quita_enroque(m.a);
        self.ep = if m.tipo == b'd' { ((m.de + m.a) >> 1) as i8 } else { -1 };
        self.medias = if m.pieza | 32 == b'p' || m.come != 0 { 0 } else { self.medias.saturating_add(1) };
        if !w { self.num += 1; }
        self.blancas = !w;
    }
    fn deshaz(&mut self) -> bool {
        let Some(h) = self.jugadas.pop() else { return false };
        let m = h.m;
        self.blancas = !self.blancas;
        let w = self.blancas;
        if !w { self.num -= 1; }
        self.b[m.de as usize] = m.pieza;
        if m.tipo == b'e' {
            self.b[m.a as usize] = 0;
            self.b[if w { m.a + 8 } else { m.a - 8 } as usize] = m.come;
        } else {
            self.b[m.a as usize] = m.come;
        }
        if m.tipo == b'c' { let (x, y) = Self::torre_del_enroque(m.a); self.b[x] = self.b[y]; self.b[y] = 0; }
        if m.pieza | 32 == b'k' { self.rey[!w as usize] = m.de; }
        (self.cr, self.ep, self.medias) = (h.cr, h.ep, h.medias);
        true
    }
    /// Las jugadas que valen.
    pub fn legales(&mut self) -> Vec<Mov> {
        let (mut o, w) = (Vec::with_capacity(48), self.blancas);
        self.genera(false, &mut o);
        o.retain(|&m| { self.haz(m); let bien = !self.atacada(self.rey(w), !w); self.deshaz(); bien });
        o
    }
    pub fn halla(&mut self, uci: &str) -> Option<Mov> {
        self.legales().into_iter().find(|m| m.uci() == uci)
    }
    /// Juega de verdad: cuenta para las tablas por repetición.
    pub fn juega(&mut self, m: Mov) {
        self.haz(m);
        self.repes.push(self.clave());
    }
    pub fn atras(&mut self) -> bool {
        self.deshaz() && self.repes.pop().is_some()
    }
    pub fn jugadas(&self) -> usize {
        self.jugadas.len()
    }
    pub fn ultima(&self) -> Option<Mov> {
        self.jugadas.last().map(|j| j.m)
    }
    pub fn todas(&self) -> impl Iterator<Item = Mov> + '_ {
        self.jugadas.iter().map(|j| j.m)
    }
    fn insuficiente(&self) -> bool {
        let mut menores = Vec::new();
        for (s, &x) in self.b.iter().enumerate() {
            match x | 32 {
                b'n' | b'b' => menores.push((x | 32, (s >> 3) + (s & 7) & 1)),
                b'p' | b'r' | b'q' => return false,
                _ => {}
            }
        }
        menores.len() <= 1 || menores.iter().all(|m| m.0 == b'b' && m.1 == menores[0].1)
    }
    pub fn fin(&mut self) -> Option<Fin> {
        if self.legales().is_empty() { return Some(if self.en_jaque() { Fin::Mate } else { Fin::Ahogado }); }
        if self.medias >= 100 { return Some(Fin::Cincuenta); }
        if self.insuficiente() { return Some(Fin::Insuficiente); }
        let k = self.repes.last();
        (self.repes.iter().filter(|x| Some(*x) == k).count() >= 3).then_some(Fin::Triple)
    }
    /// La jugada como se escribe en una planilla, con las letras inglesas: `Nf3`, `exd5`, `O-O`, `Qh7#`.
    pub fn san(&mut self, m: Mov) -> String {
        let mut s = String::new();
        let pon = |s: &mut String, c: u8| nombre(c).iter().for_each(|&x| s.push(x as char));
        if m.tipo == b'c' {
            s.push_str(if m.a & 7 == 6 { "O-O" } else { "O-O-O" });
        } else if m.pieza | 32 == b'p' {
            if m.come != 0 { s.push(nombre(m.de)[0] as char); s.push('x'); }
            pon(&mut s, m.a);
            if m.corona != 0 { s.push('='); s.push((m.corona & !32) as char); }
        } else {
            s.push((m.pieza & !32) as char);
            let otras: Vec<Mov> = self.legales().into_iter().filter(|x| x.pieza == m.pieza && x.a == m.a && x.de != m.de).collect();
            if !otras.is_empty() {
                if !otras.iter().any(|x| x.de & 7 == m.de & 7) { s.push(nombre(m.de)[0] as char) } else if !otras.iter().any(|x| x.de >> 3 == m.de >> 3) { s.push(nombre(m.de)[1] as char) } else { pon(&mut s, m.de) }
            }
            if m.come != 0 { s.push('x'); }
            pon(&mut s, m.a);
        }
        self.haz(m);
        if self.en_jaque() { s.push(if self.legales().is_empty() { '#' } else { '+' }); }
        self.deshaz();
        s
    }
    pub fn mate_en_una(&mut self) -> Option<Mov> {
        self.legales().into_iter().find(|&m| { self.haz(m); let mate = self.en_jaque() && self.legales().is_empty(); self.deshaz(); mate })
    }
    /// Si le tocara ahora al rival de quien mueve, ¿tendría mate en una? Devuelve la jugada y cómo se escribe.
    pub fn amenaza_de_mate(&mut self) -> Option<(Mov, String)> {
        if self.en_jaque() { return None; }
        let antes = (self.blancas, self.ep);
        (self.blancas, self.ep) = (!self.blancas, -1);
        let r = if self.en_jaque() { None } else { self.mate_en_una().map(|m| (m, self.san(m))) };
        (self.blancas, self.ep) = antes;
        r
    }
    /// Las piezas de ese color que se pueden perder, la que más vale primero.
    pub fn sueltas(&self, blancas: bool) -> Vec<Suelta> {
        let mut o = Vec::new();
        for s in 0..64u8 {
            let x = self.b[s as usize];
            if x == 0 || blanca(x) != blancas || x | 32 == b'k' { continue; }
            let (a, vale) = (self.mas_barata(s, !blancas), valor(x));
            if a != 0 && (!self.atacada(s, blancas) || a < vale) { o.push(Suelta { s, pieza: x | 32, vale }); }
        }
        o.sort_by_key(|x| -x.vale);
        o
    }
    /// Cómo está la partida para quien mueve, en centésimas de peón.
    pub fn valora(&self) -> i32 {
        // por columnas: cuántos peones hay, y el más adelantado y el más atrasado de cada color
        let (mut piezas, mut n, mut min, mut max, mut alfiles) = (0, [[0u8; 8]; 2], [[8u8; 8]; 2], [[0u8; 8]; 2], [0; 2]);
        for (s, &x) in self.b.iter().enumerate() {
            let (c, f, r) = (!blanca(x) as usize, s & 7, (s >> 3) as u8);
            match x | 32 {
                b'p' => { n[c][f] += 1; min[c][f] = min[c][f].min(r); max[c][f] = max[c][f].max(r); }
                b'n' | b'b' | b'r' | b'q' => { piezas += valor(x); if x | 32 == b'b' { alfiles[c] += 1; } }
                _ => {}
            }
        }
        let fase = (piezas as f64 / 6200.0).min(1.0);
        let mut total = 0;
        for (s, &x) in self.b.iter().enumerate() {
            if x == 0 { continue; }
            let w = blanca(x);
            let (c, f, r, i) = (!w as usize, s & 7, (s >> 3) as u8, if w { s } else { s ^ 56 });
            let mut v = match x | 32 {
                b'p' => 100 + PEON[i],
                b'n' => 320 + CABALLO[i],
                b'b' => 330 + ALFIL[i],
                b'r' => 500 + TORRE[i],
                b'q' => 900 + DAMA[i],
                _ => redondea(REY[i] as f64 * fase + REY_FINAL[i] as f64 * (1.0 - fase)),
            };
            if x | 32 == b'p' {
                if n[c][f] > 1 { v -= 12; }
                let vecinas = f.saturating_sub(1)..=(f + 1).min(7);
                if vecinas.clone().all(|g| g == f || n[c][g] == 0) { v -= 12; }
                // pasado: ningún peón contrario por delante, ni en su columna ni en las de al lado
                if vecinas.into_iter().all(|g| n[1 - c][g] == 0 || if w { min[1 - c][g] >= r } else { max[1 - c][g] <= r }) {
                    v += redondea(PASADO[if w { r } else { 7 - r } as usize] as f64 * (1.2 - 0.6 * fase));
                }
            } else if x | 32 == b'r' && n[c][f] == 0 {
                v += if n[1 - c][f] > 0 { 9 } else { 18 };
            }
            total += if w { v } else { -v };
        }
        total += 30 * ((alfiles[0] >= 2) as i32 - (alfiles[1] >= 2) as i32);
        if self.blancas { total } else { -total }
    }
    /// Cuántas posiciones hay a `d` jugadas. Es la prueba clásica de que las reglas están bien.
    pub fn cuenta(&mut self, d: u32) -> u64 {
        if d == 0 { return 1; }
        self.legales().into_iter().map(|m| { self.haz(m); let n = self.cuenta(d - 1); self.deshaz(); n }).sum()
    }
}
/// Como `Math.round`: la mitad, hacia arriba.
fn redondea(v: f64) -> i32 {
    let w = v + 0.5;
    let e = w as i32;
    if (e as f64) > w { e - 1 } else { e }
}

/// Lo que se le pide al motor. `ruido`: cuánto se puede apartar de la mejor jugada (los niveles flojos, y las aperturas).
#[derive(Clone, Copy)]
pub struct Piensa { pub prof: i32, pub ms: u64, pub ruido: i32 }
/// Los cinco niveles.
pub const NIVELES: [Piensa; 5] = [Piensa { prof: 1, ms: 400, ruido: 200 }, Piensa { prof: 2, ms: 700, ruido: 80 }, Piensa { prof: 3, ms: 1200, ruido: 0 }, Piensa { prof: 4, ms: 2200, ruido: 0 }, Piensa { prof: 7, ms: 3500, ruido: 0 }];
#[derive(Clone, Copy, Debug)]
pub struct Pensado { pub m: Option<Mov>, pub nota: i32, pub prof: i32, pub nodos: u64 }

struct Motor<'a> { p: Pos, prof: i32, ms: u64, t0: u64, nodos: u64, alto: bool, fuera: bool, puede: bool, asesinas: Vec<[(u8, u8); 2]>, pila: Vec<Mov>, reloj: &'a mut dyn FnMut() -> Option<u64> }
impl Motor<'_> {
    fn paso(&mut self) {
        self.nodos += 1;
        if self.nodos & 1023 != 0 { return; }
        match (self.reloj)() {
            None => (self.alto, self.fuera) = (true, true),
            Some(t) if self.puede && t.saturating_sub(self.t0) > self.ms => self.alto = true,
            _ => {}
        }
    }
    /// Ordena de mayor a menor; las iguales se quedan como estaban.
    fn ordena(l: &mut [Mov]) {
        for i in 1..l.len() {
            let (m, mut j) = (l[i], i);
            while j > 0 && l[j - 1].nota < m.nota { l[j] = l[j - 1]; j -= 1; }
            l[j] = m;
        }
    }
    fn haz(&mut self, m: Mov) -> bool {
        let w = self.p.blancas;
        self.p.haz(m);
        let bien = !self.p.atacada(self.p.rey(w), !w);
        if !bien { self.p.deshaz(); }
        bien
    }
    /// Solo capturas, hasta que la posición se calma.
    fn calma(&mut self, mut alfa: i32, beta: i32, hondo: usize) -> i32 {
        self.paso();
        if self.alto { return 0; }
        let v = self.p.valora();
        if v >= beta { return v; }
        alfa = alfa.max(v);
        if hondo > 30 { return v; }
        let ini = self.pila.len();
        self.p.genera(true, &mut self.pila);
        self.pila[ini..].iter_mut().for_each(|m| m.nota = promete(m));
        Self::ordena(&mut self.pila[ini..]);
        let (fin, mut r) = (self.pila.len(), None);
        for i in ini..fin {
            if !self.haz(self.pila[i]) { continue; }
            let s = -self.calma(-beta, -alfa, hondo + 1);
            self.p.deshaz();
            if self.alto { r = Some(0); break; }
            if s >= beta { r = Some(s); break; }
            alfa = alfa.max(s);
        }
        self.pila.truncate(ini);
        r.unwrap_or(alfa)
    }
    fn busca(&mut self, mut d: i32, mut alfa: i32, beta: i32, hondo: usize) -> i32 {
        self.paso();
        if self.alto || self.p.medias >= 100 { return 0; }
        let jaque = self.p.en_jaque();
        if jaque && (hondo as i32) < self.prof * 2 + 2 { d += 1; }
        if d <= 0 { return self.calma(alfa, beta, hondo); }
        let ini = self.pila.len();
        self.p.genera(false, &mut self.pila);
        if self.asesinas.len() <= hondo { self.asesinas.resize(hondo + 1, [(64, 64); 2]); }
        let k = self.asesinas[hondo];
        for m in &mut self.pila[ini..] { m.nota = promete(m) + if m.come | m.corona != 0 { 100_000 } else if k.contains(&(m.de, m.a)) { 50_000 } else { 0 }; }
        Self::ordena(&mut self.pila[ini..]);
        let (fin, mut hay, mut mejor) = (self.pila.len(), false, -SIN_FIN);
        for i in ini..fin {
            let m = self.pila[i];
            if !self.haz(m) { continue; }
            hay = true;
            let s = -self.busca(d - 1, -beta, -alfa, hondo + 1);
            self.p.deshaz();
            if self.alto { break; }
            mejor = mejor.max(s);
            alfa = alfa.max(s);
            if alfa >= beta {
                if m.come == 0 { self.asesinas[hondo] = [(m.de, m.a), self.asesinas[hondo][0]]; }
                break;
            }
        }
        self.pila.truncate(ini);
        if self.alto { 0 } else if hay { mejor } else if jaque { -MATE + hondo as i32 } else { 0 }
    }
}
/// Lo que promete una captura: mucho si se come caro con barato.
fn promete(m: &Mov) -> i32 {
    (if m.come != 0 { 10 * valor(m.come) - valor(m.pieza) / 10 } else { 0 }) + valor(m.corona)
}
/// e elevado a un número entre -3 y 0.
fn exp(x: f64) -> f64 {
    let (y, mut r, mut t) = (x / 8.0, 1.0, 1.0);
    for k in 1..9 { t *= y / k as f64; r += t; }
    let r = r * r;
    let r = r * r;
    r * r
}
/// La mejor jugada que encuentra. `reloj` da la hora en milisegundos cada cierto tiempo, y `None` para dejarlo (entonces no
/// hay jugada). `azar` solo se usa si hay ruido.
pub fn piensa(p: &Pos, o: Piensa, azar: &mut u64, reloj: &mut dyn FnMut() -> Option<u64>) -> Pensado {
    let nada = |nota, nodos| Pensado { m: None, nota, prof: 0, nodos };
    let mut p = p.clone();
    let mut raiz = p.legales();
    if raiz.is_empty() { return nada(if p.en_jaque() { -MATE } else { 0 }, 0); }
    let Some(t0) = reloj() else { return nada(0, 0) };
    raiz.iter_mut().for_each(|m| m.nota = promete(m));
    Motor::ordena(&mut raiz);
    let mut mt = Motor { p, prof: o.prof, ms: o.ms, t0, nodos: 0, alto: false, fuera: false, puede: false, asesinas: Vec::new(), pila: Vec::with_capacity(512), reloj };
    let (mut mejor, mut nota, mut hecha) = (raiz[0], -SIN_FIN, 0);
    for d in 1..=o.prof {
        mt.puede = d > 1;
        let (mut cual, mut cs) = (raiz[0], -SIN_FIN);
        for m in &mut raiz {
            mt.p.haz(*m);
            let s = -mt.busca(d - 1, -SIN_FIN, if o.ruido > 0 { SIN_FIN } else { -cs }, 1);
            mt.p.deshaz();
            if mt.alto { break; }
            m.nota = s;
            if s > cs { (cs, cual) = (s, *m); }
        }
        if mt.fuera { return nada(0, mt.nodos); }
        if mt.alto { break; }
        (mejor, nota, hecha) = (cual, cs, d);
        Motor::ordena(&mut raiz);
        if nota.abs() > MATE - 200 { break; }
        if (mt.reloj)().is_none_or(|t| t.saturating_sub(t0) * 100 > o.ms * 45) { break; }
    }
    if o.ruido > 0 && hecha > 0 {
        let pesa = |m: &Mov| exp((m.nota - nota) as f64 / (o.ruido as f64 / 2.5));
        let vale = |m: &&Mov| m.nota >= nota - o.ruido && m.nota > -MATE + 200;
        let total: f64 = raiz.iter().filter(vale).map(pesa).sum();
        *azar = azar.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut r = (*azar >> 33) as f64 / (1u64 << 31) as f64 * total;
        for m in raiz.iter().filter(vale) {
            r -= pesa(m);
            if r <= 0.0 { (mejor, nota) = (*m, m.nota); break; }
        }
    }
    Pensado { m: Some(mejor), nota, prof: hecha, nodos: mt.nodos }
}

const PASADO: [i32; 8] = [0, 120, 80, 50, 30, 15, 8, 0];
// Cuánto gana o pierde cada pieza según dónde esté, vista desde las blancas
#[rustfmt::skip]
const PEON: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0,
    50, 50, 50, 50, 50, 50, 50, 50,
    10, 10, 20, 30, 30, 20, 10, 10,
    5, 5, 10, 25, 25, 10, 5, 5,
    0, 0, 0, 20, 20, 0, 0, 0,
    5, -5, -10, 0, 0, -10, -5, 5,
    5, 10, 10, -20, -20, 10, 10, 5,
    0, 0, 0, 0, 0, 0, 0, 0,
];
#[rustfmt::skip]
const CABALLO: [i32; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50,
    -40, -20, 0, 0, 0, 0, -20, -40,
    -30, 0, 10, 15, 15, 10, 0, -30,
    -30, 5, 15, 20, 20, 15, 5, -30,
    -30, 0, 15, 20, 20, 15, 0, -30,
    -30, 5, 10, 15, 15, 10, 5, -30,
    -40, -20, 0, 5, 5, 0, -20, -40,
    -50, -40, -30, -30, -30, -30, -40, -50,
];
#[rustfmt::skip]
const ALFIL: [i32; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20,
    -10, 0, 0, 0, 0, 0, 0, -10,
    -10, 0, 5, 10, 10, 5, 0, -10,
    -10, 5, 5, 10, 10, 5, 5, -10,
    -10, 0, 10, 10, 10, 10, 0, -10,
    -10, 10, 10, 10, 10, 10, 10, -10,
    -10, 5, 0, 0, 0, 0, 5, -10,
    -20, -10, -10, -10, -10, -10, -10, -20,
];
#[rustfmt::skip]
const TORRE: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0,
    5, 10, 10, 10, 10, 10, 10, 5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    -5, 0, 0, 0, 0, 0, 0, -5,
    0, 0, 0, 5, 5, 0, 0, 0,
];
#[rustfmt::skip]
const DAMA: [i32; 64] = [
    -20, -10, -10, -5, -5, -10, -10, -20,
    -10, 0, 0, 0, 0, 0, 0, -10,
    -10, 0, 5, 5, 5, 5, 0, -10,
    -5, 0, 5, 5, 5, 5, 0, -5,
    0, 0, 5, 5, 5, 5, 0, -5,
    -10, 5, 5, 5, 5, 5, 0, -10,
    -10, 0, 5, 0, 0, 0, 0, -10,
    -20, -10, -10, -5, -5, -10, -10, -20,
];
#[rustfmt::skip]
const REY: [i32; 64] = [
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -30, -40, -40, -50, -50, -40, -40, -30,
    -20, -30, -30, -40, -40, -30, -30, -20,
    -10, -20, -20, -20, -20, -20, -20, -10,
    20, 20, 0, 0, 0, 0, 20, 20,
    20, 30, 10, 0, 0, 10, 30, 20,
];
#[rustfmt::skip]
const REY_FINAL: [i32; 64] = [
    -50, -40, -30, -20, -20, -30, -40, -50,
    -30, -20, -10, 0, 0, -10, -20, -30,
    -30, -10, 20, 30, 30, 20, -10, -30,
    -30, -10, 30, 40, 40, 30, -10, -30,
    -30, -10, 30, 40, 40, 30, -10, -30,
    -30, -10, 20, 30, 30, 20, -10, -30,
    -30, -30, 0, 0, 0, 0, -30, -30,
    -50, -30, -30, -30, -30, -30, -30, -50,
];
