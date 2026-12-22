//! Un bloque LZ4: el que lee `kernel/polen/fs.c`. Comprime como `tools/polen/mkzpk.c`: busca bien, sin prisa.
use alloc::vec;
use alloc::vec::Vec;

/// Cuántos sitios parecidos se miran antes de quedarse con el mejor.
const PASOS: usize = 32;
pub struct Compresor { cabeza: Vec<i32>, antes: Vec<i32> }
impl Default for Compresor {
    fn default() -> Self { Compresor { cabeza: vec![-1; 1 << 16], antes: Vec::new() } }
}
#[inline(always)]
fn cuatro(s: &[u8], i: usize) -> u32 { s.get(i..i + 4).map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])) }
fn iguales(s: &[u8], a: usize, b: usize, tope: usize) -> usize {
    let (x, y) = (&s[a..a + tope], &s[b..b + tope]);
    let mut n = 0;
    for (p, q) in x.as_chunks::<8>().0.iter().zip(y.as_chunks::<8>().0) {
        let d = u64::from_le_bytes(*p) ^ u64::from_le_bytes(*q);
        if d != 0 {
            return n + (d.trailing_zeros() >> 3) as usize;
        }
        n += 8;
    }
    while n < tope && x[n] == y[n] {
        n += 1;
    }
    n
}
fn largo(o: &mut Vec<u8>, mut l: usize) {
    while l >= 255 {
        o.push(255);
        l -= 255;
    }
    o.push(l as u8);
}
impl Compresor {
    /// Deja en `o` el bloque de `s` comprimido.
    pub fn comprime(&mut self, s: &[u8], o: &mut Vec<u8>) {
        o.clear();
        self.cabeza.fill(-1);
        self.antes.clear();
        self.antes.resize(s.len(), -1);
        let (n, mut a, mut i) = (s.len(), 0, 0);
        let mut puestos = 0;
        while i + 12 < n {
            let (mut l, mut d) = self.mejor(s, i, &mut puestos);
            if l < 4 {
                i += 1;
                continue;
            }
            // si un paso más allá hay uno bastante mejor, se deja pasar esta letra
            while i + 13 < n {
                let (l2, d2) = self.mejor(s, i + 1, &mut puestos);
                if l2 <= l + 1 {
                    break;
                }
                (i, l, d) = (i + 1, l2, d2);
            }
            let (lit, m) = (i - a, l - 4);
            o.push((lit.min(15) << 4 | m.min(15)) as u8);
            if lit >= 15 {
                largo(o, lit - 15);
            }
            o.extend_from_slice(&s[a..i]);
            o.extend_from_slice(&(d as u16).to_le_bytes());
            if m >= 15 {
                largo(o, m - 15);
            }
            i += l;
            a = i;
        }
        let lit = n - a;
        o.push((lit.min(15) << 4) as u8);
        if lit >= 15 {
            largo(o, lit - 15);
        }
        o.extend_from_slice(&s[a..]);
    }
    /// Lo más largo que ya ha salido antes igual que lo que hay en `i`: cuánto y a qué distancia.
    fn mejor(&mut self, s: &[u8], i: usize, puestos: &mut usize) -> (usize, usize) {
        let casa = |p| (cuatro(s, p).wrapping_mul(2654435761) >> 16) as usize;
        while *puestos < i {
            let h = casa(*puestos);
            self.antes[*puestos] = self.cabeza[h];
            self.cabeza[h] = *puestos as i32;
            *puestos += 1;
        }
        let (tope, mut l, mut d) = (s.len() - 5 - i, 0, 0);
        let mut c = self.cabeza[casa(i)];
        for _ in 0..PASOS {
            if c < 0 || i - c as usize > 65535 {
                break;
            }
            let p = c as usize;
            if l < tope && s[p + l] == s[i + l] {
                let k = iguales(s, p, i, tope);
                if k > l {
                    (l, d) = (k, i - p);
                }
            }
            c = self.antes[p];
        }
        (l, d)
    }
}
/// Descomprime `s` en `o`; dice cuánto ha salido, o nada si está dañado.
pub fn expande(s: &[u8], o: &mut [u8]) -> Option<usize> {
    let (mut p, mut n) = (0, 0);
    let mas = |p: &mut usize, mut l: usize| {
        if l == 15 {
            loop {
                let b = *s.get(*p)?;
                *p += 1;
                l += b as usize;
                if b != 255 {
                    break;
                }
            }
        }
        Some(l)
    };
    while p < s.len() {
        let t = s[p] as usize;
        p += 1;
        let l = mas(&mut p, t >> 4)?;
        o.get_mut(n..n + l)?.copy_from_slice(s.get(p..p + l)?);
        (p, n) = (p + l, n + l);
        if p >= s.len() {
            break;
        }
        let d = u16::from_le_bytes([s[p], *s.get(p + 1)?]) as usize;
        p += 2;
        let l = mas(&mut p, t & 15)? + 4;
        if d == 0 || d > n || n + l > o.len() {
            return None;
        }
        for i in n..n + l {
            o[i] = o[i - d];
        }
        n += l;
    }
    Some(n)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn ida_y_vuelta() {
        let mut c = Compresor::default();
        let (mut o, mut x) = (Vec::new(), 1u32);
        let mut azar = || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x };
        let ruido: Vec<u8> = (0..50_000).map(|_| azar() as u8).collect();
        let texto: Vec<u8> = b"una frase que se repite, ".iter().copied().cycle().take(131072).collect();
        let mezcla: Vec<u8> = (0..131072usize).map(|i| if i / 300 % 3 == 0 { ruido[i % 50_000] } else { (i / 7 % 40) as u8 }).collect();
        for d in [&[][..], b"a", b"abcdabcdabcd", &[0; 13], &[0; 131072], &ruido, &texto, &mezcla] {
            c.comprime(d, &mut o);
            let mut v = vec![0; d.len()];
            assert_eq!(expande(&o, &mut v), Some(d.len()));
            assert_eq!(v, d);
            assert!(o.len() <= d.len() + d.len() / 200 + 16);
        }
        assert!(o.len() < 131072 / 2);
        // estropeado no se sale de su sitio
        for i in 0..o.len().min(3000) {
            let mut m = o.clone();
            m[i] ^= 0xA5;
            let _ = expande(&m, &mut vec![0; 131072]);
        }
    }
}
