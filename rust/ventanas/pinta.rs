//! Dibujo en la imagen de la pantalla y composición de las ventanas.
use crate::{letra, Arrastre, Gestor, Medio, Ventana, Zona, ESCRITORIOS, MIN};

/// Dibuja en la imagen de la pantalla, sin salirse nunca de `rec`.
pub struct Pincel<'a> {
    px: &'a mut [u32],
    an: i32,
    rec: Zona,
}

impl<'a> Pincel<'a> {
    /// `an` es el ancho de la imagen. La zona se ajusta a lo que de verdad hay en `px`.
    pub fn nuevo(px: &'a mut [u32], an: i32, rec: Zona) -> Self {
        let an = an.max(1);
        let al = (px.len() / an as usize) as i32;
        Pincel { px, an, rec: rec.corta(&Zona { x0: 0, y0: 0, x1: an, y1: al }) }
    }
    /// Los puntos de la fila `y` desde `x0` hasta `x1` (ya recortados).
    fn fila(&mut self, y: i32, x0: i32, x1: i32) -> &mut [u32] {
        let i = y as usize * self.an as usize;
        &mut self.px[i + x0 as usize..i + x1 as usize]
    }
    pub fn rect(&mut self, x: i32, y: i32, an: i32, al: i32, c: u32) {
        let z = Zona::de(x, y, an, al).corta(&self.rec);
        if !z.vacia() {
            for j in z.y0..z.y1 {
                self.fila(j, z.x0, z.x1).fill(c);
            }
        }
    }
    /// Escribe `t` con letras de 8x16 a escala `e`, hasta `max` puntos de ancho.
    pub fn texto(&mut self, x: i32, y: i32, t: &str, c: u32, max: i32, e: i32) {
        let mut px = x;
        for l in t.chars() {
            if px - x + 8 * e > max {
                break;
            }
            for (j, f) in letra::dibujo(l).iter().enumerate() {
                for i in 0..8 {
                    if f & (0x80 >> i) != 0 {
                        self.rect(px + i * e, y + j as i32 * e, e, e, c);
                    }
                }
            }
            px += 8 * e;
        }
    }
    fn marco(&mut self, x: i32, y: i32, an: i32, al: i32, g: i32, c: u32) {
        self.rect(x, y, an, g, c);
        self.rect(x, y + al - g, an, g, c);
        self.rect(x, y, g, al, c);
        self.rect(x + an - g, y, g, al, c);
    }
}

const FLECHA: [&[u8]; 17] = [
    b"X", b"XX", b"X.X", b"X..X", b"X...X", b"X....X", b"X.....X", b"X......X", b"X.......X", b"X........X",
    b"X.....XXXXX", b"X..X..X", b"X.X X..X", b"XX  X..X", b"X    X..X", b"     X..X", b"      XX",
];

/// Puntero de cambiar de tamaño: 1 horizontal, 2 vertical, 3 y 4 las dos diagonales. `o` es el grosor del borde.
fn flecha_doble(p: &mut Pincel, ax: i32, ay: i32, k: u8, c: u32, o: i32) {
    let dx = (k != 2) as i32;
    let dy = match k {
        2 | 3 => 1,
        4 => -1,
        _ => 0,
    };
    for t in -o..=o {
        let (px, py) = if dy != 0 { (t, 0) } else { (0, t) };
        for i in 0..15 {
            p.rect(ax - 7 * dx + px + i * dx, ay - 7 * dy + py + i * dy, 1, 1, c);
        }
        for i in 0..4 {
            let a = i + 1;
            match k {
                1 => {
                    p.rect(ax - 7 + i, ay - a + t, 1, 2 * a, c);
                    p.rect(ax + 7 - i, ay - a + t, 1, 2 * a, c);
                }
                2 => {
                    p.rect(ax - a + t, ay - 7 + i, 2 * a, 1, c);
                    p.rect(ax - a + t, ay + 7 - i, 2 * a, 1, c);
                }
                _ => {
                    let s = if k == 3 { 1 } else { -1 };
                    p.rect(ax - 7 + t, ay - 7 * s + i * s, 4 - i, 1, c);
                    p.rect(ax + 4 + i + t, ay + 7 * s - i * s, 4 - i, 1, c);
                }
            }
        }
    }
}

impl<M: Medio> Gestor<M> {
    /// Vuelve a dibujar lo que ha cambiado y dice qué zona es, para copiarla a la pantalla.
    pub fn compon(&mut self, px: &mut [u32]) -> Option<Zona> {
        // el puntero puede aparecer, irse o cambiar de forma sin moverse (al cerrarse la ventana de debajo, por ejemplo)
        let pt = self.puntero_visible().then_some(self.forma);
        if pt != self.puntero_antes {
            self.puntero_antes = pt;
            self.ensucia_puntero();
        }
        if self.aviso_hasta != 0 {
            self.ensucia(self.zona_aviso()); // sus miniaturas siguen a las ventanas, también a las que no se ven
        }
        let z = core::mem::replace(&mut self.sucio, Zona::NADA);
        if z.vacia() {
            return None;
        }
        let mut p = Pincel::nuevo(px, self.an, z);
        // si una ventana tapa toda la zona, lo de debajo no se ve: se empieza por ella
        let tapa = (0..self.nz).rev().find(|&k| {
            let i = self.z[k] as usize;
            self.visible(i) && self.fuera(i).contiene(&z)
        });
        if tapa.is_none() {
            p.rect(z.x0, z.y0, z.x1 - z.x0, z.y1 - z.y0, self.tema.d1);
        }
        for k in tapa.unwrap_or(0)..self.nz {
            let i = self.z[k] as usize;
            if self.visible(i) {
                self.pinta_ventana(&mut p, i);
            }
        }
        if let Arrastre::Medir { r, .. } = self.arrastre {
            let t = self.alto_titulo();
            p.marco(r.x0 - 1, r.y0 - t, r.ancho() + 2, r.alto() + t + 1, 2, self.tema.ui_acc2);
        }
        self.pinta_aviso(&mut p);
        self.pinta_puntero(&mut p);
        Some(p.rec)
    }

    fn boton(&self, p: &mut Pincel, x: i32, y: i32, tipo: i32, activa: bool) {
        let (s, t, c) = (self.escala(), &self.tema, self.tema.ttxt);
        let fondo = match tipo {
            2 => t.close,
            _ if activa => (t.acc & 0xFEFEFE) >> 1,
            _ => t.inact.wrapping_add(0x101010),
        };
        p.rect(x, y, 20 * s, 18 * s, fondo);
        match tipo {
            0 => p.rect(x + 5 * s, y + 12 * s, 10 * s, 2 * s, c),
            1 => {
                p.rect(x + 5 * s, y + 4 * s, 10 * s, 2 * s, c);
                p.rect(x + 5 * s, y + 12 * s, 10 * s, s, c);
                p.rect(x + 5 * s, y + 4 * s, s, 9 * s, c);
                p.rect(x + 14 * s, y + 4 * s, s, 9 * s, c);
            }
            _ => {
                for i in 0..9 {
                    p.rect(x + (5 + i) * s, y + (4 + i) * s, 2 * s, s, c);
                    p.rect(x + (13 - i) * s, y + (4 + i) * s, 2 * s, s, c);
                }
            }
        }
    }

    fn pinta_ventana(&self, p: &mut Pincel, i: usize) {
        let Some(v) = self.v[i].as_ref() else { return };
        // en una ventana muy estrecha no caben los botones: lo que sobresale no se dibuja
        let todo = p.rec;
        p.rec = todo.corta(&self.fuera(i));
        if v.con_marco() {
            let (f, t, s, th) = (self.fuera(i), &self.tema, self.escala(), self.alto_titulo());
            let activa = self.foco == Some(i);
            p.marco(f.x0, f.y0, f.ancho(), f.alto(), 1, t.border);
            p.rect(f.x0 + 1, f.y0 + 1, f.ancho() - 2, th - 1, if activa { t.acc } else { t.inact });
            let (mut bx, by, paso) = (f.x1 - 23 * s, f.y0 + (th - 18 * s) / 2 + 1, 22 * s);
            self.boton(p, bx, by, 2, activa);
            bx -= paso;
            self.boton(p, bx, by, 1, activa);
            bx -= paso;
            self.boton(p, bx, by, 0, activa);
            let c = if activa { t.ttxt } else { t.ttxt2 };
            p.texto(f.x0 + 8, f.y0 + (th - 16 * s) / 2 + 1, v.titulo(), c, bx - f.x0 - 14, s);
        }
        let z = Zona::de(v.x, v.y, v.an, v.al).corta(&p.rec);
        p.rec = todo;
        if z.vacia() {
            return;
        }
        let (can, cal) = (v.can as usize, v.cal as usize);
        for j in z.y0..z.y1 {
            let o = p.fila(j, z.x0, z.x1);
            let (fy, fx) = ((j - v.y) as usize, (z.x0 - v.x) as usize);
            if v.can == v.an && v.cal == v.al {
                self.m.fila(&v.lienzo, fy * can + fx, o);
            } else {
                let base = fy * cal / v.al as usize * can;
                for (k, d) in o.iter_mut().enumerate() {
                    *d = self.m.punto(&v.lienzo, base + (fx + k) * can / v.an as usize);
                }
            }
        }
    }

    fn puntero_visible(&self) -> bool {
        let quieto = self.agarre.is_none() && matches!(self.arrastre, Arrastre::Nada);
        // hay programas que pintan el suyo
        let propio = self.forma == 0 && quieto && self.encima.and_then(|i| self.v[i].as_ref()).is_some_and(|v| v.sin_puntero);
        !self.sin_puntero && !propio
    }
    fn pinta_puntero(&self, p: &mut Pincel) {
        if !self.puntero_visible() {
            return;
        }
        if self.forma != 0 {
            flecha_doble(p, self.mx, self.my, self.forma, 0, 1);
            flecha_doble(p, self.mx, self.my, self.forma, 0xFFFFFF, 0);
            return;
        }
        for (j, f) in FLECHA.iter().enumerate() {
            for (i, c) in f.iter().enumerate() {
                if *c != b' ' {
                    p.rect(self.mx + i as i32, self.my + j as i32, 1, 1, if *c == b'X' { 0 } else { 0xFFFFFF });
                }
            }
        }
    }

    /// Sitio del aviso que sale al cambiar de escritorio.
    pub(crate) fn zona_aviso(&self) -> Zona {
        let (an, al) = self.tamano_mini();
        let (w, h) = ((an + 12) * ESCRITORIOS as i32 + 12, al + 24);
        Zona::de((self.an - w) / 2, (self.al - h) / 2, w, h)
    }
    fn tamano_mini(&self) -> (i32, i32) {
        let an = (self.an / 9).clamp(60, 240);
        (an, an * self.al / self.an.max(1))
    }
    /// Los 4 escritorios en pequeño, con sus ventanas en su sitio y el activo resaltado.
    fn pinta_aviso(&self, p: &mut Pincel) {
        if self.aviso_hasta == 0 {
            return;
        }
        let (z, t, (an, al)) = (self.zona_aviso(), &self.tema, self.tamano_mini());
        p.rect(z.x0, z.y0, z.ancho(), z.alto(), t.panel2);
        p.marco(z.x0, z.y0, z.ancho(), z.alto(), 1, t.acc);
        for e in 0..ESCRITORIOS {
            let (x, y) = (z.x0 + 12 + e as i32 * (an + 12), z.y0 + 12);
            p.rect(x, y, an, al, t.d1);
            let todo = p.rec;
            p.rec = todo.corta(&Zona::de(x, y, an, al));
            let de_aqui = |v: &Ventana<M>| v.normal() && v.estado & MIN == 0 && v.esta_en(e);
            for k in 0..self.nz {
                let i = self.z[k] as usize;
                if self.v[i].as_ref().is_some_and(de_aqui) {
                    let f = self.fuera(i);
                    let (a, b) = (x + f.x0 * an / self.an, y + f.y0 * al / self.al);
                    let (w, h) = ((f.ancho() * an / self.an).max(6), (f.alto() * al / self.al).max(5));
                    p.rect(a, b, w, h, t.ui_panel);
                    p.rect(a, b, w, 3, if self.foco == Some(i) { t.acc } else { t.inact });
                    p.marco(a, b, w, h, 1, t.border);
                }
            }
            p.rec = todo;
            p.texto(x + an / 2 - 8, y + al / 2 - 16, ["1", "2", "3", "4"][e as usize], 0, 99, 2);
            p.texto(x + an / 2 - 9, y + al / 2 - 17, ["1", "2", "3", "4"][e as usize], 0xFFFFFF, 99, 2);
            if e == self.activo {
                p.marco(x - 4, y - 4, an + 8, al + 8, 3, t.ui_acc2);
            }
        }
    }
}
