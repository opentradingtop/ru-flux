//! Módulo de ALSA para los programas de Linux que corren en Polen: lo que suena va a `/dev/zunzun-sonido`, que lo mezcla con lo de los
//! demás, y lo que se graba viene de ahí mismo, del micrófono. El micrófono solo está encendido entre empezar y parar.
//! Es una pieza de las de «ioplug» de ALSA: unas cuantas funciones que la biblioteca llama. La tarjeta va a 48 kHz, 16 bits y dos lados;
//! lo que pida el programa se cambia aquí mismo. Con la pieza que tiene ALSA para eso («plug») todo parece tener 10 000 canales, y
//! Firefox los pide al abrir el micrófono y no puede.
#![no_std]
mod base;
#[path = "../sonido/cambio.rs"]
mod cambio;
use base::{guarda, llama, suelta, Caja};
use cambio::{Forma, Ritmo, RITMO};
use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use core::mem::offset_of;

/// Un cuadro de la tarjeta: dos lados de 16 bits.
const CUADRO: u64 = 4;
/// Órdenes de `/dev/zunzun-sonido` (`kernel/polen/ipc.c`).
mod orden {
    pub const CABE: i64 = 0x5A01; // lo más que puede haber pendiente
    pub const AVISA: i64 = 0x5A02; // cuánto tiene que haber para que `poll` avise
    pub const PENDIENTE: i64 = 0x5A03;
    pub const RETARDO: i64 = 0x5A04; // el fijo de la tarjeta
    pub const ESCUCHA: i64 = 0x5A05; // 1 enciende el micrófono, 0 lo apaga
}
const GRABAR: c_int = 1;
/// Al abrir: se quiere saber la frecuencia de verdad, sin cambiarla.
const SIN_CAMBIAR_RITMO: c_int = 0x10000;
/// `SND_PCM_FORMAT_S16_LE` y `SND_PCM_FORMAT_FLOAT_LE`.
const ENTERO: c_int = 2;
const DECIMAL: c_int = 14;

/// `snd_pcm_ioplug_t`, la versión 1.0.2.
#[repr(C)]
struct Enchufe {
    version: c_uint, nombre: *const c_char, opciones: c_uint, fd: c_int, avisos: c_uint, mmap_rw: c_uint, funciones: *const Funciones, mio: *mut Caja<Linea>, pcm: *mut c_void,
    sentido: c_int, estado: c_int, puesto: c_ulong, pasado: c_ulong, sin_esperar: c_int, acceso: c_int, formato: c_int, lados: c_uint, ritmo: c_uint, trozo: c_ulong, cabe: c_ulong,
}
const _: () = assert!(size_of::<Enchufe>() == 0x78 && offset_of!(Enchufe, funciones) == 0x20 && offset_of!(Enchufe, sin_esperar) == 0x50 && offset_of!(Enchufe, trozo) == 0x68);
/// `snd_pcm_channel_area_t`.
#[repr(C)]
struct Zona { donde: *mut u8, primero: c_uint, paso: c_uint }
#[repr(C)]
struct Pollfd { fd: c_int, quiero: i16, hay: i16 }
type Sencilla = unsafe extern "C" fn(*mut Enchufe) -> c_int;
/// `snd_pcm_ioplug_callback_t`.
#[repr(C)]
struct Funciones {
    empieza: Sencilla, para: Sencilla, punto: unsafe extern "C" fn(*mut Enchufe) -> c_long, pasa: unsafe extern "C" fn(*mut Enchufe, *const Zona, c_ulong, c_ulong) -> c_long, cierra: Sencilla, hw: Option<Sencilla>, sin_hw: Option<Sencilla>,
    sw: unsafe extern "C" fn(*mut Enchufe, *mut c_void) -> c_int, prepara: Sencilla, acaba: Sencilla, pausa: unsafe extern "C" fn(*mut Enchufe, c_int) -> c_int, sigue: Option<Sencilla>, cuantos: Option<Sencilla>, cuales: Option<Sencilla>,
    que_paso: unsafe extern "C" fn(*mut Enchufe, *mut Pollfd, c_uint, *mut u16) -> c_int, cuenta: Option<Sencilla>, retardo: unsafe extern "C" fn(*mut Enchufe, *mut c_long) -> c_int, mapas: [Option<Sencilla>; 3],
}
const _: () = assert!(size_of::<Funciones>() == 160 && offset_of!(Funciones, que_paso) == 112);
static FUNCIONES: Funciones = Funciones {
    empieza, para, punto, pasa, cierra, hw: None, sin_hw: None, sw, prepara, acaba, pausa, sigue: None, cuantos: None, cuales: None, que_paso, cuenta: None, retardo, mapas: [None; 3],
};
unsafe extern "C" {
    fn snd_pcm_ioplug_create(io: *mut Enchufe, nombre: *const c_char, sentido: c_int, modo: c_int) -> c_int;
    fn snd_pcm_ioplug_delete(io: *mut Enchufe) -> c_int;
    fn snd_pcm_ioplug_set_param_list(io: *mut Enchufe, cual: c_int, n: c_uint, lista: *const c_uint) -> c_int;
    fn snd_pcm_ioplug_set_param_minmax(io: *mut Enchufe, cual: c_int, min: c_uint, max: c_uint) -> c_int;
    fn snd_pcm_sw_params_get_avail_min(p: *const c_void, v: *mut c_ulong) -> c_int;
}

/// Un sonido abierto, para tocar o para grabar. Las cuentas van en cuadros del programa, menos donde se dice que son de la tarjeta.
#[repr(C)]
struct Linea {
    io: Enchufe,
    graba: bool,
    forma: Forma,
    ritmo: Ritmo,
    /// Cuadros dados o recogidos desde que se preparó, y lo último que se dijo en `punto`, que nunca va hacia atrás.
    pasados: u64,
    dicho: u64,
    /// Cuántos tiene que haber para avisar al programa.
    avisa: u64,
    /// Al grabar: si cuenta lo que haya pendiente, y los cuadros que se perdieron en una pausa, que se dan en silencio.
    oye: bool,
    mudos: u64,
}
/// Cuadros de la tarjeta que caben en cada viaje, y los que se dejan de más para que un redondeo no haga esperar a nadie.
const VIAJE: usize = 512;
const HOLGURA: u64 = 64;
impl Linea {
    fn ordena(&self, que: i64, v: &mut c_int) -> i64 {
        // SEGURIDAD: todas las órdenes leen o escriben un entero.
        unsafe { llama(16, [self.io.fd as i64, que, v as *mut c_int as i64, 0, 0, 0]) }
    }
    /// En cuadros de la tarjeta.
    fn dice(&self, que: i64) -> u64 { let mut v = 0; self.ordena(que, &mut v); v.max(0) as u64 / CUADRO }
    fn pon(&self, que: i64, cuadros: u64) { self.ordena(que, &mut ((cuadros * CUADRO).min(1 << 30) as c_int)); }
    fn escucha(&self, si: bool) -> c_int { self.ordena(orden::ESCUCHA, &mut (si as c_int)) as c_int }
    fn suyo(&self) -> u64 { self.io.ritmo.max(1) as u64 }
    fn de_tarjeta(&self, n: u64) -> u64 { (n * self.suyo()).div_ceil(RITMO as u64) }
    fn a_tarjeta(&self, n: u64) -> u64 { (n * RITMO as u64).div_ceil(self.suyo()) }
    /// Lo que queda por sonar o por recoger.
    fn pendiente(&self) -> u64 { let n = self.dice(orden::PENDIENTE); if self.graba { self.ritmo.salen(n) } else { self.de_tarjeta(n) } }
    fn prepara(&mut self) {
        if self.graba {
            self.escucha(false);
        } else {
            self.pon(orden::CABE, self.a_tarjeta(self.io.cabe) + HOLGURA);
        }
        self.forma = Forma { decimal: self.io.formato == DECIMAL, lados: self.io.lados.clamp(1, 2) as u8 };
        self.ritmo = if self.graba { Ritmo::nuevo(RITMO, self.io.ritmo) } else { Ritmo::nuevo(self.io.ritmo, RITMO) };
        (self.pasados, self.dicho, self.mudos, self.oye) = (0, 0, 0, false);
        self.pon_aviso();
    }
    fn pon_aviso(&self) {
        let n = self.a_tarjeta(if self.avisa != 0 { self.avisa } else { self.io.trozo });
        self.pon(orden::AVISA, n + if !self.graba { HOLGURA + 2 } else if self.suyo() == RITMO as u64 { 0 } else { 2 });
    }
    /// Enciende el micrófono. Lo que entró antes de ahora no vale: si ya se había contado, va en silencio.
    fn enciende(&mut self) -> c_int {
        self.mudos += if self.oye { self.pendiente() } else { 0 };
        let r = self.escucha(true);
        self.oye = r >= 0;
        r
    }
    /// Por qué cuadro va la tarjeta.
    fn punto(&mut self) -> u64 {
        let v = match (self.graba, self.oye) {
            (false, _) => self.pasados.saturating_sub(self.pendiente()),
            (true, true) => self.pasados + self.mudos + self.pendiente(),
            (true, false) => self.pasados + self.mudos,
        };
        self.dicho = self.dicho.max(v);
        self.dicho
    }
    /// Lleva o trae todo `b`, que son cuadros de la tarjeta.
    fn viaja(&self, b: *mut u8, n: usize) -> i64 {
        let mut k = 0;
        while k < n {
            // SEGURIDAD: quien llama da `n` bytes, que el núcleo lee si se toca y escribe si se graba.
            match unsafe { llama(!self.graba as i64, [self.io.fd as i64, b.wrapping_add(k) as i64, (n - k) as i64, 0, 0, 0]) } {
                0 => return -32,
                r if r < 0 => return r,
                r => k += r as usize,
            }
        }
        0
    }
    /// Pasa los cuadros de `b`, que son del programa. Da 0 o el fallo.
    fn pasa(&mut self, b: &mut [u8]) -> i64 {
        let m = self.forma.mide();
        if self.graba && self.mudos != 0 {
            let k = self.mudos.min((b.len() / m) as u64) as usize;
            let (callado, b) = b.split_at_mut(k * m);
            callado.fill(0);
            self.mudos -= k as u64;
            return if b.is_empty() { 0 } else { self.pasa(b) };
        }
        if self.suyo() == RITMO as u64 && self.forma == (Forma { decimal: false, lados: 2 }) {
            return self.viaja(b.as_mut_ptr(), b.len());
        }
        let cabe = ((VIAJE as u64 - 12) * self.suyo() / RITMO as u64).clamp(1, VIAJE as u64 - 12) as usize;
        let mut t = [[0i16; 2]; VIAJE];
        for b in b.chunks_mut(cabe * m) {
            let mut k = 0;
            if self.graba {
                let n = (self.ritmo.hacen_falta((b.len() / m) as u64) as usize).min(VIAJE);
                let r = self.viaja(t.as_mut_ptr().cast(), n * CUADRO as usize);
                if r < 0 {
                    return r;
                }
                for c in b.chunks_exact_mut(m) {
                    let v = self.ritmo.saca(|| { k += 1; t.get(k - 1).copied().unwrap_or([0; 2]) });
                    self.forma.escribe(v, c);
                }
            } else {
                for c in b.chunks_exact(m) {
                    self.ritmo.mete(self.forma.lee(c), |v| if let Some(x) = t.get_mut(k) { *x = v; k += 1 });
                }
                let r = self.viaja(t.as_mut_ptr().cast(), k * CUADRO as usize);
                if r < 0 {
                    return r;
                }
            }
        }
        0
    }
}
/// SEGURIDAD: ALSA llama con el enchufe que le dimos, que está dentro de la línea, viva hasta `cierra`, y de una en una.
unsafe fn la<'a>(io: *mut Enchufe) -> &'a mut Linea { unsafe { &mut (*(*io).mio).t } }

// SEGURIDAD de todas las que siguen: ver `la`; los demás punteros son los que promete ALSA para cada función.
unsafe extern "C" fn empieza(io: *mut Enchufe) -> c_int {
    let l = unsafe { la(io) };
    if l.graba { l.enciende() } else { 0 }
}
unsafe extern "C" fn para(io: *mut Enchufe) -> c_int {
    let l = unsafe { la(io) };
    if l.graba {
        l.escucha(false);
        l.oye = false;
    }
    0
}
unsafe extern "C" fn pausa(io: *mut Enchufe, si: c_int) -> c_int {
    let l = unsafe { la(io) };
    match (l.graba, si != 0) {
        (false, _) => 0,
        (true, true) => { l.escucha(false); 0 }
        (true, false) => l.enciende(),
    }
}
unsafe extern "C" fn prepara(io: *mut Enchufe) -> c_int {
    unsafe { la(io) }.prepara();
    0
}
unsafe extern "C" fn sw(io: *mut Enchufe, p: *mut c_void) -> c_int {
    let (l, mut v) = (unsafe { la(io) }, 0);
    if unsafe { snd_pcm_sw_params_get_avail_min(p, &mut v) } == 0 {
        l.avisa = v;
        l.pon_aviso();
    }
    0
}
unsafe extern "C" fn punto(io: *mut Enchufe) -> c_long { unsafe { la(io) }.punto() as c_long }
unsafe extern "C" fn pasa(io: *mut Enchufe, z: *const Zona, de: c_ulong, n: c_ulong) -> c_long {
    let (l, z) = unsafe { (la(io), &*z) };
    let p = z.donde.wrapping_add((z.primero as usize + z.paso as usize * de as usize) / 8);
    // SEGURIDAD: los lados van alternados, así que los `n` cuadros están seguidos a partir de ahí.
    let r = l.pasa(unsafe { core::slice::from_raw_parts_mut(p, n as usize * l.forma.mide()) });
    if r < 0 {
        return r;
    }
    l.pasados += n;
    n as c_long
}
unsafe extern "C" fn retardo(io: *mut Enchufe, d: *mut c_long) -> c_int {
    let l = unsafe { la(io) };
    let mas = if l.graba { l.mudos } else { l.de_tarjeta(l.dice(orden::RETARDO)) };
    unsafe { d.write((l.pendiente() + mas) as c_long) };
    0
}
unsafe extern "C" fn acaba(io: *mut Enchufe) -> c_int {
    let l = unsafe { la(io) };
    while !l.graba && l.dice(orden::PENDIENTE) != 0 {
        let espera = [0i64, 5_000_000];
        unsafe { llama(35, [espera.as_ptr() as i64, 0, 0, 0, 0, 0]) };
    }
    0
}
unsafe extern "C" fn que_paso(_: *mut Enchufe, f: *mut Pollfd, n: c_uint, r: *mut u16) -> c_int {
    unsafe { r.write(if n != 0 { (*f).hay as u16 } else { 0 }) };
    0
}
unsafe extern "C" fn cierra(io: *mut Enchufe) -> c_int {
    unsafe {
        llama(3, [(*io).fd as i64, 0, 0, 0, 0, 0]);
        suelta((*io).mio);
    }
    0
}

#[unsafe(no_mangle)]
static __snd_pcm_zunzun_open_dlsym_pcm_001: u8 = 0;
#[unsafe(no_mangle)]
unsafe extern "C" fn _snd_pcm_zunzun_open(pcm: *mut *mut c_void, nombre: *const c_char, _raiz: *mut c_void, _conf: *mut c_void, sentido: c_int, modo: c_int) -> c_int {
    let graba = sentido == GRABAR;
    // no lo heredan otros. ALSA solo pide pasar lo que ya cabe o ya hay, así que aquí nunca se espera de verdad
    let fd = unsafe { llama(2, [c"/dev/zunzun-sonido".as_ptr() as i64, !graba as i64 | 0x80000, 0, 0, 0, 0]) } as c_int;
    if fd < 0 {
        return fd;
    }
    let (nada, avisos) = (core::ptr::null_mut::<c_void>(), if graba { 1 } else { 4 });
    const CUENTA_SIN_FIN: c_uint = 4; // `punto` no da la vuelta al llenarse la memoria
    let io = Enchufe { version: 0x10002, nombre: c"Ru Flux".as_ptr(), opciones: CUENTA_SIN_FIN, fd, avisos, mmap_rw: 0, funciones: &FUNCIONES, mio: nada.cast(), pcm: nada, sentido: 0, estado: 0, puesto: 0, pasado: 0, sin_esperar: 0, acceso: 0, formato: 0, lados: 0, ritmo: 0, trozo: 0, cabe: 0 };
    let l = guarda(Linea { io, graba, forma: Forma { decimal: false, lados: 2 }, ritmo: Ritmo::nuevo(RITMO, RITMO), pasados: 0, dicho: 0, avisa: 0, oye: false, mudos: 0 });
    unsafe {
        if l.is_null() {
            llama(3, [fd as i64, 0, 0, 0, 0, 0]);
            return -12;
        }
        let io = &raw mut (*l).t.io;
        (*io).mio = l;
        let r = snd_pcm_ioplug_create(io, nombre, sentido, modo);
        if r < 0 {
            cierra(io);
            return r;
        }
        let (acceso, formato) = ([3, 0], [ENTERO as c_uint, DECIMAL as c_uint]); // seguido, por orden o por memoria
        let mut r = snd_pcm_ioplug_set_param_list(io, 0, 2, acceso.as_ptr()).min(snd_pcm_ioplug_set_param_list(io, 1, 2, formato.as_ptr()));
        let (lento, rapido) = if modo & SIN_CAMBIAR_RITMO != 0 { (RITMO, RITMO) } else { (8000, 192_000) };
        // lados, cuadros por segundo, bytes de cada trozo, bytes en total y trozos
        for (cual, min, max) in [(2, 1, 2), (3, lento, rapido), (4, if graba { 1024 } else { 4096 }, 65536), (5, if graba { 8192 } else { 32768 }, 262_144), (6, 2, 32)] {
            r = r.min(snd_pcm_ioplug_set_param_minmax(io, cual, min, max));
        }
        if r < 0 {
            snd_pcm_ioplug_delete(io); // llama a `cierra`
            return r;
        }
        pcm.write((*io).pcm);
    }
    0
}
