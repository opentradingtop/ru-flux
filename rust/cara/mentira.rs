//! Caras de mentira para las pruebas: se dibujan con cuentas, y cada número da una persona distinta. Ninguna es de nadie. Lo usan las
//! pruebas de esta caja y `tools/pruebas/cara`, que hace con ellas lo que ve la cámara de mentira.
pub const W: usize = 640;
pub const H: usize = 480;

/// Azar repetible.
#[derive(Clone)]
pub struct Azar(pub u64);
impl Azar {
    pub fn n(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ z >> 31
    }
    pub fn de(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * (self.n() >> 40) as f32 / (1u64 << 24) as f32 }
    pub fn normal(&mut self) -> f32 { (0..6).map(|_| self.de(-1.0, 1.0)).sum::<f32>() / 1.414 }
}
fn azar2(s: u64, x: i32, y: i32) -> f32 { Azar(s ^ (x as u32 as u64) << 32 ^ y as u32 as u64).de(-1.0, 1.0) }
/// Manchas suaves, siempre las mismas para cada persona.
fn manchas(s: u64, x: f32, y: f32) -> f32 {
    let (a, b) = (x.floor(), y.floor());
    let k = |t: f32| t * t * (3.0 - 2.0 * t);
    let (kx, ky) = (k(x - a), k(y - b));
    let p = |i, j| azar2(s, a as i32 + i, b as i32 + j);
    (p(0, 0) * (1.0 - kx) + p(1, 0) * kx) * (1.0 - ky) + (p(0, 1) * (1.0 - kx) + p(1, 1) * kx) * ky
}

#[derive(Clone, Debug)]
pub struct Persona {
    s: u64, ancho: f32, alto: f32, quijada: f32, piel: f32, pelo: f32, frente: f32, cuenca: f32,
    ceja: [f32; 5], ojo: [f32; 3], nariz: [f32; 3], boca: [f32; 4], barba: f32, gafas: f32, lunares: [(f32, f32, f32); 4],
}
pub fn persona(s: u64) -> Persona {
    let mut a = Azar(s.wrapping_mul(77) + 5);
    let mut d = |x, y| a.de(x, y);
    Persona {
        s, ancho: d(0.98, 1.2), alto: d(1.45, 1.7), quijada: d(0.05, 0.3), piel: d(0.42, 0.85), pelo: d(0.05, 0.35), frente: d(-0.95, -0.62), cuenca: d(0.2, 0.42),
        ceja: [d(-0.37, -0.25), d(0.03, 0.065), d(-0.18, 0.18), d(0.2, 0.3), d(0.48, 0.57)], ojo: [d(0.2, 0.26), d(0.07, 0.11), d(0.08, 0.1)],
        nariz: [d(0.66, 0.86), d(0.1, 0.19), d(0.1, 0.35)], boca: [d(1.05, 1.28), d(0.33, 0.52), d(0.05, 0.12), d(-0.1, 0.12)],
        barba: if d(0.0, 1.0) > 0.7 { d(0.2, 0.6) } else { 0.0 }, gafas: if d(0.0, 1.0) > 0.7 { d(0.26, 0.36) } else { 0.0 },
        lunares: [(d(-0.8, 0.8), d(0.2, 1.4), d(0.015, 0.035)), (d(-0.8, 0.8), d(0.2, 1.4), d(0.015, 0.035)), (d(-0.8, 0.8), d(-0.6, 0.6), d(0.01, 0.03)), (d(-0.8, 0.8), d(0.2, 1.4), d(0.01, 0.03))],
    }
}
/// Cómo está delante de la cámara: el punto medio de los ojos, lo que hay entre ellos, lo torcida, vuelta hacia un lado, de dónde viene
/// la luz y cuánta, y lo abiertos que tiene los ojos.
#[derive(Clone, Copy, Debug)]
pub struct Toma { pub x: f32, pub y: f32, pub d: f32, pub giro: f32, pub lado: f32, pub luz: (f32, f32), pub fuerza: f32, pub ojos: f32, pub ruido: f32, pub s: u64 }
impl Default for Toma {
    fn default() -> Toma { Toma { x: 320.0, y: 200.0, d: 64.0, giro: 0.0, lado: 0.0, luz: (0.2, -0.4), fuerza: 1.0, ojos: 1.0, ruido: 3.0, s: 1 } }
}
fn campana(x: f32, y: f32, a: f32, b: f32) -> f32 { (-(x * x) / (a * a) - (y * y) / (b * b)).exp() }
/// 1 dentro, 0 fuera, con el borde suave. `v` es menor que 1 dentro.
fn dentro(v: f32, borde: f32) -> f32 { ((1.0 - v) / borde + 0.5).clamp(0.0, 1.0) }
fn mezcla(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }
/// El brillo de un punto de la cara, en la que los ojos están en (±0,5, 0) y la boca por (0, 1,15). `None`: ahí no hay cara.
fn piel(p: &Persona, t: &Toma, u: f32, v: f32) -> Option<f32> {
    let ancho = p.ancho * if v > 0.6 { 1.0 - p.quijada * (v - 0.6) } else { 1.0 };
    let (ex, ey) = (u / ancho, (v - 0.35) / p.alto);
    let r = ex * ex + ey * ey;
    if r > 1.0 {
        return (r < 1.25 && v < 0.5).then(|| p.pelo * (0.8 + 0.2 * manchas(p.s, u * 25.0, v * 4.0)));
    }
    let z = (1.0 - r).sqrt();
    let x = u + t.lado * (z - 0.8) * 0.5; // al volver la cara, lo de delante se corre más
    let m = x.abs();
    let mut c = p.piel * (1.0 + 0.1 * manchas(p.s, x * 5.0, v * 5.0) + 0.05 * manchas(p.s + 1, x * 14.0, v * 14.0));
    c *= 1.0 - p.cuenca * campana(m - 0.46, v + 0.05, 0.3, 0.2);
    c *= 1.0 - 0.18 * campana(m - p.nariz[1] - 0.06, v - 0.45, 0.06, 0.3) - 0.5 * campana(m - p.nariz[1] * 0.7, v - p.nariz[0], 0.05, 0.035);
    c *= 1.0 + p.nariz[2] * campana(x, v - 0.4, 0.07, 0.4);
    c *= 1.0 - 0.15 * campana(m - 0.42 - (v - 0.9) * 0.3, v - 0.95, 0.04, 0.2);
    if p.barba > 0.0 {
        c *= 1.0 - p.barba * dentro(1.95 - v - m * 0.25, 0.3) * (0.9 + 0.1 * manchas(p.s, x * 40.0, v * 40.0));
    }
    for (a, b, r) in p.lunares {
        c *= 1.0 - 0.5 * campana(x - a, v - b, r, r);
    }
    // la boca: dos labios y la raya
    let by = v - p.boca[0] - p.boca[3] * x * x;
    c = mezcla(c, c * 0.68, dentro((x / p.boca[1]).powi(2) + (by / p.boca[2]).powi(2), 0.4));
    c *= 1.0 - 0.55 * dentro((x / p.boca[1]).powi(2) + (by / 0.018).powi(2), 1.0);
    // las cejas y los ojos
    let l = m - p.ceja[4];
    let cy = v - p.ceja[0] - p.ceja[2] * l + l * l * 0.8;
    c = mezcla(c, p.pelo, 0.85 * dentro((l / p.ceja[3]).powi(2) + (cy / p.ceja[1]).powi(2), 0.5));
    let o = m - 0.5;
    let alto = p.ojo[1] * t.ojos.max(0.02);
    let abierto = dentro((o / p.ojo[0]).powi(2) + (v / alto).powi(2), 0.35);
    let iris = (o * o + v * v).sqrt();
    let globo = if iris < 0.04 { 0.03 } else { mezcla(0.17, 0.3 + p.piel * 0.5, ((iris - p.ojo[2]) / 0.02).clamp(0.0, 1.0)) };
    c = mezcla(c, globo, abierto);
    let parpado = (v + alto * (1.0 - (o / p.ojo[0]).powi(2)).max(0.0).sqrt()).abs();
    c *= 1.0 - 0.6 * dentro(parpado / 0.025, 0.8) * dentro((o / p.ojo[0]).powi(2), 0.2);
    if p.gafas > 0.0 {
        c *= 1.0 - 0.75 * dentro(((o / p.gafas).powi(2) + ((v - 0.03) / (p.gafas * 0.8)).powi(2) - 1.0).abs() / 0.12, 0.5);
        c *= 1.0 - 0.7 * dentro((v + 0.05).abs() / 0.02, 0.5) * dentro(m / (0.5 - p.gafas), 0.1);
    }
    if v < p.frente + 0.1 * manchas(p.s, x * 4.0, 1.0) {
        c = p.pelo * (0.8 + 0.2 * manchas(p.s, u * 25.0, v * 4.0));
    }
    // la luz
    let (nx, ny) = (ex, ey * 0.8);
    Some(c * (0.45 + 0.6 * (nx * t.luz.0 + ny * t.luz.1 + z * 0.9).max(0.0)))
}
/// Lo que ve la cámara, en grises.
pub fn pinta(p: &Persona, t: &Toma) -> Vec<u8> { fotograma(Some(p), t) }
pub fn fotograma(p: Option<&Persona>, t: &Toma) -> Vec<u8> {
    let (mut a, (sen, cos)) = (Azar(t.s), t.giro.sin_cos());
    let mut o = vec![0f32; W * H];
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f32, y as f32);
            // la habitación: una pared, una estantería y una ventana
            let mut c = 0.45 + 0.1 * manchas(9, fx / 120.0, fy / 120.0);
            if x < 120 { c = if y / 60 % 2 == 0 { 0.25 } else { 0.6 } + 0.15 * azar2(3, x as i32 / 14, y as i32 / 60) }
            if x > 530 && y < 260 { c = 0.95 }
            if (525..=535).contains(&x) && y < 265 { c = 0.2 }
            if let Some(p) = p {
                let (dx, dy) = ((fx - t.x) / t.d, (fy - t.y) / t.d);
                let (u, v) = (dx * cos + dy * sen, dy * cos - dx * sen);
                if u.abs() < 2.6 && v > 1.9 { c = 0.3 + 0.1 * manchas(p.s, u * 2.0, v * 2.0) } // los hombros
                if u.abs() < 0.6 && v > 1.2 { c = p.piel * 0.5 }
                if let Some(q) = piel(p, t, u, v) { c = q }
            }
            o[y * W + x] = c * t.fuerza * 230.0;
        }
    }
    // la lente y el ruido
    (0..W * H).map(|i| {
        let (x, y) = (i % W, i / W);
        let en = |dx: i32, dy: i32| o[(y as i32 + dy).clamp(0, H as i32 - 1) as usize * W + (x as i32 + dx).clamp(0, W as i32 - 1) as usize];
        let v = en(0, 0) * 0.4 + (en(1, 0) + en(-1, 0) + en(0, 1) + en(0, -1)) * 0.15;
        (v + a.normal() * t.ruido).clamp(0.0, 255.0) as u8
    }).collect()
}
