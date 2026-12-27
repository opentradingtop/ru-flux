//! Cámara: verse como en un espejo, hacer fotos y grabar vídeo con el sonido del micrófono. Nada sale del equipo. Con `camara jpeg` se
//! piden las imágenes en JPEG si las hay, para probar.
#![no_std]
#![no_main]
use core::ffi::CStr;
use core::fmt::Write;
use ru_programa::camara::{camaras, Camara, Ficha, Medida, NoVa, JPEG, YUY2, de_dentro, DeDentro};
use ru_programa::microfono::Microfono;
use ru_programa::sonido::{mono, nivel};
use ru_programa::video::{jpeg, Grabacion};
use ru_programa::vision::{con_tablas, encaja, sitio_con_tablas, yuy2, Hueco};
use ru_programa::*;

const BARRA: i32 = 92;
const CADA_SEGUNDO: u32 = 10_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Estado { Ninguna, DeDentro(DeDentro), Invitado, SinPermiso, Ocupada, Falla, Viendo }
/// Los botones de abajo: en qué fila van, de izquierda a derecha, y lo que ocupan.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Boton { Foto, Video, Micro, Espejo, Medida, Fotos, Videos }
const BOTONES: [(Boton, i32, i32); 7] = [(Boton::Foto, 0, 108), (Boton::Video, 0, 130), (Boton::Micro, 0, 130),
    (Boton::Espejo, 1, 108), (Boton::Medida, 1, 108), (Boton::Fotos, 1, 122), (Boton::Videos, 1, 122)];

/// La cámara encendida, con sitio para una imagen como viene y como se ve.
struct Viva { c: Camara, cruda: Memoria<u8>, n: usize, puntos: Memoria<u32>, con: Memoria<u8> }
impl Viva {
    fn nueva(f: &Ficha, m: Medida) -> Result<Viva, NoVa> {
        let c = Camara::enciende(f, m)?;
        let (w, h, tope) = (c.medida.ancho as usize, c.medida.alto as usize, c.medida.tope());
        let con = if c.medida.formato == JPEG { sitio_con_tablas(tope) } else { 0 };
        let (cruda, puntos, con) = (Memoria::nueva(tope).ok_or(NoVa::Falla)?, Memoria::nueva(w * h).ok_or(NoVa::Falla)?, Memoria::nueva(con).ok_or(NoVa::Falla)?);
        Ok(Viva { c, cruda, n: 0, puntos, con })
    }
    /// Pasa la imagen que hay a puntos de la pantalla.
    fn revela(&mut self, espejo: bool) -> bool {
        let (w, b) = (self.c.medida.ancho as usize, &self.cruda[..self.n]);
        if self.c.medida.formato == YUY2 {
            return yuy2(b, w, espejo, &mut self.puntos);
        }
        let k = con_tablas(b, &mut self.con);
        let bien = k != 0 && abre_jpeg(&self.con[..k], &mut self.puntos, w);
        if bien && espejo {
            self.puntos.chunks_exact_mut(w).for_each(|f| f.reverse());
        }
        bien
    }
    /// Mete en el vídeo la imagen que hay, del derecho. Las que ya vienen en JPEG van tal cual.
    fn graba(&mut self, g: &mut Grabacion, ahora: u64) -> bool {
        if !g.toca(ahora) {
            return true;
        }
        if self.c.medida.formato == JPEG {
            let k = con_tablas(&self.cruda[..self.n], &mut self.con);
            return g.imagen(&self.con[..k], ahora);
        }
        !self.revela(false) || jpeg(&self.puntos, self.c.medida.ancho as usize, 85).is_none_or(|j| g.imagen(&j, ahora))
    }
}

struct Pantalla {
    v: Ventana,
    estado: Estado,
    viva: Option<Viva>,
    ficha: Ficha,
    /// Los tamaños que se pueden elegir, uno de cada, y cuál está.
    medidas: [Medida; 12], n: usize, cual: usize,
    espejo: bool,
    /// Hasta cuándo se ve el destello de la foto y el aviso de abajo.
    destello: u64, aviso: Cadena<160>, aviso_fin: u64,
    cuenta: u32, por_segundo: u32, desde: u64,
    /// El micrófono: si se quiere, el que está abierto, y lo fuerte que suena.
    con_micro: bool, micro: Option<Microfono>, sin_micro: bool, nivel: u32,
    /// El vídeo que se está grabando, y cómo se llama.
    video: Option<Grabacion>, nombre: Cadena<48>,
    reintenta: u64,
    de_prueba: Option<i64>,
    en_jpeg: bool,
}
impl Pantalla {
    /// De cada tamaño, sin comprimir si llega con soltura; si no, en JPEG.
    fn elige_medidas(&mut self) {
        self.n = 0;
        for m in self.ficha.medidas().iter().filter(|m| m.ancho >= 320 && m.alto >= 200) {
            let en_jpeg = self.en_jpeg;
            let soltura = |m: &Medida| (m.formato == YUY2 && m.ritmo <= CADA_SEGUNDO / 7 && !en_jpeg) as u8 * 2 + (m.formato == JPEG) as u8;
            match self.medidas[..self.n].iter().position(|x| (x.ancho, x.alto) == (m.ancho, m.alto)) {
                Some(i) => if soltura(m) > soltura(&self.medidas[i]) { self.medidas[i] = *m },
                None if self.n < self.medidas.len() => { self.medidas[self.n] = *m; self.n += 1 }
                None => {}
            }
        }
        self.medidas[..self.n].sort_unstable_by_key(|m| m.tope());
        self.cual = self.medidas[..self.n].iter().position(|m| (m.ancho, m.alto) == (640, 480)).unwrap_or(0);
    }
    fn enciende(&mut self, ahora: u64) {
        self.deja_de_grabar(ahora);
        self.viva = None; // primero se apaga la que hubiera
        self.reintenta = ahora + 1500;
        let mut f = [Ficha::NADA; 4];
        self.estado = match camaras(&mut f) {
            Err(()) => Estado::Invitado,
            Ok(0) => match self.de_dentro(false) { DeDentro::Nada => Estado::Ninguna, d => Estado::DeDentro(d) },
            Ok(_) => {
                if f[0].nombre() != self.ficha.nombre() || (f[0].fabricante, f[0].modelo) != (self.ficha.fabricante, self.ficha.modelo) || self.n == 0 {
                    self.ficha = f[0];
                    self.elige_medidas();
                }
                match self.medidas[..self.n].get(self.cual).map(|m| Viva::nueva(&self.ficha, *m)) {
                    Some(Ok(v)) => { self.viva = Some(v); (self.cuenta, self.por_segundo, self.desde) = (0, 0, ahora); Estado::Viendo }
                    Some(Err(NoVa::Ocupada)) => Estado::Ocupada,
                    Some(Err(NoVa::SinPermiso)) => { self.reintenta = ahora + 5000; Estado::SinPermiso }
                    _ => Estado::Falla,
                }
            }
        };
    }
    /// Mira si ha llegado otra imagen.
    fn mira(&mut self, ahora: u64) -> bool {
        let Some(v) = &mut self.viva else { return false };
        match v.c.imagen(&mut v.cruda) {
            Ok(None) => false,
            Ok(Some(n)) => {
                v.n = n;
                self.cuenta += 1;
                if !self.video.as_mut().is_none_or(|g| v.graba(g, ahora)) {
                    self.deja_de_grabar(ahora);
                    self.avisa(ahora, c"No se puede grabar más: se ha guardado lo que había", "");
                }
                let e = self.espejo;
                self.viva.as_mut().is_some_and(|v| v.revela(e))
            }
            Err(_) => { self.deja_de_grabar(ahora); self.viva = None; self.estado = Estado::Falla; self.reintenta = ahora + 500; true }
        }
    }
    /// El micrófono está abierto mientras se ve la cámara, si se quiere. Lo que llega va al vídeo.
    fn escucha(&mut self, ahora: u64) -> bool {
        if !self.con_micro || self.viva.is_none() {
            self.micro = None;
            return core::mem::take(&mut self.nivel) != 0;
        }
        if self.micro.is_none() && !self.sin_micro {
            self.micro = Microfono::abre();
            self.sin_micro = self.micro.is_none();
        }
        let Some(m) = &mut self.micro else { return false };
        let (mut b, mut uno, mut oido, antes) = ([0i16; 4096], [0i16; 2048], None, self.nivel);
        loop {
            let n = m.lee(&mut b);
            if n == 0 {
                break;
            }
            let k = mono(&b[..n], &mut uno);
            oido = oido.max(Some(nivel(&uno[..k])));
            if let Some(g) = &mut self.video {
                g.sonido(&uno[..k], ahora);
            }
        }
        if let Some(n) = oido {
            self.nivel = n.max(self.nivel.saturating_sub(6)); // sube de golpe y baja poco a poco
        }
        self.nivel != antes
    }
    fn empieza_a_grabar(&mut self, ahora: u64) {
        self.escucha(ahora); // lo de antes no va en el vídeo
        let Some(v) = self.viva.as_ref().filter(|v| v.n != 0) else { return };
        let [a, m, d, h, n, s] = fecha();
        let (mut nombre, mut p) = (Cadena::<48>::nueva(), Self::carpeta("Videos"));
        let _ = write!(nombre, "video-{a:04}{m:02}{d:02}-{h:02}{n:02}{s:02}.avi");
        let _ = write!(p, "/{}", nombre.texto());
        // las que hay que pasar a JPEG dan más trabajo
        let ritmo = (CADA_SEGUNDO / v.c.medida.ritmo.max(1)).clamp(5, if v.c.medida.formato == JPEG { 30 } else { 15 });
        self.video = Grabacion::empieza(p.c(), (v.c.medida.ancho, v.c.medida.alto), ritmo, self.micro.is_some(), ahora);
        self.nombre = nombre;
        if self.video.is_none() { self.avisa(ahora, c"No se pudo guardar el vídeo", "") }
        let mut t = Cadena::<220>::nueva();
        let _ = write!(t, "[prueba] camara: grabando {} a {ritmo}, sonido {}, {}", p.texto(), self.micro.is_some(), self.video.is_some());
        anota(t.c());
    }
    fn deja_de_grabar(&mut self, ahora: u64) {
        self.escucha(ahora);
        let Some(g) = self.video.take() else { return };
        let mut t = Cadena::<220>::nueva();
        let _ = write!(t, "[prueba] camara: video de {} s, {} imagenes, {} muestras, {} bytes", g.segundos(ahora), g.imagenes(), g.muestras(), g.bytes());
        drop(g);
        anota(t.c());
        let n = core::mem::replace(&mut self.nombre, Cadena::nueva());
        self.avisa(ahora, c"Vídeo guardado: ", n.texto());
    }
    fn avisa(&mut self, ahora: u64, que: &'static CStr, mas: &str) {
        self.aviso = Cadena::nueva();
        // sin la memoria del sistema, los documentos están en la memoria del equipo
        let se_pierde = !mas.is_empty() && documentos().texto().starts_with("/rd");
        let _ = write!(self.aviso, "{}{}{}", trad_t(que), mas, if se_pierde { trad_t(c" (sin la memoria del sistema: se perderá al apagar)") } else { "" });
        self.aviso_fin = ahora + 5000;
    }
    fn carpeta(cual: &str) -> Cadena<200> {
        let mut c = documentos();
        let _ = write!(c, "/{cual}");
        crea_carpeta(c.c());
        c
    }
    /// La foto no va del revés: se lee lo que haya escrito.
    fn foto(&mut self, ahora: u64) {
        let Some(v) = self.viva.as_mut().filter(|v| v.n != 0) else { return };
        let [a, m, d, h, n, s] = fecha();
        let (mut nombre, mut p, jpeg) = (Cadena::<48>::nueva(), Self::carpeta("Fotos"), v.c.medida.formato == JPEG);
        let _ = write!(nombre, "foto-{a:04}{m:02}{d:02}-{h:02}{n:02}{s:02}.{}", if jpeg { "jpg" } else { "png" });
        let _ = write!(p, "/{}", nombre.texto());
        let bien = if jpeg {
            let k = con_tablas(&v.cruda[..v.n], &mut v.con);
            k != 0 && guarda(p.c(), &v.con[..k])
        } else {
            v.revela(false) && guarda_png(p.c(), &v.puntos, v.c.medida.ancho as usize)
        };
        self.destello = ahora + 130;
        let mut t = Cadena::<220>::nueva();
        let _ = write!(t, "[prueba] camara: foto {} {}", if bien { "guardada" } else { "sin guardar" }, p.texto());
        anota(t.c());
        if bien { self.avisa(ahora, c"Foto guardada: ", nombre.texto()) } else { self.avisa(ahora, c"No se pudo guardar la foto", "") }
    }

    /// Cómo está la de un X220 que no aparece. En las pruebas (`camara x220 BITS`) lo dice la prueba, y buscarla no la encuentra.
    fn de_dentro(&mut self, busca: bool) -> DeDentro {
        let Some(n) = &mut self.de_prueba else { return de_dentro(busca) };
        let ahora = if busca { 9 } else { *n };
        *n = if ahora == 9 && !busca { 21 } else { ahora }; // a la siguiente, ya ha terminado
        DeDentro::de(ahora)
    }
    /// La del equipo no aparece y se puede buscar.
    fn se_busca(&self) -> bool { matches!(self.estado, Estado::DeDentro(DeDentro::Callada | DeDentro::NoEsta)) }
    fn boton(&self, b: Boton) -> (i32, i32, i32, i32) {
        let mut x = [14; 2];
        for (c, f, w) in BOTONES {
            let x = &mut x[f as usize];
            if c == b { return (*x, self.v.alto() - BARRA + 10 + f * 40, if b == Boton::Foto && self.se_busca() { 170 } else { w }, 32) }
            *x += w + 8;
        }
        (0, 0, 0, 0)
    }
    fn en(&self, x: i32, y: i32) -> Option<Boton> { BOTONES.iter().map(|b| b.0).find(|b| { let r = self.boton(*b); (r.0..r.0 + r.2).contains(&x) && (r.1..r.1 + r.3).contains(&y) }) }
    fn dibuja(&mut self, ahora: u64) {
        let (w, h, c) = (self.v.ancho(), self.v.alto(), colores());
        let alto = (h - BARRA).max(1);
        self.v.empieza(0);
        let fondo = 0x111827;
        match self.viva.as_ref().filter(|v| v.n != 0 && ahora >= self.destello) {
            Some(viva) => {
                let iw = viva.c.medida.ancho as usize;
                let e = Hueco { x: 0, y: 0, w: w.max(1) as usize, h: alto as usize }.para(iw, viva.c.medida.alto as usize);
                let (x, y, a, b) = (e.x as i32, e.y as i32, e.w as i32, e.h as i32);
                for (x, y, a, b) in [(0, 0, w, y), (0, y + b, w, alto - y - b), (0, y, x, b), (x + a, y, w - x - a, b)] {
                    if a > 0 && b > 0 { self.v.rect(x, y, a, b, fondo) }
                }
                let (p, paso, _) = self.v.puntos();
                encaja(&viva.puntos, iw, p, paso, e);
            }
            None => {
                self.v.rect(0, 0, w, alto, if ahora < self.destello { 0xFFFFFF } else { fondo });
                if ahora >= self.destello {
                    let (t, mas): (&CStr, &CStr) = match self.estado {
                        Estado::Ninguna => (c"No hay ninguna cámara", c"Si es externa, enchúfala a un puerto USB."),
                        Estado::DeDentro(DeDentro::EnLaBios) => (c"La cámara está desactivada en la BIOS", c"Al encender: F1, Security, I/O Port Access, Integrated Camera: Enabled."),
                        Estado::DeDentro(DeDentro::Buscando) => (c"Buscando la cámara del equipo...", c"Tarda unos segundos."),
                        Estado::DeDentro(DeDentro::NoEsta) => (c"No se ha encontrado ninguna cámara", c"Muchos equipos se vendieron sin ella; si el tuyo la lleva, está suelta o averiada."),
                        Estado::DeDentro(_) => (c"No aparece ninguna cámara", c"Si el equipo lleva una por dentro, pulsa Buscar la cámara."),
                        Estado::Invitado => (c"El invitado no puede usar la cámara", c"Entra con tu PIN para usarla."),
                        Estado::SinPermiso => (c"No has dado permiso para usar la cámara", c"Se cambia en Configuración, Conexiones."),
                        Estado::Ocupada => (c"Otro programa está usando la cámara", c"Se verá aquí en cuanto la deje libre."),
                        Estado::Falla => (c"La cámara no contesta", c"Se vuelve a intentar cada poco."),
                        Estado::Viendo => (c"Encendiendo la cámara...", c""),
                    };
                    let (t, mas) = (trad(t), trad(mas));
                    self.v.negrita((w - ancho_texto(t)) / 2, alto / 2 - 18, t, 0xF9FAFB);
                    self.v.texto((w - ancho_texto(mas)) / 2, alto / 2 + 8, mas, 0x9CA3AF);
                }
            }
        }
        if ahora < self.aviso_fin {
            let a = ancho_texto(self.aviso.c()) + 28;
            self.v.rect((w - a) / 2, alto - 46, a, 30, 0x065F46);
            self.v.texto((w - a) / 2 + 14, alto - 39, self.aviso.c(), 0xFFFFFF);
        }
        self.v.rect(0, alto, w, BARRA, c.panel);
        let viendo = self.estado == Estado::Viendo;
        let mut medida = Cadena::<24>::nueva();
        if let Some(m) = self.medidas[..self.n].get(self.cual) {
            let _ = write!(medida, "{} x {}", m.ancho, m.alto);
        }
        let grabando = self.video.is_some();
        for (b, ..) in BOTONES {
            let r = self.boton(b);
            match b {
                Boton::Foto if self.se_busca() => self.v.boton(r.0, r.1, r.2, r.3, c"Buscar la cámara", 1),
                Boton::Foto if viendo => self.v.boton(r.0, r.1, r.2, r.3, c"Hacer foto", 1),
                Boton::Video if viendo => self.v.boton(r.0, r.1, r.2, r.3, if grabando { c"Parar" } else { c"Grabar vídeo" }, if grabando { 2 } else { 1 }),
                Boton::Micro if viendo => {
                    let t = if self.sin_micro { c"Sin micrófono" } else if self.con_micro { c"Micrófono: sí" } else { c"Micrófono: no" };
                    self.v.boton(r.0, r.1, r.2, r.3, t, 0);
                    let (x, y, a) = (r.0 + r.2 + 12, r.1 + 11, (w - r.0 - r.2 - 28).min(240));
                    if self.micro.is_some() && a > 30 {
                        self.v.rect(x, y, a, 10, c.apagado);
                        let n = a * self.nivel as i32 / 100;
                        self.v.rect(x, y, n, 10, if self.nivel > 96 { 0xEF4444 } else { 0x22C55E });
                    }
                }
                Boton::Espejo if viendo => self.v.boton(r.0, r.1, r.2, r.3, if self.espejo { c"Espejo: sí" } else { c"Espejo: no" }, 0),
                Boton::Medida if viendo && self.n > 1 && !grabando => self.v.boton_t(r.0, r.1, r.2, r.3, medida.c()),
                Boton::Fotos if self.estado != Estado::Invitado => self.v.boton(r.0, r.1, r.2, r.3, c"Ver las fotos", 0),
                Boton::Videos if self.estado != Estado::Invitado => self.v.boton(r.0, r.1, r.2, r.3, c"Ver los vídeos", 0),
                _ => {}
            }
        }
        if viendo && self.por_segundo != 0 {
            let mut t = Cadena::<48>::nueva();
            let _ = write!(t, "{} {}", self.por_segundo, trad_t(c"por segundo"));
            let a = ancho_texto(t.c());
            if w - a - 16 > self.boton(Boton::Videos).0 + 132 { self.v.texto(w - a - 16, alto + 58, t.c(), c.apagado) }
        }
        if let Some(g) = &self.video {
            let (s, mut t) = (g.segundos(ahora), Cadena::<32>::nueva());
            let _ = write!(t, "{}:{:02}", s / 60, s % 60);
            let a = ancho_texto(t.c());
            self.v.rect(12, 12, a + 42, 28, 0x111827);
            self.v.circulo(28, 26, 6, if ahora / 500 % 2 == 0 { 0xEF4444 } else { 0x7F1D1D });
            self.v.negrita(42, 18, t.c(), 0xFFFFFF);
        }
        self.v.presenta();
    }
    fn pulsa(&mut self, b: Boton, ahora: u64) {
        match b {
            Boton::Foto if self.se_busca() => { self.de_dentro(true); self.enciende(ahora) }
            Boton::Foto => self.foto(ahora),
            Boton::Espejo => self.espejo = !self.espejo,
            Boton::Video if self.video.is_some() => self.deja_de_grabar(ahora),
            Boton::Video => self.empieza_a_grabar(ahora),
            Boton::Micro if self.video.is_some() => {} // el sonido de un vídeo va entero o no va
            Boton::Micro => { self.con_micro = self.sin_micro || !self.con_micro; self.sin_micro = false }
            Boton::Medida if self.estado == Estado::Viendo && self.n > 1 && self.video.is_none() => { self.cual = (self.cual + 1) % self.n; self.enciende(ahora) }
            Boton::Medida => {}
            Boton::Fotos => if self.estado != Estado::Invitado { abre(c"/rd/bin/files", Self::carpeta("Fotos").c()) },
            Boton::Videos => if self.estado != Estado::Invitado { abre(c"/rd/bin/files", Self::carpeta("Videos").c()) },
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn main(a: *const core::ffi::c_char) -> i32 {
    let en_jpeg = argumentos(a) == "jpeg";
    let de_prueba = argumentos(a).strip_prefix("x220 ").and_then(|n| n.parse().ok());
    let s = Sistema::lee();
    let (w, h) = (720.min(s.ancho as i32 - 40), (540 + BARRA).min(s.alto as i32 - 90));
    let Some(v) = Ventana::nueva(c"Cámara", w, h, CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let mut p = Pantalla { v, estado: Estado::Ninguna, viva: None, ficha: Ficha::NADA, medidas: [Medida::default(); 12], n: 0, cual: 0, espejo: true,
        destello: 0, aviso: Cadena::nueva(), aviso_fin: 0, cuenta: 0, por_segundo: 0, desde: 0, reintenta: 0, en_jpeg,
        con_micro: true, micro: None, sin_micro: false, nivel: 0, video: None, nombre: Cadena::nueva(), de_prueba };
    let (mut dicho, mut pintado, mut vivo) = ((Estado::Ninguna, Medida::default(), 99), 0, 0);
    loop {
        let e = p.v.espera(if p.viva.is_some() { 8 } else { 200 });
        let ahora = ahora_ms();
        let mut pinta = false;
        match e {
            Some(e) if e.tipo == CERRAR || (e.tipo == TECLA && e.letra == 27) => { p.deja_de_grabar(ahora); return 0 }
            Some(e) if e.tipo == TECLA && matches!(e.letra, 10 | 13 | 32) => { p.pulsa(Boton::Foto, ahora); pinta = true }
            Some(e) if e.tipo == TECLA && matches!(e.letra as u8, b'v' | b'V') && p.estado == Estado::Viendo => { p.pulsa(Boton::Video, ahora); pinta = true }
            Some(e) if e.tipo == PULSA => { if let Some(b) = p.en(e.x, e.y) { p.pulsa(b, ahora) } pinta = true }
            Some(_) => pinta = true,
            None => {}
        }
        if p.viva.is_none() && ahora >= p.reintenta {
            p.enciende(ahora);
            pinta = true;
        }
        pinta |= p.escucha(ahora); // antes que la imagen: el sonido marca el paso del vídeo
        pinta |= p.mira(ahora);
        if p.viva.is_some() && ahora - p.desde >= 1000 {
            (p.por_segundo, p.cuenta, p.desde) = ((p.cuenta as u64 * 1000 / (ahora - p.desde)) as u32, 0, ahora);
        }
        if p.viva.is_some() && ahora >= vivo {
            vivo = ahora + 5000;
            viendo(); // que no salte el salvapantallas
        }
        if pinta || ahora - pintado > 1000 {
            p.dibuja(ahora);
            pintado = ahora;
        }
        let m = p.viva.as_ref().map_or(Medida::default(), |v| v.c.medida);
        let hay = p.viva.as_ref().is_some_and(|v| v.n != 0) as u8;
        if dicho != (p.estado, m, hay) {
            dicho = (p.estado, m, hay);
            let mut t = Cadena::<120>::nueva();
            let _ = write!(t, "[prueba] camara: {:?} {}x{} formato {}, imagen {}", p.estado, m.ancho, m.alto, m.formato, hay);
            anota(t.c());
        }
    }
}
