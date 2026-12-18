//! La firma hecha a dedo (o con el ratón): trazos de puntos con su presión. Se guarda como texto, se dibuja en pantalla y se
//! convierte en trazos de PDF suavizados, con el grosor según la presión, como un bolígrafo. No es una foto: se ve nítida
//! a cualquier tamaño y ocupa poco.
use crate::escribir::num;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Punto {
    /// Posición en la superficie de firmar: x hacia la derecha, y hacia abajo.
    pub x: i32,
    pub y: i32,
    /// Presión de 0 a 255 (con el ratón, 128).
    pub p: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Firma {
    pub trazos: Vec<Vec<Punto>>,
}

const CABECERA: &[u8] = b"RUFIRMA 1\n";

impl Firma {
    pub fn vacia(&self) -> bool {
        self.trazos.iter().all(|t| t.is_empty())
    }
    /// Añade un punto al trazo en curso (o empieza uno). Los puntos casi iguales al anterior no aportan nada y se saltan.
    pub fn punto(&mut self, nuevo_trazo: bool, p: Punto) {
        if nuevo_trazo || self.trazos.is_empty() {
            self.trazos.push(Vec::new());
        }
        if let Some(t) = self.trazos.last_mut() {
            if let Some(u) = t.last() {
                if (u.x - p.x).abs() + (u.y - p.y).abs() < 2 {
                    return;
                }
            }
            t.push(p);
        }
    }
    /// Caja que ocupan los trazos: x0, y0, x1, y1.
    pub fn caja(&self) -> Option<[i32; 4]> {
        let mut c: Option<[i32; 4]> = None;
        for p in self.trazos.iter().flatten() {
            c = Some(match c {
                None => [p.x, p.y, p.x, p.y],
                Some(c) => [c[0].min(p.x), c[1].min(p.y), c[2].max(p.x), c[3].max(p.y)],
            });
        }
        c
    }
    /// Alto entre ancho de la firma (para reservarle sitio con su forma).
    pub fn proporcion(&self) -> f64 {
        match self.caja() {
            Some(c) => ((c[3] - c[1]).max(1) as f64 / (c[2] - c[0]).max(1) as f64).clamp(0.1, 2.0),
            None => 0.4,
        }
    }

    /// Para guardarla: una línea por trazo, `x,y,p` separados por espacios.
    pub fn a_texto(&self) -> Vec<u8> {
        let mut b = CABECERA.to_vec();
        for t in &self.trazos {
            if t.is_empty() {
                continue;
            }
            for (i, p) in t.iter().enumerate() {
                if i > 0 {
                    b.push(b' ');
                }
                crate::escribir::entero(&mut b, p.x as i64);
                b.push(b',');
                crate::escribir::entero(&mut b, p.y as i64);
                b.push(b',');
                crate::escribir::entero(&mut b, p.p as i64);
            }
            b.push(b'\n');
        }
        b
    }
    pub fn de_texto(b: &[u8]) -> Option<Firma> {
        let resto = b.strip_prefix(CABECERA)?;
        let mut f = Firma::default();
        for linea in resto.split(|&c| c == b'\n') {
            let mut t = Vec::new();
            for trozo in linea.split(|&c| c == b' ').filter(|x| !x.is_empty()) {
                let n: Vec<i64> = trozo
                    .split(|&c| c == b',')
                    .map(|x| core::str::from_utf8(x).ok().and_then(|s| s.parse::<i64>().ok()))
                    .collect::<Option<Vec<i64>>>()?;
                if n.len() != 3 {
                    return None;
                }
                t.push(Punto { x: n[0].clamp(-100_000, 100_000) as i32, y: n[1].clamp(-100_000, 100_000) as i32, p: n[2].clamp(0, 255) as u8 });
            }
            if !t.is_empty() {
                f.trazos.push(t);
            }
        }
        if f.vacia() { None } else { Some(f) }
    }

    /// Escala y desplazamiento para que la firma quepa centrada en `ancho` × `alto` (con la y hacia arriba si `pdf`).
    fn encaje(&self, ancho: f64, alto: f64) -> Option<(f64, f64, f64, [i32; 4])> {
        let c = self.caja()?;
        let (w, h) = ((c[2] - c[0]).max(1) as f64, (c[3] - c[1]).max(1) as f64);
        let e = (ancho / w).min(alto / h);
        let dx = (ancho - w * e) / 2.0;
        let dy = (alto - h * e) / 2.0;
        Some((e, dx, dy, c))
    }

    /// Los trazos para el contenido de un PDF, dentro de un rectángulo de `ancho` × `alto` puntos con origen abajo a la
    /// izquierda. `color` es el operador de color de trazo, por ejemplo `0.05 0.1 0.35 RG`.
    pub fn a_pdf(&self, ancho: f64, alto: f64, color: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        let Some((e, dx, dy, c)) = self.encaje(ancho, alto) else { return b };
        let pt = |p: &Punto| (dx + (p.x - c[0]) as f64 * e, alto - dy - (p.y - c[1]) as f64 * e);
        // grosor de un bolígrafo: proporcional al tamaño de la firma
        let base = (ancho.min(alto * 2.5) * 0.008).clamp(0.4, 3.0);
        let grueso = |p: u8| base * (0.55 + 0.9 * p as f64 / 255.0);
        let nivel = |g: f64| ((g / base) * 4.0 + 0.5) as i32;
        b.extend_from_slice(b"q 1 J 1 j ");
        b.extend_from_slice(color);
        b.push(b'\n');
        for t in &self.trazos {
            if t.is_empty() {
                continue;
            }
            if t.len() == 1 {
                // un punto (el de la i): un trazo de largo cero con punta redonda
                let (x, y) = pt(&t[0]);
                num(&mut b, grueso(t[0].p));
                b.extend_from_slice(b" w ");
                for v in [x, y] {
                    num(&mut b, v);
                    b.push(b' ');
                }
                b.extend_from_slice(b"m ");
                for v in [x, y] {
                    num(&mut b, v);
                    b.push(b' ');
                }
                b.extend_from_slice(b"l S\n");
                continue;
            }
            let q: Vec<(f64, f64)> = t.iter().map(pt).collect();
            let mut actual = -1;
            let mut abierto = false;
            for i in 0..q.len() - 1 {
                // curva de Catmull-Rom entre i e i+1, como Bézier
                let p0 = q[i.saturating_sub(1)];
                let (p1, p2) = (q[i], q[i + 1]);
                let p3 = q[(i + 2).min(q.len() - 1)];
                let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
                let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
                let g = grueso(((t[i].p as u32 + t[i + 1].p as u32) / 2) as u8);
                let n = nivel(g);
                if n != actual {
                    if abierto {
                        b.extend_from_slice(b"S\n");
                    }
                    num(&mut b, n as f64 * base / 4.0);
                    b.extend_from_slice(b" w ");
                    num(&mut b, p1.0);
                    b.push(b' ');
                    num(&mut b, p1.1);
                    b.extend_from_slice(b" m\n");
                    actual = n;
                    abierto = true;
                }
                for v in [c1.0, c1.1, c2.0, c2.1, p2.0, p2.1] {
                    num(&mut b, v);
                    b.push(b' ');
                }
                b.extend_from_slice(b"c\n");
            }
            if abierto {
                b.extend_from_slice(b"S\n");
            }
        }
        b.extend_from_slice(b"Q\n");
        b
    }

    /// Dibuja la firma en una imagen (para verla en pantalla y en las listas): `px` de `ancho` × `alto`, en `color`,
    /// ajustada al tamaño.
    pub fn pinta(&self, px: &mut [u32], ancho: usize, alto: usize, color: u32) {
        if px.len() < ancho * alto || ancho < 2 || alto < 2 {
            return;
        }
        let Some((e, dx, dy, c)) = self.encaje(ancho as f64 - 4.0, alto as f64 - 4.0) else { return };
        let radio = ((ancho.min(alto * 3)) as f64 * 0.006).clamp(0.7, 3.0);
        self.pinta_con(px, ancho, alto, color, radio, |p| (2.0 + dx + (p.x - c[0]) as f64 * e, 2.0 + dy + (p.y - c[1]) as f64 * e));
    }
    /// Igual, pero tal cual, sin ajustarla: cada punto en (x, y) × `escala` (mientras se firma).
    pub fn pinta_tal_cual(&self, px: &mut [u32], ancho: usize, alto: usize, color: u32, escala: f64) {
        if px.len() < ancho * alto {
            return;
        }
        self.pinta_con(px, ancho, alto, color, 1.6, |p| (p.x as f64 * escala, p.y as f64 * escala));
    }
    fn pinta_con(&self, px: &mut [u32], ancho: usize, alto: usize, color: u32, radio: f64, pt: impl Fn(&Punto) -> (f64, f64)) {
        for t in &self.trazos {
            for i in 0..t.len() {
                let a = pt(&t[i]);
                let b = pt(&t[(i + 1).min(t.len() - 1)]);
                let r = radio * (0.55 + 0.9 * t[i].p as f64 / 255.0);
                linea(px, ancho, alto, a, b, r, color);
            }
        }
    }
}

/// Una línea gruesa: discos a lo largo del segmento.
fn linea(px: &mut [u32], ancho: usize, alto: usize, a: (f64, f64), b: (f64, f64), r: f64, color: u32) {
    let (lx, ly) = (b.0 - a.0, b.1 - a.1);
    let largo = (lx.abs()).max(ly.abs());
    let pasos = (largo / (r * 0.5).max(0.5)) as i32 + 1;
    for s in 0..=pasos {
        let f = s as f64 / pasos as f64;
        let (cx, cy) = (a.0 + lx * f, a.1 + ly * f);
        let ri = r as i32 + 1;
        for oy in -ri..=ri {
            for ox in -ri..=ri {
                let (fx, fy) = (ox as f64, oy as f64);
                if fx * fx + fy * fy > r * r + 0.25 {
                    continue;
                }
                let (x, y) = (cx as i32 + ox, cy as i32 + oy);
                if x >= 0 && y >= 0 && (x as usize) < ancho && (y as usize) < alto {
                    px[y as usize * ancho + x as usize] = color;
                }
            }
        }
    }
}
