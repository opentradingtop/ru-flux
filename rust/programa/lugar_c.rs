//! El localizador para los programas que todavía están en C: Polen se lo da a Firefox cuando una página pregunta dónde estamos.
#![no_std]
use core::cell::UnsafeCell;
use ru_programa::gps::Fijo;
use ru_programa::serie::Localizador;

/// Igual que `zlugar` de `user/apps/polen/lx.h`. Lo que no se sabe, en NaN.
#[repr(C)]
pub struct Lugar { lat: f64, lon: f64, altura: f64, error: f64, error_altura: f64, rumbo: f64, velocidad: f64 }
struct Solo(UnsafeCell<Localizador>);
// SEGURIDAD: Polen solo lo usa desde su hilo principal.
unsafe impl Sync for Solo {}
static L: Solo = Solo(UnsafeCell::new(Localizador::nuevo()));

/// 0: nada nuevo; 1: posición nueva, en `o`; -1: no hay ningún GPS enchufado.
/// # Safety
/// Siempre desde el mismo hilo, y `o` es válido.
#[unsafe(no_mangle)]
unsafe extern "C" fn lugar_paso(ahora: u64, o: *mut Lugar) -> i32 {
    // SEGURIDAD: lo asegura quien llama.
    let l = unsafe { &mut *L.0.get() };
    let nueva = l.paso(ahora);
    let e = &l.gps.estado;
    if nueva && e.fijo != Fijo::No {
        let n = |v: Option<f32>| v.map_or(f64::NAN, f64::from);
        let u = Lugar { lat: e.lat, lon: e.lon, altura: n(e.altura), error: e.error().map_or(50.0, f64::from), error_altura: n(e.error_altura()), rumbo: n(e.rumbo), velocidad: n(e.velocidad) };
        // SEGURIDAD: lo asegura quien llama.
        unsafe { o.write(u) };
        return 1;
    }
    if l.hay_puertos { 0 } else { -1 }
}
/// # Safety
/// Siempre desde el mismo hilo.
#[unsafe(no_mangle)]
unsafe extern "C" fn lugar_deja() {
    // SEGURIDAD: lo asegura quien llama.
    unsafe { &mut *L.0.get() }.deja()
}
