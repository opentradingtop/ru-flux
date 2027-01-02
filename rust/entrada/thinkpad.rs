//! Las teclas especiales de los ThinkPad (Fn con F4 a F12: micrófono, brillo, radio, ajustes...). No las cuenta el teclado: avisa el
//! controlador del equipo (EC) con un número, y qué tecla es cada número lo dice el DSDT, la tabla ACPI de la BIOS. Allí hay un método
//! `_Qxx` por cada número, que llama a `MHKQ` con el código de la tecla (0x1001 a 0x1020). Aquí se buscan esas llamadas, sin ejecutar
//! nada: así vale para cada modelo y cada BIOS sin una lista escrita a mano.
//!
//! Lo que significa cada código es lo que cuenta la documentación de Linux (`admin-guide/laptops/thinkpad-acpi`).
use crate::{BAJA_VOL, SILENCIO, SUBE_VOL};

pub const BAJA_BRILLO: u8 = 0xB4;
pub const SUBE_BRILLO: u8 = 0xB5;
/// Las que no son de sonido ni de brillo. De `MICRO` a `NAVEGADOR`, seguidas: así las reparte `rust/ventanas`.
pub const MICRO: u8 = 0xBA;
pub const AJUSTES: u8 = 0xBB;
pub const BUSCAR: u8 = 0xBC;
pub const PROGRAMAS: u8 = 0xBD;
pub const ARCHIVOS: u8 = 0xBE;
pub const CALCULADORA: u8 = 0xBF;
pub const NAVEGADOR: u8 = 0xC0;
pub const CORREO: u8 = 0xC1;
pub const RADIO: u8 = 0xC2;
pub const PANTALLA: u8 = 0xC3;
/// El botón de encender. No lo dice el controlador: lo mira `kernel/acpi.c`.
pub const BOTON: u8 = 0xC4;

/// La tecla de un código de `MHKQ`; 0 si no es de las que se usan.
pub fn tecla(codigo: u16) -> u8 {
    match codigo {
        0x1005 => RADIO,
        0x1007 => PANTALLA,
        0x1010 => SUBE_BRILLO,
        0x1011 => BAJA_BRILLO,
        0x1015 => SUBE_VOL,
        0x1016 => BAJA_VOL,
        0x1017 => SILENCIO,
        0x101B => MICRO,
        0x101D => AJUSTES,
        0x101E => BUSCAR,
        0x101F => PROGRAMAS,
        0x1020 => ARCHIVOS,
        _ => 0,
    }
}

fn cifra(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
/// El largo de un bloque de AML (cuenta desde donde está escrito) y cuántos bytes ocupa.
fn largo(t: &[u8]) -> Option<(usize, usize)> {
    let b = *t.first()? as usize;
    let n = b >> 6;
    if n == 0 {
        return Some((b & 63, 1));
    }
    let resto = t.get(1..=n)?;
    Some((resto.iter().enumerate().fold(b & 15, |l, (i, x)| l | (*x as usize) << (4 + 8 * i)), n + 1))
}
/// Apunta en `en` el código de tecla de cada aviso del controlador que lo tenga. Devuelve cuántos ha encontrado.
pub fn avisos(tabla: &[u8], en: &mut [u16; 256]) -> usize {
    let mut n = 0;
    for i in 0..tabla.len() {
        if tabla[i] != 0x14 {
            continue; // un método empieza por 0x14, su largo y su nombre
        }
        let Some((l, k)) = largo(&tabla[i + 1..]) else { continue };
        let Some(cuerpo) = tabla.get(i + 1 + k..i + 1 + l) else { continue };
        let [b'_', b'Q', a, b, _, dentro @ ..] = cuerpo else { continue };
        let (Some(a), Some(b)) = (cifra(*a), cifra(*b)) else { continue };
        // MHKQ (0x10xx): el nombre y una palabra (0x0B)
        let codigo = dentro.windows(7).find(|v| v[..5] == *b"MHKQ\x0B" && v[6] == 0x10).map(|v| u16::from_le_bytes([v[5], v[6]]));
        let sitio = &mut en[(a << 4 | b) as usize];
        if let Some(c) = codigo && *sitio == 0 {
            *sitio = c;
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn metodo(nombre: &[u8; 4], dentro: &[u8], dos: bool) -> Vec<u8> {
        let l = 4 + 1 + dentro.len() + if dos { 2 } else { 1 };
        let mut v = vec![0x14];
        if dos { v.extend([0x40 | (l & 15) as u8, (l >> 4) as u8]) } else { v.push(l as u8) }
        v.extend(nombre);
        v.push(0);
        v.extend(dentro);
        v
    }
    #[test]
    fn busca_las_teclas() {
        let mut t = vec![0u8; 36];
        t.extend(metodo(b"_Q14", b"\xA0\x10HKEYMHKK\x01\x0B\x00\x80\\.HKEYMHKQ\x0B\x10\x10", false));
        t.extend(metodo(b"_Q15", &[&[0xA3; 70][..], b"MHKQ\x0B\x11\x10"].concat(), true));
        t.extend(metodo(b"_Q6A", b"HKEYMHKQ\x0B\x1B\x10", false));
        t.extend(metodo(b"_Q22", b"HKEYMHKQ\x0B\x01\x60", false)); // un aviso de la batería, no una tecla
        t.extend(metodo(b"_QZ1", b"HKEYMHKQ\x0B\x05\x10", false));
        t.extend(metodo(b"_Q14", b"HKEYMHKQ\x0B\x05\x10", false)); // repetido: vale el primero
        let mut en = [0; 256];
        assert_eq!(avisos(&t, &mut en), 3);
        assert_eq!((en[0x14], en[0x15], en[0x6A], en[0x22]), (0x1010, 0x1011, 0x101B, 0));
        assert_eq!((tecla(en[0x14]), tecla(en[0x15]), tecla(en[0x6A])), (SUBE_BRILLO, BAJA_BRILLO, MICRO));
        assert_eq!((tecla(0), tecla(0x1018), tecla(0x6001)), (0, 0, 0));
    }
    #[test]
    fn tablas_rotas() {
        // cortada por cualquier sitio, o con basura, no se sale de la tabla
        let t = metodo(b"_Q14", b"HKEYMHKQ\x0B\x10\x10", false);
        for n in 0..t.len() {
            assert_eq!(avisos(&t[..n], &mut [0; 256]), 0);
        }
        let mut x = 1u32;
        let b: Vec<u8> = (0..100_000).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); let r = (x >> 24) as u8; if r & 7 == 0 { 0x14 } else { r } }).collect();
        avisos(&b, &mut [0; 256]);
    }
}
