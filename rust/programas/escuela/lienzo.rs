//! Lo que se repite al dibujar la Escuela: textos centrados, botones, tarjetas, estrellas y el dibujo de cada actividad.
use super::*;

pub const FONDO: u32 = 0xEEF3FA;
pub const TINTA: u32 = 0x1F2937;
pub const SUAVE: u32 = 0x64748B;
pub const GRIS: u32 = 0x475569;
pub const RAYA: u32 = 0xD5DEEA;
pub const VERDE: u32 = 0x15803D;
pub const ROJO: u32 = 0xC62828;
pub const ORO: u32 = 0xF5B301;
pub const TODO: (i32, i32) = (0, i32::MAX);

#[derive(Clone, Copy)]
pub struct Zona { x: i32, y: i32, w: i32, h: i32, pub a: i32 }
impl Zona { pub fn centro(&self) -> (i32, i32) { (self.x + self.w / 2, self.y + self.h / 2) } pub fn tiene(&self, p: (i32, i32)) -> bool { (self.x..self.x + self.w).contains(&p.0) && (self.y..self.y + self.h).contains(&p.1) } }
pub struct Lienzo<'a> { pub v: &'a mut Ventana, pub zonas: &'a mut Vec<Zona>, pub raton: (i32, i32), pub w: i32, pub h: i32 }
impl Lienzo<'_> {
    pub fn zona(&mut self, x: i32, y: i32, w: i32, h: i32, a: i32) { self.zonas.push(Zona { x, y, w, h, a }); }
    pub fn encima(&self, x: i32, y: i32, w: i32, h: i32) -> bool { Zona { x, y, w, h, a: 0 }.tiene(self.raton) }
    pub fn cuadro(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) { self.v.cuadro((x, y, w, h), r, c, c, None, TODO); }
    pub fn marco(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, borde: u32) { self.v.cuadro((x, y, w, h), r, c, c, Some(borde), TODO); }
    pub fn tarjeta(&mut self, x: i32, y: i32, w: i32, h: i32, viva: Option<u32>) {
        self.cuadro(x + 1, y + 3, w, h, 12, mezcla(FONDO, 0x64748B, 40)); // la sombra
        self.marco(x, y, w, h, 12, 0xFFFFFF, viva.unwrap_or(RAYA));
    }
    pub fn centrado(&mut self, x: i32, y: i32, w: i32, t: &str, cuerpo: i32, c: u32, clase: i32) { let a = ancho_rotulo(t, cuerpo, clase); self.v.rotulo(x + (w - a) / 2, y, t, cuerpo, c, clase); }
    /// Un botón blanco con el texto y el borde de ese color; al pasar por encima se rellena.
    pub fn boton(&mut self, x: i32, y: i32, w: i32, h: i32, t: &str, cuerpo: i32, c: u32, a: i32) { let e = self.encima(x, y, w, h); self.boton_de((x, y, w, h), t, cuerpo, if e { c } else { 0xFFFFFF }, c, if e { 0xFFFFFF } else { c }, a); }
    /// Uno lleno: el principal.
    pub fn boton_lleno(&mut self, x: i32, y: i32, w: i32, h: i32, t: &str, cuerpo: i32, c: u32, a: i32) { let e = self.encima(x, y, w, h); let f = if e { mezcla(c, 0, 40) } else { c }; self.boton_de((x, y, w, h), t, cuerpo, f, f, 0xFFFFFF, a); }
    pub fn boton_de(&mut self, (x, y, w, h): (i32, i32, i32, i32), t: &str, cuerpo: i32, fondo: u32, borde: u32, letra: u32, a: i32) {
        self.marco(x, y, w, h, 9, fondo, borde);
        let mut c = cuerpo;
        while c > 10 && ancho_rotulo(t, c, 1) > w - 10 { c -= 1; }
        self.centrado(x, y + (h - c) / 2 - c / 12 - 1, w, t, c, letra, 1);
        if a >= 0 { self.zona(x, y, w, h, a); }
    }
    /// Parte un texto por los espacios para que quepa en ese ancho.
    pub fn renglones(&self, t: &str, cuerpo: i32, clase: i32, ancho: i32) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for trozo in t.split('\n') {
            let mut r = String::new();
            for p in trozo.split(' ') {
                let con = if r.is_empty() { p.to_string() } else { format!("{r} {p}") };
                if !r.is_empty() && ancho_rotulo(&con, cuerpo, clase) > ancho { v.push(core::mem::take(&mut r)); r = p.to_string(); } else { r = con; }
            }
            v.push(r);
        }
        v
    }
    /// Un párrafo; devuelve dónde se queda.
    pub fn parrafo(&mut self, x: i32, mut y: i32, w: i32, t: &str, cuerpo: i32, c: u32, clase: i32, en_medio: bool) -> i32 {
        for r in self.renglones(t, cuerpo, clase, w) { if en_medio { self.centrado(x, y, w, &r, cuerpo, c, clase); } else { self.v.rotulo(x, y, &r, cuerpo, c, clase); } y += cuerpo * 13 / 10; }
        y
    }
    pub fn estrella(&mut self, x: f32, y: f32, r: f32, llena: bool) {
        // cinco puntas: el seno y el coseno de 36 en 36 grados
        const P: [(f32, f32); 10] = [(0.0, -1.0), (0.2245, -0.309), (0.9511, -0.309), (0.3633, 0.118), (0.5878, 0.809), (0.0, 0.382), (-0.5878, 0.809), (-0.3633, 0.118), (-0.9511, -0.309), (-0.2245, -0.309)];
        let p: Vec<(f32, f32)> = P.iter().map(|q| (x + q.0 * r, y + q.1 * r)).collect();
        self.v.poligono(&p, if llena { ORO } else { 0xD8DFE9 });
    }
    pub fn altavoz(&mut self, x: i32, y: i32, si: bool, a: i32) {
        let c = if si { GRIS } else { 0xA8B3C2 };
        let (fx, fy) = (x as f32, y as f32);
        self.v.poligono(&[(fx + 3.0, fy + 9.0), (fx + 8.0, fy + 9.0), (fx + 14.0, fy + 4.0), (fx + 14.0, fy + 22.0), (fx + 8.0, fy + 17.0), (fx + 3.0, fy + 17.0)], c);
        if si { self.v.trazo((fx + 18.0, fy + 9.0), (fx + 18.0, fy + 17.0), 2.0, c); self.v.trazo((fx + 22.0, fy + 6.0), (fx + 22.0, fy + 20.0), 2.0, c); } else { self.v.trazo((fx + 18.0, fy + 9.0), (fx + 25.0, fy + 17.0), 2.0, ROJO); self.v.trazo((fx + 25.0, fy + 9.0), (fx + 18.0, fy + 17.0), 2.0, ROJO); }
        self.zona(x, y, 28, 26, a);
    }
    /// El dibujo de una actividad: un cuadro de su color con unas letras o una figura.
    pub fn dibujito(&mut self, id: &str, x: i32, y: i32, c: u32) {
        self.v.cuadro((x, y, 62, 62), 14, c, mezcla(c, 0xFFFFFF, 60), None, TODO);
        let b = 0xFFFFFF;
        let (fx, fy) = (x as f32, y as f32);
        let t = match id {
            "mat.calculo" => "+ −", "mat.tablas" => "7×8", "mat.problemas" => "¿?", "mat.medidas" => "cm", "mat.fracciones" => "¾", "mat.divisores" => "2·3", "mat.porcentajes" => "%", "mat.potencias" => "x²", "mat.ecuaciones" => "x=",
            "ing.palabras" => "Aa", "ing.escribe" => "abc", "ing.numeros" => "ten", "ing.gramatica" => "is", "ing.verbos" => "-ed", "ing.falsos" => "≠",
            "len.ortografia" => "b/v", "len.tildes" => "á é", "len.silabas" => "sí-la", "len.vocabulario" => "↔", "len.confusas" => "ha/a", "len.verbos" => "-ar", "len.clases" => "el", "len.sujeto" => "S|P",
            "geo.continentes" => "7", "inf.archivos" => ".txt", "inf.teclado" => "Ctrl", "inf.programas" => "{ }", "inf.binario" => "101", "jue.palabra" => "?_?", "jue.cifras" => "×3+", "jue.sopa" => "ABC", _ => "",
        };
        if !t.is_empty() { let mut k = 30; while k > 12 && ancho_rotulo(t, k, 1) > 52 { k -= 1; } self.centrado(x, y + 31 - k * 6 / 10, 62, t, k, b, 1); return; }
        match id {
            "mat.reloj" | "jue.rapido" => { self.v.bola(fx + 31.0, fy + 31.0, 21.0, b); self.v.trazo((fx + 31.0, fy + 31.0), (fx + 31.0, fy + 17.0), 3.0, c); self.v.trazo((fx + 31.0, fy + 31.0), (fx + 41.0, fy + 36.0), 3.0, c); }
            "mat.geometria" => { self.v.poligono(&[(fx + 12.0, fy + 48.0), (fx + 31.0, fy + 13.0), (fx + 50.0, fy + 48.0)], b); }
            "geo.banderas" => { self.v.trazo((fx + 16.0, fy + 12.0), (fx + 16.0, fy + 51.0), 3.0, b); self.v.poligono(&[(fx + 18.0, fy + 13.0), (fx + 49.0, fy + 13.0), (fx + 42.0, fy + 23.0), (fx + 49.0, fy + 33.0), (fx + 18.0, fy + 33.0)], b); }
            "geo.rios" => { for k in 0..2 { let d = k as f32 * 14.0; for (p, q) in [((12.0, 24.0), (22.0, 18.0)), ((22.0, 18.0), (32.0, 26.0)), ((32.0, 26.0), (42.0, 20.0)), ((42.0, 20.0), (50.0, 25.0))] { self.v.trazo((fx + p.0, fy + p.1 + d), (fx + q.0, fy + q.1 + d), 4.0, b); } } }
            "geo.mapa" | "geo.mapaesp" | "geo.espana" | "geo.capitales" => { self.v.bola(fx + 31.0, fy + 25.0, 13.0, b); self.v.poligono(&[(fx + 20.0, fy + 32.0), (fx + 42.0, fy + 32.0), (fx + 31.0, fy + 51.0)], b); self.v.bola(fx + 31.0, fy + 25.0, 5.0, c); }
            "geo.mundo" | "jue.explorador" => { self.v.bola(fx + 31.0, fy + 31.0, 21.0, b); for d in [-10.0, 0.0, 10.0] { self.v.trazo((fx + 14.0, fy + 31.0 + d), (fx + 48.0, fy + 31.0 + d), 1.6, c); } self.v.trazo((fx + 31.0, fy + 11.0), (fx + 31.0, fy + 51.0), 1.6, c); }
            "inf.partes" | "jue.mecano" => { self.cuadro(x + 12, y + 14, 38, 26, 4, b); self.cuadro(x + 16, y + 18, 30, 18, 2, c); self.cuadro(x + 9, y + 43, 44, 6, 3, b); }
            "inf.seguridad" => { self.v.trazo((fx + 23.0, fy + 28.0), (fx + 23.0, fy + 20.0), 4.0, b); self.v.trazo((fx + 23.0, fy + 20.0), (fx + 31.0, fy + 14.0), 4.0, b); self.v.trazo((fx + 31.0, fy + 14.0), (fx + 39.0, fy + 20.0), 4.0, b); self.v.trazo((fx + 39.0, fy + 20.0), (fx + 39.0, fy + 28.0), 4.0, b); self.cuadro(x + 16, y + 27, 30, 22, 4, b); self.v.bola(fx + 31.0, fy + 37.0, 3.5, c); }
            "jue.robot" => { self.cuadro(x + 14, y + 20, 34, 28, 6, b); self.v.trazo((fx + 31.0, fy + 20.0), (fx + 31.0, fy + 12.0), 3.0, b); self.v.bola(fx + 31.0, fy + 11.0, 3.0, b); self.v.bola(fx + 24.0, fy + 31.0, 4.0, c); self.v.bola(fx + 38.0, fy + 31.0, 4.0, c); self.v.trazo((fx + 24.0, fy + 41.0), (fx + 38.0, fy + 41.0), 2.6, c); }
            "jue.parejas" => { self.cuadro(x + 11, y + 14, 24, 32, 4, mezcla(c, 0xFFFFFF, 150)); self.cuadro(x + 27, y + 18, 24, 32, 4, b); }
            _ => { for (i, a) in [38, 38, 26].iter().enumerate() { self.cuadro(x + 12, y + 17 + i as i32 * 11, *a, 5, 2, b); } }
        }
    }
}
