//! Lo que dicen las páginas y lo que se pulsa en las páginas propias. Una página es de fiar solo para lo suyo: aquí se mira que la dirección que dice
//! tener sea de su sitio, que lo que pide pueda pedirlo y que las órdenes (`flamboyan:...`) salgan de una página nuestra.
use super::*;
use ru_navega::direccion::{descodifica, legible, limpio, parametro};

/// De una línea, sus campos.
struct Campos<'a>(Vec<&'a str>);
impl Campos<'_> { fn t(&self, i: usize) -> &str { self.0.get(i).copied().unwrap_or("") } fn n(&self, i: usize) -> i64 { self.t(i).parse().unwrap_or(0) } }
/// Qué página es: la pestaña y si es la que está llegando.
#[derive(Clone, Copy)]
struct Quien { i: usize, nueva: bool }

impl Nav {
    fn pagina(&self, q: Quien) -> Option<&Pagina> { let p = self.p.get(q.i)?; if q.nueva { p.nueva.as_ref() } else { p.viva.as_ref() } }
    fn pagina_mut(&mut self, q: Quien) -> Option<&mut Pagina> { let p = self.p.get_mut(q.i)?; if q.nueva { p.nueva.as_mut() } else { p.viva.as_mut() } }
    /// De quién es un aviso: la ventana y su programa. Los números de ventana se repiten: uno que llega tarde, de una página ya cerrada, no es de la nueva.
    fn de_ventana(&mut self, win: i32, de: i32, acaba: bool) -> Option<Quien> {
        let busca = |n: &Nav, f: &dyn Fn(&Pagina) -> bool| n.p.iter().enumerate().find_map(|(i, p)| if p.nueva.as_ref().is_some_and(f) { Some(Quien { i, nueva: true }) } else if p.viva.as_ref().is_some_and(f) { Some(Quien { i, nueva: false }) } else { None });
        if let Some(q) = busca(self, &|p| p.win == win && p.pid == de) { return Some(q); }
        if acaba { return busca(self, &|p| p.win == 0 && p.pid == de); }
        // la primera vez que se la oye: es de un programa que hemos lanzado
        let (_, w, h) = de_quien(win).filter(|v| v.0 == de)?;
        let q = busca(self, &|p| p.win == 0 && p.pid == de)?;
        let p = self.pagina_mut(q)?;
        (p.win, p.w, p.h) = (win, w, h);
        self.mide(q.i);
        Some(q)
    }
    pub fn de_dentro(&mut self, e: Evento) {
        let Some(q) = self.de_ventana(e.x, e.y, e.tecla == ACABA) else { return };
        match e.tecla {
            0 => self.ha_pintado(q),
            ACABA => self.se_acabo(q),
            NAVEGA => self.lee_recados(q, e.letra),
            _ => {}
        }
    }
    /// Los recados van numerados: si alguno se perdió mientras había un diálogo delante, se lee ahora.
    fn lee_recados(&mut self, q: Quien, hasta: u32) {
        let Some(p) = self.pagina(q) else { return };
        let (doc, clave, mut n) = (p.doc, p.clave.clone(), p.visto);
        if hasta.wrapping_sub(n) > 100_000 { return; }
        while n < hasta {
            n += 1;
            let r = format!("/rd/tmp/N{clave}-P{n}");
            let b = lee_t(&r);
            borra(&r);
            // puede haber cambiado de sitio: de `nueva` a `viva`, o ya no estar
            let Some(q) = self.donde(doc, &clave) else { return };
            if let Some(p) = self.pagina_mut(q) { if p.visto >= n { continue; } p.visto = n; }
            if let Some(b) = b { self.recado(q, &b); }
        }
    }
    fn donde(&self, doc: u32, clave: &str) -> Option<Quien> { self.p.iter().enumerate().find_map(|(i, p)| { let f = |x: &Pagina| x.doc == doc && x.clave == clave; if p.nueva.as_ref().is_some_and(f) { Some(Quien { i, nueva: true }) } else if p.viva.as_ref().is_some_and(f) { Some(Quien { i, nueva: false }) } else { None } }) }
    /// Después de un diálogo del sistema, que se come los sucesos de los demás.
    pub fn recoge(&mut self) {
        for i in 0..self.p.len() { for nueva in [true, false] { let q = Quien { i, nueva }; if let Some(p) = self.pagina(q) { let mut n = p.visto; while mira(&format!("/rd/tmp/N{}-P{}", p.clave, n + 1)).is_some() { n += 1; } if n > p.visto { self.lee_recados(q, n); } } } }
        self.cambia = true;
        if self.p[self.a].viva.is_some() { self.trae_imagen(self.a); }
    }
    fn trae_imagen(&mut self, i: usize) { let p = &mut self.p[i]; if let Some(v) = &p.viva && let Some((w, h)) = imagen(v.win, &mut p.img) { (p.iw, p.ih) = (w, h); } }

    /// Hay cuadro nuevo. La primera vez, la página que llega pasa a ser la que se ve.
    fn ha_pintado(&mut self, q: Quien) {
        if q.nueva { self.asienta(q); }
        // las que no se ven, cuando se vaya a ellas; pero hay que recogerlo, o no avisan más
        self.trae_imagen(q.i);
        if q.i == self.a { if self.hay_encima() { self.cambia = true; } else { self.pinta_pagina(); let (x, y, w, h) = self.area(); self.v.presenta_trozo(x, y, w, h); } }
    }
    /// La que estaba llegando ya es la de la pestaña: la de antes se cierra, y el recorrido y el historial la apuntan.
    fn asienta(&mut self, q: Quien) {
        if !q.nueva { return; }
        let Some(n) = self.p[q.i].nueva.take() else { return };
        if let Some(v) = self.p[q.i].viva.take() { self.acaba(v); }
        let p = &mut self.p[q.i];
        let error = n.interna && p.fallo.is_some();
        if !error { p.url = if n.pedido.opc & ES_HTML != 0 && !n.interna && !n.pedido.base.is_empty() { n.pedido.base.clone() } else { n.pedido.url.clone() }; }
        p.titulo = if n.pedido.titulo.is_empty() { String::new() } else { n.pedido.titulo.clone() };
        p.bloqueados.clear();
        p.icono = p.icono.take().filter(|_| p.viva.as_ref().is_none_or(|v| v.sitio == n.sitio) && !n.interna);
        p.candado = 0;
        p.casa = false;
        p.enlace.clear();
        p.cuadro = None;
        p.hallado = (0, 0);
        let (doc, url) = (n.doc, p.url.clone());
        match n.modo { Modo::Nueva => p.rec.carga(&url, doc, false), Modo::Reemplaza => p.rec.carga(&url, doc, true), Modo::Recarga => { if p.rec.aqui().is_none() { p.rec.carga(&url, doc, false); } p.rec.renueva(doc); if let Some(a) = p.rec.aqui_mut() { a.url = url.clone(); } } }
        if let Some(a) = p.rec.aqui_mut() { a.titulo = p.titulo.clone(); }
        let (web, privada) = (!n.interna && n.pedido.opc & ES_HTML == 0, p.privada);
        if web && !privada && self.aj.historial && n.modo != Modo::Recarga { let de_la_barra = n.pedido.de.is_empty() && n.pedido.opc & GESTO != 0; self.h.apunta(&url, segundos(), de_la_barra); }
        p.viva = Some(n);
        if q.i == self.a { self.escribe_barra(); self.manda_foco(true); self.titula(); if self.busca.is_some() { self.sin_busca(); if self.foco == Foco::Busca { self.a_la_pagina(); } } }
        self.cambia = true;
    }
    /// La que estaba llegando a la pestaña `i` ya no está.
    pub fn se_fue(&mut self, i: usize) { self.se_acabo(Quien { i, nueva: true }); }
    fn se_acabo(&mut self, q: Quien) {
        let Some(p) = self.pagina(q) else { return };
        // lo último que dijera
        let (doc, clave, mut n) = (p.doc, p.clave.clone(), p.visto);
        while mira(&format!("/rd/tmp/N{clave}-P{}", n + 1)).is_some() { n += 1; }
        self.lee_recados(q, n);
        let Some(q) = self.donde(doc, &clave) else { return };
        let t = &mut self.p[q.i];
        let Some(m) = (if q.nueva { t.nueva.take() } else { t.viva.take() }) else { return };
        t.cargando = false;
        t.cuadro = None;
        self.muriendo.push((m.pid, m.clave, 0));
        registra(&format!("la página se ha parado{}", if q.nueva { " al llegar" } else { "" }));
        if self.foco == Foco::Cuadro && q.i == self.a { self.foco = Foco::Pagina; }
        let mut r = Pedido::a(&if q.nueva { m.pedido.url.clone() } else { t_url(&self.p[q.i]) }, GESTO);
        r.refe = m.pedido.refe.clone();
        if !m.interna { let u = r.url.clone(); self.falla(q.i, r, if q.nueva { m.modo } else { Modo::Recarga }, internas::se_ha_parado(&u)); }
        self.cambia = true;
    }
    /// En vez de la página, una nuestra que cuenta qué ha pasado. La dirección sigue siendo la suya.
    fn falla(&mut self, i: usize, r: Pedido, modo: Modo, html: String) {
        let p = &mut self.p[i];
        p.url = r.url.clone();
        if modo != Modo::Recarga { p.docs += 1; p.rec.carga(&r.url, p.docs, modo == Modo::Reemplaza); }
        p.fallo = Some(r);
        self.abre_html(i, "flamboyan:error", html, Modo::Recarga);
        if i == self.a { self.escribe_barra(); }
    }

    fn recado(&mut self, q: Quien, b: &[u8]) {
        let f = b.iter().position(|&c| c == b'\n').unwrap_or(b.len());
        let (l, cuerpo) = (String::from_utf8_lossy(&b[..f]).into_owned(), b.get(f + 1..).unwrap_or(&[]));
        let c = Campos(l.split('\t').skip(1).collect());
        let habla = l.split('\t').next().unwrap_or("").to_string();
        let Some(p) = self.pagina(q) else { return };
        let marco = habla != p.clave;
        // un marco habla con una clave que empieza por la de su página
        if !habla.starts_with(&p.clave) || habla.len() > 47 || !habla.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) { return; }
        if marco && !matches!(c.t(0), "ve" | "baja" | "cuadro" | "menu" | "elige" | "copia" | "bloqueado" | "guarda" | "permiso" | "enlace") { return; }
        let (interna, publica, i) = (p.interna, p.publica, q.i);
        let con_gesto = i == self.a && ahora_ms() < self.gesto + 6000;
        let ventanas = i == self.a;
        match c.t(0) {
            "trae" => { self.p[i].va = (c.n(1).max(0) as u64, c.n(2).max(0) as u64); if i == self.a { self.cambia = true; } }
            // ya se sabe de verdad de quién es la página
            "candado" => {
                let Some(u) = parte(c.t(3)).filter(|_| self.es_suya(q, c.t(3))).map(|d| d.texto()) else { return };
                let casa = c.t(2) == "casa";
                if let Some(p) = self.pagina_mut(q) { p.pedido.url = u; p.publica = !casa; }
                self.p[i].fallo = None;
                self.asienta(q);
                self.p[i].candado = c.n(1).clamp(0, 2) as u8;
                self.p[i].casa = casa;
                if !self.p[i].privada { registra(&format!("página {} candado {}{}", self.p[i].url, self.p[i].candado, if casa { " casa" } else { "" })); }
            }
            "titulo" => {
                self.asienta(q);
                let t: String = c.t(1).trim().chars().filter(|c| !c.is_control()).take(200).collect();
                let p = &mut self.p[i];
                if let Some(a) = p.rec.aqui_mut() { a.titulo = t.clone(); }
                if !p.privada && !p.interna() && p.fallo.is_none() { self.h.titula(&p.url, &t); }
                p.titulo = t;
                if i == self.a { self.titula(); }
                self.cambia = true;
            }
            "url" => {
                if interna || !self.mismo_origen(q, c.t(3)) { return; }
                self.asienta(q);
                let (u, k) = (parte(c.t(3)).map_or(String::new(), |d| d.texto()), c.n(2).clamp(0, 1 << 30) as u32);
                let p = &mut self.p[i];
                if c.t(1) == "pon" { p.rec.pon(k, &u); } else if let Some(a) = p.rec.aqui_mut() { a.url = u.clone(); a.k = k; }
                p.url = u.clone();
                if !p.privada && self.aj.historial && c.t(1) == "pon" { let t = p.titulo.clone(); self.h.apunta(&u, segundos(), false); self.h.titula(&u, &t); }
                if i == self.a { self.escribe_barra(); }
                self.cambia = true;
            }
            "cargado" => { self.p[i].cargando = false; if !self.p[i].privada { registra(&format!("cargada {}", self.p[i].url)); } self.cambia = true; }
            "enlace" => { let u: String = c.t(1).chars().take(600).collect(); if self.p[i].enlace != u { self.p[i].enlace = u; if i == self.a { self.cambia = true; } } }
            "pos" => if let Some(a) = self.p[i].rec.aqui_mut() { a.y = c.n(1).clamp(0, 1 << 30) as i32; },
            "icono" => if cuerpo.len() == 4096 && !interna { self.p[i].icono = Some(cuerpo.chunks_exact(4).map(|p| (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect()); self.cambia = true; },
            "hallado" => { self.p[i].hallado = (c.n(1).max(0) as u32, c.n(2).max(0) as u32); self.cambia = true; }
            "bloqueado" => { let h: String = c.t(1).chars().take(120).collect(); if !self.p[i].privada && !self.p[i].bloqueados.iter().any(|b| b.0 == h) { registra(&format!("rastreador parado {h}")); } let v = &mut self.p[i].bloqueados; match v.iter_mut().find(|b| b.0 == h) { Some(b) => b.1 += 1, None => if v.len() < 300 { v.push((h, 1)); } } if i == self.a { self.cambia = true; } }
            "menu" => if ventanas { let (a, im) = (c.t(1).to_string(), c.t(2).to_string()); self.menu_pagina(&a, &im, c.n(3) != 0, if c.n(4) != 0 { String::from_utf8_lossy(cuerpo).trim().into() } else { String::new() }); },
            "copia" => if con_gesto { copia(&String::from_utf8_lossy(cuerpo)); },
            "copiaimagen" => { let (w, h) = (c.n(1).max(0) as usize, c.n(2).max(0) as usize); if con_gesto && w > 0 && w.checked_mul(h).and_then(|n| n.checked_mul(4)) == Some(cuerpo.len()) { let px: Vec<u32> = cuerpo.chunks_exact(4).map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect(); copia_imagen(&px, w); self.di(t(c"Imagen copiada")); } }
            "guarda" => { self.nbaja += 1; let bien = descargas::guarda(self.nbaja, &limpio(&descodifica_nombre(c.t(1))), cuerpo); if bien { self.panel = Panel::Descargas; } else { self.di(t(c"No se ha podido guardar")); } self.cambia = true; }
            "baja" => { let (u, n, r, g) = (c.t(1).to_string(), descodifica_nombre(c.t(2)), c.t(3).to_string(), c.t(4).to_string()); if q.nueva { self.no_va(q); } self.baja(&u, &n, &r, &g, publica && !interna); }
            "nada" => self.no_va(q),
            "error" => {
                if !q.nueva { return; }
                let Some(n) = self.p[i].nueva.take() else { return };
                let (num, u) = (c.n(1) as i32, if self.sitio_bien(&n.sitio, c.t(2)) { c.t(2).to_string() } else { n.pedido.url.clone() });
                let modo = n.modo;
                let r = Pedido { url: u.clone(), saltos: 0, ..n.pedido.clone() };
                if !self.p[i].privada { registra(&format!("error {num} {u} {}", c.t(3))); }
                self.acaba(n);
                self.p[i].cargando = false;
                self.falla(i, r, modo, internas::error(&u, num, c.t(3)));
            }
            "ve" => self.ve(q, &c, cuerpo, con_gesto, marco),
            "historia" => { let n = c.n(1).clamp(-50, 50) as i32; if n == 0 { self.recarga(i); } else { self.salta(i, n); } }
            "recarga" => if !q.nueva { self.recarga(i); },
            // solo se cierran solas las que abrió otra página
            "cierra" => if self.p[i].rec.v.len() <= 1 && self.p.len() > 1 && self.p[i].viva.as_ref().is_some_and(|v| !v.pedido.de.is_empty()) { self.cierra(i); },
            "completa" => if i == self.a && (c.n(1) == 0 || con_gesto) { self.pon_completa(c.n(1) != 0); },
            "fuera" => if con_gesto { if let Some((k, r)) = c.t(1).split_once(':') { if k.eq_ignore_ascii_case("mailto") {
                let a = descodifica(r.split('?').next().unwrap_or(""));
                if a.contains('@') && a.len() < 300 && a.chars().all(|c| c.is_alphanumeric() || "@.-_+,".contains(c)) { if let Ok(a) = CString::new(format!("--para {a}")) { abre(c"/rd/bin/correo", &a); } }
            } } },
            "muestra" => self.muestra(q, c.t(1), c.n(2) != 0 && con_gesto, cuerpo),
            "lectura" => if c.0.len() < 2 { self.di(t(c"En esta página no hay un texto que leer")); } else {
                let u = self.p[i].url.clone();
                let html = internas::lectura(c.t(1), c.t(2), &u, &String::from_utf8_lossy(cuerpo));
                self.abre(i, Pedido { base: u, titulo: c.t(1).into(), cuerpo: html.into_bytes(), san: 1 | 2 | 8, ..Pedido::a("about:lectura", GESTO | ES_HTML) }, Modo::Recarga);
            },
            "cuadro" => {
                let mut x = cuerpo.splitn(2, |&c| c == 0);
                let texto = String::from_utf8_lossy(x.next().unwrap_or(&[])).into_owned();
                let mut campo = CampoLargo::nuevo();
                campo.pon(&String::from_utf8_lossy(x.next().unwrap_or(&[])));
                campo.elige_todo();
                let que = if c.n(3) != 0 { Pregunta::Escribe } else if c.t(2).is_empty() { Pregunta::Dice } else { Pregunta::Si };
                self.pon_cuadro(q, Cuadro { que, clave: habla, quien: self.quien(q, marco), texto, si: c.t(1).into(), no: c.t(2).into(), campo });
            }
            "permiso" => {
                let (k, texto) = match c.t(1) { "camara" => (0, t(c"quiere usar la cámara.")), "micro" => (1, t(c"quiere usar el micrófono.")), "avisos" => (2, t(c"quiere enseñarte avisos.")), _ => return };
                // a un marco de otro sitio, nunca
                if marco || i != self.a { return self.contesta_a(q, &habla, false, &[]); }
                self.pon_cuadro(q, Cuadro { que: Pregunta::Permiso(k), clave: habla, quien: self.quien(q, false), texto: texto.into(), si: t(c"Permitir").into(), no: t(c"No permitir").into(), campo: CampoLargo::nuevo() });
            }
            "elige" => { let (a, varios) = (c.t(1).to_string(), c.n(2) != 0); self.elige_archivos(q, &habla, &a, varios); }
            _ => {}
        }
    }
    /// Si esa dirección es del sitio con el que se lanzó la página: es lo que decide a qué galletas y datos llega.
    fn sitio_bien(&self, s: &str, u: &str) -> bool { parte(u).is_some_and(|d| sitio(&d.host) == s) }
    fn es_suya(&self, q: Quien, u: &str) -> bool { self.pagina(q).is_some_and(|p| !p.interna && p.pedido.opc & ES_HTML == 0 && self.sitio_bien(&p.sitio, u)) }
    fn mismo_origen(&self, q: Quien, u: &str) -> bool { self.es_suya(q, u) && self.pagina(q).and_then(|p| parte(&p.pedido.url)).map(|d| d.origen()) == parte(u).map(|d| d.origen()) }
    fn quien(&self, q: Quien, marco: bool) -> String { let h = self.pagina(q).and_then(|p| parte(&p.pedido.url)).map_or("Flamboyán".into(), |d| d.host); if marco { format!("{} {h}", t(c"Algo dentro de")) } else { h } }
    /// Al final no hay página (una descarga, un 204): se queda la que había.
    fn no_va(&mut self, q: Quien) {
        if !q.nueva { return; }
        if let Some(n) = self.p[q.i].nueva.take() { self.acaba(n); }
        self.p[q.i].cargando = false;
        self.cambia = true;
        if self.p[q.i].viva.is_none() { if self.p.len() > 1 { self.cierra(q.i); } else { self.abre(q.i, Pedido::a("flamboyan:inicio", GESTO), Modo::Nueva); } } else if q.i == self.a { self.escribe_barra(); }
    }
    fn baja(&mut self, u: &str, nombre: &str, refe: &str, galletas: &str, publica: bool) {
        if parte(u).is_none() { return; }
        self.nbaja += 1;
        let mut cab = format!("User-Agent: {AGENTE}\r\nAccept: */*\r\n");
        if parte(refe).is_some() && !(refe.starts_with("https:") && u.starts_with("http:")) { let r = if parte(refe).map(|d| d.origen()) == parte(u).map(|d| d.origen()) { refe.to_string() } else { format!("{}/", parte(refe).map_or(String::new(), |d| d.origen())) }; if r.bytes().all(|b| b > 32 && b < 127) { cab.push_str(&format!("Referer: {r}\r\n")); } }
        descargas::pide(self.nbaja, u, nombre, cab, galletas, publica);
        self.panel = Panel::Descargas;
        self.cambia = true;
    }
    fn muestra(&mut self, q: Quien, tipo: &str, nueva: bool, b: &[u8]) {
        let Some(p) = self.pagina(q) else { return };
        let base = p.pedido.url.clone();
        let html = if tipo.eq_ignore_ascii_case("text/html") { b.to_vec() } else if tipo.starts_with("image/") && tipo.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'/' | b'+' | b'-' | b'.')) {
            format!("<!doctype html><meta charset=utf-8><style>html,body{{height:100%;margin:0}}body{{display:flex;align-items:center;justify-content:center;background:#1c1917}}img{{max-width:100%;max-height:100%}}</style><img src=\"data:{tipo};base64,{}\">", base64(b)).into_bytes()
        } else { format!("<!doctype html><meta charset=utf-8><style>:root{{color-scheme:light dark}}pre{{white-space:pre-wrap;overflow-wrap:anywhere;font:14px/1.45 monospace}}</style><pre>{}</pre>", ru_navega::escapa(&String::from_utf8_lossy(b))).into_bytes() };
        let r = Pedido { de: "null".into(), cuerpo: html, san: 2, titulo: tipo.into(), base: String::new(), refe: base, ..Pedido::a(&format!("data:{tipo}"), ES_HTML | DE_FUERA) };
        if nueva { let pr = self.p[q.i].privada; let k = self.pestana(pr, true); self.ve_a(k); self.abre(k, r, Modo::Nueva); } else { self.abre(q.i, r, Modo::Nueva); }
    }
    /// La página quiere ir a otro sitio.
    fn ve(&mut self, q: Quien, c: &Campos, cuerpo: &[u8], con_gesto: bool, marco: bool) {
        let (u, met, destino) = (c.t(1), if c.t(2) == "POST" { "POST" } else { "GET" }, c.t(3));
        let Some(p) = self.pagina(q) else { return };
        let (interna, i) = (p.interna && !marco, q.i);
        // una redirección a otro sitio: la misma visita, con otro programa y otros datos
        if c.n(8) != 0 {
            if !q.nueva || marco || parte(u).is_none() { return; }
            let Some(n) = self.p[i].nueva.take() else { return };
            // si el que redirige está en tu red, no viene de fuera
            let publica = c.n(10) & 2 != 0;
            let mut r = Pedido { url: u.into(), saltos: n.pedido.saltos + 1, opc: n.pedido.opc & (GESTO | DE_FUERA) | if publica { DE_FUERA } else { 0 }, ..n.pedido.clone() };
            if met != "POST" { r.met = "GET".into(); r.cuerpo.clear(); r.tipo.clear(); }
            // lo teclea el usuario, pero desde aquí ya decide el que redirige
            if publica { r.opc &= !GESTO; }
            let modo = n.modo;
            self.acaba(n);
            if r.saltos > 20 { self.p[i].cargando = false; let h = internas::error(u, 0, "redireccion"); return self.falla(i, r, modo, h); }
            return self.abre(i, r, modo);
        }
        if let Some(r) = u.strip_prefix("flamboyan:") { if interna { let r = r.to_string(); self.orden_interna(i, &r); } return; }
        if parte(u).is_none() { return; }
        // quién lo pide, si dice la verdad; de una página propia, el usuario
        let origen = if interna { String::new() } else if parte(c.t(6)).is_some_and(|d| marco || (sitio(&d.host) == p.sitio && p.pedido.opc & ES_HTML == 0)) { c.t(6).to_string() } else { "null".into() };
        let marcas = c.n(10);
        let gesto = con_gesto && marcas & 1 != 0;
        let de_fuera = !interna && (marcas & 2 != 0 || p.publica);
        let refe = if interna { String::new() } else if parte(c.t(5)).is_some() { c.t(5).to_string() } else { String::new() };
        let r = Pedido { met: met.into(), tipo: c.t(4).into(), refe, de: origen, cuerpo: if met == "POST" { cuerpo.to_vec() } else { Vec::new() }, ..Pedido::a(u, if gesto || interna { GESTO } else { 0 } | if de_fuera { DE_FUERA } else { 0 }) };
        if destino == "_blank" {
            if !gesto && !interna { return self.di(t(c"Se ha bloqueado una ventana")); }
            self.gesto = 0;
            let privada = self.p[i].privada;
            let k = self.pestana(privada, true);
            self.abre(k, r, Modo::Nueva);
            if c.n(9) == 0 { let k = self.a + 1; self.ve_a(k); }
            return;
        }
        if marco && !gesto { return; }
        // lo que cambia sola la página mientras carga no se apunta: si no, «atrás» volvería siempre aquí
        let sola = q.nueva || (self.p[i].cargando && !gesto);
        let modo = if c.n(7) != 0 || sola || self.p[i].url == "flamboyan:inicio" { Modo::Reemplaza } else { Modo::Nueva };
        if q.nueva { self.asienta(q); }
        self.abre(i, r, modo);
    }

    // -------------------------------------------------------------------------------------------- preguntas
    fn pon_cuadro(&mut self, q: Quien, c: Cuadro) {
        self.asienta(q);
        let i = q.i;
        if self.p[i].cuadro.is_some() { return self.contesta_a(Quien { i, nueva: false }, &c.clave.clone(), false, &[]); }
        if !self.p[i].privada { registra(&format!("cuadro de {}: {}", c.quien, c.texto)); }
        self.p[i].cuadro = Some(c);
        if i == self.a { if self.completa { self.pon_completa(false); } self.menu = None; self.manda_foco(false); if self.foco == Foco::Pagina { self.foco = Foco::Cuadro; } }
        self.cambia = true;
    }
    fn contesta_a(&mut self, q: Quien, clave: &str, si: bool, cuerpo: &[u8]) { self.num += 1; if let Some(p) = self.pagina(q) { recado(p, self.num, clave, &format!("contesta\t{}", si as u8), cuerpo); } }
    pub fn contesta(&mut self, si: bool) {
        let i = self.a;
        let Some(c) = self.p[i].cuadro.take() else { return };
        let cuerpo = if c.que == Pregunta::Escribe { c.campo.t().to_string() } else { String::new() };
        self.contesta_a(Quien { i, nueva: false }, &c.clave, si, cuerpo.as_bytes());
        if let Pregunta::Permiso(k) = c.que && !self.p[i].privada { let h = self.p[i].host(); self.sitios.cambia(&h, |s| s.permisos |= 1 << if si { k } else { k + 4 }); self.guarda_sitios(); }
        self.foco = Foco::Pagina;
        self.gesto = 0;
        self.manda_foco(true);
        self.cambia = true;
    }
    /// Elegir archivos: a la página se le da una copia, y solo de esos.
    fn elige_archivos(&mut self, q: Quien, clave: &str, acepta: &str, varios: bool) {
        let mut v = Vec::new();
        if q.i == self.a {
            let e = extensiones(acepta);
            v = if varios { dentro::elige_archivos(c"Elegir archivos", &e) } else { CString::new(e).ok().and_then(|e| elige_archivo(c"Elegir un archivo", &e)).into_iter().collect() };
        }
        let mut o = String::new();
        for (k, r) in v.iter().take(100).enumerate() {
            let n = limpio(r.rsplit('/').next().unwrap_or("archivo"));
            let d = format!("/rd/tmp/N{clave}-F{k}.{n}");
            if lee_t(r).is_some_and(|b| escribe_paso(&d, &b)) { o.push_str(&d); o.push('\n'); }
        }
        // el diálogo ha podido tardar: la página puede haberse ido
        self.contesta_a(q, clave, !o.is_empty(), o.as_bytes());
        self.recoge();
    }
    fn menu_pagina(&mut self, enlace: &str, img: &str, escribe: bool, texto: String) {
        let (i, x, y) = (self.a, self.raton.0, self.raton.1);
        let nada = || (String::new(), "", Orden::Nada);
        let mut v: Vec<(String, &'static str, Orden)> = Vec::new();
        let interna = self.p[i].interna();
        if parte(enlace).is_some() { v.extend([(t(c"Abrir el enlace en otra pestaña").to_string(), "", Orden::AbreFondo(enlace.into())), (t(c"Abrir el enlace en privado").into(), "", Orden::AbrePrivada(enlace.into())), (t(c"Copiar el enlace").into(), "", Orden::Copia(enlace.into())), nada()]); }
        if !img.is_empty() {
            if parte(img).is_some() { v.push((t(c"Abrir la imagen en otra pestaña").into(), "", Orden::AbreFondo(img.into()))); }
            v.extend([(t(c"Guardar la imagen").into(), "", Orden::GuardaImagen), (t(c"Copiar la imagen").into(), "", Orden::CopiaImagen), nada()]);
        }
        if escribe { v.extend([(t(c"Cortar").into(), "Ctrl+X", Orden::Cortar), (t(c"Copiar").into(), "Ctrl+C", Orden::Copiar), (t(c"Pegar").into(), "Ctrl+V", Orden::Pegar), (t(c"Elegir todo").into(), "Ctrl+A", Orden::EligeTodo)]); }
        else if !texto.is_empty() {
            let corto: String = texto.chars().take(22).collect();
            let q = format!("{} «{}{}»", t(c"Buscar"), corto.replace('\n', " "), if corto.len() < texto.len() { "…" } else { "" });
            v.extend([(t(c"Copiar").into(), "Ctrl+C", Orden::Copiar), (q, "", Orden::AbreFondo(busqueda(&texto.chars().take(200).collect::<String>(), self.aj.buscador, ["es", "en", "de"][idioma()])))]);
        }
        if v.is_empty() || (!escribe && texto.is_empty() && img.is_empty() && enlace.is_empty()) {
            if self.p[i].rec.hay_atras() { v.push((t(c"Atrás").into(), "Alt+←", Orden::Atras)); }
            if self.p[i].rec.hay_adelante() { v.push((t(c"Adelante").into(), "Alt+→", Orden::Adelante)); }
            v.push((t(c"Volver a cargar").into(), "F5", Orden::Recarga));
            if !interna { v.extend([nada(), (t(c"Poner o quitar el marcador").into(), "Ctrl+D", Orden::Estrella), (t(c"Vista de lectura").into(), "F9", Orden::Lectura), (t(c"Imprimir").into(), "Ctrl+P", Orden::Imprime)]); }
            v.extend([nada(), (t(c"Elegir todo").into(), "Ctrl+A", Orden::EligeTodo)]);
        }
        while v.last().is_some_and(|x| x.0.is_empty()) { v.pop(); }
        self.menu = Some(Menu { x, y, v, sobre: None });
        self.cambia = true;
    }

    // -------------------------------------------------------------------------------------------- las páginas propias
    fn abre_html(&mut self, i: usize, u: &str, html: String, modo: Modo) { self.abre(i, Pedido { cuerpo: html.into_bytes(), ..Pedido::a(u, ES_HTML | INTERNA | GESTO) }, modo); }
    /// `flamboyan:algo`, escrito en la barra o pulsado en una página propia.
    pub fn abre_interna(&mut self, i: usize, p: Pedido, modo: Modo) {
        let r = p.url["flamboyan:".len()..].to_string();
        let q = parametro(&r, "q").unwrap_or_default();
        let ahora = segundos();
        let html = match r.split('?').next().unwrap_or("") {
            "" | "inicio" => { let pr = self.p[i].privada; internas::inicio(&self.h, &self.m, ahora, pr, self.aj.buscador, self.perdidas.len()) }
            "historial" => internas::historial(&self.h, &q, ahora),
            "marcadores" => internas::marcadores(&self.m, &q),
            "descargas" => internas::descargas(&descargas::lista(), ahora_ms()),
            "ajustes" => internas::ajustes(&self.aj),
            "acerca" => internas::acerca(),
            _ => { self.orden_interna(i, &r); return; }
        };
        let u = if r.is_empty() { "flamboyan:inicio".to_string() } else { format!("flamboyan:{r}") };
        self.p[i].fallo = None;
        self.abre_html(i, &u, html, modo);
    }
    fn orden_interna(&mut self, i: usize, r: &str) {
        let orden = r.split('?').next().unwrap_or("");
        let u = parametro(r, "u").unwrap_or_default();
        let n: u32 = parametro(r, "i").and_then(|x| x.parse().ok()).unwrap_or(0);
        let ahora = segundos();
        let host = parte(&u).map_or(String::new(), |d| d.host);
        // las que cambian algo vuelven a la misma página
        match orden {
            "inicio" | "historial" | "marcadores" | "descargas" | "ajustes" | "acerca" => { let misma = self.p[i].url.split('?').next() == Some(&format!("flamboyan:{orden}")); return self.abre(i, Pedido::a(&format!("flamboyan:{r}"), GESTO), if misma { Modo::Reemplaza } else { Modo::Nueva }); }
            "ir" => { let q = parametro(r, "q").unwrap_or_default(); if i == self.a { self.va(&q); } return; }
            "recupera" => { let v = core::mem::take(&mut self.perdidas); let id = self.p[i].id; self.recupera(v, 0); if let Some(k) = self.cual(id) { self.cierra(k); } return; }
            "reintenta" => return self.recarga(i),
            "acepta" => { if !host.is_empty() && !self.excepciones.contains(&host) { self.excepciones.push(host); } return self.recarga(i); }
            "sin-escudo" => { self.sitios.cambia(&host, |s| s.sin_escudo = true); self.guarda_sitios(); return self.recarga(i); }
            "olvida" => { self.h.olvida(&u); let q = parametro(r, "q").unwrap_or_default(); return self.abre(i, Pedido::a(&format!("flamboyan:historial{}", if q.is_empty() { String::new() } else { format!("?q={}", ru_navega::direccion::codifica(&q)) }), GESTO), Modo::Reemplaza); }
            "olvida-hora" => self.h.olvida_desde(ahora.saturating_sub(3600)),
            "olvida-hoy" => self.h.olvida_desde(ahora / 86400 * 86400),
            "olvida-todo" => { if !confirma(c"Flamboyán", t(c"¿Borro todo el historial?")) { return self.recoge(); } self.h.olvida_desde(0); }
            "quita" => self.m.quita(&u),
            "a-la-barra" => { if let Some(m) = self.m.v.iter_mut().find(|m| m.url == u) { m.barra = !m.barra; self.m.cambiados = true; } }
            "exporta" => { let f = format!("{}/marcadores.html", documentos().c().to_str().unwrap_or("/sys")); if let Some(f) = elige_guardar(c"Guardar los marcadores", c"html", &f) { if guarda_t(&f, self.m.a_html().as_bytes()) { self.di(t(c"Marcadores guardados")); } else { self.di(t(c"No se ha podido guardar")); } } return self.recoge(); }
            "importa" => { if let Some(b) = elige_archivo(c"Marcadores de otro navegador (HTML)", c"html,htm").and_then(|f| lee_t(&f)) { let n = self.m.de_html(&String::from_utf8_lossy(&b)); self.di(&format!("{}: {n}", t(c"Marcadores nuevos"))); } self.recoge(); }
            "ajusta" => {
                let (k, v) = (parametro(r, "k").unwrap_or_default(), parametro(r, "v").unwrap_or_default());
                if k == "inicio" && !v.trim().is_empty() && !matches!(entiende(&v, 0), Escrito::Direccion { .. } | Escrito::Interna(_)) { self.di(t(c"Eso no es una dirección")); return; }
                if self.aj.pon(&k, &v) { self.guarda_ajustes(); }
                if k == "historial" && v == "0" { self.perdidas.clear(); }
                for k in 0..self.p.len() { self.mide(k); }
            }
            "olvida-sitios" => { if confirma(c"Flamboyán", t(c"Se cierran las sesiones que tengas abiertas en las páginas. ¿Borro las cookies y los datos de todos los sitios?")) { self.olvida_sitios(); self.di(t(c"Borrado")); } return self.recoge(); }
            "olvida-permisos" => { self.sitios = Sitios::default(); self.excepciones.clear(); self.guarda_sitios(); self.di(t(c"Olvidado")); return; }
            "carpeta" => { abre_ruta(&descargas::carpeta_descargas()); return; }
            "limpia-bajadas" => descargas::limpia(),
            "abre-bajada" => { if let Some(b) = descargas::cual(n) { abre_ruta(&b.ruta); } return; }
            "para-bajada" => descargas::para(n),
            "otra-bajada" => { if let Some(b) = descargas::cual(n) { self.baja(&b.url, &b.nombre, "", "", false); } }
            _ => { self.di(t(c"Esa página no existe")); return self.abre(i, Pedido::a("flamboyan:inicio", GESTO), Modo::Nueva); }
        }
        let p = self.p[i].url.clone();
        if self.p[i].interna() && !p.is_empty() { self.abre(i, Pedido::a(&p, GESTO), Modo::Recarga); }
        self.cambia = true;
    }
}
fn t_url(p: &Pestana) -> String { p.url.clone() }
/// El mismo que dicen las páginas (`user/corola/pagina.c`).
const AGENTE: &str = concat!("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Flamboyan/", env!("RU_BASE"), " RuFlux");
fn descodifica_nombre(n: &str) -> String { if n.contains('%') { let s = legible(n); if s.contains('%') { descodifica(&s.replace('+', "%2B")) } else { s } } else { n.into() } }
fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) { let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for k in 0..4 { o.push(if k <= c.len() { T[(v >> (18 - 6 * k)) as usize & 63] as char } else { '=' }); } }
    o
}
/// De `accept` de un formulario a las extensiones del selector de archivos.
fn extensiones(a: &str) -> String {
    let mut o = Vec::new();
    for x in a.split(',').map(|x| x.trim().to_ascii_lowercase()) {
        match x.as_str() {
            "image/*" => o.extend(["png", "jpg", "jpeg", "gif", "bmp", "webp", "svg"].map(String::from)), "audio/*" => o.extend(["mp3", "wav"].map(String::from)), "video/*" => o.extend(["mp4", "webm", "avi"].map(String::from)),
            "image/jpeg" => o.extend(["jpg", "jpeg"].map(String::from)), "text/plain" => o.push("txt".into()), "" => {}
            _ => if let Some(e) = x.strip_prefix('.') { o.push(e.chars().filter(|c| c.is_ascii_alphanumeric()).collect()); } else if let Some((_, e)) = x.split_once('/') { let e: String = e.chars().filter(|c| c.is_ascii_alphanumeric()).collect(); if e.len() < 6 { o.push(e); } },
        }
    }
    o.join(",")
}
