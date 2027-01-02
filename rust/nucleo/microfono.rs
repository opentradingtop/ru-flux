//! El micrófono. La tarjeta la lleva todavía `kernel/snd.c`; aquí se reparte lo que entra: lo pueden escuchar varios programas a la vez,
//! cada uno a su paso, y solo está encendido mientras lo escucha alguien. Las cuentas están en `rust/sonido`.
use crate::aparatos::{a_usuario, Dma};
use crate::c::{self, E_AGAIN, E_BUSY, E_FAULT, E_INVAL, E_IO, E_NOSYS};
use crate::cerrojo::Turno;
use crate::registro;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use ru_sonido::{Fase, Oyente};

/// Algo más de un segundo: 48 kHz, 16 bits y dos lados.
const CABE: usize = 1 << 18;
/// Uno que escucha: un programa (su número) o un archivo de Polen (0). `o`: todavía no ha empezado.
struct Oye { de: i32, num: u32, o: Option<Oyente> }
struct Mic { anillo: Option<Dma>, escrito: u64, fase: Fase, quien: [Option<Oye>; 8], ultimo: u32 }
static MIC: Turno<Mic> = Turno::nuevo(Mic { anillo: None, escrito: 0, fase: Fase::nueva(), quien: [const { None }; 8], ultimo: 0 });
/// Cuántos están escuchando ahora mismo.
static CUANTOS: AtomicU32 = AtomicU32::new(0);
/// Callado con su tecla (en los ThinkPad, Fn+F4): los programas siguen escuchando, pero solo oyen silencio.
static MUDO: AtomicBool = AtomicBool::new(false);

impl Mic {
    fn uno(&mut self, num: u32) -> Option<&mut Oye> { self.quien.iter_mut().flatten().find(|q| q.num == num) }
    fn de(&self, pid: i32) -> Option<u32> { self.quien.iter().flatten().find(|q| q.de == pid).map(|q| q.num) }
    fn abre(&mut self, de: i32) -> Result<u32, i64> {
        let i = self.quien.iter().position(|q| q.is_none()).ok_or(E_BUSY)?;
        self.ultimo = self.ultimo % (i32::MAX as u32) + 1;
        self.quien[i] = Some(Oye { de, num: self.ultimo, o: None });
        Ok(self.ultimo)
    }
    /// Que escuche desde ahora, enciéndase el micrófono o no haga falta.
    fn anda(&mut self, num: u32) -> i64 {
        if self.anillo.is_none() {
            self.anillo = Dma::si_hay(CABE);
        }
        let escrito = self.escrito;
        let Some(q) = self.uno(num).filter(|q| q.o.is_none_or(|o| !o.escucha())) else { return if self.uno(num).is_some() { 0 } else { E_INVAL } };
        q.o = Some(Oyente::nuevo(escrito));
        let r = if self.anillo.is_some() { self.revisa() } else { E_IO };
        if r < 0 && let Some(q) = self.uno(num) {
            q.o = None;
            self.revisa();
        }
        r
    }
    fn para(&mut self, num: u32) {
        let escrito = self.escrito;
        if let Some(o) = self.uno(num).and_then(|q| q.o.as_mut()) {
            o.para(escrito);
        }
        self.revisa();
    }
    fn cierra(&mut self, num: u32) {
        if let Some(q) = self.quien.iter_mut().find(|q| q.as_ref().is_some_and(|q| q.num == num)) {
            *q = None;
        }
        self.revisa();
    }
    /// Enciende o apaga el micrófono según haya alguien o no.
    fn revisa(&mut self) -> i64 {
        let n = self.quien.iter().flatten().filter(|q| q.o.is_some_and(|o| o.escucha())).count() as u32;
        // SEGURIDAD: sin punteros.
        let r = unsafe { c::rec_hw((n != 0) as i32) } as i64;
        let antes = CUANTOS.swap(if r < 0 { 0 } else { n }, AcqRel);
        if r >= 0 && (antes == 0) != (n == 0) {
            registro!("microfono: {}", if n != 0 { "encendido" } else { "apagado" });
        }
        r
    }
    fn hay(&mut self, num: u32) -> u64 {
        let escrito = self.escrito;
        self.uno(num).and_then(|q| q.o.as_mut()).map_or(0, |o| o.hay(escrito, CABE as u64))
    }
    /// Da hasta `n` bytes, siempre cuadros enteros, en uno o dos trozos.
    fn lee(&mut self, num: u32, n: u64, mut da: impl FnMut(usize, &[u8]) -> bool) -> i64 {
        let escrito = self.escrito;
        let Some(o) = self.uno(num).and_then(|q| q.o.as_mut()) else { return 0 };
        let t = o.lee(n & !3, escrito, CABE as u64);
        let Some(a) = &mut self.anillo else { return 0 };
        let b = a.bytes(CABE);
        let k = t[0].len();
        if da(0, &b[t[0].clone()]) && (t[1].is_empty() || da(k, &b[t[1].clone()])) { (k + t[1].len()) as i64 } else { E_FAULT }
    }
}

/// Un trozo recién llegado de la tarjeta, de su hilo.
#[unsafe(no_mangle)]
unsafe extern "C" fn rec_llega(d: *mut i16, n: u32) {
    // SEGURIDAD: son `n` bytes de muestras de la tarjeta, que ya ha terminado con ellas; nadie más las toca hasta la vuelta siguiente.
    let b = unsafe { core::slice::from_raw_parts_mut(d, n as usize / 2) };
    let mut m = MIC.coge();
    let m = &mut *m;
    let Some(a) = &mut m.anillo else { return };
    let antes = m.fase.vuelta();
    m.fase.arregla(b);
    if MUDO.load(Relaxed) {
        b.fill(0);
    }
    if m.fase.vuelta() != antes {
        registro!("microfono: los dos lados {}", if antes { "van iguales" } else { "van al reves; se arregla" });
    }
    let [x, y] = ru_sonido::trozos(m.escrito, b.len() * 2, CABE);
    let (p, q) = b.split_at(x.len() / 2);
    a.mete(x.start, en_bytes(p));
    a.mete(y.start, en_bytes(&q[..y.len() / 2]));
    m.escrito += b.len() as u64 * 2;
}
fn en_bytes(b: &[i16]) -> &[u8] {
    // SEGURIDAD: una muestra son dos bytes seguidos, y cualquier byte vale.
    unsafe { core::slice::from_raw_parts(b.as_ptr().cast(), size_of_val(b)) }
}

// ------------------------------------------------------------------------------------------------ para los programas de Ru Flux
#[unsafe(no_mangle)]
extern "C" fn rec_start() -> i32 {
    let pid = crate::procesos::pid_actual();
    let mut m = MIC.coge();
    let num = match m.de(pid).map_or_else(|| m.abre(pid), Ok) { Ok(n) => n, Err(e) => return e as i32 };
    let r = m.anda(num);
    if r < 0 {
        m.cierra(num);
    }
    r as i32
}
/// Lo que quedaba por leer se puede leer todavía.
#[unsafe(no_mangle)]
extern "C" fn rec_stop() {
    let mut m = MIC.coge();
    if let Some(n) = m.de(crate::procesos::pid_actual()) {
        m.para(n);
    }
}
/// `b` es del programa y ya está comprobado.
#[unsafe(no_mangle)]
extern "C" fn rec_read(b: *mut u8, n: u64) -> i64 {
    let mut m = MIC.coge();
    let Some(num) = m.de(crate::procesos::pid_actual()) else { return 0 };
    let r = m.lee(num, n, |i, t| a_usuario(b.wrapping_add(i), t));
    if r == 0 && m.uno(num).is_some_and(|q| q.o.is_none_or(|o| !o.escucha())) {
        m.cierra(num); // terminó, y ya se lo ha llevado todo
    }
    r
}
#[unsafe(no_mangle)]
extern "C" fn rec_oyentes() -> i32 { CUANTOS.load(Acquire) as i32 }
/// Lo calla o lo devuelve; 1 si queda callado.
#[unsafe(no_mangle)]
extern "C" fn rec_mudo() -> i32 {
    let m = !MUDO.fetch_xor(true, AcqRel);
    registro!("microfono: {}", if m { "callado con su tecla" } else { "otra vez con sonido" });
    m as i32
}
/// Un programa ha terminado.
pub fn termina(pid: i32) {
    let mut m = MIC.coge();
    if let Some(n) = m.de(pid) {
        m.cierra(n);
    }
}

// ------------------------------------------------------------------------------------------------ para los de Linux (kernel/polen/ipc.c)
#[unsafe(no_mangle)]
extern "C" fn mic_abre() -> i64 {
    // SEGURIDAD: sin punteros.
    if unsafe { c::rec_hay() } == 0 { return E_NOSYS }
    MIC.coge().abre(0).map_or_else(|e| e, |n| n as i64)
}
#[unsafe(no_mangle)]
extern "C" fn mic_cierra(num: u32) { MIC.coge().cierra(num) }
/// 1 empezar a escuchar, 0 parar.
#[unsafe(no_mangle)]
extern "C" fn mic_anda(num: u32, si: i32) -> i64 {
    let mut m = MIC.coge();
    if si != 0 { m.anda(num) } else { m.para(num); 0 }
}
#[unsafe(no_mangle)]
extern "C" fn mic_hay(num: u32) -> u64 { MIC.coge().hay(num) }
/// Da `E_AGAIN` si todavía no hay nada.
#[unsafe(no_mangle)]
extern "C" fn mic_lee(num: u32, a: u64, n: u64) -> i64 {
    // SEGURIDAD: `cout` comprueba que esa memoria es del programa.
    match MIC.coge().lee(num, n, |i, t| unsafe { c::cout(a + i as u64, t.as_ptr().cast(), t.len() as u64) == 0 }) {
        0 if n >= 4 => E_AGAIN,
        r => r,
    }
}
