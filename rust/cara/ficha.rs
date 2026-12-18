//! Lo que se guarda de la cara de quien usa el equipo, y la decisión. Esto corre en el núcleo: los programas no pueden leer la ficha ni
//! decidir que una cara vale.
//!
//! La ficha tiene lo que se registró, que no cambia, y lo que se ha aprendido después: si la cara no llega a reconocerse (otra luz, otro
//! peinado) y enseguida se escribe bien el PIN, esas imágenes se apuntan, pero solo si ya se parecían bastante a lo registrado.
use crate::rasgos::{parecido, N};

/// Cuántas descripciones se registran, de cada postura, y cuántas caben de las aprendidas.
pub const MUESTRAS: usize = 24;
pub const MENOS: usize = 8;
pub const APRENDIDAS: usize = 24;
const FIRMA: &[u8; 8] = b"RUCARA2\n";
const CABEZA: usize = 12;
/// Lo que mide una ficha llena.
pub const TOPE: usize = CABEZA + (MUESTRAS + APRENDIDAS) * N;
/// Lo que hay que parecerse para entrar, y lo mínimo, a lo registrado, para aprender de una imagen. Salen de medir con fotos de verdad
/// (`tools/pruebas/cara/quien.rs`): con 450 no entró nadie que no fuera.
pub const PIDE: i32 = 450;
pub const APRENDE: i32 = 300;

/// Monta una ficha con las descripciones que hay en `r`, una detrás de otra. Devuelve lo que ocupa.
pub fn haz(r: &[u8], o: &mut [u8]) -> Option<usize> {
    let n = r.len() / N;
    if r.len() != n * N || !(MENOS..=MUESTRAS).contains(&n) || o.len() < CABEZA + r.len() {
        return None;
    }
    // si la mayoría no se parece a ninguna otra es que había poca luz, o que no eran la misma cara
    let solas = r.chunks_exact(N).enumerate().filter(|(i, a)| r.chunks_exact(N).enumerate().all(|(j, b)| j == *i || parecido(a, b).is_none_or(|p| p < PIDE))).count();
    if solas * 2 > n {
        return None;
    }
    o[..8].copy_from_slice(FIRMA);
    o[8..12].copy_from_slice(&[n as u8, 0, 0, 0]);
    o[CABEZA..CABEZA + r.len()].copy_from_slice(r);
    Some(CABEZA + r.len())
}
/// Una ficha leída del disco. `None` si no está entera.
pub struct Ficha<'a> { propias: &'a [u8], luego: &'a [u8] }
impl<'a> Ficha<'a> {
    pub fn de(b: &'a [u8]) -> Option<Ficha<'a>> {
        let (c, r) = b.split_at_checked(CABEZA)?;
        let (n, m) = (c[8] as usize, c[9] as usize);
        let bien = &c[..8] == FIRMA && (MENOS..=MUESTRAS).contains(&n) && m <= APRENDIDAS && (c[10] as usize) < APRENDIDAS && c[11] == 0 && r.len() == (n + m) * N;
        let (propias, luego) = r.split_at_checked(n * N).filter(|_| bien)?;
        Some(Ficha { propias, luego })
    }
    pub fn aprendidas(&self) -> usize { self.luego.len() / N }
    /// Lo que se parece a la ficha: la media de las dos muestras más parecidas.
    pub fn parecido(&self, p: &[u8]) -> Option<i32> { de_dos(self.propias.chunks_exact(N).chain(self.luego.chunks_exact(N)), p) }
    /// Lo mismo, pero solo a lo que se registró.
    pub fn al_registro(&self, p: &[u8]) -> Option<i32> { de_dos(self.propias.chunks_exact(N), p) }
}
fn de_dos<'a>(v: impl Iterator<Item = &'a [u8]>, p: &[u8]) -> Option<i32> {
    let (mut a, mut b) = (0, 0);
    for m in v {
        let q = parecido(m, p)?;
        (a, b) = if q > a { (q, a) } else { (a, b.max(q)) };
    }
    Some((a + b) / 2)
}
/// Apunta en la ficha `f`, que ocupa `n` bytes, otra descripción; si no cabe, en el sitio de la aprendida hace más tiempo. Devuelve lo que
/// ocupa después.
pub fn suma(f: &mut [u8], n: usize, r: &[u8]) -> Option<usize> {
    Ficha::de(f.get(..n)?)?;
    if r.len() != N {
        return None;
    }
    let (hay, turno) = (f[9] as usize, f[10] as usize);
    let donde = if hay < APRENDIDAS { hay } else { turno };
    let i = CABEZA + (f[8] as usize + donde) * N;
    f.get_mut(i..i + N)?.copy_from_slice(r);
    f[9] = hay.max(donde + 1) as u8;
    f[10] = ((donde + 1) % APRENDIDAS) as u8;
    Some(n.max(i + N))
}

/// Las últimas imágenes que no bastaron para entrar, por si enseguida se escribe el PIN.
pub struct Recuerdo { r: [[u8; N]; Self::CABEN], vale: [bool; Self::CABEN], n: usize, ultima: u64 }
impl Default for Recuerdo { fn default() -> Self { Self::nuevo() } }
impl Recuerdo {
    pub const CABEN: usize = 6;
    const RATO: u64 = 20_000;
    pub const fn nuevo() -> Recuerdo { Recuerdo { r: [[0; N]; Self::CABEN], vale: [false; Self::CABEN], n: 0, ultima: 0 } }
    /// `registro`: lo que se parece `r` a lo que se registró. Una cada cuarto de segundo, para que no sean todas la misma.
    pub fn apunta(&mut self, r: &[u8], registro: i32, ms: u64) {
        let Ok(r) = <&[u8; N]>::try_from(r) else { return };
        if self.n > 0 && ms < self.ultima + 250 {
            return;
        }
        if ms > self.ultima + Self::RATO {
            self.n = 0;
        }
        if self.n == Self::CABEN {
            self.r.copy_within(1.., 0);
            self.vale.copy_within(1.., 0);
            self.n -= 1;
        }
        (self.r[self.n], self.vale[self.n], self.ultima) = (*r, registro >= APRENDE, ms);
        self.n += 1;
    }
    /// Las que se pueden aprender ahora: ninguna si hace rato, si son pocas o si la mayoría no se parecía (será otra persona).
    pub fn buenas(&self, ms: u64) -> impl Iterator<Item = &[u8; N]> {
        let n = if ms > self.ultima + Self::RATO { 0 } else { self.n };
        let si = self.vale[..n].iter().filter(|v| **v).count();
        let n = if si >= 3 && si * 3 >= n * 2 { n } else { 0 };
        self.r[..n].iter().zip(&self.vale).filter(|(_, v)| **v).map(|(r, _)| r)
    }
}

/// Lo que se contesta a cada imagen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fallo { Aun, Entra, SoloPin }
/// Para entrar hacen falta varias imágenes seguidas que se parezcan; y si muchas no se parecen, ya solo vale el PIN.
pub struct Juez { bien: u32, mal: u32, primera: u64, ultima: u64 }
impl Default for Juez { fn default() -> Self { Self::nuevo() } }
impl Juez {
    pub const SEGUIDAS: u32 = 3;
    pub const FALLOS: u32 = 100;
    pub const fn nuevo() -> Juez { Juez { bien: 0, mal: 0, primera: 0, ultima: 0 } }
    pub fn solo_pin(&self) -> bool { self.mal >= Self::FALLOS }
    /// Se ha escrito bien el PIN: cuenta nueva.
    pub fn con_pin(&mut self) { *self = Self::nuevo() }
    pub fn oye(&mut self, parecido: i32, ms: u64) -> Fallo {
        if self.solo_pin() {
            return Fallo::SoloPin;
        }
        // dos en el mismo instante no son dos imágenes
        if self.ultima != 0 && ms < self.ultima + 60 {
            return Fallo::Aun;
        }
        self.ultima = ms;
        if parecido < PIDE {
            self.bien = 0;
            self.mal += 1;
            return if self.solo_pin() { Fallo::SoloPin } else { Fallo::Aun };
        }
        if self.bien == 0 || ms > self.primera + 3000 {
            (self.bien, self.primera) = (0, ms);
        }
        self.bien += 1;
        if self.bien >= Self::SEGUIDAS {
            *self = Self::nuevo();
            return Fallo::Entra;
        }
        Fallo::Aun
    }
}
