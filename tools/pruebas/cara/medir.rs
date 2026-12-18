//! Medir el reconocimiento (`rust/cara`) con fotos de verdad, que no están en el proyecto: hay que tener un conjunto hecho para investigar.
//!   medir ojos CARPETA           fotos .pgm con su .eye al lado (los ojos, apuntados a mano: BioID): si encuentra la cara y dónde
//!   medir parpadeo CARPETA [CADA]  de una de cada CADA fotos hace un rato de cámara, con un parpadeo pintado o sin él, y mira si lo ve
//! Cuánto distingue a unas personas de otras lo mide `quien.rs`. Se compila con tools/pruebas/cara/medir.sh. Solo cuenta: no guarda ni enseña ninguna foto.
#[path = "fotos.rs"]
mod fotos;
#[allow(dead_code)]
#[path = "../../../rust/cara/mentira.rs"]
mod mentira;
use fotos::{pgm, Cruda, H, W};
use mentira::Azar;
use ru_cara::{busca::{busca, Cara, Taller}, imagen::{mitad, Gris}, mirada::Mirada, trazos::sitio};
use std::path::Path;

fn con<T>(p: &[u8], f: impl FnOnce(Gris, Gris, &mut Taller) -> T) -> T {
    let (mut m, n) = (vec![0; W / 2 * H / 2], sitio(W / 2, H / 2));
    let g = Gris::nueva(p, W, H).unwrap();
    mitad(g, &mut m);
    f(g, Gris::nueva(&m, W / 2, H / 2).unwrap(), &mut Taller { nivel: &mut vec![0; m.len()], cuentas: &mut vec![0; n], trazos: &mut vec![0; n] })
}
fn caras(p: &[u8]) -> Vec<Cara> {
    let mut o = [Cara::NADA; 4];
    let n = con(p, |g, m, t| busca(g, m, t, &mut o));
    o[..n].to_vec()
}
/// El valor que deja por debajo a esa parte de todos.
fn parte(v: &mut [i32], q: f32) -> i32 { v.sort_unstable(); v.get(((v.len() as f32 - 1.0) * q) as usize).copied().unwrap_or(-1) }

fn ojos(c: &Path) {
    let (mut n, mut ninguna, mut bien, mut entre, mut error, mut t) = (0, 0, 0, 0, vec![], std::time::Duration::ZERO);
    for r in pgm(c) {
        let (Some(f), Some(o)) = (Cruda::lee(&r), fotos::ojos(&r)) else { continue };
        let k = f.llena();
        let (p, x, y) = f.encaja(k);
        let [ax, ay, bx, by] = [o[0] * k + x, o[1] * k + y, o[2] * k + x, o[3] * k + y];
        let d = (ax - bx).hypot(ay - by);
        // lo que peor queda de los dos, en partes de lo que hay de un ojo al otro
        let e = |c: &Cara| { let q = |p: (i32, i32)| (p.0 as f32 / 256.0, p.1 as f32 / 256.0); let (p, q) = (q(c.izq), q(c.der)); (p.0 - ax).hypot(p.1 - ay).max((q.0 - bx).hypot(q.1 - by)) / d };
        let antes = std::time::Instant::now();
        let v = caras(&p);
        t += antes.elapsed();
        n += 1;
        ninguna += v.is_empty() as u32;
        entre += v.iter().any(|c| e(c) < 0.15) as u32;
        if let Some(c) = v.first() { bien += (e(c) < 0.15) as u32; error.push((e(c) * 1000.0) as i32); }
    }
    println!("{n} fotos: la primera es la cara en {bien} ({:.1} %), está entre las que da en {entre}, y no ve ninguna en {ninguna}. {:.0} ms cada una", bien as f32 * 100.0 / n.max(1) as f32, t.as_secs_f32() * 1000.0 / n.max(1) as f32);
    println!("error de los ojos, en milésimas de su distancia: {} la mitad, {} nueve de cada diez", parte(&mut error, 0.5), parte(&mut error, 0.9));
}
/// Un punto entre puntos de una imagen del tamaño de la cámara.
fn entre(p: &[f32], x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, W as f32 - 2.0), y.clamp(0.0, H as f32 - 2.0));
    let (i, a, b) = (y as usize * W + x as usize, x.fract(), y.fract());
    (p[i] * (1.0 - a) + p[i + 1] * a) * (1.0 - b) + (p[i + W] * (1.0 - a) + p[i + W + 1] * a) * b
}
/// La foto con los párpados bajados, de 0 a 1: la piel de encima de cada ojo se estira hasta donde llega el párpado, y acaba en las pestañas.
fn cierra(p: &[f32], o: &[f32; 4], cuanto: f32) -> Vec<f32> {
    let mut q = p.to_vec();
    let (dx, dy) = (o[2] - o[0], o[3] - o[1]);
    let d = dx.hypot(dy);
    let r = (0.3 * d) as i32;
    for (ex, ey) in [(o[0], o[1]), (o[2], o[3])] {
        for (i, j) in (-r..=r).flat_map(|j| (-r..=r).map(move |i| (i, j))) {
            let (x, y) = (ex as i32 + i, ey as i32 + j);
            if !(0..W as i32).contains(&x) || !(0..H as i32).contains(&y) { continue; }
            let (a, b) = (x as f32 - ex, y as f32 - ey);
            let (u, v) = ((a * dx + b * dy) / (d * d), (b * dx - a * dy) / (d * d));
            let k = 1.0 - (u / 0.25).powi(2);
            let (piel, borde) = (-0.2 * k, (-0.14 + 0.23 * cuanto) * k);
            if k <= 0.0 || v < piel || v > borde { continue; }
            let de = piel + (v - piel) / (borde - piel).max(0.001) * 0.05 * k;
            let c = entre(p, ex + u * dx - de * dy, ey + u * dy + de * dx);
            q[y as usize * W + x as usize] = if borde - v < 0.035 { c * 0.55 } else { c };
        }
    }
    q
}
/// De cada foto, cuatro segundos de cámara: se mueve un poco y hay ruido. `viva`: parpadea una vez. `sacude`: lo que se mueve una foto en la
/// mano cuando la agitan, en partes de lo que hay de un ojo al otro. Devuelve si se ha visto parpadear.
fn rato(f: &[f32], o: &[f32; 4], viva: bool, sacude: f32, a: &mut Azar) -> bool {
    const RITMO: f32 = 12.0;
    let d = (o[2] - o[0]).hypot(o[3] - o[1]);
    let (mx, my) = ((o[0] + o[2]) / 2.0, (o[1] + o[3]) / 2.0);
    let ([p, q, r, s], tumba, desde) = ([0; 4].map(|_| a.de(0.0, 6.0)), a.de(0.0, 1.2), a.de(0.0, 1.0));
    let (mut m, mut visto) = (Mirada::default(), false);
    for i in 0..(RITMO * 4.0) as usize {
        let t = (i as f32 + desde) / RITMO;
        let cerrado = if !viva { 0.0 } else { let t = t - 2.0; (t / 0.08).min((0.36 - t) / 0.16).clamp(0.0, 1.0) };
        let foto = cierra(f, o, cerrado);
        // lo que se mueve mientras se hace la imagen (66 ms) sale movido
        let mut v = vec![0f32; W * H];
        for e in 0..8 {
            let t = t + e as f32 * 0.066 / 8.0;
            let mano = if (t * 1.1 + r).sin() > 0.3 { sacude * d } else { 0.0 };
            let (sx, sy) = ((t * 1.7 + p).sin() * 0.07 * d + (t * 25.0).sin() * mano, (t * 1.3 + q).sin() * 0.04 * d + (t * 21.0 + q).sin() * mano * tumba);
            let (esc, (sen, cos)) = (1.0 + (t * 0.9 + r).sin() * 0.02, ((t * 1.1 + s).sin() * 0.03).sin_cos());
            for (i, v) in v.iter_mut().enumerate() {
                let (x, y) = ((i % W) as f32 - mx - sx, (i / W) as f32 - my - sy);
                *v += entre(&foto, (x * cos + y * sen) / esc + mx, (y * cos - x * sen) / esc + my) / 8.0;
            }
        }
        let luz = 1.0 + (t * 2.1 + p).sin() * 0.05;
        let v: Vec<u8> = v.iter().map(|v| (v * luz + a.normal() * 3.0).clamp(0.0, 255.0) as u8).collect();
        let ms = 1000 + (t * 1000.0) as u64;
        con(&v, |g, h, t| m.mira(g, h, t, ms));
        visto |= m.parpadeo(ms);
    }
    visto
}
fn parpadeo(c: &Path, cada: usize) {
    let fotos: Vec<_> = pgm(c).into_iter().step_by(cada.max(1)).filter_map(|r| {
        let (f, o) = (Cruda::lee(&r)?, fotos::ojos(&r)?);
        let k = f.llena();
        let (p, x, y) = f.encaja(k);
        Some((p.iter().map(|v| *v as f32).collect::<Vec<_>>(), [o[0] * k + x, o[1] * k + y, o[2] * k + x, o[3] * k + y]))
    }).collect();
    std::thread::scope(|s| for (viva, sacude) in [(true, 0.0), (false, 0.0), (false, 0.04), (false, 0.08), (false, 0.15)] {
        let fotos = &fotos;
        s.spawn(move || {
            let n = fotos.iter().enumerate().filter(|(i, (p, o))| rato(p, o, viva, sacude, &mut Azar(*i as u64 + 3))).count();
            println!("{}: se ve parpadear en {n} de {}", if viva { "parpadea".into() } else { format!("una foto que se sacude {sacude}") }, fotos.len());
        });
    });
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match (a.first().map(|s| &s[..]), a.get(1)) {
        (Some("ojos"), Some(c)) => ojos(Path::new(c)),
        (Some("parpadeo"), Some(c)) => parpadeo(Path::new(c), a.get(2).map_or(20, |k| k.parse().unwrap())),
        _ => println!("medir ojos CARPETA | medir parpadeo CARPETA [CADA]"),
    }
}
