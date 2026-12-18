//! Un aire de mentira para probar el WiFi sin tarjeta (QEMU no tiene ninguna como la del X220): tres redes cerca, una WPA2,
//! una abierta y una WEP, con un punto de acceso que contesta, hace el saludo de WPA2 y da dirección por DHCP. El núcleo lo
//! usa solo si no hay tarjeta y en la memoria está `ZUNZUN/WIFI-SIMULADA.TXT`, que llevan las memorias de prueba.

use crate::cifra::{cabecera_datos, ccmp_abre, ccmp_cierra};
use crate::tramas::{self, gestion, DIFUSION, RSN_PROPIO};
use crate::wpa::Autenticador;

/// La contraseña de la red WPA2 de mentira.
pub const CONTRASENA: &[u8] = b"contrasena-de-prueba";
pub const WPA2: &[u8] = b"Casa de pruebas";

struct Punto { nombre: &'static [u8], bssid: [u8; 6], canal: u8, senal: i8, cifra: u8, red: [u8; 3] }
/// `cifra`: 0 abierta, 1 WPA2, 2 WEP (que no sirve).
const PUNTOS: [Punto; 3] = [
    Punto { nombre: WPA2, bssid: [0x02, 0xaa, 0, 0, 0, 1], canal: 6, senal: -48, cifra: 1, red: [192, 168, 50] },
    Punto { nombre: b"Cafeteria", bssid: [0x02, 0xaa, 0, 0, 0, 2], canal: 1, senal: -67, cifra: 0, red: [10, 9, 0] },
    Punto { nombre: b"Vecino antiguo", bssid: [0x02, 0xaa, 0, 0, 0, 3], canal: 11, senal: -81, cifra: 2, red: [172, 16, 3] },
];
const COLA: usize = 12;
const TRAMA: usize = 700;

pub struct Aire {
    mia: [u8; 6],
    /// La clave de la red WPA2 de mentira: se pasa al crearlo porque sacarla tarda (4096 vueltas).
    pmk: [u8; 32],
    en: Option<usize>,
    aut: Option<Autenticador>,
    tk: Option<[u8; 16]>,
    pn: u64,
    secuencia: u16,
    salen: [[u8; TRAMA]; COLA],
    largos: [(u16, u8, i8); COLA],
    ini: usize,
    n: usize,
    busca_hasta: u64,
    faro: u64,
    /// Lo que ha pasado, para el registro de las pruebas.
    pub ip_dada: bool,
}

impl Aire {
    pub fn nuevo(mia: [u8; 6], pmk: [u8; 32]) -> Aire {
        Aire {
            mia, pmk, en: None, aut: None, tk: None, pn: 0, secuencia: 0, salen: [[0; TRAMA]; COLA], largos: [(0, 0, 0); COLA], ini: 0, n: 0,
            busca_hasta: 0, faro: 0, ip_dada: false,
        }
    }
    fn mete(&mut self, t: &[u8], p: usize) {
        if self.n == COLA || t.len() > TRAMA {
            return;
        }
        let i = (self.ini + self.n) % COLA;
        self.salen[i][..t.len()].copy_from_slice(t);
        self.largos[i] = (t.len() as u16, PUNTOS[p].canal, PUNTOS[p].senal);
        self.n += 1;
    }
    /// Lo siguiente que oye la radio: (largo, canal, señal).
    pub fn saca(&mut self, o: &mut [u8]) -> Option<(usize, u8, i8)> {
        if self.n == 0 {
            return None;
        }
        let i = self.ini;
        let (n, c, s) = self.largos[i];
        o[..n as usize].copy_from_slice(&self.salen[i][..n as usize]);
        self.ini = (i + 1) % COLA;
        self.n -= 1;
        Some((n as usize, c, s))
    }
    fn cabecera(&mut self, o: &mut [u8], fc: [u8; 2], a1: [u8; 6], p: usize, a3: [u8; 6]) {
        o[..2].copy_from_slice(&fc);
        o[2..4].fill(0);
        o[4..10].copy_from_slice(&a1);
        o[10..16].copy_from_slice(&PUNTOS[p].bssid);
        o[16..22].copy_from_slice(&a3);
        self.secuencia = self.secuencia.wrapping_add(1);
        o[22..24].copy_from_slice(&(self.secuencia << 4).to_le_bytes());
    }
    fn faro_de(&mut self, p: usize, subtipo: u8, ahora: u64) {
        let mut t = [0u8; 160];
        let a = &PUNTOS[p];
        let a1 = if subtipo == gestion::FARO { DIFUSION } else { self.mia };
        self.cabecera(&mut t, [subtipo << 4, 0], a1, p, a.bssid);
        t[24..32].copy_from_slice(&(ahora * 1000).to_le_bytes());
        t[32..34].copy_from_slice(&100u16.to_le_bytes());
        t[34..36].copy_from_slice(&(0x0401u16 | if a.cifra > 0 { 0x10 } else { 0 }).to_le_bytes());
        let mut n = 36;
        for e in [&[0u8, a.nombre.len() as u8][..], a.nombre, &[1, 8, 0x82, 0x84, 0x8b, 0x96, 0x0c, 0x12, 0x18, 0x24], &[3, 1, a.canal]] {
            t[n..n + e.len()].copy_from_slice(e);
            n += e.len();
        }
        if a.cifra == 1 {
            t[n..n + 22].copy_from_slice(&RSN_PROPIO);
            n += 22;
        }
        self.mete(&t[..n], p);
    }
    /// Empieza a buscar: las tres redes contestan, y la búsqueda acaba en un segundo y medio.
    pub fn busca(&mut self, ahora: u64) {
        for p in 0..PUNTOS.len() {
            self.faro_de(p, gestion::RESPUESTA, ahora);
        }
        self.busca_hasta = ahora + 1500;
    }
    pub fn buscando(&self, ahora: u64) -> bool { ahora < self.busca_hasta }
    pub fn sintoniza(&mut self, bssid: [u8; 6]) {
        self.en = PUNTOS.iter().position(|p| p.bssid == bssid);
        (self.aut, self.tk) = (None, None);
    }
    pub fn suelta(&mut self) { (self.en, self.aut, self.tk) = (None, None, None) }
    /// Los faros de la red sintonizada, uno cada décima de segundo.
    pub fn tiempo(&mut self, ahora: u64) {
        if let Some(p) = self.en {
            if ahora >= self.faro + 100 {
                self.faro = ahora;
                self.faro_de(p, gestion::FARO, ahora);
            }
        }
    }
    /// Datos del punto de acceso hacia el equipo, cifrados si ya hay clave.
    fn datos(&mut self, p: usize, a1: [u8; 6], tipo: u16, cuerpo: &[u8]) {
        let mut t = [0u8; TRAMA];
        let cifra = self.tk.is_some();
        self.cabecera(&mut t, [0x08, 0x02 | if cifra { 0x40 } else { 0 }], a1, p, PUNTOS[p].bssid);
        let mut n = 24 + if cifra { 8 } else { 0 };
        t[n..n + 6].copy_from_slice(&[0xaa, 0xaa, 3, 0, 0, 0]);
        t[n + 6..n + 8].copy_from_slice(&tipo.to_be_bytes());
        n += 8;
        if n + cuerpo.len() + 8 > TRAMA {
            return;
        }
        t[n..n + cuerpo.len()].copy_from_slice(cuerpo);
        n += cuerpo.len();
        if let Some(k) = self.tk {
            n += 8;
            self.pn += 1;
            ccmp_cierra(&k, self.pn, 0, &mut t[..n]);
        }
        self.mete(&t[..n], p);
    }
    /// Una trama que manda el equipo.
    pub fn recibe(&mut self, t: &[u8], ahora: u64) {
        let Some(p) = self.en else { return };
        let Some(c) = tramas::cabecera(t) else { return };
        if c.a1 != PUNTOS[p].bssid && c.a1 != DIFUSION {
            return;
        }
        match (c.tipo, c.subtipo) {
            (0, gestion::AUTENTICA) => {
                let mut r = [0u8; 30];
                self.cabecera(&mut r, [gestion::AUTENTICA << 4, 0], self.mia, p, PUNTOS[p].bssid);
                r[24..30].copy_from_slice(&[0, 0, 2, 0, 0, 0]);
                self.mete(&r, p);
            }
            (0, gestion::ASOCIA) => {
                let mut r = [0u8; 40];
                self.cabecera(&mut r, [gestion::ASOCIADA << 4, 0], self.mia, p, PUNTOS[p].bssid);
                r[24..40].copy_from_slice(&[0x01, 0x04, 0, 0, 0x05, 0xc0, 1, 8, 0x82, 0x84, 0x8b, 0x96, 0x0c, 0x12, 0x18, 0x24]);
                self.mete(&r, p);
                if PUNTOS[p].cifra == 1 {
                    let mut anonce = [0u8; 32];
                    anonce[..8].copy_from_slice(&ahora.to_le_bytes());
                    let a = Autenticador::nuevo(self.pmk, PUNTOS[p].bssid, self.mia, anonce, [0x5a; 16]);
                    let mut m = [0u8; 200];
                    let n = a.uno(&mut m);
                    self.aut = Some(a);
                    self.datos(p, self.mia, tramas::EAPOL, &m[..n]);
                }
            }
            (2, _) if c.ds == 1 => {
                let mut b = [0u8; TRAMA];
                let n = t.len().min(TRAMA);
                b[..n].copy_from_slice(&t[..n]);
                let h = cabecera_datos(&b[..n]);
                let claro = if c.protegida {
                    let Some(k) = self.tk else { return };
                    if ccmp_abre(&k, &mut b[..n]).is_none() || n < h + 16 {
                        return;
                    }
                    h + 8..n - 8
                } else {
                    h..n
                };
                let d = &b[claro];
                if d.len() < 8 || d[..6] != [0xaa, 0xaa, 3, 0, 0, 0] {
                    return;
                }
                let tipo = u16::from_be_bytes([d[6], d[7]]);
                let mut copia = [0u8; TRAMA];
                let m = d.len() - 8;
                copia[..m].copy_from_slice(&d[8..]);
                match tipo {
                    tramas::EAPOL => self.saludo(p, &copia[..m]),
                    // en una red cifrada, nada sin cifrar fuera del saludo
                    _ if PUNTOS[p].cifra == 1 && !c.protegida => {}
                    0x0806 => self.arp(p, &copia[..m]),
                    0x0800 => self.dhcp(p, &copia[..m]),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn saludo(&mut self, p: usize, m: &[u8]) {
        let Some(mut a) = self.aut.take() else { return };
        let mut o = [0u8; 200];
        if self.tk.is_none() && a.comprueba(m) && m.len() > 0x62 && (m[0x61] | m[0x62]) == 0 && a.tk != [0; 16] {
            // el mensaje 4 (sin datos): ya hay claves
            self.tk = Some(a.tk);
        } else if let Some(n) = a.tres(m, &mut o) {
            self.datos(p, self.mia, tramas::EAPOL, &o[..n]);
        }
        // con la contraseña mala no se contesta (como hacen los puntos de acceso)
        self.aut = Some(a);
    }
    fn ip(p: usize, ultimo: u8) -> [u8; 4] {
        let r = PUNTOS[p].red;
        [r[0], r[1], r[2], ultimo]
    }
    fn arp(&mut self, p: usize, a: &[u8]) {
        // ¿quién tiene la puerta (.1)? Ella misma, con la dirección del punto de acceso
        if a.len() < 28 || a[6..8] != [0, 1] || a[24..28] != Aire::ip(p, 1) {
            return;
        }
        let mut r = [0u8; 28];
        r[..8].copy_from_slice(&[0, 1, 8, 0, 6, 4, 0, 2]);
        r[8..14].copy_from_slice(&PUNTOS[p].bssid);
        r[14..18].copy_from_slice(&Aire::ip(p, 1));
        r[18..28].copy_from_slice(&a[8..18]);
        self.datos(p, self.mia, 0x0806, &r);
    }
    fn dhcp(&mut self, p: usize, d: &[u8]) {
        // IPv4 sin opciones, UDP al 67
        if d.len() < 28 + 240 || d[0] != 0x45 || d[9] != 17 || d[22..24] != [0, 67] {
            return;
        }
        let b = &d[28..];
        if b[0] != 1 || b[236..240] != [99, 130, 83, 99] {
            return;
        }
        let mut tipo = 0;
        let mut i = 240;
        while i + 2 <= b.len() && b[i] != 255 {
            if b[i] == 0 {
                i += 1;
                continue;
            }
            if b[i] == 53 {
                tipo = b[i + 2];
            }
            i += 2 + b[i + 1] as usize;
        }
        let respuesta = match tipo { 1 => 2, 3 => 5, _ => return };
        let (yo, puerta) = (Aire::ip(p, 20), Aire::ip(p, 1));
        let mut r = [0u8; 28 + 300];
        let (ip, udp, bo) = (0, 20, 28);
        r[bo] = 2;
        r[bo + 1] = 1;
        r[bo + 2] = 6;
        r[bo + 4..bo + 8].copy_from_slice(&b[4..8]);
        r[bo + 16..bo + 20].copy_from_slice(&yo);
        r[bo + 20..bo + 24].copy_from_slice(&puerta);
        r[bo + 28..bo + 44].copy_from_slice(&b[28..44]);
        r[bo + 236..bo + 240].copy_from_slice(&[99, 130, 83, 99]);
        let mut k = bo + 240;
        for o in [&[53u8, 1, respuesta][..], &[54, 4], &puerta, &[51, 4, 0, 1, 81, 128], &[1, 4, 255, 255, 255, 0], &[3, 4], &puerta, &[6, 4], &puerta, &[255]] {
            r[k..k + o.len()].copy_from_slice(o);
            k += o.len();
        }
        let n = k.max(bo + 300);
        r[udp..udp + 8].copy_from_slice(&[0, 67, 0, 68, ((n - udp) >> 8) as u8, (n - udp) as u8, 0, 0]);
        r[ip..ip + 12].copy_from_slice(&[0x45, 0, (n >> 8) as u8, n as u8, 0, 0, 0, 0, 64, 17, 0, 0]);
        r[ip + 12..ip + 16].copy_from_slice(&puerta);
        r[ip + 16..ip + 20].copy_from_slice(&[255; 4]);
        let mut suma = 0u32;
        for c in r[..20].chunks(2) {
            suma += u16::from_be_bytes([c[0], c[1]]) as u32;
        }
        while suma > 0xffff {
            suma = (suma & 0xffff) + (suma >> 16);
        }
        r[10..12].copy_from_slice(&(!(suma as u16)).to_be_bytes());
        if respuesta == 5 {
            self.ip_dada = true;
        }
        self.datos(p, self.mia, 0x0800, &r[..n]);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::cifra::clave_de_red;
    use crate::estado::{Estacion, Estado, Radio};
    use crate::tramas::Red;

    struct Aqui<'a> { aire: &'a mut Aire, t: u64 }
    impl Radio for Aqui<'_> {
        fn ahora(&self) -> u64 { self.t }
        fn manda(&mut self, t: &[u8]) { self.aire.recibe(t, self.t) }
        fn sintoniza(&mut self, r: &Red) { self.aire.sintoniza(r.bssid) }
        fn asociada(&mut self, _: &Red, _: u16) {}
        fn suelta(&mut self) { self.aire.suelta() }
    }
    const YO: [u8; 6] = [2, 0x5a, 0x5a, 0, 0, 1];
    /// Hace andar la estación con el aire un rato; da las tramas de Ethernet que le llegan al sistema.
    fn anda(e: &mut Estacion, aire: &mut Aire, t: &mut u64, ms: u64, eth: &mut [[u8; 400]; 4]) -> usize {
        let mut n = 0;
        for _ in 0..ms / 10 {
            *t += 10;
            aire.tiempo(*t);
            let mut b = [0u8; TRAMA];
            let mut o = [0u8; 1600];
            while let Some((k, c, s)) = aire.saca(&mut b) {
                let m = e.recibe(&mut b[..k], c, s, &mut Aqui { aire: &mut *aire, t: *t }, &mut o);
                if m > 0 && n < eth.len() {
                    eth[n][..m.min(400)].copy_from_slice(&o[..m.min(400)]);
                    n += 1;
                }
            }
            e.tiempo(&mut Aqui { aire: &mut *aire, t: *t });
        }
        n
    }
    /// Una petición de DHCP como la de `kernel/net.c`, en Ethernet.
    fn pide_dhcp(tipo: u8) -> [u8; 14 + 28 + 300] {
        let mut f = [0u8; 14 + 28 + 300];
        f[..6].copy_from_slice(&DIFUSION);
        f[6..12].copy_from_slice(&YO);
        f[12..14].copy_from_slice(&[8, 0]);
        let (ip, b) = (14, 14 + 28);
        f[ip] = 0x45;
        f[ip + 9] = 17;
        f[ip + 22..ip + 24].copy_from_slice(&[0, 67]);
        f[b] = 1;
        f[b + 4..b + 8].copy_from_slice(&[1, 2, 3, 4]);
        f[b + 28..b + 34].copy_from_slice(&YO);
        f[b + 236..b + 240].copy_from_slice(&[99, 130, 83, 99]);
        f[b + 240..b + 244].copy_from_slice(&[53, 1, tipo, 255]);
        f
    }
    #[test]
    fn con_contrasena_y_dhcp() {
        let mut aire = Aire::nuevo(YO, clave_de_red(CONTRASENA, WPA2));
        let mut e = Estacion::nueva(YO, [9; 32]);
        let (mut t, mut eth) = (1000u64, [[0u8; 400]; 4]);
        aire.busca(t);
        anda(&mut e, &mut aire, &mut t, 100, &mut eth);
        assert_eq!(e.lista.n, 3);
        let r = e.lista.busca(WPA2).unwrap();
        assert!(r.sirve && r.cifrada());
        assert!(!e.lista.busca(b"Vecino antiguo").unwrap().sirve, "WEP no sirve");
        e.conecta(r, Some(clave_de_red(CONTRASENA, WPA2)), &mut Aqui { aire: &mut aire, t });
        anda(&mut e, &mut aire, &mut t, 500, &mut eth);
        assert_eq!(e.estado, Estado::Conectada);
        // DHCP: oferta y confirmación, cifradas
        for (pide, da) in [(1, 2), (3, 5)] {
            let f = e.envia(&pide_dhcp(pide)).to_vec();
            aire.recibe(&f, t);
            let n = anda(&mut e, &mut aire, &mut t, 50, &mut eth);
            assert_eq!(n, 1);
            let r = &eth[0];
            assert_eq!((&r[12..14], r[14 + 28 + 16..14 + 28 + 20].to_vec()), (&[8u8, 0][..], std::vec![192, 168, 50, 20]));
            assert!(r[14 + 28 + 240..].windows(3).any(|w| w == [53, 1, da]));
        }
        assert!(aire.ip_dada);
        // los faros siguen llegando: no se pierde la red
        anda(&mut e, &mut aire, &mut t, 15000, &mut eth);
        assert_eq!(e.estado, Estado::Conectada);
    }
    #[test]
    fn contrasena_mala_y_abierta() {
        let mut aire = Aire::nuevo(YO, clave_de_red(CONTRASENA, WPA2));
        let mut e = Estacion::nueva(YO, [9; 32]);
        let (mut t, mut eth) = (1000u64, [[0u8; 400]; 4]);
        aire.busca(t);
        anda(&mut e, &mut aire, &mut t, 100, &mut eth);
        let r = e.lista.busca(WPA2).unwrap();
        e.conecta(r, Some(clave_de_red(b"otra-cosa-123", WPA2)), &mut Aqui { aire: &mut aire, t });
        anda(&mut e, &mut aire, &mut t, 8000, &mut eth);
        assert_eq!((e.estado, e.aviso), (Estado::Libre, "la contraseña no es correcta"));
        let r = e.lista.busca(b"Cafeteria").unwrap();
        e.conecta(r, None, &mut Aqui { aire: &mut aire, t });
        anda(&mut e, &mut aire, &mut t, 500, &mut eth);
        assert_eq!(e.estado, Estado::Conectada);
    }
}
