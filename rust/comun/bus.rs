//! Qué frena al equipo: cuánto pasa por el bus de la memoria, cuánto espera el procesador a que lleguen los datos y cuánto
//! trabaja el disco. Lo que se lee en cada procesador lo mide `rust/nucleo/bus.rs`; aquí está lo que significa.

/// Lo que cuenta el núcleo. Todo son totales desde que se empezó a mirar: se comparan dos lecturas.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Bus {
    /// Qué se sabe medir en este equipo: `TRAFICO`, `ESPERA`, `TOPE`.
    pub sabe: u32,
    /// Millones de datos por segundo de cada canal, y cuántos canales hay.
    pub mts: u32,
    pub canales: u32,
    /// Lo más que puede pasar, en MB por segundo.
    pub tope: u32,
    /// Cuándo se ha leído, en microsegundos.
    pub us: u64,
    /// Bytes que han salido de la memoria y que han entrado.
    pub leidos: u64,
    pub escritos: u64,
    /// Peticiones de los procesadores, de los gráficos y de los demás aparatos.
    pub de_cpu: u64,
    pub de_graficos: u64,
    pub de_aparatos: u64,
    /// Ciclos trabajados por todos los procesadores, y los que han pasado parados esperando a la memoria.
    pub ciclos: u64,
    pub parados: u64,
    /// Disco: microsegundos ocupado, bytes leídos y escritos.
    pub disco_us: u64,
    pub disco_leidos: u64,
    pub disco_escritos: u64,
}
pub const TRAFICO: u32 = 1;
pub const ESPERA: u32 = 2;
pub const TOPE: u32 = 4;
/// Lo que espera a la memoria cada programa.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct EsperaDe { pub pid: i32, pub _r: i32, pub ciclos: u64, pub parados: u64 }

/// Los Intel Core de 2.ª a 6.ª generación cuentan lo que pasa por la memoria (artículo 672689 de Intel).
pub fn cuenta_trafico(familia: u32, modelo: u32) -> bool {
    familia == 6 && matches!(modelo, 0x2A | 0x3A | 0x3C | 0x45 | 0x46 | 0x3D | 0x47 | 0x4E | 0x5E)
}
/// Qué hay que pedirle al primer contador del procesador para saber cuándo espera a la memoria (suceso, máscara y umbral),
/// o 0 si en este no se sabe.
pub fn suceso_espera(familia: u32, modelo: u32) -> u32 {
    match (familia, modelo) {
        // CYCLE_ACTIVITY.STALLS_L2_PENDING: parado del todo y con una lectura que no estaba en sus dos primeras memorias rápidas
        (6, _) if cuenta_trafico(familia, modelo) => 0x0500_05A3,
        // los Core de 1.ª generación (el i3 del Edge): ciclos con una lectura de datos pendiente fuera del núcleo
        (6, 0x25 | 0x2C) => 0x0100_0160,
        _ => 0,
    }
}
/// Dónde están los registros del controlador de memoria, según el puente (0:0.0, registros 48 y 4C).
pub fn registros(lo: u32, hi: u32) -> Option<u64> {
    let v = (hi as u64) << 32 | lo as u64;
    let base = v & 0x7F_FFFF_8000;
    (v & 1 != 0 && base >= 0x1000_0000).then_some(base)
}
/// Velocidad de la memoria en los de 2.ª y 3.ª generación: el multiplicador (5E00 y 5E04) y lo que hay en cada canal (5004 y
/// 5008). Devuelve millones de datos por segundo, canales y MB por segundo como mucho.
pub fn tope(modelo: u32, pedido: u32, multiplicador: u32, canal0: u32, canal1: u32) -> Option<(u32, u32, u32)> {
    let m = multiplicador & 0xFF;
    if !matches!(modelo, 0x2A | 0x3A) || !(3..=19).contains(&m) {
        return None;
    }
    let de_100 = modelo == 0x3A && pedido >> 8 & 1 != 0;
    let mts = if de_100 { m * 200 } else { m * 800 / 3 };
    let canales = [canal0, canal1].iter().filter(|c| **c & 0xFFFF != 0).count() as u32;
    (canales > 0).then(|| (mts, canales, mts * 8 * canales))
}

/// Lo que ha pasado entre dos lecturas, por segundo.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Ritmo {
    /// MB por segundo que salen de la memoria y que entran.
    pub lee: u32,
    pub escribe: u32,
    /// De cada cien partes, cuántas son de los procesadores, de los gráficos y de los aparatos.
    pub partes: [u8; 3],
    /// Tanto por ciento del bus que se usa, si se sabe cuánto cabe.
    pub bus: Option<u8>,
    /// Tanto por ciento del tiempo de trabajo del procesador que se va en esperar a la memoria.
    pub espera: Option<u8>,
    /// Tanto por ciento del tiempo que el disco está ocupado, y MB por segundo.
    pub disco: u8,
    pub disco_lee: u32,
    pub disco_escribe: u32,
}
pub fn por_ciento(parte: u64, total: u64) -> u8 { (parte as u128 * 100 + total as u128 / 2).checked_div(total as u128).unwrap_or(0).min(100) as u8 }
impl Ritmo {
    pub fn entre(a: &Bus, b: &Bus) -> Ritmo {
        let us = b.us.saturating_sub(a.us);
        if us == 0 {
            return Ritmo::default();
        }
        let mb = |x: u64, y: u64| (y.saturating_sub(x) / us).min(u32::MAX as u64) as u32;
        let (lee, escribe) = (mb(a.leidos, b.leidos), mb(a.escritos, b.escritos));
        let p = [b.de_cpu.saturating_sub(a.de_cpu), b.de_graficos.saturating_sub(a.de_graficos), b.de_aparatos.saturating_sub(a.de_aparatos)];
        let todo = p[0] + p[1] + p[2];
        let ciclos = b.ciclos.saturating_sub(a.ciclos);
        Ritmo {
            lee, escribe,
            partes: p.map(|x| por_ciento(x, todo)),
            bus: (b.sabe & TRAFICO != 0 && b.sabe & TOPE != 0).then(|| por_ciento(lee as u64 + escribe as u64, b.tope as u64)),
            espera: (b.sabe & ESPERA != 0).then(|| por_ciento(b.parados.saturating_sub(a.parados), ciclos)),
            disco: por_ciento(b.disco_us.saturating_sub(a.disco_us), us),
            disco_lee: mb(a.disco_leidos, b.disco_leidos),
            disco_escribe: mb(a.disco_escritos, b.disco_escritos),
        }
    }
}

/// Lo que no deja que el equipo vaya más deprisa ahora mismo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Freno {
    Nada,
    /// Todos los procesadores a tope.
    Procesador,
    /// Un procesador a tope y los demás no: el trabajo no se reparte.
    UnNucleo,
    /// El bus de la memoria va casi lleno.
    Bus,
    /// El procesador pasa casi la mitad del tiempo, o más, esperando datos.
    Espera,
    Disco,
    /// Casi no queda memoria libre.
    Lleno,
}
/// `total` y `mayor`: uso de todos los procesadores y del que más trabaja; `libre`: memoria libre. Todo en tanto por ciento.
pub fn freno(r: &Ritmo, total: u8, mayor: u8, libre: u8) -> Freno {
    if libre < 4 {
        Freno::Lleno
    } else if r.bus.is_some_and(|b| b >= 65) {
        Freno::Bus // por los mandos y los refrescos, de ahí para arriba ya se hace cola
    } else if mayor >= 80 && r.espera.is_some_and(|e| e >= 45) {
        Freno::Espera
    } else if total >= 85 {
        Freno::Procesador
    } else if r.disco >= 70 {
        Freno::Disco
    } else if mayor >= 90 {
        Freno::UnNucleo
    } else {
        Freno::Nada
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn equipos() {
        assert!(cuenta_trafico(6, 0x2A) && !cuenta_trafico(6, 0x25) && !cuenta_trafico(15, 0x2A) && !cuenta_trafico(6, 0x8E));
        assert_eq!((suceso_espera(6, 0x2A), suceso_espera(6, 0x25), suceso_espera(6, 0x97), suceso_espera(0x17, 0x2A)), (0x0500_05A3, 0x0100_0160, 0, 0));
        assert_eq!(registros(0xFED1_0001, 0), Some(0xFED1_0000));
        assert_eq!((registros(0xFED1_0000, 0), registros(1, 0), registros(0xFFFF_FFFF, 0xFFFF_FFFF)), (None, None, Some(0x7F_FFFF_8000)));
    }
    #[test]
    fn velocidad() {
        // X220 con dos módulos de 8 GB DDR3-1333: 21,3 GB/s
        assert_eq!(tope(0x2A, 5, 5, 0x20, 0x20), Some((1333, 2, 21328)));
        assert_eq!(tope(0x2A, 5, 5, 0x20, 0), Some((1333, 1, 10664)));
        assert_eq!(tope(0x3A, 0x108, 8, 0, 0x20), Some((1600, 1, 12800)));
        assert_eq!((tope(0x2A, 0, 0, 1, 1), tope(0x2A, 0, 5, 0, 0), tope(0x3C, 5, 5, 1, 1), tope(0x2A, 0xFFFF_FFFF, 0xFFFF_FFFF, 1, 1)), (None, None, None, None));
    }
    #[test]
    fn ritmo_y_freno() {
        let a = Bus { sabe: TRAFICO | ESPERA | TOPE, mts: 1333, canales: 2, tope: 21328, us: 1_000_000, leidos: 5 << 30, ..Bus::default() };
        let mut b = Bus { us: 2_000_000, leidos: a.leidos + 6_000_000_000, escritos: 2_000_000_000, de_cpu: 60, de_graficos: 30, de_aparatos: 10, ciclos: 1000, parados: 300, disco_us: 250_000, disco_leidos: 20_000_000, ..a };
        let r = Ritmo::entre(&a, &b);
        assert_eq!(r, Ritmo { lee: 6000, escribe: 2000, partes: [60, 30, 10], bus: Some(38), espera: Some(30), disco: 25, disco_lee: 20, disco_escribe: 0 });
        assert_eq!(freno(&r, 20, 40, 50), Freno::Nada);
        assert_eq!(freno(&r, 30, 99, 50), Freno::UnNucleo);
        assert_eq!(freno(&r, 90, 99, 50), Freno::Procesador);
        assert_eq!(freno(&r, 90, 99, 2), Freno::Lleno);
        assert_eq!(freno(&Ritmo { disco: 90, ..r }, 30, 40, 50), Freno::Disco);
        assert_eq!(freno(&Ritmo { espera: Some(60), ..r }, 60, 99, 50), Freno::Espera);
        assert_eq!(freno(&Ritmo { espera: Some(60), ..r }, 5, 20, 50), Freno::Nada); // espera, pero casi no hay trabajo
        assert_eq!(freno(&Ritmo { bus: Some(80), ..r }, 60, 99, 50), Freno::Bus);
        // un equipo que no mide nada, y dos lecturas iguales o al revés
        b.sabe = 0;
        let r = Ritmo::entre(&a, &b);
        assert_eq!((r.bus, r.espera), (None, None));
        assert_eq!((Ritmo::entre(&a, &a), Ritmo::entre(&b, &a)), (Ritmo::default(), Ritmo::default()));
    }
}
