//! La imagen de Ru Flux: el fondo, el símbolo y el nombre.
use ru_marca::{Colores, Lienzo};

/// # Safety
/// `px` es una imagen de `w` por `h` puntos que nadie más usa mientras tanto.
unsafe fn lienzo<'a>(px: *mut u32, w: i32, h: i32) -> Option<Lienzo<'a>> {
    let (w, h) = (usize::try_from(w).ok()?, usize::try_from(h).ok()?);
    if px.is_null() || w > 16384 || h > 16384 {
        return None;
    }
    // SEGURIDAD: lo asegura quien llama.
    Lienzo::nuevo(unsafe { core::slice::from_raw_parts_mut(px, w * h) }, w, h)
}
/// # Safety
/// Véase `lienzo`.
#[unsafe(no_mangle)]
unsafe extern "C" fn ru_fondo(px: *mut u32, w: i32, h: i32, barra: i32, arriba: u32, abajo: u32) {
    // SEGURIDAD: lo asegura quien llama.
    if let Some(mut l) = unsafe { lienzo(px, w, h) } {
        l.fondo(barra, &Colores::sobre(arriba, abajo));
    }
}
/// El símbolo, de `lado` puntos, en (x, y); `sobre` es el color que hay debajo.
///
/// # Safety
/// Véase `lienzo`.
#[unsafe(no_mangle)]
unsafe extern "C" fn ru_simbolo(px: *mut u32, w: i32, h: i32, x: i32, y: i32, lado: i32, sobre: u32) {
    // SEGURIDAD: lo asegura quien llama.
    if let Some(mut l) = unsafe { lienzo(px, w, h) } {
        l.simbolo(x, y, lado, &Colores::sobre(sobre, sobre));
    }
}
/// El nombre, con mayúsculas de `alto` puntos. Devuelve su ancho.
///
/// # Safety
/// Véase `lienzo`.
#[unsafe(no_mangle)]
unsafe extern "C" fn ru_nombre(px: *mut u32, w: i32, h: i32, x: i32, y: i32, alto: i32, sobre: u32) -> i32 {
    let c = Colores::sobre(sobre, sobre);
    // SEGURIDAD: lo asegura quien llama.
    unsafe { lienzo(px, w, h) }.map_or(0, |mut l| l.nombre(x, y, alto, c.cobre, c.letra))
}
