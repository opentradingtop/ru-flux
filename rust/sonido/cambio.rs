//! Cambiar de forma el sonido: de lo que usa un programa a lo de la tarjeta (48 kHz, 16 bits y dos lados) y al revés. Lo usa el módulo de
//! ALSA (`rust/polen/alsa.rs`). Entre dos cuadros se va en línea recta.

/// Un cuadro de la tarjeta.
pub type Cuadro = [i16; 2];
pub const RITMO: u32 = 48000;

/// Cómo guarda un programa las muestras.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Forma { pub decimal: bool, pub lados: u8 }
impl Forma {
    /// Lo que ocupa un cuadro.
    pub const fn mide(self) -> usize { (if self.decimal { 4 } else { 2 }) * self.lados as usize }
    /// `b`: un cuadro entero, o no hay nada que leer.
    pub fn lee(self, b: &[u8]) -> Cuadro {
        let una = |i: usize| -> i16 {
            if self.decimal {
                let x = b.get(i * 4..i * 4 + 4).and_then(|b| b.try_into().ok()).map_or(0.0, f32::from_le_bytes) * 32768.0;
                (if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i16 // el paso a entero recorta lo que se sale, y lo que no es un número es 0
            } else {
                b.get(i * 2..i * 2 + 2).and_then(|b| b.try_into().ok()).map_or(0, i16::from_le_bytes)
            }
        };
        let a = una(0);
        [a, if self.lados == 1 { a } else { una(1) }]
    }
    pub fn escribe(self, c: Cuadro, b: &mut [u8]) {
        let v = if self.lados == 1 { [((c[0] as i32 + c[1] as i32) / 2) as i16, 0] } else { c };
        let m = if self.decimal { 4 } else { 2 };
        for (x, b) in v.into_iter().zip(b[..self.mide()].chunks_exact_mut(m)) {
            if self.decimal { b.copy_from_slice(&(x as f32 / 32768.0).to_le_bytes()) } else { b.copy_from_slice(&x.to_le_bytes()) }
        }
    }
}

/// Cambia la frecuencia, sin perder la cuenta entre un trozo y el siguiente.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Ritmo {
    de: u64,
    a: u64,
    /// Por dónde va entre `antes` y `ahora`, en `a`-avos. De `a` en adelante hace falta otro cuadro.
    fase: u64,
    antes: Cuadro,
    ahora: Cuadro,
}
impl Ritmo {
    pub const fn nuevo(de: u32, a: u32) -> Ritmo { Ritmo { de: if de == 0 { 1 } else { de as u64 }, a: if a == 0 { 1 } else { a as u64 }, fase: if a == 0 { 1 } else { a as u64 }, antes: [0; 2], ahora: [0; 2] } }
    fn igual(&self) -> bool { self.de == self.a }
    /// Cuántos cuadros tienen que entrar para que salgan `n`.
    pub fn hacen_falta(&self, n: u64) -> u64 { if n == 0 || self.igual() { n } else { (self.fase + (n - 1) * self.de) / self.a } }
    /// Cuántos pueden salir si entran `n`.
    pub fn salen(&self, n: u64) -> u64 {
        if self.igual() {
            return n;
        }
        ((n + 1) * self.a).checked_sub(1 + self.fase).map_or(0, |x| x / self.de + 1)
    }
    fn toma(&mut self, c: Cuadro) {
        (self.antes, self.ahora) = (self.ahora, c);
        self.fase -= self.a;
    }
    fn da(&mut self) -> Cuadro {
        let (f, a) = (self.fase as i64, self.a as i64);
        let v = core::array::from_fn(|i| (self.antes[i] as i64 + (self.ahora[i] as i64 - self.antes[i] as i64) * f / a) as i16);
        self.fase += self.de;
        v
    }
    /// Entra un cuadro y salen los que toquen.
    pub fn mete(&mut self, c: Cuadro, mut sale: impl FnMut(Cuadro)) {
        if self.igual() {
            return sale(c);
        }
        self.toma(c);
        while self.fase < self.a {
            let v = self.da();
            sale(v);
        }
    }
    /// Sale un cuadro, pidiendo los que hagan falta.
    pub fn saca(&mut self, mut entra: impl FnMut() -> Cuadro) -> Cuadro {
        if self.igual() {
            return entra();
        }
        while self.fase >= self.a {
            self.toma(entra());
        }
        self.da()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const PARES: [(u32, u32); 8] = [(48000, 48000), (44100, 48000), (48000, 44100), (8000, 48000), (48000, 8000), (96000, 48000), (48000, 96000), (11025, 48000)];
    #[test]
    fn las_cuentas_cuadran() {
        for (de, a) in PARES {
            // metiendo: lo que se anuncia es lo que sale
            let mut r = Ritmo::nuevo(de, a);
            let mut total = 0;
            for trozo in [1u64, 7, 512, 3, 1024, 2, 999] {
                let dice = r.salen(trozo);
                let mut n = 0;
                (0..trozo).for_each(|_| r.mete([1, 1], |_| n += 1));
                assert_eq!(n, dice, "{de} {a} {trozo}");
                total += n;
            }
            let bien = 2548 * a as u64 / de as u64;
            assert!(total.abs_diff(bien) <= 1 + (a / de) as u64, "{de} {a}: {total} {bien}");
            // sacando: se piden exactamente los anunciados, y con esos no sale ni uno más
            let mut r = Ritmo::nuevo(de, a);
            for trozo in [1u64, 5, 480, 2, 1024, 777] {
                let dice = r.hacen_falta(trozo);
                assert!(r.salen(dice) >= trozo && (dice == 0 || r.salen(dice - 1) < trozo), "{de} {a} {trozo}");
                let mut n = 0;
                (0..trozo).for_each(|_| { r.saca(|| { n += 1; [0, 0] }); });
                assert_eq!(n, dice, "{de} {a} {trozo}");
            }
        }
    }
    #[test]
    fn el_tono_sigue_igual() {
        for (de, a) in PARES {
            let onda = |i: u32| { let x = (i as f64 * 440.0 * std::f64::consts::TAU / de as f64).sin() * 12000.0; [x as i16, -x as i16] };
            let mut r = Ritmo::nuevo(de, a);
            let mut v = Vec::new();
            (0..de).for_each(|i| r.mete(onda(i), |c| v.push(c)));
            assert!(v.iter().all(|c| (c[0] as i32 + c[1] as i32).abs() <= 1));
            let cruces = v.windows(2).filter(|w| (w[0][0] < 0) != (w[1][0] < 0)).count();
            assert!(cruces.abs_diff(880) <= 2, "{de} {a}: {cruces}");
            assert!((11000..=12000).contains(&v.iter().map(|c| c[0]).max().unwrap()), "{de} {a}");
            // y sacando sale lo mismo que metiendo
            let (mut r, mut i) = (Ritmo::nuevo(de, a), 0);
            let w: Vec<Cuadro> = (0..v.len() / 2).map(|_| r.saca(|| { i += 1; onda(i - 1) })).collect();
            assert_eq!(w[..], v[..w.len()], "{de} {a}");
        }
    }
    #[test]
    fn formas() {
        let (d2, e2, d1, e1) = (Forma { decimal: true, lados: 2 }, Forma { decimal: false, lados: 2 }, Forma { decimal: true, lados: 1 }, Forma { decimal: false, lados: 1 });
        assert_eq!([d2, e2, d1, e1].map(Forma::mide), [8, 4, 4, 2]);
        for f in [d2, e2] {
            for c in [[0, 0], [1, -1], [i16::MAX, i16::MIN], [12345, -999]] {
                let mut b = [0; 8];
                f.escribe(c, &mut b);
                assert_eq!(f.lee(&b), c, "{f:?}");
            }
        }
        for f in [d1, e1] {
            let mut b = [0; 4];
            f.escribe([100, 300], &mut b);
            assert_eq!(f.lee(&b), [200, 200]);
            f.escribe([i16::MIN, i16::MIN], &mut b);
            assert_eq!(f.lee(&b), [i16::MIN; 2]);
        }
        // lo que se sale se recorta, y lo que no es un número es silencio
        let b = |x: f32| x.to_le_bytes();
        assert_eq!([d1.lee(&b(7.5)), d1.lee(&b(-7.5)), d1.lee(&b(f32::NAN)), d1.lee(&b(1.0)), d1.lee(&[])].map(|c| c[0]), [i16::MAX, i16::MIN, 0, i16::MAX, 0]);
    }
}
