//! Lo que se habla con el programa de la tarjeta Intel (series 1000 y 6000, como la 6205 del X220): las órdenes que se le mandan, ya
//! en bytes, y los avisos que deja en la memoria del equipo. Los números y la forma de cada orden se han sacado leyendo el
//! controlador `iwn` de OpenBSD (licencia ISC); el código es propio.

use crate::modelos::Serie;

/// Códigos de las órdenes.
pub mod codigo {
    pub const RXON: u8 = 16;
    pub const TIEMPOS: u8 = 20;
    pub const NODO: u8 = 24;
    pub const ENVIA: u8 = 28;
    pub const LUZ: u8 = 72;
    pub const VELOCIDADES: u8 = 78;
    pub const WIMAX: u8 = 90;
    pub const CALIBRA_CFG: u8 = 101;
    pub const AHORRO: u8 = 119;
    pub const BUSCA: u8 = 128;
    pub const DEJA_DE_BUSCAR: u8 = 129;
    pub const POTENCIA: u8 = 149;
    pub const ANTENAS: u8 = 152;
    pub const BLUETOOTH: u8 = 155;
    pub const TEMPERATURA: u8 = 164;
    pub const SENSIBILIDAD: u8 = 168;
    pub const CALIBRA: u8 = 176;
}
/// Tipos de aviso.
pub mod aviso {
    pub const VIVA: u8 = 1;
    pub const NODO_HECHO: u8 = 24;
    pub const ENVIADA: u8 = 28;
    pub const CALIBRACION: u8 = 102;
    pub const CALIBRADA: u8 = 103;
    pub const EMPIEZA_BUSQUEDA: u8 = 130;
    pub const ACABA_BUSQUEDA: u8 = 132;
    pub const ESTADISTICAS: u8 = 156;
    pub const ESTADISTICAS_FARO: u8 = 157;
    pub const RADIO: u8 = 161;
    pub const FAROS_PERDIDOS: u8 = 162;
    pub const FISICA: u8 = 192;
    pub const TRAMA: u8 = 193;
}
pub const NODO_AP: u8 = 0;
pub const NODO_TODOS: u8 = 15;
pub const ANT_A: u8 = 1;
pub const ANT_B: u8 = 2;

/// Las velocidades que sabe la tarjeta sin 802.11n: en medios megabits, su código de la capa física, y si son de 802.11b.
pub const VELOCIDADES: [(u8, u8, bool); 12] = [
    (2, 10, true), (4, 20, true), (11, 55, true), (22, 110, true),
    (12, 0xd, false), (18, 0xf, false), (24, 0x5, false), (36, 0x7, false), (48, 0x9, false), (72, 0xb, false), (96, 0x1, false), (108, 0x3, false),
];
/// La forma de pedir una velocidad: código, 802.11b y antena.
pub fn velocidad(v: u8, antena: u8) -> [u8; 4] {
    let (_, plcp, cck) = VELOCIDADES.iter().copied().find(|x| x.0 == v).unwrap_or(VELOCIDADES[0]);
    [plcp, (if cck { 2 } else { 0 }) | antena << 6, 0, 0]
}

fn pon16(b: &mut [u8], i: usize, v: u16) { b[i..i + 2].copy_from_slice(&v.to_le_bytes()) }
fn pon32(b: &mut [u8], i: usize, v: u32) { b[i..i + 4].copy_from_slice(&v.to_le_bytes()) }
fn lee16(b: &[u8], i: usize) -> u16 { b.get(i..i + 2).map_or(0, |s| u16::from_le_bytes([s[0], s[1]])) }
fn lee32(b: &[u8], i: usize) -> u32 { b.get(i..i + 4).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) }

// ---------- la configuración de la radio (RXON) ----------

pub const RXON_24GHZ: u32 = 1 << 0;
pub const RXON_AUTO: u32 = 1 << 2;
pub const RXON_RANURA_CORTA: u32 = 1 << 4;
pub const RXON_PREAMBULO_CORTO: u32 = 1 << 5;
pub const RXON_TSF: u32 = 1 << 15;
pub const RXON_CTS_A_SI: u32 = 1 << 30;
pub const FILTRO_MULTIDIFUSION: u32 = 1 << 2;
pub const FILTRO_ASOCIADO: u32 = 1 << 5;
pub const FILTRO_FAROS: u32 = 1 << 6;
/// Que la tarjeta no intente descifrar nada: el cifrado se hace aquí (como Linux con `swcrypto`).
pub const FILTRO_SIN_DESCIFRAR: u32 = 1 << 3 | 1 << 4;

/// La configuración de la radio: 50 bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rxon {
    pub mia: [u8; 6], pub bssid: [u8; 6], pub canal: u8, pub banderas: u32, pub filtro: u32,
    pub cck: u8, pub ofdm: u8, pub aid: u16, pub antenas_rx: u8,
}
impl Rxon {
    /// Sin conectar, en `canal`.
    pub fn nueva(mia: [u8; 6], canal: u8, antenas_rx: u8) -> Rxon {
        let mut r = Rxon { mia, canal, antenas_rx, filtro: FILTRO_MULTIDIFUSION, cck: 0x0f, ofdm: 0xff, ..Default::default() };
        r.pon_canal(canal);
        r
    }
    pub fn pon_canal(&mut self, canal: u8) {
        self.canal = canal;
        self.banderas = RXON_TSF | RXON_CTS_A_SI | if canal <= 14 { RXON_AUTO | RXON_24GHZ } else { 0 };
    }
    pub fn bytes(&self) -> [u8; 50] {
        let mut b = [0u8; 50];
        b[0..6].copy_from_slice(&self.mia);
        b[8..14].copy_from_slice(&self.bssid);
        b[16..22].copy_from_slice(&self.mia);
        b[24] = 3; // estación
        let n = self.antenas_rx.count_ones() as u16;
        pon16(&mut b, 26, ((self.antenas_rx & 7) as u16) << 1 | n << 12 | n << 10);
        b[28] = self.ofdm;
        b[29] = self.cck;
        pon16(&mut b, 30, self.aid);
        pon32(&mut b, 32, self.banderas);
        pon32(&mut b, 36, self.filtro | FILTRO_SIN_DESCIFRAR);
        b[40] = self.canal;
        b[42] = 0xff;
        b[43] = 0xff;
        b[44] = 0xff;
        b
    }
}

// ---------- nodos (las estaciones que conoce la tarjeta) y claves ----------

/// Añadir un nodo: 92 bytes.
pub fn nodo(id: u8, mac: [u8; 6]) -> [u8; 92] {
    let mut b = [0u8; 92];
    b[4..10].copy_from_slice(&mac);
    b[12] = id;
    b
}
/// Poner la clave CCMP de un nodo (la del punto de acceso, la de dos). `grupo`: clave de difusión.
pub fn clave(id: u8, tk: &[u8; 16], indice: u8, grupo: bool) -> [u8; 92] {
    let mut b = [0u8; 92];
    b[0] = 1; // cambiar
    b[12] = id;
    b[13] = 1; // la clave
    pon16(&mut b, 16, 2 | 1 << 3 | (indice as u16 & 3) << 8 | if grupo { 1 << 14 } else { 0 });
    b[30] = indice;
    b[32..48].copy_from_slice(tk);
    b
}
/// Quitar las claves de un nodo.
pub fn sin_clave(id: u8) -> [u8; 92] {
    let mut b = [0u8; 92];
    b[0] = 1;
    b[12] = id;
    b[13] = 1;
    pon16(&mut b, 16, 1 << 11);
    b[30] = 0xff;
    b
}
/// La lista de velocidades que prueba la tarjeta al mandar a un nodo, de la primera a la última: 88 bytes.
pub fn velocidades(id: u8, lista: &[u8], antena: u8, agrupa: bool) -> [u8; 88] {
    let mut b = [0u8; 88];
    b[0] = id;
    b[6] = antena;
    b[7] = ANT_A | ANT_B;
    pon16(&mut b, 12, 4000);
    b[14] = 3;
    b[15] = if agrupa { 63 } else { 1 };
    let ultima = lista.last().copied().unwrap_or(2);
    for i in 0..16 {
        let v = lista.get(i).copied().unwrap_or(ultima);
        b[20 + i * 4..24 + i * 4].copy_from_slice(&velocidad(v, antena));
    }
    b
}

// ---------- el arranque ----------

/// Pedir al programa de arranque que calibre y mande los resultados (o, con `normal`, la calibración de continua del que se queda).
pub fn calibra_cfg(normal: bool) -> [u8; 92] {
    let mut b = [0u8; 92];
    pon32(&mut b, 0, u32::MAX);
    if normal {
        pon32(&mut b, 4, 1 << 1);
    } else {
        pon32(&mut b, 4, u32::MAX);
        pon32(&mut b, 8, u32::MAX);
        pon32(&mut b, 40, u32::MAX);
    }
    b
}
/// Calibración del cristal, con los dos valores de la memoria de la tarjeta.
pub fn cristal(eeprom: u32) -> [u8; 8] { [15, 0, 1, 1, eeprom as u8, (eeprom >> 16) as u8, 0, 0] }
/// El ajuste del sensor de temperatura de la serie 6000 (el de fábrica).
pub fn temperatura_sensor() -> [u8; 8] {
    let o = 2700u16.to_le_bytes();
    [18, 0, 1, 1, o[0], o[1], 0, 0]
}
/// Las ganancias iniciales (el código lo dice el firmware).
pub fn ganancias(codigo: u8) -> [u8; 4] { [codigo, 0, 1, 1] }
pub fn wimax_apagado() -> [u8; 68] { [0; 68] }
pub fn antenas(tx: u8) -> [u8; 4] { (tx as u32).to_le_bytes() }
pub fn bluetooth() -> [u8; 12] { [3, 30, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0] }
/// 16 dBm como mucho, y el resto lo decide la tarjeta.
pub fn potencia() -> [u8; 4] { [32, 1 << 6, 0x7f, 0] }
/// Apagar la radio a 110 °C.
pub fn temperatura_limite() -> [u8; 12] {
    let mut b = [0u8; 12];
    pon32(&mut b, 8, 110);
    b
}
/// Sin ahorro de energía (siempre escuchando). `pci`: el enlace PCIe no usa L0s.
pub fn sin_ahorro(pci: bool) -> [u8; 36] {
    let mut b = [0u8; 36];
    b[0] = if pci { 1 << 3 } else { 0 };
    b
}
/// La sensibilidad de recepción inicial de la serie 6000 y de la 1000.
pub fn sensibilidad(serie: Serie, mejorada: bool) -> ([u8; 48], usize) {
    let mut b = [0u8; 48];
    let v: [u16; 12] = match serie {
        Serie::S1000 => [1, 95, 95, 120, 240, 170, 90, 170, 190, 390, 125, 62],
        Serie::S6000 | Serie::S6005 => [1, 97, 100, 105, 192, 160, 80, 128, 190, 390, 125, 62],
    };
    for (i, x) in v.iter().enumerate() {
        pon16(&mut b, i * 2, *x);
    }
    if !mejorada {
        return (b, 24);
    }
    let e: [u16; 8] = [668, 4, 486, 37, 853, 4, 476, 99];
    for (i, x) in e.iter().enumerate() {
        pon16(&mut b, 30 + i * 2, *x);
    }
    (b, 48)
}
/// Los tiempos del punto de acceso: cuándo llega su faro.
pub fn tiempos(marca: u64, intervalo: u16) -> [u8; 20] {
    let mut b = [0u8; 20];
    b[0..8].copy_from_slice(&marca.to_le_bytes());
    pon16(&mut b, 8, intervalo);
    let periodo = intervalo.max(1) as u64 * 1024;
    pon32(&mut b, 12, (periodo - marca % periodo) as u32);
    pon16(&mut b, 16, 10);
    b
}
/// La luz del WiFi: `encendida`, o parpadeando.
pub fn luz(encendida: bool) -> [u8; 8] {
    let mut b = [0u8; 8];
    pon32(&mut b, 0, 10000);
    b[4] = 2;
    if encendida { b[6] = 1 } else { b[5] = 10; b[6] = 10 }
    b
}

// ---------- mandar tramas ----------

pub const ENVIO_ACUSE: u32 = 1 << 3;
pub const ENVIO_LISTA: u32 = 1 << 4;
pub const ENVIO_SECUENCIA: u32 = 1 << 13;
pub const ENVIO_RELLENO: u32 = 1 << 20;
/// La orden de mandar una trama (56 bytes; tras ella va la cabecera 802.11). `cifrada`: la clave CCMP con la que cifra.
#[derive(Clone, Copy, Debug)]
pub struct Envio { pub largo: u16, pub banderas: u32, pub velocidad: u8, pub antena: u8, pub nodo: u8, pub cifrada: Option<[u8; 16]>, pub gestion: bool, pub asociar: bool, pub cuenta: u32 }
impl Envio {
    pub fn bytes(&self) -> [u8; 56] {
        let mut b = [0u8; 56];
        pon16(&mut b, 0, self.largo);
        pon32(&mut b, 4, self.banderas);
        let v = velocidad(self.velocidad, self.antena);
        b[12] = v[0];
        b[13] = v[1];
        b[16] = self.nodo;
        if let Some(k) = self.cifrada {
            b[17] = 2;
            b[20..36].copy_from_slice(&k);
        }
        pon32(&mut b, 40, u32::MAX); // sin caducidad
        pon32(&mut b, 44, self.cuenta); // dónde deja la tarjeta lo que ha pasado
        b[49] = 60;
        b[50] = 15;
        b[51] = 8; // sin calidad de servicio
        pon16(&mut b, 52, if self.gestion { if self.asociar { 3 } else { 2 } } else { 0 });
        b
    }
}

// ---------- buscar redes ----------

/// Un canal que buscar: su número y si se puede preguntar en él (si no, solo se escucha).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canal { pub n: u8, pub preguntar: bool }
/// La orden de buscar redes en los canales dados (todos de la misma banda), en `o`. Da cuánto mide. `red`: buscar una red
/// escondida por su nombre. `pregunta`: la trama de pregunta (sin el nombre de red), que ya trae la dirección propia.
/// `asociada`: el intervalo de faros de la red en la que se está, para volver a ella entre canal y canal.
#[allow(clippy::too_many_arguments)]
pub fn busca(o: &mut [u8], canales: &[Canal], antenas_rx: u8, antena_tx: u8, red: Option<&[u8]>, pregunta: &[u8], rasgos: u32, asociada: Option<u16>) -> usize {
    o.fill(0);
    if let Some(i) = asociada {
        let i = i.max(1) as u32;
        pon32(o, 12, 200 * 1024);
        pon32(o, 16, (100 / i) << 22 | (100 % i) * 1024);
    }
    let cinco = canales.first().is_some_and(|c| c.n > 14);
    pon16(o, 4, 10); // pasar al siguiente canal si en 10 ms no llega nada
    pon16(o, 6, 1);
    let activa = red.is_some();
    let crc = if activa { 1 } else if rasgos & crate::firmware::RASGO_BUSQUEDA_NUEVA != 0 { 0 } else { 0xffff };
    pon16(o, 8, crc);
    pon16(o, 10, ((antenas_rx & 7) as u16) << 1 | ((antenas_rx & 7) as u16) << 7 | 1 | ((antenas_rx & 7) as u16) << 4);
    if !cinco {
        pon32(o, 20, RXON_24GHZ | RXON_AUTO);
    }
    pon32(o, 24, FILTRO_MULTIDIFUSION | FILTRO_FAROS);
    // la orden de mandar la pregunta
    let t = 28;
    pon32(o, t + 4, ENVIO_SECUENCIA);
    let v = velocidad(if cinco { 12 } else { 2 }, antena_tx);
    o[t + 12] = v[0];
    o[t + 13] = v[1];
    o[t + 16] = NODO_TODOS;
    pon32(o, t + 40, u32::MAX);
    // la red escondida, si se busca una
    let e = t + 56;
    if let Some(r) = red {
        o[e] = 0;
        o[e + 1] = r.len().min(32) as u8;
        o[e + 2..e + 2 + r.len().min(32)].copy_from_slice(&r[..r.len().min(32)]);
    }
    let p = e + 20 * 34;
    o[p..p + pregunta.len()].copy_from_slice(pregunta);
    pon16(o, t, pregunta.len() as u16);
    let mut c = p + pregunta.len();
    let mut n = 0u8;
    for k in canales {
        if c + 12 > o.len() {
            break;
        }
        let mut f = if k.preguntar { 1u32 } else { 0 };
        if activa {
            f |= 1 << 1;
        }
        pon32(o, c, f);
        pon16(o, c + 4, k.n as u16);
        o[c + 6] = if cinco { 0x3b } else { 0x28 };
        o[c + 7] = 0x6e;
        let a = (if cinco { 20 } else { 30 }) + (if cinco { 2 } else { 3 }) * (activa as u16 + 1);
        pon16(o, c + 8, a);
        // estando en una red hay que volver a ella en cada faro: más tiempo que eso escuchando un canal, y la tarjeta deja la
        // búsqueda a medias
        let escucha = 100 + if cinco { 10 } else { 20 };
        let escucha = match asociada { Some(i) if i > 0 => (i as u32 * 85 / 100).min(100) as u16, _ => escucha };
        pon16(o, c + 10, escucha.max(a + 1));
        c += 12;
        n += 1;
    }
    o[3] = n;
    pon16(o, 0, c as u16);
    c
}

// ---------- avisos ----------

/// Un aviso del anillo de recepción.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aviso<'a> { pub tipo: u8, pub cola: u8, pub indice: u8, pub respuesta: bool, pub datos: &'a [u8] }
/// Lee el aviso del principio de un búfer de recepción (4 KB).
pub fn aviso(b: &[u8]) -> Option<Aviso<'_>> {
    if b.len() < 8 {
        return None;
    }
    let n = (lee32(b, 0) & 0x3fff) as usize;
    let datos = b.get(8..(4 + n).min(b.len())).unwrap_or(&[]);
    Some(Aviso { tipo: b[4], indice: b[6], cola: b[7] & 0x1f, respuesta: b[7] & 0x80 == 0, datos })
}
/// El programa de la tarjeta está en marcha: (vale, de arranque, dónde deja sus fallos).
pub fn viva(d: &[u8]) -> (bool, bool, u32) { (lee32(d, 28) == 1, d.get(13) == Some(&9), lee32(d, 20)) }
/// Lo que cuenta la parte física de la trama que llega: (canal, potencia en dBm, 2,4 GHz).
pub fn fisica(d: &[u8]) -> Option<(u8, i8, bool)> {
    if d.len() < 60 || d[1] > 20 {
        return None;
    }
    // la parte física de la serie 5000 y siguientes: 4 bytes reservados, la ganancia y las tres antenas
    let agc = ((lee32(d, 24) >> 9) & 0x7f) as i32;
    let rssi = (0..3).map(|i| (lee16(d, 28 + i * 2) & 0xff) as i32).max().unwrap_or(0);
    Some((lee16(d, 18) as u8, (rssi - agc - 44).clamp(-127, 0) as i8, lee16(d, 16) & 1 != 0))
}
pub const RX_SIN_ERROR: u32 = 3;
pub const RX_CCMP: u32 = 2 << 8;
pub const RX_DESCIFRADA: u32 = (1 << 11) | (1 << 6);
/// Una trama que llega: la trama 802.11 y su estado (sin errores, descifrada…).
pub fn trama(d: &[u8]) -> Option<(&[u8], u32)> {
    let n = lee16(d, 0) as usize;
    let t = d.get(4..4 + n)?;
    Some((t, lee32(d, 4 + n)))
}
/// Lo que pasó con una trama mandada: (bien, reintentos).
pub fn enviada(d: &[u8]) -> (bool, u8) {
    let e = lee32(d, 32) & 0xff;
    (e == 1 || e == 2, d.get(3).copied().unwrap_or(0))
}
/// Fin de una búsqueda: (canales, estado, último canal).
pub fn fin_busqueda(d: &[u8]) -> (u8, u8, u8) { (d.first().copied().unwrap_or(0), d.get(1).copied().unwrap_or(0), d.get(3).copied().unwrap_or(0)) }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn formas() {
        let r = Rxon::nueva([2, 0, 0, 0, 0, 1], 6, ANT_A | ANT_B).bytes();
        assert_eq!(r.len(), 50);
        assert_eq!(r[24], 3);
        assert_eq!(u16::from_le_bytes([r[26], r[27]]), 6 | 2 << 10 | 2 << 12);
        assert_eq!(r[40], 6);
        assert_eq!(u32::from_le_bytes([r[32], r[33], r[34], r[35]]) & 1, 1);
        let k = clave(0, &[7; 16], 0, false);
        assert_eq!((k[0], k[12], k[13], k[16], k[17], k[32]), (1, 0, 1, 0x0a, 0, 7));
        let l = velocidades(0, &[108, 96, 72], ANT_A, false);
        assert_eq!(&l[20..24], &[3, 1 << 6, 0, 0]);
        assert_eq!(&l[80..84], &[0xb, 1 << 6, 0, 0]); // se repite la última
        assert_eq!(velocidad(2, ANT_A), [10, 2 | 1 << 6, 0, 0]);
        let e = Envio { largo: 30, banderas: ENVIO_ACUSE, velocidad: 2, antena: 1, nodo: 15, cifrada: None, gestion: true, asociar: true, cuenta: 0x1234 }.bytes();
        assert_eq!((e[0], e[16], e[17], e[49], e[50], e[52]), (30, 15, 0, 60, 15, 3));
        let (s, n) = sensibilidad(Serie::S6005, true);
        assert_eq!((n, u16::from_le_bytes([s[6], s[7]])), (48, 105));
        let (s, n) = sensibilidad(Serie::S1000, false);
        assert_eq!((n, s[2], s[4], s[6], s[8]), (24, 95, 95, 120, 240));
    }
    #[test]
    fn busqueda() {
        let mut o = [0u8; 2044];
        let canales: std::vec::Vec<Canal> = (1..=13).map(|n| Canal { n, preguntar: n <= 11 }).collect();
        let pregunta = [0x40u8; 40];
        let n = busca(&mut o, &canales, 3, 1, None, &pregunta, 11, None);
        assert_eq!(n, 28 + 56 + 680 + 40 + 13 * 12);
        assert_eq!(o[3], 13);
        assert_eq!(u16::from_le_bytes([o[0], o[1]]) as usize, n);
        let c = 28 + 56 + 680 + 40;
        assert_eq!((o[c], o[c + 4], o[c + 6], o[c + 7]), (1, 1, 0x28, 0x6e));
        assert_eq!(u16::from_le_bytes([o[c + 8], o[c + 9]]), 33);
        assert_eq!(u16::from_le_bytes([o[c + 10], o[c + 11]]), 120);
        assert_eq!(o[c + 12 * 12], 0); // el 13 solo se escucha
        for (faro, escucha) in [(100, 85), (200, 100), (20, 34), (0, 120)] {
            busca(&mut o, &canales, 3, 1, None, &pregunta, 11, Some(faro)); // conectada: lo que deja su faro
            assert_eq!(u16::from_le_bytes([o[c + 10], o[c + 11]]), escucha);
        }
    }
    #[test]
    fn avisos() {
        let mut b = [0u8; 64];
        b[0..4].copy_from_slice(&36u32.to_le_bytes());
        b[4] = aviso::VIVA;
        b[7] = 0x80;
        b[8 + 13] = 9;
        b[8 + 28] = 1;
        let a = aviso(&b).unwrap();
        assert_eq!((a.tipo, a.respuesta, a.datos.len()), (1, false, 32));
        let mut v = [0u8; 40];
        v[..32].copy_from_slice(a.datos);
        v[28] = 1;
        assert_eq!(viva(&v), (true, true, 0));
    }
}
