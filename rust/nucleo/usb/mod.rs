//! USB (sustituye a `kernel/{ehci,uhci,xhci,hid,usbnet,usbprn,imux}.c`). En C, cada controlador llevaba su copia de todo: discos,
//! teclados, impresoras, concentradores... Aquí cada uno hace solo lo suyo (`ehci`, `uhci`, `xhci`: puertos y transferencias) y lo
//! demás está una vez. Los protocolos, sin `unsafe` y con pruebas en el Mac, están en `rust/usb`.
//!
//! Cada controlador tiene un hilo que mira sus puertos, descubre lo que se enchufa y recoge lo que mandan teclados y ratones.
//! Al desenchufar algo, se marca como ido: todo lo que esté a medias con él termina enseguida con `Fallo::Ido`, y su memoria se
//! devuelve cuando lo suelta el último que lo usaba.
pub mod camara;
mod disco;
mod ehci;
mod impresora;
mod mux;
mod red;
pub mod serie;
mod tty;
mod uhci;
mod v4l;
mod xhci;

use crate::aparatos::{lanza, Caja, Comun, Dma};
use crate::cerrojo::{Cerrojo, Turno};
use crate::entrada::{ahora, entra, kbd_ledgen, kbd_leds};
use crate::pci;
use crate::registro;
use crate::tareas::{msleep, schedule};
use core::fmt::Write;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::*};
use ru_comun::Cadena;
use ru_usb::descriptores::{funciones, ojea, Clase, Punto};
use ru_usb::hid::{self, Hid};
use ru_usb::{video, Control, Fallo, Orden, Resultado};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
pub enum Velocidad { Baja, Plena, Alta, Super }
impl Velocidad {
    fn nombre(self) -> &'static str { match self { Velocidad::Baja => "baja", Velocidad::Plena => "plena", Velocidad::Alta => "alta", Velocidad::Super => "super" } }
}

/// Un controlador. Viven para siempre.
pub enum Mando { E(ehci::Ehci), U(uhci::Uhci), X(xhci::Xhci) }
/// Un canal abierto con un aparato: una transferencia cada vez. Al soltarlo, el controlador deja de usarlo.
pub enum Canal { E(ehci::Canal), U(uhci::Canal), X(xhci::Canal) }
/// Un canal por el que los paquetes van llegando solos, cada uno a su hora, como las imágenes de una cámara.
pub enum Flujo { E(ehci::Flujo), X(xhci::Flujo) }
impl Flujo {
    /// Empieza a recibir.
    pub fn anda(&mut self) -> Resultado<()> { match self { Flujo::E(f) => f.anda(), Flujo::X(f) => f.anda() } }
    /// Da, en orden, los paquetes que han llegado desde la última vez. `None`: aquí faltan. Hay que llamar más de 15 veces por segundo.
    pub fn recoge(&mut self, f: &mut dyn FnMut(Option<&[u8]>)) { match self { Flujo::E(x) => x.recoge(f), Flujo::X(x) => x.recoge(f) } }
}
/// Lo que hace cada tipo de controlador, con el que toque.
macro_rules! segun {
    ($t:ident, $v:expr, $x:ident => $e:expr) => { match $v { $t::E($x) => $e, $t::U($x) => $e, $t::X($x) => $e } };
}

/// Qué ha pasado en una toma del propio equipo. `Falla`: hay algo, pero no arranca.
pub enum Toma { Igual, Fuera, Falla, Entra(Velocidad) }
/// Quién traduce para un aparato lento detrás de un concentrador rápido: el concentrador y la toma de este.
type Traductor = Option<(Comun<Aparato>, u8)>;

/// Colas enganchadas una detrás de otra, como las recorre un controlador EHCI o UHCI. En los dos, lo primero de cada cola es el
/// enlace a la siguiente. Las que están enganchadas no se pueden liberar: aquí se guarda una parte de cada una.
pub struct Cola { cabeza: Dma, v: Caja<[Option<Comun<Dma>>; 256]>, n: usize }
impl Cola {
    fn nueva(cabeza: Dma) -> Cola { Cola { cabeza, v: Caja::nueva([const { None }; 256]), n: 0 } }
    fn n(&self) -> usize { self.n }
    fn cabeza(&self) -> u32 { self.cabeza.fisica() }
    fn anterior(&self, i: usize) -> &Dma { i.checked_sub(1).and_then(|i| self.v[i].as_deref()).unwrap_or(&self.cabeza) }
    /// La pone al final.
    fn mete(&mut self, q: &Comun<Dma>) -> Resultado<()> {
        if self.n == self.v.len() {
            return Err(Fallo::Malo);
        }
        let antes = self.anterior(self.n);
        q.pon32(0, antes.lee32(0));
        antes.pon32(0, q.fisica() | 2);
        self.v[self.n] = Some(q.clone());
        self.n += 1;
        Ok(())
    }
    /// La quita. El controlador puede estar todavía con ella: quien llama espera a que la suelte.
    fn saca(&mut self, q: &Comun<Dma>) {
        let Some(i) = self.v[..self.n].iter().position(|x| x.as_ref().is_some_and(|x| x.mismo(q))) else { return };
        self.anterior(i).pon32(0, q.lee32(0));
        self.v[i..self.n].rotate_left(1);
        self.n -= 1;
        self.v[self.n] = None;
    }
}

impl Mando {
    fn nombre(&self) -> &'static str { segun!(Mando, self, m => m.nombre()) }
    fn tomas(&self) -> usize { segun!(Mando, self, m => m.tomas()) }
    /// `sigue`: ya se sabe que hay algo; solo interesa si se ha ido.
    fn mira_toma(&self, i: usize, sigue: bool) -> Toma { segun!(Mando, self, m => m.mira_toma(i, sigue)) }
}
impl Canal {
    /// Empieza una transferencia de `n` bytes (como mucho `tope`) en esa memoria.
    pub fn pide(&self, fisica: u32, n: usize) -> Resultado<()> { segun!(Canal, self, c => c.pide(fisica, n)) }
    /// Empieza una orden de control: sus 8 bytes (también en `fis_orden`) y los datos, si los hay.
    fn pide_orden(&self, orden: &[u8; 8], fis_orden: u32, fis_datos: u32, n: usize) -> Resultado<()> {
        let entra = orden[0] & 0x80 != 0;
        match self {
            Canal::E(c) => c.pide_orden(entra, fis_orden, fis_datos, n),
            Canal::U(c) => c.pide_orden(entra, fis_orden, fis_datos, n),
            Canal::X(c) => c.pide_orden(orden, fis_datos, n),
        }
    }
    /// Cómo va: `None`, todavía no. Si ha terminado, cuántos bytes han pasado; el canal queda listo para otra.
    pub fn mira(&self) -> Option<Resultado<usize>> { segun!(Canal, self, c => c.mira()) }
    /// Deja la transferencia a medias.
    pub fn para(&self) { segun!(Canal, self, c => c.para()) }
    /// Lo más que puede mover de una vez desde esa dirección.
    pub fn tope(&self, fisica: u32) -> usize { segun!(Canal, self, c => c.tope(fisica)) }
    /// Empieza a contar los paquetes desde el principio (después de quitar una parada).
    fn recuenta(&self) { segun!(Canal, self, c => c.recuenta()) }
    pub fn punto(&self) -> Punto { segun!(Canal, self, c => c.punto()) }
}

struct Cero { canal: Canal, dma: Dma }
const ORDEN_EN: usize = 3840;

/// Algo enchufado.
pub struct Aparato {
    cero: Turno<Cero>,
    /// Lo que guarda de él un controlador USB 3. Después de `cero`: los canales se cierran antes.
    ranura: Option<xhci::Ranura>,
    mando: &'static Mando,
    /// Su dirección (en USB 3, su ranura).
    dir: AtomicU8,
    vel: Velocidad,
    tt: Traductor,
    /// En qué toma del equipo está el primer concentrador, y por qué tomas se llega.
    toma: u8, ruta: u32, hondo: u8,
    ido: AtomicBool,
    /// Distinto para cada cosa que se enchufa.
    pub num: u32,
    pub id: (u16, u16),
}
enum Datos<'a> { Nada, Van(&'a [u8]), Vienen(&'a mut [u8]) }

impl Aparato {
    pub fn ido(&self) -> bool { self.ido.load(Acquire) }
    /// De los que van a 12 Mbit/s o menos.
    pub fn lento(&self) -> bool { self.vel < Velocidad::Alta }
    fn direccion(&self) -> u8 { self.ranura.as_ref().map_or_else(|| self.dir.load(Relaxed), |r| r.direccion()) }
    fn orden(&self, o: Orden, d: Datos) -> Resultado<usize> {
        let c = self.cero.coge();
        let n = match &d { Datos::Nada => 0, Datos::Van(b) => b.len(), Datos::Vienen(b) => b.len() };
        if n > ORDEN_EN {
            return Err(Fallo::Malo);
        }
        if let Datos::Van(b) = &d {
            c.dma.mete(0, b);
        }
        let orden = o.bytes(n as u16);
        c.dma.mete(ORDEN_EN, &orden);
        c.canal.pide_orden(&orden, c.dma.fisica() + ORDEN_EN as u32, c.dma.fisica(), n)?;
        let hecho = self.espera(&c.canal, 2000)?.min(n);
        if let Datos::Vienen(b) = d {
            c.dma.saca(0, &mut b[..hecho]);
        }
        Ok(hecho)
    }
    pub fn manda(&self, o: Orden, d: &[u8]) -> Resultado<()> { self.orden(o, if d.is_empty() { Datos::Nada } else { Datos::Van(d) }).map(drop) }
    pub fn pide(&self, o: Orden, d: &mut [u8]) -> Resultado<usize> { self.orden(o, Datos::Vienen(d)) }
    /// Al enchufarlos, algunos no contestan a la primera.
    fn insiste<T>(&self, mut f: impl FnMut() -> Resultado<T>) -> Resultado<T> {
        let mut r = f();
        for _ in 0..2 {
            if r.is_ok() || self.ido() {
                break;
            }
            msleep(20);
            r = f();
        }
        r
    }
    /// Un descriptor: de qué clase, cuál y, en los textos, el idioma. Devuelve cuánto ha venido.
    pub fn descriptor(&self, clase: u8, cual: u8, idioma: u16, d: &mut [u8]) -> Resultado<usize> {
        self.insiste(|| self.pide(Orden::nueva(0x80, 6, (clase as u16) << 8 | cual as u16, idioma), d))
    }
    /// Uno de sus textos, en inglés, que es el idioma que tienen todos.
    pub fn texto<const N: usize>(&self, cual: u8, c: &mut Cadena<N>) {
        let mut t = [0; 128];
        if cual != 0 && let Ok(n) = self.descriptor(3, cual, 0x0409, &mut t) {
            for l in t[..n].chunks_exact(2).skip(1).filter_map(|c| char::from_u32(u16::from_le_bytes([c[0], c[1]]) as u32)).filter(|c| !c.is_control()) {
                let _ = c.write_char(l);
            }
        }
    }
    fn configuracion(&self, cual: u8, c: &mut [u8]) -> Resultado<usize> {
        if self.descriptor(2, cual, 0, &mut c[..9])? < 9 {
            return Err(Fallo::Malo);
        }
        let n = (u16::from_le_bytes([c[2], c[3]]) as usize).clamp(9, c.len());
        self.descriptor(2, cual, 0, &mut c[..n])
    }
    pub fn abre(&self, p: Punto) -> Resultado<Canal> {
        match self.mando {
            Mando::E(m) => m.abre(self.dir.load(Relaxed), self.vel, traduce(&self.tt), p).map(Canal::E),
            Mando::U(m) => m.abre(self.dir.load(Relaxed), self.vel, p).map(Canal::U),
            Mando::X(_) => self.ranura.as_ref().ok_or(Fallo::Malo)?.abre(self.vel, p).map(Canal::X),
        }
    }
    /// Reserva sitio en el cable para un canal continuo. Solo a alta velocidad: a los de 12 Mbit/s habría que hablarles de otra manera.
    pub fn continuo(&self, p: Punto, por_marco: usize) -> Resultado<Flujo> {
        match self.mando {
            _ if self.vel != Velocidad::Alta => Err(Fallo::Malo),
            Mando::E(m) => m.continuo(self.dir.load(Relaxed), p, por_marco).map(Flujo::E),
            Mando::U(_) => Err(Fallo::Malo),
            Mando::X(_) => self.ranura.as_ref().ok_or(Fallo::Malo)?.continuo(p, por_marco).map(Flujo::X),
        }
    }
    /// Espera a que termine lo pedido. Al principio sin dormirse, que un disco tarda poco; luego, dejando descansar al procesador.
    pub fn espera(&self, c: &Canal, ms: u64) -> Resultado<usize> {
        let t0 = ahora();
        loop {
            if let Some(r) = c.mira() {
                if r == Err(Fallo::Cable) {
                    self.limpia_traductor(c);
                }
                return r;
            }
            let van = ahora().saturating_sub(t0);
            if self.ido() || van > ms {
                c.para();
                self.limpia_traductor(c);
                return Err(if self.ido() { Fallo::Ido } else { Fallo::Tarde });
            }
            if van < 20 { schedule() } else { msleep(1) }
        }
    }
    /// Si algo con un aparato lento se queda a medias, el concentrador que le habla tiene que olvidarlo.
    fn limpia_traductor(&self, c: &Canal) {
        let p = c.punto();
        let tipo = match p.clase { Clase::Control => 0, Clase::Masiva => 2, _ => return };
        if let Some((hub, _)) = &self.tt && !self.ido() && !hub.ido() {
            let que = p.num as u16 | (self.direccion() as u16) << 4 | tipo << 11 | (p.entra as u16) << 15;
            let _ = hub.manda(Orden::nueva(0x23, 8, que, 1), &[]);
        }
    }
    /// Mueve `n` bytes por trozos. Si vienen y llega un trozo corto, es que no hay más.
    pub fn mueve(&self, c: &Canal, fisica: u32, n: usize, ms: u64) -> Resultado<usize> {
        let mut hecho = 0;
        loop {
            if self.ido() {
                return Err(Fallo::Ido);
            }
            let k = (n - hecho).min(c.tope(fisica + hecho as u32));
            c.pide(fisica + hecho as u32, k)?;
            let r = self.espera(c, ms)?;
            hecho += r;
            if r < k || hecho >= n {
                return Ok(hecho);
            }
        }
    }
    /// Quita la parada de un canal: el aparato ha dicho que no a algo y hay que empezar de nuevo.
    pub fn reanuda(&self, c: &Canal) {
        if !self.ido() {
            let _ = self.manda(Orden::nueva(2, 1, 0, c.punto().dir()), &[]);
            c.recuenta();
        }
    }
}
fn traduce(t: &Traductor) -> Option<(u8, u8)> { t.as_ref().map(|(h, t)| (h.dir.load(Relaxed), *t)) }
impl Drop for Aparato {
    fn drop(&mut self) {
        // deja libre su dirección
        match self.mando {
            Mando::E(m) => m.dirs.devuelve(self.dir.load(Relaxed)),
            Mando::U(m) => m.dirs.devuelve(self.dir.load(Relaxed)),
            Mando::X(_) => {}
        }
    }
}
impl Control for &Aparato {
    fn manda(&mut self, o: Orden, d: &[u8]) -> Resultado<()> { Aparato::manda(self, o, d) }
    fn pide(&mut self, o: Orden, d: &mut [u8]) -> Resultado<usize> { Aparato::pide(self, o, d) }
}

/// Las direcciones de un controlador, de la 1 a la 127.
pub struct Dirs(Cerrojo<(u128, u8)>);
impl Dirs {
    pub const fn nuevas() -> Dirs { Dirs(Cerrojo::nuevo((1, 0))) }
    /// La siguiente libre: así una recién soltada no se vuelve a dar enseguida.
    fn pide(&self) -> Option<u8> {
        let mut d = self.0.coge();
        let n = (1..=127).map(|k| ((d.1 as u32 + k - 1) % 127 + 1) as u8).find(|n| d.0 >> n & 1 == 0)?;
        (d.0, d.1) = (d.0 | 1 << n, n);
        Some(n)
    }
    fn devuelve(&self, n: u8) {
        if n != 0 {
            self.0.coge().0 &= !(1 << n);
        }
    }
}

// ------------------------------------------------------------------------------------------------ lo que hay enchufado
/// Un teclado, ratón o mando, con lo que ha pedido que le traigan.
struct Raton { canal: Canal, dma: Dma, n: usize, interfaz: u8, hid: Hid, luces: u32 }
impl Raton {
    fn arma(&self) { let _ = self.canal.pide(self.dma.fisica(), self.n); }
    fn mira(&mut self, ap: &Aparato) {
        let gen_ = kbd_ledgen.load(Relaxed);
        if self.hid.con_luces() && self.luces != gen_ {
            self.luces = gen_;
            let _ = ap.manda(Orden::nueva(0x21, 9, 0x200, self.interfaz as u16), &[kbd_leds.load(Relaxed)]);
        }
        let Some(r) = self.canal.mira() else { return };
        match r {
            Ok(n) => {
                let mut b = [0; 64];
                let b = &mut b[..n.min(64)];
                self.dma.saca(0, b);
                let quien = (ap.id.0 as u32) << 16 | ap.id.1 as u32;
                self.hid.informe(b, |s| entra(s, quien));
            }
            Err(Fallo::Parado) => ap.reanuda(&self.canal),
            Err(_) => {}
        }
        self.arma();
    }
}
/// `fallos`: cuántas veces no ha contestado lo que hay en cada toma. Con `VECES`, ya no se le molesta hasta que lo desenchufen.
struct Hub { tomas: u8, fallos: [u8; 16] }
const VECES: u8 = 3;
/// Un aparato con lo que solo toca el hilo de su controlador.
struct Puesto {
    ap: Comun<Aparato>,
    /// De quién cuelga: el puesto del concentrador (o ninguno) y la toma.
    padre: Option<u8>,
    toma: u8,
    ratones: [Option<Raton>; 4],
    hub: Option<Hub>,
    series: [Option<Comun<serie::Puerto>>; 4],
}
const PUESTOS: usize = 64;
struct Hilo { m: &'static Mando, p: [Option<Caja<Puesto>>; PUESTOS], fallos: [u8; 256] }

impl Hilo {
    fn vivo(&self, padre: Option<u8>, toma: u8) -> Option<usize> { self.p.iter().position(|p| p.as_ref().is_some_and(|p| p.padre == padre && p.toma == toma)) }

    /// Han enchufado algo en la toma `toma` de `padre`. `false`: no hay manera de entenderse con ello.
    fn llega(&mut self, padre: Option<u8>, toma: u8, vel: Velocidad) -> bool {
        let Some(sitio) = self.p.iter().position(|p| p.is_none()) else {
            registro!("usb: demasiados aparatos");
            return false;
        };
        let mut d = [0; 18];
        let hub = padre.and_then(|i| self.p[i as usize].as_ref()).map(|p| p.ap.clone());
        let ap = match self.estrena(hub, toma, vel, &mut d) {
            Ok(ap) => ap,
            Err(e) => {
                registro!("{}: no contesta lo enchufado en la toma {}{} ({:?}, velocidad {})", self.m.nombre(), toma, if padre.is_some() { " de un concentrador" } else { "" }, e, vel.nombre());
                return false;
            }
        };
        registro!("{}: {:04x}:{:04x} clase {} dir {} velocidad {} toma {}{}", self.m.nombre(), ap.id.0, ap.id.1, d[4], ap.dir.load(Relaxed), vel.nombre(), toma, if padre.is_some() { " de un concentrador" } else { "" });
        let mut p = Caja::nueva(Puesto { ap, padre, toma, ratones: [const { None }; 4], hub: None, series: [const { None }; 4] });
        if let Err(e) = configura(&mut p, &d) {
            registro!("{}: {:04x}:{:04x} no se deja configurar ({:?})", self.m.nombre(), p.ap.id.0, p.ap.id.1, e);
        }
        self.p[sitio] = Some(p);
        true
    }
    /// Le da una dirección y lee quién es.
    fn estrena(&self, hub: Option<Comun<Aparato>>, toma: u8, vel: Velocidad, d: &mut [u8; 18]) -> Resultado<Comun<Aparato>> {
        // a los lentos detrás de un concentrador rápido les habla él
        let tt: Traductor = hub.as_ref().filter(|_| vel < Velocidad::Alta).and_then(|h| if h.vel == Velocidad::Alta { Some((h.clone(), toma)) } else { h.tt.clone() });
        let (raiz, ruta, hondo) = hub.as_ref().map_or((toma, 0, 0), |h| (h.toma, h.ruta | (toma.min(15) as u32) << (h.hondo * 4).min(16), h.hondo + 1));
        if hondo > 5 {
            return Err(Fallo::Malo); // ni la norma deja colgar más concentradores seguidos
        }
        static CUENTA: AtomicU32 = AtomicU32::new(1);
        let mut paquete = if vel == Velocidad::Alta { 64 } else { 8 };
        let quien = traduce(&tt);
        let abre = |dir, paquete| match self.m {
            Mando::E(m) => m.abre(dir, vel, quien, Punto::cero(paquete)).map(Canal::E),
            Mando::U(m) => m.abre(dir, vel, Punto::cero(paquete)).map(Canal::U),
            Mando::X(_) => Err(Fallo::Malo),
        };
        let (canal, ranura, dir) = match self.m {
            Mando::X(m) => {
                let (r, c) = xhci::Ranura::nueva(m, vel, quien, raiz, ruta)?;
                let dir = r.num;
                (Canal::X(c), Some(r), dir)
            }
            _ => (abre(0, paquete)?, None, 0),
        };
        let mut ap = Aparato { cero: Turno::nuevo(Cero { canal, dma: Dma::nueva(4096) }), ranura, mando: self.m, dir: AtomicU8::new(dir), vel, tt, toma: raiz, ruta, hondo, ido: AtomicBool::new(false), num: CUENTA.fetch_add(1, Relaxed), id: (0, 0) };
        msleep(10);
        if ap.descriptor(1, 0, 0, &mut d[..8])? < 8 {
            return Err(Fallo::Malo);
        }
        match &ap.ranura {
            Some(r) => r.paquete_cero(if vel == Velocidad::Super { 1 << d[7].min(10) } else { d[7] as u16 })?,
            None => {
                if matches!(d[7], 8 | 16 | 32 | 64) { paquete = d[7] as u16 }
                let n = match self.m { Mando::E(m) => m.dirs.pide(), Mando::U(m) => m.dirs.pide(), Mando::X(_) => None }.ok_or(Fallo::Malo)?;
                ap.dir.store(n, Relaxed); // desde aquí, si algo falla, la devuelve `drop`
                ap.insiste(|| ap.manda(Orden::nueva(0, 5, n as u16, 0), &[]))?;
                msleep(10);
                let canal = abre(n, paquete)?;
                ap.cero.coge().canal = canal;
            }
        }
        if ap.descriptor(1, 0, 0, d)? < 18 {
            return Err(Fallo::Malo);
        }
        ap.id = (u16::from_le_bytes([d[8], d[9]]), u16::from_le_bytes([d[10], d[11]]));
        Ok(Comun::nuevo(ap))
    }

    /// Lo han desenchufado, y con él lo que colgaba.
    fn se_va(&mut self, i: usize) {
        let Some(p) = self.p[i].take() else { return };
        p.ap.ido.store(true, Release);
        for k in 0..PUESTOS {
            if self.p[k].as_ref().is_some_and(|h| h.padre == Some(i as u8)) {
                self.se_va(k);
            }
        }
        disco::retira(p.ap.num);
        red::retira(p.ap.num);
        mux::retira(p.ap.num);
        impresora::retira(p.ap.num);
        serie::retira(p.ap.num);
        camara::retira(p.ap.num);
        registro!("{}: {:04x}:{:04x} desenchufado", self.m.nombre(), p.ap.id.0, p.ap.id.1);
    }

    fn mira_tomas(&mut self) {
        for i in 0..self.m.tomas() {
            let hay = self.vivo(None, i as u8 + 1);
            match self.m.mira_toma(i, hay.is_some() || self.fallos[i] >= VECES) {
                Toma::Igual => {}
                Toma::Fuera => {
                    self.fallos[i] = 0;
                    if let Some(k) = hay { self.se_va(k) }
                }
                Toma::Entra(v) if self.llega(None, i as u8 + 1, v) => self.fallos[i] = 0,
                Toma::Entra(_) | Toma::Falla => self.fallos[i] += 1,
            }
        }
    }
    /// Mira las tomas de un concentrador.
    fn mira_hub(&mut self, i: usize) {
        let Some((ap, n)) = self.p[i].as_ref().and_then(|p| Some((p.ap.clone(), p.hub.as_ref()?.tomas))) else { return };
        let estado = |t: u8| { let mut s = [0; 4]; ap.pide(Orden::nueva(0xA3, 0, 0, t as u16), &mut s).and_then(|n| if n == 4 { Ok(u32::from_le_bytes(s)) } else { Err(Fallo::Malo) }) };
        let olvida = |t: u8, aviso: u16| { let _ = ap.manda(Orden::nueva(0x23, 1, aviso, t as u16), &[]); };
        for t in 1..=n {
            let Ok(mut e) = estado(t) else { return };
            for b in (0..8).filter(|b| e >> (16 + b) & 1 != 0) {
                olvida(t, 16 + b);
            }
            let (hay, mut hijo) = (e & 1 != 0, self.vivo(Some(i as u8), t));
            if let Some(k) = hijo && (!hay || e & 1 << 16 != 0) {
                self.se_va(k);
                hijo = None;
            }
            let falla = |p: &mut [Option<Caja<Puesto>>], n: Option<u8>| {
                let Some(f) = p[i].as_mut().and_then(|p| p.hub.as_mut()).map(|h| &mut h.fallos[t as usize]) else { return VECES };
                *f = n.unwrap_or(*f);
                *f
            };
            if !hay || e & 1 << 16 != 0 {
                falla(&mut self.p, Some(0));
            }
            let van = falla(&mut self.p, None);
            if !hay || hijo.is_some() || van >= VECES {
                continue;
            }
            falla(&mut self.p, Some(van + 1));
            msleep(100);
            let _ = ap.manda(Orden::nueva(0x23, 3, 4, t as u16), &[]); // reiniciar la toma
            let mut bien = false;
            for _ in 0..50 {
                msleep(10);
                match estado(t) { Ok(v) => e = v, Err(_) => return }
                if e & 1 << 20 != 0 {
                    bien = true;
                    break;
                }
            }
            for b in [20, 16] { olvida(t, b) }
            msleep(20);
            match estado(t) { Ok(v) => e = v, Err(_) => return }
            if !bien || e & 2 == 0 {
                registro!("{}: la toma {} de un concentrador no se enciende ({:x})", self.m.nombre(), t, e);
                continue;
            }
            let v = if ap.vel == Velocidad::Super { Velocidad::Super } else if e & 1 << 9 != 0 { Velocidad::Baja } else if e & 1 << 10 != 0 { Velocidad::Alta } else { Velocidad::Plena };
            if self.llega(Some(i as u8), t, v) {
                falla(&mut self.p, Some(0));
            }
        }
    }
    /// Quita la corriente medio segundo a la toma de la cámara de un X220 y se la vuelve a dar: es la 6 del concentrador de
    /// Intel de seis tomas (según coreboot). Solo si no hay nada en ella.
    fn toma_de_la_camara(&mut self) {
        for i in 0..PUESTOS {
            let Some(ap) = self.p[i].as_ref().filter(|p| p.ap.id == (0x8087, 0x0024) && p.hub.as_ref().is_some_and(|h| h.tomas == 6)).map(|p| p.ap.clone()) else { continue };
            if self.vivo(Some(i as u8), 6).is_some() {
                continue;
            }
            let _ = ap.manda(Orden::nueva(0x23, 1, 8, 6), &[]);
            msleep(100);
            estados(&ap, 6, "sin corriente en la 6");
            msleep(400);
            let _ = ap.manda(Orden::nueva(0x23, 3, 8, 6), &[]);
            msleep(200);
            estados(&ap, 6, "con corriente en la 6");
            if let Some(f) = self.p[i].as_mut().and_then(|p| p.hub.as_mut()).map(|h| &mut h.fallos[6]) { *f = 0 }
        }
    }
    fn anda(&mut self) -> ! {
        let (mut tomas, mut hubs, mut visto, mut pedida) = (0, 0, false, TOMA_CAMARA.load(Acquire));
        loop {
            if let Mando::X(m) = self.m {
                m.recoge();
            }
            for p in self.p.iter_mut().flatten() {
                let Puesto { ap, ratones, series, .. } = &mut **p;
                ratones.iter_mut().flatten().for_each(|r| r.mira(ap));
                series.iter().flatten().for_each(|s| s.mira());
            }
            let t = ahora();
            if t >= tomas {
                tomas = t + 100;
                self.mira_tomas();
            }
            if !visto && t >= 20_000 {
                visto = true; // y otra vez, cuando ya ha dado tiempo a que arranque lo de dentro
                for p in self.p.iter().flatten() {
                    if let Some(h) = &p.hub { estados(&p.ap, h.tomas, "a los 20 s") }
                }
            }
            let p = TOMA_CAMARA.load(Acquire);
            if p != pedida {
                pedida = p;
                self.toma_de_la_camara();
            }
            if t >= hubs {
                hubs = t + 300;
                for i in 0..PUESTOS {
                    if self.p[i].as_ref().is_some_and(|p| p.hub.is_some()) {
                        self.mira_hub(i);
                    }
                }
            }
            msleep(2);
        }
    }
}

/// Elige la configuración, abre los canales y pone en marcha cada función.
fn configura(p: &mut Puesto, d: &[u8; 18]) -> Resultado<()> {
    let ap = p.ap.clone();
    let mut c = Caja::nueva([0u8; ORDEN_EN]); // la de una cámara pasa de 1 KB
    // la primera, si tiene algo conocido; si no, la primera con red (iPhone y muchos adaptadores)
    let mut cual = 0;
    for k in 0..if d[17] > 1 { d[17].min(8) } else { 0 } {
        let Ok(n) = ap.configuracion(k, &mut c[..]) else { continue };
        let (conocido, red) = ojea(&c[..n]);
        if red {
            cual = k;
        }
        if red || k == 0 && conocido {
            break;
        }
    }
    if cual != 0 {
        registro!("usb: se usa la configuracion {} (red)", cual + 1);
    }
    let n = ap.configuracion(cual, &mut c[..])?;
    let f = funciones(&c[..n], ap.id, u16::from_le_bytes([d[12], d[13]]));

    let abre = |p: Punto| ap.abre(p).inspect_err(|e| registro!("usb: no se abre el canal {:x} ({:?})", p.dir(), e)).ok();
    let par = |p: &ru_usb::descriptores::Par| Some((abre(p.va)?, abre(p.viene)?));
    let ratones = { let mut r = [const { None }; 4]; f.hid.iter().zip(&mut r).for_each(|(h, r)| *r = abre(h.punto).map(|c| (*h, c))); r };
    let disco = f.disco.and_then(|d| Some((d, par(&d.par)?)));
    let impresora = f.impresora.and_then(|i| Some((i, abre(i.va)?)));
    let red = f.red.and_then(|r| Some((r, par(&r.par)?)));
    let mux = f.mux.as_ref().and_then(par);
    let series = { let mut s = [const { None }; 4]; f.series.iter().zip(&mut s).for_each(|(d, s)| *s = par(&d.par).map(|c| (*d, c))); s };

    ap.insiste(|| ap.manda(Orden::nueva(0, 9, f.valor as u16, 0), &[]))?;

    for (r, s) in ratones.into_iter().flatten().zip(&mut p.ratones) {
        *s = Some(raton(&ap, r.0, r.1));
    }
    if let Some((r, c)) = red { red::llega(&ap, r, c) }
    if let Some(c) = mux { mux::llega(&ap, c) }
    if let Some((i, c)) = impresora { impresora::llega(&ap, i, c) }
    if let Some((d, c)) = disco { disco::llega(&ap, d, c) }
    for (s, sitio) in series.into_iter().flatten().zip(&mut p.series) {
        *sitio = serie::llega(&ap, s.0, s.1, d[15]);
    }
    if let Some(v) = video::camara(&c[..n]) {
        if ap.vel == Velocidad::Alta { camara::llega(&ap, v, d[15]) } else { registro!("usb: camara {:04x}:{:04x} de velocidad {}: todavia no se puede usar", ap.id.0, ap.id.1, ap.vel.nombre()) }
    }
    if f.hub {
        p.hub = Some(hub(&ap)?);
    }
    Ok(())
}
fn raton(ap: &Aparato, h: ru_usb::descriptores::Hid, canal: Canal) -> Raton {
    let i = h.interfaz as u16;
    let mut hid = Hid::nuevo(h.basico);
    if h.basico {
        let _ = ap.manda(Orden::nueva(0x21, 0x0B, 0, i), &[]); // que hable como el teclado de siempre
    } else {
        let mut d = Caja::nueva([0u8; 1024]);
        let n = (h.informe_n as usize).min(1024);
        if n != 0 && let Ok(n) = ap.insiste(|| ap.pide(Orden::nueva(0x81, 6, 0x2200, i), &mut d[..n])) {
            hid.describe(&d[..n]);
        }
    }
    let _ = ap.manda(Orden::nueva(0x21, 0x0A, 0, i), &[]); // que solo avise cuando cambie algo
    let que = match hid.clase() { hid::Clase::Teclado => "teclado", hid::Clase::Mando => "mando", hid::Clase::Puntero => "puntero", hid::Clase::Otro => "otro" };
    // los paquetes que ocupa un informe, y ni uno más: con uno de sobra, se juntaría con el informe siguiente
    let paquete = h.punto.paquete.clamp(1, 1024) as usize;
    let n = hid.largo().clamp(1, 1024).next_multiple_of(paquete);
    registro!("usb: HID {}{}{} en {:04x}:{:04x} (informes de {}, paquetes de {})", que, if hid.exacto() { " de sitio exacto" } else { "" }, if hid.con_sonido() { " con teclas de volumen" } else { "" },
        ap.id.0, ap.id.1, n, h.punto.paquete);
    let r = Raton { canal, dma: Dma::nueva(n), n, interfaz: h.interfaz, hid, luces: 0 };
    r.arma();
    r
}
/// Sube cada vez que se pide quitar y dar corriente a la toma de la cámara de un X220; cada controlador mira si es suya.
static TOMA_CAMARA: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
extern "C" fn usb_toma_camara() { TOMA_CAMARA.fetch_add(1, AcqRel); }
fn hub(ap: &Aparato) -> Resultado<Hub> {
    let super_ = ap.vel == Velocidad::Super;
    if super_ {
        ap.manda(Orden::nueva(0x20, 12, ap.hondo as u16, 0), &[])?; // a qué altura está
    }
    let mut d = [0; 12];
    ap.insiste(|| ap.pide(Orden::nueva(0xA0, 6, if super_ { 0x2A00 } else { 0x2900 }, 0), &mut d))?;
    let tomas = d[2].min(15);
    if let Some(r) = &ap.ranura {
        r.es_hub(tomas, if ap.vel == Velocidad::Alta { d[3] >> 5 & 3 } else { 0 })?;
    }
    for t in 1..=tomas as u16 {
        let _ = ap.manda(Orden::nueva(0x23, 3, 8, t), &[]); // dar corriente
    }
    msleep((d[5] as u64 * 2).max(100));
    registro!("usb: concentrador {:04x}:{:04x} con {} tomas", ap.id.0, ap.id.1, tomas);
    estados(ap, tomas, "al dar corriente");
    Ok(Hub { tomas, fallos: [0; 16] })
}
/// Para el registro: cómo está cada toma de un concentrador. Bit 0, hay algo enchufado; 1, encendida; 8, con corriente;
/// 9 y 10, aparato lento o rápido; de 16 en adelante, lo que ha cambiado. Así se ve si una toma de dentro (la cámara del
/// X220) tiene corriente pero nada responde, o ni corriente.
fn estados(ap: &Aparato, tomas: u8, cuando: &str) {
    let n = tomas.min(15) as usize;
    let mut v = [0u32; 15];
    for (t, e) in v[..n].iter_mut().enumerate() {
        let mut s = [0; 4];
        *e = match ap.pide(Orden::nueva(0xA3, 0, 0, t as u16 + 1), &mut s) { Ok(4) => u32::from_le_bytes(s), _ => u32::MAX };
    }
    registro!("usb: concentrador {:04x}:{:04x} {}: tomas {:x?}", ap.id.0, ap.id.1, cuando, &v[..n]);
}

// ------------------------------------------------------------------------------------------------ arranque
fn echa_a_andar(m: Mando) {
    let m: &'static Mando = Caja::nueva(m).para_siempre();
    lanza(match m { Mando::E(_) => c"ehci", Mando::U(_) => c"uhci", Mando::X(_) => c"xhci" }, m, |m| {
        registro!("{}: listo, {} tomas (en Rust)", m.nombre(), m.tomas());
        Caja::nueva(Hilo { m, p: [const { None }; PUESTOS], fallos: [0; 256] }).anda()
    });
}
#[unsafe(no_mangle)]
extern "C" fn xhci_init() { pci::todos().iter().filter(|p| p.es(0x0C, 3, 0x30)).filter_map(xhci::arranca).for_each(|m| echa_a_andar(Mando::X(m))) }
#[unsafe(no_mangle)]
extern "C" fn ehci_init() { pci::todos().iter().filter(|p| p.es(0x0C, 3, 0x20)).filter_map(ehci::arranca).for_each(|m| echa_a_andar(Mando::E(m))) }
#[unsafe(no_mangle)]
extern "C" fn uhci_init() { pci::todos().iter().filter(|p| p.es(0x0C, 3, 0)).filter_map(uhci::arranca).for_each(|m| echa_a_andar(Mando::U(m))) }
