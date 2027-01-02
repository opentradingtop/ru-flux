//! Discos y memorias USB. Cada uno tiene su hilo de bienvenida, que espera a que esté listo, y luego es un disco más del sistema.
use super::{Aparato, Canal};
use crate::aparatos::{lanza, Caja, Comun, Dma};
use crate::c::{self, Bloque};
use crate::cerrojo::Turno;
use crate::cpu::{rdtsc, tsc_khz};
use crate::entrada::ahora;
use crate::memoria::V2P;
use crate::registro;
use crate::tareas::msleep;
use core::ffi::c_void;
use core::fmt::Write;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::*};
use ru_comun::Cadena;
use ru_usb::descriptores::Disco as Donde;
use ru_usb::{disco as scsi, Fallo, Orden, Resultado};

/// Cuántos fallos se han contado con todo detalle.
static DETALLES: AtomicU32 = AtomicU32::new(0);
/// `hechas`: cuántas órdenes ha cumplido. `quejas`: cuántos fallos se han contado ya en el registro. `seguidos`: cuántas cosas seguidas no
/// ha hecho de ninguna manera.
struct Dentro { va: Canal, viene: Canal, dma: Dma, interfaz: u8, numero: u32, ap: Comun<Aparato>, solo: bool, hechas: u32, quejas: u8, seguidos: u8, ritmo: Ritmo }
/// Lo que el sistema conserva de un disco: cuando lo quitan se queda vacío, por si alguien lo tenía abierto.
struct Disco { d: Turno<Option<Dentro>> }
/// Cómo de deprisa lee, para el registro: cuántas órdenes y bytes, y cuánto se va (en vueltas del reloj del procesador) en mandar el sobre,
/// en los datos y en la respuesta. Se apunta al llegar a 256 MB y a 4 GB.
#[derive(Default)]
struct Ritmo { todo: u64, ultimo: u64, ordenes: u32, cortas: u32, bytes: u64, va: [u64; 3], dicho: u8 }
impl Ritmo {
    fn apunta(&mut self, n: usize, t: [u64; 4], id: (u16, u16)) {
        let parada = t[0].wrapping_sub(self.ultimo);
        self.todo += t[3].wrapping_sub(t[0]) + if parada < tsc_khz.load(Relaxed) * 1000 { parada } else { 0 }; // las pausas de más de un segundo no son del disco
        self.ultimo = t[3];
        (self.ordenes, self.bytes) = (self.ordenes.saturating_add(1), self.bytes + n as u64);
        if n < 64 << 10 { self.cortas += 1 }
        for i in 0..3 { self.va[i] += t[i + 1].wrapping_sub(t[i]) }
        if self.dicho < 2 && self.bytes >= [256 << 20, 4 << 30][self.dicho as usize] {
            self.dicho += 1;
            let (por_us, o) = ((tsc_khz.load(Relaxed) / 1000).max(1), self.ordenes as u64);
            let us = |v: u64| v / por_us / o;
            let todo = self.todo / por_us;
            registro!("usb: disco {:04x}:{:04x}: {} MB leidos en {} ordenes ({} cortas) y {} ms; cada una, {} us el sobre, {} los datos y {} la respuesta",
                id.0, id.1, self.bytes >> 20, o, self.cortas, todo / 1000, us(self.va[0]), us(self.va[1]), us(self.va[2]));
        }
    }
}
#[derive(Clone, Copy)]
enum Datos { Nada, Vienen(u32, usize), Van(u32, usize) }
/// Dónde están, en la página del disco, el sobre, la respuesta y lo demás.
const RESPUESTA: usize = 512;
const RESTO: usize = 1024;

impl Dentro {
    /// Manda una orden. `true`: cumplida; `false`: el disco dice que no puede.
    fn orden(&mut self, o: &[u8], datos: Datos, ms: u64) -> Resultado<bool> {
        let mut paso = "el sobre";
        let r = self.pasos(o, datos, ms, &mut paso);
        match r {
            Ok(_) => self.hechas = self.hechas.saturating_add(1),
            Err(e) if e != Fallo::Ido && self.quejas < 3 => {
                self.quejas += 1;
                registro!("usb: disco {:04x}:{:04x}, orden {:02x}: falla {} ({:?}, {:x})", self.ap.id.0, self.ap.id.1, o[0], paso, e, self.ap.mando.ultimo());
                if DETALLES.fetch_add(1, Relaxed) < 3 {
                    registro!("usb: va {:x?}", self.va.retrato());
                    registro!("usb: viene {:x?}", self.viene.retrato());
                    if e == Fallo::Malo {
                        let mut r = [0; scsi::RESPUESTA];
                        self.dma.saca(RESPUESTA, &mut r);
                        registro!("usb: lo que ha contestado {r:02x?}, y se esperaba la {:x}", self.numero);
                    }
                }
            }
            _ => {}
        }
        r
    }
    fn pasos(&mut self, o: &[u8], datos: Datos, ms: u64, paso: &mut &'static str) -> Resultado<bool> {
        let (ap, fis) = (&*self.ap, self.dma.fisica());
        self.numero = self.numero.wrapping_add(1);
        let (n, entra) = match datos { Datos::Nada => (0, false), Datos::Vienen(_, n) => (n, true), Datos::Van(_, n) => (n, false) };
        self.dma.mete(0, &scsi::sobre(self.numero, n as u32, entra, o));
        let t0 = rdtsc();
        ap.mueve(&self.va, fis, scsi::SOBRE, 5000).inspect_err(|e| if *e == Fallo::Parado { ap.reanuda(&self.va) })?;
        let t1 = rdtsc();
        let mut hecho = 0;
        *paso = "los datos";
        if let Datos::Vienen(f, n) | Datos::Van(f, n) = datos {
            let canal = if entra { &self.viene } else { &self.va };
            match ap.mueve(canal, f, n, ms) {
                Ok(k) => hecho = k,
                Err(Fallo::Parado) => ap.reanuda(canal), // no quiere seguir; en la respuesta dirá por qué
                Err(e) => return Err(e),
            }
        }
        *paso = "la respuesta";
        let t2 = rdtsc();
        let lee = || ap.mueve(&self.viene, fis + RESPUESTA as u32, scsi::RESPUESTA, ms.max(5000));
        let k = match lee() {
            Err(Fallo::Parado) => {
                ap.reanuda(&self.viene);
                lee()
            }
            r => r,
        }?;
        let mut r = [0; scsi::RESPUESTA];
        self.dma.saca(RESPUESTA, &mut r);
        let (bien, _) = scsi::respuesta(&r[..k.min(r.len())], self.numero)?;
        if bien && entra && n >= 4096 { self.ritmo.apunta(n, [t0, t1, t2, rdtsc()], ap.id) }
        // si dice que bien pero no ha mandado todo, no vale
        if bien && entra && hecho < n { Err(Fallo::Malo) } else { Ok(bien) }
    }
    /// Una orden corta que contesta con `N` bytes.
    fn pregunta<const N: usize>(&mut self, o: &[u8]) -> Resultado<Option<[u8; N]>> {
        let bien = self.orden(o, Datos::Vienen(self.dma.fisica() + RESTO as u32, N), 5000)?;
        let mut r = [0; N];
        self.dma.saca(RESTO, &mut r);
        Ok(bien.then_some(r))
    }
    /// Después de un lío, los dos vuelven a empezar.
    fn de_cero(&self) {
        let _ = self.ap.manda(Orden::nueva(0x21, 0xFF, 0, self.interfaz as u16), &[]);
        self.ap.reanuda(&self.viene);
        self.ap.reanuda(&self.va);
    }
    fn insiste(&mut self, o: &[u8], datos: Datos) -> Resultado<()> {
        if self.ap.perdido() {
            return Err(Fallo::Ido); // se va a empezar otra vez con él: que nadie espere a este
        }
        let (mut ultimo, probado) = (Fallo::Malo, self.hechas >= 20);
        for vez in 0..3 {
            // a uno que ya ha trabajado se le espera lo que haga falta: las memorias baratas se paran a veces a ordenar lo suyo
            match self.orden(o, datos, if probado && vez == 0 { 30000 } else { 5000 }) {
                Ok(true) => {
                    self.seguidos = 0;
                    return Ok(());
                }
                Ok(false) => {
                    let s = self.pregunta::<18>(&scsi::QUE_PASA);
                    registro!("usb: el disco no puede con la orden {:02x} ({:x?})", o[0], s.ok().flatten().map(|s| (s[2] & 15, s[12], s[13])));
                }
                Err(e) => {
                    ultimo = e;
                    if self.ap.ido() {
                        return Err(Fallo::Ido);
                    }
                    registro!("usb: la orden {:02x} del disco ha fallado ({:?})", o[0], e);
                    self.de_cero();
                }
            }
            msleep(20);
        }
        // Tres veces sin entenderse: mejor empezar otra vez con él que dejar a todos los demás esperando a cada cosa que se le pida.
        // Al que ha trabajado bien hasta ahora se le da otra oportunidad, que puede tener cosas a medio escribir.
        self.seguidos = self.seguidos.saturating_add(1);
        if self.solo && ultimo != Fallo::Malo && (!probado || self.seguidos > 1) { self.ap.pierde() }
        Err(ultimo)
    }
}

/// Lo que contesta un disco que ya no está: la capa de discos espera a ver si vuelve (`kernel/blk.c`).
const IDO: i32 = -2;

/// SEGURIDAD de las tres: las llama la capa de discos con un disco nuestro, y con memoria DMA (su `bounce`) de `n` sectores.
unsafe fn el_de<'a>(b: *const Bloque) -> &'a Disco { unsafe { &*(*b).mio.cast::<Disco>() } }
unsafe fn mueve(b: *mut Bloque, lba: u64, n: u32, p: *const c_void, escribe: bool) -> i32 {
    let (o, k) = scsi::mueve(escribe, lba, n);
    // SEGURIDAD: lo asegura quien llama.
    let (disco, fis, n) = unsafe { (el_de(b), V2P(p) as u32, n as usize * (*b).sector as usize) };
    let mut d = disco.d.coge();
    let Some(d) = d.as_mut() else { return IDO };
    match d.insiste(&o[..k], if escribe { Datos::Van(fis, n) } else { Datos::Vienen(fis, n) }) {
        Ok(()) => 0,
        Err(e) if d.ap.ido() || d.ap.perdido() || e != Fallo::Malo && se_fue(&d.ap) => IDO,
        Err(_) => -1,
    }
}
/// Nadie contesta por el cable. En USB 1 eso se sabe antes que el desenchufe: las tomas se miran cada 100 ms, y las de un concentrador cada
/// 300. Se espera a que toque, para no dar por roto lo que solo se ha soltado un momento.
fn se_fue(ap: &Aparato) -> bool {
    (0..60).any(|_| {
        msleep(10);
        ap.ido()
    })
}
unsafe extern "C" fn lee(b: *mut Bloque, lba: u64, n: u32, p: *mut c_void) -> i32 { unsafe { mueve(b, lba, n, p, false) } }
unsafe extern "C" fn escribe(b: *mut Bloque, lba: u64, n: u32, p: *const c_void) -> i32 { unsafe { mueve(b, lba, n, p, true) } }
unsafe extern "C" fn vacia(b: *mut Bloque) -> i32 {
    if let Some(d) = unsafe { el_de(b) }.d.coge().as_mut() {
        let _ = d.orden(&scsi::VACIA, Datos::Nada, 30000); // muchas memorias no conocen esta orden, y no pasa nada
    }
    0
}

struct Puesto { num: u32, disco: &'static Disco, b: AtomicPtr<Bloque> }
static DISCOS: Turno<[Option<Puesto>; 32]> = Turno::nuevo([const { None }; 32]);

/// Deja sitio a uno nuevo. `None`: no caben más.
fn apunta(num: u32, disco: &'static Disco, b: *mut Bloque) -> bool {
    let mut t = DISCOS.coge();
    let Some(s) = t.iter_mut().find(|s| s.is_none()) else { return false };
    *s = Some(Puesto { num, disco, b: AtomicPtr::new(b) });
    true
}
pub fn retira(num: u32) {
    let p = DISCOS.coge().iter_mut().find(|p| p.as_ref().is_some_and(|p| p.num == num)).and_then(Option::take);
    if let Some(p) = p {
        // SEGURIDAD: es un disco registrado, y al sacarlo de la lista solo se retira una vez.
        unsafe { c::blk_remove(p.b.load(Relaxed)) };
        drop(p.disco.d.coge().take()); // lo que estuviera a medias ya ha visto que no está
    }
}
/// `solo`: no es más que un disco. Si no se le entiende, se puede empezar otra vez con él sin estropear nada más.
pub fn llega(ap: &Comun<Aparato>, d: Donde, c: (Canal, Canal), solo: bool) {
    lanza(c"usb-msc", Dentro { va: c.0, viene: c.1, dma: Dma::nueva(4096), interfaz: d.interfaz, numero: 0, ap: ap.clone(), solo, hechas: 0, quejas: 0, seguidos: 0, ritmo: Ritmo::default() }, |d| {
        let (id, ap, solo) = (d.ap.id, d.ap.clone(), d.solo);
        if let Err(e) = saluda(d) {
            registro!("usb: el disco {:04x}:{:04x} no esta listo ({:?})", id.0, id.1, e);
            if solo && e != Fallo::Malo { ap.pierde() }
        }
    });
}
fn saluda(mut d: Dentro) -> Resultado<()> {
    let mut quien = None;
    for _ in 0..3 {
        match d.pregunta::<36>(&scsi::QUIEN) {
            Ok(Some(q)) => { quien = Some(q); break }
            _ if d.ap.ido() => return Err(Fallo::Ido),
            _ => { d.de_cero(); msleep(100) }
        }
    }
    let (modelo, n) = scsi::modelo(&quien.ok_or(Fallo::Tarde)?);
    // los lectores de tarjetas vacíos dicen que no hay nada; los discos que giran tardan en arrancar
    let (mut listo, mut vacio, hasta) = (false, 0, ahora() + 15_000);
    while vacio < 60 && ahora() < hasta {
        match d.orden(&scsi::LISTO, Datos::Nada, 5000) {
            Ok(true) => { listo = true; break }
            Ok(false) => if matches!(d.pregunta::<18>(&scsi::QUE_PASA), Ok(Some(q)) if q[12] == 0x3A) { vacio += 1 },
            Err(Fallo::Ido) => return Err(Fallo::Ido),
            Err(_) => d.de_cero(),
        }
        msleep(100);
    }
    if vacio >= 60 {
        registro!("usb: {:04x}:{:04x}: no hay nada en el lector", d.ap.id.0, d.ap.id.1);
        return Ok(());
    }
    if !listo {
        return Err(Fallo::Tarde);
    }
    let corta = d.pregunta::<8>(&scsi::MEDIDA)?.ok_or(Fallo::Tarde)?;
    let (sectores, sector) = match scsi::medida(&corta) {
        Some(m) => m,
        None => scsi::medida16(&d.pregunta::<32>(&scsi::MEDIDA16)?.ok_or(Fallo::Tarde)?),
    };
    if !scsi::sector_vale(sector) || sectores == 0 {
        registro!("usb: disco con sectores de {} bytes", sector);
        return Err(Fallo::Malo);
    }
    let ap = d.ap.clone();
    let de_una_vez = if ap.lento() { 32 } else { 120 } * 1024 / sector;
    let disco = Caja::nueva(Disco { d: Turno::nuevo(Some(d)) }).para_siempre();
    let mut m = Cadena::<41>::nueva();
    let _ = m.write_str(core::str::from_utf8(&modelo[..n]).unwrap_or("USB"));
    // SEGURIDAD: da un disco a cero, que es nuestro hasta que se registra.
    let b = unsafe { c::blk_new(c"usb".as_ptr()).as_mut() }.ok_or(Fallo::Malo)?;
    b.mio = (&raw const *disco).cast_mut().cast();
    (b.sector, b.sectores, b.maximo, b.se_quita) = (sector, sectores, de_una_vez, 1);
    b.modelo[..m.texto().len()].copy_from_slice(m.texto().as_bytes());
    b.lee = Some(lee);
    b.escribe = Some(escribe);
    b.vacia = Some(vacia);
    let b = &raw mut *b;
    if !apunta(ap.num, disco, b) {
        return Err(Fallo::Malo);
    }
    // SEGURIDAD: está completo.
    unsafe { c::blk_register(b) };
    if ap.ido() {
        retira(ap.num); // lo han quitado mientras tanto
    }
    Ok(())
}
