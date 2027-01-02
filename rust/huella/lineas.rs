//! Lo que manda el lector mientras pasa el dedo: una línea detrás de otra. Cada una lleva lo que ve la fila principal de sensores y, para
//! saber a qué velocidad va el dedo, lo que ve otra fila más corta que está un poco más allá.
/// Lo que mide cada línea, dónde empiezan sus puntos y cuántos son.
pub const LINEA: usize = 240;
pub const PUNTOS: usize = 8;
pub const ANCHO: usize = 160;
/// El trozo de la fila principal que se compara con la otra fila, y dónde está la otra.
pub const TROZO: usize = 56;
pub const OTRA: usize = 168;
pub const COMPARA: usize = 64;
/// Las líneas distintas que se guardan de una lectura.
pub const CABEN: usize = 2000;
/// Con menos que esto, el dedo no ha llegado a pasar.
pub const POCAS: usize = 160;
/// Una línea con menos variación que esta no tiene dedo encima (el cuadrado de 15).
const LISA: u64 = 15 * 15;
/// Lo que tiene que cambiar una línea para guardarla, de media y al cuadrado: con el dedo quieto llegan muchas iguales.
const CAMBIA: u64 = 600;
/// Tantas sin dedo seguidas, y se acabó.
const SIN_DEDO: u32 = 50;
const DEMASIADAS: u32 = 100_000;

pub fn puntos(l: &[u8]) -> &[u8] { &l[PUNTOS..PUNTOS + ANCHO] }
fn variacion(p: &[u8]) -> u64 {
    let (n, s, c) = p.iter().fold((0u64, 0u64, 0u64), |(n, s, c), v| (n + 1, s + *v as u64, c + (*v as u64).pow(2)));
    if n == 0 { 0 } else { (c * n - s * s) / (n * n) }
}
fn distinta(a: &[u8], b: &[u8]) -> bool { a.iter().zip(b).map(|(a, b)| (a.abs_diff(*b) as u64).pow(2)).sum::<u64>() / ANCHO as u64 >= CAMBIA }
pub fn sin_dedo(l: &[u8]) -> bool { variacion(puntos(l)) < LISA }

/// Va guardando una lectura en la memoria que le dan, de `CABEN` líneas.
#[derive(Clone, Copy, Default, Debug)]
pub struct Toma {
    /// Las guardadas.
    pub n: usize,
    /// Las que han llegado desde que se apoyó el dedo.
    pub vistas: u32,
    vacias: u32,
}
impl Toma {
    /// Mira un trozo de lo que llega: líneas enteras, que lo que sobre no vale. `true`: ya se ha acabado.
    pub fn mete(&mut self, trozo: &[u8], mem: &mut [u8]) -> bool {
        for l in trozo.chunks_exact(LINEA) {
            let vacia = sin_dedo(l);
            if self.vistas == 0 && vacia { continue }
            self.vistas += 1;
            self.vacias = if vacia { self.vacias + 1 } else { 0 };
            if self.vacias >= SIN_DEDO || self.vistas > DEMASIADAS { return true }
            let sitio = self.n * LINEA;
            let nueva = self.n == 0 || distinta(puntos(&mem[sitio - LINEA..sitio]), puntos(l));
            if nueva {
                let Some(m) = mem.get_mut(sitio..sitio + LINEA) else { return true };
                m.copy_from_slice(l);
                self.n += 1;
                if self.n >= CABEN { return true }
            }
        }
        false
    }
    /// Se ha apoyado el dedo.
    pub fn empezada(&self) -> bool { self.vistas != 0 }
}
