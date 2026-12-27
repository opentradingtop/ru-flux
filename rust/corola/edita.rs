//! Escribir y elegir en los campos de formulario.
use crate::base::*;
use crate::campo::*;
use crate::doc::*;
use crate::dom::*;
use crate::props::*;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub const MAYUS: u32 = 1;
pub const CTRL: u32 = 2;
/// Lo que resulta de una tecla: la ha gastado el campo, cambió lo escrito, hay que enviar, valor decidido, vale por un clic.
pub const GASTA: u32 = 1;
pub const CAMBIA: u32 = 2;
pub const ENVIA: u32 = 4;
pub const DECIDE: u32 = 8;
pub const CLIC: u32 = 16;

fn antes(t: &str, k: usize) -> usize { t[..k].char_indices().next_back().map_or(0, |c| c.0) }
fn despues(t: &str, k: usize) -> usize { t[k..].chars().next().map_or(t.len(), |c| k + c.len_utf8()) }
/// Salta una palabra atrás o adelante.
fn salta(t: &str, mut k: usize, atras: bool) -> usize {
    let b = |c: char| c.is_alphanumeric() || c == '_';
    let mut dentro = false;
    loop {
        let q = if atras { antes(t, k) } else { despues(t, k) };
        if q == k {
            return k;
        }
        let c = t[q.min(k)..].chars().next().unwrap_or(' ');
        if b(c) {
            dentro = true;
        } else if dentro {
            return k;
        }
        k = q;
    }
}
impl Documento {
    /// El hueco de dentro de un campo, sin bordes ni relleno.
    pub fn hueco(&self, i: Id) -> Caj {
        let c = &self.d[i].caja;
        Caj::n(c.ax, c.ay, c.w, c.h).mete(c.bor).mete(c.rel)
    }
    pub fn campo_escrito(&mut self, i: Id) -> Escrito {
        let e = crate::caja::estilo_de(&self.d, i);
        let v = visto(&self.d.valor(i), &self.d.tipo_campo(i).to_ascii_lowercase());
        let r = self.hueco(i);
        escrito(&self.d, &mut self.fu, i, &e, r, &v)
    }
    fn tapado(&self, i: Id) -> bool { self.d.tipo_campo(i).eq_ignore_ascii_case("password") }
    /// Mueve lo que haga falta para que se vea el cursor.
    fn sigue_cursor(&mut self, i: Id) {
        self.cursor = true;
        self.sucio = true;
        let area = self.d[i].tag == TEXTAREA;
        if area {
            self.al_dia();
        }
        let w = self.campo_escrito(i);
        let r = self.hueco(i);
        let v = self.d.valor(i);
        let c = self.d.campo(i).cursor.min(v.len());
        let c = if self.tapado(i) { a_puntos(&v, c) } else { c };
        let (n, x) = w.sitio(&mut self.fu, c);
        if area {
            let y = n as f32 * w.lh;
            let s = &mut self.d[i].sy;
            if y < *s {
                *s = y;
            } else if y + w.lh > *s + r.h {
                *s = (y + w.lh - r.h).techo();
            }
        } else {
            let total = w.sitio(&mut self.fu, w.t.len()).1;
            let q = &mut self.d.campo(i).desp;
            if x - *q > r.w - 2.0 {
                *q = x - r.w + 2.0;
            }
            if x < *q {
                *q = x;
            }
            *q = q.min((total - r.w + 2.0).max(0.0)).max(0.0);
        }
    }
    /// La letra de un campo que cae bajo el ratón.
    pub fn campo_letra(&mut self, i: Id, x: f32, y: f32) -> usize {
        let w = self.campo_escrito(i);
        let r = self.hueco(i);
        let area = self.d[i].tag == TEXTAREA;
        let desp = self.d.campo(i).desp;
        let n = if area { (((y - r.y + self.d[i].sy) / w.lh).max(0.0) as usize).min(w.l.len() - 1) } else { 0 };
        let k = w.letra(&mut self.fu, n, x - r.x + if area { 0.0 } else { desp });
        let v = self.d.valor(i);
        if self.tapado(i) { de_puntos(&v, k) } else { k.min(v.len()) }
    }
    /// Pulsar y arrastrar dentro de un campo. `fase`: 0 arrastra, 1 pulsa, 2 doble, 3 triple.
    pub fn campo_raton(&mut self, i: Id, x: f32, y: f32, fase: u32, mayus: bool) {
        let k = self.campo_letra(i, x, y);
        let v = self.d.valor(i);
        let c = self.d.campo(i);
        match fase {
            0 => c.cursor = k,
            1 => {
                c.cursor = k;
                if !mayus {
                    c.ancla = k;
                }
            }
            2 => (c.ancla, c.cursor) = palabra(&v, k),
            _ => {
                c.ancla = v[..k].rfind('\n').map_or(0, |p| p + 1);
                c.cursor = v[k..].find('\n').map_or(v.len(), |p| k + p);
            }
        }
        self.sigue_cursor(i);
    }
    pub fn campo_elige(&mut self, i: Id, a: usize, b: usize) {
        let v = self.d.valor(i);
        // los sitios de JavaScript van en unidades UTF-16
        let f = |k: usize| {
            let mut n = 0;
            for (p, c) in v.char_indices() {
                if n >= k {
                    return p;
                }
                n += c.len_utf16();
            }
            v.len()
        };
        let c = self.d.campo(i);
        (c.ancla, c.cursor) = (f(a), f(b));
        self.sigue_cursor(i);
    }
    /// Principio y fin de lo elegido, en unidades UTF-16.
    pub fn campo_sitios(&mut self, i: Id) -> (usize, usize) {
        let v = self.d.valor(i);
        let c = self.d.campo(i);
        let (a, b) = (c.ancla.min(c.cursor).min(v.len()), c.ancla.max(c.cursor).min(v.len()));
        let f = |k: usize| v.get(..k).map_or(0, |s| s.encode_utf16().count());
        (f(a), f(b))
    }
    pub fn campo_elegido(&mut self, i: Id) -> String {
        if self.tapado(i) {
            return String::new();
        }
        let v = self.d.valor(i);
        let c = self.d.campo(i);
        v.get(c.ancla.min(c.cursor)..c.ancla.max(c.cursor).min(v.len())).unwrap_or("").to_string()
    }
    /// Cambia lo elegido por `t`. Dice si algo ha cambiado.
    pub fn campo_mete(&mut self, i: Id, t: &str) -> bool {
        let area = self.d[i].tag == TEXTAREA;
        if self.d.tiene(i, READONLY) || self.d.desactivado(i) {
            return false;
        }
        let mut t: String = if area { t.replace("\r\n", "\n").replace('\r', "\n") } else { t.chars().filter(|c| *c != '\n' && *c != '\r').collect() };
        if self.d.tipo_campo(i).eq_ignore_ascii_case("number") {
            t = t.replace(',', ".").chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')).collect();
        }
        let v = self.d.valor(i);
        let max = self.d.num(i, MAXLENGTH).filter(|m| *m >= 0.0).map(|m| m as usize);
        let c = self.d.campo(i);
        let (a, b) = (c.ancla.min(c.cursor).min(v.len()), c.ancla.max(c.cursor).min(v.len()));
        if let Some(m) = max {
            let queda = m.saturating_sub(v.encode_utf16().count() - v[a..b].encode_utf16().count());
            let mut n = 0;
            t = t.chars().take_while(|c| { n += c.len_utf16(); n <= queda }).collect();
        }
        if a == b && t.is_empty() {
            return false;
        }
        if c.atras.len() > 200 {
            c.atras.remove(0);
        }
        // escribir seguido cuenta como un solo paso al deshacer
        let seguido = t.chars().count() == 1 && a == b && !t.starts_with([' ', '\n']) && c.junto == a && !c.atras.is_empty();
        if !seguido {
            c.atras.push((v.clone(), c.ancla, c.cursor));
        }
        c.luego.clear();
        c.valor = alloc::format!("{}{}{}", &v[..a], t, &v[b..]);
        c.cursor = a + t.len();
        c.ancla = c.cursor;
        c.junto = c.cursor;
        self.d[i].est |= TOCADO;
        if area {
            self.d.sucia(i, MAQUETA);
        }
        self.c.estado(&mut self.d, i, TOCADO);
        self.sigue_cursor(i);
        true
    }
    fn deshace(&mut self, i: Id, otra: bool) -> bool {
        let v = self.d.valor(i);
        let c = self.d.campo(i);
        let (de, a) = if otra { (&mut c.luego, &mut c.atras) } else { (&mut c.atras, &mut c.luego) };
        let Some((t, p, q)) = de.pop() else { return false };
        a.push((v, c.ancla, c.cursor));
        (c.valor, c.ancla, c.cursor) = (t, p, q);
        c.junto = usize::MAX;
        self.d[i].est |= TOCADO;
        if self.d[i].tag == TEXTAREA {
            self.d.sucia(i, MAQUETA);
        }
        self.sigue_cursor(i);
        true
    }
    /// Sube o baja un paso el valor de un campo de número o de una barra.
    pub fn da_pasos(&mut self, i: Id, n: f32) -> bool {
        let rango = self.d.tipo_campo(i).eq_ignore_ascii_case("range");
        let (mut a, mut b, mut p) = self.d.escala(i);
        if !rango {
            a = self.d.num(i, MIN).unwrap_or(-1e30);
            b = self.d.num(i, MAX).unwrap_or(1e30);
            p = if p > 0.0 { p } else { 1.0 };
        } else if p <= 0.0 {
            p = (b - a) / 100.0;
        }
        let v = self.d.valor(i);
        let x = crate::camino::numero(v.trim().as_bytes()).map_or(0.0, |x| x.0);
        let base = if a > -1e29 { a } else { 0.0 };
        let q = ajusta_paso((x + n * p).clamp(a, b), base, b, p);
        if q == v {
            return false;
        }
        self.d.pon_valor(i, &q);
        self.sucio = true;
        true
    }
    /// Pone una barra donde está el ratón.
    pub fn barra_en(&mut self, i: Id, x: f32) -> bool {
        let r = self.hueco(i);
        let (a, b, p) = self.d.escala(i);
        let pw = 16.0f32.min(r.w);
        let k = ((x - r.x - pw / 2.0) / (r.w - pw).max(1.0)).clamp(0.0, 1.0);
        let q = ajusta_paso(a + (b - a) * k, a, b, p);
        if q == self.d.valor(i) {
            return false;
        }
        self.d.pon_valor(i, &q);
        self.sucio = true;
        true
    }
    /// Una tecla en el campo `i`. `k` es el nombre de JavaScript (o la letra escrita).
    pub fn campo_tecla(&mut self, i: Id, k: &str, mods: u32) -> u32 {
        let (may, ctrl) = (mods & MAYUS != 0, mods & CTRL != 0);
        let tipo = self.d.tipo_campo(i).to_ascii_lowercase();
        if self.d.desactivado(i) {
            return 0;
        }
        match (self.d[i].tag, &*tipo) {
            (SELECT, _) => {
                let v: Vec<Id> = self.d.opciones(i).into_iter().filter(|o| !self.d.desactivado(*o)).collect();
                let act = self.d.elegida(i);
                let p = v.iter().position(|o| *o == act);
                let n = match k {
                    "ArrowDown" | "ArrowRight" => p.map_or(0, |p| p + 1),
                    "ArrowUp" | "ArrowLeft" => p.map_or(0, |p| p.saturating_sub(1)),
                    "Home" => 0,
                    "End" => v.len().saturating_sub(1),
                    "Enter" | " " => return GASTA | CLIC,
                    _ if k.chars().count() == 1 && !ctrl => {
                        // salta a la que empieza por esa letra
                        let l = k.to_lowercase();
                        let ini = p.map_or(0, |p| p + 1);
                        match (0..v.len()).map(|j| (ini + j) % v.len()).find(|j| crate::caja::etiqueta_opcion(&self.d, v[*j]).to_lowercase().starts_with(&l)) {
                            Some(j) => j,
                            None => return 0,
                        }
                    }
                    _ => return 0,
                };
                let n = n.min(v.len().saturating_sub(1));
                if v.is_empty() || Some(n) == p {
                    return GASTA;
                }
                self.d.elige(i, v[n]);
                self.sucio = true;
                return GASTA | CAMBIA | DECIDE;
            }
            (INPUT, "range") => {
                let n = match k {
                    "ArrowRight" | "ArrowUp" => 1.0,
                    "ArrowLeft" | "ArrowDown" => -1.0,
                    "PageUp" => 10.0,
                    "PageDown" => -10.0,
                    "Home" => -1e9,
                    "End" => 1e9,
                    _ => return 0,
                };
                return GASTA | if self.da_pasos(i, n) { CAMBIA | DECIDE } else { 0 };
            }
            (INPUT, "checkbox" | "radio" | "button" | "submit" | "reset" | "file" | "color" | "image") => return if k == " " || k == "Enter" { GASTA | CLIC } else { 0 },
            (INPUT, "date" | "time" | "datetime-local" | "month" | "week") => {
                return match k {
                    "Enter" | " " | "ArrowDown" => GASTA | CLIC,
                    "Backspace" | "Delete" => {
                        self.d.pon_valor(i, "");
                        self.sucio = true;
                        GASTA | CAMBIA | DECIDE
                    }
                    _ => 0,
                };
            }
            _ => {}
        }
        if !self.d.se_escribe(i) {
            return 0;
        }
        let area = self.d[i].tag == TEXTAREA;
        let v = self.d.valor(i);
        let tapa = self.tapado(i);
        let c = self.d.campo(i);
        let (cur, anc) = (c.cursor.min(v.len()), c.ancla.min(v.len()));
        let (a, b) = (cur.min(anc), cur.max(anc));
        let mueve = |s: &mut Self, q: usize| {
            let c = s.d.campo(i);
            c.cursor = q;
            c.junto = usize::MAX;
            if !may {
                c.ancla = q;
            }
            s.sigue_cursor(i);
            GASTA
        };
        match k {
            "ArrowLeft" => mueve(self, if a != b && !may { a } else if ctrl && !tapa { salta(&v, cur, true) } else { antes(&v, cur) }),
            "ArrowRight" => mueve(self, if a != b && !may { b } else if ctrl && !tapa { salta(&v, cur, false) } else { despues(&v, cur) }),
            "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown" if area => {
                let w = self.campo_escrito(i);
                let (n, x) = w.sitio(&mut self.fu, cur);
                let pag = (self.hueco(i).h / w.lh).max(2.0) as usize - 1;
                let n = match k {
                    "ArrowUp" if n == 0 => return mueve(self, 0),
                    "ArrowUp" => n - 1,
                    "PageUp" => n.saturating_sub(pag),
                    "PageDown" => (n + pag).min(w.l.len() - 1),
                    _ if n + 1 >= w.l.len() => return mueve(self, v.len()),
                    _ => n + 1,
                };
                let q = w.letra(&mut self.fu, n, x);
                mueve(self, q)
            }
            "ArrowUp" | "ArrowDown" if tipo == "number" && !self.d.tiene(i, READONLY) => GASTA | if self.da_pasos(i, if k == "ArrowUp" { 1.0 } else { -1.0 }) { CAMBIA | DECIDE } else { 0 },
            "Home" => mueve(self, if area && !ctrl { v[..cur].rfind('\n').map_or(0, |p| p + 1) } else { 0 }),
            "End" => mueve(self, if area && !ctrl { v[cur..].find('\n').map_or(v.len(), |p| cur + p) } else { v.len() }),
            "Backspace" | "Delete" => {
                if a == b {
                    let q = match (k == "Backspace", ctrl && !tapa) {
                        (true, true) => salta(&v, cur, true),
                        (true, false) => antes(&v, cur),
                        (false, true) => salta(&v, cur, false),
                        _ => despues(&v, cur),
                    };
                    self.d.campo(i).ancla = q;
                }
                if self.d.campo(i).ancla == self.d.campo(i).cursor {
                    return GASTA;
                }
                let si = self.campo_mete(i, "");
                if !si {
                    self.d.campo(i).ancla = cur;
                }
                self.d.campo(i).junto = usize::MAX;
                GASTA | if si { CAMBIA } else { 0 }
            }
            "Enter" if area => GASTA | if self.campo_mete(i, "\n") { CAMBIA } else { 0 },
            "Enter" => GASTA | ENVIA,
            "a" | "A" if ctrl => {
                let c = self.d.campo(i);
                (c.ancla, c.cursor) = (0, v.len());
                self.sucio = true;
                GASTA
            }
            "z" if ctrl => GASTA | if self.deshace(i, may) { CAMBIA } else { 0 },
            "Z" | "y" if ctrl => GASTA | if self.deshace(i, true) { CAMBIA } else { 0 },
            _ if ctrl || k.chars().count() != 1 && !(k.chars().count() <= 8 && !k.is_ascii()) => 0,
            _ => GASTA | if self.campo_mete(i, k) { CAMBIA } else { 0 },
        }
    }
    /// El siguiente al que se llega con el tabulador.
    pub fn siguiente_foco(&self, de: Id, atras: bool) -> Id {
        let doc = self.d.doc;
        // con un <dialog> modal abierto no se sale de él
        let mut raiz = doc;
        let mut j = doc;
        while j != 0 {
            if self.d[j].est & MODAL != 0 {
                raiz = j;
            }
            j = self.d.sigue(j, doc);
        }
        let mut v: Vec<(i32, Id)> = Vec::new();
        let mut j = raiz;
        while j != 0 {
            if self.d[j].tipo == Tipo::Elem {
                let e = &self.d[j].estilo;
                if e.as_ref().is_none_or(|e| e.display == Display::Nada) {
                    j = self.d.salta(j, raiz);
                    continue;
                }
                let t = self.d.num(j, TABINDEX).map_or(if self.enfocable(j) { 0 } else { -1 }, |t| t as i32);
                if t >= 0 && !self.d.desactivado(j) && e.as_ref().is_some_and(|e| e.visible == Visible::Si) && self.d[j].caja.w > 0.0 {
                    v.push((if t == 0 { i32::MAX } else { t }, j));
                }
            }
            j = self.d.sigue(j, raiz);
        }
        v.sort_by_key(|x| x.0);
        if v.is_empty() {
            return 0;
        }
        let n = v.len();
        match v.iter().position(|x| x.1 == de) {
            Some(p) => v[if atras { (p + n - 1) % n } else { (p + 1) % n }].1,
            None if atras => v[n - 1].1,
            None => v[0].1,
        }
    }
    pub fn enfocable(&self, i: Id) -> bool {
        let n = &self.d[i];
        n.tipo == Tipo::Elem
            && !self.d.desactivado(i)
            && (match n.tag {
                A | AREA => self.d.tiene(i, HREF),
                INPUT => !self.d.tipo_campo(i).eq_ignore_ascii_case("hidden"),
                BUTTON | SELECT | TEXTAREA | SUMMARY | IFRAME => true,
                AUDIO | VIDEO => self.d.tiene(i, CONTROLS),
                _ => false,
            } || self.d.tiene(i, TABINDEX) || self.d.editable(i) && !self.d.editable(n.padre))
    }
    /// La letra del texto de un nodo que hay en un sitio de la caja `c` (lo colocado no lleva los espacios de sobra).
    pub fn a_nodo(&self, c: Id, k: u32) -> Option<(Id, usize)> {
        let q = &self.d[c].caja;
        let mut mejor = None;
        for f in q.lineas.iter().flat_map(|l| &l.f).filter(|f| f.k == 0) {
            if mejor.is_none() || f.ini <= k {
                // cuántas letras de este nodo hay antes
                let n: usize = q.lineas.iter().flat_map(|l| &l.f).filter(|g| g.k == 0 && g.n == f.n && g.ini < f.ini).map(|g| letras(&q.texto[g.ini as usize..g.fin as usize])).sum();
                let den = &q.texto[f.ini as usize..k.clamp(f.ini, f.fin) as usize];
                mejor = Some((f.n, n + letras(den), den.ends_with(' ')));
            }
        }
        let (n, mut quedan, esp) = mejor?;
        let t = &self.d[n].texto;
        let mut p = t.len();
        for (i, c) in t.char_indices() {
            if quedan == 0 && (!c.is_whitespace() || !esp) {
                p = i;
                break;
            }
            if !c.is_whitespace() {
                quedan -= 1;
            }
        }
        Some((n, p))
    }
    /// Al revés: dónde cae en la caja con líneas una letra de un nodo de texto.
    pub fn de_nodo(&self, n: Id, k: usize) -> Option<(Id, u32)> {
        let caja = self.caja_de_texto(n);
        if caja == 0 {
            return None;
        }
        let q = &self.d[caja].caja;
        let t = &self.d[n].texto;
        let k = k.min(t.len());
        let ante = t.get(..k).unwrap_or("");
        let mut quedan = letras(ante);
        let esp = ante.ends_with(|c: char| c.is_whitespace());
        let mut r = None;
        for f in q.lineas.iter().flat_map(|l| &l.f).filter(|f| f.k == 0 && f.n == n) {
            for (i, c) in q.texto[f.ini as usize..f.fin as usize].char_indices() {
                if quedan == 0 && (!esp || c != ' ') {
                    return Some((caja, f.ini + i as u32));
                }
                if !c.is_whitespace() {
                    quedan -= 1;
                }
            }
            r = Some(f.fin);
        }
        r.map(|p| (caja, p))
    }
    fn caja_de_texto(&self, n: Id) -> Id {
        let mut c = self.d[n].padre;
        while c != 0 && self.d[c].caja.lineas.is_empty() {
            c = self.d[c].padre;
        }
        c
    }
}
fn letras(s: &str) -> usize { s.chars().filter(|c| !c.is_whitespace()).count() }
impl Dom {
    /// Está dentro de algo con contenteditable.
    pub fn editable(&self, mut i: Id) -> bool {
        while i != 0 {
            if let Some(v) = self.attr(i, CONTENTEDITABLE) {
                return !v.eq_ignore_ascii_case("false");
            }
            i = self[i].padre;
        }
        false
    }
}
