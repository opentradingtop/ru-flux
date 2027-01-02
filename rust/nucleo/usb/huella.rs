//! El lector de huella Validity VFS5011 de algunos ThinkPad. Qué hay que decirle está en `rust/huella`; aquí, los canales USB, el hilo que
//! lo atiende mientras un programa lo usa y lo que ese programa puede pedir. Hasta que alguien lo usa no se le manda nada.
//!
//! Necesita un archivo que no viene en Ru Flux: `ZUNZUN/FIRMWARE/VFS5011.BIN` (`tools/huella_datos.py`). En el registro no se apunta nada de
//! lo que ve: solo cuántas líneas y lo que llevan alrededor.
use super::{Aparato, Canal};
use crate::aparatos::{a_usuario, lanza, Caja, Comun, Dma};
use crate::c;
use crate::cerrojo::Turno;
use crate::entrada::ahora;
use crate::registro;
use crate::tareas::{msleep, schedule};
use crate::wifi::{en_los_discos, Archivo};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use ru_huella::datos::{Datos, ARCHIVO};
use ru_huella::guion::{self, Cable, INICIO, LECTURA};
use ru_huella::lineas::{Toma, CABEN, LINEA, POCAS};
use ru_huella::mentira;
use ru_usb::Fallo;

/// El archivo bueno: se le da al lector tal cual, así que no vale otro.
const SUMA: [u8; 32] = [0xf6, 0x61, 0x74, 0x28, 0xe3, 0x8c, 0x6f, 0x15, 0x68, 0x52, 0x9b, 0xd2, 0x1d, 0x29, 0x0f, 0x01,
    0xd7, 0x92, 0xc2, 0xd4, 0x0e, 0xd7, 0xd8, 0x2c, 0xba, 0xea, 0x7c, 0x05, 0x91, 0xc0, 0xad, 0xfd];
/// Con este archivo en la memoria, en una máquina virtual sin lector se usa uno de mentira.
const SIMULADO: &core::ffi::CStr = c"/sys/ZUNZUN/HUELLA-SIMULADA.BIN";
/// Lo que se recibe de cada vez mientras pasa el dedo: 32 líneas, que son 120 paquetes justos.
const TROZO: usize = LINEA * 32;
/// Cuánto se espera cada respuesta, y el siguiente trozo cuando el dedo ya está encima.
const PACIENCIA: u64 = 3000;
const SIN_LINEAS: u64 = 1000;

struct Cables { va: Canal, viene: Canal, datos: Canal, dma: Dma }
struct Lector { num: u32, ap: Comun<Aparato>, c: Turno<Cables> }
static LECTOR: Turno<Option<Comun<Lector>>> = Turno::nuevo(None);

pub fn llega(ap: &Comun<Aparato>, (va, viene): (Canal, Canal), datos: Canal) {
    let Some(dma) = Dma::si_hay(guion::MAYOR.next_multiple_of(4096)) else { return };
    registro!("huella: lector Validity VFS5011, sin usar todavia");
    let mut l = LECTOR.coge();
    if l.is_none() {
        *l = Some(Comun::nuevo(Lector { num: ap.num, ap: ap.clone(), c: Turno::nuevo(Cables { va, viene, datos, dma }) }));
    }
}
pub fn retira(num: u32) {
    let l = { let mut l = LECTOR.coge(); if l.as_ref().is_some_and(|l| l.num == num) { l.take() } else { None } };
    drop(l); // ya sin el cerrojo
}

/// El lector mientras se usa: el de verdad o el de mentira.
enum Placa<'a> { Real(&'a Aparato, &'a mut Cables), Simulada(&'a mut mentira::Lector) }
impl Cable for Placa<'_> {
    type Fallo = Fallo;
    fn manda(&mut self, d: &[u8]) -> Result<(), Fallo> {
        match self {
            Placa::Real(ap, c) => {
                c.dma.mete(0, d);
                let n = ap.mueve(&c.va, c.dma.fisica(), d.len(), PACIENCIA).inspect_err(|e| if *e == Fallo::Parado { ap.reanuda(&c.va) })?;
                if n == d.len() { Ok(()) } else { Err(Fallo::Malo) }
            }
            Placa::Simulada(l) => l.manda(d).map_err(|_| Fallo::Malo),
        }
    }
    fn recibe(&mut self, datos: bool, n: usize) -> Result<Option<(usize, [u8; 2])>, Fallo> {
        match self {
            Placa::Real(ap, c) => {
                let canal = if datos { &c.datos } else { &c.viene };
                // siempre paquetes enteros: pedir menos de lo que manda es un error del cable
                match ap.mueve(canal, c.dma.fisica(), n.next_multiple_of(64), PACIENCIA) {
                    Ok(k) => Ok(Some((k, [c.dma.lee8(0), c.dma.lee8(1)]))),
                    Err(Fallo::Tarde) => Ok(None),
                    Err(e) => { if e == Fallo::Parado { ap.reanuda(canal) } Err(e) }
                }
            }
            Placa::Simulada(l) => l.recibe(datos, n).map_err(|_| Fallo::Malo),
        }
    }
}
impl Placa<'_> {
    /// Espera un trozo de líneas y se lo da a `f`. `hasta`: cuándo cansarse; sin él, mientras no se diga `basta`. `None`: no ha llegado.
    fn trozo<R>(&mut self, basta: &AtomicBool, hasta: Option<u64>, f: impl FnOnce(&[u8]) -> R) -> Result<Option<R>, Fallo> {
        match self {
            Placa::Real(ap, c) => {
                c.datos.pide(c.dma.fisica(), TROZO)?;
                loop {
                    match c.datos.mira() {
                        Some(Ok(n)) => return Ok(Some(f(c.dma.bytes(n.min(TROZO))))),
                        Some(Err(e)) => { if e == Fallo::Parado { ap.reanuda(&c.datos) } return Err(e) }
                        None => {}
                    }
                    if ap.ido() || basta.load(Acquire) || hasta.is_some_and(|t| ahora() > t) {
                        c.datos.para();
                        return if ap.ido() { Err(Fallo::Ido) } else { Ok(None) };
                    }
                    if hasta.is_some() { schedule() } else { msleep(2) }
                }
            }
            Placa::Simulada(l) => {
                msleep(8);
                let mut b = Caja::nueva([0u8; TROZO]);
                let n = l.lineas(&mut b[..]);
                Ok(Some(f(&b[..n])))
            }
        }
    }
    /// Si se quedó a medias, lo que tuviera por mandar.
    fn vacia(&mut self) {
        let Placa::Real(ap, c) = self else { return };
        for canal in [&c.viene, &c.datos] {
            for _ in 0..40 {
                if ap.mueve(canal, c.dma.fisica(), 4096, 60).is_err() { break }
            }
        }
    }
}

// cómo está
const CERRADO: u32 = 0;
const PREPARANDO: u32 = 1;
const ESPERANDO: u32 = 2;
const LEYENDO: u32 = 3;
const FALLA: u32 = 4;
const SIN_ARCHIVO: u32 = 5;
type Guardadas = [u8; CABEN * LINEA];
/// Un programa usándolo.
struct Uso {
    estado: AtomicU32, num: AtomicU32, vistas: AtomicU32, paso: AtomicU32,
    basta: AtomicBool, acabado: AtomicBool,
    /// La última lectura: cuántas líneas, y ellas.
    ultima: Turno<(usize, Caja<Guardadas>)>,
}
static USO: Turno<Option<(i32, Comun<Uso>)>> = Turno::nuevo(None);

fn atiende((u, lector): (Comun<Uso>, Option<Comun<Lector>>)) {
    let r = match &lector {
        Some(l) => trabaja(&u, &mut Placa::Real(&l.ap, &mut l.c.coge())),
        None => {
            let mut m = Caja::nueva(mentira::Lector::nuevo(mentira::Pasada { de: 90, a: 260, al_reves: false, largo: 300 }));
            trabaja(&u, &mut Placa::Simulada(&mut m))
        }
    };
    if !r && !u.basta.load(Acquire) {
        if let Some(l) = &lector { l.ap.pierde() } // que se empiece otra vez con él desde el principio
    }
    u.acabado.store(true, Release);
}
/// Lo prepara y va haciendo lecturas hasta que se le diga. `false`: no hay manera.
fn trabaja(u: &Uso, p: &mut Placa) -> bool {
    let simulada = matches!(p, Placa::Simulada(_));
    let Some(b) = (if simulada { slurp(SIMULADO) } else { en_los_discos(&Archivo { quien: "huella", nombre: ARCHIVO, de: "el lector", version: "VFS5011", huella: &SUMA }, &mut false) }) else {
        registro!("huella: falta ZUNZUN/FIRMWARE/{}", ARCHIVO);
        u.estado.store(SIN_ARCHIVO, Release);
        return true;
    };
    let bien = Datos::de(b).is_some_and(|d| lecturas(u, p, &d));
    // SEGURIDAD: lo dio `vfs_slurp` con `kmalloc`, y ya no lo mira nadie.
    unsafe { crate::memoria::kfree(b.as_ptr().cast_mut().cast()) };
    if !bien { u.estado.store(FALLA, Release) }
    bien
}
fn lecturas(u: &Uso, p: &mut Placa, d: &Datos) -> bool {
    let mut mem = Caja::<Guardadas>::ceros();
    let basta = || u.basta.load(Acquire);
    let mut mal = 0;
    let mut preparado = false;
    while !basta() {
        let t = ahora();
        u.estado.store(PREPARANDO, Release);
        let hecho = if preparado { Ok(0) } else { guion::sigue(p, d, INICIO).map_err(|e| (false, e)) };
        match hecho.and_then(|n| guion::sigue(p, d, LECTURA).map(|k| n + k).map_err(|e| (true, e))) {
            Ok(n) => {
                if !preparado || n > 1 { registro!("huella: preparado en {} ms ({} datos no han llegado)", ahora() - t, n) }
                preparado = true;
            }
            Err((lectura, (paso, e))) => {
                mal += 1;
                u.paso.store(paso as u32 + if lectura { 100 } else { 0 }, Release);
                registro!("huella: no se prepara: {} {} de {}, {:?}, a los {} ms (intento {})", if lectura { "lectura, paso" } else { "inicio, paso" }, paso, if lectura { LECTURA.len() } else { INICIO.len() }, e, ahora() - t, mal);
                if mal > 2 || matches!(e, guion::Mal::Cable(Fallo::Ido)) { return false }
                preparado = false;
                p.vacia();
                continue;
            }
        }
        u.estado.store(ESPERANDO, Release);
        let (mut toma, mut trozos, mut hasta, mut desde) = (Toma::default(), 0u32, None, 0);
        let acaba = loop {
            let r = p.trozo(&u.basta, hasta, |b| {
                if trozos == 0 && b.len() >= LINEA { orillas("primera", b) }
                let antes = toma.empezada();
                let fin = toma.mete(b, &mut mem[..]);
                if !antes && toma.empezada() { orillas("con dedo", &b[b.len() / LINEA * LINEA - LINEA..]) }
                fin
            });
            trozos += 1;
            match r {
                _ if basta() => return true,
                Ok(Some(false)) => {}
                Ok(Some(true)) => break true,
                Ok(None) => break toma.empezada(), // ha dejado de mandar: el dedo ya no está
                Err(e) => { registro!("huella: falla al leer ({:?}), van {} lineas", e, toma.vistas); break false }
            }
            if toma.empezada() {
                if desde == 0 { desde = ahora(); u.estado.store(LEYENDO, Release) }
                hasta = Some(ahora() + SIN_LINEAS);
            }
        };
        if !acaba {
            mal += 1;
            if mal > 2 { return false }
            preparado = false;
            p.vacia();
            continue;
        }
        mal = 0;
        registro!("huella: lectura: {} lineas en {} ms y {} trozos, {} distintas{}", toma.vistas, ahora() - desde, trozos, toma.n, if toma.n < POCAS { " (pocas)" } else { "" });
        {
            let mut g = u.ultima.coge();
            core::mem::swap(&mut g.1, &mut mem);
            g.0 = toma.n;
        }
        u.vistas.store(toma.vistas, Release);
        u.num.fetch_add(1, AcqRel);
        if let Placa::Simulada(_) = p { msleep(1500) }
    }
    true
}
/// Lo que lleva una línea alrededor de los puntos, que no se sabe qué es y no dice nada del dedo.
fn orillas(cual: &str, l: &[u8]) { registro!("huella: linea {}: {:02x?} {:02x?}", cual, &l[..8], &l[232..LINEA]) }
fn slurp(camino: &core::ffi::CStr) -> Option<&'static [u8]> {
    let mut n = 0u64;
    // SEGURIDAD: camino terminado en cero; `n` es nuestro, y `vfs_slurp` da `n` bytes suyos, que libera quien los pide.
    unsafe {
        let p = c::vfs_slurp(camino.as_ptr(), &mut n);
        (!p.is_null()).then(|| core::slice::from_raw_parts(p, n as usize))
    }
}
/// Si, sin lector, toca usar el de mentira.
fn de_mentira() -> bool {
    if !crate::bus::virtual_() { return false }
    let Some(b) = slurp(SIMULADO) else { return false };
    // SEGURIDAD: lo dio `vfs_slurp` y ya no se usa.
    unsafe { crate::memoria::kfree(b.as_ptr().cast_mut().cast()) };
    true
}

fn cierra(u: Comun<Uso>) {
    u.basta.store(true, Release);
    for _ in 0..500 {
        if u.acabado.load(Acquire) { break }
        msleep(2);
    }
}
/// Un programa ha terminado: si lo usaba, se deja.
pub fn termina(pid: i32) {
    let u = { let mut u = USO.coge(); if u.as_ref().is_some_and(|u| u.0 == pid) { u.take() } else { None } };
    if let Some((_, u)) = u { cierra(u) }
}
/// 0: cómo está, en `p` (seis números de 32 bits: si hay lector, el estado, cuántas lecturas van, las líneas guardadas de la última, las que
/// mandó, y el paso que falló); 1: empezar; 2: las líneas de la última lectura, `n` bytes como mucho; 3: dejarlo. Quién puede lo mira
/// `kernel/syscall.c`. `p` es del programa y ya está comprobado.
#[unsafe(no_mangle)]
extern "C" fn huella_sys(que: i64, p: *mut u8, n: u64) -> i64 {
    let pid = crate::procesos::pid_actual();
    let mio = || USO.coge().as_ref().filter(|u| u.0 == pid).map(|u| u.1.clone());
    match que {
        0 => {
            let hay = LECTOR.coge().is_some() || de_mentira();
            let v = mio().map_or([hay as u32, CERRADO, 0, 0, 0, 0], |u| {
                let lineas = u.ultima.coge().0 as u32;
                [hay as u32, u.estado.load(Acquire), u.num.load(Acquire), lineas, u.vistas.load(Acquire), u.paso.load(Acquire)]
            });
            let mut b = [0u8; 24];
            b.chunks_exact_mut(4).zip(v).for_each(|(b, v)| b.copy_from_slice(&v.to_le_bytes()));
            if a_usuario(p, &b) { 0 } else { c::E_INVAL }
        }
        1 => {
            termina(pid);
            let l = LECTOR.coge().clone();
            if l.is_none() && !de_mentira() { return c::E_NOENT }
            let mut sitio = USO.coge();
            if sitio.is_some() { return c::E_BUSY }
            let u = Comun::nuevo(Uso { estado: AtomicU32::new(PREPARANDO), num: AtomicU32::new(0), vistas: AtomicU32::new(0), paso: AtomicU32::new(0), basta: AtomicBool::new(false), acabado: AtomicBool::new(false), ultima: Turno::nuevo((0, Caja::ceros())) });
            *sitio = Some((pid, u.clone()));
            drop(sitio);
            lanza(c"huella", (u, l), atiende);
            0
        }
        2 => {
            let Some(u) = mio() else { return c::E_INVAL };
            let g = u.ultima.coge();
            let k = (g.0 * LINEA).min(n as usize / LINEA * LINEA);
            if a_usuario(p, &g.1[..k]) { k as i64 } else { c::E_INVAL }
        }
        3 => { termina(pid); 0 }
        _ => c::E_INVAL,
    }
}
