//! El archivo de un modelo: una cabecera con sus medidas y su vocabulario, y detrás los pesos.
//! Los archivos vienen de internet: nada de lo que dicen se da por bueno sin mirarlo.
use crate::pesos::Tipo;
use crate::Error;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

pub trait Lee {
    /// Llena `b` con lo que hay a partir de `desde`. `false` si no se puede.
    fn lee(&mut self, desde: u64, b: &mut [u8]) -> bool;
    fn largo(&self) -> u64;
}
#[derive(Clone, Debug, PartialEq)]
pub enum Valor {
    Numero(i64),
    Decimal(f64),
    Texto(String),
}
#[derive(Clone, Debug)]
pub struct Tensor {
    pub tipo: Tipo,
    /// Cuántos números tiene cada fila, y cuántas filas hay.
    pub ancho: usize,
    pub filas: usize,
    /// Dónde empieza, desde el principio de los pesos, y cuánto ocupa.
    pub desde: u64,
    pub bytes: u64,
}
/// Muchos textos cortos seguidos.
#[derive(Default)]
pub struct Textos { todo: Vec<u8>, corta: Vec<u32> }
impl Textos {
    pub fn cuantos(&self) -> usize { self.corta.len() }
    pub fn texto(&self, i: usize) -> &[u8] {
        let a = if i == 0 { 0 } else { self.corta.get(i - 1).copied().unwrap_or(0) };
        self.corta.get(i).map_or(&[], |b| &self.todo[a as usize..*b as usize])
    }
}
#[derive(Default)]
pub struct Cabecera {
    pub claves: BTreeMap<String, Valor>,
    pub tensores: BTreeMap<String, Tensor>,
    pub fichas: Textos,
    pub puntos: Vec<f32>,
    pub clases: Vec<u8>,
    pub mezclas: Textos,
    /// Dónde empiezan los pesos en el archivo, y cuánto ocupan todos.
    pub pesos: u64,
    pub pesos_n: u64,
    /// Cuántos números tiene el modelo.
    pub parametros: u64,
}
const MAX_TEXTO: u64 = 4 << 20;
const MAX_LISTA: u64 = 4 << 20;
const MAX_CABECERA: u64 = 256 << 20;

struct Cinta<'a> { l: &'a mut dyn Lee, b: Vec<u8>, i: usize, sigue: u64 }
impl Cinta<'_> {
    fn donde(&self) -> u64 { self.sigue - (self.b.len() - self.i) as u64 }
    fn coge(&mut self, o: &mut [u8]) -> Result<(), Error> {
        let mut k = 0;
        while k < o.len() {
            if self.i == self.b.len() {
                let n = (self.l.largo().saturating_sub(self.sigue)).min(1 << 18) as usize;
                if n == 0 || self.sigue > MAX_CABECERA {
                    return Err(Error::Formato);
                }
                self.b.resize(n, 0);
                if !self.l.lee(self.sigue, &mut self.b) {
                    self.b.clear();
                    self.i = 0;
                    return Err(Error::Lectura);
                }
                self.sigue += n as u64;
                self.i = 0;
            }
            let n = (o.len() - k).min(self.b.len() - self.i);
            o[k..k + n].copy_from_slice(&self.b[self.i..self.i + n]);
            self.i += n;
            k += n;
        }
        Ok(())
    }
    fn n<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let mut b = [0; N];
        self.coge(&mut b)?;
        Ok(b)
    }
    fn u32(&mut self) -> Result<u32, Error> { Ok(u32::from_le_bytes(self.n()?)) }
    fn u64(&mut self) -> Result<u64, Error> { Ok(u64::from_le_bytes(self.n()?)) }
    fn bytes(&mut self, o: &mut Vec<u8>) -> Result<(), Error> {
        let n = self.u64()?;
        if n > MAX_TEXTO {
            return Err(Error::Formato);
        }
        let a = o.len();
        o.resize(a + n as usize, 0);
        self.coge(&mut o[a..])
    }
    fn texto(&mut self) -> Result<String, Error> {
        let mut b = Vec::new();
        self.bytes(&mut b)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
    fn valor(&mut self, t: u32) -> Result<Valor, Error> {
        Ok(match t {
            0 | 7 => Valor::Numero(self.n::<1>()?[0] as i64),
            1 => Valor::Numero(self.n::<1>()?[0] as i8 as i64),
            2 => Valor::Numero(u16::from_le_bytes(self.n()?) as i64),
            3 => Valor::Numero(i16::from_le_bytes(self.n()?) as i64),
            4 => Valor::Numero(self.u32()? as i64),
            5 => Valor::Numero(self.u32()? as i32 as i64),
            6 => Valor::Decimal(f32::from_le_bytes(self.n()?) as f64),
            8 => Valor::Texto(self.texto()?),
            10 | 11 => Valor::Numero(self.u64()? as i64),
            12 => Valor::Decimal(f64::from_le_bytes(self.n()?)),
            _ => return Err(Error::Formato),
        })
    }
}
impl Cabecera {
    /// Lee la cabecera. Con `fichas` a no se salta el vocabulario: basta para saber qué es y cuánto pide.
    pub fn lee(l: &mut dyn Lee, fichas: bool) -> Result<Cabecera, Error> {
        let largo = l.largo();
        let mut c = Cinta { l, b: Vec::new(), i: 0, sigue: 0 };
        let mut o = Cabecera::default();
        if &c.n::<4>()? != b"GGUF" || !(2..=3).contains(&c.u32()?) {
            return Err(Error::Formato);
        }
        let (tensores, claves) = (c.u64()?, c.u64()?);
        if tensores > 20_000 || claves > 20_000 {
            return Err(Error::Formato);
        }
        for _ in 0..claves {
            let k = c.texto()?;
            let t = c.u32()?;
            if t != 9 {
                let v = c.valor(t)?;
                o.claves.insert(k, v);
                continue;
            }
            let (t, n) = (c.u32()?, c.u64()?);
            if n > MAX_LISTA {
                return Err(Error::Formato);
            }
            match (k.as_str(), t) {
                ("tokenizer.ggml.tokens" | "tokenizer.ggml.merges", 8) if fichas => {
                    let mut s = Textos::default();
                    for _ in 0..n {
                        c.bytes(&mut s.todo)?;
                        s.corta.push(s.todo.len() as u32);
                    }
                    if k.ends_with("tokens") { o.fichas = s } else { o.mezclas = s }
                }
                ("tokenizer.ggml.scores", 6) if fichas => for _ in 0..n { o.puntos.push(f32::from_le_bytes(c.n()?)) },
                ("tokenizer.ggml.token_type", 4 | 5) if fichas => for _ in 0..n { o.clases.push(c.u32()? as u8) },
                (_, 8) => {
                    let mut b = Vec::new();
                    for _ in 0..n {
                        b.clear();
                        c.bytes(&mut b)?;
                    }
                    if k == "tokenizer.ggml.tokens" {
                        o.claves.insert("fichas".into(), Valor::Numero(n as i64));
                    }
                }
                _ => for i in 0..n {
                    let v = c.valor(t)?;
                    // de las listas de números se guarda el primero, y si los hay distintos se dice
                    if i == 0 {
                        o.claves.insert(k.clone(), v);
                    } else if o.claves.get(&k) != Some(&v) {
                        o.claves.insert(alloc::format!("{k}.varios"), Valor::Numero(1));
                    }
                },
            }
        }
        for _ in 0..tensores {
            let nombre = c.texto()?;
            let d = c.u32()?;
            let mut m = [1u64; 4];
            for x in m.get_mut(..d as usize).ok_or(Error::Formato)? {
                *x = c.u64()?;
            }
            let (t, desde) = (c.u32()?, c.u64()?);
            let tipo = Tipo::de(t).ok_or(Error::OtrosPesos)?;
            let filas = m[1].checked_mul(m[2]).and_then(|x| x.checked_mul(m[3])).ok_or(Error::Formato)?;
            if m[0] == 0 || filas == 0 || m[0] > 1 << 24 || filas > 1 << 28 || m[0] % tipo.bloque().0 as u64 != 0 {
                return Err(Error::Formato);
            }
            let bytes = tipo.bytes(m[0] as usize) as u64 * filas;
            o.parametros += m[0] * filas;
            o.pesos_n = o.pesos_n.max(desde.checked_add(bytes).ok_or(Error::Formato)?);
            o.tensores.insert(nombre, Tensor { tipo, ancho: m[0] as usize, filas: filas as usize, desde, bytes });
        }
        let al = o.numero("general.alignment").unwrap_or(32).clamp(1, 1 << 20) as u64;
        o.pesos = c.donde().div_ceil(al) * al;
        if o.pesos.checked_add(o.pesos_n).is_none_or(|x| x > largo) {
            return Err(Error::Lectura); // le falta el final: una descarga a medias
        }
        Ok(o)
    }
    pub fn numero(&self, k: &str) -> Option<i64> {
        match self.claves.get(k)? {
            Valor::Numero(n) => Some(*n),
            Valor::Decimal(d) => Some(*d as i64),
            _ => None,
        }
    }
    pub fn decimal(&self, k: &str) -> Option<f64> {
        match self.claves.get(k)? {
            Valor::Numero(n) => Some(*n as f64),
            Valor::Decimal(d) => Some(*d),
            _ => None,
        }
    }
    pub fn texto(&self, k: &str) -> &str { if let Some(Valor::Texto(t)) = self.claves.get(k) { t } else { "" } }
    pub fn clase(&self) -> &str { self.texto("general.architecture") }
    /// Una clave de este tipo de modelo: `llama.block_count`...
    pub fn suya(&self, k: &str) -> Option<i64> { self.numero(&alloc::format!("{}.{k}", self.clase())) }
    pub fn suya_decimal(&self, k: &str) -> Option<f64> { self.decimal(&alloc::format!("{}.{k}", self.clase())) }
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    impl Lee for Vec<u8> {
        fn lee(&mut self, desde: u64, b: &mut [u8]) -> bool {
            let Some(s) = self.get(desde as usize..desde as usize + b.len()) else { return false };
            b.copy_from_slice(s);
            true
        }
        fn largo(&self) -> u64 { self.len() as u64 }
    }
    fn t(b: &mut Vec<u8>, s: &str) {
        b.extend((s.len() as u64).to_le_bytes());
        b.extend(s.as_bytes());
    }
    pub fn uno() -> Vec<u8> {
        let mut b = b"GGUF\x03\0\0\0".to_vec();
        b.extend(1u64.to_le_bytes());
        b.extend(4u64.to_le_bytes());
        t(&mut b, "general.architecture");
        b.extend(8u32.to_le_bytes());
        t(&mut b, "llama");
        t(&mut b, "llama.block_count");
        b.extend(4u32.to_le_bytes());
        b.extend(7u32.to_le_bytes());
        t(&mut b, "tokenizer.ggml.tokens");
        b.extend(9u32.to_le_bytes());
        b.extend(8u32.to_le_bytes());
        b.extend(2u64.to_le_bytes());
        t(&mut b, "uno");
        t(&mut b, "dos");
        t(&mut b, "llama.rope.freq_base");
        b.extend(6u32.to_le_bytes());
        b.extend(10000f32.to_le_bytes());
        t(&mut b, "peso");
        b.extend(2u32.to_le_bytes());
        b.extend(32u64.to_le_bytes());
        b.extend(2u64.to_le_bytes());
        b.extend(8u32.to_le_bytes());
        b.extend(0u64.to_le_bytes());
        while b.len() % 32 != 0 {
            b.push(0);
        }
        b.extend([7; 68]);
        b
    }
    #[test]
    fn cabecera() {
        let c = Cabecera::lee(&mut uno(), true).unwrap();
        assert_eq!((c.clase(), c.suya("block_count"), c.suya_decimal("rope.freq_base")), ("llama", Some(7), Some(10000.0)));
        assert_eq!((c.fichas.cuantos(), c.fichas.texto(0), c.fichas.texto(1), c.fichas.texto(2)), (2, &b"uno"[..], &b"dos"[..], &b""[..]));
        let p = &c.tensores["peso"];
        assert_eq!((p.tipo, p.ancho, p.filas, p.bytes, c.parametros), (Tipo::Q8, 32, 2, 68, 64));
        assert_eq!(Cabecera::lee(&mut uno(), false).unwrap().numero("fichas"), Some(2));
    }
    #[test]
    fn cortado_o_roto() {
        let b = uno();
        for n in 0..b.len() {
            assert!(Cabecera::lee(&mut b[..n].to_vec(), true).is_err(), "cortado en {n}");
        }
        // cualquier byte cambiado: puede dar error o no, pero nunca se sale ni pide memoria sin medida
        for i in 0..b.len() - 68 {
            for x in [0u8, 1, 0x7F, 0xFF] {
                let mut m = b.clone();
                m[i] = x;
                let _ = Cabecera::lee(&mut m, true);
            }
        }
    }
}
