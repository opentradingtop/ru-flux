//! USB 1.1 (OHCI): los controladores "compañeros" de NVIDIA, AMD y otros. De ellos cuelgan el teclado y el panel táctil de los MacBook
//! de 2009 y 2010. Escrito a partir de la norma abierta OpenHCI 1.0a.
//!
//! Cada canal tiene una página: al principio, su cola (`ED`), y después una rueda de bloques (`TD`). Detrás de lo último pedido hay siempre
//! uno vacío, que marca el final: para pedir más se rellena ese y se corre el final. Por dónde va la cola lo lleva el controlador, y con
//! ella en marcha no se le toca; si un paquete es par o impar, también, en el bit 1 de ese mismo sitio. Un bloque mueve de una vez todo
//! lo que cabe en dos páginas de memoria.
use super::{Arbol, Cola, Toma, Velocidad};
use crate::aparatos::{Comun, Dma, Registros};
use crate::cerrojo::{Cerrojo, Turno};
use crate::cpu::udelay;
use crate::pci::Pci;
use crate::registro;
use crate::tareas::msleep;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use ru_usb::descriptores::{Clase, Punto};
use ru_usb::{Fallo, Resultado};

const MANDO: usize = 0x04;
const ORDENES: usize = 0x08;
const SUCESOS: usize = 0x0C;
const SIN_AVISAR: usize = 0x14;
const COMUNICA: usize = 0x18;
const ORDENES_ED: usize = 0x20;
const ORDENES_AHORA: usize = 0x24;
const MASIVAS_ED: usize = 0x28;
const MASIVAS_AHORA: usize = 0x2C;
const MARCO: usize = 0x34;
const PERIODO: usize = 0x40;
const RAIZ_A: usize = 0x48;
const RAIZ: usize = 0x50;
const TOMA: usize = 0x54;
/// Bits de `MANDO`: qué listas recorre, en marcha, y que lo tiene la BIOS.
const AVISOS_SI: u32 = 1 << 2;
const ORDENES_SI: u32 = 1 << 4;
const MASIVAS_SI: u32 = 1 << 5;
const EN_MARCHA: u32 = 2 << 6;
const DE_LA_BIOS: u32 = 1 << 8;
/// Bits de una toma. Los de aviso se borran escribiendo un 1.
const HAY: u32 = 1;
const ABIERTA: u32 = 2;
const REINICIA: u32 = 1 << 4;
const CORRIENTE: u32 = 1 << 8;
const LENTA: u32 = 1 << 9;
const HA_CAMBIADO: u32 = 1 << 16;
const REINICIADA: u32 = 1 << 20;
const AVISOS: u32 = 0x1F_0000;
/// En `SUCESOS`: ha dejado en la memoria que comparte la lista de los bloques terminados. Y dónde la deja.
const HAY_HECHOS: u32 = 2;
const HECHOS: usize = 0x84;

const ED_FIN: usize = 4;
const ED_VA: usize = 8;
const ED_SIGUE: usize = 12;
const ED_QUIETO: u32 = 1 << 14;
const PARADO: u32 = 1;
const IMPAR: u32 = 2;
const RUEDA: usize = 64;
const fn td(i: usize) -> usize { 64 + i % RUEDA * 16 }
/// Bits de un bloque: vale que llegue corto, no hace falta decir enseguida que ha terminado, y sin empezar.
const TD_CORTO: u32 = 1 << 18;
const TD_CALLADO: u32 = 7 << 21;
const TD_NUEVO: u32 = 15 << 28;
const PONE: u32 = 0;
const SALE: u32 = 1;
const ENTRA: u32 = 2;

pub struct Ohci {
    nombre: &'static str, r: Registros, tomas: usize,
    avisos: Turno<Arbol>, ordenes: Turno<Cola>, masivas: Turno<Cola>,
    mando: Cerrojo<u32>, comunica: Dma, pub dirs: super::Dirs, pub sitio: (u32, u32, u32), pub ultimo: AtomicU32,
    /// Veces que ha habido que arreglar lo que ha dejado escrito: el final de una cola que vuelve atrás, y un bloque terminado sin apuntar.
    raros: [AtomicU32; 2],
}
/// Cuántos bloques, desde el `en`, y cuál lleva los datos. Si no hay nada pedido, el `en` es el vacío. `pasado`: desde cuándo se ve que el
/// controlador ya va por delante sin haber apuntado cómo ha ido.
#[derive(Clone, Copy, Default)]
struct Pedido { bloques: usize, datos: Option<usize>, fisica: u32, n: usize, en: usize, pasado: u64 }
impl Pedido { fn nada(en: usize) -> Pedido { Pedido { en: en % RUEDA, ..Pedido::default() } } }
pub struct Canal { m: &'static Ohci, q: Comun<Dma>, rama: usize, punto: Punto, pedido: Cerrojo<Pedido> }

impl Ohci {
    pub fn nombre(&self) -> &'static str { self.nombre }
    pub fn tomas(&self) -> usize { self.tomas }

    pub fn mira_toma(&self, i: usize, sigue: bool) -> Toma {
        let r = TOMA + i * 4;
        let v = self.r.lee(r);
        if v & AVISOS != 0 {
            self.r.pon(r, v & AVISOS);
        }
        if v & HAY == 0 {
            return Toma::Fuera;
        }
        if sigue {
            return if v & HA_CAMBIADO != 0 { Toma::Fuera } else { Toma::Igual };
        }
        msleep(100);
        self.reinicia(i);
        let v = self.r.lee(r);
        self.r.pon(r, v & AVISOS);
        match (v & HAY != 0, v & ABIERTA != 0) {
            (false, _) => Toma::Fuera,
            (true, true) => Toma::Entra(if v & LENTA != 0 { Velocidad::Baja } else { Velocidad::Plena }),
            _ => {
                registro!("{}: la toma {} no se enciende ({:x})", self.nombre, i + 1, v);
                Toma::Falla
            }
        }
    }
    pub fn estado(&self, i: usize) -> u32 { self.r.lee(TOMA + i * 4) }
    /// Cada reinicio dura 10 ms y la norma USB pide 50 seguidos.
    pub fn reinicia(&self, i: usize) {
        let r = TOMA + i * 4;
        for _ in 0..5 {
            if self.r.lee(r) & HAY == 0 {
                return;
            }
            self.r.pon(r, REINICIA);
            if !(0..50).any(|_| { msleep(2); self.r.lee(r) & REINICIADA != 0 }) {
                registro!("{}: la toma {} no se reinicia ({:x})", self.nombre, i + 1, self.r.lee(r));
                return;
            }
            self.r.pon(r, REINICIADA);
        }
        msleep(20);
    }
    pub fn apaga(&self, i: usize) { self.r.pon(TOMA + i * 4, HAY) } // al escribirlo, este bit es el de apagarla
    pub fn abre(&'static self, dir: u8, vel: Velocidad, punto: Punto) -> Resultado<Canal> {
        let q = Comun::nuevo(Dma::nueva(4096));
        let sentido = match punto.clase { Clase::Control => 0, _ if punto.entra => ENTRA, _ => SALE };
        q.pon32(0, (punto.paquete as u32 & 0x7FF) << 16 | ((vel == Velocidad::Baja) as u32) << 13 | sentido << 11 | (punto.num as u32 & 15) << 7 | dir as u32 & 127);
        q.pon32(ED_FIN, q.fisica() + td(0) as u32);
        q.pon32(ED_VA, q.fisica() + td(0) as u32);
        let rama = match self.lista(punto.clase) { Some(l) => l.coge().mete(&q).map(|_| 0), None => self.avisos.coge().mete(&q, punto.cada as usize) }?;
        Ok(Canal { m: self, q, rama, punto, pedido: Cerrojo::nuevo(Pedido::default()) })
    }
    /// En cuál de las dos listas va, si no es de los que avisan.
    fn lista(&self, c: Clase) -> Option<&Turno<Cola>> { match c { Clase::Control => Some(&self.ordenes), Clase::Masiva => Some(&self.masivas), _ => None } }
    /// Para el registro: los registros que dicen si el controlador está en marcha y cómo reparte el tiempo, y lo que ha habido que arreglar.
    pub fn retrato(&self) -> [u32; 8] {
        let [a, b, c, d, e, f] = [MANDO, SUCESOS, MARCO, 0x3C, PERIODO, 0x44].map(|r| self.r.lee(r));
        [a, b, c, d, e, f, self.raros[0].load(Relaxed), self.raros[1].load(Relaxed)]
    }
    /// Recoge la lista de los bloques terminados, para que pueda dejar la siguiente. Lo que dice no hace falta, que se mira en cada cola, pero
    /// todos los sistemas la recogen, y no es cosa de ser el único que no lo hace.
    pub fn recoge(&self) {
        if self.r.lee(SUCESOS) & HAY_HECHOS != 0 {
            self.comunica.pon32(HECHOS, 0);
            self.r.pon(SUCESOS, HAY_HECHOS);
        }
    }
    fn raro(&self, cual: usize, que: &str) {
        if self.raros[cual].fetch_add(1, Relaxed) == 0 { registro!("{}: {}: se arregla", self.nombre, que) }
    }
    /// Las dos listas que no son de avisos se recorren solo cuando se le dice que hay algo.
    fn avisa(&self, c: Clase) { match c { Clase::Control => self.r.pon(ORDENES, 2), Clase::Masiva => self.r.pon(ORDENES, 4), _ => {} } }
    fn cambia(&self, quita: u32, pon: u32) {
        let mut m = self.mando.coge();
        *m = *m & !quita | pon;
        self.r.pon(MANDO, *m);
    }
}

impl Canal {
    pub fn punto(&self) -> Punto { self.punto }
    /// Lo que queda hasta el final de la página siguiente, en paquetes enteros. De salida, 32 como mucho: en un milisegundo no caben más de
    /// 19, y el controlador de QEMU se para si un bloque lleva más.
    pub fn tope(&self, fisica: u32) -> usize {
        let p = self.punto.paquete.max(1) as usize;
        let caben = (8192 - (fisica as usize & 4095)) / p;
        p * if self.punto.clase == Clase::Masiva && !self.punto.entra { caben.min(32) } else { caben }
    }
    fn fis(&self, i: usize) -> u32 { self.q.fisica() + td(i) as u32 }
    /// `cuenta`: el número del paquete; si no se dice, sigue por donde iba el canal.
    /// `ultimo`: el que acaba lo que se pide.
    fn bloque(&self, i: usize, que: u32, cuenta: Option<bool>, fisica: u32, n: usize, ultimo: bool) {
        let t = td(i);
        self.q.pon32(t, TD_NUEVO | if ultimo { 0 } else { TD_CALLADO } | TD_CORTO | que << 19 | cuenta.map_or(0, |c| 1 << 25 | (c as u32) << 24));
        self.q.pon32(t + 4, if n == 0 { 0 } else { fisica });
        self.q.pon32(t + 8, self.fis(i + 1));
        self.q.pon32(t + 12, if n == 0 { 0 } else { fisica + n as u32 - 1 });
    }
    /// Apunta lo que se va a pedir y dice en qué bloque empieza. Falla si hay otra cosa a medias, o no cabe.
    fn empieza(&self, p: Pedido) -> Resultado<usize> {
        let mut o = self.pedido.coge();
        if o.bloques != 0 || p.n > self.tope(p.fisica) {
            return Err(Fallo::Malo);
        }
        *o = Pedido { en: o.en, ..p };
        Ok(o.en)
    }
    /// Corre el final hasta detrás de lo pedido: con eso el controlador lo ve.
    fn lanza(&self) {
        let p = *self.pedido.coge();
        self.q.pon32(ED_FIN, self.fis(p.en + p.bloques));
        self.m.avisa(self.punto.clase);
    }
    pub fn pide(&self, fisica: u32, n: usize) -> Resultado<()> {
        let en = self.empieza(Pedido { bloques: 1, datos: Some(0), fisica, n, ..Pedido::default() })?;
        self.bloque(en, if self.punto.entra { ENTRA } else { SALE }, None, fisica, n, true);
        self.lanza();
        Ok(())
    }
    pub fn pide_orden(&self, entra: bool, fis_orden: u32, fis_datos: u32, n: usize) -> Resultado<()> {
        let hay = n != 0;
        let en = self.empieza(Pedido { bloques: 2 + hay as usize, datos: hay.then_some(1), fisica: fis_datos, n, ..Pedido::default() })?;
        self.bloque(en, PONE, Some(false), fis_orden, 8, false);
        if hay {
            self.bloque(en + 1, if entra { ENTRA } else { SALE }, Some(true), fis_datos, n, false);
        }
        self.bloque(en + 1 + hay as usize, if entra && hay { SALE } else { ENTRA }, Some(true), 0, 0, true);
        self.lanza();
        Ok(())
    }
    pub fn mira(&self) -> Option<Resultado<usize>> {
        let mut p = self.pedido.coge();
        if p.bloques == 0 {
            return Some(Err(Fallo::Malo));
        }
        let (va, fin) = (self.q.lee32(ED_VA), self.fis(p.en + p.bloques));
        let (en, bloques) = (p.en, p.bloques);
        let codigo = |i: usize| self.q.lee32(td(en + i)) >> 28;
        // parado por un error; o al final, y con todos los bloques ya apuntados: cuál de las dos cosas escribe antes depende del fabricante
        if va & PARADO == 0 && va & !15 != fin {
            if self.q.lee32(ED_FIN) & !15 != fin {
                self.q.pon32(ED_FIN, fin); // ha guardado una copia vieja de la cola encima de la nueva: no sabe que hay algo pedido
                self.m.raro(0, "una cola ha vuelto atras");
                self.m.avisa(self.punto.clase);
            }
            return None;
        }
        let sin_apuntar = va & PARADO == 0 && (0..bloques).any(|i| codigo(i) >= 14);
        if sin_apuntar {
            // ya va por delante, pero no ha apuntado el bloque. Si no lo hace en un rato, no lo va a hacer
            let t = crate::entrada::ahora();
            if p.pasado == 0 { p.pasado = t.max(1) }
            if t < p.pasado + 20 {
                return None;
            }
            self.m.raro(1, "un bloque terminado sin apuntar");
        }
        if va & PARADO != 0 { udelay(2) }
        let mal = (0..p.bloques).map(codigo).find(|c| *c != 0 && *c < 14);
        if mal.is_some() || va & PARADO != 0 {
            self.m.ultimo.store((0..p.bloques).fold(va << 12, |v, i| v | codigo(i) << (4 * i)), Relaxed);
        }
        let r = match mal {
            None if va & PARADO != 0 => Err(Fallo::Cable),
            None => Ok(p.datos.map_or(0, |i| match self.q.lee32(td(p.en + i) + 4) {
                0 => p.n,
                // no ha apuntado ni cuánto ha traído, pero lo ha traído; y si cabe en un paquete es un informe, que siempre mide lo mismo
                hasta if sin_apuntar && hasta == p.fisica && p.n <= self.punto.paquete as usize => p.n,
                hasta => (hasta.wrapping_sub(p.fisica) as usize).min(p.n),
            })),
            Some(4) => Err(Fallo::Parado),
            Some(_) => Err(Fallo::Cable),
        };
        if va & PARADO != 0 {
            self.q.pon32(ED_VA, fin | self.q.lee32(ED_VA) & IMPAR); // parada, el controlador no la mira: se puede tocar
        }
        *p = Pedido::nada(p.en + p.bloques);
        Some(r)
    }
    /// Olvida lo que haya pedido. Con la cola quieta, se la deja al final. `de_cero`: y empezando a contar los paquetes.
    fn recoloca(&self, de_cero: bool) {
        let ed = self.q.lee32(0);
        self.q.pon32(0, ed | ED_QUIETO);
        msleep(3); // puede estar a mitad de un milisegundo con él
        let mut p = self.pedido.coge();
        // si el bloque se queda a medias, él sabe por qué paquete iba
        let (va, a_medias) = (self.q.lee32(ED_VA), self.q.lee32(td(p.en)));
        let impar = if de_cero { 0 } else if p.bloques != 0 && self.punto.clase != Clase::Control && va & !15 == self.fis(p.en) && a_medias >> 25 & 1 != 0 { a_medias >> 23 } else { va };
        *p = Pedido::nada(p.en + p.bloques);
        self.q.pon32(ED_FIN, self.fis(p.en));
        self.q.pon32(ED_VA, self.fis(p.en) | impar & IMPAR);
        self.q.pon32(0, ed);
    }
    pub fn para(&self) {
        if self.pedido.coge().bloques != 0 {
            self.recoloca(false);
        }
    }
    pub fn recuenta(&self) { self.recoloca(true) }
    /// Con un canal que lleva un rato callado: se para la lista de los avisos y se pone lo pedido en el bloque siguiente, para que el
    /// controlador lo lea todo otra vez, aunque se hubiera perdido por otro sitio. Si ya ha terminado con lo pedido, se deja como está. Dice si
    /// hay que volver a pedir.
    pub fn refresca(&self) -> bool {
        if self.punto.clase != Clase::Aviso {
            return false;
        }
        let ed = self.q.lee32(0);
        self.q.pon32(0, ed | ED_QUIETO);
        self.m.cambia(AVISOS_SI, 0);
        msleep(3);
        let mut p = self.pedido.coge();
        let va = self.q.lee32(ED_VA);
        let espera = p.bloques != 0 && va & PARADO == 0 && va & !15 != self.fis(p.en + p.bloques);
        if espera {
            *p = Pedido::nada(p.en + p.bloques);
            self.q.pon32(ED_FIN, self.fis(p.en));
            self.q.pon32(ED_VA, self.fis(p.en) | va & IMPAR);
        }
        drop(p);
        self.q.pon32(0, ed);
        self.m.cambia(0, AVISOS_SI);
        espera
    }
    /// Para el registro: la cola y el bloque en el que está.
    pub fn retrato(&self) -> [u32; 8] {
        let t = td(self.pedido.coge().en);
        [0, ED_FIN, ED_VA, ED_SIGUE, t, t + 4, t + 8, t + 12].map(|i| self.q.lee32(i))
    }
}
impl Drop for Canal {
    fn drop(&mut self) {
        self.q.pon32(0, self.q.lee32(0) | ED_QUIETO);
        let Some(l) = self.m.lista(self.punto.clase) else {
            msleep(3);
            self.m.avisos.coge().saca(self.rama, &self.q);
            msleep(3);
            return;
        };
        let mut l = l.coge();
        // con la lista parada, el controlador no se queda apuntando a una cola que ya no está
        let (si, ahora) = if self.punto.clase == Clase::Control { (ORDENES_SI, ORDENES_AHORA) } else { (MASIVAS_SI, MASIVAS_AHORA) };
        self.m.cambia(si, 0);
        msleep(3);
        l.saca(&self.q);
        self.m.r.pon(ahora, 0);
        self.m.cambia(0, si);
        self.m.avisa(self.punto.clase); // por si otro tenía algo pedido
        drop(l);
        msleep(3);
    }
}

pub fn arranca(p: &Pci) -> Option<Ohci> {
    static CUENTA: AtomicUsize = AtomicUsize::new(0);
    let nombre = ["ohci0", "ohci1", "ohci2", "ohci3", "ohci4", "ohci5", "ohci6", "ohci7"].get(CUENTA.fetch_add(1, Relaxed))?;
    if p.zona(0) == 0 {
        registro!("{}: sin registros", nombre);
        return None;
    }
    p.despierta();
    let r = Registros::nuevos(p.zona(0), 4096);
    if r.lee(0) & 0xFF == 0xFF {
        registro!("{}: no contesta", nombre);
        return None;
    }
    if r.lee(MANDO) & DE_LA_BIOS != 0 {
        r.pon(ORDENES, 1 << 3); // que la BIOS lo suelte
        let _ = (0..100).any(|_| { msleep(5); r.lee(MANDO) & DE_LA_BIOS == 0 });
    }
    r.pon(SIN_AVISAR, !0);
    let marco = match r.lee(MARCO) & 0x3FFF { 0 => 0x2EDF, n => n };
    r.pon(MANDO, 0);
    msleep(50);
    r.pon(ORDENES, 1);
    if !(0..50).any(|_| { udelay(20); r.lee(ORDENES) & 1 == 0 }) {
        registro!("{}: no se reinicia", nombre);
        return None;
    }
    p.enciende(true, false);
    let cabeza = || {
        let q = Dma::nueva(4096);
        q.pon32(0, ED_QUIETO);
        Cola::en(q, ED_SIGUE, 0)
    };
    let (avisos, ordenes, masivas, comunica) = (Arbol::nuevo(cabeza), cabeza(), cabeza(), Dma::nueva(4096));
    for i in 0..32 {
        comunica.pon32(i * 4, avisos.por_donde(i));
    }
    r.pon(COMUNICA, comunica.fisica());
    r.pon(ORDENES_ED, ordenes.cabeza());
    r.pon(ORDENES_AHORA, 0);
    r.pon(MASIVAS_ED, masivas.cabeza());
    r.pon(MASIVAS_AHORA, 0);
    // cuánto dura el milisegundo, lo más que cabe en un paquete y cuándo les toca a los avisos. Antes de ponerlo en marcha; pero hay algunos
    // que entonces no hacen caso, y a esos se les repite después
    let reparte = || {
        r.pon(MARCO, (r.lee(MARCO) & 1 << 31) ^ 1 << 31 | (marco - 210) * 6 / 7 << 16 | marco);
        r.pon(PERIODO, marco * 9 / 10);
    };
    reparte();
    let mando = 3 | AVISOS_SI | ORDENES_SI | MASIVAS_SI | EN_MARCHA;
    r.pon(MANDO, mando); // antes de 2 ms desde el reinicio
    if r.lee(MARCO) >> 16 & 0x7FFF == 0 || r.lee(PERIODO) == 0 {
        registro!("{}: no se queda con el reparto del tiempo: se repite", nombre);
        reparte();
    }
    let a = r.lee(RAIZ_A);
    let tomas = ((a & 0xFF) as usize).clamp(1, 15);
    r.pon(RAIZ, 1 << 16);
    (0..tomas).for_each(|i| r.pon(TOMA + i * 4, CORRIENTE));
    msleep(((a >> 24) as u64 * 2).clamp(100, 500));
    if r.lee(MANDO) >> 6 & 3 != 2 {
        registro!("{}: no arranca ({:x})", nombre, r.lee(MANDO));
        return None;
    }
    Some(Ohci {
        nombre, r, tomas, avisos: Turno::nuevo(avisos), ordenes: Turno::nuevo(ordenes), masivas: Turno::nuevo(masivas),
        mando: Cerrojo::nuevo(mando), comunica, dirs: super::Dirs::nuevas(), sitio: p.sitio(), ultimo: AtomicU32::new(0), raros: [const { AtomicU32::new(0) }; 2],
    })
}
