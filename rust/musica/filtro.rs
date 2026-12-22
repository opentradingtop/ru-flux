//! Por donde pasa el sonido antes de salir: cambiar de frecuencia, el ecualizador de diez bandas, y el volumen.
use crate::mate::{coseno, decibelios, raiz, seno, veces};
use alloc::vec::Vec;
use core::f64::consts::PI;

/// Las diez bandas de siempre, en hercios.
pub const BANDAS: [u32; 10] = [60, 170, 310, 600, 1000, 3000, 6000, 12000, 14000, 16000];
const ANCHURA: [f64; 10] = [0.9, 1.1, 1.3, 1.4, 1.1, 1.1, 1.2, 2.6, 4.0, 3.0]; // cuanto más juntas, más estrechas
/// Ajustes ya hechos: nombre, previo y las diez bandas, en decibelios.
pub const AJUSTES: [(&str, i8, [i8; 10]); 12] = [
    ("Plano", 0, [0; 10]), ("Rock", -5, [6, 4, -2, -4, -1, 2, 5, 6, 6, 6]), ("Pop", -3, [-1, 3, 5, 5, 3, 0, -1, -1, -1, -1]), ("Clásica", -2, [0, 0, 0, 0, 0, 0, -3, -4, -4, -5]),
    ("Baile", -5, [8, 6, 2, 0, 0, -3, -4, -4, 0, 0]), ("Jazz", -3, [4, 3, 1, 2, -2, -2, 0, 2, 3, 4]), ("Graves", -6, [8, 7, 6, 3, 1, 0, 0, 0, 0, 0]), ("Agudos", -6, [0, 0, 0, 0, 1, 3, 6, 6, 3, 6]),
    ("Voz", -4, [-4, -3, 0, 3, 5, 5, 3, 0, -2, -4]), ("Auriculares", -4, [4, 6, 3, -2, -1, 1, 4, 5, 4, 5]), ("Directo", -2, [-3, 0, 3, 4, 4, 4, 3, 2, 2, 1]), ("Portátil", -5, [2, 5, 6, 3, 1, 1, 2, 4, 3, 4]),
];

#[derive(Clone, Copy, Default)]
struct Banda { b0: f64, b1: f64, b2: f64, a1: f64, a2: f64, plana: bool }
impl Banda {
    /// Sube o baja `db` alrededor de `f` (filtro de campana de segundo orden).
    fn nueva(f: f64, hz: f64, q: f64, db: f64) -> Banda {
        if db == 0.0 || f > hz * 0.46 { return Banda { b0: 1.0, plana: true, ..Banda::default() }; }
        let (a, w) = (veces(db / 2.0), 2.0 * PI * f / hz);
        let (al, c) = (seno(w) / (2.0 * q), coseno(w));
        let a0 = 1.0 + al / a;
        Banda { b0: (1.0 + al * a) / a0, b1: -2.0 * c / a0, b2: (1.0 - al * a) / a0, a1: -2.0 * c / a0, a2: (1.0 - al / a) / a0, plana: false }
    }
    fn a(&self, w: f64) -> f64 {
        let (c1, s1, c2, s2) = (coseno(w), seno(w), coseno(2.0 * w), seno(2.0 * w));
        let m = |x: f64, y: f64, z: f64| { let (r, i) = (x + y * c1 + z * c2, y * s1 + z * s2); r * r + i * i };
        raiz(m(self.b0, self.b1, self.b2) / m(1.0, self.a1, self.a2))
    }
}
#[derive(Clone)]
pub struct Ecualizador { hz: f64, previo: f64, bandas: [Banda; 10], z: [[[f64; 2]; 2]; 10], pub puesto: bool }
impl Ecualizador {
    pub fn nuevo(hz: u32) -> Ecualizador { let mut e = Ecualizador { hz: hz as f64, previo: 1.0, bandas: [Banda::default(); 10], z: [[[0.0; 2]; 2]; 10], puesto: false }; e.pon(false, 0, &[0; 10]); e }
    pub fn pon(&mut self, puesto: bool, previo: i8, db: &[i8; 10]) {
        self.puesto = puesto;
        self.previo = veces(previo as f64);
        for i in 0..10 { self.bandas[i] = Banda::nueva(BANDAS[i] as f64, self.hz, ANCHURA[i], db[i] as f64); }
    }
    pub fn pasa(&mut self, c: [f32; 2]) -> [f32; 2] {
        if !self.puesto { return c; }
        let mut o = [c[0] as f64 * self.previo, c[1] as f64 * self.previo];
        for (b, z) in self.bandas.iter().zip(&mut self.z).filter(|(b, _)| !b.plana) {
            for (x, z) in o.iter_mut().zip(z) {
                let y = b.b0 * *x + z[0];
                z[0] = b.b1 * *x - b.a1 * y + z[1] + 1e-20; // sin números minúsculos, que son lentísimos
                z[1] = b.b2 * *x - b.a2 * y;
                *x = y;
            }
        }
        [o[0] as f32, o[1] as f32]
    }
    /// Cuánto sube o baja (en decibelios) a esa frecuencia: para dibujar la curva.
    pub fn respuesta(&self, f: f64) -> f64 { decibelios(self.previo * self.bandas.iter().filter(|b| !b.plana).map(|b| b.a(2.0 * PI * f / self.hz)).product::<f64>()) }
}

const PATAS: usize = 32;
const FASES: usize = 256;
/// Cambia de una frecuencia a otra con un filtro de seno cardinal en ventana, que no mete pitidos.
pub struct Remuestra { paso: f64, fase: f64, tabla: Vec<f32>, h: [[f32; 2]; PATAS * 2], k: usize }
impl Remuestra {
    pub fn nueva(de: u32, a: u32) -> Remuestra {
        let mut tabla = Vec::new();
        if de != a {
            let corte = if a < de { a as f64 / de as f64 } else { 1.0 } * 0.94;
            for f in 0..=FASES {
                let ini = tabla.len();
                for p in 0..PATAS {
                    let x = p as f64 - (PATAS / 2 - 1) as f64 - f as f64 / FASES as f64;
                    let s = if x.abs() < 1e-9 { corte } else { seno(PI * x * corte) / (PI * x) };
                    let v = (x / (PATAS / 2) as f64 + 1.0) * PI; // ventana de Blackman
                    tabla.push(if x.abs() >= (PATAS / 2) as f64 { 0.0 } else { s * (0.42 - 0.5 * coseno(v) + 0.08 * coseno(2.0 * v)) } as f32);
                }
                let suma: f32 = tabla[ini..].iter().sum();
                tabla[ini..].iter_mut().for_each(|x| *x /= suma);
            }
        }
        Remuestra { paso: de as f64 / a as f64, fase: 0.0, tabla, h: [[0.0; 2]; PATAS * 2], k: 0 }
    }
    /// Entra una muestra; salen las que toquen.
    pub fn mete(&mut self, c: [f32; 2], mut sale: impl FnMut([f32; 2])) {
        if self.tabla.is_empty() { return sale(c); }
        self.h[self.k] = c;
        self.h[self.k + PATAS] = c; // por duplicado: así siempre hay una fila seguida
        self.k = (self.k + 1) % PATAS;
        let h = &self.h[self.k..self.k + PATAS];
        while self.fase < 1.0 {
            let f = self.fase * FASES as f64;
            let (i, r) = (f as usize, (f - f as usize as f64) as f32);
            let (a, b) = (&self.tabla[i * PATAS..][..PATAS], &self.tabla[(i + 1).min(FASES) * PATAS..][..PATAS]);
            let mut o = [0.0f32; 2];
            for p in 0..PATAS {
                let t = a[p] + (b[p] - a[p]) * r;
                o[0] += h[p][0] * t;
                o[1] += h[p][1] * t;
            }
            sale(o);
            self.fase += self.paso;
        }
        self.fase -= 1.0;
    }
}

/// El volumen y el equilibrio, que cambian poco a poco para que no se oiga un escalón; y a 16 bits, doblando los picos en vez de cortarlos.
#[derive(Default)]
pub struct Volumen { ahora: [f32; 2], meta: [f32; 2] }
impl Volumen {
    /// `vol` de 0 a 100; `lado` de -100 (todo a la izquierda) a 100.
    pub fn pon(&mut self, vol: i32, lado: i32) {
        let v = vol.clamp(0, 100) as f32 / 100.0;
        let v = v * v; // el oído no oye en línea recta
        self.meta = [v * (100 - lado.clamp(0, 100)) as f32 / 100.0, v * (100 + lado.clamp(-100, 0)) as f32 / 100.0];
    }
    pub fn de_golpe(&mut self) { self.ahora = self.meta; }
    pub fn pasa(&mut self, c: [f32; 2]) -> [i16; 2] {
        core::array::from_fn(|i| {
            self.ahora[i] += (self.meta[i] - self.ahora[i]) * 0.002;
            let x = c[i] * self.ahora[i];
            let a = x.abs();
            let y = if a <= 0.8 { a } else { 0.8 + 0.2 * (1.0 - 1.0 / (1.0 + (a - 0.8) * 5.0)) };
            (if x < 0.0 { -y } else { y } * 32767.0) as i16
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn tono(f: f64, hz: f64, n: usize) -> impl Iterator<Item = f32> { (0..n).map(move |i| (2.0 * PI * f * i as f64 / hz).sin() as f32) }
    #[test]
    fn cada_banda_sube_lo_suyo() {
        for i in 0..10 {
            for d in [-12i8, 6, 12] {
                let mut db = [0; 10];
                db[i] = d;
                let mut e = Ecualizador::nuevo(48000);
                e.pon(true, 0, &db);
                let f = BANDAS[i] as f64;
                assert!((e.respuesta(f) - d as f64).abs() < 0.01, "{f}: {}", e.respuesta(f));
                assert!(e.respuesta(f * 12.0).abs().min(e.respuesta(f / 12.0).abs()) < 0.4);
                let m = tono(f, 48000.0, 48000).map(|x| e.pasa([x, 0.0])).skip(24000).fold(0.0f32, |a, x| { assert!(x[1].abs() < 1e-9); a + x[0] * x[0] });
                let m = (m / 12000.0).sqrt();
                assert!((20.0 * m.log10() - d as f32).abs() < 0.15, "{f} Hz: {} dB", 20.0 * m.log10());
            }
        }
        let mut e = Ecualizador::nuevo(48000);
        assert_eq!(e.pasa([0.5, -0.25]), [0.5, -0.25]);
        for (n, p, b) in AJUSTES { // ninguno de los hechos satura mucho
            e.pon(true, p, &b);
            let max = (1..200).map(|i| e.respuesta(i as f64 * 100.0)).fold(-99.0, f64::max);
            println!("{n}: {max:.1}");
            assert!(max < 6.0, "{n}: {max}");
        }
    }
    #[test]
    fn cambia_de_frecuencia_sin_ensuciar() {
        for (de, a) in [(44100u32, 48000u32), (22050, 48000), (32000, 48000), (96000, 48000), (8000, 48000), (48000, 48000)] {
            let (f, mut r, mut o) = (de as f64 * 0.21 * if a < de { 0.5 } else { 1.0 }, Remuestra::nueva(de, a), Vec::new());
            tono(f, de as f64, de as usize).for_each(|x| r.mete([x, -x], |c| o.push(c)));
            assert!((o.len() as i64 - a as i64).abs() < 3, "{de}: {}", o.len());
            // se le resta el tono que mejor encaja: lo que queda es suciedad
            let (w, v) = (2.0 * PI * f / a as f64, &o[2000..o.len() - 200]);
            let (mut s, mut c) = (0.0, 0.0);
            for (i, x) in v.iter().enumerate() { s += x[0] as f64 * (w * i as f64).sin(); c += x[0] as f64 * (w * i as f64).cos(); assert!((x[0] + x[1]).abs() < 1e-5); }
            let (s, c) = (s * 2.0 / v.len() as f64, c * 2.0 / v.len() as f64);
            let ruido: f64 = v.iter().enumerate().map(|(i, x)| (x[0] as f64 - s * (w * i as f64).sin() - c * (w * i as f64).cos()).powi(2)).sum::<f64>() / v.len() as f64;
            let (nivel, limpio) = ((s * s + c * c).sqrt(), 10.0 * ((s * s + c * c) / 2.0 / ruido).log10());
            assert!((nivel - 1.0).abs() < 0.02 && limpio > 65.0, "{de} -> {a}: nivel {nivel}, {limpio} dB");
        }
    }
    #[test]
    fn el_volumen_no_da_golpes() {
        let mut v = Volumen::default();
        v.pon(100, 0);
        let o: Vec<i16> = (0..8000).map(|_| v.pasa([1.0, 1.0])[0]).collect();
        assert!(o.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 200) && *o.last().unwrap() > 29000);
        v.pon(50, -100);
        v.de_golpe();
        assert_eq!(v.pasa([0.5, 0.5]), [4095, 0]);
        assert!(v.pasa([9.0, 0.0])[0] < 32767);
    }
}
