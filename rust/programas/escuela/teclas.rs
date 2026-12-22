//! Lo que se escribe en los ejercicios y en los juegos: una casilla grande, y las teclas que se usan.
use super::*;
pub const INTRO: u32 = 0x28;
pub const BORRA: u32 = 0x2A;
pub const K_RIGHT: u32 = 0x4F;
pub const K_LEFT: u32 = 0x50;
pub const K_DOWN: u32 = 0x51;
pub const K_UP: u32 = 0x52;
/// La letra que se ha escrito, si es de las que se ven.
pub fn letra(e: &Evento) -> Option<char> { char::from_u32(e.letra).filter(|c| *c >= ' ' && *c != '\u{7f}' && e.mods & 2 == 0) }
pub fn intro(e: &Evento) -> bool { e.tecla == INTRO || e.tecla == 0x58 || e.letra == 10 || e.letra == 13 }
#[derive(Default)]
pub struct Casilla { pub t: String }
impl Casilla {
    pub fn tecla(&mut self, e: &Evento, cabe: usize) -> bool {
        if e.tecla == BORRA || e.letra == 8 { self.t.pop(); return true; }
        match letra(e) { Some(c) if self.t.chars().count() < cabe => { self.t.push(c); true } _ => false }
    }
    pub fn dibuja(&self, l: &mut Lienzo, x: i32, y: i32, w: i32, h: i32, c: u32) {
        l.marco(x, y, w, h, 9, 0xFFFFFF, c);
        let mut k = h * 55 / 100;
        while k > 12 && ancho_rotulo(&self.t, k, 0) > w - 28 { k -= 1; }
        let a = ancho_rotulo(&self.t, k, 0);
        let x0 = x + (w - a) / 2;
        l.v.rotulo(x0, y + (h - k) / 2 - 1, &self.t, k, TINTA, 0);
        l.v.rect(x0 + a + 2, y + (h - k) / 2, 2, k + 2, c);
    }
}
