//! USB 3 (xHCI). Aquí el controlador es el que lleva las direcciones y los números de paquete: se le habla por anillos de órdenes
//! de 16 bytes (uno para el propio controlador y otro por canal) y contesta por el anillo de sucesos, que mira quien esté
//! esperando algo. Cada transferencia es una sola entrada, así que nunca cruza un límite de 64 KB.
use super::{Toma, Velocidad};
use crate::aparatos::{Caja, Comun, Dma, Registros};
use crate::cerrojo::{Cerrojo, Turno};
use crate::entrada::ahora;
use crate::pci::Pci;
use crate::registro;
use crate::tareas::{msleep, schedule};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use ru_usb::descriptores::{Clase, Punto};
use ru_usb::{Fallo, Resultado};

const NORMAL: u32 = 1 << 10;
const ORDEN: u32 = 2 << 10;
const DATOS: u32 = 3 << 10;
const CIERRE: u32 = 4 << 10;
const CONTINUA: u32 = 5 << 10;
const VUELTA: u32 = 6 << 10;
const RANURA: u32 = 9 << 10;
const SIN_RANURA: u32 = 10 << 10;
const DIRECCION: u32 = 11 << 10;
const CONFIGURA: u32 = 12 << 10;
const EVALUA: u32 = 13 << 10;
const LEVANTA: u32 = 14 << 10;
const DETEN: u32 = 15 << 10;
const SITUA: u32 = 16 << 10;
const AVISA: u32 = 1 << 5;
const AVISA_CORTO: u32 = 1 << 2;
const CABEN: usize = 256;
/// Una cámara da 8000 sucesos por segundo: caben los de más de un décimo.
const SUCESOS: usize = 1024;
const RANURAS: usize = 64;
// respuestas
const BIEN: u32 = 1;
const PARADO: u32 = 6;
const CORTO: u32 = 13;
const EN_SECO: u32 = 15;

// registros
const MANDO: usize = 0;
const ESTADO: usize = 4;
const fn toma(i: usize) -> usize { 0x400 + i * 16 }
/// Lo que hay que conservar al escribir en una toma, y sus avisos, que se borran escribiendo un 1.
const NEUTRO: u32 = 0x0E00_C3E0;
const CORRIENTE: u32 = 1 << 9;
/// Con la orden `DIRECCION`: prepararlo todo, pero sin decirle todavía su dirección al aparato.
const CALLADA: u32 = 1 << 9;
const AVISOS: u32 = 0x00FE_0000;

struct Anillo { dma: Dma, i: usize, ciclo: u32 }
impl Anillo {
    fn nuevo() -> Anillo { Anillo { dma: Dma::nueva(CABEN * 16), i: 0, ciclo: 1 } }
    /// Dónde irá la siguiente.
    fn sitio(&self) -> u64 { (self.dma.fisica() + self.i as u32 * 16) as u64 }
    fn mete(&mut self, a: u32, b: u32, c: u32, d: u32) -> u64 {
        let (s, i) = (self.sitio(), self.i * 16);
        for (k, v) in [a, b, c, d | self.ciclo].into_iter().enumerate() {
            self.dma.pon32(i + k * 4, v); // lo último, lo que la da por buena
        }
        self.i += 1;
        if self.i == CABEN - 1 {
            let i = self.i * 16;
            self.dma.pon64(i, self.dma.fisica() as u64);
            self.dma.pon32(i + 8, 0);
            self.dma.pon32(i + 12, VUELTA | 2 | self.ciclo);
            (self.i, self.ciclo) = (0, self.ciclo ^ 1);
        }
        s
    }
}

/// Cómo va lo pedido a un canal. `espera` es la entrada que lo cierra; `fin`, cuando la hay, el código y lo que ha faltado.
#[derive(Default)]
struct Marcha { espera: AtomicU64, fin: AtomicU64, falta: AtomicU32 }
/// Lo de cada canal de un aparato y, si tiene uno continuo, lo suyo.
#[derive(Default)]
struct Marchas { m: [Marcha; 32], cinta: Cerrojo<Option<(usize, Comun<Cinta>)>> }
const HECHO: u64 = 1 << 63;
/// Cómo han ido las entradas de un canal continuo, que se reutilizan por turno. `van` cuenta las que ya han pasado.
struct Cinta { base: u64, fin: [AtomicU32; ENTRADAS], van: AtomicU64, en_seco: AtomicBool }
const ENTRADAS: usize = 512;
impl Cinta {
    fn suceso(&self, de: u64, codigo: u32, falta: u32) {
        if codigo == EN_SECO {
            self.en_seco.store(true, Release);
        }
        let Some(i) = de.checked_sub(self.base).map(|x| x as usize / 16).filter(|i| *i < ENTRADAS) else { return };
        self.fin[i].store(1 << 31 | codigo << 16 | falta.min(0xFFFF), Release);
        // si se ha saltado alguna, no avisa: se ve porque ha pasado y no ha dejado nada
        let van = self.van.load(Relaxed);
        let salto = (i + 1 + ENTRADAS - (van % ENTRADAS as u64) as usize) % ENTRADAS;
        self.van.store(van + salto as u64, Release);
    }
}

struct Sucesos { dma: Dma, _tabla: Dma, i: usize, ciclo: u32, canales: [Option<Comun<Marchas>>; RANURAS + 1] }
pub struct Xhci {
    nombre: &'static str,
    op: Registros, rt: Registros, db: Registros,
    tomas: usize,
    /// Cuánto mide cada contexto: 32 o 64.
    cuanto: usize,
    contextos: Dma,
    ordenes: Turno<Anillo>,
    orden: Marcha,
    sucesos: Cerrojo<Sucesos>,
    /// La última respuesta mala: de la orden que fuera (de 8 en adelante) y el código. Para el registro.
    pub ultimo: AtomicU32,
    /// Las tomas con algo que no ha contestado.
    otra_vez: AtomicU64,
}

impl Xhci {
    pub fn nombre(&self) -> &'static str { self.nombre }
    pub fn tomas(&self) -> usize { self.tomas }
    /// Aquí no hace falta apagarla, que cada aparato lleva desde el principio su propia ranura; pero la próxima vez hay que reiniciarla, que
    /// la toma sigue activa y sin eso se le volvería a hablar a lo mismo que no contestó.
    pub fn apaga(&self, i: usize) { self.otra_vez.fetch_or(1 << (i & 63), AcqRel); }
    pub fn estado(&self, i: usize) -> u32 { self.op.lee(toma(i)) }

    /// Le quita la corriente a una toma y se la vuelve a dar.
    pub fn corta(&self, i: usize) {
        let v = self.op.lee(toma(i)) & NEUTRO;
        self.op.pon(toma(i), v & !CORRIENTE);
        msleep(500);
        let sin = self.op.lee(toma(i));
        self.op.pon(toma(i), v | CORRIENTE);
        msleep(200);
        registro!("{}: toma {} sin corriente {:x}, y otra vez con ella {:x}", self.nombre, i + 1, sin, self.op.lee(toma(i)));
    }
    pub fn reinicia(&self, i: usize) {
        let r = toma(i);
        let pon = |v: u32| self.op.pon(r, self.op.lee(r) & NEUTRO | v);
        pon(1 << 4);
        for _ in 0..100 {
            msleep(5);
            if self.op.lee(r) & 1 << 21 != 0 {
                break;
            }
        }
        msleep(20);
        pon(1 << 21 | 1 << 17);
    }
    pub fn mira_toma(&self, i: usize, sigue: bool) -> Toma {
        let r = toma(i);
        let pon = |v: u32| self.op.pon(r, self.op.lee(r) & NEUTRO | v);
        let v = self.op.lee(r);
        if v & AVISOS != 0 {
            pon(v & AVISOS);
        }
        if v & 1 == 0 {
            return Toma::Fuera;
        }
        if sigue {
            return if v & 1 << 17 != 0 { Toma::Fuera } else { Toma::Igual };
        }
        let otra = self.otra_vez.fetch_and(!(1 << (i & 63)), AcqRel) >> (i & 63) & 1 != 0;
        if v & 2 == 0 || otra {
            self.reinicia(i);
        }
        msleep(if otra { 100 } else { 20 });
        let v = self.op.lee(r);
        match v >> 10 & 15 {
            _ if v & 1 == 0 => Toma::Fuera,
            0 => Toma::Falla,
            _ if v & 2 == 0 => Toma::Falla,
            1 => Toma::Entra(Velocidad::Plena),
            2 => Toma::Entra(Velocidad::Baja),
            3 => Toma::Entra(Velocidad::Alta),
            _ => Toma::Entra(Velocidad::Super),
        }
    }

    /// Lee los sucesos que haya y apunta cada uno a quien lo espera.
    pub fn recoge(&self) {
        let mut s = self.sucesos.coge();
        let antes = s.i;
        loop {
            let e = s.i * 16;
            let d = s.dma.lee32(e + 12);
            if d & 1 != s.ciclo {
                break;
            }
            let (de, c) = (s.dma.lee32(e) as u64 | (s.dma.lee32(e + 4) as u64) << 32, s.dma.lee32(e + 8));
            let (ranura, codigo, falta) = ((d >> 24) as usize, c >> 24, c & 0xFF_FFFF);
            match d >> 10 & 63 {
                33 if self.orden.espera.load(Acquire) == de => self.orden.fin.store(HECHO | (codigo as u64) << 32 | ranura as u64, Release),
                32 => {
                    let dci = (d >> 16 & 31) as usize;
                    let canales = s.canales.get(ranura).and_then(|c| c.as_ref());
                    let cinta = canales.and_then(|c| c.cinta.coge().as_ref().filter(|c| c.0 == dci).map(|c| c.1.clone()));
                    if let Some(c) = cinta {
                        c.suceso(de, codigo, falta);
                    } else if let Some(m) = canales {
                        let m = &m.m[dci];
                        let ultimo = m.espera.load(Acquire) == de;
                        if ultimo || !matches!(codigo, BIEN | CORTO) {
                            // en una orden, lo que faltó de los datos se ha sabido antes que el cierre
                            let falta = falta.max(m.falta.swap(0, Relaxed));
                            m.fin.store(HECHO | (codigo as u64) << 32 | falta as u64, Release);
                        } else if codigo == CORTO {
                            m.falta.store(falta, Relaxed);
                        }
                    }
                }
                _ => {}
            }
            s.i += 1;
            if s.i == SUCESOS {
                (s.i, s.ciclo) = (0, s.ciclo ^ 1);
            }
        }
        if s.i != antes {
            self.rt.pon64(0x38, (s.dma.fisica() as u64 + s.i as u64 * 16) | 8);
        }
    }
    /// Una orden al propio controlador. Devuelve la ranura que diga.
    fn manda(&self, a: u64, que: u32) -> Resultado<u8> {
        let mut o = self.ordenes.coge();
        self.orden.fin.store(0, Relaxed);
        self.orden.espera.store(o.sitio(), Release);
        o.mete(a as u32, (a >> 32) as u32, 0, que);
        self.db.pon(0, 0);
        let t = ahora() + 3000;
        loop {
            self.recoge();
            let f = self.orden.fin.load(Acquire);
            if f != 0 {
                return match (f >> 32) as u32 & 0xFF { BIEN => Ok(f as u8), c => { self.ultimo.store((que >> 10 & 63) << 8 | c, Relaxed); Err(Fallo::Malo) } };
            }
            if ahora() > t {
                registro!("{}: el controlador no contesta a la orden {}", self.nombre, que >> 10 & 63);
                return Err(Fallo::Tarde);
            }
            schedule();
        }
    }
}

/// Lo que guarda el controlador de un aparato. Se suelta cuando lo han soltado el aparato y todos sus canales.
struct Sitio { m: &'static Xhci, num: u8, marchas: Comun<Marchas>, entrada: Turno<Entrada>, salida: Dma }
struct Entrada { dma: Dma, abiertos: u32 }
pub struct Ranura { pub num: u8, s: Comun<Sitio> }
pub struct Canal { s: Comun<Sitio>, dci: usize, punto: Punto, anillo: Cerrojo<Anillo>, pedido: AtomicUsize, cfg: (u32, u32) }
const NADA: usize = usize::MAX;

impl Drop for Sitio {
    fn drop(&mut self) {
        let _ = self.m.manda(0, SIN_RANURA | (self.num as u32) << 24);
        self.m.contextos.pon64(self.num as usize * 8, 0);
        let c = self.m.sucesos.coge().canales[self.num as usize].take();
        drop(c); // ya sin el cerrojo
    }
}
impl Sitio {
    fn orden(&self, que: u32, dci: usize) -> Resultado<()> { self.m.manda(0, que | (dci as u32) << 16 | (self.num as u32) << 24).map(drop) }
    /// Cambia lo que el controlador sabe del aparato: `f` rellena los contextos.
    fn cambia(&self, que: u32, f: impl FnOnce(&mut Entrada, usize)) -> Resultado<()> {
        let (mut e, k) = (self.entrada.coge(), self.m.cuanto);
        e.dma.borra(0, 33 * k);
        (0..8).for_each(|w| e.dma.pon32(k + w * 4, self.salida.lee32(w * 4)));
        e.dma.pon32(k + 12, 0);
        f(&mut e, k);
        self.m.manda(e.dma.fisica() as u64, que | (self.num as u32) << 24).map(drop)
    }
    fn canal(&self, dci: usize, cfg: (u32, u32), anillo: u32) -> Resultado<()> {
        let r = self.cambia(CONFIGURA, |e, k| {
            let antes = e.abiertos & 1 << dci;
            e.abiertos |= 1 << dci;
            e.dma.pon32(0, antes);
            e.dma.pon32(4, 1 | 1 << dci);
            e.dma.pon32(k, e.dma.lee32(k) & !(31 << 27) | (31 - e.abiertos.leading_zeros()) << 27);
            let c = k * (dci + 1);
            e.dma.pon32(c, cfg.0);
            e.dma.pon32(c + 4, cfg.1);
            e.dma.pon64(c + 8, anillo as u64 | 1);
            let paquete = cfg.1 >> 16;
            // lo que suele ocupar una entrada y lo que se reserva en el cable cada vez
            e.dma.pon32(c + 16, match cfg.1 >> 3 & 3 { 3 => paquete | paquete << 16, 1 => (paquete | paquete << 16) * (1 + (cfg.1 >> 8 & 0xFF)), _ => 1024 });
        });
        if r.is_err() {
            self.entrada.coge().abiertos &= !(1 << dci);
        }
        r
    }
}
impl Sitio {
    /// El controlador olvida un canal, y con él lo que tenía reservado.
    fn olvida(&self, dci: usize) {
        let _ = self.cambia(CONFIGURA, |e, k| {
            e.abiertos &= !(1 << dci);
            e.dma.pon32(0, 1 << dci);
            e.dma.pon32(4, 1);
            e.dma.pon32(k, e.dma.lee32(k) & !(31 << 27) | (31 - e.abiertos.leading_zeros()) << 27);
        });
    }
}
impl Ranura {
    /// Da de alta un aparato recién enchufado. `tt`: la ranura y la toma del concentrador que traduce para él.
    /// `callada`: todavía no se le da dirección, y se le habla por la 0.
    pub fn nueva(m: &'static Xhci, vel: Velocidad, tt: Option<(u8, u8)>, raiz: u8, ruta: u32, callada: bool) -> Resultado<(Ranura, Canal)> {
        let num = m.manda(0, RANURA)?;
        if num == 0 || num as usize > RANURAS {
            return Err(Fallo::Malo);
        }
        let marchas: Comun<Marchas> = Comun::nuevo(Default::default());
        let s = Sitio { m, num, marchas: marchas.clone(), entrada: Turno::nuevo(Entrada { dma: Dma::nueva(33 * m.cuanto), abiertos: 2 }), salida: Dma::nueva(32 * m.cuanto) };
        m.contextos.pon64(num as usize * 8, s.salida.fisica() as u64);
        m.sucesos.coge().canales[num as usize] = Some(marchas);
        let (v, paquete) = match vel { Velocidad::Plena => (1, 8), Velocidad::Baja => (2, 8), Velocidad::Alta => (3, 64), Velocidad::Super => (4, 512) };
        let anillo = Anillo::nuevo();
        s.cambia(DIRECCION | if callada { CALLADA } else { 0 }, |e, k| {
            e.dma.pon32(4, 3);
            e.dma.pon32(k, ruta | v << 20 | 1 << 27);
            e.dma.pon32(k + 4, (raiz as u32) << 16);
            e.dma.pon32(k + 8, tt.map_or(0, |(r, t)| r as u32 | (t as u32) << 8));
            e.dma.pon32(k * 2 + 4, 3 << 1 | 4 << 3 | paquete << 16);
            e.dma.pon64(k * 2 + 8, anillo.dma.fisica() as u64 | 1);
            e.dma.pon32(k * 2 + 16, 8);
        })?;
        let s = Comun::nuevo(s);
        Ok((Ranura { num, s: s.clone() }, Canal { s, dci: 1, punto: Punto::cero(paquete as u16), anillo: Cerrojo::nuevo(anillo), pedido: AtomicUsize::new(NADA), cfg: (0, 0) }))
    }
    /// La dirección que le ha dado el controlador.
    pub fn direccion(&self) -> u8 { self.s.salida.lee32(12) as u8 }
    /// Cuánto cabe de verdad en un paquete de las órdenes.
    pub fn paquete_cero(&self, paquete: u16) -> Resultado<()> {
        let k = self.s.m.cuanto;
        let antes = self.s.salida.lee32(k + 4);
        if paquete == 0 || antes >> 16 == paquete as u32 {
            return Ok(());
        }
        self.s.cambia(EVALUA, |e, k| {
            e.dma.pon32(4, 2);
            (0..8).for_each(|w| e.dma.pon32(k * 2 + w * 4, self.s.salida.lee32(k + w * 4)));
            e.dma.pon32(k * 2 + 4, antes & 0xFFFF | (paquete as u32) << 16);
        })
    }
    /// Es un concentrador con esas tomas. `piensa`: lo que tarda en traducir, si es de los rápidos.
    pub fn es_hub(&self, tomas: u8, piensa: u8) -> Resultado<()> {
        self.s.cambia(CONFIGURA, |e, k| {
            e.dma.pon32(4, 1);
            e.dma.pon32(k, e.dma.lee32(k) | 1 << 26);
            e.dma.pon32(k + 4, e.dma.lee32(k + 4) & 0xFF_FFFF | (tomas as u32) << 24);
            e.dma.pon32(k + 8, e.dma.lee32(k + 8) & !(3 << 16) | (piensa as u32) << 16);
        })
    }
    pub fn abre(&self, vel: Velocidad, punto: Punto) -> Resultado<Canal> {
        let dci = punto.num as usize * 2 + punto.entra as usize;
        if !(2..32).contains(&dci) {
            return Err(Fallo::Malo);
        }
        let cada = match punto.clase {
            Clase::Aviso if vel >= Velocidad::Alta => punto.cada.clamp(1, 16) as u32 - 1,
            // en milisegundos; el controlador lo quiere como potencia de dos de 125 microsegundos
            Clase::Aviso => (punto.cada.max(1) as u32 * 8).ilog2().clamp(3, 10),
            _ => 0,
        };
        let tipo = if punto.clase == Clase::Aviso { 3 } else { 2 } + if punto.entra { 4 } else { 0 };
        let anillo = Anillo::nuevo();
        let cfg = (cada << 16, 3 << 1 | tipo << 3 | (punto.paquete as u32) << 16);
        self.s.canal(dci, cfg, anillo.dma.fisica())?;
        Ok(Canal { s: self.s.clone(), dci, punto, anillo: Cerrojo::nuevo(anillo), pedido: AtomicUsize::new(NADA), cfg })
    }
}

/// Un canal por el que van llegando paquetes a su hora. Cada entrada del anillo es un octavo de milisegundo, y hay 64 ms preparados.
pub struct Flujo { s: Comun<Sitio>, dci: usize, por_marco: usize, paquetes: u32, anillo: Dma, datos: Caja<[Dma; ENTRADAS / 8]>, cinta: Comun<Cinta>, puestos: u64, leidos: u64 }
impl Ranura {
    /// `por_marco`: lo que puede llegar en cada octavo de milisegundo, en uno, dos o tres paquetes.
    pub fn continuo(&self, punto: Punto, por_marco: usize) -> Resultado<Flujo> {
        let dci = punto.num as usize * 2 + punto.entra as usize;
        let paquetes = por_marco.div_ceil((punto.paquete as usize).max(1)) as u32;
        if !(2..32).contains(&dci) || !punto.entra || !(1..=3).contains(&paquetes) || self.s.marchas.cinta.coge().is_some() {
            return Err(Fallo::Malo);
        }
        let mut hay = true;
        let datos = Caja::nueva(core::array::from_fn(|_| Dma::si_hay(por_marco * 8).unwrap_or_else(|| { hay = false; Dma::nueva(4096) })));
        if !hay {
            return Err(Fallo::Malo);
        }
        let anillo = Dma::nueva((ENTRADAS + 1) * 16);
        anillo.pon64(ENTRADAS * 16, anillo.fisica() as u64);
        let cinta = Comun::nuevo(Cinta { base: anillo.fisica() as u64, fin: [const { AtomicU32::new(0) }; ENTRADAS], van: AtomicU64::new(0), en_seco: AtomicBool::new(false) });
        // sin reintentos: lo que no llega a su hora ya no sirve
        self.s.canal(dci, ((punto.cada.clamp(1, 16) as u32 - 1) << 16, 5 << 3 | (paquetes - 1) << 8 | (punto.paquete as u32) << 16), anillo.fisica())?;
        *self.s.marchas.cinta.coge() = Some((dci, cinta.clone()));
        Ok(Flujo { s: self.s.clone(), dci, por_marco, paquetes, anillo, datos, cinta, puestos: 0, leidos: 0 })
    }
}
impl Flujo {
    fn arma(&mut self) {
        let (i, ciclo) = ((self.puestos % ENTRADAS as u64) as usize, 1 ^ (self.puestos / ENTRADAS as u64) as u32 & 1);
        self.anillo.pon64(i * 16, self.datos[i / 8].fisica() as u64 + (i % 8 * self.por_marco) as u64);
        self.anillo.pon32(i * 16 + 8, self.por_marco as u32);
        // en cuanto toque, avisando siempre, y cuántos paquetes lleva la última tanda (que es la única)
        self.anillo.pon32(i * 16 + 12, CONTINUA | 1 << 31 | AVISA | AVISA_CORTO | (self.paquetes - 1) << 16 | ciclo);
        if i == ENTRADAS - 1 {
            self.anillo.pon32(ENTRADAS * 16 + 12, VUELTA | 2 | ciclo);
        }
        self.puestos += 1;
    }
    fn timbre(&self) { self.s.m.db.pon(self.s.num as usize * 4, self.dci as u32) }
    pub fn anda(&mut self) -> Resultado<()> {
        while self.puestos < ENTRADAS as u64 {
            self.arma();
        }
        self.timbre();
        Ok(())
    }
    /// Da, en orden, los paquetes que han llegado desde la última vez. `None`: aquí faltan.
    pub fn recoge(&mut self, f: &mut dyn FnMut(Option<&[u8]>)) {
        self.s.m.recoge();
        let en_seco = self.cinta.en_seco.swap(false, AcqRel);
        let van = self.cinta.van.load(Acquire);
        if van == self.leidos && !en_seco {
            return;
        }
        while self.leidos < van {
            let i = (self.leidos % ENTRADAS as u64) as usize;
            let r = self.cinta.fin[i].swap(0, AcqRel);
            let en = i % 8 * self.por_marco;
            f(match r >> 16 & 0xFF {
                BIEN | CORTO => { let n = self.por_marco.saturating_sub(r as u16 as usize); Some(&self.datos[i / 8].bytes(en + n)[en..]) }
                _ => None,
            });
            self.arma();
            self.leidos += 1;
        }
        if en_seco {
            f(None); // se quedó sin sitio donde dejarlos
        }
        self.timbre();
    }
}
impl Drop for Flujo {
    fn drop(&mut self) {
        let _ = self.s.orden(DETEN, self.dci);
        self.s.olvida(self.dci);
        let c = self.s.marchas.cinta.coge().take();
        drop(c);
    }
}

impl Canal {
    pub fn punto(&self) -> Punto { self.punto }
    pub fn tope(&self, fisica: u32) -> usize { 0x1_0000 - (fisica as usize & 0xFFFF) }
    fn marcha(&self) -> &Marcha { &self.s.marchas.m[self.dci] }
    fn pide_algo(&self, n: usize, mete: impl FnOnce(&mut Anillo) -> u64) -> Resultado<()> {
        if self.pedido.compare_exchange(NADA, n, AcqRel, Relaxed).is_err() {
            return Err(Fallo::Malo);
        }
        let m = self.marcha();
        m.falta.store(0, Relaxed);
        m.fin.store(0, Relaxed);
        m.espera.store(mete(&mut self.anillo.coge()), Release); // el controlador no la mira hasta que se le toca el timbre
        self.s.m.db.pon(self.s.num as usize * 4, self.dci as u32);
        Ok(())
    }
    pub fn pide(&self, fisica: u32, n: usize) -> Resultado<()> {
        if n > self.tope(fisica) {
            return Err(Fallo::Malo);
        }
        self.pide_algo(n, |a| a.mete(fisica, 0, n as u32, NORMAL | AVISA | AVISA_CORTO))
    }
    pub fn pide_orden(&self, orden: &[u8; 8], fis_datos: u32, n: usize) -> Resultado<()> {
        let [a, b, c, d, e, f, g, h] = *orden;
        let entra = a & 0x80 != 0;
        self.pide_algo(n, |r| {
            let tipo = match (n, entra) { (0, _) => 0, (_, true) => 3, _ => 2 };
            r.mete(u32::from_le_bytes([a, b, c, d]), u32::from_le_bytes([e, f, g, h]), 8, ORDEN | 1 << 6 | tipo << 16);
            if n != 0 {
                r.mete(fis_datos, 0, n as u32, DATOS | AVISA_CORTO | (entra as u32) << 16);
            }
            r.mete(0, 0, 0, CIERRE | AVISA | if entra && n != 0 { 0 } else { 1 << 16 })
        })
    }
    pub fn mira(&self) -> Option<Resultado<usize>> {
        let n = self.pedido.load(Acquire);
        if n == NADA {
            return Some(Err(Fallo::Malo));
        }
        let m = self.marcha();
        if m.fin.load(Acquire) == 0 {
            self.s.m.recoge();
        }
        let f = m.fin.load(Acquire);
        if f == 0 {
            return None;
        }
        let r = match (f >> 32) as u32 & 0xFF {
            BIEN | CORTO => Ok(n.saturating_sub(f as u32 as usize)),
            c => {
                self.s.m.ultimo.store(c, Relaxed);
                let _ = self.s.orden(LEVANTA, self.dci);
                self.situa();
                Err(if c == PARADO { Fallo::Parado } else { Fallo::Cable })
            }
        };
        self.pedido.store(NADA, Release);
        Some(r)
    }
    /// Que siga por lo próximo que se le pida, y no por lo que dejó a medias.
    fn situa(&self) {
        let aqui = { let a = self.anillo.coge(); a.sitio() | a.ciclo as u64 };
        let _ = self.s.m.manda(aqui, SITUA | (self.dci as u32) << 16 | (self.s.num as u32) << 24);
    }
    pub fn para(&self) {
        if self.pedido.load(Acquire) == NADA {
            return;
        }
        if self.s.orden(DETEN, self.dci).is_err() {
            let _ = self.s.orden(LEVANTA, self.dci); // se había parado él solo
        }
        self.situa();
        self.pedido.store(NADA, Release);
    }
    pub fn recuenta(&self) {
        self.para();
        if self.dci > 1 {
            let nuevo = Anillo::nuevo();
            let f = nuevo.dma.fisica();
            let _viejo = core::mem::replace(&mut *self.anillo.coge(), nuevo); // se suelta cuando el controlador ya usa el otro
            let _ = self.s.canal(self.dci, self.cfg, f);
        }
    }
}
impl Drop for Canal {
    fn drop(&mut self) { self.para() }
}

pub fn arranca(p: &Pci) -> Option<Xhci> {
    static CUENTA: AtomicUsize = AtomicUsize::new(0);
    let nombre = ["xhci0", "xhci1", "xhci2", "xhci3"].get(CUENTA.fetch_add(1, Relaxed))?;
    // en los Intel con los dos controladores, las tomas están al principio en el USB 2: se pasan todas a este. Los de Skylake ya no lo
    // tienen, y esos registros son otra cosa
    if p.id().0 == 0x8086 && super::pci::todos().iter().any(|q| q.id().0 == 0x8086 && q.es(0x0C, 3, 0x20)) {
        p.pon(0xD8, p.lee(0xDC));
        p.pon(0xD0, p.lee(0xD4));
    }
    p.despierta();
    const N: usize = 0x1_0000;
    let cap = Registros::nuevos(p.zona(0), N);
    let (hcs1, hcs2, hcc) = (cap.lee(4), cap.lee(8), cap.lee(16));
    let (tomas, hechas) = ((hcs1 >> 24) as usize, (hcs1 & 0xFF).min(RANURAS as u32));
    let (o, r, d) = (cap.lee8(0) as usize, (cap.lee(0x18) & !31) as usize, (cap.lee(0x14) & !3) as usize);
    if o + toma(tomas) > N || r + 0x40 > N || d + 4 * (RANURAS + 1) > N {
        registro!("{}: sus registros no estan donde se esperaba", nombre);
        return None;
    }
    let (op, rt, db) = (cap.desde(o), cap.desde(r), cap.desde(d));
    // si la BIOS se entendió con lo que hay en cada una, se ve aquí: el bit 1, y la velocidad en los bits 10 a 13
    let mut v = [0u32; 16];
    v.iter_mut().take(tomas).enumerate().for_each(|(i, v)| *v = op.lee(toma(i)));
    registro!("{}: como lo deja la BIOS: tomas {:x?}", nombre, &v[..tomas.min(16)]);
    // que la BIOS lo suelte
    let mut x = (hcc >> 16) as usize * 4;
    while x != 0 && x + 8 <= N {
        let v = cap.lee(x);
        if v & 0xFF == 1 {
            cap.pon(x, v | 1 << 24);
            for _ in 0..200 {
                if cap.lee(x) & 1 << 16 == 0 {
                    break;
                }
                msleep(5);
            }
            cap.pon(x + 4, cap.lee(x + 4) & 0xE1EE);
        }
        let n = (v >> 8 & 0xFF) as usize * 4;
        x = if n == 0 { 0 } else { x + n };
    }
    let hasta = |veces, f: &dyn Fn() -> bool| (0..veces).any(|_| f() || { msleep(2); false });
    op.pon(MANDO, op.lee(MANDO) & !1);
    hasta(200, &|| op.lee(ESTADO) & 1 != 0);
    op.pon(MANDO, op.lee(MANDO) | 2);
    if !hasta(500, &|| op.lee(MANDO) & 2 == 0) || !hasta(500, &|| op.lee(ESTADO) & 1 << 11 == 0) {
        registro!("{}: no se reinicia", nombre);
        return None;
    }
    p.enciende(true, false);
    op.pon(0x38, hechas);
    let contextos = Dma::nueva(4096);
    let borrador = ((hcs2 >> 27 & 31) | (hcs2 >> 21 & 31) << 5) as usize;
    if borrador != 0 {
        // memoria que el controlador quiere para él, para siempre
        let tabla = Dma::nueva(borrador * 8);
        for i in 0..borrador {
            let d = Dma::nueva(4096);
            tabla.pon64(i * 8, d.fisica() as u64);
            core::mem::forget(d);
        }
        contextos.pon64(0, tabla.fisica() as u64);
        core::mem::forget(tabla);
    }
    op.pon64(0x30, contextos.fisica() as u64);
    let ordenes = Anillo::nuevo();
    op.pon64(0x18, ordenes.sitio() | 1);
    let (dma, tabla) = (Dma::nueva(SUCESOS * 16), Dma::nueva(64));
    tabla.pon64(0, dma.fisica() as u64);
    tabla.pon64(8, SUCESOS as u64);
    rt.pon(0x28, 1);
    rt.pon64(0x38, dma.fisica() as u64);
    rt.pon64(0x30, tabla.fisica() as u64);
    op.pon(MANDO, op.lee(MANDO) | 1);
    hasta(100, &|| op.lee(ESTADO) & 1 == 0);
    for i in 0..tomas {
        if op.lee(toma(i)) & 1 << 9 == 0 {
            op.pon(toma(i), op.lee(toma(i)) & NEUTRO | 1 << 9); // dar corriente
        }
    }
    msleep(30);
    let sucesos = Cerrojo::nuevo(Sucesos { dma, _tabla: tabla, i: 0, ciclo: 1, canales: [const { None }; RANURAS + 1] });
    Some(Xhci { nombre, op, rt, db, tomas, cuanto: if hcc & 4 != 0 { 64 } else { 32 }, contextos, ordenes: Turno::nuevo(ordenes), orden: Marcha::default(), sucesos, ultimo: AtomicU32::new(0), otra_vez: AtomicU64::new(0) })
}
