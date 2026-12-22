//! Monitor del sistema: procesador (en total y cada núcleo con su gráfica), memoria (cantidades y porcentaje), qué frena al equipo
//! (el bus de la memoria, la espera del procesador y el disco) y programas abiertos.
#![no_std]
#![no_main]
use core::fmt::Write;
use ru_programa::bus::{freno, Bus, EsperaDe, Freno, Ritmo, ESPERA, TRAFICO};
use ru_programa::*;

const MAX: usize = 64;
const NUCLEOS: usize = 32;
const PUNTOS: usize = 120;
/// Dónde empiezan las gráficas.
const GRAFICAS: i32 = 114;

/// Lo que ocupa «qué frena al equipo», debajo de las gráficas.
const FRENO: i32 = 112;
/// Las medidas del bus y del disco son de las últimas tres veces: así no bailan.
const VECES: usize = 4;

/// Arriba de cada gráfica, su nombre y su uso.
const ROTULO: i32 = 20;

/// Cómo se colocan las gráficas de `n` núcleos: cuántas por fila, en cuántas filas y de qué alto.
fn reparto(n: usize) -> (i32, i32, i32) {
    let por_fila = match n { 0..=4 => n.max(1), 5..=6 => 3, 7..=12 => 4, 13..=16 => 8, _ => 8 };
    let filas = n.max(1).div_ceil(por_fila);
    (por_fila as i32, filas as i32, match filas { 1 => 66, 2 => 54, _ => 44 })
}
/// Dónde empieza la lista de programas.
fn lista(n: usize) -> i32 {
    let (_, filas, alto) = reparto(n);
    GRAFICAS + filas * (alto + 6) + FRENO + 26
}
fn por_ciento(parte: u64, total: u64) -> u8 { (parte * 100 + total / 2).checked_div(total).unwrap_or(0).min(100) as u8 }

struct Monitor {
    v: Ventana, s: Sistema, p: [Proceso; MAX], n: usize, antes: u64, elegido: i32,
    /// Lo que gasta ahora cada programa, en tanto por ciento de todo el procesador.
    gasto: [u8; MAX],
    /// Núcleos en marcha y los que se usan; lo último que se leyó de ellos; y el uso de cada uno (el 0 es el total).
    nucleos: usize, en_uso: usize, leido: [u64; 1 + 2 * NUCLEOS], uso: [[u8; PUNTOS]; 1 + NUCLEOS], i: usize,
    /// Las últimas lecturas del bus (la más nueva, la primera), lo que esperaba cada programa y lo que espera ahora.
    bus: [Bus; VECES], esperaban: [EsperaDe; MAX], espera: [u8; MAX],
}

impl Monitor {
    fn mide(&mut self) {
        let (viejos, nv, leido) = (self.p, self.n, self.leido);
        self.s = Sistema::lee();
        self.n = procesos(&mut self.p);
        self.nucleos = nucleos(&mut self.leido).clamp(1, NUCLEOS);
        self.en_uso = nucleos_en_uso().min(self.nucleos);
        let t = ahora_ms();
        let dt = t.saturating_sub(self.antes);
        self.antes = t;
        for (g, p) in self.gasto.iter_mut().zip(&self.p[..self.n]) {
            let antes = viejos[..nv].iter().find(|q| q.pid == p.pid).map_or(p.cpu_ms, |q| q.cpu_ms);
            *g = por_ciento(p.cpu_ms.saturating_sub(antes), dt * self.en_uso as u64);
        }
        let us = self.leido[0].saturating_sub(leido[0]);
        let mut todo = 0;
        for k in 0..self.nucleos {
            let hecho = self.leido[1 + 2 * k].saturating_sub(leido[1 + 2 * k]).min(us);
            todo += hecho;
            self.uso[1 + k][self.i] = por_ciento(hecho, us);
        }
        self.uso[0][self.i] = por_ciento(todo, us * self.en_uso as u64);
        self.bus.rotate_right(1);
        self.bus[0] = mide_bus();
        let mut de = [EsperaDe::default(); MAX];
        let nd = espera_de(&mut de);
        for (e, p) in self.espera.iter_mut().zip(&self.p[..self.n]) {
            let cual = |l: &[EsperaDe]| l.iter().find(|q| q.pid == p.pid).copied().unwrap_or_default();
            let (a, b) = (cual(&self.esperaban), cual(&de[..nd]));
            *e = por_ciento(b.parados.saturating_sub(a.parados), b.ciclos.saturating_sub(a.ciclos));
        }
        self.esperaban = de;
        self.i = (self.i + 1) % PUNTOS;
    }
    /// Lo que pasa por el bus y por el disco.
    fn ritmo(&self) -> Ritmo {
        let vieja = self.bus.iter().rev().find(|b| b.us != 0).copied().unwrap_or_default();
        Ritmo::entre(&vieja, &self.bus[0])
    }
    /// Lo que frena ahora al equipo, y el programa que más trabaja.
    fn freno(&self, r: &Ritmo) -> (Freno, Option<usize>) {
        let medio = |k: usize| (1..VECES).map(|j| self.uso[k][(self.i + PUNTOS - j) % PUNTOS] as u32).sum::<u32>() as u8 / (VECES as u8 - 1).max(1);
        let mayor = (0..self.nucleos).map(|k| medio(1 + k)).max().unwrap_or(0);
        let libre = 100 - por_ciento(self.s.mem_usada(), self.s.mem_total.max(1));
        let quien = (0..self.n).max_by_key(|k| self.gasto[*k]).filter(|k| self.gasto[*k] >= 3);
        (freno(r, medio(0), mayor, libre), quien)
    }
    fn dibuja_freno(&mut self, y: i32) {
        let (c, r) = (colores(), self.ritmo());
        let (f, quien) = self.freno(&r);
        let mut t = Cadena::<200>::nueva();
        let _ = write!(t, "{}: {}", trad_t(c"Ahora frena"), que_frena(f));
        self.v.negrita(12, y, t.c(), if f == Freno::Nada { 0x15803D } else { 0xB45309 });
        let mut t = Cadena::<120>::nueva();
        if let Some(k) = quien {
            let _ = write!(t, "{}: {} ({} %)", trad_t(c"El que más trabaja"), self.p[k].nombre(), self.gasto[k]);
        }
        self.v.texto(12, y + 18, t.c(), c.apagado);
        let b = self.bus[0];
        let mut fila = |k: i32, nombre: &'static core::ffi::CStr, parte: Option<u8>, dice: &Cadena<120>| {
            let y = y + 40 + k * 22;
            self.v.texto(12, y, trad(nombre), c.texto);
            self.v.rect(190, y + 2, 120, 12, c.panel);
            if let Some(p) = parte {
                self.v.rect(190, y + 2, p as i32 * 120 / 100, 12, if p >= 65 { 0xD97706 } else { c.acc });
            }
            self.v.texto(320, y, dice.c(), if parte.is_some() { c.texto } else { c.apagado });
        };
        let mut t = Cadena::<120>::nueva();
        if b.sabe & TRAFICO != 0 {
            let _ = write!(t, "{} GB/s", Decimas(r.lee + r.escribe));
            if let Some(p) = r.bus {
                let _ = write!(t, " {} {} ({} %)", trad_t(c"de"), Decimas(b.tope), p);
            }
            let _ = write!(t, ", {} {} %", trad_t(c"gráficos"), r.partes[1]);
        } else {
            let _ = t.write_str(trad_t(c"este equipo no lo mide"));
        }
        fila(0, c"Bus de memoria", if b.sabe & TRAFICO != 0 { Some(r.bus.unwrap_or(0)) } else { None }, &t);
        let mut t = Cadena::<120>::nueva();
        let _ = match r.espera {
            Some(p) => write!(t, "{} % {}", p, trad_t(c"del trabajo del procesador")),
            None => t.write_str(trad_t(c"este equipo no lo mide")),
        };
        fila(1, c"Espera a la memoria", r.espera, &t);
        let mut t = Cadena::<120>::nueva();
        let _ = write!(t, "{} % {}  {} {} MB/s, {} {}", r.disco, trad_t(c"ocupado"), trad_t(c"lee"), r.disco_lee, trad_t(c"escribe"), r.disco_escribe);
        fila(2, c"Disco", Some(r.disco), &t);
    }
    /// El uso de ahora: del procesador entero (0) o del núcleo `k` (desde 1).
    fn ahora(&self, k: usize) -> u8 { self.uso[k][(self.i + PUNTOS - 1) % PUNTOS] }
    fn grafica(&mut self, k: usize, x: i32, y: i32, w: i32, h: i32) {
        self.v.rect(x, y, w, h, 0x0F172A);
        let n = (PUNTOS as i32).min(w); // en una gráfica estrecha caben los últimos
        let alto = h - ROTULO - 1;
        for j in 0..n {
            let a = self.uso[1 + k][(self.i + PUNTOS - n as usize + j as usize) % PUNTOS] as i32 * alto / 100;
            let (de, hasta) = (j * w / n, (j + 1) * w / n);
            self.v.rect(x + de, y + h - 1 - a, hasta - de, a, 0x14B8A6);
        }
        let mut t = Cadena::<48>::nueva();
        let mut uso = Cadena::<24>::nueva();
        let _ = if k >= self.en_uso { uso.write_str(trad_t(c"sin usar")) } else { write!(uso, "{} %", self.ahora(1 + k)) };
        let _ = write!(t, "{} {}: {}", trad_t(c"Nucleo (CPU)"), k + 1, uso.texto());
        if ancho_texto(t.c()) > w - 10 {
            t = Cadena::nueva(); // no cabe: solo el número
            let _ = write!(t, "{}: {}", k + 1, uso.texto());
        }
        if ancho_texto(t.c()) > w - 10 {
            t = Cadena::nueva(); // ni así: solo el uso
            let _ = t.write_str(uso.texto());
        }
        self.v.texto(x + 6, y + 3, t.c(), if k >= self.en_uso { 0x94A3B8 } else { 0x99F6E4 });
    }
    fn memoria<const N: usize>(&self, t: &mut Cadena<N>) {
        let (u, total) = (self.s.mem_usada(), self.s.mem_total);
        let _ = write!(t, "{}: {} {} {} ({})", trad_t(c"Memoria"), tamano(u), trad_t(c"de"), tamano(total), Porcentaje { parte: u, total, coma: en_espanol() });
    }
    fn dibuja(&mut self) {
        let c = colores();
        let (w, h) = (self.v.ancho(), self.v.alto());
        self.v.rect(0, 0, w, h, c.blanco);
        self.v.empieza(h - 40);
        let mut t = Cadena::<200>::nueva();
        let _ = write!(t, "{}", self.s.cpu());
        self.v.negrita(12, 8, t.c(), c.texto);
        let mut t = Cadena::<200>::nueva();
        let _ = write!(t, "{}: {}   {}: {} s   {}", trad_t(c"Procesos"), self.n, trad_t(c"Activo"), self.s.activo_ms / 1000, self.s.arranque());
        self.v.texto(12, 28, t.c(), c.apagado);
        let g = w - 24;
        let mut t = Cadena::<120>::nueva();
        self.memoria(&mut t);
        self.v.texto(12, 50, t.c(), c.texto);
        self.v.rect(12, 70, g, 14, c.panel);
        let lleno = self.s.mem_usada() as u128 * g as u128 / self.s.mem_total.max(1) as u128;
        self.v.rect(12, 70, (lleno as i32).clamp(1, g), 14, c.acc);
        let mut t = Cadena::<120>::nueva();
        let _ = write!(t, "{}: {} %", trad_t(c"Procesador"), self.ahora(0));
        if self.nucleos > 1 {
            let _ = write!(t, "   {}: {}", trad_t(c"Nucleos (CPU)"), self.en_uso);
        }
        self.v.texto(12, GRAFICAS - 20, t.c(), c.texto);
        let (por_fila, _, alto) = reparto(self.nucleos);
        for k in 0..self.nucleos {
            let (col, fila) = (k as i32 % por_fila, k as i32 / por_fila);
            let (x, hasta) = (12 + col * (g + 6) / por_fila, 12 + (col + 1) * (g + 6) / por_fila - 6);
            self.grafica(k, x, GRAFICAS + fila * (alto + 6), hasta - x, alto);
        }
        let lista = lista(self.nucleos);
        self.dibuja_freno(lista - 22 - FRENO);
        self.v.rect(0, lista - 22, w, 20, c.panel);
        for (x, s) in [(12, c"PID"), (60, c"Proceso"), (240, c"Hilos"), (300, c"Memoria"), (400, c"CPU"), (460, c"Espera"), (540, c"CPU (s)")] {
            self.v.texto(x, lista - 20, trad(s), c.texto);
        }
        for k in 0..self.n {
            let (y, p) = (lista + k as i32 * 20, self.p[k]);
            if y + 20 > h - 36 { break; }
            if p.pid == self.elegido { self.v.rect(0, y, w, 20, c.acc2); }
            let mut pon = |x, a: core::fmt::Arguments| { let mut t = Cadena::<48>::nueva(); let _ = t.write_fmt(a); self.v.texto(x, y + 2, t.c(), c.texto); };
            pon(12, format_args!("{}", p.pid));
            pon(60, format_args!("{}", p.nombre()));
            pon(240, format_args!("{}", p.hilos));
            pon(300, format_args!("{}", tamano(p.mem_kb << 10)));
            pon(400, format_args!("{} %", self.gasto[k]));
            if self.bus[0].sabe & ESPERA != 0 { pon(460, format_args!("{} %", self.espera[k])); } else { pon(460, format_args!("-")); }
            pon(540, format_args!("{}", p.cpu_ms / 1000));
        }
        self.v.boton(w - 150, h - 32, 140, 26, c"Terminar proceso", if self.elegido >= 0 { 2 } else { 0 });
        self.v.boton(w - 260, h - 32, 100, 26, c"Imprimir", 0);
        self.v.presenta();
    }
    fn imprime(&self) {
        let mut t = Cadena::<8192>::nueva();
        let _ = writeln!(t, "{}", self.s.cpu());
        self.memoria(&mut t);
        let _ = write!(t, "\n{}: {} %", trad_t(c"Procesador"), self.ahora(0));
        for k in 0..self.en_uso {
            let _ = write!(t, "{}{} {}: {} %", if k % 4 == 0 { "\n   " } else { "   " }, trad_t(c"Nucleo (CPU)"), k + 1, self.ahora(1 + k));
        }
        let r = self.ritmo();
        let _ = write!(t, "\n{}: {}", trad_t(c"Ahora frena"), que_frena(self.freno(&r).0));
        if self.bus[0].sabe & TRAFICO != 0 {
            let _ = write!(t, "\n{}: {} GB/s", trad_t(c"Bus de memoria"), Decimas(r.lee + r.escribe));
        }
        if let Some(e) = r.espera {
            let _ = write!(t, "\n{}: {} % {}", trad_t(c"Espera a la memoria"), e, trad_t(c"del trabajo del procesador"));
        }
        let _ = write!(t, "\n{}: {} % {}", trad_t(c"Disco"), r.disco, trad_t(c"ocupado"));
        let _ = write!(t, "\n{}: {} s\n\n{:<6} {:<24} {:>6} {:>10} {:>9}\n", trad_t(c"Activo"), self.s.activo_ms / 1000, "PID", trad_t(c"Proceso"), trad_t(c"Hilos"), trad_t(c"Memoria"), "CPU (s)");
        for p in &self.p[..self.n] {
            let mut m = Cadena::<24>::nueva();
            let _ = write!(m, "{}", tamano(p.mem_kb << 10));
            let _ = writeln!(t, "{:<6} {:<24} {:>6} {:>10} {:>9}", p.pid, p.nombre(), p.hilos, m.texto(), p.cpu_ms / 1000);
        }
        ru_programa::imprime(c"Monitor del sistema", t.c());
    }
    /// Devuelve `false` para cerrar.
    fn atiende(&mut self, e: Evento) -> bool {
        let (w, h) = (self.v.ancho(), self.v.alto());
        match e.tipo {
            CERRAR => return false,
            TECLA if e.letra == 16 => self.imprime(),
            PULSA if e.y >= h - 36 && e.x >= w - 150 => if self.elegido >= 0 { termina(self.elegido); self.elegido = -1; },
            PULSA if e.y >= h - 36 && e.x >= w - 260 && e.x < w - 160 => self.imprime(),
            PULSA if e.y >= lista(self.nucleos) && e.y < h - 36 => self.elegido = self.p[..self.n].get(((e.y - lista(self.nucleos)) / 20) as usize).map_or(-1, |p| p.pid),
            _ => {}
        }
        true
    }
}

/// GB por segundo con un decimal, a partir de MB.
struct Decimas(u32);
impl core::fmt::Display for Decimas {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let d = (self.0 + 50) / 100;
        write!(f, "{}{}{}", d / 10, if en_espanol() { ',' } else { '.' }, d % 10)
    }
}
fn que_frena(f: Freno) -> &'static str {
    trad_t(match f {
        Freno::Nada => c"nada, el equipo va sobrado",
        Freno::Procesador => c"el procesador, todos los núcleos están a tope",
        Freno::UnNucleo => c"un solo núcleo a tope, el trabajo no se reparte entre los demás",
        Freno::Bus => c"el bus de memoria, va casi lleno",
        Freno::Espera => c"la memoria, el procesador pasa mucho tiempo esperando datos",
        Freno::Disco => c"el disco, no da más de sí",
        Freno::Lleno => c"la memoria, casi no queda libre",
    })
}

#[unsafe(no_mangle)]
extern "C" fn main(a: *const core::ffi::c_char) -> i32 {
    // para las pruebas: «simula LEE ESCRIBE ESPERA», en MB por segundo y tanto por ciento
    // SEGURIDAD: el sistema da un texto terminado en cero.
    let a = unsafe { core::ffi::CStr::from_ptr(a) }.to_str().unwrap_or("");
    if let Some(r) = a.strip_prefix("simula ") {
        let mut n = r.split(' ').map(|x| x.parse::<u16>().unwrap_or(0));
        let mut otro = || n.next().unwrap_or(0);
        simula_bus(otro(), otro(), otro() as u8);
    }
    let mut leido = [0; 1 + 2 * NUCLEOS];
    let n = nucleos(&mut leido).clamp(1, NUCLEOS);
    let Some(v) = Ventana::nueva(c"Monitor del sistema", 640, (lista(n) + 260).min(Sistema::lee().alto as i32 - 90), CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let mut m = Monitor {
        v, s: Sistema::lee(), p: [Proceso::NADA; MAX], n: 0, antes: ahora_ms(), elegido: -1, gasto: [0; MAX],
        nucleos: n, en_uso: n, leido, uso: [[0; PUNTOS]; 1 + NUCLEOS], i: 0,
        bus: [Bus::default(); VECES], esperaban: [EsperaDe::default(); MAX], espera: [0; MAX],
    };
    m.mide();
    (m.uso, m.gasto, m.i) = ([[0; PUNTOS]; 1 + NUCLEOS], [0; MAX], 0); // de un instante a otro no se puede medir nada
    m.dibuja();
    let mut t = Cadena::<160>::nueva();
    let _ = t.write_str("[prueba] monitor abierto. ");
    m.memoria(&mut t);
    anota(t.c());
    let mut dichos = 0;
    loop {
        if let Some(e) = m.v.espera(500) {
            if !m.atiende(e) { return 0; }
            m.dibuja();
        }
        if ahora_ms().saturating_sub(m.antes) >= 900 {
            m.mide();
            m.dibuja();
            if dichos < 8 {
                dichos += 1;
                let mut t = Cadena::<200>::nueva();
                let _ = write!(t, "[prueba] monitor: total {} %, nucleos", m.ahora(0));
                for k in 0..m.nucleos { let _ = write!(t, " {}", m.ahora(1 + k)); }
                anota(t.c());
                let (r, mut t) = (m.ritmo(), Cadena::<240>::nueva());
                let _ = write!(t, "[prueba] monitor: bus {} de {} MB/s, espera {:?}, disco {} % lee {} escribe {}, frena {:?}", r.lee + r.escribe, m.bus[0].tope, r.espera, r.disco, r.disco_lee, r.disco_escribe, m.freno(&r).0);
                anota(t.c());
            }
        }
    }
}
