//! El mapa del mundo y el de España en la ventana. Rellenar las tierras cuesta, así que se hace una vez y se guarda la imagen.
use super::*;
use ru_escuela::mapa::{Marco, AGUAS, ESPANA, ISLAS, RECUADRO, RIOS, TIERRAS, VECINOS};

const MAR: u32 = 0xBFE0F2;
const TIERRA: u32 = 0x8CC084;
const VECINO: u32 = 0xDAD7CB;
const RIO: u32 = 0x5B9BD5;
#[derive(Default)]
pub struct Mapa { pub espana: bool, x: i32, y: i32, w: i32, h: i32, foto: Vec<u32> }
impl Mapa {
    pub fn nuevo(espana: bool) -> Mapa { Mapa { espana, ..Mapa::default() } }
    fn marco(&self) -> Marco { Marco::de(self.espana, self.w as f32, self.h as f32) }
    /// Los grados del punto de la ventana, si está dentro del mapa.
    pub fn grados(&self, x: i32, y: i32) -> Option<(f32, f32)> { ((self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y) && self.w > 0).then(|| self.marco().grados((x - self.x) as f32 + 0.5, (y - self.y) as f32 + 0.5)) }
    pub fn punto(&self, g: (f32, f32)) -> (f32, f32) { let p = self.marco().punto(g.0, g.1); (p.0 + self.x as f32, p.1 + self.y as f32) }
    pub fn dibuja(&mut self, l: &mut Lienzo, x: i32, y: i32, w: i32, h: i32) {
        // el de España acaba donde acaban los vecinos: no se estira a lo ancho
        let (x, w) = if self.espana { let n = w.min(h * 122 / 100); (x + (w - n) / 2, n) } else { (x, w) };
        (self.x, self.y) = (x, y);
        if (w, h) != (self.w, self.h) || self.foto.is_empty() {
            (self.w, self.h) = (w, h);
            l.v.recorta(x, y, w, h);
            l.v.rect(x, y, w, h, MAR);
            let a = |s: &Mapa, p: &[(f32, f32)]| p.iter().map(|q| s.punto(*q)).collect::<Vec<_>>();
            if self.espana {
                for t in VECINOS { let p = a(self, t); l.v.poligono(&p, VECINO); }
                for t in core::iter::once(&ESPANA).chain(ISLAS) { let p = a(self, t); l.v.poligono(&p, TIERRA); for i in 0..p.len() { l.v.trazo(p[i], p[(i + 1) % p.len()], 1.2, 0x4E8A49); } }
                // el recuadro de las Canarias
                let m = self.marco();
                let k = |lon: f32, lat: f32| { let o = m.punto(-3.0, 40.0); let u = m.punto(-2.0, 41.0); (o.0 + (lon + 3.0) * (u.0 - o.0) + x as f32, o.1 + (lat - 40.0) * (u.1 - o.1) + y as f32) };
                let (p, q) = (k(RECUADRO[0], RECUADRO[3]), k(RECUADRO[1], RECUADRO[2]));
                l.v.trazo(p, (q.0, p.1), 1.4, 0x7A93A8);
                l.v.trazo((q.0, p.1), q, 1.4, 0x7A93A8);
            } else {
                for t in TIERRAS { let p = a(self, t); l.v.poligono(&p, TIERRA); }
                for t in AGUAS { let p = a(self, t); l.v.poligono(&p, MAR); }
            }
            l.v.sin_recorte();
            let (px, an, al) = l.v.puntos();
            self.foto.clear();
            for j in y.max(0) as usize..((y + h).max(0) as usize).min(al) { self.foto.extend_from_slice(&px[j * an + x.max(0) as usize..j * an + ((x + w).max(0) as usize).min(an)]); }
        } else {
            let (px, an, al) = l.v.puntos();
            for (j, f) in self.foto.chunks_exact(w.max(1) as usize).enumerate() { let y = y as usize + j; if y < al && x as usize + f.len() <= an { px[y * an + x as usize..y * an + x as usize + f.len()].copy_from_slice(f); } }
        }
    }
    pub fn rios(&self, l: &mut Lienzo, marcado: usize) {
        for (i, r) in RIOS.iter().enumerate() { if i != marcado { for p in r.2.windows(2) { l.v.trazo(self.punto(p[0]), self.punto(p[1]), 1.6, RIO); } } }
        if let Some(r) = RIOS.get(marcado) { for p in r.2.windows(2) { l.v.trazo(self.punto(p[0]), self.punto(p[1]), 5.0, 0x1D4ED8); } }
    }
    /// Una chincheta con la punta en ese sitio.
    pub fn chincheta(&self, l: &mut Lienzo, g: (f32, f32), c: u32) {
        let (x, y) = self.punto(g);
        l.v.poligono(&[(x - 6.5, y - 13.0), (x + 6.5, y - 13.0), (x, y)], c);
        l.v.bola(x, y - 17.0, 8.0, c);
        l.v.bola(x, y - 17.0, 3.0, 0xFFFFFF);
    }
}
