//! Discos y memorias USB. Cada uno tiene su hilo de bienvenida, que espera a que esté listo, y luego es un disco más del sistema.
use super::{Aparato, Canal};
use crate::aparatos::{lanza, Caja, Comun, Dma};
use crate::c::{self, Bloque};
use crate::cerrojo::Turno;
use crate::memoria::V2P;
use crate::registro;
use crate::tareas::msleep;
use core::ffi::c_void;
use core::fmt::Write;
use core::sync::atomic::{AtomicPtr, Ordering::*};
use ru_comun::Cadena;
use ru_usb::descriptores::Disco as Donde;
use ru_usb::{disco as scsi, Fallo, Orden, Resultado};

struct Dentro { va: Canal, viene: Canal, dma: Dma, interfaz: u8, numero: u32, ap: Comun<Aparato> }
/// Lo que el sistema conserva de un disco: cuando lo quitan se queda vacío, por si alguien lo tenía abierto.
struct Disco { d: Turno<Option<Dentro>> }
#[derive(Clone, Copy)]
enum Datos { Nada, Vienen(u32, usize), Van(u32, usize) }
/// Dónde están, en la página del disco, el sobre, la respuesta y lo demás.
const RESPUESTA: usize = 512;
const RESTO: usize = 1024;

impl Dentro {
    /// Manda una orden. `true`: cumplida; `false`: el disco dice que no puede.
    fn orden(&mut self, o: &[u8], datos: Datos, ms: u64) -> Resultado<bool> {
        let (ap, fis) = (&*self.ap, self.dma.fisica());
        self.numero = self.numero.wrapping_add(1);
        let (n, entra) = match datos { Datos::Nada => (0, false), Datos::Vienen(_, n) => (n, true), Datos::Van(_, n) => (n, false) };
        self.dma.mete(0, &scsi::sobre(self.numero, n as u32, entra, o));
        ap.mueve(&self.va, fis, scsi::SOBRE, 5000).inspect_err(|e| if *e == Fallo::Parado { ap.reanuda(&self.va) })?;
        let mut hecho = 0;
        if let Datos::Vienen(f, n) | Datos::Van(f, n) = datos {
            let canal = if entra { &self.viene } else { &self.va };
            match ap.mueve(canal, f, n, ms) {
                Ok(k) => hecho = k,
                Err(Fallo::Parado) => ap.reanuda(canal), // no quiere seguir; en la respuesta dirá por qué
                Err(e) => return Err(e),
            }
        }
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
        let mut ultimo = Fallo::Malo;
        for _ in 0..3 {
            match self.orden(o, datos, 30000) {
                Ok(true) => return Ok(()),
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
        Err(ultimo)
    }
}

/// SEGURIDAD de las tres: las llama la capa de discos con un disco nuestro, y con memoria DMA (su `bounce`) de `n` sectores.
unsafe fn el_de<'a>(b: *const Bloque) -> &'a Disco { unsafe { &*(*b).mio.cast::<Disco>() } }
unsafe fn mueve(b: *mut Bloque, lba: u64, n: u32, p: *const c_void, escribe: bool) -> i32 {
    let (o, k) = scsi::mueve(escribe, lba, n);
    // SEGURIDAD: lo asegura quien llama.
    let (disco, fis, n) = unsafe { (el_de(b), V2P(p) as u32, n as usize * (*b).sector as usize) };
    let mut d = disco.d.coge();
    let Some(d) = d.as_mut() else { return -1 };
    if d.insiste(&o[..k], if escribe { Datos::Van(fis, n) } else { Datos::Vienen(fis, n) }).is_ok() { 0 } else { -1 }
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
pub fn llega(ap: &Comun<Aparato>, d: Donde, c: (Canal, Canal)) {
    lanza(c"usb-msc", Dentro { va: c.0, viene: c.1, dma: Dma::nueva(4096), interfaz: d.interfaz, numero: 0, ap: ap.clone() }, |d| {
        let id = d.ap.id;
        if let Err(e) = saluda(d) {
            registro!("usb: el disco {:04x}:{:04x} no esta listo ({:?})", id.0, id.1, e);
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
    let (modelo, n) = scsi::modelo(&quien.ok_or(Fallo::Malo)?);
    // los lectores de tarjetas vacíos dicen que no hay nada; los discos que giran tardan en arrancar
    let mut listo = false;
    for _ in 0..60 {
        match d.orden(&scsi::LISTO, Datos::Nada, 5000) {
            Ok(true) => { listo = true; break }
            Ok(false) => { let _ = d.pregunta::<18>(&scsi::QUE_PASA); }
            Err(Fallo::Ido) => return Err(Fallo::Ido),
            Err(_) => d.de_cero(),
        }
        msleep(100);
    }
    if !listo {
        return Err(Fallo::Tarde);
    }
    let corta = d.pregunta::<8>(&scsi::MEDIDA)?.ok_or(Fallo::Malo)?;
    let (sectores, sector) = match scsi::medida(&corta) {
        Some(m) => m,
        None => scsi::medida16(&d.pregunta::<32>(&scsi::MEDIDA16)?.ok_or(Fallo::Malo)?),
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
