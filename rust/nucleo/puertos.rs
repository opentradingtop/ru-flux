//! Puertos de entrada y salida de 8 bits.
use core::arch::asm;

/// # Safety
/// Leer un puerto puede tener efecto en el aparato: solo lo hace su controlador.
pub unsafe fn lee(p: u16) -> u8 {
    let v: u8;
    // SEGURIDAD: lo asegura quien llama.
    unsafe { asm!("in al, dx", in("dx") p, out("al") v, options(nostack, preserves_flags)) };
    v
}
/// # Safety
/// Solo escribe el controlador de ese aparato.
pub unsafe fn escribe(p: u16, v: u8) {
    // SEGURIDAD: lo asegura quien llama.
    unsafe { asm!("out dx, al", in("dx") p, in("al") v, options(nostack, preserves_flags)) };
}
/// # Safety
/// Como `lee`, en puertos de 32 bits.
pub unsafe fn lee32(p: u16) -> u32 {
    let v: u32;
    // SEGURIDAD: lo asegura quien llama.
    unsafe { asm!("in eax, dx", in("dx") p, out("eax") v, options(nostack, preserves_flags)) };
    v
}
/// # Safety
/// Como `lee`, en puertos de 16 bits.
pub unsafe fn lee16(p: u16) -> u16 {
    let v: u16;
    // SEGURIDAD: lo asegura quien llama.
    unsafe { asm!("in ax, dx", in("dx") p, out("ax") v, options(nostack, preserves_flags)) };
    v
}
/// # Safety
/// Como `escribe`, en puertos de 16 bits.
pub unsafe fn escribe16(p: u16, v: u16) {
    // SEGURIDAD: lo asegura quien llama.
    unsafe { asm!("out dx, ax", in("dx") p, in("ax") v, options(nostack, preserves_flags)) };
}
/// # Safety
/// Como `escribe`, en puertos de 32 bits.
pub unsafe fn escribe32(p: u16, v: u32) {
    // SEGURIDAD: lo asegura quien llama.
    unsafe { asm!("out dx, eax", in("dx") p, in("eax") v, options(nostack, preserves_flags)) };
}
