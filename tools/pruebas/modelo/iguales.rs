// Va dentro de tools/pruebas/modelo/intel.sh: lo que se calcula con las instrucciones de Intel sale igual que hecho a mano, con
// todas las formas de comprimir los pesos. Devuelve cuantas veces no.
use alloc::vec::Vec;
use ru_modelo::pesos::{a_tramos, por, por4, por_a_mano, por_tramos, por_tramos_a_mano, Entrada, Tipo, TRAMO};
#[unsafe(no_mangle)]
pub extern "C" fn iguales() -> i32 {
    let (mut s, mut mal) = (88172645463325252u64, 0);
    let mut azar = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 20) as u32 };
    for t in [Tipo::Q4, Tipo::Q8, Tipo::Q4K, Tipo::Q5K, Tipo::Q6K, Tipo::Mx4] {
        for vuelta in 0..400 {
            let n = 256 * (1 + vuelta % 7);
            let mut b: Vec<u8> = (0..t.bytes(n)).map(|_| azar() as u8).collect();
            for c in b.chunks_exact_mut(t.bloque().1) {
                let mut h = || ((0x1500 + azar() % 0x2700) as u16).to_le_bytes();
                match t { Tipo::Mx4 => c[0] = 110 + h()[0] % 16, Tipo::Q6K => c[208..].copy_from_slice(&h()), Tipo::Q4K | Tipo::Q5K => { c[..2].copy_from_slice(&h()); c[2..4].copy_from_slice(&h()) } _ => c[..2].copy_from_slice(&h()) }
                // de vez en cuando, los numeros mas grandes que puede haber
                if vuelta % 5 == 0 { let k = c.len(); if t == Tipo::Mx4 { c[1..].fill(0xFF) } else if t == Tipo::Q6K { c[..208].fill(0xFF); c[192..208].fill(0x81) } else if t.bloque().0 == 256 { c[4..k].fill(0xFF) } else { c[2..k].fill(if t == Tipo::Q8 { 0x81 } else { 0 }) } }
            }
            let e: Vec<Entrada> = (0..4).map(|j| { let mut e = Entrada::default(); let x: Vec<f32> = (0..n).map(|_| if vuelta % 5 == 0 { -1.0 } else { azar() as f32 / 1e9 - 2.0 + j as f32 }).collect(); e.pon(&x); e }).collect();
            let r = por4(t, &b, [&e[0], &e[1], &e[2], &e[3]]);
            for (r, e) in r.iter().zip(&e) {
                let (m, u) = (por_a_mano(t, &b, e), por(t, &b, e)); let talla = e.escala.iter().sum::<f32>() * 200000.0;
                if (m - u).abs() > talla * 1e-5 || *r != u || t.bloque().0 == 32 && m != u { mal += 1 }   // los de bloques de 32, iguales hasta el ultimo bit: asi se puede comparar lo que dicen
            }
        }
    }
    // lo recordado, igual hasta el ultimo bit
    for n in [2usize, 8, 16, 24, 30, 32, 64, 100, 128] { for v in 0..50 {
        let (mut q, mut e) = ([const { Vec::new() }; 2], [const { Vec::new() }; 2]);
        for i in 0..2 { let x: Vec<f32> = (0..n).map(|k| if v == 0 { [-1.0, 1.0][(k + i) % 2] } else { azar() as f32 / 1e9 - 2.0 }).collect(); q[i] = alloc::vec![0; n]; e[i] = alloc::vec![0.0; n.div_ceil(TRAMO)]; a_tramos(&x, &mut q[i], &mut e[i]); }
        if por_tramos(&q[0], &e[0], &q[1], &e[1]) != por_tramos_a_mano(&q[0], &e[0], &q[1], &e[1]) { mal += 1 }
    } }
    mal
}
