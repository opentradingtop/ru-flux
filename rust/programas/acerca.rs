//! Acerca de Ru Flux: versión, equipo y firma.
#![no_std]
#![no_main]
use core::fmt::Write;
use ru_marca::{Lienzo, RU_FLUX};
use ru_programa::*;

const VERSION: &str = env!("RU_VERSION");
const FECHA: &str = env!("RU_FECHA");
const BASE: &str = env!("RU_BASE");

fn dibuja(v: &mut Ventana) {
    let (w, h, s) = (v.ancho(), v.alto(), Sistema::lee());
    v.empieza(h);
    v.degradado(0, 0, w, 150, RU_FLUX.arriba, RU_FLUX.abajo);
    let (px, pw, _) = v.puntos();
    if let Some(mut l) = Lienzo::nuevo(px, pw, 150) {
        l.simbolo(30, 10, 130, &RU_FLUX);
        l.nombre(186, 34, 50, RU_FLUX.cobre, RU_FLUX.letra);
    }
    let mut t = Cadena::<100>::nueva();
    let _ = write!(t, "{} {VERSION}  ·  ", trad_t(c"Versión"));
    for c in FECHA.chars() {
        let _ = t.write_char(if c == '/' && idioma() == 2 { '.' } else { c });
    }
    v.texto(188, 104, t.c(), 0xA5F3FC);
    v.rect(0, 150, w, h - 150, 0xFFFFFF);
    v.negrita(28, 168, trad(c"Un OS 100% independiente, libre y realmente privado."), 0x0E7490);
    let mut fila = |k: i32, n: &'static core::ffi::CStr, a: core::fmt::Arguments| {
        let y = 200 + k * 22;
        v.texto(28, y, trad(n), 0x6B7280);
        let mut t = Cadena::<120>::nueva();
        let _ = t.write_fmt(a);
        v.texto(190, y, t.c(), 0x1F2937);
    };
    fila(0, c"Sistema", format_args!("Ru Flux {VERSION}, {} ZunzúnOS {BASE}", trad_t(c"hermano mayor de")));
    fila(1, c"Núcleo", format_args!("{}", trad_t(c"64 bits, propio, en paso de C a Rust")));
    fila(2, c"Procesador", format_args!("{}", s.cpu()));
    fila(3, c"Memoria", format_args!("{}", tamano(s.mem_total)));
    fila(4, c"Pantalla", format_args!("{} x {}", s.ancho, s.alto));
    fila(5, c"Arranque", format_args!("{}", s.arranque()));
    fila(6, c"Licencia", format_args!("{}", trad_t(c"0BSD. Tipografía VGA de SeaBIOS (LGPL)")));
    let y = h - 72;
    v.rect(28, y - 10, w - 56, 1, 0xC4C9D2);
    v.texto(28, y, trad(c"Creado por"), 0x6B7280);
    v.grande(28, y + 20, c"Tony Fluxa", 0x0E7490, 2);
    v.texto(214, y + 34, c"tonyfluxa.top", 0x1F2937);
    let m = c"Made in Germany";
    v.negrita(w - 28 - ancho_texto(m), y + 34, m, 0x1F2937);
    v.presenta();
}

#[unsafe(no_mangle)]
extern "C" fn main(_a: *const core::ffi::c_char) -> i32 {
    let Some(mut v) = Ventana::nueva(c"Acerca de Ru Flux", 760, 460, CON_MARCO) else { return 1 };
    dibuja(&mut v);
    anota(c"[prueba] acerca abierto");
    loop {
        match v.espera(-1) {
            Some(e) if e.tipo == CERRAR || (e.tipo == TECLA && e.letra == 27) => return 0,
            Some(_) => dibuja(&mut v),
            None => {}
        }
    }
}
