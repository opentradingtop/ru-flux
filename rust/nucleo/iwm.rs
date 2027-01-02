//! La Intel 3165 del ThinkPad E560 (8086:3165 y 3166), de la serie 7000. Se enciende y se le carga el programa casi como a las de
//! `wifi.rs`, pero el programa es de otra generación: la red se monta por piezas (canal, red, enlace, nodo y reparto del aire), las
//! órdenes están en `rust/wifi/ordenes7.rs` y cada búfer de recepción puede traer varios avisos. Primero se carga un programa que lee
//! la memoria de la tarjeta y calibra la radio, y después el normal, al que se le da esa calibración.
//!
//! Sacado de leer el controlador `iwm` de OpenBSD (licencia ISC); el código es propio. Como las otras, va por sondeo. Solo 2,4 GHz y
//! velocidades de 802.11g, que es lo que sabe la estación.

use super::*;
use ru_wifi::ordenes7::{self as o, codigo, Archivo, Envio, Haz, Memoria, Modelo, Programa, Ritmo};

const HUECOS: usize = 256;
const POR_BLOQUE: usize = 16;
const HUECO: usize = 4096;
const COLAS: usize = 31;
const RANURA_ORDEN: usize = 256;
const MBOX_SET: usize = 0x088;
const RX_RDPTR: usize = 0x1bcc;
const fn cbbc(q: usize) -> usize {
    match q {
        0..16 => 0x19d0 + q * 4,
        16..20 => 0x1bf0 + (q - 16) * 4,
        _ => 0x1b20 + (q - 20) * 4,
    }
}
const SCHED_GP: u32 = SCHED + 0x1a8;
const SCHED_EN: u32 = SCHED + 0x254;
const APMG_RTC_INT: u32 = 0x301c;
/// Abre a la carga la memoria de instrucciones que va a partir de 0x40000.
const LMPM_CHICK: u32 = 0xa0_1ff8;
/// El sitio de cada resultado de la calibración: la configuración, los canales, y nueve grupos de dos clases.
const SITIOS: usize = 20;
/// Sin avance en la cola de envío durante este rato, la tarjeta se ha quedado parada.
const PARADA: u64 = 10_000;
const TX_TRAMA: usize = o::LARGO_ENVIO;

/// Las órdenes del arranque que no son imprescindibles: si una hace fallar el programa, el intento siguiente se la salta.
const NO_IMPRESCINDIBLES: [(u16, &str); 7] = [
    (codigo::BLUETOOTH, "Bluetooth"), (codigo::FRENO, "freno por temperatura"), (codigo::LATENCIA, "latencia"), (codigo::TEMPERATURA, "temperatura límite"),
    (codigo::AHORRO, "ahorro de energía"), (codigo::PAIS, "país"), (codigo::FAROS, "filtro de faros"),
];

pub(super) struct Serie7 {
    r: Registros,
    p: &'static Pci,
    pub(super) m: &'static Modelo,
    pcie: i32,
    revision: u32,
    pub(super) mem: Memoria,
    /// Las antenas que tienen a la vez el programa y la tarjeta.
    tx: u8,
    rx_ant: u8,
    canales: [u8; 15],
    fw: &'static [u8],
    a: Archivo,
    rx_desc: Dma,
    rx_est: Dma,
    rx: [Dma; HUECOS / POR_BLOQUE],
    rx_cur: usize,
    kw: Dma,
    sched: Dma,
    carga: Dma,
    vacio: Dma,
    grande: Dma,
    ordenes: Cola,
    datos: Cola,
    /// Hasta dónde ha terminado la tarjeta con la cola de tramas, y desde cuándo.
    hecha: usize,
    avance: u64,
    viva: Option<bool>,
    iniciada: bool,
    calib: Dma,
    calib_n: [usize; SITIOS],
    /// La orden que espera respuesta (sitio y código) y, al llegar, si la ha aceptado.
    esperada: Option<(u8, u8)>,
    respondida: Option<bool>,
    resp: Caja<[u8; 4096]>,
    resp_n: usize,
    tmp: Caja<[u8; 4096]>,
    pub(super) llegan: Llegadas,
    buscando: bool,
    busqueda_desde: u64,
    acaba: u64,
    pub(super) fallo: bool,
    errptr: u32,
    dichas: [u16; 32],
    n_dichas: usize,
    paso: u16,
    saltar: u32,
    con_calma: bool,
    pub(super) interruptor: bool,
    fisica: (u8, i8, u32),
    /// La red en la que se está (o se entra), con sus piezas puestas en la tarjeta.
    red: Option<Red>,
    piezas: (bool, bool, bool),
    aid: u16,
    ritmo: Option<Ritmo>,
    ritmo_puesto: bool,
    turno: Option<u32>,
    en_turno: bool,
    pub(super) enviadas: u32,
    sin_acuse: u32,
    malas: u32,
}

fn u32_en(b: &[u8], i: usize) -> u32 { b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])) }

impl Serie7 {
    // ---------- registros ----------
    fn lee(&self, i: usize) -> u32 { self.r.lee(i) }
    fn pon(&self, i: usize, v: u32) {
        core::sync::atomic::fence(SeqCst);
        self.r.pon(i, v)
    }
    fn sube(&self, i: usize, b: u32) { self.pon(i, self.lee(i) | b) }
    fn baja(&self, i: usize, b: u32) { self.pon(i, self.lee(i) & !b) }
    fn espera(&self, i: usize, mascara: u32, valor: u32, us: u64) -> bool {
        for _ in 0..us.div_ceil(10) {
            if self.lee(i) & mascara == valor {
                return true;
            }
            udelay(10);
        }
        self.lee(i) & mascara == valor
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
    fn cierra(&self) -> Result<(), &'static str> {
        self.sube(GP_CNTRL, MAC_ACCESS_REQ);
        if self.espera(GP_CNTRL, MAC_ACCESS_ENA | DUERME, MAC_ACCESS_ENA, 15_000) { Ok(()) } else { Err("la tarjeta no deja tocar su interior") }
    }
    fn abre(&self) { self.baja(GP_CNTRL, MAC_ACCESS_REQ) }

    // ---------- encender y apagar ----------
    fn lista(&self) -> bool {
        self.sube(HW_IF_CONFIG, NIC_READY);
        let si = self.espera(HW_IF_CONFIG, NIC_READY, NIC_READY, 50);
        if si {
            self.sube(MBOX_SET, 1 << 5); // el sistema está en marcha: que la gestión remota no la toque
        }
        si
    }
    fn prepara(&self) -> Result<(), &'static str> {
        if self.lista() {
            return Ok(());
        }
        registro!("wifi: la tarjeta no estaba lista (HW_IF_CONFIG {:08x}); se pide", self.lee(HW_IF_CONFIG));
        self.sube(DBG_LINK_PWR_MGMT, 1 << 31);
        msleep(1);
        for _ in 0..10 {
            self.sube(HW_IF_CONFIG, PREPARE);
            for _ in 0..30 {
                if self.lista() {
                    return Ok(());
                }
                msleep(5);
            }
            msleep(25);
        }
        Err("la tarjeta no está lista")
    }
    fn con_l1(&self) -> bool { self.pcie != 0 && self.p.lee(self.pcie + 0x10) & 2 != 0 }
    fn con_ltr(&self) -> bool { self.pcie != 0 && self.p.lee(self.pcie + 0x28) & 1 << 10 != 0 }
    fn reinicia(&self) {
        self.pon(RESET, 1 << 7);
        msleep(6);
    }
    fn enciende(&self) -> Result<(), &'static str> {
        self.sube(GIO_CHICKEN, 1 << 29 | 1 << 23);
        self.sube(DBG_HPET_MEM, 0xffff_0000);
        self.sube(HW_IF_CONFIG, 1 << 19);
        if self.con_l1() { self.sube(GIO, 1 << 1) } else { self.baja(GIO, 1 << 1) }
        self.sube(GP_CNTRL, INIT_DONE);
        if !self.espera(GP_CNTRL, MAC_ACCESS_ENA, MAC_ACCESS_ENA, 25_000) {
            return Err("el reloj de la tarjeta no se estabiliza");
        }
        self.cierra()?;
        self.pon_prph(APMG_CLK_EN, DMA_CLK);
        udelay(20);
        self.sube_prph(APMG_PCI_STT, 1 << 11);
        self.pon_prph(APMG_RTC_INT, 1 << 28);
        self.abre();
        Ok(())
    }
    pub(super) fn para(&mut self) {
        self.pon(INT_MASK, 0);
        self.pon(INT, 0xffff_ffff);
        self.pon(FH_INT, 0xffff_ffff);
        if self.cierra().is_ok() {
            self.pon_prph(SCHED_TXFACT, 0);
            for c in 0..8 {
                self.pon(tx_config(c), 0);
                self.espera(TX_STATUS, 1 << (c + 16), 1 << (c + 16), 4000);
            }
            self.pon(RX_CONFIG, 0);
            self.espera(RX_STATUS, 1 << 24, 1 << 24, 10_000);
            self.pon_prph(APMG_CLK_DIS, DMA_CLK);
        }
        udelay(5);
        self.abre();
        self.sube(DBG_LINK_PWR_MGMT, 1 << 31);
        self.sube(HW_IF_CONFIG, PREPARE | 1 << 28);
        msleep(1);
        self.baja(DBG_LINK_PWR_MGMT, 1 << 31);
        msleep(5);
        self.sube(RESET, 1 << 9);
        if !self.espera(RESET, 1 << 8, 1 << 8, 1000) {
            registro!("wifi: la tarjeta tarda en soltar la memoria");
        }
        self.baja(GP_CNTRL, INIT_DONE);
        self.reinicia();
        self.pon(INT_MASK, 0);
        self.pon(INT, 0xffff_ffff);
        if let Err(e) = self.prepara() {
            registro!("wifi: {e}, después de pararla");
        }
        self.de_cero();
    }
    /// Las colas vacías y nada puesto en la tarjeta.
    fn de_cero(&mut self) {
        (self.rx_cur, self.hecha, self.respondida, self.esperada) = (0, 0, None, None);
        self.rx_est.borra(0, 16);
        for c in [&mut self.ordenes, &mut self.datos] {
            c.anillo.borra(0, 256 * 128);
            c.cur = 0;
        }
        self.sched.borra(0, COLAS * 320 * 2);
        (self.buscando, self.acaba) = (false, 0);
        (self.red, self.piezas, self.aid, self.ritmo, self.ritmo_puesto) = (None, (false, false, false), 0, None, false);
        (self.turno, self.en_turno) = (None, false);
    }

    // ---------- poner en marcha el programa ----------
    fn arranca(&mut self, inicio: bool) -> Result<(), &'static str> {
        (self.fallo, self.paso, self.n_dichas, self.con_calma, self.errptr) = (false, 0, 0, true, 0);
        self.de_cero();
        self.prepara()?;
        self.reinicia();
        self.enciende()?;
        self.mira_interruptor();
        self.pon(INT, 0xffff_ffff);
        self.pon(FH_INT, 0xffff_ffff);
        self.cierra()?;
        self.baja_prph(APMG_PS, 3 << 24);
        // de qué chip y de qué radio se trata
        let (r, rev) = (self.a.radio, self.revision);
        let v = (rev & 3) | (rev >> 2 & 3) << 2 | (r & 3) << 10 | (r >> 4 & 3) << 12 | (r >> 2 & 3) << 14;
        self.pon(HW_IF_CONFIG, (self.lee(HW_IF_CONFIG) & !0xff0f) | v);
        self.sube_prph(APMG_PS, 1 << 22);
        // recepción
        self.pon(RX_CONFIG, 0);
        self.espera(RX_STATUS, 1 << 24, 1 << 24, 10_000);
        self.pon(RX_CONFIG + 8, 0);
        self.pon(RX_CONFIG + 0x10, 0);
        self.pon(RX_RDPTR, 0);
        self.pon(RX_WPTR, 0);
        self.pon(RX_BASE, self.rx_desc.fisica() >> 8);
        self.pon(STATUS_WPTR, self.rx_est.fisica() >> 4);
        self.pon(RX_CONFIG, 1 << 31 | 1 << 2 | 1 << 12 | 0x11 << 4 | 8 << 20);
        self.pon(INT_COALESCING, 0x40);
        self.pon(RX_WPTR, 8);
        // envío
        self.pon_prph(SCHED_TXFACT, 0);
        self.pon(KW_ADDR, self.kw.fisica() >> 4);
        for q in 0..COLAS {
            let f = match q {
                o::COLA_ORDENES => self.ordenes.anillo.fisica(),
                o::COLA_TRAMAS => self.datos.anillo.fisica(),
                _ => self.vacio.fisica(),
            };
            self.pon(cbbc(q), f >> 8);
        }
        self.sube_prph(SCHED_GP, 1 << 18 | 1);
        self.abre();
        self.sube(SHADOW_REG_CTRL, 0x800f_ffff);
        self.pon(UCODE_GP1_CLR, 1 << 1);
        self.pon(UCODE_GP1_CLR, 1 << 2);
        self.pon(INT, 0xffff_ffff);
        self.pon(INT_MASK, INT_MASCARA);
        self.pon(UCODE_GP1_CLR, 1 << 1);
        self.pon(UCODE_GP1_CLR, 1 << 1);
        let t = ahora();
        let p = if inicio { self.a.inicio } else { self.a.normal };
        for z in p.trozos() {
            self.carga_trozo(z.destino, (z.desde, z.largo))?;
        }
        self.comprueba_carga(&p);
        self.viva = None;
        self.pon(RESET, 0);
        if !self.hasta(2000, |t| t.viva.is_some()) {
            registro!("wifi: sin aviso de vida (INT {:08x}, GP_CNTRL {:08x}, RESET {:08x}, FH_INT {:08x})", self.lee(INT), self.lee(GP_CNTRL), self.lee(RESET), self.lee(FH_INT));
            registro!(
                "wifi: HW_IF_CONFIG {:08x}, UCODE_GP1 {:08x}, RX_STATUS {:08x}, TX_STATUS {:08x}, recibidos {}",
                self.lee(HW_IF_CONFIG), self.lee(UCODE_GP1), self.lee(RX_STATUS), self.lee(TX_STATUS), self.rx_est.lee32(0) & 0xfff
            );
            return Err(if self.fallo { "el programa de la tarjeta ha fallado al arrancar" } else { "el programa de la tarjeta no arranca" });
        }
        if self.viva == Some(false) {
            return Err("el programa de la tarjeta dice que no ha arrancado bien");
        }
        registro!("wifi: programa {} en marcha ({} ms)", if inicio { "de calibración" } else { "normal" }, ahora() - t);
        self.despierta()
    }
    /// Espera a que se cumpla algo, atendiendo a la tarjeta. `false`: no se ha cumplido, o ha fallado.
    fn hasta(&mut self, ms: u64, f: impl Fn(&Serie7) -> bool) -> bool {
        let limite = ahora() + ms;
        loop {
            self.sondea();
            if f(self) {
                return true;
            }
            if self.fallo || ahora() > limite {
                return false;
            }
            msleep(1);
        }
    }
    /// Copia un trozo del programa dentro de la tarjeta por el canal 9.
    fn carga_trozo(&mut self, destino: u32, (ini, n): (usize, usize)) -> Result<(), &'static str> {
        let mut hecho = 0;
        while hecho < n {
            let k = (n - hecho).min(self.carga.n());
            let a = destino + hecho as u32;
            let lejos = (0x4_0000..0x5_8000).contains(&a);
            // borrar antes el aviso del trozo anterior: si queda puesto, este se daría por cargado antes de tiempo
            self.pon(FH_INT, FH_INT_TX);
            self.pon(INT, INT_FH_TX);
            self.carga.mete(0, &self.fw[ini + hecho..ini + hecho + k]);
            self.cierra()?;
            if lejos {
                self.sube_prph(LMPM_CHICK, 1);
            }
            self.pon(tx_config(9), 0);
            self.pon(sram_addr(9), a);
            self.pon(tfbd0(9), self.carga.fisica());
            self.pon(tfbd1(9), k as u32);
            self.pon(txbuf_status(9), 1 << 20 | 1 << 12 | 3);
            self.pon(tx_config(9), 1 << 31 | 1 << 20);
            self.abre();
            let limite = ahora() + 5000;
            while self.lee(INT) & INT_FH_TX == 0 {
                if ahora() > limite {
                    registro!("wifi: la carga en {a:x} no termina (INT {:08x}, FH_INT {:08x}, TX_STATUS {:08x})", self.lee(INT), self.lee(FH_INT), self.lee(TX_STATUS));
                    return Err("no se puede cargar el programa en la tarjeta");
                }
                udelay(20);
            }
            // por si el canal siguiera leyendo la memoria de intercambio (los controladores de otros sistemas no esperan a esto)
            self.espera(TX_STATUS, 1 << (9 + 16), 1 << (9 + 16), 2000);
            self.pon(FH_INT, FH_INT_TX);
            self.pon(INT, INT_FH_TX);
            if lejos {
                self.cierra()?;
                self.baja_prph(LMPM_CHICK, 1);
                self.abre();
            }
            hecho += k;
        }
        Ok(())
    }
    /// Mira si lo cargado es lo del archivo (16 palabras de cada trozo que se deja leer). Solo para el registro.
    fn comprueba_carga(&self, p: &Programa) {
        if self.cierra().is_err() {
            return;
        }
        let mut l = ru_comun::Cadena::<120>::nueva();
        for z in p.trozos().iter().filter(|z| z.destino < 0x4_0000 || z.destino >= 0x80_0000) {
            let bien = (0..16).filter(|k| {
                let off = (z.largo / 16 * k) & !3;
                self.mem(z.destino + off as u32) == u32_en(self.fw, z.desde + off)
            });
            let _ = core::fmt::Write::write_fmt(&mut l, format_args!(" {:x}: {}/16", z.destino, bien.count()));
        }
        self.abre();
        registro!("wifi: programa cargado (palabras iguales:{})", l.texto());
    }
    /// El planificador de las colas, con la de órdenes en marcha.
    fn despierta(&mut self) -> Result<(), &'static str> {
        self.cierra()?;
        let base = self.prph(SCHED_SRAM_ADDR);
        for i in 0..(0x808 - 0x600) / 4 {
            self.pon_mem(base + 0x600 + i * 4, 0);
        }
        self.pon_prph(SCHED_DRAM_ADDR, self.sched.fisica() >> 10);
        self.pon_prph(SCHED_CHAINEXT_EN, 0);
        let q = o::COLA_ORDENES as u32;
        self.pon(HBUS_TARG_WRPTR, q << 8);
        self.pon_prph(sched_estado(q), 1 << 19);
        self.baja_prph(SCHED_AGGR_SEL, 1 << q);
        self.pon_prph(sched_rdptr(q), 0);
        self.pon_mem(base + 0x600 + q * 8, 0);
        self.pon_mem(base + 0x600 + q * 8 + 4, 64 << 16 | 64);
        self.pon_prph(sched_estado(q), 1 << 3 | o::SALIDA_ORDENES as u32 | 1 << 4 | 0x017f_0000);
        self.sube_prph(SCHED_EN, 1 << q);
        self.pon_prph(SCHED_TXFACT, 0xff);
        for c in 0..8 {
            self.pon(tx_config(c), 1 << 31 | 1 << 3);
        }
        self.sube(TX_CHICKEN, 1 << 1);
        self.baja_prph(APMG_PCI_STT, 1 << 11);
        self.abre();
        Ok(())
    }
    /// El programa de calibrar: lee la memoria de la tarjeta y deja la calibración en `calib`.
    fn calibra(&mut self) -> Result<(), &'static str> {
        self.arranca(true)?;
        self.opcional(codigo::BLUETOOTH, &o::bluetooth())?;
        let (mut hw, mut sw) = ([0u8; 128], [0u8; 128]);
        for (s, b) in [(0, &mut hw), (1, &mut sw)] {
            self.orden(codigo::MEMORIA, &o::memoria(s, 0, 2048))?;
            let d = o::memoria_leida(&self.resp[..self.resp_n], 0).ok_or("no se puede leer la memoria de la tarjeta")?;
            let n = d.len().min(b.len());
            b[..n].copy_from_slice(&d[..n]);
        }
        self.mem = o::lee_memoria(&hw, &sw).ok_or("la memoria de la tarjeta no se entiende")?;
        let (tx, rx) = self.a.antenas();
        let las = |suyas: u8, del_programa: u8| if suyas == 0 { del_programa } else { suyas & del_programa };
        (self.tx, self.rx_ant) = (las(self.mem.tx, tx), las(self.mem.rx, rx));
        self.canales = self.mem.canales;
        registro!(
            "wifi: memoria leída: antenas {:x}/{:x}, versión {:02x}{:02x}, fabricante {:02x}:{:02x}:{:02x}",
            self.tx, self.rx_ant, sw[1], sw[0], self.mem.mac[0], self.mem.mac[1], self.mem.mac[2]
        );
        if self.tx == 0 || self.rx_ant == 0 {
            return Err("la tarjeta no dice qué antenas tiene");
        }
        self.orden(codigo::ALMACEN, &o::almacen(false))?;
        self.orden(codigo::ANTENAS, &o::antenas(self.tx))?;
        self.calib_n = [0; SITIOS];
        self.iniciada = false;
        self.orden(codigo::RADIO, &o::radio(self.a.radio, self.a.inicio.calibra))?;
        if !self.hasta(3000, |t| t.iniciada && t.calib_n.iter().any(|&n| n > 0)) {
            return Err(if self.fallo { "el programa de calibrar ha fallado" } else { "la tarjeta no termina de calibrar la radio" });
        }
        registro!("wifi: radio calibrada ({} resultados, {} bytes)", self.calib_n.iter().filter(|&&n| n > 0).count(), self.calib_n.iter().sum::<usize>());
        Ok(())
    }
    /// El programa normal, con todo lo que se le dice una vez.
    fn ajusta(&mut self) -> Result<(), &'static str> {
        self.arranca(false)?;
        self.orden(codigo::ANTENAS, &o::antenas(self.tx))?;
        for i in 0..SITIOS {
            self.manda_resultado(i)?;
        }
        self.orden(codigo::RADIO, &o::radio(self.a.radio, self.a.normal.calibra))?;
        self.opcional(codigo::BLUETOOTH, &o::bluetooth())?;
        self.orden(codigo::COLAS, &o::colas())?;
        // el nodo con el que el programa busca redes
        self.cola(o::COLA_BUSCAR, o::NODO_BUSCAR, o::SALIDA_BUSCAR, 8)?;
        self.orden(codigo::NODO, &o::nodo_buscar())?;
        if !o::nodo_bien(&self.resp[..self.resp_n]) {
            return Err("la tarjeta no acepta el nodo de buscar");
        }
        for id in 0..3 {
            self.orden(codigo::CANAL, &o::canal(Haz::Pon, id, 1, self.tx, self.rx_ant))?;
        }
        self.opcional(codigo::FRENO, &o::sin_freno())?;
        if self.con_ltr() {
            self.opcional(codigo::LATENCIA, &o::latencia())?;
        }
        if self.a.puede(o::PUEDE_TEMPERATURA) {
            self.opcional(codigo::TEMPERATURA, &o::temperatura())?;
        }
        self.opcional(codigo::AHORRO, &o::ahorro())?;
        if self.a.puede(o::PUEDE_PAIS) && self.opcional(codigo::PAIS, &o::pais(*b"ZZ"))? {
            match o::pais_dicho(&self.resp[..self.resp_n]).filter(|_| self.a.puede(o::PUEDE_PAIS_3)) {
                Some((p, c)) => {
                    registro!("wifi: reglas de canales de la tarjeta: país {}{}", p[0] as char, p[1] as char);
                    if c.iter().any(|f| f & 1 != 0) {
                        self.canales = c;
                    }
                }
                None => registro!("wifi: la tarjeta no dice las reglas de los canales ({} bytes)", self.resp_n),
            }
        }
        self.cola(o::COLA_TRAMAS, o::NODO_AP, o::SALIDA_NORMAL, 0)?;
        self.opcional(codigo::FAROS, &o::faros())?;
        self.pon(LED, 0x20);
        self.con_calma = false;
        Ok(())
    }
    fn cola(&mut self, q: usize, nodo: u8, salida: u8, clase: u8) -> Result<(), &'static str> {
        self.pon(HBUS_TARG_WRPTR, (q << 8) as u32);
        self.orden(codigo::COLA, &o::cola(q, nodo, salida, clase))
    }

    // ---------- órdenes ----------
    fn pon_sched(&self, q: usize, i: usize, v: u16) {
        self.sched.mete((q * 320 + i) * 2, &v.to_le_bytes());
        if i < 64 {
            self.sched.mete((q * 320 + i + 256) * 2, &v.to_le_bytes());
        }
    }
    /// La cabecera de una orden: corta o, si es de un grupo, larga. Da cuánto mide.
    fn cabecera(&self, cod: u16, n: usize) -> ([u8; 8], usize) {
        let l = (n as u16).to_le_bytes();
        ([cod as u8, (cod >> 8) as u8, self.ordenes.cur as u8, o::COLA_ORDENES as u8, l[0], l[1], 0, 0], if cod >> 8 == 0 { 4 } else { 8 })
    }
    /// Manda una orden y espera su respuesta, que queda en `resp`.
    fn orden(&mut self, cod: u16, d: &[u8]) -> Result<(), &'static str> {
        let (cab, h) = self.cabecera(cod, d.len());
        if d.len() + h > self.grande.n() - 4 {
            return Err("orden demasiado grande");
        }
        let (m, i) = if d.len() + h > RANURA_ORDEN { (&self.grande, 0) } else { (&self.ordenes.ranuras, self.ordenes.cur * RANURA_ORDEN) };
        m.mete(i, &cab[..h]);
        m.mete(i + h, d);
        let f = m.fisica() + i as u32;
        self.lanza(cod, f, h + d.len())
    }
    /// Una orden que no es imprescindible. `false`: no se ha dado, o la tarjeta no la quiere.
    fn opcional(&mut self, cod: u16, d: &[u8]) -> Result<bool, &'static str> {
        if NO_IMPRESCINDIBLES.iter().position(|x| x.0 == cod).is_some_and(|k| self.saltar & 1 << k != 0) {
            return Ok(false);
        }
        self.paso = cod;
        let r = self.orden(cod, d);
        if self.fallo {
            return r.map(|()| false);
        }
        self.paso = 0;
        if let Err(e) = r {
            registro!("wifi: orden {cod:#x}, que no es imprescindible: {e}");
        }
        Ok(r.is_ok())
    }
    /// Da al programa normal un resultado de la calibración, tal como lo dejó el de calibrar.
    fn manda_resultado(&mut self, i: usize) -> Result<(), &'static str> {
        let n = self.calib_n[i];
        if n == 0 {
            return Ok(());
        }
        let (cab, h) = self.cabecera(codigo::CALIBRA, n);
        self.grande.mete(0, &cab[..h]);
        let mut trozo = [0u8; 256];
        for hecho in (0..n).step_by(trozo.len()) {
            let k = (n - hecho).min(trozo.len());
            self.calib.saca(i * CALIB + hecho, &mut trozo[..k]);
            self.grande.mete(h + hecho, &trozo[..k]);
        }
        let f = self.grande.fisica();
        self.lanza(codigo::CALIBRA, f, h + n)
    }
    fn lanza(&mut self, cod: u16, f: u32, largo: usize) -> Result<(), &'static str> {
        let slot = self.ordenes.cur;
        Tarjeta::descriptor(&self.ordenes, &[(f, largo)]);
        // que no se duerma mientras tiene una orden pendiente
        self.cierra()?;
        self.pon_sched(o::COLA_ORDENES, slot, 2);
        self.ordenes.cur = (slot + 1) % 256;
        (self.respondida, self.esperada, self.resp_n) = (None, Some((slot as u8, cod as u8)), 0);
        self.dichas[self.n_dichas % self.dichas.len()] = cod;
        self.n_dichas += 1;
        self.pon(HBUS_TARG_WRPTR, (o::COLA_ORDENES << 8 | self.ordenes.cur) as u32);
        let limite = ahora() + 2000;
        let mut r = Err("la tarjeta no contesta");
        for k in 0.. {
            self.sondea();
            if self.fallo {
                r = Err("el programa de la tarjeta ha fallado");
                break;
            }
            if let Some(bien) = self.respondida {
                r = if bien { Ok(()) } else { Err("la tarjeta no acepta una orden") };
                break;
            }
            if ahora() > limite {
                registro!("wifi: la orden {cod:#x} no tiene respuesta");
                self.fallo = true;
                self.cuenta_el_fallo();
                break;
            }
            if k < 100 { udelay(20) } else { msleep(1) }
        }
        // al arrancar, un momento más por si esta orden hace fallar la tarjeta: así se sabe cuál ha sido
        if self.con_calma && r.is_ok() {
            for _ in 0..10 {
                udelay(200);
                self.sondea();
            }
            if self.fallo {
                r = Err("el programa de la tarjeta ha fallado");
            }
        }
        self.abre();
        r
    }
    /// La respuesta de las órdenes que contestan con un estado: 0, bien.
    fn acepta(&self, que: &'static str) -> Result<(), &'static str> {
        if self.resp_n >= 4 && u32_en(&self.resp[..], 0) == 0 {
            return Ok(());
        }
        registro!("wifi: estado {:x} ({} bytes)", u32_en(&self.resp[..], 0), self.resp_n);
        Err(que)
    }
    fn cuenta_el_fallo(&mut self) {
        let p = self.errptr;
        if !(0x80_0000..0x85_0000).contains(&p) {
            registro!("wifi: no se sabe dónde apunta sus fallos la tarjeta ({p:08x})");
        } else if self.cierra().is_ok() {
            let mut w = [0u32; 30];
            for (k, x) in w.iter_mut().enumerate() {
                *x = self.mem(p + k as u32 * 4);
            }
            self.abre();
            if w[0] == 0 {
                registro!("wifi: la tarjeta no ha apuntado el fallo");
            } else {
                registro!(
                    "wifi: la tarjeta apunta {:#x}: datos {:08x} {:08x} {:08x}, enlaces {:08x} {:08x} {:08x}, hora {}, última orden {:08x} {:08x}",
                    w[1], w[7], w[8], w[9], w[4], w[5], w[6], w[14], w[23], w[29]
                );
            }
        } else {
            registro!("wifi: no se puede leer qué ha apuntado la tarjeta");
        }
        let mut l = ru_comun::Cadena::<300>::nueva();
        let desde = self.n_dichas.saturating_sub(self.dichas.len());
        for k in desde..self.n_dichas {
            let _ = core::fmt::Write::write_fmt(&mut l, format_args!(" {:x}", self.dichas[k % self.dichas.len()]));
        }
        registro!("wifi: órdenes desde el arranque del programa ({desde} antes):{}", l.texto());
    }

    // ---------- tramas ----------
    fn en_vuelo(&self) -> usize { (self.datos.cur + 256 - self.hecha) % 256 }
    pub(super) fn cabe(&self) -> bool { self.en_vuelo() < TRAMAS - 8 }
    /// Manda una trama 802.11 al punto de acceso. Las de entrar en la red y las claves (`velocidad` 2), a la más lenta que entienda.
    pub(super) fn manda_trama(&mut self, t: &[u8], velocidad: u8) -> bool {
        let Some(red) = self.red.filter(|_| self.piezas.2) else { return false };
        if t.len() < 24 || t.len() > RANURA_TRAMA - 8 - TX_TRAMA || self.en_vuelo() >= TRAMAS - 2 {
            return false;
        }
        let gestion = t[0] >> 2 & 3 == 0;
        // mientras se entra, el aire se pide por turnos: si el último ya ha pasado, otro
        if self.aid == 0 && self.turno.is_none() {
            self.pide_turno(&red);
        }
        let h = if t[0] >> 2 & 3 == 2 { cabecera_datos(t) } else { 24 };
        let relleno = (4 - h % 4) % 4;
        let slot = self.datos.cur;
        let base = (slot % TRAMAS) * RANURA_TRAMA;
        let r = &self.datos.ranuras;
        let f = r.fisica() + base as u32;
        let e = Envio {
            largo: t.len() as u16, gestion, asociar: gestion && matches!(t[0] >> 4, 0 | 2), relleno: relleno > 0, donde: f + 12,
            antiguos: self.ritmo.is_some_and(|i| i.antiguos), fija: if gestion || velocidad <= 2 { o::la_lenta(&red) } else { 0 },
        };
        r.mete(base, &[codigo::ENVIA as u8, 0, slot as u8, o::COLA_TRAMAS as u8]);
        r.mete(base + 4, &e.bytes());
        r.mete(base + 4 + TX_TRAMA, &t[..h]);
        r.borra(base + 4 + TX_TRAMA + h, relleno);
        let primero = 4 + TX_TRAMA + h + relleno;
        r.mete(base + primero, &t[h..]);
        // los 16 primeros bytes, aparte: la tarjeta los lee de una forma especial
        let trozos = [(f, 16), (f + 16, primero - 16), (f + primero as u32, t.len() - h)];
        Tarjeta::descriptor(&self.datos, &trozos[..if t.len() > h { 3 } else { 2 }]);
        self.pon_sched(o::COLA_TRAMAS, slot, (o::NODO_AP as u16) << 12 | (t.len() as u16 + 8).div_ceil(4));
        if self.en_vuelo() == 0 {
            self.avance = ahora();
        }
        self.datos.cur = (slot + 1) % 256;
        self.enviadas += 1;
        self.pon(HBUS_TARG_WRPTR, (o::COLA_TRAMAS << 8 | self.datos.cur) as u32);
        true
    }

    // ---------- lo que deja la tarjeta ----------
    pub(super) fn sondea(&mut self) {
        let i = self.lee(INT);
        if i == 0xffff_ffff || i & 0xffff_fff0 == 0xa5a5_a5a0 {
            if !self.fallo {
                registro!("wifi: la tarjeta ha desaparecido del bus ({i:08x})");
            }
            self.fallo = true;
            return;
        }
        let malos = i & (INT_ERROR_SW | INT_ERROR_HW | INT_INTERRUPTOR);
        if malos != 0 {
            self.pon(INT, malos);
            if malos & INT_INTERRUPTOR != 0 {
                self.mira_interruptor();
            }
        }
        if i & INT_RX != 0 {
            self.pon(INT, i & INT_RX);
            self.pon(FH_INT, 1 << 16 | 1 << 17 | 1 << 30);
        }
        let hw = (self.rx_est.lee32(0) & 0xfff) as usize % HUECOS;
        let habia = self.rx_cur != hw;
        while self.rx_cur != hw {
            let (b, i0) = (self.rx_cur / POR_BLOQUE, self.rx_cur % POR_BLOQUE * HUECO);
            let mut p = 0;
            // varios avisos por búfer, cada uno en un múltiplo de 64; detrás del último hay una marca
            while p + 8 <= HUECO {
                let (f, cab) = (self.rx[b].lee32(i0 + p), self.rx[b].lee32(i0 + p + 4).to_le_bytes());
                let largo = (f & 0x3fff) as usize;
                if f == 0x5555_0000 || largo < 4 || p + 4 + largo > HUECO || (cab[0] | cab[2] | cab[3] & 0x7f) == 0 {
                    break;
                }
                let n = largo - 4;
                self.rx[b].saca(i0 + p + 8, &mut self.tmp[..n]);
                self.atiende(cab, n);
                p += (largo + 4).div_ceil(64) * 64;
            }
            self.rx[b].pon32(i0, 0x5555_0000);
            self.rx_cur = (self.rx_cur + 1) % HUECOS;
        }
        if habia {
            self.pon(RX_WPTR, (if hw == 0 { HUECOS - 1 } else { hw - 1 } & !7) as u32);
        }
        if malos & (INT_ERROR_SW | INT_ERROR_HW) != 0 && !self.fallo {
            registro!("wifi: error {} de la tarjeta (INT {:08x})", if malos & INT_ERROR_SW != 0 { "del programa" } else { "del aparato" }, i);
            self.fallo = true;
            self.cuenta_el_fallo();
        }
        if self.en_vuelo() > 0 && !self.fallo && ahora() > self.avance + PARADA {
            registro!("wifi: {} tramas que no salen; se da por parada", self.en_vuelo());
            self.fallo = true;
        }
    }
    fn mira_interruptor(&mut self) {
        let encendido = self.lee(GP_CNTRL) & INTERRUPTOR != 0;
        if encendido != self.interruptor {
            registro!("wifi: el interruptor de la radio está {}", if encendido { "encendido" } else { "apagado" });
        }
        self.interruptor = encendido;
    }
    /// Un aviso o una respuesta: la cabecera (código, grupo, sitio y cola) y `n` bytes en `tmp`.
    fn atiende(&mut self, [cod, grupo, sitio, cola]: [u8; 4], n: usize) {
        let d = &self.tmp[..n];
        if cola as usize == o::COLA_ORDENES && self.esperada == Some((sitio, cod)) {
            self.esperada = None;
            self.resp[..n].copy_from_slice(d);
            self.resp_n = n;
            self.respondida = Some(grupo & 0x40 == 0);
            return;
        }
        let g = grupo & 0x3f;
        match if g < 2 { cod as u16 } else { (g as u16) << 8 | cod as u16 } {
            codigo::VIVA => {
                if let Some((bien, fallos, _)) = o::viva(d) {
                    (self.viva, self.errptr) = (Some(bien), fallos);
                }
            }
            codigo::INICIO_HECHO => self.iniciada = true,
            codigo::CALIBRACION if n >= 6 => {
                let (tipo, largo) = (d[0], u16::from_le_bytes([d[2], d[3]]) as usize + 4);
                let grupo = u16::from_le_bytes([d[4], d[5]]) as usize;
                let k = match tipo {
                    1 => 0,
                    2 => 1,
                    4 if grupo < 9 => 2 + grupo,
                    5 if grupo < 9 => 11 + grupo,
                    _ => return,
                };
                if largo <= n && largo <= CALIB - 8 {
                    self.calib.mete(k * CALIB, &d[..largo]);
                    self.calib_n[k] = largo;
                }
            }
            codigo::FISICA => {
                if let Some(f) = o::fisica(d) {
                    self.fisica = f;
                }
            }
            codigo::TRAMA => {
                let Some((t, true)) = o::trama(d).filter(|(t, _)| t.len() <= LLEGADA) else {
                    self.malas += 1;
                    return;
                };
                // los faros de la red propia dicen su ritmo
                if t.len() > 36 && t[0] == 0x80 && self.red.is_some_and(|r| t[16..22] == r.bssid) {
                    self.ritmo = o::ritmo(t, self.fisica.2);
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
            codigo::ENVIA if cola as usize == o::COLA_TRAMAS => {
                let Some((bien, hasta)) = o::enviada(d) else { return };
                self.sin_acuse += !bien as u32;
                // solo hacia delante y sin pasar de lo mandado
                if (hasta as usize + 256 - self.hecha) % 256 <= self.en_vuelo() {
                    while self.hecha != hasta as usize {
                        self.pon_sched(o::COLA_TRAMAS, self.hecha, (o::NODO_AP as u16) << 12 | 1);
                        self.hecha = (self.hecha + 1) % 256;
                    }
                    self.avance = ahora();
                }
            }
            codigo::AVISO_TURNO => {
                if let Some((cual, empieza, acaba)) = o::aviso_turno(d)
                    && self.turno == Some(cual)
                {
                    self.en_turno |= empieza;
                    if acaba {
                        (self.turno, self.en_turno) = (None, false);
                    }
                }
            }
            codigo::BUSCADO => self.buscando = false,
            // acabada la única pasada: el aviso del final llega justo después, o no llega
            codigo::PASADA => self.acaba = ahora() + 300,
            codigo::ERROR => registro!("wifi: la tarjeta se queja: tipo {:#x}, orden {:#x}", u32_en(d, 0), d.get(4).copied().unwrap_or(0)),
            codigo::CALIENTE => registro!("wifi: la tarjeta está demasiado caliente y se apaga"),
            _ => {}
        }
    }

    // ---------- la radio ----------
    pub(super) fn buscando(&mut self) -> bool {
        if self.buscando && (self.acaba != 0 && ahora() > self.acaba || ahora() > self.busqueda_desde + 8000) {
            if self.acaba == 0 {
                registro!("wifi: la búsqueda no termina");
            }
            self.buscando = false;
        }
        self.buscando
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
    pub(super) fn busca(&mut self) -> Result<(), &'static str> {
        if self.buscando {
            return Ok(());
        }
        let (c, n) = self.canales_24();
        if n == 0 {
            return Err("la tarjeta no dice qué canales puede usar");
        }
        let mut pregunta = [0u8; 64];
        let np = tramas::pregunta(self.mem.mac, &mut pregunta);
        let mut b = [0u8; o::LARGO_BUSCA];
        o::busca(&mut b, &c[..n], self.tx, self.rx_ant, &pregunta[..np], self.aid != 0);
        (self.buscando, self.busqueda_desde, self.acaba) = (true, ahora(), 0);
        let r = self.orden(codigo::BUSCA, &b);
        self.buscando &= r.is_ok();
        r
    }
    fn deja_de_buscar(&mut self) -> Result<(), &'static str> {
        if self.buscando {
            self.orden(codigo::DEJA_DE_BUSCAR, &[])?;
            self.hasta(500, |t| !t.buscando);
            self.buscando = false;
        }
        Ok(())
    }
    /// Pide quedarse en el canal un rato, para entrar en la red. Sin esto la tarjeta no da aire a una red que aún no tiene reparto.
    fn pide_turno(&mut self, r: &Red) {
        self.en_turno = false;
        let bien = self.orden(codigo::TURNO, &o::turno(600, r.intervalo as u32 / 2)).is_ok();
        self.turno = if bien { o::turno_dado(&self.resp[..self.resp_n]) } else { None };
        if self.turno.is_none() {
            registro!("wifi: la tarjeta no da turno para entrar en la red");
        }
    }
    pub(super) fn sintoniza(&mut self, r: &Red) {
        if self.fallo {
            return;
        }
        if self.red.is_some() {
            self.suelta();
        }
        let e = (|| {
            self.deja_de_buscar()?;
            self.orden(codigo::CANAL, &o::canal(Haz::Cambia, 0, r.canal, self.tx, self.rx_ant))?;
            (self.red, self.aid, self.ritmo, self.ritmo_puesto) = (Some(*r), 0, None, false);
            self.orden(codigo::RED, &o::red(Haz::Pon, self.mem.mac, r, false, None))?;
            self.piezas.0 = true;
            self.orden(codigo::ENLACE, &o::enlace(Haz::Pon))?;
            self.acepta("la tarjeta no une la red a su canal")?;
            self.piezas.1 = true;
            self.orden(codigo::NODO, &o::nodo(r.bssid, false))?;
            if !o::nodo_bien(&self.resp[..self.resp_n]) {
                return Err("la tarjeta no acepta el punto de acceso");
            }
            self.piezas.2 = true;
            self.pon_velocidades(r)?;
            self.pide_turno(r);
            // que empiece el turno y se oiga un faro: dice cuándo despierta la red, y hace falta al entrar
            self.hasta(350, |t| t.en_turno && t.ritmo.is_some());
            Ok(())
        })();
        if let Err(e) = e {
            registro!("wifi: no se puede sintonizar el canal {}: {e}", r.canal);
        }
    }
    fn pon_velocidades(&mut self, r: &Red) -> Result<(), &'static str> {
        let mut l = [0u8; 12];
        let n = o::lista_de(r.senal, r.tasas, &mut l);
        self.orden(codigo::VELOCIDADES, &o::velocidades(&l[..n], self.ritmo.is_some_and(|i| i.antiguos)))
    }
    /// La red con lo que se sabe ya de ella: el número de asociación y el ritmo de sus faros.
    fn pon_red(&mut self, r: &Red) -> Result<(), &'static str> {
        let i = self.ritmo.unwrap_or_default();
        self.ritmo_puesto = i.cada != 0;
        self.orden(codigo::RED, &o::red(Haz::Cambia, self.mem.mac, r, i.antiguos, Some((self.aid, i))))
    }
    pub(super) fn asociada(&mut self, r: &Red, aid: u16) {
        let e = (|| {
            self.red = Some(*r);
            self.aid = aid;
            self.orden(codigo::NODO, &o::nodo(r.bssid, true))?;
            if !o::nodo_bien(&self.resp[..self.resp_n]) {
                return Err("la tarjeta no acepta el punto de acceso");
            }
            self.pon_red(r)?;
            self.orden(codigo::ALMACEN, &o::almacen(true))?;
            self.orden(codigo::PARA_TODOS, &o::para_todos(r.bssid))?;
            self.orden(codigo::AHORRO_RED, &o::ahorro_red(r, self.ritmo.map_or(1, |i| i.cada)))?;
            self.orden(codigo::REPARTO, &o::reparto(true))?;
            self.pon_velocidades(r)?;
            self.pon(LED, 0x60);
            Ok(())
        })();
        match e {
            Ok(()) => registro!("wifi: asociada (canal {}, señal {} dBm{})", r.canal, r.senal, if self.ritmo_puesto { "" } else { ", sin saber aún su ritmo" }),
            Err(e) => registro!("wifi: fallo al asociar: {e}"),
        }
    }
    /// Lo que queda por decirle a la tarjeta de una red en la que ya se está: el ritmo, si al entrar no se había oído ningún faro.
    pub(super) fn repasa(&mut self) {
        if self.aid != 0 && !self.ritmo_puesto && !self.fallo && self.ritmo.is_some_and(|i| i.cada != 0)
            && let Some(r) = self.red
            && let Err(e) = self.pon_red(&r)
        {
            registro!("wifi: no se puede poner el ritmo de la red: {e}");
        }
    }
    pub(super) fn suelta(&mut self) {
        if self.fallo {
            return; // se va a arrancar otra vez, y empieza sin nada puesto
        }
        let Some(r) = self.red else { return };
        // la despedida que se acaba de mandar, que salga
        self.hasta(100, |t| t.en_vuelo() == 0);
        let e = (|| {
            self.deja_de_buscar()?;
            if self.aid != 0 {
                self.orden(codigo::ALMACEN, &o::almacen(false))?;
                self.orden(codigo::REPARTO, &o::reparto(false))?;
                self.aid = 0;
                self.orden(codigo::RED, &o::red(Haz::Cambia, self.mem.mac, &r, false, None))?;
            }
            if let Some(t) = self.turno.take() {
                self.orden(codigo::TURNO, &o::quita_turno(t))?;
            }
            if self.piezas.2 {
                self.orden(codigo::NODO, &o::nodo_desagua(true))?;
                self.orden(codigo::VACIA, &o::vacia())?;
                if !self.hasta(1000, |t| t.en_vuelo() == 0) {
                    return Err("quedan tramas sin salir");
                }
                self.orden(codigo::NODO, &o::nodo_desagua(false))?;
                self.orden(codigo::QUITA_NODO, &o::quita_nodo())?;
                self.piezas.2 = false;
            }
            if self.piezas.1 {
                self.orden(codigo::ENLACE, &o::enlace(Haz::Quita))?;
                self.acepta("la tarjeta no suelta la red de su canal")?;
                self.piezas.1 = false;
            }
            if self.piezas.0 {
                self.orden(codigo::RED, &o::red(Haz::Quita, self.mem.mac, &r, false, None))?;
                self.piezas.0 = false;
            }
            self.orden(codigo::CANAL, &o::canal(Haz::Cambia, 0, 1, self.tx, self.rx_ant))
        })();
        self.pon(LED, 0x20);
        (self.red, self.ritmo, self.ritmo_puesto, self.en_turno) = (None, None, false, false);
        if self.enviadas > 0 {
            registro!("wifi: {} tramas mandadas, {} sin acuse; {} llegadas con errores", self.enviadas, self.sin_acuse, self.malas);
        }
        if let Err(e) = e {
            // a medias no se puede seguir: se arranca el programa de nuevo, que empieza sin nada puesto
            registro!("wifi: no se puede soltar la red ({e}); se arranca otra vez la tarjeta");
            if let Err(e) = self.rearranca() {
                registro!("wifi: no vuelve: {e}");
                self.fallo = true;
            }
        }
    }
    pub(super) fn rearranca(&mut self) -> Result<(), &'static str> {
        self.fallo = false;
        self.para();
        self.ajusta()
    }
}

/// Enciende la tarjeta, lee su memoria, calibra la radio y la deja lista.
#[inline(never)]
pub(super) fn empieza(p: &'static Pci, m: &'static Modelo) -> Result<Placa, &'static str> {
    let (bar, pcie) = prepara_pci(p)?;
    let fw = firmware(&super::Archivo { quien: "wifi", nombre: m.archivo, de: "Intel", version: m.version, huella: &m.huella });
    let a = o::archivo(fw)?;
    registro!("wifi: programa de Intel {} ({} bytes, radio {:08x})", m.version, fw.len(), a.radio);
    let mut t = monta_tarjeta(p, m, bar, pcie, fw, a)?;
    for k in 0..HUECOS {
        t.rx_desc.pon32(k * 4, (t.rx[k / POR_BLOQUE].fisica() + (k % POR_BLOQUE * HUECO) as u32) >> 8);
    }
    t.revision = t.lee(HW_REV);
    registro!("wifi: revisión {:08x}", t.revision);
    if t.revision & 0xfff0 != m.revision {
        registro!("wifi: se esperaba la revisión {:x}", m.revision);
    }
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
    const VECES: u32 = 5;
    for intento in 1..=VECES {
        let r = t.calibra().and_then(|()| {
            t.para();
            t.ajusta()
        });
        let Err(e) = r else { break };
        t.para();
        if intento == VECES {
            return Err(e);
        }
        match NO_IMPRESCINDIBLES.iter().enumerate().find(|(_, x)| x.0 == t.paso && t.fallo) {
            Some((k, x)) => {
                t.saltar |= 1 << k;
                registro!("wifi: {e}; intento {} de {VECES}, sin la orden de {}", intento + 1, x.1);
            }
            None => registro!("wifi: {e}; intento {} de {VECES}", intento + 1),
        }
        msleep(500);
    }
    let (c, n) = t.canales_24();
    let mut lista = ru_comun::Cadena::<80>::nueva();
    for k in &c[..n] {
        let _ = core::fmt::Write::write_fmt(&mut lista, format_args!("{}{} ", k.n, if k.preguntar { "" } else { "p" }));
    }
    registro!("wifi: canales {}", lista.texto());
    hay(Hay::Lista);
    registro!("wifi: lista");
    Ok(Placa::Serie7(t))
}
/// Aparte, para que lo que se construye aquí no se quede en la pila mientras se arranca.
#[inline(never)]
fn monta_tarjeta(p: &'static Pci, m: &'static Modelo, bar: u64, pcie: i32, fw: &'static [u8], a: Archivo) -> Result<Caja<Serie7>, &'static str> {
    let rx: [Option<Dma>; HUECOS / POR_BLOQUE] = core::array::from_fn(|_| Dma::si_hay(POR_BLOQUE * HUECO));
    if rx.iter().any(|d| d.is_none()) {
        return Err("no hay memoria para la tarjeta");
    }
    let cola = |q, n| Ok::<Cola, &'static str>(Cola { q, anillo: dma(256 * 128)?, ranuras: dma(n)?, cur: 0 });
    Ok(Caja::nueva(Serie7 {
        r: Registros::nuevos(bar, 0x2000), p, m, pcie, revision: 0, mem: Memoria::default(), tx: 0, rx_ant: 0, canales: [0; 15], fw, a, rx_desc: dma(HUECOS * 4)?,
        rx_est: dma(16)?, rx: rx.map(|d| d.unwrap_or_else(|| Dma::nueva(POR_BLOQUE * HUECO))), rx_cur: 0, kw: dma(4096)?, sched: dma(COLAS * 320 * 2)?,
        carga: Dma::si_hay(128 * 1024).or_else(|| Dma::si_hay(65536)).ok_or("no hay memoria para la tarjeta")?, vacio: dma(256 * 128)?, grande: dma(4096)?,
        ordenes: cola(o::COLA_ORDENES, 256 * RANURA_ORDEN)?, datos: cola(o::COLA_TRAMAS, TRAMAS * RANURA_TRAMA)?, hecha: 0, avance: 0, viva: None,
        iniciada: false, calib: dma(SITIOS * CALIB)?, calib_n: [0; SITIOS], respondida: None, esperada: None, resp: Caja::ceros(), resp_n: 0, tmp: Caja::ceros(),
        llegan: Llegadas { mem: dma(LLEGADAS * LLEGADA)?, n: [(0, 0, 0); LLEGADAS], ini: 0, cuantas: 0, perdidas: 0 }, buscando: false, busqueda_desde: 0,
        acaba: 0, fallo: false, errptr: 0, dichas: [0; 32], n_dichas: 0, paso: 0, saltar: 0, con_calma: false, interruptor: true, fisica: (0, -127, 0), red: None,
        piezas: (false, false, false), aid: 0, ritmo: None, ritmo_puesto: false, turno: None, en_turno: false, enviadas: 0, sin_acuse: 0, malas: 0,
    }))
}
