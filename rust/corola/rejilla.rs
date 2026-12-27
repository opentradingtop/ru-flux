//! Colocar en filas y columnas: flex, grid y tablas.
use crate::base::*;
use crate::caja::*;
use crate::dom::*;
use crate::props::*;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Algo que se coloca en un flex o un grid: un elemento, o texto suelto.
#[derive(Clone, Default)]
struct Cosa {
    n: Id,
    texto: Vec<Id>,
    e: Rc<Estilo>,
    mar: [f32; 4],
    auto: [bool; 4],
    orden: i32,
    base: f32,
    hip: f32,
    min: f32,
    max: f32,
    main: f32,
    cruz: f32,
    lb: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    // sitio en la rejilla
    c: usize,
    f: usize,
    nc: usize,
    nf: usize,
}
fn reparte(a: Alinea, libre: f32, n: usize, reves: bool) -> (f32, f32) {
    let n = n as f32;
    let a = match a {
        Alinea::Izq => Alinea::Ini,
        Alinea::Der => Alinea::Fin,
        a => a,
    };
    match a {
        Alinea::Centro => (libre / 2.0, 0.0),
        Alinea::Fin => (if reves { 0.0 } else { libre }, 0.0),
        Alinea::FFin | Alinea::SFin => (libre, 0.0),
        Alinea::Ini if reves => (libre, 0.0),
        Alinea::Entre if n > 1.0 && libre > 0.0 => (0.0, libre / (n - 1.0)),
        Alinea::Alrededor if libre > 0.0 => (libre / n / 2.0, libre / n),
        Alinea::Igual if libre > 0.0 => (libre / (n + 1.0), libre / (n + 1.0)),
        Alinea::Alrededor | Alinea::Igual => (libre / 2.0, 0.0),
        _ => (0.0, 0.0),
    }
}
impl Maq<'_> {
    fn cosas(&mut self, i: Id, e: &Rc<Estilo>, pw: Option<f32>, fin: bool) -> Vec<Cosa> {
        let mut r: Vec<Cosa> = Vec::new();
        for h in self.hijos(i) {
            if self.d[h].tipo == Tipo::Texto {
                if self.blanco(h) && r.last().is_none_or(|c| c.n != 0) {
                    continue;
                }
                if let Some(c) = r.last_mut() && c.n == 0 {
                    c.texto.push(h);
                } else {
                    r.push(Cosa { texto: vec![h], e: Rc::new(Estilo { alinea_t: e.alinea_t, ..e.hijo() }), ..Cosa::default() });
                }
                continue;
            }
            let eh = self.est(h);
            if eh.fuera() {
                if fin {
                    let m = &self.d[i].caja;
                    let (x, y) = (m.bor[3] + m.rel[3], m.bor[0] + m.rel[0]);
                    let c = &mut self.d[h].caja;
                    c.est = (x, y);
                    c.cont_est = i;
                    self.abs.push(h);
                }
                continue;
            }
            let mar = self.margenes(&eh, pw);
            let auto = [eh.mar_arriba.es_auto(), eh.mar_derecha.es_auto(), eh.mar_abajo.es_auto(), eh.mar_izquierda.es_auto()];
            r.push(Cosa { n: h, orden: eh.orden, e: eh, mar, auto, ..Cosa::default() });
        }
        r.sort_by_key(|c| c.orden);
        r
    }
    /// Mide o coloca una cosa. (ancho, alto, línea base)
    fn cosa(&mut self, i: Id, c: &Cosa, n: Ent, o: (f32, f32), dentro: &mut (String, Vec<Linea>)) -> (f32, f32, f32) {
        if c.n != 0 {
            let s = self.pon(c.n, n);
            return (s.w, s.h, s.base);
        }
        let esp = n.w.map_or(n.dw, Esp::Px);
        let (mut t, mut l) = (String::new(), Vec::new());
        let de = if n.fin { &mut dentro.0 } else { &mut t };
        let li = if n.fin { &mut dentro.1 } else { &mut l };
        let e = c.e.clone();
        let mio = self.orig;
        let r = self.renglones(i, &e, &c.texto, esp, o, 0.0, mio, n.fin, de, li, usize::MAX);
        (n.w.unwrap_or(r.0.techo_fino()), r.1, r.2)
    }
    pub fn flex(&mut self, i: Id, e: &Rc<Estilo>, n: Ent) -> Sal {
        let m = self.medidas(i, e, &n);
        let mar = self.margenes(e, n.pw);
        let fila = matches!(e.dir_flex, Direccion::Fila | Direccion::FilaR);
        let reves = matches!(e.dir_flex, Direccion::FilaR | Direccion::ColumnaR);
        let alto = n.h.or(m.h);
        let ph = alto.map(|h| (h - m.by).max(0.0));
        let varios = e.envuelve != Envuelve::No;
        let ancho = match n.w.or(m.w) {
            Some(w) => w,
            None => {
                let mide = |s: &mut Self, q: Esp| {
                    let v = s.cosas(i, e, None, false);
                    let hueco = e.hueco_x.o0(None);
                    let (mut suma, mut mayor) = (0.0f32, 0.0f32);
                    let k = v.len();
                    for c in &v {
                        let w = s.aporta(i, c, q, ph, fila);
                        suma += w;
                        mayor = mayor.max(w);
                    }
                    suma += hueco * k.saturating_sub(1) as f32;
                    m.bx + if fila && !(q == Esp::Min && varios) { suma } else { mayor }
                };
                let w = match (&e.ancho, n.dw) {
                    (L::MinC, _) => mide(self, Esp::Min),
                    (L::MaxC, _) | (_, Esp::Max) => mide(self, Esp::Max),
                    (_, Esp::Min) => mide(self, Esp::Min),
                    (_, Esp::Px(a)) => {
                        let mx = mide(self, Esp::Max);
                        if mx <= a { mx } else { mide(self, Esp::Min).max(a) }
                    }
                };
                w.techo_fino().min(m.max_w).max(m.min_w)
            }
        };
        let cw = (ancho - m.bx).max(0.0);
        if n.fin {
            let c = &mut self.d[i].caja;
            (c.bor, c.rel, c.w) = (m.bor, m.rel, ancho);
            c.lineas.clear();
        }
        let (ox, oy) = (m.bor[3] + m.rel[3], m.bor[0] + m.rel[0]);
        let mut v = self.cosas(i, e, Some(cw), n.fin);
        let mut dentro = (String::new(), Vec::new());
        let hueco = if fila { e.hueco_x.o0(Some(cw)) } else { e.hueco_y.o0(ph) };
        let hueco_c = if fila { e.hueco_y.o0(ph) } else { e.hueco_x.o0(Some(cw)) };
        let med = Ent { w: None, h: None, dw: Esp::Px(cw), pw: Some(cw), ph, fin: false, raiz: true };
        let ali = |c: &Cosa| {
            let a = if c.e.alinea_yo == Alinea::Auto || c.n == 0 { e.alinea_hijos } else { c.e.alinea_yo };
            if a == Alinea::Normal { Alinea::Estira } else { a }
        };
        // 1. lo que mide cada cosa antes de repartir
        for c in v.iter_mut() {
            let (m0, m1) = if fila { (c.mar[3], c.mar[1]) } else { (c.mar[0], c.mar[2]) };
            let sep = c.mar[1] + c.mar[3];
            let mc = if c.n != 0 { self.medidas(c.n, &c.e, &med) } else { self.medidas(0, &c.e, &med) };
            let (bmain, tope) = if fila { (mc.bx, Some(cw)) } else { (mc.by, ph) };
            let estira = !fila && ali(c) == Alinea::Estira && c.e.ancho.es_auto() && !c.auto[1] && !c.auto[3];
            let wc = if estira { Some((cw - sep).min(mc.max_w).max(mc.min_w)) } else { None };
            // en columna, el alto depende del ancho
            let medc = Ent { w: wc, dw: Esp::Px((cw - sep).max(0.0)), ..med };
            let base = match &c.e.base_flex {
                L::Auto => if fila { mc.w } else { mc.h },
                b => b.da(tope).map(|v| if c.e.con_borde { v.max(bmain) } else { v + bmain }),
            };
            let contenido = |s: &mut Self, c: &Cosa| if fila { s.cosa(i, c, Ent { dw: Esp::Max, ..med }, (0.0, 0.0), &mut (String::new(), Vec::new())).0 } else { s.cosa(i, c, medc, (0.0, 0.0), &mut (String::new(), Vec::new())).1 };
            c.base = match base {
                Some(b) => b,
                None => contenido(self, c),
            };
            let (mn, mx) = if fila { (mc.min_w, mc.max_w) } else { (mc.min_h, mc.max_h) };
            let auto_min = if fila { c.e.min_ancho.es_auto() } else { c.e.min_alto.es_auto() };
            c.max = mx;
            c.min = mn;
            let mueve = if fila { c.e.desborda_x != Desborda::Visible && c.e.desborda_x != Desborda::Corta } else { c.e.desborda_y != Desborda::Visible && c.e.desborda_y != Desborda::Corta };
            if auto_min && !mueve {
                // no se encoge por debajo de su contenido
                let min_c = if fila { self.cosa(i, c, Ent { dw: Esp::Min, ..med }, (0.0, 0.0), &mut (String::new(), Vec::new())).0 } else if c.e.base_flex.es_auto() && mc.h.is_none() { c.base } else { contenido(self, c) };
                let pide = if fila { mc.w } else { mc.h };
                c.min = mn.max(min_c.min(pide.unwrap_or(f32::MAX)).min(mx));
            }
            c.hip = c.base.min(c.max).max(c.min);
            c.lb = m0 + m1;
        }
        // 2. en cuántas filas van
        let main_def = if fila { Some(cw) } else { ph };
        let mut lineas: Vec<(usize, usize)> = Vec::new();
        let mut ini = 0;
        let mut x = 0.0;
        for k in 0..v.len() {
            let w = v[k].hip + v[k].lb;
            if varios && k > ini && let Some(t) = main_def && x + hueco + w > t + 0.02 {
                lineas.push((ini, k));
                ini = k;
                x = 0.0;
            }
            x += w + if k > ini { hueco } else { 0.0 };
        }
        if ini < v.len() {
            lineas.push((ini, v.len()));
        }
        // el alto de una columna sin alto propio es la suma de lo de dentro
        let main = match main_def {
            Some(t) => t,
            None => {
                let s = lineas.iter().map(|(a, b)| v[*a..*b].iter().map(|c| c.hip + c.lb).sum::<f32>() + hueco * (b - a - 1) as f32).fold(0.0, f32::max);
                ((s + m.by).min(m.max_h).max(m.min_h) - m.by).max(0.0)
            }
        };
        // 3. repartir lo que sobra o quitar lo que falta
        for (a, b) in &lineas {
            let l = &mut v[*a..*b];
            let fijo: f32 = l.iter().map(|c| c.lb).sum::<f32>() + hueco * (l.len() - 1) as f32;
            let crece = l.iter().map(|c| c.hip).sum::<f32>() + fijo < main;
            let mut quieto: Vec<bool> = l.iter().map(|c| {
                let f = if crece { c.e.crece } else { c.e.encoge };
                f == 0.0 || c.n == 0 && crece || if crece { c.base > c.hip } else { c.base < c.hip }
            }).collect();
            for c in l.iter_mut() {
                c.main = c.hip;
            }
            let inicial = main - fijo - l.iter().zip(&quieto).map(|(c, q)| if *q { c.main } else { c.base }).sum::<f32>();
            loop {
                if quieto.iter().all(|q| *q) {
                    break;
                }
                let mut libre = main - fijo - l.iter().zip(&quieto).map(|(c, q)| if *q { c.main } else { c.base }).sum::<f32>();
                let sf: f32 = l.iter().zip(&quieto).filter(|(_, q)| !**q).map(|(c, _)| if crece { c.e.crece } else { c.e.encoge }).sum();
                if sf < 1.0 && (inicial * sf).abs() < libre.abs() {
                    libre = inicial * sf;
                }
                let peso: f32 = l.iter().zip(&quieto).filter(|(_, q)| !**q).map(|(c, _)| if crece { c.e.crece } else { c.e.encoge * c.base }).sum();
                let mut viola = 0.0;
                let mut lim: Vec<f32> = vec![0.0; l.len()];
                for (k, c) in l.iter_mut().enumerate() {
                    if quieto[k] {
                        continue;
                    }
                    let w = if crece { c.e.crece } else { c.e.encoge * c.base };
                    let t = c.base + if peso > 0.0 { libre * w / peso } else { 0.0 };
                    let r = t.min(c.max).max(c.min).max(0.0);
                    lim[k] = r - t;
                    viola += lim[k];
                    c.main = r;
                }
                for k in 0..l.len() {
                    if !quieto[k] && (viola.abs() < 0.001 || viola > 0.0 && lim[k] > 0.0 || viola < 0.0 && lim[k] < 0.0) {
                        quieto[k] = true;
                    }
                }
            }
        }
        // 4. el otro lado
        let cruz_def = if fila { ph } else { Some(cw) };
        let mut altos: Vec<(f32, f32)> = Vec::new();
        for (a, b) in &lineas {
            let (mut may, mut sube, mut baja) = (0.0f32, 0.0f32, 0.0f32);
            for k in *a..*b {
                let c = v[k].clone();
                let sep = c.mar[1] + c.mar[3];
                let mc = if c.n != 0 { self.medidas(c.n, &c.e, &med) } else { self.medidas(0, &c.e, &med) };
                let (cr, ba) = if fila {
                    let s = self.cosa(i, &c, Ent { w: Some(c.main), ..med }, (0.0, 0.0), &mut (String::new(), Vec::new()));
                    (s.1, s.2)
                } else {
                    let estira = ali(&c) == Alinea::Estira && c.e.ancho.es_auto() && !c.auto[1] && !c.auto[3];
                    let w = if estira && !varios { (cw - sep).min(mc.max_w).max(mc.min_w) } else { self.cosa(i, &c, Ent { h: Some(c.main), dw: Esp::Px((cw - sep).max(0.0)), ..med }, (0.0, 0.0), &mut (String::new(), Vec::new())).0 };
                    (w, f32::NAN)
                };
                let mm = if fila { c.mar[0] + c.mar[2] } else { sep };
                v[k].cruz = cr;
                v[k].hip = if ba.is_nan() { cr } else { ba };
                if fila && ali(&c) == Alinea::Base {
                    sube = sube.max(v[k].hip + c.mar[0]);
                    baja = baja.max(cr - v[k].hip + c.mar[2]);
                } else {
                    may = may.max(cr + mm);
                }
            }
            altos.push((may.max(sube + baja), sube));
        }
        if lineas.len() == 1 && !varios {
            if let Some(t) = cruz_def {
                altos[0].0 = t;
            } else if fila {
                altos[0].0 = ((altos[0].0 + m.by).min(m.max_h).max(m.min_h) - m.by).max(0.0);
            }
        }
        let nl = lineas.len();
        let suma = altos.iter().map(|a| a.0).sum::<f32>() + hueco_c * nl.saturating_sub(1) as f32;
        let cruz = match cruz_def {
            Some(t) => t,
            None => ((suma + m.by).min(m.max_h).max(m.min_h) - m.by).max(0.0),
        };
        let mut libre = cruz - suma;
        let rep = if e.reparte_y == Alinea::Normal { Alinea::Estira } else { e.reparte_y };
        if varios && rep == Alinea::Estira && libre > 0.0 && nl > 0 {
            for a in altos.iter_mut() {
                a.0 += libre / nl as f32;
            }
            libre = 0.0;
        }
        let (mut yc, mas_c) = if varios { reparte(rep, libre, nl, false) } else { (0.0, 0.0) };
        // 5. sitio de cada una
        let mut base = f32::NAN;
        let alreves = e.envuelve == Envuelve::Reves;
        for (k, (a, b)) in lineas.iter().enumerate() {
            let k2 = if alreves { nl - 1 - k } else { k };
            let _ = k2;
            let la = altos[k];
            let l = &mut v[*a..*b];
            let ocupa: f32 = l.iter().map(|c| c.main + c.lb).sum::<f32>() + hueco * (l.len() - 1) as f32;
            let mut sobra = main - ocupa;
            let autos: usize = l.iter().map(|c| if fila { c.auto[1] as usize + c.auto[3] as usize } else { c.auto[0] as usize + c.auto[2] as usize }).sum();
            let rep_auto = if autos > 0 && sobra > 0.0 { sobra / autos as f32 } else { 0.0 };
            if rep_auto > 0.0 {
                sobra = 0.0;
            }
            let (mut p, entre) = reparte(e.reparte_x, sobra, l.len(), reves);
            for c in l.iter_mut() {
                let (ai, af) = if fila { (c.auto[3], c.auto[1]) } else { (c.auto[0], c.auto[2]) };
                let (mi, mf) = if fila { (c.mar[3], c.mar[1]) } else { (c.mar[0], c.mar[2]) };
                p += mi + if ai { rep_auto } else { 0.0 };
                let pos = if reves { main - p - c.main } else { p };
                p += c.main + mf + if af { rep_auto } else { 0.0 } + hueco + entre;
                let (ci, cf) = if fila { (c.mar[0], c.mar[2]) } else { (c.mar[3], c.mar[1]) };
                let (cai, caf) = if fila { (c.auto[0], c.auto[2]) } else { (c.auto[3], c.auto[1]) };
                let al = ali(c);
                let propio = if fila { c.e.alto.es_auto() } else { c.e.ancho.es_auto() };
                let mut lado = c.cruz;
                if al == Alinea::Estira && propio && !cai && !caf && (c.n == 0 || self.d[c.n].tag != IMG || true) {
                    let mc = if c.n != 0 { self.medidas(c.n, &c.e, &med) } else { self.medidas(0, &c.e, &med) };
                    let q = (la.0 - ci - cf).max(0.0);
                    if !(c.e.proporcion.is_some() && c.n != 0) {
                        lado = if fila { q.min(mc.max_h).max(mc.min_h) } else { q.min(mc.max_w).max(mc.min_w) };
                    }
                }
                let lib = la.0 - lado - ci - cf;
                let q = match (cai, caf) {
                    (true, true) => (lib / 2.0).max(0.0),
                    (true, false) => lib.max(0.0),
                    (false, true) => ci,
                    _ => ci + match al {
                        Alinea::Centro => lib / 2.0,
                        Alinea::Fin | Alinea::FFin | Alinea::SFin | Alinea::Der => lib,
                        Alinea::Base if fila => la.1 - c.hip - ci,
                        _ => 0.0,
                    },
                };
                let q = q + if alreves { cruz - yc - la.0 } else { yc };
                (c.x, c.y, c.w, c.h) = if fila { (pos, q, c.main, lado) } else { (q, pos, lado, c.main) };
                if fila && base.is_nan() && k == 0 {
                    base = c.y + if c.hip > 0.0 && c.hip != c.cruz { c.hip } else { c.h };
                }
            }
            yc += la.0 + hueco_c + mas_c;
        }
        let ch = if fila { cruz } else { main };
        let h = n.h.unwrap_or_else(|| m.h.unwrap_or(ch + m.by).min(m.max_h).max(m.min_h));
        if n.fin {
            for c in &v {
                let q = Ent { w: Some(c.w), h: Some(c.h), dw: Esp::Px(c.w), pw: Some(cw), ph: ph.or(if fila { None } else { None }), fin: true, raiz: true };
                self.cosa(i, c, q, (ox + c.x, oy + c.y), &mut dentro);
                if c.n != 0 {
                    self.sitio(c.n, i, ox + c.x, oy + c.y);
                }
            }
            self.estaticos(i, e, fila, cw, (h - m.by).max(0.0), ox, oy);
            let c = &mut self.d[i].caja;
            c.texto = dentro.0.as_str().into();
            c.lineas = dentro.1;
        }
        if !fila && let Some(c) = v.first() {
            let s = self.cosa(i, c, Ent { w: Some(c.w), h: Some(c.h), ..med }, (0.0, 0.0), &mut (String::new(), Vec::new()));
            base = c.y + if s.2.is_nan() { c.h } else { s.2 };
        }
        Sal { w: ancho, h, base: base + oy, mt: Marg::de(mar[0]), mb: Marg::de(mar[2]) }
    }
    /// Un hijo con `position: absolute` y sin lados cae donde lo pondría la alineación.
    fn estaticos(&mut self, i: Id, e: &Estilo, fila: bool, cw: f32, ch: f32, ox: f32, oy: f32) {
        for h in self.hijos(i) {
            if self.d[h].tipo == Tipo::Texto {
                continue;
            }
            let eh = self.est(h);
            if !eh.fuera() || !(eh.izquierda.es_auto() && eh.derecha.es_auto() || eh.arriba.es_auto() && eh.abajo.es_auto()) {
                continue;
            }
            let yo = if eh.alinea_yo == Alinea::Auto { e.alinea_hijos } else { eh.alinea_yo };
            let (jx, jy) = if fila { (e.reparte_x, yo) } else { (yo, e.reparte_x) };
            if matches!((jx, jy), (Alinea::Normal | Alinea::Ini | Alinea::FIni | Alinea::Estira | Alinea::Entre, Alinea::Normal | Alinea::Ini | Alinea::FIni | Alinea::Estira | Alinea::Entre)) {
                continue;
            }
            let s = self.pon(h, Ent { w: None, h: None, dw: Esp::Px(cw), pw: Some(cw), ph: Some(ch), fin: false, raiz: true });
            let p = |a: Alinea, l: f32| match a {
                Alinea::Centro | Alinea::Alrededor | Alinea::Igual => l / 2.0,
                Alinea::Fin | Alinea::FFin | Alinea::Der => l,
                _ => 0.0,
            };
            self.d[h].caja.est = (ox + p(jx, cw - s.w), oy + p(jy, ch - s.h));
        }
    }
    /// Cuánto pide una cosa a lo ancho, contando sus márgenes.
    fn aporta(&mut self, i: Id, c: &Cosa, q: Esp, ph: Option<f32>, flex: bool) -> f32 {
        let n = Ent { w: None, h: None, dw: q, pw: None, ph, fin: false, raiz: true };
        let sep = c.mar[1] + c.mar[3];
        let w = self.cosa(i, c, n, (0.0, 0.0), &mut (String::new(), Vec::new())).0;
        if flex && c.n != 0 && let Some(b) = c.e.base_flex.da(None) && !c.e.base_flex.es_auto() {
            let mc = self.medidas(c.n, &c.e, &n);
            let b = if c.e.con_borde { b.max(mc.bx) } else { b + mc.bx };
            let v = if q == Esp::Min && c.e.encoge > 0.0 { w.min(b.max(mc.min_w)).max(mc.min_w) } else if c.e.crece > 0.0 { w.max(b) } else { b };
            return v.min(mc.max_w).max(mc.min_w) + sep;
        }
        w + sep
    }

    pub fn grid(&mut self, i: Id, e: &Rc<Estilo>, n: Ent) -> Sal {
        let m = self.medidas(i, e, &n);
        let mar = self.margenes(e, n.pw);
        let alto = n.h.or(m.h);
        let ph = alto.map(|h| (h - m.by).max(0.0));
        let ancho = match n.w.or(m.w) {
            Some(w) => w,
            None => {
                let mide = |s: &mut Self, q: Esp| {
                    let mut v = s.cosas(i, e, None, false);
                    let (cols, _) = s.situa(e, &mut v, None, ph);
                    let hx = e.hueco_x.o0(None);
                    let t = s.pistas(i, &cols, &v, true, q, hx, e, &[], ph);
                    t.iter().sum::<f32>() + hx * t.len().saturating_sub(1) as f32 + m.bx
                };
                let w = match (&e.ancho, n.dw) {
                    (L::MinC, _) => mide(self, Esp::Min),
                    (L::MaxC, _) | (_, Esp::Max) => mide(self, Esp::Max),
                    (_, Esp::Min) => mide(self, Esp::Min),
                    (_, Esp::Px(a)) => {
                        let mx = mide(self, Esp::Max);
                        if mx <= a { mx } else { mide(self, Esp::Min).max(a) }
                    }
                };
                w.techo_fino().min(m.max_w).max(m.min_w)
            }
        };
        let cw = (ancho - m.bx).max(0.0);
        if n.fin {
            let c = &mut self.d[i].caja;
            (c.bor, c.rel, c.w) = (m.bor, m.rel, ancho);
            c.lineas.clear();
        }
        let (ox, oy) = (m.bor[3] + m.rel[3], m.bor[0] + m.rel[0]);
        let mut v = self.cosas(i, e, Some(cw), n.fin);
        let (cols, filas) = self.situa(e, &mut v, Some(cw), ph);
        let (hx, hy) = (e.hueco_x.o0(Some(cw)), e.hueco_y.o0(ph));
        let tc = self.pistas(i, &cols, &v, true, Esp::Px(cw), hx, e, &[], ph);
        let (px, _) = lugares(&tc, hx, cw, e.reparte_x);
        // el alto de cada fila sale de lo que mide cada cosa con el ancho que le toca
        let anchos: Vec<f32> = v.iter().map(|c| px[c.c + c.nc - 1] + tc[c.c + c.nc - 1] - px[c.c]).collect();
        let min_dentro = if ph.is_none() && m.min_h > m.by { Some(m.min_h - m.by) } else { None };
        let mut tf = self.pistas(i, &filas, &v, false, ph.map_or(Esp::Max, Esp::Px), hy, e, &anchos, ph);
        let suma = |t: &[f32]| t.iter().sum::<f32>() + hy * t.len().saturating_sub(1) as f32;
        if let Some(q) = min_dentro && suma(&tf) < q {
            tf = self.pistas(i, &filas, &v, false, Esp::Px(q), hy, e, &anchos, ph);
        }
        let ch = ph.unwrap_or_else(|| ((suma(&tf) + m.by).min(m.max_h).max(m.min_h) - m.by).max(0.0));
        let (py, _) = lugares(&tf, hy, ch, e.reparte_y);
        let h = n.h.unwrap_or_else(|| m.h.unwrap_or(ch + m.by).min(m.max_h).max(m.min_h));
        let mut dentro = (String::new(), Vec::new());
        let mut base = f32::NAN;
        for (k, c) in v.iter().enumerate() {
            let (aw, ah) = (anchos[k], py[c.f + c.nf - 1] + tf[c.f + c.nf - 1] - py[c.f]);
            let med = Ent { w: None, h: None, dw: Esp::Px((aw - c.mar[1] - c.mar[3]).max(0.0)), pw: Some(aw), ph: Some(ah), fin: false, raiz: true };
            let mc = if c.n != 0 { self.medidas(c.n, &c.e, &med) } else { self.medidas(0, &c.e, &med) };
            let nor = |a: Alinea, b: Alinea| if a == Alinea::Auto || c.n == 0 { b } else { a };
            let (jx, jy) = (nor(c.e.justo_yo, e.justo_hijos), nor(c.e.alinea_yo, e.alinea_hijos));
            let foto = c.n != 0 && !self.d[c.n].svg && matches!(self.d[c.n].tag, IMG | CANVAS | VIDEO | INPUT | SELECT) || c.n != 0 && self.d[c.n].tag == SVG;
            let est = |j: Alinea| j == Alinea::Estira || j == Alinea::Normal && !foto;
            let w = if est(jx) && c.e.ancho.es_auto() && !c.auto[1] && !c.auto[3] && !(mc.h.is_some() && c.e.proporcion.is_some()) { Some((aw - c.mar[1] - c.mar[3]).min(mc.max_w).max(mc.min_w)) } else { None };
            let s = self.cosa(i, c, Ent { w, ..med }, (0.0, 0.0), &mut (String::new(), Vec::new()));
            let w = w.unwrap_or(s.0);
            let h = if est(jy) && c.e.alto.es_auto() && !c.auto[0] && !c.auto[2] && c.e.proporcion.is_none() { (ah - c.mar[0] - c.mar[2]).min(mc.max_h).max(mc.min_h) } else { s.1 };
            let eje = |j: Alinea, lib: f32, m0: f32, a0: bool, a1: bool| match (a0, a1) {
                (true, true) => (lib / 2.0).max(0.0),
                (true, false) => lib.max(0.0),
                _ => m0 + match j {
                    Alinea::Centro => lib / 2.0,
                    Alinea::Fin | Alinea::FFin | Alinea::SFin | Alinea::Der => lib,
                    _ => 0.0,
                },
            };
            let x = ox + px[c.c] + eje(jx, aw - w - c.mar[1] - c.mar[3], c.mar[3], c.auto[3], c.auto[1]);
            let y = oy + py[c.f] + eje(jy, ah - h - c.mar[0] - c.mar[2], c.mar[0], c.auto[0], c.auto[2]);
            if base.is_nan() && c.f == 0 {
                base = y + if s.2.is_nan() { h } else { s.2 };
            }
            if n.fin {
                self.cosa(i, c, Ent { w: Some(w), h: Some(h), fin: true, ..med }, (x, y), &mut dentro);
                if c.n != 0 {
                    self.sitio(c.n, i, x, y);
                }
            }
        }
        if n.fin {
            self.estaticos(i, &Estilo { reparte_x: e.justo_hijos, ..(**e).clone() }, true, cw, ch, ox, oy);
            let c = &mut self.d[i].caja;
            c.texto = dentro.0.as_str().into();
            c.lineas = dentro.1;
        }
        Sal { w: ancho, h, base, mt: Marg::de(mar[0]), mb: Marg::de(mar[2]) }
    }
    /// Desarrolla las pistas y da a cada cosa su sitio.
    fn situa(&mut self, e: &Estilo, v: &mut [Cosa], cw: Option<f32>, ch: Option<f32>) -> (Vec<(Med, Med)>, Vec<(Med, Med)>) {
        let abre = |p: &Pistas, t: Option<f32>, hueco: &L, n: usize| -> (Vec<(Med, Med)>, Option<(usize, usize)>) {
            let mut r = Vec::new();
            let mut fit = None;
            for x in &p.0 {
                match x {
                    Pista::Una(a, b) => r.push((a.clone(), b.clone())),
                    Pista::Auto(f, l) => {
                        let mide = |a: &(Med, Med)| match (&a.1, &a.0) {
                            (Med::L(x), _) if x.da(t).is_some() => x.da(t),
                            (_, Med::L(x)) => x.da(t),
                            _ => None,
                        }.unwrap_or(1.0).max(1.0);
                        let h = hueco.o0(t);
                        let uno: f32 = l.iter().map(mide).sum::<f32>() + h * l.len() as f32;
                        let otras: f32 = p.0.iter().filter_map(|x| if let Pista::Una(a, b) = x { Some(mide(&(a.clone(), b.clone())) + h) } else { None }).sum();
                        let k = t.map_or(1, |t| ((t - otras + h + 0.01) / uno).suelo().max(1.0) as usize).min(1000);
                        let ini = r.len();
                        for _ in 0..k {
                            r.extend(l.iter().cloned());
                        }
                        if *f {
                            fit = Some((ini, r.len()));
                        }
                    }
                }
            }
            let _ = n;
            (r, fit)
        };
        let (mut cols, fit) = abre(&e.columnas, cw, &e.hueco_x, v.len());
        let (mut filas, _) = abre(&e.filas, ch, &e.hueco_y, v.len());
        let nc_exp = cols.len().max(e.areas.0.iter().map(|f| f.len()).max().unwrap_or(0)).max(1);
        let nf_exp = filas.len().max(e.areas.0.len());
        // nombres de línea: los de las áreas y los que van entre corchetes
        let nombre = |s: &str, col: bool, fin: bool| -> Option<i32> {
            for (y, f) in e.areas.0.iter().enumerate() {
                if let Some(x) = f.iter().position(|a| **a == *s) {
                    let (mut x1, mut y1) = (x, y);
                    while f.get(x1 + 1).is_some_and(|a| **a == *s) {
                        x1 += 1;
                    }
                    while e.areas.0.get(y1 + 1).is_some_and(|q| q.get(x).is_some_and(|a| **a == *s)) {
                        y1 += 1;
                    }
                    return Some(match (col, fin) {
                        (true, false) => x + 1,
                        (true, true) => x1 + 2,
                        (false, false) => y + 1,
                        (false, true) => y1 + 2,
                    } as i32);
                }
            }
            let l = if col { &e.columnas.1 } else { &e.filas.1 };
            let q = if fin { alloc::format!("{s}-end") } else { alloc::format!("{s}-start") };
            l.iter().find(|x| *x.0 == *q).or_else(|| l.iter().find(|x| *x.0 == *s)).map(|x| x.1)
        };
        let eje = |a: &Raya, b: &Raya, col: bool, n: usize| -> (Option<i32>, usize) {
            let f = |r: &Raya, fin: bool| match r {
                Raya::N(k) if *k > 0 => Some(*k),
                Raya::N(k) if *k < 0 => Some((n as i32 + 2 + k).max(1)),
                Raya::Nombre(s) => nombre(s, col, fin),
                _ => None,
            };
            let ab = |r: &Raya| if let Raya::Abarca(k) = r { Some(*k) } else { None };
            match (f(a, false), f(b, true)) {
                (Some(x), Some(y)) if y > x => (Some(x - 1), (y - x) as usize),
                (Some(x), Some(y)) if y < x => (Some(y - 1), (x - y) as usize),
                (Some(x), _) => (Some(x - 1), ab(b).unwrap_or(1) as usize),
                (None, Some(y)) => {
                    let k = ab(a).unwrap_or(1);
                    (Some((y - 1 - k).max(0)), k as usize)
                }
                _ => (None, ab(a).or(ab(b)).unwrap_or(1) as usize),
            }
        };
        let columna = e.flujo_g == FlujoGrid::Columna;
        let mut oc: Vec<Vec<bool>> = Vec::new();
        let libre = |oc: &Vec<Vec<bool>>, f: usize, c: usize, nf: usize, nc: usize| (f..f + nf).all(|y| oc.get(y).is_none_or(|r| (c..c + nc).all(|x| !r.get(x).copied().unwrap_or(false))));
        let ocupa = |oc: &mut Vec<Vec<bool>>, f: usize, c: usize, nf: usize, nc: usize| {
            while oc.len() < f + nf {
                oc.push(Vec::new());
            }
            for r in &mut oc[f..f + nf] {
                if r.len() < c + nc {
                    r.resize(c + nc, false);
                }
                r[c..c + nc].fill(true);
            }
        };
        let mut sitio: Vec<(Option<i32>, Option<i32>)> = Vec::with_capacity(v.len());
        for c in v.iter_mut() {
            let (a, nc) = eje(&c.e.col_ini, &c.e.col_fin, true, cols.len());
            let (b, nf) = eje(&c.e.fila_ini, &c.e.fila_fin, false, filas.len());
            (c.nc, c.nf) = (nc.clamp(1, 1000), nf.clamp(1, 1000));
            sitio.push((a, b));
            if let (Some(a), Some(b)) = (a, b) {
                (c.c, c.f) = (a.max(0) as usize, b.max(0) as usize);
                ocupa(&mut oc, c.f, c.c, c.nf, c.nc);
            }
        }
        let mut nc = nc_exp.max(v.iter().zip(&sitio).filter(|x| x.1.0.is_some()).map(|(c, s)| s.0.unwrap_or(0) as usize + c.nc).max().unwrap_or(0));
        if !columna {
            nc = nc.max(v.iter().map(|c| c.nc).max().unwrap_or(1));
        }
        let lim_f = nf_exp.max(1).max(v.iter().map(|c| c.nf).max().unwrap_or(1));
        let (mut cf, mut cc) = (0usize, 0usize);
        for (c, s) in v.iter_mut().zip(&sitio) {
            match s {
                (Some(_), Some(_)) => continue,
                (None, Some(f)) => {
                    let f = (*f).max(0) as usize;
                    let mut x = 0;
                    while !libre(&oc, f, x, c.nf, c.nc) {
                        x += 1;
                    }
                    (c.f, c.c) = (f, x);
                }
                (Some(x), None) => {
                    let x = (*x).max(0) as usize;
                    let mut f = if columna { 0 } else { if x < cc { cf + 1 } else { cf } };
                    while !libre(&oc, f, x, c.nf, c.nc) {
                        f += 1;
                    }
                    (c.f, c.c) = (f, x);
                    if !columna {
                        (cf, cc) = (f, x);
                    }
                }
                _ => {
                    if e.flujo_g == FlujoGrid::Densa {
                        (cf, cc) = (0, 0);
                    }
                    loop {
                        if columna {
                            if cf + c.nf > lim_f {
                                cf = 0;
                                cc += 1;
                                continue;
                            }
                            if libre(&oc, cf, cc, c.nf, c.nc) {
                                break;
                            }
                            cf += 1;
                        } else {
                            if cc + c.nc > nc {
                                cc = 0;
                                cf += 1;
                                continue;
                            }
                            if libre(&oc, cf, cc, c.nf, c.nc) {
                                break;
                            }
                            cc += 1;
                        }
                    }
                    (c.f, c.c) = (cf, cc);
                }
            }
            ocupa(&mut oc, c.f, c.c, c.nf, c.nc);
        }
        let tc = v.iter().map(|c| c.c + c.nc).max().unwrap_or(0).max(nc_exp.max(1)).max(cols.len());
        let tf = v.iter().map(|c| c.f + c.nf).max().unwrap_or(0).max(nf_exp);
        let mas = |l: &mut Vec<(Med, Med)>, n: usize, p: &Pistas| {
            let base = l.len();
            while l.len() < n {
                let k = l.len() - base;
                l.push(match p.0.get(k % p.0.len().max(1)) {
                    Some(Pista::Una(a, b)) => (a.clone(), b.clone()),
                    _ => (Med::L(L::Auto), Med::L(L::Auto)),
                });
            }
        };
        mas(&mut cols, tc, &e.col_auto);
        mas(&mut filas, tf, &e.fila_auto);
        // auto-fit: las columnas que nadie usa desaparecen
        if let Some((a, b)) = fit {
            let usada = |k: usize| v.iter().any(|c| c.c <= k && k < c.c + c.nc);
            let quita: Vec<usize> = (a..b).filter(|k| !usada(*k)).collect();
            for k in quita.iter().rev() {
                cols.remove(*k);
                for c in v.iter_mut().filter(|c| c.c > *k) {
                    c.c -= 1;
                }
            }
        }
        if cols.is_empty() {
            cols.push((Med::L(L::Auto), Med::L(L::Auto)));
        }
        (cols, filas)
    }
    /// Lo que mide cada columna (o fila).
    fn pistas(&mut self, i: Id, t: &[(Med, Med)], v: &[Cosa], col: bool, esp: Esp, hueco: f32, e: &Estilo, anchos: &[f32], ph: Option<f32>) -> Vec<f32> {
        let n = t.len();
        let total = esp.def();
        let fijo = |m: &Med| if let Med::L(l) = m { l.da(total) } else { None };
        let mut b: Vec<f32> = t.iter().map(|x| fijo(&x.0).unwrap_or(0.0).max(0.0)).collect();
        let mut lim: Vec<f32> = t.iter().zip(&b).map(|(x, b)| match &x.1 {
            Med::Fr(_) => *b,
            m => fijo(m).map_or(f32::INFINITY, |v| v.max(*b)),
        }).collect();
        let fr = |k: usize| if let Med::Fr(f) = t[k].1 { f } else { 0.0 };
        // cuánto pide cada cosa: (lo mínimo, lo que querría)
        let pide = |s: &mut Self, k: usize, c: &Cosa| -> (f32, f32, f32) {
            if col {
                let mn = s.aporta(i, c, Esp::Min, ph, false);
                let mx = s.aporta(i, c, Esp::Max, ph, false);
                // lo que lleva barra de desplazamiento puede quedarse en nada
                let mueve = c.n != 0 && c.e.desborda_x != Desborda::Visible && c.e.desborda_x != Desborda::Corta || !c.e.min_ancho.es_auto() && c.n != 0;
                let mut min = mn;
                if mueve && c.e.ancho.es_auto() {
                    min = c.e.min_ancho.o0(None) + c.mar[1] + c.mar[3];
                }
                (min, mn, mx)
            } else {
                let aw = anchos[k];
                let med = Ent { w: None, h: None, dw: Esp::Px((aw - c.mar[1] - c.mar[3]).max(0.0)), pw: Some(aw), ph: None, fin: false, raiz: true };
                let mc = if c.n != 0 { s.medidas(c.n, &c.e, &med) } else { s.medidas(0, &c.e, &med) };
                let jx = if c.e.justo_yo == Alinea::Auto || c.n == 0 { e.justo_hijos } else { c.e.justo_yo };
                let foto = c.n != 0 && matches!(s.d[c.n].tag, IMG | CANVAS | VIDEO | INPUT | SELECT | SVG);
                let w = if (jx == Alinea::Estira || jx == Alinea::Normal && !foto) && c.e.ancho.es_auto() && !c.auto[1] && !c.auto[3] { Some((aw - c.mar[1] - c.mar[3]).min(mc.max_w).max(mc.min_w)) } else { None };
                let h = s.cosa(i, c, Ent { w, ..med }, (0.0, 0.0), &mut (String::new(), Vec::new())).1 + c.mar[0] + c.mar[2];
                (h, h, h)
            }
        };
        let mut orden: Vec<usize> = (0..v.len()).collect();
        orden.sort_by_key(|k| if col { v[*k].nc } else { v[*k].nf });
        for k in orden {
            let c = &v[k];
            let (a, z) = if col { (c.c, c.c + c.nc) } else { (c.f, c.f + c.nf) };
            let z = z.min(n);
            if a >= z || (a..z).all(|q| fijo(&t[q].0).is_some() && (fijo(&t[q].1).is_some() || fr(q) > 0.0)) {
                continue;
            }
            let con_fr = (a..z).any(|q| fr(q) > 0.0);
            let (min, mc, mx) = pide(self, k, c);
            if z - a == 1 {
                match &t[a].0 {
                    Med::L(L::MaxC) => b[a] = b[a].max(mx),
                    Med::L(L::MinC) => b[a] = b[a].max(mc),
                    Med::L(L::Auto) => {
                        let v = if esp == Esp::Max && fr(a) == 0.0 { mx } else if let Some(l) = fijo(&t[a].1) { min.min(l) } else { min };
                        b[a] = b[a].max(v);
                    }
                    _ => {}
                }
                if fr(a) == 0.0 && lim[a].is_infinite() || lim[a] < b[a] {
                    let q = match &t[a].1 {
                        Med::L(L::MinC) => mc,
                        _ => mx,
                    };
                    // el límite de una pista a medida es lo que más quiera alguno
                    let g = self_lim(&mut lim, a);
                    *g = if g.is_infinite() { -q.max(b[a]) } else if *g < 0.0 { g.min(-q.max(b[a])) } else { g.max(b[a]) };
                } else if lim[a] < 0.0 {
                    let q = if let Med::L(L::MinC) = &t[a].1 { mc } else { mx };
                    lim[a] = lim[a].min(-q.max(b[a]));
                }
            } else {
                // lo que ocupa varias reparte lo que falta entre las que pueden crecer
                let tengo: f32 = b[a..z].iter().sum::<f32>() + hueco * (z - a - 1) as f32;
                let cuales: Vec<usize> = (a..z).filter(|q| fijo(&t[*q].0).is_none()).collect();
                let reparto: Vec<usize> = if con_fr { cuales.iter().copied().filter(|q| fr(*q) > 0.0).collect() } else { cuales };
                if min > tengo && !reparto.is_empty() {
                    let d = (min - tengo) / reparto.len() as f32;
                    reparto.iter().for_each(|q| b[*q] += d);
                }
                if !con_fr {
                    let tl: f32 = (a..z).map(|q| if lim[q].is_infinite() { b[q] } else { lim[q].abs() }).sum::<f32>() + hueco * (z - a - 1) as f32;
                    let crecen: Vec<usize> = (a..z).filter(|q| fijo(&t[*q].1).is_none()).collect();
                    if mx > tl && !crecen.is_empty() {
                        let d = (mx - tl) / crecen.len() as f32;
                        for q in crecen {
                            let g = if lim[q].is_infinite() { b[q] } else { lim[q].abs() };
                            lim[q] = -(g + d);
                        }
                    }
                }
            }
        }
        for k in 0..n {
            lim[k] = if lim[k].is_infinite() { b[k] } else { lim[k].abs().max(b[k]) };
        }
        let huecos = hueco * n.saturating_sub(1) as f32;
        match esp {
            Esp::Px(tot) => {
                let mut libre = tot - huecos - b.iter().sum::<f32>();
                // hasta su límite, a partes iguales
                for _ in 0..n + 1 {
                    let q: Vec<usize> = (0..n).filter(|k| lim[*k] > b[*k] + 0.001).collect();
                    if libre <= 0.01 || q.is_empty() {
                        break;
                    }
                    let d = (libre / q.len() as f32).min(q.iter().map(|k| lim[*k] - b[*k]).fold(f32::MAX, f32::min));
                    q.iter().for_each(|k| b[*k] += d);
                    libre -= d * q.len() as f32;
                }
                let sf: f32 = (0..n).map(fr).sum();
                if sf > 0.0 {
                    // el tamaño de 1fr: las que ya piden más de lo que les toca se quedan como están
                    let mut fuera = vec![false; n];
                    loop {
                        let queda = tot - huecos - (0..n).filter(|k| fr(*k) == 0.0 || fuera[*k]).map(|k| b[k]).sum::<f32>();
                        let s: f32 = (0..n).filter(|k| !fuera[*k]).map(fr).sum();
                        let u = (queda / s.max(1.0)).max(0.0);
                        let mal = (0..n).find(|k| fr(*k) > 0.0 && !fuera[*k] && fr(*k) * u < b[*k] - 0.01);
                        if let Some(k) = mal {
                            fuera[k] = true;
                            continue;
                        }
                        for k in 0..n {
                            if fr(k) > 0.0 && !fuera[k] {
                                b[k] = fr(k) * u;
                            }
                        }
                        break;
                    }
                } else {
                    // las automáticas se estiran si nadie dice otra cosa
                    let rep = if col { e.reparte_x } else { e.reparte_y };
                    let q: Vec<usize> = (0..n).filter(|k| matches!(t[*k].1, Med::L(L::Auto))).collect();
                    let libre = tot - huecos - b.iter().sum::<f32>();
                    if libre > 0.0 && !q.is_empty() && matches!(rep, Alinea::Normal | Alinea::Estira) {
                        q.iter().for_each(|k| b[*k] += libre / q.len() as f32);
                    }
                }
            }
            _ => {
                if esp == Esp::Max || !col {
                    for k in 0..n {
                        b[k] = lim[k];
                    }
                }
                // sin medida de fuera, 1fr es lo que pida el que más
                let mut u = 0.0f32;
                for (k, c) in v.iter().enumerate() {
                    let (a, nn) = if col { (c.c, c.nc) } else { (c.f, c.nf) };
                    let z = (a + nn).min(n);
                    let s: f32 = (a..z).map(fr).sum();
                    // con lo mínimo por medida, 1fr es cero: cada pista se queda con el mínimo de lo suyo, que ya lo tiene
                    if s > 0.0 && !(esp == Esp::Min && col) {
                        let p = pide(self, k, c);
                        let otras: f32 = (a..z).filter(|q| fr(*q) == 0.0).map(|q| b[q]).sum::<f32>() + hueco * (z - a).saturating_sub(1) as f32;
                        u = u.max((p.2 - otras) / s.max(1.0));
                    }
                }
                for k in 0..n {
                    if fr(k) > 0.0 {
                        b[k] = b[k].max(u * fr(k));
                    }
                }
            }
        }
        b
    }

    pub fn tabla(&mut self, i: Id, e: &Rc<Estilo>, n: Ent) -> Sal {
        let m = self.medidas(i, e, &n);
        let mar = self.margenes(e, n.pw);
        let (sx, sy) = if e.junta { (0.0, 0.0) } else { (e.sep_borde.0.o0(None), if let L::Px(v) = e.sep_borde.1 { v } else { e.sep_borde.0.o0(None) }) };
        // filas en orden: cabeceras, cuerpos y pies
        let mut titulos = Vec::new();
        let (mut cab, mut cue, mut pie): (Vec<(Id, Id)>, Vec<(Id, Id)>, Vec<(Id, Id)>) = Default::default();
        for h in self.hijos(i) {
            if self.d[h].tipo == Tipo::Texto {
                continue;
            }
            let eh = self.est(h);
            match eh.display {
                Display::Titulo => titulos.push(h),
                Display::Fila => cue.push((h, 0)),
                Display::Grupo | Display::GrupoCab | Display::GrupoPie => {
                    let l: Vec<(Id, Id)> = self.hijos(h).into_iter().filter(|f| self.d[*f].tipo != Tipo::Texto && self.est(*f).display == Display::Fila).map(|f| (f, h)).collect();
                    match eh.display {
                        Display::GrupoCab => cab.extend(l),
                        Display::GrupoPie => pie.extend(l),
                        _ => cue.extend(l),
                    }
                }
                _ if eh.fuera() && n.fin => {
                    self.d[h].caja.cont_est = i;
                    self.abs.push(h);
                }
                _ => {}
            }
        }
        let filas: Vec<(Id, Id)> = cab.into_iter().chain(cue).chain(pie).collect();
        struct Cel {
            n: Id,
            f: usize,
            c: usize,
            nf: usize,
            nc: usize,
        }
        let mut cels: Vec<Cel> = Vec::new();
        let mut ocup: Vec<Vec<bool>> = vec![Vec::new(); filas.len()];
        let mut nc = 0;
        for (f, (r, _)) in filas.iter().enumerate() {
            let mut c = 0;
            for h in self.hijos(*r) {
                if self.d[h].tipo == Tipo::Texto {
                    continue;
                }
                while ocup[f].get(c).copied().unwrap_or(false) {
                    c += 1;
                }
                let cs = (self.d.num(h, COLSPAN).unwrap_or(1.0) as usize).clamp(1, 1000);
                let rs = match self.d.num(h, ROWSPAN).unwrap_or(1.0) as usize {
                    0 => filas.len() - f,
                    k => k.min(filas.len() - f),
                };
                for o in &mut ocup[f..f + rs] {
                    if o.len() < c + cs {
                        o.resize(c + cs, false);
                    }
                    o[c..c + cs].fill(true);
                }
                cels.push(Cel { n: h, f, c, nf: rs, nc: cs });
                c += cs;
                nc = nc.max(c);
            }
        }
        if e.junta {
            // bordes compartidos: cada celda deja el de la izquierda y el de arriba si su vecina ya lo pinta
            for k in 0..cels.len() {
                let c = &cels[k];
                let mut sin = 0;
                let b = self.est(c.n).bordes();
                if let Some(v) = cels.iter().find(|v| v.f <= c.f && c.f < v.f + v.nf && v.c + v.nc == c.c) && self.est(v.n).bordes()[1] >= b[3] {
                    sin |= 8;
                }
                if let Some(v) = cels.iter().find(|v| v.f + v.nf == c.f && v.c <= c.c && c.c < v.c + v.nc) && self.est(v.n).bordes()[2] >= b[0] {
                    sin |= 1;
                }
                let id = c.n;
                if self.d[id].caja.sin != sin {
                    self.d[id].caja.sin = sin;
                    self.d[id].est |= MAQUETA;
                }
            }
        }
        // anchos
        let (mut mn, mut mx, mut fijo, mut pct) = (vec![0.0f32; nc], vec![0.0f32; nc], vec![false; nc], vec![0.0f32; nc]);
        let mut col = 0;
        for h in self.d.hijos(i).collect::<Vec<_>>() {
            let l: Vec<Id> = if self.d.es(h, COLGROUP) { self.d.hijos(h).filter(|x| self.d.es(*x, COL)).collect() } else if self.d.es(h, COL) { vec![h] } else { continue };
            for x in l {
                let k = (self.d[x].attrs.iter().find(|a| &**self.d.at.txt(a.0) == "span").and_then(|a| a.1.parse::<usize>().ok()).unwrap_or(1)).clamp(1, 1000);
                let w = self.est(x).ancho.clone();
                for q in col..(col + k).min(nc) {
                    match w {
                        L::Px(v) => {
                            (mn[q], mx[q], fijo[q]) = (v, v, true);
                        }
                        L::Pct(p) => pct[q] = p,
                        _ => {}
                    }
                }
                col += k;
            }
        }
        let mide = Ent { w: None, h: None, dw: Esp::Min, pw: None, ph: None, fin: false, raiz: true };
        let mut anchas: Vec<(usize, usize, f32, f32)> = Vec::new();
        for c in &cels {
            let ec = self.est(c.n);
            let mc = self.medidas(c.n, &ec, &mide);
            let a = self.pon(c.n, Ent { w: None, ..mide }).w;
            let b = self.pon(c.n, Ent { dw: Esp::Max, ..mide }).w;
            let auto = self.celda_min(c.n, &mide, mc.bx);
            let (a, b) = if mc.w.is_some() { (a.max(auto), a.max(auto)) } else { (a, b) };
            if c.nc == 1 {
                mn[c.c] = mn[c.c].max(a);
                mx[c.c] = mx[c.c].max(b);
                fijo[c.c] |= mc.w.is_some();
                if let L::Pct(p) = ec.ancho {
                    pct[c.c] = pct[c.c].max(p);
                }
            } else {
                anchas.push((c.c, c.nc, a, b));
            }
        }
        for (c, k, a, b) in anchas {
            let s = sx * (k - 1) as f32;
            for (t, q) in [(&mut mn, a), (&mut mx, b)] {
                let hay: f32 = t[c..c + k].iter().sum::<f32>() + s;
                if q > hay {
                    let base: f32 = t[c..c + k].iter().sum();
                    for x in &mut t[c..c + k] {
                        *x += (q - hay) * if base > 0.0 { *x / base } else { 1.0 / k as f32 };
                    }
                }
            }
        }
        for k in 0..nc {
            mx[k] = mx[k].max(mn[k]);
        }
        let huecos = sx * (nc + 1) as f32 + m.bx;
        let (smn, smx) = (mn.iter().sum::<f32>() + huecos, mx.iter().sum::<f32>() + huecos);
        let ancho = match n.w.or(m.w) {
            Some(w) => w.max(smn),
            None => match n.dw {
                Esp::Min => smn,
                Esp::Max => smx,
                Esp::Px(a) => if pct.iter().any(|p| *p > 0.0) { a.max(smn) } else { smx.min(a).max(smn) },
            }.min(m.max_w).max(m.min_w).max(smn),
        };
        let tot = (ancho - huecos).max(0.0);
        let mut w: Vec<f32> = (0..nc).map(|k| if pct[k] > 0.0 { (pct[k] * tot).max(mn[k]) } else { mx[k] }).collect();
        let suma: f32 = w.iter().sum();
        if suma < tot {
            let mut q: Vec<usize> = (0..nc).filter(|k| !fijo[*k] && pct[*k] == 0.0).collect();
            if q.is_empty() {
                q = (0..nc).collect();
            }
            let b: f32 = q.iter().map(|k| w[*k]).sum();
            let l = q.len() as f32;
            for k in q {
                w[k] += (tot - suma) * if b > 0.0 { w[k] / b } else { 1.0 / l };
            }
        } else if suma > tot {
            let enc: f32 = (0..nc).map(|k| w[k] - mn[k]).sum();
            if enc > 0.0 {
                let r = ((suma - tot) / enc).min(1.0);
                for k in 0..nc {
                    w[k] -= (w[k] - mn[k]) * r;
                }
            }
        }
        let mut px = Vec::with_capacity(nc + 1);
        let mut x = m.bor[3] + m.rel[3] + sx;
        for a in &w {
            px.push(x);
            x += a + sx;
        }
        // altos
        let ancho_de = |c: &Cel| px[c.c + c.nc - 1] + w[c.c + c.nc - 1] - px[c.c];
        let mut hf: Vec<f32> = filas.iter().map(|f| self.est(f.0).alto.da(None).unwrap_or(0.0)).collect();
        let mut natural = Vec::with_capacity(cels.len());
        for c in &cels {
            let q = Ent { w: Some(ancho_de(c)), h: None, dw: Esp::Px(ancho_de(c)), pw: Some(tot), ph: None, fin: false, raiz: true };
            let s = self.pon(c.n, q);
            natural.push((s.h, s.base));
            if c.nf == 1 {
                hf[c.f] = hf[c.f].max(s.h);
            }
        }
        for (c, a) in cels.iter().zip(&natural).filter(|c| c.0.nf > 1) {
            let hay: f32 = hf[c.f..c.f + c.nf].iter().sum::<f32>() + sy * (c.nf - 1) as f32;
            if a.0 > hay {
                hf[c.f + c.nf - 1] += a.0 - hay;
            }
        }
        if n.fin {
            let c = &mut self.d[i].caja;
            (c.bor, c.rel, c.w) = (m.bor, m.rel, ancho);
            c.lineas.clear();
        }
        let mut y = m.bor[0] + m.rel[0];
        let mut abajo = Vec::new();
        for t in &titulos {
            if &*self.est(*t).lado_titulo == "bottom" {
                abajo.push(*t);
                continue;
            }
            let s = self.pon(*t, Ent { w: Some(ancho), h: None, dw: Esp::Px(ancho), pw: Some(ancho), ph: None, fin: n.fin, raiz: true });
            if n.fin {
                self.sitio(*t, i, 0.0, y);
            }
            y += s.h;
        }
        let arriba = y;
        if let Some(h) = n.h.or(m.h) && !hf.is_empty() {
            let hay = hf.iter().sum::<f32>() + sy * (hf.len() + 1) as f32 + m.by;
            if h > hay {
                let d = (h - hay) / hf.len() as f32;
                hf.iter_mut().for_each(|x| *x += d);
            }
        }
        y += if hf.is_empty() { 0.0 } else { sy };
        let mut py = Vec::with_capacity(hf.len());
        for h in &hf {
            py.push(y);
            y += h + sy;
        }
        let mut base = f32::NAN;
        for (c, nat) in cels.iter().zip(&natural) {
            let (cw, ch) = (ancho_de(c), py[c.f + c.nf - 1] + hf[c.f + c.nf - 1] - py[c.f]);
            if c.f == 0 && base.is_nan() && !nat.1.is_nan() {
                base = py[0] + nat.1;
            }
            if n.fin {
                let ec = self.est(c.n);
                self.baja_dentro = match ec.alinea_v {
                    Sube::V(Vertical::Medio) => (ch - nat.0) / 2.0,
                    Sube::V(Vertical::Abajo) => ch - nat.0,
                    _ => 0.0,
                }.max(0.0);
                self.pon(c.n, Ent { w: Some(cw), h: Some(ch), dw: Esp::Px(cw), pw: Some(tot), ph: Some(ch), fin: true, raiz: true });
                self.baja_dentro = 0.0;
                self.sitio(c.n, i, px[c.c], py[c.f]);
            }
        }
        if n.fin {
            // las filas y sus grupos, para los fondos
            let x0 = m.bor[3] + m.rel[3] + sx;
            let an = (ancho - m.bx - 2.0 * sx).max(0.0);
            for (k, (f, g)) in filas.iter().enumerate() {
                self.d[*f].est &= !MAQUETA;
                let c = &mut self.d[*f].caja;
                (c.hay, c.w, c.h, c.cw, c.ch) = (true, an, hf[k], an, hf[k]);
                c.trozos.clear();
                c.lineas.clear();
                (c.cont, c.x, c.y) = (i, x0, py[k]);
                if *g != 0 {
                    self.d[*g].est &= !MAQUETA;
                    let prim = k == 0 || filas[k - 1].1 != *g;
                    let c = &mut self.d[*g].caja;
                    if prim {
                        (c.hay, c.w, c.h, c.cont, c.x, c.y) = (true, an, hf[k], i, x0, py[k]);
                        c.lineas.clear();
                    } else {
                        c.h = py[k] + hf[k] - c.y;
                    }
                    (c.cw, c.ch) = (c.w, c.h);
                }
            }
        }
        let mut alto = if hf.is_empty() { arriba } else { y } + m.bor[2] + m.rel[2];
        for t in &abajo {
            let s = self.pon(*t, Ent { w: Some(ancho), h: None, dw: Esp::Px(ancho), pw: Some(ancho), ph: None, fin: n.fin, raiz: true });
            if n.fin {
                self.sitio(*t, i, 0.0, alto);
            }
            alto += s.h;
        }
        let h = n.h.or(m.h).unwrap_or(0.0).max(alto).max(m.min_h);
        Sal { w: ancho, h, base, mt: Marg::de(mar[0]), mb: Marg::de(mar[2]) }
    }
    /// Lo menos que puede medir una celda aunque se le pida menos: su palabra más larga.
    fn celda_min(&mut self, i: Id, n: &Ent, bx: f32) -> f32 {
        let e = self.est(i);
        if e.ancho.es_auto() || e.ancho.con_pct() {
            return bx;
        }
        let mut r = bx;
        for h in self.hijos(i) {
            if self.d[h].tipo != Tipo::Texto && !self.est(h).display.en_linea() {
                r = r.max(self.pon(h, *n).w + bx);
            }
        }
        r
    }
}
fn self_lim(l: &mut [f32], k: usize) -> &mut f32 { &mut l[k] }
/// Dónde empieza cada pista, repartiendo lo que sobre.
fn lugares(t: &[f32], hueco: f32, total: f32, a: Alinea) -> (Vec<f32>, f32) {
    let n = t.len();
    let ocupa = t.iter().sum::<f32>() + hueco * n.saturating_sub(1) as f32;
    let (ini, mas) = if n == 0 { (0.0, 0.0) } else { reparte(a, total - ocupa, n, false) };
    let mut x = if total - ocupa < 0.0 && a == Alinea::Centro { 0.0f32.max(ini) } else { ini };
    let mut r = Vec::with_capacity(n);
    for w in t {
        r.push(x);
        x += w + hueco + mas;
    }
    (r, ocupa)
}
