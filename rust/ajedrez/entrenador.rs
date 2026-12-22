//! El entrenador: valora la jugada de quien aprende, y avisa de peligros y oportunidades.
use alloc::string::String;
use alloc::vec::Vec;
use crate::{lecciones::{en_su_idioma, rellena, texto}, nombre, piensa, valor, Mov, Pensado, Piensa, Pos};

/// La clase de un aviso. En `lecciones::texto`, su nombre es `lab.` y esto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clase { Excelente, Buena, Imprecision, Error, Grave, Alerta, Nota, Oportunidad }
impl Clase {
    pub fn texto(self, idioma: usize) -> &'static str {
        texto(match self { Clase::Excelente => "lab.best", Clase::Buena => "lab.good", Clase::Imprecision => "lab.inacc", Clase::Error => "lab.mistake", Clase::Grave => "lab.blunder", Clase::Alerta => "lab.danger", Clase::Nota => "lab.info", Clase::Oportunidad => "lab.opp" }, idioma)
    }
}
/// Un aviso guardado sin idioma: la clave de cada frase, y lo que va en sus huecos.
#[derive(Clone, Debug)]
pub struct Aviso { pub clase: Clase, pub jugada: String, pub frases: Vec<Frase> }
#[derive(Clone, Debug, Default)]
pub struct Frase { pub clave: &'static str, pub m: String, pub s: Option<u8>, pub pieza: u8 }
impl Frase {
    pub fn sola(clave: &'static str) -> Frase {
        Frase { clave, ..Frase::default() }
    }
    pub fn con(clave: &'static str, m: String) -> Frase {
        Frase { clave, m, ..Frase::default() }
    }
    pub fn escrita(&self, idioma: usize) -> String {
        let s = self.s.map_or([b' '; 2], nombre);
        let p = match self.pieza | 32 { b'p' => "pieces.p", b'n' => "pieces.n", b'b' => "pieces.b", b'r' => "pieces.r", b'q' => "pieces.q", _ => "pieces.k" };
        rellena(self.clave, idioma, &[('m', &en_su_idioma(&self.m, idioma)), ('s', core::str::from_utf8(&s).unwrap_or("")), ('P', texto(p, idioma))])
    }
}
impl Aviso {
    pub fn nuevo(clase: Clase, f: Frase) -> Aviso {
        Aviso { clase, jugada: String::new(), frases: [f].into() }
    }
}
/// Lo que ya se ha dicho en esta partida, para no repetirlo.
#[derive(Default, Clone)]
pub struct Dicho { dama: bool, centro: bool, escudo: u8 }

fn tope(v: i32) -> i32 {
    v.clamp(-3000, 3000)
}
/// Juzga la jugada `m`, hecha desde `antes`. Devuelve el aviso y cómo queda la partida para las blancas.
/// `None` si el reloj ha dicho que se deje.
pub fn juzga(antes: &Pos, m: Mov, dicho: &mut Dicho, reloj: &mut dyn FnMut() -> Option<u64>) -> Option<(Aviso, i32)> {
    let (mut antes, me, mut azar) = (antes.clone(), antes.blancas, 0);
    let previa = piensa(&antes, Piensa { prof: 3, ms: 1500, ruido: 0 }, &mut azar, reloj);
    let mut p = antes.clone();
    let san = antes.san(m);
    p.juega(m);
    let luego = piensa(&p, Piensa { prof: 2, ms: 1200, ruido: 0 }, &mut azar, reloj);
    reloj()?;
    let a = opina(&mut antes, &mut p, m, san, previa, luego, dicho);
    Some((a, if me { -luego.nota } else { luego.nota }))
}
fn opina(antes: &mut Pos, p: &mut Pos, m: Mov, san: String, previa: Pensado, luego: Pensado, dicho: &mut Dicho) -> Aviso {
    let (me, mut frases) = (antes.blancas, Vec::new());
    let igual = previa.m.is_some_and(|x| x.uci() == m.uci());
    let mut pierde = (tope(previa.nota) - tope(-luego.nota)).max(0);
    if igual { pierde = pierde.min(10); }
    let mut clase = match pierde { 0..=25 => Clase::Excelente, 26..=70 => Clase::Buena, 71..=160 => Clase::Imprecision, 161..=320 => Clase::Error, _ => Clase::Grave };
    if let Some(mt) = p.mate_en_una() {
        clase = Clase::Grave;
        frases.push(Frase::con("mateThreat", p.san(mt)));
    } else if pierde >= 100 {
        // si se acaba de comer algo que vale lo mismo, no está suelta: es un cambio
        if let Some(h) = p.sueltas(me).into_iter().find(|h| !(h.s == m.a && m.come != 0 && valor(m.come) >= valor(h.pieza) - 50)) {
            frases.push(Frase { clave: "hangAfter", s: Some(h.s), pieza: h.pieza, ..Frase::default() });
        }
    }
    if pierde > 70 && !igual && let Some(mejor) = previa.m {
        frases.push(Frase::con("better", antes.san(mejor)));
    }
    let (pieza, num) = (m.pieza | 32, antes.num);
    if pieza == b'q' && num <= 5 && m.come == 0 && !dicho.dama {
        dicho.dama = true;
        frases.push(Frase::sola("earlyQueen"));
    }
    let (rey, fila) = (p.rey(me), if me { 7 } else { 0 });
    if num >= 10 && !dicho.centro && p.b.contains(&b'Q') && p.b.contains(&b'q') && rey == fila * 8 + 4 {
        dicho.centro = true;
        frases.push(Frase::sola("kingCenter"));
    }
    if pieza == b'p' && dicho.escudo < 2 && rey >> 3 == fila && rey & 7 >= 6 && m.de & 7 >= 5 && m.de >> 3 == if me { 6 } else { 1 } {
        dicho.escudo += 1;
        frases.push(Frase::sola("shield"));
    }
    let mut jugada = String::new();
    let _ = core::fmt::Write::write_fmt(&mut jugada, format_args!("{}{} {san}", num, if me { "." } else { "..." }));
    Aviso { clase, jugada, frases }
}
/// Lo que hay que saber antes de mover: jaque, mate que se ve venir, piezas en peligro y piezas del rival sueltas.
pub fn avisos(p: &mut Pos) -> Vec<Aviso> {
    let (me, mut o) = (p.blancas, Vec::new());
    if p.en_jaque() {
        o.push(Aviso::nuevo(Clase::Alerta, Frase::sola("inCheck")));
    } else if let Some((_, san)) = p.amenaza_de_mate() {
        o.push(Aviso::nuevo(Clase::Alerta, Frase::con("threatMate", san)));
    }
    for (quien, clase, clave) in [(me, Clase::Alerta, "attacked"), (!me, Clase::Oportunidad, "oppLoose")] {
        if let Some(h) = p.sueltas(quien).first() {
            o.push(Aviso::nuevo(clase, Frase { clave, s: Some(h.s), pieza: h.pieza, ..Frase::default() }));
        }
    }
    o
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn di(fen: &str, m: &str) -> (Clase, Vec<&'static str>) {
        let mut p = Pos::de(fen);
        let m = p.halla(m).unwrap();
        let (a, _) = juzga(&p, m, &mut Dicho::default(), &mut || Some(0)).unwrap();
        (a.clase, a.frases.iter().map(|f| f.clave).collect())
    }
    #[test]
    fn el_mate_del_pastor() {
        // las negras no defienden f7
        let (c, f) = di("r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 3 3", "a7a6");
        assert_eq!(c, Clase::Grave);
        assert_eq!(f[0], "mateThreat");
        assert_eq!(di("r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 3 3", "d8e7").0, Clase::Excelente);
    }
    #[test]
    fn dama_regalada_y_dama_pronto() {
        let (c, f) = di("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2", "d1g4");
        assert_eq!((c, f), (Clase::Grave, ["hangAfter", "better", "earlyQueen"].into()));
    }
    #[test]
    fn avisa_antes_de_mover() {
        let mut p = Pos::de("rnb1kbnr/pppp1ppp/8/4p3/5PPq/8/PPPPP2P/RNBQKBNR w KQkq - 1 3");
        assert_eq!(p.fin(), Some(crate::Fin::Mate));
        let v: Vec<_> = avisos(&mut Pos::de("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 4 4")).iter().map(|a| a.frases[0].escrita(0)).collect();
        assert_eq!(v[0], "El rival amenaza mate en una: Dxf7#. ¡Defiéndete!");
        assert!(v.iter().any(|t| t.starts_with("Pieza rival suelta en h5 (dama)")), "{v:?}");
    }
    #[test]
    fn se_puede_dejar() {
        let p = Pos::nueva();
        let m = p.clone().halla("e2e4").unwrap();
        assert!(juzga(&p, m, &mut Dicho::default(), &mut || None).is_none());
    }
}
