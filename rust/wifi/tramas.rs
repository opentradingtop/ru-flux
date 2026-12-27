//! Las tramas 802.11 que hacen falta para ser una estación: leer los faros de los puntos de acceso (qué redes hay), pedir
//! entrar (autenticación y asociación), salir, y pasar los datos de Ethernet a 802.11 y al revés.

pub const DIFUSION: [u8; 6] = [0xff; 6];
/// Lo que se pone delante de los datos: LLC/SNAP y el tipo de Ethernet.
const SNAP: [u8; 6] = [0xaa, 0xaa, 0x03, 0, 0, 0];
pub const EAPOL: u16 = 0x888e;
/// Las velocidades que se ofrecen (en medios megabits): las de 802.11b y las de 802.11g.
const TASAS: [u8; 8] = [2, 4, 11, 22, 12, 18, 24, 36];
const TASAS_MAS: [u8; 4] = [48, 72, 96, 108];
/// Todas, por el orden en que [`Red`] las apunta.
pub const VELOCIDADES: [u8; 12] = [2, 4, 11, 22, 12, 18, 24, 36, 48, 72, 96, 108];

/// Tipos de trama de gestión.
pub mod gestion {
    pub const ASOCIA: u8 = 0;
    pub const ASOCIADA: u8 = 1;
    pub const PREGUNTA: u8 = 4;
    pub const RESPUESTA: u8 = 5;
    pub const FARO: u8 = 8;
    pub const DESASOCIA: u8 = 10;
    pub const AUTENTICA: u8 = 11;
    pub const DESAUTENTICA: u8 = 12;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Seguridad {
    #[default]
    Abierta,
    Wep,
    Wpa,
    Wpa2,
    Wpa3,
    Empresa,
}
impl Seguridad {
    pub fn nombre(self) -> &'static str {
        match self {
            Seguridad::Abierta => "abierta",
            Seguridad::Wep => "WEP",
            Seguridad::Wpa => "WPA",
            Seguridad::Wpa2 => "WPA2",
            Seguridad::Wpa3 => "WPA3",
            Seguridad::Empresa => "WPA2 empresa",
        }
    }
}

/// Una red que se ha visto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Red {
    pub nombre: [u8; 32],
    pub largo: u8,
    pub bssid: [u8; 6],
    pub canal: u8,
    /// En dBm.
    pub senal: i8,
    pub seguridad: Seguridad,
    /// Se puede entrar con lo que hay aquí (abierta, o WPA2 con contraseña y AES).
    pub sirve: bool,
    /// Por qué no, si no sirve.
    pub pega: &'static str,
    pub intervalo: u16,
    pub marca: u64,
    pub capacidad: u16,
    pub visto: u64,
    /// El elemento RSN tal como lo anuncia: el saludo comprueba que el punto de acceso dice lo mismo.
    pub rsn: [u8; 48],
    pub rsn_n: u8,
    /// Las dos letras del país en el que dice estar (802.11d), o ceros.
    pub pais: [u8; 2],
    /// Las velocidades que entiende el punto de acceso y las que exige a todos: un bit cada una ([`VELOCIDADES`]).
    pub tasas: u16,
    pub obligadas: u16,
}
impl Default for Red {
    fn default() -> Red {
        Red {
            nombre: [0; 32], largo: 0, bssid: [0; 6], canal: 0, senal: -127, seguridad: Seguridad::Abierta, sirve: false, pega: "",
            intervalo: 100, marca: 0, capacidad: 0, visto: 0, rsn: [0; 48], rsn_n: 0, pais: [0; 2],
            tasas: 0, obligadas: 0,
        }
    }
}
impl Red {
    pub fn nombre(&self) -> &[u8] { &self.nombre[..self.largo as usize] }
    pub fn rsn(&self) -> &[u8] { &self.rsn[..self.rsn_n as usize] }
    pub fn cifrada(&self) -> bool { self.seguridad != Seguridad::Abierta }
}

/// La cabecera de una trama: (tipo, subtipo, a1, a2, a3, largo de la cabecera).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cabecera { pub tipo: u8, pub subtipo: u8, pub a1: [u8; 6], pub a2: [u8; 6], pub a3: [u8; 6], pub largo: usize, pub protegida: bool, pub ds: u8 }
pub fn cabecera(t: &[u8]) -> Option<Cabecera> {
    if t.len() < 24 {
        return None;
    }
    let tipo = (t[0] >> 2) & 3;
    let largo = if tipo == 2 { crate::cifra::cabecera_datos(t) } else { 24 };
    if t.len() < largo {
        return None;
    }
    let dir = |i: usize| -> [u8; 6] { t[i..i + 6].try_into().unwrap_or([0; 6]) };
    Some(Cabecera { tipo, subtipo: t[0] >> 4, a1: dir(4), a2: dir(10), a3: dir(16), largo, protegida: t[1] & 0x40 != 0, ds: t[1] & 3 })
}

fn sufijo(s: &[u8]) -> Option<u8> { (s.len() == 4 && s[..3] == [0x00, 0x0f, 0xac]).then_some(s[3]) }
/// Lee el elemento RSN: (grupo, pares sirve, contraseña, SAE, empresa, protección obligatoria).
fn rsn(e: &[u8]) -> Option<(u8, bool, bool, bool, bool, bool)> {
    if e.len() < 8 || e[0..2] != [1, 0] {
        return None;
    }
    let grupo = sufijo(&e[2..6])?;
    let mut p = 6;
    let n = u16::from_le_bytes([*e.get(p)?, *e.get(p + 1)?]) as usize;
    p += 2;
    let mut ccmp = false;
    for i in 0..n {
        ccmp |= sufijo(e.get(p + i * 4..p + i * 4 + 4)?) == Some(4);
    }
    p += n * 4;
    let (mut psk, mut sae, mut emp) = (false, false, false);
    if let (Some(a), Some(b)) = (e.get(p), e.get(p + 1)) {
        let n = u16::from_le_bytes([*a, *b]) as usize;
        p += 2;
        for i in 0..n {
            match sufijo(e.get(p + i * 4..p + i * 4 + 4)?) {
                Some(2) => psk = true,
                Some(8) => sae = true,
                Some(1) | Some(5) => emp = true,
                _ => {}
            }
        }
        p += n * 4;
    }
    let mfpr = e.get(p).is_some_and(|c| c & 0x40 != 0);
    Some((grupo, ccmp, psk, sae, emp, mfpr))
}

/// Lee un faro o una respuesta a una pregunta. `canal` y `senal`, los de la radio al recibirla.
pub fn faro(t: &[u8], canal: u8, senal: i8, ahora: u64) -> Option<Red> {
    let c = cabecera(t)?;
    if c.tipo != 0 || (c.subtipo != gestion::FARO && c.subtipo != gestion::RESPUESTA) || t.len() < 36 {
        return None;
    }
    let mut r = Red { bssid: c.a3, canal, senal, visto: ahora, ..Default::default() };
    r.marca = u64::from_le_bytes(t[24..32].try_into().ok()?);
    r.intervalo = u16::from_le_bytes([t[32], t[33]]);
    r.capacidad = u16::from_le_bytes([t[34], t[35]]);
    let mut seg: Option<(u8, bool, bool, bool, bool, bool)> = None;
    let mut wpa1 = false;
    let mut p = 36;
    while p + 2 <= t.len() {
        let (id, n) = (t[p], t[p + 1] as usize);
        let Some(e) = t.get(p + 2..p + 2 + n) else { break };
        match id {
            0 if n <= 32 => {
                r.nombre[..n].copy_from_slice(e);
                r.largo = n as u8;
            }
            1 | 50 => {
                for &b in e {
                    let bit = VELOCIDADES.iter().position(|&v| v == b & 0x7f).map_or(0, |k| 1 << k);
                    r.tasas |= bit;
                    r.obligadas |= if b & 0x80 != 0 { bit } else { 0 };
                }
            }
            3 if n == 1 => r.canal = e[0],
            7 if n >= 3 && e[..2].iter().all(u8::is_ascii_uppercase) => r.pais = [e[0], e[1]],
            48 => {
                seg = rsn(e);
                if n + 2 <= r.rsn.len() {
                    r.rsn[..n + 2].copy_from_slice(&t[p..p + 2 + n]);
                    r.rsn_n = (n + 2) as u8;
                }
            }
            221 if n >= 4 && e[..4] == [0x00, 0x50, 0xf2, 1] => wpa1 = true,
            _ => {}
        }
        p += 2 + n;
    }
    // las redes escondidas mandan el nombre vacío o lleno de ceros
    if r.nombre().iter().all(|&b| b == 0) {
        r.largo = 0;
    }
    (r.seguridad, r.sirve, r.pega) = match seg {
        _ if r.capacidad & 0x10 == 0 => (Seguridad::Abierta, true, ""),
        Some((grupo, ccmp, psk, sae, emp, mfpr)) => {
            let s = if psk { Seguridad::Wpa2 } else if sae { Seguridad::Wpa3 } else if emp { Seguridad::Empresa } else { Seguridad::Wpa2 };
            if !psk {
                (s, false, if sae { "solo WPA3: todavía no" } else { "red de empresa: todavía no" })
            } else if !ccmp {
                (s, false, "WPA2 con TKIP: todavía no")
            } else if grupo != 4 {
                (s, false, "WPA2 mixta (TKIP para todos): todavía no")
            } else if mfpr {
                (s, false, "pide tramas de gestión protegidas: todavía no")
            } else {
                (s, true, "")
            }
        }
        None if wpa1 => (Seguridad::Wpa, false, "WPA antigua: todavía no"),
        None => (Seguridad::Wep, false, "WEP: no es segura y no se admite"),
    };
    Some(r)
}

/// Las redes que se ven, de más señal a menos, sin repetir punto de acceso.
pub struct Lista { pub redes: [Red; 32], pub n: usize }
impl Default for Lista {
    fn default() -> Self { Lista { redes: [Red::default(); 32], n: 0 } }
}
impl Lista {
    pub fn apunta(&mut self, r: Red) {
        let lista = &mut self.redes[..self.n];
        if let Some(v) = lista.iter_mut().find(|v| v.bssid == r.bssid) {
            // la señal va suavizada, y el nombre no se pierde si una respuesta lo trae y el faro no
            let largo = if r.largo == 0 { v.largo } else { r.largo };
            let nombre = if r.largo == 0 { v.nombre } else { r.nombre };
            let senal = ((v.senal as i16 + r.senal as i16) / 2) as i8;
            let pais = if r.pais == [0; 2] { v.pais } else { r.pais };
            *v = Red { largo, nombre, senal, pais, ..r };
        } else if self.n < self.redes.len() {
            self.redes[self.n] = r;
            self.n += 1;
        } else if let Some(peor) = self.redes.iter_mut().min_by_key(|v| v.senal) && peor.senal < r.senal {
            *peor = r;
        }
        self.redes[..self.n].sort_unstable_by(|a, b| b.senal.cmp(&a.senal));
    }
    /// Olvida lo que no se ha visto en `ms`.
    pub fn limpia(&mut self, ahora: u64, ms: u64) {
        let mut j = 0;
        for i in 0..self.n {
            if ahora.saturating_sub(self.redes[i].visto) <= ms {
                self.redes[j] = self.redes[i];
                j += 1;
            }
        }
        self.n = j;
    }
    pub fn todas(&self) -> &[Red] { &self.redes[..self.n] }
    /// El país que más equipos dicen, cuántos lo dicen y cuántos dicen alguno. Las redes de un mismo equipo (dos bandas, la de
    /// invitados) cuentan una vez: sus direcciones solo cambian en el último byte o en el bit de "puesta a mano" del primero.
    pub fn pais(&self) -> ([u8; 2], u8, u8) {
        let equipo = |r: &Red| [r.bssid[0] & !2, r.bssid[1], r.bssid[2], r.bssid[3], r.bssid[4]];
        let dicen = |k: usize| {
            let r = &self.redes[k];
            r.pais != [0; 2] && !self.redes[..k].iter().any(|o| o.pais == r.pais && equipo(o) == equipo(r))
        };
        let (mut mejor, mut total) = (([0; 2], 0), 0);
        for i in (0..self.n).filter(|&i| dicen(i)) {
            total += 1;
            let votos = (0..self.n).filter(|&k| self.redes[k].pais == self.redes[i].pais && dicen(k)).count() as u8;
            if votos > mejor.1 {
                mejor = (self.redes[i].pais, votos);
            }
        }
        (mejor.0, mejor.1, total)
    }
    /// El mejor punto de acceso con ese nombre.
    pub fn busca(&self, nombre: &[u8]) -> Option<Red> { self.todas().iter().find(|r| r.nombre() == nombre).copied() }
}

fn gestion(o: &mut [u8], subtipo: u8, a1: [u8; 6], mia: [u8; 6], a3: [u8; 6]) -> usize {
    o[..24].fill(0);
    o[0] = subtipo << 4;
    o[4..10].copy_from_slice(&a1);
    o[10..16].copy_from_slice(&mia);
    o[16..22].copy_from_slice(&a3);
    24
}
fn elemento(o: &mut [u8], p: usize, id: u8, d: &[u8]) -> usize {
    o[p] = id;
    o[p + 1] = d.len() as u8;
    o[p + 2..p + 2 + d.len()].copy_from_slice(d);
    p + 2 + d.len()
}
/// El elemento RSN propio: AES para todo y contraseña.
pub const RSN_PROPIO: [u8; 22] = [48, 20, 1, 0, 0x00, 0x0f, 0xac, 4, 1, 0, 0x00, 0x0f, 0xac, 4, 1, 0, 0x00, 0x0f, 0xac, 2, 0, 0];
/// La pregunta que se manda al buscar (sin nombre de red: la tarjeta pone el de la red escondida si se busca una).
pub fn pregunta(mia: [u8; 6], o: &mut [u8]) -> usize {
    let mut p = gestion(o, gestion::PREGUNTA, DIFUSION, mia, DIFUSION);
    p = elemento(o, p, 0, &[]);
    p = elemento(o, p, 1, &TASAS);
    elemento(o, p, 50, &TASAS_MAS)
}
/// Pedir entrar (autenticación abierta, la única de WPA2 con contraseña).
pub fn autentica(mia: [u8; 6], ap: [u8; 6], o: &mut [u8]) -> usize {
    let p = gestion(o, gestion::AUTENTICA, ap, mia, ap);
    o[p..p + 6].copy_from_slice(&[0, 0, 1, 0, 0, 0]);
    p + 6
}
/// Pedir asociarse a la red.
pub fn asocia(mia: [u8; 6], r: &Red, o: &mut [u8]) -> usize {
    let mut p = gestion(o, gestion::ASOCIA, r.bssid, mia, r.bssid);
    // servicio de infraestructura, y lo que el punto de acceso ofrece de preámbulo y ranura cortos
    let cap = 1 | (r.capacidad & (1 << 5 | 1 << 10)) | if r.cifrada() { 1 << 4 } else { 0 };
    o[p..p + 4].copy_from_slice(&[cap as u8, (cap >> 8) as u8, 10, 0]);
    p += 4;
    p = elemento(o, p, 0, r.nombre());
    p = elemento(o, p, 1, &TASAS);
    p = elemento(o, p, 50, &TASAS_MAS);
    if r.cifrada() {
        o[p..p + 22].copy_from_slice(&RSN_PROPIO);
        p += 22;
    }
    p
}
pub fn desautentica(mia: [u8; 6], ap: [u8; 6], razon: u16, o: &mut [u8]) -> usize {
    let p = gestion(o, gestion::DESAUTENTICA, ap, mia, ap);
    o[p..p + 2].copy_from_slice(&razon.to_le_bytes());
    p + 2
}
/// Una trama sin datos: sirve para decir al punto de acceso que guarde lo que llegue (`me_voy`) o que ya puede mandarlo.
pub fn nula(mia: [u8; 6], ap: [u8; 6], me_voy: bool, o: &mut [u8]) -> usize {
    o[..24].fill(0);
    o[0] = 0x48;
    o[1] = 1 | if me_voy { 0x10 } else { 0 };
    o[4..10].copy_from_slice(&ap);
    o[10..16].copy_from_slice(&mia);
    o[16..22].copy_from_slice(&ap);
    24
}
/// La respuesta a la autenticación: el estado (0, bien) si es la segunda y abierta.
pub fn autenticada(t: &[u8]) -> Option<u16> {
    let b = t.get(24..30)?;
    (b[0..2] == [0, 0] && b[2..4] == [2, 0]).then(|| u16::from_le_bytes([b[4], b[5]]))
}
/// La respuesta a la asociación: (estado, número de asociación).
pub fn asociada(t: &[u8]) -> Option<(u16, u16)> {
    let b = t.get(24..30)?;
    Some((u16::from_le_bytes([b[2], b[3]]), u16::from_le_bytes([b[4], b[5]]) & 0x3fff))
}
/// La razón de una desautenticación o desasociación.
pub fn razon(t: &[u8]) -> u16 { t.get(24..26).map_or(0, |b| u16::from_le_bytes([b[0], b[1]])) }

/// Una trama de Ethernet a trama de datos hacia el punto de acceso. Si `cifrada`, deja 8 bytes para la cabecera CCMP tras la
/// 802.11 y 8 al final para la comprobación (los rellena `ccmp_cierra`). Da cuánto mide, o 0 si no es de Ethernet.
pub fn de_ethernet(e: &[u8], ap: [u8; 6], secuencia: u16, cifrada: bool, o: &mut [u8]) -> usize {
    if e.len() < 14 {
        return 0;
    }
    let datos = &e[14..];
    let extra = if cifrada { 16 } else { 0 };
    if o.len() < 24 + 8 + datos.len() + extra {
        return 0;
    }
    o[..24].fill(0);
    o[0] = 0x08;
    o[1] = 0x01 | if cifrada { 0x40 } else { 0 };
    o[4..10].copy_from_slice(&ap);
    o[10..16].copy_from_slice(&e[6..12]);
    o[16..22].copy_from_slice(&e[0..6]);
    o[22..24].copy_from_slice(&(secuencia << 4).to_le_bytes());
    let mut p = 24 + if cifrada { 8 } else { 0 };
    o[p..p + 6].copy_from_slice(&SNAP);
    o[p + 6..p + 8].copy_from_slice(&e[12..14]);
    p += 8;
    o[p..p + datos.len()].copy_from_slice(datos);
    p + datos.len() + if cifrada { 8 } else { 0 }
}
/// Los datos claros de una trama que viene del punto de acceso, a Ethernet: destino, origen, tipo y lo demás.
pub fn a_ethernet(c: &Cabecera, claro: &[u8], o: &mut [u8]) -> usize {
    if claro.len() < 8 || (claro[..6] != SNAP && claro[..6] != [0xaa, 0xaa, 0x03, 0, 0, 0xf8]) || o.len() < claro.len() + 6 {
        return 0;
    }
    // desde el punto de acceso: a1 es el destino y a3 quien lo manda
    let origen = if c.ds == 2 { c.a3 } else { c.a2 };
    o[..6].copy_from_slice(&c.a1);
    o[6..12].copy_from_slice(&origen);
    o[12..14].copy_from_slice(&claro[6..8]);
    o[14..14 + claro.len() - 8].copy_from_slice(&claro[8..]);
    claro.len() + 6
}
/// Si los datos claros son un mensaje EAPOL (las claves de WPA2), lo que va tras LLC/SNAP.
pub fn eapol(claro: &[u8]) -> Option<&[u8]> { (claro.len() > 8 && claro[..6] == SNAP && claro[6..8] == EAPOL.to_be_bytes()).then(|| &claro[8..]) }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn me_voy_y_vuelvo() {
        let mut o = [9u8; 40];
        // de la estación al punto de acceso, sin datos: el aviso de que se duerme va en el control de la trama
        assert_eq!(nula([1; 6], [2; 6], true, &mut o), 24);
        assert_eq!((o[0], o[1], &o[2..4], &o[4..10], &o[10..16], &o[16..22], &o[22..25]), (0x48, 0x11, &[0, 0][..], &[2; 6][..], &[1; 6][..], &[2; 6][..], &[0, 0, 9][..]));
        nula([1; 6], [2; 6], false, &mut o);
        assert_eq!(o[1], 0x01);
        // no es una trama de datos que haya que leer
        assert_eq!(cabecera(&o[..24]).map(|c| (c.tipo, c.subtipo)), Some((2, 4)));
    }
    fn faro_de_prueba(nombre: &[u8], seg: &[u8], privada: bool) -> std::vec::Vec<u8> {
        let mut t = std::vec![0x80, 0, 0, 0];
        t.extend_from_slice(&DIFUSION);
        t.extend_from_slice(&[0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);
        t.extend_from_slice(&[0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);
        t.extend_from_slice(&[0, 0]);
        t.extend_from_slice(&123456u64.to_le_bytes());
        t.extend_from_slice(&100u16.to_le_bytes());
        t.extend_from_slice(&(if privada { 0x0431u16 } else { 0x0401 }).to_le_bytes());
        t.push(0);
        t.push(nombre.len() as u8);
        t.extend_from_slice(nombre);
        t.extend_from_slice(&[3, 1, 6]);
        t.extend_from_slice(seg);
        t
    }
    #[test]
    fn faros() {
        let r = faro(&faro_de_prueba(b"Casa", &RSN_PROPIO, true), 0, -50, 7).unwrap();
        assert_eq!(r.nombre(), b"Casa");
        assert_eq!((r.canal, r.senal, r.intervalo, r.marca, r.visto), (6, -50, 100, 123456, 7));
        assert_eq!((r.seguridad, r.sirve), (Seguridad::Wpa2, true));
        // las velocidades: 1, 2, 5,5 y 11 obligadas (0x80), y 6, 54 y una que no es ninguna
        let r = faro(&faro_de_prueba(b"Casa", &[1, 5, 0x82, 0x84, 0x8b, 0x96, 12, 50, 2, 108, 0xff], false), 0, -50, 7).unwrap();
        assert_eq!((r.tasas, r.obligadas), (0x81f, 0xf));
        let abierta = faro(&faro_de_prueba(b"Bar", &[], false), 0, -70, 0).unwrap();
        assert_eq!((abierta.seguridad, abierta.sirve), (Seguridad::Abierta, true));
        let wep = faro(&faro_de_prueba(b"Viejo", &[], true), 0, -70, 0).unwrap();
        assert_eq!((wep.seguridad, wep.sirve), (Seguridad::Wep, false));
        let mut tkip = RSN_PROPIO;
        tkip[7] = 2;
        assert!(!faro(&faro_de_prueba(b"Mixta", &tkip, true), 0, -70, 0).unwrap().sirve);
        let mut sae = RSN_PROPIO;
        sae[19] = 8;
        assert_eq!(faro(&faro_de_prueba(b"Nueva", &sae, true), 0, -70, 0).unwrap().seguridad, Seguridad::Wpa3);
        let escondida = faro(&faro_de_prueba(&[0, 0, 0], &[], false), 0, -70, 0).unwrap();
        assert_eq!(escondida.largo, 0);
    }
    #[test]
    fn lista() {
        let mut l = Lista::default();
        let mut a = faro(&faro_de_prueba(b"A", &[], false), 0, -80, 1).unwrap();
        l.apunta(a);
        let mut b = a;
        b.bssid[5] = 1;
        b.senal = -40;
        l.apunta(b);
        assert_eq!(l.todas()[0].senal, -40);
        a.senal = -60;
        a.visto = 900;
        l.apunta(a);
        assert_eq!((l.n, l.todas()[1].senal), (2, -70));
        l.limpia(1000, 500);
        assert_eq!(l.n, 1);
        assert!(l.busca(b"A").is_some() && l.busca(b"B").is_none());
    }
    #[test]
    fn el_pais() {
        let con = |mac: [u8; 6], pais: &[u8]| {
            let mut t = faro_de_prueba(b"casa", &[], false);
            t[16..22].copy_from_slice(&mac);
            if !pais.is_empty() {
                t.extend([7, 6, pais[0], pais[1], b' ', 1, 13, 20]);
            }
            faro(&t, 6, -50, 1).unwrap()
        };
        let mut l = Lista::default();
        l.apunta(con([0, 1, 2, 3, 4, 5], b""));
        assert_eq!(l.pais(), ([0; 2], 0, 0));
        l.apunta(con([0, 1, 2, 3, 4, 5], b"ES"));
        // las otras redes del mismo equipo no votan otra vez
        l.apunta(con([0, 1, 2, 3, 4, 6], b"ES"));
        l.apunta(con([2, 1, 2, 3, 4, 7], b"ES"));
        assert_eq!(l.pais(), (*b"ES", 1, 1));
        l.apunta(con([9, 1, 2, 3, 4, 5], b"US"));
        l.apunta(con([8, 1, 2, 3, 4, 5], b"ES"));
        assert_eq!(l.pais(), (*b"ES", 2, 3));
        // ni lo que no son dos letras, ni se olvida si un faro no lo trae
        l.apunta(con([8, 1, 2, 3, 4, 5], b"\0\0"));
        assert_eq!(l.pais(), (*b"ES", 2, 3));
    }
    #[test]
    fn datos() {
        let mut e = std::vec![1, 2, 3, 4, 5, 6, 2, 0, 0, 0, 0, 9, 0x08, 0x00];
        e.extend_from_slice(b"hola");
        let mut t = [0u8; 100];
        let n = de_ethernet(&e, [7; 6], 5, false, &mut t);
        assert_eq!(n, 24 + 8 + 4);
        assert_eq!(&t[..2], &[0x08, 0x01]);
        // como si volviera del punto de acceso
        t[1] = 0x02;
        t[4..10].copy_from_slice(&[2, 0, 0, 0, 0, 9]);
        t[10..16].copy_from_slice(&[7; 6]);
        t[16..22].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
        let c = cabecera(&t[..n]).unwrap();
        let mut o = [0u8; 100];
        let m = a_ethernet(&c, &t[24..n], &mut o);
        assert_eq!(&o[..m], &[2, 0, 0, 0, 0, 9, 1, 2, 3, 4, 5, 6, 0x08, 0x00, b'h', b'o', b'l', b'a']);
        assert_eq!(de_ethernet(&e, [7; 6], 5, true, &mut t), 24 + 8 + 8 + 4 + 8);
    }
    #[test]
    fn gestion_y_respuestas() {
        let mut o = [0u8; 200];
        let r = faro(&faro_de_prueba(b"Casa", &RSN_PROPIO, true), 0, -50, 7).unwrap();
        let n = asocia([2; 6], &r, &mut o);
        assert_eq!(n, 24 + 4 + 6 + 10 + 6 + 22);
        assert_eq!(u16::from_le_bytes([o[24], o[25]]), 0x0431);
        let n = autentica([2; 6], r.bssid, &mut o);
        assert_eq!(&o[24..n], &[0, 0, 1, 0, 0, 0]);
        o[26] = 2;
        assert_eq!(autenticada(&o[..n]), Some(0));
        assert_eq!(pregunta([2; 6], &mut o), 24 + 2 + 10 + 6);
    }
}
