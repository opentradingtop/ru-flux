//! Un lector de mentira, para las pruebas: las del Mac y las de dentro de una máquina virtual. Contesta a cada orden y a cada tabla como el
//! de verdad y luego deja pasar un dedo inventado, que no es de nadie.
use crate::datos::{PREPARA, TABLAS};
use crate::guion::Cable;
use crate::lineas::{ANCHO, COMPARA, LINEA, OTRA, PUNTOS, TROZO};

/// Cómo pasa el dedo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pasada {
    /// Lo que avanza en cada línea, al principio y al final, en 256 partes de punto.
    pub de: u32,
    pub a: u32,
    pub al_reves: bool,
    /// Lo largo que es el dedo, en puntos.
    pub largo: u32,
}
/// Un lector así puede fallar: no contestar a una tabla, o contestar que no.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Averia { Nada, Callado(u8), DiceNo(u8) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Roto { Cable, NoToca }

#[derive(Clone, Copy, Default)]
struct Cola { v: [(u32, bool); 6], n: usize }
impl Cola {
    fn pon(&mut self, n: u32, bien: bool) { if let Some(s) = self.v.get_mut(self.n) { *s = (n, bien); self.n += 1 } }
    fn saca(&mut self, tope: usize) -> Option<(usize, [u8; 2])> {
        let (n, bien) = *self.v[..self.n].first()?;
        if n as usize > tope { self.v[0].0 -= tope as u32 } else { self.v.copy_within(1.., 0); self.n -= 1 }
        Some(((n as usize).min(tope), if bien { [0; 2] } else { [0x5A, 0xA5] }))
    }
}
pub struct Lector {
    pub averia: Averia,
    pub pasada: Pasada,
    respuestas: Cola, datos: Cola,
    /// La última tabla que ha llegado, y si ya puede leer un dedo.
    ultima: u8, armado: bool,
    /// Por dónde va el dedo, en 256 partes de punto, y cuántas líneas ha mandado.
    y: u32, lineas: u32, ruido: u32,
}
/// Las líneas que manda antes de que se apoye el dedo.
const ANTES: u32 = 20;
impl Lector {
    pub const fn nuevo(pasada: Pasada) -> Lector {
        Lector { averia: Averia::Nada, pasada, respuestas: Cola { v: [(0, false); 6], n: 0 }, datos: Cola { v: [(0, false); 6], n: 0 }, ultima: 255, armado: false, y: 0, lineas: 0, ruido: 0x1234_5678 }
    }
    /// Preparado para leer.
    pub fn armado(&self) -> bool { self.armado }
    fn tabla(&mut self, id: u8) -> Result<(), Roto> {
        let (r, d) = (&mut self.respuestas, &mut self.datos);
        match self.averia {
            Averia::Callado(x) if x == id => return Ok(()),
            Averia::DiceNo(x) if x == id => { r.pon(2, false); return Ok(()) }
            _ => {}
        }
        match id { 0 => r.pon(6, false), 1 => r.pon(7, false), 16 | 34 => { r.pon(2368, false); r.pon(2, true) } _ => r.pon(2, true) }
        match id {
            4 => { d.pon(256, false); d.pon(64, false) }
            6 => { d.pon(17216, false); d.pon(32, false) }
            7 => d.pon(45056, false),
            8 => d.pon(16896, false),
            9 => d.pon(4928, false),
            10 | 11 => d.pon(5632, false),
            12 => { d.pon(3328, false); d.pon(64, false) }
            14 | 16 | 34 => d.pon(4800, false),
            _ => {}
        }
        self.ultima = id;
        if id == PREPARA + 4 { (self.armado, self.y, self.lineas) = (true, 0, 0) }
        Ok(())
    }
    /// Lo que mandaría ahora: líneas enteras, hasta llenar `o`.
    pub fn lineas(&mut self, o: &mut [u8]) -> usize {
        if !self.armado { return 0 }
        let mut n = 0;
        for l in o.chunks_exact_mut(LINEA) {
            self.linea(l);
            n += LINEA;
        }
        n
    }
    fn linea(&mut self, l: &mut [u8]) {
        let (p, todo) = (self.pasada, self.pasada.largo * 256);
        self.lineas += 1;
        let hay = self.lineas > ANTES && self.y < todo;
        let y = if p.al_reves { todo.saturating_sub(self.y) } else { self.y } as i64;
        l.fill(0);
        l[..4].copy_from_slice(&[1, 0xFE, self.lineas as u8, (self.lineas >> 8) as u8]);
        for x in 0..ANCHO { l[PUNTOS + x] = self.punto(x as i64, y, hay) }
        // la otra fila está diez puntos más allá y ve claro lo oscuro
        for x in 0..COMPARA { l[OTRA + x] = 255 - self.punto((TROZO - PUNTOS + x) as i64, y - 10 * 256, hay) }
        if hay { self.y += (p.de as i64 + (p.a as i64 - p.de as i64) * self.y as i64 / todo.max(1) as i64).max(1) as u32 }
    }
    /// Crestas en círculos algo torcidos, cada nueve puntos, con un poco de ruido.
    fn punto(&mut self, x: i64, y: i64, hay: bool) -> u8 {
        self.ruido ^= self.ruido << 13;
        self.ruido ^= self.ruido >> 17;
        self.ruido ^= self.ruido << 5;
        let ruido = (self.ruido % 13) as i64 - 6;
        let v = if hay { onda(x, y) } else { 128 };
        (v + ruido).clamp(0, 255) as u8
    }
}
/// El dibujo del dedo inventado: `x` en puntos, `y` en 256 partes de punto.
pub fn onda(x: i64, y: i64) -> i64 {
    let (dx, dy) = (x * 16 - 90 * 16, y / 16 - 140 * 16);
    let lejos = ((dx * dx + dy * dy * 3 / 4) as u64).isqrt() as i64 + dx / 5 + (dy / 64 * dx) / 128;
    let f = lejos.rem_euclid(144);
    40 + (f - 72).abs() * 170 / 72
}
impl Cable for Lector {
    type Fallo = Roto;
    fn manda(&mut self, d: &[u8]) -> Result<(), Roto> {
        // si queda algo por recoger, es que el guion no está bien
        if (self.respuestas.n != 0 || self.datos.n != 0) && d != [0x04] { return Err(Roto::NoToca) }
        match d {
            [0x01] => self.respuestas.pon(38, false),
            [0x19] => { self.respuestas.pon(64, false); self.respuestas.pon(4, false) }
            [0x1A] => self.respuestas.pon(2, true),
            [0x27] => self.respuestas.pon(2, false),
            [0x04] => {
                self.armado = false;
                (self.respuestas, self.datos) = (Cola::default(), Cola::default());
                self.datos.pon(64, false);
                self.datos.pon(20_000, false);
                self.respuestas.pon(2, true);
            }
            // hay tablas que miden lo mismo: las de cada lectura son las que llegan después de la 18
            _ => {
                let lectura = self.ultima == 18 || (PREPARA..255).contains(&self.ultima);
                let id = TABLAS.iter().find(|(id, n)| *n as usize == d.len() && (*id >= PREPARA) == lectura).ok_or(Roto::NoToca)?.0;
                return self.tabla(id);
            }
        }
        Ok(())
    }
    fn recibe(&mut self, datos: bool, n: usize) -> Result<Option<(usize, [u8; 2])>, Roto> { Ok(if datos { self.datos.saca(n) } else { self.respuestas.saca(n) }) }
}
