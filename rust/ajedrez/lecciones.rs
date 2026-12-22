//! Las lecciones y los textos, en español, inglés y alemán. Salen del juego original con `tools/mkescaque.mjs`.
use alloc::string::String;
use alloc::vec::Vec;
use crate::casilla;

static LECCIONES: &str = include_str!("lecciones.txt");
static TEXTOS: &str = include_str!("textos.txt");
pub const IDIOMAS: [&str; 3] = ["ES", "EN", "DE"];
/// Un texto en los tres idiomas.
pub type Tres = [&'static str; 3];

/// Un texto de la ventana en ese idioma (el nombre si no existe).
pub fn texto(clave: &'static str, idioma: usize) -> &'static str {
    TEXTOS.lines().find_map(|l| { let mut c = l.split('\t'); if c.next() != Some(clave) { return None; } c.nth(idioma.min(2)) }).unwrap_or(clave)
}
/// Lo mismo, cambiando `{m}` y parecidos por lo suyo.
pub fn rellena(clave: &'static str, idioma: usize, con: &[(char, &str)]) -> String {
    let (mut o, mut r) = (String::new(), texto(clave, idioma));
    while let Some(i) = r.find('{') {
        o.push_str(&r[..i]);
        let c = r[i + 1..].chars().next().unwrap_or(' ');
        o.push_str(con.iter().find(|x| x.0 == c).map_or("", |x| x.1));
        r = r[i..].split_once('}').map_or("", |x| x.1);
    }
    o.push_str(r);
    o
}
/// La letra de una pieza (`K`, `Q`, `R`, `B` o `N`) en ese idioma.
pub fn letra(p: char, idioma: usize) -> char {
    let i = match p { 'K' => 0, 'Q' => 1, 'R' => 2, 'B' => 3, 'N' => 4, _ => return p };
    [['R', 'D', 'T', 'A', 'C'], ['K', 'Q', 'R', 'B', 'N'], ['K', 'D', 'T', 'L', 'S']][idioma.min(2)][i]
}
/// Una jugada escrita con las letras del idioma: `Nf3` es `Cf3` en español y `Sf3` en alemán.
pub fn en_su_idioma(san: &str, idioma: usize) -> String {
    let mut antes = '=';
    san.chars().map(|c| { let r = if antes == '=' { letra(c, idioma) } else { c }; antes = c; r }).collect()
}
/// Los textos llevan dibujos de piezas, que la letra del sistema no tiene: se cambian por la suya.
pub fn sin_dibujos(t: &str, idioma: usize) -> String {
    t.chars().map(|c| match c { '♔'..='♘' => letra(['K', 'Q', 'R', 'B', 'N'][c as usize - '♔' as usize], idioma), '♚'..='♞' => letra(['K', 'Q', 'R', 'B', 'N'][c as usize - '♚' as usize], idioma), '„' | '“' => '"', '→' => '>', _ => c }).collect()
}

/// Una casilla señalada, o una flecha, y su color: `a` ámbar, `t` verde agua, `r` rojo, `v` violeta.
pub type Marca = (u8, char);
pub type Flecha = (u8, u8, char);
#[derive(Default)]
pub struct Paso { pub m: &'static str, pub texto: Tres, pub marcas: Vec<Marca>, pub flechas: Vec<Flecha> }
#[derive(Default)]
pub struct Leccion {
    pub id: &'static str,
    /// `s` estrategia, `t` táctica, `r` riesgos
    pub clase: char,
    pub fen: &'static str,
    pub titulo: Tres,
    pub idea: Tres,
    pub riesgo: Tres,
    pub tarea: Tres,
    pub bien: Tres,
    pub otra: Option<Tres>,
    pub marcas: Vec<Marca>,
    pub flechas: Vec<Flecha>,
    /// Las jugadas que valen, la mejor primero. Con `mate`, vale cualquiera que lo dé.
    pub vale: Vec<&'static str>,
    pub mate: bool,
    pub pista: Option<u8>,
    pub sigue: Vec<(&'static str, Vec<&'static str>)>,
    /// Una demostración, paso a paso; vacía si es un problema.
    pub pasos: Vec<Paso>,
}
fn marcas(t: &str) -> Vec<Marca> {
    t.split_whitespace().filter_map(|x| Some((casilla(x)?, x.chars().nth(2)?))).collect()
}
fn flechas(t: &str) -> Vec<Flecha> {
    t.split_whitespace().filter_map(|x| Some((casilla(x)?, casilla(x.get(2..)?)?, x.chars().nth(4)?))).collect()
}
/// Todas las lecciones, y la lista de lo que hay que mirar antes de mover (el título y sus puntos).
pub fn lecciones() -> (Vec<Leccion>, Tres, Vec<Tres>) {
    let (mut o, mut lista, mut puntos): (Vec<Leccion>, Tres, Vec<Tres>) = (Vec::new(), [""; 3], Vec::new());
    for l in LECCIONES.lines() {
        let c: Vec<&'static str> = l.split('\t').collect();
        let de = |i: usize| c.get(i).copied().unwrap_or("");
        let tres = |i: usize| [de(i), de(i + 1), de(i + 2)];
        if de(0) == "L" {
            o.push(Leccion { id: de(1), clase: de(2).chars().next().unwrap_or('s'), fen: de(4), ..Leccion::default() });
            continue;
        }
        match de(0) { "lista" => lista = tres(1), "punto" => puntos.push(tres(1)), _ => {} }
        let Some(u) = o.last_mut() else { continue };
        match de(0) {
            "titulo" => u.titulo = tres(1),
            "idea" => u.idea = tres(1),
            "riesgo" => u.riesgo = tres(1),
            "tarea" => u.tarea = tres(1),
            "bien" => u.bien = tres(1),
            "otra" => u.otra = Some(tres(1)),
            "marcas" => u.marcas = marcas(de(1)),
            "flechas" => u.flechas = flechas(de(1)),
            "vale" => u.vale = de(1).split(' ').collect(),
            "mate" => (u.mate, u.vale) = (true, [de(1)].into()),
            "pista" => u.pista = casilla(de(1)),
            "sigue" => u.sigue.push((de(1), de(2).split(' ').collect())),
            "paso" => u.pasos.push(Paso { m: de(1), texto: tres(2), marcas: marcas(de(5)), flechas: flechas(de(6)) }),
            _ => {}
        }
    }
    (o, lista, puntos)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Pos;
    #[test]
    fn se_leen_todas_y_se_pueden_jugar() {
        let (l, lista, puntos) = lecciones();
        assert_eq!((l.len(), puntos.len()), (16, 5));
        assert!(lista.iter().all(|t| !t.is_empty()));
        for x in &l {
            let mut p = Pos::de(x.fen);
            assert!(x.titulo.iter().chain(&x.idea).chain(&x.riesgo).all(|t| !t.is_empty()), "{}", x.id);
            assert_eq!(x.pasos.is_empty(), !x.vale.is_empty(), "{}", x.id);
            for m in &x.vale { assert!(p.halla(m).is_some(), "{}: {m}", x.id); }
            for (m, sigue) in &x.sigue {
                let mut q = p.clone();
                for m in core::iter::once(m).chain(sigue) { let j = q.halla(m).unwrap_or_else(|| panic!("{}: {m}", x.id)); q.juega(j); }
            }
            for s in &x.pasos { let j = p.halla(s.m).unwrap_or_else(|| panic!("{}: {}", x.id, s.m)); p.juega(j); assert!(s.texto.iter().all(|t| !t.is_empty())); }
            if x.mate { let j = p.halla(x.vale[0]).unwrap(); p.juega(j); assert_eq!(p.fin(), Some(crate::Fin::Mate)); }
        }
    }
    #[test]
    fn textos() {
        assert_eq!(texto("tabPlay", 0), "Jugar");
        assert_eq!(texto("lab.best", 2), "Exzellent");
        assert_eq!(rellena("hintMsg", 1, &[('m', "Nf3")]), "The coach suggests Nf3.");
        assert_eq!(en_su_idioma("Nbd2", 0), "Cbd2");
        assert_eq!(en_su_idioma("exd8=Q+", 2), "exd8=D+");
        assert_eq!(en_su_idioma("O-O", 0), "O-O");
        assert_eq!(sin_dibujos("♘f3 y ♜a8", 0), "Cf3 y Ta8");
        assert!(TEXTOS.lines().all(|l| l.split('\t').count() == 4));
    }
}
