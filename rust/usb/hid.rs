//! Teclados, ratones, pantallas táctiles y mandos. Cada aparato describe él mismo cómo son sus informes (el "descriptor de
//! informes"): `Hid::describe` lo lee y `Hid::informe` convierte cada informe en pulsaciones y movimientos.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Suceso {
    Tecla { tecla: u8, baja: bool },
    Raton { dx: i32, dy: i32, botones: i32, rueda: i32 },
    /// Un sitio exacto: `x` de 0 a `mx`, `y` de 0 a `my`.
    Sitio { x: i32, y: i32, mx: i32, my: i32, botones: i32, rueda: i32 },
    Mando { botones: u32, dx: i32, dy: i32 },
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clase { Teclado, Mando, Puntero, Otro }

/// Dónde está un dato dentro del informe, en bits.
#[derive(Clone, Copy, Default)]
struct Campo { bit: u32, n: u32 }
impl Campo {
    const NADA: Campo = Campo { bit: 0, n: 0 };
    fn hay(&self) -> bool { self.n != 0 }
    /// Lo que pasa del final del informe vale cero.
    fn lee(&self, b: &[u8]) -> u32 {
        (0..self.n.min(32)).fold(0, |v, i| {
            let p = self.bit as usize + i as usize;
            v | (b.get(p >> 3).map_or(0, |x| x >> (p & 7) & 1) as u32) << i
        })
    }
    fn con_signo(&self, b: &[u8]) -> i32 { signo(self.lee(b), self.n) }
}
fn signo(v: u32, n: u32) -> i32 { if (1..32).contains(&n) && v >> (n - 1) & 1 != 0 { (v | u32::MAX << n) as i32 } else { v as i32 } }

#[derive(Clone, Copy, Default)]
struct Eje { c: Campo, min: i32, max: i32 }
impl Eje {
    const NADA: Eje = Eje { c: Campo::NADA, min: 0, max: 0 };
    /// -1, 0 o 1: hacia qué lado está la palanca, dejando un hueco en el centro.
    fn lado(&self, b: &[u8]) -> i32 {
        if !self.c.hay() || self.max <= self.min {
            return 0;
        }
        let v = if self.min < 0 { self.c.con_signo(b) } else { self.c.lee(b) as i32 } as i64;
        let cuarto = (self.max as i64 - self.min as i64) / 4;
        if v <= self.min as i64 + cuarto { -1 } else if v >= self.max as i64 - cuarto { 1 } else { 0 }
    }
}
/// Teclas que van de una en una, un bit por tecla.
#[derive(Clone, Copy, Default)]
struct Bits { bit: u32, primera: u8, n: u32 }

const TECLAS: usize = 32;
pub struct Hid {
    basico: bool,
    largo: usize,
    // ratón
    x: Campo, y: Campo, rueda: Campo, boton: u32, botones: u32, exacto: bool, xmax: i32, ymax: i32, raton_id: u8, hay_raton: bool,
    // mando
    mando: bool, mando_id: u8, jx: Eje, jy: Eje, cruceta: Eje, jboton: u32, jbotones: u32, jantes: u32,
    // teclado descrito por él mismo
    teclado: bool, teclado_id: u8, lista: u32, lista_n: u32, sueltas: [Bits; 2],
    bajas: [u8; TECLAS], nbajas: usize,
    /// El último informe del teclado básico.
    antes: [u8; 8],
    // teclas de sonido: un bit para cada una, o una lista de números
    /// Teclado de Apple: dice aparte si Fn está pulsada.
    apple: bool, fn_: Campo, fn_id: u8, fn_baja: bool,
    luces_id: u8,
    sonido_id: u8, sonido_bits: [(u32, u8); 3], nsonido: usize, sonido_lista: Campo, sonido_n: u32, sonido_base: i32, sonido_baja: u8,
}

/// Las de volumen de los teclados multimedia, con el número que tienen en el teclado normal. En los de Apple, también Expulsar, que hace
/// de Impr Pant: ellos no tienen, y casi ninguno lleva ya disco que expulsar.
fn de_sonido(uso: u32, apple: bool) -> Option<u8> {
    match uso { 0xE2 => Some(0x7F), 0xE9 => Some(0x80), 0xEA => Some(0x81), 0xB8 if apple => Some(0x46), _ => None }
}

impl Hid {
    /// `basico`: el teclado de los 8 bytes de siempre, que no necesita descripción.
    pub const fn nuevo(basico: bool) -> Hid {
        Hid {
            basico, largo: if basico { 8 } else { 0 }, x: Campo::NADA, y: Campo::NADA, rueda: Campo::NADA, boton: 0, botones: 0, exacto: false, xmax: 0, ymax: 0, raton_id: 0, hay_raton: false,
            mando: false, mando_id: 0, jx: Eje::NADA, jy: Eje::NADA, cruceta: Eje::NADA, jboton: 0, jbotones: 0, jantes: 0,
            teclado: false, teclado_id: 0, lista: 0, lista_n: 0, sueltas: [Bits { bit: 0, primera: 0, n: 0 }; 2], bajas: [0; TECLAS], nbajas: 0, antes: [0; 8],
            apple: false, fn_: Campo::NADA, fn_id: 0, fn_baja: false, luces_id: 0,
            sonido_id: 0, sonido_bits: [(0, 0); 3], nsonido: 0, sonido_lista: Campo::NADA, sonido_n: 0, sonido_base: 0, sonido_baja: 0,
        }
    }
    /// Un teclado de Apple, que hay que describir: con los 8 bytes de siempre no diría cuándo se pulsa Fn.
    pub fn de_apple() -> Hid { Hid { apple: true, ..Hid::nuevo(false) } }
    pub fn clase(&self) -> Clase {
        if self.basico || self.teclado { Clase::Teclado } else if self.mando { Clase::Mando } else if self.hay_raton { Clase::Puntero } else { Clase::Otro }
    }
    pub fn exacto(&self) -> bool { self.exacto }
    pub fn con_luces(&self) -> bool { self.basico || self.teclado }
    pub fn con_sonido(&self) -> bool { self.nsonido != 0 || self.sonido_lista.hay() }
    /// El número que lleva delante su informe principal, y el del que enciende sus luces (0: no llevan).
    pub fn numero(&self) -> u8 { if self.teclado { self.teclado_id } else if self.mando { self.mando_id } else { self.raton_id } }
    pub fn numero_luces(&self) -> u8 { self.luces_id }
    /// Si un informe dice algo, sin contar su número.
    pub fn dice_algo(&self, r: &[u8]) -> bool { r.iter().skip((self.numero() != 0) as usize).any(|b| *b != 0) }
    /// Cuántos bytes mide su informe más largo, con su número delante si lo lleva (0: no se sabe). Hay que pedirle justo esos: si se
    /// le piden más y el informe llena el último paquete, el controlador no sabe que ha terminado y lo junta con el siguiente.
    pub fn largo(&self) -> usize { self.largo }

    /// Lee cómo son los informes de este aparato.
    pub fn describe(&mut self, r: &[u8]) {
        let (mut pagina, mut tam, mut cuantos, mut id) = (0u32, 0u32, 0u32, 0u8);
        let (mut min, mut max) = (0i32, 0i32);
        let (mut usos, mut nusos, mut umin, mut umax) = ([0u32; 16], 0usize, 0u32, 0u32);
        let mut sitio = [0u32; 256]; // por dónde va cada informe, en bits
        let mut app = 0u32;
        let mut i = 0;
        while let Some(&k) = r.get(i) {
            i += 1;
            if k == 0xFE { // dato largo: nadie los usa, se salta
                i += r.get(i).map_or(usize::MAX / 2, |n| *n as usize + 2);
                continue;
            }
            let n = [0, 1, 2, 4][(k & 3) as usize];
            let v = (0..n).fold(0u32, |v, j| v | (r.get(i + j).copied().unwrap_or(0) as u32) << (8 * j));
            i += n;
            let con_signo = match n { 1 => v as u8 as i8 as i32, 2 => v as u16 as i16 as i32, _ => v as i32 };
            match (k >> 2 & 3, k >> 4) {
                (1, 0) => pagina = v & 0xFFFF,
                (1, 1) => min = con_signo,
                (1, 2) => max = if min >= 0 && matches!(n, 1 | 2) { v as i32 } else { con_signo },
                (1, 7) => tam = v,
                (1, 8) => id = v as u8,
                (1, 9) => cuantos = v,
                (2, 0) => {
                    if nusos < usos.len() {
                        usos[nusos] = if n == 4 && v >> 16 != 0 { v } else { pagina << 16 | v };
                        nusos += 1;
                    }
                }
                (2, 1) => umin = v,
                (2, 2) => umax = v,
                (0, t) => {
                    if t == 10 && v == 1 && app == 0 {
                        app = if nusos > 0 { usos[0] } else { pagina << 16 | umin & 0xFFFF };
                        match app {
                            0x10004 | 0x10005 => self.mando = true,
                            0x10006 => self.teclado = true,
                            _ => {}
                        }
                    }
                    if t == 8 {
                        let aqui = sitio[id as usize];
                        // un informe no pasa de 64 bytes: lo que dice ser más grande es basura
                        let (tam, cuantos) = (tam.min(64), cuantos.min(1024));
                        if v & 1 == 0 {
                            let uso = |c: u32| if umax != 0 && nusos == 0 { pagina << 16 | umin.wrapping_add(c) & 0xFFFF } else if nusos > 0 { usos[(c as usize).min(nusos - 1)] } else { pagina << 16 | umin.wrapping_add(c) & 0xFFFF };
                            self.datos(id, v, pagina, aqui, tam, cuantos, (min, max), &uso);
                        }
                        sitio[id as usize] = aqui.saturating_add(cuantos * tam);
                    }
                    if t == 9 && pagina == 8 && self.luces_id == 0 {
                        self.luces_id = id;
                    }
                    if (8..=11).contains(&t) {
                        (nusos, umin, umax) = (0, 0, 0);
                    }
                }
                _ => {}
            }
        }
        if !self.basico {
            let bits = sitio.iter().copied().max().unwrap_or(0);
            self.largo = if bits == 0 { 0 } else { bits.div_ceil(8) as usize + sitio[1..].iter().any(|b| *b != 0) as usize };
        }
        if self.mando && !self.jx.c.hay() && !self.cruceta.c.hay() && self.jbotones == 0 {
            self.mando = false;
        }
        if self.teclado && self.lista_n == 0 && self.sueltas[0].n == 0 {
            self.teclado = false;
        }
        self.hay_raton = self.x.hay() && !self.mando;
    }

    /// Un grupo de datos de un informe: `cuantos` de `tam` bits desde `aqui`.
    #[allow(clippy::too_many_arguments)]
    fn datos(&mut self, id: u8, v: u32, pagina: u32, aqui: u32, tam: u32, cuantos: u32, (min, max): (i32, i32), uso: &impl Fn(u32) -> u32) {
        let suelto = v & 2 != 0;
        if pagina == 0x0C {
            return self.datos_sonido(id, suelto, aqui, tam, cuantos, min, uso);
        }
        // Fn: según el teclado, Apple la pone en una u otra de sus tres páginas
        if self.apple && matches!(uso(0), 0xFF_0003 | 0xFF00_0003 | 0xFF01_0003) && !self.fn_.hay() {
            (self.fn_, self.fn_id) = (Campo { bit: aqui, n: tam }, id);
            return;
        }
        if pagina == 7 && !suelto && self.lista_n == 0 && tam == 8 {
            (self.lista, self.lista_n, self.teclado_id, self.teclado) = (aqui, cuantos, id, true);
            return;
        }
        for c in 0..cuantos {
            let (u, bit) = (uso(c), aqui.saturating_add(c * tam));
            let campo = Campo { bit, n: tam };
            if u >> 16 == 7 {
                let s = &mut self.sueltas[(self.sueltas[0].n != 0) as usize];
                if suelto && tam == 1 && s.n == 0 {
                    *s = Bits { bit, primera: u as u8, n: cuantos - c };
                    (self.teclado_id, self.teclado) = (id, true);
                }
                break;
            }
            if self.mando {
                match u {
                    0x10030 => (self.jx, self.mando_id) = (Eje { c: campo, min, max }, id),
                    0x10031 => self.jy = Eje { c: campo, min, max },
                    0x10039 if !self.cruceta.c.hay() => (self.cruceta, self.mando_id) = (Eje { c: campo, min, max }, id),
                    _ if u >> 16 == 9 && self.jbotones == 0 => (self.jboton, self.jbotones, self.mando_id) = (bit, (cuantos - c).min(16), id),
                    _ => {}
                }
                continue;
            }
            match u {
                0x10030 if !self.x.hay() => (self.x, self.exacto, self.xmax, self.raton_id) = (campo, v & 4 == 0, max, id),
                0x10031 if !self.y.hay() => (self.y, self.ymax) = (campo, max),
                0x10038 if !self.rueda.hay() => self.rueda = campo,
                _ if u >> 16 == 9 && self.botones == 0 => (self.boton, self.botones) = (bit, cuantos.min(8)),
                _ => {}
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn datos_sonido(&mut self, id: u8, suelto: bool, aqui: u32, tam: u32, cuantos: u32, min: i32, uso: &impl Fn(u32) -> u32) {
        if self.con_sonido() && self.sonido_id != id {
            return;
        }
        if !suelto {
            if !self.sonido_lista.hay() && matches!(tam, 8..=16) {
                // cada casilla trae el número de la tecla, contado desde el primer uso
                (self.sonido_lista, self.sonido_n, self.sonido_id) = (Campo { bit: aqui, n: tam }, cuantos.min(8), id);
                self.sonido_base = (uso(0) & 0xFFFF) as i32 - min;
            }
            return;
        }
        for c in (0..cuantos).filter(|_| tam == 1) {
            if let Some(t) = de_sonido(uso(c) & 0xFFFF, self.apple) && self.nsonido < 3 {
                self.sonido_bits[self.nsonido] = (aqui.saturating_add(c), t);
                (self.nsonido, self.sonido_id) = (self.nsonido + 1, id);
            }
        }
    }

    /// Un informe del aparato.
    pub fn informe(&mut self, r: &[u8], mut f: impl FnMut(Suceso)) {
        if self.basico {
            return self.basico_(r, &mut f);
        }
        if self.con_sonido() && let Some(p) = quita_id(r, self.sonido_id) {
            self.sonido(p, &mut f);
            if self.sonido_id != 0 && !self.trae_mas(self.sonido_id) {
                return;
            }
        }
        if self.fn_.hay() && let Some(p) = quita_id(r, self.fn_id) {
            let fn_ = self.fn_.lee(p) != 0; // antes que las teclas: si vienen juntas, ya cuenta
            if fn_ != core::mem::replace(&mut self.fn_baja, fn_) {
                f(Suceso::Tecla { tecla: crate::apple::FN, baja: fn_ });
            }
        }
        if self.teclado && let Some(p) = quita_id(r, self.teclado_id) {
            return self.teclas(p, &mut f);
        }
        if self.mando {
            if let Some(p) = quita_id(r, self.mando_id) {
                self.palancas(p, &mut f);
            }
            return;
        }
        let Some(p) = quita_id(r, self.raton_id) else { return };
        if !self.hay_raton {
            return;
        }
        let botones = (0..self.botones.min(3)).fold(0, |b, i| b | (Campo { bit: self.boton + i, n: 1 }.lee(p) as i32) << i);
        let rueda = self.rueda.con_signo(p);
        f(if self.exacto {
            let tope = |m: i32| if m != 0 { m } else { 32767 };
            Suceso::Sitio { x: self.x.lee(p) as i32, y: self.y.lee(p) as i32, mx: tope(self.xmax), my: tope(self.ymax), botones, rueda }
        } else {
            Suceso::Raton { dx: self.x.con_signo(p), dy: self.y.con_signo(p), botones, rueda }
        });
    }
    /// Si en el informe de ese número viene algo más que las teclas de volumen. En los teclados de los MacBook, Expulsar va con las demás.
    fn trae_mas(&self, id: u8) -> bool {
        self.teclado && self.teclado_id == id || self.fn_.hay() && self.fn_id == id || self.mando && self.mando_id == id || self.hay_raton && self.raton_id == id
    }
    /// 8 bytes: los modificadores, uno sin usar y seis teclas.
    fn basico_(&mut self, r: &[u8], f: &mut impl FnMut(Suceso)) {
        let mut a = [0u8; 8];
        let n = r.len().min(8);
        a[..n].copy_from_slice(&r[..n]);
        let cambian = a[0] ^ self.antes[0];
        for i in (0..8).filter(|i| cambian >> i & 1 != 0) {
            f(Suceso::Tecla { tecla: 0xE0 + i, baja: a[0] >> i & 1 != 0 });
        }
        if a[2] == 1 {
            self.antes[0] = a[0];
            return; // demasiadas teclas a la vez: no sabe cuáles
        }
        for k in self.antes[2..].iter().filter(|k| **k > 3 && !a[2..].contains(k)) {
            f(Suceso::Tecla { tecla: *k, baja: false });
        }
        for k in a[2..].iter().filter(|k| **k > 3 && !self.antes[2..].contains(k)) {
            f(Suceso::Tecla { tecla: *k, baja: true });
        }
        self.antes = a;
    }
    fn teclas(&mut self, p: &[u8], f: &mut impl FnMut(Suceso)) {
        let (mut hay, mut n) = ([0u8; TECLAS], 0);
        let mut pon = |k: u8| {
            if n < TECLAS {
                hay[n] = k;
                n += 1;
            }
        };
        for i in 0..self.lista_n.min(TECLAS as u32) {
            let k = Campo { bit: self.lista + i * 8, n: 8 }.lee(p) as u8;
            if k > 3 {
                pon(k);
            }
        }
        for s in self.sueltas {
            for i in (0..s.n.min(256)).filter(|i| Campo { bit: s.bit + i, n: 1 }.lee(p) != 0) {
                pon(s.primera.wrapping_add(i as u8));
            }
        }
        for k in self.bajas[..self.nbajas].iter().filter(|k| !hay[..n].contains(k)) {
            f(Suceso::Tecla { tecla: *k, baja: false });
        }
        // en los de Apple, Ctrl y Alt antes que las demás: de ellos depende qué hace la fila de arriba
        for modos in if self.apple { &[true, false][..] } else { &[false] } {
            for k in hay[..n].iter().filter(|k| !self.bajas[..self.nbajas].contains(k) && (!self.apple || (**k >= 0xE0) == *modos)) {
                f(Suceso::Tecla { tecla: *k, baja: true });
            }
        }
        (self.bajas, self.nbajas) = (hay, n);
    }
    fn palancas(&mut self, p: &[u8], f: &mut impl FnMut(Suceso)) {
        let (mut dx, mut dy) = (self.jx.lado(p), self.jy.lado(p));
        if self.cruceta.c.hay() {
            // ocho direcciones, empezando por arriba y en el sentido del reloj
            const X: [i32; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
            const Y: [i32; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];
            let h = (self.cruceta.c.lee(p) as i32).wrapping_sub(self.cruceta.min);
            if let Ok(h @ 0..8) = usize::try_from(h) {
                if dx == 0 { dx = X[h] }
                if dy == 0 { dy = Y[h] }
            }
        }
        let botones = (0..self.jbotones).fold(0, |b, i| b | Campo { bit: self.jboton + i, n: 1 }.lee(p) << i);
        let ahora = botones | ((dx + 1) as u32) << 24 | ((dy + 1) as u32) << 26;
        if ahora != self.jantes {
            self.jantes = ahora;
            f(Suceso::Mando { botones, dx, dy });
        }
    }
    fn sonido(&mut self, p: &[u8], f: &mut impl FnMut(Suceso)) {
        let suelta = self.sonido_bits[..self.nsonido].iter().find(|(b, _)| Campo { bit: *b, n: 1 }.lee(p) != 0).map(|(_, t)| *t);
        let lista = (0..self.sonido_n).find_map(|i| {
            let v = Campo { bit: self.sonido_lista.bit + i * self.sonido_lista.n, n: self.sonido_lista.n }.lee(p) as i32;
            (v != 0).then(|| de_sonido(v.wrapping_add(self.sonido_base) as u32, self.apple)).flatten()
        });
        let t = suelta.or(lista).unwrap_or(0);
        if t != self.sonido_baja {
            if self.sonido_baja != 0 {
                f(Suceso::Tecla { tecla: self.sonido_baja, baja: false });
            }
            if t != 0 {
                f(Suceso::Tecla { tecla: t, baja: true });
            }
            self.sonido_baja = t;
        }
    }
}
/// Los aparatos con varios informes ponen delante el número de cada uno.
fn quita_id(r: &[u8], id: u8) -> Option<&[u8]> {
    if id == 0 { Some(r) } else { r.split_first().and_then(|(a, p)| (*a == id).then_some(p)) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn da(h: &mut Hid, r: &[u8]) -> Vec<Suceso> {
        let mut v = vec![];
        h.informe(r, |s| v.push(s));
        v
    }
    /// La segunda interfaz de un teclado multimedia: informe 1 con las teclas de sonido en una lista, informe 2 con las de apagar.
    #[test]
    fn volumen_en_lista() {
        let mut h = Hid::nuevo(false);
        h.describe(&[0x05, 0x0C, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x01, 0x19, 0x00, 0x2A, 0x3C, 0x02, 0x15, 0x00, 0x26, 0x3C, 0x02, 0x95, 0x01, 0x75, 0x10, 0x81, 0x00, 0xC0,
            0x05, 0x01, 0x09, 0x80, 0xA1, 0x01, 0x85, 0x02, 0x19, 0x81, 0x29, 0x83, 0x25, 0x01, 0x75, 0x01, 0x95, 0x03, 0x81, 0x02, 0x95, 0x05, 0x81, 0x01, 0xC0]);
        assert_eq!(h.clase(), Clase::Otro);
        assert_eq!(da(&mut h, &[1, 0xE9, 0]), [Suceso::Tecla { tecla: 0x80, baja: true }]);
        assert_eq!(da(&mut h, &[1, 0xEA, 0]), [Suceso::Tecla { tecla: 0x80, baja: false }, Suceso::Tecla { tecla: 0x81, baja: true }]);
        assert_eq!(da(&mut h, &[2, 1]), []);
        assert_eq!(da(&mut h, &[1, 0x23, 2]), [Suceso::Tecla { tecla: 0x81, baja: false }], "otra tecla multimedia no es de volumen");
    }
    /// El ratón barato de siempre: botones, x, y, rueda. Cuatro bytes, y ni uno más.
    #[test]
    fn largo_justo() {
        let raton = [0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x09, 0x01, 0xA1, 0x00, 0x05, 0x09, 0x19, 0x01, 0x29, 0x03, 0x15, 0x00, 0x25, 0x01, 0x95, 0x03, 0x75, 0x01, 0x81, 0x02, 0x95, 0x01,
            0x75, 0x05, 0x81, 0x01, 0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x09, 0x38, 0x15, 0x81, 0x25, 0x7F, 0x75, 0x08, 0x95, 0x03, 0x81, 0x06, 0xC0, 0xC0];
        let mut h = Hid::nuevo(false);
        assert_eq!(h.largo(), 0, "sin descripción no se sabe");
        h.describe(&raton);
        assert_eq!((h.clase(), h.largo()), (Clase::Puntero, 4));
        // con número delante (informe 1), uno más
        let mut con_id = raton.to_vec();
        con_id.splice(6..6, [0x85, 1]);
        let mut h = Hid::nuevo(false);
        h.describe(&con_id);
        assert_eq!(h.largo(), 5);
        assert_eq!(da(&mut h, &[1, 1, 0, 0, 0]), [Suceso::Raton { dx: 0, dy: 0, botones: 1, rueda: 0 }]);
        assert_eq!(Hid::nuevo(true).largo(), 8);
    }
    #[test]
    fn volumen_en_bits() {
        let mut h = Hid::nuevo(false);
        h.describe(&[0x05, 0x0C, 0x09, 0x01, 0xA1, 0x01, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x03, 0x09, 0xE9, 0x09, 0xEA, 0x09, 0xE2, 0x81, 0x02, 0x95, 0x05, 0x81, 0x01, 0xC0]);
        assert_eq!(da(&mut h, &[4]), [Suceso::Tecla { tecla: 0x7F, baja: true }]);
        assert_eq!(da(&mut h, &[0]), [Suceso::Tecla { tecla: 0x7F, baja: false }]);
    }
    /// Todo en un solo informe con número: el volumen, y además un ratón o las teclas. Hasta la 0.9.3, lo de volumen tapaba lo demás.
    #[test]
    fn todo_en_un_informe() {
        let volumen = [0x05, 0x0C, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x01, 0x09, 0xE9, 0x81, 0x02, 0x95, 0x07, 0x81, 0x01, 0xC0];
        let teclas = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x85, 0x03, 0x05, 0x07, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x19, 0x00, 0x2A, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x02, 0x81, 0x00];
        let mut h = Hid::nuevo(false);
        h.describe(&[&teclas[..], &volumen].concat());
        assert_eq!((h.clase(), h.con_sonido(), h.largo(), h.numero()), (Clase::Teclado, true, 4, 3));
        assert_eq!(da(&mut h, &[3, 4, 0, 1]), [Suceso::Tecla { tecla: 0x80, baja: true }, Suceso::Tecla { tecla: 4, baja: true }]);
        assert_eq!(da(&mut h, &[3, 0, 0, 0]), [Suceso::Tecla { tecla: 0x80, baja: false }, Suceso::Tecla { tecla: 4, baja: false }]);
        assert_eq!(da(&mut h, &[2, 4, 0, 1]), [], "de otro número");
        let raton = [0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x85, 0x05, 0x09, 0x30, 0x09, 0x31, 0x15, 0x81, 0x25, 0x7F, 0x75, 0x08, 0x95, 0x02, 0x81, 0x06];
        let mut h = Hid::nuevo(false);
        h.describe(&[&raton[..], &volumen].concat());
        assert_eq!((h.clase(), h.con_sonido(), h.numero()), (Clase::Puntero, true, 5));
        assert_eq!(da(&mut h, &[5, 3, 255, 1]), [Suceso::Tecla { tecla: 0x80, baja: true }, Suceso::Raton { dx: 3, dy: -1, botones: 0, rueda: 0 }]);
    }
    /// Con demasiadas teclas a la vez, el teclado solo cuenta los modificadores: soltar Mayús en ese momento tiene que notarse.
    #[test]
    fn demasiadas_teclas() {
        let mut h = Hid::nuevo(true);
        assert_eq!(da(&mut h, &[2, 0, 4, 0, 0, 0, 0, 0]), [Suceso::Tecla { tecla: 0xE1, baja: true }, Suceso::Tecla { tecla: 4, baja: true }]);
        assert_eq!(da(&mut h, &[0, 0, 1, 1, 1, 1, 1, 1]), [Suceso::Tecla { tecla: 0xE1, baja: false }]);
        assert_eq!(da(&mut h, &[0, 0, 4, 0, 0, 0, 0, 0]), []);
        assert_eq!(da(&mut h, &[0; 8]), [Suceso::Tecla { tecla: 4, baja: false }]);
    }
    #[test]
    fn informes_cortos_o_rotos() {
        let mut n = 1u64;
        for _ in 0..20_000 {
            let b: Vec<u8> = (0..40).map(|_| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; n as u8 }).collect();
            let mut h = Hid::nuevo(n & 1 << 20 != 0);
            h.describe(&b);
            for k in 0..9 { da(&mut h, &b[..k]); }
        }
    }
}
