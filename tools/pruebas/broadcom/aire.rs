//! El aire de mentira: lo que hay al otro lado de la antena de la tarjeta simulada (dev-brcm.c). Cinco puntos de acceso que mandan faros,
//! contestan, hacen el saludo de WPA2, cifran, guardan lo que llega para quien duerme y lo pasan todo a una red de verdad (la de usuario de
//! QEMU). Es estricto: lo que un punto de acceso no admitiria lo dice con «MAL».
//!   aire PUERTO_AIRE PUERTO_TARJETA PUERTO_CABLE PUERTO_RED [opcion=N ...]
//!     pierde   de cada 100 tramas de la tarjeta, cuantas no llegan          tope     por encima de esa velocidad (en medios Mbit/s) no llega ninguna
//!     repite   una de cada N se le manda dos veces, como si no se oyera el acuse     qos, relleno   una de cada N va con esas rarezas
//!     inunda   cada 2 segundos, N tramas para todos de golpe               echa     a los N segundos de entrar, la echa
//!     apagon   a los N segundos de entrar, la red desaparece durante 25     mudo=1  no contesta a las asociaciones
//!     una=1    vale que todo salga por la misma cola
use ru_wifi::cifra::{cabecera_datos, ccmp_abre, ccmp_cierra, clave_de_red};
use ru_wifi::tramas::{self, RSN_PROPIO, gestion};
use ru_wifi::wpa::Autenticador;
use std::collections::{BTreeMap, VecDeque};
use std::net::UdpSocket;
use std::sync::mpsc;
use std::time::{Duration, Instant};

struct Punto { nombre: &'static str, bssid: [u8; 6], canal: u8, senal: [i8; 2], cifra: u8, antiguo: bool }
/// `cifra`: 0 abierta, 1 WPA2, 2 WEP. `antiguo`: solo 802.11b.
const PUNTOS: [Punto; 5] = [
    Punto { nombre: "Casa de pruebas", bssid: [0x02, 0xbb, 0, 0, 0, 1], canal: 6, senal: [-48, -52], cifra: 1, antiguo: false },
    Punto { nombre: "Cafeteria", bssid: [0x02, 0xbb, 0, 0, 0, 2], canal: 1, senal: [-70, -64], cifra: 0, antiguo: false },
    Punto { nombre: "Vecino antiguo", bssid: [0x02, 0xbb, 0, 0, 0, 3], canal: 11, senal: [-81, -84], cifra: 2, antiguo: false },
    Punto { nombre: "Trastero", bssid: [0x02, 0xbb, 0, 0, 0, 4], canal: 13, senal: [-60, -61], cifra: 1, antiguo: false },
    Punto { nombre: "Radio vieja", bssid: [0x02, 0xbb, 0, 0, 0, 5], canal: 3, senal: [-66, -59], cifra: 0, antiguo: true },
];
const CONTRASENA: &[u8] = b"contrasena-de-prueba";
const TODOS: [u8; 6] = [0xff; 6];

enum De { Tarjeta(Vec<u8>), Cable(Vec<u8>) }
#[derive(Clone)]
struct Sale { p: usize, v: u8, t: Vec<u8>, veces: u8, otra: bool }
#[derive(Default)]
struct Sta { mac: [u8; 6], fase: u8, p: usize, tk: Option<[u8; 16]>, pn: u64, visto: Option<u64>, duerme: bool, guarda: VecDeque<Vec<u8>>, desde: Option<Instant>, claves_desde: Option<Instant>, echada: bool }
#[derive(Default)]
struct Cuenta { suyas: u64, para_ella: u64, perdidas: u64, guardadas: u64, dormida: u64, velocidades: BTreeMap<u8, u64>, intentos: BTreeMap<u8, u64>, oidas: u64 }

struct Aire {
    aire: UdpSocket, tarjeta: u16, cable: UdpSocket, red: u16, op: BTreeMap<String, u32>, t0: Instant, azar: u64, pmk: BTreeMap<usize, [u8; 32]>,
    sec: u16, ficha: u32, cola: VecDeque<Sale>, vuela: Option<(u32, Sale, Instant)>, faro: [Instant; 5], inunda: Instant, sta: Sta, aut: Option<Autenticador>, pn_todos: u64, n: u64, c: Cuenta, dicho: Instant, males: u32, oye: Vec<(u32, Instant)>,
}
fn hora(t: Instant) -> f64 { t.elapsed().as_secs_f64() }
fn normal(v: u8) -> bool { !matches!(v, 2 | 4 | 11 | 22) }

impl Aire {
    fn op(&self, k: &str) -> u32 { self.op.get(k).copied().unwrap_or(0) }
    fn di(&self, s: String) { println!("{:8.3} aire: {s}", hora(self.t0)); }
    fn mal(&mut self, s: String) { self.males += 1; if self.males < 60 { self.di(format!("MAL: {s}")); } }
    fn dado(&mut self) -> u32 { self.azar ^= self.azar << 13; self.azar ^= self.azar >> 7; self.azar ^= self.azar << 17; (self.azar >> 20) as u32 }
    fn toca(&mut self, k: &str) -> bool { let n = self.op(k); n > 0 && self.dado() % n == 0 }
    fn apagado(&self, p: usize) -> bool { let n = self.op("apagon"); n > 0 && p == 0 && self.sta.claves_desde.is_some_and(|t| (n as f64..n as f64 + 25.0).contains(&hora(t))) }
    fn recado(&self, que: u8, p: Option<usize>, v: u8, marcas: [u8; 2], ficha: u32, t: &[u8]) {
        let mut b = vec![que, p.map_or(0, |p| PUNTOS[p].canal), v, 0, 0, 0, marcas[0], marcas[1], 0, 0, 0, 0, 0, 0, 0, 0];
        if let Some(p) = p { b[4] = PUNTOS[p].senal[0] as u8; b[5] = PUNTOS[p].senal[1] as u8; }
        b[8..12].copy_from_slice(&ficha.to_le_bytes()); b[12..14].copy_from_slice(&(t.len() as u16).to_le_bytes()); b.extend_from_slice(t);
        let _ = self.aire.send_to(&b, ("127.0.0.1", self.tarjeta));
    }
    // ---- lo que sale hacia la tarjeta, de una en una y esperando el acuse ----
    fn mete(&mut self, p: usize, v: u8, t: Vec<u8>) {
        let otra = t[4] & 1 == 0 && self.toca("repite");
        self.cola.push_back(Sale { p, v, t, veces: 0, otra });
    }
    fn empuja(&mut self) {
        if self.vuela.as_ref().is_some_and(|v| hora(v.2) < 0.25) { return }
        let Some(mut s) = self.vuela.take().map(|v| v.1).or_else(|| self.cola.pop_front()) else { return };
        s.veces += 1; self.ficha += 1;
        if s.veces > 1 { s.t[1] |= 8; }
        if s.veces > 20 { return }   // nadie contesta: el equipo aun no ha arrancado
        let relleno = self.toca("relleno") as u8;
        if !self.apagado(s.p) { self.recado(b'R', Some(s.p), s.v, [relleno, 0], self.ficha, &s.t); }
        self.vuela = Some((self.ficha, s, Instant::now()));
    }
    fn oida(&mut self, ficha: u32, si: bool) {
        if !self.vuela.as_ref().is_some_and(|v| v.0 == ficha) { return }
        let Some((_, mut s, _)) = self.vuela.take() else { return };
        let todos = s.t[4] & 1 != 0;
        if si { self.c.para_ella += 1; }
        if !todos && !si {
            if s.veces < 7 { self.cola.push_front(s); return }
            if s.t[0] & 0x0c == 8 { self.c.perdidas += 1; if self.sta.fase == 2 && !self.sta.duerme { self.di(format!("no le llega una trama de {} bytes, y no ha dicho que durmiera", s.t.len())); } }
        } else if s.otra { s.otra = false; self.cola.push_front(s); }
    }
    fn cabeza(&mut self, fc: [u8; 2], a1: [u8; 6], p: usize, a3: [u8; 6]) -> Vec<u8> {
        self.sec = (self.sec + 1) & 0xfff;
        let mut t = vec![fc[0], fc[1], 0, 0]; t.extend(a1); t.extend(PUNTOS[p].bssid); t.extend(a3); t.extend((self.sec << 4).to_le_bytes()); t
    }
    fn faro(&mut self, p: usize, para: Option<[u8; 6]>) {
        let a = &PUNTOS[p];
        let mut t = self.cabeza([if para.is_some() { gestion::RESPUESTA } else { gestion::FARO } << 4, 0], para.unwrap_or(TODOS), p, a.bssid);
        t.extend((self.t0.elapsed().as_micros() as u64).to_le_bytes()); t.extend(100u16.to_le_bytes()); t.extend((0x0401u16 | if a.cifra > 0 { 0x10 } else { 0 }).to_le_bytes());
        t.extend([0, a.nombre.len() as u8]); t.extend(a.nombre.as_bytes());
        if a.antiguo { t.extend([1, 4, 0x82, 0x84, 0x8b, 0x96]) } else { t.extend([1, 8, 0x82, 0x84, 0x8b, 0x96, 0x0c, 0x12, 0x18, 0x24]) }
        t.extend([3, 1, a.canal]);
        if para.is_none() { let hay = self.sta.fase == 2 && self.sta.p == p && !self.sta.guarda.is_empty(); t.extend([5, 4, 0, 1, 0, if hay { 2 } else { 0 }]); }
        t.extend(b"\x07\x06DE \x01\x0d\x14");
        if !a.antiguo { t.extend([50, 4, 0x30, 0x48, 0x60, 0x6c]); }
        if a.cifra == 1 { t.extend(RSN_PROPIO); }
        self.mete(p, 2, t);
    }
    fn datos(&mut self, p: usize, a1: [u8; 6], de: [u8; 6], tipo: u16, cuerpo: &[u8]) {
        let todos = a1[0] & 1 != 0; let tk = if PUNTOS[p].cifra == 1 { self.sta.tk } else { None };
        let qos = !todos && tipo != tramas::EAPOL && self.toca("qos");
        let mut t = self.cabeza([if qos { 0x88 } else { 0x08 }, 2 | if tk.is_some() { 0x40 } else { 0 }], a1, p, de);
        if qos { t.extend([0, 0]); }
        if tk.is_some() { t.extend([0; 8]); }
        t.extend([0xaa, 0xaa, 3, 0, 0, 0]); t.extend(tipo.to_be_bytes()); t.extend(cuerpo);
        if let Some(k) = tk {
            t.extend([0; 8]);
            if todos { self.pn_todos += 1; ccmp_cierra(&[0x5a; 16], self.pn_todos, 1, &mut t) } else { self.sta.pn += 1; ccmp_cierra(&k, self.sta.pn, 0, &mut t) }
        }
        if !todos && self.sta.duerme { self.c.guardadas += 1; if self.sta.guarda.len() < 200 { self.sta.guarda.push_back(t) } else { self.c.perdidas += 1 } return }
        let v = if PUNTOS[p].antiguo { 22 } else if todos { 12 } else { 108 };
        self.mete(p, v, t);
    }
    fn echa(&mut self, p: usize, razon: u16, por: &str) {
        self.di(format!("echa a la tarjeta de {:?}: {por}", PUNTOS[p].nombre));
        let mac = self.sta.mac; let mut t = self.cabeza([gestion::DESAUTENTICA << 4, 0], mac, p, PUNTOS[p].bssid); t.extend(razon.to_le_bytes()); self.mete(p, 2, t);
        self.fuera();
    }
    fn fuera(&mut self) { let (mac, claves_desde, echada) = (self.sta.mac, self.sta.claves_desde, self.sta.echada); self.sta = Sta { mac, claves_desde, echada, ..Default::default() }; self.aut = None; }
    // ---- lo que manda la tarjeta ----
    fn manda(&mut self, canal: u8, v: u8, vr: u8, cola: u8, ficha: u32, t: &mut [u8]) {
        self.c.suyas += 1;
        if t.len() < 24 { self.mal(format!("trama de {} bytes", t.len())); return }
        let a1: [u8; 6] = t[4..10].try_into().unwrap(); let todos = a1[0] & 1 != 0;
        let p = (0..5).find(|&p| PUNTOS[p].canal == canal && PUNTOS[p].bssid == a1).filter(|&p| !self.apagado(p));
        let (tope, pierde) = (self.op.get("tope").copied().unwrap_or(255), self.op("pierde"));
        let mut veces = 0; let mut llega = false;
        for k in 1..=7 {
            veces = k; let x = if k <= 3 { v } else { vr };
            let perdida = self.dado() % 100 < pierde;
            if todos { llega = !perdida; break }
            let Some(p) = p else { continue };
            if PUNTOS[p].antiguo && normal(x) { if k == 1 { self.mal(format!("le habla a {:?} a {} Mbit/s, y no los entiende", PUNTOS[p].nombre, x as f32 / 2.0)); } continue }
            if x as u32 <= tope && !perdida { llega = true; break }
        }
        self.recado(b'S', None, 0, [(llega && !todos) as u8, veces], ficha, &[]);
        let Some(c) = tramas::cabecera(t) else { return };
        let es_dato = c.tipo == 2 && c.subtipo & 4 == 0;
        if es_dato { *self.c.velocidades.entry(v).or_default() += 1; *self.c.intentos.entry(veces).or_default() += 1; if cola != 1 && (cola != 3 || normal(v)) { self.mal(format!("datos a {} medios Mbit/s por la cola {cola}", v)); } }
        else if cola != 3 && self.op("una") == 0 { self.mal(format!("gestion por la cola {cola}")); }
        else if normal(v) { self.mal(format!("gestion a {} Mbit/s", v as f32 / 2.0)); }
        if !llega { return }
        if c.a2[0] & 1 != 0 { self.mal("viene de una direccion de grupo".into()); return }
        // ---- gestion ----
        if c.tipo == 0 && c.subtipo == gestion::PREGUNTA {
            for q in 0..5 { if PUNTOS[q].canal == canal && !self.apagado(q) { self.faro(q, Some(c.a2)); } }
            return;
        }
        let Some(p) = p else { return };
        if c.a3 != PUNTOS[p].bssid && c.tipo == 0 { self.mal("gestion de otra red".into()); }
        match (c.tipo, c.subtipo) {
            (0, gestion::AUTENTICA) => {
                if t.len() != 30 || t[24..30] != [0, 0, 1, 0, 0, 0] { self.mal(format!("autenticacion rara: {:02x?}", &t[24..])); return }
                self.fuera(); self.sta.mac = c.a2; self.sta.p = p; self.sta.fase = 1; self.di(format!("se autentica en {:?}", PUNTOS[p].nombre));
                let mut r = self.cabeza([gestion::AUTENTICA << 4, 0], c.a2, p, PUNTOS[p].bssid); r.extend([0, 0, 2, 0, 0, 0]); self.mete(p, 2, r);
            }
            (0, gestion::ASOCIA) => {
                if self.op("mudo") > 0 { return }
                if self.sta.fase == 0 || self.sta.p != p || self.sta.mac != c.a2 { self.mal("se asocia sin autenticarse".into()); return }
                let mut e = &t[28..]; let (mut nombre, mut tasas, mut rsn) = (None, vec![], None);
                while e.len() >= 2 && e.len() >= 2 + e[1] as usize { let (x, d) = (e[0], e[2..2 + e[1] as usize].to_vec()); e = &e[2 + d.len()..]; match x { 0 => nombre = Some(d), 1 | 50 => tasas.extend(d), 48 => rsn = Some(d), _ => {} } }
                if !e.is_empty() { self.mal("la asociacion no acaba bien".into()); }
                if nombre.as_deref() != Some(PUNTOS[p].nombre.as_bytes()) { self.mal("se asocia a otro nombre".into()); }
                if (rsn.is_some()) != (PUNTOS[p].cifra == 1) { self.mal("RSN donde no es".into()); }
                if PUNTOS[p].antiguo && tasas.iter().any(|&v| normal(v & 0x7f)) { self.di("ofrece velocidades que este punto de acceso no tiene (se admite)".into()); }
                self.sta.fase = 2; self.sta.desde = Some(Instant::now()); self.di(format!("se asocia a {:?} con {:02x?}", PUNTOS[p].nombre, tasas));
                let mut r = self.cabeza([gestion::ASOCIADA << 4, 0], c.a2, p, PUNTOS[p].bssid); r.extend([0x01, 0x04, 0, 0, 0x01, 0xc0]);
                if PUNTOS[p].antiguo { r.extend([1, 4, 0x82, 0x84, 0x8b, 0x96]) } else { r.extend([1, 8, 0x82, 0x84, 0x8b, 0x96, 0x0c, 0x12, 0x18, 0x24]) }
                self.mete(p, 2, r);
                if PUNTOS[p].cifra == 1 {
                    let mut anonce = [0u8; 32]; for b in &mut anonce { *b = self.dado() as u8; }
                    let a = Autenticador::nuevo(self.pmk[&p], PUNTOS[p].bssid, c.a2, anonce, [0x5a; 16]);
                    let mut m = [0u8; 200]; let n = a.uno(&mut m); self.aut = Some(a); self.datos(p, c.a2, PUNTOS[p].bssid, tramas::EAPOL, &m[..n]);
                } else if self.sta.claves_desde.is_none() { self.sta.claves_desde = Some(Instant::now()); }
            }
            (0, gestion::DESAUTENTICA | gestion::DESASOCIA) => { self.di(format!("se va de {:?} (motivo {})", PUNTOS[p].nombre, tramas::razon(t))); self.fuera(); }
            (2, _) => {
                if self.sta.fase < 2 || self.sta.p != p || self.sta.mac != c.a2 { self.mal("manda datos sin estar dentro".into()); self.sta.mac = c.a2; self.echa(p, 7, "no estaba dentro"); return }
                if c.ds != 1 { self.mal(format!("datos con sentido {}", c.ds)); return }
                let duerme = t[1] & 0x10 != 0;
                if duerme != self.sta.duerme {
                    self.sta.duerme = duerme;
                    if duerme { self.c.dormida += 1 } else { while let Some(g) = self.sta.guarda.pop_front() { self.mete(p, 108, g); } }
                }
                if c.subtipo & 4 != 0 { return }
                let h = cabecera_datos(t); let n = t.len();
                let claro = if c.protegida {
                    let Some(k) = self.sta.tk else { self.mal("cifra sin tener claves".into()); return };
                    let Some(pn) = ccmp_abre(&k, t) else { self.mal("no se puede descifrar".into()); return };
                    if self.sta.visto.is_some_and(|v| pn <= v) { self.mal(format!("numero de paquete {pn} despues de {:?}", self.sta.visto)); return }
                    self.sta.visto = Some(pn); h + 8..n - 8
                } else { h..n };
                let d = t[claro].to_vec();
                if d.len() < 8 || d[..6] != [0xaa, 0xaa, 3, 0, 0, 0] { self.mal("datos sin SNAP".into()); return }
                let tipo = u16::from_be_bytes([d[6], d[7]]);
                if tipo == tramas::EAPOL { self.saludo(p, &d[8..]); return }
                if PUNTOS[p].cifra == 1 && !c.protegida { self.mal(format!("datos sin cifrar (tipo {tipo:04x})")); return }
                if PUNTOS[p].cifra == 1 && self.sta.tk.is_none() { return }
                let mut e = c.a3.to_vec(); e.extend(c.a2); e.extend(&d[6..]);
                let _ = self.cable.send_to(&e, ("127.0.0.1", self.red));
            }
            _ => self.mal(format!("trama {:02x}", t[0])),
        }
    }
    fn saludo(&mut self, p: usize, m: &[u8]) {
        let Some(mut a) = self.aut.take() else { self.mal("saludo sin pedirlo".into()); return };
        let mut o = [0u8; 200]; let mac = self.sta.mac;
        if self.sta.tk.is_none() && m.len() > 0x62 && m[0x61] | m[0x62] == 0 && a.tk != [0; 16] && a.comprueba(m) {
            self.sta.tk = Some(a.tk); if self.sta.claves_desde.is_none() { self.sta.claves_desde = Some(Instant::now()); } self.di("claves puestas".into());
        } else if let Some(n) = a.tres(m, &mut o) { self.datos(p, mac, PUNTOS[p].bssid, tramas::EAPOL, &o[..n]) } else { self.di("la contrasena no es".into()); }
        self.aut = Some(a);
    }
    fn del_cable(&mut self, e: &[u8]) {
        if e.len() < 14 || self.sta.fase < 2 { return }
        let p = self.sta.p; let para: [u8; 6] = e[..6].try_into().unwrap(); let de: [u8; 6] = e[6..12].try_into().unwrap();
        if de == self.sta.mac || (para[0] & 1 == 0 && para != self.sta.mac) || (PUNTOS[p].cifra == 1 && self.sta.tk.is_none()) || self.cola.len() > 400 { return }
        self.datos(p, para, de, u16::from_be_bytes([e[12], e[13]]), &e[14..]);
    }
    fn tiempo(&mut self) {
        for p in 0..5 { if hora(self.faro[p]) >= 0.1024 { self.faro[p] = Instant::now(); if self.cola.len() < 300 { self.faro(p, None); } } }
        let dentro = self.sta.fase == 2 && (self.sta.tk.is_some() || PUNTOS[self.sta.p].cifra == 0); let p = self.sta.p;
        let n = self.op("inunda");
        if n > 0 && dentro && hora(self.inunda) > 2.0 {
            self.inunda = Instant::now();
            for i in 0..n { let l = 60 + (self.dado() % 1300) as usize; self.datos(p, TODOS, PUNTOS[p].bssid, 0x88b5, &vec![i as u8; l]); }
            // de golpe, sin esperar a nada
            for s in std::mem::take(&mut self.cola) { self.ficha += 1; self.recado(b'R', Some(s.p), s.v, [0, 0], self.ficha, &s.t); }
        }
        let n = self.op("echa");
        if n > 0 && dentro && !self.sta.echada && self.sta.desde.is_some_and(|t| hora(t) > n as f64) { self.sta.echada = true; self.echa(p, 3, "por probar"); }
        if hora(self.dicho) > 5.0 {
            self.dicho = Instant::now(); let c = &self.c;
            self.di(format!("suyas {} ({:?}; intentos {:?}), para ella {}, perdidas {}, durmio {} veces y se le guardaron {}, males {}", c.suyas, c.velocidades, c.intentos, c.para_ella, c.perdidas, c.dormida, c.guardadas, self.males));
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let q: Vec<u16> = a[..4].iter().map(|x| x.parse().expect("puerto")).collect();
    let op = a[4..].iter().filter_map(|x| x.split_once('=')).map(|(k, v)| (k.to_string(), v.parse().expect("numero"))).collect();
    let abre = |p: u16| UdpSocket::bind(("127.0.0.1", p)).expect("puerto ocupado");
    let (aire, cable) = (abre(q[0]), abre(q[2])); let (di, oye) = mpsc::channel(); let ya = Instant::now();
    for (s, k) in [(aire.try_clone().unwrap(), 0), (cable.try_clone().unwrap(), 1)] {
        let di = di.clone();
        std::thread::spawn(move || { let mut b = [0u8; 9000]; loop { if let Ok(n) = s.recv(&mut b) { let v = b[..n].to_vec(); if di.send(if k == 0 { De::Tarjeta(v) } else { De::Cable(v) }).is_err() { return } } } });
    }
    let pmk = [0, 3].map(|p| (p, clave_de_red(CONTRASENA, PUNTOS[p].nombre.as_bytes()))).into();
    let mut x = Aire { aire, tarjeta: q[1], cable, red: q[3], op, t0: ya, azar: 0x2545_F491_4F6C_DD1D, pmk, sec: 0, ficha: 0, cola: VecDeque::new(), vuela: None, faro: [ya; 5], inunda: ya, sta: Sta::default(), aut: None, pn_todos: 0, n: 0, c: Cuenta::default(), dicho: ya, males: 0, oye: vec![] };
    x.di("listo".into());
    loop {
        match oye.recv_timeout(Duration::from_millis(5)) {
            Ok(De::Tarjeta(mut b)) if b.len() >= 16 => {
                let ficha = u32::from_le_bytes(b[8..12].try_into().unwrap()); let n = u16::from_le_bytes([b[12], b[13]]) as usize;
                if b.len() < 16 + n { x.mal("recado cortado".into()); continue }
                match b[0] { b'T' => { let (canal, v, vr, cola) = (b[1], b[2], b[3], b[6]); x.manda(canal, v, vr, cola, ficha, &mut b[16..16 + n]) } b'A' => { x.c.oidas += b[6] as u64; x.oida(ficha, b[6] != 0) } _ => {} }
            }
            Ok(De::Cable(b)) => x.del_cable(&b),
            _ => {}
        }
        x.tiempo(); x.empuja();
    }
}
