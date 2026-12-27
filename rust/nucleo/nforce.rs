//! La red por cable de los Mac de 2009 y 2010 (NVIDIA MCP79 y MCP89). Cómo se maneja la tarjeta está en `rust/mac/nforce.rs`; aquí están
//! su memoria y lo que llama la red (`kernel/net.c`). No usa interrupciones: la red ya pregunta sin parar.
use crate::aparatos::{Caja, Dma, Registros};
use crate::c::{self, TarjetaRed};
use crate::cerrojo::Turno;
use crate::cpu::udelay;
use crate::entrada::ahora;
use crate::pci::Pci;
use crate::registro;
use core::ffi::c_void;
use core::sync::atomic::{fence, Ordering::SeqCst};
use ru_mac::nforce::{es, hueco, llega, paquete, pendiente, Enlace, Listas, Llega, Nforce, Tarjeta};

const ENTRAN: usize = 128;
const SALEN: usize = 64;
/// Lo que ocupa cada paquete en nuestra memoria.
const CABE: usize = 2048;
/// Las dos listas de avisos van en la misma página: la de salida, detrás de la de entrada.
const LISTA_SALE: usize = ENTRAN * 16;

struct Directa(Registros);
impl Tarjeta for Directa {
    fn lee(&self, r: usize) -> u32 { self.0.lee(r) }
    fn pon(&self, r: usize, v: u32) { self.0.pon(r, v) }
    fn espera_us(&self, us: u32) { udelay(us as u64) }
}
struct Red { n: Nforce<Directa>, listas: Dma, entra: Dma, sale: Dma, i: usize, o: usize, mirado: u64, sin_cable: u64, insistido: bool, atasco: u64, tope: usize }
impl Red {
    fn aviso(&self, en: usize, a: [u32; 4]) {
        (0..3).for_each(|k| self.listas.pon32(en + k * 4, a[k]));
        fence(SeqCst); // con la última palabra ya es de la tarjeta
        self.listas.pon32(en + 12, a[3]);
    }
    fn hueco(&self, i: usize) { self.aviso(i * 16, hueco(self.entra.fisica() as u64 + (i * CABE) as u64, CABE)) }
    fn empieza(&mut self) -> bool {
        self.n.para();
        self.listas.borra(0, 4096);
        (0..ENTRAN).for_each(|i| self.hueco(i));
        (self.i, self.o, self.atasco, self.mirado, self.sin_cable) = (0, 0, 0, 0, ahora());
        let d = self.listas.fisica() as u64;
        self.n.prepara(&Listas { entra: (d, ENTRAN as u32), sale: (d + LISTA_SALE as u64, SALEN as u32), cabe: CABE as u32 })
    }
    fn manda(&mut self, p: &[u8]) -> bool {
        if self.n.enlace().is_none() || p.len() < 14 || p.len() > 1514 {
            return false;
        }
        let en = LISTA_SALE + self.o * 16;
        let ultimo = LISTA_SALE + (self.o + SALEN - self.tope) % SALEN * 16;
        if pendiente(self.listas.lee32(ultimo + 12)) {
            // hay `tope` sin salir: si dura, se ha quedado atascada
            if self.atasco == 0 { self.atasco = ahora() }
            if ahora() - self.atasco > 3000 {
                registro!("nforce: no sale nada; se empieza de nuevo {:x?}", self.n.como_esta());
                self.empieza();
            }
            return false;
        }
        self.atasco = 0;
        let (sitio, n) = (self.o * CABE, p.len().max(60));
        self.sale.mete(sitio, p);
        if n > p.len() { self.sale.borra(sitio + p.len(), n - p.len()) }
        self.aviso(en, paquete(self.sale.fisica() as u64 + sitio as u64, n));
        fence(SeqCst);
        self.n.manda();
        self.o = (self.o + 1) % SALEN;
        true
    }
    /// 0: no hay nada; -1: venía mal.
    fn recibe(&mut self, a: &mut [u8]) -> i32 {
        let r = match llega(self.listas.lee32(self.i * 16 + 12)) {
            Llega::Nada => return 0,
            Llega::Paquete(n) if n <= a.len() => {
                self.entra.saca(self.i * CABE, &mut a[..n]);
                n as i32
            }
            _ => -1,
        };
        self.hueco(self.i);
        self.i = (self.i + 1) % ENTRAN;
        r
    }
    fn enlace(&mut self) -> bool {
        let t = ahora();
        if t < self.mirado {
            return self.n.enlace().is_some();
        }
        self.mirado = t + 500;
        let antes = self.n.enlace();
        let e = self.n.mira();
        if e != antes {
            match e {
                Some(Enlace { mbps, entero }) => registro!("nforce: cable a {} Mbit/s{}", mbps, if entero { "" } else { ", de uno en uno" }),
                None => registro!("nforce: sin cable"),
            }
            self.sin_cable = t;
        }
        // una vez, a los 10 s sin cable: puede que el PHY se haya quedado como lo dejó el firmware
        if e.is_none() && !self.insistido && t - self.sin_cable > 10_000 {
            self.insistido = true;
            registro!("nforce: sin cable; se reinicia el PHY {:x?}", self.n.phy_como_esta());
            self.n.insiste();
        }
        e.is_some()
    }
}

/// Solo tiene sitio para una: no hay equipos con dos.
static RED: Turno<Option<Red>> = Turno::nuevo(None);

// Lo que llama la red. SEGURIDAD de las cuatro: los datos miden lo que se dice, y `recibe` tiene sitio para 1514 bytes.
unsafe extern "C" fn manda(_: *mut TarjetaRed, p: *const c_void, l: u32) -> i32 {
    let p = unsafe { core::slice::from_raw_parts(p.cast::<u8>(), l as usize) };
    if RED.coge().as_mut().is_some_and(|r| r.manda(p)) { 0 } else { -1 }
}
unsafe extern "C" fn recibe(_: *mut TarjetaRed, o: *mut c_void) -> i32 {
    let a = unsafe { &mut *o.cast::<[u8; 1514]>() };
    RED.coge().as_mut().map_or(0, |r| r.recibe(a))
}
unsafe extern "C" fn enlace(_: *mut TarjetaRed) -> i32 { RED.coge().as_mut().is_some_and(Red::enlace) as i32 }
unsafe extern "C" fn cuenta(_: *mut TarjetaRed) {
    if let Some(r) = RED.coge().as_ref() { registro!("nforce: {:x?} phy {:x?}", r.n.como_esta(), r.n.phy_como_esta()) }
}

/// Si es una de estas, la pone en marcha. 1: ya está; 0: no lo es o no va.
#[unsafe(no_mangle)]
extern "C" fn nforce_prueba(p: &Pci) -> i32 {
    if !es(p.id()) || RED.coge().is_some() {
        return 0;
    }
    p.despierta(); // que conteste, sin dejarle tocar la memoria hasta haberla parado
    let Some(mut n) = Nforce::nueva(Directa(Registros::nuevos(p.zona(0), 0x1000))) else {
        registro!("nforce: {:04x} no contesta su PHY", p.id().1);
        return 0;
    };
    if !n.mac_vale() {
        let t = (ahora() as u32 ^ p.id().1 as u32).to_le_bytes();
        registro!("nforce: su direccion no vale ({:02x?}); se le pone otra", n.mac);
        n.mac = [2, 0x5A, t[0], t[1], t[2], t[3]];
    }
    p.enciende(true, false);
    let (mac, phy) = (n.mac, n.que_phy);
    // las primeras tandas se atascan con más de 16 paquetes por salir
    let tope = if p.lee(8) as u8 >= 0xA2 { SALEN } else { 16 };
    let mut r = Red { n, listas: Dma::nueva(4096), entra: Dma::nueva(ENTRAN * CABE), sale: Dma::nueva(SALEN * CABE), i: 0, o: 0, mirado: 0, sin_cable: 0, insistido: false, atasco: 0, tope };
    let anda = r.empieza();
    registro!("nforce: {:04x}, PHY {:08x}{}", p.id().1, phy, if anda { "" } else { "; no dice que este en marcha" });
    *RED.coge() = Some(r);
    let t = Caja::nueva(TarjetaRed {
        nombre: *b"eth0\0\0\0\0", mac, mio: core::ptr::null_mut(), arriba: 0, tipo: c"NVIDIA nForce".as_ptr(),
        manda: Some(manda), recibe: Some(recibe), enlace: Some(enlace), cuenta: Some(cuenta), ido: core::ptr::null(), cuentas: [0; 4],
    })
    .para_siempre();
    // SEGURIDAD: vive para siempre y la red solo la usa por sus funciones.
    unsafe { c::net_register((t as *const TarjetaRed).cast_mut()) };
    1
}
