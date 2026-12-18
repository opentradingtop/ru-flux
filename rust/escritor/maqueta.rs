//! Las páginas: cada párrafo se parte en líneas del ancho que le toca, con las medidas de verdad de cada letra, y las líneas
//! se reparten en hojas. También la cabecera y el pie de cada página (con su número), las tablas y el índice.
use crate::doc::*;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use ru_oficina::letras::Letras;
use ru_oficina::mates::Mates;

#[derive(Clone, Debug, PartialEq)]
pub struct Linea {
    pub parte: Parte,
    pub pagina: usize,
    pub p: usize,
    pub ini: usize,
    pub fin: usize,
    /// Esquina de arriba a la izquierda, en puntos desde la esquina de la hoja.
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    /// La línea base, desde arriba.
    pub base: f32,
    /// Dónde empieza cada letra, desde `x` (una más: dónde acaba la última).
    pub xs: Vec<f32>,
    /// La viñeta o el número de la lista: texto, dónde va y con qué formato.
    pub marca: Option<(String, f32, u16)>,
    /// Si es una línea del índice: el título al que lleva.
    pub indice: Option<usize>,
    /// El número que va en el sitio de los objetos de número de página.
    pub numero: usize,
}

/// Una raya: bordes de las tablas y la línea de puntos del índice.
#[derive(Clone, Debug, PartialEq)]
pub struct Raya {
    pub pagina: usize,
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub grosor: f32,
    pub color: u32,
}

/// Un título, para el índice y los marcadores del PDF.
#[derive(Clone, Debug, PartialEq)]
pub struct Titulo {
    pub nivel: u8,
    pub texto: String,
    pub pagina: usize,
    pub y: f32,
    pub p: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Maqueta {
    pub lineas: Vec<Linea>,
    pub rayas: Vec<Raya>,
    pub paginas: usize,
    pub titulos: Vec<Titulo>,
}

const SANGRIA_LISTA: f32 = 18.0;
const TAB: f32 = 36.0;
const RELLENO: f32 = 4.0;
const VINETAS: [&str; 3] = ["\u{2022}", "\u{25e6}", "\u{25aa}"];

fn romano(mut n: usize) -> String {
    let t = [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
    let mut s = String::new();
    for (v, r) in t {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}
/// Cómo se escribe el número `n` de una lista en el nivel `nivel`: 1., a., i., y otra vez.
pub fn numero_lista(n: usize, nivel: u8) -> String {
    match nivel % 3 {
        0 => format!("{n}."),
        1 => {
            let mut s = String::new();
            let mut k = n;
            while k > 0 {
                k -= 1;
                s.insert(0, (b'a' + (k % 26) as u8) as char);
                k /= 26;
            }
            format!("{s}.")
        }
        _ => format!("{}.", romano(n)),
    }
}

/// Lo que mide cada cosa al escribirla.
pub struct Medida<'a> {
    pub l: &'a Letras,
    pub d: &'a Documento,
}
impl Medida<'_> {
    /// Lo que mide el número de página `n` con el formato `f`.
    fn texto(&self, t: &str, f: &Formato) -> f32 { t.chars().map(|c| self.l.ancho(f.familia, f.negrita, f.cursiva, c, tam_visto(f))).sum() }
    /// Ancho de una letra (o de un objeto). `numero`: el que toca poner en lugar del número de página.
    pub fn ancho(&self, c: Car, numero: usize, total: usize) -> f32 {
        let f = self.d.fmt(c.f);
        match self.d.obj(c.c) {
            Some(Objeto::Campo(k)) => k.ancho,
            Some(Objeto::Imagen(i)) => i.ancho,
            Some(Objeto::Pagina) => self.texto(&format!("{numero}"), &f),
            Some(Objeto::Paginas) => self.texto(&format!("{total}"), &f),
            Some(Objeto::Indice) => 0.0,
            None if c.c == LINEA => 0.0,
            None => self.l.ancho(f.familia, f.negrita, f.cursiva, c.c, tam_visto(&f)),
        }
    }
    /// Lo que sube y baja sobre la línea base, y el alto natural de su línea.
    pub fn alturas(&self, c: Car) -> (f32, f32, f32) {
        let f = self.d.fmt(c.f);
        match self.d.obj(c.c) {
            Some(Objeto::Campo(k)) => (k.alto - 3.0, 3.0, k.alto + 2.0),
            Some(Objeto::Imagen(i)) => (i.alto, 0.0, i.alto),
            _ => {
                let (s, b, l) = self.l.medidas(f.familia, f.tam);
                let sube = if f.alto > 0 { s + f.tam * 0.33 } else { s };
                (sube, b, l)
            }
        }
    }
}
/// El tamaño al que se dibuja: los índices, más pequeños.
pub fn tam_visto(f: &Formato) -> f32 { if f.alto != 0 { f.tam * 0.66 } else { f.tam } }

/// Las líneas de un párrafo, de `ancho` puntos, sin colocar todavía en la página (`y` relativa al párrafo).
fn parte_parrafo(m: &Medida, p: &Parrafo, ip: usize, ancho: f32, numero: usize, total: usize) -> Vec<Linea> {
    let mut v = Vec::new();
    let n = p.letras.len();
    let anchos: Vec<f32> = p.letras.iter().map(|c| m.ancho(*c, numero, total)).collect();
    let mut ini = 0;
    let mut y = 0.0;
    loop {
        // cuántas letras caben
        let mut x = 0.0;
        let mut fin = ini;
        let mut corte = None; // después del último espacio
        let mut forzada = false;
        while fin < n {
            let c = p.letras[fin].c;
            if c == LINEA {
                fin += 1;
                forzada = true;
                break;
            }
            let w = if c == '\t' { (TAB - (x - (x / TAB).suelo() * TAB)).max(2.0) } else { anchos[fin] };
            if x + w > ancho && fin > ini && c != ' ' {
                break;
            }
            x += w;
            fin += 1;
            if c == ' ' || c == '-' || c == '\t' {
                corte = Some(fin);
            }
        }
        if fin < n && !forzada && let Some(k) = corte.filter(|k| *k > ini) {
            fin = k;
        }
        // las alturas
        let (mut sube, mut baja, mut natural) = (0.0f32, 0.0f32, 0.0f32);
        for c in &p.letras[ini..fin] {
            let (s, b, l) = m.alturas(*c);
            sube = sube.max(s);
            baja = baja.max(b);
            natural = natural.max(l);
        }
        if fin == ini {
            let (s, b, l) = m.alturas(Car { c: 'x', f: p.vacio });
            (sube, baja, natural) = (s, b, l);
        }
        let k = p.interlineado.clamp(80, 300) as f32 / 100.0;
        let alto = (natural * k).max(sube + baja);
        let base = sube + (alto - sube - baja) * 0.35;
        // dónde va cada letra
        let mut xs = Vec::with_capacity(fin - ini + 1);
        let mut x = 0.0;
        for i in ini..fin {
            xs.push(x);
            let c = p.letras[i].c;
            x += if c == '\t' { (TAB - (x - (x / TAB).suelo() * TAB)).max(2.0) } else { anchos[i] };
        }
        xs.push(x);
        v.push(Linea { parte: Parte::Cuerpo, pagina: 0, p: ip, ini, fin, x: 0.0, y, ancho, alto, base, xs, marca: None, indice: None, numero });
        y += alto;
        // alineación: los espacios del final no cuentan
        let ultima = fin >= n;
        let l = v.last_mut().unwrap();
        let mut usado = *l.xs.last().unwrap();
        let mut k = fin;
        while k > ini && matches!(p.letras[k - 1].c, ' ' | LINEA) {
            k -= 1;
            usado = l.xs[k - ini];
        }
        let sobra = (ancho - usado).max(0.0);
        match p.alin {
            Alin::Centro => l.xs.iter_mut().for_each(|x| *x += sobra / 2.0),
            Alin::Dcha => l.xs.iter_mut().for_each(|x| *x += sobra),
            Alin::Just if !ultima && !forzada => {
                let espacios = (ini..k).filter(|i| p.letras[*i].c == ' ').count();
                if espacios > 0 {
                    let extra = sobra / espacios as f32;
                    let mut añade = 0.0;
                    for i in ini..fin {
                        l.xs[i - ini] += añade;
                        if i < k && p.letras[i].c == ' ' {
                            añade += extra;
                        }
                    }
                    let u = fin - ini;
                    l.xs[u] += añade;
                }
            }
            _ => {}
        }
        if fin >= n {
            break;
        }
        ini = fin;
    }
    v
}

struct Hacer<'a> {
    m: Medida<'a>,
    q: Maqueta,
    pagina: usize,
    y: f32,
    arriba: f32,
    abajo: f32,
    izq: f32,
    util: f32,
    total: usize,
    titulos_antes: Vec<Titulo>,
}

impl Hacer<'_> {
    fn pagina_nueva(&mut self) {
        self.pagina += 1;
        self.y = self.arriba;
    }
    /// Pone las líneas de un párrafo a partir de `self.y`, pasando de página si no caben.
    fn coloca(&mut self, mut ls: Vec<Linea>, x: f32, parte: Parte) {
        let y0 = ls.first().map_or(0.0, |l| l.y);
        let mut desplaza = self.y - y0;
        for l in &mut ls {
            if parte == Parte::Cuerpo && l.y + desplaza + l.alto > self.abajo + 0.01 && self.y > self.arriba + 0.01 {
                self.pagina_nueva();
                desplaza = self.y - l.y;
            }
            l.y += desplaza;
            l.x += x;
            l.pagina = self.pagina;
            l.parte = parte;
            if parte == Parte::Cuerpo {
                self.y = l.y + l.alto;
            }
        }
        self.q.lineas.extend(ls);
    }
    /// El sitio a la izquierda y el ancho de un párrafo, y su viñeta o número.
    fn sangrias(&self, p: &Parrafo, cuenta: &mut [usize; 9], ancho: f32) -> (f32, f32, Option<(String, f32, u16)>) {
        let (_, _, s) = p.estilo.espacios();
        let mut izq = s + p.sangria.max(0.0);
        let mut marca = None;
        if p.lista != Lista::Nada {
            let nivel = p.nivel.min(8) as usize;
            let mx = izq + nivel as f32 * SANGRIA_LISTA;
            let t = match p.lista {
                Lista::Vinetas => VINETAS[nivel % 3].into(),
                _ => {
                    cuenta[nivel] += 1;
                    cuenta[nivel + 1..].iter_mut().for_each(|c| *c = 0);
                    numero_lista(cuenta[nivel], nivel as u8)
                }
            };
            let f = p.letras.first().map_or(p.vacio, |c| c.f);
            marca = Some((t, mx, f));
            izq = mx + SANGRIA_LISTA;
        } else {
            cuenta.iter_mut().for_each(|c| *c = 0);
        }
        (izq, (ancho - izq).max(24.0), marca)
    }
    /// Las líneas del índice: un título por línea, con puntos hasta el número de página.
    fn indice(&mut self, ip: usize, vacio: u16) {
        let t = self.titulos_antes.clone();
        let f = self.m.d.fmt(vacio);
        let (s, b, l) = self.m.l.medidas(f.familia, f.tam);
        let alto = l * 1.25;
        if t.is_empty() {
            let ls = vec![Linea { parte: Parte::Cuerpo, pagina: 0, p: ip, ini: 0, fin: 1, x: 0.0, y: 0.0, ancho: self.util, alto, base: s, xs: vec![0.0, 0.0], marca: None, indice: None, numero: 0 }];
            let izq = self.izq;
            return self.coloca(ls, izq, Parte::Cuerpo);
        }
        for (k, ti) in t.iter().enumerate() {
            let ls = vec![Linea {
                parte: Parte::Cuerpo,
                pagina: 0,
                p: ip,
                ini: 0,
                fin: if k + 1 == t.len() { 1 } else { 0 },
                x: (ti.nivel.max(1) - 1) as f32 * 14.0,
                y: 0.0,
                ancho: self.util - (ti.nivel.max(1) - 1) as f32 * 14.0,
                alto,
                base: s + (alto - s - b) * 0.35,
                xs: vec![0.0, 0.0],
                marca: None,
                indice: Some(k),
                numero: ti.pagina + 1,
            }];
            let izq = self.izq;
            self.coloca(ls, izq, Parte::Cuerpo);
        }
    }
    /// Una tabla entera: los párrafos `a..b` del cuerpo.
    fn tabla(&mut self, ps: &[Parrafo], a: usize, b: usize) {
        let filas = ps[a..b].iter().filter_map(|p| p.celda.map(|c| c.fila)).max().unwrap_or(0) as usize + 1;
        let cols = ps[a..b].iter().filter_map(|p| p.celda.map(|c| c.col)).max().unwrap_or(0) as usize + 1;
        let ancho_col = self.util / cols as f32;
        for fila in 0..filas {
            // cada celda por separado, y la fila tan alta como la más alta
            let mut celdas: Vec<Vec<Linea>> = Vec::new();
            let mut alto_fila = 0.0f32;
            for col in 0..cols {
                let mut ls = Vec::new();
                let mut y = RELLENO;
                let mut cuenta = [0usize; 9];
                let dentro: Vec<usize> = (a..b).filter(|i| ps[*i].celda.is_some_and(|c| c.fila as usize == fila && c.col as usize == col)).collect();
                for (k, &i) in dentro.iter().enumerate() {
                    let p = &ps[i];
                    let (antes, despues, _) = p.estilo.espacios();
                    if k > 0 {
                        y += antes.min(6.0);
                    }
                    let (izq, w, marca) = self.sangrias(p, &mut cuenta, ancho_col - 2.0 * RELLENO);
                    let mut lp = parte_parrafo(&self.m, p, i, w, self.pagina + 1, self.total);
                    for l in &mut lp {
                        l.y += y;
                        l.x = col as f32 * ancho_col + RELLENO + izq;
                    }
                    if let Some(l) = lp.first_mut() {
                        let corre = l.xs.first().copied().unwrap_or(0.0);
                        l.marca = marca.map(|(t, x, f)| (t, col as f32 * ancho_col + RELLENO + x + corre, f));
                    }
                    y = lp.last().map_or(y, |l| l.y + l.alto);
                    if k + 1 < dentro.len() {
                        y += despues.min(6.0);
                    }
                    ls.extend(lp);
                }
                alto_fila = alto_fila.max(y + RELLENO);
                celdas.push(ls);
            }
            if self.y + alto_fila > self.abajo && self.y > self.arriba + 0.01 {
                self.pagina_nueva();
            }
            let (y0, pag, izq) = (self.y, self.pagina, self.izq);
            for ls in celdas {
                for mut l in ls {
                    l.y += y0;
                    l.x += izq;
                    l.pagina = pag;
                    self.q.lineas.push(l);
                }
            }
            let gris = 0x7F7F7F;
            let raya = |a: [f32; 2], b: [f32; 2]| Raya { pagina: pag, a, b, grosor: 0.6, color: gris };
            self.q.rayas.push(raya([izq, y0], [izq + self.util, y0]));
            self.q.rayas.push(raya([izq, y0 + alto_fila], [izq + self.util, y0 + alto_fila]));
            for c in 0..=cols {
                let x = izq + c as f32 * ancho_col;
                self.q.rayas.push(raya([x, y0], [x, y0 + alto_fila]));
            }
            self.y = y0 + alto_fila;
        }
    }
    fn cuerpo(&mut self) {
        let d = self.m.d;
        let ps = &d.cuerpo;
        let mut cuenta = [0usize; 9];
        let mut i = 0;
        while i < ps.len() {
            let p = &ps[i];
            if p.salto && self.y > self.arriba + 0.01 {
                self.pagina_nueva();
            }
            if let Some(c) = p.celda {
                let mut b = i + 1;
                while b < ps.len() && ps[b].celda.is_some_and(|k| k.tabla == c.tabla) {
                    b += 1;
                }
                self.y += 4.0;
                self.tabla(ps, i, b);
                self.y += 8.0;
                i = b;
                cuenta = [0; 9];
                continue;
            }
            let (antes, despues, _) = p.estilo.espacios();
            if self.y > self.arriba + 0.01 {
                self.y += antes;
            }
            if p.letras.len() == 1 && matches!(d.obj(p.letras[0].c), Some(Objeto::Indice)) {
                self.indice(i, p.vacio);
                self.y += despues;
                i += 1;
                continue;
            }
            let (izq, w, marca) = self.sangrias(p, &mut cuenta, self.util);
            let mut ls = parte_parrafo(&self.m, p, i, w, self.pagina + 1, self.total);
            if let Some(l) = ls.first_mut() {
                // la viñeta, delante del texto (también si está centrado o a la derecha)
                let corre = l.xs.first().copied().unwrap_or(0.0);
                l.marca = marca.map(|(t, x, f)| (t, self.izq + x + corre, f));
            }
            let primera = self.q.lineas.len();
            let x = self.izq + izq;
            self.coloca(ls, x, Parte::Cuerpo);
            // el número de página de los objetos, ya en su página
            for l in &mut self.q.lineas[primera..] {
                l.numero = l.pagina + 1;
            }
            if p.estilo.nivel() > 0 && let Some(l) = self.q.lineas.get(primera) {
                let texto: String = p.letras.iter().map(|c| c.c).filter(|c| crate::doc::objeto_de(*c).is_none()).collect();
                if !texto.trim().is_empty() {
                    self.q.titulos.push(Titulo { nivel: p.estilo.nivel(), texto: texto.trim().into(), pagina: l.pagina, y: l.y, p: i });
                }
            }
            self.y += despues;
            i += 1;
        }
    }
    /// La cabecera y el pie de cada página.
    fn bordes(&mut self) {
        let d = self.m.d;
        let h = d.hoja;
        for pag in 0..self.q.paginas {
            for (parte, ps) in [(Parte::Cabecera, &d.cabecera), (Parte::Pie, &d.pie)] {
                if ps.iter().all(|p| p.letras.is_empty()) {
                    continue;
                }
                let mut todas = Vec::new();
                let mut y = 0.0;
                let mut cuenta = [0usize; 9];
                for (i, p) in ps.iter().enumerate() {
                    let (izq, w, _) = self.sangrias(p, &mut cuenta, self.util);
                    let mut ls = parte_parrafo(&self.m, p, i, w, pag + 1, self.q.paginas);
                    for l in &mut ls {
                        l.y += y;
                        l.x = self.izq + izq;
                        l.pagina = pag;
                        l.parte = parte;
                        l.numero = pag + 1;
                    }
                    y = ls.last().map_or(y, |l| l.y + l.alto);
                    todas.extend(ls);
                }
                // la cabecera, en medio del margen de arriba; el pie, en medio del de abajo
                let y0 = match parte {
                    Parte::Cabecera => (h.margenes[0] - y).max(8.0) * 0.5,
                    _ => h.alto - h.margenes[2] + (h.margenes[2] - y).max(8.0) * 0.5,
                };
                for l in &mut todas {
                    l.y += y0;
                }
                self.q.lineas.extend(todas);
            }
        }
    }
}

/// Hace las páginas del documento.
pub fn maqueta(l: &Letras, d: &Documento) -> Maqueta {
    let h = d.hoja;
    let hay_indice = d.cuerpo.iter().any(|p| p.letras.iter().any(|c| matches!(d.obj(c.c), Some(Objeto::Indice))));
    let mut antes: Vec<Titulo> = Vec::new();
    let mut total = 1;
    let mut q = Maqueta::default();
    // con índice, hasta tres vueltas: el índice ocupa sitio y puede mover los títulos de página
    for _ in 0..if hay_indice { 3 } else { 1 } {
        let mut x = Hacer {
            m: Medida { l, d },
            q: Maqueta::default(),
            pagina: 0,
            y: h.margenes[0],
            arriba: h.margenes[0],
            abajo: h.alto - h.margenes[2],
            izq: h.margenes[3],
            util: (h.ancho - h.margenes[1] - h.margenes[3]).max(72.0),
            total,
            titulos_antes: antes.clone(),
        };
        x.cuerpo();
        x.q.paginas = x.pagina + 1;
        total = x.q.paginas;
        x.bordes();
        q = x.q;
        let iguales = q.titulos.len() == antes.len() && q.titulos.iter().zip(&antes).all(|(a, b)| a.pagina == b.pagina && a.texto == b.texto);
        antes = q.titulos.clone();
        if iguales {
            break;
        }
    }
    q
}

impl Maqueta {
    /// La línea donde está la posición `i` del párrafo `p` de la parte `parte` (en la cabecera y el pie, la de la página
    /// `pagina`).
    pub fn linea_de(&self, parte: Parte, p: usize, i: usize, pagina: usize) -> Option<usize> {
        let mut ultima = None;
        for (k, l) in self.lineas.iter().enumerate() {
            if l.parte != parte || l.p != p || (parte != Parte::Cuerpo && l.pagina != pagina) {
                continue;
            }
            if l.indice.is_some() {
                return Some(k);
            }
            if i >= l.ini && (i < l.fin || (i == l.fin && (l.fin == l.ini || !self.sigue(k)))) {
                return Some(k);
            }
            ultima = Some(k);
        }
        ultima
    }
    /// Si la línea `k` sigue en la siguiente (el mismo párrafo).
    fn sigue(&self, k: usize) -> bool { self.lineas.get(k + 1).is_some_and(|m| m.p == self.lineas[k].p && m.parte == self.lineas[k].parte && m.indice.is_none()) }
    /// El sitio del cursor: página, x, y de arriba y alto, en puntos de la hoja.
    pub fn cursor(&self, parte: Parte, p: usize, i: usize, pagina: usize) -> Option<(usize, f32, f32, f32)> {
        let k = self.linea_de(parte, p, i, pagina)?;
        let l = &self.lineas[k];
        let x = l.xs.get(i.saturating_sub(l.ini).min(l.xs.len() - 1)).copied().unwrap_or(0.0);
        Some((l.pagina, l.x + x, l.y, l.alto))
    }
    /// Qué posición hay en `x`,`y` de la página `pagina` (en la parte que se indique): párrafo y letra.
    pub fn posicion(&self, parte: Parte, pagina: usize, x: f32, y: f32) -> Option<(usize, usize)> {
        let mut mejor: Option<(f32, usize)> = None;
        for (k, l) in self.lineas.iter().enumerate() {
            if l.parte != parte || l.pagina != pagina {
                continue;
            }
            let dy = if y < l.y { l.y - y } else if y > l.y + l.alto { y - l.y - l.alto } else { 0.0 };
            // en las tablas, la columna también cuenta
            let dx = if x < l.x - RELLENO { l.x - RELLENO - x } else if x > l.x + l.ancho + RELLENO { x - l.x - l.ancho - RELLENO } else { 0.0 };
            let dist = dy * 4.0 + dx;
            if mejor.is_none_or(|(m, _)| dist < m) {
                mejor = Some((dist, k));
            }
        }
        let (_, k) = mejor?;
        let l = &self.lineas[k];
        if l.indice.is_some() {
            return Some((l.p, 0));
        }
        let rx = x - l.x;
        let mut i = l.fin;
        // al final de una línea que sigue en la siguiente, antes de lo que la corta
        if self.sigue(k) && l.fin > l.ini {
            i = l.fin - 1;
        }
        for j in 0..l.fin - l.ini {
            if rx < (l.xs[j] + l.xs[j + 1]) / 2.0 {
                i = l.ini + j;
                break;
            }
        }
        Some((l.p, i))
    }
}
