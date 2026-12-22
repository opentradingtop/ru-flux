//! Lo que se repite al dibujar las ventanas de los programas en Rust: textos sueltos, cuadros de esquinas redondas y casillas para escribir.
use super::*;
use alloc::ffi::CString;
use alloc::string::String;
use alloc::vec::Vec;

/// De `a` a `b`, con `k` de 0 a 255.
pub fn mezcla(a: u32, b: u32, k: u32) -> u32 {
    let c = |s: u32| (((a >> s & 255) * (255 - k) + (b >> s & 255) * k + 127) / 255) << s;
    c(16) | c(8) | c(0)
}
fn raiz(v: f32) -> f32 {
    if v <= 0.0 { return 0.0; }
    let mut r = f32::from_bits((v.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..3 { r = (r + v / r) / 2.0; }
    r
}
/// Lo que ocupa un texto suave (`Ventana::rotulo`).
pub fn ancho_rotulo(t: &str, cuerpo: i32, clase: i32) -> i32 {
    // SEGURIDAD: sin ventana solo mide.
    CString::new(t).map_or(0, |s| unsafe { z_rotulo(core::ptr::null_mut(), 0, 0, s.as_ptr(), cuerpo, 0, clase) })
}
/// Letras que ocupa (todas miden 8 puntos de ancho).
pub fn letras(t: &str) -> i32 { t.chars().count() as i32 }
/// Las primeras `n` letras; si no cabe, acaba en puntos suspensivos.
pub fn corta(t: &str, n: i32) -> String {
    if letras(t) <= n { return t.into(); }
    let mut o: String = t.chars().take((n - 2).max(0) as usize).collect();
    o.push_str("..");
    o
}
/// Parte un texto en líneas de como mucho `ancho` letras, por los espacios.
pub fn parte(t: &str, ancho: i32) -> Vec<&str> {
    let mut o = Vec::new();
    for t in t.split('\n') {
        let (mut ini, mut n, mut hueco) = (0, 0, None);
        for (i, c) in t.char_indices() {
            if c == ' ' { hueco = Some(i); }
            n += 1;
            if n > ancho.max(1) {
                let corte = hueco.unwrap_or(i);
                o.push(&t[ini..corte]);
                ini = if hueco.is_some() { corte + 1 } else { corte };
                n = letras(t.get(ini..i + c.len_utf8()).unwrap_or(""));
                hueco = None;
            }
        }
        if ini < t.len() || t.is_empty() { o.push(&t[ini..]); }
    }
    o
}
impl Ventana {
    pub fn escribe(&mut self, x: i32, y: i32, t: &str, c: u32) { if let Ok(s) = CString::new(t) { self.texto(x, y, &s, c); } }
    pub fn escribe_negrita(&mut self, x: i32, y: i32, t: &str, c: u32) { if let Ok(s) = CString::new(t) { self.negrita(x, y, &s, c); } }
    pub fn escribe_grande(&mut self, x: i32, y: i32, t: &str, c: u32, veces: i32) { if let Ok(s) = CString::new(t) { self.grande(x, y, &s, c, veces); } }
    /// Texto suave de cualquier tamaño, tal cual (sin traducir). `clase`: 0 normal, 1 negrita, 2 de ancho fijo. Devuelve lo que ocupa.
    pub fn rotulo(&mut self, x: i32, y: i32, t: &str, cuerpo: i32, c: u32, clase: i32) -> i32 {
        // SEGURIDAD: el texto acaba en cero y la ventana está viva; se recorta a ella.
        CString::new(t).map_or(0, |s| unsafe { z_rotulo(self.0.as_ptr(), x, y, s.as_ptr(), cuerpo, c, clase) })
    }
    /// Un polígono relleno, con los bordes suaves.
    pub fn poligono(&mut self, p: &[(f32, f32)], c: u32) {
        if p.len() < 3 { return; }
        let (cx0, cy0, cx1, cy1) = self.corte();
        let (px, an, _) = self.puntos();
        let (y0, y1) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q.1), b.max(q.1)));
        let mut cubre = alloc::vec![0f32; an + 1];
        let mut cruces: Vec<f32> = Vec::new();
        for y in (y0.max(0.0) as usize).max(cy0)..((y1.max(0.0) as usize + 1).min(cy1)) {
            cubre.fill(0.0);
            let mut algo = false;
            // cuatro rayas por cada fila, y en cada una lo que cubre de cada punto
            for k in 0..4 {
                let f = y as f32 + 0.125 + k as f32 * 0.25;
                cruces.clear();
                for i in 0..p.len() { let (a, b) = (p[i], p[(i + 1) % p.len()]); if (a.1 > f) != (b.1 > f) { cruces.push((b.0 - a.0) * (f - a.1) / (b.1 - a.1) + a.0); } }
                cruces.sort_unstable_by(f32::total_cmp);
                for par in cruces.chunks_exact(2) {
                    let (a, b) = (par[0].clamp(0.0, an as f32), par[1].clamp(0.0, an as f32));
                    if b <= a { continue; }
                    algo = true;
                    let (i, j) = (a as usize, b as usize);
                    if i == j { cubre[i] += b - a; continue; }
                    cubre[i] += (i + 1) as f32 - a;
                    for v in &mut cubre[i + 1..j] { *v += 1.0; }
                    cubre[j] += b - j as f32;
                }
            }
            if !algo { continue; }
            for (q, v) in px[y * an + cx0..y * an + cx1].iter_mut().zip(&cubre[cx0..]) { if *v > 0.0 { *q = mezcla(*q, c, (*v * 63.75).min(255.0) as u32); } }
        }
    }
    /// Una línea con grueso y las puntas redondas.
    pub fn trazo(&mut self, a: (f32, f32), b: (f32, f32), grueso: f32, c: u32) {
        let (cx0, cy0, cx1, cy1) = self.corte();
        let (px, an, _) = self.puntos();
        let r = grueso / 2.0;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).max(1e-6);
        for y in ((a.1.min(b.1) - r - 1.0).max(0.0) as usize).max(cy0)..((a.1.max(b.1) + r + 2.0).max(0.0) as usize).min(cy1) {
            for x in ((a.0.min(b.0) - r - 1.0).max(0.0) as usize).max(cx0)..((a.0.max(b.0) + r + 2.0).max(0.0) as usize).min(cx1) {
                let (qx, qy) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = ((qx * dx + qy * dy) / l).clamp(0.0, 1.0);
                let (ex, ey) = (qx - t * dx, qy - t * dy);
                let k = ((r + 0.5 - raiz(ex * ex + ey * ey)) * 255.0).clamp(0.0, 255.0) as u32;
                if k > 0 { let q = &mut px[y * an + x]; *q = mezcla(*q, c, k); }
            }
        }
    }
    /// Un círculo relleno de bordes suaves.
    pub fn bola(&mut self, x: f32, y: f32, r: f32, c: u32) { self.trazo((x, y), (x, y), r * 2.0, c); }
    /// Varias líneas; devuelve dónde se queda.
    pub fn parrafo(&mut self, x: i32, mut y: i32, w: i32, t: &str, c: u32) -> i32 {
        for l in parte(t, w / 8) {
            self.escribe(x, y, l, c);
            y += 17;
        }
        y
    }
    /// Un cuadro de esquinas redondas, con el color cambiando de izquierda a derecha. Solo se dibuja entre las filas de `corte`.
    pub fn cuadro(&mut self, (x, y, w, h): (i32, i32, i32, i32), r: i32, a: u32, b: u32, borde: Option<u32>, corte: (i32, i32)) {
        let (cx0, cy0, cx1, cy1) = self.corte();
        let (px, an, _) = self.puntos();
        for j in y.max(corte.0).max(cy0 as i32)..(y + h).min(corte.1).min(cy1 as i32) {
            for i in x.max(cx0 as i32)..(x + w).min(cx1 as i32) {
                // cuánto se sale por la esquina
                let (dx, dy) = ((x + r - i).max(i - (x + w - 1 - r)).max(0), (y + r - j).max(j - (y + h - 1 - r)).max(0));
                let d = if dx > 0 && dy > 0 { raiz((dx * dx + dy * dy) as f32) - r as f32 } else { -((x + w - 1 - i).min(i - x).min(y + h - 1 - j).min(j - y) as f32) };
                let k = ((0.5 - d) * 255.0).clamp(0.0, 255.0) as u32;
                if k == 0 { continue; }
                let mut c = if a == b { a } else { mezcla(a, b, ((i - x) * 255 / w.max(1)) as u32) };
                if let Some(l) = borde { c = mezcla(c, l, ((d + 1.0) * 255.0).clamp(0.0, 255.0) as u32); }
                let q = &mut px[j as usize * an + i as usize];
                *q = mezcla(*q, c, k);
            }
        }
    }
    /// Una imagen, encajada en el cuadro (se estira o se encoge al vecino más cercano, promediando si se encoge mucho).
    pub fn imagen(&mut self, (x, y, w, h): (i32, i32, i32, i32), foto: &[u32], fw: usize) {
        let fh = foto.len() / fw.max(1);
        if fw == 0 || fh == 0 || w <= 0 || h <= 0 { return; }
        let (px, an, al) = self.puntos();
        for j in y.max(0)..(y + h).min(al as i32) {
            let (a, b) = ((j - y) as usize * fh / h as usize, ((j - y + 1) as usize * fh / h as usize));
            for i in x.max(0)..(x + w).min(an as i32) {
                let (c, d) = ((i - x) as usize * fw / w as usize, ((i - x + 1) as usize * fw / w as usize));
                let (mut s, mut n) = ([0u32; 3], 0);
                for v in (a..b.max(a + 1)).step_by(1 + (b - a) / 6) {
                    for u in (c..d.max(c + 1)).step_by(1 + (d - c) / 6) {
                        let p = foto[v.min(fh - 1) * fw + u.min(fw - 1)];
                        for (k, s) in s.iter_mut().enumerate() { *s += p >> (16 - 8 * k) & 255; }
                        n += 1;
                    }
                }
                px[j as usize * an + i as usize] = s[0] / n << 16 | s[1] / n << 8 | s[2] / n;
            }
        }
    }
}

/// Una casilla para escribir, la misma que usan los programas en C: con cursor, selección, copiar y pegar.
pub struct Campo { b: [u8; 256], cur: c_int, cabe: c_int }
impl Campo {
    pub fn nuevo(t: &str) -> Campo { let mut c = Campo { b: [0; 256], cur: 0, cabe: 256 }; c.pon(t); c }
    /// Que no entren más de `n` bytes.
    pub fn con_sitio(mut self, n: usize) -> Campo { self.cabe = n.clamp(2, 256) as c_int; self }
    pub fn pon(&mut self, t: &str) {
        let mut n = t.len().min(self.cabe as usize - 1);
        while !t.is_char_boundary(n) { n -= 1; }
        self.b = [0; 256];
        self.b[..n].copy_from_slice(&t.as_bytes()[..n]);
        self.cur = n as c_int; // en bytes
    }
    pub fn t(&self) -> &str { let n = self.b.iter().position(|&c| c == 0).unwrap_or(0); core::str::from_utf8(&self.b[..n]).unwrap_or("") }
    /// `oculto`: se ven asteriscos.
    pub fn dibuja(&self, v: &mut Ventana, (x, y, w, h): (i32, i32, i32, i32), activa: bool, oculto: bool) {
        let (mut a, mut cur, mut p) = ([0u8; 256], self.cur, self.b.as_ptr());
        if oculto {
            a[..letras(self.t()) as usize].fill(b'*');
            cur = letras(self.t().get(..cur as usize).unwrap_or(""));
            p = a.as_ptr();
        }
        // SEGURIDAD: el texto acaba en cero; la ventana está viva. La biblioteca se apunta la dirección para saber dónde se pulsa, sin leer de ella.
        unsafe { ui_input(v.0.as_ptr(), x, y, w, h, p.cast(), cur, activa as c_int) }
    }
    /// Una tecla. `true` si ha cambiado algo.
    pub fn tecla(&mut self, e: &Evento) -> bool {
        let (antes, mut e) = (self.b, *e);
        // SEGURIDAD: caben `cabe` bytes, contando el cero.
        unsafe { ui_input_key(self.b.as_mut_ptr().cast(), self.cabe, &mut self.cur, &mut e) };
        self.b != antes
    }
    /// Una pulsación dentro de la casilla.
    pub fn pulsa(&mut self, v: &mut Ventana, e: &Evento) {
        let mut e = *e;
        // SEGURIDAD: igual que `tecla`; las dos conocen la casilla por la dirección del texto que se dibujó.
        unsafe {
            if e.boton & 2 != 0 { ui_input_menu(v.0.as_ptr(), self.b.as_mut_ptr().cast(), self.cabe, &mut self.cur, &mut e); } else { ui_input_click(v.0.as_ptr(), &mut e, self.b.as_ptr().cast(), &mut self.cur); }
        }
    }
    pub fn vacia(&mut self) { self.pon(""); }
    /// Borra de verdad lo escrito (contraseñas).
    pub fn olvida(&mut self) { for b in &mut self.b { unsafe { core::ptr::write_volatile(b, 0) } } self.cur = 0; }
}
