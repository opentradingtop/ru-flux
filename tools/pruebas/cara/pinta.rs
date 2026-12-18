//! Lo que ve la cámara de mentira cuando hay alguien delante: caras dibujadas con cuentas (rust/cara/mentira.rs), que no son de nadie.
//!   pinta PERSONA viva|foto|nadie IMAGENES ARCHIVO      imágenes YUY2 de 640 por 480, una detrás de otra. Lo usa tools/cara_test.py
#[allow(dead_code)]
#[path = "../../../rust/cara/mentira.rs"]
mod mentira;
use mentira::*;
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [quien, como, cuantas, donde] = &a[..] else { panic!("pinta PERSONA viva|foto|nadie IMAGENES ARCHIVO") };
    let (p, n) = (persona(quien.parse().unwrap()), cuantas.parse::<usize>().unwrap());
    let (mut o, mut azar) = (std::io::BufWriter::new(std::fs::File::create(donde).unwrap()), Azar(7));
    for i in 0..n {
        // da la vuelta al llegar al final: lo que se mueve lo hace un número entero de veces
        let t = i as f32 / n as f32 * std::f32::consts::TAU;
        let ojos = if como == "viva" { match i % 40 { 20 => 0.45, 21..=23 => 0.0, 24 => 0.5, _ => 1.0 } } else { 1.0 };
        let k = if como == "foto" { 2.0 } else { 1.0 };
        let toma = Toma { x: 330.0 + t.sin() * 12.0 * k, y: 205.0 + (t * 2.0).cos() * 5.0 * k, d: 66.0 + (t * 2.0).sin() * 4.0, giro: t.sin() * 0.04 * k, lado: if como == "viva" { (t * 3.0).sin() * 0.2 } else { 0.0 },
            luz: (0.2, -0.35), ojos, s: azar.n(), ..Toma::default() };
        let g = fotograma((como != "nadie").then_some(&p), &toma);
        // un poco de color: la piel tira a rojo
        o.write_all(&g.chunks_exact(2).flat_map(|p| [p[0], 118, p[1], 138]).collect::<Vec<u8>>()).unwrap();
    }
}
