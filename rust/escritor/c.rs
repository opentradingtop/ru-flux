//! Lo que llama `user/apps/escritor.c`: el Escritor entero (en `rust/escritor`) detrás de unas pocas funciones `re_*`.
//! La ventana, la barra, los menús y los diálogos siguen en C; aquí está el documento, cómo se dibuja y cómo se guarda.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
extern crate alloc;
use alloc::boxed::Box;
use alloc::ffi::CString;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::{CStr, c_char, c_int, c_long};
use ru_escritor::doc::*;
use ru_escritor::editor::{Editor, Pos};
use ru_escritor::pinta::{Vista, pinta};
use ru_escritor::{docx, odt, pdf, texto};
use ru_oficina::letras::{Letras, SIMBOLOS, SUFIJOS};
use ru_programa as rp;

unsafe extern "C" {
    fn malloc(n: usize) -> *mut u8;
    fn free(p: *mut u8);
    fn z_png_decode(d: *const u8, n: c_long, o: *mut *mut u32, w: *mut c_int, h: *mut c_int) -> c_int;
    fn z_jpeg_decode(d: *const u8, n: c_long, o: *mut *mut u32, w: *mut c_int, h: *mut c_int) -> c_int;
    fn z_gif_decode(d: *const u8, n: c_long, o: *mut *mut u32, w: *mut c_int, h: *mut c_int) -> c_int;
    fn z_png_encode(px: *const u32, w: c_int, h: c_int, o: *mut *mut u8, n: *mut c_long) -> c_int;
}

/// Lee una imagen con los lectores de `user/lib` (PNG, JPEG o GIF).
fn lee_imagen(d: &[u8]) -> Option<(Vec<u32>, u32, u32)> {
    type Lector = unsafe extern "C" fn(*const u8, c_long, *mut *mut u32, *mut c_int, *mut c_int) -> c_int;
    let lectores: [Lector; 3] = [z_png_decode, z_jpeg_decode, z_gif_decode];
    for f in lectores {
        let mut o: *mut u32 = core::ptr::null_mut();
        let (mut w, mut h) = (0, 0);
        // SEGURIDAD: `d` se lee entero y nada más; si va bien, `o` son `w`×`h` puntos con `malloc`, que se copian y se sueltan.
        let r = unsafe { f(d.as_ptr(), d.len() as c_long, &mut o, &mut w, &mut h) };
        if r == 0 && !o.is_null() && w > 0 && h > 0 && (w as u64) * (h as u64) <= 40_000_000 {
            let n = w as usize * h as usize;
            // SEGURIDAD: ver arriba.
            let v = unsafe { core::slice::from_raw_parts(o, n) }.to_vec();
            // SEGURIDAD: es de `malloc`.
            unsafe { free(o as *mut u8) };
            return Some((v, w as u32, h as u32));
        }
        if !o.is_null() {
            // SEGURIDAD: es de `malloc`.
            unsafe { free(o as *mut u8) };
        }
    }
    None
}
/// Los puntos como PNG (para las imágenes que no son ni PNG ni JPEG).
fn png(px: &[u32], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut o: *mut u8 = core::ptr::null_mut();
    let mut n: c_long = 0;
    // SEGURIDAD: `px` son `w`×`h` puntos; si va bien, `o` son `n` bytes con `malloc`, que se copian y se sueltan.
    let r = unsafe { z_png_encode(px.as_ptr(), w as c_int, h as c_int, &mut o, &mut n) };
    if r != 0 || o.is_null() || n <= 0 {
        return None;
    }
    // SEGURIDAD: ver arriba.
    let v = unsafe { core::slice::from_raw_parts(o, n as usize) }.to_vec();
    // SEGURIDAD: es de `malloc`.
    unsafe { free(o) };
    Some(v)
}

pub struct Estado {
    e: Editor,
    v: Vista,
    /// El campo que se pulsó (para rellenarlo desde un diálogo).
    activo: Option<usize>,
}

fn letras() -> Letras {
    let mut l = Letras::nuevas();
    for (f, nombre) in ["sans", "serif", "mono"].iter().enumerate() {
        for (k, s) in SUFIJOS.iter().enumerate() {
            if let Ok(c) = CString::new(format!("/rd/res/letra-{nombre}{s}.ttf"))
                && let Some(d) = rp::lee(&c)
            {
                l.pon(f * 4 + k, d);
            }
        }
    }
    if let Some(d) = rp::lee(c"/rd/res/letra-simbolos.ttf") {
        l.pon(SIMBOLOS, d);
    }
    l
}

/// # Safety
/// `h` es de `re_crea` (o nulo).
unsafe fn es<'a>(h: *mut Estado) -> Option<&'a mut Estado> {
    // SEGURIDAD: lo asegura quien llama.
    unsafe { h.as_mut() }
}
/// # Safety
/// `s` es nulo o un texto terminado en cero.
unsafe fn texto_c<'a>(s: *const c_char) -> &'a str {
    if s.is_null() {
        return "";
    }
    // SEGURIDAD: lo asegura quien llama.
    core::str::from_utf8(unsafe { CStr::from_ptr(s) }.to_bytes()).unwrap_or("")
}
/// Copia `t` en `o` (`n` bytes), sin partir letras, terminado en cero.
///
/// # Safety
/// `o` es nulo o tiene `n` bytes.
unsafe fn copia(t: &str, o: *mut c_char, n: c_int) {
    if o.is_null() || n <= 0 {
        return;
    }
    let mut k = t.len().min(n as usize - 1);
    while !t.is_char_boundary(k) {
        k -= 1;
    }
    // SEGURIDAD: caben `k` + 1 bytes en `o`.
    unsafe {
        core::ptr::copy_nonoverlapping(t.as_ptr(), o as *mut u8, k);
        *o.add(k) = 0;
    }
}
/// Un texto en memoria nueva (con `malloc`: la suelta quien llama).
fn a_c(t: &str) -> *mut c_char {
    // SEGURIDAD: memoria nueva de `len + 1` bytes; se llena entera.
    unsafe {
        let m = malloc(t.len() + 1);
        if m.is_null() {
            return core::ptr::null_mut();
        }
        core::ptr::copy_nonoverlapping(t.as_ptr(), m, t.len());
        *m.add(t.len()) = 0;
        m as *mut c_char
    }
}
fn extension(ruta: &str) -> String {
    let nombre = ruta.rsplit('/').next().unwrap_or("");
    nombre.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

// -------------------------------------------------------------------- crear, abrir y guardar

/// El idioma de lo que el Escritor pone por su cuenta en la hoja.
#[unsafe(no_mangle)]
pub extern "C" fn re_idioma(n: c_int) { ru_escritor::pon_idioma(n as u8) }
/// Un documento en blanco, con las letras del sistema.
#[unsafe(no_mangle)]
pub extern "C" fn re_crea() -> *mut Estado {
    let e = Editor::nuevo(Documento::nuevo(), letras());
    Box::into_raw(Box::new(Estado { e, v: Vista::default(), activo: None }))
}
/// # Safety
/// `h` es de `re_crea` (o nulo) y no se usa después.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_cierra(h: *mut Estado) {
    if !h.is_null() {
        // SEGURIDAD: lo asegura quien llama; se creó con `Box::into_raw`.
        drop(unsafe { Box::from_raw(h) });
    }
}
fn pon_documento(s: &mut Estado, d: Documento) {
    let letras = core::mem::take(&mut s.e.letras);
    s.e = Editor::nuevo(d, letras);
    s.v.desp = 0.0;
    s.activo = None;
}
/// Empieza un documento en blanco.
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_nuevo(h: *mut Estado) {
    if let Some(s) = unsafe { es(h) } {
        pon_documento(s, Documento::nuevo());
    }
}
/// Abre un archivo (DOCX, ODT, TXT, Markdown o un libro del Escritor de antes). 0 si va bien; -2 si no se puede leer;
/// -22 si no es de un formato que se entienda aquí (la ventana puede probar a sacarle el texto y dárselo a `re_texto`).
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_abre(h: *mut Estado, ruta: *const c_char) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return -22 };
    if ruta.is_null() {
        return -22;
    }
    // SEGURIDAD: lo asegura quien llama.
    let Some(datos) = rp::lee(unsafe { CStr::from_ptr(ruta) }) else { return -2 };
    let r = unsafe { texto_c(ruta) };
    let d = match extension(r).as_str() {
        "docx" | "docm" | "dotx" => docx::abre(&datos, &lee_imagen),
        "odt" | "ott" => odt::abre(&datos, &lee_imagen),
        "md" | "markdown" => Some(texto::de_md(&String::from_utf8_lossy(&datos))),
        "zes" => texto::de_zes(&String::from_utf8_lossy(&datos)),
        "txt" | "text" | "csv" | "log" | "ini" | "c" | "h" | "rs" | "py" | "sh" | "json" | "xml" => Some(texto::de_txt(&String::from_utf8_lossy(&datos))),
        _ if datos.starts_with(b"PK") => docx::abre(&datos, &lee_imagen).or_else(|| odt::abre(&datos, &lee_imagen)),
        _ => return -22,
    };
    match d {
        Some(mut d) => {
            if d.titulo.is_empty() {
                let nombre = r.rsplit('/').next().unwrap_or("");
                d.titulo = nombre.rsplit_once('.').map_or(nombre, |x| x.0).into();
            }
            pon_documento(s, d);
            0
        }
        None => -22,
    }
}
/// Pone como documento un texto (lo que la ventana sacó de un formato que no se abre aquí).
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_texto(h: *mut Estado, t: *const c_char, titulo: *const c_char) {
    let Some(s) = (unsafe { es(h) }) else { return };
    let mut d = texto::de_txt(unsafe { texto_c(t) });
    d.titulo = unsafe { texto_c(titulo) }.into();
    pon_documento(s, d);
    s.e.cambiado = true;
}
/// Guarda con el formato de la extensión: docx, odt, pdf, txt, md, html o rtf. 0 si va bien; -5 si no se pudo escribir;
/// -22 si el formato no se conoce. Al guardar en DOCX u ODT queda como guardado.
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_guarda(h: *mut Estado, ruta: *const c_char) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return -22 };
    if ruta.is_null() {
        return -22;
    }
    let e = &s.e;
    let t = &e.q.titulos;
    let ext = extension(unsafe { texto_c(ruta) });
    let b: Vec<u8> = match ext.as_str() {
        "docx" => docx::guarda(&e.d, t),
        "odt" => odt::guarda(&e.d, t),
        "pdf" => pdf::exporta(&e.letras, &e.d, &e.q),
        "txt" => texto::a_txt(&e.d, t).into_bytes(),
        "md" => texto::a_md(&e.d, t).into_bytes(),
        "html" | "htm" => texto::a_html(&e.d, t).into_bytes(),
        "rtf" => texto::a_rtf(&e.d, t),
        _ => return -22,
    };
    // SEGURIDAD: lo asegura quien llama.
    if !rp::guarda(unsafe { CStr::from_ptr(ruta) }, &b) {
        return -5;
    }
    if ext == "docx" || ext == "odt" {
        s.e.cambiado = false;
    }
    0
}
/// El título del documento (lo que se propone como nombre al guardar).
///
/// # Safety
/// Ver `es` y `copia`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_titulo(h: *mut Estado, o: *mut c_char, n: c_int) {
    let Some(s) = (unsafe { es(h) }) else { return };
    let t = if s.e.d.titulo.trim().is_empty() {
        // el primer párrafo con texto
        s.e.d.cuerpo.iter().map(|p| p.texto()).find(|t| !t.trim().is_empty()).unwrap_or_default()
    } else {
        s.e.d.titulo.clone()
    };
    let t: String = t.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && objeto_de(*c).is_none()).take(60).collect();
    unsafe { copia(t.trim(), o, n) };
}
/// Pone el título y el autor (van en las propiedades del archivo).
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_meta(h: *mut Estado, titulo: *const c_char, autor: *const c_char) {
    let Some(s) = (unsafe { es(h) }) else { return };
    s.e.d.titulo = unsafe { texto_c(titulo) }.into();
    s.e.d.autor = unsafe { texto_c(autor) }.into();
    s.e.cambiado = true;
}

// -------------------------------------------------------------------- ver

/// El tamaño de la zona del documento, en puntos de pantalla, y el zoom (en %; 0 = a lo ancho).
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_vista(h: *mut Estado, w: c_int, alto: c_int, zoom: c_int) {
    let Some(s) = (unsafe { es(h) }) else { return };
    s.v.ancho = w.max(1);
    s.v.alto = alto.max(1);
    if zoom <= 0 {
        s.v.ajusta_ancho(&s.e.d);
    } else {
        s.v.zoom = zoom.clamp(25, 400) as f32 / 100.0 * 96.0 / 72.0;
    }
    s.v.baja(&s.e.d, s.e.q.paginas, 0.0);
}
/// Pinta el documento en `px` (`w` × `alto` puntos, `paso` por fila). `cursor`: si se ve el cursor (parpadea).
///
/// # Safety
/// Ver `es`; `px` tiene `paso` × `alto` puntos.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_pinta(h: *mut Estado, px: *mut u32, paso: c_int, w: c_int, alto: c_int, cursor: c_int) {
    let Some(s) = (unsafe { es(h) }) else { return };
    if px.is_null() || w <= 0 || alto <= 0 || paso < w {
        return;
    }
    s.v.ancho = w;
    s.v.alto = alto;
    s.v.cursor = cursor != 0;
    // SEGURIDAD: lo asegura quien llama.
    let p = unsafe { core::slice::from_raw_parts_mut(px, paso as usize * (alto as usize - 1) + w as usize) };
    pinta(&mut s.e, &s.v, p, paso as usize);
    s.e.tocado = false;
}
/// Baja (o sube, con negativo) `d` puntos de pantalla.
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_rueda(h: *mut Estado, d: c_int) {
    if let Some(s) = unsafe { es(h) } {
        s.v.baja(&s.e.d, s.e.q.paginas, d as f32);
    }
}

/// Lo que necesita la ventana para la barra y los menús. Igual que `re_estado_t` de escritor.c.
#[repr(C)]
#[derive(Default)]
pub struct ReEstado {
    pub negrita: c_int,
    pub cursiva: c_int,
    pub subrayado: c_int,
    pub tachado: c_int,
    pub familia: c_int,
    pub tam10: c_int,
    pub color: u32,
    pub fondo: u32,
    pub alto: c_int,
    pub estilo: c_int,
    pub alin: c_int,
    pub lista: c_int,
    pub nivel: c_int,
    pub interlineado: c_int,
    pub pagina: c_int,
    pub paginas: c_int,
    pub palabras: c_int,
    pub en_tabla: c_int,
    pub parte: c_int,
    pub zoom: c_int,
    pub deshacer: c_int,
    pub cambiado: c_int,
    pub seleccion: c_int,
    pub hoja: c_int,
    pub objeto: c_int,
    pub desp: c_int,
    pub total: c_int,
    pub enlace: c_int,
}
/// # Safety
/// Ver `es`; `o` apunta a un `re_estado_t`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_estado(h: *mut Estado, o: *mut ReEstado) {
    let (Some(s), Some(o)) = (unsafe { es(h) }, unsafe { o.as_mut() }) else { return };
    let e = &s.e;
    let f = e.formato_actual();
    let p = e.ps().get(e.cur.p).cloned().unwrap_or_default();
    *o = ReEstado {
        negrita: e.todas(|f| f.negrita) as c_int,
        cursiva: e.todas(|f| f.cursiva) as c_int,
        subrayado: e.todas(|f| f.subrayado) as c_int,
        tachado: e.todas(|f| f.tachado) as c_int,
        familia: f.familia as c_int,
        tam10: (f.tam * 10.0) as c_int,
        color: f.color,
        fondo: f.fondo,
        alto: f.alto as c_int,
        estilo: p.estilo.numero() as c_int,
        alin: p.alin as c_int,
        lista: p.lista as c_int,
        nivel: p.nivel as c_int,
        interlineado: p.interlineado as c_int,
        pagina: e.pagina_cursor() as c_int + 1,
        paginas: e.q.paginas as c_int,
        palabras: e.d.palabras() as c_int,
        en_tabla: p.celda.is_some() as c_int,
        parte: e.parte as c_int,
        zoom: (s.v.zoom * 72.0 / 96.0 * 100.0 + 0.5) as c_int,
        deshacer: e.cambiado as c_int,
        cambiado: e.cambiado as c_int,
        seleccion: e.hay_seleccion() as c_int,
        hoja: if e.d.hoja == A4 { 0 } else if e.d.hoja == CARTA { 1 } else { 2 },
        objeto: e.objeto_cursor().and_then(|k| e.d.objetos.get(k)).map_or(-1, |o| match o {
            Objeto::Campo(c) => c.tipo as c_int,
            Objeto::Imagen(_) => 10,
            _ => 11,
        }),
        desp: s.v.desp as c_int,
        total: s.v.total(&e.d, e.q.paginas) as c_int,
        enlace: (f.enlace > 0) as c_int,
    };
}
/// Si hay que volver a pintar (y lo olvida).
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_tocado(h: *mut Estado) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return 0 };
    let t = s.e.tocado;
    s.e.tocado = false;
    t as c_int
}

// -------------------------------------------------------------------- teclado y ratón

/// Una tecla (código USB, letra y modificadores: 1 Mayús, 2 Ctrl, 4 Alt). 1 si la usó.
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_tecla(h: *mut Estado, tecla: u32, letra: u32, mods: u32) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return 0 };
    // Re Pág y Av Pág: lo que se ve de la pantalla
    if matches!(tecla, 0x4B | 0x4E) && mods & 2 == 0 {
        let paso = s.v.alto as f32 * 0.9;
        s.v.baja(&s.e.d, s.e.q.paginas, if tecla == 0x4B { -paso } else { paso });
    }
    let r = s.e.tecla(tecla, letra, mods);
    if r {
        s.v.muestra_cursor(&s.e);
        s.e.tocado = true;
    }
    r as c_int
}
/// En `mods` de `re_raton`: solo poner el cursor (el botón derecho), sin marcar casillas ni rellenar campos.
const SOLO_COLOCAR: u32 = 0x100;
/// El ratón: `tipo` 0 pulsa, 1 arrastra, 2 suelta; `clics` 1, 2 o 3 (`mods` | 0x100: solo poner el cursor). Devuelve 0 nada, 1 pintar, 2 se pulsó un campo de
/// texto o de firma, 3 una lista (la ventana pregunta el valor y llama a `re_campo_pon`).
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_raton(h: *mut Estado, tipo: c_int, x: c_int, y: c_int, mods: u32, clics: c_int) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return 0 };
    let (pag, px, py) = s.v.en(&s.e.d, s.e.q.paginas, x, y);
    match tipo {
        0 => {
            if let Some((pos, k)) = s.e.objeto_en(pag, px, py) {
                if mods & SOLO_COLOCAR != 0 {
                    // botón derecho: el objeto queda elegido, sin tocarlo (para el menú)
                    s.activo = matches!(s.e.d.objetos.get(k), Some(Objeto::Campo(_))).then_some(k);
                    s.e.ancla = pos;
                    s.e.cur = Pos { p: pos.p, i: pos.i + 1 };
                    s.e.tocado = true;
                    return 1;
                }
                match s.e.d.objetos.get(k).cloned() {
                    Some(Objeto::Campo(c)) => {
                        s.activo = Some(k);
                        s.e.cur = Pos { p: pos.p, i: pos.i + 1 };
                        s.e.ancla = s.e.cur;
                        return match c.tipo {
                            TipoCampo::Casilla => {
                                s.e.cambia_objeto(k, |o| {
                                    if let Objeto::Campo(c) = o {
                                        c.marcada = !c.marcada;
                                    }
                                });
                                1
                            }
                            TipoCampo::Opcion => {
                                s.e.marca_opcion(k);
                                1
                            }
                            TipoCampo::Lista => 3,
                            _ => 2,
                        };
                    }
                    Some(Objeto::Imagen(_)) => {
                        // la imagen queda elegida (para borrarla, copiarla o cambiarle el tamaño)
                        s.e.ancla = pos;
                        s.e.cur = Pos { p: pos.p, i: pos.i + 1 };
                        s.e.tocado = true;
                        return 1;
                    }
                    _ => {}
                }
            }
            s.e.pulsa(pag, px, py, mods & 1 != 0, if mods & SOLO_COLOCAR != 0 { 1 } else { clics.max(1) as u32 });
            1
        }
        1 => {
            s.e.arrastra(pag, px, py);
            // arrastrando fuera de la vista, se mueve
            if y < 0 {
                s.v.baja(&s.e.d, s.e.q.paginas, y as f32);
            } else if y > s.v.alto {
                s.v.baja(&s.e.d, s.e.q.paginas, (y - s.v.alto) as f32);
            }
            1
        }
        _ => {
            s.e.arrastre = false;
            0
        }
    }
}

// -------------------------------------------------------------------- formato

/// Cambia algo. `que`: 1 negrita, 2 cursiva, 3 subrayado, 4 tachado (alterna); 5 familia (`v` 0 Sans, 1 Serif, 2 Mono);
/// 6 tamaño (`v` en décimas de punto); 7 color (`v` 0xRRGGBB); 8 resaltado (`v`, o -1 para quitarlo); 9 índice (1 súper,
/// -1 sub, 0 normal); 10 estilo de párrafo (`v` 0 Normal ... 7 Código); 11 alineación (0 izq, 1 centro, 2 dcha,
/// 3 justificado); 12 lista (`v` 1 viñetas, 2 números: alterna); 13 nivel o sangría (`v` 1 más, 0 menos); 14
/// interlineado (`v` en %); 15 salto de página; 16 tabla nueva (`v` = filas × 100 + columnas); 17 fila debajo; 18 columna
/// a la derecha; 19 quitar fila; 20 quitar columna; 21 índice; 22 número de página; 23 total de páginas; 24 escribir en
/// (`v` 0 cuerpo, 1 cabecera, 2 pie); 25 hoja (`v` 0 A4, 1 carta); 26 márgenes (`v` en puntos); 27 deshacer; 28 rehacer;
/// 29 quitar el formato de las letras; 30 tamaño de la imagen elegida (`v` en % del actual).
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_formato(h: *mut Estado, que: c_int, v: c_int) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return 0 };
    let e = &mut s.e;
    match que {
        1 => e.alterna_negrita(),
        2 => e.alterna_cursiva(),
        3 => e.alterna_subrayado(),
        4 => e.alterna_tachado(),
        5 => e.cambia_formato(|f| f.familia = Familia::de(v.clamp(0, 2) as u8)),
        6 => e.cambia_formato(|f| f.tam = (v as f32 / 10.0).clamp(4.0, 400.0)),
        7 => e.cambia_formato(|f| f.color = v as u32 & 0xFF_FFFF),
        8 => e.cambia_formato(|f| f.fondo = if v < 0 { SIN } else { v as u32 & 0xFF_FFFF }),
        9 => e.cambia_formato(|f| f.alto = v.clamp(-1, 1) as i8),
        10 => e.pon_estilo(Estilo::de(v.clamp(0, 7) as u8)),
        11 => {
            let a = [Alin::Izq, Alin::Centro, Alin::Dcha, Alin::Just][v.clamp(0, 3) as usize];
            e.cambia_parrafos(|p| p.alin = a);
        }
        12 => e.alterna_lista(if v == 2 { Lista::Numeros } else { Lista::Vinetas }),
        13 => e.nivel(v != 0),
        14 => {
            let k = v.clamp(80, 300) as u16;
            e.cambia_parrafos(|p| p.interlineado = k);
        }
        15 => e.salto_de_pagina(),
        16 => e.inserta_tabla((v / 100).max(1) as usize, (v % 100).max(1) as usize),
        17 => e.tabla_anade(false),
        18 => e.tabla_anade(true),
        19 => e.tabla_quita(false),
        20 => e.tabla_quita(true),
        21 => {
            if e.parte == Parte::Cuerpo {
                if e.cur.i > 0 {
                    e.intro();
                }
                e.pon_objeto(Objeto::Indice);
                e.intro();
            }
        }
        22 => e.pon_objeto(Objeto::Pagina),
        23 => e.pon_objeto(Objeto::Paginas),
        24 => {
            e.parte = [Parte::Cuerpo, Parte::Cabecera, Parte::Pie][v.clamp(0, 2) as usize];
            if e.ps().is_empty() {
                let p = e.d.parrafo(Estilo::Normal);
                let parte = e.parte;
                e.d.parte_mut(parte).push(p);
            }
            let n = e.ps().len() - 1;
            e.cur = Pos { p: n, i: e.ps()[n].letras.len() };
            e.ancla = e.cur;
            e.rehaz_paginas();
        }
        25 => {
            let m = e.d.hoja.margenes;
            e.pon_hoja(Hoja { margenes: m, ..if v == 1 { CARTA } else { A4 } });
        }
        26 => {
            let m = (v as f32).clamp(18.0, 144.0);
            let hoja = Hoja { margenes: [m; 4], ..e.d.hoja };
            e.pon_hoja(hoja);
        }
        27 => {
            e.deshaz();
        }
        28 => {
            e.rehaz();
        }
        29 => e.cambia_formato(|f| {
            let base = Formato::default();
            *f = Formato { familia: base.familia, tam: base.tam, enlace: f.enlace, ..base };
        }),
        30 => {
            if let Some(k) = e.objeto_cursor() {
                let max = e.d.hoja.ancho - e.d.hoja.margenes[1] - e.d.hoja.margenes[3];
                let pct = v.clamp(5, 1000) as f32 / 100.0;
                e.cambia_objeto(k, |o| {
                    if let Objeto::Imagen(i) = o {
                        let w = (i.ancho * pct).max(8.0).min(max);
                        i.alto = i.alto * w / i.ancho;
                        i.ancho = w;
                    }
                });
            }
        }
        _ => return 0,
    }
    s.v.muestra_cursor(&s.e);
    1
}
/// Pone un enlace a lo elegido (con `url` vacía, lo quita).
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_enlace(h: *mut Estado, url: *const c_char) {
    let Some(s) = (unsafe { es(h) }) else { return };
    let url = unsafe { texto_c(url) };
    if !s.e.hay_seleccion() && !url.is_empty() {
        // sin nada elegido, se escribe la dirección y el enlace va en ella
        let a = s.e.cur;
        s.e.escribe(url);
        s.e.ancla = a;
    }
    s.e.pon_enlace(url);
    s.e.ancla = s.e.cur;
    s.v.muestra_cursor(&s.e);
}
/// La dirección del enlace que hay en el cursor, en `o` (`n` bytes). Devuelve su largo (0 si no hay enlace).
///
/// # Safety
/// Ver `es` y `copia`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_url(h: *mut Estado, o: *mut c_char, n: c_int) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return 0 };
    let k = s.e.formato_actual().enlace as usize;
    let Some(u) = k.checked_sub(1).and_then(|k| s.e.d.enlaces.get(k)) else { return 0 };
    unsafe { copia(u, o, n) };
    u.len() as c_int
}
/// Escribe un texto en el cursor (un símbolo, la fecha...).
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_escribe(h: *mut Estado, t: *const c_char) {
    if let Some(s) = unsafe { es(h) } {
        s.e.escribe(unsafe { texto_c(t) });
        s.v.muestra_cursor(&s.e);
    }
}

// -------------------------------------------------------------------- portapapeles y buscar

/// Copia (o corta) lo elegido: el texto, en memoria nueva que suelta quien llama; nulo si no hay nada elegido.
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_copia(h: *mut Estado, cortar: c_int) -> *mut c_char {
    let Some(s) = (unsafe { es(h) }) else { return core::ptr::null_mut() };
    if !s.e.hay_seleccion() {
        return core::ptr::null_mut();
    }
    let t = if cortar != 0 { s.e.corta() } else { s.e.copia() };
    a_c(&t)
}
/// Pega un texto del portapapeles (con su formato, si se copió de aquí).
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_pega(h: *mut Estado, t: *const c_char) {
    if let Some(s) = unsafe { es(h) } {
        s.e.pega(unsafe { texto_c(t) });
        s.v.muestra_cursor(&s.e);
    }
}
/// Busca (`modo` 0 adelante, 1 atrás), reemplaza el elegido y busca el siguiente (2), o reemplaza todos (3: devuelve
/// cuántos). `mayus`: distinguir mayúsculas y tildes.
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_busca(h: *mut Estado, t: *const c_char, por: *const c_char, mayus: c_int, modo: c_int) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return 0 };
    let (t, por) = (unsafe { texto_c(t) }, unsafe { texto_c(por) });
    let r = match modo {
        0 | 1 => s.e.busca(t, mayus != 0, modo == 1) as c_int,
        2 => s.e.reemplaza(t, por, mayus != 0) as c_int,
        _ => s.e.reemplaza_todo(t, por, mayus != 0) as c_int,
    };
    s.v.muestra_cursor(&s.e);
    r
}

// -------------------------------------------------------------------- campos e imágenes

/// Pone un campo de formulario: `tipo` 0 texto, 1 casilla, 2 opción, 3 lista, 4 firma. `opciones`, separadas por `\n`
/// (en una opción, la primera es su valor).
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_campo(h: *mut Estado, tipo: c_int, nombre: *const c_char, opciones: *const c_char) {
    let Some(s) = (unsafe { es(h) }) else { return };
    let t = [TipoCampo::Texto, TipoCampo::Casilla, TipoCampo::Opcion, TipoCampo::Lista, TipoCampo::Firma][tipo.clamp(0, 4) as usize];
    let mut c = Campo::nuevo(t, unsafe { texto_c(nombre) });
    c.opciones = unsafe { texto_c(opciones) }.split('\n').map(|x| String::from(x.trim())).filter(|x| !x.is_empty()).collect();
    s.e.pon_objeto(Objeto::Campo(c));
    s.v.muestra_cursor(&s.e);
}
/// Lo que es el campo pulsado (o el del cursor): su tipo (o -1), y en `nombre`, `valor` y `opciones` (separadas por `\n`)
/// lo que tiene.
///
/// # Safety
/// Ver `es` y `copia`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_campo_info(h: *mut Estado, nombre: *mut c_char, nn: c_int, valor: *mut c_char, nv: c_int, opciones: *mut c_char, no: c_int) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return -1 };
    let k = s.activo.or_else(|| s.e.objeto_cursor());
    let Some(Objeto::Campo(c)) = k.and_then(|k| s.e.d.objetos.get(k)) else { return -1 };
    s.activo = k;
    unsafe {
        copia(&c.nombre, nombre, nn);
        copia(&c.valor, valor, nv);
        copia(&c.opciones.join("\n"), opciones, no);
    }
    c.tipo as c_int
}
/// Rellena el campo pulsado.
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_campo_pon(h: *mut Estado, valor: *const c_char) {
    let Some(s) = (unsafe { es(h) }) else { return };
    let Some(k) = s.activo else { return };
    let v = String::from(unsafe { texto_c(valor) });
    s.e.cambia_objeto(k, |o| {
        if let Objeto::Campo(c) = o {
            c.valor = v;
        }
    });
}
/// Cambia el nombre, las opciones y el ancho (en puntos; 0 lo deja) del campo pulsado o del cursor.
///
/// # Safety
/// Ver `es` y `texto_c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_campo_ajusta(h: *mut Estado, nombre: *const c_char, opciones: *const c_char, ancho: c_int) {
    let Some(s) = (unsafe { es(h) }) else { return };
    let Some(k) = s.activo.or_else(|| s.e.objeto_cursor()) else { return };
    let n = String::from(unsafe { texto_c(nombre) });
    let ops: Vec<String> = unsafe { texto_c(opciones) }.split('\n').map(|x| String::from(x.trim())).filter(|x| !x.is_empty()).collect();
    s.e.cambia_objeto(k, |o| {
        if let Objeto::Campo(c) = o {
            c.nombre = n;
            c.opciones = ops;
            if ancho > 0 && !matches!(c.tipo, TipoCampo::Casilla | TipoCampo::Opcion) {
                c.ancho = (ancho as f32).clamp(20.0, 500.0);
            }
        }
    });
}
/// Olvida el campo pulsado.
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_campo_suelta(h: *mut Estado) {
    if let Some(s) = unsafe { es(h) } {
        s.activo = None;
    }
}
/// Pone una imagen del archivo `ruta`. 0 si va bien, -2 si no se puede leer, -22 si no es una imagen.
///
/// # Safety
/// Ver `es`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_imagen(h: *mut Estado, ruta: *const c_char) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return -22 };
    if ruta.is_null() {
        return -22;
    }
    // SEGURIDAD: lo asegura quien llama.
    let Some(mut datos) = rp::lee(unsafe { CStr::from_ptr(ruta) }) else { return -2 };
    let Some((px, w, alto)) = lee_imagen(&datos) else { return -22 };
    if !datos.starts_with(b"\x89PNG") && !datos.starts_with(&[0xFF, 0xD8]) {
        let Some(p) = png(&px, w, alto) else { return -22 };
        datos = p;
    }
    let max = s.e.d.hoja.ancho - s.e.d.hoja.margenes[1] - s.e.d.hoja.margenes[3];
    let i = ru_escritor::comun::imagen(datos, &|_| Some((px.clone(), w, alto)), None, max);
    s.e.pon_objeto(Objeto::Imagen(i));
    s.v.muestra_cursor(&s.e);
    0
}
/// Pone una imagen de puntos (`w` × `alto`, por ejemplo la del portapapeles). 0 si va bien.
///
/// # Safety
/// Ver `es`; `px` tiene `w` × `alto` puntos.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_imagen_px(h: *mut Estado, px: *const u32, w: c_int, alto: c_int) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return -22 };
    if px.is_null() || w <= 0 || alto <= 0 || (w as u64) * (alto as u64) > 40_000_000 {
        return -22;
    }
    // SEGURIDAD: lo asegura quien llama.
    let v: Vec<u32> = unsafe { core::slice::from_raw_parts(px, w as usize * alto as usize) }.iter().map(|p| p & 0xFF_FFFF).collect();
    let Some(datos) = png(&v, w as u32, alto as u32) else { return -22 };
    let max = s.e.d.hoja.ancho - s.e.d.hoja.margenes[1] - s.e.d.hoja.margenes[3];
    let i = ru_escritor::comun::imagen(datos, &|_| Some((v.clone(), w as u32, alto as u32)), None, max);
    s.e.pon_objeto(Objeto::Imagen(i));
    s.v.muestra_cursor(&s.e);
    0
}
/// Pinta la letra `c` con las letras del documento, centrada en el cuadro `w` × `alto` de `px` (`paso` por fila), para
/// elegir símbolos. 0 si las letras no la tienen.
///
/// # Safety
/// Ver `es`; `px` tiene `paso` × `alto` puntos.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn re_simbolo(h: *mut Estado, c: u32, px: *mut u32, paso: c_int, w: c_int, alto: c_int, color: u32) -> c_int {
    let Some(s) = (unsafe { es(h) }) else { return 0 };
    let Some(c) = char::from_u32(c) else { return 0 };
    if px.is_null() || w <= 0 || alto <= 0 || paso < w || s.e.letras.glifo(Familia::Sans, false, false, c).is_none() {
        return 0;
    }
    // SEGURIDAD: lo asegura quien llama.
    let p = unsafe { core::slice::from_raw_parts_mut(px, paso as usize * (alto as usize - 1) + w as usize) };
    let mut lam = ru_oficina::dibujo::Lamina { px: p, paso: paso as usize, recorte: [0, 0, w, alto] };
    let tam = alto as f32 * 0.62;
    let ancho = s.e.letras.ancho(Familia::Sans, false, false, c, tam);
    let (sube, baja, _) = s.e.letras.medidas(Familia::Sans, tam);
    let y = (alto as f32 + sube - baja) / 2.0;
    s.e.letras.pinta(&mut lam, Familia::Sans, false, false, c, (w as f32 - ancho) / 2.0, y, tam, color);
    1
}
