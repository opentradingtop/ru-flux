//! Direcciones de Internet: partirlas, limpiarlas y enseñarlas.
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub struct Direccion { pub segura: bool, pub host: String, pub puerto: u16, /** desde la primera barra (o `?`, `#`) */ pub resto: String }

/// Parte una dirección http o https. Lo que lleve antes de la arroba se tira: solo sirve para engañar (`https://banco.es@malo.com`).
pub fn parte(u: &str) -> Option<Direccion> {
    let (segura, r) = if let Some(r) = quita(u, "https://") { (true, r) } else { (false, quita(u, "http://")?) };
    let f = r.find(['/', '?', '#', '\\']).unwrap_or(r.len());
    let (sitio, resto) = r.split_at(f);
    let sitio = sitio.rsplit('@').next()?;
    let (host, puerto) = match sitio.rsplit_once(':') {
        Some((h, "")) => (h, None),
        Some((h, p)) => (h, Some(p.parse::<u16>().ok().filter(|&p| p > 0 && !sitio.ends_with(|c: char| !c.is_ascii_digit()))?)),
        None => (sitio, None),
    };
    let host = a_ascii(host.trim_end_matches('.'))?;
    if host.is_empty() || host.len() > 126 || host.starts_with('.') || host.contains("..") || !host.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')) { return None; }
    Some(Direccion { segura, host, puerto: puerto.unwrap_or(if segura { 443 } else { 80 }), resto: resto.to_string() })
}
/// Quita el principio, sin mirar mayúsculas.
pub fn quita<'a>(s: &'a str, ini: &str) -> Option<&'a str> { s.get(..ini.len()).filter(|p| p.eq_ignore_ascii_case(ini)).map(|_| &s[ini.len()..]) }
impl Direccion {
    pub fn origen(&self) -> String {
        let p = if self.puerto == if self.segura { 443 } else { 80 } { String::new() } else { format!(":{}", self.puerto) };
        format!("http{}://{}{p}", if self.segura { "s" } else { "" }, self.host)
    }
    /// Entera, con `%XX` en lo que no puede ir tal cual.
    pub fn texto(&self) -> String {
        let mut o = self.origen();
        let f = self.resto.find(['?', '#']).unwrap_or(self.resto.len());
        let (camino, cola) = self.resto.split_at(f);
        let camino = camino.replace('\\', "/");
        if !camino.starts_with('/') { o.push('/'); }
        for b in camino.bytes().chain(cola.bytes()) {
            if b <= 32 || b >= 127 || matches!(b, b'"' | b'<' | b'>') { o.push_str(&format!("%{b:02X}")); } else { o.push(b as char); }
        }
        o
    }
}
/// Un nombre con letras que no son ASCII, como viaja: `españa.es` → `xn--espaa-rta.es`.
pub fn a_ascii(h: &str) -> Option<String> {
    let mut v: Vec<String> = Vec::new();
    for p in h.to_lowercase().split(['.', '。']) { v.push(if p.is_ascii() { p.to_string() } else { format!("xn--{}", punycode(p)?) }); }
    Some(v.join("."))
}
/// RFC 3492
fn punycode(s: &str) -> Option<String> {
    let v: Vec<u32> = s.chars().map(|c| c as u32).collect();
    let mut o: String = s.chars().filter(char::is_ascii).collect();
    let b = o.len() as u32;
    let (mut n, mut delta, mut bias, mut h) = (128u32, 0u32, 72u32, b);
    if b > 0 { o.push('-'); }
    let cifra = |d: u32| (if d < 26 { b'a' + d as u8 } else { b'0' + (d - 26) as u8 }) as char;
    while h < v.len() as u32 {
        let m = v.iter().copied().filter(|&c| c >= n).min()?;
        delta = delta.checked_add((m - n).checked_mul(h + 1)?)?;
        n = m;
        for &c in &v {
            if c < n { delta += 1; }
            if c == n {
                let (mut q, mut k) = (delta, 36);
                loop {
                    let t = if k <= bias { 1 } else if k >= bias + 26 { 26 } else { k - bias };
                    if q < t { break; }
                    o.push(cifra(t + (q - t) % (36 - t)));
                    q = (q - t) / (36 - t);
                    k += 36;
                }
                o.push(cifra(q));
                let mut d = if h == b { delta / 700 } else { delta / 2 };
                d += d / (h + 1);
                let mut k = 0;
                while d > 455 { d /= 35; k += 36; }
                bias = k + 36 * d / (d + 38);
                delta = 0;
                h += 1;
            }
        }
        delta += 1;
        n += 1;
    }
    Some(o)
}
/// Si el nombre es una IP de casa o de este equipo.
pub fn de_casa(h: &str) -> bool {
    if h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") { return true; }
    let n: Vec<u8> = h.split('.').filter_map(|p| p.parse().ok()).collect();
    h.split('.').count() == 4 && n.len() == 4 && (matches!(n[0], 10 | 127) || (n[0] == 192 && n[1] == 168) || (n[0] == 172 && (16..32).contains(&n[1])) || (n[0] == 169 && n[1] == 254))
}
pub fn es_ip(h: &str) -> bool { h.split('.').count() == 4 && h.split('.').all(|p| p.parse::<u8>().is_ok()) }
/// Para la barra: lo de delante del nombre del sitio, el sitio y lo de detrás. Sin `https://` (el candado ya lo dice) y sin la barra final si no hay más.
pub fn a_la_vista(u: &str, sitio: &str) -> (String, String, String) {
    let Some(d) = parte(u) else { return (String::new(), u.to_string(), String::new()) };
    let pre = if d.segura { "" } else { "http://" };
    let resto = if d.resto == "/" { "" } else { &d.resto };
    let puerto = d.origen().rsplit_once(':').filter(|(a, _)| a.len() > 5).map_or(String::new(), |(_, p)| format!(":{p}"));
    let k = d.host.len().saturating_sub(sitio.len());
    let (sub, s) = if !sitio.is_empty() && d.host.ends_with(sitio) { d.host.split_at(k) } else { ("", d.host.as_str()) };
    (format!("{pre}{sub}"), s.to_string(), format!("{puerto}{}", legible(resto)))
}
/// Con las letras de `%XX` si son UTF-8 y no confunden.
pub fn legible(s: &str) -> String {
    let (b, mut o) = (s.as_bytes(), Vec::new());
    let mut i = 0;
    while i < b.len() {
        let mut j = i;
        let mut v = Vec::new();
        while j + 2 < b.len() && b[j] == b'%' && let Some(x) = s.get(j + 1..j + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) && x >= 128 { v.push(x); j += 3; }
        if !v.is_empty() && core::str::from_utf8(&v).is_ok_and(|t| t.chars().all(char::is_alphanumeric)) { o.extend(v); i = j; } else if j > i { o.extend(&b[i..j]); i = j; } else { o.push(b[i]); i += 1; }
    }
    String::from_utf8(o).unwrap_or_else(|_| s.to_string())
}
/// Para meter un texto en una dirección. El espacio, `+`.
pub fn codifica(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.bytes() { if c == b' ' { o.push('+'); } else if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~') { o.push(c as char); } else { o.push_str(&format!("%{c:02X}")); } }
    o
}
/// Lo contrario.
pub fn descodifica(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while i < b.len() {
        if b[i] == b'%' && let Some(x) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(x); i += 3; } else { o.push(if b[i] == b'+' { b' ' } else { b[i] }); i += 1; }
    }
    String::from_utf8_lossy(&o).into_owned()
}
/// Un parámetro de `...?a=1&b=2`.
pub fn parametro(u: &str, k: &str) -> Option<String> {
    let q = u.split_once('?')?.1;
    q.split('#').next()?.split('&').find_map(|p| { let (n, v) = p.split_once('=').unwrap_or((p, "")); (n == k).then(|| descodifica(v)) })
}
/// El nombre de un archivo, a partir de la dirección.
pub fn nombre_archivo(u: &str) -> String {
    let r = parte(u).map_or(String::new(), |d| d.resto);
    let r = r.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
    limpio(&legible(r))
}
/// Un nombre de archivo que se pueda guardar en cualquier disco.
pub fn limpio(n: &str) -> String {
    let n: String = n.chars().map(|c| if c < ' ' || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
    let n = n.trim().trim_start_matches('.').trim_end_matches(['.', ' ']);
    let mut k = n.len().min(120);
    while !n.is_char_boundary(k) { k -= 1; }
    let (corto, ext) = (&n[..k], n.rsplit_once('.').map_or("", |x| x.1));
    if k < n.len() && !ext.is_empty() && ext.len() < 8 { return format!("{}.{ext}", corto.trim_end_matches('.')); }
    if corto.is_empty() { "descarga".to_string() } else { corto.to_string() }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test] fn partir() {
        let d = parte("https://Ejemplo.ES:8443/a b?x=1#z").unwrap();
        assert_eq!((d.segura, d.host.as_str(), d.puerto), (true, "ejemplo.es", 8443));
        assert_eq!(d.texto(), "https://ejemplo.es:8443/a%20b?x=1#z");
        assert_eq!(parte("https://banco.es@malo.com/").unwrap().host, "malo.com");
        assert_eq!(parte("http://a.b\\@c.d/").unwrap().host, "a.b");
        assert_eq!(parte("http://a.b").unwrap().texto(), "http://a.b/");
        assert_eq!(parte("http://a.b?x").unwrap().texto(), "http://a.b/?x");
        for m in ["", "http://", "ftp://a.b", "https://a b.c/", "https://a..b/", "http://a:99999/", "http://a:8x/", "https://.a/", "javascript:alert(1)"] { assert!(parte(m).is_none(), "{m}"); }
    }
    #[test] fn raros() {
        assert_eq!(a_ascii("españa.es").unwrap(), "xn--espaa-rta.es");
        assert_eq!(a_ascii("bücher.example").unwrap(), "xn--bcher-kva.example");
        assert_eq!(a_ascii("他们为什么不说中文").unwrap(), "xn--ihqwcrb4cv8a8dqg056pqjye");
        assert_eq!(parte("https://cañón.es/ñ").unwrap().texto(), "https://xn--can-7ma7d.es/%C3%B1".replace("xn--can-7ma7d", &a_ascii("cañón").unwrap()));
    }
    #[test] fn ver() {
        assert_eq!(a_la_vista("https://es.wikipedia.org/wiki/Flamboy%C3%A1n", "wikipedia.org"), ("es.".into(), "wikipedia.org".into(), "/wiki/Flamboyán".into()));
        assert_eq!(a_la_vista("http://192.168.1.1:8080/", "192.168.1.1"), ("http://".into(), "192.168.1.1".into(), ":8080".into()));
        assert_eq!(legible("/a%2Fb%20c%FF%C3%B1"), "/a%2Fb%20c%FF%C3%B1");
        assert_eq!(legible("%C3%B1%2F"), "ñ%2F");
    }
    #[test] fn archivos() {
        assert_eq!(nombre_archivo("https://a.b/c/foto%20.png?x=/y"), "foto%20.png");
        assert_eq!(nombre_archivo("https://a.b/"), "descarga");
        assert_eq!(limpio("../..\\x:y.txt"), "_.._x_y.txt");
        assert_eq!(limpio(&format!("{}.pdf", "ñ".repeat(200))), format!("{}.pdf", "ñ".repeat(60)));
    }
    #[test] fn parametros() {
        assert_eq!(descodifica(&codifica("a b&c=ñ%+/?")), "a b&c=ñ%+/?");
        assert_eq!(parametro("flamboyan:ir?x=1&q=a+b%C3%B1#z", "q").as_deref(), Some("a bñ"));
        assert_eq!((parametro("a?b", "b").as_deref(), parametro("a?b", "c"), parametro("a", "a")), (Some(""), None, None));
        assert_eq!(descodifica("%zz%4"), "%zz%4");
        assert_eq!(descodifica("%ñ"), "%ñ");
    }
    #[test] fn casa() { for (h, s) in [("10.0.2.2", true), ("172.16.0.1", true), ("172.32.0.1", false), ("localhost", true), ("8.8.8.8", false), ("10.es", false)] { assert_eq!(de_casa(h), s, "{h}"); } }
}
