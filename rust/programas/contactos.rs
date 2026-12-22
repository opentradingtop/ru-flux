//! Contactos: la libreta de direcciones. Se guarda en Documentos, en un archivo vCard que lee cualquier otro programa (CONTACTOS.VCF). Desde cada contacto se
//! escribe por WhatsApp Web (con su número), por correo, o al equipo que usa en la Red local. Lo que entiende las tarjetas y los números está en `rust/contactos`.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::ffi::CString;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use ru_contactos::libreta::{Contacto, Fecha, Tipo, busca, junta};
use ru_contactos::{csv, telefono, vcard};
use ru_programa::archivos::*;
use ru_programa::*;

const LISTA: i32 = 290;
const FILA: i32 = 40;
const ROJO: u32 = 0xDC2626;
const VERDE: u32 = 0x15803D;
/// Las casillas de la ficha: nombre, tres teléfonos, dos correos, empresa, dirección, cumpleaños y notas.
const CASILLAS: usize = 10;
const LETREROS: [&core::ffi::CStr; CASILLAS] = [c"Nombre", c"Teléfono", c"Teléfono", c"Teléfono", c"Correo", c"Otro correo", c"Empresa", c"Dirección", c"Cumpleaños", c"Notas"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Accion { Busca, Fila(usize), Equipo(usize), Todos, Red, Nuevo, Mas, Campo(usize), Tipo(usize), Guarda, Deja, Borra, Edita, Favorito, Whatsapp(usize), Correo(usize), Copia(usize, u8), Habla, ConRed, DeEquipo, Foto, Suelto, NuevoSuelto }
/// Un equipo de la Red local (user/apps/redlocal.c).
#[derive(Clone)]
struct Equipo { id: String, nombre: String, vivo: bool }
struct Libreta {
    v: Ventana,
    archivo: String,
    todos: Vec<Contacto>,
    pais: &'static str,
    invitado: bool,
    busca: Campo,
    ven: Vec<usize>,
    en_red: bool,
    equipos: Vec<Equipo>,
    elegido: Option<usize>,
    equipo: Option<usize>,
    baja: i32,
    editando: bool,
    nuevo: bool,
    campos: [Campo; CASILLAS],
    tipos: [Tipo; 3],
    red: String,
    activo: Option<usize>,
    /// la foto del elegido, ya abierta
    foto: Option<(Vec<u32>, usize)>,
    foto_nueva: Option<Vec<u8>>,
    dicho: (u64, String, u32),
    zonas: Vec<(i32, i32, i32, i32, Accion)>,
}
fn t(s: &'static core::ffi::CStr) -> &'static str { trad_t(s) }
fn registra(s: &str) { if let Ok(s) = CString::new(format!("[prueba] contactos: {s}")) { anota(&s); } }
fn texto_tipo(x: Tipo) -> &'static core::ffi::CStr { match x { Tipo::Movil => c"Móvil", Tipo::Casa => c"Casa", Tipo::Trabajo => c"Trabajo", Tipo::Fax => c"Fax", Tipo::Otro => c"Teléfono" } }

/// Los equipos de la red del usuario, menos este. Los apunta Red local: los miembros, en su archivo de este equipo; los que se han oído hace poco, en /rd/tmp.
fn equipos() -> Vec<Equipo> {
    let mac: String = Sistema::lee().mac.iter().map(|b| format!("{b:02x}")).collect();
    let mut hay = carpeta("/sys/ZUNZUN").into_iter().map(|d| d.nombre).filter(|n| { let n = n.to_uppercase(); n.len() == 20 && n.starts_with("RED-") && n.ends_with(".TXT") && n[4..16].bytes().all(|b| b.is_ascii_hexdigit()) }).collect::<Vec<_>>();
    // el de este equipo; si no se sabe cuál es, vale si solo hay uno
    if let Some(i) = hay.iter().position(|n| n[4..16].eq_ignore_ascii_case(&mac)) { hay = alloc::vec![hay.swap_remove(i)]; }
    let [f] = &hay[..] else { return Vec::new() };
    let lee = |p: String| lee_t(&p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let yo = lee(format!("/sys/ZUNZUN/RED-ID-{}.TXT", &f[4..16]));
    let yo = yo.lines().find_map(|l| l.strip_prefix("id=")).unwrap_or("").to_string();
    let vistos = lee("/rd/tmp/red-equipos.txt".into());
    let ahora = ahora_ms();
    let vivo = |id: &str| vistos.lines().any(|l| { let c: Vec<&str> = l.split('|').collect(); let n = |i: usize| c.get(i).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0); c[0] == id && (n(5) > 0 && ahora < n(6) + 45_000 || n(8) > 0 && ahora < n(8) + 150_000) });
    let mut o: Vec<Equipo> = lee(format!("/sys/ZUNZUN/{f}")).lines().filter_map(|l| l.strip_prefix("equipo=")?.split_once('|')).filter(|e| e.0 != yo).map(|(id, n)| Equipo { id: id.into(), nombre: n.into(), vivo: vivo(id) }).collect();
    o.sort_by_key(|e| ru_contactos::llano(&e.nombre));
    o
}

impl Libreta {
    // ------------------------------------------------------------------ el archivo
    fn guarda(&mut self) -> bool {
        let t_ = vcard::archivo(&self.todos);
        let nue = format!("{}.NUE", self.archivo.strip_suffix(".VCF").unwrap_or(&self.archivo));
        // primero el nuevo, comprobado; el de antes se queda de reserva en la carpeta del sistema
        if !guarda_t(&nue, t_.as_bytes()) || lee_t(&nue).as_deref() != Some(t_.as_bytes()) { borra(&nue); self.dile(t(c"No se ha podido guardar"), ROJO); registra("sin guardar"); return false; }
        crea("/sys/ZUNZUN");
        if let Some(b) = lee_t(&self.archivo) { guarda_t("/sys/ZUNZUN/CONTACTOS.ANT", &b); }
        borra(&self.archivo);
        let r = renombra(&nue, &self.archivo);
        sincroniza();
        registra(&format!("guardado, {} contactos", self.todos.len()));
        r
    }
    fn dile(&mut self, s: &str, c: u32) { self.dicho = (ahora_ms() + 5000, s.into(), c); }
    fn rehaz(&mut self) { self.ven = busca(&self.todos, self.busca.t()); }

    // ------------------------------------------------------------------ elegir y cambiar
    fn elige(&mut self, i: Option<usize>) {
        self.suelta();
        (self.elegido, self.equipo, self.editando, self.nuevo, self.activo, self.foto_nueva) = (i, None, false, false, None, None);
        self.foto = i.and_then(|i| self.todos.get(i)).filter(|c| !c.foto.is_empty()).and_then(|c| abre_imagen(&c.foto));
    }
    fn edita(&mut self, c: &Contacto) {
        for x in &mut self.campos { x.vacia(); }
        self.tipos = [Tipo::Movil, Tipo::Casa, Tipo::Trabajo];
        self.campos[0].pon(&c.nombre);
        for (k, n) in c.telefonos.iter().take(3).enumerate() { self.campos[1 + k].pon(&n.1); self.tipos[k] = n.0; }
        for (k, m) in c.correos.iter().take(2).enumerate() { self.campos[4 + k].pon(m); }
        self.campos[6].pon(&c.empresa);
        self.campos[7].pon(&c.direccion);
        self.campos[8].pon(&c.cumple.map(Fecha::escribe).unwrap_or_default());
        self.campos[9].pon(&c.notas.replace('\n', " / "));
        self.red = c.red.clone();
        (self.editando, self.activo) = (true, Some(0));
    }
    fn empieza(&mut self, c: Contacto) { self.elige(None); self.nuevo = true; self.edita(&c); }
    /// El contacto tal como ha quedado en las casillas, o por qué no puede ser.
    fn escrito(&self) -> Result<Contacto, &'static str> {
        let mut c = self.elegido.filter(|_| !self.nuevo).and_then(|i| self.todos.get(i)).cloned().unwrap_or_default();
        let s = |k: usize| self.campos[k].t().trim();
        // lo que no cabe en una casilla y no se ha tocado se queda como estaba
        let igual = |a: &str, k: usize| { let mut n = a.len().min(255); while !a.is_char_boundary(n) { n -= 1; } a[..n].trim() == s(k) };
        if !igual(&c.nombre.clone(), 0) { c.pon_nombre(s(0)); }
        let mut tel: Vec<(Tipo, String)> = (0..3).filter(|&k| !s(1 + k).is_empty()).map(|k| (self.tipos[k], s(1 + k).into())).collect();
        tel.extend(c.telefonos.iter().skip(3).cloned());
        c.telefonos = tel;
        let mut mail: Vec<String> = (4..6).filter(|&k| !s(k).is_empty()).map(|k| s(k).into()).collect();
        if mail.iter().any(|m| !m.contains('@') || m.contains(' ')) { return Err(t(c"Ese correo no está bien escrito")); }
        mail.extend(c.correos.iter().skip(2).cloned());
        c.correos = mail;
        if !igual(&c.empresa, 6) { c.empresa = s(6).into(); }
        if !igual(&c.direccion.clone(), 7) { c.pon_direccion(s(7)); }
        c.cumple = if s(8).is_empty() { None } else { Some(Fecha::lee(s(8)).ok_or(t(c"El cumpleaños se escribe así: 24/12/1980, o 24/12"))?) };
        if !igual(&c.notas.replace('\n', " / "), 9) { c.notas = s(9).replace(" / ", "\n"); }
        c.red = self.red.clone();
        if let Some(f) = &self.foto_nueva { c.foto = f.clone(); }
        if c.nombre.is_empty() { c.nombre = [&c.empresa, c.telefonos.first().map_or(&c.empresa, |t| &t.1), c.correos.first().unwrap_or(&c.empresa)].into_iter().find(|s| !s.is_empty()).cloned().ok_or(t(c"Escribe al menos el nombre"))?; }
        Ok(c)
    }
    fn cambiado(&self) -> bool {
        if !self.editando { return false; }
        if self.nuevo { return self.campos.iter().any(|c| !c.t().trim().is_empty()); }
        self.elegido.and_then(|i| self.todos.get(i)).is_some_and(|a| self.escrito().map_or(true, |b| *a != b))
    }
    /// Antes de dejar una ficha a medias.
    fn suelta(&mut self) { if self.cambiado() && self.escrito().is_ok() && confirma(c"Contactos", t(c"Has cambiado el contacto. ¿Guardar los cambios?")) { self.apunta(); } }
    fn apunta(&mut self) {
        match self.escrito() {
            Err(s) => self.dile(s, ROJO),
            Ok(mut c) => {
                let i = match self.elegido { Some(i) if !self.nuevo => i, _ => { let mut b = [0u8; 16]; azar(&mut b); c.uid = b.iter().map(|b| format!("{b:02x}")).collect(); self.todos.push(Contacto::default()); self.todos.len() - 1 } };
                self.todos[i] = c;
                (self.editando, self.nuevo) = (false, false);
                if self.guarda() { self.dile(t(c"Guardado"), VERDE); }
                self.rehaz();
                self.elige(Some(i));
            }
        }
    }
    fn mete(&mut self, v: Vec<Contacto>) {
        let (a, b, d) = junta(&mut self.todos, v, self.pais);
        registra(&format!("traidos: {a} nuevos, {b} completados, {d} iguales"));
        if a + b > 0 { self.guarda(); }
        self.rehaz();
        self.dile(&format!("{}: {a}. {}: {b}. {}: {d}", t(c"Nuevos"), t(c"Completados"), t(c"Ya estaban")), VERDE);
    }
    fn trae(&mut self, p: &str) {
        let s = lee_t(p).map(|b| vcard::a_texto(&b)).unwrap_or_default();
        let v = if s.to_uppercase().contains("BEGIN:VCARD") { vcard::lee(&s) } else { csv::contactos(&s).unwrap_or_default() };
        if v.is_empty() { self.dile(t(c"Ese archivo no tiene contactos que se puedan leer"), ROJO); registra("nada que traer"); return; }
        self.elige(None);
        self.mete(v);
    }

    // ------------------------------------------------------------------ hablar con ellos
    fn whatsapp(&mut self, n: &str) {
        let Some(u) = telefono::whatsapp(n, self.pais).and_then(|u| CString::new(u).ok()) else { self.dile(t(c"Ese número no se puede usar en WhatsApp"), ROJO); return };
        if self.invitado { self.dile(t(c"WhatsApp Web va con Firefox, y los invitados no lo tienen"), ROJO); return; }
        if !hay_firefox() { self.dile(t(c"WhatsApp Web necesita Firefox, y no está instalado"), ROJO); registra("sin firefox"); return; }
        abre(c"/rd/bin/polen", &u);
        self.dile(t(c"Abriendo la conversación en Firefox"), VERDE);
        // el número entero no va al registro
        registra(&format!("whatsapp, {} cifras", u.to_bytes().iter().filter(|b| b.is_ascii_digit()).count()));
    }
    fn correo(&mut self, m: &str) { if let Ok(s) = CString::new(format!("--para {m}")) { abre(c"/rd/bin/correo", &s); registra("correo"); } }
    fn habla(&mut self, id: &str) { if let Ok(s) = CString::new(format!("--chat {id}")) { abre(c"/rd/bin/redlocal", &s); registra("red local"); } }

    // ------------------------------------------------------------------ dibujo
    fn zona(&mut self, x: i32, y: i32, w: i32, h: i32, a: Accion) { self.zonas.push((x, y, w, h, a)); }
    fn boton(&mut self, (x, y, w, h): (i32, i32, i32, i32), s: &'static core::ffi::CStr, a: Accion, estado: i32) { self.v.boton(x, y, w, h, s, estado); self.zona(x, y, w, h, a); }
    /// Un botón de su color, con el ancho de lo que pone. Da dónde acaba.
    fn pastilla(&mut self, x: i32, y: i32, s: &str, c: u32, a: Accion) -> i32 {
        let w = letras(s) * 8 + 20;
        self.v.cuadro((x, y, w, 28), 6, c, c, None, (0, 9999));
        self.v.escribe(x + 10, y + 6, s, 0xFFFFFF);
        self.zona(x, y, w, 28, a);
        x + w + 8
    }
    fn color(s: &str) -> u32 { [0x0E7490, 0x7C3AED, 0xBE185D, 0xB45309, 0x15803D, 0x1D4ED8, 0xB91C1C][s.bytes().map(usize::from).sum::<usize>() % 7] }
    fn dibuja_lista(&mut self) {
        let c = colores();
        let h = self.v.alto();
        self.v.rect(0, 0, LISTA, h, c.panel);
        self.v.rect(LISTA, 0, 1, h, mezcla(c.panel, c.apagado, 90));
        self.busca.dibuja(&mut self.v, (10, 10, LISTA - 20, 26), self.activo == Some(99), false);
        self.zona(10, 10, LISTA - 20, 26, Accion::Busca);
        if self.busca.t().is_empty() && self.activo != Some(99) { self.v.escribe(18, 15, t(c"Buscar"), c.apagado); }
        for (k, s, a, puesto) in [(0, format!("{} ({})", t(c"Todos"), self.todos.len()), Accion::Todos, !self.en_red), (1, format!("{} ({})", t(c"Red local"), self.equipos.len()), Accion::Red, self.en_red)] {
            if k == 1 && self.equipos.is_empty() { break; }
            let x = 10 + k * 136;
            self.v.escribe(x + 6, 46, &s, if puesto { c.acc } else { c.apagado });
            if puesto { self.v.rect(x + 6, 64, letras(&s) * 8, 2, c.acc); }
            self.zona(x, 42, 130, 26, a);
        }
        let (y0, y1) = (72, h - 48);
        let caben = (y1 - y0) / FILA;
        let n = if self.en_red { self.equipos.len() } else { self.ven.len() } as i32;
        self.baja = self.baja.clamp(0, (n - caben).max(0));
        for k in 0..caben.min(n - self.baja) {
            let y = y0 + k * FILA;
            let j = (k + self.baja) as usize;
            // nombre, lo de debajo, ¿favorito?, ¿elegido?, ¿conectado?
            let (nombre, bajo, letra, fav, puesto, vivo, a) = if self.en_red {
                let e = &self.equipos[j];
                let quien = self.todos.iter().find(|c| c.red == e.id).map_or(t(c"Sin contacto"), |c| &c.nombre);
                (e.nombre.clone(), String::from(quien), String::from("<>"), false, self.equipo == Some(j), Some(e.vivo), Accion::Equipo(j))
            } else {
                let c = &self.todos[self.ven[j]];
                let bajo = c.telefonos.first().map(|t| telefono::bonito(&t.1, self.pais)).or(c.correos.first().cloned()).unwrap_or(c.empresa.clone());
                let vivo = self.equipos.iter().find(|e| e.id == c.red).map(|e| e.vivo);
                (c.nombre.clone(), bajo, c.iniciales(), c.favorito, self.elegido == Some(self.ven[j]) && !self.nuevo, vivo, Accion::Fila(self.ven[j]))
            };
            if puesto { self.v.cuadro((6, y, LISTA - 12, FILA - 2), 6, c.acc, c.acc, None, (0, 9999)); }
            self.v.circulo(28, y + 19, 15, Self::color(&nombre));
            if puesto { self.v.aro(28, y + 19, 15, 0xFFFFFF); }
            self.v.escribe_negrita(28 - letras(&letra) * 4, y + 11, &letra, 0xFFFFFF);
            if vivo == Some(true) { self.v.circulo(39, y + 30, 5, if puesto { c.acc } else { c.panel }); self.v.circulo(39, y + 30, 4, 0x22C55E); }
            self.v.escribe_negrita(52, y + 3, &corta(&nombre, if fav { 25 } else { 28 }), if puesto { 0xFFFFFF } else { c.texto });
            self.v.escribe(52, y + 20, &corta(&bajo, 28), if puesto { 0xFFFFFF } else { c.apagado });
            if fav { self.v.escribe(LISTA - 24, y + 3, "♥", if puesto { 0xFFFFFF } else { ROJO }); }
            self.zona(6, y, LISTA - 12, FILA, a);
        }
        if n == 0 {
            let q: String = self.busca.t().trim().into();
            if self.todos.is_empty() { self.v.parrafo(18, y0 + 12, LISTA - 36, t(c"Aún no hay nadie. Pulsa Nuevo, o trae los de tu móvil con Más: en Android y en iPhone, Contactos los comparte en un archivo .vcf."), c.apagado); }
            else if telefono::internacional(&q, self.pais).is_some() {
                // un número que no es de nadie
                let y = self.v.parrafo(18, y0 + 12, LISTA - 36, &telefono::bonito(&q, self.pais), c.texto) + 8;
                self.pastilla(18, y, t(c"WhatsApp"), 0x16A34A, Accion::Suelto);
                self.boton((18, y + 38, 150, 28), c"Nuevo contacto", Accion::NuevoSuelto, 0);
            } else { self.v.parrafo(18, y0 + 12, LISTA - 36, t(c"Nadie con esas palabras."), c.apagado); }
        }
        self.boton((10, h - 40, 84, 30), c"Nuevo", Accion::Nuevo, 2);
        self.boton((100, h - 40, 70, 30), c"Más", Accion::Mas, 0);
    }
    fn dibuja_cara(&mut self, x: i32, y: i32, l: i32, nombre: &str, letras_: &str) {
        if let Some((p, w)) = self.foto.take() { self.v.imagen((x, y, l, l), &p, w); self.foto = Some((p, w)); }
        else {
            self.v.cuadro((x, y, l, l), l / 2, Self::color(nombre), Self::color(nombre), None, (0, 9999));
            self.v.escribe_grande(x + l / 2 - letras(letras_) * 8, y + l / 2 - 16, letras_, 0xFFFFFF, 2);
        }
    }
    fn dibuja_ficha(&mut self, i: usize) {
        let c = colores();
        let (w, h, x) = (self.v.ancho(), self.v.alto(), LISTA + 20);
        let p = self.todos[i].clone();
        self.dibuja_cara(x, 16, 72, &p.nombre, &p.iniciales());
        let ax = x + 88;
        self.v.escribe_grande(ax, 18, &corta(&p.nombre, (w - ax - 12) / 16), c.texto, 2);
        self.v.escribe(ax, 54, &corta(&p.empresa, (w - ax - 12) / 8), c.apagado);
        self.boton((ax, 72, 72, 24), c"Editar", Accion::Edita, 0);
        self.boton((ax + 78, 72, 100, 24), if p.favorito { c"Favorito ♥" } else { c"Favorito" }, Accion::Favorito, p.favorito as i32);
        let mut y = 112;
        let fin = h - 40;
        // cada dato: su letrero, lo que es y lo que se puede hacer con él
        let derecha = w - 14;
        for (k, (ti, n)) in p.telefonos.iter().enumerate() {
            if y + 30 > fin { break; }
            self.v.escribe(x, y + 6, trad_t(texto_tipo(*ti)), c.apagado);
            self.v.escribe(x + 104, y + 6, &corta(&telefono::bonito(n, self.pais), 24), c.texto);
            self.boton((derecha - 66, y, 66, 28), c"Copiar", Accion::Copia(k, 0), 0);
            if *ti != Tipo::Fax && telefono::internacional(n, self.pais).is_some() { self.pastilla(derecha - 66 - 92, y, "WhatsApp", 0x16A34A, Accion::Whatsapp(k)); }
            y += 34;
        }
        for (k, m) in p.correos.iter().enumerate() {
            if y + 30 > fin { break; }
            self.v.escribe(x, y + 6, t(c"Correo"), c.apagado);
            self.v.escribe(x + 104, y + 6, &corta(m, (derecha - 170 - x - 104) / 8), c.texto);
            self.boton((derecha - 66, y, 66, 28), c"Copiar", Accion::Copia(k, 1), 0);
            self.pastilla(derecha - 66 - 92, y, t(c"Escribir"), 0x1D4ED8, Accion::Correo(k));
            y += 34;
        }
        if !p.red.is_empty() && y + 30 <= fin {
            self.v.escribe(x, y + 6, t(c"Red local"), c.apagado);
            let e = self.equipos.iter().find(|e| e.id == p.red).cloned();
            let (s, cc) = match &e { Some(e) => (format!("{} ({})", corta(&e.nombre, 16), if e.vivo { t(c"conectado") } else { t(c"apagado") }), if e.vivo { VERDE } else { c.texto }), None => (t(c"Ya no está en tu red").into(), c.apagado) };
            self.v.escribe(x + 104, y + 6, &s, cc);
            if e.is_some() { let l = letras(t(c"Mensaje")) * 8 + 20; self.pastilla(derecha - l, y, t(c"Mensaje"), 0x0E7490, Accion::Habla); }
            y += 34;
        }
        if let Some(f) = p.cumple && y + 30 <= fin {
            self.v.escribe(x, y + 6, t(c"Cumpleaños"), c.apagado);
            let hoy = fecha();
            let mut s = f.escribe();
            if (hoy[1], hoy[2]) == (f.mes, f.dia) { s.push_str(&format!("  {}", t(c"¡Es hoy!"))); if f.ano > 0 && hoy[0] > f.ano { s.push_str(&format!(" {} {}", t(c"Cumple"), hoy[0] - f.ano)); } }
            self.v.escribe(x + 104, y + 6, &s, if (hoy[1], hoy[2]) == (f.mes, f.dia) { VERDE } else { c.texto });
            y += 34;
        }
        for (s, v, n) in [(t(c"Dirección"), &p.direccion, 2), (t(c"Notas"), &p.notas, 3)] {
            if v.is_empty() || y + 24 > fin { continue; }
            self.v.escribe(x, y + 6, s, c.apagado);
            let mut yy = y + 6;
            for l in v.split('\n').flat_map(|l| parte(l, (derecha - 74 - x - 104) / 8)) { if yy + 18 > fin { break; } self.v.escribe(x + 104, yy, l, c.texto); yy += 17; }
            self.boton((derecha - 66, y, 66, 28), c"Copiar", Accion::Copia(0, n), 0);
            y = yy.max(y + 24) + 10;
        }
    }
    fn dibuja_edicion(&mut self) {
        let c = colores();
        let (w, h, x) = (self.v.ancho(), self.v.alto(), LISTA + 20);
        self.v.escribe_grande(x, 12, if self.nuevo { t(c"Contacto nuevo") } else { t(c"Editar") }, c.texto, 2);
        self.boton((w - 104, 14, 90, 26), if self.foto_nueva.is_some() { c"Foto ♥" } else { c"Foto..." }, Accion::Foto, 0);
        let mut y = 54;
        for k in 0..CASILLAS {
            if (1..4).contains(&k) { self.boton((x, y, 92, 28), texto_tipo(self.tipos[k - 1]), Accion::Tipo(k - 1), 0); } else { self.v.escribe(x, y + 6, trad_t(LETREROS[k]), c.apagado); }
            let r = (x + 104, y, w - x - 118, 28);
            self.campos[k].dibuja(&mut self.v, r, self.activo == Some(k), false);
            self.zona(r.0, r.1, r.2, r.3, Accion::Campo(k));
            y += 34;
        }
        if !self.equipos.is_empty() || !self.red.is_empty() {
            self.v.escribe(x, y + 6, t(c"Red local"), c.apagado);
            let s = if self.red.is_empty() { t(c"Ninguno").into() } else { self.equipos.iter().find(|e| e.id == self.red).map_or(t(c"Ya no está en tu red").into(), |e| e.nombre.clone()) };
            if let Ok(s) = CString::new(corta(&s, 28)) { self.v.boton_t(x + 104, y, 240, 28, &s); }
            self.zona(x + 104, y, 240, 28, Accion::ConRed);
        }
        let y = h - 62;
        self.boton((x, y, 100, 32), c"Guardar", Accion::Guarda, 2);
        self.boton((x + 108, y, 90, 32), c"Dejarlo", Accion::Deja, 0);
        if !self.nuevo { self.boton((w - 104, y, 90, 32), c"Borrar", Accion::Borra, 0); }
    }
    fn dibuja(&mut self) {
        self.zonas.clear();
        self.v.empieza(0);
        let c = colores();
        let (w, h, x) = (self.v.ancho(), self.v.alto(), LISTA + 20);
        self.v.rect(LISTA + 1, 0, w - LISTA - 1, h, c.blanco);
        self.dibuja_lista();
        if self.editando { self.dibuja_edicion(); }
        else if let Some(i) = self.elegido { self.dibuja_ficha(i); }
        else if let Some(e) = self.equipo.and_then(|k| self.equipos.get(k)).cloned() {
            self.v.cuadro((x, 16, 72, 72), 36, Self::color(&e.nombre), Self::color(&e.nombre), None, (0, 9999));
            self.v.escribe_grande(x + 20, 36, "<>", 0xFFFFFF, 2);
            self.v.escribe_grande(x + 88, 18, &corta(&e.nombre, (w - x - 100) / 16), c.texto, 2);
            self.v.escribe(x + 88, 54, if e.vivo { t(c"conectado") } else { t(c"apagado") }, if e.vivo { VERDE } else { c.apagado });
            let y = self.v.parrafo(x, 112, w - x - 20, t(c"Este equipo de tu Red local no está con ningún contacto todavía. Crea uno, o abre un contacto que ya tengas, pulsa Editar y elígelo en Red local."), c.apagado) + 12;
            let bx = self.pastilla(x, y, t(c"Mensaje"), 0x0E7490, Accion::Habla);
            self.boton((bx, y, 150, 28), c"Nuevo contacto", Accion::DeEquipo, 0);
        } else {
            let hoy = fecha();
            let y = self.v.parrafo(x + 20, 120, w - x - 60, t(c"Elige un contacto de la lista, o pulsa Nuevo."), c.apagado) + 16;
            let mut yy = self.v.parrafo(x + 20, y, w - x - 60, t(c"Con WhatsApp se abre su conversación en Firefox (la primera vez hay que enlazar el móvil). Los números sin prefijo se toman como de tu país."), c.apagado) + 16;
            for p in self.todos.iter().filter(|p| p.cumple.is_some_and(|f| (f.mes, f.dia) == (hoy[1], hoy[2]))).map(|p| p.nombre.clone()).take(4).collect::<Vec<_>>() { self.v.escribe_negrita(x + 20, yy, &format!("{} {}", t(c"Hoy cumple años"), corta(&p, 34)), VERDE); yy += 20; }
        }
        if self.dicho.0 > ahora_ms() { let (_, s, cc) = self.dicho.clone(); self.v.escribe(x, h - 24, &corta(&s, (w - x) / 8 - 1), cc); }
        self.v.presenta();
    }

    // ------------------------------------------------------------------ lo que se hace
    fn haz(&mut self, a: Accion, e: &Evento) {
        let este = self.elegido.and_then(|i| self.todos.get(i)).cloned().unwrap_or_default();
        match a {
            Accion::Busca => { self.activo = Some(99); self.busca.pulsa(&mut self.v, e); self.rehaz(); }
            Accion::Fila(i) => {
                if self.elegido != Some(i) || self.editando { self.elige(Some(i)); }
                self.activo = None;
                if self.v.veces(e) == 2 { let p = self.todos[i].clone(); self.edita(&p); }
            }
            Accion::Equipo(k) => { let c = self.todos.iter().position(|c| c.red == self.equipos[k].id); self.elige(c); self.equipo = Some(k); }
            Accion::Todos | Accion::Red => { self.en_red = a == Accion::Red; self.baja = 0; self.equipos = equipos(); }
            Accion::Nuevo => self.empieza(Contacto::default()),
            Accion::Mas => self.menu(e),
            Accion::Campo(k) => { self.activo = Some(k); self.campos[k].pulsa(&mut self.v, e); }
            Accion::Tipo(k) => if let Some(r) = self.v.menu(e.x, e.y, &[c"Móvil", c"Casa", c"Trabajo", c"Fax", c"Teléfono"]) { self.tipos[k] = [Tipo::Movil, Tipo::Casa, Tipo::Trabajo, Tipo::Fax, Tipo::Otro][r.min(4)]; },
            Accion::Guarda => self.apunta(),
            Accion::Deja => { (self.editando, self.nuevo) = (false, false); let i = self.elegido; self.elige(i); }
            Accion::Borra => if let Some(i) = self.elegido && confirma(c"Contactos", &format!("{} «{}»?", t(c"¿Borrar a"), este.nombre)) { self.todos.remove(i); self.editando = false; self.elige(None); self.guarda(); self.rehaz(); },
            Accion::Edita => self.edita(&este),
            Accion::Favorito => if let Some(i) = self.elegido { self.todos[i].favorito ^= true; self.guarda(); self.rehaz(); },
            Accion::Whatsapp(k) => if let Some(n) = este.telefonos.get(k) { self.whatsapp(&n.1); },
            Accion::Suelto => { let n: String = self.busca.t().into(); self.whatsapp(&n); }
            Accion::NuevoSuelto => { let n: String = self.busca.t().trim().into(); self.busca.vacia(); self.rehaz(); self.empieza(Contacto { telefonos: alloc::vec![(Tipo::Movil, n)], ..Contacto::default() }); }
            Accion::Correo(k) => if let Some(m) = este.correos.get(k) { self.correo(m); },
            Accion::Copia(k, q) => {
                let s = match q { 0 => este.telefonos.get(k).map(|t| telefono::bonito(&t.1, self.pais)), 1 => este.correos.get(k).cloned(), 2 => Some(este.direccion), _ => Some(este.notas) };
                if let Some(s) = s { copia(&s); self.dile(t(c"Copiado"), VERDE); registra("copiado"); }
            }
            Accion::Habla => { let id = match self.equipo.and_then(|k| self.equipos.get(k)) { Some(e) if self.elegido.is_none() => e.id.clone(), _ => este.red }; self.habla(&id); }
            Accion::ConRed => {
                let mut n: Vec<CString> = alloc::vec![CString::new(t(c"Ninguno")).unwrap_or_default()];
                n.extend(self.equipos.iter().filter_map(|e| CString::new(e.nombre.as_str()).ok()));
                if let Some(k) = self.v.menu(e.x, e.y, &n.iter().map(|s| s.as_c_str()).collect::<Vec<_>>()) { self.red = if k == 0 { String::new() } else { self.equipos.get(k - 1).map(|e| e.id.clone()).unwrap_or_default() }; }
            }
            Accion::DeEquipo => if let Some(e) = self.equipo.and_then(|k| self.equipos.get(k)).cloned() { self.empieza(Contacto { nombre: e.nombre, red: e.id, ..Contacto::default() }); },
            Accion::Foto => if let Some(p) = elige_archivo(c"Foto del contacto", c"jpg,jpeg,png,bmp") {
                // cuadrada y pequeña: va dentro de la tarjeta
                let f = lee_t(&p).and_then(|b| abre_imagen(&b)).and_then(|(px, w)| {
                    let (h, l) = (px.len() / w.max(1), w.min(px.len() / w.max(1)));
                    if l == 0 { return None; }
                    let (x0, y0, n) = ((w - l) / 2, (h - l) / 2, l.min(160));
                    let mut o = Vec::with_capacity(n * n);
                    for j in 0..n { for i in 0..n {
                        let (a, b, k) = (x0 + i * l / n, y0 + j * l / n, (l / n).max(1));
                        let mut s = [0usize; 3];
                        for v in b..b + k { for u in a..a + k { let p = px[v * w + u] as usize; s[0] += p >> 16 & 255; s[1] += p >> 8 & 255; s[2] += p & 255; } }
                        o.push((s[0] / (k * k) << 16 | s[1] / (k * k) << 8 | s[2] / (k * k)) as u32);
                    } }
                    guarda_png(c"/rd/tmp/contacto.png", &o, n).then(|| lee_t("/rd/tmp/contacto.png"))?
                });
                borra("/rd/tmp/contacto.png");
                match f { Some(f) => { registra("foto puesta"); self.foto_nueva = Some(f); } None => self.dile(t(c"No se ha podido abrir esa imagen"), ROJO) }
            },
        }
    }
    fn menu(&mut self, e: &Evento) {
        let p = CString::new(format!("{} +{}...", t(c"Prefijo de mi país:"), telefono::prefijo(self.pais).unwrap_or("34"))).unwrap_or_default();
        match self.v.menu(e.x, self.v.alto() - 40 - 26 * 5, &[c"Traer contactos (vCard o CSV)...", c"Guardar todos en un archivo vCard...", c"Guardar solo este...", c"Imprimir la lista...", &p]) {
            Some(0) => if let Some(p) = elige_archivo(c"Traer contactos", c"vcf,csv,txt") { self.trae(&p); },
            Some(k @ (1 | 2)) => {
                let v: Vec<Contacto> = if k == 1 { self.todos.clone() } else { self.elegido.and_then(|i| self.todos.get(i)).cloned().into_iter().collect() };
                if v.is_empty() { self.dile(t(c"Elige antes un contacto"), ROJO); return; }
                let d = documentos();
                let n: String = v[0].nombre.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '_' }).collect();
                let n = if k == 1 { let f = fecha(); format!("contactos-{}{:02}{:02}", f[0], f[1], f[2]) } else { n };
                if let Some(p) = elige_guardar(c"Guardar contactos", c"vcf", &format!("{}/{n}.vcf", d.c().to_str().unwrap_or("/sys"))) {
                    let r = !p.eq_ignore_ascii_case(&self.archivo) && guarda_t(&p, vcard::archivo(&v).as_bytes());
                    if r { registra(&format!("exportados {}", v.len())); self.dile(t(c"Guardado"), VERDE); } else { self.dile(t(c"No se ha podido guardar"), ROJO); }
                }
            }
            Some(3) => {
                let mut o = String::new();
                for i in busca(&self.todos, "") { let c = &self.todos[i]; o.push_str(&c.nombre); o.push('\n'); for (ti, n) in &c.telefonos { o.push_str(&format!("    {}: {}\n", trad_t(texto_tipo(*ti)), telefono::bonito(n, self.pais))); } for m in &c.correos { o.push_str(&format!("    {m}\n")); } if !c.direccion.is_empty() { o.push_str(&format!("    {}\n", c.direccion)); } }
                if let Ok(o) = CString::new(o) { imprime(trad(c"Contactos"), &o); }
            }
            Some(_) => if let Some(s) = pide(c"Contactos", c"Prefijo de tu país, para los números que no lo llevan:", telefono::prefijo(self.pais).unwrap_or("34")) {
                match telefono::pais_del_prefijo(&s) { Some(p) => { self.pais = p; pon_ajuste(c"contactos_pais", p); self.rehaz(); } None => self.dile(t(c"No conozco ese prefijo"), ROJO) }
            },
            None => {}
        }
    }
    fn teclado(&mut self, e: &Evento) -> bool {
        match (e.letra, e.tecla, self.activo) {
            (27, ..) => { if self.editando { self.haz(Accion::Deja, e); } else if self.activo.is_some() { self.activo = None; if !self.busca.t().is_empty() { self.busca.vacia(); self.rehaz(); } } else { return false; } }
            (6, ..) => { self.activo = Some(99); self.en_red = false; } // Ctrl+F
            (14, ..) => self.empieza(Contacto::default()), // Ctrl+N
            (19, ..) => if self.editando { self.apunta(); }, // Ctrl+S
            (9, _, a) if self.editando => { let n = CASILLAS; self.activo = Some(match a.filter(|&k| k < n) { Some(k) if e.mods & 1 != 0 => (k + n - 1) % n, Some(k) => (k + 1) % n, None => 0 }); }
            (10 | 13, ..) if self.editando => self.apunta(),
            (10 | 13, _, Some(99)) => { if let Some(&i) = self.ven.first() { self.elige(Some(i)); } self.activo = None; }
            (10 | 13, ..) => if let Some(p) = self.elegido.and_then(|i| self.todos.get(i)).cloned() { self.edita(&p); },
            (_, _, Some(99)) if !matches!(e.tecla, 0x51 | 0x52) => if self.busca.tecla(e) { self.en_red = false; self.baja = 0; self.rehaz(); },
            (_, _, Some(k)) if k < CASILLAS => { self.campos[k].tecla(e); }
            (_, 0x51 | 0x52, _) => if !self.en_red && !self.ven.is_empty() {
                let p = self.elegido.and_then(|i| self.ven.iter().position(|&x| x == i));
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
            CERRAR => { self.suelta(); return false; }
            PULSA => { let a = self.zonas.iter().rev().find(|z| (z.0..z.0 + z.2).contains(&e.x) && (z.1..z.1 + z.3).contains(&e.y)).map(|z| z.4); match a { Some(a) => self.haz(a, &e), None => self.activo = None } self.dibuja(); }
            RUEDA => { self.baja -= e.tecla as i32 * 2; self.dibuja(); }
            TECLA => { if !self.teclado(&e) { return false; } self.dibuja(); }
            REDIBUJA | CAMBIA => self.dibuja(),
            _ => {}
        }
        true
    }
}

#[unsafe(no_mangle)]
extern "C" fn main(a: *const core::ffi::c_char) -> i32 {
    let s = Sistema::lee();
    let Some(v) = Ventana::nueva(c"Contactos", (s.ancho as i32 - 40).clamp(640, 860), (s.alto as i32 - 104).clamp(440, 560), CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let archivo = format!("{}/CONTACTOS.VCF", documentos().c().to_str().unwrap_or("/sys"));
    // si se apagó a medio cambiar, el que haya quedado entero
    let lee = |p: &str| lee_t(p).map(|b| vcard::lee(&vcard::a_texto(&b))).filter(|v| !v.is_empty());
    let todos = if mira(&archivo).is_some() { lee(&archivo) } else { lee(&archivo.replace(".VCF", ".NUE")).or_else(|| lee("/sys/ZUNZUN/CONTACTOS.ANT")) }.unwrap_or_default();
    let p = ajuste(c"contactos_pais");
    let mut l = Libreta {
        v, archivo, todos, pais: telefono::pais_de(&if p.is_empty() { pais() } else { p }), invitado: invitado(), busca: Campo::nuevo("").con_sitio(80), ven: Vec::new(), en_red: false, equipos: equipos(), elegido: None, equipo: None, baja: 0,
        editando: false, nuevo: false, campos: core::array::from_fn(|_| Campo::nuevo("")), tipos: [Tipo::Movil, Tipo::Casa, Tipo::Trabajo], red: String::new(), activo: None, foto: None, foto_nueva: None, dicho: (0, String::new(), 0), zonas: Vec::new(),
    };
    l.rehaz();
    l.dibuja();
    let (x, y) = l.v.en_pantalla(0, 0);
    registra(&format!("ventana en {x},{y}, {} contactos, {} equipos, pais {}", l.todos.len(), l.equipos.len(), l.pais));
    // un .vcf abierto desde Archivos
    let a = argumentos(a);
    if !a.is_empty() && !a.eq_ignore_ascii_case(&l.archivo) {
        let n = a.rsplit('/').next().unwrap_or(a);
        if confirma(c"Contactos", &format!("{} «{n}»?", t(c"¿Meter en tu libreta los contactos de"))) { l.trae(a); }
        l.dibuja();
    }
    let mut mirado = ahora_ms();
    loop {
        if let Some(e) = l.v.espera(500) && !l.evento(e) { break; }
        let ahora = ahora_ms();
        if l.dicho.0 > 0 && ahora > l.dicho.0 { l.dicho.0 = 0; l.dibuja(); }
        // quién está conectado
        if ahora > mirado + 5000 && !l.editando { mirado = ahora; let e = equipos(); if e.len() != l.equipos.len() || e.iter().zip(&l.equipos).any(|(a, b)| a.vivo != b.vivo || a.id != b.id) { l.equipos = e; l.dibuja(); } }
    }
    l.v.cierra();
    0
}
