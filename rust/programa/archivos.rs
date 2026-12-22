//! Archivos y carpetas con rutas de texto normales, y los diálogos para elegirlos.
use super::*;
use alloc::ffi::CString;
use alloc::string::String;
use alloc::vec::Vec;

#[repr(C)]
struct ZDirent { tam: u64, carpeta: u32, fecha: u32, nombre: [u8; 256] }
#[repr(C)]
struct ZMount { nombre: [u8; 16], clase: [u8; 8], etiqueta: [u8; 16], total: u64, libre: u64, disco: [u8; 16], solo_lee: u32, _r: u32 }
pub struct Dato { pub nombre: String, pub tam: u64, pub carpeta: bool, pub fecha: u32 }
fn txt(b: &[u8]) -> String { String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).into_owned() }
fn ruta(p: &str) -> CString { CString::new(p).unwrap_or_default() }
impl Dato { fn de(d: &ZDirent) -> Dato { Dato { nombre: txt(&d.nombre), tam: d.tam, carpeta: d.carpeta != 0, fecha: d.fecha } } }

/// Qué hay en esa ruta.
pub fn mira(p: &str) -> Option<Dato> {
    let (p, mut d) = (ruta(p), ZDirent { tam: 0, carpeta: 0, fecha: 0, nombre: [0; 256] });
    // SEGURIDAD: cadena acabada en cero, y `d` mide lo que `zdirent`.
    (unsafe { llama(45, p.as_ptr() as i64, &raw mut d as i64) } == 0).then(|| Dato::de(&d))
}
/// Lo que hay en una carpeta (como mucho 5.000 cosas).
pub fn carpeta(p: &str) -> Vec<Dato> {
    let (p, mut d, mut o) = (ruta(p), ZDirent { tam: 0, carpeta: 0, fecha: 0, nombre: [0; 256] }, Vec::new());
    for i in 0..5000 {
        // SEGURIDAD: igual que `mira`.
        if unsafe { llama3(46, p.as_ptr() as i64, i, &raw mut d as i64) } != 0 { break; }
        o.push(Dato::de(&d));
    }
    o
}
/// Dónde están los volúmenes: «/sys», «/usb»...
pub fn volumenes() -> Vec<String> {
    let mut m = [const { ZMount { nombre: [0; 16], clase: [0; 8], etiqueta: [0; 16], total: 0, libre: 0, disco: [0; 16], solo_lee: 0, _r: 0 } }; 32];
    // SEGURIDAD: caben 32, y cada uno mide lo que `zmount`.
    let n = unsafe { llama(50, m.as_mut_ptr() as i64, 32) }.clamp(0, 32) as usize;
    m[..n].iter().map(|m| { let mut s = String::from("/"); s.push_str(&txt(&m.nombre)); s }).collect()
}
pub fn lee_t(p: &str) -> Option<Vec<u8>> { lee(&ruta(p)) }
pub fn guarda_t(p: &str, b: &[u8]) -> bool { guarda(&ruta(p), b) }
// SEGURIDAD de las cuatro: cadenas acabadas en cero.
pub fn crea(p: &str) { crea_carpeta(&ruta(p)) }
pub fn borra(p: &str) -> bool { let p = ruta(p); unsafe { llama(48, p.as_ptr() as i64, 0) == 0 } }
pub fn renombra(a: &str, b: &str) -> bool { let (a, b) = (ruta(a), ruta(b)); unsafe { llama(49, a.as_ptr() as i64, b.as_ptr() as i64) == 0 } }
pub fn a_la_papelera(p: &str) -> bool { let p = ruta(p); unsafe { z_trash(p.as_ptr()) == 0 } }

/// Un archivo abierto para leer a trozos.
pub struct Archivo(i32);
impl Archivo {
    pub fn abre(p: &str) -> Option<Archivo> {
        let p = ruta(p);
        // SEGURIDAD: cadena acabada en cero; 1 es solo leer.
        let f = unsafe { llama(40, p.as_ptr() as i64, 1) } as i32;
        (f >= 0).then_some(Archivo(f))
    }
    /// Lee hasta llenar `b` o llegar al final; dice cuánto.
    pub fn lee(&mut self, b: &mut [u8]) -> usize {
        let mut n = 0;
        while n < b.len() {
            // SEGURIDAD: se escribe dentro de `b`.
            let r = unsafe { llama3(42, self.0 as i64, b[n..].as_mut_ptr() as i64, (b.len() - n) as i64) };
            if r <= 0 { break; }
            n += r as usize;
        }
        n
    }
    pub fn ve_a(&mut self, o: u64) { unsafe { llama3(44, self.0 as i64, o as i64, 0) }; }
}
impl Drop for Archivo { fn drop(&mut self) { unsafe { llama(41, self.0 as i64, 0) }; } }

// SEGURIDAD de los cinco diálogos: cadenas acabadas en cero; lo elegido cabe en `b`, que se dice cuánto mide.
fn con_ruta(antes: &str, f: impl FnOnce(*mut c_char, c_int) -> c_int) -> Option<String> {
    let mut b = [0u8; 400];
    let n = antes.len().min(300);
    b[..n].copy_from_slice(&antes.as_bytes()[..n]);
    (f(b.as_mut_ptr().cast(), 399) != 0).then(|| txt(&b)).filter(|t| !t.is_empty())
}
pub fn elige_archivo(titulo: &CStr, extensiones: &CStr) -> Option<String> { con_ruta("", |b, n| unsafe { z_pick_file(titulo.as_ptr(), extensiones.as_ptr(), b, n) }) }
pub fn elige_carpeta(titulo: &CStr) -> Option<String> { con_ruta("", |b, n| unsafe { z_pick_dir(titulo.as_ptr(), b, n) }) }
pub fn elige_guardar(titulo: &CStr, extensiones: &CStr, propuesta: &str) -> Option<String> { con_ruta(propuesta, |b, n| unsafe { z_pick_save(titulo.as_ptr(), extensiones.as_ptr(), b, n) }) }
/// Pide un texto.
pub fn pide(titulo: &CStr, texto: &CStr, antes: &str) -> Option<String> { con_ruta(antes, |b, _| unsafe { ui_prompt(titulo.as_ptr(), texto.as_ptr(), b, 240) }) }
pub fn confirma(titulo: &CStr, texto: &str) -> bool { let t = ruta(texto); unsafe { ui_confirm(titulo.as_ptr(), t.as_ptr()) != 0 } }
