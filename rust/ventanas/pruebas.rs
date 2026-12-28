use super::*;

#[derive(Default)]
pub struct Falso {
    ev: Vec<(i32, Evento)>,
    ms: u64,
    muertos: Vec<i32>,
}
impl Medio for Falso {
    type Duenio = i32;
    type Lienzo = Vec<u32>;
    fn evento(&mut self, a: i32, e: &Evento) { self.ev.push((a, *e)) }
    fn ahora(&self) -> u64 { self.ms }
    fn luces(&mut self, _: u8) {}
    fn letra(&mut self, t: u8, _: u32) -> u32 { if (4..30).contains(&t) { t as u32 + 93 } else { 0 } }
    fn fila(&self, l: &Vec<u32>, d: usize, a: &mut [u32]) { a.copy_from_slice(&l[d..d + a.len()]) }
    fn punto(&self, l: &Vec<u32>, i: usize) -> u32 { l[i] }
    fn termina(&mut self, _: i32, pid: i32) { self.muertos.push(pid) }
}
type G = Gestor<Falso>;
const AN: i32 = 1366;
const AL: i32 = 768;

fn pedido(x: i32, y: i32, an: i32, al: i32, flags: u32) -> Pedido { Pedido { x, y, an, al, flags, titulo: 0 } }
fn abre(g: &mut G, p: Pedido, pid: i32) -> i32 {
    let i = g.hueco().unwrap();
    let (w, h) = g.medida(&p);
    g.abre(i, &p, format!("Ventana {pid}").as_bytes(), vec![0x10101 * pid as u32; (w * h) as usize], pid * 10, pid);
    i as i32 + 1
}
/// Con fondo y barra, como el sistema de verdad.
fn nuevo() -> G {
    let mut g = Gestor::nuevo(Falso::default());
    g.pantalla(AN, AL);
    assert_eq!(abre(&mut g, pedido(0, 0, AN, AL, F_FONDO), 1), 1);
    assert_eq!(abre(&mut g, pedido(0, AL - 36, AN, 36, F_PANEL), 1), 2);
    g
}
const N: u32 = F_MARCO | F_MEDIBLE;
fn pulsa(g: &mut G, teclas: &[u8]) {
    teclas.iter().for_each(|t| g.tecla(*t, true));
    teclas.iter().rev().for_each(|t| g.tecla(*t, false));
}
fn clic(g: &mut G, x: i32, y: i32, b: u32) {
    g.raton(x, y, 0, 0);
    g.raton(x, y, b, 0);
    g.raton(x, y, 0, 0);
}
fn foco(g: &G) -> i32 { g.lista().find(|v| v.estado & CON_FOCO != 0).map_or(0, |v| v.id as i32) }
fn visibles(g: &G) -> Vec<u32> { g.lista().filter(|v| v.estado & (MIN | EN_OTRO) == 0).map(|v| v.id).collect() }
fn estado(g: &G, id: i32) -> u32 { g.info(id).unwrap().estado }
const CTRL: u8 = 0xE0;
const MAYUS: u8 = 0xE1;
const ALT: u8 = 0xE2;
const DERECHA: u8 = 0x4F;
const IZQUIERDA: u8 = 0x50;

#[test]
fn foco_y_orden() {
    let mut g = nuevo();
    let a = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    let b = abre(&mut g, pedido(300, 200, 400, 300, N), 6);
    assert_eq!(foco(&g), b);
    g.m.ev.clear();
    clic(&mut g, 150, 150, 1);
    assert_eq!(foco(&g), a);
    let tipos: Vec<_> = g.m.ev.iter().filter(|e| e.0 >= 50 && e.1.tipo != E_MUEVE).map(|e| (e.0, e.1.tipo)).collect();
    assert_eq!(tipos, [(50, E_ENTRA), (60, E_SINFOCO), (50, E_FOCO), (50, E_BAJA), (50, E_SUBE)]);
    // las coordenadas llegan contadas desde la ventana
    assert!(g.m.ev.iter().any(|e| e.1.tipo == E_BAJA && (e.1.x, e.1.y, e.1.boton) == (50, 50, 1)));
    pulsa(&mut g, &[ALT, 0x2B]);
    assert_eq!(foco(&g), b);
    g.cierra(b as usize - 1);
    assert_eq!(foco(&g), a);
}

#[test]
fn cuatro_escritorios() {
    let mut g = nuevo();
    let a = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    pulsa(&mut g, &[CTRL, ALT, DERECHA]);
    assert_eq!((g.activo, foco(&g), visibles(&g).len()), (1, 0, 0));
    assert!(estado(&g, a) & EN_OTRO != 0);
    let b = abre(&mut g, pedido(200, 100, 400, 300, N), 6);
    assert_eq!(visibles(&g), [b as u32]);
    assert_eq!(estado(&g, b) >> BIT_ESCRITORIO, 1);
    // la tecla no llega al programa, y al volver cada una recupera el foco
    g.m.ev.clear();
    g.tecla(CTRL, true);
    g.tecla(ALT, true);
    g.tecla(IZQUIERDA, true);
    assert!(!g.m.ev.iter().any(|e| e.1.tipo == E_TECLA && e.1.tecla == IZQUIERDA as u32));
    // mantenerla pulsada no recorre los escritorios
    g.m.ms += 3000;
    g.pulso();
    assert_eq!(g.activo, 0);
    g.tecla(IZQUIERDA, false);
    g.tecla(ALT, false);
    g.tecla(CTRL, false);
    assert_eq!(foco(&g), a);
    // después del último viene el primero, y con número se va directo
    pulsa(&mut g, &[CTRL, ALT, IZQUIERDA]);
    assert_eq!(g.activo, 3);
    pulsa(&mut g, &[CTRL, ALT, 0x1F]);
    assert_eq!((g.activo, foco(&g)), (1, b));
    // con Mayús se lleva la ventana
    pulsa(&mut g, &[CTRL, ALT, MAYUS, DERECHA]);
    assert_eq!((g.activo, foco(&g), estado(&g, b) >> BIT_ESCRITORIO), (2, b, 2));
    // activar una ventana de otro escritorio lleva hasta ella
    assert_eq!(g.orden_de(a, 1, 0, 0, 1), 0);
    assert_eq!((g.activo, foco(&g)), (0, a));
}

#[test]
fn mandar_y_fijar() {
    let mut g = nuevo();
    let a = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    let b = abre(&mut g, pedido(200, 100, 400, 300, N), 6);
    assert_eq!(g.orden_de(b, 11, 2, 0, 1), 0);
    assert_eq!((g.activo, foco(&g), visibles(&g)), (0, a, vec![a as u32]));
    g.orden_de(a, 12, 1, 0, 1);
    for e in 0..4 {
        assert_eq!(g.orden_de(2, 10, e, 0, 1), e as i32);
        assert!(visibles(&g).contains(&(a as u32)), "la fija se ve en el {e}");
    }
    g.orden_de(a, 12, 0, 0, 1);
    assert_eq!(estado(&g, a) >> BIT_ESCRITORIO & 3, 3);
    assert_eq!(g.orden_de(2, 10, 4, 0, 1), NO_VALE);
    assert_eq!(g.orden_de(2, 10, i64::MAX, 0, 1), NO_VALE);
    assert_eq!(g.orden_de(2, 11, 1, 0, 1), NO_VALE); // la barra no se manda a ninguno
    assert_eq!(g.orden_de(2, 10, -1, 0, 1), 3);
}

#[test]
fn llevar_arrastrando() {
    let mut g = nuevo();
    let a = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    g.raton(200, 85, 0, 0);
    g.raton(200, 85, 1, 0);
    pulsa(&mut g, &[CTRL, ALT, DERECHA]);
    g.raton(260, 125, 1, 0);
    g.raton(260, 125, 0, 0);
    let i = g.info(a).unwrap();
    assert_eq!((g.activo, foco(&g), i.x, i.y, i.estado >> BIT_ESCRITORIO), (1, a, 160, 140, 1));
}

#[test]
fn los_menus_van_con_su_programa() {
    let mut g = nuevo();
    let a = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    pulsa(&mut g, &[CTRL, ALT, DERECHA]);
    // un menú de un programa que está en otro escritorio no aparece aquí ni quita el foco
    let m = abre(&mut g, pedido(10, 10, 80, 80, F_EMERGENTE), 5);
    assert!(!g.visible(m as usize - 1) && g.foco.is_none());
    // los avisos del propio escritorio, sí
    let w = abre(&mut g, pedido(300, 300, 300, 100, F_MARCO), 1);
    pulsa(&mut g, &[CTRL, ALT, DERECHA]);
    assert!(g.visible(w as usize - 1));
    g.orden_de(a, 1, 0, 0, 1);
    assert!(g.visible(m as usize - 1));
}

#[test]
fn bloqueada() {
    let mut g = nuevo();
    let a = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    let l = abre(&mut g, pedido(0, 0, AN, AL, F_BLOQUEO), 1);
    pulsa(&mut g, &[CTRL, ALT, DERECHA]);
    assert_eq!((g.activo, g.orden_de(2, 10, 1, 0, 1)), (0, SIN_PERMISO));
    assert_eq!(g.orden_de(l, 2, 0, 0, 5), SIN_PERMISO);
    g.m.ev.clear();
    clic(&mut g, 150, 150, 1);
    pulsa(&mut g, &[0x04]);
    assert!(g.m.ev.iter().all(|e| e.0 == 10), "nada llega a los programas");
    assert_eq!(foco(&g), 0);
    g.cierra(l as usize - 1);
    assert_eq!(foco(&g), a);
}

#[test]
fn medir_maximizar_y_completa() {
    let mut g = nuevo();
    let a = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    let f = abre(&mut g, pedido(600, 100, 200, 100, F_MARCO), 6);
    let ultima = |g: &G| g.m.ev.iter().rev().find(|e| e.1.tipo == E_MEDIDA).map(|e| (e.1.x, e.1.y));
    // tirar de la esquina de abajo a la derecha
    g.raton(500, 400, 0, 0);
    assert_eq!(g.puntero().2, 3);
    g.raton(500, 400, 1, 0);
    g.raton(600, 450, 1, 0);
    g.raton(600, 450, 0, 0);
    assert_eq!(ultima(&g), Some((500, 350)));
    g.cambia_lienzo(a as usize - 1, 500, 350, vec![0; 500 * 350]);
    g.orden_de(a, 4, 0, 0, 5);
    assert_eq!(ultima(&g), Some((AN - 2, AL - 36 - 27)));
    g.orden_de(a, 4, 0, 0, 5);
    assert_eq!(ultima(&g), Some((500, 350)));
    g.orden_de(a, 9, 1, 0, 5);
    assert_eq!(ultima(&g), Some((AN, AL)));
    assert_eq!(g.capa(a as usize - 1), 2, "con el foco tapa la barra");
    g.orden_de(f, 1, 0, 0, 5);
    assert_eq!(g.capa(a as usize - 1), 1, "sin el foco, no");
    g.orden_de(a, 1, 0, 0, 5);
    assert!(g.lista().any(|v| v.id == a as u32), "a pantalla completa también está en la lista");
    g.orden_de(a, 9, 0, 0, 5);
    // la de tamaño fijo se amplía sin deformarse
    g.orden_de(f, 4, 0, 0, 5);
    let v = g.v[f as usize - 1].as_ref().unwrap();
    assert_eq!((v.an, v.al), (AN - 2, (AN - 2) / 2));
}

#[test]
fn no_responde() {
    let mut g = nuevo();
    g.m.ms = 5000;
    abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    clic(&mut g, 490, 85, 1);
    assert_eq!(g.m.ev.iter().filter(|e| e.1.tipo == E_CERRAR).count(), 1);
    g.m.ms += 2000;
    clic(&mut g, 490, 85, 1);
    assert!(g.m.muertos.is_empty());
    g.m.ms += 3500;
    clic(&mut g, 490, 85, 1);
    assert_eq!(g.m.muertos, [5]);
}

#[test]
fn menu_del_titulo() {
    let mut g = nuevo();
    let a = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    clic(&mut g, 200, 85, 2);
    let e = g.m.ev.iter().find(|e| e.1.tipo == E_TECLA).unwrap();
    assert_eq!((e.0, e.1.ventana, e.1.tecla, e.1.letra, e.1.x, e.1.y), (10, 2, 0x104, a as u32, 200, 85));
}

#[test]
fn win_d_vuelve_a_la_de_antes() {
    let mut g = nuevo();
    abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    let b = abre(&mut g, pedido(200, 100, 400, 300, N), 6);
    pulsa(&mut g, &[0xE3, 0x07]);
    assert!(visibles(&g).is_empty());
    pulsa(&mut g, &[0xE3, 0x07]);
    assert_eq!((visibles(&g).len(), foco(&g)), (2, b));
}

/// Números al azar, siempre los mismos para la misma semilla.
struct Azar(u64);
impl Azar {
    fn n(&mut self, m: u64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % m) as i64
    }
    /// Casi siempre un número normal; a veces, un disparate como los que podría mandar un programa roto.
    fn raro(&mut self, m: u64) -> i32 {
        match self.n(12) {
            0 => i32::MAX,
            1 => i32::MIN,
            2 => -(self.n(m) as i32),
            _ => self.n(m) as i32,
        }
    }
}

/// Miles de órdenes al azar: nada se desborda, la lista queda bien y lo dibujado a trozos es igual que dibujarlo entero.
#[test]
fn al_azar() {
    for semilla in 1..=40u64 {
        let mut r = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut g = nuevo();
        let mut px = vec![0u32; (AN * AL) as usize];
        for paso in 0..400 {
            g.m.ms += r.n(200) as u64;
            let id = r.n(12) as i32;
            let que = r.n(16);
            if std::env::var("TODO").is_ok() { eprintln!("{paso}: {que} {id}") }
            match que {
                0 | 1 => {
                    let f = [N, N, N, F_MARCO, F_MARCO, F_EMERGENTE, F_EMERGENTE | F_SINFOCO, 0][r.n(8) as usize];
                    if g.hueco().is_some_and(|h| h < 12) {
                        let p = pedido(r.raro(1400), r.raro(800), r.raro(900).max(1), r.raro(700).max(1), f);
                        let pid = r.n(5) as i32 + 1;
                        abre(&mut g, p, pid);
                    }
                }
                2 => if id > 2 && g.info(id).is_some() { g.cierra(id as usize - 1); },
                3 => if g.info(id).is_some() { let z = [r.raro(900), r.raro(700), r.raro(900), r.raro(700)]; g.presenta(id as usize - 1, z[0], z[1], z[2], z[3]) },
                4 | 5 => { let (o, a, b) = (r.n(14) as i32, r.raro(1500) as i64, r.raro(800) as i64); g.orden_de(id, o, a, b, 1); }
                6 => { let (a, b) = (r.n(13) as i64, r.n(6) - 1); g.orden_de(id, if a < 9 { 11 } else { 10 }, b, a & 1, 1); }
                7 => if id > 2 && g.info(id).is_some() {
                    let (w, h) = (r.n(900) as i32 + 1, r.n(700) as i32 + 1);
                    g.cambia_lienzo(id as usize - 1, w, h, vec![0x123456; (w * h) as usize]);
                },
                8 => { let t = [CTRL, ALT, MAYUS, DERECHA, IZQUIERDA, 0x1E, 0x21, 0x2B, 0x07, 0xE3, 0x53, 0x5A, 0x3D, 0x1A][r.n(14) as usize]; g.tecla(t, r.n(2) == 0); }
                9 => { let mut t = *g.tema(); t.title_sc = r.n(4) as u32; t.panel_top = r.n(2) as u32; t.acc = r.n(1 << 24) as u32; g.pon_tema(&t); }
                _ => { let (x, y, b, w) = (r.raro(1400), r.raro(800), [0, 0, 1, 1, 2, 4][r.n(6) as usize], (r.n(9) == 0) as i32); g.raton(x, y, b, w); }
            }
            g.pulso();
            assert!(g.orden().count() == g.v.iter().flatten().count(), "cada ventana, una vez en la lista");
            let capas: Vec<_> = g.orden().map(|i| g.capa(i)).collect();
            assert!(capas.is_sorted(), "capas en orden: {capas:?}");
            g.compon(&mut px);
            if paso % 20 == 0 || std::env::var("TODO").is_ok() {
                let mut entera = vec![0u32; px.len()];
                g.ensucia_todo();
                g.compon(&mut entera);
                if px != entera {
                    let z = px.iter().zip(&entera).enumerate().filter(|(_, (a, b))| a != b).fold(Zona::NADA, |z, (i, _)| z.junta(&Zona::de(i as i32 % AN, i as i32 / AN, 1, 1)));
                    eprintln!("distinto en {z:?}; puntero en {:?}", g.puntero());
                    for i in g.orden() { eprintln!("  {} capa {} {:?} estado {:x}", i + 1, g.capa(i), g.fuera(i), g.ficha(i).unwrap().estado) }
                }
                assert!(px == entera, "semilla {semilla}, paso {paso}: dibujar solo lo cambiado no da lo mismo");
            }
        }
    }
}

#[test]
fn capturas_a_la_barra() {
    // Impr Pant, Win+Mayús+3 y Win+Mayús+4 van a la barra (el escritorio hace la captura), no a la ventana activa
    let mut g = nuevo();
    abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    pulsa(&mut g, &[0x46]);
    pulsa(&mut g, &[0xE3, MAYUS, 0x20]);
    pulsa(&mut g, &[MAYUS, 0xE3, 0x21]);
    pulsa(&mut g, &[MAYUS, 0x20]); // sin Win es un 3 normal
    let a_barra: Vec<u32> = g.m.ev.iter().filter(|e| e.1.tipo == E_TECLA && e.1.ventana == 2).map(|e| e.1.tecla).collect();
    assert_eq!(a_barra, [0x46, 0x105, 0x106]);
    assert!(g.m.ev.iter().any(|e| e.1.tipo == E_TECLA && e.1.ventana != 2 && e.1.tecla == 0x20));
}

#[test]
fn ventanas_de_dentro() {
    // un marco de una app web: no se ve, no coge el foco, y la de fuera recoge su imagen y le pasa los sucesos
    let mut g = nuevo();
    let m = abre(&mut g, pedido(100, 100, 400, 300, N), 5);
    let otra = abre(&mut g, pedido(500, 100, 200, 200, N), 6);
    let (antes, foco) = (g.lista().count(), g.foco);
    g.m.ev.clear();
    let d = abre(&mut g, pedido(m, 0, 300, 2000, F_DENTRO), 7);
    assert_eq!((g.lista().count(), g.foco), (antes, foco));
    assert!(g.m.ev.is_empty(), "nadie se entera de que se abre");
    let recados = |g: &mut G| -> Vec<(i32, i32, u32)> { let v = g.m.ev.iter().filter(|e| e.1.tipo == E_DENTRO).map(|e| (e.0, e.1.x, e.1.tecla)).collect(); g.m.ev.clear(); v };
    // dibuja: un solo aviso hasta que recogen la imagen, que puede ser más alta que la pantalla
    g.presenta(d as usize - 1, 0, 0, 0, 0);
    g.presenta(d as usize - 1, 5, 5, 10, 10);
    assert_eq!(recados(&mut g), [(50, d, 0)]);
    assert!(g.imagen(d, 6).is_none() && g.imagen(m, 5).is_none());
    assert_eq!(g.imagen(d, 5).map(|(l, w, h)| (l.len(), w, h)), Some((600_000, 300, 2000)));
    g.presenta(d as usize - 1, 0, 0, 0, 0);
    assert_eq!(recados(&mut g), [(50, d, 0)]);
    // sucesos: la de fuera manda lo que quiera; la de dentro, solo recados, y nadie más
    let baja = Evento { x: 7, y: 9, ..Evento::de(E_BAJA) };
    assert_eq!(g.manda(d, &baja, 5), 0);
    let ultimo = g.m.ev.pop().unwrap();
    assert_eq!((ultimo.0, ultimo.1.tipo, ultimo.1.ventana, ultimo.1.x, ultimo.1.y), (70, E_BAJA, d as u32, 7, 9));
    assert_eq!((g.manda(d, &baja, 6), g.manda(m, &baja, 7), g.manda(otra, &Evento { tecla: 1, ..Evento::de(E_DENTRO) }, 7)), (SIN_PERMISO, SIN_PERMISO, SIN_PERMISO));
    assert_eq!(g.manda(m, &Evento { tecla: 1, letra: 33, x: 99, ..Evento::de(E_DENTRO) }, 7), 0);
    assert_eq!(recados(&mut g), [(50, d, 1)]);
    // dónde está: lo dice la de fuera, y solo ella
    assert_eq!((g.orden_de(d, 3, 20, 30, 5), g.orden_de(d, 3, 1, 1, 6), g.orden_de(d, 1, 0, 0, 7), g.orden_de(d, 9, 1, 0, 7)), (0, NO_VALE, NO_VALE, NO_VALE));
    let (f, i) = (g.info(m).unwrap(), g.info(d).unwrap());
    assert_eq!((i.x, i.y, i.an, i.al), (f.x + 20, f.y + 30, 300, 2000));
    // marcos dentro de marcos, hasta tres; y de quién son
    let d2 = abre(&mut g, pedido(d, 0, 50, 50, F_DENTRO), 8);
    let d3 = abre(&mut g, pedido(d2, 0, 50, 50, F_DENTRO), 9);
    assert!(g.vale_madre(m) && g.vale_madre(d) && g.vale_madre(d2) && !g.vale_madre(d3) && !g.vale_madre(60) && !g.vale_madre(0));
    assert_eq!((g.madre_de(9), g.madre_de(8), g.madre_de(7), g.madre_de(5)), (Some(8), Some(7), Some(5), None));
    // se cierra uno: se avisa a la de fuera. Se cierra la de fuera: hay que cerrar los de dentro
    g.m.ev.clear();
    g.cierra(d3 as usize - 1);
    // la siguiente estrena su número: el aviso dice de qué programa era
    let d4 = abre(&mut g, pedido(d2, 0, 50, 50, F_DENTRO), 10);
    assert_eq!((d4, g.m.ev.last().map(|e| (e.1.x, e.1.y, e.1.tecla))), (d3, Some((d3, 9, FIN))));
    g.presenta(d4 as usize - 1, 0, 0, 0, 0);
    assert_eq!(g.m.ev.last().map(|e| (e.1.x, e.1.y, e.1.tecla)), Some((d3, 10, 0)));
    assert_eq!(recados(&mut g), [(80, d3, FIN), (80, d4, 0)]);
    g.cierra(d4 as usize - 1);
    g.m.ev.clear();
    assert!(g.huerfana().is_none());
    g.cierra(m as usize - 1);
    assert_eq!(g.huerfana(), Some((d as usize - 1, 7)));
    g.cierra(d as usize - 1);
    assert_eq!(g.huerfana(), Some((d2 as usize - 1, 8)));
    // Win+D y el dibujo no se enteran de ellas
    let mut px = vec![0u32; (AN * AL) as usize];
    g.ensucia_todo();
    g.compon(&mut px);
}
