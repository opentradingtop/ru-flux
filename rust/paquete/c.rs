//! Lo que usa «Actualizar Firefox» (`user/apps/renueva.c`) de esta pieza: archivos del sistema y un solo encargo a la vez.
//! Las formas de aquí son las de `user/apps/renueva/paquete.h`.
#![no_std]
#![allow(unexpected_cfgs)]
extern crate alloc;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_int, c_long, c_void, CStr};
use ru_paquete::indice::{self, Pieza, Plan};
use ru_paquete::rehace::{self, Encargo, Programa};
use ru_paquete::sumas::{Sha1, Sha256};
use ru_paquete::zpk::Paquete;
use ru_paquete::{apk, Error, Escribe, Lee, Res};
#[cfg(not(prueba_mac))]
use ru_programa as _;

unsafe extern "C" {
    /// `escribe`: 0 para leer; 1, crear el archivo.
    fn pa_archivo(ruta: *const c_char, escribe: c_int) -> c_int;
    fn pa_suelta(f: c_int);
    fn pa_lee(f: c_int, b: *mut c_void, n: c_long) -> c_long;
    fn pa_pone(f: c_int, b: *const c_void, n: c_long) -> c_long;
    /// Se coloca en `o` desde el principio (`w` 0) o desde el final (2); dice dónde ha quedado.
    fn pa_ve(f: c_int, o: c_long, w: c_int) -> c_long;
}
/// ¿Es buena esta firma de algo con esta suma (SHA-1, o SHA-256 si `de_sha256`)? 0, sí.
type Clave = extern "C" fn(nombre: *const c_char, de_sha256: c_int, firma: *const u8, fl: c_int, suma: *const u8) -> c_int;
/// Por dónde va: `a` de `b`. Si devuelve algo que no sea 0, se para.
type Di = extern "C" fn(ctx: *mut c_void, a: u64, b: u64) -> c_int;

struct Archivo { f: c_int, n: u64 }
impl Archivo {
    /// SEGURIDAD: `ruta` termina en cero.
    unsafe fn abre(ruta: *const c_char, escribe: bool) -> Res<Archivo> {
        let f = unsafe { pa_archivo(ruta, escribe as c_int) };
        if f < 0 {
            return Err(if escribe { Error::Escritura } else { Error::Lectura });
        }
        let n = if escribe { 0 } else { unsafe { pa_ve(f, 0, 2) } };
        Ok(Archivo { f, n: n.max(0) as u64 })
    }
    fn todo(mut self) -> Res<Vec<u8>> {
        if self.n > 1 << 30 {
            return Err(Error::Formato);
        }
        let mut b = vec![0; self.n as usize];
        if self.lee(0, &mut b) { Ok(b) } else { Err(Error::Lectura) }
    }
}
impl Lee for Archivo {
    fn lee(&mut self, desde: u64, b: &mut [u8]) -> bool {
        // SEGURIDAD: el archivo está abierto y se escribe dentro de `b`.
        unsafe {
            if pa_ve(self.f, desde as c_long, 0) != desde as c_long {
                return false;
            }
            let mut k = 0;
            while k < b.len() {
                let n = pa_lee(self.f, b.as_mut_ptr().add(k).cast(), (b.len() - k) as c_long);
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
impl Escribe for Archivo {
    // SEGURIDAD de las dos: el archivo está abierto y se lee dentro de `b`.
    fn pon(&mut self, b: &[u8]) -> bool { b.is_empty() || unsafe { pa_pone(self.f, b.as_ptr().cast(), b.len() as c_long) } == b.len() as c_long }
    fn en(&mut self, desde: u64, b: &[u8]) -> bool {
        (unsafe { pa_ve(self.f, desde as c_long, 0) }) == desde as c_long && self.pon(b) && unsafe { pa_ve(self.f, 0, 2) } >= 0
    }
}
impl Drop for Archivo {
    // SEGURIDAD: lo abrió `abre`.
    fn drop(&mut self) { unsafe { pa_suelta(self.f) } }
}

struct Todo {
    pr: &'static Programa,
    /// Lo que no se descarga aunque otros lo pidan.
    sin: Vec<String>,
    /// Archivos que no salen de Alpine: dónde van y lo que son.
    sueltos: Vec<(String, Vec<u8>)>,
    viejo: Paquete<Archivo>, 
    puestos: Vec<(String, String)>,
    version: String,
    piezas: Vec<Pieza<'static>>,
    plan: Plan,
}
struct Uno(UnsafeCell<Option<Box<Todo>>>);
// SEGURIDAD: solo lo usa el hilo de la ventana.
unsafe impl Sync for Uno {}
static UNO: Uno = Uno(UnsafeCell::new(None));
#[allow(clippy::mut_from_ref)]
fn uno() -> &'static mut Option<Box<Todo>> {
    // SEGURIDAD: igual; ninguna función de aquí llama a otra con esto cogido.
    unsafe { &mut *UNO.0.get() }
}
fn codigo(r: Res<()>) -> c_int { r.err().map_or(0, |e| e as c_int) }
/// SEGURIDAD: en `o` caben `cap` bytes, y al menos uno.
unsafe fn escribe(t: &str, o: *mut c_char, cap: usize) {
    let n = t.len().min(cap - 1);
    unsafe {
        o.cast::<u8>().copy_from_nonoverlapping(t.as_ptr(), n);
        *o.add(n) = 0;
    }
}
fn abre(ruta: *const c_char) -> Res<Todo> {
    // SEGURIDAD: de quien llama.
    let mut viejo = Paquete::abre(unsafe { Archivo::abre(ruta, false) }?)?;
    let t = String::from_utf8(viejo.entero(rehace::LISTA)?).map_err(|_| Error::Formato)?;
    let (version, l) = rehace::lista(&t);
    let puestos = l.into_iter().map(|[n, v, _, _]| (n, v)).collect();
    let (pr, sin) = (rehace::programa(&mut viejo)?, rehace::sin(&mut viejo)?);
    Ok(Todo { pr, sin, sueltos: Vec::new(), viejo, puestos, version, piezas: Vec::new(), plan: Plan::default() })
}

/// La versión del programa que lleva un paquete. 0, o qué ha pasado.
/// SEGURIDAD de todas las que siguen: los textos terminan en cero y los demás punteros apuntan a lo que dicen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pa_version(ruta: *const c_char, o: *mut c_char, cap: usize) -> c_int {
    codigo(abre(ruta).map(|t| unsafe { escribe(&t.version, o, cap) }))
}
/// Empieza: el paquete que hay puesto.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pa_abre(ruta: *const c_char) -> c_int {
    *uno() = None;
    codigo(abre(ruta).map(|t| *uno() = Some(Box::new(t))))
}
#[unsafe(no_mangle)]
pub extern "C" fn pa_cierra() { *uno() = None }
/// Un índice recién descargado: se comprueba quién lo firma y se apunta lo que dice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pa_indice(repo: c_int, b: *const u8, n: c_long, clave: Clave) -> c_int {
    let Some(t) = uno() else { return Error::Lectura as c_int };
    // SEGURIDAD: de quien llama.
    let b = unsafe { core::slice::from_raw_parts(b, n.max(0) as usize) };
    let mut hace = || {
        let f = indice::firma(b)?;
        let (nombre, d) = (format!("{}\0", f.clave), &b[f.desde..]);
        let suma = if f.de_sha256 { Sha256::de(d).to_vec() } else { Sha1::de(d).to_vec() };
        if clave(nombre.as_ptr().cast(), f.de_sha256 as c_int, f.firma.as_ptr(), f.firma.len() as c_int, suma.as_ptr()) != 0 {
            return Err(Error::Firma);
        }
        // las fichas señalan a este texto: se queda en la memoria hasta que se cierre el programa
        indice::lee(String::leak(indice::texto(b, &f)?), repo as u8, &mut t.piezas);
        Ok(())
    };
    codigo(hace())
}
#[repr(C)]
#[derive(Default)]
pub struct Cuentas { paquetes: u32, firefox: u32, bytes: u64 }
/// Con los índices leídos, qué hay que descargar. `version`: la del programa que quedará.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pa_calcula(c: *mut Cuentas, version: *mut c_char, cap: usize) -> c_int {
    let Some(t) = uno() else { return Error::Lectura as c_int };
    let mut hace = || {
        t.plan = indice::plan(&t.puestos, &t.sin, &t.piezas)?;
        let p = |i: &usize| &t.piezas[*i];
        let ff = t.plan.queda.iter().map(p).find(|x| x.nombre == t.pr.principal).ok_or(Error::Falta)?;
        // un índice atrasado no puede volver a poner una versión con fallos ya arreglados
        if indice::compara(indice::sin_revision(ff.version), &t.version).is_lt() {
            t.plan = Plan::default();
        }
        let baja = &t.plan.baja;
        // SEGURIDAD: de quien llama.
        unsafe {
            *c = Cuentas {
                paquetes: baja.len() as u32,
                firefox: baja.iter().map(p).any(|x| x.nombre == t.pr.principal) as u32,
                bytes: baja.iter().map(p).map(|x| x.tam).sum(),
            };
            escribe(if baja.is_empty() { &t.version } else { indice::sin_revision(ff.version) }, version, cap);
        }
        Ok(())
    };
    codigo(hace())
}
/// El paquete número `i` de los que hay que descargar: nombre del archivo, de qué índice salió y cuánto ocupa. 0 si no hay más.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pa_uno(i: u32, nombre: *mut c_char, cap: usize, repo: *mut c_int, tam: *mut u64) -> c_int {
    let Some(p) = uno().as_ref().and_then(|t| t.plan.baja.get(i as usize).map(|k| &t.piezas[*k])) else { return 0 };
    // SEGURIDAD: de quien llama.
    unsafe {
        escribe(&format!("{}-{}.apk", p.nombre, p.version), nombre, cap);
        (*repo, *tam) = (p.repo as c_int, p.tam);
    }
    1
}
/// ¿Está bien el archivo descargado de ese paquete?
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pa_mira(i: u32, ruta: *const c_char) -> c_int {
    let Some(t) = uno() else { return Error::Lectura as c_int };
    // SEGURIDAD: de quien llama.
    let hace = || apk::mira(&unsafe { Archivo::abre(ruta, false) }?.todo()?, &t.piezas[*t.plan.baja.get(i as usize).ok_or(Error::Falta)?]).map(|_| ());
    codigo(hace())
}
/// Un archivo que no sale de Alpine (un diccionario, una letra), ya comprobado: irá en `destino`. De un diccionario de sinónimos se
/// hace también su índice, que LibreOffice necesita para usarlo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pa_suelto(ruta: *const c_char, destino: *const c_char) -> c_int {
    let Some(t) = uno() else { return Error::Lectura as c_int };
    let mut hace = || {
        // SEGURIDAD: de quien llama.
        let d = unsafe { CStr::from_ptr(destino) }.to_str().map_err(|_| Error::Formato)?;
        let b = unsafe { Archivo::abre(ruta, false) }?.todo()?;
        if let Some(r) = d.strip_suffix(".dat") {
            t.sueltos.push((format!("{r}.idx"), rehace::indice_sinonimos(&b)?));
        }
        t.sueltos.push((d.into(), b));
        Ok(())
    };
    codigo(hace())
}
/// Hace el paquete nuevo en `nuevo` con lo descargado en `carpeta`, y lo repasa. `xpi`: el idioma español de esa versión de
/// Firefox, o nulo si no cambia. Después hay que volver a empezar con `pa_abre`. `campo`: ver `Hecho`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pa_rehace(nuevo: *const c_char, carpeta: *const c_char, xpi: *const c_char, di: Di, ctx: *mut c_void, campo: *mut c_int) -> c_int {
    let Some(mut t) = uno().take() else { return Error::Lectura as c_int };
    let mut hace = || {
        // SEGURIDAD: de quien llama.
        let c = unsafe { CStr::from_ptr(carpeta) }.to_str().map_err(|_| Error::Formato)?;
        let mut x = Encargo {
            cambian: t.plan.baja.iter().map(|i| &t.piezas[*i]).collect(),
            quedan: t.plan.queda.iter().map(|i| &t.piezas[*i]).collect(),
            sueltos: core::mem::take(&mut t.sueltos),
        };
        if !xpi.is_null() {
            let b = unsafe { Archivo::abre(xpi, false) }?.todo()?;
            x.sueltos.push(("usr/lib/firefox-esr/browser/extensions/langpack-es-ES@firefox.mozilla.org.xpi".into(), b));
        }
        let h = {
            let mut sal = unsafe { Archivo::abre(nuevo, true) }?;
            let mut trae = |i: usize| {
                let p = x.cambian[i];
                let r = format!("{c}/{}-{}.apk\0", p.nombre, p.version);
                unsafe { Archivo::abre(r.as_ptr().cast(), false) }?.todo()
            };
            // hacerlo es dos tercios de la barra, y repasarlo el resto
            rehace::rehace(&mut t.viejo, &mut sal, &x, &mut trae, &mut |a, b| di(ctx, a * 2, b * 3) == 0)?
        };
        rehace::repasa(unsafe { Archivo::abre(nuevo, false) }?, &h, &mut |a, b| di(ctx, b * 2 + a, b * 3) == 0)?;
        unsafe { *campo = h.campo as c_int };
        Ok(())
    };
    codigo(hace())
}
