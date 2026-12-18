//! Puertos serie por USB, y el GPS que haya en alguno de ellos.
use crate::llama4;
use ru_gps::busca::{parecido, Escucha, Paso, VELOCIDAD};
use ru_gps::Gps;

const N: i64 = 125;
/// Igual que `zserie` de `user/lib/z.h`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Ficha { nombre: [u8; 16], pub fabricante: u16, pub modelo: u16, pub abierto: u32, chip: [u8; 8], producto: [u8; 80] }
const _: () = assert!(size_of::<Ficha>() == 112);
impl Ficha {
    pub const NADA: Ficha = Ficha { nombre: [0; 16], fabricante: 0, modelo: 0, abierto: 0, chip: [0; 8], producto: [0; 80] };
    pub fn nombre(&self) -> &str { crate::hasta_cero(&self.nombre) }
    pub fn chip(&self) -> &str { crate::hasta_cero(&self.chip) }
    pub fn producto(&self) -> &str { crate::hasta_cero(&self.producto) }
}
pub fn puertos(o: &mut [Ficha]) -> usize {
    // SEGURIDAD: el sistema escribe como mucho `len` fichas con esta misma forma.
    (unsafe { llama4(N, 0, 0, o.as_mut_ptr() as i64, o.len() as i64) }.max(0) as usize).min(o.len())
}

/// Un puerto abierto. Se cierra solo.
pub struct Puerto(i64);
/// El aparato ya no está.
#[derive(Debug)]
pub struct Ido;
impl Puerto {
    pub fn abre(f: &Ficha, baudios: u32) -> Option<Puerto> {
        // SEGURIDAD: el nombre son 16 bytes que acaban en cero.
        let n = unsafe { llama4(N, 1, 0, f.nombre.as_ptr() as i64, baudios as i64) };
        (n > 0).then_some(Puerto(n))
    }
    /// Lo que haya llegado; no espera.
    pub fn lee(&self, b: &mut [u8]) -> Result<usize, Ido> {
        // SEGURIDAD: el sistema escribe como mucho `len` bytes.
        let n = unsafe { llama4(N, 2, self.0, b.as_mut_ptr() as i64, b.len() as i64) };
        usize::try_from(n).map(|n| n.min(b.len())).map_err(|_| Ido)
    }
    pub fn velocidad(&self, baudios: u32) -> bool {
        // SEGURIDAD: sin punteros.
        unsafe { llama4(N, 5, self.0, 0, baudios as i64) == 0 }
    }
}
impl Drop for Puerto {
    fn drop(&mut self) {
        // SEGURIDAD: sin punteros.
        unsafe { llama4(N, 4, self.0, 0, 0) };
    }
}

/// Busca el GPS, lo escucha y, si se desenchufa, vuelve a buscar.
pub struct Localizador { pub gps: Gps, abierto: Option<(Puerto, Escucha)>, pub ficha: Ficha, turno: usize, espera: u64, pub hay_puertos: bool }
impl Localizador {
    pub const fn nuevo() -> Localizador { Localizador { gps: Gps::nuevo(), abierto: None, ficha: Ficha::NADA, turno: 0, espera: 0, hay_puertos: false } }
    /// El receptor está y habla.
    pub fn hallado(&self) -> bool { self.abierto.as_ref().is_some_and(|a| a.1.hallado) }
    pub fn baudios(&self) -> Option<u32> { self.abierto.as_ref().map(|a| a.1.baudios()) }
    /// Suelta el puerto hasta la próxima vez.
    pub fn deja(&mut self) { self.abierto = None; self.gps.calla(); (self.turno, self.espera) = (0, 0) }
    /// Hay que llamarla varias veces por segundo. `true`: hay una posición nueva.
    pub fn paso(&mut self, ahora: u64) -> bool {
        let Some((p, e)) = &mut self.abierto else {
            if ahora >= self.espera {
                self.espera = ahora + 500;
                self.elige(ahora);
            }
            return false;
        };
        let (mut b, mut nueva) = ([0; 1024], false);
        loop {
            match p.lee(&mut b) {
                Ok(0) => break,
                Ok(n) => nueva |= self.gps.mete(&b[..n], ahora),
                Err(Ido) => { self.deja(); return false }
            }
        }
        let antes = e.hallado;
        let sigue = match e.paso(&self.gps, ahora) { Paso::Sigue => true, Paso::Velocidad(v) => p.velocidad(v), Paso::Otro => false };
        if antes && !e.hallado {
            self.gps.calla(); // hablaba y se ha callado: lo que sabíamos ya no vale
        }
        if !sigue {
            self.deja();
            self.turno += 1;
        }
        nueva
    }
    fn elige(&mut self, ahora: u64) {
        let mut f = [Ficha::NADA; 16];
        let n = puertos(&mut f);
        let mut valen = [0usize; 16];
        let mut k = 0;
        for nota in (1..=3).rev() {
            for (i, f) in f[..n].iter().enumerate().filter(|f| parecido(f.1.fabricante, f.1.modelo, f.1.producto()) == nota) {
                let _ = f;
                valen[k] = i;
                k += 1;
            }
        }
        self.hay_puertos = k > 0;
        if k == 0 {
            self.turno = 0;
            return;
        }
        self.ficha = f[valen[self.turno % k]];
        match Puerto::abre(&self.ficha, VELOCIDAD) {
            Some(p) => self.abierto = Some((p, Escucha::nueva(ahora))),
            None => self.turno += 1,
        }
    }
}
