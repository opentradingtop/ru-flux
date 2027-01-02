//! El panel táctil (Synaptics, y los de Apple) con el sistema al mando: el panel solo dice dónde están los dedos y aquí se decide qué hacen.
//! Un dedo mueve el puntero, un toque es una pulsación, dos dedos deslizan la página y tres que se separan o se juntan la
//! acercan o la alejan. Todo con números enteros (lo usa el núcleo) y en micras, para que dé igual el tamaño del panel.
use crate::Suceso;

/// Lo que mide el panel, en sus unidades, y cuántas entran en un milímetro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medidas { pub x0: i32, pub x1: i32, pub y0: i32, pub y1: i32, pub rx: i32, pub ry: i32 }
impl Medidas {
    /// Lo normal en estos paneles, por si el equipo no lo dice o dice algo que no puede ser.
    pub const NORMAL: Medidas = Medidas { x0: 1472, x1: 5472, y0: 1408, y1: 4448, rx: 60, ry: 75 };
    /// Con lo que contesta el panel: su resolución (pregunta 08), el máximo (0D) y el mínimo (0F).
    pub fn de(res: Option<[u8; 3]>, max: Option<[u8; 3]>, min: Option<[u8; 3]>) -> Medidas {
        let mut m = Medidas::NORMAL;
        if let Some([x, vale, y]) = res && vale & 0x80 != 0 && (15..=200).contains(&x) && (15..=200).contains(&y) {
            (m.rx, m.ry) = (x as i32, y as i32);
        }
        let punto = |r: [u8; 3]| ((r[0] as i32) << 5 | (r[1] as i32 & 0x0F) << 1, (r[2] as i32) << 5 | (r[1] as i32 & 0xF0) >> 3);
        let (x1, y1) = max.map_or((m.x1, m.y1), punto);
        let (x0, y0) = min.map_or((m.x0, m.y0), punto);
        if x1 - x0 > 1500 && y1 - y0 > 800 && x1 < 8192 && y1 < 8192 {
            (m.x0, m.x1, m.y0, m.y1) = (x0, x1, y0, y1);
        }
        m
    }
}
/// Lo que sabe hacer el panel.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Sabe {
    /// Todo el panel es un botón, sin botones aparte.
    pub clic: bool,
    /// Manda la posición del segundo dedo.
    pub segundo: bool,
    /// Cuenta los dedos (dos, tres o más).
    pub cuenta: bool,
    /// Botones que no son suyos y van cableados a él: en los ThinkPad desde 2014, los tres del TrackPoint.
    pub demas: u8,
}

/// Lo que puede elegir el usuario.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Gustos {
    /// La página sigue a los dedos, como en un teléfono (si no, va como la rueda de un ratón).
    pub como_movil: bool,
}

// ---- milésimas de segundo
/// Un toque dura menos que esto.
const TOQUE: u64 = 190;
/// Lo que se espera el segundo toque (para la doble pulsación o para arrastrar).
const ENTRE_TOQUES: u64 = 180;
/// Tras una tecla, el roce de la mano en el panel no cuenta.
const TECLEANDO: u64 = 350;
/// Sin noticias del panel en este tiempo, no hay dedo.
const PERDIDO: u64 = 400;
/// Al hundir el panel el dedo se mueve sin querer.
const AL_HUNDIR: u64 = 90;
// ---- micras
const QUIETO: i32 = 250;
const TOQUE_MUEVE: i32 = 1300;
const EMPIEZA_A_DESLIZAR: i32 = 1000;
/// Más que esto de un paquete a otro no es un dedo que se mueve, sino otro dedo.
const SALTO: i32 = 14_000;
/// Cuánto hay que separar o juntar los dedos por cada paso de zoom, y para el primero.
const PASO_ZOOM: i32 = 5_000;
const PRIMER_ZOOM: i32 = 4_000;
/// El borde derecho desplaza en los paneles que no distinguen dos dedos; los botones de los que se hunden, abajo.
const BORDE: i32 = 5_000;
const BOTONES: i32 = 9_000;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fase { Nada, Puntero, Dos, Desliza, Tres, Pellizca, Borde, Espera, Palma }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Punto { x: i32, y: i32 }
impl Punto {
    fn menos(self, o: Punto) -> Punto { Punto { x: self.x - o.x, y: self.y - o.y } }
    fn medio(self, o: Punto) -> Punto { Punto { x: (self.x + o.x) / 2, y: (self.y + o.y) / 2 } }
    fn largo(self) -> i32 { ((self.x as i64 * self.x as i64 + self.y as i64 * self.y as i64) as u64).isqrt() as i32 }
}

pub struct Panel {
    m: Medidas,
    sabe: Sabe,
    /// Dice con exactitud dónde está cada dedo, y todos en el mismo paquete.
    fino: bool,
    pub gustos: Gustos,
    fase: Fase,
    /// Dedos ahora, y los que ha llegado a haber en este contacto.
    n: u8, max: u8,
    empezo: u64, ultimo: u64, tecla: u64, hundido_en: u64, cambio: u64,
    /// Se ha movido, se ha hundido el panel o venía de estar escribiendo: ya no es un toque.
    no_toque: bool,
    /// Dónde estaba el dedo la última vez y desde dónde se cuenta que se mueve. `sin_ref`: hay que tomarlo de nuevo.
    antes: Punto, antes2: Punto, desde: Punto, sin_ref: bool, con2: bool,
    segundo: Option<(Punto, u64)>, contados: u8,
    velocidad: i32,
    /// Lo que no llega a un punto de la pantalla.
    resto: Punto,
    distancia: i32, primero: bool,
    /// Botones: los del panel (o el que toca al hundirlo), los del TrackPoint y el de un toque, con cuándo se suelta.
    panel: i32, punto: i32, demas: i32, toque: i32, suelta: u64,
    dichos: i32,
}

impl Panel {
    pub const fn nuevo() -> Self {
        let p = Punto { x: 0, y: 0 };
        Panel {
            m: Medidas::NORMAL, sabe: Sabe { clic: false, segundo: false, cuenta: false, demas: 0 }, fino: false, gustos: Gustos { como_movil: false },
            fase: Fase::Nada, n: 0, max: 0, empezo: 0, ultimo: 0, tecla: 0, hundido_en: 0, cambio: 0, no_toque: false,
            antes: p, antes2: p, desde: p, sin_ref: true, con2: false, segundo: None, contados: 0, velocidad: 0, resto: p,
            distancia: 0, primero: true, panel: 0, punto: 0, demas: 0, toque: 0, suelta: 0, dichos: 0,
        }
    }
    pub fn prepara(&mut self, m: Medidas, sabe: Sabe) {
        let g = self.gustos;
        *self = Panel { m, sabe, gustos: g, ..Panel::nuevo() };
    }
    /// Un panel de Apple, de esas medidas en micras. Los paquetes se le dan con `marco`.
    pub fn prepara_fino(&mut self, ancho: i32, alto: i32) {
        self.prepara(Medidas { x0: 0, x1: ancho, y0: 0, y1: alto, rx: 1000, ry: 1000 }, Sabe { clic: true, segundo: true, cuenta: true, demas: 0 });
        self.fino = true;
    }
    pub fn sabe(&self) -> Sabe { self.sabe }
    pub fn dedos(&self) -> u8 { self.n }
    /// Hace falta llamar a `pulso`.
    pub fn pendiente(&self) -> bool { self.n > 0 || self.toque != 0 }
    /// Se ha pulsado una tecla que no es Ctrl, Mayús ni parecidas.
    pub fn teclea(&mut self, t: u64) { self.tecla = t.max(1); }

    fn botones(&self) -> i32 { self.panel | self.punto | self.demas | self.toque }
    /// Dice los botones si han cambiado, o el movimiento si lo hay.
    fn mueve(&mut self, dx: i32, dy: i32, sale: &mut impl FnMut(Suceso)) {
        let b = self.botones();
        if dx != 0 || dy != 0 || b != self.dichos {
            self.dichos = b;
            sale(Suceso::Raton { dx, dy, botones: b, rueda: 0 });
        }
    }
    /// Pasa el tiempo: suelta el botón de un toque y se da cuenta de que el panel ha callado con el dedo puesto.
    pub fn pulso(&mut self, t: u64, sale: &mut impl FnMut(Suceso)) {
        if self.toque != 0 && t >= self.suelta {
            self.toque = 0;
            self.mueve(0, 0, sale);
        }
        if self.n > 0 && t > self.ultimo + PERDIDO {
            self.no_toque = true;
            self.dedos_a(0, t, Punto::default(), sale);
        }
    }

    /// Un paquete de 6 bytes del panel, ya comprobado.
    pub fn paquete(&mut self, p: [u8; 6], t: u64, sale: &mut impl FnMut(Suceso)) {
        let p = p.map(|x| x as i32);
        if p[0] & 0xFC == 0x84 && p[3] & 0xCC == 0xC4 {
            // el TrackPoint y sus botones, que llegan a través del panel
            let desplaza = |v: i32, signo: i32| v - if p[1] & signo != 0 { 256 } else { 0 };
            return self.palito(desplaza(p[4], 0x10), -desplaza(p[5], 0x20), p[1] & 7, t, sale);
        }
        let w = (p[0] & 0x30) >> 2 | (p[0] & 0x04) >> 1 | (p[3] & 0x04) >> 2;
        if w == 2 && self.sabe.segundo {
            match p[5] >> 4 {
                1 => {
                    let z = (p[3] & 0x30 | p[5] & 0x0F) << 1;
                    let (x, y) = (((p[4] & 0x0F) << 8 | p[1]) << 1, ((p[4] & 0xF0) << 4 | p[2]) << 1);
                    self.segundo = (z > 8 && x > 2).then(|| (self.micras(x, y), t));
                }
                2 => self.contados = (p[1] & 0x0F) as u8,
                _ => {}
            }
            return;
        }
        let (mut x, mut y, z) = ((p[3] & 0x10) << 8 | (p[1] & 0x0F) << 8 | p[4], (p[3] & 0x20) << 7 | (p[1] & 0xF0) << 4 | p[5], p[2]);
        let (mut suyos, mut demas) = (p[0] & 3, 0);
        if self.sabe.demas > 0 && (p[0] ^ p[3]) & 2 != 0 {
            // los botones de más van en los bits bajos de la posición, mitad en la x y mitad en la y
            let n = (self.sabe.demas as i32 + 1) / 2;
            let tapa = (1 << n) - 1;
            let b = x & tapa | (y & tapa) << n;
            (x, y) = (x & !tapa, y & !tapa);
            suyos &= 1;
            demas = b & 1 | (b & 2) << 1 | (b & 4) >> 1; // izquierdo, central y derecho
        }
        if demas != self.demas {
            self.demas = demas;
            self.teclea(t); // la mano está en esos botones, no en el panel
            self.mueve(0, 0, sale);
        }
        let aqui = self.micras(x, y);
        if self.segundo.is_some_and(|(_, c)| t > c + 90) {
            self.segundo = None;
        }
        let n = if z < if self.n > 0 { 20 } else { 28 } || x < 2 {
            0
        } else {
            match w {
                0 if self.sabe.cuenta || self.sabe.segundo => 2,
                1 if self.sabe.cuenta || self.sabe.segundo => self.contados.clamp(3, 5),
                _ => 1 + (!self.sabe.cuenta && self.segundo.is_some()) as u8,
            }
        };
        self.hunde(if self.sabe.clic { (p[0] ^ p[3]) & 1 } else { suyos }, n, aqui, t, sale);
        let dt = (t.saturating_sub(self.ultimo)).clamp(8, 40) as i32;
        self.ultimo = t;
        if n != self.n {
            self.dedos_a(n, t, aqui, sale);
        }
        if n > 0 {
            if n == 1 && w >= 12 && z > 60 && self.fase == Fase::Puntero && t < self.empezo + 300 {
                self.fase = Fase::Palma; // no es un dedo: es la mano apoyada
            }
            self.sigue(aqui, t, dt, sale);
        }
    }
    /// El TrackPoint y sus botones.
    pub fn palito(&mut self, dx: i32, dy: i32, botones: i32, t: u64, sale: &mut impl FnMut(Suceso)) {
        self.punto = botones;
        self.teclea(t); // con la mano en el TrackPoint, el panel se roza sin querer
        self.mueve(dx, dy, sale);
    }
    /// Los botones del panel son botones aparte: dónde esté el dedo da igual.
    pub fn con_botones(&mut self) { self.sabe.clic = false; }
    /// Todos los dedos a la vez, en micras desde la esquina de arriba a la izquierda, y si el panel está hundido.
    pub fn marco(&mut self, dedos: &[(i32, i32)], hundido: bool, t: u64, sale: &mut impl FnMut(Suceso)) { self.marco_de(dedos.len() as u8, dedos, hundido as i32, t, sale) }
    /// Lo mismo cuando hay `cuantos` dedos pero solo se sabe dónde están algunos. `botones`: 1 si se hunde, o los que tenga aparte.
    pub fn marco_de(&mut self, cuantos: u8, dedos: &[(i32, i32)], botones: i32, t: u64, sale: &mut impl FnMut(Suceso)) {
        // el orden en que vienen puede cambiar: cada uno es el que está más cerca de donde estaba
        let mut d = [Punto::default(); 5];
        let n = dedos.len().min(d.len());
        for (d, q) in d.iter_mut().zip(dedos) {
            *d = Punto { x: q.0, y: q.1 };
        }
        let d = &mut d[..n];
        if self.n > 0 {
            for (i, era) in [self.antes, self.antes2].into_iter().enumerate().take(self.n.min(2) as usize) {
                if let Some(k) = (i..n).min_by_key(|k| d[*k].menos(era).largo()) {
                    d.swap(i, k);
                }
            }
        }
        let aqui = d.first().copied().unwrap_or(self.antes);
        self.segundo = d.get(1).map(|q| (*q, t));
        let n = cuantos;
        self.hunde(botones, n, aqui, t, sale);
        let dt = (t.saturating_sub(self.ultimo)).clamp(8, 40) as i32;
        self.ultimo = t;
        if n != self.n {
            self.dedos_a(n, t, aqui, sale);
        }
        if n > 0 {
            self.sigue(aqui, t, dt, sale);
        }
    }
    /// De unidades del panel a micras desde su esquina de arriba a la izquierda (la y hacia abajo, como en la pantalla).
    fn micras(&self, x: i32, y: i32) -> Punto { Punto { x: (x - self.m.x0) * 1000 / self.m.rx, y: (self.m.y1 - y) * 1000 / self.m.ry } }
    fn abajo(&self) -> i32 { (self.m.y1 - self.m.y0) * 1000 / self.m.ry }
    fn derecha(&self) -> i32 { (self.m.x1 - self.m.x0) * 1000 / self.m.rx }

    /// Los botones del panel, o el panel entero cuando se hunde: abajo a la derecha es el botón derecho, y con dos dedos también.
    fn hunde(&mut self, b: i32, n: u8, aqui: Punto, t: u64, sale: &mut impl FnMut(Suceso)) {
        let b = match (self.sabe.clic, b, self.panel) {
            (false, ..) | (true, 0, _) => b,
            // como en macOS: con dos dedos es el botón derecho, y con uno, el izquierdo en cualquier sitio
            (true, _, 0) if self.fino => if n >= 2 { 2 } else { 1 },
            (true, _, 0) => {
                let otro = self.segundo.map(|(q, _)| q);
                let boton = [Some(aqui), otro].into_iter().flatten().filter(|q| q.y > self.abajo() - BOTONES).max_by_key(|q| q.y);
                match boton {
                    Some(q) => if q.x > self.derecha() * 6 / 10 { 2 } else { 1 },
                    None => if n >= 2 { 2 } else { 1 },
                }
            }
            (true, _, ya) => ya,
        };
        if b != self.panel {
            self.panel = b;
            if b != 0 && matches!(self.fase, Fase::Dos | Fase::Desliza) {
                // hundido con dos dedos: a partir de aquí se arrastra
                self.acaba_de_deslizar(sale);
                (self.fase, self.sin_ref) = (Fase::Puntero, true);
            }
            self.hundido_en = t;
            self.no_toque = true;
            self.mueve(0, 0, sale);
        }
    }

    fn acaba_de_deslizar(&mut self, sale: &mut impl FnMut(Suceso)) {
        if self.fase == Fase::Desliza {
            sale(Suceso::Desliza { dx: 0, dy: 0, fin: true });
        }
    }
    /// Cambia el número de dedos que hay puestos.
    fn dedos_a(&mut self, n: u8, t: u64, aqui: Punto, sale: &mut impl FnMut(Suceso)) {
        let antes = core::mem::replace(&mut self.n, n);
        self.cambio = t;
        self.sin_ref = true;
        if antes == 0 {
            (self.empezo, self.max, self.fase) = (t, n, Fase::Nada);
            self.no_toque = self.tecla != 0 && t < self.tecla + TECLEANDO;
            if self.no_toque {
                self.fase = Fase::Espera;
            }
            if self.toque == 1 {
                self.suelta = u64::MAX; // vuelve a tocar enseguida: arrastra, o es una doble pulsación
            }
        }
        self.max = self.max.max(n);
        if n < 2 && matches!(self.fase, Fase::Dos | Fase::Desliza | Fase::Pellizca) {
            self.acaba_de_deslizar(sale);
            self.fase = Fase::Espera;
        }
        if n == 0 {
            if self.toque != 0 && self.suelta == u64::MAX {
                self.toque = 0;
                self.mueve(0, 0, sale);
            }
            if !self.no_toque && t < self.empezo + TOQUE && self.max <= 2 && self.fase != Fase::Palma {
                self.toque = self.max as i32; // un dedo, el izquierdo; dos, el derecho
                self.suelta = t + if self.toque == 1 { ENTRE_TOQUES } else { 30 };
                self.mueve(0, 0, sale);
            }
            (self.fase, self.velocidad, self.contados, self.segundo) = (Fase::Nada, 0, 0, None);
            return;
        }
        match (self.fase, n) {
            (Fase::Palma | Fase::Tres | Fase::Pellizca, _) => {} // hasta levantarlos todos
            (_, 3..) => {
                self.acaba_de_deslizar(sale);
                (self.fase, self.primero, self.no_toque) = (Fase::Tres, true, true);
            }
            (Fase::Nada | Fase::Puntero | Fase::Espera, 2) if self.panel == 0 && self.toque == 0 => self.fase = Fase::Dos,
            (Fase::Nada, _) => {
                let borde = !self.sabe.segundo && !self.sabe.cuenta && aqui.x > self.derecha() - BORDE;
                self.fase = if borde { Fase::Borde } else { Fase::Puntero };
            }
            _ => {}
        }
    }

    /// Los dedos siguen puestos: qué se hace con lo que se han movido.
    fn sigue(&mut self, aqui: Punto, t: u64, dt: i32, sale: &mut impl FnMut(Suceso)) {
        let segundo = self.segundo.map(|(q, _)| q);
        if self.fase == Fase::Espera && self.n == 1 && t > self.cambio + 120 && (self.tecla == 0 || t > self.tecla + TECLEANDO) {
            (self.fase, self.sin_ref) = (Fase::Puntero, true); // se queda un dedo tras deslizar: vuelve a ser el puntero
        }
        if self.sin_ref || segundo.is_some() != self.con2 {
            (self.sin_ref, self.con2) = (false, segundo.is_some());
            self.antes = aqui;
            self.antes2 = segundo.unwrap_or(aqui);
            self.desde = aqui.medio(self.antes2);
            self.distancia = separados(aqui, segundo);
            return;
        }
        let (d1, d2) = (aqui.menos(self.antes), segundo.map_or(Punto::default(), |q| q.menos(self.antes2)));
        if d1.largo() > SALTO || d2.largo() > SALTO {
            self.sin_ref = true;
            return;
        }
        let medio = if segundo.is_some() { d1.medio(d2) } else { d1 };
        let centro = segundo.map_or(aqui, |q| aqui.medio(q));
        let lejos = centro.menos(self.desde);
        if lejos.largo() > TOQUE_MUEVE {
            self.no_toque = true;
        }
        let avanza = |s: &mut Self| {
            s.antes = aqui;
            s.antes2 = segundo.unwrap_or(aqui);
        };
        match self.fase {
            Fase::Puntero => {
                // con el botón hundido y dos dedos, manda el que se mueve
                let d = if d2.largo() > d1.largo() { d2 } else { d1 };
                if d.largo() < QUIETO || (t < self.hundido_en + AL_HUNDIR && self.hundido_en != 0 && d.largo() < 2000) {
                    self.velocidad = self.velocidad * 3 / 4;
                    return; // el temblor del dedo no se pierde: se suma hasta que pasa de ahí
                }
                avanza(self);
                self.velocidad = (self.velocidad + d.largo() / dt) / 2;
                let g = ganancia(self.velocidad);
                let (x, y) = (self.resto.x + d.x * g, self.resto.y + d.y * g);
                const UNO: i32 = 1000 * 256;
                self.resto = Punto { x: x % UNO, y: y % UNO };
                self.mueve(x / UNO, y / UNO, sale);
            }
            Fase::Dos if self.fino && (separados(aqui, segundo) - self.distancia).abs() > PRIMER_ZOOM.max(lejos.largo() * 2) => {
                (self.fase, self.no_toque) = (Fase::Pellizca, true); // se separan o se juntan sin ir a ningún sitio
                self.acerca(separados(aqui, segundo), PRIMER_ZOOM, sale);
            }
            Fase::Dos => {
                avanza(self);
                if lejos.x.abs().max(lejos.y.abs()) > EMPIEZA_A_DESLIZAR && !(self.fino && (separados(aqui, segundo) - self.distancia).abs() > lejos.largo()) {
                    self.fase = Fase::Desliza;
                    self.no_toque = true;
                    self.desliza(lejos, lejos, sale); // también lo que se ha movido hasta decidirlo
                }
            }
            Fase::Desliza => {
                avanza(self);
                self.desliza(medio, lejos, sale);
            }
            Fase::Borde => {
                avanza(self);
                self.desliza(Punto { x: 0, y: medio.y }, Punto { x: 0, y: 1 }, sale);
            }
            Fase::Tres => {
                avanza(self);
                if segundo.is_none() && t < self.cambio + 60 {
                    return; // la posición del segundo dedo puede llegar en el paquete siguiente
                }
                self.acerca(separados(aqui, segundo), if self.primero { PRIMER_ZOOM } else { PASO_ZOOM }, sale);
            }
            Fase::Pellizca => {
                avanza(self);
                self.acerca(separados(aqui, segundo), PASO_ZOOM, sale);
            }
            Fase::Nada | Fase::Espera | Fase::Palma => avanza(self),
        }
    }
    /// Un paso de zoom si los dedos se han separado o juntado bastante desde el anterior.
    fn acerca(&mut self, d: i32, paso: i32, sale: &mut impl FnMut(Suceso)) {
        let pasos = ((d - self.distancia) / paso).signum();
        if pasos != 0 {
            self.distancia += pasos * paso;
            self.primero = false;
            sale(Suceso::Zoom(pasos));
        }
    }
    /// Dos dedos bajan: la página baja, como con la rueda. Si va casi recto, recto.
    fn desliza(&mut self, d: Punto, lejos: Punto, sale: &mut impl FnMut(Suceso)) {
        let (mut dx, mut dy) = (d.x, d.y);
        if lejos.x.abs() < lejos.y.abs() * 2 { dx = 0 } else { dy = 0 }
        if self.gustos.como_movil { (dx, dy) = (-dx, -dy) }
        if dx != 0 || dy != 0 {
            sale(Suceso::Desliza { dx, dy, fin: false });
        }
    }
}

/// Cuánto hay entre los dedos. Si el panel no dice dónde está el segundo, vale subir los tres (acerca) o bajarlos (aleja).
fn separados(a: Punto, b: Option<Punto>) -> i32 { b.map_or(-a.y, |b| a.menos(b).largo()) }

/// Puntos de pantalla por milímetro (en 1/256) según lo deprisa que va el dedo, en milímetros por segundo: despacio se
/// apunta fino y deprisa se cruza la pantalla.
fn ganancia(v: i32) -> i32 {
    const T: [(i32, i32); 5] = [(0, 7 * 256), (25, 9 * 256), (80, 15 * 256), (200, 24 * 256), (450, 32 * 256)];
    let i = T.iter().position(|(a, _)| *a > v).unwrap_or(T.len());
    if i >= T.len() {
        return T[T.len() - 1].1;
    }
    let ((a, g), (b, h)) = (T[i.max(1) - 1], T[i.max(1)]);
    g + (h - g) * (v - a).max(0) / (b - a)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Ps2;
    const X220: Sabe = Sabe { clic: true, segundo: true, cuenta: true, demas: 0 };
    /// Un panel que manda el segundo dedo, pero no cuenta los que hay (el del Edge sí los cuenta: 2 y 3, visto en su diagnóstico).
    const EDGE: Sabe = Sabe { clic: false, segundo: true, cuenta: false, demas: 0 };
    const VIEJO: Sabe = Sabe { clic: false, segundo: false, cuenta: false, demas: 0 };

    /// Un panel de mentira: se le dice dónde están los dedos (en décimas de milímetro desde arriba a la izquierda) y manda
    /// los bytes que mandaría uno de verdad, a 80 paquetes por segundo.
    struct Mano { ps2: Ps2, p: Panel, t: u64, salen: Vec<Suceso>, clic: u8, otro: bool }
    impl Mano {
        fn nueva(sabe: Sabe) -> Mano {
            let mut m = Mano { ps2: Ps2::nuevo(), p: Panel::nuevo(), t: 10_000, salen: vec![], clic: 0, otro: false };
            m.p.prepara(Medidas::NORMAL, sabe);
            m.ps2.gestos = true;
            m
        }
        fn manda(&mut self, b: [u8; 6]) {
            for b in b {
                if let Some(Suceso::Paquete(p)) = self.ps2.byte(true, b) {
                    let s = &mut self.salen;
                    self.p.paquete(p, self.t, &mut |x| s.push(x));
                }
            }
        }
        fn unidades(q: (i32, i32)) -> (i32, i32) { (1472 + q.0 * 6, 4448 - q.1 * 75 / 10) }
        fn dedos(&mut self, d: &[(i32, i32)]) {
            let sabe = self.p.sabe();
            // con varios dedos se turnan: uno y otro
            self.otro = d.len() > 1 && !self.otro && sabe.segundo;
            if self.otro {
                let (x, y) = Self::unidades(d[1]);
                let (x, y, z) = (x / 2, y / 2, 30);
                self.manda([0x80 | w_alto(2), x as u8, y as u8, 0xC0 | (z & 0x30) as u8, ((y >> 8 & 15) << 4 | (x >> 8 & 15)) as u8, 0x10 | (z & 15) as u8]);
            } else {
                let (x, y) = d.first().map_or((0, 0), |q| Self::unidades(*q));
                let z = if d.is_empty() { 0 } else { 60 };
                let w = match d.len() { 2 if sabe.cuenta => 0, 3.. if sabe.cuenta => 1, _ => 5 };
                let (c0, c3) = if sabe.clic { (0, self.clic) } else { (self.clic, 0) };
                self.manda([0x80 | w_alto(w) | c0, ((y >> 8 & 15) << 4 | (x >> 8 & 15)) as u8, z, 0xC0 | c3 | ((y >> 12 & 1) << 5 | (x >> 12 & 1) << 4) as u8 | (w & 1) << 2, x as u8, y as u8]);
            }
            self.pasa(12);
        }
        fn pasa(&mut self, ms: u64) {
            for _ in 0..ms {
                self.t += 1;
                let s = &mut self.salen;
                self.p.pulso(self.t, &mut |x| s.push(x));
            }
        }
        /// Los dedos van de un sitio a otro en `ms` milisegundos.
        fn van(&mut self, de: &[(i32, i32)], a: &[(i32, i32)], ms: i32) {
            let n = ms / 12;
            for i in 0..=n {
                let d: Vec<_> = de.iter().zip(a).map(|(p, q)| (p.0 + (q.0 - p.0) * i / n, p.1 + (q.1 - p.1) * i / n)).collect();
                self.dedos(&d);
            }
        }
        fn levanta(&mut self) -> Vec<Suceso> {
            self.dedos(&[]);
            self.pasa(300);
            core::mem::take(&mut self.salen)
        }
    }
    fn w_alto(w: u8) -> u8 { (w >> 2 & 3) << 4 | (w >> 1 & 1) << 2 }
    fn puntero(s: &[Suceso]) -> (i32, i32) { s.iter().fold((0, 0), |(x, y), s| if let Suceso::Raton { dx, dy, .. } = s { (x + dx, y + dy) } else { (x, y) }) }
    fn pagina(s: &[Suceso]) -> (i32, i32) { s.iter().fold((0, 0), |(x, y), s| if let Suceso::Desliza { dx, dy, .. } = s { (x + dx, y + dy) } else { (x, y) }) }
    fn zoom(s: &[Suceso]) -> i32 { s.iter().map(|s| if let Suceso::Zoom(n) = s { *n } else { 0 }).sum() }
    /// Cómo van cambiando los botones.
    fn botones(s: &[Suceso]) -> Vec<i32> {
        let mut b: Vec<i32> = s.iter().filter_map(|s| if let Suceso::Raton { botones, .. } = s { Some(*botones) } else { None }).collect();
        b.dedup();
        b
    }
    fn solo_puntero(s: &[Suceso]) { assert!(pagina(s) == (0, 0) && zoom(s) == 0, "{s:?}") }

    #[test]
    fn un_dedo() {
        for sabe in [X220, EDGE, VIEJO] {
            let mut m = Mano::nueva(sabe);
            m.van(&[(200, 200)], &[(400, 200)], 400); // 20 mm a la derecha, a 50 mm/s
            let s = m.levanta();
            let (x, y) = puntero(&s);
            assert!((180..300).contains(&x) && y.abs() <= 2, "{x} {y}");
            assert_eq!(botones(&s), [0]);
            solo_puntero(&s);
            m.van(&[(200, 200)], &[(400, 100)], 80); // lo mismo, deprisa: llega más lejos
            let (rx, ry) = puntero(&m.levanta());
            assert!(rx > x * 3 / 2 && ry < -100, "{rx} {ry}");
            m.van(&[(200, 200)], &[(201, 201)], 600); // el temblor del dedo parado
            assert_eq!(puntero(&m.levanta()), (0, 0));
        }
    }
    #[test]
    fn botones_del_trackpoint_en_el_panel() {
        // en los ThinkPad desde 2014: izquierdo y central en la x, derecho en la y, y el bit del botón derecho distinto en los dos bytes
        let mut m = Mano::nueva(Sabe { demas: 3, ..EDGE });
        let suelta = [0x80, 0, 0, 0xC0, 0, 0];
        for (x, y, b) in [(1, 0, 1), (2, 0, 4), (0, 1, 2)] {
            m.manda([0x80, 0, 0, 0xC2, x, y]);
            m.pasa(500);
            m.manda([0x84, 0x08, 0, 0xC4, 5, 0]); // se arrastra con el TrackPoint: su paquete no dice nada de ese botón
            m.manda(suelta);
            m.pasa(500);
            assert_eq!(botones(&core::mem::take(&mut m.salen)), [b, 0]);
        }
        // los del panel siguen siendo los suyos, y sin botones de más ese bit es el derecho de siempre
        m.manda([0x82, 0, 0, 0xC2, 0, 0]);
        m.manda(suelta);
        assert_eq!(botones(&core::mem::take(&mut m.salen)), [2, 0]);
        let mut m = Mano::nueva(EDGE);
        m.manda([0x82, 0, 0, 0xC0, 0, 0]);
        m.manda(suelta);
        assert_eq!(botones(&core::mem::take(&mut m.salen)), [2, 0]);
    }
    #[test]
    fn toques() {
        let mut m = Mano::nueva(EDGE);
        let toca = |m: &mut Mano, d: &[(i32, i32)]| for _ in 0..6 { m.dedos(d) };
        toca(&mut m, &[(300, 200)]);
        assert_eq!(botones(&m.levanta()), [1, 0]);
        toca(&mut m, &[(300, 200), (450, 200)]);
        assert_eq!(botones(&m.levanta()), [2, 0]);
        // doble pulsación
        toca(&mut m, &[(300, 200)]);
        for _ in 0..4 { m.dedos(&[]) }
        toca(&mut m, &[(302, 200)]);
        assert_eq!(botones(&m.levanta()), [1, 0, 1, 0]);
        // toque y arrastre: el botón sigue hasta levantar el dedo
        toca(&mut m, &[(300, 200)]);
        for _ in 0..4 { m.dedos(&[]) }
        m.van(&[(300, 200)], &[(500, 200)], 800);
        let s = m.levanta();
        assert_eq!(botones(&s), [1, 0]);
        assert!(puntero(&s).0 > 150 && matches!(s.last(), Some(Suceso::Raton { dx: 0, botones: 0, .. })));
        // un dedo parado mucho rato no es un toque
        m.van(&[(300, 200)], &[(300, 200)], 500);
        assert_eq!(botones(&m.levanta()), []);
        // ni lo es el roce mientras se escribe
        m.p.teclea(m.t);
        toca(&mut m, &[(300, 200)]);
        assert_eq!(m.levanta(), []);
        // si el panel se calla con el dedo puesto, no queda nada pulsado
        toca(&mut m, &[(300, 200)]);
        m.pasa(2000);
        assert_eq!(m.p.dedos(), 0);
    }
    #[test]
    fn dos_dedos_son_la_rueda() {
        for sabe in [X220, EDGE] {
            let mut m = Mano::nueva(sabe);
            m.dedos(&[(300, 100)]); // nunca llegan los dos a la vez
            m.van(&[(300, 100), (450, 110)], &[(300, 300), (450, 310)], 500);
            m.dedos(&[(300, 300)]); // ni se van a la vez
            m.dedos(&[(300, 300)]);
            let s = m.levanta();
            let (x, y) = pagina(&s);
            assert!(x == 0 && (17_000..=20_500).contains(&y), "{x} {y}"); // 20 mm hacia abajo
            assert_eq!((puntero(&s), botones(&s), zoom(&s)), ((0, 0), vec![], 0));
            assert_eq!(s.iter().filter(|s| matches!(s, Suceso::Desliza { fin: true, .. })).count(), 1);
            m.van(&[(300, 300), (450, 300)], &[(300, 100), (450, 100)], 200);
            assert!(pagina(&m.levanta()).1 < -15_000);
            m.van(&[(200, 200), (350, 200)], &[(400, 210), (550, 210)], 300); // de lado
            let (x, y) = pagina(&m.levanta());
            assert!(x > 15_000 && y == 0, "{x} {y}");
            m.p.gustos.como_movil = true;
            m.van(&[(300, 100), (450, 100)], &[(300, 300), (450, 300)], 500);
            assert!(pagina(&m.levanta()).1 < -15_000);
        }
    }
    #[test]
    fn tras_deslizar_el_dedo_que_queda_mueve_el_puntero() {
        let mut m = Mano::nueva(X220);
        m.van(&[(300, 100), (450, 100)], &[(300, 300), (450, 300)], 400);
        m.salen.clear();
        m.van(&[(300, 300)], &[(300, 300)], 200);
        m.van(&[(300, 300)], &[(500, 300)], 400);
        let s = m.levanta();
        assert!(puntero(&s).0 > 150 && pagina(&s) == (0, 0), "{s:?}");
    }
    #[test]
    fn tres_dedos_son_el_zoom() {
        let (junto, abierto) = ([(300, 200), (360, 200), (330, 160)], [(150, 280), (510, 280), (330, 40)]);
        let mut m = Mano::nueva(X220);
        m.dedos(&junto[..1]);
        m.dedos(&junto[..2]);
        m.van(&junto, &abierto, 500);
        m.dedos(&abierto[..2]);
        m.dedos(&abierto[..1]);
        let s = m.levanta();
        assert!((5..=7).contains(&zoom(&s)), "{}", zoom(&s));
        assert_eq!((puntero(&s), pagina(&s), botones(&s)), ((0, 0), (0, 0), vec![]));
        m.van(&abierto, &junto, 500);
        let s = m.levanta();
        assert!((-7..=-5).contains(&zoom(&s)) && pagina(&s) == (0, 0));
        // tres dedos quietos, o los tres moviéndose a la vez, no cambian nada
        m.van(&junto, &junto, 500);
        m.van(&junto, &[(300, 300), (360, 300), (330, 260)], 300);
        assert_eq!(m.levanta(), []);
        // un panel que los cuenta pero no dice dónde está el segundo: subir los tres acerca
        let mut m = Mano::nueva(Sabe { clic: false, segundo: false, cuenta: true, demas: 0 });
        m.van(&[(300, 350), (400, 350), (500, 350)], &[(300, 100), (400, 100), (500, 100)], 400);
        assert!((4..=5).contains(&zoom(&m.levanta())));
        m.van(&[(300, 100), (400, 100), (500, 100)], &[(300, 350), (400, 350), (500, 350)], 400);
        assert!(zoom(&m.levanta()) <= -4);
    }
    #[test]
    fn el_panel_que_se_hunde() {
        let mut m = Mano::nueva(X220);
        let mut hunde = |d: &[(i32, i32)]| {
            for clic in [0, 1, 1, 1, 0] {
                m.clic = clic;
                m.dedos(d);
                m.dedos(d);
            }
            m.levanta()
        };
        assert_eq!(botones(&hunde(&[(300, 200)])), [1, 0]);
        assert_eq!(botones(&hunde(&[(100, 380)])), [1, 0]);
        assert_eq!(botones(&hunde(&[(600, 380)])), [2, 0]); // abajo a la derecha
        assert_eq!(botones(&hunde(&[(300, 200), (450, 200)])), [2, 0]);
        assert_eq!(botones(&hunde(&[(300, 100), (200, 380)])), [1, 0]); // el pulgar pulsa abajo
        // arrastrar con el pulgar hundido y otro dedo moviéndose
        m.clic = 1;
        m.van(&[(200, 380)], &[(200, 380)], 150);
        m.van(&[(200, 380), (300, 100)], &[(200, 380), (500, 100)], 400);
        m.clic = 0;
        m.dedos(&[(200, 380)]);
        let s = m.levanta();
        assert!(puntero(&s).0 > 150 && pagina(&s) == (0, 0));
        assert_eq!(botones(&s), [1, 0]);
    }
    #[test]
    fn botones_y_trackpoint() {
        let mut m = Mano::nueva(EDGE);
        m.clic = 2;
        m.dedos(&[]);
        m.clic = 0;
        m.dedos(&[]);
        assert_eq!(botones(&m.levanta()), [2, 0]);
        m.manda([0x84, 0x29, 0, 0xC4, 3, 0xFE]);
        m.manda([0x84, 0x08, 0, 0xC4, 0, 0]);
        assert_eq!(m.levanta(), [Suceso::Raton { dx: 3, dy: 2, botones: 1, rueda: 0 }, Suceso::Raton { dx: 0, dy: 0, botones: 0, rueda: 0 }]);
    }
    #[test]
    fn sin_varios_dedos_desplaza_el_borde() {
        let mut m = Mano::nueva(VIEJO);
        m.van(&[(650, 100)], &[(650, 300)], 400);
        let s = m.levanta();
        assert!(pagina(&s).1 > 15_000 && puntero(&s) == (0, 0));
        let mut m = Mano::nueva(X220);
        m.van(&[(650, 100)], &[(650, 300)], 400);
        solo_puntero(&m.levanta());
    }
    /// Un panel de Apple: todos los dedos en cada paquete, 125 por segundo, y a veces en otro orden.
    struct Fina { p: Panel, t: u64, salen: Vec<Suceso>, hundido: bool }
    impl Fina {
        fn nueva() -> Fina {
            let mut p = Panel::nuevo();
            p.prepara_fino(105_000, 75_000);
            Fina { p, t: 10_000, salen: vec![], hundido: false }
        }
        fn dedos(&mut self, d: &[(i32, i32)]) {
            let mut d: Vec<_> = d.iter().map(|q| (q.0 * 100, q.1 * 100)).collect();
            if self.t % 3 == 0 { d.reverse() }
            let s = &mut self.salen;
            self.p.marco(&d, self.hundido, self.t, &mut |x| s.push(x));
            self.t += 8;
            self.p.pulso(self.t, &mut |x| s.push(x));
        }
        fn van(&mut self, a: &[(i32, i32)], b: &[(i32, i32)], ms: i32) {
            let n = ms / 8;
            for k in 0..=n {
                let d: Vec<_> = a.iter().zip(b).map(|(a, b)| (a.0 + (b.0 - a.0) * k / n, a.1 + (b.1 - a.1) * k / n)).collect();
                self.dedos(&d);
            }
        }
        fn levanta(&mut self) -> Vec<Suceso> {
            self.dedos(&[]);
            for _ in 0..80 {
                self.t += 8;
                let s = &mut self.salen;
                self.p.pulso(self.t, &mut |x| s.push(x));
            }
            core::mem::take(&mut self.salen)
        }
    }
    #[test]
    fn panel_de_apple() {
        let mut m = Fina::nueva();
        m.van(&[(300, 300)], &[(500, 300)], 400);
        let s = m.levanta();
        assert!((180..300).contains(&puntero(&s).0) && botones(&s) == [0], "{s:?}");
        solo_puntero(&s);
        for _ in 0..8 { m.dedos(&[(300, 300)]) }
        assert_eq!(botones(&m.levanta()), [1, 0], "un toque");
        for _ in 0..8 { m.dedos(&[(300, 300), (500, 310)]) }
        assert_eq!(botones(&m.levanta()), [2, 0], "un toque con dos dedos");
        // la página, con los dos dedos cambiando de orden
        m.dedos(&[(300, 200)]);
        m.van(&[(300, 200), (500, 210)], &[(300, 400), (500, 410)], 400);
        m.dedos(&[(300, 400)]);
        let s = m.levanta();
        assert!(pagina(&s).0 == 0 && (17_000..=20_500).contains(&pagina(&s).1), "{:?}", pagina(&s));
        assert_eq!((puntero(&s), botones(&s), zoom(&s)), ((0, 0), vec![], 0));
        // el pellizco con dos dedos, y al revés
        let (junto, abierto) = ([(480, 350), (580, 350)], [(300, 250), (760, 450)]);
        m.van(&junto, &abierto, 500);
        let s = m.levanta();
        assert!((5..=8).contains(&zoom(&s)) && pagina(&s) == (0, 0) && puntero(&s) == (0, 0), "{} {:?}", zoom(&s), pagina(&s));
        m.van(&abierto, &junto, 500);
        let s = m.levanta();
        assert!((-8..=-5).contains(&zoom(&s)) && pagina(&s) == (0, 0));
        // tres dedos
        m.van(&[(400, 400), (500, 400), (450, 300)], &[(200, 500), (800, 500), (450, 100)], 500);
        assert!(zoom(&m.levanta()) >= 5);
    }
    #[test]
    fn hundir_el_panel_de_apple() {
        let mut m = Fina::nueva();
        let mut hunde = |d: &[(i32, i32)]| {
            for h in [false, true, true, true, false] {
                m.hundido = h;
                m.dedos(d);
                m.dedos(d);
            }
            m.levanta()
        };
        assert_eq!(botones(&hunde(&[(300, 200)])), [1, 0]);
        assert_eq!(botones(&hunde(&[(950, 720)])), [1, 0], "abajo a la derecha es el izquierdo, como en macOS");
        assert_eq!(botones(&hunde(&[(300, 400), (500, 400)])), [2, 0]);
        // arrastrar: un dedo hunde y otro mueve
        m.hundido = true;
        m.van(&[(300, 500)], &[(300, 500)], 150);
        m.van(&[(300, 500), (500, 300)], &[(300, 500), (700, 300)], 400);
        m.hundido = false;
        m.dedos(&[(300, 500)]);
        let s = m.levanta();
        assert!(puntero(&s).0 > 150 && pagina(&s) == (0, 0) && zoom(&s) == 0, "{s:?}");
        assert_eq!(botones(&s), [1, 0]);
    }
    #[test]
    fn medidas() {
        assert_eq!(Medidas::de(None, None, None), Medidas::NORMAL);
        // 5768 y 5062 (lo que dicen algunos ThinkPad), y mínimos de 1232 y 1074
        let m = Medidas::de(Some([42, 0x80, 75]), Some([0xB4, 0x34, 0x9E]), Some([0x26, 0x98, 0x21]));
        assert_eq!((m.rx, m.ry, m.x1, m.y1, m.x0, m.y0), (42, 75, 5768, 5062, 1232, 1074));
        // respuestas que no pueden ser
        assert_eq!(Medidas::de(Some([0, 0x80, 0]), Some([0; 3]), Some([0xFF; 3])), Medidas::NORMAL);
    }
    /// Bytes al azar: ni se cuelga ni se sale de los números, y al final no queda ningún botón pulsado.
    #[test]
    fn basura() {
        let mut a = 12345u64;
        for sabe in [X220, EDGE, VIEJO] {
            let mut m = Mano::nueva(sabe);
            for _ in 0..300_000 {
                a = a.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let r = (a >> 40) as u32;
                let b = r.to_le_bytes();
                let c = (r ^ (a >> 20) as u32).to_le_bytes();
                m.manda([0x80 | b[0] & 0x37, b[1], b[2], 0xC0 | c[0] & 0x37, c[1], c[2]]);
                m.pasa(b[2] as u64 % 20);
            }
            m.clic = 0;
            m.manda([0x84, 0x08, 0, 0xC4, 0, 0]);
            m.dedos(&[]);
            m.salen.clear();
            m.dedos(&[]);
            m.pasa(1000);
            m.manda([0x84, 0x08, 0, 0xC4, 1, 0]);
            assert!(matches!(m.salen.last(), Some(Suceso::Raton { dx: 1, botones: 0, .. })), "{:?}", m.salen);
        }
    }
}
