//! Una Intel 3165 de mentira, para probar en el Mac el controlador de verdad (rust/nucleo/iwm.rs, tal cual) con la estacion de verdad y el
//! aire de rust/wifi/simulada.rs. La tarjeta tiene sus registros, su memoria, su DMA y un «programa» estricto: comprueba lo que mide cada
//! orden, en que orden llegan y lo que hace falta antes de cada una, y si algo no cuadra se queja o se cuelga como la de verdad.
//! Lo que no puede decir es si la tarjeta de verdad quiere algo mas: eso solo se ve en el equipo. Lo lanza tools/iwm_test.py.
#![allow(dead_code)]
mod wifi {
    use core::ffi::CStr;
    use core::sync::atomic::Ordering::*;
    pub use crate::falso::*;
    use ru_wifi::cifra::cabecera_datos;
    use ru_wifi::ordenes::Canal;
    use ru_wifi::tramas::{self, Red};
    include!(concat!(env!("IWM_PIEZAS"), "/piezas.rs")); // las constantes, la cola y las llegadas de rust/nucleo/wifi.rs
    #[path = "iwm.rs"]
    pub mod iwm;
    pub use iwm::Serie7;
    pub enum Placa { Serie7(Caja<Serie7>) }
    #[derive(Debug, PartialEq)]
    pub enum Hay { Lista, Arrancando, Apagada }
    fn hay(_: Hay) {}
    pub struct Archivo<'a> { pub quien: &'static str, nombre: &'a str, de: &'a str, version: &'a str, huella: &'a [u8; 32] }
    fn firmware(_: &Archivo) -> &'static [u8] { crate::falso::ucode() }
    fn prepara_pci(_: &Pci) -> Result<(u64, i32), &'static str> { Ok((0xf000_0000, 0x40)) }
    fn dma(n: usize) -> Result<Dma, &'static str> { Dma::si_hay(n).ok_or("sin memoria") }
    pub fn tipo(t: &Serie7) -> &'static CStr { t.m.tipo }
    /// La tarjeta vista por la estacion, como `Hierro` en wifi.rs.
    pub struct Hierro<'a>(pub &'a mut Serie7);
    impl ru_wifi::estado::Radio for Hierro<'_> {
        fn ahora(&self) -> u64 { ahora() }
        fn manda(&mut self, t: &[u8]) { if !self.0.manda_trama(t, 2) { registro!("no se puede mandar una trama"); } }
        fn sintoniza(&mut self, r: &Red) { self.0.sintoniza(r) }
        fn asociada(&mut self, r: &Red, aid: u16) { self.0.asociada(r, aid) }
        fn suelta(&mut self) { self.0.suelta() }
    }
    /// Lo que hace la tarea del WiFi a cada vuelta. Da las tramas de Ethernet que llegan.
    pub fn vuelta(t: &mut Serie7, e: &mut ru_wifi::estado::Estacion) -> Vec<Vec<u8>> {
        t.sondea();
        t.repasa();
        let (mut b, mut o, mut v) = ([0u8; LLEGADA], [0u8; 1600], vec![]);
        while let Some((n, c, s)) = t.llegan.saca(&mut b) {
            let m = e.recibe(&mut b[..n], c, s, &mut Hierro(t), &mut o);
            if m > 0 { v.push(o[..m].to_vec()) }
        }
        if !(t.buscando() && e.estado == ru_wifi::estado::Estado::Libre) { e.tiempo(&mut Hierro(t)); }
        msleep(1);
        v
    }
}
#[macro_use]
mod falso {
    use std::cell::{Cell, RefCell};
    use std::collections::{BTreeMap, BTreeSet, VecDeque};
    use ru_wifi::simulada::Aire;
    thread_local! {
        static RELOJ: Cell<u64> = const { Cell::new(1_000_000) };   // en microsegundos
        static RAM: RefCell<(Vec<u64>, usize)> = RefCell::new((vec![0; 16 << 17], 0));
        pub static LA: RefCell<Chip> = RefCell::new(Chip::default());
        static UCODE: Cell<&'static [u8]> = const { Cell::new(&[]) };
        pub static DICHO: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
    }
    #[macro_export]
    macro_rules! registro { ($($a:tt)*) => { $crate::falso::anota(format!($($a)*)) } }
    pub(crate) use registro;
    pub fn anota(s: String) { println!("{:9.3} {s}", ahora() as f64 / 1000.0); DICHO.with_borrow_mut(|d| d.push(s)) }
    pub fn pon_ucode(b: Vec<u8>) { UCODE.set(Box::leak(b.into_boxed_slice())) }
    pub fn ucode() -> &'static [u8] { UCODE.get() }
    pub fn ahora() -> u64 { RELOJ.get() / 1000 }
    pub fn udelay(us: u64) { RELOJ.set(RELOJ.get() + us); LA.with_borrow_mut(|c| c.pasa()) }
    pub fn msleep(ms: u64) { for _ in 0..ms { udelay(1000) } }

    const FIS: u32 = 0x1000_0000;
    pub struct Dma { i: usize, n: usize }
    fn ram<R>(f: impl FnOnce(&mut [u8]) -> R) -> R { RAM.with_borrow_mut(|r| f(unsafe { std::slice::from_raw_parts_mut(r.0.as_mut_ptr().cast(), r.0.len() * 8) })) }
    impl Dma {
        pub fn nueva(n: usize) -> Dma { Dma::si_hay(n).unwrap() }
        pub fn si_hay(n: usize) -> Option<Dma> {
            let n = n.div_ceil(4096).max(1) * 4096;
            let al = n.next_power_of_two().min(65536);
            RAM.with_borrow_mut(|r| { let i = r.1.next_multiple_of(al); r.1 = i + n; (r.1 <= r.0.len() * 8).then_some(Dma { i, n }) })
        }
        pub fn n(&self) -> usize { self.n }
        pub fn fisica(&self) -> u32 { FIS + self.i as u32 }
        pub fn lee32(&self, i: usize) -> u32 { assert!(i % 4 == 0 && i + 4 <= self.n); u32::from_le_bytes(de_ram(self.fisica() + i as u32, 4).try_into().unwrap()) }
        pub fn pon32(&self, i: usize, v: u32) { self.mete(i, &v.to_le_bytes()) }
        pub fn mete(&self, i: usize, b: &[u8]) { assert!(i + b.len() <= self.n); ram(|r| r[self.i + i..self.i + i + b.len()].copy_from_slice(b)) }
        pub fn saca(&self, i: usize, b: &mut [u8]) { assert!(i + b.len() <= self.n); ram(|r| b.copy_from_slice(&r[self.i + i..self.i + i + b.len()])) }
        pub fn borra(&self, i: usize, n: usize) { assert!(i + n <= self.n); ram(|r| r[self.i + i..self.i + i + n].fill(0)) }
    }
    fn de_ram(f: u32, n: usize) -> Vec<u8> { let i = (f - FIS) as usize; ram(|r| r[i..i + n].to_vec()) }
    fn a_ram(f: u32, b: &[u8]) { let i = (f - FIS) as usize; ram(|r| r[i..i + b.len()].copy_from_slice(b)) }
    pub struct Caja<T>(Box<T>);
    impl<T> Caja<T> { pub fn nueva(t: T) -> Caja<T> { Caja(Box::new(t)) } }
    impl<const N: usize> Caja<[u8; N]> { pub fn ceros() -> Self { Caja(Box::new([0; N])) } }
    impl<T> std::ops::Deref for Caja<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
    impl<T> std::ops::DerefMut for Caja<T> { fn deref_mut(&mut self) -> &mut T { &mut self.0 } }
    pub struct Pci;
    impl Pci { pub fn lee(&self, r: i32) -> u32 { match r { 0x50 => 2, 0x68 => 1 << 10, _ => 0 } } }
    pub struct Registros;
    impl Registros {
        pub fn nuevos(_: u64, _: usize) -> Registros { Registros }
        pub fn lee(&self, i: usize) -> u32 { assert!(i % 4 == 0 && i < 0x2000); LA.with_borrow_mut(|c| c.lee(i)) }
        pub fn pon(&self, i: usize, v: u32) { assert!(i % 4 == 0 && i < 0x2000); LA.with_borrow_mut(|c| c.pon(i, v)) }
    }

    #[derive(Default, PartialEq, Clone, Copy, Debug)]
    enum Va { #[default] Nada, Inicio, Normal, Colgada }
    #[derive(Default)]
    pub struct Chip {
        r: BTreeMap<usize, u32>, prph: BTreeMap<u32, u32>, sram: BTreeMap<u32, u32>, va: Va, int: u32, rx: usize, cabe: usize, paquetes: VecDeque<Vec<u8>>,
        leidas: [usize; 32], colas: BTreeMap<usize, (u8, u8)>, canales: [u8; 3], nodos: BTreeSet<u8>, red: Option<([u8; 6], bool)>, enlace: bool, reparto: bool, radio: bool,
        turno: Option<(u32, u64, u64, bool)>, turnos: u32, busca: Option<u64>, seca: bool, pub aire: Option<Aire>, pub males: Vec<String>, pub oidas: u32, pub dadas: BTreeMap<u16, u32>,
        /// Lo que se le pide que haga mal: colgarse con esa orden (tantas veces), no mandar nada, no oir faros.
        pub cuelga: Option<(u16, u32)>, pub muda: bool, pub sin_tim: bool, calib: BTreeSet<(u8, u16)>, pub lentas: BTreeSet<u8>, pub asociada: bool,
    }
    fn w(b: &[u8], i: usize) -> u32 { u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) }
    fn h(b: &[u8], i: usize) -> u16 { u16::from_le_bytes(b[i..i + 2].try_into().unwrap()) }
    const MIA: [u8; 6] = [0x02, 0x31, 0x65, 0, 0, 1];
    impl Chip {
        pub fn mal(&mut self, s: impl Into<String>) { let s = s.into(); println!("{:9.3}   MAL: {s}", ahora() as f64 / 1000.0); self.males.push(s) }
        fn reg(&self, i: usize) -> u32 { self.r.get(&i).copied().unwrap_or(0) }
        fn dentro(&mut self, que: &str) { if self.reg(0x24) & 0xc != 0xc { self.mal(format!("{que} sin pedir la tarjeta")) } }
        pub fn lee(&mut self, i: usize) -> u32 {
            match i {
                0x08 => { self.pasa(); self.int }
                0x24 => { let v = self.reg(0x24); v & !1 | 1 << 27 | (v >> 2 & 1) }
                0x28 => 0x0000_0210,
                0x450 => { self.dentro("se lee de dentro"); *self.prph.get(&(self.reg(0x448) & 0xff_ffff)).unwrap_or(&(if self.reg(0x448) & 0xff_ffff == 0xa0_2c00 { 0x80_8000 } else { 0 })) }
                0x41c => { self.dentro("se lee la memoria"); self.sram.get(&self.reg(0x40c)).copied().unwrap_or(0) }
                0x1c44 => 1 << 24,
                0x1eb0 => 0xffff_0000,
                _ => self.reg(i),
            }
        }
        pub fn pon(&mut self, i: usize, v: u32) {
            match i {
                0x08 => { self.int &= !v; return }
                0x10 => return,
                0x20 => {
                    if v & 1 << 7 != 0 { let (a, m, c) = (self.aire.take(), std::mem::take(&mut self.males), self.cuelga); let (o, d, mu, st, le) = (self.oidas, std::mem::take(&mut self.dadas), self.muda, self.sin_tim, std::mem::take(&mut self.lentas)); *self = Chip { aire: a, males: m, cuelga: c, oidas: o, dadas: d, muda: mu, sin_tim: st, lentas: le, ..Default::default() }; return }
                    if v == 0 && self.va == Va::Nada { self.r.insert(i, v); self.arranca(); return }
                    self.r.insert(i, if v & 1 << 9 != 0 { v | 1 << 8 } else { v });
                    return
                }
                0x44c => { self.dentro("se escribe dentro"); let a = self.reg(0x444) & 0xff_ffff; self.prph.insert(a, v); return }
                0x418 => { self.dentro("se escribe la memoria"); self.sram.insert(self.reg(0x410), v); return }
                0x1e20 if v == 1 << 31 | 1 << 20 => {
                    self.dentro("se carga");
                    let (a, n) = (self.reg(0x19c8), self.reg(0x194c) as usize);
                    if (0x4_0000..0x5_8000).contains(&a) != (self.prph.get(&0xa0_1ff8).unwrap_or(&0) & 1 != 0) { self.mal(format!("carga en {a:x} con la memoria lejana mal puesta")) }
                    for (k, x) in de_ram(self.reg(0x1948), n).chunks(4).enumerate() { let mut y = [0; 4]; y[..x.len()].copy_from_slice(x); self.sram.insert(a + k as u32 * 4, u32::from_le_bytes(y)); }
                    self.int |= 1 << 27;
                }
                0x460 => { self.cola((v >> 8) as usize, (v & 0xff) as usize); return }
                _ => {}
            }
            self.r.insert(i, v);
        }
        fn arranca(&mut self) {
            let a = ru_wifi::ordenes7::archivo(ucode()).unwrap();
            let es = |p: &ru_wifi::ordenes7::Programa, s: &BTreeMap<u32, u32>| p.trozos().iter().all(|t| ucode()[t.desde..t.desde + t.largo].chunks(4).enumerate().all(|(k, x)| x.len() < 4 || s.get(&(t.destino + k as u32 * 4)) == Some(&w(x, 0))));
            self.va = if es(&a.inicio, &self.sram) { Va::Inicio } else if es(&a.normal, &self.sram) { Va::Normal } else { self.mal("el programa cargado no es ninguno de los dos"); return };
            if self.reg(0x1c00) != 0x8080_1114 { self.mal(format!("recepcion {:x}", self.reg(0x1c00))) }
            if self.reg(0x00) & 0xff0f != 0x9000 { self.mal(format!("radio {:x}", self.reg(0))) }
            if self.prph.get(&0xa0_2c10) != Some(&0) { self.mal("el planificador, en marcha antes de tiempo") }
            let mut d = vec![0u8; 68]; d[..2].copy_from_slice(&0xcafeu16.to_le_bytes()); d[20..24].copy_from_slice(&0x80_1000u32.to_le_bytes()); d[40..44].copy_from_slice(&0x80_8000u32.to_le_bytes());
            self.paquetes.push_back(vec![]); self.avisa_como(0x01, 0, 0, &d); // con la cola y el sitio de la primera orden: no es su respuesta
        }
        fn avisa_como(&mut self, cod: u16, sitio: u8, cola: u8, d: &[u8]) {
            let mut p = ((d.len() + 4) as u32).to_le_bytes().to_vec(); p.extend([cod as u8, (cod >> 8) as u8, sitio, cola]); p.extend_from_slice(d); self.paquetes.push_back(p)
        }
        fn avisa(&mut self, cod: u16, d: &[u8]) { self.avisa_como(cod, 0, 0x80, d) }
        fn revienta(&mut self, por: &str) {
            println!("{:9.3}   la tarjeta se cuelga: {por}", ahora() as f64 / 1000.0);
            self.va = Va::Colgada; self.int |= 1 << 25; self.sram.insert(0x80_1000, 1); self.sram.insert(0x80_1004, 0x1234);
        }
        fn cola(&mut self, q: usize, hasta: usize) {
            if self.va == Va::Nada { if hasta != 0 { self.mal("una orden sin programa") } return }
            if self.va == Va::Colgada { return }
            if q == 0 && self.prph.get(&0xa0_2c10) != Some(&0xff) { return } // se esta poniendo en marcha
            self.r.insert(0x8000 + q, hasta as u32);
            self.avanza(q);
        }
        fn avanza(&mut self, q: usize) {
            let hasta = self.reg(0x8000 + q) as usize;
            while self.leidas[q] != hasta && self.va != Va::Colgada {
                let k = self.leidas[q];
                if q == 5 && (self.muda || !(self.reparto && self.enlace) && !self.turno.is_some_and(|t| t.3)) && !self.seca { return } // sin aire, se queda en la cola
                let base = self.reg(0x19d0 + q * 4) << 8;
                let d = de_ram(base + k as u32 * 128, 128);
                let n = d[3] as usize;
                let tb: Vec<(u32, usize)> = (0..n).map(|i| (w(&d, 4 + i * 6), (h(&d, 8 + i * 6) >> 4) as usize)).collect();
                let b: Vec<u8> = tb.iter().flat_map(|t| de_ram(t.0, t.1)).collect();
                let tabla = (self.prph[&0xa0_2c08] << 10) + (q * 320 + k) as u32 * 2;
                let bc = h(&de_ram(tabla, 2), 0);
                if k < 64 && h(&de_ram(tabla + 512, 2), 0) != bc { self.mal("la copia de la tabla no es igual") }
                if b[2] as usize != k || b[3] as usize != q { self.mal(format!("cabecera {:02x?} en la cola {q} sitio {k}", &b[..4])) }
                self.leidas[q] = (k + 1) % 256;
                if q == 0 { self.dentro("una orden"); if bc != 2 || n != 1 { self.mal("descriptor de orden") } self.orden(k as u8, &b) } else { self.trama(k, &tb, &b, bc) }
            }
        }
        fn orden(&mut self, k: u8, b: &[u8]) {
            let cod = h(b, 0);
            let c = if cod >> 8 == 0 { &b[4..] } else { if h(b, 4) as usize != b.len() - 8 { self.mal("largo de la orden") } &b[8..] };
            *self.dadas.entry(cod).or_default() += 1;
            if let Some((x, n)) = self.cuelga && x == cod && n > 0 { self.cuelga = Some((x, n - 1)); return self.revienta("porque se lo han pedido") }
            let mide = match cod { 0x9b | 0x88 | 0x1e => 8, 0x98 | 0x7e | 0x77 | 0x19 | 0x500 => 4, 0xd1 => 92, 0x6a | 0x1d | 0xd0 => 12, 0x08 => 36, 0x18 => 44, 0x28 => 148, 0x29 => 36, 0x2b => 24, 0x2c => 48, 0x4e => 88, 0x51 => 1772, 0x52 => 0, 0x6c => c.len(), 0xa9 => 40, 0xc8 => 28, 0xd2 => 44, 0xee => 32, 0x404 => 20, _ => { self.mal(format!("orden {cod:x}")); c.len() } };
            if c.len() != mide { return self.revienta(&format!("la orden {cod:x} mide {} y no {mide}", c.len())) }
            let inicio = matches!(cod, 0x9b | 0x88 | 0xd1 | 0x98 | 0x6a);
            if self.va == Va::Inicio && !inicio { return self.revienta("esa orden no es del programa de calibrar") }
            let mut r = vec![0u8; 4];
            match cod {
                0x88 => {
                    let mut s = vec![0u8; if h(c, 2) == 0 { 64 } else { 400 }];
                    if h(c, 2) == 0 { s[42..48].copy_from_slice(&[MIA[1], MIA[0], MIA[3], MIA[2], MIA[5], MIA[4]]) } else { s[2..4].copy_from_slice(&0x1100u16.to_le_bytes()); for n in 0..14 { s[64 + n * 2] = if n < 11 { 9 } else if n < 13 { 1 } else { 0 } } }
                    r = vec![0, 0, s.len() as u8, (s.len() >> 8) as u8, 0, 0, 0, 0]; r.extend(s);
                }
                0x6a => { self.radio = true; if self.va == Va::Inicio {
                    self.responde(k, cod, &r);
                    for (t, g) in [(1u8, 0u16), (2, 0)].into_iter().chain((0..9).map(|g| (4, g))).chain((0..9).map(|g| (5, g))) { let n = 200 + 100 * t as u16; let mut d = vec![t, 0, n as u8, (n >> 8) as u8]; d.extend(g.to_le_bytes()); d.resize(4 + n as usize, t * 16 + g as u8); self.avisa(0x6b, &d); }
                    self.avisa(0x04, &[0; 4]); return
                } else if self.calib.len() != 20 { self.mal(format!("solo {} resultados de la calibracion", self.calib.len())) } }
                0x6c => { let n = h(c, 2) as usize; if n + 4 != c.len() || c[6..].iter().any(|&x| x != c[0] * 16 + c[4]) { self.mal("resultado de la calibracion cambiado") } self.calib.insert((c[0], h(c, 4))); }
                0x1d => { if c[4] != 1 || c[7] != 64 { self.mal("cola") } self.colas.insert(c[3] as usize, (c[1], c[6])); }
                0x18 => {
                    let (sta, cambia) = (c[16], c[0] == 1);
                    if cambia != self.nodos.contains(&sta) { return self.revienta("nodo que no esta, o que ya estaba") }
                    if sta == 0 && !cambia && (!self.enlace || w(c, 40) != 1 << 5 || !self.colas.contains_key(&5)) { return self.revienta("nodo sin enlace o sin cola") }
                    if sta == 1 && (w(c, 4) != 4 || self.colas.get(&1) != Some(&(1, 5))) { return self.revienta("nodo de buscar") }
                    if cambia && w(c, 24) == 1 << 12 { self.seca = w(c, 20) != 0 } else { self.nodos.insert(sta); }
                    r = vec![1, 0, 0, 0];
                }
                0x19 => if !self.nodos.remove(&c[0]) { return self.revienta("quitar un nodo que no esta") } else if self.reg(0x8005) as usize != self.leidas[5] { return self.revienta("quitar un nodo con tramas") }
                0x1e => { self.seca = true; self.avanza(5); }
                0x08 => { let id = c[0] as usize; match w(c, 4) { 1 if self.canales[id] == 0 => {} 2 if self.canales[id] != 0 => {} _ => return self.revienta("canal") } if c[16] != 1 || !(1..=14).contains(&c[17]) || w(c, 20) != 1 || w(c, 24) != 0x1402 { self.mal("canal mal dicho") } self.canales[id] = c[17]; }
                0x28 => {
                    if !self.radio { self.mal("red sin radio") }
                    match w(c, 4) { 1 if self.red.is_none() => {} 2 | 3 if self.red.is_some() => {} _ => return self.revienta("red") }
                    if w(c, 4) == 3 { if self.enlace { return self.revienta("quitar una red enlazada") } self.red = None; if let Some(a) = &mut self.aire { a.suelta() } } else {
                        let ap: [u8; 6] = c[24..30].try_into().unwrap();
                        if c[16..22] != MIA || w(c, 8) != 5 || w(c, 52) & 0x44 != 0x44 { self.mal("red mal dicha") }
                        if self.red.is_none() && let Some(a) = &mut self.aire { a.sintoniza(ap) }
                        self.asociada = w(c, 100) == 1;
                        if self.asociada && (w(c, 120) == 0 || w(c, 124) != 3 * w(c, 116) || w(c, 136) != 5) { self.mal("ritmo de la red") }
                        self.red = Some((ap, self.asociada));
                    }
                }
                0x2b => match w(c, 4) { 1 if self.red.is_some() && !self.enlace => self.enlace = true, 3 if self.enlace && !self.nodos.contains(&0) => self.enlace = false, _ => return self.revienta("enlace") },
                0x2c => { let si = w(c, 4) != 0; if si && !self.enlace { return self.revienta("reparto sin enlace") } self.reparto = si }
                0x29 => match w(c, 4) {
                    1 if self.enlace && self.turno.is_none() => { self.turnos += 1; let t = ahora(); self.turno = Some((self.turnos, t + 15, t + 15 + w(c, 28) as u64, false)); r = [0u32, 0, self.turnos, 0].iter().flat_map(|x| x.to_le_bytes()).collect() }
                    3 if self.turno.is_some_and(|t| t.0 == w(c, 8)) => { self.turno = None; r = vec![0; 16] }
                    _ => return self.revienta("turno"),
                },
                0x51 => {
                    if self.busca.is_some() || !self.nodos.contains(&1) { return self.revienta("buscar") }
                    if c[4] != 13 || w(c, 12) & 2 == 0 || c[764 + 4] != 1 || c[764 + 12 * 12 + 4] != 13 || (w(c, 16) != 0) != self.asociada_o() { self.mal("busqueda mal dicha") }
                    self.busca = Some(ahora() + 1600); if let Some(a) = &mut self.aire { a.busca(ahora()) }
                }
                0x52 => if self.busca.is_some() { self.busca = Some(ahora()) }
                0xc8 => { r = vec![0; 16 + 14 * 4]; r[4..6].copy_from_slice(&u16::from_be_bytes(*b"ZZ").to_le_bytes()); r[12] = 14; for n in 0..13 { r[16 + n * 4] = if n < 11 { 9 } else { 1 } } }
                0x4e => if !self.nodos.contains(&0) { return self.revienta("velocidades sin nodo") }
                _ => {}
            }
            self.responde(k, cod, &r);
        }
        fn asociada_o(&self) -> bool { self.reparto }
        fn responde(&mut self, k: u8, cod: u16, r: &[u8]) { self.avisa_como(cod, k, 0, r) }
        fn trama(&mut self, k: usize, tb: &[(u32, usize)], b: &[u8], bc: u16) {
            if !self.nodos.contains(&0) { return self.revienta("trama sin nodo") }
            let (c, t) = (&b[4..60], &b[60..]);
            if tb.len() < 2 || tb[0].1 != 16 || tb[1].0 != tb[0].0 + 16 || b[0] != 0x1c { self.mal("descriptor de trama") }
            if h(c, 0) as usize != t.len() || bc as usize != (t.len() + 8).div_ceil(4) || w(c, 44) != tb[0].0 + 12 || w(c, 40) != u32::MAX { self.mal(format!("trama mal dicha: {} {} {bc}", h(c, 0), t.len())) }
            let gestion = t[0] & 0xc == 0;
            if gestion != (c[51] == 8) || (w(c, 4) & 1 << 4 != 0) != (w(c, 12) == 0) || gestion && w(c, 12) == 0 { self.mal("trama: clase o velocidad") }
            if w(c, 12) != 0 { self.lentas.insert(c[12]); }
            let va = !self.seca;
            if va { self.oidas += 1; if let Some(a) = &mut self.aire { a.recibe(t, ahora()) } }
            let mut r = vec![0u8; 44]; r[0] = 1; r[36] = if va { 1 } else { 0x88 }; r[40..44].copy_from_slice(&((k as u32 + 1) & 0xfff).to_le_bytes());
            self.avisa_como(0x1c, k as u8, 5, &r);
        }
        /// El tiempo: turnos, busquedas, lo que se oye, y los bufers que se llenan.
        pub fn pasa(&mut self) {
            if matches!(self.va, Va::Nada | Va::Colgada) { return }
            let t = ahora();
            if let Some(u) = self.turno { let aviso = |x: u32| [0, 0, u.0, 0, x, 1].iter().flat_map(|y: &u32| y.to_le_bytes()).collect::<Vec<u8>>();
                if !u.3 && t >= u.1 { self.turno = Some((u.0, u.1, u.2, true)); self.avisa(0x2a, &aviso(1)); self.avanza(5) } else if t >= u.2 { self.turno = None; self.avisa(0x2a, &aviso(2)) } }
            if self.busca.is_some_and(|b| t >= b) { self.busca = None; self.avisa(0xe7, &[0; 12]); self.avisa(0x6d, &[0; 16]) }
            if let Some(mut a) = self.aire.take() {
                a.tiempo(t); let mut o = [0u8; 800];
                while let Some((n, canal, senal)) = a.saca(&mut o) {
                    let mut f = o[..n].to_vec();
                    if self.busca.is_none() && !(self.enlace && canal == self.canales[0]) { continue }
                    if f[0] == 0x80 && !self.sin_tim { f.extend([5, 4, 1, 3, 0, 0]) }
                    let mut p = [0u8; 68]; p[4..8].copy_from_slice(&(t as u32 * 1000).to_le_bytes()); p[22] = canal; p[28] = (-senal) as u8; self.avisa(0xc0, &p);
                    let mut m = (f.len() as u32).to_le_bytes().to_vec(); m.extend(&f); m.extend(3u32.to_le_bytes()); self.avisa(0xc1, &m);
                }
                self.aire = Some(a);
            }
            // a los bufers: todos los que quepan en cada uno, en multiplos de 64, y una marca detras
            while !self.paquetes.is_empty() {
                let f = w(&de_ram((self.reg(0x1bc4) << 8) + self.rx as u32 * 4, 4), 0) << 8; let mut i = 0usize;
                a_ram(f, &[0xee; 4096]);
                while let Some(p) = self.paquetes.front() { if p.is_empty() { self.paquetes.pop_front(); continue } if i + p.len() + 8 > 4096 { break } a_ram(f + i as u32, p); i = (i + p.len()).next_multiple_of(64); self.paquetes.pop_front(); }
                if i < 4096 { a_ram(f + i as u32, &0x5555_0000u32.to_le_bytes()) }
                self.rx = (self.rx + 1) % 256; a_ram(self.reg(0x1bc0) << 4, &(self.rx as u32).to_le_bytes()); self.int |= 1 << 31;
            }
        }
    }
}
use falso::*;
use ru_wifi::{cifra::clave_de_red, estado::{Estacion, Estado}, simulada::{self, Aire}};
use wifi::{Hierro, Placa, Serie7, vuelta};
/// Un archivo de Intel de mentira, con su forma.
fn inventado() -> Vec<u8> {
    let mut b = vec![0u8; 88]; b[4..8].copy_from_slice(b"IWL\n");
    let mut mete = |t: u32, d: &[u8]| { b.extend(t.to_le_bytes()); b.extend((d.len() as u32).to_le_bytes()); b.extend(d); while b.len() % 4 != 0 { b.push(0) } };
    let u = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    mete(18, &u(&[0x5bfb_4b7f]));
    for (t, n3) in [(19u32, 69268usize), (20, 27856)] { for (a, n) in [(0x80_0000u32, 98304usize), (0, 196608), (0x4_0000, n3), (0xffff_cccc, 32), (0, 64)] { let mut d = u(&[a]); d.extend((0..n).map(|k| (k * 7 + k / 251 + t as usize + a as usize / 4096) as u8)); mete(t, &d); } }
    mete(22, &u(&[0, 0x008c_15fb, 0x9133])); mete(22, &u(&[1, 0x008c_15fb, 0])); mete(23, &u(&[0x0033_0018])); mete(31, &u(&[40]));
    mete(30, &u(&[0, 1 << 1 | 1 << 12])); mete(30, &u(&[2, 1 << 9 | 1 << 10])); mete(29, &u(&[0, 1 << 9 | 1 << 14]));
    b
}
fn di(s: &str) { println!("--- {s}"); }
fn hasta(t: &mut Serie7, e: &mut Estacion, ms: u64, que: &str, f: impl Fn(&Serie7, &Estacion) -> bool) {
    let l = ahora() + ms;
    while !f(t, e) { assert!(ahora() < l, "no llega: {que} (estado {:?}, aviso {:?})", e.estado, e.aviso); assert!(!t.fallo, "la tarjeta ha fallado: {que}"); vuelta(t, e); }
    println!("{:9.3} ya: {que}", ahora() as f64 / 1000.0);
}
fn males() { LA.with_borrow(|c| assert!(c.males.is_empty(), "males: {:?}", c.males)) }
fn dhcp(t: &mut Serie7, e: &mut Estacion) {
    // un DHCPDISCOVER: si vuelve la oferta, las claves, el cifrado y el envio y la recepcion de datos van bien
    let mut p = vec![0u8; 14 + 28 + 250]; p[..6].fill(255); p[6..12].copy_from_slice(&t.mem.mac); p[12] = 8; p[14] = 0x45; p[23] = 17; p[36..38].copy_from_slice(&[0, 67]); p[42] = 1; p[278..282].copy_from_slice(&[99, 130, 83, 99]); p[282..286].copy_from_slice(&[53, 1, 1, 255]);
    let s = e.envia(&p).to_vec(); assert!(!s.is_empty() && t.manda_trama(&s, 108));
    for _ in 0..300 { for o in vuelta(t, e) { if o[12..14] == [8, 0] && o.len() > 290 { println!("{:9.3} ya: contesta el DHCP", ahora() as f64 / 1000.0); return } } }
    panic!("el DHCP no contesta");
}
fn busca(t: &mut Serie7, e: &mut Estacion) { t.busca().unwrap(); hasta(t, e, 3000, "busqueda", |_, e| e.lista.n >= 3); while t.buscando() { vuelta(t, e); } }
fn nueva() -> (Caja<Serie7>, Estacion) {
    LA.with_borrow_mut(|c| c.aire = Some(Aire::nuevo([0x02, 0x31, 0x65, 0, 0, 1], clave_de_red(simulada::CONTRASENA, simulada::WPA2))));
    let Placa::Serie7(t) = wifi::iwm::empieza(&Pci, ru_wifi::ordenes7::de(0x8086, 0x3166).unwrap()).unwrap();
    let e = Estacion::nueva(t.mem.mac, [7; 32]); (t, e)
}
fn main() {
    pon_ucode(match std::env::args().nth(1) { Some(f) => std::fs::read(f).unwrap(), None => inventado() });
    di("arrancar, aunque se cuelgue con una orden que no es imprescindible"); LA.with_borrow_mut(|c| c.cuelga = Some((0x404, 1)));
    let (mut t, mut e) = nueva(); let (t, e) = (&mut *t, &mut e);
    assert!(DICHO.with_borrow(|d| d.iter().any(|x| x.contains("sin la orden de temperatura")))); males();
    di("buscar"); busca(t, e); assert_eq!(e.lista.n, 3); males();
    di("red con contrasena"); let pmk = clave_de_red(simulada::CONTRASENA, simulada::WPA2); let r = e.lista.busca(simulada::WPA2).unwrap();
    e.conecta(r, Some(pmk), &mut Hierro(t)); hasta(t, e, 5000, "conectada", |_, e| e.estado == Estado::Conectada); LA.with_borrow(|c| assert!(c.asociada, "sin decir que esta asociada")); dhcp(t, e);
    di("300 paquetes: la cola da la vuelta"); for _ in 0..300 { dhcp_solo(t, e); } dhcp(t, e); males();
    di("buscar dentro de la red, y quedarse 30 segundos"); busca(t, e); for _ in 0..30_000 { vuelta(t, e); } assert_eq!(e.estado, Estado::Conectada); dhcp(t, e); males();
    di("salir y entrar en la abierta, sin oir el ritmo"); LA.with_borrow_mut(|c| c.sin_tim = true); e.desconecta(&mut Hierro(t)); busca(t, e); let r = e.lista.busca(b"Cafeteria").unwrap(); e.conecta(r, None, &mut Hierro(t)); hasta(t, e, 5000, "conectada", |_, e| e.estado == Estado::Conectada); dhcp(t, e);
    LA.with_borrow(|c| assert!(!c.asociada)); LA.with_borrow_mut(|c| c.sin_tim = false); for _ in 0..300 { vuelta(t, e); } LA.with_borrow(|c| assert!(c.asociada, "el ritmo no se pone despues")); males();
    di("se va a buscar y se sale a la vez"); t.busca().unwrap(); e.desconecta(&mut Hierro(t)); for _ in 0..500 { vuelta(t, e); } assert!(!t.fallo); males();
    di("contrasena mala"); busca(t, e); let r = e.lista.busca(simulada::WPA2).unwrap(); e.conecta(r, Some([9; 32]), &mut Hierro(t)); hasta(t, e, 20_000, "fuera", |_, e| e.estado == Estado::Libre && e.quiere().is_none()); males();
    di("no sale nada al aire: se reintenta, y al soltar se vacia la cola"); LA.with_borrow_mut(|c| c.muda = true); e.conecta(r, Some(pmk), &mut Hierro(t)); hasta(t, e, 20_000, "fuera", |_, e| e.estado == Estado::Libre); LA.with_borrow_mut(|c| c.muda = false); e.desconecta(&mut Hierro(t)); males();
    di("se cuelga con una orden dentro de la red: se arranca otra vez y se vuelve a entrar"); busca(t, e); e.conecta(r, Some(pmk), &mut Hierro(t)); hasta(t, e, 5000, "conectada", |_, e| e.estado == Estado::Conectada);
    LA.with_borrow_mut(|c| c.cuelga = Some((0x51, 1))); assert!(t.busca().is_err() && t.fallo); e.desconecta(&mut Hierro(t)); t.rearranca().unwrap(); busca(t, e); e.conecta(r, Some(pmk), &mut Hierro(t)); hasta(t, e, 5000, "conectada", |_, e| e.estado == Estado::Conectada); dhcp(t, e); males();
    di("se cuelga al soltar la red"); LA.with_borrow_mut(|c| c.cuelga = Some((0x1e, 1))); e.desconecta(&mut Hierro(t)); assert!(!t.fallo); busca(t, e); e.conecta(r, Some(pmk), &mut Hierro(t)); hasta(t, e, 5000, "conectada", |_, e| e.estado == Estado::Conectada); dhcp(t, e); males();
    LA.with_borrow(|c| println!("tramas oidas {}, velocidades fijas {:?}, ordenes {:x?}", c.oidas, c.lentas, c.dadas));
    println!("iwm: bien");
}
fn dhcp_solo(t: &mut Serie7, e: &mut Estacion) {
    let mut p = vec![0x55u8; 1514]; p[..6].copy_from_slice(&[2, 0xaa, 0, 0, 0, 1]); p[6..12].copy_from_slice(&t.mem.mac);
    while !t.cabe() { vuelta(t, e); } let n = 60 + (ahora() as usize * 37) % 600; let s = e.envia(&p[..n]).to_vec(); assert!(t.manda_trama(&s, 108)); if n % 3 == 0 { vuelta(t, e); }
}
