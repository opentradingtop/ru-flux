//! Los puertos serie como los ven los programas de Linux (Polen): `/dev/ttyACM0`, `/dev/ttyUSB0`... y `/dev/zunzun-serie`, que da la
//! lista de puertos y avisa de los cambios (de ahí saca `libudev` lo que le preguntan). Las esperas las hace `kernel/polen/ipc.c`.
use super::serie::{busca, cambios, puertos, Vigia, Vista};
use crate::aparatos::Caja;
use crate::c::{self, E_AGAIN, E_BUSY, E_FAULT, E_INVAL, E_IO, E_NOENT, E_NOTTY};
use crate::cerrojo::Turno;
use core::ffi::{c_char, c_void, CStr};
use core::sync::atomic::Ordering::*;
use ru_usb::termios::{Termios, CORTO, LARGO};

struct Puerta { v: Vista, modo: Turno<Termios>, mio: core::sync::atomic::AtomicBool }
enum Abierto { Puerto(Puerta), Vigia(Turno<Vigia>) }

/// `n` bytes de un programa de Linux, o hacia él. `false`: esa memoria no es suya.
fn trae(a: &mut [u8], de: u64) -> bool {
    // SEGURIDAD: `a` es nuestro; `cin` comprueba que lo otro es del programa.
    unsafe { c::cin(a.as_mut_ptr().cast(), de, a.len() as u64) == 0 }
}
fn lleva(a: u64, de: &[u8]) -> i64 {
    // SEGURIDAD: como arriba.
    if unsafe { c::cout(a, de.as_ptr().cast(), de.len() as u64) } == 0 { de.len() as i64 } else { E_FAULT }
}
/// SEGURIDAD: `o` viene de `tty_abre` y no se ha soltado.
unsafe fn el<'a>(o: *mut c_void) -> &'a Abierto { unsafe { &*o.cast::<Abierto>() } }

/// Sube cada vez que cambia la lista; nunca es 0.
#[unsafe(no_mangle)]
extern "C" fn tty_cambios() -> u32 { cambios() as u32 | 1 << 31 }
/// Los nombres de los puertos que hay, en `o` (sitio para `n`).
#[unsafe(no_mangle)]
extern "C" fn tty_nombres(o: *mut [u8; 16], n: i32) -> i32 {
    let mut k = 0;
    puertos(|p| if k < n {
        let mut b = [0; 16];
        let t = p.nombre.texto().as_bytes();
        b[..t.len().min(15)].copy_from_slice(&t[..t.len().min(15)]);
        // SEGURIDAD: quien llama da sitio para `n`.
        unsafe { o.add(k as usize).write(b) };
        k += 1;
    });
    k
}
/// Abre el puerto `nombre`, o la lista de puertos si es nulo. Lo abierto queda en `o`.
#[unsafe(no_mangle)]
extern "C" fn tty_abre(nombre: *const c_char, o: *mut *mut c_void) -> i64 {
    let a = if nombre.is_null() {
        Abierto::Vigia(Turno::nuevo(Vigia::nuevo()))
    } else {
        // SEGURIDAD: es el nombre del nodo, que acaba en cero.
        let Some(p) = unsafe { CStr::from_ptr(nombre) }.to_str().ok().and_then(busca) else { return E_NOENT };
        if p.exclusivo.load(Relaxed) {
            return E_BUSY;
        }
        let Ok(v) = Vista::abre(p) else { return E_IO };
        let modo = Turno::nuevo(Termios::crudo(&v.p.ajustes().linea));
        Abierto::Puerto(Puerta { v, modo, mio: false.into() })
    };
    // SEGURIDAD: quien llama da sitio para un puntero.
    unsafe { o.write((Caja::nueva(a).para_siempre() as *const Abierto).cast_mut().cast()) };
    0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tty_suelta(o: *mut c_void) {
    // SEGURIDAD: es la última llamada con este puntero, que salió de `tty_abre`.
    let a = unsafe { Caja::<Abierto>::de_crudo(o.cast()) };
    if let Abierto::Puerto(p) = &*a && p.mio.load(Relaxed) {
        p.v.p.exclusivo.store(false, Relaxed);
    }
}
/// Lo que se puede hacer sin esperar, como en `poll`: 1 leer, 4 escribir, 24 se ha ido.
#[unsafe(no_mangle)]
unsafe extern "C" fn tty_mira(o: *mut c_void) -> u32 {
    // SEGURIDAD: ver `el`.
    match unsafe { el(o) } {
        Abierto::Vigia(v) => if v.coge().hay() { 0x41 } else { 0 },
        Abierto::Puerto(p) => (if p.v.hay() > 0 { 0x41 } else { 0 }) | if p.v.p.ap.ido() { 0x15D } else { 0x104 },
    }
}
/// Da `E_AGAIN` si todavía no hay nada.
#[unsafe(no_mangle)]
unsafe extern "C" fn tty_lee(o: *mut c_void, a: u64, n: u64) -> i64 {
    // SEGURIDAD: ver `el`.
    match unsafe { el(o) } {
        Abierto::Vigia(v) => match v.coge().lee() {
            Some(r) if r.texto().len() as u64 > n => E_INVAL,
            Some(r) => lleva(a, r.texto().as_bytes()),
            None => E_AGAIN,
        },
        Abierto::Puerto(p) => {
            let mut b = [0u8; 4096];
            match p.v.lee(&mut b[..n.min(4096) as usize]) {
                0 if n > 0 && !p.v.p.ap.ido() => E_AGAIN,
                k => lleva(a, &b[..k]),
            }
        }
    }
}
/// Cuántos milisegundos espera una lectura sin nada que leer; -1, lo que haga falta.
#[unsafe(no_mangle)]
unsafe extern "C" fn tty_espera(o: *mut c_void) -> i64 {
    // SEGURIDAD: ver `el`.
    match unsafe { el(o) } {
        Abierto::Puerto(p) => p.modo.coge().espera().map_or(-1, |ms| ms as i64),
        Abierto::Vigia(_) => -1,
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tty_escribe(o: *mut c_void, a: u64, n: u64) -> i64 {
    // SEGURIDAD: ver `el`.
    let Abierto::Puerto(p) = (unsafe { el(o) }) else { return E_INVAL };
    let mut b = [0u8; 4096];
    let b = &mut b[..n.min(4096) as usize];
    if !trae(b, a) {
        return E_FAULT;
    }
    p.v.p.escribe(b).map_or(E_IO, |k| k as i64)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tty_ordena(o: *mut c_void, que: u32, a: u64) -> i64 {
    // SEGURIDAD: ver `el`.
    let Abierto::Puerto(p) = (unsafe { el(o) }) else { return E_NOTTY };
    let bien = |r: i64| if r < 0 { r } else { 0 };
    let entero = || { let mut b = [0; 4]; trae(&mut b, a).then_some(u32::from_le_bytes(b)) };
    let s = &p.v.p;
    let hecho = |r: ru_usb::Resultado<()>| match r { Ok(()) => 0, Err(ru_usb::Fallo::Malo) => E_INVAL, Err(_) => E_IO };
    match que {
        0x5401 => bien(lleva(a, &p.modo.coge().bytes()[..CORTO])),
        0x802C_542A => bien(lleva(a, p.modo.coge().bytes())),
        0x5402..=0x5404 | 0x402C_542B..=0x402C_542D => {
            let mut b = [0; LARGO];
            let n = if que < 0x1_0000 { CORTO } else { LARGO };
            if !trae(&mut b[..n], a) {
                return E_FAULT;
            }
            let mut m = p.modo.coge();
            let antes = *m;
            m.cambia(&b[..n]);
            let r = match m.linea() {
                Some(l) => hecho(s.ajusta(l)),
                None => hecho(s.senales(false, false)), // B0: colgar
            };
            if r < 0 {
                *m = antes;
            }
            if matches!(que & 0xFF, 0x04 | 0x2D) {
                p.v.tira();
            }
            r
        }
        0x540B => { if a != 1 { p.v.tira() } 0 } // tcflush. Lo que se escribe no espera en ningún sitio
        0x5409 | 0x5425 | 0x540A | 0x540E | 0x5427 | 0x5428 => 0, // tcdrain, tcflow, corte: escribir ya espera a que salga
        0x540C => { p.mio.store(true, Relaxed); s.exclusivo.store(true, Relaxed); 0 }
        0x540D => { p.mio.store(false, Relaxed); s.exclusivo.store(false, Relaxed); 0 }
        0x5415 => {
            let j = s.ajustes();
            // las del otro lado no se miran: mientras esté enchufado, listo (CTS, CD y DSR)
            bien(lleva(a, &(0x160u32 | if j.dtr { 2 } else { 0 } | if j.rts { 4 } else { 0 }).to_le_bytes()))
        }
        0x5416..=0x5418 => {
            let Some(v) = entero() else { return E_FAULT };
            let (j, dtr, rts) = (s.ajustes(), v & 2 != 0, v & 4 != 0);
            hecho(match que { 0x5416 => s.senales(j.dtr || dtr, j.rts || rts), 0x5417 => s.senales(j.dtr && !dtr, j.rts && !rts), _ => s.senales(dtr, rts) })
        }
        0x541B => bien(lleva(a, &(p.v.hay() as u32).to_le_bytes())),
        0x5411 => bien(lleva(a, &0u32.to_le_bytes())),
        0x5413 => bien(lleva(a, &[0; 8])), // el tamaño de la ventana: con esto la biblioteca de C sabe que es un terminal
        _ => E_NOTTY,
    }
}
