//! La red por cable de los Mac de 2009 y 2010: va dentro del chipset de NVIDIA (MCP79 y MCP89, "nForce"). Aquí está cómo se arranca, cómo
//! se lee el cable (el chip que lo lleva, el PHY, se maneja por dos registros) y cómo son los avisos que se cruzan con ella. La memoria y
//! los registros los pone quien llama (`rust/nucleo/nforce.rs`). No hay documentación del fabricante: los números son los que usan los
//! sistemas libres que la conocen; el código es propio.

/// Los registros de la tarjeta, y esperar un poco.
pub trait Tarjeta {
    fn lee(&self, r: usize) -> u32;
    fn pon(&self, r: usize, v: u32);
    fn espera_us(&self, us: u32);
}

/// Los modelos que se conocen: los cuatro números del MCP79 (9400M) y el del MCP89 (320M).
pub fn es(id: (u16, u16)) -> bool { id.0 == 0x10DE && matches!(id.1, 0x0AB0..=0x0AB3 | 0x0D7D) }

// Los registros
const AVISOS: usize = 0x000;
const QUE_AVISA: usize = 0x004;
const PREPARA6: usize = 0x008;
const CADA_CUANTO: usize = 0x00C;
const REINICIO: usize = 0x034;
const VARIOS: usize = 0x080;
const SALIDA: usize = 0x084;
const SALIDA_ESTADO: usize = 0x088;
const FILTRO: usize = 0x08C;
const TAMANO: usize = 0x090;
const ENTRADA: usize = 0x094;
const ENTRADA_ESTADO: usize = 0x098;
const RANURA: usize = 0x09C;
const ESPERA_SALIDA: usize = 0x0A0;
const ESPERA_ENTRADA: usize = 0x0A4;
const MAC: [usize; 2] = [0x0A8, 0x0AC];
const GRUPO: [usize; 2] = [0x0B0, 0x0B4];
const GRUPO_MASCARA: [usize; 2] = [0x0B8, 0x0BC];
const CONEXION: usize = 0x0C0;
const LISTA_SALIDA: [usize; 2] = [0x100, 0x148];
const LISTA_ENTRADA: [usize; 2] = [0x104, 0x14C];
const LISTAS: usize = 0x108;
const SONDEO: usize = 0x10C;
const VELOCIDAD: usize = 0x110;
const PREPARA5: usize = 0x130;
const MARCA_SALIDA: usize = 0x13C;
const MANDO: usize = 0x144;
const PAUSA: usize = 0x170;
const PHY_ESTADO: usize = 0x180;
const PHY_AVISA: usize = 0x184;
const ADAPTADOR: usize = 0x188;
const PHY_RITMO: usize = 0x18C;
const PHY_ORDEN: usize = 0x190;
const PHY_DATO: usize = 0x194;
const DESPERTAR: usize = 0x200;
const ENERGIA: usize = 0x26C;
const ENERGIA2: usize = 0x600;

/// Bits de `MANDO`: hay algo que mandar, en marcha, parada, reinicio; y la forma larga de los avisos.
const MANDA: u32 = 1;
const EN_MARCHA: u32 = 2;
const PARADA: u32 = 4;
const REINICIA: u32 = 0x10;
const FORMA: u32 = 0xC0_2200;
/// En `ENERGIA2`: lo que tiene parados los relojes, y el PHY en reinicio.
const DORMIDA: u32 = 0x0F11;
const PHY_REINICIO: u32 = 4;
/// En `CONEXION`: así va unido el PHY que llega a mil. Lo deja puesto el firmware.
const DE_MIL: u32 = 0x1000_0000;

// Los avisos: cuatro palabras (dirección alta y baja, etiqueta, y bits con la longitud)
const SUYO: u32 = 1 << 31;
const MAL: u32 = 1 << 30;
const VALE: u32 = 1 << 29;
const ULTIMO: u32 = 1 << 29;
const CUANTO: u32 = 0x3FFF;
/// Bits 18 a 24: en qué está mal. El 24, que el paquete no acababa en un byte justo: vale, y con el 25 le sobra uno.
const QUE_MAL: u32 = 0x7F << 18;
const NO_JUSTO: u32 = 1 << 24;
const LE_SOBRA: u32 = 1 << 25;

/// Un hueco para recibir, y un paquete para mandar. La última palabra es la que lo da: va después de las otras.
pub fn hueco(donde: u64, cabe: usize) -> [u32; 4] { [(donde >> 32) as u32, donde as u32, 0, SUYO | cabe as u32 & CUANTO] }
pub fn paquete(donde: u64, n: usize) -> [u32; 4] { [(donde >> 32) as u32, donde as u32, 0, SUYO | ULTIMO | (n as u32 - 1) & CUANTO] }
/// ¿Lo tiene todavía la tarjeta?
pub fn pendiente(ultima: u32) -> bool { ultima & SUYO != 0 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Llega { Nada, Malo, Paquete(usize) }
pub fn llega(ultima: u32) -> Llega {
    if pendiente(ultima) {
        return Llega::Nada;
    }
    let n = (ultima & CUANTO) as usize;
    let n = match (ultima & VALE != 0, ultima & MAL != 0) {
        (false, _) => 0,
        (true, false) => n,
        (true, true) if ultima & QUE_MAL == NO_JUSTO => n.saturating_sub((ultima & LE_SOBRA != 0) as usize),
        _ => 0,
    };
    if n < 14 { Llega::Malo } else { Llega::Paquete(n) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Enlace { pub mbps: u16, pub entero: bool }
/// Qué se ha acordado por el cable, con lo que ofrecen los dos lados (registros 4, 5, 9 y 10 del PHY).
fn acordado(yo: u16, el: u16, yo_mil: u16, el_mil: u16) -> Enlace {
    if yo_mil & 0x200 != 0 && el_mil & 0x800 != 0 {
        return Enlace { mbps: 1000, entero: true };
    }
    let los_dos = yo & el;
    [(0x100, 100, true), (0x80, 100, false), (0x40, 10, true)].into_iter().find(|x| los_dos & x.0 != 0).map_or(Enlace { mbps: 10, entero: false }, |x| Enlace { mbps: x.1, entero: x.2 })
}

/// Dónde están las listas de avisos (dirección, cuántos) y cuánto cabe en cada hueco.
#[derive(Clone, Copy)]
pub struct Listas { pub entra: (u64, u32), pub sale: (u64, u32), pub cabe: u32 }

pub struct Nforce<T: Tarjeta> { pub t: T, pub mac: [u8; 6], phy: u8, pub que_phy: u32, es_8211c: bool, enlace: Option<Enlace> }
impl<T: Tarjeta> Nforce<T> {
    /// La para (el firmware puede haberla dejado andando), la despierta y lee quién es. `None`: no hay nada al otro lado.
    pub fn nueva(t: T) -> Option<Nforce<T>> {
        let mut s = Nforce { t, mac: [0; 6], phy: 0, que_phy: 0, es_8211c: false, enlace: None };
        s.t.pon(QUE_AVISA, 0);
        s.despierta();
        s.para();
        let (a, b) = (s.t.lee(MAC[0]).to_le_bytes(), s.t.lee(MAC[1]).to_le_bytes());
        s.mac = [a[0], a[1], a[2], a[3], b[0], b[1]];
        s.reinicia();
        // que no mire ella el PHY a la vez que nosotros
        [PHY_AVISA, ADAPTADOR].iter().for_each(|&r| s.t.pon(r, 0));
        s.t.pon(PHY_RITMO, 0x105);
        s.busca_phy().then_some(s)
    }
    /// Los números de verdad no son de grupo ni todo ceros o unos.
    pub fn mac_vale(&self) -> bool { self.mac[0] & 1 == 0 && self.mac != [0; 6] }
    fn cambia(&self, r: usize, quita: u32, pon: u32) { self.t.pon(r, self.t.lee(r) & !quita | pon) }
    fn hasta(&self, r: usize, bits: u32, asi: u32, us: u32) -> bool {
        (0..us / 10).any(|_| self.t.lee(r) & bits == asi || { self.t.espera_us(10); false })
    }
    fn despierta(&self) {
        let v = self.t.lee(ENERGIA2);
        self.t.pon(ENERGIA2, v & !(DORMIDA | PHY_REINICIO));
        if v & (DORMIDA | PHY_REINICIO) != 0 { self.t.espera_us(25_000) }
        if self.t.lee(ENERGIA) & 0x8000 == 0 {
            self.cambia(ENERGIA, 0, 0x8000);
            self.t.espera_us(10);
            self.cambia(ENERGIA, 0, 0x100);
        }
        self.t.pon(DESPERTAR, 0);
    }
    /// Que no mande ni reciba, y que haya acabado con lo que tenía entre manos.
    pub fn para(&self) {
        self.cambia(ENTRADA, 1, 0);
        self.cambia(SALIDA, 1, 0);
        let _ = self.hasta(ENTRADA_ESTADO, 1, 0, 50_000) & self.hasta(SALIDA_ESTADO, 1, 0, 50_000);
        self.t.pon(VELOCIDAD, 0);
        self.cambia(SONDEO, !0x8000, 0);
    }
    /// La parte de Ethernet, desde cero. Se lleva por delante quién es, y quizá cómo va unido el PHY: se guarda.
    fn reinicia(&self) {
        self.t.pon(MANDO, PARADA | REINICIA | FORMA);
        let guarda = [MAC[0], MAC[1], SONDEO, CONEXION].map(|r| (r, self.t.lee(r)));
        for v in [0xF3, 0] {
            self.t.pon(REINICIO, v);
            self.t.espera_us(64);
        }
        guarda.iter().for_each(|&(r, v)| self.t.pon(r, v));
        self.t.pon(MANDO, PARADA | FORMA);
    }

    // el PHY
    fn phy_va(&self, orden: u32) -> bool {
        self.t.pon(PHY_ORDEN, orden);
        self.hasta(PHY_ORDEN, 0x8000, 0, 10_000) && self.t.lee(PHY_ESTADO) & 1 == 0
    }
    fn phy_libre(&self) {
        self.t.pon(PHY_ESTADO, 7);
        if self.t.lee(PHY_ORDEN) & 0x8000 != 0 {
            self.t.pon(PHY_ORDEN, 0x8000);
            self.t.espera_us(100);
        }
    }
    fn phy_lee_de(&self, phy: u8, r: u32) -> Option<u16> {
        self.phy_libre();
        self.phy_va((phy as u32) << 5 | r).then(|| self.t.lee(PHY_DATO) as u16)
    }
    fn phy_lee(&self, r: u32) -> u16 { self.phy_lee_de(self.phy, r).unwrap_or(0) }
    fn phy_pon(&self, r: u32, v: u16) {
        self.phy_libre();
        self.t.pon(PHY_DATO, v as u32);
        self.phy_va((self.phy as u32) << 5 | 0x400 | r);
    }
    fn busca_phy(&mut self) -> bool {
        let hay = (1..32).chain([0]).find_map(|p| {
            let (a, b) = (self.phy_lee_de(p, 2)?, self.phy_lee_de(p, 3)?);
            (!matches!((a, b), (0, 0) | (0xFFFF, _) | (_, 0xFFFF))).then_some((p, (a as u32) << 16 | b as u32))
        });
        let Some((phy, que)) = hay else { return false };
        (self.phy, self.que_phy) = (phy, que);
        // Realtek 8211: hay varias tandas, y la C necesita un ajuste. Algunos no dicen el fabricante (la primera mitad es cero)
        self.es_8211c = que & 0xFFF0 == 0xC910 && (que & 0xF == 3 || self.phy_lee(0x17) & 1 != 0);
        true
    }
    /// Enciende el PHY y le hace acordar otra vez la velocidad con el otro lado: tarda un par de segundos.
    fn negocia(&self) {
        let mil = self.t.lee(CONEXION) & DE_MIL != 0 && self.phy_lee(1) & 0x100 != 0;
        self.phy_pon(0, self.phy_lee(0) & !0x0C00); // ni apagado ni aislado
        self.phy_pon(4, 0x01E1);
        if self.phy_lee(1) & 0x100 != 0 { self.phy_pon(9, self.phy_lee(9) & !0x300 | (mil as u16) << 9) }
        self.phy_pon(0, 0x1200);
    }
    /// Reinicia el PHY por su patilla. El 8211C pierde con eso un ajuste sin el que no va bien.
    fn phy_de_cero(&self) {
        self.cambia(ENERGIA2, 0, PHY_REINICIO);
        self.t.espera_us(25_000);
        self.cambia(ENERGIA2, PHY_REINICIO, 0);
        self.t.espera_us(25_000);
        if self.es_8211c {
            self.phy_pon(0x11, self.phy_lee(0x11) | 8);
            self.phy_pon(0x1F, 5); // sus registros de la página 5
            self.phy_pon(1, self.phy_lee(1) | 0x200);
            self.phy_pon(0x1F, 0);
        }
    }
    /// Lo mismo que `negocia`, con el PHY recién reiniciado. Por si se ha quedado atascado.
    pub fn insiste(&mut self) {
        self.phy_de_cero();
        self.negocia();
    }

    /// La deja lista para trabajar con esas listas, ya llenas. Empieza a mover paquetes cuando haya cable (`mira`).
    /// `false`: ha hecho todo, pero no ha dicho que esté en marcha.
    pub fn prepara(&mut self, l: &Listas) -> bool {
        self.para();
        self.enlace = None;
        [PREPARA6, ADAPTADOR, PHY_AVISA].iter().for_each(|&r| self.t.pon(r, 0));
        self.t.pon(PAUSA, 0x0FFF_0080); // sin pedirle a nadie que se calle
        self.t.pon(MANDO, PARADA | REINICIA | FORMA);
        self.t.espera_us(10);
        self.t.pon(MANDO, PARADA | FORMA);
        let m = self.mac.map(u32::from);
        self.t.pon(MAC[0], m[0] | m[1] << 8 | m[2] << 16 | m[3] << 24);
        self.t.pon(MAC[1], m[4] | m[5] << 8);
        // de grupo, ninguna: a todos (ff:ff:…) entra siempre
        for (r, v) in GRUPO.into_iter().chain(GRUPO_MASCARA).zip([1, 0, !0, 0xFFFF]) { self.t.pon(r, v) }
        for (r, (d, _)) in [(LISTA_ENTRADA, l.entra), (LISTA_SALIDA, l.sale)] {
            self.t.pon(r[1], (d >> 32) as u32);
            self.t.pon(r[0], d as u32);
        }
        self.t.pon(LISTAS, (l.entra.1 - 1) << 16 | (l.sale.1 - 1));
        self.t.pon(TAMANO, l.cabe);
        self.t.pon(MARCA_SALIDA, 0x01E0_8000);
        self.t.pon(MANDO, FORMA);
        self.t.espera_us(10);
        self.t.pon(MANDO, EN_MARCHA | FORMA);
        let anda = self.hasta(PREPARA5, SUYO, SUYO, 50_000);
        self.t.pon(PREPARA5, SUYO);
        for (r, v) in [(PHY_ESTADO, 0xF), (VARIOS, 0x3B_0F3C), (FILTRO, 0x7F_0020), (RANURA, 0x7F00), (ESPERA_SALIDA, 0x15_050F), (ESPERA_ENTRADA, 0x16), (CADA_CUANTO, 0x0D),
            (PREPARA6, 3), (ADAPTADOR, (self.phy as u32) << 24 | 0x14_0000), (PHY_RITMO, 0x105), (PHY_AVISA, 8), (DESPERTAR, 0), (AVISOS, 0x83FF)] { self.t.pon(r, v) }
        if self.es_8211c { self.phy_de_cero() }
        self.negocia();
        anda
    }
    /// Mira el cable. Si ha cambiado algo, se pone a esa velocidad. Son varias lecturas lentas: con dos veces por segundo sobra.
    pub fn mira(&mut self) -> Option<Enlace> {
        self.phy_lee(1); // lo que se cortó queda apuntado hasta que se lee
        let e = self.phy_lee(1);
        // sin PHY contesta todo unos o nada
        let ahora = (e != 0xFFFF && e & 0x24 == 0x24).then(|| acordado(self.phy_lee(4), self.phy_lee(5), self.phy_lee(9), self.phy_lee(10)));
        if ahora != self.enlace {
            self.para();
            if let Some(e) = ahora { self.pon_velocidad(e) }
            self.enlace = ahora;
        }
        ahora
    }
    pub fn enlace(&self) -> Option<Enlace> { self.enlace }
    fn pon_velocidad(&self, e: Enlace) {
        let mil = e.mbps == 1000;
        self.cambia(RANURA, 0x3_FF00, if mil { 0x3_FF00 } else { 0x7F00 });
        self.cambia(CONEXION, 0x103, (!e.entero as u32) << 8 | match e.mbps { 1000 => 2, 100 => 1, _ => 0 });
        self.t.pon(ESPERA_SALIDA, match (self.t.lee(CONEXION) & DE_MIL != 0, mil) { (true, true) => 0x14_050F, (true, false) => 0x16_070F, _ => 0x15_050F });
        self.t.pon(MARCA_SALIDA, if mil { 0x0FE0_8000 } else { 0x01E0_8000 });
        self.t.pon(VARIOS, 0x3B_0F3C | (!e.entero as u32) << 1);
        self.t.pon(VELOCIDAD, 0x1_0000 | match e.mbps { 1000 => 50, 100 => 100, _ => 1000 });
        self.cambia(ENTRADA, 0, 1);
        self.cambia(SALIDA, 0, 1);
    }
    /// Hay paquetes nuevos en la lista de salida. `EN_MARCHA` es solo para arrancarla: aquí no se pone.
    pub fn manda(&self) { self.t.pon(MANDO, MANDA | FORMA) }
    /// Para el registro, si no va: avisos, mando, entrada, salida, velocidad, conexión y energía.
    pub fn como_esta(&self) -> [u32; 8] { [AVISOS, MANDO, ENTRADA, SALIDA, VELOCIDAD, CONEXION, ENERGIA2, PREPARA5].map(|r| self.t.lee(r)) }
    pub fn phy_como_esta(&self) -> [u16; 6] { [0, 1, 4, 5, 9, 10].map(|r| self.phy_lee(r)) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    /// Una tarjeta de mentira: guarda lo que se le escribe, y lleva un PHY en la dirección 1.
    #[derive(Default)]
    struct Falsa { r: BTreeMap<usize, u32>, phy: [u16; 32], pagina5: u16, us: u64, apuntes: Vec<(usize, u32)>, donde: u8 }
    struct T(RefCell<Falsa>);
    impl Tarjeta for T {
        fn lee(&self, r: usize) -> u32 { *self.0.borrow().r.get(&r).unwrap_or(&0) }
        fn espera_us(&self, us: u32) { self.0.borrow_mut().us += us as u64 }
        fn pon(&self, r: usize, v: u32) {
            let mut f = self.0.borrow_mut();
            f.apuntes.push((r, v));
            match r {
                PHY_ESTADO => { let e = f.r.get(&r).unwrap_or(&0) & !v; f.r.insert(r, e); }
                PHY_ORDEN => {
                    let (phy, n) = ((v >> 5 & 31) as u8, (v & 31) as usize);
                    let despierto = f.r.get(&ENERGIA2).unwrap_or(&0) & (DORMIDA | PHY_REINICIO) == 0;
                    let otra = f.phy[0x1F] == 5 && n == 1;
                    if v & 0x400 != 0 { let d = f.r[&PHY_DATO] as u16; if phy == f.donde { if otra { f.pagina5 = d } else { f.phy[n] = d } } }
                    else { let d = if phy == f.donde && despierto { if otra { f.pagina5 } else { f.phy[n] } } else { 0xFFFF }; f.r.insert(PHY_DATO, d as u32); }
                    f.r.insert(r, v & !0x8000);
                }
                REINICIO if v != 0 => f.r.retain(|k, _| *k >= 0x180), // se olvida de casi todo
                MANDO => { if v & EN_MARCHA != 0 { f.r.insert(PREPARA5, SUYO); } f.r.insert(r, v); }
                PREPARA5 => { let e = f.r.get(&r).unwrap_or(&0) & !v; f.r.insert(r, e); }
                _ => { f.r.insert(r, v); }
            }
        }
    }
    fn falsa() -> T {
        let mut f = Falsa { donde: 1, ..Default::default() };
        f.r.extend([(MAC[0], 0x0025_2600 | 0x5A00_0000), (MAC[1], 0xC3B1), (ENERGIA2, 0x0F05), (ENTRADA, 1), (SALIDA, 1), (CONEXION, DE_MIL)]);
        (f.phy[0], f.phy[1], f.phy[2], f.phy[3]) = (0x0800, 0x7949, 0x001C, 0xC912);
        T(RefCell::new(f))
    }
    const L: Listas = Listas { entra: (0x1_2345_6000, 128), sale: (0x2345_7000, 64), cabe: 2048 };

    #[test]
    fn modelos() { assert!(es((0x10DE, 0x0AB0)) && es((0x10DE, 0x0D7D)) && !es((0x10DE, 0x0AB4)) && !es((0x8086, 0x0AB0))) }
    #[test]
    fn arrancar() {
        let mut n = Nforce::nueva(falsa()).unwrap();
        assert_eq!((n.mac, n.phy, n.que_phy), ([0x00, 0x26, 0x25, 0x5A, 0xB1, 0xC3], 1, 0x001C_C912));
        assert!(n.mac_vale() && n.t.lee(ENTRADA) & 1 == 0 && n.t.lee(SALIDA) & 1 == 0 && n.t.lee(ENERGIA2) == 0);
        assert!(n.prepara(&L));
        assert_eq!((n.t.lee(LISTAS), n.t.lee(0x104), n.t.lee(0x14C), n.t.lee(0x100), n.t.lee(0x148)), (0x007F_003F, 0x2345_6000, 1, 0x2345_7000, 0));
        assert_eq!((n.t.lee(MAC[0]), n.t.lee(MAC[1])), (0x5A25_2600, 0xC3B1), "sigue siendo quien era");
        // sin cable no se mueve nada; al llegar, a su velocidad
        assert_eq!((n.mira(), n.t.lee(ENTRADA) & 1), (None, 0));
        { let mut f = n.t.0.borrow_mut(); assert_eq!((f.phy[0], f.phy[4], f.phy[9]), (0x1200, 0x01E1, 0x200)); (f.phy[1], f.phy[5], f.phy[10]) = (0x796D, 0xC1E1, 0x3800); }
        assert_eq!(n.mira(), Some(Enlace { mbps: 1000, entero: true }));
        assert_eq!((n.t.lee(VELOCIDAD), n.t.lee(CONEXION), n.t.lee(ENTRADA) & 1, n.t.lee(SALIDA) & 1, n.t.lee(VARIOS)), (0x1_0032, DE_MIL | 2, 1, 1, 0x3B_0F3C));
        // otra vez igual: no se toca nada
        let antes = n.t.0.borrow().apuntes.len();
        n.mira();
        assert!(n.t.0.borrow().apuntes[antes..].iter().all(|a| (0x180..0x198).contains(&a.0)));
        n.t.0.borrow_mut().phy[10] = 0;
        n.t.0.borrow_mut().phy[5] = 0x0081;
        assert_eq!(n.mira(), Some(Enlace { mbps: 100, entero: false }));
        assert_eq!((n.t.lee(VELOCIDAD), n.t.lee(CONEXION), n.t.lee(VARIOS)), (0x1_0064, DE_MIL | 0x101, 0x3B_0F3E));
        n.t.0.borrow_mut().phy[1] = 0x7949;
        assert_eq!((n.mira(), n.t.lee(ENTRADA) & 1, n.t.lee(SALIDA) & 1), (None, 0, 0));
        n.insiste();
        assert_eq!(n.t.lee(ENERGIA2), 0);
        assert_eq!((n.t.0.borrow().phy[0x11], n.t.0.borrow().pagina5), (0, 0), "este no es un 8211C");
        n.manda();
        assert_eq!(n.t.lee(MANDO), 0xC0_2201);
    }
    /// El 8211C se reconoce de las dos maneras, y se le hace su ajuste al arrancar.
    #[test]
    fn el_8211c() {
        for (id, r17) in [((0x001C, 0xC913), 0), ((0x001C, 0xC912), 1), ((0, 0xC912), 1)] {
            let t = falsa();
            { let mut f = t.0.borrow_mut(); (f.phy[2], f.phy[3]) = id; f.phy[0x17] = r17; f.phy[0x11] = 0x40; }
            let mut n = Nforce::nueva(t).unwrap();
            n.prepara(&L);
            let f = n.t.0.borrow();
            assert_eq!((f.phy[0x11], f.pagina5, f.phy[0x1F], f.phy[0]), (0x48, 0x200, 0, 0x1200), "{id:x?}");
            assert!(f.apuntes.iter().any(|a| *a == (ENERGIA2, PHY_REINICIO)) && f.r[&ENERGIA2] == 0);
        }
    }
    /// Si el PHY no va unido para mil, no se ofrece.
    #[test]
    fn sin_mil() {
        let t = falsa();
        t.pon(CONEXION, 0);
        let mut n = Nforce::nueva(t).unwrap();
        n.prepara(&L);
        assert_eq!(n.t.0.borrow().phy[9] & 0x300, 0);
    }
    #[test]
    fn sin_phy() {
        let t = falsa();
        t.0.borrow_mut().donde = 99;
        assert!(Nforce::nueva(t).is_none());
        let t = falsa();
        t.0.borrow_mut().donde = 0; // el último sitio en el que se mira
        assert_eq!(Nforce::nueva(t).unwrap().phy, 0);
    }
    #[test]
    fn avisos() {
        assert_eq!(hueco(0x1_0000_2000, 2048), [1, 0x2000, 0, 0x8000_0800]);
        assert_eq!(paquete(0x3000, 60), [0, 0x3000, 0, 0xA000_003B]);
        for (v, r) in [(0x8000_0800, Llega::Nada), (0x2000_0040, Llega::Paquete(64)), (0x0000_0040, Llega::Malo), (0x6040_0040, Llega::Malo), (0x6100_0040, Llega::Paquete(64)), (0x6300_0040, Llega::Paquete(63)),
            (0x6340_0040, Llega::Malo), (0x2000_0005, Llega::Malo), (0x6300_0000, Llega::Malo), (0, Llega::Malo)] { assert_eq!(llega(v), r, "{v:x}") }
    }
    #[test]
    fn acuerdos() {
        for (v, mbps, entero) in [((0x1E1, 0x1E1, 0x200, 0x800), 1000, true), ((0x1E1, 0x1E1, 0, 0x800), 100, true), ((0x1E1, 0xE1, 0x200, 0), 100, false), ((0x1E1, 0x61, 0, 0), 10, true), ((0x1E1, 0x21, 0, 0), 10, false), ((0x1E1, 0, 0, 0), 10, false)] {
            assert_eq!(acordado(v.0, v.1, v.2, v.3), Enlace { mbps, entero }, "{v:x?}");
        }
    }
}
