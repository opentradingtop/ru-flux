//! Mirar a quien está delante: la cámara encendida, la cara que se ve y su descripción. Las cuentas están en `rust/cara`.
use crate::camara::{camaras, Camara, Ficha, Medida, NoVa, JPEG, YUY2};
use crate::cara::busca::{Cara, Taller};
use crate::cara::imagen::{de_puntos, de_yuy2, mitad, Gris};
use crate::cara::mirada::Mirada;
use crate::cara::rasgos::{describe, Rasgos, N};
use crate::cara::trazos::sitio;
use crate::vision::{con_tablas, encaja, sitio_con_tablas, yuy2, Hueco};
use crate::{abre_jpeg, Memoria};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nada { SinCamara, Ocupada, Falla }
pub struct Ojo {
    c: Camara, cruda: Memoria<u8>, con: Memoria<u8>, puntos: Memoria<u32>, hay: bool,
    entera: Memoria<u8>, media: Memoria<u8>, nivel: Memoria<u8>, cuentas: Memoria<i32>, trazos: Memoria<i16>,
    mirada: Mirada, cara: Option<Cara>, rasgos: Rasgos,
}
impl Ojo {
    /// Enciende la primera cámara, en 640 por 480.
    pub fn abre() -> Result<Ojo, Nada> {
        let mut f = [Ficha::NADA; 4];
        if camaras(&mut f).unwrap_or(0) == 0 {
            return Err(Nada::SinCamara);
        }
        // sin comprimir si llega con soltura; si no, en JPEG
        let pide = f[0].medidas().iter().filter(|m| (m.ancho, m.alto) == (640, 480) && (m.formato == YUY2 || m.formato == JPEG))
            .max_by_key(|m| (m.formato == YUY2 && m.ritmo <= 1_000_000) as u8).copied().unwrap_or(Medida { ancho: 640, alto: 480, formato: YUY2, ritmo: 333_333 });
        let c = Camara::enciende(&f[0], pide).map_err(|e| if e == NoVa::Ocupada { Nada::Ocupada } else { Nada::Falla })?;
        let (w, h, tope) = (c.medida.ancho as usize, c.medida.alto as usize, c.medida.tope());
        let nada = Nada::Falla;
        let n = sitio(w / 2, h / 2);
        let con = if c.medida.formato == JPEG { sitio_con_tablas(tope) } else { 0 };
        Ok(Ojo {
            cruda: Memoria::nueva(tope).ok_or(nada)?, con: Memoria::nueva(con).ok_or(nada)?, puntos: Memoria::nueva(w * h).ok_or(nada)?, hay: false,
            entera: Memoria::nueva(w * h).ok_or(nada)?, media: Memoria::nueva((w / 2) * (h / 2)).ok_or(nada)?, nivel: Memoria::nueva((w / 2) * (h / 2)).ok_or(nada)?,
            cuentas: Memoria::nueva(n).ok_or(nada)?, trazos: Memoria::nueva(n).ok_or(nada)?,
            c, mirada: Mirada::default(), cara: None, rasgos: [0; N],
        })
    }
    pub fn medida(&self) -> (i32, i32) { (self.c.medida.ancho as i32, self.c.medida.alto as i32) }
    /// Si ha llegado otra imagen, busca la cara en ella. `None`: todavía no. `Err`: la cámara ya no está.
    pub fn mira(&mut self, ms: u64) -> Result<Option<Option<Cara>>, NoVa> {
        let Some(n) = self.c.imagen(&mut self.cruda)? else { return Ok(None) };
        let (w, h) = (self.c.medida.ancho as usize, self.c.medida.alto as usize);
        // en los puntos, como en un espejo: es lo que se enseña. La cara se busca del derecho
        if self.c.medida.formato == YUY2 {
            if n != self.cruda.len() || !de_yuy2(&self.cruda, &mut self.entera) || !yuy2(&self.cruda, w, true, &mut self.puntos) {
                return Ok(None);
            }
        } else {
            let k = con_tablas(&self.cruda[..n], &mut self.con);
            if k == 0 || !abre_jpeg(&self.con[..k], &mut self.puntos, w) {
                return Ok(None);
            }
            de_puntos(&self.puntos, &mut self.entera);
            self.puntos.chunks_exact_mut(w).for_each(|f| f.reverse());
        }
        self.hay = true;
        self.cara = self.busca(w, h, ms);
        Ok(Some(self.cara))
    }
    fn busca(&mut self, w: usize, h: usize, ms: u64) -> Option<Cara> {
        let entera = Gris::nueva(&self.entera, w, h)?;
        mitad(entera, &mut self.media);
        let media = Gris::nueva(&self.media, w / 2, h / 2)?;
        let c = self.mirada.mira(entera, media, &mut Taller { nivel: &mut self.nivel, cuentas: &mut self.cuentas, trazos: &mut self.trazos }, ms)?;
        self.rasgos = describe(entera, &c);
        Some(c)
    }
    /// La descripción de la cara de la última imagen. Solo vale si la había.
    pub fn rasgos(&self) -> &Rasgos { &self.rasgos }
    pub fn ha_parpadeado(&self, ms: u64) -> bool { self.mirada.parpadeo(ms) }
    /// Dibuja lo que se ve, como en un espejo, con una señal en cada ojo. `false`: todavía no hay imagen.
    pub fn dibuja(&self, p: &mut [u32], paso: usize, en: Hueco, color: u32) -> bool {
        let (w, h) = (self.c.medida.ancho as usize, self.c.medida.alto as usize);
        if !self.hay || en.w == 0 || en.h == 0 || en.x + en.w > paso {
            return false;
        }
        encaja(&self.puntos, w, p, paso, en);
        for o in self.cara.iter().flat_map(|c| [c.izq, c.der]) {
            let (x, y) = ((w as i32 - 1 - (o.0 >> 8)) * en.w as i32 / w as i32, (o.1 >> 8) * en.h as i32 / h as i32);
            for (dx, dy) in (-6..=6).flat_map(|k| [(k, -6), (k, 6), (-6, k), (6, k)]).filter(|(a, b): &(i32, i32)| a.abs() > 2 && b.abs() > 2) {
                let (x, y) = (x + dx, y + dy);
                if (0..en.w as i32).contains(&x) && (0..en.h as i32).contains(&y) && let Some(q) = p.get_mut((en.y + y as usize) * paso + en.x + x as usize) {
                    *q = color;
                }
            }
        }
        true
    }
}
