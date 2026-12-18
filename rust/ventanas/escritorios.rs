//! Los 4 escritorios. Cada ventana está en uno, o fija en todos; el fondo, la barra y el bloqueo se ven siempre.
use crate::{Arrastre, Evento, Gestor, Medio, Zona, E_SALE, E_SUBE, NO_VALE, SIN_PERMISO};

pub const ESCRITORIOS: u8 = 4;
/// Lo que se ve el aviso con los 4 escritorios en pequeño.
const AVISO_MS: u64 = 900;

impl<M: Medio> Gestor<M> {
    /// En qué escritorio se abre una ventana: en el que se está viendo. Un menú va con la ventana de su programa.
    pub(crate) fn escritorio_para(&self, pid: i32, flags: u32) -> u8 {
        if flags & crate::F_EMERGENTE == 0 {
            return self.activo;
        }
        let suyas = || self.orden().rev().filter_map(|i| self.v[i].as_ref()).filter(|v| v.pid == pid && v.normal());
        if suyas().any(|v| v.esta_en(self.activo)) {
            return self.activo;
        }
        suyas().next().map_or(self.activo, |v| v.escritorio)
    }

    /// Cambia de escritorio. `lleva` es una ventana que se va con él.
    pub(crate) fn ve_a(&mut self, n: u8, lleva: Option<usize>) {
        if n >= ESCRITORIOS || n == self.activo {
            return;
        }
        // la ventana que se está moviendo con el ratón también se viene
        let movida = if let Arrastre::Mover { v, .. } = self.arrastre { Some(v) } else { None };
        for i in [lleva, movida].into_iter().flatten() {
            if let Some(v) = self.v[i].as_mut() {
                v.escritorio = n;
            }
        }
        self.activo = n;
        if let Arrastre::Medir { .. } = self.arrastre {
            self.arrastre = Arrastre::Nada;
        }
        // las que dejan de verse sueltan el ratón, para que no se queden con un botón pulsado
        if let Some(i) = self.agarre && !self.visible(i) {
            self.agarre = None;
            self.envia(i, Evento { boton: self.botones, ..Evento::de(E_SUBE) });
        }
        if let Some(i) = self.encima && !self.visible(i) {
            self.encima = None;
            self.envia(i, Evento::de(E_SALE));
        }
        self.forma = 0;
        match lleva.or(movida).or(self.foco).filter(|i| self.visible(*i) && self.capa(*i) != 0) {
            Some(i) => {
                self.sube(i);
                self.da_foco(Some(i));
            }
            None => self.foco_arriba(),
        }
        self.aviso_hasta = self.m.ahora() + AVISO_MS;
        self.ensucia_todo();
        self.avisa_lista();
    }

    /// Orden 10: `n` de 0 a 3 cambia de escritorio; -1 solo pregunta. Devuelve el que se está viendo.
    pub(crate) fn orden_escritorio(&mut self, n: i64) -> i32 {
        if n >= 0 {
            let Ok(n) = u8::try_from(n) else { return NO_VALE };
            if n >= ESCRITORIOS {
                return NO_VALE;
            }
            if self.bloqueo().is_some() {
                return SIN_PERMISO;
            }
            self.ve_a(n, None);
        }
        self.activo as i32
    }

    /// Orden 11: lleva la ventana al escritorio `n`; con `sigue`, se va también a él.
    pub(crate) fn manda_a(&mut self, i: usize, n: i64, sigue: bool) -> i32 {
        let Ok(n) = u8::try_from(n) else { return NO_VALE };
        let Some(v) = self.v[i].as_ref() else { return NO_VALE };
        if n >= ESCRITORIOS || !v.normal() {
            return NO_VALE;
        }
        self.cambia(i, |v| (v.escritorio, v.fija) = (n, false));
        if sigue && n != self.activo {
            self.ve_a(n, Some(i));
        } else {
            if self.foco == Some(i) && !self.visible(i) {
                self.foco_arriba();
            }
            self.avisa_lista();
        }
        0
    }

    /// Orden 12: que se vea en los 4 escritorios, o solo en el que se está viendo.
    pub(crate) fn fija(&mut self, i: usize, si: bool) {
        let e = self.activo;
        self.cambia(i, |v| (v.fija, v.escritorio) = (si, e));
        self.avisa_lista();
    }

    /// Al escritorio de al lado; después del último viene el primero.
    pub(crate) fn al_lado(&mut self, paso: i8, lleva: Option<usize>) {
        self.ve_a((self.activo as i8 + paso).rem_euclid(ESCRITORIOS as i8) as u8, lleva);
    }

    /// Quita el aviso cuando se cumple su tiempo.
    pub(crate) fn caduca_aviso(&mut self) {
        if self.aviso_hasta != 0 && self.m.ahora() >= self.aviso_hasta {
            let z: Zona = self.zona_aviso();
            self.aviso_hasta = 0;
            self.ensucia(Zona { x0: z.x0 - 4, y0: z.y0 - 4, x1: z.x1 + 4, y1: z.y1 + 4 });
        }
    }
}
