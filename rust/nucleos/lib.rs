//! Lo que hace falta para repartir el trabajo entre varios procesadores, sin tocar ninguno: el cerrojo por turnos, la tabla
//! ACPI que dice cuántos hay y las colas de tareas. Se prueba en el Mac, el cerrojo con hilos de verdad
//! (`make rust-probar`). El enlace con el núcleo está en `rust/nucleo/{nucleos,tareas}.rs`.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
use core::sync::atomic::{AtomicU32, Ordering::*};

// ------------------------------------------------------------------------------------------------ cerrojo por turnos
/// Como en la pescadería: cada uno coge número y pasa cuando le toca. Nadie se cuela, así que nadie espera para siempre.
pub struct Turnos {
    dados: AtomicU32,
    toca: AtomicU32,
}
impl Turnos {
    pub const fn nuevos() -> Self { Turnos { dados: AtomicU32::new(0), toca: AtomicU32::new(0) } }
    /// Coge número. Se entra cuando `es_el` diga que sí, y entonces hay que acabar con `suelta`.
    pub fn numero(&self) -> u32 { self.dados.fetch_add(1, Relaxed) }
    pub fn es_el(&self, n: u32) -> bool { self.toca.load(Acquire) == n }
    /// Entra solo si no hay nadie dentro ni esperando.
    pub fn intenta(&self) -> bool {
        let n = self.toca.load(Acquire);
        self.dados.compare_exchange(n, n.wrapping_add(1), AcqRel, Relaxed).is_ok()
    }
    /// Sale. Solo puede llamarlo quien está dentro.
    pub fn suelta(&self) { self.toca.store(self.toca.load(Relaxed).wrapping_add(1), Release) }
    /// Hay alguien esperando (lo pregunta quien está dentro).
    pub fn hay_cola(&self) -> bool { self.dados.load(Relaxed).wrapping_sub(self.toca.load(Relaxed)) > 1 }
}

// ------------------------------------------------------------------------------------------------ tabla MADT de ACPI
/// Los identificadores de los procesadores que se pueden usar. `t` es la tabla entera, con su cabecera; si está cortada o
/// tiene entradas absurdas, se acaba antes.
pub fn procesadores(t: &[u8]) -> impl Iterator<Item = u32> + '_ {
    let mut r = t.get(44..).unwrap_or(&[]);
    core::iter::from_fn(move || loop {
        let largo = *r.get(1)? as usize;
        if largo < 2 || largo > r.len() {
            return None;
        }
        let (e, resto) = r.split_at(largo);
        r = resto;
        match (e[0], e) {
            (0, [_, _, _, id, b0, ..]) if b0 & 1 != 0 => return Some(*id as u32),
            (9, [_, _, _, _, a, b, c, d, b0, ..]) if b0 & 1 != 0 => return Some(u32::from_le_bytes([*a, *b, *c, *d])),
            _ => {}
        }
    })
}

// ------------------------------------------------------------------------------------------------ a quién se le da trabajo
/// Qué núcleo libre conviene despertar. `libres` tiene un bit por núcleo; `nucleo(n)` dice en qué núcleo de verdad está el
/// procesador `n`, porque dos hilos del mismo comparten la potencia. Primero uno con todo el núcleo libre, y si puede ser,
/// `antes`, que es donde corrió la tarea la última vez y aún tiene sus datos a mano.
pub fn mejor_libre(libres: u64, total: usize, antes: usize, nucleo: impl Fn(usize) -> u32) -> Option<usize> {
    let libre = |n: usize| n < total.min(64) && libres >> n & 1 != 0;
    let entero = |n: usize| (0..total.min(64)).all(|k| libre(k) || nucleo(k) != nucleo(n));
    if libre(antes) && entero(antes) {
        return Some(antes);
    }
    let todos = || (0..total.min(64)).filter(|n| libre(*n));
    todos().find(|n| entero(*n)).or(libre(antes).then_some(antes)).or(todos().next())
}

// ------------------------------------------------------------------------------------------------ colas de tareas
/// En qué cola está una tarea. Nunca en dos. Las que están corriendo, en ninguna.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cola {
    Ninguna = 0,
    /// Pueden correr, en el orden en que les toca.
    Listas = 1,
    /// Dormidas hasta una hora.
    Reloj = 2,
    /// Esperan un cerrojo del núcleo.
    Cerrojo = 3,
    /// Podrían correr, pero están paradas.
    Hielo = 4,
}
const COLAS: usize = 4;
/// Lo que lleva dentro cada tarea para poder encadenarse sin pedir memoria.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Lazo<I> { ant: Option<I>, sig: Option<I>, cola: Cola }
impl<I> Lazo<I> {
    pub const SUELTO: Self = Lazo { ant: None, sig: None, cola: Cola::Ninguna };
    pub fn cola(&self) -> Cola { self.cola }
}

/// De dónde salen los datos de cada tarea.
pub trait Tareas {
    type Id: Copy + Eq;
    fn lazo(&mut self, t: Self::Id) -> &mut Lazo<Self::Id>;
    /// Cuándo quiere que la despierten.
    fn hora(&mut self, t: Self::Id) -> u64;
}

#[derive(Clone, Copy)]
struct Fila<I> { primera: Option<I>, ultima: Option<I>, hay: usize }

pub struct Reparto<I> { filas: [Fila<I>; COLAS], proxima: u64 }

impl<I: Copy + Eq> Reparto<I> {
    pub const fn nuevo() -> Self {
        Reparto { filas: [Fila { primera: None, ultima: None, hay: 0 }; COLAS], proxima: u64::MAX }
    }
    fn fila(&mut self, c: Cola) -> Option<&mut Fila<I>> { self.filas.get_mut((c as usize).wrapping_sub(1)) }
    pub fn cuantas(&self, c: Cola) -> usize { self.filas.get((c as usize).wrapping_sub(1)).map_or(0, |f| f.hay) }
    /// La primera de la cola, sin sacarla.
    pub fn mira(&self, c: Cola) -> Option<I> { self.filas.get((c as usize).wrapping_sub(1))?.primera }

    /// La quita de la cola en la que esté.
    pub fn saca<T: Tareas<Id = I>>(&mut self, ts: &mut T, t: I) {
        let Lazo { ant, sig, cola } = core::mem::replace(ts.lazo(t), Lazo::SUELTO);
        let Some(f) = self.fila(cola) else { return };
        f.hay -= 1;
        match ant { Some(a) => ts.lazo(a).sig = sig, None => f.primera = sig }
        match sig { Some(s) => ts.lazo(s).ant = ant, None => f.ultima = ant }
    }
    /// La pone al final de una cola, sacándola antes de donde esté.
    pub fn pon<T: Tareas<Id = I>>(&mut self, ts: &mut T, t: I, cola: Cola) {
        self.saca(ts, t);
        if cola == Cola::Reloj {
            self.proxima = self.proxima.min(ts.hora(t));
        }
        let Some(f) = self.fila(cola) else { return };
        f.hay += 1;
        let ant = f.ultima.replace(t);
        *ts.lazo(t) = Lazo { ant, sig: None, cola };
        match ant { Some(a) => ts.lazo(a).sig = Some(t), None => f.primera = Some(t) }
    }
    /// Cuándo hay que volver a llamar a `vence`.
    pub fn proxima(&self) -> u64 { self.proxima }
    /// Una tarea a la que ya le ha llegado la hora; queda fuera de las colas. Se llama hasta que devuelve `None`.
    pub fn vence<T: Tareas<Id = I>>(&mut self, ts: &mut T, ahora: u64) -> Option<I> {
        let (mut t, mut proxima) = (self.mira(Cola::Reloj), u64::MAX);
        while let Some(i) = t {
            let h = ts.hora(i);
            if h <= ahora {
                self.saca(ts, i);
                return Some(i);
            }
            proxima = proxima.min(h);
            t = ts.lazo(i).sig;
        }
        self.proxima = proxima;
        None
    }
    /// La primera de la cola que cumpla; queda fuera.
    pub fn primera<T: Tareas<Id = I>>(&mut self, ts: &mut T, cola: Cola, mut vale: impl FnMut(I) -> bool) -> Option<I> {
        let mut t = self.mira(cola);
        while let Some(i) = t {
            if vale(i) {
                self.saca(ts, i);
                return Some(i);
            }
            t = ts.lazo(i).sig;
        }
        None
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn el_cerrojo_deja_pasar_de_uno_en_uno() {
        // cuenta sin atómicos: si dos hilos entraran a la vez, se perderían sumas
        struct Caja { t: Turnos, dentro: AtomicBool, n: std::sync::Mutex<u64>, orden: std::sync::Mutex<Vec<u32>> }
        let c = Caja { t: Turnos::nuevos(), dentro: AtomicBool::new(false), n: 0.into(), orden: vec![].into() };
        std::thread::scope(|s| {
            for h in 0..8 {
                let c = &c;
                s.spawn(move || for k in 0..20_000 {
                    if (h + k) % 3 == 0 {
                        while !c.t.intenta() { std::thread::yield_now() }
                    } else {
                        let n = c.t.numero();
                        let mut v = 0;
                        while !c.t.es_el(n) { v += 1; if v > 100 { std::thread::yield_now() } else { std::hint::spin_loop() } }
                        c.orden.try_lock().expect("dos dentro a la vez").push(n);
                    }
                    assert!(!c.dentro.swap(true, Relaxed), "dos dentro a la vez");
                    *c.n.try_lock().expect("dos dentro a la vez") += 1;
                    assert!(c.dentro.swap(false, Relaxed));
                    c.t.suelta();
                });
            }
        });
        assert_eq!(*c.n.lock().unwrap(), 160_000);
        assert!(c.orden.lock().unwrap().is_sorted(), "alguien se ha colado");
        assert!(c.t.intenta() && !c.t.hay_cola() && !c.t.intenta());
        c.t.numero();
        assert!(c.t.hay_cola());
    }
    #[test]
    fn el_cerrojo_aguanta_la_vuelta_del_contador() {
        let t = Turnos { dados: AtomicU32::new(u32::MAX), toca: AtomicU32::new(u32::MAX) };
        assert!(t.intenta());
        let n = t.numero();
        assert!(t.hay_cola() && !t.es_el(n));
        t.suelta();
        assert!(t.es_el(n) && !t.hay_cola());
        t.suelta();
        assert!(t.intenta());
    }

    fn madt(e: &[&[u8]]) -> Vec<u8> { let mut v = vec![0u8; 44]; e.iter().for_each(|x| v.extend(*x)); v }
    #[test]
    fn procesadores_de_la_tabla() {
        // como la del X220: 4 hilos y 4 entradas apagadas, con un IOAPIC en medio
        let t = madt(&[&[0, 8, 1, 0, 1, 0, 0, 0], &[0, 8, 2, 1, 1, 0, 0, 0], &[1, 12, 2, 0, 0, 0, 0xC0, 0xFE, 0, 0, 0, 0], &[0, 8, 3, 2, 1, 0, 0, 0],
            &[0, 8, 4, 3, 1, 0, 0, 0], &[0, 8, 5, 0, 0, 0, 0, 0], &[9, 16, 0, 0, 0x34, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]]);
        assert_eq!(procesadores(&t).collect::<Vec<_>>(), [0, 1, 2, 3, 0x134]);
        // cortada en cualquier sitio o con largos imposibles: no se sale ni se queda dando vueltas
        for n in 0..t.len() { assert!(procesadores(&t[..n]).count() <= 5); }
        assert_eq!(procesadores(&madt(&[&[0, 0, 1, 0, 1]])).count(), 0);
        assert_eq!(procesadores(&madt(&[&[0, 3, 1], &[0, 8, 1, 7, 1, 0, 0, 0]])).collect::<Vec<_>>(), [7]);
    }

    #[test]
    fn mejor_nucleo_libre() {
        // 2 nucleos de 2 hilos: 0 y 1 en el primero, 2 y 3 en el segundo
        let n = |k: usize| k as u32 / 2;
        assert_eq!(mejor_libre(0b1110, 4, 1, n), Some(2));   // el 1 comparte con el 0, que trabaja
        assert_eq!(mejor_libre(0b1110, 4, 3, n), Some(3));
        assert_eq!(mejor_libre(0b1010, 4, 3, n), Some(3));   // ninguno entero: donde estaba
        assert_eq!(mejor_libre(0b1010, 4, 0, n), Some(1));
        assert_eq!(mejor_libre(0, 4, 0, n), None);
        assert_eq!(mejor_libre(!0, 4, 99, n), Some(0));
        assert_eq!(mejor_libre(0b10000, 4, 4, n), None);     // no existe
    }

    struct Mesa { lazos: Vec<Lazo<usize>>, horas: Vec<u64> }
    impl Tareas for Mesa {
        type Id = usize;
        fn lazo(&mut self, t: usize) -> &mut Lazo<usize> { &mut self.lazos[t] }
        fn hora(&mut self, t: usize) -> u64 { self.horas[t] }
    }
    struct Azar(u64);
    impl Azar { fn n(&mut self, m: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % m as u64) as usize } }

    /// Varios procesadores, muchas tareas y sucesos al azar, contra una versión tonta con vectores.
    #[test]
    fn colas_contra_una_version_tonta() {
        for semilla in 1..200u64 {
            let mut r = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let n = 1 + r.n(30);
            let mut m = Mesa { lazos: vec![Lazo::SUELTO; n], horas: vec![0; n] };
            let mut q = Reparto::nuevo();
            let (mut listas, mut reloj): (Vec<usize>, Vec<usize>) = (vec![], vec![]);
            let mut ahora = 0;
            for _ in 0..3000 {
                let t = r.n(n);
                match r.n(6) {
                    0 | 1 => { q.pon(&mut m, t, Cola::Listas); listas.retain(|x| *x != t); reloj.retain(|x| *x != t); listas.push(t); }
                    2 => { m.horas[t] = ahora + 1 + r.n(50) as u64; q.pon(&mut m, t, Cola::Reloj); listas.retain(|x| *x != t); reloj.retain(|x| *x != t); reloj.push(t); }
                    3 => { q.saca(&mut m, t); listas.retain(|x| *x != t); reloj.retain(|x| *x != t); }
                    4 => {
                        ahora += r.n(20) as u64;
                        let toca = reloj.iter().any(|t| m.horas[*t] <= ahora);
                        assert!(!toca || q.proxima() <= ahora, "se le pasaria la hora a alguien");
                        let mut fuera = vec![];
                        while let Some(t) = q.vence(&mut m, ahora) { fuera.push(t); }
                        assert_eq!(fuera, reloj.iter().copied().filter(|t| m.horas[*t] <= ahora).collect::<Vec<_>>());
                        reloj.retain(|t| m.horas[*t] > ahora);
                        assert_eq!(q.proxima(), reloj.iter().map(|t| m.horas[*t]).min().unwrap_or(u64::MAX));
                    }
                    _ => {
                        let no = r.n(4);
                        let a = q.primera(&mut m, Cola::Listas, |t| t % 4 != no);
                        let b = listas.iter().position(|t| t % 4 != no).map(|k| listas.remove(k));
                        assert_eq!(a, b);
                    }
                }
                assert_eq!((q.cuantas(Cola::Listas), q.cuantas(Cola::Reloj), q.mira(Cola::Listas)), (listas.len(), reloj.len(), listas.first().copied()));
                for t in 0..n {
                    let c = if listas.contains(&t) { Cola::Listas } else if reloj.contains(&t) { Cola::Reloj } else { Cola::Ninguna };
                    assert_eq!(m.lazos[t].cola(), c);
                }
            }
        }
    }
}
