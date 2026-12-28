//! Cómo se ve: la tira de pestañas, la barra, los paneles y los menús, y la página en medio.
use super::pinta::*;
use super::*;
use ru_navega::direccion::a_la_vista;

pub const TIRA: i32 = 40;
pub const NAVE: i32 = 46;
pub const MARCAS: i32 = 32;
pub const BUSCA: i32 = 42;
struct Tono { nave: u32, caja: u32, borde: u32, texto: u32, gris: u32, vivo: u32, suave: u32 }
/// Lo que cabe de un texto en `w` puntos.
fn cabe(s: &str, w: i32, cuerpo: i32, clase: i32) -> String {
    if w <= 0 { return String::new(); }
    if ancho_rotulo(s, cuerpo, clase) <= w { return s.into(); }
    let v: Vec<(usize, char)> = s.char_indices().collect();
    let (mut a, mut b) = (0, v.len());
    while a + 1 < b { let m = (a + b) / 2; if ancho_rotulo(&s[..v[m].0], cuerpo, clase) + 10 <= w { a = m; } else { b = m; } }
    format!("{}…", s[..v[a].0].trim_end())
}
/// Un texto en renglones de como mucho `w` puntos.
fn renglones(s: &str, w: i32, cuerpo: i32) -> Vec<String> {
    let mut o = Vec::new();
    for l in s.split('\n') {
        let mut r = String::new();
        for p in l.split(' ') {
            let k = if r.is_empty() { p.to_string() } else { format!("{r} {p}") };
            if ancho_rotulo(&k, cuerpo, 0) <= w { r = k; } else { if !r.is_empty() { o.push(core::mem::take(&mut r)); } r = cabe(p, w, cuerpo, 0); }
        }
        o.push(r);
    }
    o
}
impl Nav {
    fn tono(&self) -> Tono {
        let c = colores();
        let oscuro = (c.panel >> 16 & 255) + (c.panel >> 8 & 255) + (c.panel & 255) < 384;
        let privada = self.p.get(self.a).is_some_and(|p| p.privada);
        let vivo = if privada { NOCHE[1] } else { FUEGO[1] };
        if oscuro { Tono { nave: mezcla(c.panel, vivo, 22), caja: mezcla(c.blanco, vivo, 10), borde: mezcla(c.panel, vivo, 90), texto: c.texto, gris: c.apagado, vivo: mezcla(vivo, 0xFFFFFF, 50), suave: mezcla(c.panel, vivo, 70) } }
        else { Tono { nave: mezcla(0xFFFFFF, vivo, 20), caja: 0xFFFFFF, borde: mezcla(0xFFFFFF, vivo, 90), texto: c.texto, gris: c.apagado, vivo, suave: mezcla(0xFFFFFF, vivo, 44) } }
    }
    /// Si hay algo nuestro encima de la página: entonces se dibuja todo.
    pub fn hay_encima(&self) -> bool { let p = &self.p[self.a]; self.menu.is_some() || self.panel != Panel::Nada || p.cuadro.is_some() || !p.enlace.is_empty() || self.dicho.is_some() || !self.sug.is_empty() }
    fn zona(&mut self, r: Caja, o: Orden) -> bool { self.zonas.push((r, o)); self.sobre == Some(r) }

    pub fn pinta_pagina(&mut self) {
        let (ax, ay, aw, ah) = self.area();
        let p = &self.p[self.a];
        let fondo = if p.privada { NOCHE[0] } else { colores().blanco };
        let (px, vw, _) = self.v.puntos();
        if p.img.is_empty() || p.iw <= 0 { self.v.rect(ax, ay, aw, ah, fondo); return; }
        let (w, h) = (p.iw.min(aw) as usize, p.ih.min(ah) as usize);
        for y in 0..ah as usize {
            let d = (ay as usize + y) * vw + ax as usize;
            if y < h { let o = y * p.iw as usize; px[d..d + w].copy_from_slice(&p.img[o..o + w]); px[d + w..d + aw as usize].fill(fondo); } else { px[d..d + aw as usize].fill(fondo); }
        }
    }
    pub fn dibuja(&mut self) {
        self.zonas.clear();
        self.v.empieza(0);
        self.v.sin_recorte();
        let c = self.tono();
        self.pinta_pagina();
        if !self.completa { self.tira(&c); self.nave(&c); if self.con_marcadores() { self.marcas(&c); } }
        self.encima(&c);
        self.v.presenta();
    }
    /// Solo lo que da vueltas.
    pub fn gira(&mut self) {
        if self.completa || self.hay_encima() { self.cambia = true; return; }
        let c = self.tono();
        self.zonas.clear();
        self.v.sin_recorte();
        self.tira(&c);
        self.nave(&c);
        if self.con_marcadores() { self.marcas(&c); }
        let w = self.v.ancho();
        self.v.presenta_trozo(0, 0, w, TIRA + NAVE);
    }

    fn tira(&mut self, c: &Tono) {
        let w = self.v.ancho();
        let privada = self.p[self.a].privada;
        franja(&mut self.v, (0, 0, w, TIRA), if privada { NOCHE } else { FUEGO });
        let fijas = self.p.iter().filter(|p| p.fija).count() as i32;
        let n = (self.p.len() as i32 - fijas).max(1);
        let tw = ((w - 56 - fijas * 44) / n).clamp(38, 230);
        let mut x = 6;
        for i in 0..self.p.len() {
            let a = if self.p[i].fija { 42 } else { tw - 2 };
            if x + a > w - 40 { break; }
            let r = (x, 5, a, TIRA - 5);
            let sobre = self.zona(r, Orden::Tab(i)) || self.sobre.is_some_and(|s| s.1 < TIRA && s.0 >= x && s.0 < x + a);
            let activa = i == self.a;
            let p = &self.p[i];
            let (titulo, privada, cargando) = (if p.titulo.is_empty() { if p.url == "flamboyan:inicio" || p.url.is_empty() { if p.privada { t(c"Pestaña privada").to_string() } else { t(c"Nueva pestaña").to_string() } } else { p.url.trim_start_matches("https://").to_string() } } else { p.titulo.clone() }, p.privada, p.cargando);
            if activa { self.v.cuadro((x, 5, a, TIRA + 6), 9, c.nave, c.nave, None, (0, TIRA)); } else if sobre { velo(&mut self.v, (x + 3, 8, a - 6, TIRA - 14), 0xFFFFFF, 60); }
            let tinta = if activa { c.texto } else { 0xFFF8F0 };
            let (cx, cy) = (x + if self.p[i].fija { a / 2 } else { 17 }, 22);
            if cargando { let f = if activa { c.nave } else { FUEGO[1] }; rueda(&mut self.v, cx, cy, 6.0, ahora_ms(), if activa { c.vivo } else { 0xFFFFFF }, f); } else { self.icono_de(i, cx, cy, tinta); }
            if !self.p[i].fija {
                let con_x = a > 74 || (activa && a > 50);
                let tx = x + 31;
                let s = cabe(&titulo, a - 31 - if con_x { 26 } else { 6 }, 13, activa as i32);
                self.v.rotulo(tx, 15, &s, 13, tinta, activa as i32);
                if privada && !activa { velo(&mut self.v, (x + 8, TIRA - 6, a - 16, 2), 0xFFFFFF, 130); }
                if con_x { let q = (x + a - 25, 12, 20, 20); if self.zona(q, Orden::CierraTab(i)) { self.v.cuadro(q, 6, 0xDC2626, 0xDC2626, None, (0, 1000)); icono(&mut self.v, Icono::Equis, x + a - 15, 22, 0xFFFFFF); } else { icono(&mut self.v, Icono::Equis, x + a - 15, 22, tinta); } }
            }
            if !activa && !sobre && i + 1 != self.a { velo(&mut self.v, (x + a, 13, 1, TIRA - 22), 0xFFFFFF, 90); }
            x += a + 2;
        }
        let r = (x + 3, 8, 28, 26);
        if self.zona(r, Orden::NuevaTab) { velo(&mut self.v, r, 0xFFFFFF, 70); }
        icono(&mut self.v, Icono::Mas, x + 17, 21, 0xFFFFFF);
    }
    /// El dibujo del sitio, o su letra en un color vivo.
    fn icono_de(&mut self, i: usize, x: i32, y: i32, tinta: u32) {
        let p = &self.p[i];
        if p.fallo.is_some() { return icono(&mut self.v, Icono::Aviso, x, y, tinta); }
        if p.interna() { if p.privada { return icono(&mut self.v, Icono::Mascara, x, y, tinta); } return flor(&mut self.v, x as f32, y as f32, 8.5); }
        if let Some(im) = &p.icono {
            // de 32 a 16, mezclando con lo que hay debajo
            let (px, vw, vh) = self.v.puntos();
            for j in 0..16usize { for k in 0..16usize {
                let (mut s, mut n) = ([0u32; 3], 0u32);
                for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let q = im[(j * 2 + b) * 32 + k * 2 + a]; let al = q >> 24; n += al; for z in 0..3 { s[z] += (q >> (16 - 8 * z) & 255) * al; } }
                let (dx, dy) = (x - 8 + k as i32, y - 8 + j as i32);
                if n == 0 || dx < 0 || dy < 0 || dx as usize >= vw || dy as usize >= vh { continue; }
                let d = &mut px[dy as usize * vw + dx as usize];
                *d = mezcla(*d, (s[0] / n) << 16 | (s[1] / n) << 8 | s[2] / n, n / 4);
            } }
            return;
        }
        let h = p.host();
        let h = h.strip_prefix("www.").unwrap_or(&h);
        let col = color_de(h);
        let s: String = h.chars().next().unwrap_or('·').to_uppercase().collect();
        self.v.cuadro((x - 8, y - 8, 17, 17), 5, col, col, None, (0, 1000));
        let a = ancho_rotulo(&s, 12, 1);
        self.v.rotulo(x - a / 2, y - 6, &s, 12, 0xFFFFFF, 1);
    }
    fn boton_nave(&mut self, c: &Tono, x: i32, i: Icono, o: Orden, vale: bool) {
        let r = (x, TIRA + 7, 34, 32);
        let sobre = vale && self.zona(r, o);
        if sobre { self.v.cuadro(r, 8, c.suave, c.suave, None, (0, 10000)); }
        icono(&mut self.v, i, x + 17, TIRA + 23, if !vale { mezcla(c.nave, c.gris, 110) } else if sobre { c.vivo } else { c.texto });
    }
    fn nave(&mut self, c: &Tono) {
        let w = self.v.ancho();
        self.v.rect(0, TIRA, w, NAVE, c.nave);
        let p = &self.p[self.a];
        let (atras, adelante, cargando, interna, error) = (p.rec.hay_atras(), p.rec.hay_adelante(), p.cargando, p.interna(), p.fallo.is_some());
        self.boton_nave(c, 6, Icono::Atras, Orden::Atras, atras);
        self.boton_nave(c, 41, Icono::Adelante, Orden::Adelante, adelante);
        self.boton_nave(c, 76, if cargando { Icono::Para } else { Icono::Recarga }, Orden::Recarga, true);
        let ancha = w > 560;
        if ancha { self.boton_nave(c, 111, Icono::Casa, Orden::Casa, true); }
        let bx = if ancha { 150 } else { 114 };
        let bw = w - bx - 86;
        self.boton_nave(c, w - 78, Icono::Baja, Orden::Descargas, true);
        self.boton_nave(c, w - 41, Icono::Menu, Orden::Menu, true);
        // cuánto queda de lo que se está bajando
        let baj = descargas::lista();
        let (mut ya, mut todo) = (0, 0);
        for b in baj.iter().filter(|b| b.estado == descargas::Estado::Va) { ya += b.hecho; todo += b.total.max(b.hecho + 1); }
        if todo > 0 { self.v.rect(w - 74, TIRA + 36, 26, 4, c.borde); self.v.rect(w - 74, TIRA + 36, (26 * ya / todo) as i32, 4, HOJA); }

        let foco = self.foco == Foco::Barra;
        let r = (bx, TIRA + 7, bw, 32);
        self.v.cuadro(r, 10, c.caja, c.caja, Some(if foco { c.vivo } else { c.borde }), (0, 10000));
        if foco { self.v.cuadro((bx + 1, TIRA + 8, bw - 2, 30), 9, c.caja, c.caja, Some(c.vivo), (0, 10000)); }
        let (mut x0, mut x1) = (bx + 8, bx + bw - 8);
        if !interna {
            let p = &self.p[self.a];
            let (n, candado) = (p.total_bloqueados(), p.candado);
            let h = p.host();
            let sin = self.sitios.de(&h).sin_escudo || !self.aj.rastreo;
            // el escudo: cuántas veces se ha dicho que no a un rastreador
            let s = if n > 0 { n.min(999).to_string() } else { String::new() };
            let a = 24 + if s.is_empty() { 0 } else { ancho_rotulo(&s, 12, 1) + 4 };
            let q = (x0 - 2, TIRA + 10, a, 26);
            if self.zona(q, Orden::Escudo) { self.v.cuadro(q, 7, c.suave, c.suave, None, (0, 10000)); }
            icono(&mut self.v, Icono::Escudo, x0 + 10, TIRA + 23, if sin { c.gris } else if n > 0 { HOJA } else { c.vivo });
            if !sin { for (a, b) in [((-3.0, 0.0), (-0.8, 2.6)), ((-0.8, 2.6), (3.4, -2.8))] { self.v.trazo((x0 as f32 + 10.0 + a.0, TIRA as f32 + 23.0 + a.1), (x0 as f32 + 10.0 + b.0, TIRA as f32 + 23.0 + b.1), 1.7, 0xFFFFFF); } }
            if !s.is_empty() { self.v.rotulo(x0 + 21, TIRA + 17, &s, 12, HOJA, 1); }
            x0 += a + 2;
            let q = (x0 - 2, TIRA + 10, 24, 26);
            if self.zona(q, Orden::Candado) { self.v.cuadro(q, 7, c.suave, c.suave, None, (0, 10000)); }
            let (i, col) = if error { (Icono::Aviso, 0xDC2626) } else { match candado { 1 => (Icono::Candado, HOJA), 2 => (Icono::Aviso, 0xDC2626), _ => (Icono::Abierto, 0xD97706) } };
            icono(&mut self.v, i, x0 + 10, TIRA + 22, col);
            x0 += 26;
            let u = self.p[self.a].url.clone();
            let esta = self.m.esta(&u);
            let q = (x1 - 24, TIRA + 10, 28, 26);
            if self.zona(q, Orden::Estrella) { self.v.cuadro(q, 7, c.suave, c.suave, None, (0, 10000)); }
            icono(&mut self.v, if esta { Icono::EstrellaLlena } else { Icono::Estrella }, x1 - 10, TIRA + 23, if esta { FUEGO[2] } else { c.gris });
            x1 -= 28;
            if self.p[self.a].lectura { let q = (x1 - 24, TIRA + 10, 26, 26); if self.zona(q, Orden::Lectura) { self.v.cuadro(q, 7, c.suave, c.suave, None, (0, 10000)); } icono(&mut self.v, Icono::Letra, x1 - 11, TIRA + 23, c.vivo); x1 -= 28; }
            let z = self.sitios.de(&h).zoom;
            if z != 100 { let s = format!("{z} %"); let a = ancho_rotulo(&s, 12, 1); let q = (x1 - a - 12, TIRA + 12, a + 12, 22); self.zona(q, Orden::Zoom(0)); self.v.cuadro(q, 8, c.suave, c.suave, None, (0, 10000)); self.v.rotulo(x1 - a - 6, TIRA + 16, &s, 12, c.vivo, 1); x1 -= a + 16; }
        } else { icono(&mut self.v, if self.p[self.a].privada { Icono::Mascara } else { Icono::Lupa }, x0 + 9, TIRA + 23, c.vivo); x0 += 24; }
        let q = (x0, TIRA + 8, x1 - x0, 30);
        self.zona(q, Orden::Barra);
        self.v.recorta(x0, TIRA + 8, x1 - x0, 30);
        if foco {
            // la casilla de siempre, sin su marco
            self.v.recorta(x0 + 1, TIRA + 12, x1 - x0 - 2, 22);
            self.barra.dibuja(&mut self.v, (x0 - 1, TIRA + 9, x1 - x0 + 2, 28), true);
            self.v.recorta(x0, TIRA + 8, x1 - x0, 30);
        } else {
            let s = self.barra.t().to_string();
            if s.is_empty() { self.v.rotulo(x0 + 3, TIRA + 15, t(c"Busca o escribe una dirección"), 14, c.gris, 0); } else {
                let sitio_ = parte(&s).map_or(String::new(), |d| sitio(&d.host));
                let (a, b, d) = a_la_vista(&s, &sitio_);
                let mut x = x0 + 3;
                x += self.v.rotulo(x, TIRA + 15, &a, 14, c.gris, 0);
                x += self.v.rotulo(x, TIRA + 15, &b, 14, c.texto, 0);
                self.v.rotulo(x, TIRA + 15, &cabe(&d, x1 - x - 2, 14, 0), 14, c.gris, 0);
            }
        }
        self.v.sin_recorte();
        // la línea de lo que lleva cargado
        if cargando && !self.p[self.a].interna() { let (a, b) = self.p[self.a].va; let k = if b > 0 { (a.min(b) * w as u64 / b) as i32 } else { (w as u64 * (100 - 100 * 1000 / (1000 + (ahora_ms() - self.p[self.a].ruedo) / 4).max(1)) / 100) as i32 }; franja(&mut self.v, (0, TIRA + NAVE - 3, k, 3), if self.p[self.a].privada { NOCHE } else { [FUEGO[1], FUEGO[2], HOJA] }); }
        else { self.v.rect(0, TIRA + NAVE - 1, w, 1, c.borde); }
    }
    fn marcas(&mut self, c: &Tono) {
        let (w, y) = (self.v.ancho(), TIRA + NAVE);
        self.v.rect(0, y, w, MARCAS, c.nave);
        self.v.rect(0, y + MARCAS - 1, w, 1, c.borde);
        let v: Vec<(String, String)> = self.m.v.iter().filter(|m| m.barra).take(60).map(|m| (m.titulo.clone(), parte(&m.url).map_or(String::new(), |d| d.host))).collect();
        let mut x = 8;
        for (i, (s, h)) in v.iter().enumerate() {
            let s = cabe(s, 150, 13, 0);
            let a = ancho_rotulo(&s, 13, 0) + 32;
            if x + a > w - 8 { break; }
            let r = (x, y + 3, a, MARCAS - 7);
            if self.zona(r, Orden::Marcador(i)) { self.v.cuadro(r, 7, c.suave, c.suave, None, (0, 10000)); }
            let h = h.strip_prefix("www.").unwrap_or(h);
            let col = color_de(h);
            self.v.cuadro((x + 6, y + 8, 15, 15), 4, col, col, None, (0, 10000));
            let l: String = h.chars().next().unwrap_or('·').to_uppercase().collect();
            let lw = ancho_rotulo(&l, 11, 1);
            self.v.rotulo(x + 13 - lw / 2, y + 10, &l, 11, 0xFFFFFF, 1);
            self.v.rotulo(x + 26, y + 9, &s, 13, c.texto, 0);
            x += a + 3;
        }
    }

    /// Lo que va por encima de la página.
    fn encima(&mut self, c: &Tono) {
        let (ax, ay, aw, ah) = self.area();
        let (w, h) = (self.v.ancho(), ay + ah);
        let enlace = self.p[self.a].enlace.clone();
        if !enlace.is_empty() && !self.completa {
            let s = cabe(&ru_navega::direccion::legible(&enlace), (aw * 6 / 10).max(200), 13, 0);
            let a = ancho_rotulo(&s, 13, 0) + 18;
            let r = (ax, h - 25, a, 25);
            // si el ratón está ahí debajo, al otro lado
            let r = if self.raton.1 > h - 40 && self.raton.0 < a + 20 { (w - a, h - 25, a, 25) } else { r };
            self.v.rect(r.0, r.1, r.2, r.3, c.nave);
            self.v.rect(r.0, r.1, r.2, 1, c.borde);
            self.v.rotulo(r.0 + 9, r.1 + 6, &s, 13, c.texto, 0);
        }
        if self.busca.is_some() { self.dibuja_busca(c); }
        if let Some((_, s)) = self.dicho.clone() {
            let s = cabe(&s, aw - 60, 14, 1);
            let a = ancho_rotulo(&s, 14, 1) + 36;
            let r = (ax + (aw - a) / 2, ay + ah - 56, a, 34);
            sombra(&mut self.v, r, 17);
            self.v.cuadro(r, 17, 0x292524, 0x1C1917, None, (0, 10000));
            self.v.rotulo(r.0 + 18, r.1 + 9, &s, 14, 0xFFEDD5, 1);
        }
        if self.p[self.a].cuadro.is_some() { velo(&mut self.v, (ax, ay, aw, ah), 0x1C0A04, 110); self.dibuja_cuadro(c); }
        match self.panel { Panel::Escudo => self.dibuja_escudo(c), Panel::Descargas => self.dibuja_descargas(c), Panel::Nada => {} }
        if self.foco == Foco::Barra && !self.sug.is_empty() { self.dibuja_sugerencias(c); }
        if self.menu.is_some() { self.dibuja_menu(c); }
    }
    fn dibuja_sugerencias(&mut self, c: &Tono) {
        let w = self.v.ancho();
        let (x, y) = (if w > 560 { 150 } else { 114 }, TIRA + NAVE - 2);
        let a = w - x - 86;
        let n = self.sug.len() as i32;
        let r = (x, y, a, n * 34 + 10);
        panel(&mut self.v, r, c.caja, c.borde);
        self.zona(r, Orden::Nada);
        for i in 0..self.sug.len() {
            let s = self.sug[i].clone();
            let q = (x + 5, y + 5 + i as i32 * 34, a - 10, 34);
            self.zona(q, Orden::Sugerencia(i));
            let el = self.elegida == Some(i);
            if el { self.v.cuadro(q, 7, c.vivo, c.vivo, None, (0, 10000)); }
            icono(&mut self.v, s.icono, q.0 + 17, q.1 + 17, if el { 0xFFFFFF } else if s.icono == Icono::EstrellaLlena { FUEGO[2] } else { c.vivo });
            let t1 = cabe(&s.texto, a * 55 / 100, 14, 0);
            let k = self.v.rotulo(q.0 + 36, q.1 + 9, &t1, 14, if el { 0xFFFFFF } else { c.texto }, 0);
            let d = cabe(&s.detalle, a - 70 - k, 13, 0);
            self.v.rotulo(q.0 + 48 + k, q.1 + 10, &d, 13, if el { 0xFFE4D5 } else { c.gris }, 0);
        }
    }
    fn dibuja_menu(&mut self, c: &Tono) {
        let Some(m) = self.menu.take() else { return };
        let (w, h) = (self.v.ancho(), self.v.alto());
        let a = m.v.iter().map(|x| ancho_rotulo(&x.0, 14, 0) + if x.1.is_empty() { 0 } else { ancho_rotulo(tecla(x.1), 12, 0) + 30 }).max().unwrap_or(100) + 40;
        let paso = |s: &str| if s.is_empty() { 9 } else { 28 };
        let alto: i32 = m.v.iter().map(|x| paso(&x.0)).sum::<i32>() + 10;
        // en una ventana baja, los renglones se juntan
        let (junta, alto) = if alto > h - 8 { let k = m.v.iter().filter(|x| !x.0.is_empty()).count() as i32; let d = ((alto - h + 8) / k.max(1) + 1).min(10); (d, alto - d * k) } else { (0, alto) };
        let (x, y) = ((m.x).min(w - a - 6).max(4), (m.y).min(h - alto - 4).max(2));
        panel(&mut self.v, (x, y, a, alto), c.caja, c.borde);
        self.zona((x, y, a, alto), Orden::Nada);
        let mut yy = y + 5;
        for (i, (s, k, _)) in m.v.iter().enumerate() {
            if s.is_empty() { self.v.rect(x + 10, yy + 4, a - 20, 1, c.borde); yy += 9; continue; }
            let q = (x + 5, yy, a - 10, 28 - junta);
            self.zona(q, Orden::DelMenu(i));
            let el = m.sobre == Some(i);
            if el { self.v.cuadro(q, 7, c.vivo, c.vivo, None, (0, 10000)); }
            let ty = yy + (28 - junta - 14) / 2 - 1;
            self.v.rotulo(x + 17, ty, s, 14, if el { 0xFFFFFF } else { c.texto }, 0);
            if !k.is_empty() { let k = tecla(k); let l = ancho_rotulo(k, 12, 0); self.v.rotulo(x + a - 17 - l, ty + 1, k, 12, if el { 0xFFE4D5 } else { c.gris }, 0); }
            yy += 28 - junta;
        }
        self.menu = Some(m);
    }
    fn dibuja_busca(&mut self, c: &Tono) {
        // una franja debajo de la página, que se encoge para dejarle sitio: así no tapa lo que encuentra
        let (w, h) = (self.v.ancho(), self.v.alto());
        let a = 460.min(w);
        let r = (0, h - BUSCA, w, BUSCA);
        self.v.rect(r.0, r.1, r.2, r.3, c.nave);
        self.v.rect(r.0, r.1, r.2, 1, c.borde);
        self.zona(r, Orden::Nada);
        icono(&mut self.v, Icono::Lupa, 20, h - BUSCA / 2, c.vivo);
        let q = (38, h - 35, a - 184, 28);
        self.zona(q, Orden::CampoBusca);
        if let Some(b) = self.busca.take() { b.dibuja(&mut self.v, q, self.foco == Foco::Busca); self.busca = Some(b); }
        let (i, n) = self.p[self.a].hallado;
        let hay = self.busca.as_ref().is_some_and(|b| !b.t().is_empty());
        let s = if !hay { String::new() } else if n == 0 { t(c"No está").to_string() } else { format!("{i} / {n}") };
        self.v.rotulo(q.0 + q.2 + 10, h - 28, &s, 13, if n == 0 { 0xDC2626 } else { c.gris }, 0);
        for (k, (ic, o)) in [(Icono::Sube, Orden::Busca(-1)), (Icono::Abajo, Orden::Busca(1)), (Icono::Equis, Orden::CierraBusca)].into_iter().enumerate() {
            let z = (a - 92 + k as i32 * 29, h - 35, 27, 28);
            if self.zona(z, o) { self.v.cuadro(z, 7, c.suave, c.suave, None, (0, 10000)); }
            icono(&mut self.v, ic, z.0 + 13, z.1 + 14, c.texto);
        }
    }
    fn boton_vivo(&mut self, r: Caja, s: &str, o: Orden, fondo: u32, tinta: u32) {
        let f = if self.zona(r, o) { mezcla(fondo, 0xFFFFFF, 40) } else { fondo };
        self.v.cuadro(r, 8, f, f, None, (0, 10000));
        let a = ancho_rotulo(s, 14, 1);
        self.v.rotulo(r.0 + (r.2 - a) / 2, r.1 + (r.3 - 14) / 2 - 1, s, 14, tinta, 1);
    }
    fn dibuja_cuadro(&mut self, c: &Tono) {
        let Some(q) = self.p[self.a].cuadro.take() else { return };
        let (ax, ay, aw, ah) = self.area();
        let a = 460.min(aw - 20);
        let mut l = renglones(&q.texto, a - 48, 15);
        let caben = ((ah - 160) / 20).max(2) as usize;
        if l.len() > caben { l.truncate(caben); l.push("…".into()); }
        let alto = 92 + l.len() as i32 * 20 + if q.que == Pregunta::Escribe { 42 } else { 0 };
        let (x, y) = (ax + (aw - a) / 2, ay + ((ah - alto) / 3).max(4));
        panel(&mut self.v, (x, y, a, alto), c.caja, c.vivo);
        self.zona((x, y, a, alto), Orden::Nada);
        // siempre se dice quién pregunta: el texto lo pone la página
        let ic = match q.que { Pregunta::Permiso(0) => Icono::Camara, Pregunta::Permiso(1) => Icono::Micro, Pregunta::Permiso(_) => Icono::Campana, _ => Icono::Globo };
        icono(&mut self.v, ic, x + 28, y + 24, c.vivo);
        self.v.rotulo(x + 44, y + 16, &cabe(&q.quien, a - 64, 15, 1), 15, c.vivo, 1);
        let mut yy = y + 42;
        for s in &l { self.v.rotulo(x + 24, yy, s, 15, c.texto, 0); yy += 20; }
        if q.que == Pregunta::Escribe { let r = (x + 24, yy + 6, a - 48, 28); self.zona(r, Orden::CampoCuadro); q.campo.dibuja(&mut self.v, r, self.foco == Foco::Cuadro); }
        let by = y + alto - 42;
        let (si, no) = (traduce(&q.si), traduce(&q.no));
        let (sa, na) = (ancho_rotulo(&si, 14, 1) + 36, ancho_rotulo(&no, 14, 1) + 36);
        self.boton_vivo((x + a - 20 - sa, by, sa, 30), &si, Orden::Cuadro(true), c.vivo, 0xFFFFFF);
        if !no.is_empty() { self.boton_vivo((x + a - 28 - sa - na, by, na, 30), &no, Orden::Cuadro(false), c.suave, c.texto); }
        self.p[self.a].cuadro = Some(q);
    }
    /// Lo que se sabe de esta página: con quién se habla, a quién se ha parado y qué se le deja hacer.
    fn dibuja_escudo(&mut self, c: &Tono) {
        let w = self.v.ancho();
        let p = &self.p[self.a];
        let (h, candado, casa) = (p.host(), p.candado, p.casa);
        let mut v: Vec<(String, u32)> = p.bloqueados.clone();
        v.sort_by_key(|b| core::cmp::Reverse(b.1));
        let (n, s) = (p.total_bloqueados(), self.sitios.de(&h));
        let filas = v.len().min(6) as i32;
        let (x, a) = (if w > 560 { 146 } else { 60 }, 380.min(w - 70));
        let y = TIRA + NAVE;
        let hay_permisos = s.permisos != 0;
        let alto = 208 + filas * 20 + if v.len() > 6 { 20 } else { 0 } + if hay_permisos { 30 } else { 0 };
        panel(&mut self.v, (x, y, a, alto), c.caja, c.borde);
        self.zona((x, y, a, alto), Orden::Nada);
        self.v.rotulo(x + 18, y + 14, &cabe(&h, a - 36, 17, 1), 17, c.texto, 1);
        let (ic, col, s1) = match (candado, casa) { (1, _) => (Icono::Candado, HOJA, t(c"Conexión cifrada y certificado bueno")), (2, _) => (Icono::Aviso, 0xDC2626, t(c"El certificado no vale: has entrado de todas formas")), (_, true) => (Icono::Casa, 0x2563EB, t(c"Un aparato de tu red, sin cifrar")), _ => (Icono::Abierto, 0xD97706, t(c"Sin cifrar: otros pueden leer lo que escribas")) };
        icono(&mut self.v, ic, x + 27, y + 51, col);
        self.v.rotulo(x + 44, y + 44, &cabe(s1, a - 60, 13, 0), 13, c.texto, 0);
        let mut yy = y + 72;
        icono(&mut self.v, Icono::Escudo, x + 27, yy + 7, if n > 0 { HOJA } else { c.gris });
        let s2 = if s.sin_escudo || !self.aj.rastreo { t(c"La protección está quitada").to_string() } else if n == 0 { t(c"No se ha visto ningún rastreador").to_string() } else { format!("{}: {n}", t(c"Peticiones a rastreadores paradas")) };
        self.v.rotulo(x + 44, yy, &cabe(&s2, a - 60, 13, 1), 13, c.texto, 1);
        yy += 21;
        for (b, k) in v.iter().take(6) { self.v.rotulo(x + 44, yy, &cabe(b, a - 110, 12, 0), 12, c.gris, 0); let k = k.to_string(); let l = ancho_rotulo(&k, 12, 1); self.v.rotulo(x + a - 20 - l, yy, &k, 12, HOJA, 1); yy += 20; }
        if v.len() > 6 { self.v.rotulo(x + 44, yy, &format!("+ {}", v.len() - 6), 12, c.gris, 0); yy += 20; }
        yy += 6;
        self.llave(c, (x + 14, yy, a - 28, 30), t(c"Protección en este sitio"), !s.sin_escudo && self.aj.rastreo, Orden::ProteccionSitio);
        yy += 32;
        self.llave(c, (x + 14, yy, a - 28, 30), "JavaScript", !s.sin_guiones && self.aj.guiones, Orden::GuionesSitio);
        yy += 34;
        if hay_permisos {
            let mut l = Vec::new();
            for (k, n) in [(0, t(c"cámara")), (1, t(c"micrófono")), (2, t(c"avisos"))] { if s.permisos >> k & 1 != 0 { l.push(format!("{n} ✓")); } else if s.permisos >> (k + 4) & 1 != 0 { l.push(format!("{n} ✗")); } }
            self.v.rotulo(x + 20, yy + 6, &cabe(&l.join("   "), a - 150, 13, 0), 13, c.texto, 0);
            self.boton_vivo((x + a - 124, yy, 110, 26), t(c"Olvidar"), Orden::PermisosSitio, c.suave, c.texto);
            yy += 30;
        }
        self.boton_vivo((x + 14, yy, a - 28, 30), t(c"Borrar las cookies y los datos"), Orden::DatosSitio, 0xDC2626, 0xFFFFFF);
    }
    fn llave(&mut self, c: &Tono, r: Caja, s: &str, si: bool, o: Orden) {
        if self.zona(r, o) { self.v.cuadro(r, 7, c.suave, c.suave, None, (0, 10000)); }
        self.v.rotulo(r.0 + 6, r.1 + 8, s, 14, c.texto, 0);
        let x = r.0 + r.2 - 44;
        let f = if si { HOJA } else { 0xA8A29E };
        self.v.cuadro((x, r.1 + 5, 38, 20), 10, f, f, None, (0, 10000));
        self.v.bola((x + if si { 28 } else { 10 }) as f32, (r.1 + 15) as f32, 7.5, 0xFFFFFF);
    }
    fn dibuja_descargas(&mut self, c: &Tono) {
        let w = self.v.ancho();
        let v = descargas::lista();
        let n = v.len().min(5) as i32;
        let a = 360.min(w - 12);
        let (x, y) = (w - a - 6, TIRA + NAVE);
        let alto = 56 + n.max(1) * 52;
        panel(&mut self.v, (x, y, a, alto), c.caja, c.borde);
        self.zona((x, y, a, alto), Orden::Nada);
        if n == 0 { self.v.rotulo(x + 20, y + 22, t(c"No has descargado nada."), 14, c.gris, 0); }
        for (i, b) in v.iter().take(5).enumerate() {
            let r = (x + 6, y + 6 + i as i32 * 52, a - 12, 50);
            use descargas::Estado::*;
            let o = match b.estado { Bien => Orden::AbreBajada(b.id), Va | Espera => Orden::ParaBajada(b.id), _ => Orden::Nada };
            let sobre = self.zona(r, o.clone()) && o != Orden::Nada;
            if sobre { self.v.cuadro(r, 8, c.suave, c.suave, None, (0, 10000)); }
            let ext: String = b.nombre.rsplit_once('.').map_or("?", |x| x.1).chars().take(4).collect::<String>().to_uppercase();
            let col = color_de(&ext.to_lowercase());
            self.v.cuadro((r.0 + 8, r.1 + 8, 38, 34), 8, col, col, None, (0, 10000));
            let l = ancho_rotulo(&ext, 11, 1);
            self.v.rotulo(r.0 + 27 - l / 2, r.1 + 19, &ext, 11, 0xFFFFFF, 1);
            self.v.rotulo(r.0 + 56, r.1 + 8, &cabe(&b.nombre, a - 100, 14, 1), 14, c.texto, 1);
            let s = match &b.estado { Bien if sobre => t(c"Abrir").to_string(), Va | Espera if sobre => t(c"Parar").to_string(), Bien => format!("{}", tamano(b.hecho)), Parada => t(c"Parada").into(), Espera => t(c"Esperando su turno").into(), Mal(m) => internas::porque_baja(m), Va if b.total > 0 => format!("{} / {}", tamano(b.hecho), tamano(b.total)), Va => format!("{}", tamano(b.hecho)) };
            let mal = matches!(b.estado, Mal(_));
            self.v.rotulo(r.0 + 56, r.1 + 27, &cabe(&s, a - 100, 12, 0), 12, if mal { 0xDC2626 } else { c.gris }, 0);
            if b.estado == Va { let k = if b.total > 0 { (b.hecho.min(b.total) * (a - 80) as u64 / b.total) as i32 } else { 0 }; self.v.rect(r.0 + 56, r.1 + 43, a - 80, 4, c.borde); franja(&mut self.v, (r.0 + 56, r.1 + 43, k, 4), FUEGO); }
        }
        self.boton_vivo((x + 12, y + alto - 40, a - 24, 30), t(c"Ver todas"), Orden::Interna("descargas"), c.suave, c.texto);
    }
}
/// «Aceptar» y «Cancelar» llegan de la página en español.
fn traduce(s: &str) -> String { match s { "Aceptar" => t(c"Aceptar").into(), "Cancelar" => t(c"Cancelar").into(), _ => s.into() } }
/// Los nombres de las teclas, como se llaman en cada idioma.
fn tecla(s: &'static str) -> &'static str {
    match (idioma(), s) {
        (0, s) => s,
        (1, "Ctrl+Mayús+T") => "Ctrl+Shift+T", (1, "Ctrl+Mayús+P") => "Ctrl+Shift+P", (1, "Ctrl+Mayús+O") => "Ctrl+Shift+O",
        (_, "Ctrl+Mayús+T") => "Strg+Umschalt+T", (_, "Ctrl+Mayús+P") => "Strg+Umschalt+P", (_, "Ctrl+Mayús+O") => "Strg+Umschalt+O",
        (2, "Ctrl+T") => "Strg+T", (2, "Ctrl+W") => "Strg+W", (2, "Ctrl+H") => "Strg+H", (2, "Ctrl+J") => "Strg+J", (2, "Ctrl+F") => "Strg+F", (2, "Ctrl+P") => "Strg+P", (2, "Ctrl++") => "Strg++", (2, "Ctrl+-") => "Strg+-", (2, "Ctrl+0") => "Strg+0",
        (2, "Ctrl+D") => "Strg+D", (2, "Ctrl+A") => "Strg+A", (2, "Ctrl+C") => "Strg+C", (2, "Ctrl+V") => "Strg+V", (2, "Ctrl+X") => "Strg+X",
        _ => s,
    }
}
