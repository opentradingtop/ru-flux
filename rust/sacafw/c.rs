//! Lo que usa «Programa del WiFi Broadcom» (`user/apps/brcm.c`) de esta pieza.
#![no_std]
extern crate alloc;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::{c_int, c_void};
#[cfg(not(prueba_mac))]
use ru_programa as _;
use ru_sacafw::programa::JUEGOS;

struct Sale(UnsafeCell<[Vec<u8>; 3]>);
// SEGURIDAD: el programa tiene un solo hilo.
unsafe impl Sync for Sale {}
static SALE: Sale = Sale(UnsafeCell::new([Vec::new(), Vec::new(), Vec::new()]));

/// Saca los tres archivos de lo descargado (`n` bytes). `sigue` recibe por dónde va, en milésimas, y para si no devuelve 0. Da 0, o por qué no
/// (`ru_sacafw::Error`). SEGURIDAD: `b` tiene `n` bytes, que no cambian mientras tanto.
#[unsafe(no_mangle)]
unsafe extern "C" fn sf_saca(b: *const u8, n: u64, sigue: extern "C" fn(*mut c_void, u32) -> c_int, ctx: *mut c_void) -> c_int {
    let b = unsafe { core::slice::from_raw_parts(b, n as usize) };
    match ru_sacafw::saca(b, |p| sigue(ctx, p) == 0) {
        Ok(s) => {
            // SEGURIDAD: un solo hilo, y nadie guarda lo de antes.
            unsafe { *SALE.0.get() = s };
            0
        }
        Err(e) => e as c_int,
    }
}
/// El archivo `i` (de 0 a 2): su nombre, terminado en cero, en `nombre` (24 bytes) y lo que lleva, que vale hasta el siguiente `sf_saca`.
/// SEGURIDAD: `nombre` tiene 24 bytes y `n` es del que llama.
#[unsafe(no_mangle)]
unsafe extern "C" fn sf_archivo(i: c_int, nombre: *mut u8, n: *mut u64) -> *const u8 {
    let Some(a) = JUEGOS[0].archivos.get(i as usize).filter(|a| a.0.len() < 24) else { return core::ptr::null() };
    // SEGURIDAD: un solo hilo; y el nombre cabe con su cero.
    unsafe {
        nombre.copy_from_nonoverlapping(a.0.as_ptr(), a.0.len());
        nombre.add(a.0.len()).write(0);
        let d = &(*SALE.0.get())[i as usize];
        *n = d.len() as u64;
        d.as_ptr()
    }
}
