//! Lo que Polen cuenta de la red a los programas de Linux. Las respuestas están en `rust/red`; aquí se mira cómo está la red y se copian.
use crate::aparatos::{a_usuario, de_usuario};
use crate::c::{self, E_FAULT};
use ru_red::{Ficha, Red};

fn ahora() -> Red {
    let mut z = c::Znet::default();
    // SEGURIDAD: solo rellena la ficha, que es nuestra y tiene su forma.
    if unsafe { c::net_info(&mut z) } != 0 {
        return Red::default();
    }
    let dir = |v: u32| v.to_ne_bytes(); // ya van en el orden del cable
    Red { ip: dir(z.ip), mascara: dir(z.mascara), puerta: dir(z.puerta), cable: z.cable != 0 }
}
/// Las órdenes `SIOC…` de un socket. `a`: lo que da el programa.
#[unsafe(no_mangle)]
extern "C" fn red_ordena(que: u32, a: u64) -> i64 {
    let (red, p) = (ahora(), a as *mut u8);
    if que == 0x8912 {
        // la lista de interfaces: cuánto cabe y dónde va
        let mut b = [0; 16];
        if !de_usuario(&mut b, p) {
            return E_FAULT;
        }
        let (cabe, donde) = (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as i32, u64::from_le_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]));
        let mut n = 0;
        for f in ru_red::lista(&red) {
            let l = f.len() as i32;
            if donde != 0 {
                if n + l > cabe {
                    break;
                }
                if !a_usuario((donde + n as u64) as *mut u8, &f) {
                    return E_FAULT;
                }
            }
            n += l;
        }
        return if a_usuario(p, &n.to_le_bytes()) { 0 } else { E_FAULT };
    }
    let mut f: Ficha = [0; 40];
    if !de_usuario(&mut f, p) {
        return E_FAULT;
    }
    match ru_red::ordena(que, &mut f, &red) {
        Err(e) => e,
        Ok(()) => if a_usuario(p, &f) { 0 } else { E_FAULT },
    }
}
/// Responde en `o` (sitio para `cabe`) a las `n` preguntas de netlink de `pet`.
#[unsafe(no_mangle)]
unsafe extern "C" fn red_enlace(pet: *const u8, n: u64, quien: u32, o: *mut u8, cabe: u64) -> u64 {
    // SEGURIDAD: las dos memorias son del núcleo, las acaba de pedir `ipc.c` y miden eso.
    let (pet, o) = unsafe { (core::slice::from_raw_parts(pet, n as usize), core::slice::from_raw_parts_mut(o, cabe as usize)) };
    ru_red::responde(pet, quien, &ahora(), o) as u64
}
/// Un socket de netlink se ata a una dirección: 0 o el fallo.
#[unsafe(no_mangle)]
unsafe extern "C" fn red_ata(b: *const u8, n: u64) -> i64 {
    // SEGURIDAD: como arriba.
    ru_red::ata(unsafe { core::slice::from_raw_parts(b, n as usize) }).map_or_else(|e| e, ru_red::se_apunta)
}
