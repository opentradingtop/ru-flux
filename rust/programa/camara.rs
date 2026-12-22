//! Cámaras USB: cuáles hay, encender una e irle pidiendo imágenes.
use crate::llama4;

const N: i64 = 126;
/// Los dos formatos de imagen: sin comprimir, dos bytes por punto, y JPEG.
pub const YUY2: u32 = 0;
pub const JPEG: u32 = 1;
/// Igual que `zmedida` de `user/lib/z.h`. `ritmo`: cada cuánto llega una imagen, en unidades de 100 ns.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Medida { pub ancho: u16, pub alto: u16, pub formato: u32, pub ritmo: u32 }
impl Medida {
    /// Lo más que ocupa una imagen así.
    pub fn tope(&self) -> usize { self.ancho as usize * self.alto as usize * 2 }
}
/// Igual que `zcamara`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Ficha { nombre: [u8; 16], producto: [u8; 64], pub fabricante: u16, pub modelo: u16, pub ocupada: u32, n: u32, medidas: [Medida; 24] }
/// Igual que `zcamara_pide`.
#[repr(C)]
struct Pide { nombre: [u8; 16], m: Medida }
const _: () = assert!(size_of::<Ficha>() == 380 && size_of::<Pide>() == 28);
impl Ficha {
    pub const NADA: Ficha = Ficha { nombre: [0; 16], producto: [0; 64], fabricante: 0, modelo: 0, ocupada: 0, n: 0, medidas: [Medida { ancho: 0, alto: 0, formato: 0, ritmo: 0 }; 24] };
    pub fn nombre(&self) -> &str { crate::hasta_cero(&self.nombre) }
    pub fn producto(&self) -> &str { crate::hasta_cero(&self.producto) }
    pub fn medidas(&self) -> &[Medida] { &self.medidas[..(self.n as usize).min(24)] }
}
/// Las que hay. `Err`: el invitado no puede usarlas.
pub fn camaras(o: &mut [Ficha]) -> Result<usize, ()> {
    // SEGURIDAD: el sistema escribe como mucho `len` fichas con esta misma forma.
    usize::try_from(unsafe { llama4(N, 0, 0, o.as_mut_ptr() as i64, o.len() as i64) }).map(|n| n.min(o.len())).map_err(|_| ())
}
/// La cámara de dentro de un X220 que no aparece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeDentro {
    /// No es un X220, o tiene la cámara a la vista.
    Nada,
    /// La BIOS la tiene desactivada.
    EnLaBios,
    /// No contesta. Se puede buscar.
    Callada,
    Buscando,
    /// Ya se ha buscado, y nada.
    NoEsta,
}
impl DeDentro {
    /// De los bits que da el sistema (`acpi_camara`, en `kernel/acpi.c`).
    pub fn de(n: i64) -> DeDentro {
        match n {
            n if n <= 0 => DeDentro::Nada,
            n if n & 8 != 0 => DeDentro::Buscando,
            n if n & 2 != 0 => DeDentro::EnLaBios,
            n if n & 16 != 0 => DeDentro::NoEsta,
            _ => DeDentro::Callada,
        }
    }
}
/// Cómo está la de dentro; con `busca`, la busca (tarda unos 15 segundos, aparte).
pub fn de_dentro(busca: bool) -> DeDentro {
    // SEGURIDAD: no lleva direcciones.
    DeDentro::de(unsafe { llama4(N, 5, busca as i64, 0, 0) })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoVa {
    /// La está usando otro programa.
    Ocupada,
    /// No se ha dado permiso a este programa.
    SinPermiso,
    /// No se deja encender, o ya no está.
    Falla,
}
/// Una cámara encendida. Se apaga sola al soltarla.
pub struct Camara { n: i64, pub medida: Medida }
impl Camara {
    /// La enciende con lo más parecido a `m` que sepa dar; en `medida` queda lo que hay.
    pub fn enciende(f: &Ficha, m: Medida) -> Result<Camara, NoVa> {
        let mut p = Pide { nombre: f.nombre, m };
        // SEGURIDAD: `p` es la misma estructura que lee y rellena el sistema.
        match unsafe { llama4(N, 1, 0, &raw mut p as i64, 0) } {
            n if n > 0 => Ok(Camara { n, medida: p.m }),
            -16 => Err(NoVa::Ocupada),
            -13 => Err(NoVa::SinPermiso),
            _ => Err(NoVa::Falla),
        }
    }
    /// La última imagen, si es nueva: cuánto ocupa. No espera.
    pub fn imagen(&self, b: &mut [u8]) -> Result<Option<usize>, NoVa> {
        // SEGURIDAD: el sistema escribe como mucho `len` bytes.
        match unsafe { llama4(N, 2, self.n, b.as_mut_ptr() as i64, b.len() as i64) } {
            0 => Ok(None),
            n if n > 0 && n as usize <= b.len() => Ok(Some(n as usize)),
            _ => Err(NoVa::Falla),
        }
    }
}
impl Drop for Camara {
    fn drop(&mut self) {
        // SEGURIDAD: sin punteros.
        unsafe { llama4(N, 3, self.n, 0, 0) };
    }
}
