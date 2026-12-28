//! Lo que el núcleo en Rust usa todavía del núcleo en C. Las medidas se comprueban aquí y en `kernel/puente.c`.
use core::ffi::{c_char, c_void};
use core::mem::offset_of;
use core::ptr::NonNull;
use ru_nucleos::Lazo;
use ru_ventanas::{Evento, Info, Pedido, Tema};

/// `task_t`: una tarea (un hilo). Solo la toca quien tiene el cerrojo del núcleo, salvo lo que se dice.
#[repr(C)]
pub struct Tarea {
    pub rsp: u64,
    pub tid: u32,
    /// `LISTA`, `DORMIDA` o `MUERTA`.
    pub estado: i32,
    pub nombre: [u8; 32],
    /// Nulo en las tareas del propio núcleo.
    pub proceso: *mut Proceso,
    /// A qué tic hay que despertarla (0: a ninguno).
    pub despierta: u64,
    pub pila: *mut u8,
    pub pila_fin: u64,
    pub fx_sitio: [u8; 528],
    pub fx: *mut u8,
    /// La siguiente en la lista de todas, que es un anillo.
    pub sigue: *mut Tarea,
    pub sucesos: [Evento; SUCESOS],
    pub ev_lee: u32,
    pub ev_pone: u32,
    pub ev_espera: i32,
    /// Milisegundos de procesador. Los suma el núcleo que la está corriendo, sin cerrojo.
    pub tics: u64,
    pub fs_base: u64,
    pub gs_base: u64,
    pub fs: u16,
    pub gs: u16,
    /// Usa bases FS y GS propias (Néctar y Polen).
    pub con_bases: u8,
    /// Dentro del núcleo no se le quita el procesador (Polen).
    pub fija: u8,
    /// Se le acabó el turno siendo `fija`: cederá al salir.
    pub ceder: u8,
    /// Datos de hilo de Linux.
    pub lx: *mut c_void,
    // --- de aquí abajo solo lo usa el planificador de Ru Flux
    pub lazo: Lazo<NonNull<Tarea>>,
    /// En qué procesador está corriendo, o -1.
    pub en: i32,
    /// En cuál corrió la última vez.
    pub antes: i32,
    /// El cerrojo que espera.
    pub espera: *const MutexC,
    /// Cuántos cerrojos tiene cogidos.
    pub candados: u32,
    /// Ciclos trabajados y ciclos esperando a la memoria, si alguien lo está mirando (`bus.rs`).
    pub ciclos: u64,
    pub parados: u64,
}
pub const SUCESOS: usize = 128;
pub const LISTA: i32 = 0;
pub const DORMIDA: i32 = 1;
pub const MUERTA: i32 = 2;

pub const ARCHIVOS: usize = 32;
pub const ZONAS: usize = 48;
/// `vrange_t`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rango { pub lo: u64, pub hi: u64 }
/// `proc_t`
#[repr(C)]
pub struct Proceso {
    pub pid: i32,
    pub nombre: [u8; 32],
    pub cr3: u64,
    pub monton: u64,
    pub monton_ini: u64,
    pub pila_lo: u64,
    pub pila_hi: u64,
    pub archivos: [*mut c_void; ARCHIVOS],
    /// Tiene que terminar. Se lee sin cerrojo.
    pub matado: i32,
    pub hilos: i32,
    pub args: [u8; 1024],
    pub paginas: u64,
    pub salida: i32,
    pub img_lo: u64,
    pub img_hi: u64,
    pub zonas: [Rango; ZONAS],
    pub nzonas: i32,
    pub lx: *mut c_void,
    /// Milisegundos de procesador de los hilos que ya han terminado.
    pub idos: u64,
    /// Es de los que trae el sistema (`/rd/bin`), no uno de la memoria que se llame igual; con un 2, además, una página web (`kernel/jaula.c`).
    pub fabrica: i32,
    /// Quien lo lanzó.
    pub padre: i32,
}
/// `zproc_t`
#[repr(C)]
pub struct InfoProceso { pub pid: i32, pub hilos: i32, pub nombre: [u8; 32], pub kb: u64, pub cpu: u64 }
/// `regs_t`: lo que había en el procesador al entrar en el núcleo.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Marco {
    pub r15: u64, pub r14: u64, pub r13: u64, pub r12: u64, pub r11: u64, pub r10: u64, pub r9: u64, pub r8: u64,
    pub rbp: u64, pub rdi: u64, pub rsi: u64, pub rdx: u64, pub rcx: u64, pub rbx: u64, pub rax: u64,
    pub vec: u64, pub err: u64,
    pub rip: u64, pub cs: u64, pub banderas: u64, pub rsp: u64, pub ss: u64,
}
/// `inev_t`: 1 tecla, 2 ratón que se mueve, 3 ratón en un sitio, 4 mando de juegos.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entrada { pub clase: i32, pub a: i32, pub b: i32, pub c: i32, pub d: i32 }
/// `mutex_t`
#[repr(C)]
pub struct MutexC { pub duenio: *mut Tarea, pub hondo: i32, pub esperan: i32 }
/// `bootinfo_t`: lo que deja dicho el cargador.
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Arranque {
    magia: u64,
    pub fb: u64, pub fb_an: u32, pub fb_al: u32, pub fb_paso: u32, pub fb_bpp: u32,
    pub mapa: u64, pub tramos: u32, pub modo: u32,
    pub nucleo: u64, nucleo_n: u64, pub initrd: u64, pub initrd_n: u64, rsdp: u64, pub arena: u64, pub arena_n: u64,
    pub fb_rgb: u32, serie: u32, panel: [u16; 2],
    smbios: u64, pub apple: u32, leido: u32, tics: [u64; 4],
}

const _: () = assert!(offset_of!(Tarea, nombre) == 16 && offset_of!(Tarea, proceso) == 48 && offset_of!(Tarea, fx) == 608 && offset_of!(Tarea, ev_lee) == 4720);
const _: () = assert!(offset_of!(Tarea, tics) == 4736 && offset_of!(Tarea, con_bases) == 4764 && offset_of!(Tarea, ceder) == 4766 && offset_of!(Tarea, lazo) == 4776 && size_of::<Tarea>() == 4840);
const _: () = assert!(offset_of!(Proceso, nombre) == 4 && offset_of!(Proceso, cr3) == 40 && offset_of!(Proceso, archivos) == 80 && offset_of!(Proceso, matado) == 336);
const _: () = assert!(offset_of!(Proceso, paginas) == 1368 && offset_of!(Proceso, zonas) == 1400 && offset_of!(Proceso, lx) == 2176 && offset_of!(Proceso, idos) == 2184 && offset_of!(Proceso, fabrica) == 2192 && offset_of!(Proceso, padre) == 2196 && size_of::<Proceso>() == 2200);
const _: () = assert!(size_of::<Marco>() == 176 && size_of::<InfoProceso>() == 56);

/// `zmount_t`: un disco montado, como lo da `vfs_mounts`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Montado {
    pub nombre: [u8; 16],
    pub tipo: [u8; 8],
    pub etiqueta: [u8; 16],
    pub total: u64,
    pub libre: u64,
    pub aparato: [u8; 16],
    pub solo_lectura: u32,
    pub relleno: u32,
}
const _: () = assert!(offset_of!(Montado, total) == 40 && offset_of!(Montado, aparato) == 56 && size_of::<Montado>() == 80);
const _: () = assert!(size_of::<MutexC>() == 16 && size_of::<Entrada>() == 20 && size_of::<Evento>() == 32 && size_of::<Pedido>() == 32);
const _: () = assert!(size_of::<Info>() == 112 && offset_of!(Info, lienzo) == 32 && offset_of!(Info, titulo) == 40 && offset_of!(Info, pid) == 104);
const _: () = assert!(size_of::<Tema>() == 108 && offset_of!(Pedido, titulo) == 24);
const _: () = assert!(offset_of!(Arranque, fb) == 8 && offset_of!(Arranque, fb_bpp) == 28 && offset_of!(Arranque, fb_rgb) == 104 && offset_of!(Arranque, mapa) == 32 && offset_of!(Arranque, arena) == 88 && offset_of!(Arranque, apple) == 124 && offset_of!(Arranque, tics) == 132 && size_of::<Arranque>() == 164);

/// `blkdev_t`: un disco o una parte de él.
#[repr(C)]
pub struct Bloque {
    pub nombre: [u8; 16],
    /// Cuánto mide un sector, y cuántos hay.
    pub sector: u32,
    pub sectores: u64,
    /// Lo que sea del controlador.
    pub mio: *mut c_void,
    desde: u64,
    padre: *mut Bloque,
    pub lee: Option<unsafe extern "C" fn(*mut Bloque, u64, u32, *mut c_void) -> i32>,
    pub escribe: Option<unsafe extern "C" fn(*mut Bloque, u64, u32, *const c_void) -> i32>,
    pub se_quita: i32,
    pub modelo: [u8; 41],
    cerrojo: MutexC,
    presente: i32,
    paso: *mut u8,
    /// Cuántos sectores de una vez.
    pub maximo: u32,
    pub vacia: Option<unsafe extern "C" fn(*mut Bloque) -> i32>,
    escrituras: u64,
    /// Lo de esperar a un disco que se ha ido: es cosa de `kernel/blk.c`.
    ausente: i32, firma: u32, ido: u64, hasta: u64, limpio: u64, es: *mut Bloque,
}
/// `netdev_t`: una tarjeta de red.
#[repr(C)]
pub struct TarjetaRed {
    pub nombre: [u8; 8],
    pub mac: [u8; 6],
    pub mio: *mut c_void,
    pub arriba: i32,
    pub tipo: *const c_char,
    pub manda: Option<unsafe extern "C" fn(*mut TarjetaRed, *const c_void, u32) -> i32>,
    pub recibe: Option<unsafe extern "C" fn(*mut TarjetaRed, *mut c_void) -> i32>,
    pub enlace: Option<unsafe extern "C" fn(*mut TarjetaRed) -> i32>,
    pub cuenta: Option<unsafe extern "C" fn(*mut TarjetaRed)>,
    /// Distinto de cero: la han desenchufado.
    pub ido: *const i32,
    pub cuentas: [u64; 4],
}
const _: () = assert!(offset_of!(Bloque, sectores) == 24 && offset_of!(Bloque, lee) == 56 && offset_of!(Bloque, modelo) == 76 && offset_of!(Bloque, cerrojo) == 120 && offset_of!(Bloque, vacia) == 160 && offset_of!(Bloque, ausente) == 176 && size_of::<Bloque>() == 216);
const _: () = assert!(offset_of!(TarjetaRed, mio) == 16 && offset_of!(TarjetaRed, tipo) == 32 && offset_of!(TarjetaRed, ido) == 72 && size_of::<TarjetaRed>() == 112);
pub const E_NOENT: i64 = -2;
pub const E_AGAIN: i64 = -11;
pub const E_NOSYS: i64 = -38;
pub const E_FAULT: i64 = -14;
pub const E_BUSY: i64 = -16;
pub const E_NOTTY: i64 = -25;
pub const E_IO: i64 = -5;
pub const E_INVAL: i64 = -22;

/// Direcciones del espacio de memoria (`kernel/kernel.h`).
pub const DMAP: u64 = 0xFFFF_8000_0000_0000;
pub const PROGRAMA: u64 = 0x40_0000;
pub const PILA_FIN: u64 = 0x7FFF_FFF0_0000;
pub const PILA_N: u64 = 8 << 20;
pub const USUARIO_FIN: u64 = 0x8000_0000_0000;
pub const LIENZOS: u64 = 0x20_0000_0000;
pub const LIENZO_PASO: u64 = 0x400_0000;
pub const PAGINA: u64 = 4096;
pub const PTE_P: u64 = 1;
pub const PTE_W: u64 = 2;
pub const PTE_U: u64 = 4;
pub const PTE_PWT: u64 = 8;
pub const PTE_PCD: u64 = 16;
pub const PTE_2M: u64 = 128;
/// Los bits de una entrada que dicen qué página es.
pub const PTE_SITIO: u64 = 0x000F_FFFF_FFFF_F000;
/// La página no es del programa: al terminar no se libera con él.
pub const PTE_AJENA: u64 = 1 << 9;

#[allow(improper_ctypes)]
/// Cómo está la red (`znet_t`).
#[repr(C)]
#[derive(Default)]
pub struct Znet { pub mac: [u8; 6], pub cable: u8, pub dhcp: u8, pub local: u8, pub ip: u32, pub mascara: u32, pub puerta: u32, pub dns: u32, pub cuentas: [u64; 4], pub nombre: [u8; 8], pub clase: [u8; 16] }
unsafe extern "C" {
    pub static bi: Arranque;
    /// Puerto del reloj ACPI (0 si no hay) y la tabla que dice cuántos procesadores hay.
    pub static acpi_pm_tmr: u32;
    pub static acpi_madt: *const u8;
    pub static acpi_madt_n: u32;

    pub fn fb_fit_panel();

    // ensamblador (kernel/start.S)
    pub static isr_table: [u8; 4096];
    pub static ucopy_end: u8;
    pub static ucopy_err: u8;
    pub static nucleo_ini: u8;
    pub static nucleo_fin: u8;
    pub fn ucopy(d: *mut c_void, s: *const c_void, n: u64) -> i32;
    pub fn cin(k: *mut c_void, u: u64, n: u64) -> i32;
    pub fn cout(u: u64, k: *const c_void, n: u64) -> i32;
    pub fn serie_aviso();
    pub fn cam_aviso();
    /// Memoria que un programa de Linux puede poner en la suya (`kernel/polen/ipc.c`).
    pub fn lx_mem_nueva(n: u64) -> *mut c_void;
    pub fn lx_mem_pon(m: *mut c_void, i: u64, b: *const c_void, n: u64) -> i64;
    pub fn lx_mem_suelta(m: *mut c_void);
    pub fn node_ref(m: *mut c_void);
    pub fn lx_ns() -> u64;
    /// `kernel/snd.c`: encender o apagar el micrófono, y si lo hay.
    pub fn rec_hw(si: i32) -> i32;
    pub fn rec_hay() -> i32;
    pub fn isr_return();
    pub fn lx_start();
    pub fn lx_entry();
    pub fn kthread_tramp();
    pub fn switch_context(de: *mut u64, a: u64);
    pub fn load_gdt(g: *const c_void);

    pub fn syscall_dispatch(r: *mut Marco) -> u64;
    pub fn vfs_slurp(camino: *const c_char, n: *mut u64) -> *mut u8;
    pub fn vfs_close(f: *mut c_void);
    pub fn wm_proc_gone(p: *mut Proceso);
    pub fn blk_new(prefijo: *const c_char) -> *mut Bloque;
    pub fn blk_register(d: *mut Bloque);
    pub fn blk_remove(d: *mut Bloque);
    pub fn net_info(o: *mut Znet) -> i32;
    pub fn net_register(n: *mut TarjetaRed);
    pub fn sess_wifi_guarda(d: *const u8, n: u64) -> i32;
    pub fn sess_modo() -> i32;
    pub fn sha256(d: *const u8, n: i64, o: *mut u8);
    pub fn vfs_mounts(o: *mut Montado, max: i32) -> i32;

    // Polen (kernel/polen)
    pub static lx_sampling: i32;
    pub static lx_ice: i32;
    pub fn lx_sample(r: *const Marco);
    pub fn lx_frozen(t: *const Tarea) -> i32;
    pub fn lx_page(r: *mut Marco, a: u64) -> i32;
    pub fn lx_trap(r: *mut Marco, a: u64) -> i32;
    pub fn lx_return(r: *mut Marco);
    pub fn lx_foreign() -> i32;
    pub fn lx_pending() -> i32;
    pub fn lx_thread_gone();
    pub fn lx_proc_gone(p: *mut Proceso);
    pub fn lx_vma_ok(a: u64) -> i32;
    pub fn lx_ev(t: *mut Tarea);
}
