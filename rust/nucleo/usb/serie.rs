//! Puertos serie por USB: el GPS, un módem, un Arduino... Lo que llega se va guardando mientras alguien lo tenga abierto.
//! Los abren los programas de Ru Flux (`serie_sys`, al final) y los de Linux (`tty.rs`).
use super::{Aparato, Canal};
use crate::aparatos::{a_usuario, de_usuario, Comun, Dma};
use crate::c;
use crate::cerrojo::{Cerrojo, Turno};
use crate::registro;
use core::fmt::Write;
use core::sync::atomic::{AtomicBool, Ordering::*};
use ru_comun::Cadena;
use ru_usb::descriptores::Serie;
use ru_usb::serie::{Chip, Linea};
use ru_usb::{Fallo, Resultado};

const GUARDA: usize = 8192;
const TROZO: usize = 4096;
/// Lo último que ha llegado. Leer no lo gasta: cada lector lleva su cuenta, así que el GPS lo pueden usar a la vez la página
/// que tenga abierto el puerto y quien pregunte dónde estamos. Al que se retrasa se le pierde lo más antiguo.
pub struct Cola { b: [u8; GUARDA], total: u64 }
impl Cola {
    fn mete(&mut self, d: &[u8]) {
        for &x in d {
            self.b[(self.total % GUARDA as u64) as usize] = x;
            self.total += 1;
        }
    }
    fn saca(&self, leido: &mut u64, d: &mut [u8]) -> usize {
        *leido = (*leido).max(self.total.saturating_sub(GUARDA as u64));
        let n = d.len().min((self.total - *leido) as usize);
        for x in &mut d[..n] {
            *x = self.b[(*leido % GUARDA as u64) as usize];
            *leido += 1;
        }
        n
    }
}
#[derive(Clone, Copy)]
pub struct Ajustes { pub linea: Linea, pub dtr: bool, pub rts: bool }
struct Uso { abiertos: u32, arrancado: bool, ajustes: Ajustes }
pub struct Puerto {
    va: Turno<(Canal, Dma)>,
    viene: Turno<(Canal, Dma, bool)>,
    que: Serie,
    uso: Turno<Uso>,
    abierto: AtomicBool,
    cola: Cerrojo<Cola>,
    /// Un programa de Linux lo ha pedido para él solo (`TIOCEXCL`).
    pub exclusivo: AtomicBool,
    pub nombre: Cadena<16>,
    /// Cómo se llama el aparato, según él.
    pub producto: Cadena<64>,
    pub ap: Comun<Aparato>,
}
static PUERTOS: Turno<[Option<Comun<Puerto>>; 16]> = Turno::nuevo([const { None }; 16]);

pub fn llega(ap: &Comun<Aparato>, que: Serie, c: (Canal, Canal), texto: u8) -> Option<Comun<Puerto>> {
    let mut producto = Cadena::<64>::nueva();
    ap.texto(texto, &mut producto);
    if producto.texto().is_empty() {
        let _ = write!(producto, "{} {:04x}:{:04x}", que.chip.nombre(), ap.id.0, ap.id.1);
    }
    let mut lista = PUERTOS.coge();
    let sitio = lista.iter().position(|p| p.is_none())?;
    // el primer número que no tenga otro, como en Linux
    let nombre = (0..16).find_map(|k| {
        let mut n = Cadena::<16>::nueva();
        let _ = write!(n, "{}{}", if que.chip == Chip::Cdc { "ttyACM" } else { "ttyUSB" }, k);
        lista.iter().flatten().all(|p| p.nombre.texto() != n.texto()).then_some(n)
    })?;
    registro!("usb: puerto serie {} ({}, {})", nombre.texto(), que.chip.nombre(), producto.texto());
    let p = Comun::nuevo(Puerto {
        va: Turno::nuevo((c.0, Dma::nueva(TROZO))), viene: Turno::nuevo((c.1, Dma::nueva(TROZO), false)), que,
        uso: Turno::nuevo(Uso { abiertos: 0, arrancado: false, ajustes: Ajustes { linea: Linea::de(9600), dtr: false, rts: false } }),
        abierto: AtomicBool::new(false), cola: Cerrojo::nuevo(Cola { b: [0; GUARDA], total: 0 }), exclusivo: AtomicBool::new(false), nombre, producto, ap: ap.clone(),
    });
    lista[sitio] = Some(p.clone());
    anota(&p, true);
    Some(p)
}
pub fn retira(num: u32) {
    loop {
        let p = {
            let mut lista = PUERTOS.coge();
            let p = lista.iter_mut().find(|p| p.as_ref().is_some_and(|p| p.ap.num == num)).and_then(Option::take);
            if let Some(p) = &p {
                anota(p, false);
            }
            p
        };
        if p.is_none() {
            return;
        }
    }
}

/// Las últimas altas y bajas, para quien esté pendiente de lo que se enchufa. Se anota con `PUERTOS` cogido.
static AVISOS: Turno<([Cadena<RENGLON>; AVISOS_N], u64)> = Turno::nuevo(([const { Cadena::nueva() }; AVISOS_N], 0));
const AVISOS_N: usize = 32;
const RENGLON: usize = 128;
/// Un puerto en un renglón: `+ttyACM0 1546 01a7 cdc_acm u-blox 7 - GPS/GNSS Receiver`. Con `-`, se ha ido.
fn renglon(p: &Puerto, esta: bool) -> Cadena<RENGLON> {
    let mut r = Cadena::nueva();
    let _ = writeln!(r, "{}{} {:04x} {:04x} {} {:.80}", if esta { '+' } else { '-' }, p.nombre.texto(), p.ap.id.0, p.ap.id.1, p.que.chip.en_linux(), p.producto.texto());
    r
}
fn anota(p: &Puerto, esta: bool) {
    let mut a = AVISOS.coge();
    let i = (a.1 % AVISOS_N as u64) as usize;
    a.0[i] = renglon(p, esta);
    a.1 += 1;
    avisa();
}
/// Despierta a los programas de Linux que esperan algo de un puerto.
fn avisa() {
    // SEGURIDAD: recorre una cola de espera con las interrupciones cortadas.
    unsafe { c::serie_aviso() }
}
/// Cambia cada vez que se enchufa o se quita un puerto.
pub fn cambios() -> u64 { AVISOS.coge().1 }
/// Da un renglón por cada puerto que hay, otro con un punto y después uno por cada cambio.
pub struct Vigia { ahora: [Option<Cadena<RENGLON>>; 16], punto: bool, leidos: u64 }
impl Vigia {
    pub fn nuevo() -> Vigia {
        let lista = PUERTOS.coge();
        Vigia { ahora: core::array::from_fn(|i| lista[i].as_ref().map(|p| renglon(p, true))), punto: false, leidos: AVISOS.coge().1 }
    }
    pub fn hay(&self) -> bool { !self.punto || AVISOS.coge().1 > self.leidos }
    pub fn lee(&mut self) -> Option<Cadena<RENGLON>> {
        if let Some(r) = self.ahora.iter_mut().find_map(Option::take) {
            return Some(r);
        }
        if !self.punto {
            self.punto = true;
            let mut r = Cadena::nueva();
            let _ = r.write_str(".\n");
            return Some(r);
        }
        let a = AVISOS.coge();
        self.leidos = self.leidos.max(a.1.saturating_sub(AVISOS_N as u64));
        if self.leidos == a.1 {
            return None;
        }
        self.leidos += 1;
        let mut r = Cadena::nueva();
        let _ = r.write_str(a.0[((self.leidos - 1) % AVISOS_N as u64) as usize].texto());
        Some(r)
    }
}

/// Un puerto abierto por alguien. Al soltarla se cierra.
pub struct Vista { pub p: Comun<Puerto>, leido: Cerrojo<u64> }
impl Vista {
    pub fn abre(p: Comun<Puerto>) -> Resultado<Vista> {
        p.abre()?;
        let leido = Cerrojo::nuevo(p.cola.coge().total); // solo lo que llegue desde ahora
        Ok(Vista { p, leido })
    }
    pub fn lee(&self, d: &mut [u8]) -> usize { self.p.cola.coge().saca(&mut self.leido.coge(), d) }
    pub fn hay(&self) -> usize { (self.p.cola.coge().total - *self.leido.coge()).min(GUARDA as u64) as usize }
    /// Olvida lo que hubiera llegado.
    pub fn tira(&self) { *self.leido.coge() = self.p.cola.coge().total }
}
impl Drop for Vista {
    fn drop(&mut self) { self.p.cierra() }
}
pub fn puertos(mut f: impl FnMut(&Comun<Puerto>)) { PUERTOS.coge().iter().flatten().for_each(|p| f(p)) }
pub fn busca(nombre: &str) -> Option<Comun<Puerto>> { PUERTOS.coge().iter().flatten().find(|p| p.nombre.texto() == nombre).cloned() }

impl Puerto {
    /// Empieza a recibir. Se puede abrir varias veces a la vez; cada vez hay que cerrarlo.
    pub fn abre(&self) -> Resultado<()> {
        let mut u = self.uso.coge();
        if u.abiertos == 0 {
            if !u.arrancado {
                self.que.chip.arranca(&self.que, &mut &*self.ap)?;
                u.arrancado = true;
            }
            let _ = self.que.chip.linea(&self.que, &u.ajustes.linea, &mut &*self.ap);
            self.que.chip.senales(&self.que, true, true, &mut &*self.ap)?;
            (u.ajustes.dtr, u.ajustes.rts) = (true, true);
            self.abierto.store(true, Release);
        }
        u.abiertos += 1;
        Ok(())
    }
    pub fn cierra(&self) {
        let mut u = self.uso.coge();
        u.abiertos = u.abiertos.saturating_sub(1);
        if u.abiertos == 0 {
            self.abierto.store(false, Release);
            let mut v = self.viene.coge();
            if v.2 {
                v.0.para();
                v.2 = false;
            }
            if !self.ap.ido() {
                let _ = self.que.chip.senales(&self.que, false, false, &mut &*self.ap);
            }
            (u.ajustes.dtr, u.ajustes.rts) = (false, false);
        }
    }
    pub fn ajustes(&self) -> Ajustes { self.uso.coge().ajustes }
    pub fn ajusta(&self, l: Linea) -> Resultado<()> {
        let mut u = self.uso.coge();
        if u.ajustes.linea != l {
            self.que.chip.linea(&self.que, &l, &mut &*self.ap)?;
            u.ajustes.linea = l;
        }
        Ok(())
    }
    pub fn senales(&self, dtr: bool, rts: bool) -> Resultado<()> {
        let mut u = self.uso.coge();
        if (u.ajustes.dtr, u.ajustes.rts) != (dtr, rts) {
            self.que.chip.senales(&self.que, dtr, rts, &mut &*self.ap)?;
            (u.ajustes.dtr, u.ajustes.rts) = (dtr, rts);
        }
        Ok(())
    }
    /// Lo llama el hilo del controlador cada poco: recoge lo que haya llegado y pide más.
    pub fn mira(&self) {
        if !self.abierto.load(Acquire) {
            return;
        }
        let mut v = self.viene.coge();
        if !self.abierto.load(Acquire) || self.ap.ido() {
            return; // lo han cerrado mientras tanto
        }
        let (canal, dma, pedido) = &mut *v;
        if *pedido {
            let Some(r) = canal.mira() else { return };
            *pedido = false;
            match r {
                Ok(n) => {
                    let b = dma.bytes(n.min(TROZO));
                    let n = self.que.chip.limpia(self.que.par.viene.paquete, b);
                    if n > 0 {
                        self.cola.coge().mete(&b[..n]);
                        avisa();
                    }
                }
                Err(Fallo::Parado) => self.ap.reanuda(canal),
                Err(_) => {}
            }
        }
        // de paquete en paquete: si se pidiera más y el último llegara entero, se quedaría ahí hasta el siguiente
        *pedido = canal.pide(dma.fisica(), self.que.par.viene.paquete as usize).is_ok();
    }
    pub fn escribe(&self, b: &[u8]) -> Resultado<usize> {
        let mut v = self.va.coge();
        let (canal, dma) = &mut *v;
        for t in b.chunks(TROZO) {
            dma.mete(0, t);
            if let Err(e) = self.ap.mueve(canal, dma.fisica(), t.len(), 5000) {
                if e == Fallo::Parado {
                    self.ap.reanuda(canal);
                }
                return Err(e);
            }
        }
        Ok(b.len())
    }
}

/// Como la ve un programa (`zserie` en user/lib/z.h).
#[repr(C)]
pub struct Ficha { nombre: [u8; 16], fabricante: u16, modelo: u16, abierto: u32, chip: [u8; 8], producto: [u8; 80] }
const _: () = assert!(size_of::<Ficha>() == 112);
fn en<const N: usize>(s: &str) -> [u8; N] {
    let mut c = Cadena::<N>::nueva();
    let _ = c.write_str(s);
    let mut o = [0; N];
    o[..c.texto().len()].copy_from_slice(c.texto().as_bytes());
    o
}
/// Los puertos que tienen abiertos los programas: de quién es cada uno.
static VISTAS: Turno<[Option<(i32, Comun<Vista>)>; 32]> = Turno::nuevo([const { None }; 32]);
/// Un programa ha terminado: se cierran los suyos.
pub fn termina(pid: i32) {
    while let Some(v) = { let v = VISTAS.coge().iter_mut().find(|v| v.as_ref().is_some_and(|v| v.0 == pid)).and_then(Option::take); v } {
        drop(v);
    }
}
/// 0: lista de puertos en `p` (`n` fichas); 1: abrir el de nombre `p` a `n` baudios, y da un número; con él, 2: leer, sin esperar;
/// 3: escribir; 4: cerrar; 5: cambiar a `n` baudios. `p` es del programa y ya está comprobado.
#[unsafe(no_mangle)]
extern "C" fn serie_sys(que: i64, cual: i64, p: *mut u8, n: i64) -> i64 {
    let Ok(n) = usize::try_from(n) else { return c::E_INVAL };
    let pid = crate::procesos::pid_actual();
    if que == 0 {
        let mut k = 0;
        let mut bien = true;
        puertos(|s| if k < n {
            let f = Ficha { nombre: en(s.nombre.texto()), fabricante: s.ap.id.0, modelo: s.ap.id.1, abierto: s.abierto.load(Relaxed) as u32, chip: en(s.que.chip.nombre()), producto: en(s.producto.texto()) };
            // SEGURIDAD: `Ficha` son solo bytes, sin huecos; se copia con comprobación.
            let b = unsafe { core::slice::from_raw_parts((&raw const f).cast::<u8>(), size_of::<Ficha>()) };
            bien &= a_usuario(p.wrapping_add(k * size_of::<Ficha>()), b);
            k += 1;
        });
        return if bien { k as i64 } else { c::E_INVAL };
    }
    if que == 1 {
        let mut b = [0u8; 16];
        if !de_usuario(&mut b, p) {
            return c::E_INVAL;
        }
        let nombre = core::ffi::CStr::from_bytes_until_nul(&b).ok().and_then(|s| s.to_str().ok()).unwrap_or("");
        let Some(s) = busca(nombre) else { return c::E_NOENT };
        let Ok(v) = Vista::abre(s) else { return c::E_IO };
        if v.p.ajusta(Linea::de(n as u32)).is_err() {
            return c::E_IO;
        }
        let v = Comun::nuevo(v);
        let mut l = VISTAS.coge();
        return match l.iter().position(|v| v.is_none()) {
            Some(i) => { l[i] = Some((pid, v)); i as i64 + 1 }
            None => { drop(l); c::E_INVAL }
        };
    }
    let Some(i) = usize::try_from(cual - 1).ok().filter(|i| *i < 32) else { return c::E_INVAL };
    let Some(v) = VISTAS.coge()[i].as_ref().filter(|v| v.0 == pid).map(|v| v.1.clone()) else { return c::E_INVAL };
    match que {
        2 => {
            let mut b = [0u8; 1024];
            let k = v.lee(&mut b[..n.min(1024)]);
            if k == 0 && v.p.ap.ido() { c::E_IO } else if a_usuario(p, &b[..k]) { k as i64 } else { c::E_INVAL }
        }
        3 => {
            let mut b = [0u8; 1024];
            let k = n.min(1024);
            if !de_usuario(&mut b[..k], p) { c::E_INVAL } else { v.p.escribe(&b[..k]).map_or(c::E_IO, |k| k as i64) }
        }
        4 => { let v = VISTAS.coge()[i].take(); drop(v); 0 }
        5 => if v.p.ajusta(Linea::de(n as u32)).is_ok() { v.tira(); 0 } else { c::E_IO },
        _ => c::E_INVAL,
    }
}
