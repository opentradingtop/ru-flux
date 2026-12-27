//! USB 2.0 (EHCI). Los aparatos rápidos van directos; a los lentos detrás de un concentrador rápido (los puertos de los chipsets
//! Intel llevan uno dentro) les habla el concentrador. Los lentos enchufados directamente se ceden al controlador compañero.
//!
//! Cada canal es una página: su cola (QH) y una rueda de trozos (qTD). Detrás de lo último pedido hay siempre un trozo apagado, y ahí se
//! queda esperando el controlador; para pedir más, se rellena ese trozo, se pone otro apagado detrás y lo último es encenderlo. De la cola,
//! lo que lleva el controlador (por dónde va, el número de paquete) no se toca mientras esté enganchada: puede tener una copia y
//! escribirla cuando le parezca, encima de lo nuestro. Los de Intel lo perdonan; el de NVIDIA de los MacBook de 2009, parece que no.
//! Se trabaja sin interrupciones: el controlador escribe en los trozos cómo va, y aquí se mira.
use super::{Arbol, Cola, Toma, Velocidad};
use crate::aparatos::{Caja, Comun, Dma, Registros};
use crate::cerrojo::{Cerrojo, Turno};
use crate::entrada::ahora;
use crate::pci::Pci;
use crate::registro;
use crate::tareas::{msleep, schedule};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};
use ru_usb::descriptores::{Clase, Punto};
use ru_usb::{Fallo, Resultado};

const FIN: u32 = 1; // en un enlace: no hay más
const COLA: u32 = 2; // en un enlace: lo que sigue es una cola
// dónde está cada cosa en una cola y en un trozo
const QH_PUNTO: usize = 4;
const QH_TT: usize = 8;
const QH_SIGUE: usize = 16;
const QH_OTRO: usize = 20;
const QH_ESTADO: usize = 24;
const TD_SIGUE: usize = 0;
const TD_OTRO: usize = 4;
const TD_ESTADO: usize = 8;
const TD_DATOS: usize = 12;
const ACTIVO: u32 = 0x80;
const PARADO: u32 = 0x40;
const BALBUCEO: u32 = 0x10;
/// Los que puede ocupar una transferencia, y los que hay en la rueda.
const TROZOS: usize = 9;
const RUEDA: usize = 31;
/// En un trozo caben 16 KB empiecen donde empiecen.
const TROZO: usize = 16384;
const fn td(i: usize) -> usize { 128 * (1 + i % RUEDA) }
#[derive(Clone, Copy)]
enum Va { Sale = 0, Entra = 1, Orden = 2 }

// registros
const MANDO: usize = 0;
const ESTADO: usize = 4;
/// Por qué marco va: cuenta octavos de milisegundo.
const MARCO: usize = 0xC;
const TOMAS: usize = 0x44;
/// Los avisos de una toma: se borran escribiendo un 1 encima.
const AVISOS: u32 = 0x2A;
const CEDIDA: u32 = 1 << 13;
const CORRIENTE: u32 = 1 << 12;
const REINICIO: u32 = 1 << 8;

/// Lo que el controlador recorre en cada marco (un milisegundo): primero los canales continuos y después los que avisan. En cada uno de
/// los 1024 marcos de la lista está por dónde se empieza.
struct Listas { anillo: Cola, avisos: Arbol, marcos: Dma, flujos: [Option<Comun<Dma>>; 4], n: usize, ancho: usize }
pub struct Ehci {
    nombre: &'static str,
    op: Registros,
    tomas: usize,
    listas: Turno<Listas>,
    pub dirs: super::Dirs,
    parado: AtomicBool,
    /// Dónde está, y cuántas de sus tomas lleva cada USB 1 compañero (0: no tiene, o no van por orden).
    pub sitio: (u32, u32, u32), pub a_cada_uno: usize,
    /// Puede quitar la corriente de una toma.
    corta: bool,
    /// Las tomas cedidas a un compañero que no ha sabido entenderse con lo que hay en ellas.
    reclamadas: AtomicU32,
    pub ultimo: AtomicU32,
}
/// Lo que se ha pedido por un canal: cuántos trozos, desde el `en`. Si no hay nada pedido, el `en` es el apagado.
#[derive(Clone, Copy, Default)]
struct Pedido { trozos: usize, n: usize, control: bool, en: usize }
impl Pedido { fn nada(en: usize) -> Pedido { Pedido { en: en % RUEDA, ..Pedido::default() } } }
pub struct Canal { m: &'static Ehci, q: Comun<Dma>, rama: Option<usize>, punto: Punto, pedido: Cerrojo<Pedido> }

impl Ehci {
    pub fn nombre(&self) -> &'static str { self.nombre }
    pub fn tomas(&self) -> usize { self.tomas }
    fn toma(&self, i: usize) -> u32 { self.op.lee(TOMAS + i * 4) }
    fn pon_toma(&self, i: usize, v: u32) { self.op.pon(TOMAS + i * 4, v) }

    pub fn mira_toma(&self, i: usize, sigue: bool) -> Toma {
        if i == 0 && self.op.lee(ESTADO) & 1 << 12 != 0 && !self.parado.swap(true, Relaxed) {
            registro!("{}: el controlador se ha parado (estado {:x})", self.nombre, self.op.lee(ESTADO));
        }
        let v = self.toma(i);
        if self.reclamadas.load(Acquire) >> i & 1 != 0 {
            self.reclamadas.fetch_and(!(1 << i), AcqRel);
            if v & CEDIDA != 0 {
                registro!("{}: el controlador USB 1 no se entiende con lo de la toma {}: se empieza otra vez ({:x})", self.nombre, i + 1, v);
                self.corta(i);
                return Toma::Fuera;
            }
        }
        if v & AVISOS != 0 {
            self.pon_toma(i, v);
        }
        if v & 1 == 0 || v & CEDIDA != 0 {
            return Toma::Fuera;
        }
        if sigue {
            return if v & 2 != 0 { Toma::Fuera } else { Toma::Igual };
        }
        msleep(100); // que haga buen contacto
        let v = self.toma(i);
        if v & 1 == 0 {
            return Toma::Fuera;
        }
        let cede = |v: u32, que| {
            self.pon_toma(i, v & !AVISOS | CEDIDA);
            registro!("{}: en la toma {} hay algo de velocidad {}: se cede al controlador USB 1", self.nombre, i + 1, que);
            Toma::Fuera
        };
        if v >> 10 & 3 == 1 {
            return cede(v, "baja");
        }
        self.reinicia(i);
        if self.toma(i) & 4 == 0 { cede(self.toma(i), "plena") } else { Toma::Entra(Velocidad::Alta) }
    }
    pub fn estado(&self, i: usize) -> u32 { self.toma(i) }
    pub fn apaga(&self, i: usize) { self.pon_toma(i, self.toma(i) & !(AVISOS | 4 | REINICIO)) }
    pub fn reclama(&self, i: usize) { self.reclamadas.fetch_or(1 << i, AcqRel); }
    /// Quita la corriente medio segundo a una toma, si se puede, y se queda con ella.
    pub fn corta(&self, i: usize) {
        let v = self.toma(i) & !(AVISOS | 4 | REINICIO);
        if self.corta {
            self.pon_toma(i, v & !CORRIENTE);
            msleep(500);
        }
        self.pon_toma(i, v & !CEDIDA | CORRIENTE);
        msleep(200);
    }
    pub fn reinicia(&self, i: usize) {
        self.pon_toma(i, self.toma(i) & !(AVISOS | 4) | REINICIO);
        msleep(55);
        self.pon_toma(i, self.toma(i) & !(AVISOS | REINICIO));
        for _ in 0..100 {
            if self.toma(i) & REINICIO == 0 {
                break;
            }
            msleep(1);
        }
        msleep(20);
        let v = self.toma(i);
        if v & AVISOS != 0 {
            self.pon_toma(i, v);
        }
    }

    /// Espera a que el controlador ya no tenga en la cabeza ninguna cola que se haya quitado del anillo.
    fn timbre(&self) {
        self.op.pon(ESTADO, 1 << 5);
        self.op.pon(MANDO, self.op.lee(MANDO) | 1 << 6);
        let t = ahora() + 100;
        while self.op.lee(ESTADO) & 1 << 5 == 0 && ahora() < t {
            schedule();
        }
        self.op.pon(ESTADO, 1 << 5);
    }

    pub fn abre(&'static self, dir: u8, vel: Velocidad, tt: Option<(u8, u8)>, punto: Punto) -> Resultado<Canal> {
        let q = Comun::nuevo(Dma::nueva(4096));
        let (alta, aviso) = (vel == Velocidad::Alta, punto.clase == Clase::Aviso);
        let v = match vel { Velocidad::Baja => 1, Velocidad::Plena => 0, _ => 2 };
        let mut p = dir as u32 | (punto.num as u32) << 8 | v << 12 | (punto.paquete as u32) << 16;
        if punto.clase == Clase::Control {
            p |= 1 << 14; // el número de paquete lo dice cada trozo
            if !alta { p |= 1 << 27 }
        }
        if alta && !aviso {
            p |= 4 << 28; // si dice que espere cuatro veces seguidas, se le deja un rato: el cable y la memoria son de todos
        }
        let mut t = 1 << 30;
        if let Some((hub, toma)) = tt.filter(|_| !alta) {
            t |= (hub as u32) << 16 | (toma as u32) << 23;
        }
        if aviso {
            t |= if alta { 1 } else { 1 | 0x1C << 8 }; // en qué parte del milisegundo se pregunta, y se recoge
        }
        q.pon32(QH_PUNTO, p);
        q.pon32(QH_TT, t);
        q.pon32(QH_SIGUE, q.fisica() + td(0) as u32);
        q.pon32(QH_OTRO, FIN);
        q.pon32(td(0) + TD_SIGUE, FIN);
        q.pon32(td(0) + TD_OTRO, FIN);
        let mut l = self.listas.coge();
        // a los de alta velocidad se les pregunta cada tantos octavos de milisegundo, en potencias de dos
        let cada = if alta { 1usize << (punto.cada.clamp(1, 16) - 1) >> 3 } else { punto.cada as usize };
        let rama = if aviso { Some(l.avisos.mete(&q, cada)?) } else { l.anillo.mete(&q)?; None };
        drop(l);
        Ok(Canal { m: self, q, rama, punto, pedido: Cerrojo::nuevo(Pedido::default()) })
    }
}

impl Canal {
    pub fn punto(&self) -> Punto { self.punto }
    pub fn tope(&self, _fisica: u32) -> usize { TROZOS * TROZO }
    fn fis(&self, i: usize) -> u32 { self.q.fisica() + i as u32 }

    /// Apaga un trozo, que será el que marque dónde acaba lo que se pide. Devuelve dónde está.
    fn apaga(&self, i: usize) -> u32 {
        self.q.pon32(td(i) + TD_ESTADO, 0);
        self.q.pon32(td(i) + TD_SIGUE, FIN);
        self.q.pon32(td(i) + TD_OTRO, FIN);
        self.fis(td(i))
    }
    #[allow(clippy::too_many_arguments)]
    fn trozo(&self, i: usize, va: Va, impar: bool, fisica: u32, n: usize, sigue: u32, si_falta: u32) {
        let t = td(i);
        self.q.pon32(t + TD_SIGUE, sigue);
        self.q.pon32(t + TD_OTRO, si_falta);
        self.q.pon32(t + TD_DATOS, fisica);
        for k in 1..5 {
            self.q.pon32(t + TD_DATOS + k * 4, (fisica & !0xFFF).wrapping_add(k as u32 * 4096));
        }
        for k in 0..5 {
            self.q.pon32(t + TD_DATOS + 20 + k * 4, 0);
        }
        self.q.pon32(t + TD_ESTADO, (impar as u32) << 31 | (n as u32) << 16 | 3 << 10 | (va as u32) << 8 | ACTIVO);
    }
    pub fn pide(&self, fisica: u32, n: usize) -> Resultado<()> {
        let mut p = self.pedido.coge();
        if n > TROZOS * TROZO || p.trozos != 0 {
            return Err(Fallo::Malo);
        }
        let trozos = n.div_ceil(TROZO).max(1);
        let fin = self.apaga(p.en + trozos);
        // del último al primero: en cuanto se enciende el primero, el controlador echa a andar
        for i in (0..trozos).rev() {
            let sigue = if i + 1 < trozos { self.fis(td(p.en + i + 1)) } else { fin };
            let k = (n - i * TROZO).min(TROZO);
            self.trozo(p.en + i, if self.punto.entra { Va::Entra } else { Va::Sale }, false, fisica + (i * TROZO) as u32, k, sigue, fin);
        }
        *p = Pedido { trozos, n, control: false, en: p.en };
        Ok(())
    }
    pub fn pide_orden(&self, entra: bool, fis_orden: u32, fis_datos: u32, n: usize) -> Resultado<()> {
        let mut p = self.pedido.coge();
        if n > TROZO || p.trozos != 0 {
            return Err(Fallo::Malo);
        }
        let trozos = if n != 0 { 3 } else { 2 };
        let fin = self.apaga(p.en + trozos);
        let cierre = self.fis(td(p.en + trozos - 1));
        self.trozo(p.en + trozos - 1, if entra && n != 0 { Va::Sale } else { Va::Entra }, true, fis_orden, 0, fin, FIN);
        if n != 0 {
            self.trozo(p.en + 1, if entra { Va::Entra } else { Va::Sale }, true, fis_datos, n, cierre, cierre);
        }
        self.trozo(p.en, Va::Orden, false, fis_orden, 8, self.fis(td(p.en + 1)), FIN);
        *p = Pedido { trozos, n, control: true, en: p.en };
        Ok(())
    }
    pub fn mira(&self) -> Option<Resultado<usize>> {
        let mut p = self.pedido.coge();
        if p.trozos == 0 {
            return Some(Err(Fallo::Malo));
        }
        let mut hecho = 0;
        for i in 0..p.trozos {
            let t = self.q.lee32(td(p.en + i) + TD_ESTADO);
            if t & ACTIVO != 0 {
                return None;
            }
            if t & PARADO != 0 {
                self.m.ultimo.store(t, Relaxed);
                drop(p);
                self.recoloca(!0);
                // si le quedaban intentos y no se ha pasado de largo, es el aparato el que ha dicho que no
                return Some(Err(if t & BALBUCEO == 0 && t >> 10 & 3 != 0 { Fallo::Parado } else { Fallo::Cable }));
            }
            let falta = (t >> 16 & 0x7FFF) as usize;
            let pedia = if !p.control { (p.n - i * TROZO).min(TROZO) } else if i == 1 && p.trozos == 3 { p.n } else { continue };
            hecho += pedia.saturating_sub(falta);
            if falta != 0 && !p.control {
                break;
            }
        }
        *p = Pedido::nada(p.en + p.trozos); // el controlador ya está esperando en el apagado, o va de camino
        Some(Ok(hecho))
    }
    fn desengancha(&self) {
        let mut l = self.m.listas.coge();
        match self.rama {
            Some(r) => {
                l.avisos.saca(r, &self.q);
                drop(l);
                msleep(3); // puede estar a mitad de un milisegundo con ella
            }
            None => {
                l.anillo.saca(&self.q);
                self.m.timbre();
            }
        }
    }
    /// Olvida lo que esté pedido, que se ha torcido, y pone la cola a esperar en el trozo apagado. Para eso hay que quitársela al controlador.
    /// `deja`: qué se conserva de cómo iba; lo que importa es el número de paquete.
    fn recoloca(&self, deja: u32) {
        self.desengancha();
        let mut p = self.pedido.coge();
        *p = Pedido::nada(p.en + p.trozos);
        self.q.pon32(QH_SIGUE, self.apaga(p.en));
        self.q.pon32(QH_OTRO, FIN);
        self.q.pon32(QH_ESTADO, self.q.lee32(QH_ESTADO) & 0x8000_0001 & deja);
        drop(p);
        let mut l = self.m.listas.coge();
        let _ = match self.rama { Some(r) => l.avisos.repone(r, &self.q), None => l.anillo.mete(&self.q) }; // acaba de dejar sitio
    }
    pub fn para(&self) {
        if self.pedido.coge().trozos != 0 {
            self.recoloca(!0);
        }
    }
    pub fn recuenta(&self) { self.recoloca(0) }
    /// Para el registro: la cola y el trozo en el que está.
    pub fn retrato(&self) -> [u32; 8] {
        let t = td(self.pedido.coge().en);
        [QH_PUNTO, 12, QH_SIGUE, QH_OTRO, QH_ESTADO, t + TD_SIGUE, t + TD_ESTADO, t + TD_DATOS].map(|i| self.q.lee32(i))
    }
}
impl Drop for Canal {
    fn drop(&mut self) { self.desengancha() }
}

// ------------------------------------------------------------------------------------------------ canales continuos
/// Cuántos marcos se tienen siempre preparados: lo que puede tardar en mirar quien recibe sin que se pierda nada. Múltiplo de ocho,
/// para que cada uno siga siempre por la misma rama de los que avisan.
const VUELTA: usize = 64;
/// Dónde está cada marco en la memoria de un canal. Dentro: el enlace, ocho paquetes y dónde dejarlos.
const fn itd(i: usize) -> usize { i % VUELTA * 128 }
/// De los 7500 bytes que pasan por el cable en cada octavo de milisegundo, los que se pueden reservar.
const RESERVA: usize = 6000;
/// Un canal por el que van llegando paquetes a su hora, sin pedirlos uno a uno ni repetir los que fallan.
pub struct Flujo { m: &'static Ehci, td: Comun<Dma>, datos: Caja<[Dma; VUELTA]>, por_marco: usize, salto: usize, leido: u32, visto: u64, anda: bool }
impl Ehci {
    fn marco(&self) -> u32 { self.op.lee(MARCO) >> 3 & 1023 }
    /// `por_marco`: lo que puede llegar en cada octavo de milisegundo, en uno, dos o tres paquetes.
    pub fn continuo(&'static self, dir: u8, punto: Punto, por_marco: usize) -> Resultado<Flujo> {
        if !(punto.paquete as usize..=3072).contains(&por_marco) {
            return Err(Fallo::Malo);
        }
        let td = Comun::nuevo(Dma::nueva(VUELTA * 128));
        let mut hay = true;
        let datos = Caja::nueva(core::array::from_fn(|_| Dma::si_hay(por_marco * 8).unwrap_or_else(|| { hay = false; Dma::nueva(4096) })));
        if !hay {
            return Err(Fallo::Malo);
        }
        for (i, d) in datos.iter().enumerate() {
            let va = [dir as u32 | (punto.num as u32) << 8, punto.paquete as u32 | (punto.entra as u32) << 11, por_marco.div_ceil(punto.paquete as usize) as u32, 0, 0, 0, 0];
            va.into_iter().enumerate().for_each(|(k, v)| td.pon32(itd(i) + 36 + k * 4, d.fisica() + k as u32 * 4096 | v));
        }
        Ok(Flujo { m: self, td, datos, por_marco, salto: 1 << (punto.cada.clamp(1, 10) - 1), leido: 0, visto: 0, anda: false })
    }
}
impl Flujo {
    /// Deja un marco listo para recibir.
    fn arma(&self, i: usize) {
        for j in (0..8).filter(|j| (i % VUELTA * 8 + j) % self.salto == 0) {
            let en = (j * self.por_marco) as u32; // la página y el sitio dentro de ella
            self.td.pon32(itd(i) + 4 + j * 4, ACTIVO << 24 | (self.por_marco as u32) << 16 | en);
        }
    }
    pub fn anda(&mut self) -> Resultado<()> {
        let mut l = self.m.listas.coge();
        if self.anda || l.n == l.flujos.len() || l.ancho + self.por_marco > RESERVA {
            return Err(Fallo::Malo);
        }
        (0..VUELTA).for_each(|i| self.arma(i));
        (0..VUELTA).for_each(|i| self.td.pon32(itd(i), l.marcos.lee32(i * 4)));
        (0..1024).for_each(|i| l.marcos.pon32(i * 4, self.td.fisica() + itd(i) as u32));
        let n = l.n;
        l.flujos[n] = Some(self.td.clone());
        l.n += 1;
        l.ancho += self.por_marco;
        (self.leido, self.visto, self.anda) = (self.m.marco(), ahora(), true);
        Ok(())
    }
    /// Da, en orden, los paquetes que han llegado desde la última vez. `None`: aquí faltan.
    pub fn recoge(&mut self, f: &mut dyn FnMut(Option<&[u8]>)) {
        if !self.anda {
            return;
        }
        let (marco, t) = (self.m.marco(), ahora());
        // el que está corriendo y el anterior, que el controlador puede estar terminando de apuntar, se dejan para luego
        let van = (marco.wrapping_sub(self.leido) & 1023).saturating_sub(1) as usize;
        let tarde = t - self.visto > 500; // la cuenta ha podido dar la vuelta entera
        self.visto = t;
        for k in 0..if tarde { VUELTA } else { van.min(VUELTA) } {
            let i = (self.leido as usize + k) % VUELTA;
            for j in (0..8).filter(|j| (i * 8 + j) % self.salto == 0 && !tarde) {
                let r = self.td.lee32(itd(i) + 4 + j * 4);
                // sin hacer o con errores; si no, cuánto ha venido
                let n = if r >> 28 == 0 { (r >> 16 & 0xFFF) as usize } else { usize::MAX };
                let en = j * self.por_marco;
                f(if n <= self.por_marco { Some(&self.datos[i].bytes(en + n)[en..]) } else { None });
            }
            self.arma(i);
        }
        self.leido = if tarde || van > VUELTA {
            f(None);
            marco
        } else {
            (self.leido + van as u32) & 1023
        };
    }
}
impl Drop for Flujo {
    fn drop(&mut self) {
        if !self.anda {
            return;
        }
        let mut l = self.m.listas.coge();
        let n = l.n;
        let Some(i) = l.flujos[..n].iter().position(|x| x.as_ref().is_some_and(|x| x.mismo(&self.td))) else { return };
        // por delante tiene al que se enganchó después o, si era el último, el principio de cada marco
        match l.flujos[..n].get(i + 1).and_then(|x| x.as_ref()) {
            Some(x) => (0..VUELTA).for_each(|k| x.pon32(itd(k), self.td.lee32(itd(k)))),
            None => (0..1024).for_each(|k| l.marcos.pon32(k * 4, self.td.lee32(itd(k)))),
        }
        l.flujos[i..n].rotate_left(1);
        l.flujos[n - 1] = None;
        l.n -= 1;
        l.ancho -= self.por_marco;
        drop(l);
        msleep(4); // el controlador lee por adelantado hasta un marco
    }
}

pub fn arranca(p: &Pci) -> Option<Ehci> {
    static CUENTA: AtomicUsize = AtomicUsize::new(0);
    let nombre = ["ehci0", "ehci1", "ehci2", "ehci3"].get(CUENTA.fetch_add(1, Relaxed))?;
    p.despierta();
    let cap = Registros::nuevos(p.zona(0), 4096);
    let (hcs, hcc) = (cap.lee(4), cap.lee(8));
    let op = cap.desde(cap.lee8(0) as usize);
    let tomas = (hcs & 15) as usize;
    // que la BIOS lo suelte
    let mut o = (hcc >> 8 & 0xFF) as i32;
    for _ in 0..16 {
        if o < 0x40 {
            break;
        }
        let v = p.lee(o);
        if v & 0xFF == 1 {
            p.pon(o, v | 1 << 24);
            for _ in 0..200 {
                if p.lee(o) & 1 << 16 == 0 {
                    break;
                }
                msleep(5);
            }
            p.pon(o + 4, 0);
        }
        o = (v >> 8 & 0xFF) as i32;
    }
    let hasta = |ms, f: &dyn Fn() -> bool| (0..ms).any(|_| f() || { msleep(1); false });
    op.pon(MANDO, op.lee(MANDO) & !1);
    hasta(100, &|| op.lee(ESTADO) & 1 << 12 != 0);
    op.pon(MANDO, op.lee(MANDO) | 2);
    if !hasta(250, &|| op.lee(MANDO) & 2 == 0) {
        registro!("{}: no se reinicia", nombre);
        return None;
    }
    p.enciende(true, false);
    op.pon(0x10, 0); // toda la memoria que le damos está por debajo de 4 GB
    op.pon(8, 0);
    op.pon(ESTADO, 0x3F);
    let cabeza = |info: u32, en_anillo: bool| {
        let q = Dma::nueva(4096);
        q.pon32(0, if en_anillo { q.fisica() | COLA } else { FIN });
        q.pon32(QH_PUNTO, info);
        q.pon32(QH_TT, 1 << 30);
        q.pon32(QH_SIGUE, FIN);
        q.pon32(QH_OTRO, FIN);
        q.pon32(QH_ESTADO, PARADO);
        Cola::nueva(q)
    };
    let l = Listas { anillo: cabeza(1 << 15 | 2 << 12, true), avisos: Arbol::nuevo(|| cabeza(2 << 12, false)), marcos: Dma::nueva(4096), flujos: [const { None }; 4], n: 0, ancho: 0 };
    for i in 0..1024 {
        l.marcos.pon32(i * 4, l.avisos.por_donde(i) | COLA);
    }
    op.pon(0x14, l.marcos.fisica());
    op.pon(0x18, l.anillo.cabeza());
    op.pon(MANDO, 8 << 16 | 1 << 5 | 1 << 4 | 1);
    hasta(100, &|| op.lee(ESTADO) & 1 << 12 == 0);
    op.pon(0x40, 1);
    msleep(5);
    if hcs & 16 != 0 {
        for i in 0..tomas {
            op.pon(TOMAS + i * 4, op.lee(TOMAS + i * 4) & !AVISOS | CORRIENTE);
        }
    }
    msleep(30);
    let a_cada_uno = if hcs & 1 << 7 != 0 || hcs >> 12 & 15 == 0 { 0 } else { (hcs >> 8 & 15) as usize };
    Some(Ehci {
        nombre, op, tomas, listas: Turno::nuevo(l), dirs: super::Dirs::nuevas(), parado: AtomicBool::new(false),
        sitio: p.sitio(), a_cada_uno, corta: hcs & 16 != 0, reclamadas: AtomicU32::new(0), ultimo: AtomicU32::new(0),
    })
}
