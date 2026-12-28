//! Flamboyán, el navegador de Ru Flux. Este programa es la ventana: las pestañas, la dirección, los marcadores, las descargas y los permisos. Las páginas
//! las pinta Corola, cada una en un programa aparte y encerrado (`kernel/jaula.c`, `user/corola/pagina.c`): lo que digan aquí no se cree sin mirarlo.
//! La forma de trabajar se inspira en Firefox; el código es todo de aquí. Está contado en `docs/FLAMBOYAN.md`.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::ffi::CString;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use ru_navega::ajustes::{otro_zoom, Ajustes, Sitios};
use ru_navega::barra::{busqueda, entiende, Escrito};
use ru_navega::direccion::parte;
use ru_navega::historia::Historia;
use ru_navega::marcadores::Marcadores;
use ru_navega::recorrido::Salto;
use ru_navega::sesion::{self, Guardada};
use ru_programa::archivos::*;
use ru_programa::dentro::*;
use ru_programa::*;
#[path = "flamboyan/descargas.rs"]
mod descargas;
#[path = "flamboyan/internas.rs"]
mod internas;
#[path = "flamboyan/ordenes.rs"]
mod ordenes;
#[path = "flamboyan/pestana.rs"]
mod pestana;
#[path = "flamboyan/pinta.rs"]
mod pinta;
#[path = "flamboyan/teclas.rs"]
mod teclas;
#[path = "flamboyan/ventana.rs"]
mod ventana;
use pestana::*;
use pinta::Caja;

pub const DATOS: &str = "/sys/ZUNZUN/NAVEGA";
const LLAMA: &str = "/rd/tmp/FLAMBOYAN.VA";
const MOTOR: &str = "/rd/bin/corola";
fn t(s: &'static core::ffi::CStr) -> &'static str { trad_t(s) }
/// Al registro, para las pruebas. De las pestañas privadas no se escribe nada.
pub fn registra(s: &str) { if let Ok(s) = CString::new(format!("[prueba] flamboyan: {s}")) { anota(&s); } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Foco { Pagina, Barra, Busca, Cuadro }
#[derive(Clone, Copy, PartialEq)]
pub enum Panel { Nada, Escudo, Descargas }
/// Lo que hace cada cosa que se puede pulsar.
#[derive(Clone, PartialEq)]
pub enum Orden {
    Nada, Tab(usize), CierraTab(usize), NuevaTab, NuevaPrivada, Atras, Adelante, Recarga, Casa, Barra, Estrella, Escudo, Candado, Descargas, Menu, Marcador(usize), Sugerencia(usize), DelMenu(usize), Cuadro(bool), CampoCuadro, CampoBusca, Busca(i32), CierraBusca,
    Interna(&'static str), Reabre, Zoom(i32), Buscar, Imprime, Lectura, Completa, Sale, Abre(String), AbreFondo(String), AbrePrivada(String), Copia(String), Copiar, Cortar, Pegar, EligeTodo, GuardaImagen, CopiaImagen, Duplica(usize), Fija(usize), CierraOtras(usize), QuitaMarcador(String), Firefox, ProteccionSitio, GuionesSitio, DatosSitio, PermisosSitio, AbreBajada(u32), ParaBajada(u32), Avanza(i32), CompletaDireccion(String),
}
pub struct Menu { pub x: i32, pub y: i32, pub v: Vec<(String, &'static str, Orden)>, pub sobre: Option<usize> }
#[derive(Clone)]
pub struct Sugerencia { pub icono: pinta::Icono, pub texto: String, pub detalle: String, pub hace: Hace }
#[derive(Clone)]
pub enum Hace { Va(String), Pestana(u32) }
pub struct Nav {
    v: Ventana, p: Vec<Pestana>, a: usize, privada: Option<String>, arranque: u32, sig: u32, num: u32,
    barra: CampoLargo, foco: Foco, tocada: bool, sug: Vec<Sugerencia>, elegida: Option<usize>, busca: Option<CampoLargo>,
    h: Historia, m: Marcadores, aj: Ajustes, sitios: Sitios, excepciones: Vec<String>, cerradas: Vec<Guardada>, perdidas: Vec<Guardada>, sesion_dicha: String, guardado: u64,
    zonas: Vec<(Caja, Orden)>, sobre: Option<Caja>, menu: Option<Menu>, panel: Panel, dicho: Option<(u64, String)>, muriendo: Vec<(i32, String, u64)>,
    raton: (i32, i32), tira: bool, arrastra: Option<usize>, en_pagina: bool, gesto: u64, completa: bool, invitado: bool, nbaja: u32, vistas: usize, bajando: u64, cambia: bool, desfase: i64, zona: String, sale: bool,
}
impl Nav {
    fn di(&mut self, s: &str) { self.dicho = Some((ahora_ms() + 4000, s.into())); self.cambia = true; }
    fn cual(&self, id: u32) -> Option<usize> { self.p.iter().position(|p| p.id == id) }
    /// Dónde va la página, dentro de la ventana.
    pub fn area(&self) -> Caja { let y = if self.completa { 0 } else { self.techo() }; (0, y, self.v.ancho().max(1), (self.v.alto() - y - if self.busca.is_some() { ventana::BUSCA } else { 0 }).max(1)) }
    fn sin_busca(&mut self) { if self.busca.take().is_some() && self.a < self.p.len() { self.mide(self.a); } }
    fn techo(&self) -> i32 { ventana::TIRA + ventana::NAVE + if self.con_marcadores() { ventana::MARCAS } else { 0 } }
    fn con_marcadores(&self) -> bool { self.aj.barra && self.m.v.iter().any(|m| m.barra) }

    // -------------------------------------------------------------------------------------------- las pestañas
    fn pestana(&mut self, privada: bool, detras: bool) -> usize {
        self.sig += 1;
        let i = if detras && !self.p.is_empty() { self.a + 1 } else { self.p.len() };
        self.p.insert(i, Pestana { id: self.sig, privada, ..Pestana::default() });
        if i <= self.a && self.p.len() > 1 { self.a += 1; }
        self.cambia = true;
        i
    }
    /// Una pestaña nueva y a la vista, con la página de inicio.
    fn nueva(&mut self, privada: bool) { let i = self.pestana(privada, false); self.ve_a(i); self.abre(i, Pedido::a("flamboyan:inicio", GESTO), Modo::Nueva); self.a_la_barra(); }
    fn ve_a(&mut self, i: usize) {
        if i >= self.p.len() { return; }
        if i != self.a { self.manda_foco(false); if let Some(v) = self.p.get(self.a).and_then(|p| p.viva.as_ref()) { manda(v.win, &Evento::de(SALE)); } }
        self.a = i;
        self.menu = None;
        self.panel = Panel::Nada;
        self.tocada = false;
        self.sug.clear();
        self.sin_busca();
        self.foco = if self.p[i].cuadro.is_some() { Foco::Cuadro } else { Foco::Pagina };
        self.escribe_barra();
        if let Some(p) = self.p[i].abre_tarde.take() { self.abre(i, p, Modo::Recarga); }
        self.mide(i);
        self.manda_foco(true);
        self.titula();
        self.cambia = true;
    }
    fn cierra(&mut self, i: usize) {
        if i >= self.p.len() { return; }
        let mut p = self.p.remove(i);
        for q in [p.viva.take(), p.nueva.take()].into_iter().flatten() { self.acaba(q); }
        if !p.privada && !p.interna() { self.cerradas.push(Guardada { url: p.url.clone(), titulo: p.titulo.clone(), fija: false }); if self.cerradas.len() > 25 { self.cerradas.remove(0); } }
        if p.privada && !self.p.iter().any(|p| p.privada) { self.olvida_privado(); }
        if self.p.is_empty() { self.sale = true; return; }
        let a = if self.a > i || self.a >= self.p.len() { self.a - 1 } else { self.a };
        let cambia = i == self.a;
        self.a = a;
        if cambia { self.ve_a(a); }
        self.cambia = true;
    }
    /// Que el programa de esa página termine. Si no hace caso, se le para (`repasa`).
    fn acaba(&mut self, q: Pagina) { if q.win > 0 { manda(q.win, &Evento::de(CERRAR)); } self.muriendo.push((q.pid, q.clave, ahora_ms() + if q.win > 0 { 1500 } else { 0 })); }
    fn olvida_privado(&mut self) { if let Some(d) = self.privada.take() { for (pid, _, _) in &self.muriendo { termina(*pid); } borra_todo(&d); } }
    fn titula(&mut self) { let p = &self.p[self.a]; let s = if p.titulo.is_empty() { "Flamboyán".to_string() } else { format!("{}{} - Flamboyán", if p.privada { format!("[{}] ", t(c"privado")) } else { String::new() }, p.titulo) }; self.v.titula(&s); }

    // -------------------------------------------------------------------------------------------- abrir páginas
    fn carpeta_de(&mut self, privada: bool, sitio_: &str) -> String {
        let base = if privada {
            let d = self.privada.get_or_insert_with(|| { let c = clave_nueva(); format!("/rd/tmp/NAVP{}", &c[..12]) }).clone();
            crea(&d);
            d
        } else if self.invitado { crea("/rd/tmp/NAVEGANTE"); "/rd/tmp/NAVEGANTE".into() } else { DATOS.to_string() };
        format!("{base}/S{}", huella(if sitio_.is_empty() { "-" } else { sitio_ }))
    }
    /// Pide una página en la pestaña `i`. La que hay se sigue viendo hasta que la nueva pinta.
    fn abre(&mut self, i: usize, mut p: Pedido, modo: Modo) {
        if p.url.starts_with("flamboyan:") && p.opc & ES_HTML == 0 { return self.abre_interna(i, p, modo); }
        if let Some(q) = self.p[i].nueva.take() { self.acaba(q); }
        if p.url != "flamboyan:error" { self.p[i].fallo = None; }
        let interna = p.opc & INTERNA != 0;
        let host = parte(&p.url).map_or(String::new(), |d| d.host);
        let s = self.sitios.de(&host);
        let sitio_ = if host.is_empty() || p.opc & ES_HTML != 0 { String::new() } else { sitio(&host) };
        let privada = self.p[i].privada;
        p.opc |= if privada { PRIVADA } else { 0 };
        if !interna {
            if self.aj.rastreo && !s.sin_escudo { p.opc |= RASTREO; }
            if self.aj.terceros { p.opc |= SIN_TERCEROS; }
            if !self.aj.guiones || s.sin_guiones { p.opc |= SIN_GUIONES; }
            if self.excepciones.contains(&host) { p.opc |= CERTIFICADO; }
        }
        let carpeta = self.carpeta_de(privada, &sitio_);
        let (_, _, w, h) = self.area();
        let clave = clave_nueva();
        let mut b = String::new();
        for (k, v) in [("url", &p.url), ("met", &p.met), ("tipo", &p.tipo), ("ref", &p.refe), ("de", &p.de), ("base", &p.base), ("tit", &p.titulo), ("zona", &self.zona), ("sitio", &sitio_)] { b.push_str(&format!("{k}\t{}\n", v.replace(['\n', '\r', '\t'], " "))); }
        let q = &self.p[i];
        b.push_str(&format!("opc\t{}\nsan\t{}\nhist\t{}\nses\t{}\npest\t{}\npos\t{}\nperm\t{}\ndesfase\t{}\n\n", p.opc, p.san, if modo == Modo::Nueva { q.rec.v.len() } else { q.rec.v.len().saturating_sub(1) }, self.arranque, q.id, p.y, s.permisos, self.desfase));
        let mut b = b.into_bytes();
        b.extend_from_slice(&p.cuerpo);
        let ped = format!("/rd/tmp/N{clave}.PED");
        let zoom = if interna { 100 } else { s.zoom };
        let pid = if escribe_paso(&ped, &b) { lanza(MOTOR, &format!("pagina\t{carpeta}\t{clave}\t{}\t{w}\t{h}\t{zoom}\t0", self.v.numero())) } else { -1 };
        if pid <= 0 { borra(&ped); registra(&format!("no se ha podido lanzar la página: {pid}")); return self.di(t(c"No hay memoria para abrir otra página")); }
        let q = &mut self.p[i];
        q.docs += 1;
        q.cargando = true;
        q.va = (0, 0);
        q.ruedo = ahora_ms();
        if !interna { q.lectura = p.opc & ES_HTML != 0 && p.san & 2 != 0 && !p.base.is_empty(); }
        if !privada && !interna { registra(&format!("abre {} {}", p.met, p.url)); }
        q.nueva = Some(Pagina { pid, win: 0, clave, sitio: sitio_, doc: q.docs, visto: 0, pedido: p, modo, interna, publica: !ru_navega::direccion::de_casa(&host), w, h });
        self.cambia = true;
    }
    /// Lo que se ha escrito en la barra.
    fn va(&mut self, texto: &str) {
        let i = self.a;
        let p = match entiende(texto, self.aj.buscador) {
            Escrito::Nada => return,
            Escrito::Interna(r) => Pedido::a(&format!("flamboyan:{r}"), GESTO),
            Escrito::Direccion { url, dudosa } => Pedido::a(&url, GESTO | if dudosa { PRUEBA_HTTPS } else { 0 }),
            Escrito::Busca { que, con } => Pedido::a(&busqueda(&que, con, ["es", "en", "de"][idioma()]), GESTO),
        };
        let modo = if self.p[i].url == "flamboyan:inicio" { Modo::Reemplaza } else { Modo::Nueva };
        self.a_la_pagina();
        self.abre(i, p, modo);
        self.escribe_barra();
    }
    /// Lo que se le pide al abrirlo: una dirección, algo que buscar o un archivo. De un archivo no se dice nada fuera, y su página no tiene origen.
    fn abre_argumento(&mut self, a: &str) {
        if !a.starts_with('/') { return self.va(a); }
        let (i, n) = (self.a, a.rsplit('/').next().unwrap_or(a));
        match lee_t(a) { Some(b) => self.abre(i, Pedido { cuerpo: b, san: 2, titulo: n.into(), ..Pedido::a(&format!("archivo:{n}"), ES_HTML | GESTO) }, Modo::Nueva), None => { self.abre(i, Pedido::a("flamboyan:inicio", GESTO), Modo::Nueva); self.di(t(c"No se puede leer ese archivo")); } }
    }
    fn recarga(&mut self, i: usize) {
        if let Some(q) = self.p[i].nueva.take() { self.acaba(q); self.p[i].cargando = false; if self.p[i].viva.is_some() { self.cambia = true; return; } }
        if let Some(p) = self.p[i].fallo.take() { return self.abre(i, p, Modo::Recarga); }
        let Some(v) = &self.p[i].viva else { return };
        let (interna, y) = (v.interna, self.p[i].rec.aqui().map_or(0, |a| a.y));
        let mut p = if interna { Pedido::a(&self.p[i].url, GESTO) } else { Pedido { cuerpo: v.pedido.cuerpo.clone(), met: v.pedido.met.clone(), tipo: v.pedido.tipo.clone(), refe: v.pedido.refe.clone(), ..Pedido::a(&self.p[i].url, GESTO) } };
        if v.pedido.opc & ES_HTML != 0 { if self.p[i].lectura || interna { p = Pedido::a(&self.p[i].url, GESTO); } else { p = v.pedido.clone(); } }
        // lo que se mandó con un formulario no se manda dos veces sin preguntar
        if p.met == "POST" && !confirma(c"Flamboyán", t(c"Para volver a cargar esta página hay que mandar otra vez los datos del formulario. ¿Los mando?")) { self.recoge(); return; }
        p.y = y;
        self.p[i].lectura = false;
        self.abre(i, p, Modo::Recarga);
    }
    fn salta(&mut self, i: usize, n: i32) {
        match self.p[i].rec.salta(n) {
            Some(Salto::Dentro { k, url }) if self.p[i].viva.is_some() => { self.p[i].url = url.clone(); self.recado_a(i, &format!("ir\t{k}\t{url}"), &[]); self.escribe_barra(); }
            Some(Salto::Dentro { url, .. }) => self.abre(i, Pedido::a(&url, GESTO), Modo::Recarga),
            Some(Salto::Carga { url, y }) => self.abre(i, Pedido { y, ..Pedido::a(&url, GESTO) }, Modo::Recarga),
            None => {}
        }
        self.cambia = true;
    }
    /// Un recado a la página que se ve en la pestaña `i`.
    fn recado_a(&mut self, i: usize, orden: &str, cuerpo: &[u8]) { self.num += 1; if let Some(v) = &self.p[i].viva { recado(v, self.num, &v.clave, orden, cuerpo); } }
    fn manda_foco(&self, si: bool) { if let Some(v) = self.p.get(self.a).and_then(|p| p.viva.as_ref()) { manda(v.win, &Evento::de(if si && self.foco == Foco::Pagina { FOCO } else { DESFOCO })); } }
    /// La página toma el tamaño y el zoom que le tocan.
    fn mide(&mut self, i: usize) {
        let (_, _, w, h) = self.area();
        let p = &mut self.p[i];
        for q in p.viva.iter_mut().chain(p.nueva.iter_mut()) { if q.win > 0 && (q.w, q.h) != (w, h) { (q.w, q.h) = (w, h); manda(q.win, &Evento::de(CAMBIA).en(w, h)); } }
    }
    fn zoom(&mut self, paso: i32) {
        let i = self.a;
        let h = self.p[i].host();
        if h.is_empty() || self.p[i].interna() { return; }
        let z = match paso { 0 => 100, n => otro_zoom(self.sitios.de(&h).zoom, n > 0) };
        self.sitios.cambia(&h, |s| s.zoom = z);
        self.guarda_sitios();
        let (_, _, w, h_) = self.area();
        for p in &self.p { if p.host() == h && let Some(v) = &p.viva { manda(v.win, &Evento::de(DENTRO).con(TAMANO, z as u32)); manda(v.win, &Evento::de(CAMBIA).en(w, h_)); } }
        self.di(&format!("{z} %"));
    }

    // -------------------------------------------------------------------------------------------- la barra
    fn a_la_barra(&mut self) { if self.foco != Foco::Barra { self.manda_foco(false); self.foco = Foco::Barra; self.escribe_barra(); } self.barra.elige_todo(); self.menu = None; self.panel = Panel::Nada; self.cambia = true; }
    fn a_la_pagina(&mut self) { self.foco = if self.p[self.a].cuadro.is_some() { Foco::Cuadro } else { Foco::Pagina }; self.tocada = false; self.sug.clear(); self.elegida = None; self.escribe_barra(); self.manda_foco(true); self.cambia = true; }
    fn escribe_barra(&mut self) { if !self.tocada { let u = &self.p[self.a]; let u = u.nueva.as_ref().filter(|n| !n.interna && u.interna()).map_or(u.url.as_str(), |n| n.pedido.url.as_str()); self.barra.pon(if u == "flamboyan:inicio" { "" } else { u }); } }
    fn sugiere(&mut self) {
        use pinta::Icono::*;
        self.sug.clear();
        self.elegida = None;
        let s = self.barra.t().trim().to_string();
        if s.is_empty() { return; }
        let (ahora, privada) = (segundos(), self.p[self.a].privada);
        let e = entiende(&s, self.aj.buscador);
        let mut v = Vec::new();
        let primera = match &e {
            Escrito::Busca { que, con } => Sugerencia { icono: Lupa, texto: que.clone(), detalle: format!("{} {}", t(c"Buscar con"), ru_navega::barra::BUSCADORES[*con].nombre), hace: Hace::Va(s.clone()) },
            Escrito::Direccion { url, .. } => Sugerencia { icono: Globo, texto: ru_navega::direccion::legible(url.trim_start_matches("https://").trim_end_matches('/')), detalle: t(c"Ir a la dirección").into(), hace: Hace::Va(s.clone()) },
            _ => Sugerencia { icono: Flor, texto: s.clone(), detalle: "Flamboyán".into(), hace: Hace::Va(s.clone()) },
        };
        // lo que más se usa y empieza así: `wik` + Intro no debe buscar «wik» si se va siempre a Wikipedia
        if let Some(h) = self.h.completa(&s, ahora) && matches!(e, Escrito::Busca { .. }) { v.push(Sugerencia { icono: Globo, texto: h.clone(), detalle: t(c"Ir al sitio").into(), hace: Hace::Va(h) }); }
        v.push(primera);
        for (k, p) in self.p.iter().enumerate() { if k != self.a && p.privada == privada && !p.interna() && v.len() < 4 && ru_navega::llano(&format!("{} {}", p.titulo, p.url)).contains(&ru_navega::llano(&s)) { v.push(Sugerencia { icono: Mas, texto: p.titulo.clone(), detalle: t(c"Ir a la pestaña").into(), hace: Hace::Pestana(p.id) }); } }
        for m in self.m.busca(&s, 3) { v.push(Sugerencia { icono: EstrellaLlena, texto: m.titulo.clone(), detalle: ru_navega::direccion::legible(&m.url), hace: Hace::Va(m.url.clone()) }); }
        for x in self.h.busca(&s, ahora, 8) { if !self.m.esta(&x.url) { v.push(Sugerencia { icono: Reloj, texto: if x.titulo.is_empty() { x.url.clone() } else { x.titulo.clone() }, detalle: ru_navega::direccion::legible(&x.url), hace: Hace::Va(x.url.clone()) }); } }
        v.truncate(9);
        self.sug = v;
    }
    fn elige_sugerencia(&mut self, k: usize) {
        let Some(s) = self.sug.get(k).cloned() else { return };
        self.tocada = false;
        match s.hace { Hace::Va(u) => self.va(&u), Hace::Pestana(id) => if let Some(i) = self.cual(id) { self.a_la_pagina(); self.ve_a(i); } }
    }

    // -------------------------------------------------------------------------------------------- lo que se guarda
    fn guarda_sitios(&self) { if !self.invitado { guarda_t(&format!("{DATOS}/SITIOS.TXT"), self.sitios.texto().as_bytes()); } }
    fn guarda_ajustes(&self) { if !self.invitado { guarda_t(&format!("{DATOS}/AJUSTES.TXT"), self.aj.texto().as_bytes()); } }
    fn guarda(&mut self) {
        self.guardado = ahora_ms();
        if self.invitado { return; }
        if core::mem::take(&mut self.h.cambiada) { guarda_t(&format!("{DATOS}/HISTORIA.TXT"), self.h.texto().as_bytes()); }
        if core::mem::take(&mut self.m.cambiados) { guarda_t(&format!("{DATOS}/MARCADORES.TXT"), self.m.texto().as_bytes()); }
        let v: Vec<Guardada> = self.p.iter().filter(|p| !p.privada && !p.interna()).map(|p| Guardada { url: p.url.clone(), titulo: p.titulo.clone(), fija: p.fija }).collect();
        let a = self.p.iter().take(self.a).filter(|p| !p.privada && !p.interna()).count();
        let s = if v.is_empty() { String::new() } else { sesion::texto(&v, a.min(v.len() - 1)) };
        if s != self.sesion_dicha && !v.is_empty() { guarda_t(&format!("{DATOS}/SESION.TXT"), s.as_bytes()); self.sesion_dicha = s; }
    }
    /// Las pestañas guardadas vuelven, pero solo se carga la que se ve; las demás, al ir a ellas.
    fn recupera(&mut self, v: Vec<Guardada>, a: usize) {
        let n = self.p.len();
        for g in v { let i = self.pestana(false, false); let p = &mut self.p[i]; p.rec.carga(&g.url, 0, false); if let Some(x) = p.rec.aqui_mut() { x.titulo = g.titulo.clone(); } p.url = g.url.clone(); p.titulo = g.titulo; p.fija = g.fija; p.abre_tarde = Some(Pedido::a(&g.url, GESTO)); }
        if self.p.len() > n { self.ve_a((n + a).min(self.p.len() - 1)); }
    }

    // -------------------------------------------------------------------------------------------- de vez en cuando
    fn repasa(&mut self) {
        let ahora = ahora_ms();
        if !self.muriendo.is_empty() {
            let mut o = [Proceso::NADA; 128];
            let n = procesos(&mut o);
            self.muriendo.retain(|(pid, clave, hasta)| {
                if o[..n].iter().any(|p| p.pid == *pid) { if ahora > *hasta { termina(*pid); } return true; }
                barre(clave);
                false
            });
        }
        // una que se ha ido sin llegar a abrir su ventana: de esa no avisa nadie
        if self.p.iter().any(|p| ahora > p.ruedo + 1500 && p.nueva.as_ref().is_some_and(|n| n.win == 0)) {
            let mut o = [Proceso::NADA; 128];
            let n = procesos(&mut o);
            let ida = self.p.iter().position(|p| p.nueva.as_ref().is_some_and(|q| q.win == 0 && !o[..n].iter().any(|x| x.pid == q.pid)));
            if n > 0 && n < o.len() && let Some(i) = ida { self.se_fue(i); }
        }
        if self.dicho.as_ref().is_some_and(|d| ahora > d.0) { self.dicho = None; self.cambia = true; }
        if ahora > self.guardado + 4000 { self.guarda(); }
        let n = descargas::en_marcha();
        if n > 0 && ahora > self.bajando + 400 { self.bajando = ahora; self.cambia = true; }
        if n < self.vistas { self.cambia = true; self.di(t(c"Descarga terminada")); }
        self.vistas = n;
        // otro Flamboyán que se ha querido abrir: se le hace caso aquí
        if let Some(b) = lee_t(LLAMA) {
            borra(LLAMA);
            let u = String::from_utf8_lossy(&b).trim().to_string();
            self.v.orden(1, 0);
            if u.is_empty() { self.nueva(false); } else { let i = self.pestana(false, false); self.ve_a(i); self.abre_argumento(&u); }
        }
    }
    fn acaba_todo(&mut self) {
        self.guarda();
        descargas::para_todas();
        for i in 0..self.p.len() { for q in [self.p[i].viva.take(), self.p[i].nueva.take()].into_iter().flatten() { self.acaba(q); } }
        let hasta = ahora_ms() + 1500;
        while !self.muriendo.is_empty() && ahora_ms() < hasta + 500 { if ahora_ms() > hasta { for m in &mut self.muriendo { m.2 = 0; } } duerme(30); self.repasa_muertos(); }
        self.olvida_privado();
        if self.invitado { borra_todo("/rd/tmp/NAVEGANTE"); } else if self.aj.limpia { self.olvida_sitios(); }
    }
    fn repasa_muertos(&mut self) { let g = self.guardado; self.guardado = u64::MAX - 5000; self.repasa(); self.guardado = g; }
    /// Las galletas y los datos de todos los sitios.
    fn olvida_sitios(&mut self) { for d in carpeta(DATOS) { if d.carpeta && d.nombre.starts_with('S') { borra_todo(&format!("{DATOS}/{}", d.nombre)); } } }
}

#[unsafe(no_mangle)]
extern "C" fn main(a: *const core::ffi::c_char) -> i32 {
    let a = argumentos(a);
    let mut o = [Proceso::NADA; 128];
    let n = procesos(&mut o);
    if o[..n].iter().filter(|p| p.nombre() == "flamboyan").count() > 1 && mira(LLAMA).is_none() {
        guarda_t(LLAMA, a.as_bytes());
        for _ in 0..30 { duerme(50); if mira(LLAMA).is_none() { return 0; } }
        borra(LLAMA);
    }
    let s = Sistema::lee();
    let Some(v) = Ventana::nueva(c"Flamboyán", (s.ancho as i32 - 40).clamp(600, 1180), (s.alto as i32 - 104).clamp(400, 800), CON_MARCO | REDIMENSIONABLE) else { return 1 };
    prepara_red();
    crea(DATOS);
    let invitado = invitado() || mira(DATOS).is_none();
    let lee = |n: &str| if invitado { String::new() } else { lee_t(&format!("{DATOS}/{n}")).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned()) };
    let mut r = [0u8; 4];
    azar(&mut r);
    let (_, desfase) = hora_universal();
    let mut b = Nav {
        v, p: Vec::new(), a: 0, privada: None, arranque: u32::from_le_bytes(r) >> 2, sig: 0, num: 0, barra: CampoLargo::nuevo(), foco: Foco::Barra, tocada: false, sug: Vec::new(), elegida: None, busca: None,
        h: Historia::lee(&lee("HISTORIA.TXT")), m: Marcadores::lee(&lee("MARCADORES.TXT")), aj: Ajustes::lee(&lee("AJUSTES.TXT")), sitios: Sitios::lee(&lee("SITIOS.TXT")), excepciones: Vec::new(), cerradas: Vec::new(), perdidas: Vec::new(), sesion_dicha: String::new(), guardado: ahora_ms(),
        zonas: Vec::new(), sobre: None, menu: None, panel: Panel::Nada, dicho: None, muriendo: Vec::new(), raton: (-1, -1), tira: false, arrastra: None, en_pagina: false, gesto: 0, completa: false, invitado, nbaja: 0, vistas: 0, bajando: 0, cambia: true, desfase, zona: zona_horaria(), sale: false,
    };
    b.v.desliza_fino();
    let (antes, cual) = sesion::lee(&lee("SESION.TXT"));
    if b.aj.restaura && !antes.is_empty() { b.recupera(antes, cual); } else { b.perdidas = antes; }
    if !a.is_empty() { let i = b.pestana(false, false); b.ve_a(i); b.p[i].url = "flamboyan:inicio".into(); b.abre_argumento(a); } else if b.p.is_empty() { b.nueva(false); }
    let (x, y) = b.v.en_pantalla(0, 0);
    b.dibuja();
    registra(&format!("ventana en {x},{y} de {} x {}, techo {}", b.v.ancho(), b.v.alto(), b.techo()));
    while !b.sale {
        let gira = b.p.iter().any(|p| p.cargando);
        let mut e = b.v.espera(if gira { 90 } else { 250 });
        // todo lo que haya llegado, y después una sola vez el dibujo
        let mut n = 0;
        while let Some(x) = e { b.evento(x); n += 1; if b.sale || n > 200 { break; } e = b.v.espera(0); }
        if b.sale { break; }
        b.repasa();
        if gira && b.p.iter().any(|p| p.cargando) { b.gira(); }
        if core::mem::take(&mut b.cambia) { b.dibuja(); }
    }
    b.acaba_todo();
    b.v.cierra();
    registra("cerrado");
    0
}
