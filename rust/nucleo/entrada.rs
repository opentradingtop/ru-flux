//! Teclado, ratón y mandos: la cola por la que llega todo al gestor de ventanas, y el controlador PS/2 (el teclado y el
//! TrackPoint del portátil). Sustituye a `kernel/input.c`; qué letra da cada tecla lo sabe `rust/entrada`.
use crate::c::{Entrada, Tarea};
use crate::cerrojo::Cerrojo;
use crate::cpu::{ticks, udelay};
use crate::{puertos, registro, tareas};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, AtomicU64, AtomicU8, Ordering::Relaxed};
use ru_entrada::alps::{self, Alps};
use ru_entrada::panel::{Medidas, Panel, Sabe};
use ru_entrada::{Distribucion, Ps2, Suceso, Teclado};

// los usan también los módulos en C, con estos nombres
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static wm_task: AtomicPtr<Tarea> = AtomicPtr::new(null_mut());
/// 0 inglés de EE. UU., 1 español, 2 alemán.
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static key_layout: AtomicI32 = AtomicI32::new(1);
/// Milisegundo del último uso del teclado o el ratón, de lo último que ha sonado y del último aviso de un programa que
/// está mostrando un vídeo.
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static last_input: AtomicU64 = AtomicU64::new(0);
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static last_sound: AtomicU64 = AtomicU64::new(0);
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static last_view: AtomicU64 = AtomicU64::new(0);
/// Luces del teclado: 1 Bloq Despl, 2 Bloq Num, 4 Bloq Mayús. `kbd_ledgen` cambia con ellas: así los teclados USB saben
/// que tienen que ponerse al día.
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static kbd_leds: AtomicU8 = AtomicU8::new(2);
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static kbd_ledgen: AtomicU32 = AtomicU32::new(1);

const CABEN: usize = 512;
struct Cola { e: [Entrada; CABEN], primero: usize, hay: usize }
static COLA: Cerrojo<Cola> = Cerrojo::nuevo(Cola { e: [Entrada { clase: 0, a: 0, b: 0, c: 0, d: 0 }; CABEN], primero: 0, hay: 0 });

/// Añade algo a la cola (también desde una interrupción) y despierta al gestor de ventanas. Con la cola llena, se pierde.
fn llega(clase: i32, a: i32, b: i32, c: i32, d: i32) {
    last_input.store(ahora(), Relaxed);
    {
        let mut q = COLA.coge();
        if q.hay < CABEN {
            let i = (q.primero + q.hay) % CABEN;
            q.e[i] = Entrada { clase, a, b, c, d };
            q.hay += 1;
        }
    }
    let t = wm_task.load(Relaxed);
    if !t.is_null() {
        // SEGURIDAD: la tarea del gestor de ventanas no termina nunca.
        unsafe { tareas::task_wake(t) };
    }
}
pub fn saca() -> Option<Entrada> {
    let mut q = COLA.coge();
    if q.hay == 0 {
        return None;
    }
    let e = q.e[q.primero];
    q.primero = (q.primero + 1) % CABEN;
    q.hay -= 1;
    Some(e)
}
pub fn ahora() -> u64 { ticks.load(Relaxed) }

static TECLADO: Cerrojo<Teclado> = Cerrojo::nuevo(Teclado::nuevo());
pub fn letra(tecla: u8, modos: u32) -> u32 {
    let d = match key_layout.load(Relaxed) {
        0 => Distribucion::Us,
        2 => Distribucion::De,
        _ => Distribucion::Es,
    };
    TECLADO.coge().letra(tecla, modos, d)
}
pub fn luces(l: u8) {
    kbd_leds.store(l, Relaxed);
    kbd_ledgen.fetch_add(1, Relaxed);
    luces_ps2();
}

// -------------------------------------------------------------------- PS/2
const DATO: u16 = 0x60;
const ESTADO: u16 = 0x64;
static HAY_PS2: AtomicBool = AtomicBool::new(false);
static PS2: Cerrojo<Ps2> = Cerrojo::nuevo(Ps2::nuevo());

// Las funciones de abajo son el controlador de estos dos puertos. Las esperas tienen tope: si el aparato no contesta, se sigue.
fn estado() -> u8 {
    // SEGURIDAD: leer el estado no cambia nada.
    unsafe { puertos::lee(ESTADO) }
}
fn lee() -> u8 {
    // SEGURIDAD: saca un byte, que es nuestro.
    unsafe { puertos::lee(DATO) }
}
fn espera(bit: u8, valor: u8) -> bool {
    (0..20000).any(|_| {
        let ya = estado() & bit == valor;
        if !ya {
            udelay(5);
        }
        ya
    })
}
fn manda(puerto: u16, v: u8) {
    espera(2, 0);
    // SEGURIDAD: el controlador está listo para recibir (o no contesta, y entonces no pasa nada).
    unsafe { puertos::escribe(puerto, v) };
}
fn respuesta() -> Option<u8> { espera(1, 1).then(lee) }
/// Lo siguiente que dice el ratón. Lo que llegue del teclado no cuenta: tomarlo por una respuesta las corre todas un sitio.
fn del_raton() -> Option<u8> {
    for _ in 0..8 {
        if !espera(1, 1) {
            break;
        }
        let suyo = estado() & 0x20 != 0;
        let d = lee();
        if suyo {
            return Some(d);
        }
    }
    None
}
/// Tira lo que hubiera por leer.
fn vacia() -> u32 {
    let mut n = 0;
    while n < 64 && estado() & 1 != 0 {
        lee();
        udelay(50);
        n += 1;
    }
    n
}
/// Una orden al ratón, con lo de antes ya leído. Da lo que contesta: 0xFA si la acepta; si pide que se repita, se repite.
fn al_raton(v: u8) -> Option<u8> {
    let mut r = None;
    for _ in 0..3 {
        vacia();
        manda(ESTADO, 0xD4);
        manda(DATO, v);
        // delante puede venir un movimiento que estaba de camino
        for _ in 0..7 {
            r = del_raton();
            if matches!(r, None | Some(0xFA | 0xFE | 0xFC)) {
                break;
            }
        }
        if r != Some(0xFE) {
            break;
        }
    }
    r
}
// -------------------------------------------------------------------- panel Synaptics y su "modo dedo"
/// Hay un panel Synaptics (el del X220 y casi todos los ThinkPad), con su modo de antes y si admite el modo W.
static SYNAPTICS: AtomicBool = AtomicBool::new(false);
static MODO_ANTES: AtomicU8 = AtomicU8::new(0);
static CON_W: AtomicBool = AtomicBool::new(false);
/// Programa que tiene el panel en modo dedo (0: nadie, el panel es un ratón).
static DEDO_PID: AtomicI32 = AtomicI32::new(0);
/// Los gestos (`rust/entrada/panel.rs`): el panel dice dónde están los dedos y el sistema decide qué hacen.
static PANEL: Cerrojo<Panel> = Cerrojo::nuevo(Panel::nuevo());
/// Hay un dedo puesto o un botón por soltar: el panel necesita saber que pasa el tiempo.
static PANEL_VIVO: AtomicBool = AtomicBool::new(false);
/// El usuario quiere los gestos.
static CON_GESTOS: AtomicBool = AtomicBool::new(true);
/// Órdenes que el panel ha dicho que entiende para mandar el segundo dedo: 1 paquetes extendidos, 2 gestos avanzados.
static EXTRAS: AtomicU8 = AtomicU8::new(0);
/// Panel de mentira para las pruebas (solo dentro de una máquina virtual).
static SIMULADO: AtomicBool = AtomicBool::new(false);

/// Orden "troceada" de Synaptics: escala 1:1 y cuatro órdenes de resolución con dos bits cada una.
fn troceada(c: u8) {
    al_raton(0xE6);
    for i in (0..4).rev() {
        al_raton(0xE8);
        al_raton(c >> (i * 2) & 3);
    }
}
/// Pregunta de Synaptics: la orden troceada y después "estado" (E9), que contesta con tres bytes.
fn pregunta(c: u8) -> Option<[u8; 3]> {
    troceada(c);
    if al_raton(0xE9)? != 0xFA {
        return None;
    }
    Some([del_raton()?, del_raton()?, del_raton()?])
}
/// Cambia el byte de modo del panel (troceada y velocidad 20, que es como lo pide su guía).
fn pon_modo(m: u8) {
    troceada(m);
    al_raton(0xF3);
    al_raton(0x14);
}
/// Deja el ratón como al arrancar: valores de fábrica (resolución y velocidad), rueda si la tenía, y en marcha.
fn raton_normal(p: &Ps2) {
    al_raton(0xF6);
    if p.con_rueda {
        for v in [200, 100, 80] {
            al_raton(0xF3);
            al_raton(v);
        }
        al_raton(0xF2);
        del_raton();
    }
    al_raton(0xF4);
}
/// Ratón y teclado callados, y lo que estuviera llegando, fuera.
fn calla() {
    manda(ESTADO, 0xAD);
    al_raton(0xF5);
    vacia();
}
/// Apaga y enciende el ratón (o el panel), que se comprueba a sí mismo y avisa con AA 00. Tarda medio segundo.
fn de_nuevas() -> bool {
    if al_raton(0xFF) != Some(0xFA) {
        return false;
    }
    let bien = (0..12).find_map(|_| del_raton()) == Some(0xAA); // cada espera, una décima de segundo
    del_raton();
    bien
}
/// Lo que contesta un panel que no se conoce a las preguntas con las que se presentan los de ALPS y Elantech. Con esto en el registro se sabe
/// cuál es: ALPS dice `00 00 64` a la primera y `73 ...` a la segunda; Elantech, `3c 03 ...` a la primera; un ratón, solo su estado.
fn firmas() -> [Option<[u8; 3]>; 4] {
    let tres = |c: u8| {
        al_raton(0xE8);
        al_raton(0);
        for _ in 0..3 {
            al_raton(c);
        }
        if al_raton(0xE9)? != 0xFA {
            return None;
        }
        Some([del_raton()?, del_raton()?, del_raton()?])
    };
    let f = [pregunta(0), tres(0xE6), tres(0xE7), tres(0xEC)];
    al_raton(0xEA); // los de ALPS se quedan esperando órdenes tras la última
    al_raton(0xF6);
    f
}
/// Si es un panel Synaptics, lo apunta en el registro (versión, modelo, capacidades y modo) para el modo dedo.
fn mira_synaptics() -> bool {
    let Some(id) = pregunta(0x00).filter(|r| r[1] == 0x47) else { return false };
    let modo = pregunta(0x01).map(|r| r[2]).unwrap_or(0);
    let cap = pregunta(0x02).unwrap_or([0; 3]);
    // cuántas preguntas más admite; las que no conoce contestan cualquier cosa, y `Medidas` lo descarta
    let mas = if cap[0] & 0x80 != 0 { cap[0] >> 4 & 7 } else { 0 };
    let otra = |c: u8, desde: u8| if mas >= desde { pregunta(c) } else { None };
    let (ext, gestos) = (otra(0x09, 1).unwrap_or([0; 3]), otra(0x0C, 4).unwrap_or([0; 3]));
    let (res, max, min) = (pregunta(0x08), otra(0x0D, 5), otra(0x0F, 7));
    let medidas = Medidas::de(res, max, min);
    let extras = (ext[0] & 4 != 0) as u8 | if gestos[0] & 8 != 0 || gestos[1] & 8 != 0 { 2 } else { 0 };
    EXTRAS.store(extras, Relaxed);
    // los botones del TrackPoint, en los ThinkPad desde 2014, van al panel: son sus «botones de más»
    let demas = Some(ext[1] >> 4).filter(|n| *n <= 8).unwrap_or(0);
    PANEL.coge().prepara(medidas, Sabe { clic: gestos[0] & 0x10 != 0 || gestos[1] & 1 != 0, segundo: extras != 0, cuenta: cap[2] & 2 != 0, demas });
    // resolución y velocidad de fábrica otra vez: las preguntas las han cambiado
    al_raton(0xF6);
    MODO_ANTES.store(modo, Relaxed);
    CON_W.store(cap[0] & 0x80 != 0, Relaxed);
    SYNAPTICS.store(true, Relaxed);
    registro!(
        "ps2: panel Synaptics {}.{} (modelo {:x}), capacidades {:02x}{:02x}{:02x}{}, modo {:02x}",
        id[2] & 15,
        id[0],
        id[2] >> 4,
        cap[0],
        cap[1],
        cap[2],
        if cap[2] & 0x80 != 0 { " con TrackPoint" } else { "" },
        modo
    );
    registro!(
        "ps2: panel, más capacidades {:02x}{:02x}{:02x}/{:02x}{:02x}{:02x}, de {},{} a {},{} ({}x{} por mm)",
        ext[0], ext[1], ext[2], gestos[0], gestos[1], gestos[2], medidas.x0, medidas.y0, medidas.x1, medidas.y1, medidas.rx, medidas.ry
    );
    true
}
// -------------------------------------------------------------------- panel ALPS de la versión 7 (ThinkPad E560)
/// Hay uno de esos, y está en modo absoluto.
static HAY_ALPS: AtomicBool = AtomicBool::new(false);
static ALPS_PUESTO: AtomicBool = AtomicBool::new(false);
static ALPS: Cerrojo<Alps> = Cerrojo::nuevo(Alps::nuevo());
fn alps_cuarteto(n: u8) -> Option<()> {
    let (orden, dato) = alps::cuarteto(n);
    for v in [Some(orden), dato].into_iter().flatten() {
        if al_raton(v)? != 0xFA {
            return None;
        }
    }
    if orden == 0xF2 {
        while del_raton().is_some() {} // contesta quién es: hasta que calle
    }
    Some(())
}
/// Dice de qué registro se va a hablar.
fn alps_registro(r: u16) -> Option<()> {
    if al_raton(0xEC)? != 0xFA {
        return None;
    }
    (0..4).rev().try_for_each(|i| alps_cuarteto((r >> (i * 4)) as u8 & 15))
}
/// Lee un registro del panel, que contesta también con su número.
fn alps_lee(r: u16) -> Option<u8> {
    alps_registro(r)?;
    if al_raton(0xE9)? != 0xFA {
        return None;
    }
    let b = [del_raton()?, del_raton()?, del_raton()?];
    (b[..2] == r.to_be_bytes()).then_some(b[2])
}
/// Escribe en el registro del que se estaba hablando.
fn alps_pon(v: u8) -> Option<()> {
    alps_cuarteto(v >> 4)?;
    alps_cuarteto(v & 15)
}
/// Pone el panel en modo absoluto, como se describe en la documentación de Linux y en NetBSD. Da lo que dicen sus registros.
fn alps_absoluto() -> Option<[u8; 4]> {
    // al modo de órdenes se entra con tres EC seguidos y una pregunta
    al_raton(0xE8);
    al_raton(0);
    for _ in 0..3 {
        al_raton(0xEC);
    }
    if al_raton(0xE9)? != 0xFA {
        return None;
    }
    let ec = [del_raton()?, del_raton()?, del_raton()?];
    if ec[0] != 0x88 {
        return None;
    }
    let mira = alps_lee(alps::MIRA)?;
    let (paso, hilos) = (alps_lee(alps::PASO)?, alps_lee(alps::HILOS)?);
    alps_registro(alps::RITMO)?;
    alps_pon(0x64)?;
    let modo = alps_lee(alps::MODO)?;
    alps_pon(modo | alps::ABSOLUTO)?;
    Some([mira, paso, hilos, modo])
}
/// Con el ratón callado, pone los gestos en el panel de ALPS. Si no se deja, vuelve a ser un ratón.
fn prepara_alps(p: &mut Ps2) {
    let quiere = CON_GESTOS.load(Relaxed);
    let mut r = None;
    for _ in 0..if quiere { 2 } else { 0 } {
        r = alps_absoluto();
        al_raton(0xEA); // se acaban las órdenes
        if r.is_some() {
            break;
        }
        de_nuevas();
    }
    if let Some([mira, paso, hilos, modo]) = r {
        let (ancho, alto) = ALPS.coge().prepara(paso, hilos, &mut PANEL.coge());
        al_raton(0xF4);
        registro!("ps2: panel ALPS 7 en modo absoluto, registros {:02x} {:02x} {:02x} {:02x}, {}x{} micras", mira, paso, hilos, modo, ancho, alto);
    } else {
        if quiere {
            registro!("ps2: el panel ALPS no acepta el modo absoluto; se queda como ratón");
        } else if ALPS_PUESTO.load(Relaxed) {
            de_nuevas(); // es lo que lo saca de ese modo
        }
        raton_normal(p);
    }
    ALPS_PUESTO.store(r.is_some(), Relaxed);
    (p.gestos, p.alps) = (r.is_some(), r.is_some());
}
/// Un paquete del panel de ALPS. El primero de cada clase se apunta: si algo no va en un equipo, el registro dice qué manda.
fn de_alps(b: [u8; 6]) {
    let clase = ALPS.coge().paquete(b, &mut PANEL.coge(), ahora(), &mut cuenta);
    PANEL_VIVO.store(true, Relaxed);
    static VISTO: AtomicU8 = AtomicU8::new(0);
    if VISTO.fetch_or(1 << clase, Relaxed) >> clase & 1 == 0 {
        let que = ["TrackPoint", "cambio de dedos", "desconocido", "sin dedos", "un dedo", "dos dedos", "tres dedos", "cuatro dedos"][clase as usize & 7];
        registro!("ps2: panel ALPS, {}: {:02x} {:02x} {:02x} {:02x} {:02x} {:02x}", que, b[0], b[1], b[2], b[3], b[4], b[5]);
    }
}
/// Pone el panel en modo absoluto, con los dedos de más que sepa contar.
fn absoluto() {
    let extras = EXTRAS.load(Relaxed);
    pon_modo(0xC0 | CON_W.load(Relaxed) as u8 | if extras & 1 != 0 { 4 } else { 0 });
    if extras & 2 != 0 {
        troceada(0x03);
        al_raton(0xF3);
        al_raton(0xC8);
    }
}
/// Con el ratón callado, lo deja con gestos o como un ratón normal, según lo que quiera el usuario.
fn prepara_panel(p: &mut Ps2) {
    (p.dedo, p.perdidos) = (false, 0);
    p.de_cero();
    if HAY_ALPS.load(Relaxed) {
        return prepara_alps(p);
    }
    p.gestos = CON_GESTOS.load(Relaxed) && CON_W.load(Relaxed) && SYNAPTICS.load(Relaxed);
    if p.gestos {
        absoluto();
        al_raton(0xF4);
    } else {
        if SYNAPTICS.load(Relaxed) {
            pon_modo(MODO_ANTES.load(Relaxed));
        }
        raton_normal(p);
    }
}
/// El panel táctil: 0 qué hay (1 panel, 2 gestos puestos, 4 manda el segundo dedo, 8 los cuenta, 16 todo él es un botón, 32 es de Apple, 64
/// hay un teclado de Apple),
/// 1 lo que quiere el usuario (`v`: 1 con gestos, 2 la página sigue a los dedos), 2 un paquete de mentira en `v` (6 bytes,
/// con lo que sabe hacer el panel en el séptimo), solo en una máquina virtual,
/// 3 cómo se quiere el teclado de Apple (`v`: 1 las F son F, 2 las teclas `º` y `<` salen cambiadas), 4 la
/// luz del teclado (de 0 a 100, o más de 255 para saber cómo está; menos de cero si no tiene).
#[unsafe(no_mangle)]
extern "C" fn ps2_panel(op: i32, v: u64) -> i64 {
    const NO_HAY: i64 = -38;
    match op {
        0 => {
            let s = PANEL.coge().sabe();
            let (de_apple, teclado) = (PANEL_APPLE.load(Relaxed), TECLADO_APPLE.load(Relaxed));
            let hay = SYNAPTICS.load(Relaxed) || HAY_ALPS.load(Relaxed) || SIMULADO.load(Relaxed) || de_apple;
            let puestos = PS2.coge().gestos || SIMULADO.load(Relaxed) || de_apple && CON_GESTOS.load(Relaxed);
            hay as i64 | (puestos as i64) << 1 | (s.segundo as i64) << 2 | (s.cuenta as i64) << 3 | (s.clic as i64) << 4 | (de_apple as i64) << 5 | (teclado as i64) << 6
        }
        1 => {
            PANEL.coge().gustos.como_movil = v & 2 != 0;
            let quiere = v & 1 != 0;
            if CON_GESTOS.swap(quiere, Relaxed) != quiere && (SYNAPTICS.load(Relaxed) || HAY_ALPS.load(Relaxed)) && HAY_PS2.load(Relaxed) {
                let mut p = PS2.coge();
                calla();
                prepara_panel(&mut p);
                DEDO_PID.store(0, Relaxed);
                manda(ESTADO, 0xAE);
                drop(p);
                registro!("ps2: gestos del panel {}", if quiere { "puestos" } else { "quitados" });
            }
            0
        }
        3 => {
            EFES.store(v & 1 != 0, Relaxed);
            CRUZADAS.store(v & 2 != 0, Relaxed);
            0
        }
        4 => crate::mac::luz_teclado(u8::try_from(v).ok()),
        2 => {
            let b = v.to_le_bytes();
            if SYNAPTICS.load(Relaxed) || HAY_ALPS.load(Relaxed) || crate::cpu::cpuid(1, 0)[2] >> 31 == 0 {
                return NO_HAY;
            }
            if !SIMULADO.swap(true, Relaxed) {
                PANEL.coge().prepara(Medidas::NORMAL, Sabe { segundo: b[6] & 4 != 0, cuenta: b[6] & 8 != 0, clic: b[6] & 16 != 0, demas: 0 });
            }
            de_panel([b[0], b[1], b[2], b[3], b[4], b[5]]);
            0
        }
        _ => -22,
    }
}
/// Un paquete del panel, con los gestos puestos.
fn de_panel(b: [u8; 6]) {
    let mut p = PANEL.coge();
    p.paquete(b, ahora(), &mut cuenta);
    PANEL_VIVO.store(true, Relaxed);
    let (dedos, w, demas) = (p.dedos(), (b[0] & 0x30) >> 2 | (b[0] & 4) >> 1 | (b[3] & 4) >> 2, p.sabe().demas);
    drop(p);
    if demas > 0 && w != 2 && w != 3 && (b[0] ^ b[3]) & 2 != 0 {
        // y cada botón de más la primera vez, por si en un equipo no es el que se cree
        static BOTONES: AtomicU32 = AtomicU32::new(0);
        let cual = 1 << ((b[4] & 3) | (b[5] & 3) << 2);
        if BOTONES.fetch_or(cual, Relaxed) & cual == 0 {
            registro!("ps2: panel, botones de más: {:02x} {:02x} {:02x} {:02x} {:02x} {:02x}", b[0], b[1], b[2], b[3], b[4], b[5]);
        }
    }
    // la primera vez que hay dos y tres dedos, qué manda este panel: si en un equipo no va, el registro lo cuenta
    static VISTO: AtomicU8 = AtomicU8::new(0);
    let cual = if w == 2 { 1 << (b[5] >> 4 & 3) } else if dedos >= 2 { 8 << dedos.min(4) as u32 } else { return };
    if VISTO.fetch_or(cual, Relaxed) & cual == 0 {
        registro!("ps2: panel con {} dedos: {:02x} {:02x} {:02x} {:02x} {:02x} {:02x}", dedos, b[0], b[1], b[2], b[3], b[4], b[5]);
    }
}
/// Los de los MacBook, que van por USB: que hay panel, que hay teclado, y lo que ha elegido el usuario.
static PANEL_APPLE: AtomicBool = AtomicBool::new(false);
static TECLADO_APPLE: AtomicBool = AtomicBool::new(false);
static EFES: AtomicBool = AtomicBool::new(false);
static CRUZADAS: AtomicBool = AtomicBool::new(false);
/// El teclado tiene luz (lo sabe el controlador del equipo). Mientras no se sepa, F5 y F6 son F5 y F6.
pub static LUZ_TECLADO: AtomicBool = AtomicBool::new(false);
pub fn panel_apple(ancho: i32, alto: i32) {
    PANEL.coge().prepara_fino(ancho, alto);
    PANEL_APPLE.store(true, Relaxed);
}
/// Se quiere que el panel cuente los dedos.
pub fn quiere_gestos() -> bool { CON_GESTOS.load(Relaxed) }
/// Dónde están los dedos en un panel de Apple.
pub fn dedos_apple(dedos: &[(i32, i32)], hundido: bool) {
    PANEL.coge().marco(dedos, hundido, ahora(), &mut cuenta);
    PANEL_VIVO.store(true, Relaxed);
}
pub fn teclado_apple() -> ru_usb::apple::Gustos {
    TECLADO_APPLE.store(true, Relaxed);
    ru_usb::apple::Gustos { efes: EFES.load(Relaxed), cruzadas: CRUZADAS.load(Relaxed), sin_luz: !LUZ_TECLADO.load(Relaxed) }
}
/// Lo que sale de los gestos, a la cola del gestor de ventanas.
fn cuenta(s: Suceso) {
    match s {
        Suceso::Raton { dx, dy, botones, rueda } => input_mouse(dx, dy, botones, rueda),
        Suceso::Desliza { dx, dy, fin } => llega(6, dx, dy, fin as i32, 0),
        Suceso::Zoom(n) => llega(7, n, 0, 0, 0),
        _ => {}
    }
}
/// Bytes sueltos seguidos para dar por hecho que el panel ha dejado el modo absoluto (al despertar el equipo, por ejemplo).
const PERDIDOS: u32 = 90;
fn repon_panel() {
    static VECES: AtomicU32 = AtomicU32::new(0);
    let mut p = PS2.coge();
    let veces = VECES.fetch_add(1, Relaxed);
    if veces >= 5 {
        CON_GESTOS.store(false, Relaxed); // este panel no se queda en ese modo: mejor un ratón normal
    }
    calla();
    prepara_panel(&mut p);
    DEDO_PID.store(0, Relaxed);
    manda(ESTADO, 0xAE);
    drop(p);
    registro!("ps2: el panel se había vuelto un ratón; {}", if veces >= 5 { "se deja así" } else { "gestos puestos otra vez" });
}

/// Pone (`si`) o quita el modo dedo para el programa `pid`. Devuelve 1 si queda puesto, 0 si no hay panel que lo admita.
#[unsafe(no_mangle)]
extern "C" fn ps2_dedo(si: i32, pid: i32) -> i32 {
    if !SYNAPTICS.load(Relaxed) || !HAY_PS2.load(Relaxed) {
        return 0;
    }
    let mut p = PS2.coge();
    if (si != 0) == p.dedo {
        if si != 0 {
            DEDO_PID.store(pid, Relaxed);
        }
        return si.min(1);
    }
    if p.gestos {
        // ya manda la posición: basta con darle otro uso
        p.dedo = si != 0;
        p.de_cero();
        DEDO_PID.store(if si != 0 { pid } else { 0 }, Relaxed);
        drop(p);
        registro!("ps2: modo dedo {}", if si != 0 { "puesto" } else { "quitado" });
        return si.min(1);
    }
    calla();
    if si != 0 {
        // absoluto, 80 paquetes por segundo y, si lo admite, modo W (ancho del dedo y TrackPoint dentro del paquete)
        pon_modo(0xC0 | CON_W.load(Relaxed) as u8);
        DEDO_PID.store(pid, Relaxed);
        al_raton(0xF4);
    } else {
        pon_modo(MODO_ANTES.load(Relaxed));
        DEDO_PID.store(0, Relaxed);
        raton_normal(&p);
    }
    p.dedo = si != 0;
    p.de_cero();
    manda(ESTADO, 0xAE);
    drop(p);
    registro!("ps2: modo dedo {}", if si != 0 { "puesto" } else { "quitado" });
    si.min(1)
}

/// Lo llama el gestor de ventanas cuando el dedo llega a una ventana que no es del programa que lo pidió (se ha cerrado
/// o ha perdido el foco): el panel vuelve a ser un ratón.
pub fn dedo_fuera() {
    if DEDO_PID.load(Relaxed) != 0 {
        ps2_dedo(0, 0);
    }
}
pub fn dedo_de() -> i32 { DEDO_PID.load(Relaxed) }

fn luces_ps2() {
    if HAY_PS2.load(Relaxed) {
        manda(DATO, 0xED);
        udelay(300);
        manda(DATO, kbd_leds.load(Relaxed) & 7);
    }
}

#[unsafe(no_mangle)]
extern "C" fn input_init() {
    if estado() == 0xFF {
        registro!("ps2: no hay controlador");
        return;
    }
    let mut p = PS2.coge(); // y con las interrupciones cortadas hasta el final
    manda(ESTADO, 0xAD); // los dos aparatos callados mientras se prepara
    manda(ESTADO, 0xA7);
    vacia();
    manda(ESTADO, 0x20);
    let Some(modo) = respuesta() else {
        drop(p);
        registro!("ps2: sin respuesta");
        return;
    };
    manda(ESTADO, 0x60); // sin interrupciones propias, con los dos encendidos y las teclas traducidas al juego 1
    manda(DATO, (modo & !3 | 0x40) & !0x30);
    manda(ESTADO, 0xAD); // el teclado, callado hasta el final: lo que mande se mezclaría con lo que contesta el ratón
    manda(ESTADO, 0xA8);
    let sobraban = vacia();
    let mut raras = None;
    if al_raton(0xF6).or_else(|| al_raton(0xF6)).is_some() {
        if !mira_synaptics() {
            // puede que quien lo usó antes lo dejara a medias: se pregunta otra vez, recién encendido
            let bien = de_nuevas();
            al_raton(0xF6);
            if !mira_synaptics() {
                let f = firmas();
                HAY_ALPS.store(matches!(f, [_, _, Some(e7), Some(ec)] if alps::es_v7(e7, ec)), Relaxed);
                raras = Some((bien, f));
            }
        }
        // esta secuencia de velocidades le pide a un ratón con rueda que la use
        for v in [200, 100, 80] {
            al_raton(0xF3);
            al_raton(v);
        }
        al_raton(0xF2);
        p.con_rueda = del_raton() == Some(3);
        if SYNAPTICS.load(Relaxed) || HAY_ALPS.load(Relaxed) {
            prepara_panel(&mut p);
        } else {
            al_raton(0xF4);
        }
    }
    manda(ESTADO, 0xAE);
    HAY_PS2.store(true, Relaxed);
    let (rueda, gestos) = (p.con_rueda, p.gestos);
    drop(p);
    luces_ps2();
    if let Some((bien, f)) = raras {
        // ffffffff: no contesta
        let t = f.map(|r| r.map_or(0xFFFF_FFFF, |r| (r[0] as u32) << 16 | (r[1] as u32) << 8 | r[2] as u32));
        registro!("ps2: el panel no es Synaptics (reinicio {}, sobraban {}): id {:06x}, E6 {:06x}, E7 {:06x}, EC {:06x}", if bien { "bien" } else { "sin respuesta" }, sobraban, t[0], t[1], t[2], t[3]);
    }
    registro!("ps2: listo, rueda={}{} (en Rust)", rueda as u8, if gestos { ", con gestos en el panel" } else { "" });
}
/// Deja en el registro, una vez cada una, las teclas que todavía no hacen nada: así se sabe qué manda cada portátil.
/// `s` lleva 0x100 si venía tras E0.
fn apunta_rara(s: u16) {
    static VISTAS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    if s != 0 && VISTAS[(s >> 6 & 3) as usize].fetch_or(1 << (s & 63), Relaxed) >> (s & 63) & 1 == 0 {
        registro!("teclado: tecla sin uso, {}{:02x}", if s & 0x100 != 0 { "e0 " } else { "" }, s & 0xFF);
    }
}
/// La primera vez que llega Impr Pant, de dónde: si en un equipo no captura, el registro dice si la tecla llegó.
fn apunta_impr(tecla: u8, baja: bool, de: &str) {
    static VISTA: AtomicU64 = AtomicU64::new(0);
    if tecla == 0x46 && baja && VISTA.swap(1, Relaxed) == 0 {
        registro!("teclado: Impr Pant llega ({})", de);
    }
}
/// Ha llegado algo. Se puede preguntar sin el cerrojo del núcleo.
pub fn ps2_pendiente() -> bool { HAY_PS2.load(Relaxed) && estado() & 1 != 0 }
/// Lo llama el reloj del sistema: recoge lo que haya llegado.
pub fn ps2_poll() {
    if PANEL_VIVO.load(Relaxed) {
        let mut p = PANEL.coge();
        p.pulso(ahora(), &mut cuenta);
        PANEL_VIVO.store(p.pendiente(), Relaxed);
    }
    if !HAY_PS2.load(Relaxed) {
        return;
    }
    for _ in 0..16 {
        let s = {
            let mut p = PS2.coge();
            let e = estado();
            if e & 1 == 0 {
                return;
            }
            let s = p.byte(e & 0x20 != 0, lee());
            let rara = core::mem::take(&mut p.rara);
            let perdido = p.perdidos > PERDIDOS;
            let roto = p.roto.take();
            drop(p);
            if let Some((n, b)) = roto {
                static ROTOS: AtomicU32 = AtomicU32::new(0);
                if ROTOS.fetch_add(1, Relaxed) < 4 {
                    registro!("ps2: panel ALPS, no encaja el byte {}: {:02x} {:02x} {:02x} {:02x} {:02x} {:02x}", n, b[0], b[1], b[2], b[3], b[4], b[5]);
                }
            }
            if perdido {
                return repon_panel();
            }
            apunta_rara(rara);
            s
        };
        match s {
            Some(Suceso::Tecla { tecla, baja }) => {
                apunta_impr(tecla, baja, "PS/2");
                if baja && tecla < 0xE0 {
                    PANEL.coge().teclea(ahora());
                }
                input_key(tecla, baja as i32)
            }
            Some(Suceso::Raton { dx, dy, botones, rueda }) => input_mouse(dx, dy, botones, rueda),
            Some(Suceso::Dedo { x, y, z, w, botones }) => llega(5, x, y, z | w << 8, botones),
            Some(Suceso::Paquete(b)) => if ALPS_PUESTO.load(Relaxed) { de_alps(b) } else { de_panel(b) },
            Some(Suceso::Desliza { .. } | Suceso::Zoom(_)) | None => {}
        }
    }
}

// -------------------------------------------------------------------- lo que llaman los controladores USB y las llamadas del sistema
#[unsafe(no_mangle)]
extern "C" fn input_key(tecla: u8, baja: i32) { llega(1, tecla as i32, baja, 0, 0) }
#[unsafe(no_mangle)]
extern "C" fn input_mouse(dx: i32, dy: i32, botones: i32, rueda: i32) { llega(2, dx, dy, botones, rueda) }
/// Ratones que dicen el sitio exacto (pantallas táctiles, máquinas virtuales): `x` de 0 a `mx`, `y` de 0 a `my`.
#[unsafe(no_mangle)]
extern "C" fn input_abs(x: i32, y: i32, mx: i32, my: i32, botones: i32, rueda: i32) {
    use crate::ventanas::{scr_h, scr_w};
    let a_pantalla = |v: i32, max: i32, tam: u32| (v.max(0) as u64 * tam as u64 / (max.max(0) as u64 + 1)).min(i32::MAX as u64) as i32;
    llega(3, a_pantalla(x, mx, scr_w.load(Relaxed)), a_pantalla(y, my, scr_h.load(Relaxed)), botones, rueda)
}
#[unsafe(no_mangle)]
extern "C" fn input_joy(botones: u32, dx: i32, dy: i32, cual: u32) { llega(4, botones as i32, dx, dy, cual as i32) }

/// Las teclas que avisa el controlador de los ThinkPad (`kernel/acpi.c`): apunta en `en` el código de cada aviso.
///
/// # Safety
/// `tabla` son `n` bytes y `en`, 256 números.
#[unsafe(no_mangle)]
unsafe extern "C" fn thinkpad_avisos(tabla: *const u8, n: u32, en: *mut [u16; 256]) -> i32 {
    // SEGURIDAD: lo asegura quien llama.
    unsafe { ru_entrada::thinkpad::avisos(core::slice::from_raw_parts(tabla, n as usize), &mut *en) as i32 }
}
#[unsafe(no_mangle)]
extern "C" fn thinkpad_tecla(codigo: u16) -> i32 { ru_entrada::thinkpad::tecla(codigo) as i32 }

/// Lo que cuenta un teclado, ratón o mando USB. `quien` distingue unos mandos de otros.
pub fn entra(s: ru_usb::hid::Suceso, quien: u32) {
    use ru_usb::hid::Suceso::*;
    match s {
        Tecla { tecla, baja } => {
            apunta_impr(tecla, baja, "USB");
            if baja && tecla < 0xE0 && PANEL_APPLE.load(Relaxed) {
                PANEL.coge().teclea(ahora());
            }
            input_key(tecla, baja as i32)
        }
        Raton { dx, dy, botones, rueda } => input_mouse(dx, dy, botones, rueda),
        Sitio { x, y, mx, my, botones, rueda } => input_abs(x, y, mx, my, botones, rueda),
        Mando { botones, dx, dy } => input_joy(botones, dx, dy, quien),
    }
}

/// Milisegundos desde la marca `m`.
///
/// # Safety
/// `m` es una de las marcas de arriba.
#[unsafe(no_mangle)]
unsafe extern "C" fn quieto_ms(m: *const AtomicU64) -> i64 {
    // primero la marca y después el reloj: al revés, una tecla pulsada entre las dos lecturas daría un tiempo negativo
    // SEGURIDAD: lo asegura quien llama.
    let a = unsafe { &*m }.load(Relaxed);
    ahora().saturating_sub(a) as i64
}
