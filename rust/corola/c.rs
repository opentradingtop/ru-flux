//! Lo que llama `user/corola/pega.c`: el motor de las apps (en `rust/corola`) detrás de unas pocas funciones `co_*`.
//! La ventana, los sucesos y JavaScript (Colibrí) siguen en C; aquí solo se traducen punteros y textos.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
extern crate alloc;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_void};
use ru_corola::base::*;
use ru_corola::css::Sel;
use ru_corola::doc::Documento;
use ru_corola::dom::*;
use ru_corola::fuentes::Fuentes;
#[cfg(not(anfitrion))]
use ru_programa as _;

/// En el Mac (pruebas) no está `ru_programa`: la memoria sale de `malloc` y un fallo corta el programa.
#[cfg(anfitrion)]
mod anfitrion {
    use core::alloc::{GlobalAlloc, Layout};
    unsafe extern "C" {
        fn malloc(n: usize) -> *mut u8;
        fn free(p: *mut u8);
        fn realloc(p: *mut u8, n: usize) -> *mut u8;
        fn abort() -> !;
        fn write(f: i32, p: *const u8, n: usize) -> isize;
    }
    struct M;
    // SEGURIDAD: malloc alinea a 16, que es lo más que pide este código.
    unsafe impl GlobalAlloc for M {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 { unsafe { malloc(l.size()) } }
        unsafe fn dealloc(&self, p: *mut u8, _: Layout) { unsafe { free(p) } }
        unsafe fn realloc(&self, p: *mut u8, _: Layout, n: usize) -> *mut u8 { unsafe { realloc(p, n) } }
    }
    #[global_allocator]
    static MEMORIA: M = M;
    #[panic_handler]
    fn panico(i: &core::panic::PanicInfo) -> ! {
        let s = alloc::format!("Rust: {i}\n");
        // SEGURIDAD: se escribe un texto propio y se acaba.
        unsafe {
            write(2, s.as_ptr(), s.len());
            abort()
        }
    }
}

/// Un documento abierto y lo que se devuelve a C (textos y listas) hasta la llamada siguiente.
pub struct Co {
    d: Documento,
    s: String,
    ids: Vec<u32>,
    sels: BTreeMap<String, Option<Rc<Vec<Sel>>>>,
}
type P<'a> = &'a mut Co;
/// Un texto de C.
/// # Safety
/// `s` apunta a `n` bytes (o es nulo).
unsafe fn t<'a>(s: *const c_char, n: usize) -> &'a str {
    if s.is_null() || n == 0 {
        return "";
    }
    // SEGURIDAD: lo dice quien llama.
    let b = unsafe { core::slice::from_raw_parts(s.cast::<u8>(), n) };
    match core::str::from_utf8(b) {
        Ok(s) => s,
        Err(e) => core::str::from_utf8(&b[..e.valid_up_to()]).unwrap_or(""),
    }
}
macro_rules! c {
    ($(#[$m:meta])* fn $n:ident($c:ident $(, $a:ident: $t:ty)* $(; $s:ident, $l:ident)*) $(-> $r:ty)? $b:block) => {
        $(#[$m])*
        /// # Safety
        /// `c` viene de `co_nuevo`; los textos, con su largo.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $n($c: P<'_> $(, $a: $t)* $(, $s: *const c_char, $l: usize)*) $(-> $r)? {
            // SEGURIDAD: lo dice quien llama.
            $(let $s = unsafe { t($s, $l) };)*
            $b
        }
    };
}
#[unsafe(no_mangle)]
pub extern "C" fn co_nuevo(w: c_int, h: c_int) -> *mut c_void { Box::into_raw(Box::new(Co { d: Documento::nuevo(Fuentes::default(), w as f32, h as f32), s: String::new(), ids: Vec::new(), sels: BTreeMap::new() })).cast() }
/// # Safety
/// `c` viene de `co_nuevo` y no se vuelve a usar.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_fin(c: *mut c_void) {
    // SEGURIDAD: ver arriba.
    drop(unsafe { Box::from_raw(c.cast::<Co>()) });
}
c! { fn co_texto(c, n: &mut usize) -> *const u8 { *n = c.s.len(); c.s.as_ptr() } }
c! { fn co_ids(c, n: &mut usize) -> *const u32 { *n = c.ids.len(); c.ids.as_ptr() } }
/// # Safety
/// `p` son `n` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_letra(c: P<'_>, nombre: *const c_char, nl: usize, peso: c_int, cursiva: c_int, propia: c_int, p: *const u8, n: usize) -> c_int {
    // SEGURIDAD: ver arriba.
    let (nom, v) = unsafe { (t(nombre, nl), core::slice::from_raw_parts(p, n).to_vec()) };
    let r = c.d.fu.pon(nom, peso as u16, cursiva != 0, propia != 0, v);
    if r {
        c.d.letras_nuevas();
    }
    r as c_int
}
// ---- documento ----
c! { fn co_html(c; s, n) { c.d.analiza(s) } }
c! {
    /// El tamaño de la ventana y el aumento (1, sin aumentar).
    fn co_mide(c, w: c_int, h: c_int, esc: f32) { c.d.mide(w as f32, h as f32, esc) } }
c! {
    /// Para imprimir: coloca la página en hojas de `w` por `h` y dice cuánto mide de alto; con `w` 0, vuelve a la ventana.
    fn co_imprime(c, w: f32, h: f32, esc: f32) -> f32 { c.d.imprime(w, h, esc) } }
c! { fn co_hoja_en(c, y: f32) { c.d.hoja_en(y) } }
c! {
    /// El idioma de los textos que pone el motor: 0 español, 1 inglés, 2 alemán.
    fn co_idioma(c, n: c_int) { ru_corola::pon_idioma(n as u8); c.d.sucio = true; } }
c! { fn co_oscuro(c, si: c_int) { c.d.oscuro = si != 0; c.d.sucio = true; } }
c! { fn co_vivo(c) -> c_int { c.d.vivo() as c_int } }
c! { fn co_ventana(c, w: &mut f32, h: &mut f32) { (*w, *h) = (c.d.w, c.d.h) } }
c! {
    /// Pinta lo que haga falta y deja en `co_ids` los trozos cambiados (x, y, ancho, alto).
    fn co_cuadro(c, t: f64) -> c_int {
    let v = c.d.cuadro(t);
    c.ids.clear();
    for e in &v {
        c.ids.extend([e.x0, e.y0, e.x1 - e.x0, e.y1 - e.y0].map(|x| x as u32));
    }
    v.len() as c_int
} }
c! { fn co_px(c) -> *const u32 { c.d.sal.px.as_ptr() } }
c! { fn co_repinta(c) { c.d.todo = true; } }
c! {
    fn co_tiempo(c, t: f64) { c.d.t = t; } }
c! {
    /// Letras que pide la página: la primera, en `co_texto` como nombre, peso, cursiva y origen separados por líneas.
    fn co_pide_letra(c) -> c_int {
    let Some(l) = c.d.letras.pop() else { return 0 };
    c.s = alloc::format!("{}\n{}\n{}\n{}", l.nombre, l.peso, l.cursiva as u8, l.src);
    1
} }
c! {
    /// Imágenes que pide la página: número de mapa y dirección en `co_texto`. 0 si no hay más.
    fn co_pide_imagen(c) -> u32 {
    let Some((m, u)) = c.d.g.pide.pop() else { return 0 };
    c.s = u[..].into();
    m
} }
c! { fn co_imagen_de(c; s, n) -> u32 { c.d.imagen_de(&s.into()) } }
/// # Safety
/// `px` son `w` × `h` puntos en 0xAARRGGBB sin premultiplicar.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_pon_imagen(c: P<'_>, m: u32, w: c_int, h: c_int, px: *const u32, liso: c_int) {
    if w <= 0 || h <= 0 || px.is_null() {
        return c.d.pon_imagen(m, 0, 0, Vec::new());
    }
    // SEGURIDAD: ver arriba.
    let v = unsafe { core::slice::from_raw_parts(px, w as usize * h as usize) };
    let v = if liso != 0 { v.iter().map(|p| p | 0xff00_0000).collect() } else { v.iter().map(|p| premul(*p)).collect() };
    c.d.pon_imagen(m, w, h, v)
}
c! { fn co_pon_dibujo(c, m: u32; s, n) { c.d.pon_dibujo(m, s) } }
/// Los puntos de un mapa cambian de sitio (un cuadro nuevo de vídeo o de cámara): misma medida o la que sea.
/// # Safety
/// Como `co_pon_imagen`, ya opacos.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_cuadro_video(c: P<'_>, m: u32, w: c_int, h: c_int, px: *const u32) {
    let Some(x) = c.d.mapas.get_mut(m as usize) else { return };
    let igual = x.hay && (x.w, x.h) == (w as f32, h as f32);
    if !igual {
        // SEGURIDAD: ver arriba.
        return unsafe { co_pon_imagen(c, m, w, h, px, 1) };
    }
    // SEGURIDAD: ver arriba.
    let v = unsafe { core::slice::from_raw_parts(px, w as usize * h as usize) };
    let l = Rc::make_mut(&mut x.l);
    l.px.iter_mut().zip(v).for_each(|(d, s)| *d = s | 0xff00_0000);
    c.d.toca_mapa(m);
}
c! { fn co_mapa_mide(c, m: u32, w: &mut c_int, h: &mut c_int) -> c_int {
    let Some(x) = c.d.mapas.get(m as usize) else { return 0 };
    (*w, *h) = (x.w as c_int, x.h as c_int);
    if x.falla { 2 } else { x.hay as c_int }
} }
c! { fn co_mapa(c, i: Id) -> u32 { c.d.d[i].mapa } }
c! { fn co_pon_mapa(c, i: Id, m: u32) {
    c.d.d[i].mapa = m;
    c.d.d.sucia(i, MAQUETA);
    c.d.sucio = true;
} }
// ---- nodos ----
c! { fn co_doc(c) -> Id { c.d.d.doc } }
c! { fn co_cuerpo(c) -> Id { c.d.d.cuerpo() } }
c! {
    /// La clase de un nodo para JavaScript: el número de su etiqueta, y si es de un dibujo SVG, más 2^20.
    fn co_clase_de(c, i: Id) -> u32 { c.d.d[i].tag | (c.d.d[i].svg as u32) << 20 }
}
c! { fn co_cuantos(c) -> u32 { c.d.d.n.len() as u32 } }
/// Para el recolector: en `o`, la cima del árbol de cada nodo (0 si no hay nodo).
/// # Safety
/// `o` admite `co_cuantos` números.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_cimas(c: P<'_>, o: *mut u32) {
    let d = &c.d.d;
    // SEGURIDAD: ver arriba.
    let o = unsafe { core::slice::from_raw_parts_mut(o, d.n.len()) };
    o.fill(0);
    for r in 1..d.n.len() as u32 {
        if d[r].padre != 0 || !matches!(d[r].tipo, Tipo::Elem | Tipo::Texto | Tipo::Coment | Tipo::Doc) {
            continue;
        }
        let mut j = r;
        while j != 0 {
            o[j as usize] = r;
            j = d.sigue(j, r);
        }
    }
}
c! {
    /// Lo que hay que cargar de un árbol recién metido, en `co_ids`.
    fn co_que_cargar(c, i: Id) -> c_int { c.ids = c.d.que_cargar(i); c.ids.len() as c_int }
}
c! {
    /// Los trozos que ocupa un texto, de la letra `a` a la `b`, en `co_ids` como números de coma flotante.
    fn co_rects_texto(c, n: Id, a: u32, b: u32) {
    let t = &c.d.d[n].texto;
    let (a, b) = (ru_corola::js::bytes_de(t, a as usize), ru_corola::js::bytes_de(t, b as usize));
    c.ids = c.d.rects_texto(n, a, b).iter().flat_map(|q| [q.x, q.y, q.w, q.h]).map(f32::to_bits).collect();
} }
c! {
    /// 1 elemento, 3 texto, 8 comentario, 9 documento, 11 fragmento.
    fn co_tipo(c, i: Id) -> c_int {
    match c.d.d[i].tipo {
        Tipo::Elem => 1,
        Tipo::Texto => 3,
        Tipo::Coment => 8,
        Tipo::Doc => if i == c.d.d.doc { 9 } else { 11 },
        _ => 0,
    }
} }
c! { fn co_tag(c, i: Id, n: &mut usize, svg: &mut c_int) -> *const u8 {
    *svg = c.d.d[i].svg as c_int;
    let s = c.d.d.at.txt(c.d.d[i].tag);
    *n = s.len();
    s.as_ptr()
} }
c! {
    /// 0 padre, 1 primero, 2 último, 3 siguiente, 4 anterior; 5 a 8, lo mismo contando solo elementos (primero, último, siguiente, anterior).
    fn co_ve(c, i: Id, a: c_int) -> Id {
    let d = &c.d.d;
    let n = &d[i];
    let e = |mut x: Id, sig: bool| {
        while x != 0 && d[x].tipo != Tipo::Elem {
            x = if sig { d[x].sig } else { d[x].ant };
        }
        x
    };
    match a {
        0 => n.padre,
        1 => n.prim,
        2 => n.ult,
        3 => n.sig,
        4 => n.ant,
        5 => e(n.prim, true),
        6 => e(n.ult, false),
        7 => e(n.sig, true),
        _ => e(n.ant, false),
    }
} }
c! {
    /// Hijos de `i` en `co_ids` (`que`: 0 todos, 1 solo elementos, 2 todos los elementos de dentro).
    fn co_hijos(c, i: Id, que: c_int) {
    c.ids.clear();
    if que == 2 {
        let mut j = c.d.d.sigue(i, i);
        while j != 0 {
            if c.d.d[j].tipo == Tipo::Elem {
                c.ids.push(j);
            }
            j = c.d.d.sigue(j, i);
        }
    } else {
        c.ids.extend(c.d.d.hijos(i).filter(|h| que == 0 || c.d.d[*h].tipo == Tipo::Elem));
    }
} }
c! { fn co_crea(c, que: c_int; s, n) -> Id {
    let i = match que {
        0 => c.d.d.elem(s, false),
        1 => c.d.d.elem(s, true),
        3 => c.d.d.texto(s),
        8 => {
            let i = c.d.d.crea(Tipo::Coment);
            c.d.d[i].texto = s.into();
            i
        }
        _ => c.d.d.crea(Tipo::Doc),
    };
    c.d.d[i].est |= CON_JS;
    i
} }
c! { fn co_con_js(c, i: Id, si: c_int) { if si != 0 { c.d.d[i].est |= CON_JS } else { c.d.d[i].est &= !CON_JS } } }
c! { fn co_mete(c, p: Id, i: Id, r: Id) -> c_int {
    c.d.sucio = true;
    c.d.d.mete(p, i, r) as c_int
} }
c! { fn co_quita(c, i: Id) {
    c.d.sucio = true;
    c.d.suelta_nodo(i);
} }
c! { fn co_copia(c, i: Id, honda: c_int) -> Id {
    let r = c.d.d.copia(i, honda != 0);
    c.d.d[r].est |= CON_JS;
    r
} }
c! { fn co_dentro(c, i: Id, a: Id) -> c_int { c.d.d.dentro_de(i, a) as c_int } }
c! { fn co_en_doc(c, i: Id) -> c_int { c.d.d.en_documento(i) as c_int } }
c! { fn co_antes(c, a: Id, b: Id) -> c_int { c.d.d.va_antes(a, b) as c_int } }
c! { fn co_vale(c, i: Id) -> c_int { c.d.d.vale(i) as c_int } }
c! {
    /// Suelta un árbol que ya no está en el documento, si nadie de él sigue en JavaScript.
    fn co_libera(c, i: Id) -> c_int { c.d.libera_si(i) as c_int } }
c! { fn co_cima(c, i: Id) -> Id {
    let mut i = i;
    while c.d.d[i].padre != 0 {
        i = c.d.d[i].padre;
    }
    i
} }
c! { fn co_atributo(c, i: Id; s, n) -> c_int {
    let d = &c.d.d;
    let v = d.at.hay(s).or_else(|| d.at.hay(&s.to_ascii_lowercase())).and_then(|a| d.attr(i, a));
    c.s.clear();
    match v {
        Some(v) => {
            c.s.push_str(v);
            1
        }
        None => 0,
    }
} }
c! { fn co_pon_atributo(c, i: Id, quita: c_int; s, n; v, m) {
    let svg = c.d.d[i].svg;
    let a = if svg { c.d.d.at.da(s) } else { c.d.d.at.da(&s.to_ascii_lowercase()) };
    c.d.d.pon_attr(i, a, if quita != 0 { None } else { Some(v) });
    c.d.cambia_attr(i, a);
    c.d.sucio = true;
} }
c! { fn co_atributos(c, i: Id) {
    c.s.clear();
    for (k, (a, _)) in c.d.d[i].attrs.iter().enumerate() {
        if k > 0 {
            c.s.push('\n');
        }
        c.s.push_str(c.d.d.at.txt(*a));
    }
} }
c! { fn co_pon_xml(c, i: Id; s, n) { ru_corola::html::analiza_xml(&mut c.d.d, s, i) } }
c! {
    /// Texto de dentro de un nodo.
    fn co_texto_de(c, i: Id) { c.s = if matches!(c.d.d[i].tipo, Tipo::Texto | Tipo::Coment) { c.d.d[i].texto.clone() } else { c.d.d.texto_de(i) }; } }
c! { fn co_pon_texto(c, i: Id; s, n) {
    c.d.sucio = true;
    if matches!(c.d.d[i].tipo, Tipo::Texto | Tipo::Coment) {
        return c.d.d.pon_texto(i, s);
    }
    // lo corriente: cambiar el texto de algo que solo tiene texto
    let p = c.d.d[i].prim;
    if p != 0 && c.d.d[p].sig == 0 && c.d.d[p].tipo == Tipo::Texto && !s.is_empty() && c.d.d[p].est & CON_JS == 0 {
        return c.d.d.pon_texto(p, s);
    }
    c.d.vacia(i);
    if !s.is_empty() {
        let x = c.d.d.texto(s);
        c.d.d.mete(i, x, 0);
    }
} }
c! { fn co_html_de(c, i: Id, fuera: c_int) {
    let mut s = String::new();
    ru_corola::html::escribe(&c.d.d, i, fuera != 0, &mut s);
    c.s = s;
} }
c! { fn co_pon_html(c, i: Id; s, n) {
    c.d.sucio = true;
    c.d.vacia(i);
    ru_corola::html::analiza(&mut c.d.d, s, i, true);
} }
c! { fn co_visible(c, i: Id) { c.s = c.d.texto_visible(i); } }
// ---- buscar ----
impl Co {
    fn sel(&mut self, s: &str) -> Option<Rc<Vec<Sel>>> {
        if let Some(v) = self.sels.get(s) {
            return v.clone();
        }
        let v = ru_corola::css::selectores(&mut self.d.d.at, s).map(Rc::new);
        if self.sels.len() > 2000 {
            self.sels.clear();
        }
        self.sels.insert(s.into(), v.clone());
        v
    }
}
c! { fn co_con_id(c; s, n) -> Id { c.d.d.con_id(s) } }
c! {
    /// Los que cumplen un selector, en `co_ids`. −1 si el selector no se entiende.
    fn co_busca(c, raiz: Id, uno: c_int; s, n) -> c_int {
    let Some(v) = c.sel(s) else { return -1 };
    c.ids.clear();
    let d = &c.d.d;
    let mut j = d.sigue(raiz, raiz);
    while j != 0 {
        if d[j].tipo == Tipo::Elem && d.cumple_alguno(j, &v, raiz) {
            c.ids.push(j);
            if uno != 0 {
                break;
            }
        }
        j = d.sigue(j, raiz);
    }
    c.ids.len() as c_int
} }
c! {
    /// El propio elemento (`sube` = 0) o el primero hacia arriba que cumpla. −1 si no se entiende.
    fn co_cumple(c, i: Id, sube: c_int; s, n) -> i64 {
    let Some(v) = c.sel(s) else { return -1 };
    let mut j = i;
    while j != 0 {
        if c.d.d[j].tipo == Tipo::Elem && c.d.d.cumple_alguno(j, &v, i) {
            return j as i64;
        }
        if sube == 0 {
            break;
        }
        j = c.d.d[j].padre;
    }
    0
} }
// ---- clases y estilo ----
c! {
    /// 0 la tiene, 1 la pone, 2 la quita, 3 la cambia. Dice si queda puesta.
    fn co_clase(c, i: Id, op: c_int; s, n) -> c_int {
    let a = c.d.d.at.da(s);
    let hay = c.d.d[i].clases.contains(&a);
    let pon = match op {
        0 => return hay as c_int,
        1 => true,
        2 => false,
        _ => !hay,
    };
    if pon != hay {
        let v: Vec<Atomo> = if pon { c.d.d[i].clases.iter().copied().chain([a]).collect() } else { c.d.d[i].clases.iter().copied().filter(|x| *x != a).collect() };
        let t = v.iter().map(|x| &c.d.d.at.txt(*x)[..]).collect::<Vec<_>>().join(" ");
        c.d.d.pon_attr(i, CLASS, Some(&t));
        c.d.sucio = true;
    }
    pon as c_int
} }
c! { fn co_estilo(c, i: Id; s, n) -> c_int {
    c.s.clear();
    let l = &c.d.d[i].linea;
    if let Some(x) = l.iter().find(|x| *x.n == *s) {
        c.s.push_str(&x.v);
        return 1 + x.imp as c_int;
    }
    0
} }
c! { fn co_pon_estilo(c, i: Id, imp: c_int; s, n; v, m) {
    c.d.d.pon_linea(i, s, v, imp != 0);
    c.d.sucio = true;
} }
c! { fn co_calculado(c, i: Id, falso: c_int; s, n) { c.s = c.d.calculado(i, s, falso as u32); } }
c! { fn co_cumple_medio(c; s, n) -> c_int { ru_corola::css::Medio { w: c.d.w, h: c.d.h, oscuro: c.d.oscuro, impresa: c.d.impresa }.cumple(s) as c_int } }
c! { fn co_vale_css(c; s, n; v, m) -> c_int {
    let mut r = Vec::new();
    ru_corola::css::declara(&mut c.d.d.at, s, v, false, &mut r);
    !r.is_empty() as c_int
} }
c! { fn co_vale_sel(c; s, n) -> c_int { c.sel(s).is_some() as c_int } }
c! {
    /// El texto de una hoja externa ya bajada.
    fn co_hoja(c, i: Id; s, n) {
    c.d.hojas_link.insert(i, s.into());
    c.d.d.hojas = true;
    c.d.sucio = true;
} }
// ---- medidas ----
c! { fn co_rect(c, i: Id, r: &mut [f32; 4]) {
    c.d.al_dia();
    let q = c.d.rect(i);
    *r = [q.x, q.y, q.w, q.h];
} }
c! {
    /// offsetLeft, Top, Width, Height; clientLeft, Top, Width, Height; scrollLeft, Top, Width, Height.
    fn co_medidas(c, i: Id, r: &mut [f32; 12]) { *r = c.d.medidas(i); } }
c! { fn co_padre_colocado(c, i: Id) -> Id { c.d.al_dia(); c.d.padre_colocado(i) } }
c! {
    /// Los trozos de un elemento de línea, en `co_ids` como números de coma flotante.
    fn co_rects(c, i: Id) {
    c.d.al_dia();
    c.ids = c.d.rects(i).iter().flat_map(|q| [q.x, q.y, q.w, q.h]).map(f32::to_bits).collect();
} }
c! { fn co_desplaza(c, i: Id, x: f32, y: f32, suave: c_int) { c.d.al_dia(); c.d.desplaza(i, x, y, suave != 0); } }
c! { fn co_ensena(c, i: Id, donde: c_int, suave: c_int) { c.d.enseña(i, donde as u8, suave != 0) } }
c! { fn co_rueda(c, i: Id, dx: f32, dy: f32) -> c_int { c.d.rueda(i, dx, dy) as c_int } }
c! {
    /// Los que se han desplazado desde la última vez, en `co_ids`.
    fn co_movidos(c) -> c_int {
    c.ids = core::mem::take(&mut c.d.d.movidos);
    c.ids.sort_unstable();
    c.ids.dedup();
    c.ids.len() as c_int
} }
c! {
    /// Sucesos de transiciones y animaciones: nodo, nombre del suceso, cuál y segundos (en `co_texto`, por líneas).
    fn co_aviso(c) -> Id {
    if c.d.an.avisos.is_empty() {
        return 0;
    }
    let (i, q, n, s) = c.d.an.avisos.remove(0);
    c.s = alloc::format!("{q}\n{n}\n{s}");
    if c.d.d.vale(i) { i } else { c.d.d.doc }
} }
// ---- ratón, foco y campos ----
c! { fn co_en(c, x: f32, y: f32) -> Id { c.d.en(x, y) } }
c! { fn co_encima(c, i: Id) { c.d.pon_encima(i) } }
c! { fn co_pulsado(c, i: Id) { c.d.pon_pulsado(i) } }
c! { fn co_foco(c, i: Id, tecla: c_int) { c.d.pon_foco(i, tecla != 0) } }
c! { fn co_enfocable(c, i: Id) -> c_int { c.d.enfocable(i) as c_int } }
c! { fn co_sigue_foco(c, i: Id, atras: c_int) -> Id { c.d.al_dia(); c.d.siguiente_foco(i, atras != 0) } }
c! { fn co_cursor(c, i: Id) -> c_int { c.d.cursor_en(i) as c_int } }
c! { fn co_parpadea(c, si: c_int) { if c.d.cursor != (si != 0) { c.d.cursor = si != 0; c.d.sucio = true; } } }
c! { fn co_desactivado(c, i: Id) -> c_int { c.d.d.desactivado(i) as c_int } }
c! { fn co_editable(c, i: Id) -> c_int { c.d.d.editable(i) as c_int } }
c! {
    /// Bits de estado: los de `dom` (8 marcado, 128 en duda, 4096 modal, 16384 a toda pantalla...).
    fn co_est(c, i: Id) -> u32 { c.d.d[i].est } }
c! { fn co_pon_est(c, i: Id, que: u32, si: c_int) {
    if que == MARCADO {
        return c.d.pon_marcado(i, si != 0);
    }
    let e = c.d.d[i].est;
    c.d.d[i].est = if si != 0 { e | que } else { e & !que };
    c.d.c.estado(&mut c.d.d, i, que);
    c.d.d.sucia(i, ESTILO | MAQUETA);
    c.d.sucio = true;
} }
c! { fn co_valor(c, i: Id) { c.s = c.d.d.valor(i); } }
c! { fn co_pon_valor(c, i: Id; s, n) {
    c.d.d.pon_valor(i, s);
    c.d.c.estado(&mut c.d.d, i, TOCADO);
    c.d.sucio = true;
} }
c! { fn co_opciones(c, i: Id) -> Id { c.ids = c.d.d.opciones(i); c.d.d.elegida(i) } }
c! { fn co_elige(c, i: Id, o: Id) { c.d.d.elige(i, o); c.d.sucio = true; } }
c! { fn co_valido(c, i: Id) -> c_int { c.d.d.valido(i) as c_int } }
c! { fn co_se_escribe(c, i: Id) -> c_int { c.d.d.se_escribe(i) as c_int } }
c! { fn co_campo_raton(c, i: Id, x: f32, y: f32, fase: u32, mayus: c_int) { c.d.campo_raton(i, x, y, fase, mayus != 0) } }
c! { fn co_campo_tecla(c, i: Id, mods: u32; s, n) -> u32 { c.d.campo_tecla(i, s, mods) } }
c! { fn co_campo_mete(c, i: Id; s, n) -> c_int { c.d.campo_mete(i, s) as c_int } }
c! { fn co_campo_elige(c, i: Id, a: c_int, b: c_int) { c.d.campo_elige(i, a.max(0) as usize, b.max(0) as usize) } }
c! { fn co_campo_sitios(c, i: Id, b: &mut c_int) -> c_int {
    let (x, y) = c.d.campo_sitios(i);
    *b = y as c_int;
    x as c_int
} }
c! { fn co_campo_elegido(c, i: Id) { c.s = c.d.campo_elegido(i); } }
c! { fn co_barra(c, i: Id, x: f32) -> c_int { c.d.barra_en(i, x) as c_int } }
c! { fn co_pasos(c, i: Id, n: f32) -> c_int { c.d.da_pasos(i, n) as c_int } }
c! { fn co_abre_flota(c, i: Id, hoy: &[i32; 5]) -> c_int { c.d.abre_flota(i, *hoy) as c_int } }
c! { fn co_cierra_flota(c) { c.d.cierra_flota() } }
c! { fn co_flota(c) -> Id { c.d.flota.as_ref().map_or(0, |f| f.n) } }
c! { fn co_flota_raton(c, x: f32, y: f32, fase: u32, dy: f32) -> u32 { c.d.flota_raton(x, y, fase, dy) } }
c! { fn co_flota_tecla(c; s, n) -> u32 { c.d.flota_tecla(s) } }
// ---- texto elegido ----
c! {
    /// `fase`: 0 arrastra, 1 pulsa, 2 la palabra, 3 el párrafo, 4 nada elegido, 5 todo.
    fn co_elige_texto(c, x: f32, y: f32, fase: u32) { c.d.elige_texto(x, y, fase) } }
c! { fn co_elegido(c) { c.s = c.d.elegido(); } }
c! {
    /// Lo elegido como nodos y sitios: ancla y foco. 0 si no hay nada.
    fn co_sitios(c, r: &mut [u32; 4]) -> c_int {
    let Some((a, b)) = c.d.elec else { return 0 };
    let (Some(a), Some(b)) = (c.d.a_nodo(a.0, a.1), c.d.a_nodo(b.0, b.1)) else { return 0 };
    let f = |n: Id, k: usize| c.d.d[n].texto.get(..k).map_or(0, |s| s.encode_utf16().count()) as u32;
    *r = [a.0, f(a.0, a.1), b.0, f(b.0, b.1)];
    1
} }
c! { fn co_pon_sitios(c, a: Id, i: u32, b: Id, j: u32) { c.d.pon_sitios(a, i, b, j) } }
// ---- canvas ----
c! { fn co_lienzo(c, w: c_int, h: c_int) -> u32 { c.d.lienzo_nuevo(w, h) } }
c! { fn co_lienzo_mide(c, m: u32, w: c_int, h: c_int) { c.d.lienzo_mide(m, w, h) } }
c! { fn co_suelta_mapa(c, m: u32) { c.d.suelta_mapa(m) } }
c! { fn co_ctx(c, m: u32) -> u32 { c.d.ctx_nuevo(m) } }
/// # Safety
/// `a` son `na` números.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_pinta(c: P<'_>, x: u32, op: u32, a: *const f64, na: usize, s: *const c_char, n: usize) -> f64 {
    // SEGURIDAD: ver arriba.
    let (a, s) = unsafe { (if na == 0 { &[][..] } else { core::slice::from_raw_parts(a, na) }, t(s, n)) };
    c.d.ctx(x, op, a, s)
}
c! { fn co_matriz(c, x: u32, r: &mut [f64; 6]) { if let Some(x) = c.d.ctxs.get(x as usize) { *r = x.matriz().map(|v| v as f64); } } }
c! { fn co_color(c; s, n) -> i64 { c.d.color_css(s).map_or(-1, |x| x as i64) } }
/// # Safety
/// `o` admite `w` × `h` × 4 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_lee_puntos(c: P<'_>, m: u32, x: c_int, y: c_int, w: c_int, h: c_int, o: *mut u8) {
    // SEGURIDAD: ver arriba.
    c.d.lee_puntos(m, x, y, w, h, unsafe { core::slice::from_raw_parts_mut(o, w.max(0) as usize * h.max(0) as usize * 4) })
}
/// # Safety
/// `p` son `n` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_pon_puntos(c: P<'_>, m: u32, x: c_int, y: c_int, w: c_int, h: c_int, parte: &[c_int; 4], p: *const u8, n: usize) {
    // SEGURIDAD: ver arriba.
    c.d.pon_puntos(m, x, y, w, h, Ent4::n(parte[0], parte[1], parte[0] + parte[2], parte[1] + parte[3]), unsafe { core::slice::from_raw_parts(p, n) })
}
/// Puntos de un mapa en 0xAARRGGBB sin premultiplicar.
/// # Safety
/// `o` admite todos los puntos del mapa.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_puntos(c: P<'_>, m: u32, o: *mut u32) {
    let Some(x) = c.d.mapas.get(m as usize) else { return };
    // SEGURIDAD: ver arriba.
    unsafe { core::slice::from_raw_parts_mut(o, x.l.px.len()) }.iter_mut().zip(&x.l.px).for_each(|(d, s)| *d = despremul(*s));
}
// ---- svg ----
c! { fn co_bbox(c, i: Id, r: &mut [f32; 4]) {
    c.d.al_dia();
    let q = ru_corola::svg::bbox(&c.d.d, i);
    *r = [q.x, q.y, q.w, q.h];
} }
c! { fn co_largo(c, i: Id) -> f32 { ru_corola::svg::trazado(&c.d.d, i).largo() } }
c! { fn co_punto(c, i: Id, l: f32, r: &mut [f32; 2]) { *r = ru_corola::svg::trazado(&c.d.d, i).punto_en(l); } }
c! { fn co_matriz_de(c, i: Id, r: &mut [f32; 6]) { c.d.al_dia(); *r = ru_corola::svg::a_ventana(&c.d.d, i).0; } }

// ---- sonido (Web Audio). Quien llama se encarga de que no entren dos hilos a la vez ----
use ru_corola::sonido::Sonido;
type S<'a> = &'a mut Sonido;
/// Números de C.
/// # Safety
/// `p` son `n` números (o es nulo).
unsafe fn fs<'a>(p: *const f32, n: usize) -> &'a [f32] {
    // SEGURIDAD: lo dice quien llama.
    if p.is_null() || n == 0 { &[] } else { unsafe { core::slice::from_raw_parts(p, n) } }
}
#[unsafe(no_mangle)]
pub extern "C" fn cs_nuevo(hz: f32) -> *mut Sonido { Box::into_raw(Box::new(Sonido::nuevo(hz))) }
/// # Safety
/// `s` viene de `cs_nuevo` y no se vuelve a usar.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cs_fin(s: *mut Sonido) {
    if !s.is_null() {
        // SEGURIDAD: ver arriba.
        drop(unsafe { Box::from_raw(s) });
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn cs_ahora(s: S<'_>) -> f64 { s.ahora() }
#[unsafe(no_mangle)]
pub extern "C" fn cs_nodo(s: S<'_>, k: u32, x: f32) -> u32 { s.nodo(k, x) }
#[unsafe(no_mangle)]
pub extern "C" fn cs_une(s: S<'_>, a: u32, sale: c_int, b: u32, entra: c_int, p: c_int) { s.une(a, sale as u8, b, entra as u8, p) }
#[unsafe(no_mangle)]
pub extern "C" fn cs_separa(s: S<'_>, a: u32, b: c_int, p: c_int) { s.separa(a, b, p) }
/// # Safety
/// `c` son `n` números.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cs_param(s: S<'_>, i: u32, p: u32, op: u32, v: f32, t: f64, x: f32, c: *const f32, n: usize) {
    // SEGURIDAD: ver arriba.
    s.param(i, p, op, v, t, x, unsafe { fs(c, n) })
}
#[unsafe(no_mangle)]
pub extern "C" fn cs_valor(s: S<'_>, i: u32, p: u32) -> f32 { s.valor(i, p) }
#[unsafe(no_mangle)]
pub extern "C" fn cs_ajusta(s: S<'_>, i: u32, que: u32, x: f64) { s.ajusta(i, que, x) }
/// # Safety
/// `d` son `n` números.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cs_datos(s: S<'_>, i: u32, canal: u32, d: *const f32, n: usize, hz: f32) {
    // SEGURIDAD: ver arriba.
    s.datos(i, canal, unsafe { fs(d, n) }, hz)
}
#[unsafe(no_mangle)]
pub extern "C" fn cs_empieza(s: S<'_>, i: u32, t: f64, desde: f64, dura: f64) { s.empieza(i, t, desde, dura) }
#[unsafe(no_mangle)]
pub extern "C" fn cs_para(s: S<'_>, i: u32, t: f64) { s.para(i, t) }
#[unsafe(no_mangle)]
pub extern "C" fn cs_olvida(s: S<'_>, i: u32) { s.olvida(i) }
/// # Safety
/// `o` admite `n` pares de números.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cs_saca(s: S<'_>, i: u32, o: *mut f32, n: usize) -> usize {
    // SEGURIDAD: ver arriba.
    s.saca(i, unsafe { core::slice::from_raw_parts_mut(o, n * 2) })
}
/// # Safety
/// `d` son `n` × `canales` números.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cs_mete(s: S<'_>, i: u32, d: *const f32, n: usize, canales: usize) {
    // SEGURIDAD: ver arriba.
    s.mete(i, unsafe { fs(d, n * canales) }, canales)
}
#[unsafe(no_mangle)]
pub extern "C" fn cs_pendiente(s: S<'_>, i: u32) -> usize { s.pendiente(i) }
/// # Safety
/// `o` admite `n` números.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cs_analiza(s: S<'_>, i: u32, que: u32, o: *mut f32, n: usize) {
    // SEGURIDAD: ver arriba.
    s.analiza(i, que, unsafe { core::slice::from_raw_parts_mut(o, n) })
}
/// # Safety
/// `o` admite `n` × 256 números.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cs_pinta(s: S<'_>, o: *mut f32, n: usize) {
    // SEGURIDAD: ver arriba.
    s.pinta(unsafe { core::slice::from_raw_parts_mut(o, n * 256) })
}
/// Un nodo que ha acabado de sonar desde la última vez; -1 si no hay más.
#[unsafe(no_mangle)]
pub extern "C" fn cs_acabado(s: S<'_>) -> c_int { if s.acabados.is_empty() { -1 } else { s.acabados.remove(0) as c_int } }
#[unsafe(no_mangle)]
pub extern "C" fn cs_respuesta(clase: u32, p: &[f32; 4], hz: f32, f: f32, fase: &mut f32) -> f32 {
    let r = ru_corola::sonido::respuesta(clase, *p, hz, f);
    *fase = r.1;
    r.0
}

// ---- imágenes y compresión ----
type Pide = extern "C" fn(usize) -> *mut c_void;
/// Pasa unos bytes a memoria pedida con `pide` (el malloc del programa).
fn a_c(b: &[u8], pide: Pide, n: &mut usize) -> *mut u8 {
    let p = pide(b.len().max(1)).cast::<u8>();
    if p.is_null() {
        return p;
    }
    // SEGURIDAD: `pide` acaba de dar ese sitio.
    unsafe { core::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()) };
    *n = b.len();
    p
}
/// Una imagen PNG, GIF o ICO en puntos 0xAARRGGBB (nulo si no se entiende).
/// # Safety
/// `b` son `n` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_foto(b: *const u8, n: usize, w: &mut c_int, h: &mut c_int, pide: Pide) -> *mut u8 {
    // SEGURIDAD: ver arriba.
    let Some((a, l, px)) = ru_corola::foto::lee(unsafe { core::slice::from_raw_parts(b, n) }) else { return core::ptr::null_mut() };
    (*w, *h) = (a as c_int, l as c_int);
    // SEGURIDAD: los mismos puntos, vistos como bytes.
    a_c(unsafe { core::slice::from_raw_parts(px.as_ptr().cast(), px.len() * 4) }, pide, &mut 0)
}
/// # Safety
/// `px` son `w`·`h` puntos.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_png(px: *const u32, w: c_int, h: c_int, n: &mut usize, pide: Pide) -> *mut u8 {
    // SEGURIDAD: ver arriba.
    a_c(&ru_corola::foto::hace_png(w as usize, h as usize, unsafe { core::slice::from_raw_parts(px, w as usize * h as usize) }), pide, n)
}
/// Comprime (`si`) o descomprime; `que`: 0 deflate, 1 zlib, 2 gzip. Nulo si no se puede.
/// # Safety
/// `b` son `m` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_encoge(b: *const u8, m: usize, si: c_int, que: c_int, n: &mut usize, pide: Pide) -> *mut u8 {
    // SEGURIDAD: ver arriba.
    let b = unsafe { core::slice::from_raw_parts(b, m) };
    let v = if si != 0 { Some(ru_corola::foto::encoge(b, que as u8)) } else { ru_corola::foto::infla(b, 0, que as u8) };
    v.map_or(core::ptr::null_mut(), |v| a_c(&v, pide, n))
}
/// El GPS que haya enchufado: 1 posición nueva en `o` (latitud, longitud, precisión, altura, rumbo, velocidad; lo que no se sabe, en NaN), 0 nada
/// nuevo, -1 no hay ninguno. Con `ahora` 0, lo suelta.
#[cfg(not(anfitrion))]
#[unsafe(no_mangle)]
pub extern "C" fn co_lugar(ahora: u64, o: &mut [f64; 6]) -> c_int {
    use core::cell::UnsafeCell;
    use ru_programa::{gps::Fijo, serie::Localizador};
    struct Solo(UnsafeCell<Localizador>);
    // SEGURIDAD: solo se usa desde el hilo principal del programa.
    unsafe impl Sync for Solo {}
    static L: Solo = Solo(UnsafeCell::new(Localizador::nuevo()));
    // SEGURIDAD: igual.
    let l = unsafe { &mut *L.0.get() };
    if ahora == 0 {
        l.deja();
        return 0;
    }
    let nueva = l.paso(ahora);
    let e = &l.gps.estado;
    if nueva && e.fijo != Fijo::No {
        let n = |v: Option<f32>| v.map_or(f64::NAN, f64::from);
        *o = [e.lat, e.lon, e.error().map_or(50.0, f64::from), n(e.altura), n(e.rumbo), n(e.velocidad)];
        return 1;
    }
    if l.hay_puertos { 0 } else { -1 }
}
/// El instalador: mira una app (`que` 0) o una librería ya bajada (1 hoja de estilos, 2 guion; `base` es su dirección, o vacía si es de la
/// carpeta) y lo devuelve en líneas: `T` título, `C` color, `I` icono, `P` lo que pide, `N` lo que no va, `F` lo de Internet, `J` lo de su carpeta.
/// # Safety
/// `s` son `n` bytes y `base` acaba en cero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_mira(s: *const u8, n: usize, que: c_int, base: *const c_char, pide: Pide) -> *mut u8 {
    use core::fmt::Write;
    // SEGURIDAD: ver arriba.
    let (t, b) = unsafe { (String::from_utf8_lossy(core::slice::from_raw_parts(s, n)), core::ffi::CStr::from_ptr(base).to_str().unwrap_or("")) };
    let a = if que == 0 { ru_corola::instala::analiza(&t) } else { ru_corola::instala::dentro(&t, que == 1, b) };
    let mut o = String::new();
    let _ = write!(o, "T{}\nP{}\nN{}\n", a.titulo, a.pide, a.falta);
    if let Some(c) = a.color {
        let _ = writeln!(o, "C{c}");
    }
    for (l, v) in [('F', &a.fuera), ('J', &a.cerca)] {
        for u in v.iter().filter(|u| !u.contains('\n')) {
            let _ = writeln!(o, "{l}{u}");
        }
    }
    if !a.icono.is_empty() {
        let _ = write!(o, "I{}", a.icono);
    }
    o.push('\0');
    a_c(o.as_bytes(), pide, &mut 0)
}
/// Une una dirección relativa con otra; deja el resultado en `o` (`cap` bytes, acabado en cero). 0 si no cabe.
/// # Safety
/// Los dos textos acaban en cero y `o` tiene `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn co_une(base: *const c_char, s: *const c_char, o: *mut u8, cap: usize) -> c_int {
    // SEGURIDAD: ver arriba.
    let (b, s) = unsafe { (core::ffi::CStr::from_ptr(base).to_str().unwrap_or(""), core::ffi::CStr::from_ptr(s).to_str().unwrap_or("")) };
    let r = ru_corola::instala::une(b, s);
    if r.len() >= cap {
        return 0;
    }
    // SEGURIDAD: cabe con su cero.
    unsafe { core::ptr::copy_nonoverlapping(r.as_ptr(), o, r.len()); *o.add(r.len()) = 0 };
    1
}
