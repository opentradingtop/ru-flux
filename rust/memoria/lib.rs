//! Memoria física: qué páginas están libres y cómo se reparten. Solo cuentas, sin tocar la memoria de verdad: se prueba en el
//! Mac contra la versión en C (`tools/pruebas/memoria`). El enlace con el núcleo está en `rust/nucleo/memoria.rs`.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

/// Las páginas por debajo de esta (el primer MB) no se dan nunca en grupo.
const PRIMERA: usize = 256;

/// Un bit por página: 1 ocupada. Se crea con todo ocupado y se van liberando las que existen.
pub struct Paginas<'a> {
    mapa: &'a mut [u64],
    tope: usize,
    libres: usize,
    sigue: usize,
}

impl<'a> Paginas<'a> {
    /// `mapa` tiene que abarcar `tope` páginas.
    pub fn nuevas(mapa: &'a mut [u64], tope: usize) -> Self {
        assert!(tope <= mapa.len() * 64);
        mapa.fill(!0);
        Paginas { mapa, tope, libres: 0, sigue: 0 }
    }
    pub fn libres(&self) -> usize { self.libres }
    pub fn tope(&self) -> usize { self.tope }
    pub fn ocupada(&self, p: usize) -> bool { p >= self.tope || self.mapa[p / 64] >> (p % 64) & 1 != 0 }

    /// La primera libre en `desde..hasta`. Salta de 64 en 64 lo que está lleno.
    fn busca(&self, desde: usize, hasta: usize) -> Option<usize> {
        let mut p = desde;
        while p < hasta {
            let huecos = !self.mapa[p / 64] >> (p % 64);
            if huecos != 0 {
                let q = p + huecos.trailing_zeros() as usize;
                return (q < hasta).then_some(q);
            }
            p = (p / 64 + 1) * 64;
        }
        None
    }
    /// La primera ocupada en `desde..hasta`, o `hasta`.
    fn hasta_donde(&self, desde: usize, hasta: usize) -> usize {
        let mut p = desde;
        while p < hasta {
            let llenas = self.mapa[p / 64] >> (p % 64);
            if llenas != 0 {
                return hasta.min(p + llenas.trailing_zeros() as usize);
            }
            p = (p / 64 + 1) * 64;
        }
        hasta
    }

    /// Una página, siguiendo por donde se quedó la vez anterior.
    pub fn pide(&mut self) -> Option<usize> {
        let p = self.busca(self.sigue, self.tope).or_else(|| self.busca(0, self.sigue.min(self.tope)))?;
        self.mapa[p / 64] |= 1 << (p % 64);
        self.libres -= 1;
        self.sigue = p + 1;
        Some(p)
    }
    /// `n` páginas seguidas por debajo de `limite`, empezando en un múltiplo de `multiplo`: el primer sitio que valga.
    pub fn pide_seguidas(&mut self, n: usize, limite: usize, multiplo: usize) -> Option<usize> {
        let (limite, m) = (limite.min(self.tope), multiplo.max(1));
        if n == 0 {
            return None;
        }
        let mut p = PRIMERA;
        loop {
            p = self.busca(p, limite)?.checked_next_multiple_of(m)?;
            let fin = p.checked_add(n).filter(|f| *f <= limite)?;
            let q = self.hasta_donde(p, fin);
            if q == fin {
                (p..fin).for_each(|i| self.mapa[i / 64] |= 1 << (i % 64));
                self.libres -= n;
                return Some(p);
            }
            p = q + 1;
        }
    }
    /// Devuelve una página. `false` si ya estaba libre o no existe: no se toca nada.
    pub fn suelta(&mut self, p: usize) -> bool {
        if p >= self.tope || !self.ocupada(p) {
            return false;
        }
        self.mapa[p / 64] &= !(1 << (p % 64));
        self.libres += 1;
        true
    }
}

/// Tamaños de los trozos pequeños: 32, 64… 2048 bytes. Lo que no cabe en el mayor va a páginas enteras.
pub const CLASES: usize = 7;
pub const fn medida(clase: usize) -> usize { 32 << clase }
/// El trozo más pequeño en el que caben `n` bytes.
pub fn clase(n: usize) -> Option<usize> { (0..CLASES).find(|c| n <= medida(*c)) }

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con(tope: usize, f: impl FnOnce(&mut Paginas)) {
        let mut m = vec![0u64; tope.div_ceil(64)];
        let mut p = Paginas::nuevas(&mut m, tope);
        (0..tope).for_each(|i| assert!(p.suelta(i)));
        f(&mut p);
    }
    #[test]
    fn da_todas_una_vez_y_se_acaban() {
        con(1000, |p| {
            let mut v: Vec<_> = (0..1000).map(|_| p.pide().unwrap()).collect();
            assert_eq!((p.pide(), p.libres()), (None, 0));
            v.sort();
            v.dedup();
            assert_eq!(v.len(), 1000);
            assert!(p.suelta(777) && !p.suelta(777) && !p.suelta(1000) && !p.suelta(usize::MAX));
            assert_eq!((p.pide(), p.pide()), (Some(777), None));
        });
    }
    #[test]
    fn seguidas_alineadas_y_por_debajo_del_limite() {
        con(4096, |p| {
            assert_eq!(p.pide_seguidas(8, usize::MAX, 8), Some(256));
            assert_eq!(p.pide_seguidas(3, usize::MAX, 1), Some(264));
            assert_eq!(p.pide_seguidas(8, usize::MAX, 8), Some(272));
            assert_eq!(p.pide_seguidas(5, usize::MAX, 1), Some(267));
            assert_eq!(p.pide_seguidas(100, 300, 1), None);
            assert_eq!(p.pide_seguidas(4097, usize::MAX, 1), None);
            assert_eq!(p.pide_seguidas(usize::MAX, usize::MAX, 64), None);
            assert_eq!(p.pide_seguidas(0, usize::MAX, 1), None);
            assert_eq!(p.libres(), 4096 - 24);
        });
    }
    #[test]
    fn cada_cosa_en_su_clase() {
        assert_eq!([1, 32, 33, 2048].map(clase), [Some(0), Some(0), Some(1), Some(6)]);
        assert_eq!(clase(2049), None);
    }
}
