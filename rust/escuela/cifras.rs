//! Cifras: llegar a un número con unas fichas, sumando, restando, multiplicando y dividiendo; cada ficha se usa una vez.
//! El número se saca haciendo cuentas al azar con las mismas fichas, así que siempre se puede; esas cuentas son la solución que se enseña.
use crate::Azar;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub struct Reto { pub fichas: Vec<i64>, pub meta: i64, pub solucion: Vec<(i64, char, i64, i64)> }
/// Solo valen los resultados enteros y mayores que cero.
pub fn opera(a: i64, op: char, b: i64) -> Option<i64> {
    match op { '+' => Some(a + b), '-' if a > b => Some(a - b), '×' => a.checked_mul(b), ':' if b != 0 && a % b == 0 => Some(a / b), _ => None }
}
pub fn nuevo(edad: u32, nivel: u32, r: &mut Azar) -> Reto {
    let k = edad + nivel;
    let (n, grandes, de, a): (usize, usize, i64, i64) = match k { 0..=9 => (4, 0, 10, 50), 10 | 11 => (5, 1, 30, 200), 12 | 13 => (6, 1, 101, 500), _ => (6, 2, 101, 999) };
    loop {
        let mut f: Vec<i64> = (0..n).map(|i| if i < grandes { *r.elige(&[25, 50, 75, 100]) } else { r.entre(1, 10) }).collect();
        r.baraja(&mut f);
        let mut v = f.clone();
        let mut s = Vec::new();
        // se usan casi todas las fichas
        for _ in 0..(n - 1 - r.n(2)) {
            let i = r.n(v.len());
            let x = v.swap_remove(i);
            let j = r.n(v.len());
            let y = v.swap_remove(j);
            let (x, y) = (x.max(y), x.min(y));
            let op = *r.elige(if k < 10 { &['+', '-', '+', '×'][..] } else { &['+', '-', '×', '×', ':'][..] });
            let op = if opera(x, op, y).is_none() || (y == 1 && matches!(op, '×' | ':')) { '+' } else { op };
            let z = opera(x, op, y).unwrap_or(x + y);
            s.push((x, op, y, z));
            // la última cuenta tiene que contar: la meta es su resultado
            v.push(z);
        }
        let meta = s.last().map_or(0, |x| x.3);
        // que las cuentas lleven unas a otras y que no salga sin hacer nada
        if (de..=a).contains(&meta) && !f.contains(&meta) && s.len() >= 2 { let s = las_que_sirven(&s); if s.len() >= 2 { return Reto { fichas: f, meta, solucion: s }; } }
    }
}
/// Quita las cuentas cuyo resultado no se usa después.
fn las_que_sirven(s: &[(i64, char, i64, i64)]) -> Vec<(i64, char, i64, i64)> {
    let mut hacen_falta: Vec<i64> = s.last().map(|x| x.3).into_iter().collect();
    let mut v = Vec::new();
    for c in s.iter().rev() { if let Some(i) = hacen_falta.iter().position(|x| *x == c.3) { hacen_falta.swap_remove(i); hacen_falta.push(c.0); hacen_falta.push(c.2); v.push(*c); } }
    v.reverse();
    v
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn siempre_se_puede() {
        let mut r = Azar::nuevo(4);
        for e in 8..=14 { for nivel in 0..3 { for _ in 0..200 {
            let q = nuevo(e, nivel, &mut r);
            let mut v = q.fichas.clone();
            for (a, op, b, c) in &q.solucion {
                for x in [a, b] { let i = v.iter().position(|y| y == x).unwrap_or_else(|| panic!("{q:?}: no hay {x}")); v.swap_remove(i); }
                assert_eq!(opera(*a, *op, *b), Some(*c), "{q:?}");
                v.push(*c);
            }
            assert_eq!(q.solucion.last().unwrap().3, q.meta);
        } } }
        assert_eq!((opera(3, '-', 3), opera(7, ':', 2), opera(8, ':', 2)), (None, None, Some(4)));
    }
}
