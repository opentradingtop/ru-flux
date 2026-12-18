//! Las letras del sistema (Liberation: sans, serif y mono, cada una normal, negrita, cursiva y las dos cosas, más la de
//! símbolos de respaldo). Miden lo mismo que Helvetica, Times y Courier, así que lo que se escribe con ellas ocupa lo mismo
//! en un PDF con las letras básicas.
use crate::dibujo::{Lamina, Memoria, dibuja};
use crate::ttf::Letra;
use crate::mates::Mates;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Familia {
    #[default]
    Sans,
    Serif,
    Mono,
}
impl Familia {
    pub fn de(i: u8) -> Familia {
        match i {
            1 => Familia::Serif,
            2 => Familia::Mono,
            _ => Familia::Sans,
        }
    }
    /// El nombre en los archivos del sistema: `letra-sans.ttf`...
    pub fn archivo(self) -> &'static str {
        match self {
            Familia::Sans => "sans",
            Familia::Serif => "serif",
            Familia::Mono => "mono",
        }
    }
    /// El nombre que entienden Word, LibreOffice y el resto.
    pub fn nombre(self) -> &'static str {
        match self {
            Familia::Sans => "Arial",
            Familia::Serif => "Times New Roman",
            Familia::Mono => "Courier New",
        }
    }
    /// La familia que más se parece a una letra pedida por su nombre.
    pub fn parecida(n: &str) -> Familia {
        let n = n.to_ascii_lowercase();
        if ["courier", "mono", "consol", "menlo", "code"].iter().any(|x| n.contains(x)) {
            Familia::Mono
        } else if ["times", "serif", "georgia", "garamond", "cambria", "roman", "book", "palatino"].iter().any(|x| n.contains(x)) && !n.contains("sans") {
            Familia::Serif
        } else {
            Familia::Sans
        }
    }
}

/// Las cuatro formas de cada familia, en el orden de los archivos: normal, -n (negrita), -c (cursiva), -nc.
pub fn forma(negrita: bool, cursiva: bool) -> usize { negrita as usize + 2 * cursiva as usize }
pub const SUFIJOS: [&str; 4] = ["", "-n", "-c", "-nc"];
pub const SIMBOLOS: usize = 12;

#[derive(Default)]
pub struct Letras {
    l: Vec<Option<Letra>>,
    memoria: Memoria,
}

impl Letras {
    pub fn nuevas() -> Letras {
        let mut l = Vec::new();
        l.resize(13, None);
        Letras { l, memoria: Memoria::default() }
    }
    /// Pone la letra número `i` (familia × 4 + forma, o 12 la de símbolos) a partir del archivo.
    pub fn pon(&mut self, i: usize, d: Vec<u8>) -> bool {
        let Some(s) = self.l.get_mut(i) else { return false };
        *s = Letra::abre(d);
        s.is_some()
    }
    pub fn letra(&self, i: usize) -> Option<&Letra> { self.l.get(i)?.as_ref() }
    pub fn tiene(&self, i: usize) -> bool { self.l.get(i).is_some_and(|l| l.is_some()) }
    fn indice(&self, f: Familia, negrita: bool, cursiva: bool) -> usize {
        let i = f as usize * 4 + forma(negrita, cursiva);
        if self.tiene(i) {
            i
        } else if self.tiene(f as usize * 4) {
            f as usize * 4
        } else {
            (0..12).find(|i| self.tiene(*i)).unwrap_or(0)
        }
    }
    /// La letra y el glifo con que se escribe `c`: si la familia no la tiene, la de símbolos.
    pub fn glifo(&self, f: Familia, negrita: bool, cursiva: bool, c: char) -> Option<(usize, u32)> {
        let i = self.indice(f, negrita, cursiva);
        let l = self.l.get(i)?.as_ref()?;
        let g = l.glifo(c);
        if g == 0 && let Some(s) = self.l[SIMBOLOS].as_ref() {
            let gs = s.glifo(c);
            if gs != 0 {
                return Some((SIMBOLOS, gs));
            }
        }
        Some((i, g))
    }
    /// Lo que avanza la letra `c` a `tam` puntos.
    pub fn ancho(&self, f: Familia, negrita: bool, cursiva: bool, c: char, tam: f32) -> f32 {
        if c == '\u{a0}' {
            return self.ancho(f, negrita, cursiva, ' ', tam);
        }
        match self.glifo(f, negrita, cursiva, c) {
            Some((i, g)) => self.l[i].as_ref().map_or(tam * 0.5, |l| l.avance(g) * tam / l.unidades),
            None => tam * 0.5,
        }
    }
    /// Cuánto sube y baja la letra sobre la línea base, y el alto de una línea, en puntos (a `tam` puntos).
    pub fn medidas(&self, f: Familia, tam: f32) -> (f32, f32, f32) {
        match self.l.get(self.indice(f, false, false)).and_then(|l| l.as_ref()) {
            Some(l) => {
                let k = tam / l.unidades;
                (l.sube * k, -l.baja * k, (l.sube - l.baja + l.entre) * k)
            }
            None => (tam * 0.9, tam * 0.25, tam * 1.15),
        }
    }
    /// Escribe `c` con la línea base en `x`,`y` (puntos de pantalla, con fracción) a `px` puntos de pantalla de cuerpo.
    pub fn pinta(&mut self, lam: &mut Lamina, f: Familia, negrita: bool, cursiva: bool, c: char, x: f32, y: f32, px: f32, color: u32) {
        let Some((i, g)) = self.glifo(f, negrita, cursiva, c) else { return };
        let Some(l) = self.l[i].as_ref() else { return };
        if px < 1.0 || px > 400.0 {
            return;
        }
        let xi = x.suelo();
        let sub = ((x - xi) * 4.0) as u8 & 3;
        let clave = (i as u8, g, (px * 4.0) as u32, sub);
        let escala = px / l.unidades;
        let m = self.memoria.da(clave, || dibuja(&l.contorno(g), escala, sub as f32 / 4.0));
        lam.mapa(m, xi as i32 + m.izq, y.redondo() as i32 + m.arriba, color);
    }
}
