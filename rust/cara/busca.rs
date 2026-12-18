//! Encontrar una cara en la imagen de la cámara, y en ella los ojos. Se aprende una vez, en el Mac, con fotos hechas para investigar
//! (`tools/pruebas/cara/aprende.rs`), y lo aprendido son unos miles de números (`modelo.bin`), no fotos. No es una red neuronal: cada
//! decisión es una suma.
//!
//! Primero se pasa por toda la imagen, en varios tamaños, una ventana que dice cuánto se parece cada sitio a una cara. Donde parece que
//! hay una, se ponen los ojos en tres pasos, cada uno más fino, y con la cara ya derecha se vuelve a mirar si lo es.
use crate::imagen::Gris;
use crate::trazos::{encoge, por, sitio, trazos, CASILLA, RUMBOS};

/// Los centros de los dos ojos en la imagen, en 1/256 de punto (`izq` es el que se ve a la izquierda), y lo claro que está que es una cara.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cara { pub izq: (i32, i32), pub der: (i32, i32), pub nota: i32 }
impl Cara {
    pub const NADA: Cara = Cara { izq: (0, 0), der: (0, 0), nota: 0 };
    /// De un ojo al otro, en puntos.
    pub fn entre_ojos(&self) -> i32 {
        let (x, y) = ((self.der.0 - self.izq.0) as i64, (self.der.1 - self.izq.1) as i64);
        ((x * x + y * y) as u64).isqrt() as i32 >> 8
    }
    pub fn medio(&self) -> (i32, i32) { ((self.izq.0 + self.der.0) / 2 >> 8, (self.izq.1 + self.der.1) / 2 >> 8) }
}

/// La ventana, en casillas, y los puntos que hay en ella de un ojo al otro y de arriba a los ojos.
pub const VW: usize = 11;
pub const VH: usize = 12;
pub const VD: i32 = 20;
pub const VY: i32 = 15;
pub const VENTANA: usize = VW * VH * RUMBOS;
/// La cara derecha: cuánto mide, dónde queda el ojo izquierdo y cuánto hay hasta el otro.
pub const CW: usize = 64;
pub const CH: usize = 48;
pub const CO: i32 = 16;
pub const CD: i32 = 32;
pub const DERECHA: usize = sitio(CW, CH);
pub const PASOS: usize = 3;

/// Lo aprendido. Todo son enteros de 16 bits; los que van aparte, de 32.
#[derive(Clone, Copy)]
pub struct Modelo<'a> { b: &'a [u8] }
impl<'a> Modelo<'a> {
    pub const MIDE: usize = VENTANA * 2 + 4 + PASOS * 4 * (DERECHA * 2 + 4) + DERECHA * 2 + 4;
    pub const fn de(b: &'a [u8]) -> Option<Modelo<'a>> { if b.len() == Self::MIDE { Some(Modelo { b }) } else { None } }
    pub fn bytes(&self) -> &'a [u8] { self.b }
    /// Una tira de `n` pesos y lo que se suma al final, a partir de `i`.
    fn tira<const N: usize>(&self, i: usize) -> ([i16; N], i32) {
        let mut o = [0; N];
        o.iter_mut().zip(self.b[i..].chunks_exact(2)).for_each(|(o, b)| *o = i16::from_le_bytes([b[0], b[1]]));
        let k = &self.b[i + N * 2..][..4];
        (o, i32::from_le_bytes([k[0], k[1], k[2], k[3]]))
    }
    fn ventana(&self) -> ([i16; VENTANA], i32) { self.tira(0) }
    fn ojo(&self, paso: usize, k: usize) -> ([i16; DERECHA], i32) { self.tira(VENTANA * 2 + 4 + (paso * 4 + k) * (DERECHA * 2 + 4)) }
    fn lo_es(&self) -> ([i16; DERECHA], i32) { self.tira(VENTANA * 2 + 4 + PASOS * 4 * (DERECHA * 2 + 4)) }
}
static BYTES: [u8; Modelo::MIDE] = *include_bytes!("modelo.bin");
pub static MODELO: Modelo = Modelo { b: &BYTES };

/// Donde se hacen las cuentas de una imagen. Para una de `w` por `h`, `nivel` mide `w * h`, y los otros dos, `sitio(w, h)`.
pub struct Taller<'a> { pub nivel: &'a mut [u8], pub cuentas: &'a mut [i32], pub trazos: &'a mut [i16] }

/// Recorre `media` en todos los tamaños, de más grande a más pequeña. A `f` le da los trazos, cuántas casillas hay a lo ancho y a lo alto y
/// cuántos puntos de `media`, por 65536, es cada uno de los de ese tamaño.
pub fn niveles(media: Gris, t: &mut Taller, mut f: impl FnMut(&[i16], usize, usize, i32)) {
    let (w, h) = (media.ancho() as usize, media.alto() as usize);
    if t.nivel.len() < w * h {
        return;
    }
    (0..h).for_each(|y| t.nivel[y * w..][..w].copy_from_slice(media.fila(y)));
    let (mut a, mut b) = (w, h);
    loop {
        let Some(g) = Gris::nueva(&t.nivel[..a * b], a, b) else { return };
        let (cw, ch) = (a / CASILLA, b / CASILLA);
        if cw < VW || ch < VH || !trazos(g, t.cuentas, t.trazos) {
            return;
        }
        f(&t.trazos[..cw * ch * RUMBOS], cw, ch, ((w << 16) / a) as i32);
        // siete octavos: de un ojo al otro caben de 20 a unos 76 puntos de `media`
        let (na, nb) = (a * 7 / 8, b * 7 / 8);
        if na * 4 < w || !encoge(t.nivel, (a, b), (na, nb)) {
            return;
        }
        (a, b) = (na, nb);
    }
}
/// Los ojos, en 1/256 de punto de la imagen entera, de la ventana que empieza en la casilla (x, y) de un tamaño.
pub fn de_ventana(x: usize, y: usize, k: i32) -> Cara {
    let en = |p: i32| ((p as i64 * k as i64 * 2) >> 9) as i32; // en medios puntos del tamaño; la entera es el doble que `media`
    let (cx, cy) = ((x as i32 * 2 + VW as i32) * CASILLA as i32, (y as i32 * CASILLA as i32 + VY) * 2);
    Cara { izq: (en(cx - VD), en(cy)), der: (en(cx + VD), en(cy)), nota: 0 }
}

/// La cara puesta derecha, y sus trazos.
pub fn derecha(g: Gris, c: &Cara) -> [i16; DERECHA] {
    let (dx, dy) = (c.der.0 - c.izq.0, c.der.1 - c.izq.1);
    let mut p = [0u8; CW * CH];
    for (i, s) in p.iter_mut().enumerate() {
        let (u, v) = ((i % CW) as i32 - CO, (i / CW) as i32 - CO);
        *s = ((0..4).map(|k| {
            let (u, v) = (u * 4 + (k & 1) * 2 - 1, v * 4 + (k & 2) - 1);
            g.entre(c.izq.0 + (u * dx - v * dy) / (4 * CD), c.izq.1 + (u * dy + v * dx) / (4 * CD))
        }).sum::<i32>() >> 10) as u8;
    }
    let (mut b, mut o) = ([0; DERECHA], [0; DERECHA]);
    if let Some(g) = Gris::nueva(&p, CW, CH) {
        trazos(g, &mut b, &mut o);
    }
    o
}
/// Corre los ojos lo que diga `d`: los dos, en 1/256 de punto de la cara derecha.
pub fn corre(c: &Cara, d: [i32; 4]) -> Cara {
    let (dx, dy) = ((c.der.0 - c.izq.0) as i64, (c.der.1 - c.izq.1) as i64);
    let en = |u: i32, v: i32| { let (u, v) = (u as i64, v as i64); (((u * dx - v * dy) / (CD as i64 * 256)) as i32, ((u * dy + v * dx) / (CD as i64 * 256)) as i32) };
    let (a, b) = (en(d[0], d[1]), en(d[2], d[3]));
    Cara { izq: (c.izq.0 + a.0, c.izq.1 + a.1), der: (c.der.0 + b.0, c.der.1 + b.1), nota: c.nota }
}
/// Cabe en la imagen, no está tumbada y no es ni muy pequeña ni muy grande.
fn vale(g: Gris, c: &Cara) -> bool {
    let (d, (x, y)) = (c.entre_ojos(), c.medio());
    let (dx, dy) = (c.der.0 - c.izq.0, c.der.1 - c.izq.1);
    (24..=g.ancho() / 2).contains(&d) && dy.abs() * 2 < dx && x > d / 2 && y > d / 4 && x + d / 2 < g.ancho() && y + d / 2 < g.alto()
}
/// Pone los ojos en su sitio desde uno aproximado, a partir del paso `desde`.
pub fn coloca(m: &Modelo, g: Gris, c: &Cara, desde: usize) -> Option<Cara> {
    let mut c = *c;
    for paso in desde..PASOS {
        if !vale(g, &c) {
            return None;
        }
        let t = derecha(g, &c);
        c = corre(&c, core::array::from_fn(|k| { let (w, b) = m.ojo(paso, k); ((por(&t, &w) >> 4) + b) >> 8 }));
    }
    vale(g, &c).then_some(c)
}
/// Lo claro que está que es una cara, con los ojos ya en su sitio: más de 0, que sí.
pub fn nota(m: &Modelo, g: Gris, c: &Cara) -> i32 { let (w, b) = m.lo_es(); ((por(&derecha(g, c), &w) >> 4) + b) >> 8 }

/// Las caras que se ven, de más a menos clara: cuántas.
pub fn busca(entera: Gris, media: Gris, t: &mut Taller, o: &mut [Cara]) -> usize { busca_con(&MODELO, entera, media, t, 0, o) }
/// Lo mismo con otro modelo, y pidiendo a las ventanas más o menos que 0.
pub fn busca_con(m: &Modelo, entera: Gris, media: Gris, t: &mut Taller, pide: i32, o: &mut [Cara]) -> usize {
    const K: usize = 24;
    let (mut v, mut n) = ([Cara::NADA; K], 0usize);
    let (pesos, b) = m.ventana();
    niveles(media, t, |t, cw, ch, k| {
        for y in 0..=ch - VH {
            for x in 0..=cw - VW {
                let mut s = 0i32;
                for (f, w) in pesos.chunks_exact(VW * RUMBOS).enumerate() {
                    s = s.wrapping_add(por(&t[((y + f) * cw + x) * RUMBOS..][..VW * RUMBOS], w));
                }
                let q = ((s >> 4) + b) >> 8;
                if q <= pide || (n == K && q <= v[K - 1].nota) {
                    continue;
                }
                let c = Cara { nota: q, ..de_ventana(x, y, k) };
                // una por sitio: la mejor
                let i = match v[..n].iter().position(|a| la_misma(a, &c, 3)) {
                    Some(i) if q > v[i].nota => i,
                    Some(_) => continue,
                    None if n < K => { n += 1; n - 1 }
                    None => K - 1,
                };
                v[i] = c;
                v[..n].sort_unstable_by_key(|c| -c.nota);
            }
        }
    });
    let mut k = 0;
    for c in v[..n].iter().filter_map(|c| coloca(m, entera, c, 0)) {
        let c = Cara { nota: nota(m, entera, &c), ..c };
        if c.nota <= 0 {
            continue;
        }
        match o[..k].iter().position(|a| la_misma(a, &c, 2)) {
            Some(i) => if c.nota > o[i].nota { o[i] = c },
            None if k < o.len() => { o[k] = c; k += 1 }
            None => if let Some(u) = o.last_mut().filter(|u| u.nota < c.nota) { *u = c },
        }
        o[..k].sort_unstable_by_key(|c| -c.nota);
    }
    k
}
/// Si las dos están a menos de 1/`k` de lo que hay entre los ojos.
fn la_misma(a: &Cara, b: &Cara, k: i32) -> bool {
    let (p, q) = (a.medio(), b.medio());
    (p.0 - q.0).abs().max((p.1 - q.1).abs()) * k < a.entre_ojos().max(b.entre_ojos())
}
/// La misma cara en la imagen siguiente, si sigue más o menos donde estaba.
pub fn sigue(entera: Gris, a: &Cara) -> Option<Cara> {
    let c = coloca(&MODELO, entera, a, 0)?;
    let c = Cara { nota: nota(&MODELO, entera, &c), ..c };
    (c.nota > 0 && (c.entre_ojos() - a.entre_ojos()).abs() * 4 < a.entre_ojos()).then_some(c)
}
