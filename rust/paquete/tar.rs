//! Leer un `.tar` según va llegando, a trozos de cualquier tamaño, con las formas de poner nombres largos de GNU y de POSIX.
use crate::{Error, Res};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clase { Archivo, Carpeta, Enlace, Mismo }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entrada {
    /// Sin `./` delante ni `/` detrás.
    pub ruta: String,
    /// A dónde apunta un enlace; en `Mismo`, la ruta del archivo del que es otro nombre.
    pub enlace: String,
    pub clase: Clase,
    pub permisos: u32,
    pub tam: u64,
}
pub trait Recibe {
    fn entrada(&mut self, e: Entrada) -> Res<()>;
    fn datos(&mut self, b: &[u8]) -> Res<()>;
    /// Se acabaron los datos de la última entrada, que era un archivo.
    fn fin(&mut self) -> Res<()>;
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Que { Nada, Datos, Pax, Nombre, Enlace }
pub struct Tar { cab: Vec<u8>, que: Que, falta: u64, relleno: u64, nota: Vec<u8>, nombre: String, enlace: String, tam: Option<u64> }
impl Default for Tar {
    fn default() -> Self {
        Tar { cab: Vec::new(), que: Que::Nada, falta: 0, relleno: 0, nota: Vec::new(), nombre: String::new(), enlace: String::new(), tam: None }
    }
}
/// Los nombres tienen que ser texto y no salirse de donde se ponen.
pub fn limpia(r: &str) -> Res<String> {
    let mut o = String::new();
    for p in r.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if p == ".." || p.len() > 250 || p.contains('\0') {
            return Err(Error::Formato);
        }
        if !o.is_empty() {
            o.push('/');
        }
        o.push_str(p);
    }
    Ok(o)
}
fn texto(b: &[u8]) -> Res<&str> {
    let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    core::str::from_utf8(&b[..n]).map_err(|_| Error::Formato)
}
fn numero(b: &[u8]) -> Res<u64> {
    if b[0] & 0x80 != 0 {
        return Ok(b[1..].iter().fold(b[0] as u64 & 0x7F, |v, c| v << 8 | *c as u64));
    }
    let t = texto(b)?.trim();
    if t.is_empty() { Ok(0) } else { u64::from_str_radix(t, 8).map_err(|_| Error::Formato) }
}
impl Tar {
    pub fn come(&mut self, mut b: &[u8], r: &mut dyn Recibe) -> Res<()> {
        while !b.is_empty() {
            if self.falta > 0 {
                let n = self.falta.min(b.len() as u64) as usize;
                if self.que == Que::Datos {
                    r.datos(&b[..n])?;
                } else {
                    self.nota.extend_from_slice(&b[..n]);
                }
                self.falta -= n as u64;
                b = &b[n..];
                if self.falta == 0 {
                    self.acaba(r)?;
                }
            } else if self.relleno > 0 {
                let n = self.relleno.min(b.len() as u64) as usize;
                self.relleno -= n as u64;
                b = &b[n..];
            } else {
                let n = b.len().min(512 - self.cab.len());
                self.cab.extend_from_slice(&b[..n]);
                b = &b[n..];
                if self.cab.len() == 512 {
                    let c = core::mem::take(&mut self.cab);
                    self.cabecera(&c, r)?;
                }
            }
        }
        Ok(())
    }
    /// Si se ha quedado a medias, estaba cortado.
    pub fn cierra(&self) -> Res<()> { if self.falta > 0 || !self.cab.is_empty() { Err(Error::Lectura) } else { Ok(()) } }
    fn acaba(&mut self, r: &mut dyn Recibe) -> Res<()> {
        let nota = core::mem::take(&mut self.nota);
        match self.que {
            Que::Datos => r.fin()?,
            Que::Nombre => self.nombre = texto(&nota)?.to_string(),
            Que::Enlace => self.enlace = texto(&nota)?.to_string(),
            Que::Pax => {
                let mut p = &nota[..];
                while !p.is_empty() {
                    let e = p.iter().position(|c| *c == b' ').ok_or(Error::Formato)?;
                    let l: usize = texto(&p[..e])?.parse().map_err(|_| Error::Formato)?;
                    let v = p.get(e + 1..l.saturating_sub(1)).ok_or(Error::Formato)?;
                    if let Some(x) = v.strip_prefix(b"path=") {
                        self.nombre = texto(x)?.to_string();
                    } else if let Some(x) = v.strip_prefix(b"linkpath=") {
                        self.enlace = texto(x)?.to_string();
                    } else if let Some(x) = v.strip_prefix(b"size=") {
                        self.tam = Some(texto(x)?.parse().map_err(|_| Error::Formato)?);
                    }
                    p = p.get(l..).ok_or(Error::Formato)?;
                }
            }
            Que::Nada => {}
        }
        self.que = Que::Nada;
        Ok(())
    }
    fn cabecera(&mut self, c: &[u8], r: &mut dyn Recibe) -> Res<()> {
        if c.iter().all(|x| *x == 0) {
            return Ok(());
        }
        let suma: u64 = c.iter().enumerate().map(|(i, x)| if (148..156).contains(&i) { 32 } else { *x as u64 }).sum();
        if numero(&c[148..156])? != suma {
            return Err(Error::Formato);
        }
        let mut tam = numero(&c[124..136])?;
        let que = match c[156] {
            b'x' => Que::Pax,
            b'L' => Que::Nombre,
            b'K' => Que::Enlace,
            b'g' => {
                (self.relleno, self.que) = (tam.next_multiple_of(512), Que::Nada);
                return Ok(());
            }
            _ => Que::Datos,
        };
        if que == Que::Datos {
            tam = self.tam.take().unwrap_or(tam);
            let mut ruta = core::mem::take(&mut self.nombre);
            if ruta.is_empty() {
                if &c[257..262] == b"ustar" && c[345] != 0 {
                    ruta.push_str(texto(&c[345..500])?);
                    ruta.push('/');
                }
                ruta.push_str(texto(&c[..100])?);
            }
            let mut enlace = core::mem::take(&mut self.enlace);
            if enlace.is_empty() {
                enlace.push_str(texto(&c[157..257])?);
            }
            let clase = match c[156] {
                0 | b'0' | b'7' => Clase::Archivo,
                b'1' => Clase::Mismo,
                b'2' => Clase::Enlace,
                b'5' => Clase::Carpeta,
                // dispositivos y tuberías: el paquete no los lleva
                _ => return Err(Error::Formato),
            };
            if clase == Clase::Mismo {
                enlace = limpia(&enlace)?;
            }
            if clase != Clase::Archivo {
                tam = 0;
            }
            r.entrada(Entrada { ruta: limpia(&ruta)?, enlace, clase, permisos: numero(&c[100..108])? as u32 & 0o7777, tam })?;
            if clase == Clase::Archivo && tam == 0 {
                r.fin()?;
            }
        } else if tam > 1 << 20 {
            return Err(Error::Formato);
        }
        (self.que, self.falta) = (que, tam);
        // lo que hay después de los datos hasta el siguiente bloque de 512
        self.relleno = tam.next_multiple_of(512) - tam;
        if tam == 0 {
            self.que = Que::Nada;
        }
        Ok(())
    }
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    /// Una entrada de tar, con su nota de POSIX si el nombre no cabe.
    pub fn pieza(o: &mut Vec<u8>, ruta: &str, tipo: u8, enlace: &str, d: &[u8]) {
        if ruta.len() > 100 || enlace.len() > 100 {
            let mut n = Vec::new();
            for (k, v) in [("path", ruta), ("linkpath", enlace)] {
                if !v.is_empty() {
                    let mut l = k.len() + v.len() + 3;
                    l += l.to_string().len();
                    l += (l.to_string().len() + k.len() + v.len() + 3) - l;
                    n.extend_from_slice(std::format!("{l} {k}={v}\n").as_bytes());
                }
            }
            pieza(o, "nota", b'x', "", &n);
        }
        let mut c = [0u8; 512];
        let pon = |c: &mut [u8; 512], i: usize, t: &str| c[i..i + t.len().min(100)].copy_from_slice(&t.as_bytes()[..t.len().min(100)]);
        pon(&mut c, 0, ruta);
        pon(&mut c, 100, "0000755");
        pon(&mut c, 124, &std::format!("{:011o}", d.len()));
        pon(&mut c, 148, "        ");
        c[156] = tipo;
        pon(&mut c, 157, enlace);
        pon(&mut c, 257, "ustar");
        let s: u32 = c.iter().map(|x| *x as u32).sum();
        pon(&mut c, 148, &std::format!("{s:06o}\0"));
        o.extend_from_slice(&c);
        o.extend_from_slice(d);
        o.resize(o.len().next_multiple_of(512), 0);
    }
    #[derive(Default)]
    pub struct Todo { pub v: Vec<(Entrada, Vec<u8>)>, pub fines: usize }
    impl Recibe for Todo {
        fn entrada(&mut self, e: Entrada) -> Res<()> { self.v.push((e, Vec::new())); Ok(()) }
        fn datos(&mut self, b: &[u8]) -> Res<()> { self.v.last_mut().unwrap().1.extend_from_slice(b); Ok(()) }
        fn fin(&mut self) -> Res<()> { self.fines += 1; Ok(()) }
    }
    #[test]
    fn nombres_y_trozos() {
        let largo = "carpeta/".repeat(20) + "archivo";
        let mut t = Vec::new();
        pieza(&mut t, "./usr/", b'5', "", b"");
        pieza(&mut t, "usr/a", b'0', "", &[7; 1000]);
        pieza(&mut t, &largo, b'0', "", b"dentro");
        pieza(&mut t, "usr/b", b'2', &largo, b"");
        pieza(&mut t, "usr/vacio", b'0', "", b"");
        pieza(&mut t, "usr/c", b'1', "./usr/a", b"");
        t.extend_from_slice(&[0; 1024]);
        for paso in [1, 100, 511, 512, 4000, t.len()] {
            let (mut x, mut r) = (Tar::default(), Todo::default());
            for c in t.chunks(paso) {
                x.come(c, &mut r).unwrap();
            }
            x.cierra().unwrap();
            let v: Vec<(&str, &str, Clase, usize)> = r.v.iter().map(|(e, d)| (&*e.ruta, &*e.enlace, e.clase, d.len())).collect();
            assert_eq!(v, [("usr", "", Clase::Carpeta, 0), ("usr/a", "", Clase::Archivo, 1000), (&largo, "", Clase::Archivo, 6),
                ("usr/b", &largo, Clase::Enlace, 0), ("usr/vacio", "", Clase::Archivo, 0), ("usr/c", "usr/a", Clase::Mismo, 0)]);
            assert_eq!(r.fines, 3);
        }
        let mut x = Tar::default();
        x.come(&t[..1200], &mut Todo::default()).unwrap();
        assert!(x.cierra().is_err());
    }
    #[test]
    fn no_se_sale() {
        for malo in ["../fuera", "usr/../../fuera", "a/.."] {
            let mut t = Vec::new();
            pieza(&mut t, malo, b'0', "", b"x");
            assert_eq!(Tar::default().come(&t, &mut Todo::default()), Err(Error::Formato));
        }
    }
}
