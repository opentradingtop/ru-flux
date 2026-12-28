//! Las páginas propias (`flamboyan:inicio`, `flamboyan:historial`...). Son HTML corriente que pinta el mismo Corola, sin red. Lo que se puede hacer en
//! ellas son enlaces a `flamboyan:algo`, que atiende la ventana y solo si salen de una página propia (`ordenes.rs`).
use super::descargas::{Bajada, Estado};
use super::pinta::color_de;
use super::t;
use alloc::format;
use alloc::string::{String, ToString};
use ru_navega::ajustes::Ajustes;
use ru_navega::barra::BUSCADORES;
use ru_navega::direccion::{codifica, legible, parte};
use ru_navega::historia::Historia;
use ru_navega::marcadores::Marcadores;
use ru_navega::escapa;
use ru_programa::*;

const CSS: &str = "*{box-sizing:border-box}:root{color-scheme:light dark;--f:#fff7ed;--c:#fff;--t:#292524;--g:#78716c;--l:#fed7aa;--a:#ea580c;--s:#ffedd5}
@media(prefers-color-scheme:dark){:root{--f:#1c1310;--c:#2a1c17;--t:#fef3e7;--g:#c4a898;--l:#57301f;--a:#fb923c;--s:#3b2419}}
body{margin:0;background:var(--f);color:var(--t);font:15px/1.5 sans-serif;min-height:100vh}a{color:var(--a);text-decoration:none}a:hover{text-decoration:underline}
.cab{background:linear-gradient(100deg,#c81e1e,#f4511e 55%,#ffb300);color:#fff;padding:22px 28px}.cab h1{margin:0;font-size:26px}.cab p{margin:4px 0 0;opacity:.92}
main{max-width:860px;margin:0 auto;padding:20px 24px 50px}h2{font-size:17px;margin:26px 0 8px;color:var(--a)}
.f{display:flex;align-items:center;gap:12px;background:var(--c);border:1px solid var(--l);border-radius:12px;padding:9px 14px;margin:6px 0}.f .n{flex:1;min-width:0}.f .n a{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:var(--t);font-weight:bold}.f .n small{display:block;color:var(--g);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.f time{color:var(--g);font-size:13px}
.l{width:34px;height:34px;border-radius:10px;color:#fff;font-weight:bold;font-size:17px;display:flex;align-items:center;justify-content:center;flex:none}
.x{color:var(--g);font-size:19px;padding:0 6px;border-radius:8px}.x:hover{background:#dc2626;color:#fff;text-decoration:none}
.b{display:inline-block;background:var(--a);color:#fff;border:0;border-radius:10px;padding:9px 17px;font:bold 14px sans-serif;margin:4px 8px 4px 0;cursor:pointer}.b:hover{filter:brightness(1.1);text-decoration:none}.b.s{background:var(--s);color:var(--a)}
input[type=text],select{font:15px sans-serif;padding:9px 13px;border:2px solid var(--l);border-radius:10px;background:var(--c);color:var(--t);max-width:100%}input[type=text]:focus{outline:0;border-color:var(--a)}
.nada{color:var(--g);text-align:center;padding:50px 0}";

fn hoja(titulo: &str, sub: &str, cuerpo: &str) -> String { format!("<!doctype html><meta charset=utf-8><title>{0}</title><style>{CSS}</style><div class=cab><h1>{0}</h1><p>{1}</p></div><main>{cuerpo}</main>", escapa(titulo), sub) }
fn letra(host: &str) -> String { host.strip_prefix("www.").unwrap_or(host).chars().next().unwrap_or('?').to_uppercase().collect() }
fn cuadrito(host: &str) -> String { format!("<div class=l style=\"background:#{:06x}\">{}</div>", color_de(host.strip_prefix("www.").unwrap_or(host)), escapa(&letra(host))) }
fn host(u: &str) -> String { parte(u).map_or(String::new(), |d| d.host) }

/// El árbol: copa de fuego, tronco y pétalos en el suelo.
const ARBOL: &str = "<svg width=230 height=150 viewBox=\"0 0 230 150\"><ellipse cx=115 cy=138 rx=88 ry=8 fill=\"#7f1d1d\" opacity=\".35\"/><path d=\"M108 138c5-26 4-40-14-62l5-3c9 10 13 16 15 24 2-13 1-22-2-32h7c1 10 2 19 0 30 5-9 12-15 23-22l3 4c-19 14-24 32-22 61z\" fill=\"#5b2c16\"/>\
<g fill=\"#c81e1e\"><ellipse cx=60 cy=62 rx=45 ry=21 /><ellipse cx=168 cy=60 rx=47 ry=21 /><ellipse cx=115 cy=42 rx=62 ry=30 /></g><g fill=\"#f4511e\"><ellipse cx=74 cy=50 rx=38 ry=16 /><ellipse cx=152 cy=47 rx=40 ry=17 /><ellipse cx=112 cy=30 rx=44 ry=18 /></g><g fill=\"#ffb300\"><circle cx=50 cy=55 r=4 /><circle cx=82 cy=38 r=5 /><circle cx=112 cy=22 r=4 /><circle cx=136 cy=36 r=5 /><circle cx=170 cy=46 r=4 /><circle cx=190 cy=60 r=3 /><circle cx=100 cy=52 r=4 /><circle cx=152 cy=60 r=3 /><circle cx=66 cy=70 r=3 /></g>\
<g fill=\"#ef4444\"><circle cx=50 cy=134 r=3 /><circle cx=78 cy=139 r=2 /><circle cx=150 cy=136 r=3 /><circle cx=176 cy=140 r=2 /><circle cx=130 cy=141 r=2 /></g></svg>";

pub fn inicio(h: &Historia, m: &Marcadores, ahora: u64, privada: bool, buscador: usize, perdidas: usize) -> String {
    let caja = format!("<form action=\"flamboyan:ir\"><input type=text name=q autocomplete=off placeholder=\"{}\"></form>", escapa(&t(c"Busca con % o escribe una dirección").replace('%', BUSCADORES[buscador].nombre)));
    let estilo = "body{background:linear-gradient(160deg,FONDO);display:flex;flex-direction:column;align-items:center;padding:4vh 20px}h1{color:#fff;font-size:42px;margin:2px 0 16px;letter-spacing:1px}form{width:100%;max-width:620px}form input[type=text]{width:100%;font-size:18px;padding:15px 24px;border-radius:30px;border:0;box-shadow:0 8px 30px #0005}
.t{display:grid;grid-template-columns:repeat(auto-fit,112px);gap:12px;justify-content:center;width:100%;max-width:780px;margin-top:30px}.t a{background:#ffffff26;border-radius:16px;padding:14px 6px 10px;text-align:center;color:#fff}.t a:hover{background:#ffffff4d;text-decoration:none}.t .l{width:48px;height:48px;font-size:24px;border-radius:14px;margin:0 auto 7px}.t span{display:block;font-size:13px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.p{color:#fff;max-width:620px;background:#0003;border-radius:16px;padding:14px 20px;margin-top:26px}.p b{display:block;font-size:17px}.r{color:#fff;margin-top:22px;background:#0003;padding:9px 18px;border-radius:20px}";
    let mut o = format!("<!doctype html><meta charset=utf-8><title>{}</title><style>{CSS}{}</style>", escapa(if privada { t(c"Pestaña privada") } else { t(c"Nueva pestaña") }), estilo.replace("FONDO", if privada { "#2e0a52,#6d28d9 60%,#db2777" } else { "#a11212,#f4511e 55%,#ffb300" }));
    o.push_str(ARBOL);
    o.push_str(&format!("<h1>Flamboyán</h1>{caja}"));
    if privada {
        o.push_str(&format!("<div class=p><b>{}</b>{}</div>", t(c"Estás en privado"), t(c"Al cerrar las pestañas privadas se borran sus cookies y sus datos, y no se apunta nada en el historial. Quien lleva tu conexión y las páginas que visitas sí pueden verte.")));
        return o;
    }
    o.push_str("<div class=t>");
    let mut n = 0;
    for v in h.mejores(ahora, 12) { let k = host(&v.url); o.push_str(&format!("<a href=\"{}\" title=\"{}\">{}<span>{}</span></a>", escapa(&v.url), escapa(&v.titulo), cuadrito(&k), escapa(k.strip_prefix("www.").unwrap_or(&k)))); n += 1; }
    for v in m.v.iter().filter(|x| !h.v.iter().any(|v| v.url == x.url)).take(12usize.saturating_sub(n)) { o.push_str(&format!("<a href=\"{}\">{}<span>{}</span></a>", escapa(&v.url), cuadrito(&host(&v.url)), escapa(&v.titulo))); n += 1; }
    if n == 0 { for (u, k) in [("https://es.wikipedia.org/", "Wikipedia"), ("https://www.gutenberg.org/", "Gutenberg"), ("https://archive.org/", "Archive"), ("https://news.ycombinator.com/", "Hacker News"), ("https://github.com/", "GitHub")] { let u = if k == "Wikipedia" { format!("https://{}.wikipedia.org/", ["es", "en", "de"][idioma()]) } else { u.to_string() }; o.push_str(&format!("<a href=\"{u}\">{}<span>{k}</span></a>", cuadrito(k))); } }
    o.push_str("</div>");
    if perdidas > 0 { o.push_str(&format!("<a class=r href=\"flamboyan:recupera\">{} ({perdidas})</a>", t(c"Recuperar las pestañas de la última vez"))); }
    o
}
fn dia(s: u64, ahora: u64) -> String {
    let (d, h) = (s / 86400, ahora / 86400);
    if d == h { return t(c"Hoy").into(); }
    if d + 1 == h { return t(c"Ayer").into(); }
    let [a, m, x, ..] = de_segundos(s);
    match idioma() { 1 => format!("{a}-{m:02}-{x:02}"), 2 => format!("{x}.{m}.{a}"), _ => format!("{x}/{m}/{a}") }
}
fn buscador(accion: &str, q: &str) -> String { format!("<form action=\"flamboyan:{accion}\"><input type=text name=q value=\"{}\" placeholder=\"{}\" style=\"width:340px\"> <button class=b>{}</button></form>", escapa(q), escapa(t(c"Buscar aquí")), t(c"Buscar")) }
pub fn historial(h: &Historia, q: &str, ahora: u64) -> String {
    let mut o = buscador("historial", q);
    o.push_str(&format!("<p><a class=\"b s\" href=\"flamboyan:olvida-hora\">{}</a><a class=\"b s\" href=\"flamboyan:olvida-hoy\">{}</a><a class=\"b s\" href=\"flamboyan:olvida-todo\">{}</a></p>", t(c"Borrar la última hora"), t(c"Borrar lo de hoy"), t(c"Borrar todo")));
    let mut antes = String::new();
    let mut v: alloc::vec::Vec<_> = if q.trim().is_empty() { h.v.iter().take(400).collect() } else { h.busca(q, ahora, 400) };
    v.sort_by_key(|x| core::cmp::Reverse(x.ultima));
    if v.is_empty() { o.push_str(&format!("<div class=nada>{}</div>", t(c"No hay nada apuntado."))); }
    for x in v {
        let d = dia(x.ultima, ahora);
        if d != antes { o.push_str(&format!("<h2>{d}</h2>")); antes = d; }
        let (k, u) = (host(&x.url), escapa(&x.url));
        o.push_str(&format!("<div class=f>{}<div class=n><a href=\"{u}\">{}</a><small>{}</small></div><time>{:02}:{:02}</time><a class=x title=\"{}\" href=\"flamboyan:olvida?u={}&amp;q={}\">×</a></div>", cuadrito(&k), escapa(if x.titulo.is_empty() { &x.url } else { &x.titulo }), escapa(&legible(&x.url)), x.ultima / 3600 % 24, x.ultima / 60 % 60, escapa(t(c"Quitar")), codifica(&x.url), codifica(q)));
    }
    hoja(t(c"Historial"), t(c"Por dónde has pasado. Solo está en este equipo."), &o)
}
pub fn marcadores(m: &Marcadores, q: &str) -> String {
    let mut o = buscador("marcadores", q);
    o.push_str(&format!("<p><a class=\"b s\" href=\"flamboyan:importa\">{}</a><a class=\"b s\" href=\"flamboyan:exporta\">{}</a></p>", t(c"Traer de otro navegador"), t(c"Guardar en un archivo")));
    let v: alloc::vec::Vec<_> = if q.trim().is_empty() { m.v.iter().collect() } else { m.busca(q, 2000) };
    if v.is_empty() { o.push_str(&format!("<div class=nada>{}</div>", t(c"No hay marcadores. Se ponen con la estrella de la barra o con Ctrl+D."))); }
    for x in v {
        let (u, color) = (codifica(&x.url), if x.barra { "var(--a)" } else { "var(--g)" });
        o.push_str(&format!("<div class=f>{}<div class=n><a href=\"{}\">{}</a><small>{}</small></div><a class=\"b s\" href=\"flamboyan:a-la-barra?u={u}\" style=\"color:{color}\">{}</a><a class=x title=\"{}\" href=\"flamboyan:quita?u={u}\">×</a></div>", cuadrito(&host(&x.url)), escapa(&x.url), escapa(&x.titulo), escapa(&legible(&x.url)), if x.barra { t(c"En la barra") } else { t(c"Poner en la barra") }, escapa(t(c"Quitar"))));
    }
    hoja(t(c"Marcadores"), t(c"Los sitios que quieres tener a mano."), &o)
}
fn medida(b: &Bajada, ahora: u64) -> String {
    match &b.estado {
        Estado::Bien => format!("{}", tamano(b.hecho)),
        Estado::Parada => t(c"Parada").into(),
        Estado::Espera => t(c"Esperando su turno").into(),
        Estado::Mal(m) => format!("{}: {}", t(c"No se ha podido"), escapa(&porque_baja(m))),
        Estado::Va => { let s = (ahora.saturating_sub(b.nace) / 1000).max(1); let r = b.hecho / s; if b.total > 0 { format!("{} / {} · {}/s", tamano(b.hecho), tamano(b.total), tamano(r)) } else { format!("{} · {}/s", tamano(b.hecho), tamano(r)) } }
    }
}
pub fn porque_baja(m: &str) -> String {
    match m { "disco" => t(c"no se puede escribir en el disco").into(), "redir" => t(c"la dirección da vueltas sin llegar").into(), "casa" => t(c"apunta a un aparato de tu red").into(), "url" => t(c"la dirección no vale").into(), _ => m.into() }
}
pub fn descargas(v: &[Bajada], ahora: u64) -> String {
    let mut o = format!("<p><a class=\"b s\" href=\"flamboyan:carpeta\">{}</a><a class=\"b s\" href=\"flamboyan:limpia-bajadas\">{}</a></p>", t(c"Abrir la carpeta"), t(c"Vaciar la lista"));
    if v.is_empty() { o.push_str(&format!("<div class=nada>{}</div>", t(c"No has descargado nada."))); }
    let mut va = false;
    for b in v {
        va |= matches!(b.estado, Estado::Va | Estado::Espera);
        let ext = b.nombre.rsplit_once('.').map_or("", |x| x.1);
        let barra = if b.estado == Estado::Va && b.total > 0 { format!("<div style=\"height:6px;border-radius:3px;background:var(--s);margin-top:5px\"><div style=\"height:6px;border-radius:3px;background:linear-gradient(90deg,#c81e1e,#ffb300);width:{}%\"></div></div>", b.hecho * 100 / b.total.max(1)) } else { String::new() };
        let boton = match b.estado { Estado::Bien => format!("<a class=\"b s\" href=\"flamboyan:abre-bajada?i={}\">{}</a>", b.id, t(c"Abrir")), Estado::Va | Estado::Espera => format!("<a class=\"b s\" href=\"flamboyan:para-bajada?i={}\">{}</a>", b.id, t(c"Parar")), _ if !b.url.is_empty() => format!("<a class=\"b s\" href=\"flamboyan:otra-bajada?i={}\">{}</a>", b.id, t(c"Otra vez")), _ => String::new() };
        o.push_str(&format!("<div class=f><div class=l style=\"background:#{:06x};font-size:11px\">{}</div><div class=n><a>{}</a><small>{} · {}</small>{barra}</div>{boton}</div>", color_de(ext), escapa(&ext.chars().take(4).collect::<String>().to_uppercase()), escapa(&b.nombre), medida(b, ahora), escapa(&host(&b.url))));
    }
    if va { o.push_str("<meta http-equiv=refresh content=1>"); }
    hoja(t(c"Descargas"), t(c"Se guardan en Documentos, en la carpeta Descargas."), &o)
}
pub fn ajustes(a: &Ajustes) -> String {
    let mut o = String::from("<style>label{display:flex;gap:14px;align-items:center;background:var(--c);border:1px solid var(--l);border-radius:12px;padding:12px 16px;margin:7px 0;color:var(--t)}label:hover{text-decoration:none;border-color:var(--a)}label div{flex:1}label small{display:block;color:var(--g)}.i{width:46px;height:26px;border-radius:13px;background:#a8a29e;flex:none;padding:3px}.i i{display:block;width:20px;height:20px;border-radius:10px;background:#fff}.i.s{background:#16a34a}.i.s i{margin-left:20px}</style>");
    let mut si = |k: &str, v: bool, n: &str, d: &str| { o.push_str(&format!("<a href=\"flamboyan:ajusta?k={k}&amp;v={}\"><label><div>{n}<small>{d}</small></div><span class=\"i {}\"><i></i></span></label></a>", !v as u8, if v { "s" } else { "" })); };
    si("rastreo", a.rastreo, t(c"Bloquear a los rastreadores"), t(c"No se le pide nada a las empresas que te siguen de una página a otra."));
    si("terceros", a.terceros, t(c"Sin cookies de terceros"), t(c"Lo que sale dentro de una página y es de otro sitio no puede guardar nada para reconocerte."));
    si("guiones", a.guiones, t(c"JavaScript"), t(c"Sin él las páginas van más deprisa, pero muchas no funcionan. Se puede quitar solo en un sitio, en el panel del escudo."));
    si("historial", a.historial, t(c"Apuntar el historial"), t(c"Las pestañas privadas no se apuntan nunca."));
    si("limpia", a.limpia, t(c"Olvidar los sitios al cerrar"), t(c"Al cerrar Flamboyán se borran las cookies y los datos de las páginas. Habrá que volver a entrar en cada cuenta."));
    si("restaura", a.restaura, t(c"Seguir donde lo dejé"), t(c"Al abrir Flamboyán vuelven las pestañas de la última vez."));
    si("barra", a.barra, t(c"Barra de marcadores"), t(c"Debajo de la dirección."));
    o.push_str(&format!("<h2>{}</h2><p>", t(c"Buscador")));
    for (i, b) in BUSCADORES.iter().enumerate() { o.push_str(&format!("<a class=\"b {}\" href=\"flamboyan:ajusta?k=buscador&amp;v={1}\">{1} <small>{2}</small></a>", if i == a.buscador { "" } else { "s" }, b.nombre, b.clave)); }
    o.push_str(&format!("</p><p style=\"color:var(--g)\">{}</p>", t(c"Con la clave delante se busca una vez en otro: «@w flamboyán» busca en Wikipedia.")));
    o.push_str(&format!("<h2>{}</h2><form action=\"flamboyan:ajusta\"><input type=hidden name=k value=inicio><input type=text name=v value=\"{}\" placeholder=\"{}\" style=\"width:420px\"> <button class=b>{}</button></form>", t(c"Página de la casa"), escapa(&a.inicio), escapa(t(c"Vacío: la de Flamboyán")), t(c"Guardar")));
    o.push_str(&format!("<h2>{}</h2><p><a class=b style=\"background:#dc2626\" href=\"flamboyan:olvida-sitios\">{}</a><a class=\"b s\" href=\"flamboyan:olvida-permisos\">{}</a></p><p style=\"margin-top:26px\"><a href=\"flamboyan:acerca\">{}</a></p>", t(c"Datos guardados"), t(c"Borrar las cookies y los datos de todos los sitios"), t(c"Olvidar permisos, zooms y excepciones"), t(c"Acerca de Flamboyán")));
    hoja(t(c"Ajustes"), t(c"Se guardan al tocarlos."), &o)
}
pub fn acerca() -> String {
    let c = format!("<div style=\"text-align:center\">{ARBOL}</div><p>{}</p><p>{}</p><p>{}</p><h2>{}</h2><p>{}</p>",
        t(c"Flamboyán es el navegador de Ru Flux. El motor que pinta las páginas (Corola) y el JavaScript (Colibrí) están escritos para este sistema: no llevan código de ningún otro navegador."),
        t(c"La forma de trabajar se inspira en Firefox: pestañas, una barra que busca y recuerda, protección contra el rastreo de fábrica, permisos sitio a sitio, vista de lectura y ventanas privadas. No es Firefox ni tiene que ver con Mozilla."),
        t(c"Cada página corre en un programa aparte y encerrado: aunque tuviera un fallo, no llega a tus archivos ni a las demás pestañas."),
        t(c"Lo que no hace"), t(c"No tiene WebGL, WebAssembly ni vídeo MP4 o WebM, y las webs muy grandes pueden verse mal o ir despacio. Para esas, en el menú está «Abrir en Firefox», si lo tienes instalado."));
    hoja(t(c"Acerca de Flamboyán"), env!("RU_VERSION"), &c)
}
/// No se ha podido abrir. `n`: el número de `z_http_ex`, o el de HTTP.
pub fn error(url: &str, n: i32, por: &str) -> String {
    let (k, u) = (escapa(&host(url)), codifica(url));
    let reintenta = format!("<a class=b href=\"flamboyan:reintenta\">{}</a>", t(c"Probar otra vez"));
    let (tit, texto, botones) = match (n, por) {
        (-1003..=-1001, _) => (t(c"La conexión no es de fiar"), t(c"El certificado de % no vale: puede haber caducado, ser de otro sitio o que alguien se haya puesto en medio para leer lo que escribes. Lo prudente es no seguir."), format!("{reintenta}<a class=\"b s\" href=\"flamboyan:acepta?u={u}\">{}</a>", t(c"Entrar de todas formas"))),
        (_, "rastreador") => (t(c"Es un rastreador"), t(c"% está en la lista de los que siguen a la gente de una página a otra."), format!("<a class=\"b s\" href=\"flamboyan:sin-escudo?u={u}\">{}</a>", t(c"Entrar de todas formas"))),
        (_, "casa") => (t(c"Parado por seguridad"), t(c"Una página de Internet ha querido entrar en %, que está en tu red. Si eras tú, escribe la dirección en la barra."), String::new()),
        (_, "puerto") => (t(c"Ese puerto no es de páginas"), t(c"La dirección de % lleva a un puerto que usan otros servicios."), String::new()),
        (_, "direccion" | "interna") => (t(c"La dirección no vale"), t(c"Mira si está bien escrita."), String::new()),
        (_, "redireccion") => (t(c"Da vueltas sin llegar"), t(c"% manda de una dirección a otra sin acabar nunca. A veces se arregla borrando sus cookies, en el panel del escudo."), reintenta),
        (_, "memoria" | "larga") => (t(c"Es demasiado grande"), t(c"La página de % no cabe."), reintenta),
        (n, "http") => (t(c"El servidor ha dicho que no"), t(c"% ha contestado con un error y sin ninguna página."), format!("{reintenta}<p style=\"color:var(--g)\">HTTP {n}</p>")),
        _ => (t(c"No se puede abrir"), t(c"% no contesta. Mira si la dirección está bien escrita y si hay conexión."), format!("{reintenta}<p style=\"color:var(--g)\">{} ({n})</p>", escapa(por))),
    };
    hoja(tit, &escapa(&legible(url)), &format!("<p style=\"font-size:17px\">{}</p><p style=\"margin-top:22px\">{botones}</p>", texto.replace('%', &format!("<b>{k}</b>"))))
}
pub fn se_ha_parado(url: &str) -> String { hoja(t(c"La página se ha parado"), &escapa(&legible(url)), &format!("<p style=\"font-size:17px\">{}</p><p><a class=b href=\"flamboyan:reintenta\">{}</a></p>", t(c"Algo ha fallado al pintarla. Las demás pestañas siguen bien."), t(c"Probar otra vez"))) }
/// La vista de lectura. El texto viene de la página, así que esto no es una página propia: va sin guiones y sin origen.
pub fn lectura(titulo: &str, autor: &str, url: &str, html: &str) -> String {
    let palabras = html.split_whitespace().count();
    format!("<!doctype html><meta charset=utf-8><title>{0}</title><style>:root{{color-scheme:light dark}}body{{margin:0;background:#fffaf3;color:#292017;font:19px/1.7 serif}}article{{max-width:680px;margin:0 auto;padding:44px 24px 90px}}h1{{font:bold 34px/1.25 sans-serif;margin:8px 0 6px}}.q{{color:#9a6b4f;font:14px sans-serif;border-bottom:3px solid #f4511e;padding-bottom:16px;margin-bottom:26px}}img{{max-width:100%;height:auto;border-radius:10px}}pre{{overflow:auto;background:#f5e9da;padding:14px;border-radius:10px;font-size:15px}}a{{color:#c2410c}}h2,h3,h4{{font-family:sans-serif;line-height:1.3}}blockquote{{border-left:4px solid #ffb300;margin-left:0;padding-left:18px}}table{{border-collapse:collapse}}td,th{{border:1px solid #d6b89f;padding:5px 9px}}@media(prefers-color-scheme:dark){{body{{background:#1b1410;color:#f3e6d8}}pre{{background:#2c211a}}a{{color:#fb923c}}}}</style><article><div class=q><h1>{0}</h1>{1}{2} · {3} min</div>{html}</article>",
        escapa(titulo), escapa(autor), if autor.is_empty() { escapa(&host(url)) } else { format!(" · {}", escapa(&host(url))) }, (palabras / 220).max(1))
}
