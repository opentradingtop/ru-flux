//! Los paneles táctiles de ALPS de la versión 7 (ThinkPad E560 y otros desde 2014): qué dice cada paquete de 6 bytes. Lo que se hace con los dedos
//! lo decide `panel`. El formato es el que describen la documentación de Linux (`input/devices/alps.rst`) y el controlador de NetBSD (`alps.c`, BSD).
use crate::Suceso;
use crate::panel::{Medidas, Panel, Sabe};

/// Registros del panel que hacen falta.
pub const PASO: u16 = 0xC397;
pub const HILOS: u16 = 0xC398;
pub const MIRA: u16 = 0xC2D9;
pub const RITMO: u16 = 0xC2C9;
/// Aquí, el bit 1 pone el modo absoluto.
pub const MODO: u16 = 0xC2C4;
pub const ABSOLUTO: u8 = 2;

/// Es uno de estos, por lo que contesta a las preguntas E7 y EC. Los de la versión 8 (`73 03 14` y `73 03 28`) hablan de otra manera.
pub fn es_v7(e7: [u8; 3], ec: [u8; 3]) -> bool { e7[0] == 0x73 && !matches!(e7, [0x73, 3, 0x14 | 0x28]) && ec[0] == 0x88 && ec[1] & 0xF0 == 0xB0 }
/// Cómo se dice un número de cuatro bits en el modo de órdenes: la orden y, si lo lleva, su dato.
pub fn cuarteto(n: u8) -> (u8, Option<u8>) {
    match n & 15 {
        0 => (0xF0, None),
        1 => (0xF6, None),
        2 => (0xE7, None),
        n @ 3..=9 => (0xF3, Some([0x0A, 0x14, 0x28, 0x3C, 0x50, 0x64, 0xC8][n as usize - 3])),
        10 => (0xF2, None), // esta contesta además con quién es
        n @ 11..=14 => (0xE8, Some(n - 11)),
        _ => (0xE6, None),
    }
}
/// El ancho y el alto en micras, por los hilos que lleva y lo separados que están. Cada registro lleva dos números de cuatro bits con signo: el bajo es
/// el del ancho y el alto el del alto. (NetBSD los lee al revés y sin signo, en un trozo que no usa: el panel del E560 saldría más alto que ancho.)
pub fn medidas(paso: u8, hilos: u8) -> (i32, i32) {
    let (bajo, alto) = (|v: u8| ((v << 4) as i8 >> 4) as i32, |v: u8| (v as i8 >> 4) as i32);
    let (x, y) = ((50 + 2 * bajo(paso)) * (16 + bajo(hilos)) * 100, (36 + 2 * alto(paso)) * (12 + alto(hilos)) * 100);
    // si sale algo que no es un panel, lo normal
    if (60_000..=160_000).contains(&x) && (30_000..=110_000).contains(&y) && x > y { (x, y) } else { (100_000, 55_000) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trama {
    /// El TrackPoint (la y, hacia arriba) y sus botones.
    Palito { dx: i32, dy: i32, botones: i32 },
    /// Cuántos dedos hay, dónde están los dos que dice (la y hacia abajo) y los botones (1 izquierdo o el panel hundido, 2 derecho, 4 central).
    Dedos { n: u8, a: Option<(i32, i32)>, b: Option<(i32, i32)>, botones: i32 },
    /// Cambia el orden de los dedos: no dice bien cuántos hay, y lo que importa viene en el siguiente.
    Cambio,
    Rara,
}
/// El byte `n` de un paquete puede ser `d`: lleva unos bits fijos, y si no están es que se ha perdido alguno.
pub fn encaja(n: usize, d: u8) -> bool {
    match n { 0 | 3 => d & 0x48 == 0x48, 2 => d & 0x40 != 0, 5 => d & 0x40 == 0, _ => true }
}
pub fn trama(p: [u8; 6]) -> Trama {
    let p = p.map(|x| x as i32);
    if p[0] == 0x48 && p[4] & 0x47 == 6 {
        let corto = |v: i32| v as u8 as i8 as i32;
        let (dx, dy) = (corto(p[2] & 0xBF | (p[3] & 0x10) << 2), corto(p[3] & 7 | p[4] & 0xB8 | (p[3] & 0x20) << 1));
        return Trama::Palito { dx, dy, botones: p[1] & 7 };
    }
    let dos = p[4] & 0x40 != 0;
    let varios = !dos && p[4] & 1 != 0;
    if !dos && !varios {
        return if p[0] & 0x10 != 0 && p[4] & 3 == 0 {
            Trama::Cambio
        } else if p[1] == 0 && p[4] == 0 {
            Trama::Dedos { n: 0, a: None, b: None, botones: p[0] >> 7 | (p[0] & 0x20) >> 4 } // nada puesto
        } else {
            Trama::Rara
        };
    }
    // el dedo que no está viene con la x a cero y la y toda a unos (los bits que trae: `hay`)
    let punto = |x: i32, y: i32, hay: i32| (x != 0 || (y != 0 && y != hay)).then_some((x, 0x7FF - y));
    let a = punto((p[2] & 0x80) << 4 | (p[2] & 0x3F) << 5 | (p[3] & 0x30) >> 1 | p[3] & 7, p[1] << 3 | p[0] & 7, 0x7FF);
    // el segundo viene con menos detalle: a lo que falta se le pone la mitad
    let (x, y) = ((p[3] & 0x80) << 4 | (p[4] & 0x80) << 3, (p[5] & 0x80) << 3);
    let b = if varios { punto(x | (p[4] & 0x3C) << 4, y | (p[5] & 0x3C) << 4 | (p[4] & 2) << 4, 0x7E0).map(|q| (q.0 + 32, q.1 - 16)) } else { punto(x | (p[4] & 0x3F) << 4, y | (p[5] & 0x3F) << 4, 0x7F0).map(|q| (q.0 + 8, q.1 - 8)) };
    let n = if varios { 3 + (p[5] & 3) as u8 } else { a.is_some() as u8 + b.is_some() as u8 };
    Trama::Dedos { n, a, b, botones: p[0] >> 7 | (p[0] & 0x20) >> 4 | (p[0] & 0x10) >> 2 }
}

/// Uno de estos paneles: lo que mide, y si tiene botones suyos o es todo él un botón.
pub struct Alps { ancho: i32, alto: i32, con_botones: bool, hundido: bool }
impl Alps {
    pub const fn nuevo() -> Alps { Alps { ancho: 100_000, alto: 55_000, con_botones: false, hundido: false } }
    /// Con lo que dicen sus registros, deja el panel a punto.
    pub fn prepara(&mut self, paso: u8, hilos: u8, panel: &mut Panel) -> (i32, i32) {
        *self = Alps { con_botones: self.con_botones, ..Alps::nuevo() };
        (self.ancho, self.alto) = medidas(paso, hilos);
        panel.prepara(Medidas { x0: 0, x1: self.ancho, y0: 0, y1: self.alto, rx: 1000, ry: 1000 }, Sabe { clic: !self.con_botones, segundo: true, cuenta: true, demas: 0 });
        (self.ancho, self.alto)
    }
    /// Un paquete. Devuelve de qué clase es, para apuntar en el registro el primero de cada una.
    pub fn paquete(&mut self, p: [u8; 6], panel: &mut Panel, t: u64, sale: &mut impl FnMut(Suceso)) -> u8 {
        let (n, a, b, mut botones) = match trama(p) {
            Trama::Palito { dx, dy, botones } => {
                panel.palito(dx, -dy, botones, t, sale);
                return 0;
            }
            Trama::Cambio => return 1,
            Trama::Rara => return 2,
            Trama::Dedos { n, a, b, botones } => (n, a, b, botones),
        };
        if !self.con_botones {
            if botones & 6 != 0 && n < 2 {
                self.con_botones = true; // hay botones de verdad debajo del panel
                panel.con_botones();
            } else if n > 2 {
                botones = self.hundido as i32; // con más dedos esos bits dicen otra cosa: dónde están los que sobran
            } else {
                botones &= 1;
                self.hundido = botones != 0;
            }
        }
        let micras = |q: (i32, i32)| ((q.0 as i64 * self.ancho as i64 / 4095) as i32, (q.1 as i64 * self.alto as i64 / 2047) as i32);
        match (a, b) {
            (Some(a), Some(b)) => panel.marco_de(n, &[micras(a), micras(b)], botones, t, sale),
            (Some(q), None) | (None, Some(q)) => panel.marco_de(n, &[micras(q)], botones, t, sale),
            (None, None) => panel.marco_de(0, &[], botones, t, sale),
        }
        3 + n.min(4)
    }
}

/// Hace paquetes como los del panel, para las pruebas.
#[cfg(test)]
pub fn paquete_de(d: &[(i32, i32)], botones: i32) -> [u8; 6] {
    let (x1, y1) = d.first().map_or((0, 0x7FF), |q| (q.0, 0x7FF - q.1));
    let (x2, y2) = d.get(1).map_or((0, 0x7FF), |q| (q.0, 0x7FF - q.1));
    let varios = d.len() > 2;
    let b = |v: i32| v as u8;
    [
        0x48 | b(botones & 1) << 7 | b(botones & 2) << 4 | b(botones & 4) << 2 | b(y1 & 7),
        b(y1 >> 3),
        0x40 | b(x1 >> 4 & 0x80) | b(x1 >> 5 & 0x3F),
        0x48 | b(x2 >> 4 & 0x80) | b(x1 << 1 & 0x30) | b(x1 & 7),
        b(x2 >> 3 & 0x80) | if varios { b(x2 >> 4 & 0x3C) | b(y2 >> 4 & 2) | 1 } else { 0x40 | b(x2 >> 4 & 0x3F) },
        b(y2 >> 3 & 0x80) | if varios { b(y2 >> 4 & 0x3C) | (d.len() - 3) as u8 } else { b(y2 >> 4 & 0x3F) },
    ]
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Ps2;
    /// Una mano sobre el panel: dice dónde van los dedos, en milímetros, y recoge lo que entiende el sistema.
    struct Mano { ps2: Ps2, a: Alps, p: Panel, t: u64, salen: Vec<Suceso>, botones: i32 }
    impl Mano {
        fn nueva() -> Mano {
            let mut m = Mano { ps2: Ps2::nuevo(), a: Alps::nuevo(), p: Panel::nuevo(), t: 10_000, salen: vec![], botones: 0 };
            (m.ps2.gestos, m.ps2.alps) = (true, true);
            assert_eq!(m.a.prepara(0x4F, 0x04, &mut m.p), (96_000, 52_800)); // los del E560 de verdad
            m
        }
        fn manda(&mut self, b: [u8; 6]) {
            for b in b {
                if let Some(Suceso::Paquete(p)) = self.ps2.byte(true, b) {
                    let s = &mut self.salen;
                    self.a.paquete(p, &mut self.p, self.t, &mut |x| s.push(x));
                }
            }
            for _ in 0..10 { self.t += 1; let s = &mut self.salen; self.p.pulso(self.t, &mut |x| s.push(x)); }
        }
        fn dedos(&mut self, d: &[(i32, i32)]) {
            let d: Vec<_> = d.iter().map(|q| (q.0 * 4095 / 96, q.1 * 2047 / 53)).collect();
            self.manda(paquete_de(&d, self.botones));
        }
        fn van(&mut self, a: &[(i32, i32)], b: &[(i32, i32)], ms: i32) {
            let n = ms / 10;
            for k in 0..=n {
                let d: Vec<_> = a.iter().zip(b).map(|(a, b)| ((a.0 * 42 + (b.0 - a.0) * 42 * k / n), (a.1 * 38 + (b.1 - a.1) * 38 * k / n))).collect();
                self.manda(paquete_de(&d, self.botones));
            }
        }
        fn levanta(&mut self) -> Vec<Suceso> {
            self.manda([0x48, 0, 0x40, 0x48, 0, 0]);
            for _ in 0..300 { self.t += 1; let s = &mut self.salen; self.p.pulso(self.t, &mut |x| s.push(x)); }
            core::mem::take(&mut self.salen)
        }
    }
    fn suma(s: &[Suceso]) -> (i32, i32, i32, i32, i32) {
        s.iter().fold((0, 0, 0, 0, 0), |a, s| match s {
            Suceso::Raton { dx, dy, .. } => (a.0 + dx, a.1 + dy, a.2, a.3, a.4),
            Suceso::Desliza { dx, dy, .. } => (a.0, a.1, a.2 + dx, a.3 + dy, a.4),
            Suceso::Zoom(z) => (a.0, a.1, a.2, a.3, a.4 + z),
            _ => a,
        })
    }
    fn botones(s: &[Suceso]) -> Vec<i32> {
        let mut b: Vec<i32> = s.iter().filter_map(|s| if let Suceso::Raton { botones, .. } = s { Some(*botones) } else { None }).collect();
        b.dedup();
        b
    }
    #[test]
    fn quien_es() {
        assert!(es_v7([0x73, 3, 0x0A], [0x88, 0xB0, 0x13])); // el E560 de verdad
        assert!(!es_v7([0x73, 3, 0x28], [0x88, 0xB0, 0x22]) && !es_v7([0x73, 2, 0x64], [0x88, 7, 0x9D]) && !es_v7([0x10, 0, 0x64], [0x10, 0, 0x64]));
        let t: Vec<_> = (0..16).map(cuarteto).collect();
        assert!((0..16).all(|i| (0..i).all(|j| t[i] != t[j])) && t[10] == (0xF2, None) && t[8] == (0xF3, Some(0x64)) && t[14] == (0xE8, Some(3)));
    }
    #[test]
    fn los_dedos_donde_estan() {
        assert_eq!(trama(paquete_de(&[(0xABC, 0x123)], 0)), Trama::Dedos { n: 1, a: Some((0xABC, 0x123)), b: None, botones: 0 });
        for d in [[(0xABC, 0x123), (0x5A5, 0x6B3)], [(1, 0x7FE), (0xFFF, 5)]] {
            let Trama::Dedos { n: 2, a, b: Some(b), botones: 1 } = trama(paquete_de(&d, 1)) else { panic!() };
            assert!(a == Some(d[0]) && (b.0 - d[1].0).abs() <= 8 && (b.1 - d[1].1).abs() <= 8, "{b:?}");
            let Trama::Dedos { n: 4, a, b: Some(b), .. } = trama(paquete_de(&[d[0], d[1], d[1], d[1]], 0)) else { panic!() };
            assert!(a == Some(d[0]) && (b.0 - d[1].0).abs() <= 32 && (b.1 - d[1].1).abs() <= 16, "{b:?}");
        }
    }
    /// Lo que mandó el panel del E560 el 1/1/2027.
    #[test]
    fn paquetes_de_verdad() {
        assert_eq!(trama([0x4B, 0x7B, 0x72, 0x5C, 0x40, 0xBF]), Trama::Dedos { n: 1, a: Some((1612, 1060)), b: None, botones: 0 });
        assert_eq!(trama([0x5B, 0x76, 0x71, 0x7C, 0x00, 0xBF]), Trama::Cambio);
        assert_eq!(trama([0x48, 0, 0x40, 0x48, 0, 0]), Trama::Dedos { n: 0, a: None, b: None, botones: 0 });
        assert_eq!(trama([0x48, 8, 0x40, 0x4B, 6, 0]), Trama::Palito { dx: 0, dy: 3, botones: 0 });
        assert_eq!(trama([0x48, 0x40, 0x40, 0x48, 0, 0]), Trama::Rara);
        assert_eq!(trama(paquete_de(&[], 0)), Trama::Dedos { n: 0, a: None, b: None, botones: 0 });
        // y uno solo de los dos sitios ocupado, sea cual sea
        assert!(matches!(trama(paquete_de(&[(0, 0), (900, 900)], 0)), Trama::Dedos { n: 1, a: None, b: Some(_), .. }));
        assert_eq!(medidas(0x88, 0x88), (100_000, 55_000));
    }
    #[test]
    fn gestos() {
        let mut m = Mano::nueva();
        m.van(&[(20, 30)], &[(50, 30)], 400);
        let s = m.levanta();
        let (x, y, px, py, z) = suma(&s);
        assert!(x > 200 && y.abs() < 5 && (px, py, z) == (0, 0, 0) && botones(&s) == [0], "{x} {y}");
        m.van(&[(40, 15), (60, 15)], &[(40, 45), (60, 45)], 400); // dos dedos bajan 30 mm
        let s = m.levanta();
        let (x, y, px, py, z) = suma(&s);
        assert!((x, y, px, z) == (0, 0, 0, 0) && (26_000..33_000).contains(&py), "{py}");
        assert!(matches!(s.last(), Some(Suceso::Desliza { fin: true, .. })));
        m.van(&[(50, 30), (60, 30), (55, 20)], &[(25, 30), (85, 30), (55, 10)], 500); // tres se separan
        let (x, y, px, py, z) = suma(&m.levanta());
        assert!((x, y, px, py) == (0, 0, 0, 0) && z >= 5, "{z}");
        m.van(&[(25, 30), (85, 30), (55, 10)], &[(50, 30), (60, 30), (55, 20)], 500);
        assert!(suma(&m.levanta()).4 <= -5);
        for _ in 0..5 { m.dedos(&[(40, 30)]) }
        assert_eq!(botones(&m.levanta()), [1, 0]);
        for _ in 0..5 { m.dedos(&[(40, 30), (60, 30)]) }
        assert_eq!(botones(&m.levanta()), [2, 0]);
    }
    #[test]
    fn hundirlo_y_botones() {
        let mut m = Mano::nueva();
        for (x, y, b) in [(20, 50, 1), (85, 50, 2), (60, 20, 1)] {
            for _ in 0..30 { m.dedos(&[(x, y)]) }
            m.botones = 1;
            for _ in 0..10 { m.dedos(&[(x, y)]) }
            m.botones = 0;
            for _ in 0..3 { m.dedos(&[(x, y)]) }
            assert_eq!(botones(&m.levanta()), [b, 0]);
        }
        // con tres dedos ese bit no es que se hunda
        m.botones = 1;
        for _ in 0..30 { m.dedos(&[(20, 30), (50, 30), (85, 50)]) }
        m.botones = 0;
        assert_eq!(botones(&m.levanta()), []);
        // uno con botones aparte: el derecho, sin dedos, y desde entonces el izquierdo es siempre el izquierdo
        for (b, sale) in [(2, 2), (1, 1)] {
            m.botones = b;
            m.dedos(&[(85, 50)]);
            m.botones = 0;
            m.dedos(&[(85, 50)]);
            m.t += 500;
            assert_eq!(botones(&m.levanta())[0], sale);
        }
    }
    #[test]
    fn trackpoint() {
        let mut m = Mano::nueva();
        // 5 a la derecha y 3 hacia arriba con el botón central; después lo suelta
        m.manda([0x48, 0xCC, 0x45, 0x4B, 0x06, 0]);
        m.manda([0x48, 0xC8, 0x40, 0x48, 0x06, 0]);
        assert_eq!(m.salen, [Suceso::Raton { dx: 5, dy: -3, botones: 4, rueda: 0 }, Suceso::Raton { dx: 0, dy: 0, botones: 0, rueda: 0 }]);
        // -5 y -3: 0xFB y 0xFD
        assert_eq!(trama([0x48, 0xC9, 0xBB | 0x40, 0x48 | 0x30 | 5, 0xB8 | 6, 0]), Trama::Palito { dx: -5, dy: -3, botones: 1 });
    }
    #[test]
    fn perdidos_y_basura() {
        let mut m = Mano::nueva();
        let p = paquete_de(&[(2000, 1000)], 0);
        for d in &p[..4] { assert_eq!(m.ps2.byte(true, *d), None) }
        // se pierde el resto del paquete: en unos pocos vuelve a encajar
        let salen = (0..8).flat_map(|_| p).filter_map(|d| m.ps2.byte(true, d)).collect::<Vec<_>>();
        assert!(salen.len() >= 5 && salen.last() == Some(&Suceso::Paquete(p)), "{salen:?}");
        // vuelto un ratón, se nota
        for _ in 0..60 { for d in [0x08, 1, 0] { assert_eq!(m.ps2.byte(true, d), None) } }
        assert!(m.ps2.perdidos > 90);
        // y cualquier cosa se aguanta
        let mut x = 7u32;
        for _ in 0..200_000 { x = x.wrapping_mul(1664525).wrapping_add(1013904223); let b = x.to_be_bytes(); m.manda([b[0] | 0x48, b[1], b[2] | 0x40, b[3] | 0x48, b[1] ^ b[2], b[0] & 0xBF]); }
        m.levanta();
    }
}
