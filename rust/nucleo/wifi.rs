//! WiFi de Intel de las series 6000 y 1000: la Centrino Advanced-N 6205 del ThinkPad X220 (8086:0085), la Wireless-N 1000 del
//! ThinkPad Edge (8086:0084) y las 6200 y 6300. Lo que cambia de una a otra está en `rust/wifi/modelos.rs`; la 3165, que es de otra
//! generación, en `iwm.rs`. La tarjeta lleva
//! dentro un procesador que necesita un programa de Intel; ese programa no va en Ru Flux (su licencia no deja cambiarlo y no es
//! código nuestro): se lee de la memoria USB, de `ZUNZUN/FIRMWARE/`, al arrancar. Sin él, el WiFi no se enciende y lo dice.
//!
//! Cómo se habla con la tarjeta se ha sacado leyendo el controlador `iwn` de OpenBSD (licencia ISC); el código es propio. Todo
//! va por sondeo, sin interrupciones: una tarea del núcleo mira cada milisegundo lo que ha dejado la tarjeta. Lo que no
//! depende de la tarjeta (las órdenes en bytes, las tramas, WPA2, la estación) está en `rust/wifi`, probado en el Mac.

use crate::aparatos::{lanza, Caja, Dma, Registros};
use crate::brcm::Broadcom;
use crate::c::{self, TarjetaRed};
use crate::cerrojo::Turno;
use crate::cpu::{rdtsc, udelay};
use crate::entrada::ahora;
use crate::pci::{self, Pci};
use crate::registro;
use crate::nucleos::PILA;
use crate::tareas::{msleep, pila_usada, pinta_pila};
use core::ffi::{c_void, CStr};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use ru_broadcom::programa::{Programa, JUEGOS};
use ru_wifi::cifra::{cabecera_datos, clave_de_red};
use ru_wifi::estado::{Estacion, Estado, Radio};
use ru_wifi::firmware::{self, Firmware};
use ru_wifi::modelos::{self, Modelo};
use ru_wifi::ordenes::{self as o, aviso, codigo, Canal, Envio, Rxon};
use ru_wifi::simulada::{self, Aire};
use ru_wifi::tramas::{self, Red};

#[path = "iwm.rs"]
mod iwm;
use iwm::Serie7;
use ru_wifi::ordenes7;

// Registros de la tarjeta.
const HW_IF_CONFIG: usize = 0x000;
const INT_COALESCING: usize = 0x004;
const INT: usize = 0x008;
const INT_MASK: usize = 0x00c;
const FH_INT: usize = 0x010;
const RESET: usize = 0x020;
const GP_CNTRL: usize = 0x024;
const HW_REV: usize = 0x028;
const EEPROM: usize = 0x02c;
const EEPROM_GP: usize = 0x030;
const OTP_GP: usize = 0x034;
const GIO: usize = 0x03c;
const GP_DRIVER: usize = 0x050;
const UCODE_GP1_CLR: usize = 0x05c;
const LED: usize = 0x094;
const SHADOW_REG_CTRL: usize = 0x0a8;
const GIO_CHICKEN: usize = 0x100;
const ANA_PLL: usize = 0x20c;
const DBG_HPET_MEM: usize = 0x240;
const DBG_LINK_PWR_MGMT: usize = 0x250;
const MEM_RADDR: usize = 0x40c;
const MEM_WADDR: usize = 0x410;
const MEM_WDATA: usize = 0x418;
const MEM_RDATA: usize = 0x41c;
const PRPH_WADDR: usize = 0x444;
const PRPH_RADDR: usize = 0x448;
const PRPH_WDATA: usize = 0x44c;
const PRPH_RDATA: usize = 0x450;
const HBUS_TARG_WRPTR: usize = 0x460;
const fn tfbd0(q: usize) -> usize { 0x1900 + q * 8 }
const fn tfbd1(q: usize) -> usize { 0x1904 + q * 8 }
const KW_ADDR: usize = 0x197c;
const fn sram_addr(q: usize) -> usize { 0x19a4 + q * 4 }
const fn cbbc(q: usize) -> usize { if q < 16 { 0x19d0 + q * 4 } else { 0x1bf0 + (q - 16) * 4 } }
const STATUS_WPTR: usize = 0x1bc0;
const RX_BASE: usize = 0x1bc4;
const RX_WPTR: usize = 0x1bc8;
const RX_CONFIG: usize = 0x1c00;
const RX_STATUS: usize = 0x1c44;
const fn tx_config(c: usize) -> usize { 0x1d00 + c * 32 }
const fn txbuf_status(c: usize) -> usize { 0x1d08 + c * 32 }
const TX_CHICKEN: usize = 0x1e98;
const TX_STATUS: usize = 0x1eb0;
// Dentro de la tarjeta (periféricos).
const SCHED: u32 = 0xa0_2c00;
const SCHED_SRAM_ADDR: u32 = SCHED;
const SCHED_DRAM_ADDR: u32 = SCHED + 0x008;
const SCHED_TXFACT: u32 = SCHED + 0x010;
const fn sched_rdptr(q: u32) -> u32 { SCHED + 0x068 + q * 4 }
const SCHED_QCHAIN_SEL: u32 = SCHED + 0x0e8;
const SCHED_INTR_MASK: u32 = SCHED + 0x108;
const fn sched_estado(q: u32) -> u32 { SCHED + 0x10c + q * 4 }
const SCHED_CHAINEXT_EN: u32 = SCHED + 0x244;
const SCHED_AGGR_SEL: u32 = SCHED + 0x248;
const APMG_CLK_EN: u32 = 0x3004;
const APMG_CLK_DIS: u32 = 0x3008;
const APMG_PS: u32 = 0x300c;
const APMG_PCI_STT: u32 = 0x3010;
const APMG_DIGITAL_SVR: u32 = 0x3058;
// Bits.
const NIC_READY: u32 = 1 << 22;
const PREPARE: u32 = 1 << 27;
const PREPARE_DONE: u32 = 1 << 25;
const EEPROM_LOCKED: u32 = 1 << 21;
const MAC_ACCESS_ENA: u32 = 1 << 0;
const INIT_DONE: u32 = 1 << 2;
const MAC_ACCESS_REQ: u32 = 1 << 3;
const DUERME: u32 = 1 << 4;
const INTERRUPTOR: u32 = 1 << 27;
const INT_FH_TX: u32 = 1 << 27;
const INT_ERROR_SW: u32 = 1 << 25;
const INT_ERROR_HW: u32 = 1 << 29;
const INT_INTERRUPTOR: u32 = 1 << 7;
/// Lo que la tarjeta puede avisar (como en OpenBSD). El aviso no llega al procesador, que no escucha (se sondea), pero la
/// tarjeta trabaja igual que con los controladores que funcionan.
const INT_MASCARA: u32 = 1 << 25 | 1 << 29 | 1 << 27 | 1 << 31 | 1 << 0 | 1 << 1 | 1 << 3 | 1 << 6 | 1 << 7;
const INT_RX: u32 = 1 << 31 | 1 << 3 | 1 << 0;
/// FH_INT: fin de envío por los canales (0 y 1, como `CSR_FH_INT_TX_MASK` de Linux; el 9 por si acaso).
const FH_INT_TX: u32 = 1 << 0 | 1 << 1 | 1 << 9;
const UCODE_GP1: usize = 0x054;
/// Lo que cabe de cada resultado de la calibración (se guardan enteros, como OpenBSD: la 0.8.2 los cortaba a 512 bytes).
const CALIB: usize = 4096;
/// Los pasos del arranque que no son imprescindibles: si uno hace fallar la tarjeta, el intento siguiente se lo salta.
const PASO_WIMAX: u32 = 1;
const PASO_CRISTAL: u32 = 2;
/// Del 3 al 7: los resultados de la calibración (uno por sitio).
const PASO_RESULTADO: u32 = 3;
const PASO_SENSOR: u32 = 8;
const PASO_CALIBRA_DC: u32 = 9;
const PASO_BLUETOOTH: u32 = 10;
const PASO_TEMPERATURA: u32 = 11;
const PASO_AHORRO: u32 = 12;
const PASO_LUZ: u32 = 13;
fn nombre_paso(p: u32) -> &'static str {
    match p {
        PASO_WIMAX => "WiMAX",
        PASO_CRISTAL => "calibrar el cristal",
        4 => "calibración LO",
        5 => "calibración TX IQ",
        6 => "calibración TX IQ periódica",
        7 => "calibración de banda base",
        3..=7 => "un resultado de la calibración",
        PASO_SENSOR => "sensor de temperatura",
        PASO_CALIBRA_DC => "calibración continua",
        PASO_BLUETOOTH => "Bluetooth",
        PASO_TEMPERATURA => "temperatura límite",
        PASO_AHORRO => "ahorro de energía",
        PASO_LUZ => "luz",
        _ => "?",
    }
}
/// Los nombres que da Intel a cada fallo de su programa (en el orden de su número).
const FALLOS: [&str; 29] = [
    "OK", "FAIL", "BAD_PARAM", "BAD_CHECKSUM", "NMI_INTERRUPT_WDG", "SYSASSERT", "FATAL_ERROR", "BAD_COMMAND", "HW_ERROR_TUNE_LOCK",
    "HW_ERROR_TEMPERATURE", "ILLEGAL_CHAN_FREQ", "VCC_NOT_STABLE", "FH_ERROR", "NMI_INTERRUPT_HOST", "NMI_INTERRUPT_ACTION_PT",
    "NMI_INTERRUPT_UNKNOWN", "UCODE_VERSION_MISMATCH", "HW_ERROR_ABS_LOCK", "HW_ERROR_CAL_LOCK_FAIL", "NMI_INTERRUPT_INST_ACTION_PT",
    "NMI_INTERRUPT_DATA_ACTION_PT", "NMI_TRM_HW_ER", "NMI_INTERRUPT_TRM", "NMI_INTERRUPT_BREAKPOINT", "DEBUG_0", "DEBUG_1", "DEBUG_2",
    "DEBUG_3", "ADVANCED_SYSASSERT",
];
const DMA_CLK: u32 = 1 << 9;

/// Lo que pasa con la tarjeta, para el escritorio.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Hay { Nada = 0, Lista = 1, SinFirmware = 2, Arrancando = 3, Fallo = 4, Apagada = 5 }
static HAY: AtomicU32 = AtomicU32::new(Hay::Nada as u32);
fn hay(h: Hay) { HAY.store(h as u32, Relaxed) }
/// De quién es la tarjeta del equipo: 0 no hay, 1 Intel, 2 Broadcom (a la que hay que bajarle el programa: `user/apps/brcm.c`).
static DE: AtomicU32 = AtomicU32::new(0);

/// Lo que llega por la radio y espera a la estación (las tramas, en memoria aparte: no caben en la pila).
const LLEGADA: usize = 2400;
const LLEGADAS: usize = 64;
struct Llegadas { mem: Dma, n: [(u16, u8, i8); LLEGADAS], ini: usize, cuantas: usize, perdidas: u32 }
impl Llegadas {
    /// La siguiente, en `o`: (largo, canal, señal).
    fn saca(&mut self, o: &mut [u8]) -> Option<(usize, u8, i8)> {
        if self.cuantas == 0 {
            return None;
        }
        let i = self.ini;
        let (n, canal, senal) = self.n[i];
        self.mem.saca(i * LLEGADA, &mut o[..n as usize]);
        self.ini = (i + 1) % self.n.len();
        self.cuantas -= 1;
        Some((n as usize, canal, senal))
    }
}
/// Paquetes (Ethernet) que esperan entre la red y la radio, en orden: los que ha sacado la estación para el sistema, y los que el
/// sistema quiere mandar y aún no caben en la tarjeta. Una ráfaga entera de una conexión son 45, y Firefox abre varias a la vez: si
/// se tiran los últimos acuses, el servidor se queda callado hasta que le vence su reloj (uno o dos segundos).
struct Paquetes { mem: Dma, n: [u16; PAQUETES], ini: usize, cuantas: usize, perdidas: u32, leida: u64 }
const PAQUETES: usize = 192;
impl Paquetes {
    fn nueva() -> Result<Paquetes, &'static str> { Ok(Paquetes { mem: dma(PAQUETES * 1514)?, n: [0; PAQUETES], ini: 0, cuantas: 0, perdidas: 0, leida: 0 }) }
    /// Con el cable puesto, el sistema no lee lo que llega por el WiFi (avisos de la red, para todos): si se llena y nadie ha mirado en
    /// dos segundos, fuera lo viejo. No es una pérdida, y al quitar el cable lo que hay es reciente.
    fn mete_o_vacia(&mut self, e: &[u8]) {
        if self.cuantas == self.n.len() && ahora() > self.leida + 2000 {
            (self.ini, self.cuantas) = (0, 0);
        }
        self.mete(e);
    }
    /// `false`: no cabe.
    fn mete(&mut self, e: &[u8]) -> bool {
        if self.cuantas == self.n.len() || e.len() > 1514 {
            self.perdidas += 1;
            return false;
        }
        let i = (self.ini + self.cuantas) % self.n.len();
        self.mem.mete(i * 1514, e);
        self.n[i] = e.len() as u16;
        self.cuantas += 1;
        true
    }
    fn saca(&mut self, o: &mut [u8]) -> usize {
        self.leida = ahora();
        if self.cuantas == 0 {
            return 0;
        }
        let i = self.ini;
        let n = self.n[i] as usize;
        self.mem.saca(i * 1514, &mut o[..n]);
        self.ini = (i + 1) % self.n.len();
        self.cuantas -= 1;
        n
    }
}

/// Un anillo de envío: 256 descriptores de 128 bytes, y sus órdenes o tramas.
struct Cola { q: usize, anillo: Dma, ranuras: Dma, cur: usize }
const RANURA_ORDEN: usize = 140;
const RANURA_TRAMA: usize = 2048;
const TRAMAS: usize = 32;
const TX_TRAMA: usize = 56;


struct Tarjeta {
    r: Registros,
    p: &'static Pci,
    m: &'static Modelo,
    pcie: i32,
    otp: bool,
    /// Lo que se suma a cada dirección de su memoria (en la 1000, dónde está el bloque bueno).
    prom_base: u32,
    mac: [u8; 6],
    rfcfg: u16,
    ant_tx: u8,
    ant_rx: u8,
    calib_ver: u8,
    cristal: u32,
    /// Banderas de los canales de 2,4 GHz (1 a 14): bit 0 se puede, bit 3 se puede preguntar.
    canales: [u8; 15],
    fw: &'static [u8],
    ind: Firmware,
    rx_desc: Dma,
    rx_est: Dma,
    rx: [Dma; 64],
    rx_cur: usize,
    kw: Dma,
    sched: Dma,
    carga: Dma,
    vacio: Dma,
    grande: Dma,
    ordenes: Cola,
    datos: Cola,
    sched_base: u32,
    viva: Option<bool>,
    calibrada: bool,
    /// Los resultados de la calibración (5 sitios de `CALIB` bytes) y cuánto mide cada uno.
    calib: Dma,
    calib_n: [usize; 5],
    respondida: Option<u8>,
    llegan: Llegadas,
    tmp: Caja<[u8; 4096]>,
    en_vuelo: u32,
    buscando: bool,
    busqueda_desde: u64,
    fallo: bool,
    /// Dónde apunta el programa de la tarjeta qué le ha pasado si falla (lo dice el archivo, y luego el aviso de vida).
    errptr: u32,
    /// Las últimas órdenes mandadas desde que arrancó el programa: (código, primer byte), en anillo; y cuántas van.
    dichas: [(u8, u8); 32],
    n_dichas: usize,
    /// El paso del arranque que se está dando (de los que se pueden saltar) y los que se saltan.
    paso: u32,
    saltar: u32,
    /// Al arrancar, tras cada orden se espera un momento por si la tarjeta falla: así se sabe con cuál.
    con_calma: bool,
    /// Los bits de la radio en HW_IF_CONFIG puestos como Linux, en vez de como OpenBSD.
    radio_linux: bool,
    interruptor: bool,
    fisica: (u8, i8),
    rxon: Rxon,
    enviadas: u32,
    no_llegan: u32,
}

fn dma(n: usize) -> Result<Dma, &'static str> { Dma::si_hay(n).ok_or("no hay memoria para la tarjeta") }

impl Tarjeta {
    // ---------- registros ----------
    fn lee(&self, i: usize) -> u32 { self.r.lee(i) }
    /// Como `writel` en Linux: lo que se ha dejado en la memoria para la tarjeta queda escrito antes de avisarla.
    fn pon(&self, i: usize, v: u32) {
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        self.r.pon(i, v)
    }
    fn sube(&self, i: usize, b: u32) { self.pon(i, self.lee(i) | b) }
    fn baja(&self, i: usize, b: u32) { self.pon(i, self.lee(i) & !b) }
    /// Espera a que `(registro & mascara) == valor`, `veces` veces de `us` microsegundos.
    fn espera(&self, i: usize, mascara: u32, valor: u32, veces: u32, us: u64) -> bool {
        for _ in 0..veces {
            if self.lee(i) & mascara == valor {
                return true;
            }
            udelay(us);
        }
        false
    }
    fn prph(&self, a: u32) -> u32 {
        self.pon(PRPH_RADDR, 3 << 24 | a);
        self.lee(PRPH_RDATA)
    }
    fn pon_prph(&self, a: u32, v: u32) {
        self.pon(PRPH_WADDR, 3 << 24 | a);
        self.pon(PRPH_WDATA, v);
    }
    fn sube_prph(&self, a: u32, b: u32) { self.pon_prph(a, self.prph(a) | b) }
    fn baja_prph(&self, a: u32, b: u32) { self.pon_prph(a, self.prph(a) & !b) }
    fn mem(&self, a: u32) -> u32 {
        self.pon(MEM_RADDR, a);
        self.lee(MEM_RDATA)
    }
    fn pon_mem(&self, a: u32, v: u32) {
        self.pon(MEM_WADDR, a);
        self.pon(MEM_WDATA, v);
    }
    /// Pide la tarjeta para tocar lo de dentro (no se duerme mientras tanto).
    fn cierra(&self) -> Result<(), &'static str> {
        self.sube(GP_CNTRL, MAC_ACCESS_REQ);
        if self.espera(GP_CNTRL, MAC_ACCESS_ENA | DUERME, MAC_ACCESS_ENA, 1000, 10) { Ok(()) } else { Err("la tarjeta no deja tocar su interior") }
    }
    fn abre(&self) { self.baja(GP_CNTRL, MAC_ACCESS_REQ) }

    // ---------- encender y apagar ----------
    /// Pide la tarjeta para este sistema. Después de cada reinicio puede haber vuelto a manos de la gestión remota de Intel
    /// (AMT, en muchos ThinkPad): Linux y OpenBSD la piden otra vez antes de cargar el programa.
    fn prepara(&self) -> Result<(), &'static str> {
        self.sube(HW_IF_CONFIG, NIC_READY);
        if self.espera(HW_IF_CONFIG, NIC_READY, NIC_READY, 5, 10) {
            return Ok(());
        }
        registro!("wifi: la tarjeta no estaba lista (HW_IF_CONFIG {:08x}); se pide", self.lee(HW_IF_CONFIG));
        self.sube(HW_IF_CONFIG, PREPARE);
        if !self.espera(HW_IF_CONFIG, PREPARE_DONE, 0, 15000, 10) {
            return Err("la tarjeta no se prepara");
        }
        self.sube(HW_IF_CONFIG, NIC_READY);
        if self.espera(HW_IF_CONFIG, NIC_READY, NIC_READY, 5, 10) { Ok(()) } else { Err("la tarjeta no está lista") }
    }
    fn reloj(&self) -> Result<(), &'static str> {
        self.sube(GP_CNTRL, INIT_DONE);
        if self.espera(GP_CNTRL, MAC_ACCESS_ENA, MAC_ACCESS_ENA, 2500, 10) { Ok(()) } else { Err("el reloj de la tarjeta no se estabiliza") }
    }
    /// El enlace PCIe: (L0s, L1) permitidos.
    fn ahorro_pcie(&self) -> (bool, bool) {
        if self.pcie == 0 {
            return (false, false);
        }
        let l = self.p.lee(self.pcie + 0x10);
        (l & 1 != 0, l & 2 != 0)
    }
    fn enciende(&self) -> Result<(), &'static str> {
        self.sube(GIO_CHICKEN, 1 << 29 | 1 << 23);
        self.sube(DBG_HPET_MEM, 0xffff_0000);
        self.sube(HW_IF_CONFIG, 1 << 23);
        if self.ahorro_pcie().1 { self.sube(GIO, 1 << 1) } else { self.baja(GIO, 1 << 1) }
        if self.m.pon_oscilador() {
            self.sube(ANA_PLL, 0x0088_0300);
        }
        self.reloj()?;
        self.cierra()?;
        self.pon_prph(APMG_CLK_EN, DMA_CLK);
        udelay(20);
        self.sube_prph(APMG_PCI_STT, 1 << 11);
        self.abre();
        Ok(())
    }
    fn apaga(&self) {
        self.sube(RESET, 1 << 9);
        if !self.espera(RESET, 1 << 8, 1 << 8, 100, 10) {
            registro!("wifi: la tarjeta tarda en soltar la memoria");
        }
        self.sube(RESET, 1 << 7);
        udelay(10);
        self.baja(GP_CNTRL, INIT_DONE);
    }

    // ---------- su memoria (EEPROM u OTP) ----------
    fn prom(&self, dir: u32, o: &mut [u8]) -> Result<(), &'static str> {
        for (k, trozo) in o.chunks_mut(2).enumerate() {
            self.pon(EEPROM, (self.prom_base + dir + k as u32) << 2);
            let mut v = 0;
            let mut bien = false;
            for _ in 0..10 {
                v = self.lee(EEPROM);
                if v & 1 != 0 {
                    bien = true;
                    break;
                }
                udelay(5);
            }
            if !bien {
                return Err("no se puede leer la memoria de la tarjeta");
            }
            if self.otp {
                let g = self.lee(OTP_GP);
                if g & 1 << 21 != 0 {
                    return Err("la memoria de la tarjeta tiene un error");
                }
                if g & 1 << 20 != 0 {
                    self.sube(OTP_GP, 1 << 20);
                }
            }
            trozo[0] = (v >> 16) as u8;
            if trozo.len() > 1 {
                trozo[1] = (v >> 24) as u8;
            }
        }
        Ok(())
    }
    fn palabra(&self, dir: u32) -> Result<u16, &'static str> {
        let mut b = [0; 2];
        self.prom(dir, &mut b)?;
        Ok(u16::from_le_bytes(b))
    }
    fn lee_memoria(&mut self) -> Result<(), &'static str> {
        self.otp = self.lee(OTP_GP) & 1 << 16 != 0;
        self.enciende()?;
        if self.lee(EEPROM_GP) & 7 == 0 {
            return Err("la memoria de la tarjeta no tiene firma");
        }
        let mut cerrada = false;
        for _ in 0..100 {
            self.sube(HW_IF_CONFIG, EEPROM_LOCKED);
            if self.espera(HW_IF_CONFIG, EEPROM_LOCKED, EEPROM_LOCKED, 100, 10) {
                cerrada = true;
                break;
            }
        }
        if !cerrada {
            return Err("la memoria de la tarjeta está ocupada");
        }
        if self.otp {
            self.reloj()?;
            self.cierra()?;
            self.sube_prph(APMG_PS, 1 << 26);
            udelay(5);
            self.baja_prph(APMG_PS, 1 << 26);
            self.abre();
            if !self.m.otp_en_cadena() {
                self.sube(DBG_LINK_PWR_MGMT, 1 << 31);
            }
            self.baja(EEPROM_GP, 0x180);
            self.sube(OTP_GP, 1 << 20 | 1 << 21);
        }
        let r = self.busca_bloque().and_then(|()| self.lee_datos());
        self.apaga();
        self.baja(HW_IF_CONFIG, EEPROM_LOCKED);
        r
    }
    /// En la 1000, busca el bloque bueno de su memoria (las demás lo ponen solas al principio).
    fn busca_bloque(&mut self) -> Result<(), &'static str> {
        self.prom_base = 0;
        if self.otp && self.m.otp_en_cadena() {
            self.baja(OTP_GP, 1 << 17); // direcciones desde el principio de todo
            let base = modelos::base_otp(|d| self.palabra(d))?.ok_or("no se encuentra el bloque bueno de la memoria de la tarjeta")?;
            registro!("wifi: la memoria de la tarjeta empieza en {base:#x}");
            self.prom_base = base;
        }
        Ok(())
    }
    fn lee_datos(&mut self) -> Result<(), &'static str> {
        self.rfcfg = self.palabra(0x048)?;
        self.ant_tx = ((self.rfcfg >> 8) & 0xf) as u8;
        self.ant_rx = ((self.rfcfg >> 12) & 0xf) as u8;
        if self.ant_tx == 0 {
            self.ant_tx = o::ANT_A | o::ANT_B;
        }
        if self.ant_rx == 0 {
            self.ant_rx = o::ANT_A | o::ANT_B;
        }
        if let Some((tx, rx)) = self.m.antenas {
            (self.ant_tx, self.ant_rx) = (tx, rx);
        }
        let mut mac = [0; 6];
        self.prom(0x015, &mut mac)?;
        self.mac = mac;
        let base = self.palabra(0x066)? as u32;
        let mut c = [0u8; 28];
        self.prom(base + 0x004, &mut c)?;
        for k in 0..14 {
            self.canales[k + 1] = if c[k * 2] & 1 != 0 { c[k * 2] } else { 0 };
        }
        let base = self.palabra(0x067)? as u32;
        self.calib_ver = self.palabra(base)? as u8;
        let mut x = [0; 4];
        self.prom(base + 0x128, &mut x)?;
        self.cristal = u32::from_le_bytes(x);
        Ok(())
    }

    // ---------- poner en marcha el programa de la tarjeta ----------
    fn configura(&self) -> Result<(), &'static str> {
        // tipo, paso y versión de la radio, juntos en los dos bits de abajo: así lo hace OpenBSD, que funciona en el X220
        let r = self.rfcfg as u32;
        if self.radio_linux {
            // como Linux hoy: abajo el paso y la variante del chip (de HW_REV); tipo, variante y paso de la radio en los bits 10 a 15
            let v = (self.lee(HW_REV) & 0xf) | (r & 3) << 10 | ((r >> 4) & 3) << 12 | ((r >> 2) & 3) << 14;
            self.pon(HW_IF_CONFIG, (self.lee(HW_IF_CONFIG) & !0xfc0f) | v);
        } else if r & 3 < 3 {
            self.sube(HW_IF_CONFIG, (r & 3) | ((r >> 2) & 3) | ((r >> 4) & 3));
        }
        self.sube(HW_IF_CONFIG, 1 << 9 | 1 << 8);
        self.cierra()?;
        self.sube_prph(APMG_PS, 1 << 22);
        if self.m.fija_tension() {
            self.pon_prph(APMG_DIGITAL_SVR, (self.prph(APMG_DIGITAL_SVR) & !(0xf << 5)) | 3 << 5); // 1,32 V
        }
        self.abre();
        if self.m.amplificador {
            self.pon(GP_DRIVER, 2);
        }
        if self.m.ajustes_6005() {
            self.sube(GP_DRIVER, if self.calib_ver >= 6 { 1 << 2 | 1 << 3 } else { 1 << 3 });
        }
        Ok(())
    }
    fn vacia_colas(&mut self) {
        self.rx_cur = 0;
        self.rx_est.borra(0, 16);
        for c in [&mut self.ordenes, &mut self.datos] {
            c.anillo.borra(0, 256 * 128);
            c.cur = 0;
        }
        self.sched.borra(0, 20 * 320 * 2);
        (self.en_vuelo, self.respondida, self.buscando) = (0, None, false);
    }
    /// Enciende, prepara las colas, carga uno de los dos programas y espera a que diga que está vivo.
    fn arranca(&mut self, inicio: bool) -> Result<(), &'static str> {
        // un intento nuevo: lo del anterior no cuenta (en la 0.8.2 el fallo se quedaba puesto y los reintentos no servían)
        (self.fallo, self.paso, self.n_dichas, self.con_calma) = (false, 0, 0, true);
        self.errptr = if inicio { self.ind.fallos_inicio } else { self.ind.fallos_normal };
        self.prepara()?;
        self.vacia_colas();
        self.pon(INT, 0xffff_ffff);
        self.pon(FH_INT, 0xffff_ffff);
        self.enciende()?;
        self.cierra()?;
        self.baja_prph(APMG_PS, 3 << 24);
        self.abre();
        self.configura()?;
        // recepción
        self.cierra()?;
        self.pon(RX_CONFIG, 0);
        self.pon(RX_WPTR, 0);
        self.pon(RX_BASE, self.rx_desc.fisica() >> 8);
        self.pon(STATUS_WPTR, self.rx_est.fisica() >> 4);
        self.pon(RX_CONFIG, 1 << 31 | 1 << 2 | 1 << 12 | 1 << 15 | 0x11 << 4 | 6 << 20);
        self.abre();
        self.pon(RX_WPTR, 63 & !7);
        // envío
        self.cierra()?;
        self.pon_prph(SCHED_TXFACT, 0);
        self.pon(KW_ADDR, self.kw.fisica() >> 4);
        for q in 0..20 {
            let f = match q {
                4 => self.ordenes.anillo.fisica(),
                0 => self.datos.anillo.fisica(),
                _ => self.vacio.fisica(),
            };
            self.pon(cbbc(q), f >> 8);
        }
        self.abre();
        for c in 0..8 {
            self.pon(tx_config(c), 1 << 31 | 1 << 3);
        }
        self.pon(UCODE_GP1_CLR, 1 << 1);
        self.pon(UCODE_GP1_CLR, 1 << 2);
        self.pon(INT, 0xffff_ffff);
        self.pon(INT_COALESCING, 512 / 8);
        self.pon(INT_MASK, INT_MASCARA);
        self.pon(UCODE_GP1_CLR, 1 << 1);
        self.pon(UCODE_GP1_CLR, 1 << 1);
        if self.m.registros_en_sombra() {
            self.sube(SHADOW_REG_CTRL, 0x800f_ffff);
        }
        // el programa
        let p = if inicio { self.ind.inicio } else { self.ind.normal };
        let t = ahora();
        self.carga_trozo(0x0000_0000, p.texto)?;
        self.carga_trozo(0x0080_0000, p.datos)?;
        if !self.comprueba_carga(p)? {
            return Err("el programa no ha llegado bien a la tarjeta");
        }
        self.viva = None;
        self.pon(RESET, 0);
        let limite = ahora() + 2000;
        while self.viva.is_none() {
            self.sondea();
            if self.fallo {
                return Err("el programa de la tarjeta ha fallado al arrancar");
            }
            if ahora() > limite {
                registro!("wifi: sin aviso de vida (INT {:08x}, GP_CNTRL {:08x}, RESET {:08x})", self.lee(INT), self.lee(GP_CNTRL), self.lee(RESET));
                registro!(
                    "wifi: HW_IF_CONFIG {:08x}, UCODE_GP1 {:08x}, FH_INT {:08x}, RX_STATUS {:08x}, TX_STATUS {:08x}, recibidos {}",
                    self.lee(HW_IF_CONFIG), self.lee(UCODE_GP1), self.lee(FH_INT), self.lee(RX_STATUS), self.lee(TX_STATUS), self.rx_est.lee32(0) & 0xfff
                );
                return Err("el programa de la tarjeta no arranca");
            }
            msleep(1);
        }
        registro!("wifi: programa {} en marcha ({} ms)", if inicio { "de calibración" } else { "normal" }, ahora() - t);
        // como Linux: un respiro antes de la primera orden
        msleep(5);
        self.despierta(inicio)
    }
    /// Copia un trozo del programa dentro de la tarjeta por el canal 9. Con la memoria de intercambio de 256 KB, cada parte
    /// del programa va de una vez, como en OpenBSD; si hubiera que partirla, cada trozo espera a que el anterior acabe.
    fn carga_trozo(&mut self, destino: u32, (ini, n): (usize, usize)) -> Result<(), &'static str> {
        let mut hecho = 0;
        while hecho < n {
            let k = (n - hecho).min(self.carga.n());
            // Lo primero, borrar los avisos de la carga anterior: si queda alguno puesto, esta se daría por terminada
            // antes de tiempo y se pisaría la memoria de intercambio mientras la tarjeta la lee (le pasó a la 0.8.1 en el
            // X220: el aviso de fin es FH_INT 0 y 1, como en Linux, y solo se borraba el 9).
            self.pon(FH_INT, FH_INT_TX);
            self.pon(INT, INT_FH_TX);
            if self.lee(INT) & INT_FH_TX != 0 {
                registro!("wifi: el aviso de carga no se borra (INT {:08x}, FH_INT {:08x})", self.lee(INT), self.lee(FH_INT));
                return Err("no se puede cargar el programa en la tarjeta");
            }
            self.carga.mete(0, &self.fw[ini + hecho..ini + hecho + k]);
            self.cierra()?;
            self.pon(tx_config(9), 0);
            self.pon(sram_addr(9), destino + hecho as u32);
            self.pon(tfbd0(9), self.carga.fisica());
            self.pon(tfbd1(9), k as u32);
            self.pon(txbuf_status(9), 1 << 20 | 1 << 12 | 3);
            self.pon(tx_config(9), 1 << 31 | 1 << 20);
            self.abre();
            // como OpenBSD y Linux: el trozo está cargado cuando la tarjeta avisa de que ha terminado de enviar (FH_TX)
            let limite = ahora() + 5000;
            while self.lee(INT) & INT_FH_TX == 0 {
                if ahora() > limite {
                    registro!("wifi: la carga no termina (INT {:08x}, FH_INT {:08x}, TX_STATUS {:08x})", self.lee(INT), self.lee(FH_INT), self.lee(TX_STATUS));
                    return Err("no se puede cargar el programa en la tarjeta");
                }
                udelay(20);
            }
            // y, por si acaso, que el canal 9 esté parado de verdad antes de volver a tocar la memoria de intercambio
            if !self.espera(TX_STATUS, 1 << (9 + 16), 1 << (9 + 16), 1000, 10) {
                registro!("wifi: el canal de carga sigue ocupado (TX_STATUS {:08x})", self.lee(TX_STATUS));
                return Err("no se puede cargar el programa en la tarjeta");
            }
            self.pon(FH_INT, FH_INT_TX);
            self.pon(INT, INT_FH_TX);
            hecho += k;
        }
        Ok(())
    }
    /// Compara 16 palabras de cada parte de lo cargado dentro de la tarjeta con el archivo. Se hace antes de ponerla en marcha,
    /// cuando su procesador todavía no ha tocado nada.
    fn comprueba_carga(&self, p: firmware::Programa) -> Result<bool, &'static str> {
        self.cierra()?;
        let mut todo = true;
        for (nombre, base, (ini, n)) in [("instrucciones", 0u32, p.texto), ("datos", 0x0080_0000, p.datos)] {
            let (mut iguales, mut vistas, mut primera) = (0, 0, None);
            for k in 0..16 {
                let off = (n / 16 * k) & !3;
                if off + 4 > n {
                    continue;
                }
                let leido = self.mem(base + off as u32);
                let f = &self.fw[ini + off..ini + off + 4];
                vistas += 1;
                if leido == u32::from_le_bytes([f[0], f[1], f[2], f[3]]) {
                    iguales += 1;
                } else if primera.is_none() {
                    primera = Some((off, leido));
                }
            }
            match primera {
                None => registro!("wifi: {nombre} cargadas bien ({iguales} de {vistas} palabras iguales)"),
                Some((off, leido)) => {
                    todo = false;
                    registro!("wifi: {nombre} cargadas MAL: {iguales} de {vistas} iguales (en {off:#x} hay {leido:08x})")
                }
            }
        }
        self.abre();
        Ok(todo)
    }
    /// Lo que se hace en cuanto el programa está vivo: el planificador de las colas y la calibración.
    fn despierta(&mut self, inicio: bool) -> Result<(), &'static str> {
        self.cierra()?;
        self.sched_base = self.prph(SCHED_SRAM_ADDR);
        for i in 0..520 / 4 {
            self.pon_mem(self.sched_base + 0x600 + i * 4, 0);
        }
        self.pon_prph(SCHED_DRAM_ADDR, self.sched.fisica() >> 10);
        self.pon_prph(SCHED_CHAINEXT_EN, 0);
        self.sube(TX_CHICKEN, 1 << 1);
        self.pon_prph(SCHED_QCHAIN_SEL, 0xfffef);
        self.pon_prph(SCHED_AGGR_SEL, 0);
        for q in 0..20u32 {
            self.pon_prph(sched_rdptr(q), 0);
            self.pon(HBUS_TARG_WRPTR, q << 8);
            self.pon_mem(self.sched_base + 0x600 + q * 8, 0);
            self.pon_mem(self.sched_base + 0x600 + q * 8 + 4, 64 << 16 | 64);
        }
        self.pon_prph(SCHED_INTR_MASK, 0xfffff);
        self.pon_prph(SCHED_TXFACT, 0xff);
        for (q, fifo) in [3u32, 2, 1, 0, 7, 5, 6].iter().enumerate() {
            self.pon_prph(sched_estado(q as u32), 0x00ff_0018 | fifo);
        }
        self.abre();
        self.opcional(PASO_WIMAX, codigo::WIMAX, &o::wimax_apagado())?;
        self.opcional(PASO_CRISTAL, codigo::CALIBRA, &o::cristal(self.cristal))?;
        if inicio {
            self.calibrada = false;
            self.calib_n = [0; 5];
            self.orden(codigo::CALIBRA_CFG, &o::calibra_cfg(false))?;
            let limite = ahora() + 2000;
            while !self.calibrada {
                self.sondea();
                if self.fallo {
                    return Err("el programa de calibrar ha fallado");
                }
                if ahora() > limite {
                    return Err("la tarjeta no termina de calibrar la radio");
                }
                msleep(1);
            }
            let mut l = ru_comun::Cadena::<96>::nueva();
            for (i, &n) in self.calib_n.iter().enumerate() {
                if n > 0 {
                    let _ = core::fmt::Write::write_fmt(&mut l, format_args!(", {} {n} bytes", ["DC", "LO", "TX IQ", "TX IQ periódica", "banda base"][i]));
                }
            }
            registro!("wifi: radio calibrada{}", l.texto());
        } else {
            for i in 0..5 {
                let paso = PASO_RESULTADO + i as u32;
                if self.calib_n[i] > 0 && self.saltar & 1 << paso == 0 {
                    self.paso = paso;
                    self.manda_resultado(i)?;
                    self.paso = 0;
                }
            }
        }
        Ok(())
    }
    fn para(&mut self) {
        self.pon(RESET, 1);
        self.pon(INT_MASK, 0);
        self.pon(INT, 0xffff_ffff);
        self.pon(FH_INT, 0xffff_ffff);
        self.abre();
        if self.cierra().is_ok() {
            self.pon_prph(SCHED_TXFACT, 0);
            for c in 0..8 {
                self.pon(tx_config(c), 0);
                self.espera(TX_STATUS, 1 << (c + 16), 1 << (c + 16), 200, 10);
            }
            self.pon(RX_CONFIG, 0);
            self.espera(RX_STATUS, 1 << 24, 1 << 24, 1000, 10);
            self.abre();
        }
        if self.cierra().is_ok() {
            self.pon_prph(APMG_CLK_DIS, DMA_CLK);
            self.abre();
        }
        udelay(5);
        self.apaga();
        self.vacia_colas();
    }

    // ---------- órdenes ----------
    fn pon_sched(&self, q: usize, i: usize, v: u16) {
        self.sched.mete((q * 320 + i) * 2, &v.to_le_bytes());
        if i < 64 {
            self.sched.mete((q * 320 + i + 256) * 2, &v.to_le_bytes());
        }
    }
    /// Pone un descriptor: los trozos (dirección, largo).
    fn descriptor(c: &Cola, trozos: &[(u32, usize)]) {
        let d = c.cur * 128;
        c.anillo.borra(d, 128);
        c.anillo.mete(d + 3, &[trozos.len() as u8]);
        for (k, (f, n)) in trozos.iter().enumerate() {
            c.anillo.mete(d + 4 + k * 6, &f.to_le_bytes());
            c.anillo.mete(d + 8 + k * 6, &((*n as u16) << 4).to_le_bytes());
        }
    }
    /// Manda una orden y espera su respuesta.
    fn orden(&mut self, cod: u8, d: &[u8]) -> Result<(), &'static str> {
        if d.len() + 4 > self.grande.n() {
            return Err("orden demasiado grande");
        }
        let slot = self.ordenes.cur;
        let cab = [cod, 0, slot as u8, 4];
        let f = if d.len() > RANURA_ORDEN - 4 {
            self.grande.mete(0, &cab);
            self.grande.mete(4, d);
            self.grande.fisica()
        } else {
            let i = slot * RANURA_ORDEN;
            self.ordenes.ranuras.mete(i, &cab);
            self.ordenes.ranuras.mete(i + 4, d);
            self.ordenes.ranuras.fisica() + i as u32
        };
        self.lanza(cod, d.first().copied().unwrap_or(0), f, 4 + d.len())
    }
    /// Una orden que no es imprescindible: si en un intento anterior hizo fallar la tarjeta, se salta.
    fn opcional(&mut self, paso: u32, cod: u8, d: &[u8]) -> Result<(), &'static str> {
        if self.saltar & 1 << paso != 0 {
            return Ok(());
        }
        self.paso = paso;
        self.orden(cod, d)?;
        self.paso = 0;
        Ok(())
    }
    /// Manda al programa normal un resultado de la calibración, entero y tal como lo dejó el de calibrar.
    fn manda_resultado(&mut self, i: usize) -> Result<(), &'static str> {
        let n = self.calib_n[i];
        let slot = self.ordenes.cur;
        self.grande.mete(0, &[codigo::CALIBRA, 0, slot as u8, 4]);
        let mut trozo = [0u8; 256];
        let mut hecho = 0;
        while hecho < n {
            let k = (n - hecho).min(trozo.len());
            self.calib.saca(i * CALIB + hecho, &mut trozo[..k]);
            self.grande.mete(4 + hecho, &trozo[..k]);
            hecho += k;
        }
        let mut sub = [0u8; 1];
        self.calib.saca(i * CALIB, &mut sub);
        let f = self.grande.fisica();
        self.lanza(codigo::CALIBRA, sub[0], f, 4 + n)
    }
    /// Pone en la cola de órdenes lo que ya está en `f` (`largo` bytes con la cabecera) y espera la respuesta.
    fn lanza(&mut self, cod: u8, sub: u8, f: u32, largo: usize) -> Result<(), &'static str> {
        let slot = self.ordenes.cur;
        Tarjeta::descriptor(&self.ordenes, &[(f, largo)]);
        self.pon_sched(4, slot, 8);
        self.ordenes.cur = (slot + 1) % 256;
        self.respondida = None;
        self.dichas[self.n_dichas % self.dichas.len()] = (cod, sub);
        self.n_dichas += 1;
        self.pon(HBUS_TARG_WRPTR, 4 << 8 | self.ordenes.cur as u32);
        let limite = ahora() + 1000;
        for k in 0.. {
            self.sondea();
            if self.fallo {
                return Err("el programa de la tarjeta ha fallado");
            }
            if self.respondida == Some(slot as u8) {
                // al arrancar, un momento más por si esta orden hace fallar la tarjeta: así se sabe cuál ha sido
                if self.con_calma {
                    for _ in 0..15 {
                        udelay(200);
                        self.sondea();
                        if self.fallo {
                            return Err("el programa de la tarjeta ha fallado");
                        }
                    }
                }
                return Ok(());
            }
            if ahora() > limite {
                registro!("wifi: la orden {cod} no tiene respuesta");
                return Err("la tarjeta no contesta");
            }
            if k < 100 { udelay(20) } else { msleep(1) }
        }
        Ok(())
    }
    /// Cuando el programa de la tarjeta falla: lo que apuntó él (qué fallo y dónde) y las órdenes que le llegaron.
    fn cuenta_el_fallo(&mut self) {
        let p = self.errptr;
        if !(0x0080_0000..=0x0080_0000 + 80 * 1024 - 52).contains(&p) {
            registro!("wifi: no se sabe dónde apunta sus fallos la tarjeta ({p:08x})");
        } else if self.cierra().is_ok() {
            let mut w = [0u32; 13];
            for (k, x) in w.iter_mut().enumerate() {
                *x = self.mem(p + k as u32 * 4);
            }
            self.abre();
            if w[0] == 0 {
                registro!("wifi: la tarjeta no ha apuntado el fallo");
            } else {
                registro!(
                    "wifi: la tarjeta apunta {} ({:#x}): pc {:08x}, línea {:08x}, datos {:08x} {:08x}, enlaces {:08x} {:08x}, hora {}",
                    FALLOS.get(w[1] as usize).copied().unwrap_or("?"), w[1], w[2], w[9], w[7], w[8], w[3], w[5], w[11]
                );
            }
        } else {
            registro!("wifi: no se puede leer qué ha apuntado la tarjeta");
        }
        let mut l = ru_comun::Cadena::<300>::nueva();
        let total = self.dichas.len();
        let desde = self.n_dichas.saturating_sub(total);
        if desde > 0 {
            let _ = core::fmt::Write::write_fmt(&mut l, format_args!(" ({desde} antes)"));
        }
        for &(c, s) in (desde..self.n_dichas).map(|k| &self.dichas[k % total]) {
            let _ = if c == codigo::CALIBRA {
                core::fmt::Write::write_fmt(&mut l, format_args!(" {c}/{s}"))
            } else {
                core::fmt::Write::write_fmt(&mut l, format_args!(" {c}"))
            };
        }
        registro!("wifi: órdenes desde el arranque del programa:{}{}", l.texto(), if self.paso != 0 { " (la última, opcional)" } else { "" });
    }
    /// Manda una trama 802.11 por la cola de datos. `velocidad`: la primera que se prueba (en medios megabits).
    fn manda_trama(&mut self, t: &[u8], velocidad: u8) -> bool {
        if t.len() < 24 || t.len() > RANURA_TRAMA - 4 - TX_TRAMA - 4 || self.en_vuelo >= TRAMAS as u32 - 2 {
            return false;
        }
        let tipo = (t[0] >> 2) & 3;
        let gestion = tipo == 0;
        let todos = t[4] & 1 != 0;
        let h = if tipo == 2 { cabecera_datos(t) } else { 24 };
        let relleno = (4 - h % 4) % 4;
        let nodo = if gestion || todos { o::NODO_TODOS } else { o::NODO_AP };
        // lo que va a todos o a quien todavía no es la red, a 1 Mbit/s: lo oye cualquiera (el resto sigue la lista del nodo)
        let velocidad = if gestion || todos { 2 } else { velocidad };
        let slot = self.datos.cur;
        let base = (slot % TRAMAS) * RANURA_TRAMA;
        let f = self.datos.ranuras.fisica() + base as u32;
        let mut banderas = o::ENVIO_SECUENCIA;
        if !todos {
            banderas |= o::ENVIO_ACUSE;
        }
        if relleno > 0 {
            banderas |= o::ENVIO_RELLENO;
        }
        if nodo == o::NODO_AP {
            banderas |= o::ENVIO_LISTA;
        }
        let subtipo = t[0] >> 4;
        let e = Envio {
            largo: t.len() as u16, banderas, velocidad, antena: primera(self.ant_tx), nodo, cifrada: None, gestion,
            asociar: gestion && (subtipo == 0 || subtipo == 2), cuenta: f + 12,
        };
        let r = &self.datos.ranuras;
        r.mete(base, &[codigo::ENVIA, 0, slot as u8, 0]);
        r.mete(base + 4, &e.bytes());
        r.mete(base + 4 + TX_TRAMA, &t[..h]);
        // la duración la pone quien manda: lo que tarda el acuse
        let dur: u16 = if todos { 0 } else if gestion { 314 } else { 44 };
        r.mete(base + 4 + TX_TRAMA + 2, &dur.to_le_bytes());
        let primero = 4 + TX_TRAMA + h + relleno;
        r.borra(base + 4 + TX_TRAMA + h, relleno);
        r.mete(base + primero, &t[h..]);
        let mut trozos = [(f, primero), (f + primero as u32, t.len() - h)];
        let n = if t.len() > h { 2 } else { 1 };
        trozos[1].1 = t.len() - h;
        Tarjeta::descriptor(&self.datos, &trozos[..n]);
        self.pon_sched(0, slot, (nodo as u16) << 12 | (t.len() as u16 + 8));
        self.datos.cur = (slot + 1) % 256;
        self.en_vuelo += 1;
        self.enviadas += 1;
        self.pon(HBUS_TARG_WRPTR, self.datos.cur as u32);
        true
    }

    // ---------- lo que deja la tarjeta ----------
    /// Mira el anillo de recepción y atiende lo que haya. Las tramas se dejan en `llegan` para la estación.
    fn sondea(&mut self) -> usize {
        let i = self.lee(INT);
        if i == 0xffff_ffff {
            self.fallo = true;
            return 0;
        }
        if i & (INT_ERROR_SW | INT_ERROR_HW | INT_INTERRUPTOR) != 0 {
            self.pon(INT, i & (INT_ERROR_SW | INT_ERROR_HW | INT_INTERRUPTOR));
            if i & (INT_ERROR_SW | INT_ERROR_HW) != 0 && !self.fallo {
                registro!("wifi: error {} de la tarjeta (INT {:08x})", if i & INT_ERROR_SW != 0 { "del programa" } else { "del aparato" }, i);
                self.fallo = true;
                self.cuenta_el_fallo();
            }
            if i & INT_INTERRUPTOR != 0 {
                self.mira_interruptor();
            }
        }
        if i & INT_RX != 0 {
            // avisos de recepción: se dan por vistos (como hacen los controladores con interrupciones) y se mira el anillo
            self.pon(INT, i & INT_RX);
            self.pon(FH_INT, 1 << 16 | 1 << 17 | 1 << 30);
        }
        let hw = (self.rx_est.lee32(0) & 0xfff) as usize % 64;
        let mut n = 0;
        while self.rx_cur != hw {
            let k = self.rx_cur;
            let largo = ((self.rx[k].lee32(0) & 0x3fff) as usize + 4).min(4096);
            self.rx[k].saca(0, &mut self.tmp[..largo]);
            self.atiende(largo);
            self.rx_cur = (k + 1) % 64;
            n += 1;
        }
        if n > 0 {
            self.pon(RX_WPTR, (if hw == 0 { 63 } else { hw as u32 - 1 }) & !7);
        }
        n
    }
    fn mira_interruptor(&mut self) {
        let encendido = self.lee(GP_CNTRL) & INTERRUPTOR != 0;
        if encendido != self.interruptor {
            registro!("wifi: el interruptor de la radio está {}", if encendido { "encendido" } else { "apagado" });
        }
        self.interruptor = encendido;
    }
    fn atiende(&mut self, largo: usize) {
        let b = &self.tmp[..largo];
        let Some(a) = o::aviso(b) else { return };
        if a.respuesta && a.cola == 4 {
            self.respondida = Some(a.indice);
        }
        match a.tipo {
            aviso::VIVA => {
                let (vale, inicio, errores) = o::viva(a.datos);
                if vale {
                    self.viva = Some(inicio);
                    if errores != 0 {
                        self.errptr = errores;
                    }
                } else {
                    registro!("wifi: el programa de la tarjeta dice que no ha arrancado bien");
                    self.fallo = true;
                }
            }
            aviso::CALIBRACION => {
                if let Some(k) = a.datos.first().and_then(|&c| self.m.sitio_calibracion(c)) && a.datos.len() >= 4 {
                    // lo que mide de verdad: el largo del aviso menos la cabecera; entero, como lo guarda OpenBSD
                    let n = (((u32::from_le_bytes([b[0], b[1], b[2], b[3]]) & 0x3fff) as usize).saturating_sub(4)).min(a.datos.len()).min(CALIB - 4);
                    self.calib.mete(k * CALIB, &a.datos[..n]);
                    self.calib_n[k] = n;
                }
            }
            aviso::CALIBRADA => self.calibrada = true,
            aviso::FISICA => {
                if let Some((canal, senal, _)) = o::fisica(a.datos) {
                    self.fisica = (canal, senal);
                }
            }
            aviso::TRAMA => {
                let Some((t, estado)) = o::trama(a.datos) else { return };
                if estado & o::RX_SIN_ERROR != o::RX_SIN_ERROR || t.len() > LLEGADA {
                    self.no_llegan += 1;
                    return;
                }
                let l = &mut self.llegan;
                if l.cuantas == l.n.len() {
                    l.perdidas += 1;
                    return;
                }
                let i = (l.ini + l.cuantas) % l.n.len();
                l.mem.mete(i * LLEGADA, t);
                l.n[i] = (t.len() as u16, self.fisica.0, self.fisica.1);
                l.cuantas += 1;
            }
            aviso::ENVIADA if a.cola == 0 => {
                self.en_vuelo = self.en_vuelo.saturating_sub(1);
                let i = a.indice as usize;
                let off = i * 2;
                let mut w = [0u8; 2];
                self.sched.saca(off, &mut w);
                self.pon_sched(0, i, (u16::from_le_bytes(w) & 0xf000) | 1);
            }
            aviso::ACABA_BUSQUEDA => {
                if self.buscando {
                    self.buscando = false;
                    let (n, estado, _) = o::fin_busqueda(a.datos);
                    if estado != 1 {
                        registro!("wifi: búsqueda terminada: {n} canales (estado {estado})");
                    }
                }
            }
            aviso::RADIO => {
                let e = a.datos.first().copied().unwrap_or(0);
                if e & 1 != 0 {
                    registro!("wifi: la radio se ha apagado (interruptor)");
                    self.interruptor = false;
                }
            }
            _ => {}
        }
    }

    // ---------- la radio ----------
    fn nodo_todos(&mut self) -> Result<(), &'static str> {
        self.orden(codigo::NODO, &o::nodo(o::NODO_TODOS, tramas::DIFUSION))?;
        let ant = primera(self.ant_tx);
        self.orden(codigo::VELOCIDADES, &o::velocidades(o::NODO_TODOS, &[2], ant, false))
    }
    fn rxon(&mut self) -> Result<(), &'static str> {
        let b = self.rxon.bytes();
        self.orden(codigo::RXON, &b)?;
        // como OpenBSD: el nodo de difusión y luego la potencia
        self.nodo_todos()?;
        self.orden(codigo::POTENCIA, &o::potencia())
    }
    /// Lo que se manda al programa normal en cuanto arranca.
    fn ajusta(&mut self) -> Result<(), &'static str> {
        if self.m.ajustes_6005() {
            self.opcional(PASO_SENSOR, codigo::CALIBRA, &o::temperatura_sensor())?;
            self.opcional(PASO_CALIBRA_DC, codigo::CALIBRA_CFG, &o::calibra_cfg(true))?;
        }
        self.orden(codigo::ANTENAS, &o::antenas(self.ant_tx))?;
        self.opcional(PASO_BLUETOOTH, codigo::BLUETOOTH, &o::bluetooth())?;
        self.rxon = Rxon::nueva(self.mac, 1, self.ant_rx);
        self.rxon()?;
        self.pon(UCODE_GP1_CLR, 1 << 3);
        self.opcional(PASO_TEMPERATURA, codigo::TEMPERATURA, &o::temperatura_limite())?;
        let sin_l0s = !self.ahorro_pcie().0;
        self.opcional(PASO_AHORRO, codigo::AHORRO, &o::sin_ahorro(sin_l0s))?;
        self.baja(LED, 1 << 5);
        if let Err(e) = self.opcional(PASO_LUZ, codigo::LUZ, &o::luz(false)) {
            if self.fallo {
                return Err(e);
            }
        }
        self.con_calma = false;
        Ok(())
    }
    fn canales_24(&self) -> ([Canal; 14], usize) {
        let mut c = [Canal { n: 0, preguntar: false }; 14];
        let mut n = 0;
        for k in 1..=14u8 {
            let f = self.canales[k as usize];
            if f & 1 != 0 {
                c[n] = Canal { n: k, preguntar: f & 1 << 3 != 0 };
                n += 1;
            }
        }
        (c, n)
    }
    fn busca(&mut self, asociada: Option<u16>) -> Result<(), &'static str> {
        if self.buscando {
            return Ok(());
        }
        let (c, n) = self.canales_24();
        if n == 0 {
            return Err("la tarjeta no dice qué canales puede usar");
        }
        let mut pregunta = [0u8; 64];
        let np = tramas::pregunta(self.mac, &mut pregunta);
        let mut b = [0u8; 1200];
        let largo = o::busca(&mut b, &c[..n], self.ant_rx, primera(self.ant_tx), None, &pregunta[..np], self.ind.rasgos, asociada);
        self.buscando = true;
        self.busqueda_desde = ahora();
        if let Err(e) = self.orden(codigo::BUSCA, &b[..largo]) {
            self.buscando = false;
            return Err(e);
        }
        Ok(())
    }
}
fn primera(ant: u8) -> u8 { if ant == 0 { 1 } else { 1 << ant.trailing_zeros() } }

/// La tarjeta vista por la estación.
impl Tarjeta {
    fn sintoniza(&mut self, r: &Red) {
        let t = self;
        t.rxon.pon_canal(r.canal);
        t.rxon.bssid = r.bssid;
        t.rxon.aid = 0;
        t.rxon.filtro = o::FILTRO_MULTIDIFUSION;
        t.rxon.cck = 0x0f;
        t.rxon.ofdm = 0x15;
        if r.capacidad & 1 << 10 != 0 {
            t.rxon.banderas |= o::RXON_RANURA_CORTA;
        }
        if r.capacidad & 1 << 5 != 0 {
            t.rxon.banderas |= o::RXON_PREAMBULO_CORTO;
        }
        if let Err(e) = t.rxon() {
            registro!("wifi: no se puede sintonizar el canal {}: {e}", r.canal);
        }
        // que la tarjeta oiga un faro antes de hablar (la regulación de los canales la lleva ella)
        msleep((r.intervalo.clamp(20, 200) as u64 * 3 * 1024) / 1000);
        let _ = t.orden(codigo::LUZ, &o::luz(false));
    }
    fn asociada(&mut self, r: &Red, aid: u16) {
        let t = self;
        let r1 = (|| {
            t.orden(codigo::TIEMPOS, &o::tiempos(r.marca, r.intervalo))?;
            t.rxon.aid = aid;
            t.rxon.filtro |= o::FILTRO_ASOCIADO;
            let b = t.rxon.bytes();
            t.orden(codigo::RXON, &b)?;
            t.orden(codigo::POTENCIA, &o::potencia())?;
            t.orden(codigo::NODO, &o::nodo(o::NODO_AP, r.bssid))?;
            // empezar rápido si se oye bien; la tarjeta baja sola por la lista si no llega
            let lista: &[u8] = match r.senal {
                -60.. => &[108, 96, 72, 48, 36, 24, 18, 12, 11, 4, 2],
                -70.. => &[72, 48, 36, 24, 18, 12, 11, 4, 2],
                -80.. => &[36, 24, 18, 12, 11, 4, 2],
                _ => &[22, 11, 4, 2],
            };
            t.orden(codigo::VELOCIDADES, &o::velocidades(o::NODO_AP, lista, primera(t.ant_tx), true))?;
            let (s, n) = o::sensibilidad(t.m.serie, t.ind.sensibilidad);
            t.orden(codigo::SENSIBILIDAD, &s[..n])?;
            if let Some(g) = t.ind.ganancia {
                t.orden(codigo::CALIBRA, &o::ganancias(g))?;
            }
            let _ = t.orden(codigo::LUZ, &o::luz(true));
            Ok::<(), &'static str>(())
        })();
        match r1 {
            Ok(()) => registro!("wifi: asociada (canal {}, señal {} dBm)", r.canal, r.senal),
            Err(e) => registro!("wifi: fallo al asociar: {e}"),
        }
    }
    fn suelta(&mut self) {
        let t = self;
        t.rxon.bssid = [0; 6];
        t.rxon.aid = 0;
        t.rxon.filtro = o::FILTRO_MULTIDIFUSION;
        t.rxon.banderas &= !(o::RXON_RANURA_CORTA | o::RXON_PREAMBULO_CORTO);
        if let Err(e) = t.rxon() {
            registro!("wifi: no se puede soltar la red: {e}");
        }
        let _ = t.orden(codigo::LUZ, &o::luz(false));
    }
}

/// La tarjeta de verdad, o el aire de mentira con el que se prueba en QEMU (`rust/wifi/simulada.rs`).
/// La tarjeta va en memoria del núcleo, no en la pila: es grande, y la pila de la tarea es de 32 KB (la 0.8.3 se pasó al
/// llegar a buscar redes en el X220 y paró el sistema).
enum Placa { Intel(Caja<Tarjeta>), Serie7(Caja<Serie7>), Broadcom(Caja<Broadcom>), Simulada(Caja<Aire>, u32) }
impl Placa {
    fn sondea(&mut self) {
        match self {
            Placa::Intel(t) => {
                t.sondea();
            }
            Placa::Serie7(t) => {
                t.sondea();
                t.repasa();
            }
            Placa::Broadcom(t) => t.sondea(),
            Placa::Simulada(a, _) => a.tiempo(ahora()),
        }
    }
    /// Lo siguiente que ha oído la radio, en `o`: (largo, canal, señal).
    fn llegada(&mut self, o: &mut [u8]) -> Option<(usize, u8, i8)> {
        match self {
            Placa::Intel(t) => t.llegan.saca(o),
            Placa::Serie7(t) => t.llegan.saca(o),
            Placa::Broadcom(t) => t.llegada(o),
            Placa::Simulada(a, _) => a.saca(o),
        }
    }
    /// Si cabe otra trama de datos (siempre queda sitio para las de la propia red: claves, avisos...).
    fn cabe(&self) -> bool {
        match self {
            Placa::Intel(k) => k.en_vuelo < TRAMAS as u32 - 8,
            Placa::Serie7(k) => k.cabe(),
            Placa::Broadcom(k) => k.cabe(),
            Placa::Simulada(..) => true,
        }
    }
    /// Las que han llegado y se han tirado por no tener dónde guardarlas.
    fn tiradas(&self) -> u32 {
        match self {
            Placa::Intel(k) => k.llegan.perdidas,
            Placa::Serie7(k) => k.llegan.perdidas,
            _ => 0,
        }
    }
    fn manda_trama(&mut self, t: &[u8], velocidad: u8) -> bool {
        match self {
            Placa::Intel(k) => k.manda_trama(t, velocidad),
            Placa::Serie7(k) => k.manda_trama(t, velocidad),
            Placa::Broadcom(k) => k.manda_trama(t, velocidad),
            Placa::Simulada(a, n) => {
                *n += 1;
                a.recibe(t, ahora());
                true
            }
        }
    }
    /// Si está buscando redes (una búsqueda que no acaba se da por acabada a los 8 segundos).
    fn buscando(&mut self) -> bool {
        match self {
            Placa::Intel(t) => {
                if t.buscando && ahora() - t.busqueda_desde > 8000 {
                    registro!("wifi: la búsqueda no termina");
                    t.buscando = false;
                }
                t.buscando
            }
            Placa::Serie7(t) => t.buscando(),
            Placa::Broadcom(t) => t.buscando(),
            Placa::Simulada(a, _) => a.buscando(ahora()),
        }
    }
    fn busca(&mut self, asociada: Option<u16>) -> Result<(), &'static str> {
        match self {
            Placa::Intel(t) => t.busca(asociada),
            Placa::Serie7(t) => t.busca(),
            Placa::Broadcom(t) => t.busca(asociada.is_some()),
            Placa::Simulada(a, _) => {
                a.busca(ahora());
                Ok(())
            }
        }
    }
    fn enviadas(&self) -> u32 {
        match self {
            Placa::Intel(t) => t.enviadas,
            Placa::Serie7(t) => t.enviadas,
            Placa::Broadcom(t) => t.enviadas(),
            Placa::Simulada(_, n) => *n,
        }
    }
    fn interruptor(&self) -> bool {
        match self {
            Placa::Intel(t) => t.interruptor,
            Placa::Serie7(t) => t.interruptor,
            _ => true,
        }
    }
    fn mac(&self) -> [u8; 6] {
        match self {
            Placa::Intel(t) => t.mac,
            Placa::Serie7(t) => t.mem.mac,
            Placa::Broadcom(t) => t.mac(),
            Placa::Simulada(..) => MAC_SIMULADA,
        }
    }
    /// Cómo se llama en Ajustes.
    fn tipo(&self) -> &'static CStr {
        match self {
            Placa::Intel(t) => t.m.tipo,
            Placa::Serie7(t) => t.m.tipo,
            Placa::Broadcom(_) => c"WiFi BCM4322",
            Placa::Simulada(..) => c"WiFi simulada",
        }
    }
    /// La tarjeta ha dejado de funcionar: hay que arrancarla otra vez.
    fn fallo(&self) -> bool {
        match self {
            Placa::Intel(t) => t.fallo,
            Placa::Serie7(t) => t.fallo,
            Placa::Broadcom(t) => t.fallo,
            Placa::Simulada(..) => false,
        }
    }
    fn rearranca(&mut self) -> Result<(), &'static str> {
        match self {
            Placa::Intel(t) => {
                t.fallo = false;
                t.para();
                t.arranca(false).and_then(|_| t.ajusta())
            }
            Placa::Serie7(t) => t.rearranca(),
            Placa::Broadcom(t) => t.rearranca(),
            Placa::Simulada(..) => Ok(()),
        }
    }
}

/// La placa vista por la estación.
struct Hierro<'a>(&'a mut Placa);
impl Radio for Hierro<'_> {
    fn ahora(&self) -> u64 { ahora() }
    fn manda(&mut self, t: &[u8]) {
        if !self.0.manda_trama(t, 2) {
            registro!("wifi: no se puede mandar una trama");
        }
    }
    fn sintoniza(&mut self, r: &Red) {
        match &mut *self.0 {
            Placa::Intel(t) => t.sintoniza(r),
            Placa::Serie7(t) => t.sintoniza(r),
            Placa::Broadcom(t) => t.sintoniza(r),
            Placa::Simulada(a, _) => a.sintoniza(r.bssid),
        }
    }
    fn asociada(&mut self, r: &Red, aid: u16) {
        match &mut *self.0 {
            Placa::Intel(t) => t.asociada(r, aid),
            Placa::Serie7(t) => t.asociada(r, aid),
            Placa::Broadcom(t) => t.asociada(r),
            Placa::Simulada(..) => registro!("wifi: asociada (canal {}, señal {} dBm, simulada)", r.canal, r.senal),
        }
    }
    fn suelta(&mut self) {
        match &mut *self.0 {
            Placa::Intel(t) => t.suelta(),
            Placa::Serie7(t) => t.suelta(),
            Placa::Broadcom(t) => t.suelta(),
            Placa::Simulada(a, _) => a.suelta(),
        }
    }
}

/// Lo que se pide desde el escritorio.
#[derive(Clone, Copy)]
enum Pide { Nada, Busca, Conecta([u8; 32], u8, [u8; 64], u8), Desconecta, Olvida([u8; 32], u8) }

/// Las redes recordadas, en `/sys/ZUNZUN/WIFI.TXT` (ningún programa lo puede leer ni escribir; `kernel/sesion.c`): el nombre
/// y la clave de la red que sale de la contraseña, nunca la contraseña. Una línea por red: `red NOMBRE CLAVE`, en hexadecimal
/// (`-` si la red es abierta).
const RECORDADAS: &CStr = c"/sys/ZUNZUN/WIFI.TXT";
#[derive(Clone, Copy, PartialEq, Eq)]
struct Recordada { nombre: [u8; 32], n: u8, pmk: Option<[u8; 32]> }
impl Recordada {
    fn nombre(&self) -> &[u8] { &self.nombre[..self.n as usize] }
}
struct Recuerdo { r: [Recordada; 16], n: usize }
impl Recuerdo {
    fn busca(&self, nombre: &[u8]) -> Option<usize> { self.r[..self.n].iter().position(|g| g.nombre() == nombre) }
    fn lee() -> Recuerdo {
        let mut m = Recuerdo { r: [Recordada { nombre: [0; 32], n: 0, pmk: None }; 16], n: 0 };
        let mut largo = 0u64;
        // SEGURIDAD: camino terminado en cero; `largo` es nuestro.
        let p = unsafe { c::vfs_slurp(RECORDADAS.as_ptr(), &mut largo) };
        if p.is_null() {
            return m;
        }
        {
            // SEGURIDAD: `vfs_slurp` da `largo` bytes suyos, que se liberan justo después.
            let b = unsafe { core::slice::from_raw_parts(p, largo as usize) };
            for l in b.split(|&c| c == b'\n') {
                let mut c = l.split(|&c| c == b' ');
                let (Some(b"red"), Some(h), Some(k)) = (c.next(), c.next(), c.next()) else { continue };
                let mut g = Recordada { nombre: [0; 32], n: 0, pmk: None };
                let Some(n) = de_hex(h, &mut g.nombre) else { continue };
                if n == 0 || m.n == m.r.len() {
                    continue;
                }
                g.n = n as u8;
                if k != b"-" {
                    let mut pmk = [0u8; 32];
                    if de_hex(k, &mut pmk) != Some(32) {
                        continue;
                    }
                    g.pmk = Some(pmk);
                }
                m.r[m.n] = g;
                m.n += 1;
            }
        }
        // SEGURIDAD: lo dio `vfs_slurp` con `kmalloc` y ya no se usa.
        unsafe { crate::memoria::kfree(p.cast()) };
        m
    }
    fn guarda(&self) {
        let mut b = [0u8; 16 * 140];
        let mut n = 0;
        for g in &self.r[..self.n] {
            b[n..n + 4].copy_from_slice(b"red ");
            n += 4;
            n += a_hex(g.nombre(), &mut b[n..]);
            b[n] = b' ';
            n += 1;
            match &g.pmk {
                Some(k) => n += a_hex(k, &mut b[n..]),
                None => {
                    b[n] = b'-';
                    n += 1;
                }
            }
            b[n] = b'\n';
            n += 1;
        }
        // SEGURIDAD: `b` mide al menos `n` bytes.
        let e = unsafe { c::sess_wifi_guarda(b.as_ptr(), n as u64) };
        borra(&mut b);
        if e != 0 {
            registro!("wifi: no se pueden guardar las redes recordadas ({e})");
        }
    }
    /// Recuerda una red (o cambia su clave). La más reciente va primero; si no caben, se olvida la más antigua.
    fn apunta(&mut self, g: Recordada) {
        if let Some(i) = self.busca(g.nombre()) {
            if self.r[i] == g {
                return;
            }
            self.r.copy_within(i + 1..self.n, i);
            self.n -= 1;
        }
        let n = self.n.min(self.r.len() - 1);
        self.r.copy_within(0..n, 1);
        self.r[0] = g;
        self.n = n + 1;
        self.guarda();
    }
    fn olvida(&mut self, nombre: &[u8]) -> bool {
        let Some(i) = self.busca(nombre) else { return false };
        self.r.copy_within(i + 1..self.n, i);
        self.n -= 1;
        self.guarda();
        true
    }
}
/// Borra una contraseña o una clave de la memoria, sin que el compilador se salte el borrado por no volver a leerla.
fn borra(b: &mut [u8]) {
    b.fill(0);
    core::hint::black_box(&*b);
}

fn de_hex(h: &[u8], o: &mut [u8]) -> Option<usize> {
    if h.len() % 2 != 0 || h.len() / 2 > o.len() {
        return None;
    }
    let v = |c: u8| (c as char).to_digit(16);
    for (k, p) in h.chunks(2).enumerate() {
        o[k] = (v(p[0])? * 16 + v(p[1])?) as u8;
    }
    Some(h.len() / 2)
}
fn a_hex(d: &[u8], o: &mut [u8]) -> usize {
    const H: &[u8; 16] = b"0123456789abcdef";
    for (k, &x) in d.iter().enumerate() {
        o[k * 2] = H[(x >> 4) as usize];
        o[k * 2 + 1] = H[(x & 15) as usize];
    }
    d.len() * 2
}

/// Lo que ve el escritorio: se copia cada poco, para que nunca tenga que esperar a la tarjeta.
struct Foto { estado: [u8; 128], lista: [u8; 32 * 48], n: usize }

struct Dentro {
    t: Placa,
    e: Caja<Estacion>,
    ultima_busqueda: u64,
    ultima_foto: u64,
    recuerdo: Recuerdo,
    /// La red que se ha pedido (a mano o sola), para recordarla cuando se entre.
    pedida: Option<Recordada>,
    /// Desconectada a mano: no se vuelve a entrar sola hasta que se pida otra red.
    a_mano: bool,
    /// Hasta cuándo no se prueba sola cada red recordada (después de un intento).
    veto: [u64; 16],
    ultimo_auto: u64,
    antes: Estado,
    cuenta_dicha: u32,
    redes_dichas: usize,
    buscando: bool,
    /// Lo que quiere mandar el sistema y todavía no cabe en la tarjeta.
    esperan: Paquetes,
}
impl Dentro {
    /// Cifra un paquete del sistema y lo manda. `false`: no sale (sin red, o la tarjeta no lo quiere).
    fn envia(&mut self, e: &[u8]) -> bool {
        let t = self.e.envia(e);
        !t.is_empty() && self.t.manda_trama(t, 108)
    }
    /// Que se pueda volver a probar sola con las redes recordadas, como mucho dentro de `ms`.
    fn sin_veto(&mut self, ms: u64) {
        let t = ahora() + ms;
        self.veto.iter_mut().for_each(|v| *v = (*v).min(t));
    }
    /// Los que no cabían, en cuanto hay sitio.
    #[inline(never)]
    fn salen(&mut self) {
        if self.e.estado != Estado::Conectada {
            self.esperan.cuantas = 0; // eran para la red de antes
        }
        let mut e = [0u8; 1514];
        while self.esperan.cuantas > 0 && self.t.cabe() {
            let n = self.esperan.saca(&mut e);
            self.envia(&e[..n]);
        }
    }
    /// Lo que se hace a menudo: lo que llega, las esperas de la estación y buscar redes si no hay ninguna.
    #[inline(never)]
    fn trabaja(&mut self, w: &Wifi) {
        self.t.sondea();
        let mut eth = [0u8; 1600];
        let mut t = [0u8; LLEGADA];
        while let Some((n, canal, senal)) = self.t.llegada(&mut t) {
            let m = self.e.recibe(&mut t[..n], canal, senal, &mut Hierro(&mut self.t), &mut eth);
            if m > 0 {
                w.sale.coge().mete_o_vacia(&eth[..m]);
            }
        }
        self.salen();
        // mientras se buscan redes la radio va de canal en canal: entrar en una red espera a que acabe
        let buscando = self.t.buscando();
        let quieta = !(buscando && self.e.estado == Estado::Libre);
        if quieta {
            self.e.tiempo(&mut Hierro(&mut self.t));
        }
        let pide = {
            let mut g = w.pide.coge();
            if !quieta && matches!(*g, Pide::Conecta(..)) {
                Pide::Nada
            } else {
                let p = core::mem::replace(&mut *g, Pide::Conecta([0; 32], 0, [0; 64], 0)); // tapa la contraseña que quedaba ahí
                core::hint::black_box(&*g);
                *g = Pide::Nada;
                p
            }
        };
        match pide {
            Pide::Nada => {}
            Pide::Busca => self.busca(),
            Pide::Desconecta => {
                self.e.desconecta(&mut Hierro(&mut self.t));
                self.a_mano = true;
                registro!("wifi: desconectada");
            }
            Pide::Olvida(nombre, n) => {
                let nombre = &nombre[..n as usize];
                let suya = self.e.quiere().is_some_and(|r| r.nombre() == nombre) || (self.e.estado != Estado::Libre && self.e.red.nombre() == nombre);
                if suya {
                    self.e.desconecta(&mut Hierro(&mut self.t));
                    self.a_mano = true;
                }
                if self.recuerdo.olvida(nombre) {
                    registro!("wifi: red olvidada");
                }
            }
            Pide::Conecta(nombre, n, mut clave, k) => {
                let nombre = &nombre[..n as usize];
                if let Some(red) = self.e.lista.busca(nombre) {
                    // sin contraseña nueva, la que se recuerda
                    let vieja = self.recuerdo.busca(nombre).and_then(|i| self.recuerdo.r[i].pmk);
                    let pmk = if red.cifrada() && k > 0 { Some(clave_de_red(&clave[..k as usize], nombre)) } else if red.cifrada() { vieja } else { None };
                    if !red.sirve {
                        registro!("wifi: no se puede entrar en esa red: {}", red.pega);
                    } else if red.cifrada() && pmk.is_none() {
                        registro!("wifi: falta la contraseña");
                    } else {
                        let mut g = Recordada { nombre: [0; 32], n: n as u8, pmk };
                        g.nombre[..nombre.len()].copy_from_slice(nombre);
                        self.entra(red, g);
                    }
                } else {
                    registro!("wifi: esa red no está a la vista");
                }
                borra(&mut clave);
            }
        }
        // al entrar en una red pedida, se recuerda
        let est = self.e.estado;
        let nuevo = self.e.cuenta_aviso != self.cuenta_dicha;
        if est != self.antes || nuevo {
            self.cuenta_dicha = self.e.cuenta_aviso;
            match (est, self.e.aviso) {
                (Estado::Libre, a) if nuevo && !a.is_empty() => registro!("wifi: {} ({a})", est.nombre()),
                _ => registro!("wifi: {}", est.nombre()),
            }
            if est == Estado::Libre && self.e.aviso == ru_wifi::estado::NO_CONTESTA {
                self.sin_veto(10_000); // puede haber sido mala suerte: se prueba otra vez pronto
            }
        }
        if est == Estado::Conectada && self.antes != Estado::Conectada {
            if let Some(g) = self.pedida.take().filter(|g| g.nombre() == self.e.red.nombre()) {
                self.recuerdo.apunta(g);
            }
        }
        self.antes = est;
        // sola, a la red recordada que mejor se oiga
        if est == Estado::Libre && quieta && self.e.quiere().is_none() && !self.a_mano && ahora() - self.ultimo_auto > 3000 {
            self.ultimo_auto = ahora();
            let mut mejor: Option<(usize, Red)> = None;
            for (i, g) in self.recuerdo.r[..self.recuerdo.n].iter().enumerate() {
                if ahora() < self.veto[i] {
                    continue;
                }
                if let Some(r) = self.e.lista.busca(g.nombre()).filter(|r| r.sirve && r.cifrada() == g.pmk.is_some()) {
                    if mejor.is_none_or(|(_, m)| r.senal > m.senal) {
                        mejor = Some((i, r));
                    }
                }
            }
            if let Some((i, r)) = mejor {
                self.veto[i] = ahora() + 60000;
                registro!("wifi: red recordada a la vista");
                let g = self.recuerdo.r[i];
                self.entra(r, g);
            }
        }
        // sin red, se mira qué hay cada poco
        let libre = self.e.estado == Estado::Libre;
        let cada = if self.e.lista.n == 0 { 5000 } else { 15000 };
        if libre && !self.t.buscando() && ahora() - self.ultima_busqueda > cada {
            self.busca();
        }
        w.conectada.store(self.e.estado == Estado::Conectada, Relaxed);
        let buscando = self.t.buscando();
        if self.buscando && !buscando && self.e.lista.n != self.redes_dichas {
            // para el registro basta cuántas: los nombres de las redes de los vecinos no se apuntan
            self.redes_dichas = self.e.lista.n;
            registro!("wifi: {} redes a la vista", self.e.lista.n);
        }
        self.buscando = buscando;
        if ahora() - self.ultima_foto > 200 {
            self.ultima_foto = ahora();
            let mut f = w.foto.coge();
            self.estado(&mut f.estado);
            let Foto { lista, n, .. } = &mut *f;
            *n = self.lista(lista);
        }
    }
    fn entra(&mut self, red: Red, g: Recordada) {
        self.e.remueve(&rdtsc().to_le_bytes());
        registro!("wifi: conectando (canal {}, {}, señal {} dBm)", red.canal, red.seguridad.nombre(), red.senal);
        self.a_mano = false;
        self.pedida = Some(g);
        self.e.conecta(red, g.pmk, &mut Hierro(&mut self.t));
    }
    fn busca(&mut self) {
        self.ultima_busqueda = ahora();
        self.e.lista.limpia(ahora(), 60000);
        let asociada = (self.e.estado == Estado::Conectada).then_some(self.e.red.intervalo);
        if let Err(e) = self.t.busca(asociada) {
            registro!("wifi: no se puede buscar redes: {e}");
        }
    }
    /// Cómo está el WiFi (128 bytes).
    fn estado(&self, o: &mut [u8; 128]) {
        o.fill(0);
        o[0] = HAY.load(Relaxed) as u8;
        o[1] = match self.e.estado { Estado::Libre => 0, Estado::Autenticando => 1, Estado::Asociando => 2, Estado::Claves => 3, Estado::Conectada => 4 };
        let r = if self.e.estado == Estado::Libre { self.e.quiere().copied() } else { Some(self.e.red) };
        if let Some(r) = r {
            o[2] = r.senal as u8;
            o[3] = r.canal;
            o[4] = r.largo;
            o[5] = r.seguridad as u8;
            o[8..40].copy_from_slice(&r.nombre);
        }
        o[6] = self.buscando as u8;
        o[7] = self.e.lista.n as u8;
        let a = self.e.aviso.as_bytes();
        let n = a.len().min(63);
        o[40..40 + n].copy_from_slice(&a[..n]);
        o[104..108].copy_from_slice(&self.e.cuenta_aviso.to_le_bytes());
        o[108..112].copy_from_slice(&self.t.enviadas().to_le_bytes());
        o[112] = self.t.interruptor() as u8;
        let (pais, votos, total) = self.e.lista.pais();
        o[113..115].copy_from_slice(&pais);
        (o[115], o[116]) = (votos, total);
    }
    /// La lista de redes: 48 bytes cada una (nombre 32, largo, señal, canal, seguridad, sirve, conectada, y por qué no sirve).
    fn lista(&self, o: &mut [u8; 32 * 48]) -> usize {
        let mut n = 0;
        let mut vistos = [[0u8; 32]; 32];
        for r in self.e.lista.todas() {
            // una línea por nombre (el punto de acceso que mejor se oye); las escondidas no salen
            if r.largo == 0 || vistos[..n].contains(&r.nombre) || n >= 32 {
                continue;
            }
            vistos[n] = r.nombre;
            let b = &mut o[n * 48..n * 48 + 48];
            b.fill(0);
            b[..32].copy_from_slice(&r.nombre);
            b[32] = r.largo;
            b[33] = r.senal as u8;
            b[34] = r.canal;
            b[35] = r.seguridad as u8;
            b[36] = r.sirve as u8;
            b[37] = (self.e.estado != Estado::Libre && self.e.red.nombre() == r.nombre()) as u8;
            b[38] = self.recuerdo.busca(r.nombre()).is_some() as u8;
            n += 1;
        }
        n
    }
}

struct Wifi { d: Turno<Option<Dentro>>, sale: Turno<Paquetes>, pide: Turno<Pide>, foto: Turno<Foto>, conectada: AtomicBool }
static WIFI: Turno<Option<&'static Wifi>> = Turno::nuevo(None);

/// Las tarjetas que se saben llevar.
#[derive(Clone, Copy)]
enum Cual { Intel(&'static Modelo), Serie7(&'static ordenes7::Modelo), Broadcom }
impl Cual {
    fn es(p: &Pci) -> Option<Cual> {
        let (f, a) = p.id();
        modelos::de(f, a).map(Cual::Intel).or(ordenes7::de(f, a).map(Cual::Serie7)).or(ru_broadcom::se_sabe(f, a).then_some(Cual::Broadcom))
    }
    /// Quién la hace y cómo se llama.
    fn nombre(self) -> (&'static str, &'static str) {
        match self {
            Cual::Intel(m) => ("Intel", m.nombre),
            Cual::Serie7(m) => ("Intel", m.nombre),
            Cual::Broadcom => ("Broadcom", "BCM4322"),
        }
    }
}
/// Algo de azar para las claves: el reloj del procesador, que con lo que ha tardado cada cosa no hay quien lo adivine.
fn azar() -> [u8; 32] {
    let mut azar = [0u8; 32];
    for (k, b) in azar.chunks_mut(8).enumerate() {
        b.copy_from_slice(&(rdtsc().rotate_left(k as u32 * 13) ^ ahora()).to_le_bytes());
        udelay(3);
    }
    azar
}
/// Busca la tarjeta y, si está, echa a andar su tarea.
#[unsafe(no_mangle)]
extern "C" fn wifi_init() {
    // qué tarjetas hay, con quién las montó: así un diagnóstico dice cuál es aunque no se sepa llevar
    for p in pci::todos().iter().filter(|p| p.clase() == (0x02, 0x80)) {
        let ((f, a), s) = (p.id(), p.lee(0x2C));
        registro!("wifi: tarjeta {f:04x}:{a:04x} de {:04x}:{:04x}: {}", s & 0xffff, s >> 16, Cual::es(p).map_or("todavía no se sabe llevar", |c| c.nombre().1));
    }
    let Some((p, cual)) = pci::todos().iter().find_map(|p| Some((p, Cual::es(p)?))) else {
        // sin tarjeta: las memorias de prueba (QEMU) pueden pedir el aire de mentira
        lanza(c"wifi", (), |()| simulada());
        return;
    };
    let (de, nombre) = cual.nombre();
    registro!("wifi: {de} {nombre} ({:04x}), en marcha aparte", p.id().1);
    DE.store(if matches!(cual, Cual::Broadcom) { 2 } else { 1 }, Relaxed);
    hay(Hay::Arrancando);
    lanza(c"wifi", (p, cual), |(p, cual)| {
        pinta_pila();
        // primero se arranca la tarjeta y, ya terminado eso (y libre su sitio en la pila), se atiende
        let placa = match cual {
            Cual::Intel(m) => empieza(p, m),
            Cual::Serie7(m) => iwm::empieza(p, m),
            Cual::Broadcom => empieza_broadcom(p),
        };
        if let Err(e) = placa.and_then(|placa| corre(placa, azar())) {
            registro!("wifi: {e}");
            if HAY.load(Relaxed) != Hay::SinFirmware as u32 {
                hay(Hay::Fallo);
            }
        }
    });
}
const MAC_SIMULADA: [u8; 6] = [0x02, 0x5a, 0x5a, 0, 0, 1];
/// El aire de mentira de las pruebas, si la memoria lleva `ZUNZUN/WIFI-SIMULADA.TXT` (se mira medio minuto, mientras se monta).
fn simulada() {
    pinta_pila();
    for _ in 0..15 {
        msleep(2000);
        let mut n = 0u64;
        // SEGURIDAD: camino terminado en cero; `n` es nuestro.
        let p = unsafe { c::vfs_slurp(c"/sys/ZUNZUN/WIFI-SIMULADA.TXT".as_ptr(), &mut n) };
        if p.is_null() {
            continue;
        }
        // SEGURIDAD: `vfs_slurp` da `n` bytes suyos.
        let texto = unsafe { core::slice::from_raw_parts(p, n as usize) };
        // «firmware», o «firmware 0084» para buscar el de otra tarjeta
        let pide_fw = texto.starts_with(b"firmware").then(|| {
            let id = texto.get(9..13).and_then(|t| core::str::from_utf8(t).ok()).and_then(|t| u16::from_str_radix(t, 16).ok());
            modelos::de(0x8086, id.unwrap_or(0x0085)).unwrap_or(&modelos::MODELOS[0])
        });
        // SEGURIDAD: lo dio `vfs_slurp` y ya no se usa.
        unsafe { crate::memoria::kfree(p.cast()) };
        registro!("wifi: simulada para las pruebas (no hay tarjeta)");
        if let Some(m) = pide_fw {
            // la prueba de buscar el archivo de Intel (tools/wifi_test.py, si el Mac tiene el archivo): se busca como en el X220
            let fw = firmware(&Archivo::de(m));
            let ok = firmware::lee(fw).is_ok();
            registro!("wifi: prueba del archivo de Intel: {} ({} bytes)", if ok { "bien" } else { "MAL" }, fw.len());
        }
        let aire = Caja::nueva(Aire::nuevo(MAC_SIMULADA, clave_de_red(simulada::CONTRASENA, simulada::WPA2)));
        hay(Hay::Lista);
        if let Err(e) = corre(Placa::Simulada(aire, 0), [0x3c; 32]) {
            registro!("wifi: {e}");
        }
        return;
    }
}
/// Un archivo del fabricante de la tarjeta, de los que van en `ZUNZUN/FIRMWARE/`: de quién es, su versión y su huella SHA-256.
pub(crate) struct Archivo<'a> { pub quien: &'static str, pub nombre: &'a str, pub de: &'a str, pub version: &'a str, pub huella: &'a [u8; 32] }
impl Archivo<'_> {
    fn de(m: &Modelo) -> Archivo<'_> { Archivo { quien: "wifi", nombre: m.archivo, de: "Intel", version: m.version, huella: &m.huella } }
}
/// Lee el archivo de `camino` si está y es el bueno. Si no es el bueno, se libera y se avisa una vez. La tarjeta lee y
/// escribe en toda la memoria del equipo, así que solo se le carga el archivo exacto de su modelo (por su huella SHA-256): uno
/// cambiado (por ejemplo, en una memoria USB ajena) no se usa.
fn lee_firmware(m: &Archivo, camino: &CStr, avisado: &mut bool) -> Option<&'static [u8]> {
    let mut n = 0u64;
    // SEGURIDAD: camino terminado en cero; `n` es nuestro.
    let p = unsafe { c::vfs_slurp(camino.as_ptr(), &mut n) };
    if p.is_null() {
        return None;
    }
    // SEGURIDAD: `vfs_slurp` da `n` bytes suyos.
    let b = unsafe { core::slice::from_raw_parts(p, n as usize) };
    let mut h = [0u8; 32];
    // SEGURIDAD: `b` mide `n` bytes y `h` 32.
    unsafe { c::sha256(b.as_ptr(), n as i64, h.as_mut_ptr()) };
    if h != *m.huella {
        if !*avisado {
            *avisado = true;
            registro!("{}: {} no es el archivo de {} {} (huella {:02x}{:02x}{:02x}{:02x}...): no se usa", m.quien, camino.to_str().unwrap_or("?"), m.de, m.version, h[0], h[1], h[2], h[3]);
        }
        // SEGURIDAD: lo dio `vfs_slurp` con `kmalloc` y ya no se usa.
        unsafe { crate::memoria::kfree(p.cast()) };
        return None;
    }
    // el bueno se queda para siempre: hace falta cada vez que se vuelve a arrancar la tarjeta
    Some(b)
}
/// Busca un archivo del fabricante: primero en el disco del sistema y, si no está, en cualquier otro disco (por ejemplo, la
/// memoria USB cuando el sistema arranca del disco de dentro).
pub(crate) fn en_los_discos(modelo: &Archivo, avisado: &mut bool) -> Option<&'static [u8]> {
    // «/disco/ZUNZUN/FIRMWARE/archivo», terminado en cero
    fn camino<'a>(o: &'a mut [u8; 96], disco: &[u8], archivo: &str) -> Option<&'a CStr> {
        let mut n = 0;
        for t in [b"/", disco, b"/ZUNZUN/FIRMWARE/", archivo.as_bytes(), b"\0"] {
            o.get_mut(n..n + t.len())?.copy_from_slice(t);
            n += t.len();
        }
        CStr::from_bytes_until_nul(o).ok()
    }
    let mut o = [0u8; 96];
    if let Some(b) = camino(&mut o, b"sys", modelo.nombre).and_then(|c| lee_firmware(modelo, c, avisado)) {
        return Some(b);
    }
    let mut m = [c::Montado { nombre: [0; 16], tipo: [0; 8], etiqueta: [0; 16], total: 0, libre: 0, aparato: [0; 16], solo_lectura: 0, relleno: 0 }; 16];
    // SEGURIDAD: caben 16.
    let n = unsafe { c::vfs_mounts(m.as_mut_ptr(), 16) }.clamp(0, 16) as usize;
    for d in &m[..n] {
        let nombre = CStr::from_bytes_until_nul(&d.nombre).map(|s| s.to_bytes()).unwrap_or(b"");
        if nombre.is_empty() || nombre == b"sys" || !d.tipo.starts_with(b"fat") {
            continue;
        }
        let mut o = [0u8; 96];
        if let Some(b) = camino(&mut o, nombre, modelo.nombre).and_then(|c| lee_firmware(modelo, c, avisado)) {
            registro!("{}: {} está en /{}", modelo.quien, modelo.nombre, core::str::from_utf8(nombre).unwrap_or("?"));
            return Some(b);
        }
    }
    None
}
/// Cuántas veces se mira, una por segundo, antes de decir que falta: lo que puede tardar en aparecer una memoria USB.
const AVISO: u32 = 25;
/// Lo que se hace entre una búsqueda y la siguiente: al principio se mira cada segundo y luego, ya avisado, cada cinco.
fn sigue_mirando(k: u32, falta: impl FnOnce() -> ru_comun::Cadena<120>) {
    if k == 0 {
        registro!("wifi: esperando a la memoria USB para leer el programa de la tarjeta");
    }
    if k == AVISO {
        hay(Hay::SinFirmware);
        registro!("wifi: falta ZUNZUN/FIRMWARE/{} (en el disco del sistema o en una memoria USB); se sigue mirando", falta().texto());
    }
    msleep(if k < AVISO { 1000 } else { 5000 });
}
/// Espera hasta que aparezca un archivo del fabricante.
fn firmware(modelo: &Archivo) -> &'static [u8] {
    let mut avisado = false;
    for k in 0u32.. {
        if let Some(b) = en_los_discos(modelo, &mut avisado) {
            return b;
        }
        sigue_mirando(k, || {
            let mut t = ru_comun::Cadena::nueva();
            let _ = core::fmt::Write::write_str(&mut t, modelo.nombre);
            t
        });
    }
    unreachable!()
}
/// Los archivos del programa de la tarjeta de Broadcom que se han ido encontrando, de cada juego.
#[derive(Default)]
struct Encontrados { archivos: [[Option<&'static [u8]>; 3]; 2], avisado: [[bool; 3]; 2] }
impl Encontrados {
    /// Mira otra vez los que falten del juego `j`. Dice si ya están todos.
    fn mira(&mut self, j: usize) -> bool {
        let juego = &JUEGOS[j];
        for ((nombre, huella), (o, avisado)) in juego.archivos.iter().zip(self.archivos[j].iter_mut().zip(&mut self.avisado[j])) {
            if o.is_none() {
                *o = en_los_discos(&Archivo { quien: "wifi", nombre, de: "Broadcom", version: juego.version, huella }, avisado);
            }
        }
        self.archivos[j].iter().flatten().count() == juego.archivos.len()
    }
    /// Espera a que haya uno entero: el de esta tarjeta o, si a los pocos segundos no ha aparecido y no se ha probado ya, el otro.
    fn espera(&mut self, solo: bool) -> Result<(usize, Programa<'static>), &'static str> {
        const PACIENCIA: u32 = 5;
        let mut otro = 0;
        for k in if solo { AVISO } else { 0 }.. {
            let j = if self.mira(0) {
                0
            } else {
                otro += (!solo && self.mira(1)) as u32;
                if otro <= PACIENCIA {
                    sigue_mirando(k, || {
                        let mut t = ru_comun::Cadena::nueva();
                        for (n, (a, _)) in JUEGOS[0].archivos.iter().zip(&self.archivos[0]).filter(|(_, o)| o.is_none()).map(|(a, _)| a).enumerate() {
                            let _ = core::fmt::Write::write_fmt(&mut t, format_args!("{}{a}", if n > 0 { ", " } else { "" }));
                        }
                        t
                    });
                    continue;
                }
                1
            };
            let mut a = [&[][..]; 3];
            let n = self.archivos[j].iter().flatten().zip(&mut a).map(|(b, a)| *a = b).count();
            return Programa::nuevo(&JUEGOS[j], &a[..n]).map(|p| (j, p)).ok_or("el programa de la tarjeta no se entiende");
        }
        unreachable!()
    }
}
/// La tarjeta de Intel, por memoria y sin interrupciones (se sondea). Da sus registros y dónde describe su enlace PCIe (0: no se sabe).
fn prepara_pci(p: &Pci) -> Result<(u64, i32), &'static str> {
    p.pon(0x40, p.lee(0x40) & !0xff00);
    p.enciende(true, false);
    p.pon16(0x04, (p.lee(0x04) as u16) | 1 << 10);
    let bar = p.zona(0);
    if bar == 0 {
        return Err("la tarjeta no tiene registros");
    }
    let mut pcie = 0;
    let mut c = (p.lee(0x34) & 0xfc) as i32;
    for _ in 0..48 {
        if c == 0 {
            break;
        }
        let v = p.lee(c);
        if v & 0xff == 0x10 {
            pcie = c;
            break;
        }
        c = ((v >> 8) & 0xfc) as i32;
    }
    Ok((bar, pcie))
}
/// Enciende la tarjeta y la deja lista. Devuelve la placa para `corre`, que se llama después (no desde aquí: así las dos no
/// ocupan la pila a la vez).
#[inline(never)]
fn empieza(p: &'static Pci, m: &'static Modelo) -> Result<Placa, &'static str> {
    let (bar, pcie) = prepara_pci(p)?;
    let fw = firmware(&Archivo::de(m));
    let ind = firmware::lee(fw).map_err(|_| "el archivo del programa de la tarjeta no es el que toca")?;
    let v = firmware::version(ind.version);
    registro!("wifi: programa de Intel {}.{}.{}.{} ({} bytes)", v[0], v[1], v[2], v[3], fw.len());
    let rx: [Option<Dma>; 64] = core::array::from_fn(|_| Dma::si_hay(4096));
    if rx.iter().any(|d| d.is_none()) {
        return Err("no hay memoria para la tarjeta");
    }
    let rx = rx.map(|d| d.unwrap_or_else(|| Dma::nueva(4096)));
    let mut t = Caja::nueva(Tarjeta {
        r: Registros::nuevos(bar, 0x2000), p, m, pcie, otp: false, prom_base: 0, mac: [0; 6], rfcfg: 0, ant_tx: 0, ant_rx: 0, calib_ver: 0, cristal: 0,
        canales: [0; 15], fw, ind, rx_desc: dma(256)?, rx_est: dma(16)?, rx, rx_cur: 0, kw: dma(4096)?, sched: dma(20 * 320 * 2)?,
        carga: Dma::si_hay(256 * 1024).or_else(|| Dma::si_hay(65536)).ok_or("no hay memoria para la tarjeta")?, vacio: dma(256 * 128)?, grande: dma(4096)?,
        ordenes: Cola { q: 4, anillo: dma(256 * 128)?, ranuras: dma(256 * RANURA_ORDEN)?, cur: 0 },
        datos: Cola { q: 0, anillo: dma(256 * 128)?, ranuras: dma(TRAMAS * RANURA_TRAMA)?, cur: 0 },
        sched_base: 0, viva: None, calibrada: false, calib: dma(5 * CALIB)?, calib_n: [0; 5], respondida: None,
        llegan: Llegadas { mem: dma(LLEGADAS * LLEGADA)?, n: [(0, 0, 0); LLEGADAS], ini: 0, cuantas: 0, perdidas: 0 }, tmp: Caja::ceros(),
        en_vuelo: 0, buscando: false, busqueda_desde: 0, fallo: false, errptr: 0, dichas: [(0, 0); 32], n_dichas: 0, paso: 0, saltar: 0,
        con_calma: false, radio_linux: false, interruptor: true, fisica: (0, -127), rxon: Rxon::default(), enviadas: 0,
        no_llegan: 0,
    });
    for (k, b) in t.rx.iter().enumerate() {
        t.rx_desc.pon32(k * 4, b.fisica() >> 8);
    }
    t.prepara()?;
    let rev = t.lee(HW_REV);
    registro!("wifi: revisión {:08x} (tipo {})", rev, (rev >> 4) & 0x1f);
    if (rev >> 4) & 0x1f != m.serie as u32 {
        registro!("wifi: se esperaba el tipo {}", m.serie as u32);
    }
    t.lee_memoria()?;
    registro!(
        "wifi: {} leída: antenas {:x}/{:x}, calibración v{}, fabricante {:02x}:{:02x}:{:02x}",
        if t.otp { "OTP" } else { "EEPROM" }, t.ant_tx, t.ant_rx, t.calib_ver, t.mac[0], t.mac[1], t.mac[2]
    );
    let (c, n) = t.canales_24();
    let mut lista = ru_comun::Cadena::<80>::nueva();
    for k in &c[..n] {
        let _ = core::fmt::Write::write_fmt(&mut lista, format_args!("{}{} ", k.n, if k.preguntar { "" } else { "p" }));
    }
    registro!("wifi: canales {}", lista.texto());
    // el interruptor
    t.mira_interruptor();
    if !t.interruptor {
        hay(Hay::Apagada);
        registro!("wifi: la radio está apagada con el interruptor; se espera a que la enciendan");
        while t.lee(GP_CNTRL) & INTERRUPTOR == 0 {
            msleep(1000);
        }
        t.interruptor = true;
    }
    hay(Hay::Arrancando);
    // los dos programas (el de calibrar y el normal); si algo falla, se para la tarjeta y se empieza otra vez (hasta cinco).
    // Si ha fallado con una orden que no es imprescindible, el intento siguiente se la salta; si falla dos veces con una que sí
    // lo es, se prueba a describir la radio como Linux. Todo queda en el registro.
    let mut seguidas = 0;
    for intento in 1..=5 {
        let r = t.arranca(true).and_then(|()| {
            t.para();
            t.arranca(false)
        });
        match r.and_then(|()| t.ajusta()) {
            Ok(()) => break,
            Err(e) if intento < 5 => {
                let p = t.paso;
                if p != 0 && t.saltar & 1 << p == 0 {
                    t.saltar |= 1 << p;
                    registro!("wifi: {e}; intento {} de 5, sin la orden de {}", intento + 1, nombre_paso(p));
                } else {
                    seguidas += 1;
                    if seguidas >= 2 && !t.radio_linux {
                        t.radio_linux = true;
                        registro!("wifi: {e}; intento {} de 5, con la radio descrita como en Linux", intento + 1);
                    } else {
                        registro!("wifi: {e}; intento {} de 5", intento + 1);
                    }
                }
                t.para();
                msleep(500);
            }
            Err(e) => return Err(e),
        }
    }
    hay(Hay::Lista);
    let mut sin = ru_comun::Cadena::<160>::nueva();
    for p in 1..32 {
        if t.saltar & 1 << p != 0 {
            let _ = core::fmt::Write::write_fmt(&mut sin, format_args!(", sin {}", nombre_paso(p)));
        }
    }
    registro!("wifi: lista{}{}", sin.texto(), if t.radio_linux { ", con la radio descrita como en Linux" } else { "" });
    Ok(Placa::Intel(t))
}
/// Lo mismo, con la de Broadcom de los Mac.
#[inline(never)]
fn empieza_broadcom(p: &'static Pci) -> Result<Placa, &'static str> {
    let (mut archivos, mut solo) = (Encontrados::default(), false);
    loop {
        let (j, programa) = archivos.espera(solo)?;
        hay(Hay::Arrancando);
        let mut t = Broadcom::nueva(p, programa)?;
        // con el programa de otras tarjetas, una vez de cada manera y ya
        let veces = if j == 0 { 4 } else { 2 };
        for intento in 1..=veces {
            let Err(e) = t.arranca() else {
                hay(Hay::Lista);
                registro!("wifi: lista");
                return Ok(Placa::Broadcom(t));
            };
            // que no se quede usando una memoria que ya no va a ser suya
            t.para();
            if intento < veces {
                registro!("wifi: {e}; intento {} de {veces}", intento + 1);
                t.otra_manera();
                msleep(500);
            } else if j == 0 || t.anduvo {
                return Err(e);
            } else {
                registro!("wifi: {e}: el {} es para otras más nuevas. Hace falta el {}", JUEGOS[j].version, JUEGOS[0].version);
            }
        }
        solo = true;
    }
}
/// Monta lo de la estación (en memoria del núcleo) y la apunta en la red. Aparte de `corre` para que lo que se construye aquí
/// no se quede ocupando su pila.
#[inline(never)]
fn monta(t: Placa, azar: [u8; 32]) -> Result<&'static Wifi, &'static str> {
    let (mac, tipo) = (t.mac(), t.tipo());
    let (sale, esperan) = (Paquetes::nueva()?, Paquetes::nueva()?);
    let recuerdo = Recuerdo::lee();
    if recuerdo.n > 0 {
        registro!("wifi: {} redes recordadas", recuerdo.n);
    }
    let d = Dentro {
        t, e: Caja::nueva(Estacion::nueva(mac, azar)), ultima_busqueda: 0, ultima_foto: 0, recuerdo, pedida: None, a_mano: false, veto: [0; 16],
        ultimo_auto: 0, antes: Estado::Libre, cuenta_dicha: 0, redes_dichas: usize::MAX, buscando: false, esperan,
    };
    let w = Caja::nueva(Wifi {
        d: Turno::nuevo(Some(d)), sale: Turno::nuevo(sale), pide: Turno::nuevo(Pide::Busca), foto: Turno::nuevo(Foto { estado: [0; 128], lista: [0; 32 * 48], n: 0 }),
        conectada: AtomicBool::new(false),
    })
    .para_siempre();
    *WIFI.coge() = Some(w);
    registra(w, mac, tipo);
    Ok(w)
}
/// Pone en marcha la estación con la placa y atiende la radio para siempre (si la tarjeta falla, la vuelve a arrancar).
#[inline(never)]
fn corre(t: Placa, azar: [u8; 32]) -> Result<(), &'static str> {
    if matches!(t, Placa::Broadcom(_)) {
        SE_APAGA.store(1, Release);
    }
    let w = monta(t, azar)?;
    registro!("wifi: pila usada {} KB de {}", pila_usada() / 1024, PILA / 1024);
    let (mut reinicios, mut pila_dicha, mut mira_pila) = (0, pila_usada(), ahora() + 10_000);
    let (mut ultimo, mut tirados) = (0, 0);
    loop {
        // cuánto llega a usar de su pila: se dice si crece (y se avisa si se acerca al final)
        if ahora() >= mira_pila {
            mira_pila = ahora() + 10_000;
            let u = pila_usada();
            if u >= pila_dicha + 1024 {
                pila_dicha = u;
                registro!("wifi: pila usada {} KB de {}{}", u / 1024, PILA / 1024, if u > PILA * 3 / 4 { " (¡demasiada!)" } else { "" });
            }
            // y lo que se ha tirado por falta de sitio, cada vez que se dobla
            if let Some(d) = w.d.coge().as_ref() {
                let (entran, salen) = (w.sale.coge().perdidas + d.t.tiradas(), d.esperan.perdidas);
                if entran + salen > 2 * tirados {
                    tirados = entran + salen;
                    registro!("wifi: sin sitio para {entran} paquetes que llegaban y {salen} que salían");
                }
            }
        }
        if SE_APAGA.load(Acquire) == 2 {
            if let Some(Dentro { t: Placa::Broadcom(t), .. }) = w.d.coge().as_mut() {
                t.para();
                t.fallo = true; // y que nadie la toque ya
            }
            SE_APAGA.store(3, Release);
            return Ok(());
        }
        let mut fallo = false;
        if let Some(d) = w.d.coge().as_mut() {
            d.trabaja(w);
            fallo = d.t.fallo();
        }
        if fallo {
            // los que cuentan son los seguidos: si lleva un buen rato bien, se empieza de nuevo
            reinicios = if ahora() - ultimo > 600_000 { 1 } else { reinicios + 1 };
            ultimo = ahora();
            registro!("wifi: la tarjeta ha fallado; se vuelve a arrancar ({reinicios})");
            if reinicios > 5 {
                hay(Hay::Fallo);
                if let Some(Dentro { t: Placa::Broadcom(t), .. }) = w.d.coge().as_mut() {
                    t.para();
                    SE_APAGA.store(3, Release);
                }
                return Err("la tarjeta falla una y otra vez; se deja apagada");
            }
            hay(Hay::Arrancando);
            if let Some(d) = w.d.coge().as_mut() {
                d.e.desconecta(&mut Hierro(&mut d.t));
                match d.t.rearranca() {
                    Ok(()) => {
                        hay(Hay::Lista);
                        d.sin_veto(0); // no era culpa de la red
                    }
                    Err(e) => registro!("wifi: no vuelve: {e}"),
                }
            }
        }
        msleep(1);
    }
}

/// 1: hay una tarjeta de Broadcom en marcha; 2: se le ha pedido a su tarea que la pare; 3: ya está.
static SE_APAGA: AtomicU32 = AtomicU32::new(0);
/// El equipo se va a apagar o a reiniciar. La tarjeta de Broadcom se deja parada: si se la pilla en marcha, después de reiniciar puede no
/// dejarse llevar hasta que se le quite la corriente (con el controlador de Linux pasa).
#[unsafe(no_mangle)]
extern "C" fn wifi_apaga() {
    if SE_APAGA.compare_exchange(1, 2, AcqRel, Acquire).is_err() {
        return;
    }
    let t0 = ahora();
    while SE_APAGA.load(Acquire) == 2 && ahora() - t0 < 2000 {
        msleep(5);
    }
    registro!("wifi: {} en {} ms", if SE_APAGA.load(Acquire) == 3 { "tarjeta parada" } else { "la tarjeta no se ha podido parar" }, ahora() - t0);
}

// Lo que llama la red (`kernel/net.c`). SEGURIDAD de las cuatro: `n` es la tarjeta nuestra, que no se borra nunca, y los
// datos miden lo que se dice.
unsafe fn la_de<'a>(n: *const TarjetaRed) -> &'a Wifi { unsafe { &*(*n).mio.cast::<Wifi>() } }
unsafe extern "C" fn manda(n: *mut TarjetaRed, p: *const c_void, l: u32) -> i32 {
    let (w, e) = unsafe { (la_de(n), core::slice::from_raw_parts(p.cast::<u8>(), l as usize)) };
    let mut g = w.d.coge();
    let Some(d) = g.as_mut().filter(|d| d.e.estado == Estado::Conectada) else { return -1 };
    // en orden: si ya hay alguno esperando, detrás de él
    let bien = if d.esperan.cuantas == 0 && d.t.cabe() { d.envia(e) } else { d.esperan.mete(e) };
    if bien { 0 } else { -1 }
}
unsafe extern "C" fn recibe(n: *mut TarjetaRed, o: *mut c_void) -> i32 {
    let (w, o) = unsafe { (la_de(n), &mut *o.cast::<[u8; 1514]>()) };
    w.sale.coge().saca(o) as i32
}
unsafe extern "C" fn enlace(n: *mut TarjetaRed) -> i32 { unsafe { la_de(n) }.conectada.load(Relaxed) as i32 }
fn registra(w: &'static Wifi, mac: [u8; 6], tipo: &'static CStr) {
    let n = Caja::nueva(TarjetaRed {
        nombre: *b"wlan0\0\0\0", mac, mio: (w as *const Wifi).cast_mut().cast(), arriba: 0, tipo: tipo.as_ptr(),
        manda: Some(manda), recibe: Some(recibe), enlace: Some(enlace), cuenta: None, ido: core::ptr::null(), cuentas: [0; 4],
    })
    .para_siempre();
    // SEGURIDAD: la tarjeta vive para siempre y la red solo la usa por sus funciones.
    unsafe { c::net_register((n as *const TarjetaRed).cast_mut()) };
}

// ---------- la llamada 129, para el escritorio ----------

/// La llamada 129: 0 estado, 1 lista, 2 buscar, 3 conectar (nombre y contraseña; sin contraseña, la recordada), 4 desconectar,
/// 5 olvidar una red.
#[unsafe(no_mangle)]
extern "C" fn wifi_sys(op: i64, a: i64, b: i64, c_: i64) -> i64 {
    match op {
        0 => {
            let mut o = [0u8; 128];
            match *WIFI.coge() {
                Some(w) => o = w.foto.coge().estado,
                None => o[0] = HAY.load(Relaxed) as u8,
            }
            o[117] = DE.load(Relaxed) as u8;
            if crate::aparatos::a_usuario(a as *mut u8, &o) { 0 } else { c::E_FAULT }
        }
        1 => {
            let Some(w) = *WIFI.coge() else { return 0 };
            let max = (b.max(0) as usize / 48).min(32);
            let mut o = [0u8; 32 * 48];
            let n = {
                let f = w.foto.coge();
                o.copy_from_slice(&f.lista);
                f.n.min(max)
            };
            if crate::aparatos::a_usuario(a as *mut u8, &o[..n * 48]) { n as i64 } else { c::E_FAULT }
        }
        2..=5 => {
            let Some(w) = *WIFI.coge() else { return c::E_NOSYS };
            let pide = match op {
                2 => Pide::Busca,
                4 => Pide::Desconecta,
                5 => {
                    let n = (b & 0xff) as usize;
                    let mut nombre = [0u8; 32];
                    if n == 0 || n > 32 || !crate::aparatos::de_usuario(&mut nombre[..n], a as *const u8) {
                        return c::E_INVAL;
                    }
                    Pide::Olvida(nombre, n as u8)
                }
                _ => {
                    let (n, k) = ((b & 0xff) as usize, ((b >> 8) & 0xff) as usize);
                    if n == 0 || n > 32 || k > 63 {
                        return c::E_INVAL;
                    }
                    let mut nombre = [0u8; 32];
                    let mut clave = [0u8; 64];
                    if !crate::aparatos::de_usuario(&mut nombre[..n], a as *const u8) || (k > 0 && !crate::aparatos::de_usuario(&mut clave[..k], c_ as *const u8)) {
                        return c::E_FAULT;
                    }
                    if k > 0 && k < 8 {
                        borra(&mut clave);
                        return c::E_INVAL; // WPA2 pide 8 letras como poco
                    }
                    Pide::Conecta(nombre, n as u8, clave, k as u8)
                }
            };
            *w.pide.coge() = pide;
            0
        }
        _ => c::E_INVAL,
    }
}
