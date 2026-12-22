//! Lo que necesita un reproductor: el decodificador de MP3 de la casa, y sonar mezclado con los demás programas.
use super::*;

/// El decodificador (`user/lib/zmp3d.c`).
pub struct Mp3(NonNull<c_void>);
impl Mp3 {
    pub fn nuevo() -> Option<Mp3> { NonNull::new(unsafe { mp3d_new() }).map(Mp3) }
    /// Un cuadro. Devuelve (muestras de cada canal, bytes usados, hercios, canales); con 0 bytes usados, no hay más.
    pub fn cuadro(&mut self, b: &[u8], o: &mut [i16; 2304]) -> (usize, usize, u32, usize) {
        let (mut u, mut hz, mut c) = (0, 0, 0);
        // SEGURIDAD: lee dentro de `b` y escribe como mucho 1.152 muestras de dos canales.
        let n = unsafe { mp3d_frame(self.0.as_ptr(), b.as_ptr(), b.len() as c_long, o.as_mut_ptr(), &mut u, &mut hz, &mut c) };
        (n.max(0) as usize, u.max(0) as usize, hz as u32, c as usize)
    }
}
// SEGURIDAD: sale de `mp3d_new`, y nadie más lo tiene.
impl Drop for Mp3 { fn drop(&mut self) { unsafe { free(self.0.as_ptr()) } } }

/// Un sitio propio en la mezcla: suena a la vez que lo que tengan puesto los demás.
#[derive(Default)]
pub struct Flujo(u64);
impl Flujo {
    /// Pone muestras a la cola; dice cuántas (de los dos lados a la vez) han cabido. `adelanto`: cuántas puede haber esperando.
    pub fn mete(&mut self, m: &[[i16; 2]], adelanto: usize) -> usize {
        // SEGURIDAD: se leen los bytes de `m` y se actualiza la posición, que es nuestra.
        let r = unsafe { llama4(80, m.as_ptr() as i64, size_of_val(m) as i64, &raw mut self.0 as i64, adelanto as i64 * 4) };
        r.max(0) as usize / 4
    }
    /// Cuántas faltan por oírse, contando lo que ya tiene la tarjeta.
    pub fn falta(&self) -> u64 { unsafe { llama(83, 2, self.0 as i64) }.max(0) as u64 / 4 }
    /// Callar ya.
    pub fn calla(&mut self) { unsafe { llama(83, 1, 0) }; self.0 = 0; }
}
/// ¿Hay tarjeta de sonido?
pub fn hay() -> bool {
    let mut b = [0u8; 64];
    // SEGURIDAD: caben 64 bytes.
    unsafe { llama(81, b.as_mut_ptr() as i64, 64) != 0 }
}
