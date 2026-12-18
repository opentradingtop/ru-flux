//! Monitor del sistema: procesador (en total y cada núcleo con su gráfica), memoria (cantidades y porcentaje) y programas abiertos.
#![no_std]
#![no_main]
use core::fmt::Write;
use ru_programa::*;

const MAX: usize = 64;
const NUCLEOS: usize = 32;
const PUNTOS: usize = 120;
/// Dónde empiezan las gráficas.
const GRAFICAS: i32 = 114;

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
    GRAFICAS + filas * (alto + 6) + 26
}
fn por_ciento(parte: u64, total: u64) -> u8 { (parte * 100 + total / 2).checked_div(total).unwrap_or(0).min(100) as u8 }

struct Monitor {
    v: Ventana, s: Sistema, p: [Proceso; MAX], n: usize, antes: u64, elegido: i32,
    /// Lo que gasta ahora cada programa, en tanto por ciento de todo el procesador.
    gasto: [u8; MAX],
    /// Núcleos en marcha y los que se usan; lo último que se leyó de ellos; y el uso de cada uno (el 0 es el total).
    nucleos: usize, en_uso: usize, leido: [u64; 1 + 2 * NUCLEOS], uso: [[u8; PUNTOS]; 1 + NUCLEOS], i: usize,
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
        self.i = (self.i + 1) % PUNTOS;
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
        self.v.rect(0, lista - 22, w, 20, c.panel);
        for (x, s) in [(12, c"PID"), (60, c"Proceso"), (240, c"Hilos"), (300, c"Memoria"), (400, c"CPU"), (470, c"CPU (s)")] {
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
            pon(470, format_args!("{}", p.cpu_ms / 1000));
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

#[unsafe(no_mangle)]
extern "C" fn main(_a: *const core::ffi::c_char) -> i32 {
    let mut leido = [0; 1 + 2 * NUCLEOS];
    let n = nucleos(&mut leido).clamp(1, NUCLEOS);
    let Some(v) = Ventana::nueva(c"Monitor del sistema", 560, (lista(n) + 300).min(Sistema::lee().alto as i32 - 90), CON_MARCO | REDIMENSIONABLE) else { return 1 };
    let mut m = Monitor {
        v, s: Sistema::lee(), p: [Proceso::NADA; MAX], n: 0, antes: ahora_ms(), elegido: -1, gasto: [0; MAX],
        nucleos: n, en_uso: n, leido, uso: [[0; PUNTOS]; 1 + NUCLEOS], i: 0,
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
            }
        }
    }
}
