//! El teclado y el panel táctil de los MacBook de 2008 a 2015, que van por USB: qué modelo es cada uno, cómo se le pide al panel que
//! cuente los dedos, dónde están en cada paquete, y qué hacen Fn y la fila de arriba del teclado.
//!
//! Los números (modelos, sitios dentro del paquete y medidas) son los que describe el controlador `wsp` de FreeBSD, de licencia BSD.
use crate::hid::Suceso;
use crate::{u16_en, Orden};

pub const FABRICANTE: u16 = 0x05AC;

// ------------------------------------------------------------------------------------------------ el panel
/// Las cuatro formas de paquete que ha habido.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo { Uno, Dos, Tres, Cuatro }
/// Un panel: su forma de paquete y sus límites, en sus unidades.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Panel { pub tipo: Tipo, x0: i32, x1: i32, y0: i32, y1: i32 }
/// Lo que mide, en micras. Todos miden casi lo mismo.
pub const ANCHO: i32 = 105_000;
pub const ALTO: i32 = 75_000;
pub const DEDOS: usize = 10;
/// Lo más que ocupa un paquete.
pub const PAQUETE: usize = 512;

/// Un paquete: los dedos, en micras desde la esquina de arriba a la izquierda, y si el panel está hundido (`None`: lo dice aparte).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Marco { pub n: usize, pub dedos: [(i32, i32); DEDOS], pub hundido: Option<bool> }

/// Cómo se cambia el panel de ratón a dedos: se lee un trozo de memoria suya, se cambia un byte y se le devuelve.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cambio { pub lee: Orden, pub escribe: Orden, pub n: usize, pub cual: usize, pub dedos: u8, pub raton: u8 }

/// Los modelos van de tres en tres: teclado americano, europeo y japonés.
const fn modelo(id: u16) -> Option<Panel> {
    match id {
        0x0223..=0x0225 => Some(Panel { tipo: Tipo::Uno, x0: -4824, x1: 5342, y0: -172, y1: 5820 }),
        0x0230..=0x0232 => Some(Panel { tipo: Tipo::Uno, x0: -4824, x1: 4824, y0: -172, y1: 4290 }),
        0x0236..=0x0238 => Some(Panel { tipo: Tipo::Dos, x0: -4460, x1: 5166, y0: -75, y1: 6700 }),
        0x0242..=0x0244 => Some(Panel { tipo: Tipo::Dos, x0: -4616, x1: 5112, y0: -142, y1: 5234 }),
        0x0245..=0x0247 => Some(Panel { tipo: Tipo::Dos, x0: -4415, x1: 5050, y0: -55, y1: 6680 }),
        0x023F..=0x0241 | 0x0249..=0x024E => Some(Panel { tipo: Tipo::Dos, x0: -4620, x1: 5140, y0: -150, y1: 6600 }),
        0x0252..=0x0254 | 0x0259..=0x025B | 0x0262..=0x0264 => Some(Panel { tipo: Tipo::Dos, x0: -4750, x1: 5280, y0: -150, y1: 6730 }),
        0x0290..=0x0292 => Some(Panel { tipo: Tipo::Tres, x0: -4620, x1: 5140, y0: -150, y1: 6600 }),
        0x0272..=0x0274 => Some(Panel { tipo: Tipo::Cuatro, x0: -4828, x1: 5345, y0: -203, y1: 6803 }),
        _ => None,
    }
}

impl Panel {
    pub fn de(id: (u16, u16)) -> Option<Panel> { if id.0 == FABRICANTE { modelo(id.1) } else { None } }
    /// El tipo 3 cuenta los dedos siempre.
    pub fn cambio(&self) -> Option<Cambio> {
        let (valor, interfaz, n, cual, dedos, raton) = match self.tipo {
            Tipo::Uno | Tipo::Dos => (0x0300, 0, 8, 0, 0x01, 0x08),
            Tipo::Tres => return None,
            Tipo::Cuatro => (0x0302, 2, 2, 1, 0x01, 0x00),
        };
        Some(Cambio { lee: Orden::nueva(0xA1, 1, valor, interfaz), escribe: Orden::nueva(0x21, 9, valor, interfaz), n, cual, dedos, raton })
    }
    /// Un paquete con dedos. `None`: no lo es (será el del ratón, o el del teclado).
    pub fn marco(&self, b: &[u8]) -> Option<Marco> {
        let (cabeza, salta, cada, boton) = match self.tipo {
            Tipo::Uno => (26, 0, 28, None),
            Tipo::Dos => (30, 0, 28, Some(15)),
            Tipo::Tres => (38, 0, 28, Some(23)),
            Tipo::Cuatro => (46, 2, 30, Some(31)),
        };
        // sin dedos manda solo la cabecera, por ejemplo al soltar el botón
        if b.len() < cabeza || !(b.len() - cabeza).is_multiple_of(cada) {
            return None;
        }
        let mut m = Marco { hundido: boton.map(|i| b[i] != 0), ..Marco::default() };
        for d in b[cabeza..].chunks_exact(cada) {
            let v = |i: usize| u16_en(d, salta + i) as i16 as i32;
            if v(16) == 0 || m.n == DEDOS {
                continue; // sin contacto: es un dedo que se acaba de levantar
            }
            let en = |v: i32, a: i32, b: i32, mide: i32| ((v.clamp(a, b) - a) as i64 * mide as i64 / (b - a) as i64) as i32;
            m.dedos[m.n] = (en(v(2), self.x0, self.x1, ANCHO), ALTO - en(v(4), self.y0, self.y1, ALTO));
            m.n += 1;
        }
        quita_pulgar(&mut m);
        Some(m)
    }
}
/// El pulgar que descansa abajo, para hacer clic, no cuenta si hay otro dedo bastante más arriba.
fn quita_pulgar(m: &mut Marco) {
    let alto = m.dedos[..m.n].iter().map(|d| d.1).min().unwrap_or(0);
    let mut n = 0;
    for i in 0..m.n {
        let d = m.dedos[i];
        if d.1 > ALTO - 14_000 && d.1 - alto > 20_000 {
            continue;
        }
        m.dedos[n] = d;
        n += 1;
    }
    m.dedos[n..].fill((0, 0));
    m.n = n;
}

// ------------------------------------------------------------------------------------------------ el teclado
/// Fn, como la cuenta `hid` en los teclados de Apple. No sale de aquí.
pub const FN: u8 = 0xBF;
/// Lo que hay pintado en la fila de arriba y no estaba en los teclados de PC. Las de sonido y música tienen ya su número.
pub const BAJA_BRILLO: u8 = 0xB4;
pub const SUBE_BRILLO: u8 = 0xB5;
pub const ESCRITORIO: u8 = 0xB6;
pub const INICIO: u8 = 0xB7;
pub const BAJA_LUZ: u8 = 0xB8;
pub const SUBE_LUZ: u8 = 0xB9;
const FILA: [u8; 12] = [BAJA_BRILLO, SUBE_BRILLO, ESCRITORIO, INICIO, BAJA_LUZ, SUBE_LUZ, 0xB2, 0xB0, 0xB3, 0x7F, 0x81, 0x80];

/// Lo que puede elegir el usuario, y lo que tiene el equipo.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Gustos {
    /// F1 a F12 son F1 a F12, y con Fn hacen lo que llevan pintado.
    pub efes: bool,
    /// Las teclas `º` y `<` salen al revés: se cambian (o se dejan de cambiar).
    pub cruzadas: bool,
    /// El teclado no tiene luz: F5 y F6 no llevan nada pintado.
    pub sin_luz: bool,
}

pub struct Teclas {
    /// Teclado europeo: la tecla de al lado del 1 y la de al lado de Mayús vienen con el número cambiado.
    europeo: bool,
    fn_: bool,
    modos: u8,
    /// Lo que se dijo al pulsar cada tecla: al soltarla hay que decir lo mismo, aunque entre medias se haya soltado Fn.
    dichas: [(u8, u8); 16],
}
impl Teclas {
    pub const fn nuevo(europeo: bool) -> Teclas { Teclas { europeo, fn_: false, modos: 0, dichas: [(0, 0); 16] } }

    pub fn pasa(&mut self, s: Suceso, g: Gustos, f: &mut impl FnMut(Suceso)) {
        let Suceso::Tecla { tecla, baja } = s else { return f(s) };
        if tecla == FN {
            self.fn_ = baja;
            return;
        }
        if tecla >= 0xE0 {
            let bit = 1 << (tecla & 7);
            self.modos = if baja { self.modos | bit } else { self.modos & !bit };
            return f(s);
        }
        let sale = if baja {
            let t = self.traduce(tecla, g);
            if t != tecla && let Some(d) = self.dichas.iter_mut().find(|d| d.0 == 0) {
                *d = (tecla, t);
            }
            t
        } else {
            self.dichas.iter_mut().find(|d| d.0 == tecla).map_or(tecla, |d| core::mem::take(d).1)
        };
        f(Suceso::Tecla { tecla: sale, baja });
    }
    fn traduce(&self, t: u8, g: Gustos) -> u8 {
        // Ctrl o Alt con una F son atajos de los programas, como Alt+F4
        const CON_CTRL_ALT: u8 = 0x55;
        match t {
            0x3E | 0x3F if g.sin_luz => t,
            0x3A..=0x45 if self.modos & CON_CTRL_ALT == 0 && self.fn_ == g.efes => FILA[(t - 0x3A) as usize],
            0x52 if self.fn_ => 0x4B, // arriba: Re Pág
            0x51 if self.fn_ => 0x4E,
            0x50 if self.fn_ => 0x4A, // izquierda: Inicio
            0x4F if self.fn_ => 0x4D,
            0x2A if self.fn_ => 0x4C, // borrar: Supr
            0x28 if self.fn_ => 0x49, // Intro: Insert
            0x35 if self.europeo != g.cruzadas => 0x64,
            0x64 if self.europeo != g.cruzadas => 0x35,
            _ => t,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::hid::{Clase, Hid};

    /// Un paquete como los de verdad: la cabecera y los dedos, dichos en milímetros desde arriba a la izquierda.
    pub fn paquete(p: &Panel, dedos: &[(i32, i32)], hundido: bool) -> Vec<u8> {
        let (cabeza, salta, cada, boton) = match p.tipo { Tipo::Uno => (26, 0, 28, 0), Tipo::Dos => (30, 0, 28, 15), Tipo::Tres => (38, 0, 28, 23), Tipo::Cuatro => (46, 2, 30, 31) };
        let mut b = vec![0u8; cabeza + dedos.len() * cada];
        if boton != 0 { b[boton] = hundido as u8 }
        for (i, (x, y)) in dedos.iter().enumerate() {
            let mut pon = |k: usize, v: i32| { let q = cabeza + i * cada + salta + k; if q + 2 <= b.len() { b[q..q + 2].copy_from_slice(&(v as i16).to_le_bytes()) } };
            pon(2, p.x0 + x * 1000 * (p.x1 - p.x0) / ANCHO);
            pon(4, p.y1 - y * 1000 * (p.y1 - p.y0) / ALTO);
            pon(16, 300);
        }
        b
    }
    #[test]
    fn modelos() {
        for (id, tipo) in [(0x0223, Tipo::Uno), (0x0237, Tipo::Dos), (0x0263, Tipo::Dos), (0x0291, Tipo::Tres), (0x0273, Tipo::Cuatro)] {
            assert_eq!(Panel::de((FABRICANTE, id)).unwrap().tipo, tipo, "{id:x}");
        }
        assert_eq!(Panel::de((FABRICANTE, 0x022A)), None, "el MacBook blanco de 2009 se queda como ratón");
        assert_eq!(Panel::de((0x046D, 0x0237)), None);
        assert_eq!(Panel::de((FABRICANTE, 0x0291)).unwrap().cambio(), None);
        let c = Panel::de((FABRICANTE, 0x0273)).unwrap().cambio().unwrap();
        assert_eq!((c.lee.bytes(2), c.escribe.bytes(2), c.cual, c.dedos, c.raton), ([0xA1, 1, 2, 3, 2, 0, 2, 0], [0x21, 9, 2, 3, 2, 0, 2, 0], 1, 1, 0));
        let c = Panel::de((FABRICANTE, 0x0237)).unwrap().cambio().unwrap();
        assert_eq!((c.lee.bytes(8), c.escribe.bytes(8), c.cual, c.dedos, c.raton), ([0xA1, 1, 0, 3, 0, 0, 8, 0], [0x21, 9, 0, 3, 0, 0, 8, 0], 0, 1, 8));
    }
    #[test]
    fn dedos_en_su_sitio() {
        for id in [0x0223, 0x0230, 0x0236, 0x023F, 0x0242, 0x0245, 0x0252, 0x0262, 0x0290, 0x0272] {
            let p = Panel::de((FABRICANTE, id)).unwrap();
            let m = p.marco(&paquete(&p, &[(20, 10), (50, 15)], true)).unwrap();
            assert_eq!(m.n, 2, "{id:x}");
            for (d, e) in m.dedos.iter().zip([(20_000, 10_000), (50_000, 15_000)]) {
                assert!((d.0 - e.0).abs() < 30 && (d.1 - e.1).abs() < 30, "{id:x}: {d:?} y no {e:?}");
            }
            assert_eq!(m.hundido, if p.tipo == Tipo::Uno { None } else { Some(true) });
            let vacio = p.marco(&paquete(&p, &[], false)).unwrap();
            assert_eq!(vacio.n, 0);
            assert_eq!(p.marco(&[2, 1, 0, 0]), None, "el paquete del botón");
            assert_eq!(p.marco(&[8, 0, 1, 1, 0, 0, 0, 0]), None, "el del ratón");
        }
    }
    #[test]
    fn dedo_levantado_y_pulgar() {
        let p = Panel::de((FABRICANTE, 0x0237)).unwrap();
        let mut b = paquete(&p, &[(20, 10), (50, 15)], false);
        b[30 + 16..30 + 18].fill(0);
        let m = p.marco(&b).unwrap();
        assert_eq!((m.n, m.dedos[0].0 / 1000), (1, 49));
        // el pulgar abajo y el índice arriba: manda el índice
        let m = p.marco(&paquete(&p, &[(40, 70), (55, 30)], true)).unwrap();
        assert_eq!((m.n, m.dedos[0].0 > 54_000), (1, true));
        // los dos abajo, o a una altura parecida, son dos dedos
        assert_eq!(p.marco(&paquete(&p, &[(40, 70), (55, 66)], true)).unwrap().n, 2);
        assert_eq!(p.marco(&paquete(&p, &[(40, 63), (55, 45)], true)).unwrap().n, 2);
    }
    #[test]
    fn paquetes_rotos() {
        let mut n = 7u64;
        for _ in 0..50_000 {
            let b: Vec<u8> = (0..(n % 540) as usize).map(|_| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; n as u8 }).collect();
            n ^= n << 13; n ^= n >> 7; n ^= n << 17;
            for id in [0x0223, 0x0237, 0x0290, 0x0272] {
                if let Some(m) = Panel::de((FABRICANTE, id)).unwrap().marco(&b) {
                    assert!(m.n <= DEDOS && m.dedos.iter().all(|d| (0..=ANCHO).contains(&d.0) && (0..=ALTO).contains(&d.1)));
                }
            }
        }
    }

    /// Las ocho de control, seis teclas, Expulsar y Fn. Diez bytes.
    pub const TECLADO: [u8; 91] = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x95, 0x01, 0x75, 0x08, 0x81, 0x01,
        0x95, 0x05, 0x75, 0x01, 0x05, 0x08, 0x19, 0x01, 0x29, 0x05, 0x91, 0x02, 0x95, 0x01, 0x75, 0x03, 0x91, 0x01, 0x95, 0x06, 0x75, 0x08, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x05, 0x07, 0x19, 0x00,
        0x2A, 0xFF, 0x00, 0x81, 0x00, 0x05, 0x0C, 0x75, 0x01, 0x95, 0x01, 0x09, 0xB8, 0x25, 0x01, 0x81, 0x02, 0x95, 0x07, 0x81, 0x01, 0x05, 0xFF, 0x09, 0x03, 0x75, 0x08, 0x95, 0x01, 0x81, 0x02, 0xC0];
    /// El del MacBook Pro de 2009 (05ac:0237), tal como lo dio él mismo el 24/12/2026: el informe 1, de diez bytes contando su número, con
    /// Expulsar y Fn en el último (Fn es un campo de siete bits); el 0x52, con las teclas de música; y el 9, que no es de teclas.
    const EL_DE_2009: [u8; 156] = [
        0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x85, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x95, 0x01, 0x75, 0x08,
        0x81, 0x01, 0x95, 0x05, 0x75, 0x01, 0x05, 0x08, 0x19, 0x01, 0x29, 0x05, 0x91, 0x02, 0x95, 0x01, 0x75, 0x03, 0x91, 0x01, 0x95, 0x06, 0x75, 0x08, 0x15, 0x00, 0x26, 0xFF,
        0x00, 0x05, 0x07, 0x19, 0x00, 0x29, 0xFF, 0x81, 0x00, 0x05, 0x0C, 0x75, 0x01, 0x95, 0x01, 0x09, 0xB8, 0x15, 0x00, 0x25, 0x01, 0x81, 0x02, 0x05, 0xFF, 0x09, 0x03, 0x75,
        0x07, 0x95, 0x01, 0x81, 0x02, 0xC0, 0x05, 0x0C, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x52, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x01, 0x09, 0xCD, 0x81, 0x02, 0x09, 0xB3,
        0x81, 0x02, 0x09, 0xB4, 0x81, 0x02, 0x09, 0xB5, 0x81, 0x02, 0x09, 0xB6, 0x81, 0x02, 0x81, 0x01, 0x81, 0x01, 0x81, 0x01, 0x85, 0x09, 0x15, 0x00, 0x25, 0x01, 0x75, 0x08,
        0x95, 0x01, 0x06, 0x01, 0xFF, 0x09, 0x0B, 0xB1, 0x02, 0x75, 0x08, 0x95, 0x02, 0xB1, 0x01, 0xC0,
    ];
    /// `b`: como si no llevara número.
    fn escribe(h: &mut Hid, t: &mut Teclas, g: Gustos, b: [u8; 10]) -> Vec<(u8, bool)> {
        let mut v = vec![];
        let b = if h.numero() == 0 { b } else { [h.numero(), b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8] & 1 | ((b[9] != 0) as u8) << 1] };
        h.informe(&b, |s| t.pasa(s, g, &mut |s| if let Suceso::Tecla { tecla, baja } = s { v.push((tecla, baja)) }));
        v
    }
    fn teclados() -> [Hid; 2] {
        [(&TECLADO[..], 0), (&EL_DE_2009, 1)].map(|(d, n)| {
            let mut h = Hid::de_apple();
            h.describe(d);
            assert_eq!((h.clase(), h.con_sonido(), h.largo(), h.numero(), h.numero_luces()), (Clase::Teclado, true, 10, n, n));
            h
        })
    }
    /// Lo que llegó del Mac de verdad el 24/12/2026: el primer byte y el cuarto con algo, y al soltar la tecla, solo el primero.
    #[test]
    fn el_de_2009() {
        let [_, mut h] = teclados();
        let mut v = vec![];
        h.informe(&[1, 0, 0, 0x2C, 0, 0, 0, 0, 0, 0], |s| v.push(s));
        h.informe(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0], |s| v.push(s));
        assert_eq!(v, [Suceso::Tecla { tecla: 0x2C, baja: true }, Suceso::Tecla { tecla: 0x2C, baja: false }]);
        // las teclas de música van en otro informe, que no toca las que haya pulsadas
        v.clear();
        h.informe(&[1, 2, 0, 0x04, 0, 0, 0, 0, 0, 0], |s| v.push(s));
        assert_eq!(v, [Suceso::Tecla { tecla: 0xE1, baja: true }, Suceso::Tecla { tecla: 0x04, baja: true }]);
        v.clear();
        h.informe(&[0x52, 1], |s| v.push(s));
        h.informe(&[0x52, 0], |s| v.push(s));
        assert!(!v.contains(&Suceso::Tecla { tecla: 0x04, baja: false }) && !v.contains(&Suceso::Tecla { tecla: 0xE1, baja: false }), "{v:?}");
    }
    /// Fn, en cualquiera de las páginas donde la pone Apple.
    #[test]
    fn paginas_de_fn() {
        let d = EL_DE_2009;
        let i = d.windows(4).position(|x| x == [0x05, 0xFF, 0x09, 0x03]).unwrap();
        for pagina in [&[0x05, 0xFF][..], &[0x06, 0x00, 0xFF], &[0x06, 0x01, 0xFF]] {
            let mut h = Hid::de_apple();
            h.describe(&[&d[..i], pagina, &d[i + 2..]].concat());
            let mut v = vec![];
            h.informe(&[1, 0, 0, 0x52, 0, 0, 0, 0, 0, 2], |s| v.push(s));
            assert_eq!(v, [Suceso::Tecla { tecla: FN, baja: true }, Suceso::Tecla { tecla: 0x52, baja: true }], "{pagina:x?}");
        }
    }
    #[test]
    fn fn_y_la_fila_de_arriba() { teclados().into_iter().for_each(fila) }
    fn fila(mut h: Hid) {
        let (mut t, g) = (Teclas::nuevo(false), Gustos::default());
        let mut e = |b| escribe(&mut h, &mut t, g, b);
        assert_eq!(e([0, 0, 0x3A, 0, 0, 0, 0, 0, 0, 0]), [(BAJA_BRILLO, true)]);
        assert_eq!(e([0; 10]), [(BAJA_BRILLO, false)]);
        assert_eq!(e([0, 0, 0, 0, 0, 0, 0, 0, 0, 1]), []);
        assert_eq!(e([0, 0, 0x3E, 0, 0, 0, 0, 0, 0, 1]), [(0x3E, true)], "Fn+F5 es F5");
        assert_eq!(e([0, 0, 0x3E, 0, 0, 0, 0, 0, 0, 0]), [], "se suelta Fn antes que F5");
        assert_eq!(e([0; 10]), [(0x3E, false)]);
        assert_eq!(e([4, 0, 0x3D, 0, 0, 0, 0, 0, 0, 0]), [(0xE2, true), (0x3D, true)], "Alt+F4");
        assert_eq!(e([0; 10]), [(0x3D, false), (0xE2, false)]);
        // Fn y arriba: Re Pág, y se suelta como Re Pág aunque Fn ya no esté
        assert_eq!(e([0, 0, 0x52, 0, 0, 0, 0, 0, 0, 2]), [(0x4B, true)]);
        assert_eq!(e([0; 10]), [(0x4B, false)]);
        assert_eq!(e([0, 0, 0x2A, 0, 0, 0, 0, 0, 0, 1]), [(0x4C, true)]);
        assert_eq!(e([0; 10]), [(0x4C, false)]);
        // Expulsar hace la captura, que en estos teclados no tiene tecla
        assert_eq!(e([0, 0, 0, 0, 0, 0, 0, 0, 1, 0]), [(0x46, true)]);
        assert_eq!(e([0; 10]), [(0x46, false)]);
        let mut e = |b| escribe(&mut h, &mut t, Gustos { efes: true, ..g }, b);
        assert_eq!(e([0, 0, 0x45, 0, 0, 0, 0, 0, 0, 0]), [(0x45, true)]);
        assert_eq!(e([0; 10]), [(0x45, false)]);
        assert_eq!(e([0, 0, 0x45, 0, 0, 0, 0, 0, 0, 1]), [(0x80, true)]);
        let mut e = |b| escribe(&mut h, &mut t, Gustos { sin_luz: true, ..g }, b);
        assert_eq!(e([0; 10]), [(0x80, false)]);
        assert_eq!(e([0, 0, 0x3E, 0, 0, 0, 0, 0, 0, 0]), [(0x3E, true)], "sin luz, F5 es F5");
    }
    #[test]
    fn teclado_europeo() { teclados().into_iter().for_each(europeo) }
    fn europeo(mut h: Hid) {
        let mut t = Teclas::nuevo(true);
        assert_eq!(escribe(&mut h, &mut t, Gustos::default(), [0, 0, 0x35, 0x64, 0, 0, 0, 0, 0, 0]), [(0x64, true), (0x35, true)]);
        assert_eq!(escribe(&mut h, &mut t, Gustos::default(), [0; 10]), [(0x64, false), (0x35, false)]);
        assert_eq!(escribe(&mut h, &mut t, Gustos { cruzadas: true, ..Gustos::default() }, [0, 0, 0x35, 0, 0, 0, 0, 0, 0, 0]), [(0x35, true)]);
        let mut t = Teclas::nuevo(false);
        escribe(&mut h, &mut t, Gustos::default(), [0; 10]);
        assert_eq!(escribe(&mut h, &mut t, Gustos::default(), [0, 0, 0x35, 0, 0, 0, 0, 0, 0, 0]), [(0x35, true)]);
    }
}
