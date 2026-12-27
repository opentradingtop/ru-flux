//! La radio de la tarjeta Broadcom BCM4322 (la de los MacBook de 2008 a 2010): dos antenas y 2,4 GHz. Aquí se enciende, se deja con
//! los ajustes de fábrica y se cambia de canal. La potencia está en `potencia`, y los ajustes finos que hace ella misma escuchándose,
//! en `calibra` y `curva`.
//!
//! Todo pasa por [`Tarjeta`], que es lo que esta parte necesita de fuera: así se puede probar en el Mac con una tarjeta de mentira.
//! Los números de los registros son de Broadcom y no tienen nombre público: se dice al lado para qué sirve cada uno.
use crate::tablas::{self, Datos};

/// Lo que la radio pide a la tarjeta que la lleva.
pub trait Tarjeta {
    fn lee16(&mut self, dir: u16) -> u16;
    fn pon16(&mut self, dir: u16, v: u16);
    fn lee32(&mut self, dir: u16) -> u32;
    fn pon32(&mut self, dir: u16, v: u32);
    fn espera(&mut self, us: u32);
    /// Para el programa de la tarjeta o lo deja seguir. La radio solo se toca con él parado: la usan los dos.
    fn para(&mut self, si: bool);
    /// Deja fijo el reloj de la radio mientras se la limpia.
    fn reloj_fijo(&mut self, si: bool);
    /// El reloj con el que el programa de la tarjeta habla con la radio.
    fn reloj_programa(&mut self, si: bool);
    /// Mueve un poco los relojes de la tarjeta para que no se cuelen en el canal, y vuelve a arrancar el de la radio.
    fn esquiva(&mut self, si: bool);
    /// Deja un dato en la memoria que comparte con su programa.
    fn comparte(&mut self, dir: u16, v: u16);
}

/// Lo que dice de su radio la memoria de calibración de la tarjeta (la SPROM).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ficha {
    /// Particularidades de la placa, y las que se añadieron después.
    pub placa: u32,
    pub placa2: u32,
    /// La medida de potencia crece con la potencia (o al revés).
    pub medida_directa: bool,
    /// Dónde está el amplificador: 2 es dentro del propio chip; lo demás, fuera.
    pub amplificador: u8,
    pub rango_medida: u8,
    pub aislamiento: u8,
    /// Cómo están puestas las antenas (cuál de las tablas del conmutador usar).
    pub antenas: u8,
    pub temp_ajuste: u8,
    /// Lo que hay que quitar a la potencia en cada velocidad, en medios decibelios.
    pub resta_cck: u16,
    pub resta_ofdm: u32,
    pub resta_mcs: [u16; 8],
    pub resta_cdd: u8,
    pub resta_stbc: u8,
    pub resta_40: u8,
    pub lado: [Lado; 2],
}
/// Lo propio de cada antena: potencia máxima (en cuartos de decibelio) y la curva con la que se mide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lado {
    pub tope: u8,
    pub curva: [i16; 3],
}
impl Ficha {
    /// El amplificador va dentro del chip: hay que enderezar su curva.
    pub fn ampli_dentro(&self) -> bool {
        self.amplificador == 2
    }
}

// particularidades de la placa que tocan a la radio
const P2_CRISTAL_VIEJO: u32 = 0x80;
const P2_FRONTAL_SK: u32 = 0x100;
const P2_LAZO: u32 = 0x400;
const P2_LAZO2: u32 = 0x1_0000;
const P2_CRISTAL_COMPARTIDO: u32 = 0x8_0000;

// los mismos registros, uno por antena
pub(crate) const MANDO: [u16; 2] = [0x91, 0x92];
pub(crate) const FUERZA: [u16; 2] = [0xe7, 0xec];
pub(crate) const FUERZA2: [u16; 2] = [0xe5, 0xe6];
pub(crate) const VARIOS: [u16; 2] = [0xf9, 0xfb];
pub(crate) const OTROS: [u16; 2] = [0x7a, 0x7d];
pub(crate) const CONV: [u16; 2] = [0xa6, 0xa7];
pub(crate) const CONV_F: [u16; 2] = [0x8f, 0xa5];
pub(crate) const CURVA: [u16; 2] = [0x297, 0x29b];
pub(crate) const DAC: [u16; 2] = [0xaa, 0xab];
/// Los registros de la parte de radio: el sintetizador está en 0, y cada emisor y receptor, en su sitio.
pub(crate) const TX: [u16; 2] = [0x2000, 0x3000];
pub(crate) const RX: [u16; 2] = [0x6000, 0x7000];

// registros de la tarjeta por los que se llega a la radio
const R_CONTROL: u16 = 0x120;
const R_VERSION: u16 = 0x3e0;
const R_RADIO_DIR: u16 = 0x3f6;
const R_RADIO_ALTO: u16 = 0x3f8;
const R_RADIO_DATO: u16 = 0x3fa;
const R_DIR: u16 = 0x3fc;
const R_DATO: u16 = 0x3fe;
const R_CABECERA: u16 = 0x492;
/// Donde se dice al programa en qué canal se está.
const C_CANAL: u16 = 0xa0;

/// Maniobras que la radio sabe hacer sola.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Maniobra {
    AEnviar = 0x01,
    AEscuchar = 0x20,
}
/// Lo que se puede imponer a los interruptores de cada antena.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mando {
    Nada,
    Antena,
    Amplificador,
}

/// Cosas que no salieron bien; se apuntan y se sigue.
pub mod fallo {
    pub const MANIOBRA: u32 = 1;
    pub const INTERRUPTOR: u32 = 2;
    pub const TONO: u32 = 4;
    pub const CAL_ENVIO: u32 = 8;
    pub const CAL_RECEPCION: u32 = 16;
    pub const CURVA: u32 = 32;
}

/// Quién es la radio que contesta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quien {
    pub analogica: u8,
    pub tipo: u8,
    pub revision: u8,
    pub radio: u16,
    pub radio_rev: u8,
}
impl Quien {
    /// La única que se sabe llevar: tipo N, revisión 4, con la radio 2056 en su revisión 3.
    pub fn se_sabe(&self) -> bool {
        self.tipo == 4 && self.revision == 4 && self.radio == 0x2056 && self.radio_rev == 3
    }
}

/// Lo que hay que recordar de la radio entre una cosa y otra.
pub struct Radio {
    pub ficha: Ficha,
    pub(crate) canal: u8,
    primera: bool,
    seguidas: u32,
    sorda: u32,
    pub(crate) protege: bool,
    clases: u16,
    recorte: [u16; 2],
    mandos: [u16; 2],
    pub(crate) potencia: crate::potencia::Potencia,
    pub(crate) ajuste: crate::calibra::Ajuste,
    pub(crate) curva: crate::curva::Curva,
    /// Lo que no salió bien desde que se encendió ([`fallo`]).
    pub fallos: u32,
}
impl Radio {
    pub fn nueva(ficha: Ficha) -> Radio {
        Radio {
            potencia: crate::potencia::Potencia::nueva(&ficha),
            ajuste: crate::calibra::Ajuste::NUEVO,
            curva: crate::curva::Curva::NUEVA,
            ficha,
            canal: 1,
            primera: true,
            seguidas: 0,
            sorda: 0,
            protege: true,
            clases: 0,
            recorte: [0; 2],
            mandos: [0; 2],
            fallos: 0,
        }
    }
    /// Pregunta quién es y la deja apagada. Se llama después de reiniciar la tarjeta, que olvida sus tablas.
    pub fn quien(&mut self, t: &mut dyn Tarjeta) -> Quien {
        self.primera = true;
        let mut o = Obra { r: self, t };
        let v = o.t.lee16(R_VERSION);
        o.analogica(true);
        o.t.pon16(R_RADIO_DIR, 1);
        let id = o.t.lee16(R_RADIO_DATO) as u32 | (o.t.lee16(R_RADIO_ALTO) as u32) << 16;
        o.apaga();
        Quien { analogica: (v >> 12) as u8, tipo: (v >> 8 & 0xf) as u8, revision: (v & 0xff) as u8, radio: (id >> 12) as u16, radio_rev: (id >> 28) as u8 }
    }
    /// Después de reiniciarla y antes de echar a andar el programa: con su parte analógica encendida, y nada más.
    pub fn prepara(&mut self, t: &mut dyn Tarjeta) {
        self.primera = true;
        Obra { r: self, t }.analogica(true);
    }
    /// La enciende en un canal, con todos sus ajustes. El programa de la tarjeta tiene que estar parado.
    pub fn enciende(&mut self, t: &mut dyn Tarjeta, canal: u8) {
        self.canal = canal;
        self.fallos = 0;
        let mut o = Obra { r: self, t };
        o.analogica(true);
        o.despierta();
        o.sintoniza();
        o.arranca();
        self.primera = false;
    }
    /// Pasa a otro canal. Dice si lo conoce.
    pub fn cambia_canal(&mut self, t: &mut dyn Tarjeta, canal: u8) -> bool {
        if !(1..=14).contains(&canal) {
            return false;
        }
        self.canal = canal;
        Obra { r: self, t }.sintoniza();
        true
    }
    pub fn canal(&self) -> u8 {
        self.canal
    }
    pub fn apaga(&mut self, t: &mut dyn Tarjeta) {
        Obra { r: self, t }.apaga();
    }
    /// Los ajustes finos: se escucha a sí misma y corrige sus defectos. Tarda unas décimas de segundo. `entera`, desde cero;
    /// si no, partiendo de la última vez.
    pub fn calibra(&mut self, t: &mut dyn Tarjeta, entera: bool) {
        Obra { r: self, t }.calibra(entera);
    }
    /// De vez en cuando: si la potencia ha cambiado bastante, endereza otra vez la curva del amplificador.
    pub fn repasa(&mut self, t: &mut dyn Tarjeta) -> bool {
        Obra { r: self, t }.repasa_curva()
    }
    /// Temperatura del chip, en grados.
    pub fn temperatura(&mut self, t: &mut dyn Tarjeta) -> i16 {
        Obra { r: self, t }.temperatura()
    }
    /// El tope legal de potencia (en cuartos de decibelio). Vale desde que se enciende o se calibra entera.
    pub fn limita(&mut self, tope: u8) {
        self.potencia.limita(&self.ficha, tope);
    }
    /// La potencia a la que emite, como mucho (en cuartos de decibelio).
    pub fn potencia_maxima(&self) -> u8 {
        self.potencia.objetivo
    }
    /// Escalón de potencia en el que va cada antena (de 0, el más fuerte, a 127).
    pub fn escalones(&mut self, t: &mut dyn Tarjeta) -> [u8; 2] {
        let mut o = Obra { r: self, t };
        [o.escalon(0), o.escalon(1)]
    }
}

/// La radio y la tarjeta, mientras se trabaja con ellas.
pub(crate) struct Obra<'a> {
    pub r: &'a mut Radio,
    pub t: &'a mut dyn Tarjeta,
}
impl Obra<'_> {
    // ---- registros ----
    pub fn lee(&mut self, reg: u16) -> u16 {
        self.r.seguidas = 0;
        self.t.pon16(R_DIR, reg);
        self.t.lee16(R_DATO)
    }
    pub fn pon(&mut self, reg: u16, v: u16) {
        // de una en una: las dos a la vez, en 32 bits, solo se sabe que valgan con las tarjetas más nuevas
        self.t.pon16(R_DIR, reg);
        self.t.pon16(R_DATO, v);
        self.afloja();
    }
    /// Cambia solo los bits de `bits`.
    pub fn cambia(&mut self, reg: u16, bits: u16, v: u16) {
        self.r.seguidas = 0;
        self.t.pon16(R_DIR, reg);
        let a = self.t.lee16(R_DATO);
        self.t.pon16(R_DATO, a & !bits | v & bits);
    }
    pub fn suma(&mut self, reg: u16, bits: u16) {
        self.cambia(reg, bits, bits);
    }
    pub fn quita(&mut self, reg: u16, bits: u16) {
        self.cambia(reg, bits, 0);
    }
    pub fn radio(&mut self, reg: u16) -> u16 {
        self.r.seguidas = 0;
        self.t.pon16(R_RADIO_DIR, reg | 0x100);
        self.t.lee16(R_RADIO_DATO)
    }
    pub fn radio_pon(&mut self, reg: u16, v: u16) {
        self.t.pon16(R_RADIO_DIR, reg);
        self.t.pon16(R_RADIO_DATO, v);
        self.afloja();
    }
    pub fn radio_cambia(&mut self, reg: u16, bits: u16, v: u16) {
        let a = self.radio(reg);
        self.radio_pon(reg, a & !bits | v & bits);
    }
    /// El bus guarda las escrituras en cola, y a la radio no le caben muchas: cada tantas se lee algo, que las hace salir.
    fn afloja(&mut self) {
        self.r.seguidas += 1;
        if self.r.seguidas >= 20 {
            self.r.seguidas = 0;
            self.t.lee32(R_CONTROL);
        }
    }
    /// Espera a que se apaguen unos bits, mirando cada 10 µs.
    pub fn hasta_que_se_apague(&mut self, reg: u16, bits: u16, us: u32) -> bool {
        for _ in 0..us / 10 {
            if self.lee(reg) & bits == 0 {
                return true;
            }
            self.t.espera(10);
        }
        self.lee(reg) & bits == 0
    }

    // ---- tablas ----
    fn casilla(&mut self, id: u8, n: u16) {
        self.pon(0x72, (id as u16) << 10 | n);
    }
    pub fn tabla8(&mut self, id: u8, desde: u16, v: &[u8]) {
        self.casilla(id, desde);
        for &x in v {
            self.pon(0x73, x as u16);
        }
    }
    pub fn tabla16(&mut self, id: u8, desde: u16, v: &[u16]) {
        self.casilla(id, desde);
        for &x in v {
            self.pon(0x73, x);
        }
    }
    pub fn tabla32(&mut self, id: u8, desde: u16, v: impl IntoIterator<Item = u32>) {
        self.casilla(id, desde);
        for x in v {
            self.pon(0x74, (x >> 16) as u16);
            self.pon(0x73, x as u16);
        }
    }
    pub fn tabla_lee<const N: usize>(&mut self, id: u8, desde: u16) -> [u16; N] {
        self.casilla(id, desde);
        core::array::from_fn(|_| self.lee(0x73))
    }
    pub fn tabla_lee32(&mut self, id: u8, n: u16) -> u32 {
        self.casilla(id, n);
        self.lee32_sigue()
    }
    pub fn tabla_lee32s<const N: usize>(&mut self, id: u8, desde: u16) -> [u32; N] {
        self.casilla(id, desde);
        core::array::from_fn(|_| self.lee32_sigue())
    }
    fn lee32_sigue(&mut self) -> u32 {
        let bajo = self.lee(0x73) as u32;
        bajo | (self.lee(0x74) as u32) << 16
    }
    fn carga(&mut self, x: &tablas::Tabla) {
        match x.datos {
            Datos::O(v) => self.tabla8(x.id, x.desde, v),
            Datos::D(v) => self.tabla16(x.id, x.desde, v),
            Datos::C(v) => self.tabla32(x.id, x.desde, v.iter().copied()),
        }
    }

    // ---- maniobras ----
    /// Qué señales se atienden: bit 0, las antiguas (CCK); bit 1, las normales (OFDM); bit 2, esperar a tenerlo claro.
    pub fn atiende(&mut self, bits: u16, v: u16) -> u16 {
        let en_marcha = self.t.lee32(R_CONTROL) & 1 != 0;
        if en_marcha {
            self.t.para(true);
        }
        let nuevo = self.lee(0xb0) & 7 & !bits | v & bits;
        self.cambia(0xb0, 7, nuevo);
        if en_marcha {
            self.t.para(false);
        }
        nuevo
    }
    pub fn recorte(&mut self) -> [u16; 2] {
        [self.lee(0x2c), self.lee(0x42)]
    }
    pub fn pon_recorte(&mut self, v: [u16; 2]) {
        self.pon(0x2c, v[0]);
        self.pon(0x42, v[1]);
    }
    /// Hace que no atienda a nada de lo que le llegue, para poder cambiarle tablas sin que se atasque. Se puede pedir varias veces.
    pub fn sorda(&mut self, si: bool) {
        if si {
            if self.r.sorda == 0 {
                self.r.clases = self.atiende(0, 0);
                self.atiende(7, 4);
                self.r.recorte = self.recorte();
                self.pon_recorte([0xffff; 2]);
            }
            self.r.sorda += 1;
            self.limpia();
        } else {
            self.r.sorda = self.r.sorda.saturating_sub(1);
            if self.r.sorda == 0 {
                self.atiende(7, self.r.clases);
                self.pon_recorte(self.r.recorte);
            }
        }
    }
    /// Lo mismo, salvo dentro de una calibración, que ya la tiene así.
    pub fn resguarda(&mut self, si: bool) {
        if self.r.protege {
            self.sorda(si);
        }
    }
    /// Olvida lo que estuviera recibiendo.
    pub fn limpia(&mut self) {
        self.t.reloj_fijo(true);
        let v = self.lee(0x01);
        self.pon(0x01, v | 0x4000);
        self.t.espera(1);
        self.pon(0x01, v & !0x4000);
        self.t.reloj_fijo(false);
        self.maniobra(Maniobra::AEscuchar);
    }
    pub fn maniobra(&mut self, m: Maniobra) {
        let antes = self.lee(0xa1);
        self.suma(0xa1, 3);
        self.suma(0xa3, m as u16);
        if !self.hasta_que_se_apague(0xa4, m as u16, 20_000) {
            self.r.fallos |= fallo::MANIOBRA;
        }
        self.pon(0xa1, antes);
    }
    /// Impone algo a los interruptores de una antena (`lados`: bit 0, la primera; bit 1, la segunda).
    pub fn manda(&mut self, que: Mando, v: u16, lados: u8) {
        for c in (0..2).filter(|c| lados & 1 << c != 0) {
            self.suma(MANDO[c], 1 << 10);
            match que {
                Mando::Nada => {
                    self.pon(MANDO[c], 0);
                    self.maniobra(Maniobra::AEscuchar);
                }
                Mando::Antena => {
                    self.cambia(MANDO[c], 0x3c0, v << 6);
                    self.suma(FUERZA[c], 1);
                    self.suma(0x78, 1 << c);
                    if !self.hasta_que_se_apague(0x78, 1 << c, 10_000) {
                        self.r.fallos |= fallo::INTERRUPTOR;
                        return;
                    }
                    self.quita(FUERZA[c], 1);
                }
                Mando::Amplificador => self.cambia(MANDO[c], 0x10, v << 4),
            }
        }
    }
    /// Dónde está el valor de cada cosa que se puede forzar: registros, bits y lo que hay que correrlo.
    fn forzable(que: u8) -> ([u16; 2], u16, u8) {
        match que {
            0 => (VARIOS, 0x8000, 15),
            1..=3 => (OTROS, 1 << (que - 1), que - 1),
            4..=7 => (OTROS, 1 << que, que),
            8 => (OTROS, 0x700, 8),
            9 => ([0xf8, 0xfa], 0x7, 0),
            10 => ([0xf8, 0xfa], 0x70, 4),
            11 => (OTROS, 0xe000, 13),
            12 => ([0x7b, 0x7e], 0xffff, 0),
            13 => ([0x7c, 0x7f], 0xffff, 0),
            _ => (VARIOS, 0xc0, 6),
        }
    }
    /// Fuerza una de las señales internas en vez de dejar que la decida la radio.
    pub fn fuerza(&mut self, que: u8, v: u16, lados: u8) {
        let (regs, bits, corre) = Self::forzable(que);
        for c in (0..2).filter(|c| lados & 1 << c != 0) {
            self.suma(if que == 0 { FUERZA2[c] } else { FUERZA[c] }, 1 << que);
            self.cambia(regs[c], bits, v << corre);
        }
    }
    pub fn suelta(&mut self, que: u8) {
        let (regs, bits, _) = Self::forzable(que);
        for c in 0..2 {
            self.quita(if que == 0 { FUERZA2[c] } else { FUERZA[c] }, 1 << que);
            self.quita(regs[c], bits);
        }
    }
    /// Lo que hace, y con qué pausas, al pasar de escuchar a enviar (0) o al revés (1).
    fn pasos(&mut self, cual: u16, hechos: &[u8], pausas: &[u8]) {
        self.resguarda(true);
        let n = hechos.len() as u16;
        self.tabla8(7, cual << 4, hechos);
        self.tabla8(7, 0x80 + (cual << 4), pausas);
        for k in n..16 {
            self.tabla8(7, (cual << 4) + k, &[0x1f]);
            self.tabla8(7, 0x80 + (cual << 4) + k, &[1]);
        }
        self.resguarda(false);
    }

    // ---- encender y apagar ----
    fn analogica(&mut self, si: bool) {
        for c in 0..2 {
            if si {
                self.pon(CONV[c], 0x0d);
                self.pon(CONV_F[c], 0);
            } else {
                self.pon(CONV_F[c], 0x7ff);
                self.pon(CONV[c], 0xfd);
            }
        }
    }
    fn apaga(&mut self) {
        self.quita(0x78, 0x400);
        self.radio_cambia(0x09, 2, 0);
        for b in TX {
            for r in [0x4d, 0x53, 0x58, 0x5e] {
                self.radio_pon(b | r, 0);
            }
            self.radio_cambia(b | 0x62, 0xf0, 0);
            self.radio_pon(b | 0x64, 0);
        }
    }
    fn despierta(&mut self) {
        self.quita(0x78, 0x400);
        self.quita(0x78, 0xff7f);
        self.suma(0x78, 0xff7f);
        self.suma(0x78, 0x400);
        for (base, regs) in [(0, &tablas::SINTETIZADOR[..]), (TX[0], &tablas::EMISOR), (TX[1], &tablas::EMISOR), (RX[0], &tablas::RECEPTOR), (RX[1], &tablas::RECEPTOR)] {
            for &(r, v) in regs {
                self.radio_pon(base | r as u16, v as u16);
            }
        }
        self.radio_cambia(0x08, 0x0b, 0x0b);
        self.radio_cambia(0x09, 2, 2);
        self.radio_cambia(0x0b, 2, 2);
        self.t.espera(1000);
        self.radio_cambia(0x0b, 2, 0);
        let compartido = self.r.ficha.placa2 & (P2_CRISTAL_VIEJO | P2_CRISTAL_COMPARTIDO) != 0;
        self.radio_cambia(0x3d, if compartido { 0xf4 } else { 0xfc }, 0);
        self.radio_cambia(0x2e, 1, 0);
    }
    /// El oscilador se busca a sí mismo para clavar el canal.
    pub fn clava(&mut self) {
        self.radio_pon(0x60, 0);
        for v in [0x38, 0x18, 0x38, 0x39] {
            self.radio_pon(0x3e, v);
        }
        self.t.espera(300);
    }

    // ---- canal ----
    fn sintoniza(&mut self) {
        let n = self.r.canal;
        let c = &tablas::CANALES[n as usize - 1];
        self.t.comparte(C_CANAL, n as u16);
        self.radio_cambia(0x08, 4, 0);
        const SINTE: [u16; 17] = [0x56, 0x57, 0x46, 0x51, 0x50, 0x4b, 0x4c, 0x4d, 0x4e, 0x4f, 0x1b, 0x1c, 0x1d, 0x70, 0x72, 0x75, 0x76];
        for (r, v) in SINTE.into_iter().zip(c.sinte) {
            self.radio_pon(r, v as u16);
        }
        for l in 0..2 {
            for (r, v) in [0x2d, 0x34].into_iter().zip(c.recibe) {
                self.radio_pon(RX[l] | r, v as u16);
            }
            for (r, v) in [0x37, 0x41, 0x4d, 0x53, 0x58, 0x5e, 0x62, 0x64].into_iter().zip(c.envia) {
                self.radio_pon(TX[l] | r, v as u16);
            }
        }
        // el lazo que sujeta la frecuencia; hay placas que lo quieren más tranquilo
        self.radio_pon(0x49, 0x30);
        for (bit, ultimo) in [(P2_LAZO, 0x14), (P2_LAZO2, 0x20)] {
            if self.r.ficha.placa2 & bit != 0 {
                for (r, v) in [(0x4b, 0x1f), (0x4c, 0x1f), (0x4e, 0x0b), (0x49, ultimo)] {
                    self.radio_pon(r, v);
                }
            }
        }
        if self.r.ficha.ampli_dentro() {
            for b in TX {
                for (r, v) in [(0x44, 0x20), (0x42, 0x20), (0x46, 0x30), (0x33, 0xee)] {
                    self.radio_pon(b | r, v);
                }
            }
        }
        self.t.espera(50);
        self.clava();

        if self.lee(0x09) & 1 != 0 {
            // venía de 5 GHz
            self.quita(0x09, 1);
            let v = self.t.lee16(R_CABECERA);
            self.t.pon16(R_CABECERA, v | 4);
            self.quita(0xc01, 0xc000);
            self.t.pon16(R_CABECERA, v);
        }
        for (k, v) in c.ancho.into_iter().enumerate() {
            self.pon(0x1ce + k as u16, v);
        }
        if n == 14 {
            // en Japón, y solo a la antigua
            self.atiende(2, 0);
            self.suma(0xc0a, 0x800);
        } else {
            self.atiende(2, 2);
            self.quita(0xc0a, 0x840);
        }
        if !self.r.potencia.sola {
            self.potencia_fija();
        }
        self.filtro_envio();
        let esquiva = matches!(n, 5..=8 | 13 | 14);
        self.t.esquiva(esquiva);
        self.cambia(0x01, 0x8000, if esquiva { 0x8000 } else { 0 });
        self.limpia();
        self.pon(0x17e, 0x3830);
        self.resguarda(true);
        self.resguarda(false);
    }
    fn filtro_envio(&mut self) {
        let igual = |v: u16| v | v << 3 | v << 6 | v << 9;
        if self.r.ficha.ampli_dentro() {
            self.pon(0xe8, igual(4));
            self.pon(0xe9, igual(1));
        } else {
            self.pon(0xe8, igual(1));
        }
    }
    /// Filtros de lo que se envía, a la medida del amplificador de dentro.
    pub fn filtros_dentro(&mut self) {
        for (k, base) in [0x186, 0x195, 0x2c5].into_iter().enumerate() {
            self.filtro(base, k);
        }
        if self.r.canal == 14 {
            self.filtro(0x2c5, 6);
        }
    }
    pub fn filtro(&mut self, base: u16, cual: usize) {
        for (k, v) in tablas::FILTROS[cual].into_iter().enumerate() {
            self.pon(base + k as u16, v as u16);
        }
    }

    // ---- arranque ----
    fn arranca(&mut self) {
        let dentro = self.r.ficha.ampli_dentro();
        self.r.sorda = 0;
        if self.r.primera {
            for x in &tablas::FIJAS {
                self.carga(x);
            }
        }
        if let Some(x) = tablas::ANTENAS.get(self.r.ficha.antenas as usize) {
            self.carga(x);
        }
        for r in [0xe7, 0xec, 0xe5, 0xe6, 0x91, 0x92, 0x93, 0x94] {
            self.pon(r, 0);
        }
        self.quita(0xa1, 3);
        let frontal = if self.r.ficha.placa2 & P2_FRONTAL_SK != 0 { 160 } else { 184 };
        for (r, v) in [(0x8f, 0), (0xa5, 0), (0x203, 32), (0x201, 32), (0x20d, frontal), (0x13a, 200), (0x70, 80), (0x1ff, 48)] {
            self.pon(r, v);
        }
        // reconoce sola los dos tipos de cabecera de las tramas rápidas
        let v = self.lee(0xed);
        self.pon(0xed, (v | 0x100) & !4);
        // las dos antenas, para todo
        self.cambia(0xa2, 0xff, 0x33);
        self.quita(0xa1, 1);
        if dentro {
            for c in 0..2 {
                self.suma(CURVA[c], 1);
                self.cambia(CURVA[c] + 1, 0xff80, (self.r.curva.desvio[c] << 7) as u16);
            }
            self.filtros_dentro();
        }
        self.ajustes_fijos();
        self.t.reloj_fijo(true);
        let v = self.lee(0x01);
        self.pon(0x01, v | 0x4000);
        self.pon(0x01, v & !0x4000);
        self.t.reloj_fijo(false);
        self.t.reloj_programa(true);
        // un paso por enviar y por escuchar, con el amplificador callado
        self.r.mandos = [self.lee(0x91), self.lee(0x92)];
        self.pon(0x91, 0x480);
        self.pon(0x92, 0x480);
        self.maniobra(Maniobra::AEnviar);
        self.maniobra(Maniobra::AEscuchar);
        self.pon(0x91, self.r.mandos[0]);
        self.pon(0x92, self.r.mandos[1]);
        self.atiende(0, 0);
        // la escala con la que mide las señales antiguas
        let mut v = 0x1e1f;
        for r in 0xc88..=0xca7 {
            self.pon(r, v);
            v = if r == 0xc97 { 0x3e3f } else { v - 0x202 };
        }
        self.pon(0xc38, 0x668);

        let sola = self.r.potencia.sola;
        self.potencia_sola(false);
        self.potencia_fija();
        self.reposo();
        self.curvas_medida();
        self.carga_escalones();
        if self.r.ajuste.medida.is_none() {
            self.calibra_medida();
        } else {
            self.recupera_medida();
        }
        if self.r.ajuste.guardado.is_some() {
            self.recupera_ajuste();
        }
        self.reparte_ajuste();
        self.potencia_sola(sola);
        self.pon(0x77, 0x15);
        self.pon(0xb4, 0x320);
        self.pon(0x70, 50);
        self.filtro_envio();
        self.resguarda(true);
        self.resguarda(false);
    }
    /// Lo que Broadcom dejó dicho para esta revisión de la radio.
    fn ajustes_fijos(&mut self) {
        let dentro = self.r.ficha.ampli_dentro();
        self.atiende(1, 1);
        self.resguarda(true);
        self.suma(0xb1, 0x11);
        self.pon(0x23f, 0x1f8);
        self.pon(0x240, 0x1f8);
        let v = self.tabla_lee32(30, 0) & 0xff_ffff;
        self.tabla32(30, 0, [v]);
        for (r, v) in [(0x145, 293), (0x146, 435), (0x147, 261), (0x148, 366), (0x149, 205), (0x14a, 32), (0x38, 0xc), (0x2ae, 0xc)] {
            self.pon(r, v);
        }
        self.pasos(1, &[4, 3, 6, 5, 2, 1, 8, 0x1f], &[8, 4, 2, 2, 4, 4, 6, 1]);
        if dentro {
            self.pasos(0, &[0, 1, 2, 8, 5, 6, 0xf, 3, 0x1f], &[8, 6, 6, 4, 4, 16, 43, 1, 1]);
        }
        self.pon(0x6a, 2);
        self.cambia(0x294, 0xf00, 0x700);
        self.tabla32(16, 3, [0x18d]);
        self.tabla32(16, 127, [0x18d]);
        self.ganancia_recepcion();
        self.tabla16(8, 0x00, &[2]);
        self.tabla16(8, 0x10, &[2]);
        // con qué escala se mide la potencia de cada antena
        let (ultima, ganancia) = match self.r.ficha.rango_medida {
            0 => ([0x89; 2], [2, 2, 2, 0]),
            1 => ([0x24; 2], [2, 2, 2, 2]),
            2 => ([0x74; 2], [2, 2, 2, 4]),
            3 => ([0x270; 2], [2, 2, 2, 0]),
            4 => ([0x89, 0x8b], [2, 2, 2, 2]),
            _ => ([0x74, 0x70], [2, 2, 2, 0]),
        };
        let nivel = |c: usize| [if self.r.ficha.rango_medida == 1 { 0xb4 } else { 0xa2 }, 0xb4, 0xb4, ultima[c]];
        let (uno, dos) = (nivel(0), nivel(1));
        match self.r.ficha.rango_medida {
            0..=3 => {
                self.tabla16(8, 0x08, &uno);
                self.tabla16(8, 0x18, &dos);
                self.tabla16(8, 0x0c, &ganancia);
                self.tabla16(8, 0x1c, &ganancia);
            }
            4 | 5 => {
                self.tabla16(8, 0x08, &uno);
                self.tabla16(8, 0x0c, &ganancia);
                self.tabla16(8, 0x18, &dos);
                self.tabla16(8, 0x1c, &ganancia);
            }
            _ => {}
        }
        for (r, v) in [(0x43, 0), (0x41, 6), (0x40, 7), (0x3d, 0x88), (0x3f, 0), (0x49, 0)] {
            self.radio_pon(RX[0] | r, v);
            self.radio_pon(RX[1] | r, v);
        }
        if self.r.ficha.aislamiento == 7 {
            self.pon(0x38, 4);
            self.pon(0x37, 0x60);
            self.pon(0x2ae, 4);
            self.pon(0x2ad, 0x60);
        }
        let peso = if self.r.ficha.placa2 & (P2_LAZO | P2_LAZO2) != 0 { 0x0008_8888 } else { 0x8888_8888 };
        for k in 1..4 {
            self.tabla32(30, k, [peso]);
        }
        for (k, v) in [0x3eb, 0x341, 0x42b, 0x381, 0x42b, 0x381].into_iter().enumerate() {
            self.pon(0x224 + 2 * k as u16, v);
            self.pon(0x225 + 2 * k as u16, v);
        }
        self.resguarda(false);
    }
    /// Cuánto amplifica cada etapa del receptor y a partir de qué nivel se da por fuerte una señal.
    fn ganancia_recepcion(&mut self) {
        self.suma(0xa0, 0x40);
        self.suma(0x1c, 0x2000);
        self.suma(0x32, 0x2000);
        for (r, v) in [(0x37, 0x17), (0x38, 0xf0), (0x29, 0), (0x23, 0x50), (0x30, 0x17), (0x31, 0xff)] {
            self.radio_pon(RX[0] | r, v);
            self.radio_pon(RX[1] | r, v);
        }
        // en decibelios (o el código de la etapa): 0 y 1, cada antena; 2 y 3, los códigos
        for (t, desde, v) in [(0, 0x08, &[8, 12, 17, 25][..]), (0, 0x10, &[0xfb, 6, 10, 14]), (0, 0x20, &[10; 10]), (2, 0x20, &[3; 10]), (0, 0x40, &[0, 6, 12, 18, 18, 18]), (2, 0x40, &[0, 1, 2, 3, 3, 3])] {
            self.tabla8(t, desde, v);
            self.tabla8(t + 1, desde, v);
        }
        self.pon(0x20, 0x527e);
        self.pon(0x2a7, 0x527e);
        self.tabla16(7, 0x106, &[0x513f; 2]);
        for (a, b, v) in [(0x22, 0x2a9, 0x007e), (0x24, 0x2ab, 0x0066), (0x37, 0x2ad, 0x0074)] {
            self.pon(a, v);
            self.pon(b, v);
        }
        for r in [0x27d, 0x280, 0x283] {
            self.cambia(r, 0xff, 0x18);
        }
        self.pon(0x2b, 0x1a1);
        self.pon(0x41, 0x1a1);
        self.cambia(0x27, 0x3f, 5);
        self.cambia(0x3d, 0x3f, 5);
        self.pon(0x150, 0x809c);
    }
}
