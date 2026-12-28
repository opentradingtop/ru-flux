//! Las descargas: las hace la ventana, en hilos aparte, y no la página. Las galletas que da la página van solo al servidor para el que eran.
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use ru_navega::direccion::{de_casa, limpio, parte};
use ru_programa::archivos::*;
use ru_programa::dentro::{baja, Fin, Nuevo};
use ru_programa::hilos::{hilo, Cerrojo};
use ru_programa::*;

#[derive(Clone, PartialEq)]
pub enum Estado { Espera, Va, Bien, Mal(String), Parada }
#[derive(Clone)]
pub struct Bajada { pub id: u32, pub url: String, pub nombre: String, pub ruta: String, pub hecho: u64, pub total: u64, pub estado: Estado, pub nace: u64, cab: String, galletas: String, publica: bool }
static LISTA: Cerrojo<Vec<Bajada>> = Cerrojo::nuevo(Vec::new());
static HILOS: Cerrojo<u32> = Cerrojo::nuevo(0);

pub fn lista() -> Vec<Bajada> { LISTA.con(|v| v.clone()) }
pub fn en_marcha() -> usize { LISTA.con(|v| v.iter().filter(|b| matches!(b.estado, Estado::Va | Estado::Espera)).count()) }
pub fn cual(id: u32) -> Option<Bajada> { LISTA.con(|v| v.iter().find(|b| b.id == id).cloned()) }
pub fn para(id: u32) { LISTA.con(|v| if let Some(b) = v.iter_mut().find(|b| b.id == id && matches!(b.estado, Estado::Va | Estado::Espera)) { b.estado = Estado::Parada; }); }
pub fn para_todas() { LISTA.con(|v| for b in v { if matches!(b.estado, Estado::Va | Estado::Espera) { b.estado = Estado::Parada; } }); }
/// Quita de la lista las que ya han acabado. Los archivos se quedan.
pub fn limpia() { LISTA.con(|v| v.retain(|b| matches!(b.estado, Estado::Va | Estado::Espera))); }

pub fn carpeta_descargas() -> String {
    let d = format!("{}/Descargas", documentos().c().to_str().unwrap_or("/sys"));
    crea(&d);
    d
}
/// Un nombre que no pise nada: ni lo que hay ni lo que se está bajando.
fn libre(nombre: &str) -> (String, String) {
    let (d, n) = (carpeta_descargas(), limpio(nombre));
    let (a, e) = match n.rsplit_once('.') { Some((a, e)) if !a.is_empty() && e.len() < 8 => (a.to_string(), format!(".{e}")), _ => (n.clone(), String::new()) };
    for i in 0..1000 {
        let k = if i == 0 { n.clone() } else { format!("{a} ({i}){e}") };
        let r = format!("{d}/{k}");
        if mira(&r).is_none() && !LISTA.con(|v| v.iter().any(|b| b.ruta.eq_ignore_ascii_case(&r) && b.estado != Estado::Parada && !matches!(b.estado, Estado::Mal(_)))) { return (r, k); }
    }
    (format!("{d}/{n}"), n)
}
fn apunta(b: Bajada) { LISTA.con(|v| { v.insert(0, b); v.truncate(200); }); }
fn cambia(id: u32, f: impl FnOnce(&mut Bajada)) { LISTA.con(|v| if let Some(b) = v.iter_mut().find(|b| b.id == id) { f(b) }); }
/// Algo que ya ha dado la página entero.
pub fn guarda(id: u32, nombre: &str, d: &[u8]) -> bool {
    let (ruta, nombre) = libre(nombre);
    let bien = guarda_t(&ruta, d);
    apunta(Bajada { id, url: String::new(), nombre, ruta, hecho: d.len() as u64, total: d.len() as u64, estado: if bien { Estado::Bien } else { Estado::Mal("disco".into()) }, nace: ahora_ms(), cab: String::new(), galletas: String::new(), publica: false });
    bien
}
/// Algo que hay que pedir. `cab`: el agente y de dónde se viene; `galletas`, solo para ese servidor.
pub fn pide(id: u32, url: &str, nombre: &str, cab: String, galletas: &str, publica: bool) {
    let (ruta, nombre) = libre(nombre);
    let galletas = galletas.chars().filter(|c| *c >= ' ').collect();
    apunta(Bajada { id, url: url.into(), nombre, ruta, hecho: 0, total: 0, estado: Estado::Espera, nace: ahora_ms(), cab, galletas, publica });
    if HILOS.con(|n| { let si = *n < 3; if si { *n += 1; } si }) && !hilo(trabaja) { HILOS.con(|n| *n -= 1); }
}
/// Cada hilo, hasta que no queden.
fn trabaja() {
    loop {
        let b = LISTA.con(|v| { let b = v.iter_mut().rev().find(|b| b.estado == Estado::Espera)?; b.estado = Estado::Va; b.nace = ahora_ms(); Some(b.clone()) });
        match b { Some(b) => una(&b), None => { HILOS.con(|n| *n -= 1); if !LISTA.con(|v| v.iter().any(|b| b.estado == Estado::Espera)) || HILOS.con(|n| { let si = *n > 0; if !si { *n += 1; } si }) { return; } } }
    }
}
fn una(b: &Bajada) {
    let paso = format!("{}.parte", b.ruta);
    let (mut url, primero) = (b.url.clone(), parte(&b.url).map_or(String::new(), |d| d.origen()));
    let mut fin = Fin::Mal("redir".into());
    for _ in 0..12 {
        let Some(d) = parte(&url) else { fin = Fin::Mal("url".into()); break };
        // una página de fuera no manda a los aparatos de casa
        if b.publica && de_casa(&d.host) { fin = Fin::Mal("casa".into()); break; }
        let mut cab = b.cab.clone();
        if d.origen() == primero && !b.galletas.is_empty() { cab.push_str(&format!("Cookie: {}\r\n", b.galletas)); }
        let Some(mut f) = Nuevo::crea(&paso) else { fin = Fin::Mal("disco".into()); break };
        let (mut hecho, mut dicho, mut lleno) = (0u64, 0u64, false);
        fin = baja(&url, &cab, &mut |_, h| {
            let total = h.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.trim().parse().ok()).unwrap_or(0);
            cambia(b.id, |x| x.total = total);
        }, &mut |t| {
            if !f.escribe(t) { lleno = true; return false; }
            hecho += t.len() as u64;
            let ya = ahora_ms();
            if ya > dicho + 100 { dicho = ya; let mut sigue = false; cambia(b.id, |x| { x.hecho = hecho; sigue = x.estado == Estado::Va; }); return sigue; }
            true
        });
        drop(f);
        if lleno { fin = Fin::Mal("disco".into()); }
        cambia(b.id, |x| x.hecho = hecho);
        match &fin { Fin::Va(u) => url = u.clone(), _ => break }
        fin = Fin::Mal("redir".into());
    }
    let parada = cual(b.id).is_none_or(|x| x.estado == Estado::Parada);
    match fin {
        Fin::Bien if !parada && renombra(&paso, &b.ruta) => { cambia(b.id, |x| { x.estado = Estado::Bien; x.total = x.hecho; }); super::registra(&format!("descargado {} ({} bytes)", b.nombre, cual(b.id).map_or(0, |x| x.hecho))); }
        f => { borra(&paso); if !parada { let m = match f { Fin::Mal(m) => m, _ => "disco".into() }; super::registra(&format!("descarga mal: {m}")); cambia(b.id, |x| x.estado = Estado::Mal(m)); } }
    }
}
