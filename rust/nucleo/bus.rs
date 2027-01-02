//! Qué frena al equipo: el tráfico de la memoria (los contadores del controlador de memoria de Intel, que solo se leen), lo
//! que cada procesador y cada programa esperan a que lleguen los datos (los contadores del propio procesador) y el disco.
//! Lo pide el Monitor; si nadie pregunta en unos segundos, los contadores se paran y no cuesta nada. Lo que significan los
//! números está en `rust/comun/bus.rs`.
use crate::c::Tarea;
use crate::cerrojo::Cerrojo;
use crate::cpu::{cpuid, rdmsr, rdtsc, ticks, tsc_khz, wrmsr};
use crate::nucleos::CPUS;
use crate::{memoria, pci, procesos, registro};
use core::arch::asm;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use ru_comun::bus::{self, Bus, EsperaDe};

unsafe extern "C" {
    static blk_us: u64;
    static blk_leidos: u64;
    static blk_escritos: u64;
}
/// Lo que se cuenta con el primer contador de cada procesador (el segundo cuenta los ciclos). 0: parados.
static SUCESO: AtomicU32 = AtomicU32::new(0);
/// A qué hora se deja de contar si nadie pregunta.
static HASTA: AtomicU64 = AtomicU64::new(0);
const SEGUIR: u64 = 5000;
/// De mentira (máquina virtual, para las pruebas): MB por segundo que se leen y se escriben, y tanto por ciento de espera.
static SIMULA: AtomicU64 = AtomicU64::new(0);

struct Cuenta { puesto: AtomicU32, parados: AtomicU64, ciclos: AtomicU64, antes_p: AtomicU64, antes_c: AtomicU64 }
static CUENTAS: [Cuenta; CPUS.len()] = [const { Cuenta { puesto: AtomicU32::new(0), parados: AtomicU64::new(0), ciclos: AtomicU64::new(0), antes_p: AtomicU64::new(0), antes_c: AtomicU64::new(0) } }; CPUS.len()];

const CONTADOR: u32 = 0xC1;
const QUE_CUENTA: u32 = 0x186;
const GENERAL: u32 = 0x38F;
/// Contar dentro y fuera del sistema, y en marcha.
const EN_MARCHA: u64 = 0x43 << 16;
const CICLOS: u64 = 0x3C;
/// Los dos contadores, cortados a los bits que tienen todos.
const BITS: u64 = (1 << 40) - 1;

fn familia_y_modelo() -> (u32, u32) {
    let v = cpuid(1, 0)[0];
    let (f, m) = (v >> 8 & 15, v >> 4 & 15);
    (if f == 15 { f + (v >> 20 & 255) } else { f }, if f == 6 || f == 15 { m | (v >> 16 & 15) << 4 } else { m })
}
pub(crate) fn virtual_() -> bool { cpuid(1, 0)[2] >> 31 != 0 }
fn es_intel() -> bool { cpuid(0, 0)[1] == 0x756E_6547 }
/// Qué suceso se puede contar en este procesador; 0 si no se sabe. En una máquina virtual no se tocan estos registros.
fn suceso() -> u32 {
    let (f, m) = familia_y_modelo();
    let mide = es_intel() && !virtual_() && cpuid(0, 0)[0] >= 10 && {
        let a = cpuid(10, 0)[0];
        a & 255 >= 1 && a >> 8 & 255 >= 2 && a >> 16 & 255 >= 40
    };
    if mide { bus::suceso_espera(f, m) } else { 0 }
}
fn contador(n: u32) -> u64 {
    let (a, d): (u32, u32);
    // SEGURIDAD: solo se usa si el procesador tiene al menos dos contadores.
    unsafe { asm!("rdpmc", in("ecx") n, out("eax") a, out("edx") d, options(nomem, nostack, preserves_flags)) };
    ((d as u64) << 32 | a as u64) & BITS
}

/// Lo llama cada procesador en cada tic y al cambiar de tarea: suma a `t` lo que ha gastado y esperado desde la última vez.
/// SEGURIDAD: `t` es la tarea que corre en el procesador `n`, que es este, y las interrupciones están cortadas.
#[inline]
pub unsafe fn cuenta(t: *mut Tarea, n: usize) {
    let c = &CUENTAS[n];
    let quiere = SUCESO.load(Relaxed);
    if quiere == 0 && c.puesto.load(Relaxed) == 0 {
        return;
    }
    unsafe { cuenta_de_verdad(t, c, quiere) }
}
#[cold]
unsafe fn cuenta_de_verdad(t: *mut Tarea, c: &Cuenta, quiere: u32) {
    // SEGURIDAD: `SUCESO` solo es distinto de cero si `suceso` ha dicho que estos registros existen.
    unsafe {
        if quiere == 0 || ticks.load(Relaxed) > HASTA.load(Relaxed) {
            wrmsr(QUE_CUENTA, 0);
            wrmsr(QUE_CUENTA + 1, 0);
            c.puesto.store(0, Relaxed);
            SUCESO.store(0, Relaxed);
            return;
        }
        if c.puesto.load(Relaxed) == 0 {
            if (rdmsr(QUE_CUENTA) | rdmsr(QUE_CUENTA + 1)) >> 22 & 1 != 0 {
                SUCESO.store(0, Relaxed); // los está usando otro (la BIOS): no se tocan
                HASTA.store(u64::MAX, Relaxed);
                return;
            }
            for (i, v) in [quiere as u64 | EN_MARCHA, CICLOS | EN_MARCHA].into_iter().enumerate() {
                wrmsr(QUE_CUENTA + i as u32, 0);
                wrmsr(CONTADOR + i as u32, 0);
                wrmsr(QUE_CUENTA + i as u32, v);
            }
            if cpuid(10, 0)[0] & 255 >= 2 {
                wrmsr(GENERAL, rdmsr(GENERAL) | 3);
            }
            c.antes_p.store(0, Relaxed);
            c.antes_c.store(0, Relaxed);
            c.puesto.store(1, Relaxed);
            return;
        }
        let (p, q) = (contador(0), contador(1));
        let (dp, dq) = (p.wrapping_sub(c.antes_p.swap(p, Relaxed)) & BITS, q.wrapping_sub(c.antes_c.swap(q, Relaxed)) & BITS);
        if dq < 1 << 36 {
            suma(t, c, dp, dq); // si no, los contadores han vuelto a empezar (el equipo ha estado suspendido)
        }
    }
}
/// SEGURIDAD: la misma que en `cuenta`.
unsafe fn suma(t: *mut Tarea, c: &Cuenta, parados: u64, ciclos: u64) {
    // solo escribe este procesador; los demás solo leen
    c.parados.store(c.parados.load(Relaxed) + parados, Relaxed);
    c.ciclos.store(c.ciclos.load(Relaxed) + ciclos, Relaxed);
    unsafe {
        (&raw mut (*t).parados).write_volatile((*t).parados + parados);
        (&raw mut (*t).ciclos).write_volatile((*t).ciclos + ciclos);
    }
}

/// Los registros del controlador de memoria y lo último que se leyó de ellos.
struct Memoria { mirado: bool, base: usize, antes: [u32; 5], cuando: u64, total: [u64; 5], fijo: (u32, u32, u32) }
static MEMORIA: Cerrojo<Memoria> = Cerrojo::nuevo(Memoria { mirado: false, base: 0, antes: [0; 5], cuando: 0, total: [0; 5], fijo: (0, 0, 0) });
/// Gráficos, procesadores, aparatos, lecturas y escrituras.
const TRAFICO: [usize; 5] = [0x40, 0x44, 0x48, 0x50, 0x54];
/// Los contadores son de 32 bits y con la memoria a tope dan la vuelta en unos 13 segundos: pasado este tiempo no valen.
const VALE: u64 = 9_000_000;

impl Memoria {
    fn mira(&mut self) {
        self.mirado = true;
        let (f, m) = familia_y_modelo();
        if !es_intel() || virtual_() || !bus::cuenta_trafico(f, m) {
            return;
        }
        let Some(puente) = pci::todos().iter().find(|p| p.sitio() == (0, 0, 0) && p.id().0 == 0x8086) else { return };
        let Some(base) = bus::registros(puente.lee(0x48), puente.lee(0x4C)) else {
            registro!("bus: el controlador de memoria no enseña sus registros");
            return;
        };
        let sitio = memoria::ioremap(base + 0x5000, 4096) as usize;
        if sitio == 0 {
            return;
        }
        self.base = sitio;
        if let Some(t) = bus::tope(m, self.registro(0xE00), self.registro(0xE04), self.registro(0x04), self.registro(0x08)) {
            self.fijo = t;
        }
        registro!("bus: tráfico de la memoria en {:x}, {} canales a {} MT/s, {} MB/s como mucho", base, self.fijo.1, self.fijo.0, self.fijo.2);
    }
    fn registro(&self, r: usize) -> u32 {
        // SEGURIDAD: dentro de la página que se ha pedido; leerlos no cambia nada.
        unsafe { ((self.base + r) as *const u32).read_volatile() }
    }
    fn lee(&mut self, us: u64) {
        if self.base == 0 {
            return;
        }
        let ahora = TRAFICO.map(|r| self.registro(r));
        if us.saturating_sub(self.cuando) < VALE {
            for (t, (a, b)) in self.total.iter_mut().zip(ahora.iter().zip(self.antes)) {
                *t += a.wrapping_sub(b) as u64;
            }
        }
        (self.antes, self.cuando) = (ahora, us);
    }
}
const _: () = assert!(size_of::<Bus>() == 104 && size_of::<EsperaDe>() == 24); // `case 130` de syscall.c
fn microsegundos() -> u64 { rdtsc() / (tsc_khz.load(Relaxed) / 1000).max(1) }

/// 0 lo que hay medido (un `Bus`), 1 lo que espera cada programa (`EsperaDe`, `n` bytes de sitio; devuelve cuántos), 2 números de
/// mentira (solo en una máquina virtual).
///
/// # Safety
/// `o` tiene sitio para `n` bytes (el de un `Bus` con 0).
#[unsafe(no_mangle)]
unsafe extern "C" fn bus_sys(que: i32, o: *mut u8, n: u64) -> i64 {
    let us = microsegundos();
    match que {
        0 => {
            if SUCESO.load(Relaxed) == 0 && HASTA.load(Relaxed) != u64::MAX {
                HASTA.store(ticks.load(Relaxed) + SEGUIR, Relaxed);
                SUCESO.store(suceso(), Relaxed);
            } else if HASTA.load(Relaxed) != u64::MAX {
                HASTA.store(ticks.load(Relaxed) + SEGUIR, Relaxed);
            }
            let mut b = Bus { us, ..Bus::default() };
            {
                let mut m = MEMORIA.coge();
                if !m.mirado {
                    m.mira();
                }
                m.lee(us);
                [b.de_graficos, b.de_cpu, b.de_aparatos, b.leidos, b.escritos] = m.total;
                (b.leidos, b.escritos) = (b.leidos * 64, b.escritos * 64);
                (b.mts, b.canales, b.tope) = m.fijo;
                b.sabe = if m.base != 0 { bus::TRAFICO } else { 0 } | if m.fijo.2 != 0 { bus::TOPE } else { 0 };
            }
            for c in &CUENTAS {
                b.ciclos += c.ciclos.load(Relaxed);
                b.parados += c.parados.load(Relaxed);
            }
            if SUCESO.load(Relaxed) != 0 {
                b.sabe |= bus::ESPERA;
            }
            let s = SIMULA.load(Relaxed);
            if s != 0 {
                let (lee, escribe, espera) = (s & 0xFFFF, s >> 16 & 0xFFFF, s >> 32 & 0xFF);
                (b.sabe, b.mts, b.canales, b.tope) = (bus::TRAFICO | bus::ESPERA | bus::TOPE, 1333, 2, 21328);
                (b.leidos, b.escritos, b.de_cpu, b.de_graficos, b.de_aparatos) = (us * lee, us * escribe, us * 7, us * 2, us);
                (b.ciclos, b.parados) = (us * 100, us * espera);
            }
            // SEGURIDAD: los escribe el C de los discos, enteros, y aquí solo se leen. `o` lo asegura quien llama.
            unsafe {
                (b.disco_us, b.disco_leidos, b.disco_escritos) = ((&raw const blk_us).read_volatile(), (&raw const blk_leidos).read_volatile(), (&raw const blk_escritos).read_volatile());
                o.cast::<Bus>().write_unaligned(b);
            }
            0
        }
        1 => {
            let caben = n as usize / size_of::<EsperaDe>();
            let espera = SIMULA.load(Relaxed) >> 32 & 0xFF;
            let mut hay = 0;
            procesos::cada_uno(|pid, tics, ciclos, parados| {
                if hay < caben {
                    let (ciclos, parados) = if espera != 0 { (tics * 100, tics * espera) } else { (ciclos, parados) };
                    // SEGURIDAD: dentro de lo que asegura quien llama.
                    unsafe { o.cast::<EsperaDe>().add(hay).write_unaligned(EsperaDe { pid, _r: 0, ciclos, parados }) };
                    hay += 1;
                }
            });
            hay as i64
        }
        2 if virtual_() => {
            SIMULA.store(n, Relaxed);
            0
        }
        _ => -38,
    }
}
