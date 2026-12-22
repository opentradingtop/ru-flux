//! Seno, coseno, exponencial y logaritmo: el núcleo de Rust sin sistema no los trae.
use core::f64::consts::{LN_2, PI};

pub fn seno(x: f64) -> f64 {
    let v = x / PI;
    let k = (v + if v < 0.0 { -0.5 } else { 0.5 }) as i64;
    let y = x - k as f64 * PI; // entre -π/2 y π/2
    let (y2, mut t, mut s) = (y * y, y, y);
    for n in 1..11 {
        t *= -y2 / ((2 * n) * (2 * n + 1)) as f64;
        s += t;
    }
    if k & 1 == 0 { s } else { -s }
}
pub fn coseno(x: f64) -> f64 { seno(x + PI / 2.0) }
pub fn exp(x: f64) -> f64 {
    let k = (x / LN_2 + if x < 0.0 { -0.5 } else { 0.5 }) as i64;
    let y = x - k as f64 * LN_2;
    let (mut t, mut s) = (1.0, 1.0);
    for n in 1..16 {
        t *= y / n as f64;
        s += t;
    }
    if k < -1022 { 0.0 } else { s * f64::from_bits(((k.min(1023) + 1023) as u64) << 52) }
}
pub fn ln(x: f64) -> f64 {
    if x <= 0.0 { return -700.0; }
    let b = x.to_bits();
    let mut e = ((b >> 52) & 0x7FF) as i64 - 1023;
    let mut m = f64::from_bits(b & !(0x7FF << 52) | 1023 << 52);
    if m > 1.5 { m /= 2.0; e += 1; }
    let z = (m - 1.0) / (m + 1.0);
    let (z2, mut t, mut s) = (z * z, z, z);
    for n in 1..14 {
        t *= z2;
        s += t / (2 * n + 1) as f64;
    }
    2.0 * s + e as f64 * LN_2
}
pub fn raiz(x: f64) -> f64 { if x <= 0.0 { 0.0 } else { exp(ln(x) / 2.0) } }
/// De decibelios a veces.
pub fn veces(db: f64) -> f64 { exp(db * core::f64::consts::LN_10 / 20.0) }
/// De veces a decibelios.
pub fn decibelios(v: f64) -> f64 { ln(v) * 20.0 / core::f64::consts::LN_10 }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn como_las_de_siempre() {
        for i in -4000..4000 {
            let x = i as f64 / 97.0;
            assert!((seno(x) - x.sin()).abs() < 1e-9, "seno {x}");
            assert!((coseno(x) - x.cos()).abs() < 1e-9);
            assert!((exp(x / 3.0) / (x / 3.0).exp() - 1.0).abs() < 1e-10);
            if x > 0.0 { assert!((ln(x) - x.ln()).abs() < 1e-10); assert!((raiz(x) - x.sqrt()).abs() < 1e-9); }
        }
        assert!((veces(6.0206) - 2.0).abs() < 1e-4 && (decibelios(0.1) + 20.0).abs() < 1e-9 && exp(-800.0) == 0.0);
    }
}
