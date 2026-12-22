//! El archivo del llavero. El PIN abre un sobre con la llave de verdad (32 bytes al azar), y esa llave cifra y firma las fichas: así, cambiar el PIN
//! es cambiar el sobre. Todo lo que hay va firmado: un archivo tocado o cortado no se abre a medias.
//!
//!   0 «RULLAVE1»   8 log2 N, r, p, 0   12 sal (16)   28 único del sobre (12)   40 la llave cifrada (32)   72 firma del sobre (32)
//!   104 único de los datos (12)   116 cuánto miden (4)   120 los datos cifrados, y la firma de todo (32)
use crate::cifra::{chacha20, hmac, iguales, olvida, scrypt, Hmac};
use crate::fichas::Ficha;
use alloc::string::String;
use alloc::vec::Vec;

const MARCA: &[u8; 8] = b"RULLAVE1";
const SOBRE: usize = 104;
/// 64 MB de memoria y dos pasadas: medio segundo por cada PIN en un portátil.
pub const COSTE: (u8, u8, u8) = (16, 8, 2);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error { /** no es un llavero, o está estropeado */ Roto, /** el PIN no es el suyo */ Pin }
pub struct Caja { pub fichas: Vec<Ficha>, llave: [u8; 32], sobre: [u8; SOBRE] }
impl Drop for Caja { fn drop(&mut self) { olvida(&mut self.llave); for f in &mut self.fichas { olvida(&mut core::mem::take(&mut f.clave).into_bytes()); } } }
type Azar<'a> = &'a mut dyn FnMut(&mut [u8]);

fn envuelve(llave: &[u8; 32], pin: &str, coste: (u8, u8, u8), azar: Azar) -> [u8; SOBRE] {
    let mut s = [0; SOBRE];
    s[..8].copy_from_slice(MARCA);
    (s[8], s[9], s[10]) = coste;
    azar(&mut s[12..40]);
    s[40..72].copy_from_slice(llave);
    let mut d = [0; 64];
    scrypt(pin.as_bytes(), &s[12..28], coste.0 as u32, coste.1 as usize, coste.2 as usize, &mut d);
    let (k, firma) = d.split_at(32);
    let unico = s[28..40].try_into().unwrap_or([0; 12]);
    chacha20(k.try_into().unwrap_or(&[0; 32]), &unico, 0, &mut s[40..72]);
    let m = hmac(firma, &s[..72]);
    s[72..].copy_from_slice(&m);
    olvida(&mut d);
    s
}
fn desenvuelve(s: &[u8], pin: &str) -> Result<[u8; 32], Error> {
    // que un archivo hecho a mala idea no pida toda la memoria
    if s.len() < SOBRE || &s[..8] != MARCA || !(10..=20).contains(&s[8]) || !(1..=16).contains(&s[9]) || !(1..=8).contains(&s[10]) { return Err(Error::Roto); }
    let mut d = [0; 64];
    scrypt(pin.as_bytes(), &s[12..28], s[8] as u32, s[9] as usize, s[10] as usize, &mut d);
    let bien = iguales(&hmac(&d[32..], &s[..72]), &s[72..SOBRE]);
    let mut l = [0; 32];
    if bien {
        l.copy_from_slice(&s[40..72]);
        let (k, unico) = (d[..32].try_into().unwrap_or([0; 32]), s[28..40].try_into().unwrap_or([0; 12]));
        chacha20(&k, &unico, 0, &mut l);
    }
    olvida(&mut d);
    if bien { Ok(l) } else { Err(Error::Pin) }
}
impl Caja {
    pub fn nueva(pin: &str, coste: (u8, u8, u8), azar: Azar) -> Caja {
        let mut llave = [0; 32];
        azar(&mut llave);
        Caja { fichas: Vec::new(), llave, sobre: envuelve(&llave, pin, coste, azar) }
    }
    pub fn abre(b: &[u8], pin: &str) -> Result<Caja, Error> {
        if b.len() < SOBRE + 16 + 32 || &b[..8] != MARCA { return Err(Error::Roto); }
        let n = u32::from_le_bytes(b[116..120].try_into().unwrap_or([0; 4])) as usize;
        if b.len() != 120 + n + 32 { return Err(Error::Roto); }
        let llave = desenvuelve(b, pin)?;
        if !iguales(&Hmac::nuevo(&hmac(&llave, b"firma")).mas(&b[..120 + n]).fin(), &b[120 + n..]) { return Err(Error::Roto); }
        let mut d = b[120..120 + n].to_vec();
        chacha20(&hmac(&llave, b"cifra"), &b[104..116].try_into().unwrap_or([0; 12]), 0, &mut d);
        let fichas = core::str::from_utf8(&d).ok().map(|t| t.lines().filter_map(Ficha::de_linea).collect());
        olvida(&mut d);
        let sobre = b[..SOBRE].try_into().map_err(|_| Error::Roto)?;
        Ok(Caja { fichas: fichas.ok_or(Error::Roto)?, llave, sobre })
    }
    /// El archivo, cifrado con un número único cada vez.
    pub fn cierra(&self, azar: Azar) -> Vec<u8> {
        let mut t = String::with_capacity(self.fichas.iter().map(|f| f.nombre.len() + f.web.len() + f.usuario.len() + f.clave.len() + f.notas.len() + 256).sum::<usize>() * 2);
        for f in &self.fichas { f.linea(&mut t); }
        let mut unico = [0; 12];
        azar(&mut unico);
        let mut d = t.into_bytes();
        chacha20(&hmac(&self.llave, b"cifra"), &unico, 0, &mut d);
        let mut o = Vec::with_capacity(152 + d.len());
        o.extend_from_slice(&self.sobre);
        o.extend_from_slice(&unico);
        o.extend_from_slice(&(d.len() as u32).to_le_bytes());
        o.extend_from_slice(&d);
        let m = Hmac::nuevo(&hmac(&self.llave, b"firma")).mas(&o).fin();
        o.extend_from_slice(&m);
        o
    }
    pub fn cambia_pin(&mut self, pin: &str, coste: (u8, u8, u8), azar: Azar) { self.sobre = envuelve(&self.llave, pin, coste, azar); }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::fichas::pruebas::f;
    const POCO: (u8, u8, u8) = (10, 1, 1);
    fn azar() -> impl FnMut(&mut [u8]) { let mut s = 99u64; move |b: &mut [u8]| for b in b { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); *b = (s >> 40) as u8; } }
    #[test]
    fn se_cierra_y_solo_se_abre_con_su_pin() {
        let mut a = azar();
        let mut c = Caja::nueva("4321", POCO, &mut a);
        c.fichas = alloc::vec![f("https://a.com", "yo", "secretísima", 5), f("b.com", "tú", "otra", 6)];
        let (x, y) = (c.cierra(&mut a), c.cierra(&mut a));
        assert_ne!(x, y);
        assert!(!x.windows(6).any(|w| w == b"secret" || w == b"a.com\t"));
        assert_eq!(Caja::abre(&x, "4321").unwrap().fichas, c.fichas);
        assert_eq!(Caja::abre(&x, "4322").err(), Some(Error::Pin));
        c.cambia_pin("0000", POCO, &mut a);
        let z = c.cierra(&mut a);
        assert_eq!((Caja::abre(&z, "4321").err(), Caja::abre(&z, "0000").unwrap().fichas.len()), (Some(Error::Pin), 2));
        // vacío también
        assert!(Caja::abre(&Caja::nueva("1111", POCO, &mut a).cierra(&mut a), "1111").unwrap().fichas.is_empty());
    }
    #[test]
    fn tocado_o_cortado_no_se_abre() {
        let mut a = azar();
        let mut c = Caja::nueva("4321", POCO, &mut a);
        c.fichas = alloc::vec![f("a.com", "yo", "x", 5)];
        let x = c.cierra(&mut a);
        for i in 0..x.len() { if i == 8 || i == 9 || i == 10 { continue; } let mut y = x.clone(); y[i] ^= 1; assert!(Caja::abre(&y, "4321").is_err(), "{i}"); }
        for n in [0, 7, 103, 150, x.len() - 1] { assert_eq!(Caja::abre(&x[..n], "4321").err(), Some(Error::Roto)); }
        let mut y = x.clone();
        y[8] = 40;
        assert_eq!(Caja::abre(&y, "4321").err(), Some(Error::Roto));
    }
}
