//! El canal de datos del iPhone (usbmux). El núcleo solo pone los dos canales al alcance de un programa (`/rd/bin/iphone`), que
//! lleva el protocolo, el emparejamiento y la sesión. Ver `docs/IPHONE.md`.
use super::{Aparato, Canal};
use crate::aparatos::{a_usuario, de_usuario, Comun, Dma};
use crate::c;
use crate::cerrojo::Turno;
use crate::entrada::ahora;
use crate::registro;
use crate::tareas::msleep;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

struct Mux { va: Canal, viene: Canal, sale: Dma, entra: Dma, pedido: bool, vez: u32, ap: Comun<Aparato> }
static MUX: Turno<Option<Mux>> = Turno::nuevo(None);
const ENTRA: usize = 16384;
const SALE: usize = 32768;

pub fn llega(ap: &Comun<Aparato>, c: (Canal, Canal)) {
    static VEZ: AtomicU32 = AtomicU32::new(0);
    let vez = VEZ.fetch_add(1, Relaxed) + 1;
    let antes = MUX.coge().replace(Mux { va: c.0, viene: c.1, sale: Dma::nueva(SALE), entra: Dma::nueva(ENTRA), pedido: false, vez, ap: ap.clone() });
    drop(antes);
    registro!("iphone: usbmux listo (conexion {})", vez);
}
pub fn retira(num: u32) {
    let m = MUX.coge().take_if(|m| m.ap.num == num);
    drop(m);
}

/// 0: número de conexión del iPhone enchufado (0 si no hay); 1: escribir un paquete; 2: leer, esperando como mucho `ms`.
/// `p` es del programa, de `n` bytes.
#[unsafe(no_mangle)]
extern "C" fn imux_sys(que: i64, p: *mut u8, n: i64, ms: i64) -> i64 {
    let hasta = ahora().saturating_add(ms.max(0) as u64);
    loop {
        {
            let mut m = MUX.coge();
            let Some(m) = m.as_mut().filter(|m| !m.ap.ido()) else { return if que == 0 { 0 } else { -1 } };
            match que {
                0 => return m.vez as i64,
                1 => {
                    let Some(n) = usize::try_from(n).ok().filter(|n| *n <= SALE) else { return c::E_INVAL };
                    if !de_usuario(m.sale.bytes(n), p) {
                        return c::E_INVAL;
                    }
                    let f = m.sale.fisica();
                    let mut r = m.ap.mueve(&m.va, f, n, 3000);
                    if r.is_ok() && n.is_multiple_of(m.va.punto().paquete as usize) {
                        r = m.ap.mueve(&m.va, f, 0, 3000); // un paquete vacío: aquí acaba
                    }
                    if r.is_err() {
                        m.ap.reanuda(&m.va);
                    }
                    return if r.is_ok() { n as i64 } else { -1 };
                }
                2 => {
                    if n < ENTRA as i64 {
                        return c::E_INVAL;
                    }
                    if !m.pedido {
                        if m.viene.pide(m.entra.fisica(), ENTRA).is_err() {
                            return -1;
                        }
                        m.pedido = true;
                    }
                    if let Some(r) = m.viene.mira() {
                        m.pedido = false;
                        return match r {
                            Ok(k) => if a_usuario(p, m.entra.bytes(k)) { k as i64 } else { c::E_INVAL },
                            Err(_) => { m.ap.reanuda(&m.viene); -1 }
                        };
                    }
                }
                _ => return c::E_INVAL,
            }
        }
        if ahora() >= hasta {
            return 0; // lo pedido sigue en marcha para la próxima vez
        }
        msleep(1);
    }
}
