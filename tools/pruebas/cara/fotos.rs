//! Leer fotos en grises (.pgm) y ponerlas como las que da la cámara, de 640 por 480. Lo usan medir.rs y aprende.rs.
use std::path::{Path, PathBuf};
pub const W: usize = 640;
pub const H: usize = 480;

#[derive(Clone)]
pub struct Cruda { pub p: Vec<u8>, pub w: usize, pub h: usize }
impl Cruda {
    pub fn lee(r: &Path) -> Option<Cruda> {
        let b = std::fs::read(r).ok()?;
        let (mut i, mut v) = (0, vec![]);
        while v.len() < 4 {
            while b.get(i)?.is_ascii_whitespace() { i += 1 }
            if b[i] == b'#' { while *b.get(i)? != b'\n' { i += 1 } continue; }
            let a = i;
            while !b.get(i)?.is_ascii_whitespace() { i += 1 }
            v.push(std::str::from_utf8(&b[a..i]).ok()?.to_string());
        }
        let (w, h, d) = (v[1].parse::<usize>().ok()?, v[2].parse::<usize>().ok()?, b.get(i + 1..)?);
        (v[0] == "P5" && v[3] == "255" && w * h > 0 && d.len() >= w * h).then(|| Cruda { p: d[..w * h].to_vec(), w, h })
    }
    /// El brillo entre cuatro puntos; fuera, el del borde.
    pub fn en(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x.clamp(0.0, self.w as f32 - 1.001), y.clamp(0.0, self.h as f32 - 1.001));
        let (i, j, u, v) = (x as usize, y as usize, x.fract(), y.fract());
        let q = |i: usize, j: usize| self.p[j * self.w + i] as f32;
        (q(i, j) * (1.0 - u) + q(i + 1, j) * u) * (1.0 - v) + (q(i, j + 1) * (1.0 - u) + q(i + 1, j + 1) * u) * v
    }
    /// Ampliada `k` veces y en medio. Devuelve también dónde queda cada punto: (x, y) va a (x * k + dx, y * k + dy).
    pub fn encaja(&self, k: f32) -> (Vec<u8>, f32, f32) {
        let (dx, dy) = ((W as f32 - self.w as f32 * k) / 2.0, (H as f32 - self.h as f32 * k) / 2.0);
        ((0..W * H).map(|i| self.en(((i % W) as f32 - dx) / k, ((i / W) as f32 - dy) / k) as u8).collect(), dx, dy)
    }
    pub fn llena(&self) -> f32 { (W as f32 / self.w as f32).min(H as f32 / self.h as f32) }
}
/// Los dos ojos apuntados a mano, primero el que se ve a la izquierda.
pub fn ojos(r: &Path) -> Option<[f32; 4]> {
    let o = std::fs::read_to_string(r.with_extension("eye")).ok()?;
    let v: Vec<f32> = o.lines().skip(1).flat_map(|l| l.split_whitespace()).filter_map(|x| x.parse().ok()).collect();
    let [a, b, c, d] = v[..] else { return None };
    Some(if a < c { [a, b, c, d] } else { [c, d, a, b] })
}
pub fn pgm(c: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(c).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pgm"))).collect();
    v.sort();
    v
}
