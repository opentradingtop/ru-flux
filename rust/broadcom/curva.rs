//! El amplificador de dentro del chip aplasta las señales fuertes. Aquí se mide cuánto, en 64 puntos, y se le da a la radio la curva
//! contraria para que lo compense antes de emitir. Con el amplificador fuera no hace falta.
use crate::potencia::{DE_ARRANQUE, MULTIPLICA, T_AJUSTE, Tono};
use crate::radio::{CONV, CONV_F, CURVA, Obra, RX, TX, fallo};
use crate::tablas;

/// Tabla de cada antena con la curva, y la de su escala.
const T_CURVA: [u8; 2] = [31, 33];
const T_ESCALA: [u8; 2] = [32, 34];
const MANDO_CURVA: [u16; 2] = [0x2a3, 0x2a4];
const DESVIO: [u16; 2] = [CURVA[0] + 1, CURVA[1] + 1];

pub(crate) struct Curva {
    /// Desde dónde se cuenta la curva en cada antena.
    pub desvio: [i16; 2],
    /// Escalón que llevaba cada antena la última vez.
    escalon: Option<[u8; 2]>,
}
impl Curva {
    pub const NUEVA: Curva = Curva { desvio: [-120; 2], escalon: None };
}

/// Un punto de la curva: dos números con signo de 13 bits.
fn punto(v: u32) -> [i32; 2] {
    [v, v >> 13].map(|x| ((x & 0x1fff) as i32 ^ 0x1000) - 0x1000)
}
/// Suaviza la curva: cada punto pasa a ser la media de sus cinco vecinos. Solo los 41 primeros, que son los que valen.
fn suaviza(v: &[u32; 64]) -> [u32; 41] {
    core::array::from_fn(|k| {
        let cerca = &v[k.saturating_sub(2)..=k + 2];
        let suma = cerca.iter().map(|&x| punto(x)).fold([0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
        let [re, im] = suma.map(|s| s / cerca.len() as i32);
        (im as u32) << 13 | re as u32 & 0x1fff
    })
}

impl Obra<'_> {
    /// Vuelve a medir la curva si la potencia ha cambiado bastante desde la última vez. Dice si lo hizo.
    pub fn repasa_curva(&mut self) -> bool {
        if !self.r.ficha.ampli_dentro() || self.lee(0x1e7) & 0xe000 == 0 {
            return false;
        }
        let va = [self.escalon(0), self.escalon(1)];
        if self.r.curva.escalon.is_some_and(|e| e[0].abs_diff(va[0]) < 4 && e[1].abs_diff(va[1]) < 4) {
            return false;
        }
        self.endereza();
        true
    }
    pub fn endereza(&mut self) {
        let en_marcha = self.t.lee32(0x120) & 1 != 0;
        if en_marcha {
            self.t.para(true);
        }
        self.sorda(true);
        self.r.curva.escalon = Some([self.escalon(0), self.escalon(1)]);
        let sola = self.r.potencia.sola;
        self.potencia_sola(false);
        for t in T_ESCALA {
            self.tabla32(t, 0, tablas::ESCALA_CURVA);
        }
        let banda = self.lee(0x01);
        self.quita(0x01, 0x8000);
        for t in T_CURVA {
            for k in 0..64 {
                self.tabla32(t, k, [0]);
            }
        }
        self.filtro(0x186, 3);
        let m = self.multiplicador();

        let mut antes = [[0; 5]; 2];
        let mut mejor = [0; 2];
        for c in 0..2 {
            antes[c] = self.prepara_curva(c);
            mejor[c] = self.busca_borde(c);
            self.mide_curva(c, mejor[c], false);
        }
        self.calla();
        for que in [12, 13, 0, 2, 1] {
            self.suelta(que);
        }
        for c in 0..2 {
            let [conv, conv_f, r1, r2, r3] = antes[c];
            self.radio_pon(RX[c] | 0x72, r1);
            self.radio_pon(RX[c] | 0x7a, r2);
            self.radio_pon(TX[c] | 0x3f, r3);
            self.pon(CONV[c], conv);
            self.pon(CONV_F[c], conv_f);
        }
        self.multiplica(m);
        self.suelta(3);

        for c in 0..2 {
            let d = tablas::DELTA_PGA[15 - (mejor[c] >> 3) as usize] as i16;
            let v = -29 - (d + 1) / 2;
            self.cambia(DESVIO[c], 0xff80, (v << 7) as u16);
            self.r.curva.desvio[c] = v;
        }
        self.suma(CURVA[0], 1);
        self.suma(CURVA[1], 1);
        self.quita(MANDO_CURVA[0], 0x800);
        self.quita(MANDO_CURVA[1], 0x800);
        self.pon(0x01, banda);
        self.filtros_dentro();
        self.potencia_sola(sola);
        if !sola {
            self.pon_escalon(0, DE_ARRANQUE, false);
            self.pon_escalon(1, DE_ARRANQUE, false);
        }
        self.sorda(false);
        if en_marcha {
            self.t.para(false);
        }
    }
    fn multiplica(&mut self, m: u16) {
        self.tabla16(T_AJUSTE, MULTIPLICA, &[m]);
        self.tabla16(T_AJUSTE, MULTIPLICA + 8, &[m]);
    }
    /// Lleva lo que sale por el amplificador de una antena a su propio receptor. Devuelve lo que había que dejar como estaba.
    fn prepara_curva(&mut self, c: usize) -> [u16; 5] {
        for (que, v) in [(12, 0), (3, 1), (0, 0), (2, 1), (1, 1)] {
            self.fuerza(que, v, 3);
        }
        let conv = self.lee(CONV[c]);
        let conv_f = self.lee(CONV_F[c]);
        self.quita(CONV[c], 7);
        self.suma(CONV_F[c], 7);
        let r1 = self.radio(RX[c] | 0x72);
        self.radio_pon(RX[c] | 0x72, 0x2b);
        let r2 = self.radio(RX[c] | 0x7a);
        let r3 = self.radio(TX[c] | 0x3f);
        self.radio_pon(RX[c] | 0x7a, 3);
        self.radio_pon(TX[c] | 0x3f, 4);
        self.tono(4000, 181, Tono::Suelto);
        self.suma(CURVA[c], 1);
        self.quita(CURVA[1 - c], 1);
        self.fuerza(3, 0, 3);
        [conv, conv_f, r1, r2, r3]
    }
    /// Mide la curva con una ganancia; `solo_final`, nada más que el último punto.
    fn mide_curva(&mut self, c: usize, n: u8, solo_final: bool) {
        const PRIMERO: u16 = 25;
        let otra = 1 - c;
        self.fuerza(13, 0x50f7 | (15 - (n as u16 >> 3)) << 8, 1 << c);
        self.multiplica(if c == 0 { 64 << 8 } else { 64 });
        self.suma(CURVA[c], 1);
        self.quita(CURVA[otra], 1);
        self.suma(MANDO_CURVA[c], 0x800);
        self.quita(MANDO_CURVA[otra], 0x800);
        self.pon(0x2a1, 0x80);
        self.pon(0x2a2, 0x600);
        self.quita(MANDO_CURVA[c], 0x70);
        self.quita(MANDO_CURVA[c], 0x700);
        self.cambia(MANDO_CURVA[c], 7, 3);
        self.cambia(0x2a0, 0x3f00, 0x2000);
        self.cambia(0x2a0, 0x3f, PRIMERO);
        self.cambia(0x29f, 0x3f, if solo_final { 63 } else { PRIMERO });
        self.cambia(0x29f, 0x3f00, 63 << 8);
        self.fuerza(3, 1, 3);
        self.pon(0x2be, 1);
        if !self.hasta_que_se_apague(0x2be, 0xffff, 100_000) {
            self.r.fallos |= fallo::CURVA;
        }
        self.fuerza(3, 0, 3);
        self.tabla32(T_CURVA[c], PRIMERO, [0]);
        if !solo_final {
            let v = self.tabla_lee32s(T_CURVA[c], 0);
            self.tabla32(T_CURVA[c], 0, suaviza(&v));
        }
    }
    /// Busca la mayor ganancia con la que el último punto de la curva todavía se puede corregir.
    fn busca_borde(&mut self, c: usize) -> u8 {
        let mut n = 16;
        let mut antes = None;
        for _ in 0..10 {
            self.mide_curva(c, n, true);
            let v = self.tabla_lee32(T_CURVA[c], 63);
            let pasada = punto(v).iter().any(|x| matches!(x, 4095 | -4096));
            if antes.is_some_and(|a| a != pasada) {
                return if pasada { n } else { n - 8 };
            }
            // en los extremos ya no hay más donde buscar
            n = match pasada {
                true if n + 8 > 127 => return 127,
                true => n + 8,
                false if n < 8 => return 0,
                false => n - 8,
            };
            antes = Some(pasada);
        }
        n
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn puntos_de_la_curva() {
        assert_eq!(punto(0), [0, 0]);
        assert_eq!(punto(0x1fff | 0x1000 << 13), [-1, -4096]);
        assert_eq!(punto(0x0fff | 0x0fff << 13), [4095, 4095]);
    }
    #[test]
    fn suavizar() {
        let hace = |re: i32, im: i32| (im as u32 & 0x1fff) << 13 | re as u32 & 0x1fff;
        let v: [u32; 64] = core::array::from_fn(|k| hace(10 * k as i32, -10 * k as i32));
        let s = suaviza(&v).map(|x| punto(x));
        assert_eq!((s[0], s[1], s[2], s[40]), ([10, -10], [15, -15], [20, -20], [400, -400]));
    }
}
