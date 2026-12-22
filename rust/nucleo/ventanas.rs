//! Une el gestor de ventanas (`rust/ventanas`) con el núcleo: la pantalla, la memoria de las ventanas, las tareas y las
//! llamadas de los programas. Sustituye a `kernel/wm.c`.
use crate::c::{self, Proceso, Tarea};
use crate::cerrojo::Turno;
use crate::{entrada, memoria, procesos, registro, tareas};
use core::ffi::{c_char, c_void, CStr};
use core::ptr::{null_mut, NonNull};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, Ordering::Relaxed};
use ru_ventanas::{Evento, Gestor, Info, Medio, Pedido, Pincel, Tema, Zona, NO_VALE, SIN_MEMORIA, SIN_PERMISO};

#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static scr_w: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static scr_h: AtomicU32 = AtomicU32::new(0);

static LISTO: AtomicBool = AtomicBool::new(false);
/// Brillo por software, de 0 (negro) a 256.
static LUZ: AtomicI32 = AtomicI32::new(256);
static TODO_SUCIO: AtomicBool = AtomicBool::new(false);

/// La memoria donde dibuja un programa. La ven él (en su espacio) y el núcleo.
struct Lienzo { px: *mut u32, puntos: usize, fisica: u64, paginas: u64 }

struct Nucleo;
impl Medio for Nucleo {
    type Duenio = *mut Tarea;
    type Lienzo = Lienzo;
    fn evento(&mut self, a: *mut Tarea, e: &Evento) {
        // SEGURIDAD: las ventanas de una tarea se cierran (`wm_proc_gone`) antes de que la tarea desaparezca.
        unsafe { procesos::ev_push(a, e) }
    }
    fn ahora(&self) -> u64 { entrada::ahora() }
    fn luces(&mut self, l: u8) { entrada::luces(l) }
    fn letra(&mut self, tecla: u8, modos: u32) -> u32 { entrada::letra(tecla, modos) }
    fn fila(&self, l: &Lienzo, desde: usize, a: &mut [u32]) {
        assert!(desde.checked_add(a.len()).is_some_and(|n| n <= l.puntos));
        // SEGURIDAD: comprobado que está dentro del lienzo. El programa puede estar dibujando a la vez: como mucho, se ve un
        // trozo a medio pintar, que se arregla en el siguiente dibujo.
        unsafe { core::ptr::copy_nonoverlapping(l.px.add(desde), a.as_mut_ptr(), a.len()) }
    }
    fn punto(&self, l: &Lienzo, i: usize) -> u32 {
        assert!(i < l.puntos);
        // SEGURIDAD: comprobado que está dentro del lienzo.
        unsafe { l.px.add(i).read_volatile() }
    }
    fn termina(&mut self, a: *mut Tarea, pid: i32) {
        // SEGURIDAD: la tarea tiene ventanas, así que existe, y su proceso también.
        let n = unsafe { (*(*a).proceso).nombre };
        let n = CStr::from_bytes_until_nul(&n).ok().and_then(|n| n.to_str().ok()).unwrap_or("?");
        registro!("wm: {n} no responde; se cierra a la fuerza");
        procesos::proc_kill(pid);
    }
}

impl Lienzo {
    fn nuevo(an: i32, al: i32) -> Option<Lienzo> {
        let puntos = usize::try_from(an).ok()?.checked_mul(usize::try_from(al).ok()?)?;
        let paginas = (puntos as u64 * 4).div_ceil(c::PAGINA);
        if puntos == 0 || paginas * c::PAGINA > c::LIENZO_PASO {
            return None;
        }
        let fisica = memoria::pmm_alloc_contig(paginas, 0);   // 0: no hay
        if fisica == 0 {
            return None;
        }
        let px = (fisica + c::DMAP) as *mut u32;
        // SEGURIDAD: esas páginas son nuestras y están en el mapa directo del núcleo. Empiezan en blanco.
        unsafe { px.cast::<u8>().write_bytes(0xFF, (paginas * c::PAGINA) as usize) };
        Some(Lienzo { px, puntos, fisica, paginas })
    }
    /// Lo pone a la vista del programa, en el sitio que le toca a su ventana.
    fn ensena(&self, p: &Proceso, i: usize) -> bool {
        let va = direccion(i);
        for k in 0..self.paginas {
            // SEGURIDAD: esa zona del espacio del programa es solo para los lienzos, uno por ventana.
            if unsafe { memoria::vm_map(p.cr3, va + k * c::PAGINA, self.fisica + k * c::PAGINA, c::PTE_U | c::PTE_W | c::PTE_AJENA) } != 0 {
                self.esconde(p, i);
                return false;
            }
        }
        true
    }
    fn esconde(&self, p: &Proceso, i: usize) {
        for k in 0..self.paginas {
            // SEGURIDAD: quita lo que puso `ensena` (si no estaba, no hace nada).
            unsafe { memoria::vm_unmap(p.cr3, direccion(i) + k * c::PAGINA) };
        }
    }
    fn libera(self) {
        // SEGURIDAD: las pidió `nuevo`, y con `self` se va la última referencia.
        unsafe { memoria::pmm_free_contig(self.fisica, self.paginas) }
    }
}
/// Dónde ve cada programa el lienzo de su ventana `i`.
fn direccion(i: usize) -> u64 { c::LIENZOS + i as u64 * c::LIENZO_PASO }

/// La memoria de vídeo.
struct Video { mem: NonNull<u8>, paso: usize, bpp: u32, rgb: bool }
impl Video {
    /// Copia la zona `z` de la imagen a la pantalla, con el brillo que toque.
    fn vuelca(&self, px: &[u32], z: Zona) {
        let (an, al) = (scr_w.load(Relaxed) as usize, scr_h.load(Relaxed) as usize);
        let (x0, x1, luz) = (z.x0.max(0) as usize, (z.x1.max(0) as usize).min(an), LUZ.load(Relaxed) as u32);
        if x0 >= x1 {
            return;
        }
        for y in z.y0.max(0) as usize..(z.y1.max(0) as usize).min(al) {
            let fila = &px[y * an + x0..y * an + x1];
            if luz >= 256 && self.bpp == 32 && !self.rgb {
                self.escribe(x0, y, fila);
                continue;
            }
            let mut t = [0u32; 256];
            for (k, trozo) in fila.chunks(t.len()).enumerate() {
                for (o, v) in t.iter_mut().zip(trozo) {
                    let v = if luz < 256 { ((v & 0xFF00FF) * luz >> 8 & 0xFF00FF) | ((v & 0xFF00) * luz >> 8 & 0xFF00) } else { *v };
                    *o = if self.rgb && self.bpp == 32 { (v & 0xFF00) | (v >> 16 & 0xFF) | (v & 0xFF) << 16 } else { v };
                }
                self.escribe(x0 + k * t.len(), y, &t[..trozo.len()]);
            }
        }
    }
    /// Escribe una fila que ya se sabe que cabe en la pantalla.
    fn escribe(&self, x: usize, y: usize, v: &[u32]) {
        let bytes = self.bpp as usize / 8;
        // SEGURIDAD: `x + v.len()` no pasa del ancho ni `y` del alto, y `mem` abarca `paso * alto` bytes.
        unsafe {
            let o = self.mem.as_ptr().add(y * self.paso + x * bytes);
            if bytes == 4 {
                core::ptr::copy_nonoverlapping(v.as_ptr().cast::<u8>(), o, v.len() * 4);
            } else {
                for (i, v) in v.iter().enumerate() {
                    let b = v.to_le_bytes();
                    for (j, b) in b[..3].iter().enumerate() {
                        o.add(i * 3 + j).write_volatile(*b);
                    }
                }
            }
        }
    }
}

struct Pantalla {
    g: Gestor<Nucleo>,
    /// la imagen compuesta, antes de ir a la memoria de vídeo
    px: &'static mut [u32],
    v: Option<Video>,
}
impl Pantalla {
    fn dibuja(&mut self) {
        if let (Some(z), Some(v)) = (self.g.compon(self.px), &self.v) {
            v.vuelca(self.px, z);
        }
    }
}
static W: Turno<Pantalla> = Turno::nuevo(Pantalla { g: Gestor::nuevo(Nucleo), px: &mut [], v: None });

/// Para el aviso de error fatal, que no puede esperar a ningún cerrojo.
static PANICO_PX: AtomicPtr<u32> = AtomicPtr::new(null_mut());
static PANICO_FB: AtomicPtr<u8> = AtomicPtr::new(null_mut());

extern "C" fn hilo(_: *mut c_void) {
    entrada::wm_task.store(tareas::tarea(), Relaxed); // la entrada la despierta cuando llega algo
    loop {
        let repite = {
            let mut w = W.coge();
            if TODO_SUCIO.swap(false, Relaxed) {
                w.g.ensucia_todo();
            }
            let mut fuera = false;
            while let Some(e) = entrada::saca() {
                match e.clase {
                    1 => w.g.tecla(e.a as u8, e.b != 0),
                    2 => w.g.raton_mueve(e.a, e.b, e.c as u32, e.d),
                    3 => w.g.raton(e.a, e.b, e.c as u32, e.d),
                    4 => w.g.mando(e.a as u32, e.b, e.c, e.d as u32),
                    5 => fuera |= !w.g.dedo(e.a, e.b, e.c as u32, e.d as u32, entrada::dedo_de()),
                    6 => w.g.desliza(e.a, e.b, e.c != 0),
                    7 => w.g.zoom(e.a),
                    _ => {}
                }
            }
            let repite = w.g.pulso();
            w.dibuja();
            drop(w);
            if fuera {
                entrada::dedo_fuera();
            }
            repite
        };
        tareas::task_block(if repite { 8 } else { 12 });
    }
}

/// El proceso que está haciendo la llamada.
fn proceso() -> &'static Proceso {
    // SEGURIDAD: solo se usa dentro de una llamada de un programa: su tarea tiene proceso, y sigue ahí hasta que la llamada acabe.
    unsafe { &*(*tareas::tarea()).proceso }
}
/// Copia un texto del núcleo en C.
///
/// # Safety
/// `t` tiene que ser un texto terminado en cero.
unsafe fn texto<'a>(t: *const c_char) -> &'a [u8] {
    // SEGURIDAD: lo asegura quien llama.
    unsafe { CStr::from_ptr(t) }.to_bytes()
}

// -------------------------------------------------------------------- lo que llama el núcleo en C
#[unsafe(no_mangle)]
extern "C" fn wm_ready() -> i32 { LISTO.load(Relaxed) as i32 }

#[unsafe(no_mangle)]
extern "C" fn wm_init() {
    // SEGURIDAD: datos del cargador; se leen en el arranque, sin otras tareas.
    let sin_pantalla = unsafe { c::bi.fb == 0 || c::bi.fb_an == 0 };
    if sin_pantalla {
        registro!("wm: sin framebuffer");
        return;
    }
    // SEGURIDAD: ajusta el modo de vídeo al panel y deja las medidas en `bi`. Después se leen ya definitivas.
    let (fb, an, al, paso, bpp, rgb) = unsafe {
        c::fb_fit_panel();
        (c::bi.fb, c::bi.fb_an, c::bi.fb_al, c::bi.fb_paso, c::bi.fb_bpp, c::bi.fb_rgb != 0)
    };
    let puntos = an as usize * al as usize;
    // la zona de vídeo que dio el cargador, y memoria nueva para la imagen
    let (mem, px) = (memoria::ioremap_wc(fb, paso as u64 * al as u64).cast::<u8>(), memoria::kmalloc(puntos * 4).cast::<u32>());
    let (Some(mem), false) = (NonNull::new(mem), px.is_null()) else {
        registro!("wm: sin memoria");
        return;
    };
    if an == 0 || al == 0 || an > 8192 || al > 8192 || !matches!(bpp, 24 | 32) || (paso as usize) < an as usize * (bpp as usize / 8) {
        registro!("wm: modo de pantalla no admitido: {an}x{al} {bpp}bpp paso {paso}");
        return;
    }
    // SEGURIDAD: `px` son `puntos` enteros recién pedidos y no los tiene nadie más.
    let px = unsafe {
        px.write_bytes(0, puntos);
        core::slice::from_raw_parts_mut(px, puntos)
    };
    PANICO_PX.store(px.as_mut_ptr(), Relaxed);
    PANICO_FB.store(mem.as_ptr(), Relaxed);
    scr_w.store(an, Relaxed);
    scr_h.store(al, Relaxed);
    let mut w = W.coge();
    w.px = px;
    w.v = Some(Video { mem, paso: paso as usize, bpp, rgb });
    w.g.pantalla(an as i32, al as i32);
    drop(w);
    registro!("wm: {an}x{al} {bpp}bpp pitch={paso} rgb={} (ventanas en Rust)", rgb as u8);
    LISTO.store(true, Relaxed);
    // SEGURIDAD: la tarea del gestor, que no termina nunca.
    unsafe { tareas::kthread(c"wm".as_ptr(), hilo, null_mut()) };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn wm_create(p: *const Pedido, titulo: *const c_char) -> i32 {
    // SEGURIDAD: `syscall.c` los copia antes a memoria del núcleo.
    let (p, titulo) = unsafe { (*p, texto(titulo)) };
    let yo = proceso();
    if !LISTO.load(Relaxed) || p.an < 1 || p.al < 1 {
        return NO_VALE;
    }
    if p.flags & ru_ventanas::F_BLOQUEO != 0 && yo.pid != 1 {
        return SIN_PERMISO;
    }
    let mut w = W.coge();
    let Some(i) = w.g.hueco() else { return SIN_MEMORIA };
    let (an, al) = w.g.medida(&p);
    let Some(l) = Lienzo::nuevo(an, al) else { return SIN_MEMORIA };
    if !l.ensena(yo, i) {
        l.libera();
        return SIN_MEMORIA;
    }
    w.g.abre(i, &p, titulo, l, tareas::tarea(), yo.pid);
    i as i32 + 1
}

fn cierra(w: &mut Pantalla, i: usize, p: &Proceso) {
    if let Some(l) = w.g.cierra(i) {
        l.esconde(p, i);
        l.libera();
    }
}
#[unsafe(no_mangle)]
extern "C" fn wm_destroy(id: i32) -> i32 {
    let (yo, mut w) = (proceso(), W.coge());
    let Some(i) = w.g.es_de(id, yo.pid) else { return NO_VALE };
    cierra(&mut w, i, yo);
    0
}
/// Un programa ha terminado: se cierran sus ventanas.
#[unsafe(no_mangle)]
unsafe extern "C" fn wm_proc_gone(p: *const Proceso) {
    if !LISTO.load(Relaxed) {
        return;
    }
    // SEGURIDAD: lo llama `proc_exit` con su propio proceso, que todavía existe.
    let (p, mut w) = (unsafe { &*p }, W.coge());
    while let Some(i) = w.g.alguna_de(p.pid) {
        cierra(&mut w, i, p);
    }
}
#[unsafe(no_mangle)]
extern "C" fn wm_resize(id: i32, an: i32, al: i32) -> i32 {
    let (yo, mut w) = (proceso(), W.coge());
    let Some(i) = w.g.es_de(id, yo.pid).filter(|_| an > 0 && al > 0) else { return NO_VALE };
    let (an, al) = w.g.tope(an, al);
    let Some(l) = Lienzo::nuevo(an, al) else { return SIN_MEMORIA };
    // el viejo se quita antes de poner el nuevo, que va en el mismo sitio; las dos cosas, sin soltar el turno
    let (fisica, paginas) = (l.fisica, l.paginas);
    if let Some(viejo) = w.g.cambia_lienzo(i, an, al, l) {
        viejo.esconde(yo, i);
        viejo.libera();
    }
    let nuevo = Lienzo { px: null_mut(), puntos: 0, fisica, paginas };
    if !nuevo.ensena(yo, i) {
        registro!("wm: sin memoria para el mapa de la ventana {id}");
        return SIN_MEMORIA;
    }
    0
}
#[unsafe(no_mangle)]
extern "C" fn wm_present(id: i32, x: i32, y: i32, an: i32, al: i32) -> i32 {
    {
        let mut w = W.coge();
        let Some(i) = w.g.es_de(id, proceso().pid) else { return NO_VALE };
        w.g.presenta(i, x, y, an, al);
    }
    let t = entrada::wm_task.load(Relaxed);
    if !t.is_null() {
        // SEGURIDAD: la tarea del gestor no termina nunca.
        unsafe { tareas::task_wake(t) };
    }
    0
}
fn con_direccion(i: Info) -> Info { Info { lienzo: direccion(i.id as usize - 1), ..i } }
#[unsafe(no_mangle)]
unsafe extern "C" fn wm_info(id: i32, o: *mut Info) -> i32 {
    let Some(i) = W.coge().g.info(id) else { return NO_VALE };
    // SEGURIDAD: `syscall.c` ha comprobado que ahí cabe una ficha.
    unsafe { o.write_unaligned(con_direccion(i)) };
    0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn wm_list(o: *mut Info, max: i32) -> i32 {
    let (mut n, w) = (0, W.coge());
    for i in w.g.lista().take(max.max(0) as usize) {
        // SEGURIDAD: `syscall.c` ha comprobado que ahí caben `max` fichas.
        unsafe { o.add(n).write_unaligned(con_direccion(i)) };
        n += 1;
    }
    n as i32
}
#[unsafe(no_mangle)]
unsafe extern "C" fn wm_set_title(id: i32, t: *const c_char) -> i32 {
    // SEGURIDAD: `syscall.c` lo copia antes a memoria del núcleo.
    let (t, mut w) = (unsafe { texto(t) }, W.coge());
    let Some(i) = w.g.es_de(id, proceso().pid) else { return NO_VALE };
    w.g.pon_titulo(i, t);
    0
}
#[unsafe(no_mangle)]
extern "C" fn wm_op(id: i32, op: i32, a: i64, b: i64) -> i32 { W.coge().g.orden_de(id, op, a, b, proceso().pid) }

#[unsafe(no_mangle)]
unsafe extern "C" fn wm_theme_get(o: *mut Tema) {
    let t = *W.coge().g.tema();
    // SEGURIDAD: `syscall.c` ha comprobado que ahí cabe un tema.
    unsafe { o.write_unaligned(t) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn wm_theme_set(t: *const Tema) {
    // SEGURIDAD: `syscall.c` ha comprobado que ahí hay un tema.
    let t = unsafe { t.read_unaligned() };
    W.coge().g.pon_tema(&t);
}
/// Escritorio remoto: dónde está el puntero y qué forma tiene.
#[unsafe(no_mangle)]
unsafe extern "C" fn wm_cursor(o: *mut i32) {
    let (x, y, f) = W.coge().g.puntero();
    // SEGURIDAD: `syscall.c` ha comprobado que ahí caben tres enteros.
    unsafe { o.cast::<[i32; 3]>().write_unaligned([x, y, f]) }
}
/// Captura de pantalla: la imagen ya está compuesta, solo se le quita el puntero.
#[unsafe(no_mangle)]
unsafe extern "C" fn wm_capture(o: *mut u32, max: u64) -> i32 {
    let mut w = W.coge();
    let w = &mut *w;
    if w.px.is_empty() || w.px.len() as u64 > max {
        return NO_VALE;
    }
    w.g.esconde_puntero(true);
    let a = w.g.compon(w.px);
    // SEGURIDAD: `syscall.c` ha comprobado que ahí caben `max` puntos.
    unsafe { core::ptr::copy_nonoverlapping(w.px.as_ptr(), o, w.px.len()) };
    w.g.esconde_puntero(false);
    let b = w.g.compon(w.px);
    if let Some(v) = &w.v {
        // a la pantalla va ya con el puntero otra vez: así no parpadea
        [a, b].into_iter().flatten().for_each(|z| v.vuelca(w.px, z));
    }
    (scr_w.load(Relaxed) << 16 | scr_h.load(Relaxed)) as i32
}

fn pon_luz(l: i32) {
    if LUZ.swap(l, Relaxed) != l {
        TODO_SUCIO.store(true, Relaxed);
    }
}
#[unsafe(no_mangle)]
extern "C" fn wm_blank(si: i32) { pon_luz(if si != 0 { 0 } else { 256 }) }
#[unsafe(no_mangle)]
extern "C" fn wm_set_dim(p: i32) { pon_luz(if p >= 100 { 256 } else { 40 + p.max(0) * 216 / 100 }) }

/// Error fatal: un aviso rojo arriba. El sistema se para después, así que no espera a nadie.
#[unsafe(no_mangle)]
unsafe extern "C" fn fb_early_panic(m: *const c_char) {
    const ALTO: usize = 60;
    let (px, fb, an) = (PANICO_PX.load(Relaxed), PANICO_FB.load(Relaxed), scr_w.load(Relaxed) as usize);
    let Some(mem) = NonNull::new(fb) else { return };
    if px.is_null() || an == 0 || (scr_h.load(Relaxed) as usize) < ALTO {
        return;
    }
    // SEGURIDAD: con las interrupciones cortadas y el sistema parándose, nadie más vuelve a usar la imagen; y el texto y los datos
    // del cargador siguen ahí.
    let (px, m, v) = unsafe {
        (core::slice::from_raw_parts_mut(px, an * ALTO), texto(m), Video { mem, paso: c::bi.fb_paso as usize, bpp: c::bi.fb_bpp, rgb: c::bi.fb_rgb != 0 })
    };
    let z = Zona::de(0, 0, an as i32, ALTO as i32);
    let mut p = Pincel::nuevo(px, an as i32, z);
    p.rect(0, 0, an as i32, ALTO as i32, 0x8B0000);
    p.texto(10, 8, "Ru Flux: error fatal del núcleo / fatal kernel error", 0xFFFFFF, an as i32 - 20, 1);
    p.texto(10, 30, core::str::from_utf8(m).unwrap_or("?"), 0xFFFFFF, an as i32 - 20, 1);
    LUZ.store(256, Relaxed);
    v.vuelca(px, z);
}
