//! Con qué potencia se emite en cada velocidad, y los tonos y las medidas con los que la radio se escucha a sí misma.
//!
//! La potencia va por escalones, del 0 (el más fuerte) al 127. Lo normal es que la radio elija sola el escalón, midiendo lo que
//! sale por la antena; para calibrarse se le fija uno.
use crate::radio::{CONV, CONV_F, CURVA, DAC, FUERZA2, Ficha, Obra, TX, VARIOS, fallo};
use crate::tablas;

/// Lo menos que se emite, en cuartos de decibelio (8 dBm).
const MINIMO: u8 = 32;
/// Lo que se deja de margen por debajo del tope (1,5 dB).
const MARGEN: u8 = 6;
/// Escalón con el que se arranca, antes de que la radio elija.
pub(crate) const DE_ARRANQUE: u8 = 40;
/// Casillas en las que está, dentro de la tabla de cada antena: lo que se quita por velocidad, los escalones, los ajustes finos…
const POR_VELOCIDAD: u16 = 64;
const ESCALONES: u16 = 192;
const FINO_IQ: u16 = 320;
const FINO_FUGA: u16 = 448;
const SALIDA: u16 = 576;
/// Tabla de potencia de cada antena.
pub(crate) const T_POTENCIA: [u8; 2] = [26, 27];
pub(crate) const T_MANIOBRAS: u8 = 7;
/// Ganancia de radio de cada antena, en la tabla de maniobras.
pub(crate) const GANANCIA: u16 = 0x110;
pub(crate) const T_AJUSTE: u8 = 15;
/// Multiplicador digital de las dos antenas, en la tabla de ajustes.
pub(crate) const MULTIPLICA: u16 = 87;

pub(crate) struct Potencia {
    /// La elige la radio.
    pub sola: bool,
    /// Escalón en el que iba cada antena la última vez que se le quitó el mando.
    ultimo: Option<[u8; 2]>,
    /// Lo que mide cada antena sin emitir nada.
    reposo: [u8; 2],
    pub objetivo: u8,
    /// Lo que se quita en cada velocidad, en el orden de la tabla de la radio.
    resta: [u8; 84],
    /// El multiplicador que había antes de sacar un tono.
    antes_del_tono: Option<u16>,
}
impl Potencia {
    pub fn nueva(f: &Ficha) -> Potencia {
        let (objetivo, resta) = por_velocidad(f, u8::MAX);
        Potencia { sola: true, ultimo: None, reposo: [0; 2], objetivo, resta, antes_del_tono: None }
    }
    /// Pone un tope legal, además del de la tarjeta (en cuartos de decibelio). Vale desde el siguiente arranque o calibración.
    pub fn limita(&mut self, f: &Ficha, tope: u8) {
        (self.objetivo, self.resta) = por_velocidad(f, tope);
    }
}

/// La potencia máxima, y cuánto menos lleva cada velocidad: las rápidas necesitan una señal más limpia, y eso pide menos potencia.
fn por_velocidad(f: &Ficha, tope: u8) -> (u8, [u8; 84]) {
    let maximo = f.lado[0].tope.min(f.lado[1].tope) as i32;
    let cuarteto = |v: u16, k: usize| (v >> (4 * k) & 0xf) as i32;
    let da = |quita: i32| ((maximo - 2 * quita).clamp(0, 255) as u8).min(tope).saturating_sub(MARGEN).max(MINIMO);
    let mcs = |desde: usize, k: usize| cuarteto(f.resta_mcs[desde + k / 4], k % 4);
    let cck: [u8; 4] = core::array::from_fn(|k| da(cuarteto(f.resta_cck, k)));
    let grupos: [[u8; 8]; 4] = [
        core::array::from_fn(|k| da((f.resta_ofdm >> (4 * k) & 0xf) as i32)),
        core::array::from_fn(|k| da(mcs(0, k) + f.resta_cdd as i32)),
        core::array::from_fn(|k| da(mcs(0, k) + f.resta_stbc as i32)),
        core::array::from_fn(|k| da(mcs(2, k))),
    ];
    let mayor = cck.iter().chain(grupos.as_flattened()).fold(0, |a, &b| a.max(b));
    // la tabla no va por velocidades, sino por cómo se modula: varias casillas son de la misma velocidad
    const NORMAL: [u8; 20] = [0, 1, 1, 1, 2, 3, 3, 3, 4, 5, 5, 5, 6, 6, 7, 7, 7, 7, 7, 7];
    const RAPIDA: [u8; 20] = [0, 0, 0, 0, 1, 2, 2, 2, 3, 4, 4, 4, 5, 5, 6, 7, 7, 7, 7, 7];
    let resta = core::array::from_fn(|k| match k {
        0..4 => mayor - cck[k],
        _ => {
            let (g, n) = ((k - 4) % 4, (k - 4) / 4);
            mayor - grupos[g][if g == 0 { NORMAL } else { RAPIDA }[n] as usize]
        }
    });
    (mayor, resta)
}

/// Qué se mide.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Medida {
    Ancha1,
    Ancha2,
    Estrecha,
    Temperatura,
    Potencia,
}
/// Para qué es el tono de prueba.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tono {
    Suelto,
    /// Para que la radio corrija su emisor mientras suena.
    Ajuste,
    /// Derecho al convertidor, más rápido.
    Convertidor,
}

impl Obra<'_> {
    pub fn escalon(&mut self, c: usize) -> u8 {
        (self.lee([0x1ed, 0x1ee][c]) >> 8 & 0x7f) as u8
    }
    pub fn escalones(&self) -> &'static [u32; 128] {
        if self.r.ficha.ampli_dentro() { &tablas::GANANCIA_DENTRO } else { &tablas::GANANCIA_FUERA }
    }
    /// Deja que la radio elija la potencia, o se la fija.
    pub fn potencia_sola(&mut self, si: bool) {
        self.resguarda(true);
        self.r.potencia.sola = si;
        if si {
            let resta = self.r.potencia.resta;
            for t in T_POTENCIA {
                self.tabla8(t, POR_VELOCIDAD, &resta);
            }
            self.suma(0x1e7, 0xe000);
            if let Some(u) = self.r.potencia.ultimo {
                self.cambia(0x1e7, 0x7f, u[0] as u16);
                self.cambia(0x222, 0xff, u[1] as u16);
            }
            self.quita(CONV_F[0], 0x100);
            self.quita(CONV_F[1], 0x100);
            if self.r.ficha.ampli_dentro() {
                self.quita(CURVA[0], 4);
                self.quita(CURVA[1], 4);
            }
        } else {
            if self.lee(0x1e7) & 0xe000 != 0 {
                self.r.potencia.ultimo = Some([self.escalon(0), self.escalon(1)]);
            }
            for t in T_POTENCIA {
                self.tabla16(t, POR_VELOCIDAD, &[0; 84]);
            }
            self.quita(0x1e7, 0xe000);
            self.suma(CONV_F[0], 0x100);
            self.suma(CONV_F[1], 0x100);
        }
        self.resguarda(false);
    }
    pub fn multiplicador(&mut self) -> u16 {
        let [v] = self.tabla_lee(T_AJUSTE, MULTIPLICA);
        v
    }
    /// Pone en marcha un escalón (lo que dice su casilla: ganancia de radio, del convertidor y multiplicador digital).
    fn aplica(&mut self, c: usize, escalon: u32) {
        self.suma(CONV_F[c], 0x100);
        self.pon(DAC[c], (escalon >> 8 & 0x3f) as u16);
        self.tabla16(T_MANIOBRAS, GANANCIA + c as u16, &[(escalon >> 16) as u16]);
        let m = self.multiplicador();
        let digital = (escalon & 0xff) as u16;
        self.tabla16(T_AJUSTE, MULTIPLICA, &[if c == 0 { m & 0xff | digital << 8 } else { m & 0xff00 | digital }]);
    }
    fn salida(&mut self, c: usize, n: u8) {
        let v = self.tabla_lee32(T_POTENCIA[c], SALIDA + n as u16);
        self.cambia(CURVA[c], 0x1ff0, (v << 4) as u16);
        self.suma(CURVA[c], 4);
    }
    pub fn potencia_fija(&mut self) {
        self.resguarda(true);
        for c in 0..2 {
            self.aplica(c, self.escalones()[DE_ARRANQUE as usize]);
            if self.r.ficha.ampli_dentro() {
                self.salida(c, DE_ARRANQUE);
            }
        }
        self.quita(0xbf, 0x1f);
        self.resguarda(false);
    }
    /// Fija el escalón de una antena; `con_ajuste`, también sus correcciones finas.
    pub fn pon_escalon(&mut self, c: usize, n: u8, con_ajuste: bool) {
        self.resguarda(true);
        let sola = self.r.potencia.sola;
        self.potencia_sola(false);
        let v = self.tabla_lee32(T_POTENCIA[c], ESCALONES + n as u16);
        self.aplica(c, v);
        if con_ajuste {
            let iq = self.tabla_lee32(T_POTENCIA[c], FINO_IQ + n as u16);
            self.tabla16(T_AJUSTE, 80 + 2 * c as u16, &[(iq >> 10 & 0x3ff) as u16, (iq & 0x3ff) as u16]);
            let fuga = self.tabla_lee32(T_POTENCIA[c], FINO_FUGA + n as u16);
            self.tabla16(T_AJUSTE, 85 + c as u16, &[fuga as u16]);
        }
        if self.r.ficha.ampli_dentro() {
            self.salida(c, n);
        }
        self.potencia_sola(sola);
        self.resguarda(false);
    }
    /// Mide lo que marca cada antena sin emitir: es el cero de sus medidas.
    pub fn reposo(&mut self) {
        if self.r.ficha.ampli_dentro() {
            for (r, v) in [(0x1f, 0x128), (0x1e, 0), (0x20, 0x29)] {
                self.radio_pon(r, v);
            }
            for b in TX {
                for (r, v) in [(0x29, 0), (0x2a, 0), (0x2b, 3), (0x2c, 0), (0x30, 8), (0x31, 0), (0x32, 0), (0x28, 5), (0x2e, 0), (0x2f, 0x11), (0x2d, 0x0e)] {
                    self.radio_pon(b | r, v);
                }
            }
        }
        self.fuerza(13, 0, 3);
        self.calla();
        self.tono(4000, 0, Tono::Suelto);
        self.t.espera(20);
        let v = self.mide(Medida::Potencia, 1);
        self.calla();
        self.mide_nada();
        self.suelta(13);
        self.r.potencia.reposo = [v[0] as u8, v[2] as u8];
    }
    /// Enseña a la radio cuánta potencia es cada medida, según la curva de su memoria de calibración.
    pub fn curvas_medida(&mut self) {
        self.resguarda(true);
        self.suma(0x122, 1);
        self.quita(0x1e7, 0x8000);
        if self.r.ficha.medida_directa {
            self.suma(0x1e9, 0x4000);
        }
        for b in TX {
            self.toma_medida(b);
        }
        self.cambia(0x1e7, 0x7f, 0x40);
        self.cambia(0x222, 0xff, 0x40);
        self.pon(0x1e8, 0x3f0);
        let [r0, r1] = self.r.potencia.reposo.map(u16::from);
        self.pon(0x1e9, 0x8000 | r0 | r1 << 8);
        self.pon(0x1ea, self.r.potencia.objetivo as u16 * 0x101);
        for c in 0..2 {
            let [a1, b0, b1] = self.r.ficha.lado[c].curva.map(i32::from);
            self.tabla32(T_POTENCIA[c], 0, (0..64).map(|k| cociente(32 * (16 * b0 + b1 * k), 32768 + a1 * k).max(-8) as u32));
        }
        let resta = self.r.potencia.resta;
        for t in T_POTENCIA {
            self.tabla8(t, POR_VELOCIDAD, &resta);
        }
        self.resguarda(false);
    }
    /// De dónde sale la medida de potencia.
    fn toma_medida(&mut self, emisor: u16) {
        self.radio_pon(emisor | 0x2d, if self.r.ficha.ampli_dentro() { 0x0e } else { 0x11 });
    }
    /// Carga los 128 escalones de cada antena y lo que sale con cada uno.
    pub fn carga_escalones(&mut self) {
        let e = self.escalones();
        for t in T_POTENCIA {
            self.tabla32(t, ESCALONES, e.iter().copied());
        }
        for (k, v) in e.iter().enumerate() {
            let sale = tablas::DELTA_PGA[(v >> 24 & 0xf) as usize] as i32 as u32;
            for t in T_POTENCIA {
                self.tabla32(t, SALIDA + k as u16, [sale]);
            }
        }
    }
    /// Pasa las correcciones finas de cada antena a los 128 escalones.
    pub fn reparte_ajuste(&mut self) {
        self.resguarda(true);
        let v: [u16; 7] = self.tabla_lee(T_AJUSTE, 80);
        for c in 0..2 {
            let iq = (v[2 * c] as u32 & 0x3ff) << 10 | v[2 * c + 1] as u32 & 0x3ff;
            self.tabla32(T_POTENCIA[c], FINO_IQ, [iq; 128]);
        }
        for c in 0..2 {
            self.tabla32(T_POTENCIA[c], FINO_FUGA, [v[5 + c] as u32; 128]);
        }
        self.resguarda(false);
    }

    // ---- tonos ----
    /// Emite un tono puro hasta que se le diga [`Obra::calla`].
    pub fn tono(&mut self, khz: u32, amplitud: u16, para: Tono) {
        let (mhz, n) = match para {
            Tono::Convertidor if self.lee(0x01) & 0x8000 != 0 => (82, 164),
            Tono::Convertidor => (80, 160),
            _ => (20, 160),
        };
        let paso = (khz * 36 / mhz / 100) as i32;
        self.resguarda(true);
        self.tabla32(17, 0, (0..n).map(|k| {
            let (i, q) = onda(k * paso, amplitud as i32);
            (i as u32 & 0x3ff) << 10 | q as u32 & 0x3ff
        }));
        self.resguarda(false);

        self.resguarda(true);
        if self.r.potencia.antes_del_tono.is_none() {
            self.r.potencia.antes_del_tono = Some(self.multiplicador());
        }
        self.resguarda(false);
        self.pon(0xc6, n as u16 - 1);
        self.pon(0xc4, 0xffff);
        self.pon(0xc5, 0);
        let antes = self.lee(0xa1);
        self.suma(0xa1, 1);
        match para {
            Tono::Ajuste => {
                self.quita(0xc2, 0x8000);
                self.suma(0xc2, 0x8000);
            }
            Tono::Suelto => self.pon(0xc3, 1),
            Tono::Convertidor => self.pon(0xc3, 5),
        }
        if !self.hasta_que_se_apague(0xa4, 1, 1000) {
            self.r.fallos |= fallo::TONO;
        }
        self.pon(0xa1, antes);
    }
    pub fn calla(&mut self) {
        self.resguarda(true);
        let v = self.lee(0xc7);
        if v & 1 != 0 {
            self.suma(0xc3, 2);
        } else if v & 2 != 0 {
            self.quita(0xc2, 0x8000);
        }
        self.quita(0xc3, 4);
        if let Some(m) = self.r.potencia.antes_del_tono.take() {
            self.tabla16(T_AJUSTE, MULTIPLICA, &[m]);
        }
        self.resguarda(false);
    }
    /// Olvida el multiplicador que había antes del tono: el que hay ahora es el bueno.
    pub fn olvida_multiplicador(&mut self) {
        self.r.potencia.antes_del_tono = None;
    }

    // ---- medidas ----
    fn mide_nada(&mut self) {
        for (regs, bits) in [(CONV_F, 0x200), (CONV, 0x300), (FUERZA2, 0x20), (VARIOS, 0x3c)] {
            self.quita(regs[0], bits);
            self.quita(regs[1], bits);
        }
    }
    fn prepara_medida(&mut self, que: Medida) {
        for c in 0..2 {
            self.suma(CONV_F[c], 0x200);
            match que {
                Medida::Ancha1 | Medida::Ancha2 | Medida::Estrecha => {
                    self.quita(CONV[c], 0x300);
                    self.quita(VARIOS[c], 0x3c);
                    self.suma(VARIOS[c], match que {
                        Medida::Ancha1 => 8,
                        Medida::Ancha2 => 0x10,
                        _ => 0x20,
                    });
                    self.suma(FUERZA2[c], 0x20);
                }
                Medida::Temperatura => {
                    self.cambia(CONV[c], 0x300, 0x200);
                    self.cambia(CONV[c], 0xc00, 0x800);
                }
                Medida::Potencia => {
                    self.suma(CONV[c], 0x300);
                    self.suma(CONV[c], 0xc00);
                    self.toma_medida(TX[c]);
                    self.suma(CONV_F[c], 0x200);
                }
            }
        }
    }
    /// Suma de `n` medidas: las dos partes (I y Q) de la primera antena, y las de la segunda. Cada una va de -32 a 31.
    pub fn mide(&mut self, que: Medida, n: u8) -> [i32; 4] {
        const TOCA: [u16; 8] = [CONV[0], CONV[1], VARIOS[0], VARIOS[1], CONV_F[0], CONV_F[1], FUERZA2[0], FUERZA2[1]];
        let antes = TOCA.map(|r| self.lee(r));
        self.prepara_medida(que);
        let mut suma = [0; 4];
        for _ in 0..n {
            for (c, r) in [0x219, 0x21a].into_iter().enumerate() {
                let v = self.lee(r);
                suma[2 * c] += seis_bits(v);
                suma[2 * c + 1] += seis_bits(v >> 8);
            }
        }
        for (r, v) in TOCA.into_iter().zip(antes) {
            self.pon(r, v);
        }
        suma
    }
    /// Potencia con la que está saliendo un tono por cada antena, en cuartos de decibelio.
    pub fn mide_tono(&mut self, n: u8) -> [i32; 2] {
        let r = self.lee(0x1e9);
        let cero = [seis_bits(r), seis_bits(r >> 8)];
        let v = self.mide(Medida::Potencia, n);
        [0, 1].map(|c| {
            let k = (cero[c] - v[2 * c] / n as i32 + 64).clamp(0, 63);
            self.tabla_lee32(T_POTENCIA[c], k as u16) as i32
        })
    }
}

/// Un número con signo de 6 bits.
pub(crate) fn seis_bits(v: u16) -> i32 {
    ((v & 0x3f) as i32 ^ 0x20) - 0x20
}
/// División redondeada al más cercano.
pub(crate) fn cociente(a: i32, b: i32) -> i32 {
    match b {
        0 => i32::MIN,
        _ if (a > 0) == (b > 0) => (a + b / 2) / b,
        _ => (a - b / 2) / b,
    }
}
/// Coseno y seno de un ángulo en grados, por una amplitud. Son 18 giros cada vez más pequeños (el método CORDIC), sin decimales.
fn onda(grados: i32, amplitud: i32) -> (i32, i32) {
    const GIROS: [i32; 18] = [2949120, 1740967, 919879, 466945, 234379, 117304, 58666, 29335, 14668, 7334, 3667, 1833, 917, 458, 229, 115, 57, 29];
    let g = (grados + 180).rem_euclid(360) - 180;
    // solo sabe girar hasta 90 grados: lo demás es lo mismo con el signo cambiado
    let (g, signo) = match g {
        91.. => (g - 180, -1),
        ..=-91 => (g + 180, -1),
        _ => (g, 1),
    };
    let (mut x, mut y, mut va) = (39797, 0, 0);
    for (k, giro) in GIROS.into_iter().enumerate() {
        let (dx, dy) = (y >> k, x >> k);
        if g << 16 > va {
            (x, y, va) = (x - dx, y + dy, va + giro);
        } else {
            (x, y, va) = (x + dx, y - dy, va - giro);
        }
    }
    let redondo = |v: i32| if v >= 0 { ((v >> 15) + 1) >> 1 } else { -(((-v >> 15) + 1) >> 1) };
    (redondo(signo * x * amplitud), redondo(signo * y * amplitud))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn la_onda_es_redonda() {
        for g in -720..720 {
            let (x, y) = onda(g, 250);
            let a = (g as f64).to_radians();
            assert!((x as f64 - 250.0 * a.cos()).abs() <= 1.0 && (y as f64 - 250.0 * a.sin()).abs() <= 1.0, "{g}: {x} {y}");
        }
    }
    #[test]
    fn numeros_con_signo() {
        assert_eq!([0, 31, 32, 63, 0xffc1].map(seis_bits), [0, 31, -32, -1, 1]);
        assert_eq!([cociente(7, 2), cociente(-7, 2), cociente(7, -2), cociente(6, 4), cociente(5, 4)], [4, -4, -4, 2, 1]);
        assert_eq!(cociente(1, 0).max(-8), -8);
    }
    #[test]
    fn potencia_por_velocidad() {
        let mut f = Ficha::default();
        f.lado[0].tope = 78;
        f.lado[1].tope = 74;
        f.resta_ofdm = 0x4422_0000;
        f.resta_mcs = [0x2000, 0x6642, 0x3000, 0x8864, 0, 0, 0, 0];
        let (max, r) = por_velocidad(&f, 255);
        assert_eq!(max, 74 - 6);
        assert_eq!(&r[..4], &[0; 4]);
        // 54 Mb/s: cuatro escalones de medio decibelio menos
        assert_eq!((r[4], r[4 + 4 * 19]), (0, 8));
        assert_eq!(r[5 + 4 * 19], 12);
        assert_eq!(r[7 + 4 * 19], 16);
        // con un tope legal de 15 dBm, todas las que se pasaban se quedan en él
        let (max, r) = por_velocidad(&f, 60);
        assert_eq!((max, r[4 + 4 * 19]), (54, 0));
        // nunca menos del mínimo
        assert_eq!(por_velocidad(&Ficha::default(), 255), (32, [0; 84]));
    }
}
