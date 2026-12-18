//! En qué puerto serie está el GPS y a qué velocidad habla. No pregunta nada: prueba un puerto tras otro hasta que alguno dice
//! frases buenas, y empieza por los que tienen pinta de receptor.
use crate::Gps;

/// Los receptores que van por USB directo hablan a cualquiera; los que llevan un chip de puerto serie, casi siempre a una de estas.
const BAUDIOS: [u32; 5] = [9600, 4800, 38400, 115200, 57600];
const PLAZO: u64 = 2600;

/// Cuánto parece un GPS el aparato `fabricante:modelo`: 0, seguro que no.
pub fn parecido(fabricante: u16, modelo: u16, producto: &str) -> u8 {
    match fabricante {
        0x1546 => 3,                                                   // u-blox
        0x0BDB | 0x1199 | 0x12D1 | 0x2C7C | 0x05C6 | 0x1BC7 | 0x19D2 | 0x0489 => 0, // tarjetas de telefonía: ni tocarlas
        _ if producto.contains("GPS") || producto.contains("GNSS") => 3,
        0x067B | 0x10C4 | 0x1A86 | 0x4348 | 0x0403 => 2 - (modelo == 0x6010 || modelo == 0x6011) as u8, // chips de puerto serie
        _ => 1,
    }
}

/// Qué hay que hacer ahora con el puerto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paso { Sigue, Velocidad(u32), Otro }
/// Escucha un puerto recién abierto a la velocidad `VELOCIDAD`.
pub struct Escucha { i: usize, desde: u64, buenas: u32, pub hallado: bool }
pub const VELOCIDAD: u32 = BAUDIOS[0];
impl Escucha {
    pub fn nueva(ahora: u64) -> Escucha { Escucha { i: 0, desde: ahora, buenas: 0, hallado: false } }
    pub fn baudios(&self) -> u32 { BAUDIOS[self.i] }
    pub fn paso(&mut self, g: &Gps, ahora: u64) -> Paso {
        if g.buenas.saturating_sub(self.buenas) >= 2 {
            self.hallado = true;
            (self.buenas, self.desde) = (g.buenas, ahora);
        }
        // uno que ya hablaba puede callar un rato; uno nuevo tiene poco tiempo para demostrar que es un GPS
        if ahora.saturating_sub(self.desde) < if self.hallado { 4 * PLAZO } else { PLAZO } {
            return Paso::Sigue;
        }
        (self.i, self.desde, self.buenas) = (self.i + !self.hallado as usize, ahora, g.buenas);
        self.hallado = false;
        if self.i < BAUDIOS.len() { Paso::Velocidad(BAUDIOS[self.i]) } else { Paso::Otro }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const FRASE: &[u8] = b"$GPGLL,,,,,123519.00,V,N*47\r\n";
    #[test]
    fn prueba_velocidades() {
        // uno de los antiguos, a 4800: a 9600 llegan letras sin sentido
        let (mut g, mut e, mut v, mut t) = (Gps::nuevo(), Escucha::nueva(0), VELOCIDAD, 0);
        while !e.hallado {
            t += 200;
            g.mete(if v == 4800 { FRASE } else { b"\xF3\x1C$\x80x" }, t);
            match e.paso(&g, t) { Paso::Sigue => {} Paso::Velocidad(n) => v = n, Paso::Otro => panic!() }
        }
        assert_eq!((v, e.baudios(), t), (4800, 4800, 3000));
        // se calla: se espera un poco más, y luego se vuelve a probar con la misma
        let calla = t;
        loop {
            t += 200;
            match e.paso(&g, t) { Paso::Sigue => {} p => { assert_eq!((p, t - calla), (Paso::Velocidad(4800), 10400)); break } }
        }
    }
    #[test]
    fn no_hay_nadie() {
        let (g, mut e, mut t, mut v) = (Gps::nuevo(), Escucha::nueva(0), 0, vec![VELOCIDAD]);
        loop {
            t += 100;
            match e.paso(&g, t) { Paso::Sigue => {} Paso::Velocidad(n) => v.push(n), Paso::Otro => break }
        }
        assert_eq!((v, t), (BAUDIOS.to_vec(), 13000));
    }
    #[test]
    fn a_quien_se_pregunta() {
        assert!(parecido(0x1546, 0x01A7, "") > parecido(0x067B, 0x2303, "USB-Serial"));
        assert!(parecido(0x067B, 0x2303, "USB-Serial") > parecido(0x2341, 0x0043, "Arduino Uno"));
        assert_eq!(parecido(0x0BDB, 0x1911, "F5521gw GPS"), 0); // el módem del ThinkPad X220
    }
}
