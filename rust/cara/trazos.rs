//! Los trazos de una imagen: en cada casilla de 4 por 4 puntos, cuánto borde hay en cada una de ocho direcciones, comparado con lo que hay
//! alrededor. Así una cara es casi igual con mucha luz, con poca o con la luz de lado.
use crate::imagen::Gris;

pub const CASILLA: usize = 4;
pub const RUMBOS: usize = 8;
/// Lo que hay que tener aparte para una imagen de `w` por `h`, en casillas y rumbos.
pub const fn sitio(w: usize, h: usize) -> usize { w / CASILLA * (h / CASILLA) * RUMBOS }

/// Los trazos de `g` en `o`, de 0 a 255, por filas de casillas. `b`: para las cuentas. Los dos miden `sitio`.
pub fn trazos(g: Gris, b: &mut [i32], o: &mut [i16]) -> bool {
    let (w, h) = (g.ancho() as usize / CASILLA, g.alto() as usize / CASILLA);
    let n = w * h * RUMBOS;
    if b.len() < n || o.len() < n || w < 3 || h < 3 {
        return false;
    }
    let (b, o) = (&mut b[..n], &mut o[..n]);
    b.fill(0);
    for y in 0..h * CASILLA {
        // cada punto cuenta para las cuatro casillas más cercanas, en octavos
        let (cy, ky) = reparte(y);
        let (arriba, fila, abajo) = (g.fila(y.saturating_sub(1)), g.fila(y), g.fila((y + 1).min(g.alto() as usize - 1)));
        for x in 1..(w * CASILLA).min(fila.len() - 1) {
            let (gx, gy) = (fila[x + 1] as i32 - fila[x - 1] as i32, abajo[x] as i32 - arriba[x] as i32);
            if gx | gy == 0 {
                continue;
            }
            let (m, k, oct) = rumbo(gx, gy);
            let (cx, kx) = reparte(x);
            let (recto, sesgo) = (m * (16 - k), m * k); // entre el rumbo recto y el de 45 grados
            let (ra, rb) = oct;
            for (j, ky) in [(cy, 8 - ky), (cy + 1, ky)] {
                // las casillas van de -1 a h: la primera y la última solo reciben lo suyo
                if j == 0 || j > h { continue }
                for (i, kx) in [(cx, 8 - kx), (cx + 1, kx)] {
                    if i == 0 || i > w { continue }
                    let c = ((j - 1) * w + i - 1) * RUMBOS;
                    b[c + ra] += recto * kx * ky >> 4;
                    b[c + rb] += sesgo * kx * ky >> 4;
                }
            }
        }
    }
    // lo que hay en cada casilla, y con las ocho de alrededor
    let fuerza = |b: &[i32], x: usize, y: usize| b[(y * w + x) * RUMBOS..][..RUMBOS].iter().map(|v| { let v = (*v >> 4) as u64; v * v }).sum::<u64>();
    for y in 0..h {
        let (ya, yb) = (y.saturating_sub(1), (y + 1).min(h - 1));
        // tres columnas que se van corriendo
        let col = |x: usize| (ya..=yb).map(|j| fuerza(b, x, j)).sum::<u64>();
        let (mut a, mut c, mut d) = (0, col(0), col(1));
        for x in 0..w {
            let n = (a + c + d).isqrt() as i32 + 1000;
            let i = (y * w + x) * RUMBOS;
            for k in 0..RUMBOS {
                o[i + k] = ((b[i + k] >> 4) * 600 / n).min(255) as i16;
            }
            (a, c, d) = (c, d, if x + 2 < w { col(x + 2) } else { 0 });
        }
    }
    true
}
/// A qué dos casillas va un punto (la primera, contada desde una antes) y cuántos octavos a la segunda.
fn reparte(x: usize) -> (usize, i32) {
    let t = x * 2 + 1 + CASILLA; // en medios puntos, desde el medio de la casilla de antes
    (t / (2 * CASILLA), (t % (2 * CASILLA)) as i32)
}
/// La fuerza de un borde, cuántos dieciseisavos hay del rumbo recto al de 45 grados, y cuáles son los dos.
fn rumbo(gx: i32, gy: i32) -> (i32, i32, (usize, usize)) {
    let (a, b) = (gx.abs(), gy.abs());
    let (m, n) = (a.max(b), a.min(b));
    let recto = if a >= b { if gx > 0 { 0 } else { 4 } } else if gy > 0 { 2 } else { 6 };
    let sesgo = match (gx > 0, gy > 0) { (true, true) => 1, (false, true) => 3, (false, false) => 5, (true, false) => 7 };
    (m + n * 3 / 8, n * 16 / m, (recto, sesgo))
}
/// Más pequeña, en el mismo sitio donde está: de `w` por `h` a `nw` por `nh`. No puede ser más grande.
pub fn encoge(p: &mut [u8], (w, h): (usize, usize), (nw, nh): (usize, usize)) -> bool {
    if nw == 0 || nh == 0 || nw > w || nh > h || p.len() < w * h || w > 4096 || h > 4096 {
        return false;
    }
    let (rx, ry) = ((w << 16) / nw, (h << 16) / nh);
    for y in 0..nh {
        let v = (y * ry + ry / 2).saturating_sub(1 << 15);
        let (j, ky) = ((v >> 16).min(h - 1), (v >> 8 & 255) as u32);
        let (f, g) = (j * w, (j + 1).min(h - 1) * w);
        for x in 0..nw {
            let u = (x * rx + rx / 2).saturating_sub(1 << 15);
            let (i, kx) = ((u >> 16).min(w - 1), (u >> 8 & 255) as u32);
            let k = (i + 1).min(w - 1);
            let (a, b) = (p[f + i] as u32 * (256 - kx) + p[f + k] as u32 * kx, p[g + i] as u32 * (256 - kx) + p[g + k] as u32 * kx);
            p[y * nw + x] = ((a * (256 - ky) + b * ky + (1 << 15)) >> 16) as u8;
        }
    }
    true
}
/// La suma de los productos de dos tiras iguales.
pub fn por(a: &[i16], b: &[i16]) -> i32 {
    a.iter().zip(b).fold(0i32, |s, (a, b)| s.wrapping_add(*a as i32 * *b as i32))
}
