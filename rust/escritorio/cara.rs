//! Entrar con la cara, para la pantalla de inicio y la de bloqueo: encender la cámara, ver si hay alguien y tener lista su descripción.
//! Si es quien tiene que ser lo decide el núcleo (`kernel/sesion.c`).
use core::cell::UnsafeCell;
use ru_programa::cara::alta::{Alta, Paso};
use ru_programa::cara::busca::Cara;
use ru_programa::cara::ficha::MUESTRAS;
use ru_programa::cara::rasgos::N;
use ru_programa::ojo::{Nada, Ojo};
use ru_programa::vision::Hueco;
use ru_programa::Memoria;

struct Todo { ojo: Option<Ojo>, cara: Option<Cara>, alta: Option<(Alta, Memoria<u8>)> }
struct Solo(UnsafeCell<Todo>);
// SEGURIDAD: el escritorio tiene un solo hilo, y ninguna de estas funciones llama a otra.
unsafe impl Sync for Solo {}
static TODO: Solo = Solo(UnsafeCell::new(Todo { ojo: None, cara: None, alta: None }));
/// Solo se coge una vez en cada función de abajo, y se suelta al volver.
fn todo() -> &'static mut Todo {
    // SEGURIDAD: véase `Solo`.
    unsafe { &mut *TODO.0.get() }
}

/// Enciende la cámara; con `alta`, para registrar una cara. 0: encendida; -1: no hay; -2: la usa otro programa; -3: no va.
#[unsafe(no_mangle)]
extern "C" fn ru_cara_abre(alta: i32) -> i32 {
    let t = todo();
    (t.ojo, t.cara, t.alta) = (None, None, None);
    if alta != 0 {
        let Some(m) = Memoria::nueva(MUESTRAS * N) else { return -3 };
        t.alta = Some((Alta::default(), m));
    }
    match Ojo::abre() {
        Ok(o) => { t.ojo = Some(o); 0 }
        Err(Nada::SinCamara) => -1,
        Err(Nada::Ocupada) => -2,
        Err(Nada::Falla) => -3,
    }
}
#[unsafe(no_mangle)]
extern "C" fn ru_cara_cierra() {
    let t = todo();
    (t.ojo, t.cara, t.alta) = (None, None, None);
}
/// Mira si hay otra imagen: 0 no; 1 sí; y además 2 si se ve una cara y 4 si ha parpadeado hace poco. -1: la cámara ya no está.
#[unsafe(no_mangle)]
extern "C" fn ru_cara_mira(ms: u64) -> i32 {
    let t = todo();
    let Some(o) = &mut t.ojo else { return -1 };
    match o.mira(ms) {
        Err(_) => -1,
        Ok(None) => 0,
        Ok(Some(c)) => { t.cara = c; 1 | (c.is_some() as i32) << 1 | (o.ha_parpadeado(ms) as i32) << 2 }
    }
}
/// La descripción de la cara que se acaba de ver; en `n`, lo que mide. Vale hasta la siguiente llamada.
///
/// # Safety
/// En `n` se puede escribir.
#[unsafe(no_mangle)]
unsafe extern "C" fn ru_cara_rasgos(n: *mut i64) -> *const u8 {
    let Some(o) = &todo().ojo else { return core::ptr::null() };
    // SEGURIDAD: lo asegura quien llama.
    unsafe { *n = N as i64 };
    o.rasgos().as_ptr()
}
/// Al registrar, apunta la cara que se acaba de ver si hace falta. 0 apuntada, 1 esperar, 2 ponerse en medio, 3 acercarse, 4 alejarse,
/// 5 no es la misma cara; y por 16, cuántas van.
#[unsafe(no_mangle)]
extern "C" fn ru_cara_apunta(ms: u64) -> i32 {
    let t = todo();
    let (Some(o), Some((a, m))) = (&t.ojo, &mut t.alta) else { return 1 };
    let (w, h) = o.medida();
    let p = t.cara.map_or(Paso::Espera, |c| a.mira(&c, w, h, o.rasgos(), m, ms));
    let p = match p { Paso::Vale => 0, Paso::Espera => 1, Paso::Centrate => 2, Paso::Acercate => 3, Paso::Alejate => 4, Paso::OtraCara => 5 };
    p | (a.cuantas() as i32) << 4
}
/// Lo apuntado al registrar; en `n`, lo que mide.
///
/// # Safety
/// En `n` se puede escribir.
#[unsafe(no_mangle)]
unsafe extern "C" fn ru_cara_apuntadas(n: *mut i64) -> *const u8 {
    let Some((a, m)) = &todo().alta else { return core::ptr::null() };
    // SEGURIDAD: lo asegura quien llama.
    unsafe { *n = (a.cuantas() * N) as i64 };
    m.as_ptr()
}
/// Cuántas hacen falta.
#[unsafe(no_mangle)]
extern "C" fn ru_cara_faltan() -> i32 { MUESTRAS as i32 }
/// Los puntos que hay de un ojo al otro y lo clara que es la cara, para el diagnóstico.
#[unsafe(no_mangle)]
extern "C" fn ru_cara_datos() -> i32 { todo().cara.map_or(0, |c| c.entre_ojos() << 16 | c.nota.clamp(0, 0xFFFF)) }
/// Dibuja lo que se ve en un rectángulo de la ventana (`px`, de `w` por `h`). 0: todavía no hay imagen.
///
/// # Safety
/// `px` es una imagen de `w` por `h` puntos que nadie más usa mientras tanto.
#[unsafe(no_mangle)]
unsafe extern "C" fn ru_cara_dibuja(px: *mut u32, w: i32, h: i32, x: i32, y: i32, a: i32, b: i32, color: u32) -> i32 {
    let (Some(o), Ok(w), Ok(h)) = (&todo().ojo, usize::try_from(w), usize::try_from(h)) else { return 0 };
    let [Ok(x), Ok(y), Ok(a), Ok(b)] = [x, y, a, b].map(usize::try_from) else { return 0 };
    if px.is_null() || w > 16384 || h > 16384 || x + a > w || y + b > h {
        return 0;
    }
    // SEGURIDAD: lo asegura quien llama.
    let p = unsafe { core::slice::from_raw_parts_mut(px, w * h) };
    o.dibuja(p, w, Hueco { x, y, w: a, h: b }, color) as i32
}
