//! Repartir una cuenta grande entre varios hilos. Los trabajadores no son imprescindibles: si el sistema tiene a alguno haciendo
//! otra cosa, los demás se llevan su parte, y solo se espera a quien ya haya empezado un trozo.
use core::cell::UnsafeCell;
use core::hint::spin_loop;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};

type Tarea<'a> = &'a (dyn Fn(usize, usize) + Sync);
pub struct Cuadrilla {
    abierto: AtomicBool,
    dentro: AtomicUsize,
    sigue: AtomicUsize,
    encargo: UnsafeCell<(usize, usize, Option<Tarea<'static>>)>,
    /// Cuántos trabajan además del que encarga.
    ayudan: AtomicUsize,
    fin: AtomicBool,
    /// Deja el procesador a otros. Se le dice cuántas veces seguidas se ha mirado sin que hubiera trabajo.
    descansa: fn(u32),
}
// SEGURIDAD: `encargo` solo lo escribe quien encarga, con `abierto` a no y nadie `dentro`; los demás solo lo leen estando dentro
// después de haber visto `abierto` a sí. Las dos marcas van en orden total (SeqCst): o el que entra ve que está cerrado, o el
// que encarga ve que hay alguien dentro y espera.
unsafe impl Sync for Cuadrilla {}

impl Cuadrilla {
    pub const fn nueva(descansa: fn(u32)) -> Self {
        Cuadrilla {
            abierto: AtomicBool::new(false),
            dentro: AtomicUsize::new(0),
            sigue: AtomicUsize::new(0),
            encargo: UnsafeCell::new((0, 1, None)),
            ayudan: AtomicUsize::new(0),
            fin: AtomicBool::new(false),
            descansa,
        }
    }
    pub fn hilos(&self) -> usize { self.ayudan.load(Relaxed) + 1 }
    fn haz(&self) {
        // SEGURIDAD: ver arriba.
        let (n, trozo, f) = unsafe { *self.encargo.get() };
        let Some(f) = f else { return };
        loop {
            let i = self.sigue.fetch_add(trozo, Relaxed);
            if i >= n {
                return;
            }
            f(i, (i + trozo).min(n));
        }
    }
    /// Llama a `f` con todos los trozos de `0..n`, entre todos. Vuelve cuando está hecho. Solo puede encargar un hilo.
    pub fn reparte(&self, n: usize, trozo: usize, f: Tarea) {
        let trozo = trozo.max(1);
        if self.ayudan.load(Relaxed) == 0 || n <= trozo {
            return f(0, n);
        }
        // SEGURIDAD: está cerrado y no queda nadie dentro (así acaba esta función), y el préstamo de `f` dura hasta que se cierra.
        unsafe { *self.encargo.get() = (n, trozo, Some(core::mem::transmute::<Tarea<'_>, Tarea<'static>>(f))) };
        self.sigue.store(0, Relaxed);
        self.abierto.store(true, SeqCst);
        self.haz();
        self.abierto.store(false, SeqCst);
        let mut vueltas = 0u32;
        while self.dentro.load(SeqCst) != 0 {
            spin_loop();
            vueltas += 1;
            if vueltas > 20_000 {
                (self.descansa)(0);
            }
        }
    }
    /// Lo que hace cada ayudante desde que empieza hasta `despide`.
    pub fn trabaja(&self) {
        self.ayudan.fetch_add(1, SeqCst);
        let mut nada = 0u32;
        while !self.fin.load(Relaxed) {
            if self.abierto.load(Relaxed) && self.sigue.load(Relaxed) < usize::MAX / 2 {
                self.dentro.fetch_add(1, SeqCst);
                if self.abierto.load(SeqCst) {
                    self.haz();
                    nada = 0;
                }
                self.dentro.fetch_sub(1, SeqCst);
            }
            nada = nada.saturating_add(1);
            if nada < 4000 { spin_loop() } else { (self.descansa)(nada - 4000) }
        }
        self.ayudan.fetch_sub(1, SeqCst);
    }
    pub fn despide(&self) { self.fin.store(true, Relaxed) }
    pub fn admite(&self) { self.fin.store(false, Relaxed) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::AtomicU64;
    #[test]
    fn todo_se_hace_una_vez() {
        static C: Cuadrilla = Cuadrilla::nueva(|_| std::thread::yield_now());
        let h: Vec<_> = (0..3).map(|_| std::thread::spawn(|| C.trabaja())).collect();
        while C.hilos() < 4 {
            std::thread::yield_now();
        }
        for vuelta in 0..20_000usize {
            let n = vuelta % 97;
            let hechos: Vec<AtomicU64> = (0..n).map(|_| AtomicU64::new(0)).collect();
            C.reparte(n, 1 + vuelta % 5, &|a, b| for x in &hechos[a..b] { x.fetch_add(1, Relaxed); });
            assert!(hechos.iter().all(|x| x.load(Relaxed) == 1), "vuelta {vuelta}");
        }
        C.despide();
        h.into_iter().for_each(|h| h.join().unwrap());
    }
}
