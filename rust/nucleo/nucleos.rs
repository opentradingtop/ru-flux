//! Varios procesadores a la vez. Los programas corren en todos; dentro del núcleo solo hay uno cada vez, el que tiene el
//! cerrojo. Así, todo lo que sigue en C puede dar por hecho lo mismo que cuando había un solo procesador.
//!
//! Reglas:
//! - El cerrojo es del procesador, no de la tarea: al cambiar de tarea se queda puesto. Se coge al entrar desde un programa
//!   (`entra`) y se suelta al volver a él (`vuelta`) o al quedarse sin nada que hacer (`duerme`).
//! - Quien espera el cerrojo atiende las interrupciones mientras tanto: el reloj sigue, y nadie se queda esperando a quien espera.
//! - Antes de soltar el cerrojo, o de repartir una página de memoria libre, los demás procesadores olvidan las traducciones que
//!   hayan cambiado (`vacia`).
use crate::c::{self, Marco, Tarea, DMAP, PAGINA, PTE_AJENA, PTE_W};
use crate::cpu::{self, corta, cpuid, lapic, lapic_pon, rdtsc, repon, ticks, tsc_khz, udelay, Tablas};
use crate::memoria::{self, kernel_cr3, vista};
use crate::{alto, entrada, registro, tareas};
use core::arch::asm;
use core::cell::UnsafeCell;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use ru_nucleos::{mejor_libre, procesadores, Turnos};

/// Cada pila del núcleo mide esto y empieza en un múltiplo de esto. Al principio lleva la tarea a la que pertenece, el
/// procesador en el que está corriendo y una marca que se pierde si la pila se desborda.
pub const PILA: u64 = 32768;
pub const MAX: usize = 32;

/// Lo de cada procesador. Las dos primeras casillas las usa `lx_entry` en `start.S`.
#[repr(C, align(64))]
pub struct Cpu {
    pub pila: AtomicU64,
    rsp_usuario: AtomicU64,
    /// Tiene el cerrojo del núcleo.
    pub dentro: AtomicBool,
    vaciar: AtomicBool,
    en_marcha: AtomicBool,
    /// Milisegundos que le quedan a la tarea que está corriendo.
    pub cuanto: AtomicI32,
    intentos: AtomicU32,
    apic: AtomicU32,
    /// Los hilos del mismo núcleo tienen el mismo número.
    grupo: AtomicU32,
    /// La tabla de páginas que está usando.
    pub cr3: AtomicU64,
    pub tarea: AtomicPtr<Tarea>,
    /// Lo que corre cuando no hay nada que hacer.
    pub ociosa: AtomicPtr<Tarea>,
    /// Desde cuándo está en marcha, cuánto lleva sin hacer nada (ver `sin_hacer_nada`) y cuánto esperando el cerrojo.
    nace: AtomicU64,
    libre: AtomicU64,
    esperando: AtomicU64,
    pub tablas: UnsafeCell<Tablas>,
}
// SEGURIDAD: las tablas de cada procesador solo las toca él, con las interrupciones cortadas.
unsafe impl Sync for Cpu {}
impl Cpu {
    const fn nueva() -> Self {
        const C: AtomicU64 = AtomicU64::new(0);
        Cpu {
            pila: C, rsp_usuario: C, dentro: AtomicBool::new(false), vaciar: AtomicBool::new(false), en_marcha: AtomicBool::new(false),
            cuanto: AtomicI32::new(10), intentos: AtomicU32::new(0), apic: AtomicU32::new(0), grupo: AtomicU32::new(0), cr3: C,
            tarea: AtomicPtr::new(null_mut()), ociosa: AtomicPtr::new(null_mut()), nace: C, libre: C, esperando: C,
            tablas: UnsafeCell::new(Tablas::VACIAS),
        }
    }
}
pub static CPUS: [Cpu; MAX] = [const { Cpu::nueva() }; MAX];
const _: () = assert!(core::mem::offset_of!(Cpu, pila) == 0 && core::mem::offset_of!(Cpu, rsp_usuario) == 8);

static NUCLEO: Turnos = Turnos::nuevos();
/// Cuántos procesadores hay en marcha y cuántos se usan (los demás se quedan parados).
static HAY: AtomicUsize = AtomicUsize::new(1);
static ACTIVOS: AtomicUsize = AtomicUsize::new(1);
/// Un bit por procesador sin nada que hacer, que se puede despertar.
static LIBRES: AtomicU64 = AtomicU64::new(0);
/// Un bit por procesador que tiene que olvidar traducciones de memoria.
static SUCIOS: AtomicU64 = AtomicU64::new(0);
static PARADOS: AtomicBool = AtomicBool::new(false);
static NMIS: AtomicU32 = AtomicU32::new(0);

/// El principio de la pila en la que se está.
pub fn base() -> *mut u64 {
    let sp: u64;
    // SEGURIDAD: solo lee un registro.
    unsafe { asm!("mov {}, rsp", out(reg) sp, options(nomem, nostack, preserves_flags)) };
    (sp & !(PILA - 1)) as *mut u64
}
/// En qué procesador se está. Solo vale mientras no se pueda cambiar de tarea, o sea, con las interrupciones cortadas.
pub fn yo() -> usize {
    // SEGURIDAD: todas las pilas del núcleo empiezan así; la casilla la pone quien cambia de tarea.
    unsafe { base().add(1).read_volatile() as usize }
}
pub fn activos() -> usize { ACTIVOS.load(Relaxed) }
fn bit(n: usize) -> u64 { 1 << n }

// ------------------------------------------------------------------------------------------------ el cerrojo
/// El primer procesador arranca con el cerrojo cogido.
pub fn primero() -> bool { NUCLEO.intenta() }

/// Entra en el núcleo. Con las interrupciones cortadas, aunque mientras espera las deja pasar. Si ya está dentro, nada.
pub fn entra() {
    let n = yo();
    let cpu = &CPUS[n];
    if cpu.dentro.load(Relaxed) {
        return;
    }
    let turno = NUCLEO.numero();
    if !NUCLEO.es_el(turno) {
        let t = rdtsc();
        while !NUCLEO.es_el(turno) {
            atiende_vaciado(n);
            // SEGURIDAD: una interrupción aquí ve que no estamos dentro y vuelve enseguida sin cambiar de tarea.
            unsafe { asm!("sti", "pause", "cli") };
        }
        cpu.esperando.fetch_add(rdtsc().wrapping_sub(t), Relaxed);
    }
    cpu.dentro.store(true, Relaxed);
}
/// Sale del núcleo. Con las interrupciones cortadas.
pub fn sal() {
    let n = yo();
    vacia();
    if ticks.load(Relaxed) >= tareas::proxima() {
        tareas::vencidas();
    }
    avisa_a_los_libres(n);
    CPUS[n].dentro.store(false, Relaxed);
    NUCLEO.suelta();
}
/// Si alguien espera para entrar, le deja pasar y vuelve a ponerse a la cola. Solo donde se podría cambiar de tarea.
pub fn cede() {
    if NUCLEO.hay_cola() {
        sal();
        entra();
    }
}
/// Antes de volver de una interrupción o de una llamada.
/// SEGURIDAD: lo llama `isr_return`, en `start.S`, con las interrupciones cortadas y lo que se va a recuperar de la pila.
#[unsafe(no_mangle)]
unsafe extern "C" fn vuelta(r: *const Marco) {
    // SEGURIDAD: `r` está en la pila.
    if unsafe { (*r).cs } & 3 != 0 && CPUS[yo()].dentro.load(Relaxed) {
        sal();
    }
}
/// Para `lx_entry`.
#[unsafe(no_mangle)]
extern "C" fn nucleo_entra() { entra() }

// ------------------------------------------------------------------------------------------------ avisos entre procesadores
/// Con las interrupciones cortadas: son dos escrituras que van juntas.
fn manda(apic: u32, orden: u32) {
    while lapic(cpu::L_ICR) & 1 << 12 != 0 {
        core::hint::spin_loop();
    }
    lapic_pon(cpu::L_ICR_A, apic << 24);
    lapic_pon(cpu::L_ICR, orden);
}
fn avisa(n: usize, vector: u64) { manda(CPUS[n].apic.load(Relaxed), 0x4000 | vector as u32) }
/// Que el procesador `n` entre en el núcleo a mirar si tiene que hacer otra cosa.
pub fn interrumpe(n: usize) { avisa(n, cpu::AVISO) }

/// Hay tareas esperando: se despierta a tantos procesadores sin trabajo como hagan falta.
fn avisa_a_los_libres(n: usize) {
    for _ in 0..tareas::listas() {
        let libres = LIBRES.load(SeqCst) & !bit(n);
        let Some(k) = mejor_libre(libres, activos(), tareas::donde_la_primera(), |k| CPUS[k].grupo.load(Relaxed)) else { return };
        if LIBRES.fetch_and(!bit(k), SeqCst) & bit(k) != 0 {
            interrumpe(k);
        }
    }
}

/// La tabla `raiz` ha cambiado: quien la esté usando tiene que olvidar lo que sabía. Se hace efectivo en `vacia`.
/// Con las interrupciones cortadas (`yo`).
pub fn ha_cambiado(raiz: u64) {
    let n = yo();
    for k in (0..HAY.load(Relaxed)).filter(|k| *k != n && CPUS[*k].cr3.load(Relaxed) == raiz) {
        SUCIOS.fetch_or(bit(k), Relaxed);
    }
}
/// Espera a que los procesadores afectados hayan olvidado. Hasta entonces, un programa podría seguir escribiendo en páginas que ya
/// no son suyas.
pub fn vacia() {
    if SUCIOS.load(Relaxed) == 0 {
        return;
    }
    let f = corta();
    vacia_a(SUCIOS.swap(0, Relaxed));
    repon(f);
}
fn vacia_a(quienes: u64) {
    let quienes = (0..HAY.load(Relaxed)).filter(|k| quienes & bit(*k) != 0);
    for k in quienes.clone() {
        CPUS[k].vaciar.store(true, Release);
        avisa(k, cpu::VACIA);
    }
    for k in quienes {
        let t = rdtsc();
        while CPUS[k].vaciar.load(Acquire) {
            core::hint::spin_loop();
            if rdtsc().wrapping_sub(t) > tsc_khz.load(Relaxed) * 10_000 {
                alto!("el nucleo {k} no contesta");
            }
        }
    }
}
pub fn atiende_vaciado(n: usize) {
    if CPUS[n].vaciar.load(Acquire) {
        cpu::olvida_todo();
        CPUS[n].vaciar.store(false, Release);
    }
}
/// Todos los demás pasan por el núcleo, y con eso ven en orden lo que este ha escrito (`membarrier` de Linux).
#[unsafe(no_mangle)]
extern "C" fn cpus_barrera() {
    let f = corta();
    let n = yo();
    vacia_a((0..HAY.load(Relaxed)).filter(|k| *k != n && CPUS[*k].tarea.load(Relaxed) != CPUS[*k].ociosa.load(Relaxed)).map(bit).sum());
    repon(f);
}

/// El sistema se para: que los demás no sigan por su cuenta.
#[unsafe(no_mangle)]
extern "C" fn cpus_para() {
    corta();
    if HAY.load(Relaxed) > 1 && !PARADOS.swap(true, SeqCst) {
        manda(0, 3 << 18 | 0x4000 | 4 << 8);
    }
}
pub fn nmi() {
    while PARADOS.load(SeqCst) {
        // SEGURIDAD: se queda aquí para siempre, que es lo que se quiere.
        unsafe { asm!("cli", "hlt") };
    }
    // un aviso de la placa; ya se anotará fuera de aquí
    NMIS.fetch_add(1, Relaxed);
}

// ------------------------------------------------------------------------------------------------ reloj
static MUESTRA: AtomicBool = AtomicBool::new(false);

/// Hay algo que solo hace el primer procesador: despertar a quien le toque o recoger el teclado.
fn pendiente() -> bool { ticks.load(Relaxed) >= tareas::proxima() || entrada::ps2_pendiente() }
fn al_dia() {
    if ticks.load(Relaxed) >= tareas::proxima() {
        tareas::vencidas();
    }
    entrada::ps2_poll();
    let n = NMIS.swap(0, Relaxed);
    if n != 0 {
        registro!("cpu: {n} interrupciones NMI sin explicacion");
    }
}

/// Un milisegundo más en este procesador. `true`: se ha entrado en el núcleo viniendo de un programa.
/// SEGURIDAD: lo llama `isr_dispatch` con lo que guardó.
pub unsafe fn tic(r: *const Marco, usuario: bool) -> bool {
    cpu::fin_de_interrupcion();
    let n = yo();
    let cpu = &CPUS[n];
    if n == 0 {
        ticks.fetch_add(1, Relaxed);
    }
    let t = cpu.tarea.load(Relaxed);
    if t.is_null() {
        return false;
    }
    // SEGURIDAD: la tarea que corre aquí no desaparece; `tics` solo lo cambia este procesador. Las funciones de Polen que se
    // llaman sin el cerrojo solo leen datos de la propia tarea, y las muestras las apunta uno cada vez.
    unsafe {
        (&raw mut (*t).tics).write_volatile((*t).tics + 1);
        crate::bus::cuenta(t, n);
        if (&raw const c::lx_sampling).read_volatile() != 0 && !MUESTRA.swap(true, Acquire) {
            c::lx_sample(r);
            MUESTRA.store(false, Release);
        }
        let queda = cpu.cuanto.load(Relaxed) - 1;
        cpu.cuanto.store(queda, Relaxed);
        let turno = queda <= 0 && (tareas::listas() > 0 || n >= activos());
        if usuario {
            let p = (*t).proceso;
            let termina = (&raw const (*p).matado).read_volatile() != 0 || !(*t).lx.is_null() && c::lx_pending() != 0;
            if !(turno || termina || n == 0 && pendiente()) {
                return false;
            }
            // Sin prisa: si hay alguien dentro, ya mirará él las horas al salir, y aquí se prueba otra vez en el próximo tic.
            if NUCLEO.intenta() {
                cpu.dentro.store(true, Relaxed);
            } else if cpu.intentos.fetch_add(1, Relaxed) < 3 {
                return false;
            } else {
                entra();
            }
            cpu.intentos.store(0, Relaxed);
        } else if !cpu.dentro.load(Relaxed) {
            return false; // sin nada que hacer, o esperando el cerrojo
        }
        if n == 0 {
            al_dia();
        }
        if queda <= 0 {
            if (*t).fija != 0 {
                (*t).ceder = 1;
            } else {
                tareas::schedule();
            }
        } else if !usuario && (*t).fija == 0 {
            // un trabajo largo dentro del núcleo: que pasen los que esperan, y que no haya procesadores parados con tareas listas
            if NUCLEO.hay_cola() || tareas::listas() > 0 && LIBRES.load(Relaxed) & !bit(n) != 0 {
                sal();
                entra();
            }
        }
        usuario
    }
}

/// Cuánto lleva en total sin hacer nada, en `ahora`. Va en un solo número para poder leerlo desde otro procesador: el último bit
/// dice si está parado, y entonces lo demás es el total de antes menos la hora a la que se paró.
fn sin_hacer_nada(cpu: &Cpu, ahora: u64) -> u64 {
    let v = cpu.libre.load(Relaxed);
    (if v & 1 != 0 { (v >> 1).wrapping_add(ahora) } else { v >> 1 }) & (u64::MAX >> 1)
}

/// Sin nada que hacer: suelta el cerrojo y para el procesador hasta que haya algo. Vuelve con el cerrojo cogido.
pub fn duerme(n: usize) {
    let cpu = &CPUS[n];
    let trabajo = || n < activos() && tareas::listas() > 0 || n == 0 && pendiente();
    if n != 0 {
        cpu::reloj_anda(false);
    }
    let antes = cpu.libre.load(Relaxed) >> 1;
    let t = rdtsc();
    cpu.libre.store(antes.wrapping_sub(t) << 1 | 1, Relaxed);
    if n < activos() {
        LIBRES.fetch_or(bit(n), SeqCst);
    }
    sal();
    while !trabajo() {
        // SEGURIDAD: «sti» no deja entrar interrupciones hasta después de «hlt»: un aviso que llegue entre medias lo despierta.
        unsafe { asm!("sti", "hlt", "cli") };
        if n < activos() {
            // si alguien lo despertó y otro se le adelantó, vuelve a apuntarse antes de mirar
            LIBRES.fetch_or(bit(n), SeqCst);
        }
    }
    LIBRES.fetch_and(!bit(n), SeqCst);
    cpu.libre.store(antes.wrapping_add(rdtsc().wrapping_sub(t)) << 1, Relaxed);
    if n != 0 {
        cpu::reloj_anda(true);
    }
    entra();
    if n == 0 {
        al_dia();
    }
}

// ------------------------------------------------------------------------------------------------ arranque de los demás
/// Entre el primer procesador y el que arranca, para comparar sus contadores.
static PREGUNTA: AtomicU64 = AtomicU64::new(0);
static RESPUESTA: AtomicU64 = AtomicU64::new(0);
static HORA: AtomicU64 = AtomicU64::new(0);
const ACABA: u64 = u64::MAX;

/// Cuánto hay que desplazar el identificador de un procesador para saber en qué núcleo de verdad está.
fn hilos_por_nucleo() -> u32 {
    let max = cpuid(0, 0)[0];
    let [_, b1, _, d1] = cpuid(1, 0);
    if max >= 11 && cpuid(11, 0)[1] != 0 {
        return cpuid(11, 0)[0] & 31;
    }
    if d1 >> 28 & 1 == 0 || max < 4 {
        return 0;
    }
    let nucleos = (cpuid(4, 0)[0] >> 26) + 1;
    ((b1 >> 16 & 0xFF) / nucleos).max(1).next_power_of_two().trailing_zeros()
}

/// Por aquí entra cada procesador nuevo, en la pila de su tarea ociosa.
extern "C" fn arranca_este() -> ! {
    let n = yo();
    let cpu = &CPUS[n];
    // SEGURIDAD: sus tablas y sus pilas se prepararon antes de despertarlo, y nadie más las toca.
    unsafe {
        memoria::pon_cr3(kernel_cr3.load(Relaxed));
        cpu::prepara(n, cpu.pila.load(Relaxed) as *mut u8);
        cpu::pila_del_nucleo(cpu, base() as u64 + PILA);
    }
    cpu::lapic_prepara();
    cpu.cr3.store(kernel_cr3.load(Relaxed), Relaxed);
    cpu.en_marcha.store(true, Release);
    // el primero pregunta la hora unas cuantas veces
    let mut vista = 0;
    loop {
        let p = PREGUNTA.load(Acquire);
        if p == ACABA {
            break;
        }
        if p != vista {
            HORA.store(rdtsc(), Relaxed);
            RESPUESTA.store(p, Release);
            vista = p;
        }
        core::hint::spin_loop();
    }
    let ajuste = HORA.load(Acquire);
    if ajuste != 0 {
        // SEGURIDAD: adelanta o atrasa el contador de este procesador, que todavía no usa nadie.
        unsafe { cpu::wrmsr(0x10, rdtsc().wrapping_add(ajuste)) };
    }
    cpu.nace.store(rdtsc(), Relaxed);
    RESPUESTA.store(ACABA, Release);
    entra();
    tareas::ocioso(null_mut());
    unreachable!()
}
/// Cuánto va adelantado el contador del procesador nuevo respecto al de este, y con qué duda.
fn compara() -> (i64, u64) {
    let mut mejor = (0, u64::MAX);
    for i in 1..=200 {
        let a = rdtsc();
        PREGUNTA.store(i, Release);
        while RESPUESTA.load(Acquire) != i {
            core::hint::spin_loop();
        }
        let b = rdtsc();
        let duda = b.wrapping_sub(a);
        if duda < mejor.1 {
            mejor = (HORA.load(Relaxed).wrapping_sub(a.wrapping_add(duda / 2)) as i64, duda);
        }
    }
    mejor
}

/// Sitio de los datos dentro de la página en la que arrancan (ver `nucleo_ini` en `start.S`).
const D_GDT: usize = 0xE00;
const D_DATOS: usize = 0xF00;

/// Despierta al procesador `apic`, que será el número `n`.
/// SEGURIDAD: solo al arrancar; `pagina` es suya y ya tiene el código.
unsafe fn arranca(n: usize, apic: u32, pagina: u64) -> bool {
    let cpu = &CPUS[n];
    let t = tareas::nueva_ociosa(n);
    let pilas = memoria::pmm_alloc_contig_al(2 * PILA / PAGINA, 0, PILA / PAGINA);
    if t.is_null() || pilas == 0 {
        return false;
    }
    cpu.apic.store(apic, Relaxed);
    cpu.pila.store(pilas + DMAP, Relaxed);
    cpu.ociosa.store(t, Relaxed);
    cpu.tarea.store(t, Relaxed);
    // SEGURIDAD: de quien llama.
    unsafe {
        let d = vista::<u64>(pagina + D_DATOS as u64);
        d.add(1).write_volatile((*t).pila_fin);
        d.add(2).write_volatile(arranca_este as *const () as u64);
    }
    PREGUNTA.store(0, Relaxed);
    RESPUESTA.store(0, Relaxed);
    HORA.store(0, Relaxed);
    let espera = |us: u64| (0..us / 20).any(|_| { udelay(20); cpu.en_marcha.load(Acquire) });
    manda(apic, 0x4500); // que se ponga a cero
    udelay(10_000);
    for intento in [20_000, 1_000_000] {
        manda(apic, 0x4600 | (pagina >> 12) as u32); // y que empiece en esa página
        if espera(intento) {
            let (dif, duda) = compara();
            HORA.store(if dif.unsigned_abs() > 2 * duda { dif.wrapping_neg() as u64 } else { 0 }, Relaxed);
            PREGUNTA.store(ACABA, Release);
            while RESPUESTA.load(Acquire) != ACABA {
                core::hint::spin_loop();
            }
            if dif.unsigned_abs() > 2 * duda {
                registro!("cpu: el reloj del nucleo {n} iba {dif} vueltas adelantado: corregido");
            }
            return true;
        }
    }
    manda(apic, 0x4500); // que no arranque más tarde, cuando la página ya no sea suya
    udelay(10_000);
    false
}

#[unsafe(no_mangle)]
extern "C" fn cpus_init() {
    let despl = hilos_por_nucleo();
    let mio = lapic(cpu::L_ID) >> 24;
    CPUS[0].apic.store(mio, Relaxed);
    CPUS[0].grupo.store(mio >> despl, Relaxed);
    CPUS[0].nace.store(rdtsc(), Relaxed);
    // SEGURIDAD: la tabla la dejó `acpi_init` a la vista del núcleo, con su largo.
    let madt = unsafe { if c::acpi_madt.is_null() { &[][..] } else { core::slice::from_raw_parts(c::acpi_madt, c::acpi_madt_n as usize) } };
    let otros = || procesadores(madt).filter(|i| *i != mio && *i < 255);
    if otros().next().is_none() {
        registro!("cpu: 1 nucleo");
        return;
    }
    let Some(pagina) = memoria::pagina_baja() else {
        registro!("cpu: 1 nucleo (sin sitio para arrancar los demas)");
        return;
    };
    let tabla = memoria::pmm_alloc_contig(1, 1 << 32);
    if tabla == 0 {
        return;
    }
    let mut n = 1;
    // SEGURIDAD: la página baja no la usa nadie (no entra en el reparto) y se devuelve como estaba. La tabla es nueva: lo del
    // núcleo más esa página, en su misma dirección.
    unsafe {
        let p = vista::<u8>(pagina);
        let mut antes = [0u8; PAGINA as usize];
        antes.as_mut_ptr().copy_from_nonoverlapping(p, antes.len());
        vista::<u64>(tabla).write_bytes(0, 256);
        vista::<u64>(tabla).add(256).copy_from_nonoverlapping(vista::<u64>(kernel_cr3.load(Relaxed)).add(256), 256);
        if memoria::vm_map(tabla, pagina, pagina, PTE_W | PTE_AJENA) != 0 {
            return;
        }
        let (ini, fin) = (&raw const c::nucleo_ini, &raw const c::nucleo_fin);
        let largo = fin as usize - ini as usize;
        assert!(largo <= D_GDT);
        p.copy_from_nonoverlapping(ini, largo);
        let g = p.add(D_GDT).cast::<u64>();
        for (k, v) in [0, 0x00AF_9A00_0000_FFFF, 0x00CF_9200_0000_FFFF, 0x00CF_9A00_0000_FFFF].into_iter().enumerate() {
            g.add(k).write_unaligned(v);
        }
        p.add(D_GDT + 0x30).cast::<u16>().write_unaligned(31);
        p.add(D_GDT + 0x32).cast::<u32>().write_unaligned(pagina as u32 + D_GDT as u32);
        p.add(D_DATOS).cast::<u64>().write_unaligned(tabla);
        p.add(D_DATOS + 0x18).cast::<u32>().write_unaligned(cpu::con_nx() as u32);
        for id in otros() {
            if n == MAX {
                registro!("cpu: hay mas nucleos de los {MAX} que se pueden usar");
                break;
            }
            CPUS[n].grupo.store(id >> despl, Relaxed);
            let f = corta();
            let bien = arranca(n, id, pagina);
            if bien {
                n += 1;
                HAY.store(n, SeqCst);
            }
            repon(f);
            if !bien {
                registro!("cpu: el nucleo {id} no arranca");
            }
        }
        p.copy_from_nonoverlapping(antes.as_ptr(), antes.len());
        memoria::vm_free_space(tabla);
    }
    cpus_usa(0);
    let enteros = (0..n).filter(|k| (0..*k).all(|j| CPUS[j].grupo.load(Relaxed) != CPUS[*k].grupo.load(Relaxed))).count();
    registro!("cpu: {n} nucleos en marcha ({enteros} con {} hilos cada uno)", n / enteros.max(1));
}

// ------------------------------------------------------------------------------------------------ para los programas
/// Cuántos procesadores ven los programas.
#[unsafe(no_mangle)]
extern "C" fn cpus_activos() -> i32 { activos() as i32 }
/// En cuál se está ahora.
#[unsafe(no_mangle)]
extern "C" fn cpus_yo() -> i32 { yo() as i32 }
/// Usa solo `n` procesadores (0: todos). Devuelve cuántos quedan.
#[unsafe(no_mangle)]
extern "C" fn cpus_usa(n: i32) -> i32 {
    let hay = HAY.load(Relaxed);
    let n = if n <= 0 { hay } else { hay.min(n as usize) };
    let f = corta();
    ACTIVOS.store(n, SeqCst);
    LIBRES.fetch_and(u64::MAX >> (64 - n), SeqCst);
    let yo = yo();
    for k in (0..hay).filter(|k| *k != yo) {
        interrumpe(k); // los que sobran, que suelten lo que hacen; los que vuelven, que se apunten
    }
    repon(f);
    n as i32
}
/// Para el monitor. `o[0]`: microsegundos desde un origen cualquiera; después, dos por procesador: cuánto lleva trabajando y
/// cuánto de eso ha sido esperar para entrar en el núcleo. Devuelve cuántos hay en marcha.
/// SEGURIDAD: sitio para `max` números.
#[unsafe(no_mangle)]
unsafe extern "C" fn cpus_info(o: *mut u64, max: i32) -> i32 {
    let hay = HAY.load(Relaxed);
    let us = |t: u64| t / (tsc_khz.load(Relaxed) / 1000).max(1);
    let ahora = rdtsc();
    let pon = |k: usize, v: u64| if k < max.max(0) as usize {
        // SEGURIDAD: de quien llama.
        unsafe { o.add(k).write(v) }
    };
    pon(0, us(ahora));
    for (k, c) in CPUS[..hay].iter().enumerate() {
        pon(1 + 2 * k, us(ahora.saturating_sub(c.nace.load(Relaxed)).saturating_sub(sin_hacer_nada(c, ahora))));
        pon(2 + 2 * k, us(c.esperando.load(Relaxed)));
    }
    hay as i32
}
/// Los programas de Linux están parados (`lx_ice`): espera a que ninguno siga corriendo en otro procesador.
#[unsafe(no_mangle)]
extern "C" fn cpus_hielo() {
    loop {
        let f = corta();
        let n = yo();
        // SEGURIDAD: con el cerrojo, la tarea de cada procesador no cambia.
        let sueltas = (0..HAY.load(Relaxed)).filter(|k| *k != n && unsafe { tareas::parada(CPUS[*k].tarea.load(Relaxed)) }).inspect(|k| interrumpe(*k)).count();
        repon(f);
        if sueltas == 0 {
            return;
        }
        tareas::msleep(1);
    }
}
