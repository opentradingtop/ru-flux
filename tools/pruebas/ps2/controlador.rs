//! Un controlador PS/2 de mentira con un teclado y un panel tactil (o un raton), para probar en el Mac rust/nucleo/entrada.rs tal cual: que el
//! panel se reconozca aunque el teclado hable a la vez, aunque lo hayan dejado mandando o aunque haga falta reiniciarlo. Lo lanza tools/ps2_test.py.
#![allow(dead_code, unused, non_upper_case_globals)]
use std::cell::RefCell;
use std::collections::VecDeque;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Que { Synaptics, Raton, Alps, Alps7, Nada }
pub struct Equipo {
    us: u64, cola: VecDeque<(u64, u8, bool)>, orden: u8, al_raton: bool, teclado: bool, raton: bool, tecla: Option<u64>,
    que: Que, atascado: bool, manda: bool, espera: u8, arg: u8, trozos: Vec<u8>, iguales: (u8, u8), pub modo: u8, pub dicho: Vec<String>, sale: u64, repite: u32,
    /// ALPS 7: en ordenes, los cuartetos que lleva, y sus registros.
    ordenes: bool, cuartos: Vec<u8>, lleva: u8, reg: std::collections::BTreeMap<u16, u8>, sordo: bool, reinicios: u32,
}
thread_local! { pub static E: RefCell<Equipo> = RefCell::new(Equipo::nuevo(Que::Nada)); }
impl Equipo {
    pub fn nuevo(que: Que) -> Equipo { Equipo { us: 0, cola: VecDeque::new(), orden: 0, al_raton: false, teclado: true, raton: true, tecla: None, que, atascado: false, manda: false, espera: 0, arg: 0, trozos: vec![], iguales: (0, 0), modo: 0x40, dicho: vec![], sale: 0, repite: 0, ordenes: false, cuartos: vec![], lleva: 0, reg: [(0xc2d9, 0), (0xc397, 0x4F), (0xc398, 0x04), (0xc2c9, 0x28), (0xc2c4, 0)].into(), sordo: false, reinicios: 0 } }
    fn absoluto(&self) -> bool { self.que == Que::Alps7 && self.reg[&0xc2c4] & 2 != 0 }
    fn pon(&mut self, b: &[u8], raton: bool, tarda: u64) { for b in b { self.sale = self.sale.max(self.us + tarda) + 900; self.cola.push_back((self.sale, *b, raton)); } }
    fn pasa(&mut self, us: u64) {
        self.us += us;
        if self.teclado && self.tecla.is_some_and(|t| self.us >= t) { self.tecla = None; let (s, t) = (self.sale, self.us); self.cola.push_front((t, 0x9C, false)); self.sale = s.max(t) }
        if self.manda && self.raton && !self.absoluto() && self.cola.is_empty() { self.pon(&[0x08, 1, 1], true, 9000) }
    }
    fn lee(&mut self, p: u16) -> u8 {
        self.pasa(1);
        let hay = self.cola.front().filter(|c| c.0 <= self.us).copied();
        if p == 0x64 { return hay.map_or(0, |c| 1 | (c.2 as u8) << 5) }
        match hay { Some(c) => { self.cola.pop_front(); c.1 } None => 0 }
    }
    fn escribe(&mut self, p: u16, v: u8) {
        self.pasa(1);
        if p == 0x64 { match v { 0xAD => self.teclado = false, 0xAE => self.teclado = true, 0xA7 => self.raton = false, 0xA8 => self.raton = true, 0x20 => self.pon(&[0x47], false, 0), _ => {} } self.orden = v; return }
        match std::mem::take(&mut self.orden) { 0xD4 => self.orden_raton(v), 0x60 => {} _ => self.pon(&[0xFA], false, 300) }
    }
    fn orden_raton(&mut self, v: u8) {
        if self.que == Que::Nada { return }
        self.manda &= v == 0xF4; // mientras atiende una orden, calla
        if self.repite > 0 { self.repite -= 1; return self.pon(&[0xFE], true, 300) }
        if self.espera != 0 { let o = std::mem::take(&mut self.espera); self.arg = v; if o == 0xE8 { self.trozos.push(v & 3) } else if o == 0xF3 && v == 0x14 && self.trozos.len() == 4 { self.modo = self.trozo() } if o == 0xF3 { self.trozos.clear() } return self.pon(&[0xFA], true, 300) }
        if self.que == Que::Alps7 && self.ordenes && v != 0xEA && v != 0xFF {
            // cada orden es un cuarteto: cuatro dicen el registro, y dos mas lo escriben
            if v == 0xEC { self.cuartos.clear(); self.lleva = 0; return self.pon(&[0xFA], true, 300) }
            self.pon(&[0xFA], true, 300);
            let r = self.cuartos.iter().take(4).fold(0u16, |a, b| a << 4 | *b as u16);
            if self.lleva != 0 { let n = match (std::mem::take(&mut self.lleva), v) { (0xF3, x) => [0x0A, 0x14, 0x28, 0x3C, 0x50, 0x64, 0xC8].iter().position(|y| *y == x).expect("cuarteto") as u8 + 3, (_, x) => 11 + x }; self.cuarto(n); return }
            match v { 0xF0 => self.cuarto(0), 0xF6 => self.cuarto(1), 0xE7 => self.cuarto(2), 0xE6 => self.cuarto(15), 0xF2 => { self.pon(&[0], true, 0); self.cuarto(10) } 0xF3 | 0xE8 => self.lleva = v,
                0xE9 => { assert!(self.cuartos.len() == 4); let x = self.reg[&r]; self.pon(&[(r >> 8) as u8, r as u8, x], true, 0) } _ => panic!("orden {v:x}") }
            return
        }
        if matches!(v, 0xE6 | 0xE7 | 0xEC) { self.iguales = if self.iguales.0 == v { (v, self.iguales.1 + 1) } else { (v, 1) } } else if v != 0xE9 { self.iguales = (0, 0) }
        self.pon(&[0xFA], true, 300);
        match v {
            0xE8 | 0xF3 => self.espera = v,
            0xE6 => self.trozos.clear(),
            0xF4 => self.manda = true,
            0xF6 => { self.trozos.clear(); self.manda = false }
            0xEA => self.ordenes = false,
            0xFF => { self.reinicios += 1; self.ordenes = false; self.reg.insert(0xc2c4, 0); self.atascado = false; self.modo = 0x40; self.pon(&[0xAA, 0], true, 400_000) }
            0xF2 => self.pon(&[0], true, 0),
            0xE9 => {
                let q = self.trozo();
                let r = match (self.que, self.trozos.len(), self.iguales) {
                    (Que::Synaptics, 4, _) if !self.atascado => match q { 0 => [1, 0x47, 0x18], 1 => [0x3B, 0x47, self.modo], 2 => [0xD0, 0x01, 0xB3], 8 => [75, 0x80, 129], 9 => [0x94, 0x33, 0], 0x0C => [0x12, 0x0C, 0], _ => [0; 3] },
                    (Que::Alps7, _, (0xE6, 3)) => [0, 0, 0x64], (Que::Alps7, _, (0xE7, 3)) => [0x73, 3, 0x0A], (Que::Alps7, _, (0xEC, 3)) => { self.ordenes = !self.sordo; self.cuartos.clear(); [0x88, 0xB0, 0x13] }
                    (Que::Alps, _, (0xE6, 3)) => [0, 0, 0x64], (Que::Alps, _, (0xE7, 3)) => [0x73, 3, 0x28], (Que::Alps, _, (0xEC, 3)) => [0x88, 0xB0, 0x22],
                    _ => [0, 2, 100],
                };
                self.trozos.clear();
                self.pon(&r, true, 0)
            }
            _ => {}
        }
    }
    fn cuarto(&mut self, n: u8) {
        self.cuartos.push(n);
        if self.cuartos.len() == 6 { let r = self.cuartos[..4].iter().fold(0u16, |a, b| a << 4 | *b as u16); self.reg.insert(r, self.cuartos[4] << 4 | self.cuartos[5]); self.cuartos.truncate(4) }
    }
    fn trozo(&self) -> u8 { self.trozos.iter().fold(0, |a, b| a << 2 | b) }
}
mod c { #[derive(Clone, Copy)] pub struct Entrada { pub clase: i32, pub a: i32, pub b: i32, pub c: i32, pub d: i32 } pub struct Tarea; }
mod cpu { use std::sync::atomic::AtomicU64; pub static ticks: AtomicU64 = AtomicU64::new(5000); pub fn udelay(us: u64) { super::E.with_borrow_mut(|e| e.pasa(us)) } pub fn cpuid(_: u32, _: u32) -> [u32; 4] { [0; 4] } }
mod puertos { pub unsafe fn lee(p: u16) -> u8 { super::E.with_borrow_mut(|e| e.lee(p)) } pub unsafe fn escribe(p: u16, v: u8) { super::E.with_borrow_mut(|e| e.escribe(p, v)) } }
mod tareas { pub unsafe fn task_wake(_: *mut crate::c::Tarea) {} }
mod mac { pub fn luz_teclado(_: Option<u8>) -> i64 { -1 } }
mod ventanas { use std::sync::atomic::AtomicU32; pub static scr_w: AtomicU32 = AtomicU32::new(1920); pub static scr_h: AtomicU32 = AtomicU32::new(1080); }
mod cerrojo {
    pub struct Cerrojo<T>(std::sync::Mutex<T>);
    impl<T> Cerrojo<T> { pub const fn nuevo(t: T) -> Self { Cerrojo(std::sync::Mutex::new(t)) } pub fn coge(&self) -> std::sync::MutexGuard<'_, T> { self.0.try_lock().expect("cogido dos veces") } }
}
#[macro_export]
macro_rules! registro { ($($a:tt)*) => { $crate::E.with_borrow_mut(|e| e.dicho.push(format!($($a)*))) } }
#[path = "entrada.rs"]
mod entrada;
/// Los dedos en un panel como el del E560, hasta la cola del gestor de ventanas.
fn alps7() {
    let paquete = |d: &[(i32, i32)]| -> [u8; 6] {
        let (x1, y1) = d.first().map_or((0, 0x7FF), |q| (q.0, 0x7FF - q.1)); let (x2, y2) = d.get(1).map_or((0, 0x7FF), |q| (q.0, 0x7FF - q.1)); let tres = d.len() > 2;
        [0x48 | (y1 & 7) as u8, (y1 >> 3) as u8, 0x40 | (x1 >> 4 & 0x80) as u8 | (x1 >> 5 & 0x3F) as u8, 0x48 | (x2 >> 4 & 0x80) as u8 | (x1 << 1 & 0x30) as u8 | (x1 & 7) as u8,
         (x2 >> 3 & 0x80) as u8 | if tres { (x2 >> 4 & 0x3C) as u8 | (y2 >> 4 & 2) as u8 | 1 } else { 0x40 | (x2 >> 4 & 0x3F) as u8 }, (y2 >> 3 & 0x80) as u8 | (y2 >> 4 & if tres { 0x3C } else { 0x3F }) as u8]
    };
    let manda = |b: &[u8]| {
        E.with_borrow_mut(|e| { assert!(e.reg[&0xc2c4] == 2 && e.reg[&0xc2c9] == 0x64 && !e.ordenes, "{:x?}", e.reg); e.sale = e.us; e.pon(b, true, 0); e.pasa(10_000) });
        for _ in 0..10 { cpu::ticks.fetch_add(1, std::sync::atomic::Ordering::Relaxed); entrada::ps2_poll(); }
    };
    let mut cuenta = |que: &str| { let (mut r, mut d, mut z, mut b) = ((0, 0), 0, 0, vec![]); while let Some(x) = entrada::saca() { match x.clase { 2 => { r = (r.0 + x.a, r.1 + x.b); b.push(x.c) } 6 => d += x.b, 7 => z += x.a, _ => {} } } b.dedup(); println!("{que}: puntero {r:?} pagina {d} zoom {z} botones {b:?}"); };
    let van = |a: &[(i32, i32)], b: &[(i32, i32)]| { for k in 0..=40 { let d: Vec<_> = a.iter().zip(b).map(|(a, b)| (a.0 + (b.0 - a.0) * k / 40, a.1 + (b.1 - a.1) * k / 40)).collect(); manda(&paquete(&d)) } for _ in 0..30 { manda(&[0x48, 0, 0x40, 0x48, 0, 0]) } };
    van(&[(1000, 1000)], &[(2000, 1000)]); cuenta("un dedo");
    van(&[(1500, 400), (2200, 400)], &[(1500, 1300), (2200, 1300)]); cuenta("dos dedos");
    van(&[(1900, 900), (2200, 900), (2000, 600)], &[(900, 900), (3200, 900), (2000, 300)]); cuenta("tres dedos");
    manda(&[0x48, 0xC9, 0x45, 0x4B, 0x06, 0]); manda(&[0x48, 0xC8, 0x40, 0x48, 0x06, 0]); cuenta("trackpoint");
    // quitar los gestos lo deja como raton, y ponerlos otra vez
    entrada::pon_gestos(0); let r = E.with_borrow(|e| (e.reg[&0xc2c4], e.manda, e.reinicios)); E.with_borrow_mut(|e| { e.manda = false; e.cola.clear() }); println!("quitados: {r:x?} {}", entrada::gestos());
    entrada::pon_gestos(1); E.with_borrow_mut(|e| { e.manda = false; e.cola.clear() }); van(&[(1500, 400), (2200, 400)], &[(1500, 1300), (2200, 1300)]); cuenta("puestos");
    // el panel se reinicia solo y vuelve a ser un raton: se nota y se arregla
    E.with_borrow_mut(|e| { e.reg.insert(0xc2c4, 0); e.manda = true }); for _ in 0..90 { E.with_borrow_mut(|e| e.pasa(30_000)); entrada::ps2_poll(); } println!("repuesto: {:x}", E.with_borrow(|e| e.reg[&0xc2c4]));
    E.with_borrow(|e| for l in &e.dicho[1..] { println!("  {l}") });
}
/// Cada caso va en un proceso aparte: las variables del controlador son unicas.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let que = match a[1].as_str() { "synaptics" | "atascado" | "mandando" | "repite" => Que::Synaptics, "raton" => Que::Raton, "alps" => Que::Alps, "alps7" | "alps7sordo" => Que::Alps7, _ => Que::Nada };
    E.with_borrow_mut(|e| { *e = Equipo::nuevo(que); e.tecla = a.get(2).map(|t| t.parse().unwrap()); e.atascado = a[1] == "atascado"; e.manda = a[1] == "mandando"; e.sordo = a[1] == "alps7sordo"; e.repite = (a[1] == "repite") as u32 * 2; });
    entrada::arranca();
    let gestos = entrada::gestos();
    E.with_borrow(|e| println!("{} modo {:02x} {} ms | {}", if gestos { "GESTOS" } else { "RATON" }, e.modo, e.us / 1000, e.dicho.join(" | ")));
    if !gestos { return }
    if que == Que::Alps7 { return alps7() }
    // el boton izquierdo del TrackPoint, que llega por el panel; la soltura de la tecla no se ha perdido
    E.with_borrow_mut(|e| { e.manda = false; e.cola.clear(); e.sale = 0; for _ in 0..1 { e.pon(&[0x80, 0, 0, 0xC2, 1, 0], true, 0) } e.pasa(20_000); });
    entrada::ps2_poll();
    let mut v = vec![]; while let Some(x) = entrada::saca() { v.push((x.clase, x.a, x.b, x.c)) } println!("{v:?}");
}
