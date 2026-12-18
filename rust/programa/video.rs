//! Grabar vídeo: AVI con cada imagen en JPEG y, si se quiere, sonido. Lo abren el programa Vídeo, VLC y Windows.
use crate::free;
use core::ffi::{c_char, c_int, c_long, c_void, CStr};

/// Igual que `zavi_t`.
#[repr(C)]
struct Avi { fd: c_int, w: c_int, h: c_int, fps: c_int, sonido: c_int, imagenes: c_int, nidx: c_int, cabe: c_int, movi: c_long, pos: c_long, muestras: c_long, idx: *mut u8 }
const _: () = assert!(size_of::<Avi>() == 64);
unsafe extern "C" {
    fn zavi_open(a: *mut Avi, p: *const c_char, w: c_int, h: c_int, fps: c_int, sonido: c_int) -> c_int;
    fn zavi_frame(a: *mut Avi, j: *const u8, n: c_long) -> c_int;
    fn zavi_audio(a: *mut Avi, s: *const i16, n: c_long) -> c_int;
    fn zavi_close(a: *mut Avi) -> c_int;
    fn z_jpeg_encode(p: *const u32, w: c_int, h: c_int, calidad: c_int, o: *mut *mut u8) -> c_long;
}
/// Con más de esto muchos programas no abren un AVI.
const TOPE: i64 = 1 << 30;
pub const MUESTRAS: u32 = 48000;

/// Un vídeo a medio grabar. Al soltarlo queda cerrado y entero. Con sonido, el tiempo lo marcan las muestras que van: el reloj del equipo y
/// el de la tarjeta no van iguales, y en una grabación larga la imagen y el sonido se irían separando.
pub struct Grabacion { a: Avi, desde: u64, ritmo: u64, oido: u64 }
/// Lo que puede tardar en llegar sonido, en ms. Si tarda más es que han apagado el micrófono, y ese rato va en silencio.
const CALLADO: u64 = 400;
impl Grabacion {
    /// `ritmo`: imágenes por segundo. El sonido es de un solo lado, a `MUESTRAS`.
    pub fn empieza(p: &CStr, (ancho, alto): (u16, u16), ritmo: u32, con_sonido: bool, ahora: u64) -> Option<Grabacion> {
        let nada = Avi { fd: -1, w: 0, h: 0, fps: 0, sonido: 0, imagenes: 0, nidx: 0, cabe: 0, movi: 0, pos: 0, muestras: 0, idx: core::ptr::null_mut() };
        let mut g = Grabacion { a: nada, desde: ahora, ritmo: ritmo.clamp(1, 60) as u64, oido: ahora };
        // SEGURIDAD: `a` es la misma estructura que rellena la biblioteca, y la ruta acaba en cero.
        let r = unsafe { zavi_open(&mut g.a, p.as_ptr(), ancho as c_int, alto as c_int, g.ritmo as c_int, if con_sonido { MUESTRAS as c_int } else { 0 }) };
        (r == 0).then_some(g)
    }
    /// Si ya toca otra imagen. Las de más se pueden tirar sin prepararlas.
    pub fn toca(&self, ahora: u64) -> bool { self.sitio(ahora) >= self.a.imagenes as u64 }
    /// Lo que lleva grabado, en ms.
    fn va(&self, ahora: u64) -> u64 { if self.a.sonido == 0 { ahora - self.desde } else { self.muestras() * 1000 / MUESTRAS as u64 } }
    fn sitio(&self, ahora: u64) -> u64 { self.va(ahora) * self.ritmo / 1000 }
    /// Mete una imagen (JPEG) donde le corresponde por la hora: así el vídeo dura lo mismo que lo grabado aunque falten algunas.
    /// `false`: no se puede escribir más.
    pub fn imagen(&mut self, j: &[u8], ahora: u64) -> bool {
        if self.a.sonido != 0 && ahora - self.oido > CALLADO {
            for _ in 0..(ahora - self.oido) / 10 {
                self.sonido(&[0; MUESTRAS as usize / 100], ahora);
            }
        }
        if j.is_empty() || !self.toca(ahora) {
            return true;
        }
        let faltan = if self.a.imagenes == 0 { 0 } else { self.sitio(ahora) - self.a.imagenes as u64 };
        // SEGURIDAD: `j` son `len` bytes; con 0 no se lee ninguno y vale por la imagen anterior.
        unsafe { (0..faltan).all(|_| zavi_frame(&mut self.a, j.as_ptr(), 0) == 0) && zavi_frame(&mut self.a, j.as_ptr(), j.len() as c_long) == 0 && self.a.pos < TOPE }
    }
    pub fn sonido(&mut self, b: &[i16], ahora: u64) -> bool {
        self.oido = ahora;
        // SEGURIDAD: son `len` muestras.
        b.is_empty() || self.a.sonido == 0 || unsafe { zavi_audio(&mut self.a, b.as_ptr(), b.len() as c_long) == 0 }
    }
    pub fn segundos(&self, ahora: u64) -> u32 { (self.va(ahora) / 1000) as u32 }
    pub fn bytes(&self) -> u64 { self.a.pos as u64 }
    pub fn imagenes(&self) -> u32 { self.a.imagenes as u32 }
    pub fn muestras(&self) -> u64 { self.a.muestras as u64 }
}
impl Drop for Grabacion {
    fn drop(&mut self) {
        // que la imagen dure lo mismo que el sonido: se repite la última
        let faltan = if self.a.sonido == 0 || self.a.imagenes == 0 { 0 } else { self.sitio(0).saturating_sub(self.a.imagenes as u64) };
        // SEGURIDAD: con 0 bytes no se lee ninguno.
        let _ = (0..faltan).all(|_| unsafe { zavi_frame(&mut self.a, core::ptr::dangling(), 0) } == 0);
        // SEGURIDAD: cerrar lo que se abrió; sin abrir, la biblioteca no hace nada. Después, que llegue al disco.
        unsafe { zavi_close(&mut self.a); crate::llama(51, 0, 0) };
    }
}

/// Una imagen en JPEG, en memoria de la biblioteca.
pub struct Jpeg { p: *mut u8, n: usize }
/// Pasa a JPEG una imagen de `w` puntos de ancho. `calidad`, de 1 a 100.
pub fn jpeg(px: &[u32], w: usize, calidad: i32) -> Option<Jpeg> {
    if w == 0 || px.is_empty() || !px.len().is_multiple_of(w) {
        return None;
    }
    let mut p = core::ptr::null_mut();
    // SEGURIDAD: la imagen mide justo `w` por lo que salga, y lo que devuelve es nuestro.
    let n = unsafe { z_jpeg_encode(px.as_ptr(), w as c_int, (px.len() / w) as c_int, calidad, &mut p) };
    (n > 0 && !p.is_null()).then_some(Jpeg { p, n: n as usize })
}
impl core::ops::Deref for Jpeg {
    type Target = [u8];
    // SEGURIDAD: son los `n` bytes que escribió la biblioteca.
    fn deref(&self) -> &[u8] { unsafe { core::slice::from_raw_parts(self.p, self.n) } }
}
impl Drop for Jpeg {
    // SEGURIDAD: la reservó la biblioteca y se suelta una vez.
    fn drop(&mut self) { unsafe { free(self.p.cast::<c_void>()) } }
}
