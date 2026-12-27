//! USB 1.1 (UHCI): los controladores "compañeros" de los chipsets Intel antiguos y de VIA. Por ellos van los teclados, ratones,
//! impresoras y puertos serie de baja y plena velocidad: el EHCI les cede la toma.
//!
//! Cada canal tiene dos páginas: en la primera, su cola; en la segunda, 256 paquetes. El número de cada paquete (par o impar) lo
//! llevamos nosotros.
use super::{Cola, Toma, Velocidad};
use crate::aparatos::{Comun, Dma};
use crate::cerrojo::{Cerrojo, Turno};
use crate::cpu::udelay;
use crate::pci::Pci;
use crate::puertos::{escribe, escribe16, escribe32, lee16};
use crate::registro;
use crate::tareas::msleep;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use ru_usb::descriptores::{Clase, Punto};
use ru_usb::{Fallo, Resultado};

const FIN: u32 = 1;
const COLA: u32 = 2;
/// El paquete siguiente, en el mismo milisegundo.
const SEGUIDO: u32 = 4;
const ACTIVO: u32 = 1 << 23;
const PARADO: u32 = 1 << 22;
const MAL: u32 = 0x76_0000;
const ENTRA: u32 = 0x69;
const SALE: u32 = 0xE1;
const ORDEN: u32 = 0x2D;
const PAQUETES: usize = 256;
const QH_AHORA: usize = 4;
const fn td(i: usize) -> usize { 4096 + i * 16 }
/// Los avisos de una toma, que se borran escribiendo un 1, y lo que siempre se escribe a 0.
const AVISOS: u16 = 0x000A;
const INTOCABLE: u16 = 0xE00A;

pub struct Uhci { nombre: &'static str, io: u16, tomas: usize, avisos: Turno<Cola>, resto: Turno<Cola>, _marcos: Dma, pub dirs: super::Dirs, pub sitio: (u32, u32, u32) }
/// `desde..hasta`: los paquetes que están en marcha. En una orden, primero la orden y los datos, y luego el cierre.
#[derive(Clone, Copy, Default)]
struct Pedido { desde: usize, hasta: usize, control: bool, hecho: usize, impar: bool }
pub struct Canal { m: &'static Uhci, q: Comun<Dma>, dir: u8, lento: bool, punto: Punto, pedido: Cerrojo<Pedido> }

impl Uhci {
    pub fn nombre(&self) -> &'static str { self.nombre }
    pub fn tomas(&self) -> usize { self.tomas }
    pub fn apaga(&self, i: usize) { let r = 0x10 + i as u16 * 2; self.pon(r, self.lee(r) & !INTOCABLE & !4) }
    pub fn estado(&self, i: usize) -> u32 { self.lee(0x10 + i as u16 * 2) as u32 }
    // SEGURIDAD de las dos: los puertos de este controlador, que solo tocamos aquí.
    fn lee(&self, r: u16) -> u16 { unsafe { lee16(self.io + r) } }
    fn pon(&self, r: u16, v: u16) { unsafe { escribe16(self.io + r, v) } }

    pub fn mira_toma(&self, i: usize, sigue: bool) -> Toma {
        let r = 0x10 + i as u16 * 2;
        let v = self.lee(r);
        if v & AVISOS != 0 {
            self.pon(r, v & !INTOCABLE | v & AVISOS);
        }
        if v & 1 == 0 {
            return Toma::Fuera;
        }
        if sigue {
            return if v & 2 != 0 { Toma::Fuera } else { Toma::Igual };
        }
        msleep(100);
        if self.lee(r) & 1 == 0 {
            return Toma::Fuera;
        }
        self.pon(r, self.lee(r) & !INTOCABLE | 1 << 9);
        msleep(50);
        self.pon(r, self.lee(r) & !INTOCABLE & !(1 << 9));
        udelay(50);
        for _ in 0..10 {
            msleep(10);
            let v = self.lee(r); // después del reinicio hay que encender la toma a mano
            if v & 1 == 0 {
                return Toma::Fuera;
            }
            if v & AVISOS != 0 {
                self.pon(r, v & !INTOCABLE | AVISOS);
            } else if v & 4 != 0 {
                msleep(20);
                return Toma::Entra(if v & 1 << 8 != 0 { Velocidad::Baja } else { Velocidad::Plena });
            } else {
                self.pon(r, v & !INTOCABLE | 4);
            }
        }
        registro!("{}: la toma {} no se enciende ({:x})", self.nombre, i + 1, self.lee(r));
        Toma::Falla
    }
    pub fn abre(&'static self, dir: u8, vel: Velocidad, punto: Punto) -> Resultado<Canal> {
        let q = Comun::nuevo(Dma::nueva(8192));
        q.pon32(QH_AHORA, FIN);
        self.lista(punto.clase).coge().mete(&q)?;
        Ok(Canal { m: self, q, dir, lento: vel == Velocidad::Baja, punto, pedido: Cerrojo::nuevo(Pedido::default()) })
    }
    fn lista(&self, c: Clase) -> &Turno<Cola> { if c == Clase::Aviso { &self.avisos } else { &self.resto } }
}

impl Canal {
    pub fn punto(&self) -> Punto { self.punto }
    pub fn tope(&self, _fisica: u32) -> usize { (PAQUETES - 1) * self.punto.paquete as usize }
    fn paquete(&self, i: usize, que: u32, impar: bool, fisica: u32, n: usize, ultimo: bool) {
        let t = td(i);
        self.q.pon32(t, if ultimo { FIN } else { self.q.fisica() + td(i + 1) as u32 | SEGUIDO });
        self.q.pon32(t + 12, fisica);
        self.q.pon32(t + 8, (n as u32).wrapping_sub(1) << 21 | (impar as u32) << 19 | (self.punto.num as u32) << 15 | (self.dir as u32) << 8 | que);
        self.q.pon32(t + 4, 3 << 27 | (self.lento as u32) << 26 | if que == ENTRA { 1 << 29 } else { 0 } | ACTIVO); // si llega corto, se para ahí
    }
    fn lanza(&self, i: usize) { self.q.pon32(QH_AHORA, self.q.fisica() + td(i) as u32) }

    pub fn pide(&self, fisica: u32, n: usize) -> Resultado<()> {
        let mut p = self.pedido.coge();
        let cabe = self.punto.paquete as usize;
        if n > self.tope(0) || p.hasta != 0 {
            return Err(Fallo::Malo);
        }
        let cuantos = n.div_ceil(cabe).max(1);
        for i in 0..cuantos {
            self.paquete(i, if self.punto.entra { ENTRA } else { SALE }, p.impar ^ (i & 1 != 0), fisica + (i * cabe) as u32, (n - i * cabe).min(cabe), i + 1 == cuantos);
        }
        *p = Pedido { hasta: cuantos, impar: p.impar, ..Pedido::default() };
        self.lanza(0);
        Ok(())
    }
    pub fn pide_orden(&self, entra: bool, fis_orden: u32, fis_datos: u32, n: usize) -> Resultado<()> {
        let mut p = self.pedido.coge();
        let cabe = self.punto.paquete as usize;
        let datos = n.div_ceil(cabe);
        if datos + 2 > PAQUETES || p.hasta != 0 {
            return Err(Fallo::Malo);
        }
        self.paquete(0, ORDEN, false, fis_orden, 8, false);
        for k in 0..datos {
            self.paquete(1 + k, if entra { ENTRA } else { SALE }, k & 1 == 0, fis_datos + (k * cabe) as u32, (n - k * cabe).min(cabe), false);
        }
        self.paquete(1 + datos, if entra && n != 0 { SALE } else { ENTRA }, true, fis_orden, 0, true);
        *p = Pedido { hasta: datos + 2, control: true, ..Pedido::default() };
        self.lanza(0);
        Ok(())
    }
    pub fn mira(&self) -> Option<Resultado<usize>> {
        let mut p = self.pedido.coge();
        if p.hasta == 0 {
            return Some(Err(Fallo::Malo));
        }
        let impar = |t: u32| t >> 19 & 1 != 0;
        while p.desde < p.hasta {
            let i = p.desde;
            let (e, t) = (self.q.lee32(td(i) + 4), self.q.lee32(td(i) + 8));
            if e & ACTIVO != 0 {
                return None;
            }
            if e & MAL != 0 {
                self.q.pon32(QH_AHORA, FIN);
                // el que ha fallado se repetirá con el mismo número
                *p = Pedido { impar: !p.control && impar(t), ..Pedido::default() };
                return Some(Err(if e & PARADO != 0 && e & 0x36_0000 == 0 { Fallo::Parado } else { Fallo::Cable }));
            }
            let (van, pedia) = (e.wrapping_add(1) & 0x7FF, (t >> 21).wrapping_add(1) & 0x7FF);
            let cierre = i + 1 == p.hasta;
            // El controlador apunta primero que el paquete ha ido y después pasa al siguiente. Con el último hay que esperar a lo segundo: si se le
            // diera ya otra cosa que hacer, la borraría al pasar.
            if cierre && van >= pedia && self.q.lee32(QH_AHORA) & FIN == 0 {
                return None;
            }
            if !p.control || i != 0 && !cierre {
                p.hecho += van as usize;
            }
            p.impar = !impar(t);
            p.desde += 1;
            if van < pedia && !cierre {
                if !p.control {
                    break;
                }
                // ha mandado menos de lo pedido: falta cerrar la orden
                p.desde = p.hasta - 1;
                self.lanza(p.desde);
                return None;
            }
        }
        let hecho = p.hecho;
        self.q.pon32(QH_AHORA, FIN);
        *p = Pedido { impar: !p.control && p.impar, ..Pedido::default() };
        Some(Ok(hecho))
    }
    pub fn para(&self) {
        if self.pedido.coge().hasta == 0 {
            return;
        }
        self.q.pon32(QH_AHORA, FIN);
        msleep(2); // puede estar a mitad de un milisegundo con él
        let mut p = self.pedido.coge();
        // sigue por el primero que no llegó a pasar
        let quedan = (p.desde..p.hasta).find(|i| self.q.lee32(td(*i) + 4) & ACTIVO != 0);
        let impar = quedan.map_or(p.impar, |i| self.q.lee32(td(i) + 8) >> 19 & 1 != 0);
        *p = Pedido { impar: !p.control && impar, ..Pedido::default() };
    }
    pub fn recuenta(&self) {
        self.para();
        self.pedido.coge().impar = false;
    }
}
impl Drop for Canal {
    fn drop(&mut self) {
        self.q.pon32(QH_AHORA, FIN);
        self.m.lista(self.punto.clase).coge().saca(&self.q);
        msleep(2);
    }
}

pub fn arranca(p: &Pci) -> Option<Uhci> {
    static CUENTA: AtomicUsize = AtomicUsize::new(0);
    let nombre = ["uhci0", "uhci1", "uhci2", "uhci3", "uhci4", "uhci5", "uhci6", "uhci7"].get(CUENTA.fetch_add(1, Relaxed))?;
    let Some(io) = u16::try_from(p.zona(4)).ok().filter(|io| *io != 0 && *io < 0xFF00) else {
        registro!("{}: sin puertos de entrada y salida", nombre);
        return None;
    };
    p.enciende(false, true);
    p.pon16(0xC0, 0x8F00); // sin la emulación de teclado de la BIOS
    // SEGURIDAD de las cuatro: los puertos de este controlador, que acabamos de encender y nadie más usa.
    let (pon, lee) = (|r: u16, v: u16| unsafe { escribe16(io + r, v) }, |r: u16| unsafe { lee16(io + r) });
    let pon32 = |r: u16, v: u32| unsafe { escribe32(io + r, v) };
    pon(0, 4);
    msleep(50);
    pon(0, 0);
    msleep(10);
    pon(0, 2);
    for _ in 0..50 {
        if lee(0) & 2 == 0 {
            break;
        }
        msleep(1);
    }
    pon(4, 0);
    pon(2, 0x3F);
    let cabeza = |sigue: u32| {
        let q = Dma::nueva(4096);
        q.pon32(0, sigue);
        q.pon32(QH_AHORA, FIN);
        Cola::nueva(q)
    };
    let resto = cabeza(FIN);
    let avisos = cabeza(resto.cabeza() | COLA);
    let marcos = Dma::nueva(4096);
    for i in 0..1024 {
        marcos.pon32(i * 4, avisos.cabeza() | COLA);
    }
    pon32(8, marcos.fisica());
    pon(6, 0);
    unsafe { escribe(io + 0xC, 64) };
    pon(0, 0x80 | 0x40 | 1); // paquetes de 64, configurado y en marcha
    msleep(5);
    if lee(2) & 0x20 != 0 {
        registro!("{}: no arranca ({:x})", nombre, lee(2));
        return None;
    }
    // el bit 7 de una toma siempre está a 1
    let tomas = match (0..8).take_while(|i| { let v = lee(0x10 + i * 2); v != 0xFFFF && v & 0x80 != 0 }).count() { 0 => 2, n => n };
    Some(Uhci { nombre, io, tomas, avisos: Turno::nuevo(avisos), resto: Turno::nuevo(resto), _marcos: marcos, dirs: super::Dirs::nuevas(), sitio: p.sitio() })
}
