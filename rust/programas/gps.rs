//! GPS: dónde estamos, a qué velocidad y qué satélites se ven, con el receptor USB que esté enchufado. No usa la red para nada.
#![no_std]
#![no_main]
use core::ffi::CStr;
use core::fmt::{Arguments, Write};
use ru_programa::gps::{en_el_cielo, octavo, Estado, Fijo, Grados, Red};
use ru_programa::serie::Localizador;
use ru_programa::*;

const ALTO_CABECERA: i32 = 46;
const VERDE: u32 = 0x22C55E;
const AMBAR: u32 = 0xF59E0B;
const GRIS: u32 = 0x9CA3AF;

/// Los rumbos en cada idioma. Ojo: la O es el oeste en español y el este en alemán (Ost).
const ROSA: [[&str; 8]; 3] = [["N", "NE", "E", "SE", "S", "SO", "O", "NO"], ["N", "NE", "E", "SE", "S", "SW", "W", "NW"], ["N", "NO", "O", "SO", "S", "SW", "W", "NW"]];
const ESTE_OESTE: [[char; 2]; 3] = [['E', 'O'], ['E', 'W'], ['O', 'W']];

/// Un número con `dec` decimales y la coma del idioma.
struct Num(f32, usize);
impl core::fmt::Display for Num {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        let mut t = Cadena::<24>::nueva();
        let _ = write!(t, "{:.*}", self.1, self.0);
        t.texto().chars().try_for_each(|c| f.write_char(if c == '.' && con_coma() { ',' } else { c }))
    }
}
fn color(r: Red) -> u32 {
    match r { Red::Gps => 0x2563EB, Red::Glonass => 0xDC2626, Red::Galileo => 0x16A34A, Red::Beidou => 0xD97706, Red::Qzss => 0x9333EA, Red::Ayuda => 0x64748B }
}
/// La posición de las dos maneras que se usan: para leerla y para pegarla en un mapa.
fn escribe(e: &Estado) -> (Cadena<80>, Cadena<48>) {
    let (mut a, mut b, coma) = (Cadena::nueva(), Cadena::nueva(), con_coma());
    let _ = write!(a, "{}   {}", Grados { v: e.lat, letras: ['N', 'S'], coma }, Grados { v: e.lon, letras: ESTE_OESTE[idioma()], coma });
    let _ = write!(b, "{:.6}, {:.6}", e.lat, e.lon);
    (a, b)
}

struct Pantalla { v: Ventana, l: Localizador, copiado: u64 }
impl Pantalla {
    /// El botón de copiar, abajo a la izquierda.
    fn boton(&self) -> (i32, i32, i32, i32) { (24, self.v.alto() - 48, 190, 30) }
    fn dibuja(&mut self, ahora: u64) {
        let (w, h, c) = (self.v.ancho(), self.v.alto(), colores());
        let e = self.l.gps.estado;
        let hay = self.l.hallado();
        self.v.empieza(h);
        self.v.rect(0, 0, w, h, c.blanco);
        // lo que pasa, en una línea
        let (tono, que): (u32, &CStr) = match (hay, e.fijo) {
            _ if !self.l.hay_puertos => (GRIS, c"Enchufa el receptor GPS a un puerto USB."),
            (false, _) => (GRIS, c"Buscando el receptor..."),
            (_, Fijo::No) => (AMBAR, c"Buscando satélites. Pon el receptor donde vea el cielo."),
            (_, Fijo::Plano) => (VERDE, c"Posición encontrada, todavía sin altura."),
            _ => (VERDE, c"Posición encontrada."),
        };
        self.v.rect(0, 0, w, ALTO_CABECERA, c.panel);
        self.v.circulo(30, ALTO_CABECERA / 2, 7, tono);
        self.v.negrita(48, ALTO_CABECERA / 2 - 8, trad(que), c.texto);
        // la posición, en grande
        let y = ALTO_CABECERA + 22;
        let hay_lugar = hay && e.fijo != Fijo::No;
        if hay_lugar {
            let coma = con_coma();
            for (k, g) in [Grados { v: e.lat, letras: ['N', 'S'], coma }, Grados { v: e.lon, letras: ESTE_OESTE[idioma()], coma }].iter().enumerate() {
                let mut t = Cadena::<40>::nueva();
                let _ = write!(t, "{g}");
                self.v.grande(24, y + k as i32 * 38, t.c(), c.acc, 2);
            }
            self.v.texto(24, y + 78, escribe(&e).1.c(), c.apagado);
        } else {
            for k in 0..2 {
                self.v.grande(24, y + k * 38, c"--° --' --\"", 0xC4C9D2, 2);
            }
        }
        // los datos
        let mut k = 0;
        let mut fila = |v: &mut Ventana, n: &'static CStr, vale: bool, a: Arguments| {
            let y = y + 112 + k * 24;
            k += 1;
            v.texto(24, y, trad(n), c.apagado);
            let mut t = Cadena::<120>::nueva();
            let _ = if vale { t.write_fmt(a) } else { t.write_str("—") };
            v.texto(160, y, t.c(), c.texto);
        };
        let v = &mut self.v;
        let vel = e.velocidad.filter(|_| hay_lugar);
        let rosa = ROSA[idioma()];
        fila(v, c"Velocidad", vel.is_some(), format_args!("{} km/h  ·  {} {}", Num(vel.unwrap_or(0.0) * 3.6, 1), Num(vel.unwrap_or(0.0) * 3600.0 / 1852.0, 1), trad_t(c"nudos")));
        // parado, el rumbo no significa nada
        let rumbo = e.rumbo.filter(|_| vel.is_some_and(|v| v > 0.3));
        fila(v, c"Rumbo", rumbo.is_some(), format_args!("{}°  {}", Num(rumbo.unwrap_or(0.0), 0), rosa[octavo(rumbo.unwrap_or(0.0))]));
        let alt = e.altura.filter(|_| hay_lugar);
        fila(v, c"Altura", alt.is_some(), format_args!("{} m", Num(alt.unwrap_or(0.0), 0)));
        let error = e.error().filter(|_| hay_lugar);
        fila(v, c"Margen de error", error.is_some(), format_args!("{} m", Num(error.unwrap_or(0.0), 0)));
        let vistos = e.sats().count();
        fila(v, c"Satélites", hay, format_args!("{} {} {}", if hay_lugar { e.usados } else { 0 }, trad_t(c"en uso de"), vistos));
        let hora = e.hora.filter(|_| hay);
        let o = hora.unwrap_or(gps::Hora { anio: 0, mes: 0, dia: 0, h: 0, m: 0, s: 0, ms: 0 });
        fila(v, c"Hora universal", hora.is_some(), format_args!("{:02}:{:02}:{:02}  ·  {:04}-{:02}-{:02}", o.h, o.m, o.s, o.anio, o.mes, o.dia));
        let f = self.l.ficha;
        fila(v, c"Receptor", self.l.hay_puertos, format_args!("{:.34}", f.producto()));
        fila(v, c"Puerto", self.l.hay_puertos, format_args!("{}  ·  {}  ·  {} {}", f.nombre(), f.chip(), self.l.baudios().unwrap_or(0), trad_t(c"baudios")));
        if hay_lugar {
            let b = self.boton();
            self.v.boton(b.0, b.1, b.2, b.3, if ahora < self.copiado { c"Copiada" } else { c"Copiar la posición" }, 0);
        }
        self.cielo(&e, w - 176, ALTO_CABECERA + 162, 124, hay);
        self.v.presenta();
    }
    /// El cielo visto desde abajo, con los satélites en su sitio, y debajo la fuerza con que se oye cada uno.
    fn cielo(&mut self, e: &Estado, x: i32, y: i32, r: i32, hay: bool) {
        let (v, linea, apagado) = (&mut self.v, 0xC4C9D2, colores().apagado);
        for k in 1..=3 {
            v.aro(x, y, r * k / 3, linea);
        }
        v.linea(x - r, y, x + r, y, linea);
        v.linea(x, y - r, x, y + r, linea);
        let [este, oeste] = [[c"E", c"O"], [c"E", c"W"], [c"O", c"W"]][idioma()];
        for (t, a, b) in [(c"N", x - 4, y - r - 29), (c"S", x - 4, y + r + 14), (este, x + r + 16, y - 8), (oeste, x - r - 24, y - 8)] {
            v.negrita(a, b, t, apagado);
        }
        if !hay {
            return;
        }
        let mut n = 0;
        let (base, alto) = (v.alto() - 34, 46);
        for s in e.sats() {
            let mut t = Cadena::<8>::nueva();
            let _ = write!(t, "{}", s.num);
            let mitad = ancho_texto(t.c()) / 2;
            if let (Some(a), Some(g)) = (s.alto, s.rumbo) {
                let (dx, dy) = en_el_cielo(a, g);
                let (px, py) = (x + (dx * r as f32) as i32, y + (dy * r as f32) as i32);
                v.circulo(px, py, 12, if s.usado { color(s.red) } else if s.senal > 0 { 0xE5E7EB } else { 0xF3F4F6 });
                v.aro(px, py, 12, if s.senal > 0 { color(s.red) } else { linea });
                v.texto(px - mitad, py - 8, t.c(), if s.usado { 0xFFFFFF } else { 0x4B5563 });
            }
            if s.senal > 0 && n < 14 {
                let (bx, hb) = (x - r - 24 + n * 22, alto * (s.senal as i32).min(50) / 50);
                v.rect(bx, base - hb, 16, hb, if s.usado { color(s.red) } else { linea });
                v.texto(bx + 8 - mitad, base + 2, t.c(), apagado);
                n += 1;
            }
        }
    }
    fn copia(&mut self, ahora: u64) {
        if self.l.hallado() && self.l.gps.estado.fijo != Fijo::No {
            copia(escribe(&self.l.gps.estado).1.texto());
            self.copiado = ahora + 1500;
            anota(c"[prueba] gps: posicion copiada");
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn main(_a: *const core::ffi::c_char) -> i32 {
    let Some(v) = Ventana::nueva(c"GPS", 780, 470, CON_MARCO) else { return 1 };
    let mut p = Pantalla { v, l: Localizador::nuevo(), copiado: 0 };
    let (mut pintado, mut dicho) = (0, 0);
    p.dibuja(ahora_ms());
    anota(c"[prueba] gps abierto");
    loop {
        let e = p.v.espera(50);
        let ahora = ahora_ms();
        let nueva = p.l.paso(ahora);
        match e {
            Some(e) if e.tipo == CERRAR || (e.tipo == TECLA && e.letra == 27) => return 0,
            Some(e) if e.tipo == PULSA => {
                let b = p.boton();
                if (b.0..b.0 + b.2).contains(&e.x) && (b.1..b.1 + b.3).contains(&e.y) {
                    p.copia(ahora);
                }
                pintado = 0;
            }
            Some(_) => pintado = 0,
            None => {}
        }
        let estado = !p.l.hay_puertos as u8 | (p.l.hallado() as u8) << 1 | (p.l.gps.estado.fijo as u8) << 2;
        if nueva || estado != dicho || ahora - pintado >= 1000 {
            p.dibuja(ahora);
            pintado = ahora;
        }
        if estado != dicho {
            dicho = estado;
            let mut t = Cadena::<200>::nueva();
            let _ = write!(t, "[prueba] gps: puertos {}, receptor {} ({}), posicion {:?}: {}", p.l.hay_puertos, p.l.hallado(), p.l.ficha.nombre(), p.l.gps.estado.fijo, escribe(&p.l.gps.estado).1.texto());
            anota(t.c());
        }
    }
}
