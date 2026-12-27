//! El programa que corre dentro de la tarjeta. Es de Broadcom y no va en Ru Flux: se lee de `ZUNZUN/FIRMWARE`. Lleva las instrucciones
//! y los valores con los que hay que dejar los registros después de echarlo a andar. Se conocen dos juegos de archivos.

/// Un archivo: cómo se llama y su huella SHA-256.
pub type Archivo = (&'static str, [u8; 32]);
/// Los archivos de una versión del programa. Hacen falta todos.
#[derive(Clone, Copy)]
pub struct Juego {
    pub version: &'static str,
    pub archivos: &'static [Archivo],
    /// Va todo seguido en un archivo y otro dice dónde está cada cosa. Si no, va un archivo por cosa, con los números al revés.
    junto: bool,
}
/// El primero es el de la BCM4322: el que usa Linux con ella (los tres archivos que saca `b43-fwcutter`, con los mismos nombres). El
/// segundo es el único que Broadcom deja repartir, el de linux-firmware, pero es para tarjetas más nuevas: en una BCM4322 de verdad se
/// queda colgado nada más empezar. Se prueba solo si no hay otro.
pub const JUEGOS: [Juego; 2] = [
    Juego {
        version: "666.2",
        archivos: &[("ucode16_mimo.fw", HUELLAS[0]), ("n0initvals16.fw", HUELLAS[1]), ("n0bsinitvals16.fw", HUELLAS[2])],
        junto: false,
    },
    Juego { version: "610.812", archivos: &[("bcm43xx_hdr-0.fw", HUELLAS[3]), ("bcm43xx-0.fw", HUELLAS[4])], junto: true },
];
const HUELLAS: [[u8; 32]; 5] = [
    huella("c0f96a6095af1cd260355794ed6bda0a69758a568a8a2878b7ba0ab64e46491f"),
    huella("e663bf498db06b6577f196d166f717b9b77f450b77f2d4a35fa7d5e4f208174f"),
    huella("5df58097480ec87ccc1f585d32ebe251e10aa7351a46377d1ef1c86303431f1d"),
    huella("4aaa2ba62983d64b65f351908c59062a8a7c99100d190904c0e780d7c30f0dd0"),
    huella("24668c702e723d2b1caebda047ee975ce16d7edf23788bc447dc12bcaf246b0f"),
];
/// De texto a bytes, al compilar.
const fn huella(t: &str) -> [u8; 32] {
    const fn cifra(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => panic!("una huella se escribe con cifras y letras de la a a la f"),
        }
    }
    let (t, mut h, mut k) = (t.as_bytes(), [0; 32], 0);
    assert!(t.len() == 64);
    while k < 32 {
        h[k] = cifra(t[2 * k]) << 4 | cifra(t[2 * k + 1]);
        k += 1;
    }
    h
}

/// Lo que cabe en la memoria de instrucciones de la tarjeta.
const CABE: usize = 64 * 1024;
/// El programa, repasado: todo lo que lleva tiene sentido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Programa<'a> {
    instrucciones: &'a [u8],
    arranque: [&'a [u8]; 2],
    junto: bool,
}
/// Un registro y lo que hay que dejar en él.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Valor {
    Corto(u16, u16),
    Largo(u16, u32),
}
impl Valor {
    fn nuevo(largo: bool, dir: u16, v: u32) -> Option<Valor> {
        let bien = dir < 0x1000 && dir % if largo { 4 } else { 2 } == 0 && (largo || v <= 0xffff);
        bien.then_some(if largo { Valor::Largo(dir, v) } else { Valor::Corto(dir, v as u16) })
    }
}
impl<'a> Programa<'a> {
    /// `archivos`: el contenido de los de ese juego, en su orden.
    pub fn nuevo(juego: &Juego, archivos: &[&'a [u8]]) -> Option<Programa<'a>> {
        let p = match (juego.junto, archivos) {
            (true, &[indice, todo]) => {
                // cada entrada del índice: dónde empieza, cuánto mide y qué es
                let trozo = |cual: u32| {
                    indice.chunks_exact(12).find_map(|e| {
                        let n = |k: usize| u32::from_le_bytes([e[k], e[k + 1], e[k + 2], e[k + 3]]);
                        let (desde, mide) = (n(0) as usize, n(4) as usize);
                        if n(8) == cual && mide > 0 { todo.get(desde..desde.checked_add(mide)?) } else { None }
                    })
                };
                // los valores acaban con una marca
                let hasta_la_marca = |t: &'a [u8]| Some(&t[..8 * t.chunks_exact(8).position(|e| e[..2] == [0xff, 0xff])?]);
                Programa { instrucciones: trozo(10)?, arranque: [hasta_la_marca(trozo(9)?)?, hasta_la_marca(trozo(8)?)?], junto: true }
            }
            (false, &[instrucciones, arranque, arranque_24]) => {
                // delante, ocho bytes: qué es, la versión del formato (1) y cuánto hay (bytes de instrucciones, o cuántos valores)
                let dentro = |t: &'a [u8], que: u8| {
                    let (c, t) = t.split_at_checked(8)?;
                    (c[..2] == [que, 1]).then_some((t, u32::from_be_bytes([c[4], c[5], c[6], c[7]]) as usize))
                };
                let valores = |t: &'a [u8]| {
                    let (t, n) = dentro(t, b'i')?;
                    (Valores { t, junto: false }.count() == n).then_some(t)
                };
                let (i, n) = dentro(instrucciones, b'u')?;
                (i.len() == n).then_some(Programa { instrucciones: i, arranque: [valores(arranque)?, valores(arranque_24)?], junto: false })?
            }
            _ => return None,
        };
        let n = p.instrucciones.len();
        (n > 0 && n % 4 == 0 && n <= CABE && p.repasa().all(|v| v.is_some())).then_some(p)
    }
    /// Cuántas instrucciones son.
    pub fn cuantas(&self) -> usize {
        self.instrucciones.len() / 4
    }
    pub fn instrucciones(&self) -> impl Iterator<Item = u32> {
        self.instrucciones.chunks_exact(4).map(|i| {
            let i = [i[0], i[1], i[2], i[3]];
            if self.junto { u32::from_le_bytes(i) } else { u32::from_be_bytes(i) }
        })
    }
    fn repasa(&self) -> impl Iterator<Item = Option<Valor>> {
        self.arranque.into_iter().flat_map(|t| Valores { t, junto: self.junto })
    }
    /// Los valores de los registros, en orden: los de siempre y los de la banda de 2,4 GHz.
    pub fn valores(&self) -> impl Iterator<Item = Valor> {
        self.repasa().flatten()
    }
}
/// Los valores de un trozo. Da `None` en los que no tienen sentido.
struct Valores<'a> {
    t: &'a [u8],
    junto: bool,
}
impl Iterator for Valores<'_> {
    type Item = Option<Valor>;
    fn next(&mut self) -> Option<Option<Valor>> {
        if self.t.is_empty() {
            return None;
        }
        // registro, tamaño y valor; o registro (con el bit de arriba si el valor es largo) y valor
        let mide = if self.junto { 8 } else if self.t[0] & 0x80 != 0 { 6 } else { 4 };
        let Some((e, sigue)) = self.t.split_at_checked(mide) else {
            self.t = &[];
            return Some(None);
        };
        self.t = sigue;
        Some(if self.junto {
            match u16::from_le_bytes([e[2], e[3]]) {
                m @ (2 | 4) => Valor::nuevo(m == 4, u16::from_le_bytes([e[0], e[1]]), u32::from_le_bytes([e[4], e[5], e[6], e[7]])),
                _ => None,
            }
        } else {
            let v = if mide == 6 { u32::from_be_bytes([e[2], e[3], e[4], e[5]]) } else { u16::from_be_bytes([e[2], e[3]]) as u32 };
            Valor::nuevo(mide == 6, u16::from_be_bytes([e[0], e[1]]) & 0x7fff, v)
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::vec::Vec;
    const SUELTO: Juego = JUEGOS[0];
    const JUNTO: Juego = JUEGOS[1];
    fn indice(l: &[[u32; 3]]) -> Vec<u8> {
        l.iter().flatten().flat_map(|n| n.to_le_bytes()).collect()
    }
    /// Instrucciones (8 bytes) y dos listas de valores, cada una con su marca de fin.
    fn todo() -> Vec<u8> {
        let mut t = [1u8, 2, 3, 4, 5, 6, 7, 8].to_vec();
        t.extend([0x60, 1, 4, 0, 0x78, 0x56, 0x34, 0x12, 0x92, 4, 2, 0, 0xcd, 0xab, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0]);
        t.extend([0x88, 6, 2, 0, 9, 0, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0]);
        t
    }
    const BIEN: [[u32; 3]; 4] = [[0, 4, 14], [0, 8, 10], [8, 24, 9], [32, 16, 8]];
    const VALORES: [Valor; 3] = [Valor::Largo(0x160, 0x1234_5678), Valor::Corto(0x492, 0xabcd), Valor::Corto(0x688, 9)];
    #[test]
    fn todo_seguido() {
        let (i, t) = (indice(&BIEN), todo());
        let p = Programa::nuevo(&JUNTO, &[&i, &t]).unwrap();
        assert_eq!((p.cuantas(), p.instrucciones().collect::<Vec<_>>()), (2, [0x0403_0201, 0x0807_0605].to_vec()));
        assert_eq!(p.valores().collect::<Vec<_>>(), VALORES);
        // no cabe en el archivo, falta uno, las cuentas se salen, sin marca de fin, o las instrucciones no van de cuatro en cuatro
        let con = |l: &[[u32; 3]], t: &[u8]| Programa::nuevo(&JUNTO, &[&indice(l), t]).is_some();
        assert!(con(&BIEN, &t) && !con(&BIEN, &t[..47]) && !con(&BIEN[..3], &t));
        assert!(!con(&[[u32::MAX, u32::MAX, 10], BIEN[2], BIEN[3]], &t) && !con(&[BIEN[1], [8, 16, 9], BIEN[3]], &t) && !con(&[[0, 6, 10], BIEN[2], BIEN[3]], &t));
        // un tamaño que no es, y un registro largo que no va en un múltiplo de 4
        for (k, v) in [(10, 3), (8, 0x62), (9, 0x10)] {
            let mut mal = t.clone();
            mal[k] = v;
            assert!(!con(&BIEN, &mal), "{k}");
        }
    }
    #[test]
    fn un_archivo_por_cosa() {
        let u = [b'u', 1, 0, 0, 0, 0, 0, 8, 4, 3, 2, 1, 8, 7, 6, 5];
        let i = [b'i', 1, 0, 0, 0, 0, 0, 2, 0x81, 0x60, 0x12, 0x34, 0x56, 0x78, 0x04, 0x92, 0xab, 0xcd];
        let b = [b'i', 1, 0, 0, 0, 0, 0, 1, 0x06, 0x88, 0, 9];
        let p = Programa::nuevo(&SUELTO, &[&u, &i, &b]).unwrap();
        assert_eq!(p.instrucciones().collect::<Vec<_>>(), [0x0403_0201, 0x0807_0605]);
        assert_eq!(p.valores().collect::<Vec<_>>(), VALORES);
        // cambiados de sitio, cortados, con otra cuenta, o de otra versión del formato
        let con = |u: &[u8], i: &[u8], b: &[u8]| Programa::nuevo(&SUELTO, &[u, i, b]).is_some();
        assert!(con(&u, &i, &b) && !con(&i, &u, &b) && !con(&u[..12], &i, &b) && !con(&u, &i[..17], &b) && !con(&u, &i[..14], &b) && !con(&u, &i, &b[..8]) && !con(&u[..7], &i, &b));
        for (k, v) in [(1, 2), (7, 1), (7, 3), (9, 0x62)] {
            let mut mal = i;
            mal[k] = v;
            assert!(!con(&u, &mal, &b), "{k}");
        }
        assert!(Programa::nuevo(&SUELTO, &[&u, &i]).is_none() && Programa::nuevo(&JUNTO, &[&u, &i, &b]).is_none());
    }
    /// Con los archivos de verdad, si están (`RU_FIRMWARE_BROADCOM`): son esos y se entienden enteros.
    #[test]
    fn los_de_verdad() {
        let Ok(d) = std::env::var("RU_FIRMWARE_BROADCOM") else { return };
        for j in &JUEGOS {
            let v: Vec<Vec<u8>> = j.archivos.iter().filter_map(|a| std::fs::read(std::path::Path::new(&d).join(a.0)).ok()).collect();
            if v.len() < j.archivos.len() {
                continue;
            }
            let v: Vec<&[u8]> = v.iter().map(|v| v.as_slice()).collect();
            let p = Programa::nuevo(j, &v).expect(j.version);
            assert!((5000..16384).contains(&p.cuantas()) && (100..2000).contains(&p.valores().count()), "{}: {} y {}", j.version, p.cuantas(), p.valores().count());
        }
    }
}
