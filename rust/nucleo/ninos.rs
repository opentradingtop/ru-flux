//! El modo niños en el núcleo: guarda los ajustes y la lista de webs mientras dura la sesión y contesta a quien pregunta (`kernel/sesion.c`,
//! `kernel/guardia.c` y `kernel/net.c`). Lo que se permite y lo que no está en `ru_filtro`, con sus pruebas.
use crate::cerrojo::Cerrojo;
use core::ffi::{c_char, CStr};
use crate::registro;
use ru_filtro::{busca, dns, Ajustes, Paso, Vistas, Web, FAMILIAR};

/// Un texto con sitio fijo.
struct Texto<const N: usize> { b: [u8; N], n: usize }
impl<const N: usize> Texto<N> {
    const fn nuevo() -> Self { Texto { b: [0; N], n: 0 } }
    /// Se queda con lo que cabe, sin partir una línea.
    fn pon(&mut self, t: &[u8]) -> bool {
        let cabe = t.len() <= N;
        let t = if cabe { t } else { &t[..t[..N].iter().rposition(|&c| c == b'\n').unwrap_or(0)] };
        self.b[..t.len()].copy_from_slice(t);
        self.n = t.len();
        cabe
    }
    fn texto(&self) -> &str {
        match core::str::from_utf8(&self.b[..self.n]) { Ok(t) => t, Err(e) => core::str::from_utf8(&self.b[..e.valid_up_to()]).unwrap_or("") }
    }
}
struct Estado { ajustes: Texto<8192>, lista: Texto<24576>, vistas: Vistas }
impl Estado {
    fn ajustes(&self) -> Ajustes<'_> { Ajustes(self.ajustes.texto()) }
    fn busca(&self, h: &str) -> Paso { busca(self.ajustes(), self.lista.texto(), h) }
}
static E: Cerrojo<Estado> = Cerrojo::nuevo(Estado { ajustes: Texto::nuevo(), lista: Texto::nuevo(), vistas: Vistas::nuevas() });

fn trozo<'a>(d: *const u8, n: u64) -> &'a [u8] {
    // SEGURIDAD: quien llama da `n` bytes suyos que duran toda la llamada; sin puntero, nada.
    if d.is_null() { &[] } else { unsafe { core::slice::from_raw_parts(d, n as usize) } }
}
fn cadena<'a>(s: *const c_char) -> &'a str {
    // SEGURIDAD: texto del núcleo terminado en cero, que dura toda la llamada.
    unsafe { CStr::from_ptr(s) }.to_str().unwrap_or("")
}
/// Empieza una sesión de niños: los ajustes (`NINOS.TXT`) y la lista del sistema (`ninos.txt`). Se olvida lo que se hubiera visitado antes.
#[unsafe(no_mangle)]
extern "C" fn ninos_pon(a: *const u8, na: u64, l: *const u8, nl: u64) {
    let mut e = E.coge();
    let bien = e.ajustes.pon(trozo(a, na)) & e.lista.pon(trozo(l, nl));
    e.vistas.vacia();
    let (edad, web) = (e.ajustes().edad(), e.ajustes().web());
    drop(e);
    registro!("ninos: {edad} anos, web {web:?}{}", if bien { "" } else { " (la lista no cabe entera)" });
}
/// ¿Están activados, según ese texto?
#[unsafe(no_mangle)]
extern "C" fn ninos_activo(a: *const u8, na: u64) -> i32 { core::str::from_utf8(trozo(a, na)).is_ok_and(|t| Ajustes(t).activo()) as i32 }
#[unsafe(no_mangle)]
extern "C" fn ninos_programa(n: *const c_char) -> i32 { E.coge().ajustes().programa(cadena(n)) as i32 }
/// Un nombre que busca un programa de Ru Flux: 0 no, 1 sí, y si no la dirección que se le da.
#[unsafe(no_mangle)]
extern "C" fn ninos_nombre(h: *const c_char) -> u32 {
    let mut e = E.coge();
    match e.busca(cadena(h)) { Paso::No => 0, Paso::Si => 1, Paso::A(ip) => { let ip = u32::from_le_bytes(ip); e.vistas.apunta(ip); ip } }
}
/// Una consulta de un programa de Linux: 0 puede salir; más de 0, lo que ocupa en `o` lo que se le contesta aquí mismo; menos, no se entiende.
#[unsafe(no_mangle)]
extern "C" fn ninos_consulta(q: *const u8, n: u64, o: *mut u8, cabe: u64) -> i32 {
    let q = trozo(q, n);
    // SEGURIDAD: `o` son `cabe` bytes de quien llama, y no se pisan con la consulta.
    let o = unsafe { core::slice::from_raw_parts_mut(o, cabe as usize) };
    let mut h = [0; 256];
    let Some(h) = dns::nombre(q, &mut h) else { return -1 };
    let mut e = E.coge();
    let k = match e.busca(h) { Paso::Si => return 0, Paso::No => dns::no_existe(q, o), Paso::A(ip) => { e.vistas.apunta(u32::from_le_bytes(ip)); dns::responde(q, ip, o) } };
    if k == 0 { -1 } else { k as i32 }
}
/// Una dirección que ha salido de una búsqueda permitida.
#[unsafe(no_mangle)]
extern "C" fn ninos_ve(ip: u32) { E.coge().vistas.apunta(ip) }
#[unsafe(no_mangle)]
extern "C" fn ninos_ip(ip: u32) -> i32 { E.coge().vistas.esta(ip) as i32 }
/// El servidor de nombres que toca, o 0 si es el de la red.
#[unsafe(no_mangle)]
extern "C" fn ninos_dns() -> u32 { if E.coge().ajustes().web() == Web::Familiar { u32::from_le_bytes(FAMILIAR) } else { 0 } }
