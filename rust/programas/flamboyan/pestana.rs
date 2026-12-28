//! Una pestaña, y el programa que pinta su página. Cada página es un proceso de Corola encerrado (`kernel/jaula.c`) con una ventana dentro de la
//! nuestra. Se habla con él con archivos de `/rd/tmp` que llevan su clave (ver `user/corola/pagina.c`).
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use ru_navega::recorrido::Recorrido;
use ru_programa::archivos::{borra, carpeta};
use ru_programa::dentro::*;
use ru_programa::*;

pub const RASTREO: u32 = 1;
pub const CERTIFICADO: u32 = 2;
pub const PRIVADA: u32 = 4;
pub const SIN_GUIONES: u32 = 8;
pub const GESTO: u32 = 16;
pub const PRUEBA_HTTPS: u32 = 32;
pub const DE_FUERA: u32 = 64;
pub const ES_HTML: u32 = 128;
pub const INTERNA: u32 = 256;
pub const SIN_TERCEROS: u32 = 1024;
/// La orden de los recados y la del cambio de tamaño (`user/corola/marco.c`).
pub const NAVEGA: u32 = 10;
pub const TAMANO: u32 = 3;

/// Qué se le pide a una página nueva.
#[derive(Clone, Default)]
pub struct Pedido {
    pub url: String, pub met: String, pub tipo: String, pub refe: String,
    /** quién lo pide: su origen; vacío, el usuario */ pub de: String,
    pub base: String, pub titulo: String, pub cuerpo: Vec<u8>, pub opc: u32, pub san: u32, pub y: i32,
    /** las veces que ha cambiado de sitio por el camino */ pub saltos: u32,
}
impl Pedido { pub fn a(url: &str, opc: u32) -> Pedido { Pedido { url: url.into(), met: "GET".into(), opc, ..Pedido::default() } } }
/// Qué se hace con el recorrido cuando llegue.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo { Nueva, Reemplaza, /** el recorrido ya está donde toca */ Recarga }
pub struct Pagina { pub pid: i32, pub win: i32, pub clave: String, pub sitio: String, pub doc: u32, pub visto: u32, pub pedido: Pedido, pub modo: Modo, pub interna: bool, pub publica: bool, pub w: i32, pub h: i32 }

#[derive(Clone, PartialEq)]
pub enum Pregunta { Dice, Si, Escribe, Permiso(u32) }
/// Lo que pregunta la página, encima de ella. Mientras, espera.
pub struct Cuadro { pub que: Pregunta, pub clave: String, pub quien: String, pub texto: String, pub si: String, pub no: String, pub campo: CampoLargo }

#[derive(Default)]
pub struct Pestana {
    pub id: u32, pub titulo: String, pub url: String, pub icono: Option<Vec<u32>>, pub privada: bool, pub fija: bool,
    pub viva: Option<Pagina>, pub nueva: Option<Pagina>, pub rec: Recorrido, pub docs: u32,
    pub cargando: bool, pub va: (u64, u64),
    /** 0 http, 1 https, 2 https con una excepción */ pub candado: u8, pub casa: bool,
    pub bloqueados: Vec<(String, u32)>, pub cuadro: Option<Cuadro>, pub enlace: String,
    pub img: Vec<u32>, pub iw: i32, pub ih: i32,
    pub lectura: bool, pub hallado: (u32, u32),
    /** el pedido de la que falló, para «Probar otra vez» */ pub fallo: Option<Pedido>,
    pub ruedo: u64, pub abre_tarde: Option<Pedido>,
}
impl Pestana {
    pub fn paginas(&self) -> impl Iterator<Item = &Pagina> { self.viva.iter().chain(self.nueva.iter()) }
    pub fn total_bloqueados(&self) -> u32 { self.bloqueados.iter().map(|b| b.1).sum() }
    /// El nombre del servidor de la página que se ve.
    pub fn host(&self) -> String { ru_navega::direccion::parte(&self.url).map_or(String::new(), |d| d.host) }
    pub fn interna(&self) -> bool { self.url.is_empty() || self.url.starts_with("flamboyan:") }
}
/// Una clave que no se puede adivinar: 80 bits.
pub fn clave_nueva() -> String { let mut b = [0u8; 16]; azar(&mut b); b.iter().map(|x| b"abcdefghijklmnopqrstuvwxyz234567"[*x as usize & 31] as char).collect() }
/// Los archivos de paso de una página que ya no está, y de sus marcos.
pub fn barre(clave: &str) {
    let n = format!("N{clave}");
    for d in carpeta("/rd/tmp") { if d.nombre.starts_with(&n) { borra(&format!("/rd/tmp/{}", d.nombre)); } }
}
/// Borra una carpeta con todo lo que tenga.
pub fn borra_todo(p: &str) {
    for d in carpeta(p) { let q = format!("{p}/{}", d.nombre); if d.nombre == "." || d.nombre == ".." { continue; } if d.carpeta { borra_todo(&q); } else { borra(&q); } }
    borra(p);
}
/// Lo que ya se le ha mandado a cada página se numera de seguido.
pub fn recado(pagina: &Pagina, n: u32, para: &str, orden: &str, cuerpo: &[u8]) {
    let mut b = Vec::with_capacity(cuerpo.len() + 80);
    b.extend_from_slice(para.as_bytes());
    b.push(b'\t');
    b.extend(orden.bytes().map(|c| if c == b'\n' { b' ' } else { c }));
    b.push(b'\n');
    b.extend_from_slice(cuerpo);
    if pagina.win > 0 && escribe_paso(&format!("/rd/tmp/N{}-V{n}", pagina.clave), &b) { manda(pagina.win, &Evento::de(DENTRO).con(NAVEGA, n)); }
}
