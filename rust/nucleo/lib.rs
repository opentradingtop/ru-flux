//! Núcleo de Ru Flux. Cada módulo sustituye a un archivo en C de `kernel/` con los mismos símbolos: el resto del
//! núcleo no nota la diferencia, y el sistema arranca y pasa la regresión después de cada cambio.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod aparatos;
mod brcm;
mod bus;
mod c;
mod cara;
mod cerrojo;
mod cpu;
mod entrada;
mod mac;
mod memoria;
mod microfono;
mod ninos;
mod nforce;
mod nucleos;
mod pci;
mod procesos;
mod puertos;
mod red;
mod tareas;
mod usb;
mod ventanas;
mod wifi;

use core::ffi::{c_char, CStr};
use core::fmt::Write;
use ru_comun::Cadena;

unsafe extern "C" {
    fn kprintf(f: *const c_char, ...);
    #[link_name = "panic"]
    fn panico_c(f: *const c_char, ...) -> !;
}

/// Escribe una línea en el registro de arranque.
fn anota(t: &CStr) {
    // SEGURIDAD: las dos cadenas terminan en cero y viven durante la llamada.
    unsafe { kprintf(c"%s\n".as_ptr(), t.as_ptr()) }
}

#[macro_export]
macro_rules! registro {
    ($($a:tt)*) => {{
        let mut t = ru_comun::Cadena::<240>::nueva();
        let _ = core::fmt::Write::write_fmt(&mut t, format_args!($($a)*));
        $crate::anota(t.c());
    }};
}

/// Para el sistema con un mensaje en pantalla. Para lo que no tiene arreglo.
#[macro_export]
macro_rules! alto {
    ($($a:tt)*) => {{
        let mut t = ru_comun::Cadena::<240>::nueva();
        let _ = core::fmt::Write::write_fmt(&mut t, format_args!($($a)*));
        $crate::para(t.c())
    }};
}
fn para(t: &CStr) -> ! {
    // SEGURIDAD: cadenas terminadas en cero; `panic` no vuelve.
    unsafe { panico_c(c"%s".as_ptr(), t.as_ptr()) }
}

#[panic_handler]
fn panico(i: &core::panic::PanicInfo) -> ! {
    let mut t = Cadena::<240>::nueva();
    let _ = write!(t, "Rust: {i}");
    // SEGURIDAD: cadenas terminadas en cero; `panic` no vuelve.
    unsafe { panico_c(c"%s".as_ptr(), t.c().as_ptr()) }
}
