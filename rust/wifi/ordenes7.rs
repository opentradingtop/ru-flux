//! Las órdenes que entienden las Intel de la serie 7000 (la 3165 del ThinkPad E560), byte a byte, y lo que contestan. El programa de
//! estas tarjetas es otro que el de las 6000 (`ordenes.rs`): la radio se describe por piezas (canal, red, a qué canal va esa red, con
//! quién se habla) y el aire se reparte en turnos. Sacado de leer el controlador `iwm` de OpenBSD (licencia ISC); el código es propio.

use crate::ordenes::{velocidad, Canal};
use crate::tramas::{Red, VELOCIDADES};

/// Los códigos de las órdenes y de los avisos. Los de más de un byte llevan el grupo en el segundo.
pub mod codigo {
    pub const VIVA: u16 = 0x01;
    pub const ERROR: u16 = 0x02;
    pub const INICIO_HECHO: u16 = 0x04;
    pub const CANAL: u16 = 0x08;
    pub const NODO: u16 = 0x18;
    pub const QUITA_NODO: u16 = 0x19;
    pub const ENVIA: u16 = 0x1c;
    pub const COLA: u16 = 0x1d;
    pub const VACIA: u16 = 0x1e;
    pub const RED: u16 = 0x28;
    pub const TURNO: u16 = 0x29;
    pub const AVISO_TURNO: u16 = 0x2a;
    pub const ENLACE: u16 = 0x2b;
    pub const REPARTO: u16 = 0x2c;
    pub const VELOCIDADES: u16 = 0x4e;
    pub const BUSCA: u16 = 0x51;
    pub const DEJA_DE_BUSCAR: u16 = 0x52;
    pub const RADIO: u16 = 0x6a;
    pub const CALIBRACION: u16 = 0x6b;
    pub const CALIBRA: u16 = 0x6c;
    pub const BUSCADO: u16 = 0x6d;
    pub const AHORRO: u16 = 0x77;
    pub const FRENO: u16 = 0x7e;
    pub const MEMORIA: u16 = 0x88;
    pub const ANTENAS: u16 = 0x98;
    pub const BLUETOOTH: u16 = 0x9b;
    pub const AHORRO_RED: u16 = 0xa9;
    pub const FISICA: u16 = 0xc0;
    pub const TRAMA: u16 = 0xc1;
    pub const PAIS: u16 = 0xc8;
    pub const PARA_TODOS: u16 = 0xd0;
    pub const ALMACEN: u16 = 0xd1;
    pub const FAROS: u16 = 0xd2;
    pub const PASADA: u16 = 0xe7;
    pub const LATENCIA: u16 = 0xee;
    pub const TEMPERATURA: u16 = 0x0404;
    pub const CALIENTE: u16 = 0x04fe;
    pub const COLAS: u16 = 0x0500;
}
/// La 3165 y lo que necesita.
pub struct Modelo { pub ids: [u16; 2], pub nombre: &'static str, pub tipo: &'static core::ffi::CStr, pub archivo: &'static str, pub version: &'static str, pub huella: [u8; 32], pub revision: u32 }
pub static LA_3165: Modelo = Modelo {
    ids: [0x3165, 0x3166], nombre: "Dual Band Wireless-AC 3165", tipo: c"WiFi Intel 3165", archivo: "iwlwifi-7265D-29.ucode", version: "29",
    huella: [
        0xc5, 0x2b, 0xca, 0xa0, 0x59, 0x5f, 0x64, 0xd5, 0xfb, 0x32, 0xb7, 0xdb, 0x3d, 0xd4, 0xb8, 0x32,
        0xea, 0x7b, 0xf7, 0x8f, 0x10, 0x37, 0xbc, 0xaf, 0xc1, 0x9d, 0x9c, 0x0f, 0x5c, 0x5c, 0x61, 0x7e,
    ],
    revision: 0x210,
};
pub fn de(fabricante: u16, aparato: u16) -> Option<&'static Modelo> { (fabricante == 0x8086 && LA_3165.ids.contains(&aparato)).then_some(&LA_3165) }
/// Las colas: la de órdenes, la de buscar redes y la de las tramas.
pub const COLA_ORDENES: usize = 0;
pub const COLA_BUSCAR: usize = 1;
pub const COLA_TRAMAS: usize = 5;
/// Los nodos: el punto de acceso y el que usa el programa para buscar.
pub const NODO_AP: u8 = 0;
pub const NODO_BUSCAR: u8 = 1;
/// Las salidas del aire por las que va cada cola.
pub const SALIDA_NORMAL: u8 = 1;
pub const SALIDA_BUSCAR: u8 = 5;
pub const SALIDA_ORDENES: u8 = 7;
const NADIE: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Haz { Pon = 1, Cambia = 2, Quita = 3 }

/// Una orden que se va escribiendo.
pub struct Orden<const N: usize> { b: [u8; N], n: usize }
impl<const N: usize> Orden<N> {
    fn nueva() -> Self { Orden { b: [0; N], n: 0 } }
    fn b(mut self, d: &[u8]) -> Self {
        self.b[self.n..self.n + d.len()].copy_from_slice(d);
        self.n += d.len();
        self
    }
    fn u8(self, v: u8) -> Self { self.b(&[v]) }
    fn u16(self, v: u16) -> Self { self.b(&v.to_le_bytes()) }
    fn u32(self, v: u32) -> Self { self.b(&v.to_le_bytes()) }
    fn u64(self, v: u64) -> Self { self.b(&v.to_le_bytes()) }
    /// Sigue en `n`; lo que hay en medio, a cero.
    fn en(mut self, n: usize) -> Self {
        debug_assert!(n >= self.n);
        self.n = n;
        self
    }
    /// Entera: lo que falta, a cero.
    fn fin(self) -> [u8; N] { self.b }
}

pub fn bluetooth() -> [u8; 8] { Orden::nueva().u32(3).u32(1 << 4).fin() }
pub fn antenas(tx: u8) -> [u8; 4] { (tx as u32).to_le_bytes() }
/// Qué radio es y qué se calibra (lo dice el archivo de Intel).
pub fn radio(cual: u32, (sigue, salta): (u32, u32)) -> [u8; 12] { Orden::nueva().u32(cual).u32(sigue).u32(salta).fin() }
/// Leer un trozo de la memoria de la tarjeta.
pub fn memoria(seccion: u16, desde: u16, cuanto: u16) -> [u8; 8] { Orden::nueva().u8(0).u8(0).u16(seccion).u16(desde).u16(cuanto).fin() }
/// Lo que contesta: los datos a partir de `desde`.
pub fn memoria_leida(r: &[u8], desde: u16) -> Option<&[u8]> {
    let (en, n, estado) = (u16_de(r, 0)?, u16_de(r, 2)? as usize, u16_de(r, 6)?);
    if en != desde || estado != 0 { None } else { r.get(8..8 + n) }
}
/// Lo que espera la tarjeta antes de avisar de lo que ha llegado: con red (`true`) o sin ella.
pub fn almacen(red: bool) -> [u8; 92] {
    let mut o = Orden::<92>::nueva().u32(if red { 1 } else { 3 }).u32(4096).u32(if red { 4096 } else { 8192 });
    for _ in 0..10 {
        o = o.u32(1_000_000);
    }
    for k in 0..5 {
        let (viejo, quieto) = match (red, k) { (false, _) => (400, 160), (true, 2) => (10016, 2016), (true, _) => (2016, 320) };
        o = o.u32(viejo).u32(quieto);
    }
    o.fin()
}
/// En qué cola se reciben las órdenes.
pub fn colas() -> [u8; 4] { (COLA_ORDENES as u32).to_le_bytes() }
/// Pone en marcha una cola para un nodo.
pub fn cola(q: usize, nodo: u8, salida: u8, clase: u8) -> [u8; 12] {
    Orden::nueva().u8(0).u8(nodo).u8(clase).u8(q as u8).u8(1).u8(0).u8(salida).u8(64).fin()
}
/// Un canal de 2,4 GHz, de 20 MHz.
pub fn canal(haz: Haz, id: u8, canal: u8, tx: u8, rx: u8) -> [u8; 36] {
    Orden::nueva().u32(id as u32).u32(haz as u32).u32(0).u32(0).u8(1).u8(canal).u8(0).u8(0)
        .u32(tx as u32).u32((rx as u32) << 1 | 1 << 10 | 1 << 12).fin()
}
pub fn sin_freno() -> [u8; 4] { [0; 4] }
pub fn latencia() -> [u8; 32] { Orden::nueva().u32(1).fin() }
pub fn temperatura() -> [u8; 20] { [0; 20] }
/// Siempre despierta: la tarjeta se mira por sondeo, y dormida contesta tarde.
pub fn ahorro() -> [u8; 4] { [0; 4] }
/// En qué país está (`ZZ`: el que diga la propia tarjeta).
pub fn pais(p: [u8; 2]) -> [u8; 28] { Orden::nueva().u16((p[0] as u16) << 8 | p[1] as u16).u8(0x10).fin() }
/// Lo que contesta: el país y las banderas de los canales 1 a 14, como en la memoria.
pub fn pais_dicho(r: &[u8]) -> Option<([u8; 2], [u8; 15])> {
    let (p, n) = (u16_de(r, 4)?, u32_de(r, 12)? as usize);
    if n < 14 || r.len() < 16 + 14 * 4 {
        return None;
    }
    let mut c = [0; 15];
    for k in 0..14 {
        c[k + 1] = u32_de(r, 16 + k * 4)? as u8;
    }
    Some((p.to_be_bytes(), c))
}
/// Que pasen todos los faros.
pub fn faros() -> [u8; 44] { [0; 44] }
pub fn para_todos(ap: [u8; 6]) -> [u8; 12] { Orden::nueva().u8(1).u8(0).u8(0).u8(1).b(&ap).fin() }

/// Lo que dice el último faro del punto de acceso, que hace falta para entrar en su ritmo.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Ritmo {
    /// El reloj de la tarjeta al recibirlo y el del punto de acceso.
    pub llego: u32,
    pub marca: u64,
    /// Cada cuántos faros hay aviso de tramas para todos, y cuántos faltan (`cada` 0: no se sabe).
    pub cada: u8,
    pub faltan: u8,
    /// Hay equipos muy antiguos cerca: hay que avisar antes de mandar rápido.
    pub antiguos: bool,
}
pub fn ritmo(t: &[u8], llego: u32) -> Option<Ritmo> {
    let mut r = Ritmo { llego, marca: u64::from_le_bytes(t.get(24..32)?.try_into().ok()?), ..Default::default() };
    let mut p = 36;
    while let (Some(&id), Some(&n)) = (t.get(p), t.get(p + 1)) {
        let Some(e) = t.get(p + 2..p + 2 + n as usize) else { break };
        match id {
            5 if n >= 2 => (r.faltan, r.cada) = (e[0], e[1]),
            42 if n >= 1 => r.antiguos = e[0] & 2 != 0,
            _ => {}
        }
        p += 2 + n as usize;
    }
    Some(r)
}
/// Con qué velocidades se acusa recibo: las obligadas y las que la norma pide por debajo de ellas.
fn de_acuse(obligadas: u16) -> (u32, u32) {
    let (mut lentas, mut rapidas) = (obligadas as u32 & 0xf, obligadas as u32 >> 4 & 0xff);
    if lentas != 0 {
        lentas |= (1 << lentas.trailing_zeros()) - 1;
    }
    if rapidas != 0 {
        let menor = rapidas.trailing_zeros();
        rapidas |= if menor > 4 { 1 << 4 } else { 0 } | if menor > 2 { 1 << 2 } else { 0 };
    }
    (lentas | 1, rapidas | 1)
}
/// La red: quién es cada uno y, ya dentro (`dentro`: el número de asociación y el ritmo), cuándo despertar.
pub fn red(haz: Haz, mia: [u8; 6], r: &Red, antiguos: bool, dentro: Option<(u16, Ritmo)>) -> [u8; 148] {
    let (lentas, rapidas) = de_acuse(r.obligadas);
    let dentro = dentro.filter(|(aid, i)| *aid != 0 && i.cada != 0 && r.intervalo != 0);
    let mut o = Orden::<148>::nueva().u32(0).u32(haz as u32).u32(5).u32(0).b(&mia).en(24).b(&r.bssid).en(32)
        .u32(lentas).u32(rapidas).u32(if antiguos { 1 << 3 } else { 0 })
        .u32(if r.capacidad & 1 << 5 != 0 { 1 << 5 } else { 0 }).u32(if r.capacidad & 1 << 10 != 0 { 1 << 4 } else { 0 })
        .u32(1 << 2 | 1 << 6).u32(0); // lo que va para todos y los faros: la estación los necesita para saber que la red sigue ahí
    // las cuatro clases de tráfico, por su salida: de fondo, normal, vídeo y voz
    for (k, (min, max, espera, seguido)) in [(15, 1023, 7, 0), (15, 1023, 3, 0), (7, 15, 2, 94 * 32), (3, 7, 2, 47 * 32)].into_iter().enumerate() {
        o = o.u16(min).u16(max).u8(espera).u8(1 << k).u16(seguido);
    }
    o = o.en(100);
    if let Some((aid, i)) = dentro {
        let (entre, avisos) = (r.intervalo as u32, r.intervalo as u32 * i.cada as u32);
        let falta = (i.faltan as u32 * entre).wrapping_mul(1024); // lo dice un faro: puede ser cualquier cosa
        o = o.u32(1).u32(i.llego.wrapping_add(falta)).u64(i.marca.wrapping_add(falta as u64)).u32(entre).u32(u32::MAX / entre)
            .u32(avisos).u32(u32::MAX / avisos).u32(10).u32(aid as u32).u32(i.llego);
    }
    o.fin()
}
/// Une la red a su canal.
pub fn enlace(haz: Haz) -> [u8; 24] { Orden::nueva().u32(0).u32(haz as u32).u32(0).u32(NADIE).u32(NADIE).u32(0).fin() }
/// El reparto del aire: todo para la red, o nada.
pub fn reparto(todo: bool) -> [u8; 48] {
    let mut o = Orden::<48>::nueva().u32(0).u32(if todo { 128 } else { 0 }).u32(0);
    for _ in 0..3 {
        o = o.u32(NADIE).u32(0).u32(0);
    }
    o.fin()
}
/// Con quién se habla. `cambia`: ya estaba, y se le ponen otra vez sus colas.
pub fn nodo(ap: [u8; 6], cambia: bool) -> [u8; 44] {
    let o = Orden::<44>::nueva().u8(cambia as u8).u8(0).u16(0xffff).u32(0);
    let o = if cambia { o } else { o.b(&ap) };
    o.en(16).u8(NODO_AP).u8(if cambia { 1 << 7 | 1 << 1 } else { 0 }).en(20).u32(0).u32(3 << 26 | 3 << 28).en(40).u32(1 << COLA_TRAMAS).fin()
}
/// El nodo con el que el programa busca redes.
pub fn nodo_buscar() -> [u8; 44] { Orden::nueva().u16(0).u16(0xffff).u32(4).en(16).u8(NODO_BUSCAR).en(40).u32(1 << COLA_BUSCAR).fin() }
/// Que el punto de acceso deje (o vuelva) a tener tramas pendientes: se tiran las que haya.
pub fn nodo_desagua(si: bool) -> [u8; 44] {
    Orden::nueva().u8(1).en(16).u8(NODO_AP).en(20).u32(if si { 1 << 12 } else { 0 }).u32(1 << 12).fin()
}
pub fn quita_nodo() -> [u8; 4] { [NODO_AP, 0, 0, 0] }
pub fn vacia() -> [u8; 8] { Orden::nueva().u32(NODO_AP as u32).u16(0xffff).fin() }
/// Si la orden de un nodo ha salido bien.
pub fn nodo_bien(r: &[u8]) -> bool { r.first() == Some(&1) }
/// Quedarse en el canal un rato, para entrar en la red (en milésimas de 1,024 s).
pub fn turno(dura: u32, espera: u32) -> [u8; 36] {
    Orden::nueva().u32(0).u32(Haz::Pon as u32).u32(0).u32(0).u32(espera).u32(0).u32(1).u32(dura).u8(1).u8(0).u16(1 | 1 << 1 | 1 << 11).fin()
}
pub fn quita_turno(cual: u32) -> [u8; 36] { Orden::nueva().u32(0).u32(Haz::Quita as u32).u32(cual).fin() }
/// El número del turno concedido.
pub fn turno_dado(r: &[u8]) -> Option<u32> { if u32_de(r, 0)? == 0 { u32_de(r, 8) } else { None } }
/// Un aviso de turno: (cuál, si empieza, si acaba).
pub fn aviso_turno(r: &[u8]) -> Option<(u32, bool, bool)> {
    let que = u32_de(r, 16)?;
    Some((u32_de(r, 8)?, que & 1 != 0, que & 2 != 0))
}
/// Las velocidades que se prueban, de la primera a la última.
pub fn velocidades(lista: &[u8], antiguos: bool) -> [u8; 88] {
    let mut o = Orden::<88>::nueva().u8(NODO_AP).en(4).u8(antiguos as u8).u8(0).u8(1).u8(3).en(12).u16(4000).u8(3).u8(0x3f).en(20);
    let ultima = lista.last().copied().unwrap_or(2);
    for k in 0..16 {
        o = o.b(&velocidad(lista.get(k).copied().unwrap_or(ultima), 1));
    }
    o.fin()
}
/// La lista para una red según cómo se oye, solo con las que ella entiende. Siempre acaba en la más lenta que entienda.
pub fn lista_de(senal: i8, tasas: u16, o: &mut [u8; 12]) -> usize {
    let tope = match senal { -60.. => 108, -70.. => 72, -80.. => 36, _ => 22 };
    let mut n = 0;
    for v in [108, 96, 72, 48, 36, 24, 18, 12, 22, 11, 4, 2] {
        let bit = VELOCIDADES.iter().position(|&x| x == v).map_or(0, |k| 1u16 << k);
        if v <= tope && (tasas == 0 || tasas & bit != 0) {
            o[n] = v;
            n += 1;
        }
    }
    if n == 0 {
        (o[0], n) = (2, 1);
    }
    n
}
/// La más lenta de las que exige el punto de acceso a todos (o, si no lo dice, de las que entiende).
pub fn la_lenta(r: &Red) -> u8 {
    let de = |t: u16| [2, 4, 11, 12, 22, 24, 48, 18, 36, 72, 96, 108].into_iter().find(|v| VELOCIDADES.iter().position(|x| x == v).is_some_and(|k| t >> k & 1 != 0));
    de(r.obligadas).or(de(r.tasas)).unwrap_or(2)
}
pub fn ahorro_red(r: &Red, cada: u8) -> [u8; 40] {
    let vivo = (3 * cada.max(1) as u64 * r.intervalo as u64 * 1024 / 1000).clamp(25_000, 60_000_000).div_ceil(1000);
    Orden::nueva().u32(0).u16(0).u16(vivo as u16).fin()
}
/// Cuántos canales caben en la orden de buscar (lo dice el archivo) y lo que mide.
pub const CANALES_BUSCA: usize = 40;
pub const LARGO_BUSCA: usize = 764 + CANALES_BUSCA * 12 + 528;
/// Buscar redes escuchando (sin preguntar). `dentro`: con una red puesta, se vuelve a ella entre canal y canal.
pub fn busca(o: &mut [u8; LARGO_BUSCA], canales: &[Canal], tx: u8, rx: u8, pregunta: &[u8], dentro: bool) {
    o.fill(0);
    let mut pon = |i: usize, b: &[u8]| o[i..i + b.len()].copy_from_slice(b);
    let canales = &canales[..canales.len().min(CANALES_BUSCA)];
    let fuera = if dentro { 120u32 } else { 0 };
    pon(4, &[canales.len() as u8, 10, 110, 44, 90]);
    pon(10, &((rx as u16) << 1 | (rx as u16) << 4 | (rx as u16) << 7 | 1).to_le_bytes());
    pon(12, &(1u32 | 1 << 1 | 1 << 3 | 1 << 7).to_le_bytes());
    pon(16, &fuera.to_le_bytes());
    pon(20, &fuera.to_le_bytes());
    pon(24, &1u32.to_le_bytes());
    pon(28, &(1u32 << 2 | 1 << 6).to_le_bytes());
    for k in 0..2 {
        let i = 32 + k * 12;
        pon(i, &(1u32 << 13 | 1 << 12).to_le_bytes());
        pon(i + 4, &velocidad(12, 1 << tx.trailing_zeros().min(2)));
        pon(i + 8, &[NODO_BUSCAR]);
    }
    pon(736, &2u32.to_le_bytes());
    pon(740, &1u32.to_le_bytes());
    pon(748, &[0, 0, 1, 1]);
    pon(756, &[0, 0, 1, 0, 0, 0, 1, 0]);
    for (k, c) in canales.iter().enumerate() {
        let i = 764 + k * 12;
        pon(i, &(1u32 << 28).to_le_bytes());
        pon(i + 4, &[c.n, 0, 1, 0]);
    }
    // la pregunta, por si acaso: dónde están en ella la cabecera (con el nombre vacío) y las velocidades
    let i = 764 + CANALES_BUSCA * 12;
    let n = pregunta.len().min(512);
    pon(i, &[0, 0, 26, 0, 26, 0, n.saturating_sub(26) as u8, 0]);
    pon(i + 12, &(n as u16).to_le_bytes());
    pon(i + 16, &pregunta[..n]);
}

/// Lo que va delante de cada trama que se manda. `donde`: su propia dirección (el programa apunta ahí los intentos).
/// `fija`: a qué velocidad (0: por la lista del nodo); las de entrar en la red y las claves, a la más lenta.
pub struct Envio { pub largo: u16, pub gestion: bool, pub asociar: bool, pub relleno: bool, pub donde: u32, pub antiguos: bool, pub fija: u8 }
pub const LARGO_ENVIO: usize = 56;
impl Envio {
    pub fn bytes(&self) -> [u8; LARGO_ENVIO] {
        let b = 1 << 3 | 1 << 12 | 1 << 13 | if self.relleno { 1 << 20 } else { 0 } | if self.fija != 0 { 0 } else { 1 << 4 }
            | if self.antiguos && !self.gestion { 1 } else { 0 };
        let v = if self.fija != 0 { velocidad(self.fija, 1) } else { [0; 4] };
        Orden::nueva().u16(self.largo).u16(if self.relleno { 1 << 13 } else { 0 }).u32(b).en(12).b(&v).u8(NODO_AP).en(40)
            .u32(u32::MAX).u32(self.donde).u8(0).u8(3).u8(if self.gestion { 3 } else { 15 }).u8(if self.gestion { 8 } else { 0 })
            .u16(if !self.gestion { 0 } else if self.asociar { 3 } else { 2 }).fin()
    }
}
/// Una trama mandada: (si llegó, hasta qué sitio de la cola está todo hecho).
pub fn enviada(d: &[u8]) -> Option<(bool, u8)> {
    if *d.first()? != 1 {
        return None;
    }
    let e = *d.get(36)?;
    Some((e == 1 || e == 2, u32_de(d, 40)? as u8))
}

fn u16_de(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?)) }
fn u32_de(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }

/// El aviso de vida: (si ha arrancado bien, dónde apunta sus fallos, dónde está el planificador de las colas).
pub fn viva(d: &[u8]) -> Option<(bool, u32, u32)> { Some((u16_de(d, 0)? == 0xcafe, u32_de(d, 20)?, u32_de(d, 40)?)) }
/// Cómo ha llegado la trama siguiente: (canal, señal, reloj de la tarjeta).
pub fn fisica(d: &[u8]) -> Option<(u8, i8, u32)> {
    let e = u32_de(d, 28)?;
    let mejor = (0..3).map(|k| (e >> (k * 8)) as u8).filter(|&x| x != 0).min().unwrap_or(127);
    Some((u16_de(d, 22)? as u8, -(mejor.min(127) as i16) as i8, u32_de(d, 4)?))
}
/// La trama y si ha llegado entera.
pub fn trama(d: &[u8]) -> Option<(&[u8], bool)> {
    let n = u16_de(d, 0)? as usize;
    Some((d.get(4..4 + n)?, u32_de(d, 4 + n)? & 3 == 3))
}

/// El archivo de Intel de esta serie: cada programa son varios trozos, con el sitio de la tarjeta al que va cada uno.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Trozo { pub destino: u32, pub desde: usize, pub largo: usize }
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Programa { pub trozos: [Trozo; 8], pub n: usize, pub calibra: (u32, u32) }
impl Programa {
    pub fn trozos(&self) -> &[Trozo] { &self.trozos[..self.n] }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Archivo {
    pub inicio: Programa,
    pub normal: Programa,
    pub radio: u32,
    pub rasgos: u32,
    puede: [u32; 4],
    sabe: [u32; 4],
    pub canales: u32,
}
/// Lo que sabe hacer el programa (los números son de Intel).
pub const PUEDE_PAIS: u32 = 1;
pub const PUEDE_BUSCA_NUEVA: u32 = 2;
pub const PUEDE_COLAS: u32 = 12;
pub const PUEDE_PAIS_3: u32 = 73;
pub const PUEDE_TEMPERATURA: u32 = 74;
impl Archivo {
    pub fn puede(&self, k: u32) -> bool { self.puede.get(k as usize / 32).is_some_and(|w| w >> (k % 32) & 1 != 0) }
    fn sabe(&self, k: u32) -> bool { self.sabe.get(k as usize / 32).is_some_and(|w| w >> (k % 32) & 1 != 0) }
    pub fn antenas(&self) -> (u8, u8) { ((self.radio >> 16 & 0xf) as u8, (self.radio >> 20 & 0xf) as u8) }
}
/// Separan en el archivo los trozos de cada procesador: desde aquí, lo demás no es de este.
const SEPARA: [u32; 2] = [0xffff_cccc, 0xaaaa_bbbb];
pub fn archivo(b: &[u8]) -> Result<Archivo, &'static str> {
    if b.len() < 88 || b[..4] != [0; 4] || b[4..8] != *b"IWL\n" {
        return Err("el archivo del programa de la tarjeta no es de Intel");
    }
    let mut a = Archivo::default();
    let mut acabado = [false; 2];
    let mut p = 88;
    while p + 8 <= b.len() {
        let (tipo, n) = (u32_de(b, p).unwrap_or(0), u32_de(b, p + 4).unwrap_or(0) as usize);
        p += 8;
        let d = b.get(p..).and_then(|r| r.get(..n)).ok_or("el archivo del programa de la tarjeta está cortado")?;
        let w = |k: usize| u32_de(d, k * 4).unwrap_or(0);
        match tipo {
            18 if n >= 4 => a.rasgos = w(0),
            19 | 20 if n > 4 => {
                let cual = (tipo == 20) as usize;
                let g = if cual == 1 { &mut a.inicio } else { &mut a.normal };
                acabado[cual] |= SEPARA.contains(&w(0));
                if !acabado[cual] {
                    *g.trozos.get_mut(g.n).ok_or("el programa de la tarjeta tiene demasiados trozos")? = Trozo { destino: w(0), desde: p + 4, largo: n - 4 };
                    g.n += 1;
                }
            }
            22 if n == 12 && w(0) == 0 => a.normal.calibra = (w(1), w(2)),
            22 if n == 12 && w(0) == 1 => a.inicio.calibra = (w(1), w(2)),
            23 if n == 4 => a.radio = w(0),
            29 | 30 if n == 8 => {
                let v = if tipo == 30 { &mut a.puede } else { &mut a.sabe };
                if let Some(x) = v.get_mut(w(0) as usize) {
                    *x = w(1);
                }
            }
            31 if n == 4 => a.canales = w(0),
            _ => {}
        }
        p += n.div_ceil(4) * 4;
    }
    if a.inicio.n == 0 || a.normal.n == 0 || a.radio == 0 {
        return Err("al archivo del programa de la tarjeta le faltan partes");
    }
    // las órdenes de aquí arriba son las de este programa: con otro que las quiera de otra forma, mejor no hablar
    if a.canales as usize != CANALES_BUSCA || a.puede(PUEDE_BUSCA_NUEVA) || !a.puede(PUEDE_COLAS) || a.sabe(30) || a.rasgos & 1 << 4 == 0 {
        return Err("el programa de la tarjeta habla de otra manera que el que se esperaba");
    }
    Ok(a)
}

/// Lo que se saca de la memoria de la tarjeta.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Memoria { pub mac: [u8; 6], pub tx: u8, pub rx: u8, pub canales: [u8; 15] }
/// `hw` y `sw`: el principio de las secciones 0 y 1.
pub fn lee_memoria(hw: &[u8], sw: &[u8]) -> Option<Memoria> {
    let m = hw.get(42..48)?;
    let radio = u16_de(sw, 2)?;
    let mut r = Memoria { mac: [m[1], m[0], m[3], m[2], m[5], m[4]], tx: (radio >> 8 & 0xf) as u8, rx: (radio >> 12) as u8, canales: [0; 15] };
    for k in 0..14 {
        r.canales[k + 1] = u16_de(sw, 64 + k * 2)? as u8;
    }
    let vale = r.mac[0] & 1 == 0 && r.mac != [0; 6];
    vale.then_some(r)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const YO: [u8; 6] = [2, 1, 1, 1, 1, 1];
    fn w(b: &[u8], i: usize) -> u32 { u32_de(b, i).unwrap() }
    fn una() -> Red { Red { bssid: [2, 9, 9, 9, 9, 9], canal: 6, intervalo: 100, capacidad: 0x0431, obligadas: 0b1111, tasas: 0xfff, ..Default::default() } }
    /// Los sitios, contra los de las estructuras de OpenBSD (calculados con su cabecera y un compilador de C).
    #[test]
    fn sitios() {
        let r = red(Haz::Cambia, YO, &una(), true, Some((5, Ritmo { llego: 1000, marca: 77, cada: 3, faltan: 2, antiguos: true })));
        assert_eq!((w(&r, 4), w(&r, 8), &r[16..22], &r[24..30]), (2, 5, &YO[..], &[2, 9, 9, 9, 9, 9][..]));
        assert_eq!((w(&r, 32), w(&r, 36), w(&r, 40), w(&r, 44), w(&r, 48), w(&r, 52)), (0xf, 1, 8, 1 << 5, 1 << 4, 1 << 2 | 1 << 6));
        assert_eq!(r[60..68], [15, 0, 255, 3, 7, 1, 0, 0]); // la salida 0 es la de fondo
        assert_eq!(r[68..76], [15, 0, 255, 3, 3, 2, 0, 0]);
        let falta = 2 * 100 * 1024;
        assert_eq!((w(&r, 100), w(&r, 104), w(&r, 108), w(&r, 116), w(&r, 120)), (1, 1000 + falta, 77 + falta, 100, u32::MAX / 100));
        assert_eq!((w(&r, 124), w(&r, 132), w(&r, 136), w(&r, 140)), (300, 10, 5, 1000));
        // sin saber el ritmo, como si aún no se hubiera entrado: que pasen los faros
        let s = red(Haz::Pon, YO, &una(), false, Some((5, Ritmo::default())));
        assert_eq!((w(&s, 52), w(&s, 100)), (1 << 2 | 1 << 6, 0));
        let n = nodo([7; 6], false);
        assert_eq!((n[0], &n[8..14], n[16], w(&n, 24), w(&n, 40)), (0, &[7; 6][..], 0, 0xf << 26, 1 << 5));
        let n = nodo([7; 6], true);
        assert_eq!((n[0], &n[8..14], n[17]), (1, &[0; 6][..], 0x82));
        assert_eq!((nodo_buscar()[16], w(&nodo_buscar(), 4), w(&nodo_buscar(), 40)), (1, 4, 2));
        let t = turno(600, 50);
        assert_eq!((w(&t, 4), w(&t, 8), w(&t, 16), w(&t, 24), w(&t, 28), t[32], t[34], t[35]), (1, 0, 50, 1, 600, 1, 3, 8));
        let c = canal(Haz::Cambia, 0, 11, 1, 1);
        assert_eq!((&c[16..20], w(&c, 20), w(&c, 24)), (&[1, 11, 0, 0][..], 1, 2 | 1 << 10 | 1 << 12));
        let v = velocidades(&[108, 2], false);
        assert_eq!((v[6], v[14], v[15], &v[20..24], &v[24..28], &v[80..84], w(&v, 84)), (1, 3, 0x3f, &[3, 0x40, 0, 0][..], &[10, 0x42, 0, 0][..], &[10, 0x42, 0, 0][..], 0));
        let e = Envio { largo: 30, gestion: true, asociar: true, relleno: false, donde: 0x1234, antiguos: true, fija: 2 }.bytes();
        assert_eq!((e[0], w(&e, 4), &e[12..16], w(&e, 40), w(&e, 44), e[50], e[51], e[52]), (30, 0x3008, &[10, 0x42, 0, 0][..], u32::MAX, 0x1234, 3, 8, 3));
        let e = Envio { largo: 99, gestion: false, asociar: false, relleno: false, donde: 0, antiguos: false, fija: 0 }.bytes();
        assert_eq!((w(&e, 4), w(&e, 12), e[50], e[51], e[52]), (0x3018, 0, 15, 0, 0));
        assert_eq!((almacen(true)[0], w(&almacen(true), 52 + 16), w(&almacen(false), 8)), (1, 10016, 8192));
        assert_eq!((cola(5, 0, 1, 0)[..8]).to_vec(), [0, 0, 0, 5, 1, 0, 1, 64]);
        assert_eq!(pais(*b"ZZ")[..4], [b'Z', b'Z', 0x10, 0]);
        assert_eq!(w(&ahorro_red(&una(), 3), 4), 25 << 16);
    }
    #[test]
    fn buscar() {
        let mut b = [0u8; LARGO_BUSCA];
        let mut p = [0u8; 64];
        let n = crate::tramas::pregunta(YO, &mut p);
        busca(&mut b, &[Canal { n: 1, preguntar: true }, Canal { n: 13, preguntar: false }], 1, 1, &p[..n], false);
        assert_eq!((b[4], b[10], b[11], w(&b, 12), w(&b, 24), w(&b, 28)), (2, 0x93, 0, 0x8b, 1, 0x44));
        assert_eq!((w(&b, 32), b[40], b[52], w(&b, 736), w(&b, 740)), (0x3000, 1, 1, 2, 1));
        assert_eq!((&b[748..752], b[758], b[762]), (&[0, 0, 1, 1][..], 1, 1));
        assert_eq!((w(&b, 776), b[780], b[782]), (1 << 28, 13, 1));
        let q = 764 + 480;
        assert_eq!((&b[q..q + 8], &b[q + 16..q + 16 + n]), (&[0, 0, 26, 0, 26, 0, n as u8 - 26, 0][..], &p[..n]));
        assert_eq!(b[q + 16 + 24..q + 16 + 27], [0, 0, 1]); // el nombre vacío y, detrás, las velocidades
    }
    #[test]
    fn acuses() {
        assert_eq!(de_acuse(0), (1, 1));
        assert_eq!(de_acuse(0b1000), (0xf, 1)); // solo 11 obligada: también 5,5, 2 y 1
        assert_eq!(de_acuse(1 << 8), (1, 1 << 4 | 1 << 2 | 1)); // solo 24
        assert_eq!(de_acuse(1 << 11), (1, 1 << 7 | 1 << 4 | 1 << 2 | 1)); // solo 54
    }
    #[test]
    fn listas() {
        let mut o = [0; 12];
        let n = lista_de(-50, 0xfff, &mut o);
        assert_eq!((n, o[0], o[11]), (12, 108, 2));
        let n = lista_de(-75, 0xfff, &mut o);
        assert_eq!((o[0], o[n - 1]), (36, 2));
        let n = lista_de(-90, 0xff0, &mut o); // un punto de acceso sin las lentas
        assert_eq!(o[..n], [18, 12]);
        let n = lista_de(-90, 1 << 11, &mut o);
        assert_eq!(o[..n], [2]);
        assert_eq!(la_lenta(&una()), 2);
        assert_eq!(la_lenta(&Red { obligadas: 1 << 4 | 1 << 6, ..una() }), 12); // sin las de 802.11b
        assert_eq!(la_lenta(&Red { obligadas: 0, tasas: 0, ..una() }), 2);
    }
    #[test]
    fn respuestas() {
        let mut f = [0u8; 68];
        f[4] = 9;
        f[22] = 11;
        f[28..31].copy_from_slice(&[0, 61, 70]);
        assert_eq!(fisica(&f), Some((11, -61, 9)));
        f[28..31].fill(0);
        assert_eq!(fisica(&f).unwrap().1, -127);
        assert_eq!(fisica(&f[..20]), None);
        assert_eq!(trama(&[2, 0, 0, 0, 7, 8, 3, 0, 0, 0]), Some((&[7, 8][..], true)));
        assert_eq!(trama(&[2, 0, 0, 0, 7, 8, 1, 0, 0, 0]), Some((&[7, 8][..], false)));
        assert_eq!(trama(&[200, 0, 0, 0, 7, 8, 1, 0]), None);
        let mut e = [0u8; 44];
        (e[0], e[36], e[40], e[41]) = (1, 1, 0x34, 0x12);
        assert_eq!(enviada(&e), Some((true, 0x34)));
        e[36] = 0x83;
        assert_eq!(enviada(&e), Some((false, 0x34)));
        assert_eq!(memoria_leida(&[0, 1, 2, 0, 0, 0, 0, 0, 5, 6], 256), Some(&[5, 6][..]));
        assert_eq!(memoria_leida(&[0, 1, 2, 0, 0, 0, 1, 0, 5, 6], 256), None);
        let mut faro = [0u8; 48];
        faro[24] = 3;
        faro[36..42].copy_from_slice(&[5, 4, 1, 3, 0, 0]);
        faro[42..45].copy_from_slice(&[42, 1, 2]);
        assert_eq!(ritmo(&faro, 8), Some(Ritmo { llego: 8, marca: 3, cada: 3, faltan: 1, antiguos: true }));
    }
    #[test]
    fn de_la_memoria() {
        let (mut hw, mut sw) = ([0u8; 64], [0u8; 128]);
        hw[42..48].copy_from_slice(&[0x22, 0x00, 0x44, 0x33, 0x66, 0x55]);
        sw[2..4].copy_from_slice(&0x1100u16.to_le_bytes());
        sw[64] = 9;
        sw[64 + 26] = 0;
        let m = lee_memoria(&hw, &sw).unwrap();
        assert_eq!((m.mac, m.tx, m.rx, m.canales[1], m.canales[14]), ([0, 0x22, 0x33, 0x44, 0x55, 0x66], 1, 1, 9, 0));
        assert_eq!(lee_memoria(&[0; 64], &sw), None);
        assert_eq!(lee_memoria(&hw[..44], &sw), None);
    }
    /// El archivo de Intel de verdad, si se dice en qué carpeta está (no va en el proyecto).
    #[test]
    fn el_de_intel() {
        assert!(archivo(&[0; 100]).is_err());
        let Ok(d) = std::env::var("RU_FIRMWARES") else { return };
        let Ok(b) = std::fs::read(std::format!("{d}/iwlwifi-7265D-29.ucode")) else { return };
        let a = archivo(&b).unwrap();
        assert_eq!(a.normal.trozos().iter().map(|t| (t.destino, t.largo)).collect::<std::vec::Vec<_>>(), [(0x80_0000, 98304), (0, 196608), (0x4_0000, 69268)]);
        assert_eq!(a.inicio.trozos().iter().map(|t| t.largo).collect::<std::vec::Vec<_>>(), [98304, 196608, 27856]);
        assert_eq!((a.radio, a.antenas(), a.normal.calibra, a.inicio.calibra), (0x0033_0018, (3, 3), (0x008c_15fb, 0x9133), (0x008c_15fb, 0)));
        assert!(a.puede(PUEDE_PAIS) && a.puede(PUEDE_PAIS_3) && a.puede(PUEDE_TEMPERATURA));
        assert!(archivo(&b[..5000]).is_err());
    }
}
