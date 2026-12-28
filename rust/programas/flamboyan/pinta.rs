//! Los colores y los dibujos de la ventana. Todo son trazos: nada de imágenes.
use ru_programa::{mezcla, Ventana};

/// Los de la flor del flamboyán.
pub const FUEGO: [u32; 3] = [0xC81E1E, 0xF4511E, 0xFFB300];
pub const NOCHE: [u32; 3] = [0x3B0764, 0x7C3AED, 0xDB2777];
pub const HOJA: u32 = 0x16A34A;
pub type Caja = (i32, i32, i32, i32);
pub fn dentro((x, y, w, h): Caja, px: i32, py: i32) -> bool { px >= x && px < x + w && py >= y && py < y + h }

/// Una franja de tres colores, de izquierda a derecha.
pub fn franja(v: &mut Ventana, (x, y, w, h): Caja, c: [u32; 3]) {
    let (px, vw, vh) = v.puntos();
    let (x0, x1, y0, y1) = (x.max(0) as usize, ((x + w).max(0) as usize).min(vw), y.max(0) as usize, ((y + h).max(0) as usize).min(vh));
    if x0 >= x1 || y0 >= y1 { return; }
    for i in x0..x1 { let k = ((i as i32 - x) * 510 / w.max(1)) as u32; px[y0 * vw + i] = if k < 255 { mezcla(c[0], c[1], k) } else { mezcla(c[1], c[2], (k - 255).min(255)) }; }
    for j in y0 + 1..y1 { px.copy_within(y0 * vw + x0..y0 * vw + x1, j * vw + x0); }
}
/// Mezcla un color con lo que ya hay (`k` de 0 a 255).
pub fn velo(v: &mut Ventana, (x, y, w, h): Caja, c: u32, k: u32) {
    let (px, vw, vh) = v.puntos();
    let (x0, x1, y0, y1) = (x.max(0) as usize, ((x + w).max(0) as usize).min(vw), y.max(0) as usize, ((y + h).max(0) as usize).min(vh));
    if x0 >= x1 { return; }
    for j in y0..y1 { for p in &mut px[j * vw + x0..j * vw + x1] { *p = mezcla(*p, c, k); } }
}
/// Una sombra suave alrededor de una caja con las esquinas de radio `r`: se apaga con la distancia al borde.
pub fn sombra(v: &mut Ventana, (x, y, w, h): Caja, r: i32) {
    const D: i32 = 9;
    let (px, vw, vh) = v.puntos();
    let y = y + 2;
    for j in (y - D).max(0)..(y + h + D).min(vh as i32) {
        let dy = (y + r - j).max(j - (y + h - 1 - r)).max(0);
        for i in (x - D).max(0)..(x + w + D).min(vw as i32) {
            if dy == 0 && i > x + 1 && i < x + w - 2 { continue; }
            let dx = (x + r - i).max(i - (x + w - 1 - r)).max(0);
            let d = (((dx * dx + dy * dy) as u32 * 256).isqrt() as i32 - r * 16).max(0);
            if d < D * 16 { let k = (D * 16 - d) as u32; let p = &mut px[j as usize * vw + i as usize]; *p = mezcla(*p, 0, k * k * 52 / (D * D * 256) as u32); }
        }
    }
}
/// Un panel que flota sobre la página.
pub fn panel(v: &mut Ventana, r: Caja, fondo: u32, borde: u32) { sombra(v, r, 10); v.cuadro(r, 10, fondo, fondo, Some(borde), (0, 100_000)); }

#[derive(Clone, Copy, PartialEq)]
pub enum Icono { Atras, Adelante, Recarga, Para, Casa, Escudo, Candado, Abierto, Estrella, EstrellaLlena, Baja, Menu, Mas, Equis, Lupa, Reloj, Mascara, Globo, Aviso, Flor, Sube, Abajo, Letra, Camara, Micro, Campana, Marcador }
/// Un dibujo de 20 × 20 centrado en (x, y).
pub fn icono(v: &mut Ventana, i: Icono, x: i32, y: i32, c: u32) {
    let (x, y) = (x as f32, y as f32);
    let p = |a: f32, b: f32| (x + a, y + b);
    let mut l = |a: (f32, f32), b: (f32, f32)| v.trazo(p(a.0, a.1), p(b.0, b.1), 1.9, c);
    const G: [(f32, f32); 13] = [(0.0, -1.0), (0.5, -0.866), (0.866, -0.5), (1.0, 0.0), (0.866, 0.5), (0.5, 0.866), (0.0, 1.0), (-0.5, 0.866), (-0.866, 0.5), (-1.0, 0.0), (-0.866, -0.5), (-0.5, -0.866), (0.0, -1.0)];
    match i {
        Icono::Atras => { l((-6.0, 0.0), (6.0, 0.0)); l((-6.0, 0.0), (-1.0, -5.0)); l((-6.0, 0.0), (-1.0, 5.0)); }
        Icono::Adelante => { l((-6.0, 0.0), (6.0, 0.0)); l((6.0, 0.0), (1.0, -5.0)); l((6.0, 0.0), (1.0, 5.0)); }
        Icono::Recarga => { for k in 2..12 { l((G[k].0 * 6.0, G[k].1 * 6.0), (G[k + 1].0 * 6.0, G[k + 1].1 * 6.0)); } l((0.0, -6.0), (3.4, -5.2)); l((6.4, -7.6), (5.4, -2.8)); l((5.4, -2.8), (0.9, -3.4)); l((3.4, -5.2), (5.4, -2.8)); }
        Icono::Para | Icono::Equis => { let r = if i == Icono::Para { 5.0 } else { 3.6 }; l((-r, -r), (r, r)); l((-r, r), (r, -r)); }
        Icono::Casa => { l((-7.0, 0.0), (0.0, -6.5)); l((0.0, -6.5), (7.0, 0.0)); l((-5.0, -1.0), (-5.0, 6.0)); l((5.0, -1.0), (5.0, 6.0)); l((-5.0, 6.0), (5.0, 6.0)); l((0.0, 2.0), (0.0, 6.0)); }
        Icono::Escudo => v.poligono(&[p(0.0, -8.0), p(6.5, -5.5), p(6.0, 1.5), p(3.5, 5.5), p(0.0, 8.0), p(-3.5, 5.5), p(-6.0, 1.5), p(-6.5, -5.5)], c),
        Icono::Candado | Icono::Abierto => {
            v.cuadro((x as i32 - 5, y as i32 - 1, 11, 8), 2, c, c, None, (0, 100_000));
            let d = if i == Icono::Abierto { 3.0 } else { 0.0 };
            for (a, b) in [((-3.2, -1.0), (-3.2, -4.0)), ((-3.2, -4.0), (-1.6, -6.2)), ((-1.6, -6.2), (1.6, -6.2)), ((1.6, -6.2), (3.2, -4.0)), ((3.2, -4.0), (3.2, -1.0 - d))] { v.trazo(p(a.0 + 0.5, a.1), p(b.0 + 0.5, b.1), 1.7, c); }
        }
        Icono::Estrella | Icono::EstrellaLlena => {
            const E: [(f32, f32); 10] = [(0.0, -7.5), (2.2, -2.7), (7.3, -2.3), (3.4, 1.1), (4.7, 6.2), (0.0, 3.4), (-4.7, 6.2), (-3.4, 1.1), (-7.3, -2.3), (-2.2, -2.7)];
            if i == Icono::EstrellaLlena { v.poligono(&E.map(|e| p(e.0, e.1)), c); } else { for k in 0..10 { let (a, b) = (E[k], E[(k + 1) % 10]); v.trazo(p(a.0, a.1), p(b.0, b.1), 1.5, c); } }
        }
        Icono::Baja => { l((0.0, -7.0), (0.0, 2.0)); l((0.0, 2.5), (-4.0, -1.5)); l((0.0, 2.5), (4.0, -1.5)); l((-6.0, 6.5), (6.0, 6.5)); }
        Icono::Menu => for k in [-5.0, 0.0, 5.0] { l((-6.5, k), (6.5, k)); },
        Icono::Mas => { l((-5.5, 0.0), (5.5, 0.0)); l((0.0, -5.5), (0.0, 5.5)); }
        Icono::Lupa => { for k in 0..12 { l((G[k].0 * 4.6 - 1.5, G[k].1 * 4.6 - 1.5), (G[k + 1].0 * 4.6 - 1.5, G[k + 1].1 * 4.6 - 1.5)); } l((2.0, 2.0), (6.3, 6.3)); }
        Icono::Reloj => { for k in 0..12 { l((G[k].0 * 6.6, G[k].1 * 6.6), (G[k + 1].0 * 6.6, G[k + 1].1 * 6.6)); } l((0.0, 0.0), (0.0, -4.0)); l((0.0, 0.0), (3.0, 1.5)); }
        Icono::Mascara => { v.poligono(&[p(-8.0, -3.5), p(-3.0, -4.5), p(0.0, -2.8), p(3.0, -4.5), p(8.0, -3.5), p(7.0, 2.0), p(3.5, 4.5), p(0.0, 1.4), p(-3.5, 4.5), p(-7.0, 2.0)], c); for d in [-3.8, 3.8] { v.bola(x + d, y - 0.4, 1.7, NOCHE[0]); } }
        Icono::Globo => { for k in 0..12 { l((G[k].0 * 6.6, G[k].1 * 6.6), (G[k + 1].0 * 6.6, G[k + 1].1 * 6.6)); l((G[k].0 * 2.8, G[k].1 * 6.6), (G[k + 1].0 * 2.8, G[k + 1].1 * 6.6)); } l((-6.6, 0.0), (6.6, 0.0)); }
        Icono::Aviso => { l((0.0, -7.0), (7.5, 6.0)); l((7.5, 6.0), (-7.5, 6.0)); l((-7.5, 6.0), (0.0, -7.0)); l((0.0, -2.0), (0.0, 1.2)); v.bola(x, y + 3.6, 1.1, c); }
        Icono::Flor => flor(v, x, y, 8.0),
        Icono::Sube => { l((-4.5, 2.5), (0.0, -2.0)); l((0.0, -2.0), (4.5, 2.5)); }
        Icono::Abajo => { l((-4.5, -2.0), (0.0, 2.5)); l((0.0, 2.5), (4.5, -2.0)); }
        Icono::Letra => { for k in [-6.0, -2.0, 2.0] { l((-6.5, k), (6.5, k)); } l((-6.5, 6.0), (1.0, 6.0)); }
        Icono::Camara => { v.cuadro((x as i32 - 8, y as i32 - 5, 11, 10), 2, c, c, None, (0, 100_000)); v.poligono(&[p(4.0, -1.0), p(8.0, -4.5), p(8.0, 4.5), p(4.0, 1.0)], c); }
        Icono::Micro => { v.trazo(p(0.0, -4.5), p(0.0, 0.0), 5.5, c); for (a, b) in [((-5.0, 0.0), (-3.0, 4.0)), ((-3.0, 4.0), (3.0, 4.0)), ((3.0, 4.0), (5.0, 0.0)), ((0.0, 4.0), (0.0, 7.5))] { v.trazo(p(a.0, a.1), p(b.0, b.1), 1.7, c); } }
        Icono::Campana => { v.poligono(&[p(0.0, -7.0), p(4.0, -4.0), p(4.8, 2.0), p(7.0, 4.5), p(-7.0, 4.5), p(-4.8, 2.0), p(-4.0, -4.0)], c); v.bola(x, y + 6.0, 1.7, c); }
        Icono::Marcador => v.poligono(&[p(-4.5, -7.0), p(4.5, -7.0), p(4.5, 7.0), p(0.0, 3.0), p(-4.5, 7.0)], c),
    }
}
/// La flor de cinco pétalos: el dibujo del navegador.
pub fn flor(v: &mut Ventana, x: f32, y: f32, r: f32) {
    const P: [(f32, f32); 5] = [(0.0, -1.0), (0.951, -0.309), (0.588, 0.809), (-0.588, 0.809), (-0.951, -0.309)];
    for (k, (a, b)) in P.iter().enumerate() {
        let c = if k == 0 { FUEGO[2] } else { mezcla(FUEGO[0], FUEGO[1], k as u32 * 50) };
        v.trazo((x + a * r * 0.3, y + b * r * 0.3), (x + a * r * 0.62, y + b * r * 0.62), r * 0.62, c);
    }
    v.bola(x, y, r * 0.24, 0xFFF3C4);
}
/// Un círculo que da vueltas mientras carga.
pub fn rueda(v: &mut Ventana, x: i32, y: i32, r: f32, t: u64, c: u32, fondo: u32) {
    const P: [(f32, f32); 8] = [(0.0, -1.0), (0.707, -0.707), (1.0, 0.0), (0.707, 0.707), (0.0, 1.0), (-0.707, 0.707), (-1.0, 0.0), (-0.707, -0.707)];
    let k = (t / 90 % 8) as usize;
    for i in 0..8 { let (a, b) = P[(k + i) % 8]; v.bola(x as f32 + a * r, y as f32 + b * r, r * 0.24, mezcla(fondo, c, 40 + i as u32 * 30)); }
}
/// Un color vivo y siempre el mismo para cada nombre.
pub fn color_de(s: &str) -> u32 {
    const C: [u32; 12] = [0xE11D48, 0xEA580C, 0xD97706, 0x65A30D, 0x059669, 0x0891B2, 0x2563EB, 0x4F46E5, 0x7C3AED, 0xC026D3, 0xDB2777, 0xDC2626];
    C[s.bytes().fold(5381usize, |h, b| (h * 33 ^ b as usize) & 0xFFFFFF) % 12]
}
