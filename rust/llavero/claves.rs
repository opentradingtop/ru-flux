//! Hacer contraseñas buenas, y decir cuánto aguanta una.
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Receta { pub largo: usize, pub mayus: bool, pub cifras: bool, pub signos: bool, /** sin las que se confunden (l, 1, I, O, 0) y en grupos de cuatro */ pub comoda: bool }
impl Default for Receta { fn default() -> Self { Receta { largo: 20, mayus: true, cifras: true, signos: true, comoda: false } } }
/// Un número de 0 a n-1 sin que salga uno más que otro.
fn dado(n: usize, azar: &mut dyn FnMut(&mut [u8])) -> usize {
    let n = n as u32;
    let tope = u32::MAX - u32::MAX % n;
    loop { let mut b = [0; 4]; azar(&mut b); let v = u32::from_le_bytes(b); if v < tope { return (v % n) as usize; } }
}
pub fn genera(r: Receta, azar: &mut dyn FnMut(&mut [u8])) -> String {
    let limpia = |s: &'static str| -> Vec<char> { s.chars().filter(|c| !r.comoda || !"l1IO0o".contains(*c)).collect() };
    let mut t = alloc::vec![limpia("abcdefghijklmnopqrstuvwxyz")];
    if r.mayus { t.push(limpia("ABCDEFGHIJKLMNOPQRSTUVWXYZ")); }
    if r.cifras { t.push(limpia("0123456789")); }
    if r.signos { t.push(limpia("!#$%&*+-./:=?@_")); }
    let todas: Vec<char> = t.concat();
    let largo = r.largo.clamp(t.len(), 128);
    // al menos una de cada, y luego se barajan
    let mut c: Vec<char> = t.iter().map(|g| g[dado(g.len(), azar)]).collect();
    while c.len() < largo { c.push(todas[dado(todas.len(), azar)]); }
    for i in (1..c.len()).rev() { c.swap(i, dado(i + 1, azar)); }
    let mut o = String::new();
    for (i, c) in c.into_iter().enumerate() { if r.comoda && i > 0 && i % 4 == 0 { o.push('-'); } o.push(c); }
    o
}
/// Lo que primero prueba cualquiera.
const TOPICAS: [&str; 34] = ["password", "contrasena", "qwerty", "asdf", "zxcv", "admin", "hola", "amor", "teamo", "iloveyou", "welcome", "letmein", "dragon", "monkey", "football", "futbol", "barcelona", "madrid", "princesa", "estrella", "sunshine", "master", "clave", "secreto", "usuario", "login", "abc", "pass", "mama", "papa", "jesus", "daniel", "carlos", "maria"];
/// Los bits que tendría que adivinar quien pruebe con cabeza: 45 ya cuesta, 70 es buena.
pub fn fuerza(c: &str) -> u32 {
    let l = crate::llano::llano(c).replace('@', "a").replace('0', "o").replace('3', "e").replace('$', "s").replace('ñ', "n");
    let mut n = c.chars().count() as f32;
    for t in TOPICAS { if l.contains(t) { n -= t.len() as f32 - 1.5; } }
    // las que siguen a la anterior (1234, abcd, aaaa) casi no cuentan
    let v: Vec<i32> = c.chars().map(|c| c as i32).collect();
    let mut antes = 99;
    for w in v.windows(2) { let d = w[1] - w[0]; if d.abs() <= 1 && (d == antes || antes == 99) { n -= 0.75; } antes = d; }
    // un año
    if v.windows(4).any(|w| w.iter().all(|c| (48..58).contains(c)) && ((w[0] == 49 && w[1] == 57) || (w[0] == 50 && w[1] == 48))) { n -= 2.0; }
    let clase = |f: fn(&char) -> bool, k: u32| if c.chars().any(|x| f(&x)) { k } else { 0 };
    let k = clase(|c| c.is_lowercase(), 26) + clase(|c| c.is_uppercase(), 26) + clase(|c| c.is_ascii_digit(), 10) + clase(|c| !c.is_alphanumeric(), 20);
    // las distintas que hay de verdad también ponen un tope
    let mut d = v.clone();
    d.sort_unstable();
    d.dedup();
    let por = [0.0, 3.3, 4.7, 5.2, 5.7, 6.0, 6.4][match k { 0 => 0, 1..=10 => 1, 11..=26 => 2, 27..=36 => 3, 37..=52 => 4, 53..=62 => 5, _ => 6 }];
    ((n.max(0.0) * por).min(d.len() as f32 * 9.0)) as u32
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn azar() -> impl FnMut(&mut [u8]) { let mut s = 7u64; move |b: &mut [u8]| for b in b { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); *b = (s >> 40) as u8; } }
    #[test]
    fn salen_como_se_piden() {
        let mut a = azar();
        for largo in [4, 8, 20, 64] {
            for q in 0..16 {
                let r = Receta { largo, mayus: q & 1 != 0, cifras: q & 2 != 0, signos: q & 4 != 0, comoda: q & 8 != 0 };
                let c = genera(r, &mut a);
                assert_eq!(c.chars().filter(|c| !r.comoda || r.signos || *c != '-').count(), if r.comoda && r.signos { largo + (largo - 1) / 4 } else { largo }, "{c}");
                assert_eq!((c.contains(|c: char| c.is_ascii_uppercase()), c.contains(|c: char| c.is_ascii_digit())), (r.mayus, r.cifras), "{c}");
                assert!(!r.comoda || !c.contains(['l', '1', 'I', 'O', '0', 'o']));
            }
        }
        // todas salen más o menos las mismas veces
        let mut n = [0; 10];
        for _ in 0..10000 { n[dado(10, &mut a)] += 1; }
        assert!(n.iter().all(|&n| (850..1150).contains(&n)), "{n:?}");
    }
    #[test]
    fn se_sabe_cual_aguanta() {
        for c in ["1234", "12345678", "password1", "Contraseña2024", "qwerty123", "aaaaaaaaaaaaaaaa", "abc123", "Barcelona1", ""] { assert!(fuerza(c) < 45, "{c}: {}", fuerza(c)); }
        for c in ["Tr3nHx!9kQz2Lm", "caballo-grapa-pila-verde", "k7Gh-pQ2m-Zt9x-Rw4n"] { assert!(fuerza(c) >= 70, "{c}: {}", fuerza(c)); }
    }
}
