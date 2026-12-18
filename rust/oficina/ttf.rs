//! Letras TrueType: lo justo para escribir con ellas. Qué glifo corresponde a cada letra (`cmap`), cuánto avanza (`hmtx`) y
//! su contorno (`glyf`, también los compuestos, como las vocales con tilde). Todas las lecturas se comprueban: una letra
//! dañada da un glifo vacío, nunca una lectura fuera.
use alloc::vec::Vec;

fn u16_(d: &[u8], i: usize) -> u32 { d.get(i..i + 2).map_or(0, |b| (b[0] as u32) << 8 | b[1] as u32) }
fn i16_(d: &[u8], i: usize) -> i32 { u16_(d, i) as u16 as i16 as i32 }
fn u32_(d: &[u8], i: usize) -> u32 { d.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])) }

/// Un trozo de contorno, en unidades de la letra y con la y hacia arriba.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trazo {
    Linea([f32; 2], [f32; 2]),
    Curva([f32; 2], [f32; 2], [f32; 2]),
}

#[derive(Clone)]
pub struct Letra {
    d: Vec<u8>,
    pub unidades: f32,
    pub sube: f32,
    pub baja: f32,
    pub entre: f32,
    nmetricas: usize,
    nglifos: usize,
    loca_larga: bool,
    hmtx: usize,
    loca: usize,
    glyf: usize,
    glyf_n: usize,
    cmap: usize,
    cmap12: bool,
}

impl Letra {
    pub fn abre(d: Vec<u8>) -> Option<Letra> {
        let n = u16_(&d, 4) as usize;
        let tabla = |nombre: &[u8; 4]| -> Option<(usize, usize)> {
            (0..n).map(|i| 12 + i * 16).find(|&r| d.get(r..r + 4) == Some(nombre)).map(|r| (u32_(&d, r + 8) as usize, u32_(&d, r + 12) as usize))
        };
        let (head, _) = tabla(b"head")?;
        let (hhea, _) = tabla(b"hhea")?;
        let (maxp, _) = tabla(b"maxp")?;
        let (hmtx, _) = tabla(b"hmtx")?;
        let (loca, _) = tabla(b"loca")?;
        let (glyf, glyf_n) = tabla(b"glyf")?;
        let (cmap, _) = tabla(b"cmap")?;
        // de las tablas de letras, la de Unicode completo (3,10, formato 12) o la básica (3,1 o 0,x, formato 4)
        let mut elegida = None;
        for i in 0..u16_(&d, cmap + 2) as usize {
            let r = cmap + 4 + i * 8;
            let (pl, en, off) = (u16_(&d, r), u16_(&d, r + 2), cmap + u32_(&d, r + 4) as usize);
            let f = u16_(&d, off);
            if f == 12 && (pl == 3 && en == 10 || pl == 0) {
                elegida = Some((off, true));
                break;
            }
            if f == 4 && (pl == 3 && en == 1 || pl == 0) && elegida.is_none() {
                elegida = Some((off, false));
            }
        }
        let (cmap, cmap12) = elegida?;
        let unidades = u16_(&d, head + 18) as f32;
        if unidades < 16.0 {
            return None;
        }
        Some(Letra {
            unidades,
            sube: i16_(&d, hhea + 4) as f32,
            baja: i16_(&d, hhea + 6) as f32,
            entre: i16_(&d, hhea + 8) as f32,
            nmetricas: (u16_(&d, hhea + 34) as usize).max(1),
            nglifos: u16_(&d, maxp + 4) as usize,
            loca_larga: i16_(&d, head + 50) != 0,
            hmtx,
            loca,
            glyf,
            glyf_n,
            cmap,
            cmap12,
            d,
        })
    }
    /// El glifo de la letra `c`, o 0 si no la tiene.
    pub fn glifo(&self, c: char) -> u32 {
        let (d, t, c) = (&self.d, self.cmap, c as u32);
        if self.cmap12 {
            let (mut a, mut b) = (0usize, u32_(d, t + 12) as usize);
            while a < b {
                let m = (a + b) / 2;
                let g = t + 16 + m * 12;
                let (ini, fin) = (u32_(d, g), u32_(d, g + 4));
                if c < ini {
                    b = m;
                } else if c > fin {
                    a = m + 1;
                } else {
                    let r = u32_(d, g + 8) + (c - ini);
                    return if (r as usize) < self.nglifos { r } else { 0 };
                }
            }
            return 0;
        }
        if c > 0xFFFF {
            return 0;
        }
        let n = (u16_(d, t + 6) / 2) as usize;
        let (fins, inis) = (t + 14, t + 16 + n * 2);
        let (deltas, rangos) = (inis + n * 2, inis + n * 4);
        let (mut a, mut b) = (0usize, n);
        while a < b {
            let m = (a + b) / 2;
            if u16_(d, fins + m * 2) < c { a = m + 1 } else { b = m }
        }
        if a >= n || u16_(d, inis + a * 2) > c {
            return 0;
        }
        let delta = u16_(d, deltas + a * 2);
        let rango = u16_(d, rangos + a * 2) as usize;
        let g = if rango == 0 {
            (c + delta) & 0xFFFF
        } else {
            let i = rangos + a * 2 + rango + (c - u16_(d, inis + a * 2)) as usize * 2;
            match u16_(d, i) {
                0 => 0,
                g => (g + delta) & 0xFFFF,
            }
        };
        if (g as usize) < self.nglifos { g } else { 0 }
    }
    /// Lo que avanza el glifo, en unidades de la letra.
    /// El archivo tal cual (para meterlo en un PDF).
    pub fn datos(&self) -> &[u8] { &self.d }
    pub fn avance(&self, g: u32) -> f32 { u16_(&self.d, self.hmtx + (g as usize).min(self.nmetricas - 1) * 4) as f32 }
    fn sitio(&self, g: u32) -> Option<(usize, usize)> {
        if g as usize >= self.nglifos {
            return None;
        }
        let (a, b) = if self.loca_larga {
            (u32_(&self.d, self.loca + g as usize * 4) as usize, u32_(&self.d, self.loca + g as usize * 4 + 4) as usize)
        } else {
            (u16_(&self.d, self.loca + g as usize * 2) as usize * 2, u16_(&self.d, self.loca + g as usize * 2 + 2) as usize * 2)
        };
        (a < b && b <= self.glyf_n).then_some((self.glyf + a, b - a))
    }
    /// La caja del glifo: x mínima, y mínima, x máxima, y máxima.
    pub fn caja(&self, g: u32) -> Option<[f32; 4]> {
        let (o, _) = self.sitio(g)?;
        Some([i16_(&self.d, o + 2) as f32, i16_(&self.d, o + 4) as f32, i16_(&self.d, o + 6) as f32, i16_(&self.d, o + 8) as f32])
    }
    /// El contorno del glifo.
    pub fn contorno(&self, g: u32) -> Vec<Trazo> {
        let mut v = Vec::new();
        self.contorno_en(g, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], &mut v, 0);
        v
    }
    fn contorno_en(&self, g: u32, m: [f32; 6], v: &mut Vec<Trazo>, hondo: u32) {
        let Some((o, n)) = self.sitio(g) else { return };
        let d = &self.d[o..o + n];
        let ncont = i16_(d, 0);
        let pon = |x: f32, y: f32| [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
        if ncont < 0 {
            // compuesto: otros glifos movidos (y a veces escalados)
            if hondo > 8 {
                return;
            }
            let mut i = 10;
            loop {
                let (f, sub) = (u16_(d, i), u16_(d, i + 2));
                i += 4;
                let (dx, dy) = if f & 1 != 0 {
                    i += 4;
                    (i16_(d, i - 4) as f32, i16_(d, i - 2) as f32)
                } else {
                    i += 2;
                    (d.get(i - 2).map_or(0, |b| *b as i8) as f32, d.get(i - 1).map_or(0, |b| *b as i8) as f32)
                };
                let f2 = |i: usize| i16_(d, i) as f32 / 16384.0;
                let (mut a, mut b, mut c, mut e) = (1.0, 0.0, 0.0, 1.0);
                if f & 8 != 0 {
                    a = f2(i);
                    e = a;
                    i += 2;
                } else if f & 0x40 != 0 {
                    a = f2(i);
                    e = f2(i + 2);
                    i += 4;
                } else if f & 0x80 != 0 {
                    (a, b, c, e) = (f2(i), f2(i + 2), f2(i + 4), f2(i + 6));
                    i += 8;
                }
                let (dx, dy) = if f & 2 != 0 { (dx, dy) } else { (0.0, 0.0) }; // los puntos que casan no se usan
                let mm = [
                    m[0] * a + m[2] * b,
                    m[1] * a + m[3] * b,
                    m[0] * c + m[2] * e,
                    m[1] * c + m[3] * e,
                    m[0] * dx + m[2] * dy + m[4],
                    m[1] * dx + m[3] * dy + m[5],
                ];
                self.contorno_en(sub, mm, v, hondo + 1);
                if f & 0x20 == 0 || i >= d.len() {
                    break;
                }
            }
            return;
        }
        let nc = ncont as usize;
        let fins: Vec<usize> = (0..nc).map(|k| u16_(d, 10 + k * 2) as usize).collect();
        let npt = fins.last().map_or(0, |f| f + 1);
        if npt > 4000 {
            return;
        }
        let mut i = 10 + nc * 2;
        i += 2 + u16_(d, i) as usize;
        let mut banderas = Vec::with_capacity(npt);
        while banderas.len() < npt && i < d.len() {
            let f = d[i];
            i += 1;
            banderas.push(f);
            if f & 8 != 0 && i < d.len() {
                let r = d[i];
                i += 1;
                for _ in 0..r {
                    if banderas.len() < npt {
                        banderas.push(f);
                    }
                }
            }
        }
        if banderas.len() < npt {
            return;
        }
        let mut lee = |corto: u8, igual: u8| -> Vec<f32> {
            let mut v = 0i32;
            let mut r = Vec::with_capacity(npt);
            for &f in &banderas {
                if f & corto != 0 {
                    let b = d.get(i).copied().unwrap_or(0) as i32;
                    i += 1;
                    v += if f & igual != 0 { b } else { -b };
                } else if f & igual == 0 {
                    v += i16_(d, i);
                    i += 2;
                }
                r.push(v as f32);
            }
            r
        };
        let xs = lee(2, 0x10);
        let ys = lee(4, 0x20);
        let mut ini = 0;
        for &fin in &fins {
            if fin < ini || fin >= npt {
                return;
            }
            let p: Vec<([f32; 2], bool)> = (ini..=fin).map(|k| (pon(xs[k], ys[k]), banderas[k] & 1 != 0)).collect();
            ini = fin + 1;
            if p.len() < 2 {
                continue;
            }
            // se empieza en un punto que esté sobre el contorno (o en el medio de dos que no lo estén)
            let medio = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let k0 = p.iter().position(|q| q.1);
            let (arranque, desde) = match k0 {
                Some(k) => (p[k].0, k),
                None => (medio(p[0].0, p[1].0), 0),
            };
            let mut actual = arranque;
            let mut control: Option<[f32; 2]> = None;
            let n = p.len();
            for s in 1..=n {
                let (q, sobre) = p[(desde + s) % n];
                match (sobre, control) {
                    (true, None) => {
                        v.push(Trazo::Linea(actual, q));
                        actual = q;
                    }
                    (true, Some(c)) => {
                        v.push(Trazo::Curva(actual, c, q));
                        actual = q;
                        control = None;
                    }
                    (false, None) => control = Some(q),
                    (false, Some(c)) => {
                        let m = medio(c, q);
                        v.push(Trazo::Curva(actual, c, m));
                        actual = m;
                        control = Some(q);
                    }
                }
            }
            match control {
                Some(c) => v.push(Trazo::Curva(actual, c, arranque)),
                None if actual != arranque => v.push(Trazo::Linea(actual, arranque)),
                None => {}
            }
        }
    }
}
