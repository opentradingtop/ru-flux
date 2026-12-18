//! Lo que necesita un programa de Ru Flux escrito en Rust: ventana, dibujo, eventos y llamadas al sistema.
//! De momento se apoya en la biblioteca en C (`user/lib`); cuando esta pase a Rust, los programas no cambian.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
extern crate alloc;
use core::arch::asm;
use core::ffi::{c_char, c_int, c_long, c_void, CStr};
use core::ptr::NonNull;
pub use ru_comun::{Cadena, Porcentaje, Tamano};
pub use ru_cara as cara;
pub use ru_gps as gps;
pub use ru_sonido as sonido;
pub use ru_vision as vision;
pub mod camara;
pub mod microfono;
pub mod ojo;
pub mod serie;
pub mod video;

#[repr(C)]
struct ZWin { id: c_int, w: c_int, h: c_int, px: *mut u32, recorte: [c_int; 4], zs: *mut c_void }

/// Igual que `zevent` de `user/lib/z.h`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Evento { pub tipo: u32, ventana: u32, pub x: i32, pub y: i32, pub tecla: u32, pub letra: u32, pub mods: u32, pub boton: u32 }
pub const TECLA: u32 = 1;
pub const PULSA: u32 = 4;
pub const CERRAR: u32 = 7;
pub const CAMBIA: u32 = 8;
pub const REDIBUJA: u32 = 16;
pub const MUEVE: u32 = 3;
pub const SUELTA: u32 = 5;
/// El dedo en el panel en modo dedo (ver `dedo`): `x`,`y` del panel (la y hacia arriba), `tecla` = presión | ancho << 8.
pub const DEDO: u32 = 17;
pub const CON_MARCO: u32 = 1;
pub const REDIMENSIONABLE: u32 = 2;

/// Igual que `ztheme`.
#[repr(C)]
struct Tema { marco: [u32; 10], acc: u32, acc2: u32, fondo: u32, panel: u32, linea: u32, texto: u32, apagado: u32, blanco: u32, varios: [u32; 7], idioma: u32, gen_: u32 }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Proceso { pub pid: c_int, pub hilos: c_int, nombre: [u8; 32], pub mem_kb: u64, pub cpu_ms: u64 }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Sistema { pub mem_total: u64, pub mem_libre: u64, pub activo_ms: u64, pub ancho: u32, pub alto: u32, pub procesos: u32, pub modo: u32, cpu: [u8; 49], _r1: [u8; 7], pub tsc_khz: u64, pub teclado: c_int, _mac: [u8; 6], _r2: [u8; 2] }
const _: () = assert!(size_of::<Proceso>() == 56 && size_of::<Sistema>() == 120 && size_of::<Tema>() == 108 && size_of::<Evento>() == 32);

unsafe extern "C" {
    static TH: Tema;
    fn tr(s: *const c_char) -> *const c_char;
    fn zw_new(t: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, f: u32) -> *mut ZWin;
    fn zw_present(w: *mut ZWin);
    fn zw_resized(w: *mut ZWin, a: c_int, b: c_int);
    fn z_event(e: *mut Evento, ms: c_long) -> c_int;
    fn zs_area(w: *mut ZWin, x: c_int, y: c_int, a: c_int, b: c_int, s: c_int);
    fn zs_show(w: *mut ZWin);
    fn zs_event(w: *mut ZWin, e: *mut Evento) -> c_int;
    fn g_rect(w: *mut ZWin, x: c_int, y: c_int, a: c_int, b: c_int, c: u32);
    fn g_grad(w: *mut ZWin, x: c_int, y: c_int, a: c_int, b: c_int, c: u32, d: u32);
    fn g_line(w: *mut ZWin, x: c_int, y: c_int, a: c_int, b: c_int, c: u32);
    fn g_circle(w: *mut ZWin, x: c_int, y: c_int, r: c_int, c: u32, lleno: c_int);
    fn g_text(w: *mut ZWin, x: c_int, y: c_int, s: *const c_char, c: u32) -> c_int;
    fn g_textb(w: *mut ZWin, x: c_int, y: c_int, s: *const c_char, c: u32) -> c_int;
    fn g_text2(w: *mut ZWin, x: c_int, y: c_int, s: *const c_char, c: u32, e: c_int) -> c_int;
    fn g_textw(s: *const c_char) -> c_int;
    fn ui_button(w: *mut ZWin, x: c_int, y: c_int, a: c_int, b: c_int, s: *const c_char, e: c_int);
    fn calloc(n: usize, t: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn z_readfile(p: *const c_char, n: *mut c_long) -> *mut u8;
    fn zw_close(w: *mut ZWin);
    fn z_docdir(o: *mut c_char);
    fn z_writefile(p: *const c_char, b: *const c_void, n: c_long) -> c_int;
    fn z_png_save(p: *const c_char, px: *const u32, w: c_int, h: c_int) -> c_int;
    fn z_jpeg_decode(d: *const u8, n: c_long, o: *mut *mut u32, w: *mut c_int, h: *mut c_int) -> c_int;
    fn zp_print_text(t: *const c_char, sub: *const c_char, s: *const c_char, fija: c_int) -> c_int;
}

/// Llamada al sistema (int 0x40), igual que `sc5`. Quien la usa responde de que los punteros valgan.
unsafe fn llama(n: i64, a: i64, b: i64) -> i64 { unsafe { llama3(n, a, b, 0) } }
unsafe fn llama3(n: i64, a: i64, b: i64, c: i64) -> i64 { unsafe { llama4(n, a, b, c, 0) } }
unsafe fn llama4(n: i64, a: i64, b: i64, c: i64, d: i64) -> i64 {
    let r: i64;
    // SEGURIDAD: el compilador se reserva rbx, así que se guarda y se repone a mano.
    unsafe { asm!("xchg rbx, {a}", "int 0x40", "xchg rbx, {a}", a = inout(reg) a => _, inout("rax") n => r, in("rcx") b, in("rdx") c, in("rsi") d, in("rdi") 0i64) };
    r
}

/// Traduce un texto fijo al idioma del sistema (`tools/traducciones.tsv`).
pub fn trad(s: &'static CStr) -> &'static CStr {
    // SEGURIDAD: `tr` devuelve la entrada de la tabla (que vive siempre) o el mismo texto, que aquí siempre es fijo.
    unsafe { CStr::from_ptr(tr(s.as_ptr())) }
}
pub fn trad_t(s: &'static CStr) -> &'static str {
    trad(s).to_str().unwrap_or("?")
}
pub fn en_espanol() -> bool {
    // SEGURIDAD: la biblioteca lo rellena antes de `main`; solo se lee.
    unsafe { (&raw const TH.idioma).read_volatile() == 0 }
}
pub fn tamano(bytes: u64) -> Tamano {
    Tamano { bytes, coma: en_espanol() }
}
pub fn ahora_ms() -> u64 {
    // SEGURIDAD: sin punteros.
    unsafe { llama(3, 0, 0) as u64 }
}
pub fn anota(s: &CStr) {
    // SEGURIDAD: cadena terminada en cero que el núcleo copia.
    unsafe { llama(12, s.as_ptr() as i64, 0) };
}
pub fn termina(pid: c_int) {
    // SEGURIDAD: sin punteros.
    unsafe { llama(6, pid as i64, 0) };
}
/// Núcleos del procesador que hay en marcha, y en `o` lo que llevan trabajado: la hora, y después dos números por núcleo
/// (trabajando y, de eso, esperando para entrar en el sistema), todo en microsegundos.
pub fn nucleos(o: &mut [u64]) -> usize {
    // SEGURIDAD: el sistema escribe como mucho `len` números.
    unsafe { llama3(124, 0, o.as_mut_ptr() as i64, o.len() as i64) }.max(0) as usize
}
/// Cuántos de ellos se usan (se puede elegir en Configuración).
pub fn nucleos_en_uso() -> usize {
    // SEGURIDAD: sin punteros.
    unsafe { llama(124, 2, 0) }.max(1) as usize
}
fn hasta_cero(b: &[u8]) -> &str {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    core::str::from_utf8(&b[..n]).unwrap_or("?")
}
impl Proceso {
    pub const NADA: Proceso = Proceso { pid: 0, hilos: 0, nombre: [0; 32], mem_kb: 0, cpu_ms: 0 };
    pub fn nombre(&self) -> &str {
        hasta_cero(&self.nombre)
    }
}
pub fn procesos(o: &mut [Proceso]) -> usize {
    // SEGURIDAD: el núcleo escribe como mucho `len` elementos con esta misma forma.
    let n = unsafe { llama(7, o.as_mut_ptr() as i64, o.len() as i64) };
    (n.max(0) as usize).min(o.len())
}
impl Sistema {
    pub fn lee() -> Sistema {
        let mut s = Sistema { mem_total: 0, mem_libre: 0, activo_ms: 0, ancho: 0, alto: 0, procesos: 0, modo: 0, cpu: [0; 49], _r1: [0; 7], tsc_khz: 0, teclado: 0, _mac: [0; 6], _r2: [0; 2] };
        // SEGURIDAD: el núcleo rellena esta misma estructura (`zsys_t`).
        unsafe { llama(8, &raw mut s as i64, 0) };
        s
    }
    pub fn cpu(&self) -> &str {
        hasta_cero(&self.cpu)
    }
    pub fn mem_usada(&self) -> u64 {
        self.mem_total.saturating_sub(self.mem_libre)
    }
    pub fn arranque(&self) -> &'static str {
        if self.modo == 2 { "UEFI" } else { "BIOS" }
    }
}
/// Lo que le han escrito detrás del nombre del programa. `a` es lo que recibe `main`.
pub fn argumentos(a: *const c_char) -> &'static str {
    // SEGURIDAD: el sistema deja ahí una cadena terminada en cero que dura tanto como el programa, o nada.
    if a.is_null() { "" } else { unsafe { CStr::from_ptr(a) }.to_str().unwrap_or("").trim() }
}
/// Deja un texto en el portapapeles.
pub fn copia(t: &str) {
    // SEGURIDAD: el sistema copia `len` bytes de `t`.
    unsafe { llama(15, t.as_ptr() as i64, t.len() as i64) };
}
pub fn imprime(titulo: &CStr, texto: &CStr) {
    // SEGURIDAD: cadenas terminadas en cero; el diálogo vuelve antes de que dejen de valer.
    unsafe { zp_print_text(titulo.as_ptr(), core::ptr::null(), texto.as_ptr(), 1) };
}

/// Memoria para cosas grandes, a cero. Solo de números: cualquier contenido vale.
pub struct Memoria<T: Numero> { p: NonNull<T>, n: usize }
pub trait Numero: Copy {}
impl Numero for u8 {}
impl Numero for u32 {}
impl Numero for i16 {}
impl Numero for i32 {}
impl<T: Numero> Memoria<T> {
    pub fn nueva(n: usize) -> Option<Memoria<T>> {
        // SEGURIDAD: `calloc` comprueba la multiplicación y devuelve memoria a cero, o nada.
        NonNull::new(unsafe { calloc(n.max(1), size_of::<T>()) }.cast()).map(|p| Memoria { p, n })
    }
}
impl<T: Numero> core::ops::Deref for Memoria<T> {
    type Target = [T];
    // SEGURIDAD: son `n` números inicializados, y nuestros.
    fn deref(&self) -> &[T] { unsafe { core::slice::from_raw_parts(self.p.as_ptr(), self.n) } }
}
impl<T: Numero> core::ops::DerefMut for Memoria<T> {
    // SEGURIDAD: como arriba, y `&mut` asegura que nadie más mira.
    fn deref_mut(&mut self) -> &mut [T] { unsafe { core::slice::from_raw_parts_mut(self.p.as_ptr(), self.n) } }
}
impl<T: Numero> Drop for Memoria<T> {
    // SEGURIDAD: salió de `calloc` y se suelta una vez.
    fn drop(&mut self) { unsafe { free(self.p.as_ptr().cast()) } }
}

/// Fecha y hora del equipo: año, mes, día, hora, minuto y segundo.
pub fn fecha() -> [u32; 6] {
    let mut t = [0u32; 6];
    // SEGURIDAD: el sistema escribe los seis números.
    unsafe { llama(4, t.as_mut_ptr() as i64, 0) };
    t.reverse();
    t
}
/// La carpeta de los documentos de quien usa el equipo.
pub fn documentos() -> Cadena<200> {
    let (mut b, mut c) = ([0u8; 200], Cadena::nueva());
    // SEGURIDAD: la biblioteca escribe ahí menos de 160 letras, terminadas en cero.
    unsafe { z_docdir(b.as_mut_ptr().cast()) };
    let _ = core::fmt::Write::write_str(&mut c, hasta_cero(&b));
    c
}
pub fn crea_carpeta(p: &CStr) {
    // SEGURIDAD: cadena terminada en cero.
    unsafe { llama(47, p.as_ptr() as i64, 0) };
}
pub fn guarda(p: &CStr, b: &[u8]) -> bool {
    // SEGURIDAD: una cadena terminada en cero y `len` bytes. Después, que llegue al disco.
    unsafe { let bien = z_writefile(p.as_ptr(), b.as_ptr().cast(), b.len() as c_long) == 0; llama(51, 0, 0); bien }
}
/// Guarda una imagen en PNG.
pub fn guarda_png(p: &CStr, px: &[u32], w: usize) -> bool {
    if w == 0 || px.len() % w != 0 {
        return false;
    }
    // SEGURIDAD: la imagen mide justo `w` por lo que salga.
    unsafe { let bien = z_png_save(p.as_ptr(), px.as_ptr(), w as c_int, (px.len() / w) as c_int) == 0; llama(51, 0, 0); bien }
}
/// Abre un JPEG y deja sus puntos en `o`, si mide justo `w` de ancho y cabe.
pub fn abre_jpeg(b: &[u8], o: &mut [u32], w: usize) -> bool {
    let (mut px, mut a, mut h) = (core::ptr::null_mut(), 0, 0);
    // SEGURIDAD: `b` son `len` bytes; si vuelve con 0, hay `a` por `h` puntos en memoria nuestra, que se suelta aquí.
    unsafe {
        if z_jpeg_decode(b.as_ptr(), b.len() as c_long, &mut px, &mut a, &mut h) != 0 || px.is_null() {
            return false;
        }
        let bien = a as usize == w && a as usize * h as usize == o.len();
        if bien {
            o.copy_from_slice(core::slice::from_raw_parts(px, o.len()));
        }
        free(px.cast());
        bien
    }
}
/// Hay un vídeo en marcha: que no salte el salvapantallas. Hay que repetirlo cada pocos segundos.
pub fn viendo() {
    // SEGURIDAD: sin punteros.
    unsafe { llama(110, 2, 0) };
}
/// Echa a andar otro programa.
pub fn abre(programa: &CStr, con: &CStr) {
    // SEGURIDAD: dos cadenas terminadas en cero.
    unsafe { llama(5, programa.as_ptr() as i64, con.as_ptr() as i64) };
}

/// Colores del tema elegido por el usuario.
#[derive(Clone, Copy)]
pub struct Colores { pub acc: u32, pub acc2: u32, pub panel: u32, pub texto: u32, pub apagado: u32, pub blanco: u32 }
pub fn colores() -> Colores {
    // SEGURIDAD: la biblioteca actualiza el tema entre eventos, en este mismo hilo.
    unsafe { Colores { acc: TH.acc, acc2: TH.acc2, panel: TH.panel, texto: TH.texto, apagado: TH.apagado, blanco: TH.blanco } }
}

/// La memoria dinámica de Rust (`Vec`, `String`) sale del `malloc` de `user/lib`, que alinea a 16 bytes. Lo que pide más
/// alineación (casi nunca) se pide con sitio de sobra y se guarda delante dónde empezaba de verdad.
struct Malloc;
// SEGURIDAD de todo el bloque: `malloc`, `realloc` y `free` son los de la biblioteca de C, que valen desde cualquier hilo.
unsafe impl core::alloc::GlobalAlloc for Malloc {
    unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
        if l.align() <= 16 {
            return unsafe { malloc(l.size().max(1)) }.cast();
        }
        let base: *mut u8 = unsafe { malloc(l.size() + l.align() + 8) }.cast();
        if base.is_null() {
            return base;
        }
        let p = (base as usize + 8 + l.align() - 1) & !(l.align() - 1);
        // SEGURIDAD: entre `base` y `p` hay al menos 8 bytes, dentro de lo pedido.
        unsafe { (p as *mut *mut u8).sub(1).write_unaligned(base) };
        p as *mut u8
    }
    unsafe fn dealloc(&self, p: *mut u8, l: core::alloc::Layout) {
        if l.align() <= 16 {
            unsafe { free(p.cast()) }
        } else {
            unsafe { free((p as *mut *mut u8).sub(1).read_unaligned().cast()) }
        }
    }
    unsafe fn realloc(&self, p: *mut u8, l: core::alloc::Layout, n: usize) -> *mut u8 {
        if l.align() <= 16 {
            return unsafe { realloc(p.cast(), n.max(1)) }.cast();
        }
        let q = unsafe { self.alloc(core::alloc::Layout::from_size_align_unchecked(n, l.align())) };
        if !q.is_null() {
            unsafe {
                core::ptr::copy_nonoverlapping(p, q, l.size().min(n));
                self.dealloc(p, l);
            }
        }
        q
    }
}
#[global_allocator]
static MEMORIA: Malloc = Malloc;

/// Lee un archivo entero.
pub fn lee(p: &CStr) -> Option<alloc::vec::Vec<u8>> {
    let mut n: c_long = 0;
    // SEGURIDAD: cadena terminada en cero; si no es nulo, son `n` bytes en memoria nuestra, que se copian y se sueltan.
    unsafe {
        let d = z_readfile(p.as_ptr(), &mut n);
        if d.is_null() {
            return None;
        }
        let v = core::slice::from_raw_parts(d, n.max(0) as usize).to_vec();
        free(d.cast());
        Some(v)
    }
}
/// Pone (`si`) o quita el "modo dedo" del panel táctil: la ventana activa recibe `DEDO` con la posición y la presión
/// del dedo en vez de mover el ratón. `false` si el equipo no lo admite (o no es un panel Synaptics).
pub fn dedo(si: bool) -> bool {
    // SEGURIDAD: sin punteros.
    unsafe { llama(128, si as i64, 0) == 1 }
}

pub struct Ventana(NonNull<ZWin>);
// SEGURIDAD de todo el bloque: el puntero viene de `zw_new`, no se libera nunca y lo usa un solo hilo (la ventana no es
// `Send`). Las funciones de dibujo recortan a la ventana y copian los textos si los guardan.
impl Ventana {
    pub fn nueva(titulo: &'static CStr, w: i32, h: i32, modo: u32) -> Option<Ventana> {
        NonNull::new(unsafe { zw_new(titulo.as_ptr(), -1, 0, w, h, modo) }).map(Ventana)
    }
    /// Cierra la ventana (para las que se abren un rato, como un diálogo).
    pub fn cierra(self) { unsafe { zw_close(self.0.as_ptr()) } }
    pub fn ancho(&self) -> i32 { unsafe { self.0.as_ref().w } }
    pub fn alto(&self) -> i32 { unsafe { self.0.as_ref().h } }
    /// Los puntos de la ventana, fila a fila, con su ancho y su alto.
    pub fn puntos(&mut self) -> (&mut [u32], usize, usize) {
        let v = unsafe { self.0.as_ref() };
        let (w, h) = (v.w.max(0) as usize, v.h.max(0) as usize);
        (unsafe { core::slice::from_raw_parts_mut(v.px, w * h) }, w, h)
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) { unsafe { g_rect(self.0.as_ptr(), x, y, w, h, c) } }
    pub fn degradado(&mut self, x: i32, y: i32, w: i32, h: i32, a: u32, b: u32) { unsafe { g_grad(self.0.as_ptr(), x, y, w, h, a, b) } }
    pub fn linea(&mut self, x: i32, y: i32, a: i32, b: i32, c: u32) { unsafe { g_line(self.0.as_ptr(), x, y, a, b, c) } }
    pub fn circulo(&mut self, x: i32, y: i32, r: i32, c: u32) { unsafe { g_circle(self.0.as_ptr(), x, y, r, c, 1) } }
    pub fn aro(&mut self, x: i32, y: i32, r: i32, c: u32) { unsafe { g_circle(self.0.as_ptr(), x, y, r, c, 0) } }
    pub fn texto(&mut self, x: i32, y: i32, s: &CStr, c: u32) { unsafe { g_text(self.0.as_ptr(), x, y, s.as_ptr(), c) }; }
    pub fn negrita(&mut self, x: i32, y: i32, s: &CStr, c: u32) { unsafe { g_textb(self.0.as_ptr(), x, y, s.as_ptr(), c) }; }
    pub fn grande(&mut self, x: i32, y: i32, s: &CStr, c: u32, escala: i32) { unsafe { g_text2(self.0.as_ptr(), x, y, s.as_ptr(), c, escala) }; }
    pub fn boton(&mut self, x: i32, y: i32, w: i32, h: i32, s: &'static CStr, estado: i32) { unsafe { ui_button(self.0.as_ptr(), x, y, w, h, s.as_ptr(), estado) } }
    /// Un botón con un texto que no se traduce.
    pub fn boton_t(&mut self, x: i32, y: i32, w: i32, h: i32, s: &CStr) { unsafe { ui_button(self.0.as_ptr(), x, y, w, h, s.as_ptr(), 0) } }
    /// Empieza a dibujar; lo escrito por encima de `hasta` se podrá seleccionar con el ratón.
    pub fn empieza(&mut self, hasta: i32) { let w = self.ancho(); unsafe { zs_area(self.0.as_ptr(), 0, 0, w, hasta, 0) } }
    pub fn presenta(&mut self) { unsafe { zs_show(self.0.as_ptr()); zw_present(self.0.as_ptr()) } }
    /// Espera un evento de esta ventana hasta `ms` (-1: sin límite). Ya atiende la selección de texto y el tamaño.
    pub fn espera(&mut self, ms: i64) -> Option<Evento> {
        let mut e = Evento::default();
        if unsafe { z_event(&mut e, ms) } == 0 { return None; }
        if e.tipo == REDIBUJA { return Some(e); }
        if e.ventana != unsafe { self.0.as_ref().id } as u32 { return None; }
        if unsafe { zs_event(self.0.as_ptr(), &mut e) } != 0 { e.tipo = REDIBUJA; }
        if e.tipo == CAMBIA { unsafe { zw_resized(self.0.as_ptr(), e.x, e.y) }; }
        Some(e)
    }
}
pub fn ancho_texto(s: &CStr) -> i32 {
    // SEGURIDAD: cadena terminada en cero.
    unsafe { g_textw(s.as_ptr()) }
}

#[panic_handler]
fn panico(i: &core::panic::PanicInfo) -> ! {
    let mut t = Cadena::<240>::nueva();
    let _ = core::fmt::Write::write_fmt(&mut t, format_args!("Rust: {i}"));
    anota(t.c());
    loop {
        // SEGURIDAD: termina el programa con el código de error 101.
        unsafe { llama(0, 101, 0) };
    }
}
