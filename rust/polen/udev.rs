//! `libudev.so.1` para los programas de Linux que corren en Polen: la biblioteca a la que Firefox pregunta qué puertos serie hay.
//! Hecha desde cero: solo se parece a la de Linux en los nombres de las funciones y en lo que significan. Saca todo de
//! `/dev/zunzun-serie` (ver `rust/nucleo/usb/tty.rs`), que da un renglón por puerto y después avisa de los cambios:
//! `+ttyACM0 1546 01a7 cdc_acm u-blox 7 - GPS/GNSS Receiver`. De las demás clases de aparatos dice que no hay ninguno.
#![no_std]
mod base;
use base::{guarda, llama, otra, suelta, Caja};
use core::ffi::{c_char, c_int, c_void, CStr};
use core::ptr::{null, null_mut};

const RAIZ: &str = "/sys/class/tty/";
/// Un puerto, con los textos listos para darlos: cada uno acaba en cero.
struct Puerto { esta: bool, sys: [u8; 40], dev: [u8; 24], vid: [u8; 8], pid: [u8; 8], chip: [u8; 16], producto: [u8; 96] }
type Aparato = Caja<Puerto>;
fn texto<const N: usize>(a: &[u8], b: &[u8]) -> [u8; N] {
    let mut o = [0; N];
    for (o, c) in o[..N - 1].iter_mut().zip(a.iter().chain(b)) {
        *o = *c;
    }
    o
}
impl Puerto {
    fn de(renglon: &[u8]) -> Option<Puerto> {
        let (signo, r) = renglon.split_first()?;
        let mut c = r.trim_ascii_end().splitn(5, |c| *c == b' ');
        let nombre = c.next()?;
        (!nombre.is_empty() && matches!(signo, b'+' | b'-')).then_some(())?;
        Some(Puerto { esta: *signo == b'+', sys: texto(RAIZ.as_bytes(), nombre), dev: texto(b"/dev/", nombre), vid: texto(c.next()?, b""), pid: texto(c.next()?, b""), chip: texto(c.next()?, b""), producto: texto(c.next().unwrap_or(b""), b"") })
    }
}
/// `/dev/zunzun-serie` abierto.
struct Lista(c_int);
impl Lista {
    fn abre() -> Option<Lista> {
        // SEGURIDAD: la ruta acaba en cero. Solo leer, sin esperar, y que no lo hereden otros programas.
        let d = unsafe { llama(2, [c"/dev/zunzun-serie".as_ptr() as i64, 0o2004000, 0, 0, 0, 0]) };
        (d >= 0).then_some(Lista(d as c_int))
    }
    /// El renglón siguiente; `None`, no hay más por ahora.
    fn lee<'a>(&self, b: &'a mut [u8; 256]) -> Option<&'a [u8]> {
        // SEGURIDAD: como mucho escribe lo que mide `b`.
        let n = unsafe { llama(0, [self.0 as i64, b.as_mut_ptr() as i64, b.len() as i64, 0, 0, 0]) };
        (n > 0).then(|| &b[..n as usize])
    }
    /// Pasa por los puertos que hay ahora.
    fn ahora(&self, mut f: impl FnMut(Puerto)) {
        let mut b = [0; 256];
        while let Some(r) = self.lee(&mut b).filter(|r| r[0] != b'.') {
            if let Some(p) = Puerto::de(r) {
                f(p);
            }
        }
    }
}
impl Drop for Lista {
    // SEGURIDAD: el descriptor es nuestro.
    fn drop(&mut self) { unsafe { llama(3, [self.0 as i64, 0, 0, 0, 0, 0]) }; }
}
/// SEGURIDAD: `t` es nulo o un texto de C.
unsafe fn es(t: *const c_char, v: &CStr) -> bool { !t.is_null() && unsafe { CStr::from_ptr(t) } == v }

// SEGURIDAD de todo lo que sigue: son las funciones de `libudev`, y como en ella, quien llama da punteros que salieron de aquí y no ha
// soltado, o nulos. Cada objeto lo usa un solo hilo a la vez.
static UDEV: u64 = 0x5544_4556;
#[unsafe(no_mangle)]
extern "C" fn udev_new() -> *const c_void { (&raw const UDEV).cast() }
#[unsafe(no_mangle)]
extern "C" fn udev_ref(u: *const c_void) -> *const c_void { u }
#[unsafe(no_mangle)]
extern "C" fn udev_unref(_: *const c_void) -> *const c_void { null() }

// ---------- la lista ----------
struct Entrada { sig: *const Entrada, sys: [u8; 40] }
struct Busqueda { tty: bool, filtra: bool, n: usize, e: [Entrada; 16] }
#[unsafe(no_mangle)]
extern "C" fn udev_enumerate_new(_: *const c_void) -> *mut Caja<Busqueda> {
    guarda(Busqueda { tty: false, filtra: false, n: 0, e: [const { Entrada { sig: null(), sys: [0; 40] } }; 16] })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_enumerate_ref(b: *mut Caja<Busqueda>) -> *mut Caja<Busqueda> { unsafe { otra(b) } }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_enumerate_unref(b: *mut Caja<Busqueda>) -> *mut Caja<Busqueda> { unsafe { suelta(b) }; null_mut() }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_enumerate_add_match_subsystem(b: *mut Caja<Busqueda>, s: *const c_char) -> c_int {
    let Some(b) = (unsafe { b.as_mut() }) else { return -22 };
    b.t.filtra = true;
    b.t.tty |= unsafe { es(s, c"tty") };
    0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_enumerate_scan_devices(b: *mut Caja<Busqueda>) -> c_int {
    let Some(b) = (unsafe { b.as_mut() }) else { return -22 };
    let b = &mut b.t;
    b.n = 0;
    if b.tty || !b.filtra {
        let Some(l) = Lista::abre() else { return 0 };
        l.ahora(|p| if b.n < 16 { b.e[b.n].sys = p.sys; b.n += 1 });
        for i in 0..b.n {
            b.e[i].sig = if i + 1 < b.n { &raw const b.e[i + 1] } else { null() };
        }
    }
    0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_enumerate_get_list_entry(b: *mut Caja<Busqueda>) -> *const Entrada {
    unsafe { b.as_ref() }.filter(|b| b.t.n > 0).map_or(null(), |b| &raw const b.t.e[0])
}
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_list_entry_get_next(e: *const Entrada) -> *const Entrada { unsafe { e.as_ref() }.map_or(null(), |e| e.sig) }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_list_entry_get_name(e: *const Entrada) -> *const c_char { unsafe { e.as_ref() }.map_or(null(), |e| e.sys.as_ptr().cast()) }
#[unsafe(no_mangle)]
extern "C" fn udev_list_entry_get_value(_: *const Entrada) -> *const c_char { null() }

// ---------- un aparato ----------
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_new_from_syspath(_: *const c_void, s: *const c_char) -> *mut Aparato {
    if s.is_null() {
        return null_mut();
    }
    let s = unsafe { CStr::from_ptr(s) };
    let mut p: *mut Aparato = null_mut();
    if let Some(l) = Lista::abre() {
        l.ahora(|q| if p.is_null() && CStr::from_bytes_until_nul(&q.sys).is_ok_and(|t| t == s) { p = guarda(q) });
    }
    p
}
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_ref(d: *mut Aparato) -> *mut Aparato { unsafe { otra(d) } }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_unref(d: *mut Aparato) -> *mut Aparato { unsafe { suelta(d) }; null_mut() }
/// El puerto y el aparato USB que lo lleva son aquí el mismo objeto, que es del que se preguntan las dos cosas.
#[unsafe(no_mangle)]
extern "C" fn udev_device_get_parent(d: *mut Aparato) -> *mut Aparato { d }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_get_parent_with_subsystem_devtype(d: *mut Aparato, s: *const c_char, _: *const c_char) -> *mut Aparato {
    if unsafe { es(s, c"usb") } { d } else { null_mut() }
}
/// SEGURIDAD: como las demás.
unsafe fn dato(d: *mut Aparato, f: impl FnOnce(&Puerto) -> Option<&[u8]>) -> *const c_char {
    unsafe { d.as_ref() }.and_then(|d| f(&d.t)).filter(|t| t[0] != 0).map_or(null(), |t| t.as_ptr().cast())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_get_devnode(d: *mut Aparato) -> *const c_char { unsafe { dato(d, |p| Some(&p.dev)) } }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_get_syspath(d: *mut Aparato) -> *const c_char { unsafe { dato(d, |p| Some(&p.sys)) } }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_get_sysname(d: *mut Aparato) -> *const c_char { unsafe { dato(d, |p| Some(&p.sys[RAIZ.len()..])) } }
#[unsafe(no_mangle)]
extern "C" fn udev_device_get_subsystem(_: *mut Aparato) -> *const c_char { c"tty".as_ptr() }
#[unsafe(no_mangle)]
extern "C" fn udev_device_get_devtype(_: *mut Aparato) -> *const c_char { null() }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_get_driver(d: *mut Aparato) -> *const c_char { unsafe { dato(d, |p| Some(&p.chip)) } }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_get_action(d: *mut Aparato) -> *const c_char { unsafe { dato(d, |p| Some(if p.esta { b"add\0" } else { b"remove\0" })) } }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_get_property_value(d: *mut Aparato, k: *const c_char) -> *const c_char {
    if k.is_null() {
        return null();
    }
    let k = unsafe { CStr::from_ptr(k) }.to_bytes();
    unsafe {
        dato(d, |p| Some(match k {
            b"ID_VENDOR_ID" => &p.vid,
            b"ID_MODEL_ID" => &p.pid,
            b"ID_MODEL" | b"ID_MODEL_FROM_DATABASE" | b"ID_SERIAL" => &p.producto,
            b"ID_USB_DRIVER" => &p.chip,
            b"ID_BUS" => b"usb\0",
            b"SUBSYSTEM" => b"tty\0",
            b"DEVNAME" => &p.dev,
            _ => return None,
        }))
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_device_get_sysattr_value(d: *mut Aparato, k: *const c_char) -> *const c_char {
    if k.is_null() {
        return null();
    }
    let k = unsafe { CStr::from_ptr(k) }.to_bytes();
    unsafe { dato(d, |p| Some(match k { b"idVendor" => &p.vid, b"idProduct" => &p.pid, b"product" => &p.producto, _ => return None })) }
}

// ---------- avisos ----------
struct Vigia { l: Lista, tty: bool, filtra: bool }
#[unsafe(no_mangle)]
extern "C" fn udev_monitor_new_from_netlink(_: *const c_void, _: *const c_char) -> *mut Caja<Vigia> {
    let Some(l) = Lista::abre() else { return null_mut() };
    l.ahora(|_| {}); // los que ya estaban no son noticia
    guarda(Vigia { l, tty: false, filtra: false })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_monitor_ref(v: *mut Caja<Vigia>) -> *mut Caja<Vigia> { unsafe { otra(v) } }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_monitor_unref(v: *mut Caja<Vigia>) -> *mut Caja<Vigia> { unsafe { suelta(v) }; null_mut() }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_monitor_filter_add_match_subsystem_devtype(v: *mut Caja<Vigia>, s: *const c_char, _: *const c_char) -> c_int {
    let Some(v) = (unsafe { v.as_mut() }) else { return -22 };
    v.t.filtra = true;
    v.t.tty |= unsafe { es(s, c"tty") };
    0
}
#[unsafe(no_mangle)]
extern "C" fn udev_monitor_enable_receiving(_: *mut Caja<Vigia>) -> c_int { 0 }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_monitor_get_fd(v: *mut Caja<Vigia>) -> c_int { unsafe { v.as_ref() }.map_or(-22, |v| v.t.l.0) }
#[unsafe(no_mangle)]
unsafe extern "C" fn udev_monitor_receive_device(v: *mut Caja<Vigia>) -> *mut Aparato {
    let Some(v) = (unsafe { v.as_ref() }) else { return null_mut() };
    let mut b = [0; 256];
    v.t.l.lee(&mut b).and_then(Puerto::de).filter(|_| v.t.tty || !v.t.filtra).map_or(null_mut(), guarda)
}
