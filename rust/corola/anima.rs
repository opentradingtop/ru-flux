//! Transiciones y animaciones de CSS.
use crate::css::Decl;
use crate::dom::*;
use crate::estilo::*;
use crate::props::*;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec::Vec;

struct Trans {
    p: P,
    de: Rc<Estilo>,
    a: Rc<Estilo>,
    t0: f64,
    dur: f64,
    ret: f64,
    curva: Curva,
    fin: bool,
}
struct Anim {
    n: Rc<str>,
    t0: f64,
    /// Fotogramas ya resueltos: punto, estilo y qué propiedades dice.
    f: Vec<(f32, Rc<Estilo>, Vec<P>)>,
    ps: Vec<P>,
    vuelta: i64,
    empezo: bool,
    fin: bool,
    pausa: Option<f64>,
}
#[derive(Default)]
struct DeNodo {
    base: Rc<Estilo>,
    padre: Rc<Estilo>,
    tr: Vec<Trans>,
    an: Vec<Anim>,
}
/// Avisos para JavaScript: nodo, suceso, nombre y segundos.
pub type Aviso = (Id, &'static str, Rc<str>, f32);
#[derive(Default)]
pub struct Anima {
    v: BTreeMap<Id, DeNodo>,
    pub avisos: Vec<Aviso>,
}
/// Las que cambian de golpe, sin pasos intermedios.
fn salta(p: P) -> bool {
    matches!(p, P::Propia | P::Abreviada | P::DisplayR | P::PosicionR | P::Familia | P::Cursiva | P::AlineaT | P::CasoT | P::BlancosT | P::ParteP | P::ParteL | P::CursorR | P::TipoLista | P::PosLista | P::TocaR | P::SeleccionaR | P::Junta
        | P::FlotaR | P::LimpiaR | P::EstArriba | P::EstDerecha | P::EstAbajo | P::EstIzquierda | P::CajaDe | P::DesbordaX | P::DesbordaY | P::DirFlex | P::EnvuelveR | P::ReparteX | P::ReparteY | P::AlineaHijos | P::AlineaYo | P::JustoHijos
        | P::JustoYo | P::AreasR | P::FlujoG | P::FondoRep | P::FondoFijo | P::FondoClip | P::FondoOrigen | P::RayadoR | P::PuntosT | P::ContenidoR | P::AjusteR | P::TrProp | P::TrDur | P::TrRet | P::TrCurva | P::AnNombre | P::AnDur | P::AnRet
        | P::AnCurva | P::AnVeces | P::AnSentido | P::AnRellena | P::AnPausa | P::MuevePagina | P::AparienciaR | P::Lineas | P::EstContorno | P::Aisla | P::MezclaR)
}
fn el<T: Clone>(v: &[T], k: usize, z: T) -> T { if v.is_empty() { z } else { v[k % v.len()].clone() } }
/// Las propiedades que nombra transition-property.
fn cuales(n: &str) -> Vec<P> {
    match n {
        "none" => Vec::new(),
        "all" => P::TODAS.to_vec(),
        _ => {
            if let Some(p) = P::de(n) {
                return alloc::vec![p];
            }
            // una abreviada: las que lleva dentro
            let mut r = Vec::new();
            for m in ["inherit"] {
                expande(n, &[crate::css::Tok::Id(m.into())], &mut |p, _| r.push(p));
            }
            r
        }
    }
}
impl Anima {
    pub fn hay(&self) -> bool { !self.v.is_empty() }
    pub fn olvida(&mut self, i: Id) { self.v.remove(&i); }
    pub fn base(&self, i: Id) -> Option<&Rc<Estilo>> { self.v.get(&i).map(|n| &n.base) }
    /// Al nodo `i` le toca el estilo `n`: arranca lo que haga falta y devuelve el que se ve ahora.
    pub fn ajusta(&mut self, d: &mut Dom, c: &mut Cascada, i: Id, n: Estilo, padre: &Rc<Estilo>, t: f64) -> Rc<Estilo> {
        let con_tr = n.tr_dur.iter().any(|x| *x > 0.0);
        let con_an = n.an_nombre.iter().any(|x| &**x != "none");
        let n = Rc::new(n);
        if !con_tr && !con_an && !self.v.contains_key(&i) {
            return n;
        }
        let visto = d[i].estilo.clone();
        let antes = self.v.get(&i).map(|x| x.base.clone()).or_else(|| visto.clone());
        let e = self.v.entry(i).or_default();
        e.base = n.clone();
        e.padre = padre.clone();
        // transiciones
        if let (Some(a), Some(visto)) = (&antes, &visto) && a.display != Display::Nada {
            // las que ya no pide se cortan; las que cambian de destino siguen desde donde van
            for (k, nom) in n.tr_prop.iter().enumerate() {
                let (dur, ret) = (el(&n.tr_dur, k, 0.0) as f64, el(&n.tr_ret, k, 0.0) as f64);
                for p in cuales(nom) {
                    if salta(p) || a.igual(p, &n) {
                        continue;
                    }
                    e.tr.retain(|x| x.p != p);
                    if dur + ret.max(0.0) > 0.0 && dur > 0.0 && !visto.igual(p, &n) {
                        e.tr.push(Trans { p, de: visto.clone(), a: n.clone(), t0: t, dur, ret, curva: el(&n.tr_curva, k, Curva::default()), fin: false });
                    }
                }
            }
            e.tr.retain(|x| x.a.igual(x.p, &n));
        } else {
            e.tr.clear();
        }
        // animaciones: siguen las que ya iban y empiezan las nuevas
        let mut viejas = core::mem::take(&mut e.an);
        for (k, nom) in n.an_nombre.iter().enumerate() {
            if &**nom == "none" || el(&n.an_dur, k, 0.0) <= 0.0 && el(&n.an_rellena, k, Rellena::No) == Rellena::No {
                continue;
            }
            let mut a = match viejas.iter().position(|a| a.n == *nom) {
                Some(p) => viejas.remove(p),
                None => Anim { n: nom.clone(), t0: t, f: Vec::new(), ps: Vec::new(), vuelta: 0, empezo: false, fin: false, pausa: None },
            };
            a.f.clear();
            a.ps.clear();
            let Some(at) = d.at.hay(nom) else { continue };
            let Some(m) = c.marcos(at) else { continue };
            for (x, decls) in &m {
                let mut q = (*n).clone();
                let l: Vec<&Decl> = decls.iter().collect();
                c.aplica(d, &mut q, padre, &l);
                let ps = c.props(d, decls, &q);
                for p in &ps {
                    if !a.ps.contains(p) {
                        a.ps.push(*p);
                    }
                }
                a.f.push((*x, Rc::new(q), ps));
            }
            a.f.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(core::cmp::Ordering::Equal));
            e.an.push(a);
        }
        if e.tr.is_empty() && e.an.is_empty() {
            self.v.remove(&i);
            return n;
        }
        self.en(i, t)
    }
    /// El estilo de `i` en el momento `t`.
    fn en(&mut self, i: Id, t: f64) -> Rc<Estilo> {
        let Some(e) = self.v.get_mut(&i) else { return Rc::default() };
        let mut r = (*e.base).clone();
        for x in e.tr.iter_mut() {
            let q = t - x.t0 - x.ret;
            if q >= x.dur {
                if !x.fin {
                    x.fin = true;
                    self.avisos.push((i, "transitionend", x.p.nombre().into(), x.dur as f32));
                }
                continue;
            }
            let k = if q <= 0.0 { 0.0 } else { x.curva.da((q / x.dur) as f32) };
            r.mezcla(x.p, &x.de, &x.a, k);
        }
        for (k, a) in e.an.iter_mut().enumerate() {
            let b = &e.base;
            let k = b.an_nombre.iter().position(|n| *n == a.n).unwrap_or(k);
            let (dur, ret) = ((el(&b.an_dur, k, 0.0) as f64).max(1e-6), el(&b.an_ret, k, 0.0) as f64);
            let veces = el(&b.an_veces, k, 1.0) as f64;
            let rel = el(&b.an_rellena, k, Rellena::No);
            // en pausa el reloj no corre
            if el(&b.an_pausa, k, false) {
                if a.pausa.is_none() {
                    a.pausa = Some(t);
                }
            } else if let Some(p) = a.pausa.take() {
                a.t0 += t - p;
            }
            let q = a.pausa.unwrap_or(t) - a.t0 - ret;
            let mut v = q / dur;
            if v < 0.0 {
                if !matches!(rel, Rellena::Ini | Rellena::Las2) {
                    continue;
                }
                v = 0.0;
            } else if !a.empezo {
                a.empezo = true;
                self.avisos.push((i, "animationstart", a.n.clone(), 0.0));
            }
            let fin = v >= veces;
            if fin {
                if !a.fin {
                    a.fin = true;
                    self.avisos.push((i, "animationend", a.n.clone(), (dur * veces) as f32));
                }
                if !matches!(rel, Rellena::Fin | Rellena::Las2) {
                    continue;
                }
                v = veces;
            } else {
                a.fin = false;
            }
            let mut n = v as i64;
            let mut x = v - n as f64;
            if fin && x == 0.0 && v > 0.0 {
                n -= 1;
                x = 1.0;
            }
            if n != a.vuelta {
                if n > a.vuelta && !fin {
                    self.avisos.push((i, "animationiteration", a.n.clone(), (n as f64 * dur) as f32));
                }
                a.vuelta = n;
            }
            let reves = match el(&b.an_sentido, k, Sentido::Normal) {
                Sentido::Normal => false,
                Sentido::Reves => true,
                Sentido::Alterna => n % 2 == 1,
                Sentido::AlternaR => n % 2 == 0,
            };
            let x = if reves { 1.0 - x } else { x } as f32;
            let curva = el(&b.an_curva, k, Curva::default());
            for p in &a.ps {
                // los dos fotogramas que dicen esta propiedad a cada lado
                let (mut x0, mut x1) = (0.0, 1.0);
                let (mut e0, mut e1) = (e.base.clone(), e.base.clone());
                let mut cu = curva;
                for (y, q, ps) in &a.f {
                    if !ps.contains(p) {
                        continue;
                    }
                    if *y <= x {
                        x0 = *y;
                        e0 = q.clone();
                        if ps.contains(&P::AnCurva) {
                            cu = el(&q.an_curva, 0, curva);
                        }
                    } else {
                        x1 = *y;
                        e1 = q.clone();
                        break;
                    }
                }
                if x >= 1.0 && x0 >= 1.0 {
                    r.copia(*p, &e0);
                    continue;
                }
                let z = if x1 > x0 { cu.da((x - x0) / (x1 - x0)) } else { 1.0 };
                if salta(*p) { r.copia(*p, if z < 1.0 { &e0 } else { &e1 }) } else { r.mezcla(*p, &e0, &e1, z) }
            }
        }
        Rc::new(r)
    }
    /// Pasa el tiempo. Dice si algo se ha movido.
    pub fn paso(&mut self, d: &mut Dom, t: f64) -> bool {
        let mut hay = false;
        let v: Vec<Id> = self.v.keys().copied().collect();
        for i in v {
            if !d.vale(i) || d[i].estilo.is_none() {
                self.v.remove(&i);
                continue;
            }
            if d[i].estilo.as_ref().is_some_and(|e| e.display == Display::Nada) && self.v[&i].base.display == Display::Nada {
                continue;
            }
            let n = self.en(i, t);
            let quieto = self.v.get_mut(&i).is_some_and(|e| {
                e.tr.retain(|x| !x.fin);
                e.tr.is_empty() && e.an.iter().all(|a| a.fin || a.pausa.is_some())
            });
            hay |= pon_estilo(d, i, n);
            if quieto && self.v[&i].an.is_empty() {
                self.v.remove(&i);
            }
        }
        hay
    }
    /// ¿Queda algo moviéndose?
    pub fn vivo(&self, d: &Dom) -> bool {
        self.v.iter().any(|(i, e)| {
            let nada = d.vale(*i) && d[*i].estilo.as_ref().is_none_or(|e| e.display == Display::Nada);
            !nada && (!e.tr.is_empty() || e.an.iter().any(|a| !a.fin && a.pausa.is_none()))
        })
    }
}
/// Cambia el estilo de un nodo y marca lo que haya que rehacer. Dice si se nota.
pub fn pon_estilo(d: &mut Dom, i: Id, n: Rc<Estilo>) -> bool {
    let Some(a) = d[i].estilo.clone() else {
        d[i].estilo = Some(n);
        d.sucia(i, MAQUETA);
        return true;
    };
    if Rc::ptr_eq(&a, &n) {
        return false;
    }
    let (m, p) = n.cambia(&a);
    let her = p && !n.hereda_igual(&a);
    d[i].estilo = Some(n);
    if m && !d[i].svg {
        d.sucia(i, MAQUETA);
    }
    if her {
        // los de dentro heredan el cambio
        let mut h = d[i].prim;
        while h != 0 {
            if d[h].tipo == Tipo::Elem {
                d[h].est |= ESTILO_YO;
                d.sucia(h, ESTILO_DENTRO);
            }
            h = d[h].sig;
        }
        for h in [d[i].antes, d[i].despues] {
            if h != 0 {
                d[i].est |= ESTILO_YO;
                d.sucia(i, ESTILO_DENTRO);
            }
        }
    }
    p
}
