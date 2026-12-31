//! Imprimir desde un programa en Rust: las impresoras instaladas, preguntarles qué son, dibujar un documento y mandarlo. Se apoya en `user/lib/zprint.c`.
use super::*;
use alloc::ffi::CString;
use alloc::string::String;
use alloc::vec::Vec;

/// Igual que `zprinter` de `user/lib/z.h`. Los textos acaban en cero.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Impresora { nombre: [u8; 64], direccion: [u8; 160], lengua: [u8; 8], modelo: [u8; 64], pub carta: c_int, pub color: c_int, pub primera: c_int, pub ppp: c_int }
/// Igual que `zusbprn`: dónde está enchufada y lo que dice de sí misma.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Usb { id: [u8; 16], ficha: [u8; 240] }
/// Igual que `zpset`: el papel (en puntos, 1/72 de pulgada), cómo se imprime y el margen al que la impresora no llega.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Hoja { pub ancho: f64, pub alto: f64, pub carta: c_int, pub tumbada: c_int, pub copias: c_int, pub desde: c_int, pub hasta: c_int, pub color: c_int, pub ppp: c_int, pub calidad: c_int, pub encaje: c_int, pub mx: f64, pub my: f64 }
/// Igual que `znet`; de aquí solo hace falta la dirección.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Red { mac: [u8; 6], estados: [u8; 3], ip: u32, otras: [u32; 3], cuentas: [u64; 4], nombre: [u8; 8], clase: [u8; 16] }
const _: () = assert!(size_of::<Impresora>() == 312 && size_of::<Usb>() == 256 && size_of::<Hoja>() == 72 && size_of::<Red>() == 88);
#[repr(C)]
struct Documento { _p: [u8; 0] }

unsafe extern "C" {
    fn zp_printers(o: *mut Impresora, max: c_int) -> c_int;
    fn zp_save_printers(o: *const Impresora, n: c_int) -> c_int;
    fn zp_usb_list(o: *mut Usb, max: c_int) -> c_int;
    fn zp_guess_lang(s: *const c_char) -> *const c_char;
    fn zp_ipp_query(uri: *const c_char, modelo: *mut c_char, mcabe: c_int, formatos: *mut c_char, fcabe: c_int, color: *mut c_int) -> c_int;
    fn zp_new(s: *const Hoja) -> *mut Documento;
    fn zp_free(d: *mut Documento);
    fn zp_page(d: *mut Documento);
    fn zp_text(d: *mut Documento, x: f64, y: f64, letra: c_int, cuerpo: f64, c: u32, s: *const c_char);
    fn zp_rect(d: *mut Documento, x: f64, y: f64, w: f64, h: f64, dentro: u32, borde: u32, grueso: f64);
    fn zp_line(d: *mut Documento, x: f64, y: f64, a: f64, b: f64, c: u32, grueso: f64);
    fn zp_textw(letra: c_int, cuerpo: f64, s: *const c_char) -> f64;
    fn zp_print(d: *mut Documento, p: *const Impresora, s: *const Hoja, trabajo: *const c_char) -> c_int;
    fn z_parse_ip(s: *const c_char, ip: *mut u32) -> c_int;
    fn z_errstr(e: c_int) -> *const c_char;
    fn z_cos(a: f64) -> f64;
    fn z_sin(a: f64) -> f64;
}
/// Las letras que hay para imprimir (`ZPF_*`).
pub const NORMAL: i32 = 0;
pub const NEGRITA: i32 = 1;
pub const ROMANA: i32 = 2;
pub const ROMANA_NEGRITA: i32 = 3;
pub const FIJA: i32 = 4;
/// Sin relleno, o sin borde.
pub const NADA: u32 = 0xFF00_0000;

fn texto(b: &[u8]) -> String { String::from_utf8_lossy(b.split(|&c| c == 0).next().unwrap_or(b"")).into_owned() }
/// Copia un texto con su cero al final; si no cabe se corta, sin partir una letra.
fn pon(b: &mut [u8], t: &str) {
    let mut n = t.len().min(b.len() - 1);
    while !t.is_char_boundary(n) { n -= 1; }
    b.fill(0);
    b[..n].copy_from_slice(&t.as_bytes()[..n]);
}
fn cadena(t: &str) -> CString { CString::new(t.split('\0').next().unwrap_or("")).unwrap_or_default() }

impl Impresora {
    pub fn nueva(nombre: &str, direccion: &str, lengua: &str, modelo: &str) -> Impresora {
        let mut p = Impresora { nombre: [0; 64], direccion: [0; 160], lengua: [0; 8], modelo: [0; 64], carta: 0, color: 0, primera: 0, ppp: 300 };
        pon(&mut p.nombre, nombre);
        pon(&mut p.direccion, direccion);
        pon(&mut p.modelo, modelo);
        p.pon_lengua(lengua);
        p
    }
    pub fn nombre(&self) -> String { texto(&self.nombre) }
    pub fn direccion(&self) -> String { texto(&self.direccion) }
    pub fn lengua(&self) -> String { texto(&self.lengua) }
    pub fn modelo(&self) -> String { texto(&self.modelo) }
    pub fn pon_lengua(&mut self, l: &str) { pon(&mut self.lengua, l); }
}
/// Las impresoras instaladas, como mucho `max`.
pub fn instaladas(max: usize) -> Vec<Impresora> {
    let mut v = alloc::vec![Impresora::nueva("", "", "", ""); max];
    // SEGURIDAD: la biblioteca rellena como mucho `max` con esta misma forma.
    let n = unsafe { zp_printers(v.as_mut_ptr(), max as c_int) };
    v.truncate(n.max(0) as usize);
    v
}
pub fn guarda_instaladas(v: &[Impresora]) -> Result<(), String> {
    // SEGURIDAD: son `len` impresoras.
    match unsafe { zp_save_printers(v.as_ptr(), v.len() as c_int) } { 0 => Ok(()), e => Err(que_paso(e)) }
}
/// Lo que significa un error del sistema, en el idioma del usuario.
pub fn que_paso(e: i32) -> String {
    // SEGURIDAD: devuelve siempre un texto fijo acabado en cero.
    unsafe { CStr::from_ptr(z_errstr(e)) }.to_string_lossy().into_owned()
}

impl Usb {
    pub fn id(&self) -> String { texto(&self.id) }
    pub fn ficha(&self) -> String { texto(&self.ficha) }
}
/// Las impresoras que hay enchufadas por USB.
pub fn enchufadas() -> Vec<Usb> {
    let mut v = alloc::vec![Usb { id: [0; 16], ficha: [0; 240] }; 8];
    // SEGURIDAD: la biblioteca rellena como mucho las que se le dicen.
    let n = unsafe { zp_usb_list(v.as_mut_ptr(), v.len() as c_int) };
    v.truncate(n.max(0) as usize);
    v
}
/// El lenguaje que entiende una impresora, según lo que dice de sí misma. Nada: uno propio, que no se puede usar.
pub fn adivina(ficha: &str) -> Option<&'static str> {
    // SEGURIDAD: devuelve un texto fijo, o nulo.
    unsafe {
        let p = zp_guess_lang(cadena(ficha).as_ptr());
        if p.is_null() { None } else { CStr::from_ptr(p).to_str().ok() }
    }
}
/// Pregunta por IPP: el modelo, los formatos que admite y si imprime en color.
pub fn pregunta(uri: &str) -> Option<(String, String, bool)> {
    let (mut m, mut f, mut color) = ([0u8; 64], [0u8; 600], 0);
    // SEGURIDAD: no escribe más de lo que se dice, y lo deja acabado en cero.
    let r = unsafe { zp_ipp_query(cadena(uri).as_ptr(), m.as_mut_ptr().cast(), m.len() as c_int, f.as_mut_ptr().cast(), f.len() as c_int, &mut color) };
    (r == 0).then(|| (texto(&m), texto(&f), color != 0))
}

/// Una dirección de Internet, con el primer número en los 8 bits de abajo.
#[derive(Clone, Copy, PartialEq)]
pub struct Ip(pub u32);
impl core::fmt::Display for Ip {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { let [a, b, c, d] = self.0.to_le_bytes(); write!(f, "{a}.{b}.{c}.{d}") }
}
/// La de este equipo, si hay red.
pub fn mi_ip() -> Option<Ip> {
    let mut r = Red::default();
    // SEGURIDAD: el núcleo rellena esta misma estructura.
    let e = unsafe { llama(66, &raw mut r as i64, 0) };
    (e == 0 && r.ip != 0).then_some(Ip(r.ip))
}
/// La de un equipo, por su nombre o escrita con números.
pub fn resuelve(equipo: &str) -> Option<Ip> {
    let (h, mut ip) = (cadena(equipo), 0u32);
    // SEGURIDAD: cadena acabada en cero, y se escribe un solo número. `z_parse_ip` da 1 si eran números.
    unsafe { (z_parse_ip(h.as_ptr(), &mut ip) != 0 || llama(64, h.as_ptr() as i64, &raw mut ip as i64) == 0).then_some(Ip(ip)) }
}
/// ¿Contesta alguien en ese puerto antes de `ms`?
pub fn responde(ip: Ip, puerto: u16, ms: u32) -> bool {
    // SEGURIDAD: sin punteros; la conexión se cierra aquí mismo.
    unsafe {
        let s = llama(60, 1, 0);
        if s < 0 { return false; }
        let e = llama4(61, s, ip.0 as i64, puerto as i64, ms as i64);
        llama(41, s, 0);
        e == 0
    }
}

/// Un documento para imprimir. Las medidas, en puntos desde la esquina de arriba a la izquierda; en los textos, la `y` es la de la línea en la que se apoyan.
pub struct Papel { d: NonNull<Documento>, pub hoja: Hoja }
// SEGURIDAD de todo el bloque: el documento sale de `zp_new`, se suelta una vez, y la biblioteca copia los textos.
impl Papel {
    pub fn nuevo(hoja: Hoja) -> Option<Papel> { NonNull::new(unsafe { zp_new(&hoja) }).map(|d| Papel { d, hoja }) }
    pub fn pagina(&mut self) { unsafe { zp_page(self.d.as_ptr()) } }
    pub fn escribe(&mut self, x: f64, y: f64, letra: i32, cuerpo: f64, c: u32, t: &str) { unsafe { zp_text(self.d.as_ptr(), x, y, letra, cuerpo, c, cadena(t).as_ptr()) } }
    pub fn rect(&mut self, (x, y, w, h): (f64, f64, f64, f64), dentro: u32, borde: u32, grueso: f64) { unsafe { zp_rect(self.d.as_ptr(), x, y, w, h, dentro, borde, grueso) } }
    pub fn linea(&mut self, (x, y): (f64, f64), (a, b): (f64, f64), c: u32, grueso: f64) { unsafe { zp_line(self.d.as_ptr(), x, y, a, b, c, grueso) } }
    /// Lo manda a la impresora. Un error de -1000 para abajo es que la impresora no lo ha querido.
    pub fn imprime(&mut self, p: &Impresora, trabajo: &str) -> Result<(), i32> {
        match unsafe { zp_print(self.d.as_ptr(), p, &self.hoja, cadena(trabajo).as_ptr()) } { 0 => Ok(()), e => Err(e) }
    }
}
impl Drop for Papel { fn drop(&mut self) { unsafe { zp_free(self.d.as_ptr()) } } }
/// Lo que ocupa un texto impreso.
pub fn ancho_impreso(letra: i32, cuerpo: f64, t: &str) -> f64 {
    // SEGURIDAD: cadena acabada en cero.
    unsafe { zp_textw(letra, cuerpo, cadena(t).as_ptr()) }
}
/// Coseno y seno.
pub fn giro(a: f64) -> (f64, f64) {
    // SEGURIDAD: solo cuentas.
    unsafe { (z_cos(a), z_sin(a)) }
}
