//! Seguir a quien está delante de una imagen a la siguiente: buscar por toda la imagen cuesta; mirar donde estaba, casi nada.
use crate::busca::{busca, sigue, Cara, Taller};
use crate::imagen::Gris;
use crate::parpadeo::Parpadeo;

#[derive(Default)]
pub struct Mirada { cara: Option<Cara>, perdida: u32, parpadeo: Parpadeo, sin_nadie: u64 }
impl Mirada {
    pub fn parpadeo(&self, ms: u64) -> bool { self.parpadeo.visto(ms) }
    /// Otra imagen: la cara que hay. Si no se ve (los ojos cerrados, una mano), se recuerda un momento dónde estaba.
    pub fn mira(&mut self, entera: Gris, media: Gris, t: &mut Taller, ms: u64) -> Option<Cara> {
        let antes = self.cara;
        if let Some(a) = antes {
            let c = sigue(entera, &a);
            let donde = c.unwrap_or(a);
            self.parpadeo.mira(entera, &donde, ms);
            if c.is_some() {
                (self.cara, self.perdida) = (c, 0);
                return c;
            }
            self.perdida += 1;
            if self.perdida < 8 {
                return None;
            }
        }
        // sin nadie delante no hace falta mirar tan a menudo: deja libre el procesador
        if ms < self.sin_nadie {
            return None;
        }
        self.parpadeo = Parpadeo::nuevo();
        let mut o = [Cara::NADA; 1];
        self.cara = (busca(entera, media, t, &mut o) > 0).then_some(o[0]);
        self.perdida = 0;
        if self.cara.is_none() {
            self.sin_nadie = ms + 200;
        }
        self.cara
    }
}
