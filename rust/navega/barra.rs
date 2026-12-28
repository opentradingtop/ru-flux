//! La barra: lo que se escribe puede ser una dirección o algo que buscar.
use crate::direccion::{es_ip, parte, quita};
use alloc::format;
use alloc::string::{String, ToString};

pub struct Buscador { pub nombre: &'static str, pub clave: &'static str, pub url: &'static str }
/// Sin JavaScript obligatorio: son los que van bien en Corola. El primero es el de fábrica.
pub const BUSCADORES: [Buscador; 6] = [
    Buscador { nombre: "DuckDuckGo", clave: "@d", url: "https://html.duckduckgo.com/html/?q=" },
    Buscador { nombre: "Wikipedia", clave: "@w", url: "https://es.wikipedia.org/w/index.php?search=" },
    Buscador { nombre: "Mojeek", clave: "@m", url: "https://www.mojeek.com/search?q=" },
    Buscador { nombre: "Brave", clave: "@b", url: "https://search.brave.com/search?q=" },
    Buscador { nombre: "Bing", clave: "@bi", url: "https://www.bing.com/search?q=" },
    Buscador { nombre: "Google", clave: "@g", url: "https://www.google.com/search?q=" },
];
#[derive(Debug, PartialEq, Clone)]
pub enum Escrito {
    Nada,
    /// Una página propia (`flamboyan:historial`): lo de detrás de los dos puntos.
    Interna(String),
    /// Una dirección. Con `dudosa` no se puso http ni https: se prueba primero la segura.
    Direccion { url: String, dudosa: bool },
    /// Algo que buscar: qué y con cuál.
    Busca { que: String, con: usize },
}
fn acaba_en_dominio(h: &str) -> bool {
    let Some((antes, fin)) = h.rsplit_once('.') else { return false };
    !antes.is_empty() && fin.len() >= 2 && (fin.bytes().all(|b| b.is_ascii_alphabetic()) || fin.starts_with("xn--")) && !matches!(fin, "txt" | "html" | "htm" | "js" | "css" | "jpg" | "png" | "gif" | "pdf" | "zip" | "exe" | "doc" | "docx" | "xls" | "xlsx" | "json" | "xml" | "c" | "rs" | "py")
}
pub fn entiende(s: &str, buscador: usize) -> Escrito {
    let s = s.trim();
    if s.is_empty() { return Escrito::Nada; }
    if let Some(r) = quita(s, "flamboyan:") { return Escrito::Interna(r.trim_start_matches('/').to_string()); }
    if let Some((c, r)) = s.split_once(' ') && let Some(i) = BUSCADORES.iter().position(|b| b.clave.eq_ignore_ascii_case(c)) && !r.trim().is_empty() { return Escrito::Busca { que: r.trim().to_string(), con: i }; }
    let busca = |q: &str| Escrito::Busca { que: q.trim().to_string(), con: buscador.min(BUSCADORES.len() - 1) };
    if let Some(r) = s.strip_prefix('?') { return if r.trim().is_empty() { Escrito::Nada } else { busca(r) }; }
    if quita(s, "http://").or(quita(s, "https://")).is_some() {
        return match parte(s) { Some(d) => Escrito::Direccion { url: d.texto(), dudosa: false }, None => busca(s) };
    }
    let cabeza = s.split(['/', '?', '#']).next().unwrap_or("");
    if cabeza.contains(char::is_whitespace) || cabeza.contains('@') { return busca(s); }
    let (h, puerto) = cabeza.rsplit_once(':').map_or((cabeza, None), |(h, p)| (h, Some(p)));
    if puerto.is_some_and(|p| p.parse::<u16>().is_err()) { return busca(s); }
    let Some(d) = parte(&format!("https://{s}")) else { return busca(s) };
    if !(h.eq_ignore_ascii_case("localhost") || es_ip(h) || acaba_en_dominio(&d.host) || (puerto.is_some() && !h.is_empty()) || (s.len() > cabeza.len() && s.ends_with('/') && !h.is_empty())) { return busca(s); }
    // en casa casi nada lleva https
    if crate::direccion::de_casa(&d.host) || (!d.host.contains('.')) || puerto.is_some_and(|p| p != "443") { return parte(&format!("http://{s}")).map_or(Escrito::Nada, |d| Escrito::Direccion { url: d.texto(), dudosa: false }); }
    Escrito::Direccion { url: d.texto(), dudosa: true }
}
/// La dirección de una búsqueda. Wikipedia, en el idioma del sistema (`es`, `en`, `de`).
pub fn busqueda(que: &str, con: usize, lengua: &str) -> String {
    let b = &BUSCADORES[con.min(BUSCADORES.len() - 1)];
    let u = if b.nombre == "Wikipedia" { b.url.replacen("//es.", &format!("//{lengua}."), 1) } else { b.url.to_string() };
    u + &crate::direccion::codifica(que)
}
#[cfg(test)]
mod pruebas {
    use super::*;
    fn d(url: &str, dudosa: bool) -> Escrito { Escrito::Direccion { url: url.into(), dudosa } }
    fn b(que: &str) -> Escrito { Escrito::Busca { que: que.into(), con: 0 } }
    #[test] fn direcciones() {
        for (s, r) in [("ejemplo.es", d("https://ejemplo.es/", true)), (" ejemplo.es/a b ", d("https://ejemplo.es/a%20b", true)), ("HTTP://Ejemplo.es", d("http://ejemplo.es/", false)), ("localhost:3000/x", d("http://localhost:3000/x", false)), ("192.168.1.1", d("http://192.168.1.1/", false)),
            ("8.8.8.8", d("https://8.8.8.8/", true)), ("router/", d("http://router/", false)), ("nas:5000", d("http://nas:5000/", false)), ("españa.es", d("https://xn--espaa-rta.es/", true)), ("a.b.co.uk?x=1", d("https://a.b.co.uk/?x=1", true)), ("ejemplo.es:443", d("https://ejemplo.es/", true))] { assert_eq!(entiende(s, 0), r, "{s}"); }
    }
    #[test] fn busquedas() {
        for s in ["gatos", "qué es rust?", "main.rs", "notas.txt", "3.14", "javascript:alert(1)", "data:text/html,x", "hola: mundo", "yo@correo.es", "https://", "file:///etc", "node.js", "a.b c"] { assert_eq!(entiende(s, 0), b(s), "{s}"); }
        assert_eq!(entiende("?ejemplo.es", 0), b("ejemplo.es"));
        assert_eq!(entiende("@w árbol", 0), Escrito::Busca { que: "árbol".into(), con: 1 });
        assert_eq!(entiende("  ", 0), Escrito::Nada);
        assert_eq!(entiende("flamboyan:historial", 0), Escrito::Interna("historial".into()));
        assert_eq!(busqueda("a b&c ñ", 0, "es"), "https://html.duckduckgo.com/html/?q=a+b%26c+%C3%B1");
        assert_eq!(busqueda("x", 1, "de"), "https://de.wikipedia.org/w/index.php?search=x");
        assert_eq!(entiende("x", 99), Escrito::Busca { que: "x".into(), con: BUSCADORES.len() - 1 });
    }
}
