//! El teclado y el ratón: qué es para la ventana y qué para la página.
use super::pinta::dentro;
use super::*;

const MAYUS: u32 = 1;
const CTRL: u32 = 2;
const ALT: u32 = 4;
impl Nav {
    pub fn evento(&mut self, e: Evento) {
        match e.tipo {
            CERRAR => { if descargas::en_marcha() > 0 && e.x == 0 && !confirma(c"Flamboyán", t(c"Hay descargas a medias. Si cierras, se pierden. ¿Cierro?")) { return; } self.sale = true; }
            DENTRO => self.de_dentro(e),
            CAMBIA => { for i in 0..self.p.len() { self.mide(i); } self.menu = None; self.cambia = true; }
            REDIBUJA => self.cambia = true,
            FOCO | DESFOCO => { if let Some(v) = self.p.get(self.a).and_then(|p| p.viva.as_ref()) && (e.tipo == DESFOCO || self.foco == Foco::Pagina) { manda(v.win, &e); } if e.tipo == DESFOCO && self.menu.is_some() { self.menu = None; self.cambia = true; } }
            SALE => { self.raton = (-1, -1); if self.sobre.take().is_some() { self.cambia = true; } if core::mem::take(&mut self.en_pagina) { self.a_la_de_dentro(&e); } }
            TECLA => if !self.tecla(&e) { self.gesto = ahora_ms(); self.a_la_de_dentro(&e); },
            SUELTA_TECLA => if self.foco == Foco::Pagina { self.a_la_de_dentro(&e); },
            PULSA => self.pulsa(e),
            SUELTA => { self.arrastra = None; if core::mem::take(&mut self.tira) { self.pasa_raton(e); } }
            MUEVE => self.mueve(e),
            RUEDA | DESLIZA => {
                let (x, y) = if e.tipo == RUEDA { (e.x, e.y) } else { self.raton };
                if let Some(m) = &self.menu { let _ = m; return; }
                if e.mods & CTRL != 0 && e.tipo == RUEDA { return self.zoom((e.tecla as i32).signum()); }
                if self.sobre_pagina(x, y) { if e.tipo == RUEDA { self.pasa_raton(e); } else { self.a_la_de_dentro(&e); } }
            }
            _ => {}
        }
    }
    fn a_la_de_dentro(&self, e: &Evento) { if let Some(v) = self.p.get(self.a).and_then(|p| p.viva.as_ref()) && v.win > 0 && self.p[self.a].cuadro.is_none() { manda(v.win, e); } }
    fn pasa_raton(&mut self, mut e: Evento) { let (x, y, ..) = self.area(); e.x -= x; e.y -= y; self.a_la_de_dentro(&e); }
    /// Si ahí está la página, y no algo nuestro por encima.
    fn sobre_pagina(&self, x: i32, y: i32) -> bool { dentro(self.area(), x, y) && self.p[self.a].cuadro.is_none() && !self.zonas.iter().any(|z| dentro(z.0, x, y)) }
    fn mueve(&mut self, e: Evento) {
        self.raton = (e.x, e.y);
        if self.tira { return self.pasa_raton(e); }
        if let Some(i) = self.arrastra {
            if e.boton & 1 == 0 { self.arrastra = None; return; }
            if let Some(j) = self.zonas.iter().find_map(|z| match z.1 { Orden::Tab(j) if (z.0.0..z.0.0 + z.0.2).contains(&e.x) => Some(j), _ => None }) && j != i && self.p[i].fija == self.p[j].fija {
                let id = self.p[self.a].id;
                self.p.swap(i, j);
                self.a = self.cual(id).unwrap_or(0);
                self.arrastra = Some(j);
                self.cambia = true;
            }
            return;
        }
        let z = self.zonas.iter().rev().find(|z| dentro(z.0, e.x, e.y));
        if let (Some(m), Some((_, Orden::DelMenu(k)))) = (&mut self.menu, z.map(|z| (z.0, z.1.clone()))) && m.sobre != Some(k) { m.sobre = Some(k); self.cambia = true; }
        if let Some((_, Orden::Sugerencia(k))) = z.map(|z| (z.0, z.1.clone())) && self.elegida != Some(k) { self.elegida = Some(k); self.cambia = true; }
        let s = z.filter(|z| z.1 != Orden::Nada).map(|z| z.0);
        if s != self.sobre { self.sobre = s; self.cambia = true; }
        let en = self.sobre_pagina(e.x, e.y);
        if en { self.en_pagina = true; self.pasa_raton(e); } else if core::mem::take(&mut self.en_pagina) { self.a_la_de_dentro(&Evento::de(SALE)); }
    }
    fn pulsa(&mut self, e: Evento) {
        self.raton = (e.x, e.y);
        let z = self.zonas.iter().rev().find(|z| dentro(z.0, e.x, e.y)).cloned();
        if self.menu.is_some() {
            match z { Some((_, Orden::DelMenu(k))) => { let o = self.menu.take().map(|mut m| m.v.swap_remove(k).2); self.cambia = true; if let Some(o) = o { self.haz(o); } return; } Some((_, Orden::Nada)) => return, _ => { self.menu = None; self.cambia = true; if z.is_none() || matches!(z, Some((_, Orden::Menu))) { return; } } }
        }
        let Some((r, o)) = z else {
            if self.panel != Panel::Nada { self.panel = Panel::Nada; self.cambia = true; }
            if self.p[self.a].cuadro.is_some() || !dentro(self.area(), e.x, e.y) { return; }
            if self.foco != Foco::Pagina { self.a_la_pagina(); }
            self.gesto = ahora_ms();
            self.tira = true;
            // los botones de los lados del ratón: atrás y adelante
            if e.boton & 8 != 0 { return self.haz(Orden::Atras); }
            if e.boton & 16 != 0 { return self.haz(Orden::Adelante); }
            return self.pasa_raton(e);
        };
        let medio = e.boton & 4 != 0;
        let derecho = e.boton & 2 != 0;
        match o {
            Orden::Barra => {
                if self.foco != Foco::Barra { self.a_la_barra(); } else { let mut e = e; e.x = e.x.max(r.0 + 1); let mut b = core::mem::replace(&mut self.barra, CampoLargo::nuevo()); let antes = b.t().to_string(); b.pulsa(&mut self.v, &e); if b.t() != antes { self.tocada = true; } self.barra = b; if self.tocada && derecho { self.sugiere(); } }
                self.panel = Panel::Nada;
                self.cambia = true;
            }
            Orden::CampoBusca => { self.manda_foco(false); self.foco = Foco::Busca; if let Some(mut b) = self.busca.take() { b.pulsa(&mut self.v, &e); self.busca = Some(b); } self.cambia = true; }
            Orden::CampoCuadro => { if let Some(mut c) = self.p[self.a].cuadro.take() { c.campo.pulsa(&mut self.v, &e); self.p[self.a].cuadro = Some(c); } self.cambia = true; }
            Orden::Tab(i) if medio => self.cierra(i),
            Orden::Tab(i) if derecho => self.menu_tab(i, e.x, e.y),
            Orden::Tab(i) => { if i != self.a { self.ve_a(i); } self.arrastra = Some(i); }
            Orden::Marcador(i) if medio || e.mods & CTRL != 0 => { if let Some(m) = self.en_barra(i) { self.haz(Orden::AbreFondo(m.url)); } }
            Orden::Marcador(i) if derecho => { if let Some(m) = self.en_barra(i) { self.menu = Some(Menu { x: e.x, y: e.y, sobre: None, v: alloc::vec![(t(c"Abrir en otra pestaña").into(), "", Orden::AbreFondo(m.url.clone())), (t(c"Abrir en privado").into(), "", Orden::AbrePrivada(m.url.clone())), (String::new(), "", Orden::Nada), (t(c"Quitar el marcador").into(), "", Orden::QuitaMarcador(m.url))] }); self.cambia = true; } }
            Orden::Recarga if derecho || e.mods & MAYUS != 0 => self.haz(Orden::Recarga),
            o => self.haz(o),
        }
    }
    pub fn en_barra(&self, i: usize) -> Option<ru_navega::marcadores::Marcador> { self.m.v.iter().filter(|m| m.barra).nth(i).cloned() }

    /// Las teclas de la ventana. `false`: es para la página.
    fn tecla(&mut self, e: &Evento) -> bool {
        let (c, m, a, k) = (e.mods & CTRL != 0, e.mods & MAYUS != 0, e.mods & ALT != 0, e.tecla);
        if let Some(n) = &mut self.menu {
            let hay: Vec<usize> = (0..n.v.len()).filter(|&i| !n.v[i].0.is_empty()).collect();
            let p = n.sobre.and_then(|s| hay.iter().position(|&h| h == s));
            match k {
                0x29 => self.menu = None,
                0x51 => n.sobre = Some(hay[p.map_or(0, |p| (p + 1) % hay.len())]),
                0x52 => n.sobre = Some(hay[p.map_or(hay.len() - 1, |p| (p + hay.len() - 1) % hay.len())]),
                0x28 | 0x58 => if let Some(s) = n.sobre { let o = n.v.swap_remove(s).2; self.menu = None; self.haz(o); },
                _ => {}
            }
            self.cambia = true;
            return true;
        }
        // las de siempre, esté donde esté el foco
        let o = match k {
            0x17 if c && m => Some(Orden::Reabre), 0x17 if c => Some(Orden::NuevaTab), 0x1A | 0x3D if c => Some(Orden::CierraTab(self.a)),
            0x13 if c && m => Some(Orden::NuevaPrivada), 0x11 if c && m => Some(Orden::NuevaPrivada), 0x11 if c => Some(Orden::NuevaTab), 0x13 if c => Some(Orden::Imprime),
            0x0F if c => Some(Orden::Barra), 0x0E if c => Some(Orden::Barra), 0x3F => Some(Orden::Barra), 0x07 if a => Some(Orden::Barra), 0x07 if c => Some(Orden::Estrella),
            0x0B if c => Some(Orden::Interna("historial")), 0x05 | 0x12 if c && m => Some(Orden::Interna("marcadores")), 0x0D if c => Some(Orden::Interna("descargas")), 0x09 if c => Some(Orden::Buscar),
            0x3C => Some(if self.busca.is_some() { Orden::Busca(if m { -1 } else { 1 }) } else { Orden::Buscar }), 0x0A if c => Some(Orden::Busca(if m { -1 } else { 1 })),
            0x3E => Some(Orden::Recarga), 0x15 if c => Some(Orden::Recarga), 0x44 => Some(Orden::Completa), 0x42 => Some(Orden::Lectura),
            0x50 if a => Some(Orden::Atras), 0x4F if a => Some(Orden::Adelante), 0x4A if a => Some(Orden::Casa),
            0x2E | 0x57 if c => Some(Orden::Zoom(1)), 0x2D | 0x56 | 0x38 if c => Some(Orden::Zoom(-1)), 0x27 | 0x62 if c => Some(Orden::Zoom(0)),
            0x2B if c => Some(Orden::Avanza(if m { -1 } else { 1 })), 0x4B if c => Some(Orden::Avanza(-1)), 0x4E if c => Some(Orden::Avanza(1)),
            0x1E..=0x25 if c && !a => { let i = (k - 0x1E) as usize; if i < self.p.len() { self.ve_a(i); } return true; } 0x26 if c && !a => { self.ve_a(self.p.len() - 1); return true; }
            _ => None,
        };
        if let Some(o) = o { self.haz(o); return true; }
        self.cambia = true;
        match self.foco {
            Foco::Pagina => {
                self.cambia = false;
                if k == 0x29 { if self.p[self.a].nueva.is_some() { self.recarga(self.a); } if self.panel != Panel::Nada { self.panel = Panel::Nada; self.cambia = true; return true; } if self.completa { self.pon_completa(false); } }
                // la página no llega al portapapeles: se le da lo que hay, y luego la tecla
                if (c && k == 0x19) || (m && k == 0x49) { self.da_portapapeles(); }
                false
            }
            Foco::Barra => {
                match k {
                    0x29 => { if self.sug.is_empty() && !self.tocada { self.a_la_pagina(); } else { self.tocada = false; self.sug.clear(); self.escribe_barra(); self.barra.elige_todo(); } }
                    0x28 | 0x58 => {
                        if c { let s = self.barra.t().trim().to_string(); if !s.is_empty() && !s.contains(['.', ' ', '/']) { self.tocada = false; self.va(&format!("www.{s}.com")); return true; } }
                        let k = self.elegida.or_else(|| (matches!(self.sug.first(), Some(Sugerencia { icono: pinta::Icono::Globo, .. }))).then_some(0));
                        if let Some(k) = k && k < self.sug.len() { self.elige_sugerencia(k); } else { let s = self.barra.t().to_string(); self.tocada = false; if s.trim().is_empty() { self.a_la_pagina(); } else { self.va(&s); } }
                    }
                    0x51 | 0x52 if !self.sug.is_empty() => { let n = self.sug.len(); self.elegida = Some(match (self.elegida, k) { (None, 0x51) => 0, (None, _) => n - 1, (Some(i), 0x51) => (i + 1) % n, (Some(i), _) => (i + n - 1) % n }); }
                    0x51 if self.sug.is_empty() => { self.sug = self.h.mejores(segundos(), 8).into_iter().map(|x| Sugerencia { icono: pinta::Icono::Reloj, texto: if x.titulo.is_empty() { x.url.clone() } else { x.titulo.clone() }, detalle: ru_navega::direccion::legible(&x.url), hace: Hace::Va(x.url.clone()) }).collect(); }
                    0x4C if m => if let Some(Sugerencia { hace: Hace::Va(u), .. }) = self.elegida.and_then(|i| self.sug.get(i)).cloned() { self.h.olvida(&u); self.sugiere(); },
                    _ => if self.barra.tecla(e) { self.tocada = true; self.sugiere(); },
                }
                true
            }
            Foco::Busca => {
                match k { 0x29 => self.haz(Orden::CierraBusca), 0x28 | 0x58 => self.haz(Orden::Busca(if m { -1 } else { 1 })), _ => if let Some(b) = &mut self.busca && b.tecla(e) { let s = b.t().to_string(); self.recado_a(self.a, "busca\t1\t0", s.as_bytes()); } }
                true
            }
            Foco::Cuadro => {
                let Some(q) = &mut self.p[self.a].cuadro else { self.foco = Foco::Pagina; return false };
                match k { 0x29 => self.contesta(false), 0x28 | 0x58 if q.que != Pregunta::Permiso(0) && !matches!(q.que, Pregunta::Permiso(_)) => self.contesta(true), _ if q.que == Pregunta::Escribe => { q.campo.tecla(e); } _ => {} }
                true
            }
        }
    }
    pub fn da_portapapeles(&mut self) {
        let s = pega();
        if s.is_empty() { if let Some(b) = pega_imagen() { return self.recado_a(self.a, "pegaimagen", &b); } }
        self.recado_a(self.a, "pega", s.as_bytes());
    }
    pub fn pon_completa(&mut self, si: bool) {
        if self.completa == si { return; }
        self.completa = si;
        self.v.orden(9, si as i64);
        self.panel = Panel::Nada;
        self.menu = None;
        for i in 0..self.p.len() { self.mide(i); }
        if si { self.di(t(c"Pantalla completa: se sale con Esc o F11")); }
        self.cambia = true;
    }

    /// Lo que hace cada botón, menú y atajo.
    pub fn haz(&mut self, o: Orden) {
        let i = self.a;
        self.cambia = true;
        match o {
            Orden::Nada | Orden::DelMenu(_) | Orden::CampoCuadro | Orden::CampoBusca => {}
            Orden::Tab(k) => self.ve_a(k),
            Orden::CierraTab(k) => self.cierra(k),
            Orden::NuevaTab => { let privada = self.p[i].privada; self.nueva(privada); }
            Orden::NuevaPrivada => self.nueva(true),
            Orden::Atras => self.salta(i, -1),
            Orden::Adelante => self.salta(i, 1),
            Orden::Recarga => self.recarga(i),
            Orden::Casa => { let u = if self.aj.inicio.is_empty() { "flamboyan:inicio".to_string() } else { self.aj.inicio.clone() }; self.tocada = false; self.va(&u); }
            Orden::Barra => { if self.completa { self.pon_completa(false); } self.a_la_barra(); }
            Orden::Estrella => {
                let p = &self.p[i];
                if p.interna() { return; }
                if self.m.esta(&p.url) { self.m.quita(&p.url); self.di(t(c"Marcador quitado")); } else if self.m.pon(&p.url, &p.titulo, true) { self.di(t(c"Marcador puesto en la barra")); }
                for k in 0..self.p.len() { self.mide(k); }
            }
            Orden::Escudo | Orden::Candado => self.panel = if self.panel == Panel::Escudo || self.p[i].interna() { Panel::Nada } else { Panel::Escudo },
            Orden::Descargas => self.panel = if self.panel == Panel::Descargas { Panel::Nada } else { Panel::Descargas },
            Orden::Menu => self.menu_grande(),
            Orden::Marcador(k) => if let Some(m) = self.en_barra(k) { self.tocada = false; self.a_la_pagina(); self.abre(i, Pedido::a(&m.url, GESTO), Modo::Nueva); },
            Orden::Sugerencia(k) => self.elige_sugerencia(k),
            Orden::Cuadro(si) => self.contesta(si),
            Orden::Busca(d) => if let Some(b) = &self.busca { let s = b.t().to_string(); self.recado_a(i, &format!("busca\t{d}\t0"), s.as_bytes()); },
            Orden::CierraBusca => { self.sin_busca(); self.p[i].hallado = (0, 0); self.a_la_pagina(); }
            Orden::Buscar => { if self.busca.is_none() { self.busca = Some(CampoLargo::nuevo()); self.mide(i); } self.manda_foco(false); self.foco = Foco::Busca; if let Some(b) = &mut self.busca { b.elige_todo(); } }
            Orden::Interna(r) => { self.panel = Panel::Nada; let u = format!("flamboyan:{r}"); if let Some(k) = self.p.iter().position(|p| p.url == u && !p.privada) { self.ve_a(k); self.recarga(k); return; } let k = if self.p[i].url == "flamboyan:inicio" && !self.p[i].privada { i } else { self.pestana(false, true) }; self.ve_a(k); self.abre(k, Pedido::a(&u, GESTO), Modo::Nueva); }
            Orden::Reabre => if let Some(g) = self.cerradas.pop() { let k = self.pestana(false, false); self.ve_a(k); self.abre(k, Pedido::a(&g.url, GESTO), Modo::Nueva); },
            Orden::Zoom(n) => self.zoom(n),
            Orden::Imprime => self.recado_a(i, "imprime", &[]),
            Orden::Lectura => { if self.p[i].lectura { self.recarga(i); } else if !self.p[i].interna() { self.recado_a(i, "lee", &[]); } }
            Orden::Completa => { let si = !self.completa; self.pon_completa(si); }
            Orden::Sale => self.sale = true,
            Orden::Abre(u) => self.abre(i, Pedido::a(&u, GESTO), Modo::Nueva),
            Orden::AbreFondo(u) => { let p = self.p[i].privada; let k = self.pestana(p, true); let r = self.pedido_desde(i, &u); self.abre(k, r, Modo::Nueva); }
            Orden::AbrePrivada(u) => { let k = self.pestana(true, false); self.ve_a(k); self.abre(k, Pedido::a(&u, GESTO), Modo::Nueva); }
            Orden::Copia(s) => { copia(&s); self.di(t(c"Copiado")); }
            Orden::Copiar | Orden::Cortar => { self.gesto = ahora_ms(); self.recado_a(i, if o == Orden::Copiar { "copia\t0" } else { "copia\t1" }, &[]); }
            Orden::Pegar => { self.da_portapapeles(); self.recado_a(i, "pegaYa", &[]); }
            Orden::EligeTodo => self.recado_a(i, "todo", &[]),
            Orden::GuardaImagen => { self.gesto = ahora_ms(); self.recado_a(i, "guardaImagen", &[]); }
            Orden::CopiaImagen => { self.gesto = ahora_ms(); self.recado_a(i, "copiaImagen", &[]); }
            Orden::Duplica(k) => { let (u, p) = (self.p[k].url.clone(), self.p[k].privada); let n = self.pestana(p, true); self.ve_a(n); self.abre(n, Pedido::a(&u, GESTO), Modo::Nueva); }
            Orden::Fija(k) => { let id = self.p[self.a].id; let mut p = self.p.remove(k); p.fija = !p.fija; let n = self.p.iter().take_while(|p| p.fija).count(); self.p.insert(n, p); self.a = self.cual(id).unwrap_or(0); }
            Orden::CierraOtras(k) => { let id = self.p[k].id; for x in self.p.iter().filter(|p| p.id != id && !p.fija).map(|p| p.id).collect::<Vec<_>>() { if let Some(k) = self.cual(x) { self.cierra(k); } } }
            Orden::QuitaMarcador(u) => { self.m.quita(&u); for k in 0..self.p.len() { self.mide(k); } }
            Orden::Firefox => { let u = self.p[i].url.clone(); if let Ok(u) = CString::new(u) { abre(c"/rd/bin/polen", &u); } }
            Orden::ProteccionSitio => { let h = self.p[i].host(); self.sitios.cambia(&h, |s| s.sin_escudo = !s.sin_escudo); self.guarda_sitios(); self.recarga(i); }
            Orden::GuionesSitio => { let h = self.p[i].host(); self.sitios.cambia(&h, |s| s.sin_guiones = !s.sin_guiones); self.guarda_sitios(); self.recarga(i); }
            Orden::PermisosSitio => { let h = self.p[i].host(); self.sitios.cambia(&h, |s| s.permisos = 0); self.guarda_sitios(); self.recarga(i); }
            Orden::DatosSitio => { let (h, p) = (sitio(&self.p[i].host()), self.p[i].privada); let d = self.carpeta_de(p, &h); borra_todo(&d); self.di(t(c"Borradas las cookies y los datos de este sitio")); self.recarga(i); }
            Orden::AbreBajada(n) => if let Some(b) = descargas::cual(n) { self.panel = Panel::Nada; abre_ruta(&b.ruta); },
            Orden::ParaBajada(n) => descargas::para(n),
            Orden::Avanza(d) => { let n = self.p.len() as i32; self.ve_a((i as i32 + d).rem_euclid(n) as usize); }
            Orden::CompletaDireccion(u) => { self.barra.pon(&u); self.tocada = true; }
        }
    }
    /// Un enlace abierto a mano desde la página: se dice de dónde viene.
    fn pedido_desde(&self, i: usize, u: &str) -> Pedido { let p = &self.p[i]; Pedido { refe: if p.interna() || p.url.starts_with("https:") && !u.starts_with("https:") { String::new() } else { p.url.clone() }, ..Pedido::a(u, GESTO) } }
    fn menu_tab(&mut self, i: usize, x: i32, y: i32) {
        let p = &self.p[i];
        let nada = || (String::new(), "", Orden::Nada);
        let mut v = alloc::vec![(t(c"Nueva pestaña").to_string(), "Ctrl+T", Orden::NuevaTab), nada(), (t(if p.fija { c"Soltar la pestaña" } else { c"Fijar la pestaña" }).into(), "", Orden::Fija(i))];
        if !p.interna() { v.push((t(c"Duplicar la pestaña").into(), "", Orden::Duplica(i))); }
        v.push(nada());
        v.push((t(c"Cerrar las demás").into(), "", Orden::CierraOtras(i)));
        if !self.cerradas.is_empty() { v.push((t(c"Abrir la última cerrada").into(), "Ctrl+Mayús+T", Orden::Reabre)); }
        v.push((t(c"Cerrar la pestaña").into(), "Ctrl+W", Orden::CierraTab(i)));
        self.menu = Some(Menu { x, y, v, sobre: None });
        self.cambia = true;
    }
    fn menu_grande(&mut self) {
        self.panel = Panel::Nada;
        let web = !self.p[self.a].interna();
        let nada = || (String::new(), "", Orden::Nada);
        let mut v = alloc::vec![(t(c"Nueva pestaña").to_string(), "Ctrl+T", Orden::NuevaTab), (t(c"Nueva pestaña privada").into(), "Ctrl+Mayús+P", Orden::NuevaPrivada)];
        if !self.cerradas.is_empty() { v.push((t(c"Abrir la última cerrada").into(), "Ctrl+Mayús+T", Orden::Reabre)); }
        v.extend([nada(), (t(c"Marcadores").into(), "Ctrl+Mayús+O", Orden::Interna("marcadores")), (t(c"Historial").into(), "Ctrl+H", Orden::Interna("historial")), (t(c"Descargas").into(), "Ctrl+J", Orden::Interna("descargas")), nada()]);
        if web {
            let z = self.sitios.de(&self.p[self.a].host()).zoom;
            v.extend([(t(c"Buscar en la página").into(), "Ctrl+F", Orden::Buscar), (t(if self.p[self.a].lectura { c"Salir de la vista de lectura" } else { c"Vista de lectura" }).into(), "F9", Orden::Lectura), (t(c"Imprimir").into(), "Ctrl+P", Orden::Imprime), nada(),
                (format!("{} ({z} %)", t(c"Aumentar")), "Ctrl++", Orden::Zoom(1)), (t(c"Reducir").into(), "Ctrl+-", Orden::Zoom(-1)), (t(c"Tamaño normal").into(), "Ctrl+0", Orden::Zoom(0))]);
            if hay_firefox() { v.extend([nada(), (t(c"Abrir en Firefox").into(), "", Orden::Firefox)]); }
        }
        v.extend([(t(c"Pantalla completa").into(), "F11", Orden::Completa), nada(), (t(c"Ajustes").into(), "", Orden::Interna("ajustes")), (t(c"Acerca de Flamboyán").into(), "", Orden::Interna("acerca")), nada(), (t(c"Salir").into(), "", Orden::Sale)]);
        self.menu = Some(Menu { x: self.v.ancho() - 6, y: ventana::TIRA + ventana::NAVE - 4, v, sobre: None });
        self.cambia = true;
    }
}
