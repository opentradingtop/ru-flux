//! El saludo de WPA2 (802.11i): con la clave de la red, el punto de acceso y la estación se demuestran que la saben y sacan
//! las claves de la sesión sin decirla nunca. Cuatro mensajes para la clave propia y dos cada vez que cambia la de todos.

use crate::cifra::{desenvuelve, hmac_sha1, prf};
use crate::tramas::RSN_PROPIO;

/// Bits de "información de la clave".
const VERSION_AES: u16 = 2;
const PAR: u16 = 1 << 3;
const INSTALA: u16 = 1 << 6;
const ACUSE: u16 = 1 << 7;
const MIC: u16 = 1 << 8;
const SEGURA: u16 = 1 << 9;
const CIFRADOS: u16 = 1 << 12;
/// Lo fijo de un mensaje: cabecera 802.1X (4) y descriptor (95).
const FIJO: usize = 99;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallo {
    /// No es un mensaje de claves de WPA2 que se entienda.
    Raro,
    /// Repetido o viejo.
    Repetido,
    /// La comprobación no cuadra: casi siempre, contraseña equivocada.
    Contrasena,
    /// El punto de acceso dice cosas distintas en el faro y en el saludo.
    Distinto,
}

/// Lo que se saca del saludo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paso {
    /// Hay que mandar la respuesta (en `o`, de ese largo) y seguir esperando.
    Responde(usize),
    /// Hay que mandar la respuesta y después usar las claves: la propia y la de todos (con su número).
    Claves(usize, [u8; 16], [u8; 16], u8),
    /// Ha cambiado la clave de todos: respuesta, clave y número.
    Grupo(usize, [u8; 16], u8),
}

pub struct Saludo {
    pmk: [u8; 32],
    mia: [u8; 6],
    ap: [u8; 6],
    snonce: [u8; 32],
    anonce: [u8; 32],
    /// La clave de confirmación, la de cifrar claves y la de los datos.
    kck: [u8; 16],
    kek: [u8; 16],
    tk: [u8; 16],
    repeticion: Option<u64>,
    listo: bool,
}

/// Saca la clave de un mensaje: (información, repetición, nonce, datos).
fn lee(m: &[u8]) -> Option<(u16, u64, &[u8], &[u8])> {
    if m.len() < FIJO || m[1] != 3 || m[4] != 2 {
        return None;
    }
    let largo = u16::from_be_bytes([m[2], m[3]]) as usize;
    let datos = u16::from_be_bytes([m[97], m[98]]) as usize;
    if 4 + largo > m.len() || FIJO + datos > 4 + largo {
        return None;
    }
    let info = u16::from_be_bytes([m[5], m[6]]);
    if info & 7 != VERSION_AES {
        return None;
    }
    Some((info, u64::from_be_bytes(m[9..17].try_into().ok()?), &m[17..49], &m[FIJO..FIJO + datos]))
}
fn firma(kck: &[u8; 16], m: &[u8]) -> [u8; 16] {
    let mut c = [0u8; 1024];
    let n = m.len().min(c.len());
    c[..n].copy_from_slice(&m[..n]);
    c[81..97].fill(0);
    let h = hmac_sha1(kck, &[&c[..n]]);
    core::array::from_fn(|i| h[i])
}
/// Escribe un mensaje de la estación (el 2, el 4 o el del grupo) en `o` y lo firma.
fn escribe(info: u16, repeticion: u64, nonce: &[u8; 32], datos: &[u8], kck: &[u8; 16], o: &mut [u8]) -> usize {
    let n = FIJO + datos.len();
    o[..n].fill(0);
    o[0] = 1; // 802.1X-2001: el que mejor aceptan los puntos de acceso viejos
    o[1] = 3;
    o[2..4].copy_from_slice(&((n - 4) as u16).to_be_bytes());
    o[4] = 2;
    o[5..7].copy_from_slice(&(info | VERSION_AES | MIC).to_be_bytes());
    o[9..17].copy_from_slice(&repeticion.to_be_bytes());
    o[17..49].copy_from_slice(nonce);
    o[97..99].copy_from_slice(&(datos.len() as u16).to_be_bytes());
    o[FIJO..n].copy_from_slice(datos);
    let f = firma(kck, &o[..n]);
    o[81..97].copy_from_slice(&f);
    n
}
/// Busca la clave de todos entre los datos ya descifrados: (número, clave).
fn clave_de_grupo(d: &[u8]) -> Option<(u8, [u8; 16])> {
    let mut p = 0;
    while p + 2 <= d.len() {
        let (id, n) = (d[p], d[p + 1] as usize);
        if id == 0xdd && n == 0 {
            break; // relleno
        }
        let e = d.get(p + 2..p + 2 + n)?;
        if id == 0xdd && n >= 6 + 16 && e[..4] == [0x00, 0x0f, 0xac, 1] {
            return Some((e[4] & 3, e[6..22].try_into().ok()?));
        }
        p += 2 + n;
    }
    None
}
fn rsn_de(d: &[u8]) -> Option<&[u8]> {
    let mut p = 0;
    while p + 2 <= d.len() {
        let n = d[p + 1] as usize;
        let e = d.get(p..p + 2 + n)?;
        if d[p] == 48 {
            return Some(e);
        }
        p += 2 + n;
    }
    None
}

impl Saludo {
    /// `azar`: 32 bytes que nadie pueda adivinar. `rsn_ap`: el elemento RSN del faro, para comprobar que es el mismo.
    pub fn nuevo(pmk: [u8; 32], mia: [u8; 6], ap: [u8; 6], azar: [u8; 32]) -> Saludo {
        Saludo { pmk, mia, ap, snonce: azar, anonce: [0; 32], kck: [0; 16], kek: [0; 16], tk: [0; 16], repeticion: None, listo: false }
    }
    pub fn listo(&self) -> bool { self.listo }
    fn nueva_repeticion(&mut self, r: u64) -> Result<(), Fallo> {
        if self.repeticion.is_some_and(|v| r <= v) {
            return Err(Fallo::Repetido);
        }
        Ok(())
    }
    fn claves(&mut self) {
        let mut datos = [0u8; 76];
        let (a, b) = if self.mia < self.ap { (self.mia, self.ap) } else { (self.ap, self.mia) };
        datos[..6].copy_from_slice(&a);
        datos[6..12].copy_from_slice(&b);
        let (x, y) = if self.snonce < self.anonce { (self.snonce, self.anonce) } else { (self.anonce, self.snonce) };
        datos[12..44].copy_from_slice(&x);
        datos[44..76].copy_from_slice(&y);
        let mut ptk = [0u8; 48];
        prf(&self.pmk, b"Pairwise key expansion", &datos, &mut ptk);
        self.kck.copy_from_slice(&ptk[..16]);
        self.kek.copy_from_slice(&ptk[16..32]);
        self.tk.copy_from_slice(&ptk[32..48]);
    }
    /// Un mensaje EAPOL que llega del punto de acceso (lo que va tras LLC/SNAP). La respuesta queda en `o`.
    pub fn recibe(&mut self, m: &[u8], rsn_ap: &[u8], o: &mut [u8]) -> Result<Paso, Fallo> {
        let (info, rep, nonce, datos) = lee(m).ok_or(Fallo::Raro)?;
        if info & ACUSE == 0 {
            return Err(Fallo::Raro);
        }
        if info & PAR != 0 && info & MIC == 0 {
            // mensaje 1: el nonce del punto de acceso
            self.nueva_repeticion(rep)?;
            self.anonce.copy_from_slice(nonce);
            self.claves();
            self.repeticion = Some(rep);
            let n = escribe(PAR, rep, &self.snonce.clone(), &RSN_PROPIO, &self.kck.clone(), o);
            return Ok(Paso::Responde(n));
        }
        if info & MIC == 0 || self.repeticion.is_none() {
            return Err(Fallo::Raro);
        }
        self.nueva_repeticion(rep)?;
        let f = firma(&self.kck, &m[..(4 + u16::from_be_bytes([m[2], m[3]]) as usize)]);
        if f[..] != m[81..97] {
            return Err(Fallo::Contrasena);
        }
        if info & CIFRADOS == 0 || datos.len() < 24 || !datos.len().is_multiple_of(8) || datos.len() > 900 {
            return Err(Fallo::Raro);
        }
        let mut claro = [0u8; 900];
        let claro = &mut claro[..datos.len() - 8];
        if !desenvuelve(&self.kek, datos, claro) {
            return Err(Fallo::Raro);
        }
        self.repeticion = Some(rep);
        let (id, gtk) = clave_de_grupo(claro).ok_or(Fallo::Raro)?;
        if info & PAR != 0 {
            // mensaje 3: el mismo nonce, el mismo RSN que en el faro, y la clave de todos
            if nonce != self.anonce || info & INSTALA == 0 {
                return Err(Fallo::Raro);
            }
            if !rsn_ap.is_empty() && rsn_de(claro).is_none_or(|e| e != rsn_ap) {
                return Err(Fallo::Distinto);
            }
            let n = escribe(PAR | SEGURA, rep, &[0; 32], &[], &self.kck.clone(), o);
            self.listo = true;
            return Ok(Paso::Claves(n, self.tk, gtk, id));
        }
        // la clave de todos ha cambiado
        if !self.listo {
            return Err(Fallo::Raro);
        }
        let n = escribe(SEGURA, rep, &[0; 32], &[], &self.kck.clone(), o);
        Ok(Paso::Grupo(n, gtk, id))
    }
}

/// El lado del punto de acceso, sin memoria dinámica: lo usa el aire de mentira con el que se prueba el WiFi en QEMU
/// (`simulada.rs`). Manda los mensajes 1 y 3 y comprueba el 2 y el 4.
pub struct Autenticador { pmk: [u8; 32], mac: [u8; 6], sta: [u8; 6], anonce: [u8; 32], rep: u64, kck: [u8; 16], kek: [u8; 16], pub tk: [u8; 16], pub gtk: [u8; 16] }
impl Autenticador {
    pub fn nuevo(pmk: [u8; 32], mac: [u8; 6], sta: [u8; 6], anonce: [u8; 32], gtk: [u8; 16]) -> Autenticador {
        Autenticador { pmk, mac, sta, anonce, rep: 1, kck: [0; 16], kek: [0; 16], tk: [0; 16], gtk }
    }
    fn mensaje(&self, info: u16, nonce: &[u8; 32], datos: &[u8], firmar: bool, o: &mut [u8]) -> usize {
        let n = FIJO + datos.len();
        o[..n].fill(0);
        o[0] = 2;
        o[1] = 3;
        o[2..4].copy_from_slice(&((n - 4) as u16).to_be_bytes());
        o[4] = 2;
        o[5..7].copy_from_slice(&(info | VERSION_AES | ACUSE | if firmar { MIC } else { 0 }).to_be_bytes());
        o[7..9].copy_from_slice(&16u16.to_be_bytes());
        o[9..17].copy_from_slice(&self.rep.to_be_bytes());
        o[17..49].copy_from_slice(nonce);
        o[97..99].copy_from_slice(&(datos.len() as u16).to_be_bytes());
        o[FIJO..n].copy_from_slice(datos);
        if firmar {
            let f = firma(&self.kck, &o[..n]);
            o[81..97].copy_from_slice(&f);
        }
        n
    }
    /// El mensaje 1, en `o` (99 bytes).
    pub fn uno(&self, o: &mut [u8]) -> usize { self.mensaje(PAR, &self.anonce, &[], false, o) }
    /// Recibe el mensaje 2 y deja el 3 en `o` (160 bytes bastan). `None`: la estación no sabe la contraseña.
    pub fn tres(&mut self, dos: &[u8], o: &mut [u8]) -> Option<usize> {
        let (info, _, snonce, _) = lee(dos)?;
        if info & (PAR | MIC) != PAR | MIC {
            return None;
        }
        let mut s = Saludo::nuevo(self.pmk, self.sta, self.mac, snonce.try_into().ok()?);
        s.anonce = self.anonce;
        s.claves();
        (self.kck, self.kek, self.tk) = (s.kck, s.kek, s.tk);
        if firma(&self.kck, dos)[..] != dos[81..97] {
            return None;
        }
        self.rep += 1;
        // los datos cifrados: el RSN propio y la clave de todos (número 1), rellenos hasta múltiplo de 8
        let mut claro = [0u8; 48];
        claro[..22].copy_from_slice(&RSN_PROPIO);
        claro[22..30].copy_from_slice(&[0xdd, 22, 0x00, 0x0f, 0xac, 1, 1, 0]);
        claro[30..46].copy_from_slice(&self.gtk);
        claro[46] = 0xdd;
        let mut c = [0u8; 56];
        crate::cifra::envuelve(&self.kek, &claro, &mut c);
        let anonce = self.anonce;
        Some(self.mensaje(PAR | INSTALA | SEGURA | CIFRADOS, &anonce, &c, true, o))
    }
    /// El mensaje 4 (o cualquiera de la estación) está bien firmado.
    pub fn comprueba(&self, m: &[u8]) -> bool { lee(m).is_some() && m.len() >= 97 && firma(&self.kck, m)[..] == m[81..97] }
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    use crate::cifra::{clave_de_red, envuelve};
    /// Un punto de acceso de mentira: manda los mensajes 1 y 3 y comprueba los de la estación.
    pub struct Ap { pub pmk: [u8; 32], pub mac: [u8; 6], pub sta: [u8; 6], pub anonce: [u8; 32], pub rep: u64, pub kck: [u8; 16], pub kek: [u8; 16], pub tk: [u8; 16], pub gtk: [u8; 16] }
    impl Ap {
        pub fn nuevo(contrasena: &[u8], red: &[u8], mac: [u8; 6], sta: [u8; 6]) -> Ap {
            Ap { pmk: clave_de_red(contrasena, red), mac, sta, anonce: [0x55; 32], rep: 1, kck: [0; 16], kek: [0; 16], tk: [0; 16], gtk: [0x77; 16] }
        }
        fn mensaje(&self, info: u16, nonce: &[u8; 32], datos: &[u8], firmar: bool) -> std::vec::Vec<u8> {
            let mut m = std::vec![0u8; FIJO + datos.len()];
            m[0] = 2;
            m[1] = 3;
            let n = m.len() - 4;
            m[2..4].copy_from_slice(&(n as u16).to_be_bytes());
            m[4] = 2;
            m[5..7].copy_from_slice(&(info | VERSION_AES | ACUSE | if firmar { MIC } else { 0 }).to_be_bytes());
            m[7..9].copy_from_slice(&16u16.to_be_bytes());
            m[9..17].copy_from_slice(&self.rep.to_be_bytes());
            m[17..49].copy_from_slice(nonce);
            m[97..99].copy_from_slice(&(datos.len() as u16).to_be_bytes());
            m[FIJO..].copy_from_slice(datos);
            if firmar {
                let f = firma(&self.kck, &m);
                m[81..97].copy_from_slice(&f);
            }
            m
        }
        pub fn uno(&self) -> std::vec::Vec<u8> { self.mensaje(PAR, &self.anonce, &[], false) }
        fn datos_cifrados(&self, con_rsn: bool) -> std::vec::Vec<u8> {
            let mut claro = std::vec![];
            if con_rsn {
                claro.extend_from_slice(&RSN_PROPIO);
            }
            claro.extend_from_slice(&[0xdd, 22, 0x00, 0x0f, 0xac, 1, 1, 0]);
            claro.extend_from_slice(&self.gtk);
            claro.push(0xdd);
            while claro.len() % 8 != 0 {
                claro.push(0);
            }
            let mut c = std::vec![0u8; claro.len() + 8];
            envuelve(&self.kek, &claro, &mut c);
            c
        }
        /// Recibe el mensaje 2 y da el 3.
        pub fn tres(&mut self, dos: &[u8]) -> Option<std::vec::Vec<u8>> {
            let (info, _, snonce, datos) = lee(dos)?;
            assert_eq!(datos, &RSN_PROPIO);
            assert_eq!(info & (PAR | MIC), PAR | MIC);
            let mut s = Saludo::nuevo(self.pmk, self.sta, self.mac, snonce.try_into().unwrap());
            s.anonce = self.anonce;
            s.claves();
            (self.kck, self.kek, self.tk) = (s.kck, s.kek, s.tk);
            if firma(&self.kck, dos)[..] != dos[81..97] {
                return None; // contraseña equivocada
            }
            self.rep += 1;
            let d = self.datos_cifrados(true);
            Some(self.mensaje(PAR | INSTALA | SEGURA | CIFRADOS, &self.anonce.clone(), &d, true))
        }
        pub fn comprueba(&self, m: &[u8]) -> bool { lee(m).is_some() && firma(&self.kck, m)[..] == m[81..97] }
        pub fn grupo(&mut self, gtk: [u8; 16]) -> std::vec::Vec<u8> {
            self.gtk = gtk;
            self.rep += 1;
            let d = self.datos_cifrados(false);
            self.mensaje(SEGURA | CIFRADOS, &[0; 32], &d, true)
        }
    }
    #[test]
    fn cuatro_pasos() {
        let (mia, ap_mac) = ([2, 0, 0, 0, 0, 1], [0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);
        let mut ap = Ap::nuevo(b"contrasena-larga", b"Casa", ap_mac, mia);
        let mut s = Saludo::nuevo(clave_de_red(b"contrasena-larga", b"Casa"), mia, ap_mac, [0x33; 32]);
        let mut o = [0u8; 600];
        let Ok(Paso::Responde(n)) = s.recibe(&ap.uno(), &RSN_PROPIO, &mut o) else { panic!() };
        let tres = ap.tres(&o[..n]).expect("el punto de acceso acepta el mensaje 2");
        let Ok(Paso::Claves(n, tk, gtk, id)) = s.recibe(&tres, &RSN_PROPIO, &mut o) else { panic!() };
        assert!(ap.comprueba(&o[..n]));
        assert_eq!((tk, gtk, id), (ap.tk, ap.gtk, 1));
        assert!(s.listo());
        // repetir el 3 no vale
        assert_eq!(s.recibe(&tres, &RSN_PROPIO, &mut o), Err(Fallo::Repetido));
        // cambia la clave de todos
        let g = ap.grupo([0x99; 16]);
        let Ok(Paso::Grupo(n, gtk, _)) = s.recibe(&g, &RSN_PROPIO, &mut o) else { panic!() };
        assert!(ap.comprueba(&o[..n]));
        assert_eq!(gtk, [0x99; 16]);
    }
    #[test]
    fn autenticador() {
        let (mia, ap_mac) = ([2, 0, 0, 0, 0, 1], [0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);
        let mut ap = Autenticador::nuevo(clave_de_red(b"contrasena-larga", b"Casa"), ap_mac, mia, [0x44; 32], [0x77; 16]);
        let mut s = Saludo::nuevo(clave_de_red(b"contrasena-larga", b"Casa"), mia, ap_mac, [0x33; 32]);
        let (mut m, mut o) = ([0u8; 200], [0u8; 600]);
        let n = ap.uno(&mut m);
        let Ok(Paso::Responde(k)) = s.recibe(&m[..n], &RSN_PROPIO, &mut o) else { panic!() };
        let n = ap.tres(&o[..k], &mut m).expect("acepta el mensaje 2");
        let Ok(Paso::Claves(k, tk, gtk, id)) = s.recibe(&m[..n], &RSN_PROPIO, &mut o) else { panic!() };
        assert!(ap.comprueba(&o[..k]));
        assert_eq!((tk, gtk, id), (ap.tk, [0x77; 16], 1));
    }
    #[test]
    fn contrasena_mala() {
        let (mia, ap_mac) = ([2, 0, 0, 0, 0, 1], [0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);
        let mut ap = Ap::nuevo(b"la-buena-123", b"Casa", ap_mac, mia);
        let mut s = Saludo::nuevo(clave_de_red(b"la-mala-1234", b"Casa"), mia, ap_mac, [0x33; 32]);
        let mut o = [0u8; 600];
        let Ok(Paso::Responde(n)) = s.recibe(&ap.uno(), &RSN_PROPIO, &mut o) else { panic!() };
        assert!(ap.tres(&o[..n]).is_none());
    }
}
