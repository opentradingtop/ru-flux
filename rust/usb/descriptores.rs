//! Qué es un dispositivo: de sus descriptores salen las funciones que el sistema sabe usar.
use crate::serie::Chip;
use crate::{u16_en, Lista};

/// Un canal de datos del dispositivo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Punto {
    pub num: u8,
    /// Los datos vienen del aparato.
    pub entra: bool,
    pub clase: Clase,
    /// Cuántos bytes caben en un paquete.
    pub paquete: u16,
    pub cada: u8,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clase { Control, Continua, Masiva, Aviso }
impl Punto {
    /// El canal por el que van las órdenes, que tienen todos.
    pub const fn cero(paquete: u16) -> Punto { Punto { num: 0, entra: false, clase: Clase::Control, paquete, cada: 0 } }
    pub(crate) fn de(x: &[u8]) -> Option<Punto> {
        let (d, a) = (*x.get(2)?, *x.get(3)?);
        let clase = match a & 3 { 1 => Clase::Continua, 2 => Clase::Masiva, 3 => Clase::Aviso, _ => return None };
        let paquete = u16_en(x, 4) & 0x7FF;
        (d & 15 != 0 && paquete != 0).then_some(Punto { num: d & 15, entra: d & 0x80 != 0, clase, paquete, cada: x.get(6).copied().unwrap_or(0) })
    }
    /// La dirección, como la escribe el propio dispositivo.
    pub fn dir(&self) -> u16 { self.num as u16 | (self.entra as u16) << 7 }
}

/// Teclado, ratón, mando... `basico` es el teclado de los 8 bytes de siempre. `pais`: la distribución que dice tener un teclado; 13 es la
/// europea, con una tecla más al lado de Mayús.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hid { pub interfaz: u8, pub basico: bool, pub punto: Punto, pub informe_n: u16, pub pais: u8 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Par { pub viene: Punto, pub va: Punto }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Disco { pub interfaz: u8, pub par: Par }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Impresora { pub interfaz: u8, pub alterna: u8, pub va: Punto }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TipoRed { Rndis, Ecm, Iphone }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Red {
    pub tipo: TipoRed,
    pub control: u8,
    pub datos: u8,
    /// Con qué ajuste de la interfaz se abren los datos.
    pub alterna: u8,
    /// Qué texto del aparato lleva la dirección de red.
    pub texto_mac: u8,
    pub par: Par,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Serie { pub chip: Chip, pub control: u8, pub datos: u8, pub par: Par }

/// Un lector de huella Validity VFS5011: por dónde van las órdenes, por dónde contesta y por dónde manda los datos.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Huella { pub par: Par, pub datos: Punto }
pub const VFS5011: (u16, u16) = (0x138A, 0x0011);

pub struct Funciones {
    /// Con qué valor se elige esta configuración.
    pub valor: u8,
    pub hid: Lista<Hid, 4>,
    pub disco: Option<Disco>,
    pub impresora: Option<Impresora>,
    pub hub: bool,
    pub red: Option<Red>,
    /// El canal de datos del iPhone (usbmux).
    pub mux: Option<Par>,
    pub series: Lista<Serie, 4>,
    pub huella: Option<Huella>,
}

/// Recorre los descriptores, uno detrás de otro: (tipo, bytes). Si uno dice medir menos de 2 o más de lo que queda, se acaba.
pub fn cada(c: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut r = c;
    core::iter::from_fn(move || {
        let n = *r.first()? as usize;
        if n < 2 || n > r.len() {
            return None;
        }
        let (x, resto) = r.split_at(n);
        r = resto;
        Some((x[1], x))
    })
}

fn es_iphone(c: (u8, u8, u8)) -> bool { c == (0xFF, 0xFD, 1) }
fn red_de(c: (u8, u8, u8)) -> Option<TipoRed> {
    match c {
        (2, 2, 0xFF) | (0xE0, 1, 3) | (0xEF, 4, 1) => Some(TipoRed::Rndis),
        (2, 6, _) => Some(TipoRed::Ecm),
        _ => None,
    }
}

/// Qué hay en una configuración: (algo conocido, red). Un iPhone o un adaptador de red traen varias y hay que elegir.
pub fn ojea(c: &[u8]) -> (bool, bool) {
    let (mut conocido, mut red) = (false, false);
    for (_, x) in cada(c).filter(|(t, x)| *t == 4 && x.len() >= 9) {
        let cl = (x[5], x[6], x[7]);
        conocido |= matches!(cl.0, 3 | 7 | 8 | 9 | 14);
        red |= matches!(cl.0, 0xE0 | 0xEF) || matches!((cl.0, cl.1), (2, 2) | (2, 6)) || es_iphone(cl);
    }
    (conocido, red)
}

/// A qué función pertenecen los canales que vienen a continuación.
#[derive(Clone, Copy, PartialEq)]
enum En { Nada, Hid(u8, bool), Disco(u8), Impresora(u8, u8), RedControl, RedDatos, Mux, SerieControl, SerieDatos(Chip, u8, u8) }

#[derive(Clone, Copy, Default)]
struct Pareja { viene: Option<Punto>, va: Option<Punto> }
impl Pareja {
    fn pon(&mut self, p: Punto) { (if p.entra { &mut self.viene } else { &mut self.va }).get_or_insert(p); }
    fn par(&self) -> Option<Par> { Some(Par { viene: self.viene?, va: self.va? }) }
}

fn huella(c: &[u8]) -> Option<Huella> {
    let busca = |num, entra| cada(c).filter(|(t, _)| *t == 5).filter_map(|(_, x)| Punto::de(x)).find(|p| p.num == num && p.entra == entra && p.clase == Clase::Masiva);
    Some(Huella { par: Par { va: busca(1, false)?, viene: busca(1, true)? }, datos: busca(2, true)? })
}
/// Las funciones de una configuración entera. `id` es el fabricante y el modelo, para los chips serie que no dicen lo que son.
pub fn funciones(c: &[u8], id: (u16, u16), version: u16) -> Funciones {
    let mut f = Funciones { valor: c.get(5).copied().unwrap_or(1), hid: Lista::nueva(), disco: None, impresora: None, hub: false, red: None, mux: None, series: Lista::nueva(), huella: None };
    if id == VFS5011 {
        f.huella = huella(c);
        return f;
    }
    let propio = Chip::de_id(id.0, id.1, version);
    let (mut en, mut informe_n, mut pais) = (En::Nada, 0, 0);
    let (mut disco, mut mux, mut red_par) = (Pareja::default(), Pareja::default(), Pareja::default());
    let mut red: Option<(TipoRed, u8, u8, u8, u8)> = None; // tipo, control, datos, alterna, texto
    let (mut cdc, mut serie) = (None::<u8>, Pareja::default()); // la interfaz de control serie que espera la de datos
    for (t, x) in cada(c) {
        match t {
            4 if x.len() >= 9 => {
                let (n, alt, cl) = (x[2], x[3], (x[5], x[6], x[7]));
                en = En::Nada;
                serie = Pareja::default();
                let sin_datos = red_par.par().is_none();
                let de_red = |t| red.is_some_and(|r| r.0 == t) && sin_datos;
                if alt != 0 {
                    // solo interesan los otros ajustes de la red: ahí es donde están sus canales
                    if (cl.0 == 0x0A && de_red(TipoRed::Ecm)) || (es_iphone(cl) && de_red(TipoRed::Iphone)) {
                        en = En::RedDatos;
                        red = red.map(|r| (r.0, r.1, n, alt, r.4));
                    }
                } else if es_iphone(cl) {
                    if red.is_none() { red = Some((TipoRed::Iphone, n, n, 0, 0)) }
                } else if let Some(tipo) = red_de(cl) && red.is_none() {
                    red = Some((tipo, n, 0, 0, 0));
                    en = En::RedControl;
                } else if cl.0 == 2 && cl.1 == 2 && cl.2 != 0xFF {
                    cdc = Some(n);
                    en = En::SerieControl;
                } else if cl.0 == 0x0A && let Some(control) = cdc.take() {
                    en = En::SerieDatos(Chip::Cdc, control, n);
                } else if cl.0 == 0x0A && red.is_some() && sin_datos {
                    en = En::RedDatos;
                    red = red.map(|r| (r.0, r.1, n, r.3, r.4));
                } else if cl.0 == 3 {
                    en = En::Hid(n, cl.1 == 1 && cl.2 == 1);
                    informe_n = 0;
                } else if cl.0 == 8 && cl.2 == 0x50 && f.disco.is_none() {
                    en = En::Disco(n);
                } else if cl.0 == 7 && cl.1 == 1 && matches!(cl.2, 1 | 2) && f.impresora.is_none() {
                    en = En::Impresora(n, alt);
                } else if cl.0 == 9 {
                    f.hub = true;
                } else if cl == (0xFF, 0xFE, 2) && f.mux.is_none() {
                    en = En::Mux;
                } else if let Some(chip) = propio && cl.0 == 0xFF {
                    en = En::SerieDatos(chip, n, n);
                }
            }
            0x21 if matches!(en, En::Hid(..)) => (informe_n, pais) = (u16_en(x, 7), x.get(4).copied().unwrap_or(0)),
            0x24 if en == En::RedControl && x.get(2) == Some(&0x0F) => red = red.map(|r| (r.0, r.1, r.2, r.3, x.get(3).copied().unwrap_or(0))),
            5 => {
                let Some(p) = Punto::de(x) else { continue };
                let masiva = p.clase == Clase::Masiva;
                match en {
                    En::Hid(interfaz, basico) if p.entra && p.clase == Clase::Aviso => {
                        f.hid.pon(Hid { interfaz, basico, punto: p, informe_n, pais });
                        en = En::Nada;
                    }
                    En::Disco(interfaz) if masiva => {
                        disco.pon(p);
                        f.disco = disco.par().map(|par| Disco { interfaz, par });
                    }
                    En::Impresora(interfaz, alterna) if masiva && !p.entra && f.impresora.is_none() => f.impresora = Some(Impresora { interfaz, alterna, va: p }),
                    En::RedDatos if masiva => red_par.pon(p),
                    En::Mux if masiva => {
                        mux.pon(p);
                        f.mux = mux.par();
                    }
                    En::SerieDatos(chip, control, datos) if masiva => {
                        serie.pon(p);
                        if let Some(par) = serie.par() {
                            f.series.pon(Serie { chip, control, datos, par });
                            en = En::Nada;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if let (Some((tipo, control, datos, alterna, texto_mac)), Some(par)) = (red, red_par.par()) {
        f.red = Some(Red { tipo, control, datos, alterna, texto_mac, par });
    }
    f
}

#[cfg(test)]
pub(crate) mod pruebas {
    use super::*;
    fn interfaz(n: u8, alt: u8, pts: u8, c: (u8, u8, u8)) -> Vec<u8> { vec![9, 4, n, alt, pts, c.0, c.1, c.2, 0] }
    fn punto(d: u8, a: u8, n: u16) -> Vec<u8> { vec![7, 5, d, a, n as u8, (n >> 8) as u8, 1] }
    fn config(trozos: &[Vec<u8>]) -> Vec<u8> {
        let mut c = vec![9, 2, 0, 0, 1, 1, 0, 0x80, 50];
        trozos.iter().for_each(|t| c.extend(t));
        let n = c.len() as u16;
        c[2..4].copy_from_slice(&n.to_le_bytes());
        c
    }
    const NADIE: (u16, u16) = (0, 0);

    /// Un G-MOUSE (u-blox 7, `1546:01a7`): CDC con su canal de avisos y los dos de datos.
    pub fn ublox() -> Vec<u8> {
        config(&[interfaz(0, 0, 1, (2, 2, 1)), vec![5, 0x24, 0, 0x10, 1], vec![4, 0x24, 2, 2], vec![5, 0x24, 6, 0, 1], vec![5, 0x24, 1, 3, 1], punto(0x83, 3, 64),
            interfaz(1, 0, 2, (0x0A, 0, 0xFF)), punto(0x01, 2, 64), punto(0x82, 2, 64)])
    }
    #[test]
    fn lector_de_huella() {
        let c = config(&[interfaz(0, 0, 5, (0xFF, 0, 0)), punto(0x01, 2, 64), punto(0x81, 2, 64), punto(0x82, 2, 64), punto(0x83, 3, 8), punto(0x84, 3, 8)]);
        let f = funciones(&c, VFS5011, 0x78);
        let h = f.huella.unwrap();
        assert!(h.par.va.dir() == 1 && h.par.viene.dir() == 0x81 && h.datos.dir() == 0x82 && f.disco.is_none() && f.series.cuantos() == 0);
        assert!(funciones(&c, (0x138A, 0x0050), 0).huella.is_none());
        let corta = config(&[interfaz(0, 0, 2, (0xFF, 0, 0)), punto(0x01, 2, 64), punto(0x81, 2, 64)]);
        assert!(funciones(&corta, VFS5011, 0).huella.is_none());
    }
    #[test]
    fn gps() {
        let f = funciones(&ublox(), (0x1546, 0x01A7), 0x0100);
        assert_eq!(f.series.cuantos(), 1);
        let s = *f.series.iter().next().unwrap();
        assert_eq!((s.chip, s.control, s.datos, s.par.viene.dir(), s.par.va.dir(), s.par.viene.paquete), (Chip::Cdc, 0, 1, 0x82, 1, 64));
        assert!(f.red.is_none() && f.hid.cuantos() == 0 && f.disco.is_none());
    }
    #[test]
    fn chips_sin_clase() {
        let c = config(&[interfaz(0, 0, 3, (0xFF, 0, 0)), punto(0x81, 3, 10), punto(0x02, 2, 64), punto(0x83, 2, 64)]);
        for (id, chip) in [((0x067B, 0x2303), Chip::Pl2303 { viejo: false }), ((0x10C4, 0xEA60), Chip::Cp210x), ((0x1A86, 0x7523), Chip::Ch340), ((0x0403, 0x6001), Chip::Ftdi { varios: false, nuevo: false })] {
            let f = funciones(&c, id, 0x0300);
            let s = f.series.iter().next().unwrap();
            assert_eq!((s.chip, s.par.va.num, s.par.viene.num), (chip, 2, 3), "{id:x?}");
        }
        assert_eq!(funciones(&c, NADIE, 0).series.cuantos(), 0, "un aparato desconocido no es un puerto serie");
    }
    #[test]
    fn teclado_con_raton_y_disco() {
        let c = config(&[interfaz(0, 0, 1, (3, 1, 1)), vec![9, 0x21, 0x11, 1, 0, 1, 0x22, 65, 0], punto(0x81, 3, 8), interfaz(1, 0, 1, (3, 1, 2)), vec![9, 0x21, 0x11, 1, 0, 1, 0x22, 0x34, 1], punto(0x82, 3, 5),
            interfaz(2, 0, 2, (8, 6, 0x50)), punto(0x83, 2, 512), punto(0x04, 2, 512)]);
        let f = funciones(&c, NADIE, 0);
        let h: Vec<_> = f.hid.iter().map(|h| (h.interfaz, h.basico, h.punto.num, h.informe_n)).collect();
        assert_eq!(h, [(0, true, 1, 65), (1, false, 2, 0x134)]);
        let d = f.disco.unwrap();
        assert_eq!((d.interfaz, d.par.viene.num, d.par.va.num), (2, 3, 4));
    }
    #[test]
    fn redes() {
        // adaptador CDC-ECM: la interfaz de datos sin canales, y otra vez, ya con ellos
        let c = config(&[interfaz(0, 0, 1, (2, 6, 0)), vec![13, 0x24, 0x0F, 4, 0, 0, 0, 0, 0xEA, 5, 0, 0, 0], punto(0x83, 3, 16), interfaz(1, 0, 0, (0x0A, 0, 0)), interfaz(1, 1, 2, (0x0A, 0, 0)), punto(0x81, 2, 512), punto(2, 2, 512)]);
        let r = funciones(&c, NADIE, 0).red.unwrap();
        assert_eq!((r.tipo, r.control, r.datos, r.alterna, r.texto_mac, r.par.va.num), (TipoRed::Ecm, 0, 1, 1, 4, 2));
        // móvil Android
        let c = config(&[interfaz(0, 0, 1, (0xE0, 1, 3)), punto(0x81, 3, 8), interfaz(1, 0, 2, (0x0A, 0, 0)), punto(0x82, 2, 512), punto(1, 2, 512)]);
        assert_eq!(funciones(&c, NADIE, 0).red.unwrap().tipo, TipoRed::Rndis);
        // iPhone: usbmux y red a la vez
        let c = config(&[interfaz(0, 0, 3, (6, 1, 1)), interfaz(1, 0, 2, (0xFF, 0xFE, 2)), punto(4, 2, 512), punto(0x85, 2, 512), interfaz(2, 0, 0, (0xFF, 0xFD, 1)), interfaz(2, 1, 2, (0xFF, 0xFD, 1)), punto(0x86, 2, 512), punto(5, 2, 512)]);
        let f = funciones(&c, (0x05AC, 0x12A8), 0);
        let r = f.red.unwrap();
        assert_eq!((r.tipo, r.datos, r.alterna, r.par.viene.num), (TipoRed::Iphone, 2, 1, 6));
        assert_eq!(f.mux.unwrap().va.num, 4);
        assert_eq!(ojea(&c), (false, true));
    }
    /// El módem del X220 tiene puertos serie y red en la misma configuración: cada interfaz de datos va con la suya.
    #[test]
    fn modem_con_serie_y_red() {
        let c = config(&[interfaz(0, 0, 1, (2, 2, 1)), punto(0x81, 3, 16), interfaz(1, 0, 2, (0x0A, 0, 0)), punto(0x82, 2, 512), punto(2, 2, 512), interfaz(2, 0, 1, (2, 6, 0)), punto(0x83, 3, 16),
            interfaz(3, 0, 0, (0x0A, 0, 0)), interfaz(3, 1, 2, (0x0A, 0, 0)), punto(0x84, 2, 512), punto(4, 2, 512), interfaz(4, 0, 1, (2, 2, 1)), punto(0x85, 3, 16), interfaz(5, 0, 2, (0x0A, 0, 0)), punto(0x86, 2, 512), punto(6, 2, 512)]);
        let f = funciones(&c, (0x0BDB, 0x1911), 0);
        assert_eq!(f.series.iter().map(|s| (s.control, s.datos, s.par.va.num)).collect::<Vec<_>>(), [(0, 1, 2), (4, 5, 6)]);
        assert_eq!(f.red.map(|r| (r.control, r.datos, r.par.va.num)), Some((2, 3, 4)));
    }
    /// Descriptores cortados o estropeados: se puede sacar poco, pero nunca se sale del sitio ni da vueltas para siempre.
    #[test]
    fn estropeados() {
        let bueno = ublox();
        for n in 0..bueno.len() {
            funciones(&bueno[..n], NADIE, 0);
            for v in [0, 1, 2, 4, 5, 0x24, 0x80, 0xFF] {
                let mut m = bueno.clone();
                m[n] = v;
                funciones(&m, (0x0403, 0x6001), 0);
                ojea(&m);
            }
        }
    }
}
