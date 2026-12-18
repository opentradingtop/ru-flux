//! El procesador: registros, tablas de interrupciones, el reloj y qué hacer en cada interrupción o excepción. Sustituye a
//! `kernel/cpu.c`. Lo que reparte el trabajo entre varios procesadores está en `nucleos.rs`.
use crate::c::{self, Marco, PAGINA, USUARIO_FIN};
use crate::memoria::{self, ioremap};
use crate::nucleos::{self, entra, yo, Cpu, CPUS, PILA};
use crate::procesos::{self, nombre};
use crate::{alto, puertos, registro, tareas};
use core::arch::asm;
use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, Ordering::*};

/// Milisegundos desde el arranque. Solo los suma el primer procesador.
#[unsafe(no_mangle)]
pub static ticks: AtomicU64 = AtomicU64::new(0);
/// Vueltas por milisegundo del contador del procesador.
#[unsafe(no_mangle)]
pub static tsc_khz: AtomicU64 = AtomicU64::new(0);
/// El bit de «no ejecutar» de las tablas de páginas, si el procesador lo tiene.
#[unsafe(no_mangle)]
static cpu_nx: AtomicU64 = AtomicU64::new(0);
#[unsafe(no_mangle)]
static cpu_brand: Compartido<[u8; 49]> = Compartido(UnsafeCell::new([0; 49]));

pub fn con_nx() -> bool { cpu_nx.load(Relaxed) != 0 }

/// Datos que se escriben al arrancar, cuando solo corre un procesador, y después solo se leen.
#[repr(transparent)]
pub struct Compartido<T>(pub UnsafeCell<T>);
// SEGURIDAD: lo dicho: quien escribe responde de hacerlo antes de que haya nadie más.
unsafe impl<T> Sync for Compartido<T> {}

/// Números de interrupción propios: el reloj, «mira si tienes algo que hacer» y «olvida las traducciones de memoria».
pub const RELOJ: u64 = 0x20;
pub const AVISO: u64 = 0x21;
pub const VACIA: u64 = 0x22;
const LLAMADA: u64 = 0x40;

// ------------------------------------------------------------------------------------------------ registros
pub fn rdtsc() -> u64 {
    let (a, d): (u32, u32);
    // SEGURIDAD: solo lee el contador.
    unsafe { asm!("rdtsc", out("eax") a, out("edx") d, options(nomem, nostack, preserves_flags)) };
    (d as u64) << 32 | a as u64
}
/// SEGURIDAD: el registro tiene que existir.
pub unsafe fn rdmsr(m: u32) -> u64 {
    let (a, d): (u32, u32);
    unsafe { asm!("rdmsr", in("ecx") m, out("eax") a, out("edx") d, options(nomem, nostack, preserves_flags)) };
    (d as u64) << 32 | a as u64
}
/// SEGURIDAD: cambia cómo funciona el procesador: hay que saber qué hace ese registro.
pub unsafe fn wrmsr(m: u32, v: u64) {
    unsafe { asm!("wrmsr", in("ecx") m, in("eax") v as u32, in("edx") (v >> 32) as u32, options(nostack, preserves_flags)) }
}
pub fn cpuid(hoja: u32, sub: u32) -> [u32; 4] { let r = core::arch::x86_64::__cpuid_count(hoja, sub); [r.eax, r.ebx, r.ecx, r.edx] }
fn cr2() -> u64 {
    let v;
    // SEGURIDAD: solo lee un registro.
    unsafe { asm!("mov {}, cr2", out(reg) v, options(nomem, nostack, preserves_flags)) };
    v
}
/// Corta las interrupciones. Devuelve cómo estaban, para `repon`.
pub fn corta() -> u64 {
    let f;
    // SEGURIDAD: lee las banderas y corta las interrupciones.
    unsafe { asm!("pushfq", "pop {}", "cli", out(reg) f) };
    f
}
pub fn repon(f: u64) {
    if f & 0x200 != 0 {
        permite();
    }
}
pub fn permite() {
    // SEGURIDAD: el núcleo aguanta interrupciones siempre que las permite; quien llama sabe que aquí toca.
    unsafe { asm!("sti") };
}

pub const FS_BASE: u32 = 0xC000_0100;
pub const GS_BASE: u32 = 0xC000_0101;
const GS_NUCLEO: u32 = 0xC000_0102;

// ------------------------------------------------------------------------------------------------ coma flotante
#[repr(C, align(16))]
struct Fx([u8; 512]);
static FX: Compartido<Fx> = Compartido(UnsafeCell::new(Fx([0; 512])));
/// SEGURIDAD: 512 bytes en un múltiplo de 16.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fpu_save(p: *mut c_void) { unsafe { asm!("fxsave64 [{}]", in(reg) p, options(nostack, preserves_flags)) } }
/// SEGURIDAD: lo guardado con `fpu_save`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fpu_load(p: *const c_void) { unsafe { asm!("fxrstor64 [{}]", in(reg) p, options(nostack, preserves_flags)) } }
/// SEGURIDAD: sitio para 512 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fpu_init_state(p: *mut c_void) { unsafe { p.cast::<u8>().copy_from_nonoverlapping(FX.0.get().cast(), 512) } }

// ------------------------------------------------------------------------------------------------ tablas de cada procesador
#[repr(C, packed)]
pub struct Tss { r0: u32, rsp: [u64; 3], r1: u64, ist: [u64; 7], r2: u64, r3: u16, puertos: u16 }
#[repr(C)]
pub struct Tablas { gdt: [u64; 9], tss: Tss }
impl Tablas {
    pub const VACIAS: Tablas = Tablas { gdt: [0; 9], tss: Tss { r0: 0, rsp: [0; 3], r1: 0, ist: [0; 7], r2: 0, r3: 0, puertos: 0 } };
}
#[repr(C, packed)]
struct Puntero { tope: u16, base: u64 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Puerta { lo: u16, sel: u16, ist: u8, tipo: u8, medio: u16, hi: u32, cero: u32 }
static IDT: Compartido<[Puerta; 256]> = Compartido(UnsafeCell::new([Puerta { lo: 0, sel: 0, ist: 0, tipo: 0, medio: 0, hi: 0, cero: 0 }; 256]));
/// Pilas del primer procesador para lo que puede llegar con la pila normal estropeada.
#[repr(C, align(32768))]
pub struct Pila([u8; PILA as usize]);
static PILAS_0: Compartido<[Pila; 2]> = Compartido(UnsafeCell::new([const { Pila([0; PILA as usize]) }; 2]));

/// En qué pila entran las interrupciones y las llamadas que lleguen desde un programa.
pub fn pila_del_nucleo(cpu: &Cpu, v: u64) {
    cpu.pila.store(v, Relaxed);
    // SEGURIDAD: cada procesador cambia solo las suyas, con las interrupciones cortadas.
    unsafe { (&raw mut (*cpu.tablas.get()).tss.rsp[0]).write_unaligned(v) };
}

/// Pone los registros y tablas de este procesador. `pilas`: dos de `PILA` bytes, en un múltiplo de `PILA`.
/// SEGURIDAD: una vez por procesador, al arrancar.
pub unsafe fn prepara(n: usize, pilas: *mut u8) {
    let cpu = &CPUS[n];
    // SEGURIDAD: las tablas son de este procesador y todavía no las usa. Los valores son los de siempre (los de `kernel/cpu.c`).
    unsafe {
        let t = cpu.tablas.get();
        let base = &raw const (*t).tss as u64;
        let l = size_of::<Tss>() as u64 - 1;
        // núcleo: código y datos; programas: código de 32 bits (los .exe de Néctar), datos y código de 64
        (*t).gdt = [0, 0x00AF_9A00_0000_FFFF, 0x00CF_9200_0000_FFFF, 0x00CF_FA00_0000_FFFF, 0x00CF_F200_0000_FFFF, 0x00AF_FA00_0000_FFFF,
            l | (base & 0xFF_FFFF) << 16 | 0x89 << 40 | (base >> 24 & 0xFF) << 56, base >> 32, 0];
        let mut tss = Tss { puertos: size_of::<Tss>() as u16, ..Tablas::VACIAS.tss };
        for k in 0..2 {
            let p = pilas.add(k * PILA as usize);
            p.cast::<u64>().write(0);
            p.cast::<u64>().add(1).write(n as u64);
            tss.ist[k] = p as u64 + PILA;
        }
        (&raw mut (*t).tss).write(tss);
        let gdt = Puntero { tope: size_of::<[u64; 9]>() as u16 - 1, base: &raw const (*t).gdt as u64 };
        c::load_gdt((&raw const gdt).cast());
        let idt = Puntero { tope: size_of::<[Puerta; 256]>() as u16 - 1, base: IDT.0.get() as u64 };
        asm!("lidt [{}]", in(reg) &raw const idt);
        // coma flotante. Sin XSAVE: al cambiar de tarea solo se guarda el estado de SSE, y algún UEFI lo deja puesto
        let mut v: u64;
        asm!("mov {}, cr0", out(reg) v);
        asm!("mov cr0, {}", in(reg) v & !(4 | 1 << 29 | 1 << 30) | 2 | 32 | 1 << 16);
        asm!("mov {}, cr4", out(reg) v);
        asm!("mov cr4, {}", in(reg) v & !(1 << 18) | 3 << 9);
        asm!("fninit");
        let modo = 0x1F80u32;
        asm!("ldmxcsr [{}]", in(reg) &raw const modo);
        // la entrada 1 de los tipos de memoria: juntar escrituras, para la pantalla
        wrmsr(0x277, rdmsr(0x277) & !0xFF00 | 1 << 8);
        // la instrucción syscall: la usan los programas de Linux
        let nx = con_nx();
        wrmsr(0xC000_0080, rdmsr(0xC000_0080) | 1 | (nx as u64) << 11);
        wrmsr(0xC000_0081, 0x18 << 48 | 0x08 << 32);
        wrmsr(0xC000_0082, c::lx_entry as *const () as u64);
        wrmsr(0xC000_0084, 0x4_7700);
        wrmsr(GS_BASE, 0);
        wrmsr(GS_NUCLEO, cpu as *const Cpu as u64);
    }
}

#[unsafe(no_mangle)]
extern "C" fn cpu_init() {
    // SEGURIDAD: al arrancar, con un solo procesador y las interrupciones cortadas.
    unsafe {
        let idt = &mut *IDT.0.get();
        for (n, p) in idt.iter_mut().enumerate() {
            let a = &raw const c::isr_table as u64 + n as u64 * 16;
            let ist = match n { 2 => 1, 8 => 2, _ => 0 };
            let tipo = if n as u64 == LLAMADA { 0xEE } else { 0x8E };
            *p = Puerta { lo: a as u16, sel: 8, ist, tipo, medio: (a >> 16) as u16, hi: (a >> 32) as u32, cero: 0 };
        }
        if cpuid(0x8000_0001, 0)[3] >> 20 & 1 != 0 {
            cpu_nx.store(1 << 63, Relaxed);
        }
        prepara(0, PILAS_0.0.get().cast());
        CPUS[0].dentro.store(nucleos::primero(), Relaxed);
        fpu_save(FX.0.get().cast());
        let mut m = [0u8; 48];
        for (i, t) in m.chunks_exact_mut(4).enumerate() {
            t.copy_from_slice(&cpuid(0x8000_0002 + i as u32 / 4, 0)[i % 4].to_le_bytes());
        }
        let ini = m.iter().position(|b| *b != b' ').unwrap_or(0);
        (&mut *cpu_brand.0.get())[..48 - ini].copy_from_slice(&m[ini..]);
    }
}

// ------------------------------------------------------------------------------------------------ reloj
static LAPIC: AtomicPtr<u32> = AtomicPtr::new(null_mut());
static CUENTA: AtomicU32 = AtomicU32::new(0);
pub const L_ID: usize = 0x20;
pub const L_ICR: usize = 0x300;
pub const L_ICR_A: usize = 0x310;
const L_EOI: usize = 0xB0;
const L_CUENTA: usize = 0x380;

/// Un registro del controlador de interrupciones de este procesador: cada uno ve el suyo en la misma dirección.
fn reg(r: usize) -> *mut u32 { LAPIC.load(Relaxed).wrapping_byte_add(r) }
pub fn lapic(r: usize) -> u32 {
    // SEGURIDAD: registros del LAPIC, que se asignan en `timer_init`.
    unsafe { reg(r).read_volatile() }
}
pub fn lapic_pon(r: usize, v: u32) {
    if !LAPIC.load(Relaxed).is_null() {
        // SEGURIDAD: como arriba.
        unsafe { reg(r).write_volatile(v) };
    }
}
pub fn fin_de_interrupcion() { lapic_pon(L_EOI, 0) }
/// Enciende el LAPIC de este procesador y deja puesto su reloj, parado.
pub fn lapic_prepara() {
    // SEGURIDAD: registros de siempre; el LAPIC se usa por memoria.
    unsafe { wrmsr(0x1B, rdmsr(0x1B) | 0x800) };
    for (r, v) in [(0xF0, 0x1FF), (0x80, 0), (0x320, 0x10000), (0x3E0, 3), (L_CUENTA, 0)] {
        lapic_pon(r, v);
    }
}
pub fn reloj_anda(si: bool) {
    if si {
        lapic_pon(0x320, RELOJ as u32 | 1 << 17);
    }
    lapic_pon(L_CUENTA, if si { CUENTA.load(Relaxed) } else { 0 });
}

#[unsafe(no_mangle)]
pub extern "C" fn udelay(us: u64) {
    let (s, n) = (rdtsc(), us * match tsc_khz.load(Relaxed) { 0 => 1_000_000, k => k } / 1000);
    while rdtsc().wrapping_sub(s) < n {
        core::hint::spin_loop();
    }
}
#[unsafe(no_mangle)]
extern "C" fn mdelay_busy(ms: u64) { udelay(ms * 1000) }

/// Espera 10 ms con el temporizador de siempre (PIT) o, en los equipos que ya no lo tienen, con el de ACPI. Devuelve cuánto
/// corrieron en ese tiempo el LAPIC y el contador del procesador.
/// SEGURIDAD: al arrancar; usa los puertos de esos aparatos.
unsafe fn mide() -> Option<(u64, u64, &'static str)> {
    use puertos::{escribe, lee, lee32};
    unsafe {
        for (p, v) in [(0x61, lee(0x61) & 0xFD | 1), (0x43, 0xB0), (0x42, 11932u16 as u8), (0x42, (11932u16 >> 8) as u8)] {
            escribe(p, v);
        }
        lee(0x61);
        escribe(0x61, lee(0x61) & 0xFD);
        escribe(0x61, lee(0x61) | 1);
        lapic_pon(L_CUENTA, u32::MAX);
        let t = rdtsc();
        if (0..2_000_000).any(|_| lee(0x61) & 0x20 != 0) {
            return Some(((u32::MAX - lapic(0x390)) as u64, rdtsc() - t, "PIT"));
        }
        let p = u16::try_from(c::acpi_pm_tmr).ok().filter(|p| *p != 0)?;
        lapic_pon(L_CUENTA, u32::MAX);
        let (t, a) = (rdtsc(), lee32(p));
        (0..5_000_000).any(|_| lee32(p).wrapping_sub(a) & 0xFF_FFFF >= 35795).then(|| ((u32::MAX - lapic(0x390)) as u64, rdtsc() - t, "ACPI"))
    }
}
#[unsafe(no_mangle)]
extern "C" fn timer_init() {
    // SEGURIDAD: al arrancar, con las interrupciones cortadas. El controlador antiguo (PIC) se queda callado: los aparatos se
    // atienden preguntándoles.
    let medida = unsafe {
        for (p, v) in [(0x20, 0x11), (0xA0, 0x11), (0x21, 0x50), (0xA1, 0x58), (0x21, 4), (0xA1, 2), (0x21, 1), (0xA1, 1), (0x21, 0xFF), (0xA1, 0xFF)] {
            puertos::escribe(p, v);
        }
        LAPIC.store(ioremap(rdmsr(0x1B) & 0xFFFF_F000, PAGINA).cast(), Relaxed);
        lapic_prepara();
        mide()
    };
    lapic_pon(L_CUENTA, 0);
    let (lap, tsc, con) = medida.filter(|m| m.0 >= 1000).unwrap_or((625_000, 20_000_000, "valores por defecto"));
    tsc_khz.store(tsc / 10, Relaxed);
    CUENTA.store((lap / 10) as u32, Relaxed); // un milisegundo
    registro!("timer: calibrado con {con}");
    registro!("timer: LAPIC {lap} ticks/10ms, TSC {} MHz", tsc / 10_000);
    reloj_anda(true);
}

// ------------------------------------------------------------------------------------------------ interrupciones
const FALLOS: [&str; 20] = ["division", "debug", "NMI", "breakpoint", "overflow", "bound", "opcode invalido", "sin FPU", "doble fallo", "?", "TSS",
    "segmento", "pila", "proteccion general", "fallo de pagina", "?", "FPU", "alineacion", "machine check", "SIMD"];

/// Todas las interrupciones, excepciones y llamadas de programas pasan por aquí, con las interrupciones cortadas. A la salida,
/// `start.S` llama a `nucleos::vuelta`.
/// SEGURIDAD: lo llama `isr_common` con lo que acaba de guardar en la pila.
#[unsafe(no_mangle)]
unsafe extern "C" fn isr_dispatch(r: *mut Marco) {
    // SEGURIDAD: `r` es de esta interrupción. Las funciones en C se llaman con el cerrojo del núcleo.
    unsafe {
        let (v, usuario) = ((*r).vec, (*r).cs & 3 != 0);
        let dir = if v == 14 { cr2() } else { 0 };
        match v {
            2 => return nucleos::nmi(),
            8 => {
                // la pila ya no vale: se llega aquí con otra
                let t = CPUS[yo()].tarea.load(Relaxed);
                let agotada = !t.is_null() && !tareas::pila_sana(t);
                alto!("{} rip={:#x} rsp={:#x} tarea={} nucleo={}", if agotada { "pila del nucleo agotada" } else { "excepcion doble fallo" }, (*r).rip, (*r).rsp, nombre_de(t), yo());
            }
            RELOJ => { if !nucleos::tic(r, usuario) { return } }
            AVISO => {
                fin_de_interrupcion();
                if !usuario { return }   // estaba sin nada que hacer o esperando: ya lo mirará
                entra();
                tareas::turno_nuevo();
            }
            VACIA => { fin_de_interrupcion(); return nucleos::atiende_vaciado(yo()) }
            0xFF => return,
            LLAMADA => {
                entra();
                let t = tareas::tarea();
                if !(*t).lx.is_null() && c::lx_foreign() != 0 {
                    // un programa de Linux no puede usar las llamadas propias
                    (*r).vec = 13;
                    c::lx_trap(r, 0);
                    return;
                }
                permite();
                let v = c::syscall_dispatch(r);
                (*r).rax = v;
                corta();
            }
            0..32 => {
                if usuario {
                    entra();
                } else if !CPUS[yo()].dentro.load(Relaxed) {
                    alto!("excepcion {} ({v}) fuera de sitio rip={:#x} dir={dir:#x} nucleo={}", FALLOS.get(v as usize).unwrap_or(&"?"), (*r).rip, yo());
                }
                if !excepcion(r, usuario, dir) { return }
            }
            _ => return fin_de_interrupcion(),
        }
        if usuario {
            let t = tareas::tarea();
            if !(*t).proceso.is_null() && (*(*t).proceso).matado != 0 {
                permite();
                procesos::proc_exit(-9);
            }
            if !(*t).lx.is_null() {
                c::lx_return(r);
            }
        }
    }
}
/// `true`: queda por mirar si el programa tiene señales o tiene que terminar.
/// SEGURIDAD: como `isr_dispatch`, ya con el cerrojo.
unsafe fn excepcion(r: *mut Marco, usuario: bool, dir: u64) -> bool {
    unsafe {
        let (v, t) = ((*r).vec, tareas::tarea());
        let linux = !t.is_null() && !(*t).proceso.is_null() && !(*(*t).proceso).lx.is_null();
        if v == 14 {
            if (*r).err & 1 == 0 && procesos::vm_fault(dir) != 0 {
                return false;
            }
            if linux && dir < USUARIO_FIN {
                if c::lx_page(r, dir) != 0 {
                    return true;
                }
                // copiando entre el núcleo y el programa: la copia devuelve un error
                if !usuario && (c::ucopy as *const () as u64..&raw const c::ucopy_end as u64).contains(&(*r).rip) {
                    (*r).rip = &raw const c::ucopy_err as u64;
                    return false;
                }
                if usuario && c::lx_trap(r, dir) != 0 {
                    return true;
                }
            }
            if usuario {
                registro!("[{}] fallo de pagina en {dir:#x} rip={:#x} err={:x}: proceso terminado", nombre_de(t), (*r).rip, (*r).err);
                permite();
                procesos::proc_exit(-11);
            }
            alto!("fallo de pagina kernel addr={dir:#x} rip={:#x} err={:x} tarea={} nucleo={}", (*r).rip, (*r).err, nombre_de(t), yo());
        }
        let que = FALLOS.get(v as usize).unwrap_or(&"?");
        if usuario {
            if !(*t).lx.is_null() && c::lx_trap(r, 0) != 0 {
                return true;
            }
            registro!("[{}] excepcion {que} rip={:#x}: proceso terminado", nombre_de(t), (*r).rip);
            permite();
            procesos::proc_exit(-(v as i32));
        }
        alto!("excepcion {que} ({v}) rip={:#x} err={:x} rsp={:#x} tarea={} nucleo={}", (*r).rip, (*r).err, (*r).rsp, nombre_de(t), yo());
    }
}
/// SEGURIDAD: una tarea viva o nada.
unsafe fn nombre_de<'a>(t: *const c::Tarea) -> &'a str { if t.is_null() { "?" } else { unsafe { nombre(&(*t).nombre) } } }

/// Hace que este procesador vuelva a mirar todas las tablas de páginas.
pub fn olvida_todo() {
    // SEGURIDAD: deja la misma tabla que había.
    unsafe { memoria::pon_cr3(memoria::cr3()) }
}

const _: () = assert!(size_of::<Tss>() == 104 && size_of::<Puerta>() == 16 && size_of::<Pila>() == PILA as usize);
