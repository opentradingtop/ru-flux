//! Las cámaras como las ven los programas de Linux (Polen): `/dev/video0`... Las preguntas y respuestas están en `rust/usb/v4l2.rs`; las
//! esperas las hace `kernel/polen/ipc.c`. Las imágenes van por memoria que comparten el programa y el núcleo, en varios sitios: el
//! programa entrega los vacíos y recoge los llenos.
use super::camara::{busca, todas, Camara, Rodaje};
use crate::aparatos::{Caja, Comun};
use crate::c::{self, E_AGAIN, E_BUSY, E_FAULT, E_INVAL, E_IO, E_NOENT, E_NOTTY};
use crate::cerrojo::Turno;
use core::ffi::{c_char, c_void, CStr};
use core::fmt::Write;
use core::ptr::NonNull;
use ru_comun::Cadena;
use ru_usb::v4l2::{self, orden, Cola, Papel};
use ru_usb::video::Tamano;
use ru_usb::Fallo;

const E_NODEV: i64 = -19;

/// Memoria de Polen que el programa puede poner en la suya. Sigue viva mientras la tenga puesta, aunque aquí se suelte.
struct Sitios(NonNull<c_void>);
// SEGURIDAD: lleva su propia cuenta de usos, que se toca con el cerrojo del núcleo.
unsafe impl Send for Sitios {}
impl Sitios {
    fn nuevos(n: usize) -> Option<Sitios> {
        // SEGURIDAD: devuelve un nodo nuestro, o nada.
        NonNull::new(unsafe { c::lx_mem_nueva(n as u64) }).map(Sitios)
    }
    fn pon(&self, i: usize, b: &[u8]) -> bool {
        // SEGURIDAD: `b` son `len` bytes; lo que no cabe en el nodo no se escribe.
        unsafe { c::lx_mem_pon(self.0.as_ptr(), i as u64, b.as_ptr().cast(), b.len() as u64) == b.len() as i64 }
    }
}
impl Drop for Sitios {
    // SEGURIDAD: se suelta una vez.
    fn drop(&mut self) { unsafe { c::lx_mem_suelta(self.0.as_ptr()) } }
}
/// Una cámara abierta por un programa. Encendida, solo mientras pide imágenes.
struct Puerta { cam: Comun<Camara>, d: Turno<Dentro> }
struct Dentro { rodaje: Option<Rodaje>, dada: u64, t: Tamano, ritmo: u32, sitios: Option<Sitios>, cuantos: usize, cada: usize, cola: Cola }

fn trae(a: &mut [u8], de: u64) -> bool {
    // SEGURIDAD: `a` es nuestro; `cin` comprueba que lo otro es del programa.
    unsafe { c::cin(a.as_mut_ptr().cast(), de, a.len() as u64) == 0 }
}
/// SEGURIDAD: `o` viene de `v4l_abre` y no se ha soltado.
unsafe fn la<'a>(o: *mut c_void) -> &'a Puerta { unsafe { &*o.cast::<Puerta>() } }

#[unsafe(no_mangle)]
extern "C" fn v4l_cambios() -> u32 { super::camara::cambios() }
/// Los nombres de las que hay, en `o` (sitio para `n`).
#[unsafe(no_mangle)]
extern "C" fn v4l_nombres(o: *mut [u8; 16], n: i32) -> i32 {
    let mut k = 0;
    todas(|s| if k < n {
        // SEGURIDAD: quien llama da sitio para `n`.
        unsafe { o.add(k as usize).write(s.nombre.relleno()) };
        k += 1;
    });
    k
}
#[unsafe(no_mangle)]
extern "C" fn v4l_abre(nombre: *const c_char, o: *mut *mut c_void) -> i64 {
    // SEGURIDAD: es el nombre del nodo, que acaba en cero.
    let Some(cam) = unsafe { CStr::from_ptr(nombre) }.to_str().ok().and_then(busca) else { return E_NOENT };
    let Some(t) = cam.tamanos().min_by_key(|t| t.ancho.abs_diff(640) as u32 + t.alto.abs_diff(480) as u32).copied() else { return E_NODEV };
    let d = Turno::nuevo(Dentro { rodaje: None, dada: 0, t, ritmo: t.ritmo(0).unwrap_or(333_333), sitios: None, cuantos: 0, cada: 0, cola: Cola::default() });
    // SEGURIDAD: quien llama da sitio para un puntero.
    unsafe { o.write((Caja::nueva(Puerta { cam, d }).para_siempre() as *const Puerta).cast_mut().cast()) };
    0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn v4l_suelta(o: *mut c_void) {
    // SEGURIDAD: es la última llamada con este puntero, que salió de `v4l_abre`. Al soltarla se apaga.
    drop(unsafe { Caja::<Puerta>::de_crudo(o.cast()) });
}
/// La memoria de los sitios, con un uso más para quien la pide; nula si no hay.
#[unsafe(no_mangle)]
unsafe extern "C" fn v4l_memoria(o: *mut c_void) -> *mut c_void {
    // SEGURIDAD: ver `la`; el nodo está vivo mientras se tiene el cerrojo.
    unsafe {
        la(o).d.coge().sitios.as_ref().map_or(core::ptr::null_mut(), |s| { c::node_ref(s.0.as_ptr()); s.0.as_ptr() })
    }
}
/// Lo que se puede hacer sin esperar, como en `poll`: 1 hay una imagen, 8 no va a haber ninguna.
#[unsafe(no_mangle)]
unsafe extern "C" fn v4l_mira(o: *mut c_void) -> u32 {
    // SEGURIDAD: ver `la`.
    let d = unsafe { la(o) }.d.coge();
    match &d.rodaje {
        Some(r) if r.num() != d.dada && d.cola.hay() => 0x41,
        Some(r) if !r.acabado() => 0,
        _ => 8,
    }
}
/// Una orden (`ioctl`). Da `E_AGAIN` si lo que se pide es una imagen y todavía no ha llegado.
#[unsafe(no_mangle)]
unsafe extern "C" fn v4l_ordena(o: *mut c_void, que: u32, a: u64) -> i64 {
    // SEGURIDAD: ver `la`.
    let p = unsafe { la(o) };
    let n = orden::medida(que);
    if que >> 8 & 0xFF != b'V' as u32 || n > v4l2::LARGO {
        return E_NOTTY;
    }
    let mut b = [0u8; v4l2::LARGO];
    let b = &mut b[..n];
    if !trae(b, a) {
        return E_FAULT;
    }
    let r = p.atiende(que, &mut Papel(b));
    // SEGURIDAD: `cout` comprueba que esa memoria es del programa.
    if r >= 0 && orden::responde(que) && unsafe { c::cout(a, b.as_ptr().cast(), n as u64) } != 0 { E_FAULT } else { r }
}
impl Puerta {
    fn atiende(&self, que: u32, p: &mut Papel) -> i64 {
        let cam = &self.cam;
        let si = |b: bool| if b { 0 } else { E_INVAL };
        let mut d = self.d.coge();
        let d = &mut *d;
        match que {
            orden::QUE_SABE => {
                let mut donde = Cadena::<32>::nueva();
                let _ = write!(donde, "usb-ruflux-{}", cam.ap.num);
                v4l2::que_sabe(p, cam.producto.texto(), donde.texto());
                0
            }
            orden::FORMATOS => si(v4l2::formatos(p, cam.tamanos())),
            orden::TAMANOS => si(v4l2::tamanos(p, cam.tamanos())),
            orden::RITMOS => si(v4l2::ritmos(p, cam.tamanos())),
            orden::DI_FORMATO => { let bien = p.lee(0) == 1; if bien { v4l2::pon_formato(p, &d.t) } si(bien) }
            orden::PRUEBA_FORMATO | orden::PON_FORMATO => {
                let Some(t) = v4l2::elige(p, cam.tamanos()) else { return E_INVAL };
                if que == orden::PON_FORMATO {
                    if d.sitios.is_some() { return E_BUSY }
                    (d.t, d.ritmo) = (t, t.ritmo(d.ritmo).unwrap_or(d.ritmo));
                }
                v4l2::pon_formato(p, &t);
                0
            }
            orden::DI_RITMO => si(v4l2::pon_ritmo(p, d.ritmo)),
            orden::PON_RITMO => {
                if d.rodaje.is_some() { return E_BUSY }
                match v4l2::ritmo(p) { 0 => {} r => d.ritmo = d.t.ritmo(r).unwrap_or(d.ritmo) }
                si(v4l2::pon_ritmo(p, d.ritmo))
            }
            orden::ENTRADAS => si(v4l2::entrada(p)),
            orden::DI_ENTRADA => { p.pon(0, 0); 0 }
            orden::PON_ENTRADA => si(p.lee(0) == 0),
            orden::PIDE_MEMORIA => {
                if d.rodaje.is_some() { return E_BUSY }
                let Some(n) = v4l2::pide_memoria(p) else { return E_INVAL };
                d.cola.vacia();
                d.sitios = None;
                d.cada = d.t.tope().next_multiple_of(4096);
                d.cuantos = n;
                if n != 0 {
                    d.sitios = Sitios::nuevos(n * d.cada);
                    if d.sitios.is_none() { d.cuantos = 0; return -12 }
                }
                0
            }
            orden::DI_SITIO => { let Some(i) = v4l2::sitio(p, d.cuantos) else { return E_INVAL }; v4l2::pon_sitio(p, i, d.cada, d.cola.tiene(i), None); 0 }
            orden::ENTREGA => {
                let Some(i) = v4l2::sitio(p, d.cuantos).filter(|_| v4l2::de_memoria(p)) else { return E_INVAL };
                if !d.cola.mete(i) { return E_INVAL }
                v4l2::pon_sitio(p, i, d.cada, true, None);
                0
            }
            orden::RECOGE => {
                let (Some(r), Some(s)) = (&d.rodaje, &d.sitios) else { return E_INVAL };
                if !v4l2::de_memoria(p) { return E_INVAL }
                if r.num() == d.dada { return if r.acabado() { E_NODEV } else { E_AGAIN } }
                let Some(i) = d.cola.saca() else { return E_AGAIN };
                let (n, num, bien) = r.ultima(|b, num| (b.len(), num, s.pon(i * d.cada, b)));
                d.dada = num;
                if !bien { d.cola.mete(i); return E_IO }
                // SEGURIDAD: sin punteros.
                v4l2::pon_sitio(p, i, d.cada, false, Some((n, num as u32, unsafe { c::lx_ns() } / 1000)));
                0
            }
            orden::EMPIEZA => {
                if d.rodaje.is_some() { return 0 }
                if d.sitios.is_none() || p.lee(0) != 1 { return E_INVAL }
                match Rodaje::empieza(cam, d.t.formato, d.t.ancho, d.t.alto, d.ritmo) {
                    Ok(r) => { d.ritmo = r.trato().ritmo; (d.rodaje, d.dada) = (Some(r), 0); 0 }
                    Err(Fallo::Parado) => E_BUSY,
                    Err(Fallo::Ido) => E_NODEV,
                    Err(_) => E_IO,
                }
            }
            orden::PARA => { d.rodaje = None; d.cola.vacia(); 0 }
            _ => E_NOTTY,
        }
    }
}
