//! Música: un reproductor al estilo de los clásicos de los noventa (pantalla de cristal líquido, espectro que baila, ecualizador de diez bandas y
//! lista), con la biblioteca de grabaciones y canciones del equipo al lado. Toca MP3 y WAV. Tres hilos: la ventana, el sonido y el que busca música.
//! Los formatos, el ecualizador, la biblioteca y la lista están en `rust/musica`, con sus pruebas.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::ffi::CString;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use ru_musica::biblioteca::{compara, elige, grupos, salta, suena, Orden, Pista, Vista};
use ru_musica::espectro::{Espectro, BARRAS, N};
use ru_musica::etiquetas::{id3v1, id3v2, info, Etiquetas};
use ru_musica::filtro::{Ecualizador, Remuestra, Volumen, AJUSTES, BANDAS};
use ru_musica::formato::{largo_id3, Clase, Formato};
use ru_musica::lista::{Lista, Repite};
use ru_programa::archivos::*;
use ru_programa::hilos::{hilo, Cerrojo};
use ru_programa::musica::{hay, Flujo, Mp3};
use ru_programa::*;

const AJUSTES_T: &str = "/sys/ZUNZUN/MUSICA.TXT";
const LISTA_T: &str = "/sys/ZUNZUN/MUSICA.M3U";
const INDICE: &str = "/sys/ZUNZUN/MUSICA.IDX";
const RECADO: &str = "/rd/tmp/MUSICA.PIDE";

// ---------------------------------------------------------------------- el hilo del sonido
#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Estado { #[default] Parado, Toca, Pausa }
/// Lo que la ventana le pide al sonido.
struct Pide { carga: Option<(String, u64, bool)>, ya: bool, toca: Option<bool>, para: bool, salta: Option<u64>, vol: i32, lado: i32, eq: (bool, i8, [i8; 10]), cambia: bool }
/// Lo que el sonido cuenta a la ventana.
struct Da { estado: Estado, ms: u64, dura: u64, hz: u32, canales: u8, kbps: u32, acabadas: u32, fallos: u32, onda: Vec<f32> }
static PIDE: Cerrojo<Pide> = Cerrojo::nuevo(Pide { carga: None, ya: false, toca: None, para: false, salta: None, vol: 80, lado: 0, eq: (false, 0, [0; 10]), cambia: true });
static DA: Cerrojo<Da> = Cerrojo::nuevo(Da { estado: Estado::Parado, ms: 0, dura: 0, hz: 0, canales: 0, kbps: 0, acabadas: 0, fallos: 0, onda: Vec::new() });

/// Un archivo que se va leyendo mientras suena.
struct Fuente { a: Archivo, f: Formato, mp3: Option<Mp3>, b: Vec<u8>, ini: usize, fin: usize, quedan: u64, salida: [i16; 2304], calla: u32 }
fn formato(a: &mut Archivo, tam: u64) -> Option<Formato> {
    let mut b = alloc::vec![0u8; 16384];
    let n = a.lee(&mut b);
    if b.starts_with(b"RIFF") {
        // delante del sonido puede haber una portada o notas: si no sale con lo primero, se lee más
        return Formato::wav(&b[..n], tam).or_else(|| { a.ve_a(0); let mut b = alloc::vec![0u8; 1 << 20]; let n = a.lee(&mut b); Formato::wav(&b[..n], tam) });
    }
    let mut o = 0;
    while let Some(l) = largo_id3(&b) { // a veces llevan dos etiquetas seguidas
        o += l;
        a.ve_a(o);
        if a.lee(&mut b) < 10 { return None; }
    }
    a.ve_a(o);
    let n = a.lee(&mut b);
    Formato::mp3(&b[..n], o, tam)
}
impl Fuente {
    fn abre(ruta: &str, ms: u64) -> Option<Fuente> {
        let tam = mira(ruta)?.tam;
        let mut a = Archivo::abre(ruta)?;
        let f = formato(&mut a, tam)?;
        let mut s = Fuente { a, mp3: None, b: alloc::vec![0; 65536], ini: 0, fin: 0, quedan: 0, salida: [0; 2304], calla: 0, f };
        s.ve_a(ms)?;
        Some(s)
    }
    fn ve_a(&mut self, ms: u64) -> Option<()> {
        let o = self.f.byte_de(ms);
        self.a.ve_a(o);
        (self.ini, self.fin, self.quedan) = (0, 0, (self.f.desde + self.f.bytes).saturating_sub(o));
        if self.f.clase == Clase::Mp3 {
            self.mp3 = Some(Mp3::nuevo()?);
            self.calla = if ms > 0 { 2 } else { 0 }; // los dos primeros cuadros tras un salto se apoyan en otros que no se han leído
        }
        Some(())
    }
    /// Lee más si queda poco. Devuelve cuánto hay.
    fn llena(&mut self, falta: usize) -> usize {
        if self.fin - self.ini < falta && self.quedan > 0 {
            self.b.copy_within(self.ini..self.fin, 0);
            (self.fin, self.ini) = (self.fin - self.ini, 0);
            let n = ((self.b.len() - self.fin) as u64).min(self.quedan) as usize;
            let r = self.a.lee(&mut self.b[self.fin..self.fin + n]);
            self.fin += r;
            self.quedan = if r < n { 0 } else { self.quedan - n as u64 };
        }
        self.fin - self.ini
    }
    /// El siguiente trozo. `false` al final.
    fn trozo(&mut self, mut sale: impl FnMut([f32; 2])) -> bool {
        if let Some(d) = &mut self.mp3 {
            let _ = d;
            loop {
                if self.llena(8192) == 0 { return false; }
                let Some(d) = &mut self.mp3 else { return false };
                let (n, usados, _, c) = d.cuadro(&self.b[self.ini..self.fin], &mut self.salida);
                if usados == 0 { return false; }
                self.ini += usados;
                if n == 0 { continue; }
                if self.calla > 0 { self.calla -= 1; self.salida.fill(0); }
                for k in 0..n {
                    let i = self.salida[k * c] as f32 / 32768.0;
                    sale([i, if c == 2 { self.salida[k * 2 + 1] as f32 / 32768.0 } else { i }]);
                }
                return true;
            }
        }
        let (ancho, c) = (self.f.bits as usize / 8, self.f.canales as usize);
        let n = (self.llena(4608) / (ancho * c)).min(1152);
        for k in 0..n {
            let m = |i: usize| self.f.muestra(&self.b[self.ini + (k * c + i) * ancho..]);
            let i = m(0);
            sale([i, if c > 1 { m(1) } else { i }]);
        }
        self.ini += n * ancho * c;
        n > 0
    }
}
/// Cuánto se adelanta el sonido a lo que se oye, además de lo que ya tiene la tarjeta: un cuarto de segundo.
const ADELANTO: usize = 12000;
fn sonido() {
    let (mut flujo, mut vol, mut eq, mut remuestra) = (Flujo::default(), Volumen::default(), Ecualizador::nuevo(48000), Remuestra::nueva(48000, 48000));
    let (mut fuente, mut estado): (Option<Fuente>, _) = (None, Estado::Parado);
    // las muestras que faltan por meter; cuántas han salido desde el último salto, y qué momento era
    let (mut cola, mut salidas, mut desde): (Vec<[i16; 2]>, u64, u64) = (Vec::new(), 0, 0);
    let (mut mono, mut acaba) = (Vec::new(), false);
    let mut primero = true;
    loop {
        let p = PIDE.con(|p| {
            let r = (p.carga.take(), core::mem::take(&mut p.ya), p.toca.take(), core::mem::take(&mut p.para), p.salta.take(), if p.cambia { Some((p.vol, p.lado, p.eq)) } else { None });
            p.cambia = false;
            r
        });
        let (carga, ya, toca, para, a, ajuste) = p;
        if let Some((v, l, (si, previo, b))) = ajuste {
            vol.pon(v, l);
            if primero { vol.de_golpe(); primero = false; }
            eq.pon(si, previo, &b);
        }
        if (ya && estado == Estado::Toca) || para { flujo.calla(); cola.clear(); }
        if para { (estado, fuente) = (Estado::Parado, None); DA.con(|d| (d.estado, d.ms) = (estado, 0)); }
        if let Some((ruta, ms, toca)) = carga {
            if ya || estado != Estado::Toca { cola.clear(); }
            fuente = Fuente::abre(&ruta, ms);
            // si se empalma con la anterior, lo que falta por oírse de ella cuenta como antes de empezar
            (salidas, desde, acaba) = (0, ms, false);
            match &fuente {
                Some(f) => {
                    remuestra = Remuestra::nueva(f.f.hz, 48000);
                    estado = if toca { Estado::Toca } else { Estado::Pausa };
                    let f = &f.f;
                    DA.con(|d| (d.estado, d.ms, d.dura, d.hz, d.canales, d.kbps) = (estado, ms, f.ms(), f.hz, f.canales, f.kbps));
                }
                None => { estado = Estado::Parado; DA.con(|d| { (d.estado, d.ms, d.dura) = (estado, 0, 0); d.fallos += 1; }); }
            }
        }
        if let (Some(ms), Some(f)) = (a, &mut fuente) {
            if estado == Estado::Toca { flujo.calla(); }
            cola.clear();
            f.ve_a(ms);
            remuestra = Remuestra::nueva(f.f.hz, 48000);
            (salidas, desde, acaba) = (0, ms, false);
            DA.con(|d| d.ms = ms);
        }
        match (toca, estado) {
            (Some(true), Estado::Pausa) => estado = Estado::Toca,
            (Some(false), Estado::Toca) => {
                // lo que no ha llegado a oírse se volverá a tocar
                let ms = (desde * 48 + salidas).saturating_sub(flujo.falta() + cola.len() as u64) / 48;
                flujo.calla();
                cola.clear();
                if let Some(f) = &mut fuente { f.ve_a(ms); }
                (estado, salidas, desde, acaba) = (Estado::Pausa, 0, ms, false);
                DA.con(|d| d.ms = ms);
            }
            _ => {}
        }
        if toca.is_some() { DA.con(|d| d.estado = estado); }
        let Some(f) = fuente.as_mut().filter(|_| estado == Estado::Toca) else { duerme(15); continue };
        if cola.is_empty() && !acaba {
            mono.clear();
            let sigue = f.trozo(|c| remuestra.mete(c, |c| { let c = eq.pasa(c); mono.push((c[0] + c[1]) / 2.0); cola.push(vol.pasa(c)); }));
            salidas += cola.len() as u64;
            DA.con(|d| {
                d.onda.extend(&mono);
                let sobra = d.onda.len().saturating_sub(96000);
                if sobra > 9600 { d.onda.drain(..sobra); }
                if !sigue { d.acabadas += 1; }
            });
            acaba = !sigue;
        }
        let n = if cola.is_empty() { 0 } else { flujo.mete(&cola, ADELANTO) };
        cola.drain(..n);
        let falta = flujo.falta() + cola.len() as u64;
        DA.con(|d| d.ms = (desde * 48 + salidas).saturating_sub(falta) / 48);
        // se ha acabado, y no ha venido otra detrás
        if acaba && falta == 0 { (estado, fuente) = (Estado::Parado, None); DA.con(|d| (d.estado, d.ms) = (estado, 0)); }
        if !cola.is_empty() || acaba { duerme(10); }
    }
}

// ---------------------------------------------------------------------- el hilo que busca música
struct Busca { pide: bool, conocidas: Vec<Pista>, trabaja: bool, van: usize, halladas: Option<Vec<Pista>> }
static BUSCA: Cerrojo<Busca> = Cerrojo::nuevo(Busca { pide: false, conocidas: Vec::new(), trabaja: false, van: 0, halladas: None });
fn etiquetas(ruta: &str, tam: u64, con_portada: bool) -> Etiquetas {
    let Some(mut a) = Archivo::abre(ruta) else { return Etiquetas::default() };
    let mut b = alloc::vec![0u8; 4096];
    if a.lee(&mut b) < 64 { return Etiquetas::default(); }
    if b.starts_with(b"RIFF") { return info(&b); }
    let mut e = Etiquetas::default();
    if let Some(l) = largo_id3(&b) {
        a.ve_a(0);
        b.resize((l.min(tam) as usize).min(if con_portada { 12 << 20 } else { 2 << 20 }), 0);
        let n = a.lee(&mut b);
        e = id3v2(&b[..n], con_portada);
    }
    if e.titulo.is_empty() && tam > 128 {
        a.ve_a(tam - 128);
        let n = a.lee(&mut b[..128]);
        if let Some(v) = id3v1(&b[..n]) { e = e.completa(v); }
    }
    e
}
fn una(ruta: &str, d: &Dato) -> Option<Pista> {
    let f = formato(&mut Archivo::abre(ruta)?, d.tam)?;
    Some(Pista::nueva(ruta, d.tam, d.fecha as u64, f.ms(), f.kbps, etiquetas(ruta, d.tam, false)))
}
fn mira_carpeta(p: &str, hondo: u32, antes: &[Pista], o: &mut Vec<Pista>) {
    for d in carpeta(p) {
        let r = format!("{p}/{}", d.nombre);
        if d.carpeta {
            if hondo > 0 && !salta(&d.nombre) { mira_carpeta(&r, hondo - 1, antes, o); }
        } else if suena(&d.nombre) && o.len() < 20000 {
            // la que ya se conocía y no ha cambiado no se vuelve a leer
            let v = match antes.binary_search_by(|x| x.ruta.as_str().cmp(&r)) { Ok(i) => Some(&antes[i]), Err(_) => None };
            let n = match v { Some(v) if v.tam == d.tam && v.fecha == d.fecha as u64 => Some(v.clone()), _ => una(&r, &d).map(|n| match v { Some(v) => Pista { favorita: v.favorita, veces: v.veces, oida: v.oida, ..n }, None => n }) };
            o.extend(n);
            BUSCA.con(|b| b.van = o.len());
        }
    }
}
fn buscador() {
    loop {
        let Some(mut antes) = BUSCA.con(|b| { let r = b.pide.then(|| core::mem::take(&mut b.conocidas)); if r.is_some() { (b.pide, b.trabaja, b.van) = (false, true, 0); } r }) else { duerme(100); continue };
        antes.sort_by(|a, b| a.ruta.cmp(&b.ruta));
        let mut o = Vec::new();
        for v in volumenes() { if v != "/rd" { mira_carpeta(&v, 7, &antes, &mut o); } }
        // lo que esté en un disco que ahora no está puesto se conserva
        let puestos = volumenes();
        o.extend(antes.into_iter().filter(|p| !puestos.iter().any(|v| p.ruta.starts_with(&format!("{v}/")))));
        BUSCA.con(|b| (b.trabaja, b.halladas) = (false, Some(o)));
    }
}

// ---------------------------------------------------------------------- la ventana
const METAL: u32 = 0x2A3140;
const METAL2: u32 = 0x1A1F2A;
const LUZ: u32 = 0x5A667E;
const SOMBRA: u32 = 0x0A0D13;
const CRISTAL: u32 = 0x05080C;
const VERDE: u32 = 0x3DF5A6;
const VERDE_NO: u32 = 0x0C231B;
const COBRE: u32 = 0xF08A3C;
const LETRA: u32 = 0xD5DCEA;
const GRIS: u32 = 0x8592AB;
const COL: i32 = 430; // lo que mide la columna del reproductor
const FILA: i32 = 18;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Accion { Antes, Toca, Pausa, Para, Despues, Abre, Azar, Repite, VerEq, VerLista, Tiempo, Barras, Posicion, Vol, Lado, EqSi, EqHecho, EqPrevio, EqBanda(usize), Fila(usize), Mas, Quita, Vacia, Guarda, Carga, Vista(usize), Grupo(usize), Pista(usize), Orden(u8), TocaTodo, MeteTodo, Rebusca, Campo, Corazon }
#[derive(Clone, Copy)]
struct Zona { x: i32, y: i32, w: i32, h: i32, a: Accion }
const VISTAS: [(&core::ffi::CStr, Vista); 8] = [(c"Todo", Vista::Todo), (c"Grabaciones", Vista::Grabaciones), (c"Música", Vista::Musica), (c"Artistas", Vista::Artistas), (c"Álbumes", Vista::Discos), (c"Favoritas", Vista::Favoritas), (c"Más oídas", Vista::Oidas), (c"Carpetas", Vista::Carpetas)];

struct Musica {
    v: Ventana,
    lista: Lista,
    biblio: Vec<Pista>,
    ven: Vec<usize>,
    grupos: Vec<(String, usize)>,
    vista: usize,
    grupo: Option<String>,
    orden: Orden,
    al_reves: bool,
    busca: Campo,
    en_busca: bool,
    elegida: Option<usize>,
    marcada: Option<usize>,
    // los ajustes
    vol: i32,
    lado: i32,
    eq: (bool, i8, [i8; 10]),
    ver_eq: bool,
    ver_lista: bool,
    queda: bool,
    barras: u8,
    // lo que suena
    titulo: String,
    portada: Option<(Vec<u32>, usize)>,
    acabadas: u32,
    fallos: u32,
    seguidos: u32,
    contada: bool,
    // la pantalla
    zonas: Vec<Zona>,
    agarra: Option<Accion>,
    raton: (i32, i32),
    subidas: [i32; 3], // cuánto se ha bajado en la lista, la biblioteca y los grupos
    alturas: [(i32, i32, i32); 3], // dónde está cada una, y cuántas filas caben
    espectro: Espectro,
    alto: [f32; BARRAS],
    pico: [f32; BARRAS],
    t_pintado: u64,
    t_recado: u64,
    aviso: (u64, String),
    toca_guardar: u64,
    arranco: u64,
}
fn mmss(ms: u64) -> String { let s = ms / 1000; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
fn t(s: &'static core::ffi::CStr) -> &'static str { trad_t(s) }

impl Musica {
    // ------------------------------------------------------------------ dibujo
    fn bisel(&mut self, (x, y, w, h): (i32, i32, i32, i32), hundido: bool, fondo: Option<u32>) {
        if let Some(c) = fondo { self.v.rect(x, y, w, h, c); }
        let (a, b) = if hundido { (SOMBRA, LUZ) } else { (LUZ, SOMBRA) };
        self.v.rect(x, y, w, 1, a);
        self.v.rect(x, y, 1, h, a);
        self.v.rect(x, y + h - 1, w, 1, b);
        self.v.rect(x + w - 1, y, 1, h, b);
    }
    fn zona(&mut self, x: i32, y: i32, w: i32, h: i32, a: Accion) { self.zonas.push(Zona { x, y, w, h, a }); }
    fn tecla(&mut self, (x, y, w, h): (i32, i32, i32, i32), a: Accion, puesto: bool) -> (i32, u32) {
        let apretada = self.agarra == Some(a);
        let encima = (x..x + w).contains(&self.raton.0) && (y..y + h).contains(&self.raton.1);
        self.v.degradado(x, y, w, h, if apretada { METAL2 } else if encima { 0x46516A } else { 0x3A4458 }, if apretada { METAL } else { 0x222938 });
        self.bisel((x, y, w, h), apretada, None);
        self.zona(x, y, w, h, a);
        (apretada as i32, if puesto { VERDE } else { LETRA })
    }
    fn boton(&mut self, (x, y, w, h): (i32, i32, i32, i32), s: &str, a: Accion, puesto: bool) {
        let (d, c) = self.tecla((x, y, w, h), a, puesto);
        self.v.escribe(x + (w - letras(s) * 8) / 2 + d, y + (h - 16) / 2 + d, s, c);
    }
    /// Los dibujos de los botones de siempre.
    fn signo(&mut self, r: (i32, i32, i32, i32), a: Accion, puesto: bool) {
        let (d, c) = self.tecla(r, a, puesto);
        let (x, y) = (r.0 + r.2 / 2 + d, r.1 + r.3 / 2 + d);
        let mut punta = |x: i32, y: i32, l: i32, izq: bool| for k in 0..l { let q = if izq { k } else { l - 1 - k }; self.v.rect(x + k, y - q, 1, q * 2 + 1, c); };
        match a {
            Accion::Antes => { punta(x - 2, y, 7, true); self.v.rect(x - 6, y - 6, 3, 13, c); }
            Accion::Toca => punta(x - 3, y, 8, false),
            Accion::Pausa => { self.v.rect(x - 5, y - 6, 4, 13, c); self.v.rect(x + 2, y - 6, 4, 13, c); }
            Accion::Para => self.v.rect(x - 5, y - 5, 11, 11, c),
            Accion::Despues => { punta(x - 5, y, 7, false); self.v.rect(x + 4, y - 6, 3, 13, c); }
            _ => { for k in 0..7 { self.v.rect(x - k, y - 6 + k, k * 2 + 1, 1, c); } self.v.rect(x - 6, y + 3, 13, 3, c); }
        }
    }
    /// Un número de siete segmentos, con los apagados insinuados.
    fn cifra(&mut self, x: i32, y: i32, c: char) {
        const S: [u8; 10] = [0x7D, 0x50, 0x37, 0x57, 0x5A, 0x4F, 0x6F, 0x51, 0x7F, 0x5F]; // 1 arriba, 2 medio, 4 abajo, 8 y 16 arriba a los lados, 32 y 64 abajo
        let v = if c == '-' { 2 } else { c.to_digit(10).map_or(0, |d| S[d as usize]) };
        let v = match c { '2' => 0x37, '0' => 0x7D, '1' => 0x50, _ => v };
        let (l, a) = (13, 11);
        for (bit, q) in [(1, (x + 2, y, l - 2, 3)), (2, (x + 2, y + a + 1, l - 2, 3)), (4, (x + 2, y + a * 2 + 2, l - 2, 3)), (8, (x, y + 2, 3, a - 1)), (16, (x + l - 1, y + 2, 3, a - 1)), (32, (x, y + a + 3, 3, a - 1)), (64, (x + l - 1, y + a + 3, 3, a - 1))] {
            self.v.rect(q.0, q.1, q.2, q.3, if v & bit != 0 { VERDE } else { VERDE_NO });
        }
    }
    /// Lo que se mueve: la hora, el espectro, el título y la posición.
    fn dibuja_pantalla(&mut self) {
        let (estado, ms, dura, hz, canales, kbps) = DA.con(|d| (d.estado, d.ms, d.dura, d.hz, d.canales, d.kbps));
        let (x, y) = (16, 30);
        self.bisel((x, y, 158, 74), true, Some(CRISTAL));
        // en qué está
        let c = if estado == Estado::Toca { VERDE } else { COBRE };
        match estado {
            Estado::Toca => for k in 0..8 { self.v.rect(x + 9 + k, y + 14 - (7 - k), 1, (7 - k) * 2 + 1, c); },
            Estado::Pausa => if ahora_ms() / 500 % 2 == 0 { self.v.rect(x + 9, y + 8, 3, 12, c); self.v.rect(x + 14, y + 8, 3, 12, c); },
            Estado::Parado => self.v.rect(x + 9, y + 9, 9, 9, c),
        }
        let s = if self.queda { dura.saturating_sub(ms) } else { ms } / 1000;
        let txt = if estado == Estado::Parado && dura == 0 { String::from("  --") } else if s >= 6000 { format!("{:02}{:02}", s / 3600 % 100, s / 60 % 60) } else { format!("{:02}{:02}", s / 60, s % 60) };
        if self.queda { self.v.rect(x + 28, y + 17, 8, 3, VERDE); }
        for (k, c) in txt.chars().enumerate() { self.cifra(x + 44 + k as i32 * 22 + if k > 1 { 10 } else { 0 }, y + 6, c); }
        for k in [12, 22] { self.v.rect(x + 88, y + k, 3, 3, if s < 6000 && estado == Estado::Pausa && ahora_ms() / 500 % 2 == 1 { VERDE_NO } else { VERDE }); }
        self.zona(x, y, 158, 36, Accion::Tiempo);
        self.dibuja_barras(x + 7, y + 40, estado);
        self.zona(x, y + 37, 158, 37, Accion::Barras);
        // el título, que pasa si no cabe
        let (x, w) = (182, COL - 182 - 0);
        self.bisel((x, y, w, 22), true, Some(CRISTAL));
        let largo = letras(&self.titulo) * 8;
        self.v.recorta(x + 4, y + 1, w - 8, 20);
        if self.aviso.0 > ahora_ms() {
            let a = self.aviso.1.clone();
            self.v.escribe(x + 6, y + 3, &a, COBRE);
        } else if largo <= w - 12 {
            let a = self.titulo.clone();
            self.v.escribe(x + 6, y + 3, &a, VERDE);
        } else {
            let a = format!("{}  ***  {}", self.titulo, self.titulo);
            let quieto = ahora_ms() - self.arranco;
            let d = if quieto < 2000 || estado != Estado::Toca { 0 } else { ((quieto - 2000) / 33 % (largo as u64 + 56)) as i32 };
            self.v.escribe(x + 6 - d, y + 3, &a, VERDE);
        }
        self.v.sin_recorte();
        // cómo es
        let (mut q, y) = (x, y + 28);
        self.v.rect(x, y, w, 18, METAL);
        for (n, u) in [(kbps, "kbps"), ((hz + 500) / 1000, "kHz")] {
            self.bisel((q, y, 36, 18), true, Some(CRISTAL));
            let s = if hz > 0 { n.to_string() } else { String::from("-") };
            self.v.escribe(q + 32 - letras(&s) * 8, y + 1, &s, VERDE);
            self.v.escribe(q + 40, y + 1, u, GRIS);
            q += if n == kbps { 78 } else { 70 };
        }
        let e = canales.min(2);
        self.v.escribe(q, y + 1, "mono", if e == 1 { VERDE } else { 0x3A4458 });
        self.v.escribe(q + 40, y + 1, t(c"estéreo"), if e == 2 { VERDE } else { 0x3A4458 });
        // por dónde va
        let (x, y, w) = (16, 112, COL - 16);
        self.v.rect(x - 2, y - 2, w + 4, 16, METAL);
        self.bisel((x, y + 2, w, 8), true, Some(CRISTAL));
        let d = if dura > 0 { (ms.min(dura) * (w - 28) as u64 / dura) as i32 } else { 0 };
        if dura > 0 {
            self.v.rect(x + 1, y + 3, d + 8, 6, mezcla(CRISTAL, VERDE, 90));
            self.v.degradado(x + d, y, 28, 12, 0xC9D2E3, 0x6E7B95);
            self.bisel((x + d, y, 28, 12), false, None);
            self.v.rect(x + d + 13, y + 3, 2, 6, SOMBRA);
        }
        self.zona(x, y - 2, w, 16, Accion::Posicion);
    }
    fn dibuja_barras(&mut self, x: i32, y: i32, estado: Estado) {
        const H: i32 = 28;
        let mut m = Vec::new();
        if estado == Estado::Toca {
            // lo que se está oyendo ahora salió hace un rato: hay que mirar atrás en la onda
            m = DA.con(|d| { let atras = ATRASO.min(d.onda.len()); let fin = d.onda.len() - atras; d.onda[fin.saturating_sub(N)..fin].to_vec() });
        }
        if self.barras == 1 {
            for k in 0..144 {
                let v = m.get(k as usize * N / 144).copied().unwrap_or(0.0);
                let j = ((v * 1.4).clamp(-1.0, 1.0) * (H / 2) as f32) as i32;
                self.v.rect(x + k, y + H / 2 + j.min(0), 1, j.abs() + 1, VERDE);
            }
            return;
        }
        if self.barras == 2 { return; }
        let n = if m.len() == N { self.espectro.mide(&m) } else { [0; BARRAS] };
        for k in 0..BARRAS {
            let v = n[k] as f32;
            self.alto[k] = if v > self.alto[k] { v } else { (self.alto[k] - 7.0).max(v) };
            self.pico[k] = if self.alto[k] >= self.pico[k] { self.alto[k] } else { (self.pico[k] - 1.6).max(0.0) };
            let (h, p, q) = ((self.alto[k] * H as f32 / 100.0) as i32, (self.pico[k] * (H - 1) as f32 / 100.0) as i32, x + k as i32 * 6);
            for j in 0..h {
                let c = if j < H / 2 { mezcla(0x0FA97A, 0xB6F23C, (j * 510 / H) as u32) } else { mezcla(0xB6F23C, 0xF25C2A, ((j - H / 2) * 510 / H) as u32) };
                if j % 3 != 2 { self.v.rect(q, y + H - 1 - j, 5, 1, c); }
            }
            if p > 0 { self.v.rect(q, y + H - 1 - p, 5, 1, 0xC9D2E3); }
        }
    }
    fn regla(&mut self, (x, y, w): (i32, i32, i32), v: i32, max: i32, a: Accion, medio: bool) {
        self.v.rect(x, y, w, 14, METAL);
        let (d, c) = (v * (w - 14) / max, if medio { mezcla(VERDE, COBRE, ((v - max / 2).abs() * 510 / max).min(255) as u32) } else { mezcla(0x1FA97A, COBRE, (v * 255 / max) as u32) });
        self.bisel((x, y + 4, w, 6), true, Some(CRISTAL));
        if medio { let m = x + w / 2; self.v.rect(m.min(x + d + 7), y + 5, (m - x - d - 7).abs(), 4, c) } else { self.v.rect(x + 1, y + 5, d + 6, 4, c) }
        self.v.degradado(x + d, y, 14, 14, 0xC9D2E3, 0x6E7B95);
        self.bisel((x + d, y, 14, 14), false, None);
        self.zona(x, y, w, 14, a);
    }
    fn dibuja_mandos(&mut self) {
        self.v.degradado(8, 8, COL, 164, METAL, METAL2);
        self.bisel((8, 8, COL, 164), false, None);
        for k in 0..3 { for (x, w) in [(16, 138), (COL - 146, 146)] { self.v.rect(x, 14 + k * 3, w, 1, SOMBRA); self.v.rect(x, 15 + k * 3, w, 1, LUZ); } }
        let nombre = t(c"RU FLUX MÚSICA");
        self.v.escribe_negrita(8 + (COL - nombre.chars().count() as i32 * 8) / 2 - 1, 10, nombre, LETRA);
        self.dibuja_pantalla();
        let y = 84;
        self.regla((182, y, 96), self.vol, 100, Accion::Vol, false);
        self.regla((286, y, 50), self.lado + 100, 200, Accion::Lado, true);
        self.boton((344, y - 3, 36, 20), "EQ", Accion::VerEq, self.ver_eq);
        self.boton((384, y - 3, 46, 20), t(c"LISTA"), Accion::VerLista, self.ver_lista);
        let e = DA.con(|d| d.estado);
        for (k, a) in [Accion::Antes, Accion::Toca, Accion::Pausa, Accion::Para, Accion::Despues].into_iter().enumerate() {
            self.signo((16 + k as i32 * 41, 134, 39, 28), a, a == Accion::Toca && e == Estado::Toca || a == Accion::Pausa && e == Estado::Pausa);
        }
        self.signo((231, 134, 36, 28), Accion::Abre, false);
        self.boton((282, 134, 62, 28), t(c"AZAR"), Accion::Azar, self.lista.azar);
        let r = match self.lista.repite { Repite::Una => t(c"REP. 1"), _ => t(c"REPITE") };
        self.boton((348, 134, 82, 28), r, Accion::Repite, self.lista.repite != Repite::No);
    }
    fn dibuja_eq(&mut self, y: i32) {
        const H: i32 = 134;
        self.v.degradado(8, y, COL, H, METAL, METAL2);
        self.bisel((8, y, COL, H), false, None);
        self.boton((16, y + 8, 46, 22), "ON", Accion::EqSi, self.eq.0);
        self.boton((66, y + 8, 108, 22), t(c"AJUSTES"), Accion::EqHecho, false);
        // la curva
        let (x, w) = (182, COL - 182);
        self.bisel((x, y + 8, w, 32), true, Some(CRISTAL));
        self.v.rect(x + 1, y + 24, w - 2, 1, VERDE_NO);
        let mut e = Ecualizador::nuevo(48000);
        e.pon(true, self.eq.1, &self.eq.2);
        let (mut f, mut antes) = (30.0, None);
        for k in 0..w - 4 {
            let v = y + 24 - (e.respuesta(f) * 1.1).clamp(-14.0, 14.0) as i32;
            let a = antes.unwrap_or(v);
            self.v.rect(x + 2 + k, v.min(a), 1, (v - a).abs().max(1), if self.eq.0 { VERDE } else { 0x3A6B58 });
            antes = Some(v);
            f *= 1.0276; // de 30 a 20.000 Hz en lo que mide
        }
        const N: [&str; 11] = ["PRE", "60", "170", "310", "600", "1K", "3K", "6K", "12K", "14K", "16K"];
        for k in 0..11 {
            let (v, a) = if k == 0 { (self.eq.1, Accion::EqPrevio) } else { (self.eq.2[k - 1], Accion::EqBanda(k - 1)) };
            let q = 16 + k as i32 * 38 + if k > 0 { 8 } else { 0 };
            let (yy, h) = (y + 46, 66);
            self.bisel((q + 10, yy, 8, h), true, Some(CRISTAL));
            let d = (12 - v as i32) * (h - 12) / 24;
            let c = mezcla(0x1FA97A, COBRE, (v as i32 + 12) as u32 * 255 / 24);
            self.v.rect(q + 11, yy + d + 6, 6, h - d - 7, if self.eq.0 { c } else { mezcla(CRISTAL, c, 90) });
            self.v.degradado(q + 3, yy + d, 22, 12, 0xC9D2E3, 0x6E7B95);
            self.bisel((q + 3, yy + d, 22, 12), false, None);
            self.v.escribe(q + 14 - N[k].len() as i32 * 4, y + H - 20, N[k], GRIS);
            self.zona(q, yy - 4, 28, h + 8, a);
        }
    }
    /// Una barra para bajar, si no cabe todo.
    fn barrita(&mut self, x: i32, y: i32, h: i32, cual: usize, total: i32, caben: i32) {
        self.subidas[cual] = self.subidas[cual].clamp(0, (total - caben).max(0));
        if total <= caben { return; }
        let l = (h * caben / total).max(20);
        self.v.rect(x, y, 5, h, 0x151A24);
        self.v.rect(x, y + (h - l) * self.subidas[cual] / (total - caben), 5, l, LUZ);
    }
    fn dibuja_lista(&mut self, (x, y, w, h): (i32, i32, i32, i32)) {
        self.v.degradado(x, y, w, h, METAL, METAL2);
        self.bisel((x, y, w, h), false, None);
        let (ly, lh) = (y + 8, h - 46);
        self.bisel((x + 8, ly, w - 16, lh), true, Some(CRISTAL));
        let (n, caben) = (self.lista.v.len() as i32, (lh - 4) / FILA);
        self.alturas[0] = (ly + 2, caben, x + w);
        self.barrita(x + w - 15, ly + 2, lh - 4, 0, n, caben);
        if n == 0 { self.v.parrafo(x + 18, ly + 10, w - 40, t(c"La lista está vacía. Pulsa dos veces una canción de la biblioteca, o añade archivos con el botón +."), GRIS); }
        for k in 0..caben.min(n - self.subidas[0]) {
            let i = (k + self.subidas[0]) as usize;
            let yy = ly + 2 + k * FILA;
            if self.marcada == Some(i) { self.v.rect(x + 10, yy, w - 28, FILA, 0x1B3A5C); }
            let c = if self.lista.actual == Some(i) { 0xFFFFFF } else { VERDE };
            let e = &self.lista.v[i];
            let d = if e.ms > 0 { mmss(e.ms) } else { String::new() };
            let s = corta(&format!("{}. {}", i + 1, e.nombre), (w - 48) / 8 - letras(&d) - 1);
            self.v.escribe(x + 14, yy + 1, &s, c);
            self.v.escribe(x + w - 22 - letras(&d) * 8, yy + 1, &d, c);
            self.zona(x + 10, yy, w - 28, FILA, Accion::Fila(i));
        }
        let (by, mut bx) = (y + h - 32, x + 8);
        for (s, a, an) in [("+", Accion::Mas, 30), ("-", Accion::Quita, 30), (t(c"Vaciar"), Accion::Vacia, 64), (t(c"Guardar"), Accion::Guarda, 72), (t(c"Abrir"), Accion::Carga, 60)] {
            self.boton((bx, by, an, 24), s, a, false);
            bx += an + 4;
        }
        let s = format!("{n} · {}", mmss(self.lista.ms()));
        self.v.escribe(x + w - 10 - letras(&s) * 8, by + 4, &s, VERDE);
    }
    fn dibuja_biblioteca(&mut self, (x, y, w, h): (i32, i32, i32, i32)) {
        self.v.degradado(x, y, w, h, METAL, METAL2);
        self.bisel((x, y, w, h), false, None);
        // lo que suena, con su portada
        let mut ty = y + 8;
        let (cara, dx) = (self.portada.take(), 84);
        self.bisel((x + 8, ty, 76, 76), true, Some(CRISTAL));
        match &cara { Some((p, an)) => self.v.imagen((x + 9, ty + 1, 74, 74), p, *an), None => for r in [30, 29, 11, 10, 3] { self.v.aro(x + 46, ty + 38, r, 0x2C5A4A); } }
        self.portada = cara;
        let ahora = self.lista.actual.and_then(|i| self.lista.v.get(i)).map(|e| e.ruta.clone());
        let p = ahora.as_ref().and_then(|r| self.biblio.iter().find(|p| p.ruta == *r)).cloned();
        let caben = (w - dx - 24) / 8;
        if let Some(p) = &p {
            self.v.escribe_negrita(x + dx + 8, ty + 4, &corta(&p.titulo, caben), 0xFFFFFF);
            self.v.escribe(x + dx + 8, ty + 23, &corta(&p.artista, caben), VERDE);
            let mut l: Vec<String> = [p.album.clone(), p.genero.clone()].into_iter().filter(|s| !s.is_empty()).collect();
            if p.anio > 0 { l.push(p.anio.to_string()); }
            self.v.escribe(x + dx + 8, ty + 40, &corta(&l.join(" · "), caben), GRIS);
            let s = if p.favorita { t(c"Quitar de favoritas") } else { t(c"Favorita") };
            let an = letras(s) * 8 + 16;
            self.boton((x + dx + 8, ty + 56, an, 20), s, Accion::Corazon, p.favorita);
        } else {
            let s = if self.lista.actual.is_some() { self.titulo.clone() } else { t(c"Biblioteca").into() };
            self.v.escribe_negrita(x + dx + 8, ty + 4, &corta(&s, caben), 0xFFFFFF);
            self.v.parrafo(x + dx + 8, ty + 24, w - dx - 20, t(c"Tus grabaciones y la música del pendrive y de los discos, en MP3 o WAV."), GRIS);
        }
        ty += 84;
        // qué se mira
        let mut bx = x + 8;
        for (k, (s, _)) in VISTAS.iter().enumerate() {
            let s = t(s);
            let an = letras(s) * 8 + 14;
            if bx + an > x + w - 8 { bx = x + 8; ty += 26; }
            self.boton((bx, ty, an, 22), s, Accion::Vista(k), self.vista == k);
            bx += an + 4;
        }
        ty += 28;
        self.v.escribe(x + 10, ty + 4, t(c"Buscar"), GRIS);
        let lx = x + 18 + letras(t(c"Buscar")) * 8;
        let b = (t(c"Buscar música"), t(c"Buscando..."));
        let (trabaja, van) = BUSCA.con(|b| (b.trabaja || b.pide, b.van));
        let s = if trabaja { format!("{} {van}", b.1) } else { b.0.into() };
        let an = letras(&s) * 8 + 16;
        self.busca.dibuja(&mut self.v, (lx, ty, x + w - 16 - an - lx, 24), self.en_busca, false);
        self.zona(lx, ty, x + w - 16 - an - lx, 24, Accion::Campo);
        self.boton((x + w - 8 - an, ty, an, 24), &s, Accion::Rebusca, trabaja);
        ty += 30;
        let (mut tx, mut tw, th) = (x + 8, w - 16, y + h - 38 - ty);
        // artistas, discos o carpetas, a la izquierda
        if !self.grupos.is_empty() {
            let gw = (w * 3 / 10).clamp(130, 240);
            self.bisel((tx, ty, gw, th), true, Some(CRISTAL));
            let (n, caben) = (self.grupos.len() as i32, (th - 4) / FILA);
            self.alturas[2] = (ty + 2, caben, tx + gw);
            self.barrita(tx + gw - 7, ty + 2, th - 4, 2, n, caben);
            for k in 0..caben.min(n - self.subidas[2]) {
                let i = (k + self.subidas[2]) as usize;
                let (g, c) = self.grupos[i].clone();
                let yy = ty + 2 + k * FILA;
                let puesto = self.grupo.as_deref() == Some(&g);
                if puesto { self.v.rect(tx + 2, yy, gw - 10, FILA, 0x1B3A5C); }
                let nombre = if g.is_empty() { t(c"(sin nombre)") } else if VISTAS[self.vista].1 == Vista::Carpetas { g.rsplit('/').next().unwrap_or(&g) } else { &g };
                self.v.escribe(tx + 6, yy + 1, &corta(nombre, gw / 8 - 6), if puesto { 0xFFFFFF } else { VERDE });
                let c = c.to_string();
                self.v.escribe(tx + gw - 12 - letras(&c) * 8, yy + 1, &c, GRIS);
                self.zona(tx + 2, yy, gw - 10, FILA, Accion::Grupo(i));
            }
            tx += gw + 6;
            tw -= gw + 6;
        } else { self.alturas[2] = (0, 0, 0); }
        self.bisel((tx, ty, tw, th), true, Some(CRISTAL));
        // las columnas: título, artista, disco (si cabe), y lo que dura
        let ancha = tw > 520;
        let (c1, c2, c3) = (tw * if ancha { 40 } else { 56 } / 100, tw * 26 / 100, 56);
        let grab = VISTAS[self.vista].1 == Vista::Grabaciones;
        let cab: Vec<(&str, i32, i32, u8)> = if grab { alloc::vec![(t(c"Título"), 6, tw - 6 - 136 - c3, 0), (t(c"Fecha"), tw - 136 - c3, 130, 4), (t(c"Dura"), tw - c3, c3 - 8, 3)] } else { let mut v = alloc::vec![(t(c"Título"), 6, c1 - 12, 0), (t(c"Artista"), c1, if ancha { c2 - 8 } else { tw - c1 - c3 - 4 }, 1)]; if ancha { v.push((t(c"Álbum"), c1 + c2, tw - c1 - c2 - c3 - 4, 2)); } v.push((t(c"Dura"), tw - c3, c3 - 8, 3)); v };
        self.v.rect(tx + 1, ty + 1, tw - 2, 20, METAL);
        let puesto = match self.orden { Orden::Titulo => 0, Orden::Artista => 1, Orden::Disco => 2, Orden::Duracion => 3, Orden::Fecha => 4 };
        for &(s, cx, cw, o) in &cab {
            self.v.escribe(tx + cx, ty + 3, s, if o == puesto { VERDE } else { GRIS });
            self.zona(tx + cx, ty, cw, 20, Accion::Orden(o));
        }
        let (n, caben) = (self.ven.len() as i32, (th - 24) / FILA);
        self.alturas[1] = (ty + 22, caben, tx + tw);
        self.barrita(tx + tw - 7, ty + 22, th - 24, 1, n, caben);
        if n == 0 {
            let s = if self.biblio.is_empty() && trabaja { t(c"Buscando música en el equipo...") } else if self.biblio.is_empty() { t(c"No hay música todavía. Copia tus MP3 o WAV al pendrive o a un disco y pulsa Buscar música. Lo que grabes con la Grabadora o de la Radio sale en Grabaciones.") } else { t(c"Aquí no hay nada.") };
            self.v.parrafo(tx + 12, ty + 32, tw - 30, s, GRIS);
        }
        for k in 0..caben.min(n - self.subidas[1]) {
            let i = (k + self.subidas[1]) as usize;
            let p = &self.biblio[self.ven[i]];
            let yy = ty + 22 + k * FILA;
            let suena = ahora.as_deref() == Some(&p.ruta);
            let c = if suena { 0xFFFFFF } else { LETRA };
            let v: Vec<(String, u32)> = cab.iter().map(|c0| match c0.3 { 0 => (format!("{}{}", if p.favorita { "♥ " } else { "" }, p.titulo), c), 1 => (p.artista.clone(), GRIS), 2 => (p.album.clone(), GRIS), 3 => (mmss(p.ms), if suena { 0xFFFFFF } else { VERDE }), _ => (cuando(p.fecha), GRIS) }).collect();
            if self.elegida == Some(i) { self.v.rect(tx + 2, yy, tw - 10, FILA, 0x1B3A5C); } else if k % 2 == 1 { self.v.rect(tx + 2, yy, tw - 10, FILA, 0x0A0F16); }
            for (&(_, cx, cw, o), (s, c)) in cab.iter().zip(&v) {
                let s = corta(s, cw / 8);
                self.v.escribe(if o == 3 { tx + tw - 12 - letras(&s) * 8 } else { tx + cx }, yy + 1, &s, *c);
            }
            self.zona(tx + 2, yy, tw - 10, FILA, Accion::Pista(i));
        }
        let by = y + h - 32;
        self.boton((x + 8, by, 100, 24), t(c"Tocar todo"), Accion::TocaTodo, false);
        self.boton((x + 112, by, 152, 24), t(c"Añadir a la lista"), Accion::MeteTodo, false);
        let s = format!("{} · {}", self.ven.len(), mmss(self.ven.iter().map(|&i| self.biblio[i].ms).sum()));
        self.v.escribe(x + w - 10 - letras(&s) * 8, by + 4, &s, VERDE);
    }
    fn dibuja(&mut self) {
        let (w, h) = (self.v.ancho(), self.v.alto());
        self.zonas.clear();
        self.v.empieza(0);
        self.v.rect(0, 0, w, h, 0x10141C);
        self.dibuja_mandos();
        let mut y = 176;
        if self.ver_eq { self.dibuja_eq(y); y += 138; }
        let ancha = w >= 780;
        // si no caben las dos cosas a la vez, el botón LISTA cambia de una a otra
        if self.ver_lista { self.dibuja_lista((8, y, COL, h - y - 8)); } else if !ancha { self.dibuja_biblioteca((8, y, w - 16, h - y - 8)); } else { self.alturas[0] = (0, 0, 0); }
        if ancha { self.dibuja_biblioteca((COL + 14, 8, w - COL - 22, h - 16)); }
        self.v.presenta();
        self.t_pintado = ahora_ms();
    }

    // ------------------------------------------------------------------ tocar
    fn dile(&mut self, s: &str) { self.aviso = (ahora_ms() + 2500, s.into()); }
    fn registra(&self, s: &str) { if let Ok(s) = CString::new(format!("[prueba] musica: {s}")) { anota(&s); } }
    fn ajusta(&mut self) {
        let (v, l, e) = (self.vol, self.lado, self.eq);
        PIDE.con(|p| (p.vol, p.lado, p.eq, p.cambia) = (v, l, e, true));
        self.toca_guardar = ahora_ms() + 1500;
    }
    /// Toca la entrada `i` de la lista. `ya`: sin esperar a que acabe lo que suena.
    fn toca(&mut self, i: usize, ms: u64, ya: bool, suena: bool) {
        let Some(e) = self.lista.v.get(i) else { return };
        let ruta = e.ruta.clone();
        self.lista.pon(i);
        self.titulo = format!("{}. {}", i + 1, self.lista.v[i].nombre);
        if self.lista.v[i].ms > 0 { self.titulo.push_str(&format!(" ({})", mmss(self.lista.v[i].ms))); }
        let r = ruta.clone();
        PIDE.con(|p| { (p.carga, p.ya) = (Some((r, ms, suena)), ya); (p.salta, p.toca, p.para) = (None, None, false); });
        self.arranco = ahora_ms();
        self.contada = false;
        self.portada = self.busca_portada(&ruta);
        let c = self.alturas[0].1;
        if c > 0 && !(self.subidas[0]..self.subidas[0] + c).contains(&(i as i32)) { self.subidas[0] = (i as i32 - c / 2).max(0); }
        self.toca_guardar = ahora_ms() + 1500;
        self.registra(&format!("toca {} {}{}", i + 1, self.lista.v[i].nombre, if self.portada.is_some() { ", con portada" } else { "" }));
    }
    fn busca_portada(&self, ruta: &str) -> Option<(Vec<u32>, usize)> {
        let d = mira(ruta)?;
        if let Some(p) = etiquetas(ruta, d.tam, true).portada && let Some(i) = abre_imagen(&p) { return Some(i); }
        let c = ruta.rsplit_once('/')?.0;
        if c.ends_with("/GRABACIONES") { return None; }
        let n = carpeta(c).into_iter().find(|d| !d.carpeta && d.tam < 12 << 20 && { let n = d.nombre.to_ascii_lowercase(); (n.ends_with(".jpg") || n.ends_with(".jpeg") || n.ends_with(".png")) && ["cover", "folder", "front", "portada", "album"].iter().any(|x| n.contains(x)) })?;
        abre_imagen(&lee_t(&format!("{c}/{}", n.nombre))?)
    }
    fn manda(&mut self, a: Accion) {
        let e = DA.con(|d| d.estado);
        match a {
            Accion::Toca => match e {
                Estado::Pausa => PIDE.con(|p| p.toca = Some(true)),
                Estado::Toca => if let Some(i) = self.lista.actual { self.toca(i, 0, true, true); },
                Estado::Parado => { let i = self.marcada.filter(|_| self.lista.actual.is_none()).or(self.lista.actual).or_else(|| self.lista.siguiente(false, self.dado())); match i { Some(i) => self.toca(i, 0, true, true), None => if !self.ven.is_empty() { self.mete_todo(true); } } }
            },
            Accion::Pausa => match e { Estado::Toca => PIDE.con(|p| p.toca = Some(false)), Estado::Pausa => PIDE.con(|p| p.toca = Some(true)), _ => {} },
            Accion::Para => PIDE.con(|p| p.para = true),
            Accion::Antes => {
                // pasados unos segundos, vuelve al principio de la misma
                let i = if DA.con(|d| d.ms) > 4000 && e == Estado::Toca { self.lista.actual } else { self.lista.anterior() };
                if let Some(i) = i { self.toca(i, 0, true, e != Estado::Pausa); }
            }
            Accion::Despues => { let d = self.dado(); if let Some(i) = self.lista.siguiente(false, d) { self.toca(i, 0, true, e != Estado::Pausa); } }
            _ => {}
        }
    }
    fn dado(&self) -> u32 { let t = ahora_ms(); (t ^ t >> 7).wrapping_mul(0x9E37_79B9) as u32 >> 5 }
    fn mete(&mut self, i: usize) -> usize { let p = &self.biblio[i]; self.lista.mete(&p.ruta, &p.nombre(), p.ms) }
    fn mete_todo(&mut self, toca: bool) {
        if toca { self.lista.vacia(); self.subidas[0] = 0; self.marcada = None; }
        let mut v = self.ven.clone();
        // en «Artistas», «Álbumes» o «Carpetas» sin elegir ninguno, todos, disco a disco
        if v.is_empty() && !self.grupos.is_empty() { v = elige(&self.biblio, VISTAS[self.vista].1, None, self.busca.t(), Orden::Disco, false); }
        for &i in v.iter().take(5000) { self.mete(i); }
        self.registra(&format!("{} a la lista", v.len()));
        if toca { let d = self.dado(); if let Some(i) = self.lista.siguiente(true, d) { self.toca(i, 0, true, true); } }
        self.toca_guardar = ahora_ms() + 500;
    }
    /// Un archivo (o una lista M3U, o una carpeta) que llega de fuera.
    fn mete_archivo(&mut self, r: &str) -> Option<usize> {
        let d = mira(r)?;
        if d.carpeta {
            let mut v: Vec<String> = carpeta(r).into_iter().filter(|d| !d.carpeta && suena(&d.nombre)).map(|d| d.nombre).collect();
            v.sort_by(|a, b| compara(a, b));
            return v.into_iter().filter_map(|n| self.mete_archivo(&format!("{r}/{n}"))).min();
        }
        let n = r.to_ascii_lowercase();
        if n.ends_with(".m3u") || n.ends_with(".m3u8") {
            let (i, b) = (self.lista.v.len(), lee_t(r)?);
            return (self.lista.mete_m3u(&String::from_utf8_lossy(&b), r.rsplit_once('/').map_or("", |c| c.0)) > 0).then_some(i);
        }
        let p = match self.biblio.iter().find(|p| p.ruta == r) { Some(p) => p.clone(), None => una(r, &d)? };
        Some(self.lista.mete(&p.ruta, &p.nombre(), p.ms))
    }

    // ------------------------------------------------------------------ la biblioteca
    fn rehaz(&mut self) {
        let v = VISTAS[self.vista].1;
        self.grupos = if matches!(v, Vista::Artistas | Vista::Discos | Vista::Carpetas) { grupos(&self.biblio, v) } else { Vec::new() };
        if !self.grupos.is_empty() && !self.grupo.as_ref().is_some_and(|g| self.grupos.iter().any(|x| x.0 == *g)) { self.grupo = Some(self.grupos[0].0.clone()); }
        // buscando, se busca en todos los grupos
        let de = if self.grupos.is_empty() || !self.busca.t().trim().is_empty() { None } else { self.grupo.as_deref() };
        self.ven = elige(&self.biblio, v, de, self.busca.t(), self.orden, self.al_reves);
        self.elegida = None;
    }
    fn rebusca(&mut self) {
        let v = self.biblio.clone();
        BUSCA.con(|b| if !b.trabaja && !b.pide { (b.conocidas, b.pide) = (v, true) });
    }
    fn guarda_indice(&self) { let mut t = String::from("RUMUSICA1\n"); for p in &self.biblio { t.push_str(&p.linea()); } guarda_t(INDICE, t.as_bytes()); }
    fn guarda_ajustes(&mut self) {
        self.toca_guardar = 0;
        let e: Vec<String> = self.eq.2.iter().map(|v| v.to_string()).collect();
        let r = match self.lista.repite { Repite::No => 0, Repite::Todo => 1, Repite::Una => 2 };
        let t = format!("vol={}\nlado={}\neq={}\nprevio={}\nbandas={}\nver_eq={}\nver_lista={}\nazar={}\nrepite={r}\nqueda={}\nbarras={}\nvista={}\nactual={}\nms={}\n", self.vol, self.lado, self.eq.0 as u8, self.eq.1, e.join(","), self.ver_eq as u8, self.ver_lista as u8, self.lista.azar as u8, self.queda as u8, self.barras, self.vista, self.lista.actual.map_or(-1, |i| i as i64), DA.con(|d| d.ms));
        guarda_t(AJUSTES_T, t.as_bytes());
        guarda_t(LISTA_T, self.lista.m3u().as_bytes());
    }
    fn recuerda(&mut self) -> (Option<usize>, u64) {
        let (mut actual, mut ms) = (None, 0);
        if let Some(b) = lee_t(LISTA_T) { self.lista.mete_m3u(&String::from_utf8_lossy(&b), "/sys"); }
        if let Some(b) = lee_t(AJUSTES_T) {
            for (k, v) in String::from_utf8_lossy(&b).lines().filter_map(|l| l.split_once('=')) {
                let n: i64 = v.parse().unwrap_or(0);
                match k {
                    "vol" => self.vol = n.clamp(0, 100) as i32,
                    "lado" => self.lado = n.clamp(-100, 100) as i32,
                    "eq" => self.eq.0 = n != 0,
                    "previo" => self.eq.1 = n.clamp(-12, 12) as i8,
                    "bandas" => for (b, v) in self.eq.2.iter_mut().zip(v.split(',')) { *b = v.parse::<i8>().unwrap_or(0).clamp(-12, 12); },
                    "ver_eq" => self.ver_eq = n != 0,
                    "ver_lista" => self.ver_lista = n != 0,
                    "azar" => self.lista.azar = n != 0,
                    "repite" => self.lista.repite = match n { 1 => Repite::Todo, 2 => Repite::Una, _ => Repite::No },
                    "queda" => self.queda = n != 0,
                    "barras" => self.barras = n.clamp(0, 2) as u8,
                    "vista" => self.vista = (n.max(0) as usize).min(VISTAS.len() - 1),
                    "actual" => actual = usize::try_from(n).ok().filter(|&i| i < self.lista.v.len()),
                    "ms" => ms = n.max(0) as u64,
                    _ => {}
                }
            }
        }
        if let Some(b) = lee_t(INDICE) { self.biblio = String::from_utf8_lossy(&b).lines().skip(1).filter_map(Pista::de_linea).collect(); }
        (actual, ms)
    }
    fn cambia_favorita(&mut self, ruta: &str) {
        if let Some(p) = self.biblio.iter_mut().find(|p| p.ruta == ruta) { p.favorita = !p.favorita; }
        self.guarda_indice();
        self.rehaz();
    }
    fn menu_pista(&mut self, i: usize, x: i32, y: i32) {
        let p = self.biblio[self.ven[i]].clone();
        let fav = if p.favorita { trad(c"Quitar de favoritas") } else { trad(c"Favorita") };
        match self.v.menu(x, y, &[c"Tocar", c"Añadir a la lista", c"Tocar después de esta", fav, c"Cambiar nombre...", c"Abrir la carpeta", c"Enviar a la papelera"]) {
            Some(0) => { let k = self.mete(self.ven[i]); self.toca(k, 0, true, true); }
            Some(1) => { self.mete(self.ven[i]); }
            Some(2) => { let k = self.mete(self.ven[i]); if let Some(a) = self.lista.actual { self.lista.mueve(k, a + 1); } }
            Some(3) => self.cambia_favorita(&p.ruta),
            Some(4) => if let (Some((c, n)), true) = (p.ruta.rsplit_once('/'), true) && let Some(nuevo) = pide(c"Cambiar nombre", c"Nuevo nombre del archivo:", n) {
                let (e, nuevo) = (n.rsplit_once('.').map_or("", |e| e.1), nuevo.replace('/', "-"));
                let nuevo = if suena(&nuevo) { nuevo } else { format!("{nuevo}.{e}") };
                let r = format!("{c}/{nuevo}");
                if mira(&r).is_none() && renombra(&p.ruta, &r) {
                    for e in self.lista.v.iter_mut().filter(|e| e.ruta == p.ruta) { e.ruta = r.clone(); }
                    if let Some(q) = self.biblio.iter_mut().find(|q| q.ruta == p.ruta) { let e = ru_musica::etiquetas::del_nombre(&r); q.ruta = r; if p.es_grabacion() || p.artista.is_empty() { (q.titulo, q.artista) = (e.titulo, e.artista); } }
                    self.guarda_indice();
                    self.rehaz();
                } else { self.dile(t(c"No se ha podido cambiar el nombre")); }
            },
            Some(5) => if let (Some((c, _)), Ok(b)) = (p.ruta.rsplit_once('/'), CString::new(p.ruta.as_str())) { let _ = b; if let Ok(c) = CString::new(c) { abre(c"/rd/bin/files", &c); } },
            Some(6) => if confirma(c"Música", &format!("{} {}", t(c"¿Enviar a la papelera?"), p.titulo)) {
                if self.lista.actual.is_some_and(|a| self.lista.v[a].ruta == p.ruta) { PIDE.con(|p| p.para = true); duerme(60); }
                if a_la_papelera(&p.ruta) {
                    while let Some(k) = self.lista.v.iter().position(|e| e.ruta == p.ruta) { self.lista.quita(k); }
                    self.biblio.retain(|q| q.ruta != p.ruta);
                    self.guarda_indice();
                    self.rehaz();
                } else { self.dile(t(c"No se ha podido borrar")); }
            },
            _ => {}
        }
    }

    // ------------------------------------------------------------------ ratón y teclado
    /// Una regla que se está arrastrando.
    fn arrastra(&mut self, a: Accion, x: i32, y: i32, suelta: bool) {
        match a {
            Accion::Vol => { self.vol = ((x - 189) * 100 / 82).clamp(0, 100); self.dile(&format!("{} {} %", t(c"Volumen"), self.vol)); self.ajusta(); }
            Accion::Lado => {
                let v = ((x - 293) * 200 / 36 - 100).clamp(-100, 100);
                self.lado = if v.abs() < 14 { 0 } else { v };
                let s = if self.lado == 0 { t(c"Equilibrio: centro").into() } else { format!("{} {} %", if self.lado < 0 { t(c"Izquierda") } else { t(c"Derecha") }, self.lado.abs()) };
                self.dile(&s);
                self.ajusta();
            }
            Accion::Posicion => {
                let dura = DA.con(|d| d.dura);
                let ms = dura * (x - 30).clamp(0, COL - 44) as u64 / (COL - 44) as u64;
                if dura > 0 { self.dile(&format!("{} / {}", mmss(ms), mmss(dura))); }
                if suelta && dura > 0 { self.aviso.0 = 0; self.salta_a(ms); }
            }
            Accion::EqPrevio | Accion::EqBanda(_) => {
                let y0 = 176 + 46;
                let v = (12 - (y - y0 - 6) * 24 / 54).clamp(-12, 12) as i8;
                let s = if let Accion::EqBanda(k) = a { self.eq.2[k] = v; let f = BANDAS[k]; if f >= 1000 { format!("{} kHz", f / 1000) } else { format!("{f} Hz") } } else { self.eq.1 = v; "PRE".into() };
                self.dile(&format!("EQ {s}: {v:+} dB"));
                self.ajusta();
            }
            _ => {}
        }
    }
    fn salta_a(&mut self, ms: u64) { PIDE.con(|p| p.salta = Some(ms)); self.registra(&format!("salta a {ms} ms")); }
    fn haz(&mut self, a: Accion, e: &Evento) {
        let derecho = e.boton & 2 != 0;
        self.en_busca = a == Accion::Campo;
        match a {
            Accion::Antes | Accion::Toca | Accion::Pausa | Accion::Para | Accion::Despues => self.manda(a),
            Accion::Abre => if let Some(r) = elige_archivo(c"Abrir sonido", c"mp3,wav,mp2,m3u,m3u8") { self.abre(&r); },
            Accion::Azar => { self.lista.azar = !self.lista.azar; self.toca_guardar = ahora_ms() + 500; }
            Accion::Repite => { self.lista.repite = match self.lista.repite { Repite::No => Repite::Todo, Repite::Todo => Repite::Una, Repite::Una => Repite::No }; self.toca_guardar = ahora_ms() + 500; }
            Accion::VerEq => { self.ver_eq = !self.ver_eq; self.toca_guardar = ahora_ms() + 500; }
            Accion::VerLista => { self.ver_lista = !self.ver_lista; self.toca_guardar = ahora_ms() + 500; }
            Accion::Tiempo => self.queda = !self.queda,
            Accion::Barras => self.barras = (self.barras + 1) % 3,
            Accion::EqSi => { self.eq.0 = !self.eq.0; self.ajusta(); }
            Accion::EqHecho => {
                let n: Vec<CString> = AJUSTES.iter().filter_map(|a| CString::new(a.0).ok()).collect();
                if let Some(k) = self.v.menu(66, 176 + 32, &n.iter().map(|s| s.as_c_str()).collect::<Vec<_>>()) { self.eq = (true, AJUSTES[k].1, AJUSTES[k].2); self.ajusta(); self.registra(&format!("ecualizador {}", AJUSTES[k].0)); }
            }
            Accion::Posicion | Accion::Vol | Accion::Lado | Accion::EqPrevio | Accion::EqBanda(_) => {
                if derecho || self.v.veces(e) == 2 { match a { Accion::Lado => self.lado = 0, Accion::EqPrevio => self.eq.1 = 0, Accion::EqBanda(k) => self.eq.2[k] = 0, _ => return } self.ajusta(); } else { self.arrastra(a, e.x, e.y, false); }
            }
            Accion::Fila(i) => {
                let doble = self.v.veces(e) == 2 && self.marcada == Some(i);
                self.marcada = Some(i);
                if derecho {
                    self.dibuja();
                    match self.v.menu(e.x, e.y, &[c"Tocar", c"Subir", c"Bajar", c"Quitar de la lista"]) {
                        Some(0) => self.toca(i, 0, true, true),
                        Some(1) if i > 0 => { self.lista.mueve(i, i - 1); self.marcada = Some(i - 1); }
                        Some(2) if i + 1 < self.lista.v.len() => { self.lista.mueve(i, i + 1); self.marcada = Some(i + 1); }
                        Some(3) => self.quita(i),
                        _ => {}
                    }
                } else if doble { self.toca(i, 0, true, true); }
            }
            Accion::Mas => match self.v.menu(16, self.v.alto() - 100, &[c"Añadir archivo...", c"Añadir carpeta..."]) {
                Some(0) => if let Some(r) = elige_archivo(c"Abrir sonido", c"mp3,wav,mp2,m3u,m3u8") { self.mete_archivo(&r); },
                Some(1) => if let Some(r) = elige_carpeta(c"Añadir carpeta...") && self.mete_archivo(&r).is_none() { self.dile(t(c"Ahí no hay música")); },
                _ => {}
            },
            Accion::Quita => if let Some(i) = self.marcada.or(self.lista.actual) { self.quita(i) },
            Accion::Vacia => { self.lista.vacia(); self.marcada = None; self.toca_guardar = ahora_ms() + 500; }
            Accion::Guarda => {
                let d = format!("{}/lista.m3u", documentos_t());
                if let Some(r) = elige_guardar(c"Guardar la lista", c"m3u", &d) { let s = if guarda_t(&r, self.lista.m3u().as_bytes()) { t(c"Lista guardada") } else { t(c"No se ha podido guardar") }; self.dile(s); }
            }
            Accion::Carga => if let Some(r) = elige_archivo(c"Abrir una lista", c"m3u,m3u8") { self.lista.vacia(); self.abre(&r); },
            Accion::Vista(k) => { self.vista = k; self.grupo = None; (self.orden, self.al_reves) = (Orden::Titulo, false); (self.subidas[1], self.subidas[2]) = (0, 0); self.rehaz(); self.toca_guardar = ahora_ms() + 500; }
            Accion::Grupo(i) => { self.grupo = Some(self.grupos[i].0.clone()); self.subidas[1] = 0; self.rehaz(); if self.v.veces(e) == 2 { self.mete_todo(true); } }
            Accion::Orden(o) => {
                let o = [Orden::Titulo, Orden::Artista, Orden::Disco, Orden::Duracion, Orden::Fecha][o as usize];
                if self.orden == o { self.al_reves = !self.al_reves; } else { (self.orden, self.al_reves) = (o, false); }
                self.rehaz();
            }
            Accion::Pista(i) => {
                let doble = self.v.veces(e) == 2 && self.elegida == Some(i);
                self.elegida = Some(i);
                if derecho { self.dibuja(); self.menu_pista(i, e.x, e.y); } else if doble { let k = self.mete(self.ven[i]); self.toca(k, 0, true, true); }
            }
            Accion::TocaTodo => self.mete_todo(true),
            Accion::MeteTodo => match self.elegida { Some(i) => { self.mete(self.ven[i]); self.toca_guardar = ahora_ms() + 500; } None => self.mete_todo(false) },
            Accion::Rebusca => self.rebusca(),
            Accion::Campo => self.busca.pulsa(&mut self.v, e),
            Accion::Corazon => if let Some(r) = self.lista.actual.map(|i| self.lista.v[i].ruta.clone()) { self.cambia_favorita(&r) },
        }
    }
    fn quita(&mut self, i: usize) {
        self.lista.quita(i);
        self.marcada = if self.lista.v.is_empty() { None } else { Some(i.min(self.lista.v.len() - 1)) };
        self.toca_guardar = ahora_ms() + 500;
    }
    /// Abre un archivo y lo toca. El que ya está en la lista no se repite.
    fn abre(&mut self, r: &str) { match self.lista.v.iter().position(|e| e.ruta == r).or_else(|| self.mete_archivo(r)) { Some(i) => self.toca(i, 0, true, true), None => { self.registra("no se puede tocar"); self.dile(t(c"No se puede tocar ese archivo")) } } }
    fn teclado(&mut self, e: &Evento) -> bool {
        if self.en_busca {
            match e.letra { 27 => { self.en_busca = false; if !self.busca.t().is_empty() { self.busca.vacia(); self.rehaz(); } } 13 | 10 => { self.en_busca = false; if !self.ven.is_empty() { self.elegida = Some(0); } } _ => if self.busca.tecla(e) { self.subidas[1] = 0; self.rehaz(); } }
            return true;
        }
        let ms = DA.con(|d| d.ms);
        match (char::from_u32(e.letra).unwrap_or('\0').to_ascii_lowercase(), e.tecla) {
            ('\u{6}' | 'j', _) => self.en_busca = true, // Ctrl+F, o J
            ('\u{1b}', _) => return false,
            // las de siempre: Z X C V B
            ('z', _) => self.manda(Accion::Antes),
            ('x', _) => self.manda(Accion::Toca),
            ('c', _) => self.manda(Accion::Pausa),
            (' ', _) => self.manda(if DA.con(|d| d.estado) == Estado::Parado { Accion::Toca } else { Accion::Pausa }),
            ('v', _) => self.manda(Accion::Para),
            ('b', _) => self.manda(Accion::Despues),
            ('s', _) => self.haz(Accion::Azar, e),
            ('r', _) => self.haz(Accion::Repite, e),
            ('l', _) => self.haz(Accion::Abre, e),
            ('\r' | '\n', _) => if let Some(i) = self.elegida { let k = self.mete(self.ven[i]); self.toca(k, 0, true, true); } else if let Some(i) = self.marcada { self.toca(i, 0, true, true); },
            (_, 0x4C) => if let Some(i) = self.marcada { self.quita(i) },
            (_, 0x4F) => self.salta_a(ms + 5000),
            (_, 0x50) => self.salta_a(ms.saturating_sub(5000)),
            (_, 0x52) => { self.vol = (self.vol + 4).min(100); self.ajusta(); }
            (_, 0x51) => { self.vol = (self.vol - 4).max(0); self.ajusta(); }
            _ => {}
        }
        true
    }
    /// Un evento. `false` para cerrar.
    fn evento(&mut self, e: Evento) -> bool {
        match e.tipo {
            CERRAR => return false,
            PULSA => {
                self.raton = (e.x, e.y);
                let a = self.zonas.iter().rev().find(|z| (z.x..z.x + z.w).contains(&e.x) && (z.y..z.y + z.h).contains(&e.y)).map(|z| z.a);
                self.agarra = a.filter(|_| e.boton & 1 != 0);
                match a { Some(a) => self.haz(a, &e), None => self.en_busca = false }
                self.dibuja();
            }
            MUEVE => {
                self.raton = (e.x, e.y);
                match self.agarra {
                    Some(a @ (Accion::Vol | Accion::Lado | Accion::Posicion | Accion::EqPrevio | Accion::EqBanda(_))) => { self.arrastra(a, e.x, e.y, false); self.dibuja(); }
                    // una fila de la lista se lleva a otro sitio
                    Some(Accion::Fila(i)) => {
                        let (y, caben, _) = self.alturas[0];
                        let j = ((e.y - y) / FILA).clamp(0, (caben - 1).max(0)) + self.subidas[0];
                        if j as usize != i && (j as usize) < self.lista.v.len() { self.lista.mueve(i, j as usize); self.agarra = Some(Accion::Fila(j as usize)); self.marcada = Some(j as usize); self.dibuja(); }
                    }
                    _ => {}
                }
            }
            SUELTA => { if let Some(a) = self.agarra.take() { if a == Accion::Posicion { self.arrastra(a, e.x, e.y, true); } self.dibuja(); } }
            RUEDA => {
                let n = -(e.tecla as i32) * 3;
                let (x, y) = self.raton;
                if y < 176 && x < COL + 8 { self.vol = (self.vol - n * 2).clamp(0, 100); self.dile(&format!("{} {} %", t(c"Volumen"), self.vol)); self.ajusta(); }
                else if self.alturas[0].1 > 0 && x < COL + 8 { self.subidas[0] += n; }
                else if self.alturas[2].1 > 0 && x < self.alturas[2].2 { self.subidas[2] += n; }
                else { self.subidas[1] += n; }
                self.dibuja();
            }
            TECLA => { if !self.teclado(&e) { return false; } self.dibuja(); }
            REDIBUJA | CAMBIA => self.dibuja(),
            _ => {}
        }
        true
    }
    /// Lo que hay que mirar de vez en cuando.
    fn repasa(&mut self) {
        let (acabadas, fallos, estado, ms, dura) = DA.con(|d| (d.acabadas, d.fallos, d.estado, d.ms, d.dura));
        if fallos != self.fallos {
            self.fallos = fallos;
            self.seguidos += 1;
            self.registra("no se puede tocar");
            self.dile(t(c"No se puede tocar ese archivo"));
            // que una lista llena de archivos que faltan no dé vueltas sin fin
            if self.seguidos < 8 && self.lista.v.len() > 1 { let d = self.dado(); if let Some(i) = self.lista.siguiente(true, d).filter(|&i| Some(i) != self.lista.actual) { self.toca(i, 0, true, true); } }
            self.dibuja();
        }
        if acabadas != self.acabadas {
            self.acabadas = acabadas;
            self.registra("acaba");
            let d = self.dado();
            if let Some(i) = self.lista.siguiente(true, d) { self.toca(i, 0, false, true); }
            self.dibuja();
        }
        if estado == Estado::Toca && !self.contada && (ms > 20_000 || ms > dura / 2) {
            // ya cuenta como oída
            (self.contada, self.seguidos) = (true, 0);
            let r = self.lista.actual.map(|i| self.lista.v[i].ruta.clone());
            if let Some(p) = self.biblio.iter_mut().find(|p| Some(&p.ruta) == r.as_ref()) { p.veces += 1; p.oida = segundos(); }
            self.guarda_indice();
        }
        let t0 = ahora_ms();
        if t0 > self.t_recado + 250 {
            self.t_recado = t0;
            if mira(RECADO).is_some_and(|d| d.tam > 0) && let Some(b) = lee_t(RECADO) {
                borra(RECADO);
                for l in String::from_utf8_lossy(&b).lines() {
                    match l.split_once(' ') {
                        Some(("abre", r)) => self.abre(r),
                        Some(("orden", o)) => { self.manda(match o { "toca" => if estado == Estado::Parado { Accion::Toca } else { Accion::Pausa }, "para" => Accion::Para, "anterior" => Accion::Antes, _ => Accion::Despues }); self.registra(&format!("recado {o}")); }
                        _ => {}
                    }
                }
                self.dibuja();
            }
            if let Some(v) = BUSCA.con(|b| b.halladas.take()) {
                // lo que se haya marcado mientras buscaba, no se pierde
                let antes = core::mem::replace(&mut self.biblio, v);
                for a in antes.iter().filter(|a| a.favorita || a.veces > 0) { if let Some(p) = self.biblio.iter_mut().find(|p| p.ruta == a.ruta) { (p.favorita, p.veces, p.oida) = (a.favorita, a.veces, a.oida); } }
                self.registra(&format!("biblioteca, {} pistas y {} grabaciones", self.biblio.len(), self.biblio.iter().filter(|p| p.es_grabacion()).count()));
                self.guarda_indice();
                self.rehaz();
                self.dibuja();
            } else if BUSCA.con(|b| b.trabaja) { self.dibuja(); }
            if self.toca_guardar > 0 && t0 > self.toca_guardar { self.guarda_ajustes(); }
        }
    }
}
/// Lo que va por delante el sonido que se calcula: la cola y lo que la tarjeta tiene ya copiado.
const ATRASO: usize = ADELANTO + 30 * 1024;
fn documentos_t() -> String { documentos().c().to_str().unwrap_or("/sys").into() }
/// «22/12/2026 12:30»
fn cuando(s: u64) -> String { if s == 0 { return String::new(); } let f = de_segundos(s); format!("{} {:02}:{:02}", dia(s), f[3], f[4]) }

#[unsafe(no_mangle)]
extern "C" fn main(a: *const core::ffi::c_char) -> i32 {
    let a = argumentos(a);
    // si ya hay uno abierto, se le pasa el recado
    let mut p = [Proceso::NADA; 64];
    let n = procesos(&mut p);
    if p[..n].iter().filter(|p| p.nombre() == "player").count() > 1 {
        if !a.is_empty() && !a.starts_with("--") { guarda_t(RECADO, format!("abre {a}\n").as_bytes()); }
        return 0;
    }
    borra(RECADO);
    let s = Sistema::lee();
    let Some(v) = Ventana::nueva(c"Música", (s.ancho as i32 - 24).clamp(446, 1010), (s.alto as i32 - 104).clamp(400, 640), CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let mut m = Musica {
        v, lista: Lista::default(), biblio: Vec::new(), ven: Vec::new(), grupos: Vec::new(), vista: 0, grupo: None, orden: Orden::Titulo, al_reves: false, busca: Campo::nuevo("").con_sitio(80), en_busca: false, elegida: None, marcada: None,
        vol: 80, lado: 0, eq: (false, 0, [0; 10]), ver_eq: true, ver_lista: true, queda: false, barras: 0,
        titulo: t(c"Ru Flux Música").into(), portada: None, acabadas: 0, fallos: 0, seguidos: 0, contada: true,
        zonas: Vec::new(), agarra: None, raton: (-1, -1), subidas: [0; 3], alturas: [(0, 0, 0); 3], espectro: Espectro::nuevo(48000), alto: [0.0; BARRAS], pico: [0.0; BARRAS], t_pintado: 0, t_recado: 0, aviso: (0, String::new()), toca_guardar: 0, arranco: 0,
    };
    let (actual, ms) = m.recuerda();
    m.ajusta();
    m.toca_guardar = 0;
    if !hay() { m.aviso = (u64::MAX, t(c"Este equipo no tiene tarjeta de sonido").into()); }
    hilo(sonido);
    hilo(buscador);
    m.rehaz();
    m.dibuja();
    let (x, y) = m.v.en_pantalla(0, 0);
    m.registra(&format!("abierto en {x},{y}, {} pistas en la biblioteca y {} en la lista", m.biblio.len(), m.lista.v.len()));
    if !a.is_empty() && !a.starts_with("--") { m.abre(a); } else if let Some(i) = actual { m.toca(i, ms, false, a == "--sigue"); } else if a == "--sigue" { m.manda(Accion::Toca); }
    m.rebusca();
    m.dibuja();
    loop {
        let estado = DA.con(|d| d.estado);
        if let Some(e) = m.v.espera(if estado == Estado::Toca { 25 } else { 200 }) {
            if !m.evento(e) { break; }
            // de los movimientos del ratón, solo el último
        }
        m.repasa();
        if (estado != Estado::Parado || m.alto.iter().any(|&a| a > 0.0) || m.aviso.0 > 0) && ahora_ms() > m.t_pintado + if estado == Estado::Toca { 30 } else { 180 } {
            if m.aviso.0 != u64::MAX && m.aviso.0 < ahora_ms() { m.aviso.0 = 0; }
            // solo la parte que se mueve
            m.zonas.retain(|z| !matches!(z.a, Accion::Tiempo | Accion::Barras | Accion::Posicion));
            m.dibuja_pantalla();
            m.v.presenta_trozo(8, 28, COL, 100);
            m.t_pintado = ahora_ms();
        }
    }
    if m.lista.actual.is_some() || m.toca_guardar > 0 { m.guarda_ajustes(); }
    PIDE.con(|p| p.para = true);
    duerme(60);
    0
}
