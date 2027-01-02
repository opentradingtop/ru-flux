//! El teclado en Rust da lo mismo que el de C: todas las teclas, con todos los modificadores y en las dos distribuciones,
//! también después de cada acento; y los bytes PS/2, a millones y al azar.
use ru_entrada::*;
use ru_entrada::thinkpad::{MICRO, PANTALLA};
#[link(name = "entrada_c", kind = "static")]
unsafe extern "C" {
    safe fn c_letra(u: i32, m: i32, es: i32) -> u32;
    safe fn c_rueda(si: i32);
    fn c_byte(raton: i32, d: i32, o: *mut i32) -> i32;
}
#[test]
fn igual_que_en_c() {
    let mut t = Teclado::nuevo();
    for es in [0, 1] {
        let d = if es == 1 { Distribucion::Es } else { Distribucion::Us };
        for previa in [(0x04, 0), (0x2F, 0), (0x2F, 1), (0x34, 0), (0x34, 1)] {
            for m in 0..128u32 {
                for u in 0..=255u8 {
                    assert_eq!(c_letra(previa.0, previa.1 as i32, es), t.letra(previa.0 as u8, previa.1, d));
                    assert_eq!(c_letra(u as i32, m as i32, es), t.letra(u, m, d), "tecla {u:x} modos {m:x} es {es} tras {previa:?}");
                }
            }
        }
    }
    let mut n = 0x9E37_79B9_7F4A_7C15u64;
    for rueda in [false, true] {
        let mut p = Ps2::nuevo();
        p.con_rueda = rueda;
        c_rueda(rueda as i32);
        for _ in 0..2_000_000 {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            let (raton, b, mut o) = (n >> 40 & 1 != 0, (n >> 20) as u8, [0i32; 5]);
            // SEGURIDAD: escribe como mucho cinco enteros.
            let c = (unsafe { c_byte(raton as i32, b as i32, o.as_mut_ptr()) } != 0).then_some(o);
            let r = p.byte(raton, b).map(|s| match s {
                Suceso::Tecla { tecla, baja } => [1, tecla as i32, baja as i32, 0, 0],
                Suceso::Raton { dx, dy, botones, rueda } => [2, dx, dy, botones, rueda],
                // el modo dedo (panel Synaptics) no está en C ni se pone aquí: si saliera, la prueba fallaría
                Suceso::Dedo { .. } | Suceso::Paquete(_) | Suceso::Desliza { .. } | Suceso::Zoom(_) => [9, 0, 0, 0, 0],   // lo del panel, que en C no estaba
            }).filter(|r| !(r[0] == 1 && ((TOCA as i32..=SIGUIENTE as i32).contains(&r[1]) || (MICRO as i32..=PANTALLA as i32).contains(&r[1]))));   // ni las teclas de la música ni las de los programas
            assert_eq!(c.map(|mut c| { if c[0] == 1 { c[2] = (c[2] != 0) as i32 } c }), r, "raton {raton} byte {b:x}");
        }
    }
}
