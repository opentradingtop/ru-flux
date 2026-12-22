//! La memoria: páginas físicas, `kmalloc` y las tablas que dicen qué ve cada programa. Sustituye a `kernel/mm.c` y
//! `kernel/kmem.c`. El reparto de páginas es `ru_memoria`.
use crate::c::{self, bi, DMAP, PAGINA, PTE_AJENA, PTE_P, PTE_PCD, PTE_PWT, PTE_SITIO, PTE_U, PTE_W, PTE_2M};
use crate::cerrojo::Cerrojo;
use crate::{nucleos, registro};
use core::arch::asm;
use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use ru_memoria::{clase, medida, palabras, Paginas, CLASES};

const IO: u64 = 0xFFFF_C000_0000_0000;
const NUCLEO: u64 = 0xFFFF_FFFF_8000_0000;
const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;

/// La tabla de páginas del núcleo. Su mitad alta es la misma en todos los programas.
#[unsafe(no_mangle)]
pub static kernel_cr3: AtomicU64 = AtomicU64::new(0);
/// Número de páginas que abarca el reparto (lo usa Polen para contar cuántos comparten cada una).
#[unsafe(no_mangle)]
static pmm_max_pfn: AtomicU64 = AtomicU64::new(0);
static TOTAL: AtomicU64 = AtomicU64::new(0);

struct Memoria { paginas: Option<Paginas<'static>>, trozos: [*mut Cabeza; CLASES], io: u64 }
// SEGURIDAD: los punteros son a memoria del núcleo, que no es de ningún hilo en concreto.
unsafe impl Send for Memoria {}
static MEM: Cerrojo<Memoria> = Cerrojo::nuevo(Memoria { paginas: None, trozos: [null_mut(); CLASES], io: IO });

/// Dónde ve el núcleo una dirección física.
pub fn vista<T>(fisica: u64) -> *mut T { (fisica + DMAP) as *mut T }
fn redondea(a: u64) -> u64 { a.next_multiple_of(PAGINA) }

#[unsafe(no_mangle)]
pub extern "C" fn V2P(v: *const c_void) -> u64 {
    match v as u64 {
        // SEGURIDAD: `bi` se rellena al arrancar y ya no cambia.
        a if a >= NUCLEO => a - NUCLEO + unsafe { bi.nucleo },
        a if (DMAP..IO).contains(&a) => a - DMAP,
        a => panic!("V2P: direccion no directa {a:#x}"),
    }
}

// ------------------------------------------------------------------------------------------------ arranque
/// Un tramo del mapa de memoria que da la BIOS o la UEFI. Tipo 1: memoria libre; 3 y 4: tablas ACPI.
#[repr(C)]
#[derive(Clone, Copy)]
struct Tramo { base: u64, largo: u64, tipo: u32, acpi: u32 }
impl Tramo {
    const NADA: Tramo = Tramo { base: 0, largo: 0, tipo: 0, acpi: 0 };
    fn fin(&self) -> u64 { self.base.saturating_add(self.largo) }
    fn legible(&self) -> bool { matches!(self.tipo, 1 | 3 | 4) }
}
const TRAMOS: usize = 512;
static TRAMO: Cerrojo<([Tramo; TRAMOS], usize)> = Cerrojo::nuevo(([Tramo::NADA; TRAMOS], 0));

/// Páginas a cero para las primeras tablas, cuando aún no hay reparto.
struct Tempranas { sigue: u64, fin: u64 }
impl Tempranas {
    /// SEGURIDAD: el tramo es libre y, con las tablas del cargador, cada dirección se ve en su sitio.
    unsafe fn pide(&mut self) -> *mut u64 {
        assert!(self.sigue < self.fin, "sin memoria temprana");
        let p = self.sigue as *mut u64;
        self.sigue += PAGINA;
        unsafe { p.write_bytes(0, 512) };
        p
    }
}

unsafe extern "C" {
    static __kstart: u8;
    static __kend: u8;
}

#[unsafe(no_mangle)]
extern "C" fn mm_init() {
    let mut guarda = TRAMO.coge();
    let (tramos, n) = &mut *guarda;
    // SEGURIDAD: todavía corre un solo procesador, con las tablas del cargador (los primeros 4 GB, cada dirección en su sitio). El
    // cargador dejó en `bi` un mapa de memoria de `tramos` entradas. Los tramos tempranos son memoria libre que nadie más usa.
    unsafe {
        let b = (&raw const bi).read();
        *n = (b.tramos as usize).min(TRAMOS);
        for (k, t) in tramos[..*n].iter_mut().enumerate() {
            *t = (b.mapa as *const Tramo).add(k).read_unaligned();
        }
        let tramos = &tramos[..*n];
        let mide = &raw const __kend as u64 - &raw const __kstart as u64;
        let r = |a: u64, largo: u64| if largo == 0 { (0, 0) } else { (a & !(PAGINA - 1), redondea(a + largo)) };
        let guardadas = [(0, MB), r(b.nucleo, mide + if b.modo == 2 { 16 * MB } else { 0 }), r(b.initrd, b.initrd_n), r(b.arena, b.arena_n)];
        let choca = |a: u64, z: u64| guardadas.iter().find(|g| a < g.1 && z > g.0);

        let total: u64 = tramos.iter().filter(|t| t.tipo == 1).map(|t| t.largo).sum();
        let ram = tramos.iter().filter(|t| t.tipo == 1).map(Tramo::fin).max().unwrap_or(0);
        let tope = tramos.iter().filter(|t| t.legible()).map(Tramo::fin).max().unwrap_or(0).clamp(4 * GB, 512 * GB);
        let paginas = ram.min(tope) / PAGINA;
        let mapa_n = (palabras(paginas as usize) as u64 * 8).div_ceil(PAGINA);
        let hace_falta = (mapa_n + tope / GB + 64 + 16) * PAGINA;

        // hueco libre por debajo de 4 GB: ahí lo ven las tablas del cargador
        let hueco = tramos.iter().filter(|t| t.tipo == 1).find_map(|t| {
            let (mut a, fin) = (redondea(t.base.max(MB)), t.fin().min(4 * GB));
            while a + hace_falta <= fin {
                match choca(a, a + hace_falta) { Some(g) => a = g.1, None => return Some(a) }
            }
            None
        });
        let base = hueco.expect("no hay memoria para arrancar");
        let mut temprana = Tempranas { sigue: base + mapa_n * PAGINA, fin: base + hace_falta };

        let [p4, directo, io, alto, nucleo] = core::array::from_fn(|_| temprana.pide());
        p4.add(256).write(directo as u64 | PTE_P | PTE_W);
        p4.add(384).write(io as u64 | PTE_P | PTE_W);
        p4.add(511).write(alto as u64 | PTE_P | PTE_W);
        alto.add(510).write(nucleo as u64 | PTE_P | PTE_W);
        for i in 0..16 {
            nucleo.add(i).write((b.nucleo + i as u64 * 2 * MB) | PTE_P | PTE_W | PTE_2M);
        }
        for g in 0..tope.div_ceil(GB) {
            let pd = temprana.pide();
            directo.add(g as usize).write(pd as u64 | PTE_P | PTE_W);
            for j in 0..512 {
                let a = g * GB + j * 2 * MB;
                if a == 0 || tramos.iter().any(|t| t.legible() && a < t.fin() && a + 2 * MB > t.base) {
                    pd.add(j as usize).write(a | PTE_P | PTE_W | PTE_2M);
                }
            }
        }
        kernel_cr3.store(p4 as u64, Relaxed);
        pon_cr3(p4 as u64);

        // desde aquí, la memoria se ve por el mapa directo
        let mapa = core::slice::from_raw_parts_mut(vista::<u64>(base), (mapa_n * PAGINA / 8) as usize);
        let mut p = Paginas::nuevas(mapa, paginas as usize);
        for t in tramos.iter().filter(|t| t.tipo == 1) {
            let (mut a, fin) = (redondea(t.base), (t.fin() / PAGINA).min(paginas) * PAGINA);
            while a < fin {
                // hasta donde empieza lo siguiente que hay que guardar
                let propias = (base, base + hace_falta);
                let z = guardadas.iter().chain([&propias]).filter(|g| g.1 > a && g.0 < g.1).map(|g| g.0).min().unwrap_or(fin).min(fin);
                if z > a {
                    p.suelta_tramo((a / PAGINA) as usize, (z / PAGINA) as usize);
                    a = z;
                } else {
                    a = guardadas.iter().chain([&propias]).filter(|g| g.0 <= a && g.1 > a).map(|g| g.1).max().unwrap_or(fin);
                }
            }
        }
        registro!("memoria: {} MB en total, {} MB libres (en Rust)", total / MB, p.libres() / 256);
        pmm_max_pfn.store(paginas, Relaxed);
        TOTAL.store(total / PAGINA, Relaxed);
        MEM.coge().paginas = Some(p);
    }
}

/// Una página libre por debajo de 1 MB, donde arrancan los demás procesadores. Ese primer MB no entra en el reparto.
pub fn pagina_baja() -> Option<u64> {
    let g = TRAMO.coge();
    (1..0x90).rev().map(|p| p * PAGINA).find(|a| g.0[..g.1].iter().any(|t| t.tipo == 1 && t.base <= *a && a + PAGINA <= t.fin())
        && !g.0[..g.1].iter().any(|t| t.tipo != 1 && t.base < a + PAGINA && t.fin() > *a))
}

// ------------------------------------------------------------------------------------------------ páginas
fn con_paginas<R>(f: impl FnOnce(&mut Paginas<'static>) -> R) -> Option<R> { MEM.coge().paginas.as_mut().map(f) }

#[unsafe(no_mangle)]
extern "C" fn pmm_free_pages() -> u64 { con_paginas(|p| p.libres() as u64).unwrap_or(0) }
#[unsafe(no_mangle)]
extern "C" fn pmm_total_pages() -> u64 { TOTAL.load(Relaxed) }
/// Una página (su dirección física), o 0.
#[unsafe(no_mangle)]
pub extern "C" fn pmm_alloc() -> u64 {
    nucleos::vacia();
    con_paginas(Paginas::pide).flatten().unwrap_or(0) as u64 * PAGINA
}
/// `n` páginas seguidas por debajo de `limite` (0: sin límite) que empiezan en un múltiplo de `al` páginas, o 0.
#[unsafe(no_mangle)]
pub extern "C" fn pmm_alloc_contig_al(n: u64, limite: u64, al: u64) -> u64 {
    nucleos::vacia();
    let lim = if limite == 0 { usize::MAX } else { (limite / PAGINA) as usize };
    con_paginas(|p| p.pide_seguidas(n as usize, lim, al as usize)).flatten().unwrap_or(0) as u64 * PAGINA
}
#[unsafe(no_mangle)]
pub extern "C" fn pmm_alloc_contig(n: u64, limite: u64) -> u64 { pmm_alloc_contig_al(n, limite, 1) }
#[unsafe(no_mangle)]
/// SEGURIDAD: nadie más usa ya esas páginas.
pub unsafe extern "C" fn pmm_free_contig(a: u64, n: u64) {
    let mal = con_paginas(|p| n as usize - p.suelta_tramo((a / PAGINA) as usize, (a / PAGINA + n) as usize)).unwrap_or(0);
    // no se toca nada, pero es un fallo de quien llama y conviene que quede escrito
    if mal != 0 && a < pmm_max_pfn.load(Relaxed) * PAGINA {
        registro!("memoria: {mal} paginas de {a:#x} ya estaban libres");
    }
}
#[unsafe(no_mangle)]
/// SEGURIDAD: nadie más usa ya esa página.
pub unsafe extern "C" fn pmm_free(a: u64) { unsafe { pmm_free_contig(a, 1) } }

// ------------------------------------------------------------------------------------------------ kmalloc
/// Delante de cada trozo. Mientras está libre, en su sitio va el enlace al siguiente: si se libera dos veces o alguien ha
/// escrito fuera de lo suyo, la marca no cuadra y se para.
#[repr(C)]
struct Cabeza { marca: u64, paginas: u64 }
const MARCA: u64 = 0x5A5A_6D65_6D00_0000;
const GRANDE: u64 = MARCA | 0xFF;

#[unsafe(no_mangle)]
pub extern "C" fn kmalloc(n: usize) -> *mut c_void {
    let Some(t) = n.max(1).checked_add(size_of::<Cabeza>()) else { return null_mut() };
    let cabeza = match clase(t) {
        None => {
            let paginas = t.div_ceil(PAGINA as usize) as u64;
            let p = pmm_alloc_contig(paginas, 0);
            if p == 0 {
                return null_mut();
            }
            let h = vista::<Cabeza>(p);
            // SEGURIDAD: las páginas son nuestras.
            unsafe { h.write(Cabeza { marca: GRANDE, paginas }) };
            h
        }
        Some(c) => {
            let mut m = MEM.coge();
            if m.trozos[c].is_null() {
                // estas páginas solo las ve el núcleo, pero pueden venir de un programa que aún las recuerde
                nucleos::vacia();
                let Some(p) = m.paginas.as_mut().and_then(Paginas::pide) else { return null_mut() };
                let pagina = vista::<u8>(p as u64 * PAGINA);
                for o in (0..PAGINA as usize).step_by(medida(c)) {
                    // SEGURIDAD: la página es nuestra y los trozos no se pisan.
                    unsafe {
                        let t = pagina.add(o).cast::<Cabeza>();
                        t.cast::<*mut Cabeza>().write(m.trozos[c]);
                        m.trozos[c] = t;
                    }
                }
            }
            let h = m.trozos[c];
            // SEGURIDAD: `h` es un trozo libre de la lista, que empieza por el enlace al siguiente.
            unsafe {
                m.trozos[c] = h.cast::<*mut Cabeza>().read();
                h.write(Cabeza { marca: MARCA | c as u64, paginas: 0 });
            }
            h
        }
    };
    // SEGURIDAD: detrás de la cabeza hay sitio para `n` bytes.
    unsafe { cabeza.add(1).cast() }
}
#[unsafe(no_mangle)]
pub extern "C" fn kzalloc(n: usize) -> *mut c_void {
    let p = kmalloc(n);
    if !p.is_null() {
        // SEGURIDAD: `p` tiene sitio para `n` bytes.
        unsafe { p.cast::<u8>().write_bytes(0, n) };
    }
    p
}
#[unsafe(no_mangle)]
/// SEGURIDAD: `v` salió de `kmalloc` y nadie lo usa ya.
pub unsafe extern "C" fn kfree(v: *mut c_void) {
    if v.is_null() {
        return;
    }
    // SEGURIDAD: `v` salió de `kmalloc`, así que delante tiene su cabeza; si no, la marca no cuadra y se para.
    unsafe {
        let h = v.cast::<Cabeza>().sub(1);
        match (*h).marca {
            GRANDE => {
                let paginas = (*h).paginas;
                (*h).marca = 0;
                pmm_free_contig(V2P(h.cast()), paginas);
            }
            m if m & !0xFF == MARCA && ((m & 0xFF) as usize) < CLASES => {
                let c = (m & 0xFF) as usize;
                let mut g = MEM.coge();
                h.cast::<*mut Cabeza>().write(g.trozos[c]);
                g.trozos[c] = h;
            }
            m => panic!("kfree: {v:p} no vale o ya estaba libre (marca {m:#x})"),
        }
    }
}
/// Memoria a cero para los aparatos: seguida y por debajo de 4 GB.
#[unsafe(no_mangle)]
pub extern "C" fn dma_alloc(n: usize) -> *mut c_void {
    let paginas = n.div_ceil(PAGINA as usize) as u64;
    let p = pmm_alloc_contig(paginas, 4 * GB);
    assert!(p != 0, "sin memoria DMA");
    // SEGURIDAD: las páginas son nuestras.
    unsafe { vista::<u8>(p).write_bytes(0, (paginas * PAGINA) as usize) };
    vista(p)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dma_free(v: *mut c_void, n: usize) { unsafe { pmm_free_contig(V2P(v), n.div_ceil(PAGINA as usize) as u64) } }

// ------------------------------------------------------------------------------------------------ tablas de páginas
pub fn cr3() -> u64 {
    let v;
    // SEGURIDAD: solo lee un registro.
    unsafe { asm!("mov {}, cr3", out(reg) v, options(nomem, nostack, preserves_flags)) };
    v
}
/// SEGURIDAD: `v` tiene que ser una tabla de primer nivel con la mitad alta del núcleo.
pub unsafe fn pon_cr3(v: u64) { unsafe { asm!("mov cr3, {}", in(reg) v, options(nostack, preserves_flags)) } }
fn olvida(va: u64) {
    // SEGURIDAD: solo hace que el procesador vuelva a mirar la tabla.
    unsafe { asm!("invlpg [{}]", in(reg) va, options(nostack, preserves_flags)) }
}

/// La página `va` de la tabla `raiz` ya no es la que era: que lo sepan todos los procesadores que la usan.
/// Con las interrupciones cortadas: si entre olvidarlo aquí y apuntar a los demás se cambiara de procesador, se quedaría sin saberlo
/// el nuevo.
fn cambia(raiz: u64, va: u64) {
    let f = crate::cpu::corta();
    if cr3() == raiz { olvida(va) }
    nucleos::ha_cambiado(raiz);
    crate::cpu::repon(f);
}
/// Lo mismo, para Polen. Con `va` 0, todas.
#[unsafe(no_mangle)]
extern "C" fn tlb_cambia(raiz: u64, va: u64) {
    if va != 0 { return cambia(raiz, va) }
    let f = crate::cpu::corta();
    if cr3() == raiz { crate::cpu::olvida_todo() }
    nucleos::ha_cambiado(raiz);
    crate::cpu::repon(f);
}

/// La entrada de la página `va`. Con `crea`, pone las tablas que falten; `fl` dice si son del programa.
/// SEGURIDAD: `raiz` es una tabla de primer nivel viva, y nadie más la está cambiando.
unsafe fn entrada(raiz: u64, va: u64, crea: bool, fl: u64) -> Option<*mut u64> {
    let mut t = vista::<u64>(raiz);
    for sh in [39, 30, 21] {
        // SEGURIDAD: cada nivel tiene 512 entradas, y las presentes llevan a la tabla siguiente.
        unsafe {
            let e = t.add((va >> sh & 511) as usize);
            if e.read() & PTE_P == 0 {
                if !crea {
                    return None;
                }
                let p = pmm_alloc();
                if p == 0 {
                    return None;
                }
                vista::<u64>(p).write_bytes(0, 512);
                e.write(p | PTE_P | PTE_W | fl & PTE_U);
            } else if fl & PTE_U != 0 {
                e.write(e.read() | PTE_U);
            }
            t = vista(e.read() & PTE_SITIO);
        }
    }
    // SEGURIDAD: como arriba.
    Some(unsafe { t.add((va >> 12 & 511) as usize) })
}

/// La entrada de una página, para Polen.
#[unsafe(no_mangle)]
extern "C" fn vm_pte(raiz: u64, va: u64, crea: i32) -> *mut u64 {
    // SEGURIDAD: quien llama responde de `raiz`.
    unsafe { entrada(raiz, va, crea != 0, PTE_U) }.unwrap_or(null_mut())
}
#[unsafe(no_mangle)]
/// SEGURIDAD: `raiz` es la tabla de un programa vivo (o la del núcleo), y la página física se puede enseñar ahí.
pub unsafe extern "C" fn vm_map(raiz: u64, va: u64, fisica: u64, fl: u64) -> i32 {
    // SEGURIDAD: de quien llama.
    unsafe {
        let Some(e) = entrada(raiz, va, true, fl) else { return -1 };
        let habia = e.read() & PTE_P != 0;
        e.write(fisica & PTE_SITIO | fl | PTE_P);
        if habia { cambia(raiz, va) }
    }
    0
}
#[unsafe(no_mangle)]
/// SEGURIDAD: como en `vm_map`.
pub unsafe extern "C" fn vm_unmap(raiz: u64, va: u64) {
    // SEGURIDAD: de quien llama.
    unsafe {
        let Some(e) = entrada(raiz, va, false, 0) else { return };
        if e.read() & PTE_P != 0 {
            e.write(0);
            cambia(raiz, va);
        }
    }
}
/// Dónde está la página `va` (0 si no está) y con qué permisos.
pub fn mira(raiz: u64, va: u64) -> Option<(u64, u64)> {
    // SEGURIDAD: quien llama responde de `raiz`; aquí solo se lee.
    let e = unsafe { entrada(raiz, va, false, 0)?.read() };
    (e & PTE_P != 0).then_some((e & PTE_SITIO, e))
}
#[unsafe(no_mangle)]
extern "C" fn vm_lookup(raiz: u64, va: u64, fl: *mut u64) -> u64 {
    let Some((p, e)) = mira(raiz, va) else { return 0 };
    if !fl.is_null() {
        // SEGURIDAD: quien llama da un sitio donde escribir, o nada.
        unsafe { fl.write(e) };
    }
    p
}
#[unsafe(no_mangle)]
pub extern "C" fn vm_new_space() -> u64 {
    let p = pmm_alloc();
    if p != 0 {
        // SEGURIDAD: la página es nuestra, y la mitad alta de la tabla del núcleo no cambia después de arrancar.
        unsafe {
            let t = vista::<u64>(p);
            t.write_bytes(0, 256);
            t.add(256).copy_from_nonoverlapping(vista::<u64>(kernel_cr3.load(Relaxed)).add(256), 256);
        }
    }
    p
}
/// SEGURIDAD: `tabla` es una tabla de nivel `nivel` que ya no usa ningún procesador.
unsafe fn libera(tabla: u64, nivel: u32) {
    for i in 0..if nivel == 4 { 256 } else { 512 } {
        // SEGURIDAD: las entradas presentes llevan a tablas o a páginas de este mismo programa, salvo las marcadas como ajenas.
        unsafe {
            let e = vista::<u64>(tabla).add(i).read();
            if e & PTE_P == 0 { continue }
            if nivel > 1 { libera(e & PTE_SITIO, nivel - 1) } else if e & PTE_AJENA == 0 { pmm_free(e & PTE_SITIO) }
        }
    }
    // SEGURIDAD: de quien llama.
    unsafe { pmm_free(tabla) };
}
#[unsafe(no_mangle)]
/// SEGURIDAD: ningún procesador usa ya esa tabla.
pub unsafe extern "C" fn vm_free_space(raiz: u64) {
    unsafe { libera(raiz, 4) }
}

fn de_aparato(fisica: u64, n: u64, fl: u64) -> *mut c_void {
    let fuera = fisica & (PAGINA - 1);
    let largo = redondea(n + fuera);
    let va = {
        let mut m = MEM.coge();
        let va = m.io;
        m.io += largo + PAGINA;
        va
    };
    for k in (0..largo).step_by(PAGINA as usize) {
        // SEGURIDAD: es una zona del núcleo que nadie más usa, y registros que pide su controlador.
        let r = unsafe { vm_map(kernel_cr3.load(Relaxed), va + k, (fisica & !(PAGINA - 1)) + k, PTE_W | fl) };
        assert!(r == 0, "ioremap");
        olvida(va + k);
    }
    (va + fuera) as *mut c_void
}
/// Enseña al núcleo los registros de un aparato.
#[unsafe(no_mangle)]
pub extern "C" fn ioremap(fisica: u64, n: u64) -> *mut c_void { de_aparato(fisica, n, PTE_PCD | PTE_PWT) }
/// Igual, pero juntando escrituras: para la memoria de vídeo.
#[unsafe(no_mangle)]
pub extern "C" fn ioremap_wc(fisica: u64, n: u64) -> *mut c_void { de_aparato(fisica, n, PTE_PWT) }

const _: () = assert!(size_of::<Tramo>() == 24 && size_of::<Cabeza>() == 16 && c::PAGINA == 4096);
