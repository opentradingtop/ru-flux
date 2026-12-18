//! Los ajustes de un puerto serie tal como los ponen los programas de Linux (`struct termios`), y la línea que significan.
use crate::serie::{Linea, Paridad};

/// 4 grupos de 32 bits, la disciplina y 19 teclas de control; los de `termios2` llevan detrás las dos velocidades.
pub const CORTO: usize = 36;
pub const LARGO: usize = 44;
const CBAUD: u32 = 0o10017;
const BOTHER: u32 = 0o10000;
const CSTOPB: u32 = 0o100;
const CREAD: u32 = 0o200;
const PARENB: u32 = 0o400;
const PARODD: u32 = 0o1000;
const CLOCAL: u32 = 0o4000;
const CMSPAR: u32 = 0o10000000000;
const VTIME: usize = 17 + 5;
const VMIN: usize = 17 + 6;
const BAJAS: [u32; 16] = [0, 50, 75, 110, 134, 150, 200, 300, 600, 1200, 1800, 2400, 4800, 9600, 19200, 38400];
const ALTAS: [u32; 16] = [0, 57600, 115200, 230400, 460800, 500000, 576000, 921600, 1000000, 1152000, 1500000, 2000000, 2500000, 3000000, 3500000, 4000000];

#[derive(Clone, Copy)]
pub struct Termios { b: [u8; LARGO] }
impl Termios {
    /// Recién abierto: sin eco, sin líneas y sin tocar lo que pasa, que es como lo pone casi todo el mundo después.
    pub fn crudo(l: &Linea) -> Termios {
        let mut t = Termios { b: [0; LARGO] };
        t.pon(8, CREAD | CLOCAL);
        t.b[VMIN] = 1;
        t.pon_linea(l);
        t
    }
    pub fn bytes(&self) -> &[u8; LARGO] { &self.b }
    /// Lo que manda un programa: `CORTO` o `LARGO` bytes. Con los cortos, la velocidad va solo en la tabla.
    pub fn cambia(&mut self, b: &[u8]) {
        let n = b.len().min(LARGO);
        self.b[..n].copy_from_slice(&b[..n]);
        let v = self.baudios();
        if n < LARGO {
            self.pon(36, v);
            self.pon(40, v);
        }
    }
    fn lee(&self, i: usize) -> u32 { u32::from_le_bytes([self.b[i], self.b[i + 1], self.b[i + 2], self.b[i + 3]]) }
    fn pon(&mut self, i: usize, v: u32) { self.b[i..i + 4].copy_from_slice(&v.to_le_bytes()) }
    fn baudios(&self) -> u32 {
        let c = self.lee(8);
        match (c & CBAUD, (c & 15) as usize) {
            (BOTHER, _) => self.lee(40),
            (_, i) if c & BOTHER != 0 => ALTAS[i],
            (_, i) => BAJAS[i],
        }
    }
    /// `None`: velocidad cero, que en Linux es colgar.
    pub fn linea(&self) -> Option<Linea> {
        let (c, baudios) = (self.lee(8), self.baudios());
        let paridad = match (c & PARENB != 0, c & CMSPAR != 0, c & PARODD != 0) {
            (false, ..) => Paridad::Ninguna,
            (_, false, true) => Paridad::Impar,
            (_, false, false) => Paridad::Par,
            (_, true, true) => Paridad::Marca,
            (_, true, false) => Paridad::Espacio,
        };
        (baudios != 0).then_some(Linea { baudios, bits: 5 + (c >> 4 & 3) as u8, paridad, dos_paradas: c & CSTOPB != 0 })
    }
    pub fn pon_linea(&mut self, l: &Linea) {
        let busca = |t: &[u32; 16]| t.iter().position(|&v| v == l.baudios && v != 0).map(|i| i as u32);
        let velocidad = busca(&BAJAS).or(busca(&ALTAS).map(|i| BOTHER | i)).unwrap_or(BOTHER);
        let paridad = match l.paridad { Paridad::Ninguna => 0, Paridad::Impar => PARENB | PARODD, Paridad::Par => PARENB, Paridad::Marca => PARENB | PARODD | CMSPAR, Paridad::Espacio => PARENB | CMSPAR };
        let c = self.lee(8) & !(CBAUD | 0x30 | CSTOPB | PARENB | PARODD | CMSPAR);
        self.pon(8, c | velocidad | (l.bits.clamp(5, 8) as u32 - 5) << 4 | paridad | if l.dos_paradas { CSTOPB } else { 0 });
        self.pon(36, l.baudios);
        self.pon(40, l.baudios);
    }
    /// Una lectura sin nada que leer: cuántos milisegundos espera. `None`: lo que haga falta.
    pub fn espera(&self) -> Option<u32> {
        if self.b[VMIN] > 0 { None } else { Some(self.b[VTIME] as u32 * 100) }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn ida_y_vuelta() {
        for baudios in [50, 4800, 9600, 38400, 57600, 115200, 921600, 4000000, 31250, 250000] {
            for (bits, paridad, dos_paradas) in [(8, Paridad::Ninguna, false), (7, Paridad::Par, true), (5, Paridad::Impar, false), (8, Paridad::Marca, false), (6, Paridad::Espacio, true)] {
                let l = Linea { baudios, bits, paridad, dos_paradas };
                assert_eq!(Termios::crudo(&l).linea(), Some(l));
            }
        }
    }
    #[test]
    fn lo_que_mandan_los_programas() {
        // tcsetattr a 9600 8N1 crudo, con los 36 bytes de siempre: c_cflag = B9600 | CS8 | CREAD | CLOCAL
        let mut t = Termios::crudo(&Linea::de(4800));
        let mut b = [0u8; CORTO];
        b[8..12].copy_from_slice(&0x8BDu32.to_le_bytes());
        b[VMIN] = 0;
        b[VTIME] = 5;
        t.cambia(&b);
        assert_eq!((t.linea(), t.espera()), (Some(Linea::de(9600)), Some(500)));
        assert_eq!((t.lee(36), t.lee(40)), (9600, 9600));
        // B115200 = 0x1002
        b[8..12].copy_from_slice(&0x18B2u32.to_le_bytes());
        t.cambia(&b);
        assert_eq!(t.linea(), Some(Linea::de(115200)));
        // velocidad a medida, con los 44 bytes y BOTHER
        let mut b = [0u8; LARGO];
        b[8..12].copy_from_slice(&0x18B0u32.to_le_bytes());
        b[40..44].copy_from_slice(&12345u32.to_le_bytes());
        t.cambia(&b);
        assert_eq!(t.linea(), Some(Linea::de(12345)));
        // B0: colgar
        t.cambia(&[0; CORTO]);
        assert!(t.linea().is_none());
    }
}
