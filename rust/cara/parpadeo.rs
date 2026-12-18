//! Ver un parpadeo: una foto no parpadea. Con la cara ya derecha se comparan los ojos con los de hace un momento: si de golpe son otros
//! mientras la nariz y las mejillas siguen igual, se han cerrado; y tienen que volver a ser los de antes enseguida.
use crate::busca::Cara;
use crate::imagen::Gris;

/// De un ojo al otro, en los recortes.
const ENTRE: i32 = 36;
const OW: usize = 20;
const OH: usize = 14;
const RW: usize = 40;
const RH: usize = 16;
const OJOS: usize = OW * OH;
/// Lo que hace falta de una imagen: los dos ojos, y la nariz con las mejillas.
#[derive(Clone, Copy)]
pub struct Trozos { ojos: [[u8; OJOS]; 2], resto: [u8; RW * RH] }
impl Trozos {
    const NADA: Trozos = Trozos { ojos: [[0; OJOS]; 2], resto: [0; RW * RH] };
    pub fn de(g: Gris, c: &Cara) -> Trozos {
        Trozos { ojos: [recorta(g, c, (-ENTRE, 0), OW), recorta(g, c, (ENTRE, 0), OW)], resto: recorta(g, c, (0, 32), RW) }
    }
    /// Lo que se parecen los ojos y el resto a los de otra imagen: 100, iguales.
    pub fn como(&self, o: &Trozos) -> (i32, i32) {
        ((igual(&self.ojos[0], &o.ojos[0]) + igual(&self.ojos[1], &o.ojos[1])) / 2, igual(&self.resto, &o.resto))
    }
    /// Si los ojos cambian solo porque una de las dos imágenes ha salido movida, como la de una foto que se sacude.
    fn movida(&self, o: &Trozos) -> bool {
        let iguales = |a: &Trozos, b: &Trozos| [(2, 0), (0, 2), (4, 0), (0, 4), (2, 2), (2, -2)].iter()
            .any(|d| (igual(&corrida(&a.ojos[0], *d), &b.ojos[0]) + igual(&corrida(&a.ojos[1], *d), &b.ojos[1])) / 2 >= Self::MOVIDA);
        iguales(self, o) || iguales(o, self)
    }
    const MOVIDA: i32 = 84;
}
/// Un ojo como saldría si la cara se hubiera movido `d` puntos hacia cada lado mientras se hacía la imagen.
fn corrida(p: &[u8; OJOS], d: (i32, i32)) -> [u8; OJOS] {
    core::array::from_fn(|i| {
        let (x, y) = ((i % OW) as i32, (i / OW) as i32);
        ((-2..=2).map(|k| p[(y + d.1 * k / 2).clamp(0, OH as i32 - 1) as usize * OW + (x + d.0 * k / 2).clamp(0, OW as i32 - 1) as usize] as i32).sum::<i32>() / 5) as u8
    })
}
/// Un recorte de `w` de ancho con la cara derecha; `en`: dónde queda su centro respecto al punto medio entre los ojos, en medios puntos.
fn recorta<const K: usize>(g: Gris, c: &Cara, en: (i32, i32), w: usize) -> [u8; K] {
    let (dx, dy) = (c.der.0 - c.izq.0, c.der.1 - c.izq.1);
    let (mx, my) = ((c.izq.0 + c.der.0) / 2, (c.izq.1 + c.der.1) / 2);
    core::array::from_fn(|i| {
        let (u, v) = ((i % w) as i32 * 2 + 1 - w as i32 + en.0, (i / w) as i32 * 2 + 1 - (K / w) as i32 + en.1);
        // el medio de cada punto, en cuatro partes para no saltarse puntos de la imagen
        ((0..4).map(|k| {
            let (u, v) = (u * 2 + (k & 1) * 2 - 1, v * 2 + (k & 2) - 1);
            g.entre(mx + (u * dx - v * dy) / (4 * ENTRE), my + (u * dy + v * dx) / (4 * ENTRE))
        }).sum::<i32>() >> 10) as u8
    })
}
/// La correlación de dos recortes, por 100.
fn igual<const K: usize>(a: &[u8; K], b: &[u8; K]) -> i32 {
    let (mut x, mut y, mut xx, mut yy, mut xy) = (0i64, 0i64, 0i64, 0i64, 0i64);
    for (a, b) in a.iter().zip(b) {
        let (a, b) = (*a as i64, *b as i64);
        (x, y, xx, yy, xy) = (x + a, y + b, xx + a * a, yy + b * b, xy + a * b);
    }
    let n = K as i64;
    let m = ((n * xx - x * x).max(0) as u64).isqrt() as i64 * ((n * yy - y * y).max(0) as u64).isqrt() as i64;
    if m == 0 { 0 } else { ((n * xy - x * y) * 100 / m) as i32 }
}

/// Cuántas imágenes de antes se guardan, y cada cuánto.
const ANTES: usize = 5;
const CADA: u64 = 100;
#[derive(Clone, Copy)]
struct Vista { t: Trozos, c: Cara }
pub struct Parpadeo { v: [Vista; ANTES], n: usize, antes: Cara, ultima: u64, apuntada: u64, cerrados: Option<u64>, visto: Option<u64> }
impl Default for Parpadeo { fn default() -> Self { Self::nuevo() } }
impl Parpadeo {
    /// Los ojos son otros por debajo de esto, y vuelven a ser los mismos por encima de esto otro. Una foto en la mano no baja de 95.
    const OTROS: i32 = 82;
    const MISMOS: i32 = 88;
    /// El resto de la cara no puede haber cambiado tanto, y al cerrarse los ojos tienen que ser ellos los que más cambian.
    const RESTO: i32 = 70;
    const MAS: i32 = 12;
    pub const fn nuevo() -> Parpadeo {
        Parpadeo { v: [Vista { t: Trozos::NADA, c: Cara::NADA }; ANTES], n: 0, antes: Cara::NADA, ultima: 0, apuntada: 0, cerrados: None, visto: None }
    }
    /// Si ha parpadeado hace menos de cinco segundos, sin haberse ido desde entonces.
    pub fn visto(&self, ms: u64) -> bool { self.visto.is_some_and(|v| ms.saturating_sub(v) < 5000) }
    /// Otra imagen, con la cara en `c`.
    pub fn mira(&mut self, g: Gris, c: &Cara, ms: u64) {
        let vista = |c: &Cara| Vista { t: Trozos::de(g, c), c: *c };
        let mut a = vista(c);
        // si se fue, o es otra la que está, se empieza de nuevo
        if self.n > 0 && (ms.saturating_sub(self.ultima) > 900 || !quieta(&self.v[self.n - 1], &a, 2)) {
            *self = Self::nuevo();
        }
        self.ultima = ms;
        let antes = core::mem::replace(&mut self.antes, *c);
        if self.n < ANTES {
            return self.apunta(a, ms);
        }
        let (mut ojos, mut resto) = self.como(&a.t);
        // con los ojos cerrados no se sabe bien dónde están: puede que donde estaban en la imagen anterior
        if ojos < Self::MISMOS {
            let b = vista(&antes);
            let (o, r) = self.como(&b.t);
            if r > resto {
                (a, ojos, resto, self.antes) = (b, o, r, antes);
            }
        }
        // la cara tiene que estar casi quieta, antes y después
        match self.cerrados {
            None if ojos < Self::OTROS && resto >= Self::RESTO && resto >= ojos + Self::MAS && self.v.iter().all(|v| quieta(v, &a, 8) && !v.t.movida(&a.t)) => self.cerrados = Some(ms),
            None => self.apunta(a, ms),
            Some(c) if ms.saturating_sub(c) > 700 => *self = Parpadeo { visto: self.visto, ultima: ms, ..Self::nuevo() }, // no era un parpadeo: ha cambiado la luz, o mira hacia abajo
            Some(_) if ojos >= Self::MISMOS && resto >= Self::RESTO => {
                if quieta(&self.v[self.n - 1], &a, 8) {
                    self.visto = Some(ms);
                }
                self.cerrados = None;
                self.apunta(a, ms);
            }
            Some(_) => {}
        }
    }
    /// Lo que se parece a las de antes: la segunda que más, por si una pilló los ojos a medio cerrar.
    fn como(&self, t: &Trozos) -> (i32, i32) {
        let (mut o, mut r) = ([0; ANTES], [0; ANTES]);
        for (i, v) in self.v.iter().enumerate() { (o[i], r[i]) = v.t.como(t); }
        o.sort_unstable();
        r.sort_unstable();
        (o[ANTES - 2], r[ANTES - 2])
    }
    fn apunta(&mut self, a: Vista, ms: u64) {
        if self.n > 0 && ms < self.apuntada + CADA {
            return;
        }
        if self.n == ANTES {
            self.v.copy_within(1.., 0);
            self.n -= 1;
        }
        self.v[self.n] = a;
        self.n += 1;
        self.apuntada = ms;
    }
}
/// Si entre las dos no se ha movido más de 1/`k` de lo que hay entre los ojos, ni acercado o alejado.
fn quieta(a: &Vista, b: &Vista, k: i32) -> bool {
    let ((ax, ay), (bx, by), d, e) = (a.c.medio(), b.c.medio(), a.c.entre_ojos(), b.c.entre_ojos());
    (ax - bx).abs().max((ay - by).abs()) * k <= d && (d - e).abs() * k <= d * 2
}
