//! Lo que comparten las bibliotecas de Linux hechas aquí (`udev.rs`, `alsa.rs`): llamar al núcleo y guardar cosas, sin la biblioteca de C.
#![allow(dead_code)] // cada una usa lo suyo
use core::arch::asm;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicU32, Ordering::*};

#[panic_handler]
fn panico(_: &core::panic::PanicInfo) -> ! {
    loop {
        // SEGURIDAD: termina el programa.
        unsafe { llama(231, [134, 0, 0, 0, 0, 0]) };
    }
}
pub unsafe fn llama(n: i64, a: [i64; 6]) -> i64 {
    let r: i64;
    // SEGURIDAD: quien llama responde de los punteros.
    unsafe { asm!("syscall", inout("rax") n => r, in("rdi") a[0], in("rsi") a[1], in("rdx") a[2], in("r10") a[3], in("r8") a[4], in("r9") a[5], out("rcx") _, out("r11") _) };
    r
}
/// Cada objeto va en su propia memoria, con la cuenta de los que lo tienen.
#[repr(C)]
pub struct Caja<T> { cuantos: AtomicU32, pub t: T }
pub fn guarda<T>(t: T) -> *mut Caja<T> {
    // SEGURIDAD: memoria nueva, a cero y alineada a página, donde cabe de sobra.
    unsafe {
        let p = llama(9, [0, size_of::<Caja<T>>() as i64, 3, 0x22, -1, 0]);
        if p <= 0 {
            return null_mut();
        }
        let p = p as *mut Caja<T>;
        p.write(Caja { cuantos: AtomicU32::new(1), t });
        p
    }
}
/// SEGURIDAD de las dos: `p` es nulo o viene de `guarda` y sigue vivo.
pub unsafe fn otra<T>(p: *mut Caja<T>) -> *mut Caja<T> {
    if !p.is_null() {
        unsafe { (*p).cuantos.fetch_add(1, Relaxed) };
    }
    p
}
pub unsafe fn suelta<T>(p: *mut Caja<T>) {
    if !p.is_null() && unsafe { (*p).cuantos.fetch_sub(1, AcqRel) } == 1 {
        unsafe {
            (&raw mut (*p).t).drop_in_place();
            llama(11, [p as i64, size_of::<Caja<T>>() as i64, 0, 0, 0, 0]);
        }
    }
}
