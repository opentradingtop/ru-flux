//! El espectro que baila en la pantalla: 1.024 muestras, cuánto hay de cada frecuencia, y repartido en barras como lo reparte el oído.
use crate::mate::{coseno, decibelios, exp, ln, seno};
use alloc::vec::Vec;
use core::f64::consts::PI;

pub const N: usize = 1024;
pub const BARRAS: usize = 24;
pub struct Espectro { giro: Vec<(f32, f32)>, ventana: Vec<f32>, barra: [(usize, usize); BARRAS] }
impl Espectro {
    /// `hz`: a cómo van las muestras.
    pub fn nuevo(hz: u32) -> Espectro {
        let giro = (0..N / 2).map(|i| { let a = -2.0 * PI * i as f64 / N as f64; (coseno(a) as f32, seno(a) as f32) }).collect();
        let ventana = (0..N).map(|i| (0.5 - 0.5 * coseno(2.0 * PI * i as f64 / N as f64)) as f32).collect();
        // de 50 a 17.000 Hz, cada barra las mismas veces más que la anterior
        let en = |k: usize| exp(ln(50.0) + (ln(17000.0) - ln(50.0)) * k as f64 / BARRAS as f64) * N as f64 / hz as f64;
        let mut antes = 1;
        let barra = core::array::from_fn(|k| {
            let a = (en(k) as usize).max(antes).min(N / 2 - 1);
            let b = (en(k + 1) as usize).max(a + 1).min(N / 2);
            antes = b;
            (a, b)
        });
        Espectro { giro, ventana, barra }
    }
    /// Lo alta que va cada barra, de 0 a 100.
    pub fn mide(&self, m: &[f32]) -> [u8; BARRAS] {
        let mut v = alloc::vec![(0.0f32, 0.0f32); N];
        for (i, (&x, &w)) in m.iter().zip(&self.ventana).enumerate() { v[i.reverse_bits() >> (usize::BITS - N.trailing_zeros())] = (x * w, 0.0); }
        let mut l = 2;
        while l <= N {
            for t in v.chunks_exact_mut(l) {
                let (a, b) = t.split_at_mut(l / 2);
                for (k, (p, q)) in a.iter_mut().zip(b).enumerate() {
                    let g = self.giro[k * (N / l)];
                    let r = (q.0 * g.0 - q.1 * g.1, q.0 * g.1 + q.1 * g.0);
                    (*p, *q) = ((p.0 + r.0, p.1 + r.1), (p.0 - r.0, p.1 - r.1));
                }
            }
            l *= 2;
        }
        core::array::from_fn(|k| {
            let (a, b) = self.barra[k];
            let e = v[a..b].iter().map(|c| c.0 * c.0 + c.1 * c.1).fold(0.0f32, f32::max) as f64;
            // los agudos llevan menos fuerza: se les ayuda un poco, para que se muevan todas
            let db = decibelios(e.max(1e-12)) / 2.0 - 48.2 + k as f64 * 0.7;
            ((db + 54.0) / 54.0 * 100.0).clamp(0.0, 100.0) as u8
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn cada_tono_en_su_barra() {
        let e = Espectro::nuevo(48000);
        let mide = |f: f64, v: f32| e.mide(&(0..N).map(|i| (2.0 * PI * f * i as f64 / 48000.0).sin() as f32 * v).collect::<Vec<_>>());
        let mut antes = 0;
        for f in [60.0, 200.0, 500.0, 1000.0, 3000.0, 8000.0, 15000.0] {
            let b = mide(f, 0.9);
            let k = (0..BARRAS).max_by_key(|&i| b[i]).unwrap();
            assert!(b[k] >= 85 && (k > antes || f == 60.0), "{f}: {k} {b:?}");
            assert!((0..BARRAS).filter(|&i| i.abs_diff(k) > 6).all(|i| b[i] < 40), "{f}: {b:?}");
            antes = k;
        }
        assert_eq!(mide(1000.0, 0.0), [0; BARRAS]);
        assert!(mide(1000.0, 0.05).iter().max() < mide(1000.0, 0.5).iter().max());
        assert_eq!(e.mide(&[]), [0; BARRAS]);
    }
}
