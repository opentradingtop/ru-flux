//! Lo que dice un receptor GPS (frases NMEA 0183) y lo que significa: dónde estamos, hacia dónde y a qué velocidad vamos, qué hora es
//! y qué satélites se ven. Sin `unsafe`, sin pedir memoria y con pruebas en el Mac (`make rust-probar`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
use core::fmt;
pub mod busca;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Red { Gps, Glonass, Galileo, Beidou, Qzss, Ayuda }
impl Red {
    pub fn letra(self) -> char { match self { Red::Gps => 'G', Red::Glonass => 'R', Red::Galileo => 'E', Red::Beidou => 'C', Red::Qzss => 'J', Red::Ayuda => 'S' } }
    pub fn nombre(self) -> &'static str { match self { Red::Gps => "GPS", Red::Glonass => "GLONASS", Red::Galileo => "Galileo", Red::Beidou => "BeiDou", Red::Qzss => "QZSS", Red::Ayuda => "SBAS" } }
    /// Por quién habla (`GP`, `GL`...) y el número: los de ayuda (EGNOS, WAAS) van mezclados con los GPS.
    fn de(quien: [u8; 2], num: u16) -> Red {
        match (&quien, num) {
            (b"GL", _) | (b"GN", 65..=99) => Red::Glonass,
            (b"GA", _) | (b"GN", 301..=336) => Red::Galileo,
            (b"GB" | b"BD", _) | (b"GN", 201..=264 | 401..=464) => Red::Beidou,
            (b"GQ" | b"QZ", _) | (_, 193..=200) => Red::Qzss,
            (_, 33..=64 | 120..=158) => Red::Ayuda,
            _ => Red::Gps,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sat {
    pub red: Red,
    pub num: u16,
    /// Grados sobre el horizonte y desde el norte; hay receptores que no los dicen hasta saber dónde están.
    pub alto: Option<u8>,
    pub rumbo: Option<u16>,
    /// Fuerza de la señal en dB-Hz; 0, se sabe que está pero no se oye.
    pub senal: u8,
    pub usado: bool,
    visto: u64,
    contado: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hora { pub anio: u16, pub mes: u8, pub dia: u8, pub h: u8, pub m: u8, pub s: u8, pub ms: u16 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fijo { No, Plano, Completo }

pub const SATS: usize = 48;
const CADUCA: u64 = 5000;
/// Lo último que se sabe. Las posiciones, en grados; al sur y al oeste, en negativo.
#[derive(Clone, Copy, Debug)]
pub struct Estado {
    pub fijo: Fijo,
    pub lat: f64,
    pub lon: f64,
    /// Metros sobre el mar, metros por segundo y grados desde el norte.
    pub altura: Option<f32>,
    pub velocidad: Option<f32>,
    pub rumbo: Option<f32>,
    pub pdop: Option<f32>,
    pub hdop: Option<f32>,
    pub vdop: Option<f32>,
    pub usados: u8,
    /// Hora universal.
    pub hora: Option<Hora>,
    error: Option<(f32, f32)>,
    sats: [Option<Sat>; SATS],
}
impl Estado {
    const NADA: Estado = Estado { fijo: Fijo::No, lat: 0.0, lon: 0.0, altura: None, velocidad: None, rumbo: None, pdop: None, hdop: None, vdop: None, usados: 0, hora: None, error: None, sats: [None; SATS] };
    pub fn sats(&self) -> impl Iterator<Item = &Sat> { self.sats.iter().flatten() }
    /// Cuántos metros nos podemos equivocar, en horizontal. Si el receptor no lo dice, se calcula con la colocación de los satélites.
    pub fn error(&self) -> Option<f32> { self.error.map(|e| e.0 * 2.0).or(self.hdop.map(|h| h * 5.0)).map(|e| e.max(1.0)) }
    pub fn error_altura(&self) -> Option<f32> { self.error.map(|e| e.1 * 2.0).or(self.vdop.map(|v| v * 5.0)).map(|e| e.max(1.0)) }
}

pub struct Gps {
    frase: [u8; 120],
    n: usize,
    dentro: bool,
    pub estado: Estado,
    /// Frases enteras y bien sumadas, y las que no. Con la velocidad del puerto mal puesta no sale ninguna buena.
    pub buenas: u32,
    pub malas: u32,
    /// Cuándo llegó la última buena.
    pub ultima: u64,
    /// La hora de la medida en curso y lo que ya se sabe de ella: 1 posición, 2 velocidad, 4 entregada.
    medida: (u32, u8),
    /// Medidas seguidas que han llegado sin velocidad: si el receptor no la manda, no se espera.
    solas: u8,
}
impl Gps {
    pub const fn nuevo() -> Gps { Gps { frase: [0; 120], n: 0, dentro: false, estado: Estado::NADA, buenas: 0, malas: 0, ultima: 0, medida: (u32::MAX, 0), solas: 0 } }
    /// Lo que ha llegado del receptor a los `ahora` milisegundos. `true`: hay una posición nueva, entera.
    pub fn mete(&mut self, b: &[u8], ahora: u64) -> bool {
        let mut nueva = false;
        for &c in b {
            match c {
                b'$' => (self.n, self.dentro) = (0, true),
                b'\r' | b'\n' => {
                    if self.dentro {
                        self.dentro = false;
                        let (f, n) = (self.frase, self.n);
                        match limpia(&f[..n]) {
                            Some(t) => {
                                self.buenas = self.buenas.saturating_add(1);
                                self.ultima = ahora;
                                nueva |= self.frase(t, ahora);
                            }
                            None => self.malas = self.malas.saturating_add(1),
                        }
                    }
                }
                0x20..=0x7E if self.dentro && self.n < self.frase.len() => {
                    self.frase[self.n] = c;
                    self.n += 1;
                }
                _ => {
                    self.malas = self.malas.saturating_add(self.dentro as u32);
                    self.dentro = false; // esto no es texto: la velocidad no es esa, o va en binario
                }
            }
        }
        nueva
    }
    /// Se ha desenchufado, o hace rato que no dice nada.
    pub fn calla(&mut self) { self.estado.fijo = Fijo::No; self.estado.sats = [None; SATS]; self.estado.usados = 0 }

    fn frase(&mut self, t: &str, ahora: u64) -> bool {
        let mut c = Campos(t.split(','));
        let Some(que) = c.0.next().filter(|q| q.len() == 5 && q.is_ascii()) else { return false };
        let quien = [que.as_bytes()[0], que.as_bytes()[1]];
        match &que[2..] {
            "RMC" => {
                let (hora, vale) = (c.texto(), c.texto() == "A");
                let donde = posicion(&mut c);
                let (nudos, rumbo, dia) = (c.numero(), c.numero(), c.texto());
                let antes = self.medida(hora);
                if let Some((h, m, s, ms)) = hora_de(hora) && let Some((dia, mes, anio)) = dia_de(dia) {
                    self.estado.hora = Some(Hora { anio, mes, dia, h, m, s, ms });
                }
                let Some((lat, lon)) = donde.filter(|_| vale) else { return self.pierde() };
                (self.estado.lat, self.estado.lon) = (lat, lon);
                self.estado.velocidad = nudos.map(|v| v * 1852.0 / 3600.0);
                self.estado.rumbo = rumbo.filter(|r| (0.0..=360.0).contains(r));
                if self.estado.fijo == Fijo::No {
                    self.estado.fijo = Fijo::Plano;
                }
                self.sabe(2) | antes
            }
            "GGA" => {
                let hora = c.texto();
                let donde = posicion(&mut c);
                let (calidad, usados, hdop, altura) = (c.entero(), c.entero(), c.numero(), c.numero());
                let antes = self.medida(hora);
                let Some((lat, lon)) = donde.filter(|_| calidad.is_some_and(|q| q > 0)) else { return self.pierde() };
                (self.estado.lat, self.estado.lon, self.estado.altura) = (lat, lon, altura);
                self.estado.usados = usados.unwrap_or(0).min(99) as u8;
                self.estado.hdop = hdop.filter(|h| *h < 99.0).or(self.estado.hdop);
                if self.estado.fijo == Fijo::No {
                    self.estado.fijo = if altura.is_some() { Fijo::Completo } else { Fijo::Plano };
                }
                self.sabe(1) | antes
            }
            "VTG" => {
                let rumbo = c.numero();
                let nudos = c.0.by_ref().nth(3).and_then(numero);
                if nudos.is_some() {
                    (self.estado.velocidad, self.estado.rumbo) = (nudos.map(|v| v * 1852.0 / 3600.0), rumbo.or(self.estado.rumbo));
                }
                false
            }
            "GSA" => {
                c.texto();
                let modo = c.entero();
                let mut nums = [0u16; 12];
                nums.iter_mut().for_each(|n| *n = c.entero().unwrap_or(0) as u16);
                let (p, h, v) = (c.numero(), c.numero(), c.numero());
                let red = c.entero();
                match modo {
                    Some(2) if self.estado.fijo != Fijo::No => self.estado.fijo = Fijo::Plano,
                    Some(3) if self.estado.fijo != Fijo::No => self.estado.fijo = Fijo::Completo,
                    _ => {}
                }
                let bien = |x: Option<f32>| x.filter(|x| *x > 0.0 && *x < 99.0);
                (self.estado.pdop, self.estado.hdop, self.estado.vdop) = (bien(p), bien(h).or(self.estado.hdop), bien(v));
                // los receptores nuevos dicen de qué red son; con los de antes se sabe por el número
                let quien = match red { Some(1) => *b"GP", Some(2) => *b"GL", Some(3) => *b"GA", Some(4) => *b"GB", Some(5) => *b"GQ", _ => quien };
                for n in nums.into_iter().filter(|n| *n > 0) {
                    let red = Red::de(quien, n);
                    if let Some(s) = self.estado.sats.iter_mut().flatten().find(|s| (s.red, s.num) == (red, n)) {
                        (s.usado, s.contado) = (true, ahora);
                    }
                }
                false
            }
            "GSV" => {
                let (_, _, _) = (c.texto(), c.texto(), c.texto());
                loop {
                    let Some(num) = c.0.next() else { break };
                    let Some(alto) = c.0.next() else { break }; // sobra uno: el tipo de señal
                    let (rumbo, senal) = (c.entero(), c.entero());
                    if let Some(num) = entero(num).filter(|n| (1..1000).contains(n)) {
                        self.sat(quien, num as u16, entero(alto), rumbo, senal, ahora);
                    }
                }
                self.estado.sats.iter_mut().for_each(|s| if s.is_some_and(|s| ahora.saturating_sub(s.visto) > CADUCA) { *s = None });
                self.estado.sats.iter_mut().flatten().for_each(|s| s.usado &= ahora.saturating_sub(s.contado) < CADUCA);
                false
            }
            "GST" => {
                let (lat, lon, alt) = (c.0.by_ref().nth(5).and_then(numero), c.numero(), c.numero());
                self.estado.error = match (lat, lon) { (Some(a), Some(b)) => Some((a.max(b), alt.unwrap_or(a.max(b) * 1.5))), _ => None };
                false
            }
            _ => false,
        }
    }
    fn sat(&mut self, quien: [u8; 2], num: u16, alto: Option<u32>, rumbo: Option<u32>, senal: Option<u32>, ahora: u64) {
        let red = Red::de(quien, num);
        let (alto, rumbo, senal) = (alto.filter(|a| *a <= 90).map(|a| a as u8), rumbo.filter(|r| *r <= 360).map(|r| r as u16), senal.unwrap_or(0).min(99) as u8);
        let hay = self.estado.sats.iter().position(|s| s.is_some_and(|s| (s.red, s.num) == (red, num)));
        let Some(i) = hay.or(self.estado.sats.iter().position(Option::is_none)) else { return };
        let s = self.estado.sats[i].get_or_insert(Sat { red, num, alto, rumbo, senal, usado: false, visto: ahora, contado: 0 });
        // si lo dicen dos veces seguidas es que se oye en dos frecuencias: vale la mejor
        s.senal = if hay.is_some() && ahora.saturating_sub(s.visto) < 400 { s.senal.max(senal) } else { senal };
        (s.alto, s.rumbo, s.visto) = (alto.or(s.alto), rumbo.or(s.rumbo), ahora);
    }
    /// Empieza a hablar de la medida de las `hora`. `true`: la anterior se quedó sin entregar.
    fn medida(&mut self, hora: &str) -> bool {
        let h = numero_grande(hora).unwrap_or(0);
        if h == self.medida.0 {
            return false;
        }
        let antes = self.medida.1;
        self.medida = (h, 0);
        self.solas = if antes & 3 == 3 || antes == 0 { 0 } else { self.solas.saturating_add(1).min(5) };
        antes & 4 == 0 && antes & 3 != 0 && self.estado.fijo != Fijo::No
    }
    /// De esta medida ya se sabe la posición (1) o la velocidad (2). Se entrega una vez, cuando están las dos.
    fn sabe(&mut self, que: u8) -> bool {
        self.medida.1 |= que;
        let entera = self.medida.1 & 3 == 3 || self.solas >= 3;
        let nueva = entera && self.medida.1 & 4 == 0;
        self.medida.1 |= if nueva { 4 } else { 0 };
        nueva
    }
    fn pierde(&mut self) -> bool {
        (self.estado.fijo, self.estado.usados, self.estado.velocidad, self.estado.rumbo) = (Fijo::No, 0, None, None);
        false
    }
}

struct Campos<'a>(core::str::Split<'a, char>);
impl<'a> Campos<'a> {
    fn texto(&mut self) -> &'a str { self.0.next().unwrap_or("") }
    fn numero(&mut self) -> Option<f32> { numero(self.texto()) }
    fn entero(&mut self) -> Option<u32> { entero(self.texto()) }
}
fn numero(t: &str) -> Option<f32> { t.parse().ok().filter(|v: &f32| v.is_finite()) }
fn entero(t: &str) -> Option<u32> { if t.is_empty() || !t.bytes().all(|c| c.is_ascii_digit()) { None } else { t.parse().ok() } }
/// `123519.00` como un solo número, para comparar.
fn numero_grande(t: &str) -> Option<u32> {
    let mut v = 0u32;
    for c in t.bytes().filter(|c| *c != b'.').take(9) {
        v = v.checked_mul(10)?.checked_add(c.checked_sub(b'0').filter(|d| *d < 10)? as u32)?;
    }
    (!t.is_empty()).then_some(v)
}
/// Quita la suma del final (`*6A`) si es la que toca.
fn limpia(f: &[u8]) -> Option<&str> {
    let i = f.iter().rposition(|c| *c == b'*')?;
    let suma = f[..i].iter().fold(0, |a, b| a ^ b);
    let dice = core::str::from_utf8(f.get(i + 1..i + 3)?).ok().and_then(|t| u8::from_str_radix(t, 16).ok())?;
    (suma == dice && f.len() == i + 3).then(|| core::str::from_utf8(&f[..i]).ok())?
}
/// `5333.0120,N,00959.6120,E`: grados y minutos, todo seguido.
fn posicion(c: &mut Campos) -> Option<(f64, f64)> {
    let mut una = |tope: f64, al_reves: &str, al_derecho: &str| {
        let (t, lado) = (c.texto(), c.texto());
        let v: f64 = t.parse().ok().filter(|v: &f64| v.is_finite() && *v >= 0.0 && *v < 18100.0)?;
        let grados = (v / 100.0) as u32 as f64;
        let minutos = v - grados * 100.0;
        let g = grados + minutos / 60.0;
        (minutos < 60.0 && g <= tope).then_some(())?;
        if lado == al_reves { Some(-g) } else if lado == al_derecho { Some(g) } else { None }
    };
    let (lat, lon) = (una(90.0, "S", "N"), una(180.0, "W", "E"));
    Some((lat?, lon?))
}
fn dos(t: &str, i: usize) -> Option<u8> { entero(t.get(i..i + 2)?).map(|v| v as u8) }
fn hora_de(t: &str) -> Option<(u8, u8, u8, u16)> {
    let (h, m, s) = (dos(t, 0)?, dos(t, 2)?, dos(t, 4)?);
    let ms = t.get(6..).and_then(|r| r.strip_prefix('.')).map_or(0, |r| r.bytes().chain(*b"000").take(3).fold(0, |a, c| a * 10 + (c.wrapping_sub(b'0') % 10) as u16));
    (h < 24 && m < 60 && s <= 60).then_some((h, m, s, ms))
}
fn dia_de(t: &str) -> Option<(u8, u8, u16)> {
    let (d, m, a) = (dos(t, 0)?, dos(t, 2)?, dos(t, 4)? as u16);
    ((1..=31).contains(&d) && (1..=12).contains(&m)).then_some((d, m, if a >= 80 { 1900 + a } else { 2000 + a }))
}

/// Una coordenada como la escriben las cartas: `53° 33' 00,7" N`.
pub struct Grados { pub v: f64, pub letras: [char; 2], pub coma: bool }
impl fmt::Display for Grados {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let d = (self.v.abs() * 36000.0 + 0.5) as u64; // en décimas de segundo
        let (g, m, s) = (d / 36000, d / 600 % 60, d % 600);
        write!(f, "{g}° {m:02}' {:02}{}{}\" {}", s / 10, if self.coma { ',' } else { '.' }, s % 10, self.letras[(self.v < 0.0) as usize])
    }
}

/// Seno de unos grados, con un error de menos de dos milésimas: es para dibujar.
pub fn seno(g: f32) -> f32 {
    let g = g % 360.0;
    let g = if g < 0.0 { g + 360.0 } else { g };
    let (x, signo) = if g < 180.0 { (g, 1.0) } else { (g - 180.0, -1.0) };
    let p = x * (180.0 - x);
    signo * 4.0 * p / (40500.0 - p)
}
/// Dónde va un satélite en un cielo redondo de radio 1 visto desde abajo, con el norte arriba: en el centro, encima de nosotros.
pub fn en_el_cielo(alto: u8, rumbo: u16) -> (f32, f32) {
    let r = (90 - alto.min(90)) as f32 / 90.0;
    (r * seno(rumbo as f32), -r * seno(rumbo as f32 + 90.0))
}
/// Los ocho rumbos, para quien no piensa en grados: 0 norte, 1 nordeste... 7 noroeste.
pub fn octavo(rumbo: f32) -> usize { ((rumbo % 360.0 + 382.5) / 45.0) as usize % 8 }

#[cfg(test)]
mod pruebas {
    use super::*;
    fn f(t: &str) -> String { format!("${t}*{:02X}\r\n", t.bytes().fold(0, |a, b| a ^ b)) }
    /// Un segundo de un u-blox 7, como sale de fábrica.
    fn segundo(s: u32, vale: bool) -> String {
        let v = if vale { "A" } else { "V" };
        let p = if vale { "5333.01234,N,00959.61234,E" } else { ",,," };
        [format!("GPRMC,1235{s:02}.00,{v},{p},5.400,084.4,141226,,,{}", if vale { "A" } else { "N" }), "GPVTG,084.4,T,,M,5.400,N,10.001,K,A".into(),
         format!("GPGGA,1235{s:02}.00,{p},{},08,0.9,12.4,M,45.0,M,,", vale as u8), "GPGSA,A,3,02,05,12,15,25,29,,,,,,,1.8,0.9,1.5".into(),
         "GPGSV,3,1,09,02,45,120,38,05,60,210,42,12,20,050,30,15,10,300,".into(), "GPGSV,3,2,09,25,75,010,45,29,33,270,33,30,05,180,12,33,28,200,35".into(),
         "GPGSV,3,3,09,18,02,090,".into(), format!("GPGLL,{p},1235{s:02}.00,{v},A")].iter().map(|t| f(t)).collect()
    }
    #[test]
    fn un_ublox_7() {
        let mut g = Gps::nuevo();
        assert!(!g.mete(segundo(10, false).as_bytes(), 1000));
        assert_eq!((g.estado.fijo, g.buenas, g.malas), (Fijo::No, 8, 0));
        // a trozos de 7 bytes: da igual cómo lleguen. Una posición por segundo, ni más ni menos
        let mut veces = 0;
        for s in 11..14 {
            for t in segundo(s, true).as_bytes().chunks(7) {
                veces += g.mete(t, s as u64 * 1000) as u32;
            }
        }
        assert_eq!(veces, 3);
        let e = &g.estado;
        assert_eq!((e.fijo, e.usados, e.altura, e.hdop), (Fijo::Completo, 8, Some(12.4), Some(0.9)));
        assert!((e.lat - 53.550_205_67).abs() < 1e-7 && (e.lon - 9.993_539).abs() < 1e-7, "{} {}", e.lat, e.lon);
        assert!((e.velocidad.unwrap() - 2.778).abs() < 0.001 && e.rumbo == Some(84.4));
        assert_eq!(e.hora, Some(Hora { anio: 2026, mes: 12, dia: 14, h: 12, m: 35, s: 13, ms: 0 }));
        assert_eq!((e.sats().count(), e.sats().filter(|s| s.usado).count()), (9, 6));
        let s = e.sats().find(|s| s.num == 33).unwrap();
        assert_eq!((s.red, s.alto, s.rumbo, s.senal, s.usado), (Red::Ayuda, Some(28), Some(200), 35, false));
        assert_eq!(e.error(), Some(4.5));
        // al perder la señal se dice enseguida, y los satélites que dejan de verse se van
        assert!(!g.mete(segundo(14, false).as_bytes(), 14000));
        assert_eq!((g.estado.fijo, g.estado.velocidad), (Fijo::No, None));
        g.mete(f("GPGSV,1,1,01,02,45,120,38").as_bytes(), 30000);
        assert_eq!(g.estado.sats().count(), 1);
    }
    #[test]
    fn varias_redes() {
        let mut g = Gps::nuevo();
        let t = [f("GNRMC,080000.500,A,3352.1280,S,15112.5580,E,0.01,,010124,,,A"), f("GPGSV,1,1,02,02,45,120,38,05,60,210,42,1"), f("GLGSV,1,1,01,70,30,100,25,1"), f("GAGSV,1,1,01,07,15,045,31,7"),
            f("GBGSV,1,1,01,11,50,300,40,1"), f("GNGSA,A,3,02,05,,,,,,,,,,,1.2,0.7,1.0,1"), f("GNGSA,A,3,70,,,,,,,,,,,,1.2,0.7,1.0,2"), f("GNGSA,A,3,07,,,,,,,,,,,,1.2,0.7,1.0,3"), f("GNGGA,080000.500,3352.1280,S,15112.5580,E,1,12,0.7,58.1,M,19.6,M,,"),
            f("GNGST,080000.500,12,,,,1.5,2.0,3.5")].concat();
        assert!(g.mete(t.as_bytes(), 1));
        let e = &g.estado;
        assert!((e.lat + 33.8688).abs() < 1e-6 && (e.lon - 151.2093).abs() < 1e-6);
        let mut redes: Vec<_> = e.sats().filter(|s| s.usado).map(|s| (s.red, s.num)).collect();
        redes.sort();
        assert_eq!(redes, [(Red::Gps, 2), (Red::Gps, 5), (Red::Glonass, 70), (Red::Galileo, 7)]);
        assert_eq!((e.sats().count(), e.error(), e.error_altura(), e.hora.unwrap().ms, e.rumbo), (5, Some(4.0), Some(7.0), 500, None));
    }
    #[test]
    fn sin_rmc_o_sin_gga() {
        // hay receptores que solo mandan una de las dos: a la cuarta ya no se espera a la otra
        for t in ["GPGGA,0000SS,5333.0,N,00959.0,E,1,05,1.0,3.0,M,,M,,", "GPRMC,0000SS,A,5333.0,N,00959.0,E,1.0,90.0,010126,,"] {
            let mut g = Gps::nuevo();
            let n: u32 = (10..20).map(|s| g.mete(f(&t.replace("SS", &s.to_string())).as_bytes(), s * 1000) as u32).sum();
            assert!((9..=10).contains(&n), "{n}");
        }
    }
    #[test]
    fn basura() {
        let mut g = Gps::nuevo();
        // velocidad equivocada, suma equivocada, binario de u-blox, frases cortadas o larguísimas
        g.mete(&(0..4000u32).map(|i| (i * 7919 >> 3) as u8).collect::<Vec<_>>(), 1);
        g.mete(b"$GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W*6B\r\n", 1);
        g.mete(b"\xB5\x62\x01\x07\x5C\x00$GPGGA\r\n$$$*00\r\n$*\r\n$,,,,,,,*2C\r\n", 1);
        g.mete(&[b'$'; 500], 1);
        g.mete(&[&b"$"[..], &[b'9'; 4000], b"\r\n"].concat(), 1);
        assert_eq!((g.estado.fijo, g.estado.sats().count()), (Fijo::No, 0));
        for t in ["GPGGA,,,,,,,,,,,,,,", "GPRMC,999999,A,9960.0,N,19000.0,E,x,y,320026,,", "GPGSV,1,1,99,999,99,999,999", "GPGSA,,,,,", "GPGGA,1,5333,N,-959,E,1,-3,nan,inf", "GNGSV,é,é,é", "GPRMC"] {
            g.mete(f(t).as_bytes(), 2);
        }
        assert_eq!((g.estado.fijo, g.estado.hora), (Fijo::No, None));
        // y después de todo eso, entiende lo bueno
        assert!(g.mete(b"$GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W*6A\r\n$GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,*47\r\n", 3));
        assert_eq!(g.estado.hora.unwrap().anio, 1994);
    }
    #[test]
    fn cielo() {
        for g in -400..800 {
            assert!((seno(g as f32) - (g as f32).to_radians().sin()).abs() < 0.002, "{g}");
        }
        let cerca = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        assert!(cerca(en_el_cielo(90, 123), (0.0, 0.0)) && cerca(en_el_cielo(0, 0), (0.0, -1.0)) && cerca(en_el_cielo(45, 90), (0.5, 0.0)) && cerca(en_el_cielo(0, 225), (-0.707, 0.707)));
        assert_eq!([0.0, 22.0, 23.0, 84.4, 180.0, 270.0, 337.0, 338.0, 360.0].map(octavo), [0, 0, 1, 2, 4, 6, 7, 0, 0]);
    }
    #[test]
    fn coordenadas() {
        let t = |v, l, coma| Grados { v, letras: l, coma }.to_string();
        assert_eq!(t(53.550_205_67, ['N', 'S'], true), "53° 33' 00,7\" N");
        assert_eq!(t(-0.999_999, ['E', 'W'], false), "1° 00' 00.0\" W");
    }
}
