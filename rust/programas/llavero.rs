//! Llavero: las contraseñas del administrador, cifradas y abiertas con su PIN. Los invitados no lo ven, y el núcleo no deja leer el archivo a ningún otro
//! programa (`kernel/sesion.c`). El cifrado, las fichas y el generador están en `rust/llavero`, con sus pruebas.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::ffi::CString;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use ru_llavero::caja::{Caja, Error, COSTE};
use ru_llavero::claves::{fuerza, genera, Receta};
use ru_llavero::csv;
use ru_llavero::fichas::{busca, junta, repasa, Aviso, Ficha};
use ru_programa::archivos::*;
use ru_programa::*;

const DAT: &str = "/sys/ZUNZUN/LLAVERO.DAT";
const NUE: &str = "/sys/ZUNZUN/LLAVERO.NUE";
const ANT: &str = "/sys/ZUNZUN/LLAVERO.ANT";
/// El escritorio lo deja al bloquear la pantalla.
const CIERRA: &str = "/rd/tmp/LLAVERO.CIERRA";
const LISTA: i32 = 290;
const FILA: i32 = 40;
/// Lo que dura una contraseña en el portapapeles.
const EN_PORTAPAPELES: u64 = 30_000;

enum Estado { /** sin PIN no hay llavero */ SinPin, /** todavía no hay archivo */ Nuevo, Cerrado, /** se cerró con otro PIN: hace falta aquel, y ya se sabe el de ahora */ Anterior(String), /** una copia que se trae de fuera */ Copia(Vec<u8>), Abierto }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Accion { Cifra(char), Borra, Busca, Fila(usize), Nueva, Todas, Repasar, Campo(usize), Ver, Copia(usize), Abre, Genera, Guarda, Quita, Favorita, Antes, Mas, Candado, Largo, Mayus, Cifras, Signos, Comoda, Otra, Usa }
struct Llavero {
    v: Ventana,
    estado: Estado,
    caja: Option<Caja>,
    pin: String,
    aviso: String,
    espera_hasta: u64,
    // la lista
    busca: Campo,
    ven: Vec<usize>,
    avisos: Vec<(usize, Aviso)>,
    repasando: bool,
    elegida: Option<usize>,
    es_nueva: bool,
    baja: i32,
    // la ficha: nombre, web, usuario, contraseña y notas
    campos: [Campo; 5],
    activo: Option<usize>,
    ver: bool,
    receta: Option<Receta>,
    propuesta: String,
    // pasa el tiempo
    tocado: u64,
    minutos: u64,
    limpia: Option<(u64, String)>,
    dicho: (u64, String),
    zonas: Vec<(i32, i32, i32, i32, Accion)>,
    agarra: Option<Accion>,
}
fn t(s: &'static core::ffi::CStr) -> &'static str { trad_t(s) }
fn registra(s: &str) { if let Ok(s) = CString::new(format!("[prueba] llavero: {s}")) { anota(&s); } }
const ROJO: u32 = 0xDC2626;
const AMBAR: u32 = 0xD97706;
const VERDE: u32 = 0x15803D;

impl Llavero {
    // ------------------------------------------------------------------ el archivo
    fn guarda(&mut self) -> bool {
        let Some(c) = &self.caja else { return false };
        let b = c.cierra(&mut azar);
        // primero la nueva, comprobada; luego se cambian los nombres. La anterior se queda de reserva
        if !guarda_t(NUE, &b) || lee_t(NUE).as_deref() != Some(&b) { self.dile(t(c"No se ha podido guardar el llavero")); return false; }
        borra(ANT);
        renombra(DAT, ANT);
        let r = renombra(NUE, DAT);
        sincroniza();
        registra(&format!("guardado, {} fichas", c.fichas.len()));
        r
    }
    /// El archivo; si se apagó a media faena, el que haya quedado entero.
    fn lee() -> Option<Vec<u8>> { [DAT, NUE, ANT].iter().find_map(|p| lee_t(p).filter(|b| b.starts_with(b"RULLAVE1"))) }
    fn dile(&mut self, s: &str) { self.dicho = (ahora_ms() + 4000, s.into()); }
    fn cierra(&mut self) {
        self.suelta();
        self.caja = None;
        self.olvida();
        self.busca.vacia();
        (self.estado, self.elegida, self.repasando, self.ven, self.avisos) = (Estado::Cerrado, None, false, Vec::new(), Vec::new());
        self.pin.clear();
        self.aviso.clear();
        registra("cerrado");
    }
    fn olvida(&mut self) { for c in &mut self.campos { c.olvida(); } self.propuesta.clear(); (self.receta, self.activo, self.ver, self.es_nueva) = (None, None, false, false); }
    /// Han escrito las cuatro cifras.
    fn con_pin(&mut self) {
        let pin = core::mem::take(&mut self.pin);
        self.aviso = t(c"Abriendo...").into();
        self.dibuja();
        self.aviso.clear();
        match core::mem::replace(&mut self.estado, Estado::Cerrado) {
            Estado::Copia(b) => {
                self.estado = Estado::Abierto;
                match Caja::abre(&b, &pin) {
                    Ok(mut x) => {
                        let v = core::mem::take(&mut x.fichas);
                        self.mete(v);
                    }
                    Err(Error::Pin) => { self.estado = Estado::Copia(b); self.aviso = t(c"Ese no es el PIN de la copia").into(); }
                    Err(Error::Roto) => self.dile(t(c"Ese archivo no es una copia del llavero, o está estropeado")),
                }
                return;
            }
            Estado::Anterior(ahora) => {
                match Self::lee().map(|b| Caja::abre(&b, &pin)) {
                    Some(Ok(mut c)) => { c.cambia_pin(&ahora, COSTE, &mut azar); self.abierto(c); self.guarda(); self.dile(t(c"El llavero se abre ya con tu PIN de ahora")); }
                    _ => { self.estado = Estado::Anterior(ahora); self.aviso = t(c"Con ese PIN tampoco se abre").into(); }
                }
                return;
            }
            Estado::Nuevo => self.estado = Estado::Nuevo,
            _ => {}
        }
        let nuevo = matches!(self.estado, Estado::Nuevo);
        let Ok(c) = CString::new(pin.as_str()) else { return };
        match pin_del_llavero(&c) {
            0 => {}
            r if r > 0 => { self.espera_hasta = ahora_ms() + r as u64 * 1000; self.aviso = t(c"Demasiados intentos").into(); registra("a esperar"); return; }
            _ => { self.aviso = t(c"PIN incorrecto").into(); registra("pin incorrecto"); return; }
        }
        if nuevo { self.caja = None; self.abierto(Caja::nueva(&pin, COSTE, &mut azar)); self.guarda(); return; }
        match Self::lee().map(|b| Caja::abre(&b, &pin)) {
            Some(Ok(c)) => self.abierto(c),
            Some(Err(Error::Pin)) => { self.estado = Estado::Anterior(pin); registra("hace falta el pin anterior"); }
            Some(Err(Error::Roto)) => self.aviso = t(c"El archivo del llavero está estropeado").into(),
            None => self.estado = Estado::Nuevo,
        }
    }
    fn abierto(&mut self, c: Caja) {
        registra(&format!("abierto, {} fichas", c.fichas.len()));
        self.caja = Some(c);
        self.estado = Estado::Abierto;
        borra(CIERRA);
        self.rehaz();
    }

    // ------------------------------------------------------------------ las fichas
    fn fichas(&self) -> &[Ficha] { self.caja.as_ref().map_or(&[], |c| &c.fichas) }
    fn rehaz(&mut self) {
        self.avisos = repasa(self.fichas(), segundos());
        self.ven = if self.repasando { self.avisos.iter().map(|a| a.0).collect() } else { busca(self.fichas(), self.busca.t()) };
    }
    fn cambiada(&self) -> bool {
        let vacia = Ficha::default();
        let f = self.elegida.and_then(|i| self.fichas().get(i)).unwrap_or(&vacia);
        (self.es_nueva || self.elegida.is_some()) && [&f.nombre, &f.web, &f.usuario, &f.clave, &f.notas].iter().zip(&self.campos).any(|(a, c)| corta_a(a, 255) != c.t())
    }
    fn elige(&mut self, i: Option<usize>) {
        self.suelta();
        self.olvida();
        self.elegida = i;
        if let Some(f) = i.and_then(|i| self.fichas().get(i)).cloned() { for (c, s) in self.campos.iter_mut().zip([&f.nombre, &f.web, &f.usuario, &f.clave, &f.notas]) { c.pon(s); } }
    }
    /// Antes de dejar una ficha a medias.
    fn suelta(&mut self) {
        if !self.cambiada() { return; }
        // vacía no se guarda; lo demás se pregunta, salvo que se cierre solo
        if self.campos.iter().all(|c| c.t().is_empty()) { return; }
        if confirma(c"Llavero", t(c"Has cambiado la ficha. ¿Guardar los cambios?")) { self.apunta(); }
    }
    fn apunta(&mut self) {
        let ahora = segundos();
        let [nombre, web, usuario, clave, notas] = [0, 1, 2, 3, 4].map(|i| String::from(self.campos[i].t()));
        let Some(c) = &mut self.caja else { return };
        let i = match self.elegida { Some(i) if !self.es_nueva => i, _ => { c.fichas.push(Ficha { creada: ahora, cambiada: ahora, ..Ficha::default() }); c.fichas.len() - 1 } };
        let f = &mut c.fichas[i];
        // si no cabía entero en la casilla y no se ha tocado, se queda como estaba
        for (a, n) in [(&mut f.nombre, nombre), (&mut f.web, web), (&mut f.usuario, usuario), (&mut f.notas, notas)] { if corta_a(a, 255) != n { *a = n; } }
        if corta_a(&f.clave, 255) != clave { f.pon_clave(&clave, ahora); }
        (self.elegida, self.es_nueva, self.ver) = (Some(i), false, false);
        if self.guarda() { self.dile(t(c"Guardado")); }
        self.rehaz();
    }
    fn mete(&mut self, v: Vec<Ficha>) {
        let Some(c) = &mut self.caja else { return };
        let (a, b, d) = junta(&mut c.fichas, v, segundos());
        registra(&format!("traidas: {a} nuevas, {b} cambiadas, {d} iguales"));
        self.guarda();
        self.rehaz();
        let s = format!("{}: {a}. {}: {b}. {}: {d}", t(c"Nuevas"), t(c"Con otra contraseña"), t(c"Ya estaban"));
        self.dile(&s);
    }
    fn copia(&mut self, s: String) {
        copia(&s);
        self.limpia = Some((ahora_ms() + EN_PORTAPAPELES, s));
        self.dile(t(c"Copiada. Se borra del portapapeles en 30 segundos"));
        registra("copiada");
    }

    // ------------------------------------------------------------------ dibujo
    fn zona(&mut self, x: i32, y: i32, w: i32, h: i32, a: Accion) { self.zonas.push((x, y, w, h, a)); }
    fn boton(&mut self, (x, y, w, h): (i32, i32, i32, i32), s: &'static core::ffi::CStr, a: Accion, estado: i32) { self.v.boton(x, y, w, h, s, estado); self.zona(x, y, w, h, a); }
    fn centra(&mut self, y: i32, s: &str, c: u32, negrita: bool) { let x = (self.v.ancho() - letras(s) * 8) / 2; if negrita { self.v.escribe_negrita(x, y, s, c) } else { self.v.escribe(x, y, s, c) } }
    fn candado(&mut self, x: i32, y: i32, abierto: bool) {
        let c = colores();
        for r in 15..20 { self.v.aro(x, y + if abierto { -8 } else { 0 }, r, c.apagado); }
        self.v.rect(x - 21, y + 1, 43, 26, colores().blanco);
        self.v.cuadro((x - 26, y, 52, 40), 6, c.acc, c.acc2, None, (0, 9999));
        self.v.circulo(x, y + 16, 5, 0xFFFFFF);
        self.v.rect(x - 2, y + 18, 5, 12, 0xFFFFFF);
    }
    fn dibuja_puerta(&mut self) {
        let c = colores();
        let (w, h) = (self.v.ancho(), self.v.alto());
        self.v.rect(0, 0, w, h, c.blanco);
        self.candado(w / 2, 46, false);
        let (titulo, texto) = match &self.estado {
            Estado::SinPin => (t(c"Primero hace falta un PIN"), t(c"El llavero se abre con el PIN del administrador, y este equipo no lo tiene puesto. Ponlo en el menú Inicio: pulsa tu nombre, arriba, y Cambiar PIN.")),
            Estado::Nuevo => (t(c"Un llavero para tus contraseñas"), t(c"Se guardan cifradas en este sistema y solo se abren con tu PIN de administrador. Los invitados no ven este programa. Escribe tu PIN para crearlo.")),
            Estado::Anterior(_) => (t(c"El llavero se cerró con otro PIN"), t(c"Tu PIN es correcto, pero el llavero todavía se abre con el que tenías cuando lo cerraste. Escríbelo una vez y pasará a abrirse con el de ahora.")),
            Estado::Copia(_) => (t(c"El PIN de la copia"), t(c"Escribe el PIN que tenías al guardar esa copia del llavero.")),
            _ => (t(c"Escribe tu PIN"), ""),
        };
        self.centra(100, titulo, c.texto, true);
        let mut y = 124;
        for l in parte(texto, (w - 80).min(560) / 8) { self.centra(y, l, c.apagado, false); y += 18; }
        if matches!(self.estado, Estado::SinPin) { return; }
        // las cuatro casillas
        y = y.max(150) + 8;
        for k in 0..4 {
            let x = w / 2 - 98 + k * 52;
            self.v.cuadro((x, y, 40, 44), 6, c.panel, c.panel, Some(if self.pin.len() as i32 == k { c.acc } else { c.apagado }), (0, 9999));
            if k < self.pin.len() as i32 { self.v.circulo(x + 20, y + 22, 7, c.texto); }
        }
        y += 54;
        let falta = self.espera_hasta.saturating_sub(ahora_ms()).div_ceil(1000);
        let a = if falta > 0 { format!("{}. {} {falta} s", t(c"Demasiados intentos"), t(c"Espera")) } else { self.aviso.clone() };
        self.centra(y, &a, if self.aviso == t(c"Abriendo...") { c.apagado } else { ROJO }, false);
        y += 24;
        for (k, s) in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "", "0", "<"].into_iter().enumerate() {
            if s.is_empty() { continue; }
            let (x, yy) = (w / 2 - 93 + k as i32 % 3 * 64, y + k as i32 / 3 * 44);
            if yy + 38 > h { break; }
            if let Ok(s) = CString::new(s) { self.v.boton_t(x, yy, 58, 38, &s); }
            self.zona(x, yy, 58, 38, match s.chars().next() { Some('<') | None => Accion::Borra, Some(c) => Accion::Cifra(c) });
        }
    }
    fn dibuja_lista(&mut self) {
        let c = colores();
        let h = self.v.alto();
        self.v.rect(0, 0, LISTA, h, c.panel);
        self.v.rect(LISTA, 0, 1, h, mezcla(c.panel, c.apagado, 90));
        self.busca.dibuja(&mut self.v, (10, 10, LISTA - 20, 26), self.activo == Some(9), false);
        self.zona(10, 10, LISTA - 20, 26, Accion::Busca);
        if self.busca.t().is_empty() && self.activo != Some(9) { self.v.escribe(18, 15, t(c"Buscar"), c.apagado); }
        let n = self.fichas().len();
        for (k, s, a, puesto) in [(0, format!("{} ({n})", t(c"Todas")), Accion::Todas, !self.repasando), (1, format!("{} ({})", t(c"Repasar"), self.avisos.len()), Accion::Repasar, self.repasando)] {
            let x = 10 + k * 136;
            self.v.escribe(x + 6, 46, &s, if puesto { c.acc } else { c.apagado });
            if puesto { self.v.rect(x + 6, 64, letras(&s) * 8, 2, c.acc); }
            self.zona(x, 42, 130, 26, a);
        }
        let (y0, y1) = (72, h - 48);
        let caben = (y1 - y0) / FILA;
        self.baja = self.baja.clamp(0, (self.ven.len() as i32 - caben).max(0));
        for k in 0..caben.min(self.ven.len() as i32 - self.baja) {
            let i = self.ven[(k + self.baja) as usize];
            let (y, f) = (y0 + k * FILA, &self.fichas()[i]);
            let (nombre, usuario, fav) = (f.titulo(), f.usuario.clone(), f.favorita);
            let puesta = self.elegida == Some(i) && !self.es_nueva;
            if puesta { self.v.cuadro((6, y, LISTA - 12, FILA - 2), 6, c.acc, c.acc, None, (0, 9999)); }
            let color = [0x0E7490, 0x7C3AED, 0xBE185D, 0xB45309, 0x15803D, 0x1D4ED8, 0xB91C1C][nombre.bytes().map(usize::from).sum::<usize>() % 7];
            self.v.circulo(28, y + 19, 14, color);
            self.v.escribe_negrita(24, y + 11, &nombre.chars().next().unwrap_or('?').to_uppercase().to_string(), 0xFFFFFF);
            self.v.escribe_negrita(50, y + 3, &corta(&nombre, 26), if puesta { 0xFFFFFF } else { c.texto });
            let av = self.avisos.iter().find(|a| a.0 == i).map(|a| a.1).filter(|_| self.repasando);
            let (s, cc) = match av { Some(Aviso::Repetida) => (t(c"Repetida en otro sitio"), ROJO), Some(Aviso::Debil) => (t(c"Fácil de adivinar"), ROJO), Some(Aviso::Vieja) => (t(c"Tiene más de dos años"), AMBAR), None => (usuario.as_str(), c.apagado) };
            self.v.escribe(50, y + 20, &corta(s, 28), if puesta { 0xFFFFFF } else { cc });
            if fav { self.v.escribe(LISTA - 24, y + 3, "♥", if puesta { 0xFFFFFF } else { ROJO }); }
            self.zona(6, y, LISTA - 12, FILA, Accion::Fila(i));
        }
        if self.ven.is_empty() {
            let s = if n == 0 { t(c"Aún no hay ninguna. Pulsa Nueva, o tráelas de tu navegador con Más.") } else if self.repasando { t(c"Todo bien: ni repetidas, ni fáciles, ni viejas.") } else { t(c"Ninguna con esas palabras.") };
            self.v.parrafo(18, y0 + 12, LISTA - 36, s, c.apagado);
        }
        self.boton((10, h - 40, 84, 30), c"Nueva", Accion::Nueva, 2);
        self.boton((100, h - 40, 70, 30), c"Más", Accion::Mas, 0);
        self.boton((LISTA - 94, h - 40, 84, 30), c"Cerrar", Accion::Candado, 0);
    }
    fn dibuja_ficha(&mut self) {
        let c = colores();
        let (w, h) = (self.v.ancho(), self.v.alto());
        let x = LISTA + 20;
        self.v.rect(LISTA + 1, 0, w - LISTA - 1, h, c.blanco);
        if self.dicho.0 > ahora_ms() { let s = self.dicho.1.clone(); self.v.escribe(x, h - 24, &corta(&s, (w - x) / 8 - 1), VERDE); }
        if self.elegida.is_none() && !self.es_nueva {
            self.candado(LISTA + (w - LISTA) / 2, 120, true);
            let y = self.v.parrafo(x + 20, 190, w - x - 60, t(c"Elige una ficha de la lista, o pulsa Nueva."), c.apagado);
            self.v.parrafo(x + 20, y + 12, w - x - 60, t(c"El PIN protege el llavero de quien use este equipo. Si alguien se lleva el pendrive y sabe del tema, cuatro cifras acaban cayendo: para eso, activa además Cifrado de datos en Configuración, con una frase larga."), c.apagado);
            return;
        }
        let i = self.elegida.filter(|_| !self.es_nueva);
        let titulo = i.map_or(t(c"Ficha nueva").into(), |i| self.fichas()[i].titulo());
        self.v.escribe_grande(x, 12, &corta(&titulo, (w - x - 110) / 16), c.texto, 2);
        if let Some(i) = i { let f = self.fichas()[i].favorita; self.boton((w - 104, 14, 90, 26), if f { c"Favorita ♥" } else { c"Favorita" }, Accion::Favorita, f as i32); }
        let cw = w - x - 20;
        let lado = [0, 70, 80, 80 + 60 + 82, 0];
        let mut y = 54;
        for (k, s) in [t(c"Nombre"), t(c"Página web"), t(c"Usuario o correo"), t(c"Contraseña"), t(c"Notas")].into_iter().enumerate() {
            self.v.escribe(x, y, s, c.apagado);
            let r = (x, y + 17, cw - lado[k], 28);
            self.campos[k].dibuja(&mut self.v, r, self.activo == Some(k), k == 3 && !self.ver);
            self.zona(r.0, r.1, r.2, r.3, Accion::Campo(k));
            let bx = x + r.2 + 6;
            match k {
                1 => self.boton((bx, r.1, 64, 28), c"Abrir", Accion::Abre, 0),
                2 => self.boton((bx, r.1, 74, 28), c"Copiar", Accion::Copia(2), 0),
                3 => {
                    self.boton((bx, r.1, 56, 28), if self.ver { c"Tapar" } else { c"Ver" }, Accion::Ver, 0);
                    self.boton((bx + 60, r.1, 74, 28), c"Copiar", Accion::Copia(3), 2);
                    self.boton((bx + 138, r.1, 78, 28), c"Generar", Accion::Genera, self.receta.is_some() as i32);
                    y += 22;
                    let f = String::from(self.campos[3].t());
                    self.barra(x, y + 28, cw, &f);
                }
                _ => {}
            }
            y += 52;
        }
        if self.receta.is_some() { self.dibuja_generador(x, y + 2, cw); y += 122; }
        else if let Some(i) = i {
            let f = &self.fichas()[i];
            let (a, b) = (f.cambiada, f.antes.len());
            self.v.escribe(x, y + 6, &format!("{} {}", t(c"Contraseña puesta el"), dia(a)), c.apagado);
            if b > 0 { self.boton((w - 170, y, 150, 26), c"Las de antes", Accion::Antes, 0); }
            y += 32;
        }
        let y = (y + 6).min(h - 62);
        let toca = self.cambiada();
        self.boton((x, y, 100, 32), c"Guardar", Accion::Guarda, if toca { 2 } else { 0 });
        self.boton((x + 108, y, 90, 32), if self.es_nueva { c"Dejarlo" } else { c"Borrar" }, Accion::Quita, 0);
    }
    /// Cuánto aguanta esa contraseña.
    fn barra(&mut self, x: i32, y: i32, w: i32, s: &str) {
        let c = colores();
        let f = fuerza(s) as i32;
        let (d, cc) = match f { _ if s.is_empty() => ("", c.apagado), 0..28 => (t(c"Se adivina enseguida"), ROJO), 28..45 => (t(c"Floja"), AMBAR), 45..70 => (t(c"Bien"), 0x65A30D), _ => (t(c"Muy buena"), VERDE) };
        let l = w - 180;
        self.v.rect(x, y + 5, l, 6, c.panel);
        self.v.rect(x, y + 5, l * f.min(90) / 90, 6, cc);
        self.v.escribe(x + l + 10, y, d, cc);
    }
    fn dibuja_generador(&mut self, x: i32, y: i32, w: i32) {
        let c = colores();
        let Some(r) = self.receta else { return };
        self.v.cuadro((x, y, w, 114), 6, c.panel, c.panel, Some(mezcla(c.panel, c.apagado, 90)), (0, 9999));
        let s = self.propuesta.clone();
        let n = (w - 20) / 8;
        self.v.escribe_negrita(x + 10, y + 8, &corta(&s, n), c.texto);
        self.barra(x + 10, y + 28, w - 20, &s);
        let l = format!("{}: {}", t(c"Letras"), r.largo);
        self.v.escribe(x + 10, y + 54, &l, c.texto);
        let (rx, rw) = (x + 110, 150);
        self.v.rect(rx, y + 60, rw, 4, c.apagado);
        self.v.circulo(rx + (r.largo as i32 - 8) * rw / 40, y + 62, 7, c.acc);
        self.zona(rx - 8, y + 50, rw + 16, 24, Accion::Largo);
        let mut bx = x + 10;
        for (s, a, si) in [(t(c"Mayúsculas"), Accion::Mayus, r.mayus), (t(c"Números"), Accion::Cifras, r.cifras), (t(c"Signos"), Accion::Signos, r.signos), (t(c"Fácil de leer"), Accion::Comoda, r.comoda)] {
            self.v.cuadro((bx, y + 86, 16, 16), 3, if si { c.acc } else { c.blanco }, if si { c.acc } else { c.blanco }, Some(c.apagado), (0, 9999));
            if si { self.v.linea(bx + 3, y + 94, bx + 6, y + 98, 0xFFFFFF); self.v.linea(bx + 6, y + 98, bx + 12, y + 90, 0xFFFFFF); }
            self.v.escribe(bx + 21, y + 86, s, c.texto);
            let an = 30 + letras(s) * 8;
            self.zona(bx, y + 82, an, 24, a);
            bx += an + 4;
        }
        self.boton((x + w - 158, y + 48, 70, 28), c"Otra", Accion::Otra, 0);
        self.boton((x + w - 82, y + 48, 72, 28), c"Usar", Accion::Usa, 2);
    }
    fn dibuja(&mut self) {
        self.zonas.clear();
        self.v.empieza(0);
        if matches!(self.estado, Estado::Abierto) { self.dibuja_lista(); self.dibuja_ficha(); } else { self.dibuja_puerta(); }
        self.v.presenta();
    }

    // ------------------------------------------------------------------ lo que se hace
    fn cifra(&mut self, c: char) {
        if matches!(self.estado, Estado::SinPin | Estado::Abierto) || self.espera_hasta > ahora_ms() { return; }
        self.aviso.clear();
        self.pin.push(c);
        if self.pin.len() == 4 { self.dibuja(); self.con_pin(); }
    }
    fn haz(&mut self, a: Accion, e: &Evento) {
        let derecho = e.boton & 2 != 0;
        match a {
            Accion::Cifra(c) => self.cifra(c),
            Accion::Borra => { self.pin.pop(); }
            Accion::Busca => { self.activo = Some(9); self.busca.pulsa(&mut self.v, e); self.rehaz(); }
            Accion::Fila(i) => {
                if self.elegida != Some(i) || self.es_nueva { self.elige(Some(i)); }
                if derecho {
                    self.dibuja();
                    let f = self.fichas()[i].clone();
                    match self.v.menu(e.x, e.y, &[c"Copiar usuario", c"Copiar contraseña", c"Abrir la página"]) { Some(0) => { copia(&f.usuario); self.dile(t(c"Usuario copiado")); } Some(1) => self.copia(f.clave), Some(2) => self.web(), _ => {} }
                }
            }
            Accion::Nueva => { self.elige(None); self.es_nueva = true; self.activo = Some(0); }
            Accion::Todas | Accion::Repasar => { self.repasando = a == Accion::Repasar; self.baja = 0; self.rehaz(); }
            Accion::Campo(k) => { self.activo = Some(k); self.campos[k].pulsa(&mut self.v, e); }
            Accion::Ver => self.ver = !self.ver,
            Accion::Copia(2) => { copia(self.campos[2].t()); self.dile(t(c"Usuario copiado")); }
            Accion::Copia(_) => { let s = self.campos[3].t().into(); self.copia(s); }
            Accion::Abre => self.web(),
            Accion::Genera => { if self.receta.is_some() { self.receta = None; } else { self.receta = Some(Receta::default()); self.otra(); } }
            Accion::Guarda => if self.cambiada() { self.apunta(); },
            Accion::Quita => if self.es_nueva { self.olvida(); self.elegida = None; } else if let Some(i) = self.elegida {
                let s = format!("{} «{}»? {}", t(c"¿Borrar la ficha"), self.fichas()[i].titulo(), t(c"No se puede deshacer."));
                if confirma(c"Llavero", &s) { if let Some(c) = &mut self.caja { c.fichas.remove(i); } self.olvida(); self.elegida = None; self.guarda(); self.rehaz(); }
            },
            Accion::Favorita => if let Some(i) = self.elegida { if let Some(c) = &mut self.caja { c.fichas[i].favorita = !c.fichas[i].favorita; } self.guarda(); self.rehaz(); },
            Accion::Antes => if let Some(i) = self.elegida {
                let v = self.fichas()[i].antes.clone();
                let n: Vec<CString> = v.iter().filter_map(|a| CString::new(format!("{} {}", t(c"Copiar la del"), dia(a.0))).ok()).collect();
                if let Some(k) = self.v.menu(e.x, e.y, &n.iter().map(|s| s.as_c_str()).collect::<Vec<_>>()) { self.copia(v[k].1.clone()); }
            },
            Accion::Mas => self.menu(e),
            Accion::Candado => self.cierra(),
            Accion::Largo | Accion::Mayus | Accion::Cifras | Accion::Signos | Accion::Comoda => {
                let w = self.v.ancho();
                let _ = w;
                if let Some(r) = &mut self.receta { match a { Accion::Mayus => r.mayus ^= true, Accion::Cifras => r.cifras ^= true, Accion::Signos => r.signos ^= true, Accion::Comoda => r.comoda ^= true, _ => r.largo = ((e.x - LISTA - 130) * 40 / 150 + 8).clamp(8, 48) as usize } }
                self.otra();
            }
            Accion::Otra => self.otra(),
            Accion::Usa => { let s = core::mem::take(&mut self.propuesta); self.campos[3].pon(&s); self.receta = None; self.ver = true; registra("usa la generada"); }
        }
    }
    fn otra(&mut self) { if let Some(r) = self.receta { self.propuesta = genera(r, &mut azar); } }
    fn web(&mut self) {
        let s = self.campos[1].t().trim();
        if s.is_empty() { return; }
        // solo páginas: nada de archivos ni otras cosas raras que vengan en una lista de fuera
        let s = if s.contains("://") { s.into() } else { format!("https://{s}") };
        if !(s.starts_with("https://") || s.starts_with("http://")) { self.dile(t(c"Eso no es una página web")); return; }
        if let Ok(s) = CString::new(s) { abre(c"/rd/bin/browser", &s); }
    }
    fn menu(&mut self, e: &Evento) {
        let m: [CString; 4] = [1, 2, 5, 10].map(|n| CString::new(format!("{}{} {n} min", if self.minutos == n { "* " } else { "  " }, t(c"Cerrar solo a los"))).unwrap_or_default());
        let r = self.v.menu(e.x, self.v.alto() - 40 - 26 * 7, &[c"Traer de un navegador (CSV)...", c"Guardar una copia cifrada...", c"Traer una copia cifrada...", &m[0], &m[1], &m[2], &m[3]]);
        match r {
            Some(0) => if let Some(p) = elige_archivo(c"Traer contraseñas (CSV)", c"csv,txt") { self.trae(&p); },
            Some(1) => {
                let f = fecha();
                let d = format!("{}/llavero-{}{:02}{:02}.rullave", documentos().c().to_str().unwrap_or("/sys"), f[0], f[1], f[2]);
                if let Some(p) = elige_guardar(c"Guardar una copia cifrada", c"rullave", &d) && let Some(b) = Self::lee() { let s = if guarda_t(&p, &b) { registra("copia guardada"); t(c"Copia guardada. Se abre con el PIN que tienes ahora") } else { t(c"No se ha podido guardar") }; self.dile(s); }
            }
            Some(2) => if let Some(p) = elige_archivo(c"Traer una copia cifrada", c"rullave") && let Some(b) = lee_t(&p) { self.elige(None); (self.estado, self.pin) = (Estado::Copia(b), String::new()); self.aviso.clear(); },
            Some(k) => { self.minutos = [1, 2, 5, 10][(k - 3).min(3)]; guarda_t("/sys/ZUNZUN/LLAVERO.MIN", self.minutos.to_string().as_bytes()); }
            None => {}
        }
    }
    fn trae(&mut self, p: &str) {
        let v = lee_t(p).and_then(|b| csv::fichas(&String::from_utf8_lossy(&b)));
        match v {
            Some(v) if !v.is_empty() => {
                self.mete(v);
                self.dibuja();
                if confirma(c"Llavero", t(c"Ya están en el llavero. Ese archivo CSV tiene tus contraseñas a la vista de cualquiera: ¿borrarlo del todo?")) { borra(p); sincroniza(); registra("csv borrado"); }
            }
            _ => self.dile(t(c"Ese archivo no tiene contraseñas que se puedan leer")),
        }
    }
    fn teclado(&mut self, e: &Evento) -> bool {
        if !matches!(self.estado, Estado::Abierto) {
            match (char::from_u32(e.letra).unwrap_or('\0'), &self.estado) {
                (c @ '0'..='9', _) => self.cifra(c),
                ('\u{8}' | '\u{7f}', _) => { self.pin.pop(); }
                ('\u{1b}', Estado::Copia(_)) => self.estado = Estado::Abierto,
                ('\u{1b}', _) => return false,
                _ => {}
            }
            return true;
        }
        match (e.letra, e.tecla, self.activo) {
            (27, ..) => { if self.activo.is_some() { self.activo = None; } else { self.cierra(); } }
            (6, ..) => self.activo = Some(9), // Ctrl+F
            (19, ..) => if self.cambiada() { self.apunta(); }, // Ctrl+S
            (9, _, a) if a != Some(9) && (self.elegida.is_some() || self.es_nueva) => { let atras = e.mods & 1 != 0; self.activo = Some(match a { Some(k) if atras => (k + 4) % 5, Some(k) => (k + 1) % 5, None => 0 }); }
            (10 | 13, _, Some(9)) => { if let Some(&i) = self.ven.first() { self.elige(Some(i)); } self.activo = None; }
            (10 | 13, _, Some(_)) => if self.cambiada() { self.apunta(); },
            (_, _, Some(9)) => if self.busca.tecla(e) { self.repasando = false; self.baja = 0; self.rehaz(); },
            (_, _, Some(k)) => { self.campos[k].tecla(e); }
            // con las flechas, por la lista
            (_, 0x51 | 0x52, None) => if !self.ven.is_empty() {
                let p = self.elegida.and_then(|i| self.ven.iter().position(|&x| x == i));
                let n = match p { None => 0, Some(p) if e.tecla == 0x51 => (p + 1).min(self.ven.len() - 1), Some(p) => p.saturating_sub(1) };
                let caben = (self.v.alto() - 120) / FILA;
                self.baja = self.baja.clamp(n as i32 - caben + 1, n as i32);
                self.elige(Some(self.ven[n]));
            },
            _ => {}
        }
        true
    }
    fn evento(&mut self, e: Evento) -> bool {
        match e.tipo {
            CERRAR => { if matches!(self.estado, Estado::Abierto) { self.suelta(); } return false; }
            PULSA => {
                self.tocado = ahora_ms();
                let a = self.zonas.iter().rev().find(|z| (z.0..z.0 + z.2).contains(&e.x) && (z.1..z.1 + z.3).contains(&e.y)).map(|z| z.4);
                self.agarra = a.filter(|&a| a == Accion::Largo);
                match a { Some(a) => self.haz(a, &e), None => self.activo = None }
                self.dibuja();
            }
            MUEVE => { self.tocado = ahora_ms(); if let Some(a) = self.agarra { self.haz(a, &e); self.dibuja(); } }
            SUELTA => self.agarra = None,
            RUEDA => { self.tocado = ahora_ms(); self.baja -= e.tecla as i32 * 2; self.dibuja(); }
            TECLA => { self.tocado = ahora_ms(); if !self.teclado(&e) { return false; } self.dibuja(); }
            REDIBUJA | CAMBIA => self.dibuja(),
            _ => {}
        }
        true
    }
    /// Lo que pasa solo: cerrarse si no se toca o si se bloquea la pantalla, y limpiar el portapapeles.
    fn repasa(&mut self) {
        let ahora = ahora_ms();
        limpia(&mut self.limpia, ahora);
        if matches!(self.estado, Estado::Abierto | Estado::Copia(_)) && (ahora > self.tocado + self.minutos * 60_000 || mira(CIERRA).is_some()) {
            // sin preguntar: puede que no haya nadie. Lo que estuviera a medias en una ficha con contraseña se guarda
            if self.cambiada() && !self.campos[3].t().is_empty() { self.apunta(); }
            self.elegida = None;
            self.olvida();
            self.cierra();
            borra(CIERRA);
            self.dibuja();
        }
        if self.espera_hasta > 0 { if ahora > self.espera_hasta { self.espera_hasta = 0; self.aviso.clear(); } self.dibuja(); }
        if self.dicho.0 > 0 && ahora > self.dicho.0 { self.dicho.0 = 0; self.dibuja(); }
    }
}
/// Quita del portapapeles la contraseña, si sigue siendo ella lo que hay.
fn limpia(l: &mut Option<(u64, String)>, ahora: u64) {
    if let Some((cuando, s)) = l && ahora > *cuando { if pega() == *s { copia(""); registra("portapapeles limpio"); } *l = None; }
}
/// Los primeros `n` bytes, sin partir una letra (lo que cabe en una casilla).
fn corta_a(s: &str, n: usize) -> &str { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } &s[..n] }

#[unsafe(no_mangle)]
extern "C" fn main(_: *const core::ffi::c_char) -> i32 {
    let s = Sistema::lee();
    let Some(v) = Ventana::nueva(c"Llavero", (s.ancho as i32 - 40).clamp(600, 860), (s.alto as i32 - 104).clamp(420, 540), CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let minutos = lee_t("/sys/ZUNZUN/LLAVERO.MIN").and_then(|b| String::from_utf8(b).ok()?.trim().parse().ok()).filter(|n| [1, 2, 5, 10].contains(n)).unwrap_or(2);
    let mut l = Llavero {
        v, estado: if !hay_pin() { Estado::SinPin } else if Llavero::lee().is_some() { Estado::Cerrado } else { Estado::Nuevo }, caja: None, pin: String::new(), aviso: String::new(), espera_hasta: 0,
        busca: Campo::nuevo("").con_sitio(80), ven: Vec::new(), avisos: Vec::new(), repasando: false, elegida: None, es_nueva: false, baja: 0,
        campos: core::array::from_fn(|_| Campo::nuevo("")), activo: None, ver: false, receta: None, propuesta: String::new(),
        tocado: ahora_ms(), minutos, limpia: None, dicho: (0, String::new()), zonas: Vec::new(), agarra: None,
    };
    l.dibuja();
    let (x, y) = l.v.en_pantalla(0, 0);
    registra(&format!("ventana en {x},{y}, {}", match l.estado { Estado::SinPin => "sin pin", Estado::Nuevo => "nuevo", _ => "cerrado" }));
    loop {
        if let Some(e) = l.v.espera(300) && !l.evento(e) { break; }
        l.repasa();
    }
    let mut queda = l.limpia.take();
    l.olvida();
    l.caja = None;
    l.v.cierra();
    // la contraseña que se copió no se queda en el portapapeles aunque se cierre la ventana
    while queda.is_some() { duerme(500); limpia(&mut queda, ahora_ms()); }
    0
}
