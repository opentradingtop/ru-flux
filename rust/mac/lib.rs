//! Lo que tienen de particular los MacBook, sin tocar ningún aparato: cómo se habla con su controlador (el SMC: batería y luz del teclado) y
//! con las tres maneras que hay de cambiar el brillo de la pantalla. Los puertos los pone quien llama (`rust/nucleo/mac.rs`), así que se
//! prueba en el Mac con aparatos de mentira. Aquí no hay `unsafe`.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
pub mod nforce;

/// Los puertos de entrada y salida del equipo, y esperar un poco.
pub trait Puertos {
    fn lee(&mut self, puerto: u16) -> u8;
    fn pon(&mut self, puerto: u16, v: u8);
    fn espera_us(&mut self, us: u32);
}
/// No ha contestado, o no tiene lo que se le pide.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Nada;
pub type Resultado<T> = Result<T, Nada>;

// ------------------------------------------------------------------------------------------------ el SMC
const DATOS: u16 = 0x300;
const MANDO: u16 = 0x304;
/// Bits de su estado: tiene un dato para nosotros, no admite nada ahora, y está con una orden.
const HAY: u8 = 1;
const CERRADO: u8 = 2;
const OCUPADO: u8 = 4;
const LEE: u8 = 0x10;
const ESCRIBE: u8 = 0x11;
const COMO_ES: u8 = 0x13;

pub struct Smc<P: Puertos>(pub P);
impl<P: Puertos> Smc<P> {
    /// Hasta que esos bits estén así. `acaba`: si deja de estar con la orden, es que no la entiende o no tiene esa clave.
    fn hasta(&mut self, bits: u8, asi: u8, acaba: bool) -> Resultado<()> {
        let mut pausa = 8;
        for i in 0..40 {
            let e = self.0.lee(MANDO);
            if e & bits == asi {
                return Ok(());
            }
            if e == 0xFF || acaba && i > 2 && e & (OCUPADO | HAY) == 0 {
                return Err(Nada);
            }
            self.0.espera_us(pausa);
            if i >= 20 { pausa = (pausa * 2).min(4000) }
        }
        Err(Nada)
    }
    fn dato(&mut self, v: u8) -> Resultado<()> {
        self.hasta(CERRADO, 0, false)?;
        self.hasta(OCUPADO, OCUPADO, true)?;
        self.0.pon(DATOS, v);
        Ok(())
    }
    fn orden(&mut self, que: u8, clave: &[u8; 4], n: u8) -> Resultado<()> {
        if self.hasta(OCUPADO, 0, false).is_err() {
            // se quedó a medias de otra: una nueva la corta
            self.0.pon(MANDO, LEE);
            self.hasta(OCUPADO, 0, false)?;
        }
        self.hasta(CERRADO, 0, false)?;
        self.0.pon(MANDO, que);
        clave.iter().try_for_each(|c| self.dato(*c))?;
        self.dato(n)
    }
    fn contesta(&mut self, que: u8, clave: &[u8; 4], b: &mut [u8]) -> Resultado<()> {
        self.orden(que, clave, b.len() as u8)?;
        for x in b {
            self.hasta(HAY | OCUPADO, HAY | OCUPADO, true)?;
            *x = self.0.lee(DATOS);
        }
        // hasta que acabe con la orden; si le sobraba algo, se tira
        for _ in 0..64 {
            self.0.espera_us(8);
            match self.0.lee(MANDO) {
                0xFF => return Err(Nada),
                e if e & HAY != 0 => _ = self.0.lee(DATOS),
                e if e & OCUPADO == 0 => return Ok(()),
                _ => {}
            }
        }
        self.hasta(OCUPADO, 0, false)
    }
    pub fn lee<const N: usize>(&mut self, clave: &[u8; 4]) -> Resultado<[u8; N]> {
        let mut b = [0; N];
        self.contesta(LEE, clave, &mut b).map(|()| b)
    }
    fn num16(&mut self, clave: &[u8; 4]) -> Resultado<i32> { self.lee::<2>(clave).map(|b| i16::from_be_bytes(b) as i32) }
    /// Cuántos bytes ocupa una clave, si la tiene.
    pub fn mide(&mut self, clave: &[u8; 4]) -> Resultado<u8> {
        let mut b = [0; 6];
        self.contesta(COMO_ES, clave, &mut b)?;
        if b[0] == 0 { Err(Nada) } else { Ok(b[0]) }
    }
    pub fn escribe(&mut self, clave: &[u8; 4], b: &[u8]) -> Resultado<()> {
        self.orden(ESCRIBE, clave, b.len() as u8)?;
        b.iter().try_for_each(|x| self.dato(*x))?;
        self.hasta(OCUPADO, 0, false)
    }
    /// La luz del teclado, de 0 a 100.
    pub fn luz_teclado(&mut self, tanto: u8) -> Resultado<()> { self.escribe(b"LKSB", &[(tanto.min(100) as u32 * 255 / 100) as u8, 0]) }

    pub fn bateria(&mut self) -> Resultado<Bateria> {
        let hay = self.lee::<1>(b"BNum").map_or(1, |b| b[0]);
        let (queda, llena) = (self.num16(b"B0RM"), self.num16(b"B0FC"));
        // qué está haciendo: lo dice un byte y, si no lo tiene, se deduce de la corriente
        let estado = self.lee::<1>(b"BSIn").ok().map(|b| b[0]);
        let corriente = self.num16(b"B0AC").unwrap_or(0);
        let sin_cable = self.lee::<1>(b"BATP").ok().map(|b| b[0] != 0);
        let cargador = estado.map(|e| e & 2 != 0).or(sin_cable.map(|s| !s)).unwrap_or(corriente >= 0);
        let tanto = match (queda, llena) {
            (Ok(q), Ok(l)) if q >= 0 && l > 0 => (q as i64 * 100 / l as i64).min(100) as u8,
            _ if hay == 0 => 0,
            _ => return Err(Nada),
        };
        let hay = hay != 0 && llena.is_ok_and(|l| l > 0);
        Ok(Bateria { hay, tanto, cargando: hay && cargador && estado.map_or(corriente > 0, |e| e & 1 != 0) && corriente >= 0, cargador, gastando: hay && !cargador })
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bateria { pub hay: bool, pub tanto: u8, pub cargando: bool, pub cargador: bool, pub gastando: bool }

// ------------------------------------------------------------------------------------------------ el brillo
/// El chip que reparte la pantalla entre las dos gráficas de los MacBook Pro de 15 y 17 pulgadas, y que lleva el brillo.
pub struct Gmux<P: Puertos> { p: P, indice: bool, tope: u32 }
const GMUX: u16 = 0x700;
const VERSION: u8 = 0x04;
const BRILLO_TOPE: u8 = 0x70;
const BRILLO: u8 = 0x74;
/// Los de 2012 en adelante: el valor, y a qué sitio se lee o se escribe.
const VALOR: u16 = GMUX + 0xC2;
const PIDE: u16 = GMUX + 0xD0;
const MANDA: u16 = GMUX + 0xD4;
impl<P: Puertos> Gmux<P> {
    /// `None`: este equipo no lo lleva.
    pub fn nuevo(p: P) -> Option<Gmux<P>> {
        let mut g = Gmux { p, indice: false, tope: 0 };
        if (0..3).all(|i| g.p.lee(GMUX + VERSION as u16 + i) == 0xFF) {
            for (i, v) in [(0xCC, 0xAA), (0xCD, 0x55), (0xCE, 0)] {
                g.p.pon(GMUX + i, v);
            }
            if (g.p.lee(GMUX + 0xCC), g.p.lee(GMUX + 0xCD)) != (0xAA, 0x55) {
                return None;
            }
            g.indice = true;
        }
        g.tope = g.lee32(BRILLO_TOPE)? & 0xFF_FFFF;
        (16..0xFF_FFFF).contains(&g.tope).then_some(g)
    }
    pub fn tope(&self) -> u32 { self.tope }
    fn libre(&mut self) -> Option<()> {
        for _ in 0..200 {
            if self.p.lee(MANDA) & 1 == 0 {
                return Some(());
            }
            self.p.lee(PIDE);
            self.p.espera_us(100);
        }
        None
    }
    fn hecho(&mut self) -> Option<()> {
        for _ in 0..200 {
            if self.p.lee(MANDA) & 1 != 0 {
                self.p.lee(PIDE); // enterados
                return Some(());
            }
            self.p.espera_us(100);
        }
        None
    }
    fn lee32(&mut self, sitio: u8) -> Option<u32> {
        let de = if self.indice {
            self.libre()?;
            self.p.pon(PIDE, sitio);
            self.hecho()?;
            VALOR
        } else {
            GMUX + sitio as u16
        };
        Some(u32::from_le_bytes(core::array::from_fn(|i| self.p.lee(de + i as u16))))
    }
    fn pon32(&mut self, sitio: u8, v: u32) -> Option<()> {
        // en los antiguos no hace caso hasta que se escribe el último, que siempre es 0
        let a = if self.indice { VALOR } else { GMUX + sitio as u16 };
        for (i, b) in v.to_le_bytes().into_iter().enumerate() {
            self.p.pon(a + i as u16, b);
        }
        if self.indice {
            self.libre()?;
            self.p.pon(MANDA, sitio);
            self.hecho()?;
        }
        Some(())
    }
    pub fn brillo(&mut self) -> Option<u32> { self.lee32(BRILLO).map(|v| v & 0xFF_FFFF) }
    pub fn pon_brillo(&mut self, v: u32) -> Option<()> { self.pon32(BRILLO, v.min(self.tope)) }
}

/// Los que solo tienen la gráfica de NVIDIA: la luz la lleva la salida de la pantalla. `boot`: el primer registro de la gráfica, que dice
/// cuál es. Devuelve si el tope lo dice otro registro (las más nuevas) o es fijo.
pub fn nvidia(boot: u32) -> Option<Nvidia> {
    match boot >> 20 & 0xFF {
        0xA3 | 0xA5 | 0xA8 | 0xAF => Some(Nvidia { nueva: true }),
        0x50 | 0x84 | 0x86 | 0x92 | 0x94 | 0x96 | 0x98 | 0xA0 | 0xAA | 0xAC => Some(Nvidia { nueva: false }),
        _ => None,
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Nvidia { nueva: bool }
impl Nvidia {
    /// Dónde están el tope y el valor de cada una de las cuatro salidas.
    pub const fn sitios(salida: usize) -> (usize, usize) { (0x61_C080 + salida * 0x800, 0x61_C084 + salida * 0x800) }
    /// Lo que hay puesto y el tope, si esa salida es la de la pantalla.
    pub fn lee(&self, tope: u32, valor: u32) -> Option<(u32, u32)> {
        let (tope, v) = if self.nueva { (tope & 0xFF_FFFF, valor & 0xFF_FFFF) } else { (1025, valor & 0x7FF) };
        (tope >= 16 && v > 0 && v <= tope).then_some((v, tope))
    }
    pub fn escribe(&self, v: u32) -> u32 { if self.nueva { 0xC000_0000 | v } else { 0x8000_0000 | v } }
}

/// Y si no, se le pide al firmware, que lo hace en 16 pasos. No todos lo tienen al arrancar como arranca Ru Flux.
pub struct Firmware<P: Puertos>(P);
impl<P: Puertos> Firmware<P> {
    const DATO: u16 = 0x52F;
    const ORDEN: u16 = 0x52E;
    pub const TOPE: u8 = 15;
    pub fn nuevo(p: P) -> Option<Firmware<P>> {
        let mut f = Firmware(p);
        let ahora = f.lee();
        // se comprueba que hace caso: con uno menos, y como estaba
        let prueba = if ahora > 1 { ahora - 1 } else { ahora + 1 };
        f.pon(prueba);
        let hace_caso = f.lee() == prueba;
        f.pon(ahora);
        (hace_caso && f.lee() == ahora).then_some(f)
    }
    pub fn lee(&mut self) -> u8 {
        self.0.pon(Self::DATO, 3);
        self.0.pon(Self::ORDEN, 0xBF);
        self.0.lee(Self::DATO) >> 4
    }
    pub fn pon(&mut self, v: u8) {
        self.0.pon(Self::DATO, 4 | v.min(Self::TOPE) << 4);
        self.0.pon(Self::ORDEN, 0xBF);
    }
}

/// De 5 a 100, en lo que mida ese aparato. Nunca a cero: no se vería nada.
pub fn nivel(tanto: u32, tope: u32) -> u32 { ((tope as u64 * tanto.clamp(5, 100) as u64 / 100) as u32).max(1) }
pub fn tanto(nivel: u32, tope: u32) -> u32 { ((nivel as u64 * 100 + tope as u64 / 2) / tope.max(1) as u64).clamp(5, 100) as u32 }

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashMap;

    /// Un SMC que tarda, y que se enfada si se le habla cuando no toca.
    #[derive(Default)]
    struct Falso { claves: HashMap<[u8; 4], Vec<u8>>, orden: u8, clave: Vec<u8>, estado: u8, sale: Vec<u8>, faltan: usize, llega: Vec<u8>, tarda: u32, us: u64, mudo: bool, escritas: Vec<([u8; 4], Vec<u8>)> }
    impl Puertos for Falso {
        fn lee(&mut self, p: u16) -> u8 {
            if self.mudo { return 0xFF }
            match p {
                MANDO if self.tarda > 0 => self.estado & OCUPADO | CERRADO,
                MANDO => self.estado,
                DATOS => {
                    assert!(self.estado & HAY != 0 && self.tarda == 0, "se lee sin que haya nada");
                    let v = self.sale.remove(0);
                    if self.sale.is_empty() { self.estado = 0 }
                    self.tarda = 2;
                    v
                }
                _ => panic!("puerto {p:x}"),
            }
        }
        fn pon(&mut self, p: u16, v: u8) {
            if self.mudo { return }
            assert_eq!(self.tarda, 0, "se escribe sin esperar");
            self.tarda = 3;
            if p == MANDO {
                // una orden a mitad de otra solo la corta
                (self.orden, self.estado) = (v, if self.estado & OCUPADO != 0 { 0 } else { OCUPADO });
                self.clave.clear();
                self.faltan = 0;
                return;
            }
            if self.estado & OCUPADO == 0 { panic!("un dato sin orden") }
            if self.clave.len() < 4 { return self.clave.push(v) }
            let c: [u8; 4] = self.clave[..].try_into().unwrap();
            let hay = self.claves.get(&c).cloned();
            match (self.orden, hay) {
                (ESCRIBE, Some(_)) if self.faltan > 0 => {
                    self.llega.push(v);
                    self.faltan -= 1;
                    if self.faltan == 0 {
                        self.estado = 0;
                        let n = core::mem::take(&mut self.llega);
                        self.escritas.push((c, n.clone()));
                        self.claves.insert(c, n);
                    }
                }
                (ESCRIBE, Some(x)) if x.len() == v as usize => self.faltan = v as usize,
                (LEE, Some(x)) => (self.sale, self.estado) = (x, OCUPADO | HAY),
                (COMO_ES, Some(x)) => (self.sale, self.estado) = (vec![x.len() as u8, b'u', b'i', b'8', b' ', 0xD0], OCUPADO | HAY),
                _ => self.estado = 0,
            }
        }
        fn espera_us(&mut self, us: u32) {
            self.us += us as u64;
            self.tarda = self.tarda.saturating_sub(1);
        }
    }
    fn smc(c: &[(&[u8; 4], &[u8])]) -> Smc<Falso> { Smc(Falso { claves: c.iter().map(|(k, v)| (**k, v.to_vec())).collect(), ..Falso::default() }) }

    #[test]
    fn leer_y_escribir() {
        let mut s = smc(&[(b"LKSB", &[0, 0]), (b"FNum", &[2])]);
        assert_eq!(s.lee::<1>(b"FNum"), Ok([2]));
        assert_eq!((s.mide(b"LKSB"), s.mide(b"NOES")), (Ok(2), Err(Nada)));
        assert_eq!(s.lee::<1>(b"FNum"), Ok([2]), "después de una que no está");
        s.luz_teclado(100).unwrap();
        s.luz_teclado(50).unwrap();
        assert_eq!(s.0.escritas, [(*b"LKSB", vec![255, 0]), (*b"LKSB", vec![127, 0])]);
        // pedir menos de lo que hay no descoloca lo siguiente
        assert_eq!(s.lee::<1>(b"LKSB"), Ok([127]));
        assert_eq!(s.lee::<1>(b"FNum"), Ok([2]));
        // si se quedó a medias de una orden, se sigue pudiendo hablar con él
        s.0.tarda = 0;
        s.0.pon(MANDO, LEE);
        assert_eq!(s.lee::<1>(b"FNum"), Ok([2]));
    }
    #[test]
    fn sin_smc_no_se_espera() {
        let mut s = smc(&[]);
        s.0.mudo = true;
        assert_eq!(s.mide(b"LKSB"), Err(Nada));
        assert!(s.0.us < 1000);
        // y uno que se queda ocupado para siempre no cuelga el equipo
        let mut s = smc(&[]);
        s.0.estado = OCUPADO;
        assert_eq!(s.lee::<1>(b"FNum"), Err(Nada));
        assert!(s.0.us < 400_000, "{}", s.0.us);
    }
    #[test]
    fn la_bateria() {
        let b = |queda: i16, llena: i16, estado: u8, ma: i16| {
            let (q, l, m) = (queda.to_be_bytes(), llena.to_be_bytes(), ma.to_be_bytes());
            smc(&[(b"BNum", &[1]), (b"B0RM", &q), (b"B0FC", &l), (b"BSIn", &[estado]), (b"B0AC", &m), (b"BATP", &[(estado & 2 == 0) as u8])]).bateria().unwrap()
        };
        assert_eq!(b(3000, 5000, 0x43, 1200), Bateria { hay: true, tanto: 60, cargando: true, cargador: true, gastando: false });
        assert_eq!(b(5010, 5000, 0x42, 0), Bateria { hay: true, tanto: 100, cargando: false, cargador: true, gastando: false });
        assert_eq!(b(1000, 5000, 0x40, -900), Bateria { hay: true, tanto: 20, cargando: false, cargador: false, gastando: true });
        // sin BSIn ni BATP
        let mut s = smc(&[(b"B0RM", &[4, 0]), (b"B0FC", &[8, 0]), (b"B0AC", &[0xFF, 0])]);
        assert_eq!(s.bateria(), Ok(Bateria { hay: true, tanto: 50, cargando: false, cargador: false, gastando: true }));
        // sin batería puesta, y un equipo que no tiene
        assert!(!smc(&[(b"BNum", &[0])]).bateria().unwrap().hay);
        assert_eq!(smc(&[]).bateria(), Err(Nada));
        assert!(!smc(&[(b"BNum", &[1]), (b"B0RM", &[0, 0]), (b"B0FC", &[0, 0])]).bateria().is_ok_and(|b| b.hay));
    }

    /// El de los puertos sueltos y el de «dime a qué sitio».
    struct Caja { indice: bool, m: [u8; 256], valor: [u8; 4], hecho: bool, tarda: u8, van: Vec<u32> }
    impl Puertos for Caja {
        fn lee(&mut self, p: u16) -> u8 {
            let i = (p - GMUX) as usize;
            match (self.indice, i) {
                (false, 0..0x80) => self.m[i],
                (false, _) => 0xFF,
                (true, 0xCC..=0xCE) => self.m[i],
                (true, 0xC2..=0xC5) => self.valor[i - 0xC2],
                (true, 0xD4) => { self.tarda = self.tarda.saturating_sub(1); (self.hecho && self.tarda == 0) as u8 }
                (true, 0xD0) => { if self.tarda == 0 { self.hecho = false } 0 }
                _ => 0xFF,
            }
        }
        fn pon(&mut self, p: u16, v: u8) {
            let (i, s) = ((p - GMUX) as usize, v as usize);
            match (self.indice, i) {
                (false, 0..0x80) => { self.m[i] = v; if i == 0x77 { self.van.push(u32::from_le_bytes(self.m[0x74..0x78].try_into().unwrap())) } }
                (true, 0xCC..=0xCE) => self.m[i] = v,
                (true, 0xC2..=0xC5) => self.valor[i - 0xC2] = v,
                (true, 0xD0) => { assert!(!self.hecho); self.valor.copy_from_slice(&self.m[s..s + 4]); (self.hecho, self.tarda) = (true, 3) }
                (true, 0xD4) => { assert!(!self.hecho); self.m[s..s + 4].copy_from_slice(&self.valor); self.van.push(u32::from_le_bytes(self.valor)); (self.hecho, self.tarda) = (true, 3) }
                _ => {}
            }
        }
        fn espera_us(&mut self, _: u32) {}
    }
    #[test]
    fn gmux() {
        for indice in [false, true] {
            let mut m = [0u8; 256];
            m[4..7].copy_from_slice(&[1, 9, 35]);
            m[0x70..0x74].copy_from_slice(&82311u32.to_le_bytes());
            m[0x74..0x78].copy_from_slice(&41000u32.to_le_bytes());
            let mut g = Gmux::nuevo(Caja { indice, m, valor: [0; 4], hecho: false, tarda: 0, van: vec![] }).unwrap();
            assert_eq!((g.tope(), g.brillo()), (82311, Some(41000)));
            g.pon_brillo(nivel(100, g.tope())).unwrap();
            assert_eq!(g.brillo(), Some(82311));
            g.pon_brillo(nivel(0, 82311)).unwrap();
            assert_eq!(g.p.van, [82311, 4115]);
        }
        struct Vacio;
        impl Puertos for Vacio { fn lee(&mut self, _: u16) -> u8 { 0xFF } fn pon(&mut self, _: u16, _: u8) {} fn espera_us(&mut self, _: u32) {} }
        assert!(Gmux::nuevo(Vacio).is_none() && Firmware::nuevo(Vacio).is_none());
        struct Ceros;
        impl Puertos for Ceros { fn lee(&mut self, _: u16) -> u8 { 0 } fn pon(&mut self, _: u16, _: u8) {} fn espera_us(&mut self, _: u32) {} }
        assert!(Gmux::nuevo(Ceros).is_none() && Firmware::nuevo(Ceros).is_none());
    }
    #[test]
    fn nvidia_y_firmware() {
        let v = nvidia(0x0AC0_80B1).unwrap(); // 9400M
        assert_eq!((v.lee(0, 0x8000_0200), v.lee(0, 0), v.escribe(1025)), (Some((512, 1025)), None, 0x8000_0401));
        let v = nvidia(0x0AF1_00A2).unwrap(); // 320M
        assert_eq!((v.lee(4000, 0xC000_0000 | 1000), v.lee(0, 5), v.lee(10, 500), v.escribe(7)), (Some((1000, 4000)), None, None, 0xC000_0007));
        assert_eq!((nvidia(0x0E73_00A1), nvidia(0xFFFF_FFFF), nvidia(0)), (None, None, None));
        struct F { dato: u8, nivel: u8 }
        impl Puertos for F {
            fn lee(&mut self, _: u16) -> u8 { self.dato }
            fn pon(&mut self, p: u16, v: u8) {
                if p == 0x52F { self.dato = v } else if v == 0xBF { match self.dato & 15 { 3 => self.dato = self.nivel << 4 | 3, 4 => self.nivel = self.dato >> 4, _ => panic!() } }
            }
            fn espera_us(&mut self, _: u32) {}
        }
        let mut f = Firmware::nuevo(F { dato: 0, nivel: 9 }).unwrap();
        assert_eq!(f.lee(), 9);
        f.pon(15);
        assert_eq!(f.lee(), 15);
    }
    #[test]
    fn porcentajes() {
        for tope in [15u32, 1025, 4000, 82311, 0xFF_FFFE] {
            for t in 5..=100 { assert!(tanto(nivel(t, tope), tope).abs_diff(t) <= if tope < 100 { 7 } else { 1 }, "{t} de {tope}") }
        }
        assert_eq!(nivel(0, 15), 1);
    }
}
