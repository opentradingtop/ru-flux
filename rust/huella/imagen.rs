//! De las líneas a la imagen. El dedo no pasa siempre a la misma velocidad, así que las líneas no están a la misma distancia unas de otras.
//! Lo que ve una fila de sensores lo ve la otra un poco después: cuántas líneas después dice a qué velocidad iba en ese momento.
//!
//! Se mira cuánto se parece cada línea a las 30 siguientes (y a las 30 anteriores, por si el dedo pasa al revés) y se busca el camino que
//! más se parece sin cambiar de velocidad de golpe.
use crate::lineas::{puntos, ANCHO, CABEN, COMPARA, LINEA, OTRA, TROZO};

/// Hasta cuántas líneas más allá se busca.
pub const LEJOS: usize = 30;
/// Las filas de la imagen que hay entre una fila de sensores y la otra.
const ENTRE: i64 = 10;
/// La imagen más alta.
pub const ALTO: usize = 600;
/// Lo que cuesta cambiar de velocidad, frente a lo que se parecen (de 0 a 1000). Con poco, a veces se sigue a la cresta de al lado: se
/// eligió probando trece velocidades (`RU_AJUSTE=1`, en las pruebas).
const CAMBIAR: i32 = 400;
/// Con menos parecido que esto, lo que diga esa línea no se tiene en cuenta.
const VALE: i16 = 250;
const UNO: i64 = 1 << 16;
const NO_SE: i16 = i16::MIN;
/// En el camino, la marca de que ahí no se sabía.
const SIN_VER: u8 = 0x80;

/// La memoria para las cuentas. Cada cosa, del tamaño que dice aquí.
pub struct Taller<'a> { pub parecidos: &'a mut [i16], pub camino: &'a mut [u8], pub sitios: &'a mut [i32] }
pub const PARECIDOS: usize = CABEN * LEJOS;
pub const CAMINO: usize = CABEN * LEJOS;
pub const SITIOS: usize = CABEN * 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Imagen {
    /// Cuántas filas de `ANCHO` puntos han salido.
    pub alto: usize,
    /// Cuánto se parecían las dos filas de sensores, de 0 a 1000. Por debajo de 400, la imagen sale deformada.
    pub parecido: u32,
    /// Cuántas líneas, de media, tardaba el dedo en ir de una fila a la otra.
    pub paso: u32,
    /// El dedo ha pasado en el otro sentido.
    pub al_reves: bool,
    /// Una fila de sensores ve claro lo que la otra ve oscuro.
    pub opuestas: bool,
}

/// Cuánto se parecen dos trozos, de -1000 a 1000, da igual lo claros o lo marcados que sean. `None`: alguno es liso y no se sabe.
fn parecido(a: &[u8], b: &[u8]) -> Option<i16> {
    let n = COMPARA as i64;
    let (mut sa, mut sb, mut aa, mut bb, mut ab) = (0i64, 0i64, 0i64, 0i64, 0i64);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (*x as i64, *y as i64);
        (sa, sb, aa, bb, ab) = (sa + x, sb + y, aa + x * x, bb + y * y, ab + x * y);
    }
    let (va, vb, c) = (n * aa - sa * sa, n * bb - sb * sb, n * ab - sa * sb);
    let liso = n * n * 25; // sin dibujo que comparar
    if va < liso || vb < liso { return None }
    Some((c * 1000 / (va as u64).isqrt().max(1) as i64 / (vb as u64).isqrt().max(1) as i64).clamp(-1000, 1000) as i16)
}
/// Hace la imagen en `o` (`ALTO` filas de `ANCHO`) con las líneas de `l`. `None`: son muy pocas o falta memoria.
pub fn arma(l: &[u8], t: &mut Taller, o: &mut [u8]) -> Option<Imagen> {
    let n = (l.len() / LINEA).min(CABEN);
    if n < LEJOS * 2 || t.parecidos.len() < n * LEJOS || t.camino.len() < n * LEJOS || t.sitios.len() < n * 2 || o.len() < ALTO * ANCHO { return None }
    let linea = |i: usize| &l[i * LINEA..(i + 1) * LINEA];
    let (una, otra) = (|i: usize| &linea(i)[TROZO..TROZO + COMPARA], |i: usize| &linea(i)[OTRA..OTRA + COMPARA]);
    let pareja = |i: usize, k: usize, al_reves: bool| if al_reves { i.checked_sub(k) } else { Some(i + k).filter(|j| *j < n) };
    // en qué sentido va y si una ve al revés que la otra: lo que más se parezca
    let mut suma = [[0i64; 2]; 2];
    for i in (0..n).step_by(3) {
        for (r, s) in suma.iter_mut().enumerate() {
            let mut mas = [0i16; 2];
            for p in (1..=LEJOS).filter_map(|k| pareja(i, k, r == 1)).filter_map(|j| parecido(una(i), otra(j))) {
                mas = [mas[0].max(p), mas[1].max(-p)];
            }
            s[0] += mas[0] as i64;
            s[1] += mas[1] as i64;
        }
    }
    let (mut al_reves, mut opuestas) = (false, false);
    for (r, p) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        if suma[r][p] > suma[al_reves as usize][opuestas as usize] { (al_reves, opuestas) = (r == 1, p == 1) }
    }
    for i in 0..n {
        let fila = &mut t.parecidos[i * LEJOS..][..LEJOS];
        for (k, v) in fila.iter_mut().enumerate() {
            *v = pareja(i, k + 1, al_reves).and_then(|j| parecido(una(i), otra(j))).map_or(NO_SE, |p| if opuestas { -p } else { p });
        }
        // al levantar el dedo, la pareja de verdad ya no está. Lo que no se sabe vale como lo mejor que haya: si valiera cero, ganaría la
        // cresta de al lado, que se parece mucho, y el final saldría estirado
        let mejor = fila.iter().copied().max().unwrap_or(0).max(0);
        for (k, v) in fila.iter_mut().enumerate() {
            if *v == NO_SE { *v = mejor; t.camino[i * LEJOS + k] = 1 } else { t.camino[i * LEJOS + k] = 0 }
        }
    }
    // el mejor camino: de qué velocidad se viene en cada línea
    let mut va = [0i32; LEJOS];
    for i in 0..n {
        let antes = va;
        for k in 0..LEJOS {
            let (mut mejor, mut de) = (i32::MIN, k);
            for (j, v) in antes.iter().enumerate() {
                let v = v - CAMBIAR * j.abs_diff(k) as i32;
                if v > mejor || v == mejor && j == k { (mejor, de) = (v, j) }
            }
            va[k] = mejor + t.parecidos[i * LEJOS + k] as i32;
            let c = &mut t.camino[i * LEJOS + k];
            *c = de as u8 | if *c != 0 { SIN_VER } else { 0 };
        }
    }
    // se recorre hacia atrás; cada medida vale para todas las líneas entre una y su pareja
    let (suma, cuantas) = t.sitios.split_at_mut(n);
    let cuantas = &mut cuantas[..n];
    suma.fill(0);
    cuantas.fill(0);
    let mut k = (0..LEJOS).max_by_key(|k| va[*k]).unwrap_or(0);
    let (mut total, mut pasos, mut medidas) = (0i64, 0i64, 0i64);
    for i in (0..n).rev() {
        let (p, c) = (t.parecidos[i * LEJOS + k], t.camino[i * LEJOS + k]);
        if p >= VALE && c & SIN_VER == 0 && let Some(j) = pareja(i, k + 1, al_reves) {
            // entre dos líneas puede haber un poco más o un poco menos: lo dice cómo cae el parecido a los lados
            let (a, c) = (if k == 0 { p } else { t.parecidos[i * LEJOS + k - 1] } as i64, if k + 1 == LEJOS { p } else { t.parecidos[i * LEJOS + k + 1] } as i64);
            let curva = 2 * p as i64 - a - c;
            let pico = if curva > 0 { ((c - a) * UNO / (2 * curva)).clamp(-UNO / 2, UNO / 2) } else { 0 };
            let avance = (ENTRE * UNO * UNO / ((k as i64 + 1) * UNO + pico)) as i32;
            for x in i.min(j)..i.max(j) {
                suma[x] += avance / 64;
                cuantas[x] += 1;
            }
            (total, pasos, medidas) = (total + p as i64, pasos + k as i64 + 1, medidas + 1);
        }
        k = (c & !SIN_VER) as usize;
    }
    if medidas == 0 { return None }
    // dónde cae cada línea. Donde no se ha podido medir, la velocidad de al lado
    let mut ahora = suma.iter().zip(cuantas.iter()).find(|(_, c)| **c != 0).map_or(0, |(s, c)| s / c);
    let mut y = 0i64;
    let mut usadas = 0;
    for (s, c) in suma.iter_mut().zip(cuantas.iter()) {
        if *c != 0 { ahora = *s / *c }
        if y >= (ALTO as i64 - 1) * UNO { break }
        *s = y as i32;
        y += ahora as i64 * 64;
        usadas += 1;
    }
    let (sitios, alto) = (&suma[..usadas], ((*suma.get(usadas - 1)? as i64 / UNO) as usize + 1).min(ALTO));
    let mut desde = 0;
    for f in 0..alto {
        let (centro, medio) = (f as i64 * UNO, UNO / 2);
        while desde + 1 < usadas && (sitios[desde + 1] as i64) < centro - medio { desde += 1 }
        // las que caen en esta fila, todas juntas; si no cae ninguna, entre la de antes y la de después
        let (mut a, mut b) = (desde, desde);
        while a < usadas && (sitios[a] as i64) < centro - medio { a += 1 }
        b = b.max(a);
        while b < usadas && (sitios[b] as i64) < centro + medio { b += 1 }
        let fila = &mut o[if al_reves { alto - 1 - f } else { f } * ANCHO..][..ANCHO];
        if b > a {
            for (x, v) in fila.iter_mut().enumerate() { *v = ((a..b).map(|i| puntos(linea(i))[x] as u32).sum::<u32>() / (b - a) as u32) as u8 }
        } else {
            let (i, j) = (a.saturating_sub(1), a.min(usadas - 1));
            let (si, sj) = (sitios[i] as i64, sitios[j] as i64);
            let q = if sj > si { ((centro - si) * 256 / (sj - si)).clamp(0, 256) } else { 0 };
            for (x, v) in fila.iter_mut().enumerate() { *v = ((puntos(linea(i))[x] as i64 * (256 - q) + puntos(linea(j))[x] as i64 * q) / 256) as u8 }
        }
    }
    Some(Imagen { alto, parecido: (total / medidas) as u32, paso: (pasos / medidas) as u32, al_reves, opuestas })
}
/// Estira los grises para que se vea bien: lo más oscuro, negro, y lo más claro, blanco, sin contar el 2 % de cada lado.
pub fn aclara(o: &mut [u8]) {
    let mut h = [0usize; 256];
    o.iter().for_each(|v| h[*v as usize] += 1);
    let corte = o.len() / 50;
    let busca = |al_reves: bool| {
        let mut s = 0;
        (0..256).map(|i| if al_reves { 255 - i } else { i }).find(|i| { s += h[*i]; s > corte }).unwrap_or(0)
    };
    let (a, b) = (busca(false), busca(true));
    if b > a { o.iter_mut().for_each(|v| *v = ((*v as usize).clamp(a, b) - a).saturating_mul(255).checked_div(b - a).unwrap_or(0) as u8) }
}
