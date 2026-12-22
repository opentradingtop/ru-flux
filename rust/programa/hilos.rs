//! Hilos: para que la música no se corte porque la ventana esté ocupada.
use super::*;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering::{Acquire, Release}};

/// Algo que comparten dos hilos, y que toca uno cada vez.
pub struct Cerrojo<T> { cogido: AtomicBool, dato: UnsafeCell<T> }
// SEGURIDAD: al dato solo se llega con el cerrojo cogido.
unsafe impl<T: Send> Sync for Cerrojo<T> {}
impl<T> Cerrojo<T> {
    pub const fn nuevo(d: T) -> Cerrojo<T> { Cerrojo { cogido: AtomicBool::new(false), dato: UnsafeCell::new(d) } }
    /// Hace algo con el dato. Que sea corto: el otro espera.
    pub fn con<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        while self.cogido.swap(true, Acquire) { duerme(1); }
        // SEGURIDAD: lo tenemos nosotros solos hasta soltarlo.
        let r = f(unsafe { &mut *self.dato.get() });
        self.cogido.store(false, Release);
        r
    }
}
extern "C" fn empieza(f: *mut c_void) {
    // SEGURIDAD: es la función que se le dio a `hilo`.
    let f: fn() = unsafe { core::mem::transmute::<*mut c_void, fn()>(f) };
    f()
}
/// Pone a trabajar un hilo aparte. `f` no debe acabar nunca, o acabar del todo.
pub fn hilo(f: fn()) -> bool {
    // SEGURIDAD: la función vive siempre; con 256 KB de pila sobra.
    unsafe { z_thread(empieza, f as *mut c_void, 256 << 10) >= 0 }
}
