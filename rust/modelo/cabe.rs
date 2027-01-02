//! Antes de descargar o abrir un modelo: ¿cabe en este equipo?, ¿a qué velocidad irá? Para contestar cada palabra hay que leer
//! todos los pesos de la memoria, así que la velocidad sale de lo que ocupa el modelo y de lo que el equipo es capaz de leer y
//! multiplicar por segundo, que se mide de verdad (`mide`, con la misma cuenta que usa el modelo). Los de expertos hay que tenerlos
//! enteros en la memoria, pero para cada palabra se lee solo una parte.
use crate::cuadrilla::Cuadrilla;
use crate::pesos::{por, Entrada, Tipo};
use alloc::vec::Vec;

/// Lo que tiene el equipo. Todo en MB.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Equipo {
    pub memoria: u32,
    pub libre: u32,
    /// Sitio en el disco donde se guardan, y lo más que puede ocupar un archivo en él (0: lo que sea).
    pub disco: u32,
    pub tope_archivo: u32,
    /// Lo que lee y multiplica, en MB por segundo. 0 si no se ha medido.
    pub ritmo: u32,
}
/// Lo que se sabe de un modelo. Solo `archivo` es imprescindible; lo demás se calcula por lo alto si es 0.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Pide {
    /// Bytes.
    pub archivo: u64,
    pub parametros: u64,
    /// Bytes para recordar cada ficha, y para trabajar.
    pub por_ficha: u32,
    pub de_paso: u32,
    /// Lo más que admite recordar.
    pub contexto: u32,
    /// Ya está en el disco.
    pub esta: u32,
    /// Los bytes que se leen para cada palabra, si es de expertos. 0: el archivo entero.
    pub por_palabra: u64,
}
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cabe {
    Bien = 0,
    /// Cabe, pero deja poca memoria para lo demás.
    Justo = 1,
    /// Cabe, pero dirá menos de tres fichas por segundo: más despacio de lo que se lee.
    Lento = 2,
    /// Cabría cerrando otros programas.
    Cerrando = 3,
    /// Ni con todo cerrado.
    No = 4,
    /// No hay sitio en el disco.
    SinDisco = 5,
    /// El disco no admite archivos tan grandes.
    MuyGrande = 6,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Juicio {
    pub cabe: Cabe,
    /// Memoria que necesita, en MB.
    pub necesita: u32,
    /// Palabras (fichas) por segundo, en décimas. 0 si no se sabe.
    pub decimas: u32,
    /// Cuántas fichas se podrán recordar.
    pub fichas: u32,
}
/// Lo que se deja siempre para el sistema y el escritorio (también en `lo_frase`, en `user/apps/lumen/local.c`).
const SISTEMA: u64 = 350;
/// Con menos no se puede ni conversar.
const POCAS: u64 = 1024;
const MUCHAS: u64 = 8192;

pub fn juzga(e: &Equipo, p: &Pide) -> Juicio {
    let mb = |b: u64| b.div_ceil(1 << 20);
    let parametros = if p.parametros > 0 { p.parametros } else { p.archivo * 8 / 5 };
    // sin abrirlo no se sabe cuánto recuerda: los pequeños rondan 15 KB por ficha y los de 7.000 millones, 75
    let por_ficha = if p.por_ficha > 0 { p.por_ficha as u64 } else { 12_000 + parametros / 110_000 };
    let de_paso = if p.de_paso > 0 { mb(p.de_paso as u64) } else { 60 };
    let pesos = mb(p.archivo) + de_paso;
    let techo = if p.contexto > 0 { (p.contexto as u64).min(MUCHAS) } else { MUCHAS };
    let con = |f: u64| pesos + mb(por_ficha * f);
    let (libre, memoria) = (e.libre as u64, e.memoria as u64);
    // recordar todo lo que se pueda sin pasar de la mitad de lo que queda libre
    let mut fichas = techo;
    while fichas > POCAS && con(fichas) + SISTEMA > libre {
        fichas = (fichas / 2).max(POCAS);
    }
    fichas = fichas.min(techo);
    let necesita = con(fichas);
    let lee = if p.por_palabra > 0 { p.por_palabra } else { p.archivo };
    let decimas = if e.ritmo > 0 && lee > 0 { (e.ritmo as u64 * 10 * 9 / 10 / mb(lee).max(1)).min(9999) as u32 } else { 0 };
    let cabe = if necesita + SISTEMA > memoria {
        Cabe::No
    } else if p.esta == 0 && e.tope_archivo > 0 && mb(p.archivo) > e.tope_archivo as u64 {
        Cabe::MuyGrande
    } else if p.esta == 0 && mb(p.archivo) + 50 > e.disco as u64 {
        Cabe::SinDisco
    } else if necesita + 100 > libre {
        Cabe::Cerrando
    } else if decimas > 0 && decimas < 30 {
        Cabe::Lento
    } else if necesita + SISTEMA > libre {
        Cabe::Justo
    } else {
        Cabe::Bien
    };
    Juicio { cabe, necesita: necesita.min(u32::MAX as u64) as u32, decimas, fichas: fichas as u32 }
}

/// Lo mismo que `Pide::por_palabra` cuando aún no se tiene el archivo y solo se sabe su clase y su tamaño.
pub fn se_lee(clase: &str, parametros: u64, archivo: u64) -> u64 {
    archivo / 100 * match clase {
        "gpt-oss" if parametros < 50_000_000_000 => 21, // el de 20B: contestan 4 expertos de 32
        "gpt-oss" => 6, // el de 120B: 4 de 128
        "qwen3moe" => 10, // 8 de 128
        _ => 0,
    }
}

/// Un trozo de pesos de mentira para medir. Tiene que ser mayor que la memoria rápida del procesador (3 a 8 MB).
pub fn muestra(mb: usize) -> Vec<u8> {
    let k = Tipo::Q4K.bytes(2048);
    alloc::vec![0x35; mb * (1 << 20) / k * k]
}
/// Multiplica una vez toda la muestra, entre todos. `(bytes, resultado)`: el resultado es para que la cuenta no se pueda saltar.
pub fn mide(cu: &Cuadrilla, m: &[u8]) -> (u64, u32) {
    let k = Tipo::Q4K.bytes(2048);
    let mut x = Entrada::default();
    x.pon(&alloc::vec![0.5; 2048]);
    let suma = core::sync::atomic::AtomicU32::new(0);
    cu.reparte(m.len() / k, 64, &|a, b| {
        let mut s = 0.0;
        for f in m[a * k..b * k].chunks_exact(k) {
            s += por(Tipo::Q4K, f, &x);
        }
        suma.fetch_add(s.to_bits(), core::sync::atomic::Ordering::Relaxed);
    });
    (m.len() as u64, suma.into_inner())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn equipos_de_verdad() {
        // el X220 con 16 GB y el Edge con 8; los dos leen unos 10 y 5 GB por segundo
        let x220 = Equipo { memoria: 16000, libre: 14500, disco: 40000, tope_archivo: 4095, ritmo: 10000 };
        let edge = Equipo { memoria: 7800, libre: 6500, disco: 2000, tope_archivo: 4095, ritmo: 4000 };
        let q = |gb: f64, params: f64| Pide { archivo: (gb * 1e9) as u64, parametros: (params * 1e9) as u64, contexto: 32768, ..Pide::default() };
        let j = juzga(&x220, &q(1.1, 1.8));
        assert_eq!((j.cabe, j.fichas), (Cabe::Bien, 8192));
        assert!((70..100).contains(&j.decimas) && j.necesita < 1500, "{j:?}");
        assert_eq!(juzga(&x220, &q(4.7, 8.0)).cabe, Cabe::MuyGrande); // no cabe en un disco FAT32
        assert_eq!(juzga(&Equipo { tope_archivo: 0, ..x220 }, &q(4.7, 8.0)).cabe, Cabe::Lento);
        assert_eq!(juzga(&Equipo { tope_archivo: 0, ..x220 }, &q(20.0, 32.0)).cabe, Cabe::No);
        assert_eq!(juzga(&x220, &q(20.0, 32.0)).cabe, Cabe::No); // primero, que no hay memoria para él
        assert_eq!(juzga(&edge, &q(2.4, 4.0)).cabe, Cabe::SinDisco);
        assert_eq!(juzga(&edge, &Pide { esta: 1, ..q(2.4, 4.0) }).cabe, Cabe::Lento);
        assert_eq!(juzga(&Equipo { libre: 2400, ritmo: 0, ..edge }, &Pide { esta: 1, ..q(2.4, 4.0) }).cabe, Cabe::Cerrando);
        // con poca memoria libre recuerda menos en vez de no caber
        let j = juzga(&Equipo { libre: 1650, ..x220 }, &q(1.1, 1.8));
        assert!(j.fichas < 8192 && matches!(j.cabe, Cabe::Bien | Cabe::Justo), "{j:?}");
        // GPT-OSS 20B: ocupa 12 GB pero lee 2,6 para cada palabra
        let oss = Pide { esta: 1, por_palabra: se_lee("gpt-oss", 20_900_000_000, 12_109_566_624), ..q(12.11, 20.9) };
        let j = juzga(&x220, &oss);
        assert!(j.cabe == Cabe::Bien && (30..45).contains(&j.decimas) && j.necesita > 11_500, "{j:?}");
        assert_eq!((juzga(&x220, &Pide { por_palabra: 0, ..oss }).cabe, juzga(&edge, &oss).cabe), (Cabe::Lento, Cabe::No));
        // cosas raras no rompen nada
        juzga(&Equipo::default(), &Pide::default());
        juzga(&x220, &Pide { archivo: 1 << 50, parametros: 1 << 50, por_ficha: u32::MAX, de_paso: u32::MAX, contexto: 1, esta: 1, por_palabra: u64::MAX });
    }
}
