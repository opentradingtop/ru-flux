//! La huella de todo lo que se le manda a la radio.
//!
//! Lo que hay que escribir, y en qué orden, se comparó entero con el controlador de Broadcom sobre 900 tarjetas inventadas (`docs/MACBOOK.md`).
//! Aquí queda su huella: si cambia una sola orden, la prueba falla. Si se ha cambiado a propósito, hay que volver a comparar.
use crate::radio::{Ficha, Lado, Radio, Tarjeta};
use std::{vec, vec::Vec};

struct Azar(u64);
impl Azar {
    fn n(&mut self, m: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as u32 % m
    }
}

/// Una tarjeta de mentira: guarda lo que se le escribe, apaga sola los avisos de «ocupado» y se inventa las medidas.
struct Mentira {
    azar: Azar,
    phy: Vec<u16>,
    radio: Vec<u16>,
    tablas: Vec<u32>,
    mac: Vec<u32>,
    medida: [[u32; 3]; 2],
    dir_phy: usize,
    dir_radio: usize,
    reloj: u64,
    libre: [(usize, u16, u64); 5],
    huella: u64,
    ordenes: u32,
}
impl Mentira {
    fn nueva(semilla: u64) -> Mentira {
        let mut azar = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut al = |n: usize, m: u32| (0..n).map(|_| azar.n(m)).collect::<Vec<u32>>();
        let (mut phy, radio, tablas) = (al(0x1000, 0x10000), al(0x10000, 0x100), al(64 * 1024, u32::MAX));
        for r in [0xa4, 0x2be, 0xc0, 0x129, 0x78] {
            phy[r] = 0;
        }
        let corto = |v: Vec<u32>| v.into_iter().map(|v| v as u16).collect();
        let libre = [(0xa4, 0xffff, 0), (0xc0, 0xc000, 0), (0x129, 1, 0), (0x78, 3, 0), (0x2be, 0xffff, 0)];
        Mentira { azar, phy: corto(phy), radio: corto(radio), tablas, mac: vec![0; 0x400], medida: [[0; 3]; 2], dir_phy: 0, dir_radio: 0, reloj: 0, libre, huella: 0xcbf2_9ce4_8422_2325, ordenes: 0 }
    }
    fn apunta(&mut self, que: u8, dir: u32, v: u32) {
        for b in [que as u32, dir, v] {
            self.huella = (self.huella ^ b as u64).wrapping_mul(0x100_0000_01b3).rotate_left(29);
        }
        self.ordenes += 1;
        assert!(self.ordenes < 2_000_000, "bucle sin fin");
    }
    fn casilla(&mut self) -> usize {
        let d = self.phy[0x72] as usize;
        self.phy[0x72] = (d & !0x3ff | (d + 1) & 0x3ff) as u16;
        d
    }
    fn lee_phy(&mut self) -> u16 {
        let r = self.dir_phy;
        if let Some(&(_, bits, _)) = self.libre.iter().find(|l| l.0 == r && self.reloj >= l.2) {
            self.phy[r] &= !bits;
        }
        match r {
            0x73 => {
                let d = self.casilla();
                self.phy[0x74] = (self.tablas[d] >> 16) as u16;
                self.tablas[d] as u16
            }
            0x1e9 | 0x219 | 0x21a => self.azar.n(0x10000) as u16,
            0x12c..=0x139 if r & 7 < 6 || r >= 0x134 => {
                // la medida de lo que llega por cada antena: dos fuerzas parecidas y poco en común
                let (k, a) = ((r - 0x12c) & 7, (r >= 0x134) as usize);
                if k == 3 {
                    let p = 20_000 + self.azar.n(4_000_000);
                    self.medida[a] = [p / 32 * self.azar.n(8), p, p / 1000 * (800 + self.azar.n(400))];
                }
                (self.medida[a][(k / 2).min(2)] >> (16 * (k & 1))) as u16
            }
            _ => self.phy[r],
        }
    }
    fn pon_phy(&mut self, v: u16) {
        let r = self.dir_phy;
        self.apunta(1, r as u32, v as u32);
        self.phy[r] = v;
        match r {
            0x73 => {
                let d = self.casilla();
                self.tablas[d] = (self.phy[0x74] as u32) << 16 | v as u32;
            }
            0xa3 => self.phy[0xa4] = v,
            0xc3 if v & 1 != 0 => self.phy[0xa4] |= 1,
            _ => {}
        }
        let tarda = self.azar.n(4) as u64 * 10;
        for l in &mut self.libre {
            if l.0 == r || l.0 == 0xa4 && matches!(r, 0xa3 | 0xc3) {
                l.2 = self.reloj + tarda;
            }
        }
    }
}
impl Tarjeta for Mentira {
    fn lee16(&mut self, d: u16) -> u16 {
        match d {
            0x3fe => self.lee_phy(),
            0x3fa if self.dir_radio == 1 => 0x617f,
            0x3f8 if self.dir_radio == 1 => 0x3205,
            0x3fa => self.radio[self.dir_radio & !0x100],
            0x3e0 => 0x8404,
            _ => (self.mac[d as usize / 4] >> (8 * (d as u32 & 2))) as u16,
        }
    }
    fn pon16(&mut self, d: u16, v: u16) {
        match d {
            0x3fc => self.dir_phy = v as usize & 0xfff,
            0x3fe => self.pon_phy(v),
            0x3f6 => self.dir_radio = v as usize,
            0x3fa => {
                self.apunta(2, self.dir_radio as u32, v as u32);
                let (b, x) = (self.dir_radio >> 12, self.dir_radio & 0xfff);
                self.radio[self.dir_radio] = v;
                for otro in match b { 14 => [2, 3], 15 => [6, 7], _ => [b, b] } {
                    self.radio[otro << 12 | x] = v;
                }
            }
            _ => {
                self.apunta(3, d as u32, v as u32);
                let (m, s) = (&mut self.mac[d as usize / 4], 8 * (d as u32 & 2));
                *m = *m & !(0xffff << s) | (v as u32) << s;
            }
        }
    }
    fn lee32(&mut self, d: u16) -> u32 { self.mac[d as usize / 4] }
    fn pon32(&mut self, d: u16, v: u32) {
        if d == 0x3fc {
            self.pon16(0x3fc, v as u16);
            return self.pon_phy((v >> 16) as u16);
        }
        self.apunta(4, d as u32, v);
        self.mac[d as usize / 4] = v;
    }
    fn espera(&mut self, us: u32) { self.reloj += us as u64 }
    fn para(&mut self, si: bool) { self.apunta(5, 0, si as u32) }
    fn reloj_fijo(&mut self, si: bool) { self.apunta(6, 0, si as u32) }
    fn reloj_programa(&mut self, si: bool) { self.apunta(7, 0, si as u32) }
    fn esquiva(&mut self, si: bool) { self.apunta(8, 0, si as u32) }
    fn comparte(&mut self, d: u16, v: u16) { self.apunta(9, d as u32, v as u32) }
}

/// La memoria de calibración de una tarjeta cualquiera, con números de los que llevan las de verdad.
fn ficha(z: &mut Azar) -> Ficha {
    let bajo = |z: &mut Azar| (0..4).fold(0u16, |a, _| a << 4 | z.n(7) as u16);
    let pocas = |z: &mut Azar, v: &[u32]| v.iter().fold(0, |a, &b| if z.n(3) == 0 { a | b } else { a });
    Ficha {
        placa: pocas(z, &[0x800, 0x1000]),
        placa2: pocas(z, &[0x80, 0x100, 0x400, 0x10000, 0x80000]),
        medida_directa: z.n(2) != 0,
        amplificador: [0, 1, 2, 2][z.n(4) as usize],
        rango_medida: z.n(6) as u8,
        aislamiento: [0, 2, 7][z.n(3) as usize],
        antenas: z.n(4) as u8,
        temp_ajuste: [0, 20, 32, 38, 60][z.n(5) as usize],
        resta_cck: bajo(z),
        resta_ofdm: (bajo(z) as u32) << 16 | bajo(z) as u32,
        resta_mcs: core::array::from_fn(|_| bajo(z)),
        resta_cdd: z.n(3) as u8,
        resta_stbc: z.n(3) as u8,
        resta_40: z.n(3) as u8,
        lado: core::array::from_fn(|_| Lado { tope: 60 + z.n(24) as u8, curva: [-(z.n(500) as i16), 4000 + z.n(3000) as i16, -800 - z.n(1200) as i16] }),
    }
}
/// Encenderla, cambiar de canal, ajustarla, medir, apagarla y volver a empezar.
fn paseo(semilla: u64) -> (u64, u32) {
    let mut z = Azar(semilla * 77 + 1);
    let (f, canales, tope) = (ficha(&mut z), [1, 6, 11, 13].map(|c| 1 + (c + z.n(14) as u8) % 14), [255, 80, 66, 50][z.n(4) as usize]);
    let (mut t, mut r) = (Mentira::nueva(semilla), Radio::nueva(f));
    r.limita(tope);
    r.quien(&mut t);
    r.enciende(&mut t, canales[0]);
    r.cambia_canal(&mut t, canales[1]);
    r.calibra(&mut t, true);
    r.temperatura(&mut t);
    r.cambia_canal(&mut t, canales[2]);
    r.calibra(&mut t, false);
    r.repasa(&mut t);
    r.apaga(&mut t);
    r.enciende(&mut t, canales[3]);
    r.calibra(&mut t, false);
    assert_eq!(r.fallos, 0, "los ajustes tienen que salir bien");
    (t.huella, t.ordenes)
}
#[test]
fn la_huella_no_cambia() {
    let v: Vec<(u64, u32)> = (1..=6).map(paseo).collect();
    assert_eq!(v, HUELLAS, "{v:#x?}");
}
#[test]
fn canales_en_su_sitio() {
    for (i, c) in crate::tablas::CANALES.iter().enumerate() {
        let n = i as u16 + 1;
        assert_eq!((c.numero as u16, c.mhz), (n, if n == 14 { 2484 } else { 2407 + 5 * n }));
    }
}
const HUELLAS: [(u64, u32); 6] = [
    (0x21c3e57718d18e71, 60612),
    (0xc1132b32049e74e7, 70296),
    (0xd5b0a7c2cb7b5448, 60583),
    (0x2eb0340dce2164d7, 70232),
    (0x0bafaa22e808b5a9, 70275),
    (0xeee0b6caa0d8d57b, 60592),
];
