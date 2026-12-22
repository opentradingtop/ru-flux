//! Al cambiar el PIN del administrador, el llavero de contraseñas pasa a abrirse con el nuevo.
use core::ffi::{c_char, CStr};
use ru_llavero::caja::{Caja, COSTE};
use ru_programa::archivos::{borra, guarda_t, lee_t, renombra};
use ru_programa::{azar, sincroniza};

const DAT: &str = "/sys/ZUNZUN/LLAVERO.DAT";
const NUE: &str = "/sys/ZUNZUN/LLAVERO.NUE";
/// 1: hecho; 0: no hay llavero; -1: no se ha podido (el llavero preguntará una vez por el PIN de antes).
#[unsafe(no_mangle)]
extern "C" fn ru_llavero_pin(viejo: *const c_char, nuevo: *const c_char) -> i32 {
    // SEGURIDAD: el escritorio da los dos PIN, que terminan en cero.
    let (Ok(viejo), Ok(nuevo)) = (unsafe { CStr::from_ptr(viejo) }.to_str(), unsafe { CStr::from_ptr(nuevo) }.to_str()) else { return -1 };
    let Some(b) = lee_t(DAT) else { return 0 };
    let Ok(mut c) = Caja::abre(&b, viejo) else { return -1 };
    c.cambia_pin(nuevo, COSTE, &mut azar);
    let b = c.cierra(&mut azar);
    if !guarda_t(NUE, &b) || lee_t(NUE).as_deref() != Some(&b) { borra(NUE); return -1; }
    // la copia de antes también iba con el PIN viejo
    borra("/sys/ZUNZUN/LLAVERO.ANT");
    borra(DAT);
    let r = renombra(NUE, DAT);
    sincroniza();
    if r { 1 } else { -1 }
}
