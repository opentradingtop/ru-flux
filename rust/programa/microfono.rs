//! El micrófono. Mientras haya uno de estos, el programa lo está escuchando, y el aviso de la barra lo dice.
use crate::llama;

/// Siempre 48 kHz, 16 bits y dos lados, alternados. Se apaga solo al soltarlo.
pub struct Microfono(());
impl Microfono {
    /// `None`: el equipo no tiene entrada de sonido.
    pub fn abre() -> Option<Microfono> {
        // SEGURIDAD: sin punteros.
        (unsafe { llama(84, 0, 0) } >= 0).then_some(Microfono(()))
    }
    /// Lo que haya llegado desde la última vez: cuántas muestras. No espera.
    pub fn lee(&mut self, b: &mut [i16]) -> usize {
        // SEGURIDAD: el sistema escribe como mucho los bytes que mide `b`.
        let r = unsafe { llama(85, b.as_mut_ptr() as i64, size_of_val(b) as i64) };
        usize::try_from(r).map_or(0, |n| (n / 2).min(b.len()))
    }
}
impl Drop for Microfono {
    fn drop(&mut self) {
        let mut b = [0i16; 1024];
        // SEGURIDAD: sin punteros. Después se tira lo que quedara: así la próxima vez empieza de cero.
        unsafe { llama(86, 0, 0) };
        while self.lee(&mut b) != 0 {}
    }
}
