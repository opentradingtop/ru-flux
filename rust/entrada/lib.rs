//! Teclado y ratón, sin tocar el equipo: qué letra da cada tecla en cada distribución, y qué dicen los bytes que mandan los
//! teclados y ratones PS/2. Las teclas se nombran con los códigos USB. Se prueba en el Mac (`make rust-probar`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod alps;
pub mod panel;
pub mod thinkpad;

pub const M_MAYUS: u32 = 1;
pub const M_CTRL: u32 = 2;
pub const M_ALTGR: u32 = 8;
pub const M_BLOQ: u32 = 64;

// teclas muertas: esperan a la letra siguiente para ponerle el acento
const AGUDO: char = '\u{E001}';
const GRAVE: char = '\u{E002}';
const CIRCUNFLEJO: char = '\u{E003}';
const DIERESIS: char = '\u{E004}';

#[derive(Clone, Copy, PartialEq)]
pub enum Distribucion { Us, Es, De }

/// Las teclas 0x2D a 0x38, de izquierda a derecha y de arriba abajo: solas, con Mayús y con AltGr (espacio: no da nada propio).
const US: [[char; 12]; 2] = [['-', '=', '[', ']', '\\', '\\', ';', '\'', '`', ',', '.', '/'], ['_', '+', '{', '}', '|', '|', ':', '"', '~', '<', '>', '?']];
const ES: [[char; 12]; 3] = [
    ['\'', '¡', GRAVE, '+', 'ç', 'ç', 'ñ', AGUDO, 'º', ',', '.', '-'],
    ['?', '¿', CIRCUNFLEJO, '*', 'Ç', 'Ç', 'Ñ', DIERESIS, 'ª', ';', ':', '_'],
    [' ', ' ', '[', ']', '}', '}', ' ', '{', '\\', ' ', ' ', ' '],
];
const DE: [[char; 12]; 3] = [
    ['ß', AGUDO, 'ü', '+', '#', '#', 'ö', 'ä', CIRCUNFLEJO, ',', '.', '-'],
    ['?', GRAVE, 'Ü', '*', '\'', '\'', 'Ö', 'Ä', '°', ';', ':', '_'],
    ['\\', ' ', ' ', '~', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' '],
];
const NUMEROS: &[u8; 10] = b"1234567890";
const NUMEROS_US: [char; 10] = ['!', '@', '#', '$', '%', '^', '&', '*', '(', ')'];
const NUMEROS_ES: [char; 10] = ['!', '"', '·', '$', '%', '&', '/', '(', ')', '='];
const NUMEROS_ALTGR: [char; 10] = ['|', '@', '#', '~', ' ', '¬', ' ', ' ', ' ', ' '];
const NUMEROS_DE: [char; 10] = ['!', '"', '§', '$', '%', '&', '/', '(', ')', '='];
const NUMEROS_ALTGR_DE: [char; 10] = [' ', '²', '³', ' ', ' ', ' ', '{', '[', ']', '}'];

/// Lo que da la tecla `u`, sin combinar acentos. `None` si no escribe nada.
fn letra_de(u: u8, modos: u32, d: Distribucion) -> Option<char> {
    let aleman = d == Distribucion::De;
    let altgr = modos & M_ALTGR != 0 && d != Distribucion::Us;
    let mut mayus = modos & M_MAYUS != 0;
    if modos & M_BLOQ != 0 && (matches!(u, 0x04..=0x1D | 0x33) || if aleman { matches!(u, 0x2F | 0x34) } else { matches!(u, 0x31 | 0x32) }) {
        mayus = !mayus; // Bloq Mayús solo cambia las letras (también ñ y ç, y ü, ö y ä)
    }
    let i = mayus as usize;
    let con_altgr = |c: char, normal: char| if altgr && c != ' ' { c } else { normal };
    Some(match u {
        0x28 | 0x58 => '\n',
        0x29 => '\x1B',
        0x2A => '\x08',
        0x2B => '\t',
        0x2C => ' ',
        0x4C => '\x7F',
        0x54..=0x57 => ['/', '*', '-', '+'][u as usize - 0x54],
        0x59..=0x62 => NUMEROS[u as usize - 0x59] as char,
        0x63 => if aleman { ',' } else { '.' },
        0x64 if altgr && aleman => '|',
        0x64 => ['<', '>'][i],
        0x08 if altgr => '€',
        0x14 if altgr && aleman => '@',
        0x10 if altgr && aleman => 'µ',
        // la Z y la Y, cambiadas de sitio
        0x1C if aleman => ['z', 'Z'][i],
        0x1D if aleman => ['y', 'Y'][i],
        0x04..=0x1D => (if mayus { b'A' } else { b'a' } + u - 4) as char,
        0x1E..=0x27 => {
            let k = u as usize - 0x1E;
            let normal = match (mayus, d) {
                (false, _) => NUMEROS[k] as char,
                (true, Distribucion::Us) => NUMEROS_US[k],
                (true, Distribucion::Es) => NUMEROS_ES[k],
                (true, Distribucion::De) => NUMEROS_DE[k],
            };
            con_altgr(if aleman { NUMEROS_ALTGR_DE[k] } else { NUMEROS_ALTGR[k] }, normal)
        }
        0x2D..=0x38 => {
            let k = u as usize - 0x2D;
            match d {
                Distribucion::Us => US[i][k],
                Distribucion::Es => con_altgr(ES[2][k], ES[i][k]),
                Distribucion::De => con_altgr(DE[2][k], DE[i][k]),
            }
        }
        _ => return None,
    })
}

/// Pone el acento `a` a la letra `c`. Si no hay una letra así, deja la letra.
fn acentua(a: char, c: char) -> char {
    const VOCALES: &str = "aeiouAEIOU";
    let (con, solo) = match a {
        AGUDO => ("áéíóúÁÉÍÓÚ", '´'),
        GRAVE => ("àèìòùÀÈÌÒÙ", '`'),
        CIRCUNFLEJO => ("âêîôûÂÊÎÔÛ", '^'),
        _ => ("äëïöüÄËÏÖÜ", '¨'),
    };
    if c == ' ' {
        return solo;
    }
    VOCALES.chars().position(|v| v == c).and_then(|i| con.chars().nth(i)).unwrap_or(c)
}

/// Convierte teclas en letras, recordando el acento pendiente.
pub struct Teclado { acento: Option<char> }
impl Teclado {
    pub const fn nuevo() -> Self { Teclado { acento: None } }
    /// La letra (Unicode) que da la tecla, o 0. Con Ctrl, las letras dan su código de control (Ctrl+C es 3).
    pub fn letra(&mut self, u: u8, modos: u32, d: Distribucion) -> u32 {
        if u == 0x49 {
            // Insert: con Mayús pega y con Ctrl copia, como en Linux y Windows
            return if modos & M_MAYUS != 0 { 22 } else if modos & M_CTRL != 0 { 3 } else { 0 };
        }
        let Some(c) = letra_de(u, modos, d) else { return 0 };
        if matches!(c, '\n' | '\x08' | '\t' | '\x1B' | '\x7F') {
            return c as u32;
        }
        if (AGUDO..=DIERESIS).contains(&c) {
            self.acento = Some(c);
            return 0;
        }
        let c = match self.acento.take() {
            Some(a) => acentua(a, c),
            None => c,
        };
        if modos & M_CTRL != 0 && c.is_ascii_alphabetic() { c as u32 & 31 } else { c as u32 }
    }
}

/// Código USB de cada tecla del juego 1 de los teclados PS/2.
const JUEGO1: [u8; 0x59] = [
    0, 0x29, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2D, 0x2E, 0x2A, 0x2B,
    0x14, 0x1A, 0x08, 0x15, 0x17, 0x1C, 0x18, 0x0C, 0x12, 0x13, 0x2F, 0x30, 0x28, 0xE0, 0x04, 0x16,
    0x07, 0x09, 0x0A, 0x0B, 0x0D, 0x0E, 0x0F, 0x33, 0x34, 0x35, 0xE1, 0x31, 0x1D, 0x1B, 0x06, 0x19,
    0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0xE5, 0x55, 0xE2, 0x2C, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E,
    0x3F, 0x40, 0x41, 0x42, 0x43, 0x53, 0x47, 0x5F, 0x60, 0x61, 0x56, 0x5C, 0x5D, 0x5E, 0x57, 0x59,
    0x5A, 0x5B, 0x62, 0x63, 0x46, 0, 0x64, 0x44, 0x45, // 0x54 es Alt+Impr Pant (PetSis)
];
/// Las teclas de volumen.
pub const SILENCIO: u8 = 0x7F;
pub const SUBE_VOL: u8 = 0x80;
pub const BAJA_VOL: u8 = 0x81;
/// Las de la música (en los ThinkPad, Fn con las flechas): tocar o pausa, parar, anterior y siguiente.
pub const TOCA: u8 = 0xB0;
pub const PARA: u8 = 0xB1;
pub const ANTERIOR: u8 = 0xB2;
pub const SIGUIENTE: u8 = 0xB3;
/// Las que llegan precedidas de 0xE0.
fn extendida(s: u8) -> u8 {
    match s {
        0x20 => SILENCIO, 0x2E => BAJA_VOL, 0x30 => SUBE_VOL,
        0x22 => TOCA, 0x24 => PARA, 0x10 => ANTERIOR, 0x19 => SIGUIENTE,
        // las de los programas: en los ThinkPad E, encima del teclado numérico
        0x21 => thinkpad::CALCULADORA, 0x32 => thinkpad::NAVEGADOR, 0x65 => thinkpad::BUSCAR, 0x6B => thinkpad::ARCHIVOS, 0x6C => thinkpad::CORREO,
        0x1C => 0x58, 0x1D => 0xE4, 0x35 => 0x54, 0x37 => 0x46, 0x38 => 0xE6,
        0x47 => 0x4A, 0x48 => 0x52, 0x49 => 0x4B, 0x4B => 0x50, 0x4D => 0x4F, 0x4F => 0x4D,
        0x50 => 0x51, 0x51 => 0x4E, 0x52 => 0x49, 0x53 => 0x4C,
        0x5B => 0xE3, 0x5C => 0xE7, 0x5D => 0x65,
        _ => 0,
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Suceso {
    Tecla { tecla: u8, baja: bool },
    Raton { dx: i32, dy: i32, botones: i32, rueda: i32 },
    /// Panel Synaptics en modo absoluto ("modo dedo", para firmar): dónde está el dedo (la y hacia arriba, en unidades del
    /// panel: de 1472 a 5472 y de 1408 a 4448 en casi todos), la presión (0 sin dedo, unos 30 a 100 con él), el ancho
    /// del dedo (`w`) y los botones del panel.
    Dedo { x: i32, y: i32, z: i32, w: i32, botones: i32 },
    /// Panel Synaptics con los gestos puestos: el paquete tal cual, para `panel::Panel`.
    Paquete([u8; 6]),
    /// Dos dedos deslizan: micras que avanza la página (positivo, hacia abajo y a la derecha). Con `fin`, se han levantado.
    Desliza { dx: i32, dy: i32, fin: bool },
    /// Tres dedos se separan (1) o se juntan (-1).
    Zoom(i32),
}

/// Junta los bytes que va mandando el controlador PS/2.
pub struct Ps2 {
    pub con_rueda: bool,
    /// El panel está en "modo dedo": paquetes de 6 bytes con la posición absoluta.
    pub dedo: bool,
    /// Lo mismo, pero para los gestos: los paquetes salen enteros.
    pub gestos: bool,
    /// El panel es de ALPS: los paquetes son otros.
    pub alps: bool,
    /// Lo último que no ha encajado, y en qué byte, para el registro.
    pub roto: Option<(u8, [u8; 6])>,
    /// Bytes seguidos que no encajan en ningún paquete: el panel ha vuelto por su cuenta a ser un ratón.
    pub perdidos: u32,
    paquete: [u8; 6],
    n: usize,
    e0: bool,
    /// Bytes que faltan de la tecla Pausa (E1 1D 45 al pulsarla, E1 9D C5 al soltarla).
    e1: u8,
    /// La última tecla que no se conoce, para apuntarla en el registro: con 0x100 si venía tras E0.
    pub rara: u16,
}
/// La tecla Pausa (código USB).
pub const PAUSA: u8 = 0x48;
impl Ps2 {
    pub const fn nuevo() -> Self { Ps2 { con_rueda: false, dedo: false, gestos: false, alps: false, roto: None, perdidos: 0, paquete: [0; 6], n: 0, e0: false, e1: 0, rara: 0 } }
    /// Empieza un paquete nuevo (al cambiar de modo).
    pub fn de_cero(&mut self) { self.n = 0; }
    fn de_alps(&mut self, d: u8) -> Option<Suceso> {
        self.paquete[self.n] = d;
        if !alps::encaja(self.n, d) {
            self.roto = Some((self.n as u8, self.paquete));
            self.perdidos += 1 + self.n as u32;
            self.n = 0;
            return None;
        }
        self.n += 1;
        if self.n < 6 {
            return None;
        }
        (self.n, self.perdidos) = (0, 0);
        Some(Suceso::Paquete(self.paquete))
    }
    /// Paquete de 6 bytes del modo absoluto de Synaptics (el formato de su guía, el mismo que lee Linux).
    fn synaptics(&mut self, d: u8) -> Option<Suceso> {
        // el primer byte lleva 10xx0xxx y el cuarto 11xx0xxx: si no, se ha perdido alguno y se espera al siguiente
        if (self.n == 0 && d & 0xC8 != 0x80) || (self.n == 3 && d & 0xC8 != 0xC0) {
            self.perdidos += 1 + self.n as u32;
            self.n = 0;
            return None;
        }
        self.paquete[self.n] = d;
        self.n += 1;
        if self.n < 6 {
            return None;
        }
        (self.n, self.perdidos) = (0, 0);
        if !self.dedo {
            return Some(Suceso::Paquete(self.paquete));
        }
        let p = self.paquete.map(|x| x as i32);
        if p[0] & 0xFC == 0x84 && p[3] & 0xCC == 0xC4 {
            // lo que manda el TrackPoint a través del panel: un paquete de ratón normal dentro
            let desplaza = |v: i32, signo: i32| v - if p[1] & signo != 0 { 256 } else { 0 };
            return Some(Suceso::Raton { dx: desplaza(p[4], 0x10), dy: -desplaza(p[5], 0x20), botones: p[1] & 7, rueda: 0 });
        }
        let w = (p[0] & 0x30) >> 2 | (p[0] & 0x04) >> 1 | (p[3] & 0x04) >> 2;
        if w == 2 && self.gestos {
            return None; // lo que cuenta del segundo dedo: para firmar solo importa uno
        }
        let x = (p[3] & 0x10) << 8 | (p[1] & 0x0F) << 8 | p[4];
        let y = (p[3] & 0x20) << 7 | (p[1] & 0xF0) << 4 | p[5];
        Some(Suceso::Dedo { x, y, z: p[2], w, botones: p[0] & 1 | p[0] & p[3] & 2 })
    }
    pub fn byte(&mut self, es_raton: bool, d: u8) -> Option<Suceso> {
        if es_raton && (self.dedo || self.gestos) {
            return if self.alps { self.de_alps(d) } else { self.synaptics(d) };
        }
        if es_raton {
            if self.n == 0 && d & 8 == 0 {
                return None; // el primero siempre lleva ese bit: si no, se ha perdido alguno
            }
            self.paquete[self.n] = d;
            self.n += 1;
            if self.n < 3 + self.con_rueda as usize {
                return None;
            }
            self.n = 0;
            let p = self.paquete;
            let desplaza = |v: u8, signo: u8| v as i32 - if p[0] & signo != 0 { 256 } else { 0 };
            // el PS/2 cuenta hacia arriba, y la rueda al revés que el USB
            let rueda = if self.con_rueda { -(p[3] as i8 as i32) } else { 0 };
            return Some(Suceso::Raton { dx: desplaza(p[1], 0x10), dy: -desplaza(p[2], 0x20), botones: p[0] as i32 & 7, rueda });
        }
        if self.e1 > 0 {
            // Pausa: no es Ctrl + Bloq Num, aunque lo parezca
            self.e1 -= 1;
            return (self.e1 == 0 && d & 0x7F == 0x45).then_some(Suceso::Tecla { tecla: PAUSA, baja: d & 0x80 == 0 });
        }
        match d {
            0xE0 => {
                self.e0 = true;
                None
            }
            0xE1 => {
                self.e1 = 2;
                None
            }
            0xFA | 0xFE => None, // las respuestas a las órdenes
            _ => {
                let s = d & 0x7F;
                let especial = core::mem::take(&mut self.e0);
                let tecla = if especial { extendida(s) } else { JUEGO1.get(s as usize).copied().unwrap_or(0) };
                // tras E0, 0x2A y 0x36 son Mayús de mentira que acompañan a otras teclas; 0x46 es Ctrl+Pausa
                if tecla == 0 && !(especial && matches!(s, 0x2A | 0x36 | 0x46)) {
                    self.rara = s as u16 | if especial { 0x100 } else { 0 };
                }
                (tecla != 0).then_some(Suceso::Tecla { tecla, baja: d & 0x80 == 0 })
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn escribe(d: Distribucion, t: &[(u8, u32)]) -> String {
        let mut k = Teclado::nuevo();
        t.iter().filter_map(|(u, m)| char::from_u32(k.letra(*u, *m, d)).filter(|c| *c != '\0')).collect()
    }
    #[test]
    fn castellano() {
        use Distribucion::*;
        // ¿Qué año?
        assert_eq!(escribe(Es, &[(0x2E, M_MAYUS), (0x14, M_MAYUS), (0x18, 0), (0x34, 0), (0x08, 0), (0x2C, 0), (0x04, 0), (0x33, 0), (0x12, 0), (0x2D, M_MAYUS)]), "¿Qué año?");
        assert_eq!(escribe(Es, &[(0x08, M_ALTGR), (0x1F, M_ALTGR), (0x34, M_MAYUS), (0x18, 0), (0x34, 0), (0x2C, 0), (0x34, 0), (0x16, 0)]), "€@ü´s");
        assert_eq!(escribe(Es, &[(0x33, M_BLOQ), (0x33, M_BLOQ | M_MAYUS), (0x1E, M_BLOQ)]), "Ññ1");
        assert_eq!(escribe(Us, &[(0x1F, M_MAYUS), (0x33, 0), (0x38, M_MAYUS), (0x08, M_ALTGR)]), "@;?e");
        assert_eq!(Teclado::nuevo().letra(0x06, M_CTRL, Es), 3);
    }
    #[test]
    fn aleman() {
        use Distribucion::De;
        // Größe über Übung: zyx
        assert_eq!(escribe(De, &[(0x0A, M_MAYUS), (0x15, 0), (0x33, 0), (0x2D, 0), (0x08, 0), (0x2C, 0), (0x2F, 0), (0x2F, M_MAYUS), (0x34, 0), (0x34, M_BLOQ), (0x2D, M_BLOQ), (0x37, M_MAYUS)]), "Größe üÜäÄß:");
        assert_eq!(escribe(De, &[(0x1C, 0), (0x1D, 0), (0x1C, M_MAYUS), (0x14, M_ALTGR), (0x08, M_ALTGR), (0x10, M_ALTGR)]), "zyZ@€µ");
        assert_eq!(escribe(De, &[(0x24, M_ALTGR), (0x25, M_ALTGR), (0x26, M_ALTGR), (0x27, M_ALTGR), (0x2D, M_ALTGR), (0x30, M_ALTGR), (0x64, M_ALTGR), (0x64, 0), (0x20, M_MAYUS), (0x1F, M_ALTGR)]), "{[]}\\~|<§²");
        assert_eq!(escribe(De, &[(0x2E, 0), (0x08, 0), (0x2E, M_MAYUS), (0x04, 0), (0x35, 0), (0x12, 0), (0x35, 0), (0x2C, 0), (0x35, M_MAYUS), (0x31, 0), (0x31, M_MAYUS), (0x63, 0)]), "éàô^°#',");
        // Ctrl+Z es la tecla donde pone Z
        assert_eq!(Teclado::nuevo().letra(0x1C, M_CTRL, De), 26);
    }
    #[test]
    fn ps2() {
        let mut p = Ps2::nuevo();
        assert_eq!(p.byte(false, 0x1E), Some(Suceso::Tecla { tecla: 0x04, baja: true }));
        assert_eq!(p.byte(false, 0xE0), None);
        assert_eq!(p.byte(false, 0xCB), Some(Suceso::Tecla { tecla: 0x50, baja: false }));
        // Impr Pant: E0 2A E0 37 al pulsarla, E0 B7 E0 AA al soltarla; con Ctrl o Mayús, E0 37 sola; con Alt, 54
        let teclas = |p: &mut Ps2, b: &[u8]| b.iter().filter_map(|b| p.byte(false, *b)).collect::<Vec<_>>();
        let impr = |baja| Suceso::Tecla { tecla: 0x46, baja };
        assert_eq!(teclas(&mut p, &[0xE0, 0x2A, 0xE0, 0x37, 0xE0, 0xB7, 0xE0, 0xAA]), [impr(true), impr(false)]);
        assert_eq!(teclas(&mut p, &[0xE0, 0x37, 0xE0, 0xB7, 0x54, 0xD4]), [impr(true), impr(false), impr(true), impr(false)]);
        // Pausa: solo Pausa, sin Ctrl ni Bloq Num
        let pausa = |baja| Suceso::Tecla { tecla: PAUSA, baja };
        assert_eq!(teclas(&mut p, &[0xE1, 0x1D, 0x45, 0xE1, 0x9D, 0xC5, 0x1E]), [pausa(true), pausa(false), Suceso::Tecla { tecla: 0x04, baja: true }]);
        // calculadora, navegador, buscar, equipo y correo
        let t = |tecla| Suceso::Tecla { tecla, baja: true };
        assert_eq!(teclas(&mut p, &[0xE0, 0x21, 0xE0, 0x32, 0xE0, 0x65, 0xE0, 0x6B, 0xE0, 0x6C]), [0xBF, 0xC0, 0xBC, 0xBE, 0xC1].map(t));
        assert_eq!(p.rara, 0);
        teclas(&mut p, &[0x7A]);
        assert_eq!(p.rara, 0x7A);
        p.rara = 0;
        teclas(&mut p, &[0xE0, 0x6A]);
        assert_eq!(p.rara, 0x16A);
        p.con_rueda = true;
        assert!([0x00, 0x18, 0xFF, 0x05].iter().all(|b| p.byte(true, *b).is_none()));
        assert_eq!(p.byte(true, 0x01), Some(Suceso::Raton { dx: -1, dy: -5, botones: 0, rueda: -1 }));
    }
    #[test]
    fn panel_synaptics() {
        let mut p = Ps2::nuevo();
        p.dedo = true;
        // x = 0x1234 (4660), y = 0x0abc (2748), z = 60, w = 4, botón izquierdo
        let (x, y, z, w) = (0x1234, 0x0abc, 60u8, 4u8);
        let paq = [
            0x80 | (w >> 2 & 3) << 4 | (w >> 1 & 1) << 2 | 1,
            ((y >> 8 & 0x0F) << 4 | (x >> 8 & 0x0F)) as u8,
            z,
            0xC0 | ((y >> 12 & 1) << 5 | (x >> 12 & 1) << 4) as u8 | (w & 1) << 2,
            x as u8,
            y as u8,
        ];
        // un byte suelto antes (paquete a medias): se descarta
        assert_eq!(p.byte(true, 0x13), None);
        for b in &paq[..5] {
            assert_eq!(p.byte(true, *b), None);
        }
        assert_eq!(p.byte(true, paq[5]), Some(Suceso::Dedo { x, y, z: 60, w: 4, botones: 1 }));
        // el cuarto byte mal: se pierde ese paquete y el siguiente sale bien
        for b in [0x80, 0, 0, 0x00] {
            assert_eq!(p.byte(true, b), None);
        }
        for b in &paq[..5] {
            assert_eq!(p.byte(true, *b), None);
        }
        assert!(matches!(p.byte(true, paq[5]), Some(Suceso::Dedo { .. })));
        // TrackPoint dentro del panel: botón izquierdo, 3 a la derecha y 2 hacia abajo
        for b in [0x84, 0x29, 0, 0xC4, 3, 0xFE] {
            if let Some(s) = p.byte(true, b) {
                assert_eq!(s, Suceso::Raton { dx: 3, dy: 2, botones: 1, rueda: 0 });
            }
        }
        // las teclas siguen igual
        assert_eq!(p.byte(false, 0x1E), Some(Suceso::Tecla { tecla: 0x04, baja: true }));
    }
}
