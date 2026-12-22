//! Las piezas, dibujadas por el propio sistema a cualquier tamaño y con bordes suaves. Cada una son unas pocas figuras en un
//! cuadro de 100 por 100: se mide la distancia de cada punto a la figura, y de ahí salen el relleno, el borde y la sombra.
use alloc::vec::Vec;

#[derive(Clone)]
enum Figura {
    /// centro y radio
    Bola(f32, f32, f32),
    /// caja con esquinas redondas: de x a x, de y a y
    Caja(f32, f32, f32, f32, f32),
    Poligono(Vec<(f32, f32)>),
    /// una línea con grueso
    Trazo(f32, f32, f32, f32, f32),
}
use Figura::*;

pub fn raiz(v: f32) -> f32 {
    if v <= 0.0 { return 0.0; }
    let mut r = f32::from_bits((v.to_bits() >> 1) + 0x1FBD_1DF5);
    r = 0.5 * (r + v / r);
    0.5 * (r + v / r)
}
fn a_segmento(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy, px, py) = (b.0 - a.0, b.1 - a.1, x - a.0, y - a.1);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    let (ex, ey) = (px - t * dx, py - t * dy);
    ex * ex + ey * ey
}
impl Figura {
    /// Distancia al borde: negativa por dentro.
    fn a(&self, x: f32, y: f32) -> f32 {
        match self {
            Bola(cx, cy, r) => raiz((x - cx) * (x - cx) + (y - cy) * (y - cy)) - r,
            Caja(x0, x1, y0, y1, r) => {
                let qx = (x - (x0 + x1) / 2.0).max((x0 + x1) / 2.0 - x) - (x1 - x0) / 2.0 + r;
                let qy = (y - (y0 + y1) / 2.0).max((y0 + y1) / 2.0 - y) - (y1 - y0) / 2.0 + r;
                raiz(qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)) + qx.max(qy).min(0.0) - r
            }
            Trazo(x0, y0, x1, y1, r) => raiz(a_segmento(x, y, (*x0, *y0), (*x1, *y1))) - r,
            Poligono(p) => a_poligono(p, x, y),
        }
    }
}
/// Distancia de un punto al borde de un polígono, negativa por dentro. Para dibujar las flechas del tablero.
pub fn a_poligono(p: &[(f32, f32)], x: f32, y: f32) -> f32 {
    let (mut d, mut dentro) = (f32::MAX, false);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        d = d.min(a_segmento(x, y, a, b));
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { dentro = !dentro; }
    }
    if dentro { -raiz(d) } else { raiz(d) }
}
/// Redondea un polígono cortando sus esquinas varias veces.
fn suave(p: &[(f32, f32)], veces: usize) -> Figura {
    let mut v = p.to_vec();
    for _ in 0..veces {
        v = (0..v.len()).flat_map(|i| { let (a, b) = (v[i], v[(i + 1) % v.len()]); [(a.0 * 0.75 + b.0 * 0.25, a.1 * 0.75 + b.1 * 0.25), (a.0 * 0.25 + b.0 * 0.75, a.1 * 0.25 + b.1 * 0.75)] }).collect();
    }
    Poligono(v)
}
/// La silueta y, encima, los detalles.
fn figuras(p: u8) -> (Vec<Figura>, Vec<Figura>) {
    let pie = Caja(22.0, 78.0, 80.0, 90.0, 4.0);
    let raya = |y: f32, m: f32| Trazo(50.0 - m, y, 50.0 + m, y, 1.3);
    match p | 32 {
        b'p' => ([Caja(26.0, 74.0, 80.0, 90.0, 4.0), suave(&[(30.0, 84.0), (42.0, 72.0), (45.0, 46.0), (55.0, 46.0), (58.0, 72.0), (70.0, 84.0)], 2), Caja(35.0, 65.0, 50.0, 57.0, 3.0), Bola(50.0, 37.0, 14.0)].into(), [raya(80.0, 18.0)].into()),
        b'r' => ([pie, Caja(29.0, 71.0, 72.0, 82.0, 3.0), Poligono([(34.0, 74.0), (37.0, 38.0), (63.0, 38.0), (66.0, 74.0)].into()), Caja(27.0, 73.0, 27.0, 41.0, 2.0), Caja(27.0, 38.0, 17.0, 32.0, 2.0), Caja(44.5, 55.5, 17.0, 32.0, 2.0), Caja(62.0, 73.0, 17.0, 32.0, 2.0)].into(), [raya(80.5, 21.0), raya(72.0, 15.0), raya(41.0, 13.0)].into()),
        b'n' => ([pie, suave(&[(28.0, 84.0), (74.0, 84.0), (78.0, 62.0), (74.0, 40.0), (64.0, 25.0), (54.0, 20.0), (52.0, 8.0), (43.0, 18.0), (36.0, 25.0), (29.0, 38.0), (17.0, 54.0), (22.0, 64.0), (32.0, 62.0), (41.0, 55.0), (52.0, 54.0), (47.0, 64.0), (34.0, 72.0)], 2)].into(),
            [Bola(41.0, 34.0, 2.8), Bola(25.5, 55.0, 1.8), raya(80.5, 22.0), Trazo(58.0, 30.0, 66.0, 44.0, 1.3), Trazo(66.0, 44.0, 68.0, 62.0, 1.3)].into()),
        b'b' => ([pie, suave(&[(28.0, 84.0), (42.0, 74.0), (45.0, 54.0), (55.0, 54.0), (58.0, 74.0), (72.0, 84.0)], 2), Caja(34.0, 66.0, 58.0, 65.0, 3.0), suave(&[(50.0, 10.0), (72.0, 38.0), (64.0, 62.0), (36.0, 62.0), (28.0, 38.0)], 3), Bola(50.0, 15.0, 5.0)].into(), [raya(80.5, 20.0), raya(58.0, 13.0), Trazo(50.0, 30.0, 50.0, 47.0, 1.8), Trazo(42.5, 37.5, 57.5, 37.5, 1.8)].into()),
        b'q' => ([pie, Poligono([(29.0, 82.0), (71.0, 82.0), (86.0, 34.0), (69.5, 57.0), (68.5, 26.0), (55.5, 54.0), (50.0, 20.0), (44.5, 54.0), (31.5, 26.0), (30.5, 57.0), (14.0, 34.0)].into()), Bola(13.5, 31.0, 5.2), Bola(31.0, 22.0, 5.2), Bola(50.0, 16.0, 5.6), Bola(69.0, 22.0, 5.2), Bola(86.5, 31.0, 5.2)].into(), [raya(80.5, 21.0), raya(70.5, 22.0)].into()),
        _ => ([pie, suave(&[(28.0, 84.0), (72.0, 84.0), (92.0, 56.0), (80.0, 34.0), (60.0, 36.0), (50.0, 52.0), (40.0, 36.0), (20.0, 34.0), (8.0, 56.0)], 3), suave(&[(50.0, 24.0), (62.0, 40.0), (54.0, 62.0), (46.0, 62.0), (38.0, 40.0)], 2), Caja(46.5, 53.5, 7.0, 34.0, 1.5), Caja(39.5, 60.5, 13.5, 20.5, 1.5)].into(), [raya(80.5, 21.0), raya(71.0, 20.0), Trazo(50.0, 50.0, 50.0, 66.0, 1.3)].into()),
    }
}
fn mezcla(a: u32, b: u32, t: f32) -> u32 {
    let k = (t.clamp(0.0, 1.0) * 256.0) as u32;
    let c = |s: u32| (((a >> s & 255) * (256 - k) + (b >> s & 255) * k) >> 8) << s;
    c(16) | c(8) | c(0)
}
/// La pieza `p` (su letra; en mayúscula, blanca) en un cuadro de `lado` puntos. En cada punto, el color y arriba cuánto tapa.
pub fn dibuja(p: u8, lado: usize) -> Vec<u32> {
    let (sil, det) = figuras(p);
    let (claro, oscuro, borde, raya) = if p.is_ascii_uppercase() { (0xFFFFFF, 0xE9DCC6, 0x1C130A, 0x6B5A48) } else { (0x4A3728, 0x17110B, 0xFFD28A, 0xE8B870) };
    let (u, mut o) = (100.0 / lado.max(1) as f32, Vec::with_capacity(lado * lado));
    let ancho = 2.6f32.max(u * 0.9); // el borde, al menos de un punto
    for j in 0..lado {
        for i in 0..lado {
            let (x, y) = ((i as f32 + 0.5) * u, (j as f32 + 0.5) * u);
            let d = sil.iter().map(|f| f.a(x, y)).fold(f32::MAX, f32::min);
            let tapa = |d: f32| (0.5 - d / u).clamp(0.0, 1.0);
            let fuera = tapa(d - ancho);
            // la sombra, algo más abajo
            let s = if fuera >= 1.0 { 0.0 } else { 0.38 * (1.0 - sil.iter().map(|f| f.a(x, y - 3.5)).fold(f32::MAX, f32::min) / 6.5).clamp(0.0, 1.0) };
            let mut c = mezcla(claro, oscuro, (y - 15.0) / 75.0);
            let k = det.iter().map(|f| f.a(x, y)).fold(f32::MAX, f32::min);
            c = mezcla(c, raya, tapa(k));
            c = mezcla(borde, c, tapa(d));
            let a = fuera + (1.0 - fuera) * s;
            o.push(((a * 255.0) as u32) << 24 | if a > 0.0 { mezcla(0, c, fuera / a) } else { 0 });
        }
    }
    o
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn todas_caben_y_se_distinguen() {
        let tapado = |p: u8| dibuja(p, 64).iter().map(|c| (c >> 24 > 200) as usize).sum::<usize>();
        for p in *b"PRNBQKprnbqk" {
            let d = dibuja(p, 64);
            assert_eq!(d.len(), 64 * 64);
            assert!((900..2600).contains(&tapado(p)), "{} {}", p as char, tapado(p));
            // no toca los bordes del cuadro
            assert!((0..64).all(|i| [d[i], d[i * 64], d[i * 64 + 63]].iter().all(|c| c >> 24 < 128)), "{}", p as char);
        }
        // todas menos el caballo son iguales por los dos lados
        for p in *b"PRBQK" {
            let d = dibuja(p, 64);
            assert!((0..64 * 64).all(|i| { let (a, b) = (d[i] >> 24, d[i / 64 * 64 + 63 - i % 64] >> 24); a.abs_diff(b) <= 3 }), "{}", p as char);
        }
        assert!(dibuja(b'k', 0).is_empty() && dibuja(b'k', 1).len() == 1);
    }
}
