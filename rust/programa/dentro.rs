//! Programas que pintan dentro de una ventana nuestra (`WF_DENTRO`, ver `rust/ventanas`) y descargas de la red: lo que necesita el navegador.
use super::*;
use alloc::ffi::CString;
use alloc::string::String;
use alloc::vec::Vec;

pub const SUELTA_TECLA: u32 = 2;
pub const FOCO: u32 = 9;
pub const DESFOCO: u32 = 10;
pub const SALE: u32 = 13;
/// Dos dedos en el panel: `tecla` y `letra`, micras hacia abajo y hacia la derecha. Solo tras `Ventana::desliza_fino`.
pub const DESLIZA: u32 = 18;
/// Algo de una ventana de dentro: `x`, cuál; `y`, su programa; `tecla`, qué (0: ha pintado, `ACABA`: ya no está); `letra`, un número suyo.
pub const DENTRO: u32 = 19;
pub const ACABA: u32 = 0xFFFF_FFFF;

#[repr(C)]
struct Info { id: u32, x: i32, y: i32, w: i32, h: i32, clase: u32, estado: u32, lienzo: u64, titulo: [u8; 64], pid: c_int }
#[repr(C)]
struct Opciones { cab: *const c_char, trozo: Option<extern "C" fn(*const u8, c_long, *mut c_void) -> c_int>, sigue: Option<extern "C" fn(*mut c_void) -> c_int>, ctx: *mut c_void, espera_ms: c_int, cabeceras: Option<extern "C" fn(c_int, *const c_char, *mut c_void)>, gzip: c_int, vale_ip: Option<extern "C" fn(u32, *mut c_void) -> c_int> }
#[repr(C)]
struct DeHttp { estado: c_int, tls: c_int, cert: c_int, tipo: [u8; 96], fin: [u8; 1100], err: [u8; 96], icy: c_int, donde: [u8; 4096] }
const _: () = assert!(size_of::<Info>() == 112 && size_of::<Opciones>() == 64 && size_of::<DeHttp>() == 5404);
unsafe extern "C" {
    static mut z_sin_galletas: c_int;
    fn z_http_raices();
    fn z_http_ex(met: *const c_char, url: *const c_char, b: *const c_char, n: c_long, tipo: *const c_char, o: *const Opciones, sale: *mut *mut c_char, largo: *mut c_long, inf: *mut DeHttp) -> c_int;
    fn z_http_err(e: c_int) -> *const c_char;
    fn z_sitio(h: *const c_char, o: *mut c_char, cabe: c_int) -> *const c_char;
    fn z_utc_seg() -> c_long;
    fn zc_hash(alg: c_int, d: *const c_void, n: c_long, o: *mut u8);
    fn z_pick_files(t: *const c_char, ext: *const c_char, o: *mut c_char, cabe: c_int) -> c_int;
    fn z_clip_set_img(p: *const u32, w: c_int, h: c_int) -> c_int;
    fn z_clip_get_img(w: *mut c_int, h: *mut c_int) -> *mut u32;
    fn z_png_encode(px: *const u32, w: c_int, h: c_int, o: *mut *mut u8, n: *mut c_long) -> c_int;
    fn z_open_path(p: *const c_char) -> c_int;
}
fn c(s: &str) -> CString { CString::new(s.replace('\0', "")).unwrap_or_default() }

impl Evento {
    pub fn de(tipo: u32) -> Evento { Evento { tipo, ..Evento::default() } }
    pub fn en(self, x: i32, y: i32) -> Evento { Evento { x, y, ..self } }
    pub fn con(self, tecla: u32, letra: u32) -> Evento { Evento { tecla, letra, ..self } }
}
/// Manda un suceso a una ventana de dentro.
pub fn manda(id: i32, e: &Evento) { unsafe { llama4(132, 0, id as i64, e as *const Evento as i64, 0) }; }
/// Lo que ha pintado la ventana de dentro. `None` si no está o aún no hay nada.
pub fn imagen(id: i32, o: &mut Vec<u32>) -> Option<(i32, i32)> {
    for _ in 0..3 {
        // SEGURIDAD: caben `o.len()` puntos; si no bastan, el núcleo solo dice cuánto mide.
        let r = unsafe { llama4(132, 1, id as i64, o.as_mut_ptr() as i64, o.len() as i64) };
        if r <= 0 { return None; }
        let (w, h) = ((r >> 16) as usize, (r & 0xFFFF) as usize);
        if w * h <= o.len() { return Some((w as i32, h as i32)); }
        o.clear();
        o.resize(w * h, 0xFFFFFF);
    }
    None
}
/// De qué programa es una ventana y cuánto mide.
pub fn de_quien(id: i32) -> Option<(i32, i32, i32)> {
    let mut i = Info { id: 0, x: 0, y: 0, w: 0, h: 0, clase: 0, estado: 0, lienzo: 0, titulo: [0; 64], pid: 0 };
    // SEGURIDAD: `i` mide lo que `zwininfo`.
    (unsafe { llama(24, id as i64, &raw mut i as i64) } == 0).then_some((i.pid, i.w, i.h))
}
/// Dónde está una ventana de dentro, en la nuestra.
pub fn coloca(id: i32, x: i32, y: i32) { unsafe { llama4(23, id as i64, 3, x as i64, y as i64) }; }
/// Como `abre`, pero dice el número del programa, o un error.
pub fn lanza(programa: &str, con: &str) -> i32 { let (p, a) = (c(programa), c(con)); unsafe { llama(5, p.as_ptr() as i64, a.as_ptr() as i64) as i32 } }
/// Escribe un archivo sin esperar a que llegue al disco: para los de paso, en `/rd/tmp`.
pub fn escribe_paso(p: &str, b: &[u8]) -> bool { let p = c(p); unsafe { z_writefile(p.as_ptr(), b.as_ptr().cast(), b.len() as c_long) == 0 } }
/// Lo que decide de quién es una dirección: el dominio que se compra (`a.b.ejemplo.co.uk` → `ejemplo.co.uk`).
pub fn sitio(host: &str) -> String {
    let (h, mut o) = (c(host), [0u8; 130]);
    // SEGURIDAD: caben 130.
    unsafe { z_sitio(h.as_ptr(), o.as_mut_ptr().cast(), 130) };
    hasta_cero(&o).into()
}
/// Un nombre corto y sin repetir para una carpeta: 60 bits del SHA-256. El mismo que calcula `user/corola/pagina.c`.
pub fn huella(s: &str) -> String {
    let mut h = [0u8; 32];
    // SEGURIDAD: 256 son 32 bytes.
    unsafe { zc_hash(256, s.as_ptr().cast(), s.len() as c_long, h.as_mut_ptr()) };
    (0..12).map(|i| { let b = i * 5; b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"[((h[b / 8] as usize) << 8 | h[b / 8 + 1] as usize) >> (11 - b % 8) & 31] as char }).collect()
}
/// La hora universal, en segundos desde 1970, y los segundos que hay que sumarle a la que se ve para tenerla.
pub fn hora_universal() -> (u64, i64) {
    // SEGURIDAD: solo leen el reloj.
    let u = unsafe { z_utc_seg() } as i64;
    let v = segundos() as i64;
    (u.max(0) as u64, u - v)
}
pub fn zona_horaria() -> String { let mut o = [0u8; 48]; unsafe { z_zona(o.as_mut_ptr().cast(), 48) }; hasta_cero(&o).into() }
/// Varios archivos, o ninguno.
pub fn elige_archivos(titulo: &CStr, extensiones: &str) -> Vec<String> {
    let (e, mut o) = (c(extensiones), alloc::vec![0u8; 32768]);
    // SEGURIDAD: caben 32768.
    let n = unsafe { z_pick_files(titulo.as_ptr(), if extensiones.is_empty() { core::ptr::null() } else { e.as_ptr() }, o.as_mut_ptr().cast(), 32768) };
    if n == 0 { return Vec::new(); }
    hasta_cero(&o).split('\n').filter(|l| !l.is_empty()).map(String::from).collect()
}
pub fn png(px: &[u32], w: usize) -> Option<Vec<u8>> {
    if w == 0 || px.is_empty() || !px.len().is_multiple_of(w) { return None; }
    let (mut q, mut n) = (core::ptr::null_mut(), 0);
    // SEGURIDAD: la imagen mide justo eso; lo que sale es memoria nuestra y se suelta aquí.
    unsafe {
        if z_png_encode(px.as_ptr(), w as c_int, (px.len() / w) as c_int, &mut q, &mut n) != 0 || q.is_null() { return None; }
        let v = core::slice::from_raw_parts(q, n.max(0) as usize).to_vec();
        free(q.cast());
        Some(v)
    }
}
pub fn copia_imagen(px: &[u32], w: usize) { if w > 0 && !px.is_empty() && px.len().is_multiple_of(w) { unsafe { z_clip_set_img(px.as_ptr(), w as c_int, (px.len() / w) as c_int) }; } }
/// La imagen que se ha copiado, en PNG.
pub fn pega_imagen() -> Option<Vec<u8>> {
    let (mut w, mut h, mut n) = (0, 0, 0);
    // SEGURIDAD: las dos cosas son memoria nuestra y se sueltan aquí.
    unsafe {
        let p = z_clip_get_img(&mut w, &mut h);
        if p.is_null() { return None; }
        let mut q = core::ptr::null_mut();
        let r = z_png_encode(p, w, h, &mut q, &mut n);
        free(p.cast());
        if r != 0 || q.is_null() { return None; }
        let v = core::slice::from_raw_parts(q, n.max(0) as usize).to_vec();
        free(q.cast());
        Some(v)
    }
}
/// Abre un archivo con el programa que toque.
pub fn abre_ruta(p: &str) { let p = c(p); unsafe { z_open_path(p.as_ptr()) }; }

impl Ventana {
    pub fn numero(&self) -> i32 { unsafe { self.0.as_ref().id } }
    /// `zw_op`: 1 delante y con el foco, 9 pantalla completa...
    pub fn orden(&mut self, op: i64, a: i64) { unsafe { llama4(23, self.0.as_ref().id as i64, op, a, 0) }; }
    /// Que lleguen los movimientos finos del panel (`DESLIZA`), y no como saltos de rueda.
    pub fn desliza_fino(&mut self) { self.orden(13, 1); self.orden(8, 1); }
    pub fn titula(&mut self, t: &str) {
        let mut n = t.len().min(60);
        while !t.is_char_boundary(n) { n -= 1; }
        let t = c(&t[..n]);
        unsafe { llama(28, self.0.as_ref().id as i64, t.as_ptr() as i64) };
    }
}

// ------------------------------------------------------------------------------------------------ la red
/// Antes de pedir nada desde varios hilos. Las galletas las lleva quien llama.
pub fn prepara_red() { unsafe { z_sin_galletas = 1; z_http_raices(); } }
pub enum Fin { /** ha llegado entera */ Bien, /** hay que ir a otra dirección */ Va(String), /** no se ha podido: por qué */ Mal(String) }
struct Charla<'a> { trozo: &'a mut dyn FnMut(&[u8]) -> bool, cabeza: &'a mut dyn FnMut(i32, &str), estado: i32 }
extern "C" fn un_trozo(d: *const u8, n: c_long, x: *mut c_void) -> c_int {
    // SEGURIDAD: `x` es la `Charla` de `baja`, que espera a que acabe; `d` son `n` bytes.
    let x = unsafe { &mut *x.cast::<Charla>() };
    if (300..400).contains(&x.estado) { return 0; }
    !(x.trozo)(unsafe { core::slice::from_raw_parts(d, n.max(0) as usize) }) as c_int
}
extern "C" fn una_cabeza(e: c_int, h: *const c_char, x: *mut c_void) {
    // SEGURIDAD: igual.
    let x = unsafe { &mut *x.cast::<Charla>() };
    x.estado = e;
    (x.cabeza)(e, unsafe { CStr::from_ptr(h) }.to_str().unwrap_or(""));
}
/// Pide una dirección y va dando lo que llega. `cabeza` recibe el estado y las cabeceras; `trozo`, los datos (con `false`, se corta).
pub fn baja(url: &str, cabeceras: &str, cabeza: &mut dyn FnMut(i32, &str), trozo: &mut dyn FnMut(&[u8]) -> bool) -> Fin {
    let (u, h) = (c(url), c(cabeceras));
    let mut x = Charla { trozo, cabeza, estado: 0 };
    let o = Opciones { cab: h.as_ptr(), trozo: Some(un_trozo), sigue: None, ctx: (&raw mut x).cast(), espera_ms: 60000, cabeceras: Some(una_cabeza), gzip: 0, vale_ip: None };
    let Some(mut i) = Memoria::<u8>::nueva(size_of::<DeHttp>()) else { return Fin::Mal("memoria".into()) };
    // SEGURIDAD: todo vive hasta que vuelve; `i` mide lo que `zhttp_info` y son bytes a cero.
    unsafe {
        let i = i.as_mut_ptr().cast::<DeHttp>();
        let e = z_http_ex(c"GET".as_ptr(), u.as_ptr(), core::ptr::null(), 0, core::ptr::null(), &o, core::ptr::null_mut(), core::ptr::null_mut(), i);
        if e != 0 { return Fin::Mal(CStr::from_ptr(z_http_err(e)).to_str().unwrap_or("?").into()); }
        let donde = hasta_cero(&(&raw const (*i).donde).read()).into();
        if (300..400).contains(&x.estado) && x.estado != 304 { return Fin::Va(donde); }
        if x.estado >= 400 { return Fin::Mal(alloc::format!("HTTP {}", x.estado)); }
        Fin::Bien
    }
}
/// Un archivo para escribir de seguido.
pub struct Nuevo(i32);
impl Nuevo {
    pub fn crea(p: &str) -> Option<Nuevo> { let p = c(p); let f = unsafe { llama(40, p.as_ptr() as i64, 2 | 4 | 8) } as i32; (f >= 0).then_some(Nuevo(f)) }
    pub fn escribe(&mut self, mut b: &[u8]) -> bool {
        while !b.is_empty() {
            let r = unsafe { llama3(43, self.0 as i64, b.as_ptr() as i64, b.len() as i64) };
            if r <= 0 { return false; }
            b = &b[(r as usize).min(b.len())..];
        }
        true
    }
}
impl Drop for Nuevo { fn drop(&mut self) { unsafe { llama(41, self.0 as i64, 0); llama(51, 0, 0) }; } }

/// Como `Campo`, para textos largos (una dirección).
pub struct CampoLargo { b: Vec<u8>, cur: c_int }
const LARGO: usize = 4096;
impl CampoLargo {
    pub fn nuevo() -> CampoLargo { CampoLargo { b: alloc::vec![0; LARGO], cur: 0 } }
    pub fn pon(&mut self, t: &str) {
        let mut n = t.len().min(LARGO - 1);
        while !t.is_char_boundary(n) { n -= 1; }
        self.b.fill(0);
        self.b[..n].copy_from_slice(&t.as_bytes()[..n]);
        self.cur = n as c_int;
    }
    pub fn t(&self) -> &str { hasta_cero(&self.b) }
    pub fn dibuja(&self, v: &mut Ventana, (x, y, w, h): (i32, i32, i32, i32), activa: bool) { unsafe { ui_input(v.0.as_ptr(), x, y, w, h, self.b.as_ptr().cast(), self.cur, activa as c_int) } }
    pub fn tecla(&mut self, e: &Evento) -> bool {
        let (antes, mut e) = (self.b.clone(), *e);
        // SEGURIDAD: caben `LARGO` bytes, contando el cero.
        unsafe { ui_input_key(self.b.as_mut_ptr().cast(), LARGO as c_int, &mut self.cur, &mut e) };
        self.b != antes
    }
    pub fn pulsa(&mut self, v: &mut Ventana, e: &Evento) {
        let mut e = *e;
        unsafe { if e.boton & 2 != 0 { ui_input_menu(v.0.as_ptr(), self.b.as_mut_ptr().cast(), LARGO as c_int, &mut self.cur, &mut e); } else { ui_input_click(v.0.as_ptr(), &mut e, self.b.as_ptr().cast(), &mut self.cur); } }
    }
    pub fn elige_todo(&mut self) { unsafe { ui_input_selall(self.b.as_ptr().cast(), &mut self.cur) } }
}
unsafe extern "C" { fn ui_input_selall(b: *const c_char, cur: *mut c_int); }
