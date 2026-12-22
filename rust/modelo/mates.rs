//! Las cuentas con decimales que hacen falta, sin biblioteca de matemáticas (los programas de Ru Flux no la tienen).

/// Raíz cuadrada.
#[inline]
pub fn raiz(x: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        use core::arch::x86_64::*;
        // SEGURIDAD: SSE2 lo tienen todos los de 64 bits.
        unsafe { _mm_cvtss_f32(_mm_sqrt_ss(_mm_set_ss(x))) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        if x <= 0.0 {
            return 0.0;
        }
        let mut r = f64::from_bits(((x as f64).to_bits() >> 1) + (1023 << 51));
        for _ in 0..4 {
            r = 0.5 * (r + x as f64 / r);
        }
        r as f32
    }
}
/// e elevado a `x`, con siete cifras buenas. Fuera de rango da el número más pequeño o el más grande que cabe.
#[inline]
pub fn exp(x: f32) -> f32 {
    let x = x.clamp(-87.0, 88.0);
    let n = (x * core::f32::consts::LOG2_E + if x < 0.0 { -0.5 } else { 0.5 }) as i32;
    let r = x - n as f32 * 0.693_359_4 + n as f32 * 2.121_944_4e-4;
    let p = 1.0 + r * (1.0 + r * (0.5 + r * (0.166_666_67 + r * (0.041_666_67 + r * (0.008_333_334 + r * 0.001_388_889)))));
    p * f32::from_bits(((n + 127) as u32) << 23)
}
/// Seno y coseno.
pub fn seno_coseno(x: f64) -> (f32, f32) {
    use core::f64::consts::{FRAC_PI_2, TAU};
    let vueltas = (x / TAU) as i64;
    let mut x = x - vueltas as f64 * TAU;
    if x < 0.0 {
        x += TAU;
    }
    let cuarto = (x / FRAC_PI_2) as i32;
    let y = x - cuarto as f64 * FRAC_PI_2;
    let (mut s, mut c, mut t, y2) = (0.0, 0.0, 1.0, y * y);
    for k in 0..12 {
        c += t;
        t *= y / (2 * k + 1) as f64;
        s += t;
        t *= -y / (2 * k + 2) as f64;
        let _ = y2;
    }
    let (s, c) = (s as f32, c as f32);
    match cuarto & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}
/// Logaritmo natural de un número mayor que cero.
pub fn ln(x: f64) -> f64 {
    let b = x.to_bits();
    let mut e = (b >> 52 & 2047) as i64 - 1023;
    let mut m = f64::from_bits(b & !(2047 << 52) | 1023 << 52);
    if m > core::f64::consts::SQRT_2 {
        m /= 2.0;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let (mut s, mut p) = (0.0, t);
    for k in 0..16 {
        s += p / (2 * k + 1) as f64;
        p *= t * t;
    }
    2.0 * s + e as f64 * core::f64::consts::LN_2
}
/// e elevado a `x`, con todos los decimales (para las frecuencias).
pub fn exp64(x: f64) -> f64 {
    let n = (x / core::f64::consts::LN_2 + if x < 0.0 { -0.5 } else { 0.5 }) as i64;
    let r = x - n as f64 * core::f64::consts::LN_2;
    let (mut s, mut t) = (0.0, 1.0);
    for k in 1..20 {
        s += t;
        t *= r / k as f64;
    }
    if n < -1000 { 0.0 } else { s * f64::from_bits(((n.min(1000) + 1023) as u64) << 52) }
}
/// Convierte puntuaciones en probabilidades que suman uno.
pub fn reparte(v: &mut [f32]) {
    let mayor = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut suma = 0.0;
    for x in v.iter_mut() {
        *x = exp(*x - mayor);
        suma += *x;
    }
    for x in v.iter_mut() {
        *x /= suma;
    }
}
/// Medio número (16 bits) a número entero de 32.
#[inline]
pub fn de_medio(h: u16) -> f32 {
    let (s, e, m) = ((h as u32 & 0x8000) << 16, h as u32 >> 10 & 31, h as u32 & 0x3FF);
    f32::from_bits(match e {
        0 => return f32::from_bits(s | (m as f32 / 16_777_216.0).to_bits()),
        31 => s | 0x7F80_0000 | m << 13,
        _ => s | (e + 112) << 23 | m << 13,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn cuentas() {
        for i in -800..800 {
            let x = i as f32 * 0.1;
            assert!((exp(x) as f64 / (x as f64).exp() - 1.0).abs() < 4e-6, "exp {x}");
            let (s, c) = seno_coseno(x as f64 * 37.0);
            assert!((s as f64 - (x as f64 * 37.0).sin()).abs() < 1e-6 && (c as f64 - (x as f64 * 37.0).cos()).abs() < 1e-6, "seno {x}");
            assert!((exp64(x as f64) / (x as f64).exp() - 1.0).abs() < 1e-12);
            if x > 0.0 {
                assert!((ln(x as f64) - (x as f64).ln()).abs() < 1e-12 && (raiz(x) - x.sqrt()).abs() < 1e-6);
            }
        }
        assert_eq!((de_medio(0x3C00), de_medio(0xC000), de_medio(1), de_medio(0), de_medio(0x7BFF)), (1.0, -2.0, 5.960_464_5e-8, 0.0, 65504.0));
        let mut v = [1.0, 2.0, 3.0];
        reparte(&mut v);
        assert!((v.iter().sum::<f32>() - 1.0).abs() < 1e-6 && (v[2] - 0.665_241).abs() < 1e-5);
    }
}
