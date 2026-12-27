//! El gestor de ventanas en Rust y el de C reciben las mismas órdenes, y tienen que dar la misma imagen, punto por punto,
//! y mandar los mismos eventos. Quedan fuera las diferencias buscadas: los escritorios, Win+D y los defectos corregidos.
use ru_ventanas::*;
use std::ffi::{c_char, c_int, CString};

#[link(name = "wm_c", kind = "static")]
unsafe extern "C" {
    safe fn c_inicio(an: c_int, al: c_int);
    fn c_abre(p: c_int, x: c_int, y: c_int, w: c_int, h: c_int, f: u32, t: *const c_char, color: u32) -> c_int;
    safe fn c_cierra(p: c_int, id: c_int);
    safe fn c_mide(p: c_int, id: c_int, w: c_int, h: c_int, color: u32) -> c_int;
    safe fn c_orden(p: c_int, id: c_int, op: c_int, a: i64, b: i64) -> c_int;
    safe fn c_raton(x: c_int, y: c_int, b: c_int, r: c_int);
    safe fn c_tecla(u: c_int, d: c_int);
    safe fn c_tema(sc: c_int, arriba: c_int);
    safe fn c_colores(t: &Tema);
    safe fn c_tiempo(ms: u64);
    safe fn c_imagen() -> *const u32;
    fn c_evento(d: *mut c_int, e: *mut Evento) -> c_int;
    fn c_info(id: c_int, o: *mut Info) -> c_int;
}

#[derive(Default)]
struct Falso { ev: Vec<(i32, Evento)>, ms: u64 }
impl Medio for Falso {
    type Duenio = i32;
    type Lienzo = Vec<u32>;
    fn evento(&mut self, a: i32, e: &Evento) { self.ev.push((a, *e)) }
    fn ahora(&self) -> u64 { self.ms }
    fn luces(&mut self, _: u8) {}
    fn letra(&mut self, t: u8, _: u32) -> u32 { if (4..30).contains(&t) { t as u32 + 93 } else { 0 } }
    fn fila(&self, l: &Vec<u32>, d: usize, a: &mut [u32]) { a.copy_from_slice(&l[d..d + a.len()]) }
    fn punto(&self, l: &Vec<u32>, i: usize) -> u32 { l[i] }
    fn termina(&mut self, _: i32, _: i32) {}
}

struct Azar(u64);
impl Azar {
    fn n(&mut self, m: u64) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % m) as i32
    }
}
fn relleno(w: i32, h: i32, c: u32) -> Vec<u32> { (0..(w * h) as u32).map(|i| c.wrapping_add(i * 7)).collect() }

fn prueba(semilla: u64, an: i32, al: i32) {
    let mut r = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut g = Gestor::nuevo(Falso::default());
    c_inicio(an, al);
    c_colores(g.tema());
    g.pantalla(an, al);
    let mut duenio = [0i32; 64];
    let abre = |g: &mut Gestor<Falso>, duenio: &mut [i32; 64], p: i32, x: i32, y: i32, w: i32, h: i32, f: u32, color: u32| {
        let t = CString::new(format!("Ventana ñ{w} de {p}")).unwrap();
        // SEGURIDAD: la cadena termina en cero y vive durante la llamada.
        let id = unsafe { c_abre(p, x, y, w, h, f, t.as_ptr(), color) };
        let ped = Pedido { x, y, an: w, al: h, flags: f, titulo: 0 };
        let i = g.hueco().unwrap();
        assert_eq!(id, i as i32 + 1);
        let (cw, ch) = g.medida(&ped);
        g.abre(i, &ped, t.as_bytes(), relleno(cw, ch, color), p, p);
        duenio[i] = p;
    };
    abre(&mut g, &mut duenio, 1, 0, 0, an, al, F_FONDO, 0x102030);
    abre(&mut g, &mut duenio, 1, 0, al - 36, an, 36, F_PANEL, 0x405060);
    let mut px = vec![0u32; (an * al) as usize];
    for paso in 0..500 {
        let id = r.n(12) + 1;
        let i = id as usize - 1;
        let hay = duenio[i] != 0;
        let que = r.n(20);
        match que {
            0 | 1 => if g.hueco().is_some_and(|h| h < 12) {
                let f = [3, 3, 3, 1, 1, 16, 16 | 64, 0][r.n(8) as usize];
                let (x, y) = if r.n(3) == 0 { (-1, -1) } else { (r.n(an as u64), r.n(al as u64)) };
                let (w, h, p, c) = (r.n(900) + 100, r.n(700) + 40, r.n(5) + 2, r.n(1 << 24) as u32);
                abre(&mut g, &mut duenio, p, x, y, w, h, f, c);
            },
            2 => if id > 2 && hay {
                c_cierra(duenio[i], id);
                g.cierra(i);
                duenio[i] = 0;
            },
            3 => if id > 2 && hay {
                let (w, h, c) = (r.n(900) + 100, r.n(700) + 40, r.n(1 << 24) as u32);
                c_mide(duenio[i], id, w, h, c);
                let (w, h) = g.tope(i, w, h);
                g.cambia_lienzo(i, w, h, relleno(w, h, c));
            },
            4 | 5 => if id > 2 && hay {
                let (o, a, b) = ([1, 2, 3, 4, 5, 7, 8, 9, 99][r.n(9) as usize], r.n(700) as i64 - 50, r.n(500) as i64);
                let a = if matches!(o, 7 | 8 | 9) { a & 1 } else { a };
                assert_eq!(c_orden(duenio[i], id, o, a, b), g.orden_de(id, o, a, b, duenio[i]));
            },
            6 | 7 => {
                let t = [0xE0, 0xE1, 0xE2, 0xE6, 0xE3, 0x04, 0x08, 0x0F, 0x2B, 0x53, 0x39, 0x59, 0x5D, 0x62, 0x63, 0x3D, 0x1A, 0x29, 0x46, 0x28][r.n(20) as usize];
                let d = r.n(2);
                c_tecla(t, d);
                g.tecla(t as u8, d != 0);
            }
            8 => {
                let (s, a) = (r.n(3), r.n(2));
                c_tema(s, a);
                let t = Tema { title_sc: s as u32, panel_top: a as u32, ..*g.tema() };
                g.pon_tema(&t);
            }
            _ => {
                let (x, y, w) = (r.n(an as u64 + 40) - 20, r.n(al as u64 + 40) - 20, (r.n(9) == 0) as i32);
                let b = [0, 0, 1, 1, 1, 4][r.n(6) as usize];
                c_raton(x, y, b, w);
                g.raton(x, y, b as u32, w);
            }
        }
        let ms = r.n(120) as u64;
        c_tiempo(ms);
        g.m.ms += ms;
        g.pulso();
        // los mismos eventos, en el mismo orden
        for (k, (d, e)) in g.m.ev.drain(..).enumerate() {
            let (mut cd, mut ce) = (0, Evento::default());
            // SEGURIDAD: escribe un entero y un evento, y los dos lo son.
            assert_eq!(unsafe { c_evento(&mut cd, &mut ce) }, 1, "semilla {semilla} paso {paso} orden {que}: en C falta {d} {e:?}");
            assert_eq!((cd, ce), (d, e), "semilla {semilla} paso {paso} orden {que}: evento {k}");
        }
        let (mut cd, mut ce) = (0, Evento::default());
        // SEGURIDAD: como arriba.
        assert_eq!(unsafe { c_evento(&mut cd, &mut ce) }, 0, "semilla {semilla} paso {paso} orden {que}: en Rust falta {cd} {ce:?}");
        for id in 1..=12 {
            let mut c = Info { id: 0, x: 0, y: 0, an: 0, al: 0, flags: 0, estado: 0, lienzo: 0, titulo: [0; 64], pid: 0 };
            // SEGURIDAD: escribe una ficha en una ficha.
            let hay = unsafe { c_info(id, &mut c) } == 0;
            let o = g.info(id);
            assert_eq!(hay, o.is_some());
            if let Some(o) = o {
                let f = |i: &Info| (i.x, i.y, i.an, i.al, i.flags, i.estado & 0x107, i.titulo, i.pid);
                assert_eq!(f(&c), f(&o), "semilla {semilla} paso {paso} orden {que}: ventana {id}");
            }
        }
        g.ensucia_todo();
        g.compon(&mut px);
        // SEGURIDAD: la imagen del C mide lo mismo que la pantalla.
        let c = unsafe { std::slice::from_raw_parts(c_imagen(), px.len()) };
        if c != px {
            let k = c.iter().zip(&px).position(|(a, b)| a != b).unwrap() as i32;
            panic!("semilla {semilla} paso {paso} orden {que}: imagen distinta en {},{}", k % an, k / an);
        }
    }
}

#[test]
fn igual_que_en_c() {
    // `RU_PARTE=k/n`: solo una de cada n (prueba.sh lanza las n partes a la vez; el gestor en C tiene un solo estado por proceso)
    let parte = std::env::var("RU_PARTE").unwrap_or("0/1".into());
    let (k, n) = parte.split_once('/').map(|(k, n)| (k.parse::<u64>().unwrap(), n.parse::<u64>().unwrap())).unwrap();
    for s in (1..=60).filter(|s| *s as u64 % n == k) {
        prueba(s, 1366, 768);
    }
    for s in (1..=20).filter(|s| *s as u64 % n == k) {
        prueba(s, 1024, 600); // netbook: ventanas reducidas
    }
}
