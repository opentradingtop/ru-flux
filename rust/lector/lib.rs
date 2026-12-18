//! Lo nuevo del Lector PDF (`user/apps/pdf.c`), en Rust: guarda lo que se va cambiando (campos, texto, marcas y firmas),
//! da el PDF con todo puesto (`rust/pdf`) para verlo y guardarlo, y tiene la ventana de firmar a dedo y las firmas
//! guardadas. El lector sigue en C y llama a las funciones `rl_*`.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
extern crate alloc;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_long, CStr};
use ru_pdf::escribir;
use ru_pdf::firma::{Firma, Punto};
use ru_pdf::formulario::{self, Campo, Tipo};
use ru_pdf::notas::{self, Clase, Contenido, Nota};
use ru_pdf::Documento;
use ru_programa as rp;

unsafe extern "C" {
    fn malloc(n: usize) -> *mut u8;
}

#[derive(Clone)]
enum Cambio {
    Texto(usize, String),
    Marca(usize, usize, bool),
    Opcion(usize, usize),
}

/// Una nota que ya estaba en el PDF: dónde está ahora y si se ha quitado.
#[derive(Clone, PartialEq)]
struct Previa {
    p: notas::Previa,
    rect: [f64; 4],
    quitada: bool,
}

/// Lo que ve pdf.c como "notas": primero las que ya estaban (sin las quitadas) y después las nuevas.
#[derive(Clone, Copy)]
enum Sitio {
    Previa(usize),
    Nueva(usize),
}

pub struct Editor {
    original: Vec<u8>,
    campos: Vec<Campo>,
    /// Cada sitio donde se ve un campo: (campo, widget), en el orden del formulario.
    sitios: Vec<(usize, usize)>,
    cambios: Vec<Cambio>,
    notas: Vec<Nota>,
    previas: Vec<Previa>,
    historia: Vec<(Vec<Cambio>, Vec<Nota>, Vec<Previa>)>,
    doc: Documento,
    pdf: Option<Vec<u8>>,
    sin_guardar: bool,
}

impl Editor {
    fn nuevo(d: Vec<u8>) -> Option<Editor> {
        let mut doc = Documento::abre(d.clone())?;
        let campos = if doc.cifrado() { Vec::new() } else { formulario::campos(&mut doc) };
        let mut sitios = Vec::new();
        for (i, c) in campos.iter().enumerate() {
            for w in 0..c.widgets.len() {
                if c.tipo != Tipo::Boton && c.widgets[w].pagina != usize::MAX {
                    sitios.push((i, w));
                }
            }
        }
        let previas = if doc.cifrado() { Vec::new() } else { notas::previas(&mut doc) };
        let previas = previas.into_iter().map(|p| Previa { rect: p.rect, p, quitada: false }).collect();
        Some(Editor { original: d, campos, sitios, cambios: Vec::new(), notas: Vec::new(), previas, historia: Vec::new(), doc, pdf: None, sin_guardar: false })
    }
    fn vista(&self) -> Vec<Sitio> {
        let mut v: Vec<Sitio> = (0..self.previas.len()).filter(|&i| !self.previas[i].quitada).map(Sitio::Previa).collect();
        v.extend((0..self.notas.len()).map(Sitio::Nueva));
        v
    }
    fn sitio(&self, i: c_int) -> Option<Sitio> {
        self.vista().get(usize::try_from(i).ok()?).copied()
    }
    /// Sin nada cambiado respecto al original.
    fn intacto(&self) -> bool {
        self.cambios.is_empty() && self.notas.is_empty() && self.previas.iter().all(|p| !p.quitada && p.rect == p.p.rect)
    }
    /// Antes de cada cambio: para poder deshacerlo.
    fn recuerda(&mut self) {
        if self.historia.len() >= 100 {
            self.historia.remove(0);
        }
        self.historia.push((self.cambios.clone(), self.notas.clone(), self.previas.clone()));
    }
    /// Vuelve a montar el documento desde el original con todos los cambios.
    fn rehace(&mut self) {
        let Some(mut d) = Documento::abre(self.original.clone()) else { return };
        for p in &self.previas {
            if p.quitada {
                notas::quita(&mut d, p.p.pagina, p.p.obj);
            } else if p.rect != p.p.rect {
                notas::recoloca(&mut d, p.p.obj, p.rect);
            }
        }
        for c in &self.cambios {
            match c {
                Cambio::Texto(i, s) => formulario::pon_texto(&mut d, &self.campos[*i], s),
                Cambio::Marca(i, w, si) => formulario::pon_marca(&mut d, &self.campos[*i], *w, *si),
                Cambio::Opcion(i, k) => formulario::pon_opcion(&mut d, &self.campos[*i], *k),
            };
        }
        let f = rp::fecha();
        for (k, n) in self.notas.iter().enumerate() {
            notas::pon(&mut d, n, k as u32 + 1, f);
        }
        self.doc = d;
        self.pdf = None;
        self.sin_guardar = true;
    }
    fn cambia(&mut self, c: Cambio) {
        self.recuerda();
        // un cambio nuevo del mismo campo sustituye al anterior
        let mismo = |a: &Cambio| match (a, &c) {
            (Cambio::Texto(i, _) | Cambio::Opcion(i, _), Cambio::Texto(j, _) | Cambio::Opcion(j, _)) => i == j,
            (Cambio::Marca(i, _, _), Cambio::Marca(j, _, _)) => i == j,
            _ => false,
        };
        self.cambios.retain(|a| !mismo(a));
        self.cambios.push(c);
        self.rehace();
    }
    fn pdf(&mut self) -> &[u8] {
        if self.pdf.is_none() {
            self.pdf = Some(if self.intacto() { self.original.clone() } else { escribir::guarda(&mut self.doc) });
        }
        self.pdf.as_deref().unwrap_or(&[])
    }
}

/// Copia un texto en un búfer de C, cortando en una letra entera y terminando en cero.
fn copia(t: &str, o: &mut [u8]) {
    if o.is_empty() {
        return;
    }
    let mut n = t.len().min(o.len() - 1);
    while !t.is_char_boundary(n) {
        n -= 1;
    }
    o[..n].copy_from_slice(&t.as_bytes()[..n]);
    o[n] = 0;
}

/// # Safety
/// `h` es un editor de `rl_abre` (o nulo).
unsafe fn ed<'a>(h: *mut Editor) -> Option<&'a mut Editor> {
    // SEGURIDAD: lo asegura quien llama.
    unsafe { h.as_mut() }
}
/// # Safety
/// `s` es nulo o un texto terminado en cero.
unsafe fn texto<'a>(s: *const c_char) -> &'a str {
    if s.is_null() {
        return "";
    }
    // SEGURIDAD: lo asegura quien llama.
    let b = unsafe { CStr::from_ptr(s) }.to_bytes();
    core::str::from_utf8(b).unwrap_or("")
}

// -------------------------------------------------------------------- lo que llama pdf.c

/// Empieza a editar un PDF (`n` bytes en `d`). Nulo si no se entiende.
///
/// # Safety
/// `d` son `n` bytes legibles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_abre(d: *const u8, n: c_long) -> *mut Editor {
    if d.is_null() || n <= 0 {
        return core::ptr::null_mut();
    }
    // SEGURIDAD: lo asegura quien llama.
    let v = unsafe { core::slice::from_raw_parts(d, n as usize) }.to_vec();
    match Editor::nuevo(v) {
        Some(e) => Box::into_raw(Box::new(e)),
        None => core::ptr::null_mut(),
    }
}
/// # Safety
/// `h` es de `rl_abre` (o nulo) y no se usa después.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_cierra(h: *mut Editor) {
    if !h.is_null() {
        // SEGURIDAD: lo asegura quien llama; se creó con `Box::into_raw`.
        drop(unsafe { Box::from_raw(h) });
    }
}
/// 1: hay cambios sin guardar; 2: cifrado (todavía no se puede cambiar); 4: formulario XFA sin campos normales;
/// 8: tiene campos para rellenar.
///
/// # Safety
/// Ver `ed`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_estado(h: *mut Editor) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return 0 };
    let mut r = e.sin_guardar as c_int;
    if e.doc.cifrado() {
        r |= 2;
    }
    if e.sitios.is_empty() && !e.doc.cifrado() && formulario::es_xfa(&mut e.doc) {
        r |= 4;
    }
    if !e.sitios.is_empty() {
        r |= 8;
    }
    r
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_guardado(h: *mut Editor) {
    if let Some(e) = unsafe { ed(h) } {
        e.sin_guardar = false;
    }
}

/// Un sitio de un campo, para pdf.c. Igual que `rl_campo` en pdf.c.
#[repr(C)]
pub struct RlCampo {
    /// 0 texto, 1 casilla, 2 opción, 3 lista, 4 desplegable, 5 firma.
    tipo: c_int,
    pagina: c_int,
    /// 1 solo lectura, 2 obligatorio, 4 varias líneas, 8 una casilla por letra, 16 se puede escribir (desplegable).
    banderas: c_int,
    marcada: c_int,
    opciones: c_int,
    max: c_int,
    /// Sitio en la página tal como se ve, en fracciones desde arriba a la izquierda.
    u: f32,
    v: f32,
    w: f32,
    h: f32,
    nombre: [u8; 96],
    valor: [u8; 400],
    ayuda: [u8; 160],
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_ncampos(h: *mut Editor) -> c_int {
    unsafe { ed(h) }.map(|e| e.sitios.len() as c_int).unwrap_or(0)
}
/// # Safety
/// Ver `ed`; `o` apunta a un `rl_campo`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_campo(h: *mut Editor, i: c_int, o: *mut RlCampo) -> c_int {
    let (Some(e), false) = (unsafe { ed(h) }, o.is_null()) else { return 0 };
    let Some(&(ci, wi)) = e.sitios.get(i as usize) else { return 0 };
    let c = e.campos[ci].clone();
    let w = &c.widgets[wi];
    let (u0, v0) = e.doc.de_pdf(w.pagina, w.rect[0], w.rect[1]);
    let (u1, v1) = e.doc.de_pdf(w.pagina, w.rect[2], w.rect[3]);
    let valor = match c.tipo {
        Tipo::Texto | Tipo::Lista | Tipo::Desplegable => formulario::texto(&mut e.doc, &c),
        _ => String::new(),
    };
    // SEGURIDAD: lo asegura quien llama.
    let o = unsafe { &mut *o };
    o.tipo = match c.tipo {
        Tipo::Texto => 0,
        Tipo::Casilla => 1,
        Tipo::Opcion => 2,
        Tipo::Lista => 3,
        Tipo::Desplegable => 4,
        Tipo::Firma => 5,
        Tipo::Boton => 6,
    };
    o.pagina = w.pagina as c_int;
    o.banderas = c.solo_lectura() as c_int | (c.obligatorio() as c_int) << 1 | (c.multilinea() as c_int) << 2 | (c.peine() as c_int) << 3 | (c.editable() as c_int) << 4;
    o.marcada = formulario::marcada(&mut e.doc, &c, wi) as c_int;
    o.opciones = c.opciones.len() as c_int;
    o.max = c.max as c_int;
    o.u = u0.min(u1) as f32;
    o.v = v0.min(v1) as f32;
    o.w = (u1 - u0).abs() as f32;
    o.h = (v1 - v0).abs() as f32;
    copia(&c.nombre, &mut o.nombre);
    copia(&valor, &mut o.valor);
    copia(&c.ayuda, &mut o.ayuda);
    1
}
/// El texto de la opción `k` del campo del sitio `i`.
///
/// # Safety
/// Ver `ed`; `o` tiene sitio para `n` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_opcion(h: *mut Editor, i: c_int, k: c_int, o: *mut u8, n: c_int) -> c_int {
    let (Some(e), false) = (unsafe { ed(h) }, o.is_null() || n <= 0) else { return 0 };
    let Some(&(ci, _)) = e.sitios.get(i as usize) else { return 0 };
    let Some(op) = e.campos[ci].opciones.get(k as usize) else { return 0 };
    // SEGURIDAD: lo asegura quien llama.
    copia(&op.1, unsafe { core::slice::from_raw_parts_mut(o, n as usize) });
    1
}
/// Escribe en el campo del sitio `i`.
///
/// # Safety
/// Ver `ed` y `texto`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_pon_texto(h: *mut Editor, i: c_int, s: *const c_char) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return 0 };
    let Some(&(ci, _)) = e.sitios.get(i as usize) else { return 0 };
    if e.campos[ci].solo_lectura() {
        return 0;
    }
    let t: String = unsafe { texto(s) }.into();
    e.cambia(Cambio::Texto(ci, t));
    1
}
/// Marca o desmarca la casilla del sitio `i`, o elige esa opción.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_alterna(h: *mut Editor, i: c_int) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return 0 };
    let Some(&(ci, wi)) = e.sitios.get(i as usize) else { return 0 };
    let c = e.campos[ci].clone();
    if c.solo_lectura() || !matches!(c.tipo, Tipo::Casilla | Tipo::Opcion) {
        return 0;
    }
    let si = !formulario::marcada(&mut e.doc, &c, wi);
    if !si && c.tipo == Tipo::Opcion && c.banderas & (1 << 14) != 0 {
        return 0;
    }
    e.cambia(Cambio::Marca(ci, wi, si));
    1
}
/// Elige la opción `k` de la lista del sitio `i`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_elige(h: *mut Editor, i: c_int, k: c_int) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return 0 };
    let Some(&(ci, _)) = e.sitios.get(i as usize) else { return 0 };
    if e.campos[ci].solo_lectura() || k < 0 || k as usize >= e.campos[ci].opciones.len() {
        return 0;
    }
    e.cambia(Cambio::Opcion(ci, k as usize));
    1
}

/// Una nota, para pdf.c. Igual que `rl_nota` en pdf.c.
#[repr(C)]
pub struct RlNota {
    pagina: c_int,
    /// 0 texto, 1 ✓, 2 ✗, 3 firma.
    tipo: c_int,
    u: f32,
    v: f32,
    w: f32,
    h: f32,
    texto: [u8; 400],
}

const TAM_TEXTO: f64 = 12.0;

/// Pone una nota en la página `pag` con la esquina de arriba a la izquierda en `u`,`v`: texto (0), ✓ (1), ✗ (2) o la
/// firma guardada número `firma` (3) con ancho `w`; si además `alto` > 0, la firma se encoge y se centra para caber en
/// ese recuadro (el de un campo de firma). Las marcas, y la firma sin recuadro, se centran en `u`,`v` (donde se pulsa).
/// Devuelve su número, o -1.
///
/// # Safety
/// Ver `ed` y `texto`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_nota(h: *mut Editor, pag: c_int, u: f32, v: f32, w: f32, alto: f32, tipo: c_int, t: *const c_char, firma: c_int) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return -1 };
    if pag < 0 || pag as usize >= e.doc.paginas().len() || e.doc.cifrado() {
        return -1;
    }
    let pagina = pag as usize;
    let (pw, ph) = e.doc.tamano_visto(pagina);
    let (mut u, mut v) = (u as f64, v as f64);
    let (contenido, ancho) = match tipo {
        0 => {
            let s: String = unsafe { texto(t) }.into();
            if s.trim().is_empty() {
                return -1;
            }
            let a = notas::ancho_texto(&mut e.doc, pagina, &s, TAM_TEXTO);
            (Contenido::Texto(s, TAM_TEXTO), a)
        }
        1 | 2 => {
            let c = Contenido::Marca(tipo == 1);
            u -= 7.0 / pw;
            v -= notas::alto(&c, 14.0) / ph / 2.0;
            (c, 14.0 / pw)
        }
        3 => match firmas().into_iter().nth(firma.max(0) as usize) {
            Some(f) => {
                let c = Contenido::Firma(f);
                let mut a = if w > 0.0 { w as f64 } else { 0.3 };
                if alto > 0.0 {
                    let al = notas::alto(&c, a * pw) / ph;
                    if al > alto as f64 {
                        a *= alto as f64 / al;
                    }
                    u += (w as f64 - a) / 2.0;
                    v += (alto as f64 - notas::alto(&c, a * pw) / ph) / 2.0;
                } else {
                    u -= a / 2.0;
                    v -= notas::alto(&c, a * pw) / ph / 2.0;
                }
                (c, a)
            }
            None => return -1,
        },
        _ => return -1,
    };
    e.recuerda();
    e.notas.push(Nota { pagina, u, v, ancho, contenido });
    e.rehace();
    e.vista().len() as c_int - 1
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_nnotas(h: *mut Editor) -> c_int {
    unsafe { ed(h) }.map(|e| e.vista().len() as c_int).unwrap_or(0)
}
/// # Safety
/// Ver `ed`; `o` apunta a un `rl_nota`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_nota_info(h: *mut Editor, i: c_int, o: *mut RlNota) -> c_int {
    let (Some(e), false) = (unsafe { ed(h) }, o.is_null()) else { return 0 };
    let Some(s) = e.sitio(i) else { return 0 };
    // SEGURIDAD: lo asegura quien llama.
    let o = unsafe { &mut *o };
    let (pagina, caja, tipo, texto) = match s {
        Sitio::Nueva(k) => {
            let n = e.notas[k].clone();
            let (pw, ph) = e.doc.tamano_visto(n.pagina);
            let alto = notas::alto(&n.contenido, n.ancho * pw) / ph;
            let (tipo, t) = match &n.contenido {
                Contenido::Texto(t, _) => (0, t.clone()),
                Contenido::Marca(si) => (if *si { 1 } else { 2 }, String::new()),
                Contenido::Firma(_) => (3, String::new()),
            };
            (n.pagina, [n.u, n.v, n.ancho, alto], tipo, t)
        }
        Sitio::Previa(k) => {
            let p = e.previas[k].clone();
            let tipo = match p.p.clase {
                Clase::Texto => 0,
                Clase::Marca(si) => if si { 1 } else { 2 },
                Clase::Firma => 3,
                Clase::Otra => 4,
            };
            (p.p.pagina, notas::se_ve(&mut e.doc, p.p.pagina, p.rect), tipo, p.p.texto.clone())
        }
    };
    o.pagina = pagina as c_int;
    o.tipo = tipo;
    o.u = caja[0] as f32;
    o.v = caja[1] as f32;
    o.w = caja[2] as f32;
    o.h = caja[3] as f32;
    copia(if tipo == 0 { &texto } else { "" }, &mut o.texto);
    1
}
/// Mueve la nota `i` (y le cambia el ancho, si `w` > 0 y no es texto).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_nota_mueve(h: *mut Editor, i: c_int, u: f32, v: f32, w: f32) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return 0 };
    let Some(s) = e.sitio(i) else { return 0 };
    let (u, v) = ((u as f64).clamp(-0.5, 1.0), (v as f64).clamp(-0.5, 1.0));
    match s {
        Sitio::Nueva(k) => {
            e.recuerda();
            let n = &mut e.notas[k];
            n.u = u;
            n.v = v;
            if w > 0.0 && !matches!(n.contenido, Contenido::Texto(..)) {
                n.ancho = (w as f64).clamp(0.01, 1.0);
            }
        }
        Sitio::Previa(k) => {
            let p = e.previas[k].clone();
            if p.p.clase == Clase::Otra {
                return 0;
            }
            let ancho = if w > 0.0 && p.p.clase != Clase::Texto { (w as f64).clamp(0.01, 1.0) } else { notas::se_ve(&mut e.doc, p.p.pagina, p.rect)[2] };
            let r = notas::movido(&mut e.doc, p.p.pagina, p.rect, u, v, ancho);
            e.recuerda();
            e.previas[k].rect = r;
        }
    }
    e.rehace();
    1
}
/// Cambia el texto de la nota `i` (si es de texto); vacío, la quita. Un texto que ya estaba en el PDF se cambia por uno
/// nuevo en el mismo sitio, con la letra de Ru Flux.
///
/// # Safety
/// Ver `ed` y `texto`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_nota_texto(h: *mut Editor, i: c_int, t: *const c_char) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return 0 };
    let s: String = unsafe { texto(t) }.into();
    match e.sitio(i) {
        Some(Sitio::Nueva(k)) if matches!(e.notas[k].contenido, Contenido::Texto(..)) => {
            e.recuerda();
            if s.trim().is_empty() {
                e.notas.remove(k);
            } else {
                let pagina = e.notas[k].pagina;
                let a = notas::ancho_texto(&mut e.doc, pagina, &s, TAM_TEXTO);
                let n = &mut e.notas[k];
                n.contenido = Contenido::Texto(s, TAM_TEXTO);
                n.ancho = a;
            }
        }
        Some(Sitio::Previa(k)) if e.previas[k].p.clase == Clase::Texto => {
            let p = e.previas[k].clone();
            let [u, v, ..] = notas::se_ve(&mut e.doc, p.p.pagina, p.rect);
            e.recuerda();
            e.previas[k].quitada = true;
            if !s.trim().is_empty() {
                let tam = p.p.tam.clamp(6.0, 48.0);
                let ancho = notas::ancho_texto(&mut e.doc, p.p.pagina, &s, tam);
                e.notas.push(Nota { pagina: p.p.pagina, u, v, ancho, contenido: Contenido::Texto(s, tam) });
            }
        }
        _ => return 0,
    }
    e.rehace();
    1
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_nota_quita(h: *mut Editor, i: c_int) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return 0 };
    let Some(s) = e.sitio(i) else { return 0 };
    e.recuerda();
    match s {
        Sitio::Nueva(k) => {
            e.notas.remove(k);
        }
        Sitio::Previa(k) => e.previas[k].quitada = true,
    }
    e.rehace();
    1
}
/// Deshace el último cambio. 0 si no había nada que deshacer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_deshaz(h: *mut Editor) -> c_int {
    let Some(e) = (unsafe { ed(h) }) else { return 0 };
    let Some((c, n, p)) = e.historia.pop() else { return 0 };
    e.cambios = c;
    e.notas = n;
    e.previas = p;
    e.rehace();
    1
}
/// El PDF con todos los cambios, en memoria nueva (con `malloc`: la suelta quien llama). Devuelve los bytes, o 0.
///
/// # Safety
/// Ver `ed`; `o` apunta a un puntero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_pdf(h: *mut Editor, o: *mut *mut u8) -> c_long {
    let (Some(e), false) = (unsafe { ed(h) }, o.is_null()) else { return 0 };
    let b = e.pdf();
    // SEGURIDAD: memoria nueva de `b.len()` bytes; se copia entera y se da a quien llama.
    unsafe {
        let m = malloc(b.len().max(1));
        if m.is_null() {
            return 0;
        }
        core::ptr::copy_nonoverlapping(b.as_ptr(), m, b.len());
        *o = m;
    }
    b.len() as c_long
}

// -------------------------------------------------------------------- firmas guardadas

/// Las firmas, en el sistema (en la sesión de invitado, en su carpeta de paso, que se borra al salir).
const FIRMAS: &CStr = c"/sys/ZUNZUN/FIRMAS.TXT";
const MAX_FIRMAS: usize = 6;

fn firmas() -> Vec<Firma> {
    let Some(b) = rp::lee(FIRMAS) else { return Vec::new() };
    let cab = b"RUFIRMA 1\n";
    let mut v = Vec::new();
    let mut ini = Vec::new();
    for i in 0..b.len() {
        if b[i..].starts_with(cab) && (i == 0 || b[i - 1] == b'\n') {
            ini.push(i);
        }
    }
    for (k, &i) in ini.iter().enumerate() {
        let fin = ini.get(k + 1).copied().unwrap_or(b.len());
        if let Some(f) = Firma::de_texto(&b[i..fin]) {
            v.push(f);
        }
    }
    v
}
fn guarda_firmas(v: &[Firma]) -> bool {
    let mut b = Vec::new();
    for f in v {
        b.extend_from_slice(&f.a_texto());
    }
    rp::guarda(FIRMAS, &b)
}
#[unsafe(no_mangle)]
pub extern "C" fn rl_firmas() -> c_int {
    firmas().len() as c_int
}
/// Dibuja la firma `i` en `px` (`w` × `h`).
///
/// # Safety
/// `px` son `w` × `h` puntos.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rl_firma_pinta(i: c_int, px: *mut u32, w: c_int, h: c_int, color: u32) -> c_int {
    if px.is_null() || w <= 0 || h <= 0 {
        return 0;
    }
    let Some(f) = firmas().into_iter().nth(i.max(0) as usize) else { return 0 };
    // SEGURIDAD: lo asegura quien llama.
    let p = unsafe { core::slice::from_raw_parts_mut(px, w as usize * h as usize) };
    f.pinta(p, w as usize, h as usize, color);
    1
}
#[unsafe(no_mangle)]
pub extern "C" fn rl_firma_borra(i: c_int) -> c_int {
    let mut v = firmas();
    if i < 0 || i as usize >= v.len() {
        return 0;
    }
    v.remove(i as usize);
    guarda_firmas(&v) as c_int
}
/// Abre la ventana de firmar. Devuelve el número de la firma nueva, o -1 si se cancela.
#[unsafe(no_mangle)]
pub extern "C" fn rl_firma_nueva() -> c_int {
    let Some(f) = ventana_firma() else { return -1 };
    let mut v = firmas();
    if v.len() >= MAX_FIRMAS {
        v.remove(0);
    }
    v.push(f);
    if !guarda_firmas(&v) {
        return -1;
    }
    v.len() as c_int - 1
}

// -------------------------------------------------------------------- la ventana de firmar

/// Lo que mide la superficie de firmar, en puntos de pantalla; la firma se guarda en cuartos de punto.
const LX: i32 = 20;
const LY: i32 = 68;
/// Casi la forma de un panel táctil (el del X220 mide unos 74 × 41 mm): el panel entero es la superficie.
const LW: i32 = 560;
const LH: i32 = 300;
const CUARTOS: i32 = 4;

#[derive(Clone, Copy, PartialEq)]
enum Boton {
    Borrar,
    Cancelar,
    Guardar,
}
const BOTONES: [(Boton, i32, &CStr); 3] = [(Boton::Borrar, LX, c"Borrar"), (Boton::Cancelar, LX + LW - 250, c"Cancelar"), (Boton::Guardar, LX + LW - 120, c"Guardar")];
const BY: i32 = LY + LH + 16;

fn dibuja(v: &mut rp::Ventana, f: &Firma, dedo: bool, tocando: bool) {
    let c = rp::colores();
    let (an, al) = (v.ancho(), v.alto());
    v.rect(0, 0, an, al, c.panel);
    let ayuda = if dedo { c"Firma con el dedo sobre el panel táctil (el botón izquierdo guarda)." } else { c"Firma con el ratón, con el botón izquierdo pulsado." };
    v.negrita(LX, 18, rp::trad(ayuda), c.texto);
    v.texto(LX, 40, rp::trad(c"Intro: guardar · Retroceso: borrar · Esc: cancelar"), c.apagado);
    // la superficie: blanca, con la línea de la firma, y la firma tal cual
    let (px, w, h) = v.puntos();
    let mut lienzo = alloc::vec![0xFFFFFFu32; (LW * LH) as usize];
    for x in 40..LW as usize - 40 {
        lienzo[(LH as usize - 70) * LW as usize + x] = 0xB8BEC8;
    }
    f.pinta_tal_cual(&mut lienzo, LW as usize, LH as usize, 0x0D1A59, 1.0 / CUARTOS as f64);
    for y in 0..LH as usize {
        let fy = LY as usize + y;
        if fy >= h {
            break;
        }
        let ini = fy * w + LX as usize;
        let n = (LW as usize).min(w.saturating_sub(LX as usize));
        px[ini..ini + n].copy_from_slice(&lienzo[y * LW as usize..y * LW as usize + n]);
    }
    let borde = if tocando { c.acc } else { 0x9AA1AB };
    v.rect(LX - 1, LY - 1, LW + 2, 1, borde);
    v.rect(LX - 1, LY + LH, LW + 2, 1, borde);
    v.rect(LX - 1, LY - 1, 1, LH + 2, borde);
    v.rect(LX + LW, LY - 1, 1, LH + 2, borde);
    for (b, x, t) in BOTONES {
        let estado = if b == Boton::Guardar && !f.vacia() { 1 } else { 0 };
        v.boton(x, BY, 110, 30, t, estado);
    }
    v.presenta();
}

fn boton_en(x: i32, y: i32) -> Option<Boton> {
    BOTONES.iter().find(|(_, bx, _)| (*bx..bx + 110).contains(&x) && (BY..BY + 30).contains(&y)).map(|b| b.0)
}

fn ventana_firma() -> Option<Firma> {
    let mut v = rp::Ventana::nueva(c"Nueva firma", LW + 2 * LX, BY + 48, rp::CON_MARCO)?;
    let dedo = rp::dedo(true);
    let mut f = Firma::default();
    // zona del panel que se ha usado: empieza con la de casi todos los Synaptics y se agranda si hace falta
    let mut zona = [1472, 1408, 5472, 4448];
    let (mut tocando, mut raton, mut boton_antes) = (false, false, false);
    let mut fin: Option<bool> = None;
    dibuja(&mut v, &f, dedo, false);
    while fin.is_none() {
        let Some(e) = v.espera(-1) else { continue };
        match e.tipo {
            rp::DEDO => {
                let z = (e.tecla & 0xFF) as i32;
                zona = [zona[0].min(e.x), zona[1].min(e.y), zona[2].max(e.x), zona[3].max(e.y)];
                // con histéresis: se empieza a firmar al apretar un poco y se deja al levantar del todo
                let toca = z >= if tocando { 25 } else { 35 };
                if toca && e.x > 0 && e.y > 0 {
                    let x = (e.x - zona[0]) as i64 * (LW * CUARTOS) as i64 / (zona[2] - zona[0]).max(1) as i64;
                    let y = (zona[3] - e.y) as i64 * (LH * CUARTOS) as i64 / (zona[3] - zona[1]).max(1) as i64;
                    let p = ((z - 25) * 4).clamp(0, 255) as u8;
                    f.punto(!tocando, Punto { x: x as i32, y: y as i32, p });
                }
                tocando = toca;
                let boton = e.boton & 1 != 0;
                if boton && !boton_antes && !f.vacia() {
                    fin = Some(true);
                }
                boton_antes = boton;
            }
            rp::PULSA => match boton_en(e.x, e.y) {
                Some(Boton::Borrar) => f = Firma::default(),
                Some(Boton::Cancelar) => fin = Some(false),
                Some(Boton::Guardar) if !f.vacia() => fin = Some(true),
                _ => {
                    if (LX..LX + LW).contains(&e.x) && (LY..LY + LH).contains(&e.y) {
                        raton = true;
                        f.punto(true, Punto { x: (e.x - LX) * CUARTOS, y: (e.y - LY) * CUARTOS, p: 128 });
                    }
                }
            },
            rp::MUEVE if raton => {
                let (x, y) = ((e.x - LX).clamp(0, LW), (e.y - LY).clamp(0, LH));
                f.punto(false, Punto { x: x * CUARTOS, y: y * CUARTOS, p: 128 });
            }
            rp::SUELTA => raton = false,
            rp::TECLA => match e.tecla {
                0x28 | 0x58 if !f.vacia() => fin = Some(true),
                0x29 => fin = Some(false),
                0x2A | 0x4C => f = Firma::default(),
                _ => {}
            },
            rp::CERRAR => fin = Some(false),
            _ => {}
        }
        dibuja(&mut v, &f, dedo, tocando || raton);
    }
    if dedo {
        rp::dedo(false);
    }
    v.cierra();
    if fin == Some(true) && !f.vacia() { Some(f) } else { None }
}
