//! Cerrojo del núcleo: corta las interrupciones de este procesador y espera a los demás. Vale con uno o con varios.
use crate::c::MutexC;
use crate::tareas::{mutex_lock, mutex_unlock};
use core::arch::asm;
use core::cell::UnsafeCell;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, Ordering};

pub struct Cerrojo<T> {
    cogido: AtomicBool,
    dato: UnsafeCell<T>,
}
// SEGURIDAD: al dato solo se llega con el guarda, y solo hay un guarda a la vez.
unsafe impl<T: Send> Sync for Cerrojo<T> {}

impl<T> Cerrojo<T> {
    pub const fn nuevo(dato: T) -> Self {
        Cerrojo { cogido: AtomicBool::new(false), dato: UnsafeCell::new(dato) }
    }
    pub fn coge(&self) -> Guarda<'_, T> {
        let banderas: u64;
        // SEGURIDAD: lee las banderas y corta las interrupciones; `Guarda` las deja como estaban.
        unsafe { asm!("pushfq", "pop {}", "cli", out(reg) banderas) };
        while self.cogido.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            while self.cogido.load(Ordering::Relaxed) {
                core::hint::spin_loop();
            }
        }
        Guarda { c: self, banderas }
    }
}

impl<T: Default> Default for Cerrojo<T> {
    fn default() -> Self { Cerrojo::nuevo(T::default()) }
}

pub struct Guarda<'a, T> {
    c: &'a Cerrojo<T>,
    banderas: u64,
}
impl<T> Deref for Guarda<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SEGURIDAD: este guarda es el único que hay.
        unsafe { &*self.c.dato.get() }
    }
}
impl<T> DerefMut for Guarda<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SEGURIDAD: este guarda es el único que hay.
        unsafe { &mut *self.c.dato.get() }
    }
}
impl<T> Drop for Guarda<'_, T> {
    fn drop(&mut self) {
        self.c.cogido.store(false, Ordering::Release);
        if self.banderas & 0x200 != 0 {
            // SEGURIDAD: las interrupciones estaban permitidas al coger el cerrojo.
            unsafe { asm!("sti") };
        }
    }
}

/// Cerrojo para trabajos largos: quien no puede pasar cede el procesador, y las interrupciones siguen. No vale dentro de
/// una interrupción. Por dentro es el `mutex_t` del núcleo en C.
pub struct Turno<T> {
    m: UnsafeCell<MutexC>,
    dato: UnsafeCell<T>,
}
// SEGURIDAD: al dato solo se llega con el guarda, y solo hay un guarda a la vez. Lo que guardamos dentro (punteros a tareas y a
// memoria de vídeo) no pertenece a ningún hilo en concreto.
unsafe impl<T> Sync for Turno<T> {}
// SEGURIDAD: el `duenio` del mutex solo se compara; moverlo entre tareas es mover el dato.
unsafe impl<T: Send> Send for Turno<T> {}

impl<T> Turno<T> {
    pub const fn nuevo(dato: T) -> Self {
        Turno { m: UnsafeCell::new(MutexC { duenio: core::ptr::null_mut(), hondo: 0, esperan: 0 }), dato: UnsafeCell::new(dato) }
    }
    pub fn coge(&self) -> GuardaTurno<'_, T> {
        // SEGURIDAD: es un `mutex_t` válido. El de C deja entrar dos veces a la misma tarea; aquí sería tener dos accesos al
        // mismo dato, así que se comprueba y se para.
        unsafe {
            mutex_lock(self.m.get());
            assert!((*self.m.get()).hondo == 1, "cerrojo cogido dos veces por la misma tarea");
        }
        GuardaTurno(self)
    }
}

pub struct GuardaTurno<'a, T>(&'a Turno<T>);
impl<T> Deref for GuardaTurno<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SEGURIDAD: este guarda es el único que hay.
        unsafe { &*self.0.dato.get() }
    }
}
impl<T> DerefMut for GuardaTurno<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SEGURIDAD: este guarda es el único que hay.
        unsafe { &mut *self.0.dato.get() }
    }
}
impl<T> Drop for GuardaTurno<'_, T> {
    fn drop(&mut self) {
        // SEGURIDAD: lo cogió esta misma tarea.
        unsafe { mutex_unlock(self.0.m.get()) }
    }
}
