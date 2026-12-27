//! Cámaras USB. Cada una la usa un solo programa a la vez; mientras, un hilo suyo monta las imágenes que van llegando y guarda
//! siempre la última. Los protocolos están en `rust/usb/video.rs`. Aquí no se abre ni se convierte ninguna imagen.
use super::{Aparato, Flujo};
use crate::aparatos::{a_usuario, de_usuario, lanza, Caja, Comun, Dma};
use crate::c;
use crate::cerrojo::Turno;
use crate::entrada::ahora;
use crate::registro;
use crate::tareas::msleep;
use core::fmt::Write;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use ru_comun::Cadena;
use ru_usb::video::{Formato, Montador, Tamano, Trato, Video};
use ru_usb::{Fallo, Orden, Resultado};

/// Una imagen sin comprimir de 1920x1080. Las más grandes no se ofrecen.
const TOPE: usize = 1920 * 1080 * 2;
/// Sin una sola imagen en este tiempo, algo no va.
const PACIENCIA: u64 = 6000;

pub struct Camara {
    pub ap: Comun<Aparato>,
    pub que: Caja<Video>,
    pub nombre: Cadena<16>,
    pub producto: Cadena<64>,
    ocupada: AtomicBool,
}
static CAMARAS: Turno<[Option<Comun<Camara>>; 4]> = Turno::nuevo([const { None }; 4]);
static CAMBIOS: AtomicU32 = AtomicU32::new(0);
/// Sube cada vez que llega o se va una.
pub fn cambios() -> u32 { CAMBIOS.load(Acquire) }

pub fn llega(ap: &Comun<Aparato>, que: Video, texto: u8) {
    let mut producto = Cadena::<64>::nueva();
    ap.texto(texto, &mut producto);
    if producto.texto().is_empty() {
        let _ = write!(producto, "{:04x}:{:04x}", ap.id.0, ap.id.1);
    }
    let mut lista = CAMARAS.coge();
    let Some(i) = lista.iter().position(|p| p.is_none()) else { return };
    let mut nombre = Cadena::nueva();
    let _ = write!(nombre, "video{i}");
    registro!("usb: camara {} ({}, norma {:x}, {} tamanos, {} anchos)", nombre.texto(), producto.texto(), que.version, que.tamanos.cuantos(), que.alternas.cuantos());
    lista[i] = Some(Comun::nuevo(Camara { ap: ap.clone(), que: Caja::nueva(que), nombre, producto, ocupada: AtomicBool::new(false) }));
    CAMBIOS.fetch_add(1, AcqRel);
}
pub fn retira(num: u32) {
    let c = CAMARAS.coge().iter_mut().find(|p| p.as_ref().is_some_and(|p| p.ap.num == num)).and_then(Option::take);
    if c.is_some() {
        CAMBIOS.fetch_add(1, AcqRel);
    }
    drop(c); // ya sin el cerrojo
}
pub fn busca(nombre: &str) -> Option<Comun<Camara>> { CAMARAS.coge().iter().flatten().find(|p| p.nombre.texto() == nombre).cloned() }
pub fn todas(mut f: impl FnMut(&Camara)) { CAMARAS.coge().iter().flatten().for_each(|c| f(c)) }
/// Cuántas hay enchufadas (lo pregunta `kernel/acpi.c` al buscar la de un X220).
#[unsafe(no_mangle)]
extern "C" fn camara_cuantas() -> i32 { CAMARAS.coge().iter().flatten().count() as i32 }
impl Camara {
    pub fn tamanos(&self) -> impl Iterator<Item = &Tamano> { self.que.tamanos.iter().filter(|t| t.tope() <= TOPE) }
    pub fn ocupada(&self) -> bool { self.ocupada.load(Acquire) }
}

struct Foto { mem: Dma, n: usize }
/// Una cámara en marcha. Se para al soltarlo.
pub struct Rodaje { r: Comun<Dentro> }
struct Dentro {
    cam: Comun<Camara>,
    trato: Trato,
    ultima: Turno<Foto>,
    /// Cuántas imágenes han llegado: la que hay guardada es la de ese número.
    num: AtomicU64,
    basta: AtomicBool,
    acabado: AtomicBool,
}
impl Rodaje {
    /// Enciende la cámara. `Fallo::Parado`: la tiene otro programa.
    pub fn empieza(cam: &Comun<Camara>, formato: Formato, ancho: u16, alto: u16, ritmo: u32) -> Resultado<Rodaje> {
        let t = *cam.tamanos().filter(|t| t.formato == formato).min_by_key(|t| t.ancho.abs_diff(ancho) as u32 + t.alto.abs_diff(alto) as u32).ok_or(Fallo::Malo)?;
        if cam.ocupada.swap(true, AcqRel) {
            return Err(Fallo::Parado);
        }
        let r = Rodaje::prepara(cam, &t, ritmo);
        if let Err(e) = &r {
            registro!("camara {}: no se enciende ({:?})", cam.nombre.texto(), e);
            cam.reposa();
        }
        r
    }
    fn prepara(cam: &Comun<Camara>, t: &Tamano, ritmo: u32) -> Resultado<Rodaje> {
        let (a, b) = (Dma::si_hay(t.tope()).ok_or(Fallo::Malo)?, Dma::si_hay(t.tope()).ok_or(Fallo::Malo)?);
        let _ = cam.interfaz(0); // por si se quedó a medias
        let trato = cam.que.acuerda(&mut &*cam.ap, t, ritmo)?;
        let mut flujo = cam.ap.continuo(trato.alterna.punto, trato.alterna.por_marco as usize)?;
        cam.interfaz(trato.alterna.alterna)?;
        flujo.anda()?;
        registro!("camara {}: encendida, {:?}{} de {}x{}, {} por segundo, {} bytes cada vez", cam.nombre.texto(), t.formato, if t.al_reves() { " (UYVY)" } else { "" }, t.ancho, t.alto, 10_000_000 / trato.ritmo.max(1), trato.alterna.por_marco);
        let r = Comun::nuevo(Dentro { cam: cam.clone(), trato, ultima: Turno::nuevo(Foto { mem: a, n: 0 }), num: AtomicU64::new(0), basta: AtomicBool::new(false), acabado: AtomicBool::new(false) });
        lanza(c"camara", (r.clone(), flujo, b), rueda);
        Ok(Rodaje { r })
    }
    pub fn trato(&self) -> &Trato { &self.r.trato }
    /// Cuántas han llegado desde que se encendió. Cambia con cada una.
    pub fn num(&self) -> u64 { self.r.num.load(Acquire) }
    /// Ya no van a llegar más: la han desenchufado o ha dejado de mandar.
    pub fn acabado(&self) -> bool { self.r.acabado.load(Acquire) }
    /// La última imagen y su número. Mientras se mira no se puede guardar la siguiente.
    pub fn ultima<R>(&self, f: impl FnOnce(&[u8], u64) -> R) -> R {
        let mut u = self.r.ultima.coge();
        let n = u.n;
        f(u.mem.bytes(n), self.r.num.load(Acquire))
    }
}
impl Drop for Rodaje {
    fn drop(&mut self) {
        self.r.basta.store(true, Release);
        // que esté apagada de verdad cuando se diga que lo está
        for _ in 0..500 {
            if self.r.acabado.load(Acquire) {
                break;
            }
            msleep(2);
        }
    }
}
impl Camara {
    fn interfaz(&self, alterna: u8) -> Resultado<()> { self.ap.manda(Orden::nueva(1, 11, alterna as u16, self.que.flujo as u16), &[]) }
    fn reposa(&self) {
        if !self.ap.ido() {
            let _ = self.interfaz(0); // sin sitio reservado en el cable, la cámara se apaga
        }
        self.ocupada.store(false, Release);
    }
}

/// El hilo que recibe.
fn rueda((r, mut flujo, mut im): (Comun<Dentro>, Flujo, Dma)) {
    let t = r.trato.tamano;
    let (mut m, t0) = (Montador::nuevo(&t), ahora());
    let (mut visto, mut callada) = (t0, false);
    while !r.basta.load(Acquire) && !r.cam.ap.ido() && !callada {
        flujo.recoge(&mut |p| {
            let mut n = 0;
            match p {
                Some(p) => m.paquete(p, im.bytes(t.tope()), |x| n = x.len()),
                None => m.perdido(),
            }
            if n != 0 {
                let mut u = r.ultima.coge();
                core::mem::swap(&mut u.mem, &mut im);
                u.n = n;
                drop(u);
                r.num.fetch_add(1, AcqRel);
                avisa();
                visto = ahora();
            }
        });
        callada = ahora().saturating_sub(visto) > PACIENCIA;
        msleep(2);
    }
    drop(flujo);
    r.cam.reposa();
    let ms = (ahora() - t0).max(1);
    registro!("camara {}: apagada{}; {} imagenes en {}.{} s y {} estropeadas", r.cam.nombre.texto(), if callada { " porque no manda nada" } else { "" }, m.buenas, ms / 1000, ms % 1000 / 100, m.perdidas);
    r.acabado.store(true, Release);
    avisa();
}
/// Despierta a los programas de Linux que esperan una imagen.
fn avisa() {
    // SEGURIDAD: sin punteros.
    unsafe { c::cam_aviso() }
}

// ------------------------------------------------------------------------------------------------ para los programas de Ru Flux
/// Un tamaño, como lo ve un programa: `formato` es 0 (YUY2) o 1 (JPEG) y `ritmo`, cada cuánto, en unidades de 100 ns (el más rápido).
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Medida { ancho: u16, alto: u16, formato: u32, ritmo: u32 }
/// Como la ve un programa (`zcamara` en user/lib/z.h).
#[repr(C)]
struct Ficha { nombre: [u8; 16], producto: [u8; 64], fabricante: u16, modelo: u16, ocupada: u32, n: u32, medidas: [Medida; 24] }
const _: () = assert!(size_of::<Ficha>() == 380);
/// Lo que pide un programa al encenderla; se le devuelve relleno con lo que ha dado la cámara.
#[repr(C)]
struct Pide { nombre: [u8; 16], m: Medida }
const _: () = assert!(size_of::<Pide>() == 28);
fn bytes<T>(t: &T) -> &[u8] {
    // SEGURIDAD: solo se usa con las tres estructuras de arriba, que son números seguidos, sin huecos.
    unsafe { core::slice::from_raw_parts((&raw const *t).cast(), size_of::<T>()) }
}
fn medida(t: &Tamano, ritmo: u32) -> Medida { Medida { ancho: t.ancho, alto: t.alto, formato: (t.formato == Formato::Mjpeg) as u32, ritmo } }

/// Las que tienen encendidas los programas: de quién es cada una y la última imagen que se le ha dado.
static RODAJES: Turno<[Option<(i32, Comun<Rodaje>, u64)>; 4]> = Turno::nuevo([const { None }; 4]);
/// Un programa ha terminado: se apagan las suyas.
pub fn termina(pid: i32) {
    while let Some(v) = { let v = RODAJES.coge().iter_mut().find(|v| v.as_ref().is_some_and(|v| v.0 == pid)).and_then(Option::take); v } {
        drop(v);
    }
}
/// 0: lista de cámaras en `p` (`n` fichas); 1: encender la que dice `p` (una `Pide`), y da un número; con él, 2: copiar en `p` la
/// última imagen si es nueva (0 si no hay) y 3: apagar; 4: cuántas tiene encendidas alguien, también los programas de Linux. `p` es del programa y ya está comprobado.
#[unsafe(no_mangle)]
extern "C" fn camara_sys(que: i64, cual: i64, p: *mut u8, n: i64) -> i64 {
    let Ok(n) = usize::try_from(n) else { return c::E_INVAL };
    let pid = crate::procesos::pid_actual();
    match que {
        0 => {
            let (mut k, mut bien) = (0, true);
            todas(|s| if k < n {
                let mut f = Caja::nueva(Ficha { nombre: s.nombre.relleno(), producto: s.producto.relleno(), fabricante: s.ap.id.0, modelo: s.ap.id.1, ocupada: s.ocupada() as u32, n: 0, medidas: [Medida::default(); 24] });
                let f = &mut *f;
                for (t, m) in s.tamanos().zip(&mut f.medidas) {
                    *m = medida(t, t.ritmos.como_lista().iter().copied().min().unwrap_or(0));
                    f.n += 1;
                }
                bien &= a_usuario(p.wrapping_add(k * size_of::<Ficha>()), bytes(f));
                k += 1;
            });
            return if bien { k as i64 } else { c::E_INVAL };
        }
        1 => {
            let mut b = [0u8; size_of::<Pide>()];
            if !de_usuario(&mut b, p) {
                return c::E_INVAL;
            }
            let (quien, m) = b.split_at(16);
            let nombre = core::ffi::CStr::from_bytes_until_nul(quien).ok().and_then(|s| s.to_str().ok()).unwrap_or("");
            let Some(cam) = busca(nombre) else { return c::E_NOENT };
            let (u16_, u32_) = (|i: usize| u16::from_le_bytes([m[i], m[i + 1]]), |i: usize| u32::from_le_bytes([m[i], m[i + 1], m[i + 2], m[i + 3]]));
            let r = match Rodaje::empieza(&cam, if u32_(4) == 1 { Formato::Mjpeg } else { Formato::Yuy2 }, u16_(0), u16_(2), u32_(8)) {
                Ok(r) => Comun::nuevo(r),
                Err(Fallo::Parado) => return c::E_BUSY,
                Err(_) => return c::E_IO,
            };
            let dado = medida(&r.trato().tamano, r.trato().ritmo);
            if !a_usuario(p.wrapping_add(16), bytes(&dado)) {
                return c::E_INVAL;
            }
            let mut l = RODAJES.coge();
            return match l.iter().position(|v| v.is_none()) {
                Some(i) => { l[i] = Some((pid, r, 0)); i as i64 + 1 }
                None => { drop(l); c::E_BUSY }
            };
        }
        4 => return { let mut k = 0; todas(|s| k += s.ocupada() as i64); k },
        _ => {}
    }
    let Some(i) = usize::try_from(cual - 1).ok().filter(|i| *i < 4) else { return c::E_INVAL };
    let Some((r, dada)) = RODAJES.coge()[i].as_ref().filter(|v| v.0 == pid).map(|v| (v.1.clone(), v.2)) else { return c::E_INVAL };
    match que {
        2 if r.num() == dada => if r.acabado() { c::E_IO } else { 0 },
        2 => {
            let (k, num) = r.ultima(|b, num| (if b.len() <= n && a_usuario(p, b) { b.len() as i64 } else { c::E_INVAL }, num));
            if let Some(v) = RODAJES.coge()[i].as_mut().filter(|v| v.0 == pid) {
                v.2 = num;
            }
            k
        }
        3 => { let v = RODAJES.coge()[i].take(); drop(r); drop(v); 0 }
        _ => c::E_INVAL,
    }
}
