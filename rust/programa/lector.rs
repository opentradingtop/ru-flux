//! El lector de huella. Solo contesta al programa Huella, y con el administrador.
use crate::llama4;
const N: i64 = 133;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Estado { Cerrado, Preparando, Esperando, Leyendo, Falla, SinArchivo }
#[derive(Clone, Copy, Debug)]
pub struct Como {
    /// Hay un lector enchufado.
    pub hay: bool,
    pub estado: Estado,
    /// Cuántas lecturas van: cambia con cada una.
    pub num: u32,
    /// Las líneas distintas de la última, y todas las que mandó.
    pub lineas: u32,
    pub vistas: u32,
    /// Si ha fallado, en qué paso.
    pub paso: u32,
}
pub fn como() -> Como {
    let mut v = [0u32; 6];
    // SEGURIDAD: el sistema escribe 24 bytes.
    let bien = unsafe { llama4(N, 0, v.as_mut_ptr() as i64, 0, 0) } >= 0;
    let estado = match v[1] { 1 => Estado::Preparando, 2 => Estado::Esperando, 3 => Estado::Leyendo, 4 => Estado::Falla, 5 => Estado::SinArchivo, _ => Estado::Cerrado };
    Como { hay: bien && v[0] != 0, estado, num: v[2], lineas: v[3], vistas: v[4], paso: v[5] }
}
/// El lector en marcha. Se deja al soltarlo.
pub struct Lector(());
impl Lector {
    pub fn empieza() -> Option<Lector> {
        // SEGURIDAD: sin punteros.
        (unsafe { llama4(N, 1, 0, 0, 0) } == 0).then_some(Lector(()))
    }
    /// Las líneas de la última lectura: cuántos bytes son.
    pub fn lineas(&self, o: &mut [u8]) -> usize {
        // SEGURIDAD: el sistema escribe como mucho `len` bytes.
        (unsafe { llama4(N, 2, o.as_mut_ptr() as i64, o.len() as i64, 0) }.max(0) as usize).min(o.len())
    }
}
impl Drop for Lector {
    fn drop(&mut self) {
        // SEGURIDAD: sin punteros.
        unsafe { llama4(N, 3, 0, 0, 0) };
    }
}
