//! Lo que JavaScript le pide al documento y no hace falta para enseñarlo: medidas, texto visible, elegir por nodos
//! y la vida de los nodos sueltos.
use crate::base::*;
use crate::caja::estilo_de;
use crate::doc::*;
use crate::dom::*;
use crate::props::*;
use alloc::string::String;
use alloc::vec::Vec;

impl Documento {
    /// Quita un nodo de donde esté. Si JavaScript no tiene nada suyo, se suelta del todo.
    pub fn suelta_nodo(&mut self, i: Id) {
        if self.d[i].padre != 0 {
            self.d.quita(i);
        }
        self.olvida_arbol(i, false);
        self.libera_si(i);
    }
    pub fn vacia(&mut self, p: Id) {
        for i in self.d.vacia(p) {
            self.olvida_arbol(i, false);
            self.libera_si(i);
        }
    }
    /// Suelta un árbol que ya no está en el documento, si JavaScript no tiene a nadie de él.
    pub fn libera_si(&mut self, i: Id) -> bool {
        if !self.d.vale(i) || i == self.d.doc || self.d[i].padre != 0 {
            return false;
        }
        let mut j = i;
        while j != 0 {
            if self.d[j].est & CON_JS != 0 {
                return false;
            }
            j = self.d.sigue(j, i);
        }
        self.olvida_arbol(i, true);
        self.d.libera(i);
        true
    }
    /// Nadie apunta ya a lo que hay en este árbol.
    fn olvida_arbol(&mut self, i: Id, del_todo: bool) {
        let mut j = i;
        while j != 0 {
            if self.d[j].tipo == Tipo::Elem {
                self.an.olvida(j);
                if self.foco == j {
                    self.d[j].est &= !(FOCO | FOCO_TECLA);
                    self.foco = 0;
                }
                if self.flota.as_ref().is_some_and(|f| f.n == j) {
                    self.cierra_flota();
                }
                self.d[j].est &= !(ENCIMA | PULSADO | FOCO_DENTRO);
                if del_todo {
                    self.hojas_link.remove(&j);
                    if self.d[j].tag == CANVAS {
                        self.suelta_mapa(self.d[j].mapa);
                    }
                }
            }
            if self.encima == j {
                self.encima = 0;
            }
            if self.pulsado == j {
                self.pulsado = 0;
            }
            if self.elec.is_some_and(|(a, b)| a.0 == j || b.0 == j) {
                self.elec = None;
            }
            j = self.d.sigue(j, i);
        }
    }
    /// Atributos que además cambian cómo está el elemento.
    pub fn cambia_attr(&mut self, i: Id, a: Atomo) {
        let t = self.d[i].tag;
        if a == SELECTED && t == OPTION {
            let si = self.d.tiene(i, SELECTED);
            let s = self.d.arriba(i, SELECT);
            if si && s != 0 && !self.d.tiene(s, MULTIPLE) {
                for x in self.d.opciones(s) {
                    self.d[x].est &= !ELEGIDO;
                }
            }
            let e = self.d[i].est;
            self.d[i].est = if si { e | ELEGIDO } else { e & !ELEGIDO };
        }
        if matches!(a, SRC | WIDTH | HEIGHT) && matches!(t, IMG | CANVAS | VIDEO) {
            self.d.sucia(i, MAQUETA);
        }
        self.sucio = true;
    }
    // ---- medidas ----
    fn se_ve(&self, i: Id) -> bool {
        let mut p = i;
        while p != 0 && p != self.d.doc {
            if self.d[p].tipo == Tipo::Elem && self.d[p].estilo.as_ref().is_none_or(|e| e.display == Display::Nada) {
                return false;
            }
            p = self.d[p].padre;
        }
        p != 0
    }
    /// offsetParent.
    pub fn padre_colocado(&self, i: Id) -> Id {
        if !self.se_ve(i) || estilo_de(&self.d, i).posicion == Posicion::Fija {
            return 0;
        }
        let cuerpo = self.d.cuerpo();
        let mut p = self.d[i].padre;
        while p != 0 && p != self.d.doc {
            let e = estilo_de(&self.d, p);
            if p == cuerpo || e.posicion != Posicion::Normal || matches!(self.d[p].tag, TD | TH | TABLE) {
                return p;
            }
            p = self.d[p].padre;
        }
        0
    }
    /// offsetLeft, Top, Width, Height; clientLeft, Top, Width, Height; scrollLeft, Top, Width, Height.
    pub fn medidas(&mut self, i: Id) -> [f32; 12] {
        self.al_dia();
        let doc = self.d.doc;
        let c = &self.d[i].caja;
        if i == self.d.raiz() {
            let (d, k) = (&self.d[doc], &self.d[doc].caja);
            return [0.0, 0.0, c.w.redondo(), c.h.redondo(), 0.0, 0.0, self.w, self.h, d.sx, d.sy, k.cw.max(self.w).redondo(), k.ch.max(self.h).redondo()];
        }
        if !self.se_ve(i) || !c.hay {
            return [0.0; 12];
        }
        let p = self.padre_colocado(i);
        let (mut x, mut y) = (c.ax, c.ay);
        if p != 0 && p != self.d.cuerpo() {
            let q = &self.d[p].caja;
            x -= q.ax + q.bor[3];
            y -= q.ay + q.bor[0];
        }
        // sin contar lo desplazado
        let mut q = self.d[i].padre;
        while q != 0 {
            x += self.d[q].sx;
            y += self.d[q].sy;
            if q == p && p != self.d.cuerpo() {
                break;
            }
            q = self.d[q].padre;
        }
        let en_linea = !c.trozos.is_empty();
        let (cw, ch) = if en_linea { (0.0, 0.0) } else { (c.w - c.bor[1] - c.bor[3], c.h - c.bor[0] - c.bor[2]) };
        let n = &self.d[i];
        [x, y, c.w, c.h, c.bor[3], c.bor[0], cw, ch, n.sx, n.sy, c.cw.max(cw), c.ch.max(ch)].map(|v| v.redondo())
    }
    /// getClientRects: uno por renglón en lo que va en línea.
    pub fn rects(&self, i: Id) -> Vec<Caj> {
        let c = &self.d[i].caja;
        if self.d[i].tipo == Tipo::Texto || !self.se_ve(i) {
            return Vec::new();
        }
        if c.trozos.len() < 2 {
            let r = self.rect(i);
            return if r.w == 0.0 && r.h == 0.0 && !c.hay { Vec::new() } else { alloc::vec![r] };
        }
        // van contados desde la caja que los lleva, igual que el elemento
        let (dx, dy) = (c.ax - c.x, c.ay - c.y);
        let m = self.matriz_de(i);
        c.trozos.iter().map(|t| m.caja(Caj::n(t.0.x + dx, t.0.y + dy, t.0.w, t.0.h))).collect()
    }
    /// La caja de un trozo de texto de un nodo (de la letra `a` a la `b`, en bytes).
    pub fn rects_texto(&mut self, n: Id, a: usize, b: usize) -> Vec<Caj> {
        self.al_dia();
        let (Some(x), Some(y)) = (self.de_nodo(n, a), self.de_nodo(n, b)) else { return Vec::new() };
        let e = estilo_de(&self.d, self.d[n].padre);
        let cara = self.fu.cara(&e.familia, e.peso.0, e.cursiva);
        let q = &self.d[x.0];
        let (ox, oy, t) = (q.caja.ax - q.sx, q.caja.ay - q.sy, q.caja.texto.clone());
        let mut r = Vec::new();
        for l in &q.caja.lineas {
            for f in l.f.iter().filter(|f| f.k == 0 && f.n == n) {
                let (i, j) = (f.ini.max(x.1), f.fin.min(y.1));
                if i > j || i == j && a != b {
                    continue;
                }
                let x0 = self.fu.ancho(&cara, &t[f.ini as usize..i as usize], e.tam, e.sep_letra);
                let w = self.fu.ancho(&cara, &t[i as usize..j as usize], e.tam, e.sep_letra);
                r.push(Caj::n(ox + f.x + x0, oy + l.y, w, l.h));
            }
        }
        r
    }
    // ---- texto ----
    /// innerText.
    pub fn texto_visible(&mut self, i: Id) -> String {
        if !self.d.en_documento(i) {
            return self.d.texto_de(i);
        }
        self.estilos();
        if !self.se_ve(i) {
            return self.d.texto_de(i);
        }
        let mut s = String::new();
        self.visible(i, &mut s, true);
        s.trim_matches('\n').into()
    }
    fn visible(&self, i: Id, s: &mut String, raiz: bool) {
        let salto = |s: &mut String| {
            while s.ends_with(' ') {
                s.pop();
            }
            if !s.is_empty() && !s.ends_with('\n') {
                s.push('\n');
            }
        };
        let n = &self.d[i];
        match n.tipo {
            Tipo::Texto => {
                let e = estilo_de(&self.d, n.padre);
                if e.visible != Visible::Si {
                    return;
                }
                let guarda = matches!(e.blancos, Blancos::Pre | Blancos::PreParte | Blancos::PreParteE | Blancos::PreLinea);
                for c in n.texto.chars() {
                    if guarda || !c.is_ascii_whitespace() {
                        match e.caso {
                            Caso::Mayus => s.extend(c.to_uppercase()),
                            Caso::Minus => s.extend(c.to_lowercase()),
                            _ => s.push(c),
                        }
                    } else if !s.is_empty() && !s.ends_with([' ', '\n', '\t']) {
                        s.push(' ');
                    }
                }
            }
            Tipo::Elem => {
                let e = estilo_de(&self.d, i);
                if e.display == Display::Nada || matches!(n.tag, SCRIPT | STYLE | TEMPLATE) {
                    return;
                }
                if n.tag == BR {
                    s.push('\n');
                    return;
                }
                let bloque = !raiz && !matches!(e.display, Display::Linea | Display::LineaBloque | Display::LineaFlex | Display::LineaGrid | Display::LineaTabla | Display::Celda | Display::Contenido);
                if bloque {
                    salto(s);
                    if n.tag == P && !s.is_empty() && !s.ends_with("\n\n") {
                        s.push('\n');
                    }
                }
                for h in self.d.hijos(i) {
                    self.visible(h, s, false);
                }
                if e.display == Display::Celda && self.d.sig_elem(i) != 0 {
                    s.push('\t');
                }
                if bloque {
                    salto(s);
                    if n.tag == P && !s.ends_with("\n\n") {
                        s.push('\n');
                    }
                }
            }
            _ => {}
        }
    }
    // ---- elegir ----
    /// Con el ratón. `fase`: 0 arrastra, 1 pulsa, 2 la palabra, 3 el párrafo, 4 nada elegido, 5 todo.
    pub fn elige_texto(&mut self, x: f32, y: f32, fase: u32) {
        let antes = self.elec;
        match fase {
            4 => self.elec = None,
            5 => {
                let doc = self.d.doc;
                let (mut a, mut b) = (None, None);
                let mut j = doc;
                while j != 0 {
                    if self.d[j].tipo == Tipo::Elem && self.d[j].estilo.as_ref().is_none_or(|e| e.display == Display::Nada) {
                        j = self.d.salta(j, doc);
                        continue;
                    }
                    let c = &self.d[j].caja;
                    if c.hay && c.lineas.iter().any(|l| l.f.iter().any(|f| f.k == 0)) {
                        a = a.or(Some((j, 0)));
                        b = Some((j, c.texto.len() as u32));
                    }
                    j = self.d.sigue(j, doc);
                }
                self.elec = a.zip(b);
            }
            0 => if let Some((a, _)) = self.elec && let Some(p) = self.letra_en(x, y) { self.elec = Some((a, p)) },
            _ => {
                let i = self.en(x, y);
                let se_puede = i != 0 && &*estilo_de(&self.d, i).selecciona != "none";
                match self.letra_en(x, y) {
                    Some(p) if se_puede && fase == 1 => self.elec = Some((p, p)),
                    Some(p) if se_puede && fase == 2 => self.elige_palabra(p),
                    Some(p) if se_puede => self.elec = Some(((p.0, 0), (p.0, self.d[p.0].caja.texto.len() as u32))),
                    _ => self.elec = None,
                }
            }
        }
        self.sucio |= antes != self.elec;
    }
    /// Desde JavaScript: de un nodo y su letra (o su hijo) a otro.
    pub fn pon_sitios(&mut self, a: Id, i: u32, b: Id, j: u32) {
        self.al_dia();
        let (p, q) = (self.sitio_de(a, i, false), self.sitio_de(b, j, true));
        self.elec = p.zip(q);
        self.sucio = true;
    }
    fn sitio_de(&self, n: Id, k: u32, fin: bool) -> Option<(Id, u32)> {
        if self.d[n].tipo == Tipo::Texto {
            return self.de_nodo(n, bytes_de(&self.d[n].texto, k as usize));
        }
        // en un elemento, k es entre qué hijos: se busca el texto que haya al lado
        let v: Vec<Id> = self.d.hijos(n).collect();
        let k = k as usize;
        let lado = |i: Id, fin: bool| -> Option<(Id, u32)> {
            let mut r = None;
            let mut j = i;
            while j != 0 {
                if self.d[j].tipo == Tipo::Texto && !self.d[j].texto.trim().is_empty() {
                    r = self.de_nodo(j, if fin { self.d[j].texto.len() } else { 0 }).or(r);
                    if !fin && r.is_some() {
                        break;
                    }
                }
                j = self.d.sigue(j, i);
            }
            r
        };
        if fin {
            v[..k.min(v.len())].iter().rev().find_map(|h| lado(*h, true)).or_else(|| v.iter().find_map(|h| lado(*h, false)))
        } else {
            v[k.min(v.len())..].iter().find_map(|h| lado(*h, false)).or_else(|| v.iter().rev().find_map(|h| lado(*h, true)))
        }
    }
    /// Lo que hay que cargar de un árbol recién metido: guiones, imágenes, hojas, marcos y sonidos.
    pub fn que_cargar(&self, i: Id) -> Vec<Id> {
        let mut v = Vec::new();
        let mut j = i;
        while j != 0 {
            let n = &self.d[j];
            if n.tipo == Tipo::Elem && (matches!(n.tag, SCRIPT | LINK | IFRAME | VIDEO | AUDIO | SOURCE) || n.tag == IMG && n.mapa == 0 || n.tag == INPUT && self.d.tiene(j, AUTOFOCUS)) {
                v.push(j);
            }
            j = self.d.sigue(j, i);
        }
        v
    }
}
/// De una posición de JavaScript (UTF-16) a los bytes del texto.
pub fn bytes_de(t: &str, k: usize) -> usize {
    let mut n = 0;
    for (b, c) in t.char_indices() {
        if n >= k {
            return b;
        }
        n += c.len_utf16();
    }
    t.len()
}
