//! Las tareas y a quién le toca: cambiar de una a otra, dormir, despertar y los cerrojos con los que se esperan. Sustituye a la
//! primera mitad de `kernel/sched.c`; las colas son las de `ru_nucleos`. Todo se hace con el cerrojo del núcleo, salvo lo
//! que se dice.
use crate::c::{self, Marco, MutexC, Tarea, DORMIDA, LISTA, MUERTA, PAGINA};
use crate::cpu::{self, corta, repon, ticks, wrmsr, FS_BASE, GS_BASE};
use crate::memoria::{self, kernel_cr3, kfree, kzalloc, pmm_alloc_contig_al, pmm_free_contig, vista};
use crate::nucleos::{self, base, cede, yo, CPUS, PILA};
use crate::{alto, procesos};
use core::arch::asm;
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void, CStr};
use core::ptr::{null_mut, NonNull};
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};
use ru_nucleos::{Cola, Lazo, Reparto, Tareas};

type T = NonNull<Tarea>;
struct Memoria;
impl Tareas for Memoria {
    type Id = T;
    // SEGURIDAD: en las colas solo hay tareas vivas: se sacan antes de liberarlas. Y solo se tocan con el cerrojo del núcleo.
    fn lazo(&mut self, t: T) -> &mut Lazo<T> { unsafe { &mut (*t.as_ptr()).lazo } }
    fn hora(&mut self, t: T) -> u64 { unsafe { (*t.as_ptr()).despierta } }
}
struct Plan { reparto: Reparto<T>, todas: *mut Tarea, tid: u32 }
struct ConCerrojo(UnsafeCell<Plan>);
// SEGURIDAD: solo se llega con `plan`.
unsafe impl Sync for ConCerrojo {}
static PLAN: ConCerrojo = ConCerrojo(UnsafeCell::new(Plan { reparto: Reparto::nuevo(), todas: null_mut(), tid: 1 }));
/// Copias de lo que otros procesadores miran sin el cerrojo: cuántas tareas esperan turno y a qué hora hay que despertar a alguien.
static LISTAS: AtomicUsize = AtomicUsize::new(0);
static PROXIMA: AtomicU64 = AtomicU64::new(u64::MAX);
pub fn listas() -> usize { LISTAS.load(SeqCst) }
pub fn proxima() -> u64 { PROXIMA.load(Relaxed) }

fn plan<R>(f: impl FnOnce(&mut Plan) -> R) -> R {
    let b = corta();
    if !CPUS[yo()].dentro.load(Relaxed) {
        alto!("las tareas se han tocado desde fuera del nucleo");
    }
    // SEGURIDAD: este procesador tiene el cerrojo del núcleo, las interrupciones están cortadas y ninguna de las funciones de
    // este archivo vuelve a llamar aquí desde dentro.
    let (r, n, h) = unsafe {
        let p = &mut *PLAN.0.get();
        let r = f(p);
        (r, p.reparto.cuantas(Cola::Listas), p.reparto.proxima())
    };
    PROXIMA.store(h, Relaxed);
    LISTAS.store(n, SeqCst);
    repon(b);
    r
}

// ------------------------------------------------------------------------------------------------ pilas
const MARCA: u64 = 0x5275_466C_7578_2121;
/// La tarea que está corriendo. Nula antes de `sched_init`.
pub fn tarea() -> *mut Tarea {
    // SEGURIDAD: todas las pilas del núcleo empiezan con su tarea.
    unsafe { base().cast::<*mut Tarea>().read_volatile() }
}
/// SEGURIDAD: una tarea viva.
pub unsafe fn pila_sana(t: *const Tarea) -> bool { unsafe { (*t).pila.cast::<u64>().add(2).read() == MARCA } }
/// SEGURIDAD: `pila` son `PILA` bytes de la tarea `t`, que no está corriendo en otro sitio.
unsafe fn estrena(pila: *mut u8, t: *mut Tarea, n: u64) {
    unsafe {
        pila.cast::<*mut Tarea>().write_volatile(t);
        pila.cast::<u64>().add(1).write_volatile(n);
        pila.cast::<u64>().add(2).write(MARCA);
        (*t).pila = pila;
        (*t).pila_fin = pila as u64 + PILA;
    }
}

const PINTURA: u64 = 0x7069_6e74_6164_6121;
/// Pinta lo que queda libre por debajo en la pila de la tarea que corre, para saber luego cuánto ha llegado a usar.
pub fn pinta_pila() {
    let b = base() as u64;
    let sp: u64;
    // SEGURIDAD: solo lee un registro.
    unsafe { asm!("mov {}, rsp", out(reg) sp, options(nomem, nostack, preserves_flags)) };
    let f = corta();
    let mut p = b + 64;
    while p + 1024 < sp {
        // SEGURIDAD: es la pila de esta tarea, entre las casillas del principio y un kilo por debajo de lo que se está usando;
        // con las interrupciones cortadas nadie más escribe ahí mientras tanto.
        unsafe { (p as *mut u64).write_volatile(PINTURA) };
        p += 8;
    }
    repon(f);
}
/// Lo más que ha llegado a usar de su pila la tarea que corre desde `pinta_pila`, en bytes (de `PILA`).
pub fn pila_usada() -> u64 {
    let b = base() as u64;
    let mut p = b + 64;
    // SEGURIDAD: lee la pila de esta misma tarea, por debajo de lo que está usando.
    while p < b + PILA && unsafe { (p as *const u64).read_volatile() } == PINTURA {
        p += 8;
    }
    PILA - (p - b)
}

/// Una tarea sin empezar, fuera de las listas. Nula si no hay memoria.
pub fn nueva(nombre: &[u8]) -> *mut Tarea {
    let t = kzalloc(size_of::<Tarea>()).cast::<Tarea>();
    let p = pmm_alloc_contig_al(PILA / PAGINA, 0, PILA / PAGINA);
    // SEGURIDAD: memoria recién pedida; a cero, una `Tarea` vale.
    unsafe {
        if t.is_null() || p == 0 {
            kfree(t.cast());
            if p != 0 {
                pmm_free_contig(p, PILA / PAGINA);
            }
            return null_mut();
        }
        estrena(vista(p), t, 0);
        let fx = (&raw mut (*t).fx_sitio).cast::<u8>();
        (*t).fx = fx.add(fx.align_offset(16));
        cpu::fpu_init_state((*t).fx.cast());
        procesos::pon_texto(&mut (*t).nombre, nombre);
        (*t).en = -1;
        (*t).tid = plan(|p| { p.tid += 1; p.tid - 1 });
    }
    t
}
/// SEGURIDAD: nadie la tiene ya: ni en las listas ni corriendo.
pub unsafe fn libera(t: *mut Tarea) {
    unsafe {
        pmm_free_contig(memoria::V2P((*t).pila.cast()), PILA / PAGINA);
        kfree(t.cast());
    }
}
/// La añade a todas y le da turno.
/// SEGURIDAD: una tarea nueva, con su pila preparada.
pub unsafe fn apunta(t: *mut Tarea) {
    plan(|p| unsafe {
        (*t).sigue = (*p.todas).sigue;
        (*p.todas).sigue = t;
        p.reparto.pon(&mut Memoria, NonNull::new_unchecked(t), Cola::Listas);
    });
}
/// Recorre todas las tareas que hay.
pub fn todas(mut f: impl FnMut(*mut Tarea)) {
    let b = corta();
    let ini = plan(|p| p.todas);
    let mut t = ini;
    // SEGURIDAD: es un anillo de tareas vivas, y con el cerrojo y sin interrupciones no cambia.
    while !t.is_null() {
        f(t);
        t = unsafe { (*t).sigue };
        if t == ini {
            break;
        }
    }
    repon(b);
}
/// Deja en la pila de una tarea nueva lo que `switch_context` espera encontrar, para que empiece en `donde`.
/// SEGURIDAD: `sp` está en la pila de `t`, por encima de donde va a escribir.
pub unsafe fn empieza_en(t: *mut Tarea, sp: u64, donde: unsafe extern "C" fn(), r12: u64, r13: u64) {
    // en el orden en que se recuperan: r15 r14 r13 r12 rbx rbp y la vuelta
    unsafe {
        let s = (sp as *mut [u64; 7]).sub(1);
        s.write([0, 0, r13, r12, 0, 0, donde as *const () as u64]);
        (*t).rsp = s as u64;
    }
}

// ------------------------------------------------------------------------------------------------ el turno
const CUANTO: i32 = 10;
/// Un programa de Linux que tiene que estar quieto mientras se copian sus archivos (nunca con un cerrojo cogido).
/// SEGURIDAD: una tarea viva.
pub unsafe fn parada(t: *const Tarea) -> bool {
    unsafe { (&raw const c::lx_ice).read_volatile() != 0 && !(*t).lx.is_null() && (*t).candados == 0 && c::lx_frozen(t) != 0 }
}

/// Le da el procesador a quien le toque. Vuelve cuando le vuelva a tocar a quien llama.
#[unsafe(no_mangle)]
pub extern "C" fn schedule() {
    let b = corta();
    let n = yo();
    let cpu = &CPUS[n];
    let (a, ociosa) = (tarea(), cpu.ociosa.load(Relaxed));
    // SEGURIDAD: las tareas de las colas están vivas, y con el cerrojo nadie más las toca. Entre elegir la siguiente y seguir
    // en ella no hay interrupciones. La que se va queda guardada entera antes de que otro procesador pueda cogerla.
    unsafe {
        if !pila_sana(a) {
            alto!("pila del nucleo agotada: {}", procesos::nombre(&(*a).nombre));
        }
        let sigue = plan(|p| {
            if a != ociosa {
                let cola = match (*a).estado {
                    LISTA => Cola::Listas,
                    DORMIDA if !(*a).espera.is_null() => Cola::Cerrojo,
                    DORMIDA if (*a).despierta != 0 => Cola::Reloj,
                    _ => Cola::Ninguna,
                };
                p.reparto.pon(&mut Memoria, NonNull::new_unchecked(a), cola);
            }
            if n >= nucleos::activos() {
                return ociosa;
            }
            loop {
                match p.reparto.primera(&mut Memoria, Cola::Listas, |_| true) {
                    Some(t) if parada(t.as_ptr()) => p.reparto.pon(&mut Memoria, t, Cola::Hielo),
                    Some(t) => return t.as_ptr(),
                    None => return ociosa,
                }
            }
        });
        cpu.cuanto.store(CUANTO, Relaxed);
        if sigue != a {
            cambia(n, a, sigue);
        }
    }
    // aquí ya puede ser otro procesador
    cede();
    repon(b);
}
/// SEGURIDAD: con el cerrojo y sin interrupciones; `a` es la que corre y `s` está viva y no corre en ningún sitio.
unsafe fn cambia(n: usize, a: *mut Tarea, s: *mut Tarea) {
    let cpu = &CPUS[n];
    unsafe {
        crate::bus::cuenta(a, n);
        cpu::fpu_save((*a).fx.cast());
        cpu::pila_del_nucleo(cpu, (*s).pila_fin);
        let cr3 = if (*s).proceso.is_null() { kernel_cr3.load(Relaxed) } else { (*(*s).proceso).cr3 };
        if cr3 != cpu.cr3.load(Relaxed) {
            memoria::pon_cr3(cr3);
            cpu.cr3.store(cr3, Relaxed);
        }
        // hilos con bases FS y GS propias (Néctar y Polen): se guardan los selectores y se ponen las bases del siguiente
        if (*a).con_bases != 0 {
            asm!("mov {:x}, fs", out(reg) (*a).fs, options(nostack, preserves_flags));
            asm!("mov {:x}, gs", out(reg) (*a).gs, options(nostack, preserves_flags));
        }
        if (*a).con_bases != 0 || (*s).con_bases != 0 {
            let (fs, gs, fb, gb) = if (*s).con_bases != 0 { ((*s).fs, (*s).gs, (*s).fs_base, (*s).gs_base) } else { (0, 0, 0, 0) };
            asm!("mov fs, {:x}", in(reg) fs, options(nostack, preserves_flags));
            asm!("mov gs, {:x}", in(reg) gs, options(nostack, preserves_flags));
            wrmsr(FS_BASE, fb);
            wrmsr(GS_BASE, gb);
        }
        (*a).en = -1;
        (*s).en = n as i32;
        (*s).antes = n as i32;
        (*s).pila.cast::<u64>().add(1).write_volatile(n as u64);
        cpu.tarea.store(s, Relaxed);
        cpu::fpu_load((*s).fx.cast());
        c::switch_context(&raw mut (*a).rsp, (*s).rsp);
    }
}
#[unsafe(no_mangle)]
extern "C" fn r#yield() { schedule() }

/// Alguien ha avisado a este procesador, que estaba con un programa.
pub fn turno_nuevo() {
    // SEGURIDAD: la tarea que corre aquí está viva.
    if listas() > 0 || yo() >= nucleos::activos() || unsafe { parada(tarea()) } {
        schedule();
    }
}
/// A qué procesador le gustaría volver a la primera de la cola.
pub fn donde_la_primera() -> usize {
    // SEGURIDAD: las tareas de las colas están vivas.
    plan(|p| p.reparto.mira(Cola::Listas).map_or(0, |t| unsafe { (*t.as_ptr()).antes } as usize))
}
/// Despierta a las que les ha llegado la hora.
pub fn vencidas() {
    let ahora = ticks.load(Relaxed);
    plan(|p| {
        while let Some(t) = p.reparto.vence(&mut Memoria, ahora) {
            // SEGURIDAD: las tareas de las colas están vivas.
            unsafe {
                (*t.as_ptr()).despierta = 0;
                (*t.as_ptr()).estado = LISTA;
            }
            p.reparto.pon(&mut Memoria, t, Cola::Listas);
        }
    });
}
/// Los programas de Linux pueden seguir.
#[unsafe(no_mangle)]
extern "C" fn cpus_deshielo() {
    plan(|p| while let Some(t) = p.reparto.mira(Cola::Hielo) { p.reparto.pon(&mut Memoria, t, Cola::Listas) });
}

// ------------------------------------------------------------------------------------------------ dormir y despertar
/// Se duerme hasta que la despierten o, si `ms` no es 0, hasta que pasen.
#[unsafe(no_mangle)]
pub extern "C" fn task_block(ms: u64) {
    let b = corta();
    let t = tarea();
    // SEGURIDAD: es la propia tarea.
    unsafe {
        (*t).despierta = if ms != 0 { ticks.load(Relaxed).saturating_add(ms).saturating_add(1) } else { 0 };
        (*t).estado = DORMIDA;
    }
    schedule();
    repon(b);
}
#[unsafe(no_mangle)]
pub extern "C" fn msleep(ms: u64) {
    if tarea().is_null() { cpu::udelay(ms * 1000) } else { task_block(ms.max(1)) }
}
/// Despierta a una tarea dormida. Si está corriendo en otro procesador, hace que entre en el núcleo a mirar si tiene señales o
/// tiene que terminar.
/// SEGURIDAD: una tarea viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn task_wake(t: *mut Tarea) {
    let b = corta();
    unsafe {
        if (*t).estado == DORMIDA {
            (*t).estado = LISTA;
            (*t).despierta = 0;
            plan(|p| p.reparto.pon(&mut Memoria, NonNull::new_unchecked(t), Cola::Listas));
        } else if (*t).en >= 0 && (*t).en as usize != yo() {
            nucleos::interrumpe((*t).en as usize);
        }
    }
    repon(b);
}

// ------------------------------------------------------------------------------------------------ cerrojos para trabajos largos
/// Quien no puede pasar se duerme hasta que lo suelten. La misma tarea puede cogerlo varias veces.
/// SEGURIDAD: un `mutex_t` (a cero, está libre).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mutex_lock(m: *mut MutexC) {
    let t = tarea();
    let b = corta();
    unsafe {
        while !(*m).duenio.is_null() && (*m).duenio != t {
            (*m).esperan += 1;
            (*t).espera = m;
            (*t).despierta = 0;
            (*t).estado = DORMIDA;
            schedule();
            (*t).espera = core::ptr::null();
            (*m).esperan -= 1;
        }
        (*m).duenio = t;
        (*m).hondo += 1;
        if (*m).hondo == 1 && !t.is_null() {
            (*t).candados += 1;
        }
    }
    repon(b);
}
/// SEGURIDAD: lo tiene la tarea que llama.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mutex_unlock(m: *mut MutexC) {
    let b = corta();
    unsafe {
        (*m).hondo -= 1;
        if (*m).hondo == 0 {
            let t = core::mem::replace(&mut (*m).duenio, null_mut());
            if !t.is_null() {
                (*t).candados -= 1;
            }
            if (*m).esperan > 0 {
                plan(|p| if let Some(t) = p.reparto.primera(&mut Memoria, Cola::Cerrojo, |t| (*t.as_ptr()).espera == m.cast_const()) {
                    (*t.as_ptr()).estado = LISTA;
                    p.reparto.pon(&mut Memoria, t, Cola::Listas);
                });
            }
        }
    }
    repon(b);
}

// ------------------------------------------------------------------------------------------------ tareas del núcleo
/// SEGURIDAD: `nombre` termina en cero, y `f` puede correr con `a` en otra tarea.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kthread(nombre: *const c_char, f: extern "C" fn(*mut c_void), a: *mut c_void) -> *mut Tarea {
    unsafe {
        let t = nueva(CStr::from_ptr(nombre).to_bytes());
        if !t.is_null() {
            empieza_en(t, (*t).pila_fin - 16, c::kthread_tramp, f as *const () as u64, a as u64);
            apunta(t);
        }
        t
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn task_exit() -> ! {
    corta();
    // SEGURIDAD: es la propia tarea; a partir de aquí la recoge `recogedor`.
    unsafe { (*tarea()).estado = MUERTA };
    schedule();
    unreachable!("una tarea terminada ha vuelto")
}
/// Libera las tareas que han terminado, y con la última de un programa, el programa.
extern "C" fn recogedor(_: *mut c_void) {
    loop {
        msleep(100);
        loop {
            let z = plan(|p| {
                let mut antes = p.todas;
                // SEGURIDAD: el anillo de tareas, con el cerrojo. Una terminada que ya no corre no vuelve a correr.
                unsafe {
                    loop {
                        let t = (*antes).sigue;
                        if t == p.todas {
                            return null_mut();
                        }
                        if (*t).estado == MUERTA && (*t).en < 0 {
                            (*antes).sigue = (*t).sigue;
                            return t;
                        }
                        antes = t;
                    }
                }
            });
            if z.is_null() {
                break;
            }
            // SEGURIDAD: ya no está en las listas ni corriendo.
            unsafe {
                procesos::un_hilo_menos((*z).proceso, (*z).tics);
                libera(z);
            }
        }
    }
}
/// Lo que hace un procesador cuando no hay nada que hacer.
pub extern "C" fn ocioso(_: *mut c_void) {
    corta();
    let n = yo();
    loop {
        schedule();
        nucleos::duerme(n);
    }
}
/// La tarea ociosa del procesador `n`, que todavía no ha arrancado: será su primera pila.
pub fn nueva_ociosa(n: usize) -> *mut Tarea {
    let t = nueva(b"idle");
    if !t.is_null() {
        // SEGURIDAD: es nueva, y solo la usará ese procesador.
        unsafe {
            estrena((*t).pila, t, n as u64);
            (*t).en = n as i32;
        }
    }
    t
}

#[unsafe(no_mangle)]
extern "C" fn sched_init() {
    let cpu = &CPUS[0];
    let t = nueva(b"kernel");
    // SEGURIDAD: el arranque sigue en la pila en la que está, que pasa a ser la de la tarea «kernel» (nunca termina); la que le
    // dio `nueva` sobra.
    unsafe {
        assert!(!t.is_null(), "sin memoria para las tareas");
        pmm_free_contig(memoria::V2P((*t).pila.cast()), PILA / PAGINA);
        estrena(base().cast(), t, 0);
        (*t).en = 0;
        (*t).sigue = t;
        plan(|p| p.todas = t);
        cpu.tarea.store(t, Relaxed);
        cpu.cr3.store(kernel_cr3.load(Relaxed), Relaxed);
        cpu::pila_del_nucleo(cpu, (*t).pila_fin);
        let o = nueva_ociosa(0);
        assert!(!o.is_null(), "sin memoria para las tareas");
        (*o).en = -1;
        empieza_en(o, (*o).pila_fin - 16, c::kthread_tramp, ocioso as *const () as u64, 0);
        cpu.ociosa.store(o, Relaxed);
        assert!(!kthread(c"reaper".as_ptr(), recogedor, null_mut()).is_null(), "sin memoria para las tareas");
    }
}

// ------------------------------------------------------------------------------------------------ para Polen
/// SEGURIDAD: `base` es una dirección que puede usar un programa.
#[unsafe(no_mangle)]
unsafe extern "C" fn lx_fsbase(dir: u64) {
    let b = corta();
    unsafe {
        let t = tarea();
        (*t).con_bases = 1;
        (*t).fs = 0;
        (*t).fs_base = dir;
        asm!("mov fs, {:x}", in(reg) 0u16, options(nostack, preserves_flags));
        wrmsr(FS_BASE, dir);
    }
    repon(b);
}
/// Un hilo nuevo del programa `p`, que empieza con los registros `r` (o en `lx_first` si no hay). No corre hasta `lx_task_link`.
/// SEGURIDAD: `p` está vivo; `nombre` termina en cero.
#[unsafe(no_mangle)]
unsafe extern "C" fn lx_task(p: *mut c::Proceso, nombre: *const c_char, r: *const Marco) -> *mut Tarea {
    unsafe {
        let t = nueva(CStr::from_ptr(nombre).to_bytes());
        if t.is_null() {
            return t;
        }
        (*t).proceso = p;
        let q = ((*t).pila_fin as *mut Marco).sub(1);
        if r.is_null() {
            q.write_bytes(0, 1);
            empieza_en(t, q as u64, c::lx_start, 0, 0);
        } else {
            q.write(*r);
            cpu::fpu_save((*t).fx.cast());
            empieza_en(t, q as u64, c::isr_return, 0, 0);
        }
        (*p).hilos += 1;
        t
    }
}
/// SEGURIDAD: una tarea de `lx_task`.
#[unsafe(no_mangle)]
unsafe extern "C" fn lx_task_link(t: *mut Tarea) { unsafe { apunta(t) } }
