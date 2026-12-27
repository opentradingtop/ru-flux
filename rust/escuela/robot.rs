//! El robot: se le escribe un programa con bloques (avanza, gira, repite, mientras haya camino) y tiene que coger las estrellas y llegar a la meta.
//! Cada nivel trae una solución, y las pruebas comprueban que vale y que en los de repetir no basta con ir paso a paso.
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bloque { Avanza, Izquierda, Derecha, /** tantas veces lo de dentro */ Repite(u8), /** mientras no haya un muro delante */ Mientras, /** acaba el último que se abrió */ Fin }
use Bloque::*;
pub struct Nivel { pub mapa: &'static [&'static str], /** cuántos bloques se pueden usar; Fin no cuenta */ pub limite: usize, /** los que se enseñan: 0 solo pasos, 1 también repite, 2 también mientras */ pub bloques: u8, /** qué se aprende, en cada idioma */ pub dice: [&'static str; 3], solucion: &'static str }
const fn n(mapa: &'static [&'static str], limite: usize, bloques: u8, solucion: &'static str, es: &'static str, en: &'static str, de: &'static str) -> Nivel { Nivel { mapa, limite, bloques, dice: [es, en, de], solucion } }
/// `>` `<` `^` `v`: el robot y hacia dónde mira; `*`: estrella; `M`: meta; `#`: muro.
pub const NIVELES: &[Nivel] = &[
    n(&[">..M"], 3, 0, "AAA", "Pulsa «Avanza» tres veces y luego «En marcha».", "Press \"Forward\" three times and then \"Go\".", "Drücke dreimal »Vorwärts« und dann »Los«."),
    n(&[">..", "##.", "##M"], 5, 0, "AADAA", "Girar no mueve de casilla: solo cambia hacia dónde mira.", "Turning does not move: it only changes where it looks.", "Beim Drehen bleibt er im selben Feld: Es ändert nur, wohin er schaut."),
    n(&["*..M", ".###", "^###"], 6, 0, "AADAAA", "Hay que coger la estrella antes de llegar.", "Collect the star before you arrive.", "Erst den Stern holen, dann ankommen."),
    n(&["*.*", ".#.", ">.M"], 9, 0, "IAADAADAA", "El camino corto no vale: faltarían las estrellas.", "The short way will not do: the stars would be missing.", "Der kurze Weg gilt nicht: Dann fehlen die Sterne."),
    n(&[">.#M", "#.#.", "#..."], 10, 0, "ADAAIAAIAA", "Piensa hacia dónde mira el robot en cada momento.", "Think about where the robot is looking at each moment.", "Überlege in jedem Moment, wohin der Roboter schaut."),
    n(&[">.......M"], 2, 1, "8[A]", "Con dos bloques: repite 8 veces avanzar.", "With two blocks: repeat forward 8 times.", "Mit zwei Blöcken: 8-mal vorwärts wiederholen."),
    n(&[">.###", "#..##", "##..#", "###..", "####M"], 5, 1, "4[ADAI]", "Mira qué trozo del camino es siempre igual.", "Look for the part of the path that is always the same.", "Schau, welches Stück des Weges immer gleich ist."),
    n(&[">..*", ".##.", ".##.", "*..*"], 5, 1, "3[AAAD]", "Un lado y girar, un lado y girar...", "One side and turn, one side and turn...", "Eine Seite und drehen, eine Seite und drehen..."),
    n(&[">...*", ".###.", ".###.", ".###.", "*...*"], 4, 1, "3[4[A]D]", "Se puede poner un repite dentro de otro.", "You can put a repeat inside another.", "Man kann eine Wiederholung in eine andere setzen."),
    n(&[">..####", "##.####", "##...##", "####.##", "####...", "######.", "######M"], 7, 1, "3[AADAAI]", "Los escalones ahora son de dos.", "The steps are two squares long now.", "Die Stufen sind jetzt zwei Felder lang."),
    n(&[">......", "######.", "######.", "######M"], 5, 2, "W[A]DW[A]", "«Mientras haya camino» avanza hasta el muro sin contar.", "\"While the way is clear\" goes to the wall without counting.", "»Solange der Weg frei ist« geht bis zur Wand, ohne zu zählen."),
    n(&[">....*", ".####.", ".####.", "*....*"], 4, 2, "3[W[A]D]", "Los lados no miden lo mismo: contar no sirve.", "The sides are not the same length: counting will not help.", "Die Seiten sind nicht gleich lang: Zählen hilft nicht."),
    n(&[">...####", "###.####", "###...##", "#####.##", "#####.##", "#####..M"], 7, 2, "3[W[A]DW[A]I]", "Escalones desiguales.", "Uneven steps.", "Ungleiche Stufen."),
    n(&[">......", "######.", "*....#.", ".###.#.", ".#M..#.", ".#####.", "*.....*"], 4, 2, "7[W[A]D]", "Una espiral entera con cuatro bloques.", "A whole spiral with four blocks.", "Eine ganze Spirale mit vier Blöcken."),
    n(&[">***", "****", "****", "****"], 11, 2, "2[W[A]DADW[A]IAI]", "Recógelas todas, como quien siega un campo.", "Collect them all, like mowing a field.", "Sammle alle ein, wie beim Mähen eines Feldes."),
];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Robot { pub x: i32, pub y: i32, /** 0 arriba, 1 derecha, 2 abajo, 3 izquierda */ pub mira: u8 }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Acaba { Llega, Choca, NoLlega, /** da vueltas sin fin */ Eterno, /** falta un cierre o sobra */ MalEscrito }
/// Un momento del recorrido: dónde está y qué bloque se está haciendo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cuadro { pub robot: Robot, pub bloque: usize, pub coge: bool }
impl Nivel {
    pub fn casilla(&self, x: i32, y: i32) -> u8 { if x < 0 || y < 0 { return b'#'; } self.mapa.get(y as usize).and_then(|f| f.as_bytes().get(x as usize)).copied().unwrap_or(b'#') }
    pub fn ancho(&self) -> i32 { self.mapa[0].len() as i32 }
    pub fn alto(&self) -> i32 { self.mapa.len() as i32 }
    pub fn sale(&self) -> Robot {
        for y in 0..self.alto() { for x in 0..self.ancho() { if let Some(mira) = b"^>v<".iter().position(|&c| c == self.casilla(x, y)) { return Robot { x, y, mira: mira as u8 }; } } }
        Robot { x: 0, y: 0, mira: 1 }
    }
    pub fn estrellas(&self) -> usize { self.mapa.iter().map(|f| f.bytes().filter(|&c| c == b'*').count()).sum() }
    fn meta(&self) -> bool { self.mapa.iter().any(|f| f.contains('M')) }
}
pub fn cuantos(p: &[Bloque]) -> usize { p.iter().filter(|b| **b != Fin).count() }
/// Hace el programa entero y devuelve el recorrido y cómo acaba.
pub fn corre(nv: &Nivel, p: &[Bloque]) -> (Vec<Cuadro>, Acaba) {
    // la pareja de cada bloque que abre y cierra
    let mut pareja = alloc::vec![0usize; p.len()];
    let mut abiertos = Vec::new();
    for (i, b) in p.iter().enumerate() { match b { Repite(_) | Mientras => abiertos.push(i), Fin => { let Some(a) = abiertos.pop() else { return (Vec::new(), Acaba::MalEscrito) }; pareja[a] = i; pareja[i] = a; } _ => {} } }
    if !abiertos.is_empty() { return (Vec::new(), Acaba::MalEscrito); }
    let paso = |r: Robot| { let (dx, dy) = [(0, -1), (1, 0), (0, 1), (-1, 0)][r.mira as usize & 3]; (r.x + dx, r.y + dy) };
    let libre = |r: Robot| { let (x, y) = paso(r); nv.casilla(x, y) != b'#' };
    let mut r = nv.sale();
    let mut quedan: Vec<(i32, i32)> = (0..nv.alto()).flat_map(|y| (0..nv.ancho()).map(move |x| (x, y))).filter(|&(x, y)| nv.casilla(x, y) == b'*').collect();
    let mut t = alloc::vec![Cuadro { robot: r, bloque: usize::MAX, coge: false }];
    let mut cuentas: Vec<(usize, u8)> = Vec::new();
    let (mut i, mut dados) = (0, 0);
    let listo = |r: Robot, q: &Vec<(i32, i32)>| q.is_empty() && (!nv.meta() || nv.casilla(r.x, r.y) == b'M');
    while i < p.len() {
        dados += 1;
        if dados > 4000 || t.len() > 600 { return (t, Acaba::Eterno); }
        match p[i] {
            Avanza => {
                if !libre(r) { t.push(Cuadro { robot: r, bloque: i, coge: false }); return (t, Acaba::Choca); }
                (r.x, r.y) = paso(r);
                let antes = quedan.len();
                quedan.retain(|q| *q != (r.x, r.y));
                t.push(Cuadro { robot: r, bloque: i, coge: quedan.len() < antes });
                if listo(r, &quedan) { return (t, Acaba::Llega); }
            }
            Izquierda => { r.mira = (r.mira + 3) % 4; t.push(Cuadro { robot: r, bloque: i, coge: false }); }
            Derecha => { r.mira = (r.mira + 1) % 4; t.push(Cuadro { robot: r, bloque: i, coge: false }); }
            Repite(n) => if n == 0 { i = pareja[i]; } else { cuentas.push((i, n)); },
            Mientras => if !libre(r) { i = pareja[i]; },
            Fin => { let a = pareja[i]; if p[a] == Mientras { i = a; continue; } if let Some(c) = cuentas.last_mut() { c.1 -= 1; if c.1 > 0 { i = a + 1; continue; } cuentas.pop(); } }
        }
        i += 1;
    }
    (t, Acaba::NoLlega)
}
#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::{HashSet, VecDeque};
    fn lee(t: &str) -> Vec<Bloque> {
        let mut v = Vec::new();
        for c in t.chars() { match c { 'A' => v.push(Avanza), 'I' => v.push(Izquierda), 'D' => v.push(Derecha), 'W' => v.push(Mientras), '0'..='9' => v.push(Repite(c as u8 - b'0')), '[' => {} ']' => v.push(Fin), _ => panic!() } }
        v
    }
    /// El menor número de pasos sin repetir nada.
    fn paso_a_paso(nv: &Nivel) -> usize {
        let est: Vec<(i32, i32)> = (0..nv.alto()).flat_map(|y| (0..nv.ancho()).map(move |x| (x, y))).filter(|&(x, y)| nv.casilla(x, y) == b'*').collect();
        let s = nv.sale();
        let (mut c, mut v) = (VecDeque::from([(s.x, s.y, s.mira, 0u32, 0usize)]), HashSet::new());
        while let Some((x, y, m, e, n)) = c.pop_front() {
            if !v.insert((x, y, m, e)) { continue; }
            if e.count_ones() as usize == est.len() && (!nv.meta() || nv.casilla(x, y) == b'M') { return n; }
            c.push_back((x, y, (m + 1) % 4, e, n + 1)); c.push_back((x, y, (m + 3) % 4, e, n + 1));
            let (dx, dy) = [(0, -1), (1, 0), (0, 1), (-1, 0)][m as usize];
            if nv.casilla(x + dx, y + dy) != b'#' { let e2 = est.iter().position(|p| *p == (x + dx, y + dy)).map_or(e, |i| e | 1 << i); c.push_back((x + dx, y + dy, m, e2, n + 1)); }
        }
        panic!("no tiene solución")
    }
    #[test]
    fn todos_los_niveles_tienen_solucion() {
        for (i, nv) in NIVELES.iter().enumerate() {
            assert!(nv.mapa.iter().all(|f| f.len() == nv.mapa[0].len()), "{i}");
            let p = lee(nv.solucion);
            assert!(cuantos(&p) <= nv.limite, "nivel {i}: {} bloques", cuantos(&p));
            assert_eq!(corre(nv, &p).1, Acaba::Llega, "nivel {i}");
            let n = paso_a_paso(nv);
            if nv.bloques == 0 { assert!(n == nv.limite, "nivel {i}: con {n} basta"); } else { assert!(n > nv.limite, "nivel {i}: sale sin repetir, con {n}"); }
            assert!(!p.contains(&Mientras) || nv.bloques == 2, "{i}");
        }
    }
    #[test]
    fn acaba_como_debe() {
        let n0 = &NIVELES[0];
        assert_eq!(corre(n0, &lee("AA")).1, Acaba::NoLlega);
        assert_eq!(corre(n0, &lee("IA")).1, Acaba::Choca);
        assert_eq!(corre(n0, &lee("W[I]")).1, Acaba::NoLlega); // gira y ya no hay camino
        assert_eq!(corre(&NIVELES[14], &lee("W[D]")).1, Acaba::NoLlega);
        assert_eq!(corre(&NIVELES[8], &lee("W[DDDD]")).1, Acaba::Eterno);
        assert_eq!(corre(n0, &[Repite(3), Avanza]).1, Acaba::MalEscrito);
        assert_eq!(corre(n0, &[Fin]).1, Acaba::MalEscrito);
        assert_eq!(corre(n0, &lee("0[A]AAA")).1, Acaba::Llega);
        assert_eq!(corre(n0, &lee("3[3[]]AAA")).1, Acaba::Llega);
        assert_eq!(corre(n0, &lee("2[W[]]")).1, Acaba::Eterno);
    }
}
