//! Gestor de ventanas de Ru Flux: qué ventanas hay, dónde están, en cuál de los 4 escritorios y quién recibe el teclado
//! y el ratón. No sabe nada del núcleo: lo que necesita de fuera lo pide con `Medio`. Así no lleva ni una línea de
//! `unsafe` y se prueba entero en el Mac (`make rust-probar`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
mod entrada;
mod escritorios;
mod letra;
mod pinta;
#[cfg(test)]
mod pruebas;

pub use escritorios::ESCRITORIOS;
pub use pinta::Pincel;

pub const MAXV: usize = 64;

// tipos de ventana (los mismos números que `WF_` en C)
pub const F_MARCO: u32 = 1;
pub const F_MEDIBLE: u32 = 2;
pub const F_FONDO: u32 = 4;
pub const F_PANEL: u32 = 8;
pub const F_EMERGENTE: u32 = 16;
/// Pantalla de bloqueo: encima de todo y recibe toda la entrada (solo el escritorio).
pub const F_BLOQUEO: u32 = 32;
/// Emergente que no quita el foco a la de su programa (menús y ayudas de Polen).
pub const F_SINFOCO: u32 = 64;
/// Ventana de dentro: un trozo de otra (un marco de una app web). No sale en la pantalla ni en la barra ni coge el foco:
/// la de fuera, que va en `Pedido::x`, recoge su imagen con `imagen` y le pasa el ratón y las teclas con `manda`.
pub const F_DENTRO: u32 = 128;

// estado de una ventana (`ST_` en C)
pub const MIN: u32 = 1;
pub const MAX: u32 = 2;
/// Pantalla completa: sin marco y, con el foco, encima de la barra de tareas.
pub const COMPLETA: u32 = 4;
// estos solo salen en `Info`
pub const CON_FOCO: u32 = 0x100;
/// Está en un escritorio que ahora no se ve.
pub const EN_OTRO: u32 = 0x200;
/// Se ve en los 4 escritorios.
pub const FIJA: u32 = 0x400;
/// El número de escritorio (0 a 3) va en estos bits.
pub const BIT_ESCRITORIO: u32 = 12;

// teclas modificadoras
pub const M_MAYUS: u32 = 1;
pub const M_CTRL: u32 = 2;
pub const M_ALT: u32 = 4;
pub const M_ALTGR: u32 = 8;
pub const M_WIN: u32 = 16;
pub const M_NUM: u32 = 32;
pub const M_BLOQ: u32 = 64;

// tipos de evento (`EV_` en C)
pub const E_TECLA: u32 = 1;
pub const E_SUELTA: u32 = 2;
pub const E_MUEVE: u32 = 3;
pub const E_BAJA: u32 = 4;
pub const E_SUBE: u32 = 5;
pub const E_RUEDA: u32 = 6;
pub const E_CERRAR: u32 = 7;
pub const E_MEDIDA: u32 = 8;
pub const E_FOCO: u32 = 9;
pub const E_SINFOCO: u32 = 10;
pub const E_LISTA: u32 = 11;
pub const E_ENTRA: u32 = 12;
pub const E_SALE: u32 = 13;
pub const E_TEMA: u32 = 14;
pub const E_MANDO: u32 = 15;
/// El dedo sobre el panel táctil en modo dedo: `x`,`y` en unidades del panel (la y hacia arriba), `tecla` la presión y
/// el ancho del dedo (`presión | ancho << 8`), `boton` los botones del panel. 16 lo usa la biblioteca de C (EV_REDRAW).
pub const E_DEDO: u32 = 17;
/// Dos dedos deslizan en el panel táctil: micras que baja (`tecla`) y va a la derecha (`letra`) la página; con `boton` 1, se
/// han levantado. Solo para las ventanas que lo piden (`zw_op` 13); a las demás les llega como la rueda del ratón.
pub const E_DESLIZA: u32 = 18;
/// Entre una ventana de dentro y la de fuera. A la de fuera le llega en `x` cuál es la de dentro y en `tecla`, qué pasa: 0 ha
/// dibujado, `FIN` se ha cerrado, y lo demás, lo que ellas acuerden.
pub const E_DENTRO: u32 = 19;
pub const FIN: u32 = u32::MAX;
/// Micras de deslizar que hacen un paso de rueda.
pub const MUESCA: i32 = 3500;

// errores (los del núcleo)
pub const SIN_MEMORIA: i32 = -12;
pub const SIN_PERMISO: i32 = -13;
pub const NO_VALE: i32 = -22;

/// Lo que se le manda a un programa. Igual que `zevent_t`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Evento {
    pub tipo: u32,
    pub ventana: u32,
    pub x: i32,
    pub y: i32,
    pub tecla: u32,
    pub letra: u32,
    pub modos: u32,
    pub boton: u32,
}
impl Evento {
    pub const fn de(tipo: u32) -> Self {
        Evento { tipo, ventana: 0, x: 0, y: 0, tecla: 0, letra: 0, modos: 0, boton: 0 }
    }
}

/// Colores y medidas del tema. Igual que `ztheme_t`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Tema {
    pub acc: u32, pub inact: u32, pub border: u32, pub ttxt: u32, pub ttxt2: u32, pub close: u32,
    pub d1: u32, pub d2: u32, pub panel1: u32, pub panel2: u32,
    pub ui_acc: u32, pub ui_acc2: u32, pub ui_bg: u32, pub ui_panel: u32, pub ui_line: u32, pub ui_text: u32, pub ui_muted: u32, pub ui_white: u32,
    pub title_sc: u32, pub text_sc: u32, pub panel_top: u32, pub menu_grid: u32, pub icon_sc: u32, pub show_icons: u32, pub motif: u32,
    pub lang: u32, pub gen_: u32,
}
impl Tema {
    pub const INICIAL: Tema = Tema {
        acc: 0x0E7490, inact: 0x334155, border: 0x111827, ttxt: 0xFFFFFF, ttxt2: 0xC8CDD6, close: 0xC0392B,
        d1: 0x060A17, d2: 0x0F2A43, panel1: 0x16233A, panel2: 0x0A1120,
        ui_acc: 0x0E7490, ui_acc2: 0xCEE3E8, ui_bg: 0xF3F5F9, ui_panel: 0xE4E8F0, ui_line: 0xC3CAD6, ui_text: 0x18212F, ui_muted: 0x5C6675, ui_white: 0xFFFFFF,
        title_sc: 1, text_sc: 1, panel_top: 0, menu_grid: 0, icon_sc: 1, show_icons: 1, motif: 1, lang: 0, gen_: 0,
    };
}

/// Lo que pide un programa al abrir una ventana. Igual que `zwincfg_t`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pedido {
    pub x: i32, pub y: i32, pub an: i32, pub al: i32,
    pub flags: u32,
    pub titulo: u64,
}

/// Lo que se cuenta de una ventana a los programas. Igual que `zwininfo_t`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Info {
    pub id: u32,
    pub x: i32, pub y: i32, pub an: i32, pub al: i32,
    pub flags: u32, pub estado: u32,
    pub lienzo: u64,
    pub titulo: [u8; 64],
    pub pid: i32,
}

/// Rectángulo: incluye `x0`,`y0` y no incluye `x1`,`y1`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Zona { pub x0: i32, pub y0: i32, pub x1: i32, pub y1: i32 }
impl Zona {
    pub const NADA: Zona = Zona { x0: i32::MAX, y0: i32::MAX, x1: i32::MIN, y1: i32::MIN };
    pub const fn de(x: i32, y: i32, an: i32, al: i32) -> Zona {
        Zona { x0: x, y0: y, x1: x.saturating_add(an), y1: y.saturating_add(al) }
    }
    pub const fn vacia(&self) -> bool { self.x0 >= self.x1 || self.y0 >= self.y1 }
    pub const fn ancho(&self) -> i32 { self.x1 - self.x0 }
    pub const fn alto(&self) -> i32 { self.y1 - self.y0 }
    pub fn corta(&self, o: &Zona) -> Zona {
        Zona { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) }
    }
    pub fn junta(&self, o: &Zona) -> Zona {
        Zona { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    pub fn contiene(&self, o: &Zona) -> bool { self.x0 <= o.x0 && self.y0 <= o.y0 && self.x1 >= o.x1 && self.y1 >= o.y1 }
    pub fn tiene(&self, x: i32, y: i32) -> bool { x >= self.x0 && y >= self.y0 && x < self.x1 && y < self.y1 }
}

/// Lo que el gestor necesita del sistema.
pub trait Medio {
    /// Quién recibe los eventos de una ventana.
    type Duenio: Copy + PartialEq;
    /// La memoria donde dibuja el programa.
    type Lienzo;
    fn evento(&mut self, a: Self::Duenio, e: &Evento);
    /// Milisegundos desde el arranque.
    fn ahora(&self) -> u64;
    fn luces(&mut self, l: u8);
    /// La letra que da una tecla según la distribución del teclado (0 si ninguna).
    fn letra(&mut self, tecla: u8, modos: u32) -> u32;
    /// Copia a `a` los puntos del lienzo a partir de `desde`.
    fn fila(&self, l: &Self::Lienzo, desde: usize, a: &mut [u32]);
    fn punto(&self, l: &Self::Lienzo, i: usize) -> u32;
    /// Cierra a la fuerza un programa que no responde.
    fn termina(&mut self, a: Self::Duenio, pid: i32);
}

pub struct Ventana<M: Medio> {
    flags: u32,
    estado: u32,
    titulo: [u8; 64],
    // sitio y tamaño en la pantalla, sin el marco
    x: i32, y: i32, an: i32, al: i32,
    // tamaño del lienzo: si no coincide con el de arriba, se ve ampliada o reducida
    can: i32, cal: i32,
    lienzo: M::Lienzo,
    duenio: M::Duenio,
    pid: i32,
    /// sitio y tamaño antes de maximizar y antes de la pantalla completa
    antes: Zona,
    antes_completa: Zona,
    /// cuándo se pidió cerrar: si a los 3 s se vuelve a pulsar la X, se cierra a la fuerza
    cierre: u64,
    /// el programa pinta su propio puntero encima (el visor del escritorio remoto)
    sin_puntero: bool,
    /// con el foco, recibe todas las teclas tal cual, también los atajos (el visor)
    crudas: bool,
    /// con el foco, recibe también Mayús, Ctrl, Alt y AltGr sueltas, y Ctrl+W (Polen)
    sueltas: bool,
    /// quiere el deslizar de los dedos tal cual, no a pasos de rueda (Polen)
    fina: bool,
    escritorio: u8,
    fija: bool,
    /// las de dentro: el número de la de fuera, y si ya sabe que hay algo nuevo dibujado
    madre: i32,
    avisada: bool,
}
impl<M: Medio> Ventana<M> {
    fn dentro(&self) -> bool { self.flags & F_DENTRO != 0 }
    fn con_marco(&self) -> bool { self.flags & F_MARCO != 0 && self.estado & COMPLETA == 0 }
    /// Las de los programas: ni fondo, ni barra, ni menús, ni bloqueo.
    fn normal(&self) -> bool { self.flags & (F_FONDO | F_PANEL | F_EMERGENTE | F_BLOQUEO) == 0 }
    fn titulo(&self) -> &str {
        let n = self.titulo.iter().position(|c| *c == 0).unwrap_or(64);
        match core::str::from_utf8(&self.titulo[..n]) {
            Ok(t) => t,
            // un título cortado a mitad de una letra: se enseña lo que está entero
            Err(e) => core::str::from_utf8(&self.titulo[..e.valid_up_to()]).unwrap_or(""),
        }
    }
    fn esta_en(&self, e: u8) -> bool {
        self.fija || self.flags & (F_FONDO | F_PANEL | F_BLOQUEO) != 0 || self.escritorio == e
    }
}

#[derive(Clone, Copy)]
enum Arrastre {
    Nada,
    Mover { v: usize, dx: i32, dy: i32 },
    /// `borde`: 1 izquierda, 2 derecha, 4 arriba, 8 abajo
    Medir { v: usize, borde: u8, r: Zona },
}

pub struct Gestor<M: Medio> {
    pub m: M,
    v: [Option<Ventana<M>>; MAXV],
    /// de abajo arriba, como se dibujan
    z: [u8; MAXV],
    nz: usize,
    foco: Option<usize>,
    /// la que tiene el botón del ratón pulsado dentro
    agarre: Option<usize>,
    /// la que está debajo del puntero
    encima: Option<usize>,
    arrastre: Arrastre,
    forma: u8,
    sin_puntero: bool,
    /// la forma del puntero que hay dibujada (ninguna si no se ve)
    puntero_antes: Option<u8>,
    an: i32, al: i32,
    mx: i32, my: i32,
    botones: u32,
    modos: u32,
    cascada: i32,
    tema: Tema,
    sucio: Zona,
    activo: u8,
    aviso_hasta: u64,
    repite: u8,
    repite_en: u64,
    solo_win: bool,
    /// lo deslizado que no llega a un paso de rueda
    deslizado: i32,
}

/// Las coordenadas que llegan de los programas se acotan: así ninguna cuenta puede desbordarse.
const LIMITE: i64 = 1 << 20;
fn acota(v: i64) -> i32 { v.clamp(-LIMITE, LIMITE) as i32 }

impl<M: Medio> Gestor<M> {
    pub const fn nuevo(m: M) -> Self {
        Gestor {
            m, v: [const { None }; MAXV], z: [0; MAXV], nz: 0, foco: None, agarre: None, encima: None, arrastre: Arrastre::Nada,
            forma: 0, sin_puntero: false, puntero_antes: None, an: 0, al: 0, mx: 0, my: 0, botones: 0, modos: M_NUM, cascada: 0, tema: Tema::INICIAL,
            sucio: Zona::NADA, activo: 0, aviso_hasta: 0, repite: 0, repite_en: 0, solo_win: false, deslizado: 0,
        }
    }
    pub fn pantalla(&mut self, an: i32, al: i32) {
        (self.an, self.al, self.mx, self.my) = (an, al, an / 2, al / 2);
        self.ensucia_todo();
    }

    // ---------------------------------------------------------------- medidas
    fn alto_titulo(&self) -> i32 { if self.tema.title_sc > 1 { 40 } else { 26 } }
    fn escala(&self) -> i32 { if self.tema.title_sc > 1 { 2 } else { 1 } }
    /// Orden de dibujo: 0 fondo, 1 programas, 2 barra y pantalla completa, 3 menús, 4 bloqueo.
    fn capa(&self, i: usize) -> u8 {
        let Some(v) = self.v[i].as_ref() else { return 0 };
        match v.flags {
            f if f & F_BLOQUEO != 0 => 4,
            f if f & F_FONDO != 0 => 0,
            f if f & F_EMERGENTE != 0 => 3,
            f if f & F_PANEL != 0 => 2,
            _ if v.estado & COMPLETA != 0 && self.foco == Some(i) => 2,
            _ => 1,
        }
    }
    /// La ventana con su marco.
    fn fuera(&self, i: usize) -> Zona {
        match self.v[i].as_ref() {
            Some(v) if v.con_marco() => Zona::de(v.x - 1, v.y - self.alto_titulo(), v.an + 2, v.al + self.alto_titulo() + 1),
            Some(v) => Zona::de(v.x, v.y, v.an, v.al),
            None => Zona::NADA,
        }
    }
    fn visible(&self, i: usize) -> bool {
        self.v[i].as_ref().is_some_and(|v| v.estado & MIN == 0 && !v.dentro() && v.esta_en(self.activo))
    }
    fn alto_panel(&self) -> i32 {
        self.orden().filter_map(|i| self.v[i].as_ref()).filter(|v| v.flags & F_PANEL != 0).last().map_or(0, |v| v.al)
    }
    /// Las ventanas, de abajo arriba.
    fn orden(&self) -> impl DoubleEndedIterator<Item = usize> + ExactSizeIterator + use<'_, M> { self.z[..self.nz].iter().map(|i| *i as usize) }

    // ---------------------------------------------------------------- lo que hay que volver a dibujar
    fn ensucia(&mut self, z: Zona) {
        let z = z.corta(&Zona { x0: 0, y0: 0, x1: self.an, y1: self.al });
        if !z.vacia() {
            self.sucio = self.sucio.junta(&z);
        }
    }
    pub fn ensucia_todo(&mut self) { self.ensucia(Zona { x0: 0, y0: 0, x1: self.an, y1: self.al }) }
    fn ensucia_ventana(&mut self, i: usize) {
        if self.visible(i) {
            self.ensucia(self.fuera(i));
        }
    }

    // ---------------------------------------------------------------- eventos
    fn envia(&mut self, i: usize, e: Evento) {
        let Some(v) = self.v[i].as_ref() else { return };
        let mut e = Evento { ventana: i as u32 + 1, modos: self.modos, ..e };
        if matches!(e.tipo, E_MUEVE | E_BAJA | E_SUBE | E_RUEDA | E_DESLIZA) {
            let ajusta = |p: i32, lienzo: i32, vista: i32| if lienzo != vista && vista > 0 { (p as i64 * lienzo as i64 / vista as i64) as i32 } else { p };
            e.x = ajusta(e.x, v.can, v.an);
            e.y = ajusta(e.y, v.cal, v.al);
        }
        self.m.evento(v.duenio, &e);
    }
    fn avisa_lista(&mut self) {
        for k in 0..self.nz {
            let i = self.z[k] as usize;
            if self.v[i].as_ref().is_some_and(|v| v.flags & F_PANEL != 0) {
                self.envia(i, Evento::de(E_LISTA));
            }
        }
    }
    /// Atajos que hace el escritorio (proceso 1): le llegan a su barra como teclas 0x100 y siguientes.
    fn al_escritorio(&mut self, e: Evento) {
        let barra = self.orden().find(|i| self.v[*i].as_ref().is_some_and(|v| v.flags & F_PANEL != 0 && v.pid == 1));
        if let Some(i) = barra {
            self.envia(i, e);
        }
    }

    // ---------------------------------------------------------------- orden y foco
    fn quita_z(&mut self, i: usize) {
        let sitio = self.orden().position(|j| j == i);
        if let Some(k) = sitio {
            self.z.copy_within(k + 1..self.nz, k);
            self.nz -= 1;
        }
    }
    fn pon_z(&mut self, i: usize) {
        let c = self.capa(i);
        let k = self.orden().rposition(|j| self.capa(j) <= c).map_or(0, |k| k + 1);
        self.z.copy_within(k..self.nz, k + 1);
        self.z[k] = i as u8;
        self.nz += 1;
    }
    fn sube(&mut self, i: usize) {
        self.quita_z(i);
        self.pon_z(i);
        self.ensucia_ventana(i);
    }
    fn completa(&self, i: usize) -> bool { self.v[i].as_ref().is_some_and(|v| v.estado & COMPLETA != 0) }
    fn da_foco(&mut self, n: Option<usize>) {
        if n == self.foco {
            return;
        }
        let o = core::mem::replace(&mut self.foco, n);
        // una ventana a pantalla completa cambia de capa al ganar o perder el foco
        match (o, n) {
            (Some(o), _) if self.completa(o) => {
                self.quita_z(o);
                self.pon_z(o);
                if let Some(n) = n {
                    self.quita_z(n);
                    self.pon_z(n);
                }
                self.ensucia_todo();
            }
            (_, Some(n)) if self.completa(n) => self.sube(n),
            _ => {}
        }
        for (i, e) in [(o, E_SINFOCO), (n, E_FOCO)] {
            if let Some(i) = i {
                self.envia(i, Evento::de(e));
                self.ensucia_ventana(i);
            }
        }
        self.avisa_lista();
    }
    /// La pantalla de bloqueo, si está puesta.
    fn bloqueo(&self) -> Option<usize> { self.orden().rev().find(|i| self.capa(*i) == 4) }
    /// Da el foco a la ventana de más arriba de este escritorio.
    fn foco_arriba(&mut self) {
        let n = self.bloqueo().or_else(|| self.orden().rev().find(|i| self.capa(*i) == 1 && self.visible(*i)));
        self.da_foco(n);
    }

    // ---------------------------------------------------------------- tamaño
    fn mide(&mut self, i: usize, an: i32, al: i32) {
        let Some(v) = self.v[i].as_ref() else { return };
        if v.flags & F_MEDIBLE != 0 {
            // el programa pide un lienzo nuevo cuando está listo para dibujarlo
            self.envia(i, Evento { x: an, y: al, ..Evento::de(E_MEDIDA) });
        } else {
            self.cambia(i, |v| (v.an, v.al) = (an, al));
        }
    }
    /// Cambia algo de una ventana y vuelve a dibujar donde estaba y donde queda.
    fn cambia(&mut self, i: usize, f: impl FnOnce(&mut Ventana<M>)) {
        self.ensucia_ventana(i);
        if let Some(v) = self.v[i].as_mut() {
            f(v);
        }
        self.ensucia_ventana(i);
    }
    fn maximiza(&mut self, i: usize) {
        let (ph, th, an, al, arriba) = (self.alto_panel(), self.alto_titulo(), self.an, self.al, self.tema.panel_top != 0);
        let Some(v) = self.v[i].as_ref() else { return };
        if !v.con_marco() {
            return;
        }
        if v.estado & MAX != 0 {
            let a = v.antes;
            self.cambia(i, |v| {
                v.estado &= !MAX;
                (v.x, v.y) = (a.x0, a.y0);
            });
            self.mide(i, a.ancho(), a.alto());
        } else {
            let (mut w, mut h, mut x) = (an - 2, al - ph - th - 1, 1);
            if v.flags & F_MEDIBLE == 0 {
                // las de tamaño fijo se amplían sin deformarse
                if w as i64 * v.cal as i64 > h as i64 * v.can as i64 { w = h * v.can / v.cal } else { h = w * v.cal / v.can }
                x = 1 + (an - 2 - w) / 2;
            }
            self.cambia(i, |v| {
                v.antes = Zona::de(v.x, v.y, v.an, v.al);
                v.estado |= MAX;
                (v.x, v.y) = (x, th + if arriba { ph } else { 0 });
            });
            self.mide(i, w, h);
        }
        self.ensucia_ventana(i);
    }
    fn pon_completa(&mut self, i: usize, si: bool) {
        let (an, al) = (self.an, self.al);
        let Some(v) = self.v[i].as_mut() else { return };
        if (v.estado & COMPLETA != 0) == si || v.flags & F_MEDIBLE == 0 {
            return;
        }
        let (w, h);
        if si {
            v.antes_completa = Zona::de(v.x, v.y, v.an, v.al);
            v.estado |= COMPLETA;
            (v.x, v.y, w, h) = (0, 0, an, al);
        } else {
            let a = v.antes_completa;
            v.estado &= !COMPLETA;
            (v.x, v.y, w, h) = (a.x0, a.y0, a.ancho(), a.alto());
        }
        self.mide(i, w, h);
        self.sube(i);
        self.ensucia_todo();
    }

    // ---------------------------------------------------------------- lo que piden los programas
    /// Número (desde 0) de la primera ventana libre.
    pub fn hueco(&self) -> Option<usize> { self.v.iter().position(Option::is_none) }
    fn area(&self, flags: u32) -> (i32, i32, bool) {
        // pantalla pequeña (netbooks de 1024x600 y 800x480)
        let pequena = (self.al <= 600 || self.an < 1024) && flags & F_MARCO != 0;
        (self.an - 2, self.al - self.alto_panel() - self.alto_titulo() - 1, pequena)
    }
    fn no_cabe(&self, p: &Pedido) -> bool {
        let (aw, ah, pequena) = self.area(p.flags);
        pequena && p.flags & F_MEDIBLE == 0 && (p.an > aw || p.al > ah)
    }
    /// Tamaño del lienzo que le toca a una ventana nueva.
    pub fn medida(&self, p: &Pedido) -> (i32, i32) {
        let (aw, ah, pequena) = self.area(p.flags);
        if p.flags & F_DENTRO != 0 {
            return Self::tope_dentro(p.an, p.al);
        }
        if self.no_cabe(p) {
            return (p.an.clamp(1, 1600), p.al.clamp(1, 1200)); // se verá reducida
        }
        let (an, al) = (p.an.clamp(1, self.an), p.al.clamp(1, self.al));
        if pequena { (an.min(aw).max(1), al.min(ah).max(1)) } else { (an, al) }
    }
    /// Abre la ventana `i` (un hueco libre) con un lienzo de la medida que dio `medida`.
    pub fn abre(&mut self, i: usize, p: &Pedido, titulo: &[u8], lienzo: M::Lienzo, duenio: M::Duenio, pid: i32) {
        let ((an, al), (aw, ah, pequena), th, ph) = (self.medida(p), self.area(p.flags), self.alto_titulo(), self.alto_panel());
        let (mut x, mut y, mut van, mut val) = (acota(p.x as i64), acota(p.y as i64), an, al);
        if p.x < 0 && p.flags & F_MARCO != 0 {
            self.cascada = (self.cascada + 1) % 8;
            (x, y) = (60 + self.cascada * 28, 50 + self.cascada * 26);
            if x + an > self.an { x = 1 }
            if y + al + 40 > self.al { y = th }
        }
        if self.no_cabe(p) {
            (van, val) = if aw as i64 * al as i64 > ah as i64 * an as i64 { (ah * an / al, ah) } else { (aw, aw * al / an) };
        }
        if pequena {
            let arriba = self.tema.panel_top != 0;
            let (a, b) = (th + if arriba { ph } else { 0 }, self.al - if arriba { 0 } else { ph } - 1);
            x = x.min(self.an - 1 - van).max(1);
            y = y.min(b - val).max(a);
        }
        self.v[i] = Some(Ventana {
            flags: p.flags, estado: 0, titulo: corta_titulo(titulo), x, y, an: van, al: val, can: an, cal: al, lienzo, duenio, pid,
            antes: Zona::de(x, y, van, val), antes_completa: Zona::de(x, y, van, val), cierre: 0,
            sin_puntero: false, crudas: false, sueltas: false, fina: false,
            escritorio: self.escritorio_para(pid, p.flags),
            fija: pid == 1, // los avisos y menús del propio escritorio se ven en todos
            madre: if p.flags & F_DENTRO != 0 { p.x } else { 0 }, avisada: false,
        });
        if p.flags & F_DENTRO != 0 {
            (x, y) = (0, 0);
            return self.cambia(i, |v| (v.x, v.y) = (x, y));
        }
        self.pon_z(i);
        self.ensucia_ventana(i);
        if matches!(self.capa(i), 1 | 3 | 4) && p.flags & F_SINFOCO == 0 && self.visible(i) {
            self.da_foco(Some(i));
        }
        self.avisa_lista();
    }
    /// Comprueba que la ventana `id` (desde 1) existe y es del programa `pid`.
    pub fn es_de(&self, id: i32, pid: i32) -> Option<usize> { self.busca(id).filter(|i| self.v[*i].as_ref().is_some_and(|v| v.pid == pid)) }
    fn busca(&self, id: i32) -> Option<usize> {
        let i = usize::try_from(id).ok()?.checked_sub(1)?;
        self.v.get(i)?.as_ref().map(|_| i)
    }
    /// Cierra la ventana `i` y devuelve su lienzo.
    pub fn cierra(&mut self, i: usize) -> Option<M::Lienzo> {
        self.ensucia_ventana(i);
        self.quita_z(i);
        let v = self.v[i].take()?;
        if v.dentro() {
            self.avisa_madre(i, v.pid, v.madre, FIN, 0);
            return Some(v.lienzo);
        }
        if self.agarre == Some(i) { self.agarre = None }
        if self.encima == Some(i) { self.encima = None }
        match self.arrastre {
            Arrastre::Mover { v, .. } => if v == i { self.arrastre = Arrastre::Nada },
            Arrastre::Medir { v, r, .. } => if v == i {
                self.ensucia_marca(r);
                self.arrastre = Arrastre::Nada;
            },
            Arrastre::Nada => {}
        }
        if self.foco == Some(i) {
            self.foco = None;
            self.foco_arriba();
        }
        self.avisa_lista();
        Some(v.lienzo)
    }
    /// La primera ventana del programa `pid`, para cerrarlas todas cuando termina.
    pub fn alguna_de(&self, pid: i32) -> Option<usize> { self.v.iter().position(|v| v.as_ref().is_some_and(|v| v.pid == pid)) }
    /// El programa ha dibujado en esa zona de su ventana.
    pub fn presenta(&mut self, i: usize, x: i32, y: i32, an: i32, al: i32) {
        let Some(v) = self.v[i].as_mut() else { return };
        if v.dentro() {
            let (m, pid, ya) = (v.madre, v.pid, core::mem::replace(&mut v.avisada, true));
            if !ya {
                self.avisa_madre(i, pid, m, 0, 0);
            }
            return;
        }
        let z = if an <= 0 || v.an != v.can || v.al != v.cal {
            Zona::de(v.x, v.y, v.an, v.al)
        } else {
            Zona::de(v.x + acota(x as i64), v.y + acota(y as i64), an, al.max(0)).corta(&Zona::de(v.x, v.y, v.an, v.al))
        };
        if self.visible(i) {
            self.ensucia(z);
        }
    }
    /// Cambia el lienzo de la ventana `i` y devuelve el de antes.
    pub fn cambia_lienzo(&mut self, i: usize, an: i32, al: i32, l: M::Lienzo) -> Option<M::Lienzo> {
        let mut viejo = None;
        self.cambia(i, |v| {
            viejo = Some(core::mem::replace(&mut v.lienzo, l));
            (v.an, v.al, v.can, v.cal) = (an, al, an, al);
        });
        viejo
    }
    pub fn tope(&self, i: usize, an: i32, al: i32) -> (i32, i32) {
        if self.v[i].as_ref().is_some_and(Ventana::dentro) { Self::tope_dentro(an, al) } else { (an.min(self.an), al.min(self.al)) }
    }
    /// Las de dentro pueden ser más altas que la pantalla: la de fuera enseña el trozo que toque.
    fn tope_dentro(an: i32, al: i32) -> (i32, i32) { (an.clamp(1, 4096), al.clamp(1, 4096)) }

    // ---------------------------------------------------------------- ventanas de dentro
    /// Si `id` puede ser la de fuera de una ventana de dentro. Una dentro de otra, hasta tres.
    pub fn vale_madre(&self, id: i32) -> bool {
        let (mut k, mut hondo) = (id, 0);
        while let Some(v) = self.busca(k).and_then(|i| self.v[i].as_ref()) {
            if !v.dentro() {
                return hondo < 3;
            }
            (k, hondo) = (v.madre, hondo + 1);
        }
        false
    }
    /// En `y` va el programa: el número de una ventana cerrada lo estrena la siguiente, y un aviso de la de antes parecería de la nueva.
    fn avisa_madre(&mut self, i: usize, pid: i32, madre: i32, que: u32, letra: u32) {
        if let Some(m) = self.busca(madre) {
            self.envia(m, Evento { x: i as i32 + 1, y: pid, tecla: que, letra, ..Evento::de(E_DENTRO) });
        }
    }
    /// Una ventana de dentro que ya no tiene la de fuera: qué programa hay que cerrar.
    pub fn huerfana(&self) -> Option<(usize, i32)> { self.v.iter().enumerate().find_map(|(i, v)| v.as_ref().filter(|v| v.dentro() && self.busca(v.madre).is_none()).map(|v| (i, v.pid))) }
    /// El programa de la ventana donde se ve el marco que lleva el programa `pid`.
    pub fn madre_de(&self, pid: i32) -> Option<i32> {
        let v = self.v.iter().flatten().find(|v| v.pid == pid && v.dentro())?;
        self.v[self.busca(v.madre)?].as_ref().map(|v| v.pid)
    }
    /// De la de fuera a la de dentro, lo que sea; de la de dentro a la de fuera, solo recados.
    pub fn manda(&mut self, id: i32, e: &Evento, pid: i32) -> i32 {
        let Some(i) = self.busca(id) else { return NO_VALE };
        let suya = |m: i32| self.busca(m).is_some_and(|k| self.v[k].as_ref().is_some_and(|v| v.pid == pid));
        if self.v[i].as_ref().is_some_and(|v| v.dentro() && suya(v.madre)) {
            self.envia(i, *e);
            return 0;
        }
        let hija = self.v.iter().position(|v| v.as_ref().is_some_and(|v| v.dentro() && v.pid == pid && v.madre == id));
        match hija {
            Some(h) if e.tipo == E_DENTRO && e.tecla != 0 && e.tecla != FIN => self.avisa_madre(h, pid, id, e.tecla, e.letra),
            _ => return SIN_PERMISO,
        }
        0
    }
    /// La imagen de una ventana de dentro, para la de fuera: su lienzo y lo que mide.
    pub fn imagen(&mut self, id: i32, pid: i32) -> Option<(&M::Lienzo, i32, i32)> {
        let i = self.busca(id)?;
        let m = self.busca(self.v[i].as_ref().filter(|v| v.dentro())?.madre)?;
        self.v[m].as_ref().filter(|v| v.pid == pid)?;
        let v = self.v[i].as_mut()?;
        v.avisada = false;
        Some((&v.lienzo, v.can, v.cal))
    }
    pub fn pon_titulo(&mut self, i: usize, t: &[u8]) {
        self.cambia(i, |v| v.titulo = corta_titulo(t));
        self.avisa_lista();
    }
    fn ficha(&self, i: usize) -> Option<Info> {
        let v = self.v[i].as_ref()?;
        if v.dentro() {
            // dónde está de verdad y si se ve, lo dice la de fuera
            let m = self.ficha(self.busca(v.madre)?)?;
            return Some(Info { id: i as u32 + 1, x: m.x + v.x, y: m.y + v.y, an: v.can, al: v.cal, flags: v.flags, estado: m.estado & !(MAX | COMPLETA), lienzo: 0, titulo: v.titulo, pid: v.pid });
        }
        let mut estado = v.estado | (v.escritorio as u32) << BIT_ESCRITORIO;
        if self.foco == Some(i) { estado |= CON_FOCO }
        if !v.esta_en(self.activo) { estado |= EN_OTRO }
        if v.fija { estado |= FIJA }
        Some(Info { id: i as u32 + 1, x: v.x, y: v.y, an: v.can, al: v.cal, flags: v.flags, estado, lienzo: 0, titulo: v.titulo, pid: v.pid })
    }
    pub fn info(&self, id: i32) -> Option<Info> { self.ficha(self.busca(id)?) }
    /// Las ventanas de los programas, de abajo arriba y de los 4 escritorios.
    pub fn lista(&self) -> impl Iterator<Item = Info> + use<'_, M> { self.orden().filter(|i| self.capa_lista(*i)).filter_map(|i| self.ficha(i)) }
    fn capa_lista(&self, i: usize) -> bool { self.v[i].as_ref().is_some_and(Ventana::normal) }
    pub fn tema(&self) -> &Tema { &self.tema }
    pub fn pon_tema(&mut self, t: &Tema) {
        let n = self.tema.gen_.wrapping_add(1);
        self.tema = Tema { title_sc: if t.title_sc == 2 { 2 } else { 1 }, text_sc: if t.text_sc == 2 { 2 } else { 1 }, gen_: n, ..*t };
        self.ensucia_todo();
        self.avisa_lista();
        // un aviso a cada programa, aunque tenga varias ventanas
        for i in 0..MAXV {
            let Some(d) = self.v[i].as_ref().map(|v| v.duenio) else { continue };
            if !self.v[..i].iter().flatten().any(|v| v.duenio == d) {
                self.envia(i, Evento::de(E_TEMA));
            }
        }
    }
    pub fn puntero(&self) -> (i32, i32, i32) { (self.mx, self.my, self.forma as i32) }
    /// Para las capturas: quita o pone el puntero de la imagen.
    pub fn esconde_puntero(&mut self, si: bool) {
        self.sin_puntero = si;
        self.ensucia_puntero();
    }

    /// Órdenes sobre una ventana (`zw_op`). `pid` es quién lo pide.
    pub fn orden_de(&mut self, id: i32, op: i32, a: i64, b: i64, pid: i32) -> i32 {
        let Some(i) = self.busca(id) else { return NO_VALE };
        if self.capa(i) == 4 && pid != 1 {
            return SIN_PERMISO; // nadie más puede mover ni ocultar la pantalla de bloqueo
        }
        let Some(v) = self.v[i].as_mut() else { return NO_VALE };
        let suya = v.pid == pid;
        if v.dentro() {
            // solo se coloca (lo hace la de fuera); lo demás lo decide ella
            let m = v.madre;
            if op == 3 && self.es_de(m, pid).is_some() {
                self.cambia(i, |v| (v.x, v.y) = (acota(a), acota(b)));
                return 0;
            }
            return if suya && matches!(op, 6..=8 | 13) { 0 } else { NO_VALE };
        }
        match op {
            1 => self.activa(i),
            2 => self.minimiza(i),
            3 => self.cambia(i, |v| (v.x, v.y) = (acota(a), acota(b))),
            4 => self.maximiza(i),
            // a: 0 cerrar, 1 el equipo se apaga (pregunta si guardar), 2 se apaga y nadie contesta (guarda sin preguntar)
            5 => self.envia(i, Evento { x: acota(a), ..Evento::de(E_CERRAR) }),
            6 => {
                v.sin_puntero = a != 0;
                self.ensucia_puntero();
            }
            7 => v.crudas = a != 0,
            8 => if suya { v.sueltas = a != 0 },
            9 => if suya { self.pon_completa(i, a != 0) },
            10 => return self.orden_escritorio(a),
            11 => return self.manda_a(i, a, b != 0),
            12 => self.fija(i, a != 0),
            13 => if suya { v.fina = a != 0 },
            _ => return NO_VALE,
        }
        0
    }
    fn activa(&mut self, i: usize) {
        if let Some(v) = self.v[i].as_mut() {
            v.estado &= !MIN;
            let (e, aqui) = (v.escritorio, v.esta_en(self.activo));
            if !aqui {
                self.ve_a(e, None);
            }
        }
        self.sube(i);
        self.da_foco(Some(i));
        self.avisa_lista();
    }
    fn minimiza(&mut self, i: usize) {
        self.ensucia_ventana(i);
        if let Some(v) = self.v[i].as_mut() {
            v.estado |= MIN;
        }
        if self.foco == Some(i) {
            self.foco_arriba();
        }
        self.avisa_lista();
    }
}

fn corta_titulo(t: &[u8]) -> [u8; 64] {
    let mut o = [0; 64];
    let n = t.iter().position(|c| *c == 0).unwrap_or(t.len()).min(63);
    o[..n].copy_from_slice(&t[..n]);
    o
}
