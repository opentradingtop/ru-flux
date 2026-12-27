//! La estación: entrar en una red (autenticarse, asociarse y, si es WPA2, sacar las claves), mantenerse dentro y volver a
//! entrar si se pierde, y pasar los datos cifrando y descifrando con CCMP. No sabe nada de la tarjeta: lo que pide lo hace
//! quien la usa (`Radio`), y así se prueba entera en el Mac contra un punto de acceso de mentira.

use crate::cifra::{ccmp_abre, ccmp_cierra, pn_de};
use crate::tramas::{self, gestion, Cabecera, Lista, Red};
use crate::wpa::{self, Paso, Saludo};

/// Lo que la estación necesita de la tarjeta.
pub trait Radio {
    /// Milisegundos desde cualquier momento fijo.
    fn ahora(&self) -> u64;
    /// Manda una trama 802.11 ya hecha.
    fn manda(&mut self, t: &[u8]);
    /// Se pone en el canal del punto de acceso, para hablar con él antes de asociarse.
    fn sintoniza(&mut self, r: &Red);
    /// Ya está asociada, con este número.
    fn asociada(&mut self, r: &Red, aid: u16);
    /// Vuelve a escuchar sin red.
    fn suelta(&mut self);
}

/// El aviso de cuando no se llega ni a hablar con él.
pub const NO_CONTESTA: &str = "el punto de acceso no contesta";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado { Libre, Autenticando, Asociando, Claves, Conectada }
impl Estado {
    pub fn nombre(self) -> &'static str {
        match self {
            Estado::Libre => "sin conectar",
            Estado::Autenticando => "pidiendo entrar",
            Estado::Asociando => "asociándose",
            Estado::Claves => "comprobando la contraseña",
            Estado::Conectada => "conectada",
        }
    }
}

const ESPERA_RESPUESTA: u64 = 400;
const ESPERA_CLAVES: u64 = 6000;
const SIN_FAROS: u64 = 12000;
const REINTENTO: u64 = 4000;

pub struct Estacion {
    pub mac: [u8; 6],
    pub estado: Estado,
    pub red: Red,
    pub lista: Lista,
    /// La red a la que se quiere estar conectado, aunque ahora no lo esté, y su clave (si es WPA2).
    quiere: Option<(Red, Option<[u8; 32]>)>,
    saludo: Option<Saludo>,
    tk: Option<[u8; 16]>,
    gtk: [Option<[u8; 16]>; 4],
    pn: u64,
    pn_propio: Option<u64>,
    pn_grupo: [Option<u64>; 4],
    secuencia: u16,
    desde: u64,
    intentos: u8,
    unos: u8,
    pub aid: u16,
    pub ultimo_faro: u64,
    /// Lo último que ha pasado que haya que contar (por qué no se ha podido entrar, por qué se ha salido…).
    pub aviso: &'static str,
    pub cuenta_aviso: u32,
    azar: [u8; 32],
    trama: [u8; 1600],
}

fn multidifusion(a: &[u8; 6]) -> bool { a[0] & 1 != 0 }

impl Estacion {
    pub fn nueva(mac: [u8; 6], azar: [u8; 32]) -> Estacion {
        Estacion {
            mac, estado: Estado::Libre, red: Red::default(), lista: Lista::default(), quiere: None, saludo: None, tk: None, gtk: [None; 4],
            pn: 0, pn_propio: None, pn_grupo: [None; 4], secuencia: 0, desde: 0, intentos: 0, unos: 0, aid: 0, ultimo_faro: 0,
            aviso: "", cuenta_aviso: 0, azar, trama: [0; 1600],
        }
    }
    fn avisa(&mut self, a: &'static str) {
        self.aviso = a;
        self.cuenta_aviso += 1;
    }
    /// Lo que se quiere: a qué red, y si la hay.
    pub fn quiere(&self) -> Option<&Red> { self.quiere.as_ref().map(|q| &q.0) }
    /// Más azar para la próxima vez (el de la tarjeta, la hora…).
    pub fn remueve(&mut self, a: &[u8]) {
        let x = crate::cifra::hmac_sha1(&self.azar, &[a, &[1]]);
        let y = crate::cifra::hmac_sha1(&self.azar, &[a, &[2]]);
        self.azar[..20].copy_from_slice(&x);
        self.azar[20..].copy_from_slice(&y[..12]);
    }
    fn limpia_claves(&mut self) {
        (self.saludo, self.tk, self.gtk, self.pn_propio, self.pn_grupo, self.unos) = (None, None, [None; 4], None, [None; 4], 0);
    }
    /// Entrar en `red`. `pmk`: la clave de la red, si es WPA2.
    pub fn conecta(&mut self, red: Red, pmk: Option<[u8; 32]>, radio: &mut impl Radio) {
        if self.estado != Estado::Libre {
            self.sal(radio, false);
        }
        self.quiere = Some((red, pmk));
        self.aviso = ""; // lo que pasó con la red anterior ya no cuenta
        self.empieza(radio);
    }
    fn empieza(&mut self, radio: &mut impl Radio) {
        let Some((red, _)) = self.quiere else { return };
        self.limpia_claves();
        self.red = red;
        self.estado = Estado::Autenticando;
        radio.sintoniza(&red);
        // la espera cuenta desde que se pide: ponerse en el canal lleva lo suyo
        (self.desde, self.intentos) = (radio.ahora(), 1);
        let n = tramas::autentica(self.mac, red.bssid, &mut self.trama);
        radio.manda(&self.trama[..n]);
    }
    /// Salir de la red. `y_olvidar`: no volver a entrar solo.
    pub fn desconecta(&mut self, radio: &mut impl Radio) { self.sal(radio, true) }
    fn sal(&mut self, radio: &mut impl Radio, y_olvidar: bool) {
        if self.estado != Estado::Libre {
            let n = tramas::desautentica(self.mac, self.red.bssid, 3, &mut self.trama);
            radio.manda(&self.trama[..n]);
            radio.suelta();
        }
        self.estado = Estado::Libre;
        self.limpia_claves();
        if y_olvidar {
            self.quiere = None;
            self.aviso = "";
        }
    }
    fn pierde(&mut self, radio: &mut impl Radio, por: &'static str) {
        self.avisa(por);
        if self.estado != Estado::Libre {
            radio.suelta();
        }
        self.estado = Estado::Libre;
        self.limpia_claves();
        self.desde = radio.ahora();
    }
    fn falla(&mut self, radio: &mut impl Radio, por: &'static str) {
        self.pierde(radio, por);
        self.quiere = None;
    }
    /// Hay que llamarla a menudo (cada décima de segundo, por ejemplo): reintentos y esperas.
    pub fn tiempo(&mut self, radio: &mut impl Radio) {
        let t = radio.ahora();
        let pasado = t.saturating_sub(self.desde);
        match self.estado {
            Estado::Autenticando | Estado::Asociando if pasado > ESPERA_RESPUESTA => {
                if self.intentos >= 5 {
                    self.pierde(radio, NO_CONTESTA);
                    return;
                }
                self.intentos += 1;
                self.desde = t;
                let n = if self.estado == Estado::Autenticando {
                    tramas::autentica(self.mac, self.red.bssid, &mut self.trama)
                } else {
                    tramas::asocia(self.mac, &self.red, &mut self.trama)
                };
                radio.manda(&self.trama[..n]);
            }
            Estado::Claves if pasado > ESPERA_CLAVES => {
                if self.unos > 0 {
                    // el punto de acceso empieza el saludo pero no acepta la respuesta: la contraseña no es esa
                    self.falla(radio, "la contraseña no es correcta");
                } else {
                    self.pierde(radio, "el punto de acceso no manda las claves");
                }
            }
            Estado::Conectada if t.saturating_sub(self.ultimo_faro) > SIN_FAROS => self.pierde(radio, "se ha perdido la señal"),
            Estado::Libre if self.quiere.is_some() && pasado > REINTENTO => {
                // volver a entrar en la misma red, por el punto de acceso que mejor se oiga
                let (red, pmk) = self.quiere.unwrap();
                if let Some(mejor) = self.lista.busca(red.nombre()).filter(|r| r.sirve) {
                    self.quiere = Some((mejor, pmk));
                    self.empieza(radio);
                } else {
                    self.desde = t;
                }
            }
            _ => {}
        }
    }
    /// Una trama que llega. Si trae datos para el sistema, deja la trama de Ethernet en `o` y dice cuánto mide.
    pub fn recibe(&mut self, t: &mut [u8], canal: u8, senal: i8, radio: &mut impl Radio, o: &mut [u8]) -> usize {
        let Some(c) = tramas::cabecera(t) else { return 0 };
        match c.tipo {
            0 => {
                self.gestion(&c, t, canal, senal, radio);
                0
            }
            2 => self.datos(c, t, radio, o),
            _ => 0,
        }
    }
    fn gestion(&mut self, c: &Cabecera, t: &[u8], canal: u8, senal: i8, radio: &mut impl Radio) {
        let ahora = radio.ahora();
        if c.subtipo == gestion::FARO || c.subtipo == gestion::RESPUESTA {
            if let Some(r) = tramas::faro(t, canal, senal, ahora) {
                if self.estado != Estado::Libre && r.bssid == self.red.bssid {
                    self.ultimo_faro = ahora;
                    self.red.senal = r.senal;
                }
                self.lista.apunta(r);
            }
            return;
        }
        if c.a2 != self.red.bssid || (c.a1 != self.mac && !multidifusion(&c.a1)) || self.estado == Estado::Libre {
            return;
        }
        match c.subtipo {
            gestion::AUTENTICA if self.estado == Estado::Autenticando => match tramas::autenticada(t) {
                Some(0) => {
                    self.estado = Estado::Asociando;
                    (self.desde, self.intentos) = (ahora, 1);
                    let n = tramas::asocia(self.mac, &self.red, &mut self.trama);
                    radio.manda(&self.trama[..n]);
                }
                Some(_) => self.falla(radio, "el punto de acceso no deja entrar"),
                None => {}
            },
            gestion::ASOCIADA if self.estado == Estado::Asociando => match tramas::asociada(t) {
                Some((0, aid)) => {
                    self.aid = aid;
                    self.ultimo_faro = ahora;
                    radio.asociada(&self.red, aid);
                    if self.red.cifrada() {
                        self.estado = Estado::Claves;
                        self.desde = ahora;
                        let pmk = self.quiere.and_then(|q| q.1).unwrap_or([0; 32]);
                        self.saludo = Some(Saludo::nuevo(pmk, self.mac, self.red.bssid, self.azar));
                        self.remueve(&ahora.to_le_bytes());
                    } else {
                        self.estado = Estado::Conectada;
                        self.avisa("conectada");
                    }
                }
                Some((17, _)) => self.falla(radio, "el punto de acceso está lleno"),
                Some(_) => self.falla(radio, "el punto de acceso no acepta la asociación"),
                None => {}
            },
            gestion::DESAUTENTICA | gestion::DESASOCIA => {
                let por = match tramas::razon(t) {
                    2 | 6 | 7 => "el punto de acceso ha echado al equipo",
                    15 | 16 => "la contraseña no es correcta",
                    3 | 8 => "el punto de acceso se ha apagado o ha cambiado",
                    4 => "el punto de acceso ha echado al equipo por inactividad",
                    _ => "el punto de acceso ha cortado la conexión",
                };
                if self.estado == Estado::Claves && por == "la contraseña no es correcta" {
                    self.falla(radio, por);
                } else {
                    self.pierde(radio, por);
                }
            }
            _ => {}
        }
    }
    fn datos(&mut self, c: Cabecera, t: &mut [u8], radio: &mut impl Radio, o: &mut [u8]) -> usize {
        // solo lo que viene del punto de acceso hacia aquí o hacia todos, y no lo que mandó este mismo equipo
        if c.ds != 2 || c.a2 != self.red.bssid || (c.a1 != self.mac && !multidifusion(&c.a1)) || c.a3 == self.mac {
            return 0;
        }
        if !matches!(self.estado, Estado::Claves | Estado::Conectada) || t[0] & 0x40 != 0 {
            return 0; // sin datos (las tramas "nulas")
        }
        let h = c.largo;
        let claro: &[u8] = if c.protegida {
            if t.len() < h + 16 {
                return 0;
            }
            let id = (t[h + 3] >> 6) as usize;
            let grupo = multidifusion(&c.a1);
            let Some(k) = (if grupo { self.gtk[id] } else { self.tk }) else { return 0 };
            let pn = pn_de(&t[h..h + 8]);
            let ultimo = if grupo { self.pn_grupo[id] } else { self.pn_propio };
            if ultimo.is_some_and(|u| pn <= u) {
                return 0; // repetida
            }
            if ccmp_abre(&k, t).is_none() {
                return 0;
            }
            if grupo { self.pn_grupo[id] = Some(pn) } else { self.pn_propio = Some(pn) }
            let fin = t.len() - 8;
            &t[h + 8..fin]
        } else {
            &t[h..]
        };
        if c.protegida || !self.red.cifrada() {
            self.ultimo_faro = radio.ahora(); // el punto de acceso sigue ahí aunque no se oigan sus faros
        }
        if let Some(m) = tramas::eapol(claro) {
            let mut eapol = [0u8; 1024];
            let n = m.len().min(eapol.len());
            eapol[..n].copy_from_slice(&m[..n]);
            self.claves(&eapol[..n], radio);
            return 0;
        }
        // en una red cifrada, lo que llegue sin cifrar no se cree
        if self.estado != Estado::Conectada || (self.red.cifrada() && !c.protegida) {
            return 0;
        }
        tramas::a_ethernet(&c, claro, o)
    }
    fn claves(&mut self, m: &[u8], radio: &mut impl Radio) {
        let red = self.red;
        let Some(s) = self.saludo.as_mut() else { return };
        let mut o = [0u8; 256];
        match s.recibe(m, red.rsn(), &mut o) {
            Ok(Paso::Responde(n)) => {
                self.unos = self.unos.saturating_add(1);
                self.manda_eapol(&o[..n], radio);
            }
            Ok(Paso::Claves(n, tk, gtk, id)) => {
                self.manda_eapol(&o[..n], radio);
                self.tk = Some(tk);
                self.gtk[id as usize & 3] = Some(gtk);
                self.pn_grupo[id as usize & 3] = None;
                if self.estado != Estado::Conectada {
                    self.estado = Estado::Conectada;
                    self.avisa("conectada");
                }
            }
            Ok(Paso::Grupo(n, gtk, id)) => {
                self.manda_eapol(&o[..n], radio);
                self.gtk[id as usize & 3] = Some(gtk);
                self.pn_grupo[id as usize & 3] = None;
            }
            Err(wpa::Fallo::Contrasena) => {
                self.unos = self.unos.saturating_add(1);
            }
            Err(wpa::Fallo::Distinto) => self.falla(radio, "el punto de acceso no es el que dice ser"),
            Err(_) => {}
        }
    }
    fn manda_eapol(&mut self, m: &[u8], radio: &mut impl Radio) {
        let mut e = [0u8; 300];
        e[..6].copy_from_slice(&self.red.bssid);
        e[6..12].copy_from_slice(&self.mac);
        e[12..14].copy_from_slice(&tramas::EAPOL.to_be_bytes());
        e[14..14 + m.len()].copy_from_slice(m);
        if let Some(n) = self.empaqueta(&e[..14 + m.len()]) {
            radio.manda(&self.trama[..n]);
        }
    }
    fn empaqueta(&mut self, e: &[u8]) -> Option<usize> {
        let cifrada = self.tk.is_some();
        self.secuencia = (self.secuencia + 1) & 0xfff;
        let n = tramas::de_ethernet(e, self.red.bssid, self.secuencia, cifrada, &mut self.trama);
        if n == 0 {
            return None;
        }
        if let Some(k) = self.tk {
            self.pn += 1;
            ccmp_cierra(&k, self.pn, 0, &mut self.trama[..n]);
        }
        Some(n)
    }
    /// Una trama de Ethernet del sistema, a 802.11: la deja dentro y da cuánto mide (0 si no se puede mandar ahora).
    pub fn envia(&mut self, e: &[u8]) -> &[u8] {
        if self.estado != Estado::Conectada || e.len() < 14 || e.len() > 1514 {
            return &[];
        }
        match self.empaqueta(e) {
            Some(n) => &self.trama[..n],
            None => &[],
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::cifra::clave_de_red;
    use crate::wpa::pruebas::Ap;
    use std::vec::Vec;

    #[derive(Default)]
    struct Mentira { t: u64, salen: Vec<Vec<u8>>, sintonizada: Option<[u8; 6]>, asociada: Option<u16>, sueltas: u32 }
    impl Radio for Mentira {
        fn ahora(&self) -> u64 { self.t }
        fn manda(&mut self, t: &[u8]) { self.salen.push(t.to_vec()) }
        fn sintoniza(&mut self, r: &Red) { self.sintonizada = Some(r.bssid) }
        fn asociada(&mut self, _: &Red, aid: u16) { self.asociada = Some(aid) }
        fn suelta(&mut self) { self.sueltas += 1 }
    }
    const AP: [u8; 6] = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60];
    const YO: [u8; 6] = [2, 0, 0, 0, 0, 1];
    fn red(cifrada: bool) -> Red {
        let mut r = Red { bssid: AP, canal: 6, largo: 4, intervalo: 100, sirve: true, capacidad: 0x0401 | if cifrada { 0x10 } else { 0 }, ..Default::default() };
        r.nombre[..4].copy_from_slice(b"Casa");
        if cifrada {
            r.seguridad = crate::tramas::Seguridad::Wpa2;
            r.rsn[..22].copy_from_slice(&crate::tramas::RSN_PROPIO);
            r.rsn_n = 22;
        }
        r
    }
    fn gestion_del_ap(subtipo: u8, cuerpo: &[u8]) -> Vec<u8> {
        let mut t = std::vec![subtipo << 4, 0, 0, 0];
        t.extend_from_slice(&YO);
        t.extend_from_slice(&AP);
        t.extend_from_slice(&AP);
        t.extend_from_slice(&[0, 0]);
        t.extend_from_slice(cuerpo);
        t
    }
    /// Datos del punto de acceso hacia el equipo: cabecera, LLC/SNAP, tipo y lo demás, cifrados si hay clave.
    fn datos_del_ap(tipo: u16, cuerpo: &[u8], tk: Option<([u8; 16], u64, u8)>, destino: [u8; 6]) -> Vec<u8> {
        let mut t = std::vec![0x08, 0x02 | if tk.is_some() { 0x40 } else { 0 }, 0, 0];
        t.extend_from_slice(&destino);
        t.extend_from_slice(&AP);
        t.extend_from_slice(&[0x10, 0x20, 0x30, 0x40, 0x50, 0x99]);
        t.extend_from_slice(&[0, 0]);
        if tk.is_some() {
            t.extend_from_slice(&[0; 8]);
        }
        t.extend_from_slice(&[0xaa, 0xaa, 3, 0, 0, 0]);
        t.extend_from_slice(&tipo.to_be_bytes());
        t.extend_from_slice(cuerpo);
        if let Some((k, pn, id)) = tk {
            t.extend_from_slice(&[0; 8]);
            ccmp_cierra(&k, pn, id, &mut t);
        }
        t
    }
    /// Saca el mensaje EAPOL de lo que ha mandado la estación (sin cifrar).
    fn eapol_de(t: &[u8]) -> Vec<u8> {
        assert_eq!(&t[0..2], &[0x08, 0x01]);
        assert_eq!(&t[24..32], &[0xaa, 0xaa, 3, 0, 0, 0, 0x88, 0x8e]);
        t[32..].to_vec()
    }
    #[test]
    fn red_abierta() {
        let mut r = Mentira::default();
        let mut e = Estacion::nueva(YO, [1; 32]);
        let mut o = [0u8; 2000];
        e.conecta(red(false), None, &mut r);
        assert_eq!((e.estado, r.sintonizada), (Estado::Autenticando, Some(AP)));
        assert_eq!(r.salen[0][0], 0xb0);
        // no contesta: se repite
        r.t = 500;
        e.tiempo(&mut r);
        assert_eq!(r.salen.len(), 2);
        e.recibe(&mut gestion_del_ap(11, &[0, 0, 2, 0, 0, 0]), 6, -40, &mut r, &mut o);
        assert_eq!((e.estado, r.salen.last().unwrap()[0]), (Estado::Asociando, 0x00));
        e.recibe(&mut gestion_del_ap(1, &[0x01, 0x04, 0, 0, 0x05, 0xc0]), 6, -40, &mut r, &mut o);
        assert_eq!((e.estado, e.aid, r.asociada), (Estado::Conectada, 5, Some(5)));
        // llegan datos y se mandan
        let n = e.recibe(&mut datos_del_ap(0x0800, b"hola", None, YO), 6, -40, &mut r, &mut o);
        assert_eq!(&o[..n], &[2, 0, 0, 0, 0, 1, 0x10, 0x20, 0x30, 0x40, 0x50, 0x99, 8, 0, b'h', b'o', b'l', b'a']);
        let mut eth = std::vec![0x10, 0x20, 0x30, 0x40, 0x50, 0x99];
        eth.extend_from_slice(&YO);
        eth.extend_from_slice(&[8, 6, 1, 2]);
        assert_eq!(e.envia(&eth).len(), 24 + 8 + 2);
        // lo propio devuelto por el punto de acceso no se coge
        let mut eco = datos_del_ap(0x0806, b"x", None, DIFUSION_);
        eco[16..22].copy_from_slice(&YO);
        assert_eq!(e.recibe(&mut eco, 6, -40, &mut r, &mut o), 0);
        // sin faros se da por perdida y se vuelve a entrar cuando se ve
        r.t = 20000;
        e.tiempo(&mut r);
        assert_eq!((e.estado, e.aviso), (Estado::Libre, "se ha perdido la señal"));
        e.lista.apunta(Red { visto: 20000, senal: -50, ..red(false) });
        r.t = 25000;
        e.tiempo(&mut r);
        assert_eq!(e.estado, Estado::Autenticando);
    }
    const DIFUSION_: [u8; 6] = [0xff; 6];
    #[test]
    fn red_wpa2() {
        let mut r = Mentira::default();
        let mut e = Estacion::nueva(YO, [7; 32]);
        let mut o = [0u8; 2000];
        let mut ap = Ap::nuevo(b"una-contrasena", b"Casa", AP, YO);
        e.conecta(red(true), Some(clave_de_red(b"una-contrasena", b"Casa")), &mut r);
        e.recibe(&mut gestion_del_ap(11, &[0, 0, 2, 0, 0, 0]), 6, -40, &mut r, &mut o);
        e.recibe(&mut gestion_del_ap(1, &[0x11, 0x04, 0, 0, 0x01, 0xc0]), 6, -40, &mut r, &mut o);
        assert_eq!(e.estado, Estado::Claves);
        // sin claves, los datos no pasan
        assert!(e.envia(&[0u8; 60]).is_empty());
        e.recibe(&mut datos_del_ap(0x888e, &ap.uno(), None, YO), 6, -40, &mut r, &mut o);
        let dos = eapol_de(r.salen.last().unwrap());
        let tres = ap.tres(&dos).unwrap();
        e.recibe(&mut datos_del_ap(0x888e, &tres, None, YO), 6, -40, &mut r, &mut o);
        assert!(ap.comprueba(&eapol_de(r.salen.last().unwrap())));
        assert_eq!(e.estado, Estado::Conectada);
        // datos cifrados en las dos direcciones
        let n = e.recibe(&mut datos_del_ap(0x0800, b"secreto", Some((ap.tk, 1, 0)), YO), 6, -40, &mut r, &mut o);
        assert_eq!(&o[14..n], b"secreto");
        assert_eq!(e.recibe(&mut datos_del_ap(0x0800, b"secreto", Some((ap.tk, 1, 0)), YO), 6, -40, &mut r, &mut o), 0, "repetida");
        let n = e.recibe(&mut datos_del_ap(0x0806, b"a todos", Some((ap.gtk, 1, 1)), DIFUSION_), 6, -40, &mut r, &mut o);
        assert_eq!(&o[14..n], b"a todos");
        let mut g = datos_del_ap(0x0806, b"a todos", Some((ap.gtk, 2, 1)), DIFUSION_);
        g[24 + 3] = 0x20 | 2 << 6;
        assert_eq!(e.recibe(&mut g, 6, -40, &mut r, &mut o), 0, "con otro número no hay clave");
        assert_eq!(e.recibe(&mut datos_del_ap(0x0800, b"claro", None, YO), 6, -40, &mut r, &mut o), 0, "sin cifrar no vale");
        let mut eth = std::vec![0x10, 0x20, 0x30, 0x40, 0x50, 0x99];
        eth.extend_from_slice(&YO);
        eth.extend_from_slice(&[8, 0]);
        eth.extend_from_slice(b"respuesta");
        let mut t = e.envia(&eth).to_vec();
        assert_eq!(t[1], 0x41);
        assert!(ccmp_abre(&ap.tk, &mut t).is_some());
        assert_eq!(&t[24 + 8 + 8..t.len() - 8], b"respuesta");
        // cambia la clave de todos, cifrado con la propia
        let g = ap.grupo([0x42; 16]);
        e.recibe(&mut datos_del_ap(0x888e, &g, Some((ap.tk, 2, 0)), YO), 6, -40, &mut r, &mut o);
        let mut resp = r.salen.last().unwrap().clone();
        assert!(ccmp_abre(&ap.tk, &mut resp).is_some());
        let n = e.recibe(&mut datos_del_ap(0x0806, b"nueva", Some(([0x42; 16], 1, 1)), DIFUSION_), 6, -40, &mut r, &mut o);
        assert_eq!(&o[14..n], b"nueva");
    }
    #[test]
    fn contrasena_mala() {
        let mut r = Mentira::default();
        let mut e = Estacion::nueva(YO, [7; 32]);
        let mut o = [0u8; 2000];
        let mut ap = Ap::nuevo(b"la-de-verdad", b"Casa", AP, YO);
        e.conecta(red(true), Some(clave_de_red(b"otra-cualquiera", b"Casa")), &mut r);
        e.recibe(&mut gestion_del_ap(11, &[0, 0, 2, 0, 0, 0]), 6, -40, &mut r, &mut o);
        e.recibe(&mut gestion_del_ap(1, &[0x11, 0x04, 0, 0, 0x01, 0xc0]), 6, -40, &mut r, &mut o);
        e.recibe(&mut datos_del_ap(0x888e, &ap.uno(), None, YO), 6, -40, &mut r, &mut o);
        assert!(ap.tres(&eapol_de(r.salen.last().unwrap())).is_none());
        r.t = 7000;
        e.tiempo(&mut r);
        assert_eq!((e.estado, e.aviso), (Estado::Libre, "la contraseña no es correcta"));
        assert!(e.quiere().is_none(), "no se reintenta con una contraseña mala");
    }
}
