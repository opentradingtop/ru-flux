//! Dibujar el documento en pantalla: las hojas una debajo de otra, cada una con su texto, sus tablas, sus campos y sus
//! imágenes; la selección y el cursor. Las medidas del documento son puntos (1/72 de pulgada); `zoom` dice cuántos
//! puntos de pantalla hay en cada uno.
use crate::doc::*;
use crate::editor::Editor;
use crate::maqueta::{Linea, tam_visto};
use alloc::format;
use alloc::string::String;
use ru_oficina::dibujo::{Lamina, mezcla};
use ru_oficina::mates::Mates;

pub const FONDO: u32 = 0xE4E6EA;
const HUECO: f32 = 18.0;
const SELECCION: u32 = 0x3D7EFF;
const CAMPO: u32 = 0xDCE7F7;
const BORDE_CAMPO: u32 = 0x7E9CC8;

#[derive(Clone, Copy, Debug)]
pub struct Vista {
    /// Puntos de pantalla por punto del documento.
    pub zoom: f32,
    /// Cuánto se ha bajado, en puntos de pantalla.
    pub desp: f32,
    pub ancho: i32,
    pub alto: i32,
    /// Si el cursor se ve ahora (parpadea).
    pub cursor: bool,
}
impl Default for Vista {
    fn default() -> Self { Vista { zoom: 96.0 / 72.0, desp: 0.0, ancho: 800, alto: 600, cursor: true } }
}

impl Vista {
    fn alto_hoja(&self, d: &Documento) -> f32 { d.hoja.alto * self.zoom }
    /// Dónde empieza la hoja `n` (esquina de arriba a la izquierda, en la pantalla).
    pub fn hoja(&self, d: &Documento, n: usize) -> (f32, f32) {
        let x = ((self.ancho as f32 - d.hoja.ancho * self.zoom) / 2.0).max(HUECO);
        (x.suelo(), (HUECO + n as f32 * (self.alto_hoja(d) + HUECO) - self.desp).suelo())
    }
    /// Lo que mide todo, hacia abajo.
    pub fn total(&self, d: &Documento, paginas: usize) -> f32 { HUECO + paginas as f32 * (self.alto_hoja(d) + HUECO) }
    /// Lo que mide todo, a lo ancho.
    pub fn ancho_total(&self, d: &Documento) -> f32 { d.hoja.ancho * self.zoom + 2.0 * HUECO }
    /// Qué hoja hay en un punto de la pantalla y dónde cae en ella (en puntos del documento).
    pub fn en(&self, d: &Documento, paginas: usize, x: i32, y: i32) -> (usize, f32, f32) {
        let paso = self.alto_hoja(d) + HUECO;
        let yy = y as f32 + self.desp - HUECO;
        let n = ((yy + HUECO / 2.0) / paso).suelo().max(0.0) as usize;
        let n = n.min(paginas.saturating_sub(1));
        let (hx, hy) = self.hoja(d, n);
        (n, (x as f32 - hx) / self.zoom, (y as f32 - hy) / self.zoom)
    }
    pub fn baja(&mut self, d: &Documento, paginas: usize, cuanto: f32) {
        let max = (self.total(d, paginas) - self.alto as f32).max(0.0);
        self.desp = (self.desp + cuanto).min(max).max(0.0);
    }
    /// Que se vea el cursor.
    pub fn muestra_cursor(&mut self, e: &Editor) {
        let Some((pag, _, y, alto)) = e.q.cursor(e.parte, e.cur.p, e.cur.i, e.pagina_borde) else { return };
        let (_, hy) = self.hoja(&e.d, pag);
        let arriba = hy + y * self.zoom;
        let abajo = arriba + alto * self.zoom;
        if arriba < 8.0 {
            self.desp += arriba - 8.0 - self.alto as f32 * 0.2;
        } else if abajo > self.alto as f32 - 8.0 {
            self.desp += abajo - self.alto as f32 + 8.0 + self.alto as f32 * 0.2;
        }
        self.baja(&e.d, e.q.paginas, 0.0);
    }
    /// Zoom para que la hoja quepa a lo ancho.
    pub fn ajusta_ancho(&mut self, d: &Documento) { self.zoom = ((self.ancho as f32 - 2.0 * HUECO) / d.hoja.ancho).clamp(0.25, 4.0); }
}

/// Pinta un rectángulo dado en coma flotante (con los bordes de un punto de pantalla al menos).
fn caja(l: &mut Lamina, x: f32, y: f32, w: f32, h: f32, c: u32) { l.rect(x.redondo() as i32, y.redondo() as i32, (w.redondo() as i32).max(1), (h.redondo() as i32).max(1), c); }
fn marco(l: &mut Lamina, x: f32, y: f32, w: f32, h: f32, c: u32) {
    caja(l, x, y, w, 1.0, c);
    caja(l, x, y + h - 1.0, w, 1.0, c);
    caja(l, x, y, 1.0, h, c);
    caja(l, x + w - 1.0, y, 1.0, h, c);
}
/// Una raya de cualquier inclinación (los bordes de las tablas son rectas, pero sirve para las demás).
fn raya(l: &mut Lamina, a: [f32; 2], b: [f32; 2], g: f32, c: u32) {
    if (a[0] - b[0]).abs() < 0.01 {
        caja(l, a[0] - g / 2.0, a[1].min(b[1]), g, (a[1] - b[1]).abs() + g / 2.0, c);
    } else if (a[1] - b[1]).abs() < 0.01 {
        caja(l, a[0].min(b[0]), a[1] - g / 2.0, (a[0] - b[0]).abs() + g / 2.0, g, c);
    } else {
        let n = ((a[0] - b[0]).abs().max((a[1] - b[1]).abs())) as i32 + 1;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            caja(l, a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, g, g, c);
        }
    }
}
fn circulo(l: &mut Lamina, cx: f32, cy: f32, r: f32, c: u32, lleno: bool) {
    let r2 = r * r;
    let (x0, x1, y0, y1) = ((cx - r - 1.0) as i32, (cx + r + 1.0) as i32, (cy - r - 1.0) as i32, (cy + r + 1.0) as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d2 = dx * dx + dy * dy;
            let dentro = if lleno { d2 <= r2 } else { d2 <= r2 && d2 >= (r - 1.2).max(0.0) * (r - 1.2).max(0.0) };
            if dentro {
                l.rect(x, y, 1, 1, c);
            }
        }
    }
}

struct Pintor<'a, 'b> {
    e: &'a mut Editor,
    l: Lamina<'b>,
    v: Vista,
}

impl Pintor<'_, '_> {
    /// Escribe un texto con un formato, con la línea base en `x`,`y` de la pantalla. Da dónde acaba.
    fn texto(&mut self, t: &str, f: &Formato, x: f32, y: f32, color: u32) -> f32 {
        let tam = tam_visto(f);
        let px = tam * self.v.zoom;
        let mut x = x;
        for c in t.chars() {
            self.e.letras.pinta(&mut self.l, f.familia, f.negrita, f.cursiva, c, x, y, px, color);
            x += self.e.letras.ancho(f.familia, f.negrita, f.cursiva, c, tam) * self.v.zoom;
        }
        x
    }
    /// Un objeto en su sitio: `x`,`y` es la esquina de arriba en la pantalla, `base` la línea base.
    fn objeto(&mut self, o: &Objeto, f: &Formato, x: f32, base: f32, numero: usize, total: usize) {
        let z = self.v.zoom;
        match o {
            Objeto::Campo(k) => {
                let (w, h) = (k.ancho * z, k.alto * z);
                let y = base - (k.alto - 3.0) * z;
                match k.tipo {
                    TipoCampo::Casilla => {
                        caja(&mut self.l, x, y, w, h, 0xFFFFFF);
                        caja(&mut self.l, x, y, w, h, CAMPO);
                        marco(&mut self.l, x, y, w, h, BORDE_CAMPO);
                        if k.marcada {
                            let g = (z * 1.4).max(1.5);
                            raya(&mut self.l, [x + w * 0.2, y + h * 0.5], [x + w * 0.42, y + h * 0.75], g, 0x1A1A1A);
                            raya(&mut self.l, [x + w * 0.42, y + h * 0.75], [x + w * 0.82, y + h * 0.22], g, 0x1A1A1A);
                        }
                    }
                    TipoCampo::Opcion => {
                        let r = w.min(h) / 2.0;
                        circulo(&mut self.l, x + r, y + r, r, CAMPO, true);
                        circulo(&mut self.l, x + r, y + r, r, BORDE_CAMPO, false);
                        if k.marcada {
                            circulo(&mut self.l, x + r, y + r, r * 0.45, 0x1A1A1A, true);
                        }
                    }
                    TipoCampo::Firma => {
                        caja(&mut self.l, x, y, w, h, 0xF4F7FC);
                        caja(&mut self.l, x, y + h - z.max(1.0), w, z.max(1.0), 0x404040);
                        let fe = Formato { tam: 7.0, color: 0x7F7F7F, ..Formato::default() };
                        let nombre = if k.nombre.is_empty() { String::from("Firma") } else { format!("Firma: {}", k.nombre) };
                        self.texto(&nombre, &fe, x + 2.0 * z, y + h - 3.0 * z, 0x7F7F7F);
                    }
                    TipoCampo::Texto | TipoCampo::Lista => {
                        caja(&mut self.l, x, y, w, h, CAMPO);
                        caja(&mut self.l, x, y + h - 1.0, w, 1.0, BORDE_CAMPO);
                        let fv = Formato { tam: f.tam.min(k.alto - 4.0).max(4.0), alto: 0, ..*f };
                        let (s, _, _) = self.e.letras.medidas(fv.familia, fv.tam);
                        let mut fin = x + w;
                        if k.tipo == TipoCampo::Lista {
                            fin -= h;
                            let c = x + w - h / 2.0;
                            raya(&mut self.l, [c - h * 0.2, y + h * 0.42], [c, y + h * 0.62], z.max(1.0), 0x404040);
                            raya(&mut self.l, [c, y + h * 0.62], [c + h * 0.2, y + h * 0.42], z.max(1.0), 0x404040);
                        }
                        let valor = if k.valor.is_empty() { k.ayuda.clone() } else { k.valor.clone() };
                        let color = if k.valor.is_empty() { 0x8A8A8A } else { f.color };
                        let r = [x as i32, y as i32, fin as i32, (y + h) as i32];
                        let antes = self.l.recorte;
                        self.l.recorte = [r[0].max(antes[0]), r[1].max(antes[1]), r[2].min(antes[2]), r[3].min(antes[3])];
                        let by = y + (h + s * z) / 2.0 - z;
                        self.texto(&valor, &fv, x + 2.0 * z, by, color);
                        self.l.recorte = antes;
                    }
                }
            }
            Objeto::Imagen(i) => {
                let (w, h) = ((i.ancho * z) as i32, (i.alto * z) as i32);
                let (x0, y0) = (x as i32, (base - i.alto * z) as i32);
                if i.px.is_empty() || i.px_ancho == 0 || i.px_alto == 0 {
                    caja(&mut self.l, x, base - i.alto * z, i.ancho * z, i.alto * z, 0xD0D0D0);
                    return;
                }
                let [rx0, ry0, rx1, ry1] = self.l.recorte;
                for py in y0.max(ry0)..(y0 + h).min(ry1) {
                    let sy = ((py - y0) as u64 * i.px_alto as u64 / h.max(1) as u64).min(i.px_alto as u64 - 1) as usize;
                    for px in x0.max(rx0)..(x0 + w).min(rx1) {
                        let sx = ((px - x0) as u64 * i.px_ancho as u64 / w.max(1) as u64).min(i.px_ancho as u64 - 1) as usize;
                        let c = i.px[sy * i.px_ancho as usize + sx];
                        if let Some(p) = self.l.px.get_mut(py as usize * self.l.paso + px as usize) {
                            let a = c >> 24;
                            *p = if a == 0 { c & 0xFFFFFF } else { mezcla(*p, c & 0xFFFFFF, 255 - a) };
                        }
                    }
                }
            }
            Objeto::Pagina => {
                self.texto(&format!("{numero}"), f, x, base, f.color);
            }
            Objeto::Paginas => {
                self.texto(&format!("{total}"), f, x, base, f.color);
            }
            Objeto::Indice => {}
        }
    }
    /// Una línea de texto.
    fn linea(&mut self, l: &Linea, hx: f32, hy: f32, palido: bool) {
        let z = self.v.zoom;
        let base = hy + (l.y + l.base) * z;
        let total = self.e.q.paginas;
        let ps = self.e.d.parte(l.parte).clone();
        let Some(p) = ps.get(l.p) else { return };
        let suave = |c: u32| if palido { mezcla(c, 0xFFFFFF, 150) } else { c };
        // el índice
        if let Some(k) = l.indice {
            let Some(t) = self.e.q.titulos.get(k).cloned() else { return };
            let mut f = self.e.d.fmt(p.vacio);
            f.negrita = t.nivel == 1;
            let num = format!("{}", l.numero);
            let wn = num.chars().map(|c| self.e.letras.ancho(f.familia, f.negrita, f.cursiva, c, f.tam)).sum::<f32>();
            let x0 = hx + l.x * z;
            let fin_t = self.texto(&t.texto, &f, x0, base, suave(f.color));
            let xn = hx + (l.x + l.ancho - wn) * z;
            self.texto(&num, &f, xn, base, suave(f.color));
            let paso = 4.0 * z;
            let mut x = fin_t + paso;
            while x < xn - paso {
                caja(&mut self.l, x, base - z, z.max(1.0), z.max(1.0), suave(0x606060));
                x += paso;
            }
            return;
        }
        if let Some((t, mx, f)) = &l.marca {
            let f = self.e.d.fmt(*f);
            let f = Formato { subrayado: false, tachado: false, fondo: SIN, ..f };
            self.texto(t, &f, hx + mx * z, base, suave(f.color));
        }
        for i in l.ini..l.fin {
            let Some(c) = p.letras.get(i).copied() else { break };
            let f = self.e.d.fmt(c.f);
            let x = hx + (l.x + l.xs[i - l.ini]) * z;
            let x1 = hx + (l.x + l.xs[i - l.ini + 1]) * z;
            if f.fondo != SIN && c.c != LINEA {
                caja(&mut self.l, x, hy + l.y * z, x1 - x, l.alto * z, suave(f.fondo));
            }
            let b = match f.alto {
                1 => base - f.tam * 0.33 * z,
                -1 => base + f.tam * 0.15 * z,
                _ => base,
            };
            if let Some(o) = self.e.d.obj(c.c).cloned() {
                self.objeto(&o, &f, x, b, l.numero, total);
            } else if !matches!(c.c, ' ' | '\t' | LINEA) {
                let tam = tam_visto(&f);
                let color = suave(f.color);
                self.e.letras.pinta(&mut self.l, f.familia, f.negrita, f.cursiva, c.c, x, b, tam * z, color);
            }
            let g = (f.tam * z / 16.0).max(1.0);
            if f.subrayado || f.enlace > 0 {
                let color = if f.enlace > 0 && !f.subrayado { 0x1155CC } else { f.color };
                caja(&mut self.l, x, b + f.tam * 0.12 * z, x1 - x, g, suave(color));
            }
            if f.tachado {
                caja(&mut self.l, x, b - f.tam * 0.27 * z, x1 - x, g, suave(f.color));
            }
        }
    }
    fn hoja(&mut self, n: usize) {
        let d = &self.e.d;
        let (hx, hy) = self.v.hoja(d, n);
        let (w, h) = (d.hoja.ancho * self.v.zoom, d.hoja.alto * self.v.zoom);
        let m = d.hoja.margenes;
        caja(&mut self.l, hx + 2.0, hy + 3.0, w, h, 0xC4C7CC);
        caja(&mut self.l, hx, hy, w, h, 0xFFFFFF);
        // las esquinas de los márgenes
        let z = self.v.zoom;
        let gris = 0xC8C8C8;
        let k = 12.0 * z;
        for (cx, cy, sx, sy) in [(m[3], m[0], -1.0, -1.0), (d.hoja.ancho - m[1], m[0], 1.0, -1.0), (m[3], d.hoja.alto - m[2], -1.0, 1.0), (d.hoja.ancho - m[1], d.hoja.alto - m[2], 1.0, 1.0)] {
            let (px, py) = (hx + cx * z, hy + cy * z);
            caja(&mut self.l, if sx < 0.0 { px - k } else { px }, py, k, 1.0, gris);
            caja(&mut self.l, px, if sy < 0.0 { py - k } else { py }, 1.0, k, gris);
        }
        let borde = self.e.parte != Parte::Cuerpo;
        if borde {
            // escribiendo la cabecera o el pie: una raya los separa del cuerpo
            let azul = 0x5B8DEF;
            for y in [m[0] * 0.9, d.hoja.alto - m[2] * 0.9] {
                let mut x = hx;
                while x < hx + w {
                    caja(&mut self.l, x, hy + y * z, 4.0 * z, 1.0, azul);
                    x += 8.0 * z;
                }
            }
        }
        let lineas: alloc::vec::Vec<Linea> = self.e.q.lineas.iter().filter(|l| l.pagina == n).cloned().collect();
        for r in self.e.q.rayas.clone().iter().filter(|r| r.pagina == n) {
            let c = if borde { mezcla(r.color, 0xFFFFFF, 150) } else { r.color };
            raya(&mut self.l, [hx + r.a[0] * z, hy + r.a[1] * z], [hx + r.b[0] * z, hy + r.b[1] * z], (r.grosor * z).max(1.0), c);
        }
        for l in &lineas {
            let palido = (l.parte == Parte::Cuerpo) == borde;
            self.linea(l, hx, hy, palido);
        }
        // la selección
        if self.e.hay_seleccion() {
            let (a, b) = self.e.sel();
            for l in lineas.iter().filter(|l| l.parte == self.e.parte && l.p >= a.p && l.p <= b.p && (l.parte == Parte::Cuerpo || l.pagina == self.e.pagina_borde)) {
                if l.indice.is_some() {
                    caja(&mut self.l, hx + l.x * z, hy + l.y * z, l.ancho * z, l.alto * z, SELECCION);
                    continue;
                }
                let i0 = if l.p == a.p { a.i.max(l.ini) } else { l.ini };
                let i1 = if l.p == b.p { b.i.min(l.fin) } else { l.fin };
                let vacio = l.fin == l.ini && l.p > a.p && l.p < b.p;
                if i1 <= i0 && !vacio {
                    continue;
                }
                let x0 = l.xs[i0.saturating_sub(l.ini).min(l.xs.len() - 1)];
                let mut x1 = l.xs[i1.saturating_sub(l.ini).min(l.xs.len() - 1)];
                // el final del párrafo elegido también se marca
                if l.p < b.p && i1 == l.fin {
                    x1 += 4.0;
                }
                let (sx, sy) = ((hx + (l.x + x0) * z) as i32, (hy + l.y * z) as i32);
                let w = (((x1 - x0) * z) as i32).max(2);
                self.l.velo(sx, sy, w, (l.alto * z).techo() as i32, SELECCION, 90);
            }
        }
        // el cursor
        if self.v.cursor && let Some((pag, x, y, alto)) = self.e.q.cursor(self.e.parte, self.e.cur.p, self.e.cur.i, self.e.pagina_borde) && pag == n {
            let w = if z > 2.0 { 2.0 } else { 1.0 };
            caja(&mut self.l, hx + x * z, hy + y * z, w, alto * z, 0x000000);
        }
    }
}

/// Pinta lo que se ve del documento en `px` (`ancho` × `alto`, `paso` puntos por fila).
pub fn pinta(e: &mut Editor, v: &Vista, px: &mut [u32], paso: usize) {
    let (ancho, alto) = (v.ancho.max(0), v.alto.max(0));
    for y in 0..alto as usize {
        if let Some(fila) = px.get_mut(y * paso..y * paso + ancho as usize) {
            fila.fill(FONDO);
        }
    }
    let paginas = e.q.paginas;
    let alto_hoja = e.d.hoja.alto * v.zoom;
    let mut p = Pintor { e, l: Lamina { px, paso, recorte: [0, 0, ancho, alto] }, v: *v };
    for n in 0..paginas {
        let (_, hy) = v.hoja(&p.e.d, n);
        if hy + alto_hoja < 0.0 || hy > alto as f32 {
            continue;
        }
        p.hoja(n);
    }
}
