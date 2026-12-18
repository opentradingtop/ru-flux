//! Un PDF abierto: dónde está cada objeto (tablas de referencias clásicas o en flujo, y flujos de objetos), el tráiler y las
//! páginas. Si las tablas están rotas, se rehacen buscando `n g obj` por todo el archivo, como hacen los lectores de verdad.
//!
//! Los cambios (objetos nuevos o reescritos) se guardan aparte y se leen antes que el archivo; `escribir::guarda` los añade
//! al final del original.
use crate::inflar::datos_flujo;
use crate::objeto::{busca, busca_atras, cuadra, es_blanco, Dic, Lector, Obj};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

/// Más que esto descomprimido de un solo flujo es un archivo hecho para llenar la memoria.
pub const LIMITE_FLUJO: usize = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lugar {
    Libre,
    /// Posición en el archivo y generación.
    Archivo(usize, u16),
    /// Número del flujo de objetos y posición dentro de él.
    Flujo(u32, u32),
}

pub struct Documento {
    pub datos: Vec<u8>,
    lugares: BTreeMap<u32, Lugar>,
    pub trailer: Dic,
    /// Dónde empieza la última tabla de referencias, y si es un flujo (PDF 1.5 o posterior).
    pub ultima_tabla: usize,
    pub tabla_en_flujo: bool,
    /// Las tablas estaban rotas y se rehicieron recorriendo el archivo.
    pub rehecho: bool,
    leidos: BTreeMap<u32, Obj>,
    flujos: BTreeMap<u32, (Vec<u8>, Vec<(u32, usize)>)>,
    /// Lo cambiado o añadido en esta sesión.
    pub cambios: BTreeMap<u32, Obj>,
    pub siguiente: u32,
    paginas: Vec<u32>,
    /// Letras añadidas en esta sesión (nombre → objeto), para no repetirlas.
    pub letras: BTreeMap<Vec<u8>, u32>,
}

impl Documento {
    pub fn abre(datos: Vec<u8>) -> Option<Documento> {
        if !datos.windows(5).take(1024).any(|w| w == b"%PDF-") && !datos.starts_with(b"%PDF") {
            return None;
        }
        let mut d = Documento {
            datos,
            lugares: BTreeMap::new(),
            trailer: Dic::nuevo(),
            ultima_tabla: 0,
            tabla_en_flujo: false,
            rehecho: false,
            leidos: BTreeMap::new(),
            flujos: BTreeMap::new(),
            cambios: BTreeMap::new(),
            siguiente: 1,
            paginas: Vec::new(),
            letras: BTreeMap::new(),
        };
        if !d.lee_tablas() || !d.raiz_bien() {
            d.rehace();
            if !d.raiz_bien() {
                return None;
            }
        }
        let mayor = d.lugares.keys().next_back().copied().unwrap_or(0);
        let size = d.trailer.entero(b"Size").unwrap_or(0).clamp(0, u32::MAX as i64 - 1) as u32;
        d.siguiente = size.max(mayor + 1);
        d.paginas = d.recorre_paginas();
        Some(d)
    }

    /// ¿Está el catálogo donde dicen las tablas? Si no, las tablas mienten (pasa con PDF mal hechos o retocados a mano).
    fn raiz_bien(&mut self) -> bool {
        let Some(r) = self.trailer.get(b"Root").and_then(Obj::como_ref) else { return false };
        let Obj::Dic(c) = self.obj(r) else { return false };
        let Some(p) = c.get(b"Pages").and_then(Obj::como_ref) else { return false };
        if !matches!(self.obj(p), Obj::Dic(_)) {
            return false;
        }
        // cada posición de la tabla tiene que tener su "n g obj": si alguna miente, mejor rehacerla entera
        self.lugares.iter().all(|(&n, l)| match *l {
            Lugar::Archivo(pos, _) => {
                let mut lec = Lector::nuevo(&self.datos, pos);
                lec.entero() == Some(n as i64) && lec.entero().is_some() && lec.palabra() == b"obj"
            }
            _ => true,
        })
    }

    fn lee_tablas(&mut self) -> bool {
        let cola = self.datos.len().saturating_sub(4096);
        let Some(p) = busca_atras(&self.datos[cola..], b"startxref").map(|p| p + cola) else { return false };
        let mut l = Lector::nuevo(&self.datos, p + 9);
        let Some(mut desde) = l.entero().filter(|&x| x >= 0).map(|x| x as usize) else { return false };
        let mut vistas: Vec<usize> = Vec::new();
        let mut primera = true;
        loop {
            if vistas.contains(&desde) || desde >= self.datos.len() || vistas.len() > 256 {
                break;
            }
            vistas.push(desde);
            let mut l = Lector::nuevo(&self.datos, desde);
            l.blancos();
            let clasica = l.mira_palabra() == b"xref";
            let leida = if clasica { self.tabla_clasica(desde) } else { self.tabla_flujo(desde) };
            let Some(t) = leida else {
                if primera {
                    return false;
                }
                break;
            };
            if primera {
                self.trailer = t.clone();
                self.ultima_tabla = desde;
                self.tabla_en_flujo = !clasica;
                primera = false;
            }
            if let Some(x) = t.entero(b"XRefStm").filter(|&x| x > 0) {
                self.tabla_flujo(x as usize);
            }
            match t.entero(b"Prev") {
                Some(x) if x > 0 => desde = x as usize,
                _ => break,
            }
        }
        !primera
    }

    fn apunta(&mut self, n: u32, lugar: Lugar) {
        // manda la tabla más nueva, que se lee primero
        self.lugares.entry(n).or_insert(lugar);
    }

    fn tabla_clasica(&mut self, desde: usize) -> Option<Dic> {
        let datos = core::mem::take(&mut self.datos);
        let mut l = Lector::nuevo(&datos, desde);
        l.palabra();
        let mut nuevas = Vec::new();
        loop {
            l.blancos();
            if l.mira_palabra() == b"trailer" || l.p >= datos.len() {
                break;
            }
            let (Some(ini), Some(cuantos)) = (l.entero(), l.entero()) else { break };
            if ini < 0 || cuantos < 0 || cuantos > 10_000_000 {
                break;
            }
            for i in 0..cuantos {
                let (Some(pos), Some(g)) = (l.entero(), l.entero()) else { break };
                let tipo = l.palabra();
                let n = (ini + i) as u32;
                nuevas.push((n, if tipo == b"n" && pos > 0 { Lugar::Archivo(pos as usize, g as u16) } else { Lugar::Libre }));
            }
        }
        let t = if l.palabra() == b"trailer" { l.objeto().and_then(|o| o.como_dic().cloned()) } else { None };
        self.datos = datos;
        for (n, lugar) in nuevas {
            self.apunta(n, lugar);
        }
        t
    }

    fn tabla_flujo(&mut self, desde: usize) -> Option<Dic> {
        let (d, datos) = match self.lee_en(desde)? {
            Obj::Flujo(d, datos) if d.nombre(b"Type") == Some(b"XRef") => (d, datos),
            _ => return None,
        };
        let v = datos_flujo(&d, &datos, LIMITE_FLUJO)?;
        let w: Vec<usize> = d.get(b"W")?.como_lista()?.iter().map(|x| x.entero().unwrap_or(0).clamp(0, 8) as usize).collect();
        if w.len() < 3 {
            return None;
        }
        let size = d.entero(b"Size").unwrap_or(0).max(0);
        let indice: Vec<i64> = match d.get(b"Index").and_then(Obj::como_lista) {
            Some(l) => l.iter().map(|x| x.entero().unwrap_or(0)).collect(),
            None => alloc::vec![0, size],
        };
        let ancho = w[0] + w[1] + w[2];
        let mut p = 0;
        let campo = |p: usize, n: usize| v.get(p..p + n).map(|b| b.iter().fold(0u64, |a, &x| a << 8 | x as u64));
        for par in indice.chunks(2) {
            let [ini, cuantos] = *par else { break };
            for i in 0..cuantos.max(0) {
                if ancho == 0 {
                    break;
                }
                let (Some(t), Some(a), Some(b)) = (campo(p, w[0]), campo(p + w[0], w[1]), campo(p + w[0] + w[1], w[2])) else { break };
                p += ancho;
                let t = if w[0] == 0 { 1 } else { t };
                let n = (ini + i) as u32;
                self.apunta(
                    n,
                    match t {
                        1 => Lugar::Archivo(a as usize, b as u16),
                        2 => Lugar::Flujo(a as u32, b as u32),
                        _ => Lugar::Libre,
                    },
                );
            }
        }
        Some(d)
    }

    /// Lee `n g obj … endobj` en una posición.
    fn lee_en(&self, pos: usize) -> Option<Obj> {
        let mut l = Lector::nuevo(&self.datos, pos);
        l.entero()?;
        l.entero()?;
        if l.palabra() != b"obj" {
            return None;
        }
        let o = l.objeto()?;
        Some(self.arregla_largo(o, l.inicio_flujo))
    }

    /// Un flujo con /Length en otro objeto: se lee ese objeto y, si cuadra, se cogen exactamente esos bytes.
    fn arregla_largo(&self, o: Obj, ini: usize) -> Obj {
        let Obj::Flujo(d, datos) = o else { return o };
        if let Some(Obj::Ref(n, _)) = d.get(b"Length") {
            if let Some(Lugar::Archivo(p, _)) = self.lugares.get(n) {
                let mut l = Lector::nuevo(&self.datos, *p);
                if let (Some(_), Some(_), b"obj", Some(Obj::Entero(largo))) = (l.entero(), l.entero(), l.palabra(), l.objeto()) {
                    if largo >= 0 && cuadra(&self.datos, ini, largo as usize) {
                        return Obj::Flujo(d, self.datos[ini..ini + largo as usize].to_vec());
                    }
                }
            }
        }
        Obj::Flujo(d, datos)
    }

    /// Rehace las tablas buscando `n g obj` por todo el archivo; lo que aparece más tarde manda (actualizaciones).
    fn rehace(&mut self) {
        self.rehecho = true;
        self.lugares.clear();
        self.leidos.clear();
        self.flujos.clear();
        let b = &self.datos;
        let mut encontrados = Vec::new();
        let mut i = 0;
        while let Some(p) = busca(b, b"obj", i) {
            i = p + 3;
            if b.get(p + 3).is_some_and(|&c| !es_blanco(c) && c != b'<' && c != b'[' && c != b'(' && c != b'/' && c != b'%') {
                continue;
            }
            // hacia atrás: blancos, generación, blancos, número
            let mut q = p;
            let atras = |q: &mut usize, cifras: bool| -> usize {
                let ini = *q;
                while *q > 0 && if cifras { b[*q - 1].is_ascii_digit() } else { es_blanco(b[*q - 1]) } {
                    *q -= 1;
                }
                ini - *q
            };
            if atras(&mut q, false) == 0 {
                continue;
            }
            let fg = q;
            if atras(&mut q, true) == 0 {
                continue;
            }
            let ig = q;
            if atras(&mut q, false) == 0 {
                continue;
            }
            let fnum = q;
            if atras(&mut q, true) == 0 {
                continue;
            }
            if q > 0 && !es_blanco(b[q - 1]) && b[q - 1] != b'>' && b[q - 1] != b']' && b[q - 1] != b')' {
                continue;
            }
            let num = core::str::from_utf8(&b[q..fnum]).ok().and_then(|s| s.parse::<u32>().ok());
            let generacion = core::str::from_utf8(&b[ig..fg]).ok().and_then(|s| s.parse::<u16>().ok());
            if let (Some(n), Some(g)) = (num, generacion) {
                encontrados.push((n, Lugar::Archivo(q, g)));
            }
        }
        for (n, l) in encontrados {
            self.lugares.insert(n, l);
        }
        // los objetos de los flujos de objetos, si no estaban sueltos
        let nums: Vec<u32> = self.lugares.keys().copied().collect();
        for n in nums {
            if let Obj::Flujo(d, _) = self.obj(n) {
                if d.nombre(b"Type") == Some(b"ObjStm") && self.carga_flujo(n) {
                    let dentro: Vec<u32> = self.flujos.get(&n).map(|f| f.1.iter().map(|x| x.0).collect()).unwrap_or_default();
                    for (i, m) in dentro.into_iter().enumerate() {
                        self.lugares.entry(m).or_insert(Lugar::Flujo(n, i as u32));
                    }
                }
            }
        }
        // el tráiler: el último que tenga /Root; si no hay, el catálogo
        let mut t = Dic::nuevo();
        let mut i = 0;
        while let Some(p) = busca(&self.datos, b"trailer", i) {
            i = p + 7;
            if let Some(Obj::Dic(d)) = Lector::nuevo(&self.datos, p + 7).objeto() {
                if d.get(b"Root").is_some() {
                    t = d;
                }
            }
        }
        if !matches!(t.get(b"Root"), Some(Obj::Ref(..))) {
            let nums: Vec<u32> = self.lugares.keys().copied().collect();
            for n in nums {
                if let Obj::Dic(d) = self.obj(n) {
                    if d.nombre(b"Type") == Some(b"Catalog") {
                        t.pon(b"Root", Obj::Ref(n, 0));
                    }
                }
            }
        }
        let mayor = self.lugares.keys().next_back().copied().unwrap_or(0);
        t.pon(b"Size", Obj::Entero(mayor as i64 + 1));
        for k in [&b"Prev"[..], b"XRefStm", b"Type", b"W", b"Index", b"Filter", b"DecodeParms", b"Length"] {
            t.quita(k);
        }
        self.trailer = t;
        self.ultima_tabla = 0;
        self.tabla_en_flujo = false;
    }

    fn carga_flujo(&mut self, n: u32) -> bool {
        if self.flujos.contains_key(&n) {
            return true;
        }
        let Some(Lugar::Archivo(p, _)) = self.lugares.get(&n).copied() else { return false };
        let Some(Obj::Flujo(d, datos)) = self.lee_en(p) else { return false };
        let Some(v) = datos_flujo(&d, &datos, LIMITE_FLUJO) else { return false };
        let cuantos = d.entero(b"N").unwrap_or(0).clamp(0, 1 << 20) as usize;
        let primero = d.entero(b"First").unwrap_or(0).max(0) as usize;
        let mut l = Lector::nuevo(&v, 0);
        let mut cab = Vec::with_capacity(cuantos);
        for _ in 0..cuantos {
            let (Some(m), Some(o)) = (l.entero(), l.entero()) else { break };
            cab.push((m.max(0) as u32, primero + o.max(0) as usize));
        }
        self.flujos.insert(n, (v, cab));
        true
    }

    fn carga(&mut self, n: u32) -> Obj {
        match self.lugares.get(&n).copied() {
            Some(Lugar::Archivo(p, _)) => self.lee_en(p).unwrap_or(Obj::Nulo),
            Some(Lugar::Flujo(s, i)) => {
                if s == n || !self.carga_flujo(s) {
                    return Obj::Nulo;
                }
                let (v, cab) = &self.flujos[&s];
                let pos = match cab.get(i as usize) {
                    Some(&(m, p)) if m == n => Some(p),
                    _ => cab.iter().find(|x| x.0 == n).map(|x| x.1),
                };
                pos.and_then(|p| Lector::nuevo(v, p).objeto()).unwrap_or(Obj::Nulo)
            }
            _ => Obj::Nulo,
        }
    }

    /// El objeto número `n` (nulo si no existe), con los cambios de esta sesión.
    pub fn obj(&mut self, n: u32) -> Obj {
        if let Some(o) = self.cambios.get(&n) {
            return o.clone();
        }
        if let Some(o) = self.leidos.get(&n) {
            return o.clone();
        }
        let o = self.carga(n);
        self.leidos.insert(n, o.clone());
        o
    }
    /// Si es una referencia, el objeto al que apunta.
    pub fn resuelve(&mut self, o: &Obj) -> Obj {
        match *o {
            Obj::Ref(n, _) => self.obj(n),
            _ => o.clone(),
        }
    }
    /// El diccionario de `o`, siguiendo la referencia si la hay.
    pub fn dic(&mut self, o: Option<&Obj>) -> Option<Dic> {
        let o = self.resuelve(o?);
        o.como_dic().cloned()
    }
    pub fn lista(&mut self, o: Option<&Obj>) -> Vec<Obj> {
        match o.map(|o| self.resuelve(o)) {
            Some(Obj::Lista(l)) => l,
            _ => Vec::new(),
        }
    }
    pub fn generacion(&self, n: u32) -> u16 {
        match self.lugares.get(&n) {
            Some(Lugar::Archivo(_, g)) if !self.cambios.contains_key(&n) || *g > 0 => *g,
            _ => 0,
        }
    }
    /// Todo lo que dicen las tablas del original.
    pub fn lugares_todos(&self) -> Vec<(u32, Lugar)> {
        self.lugares.iter().map(|(n, l)| (*n, *l)).collect()
    }
    pub fn existe(&self, n: u32) -> bool {
        self.cambios.contains_key(&n) || matches!(self.lugares.get(&n), Some(Lugar::Archivo(..) | Lugar::Flujo(..)))
    }

    /// Cambia un objeto (se guardará al final del archivo).
    pub fn pon(&mut self, n: u32, o: Obj) {
        self.cambios.insert(n, o);
    }
    /// Añade un objeto nuevo y devuelve la referencia.
    pub fn nuevo(&mut self, o: Obj) -> Obj {
        let n = self.siguiente;
        self.siguiente += 1;
        self.cambios.insert(n, o);
        Obj::Ref(n, 0)
    }

    pub fn cifrado(&self) -> bool {
        self.trailer.get(b"Encrypt").is_some_and(|o| !matches!(o, Obj::Nulo))
    }
    pub fn catalogo(&mut self) -> Dic {
        let r = self.trailer.get(b"Root").cloned();
        self.dic(r.as_ref()).unwrap_or_default()
    }
    pub fn num_catalogo(&self) -> Option<u32> {
        self.trailer.get(b"Root").and_then(Obj::como_ref)
    }

    fn recorre_paginas(&mut self) -> Vec<u32> {
        let mut v = Vec::new();
        let raiz = self.catalogo().get(b"Pages").and_then(Obj::como_ref);
        let mut pila: Vec<(u32, u32)> = raiz.map(|r| alloc::vec![(r, 0)]).unwrap_or_default();
        let mut vistos = alloc::collections::BTreeSet::new();
        while let Some((n, prof)) = pila.pop() {
            if !vistos.insert(n) || prof > 64 || v.len() > 100_000 {
                continue;
            }
            let Obj::Dic(d) = self.obj(n) else { continue };
            match d.get(b"Kids").and_then(Obj::como_lista) {
                Some(hijos) if d.nombre(b"Type") != Some(b"Page") => {
                    for h in hijos.iter().rev() {
                        if let Some(r) = h.como_ref() {
                            pila.push((r, prof + 1));
                        }
                    }
                }
                _ => v.push(n),
            }
        }
        v
    }
    pub fn paginas(&self) -> &[u32] {
        &self.paginas
    }

    /// Un atributo de página que se hereda de los padres (/MediaBox, /CropBox, /Rotate, /Resources).
    pub fn heredado(&mut self, pagina: u32, k: &[u8]) -> Option<Obj> {
        let mut n = pagina;
        for _ in 0..64 {
            let Obj::Dic(d) = self.obj(n) else { return None };
            if let Some(v) = d.get(k) {
                return Some(self.resuelve(v));
            }
            n = d.get(b"Parent").and_then(Obj::como_ref)?;
        }
        None
    }

    /// Caja visible de la página (CropBox dentro de MediaBox) y giro en grados (0, 90, 180 o 270).
    pub fn caja(&mut self, i: usize) -> ([f64; 4], i64) {
        let Some(&p) = self.paginas.get(i) else { return ([0.0, 0.0, 612.0, 792.0], 0) };
        let caja = |o: Option<Obj>| -> Option<[f64; 4]> {
            let l = o?;
            let l = l.como_lista()?;
            let v: Vec<f64> = l.iter().filter_map(Obj::num).collect();
            if v.len() < 4 {
                return None;
            }
            Some([v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])])
        };
        let media = caja(self.heredado(p, b"MediaBox")).filter(|m| m[2] - m[0] > 1.0 && m[3] - m[1] > 1.0).unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let mut c = caja(self.heredado(p, b"CropBox")).unwrap_or(media);
        c = [c[0].max(media[0]), c[1].max(media[1]), c[2].min(media[2]), c[3].min(media[3])];
        if c[2] - c[0] < 1.0 || c[3] - c[1] < 1.0 {
            c = media;
        }
        let giro = self.heredado(p, b"Rotate").and_then(|o| o.entero()).unwrap_or(0).rem_euclid(360) / 90 * 90;
        (c, giro)
    }

    /// De un punto de la página tal como se ve (fracciones de 0 a 1 desde arriba a la izquierda) a coordenadas del PDF.
    pub fn a_pdf(&mut self, i: usize, u: f64, v: f64) -> (f64, f64) {
        let (c, giro) = self.caja(i);
        let (w, h) = (c[2] - c[0], c[3] - c[1]);
        match giro {
            90 => (c[0] + v * w, c[1] + u * h),
            180 => (c[2] - u * w, c[1] + v * h),
            270 => (c[2] - v * w, c[3] - u * h),
            _ => (c[0] + u * w, c[3] - v * h),
        }
    }
    /// Al revés: de coordenadas del PDF a fracciones de la página tal como se ve.
    pub fn de_pdf(&mut self, i: usize, x: f64, y: f64) -> (f64, f64) {
        let (c, giro) = self.caja(i);
        let (w, h) = (c[2] - c[0], c[3] - c[1]);
        let (fx, fy) = ((x - c[0]) / w, (y - c[1]) / h);
        match giro {
            90 => (fy, fx),
            180 => (1.0 - fx, fy),
            270 => (1.0 - fy, 1.0 - fx),
            _ => (fx, 1.0 - fy),
        }
    }
    /// Tamaño de la página tal como se ve, en puntos.
    pub fn tamano_visto(&mut self, i: usize) -> (f64, f64) {
        let (c, giro) = self.caja(i);
        let (w, h) = (c[2] - c[0], c[3] - c[1]);
        if giro % 180 == 90 { (h, w) } else { (w, h) }
    }
}
