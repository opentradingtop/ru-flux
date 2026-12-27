//! Lo que necesita un controlador para hablar con su aparato sin salirse de lo suyo: memoria que ve el aparato, registros,
//! y valores con un dueño (`Caja`) o con varios (`Comun`). Los accesos se comprueban aquí; encima casi no hace falta `unsafe`.
use crate::c;
use crate::memoria::{dma_free, ioremap, kfree, kmalloc, kzalloc, pmm_alloc_contig_al, vista, V2P};
use crate::tareas::kthread;
use core::ffi::{c_void, CStr};
use core::marker::PhantomData;
use core::ops::{Deref, DerefMut};
use core::ptr::NonNull;
use core::sync::atomic::{fence, AtomicUsize, Ordering::*};

/// Memoria seguida, por debajo de 4 GB, a cero y sin cruzar un límite de 64 KB si cabe entre dos, que también lee y escribe un aparato. Al soltarla, el aparato ya no puede
/// estar usándola: por eso, en las estructuras, el canal va siempre antes que su memoria.
pub struct Dma { p: NonNull<u8>, n: usize }
// SEGURIDAD: es memoria normal del núcleo con un solo dueño.
unsafe impl Send for Dma {}
unsafe impl Sync for Dma {}
impl Dma {
    pub fn nueva(n: usize) -> Dma { Dma::si_hay(n).expect("sin memoria DMA") }
    /// Para lo grande, de lo que se puede prescindir.
    pub fn si_hay(n: usize) -> Option<Dma> {
        let paginas = n.div_ceil(4096).max(1);
        // por debajo de los 2 GB si se puede: hay controladores antiguos que más arriba se equivocan
        let f = [1 << 31, 1 << 32].into_iter().map(|t| pmm_alloc_contig_al(paginas as u64, t, paginas.next_power_of_two().min(16) as u64)).find(|f| *f != 0).unwrap_or(0);
        let d = Dma { p: NonNull::new(if f != 0 { vista(f) } else { core::ptr::null_mut() })?, n: paginas * 4096 };
        d.borra(0, d.n);
        Some(d)
    }
    pub fn n(&self) -> usize { self.n }
    /// La dirección que entiende el aparato.
    pub fn fisica(&self) -> u32 { V2P(self.p.as_ptr().cast()) as u32 }
    fn sitio<T>(&self, i: usize) -> *mut T {
        assert!(i.is_multiple_of(size_of::<T>()) && i + size_of::<T>() <= self.n, "DMA: fuera de sitio {i}");
        // SEGURIDAD: dentro de lo nuestro, recién comprobado.
        unsafe { self.p.as_ptr().add(i).cast() }
    }
    // Lo que cambia el aparato por su cuenta se lee y se escribe siempre de verdad, y en orden.
    // SEGURIDAD de las cuatro: `sitio` comprueba que el dato entero cae dentro y está alineado.
    pub fn lee32(&self, i: usize) -> u32 { unsafe { self.sitio::<u32>(i).read_volatile() } }
    pub fn pon32(&self, i: usize, v: u32) { unsafe { self.sitio::<u32>(i).write_volatile(v) } }
    pub fn pon64(&self, i: usize, v: u64) { unsafe { self.sitio::<u64>(i).write_volatile(v) } }
    pub fn lee8(&self, i: usize) -> u8 { unsafe { self.sitio::<u8>(i).read_volatile() } }
    /// Copia `b` a partir de `i`.
    pub fn mete(&self, i: usize, b: &[u8]) {
        assert!(i <= self.n && b.len() <= self.n - i, "DMA: no cabe");
        // SEGURIDAD: cabe, y `b` es otra memoria.
        unsafe { self.p.as_ptr().add(i).copy_from_nonoverlapping(b.as_ptr(), b.len()) };
        fence(SeqCst);
    }
    pub fn saca(&self, i: usize, b: &mut [u8]) {
        assert!(i <= self.n && b.len() <= self.n - i, "DMA: no cabe");
        fence(SeqCst);
        // SEGURIDAD: cabe, y `b` es otra memoria.
        unsafe { b.as_mut_ptr().copy_from_nonoverlapping(self.p.as_ptr().add(i), b.len()) };
    }
    pub fn borra(&self, i: usize, n: usize) {
        assert!(i <= self.n && n <= self.n - i, "DMA: no cabe");
        // SEGURIDAD: cabe.
        unsafe { self.p.as_ptr().add(i).write_bytes(0, n) };
        fence(SeqCst);
    }
    /// Los primeros `n` bytes, para trabajar en ellos sin copiarlos. Con `&mut`: solo quien tiene la memoria para él, y cuando
    /// el aparato ha terminado.
    pub fn bytes(&mut self, n: usize) -> &mut [u8] {
        assert!(n <= self.n);
        fence(SeqCst);
        // SEGURIDAD: es nuestra, está inicializada y nadie más la tiene mientras dure el préstamo.
        unsafe { core::slice::from_raw_parts_mut(self.p.as_ptr(), n) }
    }
}
impl Drop for Dma {
    // SEGURIDAD: salió de `dma_alloc` con ese tamaño y se suelta una vez.
    fn drop(&mut self) { unsafe { dma_free(self.p.as_ptr().cast(), self.n) } }
}

/// Los registros de un aparato, en memoria.
#[derive(Clone, Copy)]
pub struct Registros { p: *mut u8, n: usize }
// SEGURIDAD: los registros están ahí para siempre; quién los toca y cuándo lo ordena cada controlador.
unsafe impl Send for Registros {}
unsafe impl Sync for Registros {}
impl Registros {
    pub fn nuevos(fisica: u64, n: usize) -> Registros { Registros { p: ioremap(fisica, n as u64).cast(), n } }
    fn sitio<T>(&self, i: usize) -> *mut T {
        assert!(i.is_multiple_of(size_of::<T>()) && i + size_of::<T>() <= self.n, "registros: fuera de sitio {i:x}");
        // SEGURIDAD: dentro de lo que se pidió.
        unsafe { self.p.add(i).cast() }
    }
    // SEGURIDAD de las cinco: `sitio` comprueba que está dentro y alineado.
    pub fn lee(&self, i: usize) -> u32 { unsafe { self.sitio::<u32>(i).read_volatile() } }
    pub fn pon(&self, i: usize, v: u32) { unsafe { self.sitio::<u32>(i).write_volatile(v) } }
    pub fn lee16(&self, i: usize) -> u16 { unsafe { self.sitio::<u16>(i).read_volatile() } }
    pub fn pon16(&self, i: usize, v: u16) { unsafe { self.sitio::<u16>(i).write_volatile(v) } }
    pub fn lee8(&self, i: usize) -> u8 { unsafe { self.sitio::<u8>(i).read_volatile() } }
    pub fn pon64(&self, i: usize, v: u64) {
        self.pon(i, v as u32);
        self.pon(i + 4, (v >> 32) as u32);
    }
    pub fn desde(&self, i: usize) -> Registros {
        assert!(i < self.n);
        // SEGURIDAD: sigue dentro.
        Registros { p: unsafe { self.p.add(i) }, n: self.n - i }
    }
}

/// Un valor en memoria del núcleo, con un solo dueño.
pub struct Caja<T> { p: NonNull<T>, _t: PhantomData<T> }
// SEGURIDAD: es el único dueño, igual que el propio valor.
unsafe impl<T: Send> Send for Caja<T> {}
unsafe impl<T: Sync> Sync for Caja<T> {}
impl<T> Caja<T> {
    pub fn nueva(t: T) -> Caja<T> {
        assert!(align_of::<T>() <= 16);
        let p = NonNull::new(kmalloc(size_of::<T>()).cast::<T>()).expect("sin memoria");
        // SEGURIDAD: hay sitio y es nuestro.
        unsafe { p.as_ptr().write(t) };
        Caja { p, _t: PhantomData }
    }
    /// Se queda para siempre.
    /// SEGURIDAD: `p` sale de `para_siempre`, y nadie más la usa desde ahora.
    pub unsafe fn de_crudo(p: *mut T) -> Caja<T> { Caja { p: NonNull::new(p).expect("Caja nula"), _t: PhantomData } }
    pub fn para_siempre(self) -> &'static T {
        let p = self.p;
        core::mem::forget(self);
        // SEGURIDAD: ya no se libera nunca.
        unsafe { p.as_ref() }
    }
}
impl<const N: usize> Caja<[u8; N]> {
    /// `N` bytes a cero sin pasar por la pila: lo grande no debe ir en la pila de una tarea del núcleo, que es de 32 KB.
    pub fn ceros() -> Caja<[u8; N]> {
        // los bytes a cero ya son un `[u8; N]`, y `Drop` lo libera con `kfree` como lo de `nueva`
        Caja { p: NonNull::new(kzalloc(N).cast::<[u8; N]>()).expect("sin memoria"), _t: PhantomData }
    }
}
/// Echa a andar una tarea del núcleo con lo que necesita.
pub fn lanza<T: Send + 'static>(nombre: &'static CStr, t: T, f: fn(T)) {
    extern "C" fn empieza<T>(p: *mut c_void) {
        // SEGURIDAD: es la caja que se ha dejado aquí abajo, y solo la recoge esta tarea.
        let (t, f) = unsafe {
            let p = p.cast::<(T, fn(T))>();
            let v = p.read();
            kfree(p.cast());
            v
        };
        f(t)
    }
    let c = Caja::nueva((t, f));
    let p = c.p;
    core::mem::forget(c);
    // SEGURIDAD: el nombre termina en cero y `empieza` recoge lo que se le da.
    if unsafe { kthread(nombre.as_ptr(), empieza::<T>, p.as_ptr().cast()) }.is_null() {
        empieza::<T>(p.as_ptr().cast()); // sin sitio para otra tarea: lo hace esta misma
    }
}
/// Copia lo de un programa a `a`. `false`: esa memoria no es suya.
pub fn de_usuario(a: &mut [u8], de: *const u8) -> bool {
    // SEGURIDAD: `a` es nuestro; si `de` no vale, `ucopy` lo dice y no se cae.
    unsafe { c::ucopy(a.as_mut_ptr().cast(), de.cast(), a.len() as u64) == 0 }
}
/// Y al revés.
pub fn a_usuario(a: *mut u8, de: &[u8]) -> bool {
    // SEGURIDAD: como arriba.
    unsafe { c::ucopy(a.cast(), de.as_ptr().cast(), de.len() as u64) == 0 }
}
impl<T> Deref for Caja<T> {
    type Target = T;
    // SEGURIDAD: vive mientras viva la caja.
    fn deref(&self) -> &T { unsafe { self.p.as_ref() } }
}
impl<T> DerefMut for Caja<T> {
    // SEGURIDAD: como arriba, y `&mut` asegura que nadie más mira.
    fn deref_mut(&mut self) -> &mut T { unsafe { self.p.as_mut() } }
}
impl<T> Drop for Caja<T> {
    fn drop(&mut self) {
        // SEGURIDAD: nadie más tiene este valor, y la memoria salió de `kmalloc`.
        unsafe {
            self.p.as_ptr().drop_in_place();
            kfree(self.p.as_ptr().cast());
        }
    }
}

struct Contado<T> { cuantos: AtomicUsize, t: T }
/// Un valor con varios dueños. Se libera con el último.
pub struct Comun<T> { p: NonNull<Contado<T>>, _t: PhantomData<T> }
// SEGURIDAD: la cuenta es atómica y al valor solo se llega con `&T`.
unsafe impl<T: Send + Sync> Send for Comun<T> {}
unsafe impl<T: Send + Sync> Sync for Comun<T> {}
impl<T> Comun<T> {
    pub fn nuevo(t: T) -> Comun<T> {
        let c = Caja::nueva(Contado { cuantos: AtomicUsize::new(1), t });
        let p = c.p;
        core::mem::forget(c);
        Comun { p, _t: PhantomData }
    }
    pub fn mismo(&self, otro: &Comun<T>) -> bool { self.p == otro.p }
    /// Para dárselo a una tarea nueva, que lo recoge con `de_crudo`.
    pub fn a_crudo(self) -> *mut c_void {
        let p = self.p.as_ptr().cast();
        core::mem::forget(self);
        p
    }
    /// # Safety
    /// `p` salió de `a_crudo` y solo se recoge una vez.
    pub unsafe fn de_crudo(p: *mut c_void) -> Comun<T> { Comun { p: NonNull::new(p.cast()).expect("Comun nulo"), _t: PhantomData } }
}
impl<T> Clone for Comun<T> {
    fn clone(&self) -> Self {
        // SEGURIDAD: está vivo porque lo tenemos nosotros.
        unsafe { self.p.as_ref() }.cuantos.fetch_add(1, Relaxed);
        Comun { p: self.p, _t: PhantomData }
    }
}
impl<T> Deref for Comun<T> {
    type Target = T;
    // SEGURIDAD: está vivo porque lo tenemos nosotros.
    fn deref(&self) -> &T { &unsafe { self.p.as_ref() }.t }
}
impl<T> Drop for Comun<T> {
    fn drop(&mut self) {
        // SEGURIDAD: está vivo hasta que la cuenta llega a cero, y solo uno ve pasar de 1 a 0.
        unsafe {
            if self.p.as_ref().cuantos.fetch_sub(1, Release) == 1 {
                fence(Acquire);
                drop(Caja { p: self.p, _t: PhantomData });
            }
        }
    }
}
