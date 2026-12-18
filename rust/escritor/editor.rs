//! Editar: el cursor y la selección, escribir y borrar, Intro y Tab (con listas y tablas), el formato de las letras y de
//! los párrafos, insertar tablas, campos, imágenes y el índice, deshacer y rehacer, copiar y pegar, y buscar y reemplazar.
use crate::doc::*;
use crate::maqueta::{Maqueta, maqueta};
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use ru_oficina::letras::Letras;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub p: usize,
    pub i: usize,
}

pub const MAYUS: u32 = 1;
pub const CTRL: u32 = 2;
pub const ALT: u32 = 4;

#[derive(Clone)]
struct Foto {
    d: Documento,
    parte: Parte,
    cur: Pos,
    ancla: Pos,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Accion {
    Otra,
    Letra,
    Espacio,
    Borra,
}

pub struct Editor {
    pub d: Documento,
    pub letras: Letras,
    pub q: Maqueta,
    pub parte: Parte,
    /// En la cabecera y el pie: en la de qué página está el cursor.
    pub pagina_borde: usize,
    pub cur: Pos,
    pub ancla: Pos,
    /// El formato con que se escribirá (Ctrl+B sin nada seleccionado, por ejemplo).
    pub escritura: Option<u16>,
    deshacer: Vec<Foto>,
    rehacer: Vec<Foto>,
    ultima: Accion,
    pub cambiado: bool,
    /// Lo que se ha cambiado desde la última vez que se miró (para volver a pintar y avisar).
    pub tocado: bool,
    x_deseada: Option<f32>,
    /// Lo último que se copió desde aquí: el texto y el trozo de documento con su formato.
    copiado: Option<(String, Documento)>,
    /// Arrastrando con el ratón.
    pub arrastre: bool,
}

/// Que la posición quede dentro del documento.
fn ajusta(ps: &[Parrafo], mut q: Pos) -> Pos {
    if ps.is_empty() {
        return Pos::default();
    }
    q.p = q.p.min(ps.len() - 1);
    q.i = q.i.min(ps[q.p].letras.len());
    q
}
fn es_palabra(c: char) -> bool { c.is_alphanumeric() || c == '_' || c == '\'' }

impl Editor {
    pub fn nuevo(d: Documento, letras: Letras) -> Editor {
        let mut e = Editor {
            d,
            letras,
            q: Maqueta::default(),
            parte: Parte::Cuerpo,
            pagina_borde: 0,
            cur: Pos::default(),
            ancla: Pos::default(),
            escritura: None,
            deshacer: Vec::new(),
            rehacer: Vec::new(),
            ultima: Accion::Otra,
            cambiado: false,
            tocado: true,
            x_deseada: None,
            copiado: None,
            arrastre: false,
        };
        if e.d.cuerpo.is_empty() {
            let p = e.d.parrafo(Estilo::Normal);
            e.d.cuerpo.push(p);
        }
        e.rehaz_paginas();
        e
    }
    pub fn rehaz_paginas(&mut self) {
        self.q = maqueta(&self.letras, &self.d);
        self.tocado = true;
    }
    pub fn ps(&self) -> &Vec<Parrafo> { self.d.parte(self.parte) }
    fn ps_mut(&mut self) -> &mut Vec<Parrafo> { self.d.parte_mut(self.parte) }
    pub fn hay_seleccion(&self) -> bool { self.cur != self.ancla }
    /// El principio y el final de la selección.
    pub fn sel(&self) -> (Pos, Pos) { if self.cur < self.ancla { (self.cur, self.ancla) } else { (self.ancla, self.cur) } }

    // ------------------------------------------------------------------ deshacer
    fn foto(&self) -> Foto { Foto { d: self.d.clone(), parte: self.parte, cur: self.cur, ancla: self.ancla } }
    /// Antes de cambiar algo: guarda cómo estaba (las letras seguidas van juntas, palabra a palabra).
    fn recuerda(&mut self, a: Accion) {
        let junta = a != Accion::Otra && (a == self.ultima || (self.ultima == Accion::Letra && a == Accion::Espacio));
        self.ultima = a;
        if junta && !self.deshacer.is_empty() {
            return;
        }
        let f = self.foto();
        self.deshacer.push(f);
        // hasta 100 pasos, y no más de unos 48 MB de documentos guardados
        let peso = |d: &Documento| d.cuerpo.iter().chain(&d.cabecera).chain(&d.pie).map(|p| p.letras.len() * 8 + 64).sum::<usize>();
        let cada = peso(&self.d).max(1);
        let caben = (48 << 20) / cada;
        while self.deshacer.len() > caben.clamp(5, 100) {
            self.deshacer.remove(0);
        }
        self.rehacer.clear();
        self.cambiado = true;
    }
    fn hecho(&mut self) {
        self.cur = ajusta(self.ps(), self.cur);
        self.ancla = ajusta(self.ps(), self.ancla);
        self.rehaz_paginas();
        self.x_deseada = None;
    }
    pub fn deshaz(&mut self) -> bool {
        let Some(f) = self.deshacer.pop() else { return false };
        let ahora = self.foto();
        self.rehacer.push(ahora);
        self.pon_foto(f);
        true
    }
    pub fn rehaz(&mut self) -> bool {
        let Some(f) = self.rehacer.pop() else { return false };
        let ahora = self.foto();
        self.deshacer.push(ahora);
        self.pon_foto(f);
        true
    }
    fn pon_foto(&mut self, f: Foto) {
        self.d = f.d;
        self.parte = f.parte;
        self.cur = f.cur;
        self.ancla = f.ancla;
        self.ultima = Accion::Otra;
        self.cambiado = true;
        self.escritura = None;
        self.hecho();
    }

    // ------------------------------------------------------------------ formato
    /// El formato de lo que se escribe en el cursor: el de la letra de antes (o el del párrafo vacío).
    pub fn formato_cursor(&self) -> u16 {
        if let Some(f) = self.escritura {
            return f;
        }
        let ps = self.ps();
        let Some(p) = ps.get(self.cur.p) else { return 0 };
        let i = if self.hay_seleccion() { self.sel().0.i + 1 } else { self.cur.i };
        // los objetos no pasan su formato
        let mut k = i.min(p.letras.len());
        while k > 0 {
            let c = p.letras[k - 1];
            if objeto_de(c.c).is_none() {
                return c.f;
            }
            k -= 1;
        }
        p.letras.iter().find(|c| objeto_de(c.c).is_none()).map_or(p.vacio, |c| c.f)
    }
    pub fn formato_actual(&self) -> Formato { self.d.fmt(self.formato_cursor()) }
    /// Cambia el formato de las letras elegidas (o el de escritura, si no hay nada elegido).
    pub fn cambia_formato(&mut self, cambio: impl Fn(&mut Formato)) {
        if !self.hay_seleccion() {
            let mut f = self.formato_actual();
            cambio(&mut f);
            let n = self.d.formato(f);
            self.escritura = Some(n);
            // en un párrafo vacío, también el del párrafo
            let (pa, cp) = (self.parte, self.cur.p);
            if let Some(p) = self.d.parte_mut(pa).get_mut(cp) && p.letras.is_empty() {
                p.vacio = n;
            }
            self.tocado = true;
            return;
        }
        self.recuerda(Accion::Otra);
        let (a, b) = self.sel();
        let parte = self.parte;
        for pi in a.p..=b.p {
            let n = self.d.parte(parte)[pi].letras.len();
            let (i0, i1) = (if pi == a.p { a.i } else { 0 }, if pi == b.p { b.i } else { n });
            for i in i0..i1 {
                let f0 = self.d.parte(parte)[pi].letras[i].f;
                let mut f = self.d.fmt(f0);
                cambio(&mut f);
                let nf = self.d.formato(f);
                self.d.parte_mut(parte)[pi].letras[i].f = nf;
            }
        }
        self.hecho();
    }
    /// Si todas las letras elegidas cumplen algo (para negrita, cursiva...: si ya lo están, se quita).
    pub fn todas(&self, prueba: impl Fn(&Formato) -> bool) -> bool {
        if !self.hay_seleccion() {
            return prueba(&self.formato_actual());
        }
        let (a, b) = self.sel();
        let ps = self.ps();
        for pi in a.p..=b.p {
            let n = ps[pi].letras.len();
            let (i0, i1) = (if pi == a.p { a.i } else { 0 }, if pi == b.p { b.i } else { n });
            for c in &ps[pi].letras[i0..i1] {
                if objeto_de(c.c).is_none() && !prueba(&self.d.fmt(c.f)) {
                    return false;
                }
            }
        }
        true
    }
    pub fn alterna_negrita(&mut self) {
        let si = !self.todas(|f| f.negrita);
        self.cambia_formato(|f| f.negrita = si);
    }
    pub fn alterna_cursiva(&mut self) {
        let si = !self.todas(|f| f.cursiva);
        self.cambia_formato(|f| f.cursiva = si);
    }
    pub fn alterna_subrayado(&mut self) {
        let si = !self.todas(|f| f.subrayado);
        self.cambia_formato(|f| f.subrayado = si);
    }
    pub fn alterna_tachado(&mut self) {
        let si = !self.todas(|f| f.tachado);
        self.cambia_formato(|f| f.tachado = si);
    }
    /// Cambia algo de los párrafos tocados por la selección.
    pub fn cambia_parrafos(&mut self, cambio: impl Fn(&mut Parrafo)) {
        self.recuerda(Accion::Otra);
        let (a, b) = self.sel();
        for p in &mut self.ps_mut()[a.p..=b.p] {
            cambio(p);
        }
        self.hecho();
    }
    /// Pone el estilo a los párrafos elegidos. El formato propio de las letras (cursiva, un color...) se conserva.
    pub fn pon_estilo(&mut self, e: Estilo) {
        self.recuerda(Accion::Otra);
        let (a, b) = self.sel();
        let parte = self.parte;
        let nuevo = e.formato();
        for pi in a.p..=b.p {
            let antes = self.d.parte(parte)[pi].estilo.formato();
            let cambia = |f: Formato| -> Formato {
                Formato {
                    familia: if f.familia != antes.familia { f.familia } else { nuevo.familia },
                    tam: if f.tam != antes.tam { f.tam } else { nuevo.tam },
                    negrita: nuevo.negrita || (f.negrita && !antes.negrita),
                    cursiva: nuevo.cursiva || (f.cursiva && !antes.cursiva),
                    color: if f.color != antes.color { f.color } else { nuevo.color },
                    ..f
                }
            };
            let n = self.d.parte(parte)[pi].letras.len();
            for i in 0..n {
                let f = self.d.fmt(self.d.parte(parte)[pi].letras[i].f);
                let nf = self.d.formato(cambia(f));
                self.d.parte_mut(parte)[pi].letras[i].f = nf;
            }
            let v = self.d.formato(nuevo);
            let p = &mut self.d.parte_mut(parte)[pi];
            p.estilo = e;
            p.vacio = v;
            if e.nivel() > 0 {
                p.lista = Lista::Nada;
            }
        }
        self.escritura = None;
        self.hecho();
    }
    /// Lista con viñetas o numerada; si ya lo era, la quita.
    pub fn alterna_lista(&mut self, l: Lista) {
        let (a, _) = self.sel();
        let ya = self.ps().get(a.p).is_some_and(|p| p.lista == l);
        self.cambia_parrafos(|p| {
            p.lista = if ya { Lista::Nada } else { l };
            if !ya && p.estilo.nivel() > 0 {
                p.estilo = Estilo::Normal;
            }
        });
    }
    pub fn nivel(&mut self, mas: bool) {
        self.cambia_parrafos(|p| {
            if p.lista != Lista::Nada {
                p.nivel = if mas { (p.nivel + 1).min(8) } else { p.nivel.saturating_sub(1) };
            } else {
                p.sangria = if mas { p.sangria + 36.0 } else { (p.sangria - 36.0).max(0.0) };
            }
        });
    }

    // ------------------------------------------------------------------ escribir y borrar
    /// Borra lo elegido. Si la selección cruza tablas, las celdas se vacían pero la tabla queda (salvo que entre entera).
    pub fn borra_seleccion(&mut self) {
        if !self.hay_seleccion() {
            return;
        }
        let (a, b) = self.sel();
        let ps = self.d.parte_mut(self.parte);
        if a.p == b.p {
            ps[a.p].letras.drain(a.i..b.i);
        } else {
            let misma = |x: &Parrafo, y: &Parrafo| x.celda.map(|c| (c.tabla, c.fila, c.col)) == y.celda.map(|c| (c.tabla, c.fila, c.col));
            let todo_igual = (a.p..=b.p).all(|k| misma(&ps[k], &ps[a.p]));
            if todo_igual {
                let cola: Vec<Car> = ps[b.p].letras.drain(b.i..).collect();
                ps[a.p].letras.truncate(a.i);
                ps[a.p].letras.extend(cola);
                ps.drain(a.p + 1..=b.p);
            } else {
                ps[a.p].letras.truncate(a.i);
                ps[b.p].letras.drain(..b.i);
                // en medio: fuera de las tablas se quita; de las tablas, solo las que entran enteras
                let mut quita = vec![false; ps.len()];
                for k in a.p + 1..b.p {
                    match ps[k].celda {
                        None => quita[k] = true,
                        Some(c) => {
                            let entera = ps.iter().enumerate().filter(|(_, x)| x.celda.is_some_and(|y| y.tabla == c.tabla)).all(|(j, _)| j > a.p && j < b.p);
                            if entera {
                                quita[k] = true;
                            } else {
                                ps[k].letras.clear();
                            }
                        }
                    }
                }
                let mut k = 0;
                ps.retain(|_| {
                    k += 1;
                    !quita[k - 1]
                });
                let quitados = quita[..b.p].iter().filter(|x| **x).count();
                let bp = b.p - quitados;
                // si el primero y el último quedan juntos y fuera de tablas, se unen
                if bp == a.p + 1 && ps[a.p].celda.is_none() && ps[bp].celda.is_none() {
                    let cola = core::mem::take(&mut ps[bp].letras);
                    ps[a.p].letras.extend(cola);
                    ps.remove(bp);
                }
            }
        }
        self.cur = a;
        self.ancla = a;
    }
    /// Escribe texto en el cursor (los saltos de línea hacen párrafos nuevos).
    pub fn escribe(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        let un = t.chars().count() == 1 && !t.contains('\n');
        self.recuerda(if !un { Accion::Otra } else if t == " " { Accion::Espacio } else { Accion::Letra });
        self.borra_seleccion();
        let f = self.formato_cursor();
        for (k, trozo) in t.split('\n').enumerate() {
            if k > 0 {
                self.parte_parrafo();
            }
            let trozo = trozo.trim_end_matches('\r');
            let (p, i) = (self.cur.p, self.cur.i);
            let nuevas: Vec<Car> = trozo.chars().filter(|c| *c == '\t' || *c == LINEA || !c.is_control()).map(|c| Car { c, f }).collect();
            let n = nuevas.len();
            let ps = self.ps_mut();
            ps[p].letras.splice(i..i, nuevas);
            self.cur.i += n;
        }
        self.ancla = self.cur;
        self.hecho();
    }
    /// Pone un carácter que representa un objeto.
    pub fn pon_objeto(&mut self, o: Objeto) {
        self.recuerda(Accion::Otra);
        self.borra_seleccion();
        let c = self.d.objeto(o);
        let f = self.formato_cursor();
        let (p, i) = (self.cur.p, self.cur.i);
        self.ps_mut()[p].letras.insert(i, Car { c, f });
        self.cur.i += 1;
        self.ancla = self.cur;
        self.hecho();
    }
    /// Parte el párrafo en el cursor (sin guardar para deshacer).
    fn parte_parrafo(&mut self) {
        let (p, i) = (self.cur.p, self.cur.i);
        let mut nuevo = self.ps()[p].hermano();
        // tras un título, texto normal (y a la izquierda: centrar el título no centra lo que sigue)
        if (nuevo.estilo.nivel() > 0 || matches!(nuevo.estilo, Estilo::Subtitulo)) && i >= self.ps()[p].letras.len() {
            let n = self.d.parrafo(Estilo::Normal);
            nuevo.estilo = Estilo::Normal;
            nuevo.vacio = n.vacio;
            nuevo.alin = Alin::Izq;
        }
        let f = self.formato_cursor();
        let ps = self.ps_mut();
        nuevo.letras = ps[p].letras.split_off(i);
        if nuevo.letras.is_empty() && nuevo.estilo == ps[p].estilo {
            nuevo.vacio = f;
        }
        ps.insert(p + 1, nuevo);
        self.cur = Pos { p: p + 1, i: 0 };
    }
    pub fn intro(&mut self) {
        self.recuerda(Accion::Otra);
        self.borra_seleccion();
        // en una lista, Intro en un elemento vacío sale de la lista
        let p = self.cur.p;
        if self.ps()[p].lista != Lista::Nada && self.ps()[p].letras.is_empty() {
            let ps = self.ps_mut();
            if ps[p].nivel > 0 {
                ps[p].nivel -= 1;
            } else {
                ps[p].lista = Lista::Nada;
            }
            return self.hecho();
        }
        self.parte_parrafo();
        self.ancla = self.cur;
        self.hecho();
    }
    /// Ctrl+Intro: lo que sigue va en una página nueva.
    pub fn salto_de_pagina(&mut self) {
        if self.parte != Parte::Cuerpo {
            return;
        }
        self.recuerda(Accion::Otra);
        self.borra_seleccion();
        self.parte_parrafo();
        let p = self.cur.p;
        self.d.cuerpo[p].salto = true;
        self.ancla = self.cur;
        self.hecho();
    }
    /// Retroceso (`atras`) o Supr.
    pub fn borra(&mut self, atras: bool, palabra: bool) {
        if self.hay_seleccion() {
            self.recuerda(Accion::Otra);
            self.borra_seleccion();
            return self.hecho();
        }
        let Pos { p, i } = self.cur;
        let ps = self.ps();
        if atras && i == 0 {
            // al principio de un elemento de lista, primero se quita la viñeta; en un salto de página, el salto
            if ps[p].lista != Lista::Nada || ps[p].sangria > 0.0 || ps[p].salto {
                return self.cambia_parrafos(|x| {
                    if x.lista != Lista::Nada {
                        x.lista = Lista::Nada;
                    } else if x.salto {
                        x.salto = false;
                    } else {
                        x.sangria = 0.0;
                    }
                });
            }
            if p == 0 || ps[p - 1].celda != ps[p].celda {
                return;
            }
            self.recuerda(Accion::Otra);
            let ps = self.ps_mut();
            let resto = core::mem::take(&mut ps[p].letras);
            let n = ps[p - 1].letras.len();
            // si el de antes está vacío, se queda el formato de este
            if n == 0 {
                let mut este = ps.remove(p);
                este.letras = resto;
                este.salto = ps[p - 1].salto;
                ps[p - 1] = este;
            } else {
                ps[p - 1].letras.extend(resto);
                ps.remove(p);
            }
            self.cur = Pos { p: p - 1, i: n };
        } else if !atras && i >= ps[p].letras.len() {
            if p + 1 >= ps.len() || ps[p + 1].celda != ps[p].celda {
                return;
            }
            self.recuerda(Accion::Otra);
            let ps = self.ps_mut();
            let resto = ps.remove(p + 1).letras;
            ps[p].letras.extend(resto);
        } else {
            let letras = &ps[p].letras;
            let (a, b) = if atras {
                let mut a = i - 1;
                if palabra {
                    while a > 0 && !es_palabra(letras[a].c) {
                        a -= 1;
                    }
                    while a > 0 && es_palabra(letras[a - 1].c) {
                        a -= 1;
                    }
                }
                (a, i)
            } else {
                let mut b = i + 1;
                if palabra {
                    while b < letras.len() && es_palabra(letras[b - 1].c) && es_palabra(letras[b].c) {
                        b += 1;
                    }
                    while b < letras.len() && letras[b].c == ' ' {
                        b += 1;
                    }
                }
                (i, b)
            };
            self.recuerda(Accion::Borra);
            self.ps_mut()[p].letras.drain(a..b);
            self.cur = Pos { p, i: a };
        }
        self.ancla = self.cur;
        self.hecho();
    }

    // ------------------------------------------------------------------ tablas
    /// La celda del párrafo del cursor.
    pub fn celda(&self) -> Option<Celda> { self.ps().get(self.cur.p).and_then(|p| p.celda) }
    /// Inserta una tabla de `filas` × `cols` después del párrafo del cursor, y pone el cursor en la primera celda.
    pub fn inserta_tabla(&mut self, filas: usize, cols: usize) {
        if self.parte != Parte::Cuerpo || self.celda().is_some() {
            return;
        }
        self.recuerda(Accion::Otra);
        self.borra_seleccion();
        let t = self.d.tabla_nueva();
        // si el cursor está en medio de un párrafo, se parte; la tabla va delante de lo que queda a la derecha
        if self.cur.i > 0 {
            self.parte_parrafo();
        }
        let donde = self.cur.p;
        let mut nuevos = Vec::new();
        for f in 0..filas.clamp(1, 200) {
            for c in 0..cols.clamp(1, 20) {
                let mut x = self.d.parrafo(Estilo::Normal);
                x.celda = Some(Celda { tabla: t, fila: f as u16, col: c as u16 });
                x.interlineado = 100;
                nuevos.push(x);
            }
        }
        let n = nuevos.len();
        self.d.cuerpo.splice(donde..donde, nuevos);
        // detrás de la tabla, siempre un párrafo donde seguir escribiendo
        if donde + n >= self.d.cuerpo.len() || self.d.cuerpo[donde + n].celda.is_some() {
            let x = self.d.parrafo(Estilo::Normal);
            self.d.cuerpo.insert(donde + n, x);
        }
        self.cur = Pos { p: donde, i: 0 };
        self.ancla = self.cur;
        self.hecho();
    }
    fn parrafos_de_tabla(&self, t: u32) -> Vec<usize> { (0..self.d.cuerpo.len()).filter(|i| self.d.cuerpo[*i].celda.is_some_and(|c| c.tabla == t)).collect() }
    fn medida_tabla(&self, t: u32) -> (u16, u16) {
        let ks = self.parrafos_de_tabla(t);
        let f = ks.iter().filter_map(|k| self.d.cuerpo[*k].celda.map(|c| c.fila)).max().unwrap_or(0) + 1;
        let c = ks.iter().filter_map(|k| self.d.cuerpo[*k].celda.map(|c| c.col)).max().unwrap_or(0) + 1;
        (f, c)
    }
    /// Pone los párrafos de la tabla en orden de lectura (fila a fila, columna a columna).
    fn ordena_tabla(&mut self, t: u32) {
        let ks = self.parrafos_de_tabla(t);
        let Some(&ini) = ks.first() else { return };
        let mut ps: Vec<Parrafo> = Vec::new();
        for k in ks.iter().rev() {
            ps.push(self.d.cuerpo.remove(*k));
        }
        ps.reverse();
        ps.sort_by_key(|p| p.celda.map(|c| (c.fila, c.col)));
        self.d.cuerpo.splice(ini..ini, ps);
    }
    /// Añade una fila debajo de la del cursor (o una columna a su derecha).
    pub fn tabla_anade(&mut self, columna: bool) {
        let Some(c) = self.celda() else { return };
        self.recuerda(Accion::Otra);
        let (filas, cols) = self.medida_tabla(c.tabla);
        for p in &mut self.d.cuerpo {
            if let Some(k) = p.celda.as_mut().filter(|k| k.tabla == c.tabla) {
                if columna && k.col > c.col {
                    k.col += 1;
                } else if !columna && k.fila > c.fila {
                    k.fila += 1;
                }
            }
        }
        let cuantos = if columna { filas } else { cols };
        for n in 0..cuantos {
            let mut x = self.d.parrafo(Estilo::Normal);
            x.interlineado = 100;
            x.celda = Some(if columna { Celda { tabla: c.tabla, fila: n, col: c.col + 1 } } else { Celda { tabla: c.tabla, fila: c.fila + 1, col: n } });
            let fin = *self.parrafos_de_tabla(c.tabla).last().unwrap_or(&0);
            self.d.cuerpo.insert(fin + 1, x);
        }
        self.ordena_tabla(c.tabla);
        self.hecho();
    }
    /// Quita la fila (o la columna) del cursor; si era la última, la tabla entera.
    pub fn tabla_quita(&mut self, columna: bool) {
        let Some(c) = self.celda() else { return };
        self.recuerda(Accion::Otra);
        let (filas, cols) = self.medida_tabla(c.tabla);
        let todo = if columna { cols <= 1 } else { filas <= 1 };
        let primero = *self.parrafos_de_tabla(c.tabla).first().unwrap_or(&0);
        self.d.cuerpo.retain(|p| match p.celda {
            Some(k) if k.tabla == c.tabla => !(todo || (columna && k.col == c.col) || (!columna && k.fila == c.fila)),
            _ => true,
        });
        for p in &mut self.d.cuerpo {
            if let Some(k) = p.celda.as_mut().filter(|k| k.tabla == c.tabla) {
                if columna && k.col > c.col {
                    k.col -= 1;
                } else if !columna && k.fila > c.fila {
                    k.fila -= 1;
                }
            }
        }
        if self.d.cuerpo.is_empty() {
            let p = self.d.parrafo(Estilo::Normal);
            self.d.cuerpo.push(p);
        }
        self.cur = Pos { p: primero.min(self.d.cuerpo.len() - 1), i: 0 };
        self.ancla = self.cur;
        self.hecho();
    }
    /// Tab en una tabla: a la celda siguiente (en la última, una fila nueva).
    fn celda_siguiente(&mut self, atras: bool) {
        let Some(c) = self.celda() else { return };
        let ks = self.parrafos_de_tabla(c.tabla);
        let actual = (c.fila, c.col);
        let celdas: Vec<(u16, u16, usize)> = ks.iter().filter_map(|k| self.d.cuerpo[*k].celda.map(|x| (x.fila, x.col, *k))).collect();
        let mut distintas: Vec<(u16, u16)> = celdas.iter().map(|x| (x.0, x.1)).collect();
        distintas.dedup();
        let i = distintas.iter().position(|x| *x == actual).unwrap_or(0);
        let destino = if atras { i.checked_sub(1) } else { (i + 1 < distintas.len()).then_some(i + 1) };
        match destino {
            Some(j) => {
                let (f, col) = distintas[j];
                let k = celdas.iter().find(|x| x.0 == f && x.1 == col).map_or(0, |x| x.2);
                self.cur = Pos { p: k, i: 0 };
                self.ancla = Pos { p: k, i: self.d.cuerpo[k].letras.len() };
                core::mem::swap(&mut self.cur, &mut self.ancla);
            }
            None if !atras => {
                self.tabla_anade(false);
                let ks = self.parrafos_de_tabla(c.tabla);
                if let Some(&k) = ks.iter().find(|k| self.d.cuerpo[**k].celda.is_some_and(|x| x.fila == c.fila + 1 && x.col == 0)) {
                    self.cur = Pos { p: k, i: 0 };
                    self.ancla = self.cur;
                }
            }
            None => {}
        }
        self.tocado = true;
    }

    // ------------------------------------------------------------------ moverse
    fn mueve_a(&mut self, q: Pos, extiende: bool) {
        self.cur = ajusta(self.ps(), q);
        if !extiende {
            self.ancla = self.cur;
        }
        self.escritura = None;
        self.ultima = Accion::Otra;
        self.tocado = true;
    }
    fn izquierda(&self, q: Pos, palabra: bool) -> Pos {
        let ps = self.ps();
        if q.i == 0 {
            return if q.p > 0 { Pos { p: q.p - 1, i: ps[q.p - 1].letras.len() } } else { q };
        }
        let l = &ps[q.p].letras;
        let mut i = q.i - 1;
        if palabra {
            while i > 0 && !es_palabra(l[i].c) {
                i -= 1;
            }
            while i > 0 && es_palabra(l[i - 1].c) {
                i -= 1;
            }
        }
        Pos { p: q.p, i }
    }
    fn derecha(&self, q: Pos, palabra: bool) -> Pos {
        let ps = self.ps();
        let l = &ps[q.p].letras;
        if q.i >= l.len() {
            return if q.p + 1 < ps.len() { Pos { p: q.p + 1, i: 0 } } else { q };
        }
        let mut i = q.i + 1;
        if palabra {
            while i < l.len() && es_palabra(l[i - 1].c) && es_palabra(l[i].c) {
                i += 1;
            }
            while i < l.len() && l[i].c == ' ' {
                i += 1;
            }
        }
        Pos { p: q.p, i }
    }
    /// La línea de arriba o de abajo (`n` líneas), manteniendo la columna.
    fn vertical(&mut self, n: i32) -> Pos {
        let Some(k) = self.q.linea_de(self.parte, self.cur.p, self.cur.i, self.pagina_borde) else { return self.cur };
        let (_, x, _, _) = self.q.cursor(self.parte, self.cur.p, self.cur.i, self.pagina_borde).unwrap_or((0, 0.0, 0.0, 0.0));
        let xd = *self.x_deseada.get_or_insert(x);
        let parte = self.parte;
        let pb = self.pagina_borde;
        let lineas: Vec<usize> = (0..self.q.lineas.len()).filter(|j| self.q.lineas[*j].parte == parte && (parte == Parte::Cuerpo || self.q.lineas[*j].pagina == pb)).collect();
        let Some(i) = lineas.iter().position(|j| *j == k) else { return self.cur };
        let destino = (i as i32 + n).min(lineas.len() as i32 - 1).max(0) as usize;
        if destino == i {
            return if n < 0 { Pos { p: self.cur.p, i: 0 } } else { Pos { p: self.cur.p, i: self.ps()[self.cur.p].letras.len() } };
        }
        let l = &self.q.lineas[lineas[destino]];
        let (p, i) = self.q.posicion(parte, l.pagina, xd, l.y + l.alto / 2.0).unwrap_or((l.p, l.ini));
        Pos { p, i }
    }
    fn inicio_fin_linea(&self, fin: bool) -> Pos {
        let Some(k) = self.q.linea_de(self.parte, self.cur.p, self.cur.i, self.pagina_borde) else { return self.cur };
        let l = &self.q.lineas[k];
        if l.indice.is_some() {
            return Pos { p: l.p, i: if fin { 1 } else { 0 } };
        }
        let ps = self.ps();
        let mut i = if fin { l.fin } else { l.ini };
        if fin && i > l.ini && i < ps[l.p].letras.len() {
            i -= 1; // antes del espacio que corta la línea
        }
        Pos { p: l.p, i }
    }

    /// Una tecla. `tecla` es el código USB, `letra` lo que escribe y `mods` los modificadores. Devuelve si la usó.
    pub fn tecla(&mut self, tecla: u32, letra: u32, mods: u32) -> bool {
        let (ctrl, mayus, alt) = (mods & CTRL != 0, mods & MAYUS != 0, mods & ALT != 0);
        let mantiene_x = matches!(tecla, 0x51 | 0x52 | 0x4B | 0x4E);
        let x = self.x_deseada;
        let hecho = match tecla {
            0x50 => {
                let q = if self.hay_seleccion() && !mayus { self.sel().0 } else { self.izquierda(self.cur, ctrl) };
                self.mueve_a(q, mayus);
                true
            }
            0x4F => {
                let q = if self.hay_seleccion() && !mayus { self.sel().1 } else { self.derecha(self.cur, ctrl) };
                self.mueve_a(q, mayus);
                true
            }
            0x52 | 0x51 | 0x4B | 0x4E => {
                let n = match tecla {
                    0x52 => -1,
                    0x51 => 1,
                    0x4B => -30,
                    _ => 30,
                };
                self.x_deseada = x;
                let q = self.vertical(n);
                let xd = self.x_deseada;
                self.mueve_a(q, mayus);
                self.x_deseada = xd;
                true
            }
            0x4A => {
                let q = if ctrl { Pos::default() } else { self.inicio_fin_linea(false) };
                self.mueve_a(q, mayus);
                true
            }
            0x4D => {
                let q = if ctrl {
                    let n = self.ps().len() - 1;
                    Pos { p: n, i: self.ps()[n].letras.len() }
                } else {
                    self.inicio_fin_linea(true)
                };
                self.mueve_a(q, mayus);
                true
            }
            0x2A => {
                self.borra(true, ctrl);
                true
            }
            0x4C => {
                self.borra(false, ctrl);
                true
            }
            0x28 | 0x58 if ctrl => {
                self.salto_de_pagina();
                true
            }
            0x28 | 0x58 if mayus => {
                self.escribe("\u{2028}");
                true
            }
            0x28 | 0x58 => {
                self.intro();
                true
            }
            0x2B => {
                if self.celda().is_some() {
                    self.celda_siguiente(mayus);
                } else if self.ps()[self.cur.p].lista != Lista::Nada && (self.cur.i == 0 || self.hay_seleccion() || mayus) {
                    self.nivel(!mayus);
                } else if !mayus {
                    self.escribe("\t");
                }
                true
            }
            _ if ctrl && !alt => match tecla {
                0x04 => {
                    let n = self.ps().len() - 1;
                    self.ancla = Pos::default();
                    self.cur = Pos { p: n, i: self.ps()[n].letras.len() };
                    self.tocado = true;
                    true
                }
                0x05 => {
                    self.alterna_negrita();
                    true
                }
                0x0C => {
                    self.alterna_cursiva();
                    true
                }
                0x18 => {
                    self.alterna_subrayado();
                    true
                }
                0x1D if mayus => self.rehaz(),
                0x1D => self.deshaz(),
                0x1C => self.rehaz(),
                0x08 => {
                    self.cambia_parrafos(|p| p.alin = Alin::Centro);
                    true
                }
                0x0F => {
                    self.cambia_parrafos(|p| p.alin = Alin::Izq);
                    true
                }
                0x15 => {
                    self.cambia_parrafos(|p| p.alin = Alin::Dcha);
                    true
                }
                0x0D => {
                    self.cambia_parrafos(|p| p.alin = Alin::Just);
                    true
                }
                0x27 => {
                    self.pon_estilo(Estilo::Normal);
                    true
                }
                0x1E..=0x20 => {
                    self.pon_estilo([Estilo::T1, Estilo::T2, Estilo::T3][(tecla - 0x1E) as usize]);
                    true
                }
                _ => false,
            },
            _ => {
                if let Some(c) = char::from_u32(letra).filter(|c| !c.is_control() && (!ctrl || alt)) {
                    let mut b = [0u8; 4];
                    self.escribe(c.encode_utf8(&mut b));
                    true
                } else {
                    false
                }
            }
        };
        if !mantiene_x {
            self.x_deseada = None;
        }
        hecho
    }

    // ------------------------------------------------------------------ ratón
    /// Pulsar en la hoja `pagina`, en `x`,`y` puntos. `clics`: 2 elige la palabra, 3 el párrafo. Doble clic en el margen de
    /// arriba o de abajo pasa a escribir la cabecera o el pie (y en el cuerpo, se vuelve).
    pub fn pulsa(&mut self, pagina: usize, x: f32, y: f32, mayus: bool, clics: u32) {
        let h = self.d.hoja;
        let zona = if y < h.margenes[0] * 0.9 { Parte::Cabecera } else if y > h.alto - h.margenes[2] * 0.9 { Parte::Pie } else { Parte::Cuerpo };
        if clics >= 2 && zona != self.parte {
            self.parte = zona;
            self.pagina_borde = pagina;
            if self.ps().is_empty() {
                let p = self.d.parrafo(Estilo::Normal);
                self.ps_mut().push(p);
            }
            self.rehaz_paginas();
            let (p, i) = self.q.posicion(zona, pagina, x, y).unwrap_or((0, 0));
            self.cur = Pos { p, i };
            self.ancla = self.cur;
            return;
        }
        if zona != self.parte && self.parte != Parte::Cuerpo {
            // fuera de la cabecera o del pie: se sigue en ellos, al principio o al final
        }
        if self.parte != Parte::Cuerpo {
            self.pagina_borde = pagina;
        }
        let Some((p, i)) = self.q.posicion(self.parte, pagina, x, y) else { return };
        let q = Pos { p, i };
        self.escritura = None;
        self.ultima = Accion::Otra;
        self.x_deseada = None;
        match clics {
            2 => {
                let l = &self.ps()[p].letras;
                let (mut a, mut b) = (i.min(l.len()), i.min(l.len()));
                while a > 0 && es_palabra(l[a - 1].c) {
                    a -= 1;
                }
                while b < l.len() && es_palabra(l[b].c) {
                    b += 1;
                }
                self.ancla = Pos { p, i: a };
                self.cur = Pos { p, i: b };
            }
            3.. => {
                self.ancla = Pos { p, i: 0 };
                self.cur = Pos { p, i: self.ps()[p].letras.len() };
            }
            _ => {
                self.cur = q;
                if !mayus {
                    self.ancla = q;
                }
                self.arrastre = true;
            }
        }
        self.tocado = true;
    }
    pub fn arrastra(&mut self, pagina: usize, x: f32, y: f32) {
        if !self.arrastre {
            return;
        }
        if let Some((p, i)) = self.q.posicion(self.parte, pagina, x, y) {
            self.cur = Pos { p, i };
            self.tocado = true;
        }
    }
    /// El objeto que hay justo en `x`,`y` (para rellenar un campo o cambiar el tamaño de una imagen).
    pub fn objeto_en(&self, pagina: usize, x: f32, y: f32) -> Option<(Pos, usize)> {
        for l in &self.q.lineas {
            if l.parte != self.parte || l.pagina != pagina || y < l.y || y > l.y + l.alto || l.indice.is_some() {
                continue;
            }
            for i in l.ini..l.fin {
                let c = self.ps().get(l.p)?.letras.get(i)?.c;
                if let Some(k) = objeto_de(c) && x >= l.x + l.xs[i - l.ini] && x < l.x + l.xs[i - l.ini + 1] {
                    return Some((Pos { p: l.p, i }, k));
                }
            }
        }
        None
    }

    // ------------------------------------------------------------------ copiar y pegar
    /// Copia lo elegido: da el texto (para el portapapeles del sistema) y se queda el trozo con su formato.
    pub fn copia(&mut self) -> String {
        let (a, b) = self.sel();
        let mut t = String::new();
        let mut trozo = Documento::nuevo();
        trozo.cuerpo.clear();
        let ps = self.ps().clone();
        for pi in a.p..=b.p {
            let p = &ps[pi];
            let (i0, i1) = (if pi == a.p { a.i } else { 0 }, if pi == b.p { b.i } else { p.letras.len() });
            let mut np = p.clone();
            np.letras.clear();
            np.vacio = trozo.formato(self.d.fmt(p.vacio));
            for c in &p.letras[i0..i1.max(i0)] {
                let f = trozo.formato(self.d.fmt(c.f));
                let ch = match self.d.obj(c.c) {
                    Some(o) => trozo.objeto(o.clone()),
                    None => c.c,
                };
                np.letras.push(Car { c: ch, f });
                if objeto_de(c.c).is_none() {
                    t.push(if c.c == LINEA { '\n' } else { c.c });
                }
            }
            trozo.cuerpo.push(np);
            if pi < b.p {
                let otra_celda = ps[pi + 1].celda.is_some() && ps[pi + 1].celda.map(|c| (c.tabla, c.fila)) == p.celda.map(|c| (c.tabla, c.fila));
                t.push(if otra_celda && ps[pi + 1].celda != p.celda { '\t' } else { '\n' });
            }
        }
        // las tablas copiadas a medias se pegan como texto
        let tablas: Vec<u32> = trozo.cuerpo.iter().filter_map(|p| p.celda.map(|c| c.tabla)).collect();
        for t in tablas {
            let enteras = ps.iter().filter(|p| p.celda.is_some_and(|c| c.tabla == t)).count() == trozo.cuerpo.iter().filter(|p| p.celda.is_some_and(|c| c.tabla == t)).count();
            if !enteras {
                trozo.cuerpo.iter_mut().filter(|p| p.celda.is_some_and(|c| c.tabla == t)).for_each(|p| p.celda = None);
            }
        }
        self.copiado = Some((t.clone(), trozo));
        t
    }
    pub fn corta(&mut self) -> String {
        let t = self.copia();
        if self.hay_seleccion() {
            self.recuerda(Accion::Otra);
            self.borra_seleccion();
            self.hecho();
        }
        t
    }
    /// Pega lo del portapapeles del sistema. Si es lo que se copió desde aquí, con su formato.
    pub fn pega(&mut self, t: &str) {
        let rico = self.copiado.as_ref().filter(|(x, _)| x == t).map(|(_, d)| d.clone());
        let Some(trozo) = rico else { return self.escribe(t) };
        self.recuerda(Accion::Otra);
        self.borra_seleccion();
        let en_tabla = self.celda();
        let base_tabla = self.d.tabla_nueva();
        let mut nuevos: Vec<Parrafo> = Vec::new();
        for p in &trozo.cuerpo {
            let mut np = p.clone();
            np.vacio = self.d.formato(trozo.fmt(p.vacio));
            np.letras = p
                .letras
                .iter()
                .map(|c| {
                    let f = self.d.formato(trozo.fmt(c.f));
                    let ch = match trozo.obj(c.c) {
                        Some(o) => self.d.objeto(o.clone()),
                        None => c.c,
                    };
                    Car { c: ch, f }
                })
                .collect();
            np.celda = match (en_tabla, p.celda) {
                (Some(c), _) => Some(c),
                (None, Some(c)) if self.parte == Parte::Cuerpo => Some(Celda { tabla: base_tabla + c.tabla, ..c }),
                _ => None,
            };
            nuevos.push(np);
        }
        let Pos { p, i } = self.cur;
        let ps = self.d.parte_mut(self.parte);
        let cola = ps[p].letras.split_off(i);
        let n = nuevos.len();
        let primero = nuevos.remove(0);
        if n == 1 {
            let k = primero.letras.len();
            ps[p].letras.extend(primero.letras);
            ps[p].letras.extend(cola);
            self.cur = Pos { p, i: i + k };
        } else {
            let tiene_tabla = primero.celda.is_some() && en_tabla.is_none();
            if tiene_tabla {
                // la tabla va entera entre la primera mitad y la cola
                let mut resto = vec![primero];
                resto.extend(nuevos);
                let mut final_ = ps[p].hermano();
                final_.letras = cola;
                resto.push(final_);
                let k = resto.len();
                ps.splice(p + 1..p + 1, resto);
                self.cur = Pos { p: p + k, i: 0 };
            } else {
                ps[p].letras.extend(primero.letras);
                let mut ultimo = nuevos.pop().unwrap_or_else(|| ps[p].hermano());
                let k = ultimo.letras.len();
                ultimo.letras.extend(cola);
                nuevos.push(ultimo);
                let m = nuevos.len();
                ps.splice(p + 1..p + 1, nuevos);
                self.cur = Pos { p: p + m, i: k };
            }
        }
        self.ancla = self.cur;
        self.hecho();
    }

    // ------------------------------------------------------------------ buscar y reemplazar
    fn igual(a: char, b: char, mayusculas: bool) -> bool {
        if mayusculas {
            return a == b;
        }
        let base = |c: char| -> char {
            let c = c.to_lowercase().next().unwrap_or(c);
            match c {
                'á' | 'à' | 'â' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                _ => c,
            }
        };
        base(a) == base(b)
    }
    /// Busca `t` desde el cursor (hacia delante, dando la vuelta) en la parte que se está escribiendo, y lo elige.
    pub fn busca(&mut self, t: &str, mayusculas: bool, atras: bool) -> bool {
        let aguja: Vec<char> = t.chars().collect();
        if aguja.is_empty() {
            return false;
        }
        let ps = self.ps();
        let mut todas: Vec<Pos> = Vec::new();
        for (pi, p) in ps.iter().enumerate() {
            let l = &p.letras;
            if l.len() < aguja.len() {
                continue;
            }
            for i in 0..=l.len() - aguja.len() {
                if aguja.iter().enumerate().all(|(k, c)| Self::igual(l[i + k].c, *c, mayusculas)) {
                    todas.push(Pos { p: pi, i });
                }
            }
        }
        if todas.is_empty() {
            return false;
        }
        let (a, b) = self.sel();
        let q = if atras {
            todas.iter().rev().find(|x| **x < a).or(todas.last()).copied()
        } else {
            todas.iter().find(|x| **x >= b && **x != a || (**x > a && **x >= b)).or(todas.first()).copied()
        };
        let Some(q) = q else { return false };
        self.ancla = q;
        self.cur = Pos { p: q.p, i: q.i + aguja.len() };
        self.tocado = true;
        true
    }
    /// Si lo elegido es `t`, lo cambia por `por`; después busca el siguiente.
    pub fn reemplaza(&mut self, t: &str, por: &str, mayusculas: bool) -> bool {
        let (a, b) = self.sel();
        let elegido: String = if a.p == b.p { self.ps()[a.p].letras[a.i..b.i].iter().map(|c| c.c).collect() } else { String::new() };
        let ok = elegido.chars().count() == t.chars().count() && elegido.chars().zip(t.chars()).all(|(x, y)| Self::igual(x, y, mayusculas));
        if ok {
            self.recuerda(Accion::Otra);
            self.cambia_texto(a, b, por);
            self.hecho();
        }
        self.busca(t, mayusculas, false)
    }
    fn cambia_texto(&mut self, a: Pos, b: Pos, por: &str) {
        let f = self.ps()[a.p].letras.get(a.i).map_or(self.ps()[a.p].vacio, |c| c.f);
        let nuevas: Vec<Car> = por.chars().filter(|c| !c.is_control()).map(|c| Car { c, f }).collect();
        let n = nuevas.len();
        self.ps_mut()[a.p].letras.splice(a.i..b.i, nuevas);
        self.ancla = a;
        self.cur = Pos { p: a.p, i: a.i + n };
    }
    /// Cambia todas las veces que sale `t`. Devuelve cuántas.
    pub fn reemplaza_todo(&mut self, t: &str, por: &str, mayusculas: bool) -> usize {
        let aguja: Vec<char> = t.chars().collect();
        if aguja.is_empty() {
            return 0;
        }
        self.recuerda(Accion::Otra);
        let mut n = 0;
        let np = self.ps().len();
        for pi in 0..np {
            let mut i = 0;
            while i + aguja.len() <= self.ps()[pi].letras.len() {
                let l = &self.ps()[pi].letras;
                if aguja.iter().enumerate().all(|(k, c)| Self::igual(l[i + k].c, *c, mayusculas)) {
                    self.cambia_texto(Pos { p: pi, i }, Pos { p: pi, i: i + aguja.len() }, por);
                    i += por.chars().filter(|c| !c.is_control()).count();
                    n += 1;
                } else {
                    i += 1;
                }
            }
        }
        if n == 0 {
            self.deshacer.pop();
        }
        self.hecho();
        n
    }

    // ------------------------------------------------------------------ objetos y enlaces
    /// Cambia un objeto (rellenar un campo, el tamaño de una imagen), con deshacer.
    pub fn cambia_objeto(&mut self, k: usize, cambio: impl FnOnce(&mut Objeto)) {
        if k >= self.d.objetos.len() {
            return;
        }
        self.recuerda(Accion::Otra);
        cambio(&mut self.d.objetos[k]);
        self.hecho();
    }
    /// Marca una opción y desmarca las demás de su grupo (las que se llaman igual).
    pub fn marca_opcion(&mut self, k: usize) {
        let Some(Objeto::Campo(c)) = self.d.objetos.get(k) else { return };
        let grupo = c.nombre.clone();
        self.recuerda(Accion::Otra);
        for (i, o) in self.d.objetos.iter_mut().enumerate() {
            if let Objeto::Campo(x) = o && x.tipo == TipoCampo::Opcion && x.nombre == grupo {
                x.marcada = i == k;
            }
        }
        self.hecho();
    }
    /// Pone un enlace a lo elegido (o lo quita, con `url` vacía).
    pub fn pon_enlace(&mut self, url: &str) {
        let k = if url.is_empty() {
            0
        } else {
            self.d.enlaces.push(url.into());
            self.d.enlaces.len().min(u16::MAX as usize) as u16
        };
        self.cambia_formato(|f| f.enlace = k);
    }
    /// El objeto que hay justo antes del cursor (o el elegido, si se eligió solo uno).
    pub fn objeto_cursor(&self) -> Option<usize> {
        let (a, b) = self.sel();
        let ps = self.ps();
        let c = if a.p == b.p && b.i == a.i + 1 { ps.get(a.p)?.letras.get(a.i)? } else if self.cur.i > 0 { ps.get(self.cur.p)?.letras.get(self.cur.i - 1)? } else { return None };
        objeto_de(c.c)
    }
    /// Cambia la hoja (tamaño y márgenes).
    pub fn pon_hoja(&mut self, h: Hoja) {
        self.recuerda(Accion::Otra);
        self.d.hoja = h;
        self.hecho();
    }

    // ------------------------------------------------------------------ resumen
    /// La página donde está el cursor.
    pub fn pagina_cursor(&self) -> usize { self.q.cursor(self.parte, self.cur.p, self.cur.i, self.pagina_borde).map_or(0, |c| c.0) }
    /// Texto para la barra de abajo: página, palabras y la sección.
    pub fn resumen(&self) -> String {
        format!("{} {}/{}   {} {}", "Página", self.pagina_cursor() + 1, self.q.paginas, self.d.palabras(), "palabras")
    }
}
