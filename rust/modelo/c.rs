//! El motor de LUMEN para `user/apps/lumen.c`: archivos, hilos y memoria del sistema. Las formas de aquí son las de
//! `user/apps/lumen/local.h`.
#![no_std]
#![allow(unexpected_cfgs)]
extern crate alloc;
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_int, c_long, c_void, CStr};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use ru_modelo::cabe::{self, Equipo, Juicio, Pide};
use ru_modelo::charla::{Charla, Gusto, Mensaje, Paso, Quien};
use ru_modelo::cuadrilla::Cuadrilla;
use ru_modelo::fichas::Vocabulario;
use ru_modelo::gguf::{Cabecera, Lee};
use ru_modelo::red::{se_sabe, Medidas, Red};
use ru_modelo::Error;
#[cfg(not(prueba_mac))]
use ru_programa as _;

unsafe extern "C" {
    fn mo_archivo(p: *const c_char) -> c_int;
    fn mo_suelta(f: c_int);
    fn mo_lee(f: c_int, b: *mut c_void, n: c_long) -> c_long;
    fn mo_ve(f: c_int, o: c_long, w: c_int) -> c_long;
    /// Pide `n` bytes a cero para los pesos (nulo si no hay); con `n` a 0, los devuelve.
    fn mo_zona(n: u64) -> *mut u8;
    fn mo_duerme(ms: c_int);
    fn mo_nucleos() -> c_int;
    fn mo_ms() -> u64;
    fn z_thread(f: extern "C" fn(*mut c_void), a: *mut c_void, pila: c_int) -> c_int;
}
/// Se llama con: 0 cargando (`n` por ciento), 1 leyendo la pregunta (`n` por ciento), 2 un trozo de respuesta, 3 sigue en ello.
/// Si devuelve algo que no sea 0, se para.
type Di = extern "C" fn(ctx: *mut c_void, que: c_int, b: *const u8, n: c_long) -> c_int;

struct Archivo { f: c_int, n: u64 }
impl Archivo {
    /// SEGURIDAD: `ruta` termina en cero.
    unsafe fn abre(ruta: *const c_char) -> Option<Archivo> {
        let f = unsafe { mo_archivo(ruta) };
        if f < 0 {
            return None;
        }
        let n = unsafe { mo_ve(f, 0, 2) };
        Some(Archivo { f, n: n.max(0) as u64 })
    }
}
impl Lee for Archivo {
    fn lee(&mut self, desde: u64, b: &mut [u8]) -> bool {
        // SEGURIDAD: el archivo está abierto y se escribe dentro de `b`.
        unsafe {
            if mo_ve(self.f, desde as c_long, 0) != desde as c_long {
                return false;
            }
            let mut k = 0;
            while k < b.len() {
                let n = mo_lee(self.f, b.as_mut_ptr().add(k).cast(), (b.len() - k) as c_long);
                if n <= 0 {
                    return false;
                }
                k += n as usize;
            }
        }
        true
    }
    fn largo(&self) -> u64 { self.n }
}
impl Drop for Archivo {
    // SEGURIDAD: lo abrió `abre`.
    fn drop(&mut self) { unsafe { mo_suelta(self.f) } }
}

static CUADRILLA: Cuadrilla = Cuadrilla::nueva(|n| {
    // SEGURIDAD: solo deja el procesador un rato. Entre una respuesta y otra, cada vez miran con menos prisa.
    unsafe { mo_duerme(match n { 0..=300 => 0, 301..=2000 => 1, _ => 25 }) }
});
extern "C" fn ayudante(_: *mut c_void) { CUADRILLA.trabaja() }
/// Llama a los ayudantes la primera vez. Con más de dos núcleos se deja uno para el resto del sistema.
fn reune() {
    static HAY: AtomicU32 = AtomicU32::new(0);
    // SEGURIDAD: sin punteros.
    let n = unsafe { mo_nucleos() }.clamp(1, 64) as u32;
    let quiero = if n <= 2 { n } else { n - 1 };
    if HAY.load(Relaxed) == 0 {
        HAY.store(1, Relaxed);
        for _ in 1..quiero {
            // SEGURIDAD: `ayudante` no usa el argumento.
            unsafe { z_thread(ayudante, core::ptr::null_mut(), 256 << 10) };
        }
        for _ in 0..200 {
            if CUADRILLA.hilos() as u32 >= quiero {
                break;
            }
            unsafe { mo_duerme(1) };
        }
    }
}

struct Abierto { charla: Charla<'static>, fichas: u32 }
struct Uno(UnsafeCell<Option<Box<Abierto>>>);
// SEGURIDAD: solo lo usa el hilo de la ventana de LUMEN.
unsafe impl Sync for Uno {}
static UNO: Uno = Uno(UnsafeCell::new(None));
#[allow(clippy::mut_from_ref)]
fn uno() -> &'static mut Option<Box<Abierto>> {
    // SEGURIDAD: igual; ninguna función de aquí llama a otra con esto cogido.
    unsafe { &mut *UNO.0.get() }
}
fn codigo<T>(r: Result<T, Error>) -> c_int { r.err().map_or(0, |e| e as c_int) }

/// ¿Se sabe ejecutar esta clase de modelo?
/// SEGURIDAD de todas las que siguen: los textos terminan en cero y los demás punteros apuntan a lo que dicen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mo_sabe(clase: *const c_char) -> c_int { unsafe { CStr::from_ptr(clase) }.to_str().is_ok_and(se_sabe) as c_int }

/// Lee la cabecera de un modelo guardado: rellena `p` y el nombre de su clase. 0 si se puede usar; si no, qué pasa.
/// `parte`: el archivo aún se está descargando, así que es normal que falte el final.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mo_mira(ruta: *const c_char, p: *mut Pide, clase: *mut u8, cap: usize, parte: c_int) -> c_int {
    // SEGURIDAD: de quien llama.
    unsafe {
        *p = Pide::default();
        clase.write_bytes(0, cap);
        let Some(mut f) = Archivo::abre(ruta) else { return Error::Lectura as c_int };
        (*p).archivo = f.n;
        (*p).esta = 1;
        if parte != 0 {
            f.n = 1 << 50;
        }
        let c = match Cabecera::lee(&mut f, false) { Ok(c) => c, Err(e) => return e as c_int };
        let n = c.clase().len().min(cap - 1);
        clase.copy_from_nonoverlapping(c.clase().as_ptr(), n);
        (*p).parametros = c.parametros;
        let m = Medidas::de(&c);
        if let Ok(m) = &m {
            (*p).por_palabra = m.por_palabra;
            ((*p).por_ficha, (*p).de_paso, (*p).contexto) = (m.por_ficha() as u32, m.de_paso().min(u32::MAX as usize) as u32, m.contexto as u32);
        }
        codigo(m)
    }
}
/// Lo que se lee de un modelo para cada palabra, cuando aún no se tiene el archivo. 0: todo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mo_lee_de(clase: *const c_char, parametros: u64, archivo: u64) -> u64 { unsafe { CStr::from_ptr(clase) }.to_str().map_or(0, |c| cabe::se_lee(c, parametros, archivo)) }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mo_juzga(e: *const Equipo, p: *const Pide, o: *mut Juicio) { unsafe { *o = cabe::juzga(&*e, &*p) } }

/// Lo que lee y multiplica el equipo, en MB por segundo. Tarda unas décimas.
#[unsafe(no_mangle)]
pub extern "C" fn mo_ritmo() -> u32 {
    reune();
    let m = cabe::muestra(48);
    let (mut b, mut x) = (0, 0);
    cabe::mide(&CUADRILLA, &m);
    // SEGURIDAD: solo mira la hora.
    let t = unsafe { mo_ms() };
    let mut ms = 0;
    while ms < 250 {
        let (n, r) = cabe::mide(&CUADRILLA, &m);
        b += n;
        x ^= r;
        ms = unsafe { mo_ms() } - t;
    }
    core::hint::black_box(x);
    (b / 1000 / ms.max(1)) as u32
}

fn abre(ruta: *const c_char, fichas: u32, di: Di, ctx: *mut c_void) -> Result<(), Error> {
    // SEGURIDAD: de quien llama.
    let mut f = unsafe { Archivo::abre(ruta) }.ok_or(Error::Lectura)?;
    let mut c = Cabecera::lee(&mut f, true)?;
    let m = Medidas::de(&c)?;
    let n = c.pesos_n as usize;
    // SEGURIDAD: la zona anterior la soltó `mo_cierra`; esta la suelta quien falle a partir de aquí.
    let zona = unsafe { mo_zona(n as u64) };
    if zona.is_null() {
        return Err(Error::Memoria);
    }
    // SEGURIDAD: son `n` bytes a cero que no usa nadie más.
    let datos = unsafe { core::slice::from_raw_parts_mut(zona, n) };
    const TROZO: usize = 4 << 20;
    for k in (0..n).step_by(TROZO) {
        if di(ctx, 0, core::ptr::null(), (k as u64 * 100 / n as u64) as c_long) != 0 {
            return Err(Error::Parado);
        }
        if !f.lee(c.pesos + k as u64, &mut datos[k..(k + TROZO).min(n)]) {
            return Err(Error::Lectura);
        }
    }
    let v = Vocabulario::de(&mut c)?;
    reune();
    let fichas = fichas.clamp(256, 1 << 17).min(m.contexto as u32);
    let red = Red::nueva(&c, datos, fichas as usize, &CUADRILLA)?;
    let azar = unsafe { mo_ms() } ^ 0x9E37_79B9_7F4A_7C15;
    *uno() = Some(Box::new(Abierto { charla: Charla::nueva(&c, v, red, azar), fichas }));
    Ok(())
}
/// Deja abierto un modelo que recuerde `fichas`. 0, o qué ha pasado.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mo_abre(ruta: *const c_char, fichas: u32, di: Di, ctx: *mut c_void) -> c_int {
    mo_cierra();
    let r = abre(ruta, fichas, di, ctx);
    if r.is_err() {
        mo_cierra();
    }
    codigo(r)
}
#[unsafe(no_mangle)]
pub extern "C" fn mo_cierra() {
    *uno() = None;
    // SEGURIDAD: ya nadie usa los pesos.
    unsafe { mo_zona(0) };
}
/// 0 si no hay ninguno abierto. Si lo hay: 1, y 2 más si sabe pensar antes de contestar.
#[unsafe(no_mangle)]
pub extern "C" fn mo_abierto() -> c_int { uno().as_ref().map_or(0, |a| 1 + 2 * a.charla.sabe_pensar as c_int) }

/// Cuántas fichas tenía la conversación, cuántas ha habido que leer, cuántas ha dicho, y si se ha quedado sin sitio.
#[repr(C)]
pub struct Cuentas { pub de_pregunta: u32, pub releidas: u32, pub de_respuesta: u32, pub sin_sitio: u32 }
/// Contesta. `quien`: 0 el sistema, 1 el usuario, 2 el modelo. `calor`: en décimas. 0, o qué ha pasado.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mo_charla(quien: *const c_int, textos: *const *const c_char, n: c_int, piensa: c_int, max: c_int, calor: c_int, di: Di, ctx: *mut c_void, o: *mut Cuentas) -> c_int {
    let Some(a) = uno().as_mut() else { return Error::Memoria as c_int };
    // SEGURIDAD: de quien llama: `n` mensajes.
    let ms: Vec<Mensaje> = (0..n.max(0) as usize).map(|i| unsafe {
        let texto = CStr::from_ptr(*textos.add(i)).to_str().unwrap_or("");
        Mensaje { de: match *quien.add(i) { 0 => Quien::Sistema, 1 => Quien::Tu, _ => Quien::Ella }, texto }
    }).collect();
    let max = if max > 0 { max as usize } else { a.fichas as usize };
    let r = a.charla.contesta(&ms, piensa != 0, max, Gusto { calor: calor as f32 / 10.0, repite: 1.1 }, &mut |p| match p {
        Paso::Leyendo(k, n) => di(ctx, 1, core::ptr::null(), (k * 100 / n.max(1)) as c_long),
        Paso::Dice(b) => di(ctx, 2, b.as_ptr(), b.len() as c_long),
        Paso::Sigue => di(ctx, 3, core::ptr::null(), 0),
    } == 0);
    unsafe { *o = Cuentas { de_pregunta: r.de_pregunta as u32, releidas: r.releidas as u32, de_respuesta: r.de_respuesta as u32, sin_sitio: r.sin_sitio as u32 } };
    if r.parada { Error::Parado as c_int } else { 0 }
}
