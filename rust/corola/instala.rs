//! Lo que el instalador necesita saber de una app antes de instalarla: cómo se llama, su icono, qué va a pedir (Internet, cámara…), qué
//! no va a funcionar, qué librerías trae de Internet y qué archivos usa de su carpeta. Solo lee texto: no ejecuta nada de la app.
use alloc::{format, string::{String, ToString}, vec::Vec};

/// Lo que puede pedir una app
pub mod pide { pub const RED: u32 = 1; pub const CAMARA: u32 = 2; pub const MICRO: u32 = 4; pub const POSICION: u32 = 8; pub const SERIE: u32 = 16; pub const AVISOS: u32 = 32; }
/// Lo que el motor no tiene
pub mod falta { pub const WEBGL: u32 = 1; pub const WEBGPU: u32 = 2; pub const VOZ: u32 = 4; pub const DICTADO: u32 = 8; pub const WASM: u32 = 16; pub const BLUETOOTH: u32 = 32; pub const USB: u32 = 64; pub const LLAMADAS: u32 = 128; pub const MIDI: u32 = 256; pub const VIDEO: u32 = 512; }

#[derive(Default, Debug)]
pub struct Analisis { pub titulo: String, pub color: Option<u32>, pub icono: String, pub pide: u32, pub falta: u32, pub fuera: Vec<String>, pub cerca: Vec<String> }

const TOPE: usize = 400;
fn mete(v: &mut Vec<String>, s: String) { if !s.is_empty() && s.len() < 1000 && v.len() < TOPE && !v.contains(&s) { v.push(s); } }
fn sin_ancla(s: &str) -> &str { s.split('#').next().unwrap_or("") }
fn es_red(s: &str) -> bool { let b = s.as_bytes(); (b.len() > 8 && b[..7].eq_ignore_ascii_case(b"http://")) || (b.len() > 9 && b[..8].eq_ignore_ascii_case(b"https://")) }
/// tiene esquema (data:, blob:, mailto:…)
fn con_esquema(s: &str) -> bool { s.find(':').is_some_and(|i| i > 0 && s.as_bytes()[..i].iter().all(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c))) }
/// la extensión, en minúsculas, sin lo que va detrás de `?`
pub fn extension(s: &str) -> String {
    let s = sin_ancla(s).split('?').next().unwrap_or(""); let s = match s.find("://") { Some(i) => match s[i + 3..].find('/') { Some(j) => &s[i + 3 + j..], None => return String::new() }, None => s };
    let n = s.rsplit('/').next().unwrap_or(""); match n.rfind('.') { Some(i) if n.len() - i <= 6 => n[i + 1..].to_ascii_lowercase(), _ => String::new() }
}
/// Une una dirección relativa con la del archivo que la nombra, como un navegador
pub fn une(base: &str, s: &str) -> String {
    let s = s.trim(); if con_esquema(s) { return s.to_string(); } let Some(i) = base.find("://") else { return s.to_string() };
    if let Some(r) = s.strip_prefix("//") { return format!("{}://{r}", &base[..i]); } let raiz = base[i + 3..].find('/').map_or(base.len(), |j| i + 3 + j); let camino = base[raiz..].split(['?', '#']).next().unwrap_or("");
    if s.is_empty() { return base.to_string(); } if s.starts_with('?') { return format!("{}{}{s}", &base[..raiz], if camino.is_empty() { "/" } else { camino }); }
    let (p, resto) = match s.find(['?', '#']) { Some(k) => s.split_at(k), None => (s, "") }; let entero = if p.starts_with('/') { p.to_string() } else { format!("{}/{p}", &camino[..camino.rfind('/').unwrap_or(0)]) };
    let mut v: Vec<&str> = Vec::new(); let mut trozos = entero.split('/').skip(1).peekable(); while let Some(t) = trozos.next() { let fin = trozos.peek().is_none(); match t { "." => if fin { v.push("") }, ".." => { v.pop(); if fin { v.push("") } } _ => v.push(t) } }
    format!("{}/{}{resto}", &base[..raiz], v.join("/"))
}
/// `&amp;` y compañía, en un atributo
fn entidades(s: &str) -> String {
    if !s.contains('&') { return s.to_string(); } let mut o = String::new(); let mut r = s;
    while let Some(i) = r.find('&') { o.push_str(&r[..i]); r = &r[i..]; let f = r[..r.len().min(12)].find(';').filter(|f| *f > 1); let c = f.and_then(|f| { let n = &r[1..f]; match n { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '),
        "mdash" => Some('—'), "ndash" => Some('–'), "middot" => Some('·'), "aacute" => Some('á'), "eacute" => Some('é'), "iacute" => Some('í'), "oacute" => Some('ó'), "uacute" => Some('ú'), "ntilde" => Some('ñ'),
        _ => n.strip_prefix('#').and_then(|n| match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok(), None => n.parse().ok() }).and_then(char::from_u32) } });
        match (c, f) { (Some(c), Some(f)) => { o.push(c); r = &r[f + 1..]; } _ => { o.push('&'); r = &r[1..]; } } }
    o.push_str(r); o
}
/// Los sitios que reparten librerías y letras
const REPARTEN: [&str; 21] = ["cdnjs.cloudflare.com", "cdn.jsdelivr.net", "unpkg.com", "esm.sh", "esm.run", "cdn.tailwindcss.com", "fonts.googleapis.com", "fonts.gstatic.com", "code.jquery.com", "cdn.skypack.dev", "ajax.googleapis.com", "cdn.plot.ly", "d3js.org", "stackpath.bootstrapcdn.com", "maxcdn.bootstrapcdn.com", "use.fontawesome.com",
    "ga.jspm.io", "cdn.socket.io", "rsms.me", "cdn.statically.io", "polyfill.io"];
fn reparte(u: &str) -> bool { let Some(i) = u.find("://") else { return false }; let h = u[i + 3..].split(['/', '?', '#', ':']).next().unwrap_or(""); REPARTEN.contains(&h) }
const LIBRO: [&str; 6] = ["js", "mjs", "css", "ttf", "otf", "wasm"];
/// lo que puede estar junto al HTML
const JUNTO: [&str; 27] = ["js", "mjs", "css", "ttf", "otf", "woff", "woff2", "png", "jpg", "jpeg", "gif", "svg", "webp", "ico", "bmp", "json", "geojson", "csv", "txt", "md", "xml", "wav", "mp3", "html", "htm", "bin", "glsl"];
/// letras que el motor no lee: no hace falta bajarlas
fn inutil(u: &str) -> bool { matches!(extension(u).as_str(), "woff" | "woff2" | "eot") }
fn apunta(u: &str, base: Option<&str>, a: &mut Analisis, seguro: bool) {
    let u = u.trim(); if u.is_empty() || u.starts_with('#') || u.contains(['{', '}', '<', '>', '"', '\\', '\n']) || u.contains("${") { return; } let u = sin_ancla(u); let r = if u.starts_with("//") { format!("https:{u}") } else { u.to_string() };
    let red = es_red(&r); if !red && con_esquema(&r) { return; }
    if red || base.is_some() { let r = if red { r } else { une(base.unwrap_or(""), &r) }; if r.contains(' ') || inutil(&r) { return; } let e = extension(&r); if seguro || LIBRO.contains(&e.as_str()) { mete(&mut a.fuera, r); } }
    else { let r = r.split('?').next().unwrap_or(""); let r = r.strip_prefix("./").unwrap_or(r).trim_start_matches('/'); if !r.contains("..") && JUNTO.contains(&extension(r).as_str()) { mete(&mut a.cerca, decodifica(r)); } }
}
fn decodifica(s: &str) -> String { let b = s.as_bytes(); let mut o = Vec::new(); let mut i = 0; while i < b.len() { if b[i] == b'%' && i + 2 < b.len() && let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(v); i += 3; continue; } o.push(b[i]); i += 1; } String::from_utf8(o).unwrap_or_else(|_| s.to_string()) }
/// Una hoja de estilos: `@import` y `url()`
fn mira_css(s: &str, base: Option<&str>, a: &mut Analisis) {
    let mut r = s; while let Some(i) = r.find("url(") { r = &r[i + 4..]; let Some(f) = r.find(')') else { break }; let u = r[..f].trim().trim_matches(['"', '\'']); if !u.starts_with("data:") && u.len() < 900 { apunta(u, base, a, true); } if u.starts_with("data:") { continue; } r = &r[f..]; }
    let mut r = s; while let Some(i) = r.find("@import") { r = &r[i + 7..]; let t = r.trim_start(); if let Some(q) = t.chars().next().filter(|c| *c == '"' || *c == '\'') && let Some(f) = t[1..].find(q) { apunta(&t[1..1 + f], base, a, true); } }
}
/// Un guion: lo que importa, las librerías que carga él solo y los archivos de su carpeta
fn mira_js(s: &str, base: Option<&str>, a: &mut Analisis) {
    let b = s.as_bytes(); let es = |c: u8| c == b'"' || c == b'\'' || c == b'`';
    let mut i = 0; while i < b.len() { let c = b[i];
        if c == b':' && b[i..].starts_with(b"://") && i >= 4 { let e = if b[i - 1] | 32 == b's' { 5 } else { 4 }; if i > e && b[i - e..i].eq_ignore_ascii_case(if e == 5 { b"https" } else { b"http" }) && es(b[i - e - 1]) { let q = b[i - e - 1]; let mut f = i; while f < b.len() && f < i + 600 && b[f] != q && b[f] > b' ' { f += 1; }
                if f < b.len() && b[f] == q && let Some(u) = s.get(i - e..f) { let x = extension(u); let importa = importado(b, i - e - 1); if importa || LIBRO.contains(&x.as_str()) && x != "wasm" || (reparte(u) && !u.ends_with('/') && !matches!(x.as_str(), "json" | "wasm") && !solo_paquete(u)) { apunta(u, base, a, true); } i = f; } } }
        else if es(c) && i > 3 && b[i - 1].is_ascii_alphanumeric() {   // …archivo.ext"  : hacia atrás hasta la comilla que lo abre
            let mut p = i - 1; while p > 0 && i - p <= 6 && b[p].is_ascii_alphanumeric() { p -= 1; } if b[p] == b'.' && let Some(e) = s.get(p + 1..i) && JUNTO.contains(&e.to_ascii_lowercase().as_str()) { let mut k = p; while k > 0 && i - k < 200 && b[k] != c && b[k] != b'\n' { k -= 1; }
                if b[k] == c && let Some(u) = s.get(k + 1..i) && !u.contains("://") && !u.contains(['*', ',', '(', '|', '=', ';', '$', '+']) { let importa = importado(b, k); if base.is_none() || (importa && u.starts_with(['.', '/'])) { apunta(u, base, a, importa); } } } }
        else if es(c) && base.is_some() && importado(b, i) && let Some(f) = b[i + 1..b.len().min(i + 300)].iter().position(|x| *x == c) && let Some(u) = s.get(i + 1..i + 1 + f) && u.starts_with(['.', '/']) { apunta(u, base, a, true); i += f; }   // import "/v135/x" (esm.sh), sin extensión
        i += 1; }
}
/// "https://cdn.jsdelivr.net/npm/paquete@1.2": la carpeta de una librería, no un archivo
fn solo_paquete(u: &str) -> bool { u.contains("jsdelivr.net/npm/") && extension(u).parse::<u32>().is_ok() || u.contains("jsdelivr.net/npm/") && !u.contains("+esm") && extension(u).is_empty() || u.ends_with("/wasm") || u.ends_with("/dist") }
/// ¿la comilla de `i` va detrás de `from`, `import` o `import(`?
fn importado(b: &[u8], i: usize) -> bool { let mut k = i; let atras = |k: &mut usize| while *k > 0 && b[*k - 1].is_ascii_whitespace() { *k -= 1; }; atras(&mut k); if k > 0 && b[k - 1] == b'(' { k -= 1; atras(&mut k); return b[..k].ends_with(b"import"); } b[..k].ends_with(b"from") || b[..k].ends_with(b"import") }

/// Un trozo de la etiqueta que empieza en `s` (detrás de `<nombre`): sus atributos y dónde acaba
fn atributos(s: &str) -> (Vec<(String, String)>, usize) {
    let b = s.as_bytes(); let mut v = Vec::new(); let mut i = 0;
    while i < b.len() && b[i] != b'>' { if b[i].is_ascii_whitespace() || b[i] == b'/' { i += 1; continue; } let k = i; while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') { i += 1; } let n = s.get(k..i).unwrap_or("").to_ascii_lowercase(); if i == k { i += 1; }
        while i < b.len() && b[i].is_ascii_whitespace() { i += 1; } let mut val = ""; if i < b.len() && b[i] == b'=' { i += 1; while i < b.len() && b[i].is_ascii_whitespace() { i += 1; }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') { let q = b[i]; let k = i + 1; i = k; while i < b.len() && b[i] != q { i += 1; } val = s.get(k..i).unwrap_or(""); i += 1; } else { let k = i; while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' { i += 1; } val = s.get(k..i).unwrap_or(""); } }
        if v.len() < 60 { v.push((n, entidades(val))); } }
    (v, (i + 1).min(s.len()))
}
fn busca(s: &str, que: &str) -> Option<usize> { let (b, q) = (s.as_bytes(), que.as_bytes()); if b.len() < q.len() { return None; } (0..=b.len() - q.len()).find(|&i| b[i] == b'<' && b[i..i + q.len()].eq_ignore_ascii_case(q)) }
fn color(s: &str) -> Option<u32> { let h = s.trim().strip_prefix('#')?; let v = u32::from_str_radix(h, 16).ok()?; match h.len() { 3 => Some((v >> 8 & 15) * 0x110000 + (v >> 4 & 15) * 0x1100 + (v & 15) * 0x11), 6 => Some(v), 8 => Some(v >> 8), _ => None } }
/// El título, en una línea y sin la coletilla («Ámbar — Carta náutica» → «Ámbar»)
fn arregla_titulo(s: &str) -> String {
    let t: Vec<String> = entidades(s).split_whitespace().map(|p| p.to_string()).collect(); let t = t.join(" "); let mut o = t.as_str(); for c in [" — ", " – ", " | ", " · ", " - ", ": "] { if let Some(i) = o.find(c) && o[..i].trim().chars().count() >= 3 { o = o[..i].trim(); } }
    let o: String = o.trim_matches(|c: char| !c.is_alphanumeric() && !"()¡!¿?".contains(c)).chars().filter(|c| !c.is_control()).collect(); let mut r = String::new(); for c in o.chars() { if r.len() + c.len_utf8() > 40 { break; } r.push(c); } r.trim().to_string()
}
/// Mira el HTML entero
pub fn analiza(s: &str) -> Analisis {
    let mut a = Analisis::default(); let mut r = s; let mut mejor = 0; let mut guiones = String::new();
    while let Some(i) = r.find('<') { r = &r[i + 1..]; if r.starts_with("!--") { r = r.find("-->").map_or("", |f| &r[f + 3..]); continue; }
        let n: String = r.chars().take_while(|c| c.is_ascii_alphanumeric()).take(12).collect::<String>().to_ascii_lowercase(); if n.is_empty() { continue; } r = &r[n.len()..]; let (v, f) = atributos(r); r = &r[f..]; let at = |k: &str| v.iter().find(|x| x.0 == k).map(|x| x.1.as_str());
        if let Some(e) = at("style") && e.contains("url(") { mira_css(e, None, &mut a); }
        match n.as_str() {
            "script" => { let fin = busca(r, "</script").unwrap_or(r.len()); let (c, tipo) = (&r[..fin], at("type").unwrap_or("")); r = &r[fin..]; if let Some(u) = at("src") { apunta(u, None, &mut a, true); } else if tipo.eq_ignore_ascii_case("importmap") { for t in c.split('"') { if es_red(t) && !t.ends_with('/') { apunta(t, None, &mut a, true); } else if t.starts_with("./") { apunta(t, None, &mut a, true); } } }
                else if !tipo.contains("json") { mira_js(c, None, &mut a); guiones.push_str(c); guiones.push('\n'); } }
            "style" => { let fin = busca(r, "</style").unwrap_or(r.len()); mira_css(&r[..fin], None, &mut a); r = &r[fin..]; }
            "title" => { let fin = busca(r, "</title").unwrap_or(0); if a.titulo.is_empty() { a.titulo = arregla_titulo(&r[..fin]); } r = &r[fin..]; }
            "textarea" => { let fin = busca(r, "</textarea").unwrap_or(0); r = &r[fin..]; }
            "meta" => if at("name").is_some_and(|n| n.eq_ignore_ascii_case("theme-color")) && a.color.is_none() { a.color = at("content").and_then(color); }
            "link" => { let rel = at("rel").unwrap_or("").to_ascii_lowercase(); let u = at("href").unwrap_or(""); let es = |q: &str| rel.split_whitespace().any(|x| x == q); if es("stylesheet") || es("modulepreload") { apunta(u, None, &mut a, true); }
                else if es("icon") || es("apple-touch-icon") { let p = if es_red(u) || u.is_empty() { 0 } else if u.contains("svg") { 4 } else if es("apple-touch-icon") { 3 } else if u.contains("png") { 2 } else { 1 }; if p > mejor { mejor = p; a.icono = u.to_string(); } if p > 0 { apunta(u, None, &mut a, false); } } }
            "img" | "source" | "audio" | "video" | "input" | "image" | "embed" | "object" => { for k in ["src", "poster", "href", "data"] { if let Some(u) = at(k) && !u.starts_with("data:") && !es_red(u) { apunta(u, None, &mut a, false); } } if (n == "video" || n == "source") && at("src").is_some_and(|u| matches!(extension(u).as_str(), "mp4" | "webm" | "mov")) { a.falta |= falta::VIDEO; } }
            _ => {} } }
    let g = guiones.as_str(); let hay = |v: &[&str]| v.iter().any(|p| g.contains(p));
    if hay(&["fetch(", "XMLHttpRequest", "new WebSocket", "new EventSource", "sendBeacon"]) && (g.contains("http") || g.contains("ws:") || g.contains("wss:")) { a.pide |= pide::RED; }
    if hay(&["getUserMedia"]) { if g.contains("video:") || g.contains("video :") || g.contains("video,") || g.contains("\"video\"") { a.pide |= pide::CAMARA; } if g.contains("audio:") && !(g.contains("audio:false") || g.contains("audio: false")) || g.contains("audio: true") || g.contains("audio:true") { a.pide |= pide::MICRO; } }
    if hay(&["geolocation."]) { a.pide |= pide::POSICION; } if hay(&["navigator.serial", "serial.requestPort"]) { a.pide |= pide::SERIE; } if hay(&["Notification.requestPermission", "new Notification("]) { a.pide |= pide::AVISOS; }
    if hay(&["'webgl", "\"webgl", "`webgl", "WebGLRenderer", "'experimental-webgl"]) { a.falta |= falta::WEBGL; } if hay(&["navigator.gpu"]) { a.falta |= falta::WEBGPU; } if hay(&["speechSynthesis"]) { a.falta |= falta::VOZ; } if hay(&["SpeechRecognition"]) { a.falta |= falta::DICTADO; } if hay(&["WebAssembly."]) { a.falta |= falta::WASM; }
    if hay(&["navigator.bluetooth"]) { a.falta |= falta::BLUETOOTH; } if hay(&["navigator.usb"]) { a.falta |= falta::USB; } if hay(&["RTCPeerConnection", "new Peer("]) { a.falta |= falta::LLAMADAS; } if hay(&["requestMIDIAccess"]) { a.falta |= falta::MIDI; } a
}
/// Mira una librería ya bajada (o un archivo de la carpeta, con `base` vacía): qué más hay que traer
pub fn dentro(s: &str, css: bool, base: &str) -> Analisis { let mut a = Analisis::default(); let b = (!base.is_empty()).then_some(base); if css { mira_css(s, b, &mut a) } else if b.is_none() || s.contains("import") || s.contains("export") { mira_js(s, b, &mut a); if b.is_some() { a.fuera.retain(|u| !u.ends_with(".css") || s.len() < 4000); } } a }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test] fn direcciones() {
        assert_eq!(une("https://a.b/c/d.css", "../f/x.ttf"), "https://a.b/f/x.ttf"); assert_eq!(une("https://a.b/c/d.css?v=1", "x.ttf?y#z"), "https://a.b/c/x.ttf?y#z"); assert_eq!(une("https://a.b", "x.js"), "https://a.b/x.js"); assert_eq!(une("https://a.b/c", "//d.e/f"), "https://d.e/f");
        assert_eq!(une("https://a.b/c/d", "/e/./g"), "https://a.b/e/g"); assert_eq!(une("https://a.b/c/d", "https://z/"), "https://z/"); assert_eq!(une("https://a.b/c/d/e", "../../../.."), "https://a.b/"); assert_eq!(extension("https://a.b/c/d.MIN.js?x=1.2"), "js"); assert_eq!(extension("https://cdn.tailwindcss.com"), ""); assert_eq!(extension("a/b.c/d"), "");
    }
    #[test] fn una_app() {
        let a = analiza(r##"<!doctype html><html><head><title>Ámbar &mdash; Carta náutica</title><meta name="theme-color" content="#0aF"><link rel="icon" href="data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg'><text>x</text></svg>">
<link href="https://fonts.googleapis.com/css2?family=Inter:wght@400&amp;display=swap" rel="stylesheet"><link rel="preconnect" href="https://fonts.gstatic.com"><!-- <script src="https://no.va/x.js"></script> -->
<script src="https://cdn.jsdelivr.net/npm/leaflet@1.9.4/dist/leaflet.min.js"></script><script src=lib/uno.js></script><style>@import url('https://a.b/x.css'); @import "otra.css"; .a{background:url(fotos/mi%20foto.png)} .b{background:url("data:image/png;base64,AAAA")}</style></head>
<body style="background:url('fondo.jpg')"><img src="logo.svg?v=2"><a href="https://ejemplo.es/pagina.html">x</a><script type="module">import x from "https://esm.sh/react@18"; import('./mod.mjs'); const a = "datos.json", b = 'https://api.sitio.es/v1/cosas'; fetch(b); const W = "https://cdnjs.cloudflare.com/ajax/libs/pdf.js/3.11.174/pdf.worker.min.js", P = 'https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@0.10.14/wasm';
navigator.geolocation.getCurrentPosition(f); navigator.mediaDevices.getUserMedia({ audio: true, video: { width: 1 } }); c.getContext("webgl2"); const h = `<script src="${u}/z.js">`; "*.png,*.jpg"</script></body></html>"##);
        assert_eq!(a.titulo, "Ámbar"); assert_eq!(a.color, Some(0x00AAFF)); assert!(a.icono.starts_with("data:image/svg+xml,<svg")); assert_eq!(a.pide, pide::RED | pide::CAMARA | pide::MICRO | pide::POSICION); assert_eq!(a.falta, falta::WEBGL);
        assert_eq!(a.fuera, ["https://fonts.googleapis.com/css2?family=Inter:wght@400&display=swap", "https://cdn.jsdelivr.net/npm/leaflet@1.9.4/dist/leaflet.min.js", "https://a.b/x.css", "https://esm.sh/react@18", "https://cdnjs.cloudflare.com/ajax/libs/pdf.js/3.11.174/pdf.worker.min.js"]);
        assert_eq!(a.cerca, ["lib/uno.js", "fotos/mi foto.png", "otra.css", "fondo.jpg", "logo.svg", "mod.mjs", "datos.json"]);
    }
    #[test] fn librerias() {
        let c = dentro("@font-face{src:url(../webfonts/fa.woff2) format('woff2'),url(../webfonts/fa.ttf) format('truetype')} @import '/base.css';", true, "https://c.d/fa/css/all.min.css"); assert_eq!(c.fuera, ["https://c.d/fa/webfonts/fa.ttf", "https://c.d/base.css"]);
        let m = dentro(r#"/* esm.sh */ import "/react@18.3.1/es2022/react.mjs"; export * from "/react@18.3.1/es2022/react.mjs"; export{default}from"./b.mjs"; var t="nada.png""#, false, "https://esm.sh/react@18"); assert_eq!(m.fuera, ["https://esm.sh/react@18.3.1/es2022/react.mjs", "https://esm.sh/b.mjs"]);
        assert!(dentro("var a='x.js'; load('https://z.z/y.js')", false, "https://c.d/umd.js").fuera.is_empty());
    }
    #[test] fn raros() { for s in ["", "<", "<script", "<script>", "<title>", "<a b='", "<style>url(", "<script>'https://", "<link rel=icon href=>", "<ñ", "<script>\"ñ.png\"</script>", "<meta name=theme-color content=#zzz>"] { analiza(s); } assert_eq!(arregla_titulo("  🎯 Tiro\n al  blanco | v2 "), "Tiro al blanco"); assert_eq!(arregla_titulo("A - B"), "A - B"); assert_eq!(entidades("a &x; & &#241;"), "a &x; & ñ"); }
}
