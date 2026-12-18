//! Registrar una cara: ir eligiendo, de lo que ve la cámara, las descripciones que se guardan.
use crate::busca::Cara;
use crate::ficha::{MUESTRAS, PIDE};
use crate::rasgos::{parecido, N};

/// Qué pasa con una imagen. Lo que no es `Vale` le dice a quien mira qué tiene que hacer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paso { Vale, Espera, Centrate, Acercate, Alejate, OtraCara }
#[derive(Default)]
pub struct Alta { n: usize, ultima: u64, distinta: u32 }
impl Alta {
    /// Entre cuántas se reparte cada postura: de frente, hacia un lado, hacia el otro y moviéndose un poco.
    pub const POR_POSTURA: usize = MUESTRAS / 4;
    pub fn cuantas(&self) -> usize { self.n }
    pub fn postura(&self) -> usize { self.n / Self::POR_POSTURA }
    pub fn acabada(&self) -> bool { self.n == MUESTRAS }
    /// `ancho` y `alto`: los de la imagen. `r`: su descripción. Si vale, se añade a `o`, que mide `MUESTRAS * N`.
    pub fn mira(&mut self, c: &Cara, ancho: i32, alto: i32, r: &[u8], o: &mut [u8], ms: u64) -> Paso {
        let ((x, y), d) = (c.medio(), c.entre_ojos());
        if self.acabada() || r.len() != N || o.len() != MUESTRAS * N {
            return Paso::Espera;
        }
        if (x * 2 - ancho).abs() * 5 > ancho * 2 || y * 6 < alto || y * 4 > alto * 3 {
            return Paso::Centrate;
        }
        // con los ojos muy juntos no hay bastante dibujo; muy separados, la cara no cabe
        if d * 14 < ancho {
            return Paso::Acercate;
        }
        if d * 5 > ancho {
            return Paso::Alejate;
        }
        if self.n > 0 {
            let de = |i: usize| parecido(&o[i * N..][..N], r).unwrap_or(0);
            // tiene que ser la misma persona que al principio
            if (0..self.n).map(de).max().unwrap_or(0) < PIDE {
                self.distinta += 1;
                if self.distinta > 40 {
                    *self = Alta::default(); // lo que se apuntó al empezar no era una cara, o ha venido otra persona
                }
                return Paso::OtraCara;
            }
            // y no la misma imagen otra vez, salvo que se quede quieta
            let pasa = ms.saturating_sub(self.ultima);
            if pasa < 220 || (de(self.n - 1) > 970 && pasa < 600) {
                return Paso::Espera;
            }
        }
        self.distinta = 0;
        o[self.n * N..][..N].copy_from_slice(r);
        self.n += 1;
        self.ultima = ms;
        Paso::Vale
    }
}
