//! Los programas: ponerlos en marcha, terminarlos, su memoria y sus avisos. Sustituye a la segunda mitad de `kernel/sched.c`.
use crate::c::{self, InfoProceso, Marco, Proceso, Rango, Tarea, LIENZOS, MUERTA, PAGINA, PILA_FIN, PILA_N, PROGRAMA, PTE_AJENA, PTE_U, PTE_W, SUCESOS, USUARIO_FIN, ZONAS};
use crate::cpu::{corta, repon, ticks};
use crate::memoria::{self, kernel_cr3, kfree, kzalloc, mira, pmm_alloc, pmm_free, vista, vm_free_space, vm_map, vm_new_space, vm_unmap};
use crate::nucleos::{yo, CPUS};
use crate::tareas::{self, apunta, empieza_en, libera, tarea, task_block, task_exit, task_wake, todas};
use crate::registro;
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void, CStr};
use core::ptr::null_mut;
use core::sync::atomic::Ordering::Relaxed;
use ru_ventanas::Evento;

const NO_HAY: i32 = -2;
const SIN_MEMORIA: i32 = -12;
const YA_ESTA: i64 = -17;
const NO_VALE: i32 = -22;
const MOVER: u32 = 3;

pub fn nombre(n: &[u8]) -> &str {
    let n = &n[..n.iter().position(|b| *b == 0).unwrap_or(n.len())];
    core::str::from_utf8(n).unwrap_or("?")
}
/// Copia un texto terminado en cero, cortándolo si no cabe.
pub fn pon_texto(d: &mut [u8], s: &[u8]) {
    let n = s.len().min(d.len() - 1);
    d[..n].copy_from_slice(&s[..n]);
    d[n..].fill(0);
}

const CABEN: usize = 64;
struct Lista { p: [*mut Proceso; CABEN], sigue: i32 }
struct ConCerrojo(UnsafeCell<Lista>);
// SEGURIDAD: solo se llega con `lista`.
unsafe impl Sync for ConCerrojo {}
static LISTA: ConCerrojo = ConCerrojo(UnsafeCell::new(Lista { p: [null_mut(); CABEN], sigue: 1 }));
fn lista<R>(f: impl FnOnce(&mut Lista) -> R) -> R {
    let b = corta();
    debug_assert!(CPUS[yo()].dentro.load(Relaxed));
    // SEGURIDAD: con el cerrojo del núcleo y sin interrupciones; ninguna de las funciones de aquí vuelve a entrar.
    let r = unsafe { f(&mut *LISTA.0.get()) };
    repon(b);
    r
}
impl Lista {
    fn numero(&mut self) -> i32 { self.sigue += 1; self.sigue - 1 }
    fn mete(&mut self, p: *mut Proceso) -> bool {
        let Some(h) = self.p.iter_mut().find(|q| q.is_null()) else { return false };
        *h = p;
        true
    }
}

// ------------------------------------------------------------------------------------------------ empezar
/// SEGURIDAD: `p` está vivo.
unsafe fn hilo(p: *mut Proceso, rip: u64, rsp: u64, rdi: u64) -> *mut Tarea {
    unsafe {
        let t = tareas::nueva(nombre(&(*p).nombre).as_bytes());
        if !t.is_null() {
            (*t).proceso = p;
            let r = ((*t).pila_fin as *mut Marco).sub(1);
            r.write_bytes(0, 1);
            (*r).rip = rip;
            (*r).cs = 0x2B;
            (*r).ss = 0x23;
            (*r).rsp = rsp;
            (*r).banderas = 0x202;
            (*r).rdi = rdi;
            empieza_en(t, r as u64, c::isr_return, 0, 0);
        }
        t
    }
}
/// La cabecera de los programas. `ZUNAPP01` se carga en `PROGRAMA`; `ZUNAPP02` lleva su propia dirección (Néctar vive arriba
/// para dejar libre la parte baja, donde van los .exe de Windows).
struct Cabecera { entrada: u64, mide: u64, base: u64 }
fn cabecera(img: &[u8]) -> Option<Cabecera> {
    let n = |o: usize| Some(u64::from_le_bytes(img.get(o..o + 8)?.try_into().ok()?));
    let base = match img.get(..8)? {
        b"ZUNAPP01" => PROGRAMA,
        b"ZUNAPP02" => n(24)?,
        _ => return None,
    };
    let (entrada, mide, largo) = (n(8)?, n(16)?, img.len() as u64);
    let bien = mide >= largo && mide <= 1 << 30 && base.is_multiple_of(PAGINA) && (0x1_0000..0x8000_0000 - mide).contains(&base) && (base..base + largo).contains(&entrada);
    bien.then_some(Cabecera { entrada, mide, base })
}
/// SEGURIDAD: cadenas terminadas en cero (`args` puede ser nula).
#[unsafe(no_mangle)]
unsafe extern "C" fn proc_spawn(camino: *const c_char, args: *const c_char) -> i32 {
    unsafe {
        let mut n = 0;
        let img = c::vfs_slurp(camino, &mut n);
        if img.is_null() {
            return NO_HAY;
        }
        let camino = CStr::from_ptr(camino).to_bytes();
        let args = if args.is_null() { &[][..] } else { CStr::from_ptr(args).to_bytes() };
        let r = carga(core::slice::from_raw_parts(img, n as usize), camino, args);
        kfree(img.cast());
        match r {
            Ok(pid) => {
                registro!("proceso {pid}: {}", core::str::from_utf8(camino).unwrap_or("?"));
                pid
            }
            Err(e) => e,
        }
    }
}
/// SEGURIDAD: con el cerrojo del núcleo.
unsafe fn carga(img: &[u8], camino: &[u8], args: &[u8]) -> Result<i32, i32> {
    let h = cabecera(img).ok_or(NO_VALE)?;
    if lista(|l| l.p.iter().all(|q| !q.is_null())) {
        return Err(SIN_MEMORIA);
    }
    let p = kzalloc(size_of::<Proceso>()).cast::<Proceso>();
    if p.is_null() {
        return Err(SIN_MEMORIA);
    }
    // SEGURIDAD: `p` es nuevo y, a cero, vale. Hasta `apunta`, no lo conoce nadie más.
    unsafe {
        let cr3 = vm_new_space();
        let falla = move |e| {
            if cr3 != 0 {
                vm_free_space(cr3);
            }
            kfree(p.cast());
            Err(e)
        };
        if cr3 == 0 {
            return falla(SIN_MEMORIA);
        }
        (*p).cr3 = cr3;
        pon_texto(&mut (*p).nombre, camino.rsplit(|b| *b == b'/').next().unwrap_or(camino));
        (*p).fabrica = (camino.strip_prefix(b"/rd/bin/").is_some_and(|r| !r.contains(&b'/'))) as i32;
        if camino == b"/rd/bin/corola" && args.starts_with(b"pagina\t") {
            (*p).fabrica = 2; // una página web, en su jaula
        }
        (*p).padre = pid_actual();
        pon_texto(&mut (*p).args, args);
        let paginas = h.mide.div_ceil(PAGINA);
        for i in 0..paginas {
            let f = pmm_alloc();
            if f == 0 {
                return falla(SIN_MEMORIA);
            }
            let d = vista::<u8>(f);
            d.write_bytes(0, PAGINA as usize);
            let o = (i * PAGINA) as usize;
            if let Some(trozo) = img.get(o..img.len().min(o + PAGINA as usize)) {
                d.copy_from_nonoverlapping(trozo.as_ptr(), trozo.len());
            }
            if vm_map(cr3, h.base + o as u64, f, PTE_U | PTE_W) != 0 {
                pmm_free(f);
                return falla(SIN_MEMORIA);
            }
        }
        (*p).paginas = paginas;
        (*p).img_lo = h.base;
        (*p).img_hi = h.base + paginas * PAGINA;
        (*p).monton_ini = (*p).img_hi + PAGINA;
        (*p).monton = (*p).monton_ini;
        (*p).pila_hi = PILA_FIN;
        (*p).pila_lo = PILA_FIN - PILA_N;
        let t = hilo(p, h.entrada, PILA_FIN - 64, 0);
        if t.is_null() {
            return falla(SIN_MEMORIA);
        }
        (*p).hilos = 1;
        if !lista(|l| { (*p).pid = l.numero(); l.mete(p) }) {
            libera(t);
            return falla(SIN_MEMORIA);
        }
        let pid = (*p).pid;
        apunta(t);
        Ok(pid)
    }
}
/// SEGURIDAD: lo llama un programa, para sí mismo.
#[unsafe(no_mangle)]
unsafe extern "C" fn thread_create(entrada: u64, pila: u64, a: u64) -> i32 {
    unsafe {
        let p = (*tarea()).proceso;
        let t = hilo(p, entrada, pila, a);
        if t.is_null() {
            return SIN_MEMORIA;
        }
        (*p).hilos += 1;
        let tid = (*t).tid as i32;
        apunta(t);
        tid
    }
}

// ------------------------------------------------------------------------------------------------ terminar
fn de(p: *mut Proceso, mut f: impl FnMut(*mut Tarea)) {
    // SEGURIDAD: `todas` solo da tareas vivas.
    todas(|t| if unsafe { (*t).proceso } == p { f(t) });
}
fn vivos(p: *mut Proceso) -> usize {
    let mut n = 0;
    // SEGURIDAD: como arriba.
    de(p, |t| if unsafe { (*t).estado } != MUERTA { n += 1 });
    n
}
fn despierta_a_todos(p: *mut Proceso) {
    let yo = tarea();
    // SEGURIDAD: como arriba.
    de(p, |t| if t != yo { unsafe { task_wake(t) } });
}
/// El programa que está llamando.
pub fn pid_actual() -> i32 {
    // SEGURIDAD: es la propia tarea; las del núcleo no tienen programa.
    unsafe { let p = (*tarea()).proceso; if p.is_null() { 0 } else { (*p).pid } }
}
/// Termina solo este hilo; si es el último, el programa.
#[unsafe(no_mangle)]
extern "C" fn thread_exit(codigo: i32) -> ! {
    // SEGURIDAD: es la propia tarea.
    let p = unsafe { (*tarea()).proceso };
    if p.is_null() || vivos(p) <= 1 { proc_exit(codigo) } else { task_exit() }
}
/// En `matado`: se va porque uno de sus hilos ha salido. 1 es que lo han mandado terminar desde fuera.
const SALE: i32 = 2;
#[unsafe(no_mangle)]
pub extern "C" fn proc_exit(codigo: i32) -> ! {
    // SEGURIDAD: es el programa de la propia tarea, que sigue ahí hasta que la recoja `recogedor`.
    unsafe {
        let t = tarea();
        let p = (*t).proceso;
        (*t).fija += 1; // si dos hilos terminan a la vez, uno de los dos tiene que ver que es el último
        // el código que cuenta es el del primero que sale: los demás hilos solo se van detrás
        if (*p).matado != SALE {
            (*p).matado = SALE;
            (*p).salida = codigo;
        }
        if !(*t).lx.is_null() {
            c::lx_thread_gone();
        }
        despierta_a_todos(p);
        if vivos(p) == 1 {
            c::wm_proc_gone(p);
            crate::usb::serie::termina((*p).pid);
            crate::usb::camara::termina((*p).pid);
            crate::usb::huella::termina((*p).pid);
            crate::microfono::termina((*p).pid);
            for i in 0..c::ARCHIVOS {
                let f = core::mem::replace(&mut (*p).archivos[i], null_mut());
                if !f.is_null() {
                    c::vfs_close(f);
                }
            }
            if !(*p).lx.is_null() {
                c::lx_proc_gone(p);
            }
            lista(|l| l.p.iter_mut().filter(|q| **q == p).for_each(|q| *q = null_mut()));
            registro!("proceso {} ({}) termino: {}", (*p).pid, nombre(&(*p).nombre), (*p).salida);
        }
        task_exit()
    }
}
/// Ha desaparecido un hilo de `p`, que gastó `tics`. Con el último se va todo.
/// SEGURIDAD: el hilo ya no existe; `p` está vivo o es nulo.
pub unsafe fn un_hilo_menos(p: *mut Proceso, tics: u64) {
    unsafe {
        if p.is_null() {
            return;
        }
        (*p).idos += tics;
        (*p).hilos -= 1;
        if (*p).hilos == 0 {
            if (*p).cr3 != kernel_cr3.load(Relaxed) {
                vm_free_space((*p).cr3);
            }
            kfree(p.cast());
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn proc_kill(pid: i32) -> i32 {
    // SEGURIDAD: los de la lista están vivos.
    let p = lista(|l| l.p.iter().copied().find(|q| !q.is_null() && unsafe { (**q).pid } == pid));
    let Some(p) = p else { return NO_HAY };
    unsafe {
        if (*p).matado == 0 {
            (*p).matado = 1;
        }
    }
    despierta_a_todos(p);
    0
}
/// Quien lanzó ese programa; 0 si ya no está.
#[unsafe(no_mangle)]
extern "C" fn proc_padre(pid: i32) -> i32 {
    // SEGURIDAD: con el cerrojo, los de la lista siguen vivos.
    lista(|l| l.p.iter().copied().find(|q| !q.is_null() && unsafe { (**q).pid } == pid).map_or(0, |p| unsafe { (*p).padre }))
}
/// El nombre (32) y el principio de los argumentos (32) de un programa, y si lo trae el sistema. -1 si ya no está.
/// SEGURIDAD: sitio para los dos.
#[unsafe(no_mangle)]
unsafe extern "C" fn proc_quien(pid: i32, nombre: *mut u8, args: *mut u8) -> i32 {
    lista(|l| {
        // SEGURIDAD: con el cerrojo, los de la lista siguen vivos.
        let Some(p) = l.p.iter().copied().find(|q| !q.is_null() && unsafe { (**q).pid } == pid) else { return -1 };
        unsafe {
            core::ptr::copy_nonoverlapping((&raw const (*p).nombre).cast::<u8>(), nombre, 32);
            core::ptr::copy_nonoverlapping((&raw const (*p).args).cast::<u8>(), args, 32);
            args.add(31).write(0);
            ((*p).fabrica != 0) as i32
        }
    })
}
/// SEGURIDAD: sitio para `max`.
#[unsafe(no_mangle)]
unsafe extern "C" fn proc_list(o: *mut InfoProceso, max: i32) -> i32 {
    let ps = lista(|l| l.p);
    let mut n = 0;
    for p in ps.into_iter().filter(|p| !p.is_null()).take(max.max(0) as usize) {
        // SEGURIDAD: con el cerrojo, los de la lista siguen vivos.
        unsafe {
            let mut cpu = (*p).idos;
            de(p, |t| cpu += (&raw const (*t).tics).read_volatile());
            o.add(n).write(InfoProceso { pid: (*p).pid, hilos: (*p).hilos, nombre: (*p).nombre, kb: (*p).paginas * 4, cpu });
        }
        n += 1;
    }
    n as i32
}

/// Llama a `f` con cada programa: su número, los milisegundos y los ciclos que ha trabajado, y los que ha esperado a la memoria.
pub fn cada_uno(mut f: impl FnMut(i32, u64, u64, u64)) {
    let ps = lista(|l| l.p);
    for p in ps.into_iter().filter(|p| !p.is_null()) {
        let (mut tics, mut ciclos, mut parados) = (0, 0, 0);
        // SEGURIDAD: con el cerrojo, los de la lista siguen vivos.
        let pid = unsafe {
            de(p, |t| {
                tics += (&raw const (*t).tics).read_volatile();
                ciclos += (&raw const (*t).ciclos).read_volatile();
                parados += (&raw const (*t).parados).read_volatile();
            });
            (*p).pid
        };
        f(pid, tics, ciclos, parados);
    }
}

// ------------------------------------------------------------------------------------------------ memoria de cada programa
impl Proceso {
    fn zonas(&self) -> &[Rango] { &self.zonas[..self.nzonas.clamp(0, ZONAS as i32) as usize] }
    /// Está en el montón, en la pila o en una zona reservada: la página aparece la primera vez que se toca.
    fn es_suya(&self, a: u64) -> bool {
        (self.monton_ini..self.monton).contains(&a) || (self.pila_lo..self.pila_hi).contains(&a) || self.zonas().iter().any(|z| (z.lo..z.hi).contains(&a))
    }
}
fn proceso() -> *mut Proceso {
    let t = tarea();
    // SEGURIDAD: la propia tarea.
    if t.is_null() { null_mut() } else { unsafe { (*t).proceso } }
}
/// Pone la página que falta en `a`. 1 si la ha puesto (o ya estaba: otro hilo se adelantó).
#[unsafe(no_mangle)]
pub extern "C" fn vm_fault(a: u64) -> i32 {
    let p = proceso();
    // SEGURIDAD: es el programa de la propia tarea, con el cerrojo.
    unsafe {
        if p.is_null() || a >= USUARIO_FIN || !(*p).es_suya(a) {
            return 0;
        }
        let va = a & !(PAGINA - 1);
        if mira((*p).cr3, va).is_some() {
            return 1;
        }
        let f = pmm_alloc();
        if f == 0 {
            return 0;
        }
        vista::<u8>(f).write_bytes(0, PAGINA as usize);
        if vm_map((*p).cr3, va, f, PTE_U | PTE_W) != 0 {
            pmm_free(f);
            return 0;
        }
        (*p).paginas += 1;
    }
    1
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vm_region(p: *const Proceso, a: u64) -> i32 { unsafe { (*p).zonas().iter().any(|z| (z.lo..z.hi).contains(&a)) as i32 } }

/// SEGURIDAD: `p` es el programa de la propia tarea.
unsafe fn suelta_paginas(p: *mut Proceso, lo: u64, hi: u64) {
    unsafe {
        for a in (lo..hi).step_by(PAGINA as usize) {
            if let Some((f, e)) = mira((*p).cr3, a) && e & PTE_AJENA == 0 {
                vm_unmap((*p).cr3, a);
                pmm_free(f);
                (*p).paginas = (*p).paginas.saturating_sub(1);
            }
        }
    }
}
/// `z_vmem`: 0 reservar `n` bytes en `a`, 1 liberar la zona que empieza en `a`, 2 descartar páginas (vuelven a cero), 3 ¿está libre?
#[unsafe(no_mangle)]
extern "C" fn vmem_sys(op: i64, a: u64, n: u64) -> i64 {
    let p = proceso();
    let (lo, hi) = (a & !(PAGINA - 1), a.wrapping_add(n).wrapping_add(PAGINA - 1) & !(PAGINA - 1));
    if p.is_null() {
        return NO_VALE as i64;
    }
    // SEGURIDAD: es el programa de la propia tarea, con el cerrojo.
    unsafe {
        let hay = (*p).nzonas as usize;
        match op {
            0 | 3 => {
                // el montón puede crecer 16 MB más
                let choca = |l: u64, h: u64| lo < h && hi > l;
                let libre = lo >= 0x1_0000 && hi > lo && hi <= LIENZOS && !choca((*p).img_lo, (*p).img_hi) && !choca((*p).monton_ini, (*p).monton + (16 << 20))
                    && !(*p).zonas().iter().any(|z| choca(z.lo, z.hi));
                if !libre {
                    return YA_ESTA;
                }
                if op == 0 {
                    if hay >= ZONAS {
                        return SIN_MEMORIA as i64;
                    }
                    (*p).zonas[hay] = Rango { lo, hi };
                    (*p).nzonas += 1;
                }
                0
            }
            1 => {
                let Some(i) = (*p).zonas().iter().position(|z| z.lo == lo) else { return NO_HAY as i64 };
                let z = (*p).zonas[i];
                (*p).zonas[i] = (*p).zonas[hay - 1];
                (*p).nzonas -= 1;
                suelta_paginas(p, z.lo, z.hi);
                0
            }
            2 => {
                if !(*p).zonas().iter().any(|z| lo >= z.lo && hi <= z.hi) {
                    return NO_HAY as i64;
                }
                suelta_paginas(p, lo, hi);
                0
            }
            _ => NO_VALE as i64,
        }
    }
}
/// ¿Puede el programa usar esos `n` bytes?
#[unsafe(no_mangle)]
extern "C" fn user_ok(v: *const c_void, n: u64) -> i32 {
    let (p, a) = (proceso(), v as u64);
    let Some(fin) = a.checked_add(n).filter(|f| *f <= USUARIO_FIN) else { return 0 };
    if p.is_null() {
        return 0;
    }
    // SEGURIDAD: es el programa de la propia tarea, con el cerrojo.
    let vale = |pg: u64| unsafe {
        mira((*p).cr3, pg).is_some_and(|(_, e)| e & PTE_U != 0) || (*p).es_suya(pg) || !(*p).lx.is_null() && c::lx_vma_ok(pg) != 0
    };
    (n == 0 || (a & !(PAGINA - 1)..fin).step_by(PAGINA as usize).all(vale)) as i32
}
/// Copia un texto del programa. Devuelve lo que mide, o -1 si no es suyo.
/// SEGURIDAD: sitio para `max` bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn user_str(s: *const c_char, o: *mut c_char, max: i32) -> i32 {
    unsafe {
        for i in 0..max as usize {
            let d = s.wrapping_add(i);
            if (i == 0 || (d as u64).is_multiple_of(PAGINA)) && user_ok(d.cast(), 1) == 0 {
                return -1;
            }
            o.add(i).write(d.read());
            if o.add(i).read() == 0 {
                return i as i32;
            }
        }
        o.add(max as usize - 1).write(0);
    }
    max - 1
}

// ------------------------------------------------------------------------------------------------ avisos de las ventanas
/// SEGURIDAD: una tarea viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ev_push(t: *mut Tarea, e: *const Evento) {
    let b = corta();
    unsafe {
        let (e, hueco) = (*e, (*t).ev_pone as usize);
        let anterior = &mut (*t).sucesos[(hueco + SUCESOS - 1) % SUCESOS];
        if e.tipo == MOVER && (*t).ev_pone != (*t).ev_lee && anterior.tipo == MOVER && anterior.ventana == e.ventana {
            *anterior = e; // del ratón solo importa el último sitio
        } else {
            let sig = (hueco + 1) % SUCESOS;
            if sig != (*t).ev_lee as usize {
                (*t).sucesos[hueco] = e;
                (*t).ev_pone = sig as u32;
            }
            if (*t).ev_espera != 0 {
                task_wake(t);
            }
            if !(*t).lx.is_null() {
                c::lx_ev(t);
            }
        }
    }
    repon(b);
}
/// Espera un aviso `ms` milisegundos como mucho (negativo: lo que haga falta). 0 si no llega.
/// SEGURIDAD: sitio para un aviso.
#[unsafe(no_mangle)]
unsafe extern "C" fn ev_pop(e: *mut Evento, ms: i64) -> i32 {
    let fin = ticks.load(Relaxed).saturating_add(ms.max(0) as u64);
    let b = corta();
    // SEGURIDAD: la propia tarea.
    let r = unsafe {
        let t = tarea();
        loop {
            if (*t).ev_lee != (*t).ev_pone {
                e.write((*t).sucesos[(*t).ev_lee as usize]);
                (*t).ev_lee = ((*t).ev_lee + 1) % SUCESOS as u32;
                break 1;
            }
            let ahora = ticks.load(Relaxed);
            if ms == 0 || ms > 0 && ahora >= fin || !(*t).proceso.is_null() && (*(*t).proceso).matado != 0 {
                break 0;
            }
            (*t).ev_espera = 1;
            task_block(if ms > 0 { fin - ahora + 1 } else { 0 });
            (*t).ev_espera = 0;
        }
    };
    repon(b);
    r
}

// ------------------------------------------------------------------------------------------------ para Polen
#[unsafe(no_mangle)]
extern "C" fn lx_newid() -> i32 { lista(Lista::numero) }
/// Pone el programa en la lista. Si no cabe, se libera `t` y devuelve -1.
/// SEGURIDAD: `t` es de `lx_task` y todavía no corre.
#[unsafe(no_mangle)]
unsafe extern "C" fn lx_proc_link(p: *mut Proceso, t: *mut Tarea) -> i32 {
    if lista(|l| l.mete(p)) {
        return 0;
    }
    unsafe { libera(t) };
    -1
}
/// SEGURIDAD: `cr3` es una tabla viva; `p` está vivo.
#[unsafe(no_mangle)]
unsafe extern "C" fn lx_set_cr3(p: *mut Proceso, cr3: u64) {
    let b = corta();
    unsafe {
        (*p).cr3 = cr3;
        if proceso() == p {
            memoria::pon_cr3(cr3);
            CPUS[yo()].cr3.store(cr3, Relaxed);
        }
    }
    repon(b);
}
/// Llama a `f` con cada hilo vivo de `p`.
/// SEGURIDAD: `f` no puede dormirse.
#[unsafe(no_mangle)]
unsafe extern "C" fn lx_tasks(p: *mut Proceso, f: unsafe extern "C" fn(*mut Tarea, *mut c_void), a: *mut c_void) {
    unsafe { de(p, |t| if (*t).estado != MUERTA { f(t, a) }) }
}
