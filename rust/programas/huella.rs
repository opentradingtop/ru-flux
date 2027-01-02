//! Huella: probar el lector de huella. Enseña lo que ve cada vez que se pasa el dedo y, si se quiere, lo guarda para mirarlo en otro equipo.
//! Todavía no sirve para entrar. Se abre desde Configuración, en «Entrar con la cara».
#![no_std]
#![no_main]
use core::ffi::CStr;
use core::fmt::Write;
use ru_programa::huella::imagen::{aclara, arma, Imagen, Taller, ALTO, CAMINO, PARECIDOS, SITIOS};
use ru_programa::huella::lineas::{ANCHO, CABEN, LINEA, POCAS};
use ru_programa::lector::{como, Como, Estado, Lector};
use ru_programa::*;

const IX: i32 = 20;
const IY: i32 = 20;
const IW: i32 = 320;
const IH: i32 = 480;
const TX: i32 = IX + IW + 24;

struct Pantalla {
    v: Ventana, l: Option<Lector>, como: Como,
    lineas: Memoria<u8>, n: usize,
    parecidos: Memoria<i16>, camino: Memoria<u8>, sitios: Memoria<i32>, grises: Memoria<u8>, puntos: Memoria<u32>,
    im: Option<Imagen>, guardada: bool, aviso: Option<(&'static CStr, Cadena<80>)>,
}
impl Pantalla {
    fn empieza(&mut self) {
        self.l = None; // primero se deja el que hubiera
        self.l = Lector::empieza();
        self.aviso = None;
        self.como = como();
    }
    /// Ha llegado otra lectura.
    fn monta(&mut self) {
        let Some(l) = &self.l else { return };
        self.n = l.lineas(&mut self.lineas);
        let mut t = Taller { parecidos: &mut self.parecidos, camino: &mut self.camino, sitios: &mut self.sitios };
        self.im = arma(&self.lineas[..self.n], &mut t, &mut self.grises);
        (self.guardada, self.aviso) = (false, None);
        let mut t = Cadena::<160>::nueva();
        match &self.im {
            Some(i) => {
                let g = &mut self.grises[..i.alto * ANCHO];
                aclara(g);
                self.puntos.iter_mut().zip(g.iter()).for_each(|(p, g)| *p = *g as u32 * 0x10101);
                let _ = write!(t, "[prueba] huella: {} lineas, imagen de {} filas, parecido {}, paso {}{}{}", self.n / LINEA, i.alto, i.parecido, i.paso, if i.al_reves { ", al reves" } else { "" }, if i.opuestas { ", opuestas" } else { "" });
            }
            None => { let _ = write!(t, "[prueba] huella: {} lineas, sin imagen", self.n / LINEA); }
        }
        anota(t.c());
    }
    fn guarda(&mut self) {
        if self.n == 0 || self.guardada { return }
        let [a, m, d, h, n, s] = fecha();
        let (mut nombre, mut p) = (Cadena::<80>::nueva(), documentos());
        let _ = write!(nombre, "huella-{a:04}{m:02}{d:02}-{h:02}{n:02}{s:02}.bin");
        let _ = write!(p, "/{}", nombre.texto());
        self.guardada = guarda(p.c(), &self.lineas[..self.n]);
        anota(if self.guardada { c"[prueba] huella: lectura guardada" } else { c"[prueba] huella: no se guarda" });
        self.aviso = Some(if self.guardada { (c"Guardada en DOCS: ", nombre) } else { (c"No se pudo guardar", Cadena::nueva()) });
    }
    fn dice(&self) -> (&'static CStr, u32) {
        match (self.como.hay, self.como.estado) {
            (false, _) => (c"No hay ningún lector de huella que Ru Flux conozca", 0xB45309),
            (_, Estado::SinArchivo) => (c"Falta el archivo VFS5011.BIN en ZUNZUN/FIRMWARE", 0xB45309),
            (_, Estado::Falla | Estado::Cerrado) => (c"El lector no contesta", 0xB91C1C),
            (_, Estado::Preparando) => (c"Preparando el lector...", 0x0369A1),
            (_, Estado::Esperando) => (c"Pasa el dedo por el lector", 0x15803D),
            (_, Estado::Leyendo) => (c"Leyendo...", 0x0369A1),
        }
    }
    fn dibuja(&mut self) {
        let (w, h, c) = (self.v.ancho(), self.v.alto(), colores());
        self.v.empieza(0);
        self.v.rect(0, 0, w, h, fondo());
        self.v.rect(IX - 1, IY - 1, IW + 2, IH + 2, linea());
        self.v.rect(IX, IY, IW, IH, 0xE5E7EB);
        if let Some(i) = self.im {
            // al doble de grande; lo que no quepa, no se ve
            let filas = i.alto.min(IH as usize / 2);
            self.v.imagen((IX, IY, IW, filas as i32 * 2), &self.puntos[..filas * ANCHO], ANCHO);
        }
        let (t, color) = self.dice();
        let ancho = (w - TX - 16).max(80);
        let mut y = self.v.parrafo(TX, IY, ancho, trad_t(t), color) + 10;
        y = self.v.parrafo(TX, y, ancho, trad_t(c"De arriba abajo, despacio y sin parar, con la yema entera apoyada."), c.texto) + 14;
        if self.como.num != 0 {
            let mut t = Cadena::<120>::nueva();
            let _ = write!(t, "{} {}: {} {}", trad_t(c"Lectura"), self.como.num, self.n / LINEA, trad_t(c"líneas"));
            if let Some(i) = self.im { let _ = write!(t, ", {} %", i.parecido / 10); }
            self.v.texto(TX, y, t.c(), c.texto);
            let que = match self.im {
                _ if self.n / LINEA < POCAS => Some(c"Ha sido muy corta: pasa el dedo entero."),
                None => Some(c"No se ha podido montar la imagen: pásalo otra vez."),
                Some(i) if i.parecido < 400 => Some(c"La imagen puede salir deformada: pásalo más despacio."),
                Some(_) => None,
            };
            y = if let Some(q) = que { self.v.parrafo(TX, y + 24, ancho, trad_t(q), 0xB45309) } else { y + 24 } + 14;
        }
        if let Some((q, n)) = &self.aviso {
            let mut t = Cadena::<160>::nueva();
            let _ = write!(t, "{}{}", trad_t(q), n.texto());
            self.v.parrafo(TX, y, ancho, t.texto(), c.texto);
        }
        y = IY + IH - 190;
        self.v.boton(TX, y, 220, 32, c"Guardar esta lectura", if self.n != 0 && !self.guardada { 2 } else { 0 });
        self.v.boton(TX, y + 42, 220, 32, c"Empezar otra vez", 0);
        y = self.v.parrafo(TX, y + 88, ancho, trad_t(c"Guardar escribe la imagen de tu dedo en la memoria: borra el archivo cuando ya no haga falta."), 0xB45309) + 8;
        self.v.parrafo(TX, y, ancho, trad_t(c"Todavía no sirve para entrar: el PIN vale siempre."), c.texto);
        self.v.presenta();
    }
    fn pulsa(&mut self, x: i32, y: i32) {
        let b = IY + IH - 190;
        if !(TX..TX + 220).contains(&x) { return }
        if (b..b + 32).contains(&y) { self.guarda() } else if (b + 42..b + 74).contains(&y) { self.empieza() }
    }
}
fn nueva() -> Option<Pantalla> {
    Some(Pantalla {
        v: Ventana::nueva(c"Lector de huella", 660, IH + 40, CON_MARCO)?, l: None, como: como(), lineas: Memoria::nueva(CABEN * LINEA)?, n: 0, parecidos: Memoria::nueva(PARECIDOS)?, camino: Memoria::nueva(CAMINO)?,
        sitios: Memoria::nueva(SITIOS)?, grises: Memoria::nueva(ALTO * ANCHO)?, puntos: Memoria::nueva(ALTO * ANCHO)?, im: None, guardada: false, aviso: None,
    })
}
#[unsafe(no_mangle)]
extern "C" fn main(_a: *const core::ffi::c_char) -> i32 {
    let Some(mut p) = nueva() else { return 1 };
    p.empieza();
    p.dibuja();
    let (b, mut t) = (IY + IH - 190 + 16, Cadena::<100>::nueva());
    let (g, e) = (p.v.en_pantalla(TX + 20, b), p.v.en_pantalla(TX + 20, b + 42));
    let _ = write!(t, "[prueba] huella abierto: guardar en {},{} y empezar en {},{}", g.0, g.1, e.0, e.1);
    anota(t.c());
    loop {
        match p.v.espera(100) {
            Some(e) if e.tipo == CERRAR || (e.tipo == TECLA && e.letra == 27) => return 0,
            Some(e) => {
                if e.tipo == PULSA { p.pulsa(e.x, e.y) }
                p.dibuja();
            }
            None => {
                let c = como();
                let (antes, cambia) = (p.como.num, (c.hay, c.estado, c.num) != (p.como.hay, p.como.estado, p.como.num));
                p.como = c;
                if c.num != antes && c.num != 0 { p.monta() }
                if cambia { p.dibuja() }
            }
        }
    }
}
