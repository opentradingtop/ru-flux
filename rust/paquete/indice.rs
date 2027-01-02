//! El índice de paquetes de Alpine (`APKINDEX.tar.gz`): de quién es la firma, qué paquetes hay y cuáles hay que descargar.
use crate::sumas::de_base64;
use crate::tar::{Entrada, Recibe, Tar};
use crate::{infla, Error, Res};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

/// La firma va delante, en su propio miembro gzip, y es de todo lo demás tal como se descarga.
pub struct Firma { pub clave: String, pub de_sha256: bool, pub firma: Vec<u8>, pub desde: usize }
/// Guarda los archivos de un tar cuyo nombre empiece por algo.
struct Coge<'a> { prefijo: &'a str, v: Vec<(String, Vec<u8>)>, este: bool }
impl Recibe for Coge<'_> {
    fn entrada(&mut self, e: Entrada) -> Res<()> {
        self.este = e.ruta.starts_with(self.prefijo);
        if self.este {
            self.v.push((e.ruta, Vec::new()));
        }
        Ok(())
    }
    fn datos(&mut self, b: &[u8]) -> Res<()> {
        if let (true, Some(x)) = (self.este, self.v.last_mut()) {
            x.1.extend_from_slice(b);
        }
        Ok(())
    }
    fn fin(&mut self) -> Res<()> { Ok(()) }
}
/// Lo que hay en un miembro gzip con un tar dentro, y cuánto ocupa el miembro.
pub(crate) fn coge(b: &[u8], prefijo: &str) -> Res<(Vec<(String, Vec<u8>)>, usize)> {
    let (mut t, mut c) = (Tar::default(), Coge { prefijo, v: Vec::new(), este: false });
    let n = infla::gz(b, &mut |x| t.come(x, &mut c))?;
    t.cierra()?;
    Ok((c.v, n))
}
pub fn firma(b: &[u8]) -> Res<Firma> {
    let (v, desde) = coge(b, ".SIGN.")?;
    for (nombre, firma) in v {
        for (p, de_sha256) in [(".SIGN.RSA.", false), (".SIGN.RSA256.", true)] {
            if let Some(clave) = nombre.strip_prefix(p) {
                return Ok(Firma { clave: clave.into(), de_sha256, firma, desde });
            }
        }
    }
    Err(Error::Firma)
}
/// El texto del índice. Antes hay que haber comprobado la firma.
pub fn texto(b: &[u8], f: &Firma) -> Res<String> {
    let (mut v, _) = coge(b.get(f.desde..).ok_or(Error::Lectura)?, "APKINDEX")?;
    String::from_utf8(v.pop().ok_or(Error::Formato)?.1).map_err(|_| Error::Formato)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pieza<'a> {
    pub nombre: &'a str,
    pub version: &'a str,
    /// La suma de su ficha: 20 bytes si es SHA-1, 32 si es SHA-256.
    pub suma: Vec<u8>,
    pub tam: u64,
    pub necesita: &'a str,
    pub da: &'a str,
    pub licencia: &'a str,
    pub pagina: &'a str,
    pub prioridad: u32,
    /// De qué repositorio es: el que se le diga a `lee`.
    pub repo: u8,
}
pub fn lee<'a>(t: &'a str, repo: u8, o: &mut Vec<Pieza<'a>>) {
    for ficha in t.split("\n\n") {
        let mut p = Pieza { repo, ..Pieza::default() };
        for l in ficha.lines() {
            let Some((k, v)) = l.split_once(':') else { continue };
            match k {
                "P" => p.nombre = v,
                "V" => p.version = v,
                "S" => p.tam = v.parse().unwrap_or(0),
                "D" => p.necesita = v,
                "p" => p.da = v,
                "L" => p.licencia = v,
                "U" => p.pagina = v,
                "k" => p.prioridad = v.parse().unwrap_or(0),
                "C" => p.suma = v.strip_prefix("Q1").or(v.strip_prefix("Q2")).and_then(de_base64).unwrap_or_default(),
                _ => {}
            }
        }
        let bien = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"+-._~".contains(&c));
        if bien(p.nombre) && bien(p.version) && p.tam > 0 && matches!(p.suma.len(), 20 | 32) {
            o.push(p);
        }
    }
}
/// El nombre sin la versión que se le exige.
fn pelado(s: &str) -> &str { s.split(['<', '>', '=', '~']).next().unwrap_or(s) }
pub fn da<'a>(p: &Pieza<'a>) -> impl Iterator<Item = &'a str> + use<'a> {
    core::iter::once(p.nombre).chain(p.da.split_whitespace().map(pelado))
}
pub fn necesita<'a>(p: &Pieza<'a>) -> impl Iterator<Item = &'a str> + use<'a> {
    p.necesita.split_whitespace().filter(|d| !d.starts_with('!')).map(pelado)
}
/// Compara versiones de Alpine: 153.10.0-r0 es más nueva que 153.9.0-r2, 1.1.1w que 1.1.1v, y 2.0 que 2.0_rc1.
pub fn compara(a: &str, b: &str) -> Ordering {
    let num = |s: &str| s.bytes().filter(u8::is_ascii_digit).fold(0u64, |n, c| n.saturating_mul(10).saturating_add(u64::from(c - b'0')));
    let parte = |s: &str| -> (Vec<u64>, u8, Vec<(i32, u64)>, u64) {
        let (s, r) = s.rsplit_once("-r").unwrap_or((s, "0"));
        let mut t = s.split('~').next().unwrap_or("").split('_');
        let n = t.next().unwrap_or("");
        let letra = n.bytes().last().filter(u8::is_ascii_lowercase).unwrap_or(0);
        // lo que va detrás de _: las pruebas son anteriores a la versión, y los arreglos, posteriores
        let orden = ["alpha", "beta", "pre", "rc", "", "cvs", "svn", "git", "hg", "p"];
        let sufijos = t.map(|x| {
            let que = x.trim_end_matches(|c: char| c.is_ascii_digit());
            (orden.iter().position(|o| *o == que).map_or(0, |i| i as i32 - 4), num(x))
        });
        (n.split('.').map(num).collect(), letra, sufijos.collect(), num(r))
    };
    let (a, b) = (parte(a), parte(b));
    let largo = a.2.len().max(b.2.len());
    let en = |v: &[(i32, u64)], i: usize| v.get(i).copied().unwrap_or((0, 0));
    let sufijos = (0..largo).map(|i| en(&a.2, i).cmp(&en(&b.2, i))).find(|o| o.is_ne()).unwrap_or(Ordering::Equal);
    a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(sufijos).then(a.3.cmp(&b.3))
}
/// La versión del programa, sin el número de paquete de Alpine.
pub fn sin_revision(v: &str) -> &str { v.rsplit_once("-r").map_or(v, |x| x.0) }

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Cuáles hay que descargar, por su sitio en la lista.
    pub baja: Vec<usize>,
    /// Lo que quedará puesto y sale del índice: lo de `baja` y lo que ya estaba al día.
    pub queda: Vec<usize>,
}
/// `puestos`: nombre y versión de lo que lleva el paquete ahora. `sin`: lo que no se quiere aunque otros lo pidan, porque aquí no sirve
/// (en LibreOffice, el dibujo con la tarjeta gráfica y las piezas para otros escritorios).
pub fn plan(puestos: &[(String, String)], sin: &[String], piezas: &[Pieza]) -> Res<Plan> {
    let mut por_nombre: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, p) in piezas.iter().enumerate() {
        por_nombre.entry(p.nombre).or_insert(i);
    }
    let mut r = Plan::default();
    let mut hay: BTreeSet<&str> = BTreeSet::new();
    for n in sin {
        hay.insert(n);
        if let Some(i) = por_nombre.get(n.as_str()) {
            hay.extend(da(&piezas[*i]));
        }
    }
    for (n, v) in puestos {
        hay.insert(n);
        // uno que Alpine ya no tiene se queda como está
        if let Some(i) = por_nombre.get(n.as_str()) {
            hay.extend(da(&piezas[*i]));
            r.queda.push(*i);
            // nunca hacia atrás: una lista antigua también va bien firmada
            if compara(piezas[*i].version, v).is_gt() {
                r.baja.push(*i);
            }
        }
    }
    let mut k = 0;
    while k < r.queda.len() {
        for d in necesita(&piezas[r.queda[k]]) {
            if hay.contains(d) {
                continue;
            }
            // lo nuevo puede necesitar algo que antes no hacía falta
            let i = por_nombre.get(d).copied().or_else(|| {
                let dan = piezas.iter().enumerate().filter(|(_, p)| p.da.split_whitespace().any(|x| pelado(x) == d));
                dan.min_by_key(|(_, p)| (core::cmp::Reverse(p.prioridad), p.nombre.len())).map(|x| x.0)
            });
            let i = i.ok_or(Error::Falta)?;
            hay.extend(da(&piezas[i]));
            r.queda.push(i);
            r.baja.push(i);
        }
        k += 1;
    }
    Ok(r)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const T: &str = "C:Q1+NpOzWsLJKE6StTmKk0gjGuFwEs=\nP:firefox-esr\nV:153.10.0-r0\nS:100\nD:so:libz.so.1 so:libnueva.so.3 /bin/sh !malo\np:cmd:firefox-esr=153.10.0-r0\n\n\
        C:Q1+NpOzWsLJKE6StTmKk0gjGuFwEs=\nP:zlib\nV:1.4-r0\nS:5\np:so:libz.so.1=1.4\n\n\
        C:Q1+NpOzWsLJKE6StTmKk0gjGuFwEs=\nP:busybox-binsh\nV:1-r2\nS:1\np:/bin/sh cmd:sh=1-r2\n\n\
        C:Q1+NpOzWsLJKE6StTmKk0gjGuFwEs=\nP:nueva-otra\nV:3-r0\nS:9\np:so:libnueva.so.3=3\n\n\
        C:Q1+NpOzWsLJKE6StTmKk0gjGuFwEs=\nP:nueva\nV:3-r0\nS:9\nk:10\nD:zlib>=1.3\np:so:libnueva.so.3=3\n\n\
        C:Q1+NpOzWsLJKE6StTmKk0gjGuFwEs=\nP:../malo\nV:3-r0\nS:9\n";
    fn puestos(v: &[(&str, &str)]) -> Vec<(String, String)> { v.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect() }
    #[test]
    fn que_hay_que_bajar() {
        let mut p = Vec::new();
        lee(T, 1, &mut p);
        assert_eq!(p.len(), 5);
        let nombres = |v: &[usize]| v.iter().map(|i| p[*i].nombre).collect::<Vec<_>>();
        let r = plan(&puestos(&[("firefox-esr", "153.9.0-r0"), ("zlib", "1.4-r0"), ("busybox-binsh", "1-r1"), ("antigua", "7")]), &[], &p).unwrap();
        assert_eq!(nombres(&r.baja), ["firefox-esr", "busybox-binsh", "nueva"]);
        assert_eq!(nombres(&r.queda), ["firefox-esr", "zlib", "busybox-binsh", "nueva"]);
        let r = plan(&puestos(&[("zlib", "1.4-r0")]), &[], &p).unwrap();
        assert!(r.baja.is_empty());
        p.retain(|x| !x.nombre.starts_with("nueva"));
        assert_eq!(plan(&puestos(&[("firefox-esr", "153.10.0-r0")]), &[], &p), Err(Error::Falta));
    }
    #[test]
    fn versiones() {
        assert_eq!(compara("153.10.0-r0", "153.9.0-r2"), Ordering::Greater);
        assert_eq!(compara("153.9.0-r0", "153.9.0-r0"), Ordering::Equal);
        assert_eq!(compara("153.9.0-r1", "166.0-r0"), Ordering::Less);
        let sube = ["1.1.1u-r9", "1.1.1v-r3", "1.1.1w-r0", "2.0_alpha2-r0", "2.0_rc1-r5", "2.0_rc2-r0", "2.0-r0", "2.0-r1", "2.0_git20250101-r0", "2.0_p1-r0", "2.0.1-r0", "2.10-r0"];
        for (i, a) in sube.iter().enumerate() {
            for (j, b) in sube.iter().enumerate() {
                assert_eq!(compara(a, b), i.cmp(&j), "{a} {b}");
            }
        }
        assert_eq!(sin_revision("153.9.0-r12"), "153.9.0");
    }
    #[test]
    fn nunca_hacia_atras() {
        let t = "C:Q1AAAAAAAAAAAAAAAAAAAAAAAAAAA=\nP:firefox-esr\nV:153.8.0-r0\nS:9\n\nC:Q1AAAAAAAAAAAAAAAAAAAAAAAAAAA=\nP:zlib\nV:1.5-r0\nS:9\n\n";
        let mut p = Vec::new();
        lee(t, 0, &mut p);
        let r = plan(&puestos(&[("firefox-esr", "153.9.0-r0"), ("zlib", "1.4-r0")]), &[], &p).unwrap();
        assert_eq!((r.baja, r.queda), (vec![1], vec![0, 1]));
    }
}
