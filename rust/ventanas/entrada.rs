//! Ratón y teclado: qué ventana recibe cada cosa, y los atajos del sistema.
use crate::*;

const DESDE_REPITE: u64 = 450;
const CADA_REPITE: u64 = 1000 / 30;
/// El programa que no se ha cerrado en este tiempo no responde.
const NO_RESPONDE: u64 = 3000;
/// Teclas 0x100 y siguientes: las que entiende la barra del escritorio.
const AL_INICIO: u32 = 0x100;
const AL_ARCHIVOS: u32 = 0x101;
const AL_BLOQUEAR: u32 = 0x102;
const AL_MONITOR: u32 = 0x103;
/// Botón derecho en el título de una ventana: `x`,`y` es dónde y `letra` cuál.
const AL_MENU_VENTANA: u32 = 0x104;
/// Captura de la pantalla entera y de la ventana activa, por si la tecla Impr Pant falla o no la hay.
const AL_CAPTURA: u32 = 0x105;
const AL_CAPTURA_VENTANA: u32 = 0x106;

/// No se repiten los modificadores ni Esc, Bloq Mayús, Impr Pant, Bloq Despl, Pausa, Bloq Num y silencio.
fn se_repite(u: u8) -> bool { (4..0xE0).contains(&u) && !matches!(u, 0x29 | 0x39 | 0x46 | 0x47 | 0x48 | 0x53 | 0x7F | 0xB0..=0xB3 | 0xB6 | 0xB7 | 0xBA..=0xC4) }

fn modificador(u: u8) -> u32 {
    match u {
        0xE0 | 0xE4 => M_CTRL,
        0xE1 | 0xE5 => M_MAYUS,
        0xE2 => M_ALT,
        0xE6 => M_ALTGR,
        0xE3 | 0xE7 => M_WIN,
        _ => 0,
    }
}

/// Forma del puntero según el borde: 1 horizontal, 2 vertical, 3 y 4 las diagonales.
fn forma_de(e: u8) -> u8 {
    match (e & 3, e & 12) {
        (0, 0) => 0,
        (_, 0) => 1,
        (0, _) => 2,
        (1, 4) | (2, 8) => 3,
        _ => 4,
    }
}

impl<M: Medio> Gestor<M> {
    // ---------------------------------------------------------------- ratón
    /// Borde de la ventana que hay en ese punto, para cambiarla de tamaño: 1 izquierda, 2 derecha, 4 arriba, 8 abajo.
    fn borde(&self, i: usize, x: i32, y: i32) -> u8 {
        let Some(v) = self.v[i].as_ref() else { return 0 };
        if !v.con_marco() || v.estado & (MAX | MIN) != 0 {
            return 0;
        }
        const FUERA: i32 = 5;
        const DENTRO: i32 = 3;
        const ESQUINA: i32 = 14;
        let f = self.fuera(i);
        if !(Zona { x0: f.x0 - FUERA, y0: f.y0 - FUERA, x1: f.x1 + FUERA, y1: f.y1 + FUERA }).tiene(x, y) {
            return 0;
        }
        let lado = |d: i32| (if x < f.x0 + d { 1 } else if x >= f.x1 - d { 2 } else { 0 }, if y < f.y0 + d { 4 } else if y >= f.y1 - d { 8 } else { 0 });
        let (mut h, mut v) = lado(DENTRO);
        if h == 0 && v == 0 {
            return 0;
        }
        let (eh, ev) = lado(ESQUINA);
        if h != 0 { v |= ev }
        if v != 0 && h == 0 { h = eh }
        h | v
    }
    /// La ventana que hay en ese punto. Con la pantalla bloqueada, siempre la del bloqueo.
    fn en(&self, x: i32, y: i32) -> Option<usize> {
        self.bloqueo().or_else(|| self.orden().rev().find(|i| self.visible(*i) && (self.fuera(*i).tiene(x, y) || self.borde(*i, x, y) != 0)))
    }
    pub(crate) fn ensucia_puntero(&mut self) { self.ensucia(Zona::de(self.mx - 10, self.my - 10, 28, 28)) }
    pub(crate) fn ensucia_marca(&mut self, r: Zona) {
        let t = self.alto_titulo();
        self.ensucia(Zona::de(r.x0 - 3, r.y0 - t - 2, r.ancho() + 6, r.alto() + t + 6));
    }
    /// Evento de ratón con la posición contada desde la ventana.
    fn envia_raton(&mut self, i: usize, tipo: u32, rueda: i32, boton: u32) {
        let Some(v) = self.v[i].as_ref() else { return };
        let e = Evento { x: self.mx - v.x, y: self.my - v.y, tecla: rueda as u32, boton, ..Evento::de(tipo) };
        self.envia(i, e);
    }

    /// El ratón se ha movido `dx`,`dy` (los ratones normales).
    pub fn raton_mueve(&mut self, dx: i32, dy: i32, b: u32, rueda: i32) { self.raton(self.mx.saturating_add(dx), self.my.saturating_add(dy), b, rueda) }
    /// El ratón está en `x`,`y` con los botones `b`.
    pub fn raton(&mut self, x: i32, y: i32, b: u32, rueda: i32) {
        let (x, y) = (x.min(self.an - 1).max(0), y.min(self.al - 1).max(0));
        let (pulsados, sueltos) = (b & !self.botones, self.botones & !b);
        if (x, y) != (self.mx, self.my) {
            self.ensucia_puntero();
            (self.mx, self.my) = (x, y);
            self.ensucia_puntero();
            self.mueve(b);
        }
        if rueda != 0 && let Some(i) = self.agarre.or_else(|| self.en(x, y)) {
            self.envia_raton(i, E_RUEDA, rueda, b);
        }
        if pulsados != 0 {
            match self.en(x, y) {
                Some(i) => self.pulsa(i, pulsados),
                None => self.da_foco(None),
            }
        }
        if sueltos != 0 {
            if let Some(i) = self.agarre {
                self.envia_raton(i, E_SUBE, 0, sueltos);
                if b & 7 == 0 {
                    self.agarre = None;
                }
            }
            if b & 1 == 0 {
                self.suelta_arrastre();
            }
        }
        self.botones = b;
    }
    /// Dos dedos deslizan en el panel táctil: la página de la ventana que hay debajo del puntero baja `dy` micras y va `dx` a
    /// la derecha. `fin`: se han levantado.
    pub fn desliza(&mut self, dx: i32, dy: i32, fin: bool) {
        let Some(i) = self.agarre.or_else(|| self.en(self.mx, self.my)) else { return };
        let Some(v) = self.v[i].as_ref() else { return };
        if v.fina {
            let e = Evento { x: self.mx - v.x, y: self.my - v.y, tecla: dy as u32, letra: dx as u32, boton: fin as u32, ..Evento::de(E_DESLIZA) };
            return self.envia(i, e);
        }
        if fin || (dy < 0) != (self.deslizado < 0) {
            self.deslizado = 0; // al cambiar de sentido se empieza de nuevo
        }
        self.deslizado = self.deslizado.saturating_add(dy);
        let pasos = self.deslizado / MUESCA;
        if pasos != 0 {
            self.deslizado %= MUESCA;
            self.envia_raton(i, E_RUEDA, -pasos, self.botones);
        }
    }
    /// Tres dedos se separan (`n` positivo) o se juntan: es Ctrl y la rueda, que en todas partes acerca y aleja la página.
    pub fn zoom(&mut self, n: i32) {
        let Some(i) = self.agarre.or_else(|| self.en(self.mx, self.my)) else { return };
        let modos = self.modos;
        self.modos |= M_CTRL;
        self.envia_raton(i, E_RUEDA, n, self.botones);
        self.modos = modos;
        self.envia_raton(i, E_MUEVE, 0, self.botones); // y que nadie se quede creyendo que Ctrl sigue pulsada
    }
    fn mueve(&mut self, b: u32) {
        let (mx, my, th) = (self.mx, self.my, self.alto_titulo());
        match self.arrastre {
            Arrastre::Mover { v: i, dx, dy } => self.cambia(i, |v| {
                v.x = (dx + mx).max(1 - v.an + 60);
                v.y = (dy + my).max(th);
            }),
            Arrastre::Medir { v: i, borde, r: viejo } => {
                let Some(v) = self.v[i].as_ref() else { return };
                let medible = v.flags & F_MEDIBLE != 0;
                let (minw, minh) = if medible { (320, 200) } else { (80, 60) };
                let (mut x0, mut y0, mut x1, mut y1) = (v.x, v.y, v.x + v.an, v.y + v.al);
                if borde & 1 != 0 { x0 = (mx + 1).min(x1 - minw) }
                if borde & 2 != 0 { x1 = mx.max(x0 + minw) }
                if borde & 4 != 0 { y0 = (my + th).min(y1 - minh).max(th) }
                if borde & 8 != 0 { y1 = my.max(y0 + minh) }
                let (mut w, mut h) = ((x1 - x0).min(self.an), (y1 - y0).min(self.al));
                let (mut x, mut y) = (x0, y0);
                if !medible {
                    // las de tamaño fijo se amplían o reducen sin deformarse
                    w = w.max(v.can / 4);
                    h = w * v.cal / v.can;
                    if borde & 1 != 0 { x = x1 - w }
                    if borde & 4 != 0 { y = y1 - h }
                }
                let r = Zona::de(x, y, w, h);
                self.ensucia_marca(viejo);
                self.arrastre = Arrastre::Medir { v: i, borde, r };
                self.ensucia_marca(r);
            }
            Arrastre::Nada => {
                let i = self.agarre.or_else(|| self.en(mx, my));
                if i != self.encima {
                    if let Some(o) = core::mem::replace(&mut self.encima, i) {
                        self.envia(o, Evento::de(E_SALE));
                    }
                    if let Some(i) = i {
                        self.envia(i, Evento::de(E_ENTRA));
                    }
                }
                let f = if self.agarre.is_none() { i.map_or(0, |i| forma_de(self.borde(i, mx, my))) } else { 0 };
                if f != self.forma {
                    self.forma = f;
                    self.ensucia_puntero();
                }
                if f == 0 && let Some(i) = i {
                    self.envia_raton(i, E_MUEVE, 0, b);
                }
            }
        }
    }
    fn pulsa(&mut self, i: usize, b: u32) {
        let Some(v) = self.v[i].as_ref() else { return };
        if v.flags & F_SINFOCO == 0 {
            match self.capa(i) {
                0 => self.da_foco(Some(i)),
                1 | 3 | 4 => {
                    self.sube(i);
                    self.da_foco(Some(i));
                }
                _ => {}
            }
        }
        let (mx, my, f, e) = (self.mx, self.my, self.fuera(i), self.borde(i, self.mx, self.my));
        let Some(v) = self.v[i].as_ref() else { return };
        let r = Zona::de(v.x, v.y, v.an, v.al);
        if e != 0 && b & 1 != 0 {
            self.arrastre = Arrastre::Medir { v: i, borde: e, r };
            self.ensucia_marca(r);
        } else if r.tiene(mx, my) {
            self.agarre = Some(i);
            self.envia_raton(i, E_BAJA, 0, b);
        } else if v.con_marco() && my < f.y0 + self.alto_titulo() {
            let (bx, paso) = (f.x1 - 23 * self.escala(), 22 * self.escala());
            if b & 1 == 0 {
                if b & 2 != 0 && v.normal() {
                    self.al_escritorio(Evento { x: mx, y: my, tecla: AL_MENU_VENTANA, letra: i as u32 + 1, ..Evento::de(E_TECLA) });
                }
            } else if mx >= bx {
                self.boton_cerrar(i);
            } else if mx >= bx - paso {
                self.maximiza(i);
            } else if mx >= bx - 2 * paso {
                self.minimiza(i);
            } else if v.estado & MAX == 0 {
                self.arrastre = Arrastre::Mover { v: i, dx: v.x - mx, dy: v.y - my };
            }
        }
    }
    /// La X. Si se pulsa otra vez pasados 3 segundos, el programa no responde y se cierra a la fuerza.
    fn boton_cerrar(&mut self, i: usize) {
        let ahora = self.m.ahora();
        let Some(v) = self.v[i].as_mut() else { return };
        if v.cierre != 0 && ahora.saturating_sub(v.cierre) > NO_RESPONDE && v.pid != 1 {
            let (d, pid) = (v.duenio, v.pid);
            self.m.termina(d, pid);
        } else {
            v.cierre = ahora.max(1);
            self.envia(i, Evento::de(E_CERRAR));
        }
    }
    fn suelta_arrastre(&mut self) {
        if let Arrastre::Medir { v: i, r, .. } = core::mem::replace(&mut self.arrastre, Arrastre::Nada) {
            self.ensucia_marca(r);
            let igual = self.v[i].as_ref().is_some_and(|v| (v.an, v.al) == (r.ancho(), r.alto()));
            self.cambia(i, |v| (v.x, v.y) = (r.x0, r.y0));
            if !igual {
                self.mide(i, r.ancho(), r.alto());
            }
        }
    }

    // ---------------------------------------------------------------- mando de juegos
    /// El dedo sobre el panel en modo dedo (para firmar): solo para la ventana activa, y si es del programa que lo pidió.
    /// Devuelve `false` si ya no lo es: entonces el núcleo devuelve el panel a ratón.
    pub fn dedo(&mut self, x: i32, y: i32, presion: u32, botones: u32, pid: i32) -> bool {
        match self.foco {
            Some(i) if pid != 0 && self.v[i].as_ref().is_some_and(|v| v.pid == pid) => {
                self.envia(i, Evento { x, y, tecla: presion, boton: botones, ..Evento::de(E_DEDO) });
                true
            }
            _ => false,
        }
    }
    pub fn mando(&mut self, botones: u32, x: i32, y: i32, cual: u32) {
        if let Some(i) = self.foco {
            self.envia(i, Evento { x, y, tecla: cual, boton: botones, ..Evento::de(E_MANDO) });
        }
    }

    // ---------------------------------------------------------------- teclado
    /// Una tecla (código USB) se pulsa o se suelta. La repetición la hace el sistema, igual para todos los teclados.
    pub fn tecla(&mut self, u: u8, baja: bool) {
        if baja && u == self.repite {
            return; // repetición propia de los teclados PS/2
        }
        if baja && se_repite(u) {
            (self.repite, self.repite_en) = (u, self.m.ahora() + DESDE_REPITE);
        } else if u == self.repite || (baja && u < 0xE0) {
            self.repite = 0;
        }
        self.reparte(u, baja, false);
    }
    /// Lo que toca hacer con el paso del tiempo: repetir la tecla pulsada y quitar el aviso de escritorio.
    /// Devuelve si hay una tecla repitiéndose.
    pub fn pulso(&mut self) -> bool {
        self.caduca_aviso();
        for _ in 0..3 {
            if self.repite == 0 || self.m.ahora() < self.repite_en {
                break;
            }
            self.reparte(self.repite, true, true);
            self.repite_en += CADA_REPITE;
        }
        // si el sistema iba retrasado, no se acumulan pulsaciones
        if self.repite != 0 && self.m.ahora() >= self.repite_en {
            self.repite_en = self.m.ahora() + CADA_REPITE;
        }
        self.repite != 0
    }
    fn cambia_luz(&mut self, m: u32) {
        self.modos ^= m;
        self.m.luces(((self.modos & M_NUM != 0) as u8) << 1 | ((self.modos & M_BLOQ != 0) as u8) << 2);
    }
    fn pon_modo(&mut self, m: u32, si: bool) { if si { self.modos |= m } else { self.modos &= !m } }
    /// Manda la tecla a la ventana, con la letra que le toca en la distribución del teclado.
    fn da_tecla(&mut self, i: usize, u: u8, baja: bool, con_letra: bool) {
        let letra = if baja && con_letra { self.m.letra(u, self.modos) } else { 0 };
        self.envia(i, Evento { tecla: u as u32, letra, ..Evento::de(if baja { E_TECLA } else { E_SUELTA }) });
    }
    fn atajo(&mut self, tecla: u32) { self.al_escritorio(Evento { tecla, ..Evento::de(E_TECLA) }) }

    fn reparte(&mut self, u: u8, baja: bool, repe: bool) {
        // las de volumen y las de la música son del equipo que se tiene delante, también con la pantalla bloqueada o en el escritorio remoto
        if matches!(u, 0x7F..=0x81 | 0xB0..=0xC4) {
            // en los Mac, además, el brillo y la luz del teclado; y dos que con la pantalla bloqueada no hacen nada
            match u {
                _ if !baja => {}
                0xB6 | 0xB7 | 0xBB..=0xC3 if self.bloqueo().is_some() => {} // ni las que abren programas
                0xB6 => self.ver_escritorio(),
                0xB7 => self.atajo(AL_INICIO),
                _ => self.atajo(u as u32),
            }
            return;
        }
        let bit = modificador(u);
        let bloqueo = self.bloqueo();
        // el visor del escritorio remoto se lo pasa todo al otro equipo
        if bloqueo.is_none() && let Some(i) = self.foco && matches!(self.capa(i), 1 | 3) && self.v[i].as_ref().is_some_and(|v| v.crudas) {
            self.pon_modo(bit, baja);
            return self.da_tecla(i, u, baja, bit == 0);
        }
        if baja && u == 0x53 { return self.cambia_luz(M_NUM) }
        if baja && u == 0x39 { return self.cambia_luz(M_BLOQ) }
        let mut u = u;
        if self.modos & M_NUM == 0 && (0x59..=0x63).contains(&u) {
            // el teclado numérico sin Bloq Num: 1 a 9, 0 y punto son Fin, flechas, Inicio...
            const NAV: [u8; 11] = [0x4D, 0x51, 0x4E, 0x50, 0, 0x4F, 0x4A, 0x52, 0x4B, 0x49, 0x4C];
            u = NAV[(u - 0x59) as usize];
            if u == 0 {
                return;
            }
        }
        // la tecla Windows sola abre el menú Inicio
        if bit == M_WIN {
            if baja {
                self.solo_win = true;
            } else if self.solo_win && bloqueo.is_none() {
                self.solo_win = false;
                self.atajo(AL_INICIO);
            }
        } else if baja {
            self.solo_win = false;
        }
        if bit != 0 {
            self.pon_modo(bit, baja);
            if bloqueo.is_none() && let Some(i) = self.foco && self.v[i].as_ref().is_some_and(|v| v.sueltas) {
                self.da_tecla(i, u, baja, false);
            }
            return;
        }
        if baja && bloqueo.is_none() && self.atajo_sistema(u, repe) {
            return;
        }
        if baja && u == 0x46 { return self.atajo(u as u32) } // Impr Pant
        if let Some(i) = bloqueo {
            self.da_foco(Some(i));
            return self.da_tecla(i, u, baja, true);
        }
        if baja && self.modos & M_ALT != 0 && u == 0x2B { return self.siguiente() } // Alt+Tab
        let Some(i) = self.foco else { return };
        if baja && self.modos & M_ALT != 0 && u == 0x3D { return self.envia(i, Evento::de(E_CERRAR)) } // Alt+F4
        self.da_tecla(i, u, baja, true);
    }

    /// Atajos que valen en todas partes. Devuelve si la tecla era uno.
    fn atajo_sistema(&mut self, u: u8, repe: bool) -> bool {
        let m = self.modos & (M_MAYUS | M_CTRL | M_ALT | M_ALTGR | M_WIN);
        let (win, ctrl, mayus) = (m & M_WIN != 0, m & M_CTRL != 0, m & M_MAYUS != 0);
        // Ctrl+Alt+flechas, o +1 a 4: otro escritorio; con Mayús, la ventana se viene también
        if m & !M_MAYUS == M_CTRL | M_ALT {
            let paso = match u {
                0x4F | 0x51 => Some(1),
                0x50 | 0x52 => Some(-1),
                _ => None,
            };
            if paso.is_none() && !(0x1E..=0x21).contains(&u) {
                return false;
            }
            if !repe {
                let lleva = self.foco.filter(|i| mayus && self.v[*i].as_ref().is_some_and(|v| v.normal() && !v.fija));
                match paso {
                    Some(p) => self.al_lado(p, lleva),
                    None => self.ve_a(u - 0x1E, lleva),
                }
            }
            return true;
        }
        match u {
            0x08 if win => self.atajo(AL_ARCHIVOS),
            0x0F if win => self.atajo(AL_BLOQUEAR),
            0x29 if ctrl && mayus => self.atajo(AL_MONITOR),
            0x07 if win => self.ver_escritorio(),
            // Win+Mayús+3 y Win+Mayús+4, como ⌘⇧3 y ⌘⇧4 en el Mac
            0x20 if win && mayus && !repe => self.atajo(AL_CAPTURA),
            0x21 if win && mayus && !repe => self.atajo(AL_CAPTURA_VENTANA),
            0x1A if ctrl && m & (M_ALT | M_MAYUS) == 0 => match self.foco {
                Some(i) if self.capa(i) == 1 && self.v[i].as_ref().is_some_and(|v| !v.sueltas) => self.envia(i, Evento::de(E_CERRAR)),
                _ => return false,
            },
            _ => return false,
        }
        true
    }
    /// Win+D: minimiza las ventanas de este escritorio, o las devuelve si ya lo estaban.
    fn ver_escritorio(&mut self) {
        let hay = self.orden().any(|i| self.capa(i) == 1 && self.visible(i));
        for i in 0..MAXV {
            if self.capa(i) == 1 && let Some(v) = self.v[i].as_mut() && !v.dentro() && v.esta_en(self.activo) {
                if hay { v.estado |= MIN } else { v.estado &= !MIN }
            }
        }
        self.ensucia_todo();
        self.foco_arriba();
        self.avisa_lista();
    }
    /// Alt+Tab: la ventana de más abajo de este escritorio pasa arriba.
    fn siguiente(&mut self) {
        let mut l = self.orden().filter(|i| self.capa(*i) == 1 && self.v[*i].as_ref().is_some_and(|v| v.esta_en(self.activo)));
        let (Some(i), Some(_)) = (l.next(), l.next()) else { return };
        drop(l);
        if let Some(v) = self.v[i].as_mut() {
            v.estado &= !MIN;
        }
        self.sube(i);
        self.da_foco(Some(i));
    }
}
