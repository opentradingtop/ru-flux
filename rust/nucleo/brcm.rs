//! El WiFi de los MacBook de 2008 a 2010: la tarjeta Broadcom BCM4322 (14e4:432b). Por dentro es un chip con varias piezas (lo común,
//! el enlace con el equipo y la radio) unidas por un bus suyo, y desde fuera se ve una cada vez, por una ventana. La radio la mueve un
//! programa de Broadcom que se le carga al encenderla. Ese programa no va en Ru Flux: se lee de `ZUNZUN/FIRMWARE/`, como el de Intel
//! (cuáles valen está en `rust/broadcom/programa.rs`).
//!
//! Cómo se habla con la tarjeta se ha sacado leyendo los controladores de Linux (`b43`, `ssb`, y `brcmsmac`, el de la propia
//! Broadcom); el código es propio. Lo que no toca la máquina (los ajustes de la radio, cómo van las tramas, a qué velocidad) está en
//! `rust/broadcom`, comprobado en el Mac contra esos controladores. Sin interrupciones: la tarea del WiFi mira cada milisegundo.
use crate::aparatos::{Caja, Dma, Registros};
use crate::cpu::udelay;
use crate::entrada::ahora;
use crate::pci::Pci;
use crate::registro;
use crate::tareas::msleep;
use core::fmt::Write;
use ru_broadcom::memoria::{self, Memoria};
use ru_broadcom::programa::{Programa, Valor};
use ru_broadcom::radio::{Radio, Tarjeta};
use ru_broadcom::ritmo::Ritmo;
use ru_broadcom::tramas::{self, VELOCIDADES};
use ru_wifi::tramas::{self as aire, Red};

type Hecho<T = ()> = Result<T, &'static str>;

// ---------- el bus de dentro del chip ----------

/// Configuración PCI: qué pieza se ve por la ventana, y las patas que encienden el cristal y el reloj.
const VENTANA: i32 = 0x80;
const PATAS_ENTRAN: i32 = 0xb0;
const PATAS: i32 = 0xb4;
const PATAS_SALEN: i32 = 0xb8;
const CRISTAL: u32 = 0x40;
const RELOJ: u32 = 0x80;

/// Lo que hay al final de los registros de todas las piezas: cómo va su bus, qué avisa, y su encendido.
const BUS: u16 = 0xf90;
const AVISA: u16 = 0xf94;
const ENCENDIDO: u16 = 0xf98;
const SITUACION: u16 = 0xf9c;
const ID_BAJO: u16 = 0xff8;
const ID_ALTO: u16 = 0xffc;
// bits de ENCENDIDO
const EN_REPOSO: u32 = 1;
const CON_RELOJ: u32 = 1 << 16;
const RELOJ_SEGUIDO: u32 = 1 << 17;
// los que son solo de la radio
const RADIO_RELOJ: u32 = 1 << 18;
const RADIO_REPOSO: u32 = 1 << 19;
const PROGRAMA_RELOJ: u32 = 1 << 20;
const ANCHO_20: u32 = 1 << 22;
const BANDA_24: u32 = 1 << 29;
// de SITUACION
const MEMORIA_64: u32 = 1 << 28;

// La pieza común: quién es, qué sabe, y la que reparte la corriente y los relojes (la PMU).
const CO_CHIP: u16 = 0x00;
const CO_SABE: u16 = 0x04;
const CO_PATAS: u16 = 0x6c;
const CO_RELOJ: u16 = 0xc0;
const PMU: u16 = 0x600;
const PMU_SABE: u16 = 0x604;
const PMU_ESTADO: u16 = 0x608;
const PMU_HAY: u16 = 0x60c;
const PMU_MINIMO: u16 = 0x618;
const PMU_MAXIMO: u16 = 0x61c;
const PMU_MANDO: u16 = 0x650;
const PMU_MANDO_DATO: u16 = 0x654;
const PMU_RELOJ: u16 = 0x660;
const PMU_RELOJ_DATO: u16 = 0x664;

// ---------- la pieza de la radio ----------

const CONTROL: u16 = 0x120;
const AVISOS: u16 = 0x128;
const AVISOS_CUALES: u16 = 0x12c;
const PLANTILLA: u16 = 0x130;
const PLANTILLA_DATO: u16 = 0x134;
const FALLO_PROGRAMA: u16 = 0x154;
const INTERRUPTOR: u16 = 0x158;
const SABE: u16 = 0x15c;
const COMUN: u16 = 0x160;
const COMUN_DATO: u16 = 0x164;
const COMUN_DATO2: u16 = 0x166;
const ENVIADA: u16 = 0x170;
/// Qué reloj tiene cada pieza, y cuál pide (está en el mismo sitio en la común).
const RELOJES: u16 = 0x1e0;
const ENVIADA2: u16 = 0x174;
const FILTRO: u16 = 0x420;
const FILTRO_DATO: u16 = 0x422;
const CLAVES_CUANTAS: u16 = 0x43c;
const FRENO: u16 = 0x490;
const PATAS_PROGRAMA: u16 = 0x49e;
const FARO_ANTES: u16 = 0x612;
const AZAR: u16 = 0x65a;
const RANURA: u16 = 0x684;
const TURNOS: u16 = 0x688;
const DESPERTAR: u16 = 0x6a8;
/// Los avisos de cada motor de memoria, y cuáles se piden.
const fn motor_avisos(m: u16) -> u16 { 0x20 + 8 * m }
const MOTOR_AVISOS: [u32; 6] = [0x1fc00, 0xdc00, 0xdc00, 0x1dc00, 0xdc00, 0xdc00];
/// Lo que un motor no perdona: no ha podido leer sus descriptores o los datos.
const MOTOR_ROTO: u32 = 1 << 10 | 1 << 11 | 1 << 12 | 1 << 14 | 1 << 15;
const SIN_HUECOS: u32 = 1 << 13;

// bits de CONTROL
const ANDA: u32 = 1;
const PROGRAMA_ANDA: u32 = 2;
const PROGRAMA_AL_PRINCIPIO: u32 = 4;
const CON_COMUN: u32 = 1 << 8;
const CON_REGISTROS: u32 = 1 << 10;
const PATAS_LIBRES: u32 = 3 << 14;
const CON_PUNTO: u32 = 1 << 17;
const SER_PUNTO: u32 = 1 << 18;
const TODOS_LOS_FAROS: u32 = 1 << 20;
const TODO_LO_DEMAS: u32 = 0xf << 21;
const AHORRA: u32 = 1 << 25;
const DESPIERTA: u32 = 1 << 26;
const SIN_LISTA_DORMIDOS: u32 = 1 << 30;
const MODO_G: u32 = 1 << 31;
// de AVISOS
const PARADO: u32 = 1;
const FALLO_ENVIO: u32 = 1 << 9;
const FALLO_RADIO: u32 = 1 << 11;
const DE_MOTORES: u32 = 1 << 15;
const DEL_PROGRAMA: u32 = 1 << 27;
const AVISOS_PEDIDOS: u32 = 1 << 2 | 1 << 5 | 1 << 6 | FALLO_ENVIO | FALLO_RADIO | DE_MOTORES | 1 << 16 | 1 << 18 | DEL_PROGRAMA | 1 << 28 | 1 << 29;

/// La memoria que se comparte con el programa va por zonas; estas son las que se usan.
#[derive(Clone, Copy, PartialEq)]
enum Zona { Instrucciones = 0, Comun = 1, Cuentas = 2, Claves = 4 }
/// Al escribir, pasar solo a la palabra siguiente.
const SEGUIDAS: u32 = 0x100;
// Sitios de la zona común (en bytes)
const C_RANURA: u16 = 0x10;
const C_REVISION: u16 = 0x16;
const C_ACUSE_MODO: u16 = 0x22;
const C_ESTADO: u16 = 0x40;
const C_RESERVA: [u16; 2] = [0x44, 0x46];
const C_RADIO: [u16; 2] = [0x50, 0x52];
const C_FARO_MODO: u16 = 0x54;
const C_CLAVES: u16 = 0x56;
const C_BANDERAS: [u16; 3] = [0x5e, 0x60, 0x62];
const C_RESPUESTA_TIEMPO: u16 = 0x74;
const C_DESPERTAR: u16 = 0x94;
const C_FARO_ANTES: u16 = 0x96;
const C_SABE: [u16; 2] = [0xc0, 0xc2];
const C_RESPUESTA_MODO: u16 = 0x188;
/// Cómo se manda cada velocidad: primero las normales y luego las antiguas; y a cuál se contesta a cada una.
const C_VELOCIDADES: [u16; 2] = [0x1c0, 0x200];
const C_CONTESTA: [u16; 2] = [0x1e0, 0x220];
const C_TURNOS: u16 = 0x240;
const C_CLAVES_CUAL: u16 = 0x5d4;
// lo que se le pide al programa
const B_BLUETOOTH: u32 = 1 << 4;
const B_TURNOS: u32 = 1 << 8;
const B_SIN_RELOJ_LENTO: u32 = 1 << 10;
const B_ENLACE_LENTO: u32 = 1 << 19;
const B_BLUETOOTH_OTRAS: u32 = 1 << 24;
const B_SIN_FARO: u32 = 1 << 26;
// particularidades de la placa que tocan aquí
const PLACA_BLUETOOTH: u32 = 1;
const PLACA_AMPLIFICADOR: u32 = 2;
const PLACA_CRISTAL_FIJO: u32 = 0x20;
const PLACA_BLUETOOTH_OTRAS: u32 = 0x4000;

/// Un motor de memoria: los de envío, y (el primero) el de recepción.
const fn motor(m: u16) -> u16 { 0x200 + 0x40 * m }
const M_RECIBE: u16 = 0x20;
const M_MANDO: u16 = 0x0;
const M_HASTA: u16 = 0x4;
const M_ANILLO: u16 = 0x8;
const M_ANILLO_ALTO: u16 = 0xc;
const M_POR: u16 = 0x10;
/// Por PCI Express, la memoria del equipo se ve desde el chip con este bit en la mitad alta de la dirección.
const EL_EQUIPO: u32 = 0x8000_0000;
// descriptores
const D_ULTIMO: u32 = 1 << 28;
const D_AVISA: u32 = 1 << 29;
const D_ACABA: u32 = 1 << 30;
const D_EMPIEZA: u32 = 1 << 31;

/// Cómo se la prepara antes de echar a andar su programa.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Manera {
    /// Como hace la propia Broadcom con esta radio: con el reloj rápido puesto, y reiniciando también el que la radio lleva por su cuenta.
    Entera,
    /// Como `b43`, el controlador de Linux, que no hace nada de eso. Con la tarjeta recién encendida, basta.
    Corta,
}
impl Manera {
    fn otra(self) -> Manera { if self == Manera::Entera { Manera::Corta } else { Manera::Entera } }
}

/// Una pieza del chip: en qué sitio está y su revisión.
#[derive(Clone, Copy)]
struct Pieza { sitio: u8, rev: u8 }

/// La tarjeta: sus registros, y lo que hay que recordar para hablar con ella.
struct Chip {
    p: &'static Pci,
    r: Registros,
    /// La pieza que se ve ahora por la ventana.
    se_ve: u8,
    comun: Pieza,
    radio: Pieza,
    enlace: Pieza,
    /// Cuántos han pedido que el programa esté parado: anda cuando no lo pide nadie.
    parado: u32,
    no_para: u32,
    /// Ha dejado de contestar.
    muda: bool,
}
impl Chip {
    // ---- registros ----
    fn mira(&mut self, sitio: u8) {
        if self.se_ve == sitio {
            return;
        }
        let quiero = 0x1800_0000 + sitio as u32 * 0x1000;
        for _ in 0..50 {
            self.p.pon(VENTANA, quiero);
            if self.p.lee(VENTANA) == quiero {
                self.se_ve = sitio;
                return;
            }
            udelay(10);
        }
        self.muda = true;
    }
    fn lee_de(&mut self, z: Pieza, dir: u16) -> u32 {
        self.mira(z.sitio);
        self.r.lee(dir as usize)
    }
    fn pon_en(&mut self, z: Pieza, dir: u16, v: u32) {
        self.mira(z.sitio);
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        self.r.pon(dir as usize, v);
    }
    fn cambia_en(&mut self, z: Pieza, dir: u16, quita: u32, pon: u32) {
        let v = self.lee_de(z, dir);
        self.pon_en(z, dir, v & !quita | pon);
    }
    fn cambia(&mut self, dir: u16, quita: u32, pon: u32) { self.cambia_en(self.radio, dir, quita, pon) }
    /// Espera a que `(registro & bits) == v`, mirando cada 10 µs (hasta 10 ms).
    fn hasta(&mut self, z: Pieza, dir: u16, bits: u32, v: u32) -> bool {
        for _ in 0..1000 {
            if self.lee_de(z, dir) & bits == v {
                return true;
            }
            udelay(10);
        }
        false
    }

    // ---- encender y apagar una pieza ----
    fn enciende_pon(&mut self, z: Pieza, v: u32) {
        self.pon_en(z, ENCENDIDO, v);
        self.lee_de(z, ENCENDIDO);
        udelay(1);
    }
    fn enciende_cambia(&mut self, z: Pieza, quita: u32, pon: u32) {
        let v = self.lee_de(z, ENCENDIDO);
        self.enciende_pon(z, v & !quita | pon);
    }
    /// El bit con el que una pieza deja de atender al bus depende de la revisión del bus.
    fn rechaza(&mut self, z: Pieza) -> u32 { if self.lee_de(z, ID_BAJO) >> 28 == 1 { 4 } else { 2 } }
    fn apaga(&mut self, z: Pieza, suyos: u32) {
        const RECHAZA: u32 = 1 << 25;
        const OCUPADO: u32 = 3 << 23;
        if self.lee_de(z, ENCENDIDO) & EN_REPOSO != 0 {
            return;
        }
        let rechaza = self.rechaza(z);
        if self.lee_de(z, ENCENDIDO) & CON_RELOJ != 0 {
            self.pon_en(z, ENCENDIDO, rechaza | CON_RELOJ);
            self.hasta(z, ENCENDIDO, rechaza, rechaza);
            self.hasta(z, SITUACION, 4, 0);
            let pide = self.lee_de(z, ID_BAJO) & 0x80 != 0;
            if pide {
                self.cambia_en(z, BUS, 0, RECHAZA);
                self.hasta(z, BUS, OCUPADO, 0);
            }
            self.enciende_pon(z, RELOJ_SEGUIDO | CON_RELOJ | rechaza | EN_REPOSO | suyos);
            if pide {
                self.cambia_en(z, BUS, RECHAZA, 0);
            }
        }
        self.enciende_pon(z, rechaza | EN_REPOSO | suyos);
    }
    fn enciende(&mut self, z: Pieza, suyos: u32) {
        self.apaga(z, suyos);
        self.enciende_pon(z, EN_REPOSO | CON_RELOJ | RELOJ_SEGUIDO | suyos);
        if self.lee_de(z, SITUACION) & 1 != 0 {
            self.pon_en(z, SITUACION, 0);
        }
        // errores que quedaran apuntados de antes
        if self.lee_de(z, BUS) & (3 << 17) != 0 {
            self.cambia_en(z, BUS, 3 << 17, 0);
        }
        self.enciende_pon(z, CON_RELOJ | RELOJ_SEGUIDO | suyos);
        self.enciende_pon(z, CON_RELOJ | suyos);
    }
    fn encendida(&mut self, z: Pieza) -> bool { self.lee_de(z, ENCENDIDO) & (CON_RELOJ | 7) == CON_RELOJ }

    // ---- la memoria que se comparte con el programa ----
    fn zona(&mut self, z: Zona, palabra: u16, mas: u32) { self.pon32(COMUN, (z as u32 | mas) << 16 | palabra as u32) }
    fn lee_comun(&mut self, dir: u16) -> u16 {
        self.zona(Zona::Comun, dir >> 2, 0);
        self.lee16(if dir & 2 != 0 { COMUN_DATO2 } else { COMUN_DATO })
    }
    fn lee_comun32(&mut self, dir: u16) -> u32 {
        self.zona(Zona::Comun, dir >> 2, 0);
        self.lee32(COMUN_DATO)
    }
    fn pon_comun32(&mut self, dir: u16, v: u32) {
        self.zona(Zona::Comun, dir >> 2, 0);
        self.pon32(COMUN_DATO, v);
    }
    fn pon_cuenta(&mut self, cual: u16, v: u16) {
        self.zona(Zona::Cuentas, cual, 0);
        self.pon16(COMUN_DATO, v);
    }
    fn banderas(&mut self, quita: u32, pon: u32) {
        let v = self.lee_comun(C_BANDERAS[0]) as u32 | (self.lee_comun(C_BANDERAS[1]) as u32) << 16;
        let v = v & !quita | pon;
        self.comparte(C_BANDERAS[0], v as u16);
        self.comparte(C_BANDERAS[1], (v >> 16) as u16);
    }

    // ---- el chip entero ----
    /// Enciende el cristal y el reloj, si no lo estaban ya.
    fn enciende_cristal(&mut self) {
        if self.p.lee(PATAS_ENTRAN) & CRISTAL != 0 {
            return;
        }
        self.p.pon(PATAS, self.p.lee(PATAS) | CRISTAL | RELOJ);
        self.p.pon(PATAS_SALEN, self.p.lee(PATAS_SALEN) | CRISTAL | RELOJ);
        msleep(1);
        self.p.pon(PATAS, self.p.lee(PATAS) & !RELOJ);
        msleep(5);
        // al encenderse queda apuntado un error que no es
        self.p.pon(0x04, self.p.lee(0x04) & 0xffff | 1 << 27);
    }
    /// Mira qué piezas tiene el chip.
    fn piezas(&mut self) -> Hecho {
        let id = self.lee_de(self.comun, CO_CHIP);
        let n = (id >> 24 & 0xf) as u8;
        let mut lista = ru_comun::Cadena::<120>::nueva();
        let (mut radio, mut enlace) = (None, None);
        for sitio in 0..n.clamp(1, 16) {
            let v = self.lee_de(Pieza { sitio, rev: 0 }, ID_ALTO);
            let (codigo, rev) = ((v >> 4 & 0x8ff) as u16, (v & 0xf | v >> 8 & 0x70) as u8);
            let _ = write!(lista, " {codigo:x}/{rev}");
            match codigo {
                0x800 if sitio == 0 => self.comun.rev = rev,
                0x812 if radio.is_none() => radio = Some(Pieza { sitio, rev }),
                0x820 => enlace = Some(Pieza { sitio, rev }),
                _ => {}
            }
        }
        registro!("wifi: chip {:x} rev {} (variante {}), piezas{}", id & 0xffff, id >> 16 & 0xf, id >> 20 & 0xf, lista.texto());
        if self.muda || id == u32::MAX {
            return Err("la tarjeta no contesta");
        }
        if id & 0xffff != 0x4322 {
            return Err("esa tarjeta Broadcom no se sabe llevar");
        }
        self.radio = radio.ok_or("a la tarjeta le falta la radio")?;
        self.enlace = enlace.ok_or("la tarjeta no va por PCI Express")?;
        if self.radio.rev != 16 { Err("la radio de esa tarjeta no se sabe llevar") } else { Ok(()) }
    }
    /// La corriente y los relojes comunes.
    fn corriente(&mut self) -> Hecho {
        let c = self.comun;
        let sabe = self.lee_de(c, CO_SABE);
        if c.rev >= 20 {
            self.pon_en(c, 0x58, 0);
            self.pon_en(c, 0x5c, 0);
        }
        if sabe & 1 << 28 == 0 {
            return Err("la tarjeta no reparte la corriente como se esperaba");
        }
        let pmu = self.lee_de(c, PMU_SABE);
        const ESPERA_SIN_RELOJ: u32 = 1 << 9;
        if pmu & 0xff == 1 { self.cambia_en(c, PMU, ESPERA_SIN_RELOJ, 0) } else { self.cambia_en(c, PMU, 0, ESPERA_SIN_RELOJ) }
        if pmu & 0xff == 2 {
            self.reloj(10, 0x3800_05c0);
        }
        if sabe & 1 << 18 != 0 && c.rev >= 10 {
            self.cambia_en(c, CO_RELOJ, 0xffff_0000, 0x4_0000);
        }
        let e = self.lee_de(c, PMU_ESTADO);
        registro!("wifi: lo común sabe {sabe:08x}, corriente rev {} estado {e:x}", pmu & 0xff);
        Ok(())
    }
    fn reloj(&mut self, cual: u32, v: u32) {
        self.pon_en(self.comun, PMU_RELOJ, cual);
        self.pon_en(self.comun, PMU_RELOJ_DATO, v);
    }
    /// La memoria de calibración: 220 palabras que se leen de dos en dos bytes.
    fn calibracion(&mut self) -> Hecho<Memoria> {
        let sabe = self.lee_de(self.comun, CO_SABE);
        let sitios = if self.comun.rev >= 31 { [0x800, 0x1000] } else { [0x1000, 0x800] };
        for vez in 0..2 {
            for sitio in sitios {
                self.mira(self.comun.sitio);
                let p: [u16; memoria::PALABRAS] = core::array::from_fn(|k| self.r.lee16(sitio + 2 * k));
                match memoria::entiende(&p) {
                    Ok(m) => {
                        registro!("wifi: calibración v{} leída en {sitio:x}", m.version);
                        return Ok(m);
                    }
                    Err(e) => registro!("wifi: en {sitio:x} no hay calibración ({e:?}; empieza por {:04x} {:04x} {:04x}, sabe {sabe:08x}, vez {vez})", p[0], p[1], p[2]),
                }
            }
            msleep(20);
        }
        Err("no se entiende la memoria de calibración de la tarjeta")
    }
    /// El enlace PCI Express con el equipo: lo que hay que arreglar al encenderlo, según su revisión.
    fn enlaza(&mut self) {
        let z = self.enlace;
        if !self.encendida(z) {
            self.enciende(z, 0);
        }
        // las primeras palabras de su calibración, que se guardan aquí, tienen que decir en qué sitio está
        self.mira(z.sitio);
        let v = self.r.lee16(0x800);
        if v >> 12 != z.sitio as u16 {
            self.r.pon16(0x800, v & 0xfff | (z.sitio as u16) << 12);
        }
        self.pon_en(z, AVISA, 0);
        self.linea_serie();
        let lee = |c: &mut Chip, r| {
            c.pon_en(z, 0x130, r);
            c.lee_de(z, 0x134)
        };
        if z.rev <= 1 {
            let v = lee(self, 0x4);
            self.pon_en(z, 0x130, 0x4);
            self.pon_en(z, 0x134, v | 8);
        }
        match z.rev {
            0 => {
                for (r, v) in [(2, 0x8128), (6, 0x0100), (7, 0x1466)] {
                    self.serie(0x1f, r, Some(v));
                }
            }
            1 => {
                let v = lee(self, 0x100);
                self.pon_en(z, 0x130, 0x100);
                self.pon_en(z, 0x134, v | 0x40);
            }
            3..=5 => self.linea_serie(),
            _ => {}
        }
        if z.rev >= 6 {
            self.mira(z.sitio);
            let v = self.r.lee16(0x80a);
            if v & 0x8000 == 0 {
                self.r.pon16(0x80a, v | 0x8000);
            }
        }
    }
    /// La polaridad de la línea, y que su reloj no se pare.
    fn linea_serie(&mut self) {
        let z = self.enlace;
        self.pon_en(z, 0x130, 0x204);
        let polaridad = if self.lee_de(z, 0x134) & 0x10 != 0 { 0xc0 } else { 0x80 };
        self.serie(0x1f, 1, Some(polaridad));
        let v = self.serie(0x1d, 1, None);
        if v & 0x4000 != 0 {
            self.serie(0x1d, 1, Some(v & !0x4000));
        }
    }
    /// Los registros de la línea serie, que van por un bus más pequeño: leer uno o, si se da `v`, escribirlo.
    fn serie(&mut self, aparato: u8, r: u8, v: Option<u16>) -> u16 {
        const MANDO: u16 = 0x128;
        const DATO: u16 = 0x12c;
        const EMPIEZA: u32 = 1 << 30 | 1 << 17;
        const ESCRIBE: u32 = 1 << 28;
        let z = self.enlace;
        let acaba = |c: &mut Chip, veces: u32| {
            udelay(10);
            for _ in 0..veces {
                if c.lee_de(z, MANDO) & 0x100 != 0 {
                    return true;
                }
                msleep(1);
            }
            false
        };
        self.pon_en(z, MANDO, 0x82);
        let (veces, donde) = if z.rev >= 10 {
            self.pon_en(z, DATO, EMPIEZA | ESCRIBE | 0x1f << 18 | (aparato as u32) << 4);
            acaba(self, 200);
            (200, 0)
        } else {
            (10, (aparato as u32) << 22)
        };
        self.pon_en(z, DATO, EMPIEZA | donde | (r as u32) << 18 | v.map_or(1 << 29, |v| ESCRIBE | v as u32));
        let mut o = 0;
        if acaba(self, veces) && v.is_none() {
            udelay(10);
            o = self.lee_de(z, DATO) as u16;
        }
        self.pon_en(z, MANDO, 0);
        o
    }

    // ---- la pieza de la radio ----
    /// El reloj rápido: tenerlo puesto (dice si llega), o dejar que lo pida el programa cuando le haga falta.
    fn reloj_rapido(&mut self, si: bool) -> bool {
        const PIDE: u32 = 2;
        const HAY: u32 = 1 << 17;
        self.cambia(RELOJES, PIDE, if si { PIDE } else { 0 });
        if !si {
            return true;
        }
        udelay(64);
        for _ in 0..1500 {
            if self.lee32(RELOJES) & HAY != 0 {
                return true;
            }
            udelay(10);
        }
        false
    }
    /// El reloj que la radio lleva por su cuenta, desde el principio.
    fn reinicia_reloj(&mut self) {
        let c = self.comun;
        self.pon_en(c, PMU_MANDO, 0);
        udelay(1);
        for v in [0, 4, 0] {
            self.cambia_en(c, PMU_MANDO_DATO, 4, v);
            udelay(1);
        }
    }
    /// La reinicia y la deja con sus relojes en marcha.
    fn reinicia(&mut self, manera: Manera) -> Hecho {
        let z = self.radio;
        if manera == Manera::Corta {
            self.enciende(z, BANDA_24 | RADIO_RELOJ | RADIO_REPOSO | ANCHO_20);
            msleep(2);
            let v = self.lee_de(z, ENCENDIDO) & !(RADIO_REPOSO | RADIO_RELOJ);
            self.enciende_pon(z, v | RELOJ_SEGUIDO);
            msleep(1);
            self.enciende_pon(z, v & !RELOJ_SEGUIDO | RADIO_RELOJ);
            msleep(1);
            self.cambia(CONTROL, 0, MODO_G | CON_REGISTROS);
        } else {
            if self.encendida(z) {
                self.reloj_rapido(true);
            }
            // al reiniciarse deja de pedirlo
            self.enciende(z, BANDA_24 | ANCHO_20);
            self.pon32(CONTROL, MODO_G | CON_REGISTROS | DESPIERTA);
            if !self.reloj_rapido(true) {
                let (r, c) = (self.lee32(RELOJES), self.lee_de(self.comun, PMU_ESTADO));
                registro!("wifi: el reloj rápido no llega ({r:08x}, corriente {c:08x})");
            }
            self.reinicia_reloj();
            self.enciende_cambia(z, 0, RADIO_REPOSO | RADIO_RELOJ);
            udelay(2);
            self.enciende_cambia(z, RADIO_REPOSO, RELOJ_SEGUIDO);
            self.enciende_cambia(z, RELOJ_SEGUIDO, 0);
        }
        self.parado = 1;
        let (e, s) = (self.lee_de(z, ENCENDIDO), self.lee_de(z, SITUACION));
        if self.muda || e == u32::MAX || e & (CON_RELOJ | EN_REPOSO) != CON_RELOJ {
            registro!("wifi: la radio no se enciende ({e:08x} {s:08x})");
            return Err("la radio de la tarjeta no se enciende");
        }
        if s & MEMORIA_64 == 0 {
            registro!("wifi: la radio no lleva la memoria como se esperaba ({s:08x})");
            return Err("la tarjeta no lee la memoria como se esperaba");
        }
        // que la memoria que se comparte guarde lo que se le da
        let antes = self.lee_comun32(0);
        for v in [0x55aa_aa55, 0xaa55_55aa] {
            self.pon_comun32(0, v);
            let queda = self.lee_comun32(0);
            if queda != v {
                registro!("wifi: la memoria de la tarjeta no guarda: {v:08x} se queda en {queda:08x}");
                return Err("la memoria de la tarjeta no guarda lo que se escribe");
            }
        }
        self.pon_comun32(0, antes);
        self.pon32(0x18c, 0);
        let v = (self.lee32(CONTROL) | MODO_G) & !DESPIERTA;
        if v != MODO_G | CON_REGISTROS {
            registro!("wifi: el control de la radio empieza en {v:08x}");
        }
        Ok(())
    }
    /// Lo que ayuda a saber por qué no anda.
    fn dice_estado(&mut self) {
        // por dónde va el programa: si da siempre lo mismo, espera algo que no llega
        let mut va = ru_comun::Cadena::<100>::nueva();
        for _ in 0..8 {
            let _ = write!(va, " {:x}", self.lee32(FALLO_PROGRAMA));
            udelay(50);
        }
        let (r, f, e) = (self.lee32(INTERRUPTOR), self.lee16(FRENO), self.lee_comun(C_ESTADO));
        registro!("wifi: el programa va por{}; estado {e}, freno {f:04x}, radio {r:08x}", va.texto());
        let (z, c) = (self.radio, self.comun);
        let [suyo, encendido, situacion, bus] = [RELOJES, ENCENDIDO, SITUACION, BUS].map(|d| self.lee_de(z, d));
        let [comun, estado, hay, minimo, maximo] = [RELOJES, PMU_ESTADO, PMU_HAY, PMU_MINIMO, PMU_MAXIMO].map(|d| self.lee_de(c, d));
        registro!("wifi: relojes {suyo:08x} {comun:08x}, corriente {estado:x} ({hay:x}, de {minimo:x} a {maximo:x}), pieza {encendido:08x} {situacion:08x} {bus:08x}");
    }
    /// Le carga su programa y lo echa a andar. Da su versión.
    fn carga(&mut self, p: &Programa, manera: Manera) -> Hecho<[u16; 4]> {
        let despierta = if manera == Manera::Entera { DESPIERTA } else { 0 };
        self.pon32(CONTROL, CON_REGISTROS | CON_COMUN | MODO_G | CON_PUNTO | despierta);
        self.cambia(CONTROL, 0, PROGRAMA_AL_PRINCIPIO);
        for k in 0..64 {
            self.pon_cuenta(k, 0);
        }
        for k in 0..2048 {
            self.comparte(k * 2, 0);
        }
        self.zona(Zona::Instrucciones, 0, SEGUIDAS);
        for i in p.instrucciones() {
            self.pon32(COMUN_DATO, i);
            udelay(10);
        }
        self.pon32(AVISOS, u32::MAX);
        self.cambia(CONTROL, PROGRAMA_AL_PRINCIPIO, PROGRAMA_ANDA);
        // cuando está listo, se para y lo dice
        let mut a = 0;
        for _ in 0..200 {
            msleep(5);
            a = self.lee32(AVISOS);
            if a & PARADO != 0 {
                break;
            }
        }
        if a == u32::MAX || a & PARADO == 0 {
            let c = self.lee32(CONTROL);
            self.dice_estado();
            self.cambia(CONTROL, PROGRAMA_ANDA, PROGRAMA_AL_PRINCIPIO);
            // si no arranca, saber si es que no se ha guardado bien
            let mut mal = 0;
            for (k, i) in p.instrucciones().enumerate() {
                self.zona(Zona::Instrucciones, k as u16, 0);
                mal += (self.lee32(COMUN_DATO) != i) as u32;
            }
            registro!("wifi: el programa no arranca, puesto en marcha de la manera {manera:?} (avisos {a:08x}, control {c:08x}); {mal} instrucciones mal de {}", p.cuantas());
            return Err("el programa de la tarjeta no arranca");
        }
        if a != PARADO {
            registro!("wifi: el programa arranca con otros avisos: {a:08x}");
        }
        self.lee32(AVISOS);
        Ok([0u16, 2, 4, 6].map(|d| self.lee_comun(d)))
    }
    /// Las patas del chip que maneja el programa.
    fn patas(&mut self, placa: u32) {
        self.cambia(CONTROL, PATAS_LIBRES, 0);
        let ampli = if placa & PLACA_AMPLIFICADOR != 0 { 0x200 } else { 0 };
        let v = self.lee16(PATAS_PROGRAMA);
        self.pon16(PATAS_PROGRAMA, v | 0xf | ampli as u16);
        self.cambia_en(self.comun, CO_PATAS, 0x1f | ampli, 0xf | ampli);
    }
    /// Despierto siempre: el programa solo se duerme si se le deja.
    fn despierto(&mut self) {
        self.cambia(CONTROL, AHORRA, DESPIERTA);
        self.lee32(CONTROL);
        for _ in 0..100 {
            if self.lee_comun(C_ESTADO) != 4 {
                break;
            }
            udelay(10);
        }
    }
    /// A quién se escucha: `cual` 0 es uno mismo y 3 el punto de acceso.
    fn filtra(&mut self, cual: u16, mac: [u8; 6]) {
        self.pon16(FILTRO, cual | 0x20);
        for p in mac.chunks_exact(2) {
            self.pon16(FILTRO_DATO, u16::from_le_bytes([p[0], p[1]]));
        }
    }
    /// Uno mismo y el punto de acceso, como los pone el programa en lo que manda él.
    fn plantilla(&mut self, yo: [u8; 6], punto: [u8; 6]) {
        self.filtra(3, punto);
        let mut b = [0; 12];
        b[..6].copy_from_slice(&yo);
        b[6..].copy_from_slice(&punto);
        for (k, p) in b.chunks_exact(4).enumerate() {
            self.pon32(PLANTILLA, 0x20 + 4 * k as u32);
            self.pon32(PLANTILLA_DATO, u32::from_le_bytes([p[0], p[1], p[2], p[3]]));
        }
    }
    /// Cuánto dura un turno en el aire, en microsegundos.
    fn ranura(&mut self, us: u16) {
        self.pon16(RANURA, 510 + us);
        self.comparte(C_RANURA, us);
    }
    /// A qué velocidad se contesta a cada una: la más rápida de las obligadas que no pase de ella y se module igual.
    fn contesta(&mut self, obligadas: u16) {
        let sitio = |de: [u16; 2], v: u8| de[!tramas::normal(v) as usize] + 2 * (tramas::codigo(v) as u16 & 0xf);
        for v in VELOCIDADES {
            let valen = |k: &usize| VELOCIDADES[*k] <= v && tramas::normal(VELOCIDADES[*k]) == tramas::normal(v);
            let suya = (0..12).filter(|k| obligadas >> k & 1 != 0).filter(valen).last();
            // si la red no obliga a ninguna de esas, las que todos tienen que saber
            let suya = suya.or_else(|| (0..12).filter(|&k| k < 4 || matches!(VELOCIDADES[k], 12 | 24 | 48)).filter(valen).last()).unwrap_or(0);
            let como = self.lee_comun(sitio(C_VELOCIDADES, VELOCIDADES[suya]));
            self.comparte(sitio(C_CONTESTA, v), como);
        }
    }
    /// Los turnos para hablar: los de una red sin prioridades, iguales para las cuatro colas.
    fn turnos(&mut self, por_colas: bool) {
        if !por_colas {
            self.banderas(B_TURNOS, 0);
            let v = self.lee16(TURNOS);
            self.pon16(TURNOS, v & !4);
            return;
        }
        const ESPERA: u16 = 2;
        const MENOS: u16 = 15;
        const MAS: u16 = 1023;
        for cola in 0..4 {
            let azar = self.lee16(AZAR) & MENOS;
            let sitio = C_TURNOS + 32 * cola;
            for (k, v) in [0, MENOS, MAS, MENOS, ESPERA, azar, azar + ESPERA].into_iter().enumerate() {
                self.comparte(sitio + 2 * k as u16, v);
            }
            // esto dice que han cambiado
            let v = self.lee_comun(sitio + 14);
            self.comparte(sitio + 14, v | 0x100);
            for k in 8..16 {
                self.comparte(sitio + 2 * k, 0);
            }
        }
        self.banderas(0, B_TURNOS);
        let v = self.lee16(TURNOS);
        self.pon16(TURNOS, v | 4);
    }
    /// Ninguna clave: cifra Ru Flux, no la tarjeta.
    fn sin_claves(&mut self) {
        let sitio = self.lee_comun(C_CLAVES) as u32 * 2;
        self.pon16(CLAVES_CUANTAS, 50);
        for k in 0..54u16 {
            self.comparte(C_CLAVES_CUAL + 2 * k, k << 4);
            for b in 0..8 {
                let d = sitio + 16 * k as u32 + 2 * b;
                if d < 0x1_0000 {
                    self.comparte(d as u16, 0);
                }
            }
            if k >= 4 {
                self.zona(Zona::Claves, (k - 4) * 2, 0);
                self.pon32(COMUN_DATO, 0);
                self.zona(Zona::Claves, (k - 4) * 2 + 1, 0);
                self.pon16(COMUN_DATO, 0);
            }
        }
    }

    // ---- los motores que leen y escriben la memoria del equipo ----
    fn motor_en(&mut self, dir: u16, vale: impl Fn(u32) -> bool) -> bool {
        for _ in 0..10 {
            let e = self.lee32(dir + M_POR) >> 28;
            if vale(e) {
                return true;
            }
            msleep(1);
        }
        false
    }
    /// Para el motor de envío `m`: primero que acabe lo que tuviera a medias.
    fn para_motor(&mut self, m: u16) -> bool {
        self.motor_en(motor(m), |e| matches!(e, 0 | 2 | 3));
        self.pon32(motor(m) + M_MANDO, 0);
        let bien = self.motor_en(motor(m), |e| e == 0);
        msleep(1);
        bien
    }
    fn para_recepcion(&mut self) -> bool {
        self.pon32(motor(0) + M_RECIBE + M_MANDO, 0);
        self.motor_en(motor(0) + M_RECIBE, |e| e == 0)
    }
    fn anillo(&mut self, dir: u16, mando: u32, anillo: &Dma) {
        self.pon32(dir + M_MANDO, mando);
        self.pon32(dir + M_ANILLO, anillo.fisica());
        self.pon32(dir + M_ANILLO_ALTO, EL_EQUIPO);
    }
}
/// Escribe el descriptor `k` de los `n` de un anillo.
fn descriptor(anillo: &Dma, k: usize, n: usize, fisica: u32, largo: usize, bits: u32) {
    let fin = if k == n - 1 { D_ULTIMO } else { 0 };
    for (i, v) in [bits | fin, largo as u32 & 0x1fff, fisica, EL_EQUIPO].into_iter().enumerate() {
        anillo.pon32(k * 16 + i * 4, v);
    }
}

/// Lo que la radio necesita de la tarjeta. Los registros son los de su pieza.
impl Tarjeta for Chip {
    fn lee16(&mut self, dir: u16) -> u16 {
        self.mira(self.radio.sitio);
        self.r.lee16(dir as usize)
    }
    fn pon16(&mut self, dir: u16, v: u16) {
        self.mira(self.radio.sitio);
        self.r.pon16(dir as usize, v);
    }
    fn lee32(&mut self, dir: u16) -> u32 { self.lee_de(self.radio, dir) }
    fn pon32(&mut self, dir: u16, v: u32) { self.pon_en(self.radio, dir, v) }
    fn espera(&mut self, us: u32) { udelay(us as u64) }
    fn para(&mut self, si: bool) {
        if !si {
            self.parado = self.parado.saturating_sub(1);
            if self.parado == 0 {
                self.cambia(CONTROL, 0, ANDA);
                self.pon32(AVISOS, PARADO);
                self.lee32(CONTROL);
                self.lee32(AVISOS);
                self.despierto();
            }
            return;
        }
        self.parado += 1;
        if self.parado > 1 {
            return;
        }
        self.despierto();
        self.cambia(CONTROL, ANDA, 0);
        self.lee32(CONTROL);
        // acaba lo que tuviera entre manos: casi siempre, en un momento
        for k in 0..75 {
            if self.lee32(AVISOS) & PARADO != 0 {
                return;
            }
            if k < 35 { udelay(10) } else { msleep(1) }
        }
        self.no_para += 1;
        if self.no_para <= 5 {
            let (a, e) = (self.lee32(AVISOS), self.lee_comun(C_ESTADO));
            registro!("wifi: el programa no se para (avisos {a:08x}, estado {e})");
        }
    }
    fn reloj_fijo(&mut self, si: bool) {
        self.cambia_en(self.radio, ENCENDIDO, RELOJ_SEGUIDO, if si { RELOJ_SEGUIDO } else { 0 });
    }
    fn reloj_programa(&mut self, si: bool) {
        self.cambia_en(self.radio, ENCENDIDO, PROGRAMA_RELOJ, if si { PROGRAMA_RELOJ } else { 0 });
    }
    fn esquiva(&mut self, si: bool) {
        for (cual, v) in [(0, 0x1110_0070), (1, 0x1014_140a), (5, 0x8888_8854), (2, if si { 0x0520_1828 } else { 0x0500_1828 })] {
            self.reloj(cual, v);
        }
        let c = self.comun;
        self.cambia_en(c, PMU, 0, 1 << 10);
        // y el de la radio, otra vez desde el principio
        self.reinicia_reloj();
    }
    fn comparte(&mut self, dir: u16, v: u16) {
        self.zona(Zona::Comun, dir >> 2, 0);
        self.pon16(if dir & 2 != 0 { COMUN_DATO2 } else { COMUN_DATO }, v);
    }
}

// ---------- las tramas que llegan ----------

/// Los huecos que llena la tarjeta, de una página cada uno y en bloques de 16; `por`: el que toca leer, y `hasta` cuál ha llegado ella.
const HUECOS: usize = 128;
const POR_BLOQUE: usize = 16;
const HUECO: usize = 38 + 2352;
struct Recepcion { anillo: Dma, bloques: [Dma; HUECOS / POR_BLOQUE], por: usize, hasta: usize, sin_decir: usize }
impl Recepcion {
    fn nueva() -> Hecho<Recepcion> {
        let b = || memoria(POR_BLOQUE * 4096);
        Ok(Recepcion { anillo: memoria(8192)?, bloques: [b()?, b()?, b()?, b()?, b()?, b()?, b()?, b()?], por: 0, hasta: 0, sin_decir: 0 })
    }
    fn hueco(&self, k: usize) -> (&Dma, usize) { (&self.bloques[k / POR_BLOQUE], k % POR_BLOQUE * 4096) }
    /// Deja un hueco como si nada: si la tarjeta dice que lo ha llenado y sigue así, es que no.
    fn limpia(&self, k: usize) {
        let (b, i) = self.hueco(k);
        b.pon32(i, 0);
        b.mete(i + 38, &[0xff; 8]);
    }
    fn arranca(&mut self, c: &mut Chip) {
        for k in 0..HUECOS {
            self.limpia(k);
            let (b, i) = self.hueco(k);
            descriptor(&self.anillo, k, HUECOS, b.fisica() + i as u32, HUECO, 0);
        }
        (self.por, self.hasta, self.sin_decir) = (0, 0, 0);
        let dir = motor(0) + M_RECIBE;
        c.anillo(dir, 38 << 1 | 1, &self.anillo);
        c.pon32(dir + M_HASTA, (HUECOS as u32 - 1) * 16);
    }
    /// Le dice a la tarjeta hasta dónde puede llenar: hasta el hueco de antes del que toca leer.
    fn dice(&mut self, c: &mut Chip) {
        self.sin_decir = 0;
        c.pon32(motor(0) + M_RECIBE + M_HASTA, ((self.por + HUECOS - 1) % HUECOS) as u32 * 16);
    }
    fn hay(&mut self, c: &mut Chip) -> bool {
        if self.por == self.hasta {
            self.hasta = (c.lee32(motor(0) + M_RECIBE + M_POR) & 0x1fff) as usize / 16 % HUECOS;
        }
        self.por != self.hasta
    }
    fn pasa(&mut self, c: &mut Chip) {
        self.limpia(self.por);
        self.por = (self.por + 1) % HUECOS;
        self.sin_decir += 1;
        if self.por == self.hasta || self.sin_decir >= HUECOS / 4 {
            self.dice(c);
        }
    }
}

// ---------- las que se mandan ----------

/// Los descriptores de un anillo de envío (dos por trama: lo de delante y la trama) y cuántas puede haber en camino.
const DESCRIPTORES: usize = 256;
const EN_CAMINO: usize = 32;
/// Dónde va la trama en su hueco: detrás de lo de delante.
const TRAMA: usize = 128;
#[derive(Clone, Copy)]
struct Puesta { v: [u8; 2], datos: bool, contestan: bool, nula: bool }
struct Cola {
    motor: u16,
    anillo: Dma,
    huecos: Dma,
    /// La próxima trama (de 0 a 127) y cuántas hay por delante de ella sin acabar.
    toca: usize,
    en_camino: usize,
    puestas: [Puesta; EN_CAMINO],
    /// Desde cuándo no se sabe nada de las que están en camino.
    desde: u64,
}
impl Cola {
    fn nueva(motor: u16) -> Hecho<Cola> {
        Ok(Cola { motor, anillo: memoria(8192)?, huecos: memoria(EN_CAMINO * 2048)?, toca: 0, en_camino: 0, puestas: [Puesta { v: [2; 2], datos: false, contestan: false, nula: false }; EN_CAMINO], desde: 0 })
    }
    fn arranca(&mut self, c: &mut Chip) {
        self.anillo.borra(0, 8192);
        (self.toca, self.en_camino) = (0, 0);
        c.anillo(motor(self.motor), 1, &self.anillo);
    }
    /// Pone una trama en la cola. `false`: no cabe.
    fn mete(&mut self, t: &[u8], v: [u8; 2], canal: u8, datos: bool) -> bool {
        if self.en_camino == EN_CAMINO || !(24..=2048 - TRAMA).contains(&t.len()) {
            return false;
        }
        let (k, hueco) = (self.toca, self.toca % EN_CAMINO);
        let delante = tramas::envio(t, v, canal, (self.motor + 1) << 12 | k as u16);
        let sitio = hueco * 2048;
        self.huecos.mete(sitio, &delante);
        self.huecos.mete(sitio + TRAMA, t);
        // cuánto han de callar los demás: lo que tarde el acuse
        self.huecos.mete(sitio + TRAMA + 2, &tramas::duracion(t, v[0]).to_le_bytes());
        let f = self.huecos.fisica() + sitio as u32;
        descriptor(&self.anillo, 2 * k + 1, DESCRIPTORES, f + TRAMA as u32, t.len(), D_ACABA | D_AVISA);
        descriptor(&self.anillo, 2 * k, DESCRIPTORES, f, tramas::ENVIO, D_EMPIEZA);
        self.puestas[hueco] = Puesta { v, datos, contestan: t[4] & 1 == 0, nula: t[0] == 0x48 };
        if self.en_camino == 0 {
            self.desde = ahora();
        }
        self.toca = (k + 1) % (DESCRIPTORES / 2);
        self.en_camino += 1;
        true
    }
    /// Le dice a la tarjeta que hay tramas nuevas.
    fn avisa(&mut self, c: &mut Chip) { c.pon32(motor(self.motor) + M_HASTA, (2 * self.toca % DESCRIPTORES) as u32 * 16) }
    /// Ha acabado con la trama `k`: da a qué velocidades iba y cuántas anteriores se han quedado sin contar.
    fn acaba(&mut self, k: usize) -> Option<(Puesta, usize)> {
        const N: usize = DESCRIPTORES / 2;
        let primera = (self.toca + N - self.en_camino) % N;
        let n = (k % N + N - primera) % N;
        if n >= self.en_camino {
            return None;
        }
        self.en_camino -= n + 1;
        self.desde = ahora();
        Some((self.puestas[k % EN_CAMINO], n))
    }
    fn callada(&self) -> bool { self.en_camino > 0 && ahora().saturating_sub(self.desde) > 4000 }
}

fn memoria(n: usize) -> Hecho<Dma> { Dma::si_hay(n).ok_or("no hay memoria para la tarjeta") }

// ---------- buscar redes ----------

/// Los canales que se miran. En el 12 y el 13 solo se escucha: no en todas partes se puede hablar en ellos.
const CANALES: u8 = 13;
const SE_PREGUNTA: u8 = 11;
/// Cuánto se está en cada canal, en milisegundos: preguntando, y solo escuchando (los faros salen cada 100).
const PREGUNTANDO: u64 = 70;
const ESCUCHANDO: u64 = 115;
/// Estando en una red, cuánto se vuelve a ella entre canal y canal.
const EN_CASA: u64 = 120;
/// Y lo más que se espera, antes de salir, a que acabe de mandar lo que tiene.
const ACABANDO: u64 = 300;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Busca {
    No,
    /// Está en su red y va a salir a mirar un canal: que acabe antes lo que hay en camino.
    Sale { canal: u8, hasta: u64 },
    /// Ha dicho al punto de acceso que le guarde lo que llegue.
    Avisado { canal: u8, hasta: u64 },
    Escucha { canal: u8, pregunta: u64, veces: u8, hasta: u64 },
    EnCasa { canal: u8, hasta: u64 },
}

/// Lo último que se le ha dicho al punto de acceso: que se duerme o que está despierta, si se ha enterado y cuántas veces se le ha dicho.
#[derive(Clone, Copy, Default)]
struct Dicho { duerme: bool, llego: bool, veces: u8 }

/// La red en la que se está, o en la que se está entrando.
#[derive(Clone, Copy)]
struct Casa { punto: [u8; 6], canal: u8, lenta: u8, dentro: bool }

#[derive(Clone, Copy, Default)]
struct Cuentas { oidas: u32, malas: u32, vacias: u32, mandadas: u32, sin_acuse: u32, repetidas: u32, no_salen: u32, perdidas: u32, fallos_radio: u32, sin_huecos: u32 }

pub struct Broadcom {
    c: Chip,
    radio: Radio,
    mem: Memoria,
    prog: Programa<'static>,
    /// Cómo se la pone en marcha, y si así ya ha llegado a hablar con alguien.
    manera: Manera,
    probada: bool,
    /// Búsquedas seguidas sin oír nada, y cuántas veces se la ha vuelto a arrancar por eso.
    sin_oir: u8,
    sordas: u8,
    /// Su programa ha llegado a andar alguna vez.
    pub anduvo: bool,
    rx: Recepcion,
    datos: Cola,
    gestion: Cola,
    /// Los anillos de los otros tres motores, que no mandan nada.
    vacios: [Dma; 3],
    ritmo: Ritmo,
    casa: Option<Casa>,
    busca: Busca,
    /// Está en otro canal que el de su red: lo que se mande espera.
    fuera: bool,
    dicho: Dicho,
    busquedas: u32,
    oidas_canal: [u16; 15],
    n: Cuentas,
    /// Cada cola pide turno por su cuenta (como en los controladores de Linux) o van todas a una.
    por_colas: bool,
    arranques: u32,
    grados: i16,
    cada_segundo: u64,
    cada_minuto: u64,
    cuenta_en: u64,
    minutos: u32,
    primera_oida: bool,
    primer_acuse: bool,
    /// Los fallos al mandar del último cuarto de minuto.
    fallos_rato: u32,
    /// Lo que falló la última vez fue que no decía nada de lo que se le mandaba.
    sin_noticias: bool,
    pub fallo: bool,
}
impl Broadcom {
    /// Busca las piezas de la tarjeta, la enciende y lee su calibración. No arranca la radio todavía.
    pub fn nueva(p: &'static Pci, prog: Programa<'static>) -> Hecho<Caja<Broadcom>> {
        a_plena_corriente(p);
        p.pon(0x40, p.lee(0x40) & !0xff00);
        p.enciende(true, false);
        p.pon16(0x04, p.lee(0x04) as u16 | 1 << 10);
        let bar = p.zona(0);
        if bar == 0 {
            return Err("la tarjeta no tiene registros");
        }
        let primera = Pieza { sitio: 0, rev: 0 };
        let mut c = Chip { p, r: Registros::nuevos(bar, 0x2000), se_ve: u8::MAX, comun: primera, radio: primera, enlace: primera, parado: 1, no_para: 0, muda: false };
        c.enciende_cristal();
        c.piezas()?;
        c.corriente()?;
        let mem = c.calibracion()?;
        c.enlaza();
        let f = &mem.ficha;
        registro!(
            "wifi: placa {:04x} ({:08x} {:08x}), enlace {:x}, antenas {:x}: envía {:x}, recibe {:x}, conmutador {}/{}, amplificador {}, medida {}, topes {}/{}, ganancia {}/{}, fabricante {:02x}:{:02x}:{:02x}",
            mem.placa, f.placa, f.placa2, enlace_con_el_equipo(p), mem.antenas, mem.envia, mem.recibe, mem.conmutador, f.antenas, f.amplificador, f.rango_medida, f.lado[0].tope, f.lado[1].tope,
            mem.ganancia[0], mem.ganancia[1], mem.mac[0], mem.mac[1], mem.mac[2]
        );
        if mem.mac[0] & 1 != 0 || mem.mac == [0; 6] {
            return Err("la dirección de la tarjeta no vale");
        }
        Ok(Caja::nueva(Broadcom {
            c, radio: Radio::nueva(mem.ficha), mem, prog, manera: Manera::Entera, probada: false, sin_oir: 0, sordas: 0, anduvo: false, rx: Recepcion::nueva()?, datos: Cola::nueva(1)?, gestion: Cola::nueva(3)?,
            vacios: [memoria(8192)?, memoria(8192)?, memoria(8192)?], ritmo: Ritmo::nuevo(0, -70), casa: None, busca: Busca::No, fuera: false, dicho: Dicho::default(), busquedas: 0,
            oidas_canal: [0; 15], n: Cuentas::default(), por_colas: true, arranques: 0, grados: 0, cada_segundo: 0, cada_minuto: 0, cuenta_en: u64::MAX, minutos: 0,
            primera_oida: false, primer_acuse: false, fallos_rato: 0, sin_noticias: false, fallo: false,
        }))
    }
    pub fn mac(&self) -> [u8; 6] { self.mem.mac }
    pub fn enviadas(&self) -> u32 { self.n.mandadas }

    /// Enciende la radio, le carga el programa y la deja escuchando en el canal 1.
    #[inline(never)]
    pub fn arranca(&mut self) -> Hecho {
        let t0 = ahora();
        self.arranques += 1;
        let primera = self.arranques == 1;
        (self.fallo, self.casa, self.busca, self.fuera) = (false, None, Busca::No, false);
        (self.primera_oida, self.primer_acuse, self.n) = (false, false, Cuentas::default());
        self.sin_oir = 0;
        self.c.reinicia(Manera::Corta)?;
        let q = self.radio.quien(&mut self.c);
        if primera || !q.se_sabe() {
            registro!("wifi: radio {:x} rev {}, tipo {} rev {}, analógica {}", q.radio, q.radio_rev, q.tipo, q.revision, q.analogica);
        }
        if !q.se_sabe() {
            return Err("la radio de esa tarjeta no se sabe llevar");
        }
        // eso era para saber quién es. Ahora, desde el principio y sin tocarle nada más
        let z = self.c.radio;
        self.c.apaga(z, 0);
        msleep(5);
        self.c.reinicia(self.manera)?;
        self.radio.prepara(&mut self.c);
        let v = self.c.carga(&self.prog, self.manera)?;
        if !core::mem::replace(&mut self.anduvo, true) {
            registro!("wifi: programa de Broadcom {}.{} (20{:02}-{:02}-{:02}) en marcha en {} ms, de la manera {:?}", v[0], v[1], v[2] >> 12, v[2] >> 8 & 0xf, v[2] & 0xff, ahora() - t0, self.manera);
        }
        if v[0] < 598 {
            return Err("el programa de la tarjeta es demasiado antiguo");
        }
        self.c.patas(self.mem.ficha.placa);
        for v in self.prog.valores() {
            match v {
                Valor::Corto(dir, v) => self.c.pon16(dir, v),
                Valor::Largo(dir, v) => self.c.pon32(dir, v),
            }
        }
        // 20 dBm en total, contando lo que ganan las antenas y que son dos: lo que se permite en Europa
        let tope = (80 - self.mem.ganancia[0].max(self.mem.ganancia[1]) as i16 - 12).clamp(20, 80) as u8;
        self.radio.limita(tope);
        self.radio.enciende(&mut self.c, 1);
        msleep(8);
        self.ajusta();
        self.motores();
        self.c.turnos(self.por_colas);
        self.c.comparte(C_DESPERTAR, 2048);
        self.c.filtra(0, self.mem.mac);
        self.c.plantilla(self.mem.mac, [0; 6]);
        self.c.contesta(0);
        self.c.ranura(20);
        self.c.sin_claves();
        // lo que hubiera de antes no cuenta
        for _ in 0..64 {
            if self.c.lee32(ENVIADA) & 1 == 0 {
                break;
            }
            self.c.lee32(ENVIADA2);
        }
        if self.manera == Manera::Entera {
            self.c.reloj_rapido(false);
        }
        self.c.para(false);
        self.c.pon32(AVISOS_CUALES, AVISOS_PEDIDOS);
        self.lee_grados();
        let e = self.escalones();
        let (estado, interruptor) = (self.c.lee_comun(C_ESTADO), self.c.lee32(INTERRUPTOR));
        registro!(
            "wifi: radio encendida en {} ms ({:?}): {} °C, hasta {} cuartos de dBm (tope {tope}), escalones {}/{}, estado {estado}, interruptor {}{}{}",
            ahora() - t0, self.manera, self.grados, self.radio.potencia_maxima(), e[0], e[1], if interruptor >> 16 & 1 != 0 { "quitado" } else { "puesto" },
            if self.por_colas { "" } else { ", colas a una" }, Fallos(self.radio.fallos)
        );
        if self.c.muda || self.c.lee32(CONTROL) == u32::MAX {
            return Err("la tarjeta ha dejado de contestar");
        }
        (self.cada_segundo, self.cada_minuto) = (ahora() + 1000, ahora() + 60_000);
        Ok(())
    }
    /// Lo que se le dice al programa una vez encendida la radio.
    fn ajusta(&mut self) {
        let placa = self.mem.ficha.placa;
        let c = &mut self.c;
        // con un aviso por trama
        c.pon32(0x100, 0x0100_0000);
        c.cambia(CONTROL, CON_PUNTO, 0);
        c.cambia(CONTROL, 0, CON_PUNTO);
        // estación de una red con punto de acceso; se oyen los faros de todas
        c.cambia(CONTROL, SER_PUNTO | TODO_LO_DEMAS, CON_PUNTO | TODOS_LOS_FAROS);
        c.pon16(FARO_ANTES, 50);
        c.cambia(CONTROL, 0, SIN_LISTA_DORMIDOS);
        c.pon32(0x188, 0x8000_0000);
        c.pon32(0x18c, 0x0200_0000);
        c.pon32(AVISOS, 0x4000);
        for (m, v) in MOTOR_AVISOS.into_iter().enumerate() {
            c.pon32(motor_avisos(m as u16) + 4, v);
        }
        c.reloj_programa(true);
        c.pon16(DESPERTAR, 7000);

        c.comparte(C_REVISION, c.radio.rev as u16);
        let mut pon = 0;
        for (si, b) in [
            (placa & PLACA_CRISTAL_FIJO != 0, B_SIN_RELOJ_LENTO),
            (c.enlace.rev <= 10, B_ENLACE_LENTO),
            (placa & PLACA_BLUETOOTH != 0, if placa & PLACA_BLUETOOTH_OTRAS != 0 { B_BLUETOOTH_OTRAS } else { B_BLUETOOTH }),
        ] {
            pon |= if si { b } else { 0 };
        }
        c.banderas(B_SIN_FARO | B_BLUETOOTH | B_BLUETOOTH_OTRAS, pon);
        let sabe = c.lee32(SABE);
        c.comparte(C_SABE[0], sabe as u16);
        c.comparte(C_SABE[1], (sabe >> 16) as u16);
        // cuántas veces se prueba, y cuántas antes de bajar a la velocidad de reserva
        c.pon_cuenta(6, tramas::INTENTOS.1 as u16);
        c.pon_cuenta(7, 4);
        c.comparte(C_RESERVA[0], tramas::INTENTOS.0 as u16);
        c.comparte(C_RESERVA[1], 2);
        // que no conteste él a quien pregunta por redes: con un microsegundo no le da tiempo
        c.comparte(C_RESPUESTA_TIEMPO, 1);
        for d in [C_FARO_MODO, C_ACUSE_MODO, C_RESPUESTA_MODO] {
            c.comparte(d, 0xfcc0);
        }
        // lo que él contesta en las velocidades normales sale también por las dos antenas, con un poco de retraso entre ellas
        for v in VELOCIDADES.into_iter().filter(|&v| tramas::normal(v)) {
            let como = 2 * c.lee_comun(C_VELOCIDADES[0] + 2 * (tramas::codigo(v) as u16 & 0xf));
            if (0x100..0x1000).contains(&como) {
                let v = c.lee_comun(como + 18);
                c.comparte(como + 18, v & !0x38 | 0x8);
            }
        }
        c.pon_cuenta(3, 15);
        c.pon_cuenta(4, 1023);
        c.comparte(C_RADIO[0], 4);
        c.comparte(C_RADIO[1], 4);
        c.comparte(C_FARO_ANTES, 250);
        c.pon16(FARO_ANTES, 250);
    }
    fn motores(&mut self) {
        let mut tercos = 0u32;
        for m in 0..5 {
            tercos |= (!self.c.para_motor(m) as u32) << m;
        }
        tercos |= (!self.c.para_recepcion() as u32) << 8;
        // recién reiniciada, tienen que estar parados. Si alguno dice que no, se sigue de todas formas: el controlador de Linux hace lo mismo
        if tercos != 0 {
            registro!("wifi: hay motores que no dicen que estén parados ({tercos:x})");
        }
        for (m, a) in [0u16, 2, 4].into_iter().zip(&self.vacios) {
            self.c.anillo(motor(m), 1, a);
        }
        self.datos.arranca(&mut self.c);
        self.gestion.arranca(&mut self.c);
        self.rx.arranca(&mut self.c);
    }
    /// La para del todo: que no escriba más en la memoria del equipo.
    pub fn para(&mut self) {
        let c = &mut self.c;
        if c.muda || !c.encendida(c.radio) {
            return;
        }
        c.pon32(AVISOS_CUALES, 0);
        c.para(true);
        c.cambia(CONTROL, ANDA | PROGRAMA_ANDA, PROGRAMA_AL_PRINCIPIO);
        for m in 0..5 {
            c.para_motor(m);
        }
        c.para_recepcion();
        self.radio.apaga(c);
        c.apaga(c.radio, 0);
    }
    /// La próxima vez se la pone en marcha de la otra manera.
    pub fn otra_manera(&mut self) { self.manera = self.manera.otra() }
    /// Después de un fallo: la para y la arranca otra vez. Mientras no haya llegado a hablar con nadie, va probando otras cosas: si lo que
    /// falla es que no dice nada de lo que manda, con las colas de otra forma; y si no, poniéndola en marcha de la otra manera.
    pub fn rearranca(&mut self) -> Hecho {
        let callada = core::mem::take(&mut self.sin_noticias);
        if !self.probada {
            self.por_colas ^= callada;
            if !callada || self.por_colas {
                self.otra_manera();
            }
        }
        self.para();
        msleep(500);
        let r = self.arranca();
        self.fallo = r.is_err();
        r
    }

    // ---- mirar qué hay ----
    pub fn sondea(&mut self) {
        if self.fallo {
            return;
        }
        let a = self.c.lee32(AVISOS);
        if a == u32::MAX || self.c.muda {
            return self.falla("ha dejado de contestar", a);
        }
        // el de que está parado no se toca: lo miran los que la paran
        let a = a & !PARADO;
        if a != 0 {
            let mut motores = [0; 6];
            for (m, v) in motores.iter_mut().enumerate() {
                *v = self.c.lee32(motor_avisos(m as u16)) & MOTOR_AVISOS[m];
            }
            self.c.pon32(AVISOS, a);
            for (m, &v) in motores.iter().enumerate().filter(|m| *m.1 != 0) {
                self.c.pon32(motor_avisos(m as u16), v);
            }
            if let Some(m) = motores.iter().position(|v| v & MOTOR_ROTO != 0) {
                registro!("wifi: motor {m}: {:08x}", motores[m]);
                return self.falla("no puede leer o escribir en la memoria", motores[m]);
            }
            if motores[0] & SIN_HUECOS != 0 {
                self.n.sin_huecos += 1;
                self.rx.dice(&mut self.c);
            }
            if a & FALLO_RADIO != 0 {
                self.n.fallos_radio += 1;
                self.fallos_rato += 1;
                if self.fallos_rato >= 1000 {
                    return self.falla("falla una y otra vez al mandar", a);
                }
            }
            if a & (FALLO_ENVIO | DEL_PROGRAMA) != 0 && self.n.no_salen < 3 {
                let (f, e) = (self.c.lee32(FALLO_PROGRAMA), self.c.lee_comun(C_ESTADO));
                registro!("wifi: aviso de la tarjeta {a:08x} (fallo {f:08x}, estado {e})");
            }
        }
        if self.datos.en_camino + self.gestion.en_camino > 0 {
            self.mira_enviadas();
        }
        self.sigue_buscando();
        if ahora() >= self.cada_segundo {
            self.cada_segundo = ahora() + 1000;
            self.repasa();
        }
    }
    fn falla(&mut self, por: &str, v: u32) {
        let (c, e) = (self.c.lee32(CONTROL), self.c.lee_comun(C_ESTADO));
        registro!("wifi: la tarjeta {por} ({v:08x}; control {c:08x}, estado {e})");
        if !self.probada {
            self.c.dice_estado();
        }
        self.dice_cuentas();
        self.fallo = true;
    }
    /// Lo que ha pasado con las tramas mandadas.
    fn mira_enviadas(&mut self) {
        let mut otra = false;
        for _ in 0..64 {
            let v = self.c.lee32(ENVIADA);
            if v == u32::MAX {
                return;
            }
            let Some(que) = tramas::enviada(v) else { break };
            self.c.lee32(ENVIADA2);
            let Some(e) = que else { continue };
            let cola = match e.resguardo >> 12 {
                2 => &mut self.datos,
                4 => &mut self.gestion,
                _ => continue,
            };
            let Some((p, perdidas)) = cola.acaba(e.resguardo as usize & 0xfff) else { continue };
            self.n.perdidas += perdidas as u32;
            if p.nula {
                self.dicho.llego |= e.llego;
                otra |= !e.llego;
            }
            if e.veces == 0 && !e.llego {
                // no ha llegado a salir (otro canal, o se ha pasado su hora)
                self.n.no_salen += 1;
                if self.n.no_salen <= 3 {
                    registro!("wifi: una trama no ha salido ({v:08x})");
                }
                continue;
            }
            self.n.sin_acuse += (p.contestan && !e.llego) as u32;
            self.n.repetidas += e.veces.saturating_sub(1) as u32;
            if p.datos {
                self.ritmo.apunta(p.v, e.veces, e.llego, ahora());
            }
            if e.llego && !self.primer_acuse && self.casa.is_some() {
                (self.primer_acuse, self.probada) = (true, true);
                registro!("wifi: la primera trama ha llegado a su sitio ({} veces, a {} medios Mbit/s)", e.veces, p.v[0]);
            }
        }
        // el punto de acceso no se ha enterado de que se va o de que ha vuelto: se le dice otra vez
        if otra && !self.dicho.llego && self.dicho.veces < 5 {
            self.dile(self.dicho.duerme);
        }
    }
    /// Lo siguiente que ha oído la radio, en `o` (de 2400 bytes): cuánto mide, en qué canal y con qué señal.
    pub fn llegada(&mut self, o: &mut [u8]) -> Option<(usize, u8, i8)> {
        while !self.fallo && self.rx.hay(&mut self.c) {
            let (h, i) = self.rx.hueco(self.rx.por);
            let mut n = 0;
            for _ in 0..6 {
                n = tramas::ocupa((h.lee32(i) as u16).to_le_bytes());
                if n != 0 {
                    break;
                }
                udelay(2);
            }
            let mut intacto = [0u8; 8];
            h.saca(i + 38, &mut intacto);
            if n == 0 || intacto == [0xff; 8] {
                self.n.vacias += 1;
                self.rx.pasa(&mut self.c);
                continue;
            }
            if n > HUECO || n > o.len() {
                // no cabe en un hueco: ha llenado varios
                self.n.malas += 1;
                for _ in 0..n.div_ceil(HUECO).min(HUECOS) {
                    self.rx.pasa(&mut self.c);
                    if self.rx.por == self.rx.hasta {
                        break;
                    }
                }
                continue;
            }
            h.saca(i, &mut o[..n]);
            self.rx.pasa(&mut self.c);
            let Ok(r) = tramas::recibida(&o[..n]) else {
                self.n.malas += 1;
                continue;
            };
            self.n.oidas += 1;
            let canal = if (1..=14).contains(&r.canal) { r.canal } else { self.radio.canal() };
            self.oidas_canal[canal as usize] = self.oidas_canal[canal as usize].saturating_add(1);
            let (senal, largo, v) = (r.senal, r.trama.len(), r.velocidad);
            let sitio = r.trama.as_ptr() as usize - o.as_ptr() as usize;
            if !self.primera_oida {
                self.primera_oida = true;
                registro!("wifi: ya oye (canal {canal}, {senal} dBm, {largo} bytes a {v} medios Mbit/s)");
            }
            o.copy_within(sitio..sitio + largo, 0);
            return Some((largo, canal, senal));
        }
        None
    }

    // ---- mandar ----
    /// Si cabe otra trama de datos, dejando sitio para las de la propia red. Mientras mira otros canales, no: esperan a que vuelva.
    pub fn cabe(&self) -> bool { self.datos.en_camino + 4 <= EN_CAMINO && !self.fallo && matches!(self.busca, Busca::No | Busca::EnCasa { .. }) }
    /// Manda una trama. Las de datos (`velocidad` mayor que 2) van a la que mejor pase; las demás, despacio.
    pub fn manda_trama(&mut self, t: &[u8], velocidad: u8) -> bool {
        if self.fallo || t.len() < 24 {
            return false;
        }
        let canal = self.casa.map_or(self.radio.canal(), |c| c.canal);
        let bien = if velocidad > 2 {
            if self.fuera && !self.por_colas {
                return false;
            }
            let v = self.ritmo.elige();
            let bien = self.datos.mete(t, v, canal, true);
            if bien && !self.fuera {
                self.datos.avisa(&mut self.c);
            }
            bien
        } else {
            if self.fuera || matches!(self.busca, Busca::Avisado { .. }) {
                self.busca = Busca::No;
                self.vuelve();
            }
            let v = self.casa.map_or(2, |c| c.lenta);
            self.manda_despacio(t, v, canal)
        };
        self.n.mandadas += bien as u32;
        bien
    }
    fn manda_despacio(&mut self, t: &[u8], v: u8, canal: u8) -> bool {
        let cola = if self.por_colas { &mut self.gestion } else { &mut self.datos };
        let bien = cola.mete(t, [v, v], canal, false);
        if bien {
            cola.avisa(&mut self.c);
        }
        bien
    }

    // ---- entrar y salir de una red ----
    fn ve_a(&mut self, canal: u8) {
        self.c.para(true);
        self.radio.cambia_canal(&mut self.c, canal);
        self.c.para(false);
    }
    /// Se prepara para hablar con el punto de acceso: su canal, su dirección, sus velocidades y los ajustes finos de la radio.
    pub fn sintoniza(&mut self, r: &Red) {
        let lenta = (0..12).find(|k| r.obligadas >> k & 1 != 0).map_or(2, |k| VELOCIDADES[k]);
        (self.busca, self.fuera) = (Busca::No, false);
        self.casa = Some(Casa { punto: r.bssid, canal: r.canal, lenta, dentro: false });
        self.ve_a(r.canal);
        self.c.para(true);
        self.c.plantilla(self.mem.mac, r.bssid);
        self.c.contesta(r.obligadas);
        self.c.ranura(if r.capacidad & 1 << 10 != 0 { 9 } else { 20 });
        self.c.para(false);
        msleep(8);
        let t0 = ahora();
        self.radio.fallos = 0;
        self.radio.calibra(&mut self.c, true);
        let ms = ahora() - t0;
        self.lee_grados();
        let e = self.escalones();
        self.ritmo = Ritmo::nuevo(r.tasas, r.senal);
        registro!(
            "wifi: radio ajustada en {ms} ms: {} °C, escalones {}/{}, velocidades {:03x} (obligadas {:03x}), empieza a {}{}",
            self.grados, e[0], e[1], r.tasas, r.obligadas, self.ritmo.mejor() / 2, Fallos(self.radio.fallos)
        );
    }
    pub fn asociada(&mut self, r: &Red) {
        if let Some(c) = &mut self.casa {
            c.dentro = true;
        }
        (self.cuenta_en, self.minutos) = (ahora() + 10_000, 0);
        registro!("wifi: asociada (canal {}, señal {} dBm)", r.canal, r.senal);
    }
    pub fn suelta(&mut self) {
        if self.casa.is_some_and(|c| c.dentro) {
            self.dice_cuentas();
        }
        (self.casa, self.busca, self.fuera, self.cuenta_en) = (None, Busca::No, false, u64::MAX);
        if self.fallo {
            return;
        }
        self.c.para(true);
        self.c.plantilla(self.mem.mac, [0; 6]);
        self.c.contesta(0);
        self.c.ranura(20);
        self.c.para(false);
        self.datos.avisa(&mut self.c);
    }

    // ---- buscar redes ----
    pub fn buscando(&self) -> bool { self.busca != Busca::No }
    /// Empieza a mirar canal por canal. `dentro`: está en una red, y hay que ir volviendo a ella.
    pub fn busca(&mut self, dentro: bool) -> Hecho {
        if self.fallo {
            return Err("la tarjeta ha fallado");
        }
        // mientras se entra en una red, no
        if self.buscando() || self.casa.is_some() && !dentro {
            return Ok(());
        }
        self.busquedas += 1;
        self.oidas_canal = [0; 15];
        if self.casa.is_some() {
            self.busca = Busca::Sale { canal: 1, hasta: ahora() + ACABANDO };
        } else {
            self.escucha(1);
        }
        Ok(())
    }
    fn escucha(&mut self, canal: u8) {
        self.fuera = self.casa.is_some();
        self.ve_a(canal);
        // hasta que la radio se asienta en el canal pasan 8 ms
        let t = ahora() + 8;
        self.busca = if canal <= SE_PREGUNTA {
            Busca::Escucha { canal, pregunta: t, veces: 0, hasta: t + PREGUNTANDO }
        } else {
            Busca::Escucha { canal, pregunta: u64::MAX, veces: 0, hasta: t + ESCUCHANDO }
        };
    }
    /// De vuelta en el canal de su red: que el punto de acceso mande lo que ha guardado, y a mandar lo que esperaba.
    fn vuelve(&mut self) {
        let Some(c) = self.casa else { return };
        self.ve_a(c.canal);
        self.fuera = false;
        self.dicho = Dicho::default();
        self.dile(false);
        self.datos.desde = ahora();
        self.datos.avisa(&mut self.c);
    }
    /// Le dice al punto de acceso que se duerme, para que le guarde lo que llegue mientras ella mira otros canales, o que ya ha vuelto.
    fn dile(&mut self, duerme: bool) {
        if let Some(c) = self.casa {
            let mut t = [0u8; 32];
            let n = aire::nula(self.mem.mac, c.punto, duerme, &mut t);
            (self.dicho.duerme, self.dicho.veces) = (duerme, self.dicho.veces + 1);
            self.manda_despacio(&t[..n], c.lenta, c.canal);
        }
    }
    fn sigue_buscando(&mut self) {
        let t = ahora();
        match self.busca {
            Busca::No => {}
            Busca::Sale { canal, hasta } => {
                // cualquier trama suya que saliera después de avisar diría que está despierta: antes, que no quede ninguna (`cabe`)
                if self.datos.en_camino + self.gestion.en_camino == 0 || t >= hasta {
                    self.dicho = Dicho::default();
                    self.dile(true);
                    self.busca = Busca::Avisado { canal, hasta: t + 60 };
                }
            }
            Busca::Avisado { canal, hasta } => {
                if self.dicho.llego || t >= hasta {
                    self.escucha(canal);
                }
            }
            Busca::Escucha { canal, pregunta, veces, hasta } => {
                if t < hasta {
                    if t >= pregunta {
                        let mut b = [0u8; 80];
                        let n = aire::pregunta(self.mem.mac, &mut b);
                        self.manda_despacio(&b[..n], 2, canal);
                        self.busca = Busca::Escucha { canal, pregunta: if veces == 0 { t + PREGUNTANDO / 2 } else { u64::MAX }, veces: veces + 1, hasta };
                    }
                } else if self.casa.is_some() {
                    self.vuelve();
                    self.busca = if canal < CANALES { Busca::EnCasa { canal: canal + 1, hasta: t + EN_CASA } } else { Busca::No };
                } else if canal < CANALES {
                    self.escucha(canal + 1);
                } else {
                    self.busca = Busca::No;
                }
                if self.busca == Busca::No && self.busquedas <= 3 {
                    let mut l = ru_comun::Cadena::<120>::nueva();
                    for (k, n) in self.oidas_canal.iter().enumerate().skip(1).take(CANALES as usize) {
                        let _ = write!(l, "{}{n}", if k > 1 { " " } else { "" });
                    }
                    registro!("wifi: oídas en cada canal: {} ({} malas en total)", l.texto(), self.n.malas);
                }
                // en casi cualquier sitio se oye algo: si no, puede ser que la radio no haya quedado bien. Se prueba una vez de cada manera
                if self.busca == Busca::No && self.casa.is_none() && self.n.oidas == 0 && !self.probada && self.sordas < 2 {
                    self.sin_oir += 1;
                    if self.sin_oir == 2 {
                        self.sordas += 1;
                        return self.falla("no oye nada en ningún canal", 0);
                    }
                }
            }
            Busca::EnCasa { canal, hasta } => {
                if t >= hasta {
                    self.busca = Busca::Sale { canal, hasta: t + ACABANDO };
                }
            }
        }
    }

    // ---- de vez en cuando ----
    fn repasa(&mut self) {
        // esperando en otro canal no cuenta
        if !self.fuera && (self.datos.callada() || self.gestion.callada()) {
            let (d, g) = (self.datos.en_camino, self.gestion.en_camino);
            let m = [1, 3].map(|m| self.c.lee32(motor(m) + M_POR));
            registro!("wifi: {d}+{g} tramas en camino sin noticias (motores {:08x} {:08x})", m[0], m[1]);
            self.sin_noticias = true;
            return self.falla("no dice nada de lo que se le manda", 0);
        }
        if ahora() / 1000 % 16 == 0 {
            self.fallos_rato = 0;
        }
        let dentro = self.casa.is_some_and(|c| c.dentro);
        if ahora() >= self.cuenta_en {
            self.minutos += 1;
            // a los 10 segundos, al minuto, y luego cada cuarto de hora
            self.cuenta_en = ahora() + if self.minutos == 1 { 50_000 } else { 900_000 };
            self.dice_cuentas();
        }
        if !dentro || self.buscando() || ahora() < self.cada_minuto {
            return;
        }
        self.cada_minuto = ahora() + 60_000;
        let antes = self.grados;
        self.lee_grados();
        if (self.grados - antes).unsigned_abs() >= self.mem.grados as u16 {
            // se ha calentado o enfriado bastante: los ajustes finos ya no son los suyos
            let t0 = ahora();
            self.radio.fallos = 0;
            self.radio.calibra(&mut self.c, false);
            registro!("wifi: de {antes} a {} °C: radio ajustada otra vez en {} ms{}", self.grados, ahora() - t0, Fallos(self.radio.fallos));
        } else {
            self.grados = antes; // se compara siempre con la del último ajuste
            self.radio.repasa(&mut self.c);
        }
    }
    fn lee_grados(&mut self) {
        self.c.para(true);
        self.grados = self.radio.temperatura(&mut self.c);
        self.c.para(false);
    }
    fn escalones(&mut self) -> [u8; 2] {
        self.c.para(true);
        let e = self.radio.escalones(&mut self.c);
        self.c.para(false);
        e
    }
    fn dice_cuentas(&self) {
        let n = &self.n;
        registro!(
            "wifi: oídas {} (malas {}, vacías {}, sin hueco {}), mandadas {} (sin acuse {}, repetidas {}, sin salir {}, sin noticias {}, fallos de radio {}), a {} Mbit/s",
            n.oidas, n.malas, n.vacias, n.sin_huecos, n.mandadas, n.sin_acuse, n.repetidas, n.no_salen, n.perdidas, n.fallos_radio, self.ritmo.mejor() / 2
        );
    }
}
impl Drop for Broadcom {
    /// Antes de soltar su memoria, que deje de escribir en ella.
    fn drop(&mut self) { self.para() }
}

/// Los ajustes que no han salido bien, para el registro.
struct Fallos(u32);
impl core::fmt::Display for Fallos {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        if self.0 == 0 { Ok(()) } else { write!(f, "; ajustes que no salen: {:x}", self.0) }
    }
}

/// Dónde está, en la configuración PCI, la ficha de esa clase (1, la corriente; 0x10, el enlace PCI Express).
fn ficha(p: &Pci, clase: u32) -> Option<i32> {
    let mut c = (p.lee(0x34) & 0xfc) as i32;
    for _ in 0..48 {
        if c == 0 {
            return None;
        }
        let v = p.lee(c);
        if v & 0xff == clase {
            return Some(c);
        }
        c = (v >> 8 & 0xfc) as i32;
    }
    None
}
/// Cómo va el enlace PCI Express: abajo lo que se le ha pedido (los dos primeros bits, si se duerme cuando no se usa) y arriba cómo está.
fn enlace_con_el_equipo(p: &Pci) -> u32 { ficha(p, 0x10).map_or(0, |c| p.lee(c + 0x10)) }

/// Si la tarjeta está dormida (como la deja a veces quien arrancó el equipo), la despierta. Al despertar puede olvidar su
/// configuración: se le vuelve a poner la que tenía.
fn a_plena_corriente(p: &Pci) {
    let Some(c) = ficha(p, 1) else { return };
    let e = p.lee(c + 4);
    if e & 3 == 0 {
        return;
    }
    const SUYA: [i32; 5] = [0x04, 0x0c, 0x10, 0x14, 0x3c];
    let antes = SUYA.map(|r| p.lee(r));
    p.pon(c + 4, e & 0xffff & !3);
    msleep(20);
    for (r, v) in SUYA.into_iter().zip(antes).rev() {
        p.pon(r, if r == 0x04 { v & 0xffff } else { v });
    }
    registro!("wifi: la tarjeta estaba dormida (D{}); despierta: {:04x}", e & 3, p.lee(c + 4) & 0xffff);
}
