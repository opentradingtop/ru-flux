//! Red por USB: móviles Android (RNDIS), adaptadores de la norma (CDC-ECM) y el iPhone.
use super::{Aparato, Canal};
use crate::aparatos::{lanza, Caja, Comun, Dma};
use crate::c::{self, TarjetaRed};
use crate::cerrojo::Turno;
use crate::cpu::rdtsc;
use crate::entrada::ahora;
use crate::registro;
use crate::tareas::msleep;
use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicI32, Ordering::*};
use ru_usb::descriptores::{Red as Donde, TipoRed};
use ru_usb::red::{envuelve, mac_de, mac_de_texto, saca, Mensaje, SOBRA, TRAMA};
use ru_usb::{Fallo, Orden, Resultado};

const CABE: usize = 16384;
struct Dentro {
    va: Canal, viene: Canal, sale: Dma, entra: Dma,
    que: Donde,
    /// Lo que ha llegado y por dónde se va sacando.
    hay: usize, van: usize, pedido: bool,
    iphone: Iphone,
    ap: Comun<Aparato>,
}
/// El iPhone no deja pasar datos hasta que el equipo abre una sesión con él (`user/apps/iphone.c`): se cuenta cómo va.
#[derive(Default)]
struct Iphone { mirado: u64, comparte: bool, fallos: u32, ultimo: Option<Fallo>, dichos: u32, acepta: bool, caido: bool, caidas: u32 }
/// Lo que conserva el sistema: cuando lo desenchufan se queda vacío.
struct Red { num: u32, ido: AtomicI32, d: Turno<Option<Dentro>> }
static REDES: Turno<[Option<&'static Red>; 8]> = Turno::nuevo([None; 8]);

impl Dentro {
    /// Lo más que puede llegar de una vez.
    fn cabe(&self) -> usize { CABE.min(self.viene.tope(self.entra.fisica())) }
    fn manda(&mut self, t: &[u8]) -> Resultado<()> {
        let mut n = envuelve(self.que.tipo, t, self.sale.bytes(SOBRA));
        if n == 0 {
            return Err(Fallo::Malo);
        }
        if n.is_multiple_of(64) {
            n += 1; // un byte de más, para que el aparato vea dónde acaba
        }
        let r = self.ap.mueve(&self.va, self.sale.fisica(), n, 2000).map(drop);
        if r.is_err() {
            self.ap.reanuda(&self.va);
        }
        if self.que.tipo == TipoRed::Iphone {
            self.iphone.apunta(r);
        }
        r
    }
    /// La siguiente trama, en `o`: cuánto mide, 0 si no hay ninguna, o -1 si lo que había no valía.
    fn recibe(&mut self, o: &mut [u8; TRAMA]) -> i32 {
        loop {
            if self.van < self.hay {
                let hay = self.hay;
                let Some((t, sigue)) = saca(self.que.tipo, self.entra.bytes(hay), self.van) else { self.van = hay; return -1 };
                o[..t.len()].copy_from_slice(t);
                self.van = sigue;
                return if t.is_empty() { -1 } else { t.len() as i32 };
            }
            if !self.pedido {
                if self.viene.pide(self.entra.fisica(), if self.que.tipo == TipoRed::Iphone { TRAMA + 2 } else { self.cabe() }).is_err() {
                    return 0;
                }
                self.pedido = true;
            }
            let Some(r) = self.viene.mira() else { return 0 };
            self.pedido = false;
            match r {
                Ok(0) => return 0,
                Ok(n) => (self.hay, self.van) = (n.min(CABE), 0),
                Err(_) => {
                    self.ap.reanuda(&self.viene);
                    return -1;
                }
            }
        }
    }
    fn hay_enlace(&mut self) -> bool {
        if self.que.tipo != TipoRed::Iphone {
            return true;
        }
        if ahora() - self.iphone.mirado > 2000 {
            self.iphone.mirado = ahora();
            let mut e = [0; 64];
            if self.ap.pide(Orden::nueva(0xC0, 0x45, 0, self.que.datos as u16), &mut e).is_ok() {
                let c = e[0] == 4;
                if c != self.iphone.comparte {
                    registro!("usb-red: iPhone {} (estado {:x})", if c { "comparte internet" } else { "sin compartir: activa Compartir internet y pulsa Confiar" }, e[0]);
                }
                self.iphone.comparte = c;
            }
        }
        self.iphone.comparte
    }
    /// Una orden RNDIS y su respuesta.
    fn rndis(&self, m: &Mensaje, r: &mut [u8; 1024]) -> Resultado<()> {
        let i = self.que.control as u16;
        self.ap.manda(Orden::nueva(0x21, 0, 0, i), m.bytes())?;
        for _ in 0..100 {
            r.fill(0);
            if self.ap.pide(Orden::nueva(0xA1, 1, 0, i), r).is_ok() && let Some(bien) = m.respondido(r) {
                return if bien { Ok(()) } else { Err(Fallo::Malo) };
            }
            msleep(10);
            if self.ap.ido() {
                return Err(Fallo::Ido);
            }
        }
        Err(Fallo::Tarde)
    }
    /// Pone en marcha el aparato. Devuelve su dirección, si la dice.
    fn prepara(&mut self) -> Resultado<Option<[u8; 6]>> {
        let mut r = Caja::nueva([0u8; 1024]);
        let (ap, q) = (&self.ap, &self.que);
        Ok(match q.tipo {
            TipoRed::Rndis => {
                self.rndis(&Mensaje::hola(1, self.cabe() as u32), &mut r)?;
                let mac = self.rndis(&Mensaje::mac(2), &mut r).ok().and_then(|_| mac_de(&r[..]));
                self.rndis(&Mensaje::abre(3), &mut r)?;
                mac
            }
            TipoRed::Iphone => {
                let _ = ap.manda(Orden::nueva(1, 11, q.alterna.max(1) as u16, q.datos as u16), &[]);
                let mut m = [0; 6];
                let n = ap.pide(Orden::nueva(0xC0, 0, 0, q.datos as u16), &mut m).unwrap_or(0);
                (n == 6 && m != [0; 6]).then_some(m)
            }
            TipoRed::Ecm => {
                let mac = if q.texto_mac != 0 { ap.descriptor(3, q.texto_mac, 0x0409, &mut r[..255]).ok().and_then(|n| mac_de_texto(&r[..n])) } else { None };
                if q.alterna != 0 {
                    let _ = ap.manda(Orden::nueva(1, 11, q.alterna as u16, q.datos as u16), &[]);
                }
                let _ = ap.manda(Orden::nueva(0x21, 0x43, 0x0E, q.control as u16), &[]); // que deje pasar lo nuestro y lo de todos
                mac
            }
        })
    }
}
impl Iphone {
    fn apunta(&mut self, r: Resultado<()>) {
        match r {
            Err(e) => {
                (self.fallos, self.ultimo) = (self.fallos + 1, Some(e));
                if self.acepta && !self.caido && self.caidas < 10 {
                    (self.caido, self.caidas) = (true, self.caidas + 1);
                    registro!("usb-red: el iPhone ha dejado de aceptar datos ({:?})", e);
                }
            }
            Ok(()) => {
                if core::mem::take(&mut self.caido) {
                    registro!("usb-red: el iPhone vuelve a aceptar datos");
                }
                if !core::mem::replace(&mut self.acepta, true) {
                    registro!("usb-red: el iPhone ya acepta datos (tras {} envios fallidos)", self.fallos);
                }
            }
        }
    }
}

// Lo que llama la red. SEGURIDAD de las cuatro: `n` es una tarjeta nuestra, que no se borra nunca, y los datos miden lo que se dice.
unsafe fn la_de<'a>(n: *const TarjetaRed) -> &'a Red { unsafe { &*(*n).mio.cast::<Red>() } }
unsafe extern "C" fn manda(n: *mut TarjetaRed, p: *const c_void, l: u32) -> i32 {
    let (r, t) = unsafe { (la_de(n), core::slice::from_raw_parts(p.cast::<u8>(), l as usize)) };
    if r.d.coge().as_mut().is_some_and(|d| !d.ap.ido() && d.manda(t).is_ok()) { 0 } else { -1 }
}
unsafe extern "C" fn recibe(n: *mut TarjetaRed, o: *mut c_void) -> i32 {
    let (r, o) = unsafe { (la_de(n), &mut *o.cast::<[u8; TRAMA]>()) };
    r.d.coge().as_mut().map_or(0, |d| if d.ap.ido() { 0 } else { d.recibe(o) })
}
unsafe extern "C" fn enlace(n: *mut TarjetaRed) -> i32 {
    unsafe { la_de(n) }.d.coge().as_mut().is_some_and(|d| !d.ap.ido() && d.hay_enlace()) as i32
}
unsafe extern "C" fn cuenta(n: *mut TarjetaRed) {
    if let Some(d) = unsafe { la_de(n) }.d.coge().as_mut() && d.que.tipo == TipoRed::Iphone {
        let i = &mut d.iphone;
        if let Some(e) = i.ultimo.filter(|_| i.fallos != i.dichos && !i.acepta) {
            i.dichos = i.fallos;
            registro!("usb-red: el iPhone no acepta datos: {} envios fallidos ({:?})", i.fallos, e);
        }
    }
}

pub fn llega(ap: &Comun<Aparato>, que: Donde, c: (Canal, Canal)) {
    registro!("usb-red: {:?} (interfaz {}/{})", que.tipo, que.control, que.datos);
    lanza(c"usb-red", Dentro { va: c.0, viene: c.1, sale: Dma::nueva(4096), entra: Dma::nueva(CABE), que, hay: 0, van: 0, pedido: false, iphone: Iphone::default(), ap: ap.clone() }, |mut d| {
        match d.prepara() {
            Ok(mac) => registra(d, mac),
            Err(e) => registro!("usb-red: no se pone en marcha ({:?})", e),
        }
    });
}
fn registra(d: Dentro, mac: Option<[u8; 6]>) {
    let t = rdtsc().to_le_bytes();
    let mac = mac.unwrap_or([2, 0x5A, t[0], t[1], t[2], t[3]]); // si no la dice, una inventada
    let tipo: &'static CStr = match d.que.tipo { TipoRed::Rndis => c"USB RNDIS", TipoRed::Ecm => c"USB Ethernet", TipoRed::Iphone => c"iPhone USB" };
    let ap = d.ap.clone();
    let r = Caja::nueva(Red { num: ap.num, ido: AtomicI32::new(0), d: Turno::nuevo(Some(d)) }).para_siempre();
    if !REDES.coge().iter_mut().find(|s| s.is_none()).is_some_and(|s| { *s = Some(r); true }) {
        return;
    }
    let n = Caja::nueva(TarjetaRed {
        nombre: *b"usb0\0\0\0\0", mac, mio: (&raw const *r).cast_mut().cast(), arriba: 0, tipo: tipo.as_ptr(), manda: Some(manda), recibe: Some(recibe), enlace: Some(enlace),
        cuenta: Some(cuenta), ido: r.ido.as_ptr(), cuentas: [0; 4],
    }).para_siempre();
    // SEGURIDAD: vive para siempre y está completa. Desde aquí es de la red, que lleva sus cuentas en ella.
    unsafe { c::net_register((&raw const *n).cast_mut()) };
    if ap.ido() {
        retira(ap.num);
    }
}
pub fn retira(num: u32) {
    let r = REDES.coge().iter_mut().find(|r| r.is_some_and(|r| r.num == num)).and_then(Option::take);
    if let Some(r) = r {
        r.ido.store(1, Release);
        drop(r.d.coge().take());
    }
}
