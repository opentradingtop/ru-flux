//! La Escuela: matemáticas, inglés, lengua, geografía, informática y juegos didácticos, de 8 a 14 años. Es un solo programa con seis nombres (`mates`, `ingles`,
//! `lengua`, `geografia`, `informatica` y `didacticos`): según con cuál se abra, empieza por una materia. Lo que se pregunta y las reglas están en
//! `rust/escuela`; aquí, la ventana. En la sesión de los niños la edad es la que se haya puesto en Configuración; en las demás se elige aquí.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::boxed::Box;
use alloc::ffi::CString;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use ru_escuela::{estrellas, Actividad, Azar, Habla, Materia};
use ru_programa::archivos::{guarda_t, lee_t};
use ru_programa::*;
#[path = "escuela/ejercicio.rs"]
mod ejercicio;
#[path = "escuela/juegos.rs"]
mod juegos;
#[path = "escuela/lienzo.rs"]
mod lienzo;
#[path = "escuela/mapas.rs"]
mod mapas;
#[path = "escuela/robot.rs"]
mod robot;
#[path = "escuela/teclas.rs"]
mod teclas;
use lienzo::*;

const GUARDADO: &str = "/sys/ZUNZUN/ESCUELA.TXT";
const MATERIAS: [(Materia, [&str; 3], u32); 6] = [
    (Materia::Mates, ["Matemáticas", "Maths", "Mathe"], 0x2563EB), (Materia::Ingles, ["Inglés", "English", "Englisch"], 0xDC2626), (Materia::Lengua, ["Lengua", "Spanish", "Spanisch"], 0xC2570C),
    (Materia::Geografia, ["Geografía", "Geography", "Erdkunde"], 0x047857), (Materia::Informatica, ["Informática", "Computing", "Informatik"], 0x7C3AED), (Materia::Juegos, ["Juegos", "Games", "Spiele"], 0xBE185D),
];
/// Lo que se recuerda de cada actividad.
#[derive(Clone, Default)]
struct Marca { id: String, estrellas: u32, nivel: u32, veces: u32, record: u32 }
/// Lo que un ejercicio o un juego necesita del programa y lo que le contesta.
pub struct Mando {
    pub azar: Azar,
    pub edad: u32,
    pub idi: Habla,
    pub color: u32,
    pub sonido: bool,
    pub nivel: u32,
    pub record: u32,
    /// con `escuela_prueba=1` se anotan las respuestas, para las pruebas
    pub prueba: bool,
    /// estrellas y puntos que hay que apuntar
    pub apunta: Option<(u32, u32)>,
}
impl Mando {
    pub fn di(&self, a: &'static str, b: &'static str, c: &'static str) -> &'static str { ru_escuela::di(self.idi, a, b, c) }
    pub fn anota(&self, t: &str) { if self.prueba { registra(t); } }
    /// 'b' bien, 'm' mal, 'f' final, 't' toque
    pub fn suena(&self, k: char) {
        if !self.sonido { return; }
        let notas: &[(f32, usize)] = match k { 'b' => &[(660.0, 90), (990.0, 170)], 'm' => &[(220.0, 220)], 'f' => &[(523.0, 110), (659.0, 110), (784.0, 110), (1047.0, 260)], _ => &[(520.0, 45)] };
        let mut o = Vec::new();
        for &(hz, ms) in notas {
            let n = 48 * ms;
            let mut fase = 0.0f32;
            for i in 0..n {
                fase += hz / 48000.0;
                if fase >= 1.0 { fase -= 1.0; }
                let onda = 1.0 - 4.0 * (fase - 0.5).max(0.5 - fase); // un triángulo: suave
                let v = 4600.0 * (i as f32 / 200.0).min(1.0) * ((n - i) as f32 / n as f32);
                let m = (onda * v) as i16;
                o.extend([m, m]);
            }
        }
        suena(&o);
    }
}
/// Un ejercicio o un juego en marcha.
pub trait Juega {
    fn dibuja(&mut self, l: &mut Lienzo, m: &Mando);
    /// Se ha pulsado una zona suya.
    fn pulsa(&mut self, a: i32, m: &mut Mando);
    /// Una tecla; `true` si le ha servido.
    fn tecla(&mut self, _: &Evento, _: &mut Mando) -> bool { false }
    /// El ratón, fuera de las zonas: `que` es PULSA, MUEVE o SUELTA. `true` si hay que volver a dibujar.
    fn raton(&mut self, _que: u32, _x: i32, _y: i32, _m: &mut Mando) -> bool { false }
    /// El tiempo pasa; `true` si hay que volver a dibujar.
    fn tic(&mut self, _ahora: u64, _m: &mut Mando) -> bool { false }
    /// Cada cuántos milisegundos quiere que se le llame.
    fn ritmo(&self) -> i64 { 500 }
}
/// Una línea en el registro del sistema, que las admite de hasta 255 letras.
pub fn registra(t: &str) {
    let mut n = t.len().min(230);
    while !t.is_char_boundary(n) { n -= 1; }
    if let Ok(s) = CString::new(format!("[prueba] escuela: {}", &t[..n])) { anota(&s); }
}

struct Escuela {
    v: Ventana,
    materia: usize,
    /// la edad la ha puesto una persona mayor: aquí no se cambia
    fija: bool,
    marcas: Vec<Marca>,
    m: Mando,
    dentro: Option<(&'static Actividad, Box<dyn Juega>)>,
    zonas: Vec<Zona>,
    raton: (i32, i32),
    /// lo último que se dijo de las zonas, en las pruebas
    dichas: String,
    baja: i32,
    tope: i32,
}
// las zonas de fuera de los juegos
const Z_MATERIA: i32 = 100_000;
const Z_MENOS: i32 = 100_010;
const Z_MAS: i32 = 100_011;
const Z_SONIDO: i32 = 100_012;
const Z_VOLVER: i32 = 100_013;
const Z_ABRE: i32 = 100_100;

impl Escuela {
    fn marca(&self, id: &str) -> Marca { self.marcas.iter().find(|x| x.id == id).cloned().unwrap_or_default() }
    fn apunta(&mut self, id: &str, est: u32, puntos: u32, nivel: u32) {
        let i = self.marcas.iter().position(|x| x.id == id).unwrap_or_else(|| { self.marcas.push(Marca { id: id.into(), ..Marca::default() }); self.marcas.len() - 1 });
        let x = &mut self.marcas[i];
        x.estrellas = x.estrellas.max(est);
        x.record = x.record.max(puntos);
        x.nivel = nivel;
        x.veces += 1;
        self.guarda();
    }
    fn guarda(&self) {
        let mut t = format!("edad={}\nsonido={}\n", self.m.edad, self.m.sonido as u8);
        for x in &self.marcas { t.push_str(&format!("{}={},{},{},{}\n", x.id, x.estrellas, x.nivel, x.veces, x.record)); }
        guarda_t(GUARDADO, t.as_bytes());
    }
    fn lee(&mut self) {
        let Some(b) = lee_t(GUARDADO) else { return };
        for l in String::from_utf8_lossy(&b).lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let mut n = v.split(',').map(|x| x.trim().parse::<u32>().unwrap_or(0));
            match k { "edad" => self.m.edad = n.next().unwrap_or(10).clamp(8, 14), "sonido" => self.m.sonido = v != "0", _ if k.contains('.') => { let mut s = || n.next().unwrap_or(0); self.marcas.push(Marca { id: k.into(), estrellas: s().min(3), nivel: s().min(2), veces: s(), record: s() }); } _ => {} }
        }
    }
    fn lista(&self) -> Vec<&'static Actividad> { MATERIAS[self.materia].0.actividades().iter().filter(|a| a.desde <= self.m.edad && self.m.edad <= a.hasta).collect() }
    fn abre(&mut self, a: &'static Actividad) {
        let x = self.marca(a.id);
        (self.m.nivel, self.m.record, self.m.apunta) = (x.nivel, x.record, None);
        let j: Box<dyn Juega> = match a.juego { Some(k) => juegos::nuevo(k, &mut self.m), None => Box::new(ejercicio::Tanda::nueva(a.id, &mut self.m)) };
        registra(&format!("abre {} a los {}", a.id, self.m.edad));
        self.dentro = Some((a, j));
        self.dibuja();
    }

    fn dibuja(&mut self) {
        self.zonas.clear();
        let (w, h) = (self.v.ancho(), self.v.alto());
        let mut l = Lienzo { v: &mut self.v, zonas: &mut self.zonas, raton: self.raton, w, h };
        let color = MATERIAS[self.materia].2;
        l.v.rect(0, 0, w, h, FONDO);
        l.v.rect(0, 0, w, 46, 0xFFFFFF);
        l.v.rect(0, 46, w, 3, color);
        // las materias
        let der = if self.fija { 118 } else { 172 };
        let an = ((w - der - 12) / 6).min(132);
        for (i, (_, nombre, c)) in MATERIAS.iter().enumerate() {
            let x = 8 + i as i32 * an;
            let t = nombre[self.m.idi as usize];
            let cuerpo = if ancho_rotulo(t, 15, 1) <= an - 12 { 15 } else { 12 };
            let sel = i == self.materia;
            let encima = l.encima(x, 6, an - 4, 34);
            l.cuadro(x, 6, an - 4, 34, 9, if sel { *c } else if encima { mezcla(0xFFFFFF, *c, 34) } else { 0xFFFFFF });
            l.centrado(x, 6 + (34 - cuerpo) / 2 - 1, an - 4, t, cuerpo, if sel { 0xFFFFFF } else { *c }, 1);
            l.zona(x, 6, an - 4, 34, Z_MATERIA + i as i32);
        }
        // la edad y el sonido
        let edad = format!("{} {}", self.m.edad, self.m.di("años", "years", "Jahre"));
        let mut x = w - der;
        if !self.fija { l.boton(x, 10, 24, 26, "-", 17, GRIS, Z_MENOS); x += 28; }
        l.centrado(x, 14, 62, &edad, 14, TINTA, 1);
        x += 62;
        if !self.fija { l.boton(x + 2, 10, 24, 26, "+", 17, GRIS, Z_MAS); x += 26; }
        l.altavoz(x + 14, 10, self.m.sonido, Z_SONIDO);
        if let Some((a, j)) = &mut self.dentro {
            l.boton(14, 58, 92, 28, self.m.di("← Volver", "← Back", "← Zurück"), 14, GRIS, Z_VOLVER);
            l.v.rotulo(120, 62, a.nombre[self.m.idi as usize], 18, color, 1);
            j.dibuja(&mut l, &self.m);
        } else {
            let v = MATERIAS[self.materia].0.actividades().iter().filter(|a| a.desde <= self.m.edad && self.m.edad <= a.hasta).collect::<Vec<_>>();
            let total: u32 = v.iter().map(|a| self.marcas.iter().find(|x| x.id == a.id).map_or(0, |x| x.estrellas)).sum();
            l.v.rotulo(24, 62, self.m.di("¿Qué hacemos hoy?", "What shall we do today?", "Was machen wir heute?"), 22, TINTA, 1);
            let t = format!("{total} / {}", v.len() * 3);
            let tw = ancho_rotulo(&t, 17, 1);
            l.v.rotulo(w - 30 - tw, 66, &t, 17, TINTA, 1);
            l.estrella((w - 46 - tw) as f32, 75.0, 10.0, true);
            let cols = (w - 24) / 290;
            let cols = cols.max(1);
            let (cw, ch) = ((w - 24 - (cols - 1) * 12) / cols, 96);
            self.tope = ((v.len() as i32 + cols - 1) / cols * (ch + 12) + 104 - h).max(0);
            self.baja = self.baja.clamp(0, self.tope);
            l.v.recorta(0, 96, w, h - 96);
            for (i, a) in v.iter().enumerate() {
                let (x, y) = (12 + i as i32 % cols * (cw + 12), 100 + i as i32 / cols * (ch + 12) - self.baja);
                if y + ch < 96 || y > h { continue; }
                let mk = self.marcas.iter().find(|x| x.id == a.id);
                let e = l.encima(x, y, cw, ch) && self.raton.1 >= 96;
                l.tarjeta(x, y, cw, ch, if e { Some(color) } else { None });
                l.dibujito(a.id, x + 12, y + 16, color);
                let t = a.nombre[self.m.idi as usize];
                let mut yt = y + 16;
                for r in l.renglones(t, 16, 1, cw - 96).into_iter().take(2) { l.v.rotulo(x + 86, yt, &r, 16, TINTA, 1); yt += 20; }
                for k in 0..3 { l.estrella((x + 95 + k * 24) as f32, (y + ch - 22) as f32, 10.0, mk.is_some_and(|m| m.estrellas > k as u32)); }
                if let Some(m) = mk.filter(|m| a.juego.is_some() && m.record > 0) {
                    let t = format!("{} {}", self.m.di("Récord", "Best", "Rekord"), m.record);
                    l.v.rotulo(x + cw - 12 - ancho_rotulo(&t, 13, 0), y + ch - 30, &t, 13, SUAVE, 0);
                }
                if y >= 60 { l.zona(x, y.max(96), cw, ch - (96 - y).max(0), Z_ABRE + i as i32); }
            }
            l.v.sin_recorte();
        }
        self.v.presenta();
        if self.m.prueba { self.di_zonas(); }
    }
    /// Para las pruebas: dónde está cada cosa que se puede pulsar, si ha cambiado.
    fn di_zonas(&mut self) {
        let v: Vec<String> = self.zonas.iter().map(|z| { let c = z.centro(); format!("{}={},{}", z.a, c.0, c.1) }).collect();
        let t = v.join(" ");
        if t == self.dichas { return; }
        self.dichas = t;
        registra(&format!("medidas {},{}", self.v.ancho(), self.v.alto()));
        registra("zonas");
        for p in v.chunks(8) { registra(&format!("z {}", p.join(" "))); }
        registra("fin de zonas");
    }
    fn accion(&mut self, a: i32) {
        match a {
            Z_MATERIA..=100_005 => { self.materia = (a - Z_MATERIA) as usize; self.m.color = MATERIAS[self.materia].2; self.dentro = None; self.baja = 0; }
            Z_MENOS | Z_MAS if !self.fija => { self.m.edad = if a == Z_MAS { self.m.edad + 1 } else { self.m.edad - 1 }.clamp(8, 14); self.dentro = None; self.guarda(); }
            Z_SONIDO => { self.m.sonido = !self.m.sonido; self.m.suena('t'); self.guarda(); }
            Z_VOLVER => self.dentro = None,
            Z_ABRE.. => { if let Some(x) = self.lista().get((a - Z_ABRE) as usize) { self.abre(x); } }
            _ => { if let Some((_, j)) = &mut self.dentro { j.pulsa(a, &mut self.m); } self.recoge(); }
        }
        self.dibuja();
    }
    /// Apunta lo que haya dejado dicho el ejercicio o el juego.
    fn recoge(&mut self) {
        if let (Some((e, p)), Some(id)) = (self.m.apunta.take(), self.dentro.as_ref().map(|d| d.0.id)) {
            self.apunta(id, e, p, self.m.nivel);
            self.m.record = self.m.record.max(p);
            registra(&format!("apuntado {id}: {e} estrellas, {p}"));
        }
    }
    fn evento(&mut self, e: Evento) -> bool {
        match e.tipo {
            CERRAR => return false,
            CAMBIA | REDIBUJA => self.dibuja(),
            MUEVE => {
                let antes = self.zonas.iter().rposition(|z| z.tiene(self.raton));
                self.raton = (e.x, e.y);
                let ahora = self.zonas.iter().rposition(|z| z.tiene(self.raton));
                let mut otra = antes != ahora;
                if let Some((_, j)) = &mut self.dentro { otra |= j.raton(MUEVE, e.x, e.y, &mut self.m); }
                if otra { self.dibuja(); }
            }
            PULSA if e.boton & 1 != 0 => {
                self.raton = (e.x, e.y);
                if let Some(z) = self.zonas.iter().rfind(|z| z.tiene(self.raton)) { let a = z.a; self.accion(a); return true; }
                if let Some((_, j)) = &mut self.dentro && j.raton(PULSA, e.x, e.y, &mut self.m) { self.recoge(); self.dibuja(); }
            }
            SUELTA => if let Some((_, j)) = &mut self.dentro && j.raton(SUELTA, e.x, e.y, &mut self.m) { self.recoge(); self.dibuja(); },
            RUEDA if self.dentro.is_none() => { self.baja = (self.baja - e.tecla as i32 * 40).clamp(0, self.tope); self.dibuja(); }
            TECLA => {
                if let Some((_, j)) = &mut self.dentro {
                    if j.tecla(&e, &mut self.m) { self.recoge(); self.dibuja(); } else if e.letra == 27 { self.dentro = None; self.dibuja(); }
                }
            }
            _ => {}
        }
        true
    }
}

#[unsafe(no_mangle)]
extern "C" fn main(_: *const core::ffi::c_char) -> i32 {
    let s = Sistema::lee();
    let nombres = [c"mates", c"ingles", c"lengua", c"geografia", c"informatica", c"didacticos"];
    let materia = nombres.iter().position(|n| me_llamo(n)).unwrap_or(0);
    let titulos = [c"Matemáticas", c"Inglés", c"Lengua", c"Geografía", c"Informática", c"Juegos didácticos"];
    let Some(v) = Ventana::nueva(titulos[materia], (s.ancho as i32 - 40).clamp(640, 960), (s.alto as i32 - 104).clamp(440, 640), CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let mut b = [0u8; 8];
    azar(&mut b);
    let prueba = ajuste(c"escuela_prueba") == "1";
    let m = Mando { azar: Azar::nuevo(if prueba { 20261222 } else { u64::from_le_bytes(b) }), edad: 10, idi: Habla::TODAS[idioma()], color: MATERIAS[materia].2, sonido: true, nivel: 0, record: 0, prueba, apunta: None };
    let mut e = Escuela { v, materia, fija: de_ninos(), marcas: Vec::new(), m, dentro: None, zonas: Vec::new(), raton: (-1, -1), dichas: String::new(), baja: 0, tope: 0 };
    e.lee();
    // en la sesión de los niños, la que diga Configuración
    if e.fija { if let Some(b) = lee_t("/sys/ZUNZUN/NINOS.TXT") { if let Some(n) = String::from_utf8_lossy(&b).lines().find_map(|l| l.trim().strip_prefix("edad=").and_then(|n| n.trim().parse::<u32>().ok())) { e.m.edad = n.clamp(8, 14); } } }
    e.dibuja();
    let (x, y) = e.v.en_pantalla(0, 0);
    registra(&format!("ventana en {x},{y}, {}, {} anos{}", MATERIAS[materia].2, e.m.edad, if e.fija { ", fija" } else { "" }));
    loop {
        let ritmo = e.dentro.as_ref().map_or(1000, |d| d.1.ritmo());
        if let Some(x) = e.v.espera(ritmo) && !e.evento(x) { break; }
        if let Some((_, j)) = &mut e.dentro && j.tic(ahora_ms(), &mut e.m) { e.recoge(); e.dibuja(); }
    }
    e.v.cierra();
    0
}
