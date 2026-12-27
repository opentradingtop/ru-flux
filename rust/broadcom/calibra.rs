//! Los ajustes finos: ninguna radio sale perfecta de fábrica, y esta se corrige escuchándose a sí misma. Emite un tono, lo recoge por
//! dentro y busca con qué correcciones se queda limpio. Se hace al entrar en una red y cuando cambia la temperatura.
use crate::potencia::{GANANCIA, MULTIPLICA, Medida, T_AJUSTE, T_MANIOBRAS, Tono, cociente};
use crate::radio::{CONV, CONV_F, CURVA, FUERZA, FUERZA2, MANDO, Mando, Maniobra, OTROS, Obra, RX, TX, VARIOS, fallo};
use crate::tablas;

pub(crate) struct Ajuste {
    /// Con qué se mide la fuerza de lo que llega (la radio, y 12 correcciones).
    pub medida: Option<([u16; 2], [u16; 12])>,
    /// Lo mejor que se encontró la última vez, para volver a ponerlo al arrancar otra vez la radio.
    pub guardado: Option<Guardado>,
    /// Por dónde iba la corrección del emisor.
    envio: Option<[u16; 11]>,
    /// Escalones de potencia: el de antes de calibrar, y el que da la fuerza que pide cada calibración.
    partida: [u8; 2],
    justo: [u8; 2],
    /// Capacidad de los filtros, de la última vez.
    filtro: u8,
}
impl Ajuste {
    pub const NUEVO: Ajuste = Ajuste { medida: None, guardado: None, envio: None, partida: [0; 2], justo: [0; 2], filtro: 0 };
}
#[derive(Clone, Copy)]
pub(crate) struct Guardado {
    recepcion: [u16; 4],
    radio: [u16; 8],
    envio: [u16; 8],
}
/// Correcciones de recepción: ganancia y fase de cada antena.
const RECEPCION: [u16; 4] = [0x9a, 0x9b, 0x9c, 0x9d];
/// Correcciones de la medida de fuerza: las estrechas y las dos anchas, cada una por antena y parte.
const FUERZAS: [u16; 12] = [0x1a6, 0x1ac, 0x1b2, 0x1b8, 0x1a4, 0x1aa, 0x1b0, 0x1b6, 0x1a5, 0x1ab, 0x1b1, 0x1b7];
/// Lo que se cuela del oscilador, fino y grueso, en la radio de cada antena.
const FUGAS: [u16; 8] = [TX[0] | 0x21, TX[0] | 0x22, TX[1] | 0x21, TX[1] | 0x22, TX[0] | 0x23, TX[0] | 0x24, TX[1] | 0x23, TX[1] | 0x24];

/// Fuerza de las dos partes de lo recibido y lo que tienen en común.
#[derive(Clone, Copy, Default)]
struct Recogido {
    i: u32,
    q: u32,
    iq: i32,
}
impl Recogido {
    fn total(&self) -> u32 {
        self.i.wrapping_add(self.q)
    }
}

impl Obra<'_> {
    pub fn calibra(&mut self, entera: bool) {
        self.t.para(true);
        self.r.ajuste.partida = [self.escalon(0), self.escalon(1)];
        let sola = self.r.potencia.sola;
        self.potencia_sola(false);
        self.busca_fuerza(if self.r.ficha.ampli_dentro() { 11 } else { 10 });
        self.resguarda(true);
        let ganancia: [u16; 2] = self.tabla_lee(T_MANIOBRAS, GANANCIA);
        self.resguarda(false);
        let ganancia = ganancia.map(|g| g & 0x7fff);
        if self.ajusta_envio(ganancia, entera) {
            if self.r.ficha.ampli_dentro() {
                self.endereza();
            }
            // un respiro: que salga y entre lo que estuviera esperando
            self.t.para(false);
            self.t.comparte(0xb8, 10_000);
            self.t.para(true);
            self.ajusta_recepcion(ganancia, entera);
            self.guarda_ajuste();
            self.reparte_ajuste();
        }
        self.calibra_medida();
        if entera {
            self.reposo();
            self.curvas_medida();
        }
        self.clava();
        for c in 0..2 {
            let n = self.r.ajuste.partida[c];
            self.pon_escalon(c, n, false);
        }
        self.potencia_sola(sola);
        self.t.para(false);
    }
    pub fn temperatura(&mut self) -> i16 {
        const TOCA: [u16; 5] = [0xca, CONV[0], CONV[1], CONV_F[0], CONV_F[1]];
        let sensor = self.radio(0x25);
        let antes = TOCA.map(|r| self.lee(r));
        self.radio_pon(0x25, 1);
        let a = self.mide(Medida::Temperatura, 1)[1];
        self.radio_pon(0x25, 5);
        let b = self.mide(Medida::Temperatura, 1)[1];
        self.radio_pon(0x25, 1);
        self.radio_pon(0x25, sensor);
        for (r, v) in TOCA.into_iter().zip(antes) {
            self.pon(r, v);
        }
        let ajuste = match self.r.ficha.temp_ajuste {
            0 => 0,
            v => (v as i32 - 32).clamp(-16, 16),
        };
        ((126 * (a + b) + 3987) / 64 + ajuste) as i16
    }

    // ---- la medida de fuerza ----
    fn corrige_fuerza(&mut self, que: Medida, c: usize, parte: usize, v: i32) {
        let primera = match que {
            Medida::Estrecha => 0x1a6,
            Medida::Ancha1 => 0x1a4,
            _ => 0x1a5,
        };
        self.pon(primera + 6 * (2 * c + parte) as u16, (v.clamp(-32, 31) & 0x3f) as u16);
    }
    /// Deja a cero la medida de fuerza: sin señal, cada antena tiene que marcar lo que se espera.
    pub fn calibra_medida(&mut self) {
        const VECES: i32 = 8;
        const TOCA: [u16; 13] = [CONV_F[0], CONV_F[1], CONV[0], CONV[1], FUERZA[0], FUERZA[1], FUERZA2[0], FUERZA2[1], 0x78, VARIOS[0], VARIOS[1], OTROS[0], OTROS[1]];
        let clases = self.atiende(0, 0);
        self.atiende(7, 4);
        let recorte = self.recorte();
        self.pon_recorte([0xffff; 2]);
        let mandos = MANDO.map(|r| self.lee(r));
        let antes = TOCA.map(|r| self.lee(r));
        self.manda(Mando::Nada, 0, 3);
        self.manda(Mando::Antena, 1, 3);
        for (que, v) in [(0, 0), (1, 1), (7, 1), (6, 1), (4, 0), (5, 1)] {
            self.fuerza(que, v, 3);
        }
        for c in 0..2 {
            self.corrige_fuerza(Medida::Estrecha, c, 0, 0);
            self.corrige_fuerza(Medida::Estrecha, c, 1, 0);
            // el nivel de referencia que deja las dos partes más cerca de cero
            let nivel = |v: u16| v << 2;
            let mut visto = [[0; 2]; 8];
            for (k, v) in visto.iter_mut().enumerate() {
                self.radio_cambia(RX[c] | 0x2b, 0x1c, nivel(k as u16));
                let m = self.mide(Medida::Estrecha, VECES as u8);
                *v = [m[2 * c], m[2 * c + 1]];
            }
            let (mejor, _) = visto.iter().enumerate().fold((0, i32::MAX), |a, (k, v)| {
                let lejos = v[0] * v[0] + v[1] * v[1];
                if lejos < a.1 { (k, lejos) } else { a }
            });
            self.radio_cambia(RX[c] | 0x2b, 0x1c, nivel(mejor as u16));
            // si siempre marcaba el máximo, no estaba midiendo nada
            let atascada = visto.iter().all(|v| v[0] == 31 * VECES);
            for p in 0..2 {
                let v = if p == 0 && atascada { -32 } else { cociente(-visto[mejor][p], VECES) };
                self.corrige_fuerza(Medida::Estrecha, c, p, v);
            }
        }
        for c in 0..2 {
            for que in [Medida::Ancha1, Medida::Ancha2] {
                self.corrige_fuerza(que, c, 0, 0);
                self.corrige_fuerza(que, c, 1, 0);
                let m = self.mide(que, VECES as u8);
                let v = cociente(29 * VECES - m[2 * c], VECES);
                self.corrige_fuerza(que, c, 0, v);
                self.corrige_fuerza(que, c, 1, v);
            }
        }
        for (r, v) in MANDO.into_iter().zip(mandos) {
            self.pon(r, v);
        }
        self.maniobra(Maniobra::AEscuchar);
        for c in 0..2 {
            self.suma(FUERZA[c], 1);
            self.suma(0x78, 1 << c);
            self.quita(FUERZA[c], 1);
        }
        for (r, v) in TOCA.into_iter().zip(antes) {
            self.pon(r, v);
        }
        self.r.ajuste.medida = Some((RX.map(|b| self.radio(b | 0x2b)), FUERZAS.map(|r| self.lee(r))));
        self.atiende(7, clases);
        self.pon_recorte(recorte);
    }
    pub fn recupera_medida(&mut self) {
        let Some((radio, fuerzas)) = self.r.ajuste.medida else { return };
        for c in 0..2 {
            self.radio_cambia(RX[c] | 0x2b, 0x1c, radio[c]);
        }
        for (r, v) in FUERZAS.into_iter().zip(fuerzas) {
            self.pon(r, v);
        }
    }

    // ---- guardar y recuperar ----
    fn guarda_ajuste(&mut self) {
        self.resguarda(true);
        let recepcion = RECEPCION.map(|r| self.lee(r));
        let radio = FUGAS.map(|r| self.radio(r));
        let envio = self.tabla_lee(T_AJUSTE, 80);
        self.r.ajuste.guardado = Some(Guardado { recepcion, radio, envio });
        self.resguarda(false);
    }
    pub fn recupera_ajuste(&mut self) {
        let Some(g) = self.r.ajuste.guardado else { return };
        self.tabla16(T_AJUSTE, 80, &g.envio[..4]);
        self.tabla16(T_AJUSTE, 88, &g.envio[..4]);
        self.tabla16(T_AJUSTE, 85, &g.envio[5..7]);
        self.tabla16(T_AJUSTE, 93, &g.envio[5..7]);
        for (r, v) in FUGAS.into_iter().zip(g.radio) {
            self.radio_pon(r, v);
        }
        self.pon_recepcion(g.recepcion);
    }
    fn pon_recepcion(&mut self, v: [u16; 4]) {
        for (r, v) in RECEPCION.into_iter().zip(v) {
            self.pon(r, v);
        }
    }

    // ---- el emisor ----
    /// Busca, en cada antena, el escalón con el que el tono sale a una potencia (en decibelios).
    fn busca_fuerza(&mut self, db: i32) {
        const TOCA: [u16; 4] = [MANDO[0], MANDO[1], FUERZA[0], FUERZA[1]];
        let partida = self.r.ajuste.partida;
        self.pon_escalon(0, partida[0], true);
        self.pon_escalon(1, partida[1], true);
        self.resguarda(true);
        self.r.protege = false;
        let antes = TOCA.map(|r| self.lee(r));
        self.manda(Mando::Amplificador, 1, 3);
        self.manda(Mando::Antena, 2, 1);
        self.manda(Mando::Antena, 8, 2);
        let banda = self.lee(0x01);
        self.quita(0x01, 0x8000);
        let m = self.multiplicador();
        for c in 0..2 {
            // el tono, solo por una antena
            let solo = [m & if c == 0 { 0xff00 } else { 0x00ff }];
            let mut n = partida[c];
            for _ in 0..2 {
                self.tono(2500, 250, Tono::Suelto);
                self.tabla16(T_AJUSTE, MULTIPLICA, &solo);
                self.tabla16(T_AJUSTE, MULTIPLICA + 8, &solo);
                self.t.espera(50);
                let sale = self.mide_tono(64)[c];
                self.olvida_multiplicador();
                self.calla();
                n = (n as i32).saturating_sub((db * 4).saturating_sub(sale)).clamp(0, 127) as u8;
                self.pon_escalon(c, n, true);
            }
            self.r.ajuste.justo[c] = n;
        }
        let justo = self.r.ajuste.justo;
        self.pon_escalon(0, justo[0], true);
        self.pon_escalon(1, justo[1], true);
        self.pon(0x01, banda);
        for (r, v) in TOCA.into_iter().zip(antes) {
            self.pon(r, v);
        }
        self.r.protege = true;
        self.resguarda(false);
    }
    /// Corrige el emisor: que las dos partes de la señal salgan iguales, y que no se cuele el oscilador. Dice si lo consiguió.
    fn ajusta_envio(&mut self, ganancia: [u16; 2], entera: bool) -> bool {
        // cuánto sube el tono en cada paso, y con qué finura se corrige (la fuga del oscilador, y la diferencia entre las partes)
        const FUGA: [u16; 18] = [0x300, 0x500, 0x700, 0x900, 0xd00, 0x1100, 0x1900, 0x1901, 0x1902, 0x1903, 0x1904, 0x1905, 0x1906, 0x1907, 0x2407, 0x3207, 0x4607, 0x6407];
        const PARTES: [u16; 18] = [0x200, 0x300, 0x600, 0x900, 0xd00, 0x1100, 0x1900, 0x2400, 0x3200, 0x4600, 0x6400, 0x6401, 0x6402, 0x6403, 0x6404, 0x6405, 0x6406, 0x6407];
        // lo que tiene que buscar en cada paso; lo mismo para cada antena
        const DE_CERO: [u16; 6] = [0x8434, 0x8334, 0x8084, 0x8267, 0x8056, 0x8234];
        const REPASO: [u16; 6] = [0x8423, 0x8323, 0x8073, 0x8256, 0x8045, 0x8223];
        const RADIO: [u16; 11] = [0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32];
        let dentro = self.r.ficha.ampli_dentro();
        self.sorda(true);
        self.r.protege = false;
        let ganancia_antes: [u16; 2] = self.tabla_lee(T_MANIOBRAS, GANANCIA);
        self.tabla16(T_MANIOBRAS, GANANCIA, &ganancia);

        // la radio se escucha por dentro
        let mut radio = [[0; 11]; 2];
        for c in 0..2 {
            radio[c] = RADIO.map(|r| self.radio(TX[c] | r));
            let (de_donde, cuanto) = if dentro { (6, 0x11) } else { (0, 0x20) };
            for (r, v) in [(0x28, 6), (0x29, 0x40), (0x2a, 0x55), (0x2b, 0), (0x2c, 0), (0x2e, 0), (0x2d, de_donde), (0x2f, cuanto), (0x30, 0), (0x31, 0), (0x32, 0)] {
                self.radio_pon(TX[c] | r, v);
            }
        }
        let conv = CONV.map(|r| self.lee(r));
        self.cambia(CONV[0], 0xf00, 0xa00);
        self.cambia(CONV[1], 0xf00, 0xa00);
        let mut conv_f = [0; 2];
        for c in 0..2 {
            conv_f[c] = self.lee(CONV_F[c]);
            self.pon(CONV_F[c], conv_f[c] | 0x600);
        }
        let banda = self.lee(0x01);
        self.quita(0x01, 0x8000);
        let mut entrada = [0; 2];
        for (v, n) in entrada.iter_mut().zip([3, 0x13]) {
            [*v] = self.tabla_lee(8, n);
            self.tabla16(8, n, &[0]);
        }
        let mandos = MANDO.map(|r| self.lee(r));
        self.manda(Mando::Amplificador, !dentro as u16, 3);
        self.manda(Mando::Antena, 2, 1);
        self.manda(Mando::Antena, 8, 2);
        let curva = CURVA.map(|r| self.lee(r));
        self.quita(CURVA[0], 1);
        self.quita(CURVA[1], 1);

        self.tabla16(T_AJUSTE, 0, &FUGA);
        self.tabla16(T_AJUSTE, 32, &PARTES);
        self.pon(0xc2, 0x8aa9);
        self.tono(2500, 250, Tono::Ajuste);
        let (desde, pasos) = match self.r.ajuste.envio {
            Some(v) if !entera => (v, REPASO),
            _ => ([0; 11], DE_CERO),
        };
        self.tabla16(T_AJUSTE, 64, &desde);
        let mut bien = true;
        'pasos: for c in 0..2 {
            for paso in pasos {
                self.pon(0xc1, 0x7966);
                if matches!(paso >> 8 & 0xf, 1 | 3 | 4) {
                    self.tabla16(T_AJUSTE, 69 + c, &[0]);
                }
                self.pon(0xc0, paso | c << 12);
                if !self.hasta_que_se_apague(0xc0, 0xc000, 20_000) {
                    bien = false;
                    break 'pasos;
                }
                let v: [u16; 11] = self.tabla_lee(T_AJUSTE, 96);
                self.tabla16(T_AJUSTE, 64, &v);
            }
        }
        if bien {
            let v: [u16; 4] = self.tabla_lee(T_AJUSTE, 96);
            self.tabla16(T_AJUSTE, 80, &v);
            self.tabla16(T_AJUSTE, 88, &v);
            let v: [u16; 2] = self.tabla_lee(T_AJUSTE, 101);
            self.tabla16(T_AJUSTE, 85, &v);
            self.tabla16(T_AJUSTE, 93, &v);
            self.r.ajuste.envio = Some(self.tabla_lee(T_AJUSTE, 96));
        } else {
            self.r.fallos |= fallo::CAL_ENVIO;
            self.r.ajuste.envio = None;
        }
        self.calla();
        self.pon(0xc2, 0);

        for (regs, v) in [(CONV, conv), (CONV_F, conv_f)] {
            self.pon(regs[0], v[0]);
            self.pon(regs[1], v[1]);
        }
        self.pon(0x01, banda);
        self.tabla16(8, 3, &entrada[..1]);
        self.tabla16(8, 0x13, &entrada[1..]);
        for (regs, v) in [(MANDO, mandos), (CURVA, curva)] {
            self.pon(regs[0], v[0]);
            self.pon(regs[1], v[1]);
        }
        self.limpia();
        self.tabla16(T_MANIOBRAS, GANANCIA, &ganancia_antes);
        for c in 0..2 {
            for (r, v) in RADIO.into_iter().zip(radio[c]) {
                self.radio_pon(TX[c] | r, v);
            }
        }
        self.r.protege = true;
        self.sorda(false);
        bien
    }

    // ---- el receptor ----
    /// Corrige el receptor: emite por una antena y escucha por la otra. `entera`, también la anchura de los filtros.
    fn ajusta_recepcion(&mut self, ganancia: [u16; 2], entera: bool) {
        let banda = self.lee(0x01);
        self.quita(0x01, 0x8000);
        self.sorda(true);
        self.r.protege = false;
        let ganancia_antes: [u16; 2] = self.tabla_lee(T_MANIOBRAS, GANANCIA);
        self.tabla16(T_MANIOBRAS, GANANCIA, &ganancia);
        for c in 0..2 {
            let otra = 1 - c;
            let toca = [0xa2, CONV[c], CONV_F[c], MANDO[0], MANDO[1], OTROS[0], OTROS[1], FUERZA[0], FUERZA[1], CURVA[0], CURVA[1]];
            let antes = toca.map(|r| self.lee(r));
            self.quita(CURVA[0], 1);
            self.quita(CURVA[1], 1);
            // la otra antena envía, y esta escucha
            for (corre, cual) in [(12, otra), (0, otra), (4, c), (8, c)] {
                self.cambia(0xa2, 0xf << corre, (1 << cual) << corre);
            }
            self.quita(CONV[c], 4);
            self.suma(CONV_F[c], 4);
            self.quita(CONV[c], 3);
            self.suma(CONV_F[c], 3);
            self.manda(Mando::Amplificador, 0, 3);
            self.fuerza(3, 0, 3);
            self.maniobra(Maniobra::AEnviar);
            self.manda(Mando::Antena, [1, 4][c], 1 << c);
            self.manda(Mando::Antena, [8, 2][c], 1 << otra);
            let por_dentro = [TX[otra] | 0x27, RX[c] | 0x20, RX[c] | 0x34];
            let radio = por_dentro.map(|r| self.radio(r));
            self.radio_cambia(por_dentro[2], 0xf0, 0);
            self.radio_pon(por_dentro[0], 6);
            self.radio_pon(por_dentro[1], 6);

            self.busca_ganancia(c, Tono::Suelto);
            self.tono(2000, 181, Tono::Suelto);
            self.iguala_recepcion(c);
            self.calla();
            if entera && c == 1 {
                self.busca_ganancia(c, Tono::Convertidor);
                self.r.ajuste.filtro = self.busca_filtro();
            }

            for (r, v) in por_dentro.into_iter().zip(radio) {
                self.radio_pon(r, v);
            }
            for (r, v) in toca.into_iter().zip(antes) {
                self.pon(r, v);
            }
            self.maniobra(Maniobra::AEscuchar);
        }
        if entera {
            // los filtros de las dos antenas salen iguales: están en el mismo chip
            let f = self.r.ajuste.filtro as i32;
            self.radio_pon(RX[0] | 0x6b, f as u16 | 0x80);
            for c in 0..2 {
                let mut envio = f - 2;
                if self.r.ficha.ampli_dentro() {
                    envio += 12;
                    self.radio_pon(TX[c] | 0x78, 0x13);
                }
                self.radio_pon(RX[c] | 0x62, (((f - 12) >> 1) + 10).clamp(0, 31) as u16 | 0x80);
                self.radio_pon(TX[c] | 0x69, envio.clamp(0, 31) as u16 | 0x80);
            }
        }
        self.pon(0x01, banda);
        self.limpia();
        self.suelta(12);
        self.maniobra(Maniobra::AEscuchar);
        self.tabla16(T_MANIOBRAS, GANANCIA, &ganancia_antes);
        self.r.protege = true;
        self.sorda(false);
    }
    /// Mide lo que se recibe durante unas muestras, por las dos antenas.
    fn recoge(&mut self, muestras: u16) -> Option<[Recogido; 2]> {
        self.pon(0x12b, muestras);
        self.cambia(0x12a, 0xff, 32);
        self.quita(0x129, 2);
        self.suma(0x129, 1);
        if !self.hasta_que_se_apague(0x129, 1, 10_000) {
            self.r.fallos |= fallo::CAL_RECEPCION;
            return None;
        }
        let mut suma = |r: u16| (self.lee(r + 1) as u32) << 16 | self.lee(r) as u32;
        Some([0x12c, 0x134].map(|r| Recogido { i: suma(r + 2), q: suma(r + 4), iq: suma(r) as i32 }))
    }
    /// Busca la ganancia con la que lo recibido ni se pierde ni satura.
    fn busca_ganancia(&mut self, c: usize, tono: Tono) {
        const JUSTO: u32 = 10_000;
        let antes = RECEPCION.map(|r| self.lee(r));
        self.pon_recepcion([0; 4]);
        let escala = &tablas::ESCALERA_RX;
        let junta = |k: usize, final_: u8| {
            let (_, b1, b0, l2, l1, _) = escala[k];
            (final_ as u16) << 12 | (b1 as u16) << 10 | (b0 as u16) << 8 | 3 << 4 | (l2 as u16) << 2 | l1 as u16
        };
        let mut k = 3;
        let mut previo: Option<(usize, u32)> = None;
        let mut sobra = false;
        let (mejor, fuerza) = loop {
            self.fuerza(12, junta(k, escala[k].0), 3);
            // la primera casilla no trae escalón: el más flojo
            self.pon_escalon(1 - c, u8::try_from(escala[k].5).unwrap_or(127), false);
            self.tono(2000, 181, tono);
            let v = self.recoge(1024).unwrap_or_default()[c];
            let v = (v.i.saturating_add(512) >> 10) + (v.q.saturating_add(512) >> 10);
            self.calla();
            let fuerte = v > JUSTO;
            match previo {
                None => sobra = fuerte,
                Some(p) if fuerte != sobra => break if fuerte { p } else { (k, v) },
                _ => {}
            }
            if k == if sobra { 0 } else { escala.len() - 1 } {
                break (k, v);
            }
            previo = Some((k, v));
            k = if sobra { k - 1 } else { k + 1 };
        };
        let falta = 13 - (32 - fuerza.leading_zeros() as i32);
        let ultima = (escala[mejor].0 as i32 + falta).clamp(0, 10) as u8;
        self.fuerza(12, junta(mejor, ultima), 3);
        self.pon_recepcion(antes);
    }
    /// Con el tono puesto, calcula cuánto se desvían las dos partes de lo recibido y lo corrige.
    fn iguala_recepcion(&mut self, c: usize) {
        let mut v = RECEPCION.map(|r| self.lee(r));
        self.pon_recepcion([0; 4]);
        for _ in 0..3 {
            if let Some([a, b]) = self.recoge(0x4000).and_then(|r| desvio(&r[c])) {
                v[2 * c] = a;
                v[2 * c + 1] = b;
                break;
            }
        }
        self.pon_recepcion(v);
    }
    /// Ajusta la anchura de los filtros con dos tonos: uno que tiene que pasar entero y otro que cae justo en el borde.
    fn busca_filtro(&mut self) -> u8 {
        const BORDE: u32 = 28606; // lo que tiene que quedar del segundo tono, sobre 65536
        const FILTRO: [u16; 10] = [0x267, 0x268, 0x269, 0x26a, 0x26b, 0x26c, 0x26d, 0x26e, 0x26f, 0x270];
        let (envia, recibe) = (TX[0] | 0x69, RX[1] | 0x62);
        let radio = [self.radio(envia), self.radio(recibe)];
        let directo = self.lee(0x48) & 0x100;
        let filtro = FILTRO.map(|r| self.lee(r));
        const TOCA: [u16; 5] = [FUERZA[0], FUERZA[1], 0xf8, 0xfa, OTROS[1]];
        let antes = TOCA.map(|r| self.lee(r));
        self.radio_pon(envia, 0x80);
        self.radio_pon(recibe, 0x9f);
        self.suma(0x48, 0x100);
        for (k, r) in FILTRO.into_iter().enumerate() {
            self.pon(r, if k % 5 == 0 { 0x2d4 } else { 0 });
        }
        self.suma(FUERZA[1], 0x100);
        self.suma(FUERZA[0], 0x8000);
        self.suma(FUERZA[1], 0x200);
        self.suma(FUERZA[1], 0x400);
        self.cambia(0xf8, 0x1c00, 4 << 10);
        self.cambia(0xfa, 7, 7);
        self.cambia(0xfa, 0x70, 0x70);
        self.cambia(OTROS[1], 0x700, 2 << 8);

        let mide = |o: &mut Self| o.recoge(1024).unwrap_or_default()[1].total() >> 11;
        let mut v = 0x90;
        let mut entero = 1;
        let mut cerca = |o: &mut Self, v: u16, paso: u16| {
            o.radio_pon(RX[1] | 0x6b, v);
            if paso == 16 {
                o.tono(3000, 181, Tono::Convertidor);
                o.t.espera(2);
                entero = mide(o).max(1);
                o.tono(9500, 181, Tono::Convertidor);
                o.t.espera(2);
            }
            (((mide(o) as u64) << 16) / entero as u64).min(u32::MAX as u64) as u32
        };
        for paso in [16, 8, 4, 2] {
            let mitad = paso / 2;
            v = if cerca(self, v, paso) > BORDE { v + mitad } else { v - mitad };
        }
        let previo = (v, cerca(self, v, 1));
        v = if previo.1 > BORDE { v + 1 } else { v - 1 };
        let ultimo = (v, cerca(self, v, 0));
        let mejor = if previo.1.abs_diff(BORDE) < ultimo.1.abs_diff(BORDE) { previo.0 } else { ultimo.0 };
        let mejor = if (137..=142).contains(&mejor) { mejor } else { 140 };
        self.radio_pon(RX[1] | 0x6b, mejor);

        self.calla();
        self.radio_pon(envia, radio[0]);
        self.radio_pon(recibe, radio[1]);
        self.cambia(0x48, 0x100, directo);
        for (r, v) in FILTRO.into_iter().zip(filtro).chain(TOCA.into_iter().zip(antes)) {
            self.pon(r, v);
        }
        (mejor - 0x80) as u8
    }
}

/// Las dos correcciones (en 1/1024) que igualan las partes de lo recibido: cuánto de una hay en la otra, y cuánto difieren en fuerza.
fn desvio(r: &Recogido) -> Option<[u16; 2]> {
    // lo que tienen en común dos señales nunca pasa de lo que da su fuerza: si pasa, la medida no vale
    if r.i == 0 || r.q == 0 || (r.iq.unsigned_abs() as u64).pow(2) > r.i as u64 * r.q as u64 {
        return None;
    }
    let (i, q, iq) = (r.i as i64, r.q as i64, r.iq as i64);
    let a = ((i >> 1) - (iq << 10)) / i;
    let b = ((q << 20) / i - a * a).max(0);
    Some([a, b.isqrt() - 1024].map(|v| v as u16 & 0x3ff))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn correcciones_de_recepcion() {
        let r = |i, q, iq| desvio(&Recogido { i, q, iq });
        // iguales y sin nada en común: no hay que corregir nada
        assert_eq!(r(1 << 24, 1 << 24, 0), Some([0, 0]));
        // un 10 % más fuerte la segunda, y un 5 % de una en la otra
        let v = r(1_000_000, 1_210_000, 50_000).unwrap();
        assert_eq!(v[0], (-50i16) as u16 & 0x3ff);
        assert!((100..=103).contains(&v[1]), "{v:?}");
        // medidas imposibles: no se toca nada, y nunca se cuelga
        assert_eq!(r(0, 0, 0), None);
        assert_eq!(r(1, 0, i32::MIN), None);
        for (i, q, iq) in [(1, u32::MAX, i32::MAX), (1, u32::MAX, 65535), (u32::MAX, 1, i32::MIN), (u32::MAX, u32::MAX, -1), (3, 1, 0)] {
            r(i, q, iq);
        }
    }
}
