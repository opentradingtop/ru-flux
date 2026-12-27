//! Bus PCI (sustituye a `kernel/pci.c`): busca los dispositivos al arrancar y da acceso a su configuración.
//!
//! En C, dos tareas que leyeran a la vez podían mezclarse, porque cada acceso son dos pasos (dirección y dato) y
//! nada los mantenía juntos. Aquí los dos pasos van dentro de un cerrojo.
use crate::cerrojo::Cerrojo;
use crate::registro;
use core::arch::asm;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicI32, Ordering};

const MAXPCI: usize = 64;

/// Igual que `pci_t` de `kernel/kernel.h`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pci {
    bus: u8, dev: u8, func: u8, clase: u8, sub: u8, pif: u8, irq: u8,
    fabricante: u16, aparato: u16,
    bar: [u32; 6],
}
const VACIO: Pci = Pci { bus: 0, dev: 0, func: 0, clase: 0, sub: 0, pif: 0, irq: 0, fabricante: 0, aparato: 0, bar: [0; 6] };
const _: () = assert!(size_of::<Pci>() == 36 && core::mem::offset_of!(Pci, fabricante) == 8 && core::mem::offset_of!(Pci, bar) == 12);

#[repr(transparent)]
pub struct Tabla(UnsafeCell<[Pci; MAXPCI]>);
// SEGURIDAD: solo escribe `pci_init`, en el arranque y antes de que haya otras tareas; después todos la leen.
unsafe impl Sync for Tabla {}

#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static pci_devs: Tabla = Tabla(UnsafeCell::new([VACIO; MAXPCI]));
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static pci_count: AtomicI32 = AtomicI32::new(0);

/// Los puertos 0xCF8 (dirección) y 0xCFC (dato). Quien tiene el valor es el único que los usa.
struct Puertos;
static PUERTOS: Cerrojo<Puertos> = Cerrojo::nuevo(Puertos);
impl Puertos {
    fn apunta(&mut self, b: u8, d: u8, f: u8, r: i32) {
        let dir = 0x8000_0000u32 | (b as u32) << 16 | ((d & 31) as u32) << 11 | ((f & 7) as u32) << 8 | (r as u32 & 0xFC);
        // SEGURIDAD: escribir la dirección no tiene otro efecto, y el cerrojo impide que otro la cambie.
        unsafe { asm!("out dx, eax", in("dx") 0xCF8u16, in("eax") dir, options(nostack, preserves_flags)) };
    }
    fn lee(&mut self, b: u8, d: u8, f: u8, r: i32) -> u32 {
        self.apunta(b, d, f, r);
        let v: u32;
        // SEGURIDAD: lee la configuración del dispositivo apuntado.
        unsafe { asm!("in eax, dx", in("dx") 0xCFCu16, out("eax") v, options(nostack, preserves_flags)) };
        v
    }
    fn escribe(&mut self, b: u8, d: u8, f: u8, r: i32, v: u32) {
        self.apunta(b, d, f, r);
        // SEGURIDAD: lo pide un controlador para su propio dispositivo.
        unsafe { asm!("out dx, eax", in("dx") 0xCFCu16, in("eax") v, options(nostack, preserves_flags)) };
    }
}

/// Los dispositivos que hay.
pub fn todos() -> &'static [Pci] {
    // SEGURIDAD: la tabla se rellena en el arranque y ya no cambia.
    let t = unsafe { &*pci_devs.0.get() };
    &t[..(pci_count.load(Ordering::Acquire).max(0) as usize).min(MAXPCI)]
}
impl Pci {
    pub fn es(&self, clase: u8, sub: u8, pif: u8) -> bool { (self.clase, self.sub, self.pif) == (clase, sub, pif) }
    pub fn id(&self) -> (u16, u16) { (self.fabricante, self.aparato) }
    pub fn clase(&self) -> (u8, u8) { (self.clase, self.sub) }
    pub fn sitio(&self) -> (u32, u32, u32) { (self.bus as u32, self.dev as u32, self.func as u32) }
    pub fn pon(&self, r: i32, v: u32) { PUERTOS.coge().escribe(self.bus, self.dev, self.func, r, v) }
    pub fn pon16(&self, r: i32, v: u16) { pci_write16(self, r, v) }
    /// Solo sus registros: que todavía no pueda escribir en memoria. Los Mac dejan los USB andando, y antes hay que pararlos.
    pub fn despierta(&self) { pci_enable(self, 1, 0, 0) }
    pub fn enciende(&self, mem: bool, io: bool) { pci_enable(self, mem as i32, io as i32, 1) }
    pub fn lee(&self, r: i32) -> u32 {
        PUERTOS.coge().lee(self.bus, self.dev, self.func, r)
    }
    /// Cambia un registro sin que otro acceso se cuele entre leerlo y escribirlo.
    fn cambia(&self, r: i32, f: impl FnOnce(u32) -> u32) {
        let mut p = PUERTOS.coge();
        let v = f(p.lee(self.bus, self.dev, self.func, r));
        p.escribe(self.bus, self.dev, self.func, r, v);
    }
    pub fn zona(&self, i: usize) -> u64 {
        let Some(&v) = self.bar.get(i) else { return 0 };
        if v & 1 != 0 {
            return (v & !3) as u64;
        }
        let alta = if v & 6 == 4 { self.bar.get(i + 1).copied().unwrap_or(0) } else { 0 };
        (v & !15) as u64 | (alta as u64) << 32
    }
}

// Lo que llaman los controladores en C. SEGURIDAD de todas: `p` apunta a un elemento de `pci_devs`.
#[unsafe(no_mangle)]
extern "C" fn pci_read(p: &Pci, r: i32) -> u32 {
    p.lee(r)
}
#[unsafe(no_mangle)]
extern "C" fn pci_write(p: &Pci, r: i32, v: u32) {
    PUERTOS.coge().escribe(p.bus, p.dev, p.func, r, v);
}
#[unsafe(no_mangle)]
extern "C" fn pci_read16(p: &Pci, r: i32) -> u16 {
    (p.lee(r) >> ((r & 2) * 8)) as u16
}
#[unsafe(no_mangle)]
extern "C" fn pci_write16(p: &Pci, r: i32, v: u16) {
    let s = (r & 2) * 8;
    p.cambia(r, |x| x & !(0xFFFF << s) | (v as u32) << s);
}
#[unsafe(no_mangle)]
extern "C" fn pci_enable(p: &Pci, mem: i32, io: i32, maestro: i32) {
    let pon = (mem != 0) as u32 * 2 | (io != 0) as u32 | (maestro != 0) as u32 * 4;
    p.cambia(4, |c| (c & 0xFFFF | pon) & !0x400); // y que pueda interrumpir
}
#[unsafe(no_mangle)]
extern "C" fn pci_bar(p: &Pci, i: i32) -> u64 {
    usize::try_from(i).map_or(0, |i| p.zona(i))
}

struct Busca<'a> {
    tabla: &'a mut [Pci; MAXPCI],
    n: usize,
    vistos: [bool; 256], // un puente mal configurado no puede hacernos dar vueltas para siempre
}
impl Busca<'_> {
    fn bus(&mut self, b: u8) {
        if core::mem::replace(&mut self.vistos[b as usize], true) {
            return;
        }
        let lee = |d, f, r| PUERTOS.coge().lee(b, d, f, r);
        for d in 0..32 {
            if lee(d, 0, 0) & 0xFFFF == 0xFFFF {
                continue;
            }
            let varias = lee(d, 0, 12) & 0x80_0000 != 0;
            for f in 0..if varias { 8 } else { 1 } {
                if lee(d, f, 0) & 0xFFFF != 0xFFFF {
                    self.aparato(b, d, f);
                }
            }
        }
    }
    fn aparato(&mut self, b: u8, d: u8, f: u8) {
        let lee = |r| PUERTOS.coge().lee(b, d, f, r);
        let (id, cl, tipo) = (lee(0), lee(8), lee(12) >> 16 & 0x7F);
        if let Some(p) = self.tabla.get_mut(self.n) {
            *p = Pci { bus: b, dev: d, func: f, clase: (cl >> 24) as u8, sub: (cl >> 16) as u8, pif: (cl >> 8) as u8, irq: lee(0x3C) as u8, fabricante: id as u16, aparato: (id >> 16) as u16, bar: [0; 6] };
            if tipo == 0 {
                for i in 0..6 {
                    p.bar[i] = lee(0x10 + i as i32 * 4);
                }
            }
            self.n += 1;
        }
        if tipo == 1 {
            let otro = (lee(0x18) >> 8) as u8;
            if otro != 0 {
                self.bus(otro);
            }
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn pci_init() {
    // SEGURIDAD: se llama una sola vez, en el arranque, antes de que nadie lea la tabla.
    let tabla = unsafe { &mut *pci_devs.0.get() };
    let mut q = Busca { tabla, n: 0, vistos: [false; 256] };
    q.bus(0);
    let n = q.n;
    for p in &q.tabla[..n] {
        registro!("pci {:02x}:{:02x}.{} {:04x}:{:04x} clase {:02x}.{:02x}.{:02x}", p.bus, p.dev, p.func, p.fabricante, p.aparato, p.clase, p.sub, p.pif);
    }
    pci_count.store(n as i32, Ordering::Release);
    registro!("pci: {n} dispositivos (nucleo en Rust)");
}
