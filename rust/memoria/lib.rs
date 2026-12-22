//! Memoria física: qué páginas están libres y cómo se reparten. Solo cuentas, sin tocar la memoria de verdad: se prueba en el
//! Mac contra un modelo sencillo (`tools/pruebas/memoria`). El enlace con el núcleo está en `rust/nucleo/memoria.rs`.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

/// Las páginas por debajo de esta (el primer MB) no se dan nunca en grupo.
const PRIMERA: usize = 256;
/// Las de los 4 GB en adelante. Las páginas sueltas (las de los programas) salen primero de aquí: hay aparatos que solo llegan a las
/// de abajo.
const ALTAS: usize = 1 << 20;
/// Bloques de 1, 2, 4… hasta 16384 páginas (64 MB).
const ORDENES: usize = 15;
const NIVELES: usize = 5;

/// Qué bloques de un tamaño están libres: un bit por bloque y, encima, un bit por cada palabra que tiene alguno. Encontrar el
/// primero cuesta mirar unas pocas palabras, haya la memoria que haya y esté como esté.
#[derive(Clone, Copy)]
struct Indice { bits: usize, nivel: [usize; NIVELES], alto: usize }
impl Indice {
    /// Uno para `bits` bloques que empieza en la palabra `sitio`, y la palabra siguiente a su última.
    const fn nuevo(bits: usize, sitio: usize) -> (Self, usize) {
        let mut i = Indice { bits, nivel: [0; NIVELES], alto: 0 };
        let (mut n, mut s) = (bits, sitio);
        loop {
            n = n.div_ceil(64);
            i.nivel[i.alto] = s;
            i.alto += 1;
            s += n;
            if n <= 1 {
                return (i, s);
            }
        }
    }
    fn esta(&self, m: &[u64], i: usize) -> bool { i < self.bits && m[self.nivel[0] + i / 64] >> (i % 64) & 1 != 0 }
    fn pon(&self, m: &mut [u64], mut i: usize) {
        for s in &self.nivel[..self.alto] {
            let p = &mut m[s + i / 64];
            let habia = *p != 0;
            *p |= 1 << (i % 64);
            if habia {
                return;
            }
            i /= 64;
        }
    }
    fn quita(&self, m: &mut [u64], mut i: usize) {
        for s in &self.nivel[..self.alto] {
            let p = &mut m[s + i / 64];
            *p &= !(1 << (i % 64));
            if *p != 0 {
                return;
            }
            i /= 64;
        }
    }
    /// El primero a partir de `desde`: se sube hasta una palabra que tenga alguno y se baja por ella.
    fn primero(&self, m: &[u64], desde: usize) -> Option<usize> {
        let (mut i, mut n, mut bits) = (desde, 0, self.bits);
        loop {
            if n == self.alto || i >= bits {
                return None;
            }
            let p = m[self.nivel[n] + i / 64] >> (i % 64);
            if p != 0 {
                i += p.trailing_zeros() as usize;
                break;
            }
            (i, n, bits) = (i / 64 + 1, n + 1, bits.div_ceil(64));
        }
        for s in self.nivel[..n].iter().rev() {
            i = i * 64 + m[s + i].trailing_zeros() as usize;
        }
        Some(i)
    }
}

/// Las páginas físicas. Las libres están agrupadas en bloques que miden una potencia de dos y empiezan en un múltiplo de su medida;
/// al soltar una se junta con su vecina. Se coge siempre del bloque más pequeño que sirva: las páginas sueltas rellenan los huecos
/// pequeños y los grandes se conservan. Pedir y soltar cuesta lo mismo recién arrancado que después de días de uso.
pub struct Paginas<'a> {
    /// Primero, un bit por página (1 ocupada); detrás, los índices.
    mapa: &'a mut [u64],
    orden: [Indice; ORDENES],
    tope: usize,
    libres: usize,
    /// Cuántas se han soltado en total, y la última vez que no hubo sitio para un grupo: de cuántas era y cuánto valía esto.
    sueltas: usize,
    sin_sitio: (usize, usize),
}

const fn indices(tope: usize) -> ([Indice; ORDENES], usize) {
    let mut o = [Indice { bits: 0, nivel: [0; NIVELES], alto: 0 }; ORDENES];
    let (mut k, mut s) = (0, tope.div_ceil(64));
    while k < ORDENES {
        (o[k], s) = Indice::nuevo(tope.div_ceil(1 << k), s);
        k += 1;
    }
    (o, s)
}
/// Las palabras de 64 bits que hacen falta para llevar la cuenta de `tope` páginas.
pub const fn palabras(tope: usize) -> usize { indices(tope).1 }

impl<'a> Paginas<'a> {
    /// Se crea con todo ocupado y se van soltando las que existen. `mapa` tiene que tener al menos `palabras(tope)`.
    pub fn nuevas(mapa: &'a mut [u64], tope: usize) -> Self {
        let (orden, hacen_falta) = indices(tope);
        assert!(hacen_falta <= mapa.len());
        let (ocupadas, resto) = mapa.split_at_mut(tope.div_ceil(64));
        ocupadas.fill(!0);
        resto.fill(0);
        Paginas { mapa, orden, tope, libres: 0, sueltas: 0, sin_sitio: (usize::MAX, 0) }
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
    fn marca(&mut self, a: usize, z: usize, ocupada: bool) {
        let mut p = a;
        while p < z {
            let n = (64 - p % 64).min(z - p);
            let m = (!0 >> (64 - n)) << (p % 64);
            if ocupada { self.mapa[p / 64] |= m } else { self.mapa[p / 64] &= !m }
            p += n;
        }
    }
    /// Pone `a..z` entre los bloques libres, juntando los que sean vecinos.
    fn agrupa(&mut self, mut a: usize, z: usize) {
        while a < z {
            let mut o = (a.trailing_zeros().min((z - a).ilog2()) as usize).min(ORDENES - 1);
            let mut b = a >> o;
            a += 1 << o;
            while o + 1 < ORDENES && self.orden[o].esta(self.mapa, b ^ 1) {
                self.orden[o].quita(self.mapa, b ^ 1);
                (b, o) = (b >> 1, o + 1);
            }
            self.orden[o].pon(self.mapa, b);
        }
    }
    /// Saca `a..z`, que están libres y dentro del bloque `b` de orden `o`. Lo que sobra del bloque sigue libre.
    fn saca(&mut self, o: usize, b: usize, a: usize, z: usize) {
        self.orden[o].quita(self.mapa, b);
        self.marca(a, z, true);
        self.agrupa(b << o, a);
        self.agrupa(z, (b + 1) << o);
        self.libres -= z - a;
    }

    /// Una página: de las altas si hay, y del bloque más pequeño.
    pub fn pide(&mut self) -> Option<usize> {
        for desde in [ALTAS, 0] {
            for o in 0..ORDENES {
                if let Some(b) = self.orden[o].primero(self.mapa, desde >> o) {
                    self.saca(o, b, b << o, (b << o) + 1);
                    return Some(b << o);
                }
            }
        }
        None
    }
    /// `n` páginas seguidas por debajo de `limite`, empezando en un múltiplo de `multiplo`. Si se puede, por debajo de los 4 GB.
    pub fn pide_seguidas(&mut self, n: usize, limite: usize, multiplo: usize) -> Option<usize> {
        let (tope, m) = (limite.min(self.tope), multiplo.max(1));
        if n == 0 || n > self.libres {
            return None;
        }
        let k = n.checked_next_power_of_two()?.max(m);
        if m.is_power_of_two() && k < 1 << ORDENES {
            for hasta in [tope.min(ALTAS), tope] {
                for o in k.ilog2() as usize..ORDENES {
                    let Some(b) = self.orden[o].primero(self.mapa, PRIMERA.div_ceil(1 << o)) else { continue };
                    let a = b << o;
                    if a + n <= hasta {
                        self.saca(o, b, a, a + n);
                        return Some(a);
                    }
                }
            }
        }
        // no hay un bloque así: puede que sí unas seguidas a caballo entre varios. Es lento, y si acaba de no haber, no se repite
        if limite >= self.tope && n >= self.sin_sitio.0 && self.sueltas - self.sin_sitio.1 < 256 {
            return None;
        }
        let r = self.rebusca(n, tope, m);
        match r {
            Some(a) => {
                let mut p = a;
                while p < a + n {
                    let (o, b) = (0..ORDENES).map(|o| (o, p >> o)).find(|&(o, b)| self.orden[o].esta(self.mapa, b))?;
                    let z = ((b + 1) << o).min(a + n);
                    self.saca(o, b, p, z);
                    p = z;
                }
            }
            None if limite >= self.tope => self.sin_sitio = (n, self.sueltas),
            None => {}
        }
        r
    }
    /// El primer sitio con `n` libres seguidas, mirándolas todas.
    fn rebusca(&self, n: usize, tope: usize, m: usize) -> Option<usize> {
        let mut p = PRIMERA;
        loop {
            p = self.busca(p, tope)?.checked_next_multiple_of(m)?;
            let fin = p.checked_add(n).filter(|f| *f <= tope)?;
            let q = self.hasta_donde(p, fin);
            if q == fin {
                return Some(p);
            }
            p = q + 1;
        }
    }
    /// Devuelve una página. `false` si ya estaba libre o no existe: no se toca nada.
    pub fn suelta(&mut self, p: usize) -> bool { p < self.tope && self.suelta_tramo(p, p + 1) == 1 }
    /// Devuelve `a..z` de una vez y dice cuántas eran: las que ya estaban libres o no existen no se tocan.
    pub fn suelta_tramo(&mut self, mut a: usize, z: usize) -> usize {
        let (z, mut n) = (z.min(self.tope), 0);
        while a < z {
            let ocupada = self.hasta_donde(a, z);
            let libre = self.busca(ocupada, z).unwrap_or(z);
            self.marca(ocupada, libre, false);
            self.agrupa(ocupada, libre);
            n += libre - ocupada;
            a = libre;
        }
        self.libres += n;
        self.sueltas += n;
        n
    }
    /// Para las pruebas: cada página libre está en un bloque y solo en uno, y no quedan vecinos sin juntar.
    pub fn repasa(&self) -> bool {
        let mut n = 0;
        for (o, x) in self.orden.iter().enumerate() {
            let mut b = 0;
            while let Some(i) = x.primero(self.mapa, b) {
                let bien = (i << o..(i + 1) << o).all(|p| !self.ocupada(p));
                if !bien || (o + 1 < ORDENES && x.esta(self.mapa, i ^ 1)) {
                    return false;
                }
                n += 1 << o;
                b = i + 1;
            }
        }
        n == self.libres && n == (0..self.tope).filter(|p| !self.ocupada(*p)).count()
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
        let mut m = vec![0u64; palabras(tope)];
        let mut p = Paginas::nuevas(&mut m, tope);
        p.suelta_tramo(0, tope);
        assert!(p.repasa());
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
            assert_eq!(p.suelta_tramo(770, 2000), 229);
            assert_eq!((770..1000).filter(|i| *i != 777).map(|_| p.pide().unwrap()).count(), 229);
            assert!(p.pide().is_some() && p.pide().is_none());
            (0..1000).for_each(|i| assert!(p.suelta(i)));
            assert!(p.repasa());
        });
    }
    #[test]
    fn seguidas_alineadas_y_por_debajo_del_limite() {
        con(4096, |p| {
            for (n, m) in [(8, 8), (3, 1), (8, 8), (5, 1), (5, 64), (200, 1)] {
                let a = p.pide_seguidas(n, usize::MAX, m).unwrap();
                assert!(a >= PRIMERA && a % m == 0 && p.repasa());
            }
            assert_eq!(p.pide_seguidas(100, 300, 1), None);
            assert_eq!(p.pide_seguidas(4097, usize::MAX, 1), None);
            assert_eq!(p.pide_seguidas(usize::MAX, usize::MAX, 64), None);
            assert_eq!(p.pide_seguidas(0, usize::MAX, 1), None);
            assert_eq!(p.libres(), 4096 - 229);
        });
        // un grupo mayor que el bloque más grande, y otro que no empieza donde empieza un bloque
        con(100_000, |p| assert!(p.pide_seguidas(70_000, usize::MAX, 1).is_some() && p.repasa()));
        con(1024, |p| {
            while p.pide().is_some() {}
            p.suelta_tramo(509, 518);
            assert_eq!((p.pide_seguidas(9, usize::MAX, 1), p.libres()), (Some(509), 0));
        });
    }
    /// Las sueltas, de arriba si hay; las seguidas, de abajo.
    #[test]
    fn la_memoria_baja_se_guarda() {
        con(ALTAS + 1000, |p| {
            (0..1000).for_each(|_| assert!(p.pide().unwrap() >= ALTAS));
            assert!(p.pide().unwrap() < ALTAS);
            assert!(p.pide_seguidas(16, usize::MAX, 16).unwrap() < ALTAS);
        });
    }
    /// Lo que pasa en una sesión larga: se usa toda la memoria varias veces y quedan huecos por todas partes. Antes cada grupo de
    /// páginas volvía a recorrerlos todos; ahora no puede notarse.
    #[test]
    fn el_uso_no_lo_hace_mas_lento() {
        con(1 << 22, |p| {
            let mide = |p: &mut Paginas| {
                let t = std::time::Instant::now();
                for _ in 0..20_000 {
                    let a = p.pide_seguidas(9, usize::MAX, 1).unwrap();
                    p.suelta_tramo(a, a + 9);
                }
                t.elapsed()
            };
            let nueva = mide(p);
            let mut mias: Vec<usize> = (0..3_900_000).map(|_| p.pide().unwrap()).collect();
            for vuelta in 0..3 {
                mias.iter().skip(vuelta).step_by(3).for_each(|i| assert!(p.suelta(*i)));
                mias.iter_mut().skip(vuelta).step_by(3).for_each(|i| *i = p.pide().unwrap());
            }
            mias.iter().step_by(3).for_each(|i| assert!(p.suelta(*i)));
            let usada = mide(p);
            assert!(usada < nueva * 20 + std::time::Duration::from_millis(20), "{nueva:?} {usada:?}");
        });
    }
    #[test]
    fn cada_cosa_en_su_clase() {
        assert_eq!([1, 32, 33, 2048].map(clase), [Some(0), Some(0), Some(1), Some(6)]);
        assert_eq!(clase(2049), None);
    }
}
