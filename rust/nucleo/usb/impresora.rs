//! Impresoras USB: la lista, con lo que cada una dice de sí misma, y el envío de datos tal cual.
use super::{Aparato, Canal};
use crate::aparatos::{a_usuario, de_usuario, Caja, Comun, Dma};
use crate::c;
use crate::cerrojo::Turno;
use crate::registro;
use core::fmt::Write;
use ru_comun::Cadena;
use ru_usb::descriptores::Impresora as Donde;
use ru_usb::{Fallo, Orden};

/// `zusbprn_t`
#[repr(C)]
#[derive(Clone, Copy)]
struct Info { id: [u8; 16], dice: [u8; 240] }
struct Impresora { num: u32, info: Info, d: Turno<(Canal, Dma)>, ap: Comun<Aparato> }
static LISTA: Turno<[Option<Comun<Impresora>>; 8]> = Turno::nuevo([const { None }; 8]);
const TROZO: usize = 16384;

pub fn llega(ap: &Comun<Aparato>, i: Donde, canal: Canal) {
    let mut r = Caja::nueva([0u8; 1024]);
    let mut info = Info { id: [0; 16], dice: [0; 240] };
    // los dos primeros bytes dicen cuánto mide el texto, contándose ellos
    if let Ok(n) = ap.pide(Orden::nueva(0xA1, 0, 0, (i.interfaz as u16) << 8 | i.alterna as u16), &mut r[..1023]) && n > 2 {
        let k = (u16::from_be_bytes([r[0], r[1]]) as usize).clamp(2, n) - 2;
        let k = k.min(info.dice.len() - 1);
        info.dice[..k].copy_from_slice(&r[2..2 + k]);
    }
    let mut id = Cadena::<16>::nueva();
    let _ = write!(id, "{:04x}:{:04x}", ap.id.0, ap.id.1);
    info.id[..id.texto().len()].copy_from_slice(id.texto().as_bytes());
    let dice = info.dice.split(|b| *b == 0).next().unwrap_or(&[]);
    registro!("usb: impresora {} {}", id.texto(), core::str::from_utf8(dice).unwrap_or("?"));
    let nueva = Comun::nuevo(Impresora { num: ap.num, info, d: Turno::nuevo((canal, Dma::nueva(TROZO))), ap: ap.clone() });
    if let Some(s) = LISTA.coge().iter_mut().find(|s| s.is_none()) {
        *s = Some(nueva);
    }
}
pub fn retira(num: u32) {
    let i = LISTA.coge().iter_mut().find(|i| i.as_ref().is_some_and(|i| i.num == num)).and_then(Option::take);
    drop(i); // ya sin el cerrojo: puede ser la última en soltar el aparato
}

/// `o` es del programa, para `max` fichas.
#[unsafe(no_mangle)]
extern "C" fn usbprn_list(o: *mut Info, max: i32) -> i32 {
    let fichas = { let t = LISTA.coge(); core::array::from_fn::<_, 8, _>(|i| t[i].as_ref().map(|i| i.info)) };
    let mut n = 0;
    for i in fichas.iter().flatten().take(max.max(0) as usize) {
        if !(a_usuario(o.wrapping_add(n).cast(), &i.id) && a_usuario(o.wrapping_add(n).cast::<u8>().wrapping_add(16), &i.dice)) {
            break;
        }
        n += 1;
    }
    n as i32
}
/// `datos` es del programa, de `n` bytes.
#[unsafe(no_mangle)]
extern "C" fn usbprn_write(cual: i32, datos: *const u8, n: i64) -> i64 {
    let Some(i) = usize::try_from(cual).ok().and_then(|k| LISTA.coge().iter().flatten().nth(k).cloned()) else { return c::E_NOENT };
    let n = n.max(0) as usize;
    let mut d = i.d.coge();
    let (canal, dma) = &mut *d;
    let mut hecho = 0;
    while hecho < n {
        let k = (n - hecho).min(TROZO);
        if !de_usuario(dma.bytes(k), datos.wrapping_add(hecho)) {
            return c::E_INVAL;
        }
        // sin papel, la impresora puede tardar mucho en aceptar más
        if let Err(e) = i.ap.mueve(canal, dma.fisica(), k, 90_000) {
            registro!("usb: la impresora no acepta los datos ({:?}, van {} bytes)", e, hecho);
            if e != Fallo::Ido {
                i.ap.reanuda(canal);
            }
            return if hecho != 0 { hecho as i64 } else { c::E_IO };
        }
        hecho += k;
    }
    hecho as i64
}
