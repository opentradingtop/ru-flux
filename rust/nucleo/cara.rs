//! Entrar con la cara: la decisión. La ficha la lee y la guarda `kernel/sesion.c`, que es quien lleva la sesión; las cuentas están en
//! `rust/cara`. El escritorio solo da la descripción de lo que ve la cámara: ni ve la ficha ni decide.
use crate::cerrojo::Cerrojo;
use ru_cara::ficha::{haz, suma, Fallo, Ficha, Juez, Recuerdo, PIDE, TOPE};

static JUEZ: Cerrojo<(Juez, Recuerdo)> = Cerrojo::nuevo((Juez::nuevo(), Recuerdo::nuevo()));

/// Lo que ocupa la ficha más grande.
#[unsafe(no_mangle)]
extern "C" fn cara_tope() -> u64 { TOPE as u64 }
/// ¿Es la de la ficha? -1: no vale la ficha o la descripción; 0: que entre; 1 y lo que se parece (0 a 1000): todavía no; 2000: ya solo
/// vale el PIN.
///
/// # Safety
/// `f` y `r` apuntan a `nf` y `nr` bytes del núcleo que nadie cambia mientras tanto.
#[unsafe(no_mangle)]
unsafe extern "C" fn cara_juzga(f: *const u8, nf: u64, r: *const u8, nr: u64, ms: u64) -> i32 {
    // SEGURIDAD: lo asegura quien llama.
    let (f, r) = unsafe { (core::slice::from_raw_parts(f, nf as usize), core::slice::from_raw_parts(r, nr as usize)) };
    let Some((p, registro)) = Ficha::de(f).and_then(|f| Some((f.parecido(r)?, f.al_registro(r)?))) else { return -1 };
    let mut j = JUEZ.coge();
    j.1.apunta(r, registro, ms);
    match j.0.oye(p, ms) {
        Fallo::Entra => 0,
        Fallo::Aun => 1 + p,
        Fallo::SoloPin => 2000,
    }
}
/// Lo que se parece a la ficha, de 0 a 1000, sin que cuente para nada. -1: no vale alguna de las dos.
///
/// # Safety
/// Como `cara_juzga`.
#[unsafe(no_mangle)]
unsafe extern "C" fn cara_parecido(f: *const u8, nf: u64, r: *const u8, nr: u64) -> i32 {
    // SEGURIDAD: lo asegura quien llama.
    let (f, r) = unsafe { (core::slice::from_raw_parts(f, nf as usize), core::slice::from_raw_parts(r, nr as usize)) };
    Ficha::de(f).and_then(|f| f.parecido(r)).unwrap_or(-1)
}
/// Hace una ficha con las descripciones de `r` y la deja en `o`. Devuelve lo que ocupa, o -1.
///
/// # Safety
/// `r` apunta a `nr` bytes del núcleo, y `o` a `no` en los que se puede escribir.
#[unsafe(no_mangle)]
unsafe extern "C" fn cara_haz(r: *const u8, nr: u64, o: *mut u8, no: u64) -> i64 {
    // SEGURIDAD: lo asegura quien llama.
    let (r, o) = unsafe { (core::slice::from_raw_parts(r, nr as usize), core::slice::from_raw_parts_mut(o, no as usize)) };
    haz(r, o).map_or(-1, |n| n as i64)
}
/// Lo que hay que parecerse para que valga, o -1 si la ficha no está entera.
///
/// # Safety
/// Como `cara_juzga`.
#[unsafe(no_mangle)]
unsafe extern "C" fn cara_umbral(f: *const u8, nf: u64) -> i32 {
    // SEGURIDAD: lo asegura quien llama.
    Ficha::de(unsafe { core::slice::from_raw_parts(f, nf as usize) }).map_or(-1, |_| PIDE)
}
#[unsafe(no_mangle)]
extern "C" fn cara_solo_pin() -> i32 { JUEZ.coge().0.solo_pin() as i32 }
/// Se ha escrito bien el PIN, o hay otra ficha: cuenta nueva, y se olvidan las últimas imágenes.
#[unsafe(no_mangle)]
extern "C" fn cara_con_pin() { *JUEZ.coge() = (Juez::nuevo(), Recuerdo::nuevo()) }
/// Añade a la ficha, que ocupa `nf` bytes de los `cara_tope()` que hay en `f`, lo que se acaba de ver y no bastó. Devuelve lo que ocupa
/// después, o 0 si no hay nada que aprender. Solo con el PIN recién escrito, y antes de `cara_con_pin`.
///
/// # Safety
/// En `f` se pueden leer y escribir `cara_tope()` bytes, y nadie más la usa mientras tanto.
#[unsafe(no_mangle)]
unsafe extern "C" fn cara_aprende(f: *mut u8, nf: u64, ms: u64) -> u64 {
    // SEGURIDAD: lo asegura quien llama.
    let f = unsafe { core::slice::from_raw_parts_mut(f, TOPE) };
    let (j, mut n) = (JUEZ.coge(), nf as usize);
    let mut hay = false;
    for r in j.1.buenas(ms) {
        let Some(m) = suma(f, n, r) else { return 0 };
        (n, hay) = (m, true);
    }
    if hay { n as u64 } else { 0 }
}
