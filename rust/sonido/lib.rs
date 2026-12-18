//! El sonido del micrófono, sin tocar ningún aparato: quién ha leído hasta dónde, los dos lados en uno, y lo fuerte que suena; y cambiarlo
//! de forma (`cambio.rs`). Sin `unsafe` y con pruebas en el Mac (`make rust-probar`). Siempre 48 kHz, 16 bits; lo de dos lados, izquierda y derecha alternados.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
use core::ops::Range;
pub mod cambio;

/// Uno de los que escuchan, cada uno a su paso. Las posiciones son bytes contados desde que se encendió el equipo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Oyente { pos: u64, fin: Option<u64> }
impl Oyente {
    /// Escucha desde ahora: lo de antes no es para él.
    pub fn nuevo(escrito: u64) -> Oyente { Oyente { pos: escrito, fin: None } }
    /// Deja de escuchar. Lo que había hasta aquí lo puede leer todavía.
    pub fn para(&mut self, escrito: u64) { self.fin = self.fin.or(Some(escrito)) }
    pub fn escucha(&self) -> bool { self.fin.is_none() }
    /// Cuánto puede leer ahora. Quien se queda más de `cabe` atrás pierde lo más viejo, y sigue en un cuadro entero.
    pub fn hay(&mut self, escrito: u64, cabe: u64) -> u64 {
        self.pos = self.pos.max(escrito.saturating_sub(cabe));
        self.fin.unwrap_or(escrito).saturating_sub(self.pos)
    }
    /// Lee hasta `n` bytes: los dos trozos del anillo donde están (el segundo, si da la vuelta).
    pub fn lee(&mut self, n: u64, escrito: u64, cabe: u64) -> [Range<usize>; 2] {
        let n = self.hay(escrito, cabe).min(n) as usize;
        let r = trozos(self.pos, n, cabe as usize);
        self.pos += n as u64;
        r
    }
    /// Se salta lo que tenga pendiente.
    pub fn tira(&mut self, escrito: u64) { self.pos = self.fin.unwrap_or(escrito) }
}
/// Dónde caen en un anillo de `cabe` los `n` bytes que empiezan en `pos`.
pub fn trozos(pos: u64, n: usize, cabe: usize) -> [Range<usize>; 2] {
    let (n, a) = (n.min(cabe), (pos % cabe as u64) as usize);
    let k = n.min(cabe - a);
    [a..a + k, 0..n - k]
}

/// Hay micrófonos dobles que mandan los dos lados con el signo cambiado: al juntarlos se anulan y no queda nada. Aquí se nota y se le da
/// la vuelta al derecho. La primera vez que se oye algo decide en el acto; después solo cambia de idea si dura.
pub struct Fase { contra: i8, oido: bool, vuelta: bool }
const SEGURO: i8 = 12;
impl Fase {
    pub const fn nueva() -> Fase { Fase { contra: 0, oido: false, vuelta: false } }
    pub fn vuelta(&self) -> bool { self.vuelta }
    pub fn arregla(&mut self, b: &mut [i16]) {
        let (mut ii, mut dd, mut id) = (0i64, 0i64, 0i64);
        for c in b.as_chunks::<2>().0 {
            let (i, d) = (c[0] as i64, c[1] as i64);
            (ii, dd, id) = (ii + i * i, dd + d * d, id + i * d);
        }
        // con silencio, o con un lado solo, no se sabe nada
        if ii.min(dd) > b.len() as i64 * 50 {
            let paso = if id * 2 < -ii.max(dd) { 1 } else { -1 };
            self.contra = if self.oido { (self.contra + paso).clamp(-SEGURO, SEGURO) } else { SEGURO * paso };
            self.oido = true;
            if self.contra.abs() == SEGURO {
                self.vuelta = self.contra > 0;
            }
        }
        if self.vuelta {
            for c in b.as_chunks_mut::<2>().0 {
                c[1] = c[1].saturating_neg();
            }
        }
    }
}

/// Junta los dos lados en uno. Da cuántas muestras quedan.
pub fn mono(b: &[i16], o: &mut [i16]) -> usize {
    let mut k = 0;
    for (c, o) in b.as_chunks::<2>().0.iter().zip(o) {
        *o = ((c[0] as i32 + c[1] as i32) / 2) as i16;
        k += 1;
    }
    k
}
/// Lo fuerte que suena, de 0 a 100. Va como el oído: la voz normal ronda la mitad. 100 es que ya se corta.
pub fn nivel(b: &[i16]) -> u32 {
    let m = b.iter().map(|v| v.unsigned_abs() as u32).max().unwrap_or(0).min(32767);
    // cada vez que se dobla el sonido sube lo mismo: de 2^5 (nada) a 2^15 (lo más)
    if m < 32 {
        return 0;
    }
    let e = m.ilog2();
    let resto = ((m << (15 - e)) - 32768) * 10 / 32768;
    (((e - 5) * 10 + resto) * 100 / 99).min(100)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn cada_uno_a_su_paso() {
        let (mut a, cabe) = (Oyente::nuevo(1000), 64);
        assert_eq!(a.hay(1000, cabe), 0);
        assert_eq!(a.lee(8, 1020, cabe), [40..48, 0..0]);
        assert_eq!(a.lee(100, 1030, cabe), [48..64, 0..6]); // da la vuelta
        assert_eq!(a.hay(1030, cabe), 0);
        assert_eq!(a.hay(1200, cabe), 64); // se quedó atrás: lo más nuevo
        assert_eq!(a.lee(1000, 1200, cabe).iter().map(|r| r.len()).sum::<usize>(), 64);
        a.para(1210);
        assert!(!a.escucha());
        assert_eq!(a.hay(1250, cabe), 10);
        a.tira(1250);
        assert_eq!(a.hay(1250, cabe), 0);
        // aunque pase mucho rato sin leer, lo parado no crece ni se lee lo que ya no está
        let mut b = Oyente::nuevo(0);
        b.para(10);
        assert_eq!(b.hay(100_000, cabe), 0);
    }
    #[test]
    fn trozos_dentro_del_anillo() {
        for pos in 0..200u64 {
            for n in 0..80 {
                let [a, b] = trozos(pos, n, 64);
                assert!(a.end <= 64 && a.len() + b.len() == n.min(64));
                assert!(b.is_empty() || (a.end == 64 && b.end <= a.start));
            }
        }
    }
    fn tono(n: usize, derecha: i32) -> Vec<i16> {
        (0..n).flat_map(|i| { let v = (((i * 37) % 200) as i32 - 100) * 60; [v as i16, (v * derecha / 100) as i16] }).collect()
    }
    #[test]
    fn lados_al_reves() {
        let (mut f, mut o) = (Fase::nueva(), [0i16; 512]);
        let mut b = tono(512, -90);
        f.arregla(&mut b);
        mono(&b, &mut o);
        assert!(f.vuelta() && nivel(&o) > 60, "{}", nivel(&o));
        // un instante raro no le cambia la idea, y lo normal sí
        let mut raro = tono(512, 100);
        f.arregla(&mut raro);
        assert!(f.vuelta());
        for _ in 0..40 {
            f.arregla(&mut tono(512, 100));
        }
        let mut b = tono(512, 100);
        let antes = b.clone();
        f.arregla(&mut b);
        assert!(!f.vuelta() && b == antes);
        // silencio, un lado solo y los extremos
        let mut g = Fase::nueva();
        g.arregla(&mut [0; 64]);
        g.arregla(&mut tono(512, 0));
        assert!(!g.vuelta());
        g = Fase { contra: SEGURO, oido: true, vuelta: true };
        let mut x = [i16::MIN, i16::MIN, 5, -5];
        g.arregla(&mut x);
        assert_eq!(x, [i16::MIN, i16::MAX, 5, 5]);
    }
    #[test]
    fn niveles() {
        assert_eq!((nivel(&[]), nivel(&[0, 3, -9]), nivel(&[i16::MIN]), nivel(&[32767])), (0, 0, 100, 100));
        let v: Vec<u32> = (5..15).map(|e| nivel(&[1 << e])).collect();
        assert!(v.is_sorted() && v[0] <= 1 && v[9] < 95, "{v:?}");
        assert!((40..70).contains(&nivel(&[1500])), "{}", nivel(&[1500]));
        let mut o = [0; 2];
        assert_eq!(mono(&[i16::MAX, i16::MAX, -4, 2, 9], &mut o), 2);
        assert_eq!(o, [i16::MAX, -1]);
    }
}
