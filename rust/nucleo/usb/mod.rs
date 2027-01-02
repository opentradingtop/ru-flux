//! USB (sustituye a `kernel/{ehci,uhci,xhci,hid,usbnet,usbprn,imux}.c`). En C, cada controlador llevaba su copia de todo: discos,
//! teclados, impresoras, concentradores... Aquí cada uno hace solo lo suyo (`ehci`, `uhci`, `ohci`, `xhci`: puertos y transferencias) y lo
//! demás está una vez. Los protocolos, sin `unsafe` y con pruebas en el Mac, están en `rust/usb`.
//!
//! Cada controlador tiene dos hilos. Uno mira sus puertos y descubre lo que se enchufa; el otro solo recoge lo que mandan teclados, ratones
//! y puertos serie, para que sigan respondiendo mientras el primero espera a algo que no contesta.
//!
//! Lo que no contesta no se abandona: se prueba cada vez más de tarde en tarde (`Terco`). Lo de dentro de un portátil no se puede
//! desenchufar, y hay memorias que tardan segundos en despertarse.
//! Al desenchufar algo, se marca como ido: todo lo que esté a medias con él termina enseguida con `Fallo::Ido`, y su memoria se
//! devuelve cuando lo suelta el último que lo usaba.
pub mod camara;
mod disco;
mod ehci;
pub mod huella;
mod impresora;
mod mux;
mod ohci;
mod red;
pub mod serie;
mod tty;
mod uhci;
mod v4l;
mod xhci;

use crate::aparatos::{lanza, Caja, Comun, Dma};
use crate::cerrojo::{Cerrojo, Turno};
use crate::entrada::{self, ahora, entra, kbd_ledgen, kbd_leds};
use crate::pci;
use crate::registro;
use crate::tareas::{msleep, schedule};
use core::fmt::Write;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::*};
use ru_comun::Cadena;
use ru_usb::descriptores::{funciones, ojea, Clase, Punto};
use ru_usb::apple::{self, Teclas};
use ru_usb::hid::{self, Hid};
use ru_usb::{video, Control, Fallo, Orden, Resultado};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
pub enum Velocidad { Baja, Plena, Alta, Super }
impl Velocidad {
    fn nombre(self) -> &'static str { match self { Velocidad::Baja => "baja", Velocidad::Plena => "plena", Velocidad::Alta => "alta", Velocidad::Super => "super" } }
}

/// Un controlador. Viven para siempre.
pub enum Mando { E(ehci::Ehci), U(uhci::Uhci), O(ohci::Ohci), X(xhci::Xhci) }
/// Un canal abierto con un aparato: una transferencia cada vez. Al soltarlo, el controlador deja de usarlo.
pub enum Canal { E(ehci::Canal), U(uhci::Canal), O(ohci::Canal), X(xhci::Canal) }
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
    ($t:ident, $v:expr, $x:ident => $e:expr) => { match $v { $t::E($x) => $e, $t::U($x) => $e, $t::O($x) => $e, $t::X($x) => $e } };
}

/// Qué ha pasado en una toma del propio equipo. `Falla`: hay algo, pero no arranca.
pub enum Toma { Igual, Fuera, Falla, Entra(Velocidad) }
/// Quién traduce para un aparato lento detrás de un concentrador rápido: el concentrador y la toma de este.
type Traductor = Option<(Comun<Aparato>, u8)>;

/// Colas enganchadas una detrás de otra, como las recorren los controladores. En EHCI y UHCI, lo primero de cada cola es el enlace a la
/// siguiente, con una marca de que es una cola; en OHCI, el enlace (`lugar`) es lo último y va sin marca. Las que están enganchadas no se pueden liberar: aquí se guarda una parte de cada una.
pub struct Cola { cabeza: Dma, lugar: usize, marca: u32, v: Caja<[Option<Comun<Dma>>; 256]>, n: usize }
impl Cola {
    fn nueva(cabeza: Dma) -> Cola { Cola::en(cabeza, 0, 2) }
    fn en(cabeza: Dma, lugar: usize, marca: u32) -> Cola { Cola { cabeza, lugar, marca, v: Caja::nueva([const { None }; 256]), n: 0 } }
    fn cabeza(&self) -> u32 { self.cabeza.fisica() }
    fn anterior(&self, i: usize) -> &Dma { i.checked_sub(1).and_then(|i| self.v[i].as_deref()).unwrap_or(&self.cabeza) }
    /// Detrás de la última va esa otra cola. Solo cuando no hay ninguna todavía.
    fn sigue_en(&self, otra: &Cola) { self.cabeza.pon32(self.lugar, otra.cabeza() | self.marca) }
    /// La pone al final.
    fn mete(&mut self, q: &Comun<Dma>) -> Resultado<()> {
        if self.n == self.v.len() {
            return Err(Fallo::Malo);
        }
        let antes = self.anterior(self.n);
        q.pon32(self.lugar, antes.lee32(self.lugar));
        antes.pon32(self.lugar, q.fisica() | self.marca);
        self.v[self.n] = Some(q.clone());
        self.n += 1;
        Ok(())
    }
    /// La quita. El controlador puede estar todavía con ella: quien llama espera a que la suelte.
    fn saca(&mut self, q: &Comun<Dma>) {
        let Some(i) = self.v[..self.n].iter().position(|x| x.as_ref().is_some_and(|x| x.mismo(q))) else { return };
        self.anterior(i).pon32(self.lugar, q.lee32(self.lugar));
        self.v[i..self.n].rotate_left(1);
        self.n -= 1;
        self.v[self.n] = None;
    }
}
/// Las colas de los canales que avisan (teclados, ratones, concentradores), repartidas para que a cada aparato se le pregunte cada tantos
/// milisegundos como ha pedido, y no más: preguntando a todos en cada milisegundo, hay equipos en los que algunos no llegan a contestar.
/// Es un árbol: ocho ramas, una por milisegundo, que se juntan en cuatro, en dos y en una, que se recorre siempre.
pub struct Arbol { colas: Caja<[Cola; 15]> }
impl Arbol {
    fn nuevo(mut cabeza: impl FnMut() -> Cola) -> Arbol {
        let colas = Caja::nueva(core::array::from_fn::<Cola, 15, _>(|_| cabeza()));
        (1..15).for_each(|i| colas[i].sigue_en(&colas[(i - 1) / 2]));
        Arbol { colas }
    }
    /// Por dónde se empieza en ese milisegundo. Las ramas que se juntan son las que distan cuatro, y luego dos.
    fn por_donde(&self, marco: usize) -> u32 { self.colas[7 + [0, 4, 2, 6, 1, 5, 3, 7][marco % 8]].cabeza() }
    /// La pone donde se la mire cada `cada` milisegundos, o algo antes, y dice en cuál.
    fn mete(&mut self, q: &Comun<Dma>, cada: usize) -> Resultado<usize> {
        let nivel = match cada { 0 | 1 => 0..1, 2 | 3 => 1..3, 4..8 => 3..7, _ => 7..15 };
        let r = nivel.min_by_key(|i| self.colas[*i].n).ok_or(Fallo::Malo)?;
        self.repone(r, q).map(|_| r)
    }
    fn repone(&mut self, r: usize, q: &Comun<Dma>) -> Resultado<()> { self.colas[r].mete(q) }
    fn saca(&mut self, r: usize, q: &Comun<Dma>) { self.colas[r].saca(q) }
}

impl Mando {
    fn nombre(&self) -> &'static str { segun!(Mando, self, m => m.nombre()) }
    fn tomas(&self) -> usize { segun!(Mando, self, m => m.tomas()) }
    /// `sigue`: ya se sabe que hay algo; solo interesa si se ha ido.
    fn mira_toma(&self, i: usize, sigue: bool) -> Toma { segun!(Mando, self, m => m.mira_toma(i, sigue)) }
    /// Vuelve a reiniciar lo que hay en una toma, que ya ha contestado algo. `false`: aquí no se puede.
    fn reinicia(&self, i: usize) -> bool { match self { Mando::E(m) => m.reinicia(i), Mando::O(m) => m.reinicia(i), Mando::X(m) => m.reinicia(i), _ => return false }; true }
    /// Apaga una toma con algo que no ha contestado. Encendida, eso seguiría atendiendo a la dirección 0, que es por la que se saluda a todo
    /// lo que llega: al despertarse contestaría a la vez que lo siguiente que se enchufara.
    fn apaga(&self, i: usize) { segun!(Mando, self, m => m.apaga(i)) }
    /// Lo de esa toma no contesta por mucho que se le reinicie: se le quita la corriente un momento. Si lo lleva un controlador USB 1, a
    /// veces es que el USB 2 se lo cedió antes de tiempo, con el aparato todavía medio dormido: que empiece él otra vez.
    fn remedia(&self, i: usize) {
        let sitio = match self {
            Mando::E(m) => return m.corta(i),
            Mando::O(m) => m.sitio,
            Mando::U(m) => m.sitio,
            Mando::X(m) => return m.corta(i),
        };
        if let Some((e, t)) = jefe(sitio, i) { e.reclama(t) }
    }
    fn estado(&self, i: usize) -> u32 { segun!(Mando, self, m => m.estado(i)) }
    /// Lo que apuntó el controlador en la última transferencia que salió mal: para el registro.
    fn ultimo(&self) -> u32 { match self { Mando::E(m) => m.ultimo.load(Relaxed), Mando::O(m) => m.ultimo.load(Relaxed), Mando::X(m) => m.ultimo.load(Relaxed), _ => 0 } }
    fn estados(&self, cuando: &str) {
        let (mut v, n) = ([0u32; 16], self.tomas().min(16));
        v[..n].iter_mut().enumerate().for_each(|(i, e)| *e = self.estado(i));
        registro!("{}: {}: tomas {:x?}", self.nombre(), cuando, &v[..n]);
    }
}
static JEFES: Turno<[Option<&'static ehci::Ehci>; 4]> = Turno::nuevo([None; 4]);
/// El controlador USB 2 del que es compañero el USB 1 que está en ese sitio, y cuál de sus tomas es la `i`. Van repartidas por orden, tantas
/// a cada compañero.
fn jefe(sitio: (u32, u32, u32), i: usize) -> Option<(&'static ehci::Ehci, usize)> {
    let antes = pci::todos().iter().filter(|p| (p.es(0x0C, 3, 0) || p.es(0x0C, 3, 0x10)) && { let s = p.sitio(); (s.0, s.1) == (sitio.0, sitio.1) && s.2 < sitio.2 }).count();
    let e = JEFES.coge().iter().flatten().find(|e| (e.sitio.0, e.sitio.1) == (sitio.0, sitio.1)).copied()?;
    let t = antes * e.a_cada_uno + i;
    (i < e.a_cada_uno && t < e.tomas()).then_some((e, t))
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
            Canal::O(c) => c.pide_orden(entra, fis_orden, fis_datos, n),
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
    /// Ver `ohci::Canal::refresca`.
    fn refresca(&self) -> bool { match self { Canal::O(c) => c.refresca(), _ => false } }
    /// Cómo está por dentro, para el registro.
    pub fn retrato(&self) -> [u32; 8] { match self { Canal::E(c) => c.retrato(), Canal::O(c) => c.retrato(), _ => [0; 8] } }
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
    /// Sigue enchufado, pero ya no contesta: hay que empezar otra vez con él.
    perdido: AtomicBool,
    /// Se ha visto que por sus canales no llega lo que tendría que llegar: qué remedio toca (`Raton::remedia`). 0: ninguno.
    mudo: AtomicU8,
    /// Distinto para cada cosa que se enchufa.
    pub num: u32,
    pub id: (u16, u16),
}
enum Datos<'a> { Nada, Van(&'a [u8]), Vienen(&'a mut [u8]) }

impl Aparato {
    pub fn ido(&self) -> bool { self.ido.load(Acquire) }
    pub fn perdido(&self) -> bool { self.perdido.load(Acquire) }
    pub fn pierde(&self) {
        if !self.ido() && !self.perdido.swap(true, AcqRel) {
            registro!("{}: {:04x}:{:04x} ha dejado de contestar: se empieza otra vez con el ({:x})", self.mando.nombre(), self.id.0, self.id.1, self.mando.ultimo());
        }
    }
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
            Mando::O(m) => m.abre(self.dir.load(Relaxed), self.vel, p).map(Canal::O),
            Mando::X(_) => self.ranura.as_ref().ok_or(Fallo::Malo)?.abre(self.vel, p).map(Canal::X),
        }
    }
    /// Reserva sitio en el cable para un canal continuo. Solo a alta velocidad: a los de 12 Mbit/s habría que hablarles de otra manera.
    pub fn continuo(&self, p: Punto, por_marco: usize) -> Resultado<Flujo> {
        match self.mando {
            _ if self.vel != Velocidad::Alta => Err(Fallo::Malo),
            Mando::E(m) => m.continuo(self.dir.load(Relaxed), p, por_marco).map(Flujo::E),
            Mando::U(_) | Mando::O(_) => Err(Fallo::Malo),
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
            Mando::O(m) => m.dirs.devuelve(self.dir.load(Relaxed)),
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
/// `mal`: desde cuándo solo da errores.
/// `propio`: es el teclado o el panel de un MacBook, que no se puede cambiar por otro.
struct Raton { canal: Canal, dma: Dma, n: usize, interfaz: u8, hid: Hid, luces: u32, apple: Apple, mal: Option<u64>, propio: bool, cuenta: Cuenta, sondeo: Sondeo, remedio: u8, espera: bool, refrescado: u64 }
/// Lo que ha llegado por su canal: cuántos informes, cuántos con algo dentro (al soltar la última tecla, el informe va en blanco), cuántos
/// errores, y cuándo ha sido el último con algo. `dichos`: de cuántos se ha apuntado cómo son, en blanco y con algo.
#[derive(Default)]
struct Cuenta { informes: u32, llenos: u32, fallos: u32, ultimo: u64, dichos: [u8; 2], apuntado: u32 }
/// Si en `PACIENCIA` ms no llega ninguna tecla por el canal de un teclado de Apple, se le pregunta de vez en cuando cuáles tiene pulsadas. Si
/// primero dice que ninguna (`limpio`) y luego, dos veces seguidas, que hay alguna, es que el canal no va, y se le pregunta siempre así
/// (`siempre`) hasta que vuelva. En el de 2009 no hace falta: es por si en otro sí.
/// `vista`: los informes que habían llegado cuando se ha visto la primera vez.
#[derive(Default)]
struct Sondeo { cuando: u64, fallos: u8, limpio: bool, vista: Option<u32>, siempre: bool, antes: [u8; 16], remediado: u64 }
const PACIENCIA: u64 = 20_000;
/// Lo que tienen de particular los de los MacBook.
enum Apple { No, Teclado(Teclas), Panel(Panel) }
/// `cuenta`: el panel está puesto para que diga dónde están los dedos; si no, es un ratón. Lo cambia la primera de sus interfaces, y las
/// dos miran cuándo llegó el último paquete con dedos: mientras llegan, lo que diga como ratón no cuenta.
/// Hasta que alguien entra es un ratón, como al encender el equipo, y luego cuenta los dedos. Si contándolos no llega nada en 20 segundos,
/// vuelve a ser un ratón hasta que se mueva: quien no sabe contarlos, al menos mueve el puntero.
/// `prueba`: cuántas veces se le ha vuelto a pedir. `desde`: cuándo ha sido la última. `movido`: lo que había mandado hasta ahí.
/// `repuesto`: cuántas veces se le ha repetido desde que está callado, y `total`, para el registro. `vuelve`: ha vuelto a hablar justo al
/// repetírselo (`puesto`), así que se calla de verdad. `cambios`: los que se han apuntado.
struct Panel { p: apple::Panel, manda: bool, visto: bool, cuenta: bool, prueba: u8, reposa: bool, desde: u64, movido: u32, repuesto: u8, total: u32, puesto: u64, vuelve: u32, cambios: u8 }
/// Lo que ha mandado el panel como ratón.
static COMO_RATON: AtomicU32 = AtomicU32::new(0);
static HUBO_DEDOS: AtomicU32 = AtomicU32::new(0);
static BOTON_APARTE: AtomicBool = AtomicBool::new(false);
/// Contar los dedos deja mudo al aparato: que se quede como un ratón.
static SOLO_RATON: AtomicBool = AtomicBool::new(false);
impl Panel {
    /// Le pone el modo. Siempre se parte del de ratón: si no, algunos no hacen caso. Devuelve lo que tenía antes y lo que tiene después.
    fn pon(ap: &Aparato, c: &apple::Cambio, dedos: bool) -> Resultado<([u8; 8], [u8; 8])> {
        let lee = || {
            let mut b = [0u8; 8];
            // con un trozo de menos, al devolvérselo se le cambiaría lo que no se debe
            ap.insiste(|| ap.pide(c.lee, &mut b[..c.n]).and_then(|n| if n == c.n { Ok(()) } else { Err(Fallo::Malo) })).map(|_| b)
        };
        let antes = lee()?;
        let mut b = antes;
        b[c.cual] = c.raton;
        if dedos || antes[c.cual] != c.raton { ap.manda(c.escribe, &b[..c.n])? }
        if dedos {
            msleep(20);
            b[c.cual] = c.dedos;
            ap.manda(c.escribe, &b[..c.n])?;
        }
        Ok((antes, lee().unwrap_or([0xEE; 8])))
    }
    /// Pone el panel como toca. Tarda: la primera vez hay que darle un cuarto de segundo para que esté listo.
    /// `ultimo`: cuándo llegó lo último con dedos. `vela`: es de los que se callan solos, y hay que estar encima.
    fn ponte(&mut self, ap: &Aparato, ultimo: u64, vela: bool) {
        if !self.manda {
            return;
        }
        let t = ahora();
        let Some(c) = self.p.cambio() else {
            if !core::mem::replace(&mut self.visto, true) { registro!("usb: panel de Apple {:04x}: cuenta los dedos siempre", ap.id.1) }
            return;
        };
        let quiere = entrada::quiere_gestos() && unsafe { crate::c::sess_modo() } != 0 && !SOLO_RATON.load(Relaxed) && !self.reposo(ap, t, ultimo, vela);
        if !self.visto || quiere != self.cuenta {
            if !core::mem::replace(&mut self.visto, true) { msleep(250) }
            self.cuenta = quiere;
            let r = Panel::pon(ap, &c, quiere);
            if self.cambios < 12 { registro!("usb: panel de Apple {:04x}: {} ({:x?})", ap.id.1, if quiere { "cuenta los dedos" } else { "como un raton" }, r) }
            self.cambios = self.cambios.saturating_add(1);
            (self.desde, self.repuesto) = (ahora(), 0);
        } else if vela && quiere {
            // callado un rato: puede que no haya nadie tocándolo, o puede que se haya quedado sin voz. Se le repite, que no hace daño
            let callado = t.saturating_sub(ultimo.max(self.desde));
            if callado < 3000 { self.repuesto = 0 }
            if callado > if self.vuelve != 0 { 3000 } else { 4000 } + self.repuesto as u64 * 8000 {
                self.repuesto = self.repuesto.saturating_add(1);
                self.total += 1;
                let r = Panel::pon(ap, &c, true);
                self.puesto = ahora();
                match r {
                    Ok((antes, _)) if antes[c.cual] == c.dedos => {}
                    r => if self.total < 20 { registro!("usb: panel de Apple {:04x}: habia dejado de contar los dedos ({:x?})", ap.id.1, r) }
                }
            }
        }
    }
    /// Si tiene que hacer de ratón porque contando los dedos no dice nada.
    fn reposo(&mut self, ap: &Aparato, t: u64, ultimo: u64, vela: bool) -> bool {
        const VECES: u8 = 4;
        let movido = COMO_RATON.load(Relaxed);
        if self.reposa {
            if movido != self.movido && self.prueba < VECES {
                self.prueba += 1;
                self.reposa = false;
            }
            return self.reposa;
        }
        let ha_dicho = ultimo > self.desde;
        if ha_dicho { self.prueba = 0 }
        // quieto un minuto no quiere decir que no funcione, salvo que ya se haya callado antes; y de ratón, el primer toque se pierde
        let espera = if self.prueba != 0 { 1000 } else if ha_dicho && self.vuelve == 0 { 60_000 } else { 20_000 };
        if self.cuenta && (vela || !ha_dicho) && t > ultimo.max(self.desde) + espera {
            (self.reposa, self.movido) = (true, movido);
            if self.prueba == VECES { registro!("usb: panel de Apple {:04x}: se le ha tocado y no dice nada de los dedos; se queda como un raton", ap.id.1) }
        }
        self.reposa
    }
    /// Si el paquete es de este panel, lo atiende. Si no, será el de un ratón normal.
    fn mira(&self, b: &[u8]) -> bool {
        let t = ahora() as u32;
        if let Some(m) = self.p.marco(b) {
            HUBO_DEDOS.store(t.max(1), Relaxed);
            if entrada::quiere_gestos() {
                entrada::dedos_apple(&m.dedos[..m.n], m.hundido.unwrap_or_else(|| BOTON_APARTE.load(Relaxed)));
            }
            return entrada::quiere_gestos();
        }
        if self.p.tipo == apple::Tipo::Uno && b.len() == 4 && entrada::quiere_gestos() {
            BOTON_APARTE.store(b[1] != 0, Relaxed); // en los primeros, el botón viene aparte
        }
        let hubo = HUBO_DEDOS.load(Relaxed);
        entrada::quiere_gestos() && hubo != 0 && t.wrapping_sub(hubo) < 1500
    }
    /// Si el paquete dice algo: un dedo, un clic, o que se ha movido.
    fn lleno(&self, b: &[u8]) -> bool {
        match self.p.marco(b) {
            Some(m) => m.n != 0 || m.hundido == Some(true),
            None => !self.manda && b.iter().skip(1).any(|b| *b != 0), // lo primero es de qué clase es
        }
    }
}
/// Los remedios para un aparato que no avisa, del más suave al más fuerte. Se pasa al siguiente si con una tecla nueva sigue sin avisar.
const DE_NUEVO: u8 = 1;
const OTRA_LISTA: u8 = 2;
const SIN_DEDOS: u8 = 3;
/// Y si sin contar los dedos tampoco avisa, no era eso: que los vuelva a contar.
const NO_ERA_ESO: u8 = 4;
impl Raton {
    fn arma(&self) { let _ = self.canal.pide(self.dma.fisica(), self.n); }
    /// Los USB 1.1 de NVIDIA de los MacBook de 2009 y 2010: su teclado y su panel se callan sin dar ningún error.
    fn vela(&self, ap: &Aparato) -> bool { self.propio && matches!(ap.mando, Mando::O(_)) }
    fn mira(&mut self, ap: &Aparato) {
        let gen_ = kbd_ledgen.load(Relaxed);
        if self.hid.con_luces() && self.luces != gen_ {
            self.luces = gen_;
            // en el PS/2 van Despl, Num, Mayús; en el USB, Num, Mayús, Despl
            let l = kbd_leds.load(Relaxed);
            let luces = l >> 1 & 3 | (l & 1) << 2;
            // los de los MacBook solo tienen la de mayúsculas: de las otras, ni palabra
            let b = [self.hid.numero_luces(), if self.propio { luces & 2 } else { luces }];
            let _ = ap.manda(Orden::nueva(0x21, 9, 0x200 | b[0] as u16, self.interfaz as u16), if b[0] != 0 { &b } else { &b[1..] });
        }
        let vela = self.vela(ap);
        match &mut self.apple {
            Apple::Panel(p) => p.ponte(ap, self.cuenta.ultimo, vela),
            Apple::Teclado(_) if self.cuenta.llenos == 0 => self.sondea(ap),
            _ => {}
        }
        let toca = ap.mudo.load(Relaxed);
        if self.remedio < toca {
            self.remedio = toca;
            self.remedia(ap);
        }
        let Some(r) = self.canal.mira() else {
            let t = ahora();
            if vela && t > self.cuenta.ultimo.max(self.refrescado) + 5000 {
                self.refrescado = t;
                if self.canal.refresca() { self.arma() }
            }
            return;
        };
        match (r, self.mal) {
            (Ok(_), _) => self.mal = None,
            (_, None) => self.mal = Some(ahora()),
            (_, Some(t)) if ahora() > t + 1500 => ap.pierde(),
            _ => {}
        }
        match r {
            Ok(n) => {
                let mut b = [0; apple::PAQUETE];
                let b = &mut b[..n.min(apple::PAQUETE)];
                self.dma.saca(0, b);
                if n != 0 { self.apunta(ap, b) }
                self.informe(ap, b);
            }
            Err(e) => {
                self.cuenta.fallos += 1;
                if self.propio && self.cuenta.fallos <= 5 { registro!("usb: {:04x}:{:04x} canal {:x}: fallo {:?} ({:x})", ap.id.0, ap.id.1, self.canal.punto().dir(), e, ap.mando.ultimo()) }
                if e == Fallo::Parado { ap.reanuda(&self.canal) }
            }
        }
        self.arma();
    }
    /// Lleva la cuenta de lo que llega por el canal.
    fn apunta(&mut self, ap: &Aparato, b: &[u8]) {
        let (dir, teclado) = (self.canal.punto().dir(), matches!(self.apple, Apple::Teclado(_)));
        let lleno = match &self.apple { Apple::Panel(p) => p.lleno(b), _ => self.hid.dice_algo(b) };
        let c = &mut self.cuenta;
        c.informes = c.informes.saturating_add(1);
        if lleno && core::mem::take(&mut self.espera) { registro!("usb: {:04x}:{:04x} canal {:x}: ya avisa", ap.id.0, ap.id.1, dir) }
        if self.propio && c.dichos[lleno as usize] < 2 {
            c.dichos[lleno as usize] += 1;
            // del teclado, su número y en qué sitios hay algo: qué tecla es no se apunta, que puede ser el PIN
            let (mut l, dicen) = (Cadena::<80>::nueva(), if teclado { (self.hid.numero() != 0) as usize } else { 32 });
            b.iter().take(32).enumerate().for_each(|(i, b)| { let _ = if i < dicen { write!(l, "{b:02x}") } else { l.write_str(if *b != 0 { "x" } else { "." }) }; });
            registro!("usb: {:04x}:{:04x} canal {:x}: informe de {}: {}", ap.id.0, ap.id.1, dir, b.len(), l.texto());
        }
        if !lleno {
            return;
        }
        c.llenos = c.llenos.saturating_add(1);
        let antes = core::mem::replace(&mut c.ultimo, ahora());
        self.sondeo.siempre = false;
        match &mut self.apple {
            Apple::Panel(p) if !p.manda => { COMO_RATON.fetch_add(1, Relaxed); }
            // con un dedo puesto, lo dice en cuanto se le repite
            Apple::Panel(p) if p.puesto > antes && c.ultimo < p.puesto + 150 => p.vuelve += 1,
            _ => {}
        }
    }
    /// Que un canal del que no llega nada empiece de nuevo. El segundo remedio es, en el USB 1, preguntarle por la lista de los discos: en el
    /// cable es lo mismo, y es otro camino dentro del controlador. El tercero, dejar el panel de ratón.
    fn remedia(&mut self, ap: &Aparato) {
        let dir = self.canal.punto().dir();
        if self.remedio >= SIN_DEDOS {
            let sin = self.remedio == SIN_DEDOS;
            if matches!(&self.apple, Apple::Panel(p) if p.manda) && SOLO_RATON.swap(sin, Relaxed) != sin {
                registro!("usb: {:04x}:{:04x}: {}", ap.id.0, ap.id.1, if sin { "se prueba sin contar los dedos" } else { "no era por contar los dedos" });
            }
            self.espera = true;
        } else if self.cuenta.llenos != 0 && ahora() < self.cuenta.ultimo + 10_000 {
            // este sí que avisa: no se toca
        } else if self.remedio == OTRA_LISTA {
            self.cambia_lista(ap, Clase::Masiva);
        } else {
            registro!("usb: {:04x}:{:04x} canal {:x}: se empieza de nuevo", ap.id.0, ap.id.1, dir);
            self.canal.para();
            ap.reanuda(&self.canal);
            self.espera = true;
            self.arma();
        }
    }
    fn cambia_lista(&mut self, ap: &Aparato, clase: Clase) {
        let punto = self.canal.punto();
        if punto.clase == clase || !matches!(ap.mando, Mando::O(_)) {
            return;
        }
        self.canal.para();
        if let Ok(c) = ap.abre(Punto { clase, ..punto }) {
            self.canal = c;
            registro!("usb: {:04x}:{:04x} canal {:x}: se prueba por {}", ap.id.0, ap.id.1, punto.dir(), if clase == Clase::Aviso { "su lista" } else { "la otra lista" });
        }
        ap.reanuda(&self.canal);
        self.espera = true;
        self.arma();
    }
    fn informe(&mut self, ap: &Aparato, b: &[u8]) {
        let quien = (ap.id.0 as u32) << 16 | ap.id.1 as u32;
        match &mut self.apple {
            Apple::Panel(p) if p.mira(b) => {}
            Apple::Teclado(t) => {
                let g = entrada::teclado_apple();
                self.hid.informe(b, |s| t.pasa(s, g, &mut |s| entra(s, quien)));
            }
            _ => self.hid.informe(b, |s| entra(s, quien)),
        }
    }
    fn sondea(&mut self, ap: &Aparato) {
        if ahora() < self.sondeo.cuando {
            return;
        }
        let mut b = [0; 16];
        let (largo, numero) = (self.n.min(16), self.hid.numero());
        let r = ap.pide(Orden::nueva(0xA1, 1, 0x0100 | numero as u16, self.interfaz as u16), &mut b[..largo]);
        // sin su número delante, no es su informe
        let r = r.and_then(|n| if numero == 0 || n != 0 && b[0] == numero { Ok(n) } else { Err(Fallo::Malo) });
        let (t, llegados, s) = (ahora(), self.cuenta.informes, &mut self.sondeo);
        s.cuando = t + if s.siempre { 10 } else { 100 };
        let Ok(n) = r else {
            s.fallos = s.fallos.saturating_add(1);
            if s.fallos == 3 { registro!("usb: {:04x}:{:04x} no dice que teclas tiene pulsadas ({:?})", ap.id.0, ap.id.1, r) }
            if s.fallos >= 3 {
                s.cuando = if self.propio { t + 10_000 } else { u64::MAX };
                // que no se quede una tecla pulsada
                if s.siempre && core::mem::take(&mut s.antes) != [0; 16] {
                    b = [0; 16];
                    b[0] = numero;
                    self.informe(ap, &b[..largo]);
                }
            }
            return;
        };
        s.fallos = 0;
        let hay = self.hid.dice_algo(&b[..n]);
        if !s.siempre {
            if !hay || !s.limpio {
                (s.vista, s.limpio) = (None, !hay);
                return;
            }
            if s.vista != Some(llegados) {
                s.vista = Some(llegados);
                s.cuando = t + 40;
                return;
            }
            (s.siempre, s.vista, s.antes, s.remediado) = (true, None, [0; 16], t);
            registro!("usb: el teclado {:04x}:{:04x} no avisa por su canal: se le pregunta ({} informes; {:x?})", ap.id.0, ap.id.1, llegados, self.canal.retrato());
            if let Mando::O(m) = ap.mando { registro!("{}: por dentro {:x?}", m.nombre(), m.retrato()) }
        }
        let s = &mut self.sondeo;
        if s.antes != b {
            s.antes = b;
            if hay && t > s.remediado + 1000 {
                s.remediado = t;
                let toca = ap.mudo.load(Relaxed);
                if toca < NO_ERA_ESO { ap.mudo.store(toca + 1, Relaxed) }
            }
            self.informe(ap, &b[..n]);
        }
    }
    /// Para el registro.
    fn cuentas(&self, l: &mut impl core::fmt::Write) {
        let c = &self.cuenta;
        let _ = write!(l, " {:x}: {} informes ({} con algo), {} fallos, hace {} ms;", self.canal.punto().dir(), c.informes, c.llenos, c.fallos, ahora().saturating_sub(c.ultimo));
        if let Apple::Panel(Panel { manda: true, total, vuelve, .. }) = &self.apple { let _ = write!(l, " {total} repeticiones, {vuelve} con efecto;"); }
    }
}
/// Lo que hay enchufado en una toma y no contesta: cuántas veces van, cuándo se vuelve a probar y desde cuándo no hay nada.
#[derive(Clone, Copy)]
struct Terco { veces: u8, cuando: u64, vacia: u64 }
impl Terco {
    const NUEVO: Terco = Terco { veces: 0, cuando: 0, vacia: 0 };
    fn toca(&self) -> bool { ahora() >= self.cuando }
    /// No ha contestado. `true`: ya van varias, y hay que probar algo más fuerte.
    fn falla(&mut self) -> bool {
        const ESPERAS: [u16; 7] = [200, 500, 1000, 2000, 3000, 5000, 10_000];
        self.cuando = ahora() + if self.veces < 15 { ESPERAS[(self.veces as usize).min(6)] as u64 } else { 60_000 };
        self.veces = (self.veces + 1).min(99);
        self.veces.is_multiple_of(3)
    }
    /// No hay nada, o acaba de cambiar: a lo que venga se le prueba enseguida.
    fn se_va(&mut self) {
        self.cuando = 0;
        if self.vacia == 0 { self.vacia = ahora().max(1) }
    }
    /// Hay algo. La cuenta empieza de nuevo si la toma ha estado vacía un rato (al quitarle la corriente también se vacía, pero menos) o si
    /// lo que hay lleva ya tiempo funcionando.
    fn sigue(&mut self, funciona: bool) {
        let t = ahora();
        if self.vacia != 0 && t > self.vacia + 5000 || funciona && t > self.cuando + 30_000 { self.veces = 0 }
        self.vacia = 0;
    }
}
struct Hub { tomas: u8, tercos: [Terco; 16] }
/// Un aparato con lo que solo toca el hilo que mira los puertos.
struct Puesto {
    ap: Comun<Aparato>,
    /// De quién cuelga: el puesto del concentrador (o ninguno) y la toma.
    padre: Option<u8>,
    toma: u8,
    hub: Option<Hub>,
}
/// Lo que hay que mirar de un aparato cada dos milisegundos: es cosa del otro hilo.
struct Atendido { ap: Comun<Aparato>, ratones: [Option<Raton>; 4], series: [Option<Comun<serie::Puerto>>; 4] }
const PUESTOS: usize = 64;
type Mesa = Turno<[Option<Caja<Atendido>>; PUESTOS]>;
struct Hilo { m: &'static Mando, p: [Option<Caja<Puesto>>; PUESTOS], tercos: [Terco; 256], mesa: Comun<Mesa> }

/// El hilo que recoge lo que mandan teclados, ratones y puertos serie.
fn atiende(m: &'static Mando, mesa: &Mesa) -> ! {
    let mut cuentas = [20_000, 60_000].into_iter().peekable();
    let mut propios = 40_000;
    loop {
        // para el registro: por qué canales ha llegado algo, y cómo están los que no
        if cuentas.next_if(|t| ahora() >= *t).is_some() {
            for a in mesa.coge().iter().flatten() {
                for r in a.ratones.iter().flatten() {
                    registro!("usb: {:04x}:{:04x} canal {:x}: {} informes ({} con algo) {:x?}", a.ap.id.0, a.ap.id.1, r.canal.punto().dir(), r.cuenta.informes, r.cuenta.llenos, r.canal.retrato());
                }
            }
            if let Mando::O(m) = m { registro!("{}: por dentro {:x?}", m.nombre(), m.retrato()) }
        }
        // y del teclado y el panel de un MacBook, cada poco al principio: si se callan, que se vea cuándo
        if ahora() >= propios {
            propios = ahora() + if ahora() < 300_000 { 20_000 } else { 300_000 };
            for a in mesa.coge().iter_mut().flatten() {
                let mut l = Cadena::<200>::nueva();
                let mut cambia = false;
                for r in a.ratones.iter_mut().flatten().filter(|r| r.propio) {
                    r.cuentas(&mut l);
                    let van = r.cuenta.informes.wrapping_add(r.cuenta.fallos);
                    cambia |= core::mem::replace(&mut r.cuenta.apuntado, van) != van;
                }
                if cambia { registro!("usb: {:04x}:{:04x}{}", a.ap.id.0, a.ap.id.1, l.texto()) }
            }
        }
        match m {
            Mando::X(m) => m.recoge(),
            Mando::O(m) => m.recoge(),
            _ => {}
        }
        let mut hay = false;
        for a in mesa.coge().iter_mut().flatten() {
            let Atendido { ap, ratones, series } = &mut **a;
            hay = true;
            ratones.iter_mut().flatten().filter(|_| !ap.ido()).for_each(|r| r.mira(ap));
            series.iter().flatten().for_each(|s| s.mira());
        }
        msleep(if hay { 2 } else { 20 });
    }
}

impl Hilo {
    fn vivo(&self, padre: Option<u8>, toma: u8) -> Option<usize> { self.p.iter().position(|p| p.as_ref().is_some_and(|p| p.padre == padre && p.toma == toma)) }

    /// Han enchufado algo en la toma `toma` de `padre`. `false`: no hay manera de entenderse con ello.
    /// `intento`: cuántas veces se ha probado ya.
    fn llega(&mut self, padre: Option<u8>, toma: u8, vel: Velocidad, intento: u8) -> bool {
        let Some(sitio) = self.p.iter().position(|p| p.is_none()) else {
            registro!("usb: demasiados aparatos");
            return false;
        };
        let mut d = [0; 18];
        let hub = padre.and_then(|i| self.p[i as usize].as_ref()).map(|p| p.ap.clone());
        let (de, mut paso, t) = (if padre.is_some() { " de un concentrador" } else { "" }, "", ahora());
        let ap = match self.estrena(hub, toma, vel, intento, &mut d, &mut paso) {
            Ok(ap) => ap,
            Err(e) => {
                if intento < 12 {
                    let como = if padre.is_none() { self.m.estado(toma as usize - 1) } else { 0 };
                    registro!("{}: no contesta lo enchufado en la toma {}{} ({:?} {}, velocidad {}, intento {}, {} ms, {:x}, toma {:x})", self.m.nombre(), toma, de, e, paso, vel.nombre(), intento + 1, ahora() - t, self.m.ultimo(), como);
                }
                return false;
            }
        };
        registro!("{}: {:04x}:{:04x} clase {} dir {} velocidad {} toma {}{}", self.m.nombre(), ap.id.0, ap.id.1, d[4], ap.dir.load(Relaxed), vel.nombre(), toma, de);
        if intento != 0 {
            registro!("{}: {:04x}:{:04x} ha contestado al intento {}, a los {} ms de encender", self.m.nombre(), ap.id.0, ap.id.1, intento + 1, ahora());
        }
        let mut a = Caja::nueva(Atendido { ap: ap.clone(), ratones: [const { None }; 4], series: [const { None }; 4] });
        let mut p = Caja::nueva(Puesto { ap, padre, toma, hub: None });
        let r = configura(&mut p, &mut a, &d);
        if let Err(e) = r {
            registro!("{}: {:04x}:{:04x} no se deja configurar ({:?}, {:x})", self.m.nombre(), p.ap.id.0, p.ap.id.1, e, self.m.ultimo());
            if intento < 5 && !matches!(e, Fallo::Malo) {
                p.ap.ido.store(true, Release);
                drop(a);
                self.despide(p.ap.num);
                return false; // que lo intente otra vez desde el principio
            }
        }
        if a.ratones.iter().any(Option::is_some) || a.series.iter().any(Option::is_some) {
            if let Some(s) = self.mesa.coge().iter_mut().find(|s| s.is_none()) { *s = Some(a) }
        }
        self.p[sitio] = Some(p);
        true
    }
    /// Le da una dirección y lee quién es.
    fn estrena(&self, hub: Option<Comun<Aparato>>, toma: u8, vel: Velocidad, intento: u8, d: &mut [u8; 18], paso: &mut &'static str) -> Resultado<Comun<Aparato>> {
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
            Mando::O(m) => m.abre(dir, vel, Punto::cero(paquete)).map(Canal::O),
            Mando::X(_) => Err(Fallo::Malo),
        };
        let monta = |canal, ranura, dir| Aparato { cero: Turno::nuevo(Cero { canal, dma: Dma::nueva(4096) }), ranura, mando: self.m, dir: AtomicU8::new(dir), vel, tt: tt.clone(), toma: raiz, ruta, hondo, ido: AtomicBool::new(false), perdido: AtomicBool::new(false), mudo: AtomicU8::new(0), num: CUENTA.fetch_add(1, Relaxed), id: (0, 0) };
        // Una vez de cada dos, como Linux y Windows: se le pregunta antes de darle dirección, se reinicia y se empieza. Hay aparatos que sin
        // eso no la cogen
        if let Mando::X(m) = self.m && intento % 2 == 1 && hub.is_none() && vel < Velocidad::Super {
            *paso = "al saludar sin direccion";
            let (r, c) = xhci::Ranura::nueva(m, vel, quien, raiz, ruta, true)?;
            let dir = r.num;
            let ap = monta(Canal::X(c), Some(r), dir);
            msleep(100);
            let mut b = [0; 8];
            let n = ap.descriptor(1, 0, 0, &mut b)?;
            drop(ap);
            if n < 8 {
                return Err(Fallo::Malo);
            }
            m.reinicia(toma as usize - 1);
            msleep(50);
        }
        *paso = "al empezar";
        let (canal, ranura, dir) = match self.m {
            Mando::X(m) => {
                let (r, c) = xhci::Ranura::nueva(m, vel, quien, raiz, ruta, false)?;
                let dir = r.num;
                (Canal::X(c), Some(r), dir)
            }
            _ => (abre(0, paquete)?, None, 0),
        };
        let mut ap = monta(canal, ranura, dir);
        // lo que no contestó a la primera, con más calma
        msleep([10, 50, 100, 200][(intento as usize).min(3)]);
        *paso = "al saludar";
        let de_dos = intento % 2 == 1 && hub.is_none() && ap.ranura.is_none();
        if de_dos {
            // como lo hace Windows: pregunta de más, reinicia otra vez y sigue. Algunos aparatos solo se han probado así
            let mut b = [0; 64];
            if ap.descriptor(1, 0, 0, &mut b)? < 8 {
                return Err(Fallo::Malo);
            }
            d[..8].copy_from_slice(&b[..8]);
            if self.m.reinicia(toma as usize - 1) { msleep(50) }
        } else if ap.descriptor(1, 0, 0, &mut d[..8])? < 8 {
            return Err(Fallo::Malo);
        }
        *paso = "al darle direccion";
        match &ap.ranura {
            Some(r) => r.paquete_cero(if vel == Velocidad::Super { 1 << d[7].min(10) } else { d[7] as u16 })?,
            None => {
                if matches!(d[7], 8 | 16 | 32 | 64) { paquete = d[7] as u16 }
                let n = match self.m { Mando::E(m) => m.dirs.pide(), Mando::U(m) => m.dirs.pide(), Mando::O(m) => m.dirs.pide(), Mando::X(_) => None }.ok_or(Fallo::Malo)?;
                ap.dir.store(n, Relaxed); // desde aquí, si algo falla, la devuelve `drop`
                ap.insiste(|| ap.manda(Orden::nueva(0, 5, n as u16, 0), &[]))?;
                msleep(10);
                let canal = abre(n, paquete)?;
                ap.cero.coge().canal = canal;
            }
        }
        *paso = "al decir quien es";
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
        self.despide(p.ap.num);
        registro!("{}: {:04x}:{:04x} desenchufado", self.m.nombre(), p.ap.id.0, p.ap.id.1);
    }

    /// Que lo suelten todos los que lo usan. Ya está marcado como ido.
    fn despide(&self, num: u32) {
        let a = self.mesa.coge().iter_mut().find(|a| a.as_ref().is_some_and(|a| a.ap.num == num)).and_then(Option::take);
        drop(a); // ya sin el cerrojo: cerrar los canales tarda unos milisegundos
        disco::retira(num);
        red::retira(num);
        mux::retira(num);
        impresora::retira(num);
        serie::retira(num);
        camara::retira(num);
        huella::retira(num);
    }
    /// Si lo que hay en ese puesto ha dejado de contestar, se quita, para empezar otra vez con él.
    fn quita_perdido(&mut self, k: Option<usize>) -> bool {
        let Some(k) = k.filter(|k| self.p[*k].as_ref().is_some_and(|p| p.ap.perdido.load(Acquire))) else { return false };
        self.se_va(k);
        true
    }

    fn mira_tomas(&mut self) {
        for i in 0..self.m.tomas() {
            let mut hay = self.vivo(None, i as u8 + 1);
            if self.quita_perdido(hay) {
                hay = None;
                self.m.apaga(i);
                if self.tercos[i].falla() { self.m.remedia(i) }
            }
            match self.m.mira_toma(i, hay.is_some() || !self.tercos[i].toca()) {
                Toma::Igual => self.tercos[i].sigue(hay.is_some()),
                Toma::Fuera => {
                    self.tercos[i].se_va();
                    if let Some(k) = hay { self.se_va(k) }
                }
                que => {
                    self.tercos[i].sigue(false);
                    let bien = matches!(que, Toma::Entra(v) if self.llega(None, i as u8 + 1, v, self.tercos[i].veces));
                    if !bien {
                        self.m.apaga(i);
                        if self.tercos[i].falla() { self.m.remedia(i) }
                    }
                }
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
            let (hay, cambia, mut hijo) = (e & 1 != 0, e & 1 << 16 != 0, self.vivo(Some(i as u8), t));
            if let Some(k) = hijo && (!hay || cambia) {
                self.se_va(k);
                hijo = None;
            }
            let perdido = self.quita_perdido(hijo);
            if perdido { hijo = None }
            let Some(terco) = self.p[i].as_mut().and_then(|p| p.hub.as_mut()).map(|h| &mut h.tercos[t as usize]) else { return };
            if !hay || cambia { terco.se_va() }
            if hay { terco.sigue(hijo.is_some()) }
            let apaga = || { let _ = ap.manda(Orden::nueva(0x23, 1, 1, t as u16), &[]); };
            if perdido {
                terco.falla();
                apaga();
            }
            if !hay || hijo.is_some() || !terco.toca() {
                continue;
            }
            // se da por fallida, y si al final sale bien no importa: la cuenta se olvida cuando lleva un rato funcionando
            let (van, corta) = (terco.veces, terco.falla());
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
            if !self.llega(Some(i as u8), t, v, van) {
                if ap.vel < Velocidad::Super { apaga() }
                if corta {
                    let _ = ap.manda(Orden::nueva(0x23, 1, 8, t as u16), &[]);
                    msleep(500);
                    let _ = ap.manda(Orden::nueva(0x23, 3, 8, t as u16), &[]);
                }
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
            if let Some(h) = self.p[i].as_mut().and_then(|p| p.hub.as_mut()) { h.tercos[6] = Terco::NUEVO }
        }
    }
    fn anda(&mut self) -> ! {
        let (mut tomas, mut hubs, mut visto, mut pedida) = (0, 0, false, TOMA_CAMARA.load(Acquire));
        loop {
            if let Mando::X(m) = self.m {
                m.recoge();
            }
            let t = ahora();
            if t >= tomas {
                tomas = t + 100;
                self.mira_tomas();
            }
            if !visto && t >= 20_000 {
                visto = true; // y otra vez, cuando ya ha dado tiempo a que arranque lo de dentro
                self.m.estados("a los 20 s");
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
            msleep(10);
        }
    }
}

/// Elige la configuración, abre los canales y pone en marcha cada función.
fn configura(p: &mut Puesto, a: &mut Atendido, d: &[u8; 18]) -> Resultado<()> {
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

    let lector = f.huella.and_then(|h| Some((par(&h.par)?, abre(h.datos)?)));

    ap.insiste(|| ap.manda(Orden::nueva(0, 9, f.valor as u16, 0), &[]))?;
    let solo = red.is_none() && mux.is_none() && impresora.is_none() && ratones.iter().all(Option::is_none) && series.iter().all(Option::is_none);

    let mut primera = true;
    for (r, s) in ratones.into_iter().flatten().zip(&mut a.ratones) {
        *s = Some(raton(&ap, r.0, r.1, !r.0.basico && core::mem::take(&mut primera)));
    }
    if let Some((r, c)) = red { red::llega(&ap, r, c) }
    if let Some(c) = mux { mux::llega(&ap, c) }
    if let Some((par, datos)) = lector {
        huella::llega(&ap, par, datos);
    } else if ap.id == ru_usb::descriptores::VFS5011 {
        registro!("huella: el lector no tiene los canales que se esperan; sus datos, {n} bytes:");
        vuelca(&c[..n]);
    }
    if let Some((i, c)) = impresora { impresora::llega(&ap, i, c) }
    if let Some((d, c)) = disco { disco::llega(&ap, d, c, solo) }
    for (s, sitio) in series.into_iter().flatten().zip(&mut a.series) {
        *sitio = serie::llega(&ap, s.0, s.1, d[15]);
    }
    for f in video::desconocidos(&c[..n]) {
        registro!("usb: {:04x}:{:04x} da imagen en un formato que no se entiende: {}", ap.id.0, ap.id.1, core::str::from_utf8(&f).unwrap_or("?"));
    }
    let v = video::camara(&c[..n]);
    if video::lo_parece(&c[..n]) && (v.is_none() || ap.id.0 == 0x05AC) {
        // Las de los Mac dan a veces sus datos estropeados: si no va, con esto en DIAGNOST.TXT se puede arreglar.
        registro!("usb: la camara {:04x}:{:04x}{}; sus datos, {n} bytes:", ap.id.0, ap.id.1, if v.is_none() { " no se entiende" } else { "" });
        vuelca(&c[..n]);
    }
    if let Some(v) = v {
        if ap.vel == Velocidad::Alta { camara::llega(&ap, v, d[15]) } else { registro!("usb: camara {:04x}:{:04x} de velocidad {}: todavia no se puede usar", ap.id.0, ap.id.1, ap.vel.nombre()) }
    }
    if f.hub {
        p.hub = Some(hub(&ap)?);
    }
    Ok(())
}
/// Unos datos, al registro.
fn vuelca(d: &[u8]) {
    for t in d.chunks(64) {
        let mut l = Cadena::<160>::nueva();
        t.iter().for_each(|b| { let _ = write!(l, "{b:02x}"); });
        registro!("usb:   {}", l.texto());
    }
}
/// `primera`: la primera de sus interfaces que no es un teclado.
fn raton(ap: &Aparato, h: ru_usb::descriptores::Hid, canal: Canal, primera: bool) -> Raton {
    let i = h.interfaz as u16;
    let describe = |hid: &mut Hid| {
        let mut d = Caja::nueva([0u8; 1024]);
        let n = (h.informe_n as usize).min(1024);
        if n != 0 && let Ok(n) = ap.insiste(|| ap.pide(Orden::nueva(0x81, 6, 0x2200, i), &mut d[..n])) {
            hid.describe(&d[..n]);
            if h.basico {
                registro!("usb: el teclado {:04x}:{:04x} (pais {}) se describe con {n} bytes:", ap.id.0, ap.id.1, h.pais);
                vuelca(&d[..n]);
            }
        }
    };
    let (mut hid, mut apple) = (Hid::nuevo(h.basico), Apple::No);
    if h.basico && ap.id.0 == apple::FABRICANTE {
        // los de Apple, con su propio formato: es el único en el que dicen si Fn está pulsada
        let mut suyo = Hid::de_apple();
        describe(&mut suyo);
        if suyo.clase() == hid::Clase::Teclado {
            let _ = ap.manda(Orden::nueva(0x21, 0x0B, 1, i), &[]);
            (hid, apple) = (suyo, Apple::Teclado(Teclas::nuevo(h.pais == 13)));
            entrada::teclado_apple();
        }
    }
    if matches!(apple, Apple::Teclado(_)) {
    } else if h.basico {
        let _ = ap.manda(Orden::nueva(0x21, 0x0B, 0, i), &[]); // que hable como el teclado de siempre
    } else {
        describe(&mut hid);
        if let Some(p) = apple::Panel::de(ap.id) {
            entrada::panel_apple(apple::ANCHO, apple::ALTO);
            apple = Apple::Panel(Panel { p, manda: primera, visto: false, cuenta: false, prueba: 0, reposa: false, desde: 0, movido: 0, repuesto: 0, total: 0, puesto: 0, vuelve: 0, cambios: 0 });
        }
    }
    if !matches!(apple, Apple::Panel(_)) {
        let _ = ap.manda(Orden::nueva(0x21, 0x0A, 0, i), &[]); // que solo avise cuando cambie algo
    }
    let que = match hid.clase() { hid::Clase::Teclado => "teclado", hid::Clase::Mando => "mando", hid::Clase::Puntero => "puntero", hid::Clase::Otro => "otro" };
    // los paquetes que ocupa un informe, y ni uno más: con uno de sobra, se juntaría con el informe siguiente
    let paquete = h.punto.paquete.clamp(1, 1024) as usize;
    // los paquetes con dedos son largos y nunca llenan el último: se pueden pedir de más
    let largo = if matches!(apple, Apple::Panel(_)) && paquete >= 64 { apple::PAQUETE } else { hid.largo() };
    let n = largo.clamp(1, 1024).next_multiple_of(paquete);
    registro!("usb: HID {}{}{} en {:04x}:{:04x} (informes de {}, paquetes de {})", que, if hid.exacto() { " de sitio exacto" } else { "" }, if hid.con_sonido() { " con teclas de volumen" } else { "" },
        ap.id.0, ap.id.1, n, h.punto.paquete);
    let r = Raton { canal, dma: Dma::nueva(n), n, interfaz: h.interfaz, hid, luces: 0, apple, mal: None, propio: apple::Panel::de(ap.id).is_some(), cuenta: Cuenta::default(), sondeo: Sondeo { cuando: ahora() + PACIENCIA, ..Sondeo::default() }, remedio: 0, espera: false, refrescado: 0 };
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
    Ok(Hub { tomas, tercos: [Terco::NUEVO; 16] })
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
    if let Mando::E(e) = m && let Some(s) = JEFES.coge().iter_mut().find(|s| s.is_none()) { *s = Some(e) }
    lanza(match m { Mando::E(_) => c"ehci", Mando::U(_) => c"uhci", Mando::O(_) => c"ohci", Mando::X(_) => c"xhci" }, m, |m| {
        registro!("{}: listo, {} tomas (en Rust)", m.nombre(), m.tomas());
        m.estados("al empezar");
        let mesa = Comun::nuevo(Turno::nuevo([const { None }; PUESTOS]));
        lanza(c"usb-hid", (m, mesa.clone()), |(m, mesa)| atiende(m, &mesa));
        Caja::nueva(Hilo { m, p: [const { None }; PUESTOS], tercos: [Terco::NUEVO; 256], mesa }).anda()
    });
}
#[unsafe(no_mangle)]
extern "C" fn xhci_init() { pci::todos().iter().filter(|p| p.es(0x0C, 3, 0x30)).filter_map(xhci::arranca).for_each(|m| echa_a_andar(Mando::X(m))) }
#[unsafe(no_mangle)]
extern "C" fn ehci_init() { pci::todos().iter().filter(|p| p.es(0x0C, 3, 0x20)).filter_map(ehci::arranca).for_each(|m| echa_a_andar(Mando::E(m))) }
#[unsafe(no_mangle)]
extern "C" fn uhci_init() { pci::todos().iter().filter(|p| p.es(0x0C, 3, 0)).filter_map(uhci::arranca).for_each(|m| echa_a_andar(Mando::U(m))) }
#[unsafe(no_mangle)]
extern "C" fn ohci_init() { pci::todos().iter().filter(|p| p.es(0x0C, 3, 0x10)).filter_map(ohci::arranca).for_each(|m| echa_a_andar(Mando::O(m))) }
