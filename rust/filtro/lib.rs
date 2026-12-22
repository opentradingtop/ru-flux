//! El modo niños: a qué sitios de Internet se puede ir y qué programas se pueden abrir. Lo usa el núcleo (que no deja salir a los demás), así que aquí no se
//! pide memoria: se trabaja sobre los textos de la lista del sistema (`user/res/ninos.txt`) y de los ajustes (`NINOS.TXT`). Sin `unsafe` y con pruebas en el Mac.
#![no_std]
#![forbid(unsafe_code)]
#[cfg(test)]
extern crate std;
pub mod dns;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Web { /** sin Internet */ Nada, /** solo los sitios de la lista */ Lista, /** todo lo que deje pasar un DNS familiar */ Familiar }
/// El DNS familiar: el de Cloudflare que no da las direcciones de sitios para adultos ni con virus, y lleva los buscadores a su búsqueda segura
/// (Google, Bing y DuckDuckGo, comprobado; YouTube no: de ese se encarga `busca`).
pub const FAMILIAR: [u8; 4] = [1, 1, 1, 3];
/// Lo que se puede abrir si los ajustes no dicen otra cosa.
pub const PROGRAMAS: &str = "escaque,snake,mines,blocks,enjambre,paint,calc,escritor,diapos,editor,viewer,player,pdf,files,papelera,browser,polen";
/// Lo que se puede abrir siempre: sin esto no anda lo demás.
const SIEMPRE: &str = "mates,ingles,lengua,geografia,informatica,didacticos,impresoras,acerca,hora";

/// Los ajustes, en su texto: `activo=1`, `edad=10`, `web=lista`, `programas=a,b`, `sitio=…` (los que se añaden) y `sin=…` (los que se quitan).
#[derive(Clone, Copy, Default)]
pub struct Ajustes<'a>(pub &'a str);
impl<'a> Ajustes<'a> {
    fn todos(self, clave: &'a str) -> impl Iterator<Item = &'a str> { self.0.lines().filter_map(move |l| Some(l.trim().strip_prefix(clave)?.strip_prefix('=')?.trim())) }
    fn uno(self, clave: &'a str) -> Option<&'a str> { self.todos(clave).next() }
    pub fn activo(self) -> bool { self.uno("activo") == Some("1") }
    pub fn edad(self) -> u32 { self.uno("edad").and_then(|s| s.parse().ok()).unwrap_or(8).clamp(8, 14) }
    pub fn web(self) -> Web { match self.uno("web") { Some("nada") => Web::Nada, Some("familiar") => Web::Familiar, _ => Web::Lista } }
    /// ¿Se puede abrir este programa del sistema?
    pub fn programa(self, nombre: &str) -> bool {
        let en = |l: &str| l.split(',').any(|p| p.trim().eq_ignore_ascii_case(nombre));
        !nombre.is_empty() && (en(SIEMPRE) || en(self.uno("programas").unwrap_or(PROGRAMAS)))
    }
    pub fn sitios(self) -> impl Iterator<Item = &'a str> { self.todos("sitio").map(limpio).filter(|s| s.contains('.')) }
    fn quitado(self, d: &str) -> bool { self.todos("sin").any(|s| s.eq_ignore_ascii_case(d)) }
}
/// Una web de la lista del sistema.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sitio<'a> { pub dominio: &'a str, pub edad: u32, pub materia: &'a str, pub nombre: &'a str, pub que_es: &'a str, pub en_ingles: &'a str, pub entrada: &'a str, pub otros: &'a str }
pub fn sitios(lista: &str) -> impl Iterator<Item = Sitio<'_>> {
    lista.lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
        let mut p = l.split('|').map(str::trim);
        Some(Sitio { dominio: p.next().filter(|s| s.contains('.'))?, edad: p.next()?.parse().ok()?, materia: p.next()?, nombre: p.next()?, que_es: p.next()?, en_ingles: p.next()?, entrada: p.next()?, otros: p.next()? })
    })
}
/// El dominio de lo que escriban los padres: «https://www.Ejemplo.com/cosas» es «ejemplo.com» (y con él, todo lo que cuelgue de él).
pub fn limpio(s: &str) -> &str {
    let s = s.trim();
    let s = s.split_once("://").map_or(s, |x| x.1);
    let s = s.split(['/', '?', '#']).next().unwrap_or("");
    let s = s.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("");
    let s = s.trim_matches('.');
    if s.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("www.")) { &s[4..] } else { s }
}
/// ¿`host` es `dominio` o cuelga de él?
fn cuelga(host: &str, dominio: &str) -> bool {
    let (h, d) = (host.trim_end_matches('.').as_bytes(), dominio.as_bytes());
    d.len() > 2 && h.len() >= d.len() && h[h.len() - d.len()..].eq_ignore_ascii_case(d) && (h.len() == d.len() || h[h.len() - d.len() - 1] == b'.')
}
/// Las de la lista que tocan a su edad y no se han quitado.
pub fn permitidos<'a>(a: Ajustes<'a>, lista: &'a str) -> impl Iterator<Item = Sitio<'a>> { sitios(lista).filter(move |s| s.edad <= a.edad() && !a.quitado(s.dominio)) }
/// ¿Se puede ir a ese sitio?
pub fn permite(a: Ajustes, lista: &str, host: &str) -> bool {
    match a.web() {
        Web::Nada => false,
        // con el DNS familiar, quien dice que no es él
        Web::Familiar => !host.is_empty(),
        Web::Lista => a.sitios().any(|d| cuelga(host, d)) || permitidos(a, lista).any(|s| cuelga(host, s.dominio) || s.otros.split(',').any(|d| cuelga(host, d.trim()))),
    }
}
/// Los que dan nombres por otro camino (DNS dentro de HTTPS): con ellos un programa se saltaría el filtro.
const POR_OTRO_LADO: [&str; 14] = ["dns.google", "dns.google.com", "cloudflare-dns.com", "one.one.one.one", "dns.quad9.net", "doh.opendns.com", "nextdns.io", "cleanbrowsing.org", "adguard.com", "adguard-dns.com", "controld.com", "mullvad.net", "dns.sb", "use-application-dns.net"];
/// YouTube, y la dirección de Google que lo sirve siempre en modo restringido (es la de restrict.youtube.com).
const YOUTUBE: [&str; 5] = ["youtube.com", "youtube-nocookie.com", "youtu.be", "youtubei.googleapis.com", "youtube.googleapis.com"];
const YOUTUBE_LIMITADO: [u8; 4] = [216, 239, 38, 120];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paso { No, Si, /** sí, pero a esta dirección */ A([u8; 4]) }
/// Qué se hace cuando un programa busca ese nombre.
pub fn busca(a: Ajustes, lista: &str, host: &str) -> Paso {
    if !permite(a, lista, host) || POR_OTRO_LADO.iter().any(|d| cuelga(host, d)) { return Paso::No; }
    if a.web() == Web::Familiar && YOUTUBE.iter().any(|d| cuelga(host, d)) { return Paso::A(YOUTUBE_LIMITADO); }
    Paso::Si
}
/// Las direcciones que han salido de una búsqueda permitida: solo a ellas se puede conectar (no vale escribir el número a mano).
pub struct Vistas { ip: [u32; 2048], sigue: usize }
impl Vistas {
    pub const fn nuevas() -> Vistas { Vistas { ip: [0; 2048], sigue: 0 } }
    pub fn vacia(&mut self) { *self = Vistas::nuevas(); }
    pub fn apunta(&mut self, ip: u32) { if ip != 0 && !self.ip.contains(&ip) { self.ip[self.sigue] = ip; self.sigue = (self.sigue + 1) % self.ip.len(); } }
    pub fn esta(&self, ip: u32) -> bool { ip != 0 && self.ip.contains(&ip) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::vec::Vec;
    const LISTA: &str = include_str!("../../user/res/ninos.txt");
    #[test]
    fn la_lista_esta_bien() {
        let v: Vec<Sitio> = sitios(LISTA).collect();
        assert_eq!(v.len(), LISTA.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).count());
        assert!(v.len() > 25);
        for (i, s) in v.iter().enumerate() {
            assert!((8..=14).contains(&s.edad) && s.entrada.starts_with("https://") && !s.nombre.is_empty() && !s.que_es.is_empty() && !s.en_ingles.is_empty(), "{s:?}");
            assert!(!v[..i].iter().any(|t| t.dominio == s.dominio), "repetido {}", s.dominio);
            // la página de entrada tiene que estar permitida para la edad más pequeña de ese sitio
            let aj = std::format!("activo=1\nedad={}\n", s.edad);
            assert!(permite(Ajustes(&aj), LISTA, limpio(s.entrada)) || permite(Ajustes(&aj), LISTA, s.entrada.split('/').nth(2).unwrap()), "{s:?}");
            for d in s.otros.split(',').filter(|d| !d.is_empty()) { assert!(d.contains('.') && !d.contains('/') && !d.contains(' ') && d.is_ascii(), "{d}"); }
        }
    }
    #[test]
    fn por_edades_y_a_mano() {
        let p = |a: &str, h: &str| permite(Ajustes(a), LISTA, h);
        assert!(p("edad=8", "es.vikidia.org") && p("edad=8", "ES.Vikidia.org.") && p("edad=8", "cdn.scratch.mit.edu") && p("edad=8", "projects.scratch.org"));
        assert!(!p("edad=8", "es.wikipedia.org") && p("edad=12", "es.wikipedia.org") && !p("edad=14", "en.wikipedia.org"));
        for h in ["youtube.com", "scratch.mit.edu.malo.com", "malscratch.mit.edu", "mit.edu", "org", "", ".", "1.2.3.4", "vikidia"] { assert!(!p("edad=14", h), "{h}"); }
        let a = "edad=9\nsitio=https://www.Colegio.example/aula?x=1\nsin=scratch.mit.edu\nsitio=com\n";
        assert!(p(a, "aula.colegio.example") && p(a, "colegio.example") && !p(a, "scratch.mit.edu") && !p(a, "otro.com"));
        assert!(!p("web=nada\nsitio=a.com", "a.com") && p("web=familiar", "cualquiera.com"));
    }
    #[test]
    fn lo_que_se_busca() {
        let b = |a: &str, h: &str| busca(Ajustes(a), LISTA, h);
        assert_eq!((b("edad=8", "scratch.mit.edu"), b("edad=8", "youtube.com"), b("web=familiar", "ejemplo.org")), (Paso::Si, Paso::No, Paso::Si));
        assert_eq!((b("web=familiar", "www.YouTube.com"), b("web=familiar", "noyoutube.com")), (Paso::A([216, 239, 38, 120]), Paso::Si));
        // si los padres lo añaden en la lista, va normal; y lo que da nombres por otro lado, nunca
        assert_eq!((b("sitio=youtube.com", "m.youtube.com"), b("web=familiar", "mozilla.cloudflare-dns.com"), b("sitio=dns.google", "dns.google")), (Paso::Si, Paso::No, Paso::No));
    }
    #[test]
    fn ajustes_y_programas() {
        let a = Ajustes("activo=1\r\nedad=11\r\nweb=familiar\r\nprogramas=calc, Paint\r\n");
        assert!(a.activo() && a.edad() == 11 && a.web() == Web::Familiar && a.programa("calc") && a.programa("paint") && a.programa("mates") && !a.programa("config") && !a.programa("term") && !a.programa(""));
        let b = Ajustes("");
        assert!(!b.activo() && b.edad() == 8 && b.web() == Web::Lista && b.programa("browser") && !b.programa("llavero") && !b.programa("navjs"));
        assert_eq!((Ajustes("edad=99").edad(), Ajustes("edad=3").edad(), Ajustes("edad=x").edad()), (14, 8, 8));
        assert_eq!((limpio("http://user:x@www.a.es:80/b"), limpio(" a.es. "), limpio("")), ("a.es", "a.es", ""));
    }
    #[test]
    fn las_direcciones() {
        let mut v = Vistas::nuevas();
        assert!(!v.esta(0) && !v.esta(5));
        for i in 1..=2049 { v.apunta(i); }
        assert!(v.esta(2049) && !v.esta(1) && v.esta(2) && !v.esta(0));
        v.vacia();
        assert!(!v.esta(2));
    }
}
