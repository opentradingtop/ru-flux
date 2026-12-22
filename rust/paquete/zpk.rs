//! Leer y escribir paquetes `.zpk` (los hace `tools/polen/mkzpk.c` y los abre `kernel/polen/fs.c`): cabecera, lista de nodos,
//! tabla de trozos y datos. Los archivos van uno detrás de otro, cada uno empezando en un múltiplo de 4096, y todo eso cortado
//! en trozos de 128 KB que se comprimen por separado.
use crate::lz4::{expande, Compresor};
use crate::{Error, Escribe, Lee, Res};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

const BITS: u32 = 17;
pub const TROZO: usize = 1 << BITS;
const CRUDO: u64 = 1 << 63;
const CABECERA: usize = 64;
const PAGINA: usize = 4096;
pub const ES: u32 = 0o170000;
pub const ARCHIVO: u32 = 0o100000;
pub const CARPETA: u32 = 0o040000;
pub const ENLACE: u32 = 0o120000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nodo { pub modo: u32, pub tam: u64, pub sitio: u64, pub enlace: String }
impl Nodo {
    pub fn es(&self, clase: u32) -> bool { self.modo & ES == clase }
}
/// Por ruta. Una carpeta sale siempre antes que lo que tiene dentro.
pub type Arbol = BTreeMap<String, Nodo>;

pub struct Paquete<L: Lee> { l: L, tabla: Vec<u64>, datos: u64, pub arbol: Arbol }
fn u32de(b: &[u8], i: usize) -> u32 { u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }
fn u64de(b: &[u8], i: usize) -> u64 { u32de(b, i) as u64 | (u32de(b, i + 4) as u64) << 32 }
impl<L: Lee> Paquete<L> {
    pub fn abre(mut l: L) -> Res<Paquete<L>> {
        let mut c = [0u8; CABECERA];
        if !l.lee(0, &mut c) {
            return Err(Error::Lectura);
        }
        let v: Vec<u64> = (0..6).map(|i| u64de(&c, 16 + 8 * i)).collect();
        let (nodos, indice, largo, tabla, trozos, datos) = (u32de(&c, 8), v[0], v[1], v[2], v[3], v[4]);
        if &c[..4] != b"ZPK1" || u32de(&c, 4) != 1 || u32de(&c, 12) != BITS || nodos > 200_000 || largo > 64 << 20 || trozos > 1 << 22 {
            return Err(Error::Formato);
        }
        let (mut i, mut t) = (vec![0; largo as usize], vec![0; (trozos as usize + 1) * 8]);
        if v[5] != l.largo() || !l.lee(indice, &mut i) || !l.lee(tabla, &mut t) {
            return Err(Error::Lectura);
        }
        let mut rutas: Vec<String> = vec![String::new()];
        let mut arbol = Arbol::new();
        let mut p = 0;
        for _ in 0..nodos {
            let e = i.get(p..p + 28).ok_or(Error::Formato)?;
            let (padre, modo, tam, sitio) = (u32de(e, 0) as usize, u32de(e, 4), u64de(e, 8), u64de(e, 16));
            let (nl, el) = (u16::from_le_bytes([e[24], e[25]]) as usize, u16::from_le_bytes([e[26], e[27]]) as usize);
            let t = |a: usize, n: usize| i.get(a..a + n).and_then(|b| core::str::from_utf8(b).ok()).ok_or(Error::Formato);
            let mut ruta = rutas.get(padre).ok_or(Error::Formato)?.clone();
            if !ruta.is_empty() {
                ruta.push('/');
            }
            ruta.push_str(t(p + 28, nl)?);
            arbol.insert(ruta.clone(), Nodo { modo, tam, sitio, enlace: t(p + 28 + nl, el)?.into() });
            rutas.push(ruta);
            p += 28 + nl + el;
        }
        let tabla = t.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
        Ok(Paquete { l, tabla, datos, arbol })
    }
    pub fn trozos(&self) -> usize { self.tabla.len() - 1 }
    /// Un trozo como está guardado, y si está sin comprimir.
    pub fn trozo(&mut self, i: usize, o: &mut Vec<u8>) -> Res<bool> {
        let [a, b] = *self.tabla.get(i..i + 2).ok_or(Error::Formato)? else { return Err(Error::Formato) };
        let n = (b & !CRUDO).checked_sub(a & !CRUDO).filter(|n| *n <= TROZO as u64 + PAGINA as u64).ok_or(Error::Formato)?;
        o.resize(n as usize, 0);
        if self.l.lee(self.datos + (a & !CRUDO), o) { Ok(a & CRUDO != 0) } else { Err(Error::Lectura) }
    }
    /// Da el contenido de un archivo a `f`, trozo a trozo.
    pub fn archivo(&mut self, ruta: &str, f: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
        let n = self.arbol.get(ruta).filter(|n| n.es(ARCHIVO)).ok_or(Error::Formato)?;
        let (mut desde, mut falta) = (n.sitio, n.tam);
        let (mut c, mut d) = (Vec::new(), vec![0; TROZO]);
        while falta > 0 {
            let crudo = self.trozo((desde >> BITS) as usize, &mut c)?;
            let v = if crudo {
                &c[..]
            } else {
                let k = expande(&c, &mut d).ok_or(Error::Lectura)?;
                d[k..].fill(0);
                &d[..]
            };
            let a = desde as usize % TROZO;
            let k = falta.min((TROZO - a) as u64) as usize;
            f(v.get(a..a + k).ok_or(Error::Lectura)?)?;
            (desde, falta) = (desde + k as u64, falta - k as u64);
        }
        Ok(())
    }
    /// Hasta `n` bytes de un archivo, desde `desde`.
    pub fn parte(&mut self, ruta: &str, desde: u64, n: usize) -> Res<Vec<u8>> {
        let x = self.arbol.get(ruta).filter(|x| x.es(ARCHIVO)).ok_or(Error::Formato)?;
        let (mut a, fin) = (x.sitio + desde.min(x.tam), x.sitio + desde.saturating_add(n as u64).min(x.tam));
        let (mut c, mut d, mut o) = (Vec::new(), vec![0; TROZO], Vec::new());
        while a < fin {
            let crudo = self.trozo((a >> BITS) as usize, &mut c)?;
            if !crudo {
                let k = expande(&c, &mut d).ok_or(Error::Lectura)?;
                d[k..].fill(0);
            }
            let i = a as usize % TROZO;
            let k = (fin - a).min((TROZO - i) as u64) as usize;
            o.extend_from_slice(if crudo { &c } else { &d }.get(i..i + k).ok_or(Error::Lectura)?);
            a += k as u64;
        }
        Ok(o)
    }
    /// A qué archivo lleva una ruta, siguiendo los enlaces: el del final y los de sus carpetas.
    pub fn sigue(&self, ruta: &str) -> Option<String> {
        let mut r = String::from(ruta);
        'otra: for _ in 0..16 {
            for i in r.match_indices('/').map(|x| x.0).chain([r.len()]) {
                let n = self.arbol.get(&r[..i])?;
                if n.es(ENLACE) {
                    let base = if n.enlace.starts_with('/') { "" } else { r[..i].rsplit_once('/').map_or("", |x| x.0) };
                    let mut v: Vec<&str> = Vec::new();
                    for p in base.split('/').chain(n.enlace.split('/')).chain(r[i..].split('/')) {
                        match p {
                            "" | "." => {}
                            ".." => { v.pop(); }
                            _ => v.push(p),
                        }
                    }
                    r = v.join("/");
                    continue 'otra;
                }
            }
            return self.arbol.get(&r).filter(|n| n.es(ARCHIVO)).map(|_| r.clone());
        }
        None
    }
    pub fn entero(&mut self, ruta: &str) -> Res<Vec<u8>> {
        let mut o = Vec::new();
        self.archivo(ruta, &mut |b| { o.extend_from_slice(b); Ok(()) })?;
        Ok(o)
    }
}

/// Para saber, al releer lo escrito, que el disco lo ha guardado bien.
pub fn suma(b: &[u8]) -> u64 {
    let (ocho, resto) = b.as_chunks::<8>();
    let sigue = |h: u64, x: u64| { let h = (h ^ x).wrapping_mul(1099511628211); h ^ h >> 29 };
    let h = ocho.iter().fold(14695981039346656037 ^ b.len() as u64, |h, c| sigue(h, u64::from_le_bytes(*c)));
    resto.iter().fold(h, |h, c| sigue(h, *c as u64))
}
/// Escribe un paquete: primero los datos, según llegan, y al final las listas y la cabecera.
pub struct Escritor<'a> { s: &'a mut dyn Escribe, c: Compresor, hay: Vec<u8>, o: Vec<u8>, tabla: Vec<u64>, pos: u64, pub sumas: Vec<u64> }
impl<'a> Escritor<'a> {
    pub fn nuevo(s: &'a mut dyn Escribe) -> Res<Escritor<'a>> {
        if !s.pon(&[0; CABECERA]) {
            return Err(Error::Escritura);
        }
        Ok(Escritor { s, c: Compresor::default(), hay: Vec::with_capacity(TROZO), o: Vec::new(), tabla: Vec::new(), pos: 0, sumas: Vec::new() })
    }
    /// Dónde va lo siguiente que se ponga.
    pub fn aqui(&self) -> u64 { ((self.tabla.len() as u64) << BITS) + self.hay.len() as u64 }
    pub fn pon(&mut self, mut b: &[u8]) -> Res<()> {
        while !b.is_empty() {
            let n = b.len().min(TROZO - self.hay.len());
            self.hay.extend_from_slice(&b[..n]);
            b = &b[n..];
            if self.hay.len() == TROZO {
                self.cierra()?;
            }
        }
        Ok(())
    }
    /// El siguiente archivo empieza en página nueva.
    pub fn alinea(&mut self) -> Res<()> {
        let n = self.hay.len().next_multiple_of(PAGINA);
        self.hay.resize(n, 0);
        if n == TROZO { self.cierra() } else { Ok(()) }
    }
    fn cierra(&mut self) -> Res<()> {
        if self.hay.is_empty() {
            return Ok(());
        }
        self.hay.resize(TROZO, 0);
        let mut o = core::mem::take(&mut self.o);
        self.c.comprime(&self.hay, &mut o);
        let r = if o.len() < TROZO {
            self.escribe(&o, false)
        } else {
            let h = core::mem::take(&mut self.hay);
            let r = self.escribe(&h, true);
            self.hay = h;
            r
        };
        self.hay.clear();
        self.o = o;
        r
    }
    fn escribe(&mut self, b: &[u8], crudo: bool) -> Res<()> {
        self.tabla.push(self.pos | if crudo { CRUDO } else { 0 });
        self.sumas.push(suma(b));
        self.pos += b.len() as u64;
        if self.s.pon(b) { Ok(()) } else { Err(Error::Escritura) }
    }
    /// Un trozo que ya viene hecho de otro paquete; devuelve qué número le toca.
    pub fn copia(&mut self, b: &[u8], crudo: bool) -> Res<u64> {
        self.cierra()?;
        self.escribe(b, crudo)?;
        Ok(self.tabla.len() as u64 - 1)
    }
    /// Devuelve cuánto ocupa el paquete y la suma de cada trozo.
    pub fn acaba(mut self, arbol: &Arbol) -> Res<(u64, Vec<u64>)> {
        self.cierra()?;
        let trozos = self.tabla.len();
        self.tabla.push(self.pos);
        let mut i: Vec<u8> = Vec::new();
        let mut numero: BTreeMap<&str, u32> = BTreeMap::new();
        for (k, (ruta, n)) in arbol.iter().enumerate() {
            let (padre, nombre) = ruta.rsplit_once('/').unwrap_or(("", ruta));
            let p = if padre.is_empty() { 0 } else { *numero.get(padre).ok_or(Error::Formato)? };
            for x in [p, n.modo] {
                i.extend_from_slice(&x.to_le_bytes());
            }
            for x in [n.tam, n.sitio] {
                i.extend_from_slice(&x.to_le_bytes());
            }
            for x in [nombre, &n.enlace] {
                i.extend_from_slice(&u16::try_from(x.len()).map_err(|_| Error::Formato)?.to_le_bytes());
            }
            i.extend_from_slice(nombre.as_bytes());
            i.extend_from_slice(n.enlace.as_bytes());
            numero.insert(ruta, k as u32 + 1);
        }
        let t: Vec<u8> = self.tabla.iter().flat_map(|x| x.to_le_bytes()).collect();
        let (ct, ci) = (CABECERA as u64 + self.pos, CABECERA as u64 + self.pos + t.len() as u64);
        let total = ci + i.len() as u64;
        let mut c = Vec::from(*b"ZPK1");
        for x in [1, arbol.len() as u32, BITS] {
            c.extend_from_slice(&x.to_le_bytes());
        }
        for x in [ci, i.len() as u64, ct, trozos as u64, CABECERA as u64, total] {
            c.extend_from_slice(&x.to_le_bytes());
        }
        if self.s.pon(&t) && self.s.pon(&i) && self.s.en(0, &c) { Ok((total, self.sumas)) } else { Err(Error::Escritura) }
    }
}
