//! Los MacBook por dentro: su controlador (el SMC), que sabe de la batería y de la luz del teclado, y el brillo de la pantalla en los que
//! no lo lleva la gráfica de Intel. Solo se mira si el cargador ha dicho que esto es un Mac. Cómo se habla con cada cosa está en
//! `rust/mac/`; aquí están los puertos de verdad.
use crate::aparatos::Registros;
use crate::cerrojo::Turno;
use crate::cpu::udelay;
use crate::entrada::{ahora, LUZ_TECLADO};
use crate::pci::{self, Pci};
use crate::{puertos, registro};
use core::sync::atomic::Ordering::Relaxed;
use ru_mac::{nivel, nvidia, tanto, Bateria, Firmware, Gmux, Nvidia, Puertos, Smc};

struct Directos;
impl Puertos for Directos {
    // SEGURIDAD de las dos: solo se crea si el equipo es un Mac, y `ru_mac` solo toca los puertos del SMC y del brillo.
    fn lee(&mut self, p: u16) -> u8 { unsafe { puertos::lee(p) } }
    fn pon(&mut self, p: u16, v: u8) { unsafe { puertos::escribe(p, v) } }
    fn espera_us(&mut self, us: u32) { udelay(us as u64) }
}
enum Luz { Gmux(Gmux<Directos>), Nvidia(Registros, Nvidia), Firmware(Firmware<Directos>) }
static LUZ: Turno<Option<Luz>> = Turno::nuevo(None);
struct Controlador { smc: Smc<Directos>, luz: u8, bateria: Option<(Bateria, u64)>, fallos: u8 }
static SMC: Turno<Option<Controlador>> = Turno::nuevo(None);

fn es_mac() -> bool {
    // SEGURIDAD: lo rellena `kmain` antes de nada y después no cambia.
    unsafe { crate::c::bi.apple != 0 }
}

#[unsafe(no_mangle)]
extern "C" fn mac_init() {
    if !es_mac() {
        return;
    }
    let mut smc = Smc(Directos);
    let luz = smc.mide(b"LKSB") == Ok(2);
    let bateria = smc.bateria();
    LUZ_TECLADO.store(luz, Relaxed);
    registro!("mac: {}, teclado {}", match &bateria {
        Ok(b) if b.hay => "con bateria",
        Ok(_) => "sin la bateria puesta",
        Err(_) => "sin bateria que mirar",
    }, if luz { "con luz" } else { "sin luz" });
    if luz || bateria.is_ok() {
        *SMC.coge() = Some(Controlador { smc, luz: 0, bateria: bateria.ok().map(|b| (b, ahora())), fallos: 0 });
    }
}
/// Hay batería, porcentaje, cargando, con cargador y gastándola. Si no es un Mac, 0; si contesta, 1.
#[unsafe(no_mangle)]
extern "C" fn mac_bateria(o: &mut [i32; 5]) -> i32 {
    let mut s = SMC.coge();
    let Some(c) = s.as_mut().filter(|c| c.bateria.is_some()) else { return 0 };
    let t = ahora();
    if c.bateria.is_none_or(|(_, de)| t.saturating_sub(de) >= 5000) {
        match c.smc.bateria() {
            Ok(b) => {
                if c.bateria.is_none_or(|(a, _)| a.tanto / 10 != b.tanto / 10 || a.cargador != b.cargador) {
                    registro!("bateria: {} %{}", b.tanto, if b.cargando { ", cargando" } else if b.cargador { ", con cargador" } else { "" });
                }
                (c.bateria, c.fallos) = (Some((b, t)), 0);
            }
            // un fallo suelto no cambia lo que se sabía
            Err(_) if c.fallos < 5 => (c.bateria, c.fallos) = (c.bateria.map(|(b, _)| (b, t)), c.fallos + 1),
            Err(_) => {
                registro!("bateria: el controlador del Mac no contesta");
                c.bateria = None;
            }
        }
    }
    let Some((b, _)) = c.bateria else { return 0 };
    *o = [b.hay as i32, b.tanto as i32, b.cargando as i32, b.cargador as i32, b.gastando as i32];
    1
}
/// La luz del teclado: `None`, cómo está. Menos de cero: no tiene.
pub fn luz_teclado(pon: Option<u8>) -> i64 {
    if !LUZ_TECLADO.load(Relaxed) {
        return -1;
    }
    let mut s = SMC.coge();
    let Some(c) = s.as_mut() else { return -1 };
    if let Some(v) = pon.map(|v| v.min(100)) && c.smc.luz_teclado(v).is_ok() {
        c.luz = v;
    }
    c.luz as i64
}

/// Al apagarse la pantalla, también la luz del teclado; y al encenderse, como estaba.
#[unsafe(no_mangle)]
extern "C" fn mac_pantalla(si: i32) {
    if LUZ_TECLADO.load(Relaxed) && let Some(c) = SMC.coge().as_mut() {
        let _ = c.smc.luz_teclado(if si != 0 { c.luz } else { 0 });
    }
}

const PANTALLA: u8 = 3;
/// Busca quién lleva el brillo. Devuelve cómo está, de 5 a 100, o menos de cero si lo tiene que llevar la gráfica de Intel (o nadie).
#[unsafe(no_mangle)]
extern "C" fn mac_brillo_busca() -> i32 {
    if !es_mac() {
        return -1;
    }
    let de = |f: u16| pci::todos().iter().find(|p| p.clase().0 == PANTALLA && p.id().0 == f);
    if let Some(mut g) = Gmux::nuevo(Directos) {
        let (tope, ahora) = (g.tope(), g.brillo().unwrap_or(0));
        registro!("brillo: chip de las dos graficas, {} de {}", ahora, tope);
        *LUZ.coge() = Some(Luz::Gmux(g));
        return tanto(ahora, tope) as i32;
    }
    if de(0x8086).is_some() {
        return -1;
    }
    let Some(p) = de(0x10DE) else { return -1 };
    if let Some((r, n)) = salida_nvidia(p) {
        let (v, tope) = (0..4).find_map(|i| lee_nvidia(&r, n, i)).unwrap_or((0, 1));
        registro!("brillo: grafica NVIDIA {:04x}, {} de {}", p.id().1, v, tope);
        *LUZ.coge() = Some(Luz::Nvidia(r, n));
        return tanto(v, tope) as i32;
    }
    let Some(mut f) = Firmware::nuevo(Directos) else {
        registro!("brillo: no se sabe quien lo lleva; se oscurece la imagen");
        return -1;
    };
    let v = f.lee();
    registro!("brillo: el firmware del Mac, {} de 15", v);
    *LUZ.coge() = Some(Luz::Firmware(f));
    tanto(v as u32, 15) as i32
}
fn lee_nvidia(r: &Registros, n: Nvidia, salida: usize) -> Option<(u32, u32)> {
    let (tope, valor) = Nvidia::sitios(salida);
    n.lee(r.lee(tope), r.lee(valor))
}
fn salida_nvidia(p: &Pci) -> Option<(Registros, Nvidia)> {
    let zona = p.zona(0);
    if zona == 0 {
        return None;
    }
    p.despierta();
    let r = Registros::nuevos(zona, 0x62_0000);
    let n = nvidia(r.lee(0))?;
    (0..4).any(|i| lee_nvidia(&r, n, i).is_some()).then_some((r, n))
}
/// De 1 a 100, o 0 para apagarla. Devuelve 0 si se ha podido.
#[unsafe(no_mangle)]
extern "C" fn mac_brillo(p: i32) -> i32 {
    let mut l = LUZ.coge();
    let v = |tope| if p <= 0 { 0 } else { nivel(p as u32, tope) };
    let bien = match l.as_mut() {
        None => false,
        Some(Luz::Gmux(g)) => { let v = v(g.tope()); g.pon_brillo(v).is_some() }
        Some(Luz::Firmware(f)) => { f.pon(v(15) as u8); true }
        Some(Luz::Nvidia(r, n)) => pon_nvidia(r, *n, v),
    };
    if bien { 0 } else { -1 }
}
/// En la salida de la pantalla. Cuál es se sabe por la que tenía luz al arrancar: una apagada no se distingue de una que no se usa.
fn pon_nvidia(r: &Registros, n: Nvidia, v: impl Fn(u32) -> u32) -> bool {
    static SALIDA: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(usize::MAX);
    static TOPE: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
    if SALIDA.load(Relaxed) == usize::MAX {
        let Some((i, tope)) = (0..4).find_map(|i| lee_nvidia(r, n, i).map(|(_, t)| (i, t))) else { return false };
        SALIDA.store(i, Relaxed);
        TOPE.store(tope, Relaxed);
    }
    r.pon(Nvidia::sitios(SALIDA.load(Relaxed)).1, n.escribe(v(TOPE.load(Relaxed))));
    true
}
