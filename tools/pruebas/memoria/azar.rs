//! Peticiones de páginas al azar contra un modelo simple (una lista de las que están dadas): nunca se da dos veces la misma, las
//! seguidas lo son de verdad y, si se dice que no hay sitio, es que no lo hay.
use ru_memoria::{palabras, Paginas};
struct Azar(u64);
impl Azar { fn n(&mut self, m: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 % m } }

#[test]
fn al_azar() {
    for semilla in 1..=60u64 {
        let mut r = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        // algunas pasan de los 4 GB, donde cambia de que lado se cogen
        let tope = if semilla % 10 == 0 { (1 << 20) - 2000 + r.n(4000) as usize } else { 300 + r.n(6000) as usize };
        let mut m = vec![0u64; palabras(tope)];
        let mut p = Paginas::nuevas(&mut m, tope);
        let mut libre = vec![false; tope];
        let principio = tope.saturating_sub(6300);
        for i in principio..tope {
            if r.n(20) != 0 { assert!(p.suelta(i)); libre[i] = true; }
        }
        let mut mias: Vec<usize> = vec![];
        for paso in 0..4000 {
            let sitio = format!("semilla {semilla} paso {paso}");
            match r.n(if paso / 500 % 2 == 0 { 6 } else { 14 }) {
                0..=3 => match p.pide() {
                    Some(a) => { assert!(std::mem::replace(&mut libre[a], false), "{sitio}: {a}"); mias.push(a); }
                    None => assert_eq!(p.libres(), 0, "{sitio}"),
                },
                4 | 5 => {
                    let (n, al) = (1 + r.n(40) as usize, [1, 1, 2, 3, 8, 16, 512][r.n(7) as usize]);
                    let lim = if r.n(3) == 0 { principio + r.n((tope - principio) as u64 + 500) as usize + 1 } else { usize::MAX };
                    // sin limite, una negativa se recuerda un rato; con el, siempre se mira
                    match p.pide_seguidas(n, lim, al).or_else(|| p.pide_seguidas(n, lim.min(tope - 1), al)) {
                        Some(a) => {
                            assert!(a >= 256 && a % al == 0 && a + n <= lim && libre[a..a + n].iter().all(|x| *x), "{sitio}: {n} en {a}");
                            libre[a..a + n].fill(false);
                            mias.extend(a..a + n);
                        }
                        None => {
                            let hasta = lim.min(tope - 1);
                            let hay = (256.max(principio)..hasta).find(|a| a % al == 0 && a + n <= hasta && libre[*a..a + n].iter().all(|x| *x));
                            assert_eq!(hay, None, "{sitio}: {n} por debajo de {lim}, multiplo de {al}");
                        }
                    }
                }
                _ => {
                    // alguna ya libre o que no existe, para ver que no pasa nada
                    let q = if mias.is_empty() || r.n(50) == 0 { principio + r.n((tope - principio) as u64 + 50) as usize } else { let k = r.n(mias.len() as u64) as usize; mias.swap_remove(k) };
                    assert_eq!(p.suelta(q), q < tope && !libre[q], "{sitio}");
                    if q < tope { libre[q] = true; mias.retain(|x| *x != q); }
                }
            }
            if paso % 97 == 0 { assert!(p.repasa(), "{sitio}"); }
        }
        assert_eq!(p.libres(), libre.iter().filter(|x| **x).count());
    }
}
