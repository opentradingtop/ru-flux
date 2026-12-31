//! Impresoras: añadirlas (por USB o por la red), elegir su lenguaje, cuál es la predeterminada y mandarles una página de prueba.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, CStr};
use ru_programa::impresora::*;
use ru_programa::*;
#[path = "impresoras/modelos.rs"]
mod modelos;
#[path = "impresoras/prueba.rs"]
mod prueba;

const MAX: usize = 12;
const LENGUAS: [&str; 6] = ["pdf", "pwg", "ps", "pcl", "txt", "qpdl"];
const BOTONES: [&CStr; 7] = [c"Añadir USB", c"Añadir de red", c"Buscar en la red", c"Página de prueba", c"Predeterminada", c"Quitar", c"Compatibles"];
/// Traducen los textos de una tabla.
fn t(s: &'static CStr) -> &'static str { trad_t(s) }
fn tc(s: &'static CStr) -> &'static CStr { trad(s) }
fn nombre_de(l: &str) -> &'static str {
    match l { "pdf" => "PDF", "pwg" => "IPP Everywhere (PWG)", "ps" => "PostScript", "pcl" => "PCL 5", "qpdl" => "Samsung SPL2 (QPDL)", _ => t(c"Texto (agujas/tickets)") }
}
/// Un dato de la ficha que da una impresora USB, como `MFG:Samsung;MDL:ML-1640;`. Cada dato tiene un nombre corto y otro largo.
fn dato<'a>(ficha: &'a str, corto: &str, largo: &str) -> &'a str {
    let de = |k: &str| ficha.split_once(k).map_or("", |x| x.1.split(';').next().unwrap_or(""));
    let v = de(corto);
    if v.is_empty() { de(largo) } else { v }
}
fn anota_t(s: &str) {
    if let Ok(c) = alloc::ffi::CString::new(s) { anota(&c); }
}
/// Dónde está cada botón de arriba: por dónde empieza y lo que mide.
fn botones() -> [(i32, i32); 7] {
    let mut x = 8;
    BOTONES.map(|b| { let w = ancho_texto(tc(b)) + 16; x += w + 4; (x - w - 4, w) })
}

struct Impresoras { v: Ventana, p: Vec<Impresora>, cual: Option<usize>, dice: String }
impl Impresoras {
    /// Por dónde se parte la ventana: a la izquierda, la lista; a la derecha, los ajustes.
    fn lista(&self) -> i32 { self.v.ancho() * 2 / 5 }
    fn dibuja(&mut self) {
        let (c, w, h, lista) = (colores(), self.v.ancho(), self.v.alto(), self.lista());
        let v = &mut self.v;
        v.rect(0, 0, w, h, c.blanco);
        v.rect(0, 0, w, 40, c.panel);
        for (b, (x, w)) in BOTONES.iter().zip(botones()) { v.boton(x, 7, w, 26, b, 0); }
        v.negrita(12, 52, trad(c"Impresoras instaladas"), c.texto);
        if self.p.is_empty() {
            v.texto(12, 78, trad(c"Todavía no hay ninguna."), c.apagado);
            v.texto(12, 98, trad(c"Añade una con los botones de arriba."), c.apagado);
        }
        for (i, p) in self.p.iter().enumerate() {
            let y = 74 + i as i32 * 46;
            if Some(i) == self.cual { v.rect(0, y, lista, 44, c.acc2); }
            v.rect(12, y + 8, 22, 18, 0x334155);
            v.rect(16, y + 4, 14, 6, 0xF8FAFC);
            v.escribe(44, y + 4, &p.nombre(), c.texto);
            v.recorta(44, y, lista - 50, 44);
            v.escribe(44, y + 22, &format!("{}  {}", p.direccion(), if p.primera != 0 { t(c"(predeterminada)") } else { "" }), c.apagado);
            v.sin_recorte();
        }
        let x = lista + 20;
        v.rect(x - 8, 44, 1, h - 76, linea());
        if let Some(p) = self.cual.and_then(|i| self.p.get(i)) {
            let (lengua, si) = (p.lengua(), |b: bool| if b { 2 } else { 0 });
            v.negrita(x, 52, trad(c"Ajustes de la impresora"), c.texto);
            v.texto(x, 85, trad(c"Lenguaje"), c.texto);
            if let Ok(s) = alloc::ffi::CString::new(nombre_de(&lengua)) { v.boton_t(x + 100, 80, 230, 26, &s); }
            v.texto(x, 119, trad(c"Papel"), c.texto);
            v.boton(x + 100, 114, 112, 26, c"A4", si(p.carta == 0));
            v.boton(x + 218, 114, 140, 26, c"Carta (EE. UU.)", si(p.carta == 1));
            v.texto(x, 153, trad(c"Color"), c.texto);
            v.boton(x + 100, 148, 112, 26, c"Color", si(p.color != 0));
            v.boton(x + 218, 148, 140, 26, c"Escala de grises", si(p.color == 0));
            v.texto(x, 187, trad(c"Resolución"), c.texto);
            if lengua == "qpdl" {
                v.boton(x + 100, 182, 112, 26, c"600", si(p.ppp < 1200));
                v.boton(x + 218, 182, 112, 26, c"1200 x 600", si(p.ppp >= 1200));
            } else {
                for (k, (n, s)) in [(150, c"150"), (300, c"300"), (600, c"600")].into_iter().enumerate() { v.boton(x + 100 + k as i32 * 78, 182, 74, 26, s, si(p.ppp == n)); }
            }
            let modelo = p.modelo();
            if !modelo.is_empty() { v.escribe(x, 222, &format!("{}: {modelo}", t(c"Modelo")), c.apagado); }
        } else {
            for (i, s) in modelos::INFO.iter().enumerate() { v.texto(x, 52 + i as i32 * 20, tc(s), if modelos::TITULOS.contains(&i) { c.texto } else { c.apagado }); }
        }
        v.rect(0, h - 24, w, 24, c.panel);
        v.escribe(8, h - 20, &self.dice, c.texto);
        v.presenta();
    }
    fn guarda(&mut self) {
        if let Err(e) = guarda_instaladas(&self.p) { self.dice = format!("Error: {e}"); }
    }
    fn anade(&mut self, nombre: &str, direccion: &str, lengua: &str, modelo: &str, color: bool) {
        if self.p.len() >= MAX { return; }
        let mut p = Impresora::nueva(nombre, direccion, lengua, modelo);
        p.color = color as c_int;
        p.ppp = if lengua == "qpdl" { 600 } else { 300 };
        p.primera = self.p.is_empty() as c_int;
        self.p.push(p);
        self.cual = Some(self.p.len() - 1);
        self.dice = format!("{}: {nombre}", t(c"Impresora añadida"));
        self.guarda();
        anota_t(&format!("[prueba] impresora anadida {nombre} {direccion} {lengua}"));
    }
    fn anade_usb(&mut self) {
        let l = enchufadas();
        if l.is_empty() { self.dice = t(c"No hay ninguna impresora USB conectada.").into(); return; }
        let nombres: Vec<_> = l.iter().filter_map(|u| {
            let f = u.ficha();
            let no = if adivina(&f).is_some() { "" } else { t(c" - no compatible") };
            alloc::ffi::CString::new(format!("{} {} ({}){no}", dato(&f, "MFG:", "MANUFACTURER:"), dato(&f, "MDL:", "MODEL:"), u.id())).ok()
        }).collect();
        let textos: Vec<&CStr> = nombres.iter().map(|s| s.as_c_str()).collect();
        let Some(k) = self.v.menu(8, 40, &textos) else { return };
        let (ficha, id) = (l[k].ficha(), l[k].id());
        let Some(lengua) = adivina(&ficha) else {
            let habla = dato(&ficha, "CMD:", "COMMAND SET:");
            archivos::confirma(c"Impresora no compatible", &format!("{} ({}). {}", t(c"Esta impresora usa un lenguaje propio sin documentar"), if habla.is_empty() { "?" } else { habla }, t(c"No se puede usar desde Ru Flux.")));
            anota_t(&format!("[prueba] impresora usb no compatible: {ficha}"));
            return;
        };
        let modelo = dato(&ficha, "MDL:", "MODEL:");
        let nombre = if modelo.is_empty() { nombres[k].to_str().unwrap_or("USB") } else { modelo };
        self.anade(nombre, &format!("usb://{id}"), lengua, &ficha, false);
    }
    /// Pregunta a un equipo si es una impresora y, si lo es, la añade. `callado`: al buscar por toda la red.
    fn prueba_equipo(&mut self, equipo: &str, callado: bool) -> bool {
        let (equipo, puerto) = equipo.trim().split_once(':').map_or((equipo.trim(), 631), |(a, b)| (a, b.parse().unwrap_or(0)));
        // equipo:91xx es el puerto directo (JetDirect) que se ha escrito
        let directo: u16 = if (9100..=9199).contains(&puerto) { puerto } else { 9100 };
        if !callado {
            self.dice = format!("{} {equipo}...", t(c"Preguntando a"));
            self.dibuja();
        }
        let Some(ip) = resuelve(equipo) else {
            if !callado { self.dice = format!("{}: {equipo}", t(c"No se encuentra")); }
            return false;
        };
        if puerto != directo {
            let uri = format!("{equipo}:{puerto}/ipp/print");
            if let Some((modelo, formatos, color)) = pregunta(&uri) {
                let lengua = [("application/pdf", "pdf"), ("image/pwg-raster", "pwg"), ("application/postscript", "ps"), ("vnd.hp-PCL", "pcl")].iter().find(|x| formatos.contains(x.0)).map_or("pwg", |x| x.1);
                self.anade(if modelo.is_empty() { equipo } else { &modelo }, &format!("ipp://{uri}"), lengua, &modelo, color);
                return true;
            }
        }
        if !responde(ip, directo, if callado { 400 } else { 4000 }) {
            if !callado { self.dice = format!("{equipo} {}", t(c"no responde ni por IPP (631) ni por el puerto 9100.")); }
            return false;
        }
        let lengua = if callado { "pcl" } else {
            match self.v.menu(120, 40, &[c"PCL 5 (láser HP, Brother, Kyocera...)", c"PostScript", c"PDF", c"Texto (agujas/tickets)"]) { Some(k) => ["pcl", "ps", "pdf", "txt"][k], None => return false }
        };
        self.anade(equipo, &format!("socket://{equipo}:{directo}"), lengua, "", false);
        true
    }
    fn busca(&mut self) {
        let Some(yo) = mi_ip() else { self.dice = t(c"No hay conexión de red.").into(); return };
        let mut van = 0;
        for h in 1..255u32 {
            let ip = Ip(yo.0 & 0x00FF_FFFF | h << 24);
            if ip == yo { continue; }
            if h % 8 == 1 {
                self.dice = format!("{} {ip}...  ({van} {})", t(c"Buscando"), t(c"encontradas"));
                self.dibuja();
                while let Some(e) = self.v.espera(0) {
                    if e.tipo == TECLA && e.letra == 27 { self.dice = t(c"Búsqueda cancelada").into(); return; }
                }
            }
            if [631, 9100].into_iter().any(|p| responde(ip, p, 150)) && self.prueba_equipo(&format!("{ip}"), true) { van += 1; }
        }
        self.dice = format!("{van} {}", t(c"impresoras encontradas en la red"));
    }
    fn pagina_de_prueba(&mut self) {
        let Some(p) = self.cual.map(|i| self.p[i]) else { self.dice = t(c"Elige primero una impresora.").into(); return };
        let Some(mut d) = Papel::nuevo(prueba::hoja(&p)) else { return };
        prueba::dibuja(&mut d, &p);
        self.dice = t(c"Enviando a la impresora...").into();
        self.dibuja();
        self.dice = match d.imprime(&p, t(c"Página de prueba")) {
            Ok(()) => t(c"Página de prueba enviada").into(),
            Err(e) => format!("{}: {}", t(c"No se pudo imprimir"), if e <= -1000 { t(c"la impresora rechazó el trabajo").into() } else { que_paso(e) }),
        };
    }
    fn quita(&mut self, i: usize) {
        if !archivos::confirma(c"Quitar", "¿Quitar esta impresora?") { return; }
        self.p.remove(i);
        self.cual = (!self.p.is_empty()).then_some(0);
        if self.p.iter().all(|p| p.primera == 0) && let Some(p) = self.p.first_mut() { p.primera = 1; }
        self.guarda();
    }
    fn boton(&mut self, b: usize) {
        match (b, self.cual) {
            (0, _) => self.anade_usb(),
            (1, _) => if let Some(h) = archivos::pide(c"Añadir de red", c"Dirección IP o nombre de la impresora:", "") { self.prueba_equipo(&h, false); },
            (2, _) => self.busca(),
            (3, _) => self.pagina_de_prueba(),
            (4, Some(i)) => { for (k, p) in self.p.iter_mut().enumerate() { p.primera = (k == i) as c_int; } self.guarda(); }
            (5, Some(i)) => self.quita(i),
            (6, _) => modelos::ensena(),
            _ => {}
        }
    }
    /// Un clic en los ajustes de la elegida: `x`, contada desde donde empiezan los botones.
    fn ajusta(&mut self, i: usize, x: i32, y: i32) {
        let ancho = if (114..174).contains(&y) { 258 } else { 230 };
        if !(0..ancho).contains(&x) || y < 80 || (y - 80) % 34 >= 26 { return; }
        let p = &mut self.p[i];
        let qpdl = p.lengua() == "qpdl";
        match (y - 80) / 34 {
            0 => {
                let k = LENGUAS.iter().position(|l| *l == p.lengua()).unwrap_or(0);
                p.pon_lengua(LENGUAS[(k + 1) % LENGUAS.len()]);
                if p.lengua() == "qpdl" { p.ppp = 600; } else { p.ppp = p.ppp.min(600); }
            }
            1 => p.carta = (x >= 118) as c_int,
            2 => p.color = (x < 118) as c_int,
            3 => p.ppp = match x { _ if qpdl => if x < 118 { 600 } else { 1200 }, 0..78 => 150, 78..156 => 300, _ => 600 },
            _ => return,
        }
        self.guarda();
    }
    fn pulsa(&mut self, x: i32, y: i32) {
        let ajustes = self.lista() + 20;
        if y < 40 {
            if let Some(b) = botones().iter().position(|b| (b.0..b.0 + b.1).contains(&x)) { self.boton(b); }
        } else if x < self.lista() {
            self.cual = (y >= 74).then(|| (y as usize - 74) / 46).filter(|&i| i < self.p.len());
        } else if let Some(i) = self.cual {
            self.ajusta(i, x - ajustes - 100, y);
        }
    }
}
#[unsafe(no_mangle)]
extern "C" fn main(a: *const c_char) -> c_int {
    let Some(v) = Ventana::nueva(c"Impresoras", 900, 520, CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let p = instaladas(MAX);
    let dice = format!("{} {}, {} {}", p.len(), t(c"instaladas"), enchufadas().len(), t(c"impresoras USB conectadas"));
    let mut s = Impresoras { v, cual: (!p.is_empty()).then_some(0), p, dice };
    s.dibuja();
    let a = argumentos(a);
    if let Some(h) = a.strip_prefix("--red ") { s.prueba_equipo(h, false); } else if a == "--usb" { s.anade_usb(); }
    s.dibuja();
    loop {
        let Some(e) = s.v.espera(-1) else { continue };
        match e.tipo { CERRAR => return 0, PULSA => s.pulsa(e.x, e.y), REDIBUJA | CAMBIA => {} _ => continue }
        s.dibuja();
    }
}
