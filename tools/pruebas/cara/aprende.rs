//! Aprende a encontrar caras y sus ojos, y escribe lo aprendido (`rust/cara/modelo.bin`). Solo en el Mac; las fotos no están en el proyecto.
//!   aprende SALIDA HILOS CUANTAS CARPETA [DESDE HASTA] ...
//! Cada carpeta tiene fotos .pgm con sus ojos al lado (.eye). Con DESDE y HASTA, esas fotos de la carpeta se guardan para medir y no se
//! aprende de ellas. También ve caras dibujadas (rust/cara/mentira.rs), para que las pruebas del proyecto, que no llevan fotos, valgan.
#[allow(dead_code)]
#[path = "fotos.rs"]
mod fotos;
#[allow(dead_code)]
#[path = "../../../rust/cara/mentira.rs"]
mod mentira;
use fotos::{Cruda, H, W};
use mentira::{fotograma, persona, Azar, Toma};
use ru_cara::busca::*;
use ru_cara::imagen::{mitad, Gris};
use ru_cara::trazos::{por, sitio, RUMBOS};
use std::path::Path;

struct Foto { c: Cruda, o: [f32; 4] }
/// Una imagen como la de la cámara, y dónde están los ojos. `None`: no hay nadie.
struct Vista { p: Vec<u8>, o: Option<[f32; 4]> }

fn luz(p: &mut [f32], a: &mut Azar) {
    let (g, k, lado, alto, r) = (a.de(-0.6, 0.6).exp(), a.de(0.5, 1.1), a.de(-0.4, 0.4), a.de(-0.25, 0.25), a.de(0.0, 5.0));
    for (i, v) in p.iter_mut().enumerate() {
        let l = 1.0 + lado * ((i % W) as f32 / W as f32 - 0.5) * 2.0 + alto * ((i / W) as f32 / H as f32 - 0.5) * 2.0;
        *v = ((*v / 255.0).max(0.0).powf(g) * k * l * 255.0 + a.normal() * r).clamp(0.0, 255.0);
    }
}
/// La foto como si la persona se hubiera sentado de otra manera.
fn varia(f: &Foto, a: &mut Azar) -> Vista {
    let ([ax, ay, bx, by], espejo) = (f.o, a.n() & 1 == 1);
    let d0 = (bx - ax).hypot(by - ay);
    let (d, giro) = ((a.de(42f32.ln(), 135f32.ln())).exp(), a.de(-0.22, 0.22));
    let (mx, my) = (a.de(d, W as f32 - d), a.de(d * 0.9, (H as f32 - d * 1.6).max(d * 0.95)));
    let (k, (s, c)) = (d0 / d, giro.sin_cos());
    let (px, py) = ((ax + bx) / 2.0, (ay + by) / 2.0);
    let e = if espejo { -1.0 } else { 1.0 };
    let mut p = vec![0f32; W * H];
    for (i, v) in p.iter_mut().enumerate() {
        let (u, w) = ((i % W) as f32 - mx, (i / W) as f32 - my);
        let (u, w) = ((u * c + w * s) * k * e, (w * c - u * s) * k);
        // si se encoge, la media de varios
        *v = if k > 1.3 { [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)].iter().map(|(x, y)| f.c.en(px + u + x * k, py + w + y * k)).sum::<f32>() / 4.0 } else { f.c.en(px + u, py + w) };
    }
    luz(&mut p, a);
    // los ojos: se deshace lo mismo
    let va = |x: f32, y: f32| { let (u, w) = ((x - px) * e / k, (y - py) / k); (mx + u * c - w * s, my + u * s + w * c) };
    let ((x0, y0), (x1, y1)) = if espejo { (va(bx, by), va(ax, ay)) } else { (va(ax, ay), va(bx, by)) };
    Vista { p: p.iter().map(|v| *v as u8).collect(), o: Some([x0, y0, x1, y1]) }
}
fn dibujada(a: &mut Azar, hay: bool) -> Vista {
    let t = Toma { x: a.de(180.0, 460.0), y: a.de(120.0, 290.0), d: a.de(42.0, 100.0), giro: a.de(-0.18, 0.18), lado: a.de(-0.25, 0.25), luz: (a.de(-0.5, 0.5), a.de(-0.6, -0.1)), fuerza: a.de(0.5, 1.0), ojos: if a.n() % 12 == 0 { 0.0 } else { a.de(0.6, 1.0) }, ruido: a.de(1.0, 5.0), s: a.n() };
    let q = persona(1000 + a.n() % 5000);
    let (s, c) = t.giro.sin_cos();
    Vista { p: fotograma(hay.then_some(&q), &t), o: hay.then(|| [t.x - c * t.d / 2.0, t.y - s * t.d / 2.0, t.x + c * t.d / 2.0, t.y + s * t.d / 2.0]) }
}
/// Reparte el trabajo: `f(i)` para cada i, en orden.
fn todos<T: Send>(n: usize, hilos: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let sig = std::sync::atomic::AtomicUsize::new(0);
    let mut v: Vec<(usize, T)> = std::thread::scope(|s| {
        let h: Vec<_> = (0..hilos).map(|_| s.spawn(|| { let mut o = vec![]; loop { let i = sig.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if i >= n { return o; } o.push((i, f(i))); } })).collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}
fn media(p: &[u8]) -> Vec<u8> { let mut m = vec![0; W * H / 4]; mitad(Gris::nueva(p, W, H).unwrap(), &mut m); m }
fn con<T>(p: &[u8], f: impl FnOnce(Gris, Gris, &mut Taller) -> T) -> T {
    let m = media(p);
    let n = sitio(W / 2, H / 2);
    let (mut a, mut b, mut c) = (vec![0; m.len()], vec![0; n], vec![0; n]);
    f(Gris::nueva(p, W, H).unwrap(), Gris::nueva(&m, W / 2, H / 2).unwrap(), &mut Taller { nivel: &mut a, cuentas: &mut b, trazos: &mut c })
}
/// Lo lejos que queda el medio, y cuánto más grande o pequeña (logaritmo), respecto a la de verdad.
fn lejos(c: &Cara, o: &[f32; 4]) -> (f32, f32) {
    let q = |v: i32| v as f32 / 256.0;
    let (x, y, d) = ((o[0] + o[2]) / 2.0, (o[1] + o[3]) / 2.0, (o[2] - o[0]).hypot(o[3] - o[1]));
    let e = (q(c.der.0) - q(c.izq.0)).hypot(q(c.der.1) - q(c.izq.1));
    (((q(c.izq.0) + q(c.der.0)) / 2.0 - x).abs().max(((q(c.izq.1) + q(c.der.1)) / 2.0 - y).abs()) / d, (e / d).ln())
}
/// Lo que falla el peor ojo, en partes de lo que hay entre los dos.
fn error(c: &Cara, o: &[f32; 4]) -> f32 {
    let q = |p: (i32, i32), x: f32, y: f32| (p.0 as f32 / 256.0 - x).hypot(p.1 as f32 / 256.0 - y);
    q(c.izq, o[0], o[1]).max(q(c.der, o[2], o[3])) / (o[2] - o[0]).hypot(o[3] - o[1])
}
type Tira = Vec<u8>;
/// Una recta que separa las que sí de las que no (regresión logística, por descenso paso a paso).
fn separa(si: &[Tira], no: &[Tira], vueltas: usize, llano: f32) -> (Vec<f32>, f32) {
    let n = si[0].len();
    let (mut w, mut b, mut wm, mut bm, mut k) = (vec![0f32; n], 0f32, vec![0f64; n], 0f64, 0u64);
    let peso = (no.len() as f32 / si.len() as f32).sqrt().clamp(1.0, 8.0);
    let mut orden: Vec<(bool, usize)> = (0..si.len()).map(|i| (true, i)).chain((0..no.len()).map(|i| (false, i))).collect();
    let mut a = Azar(11);
    for v in 0..vueltas {
        for i in (1..orden.len()).rev() { orden.swap(i, (a.n() % (i as u64 + 1)) as usize); }
        let paso = 0.02 / (1.0 + v as f32 * 0.7);
        for &(y, i) in &orden {
            let x = if y { &si[i] } else { &no[i] };
            let s = w.iter().zip(x).map(|(w, x)| *w * *x as f32).sum::<f32>() / 255.0 + b;
            let g = if y { peso / (1.0 + s.exp()) } else { -1.0 / (1.0 + (-s).exp()) };
            let (e, g) = (1.0 - paso * llano, g * paso);
            w.iter_mut().zip(x).for_each(|(w, x)| *w = *w * e + g * *x as f32 / 255.0);
            b += g;
        }
        if v * 2 >= vueltas { wm.iter_mut().zip(&w).for_each(|(m, w)| *m += *w as f64); bm += b as f64; k += 1; }
    }
    (wm.iter().map(|m| (*m / k as f64 / 255.0) as f32).collect(), (bm / k as f64) as f32)
}
/// Mínimos cuadrados con freno: los pesos que mejor dan cada una de las cuatro salidas.
fn ajusta(x: &[(Tira, [f32; 4])], hilos: usize, freno: f64) -> Vec<(Vec<f32>, f32)> {
    let n = x[0].0.len() + 1;
    let trozo = x.len().div_ceil(hilos);
    let partes: Vec<(Vec<f32>, Vec<f64>)> = std::thread::scope(|s| {
        let h: Vec<_> = x.chunks(trozo).map(|x| s.spawn(move || {
            let (mut a, mut b) = (vec![0f32; n * n], vec![0f64; n * 4]);
            for (t, y) in x {
                let v: Vec<f32> = t.iter().map(|v| *v as f32 / 255.0).chain([1.0]).collect();
                for i in 0..n { if v[i] != 0.0 { let k = v[i]; a[i * n + i..(i + 1) * n].iter_mut().zip(&v[i..]).for_each(|(a, v)| *a += k * v); for j in 0..4 { b[i * 4 + j] += (k * y[j]) as f64; } } }
            }
            (a, b)
        })).collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut a = vec![0f64; n * n];
    let mut b = vec![0f64; n * 4];
    for (p, q) in &partes { a.iter_mut().zip(p).for_each(|(a, p)| *a += *p as f64); b.iter_mut().zip(q).for_each(|(b, q)| *b += *q); }
    for i in 0..n { for j in 0..i { a[i * n + j] = a[j * n + i]; } }
    for i in 0..n - 1 { a[i * n + i] += freno * x.len() as f64; }
    // Cholesky
    for j in 0..n {
        for i in j..n {
            let (fi, fj) = (i * n, j * n);
            let s = a[fi + j] - (0..j).map(|k| a[fi + k] * a[fj + k]).sum::<f64>();
            a[fi + j] = if i == j { s.max(1e-9).sqrt() } else { s / a[fj + j] };
        }
    }
    (0..4).map(|c| {
        let mut y = vec![0f64; n];
        for i in 0..n { y[i] = (b[i * 4 + c] - (0..i).map(|k| a[i * n + k] * y[k]).sum::<f64>()) / a[i * n + i]; }
        for i in (0..n).rev() { y[i] = (y[i] - (i + 1..n).map(|k| a[k * n + i] * y[k]).sum::<f64>()) / a[i * n + i]; }
        (y[..n - 1].iter().map(|v| (*v / 255.0) as f32).collect(), y[n - 1] as f32)
    }).collect()
}
struct Escribe { b: Vec<u8> }
impl Escribe {
    /// Pone una tira en enteros; la cuenta de rust/cara es ((suma >> 4) + b) >> 8, o sea, por 4096.
    fn pon(&mut self, i: usize, w: &[f32], b: f32, k: f32) {
        let mayor = w.iter().fold(0f32, |m, w| m.max(w.abs())) * k * 4096.0;
        if mayor > 32767.0 { println!("  cuidado: un peso no cabe ({mayor})"); }
        for (j, w) in w.iter().enumerate() { self.b[i + j * 2..][..2].copy_from_slice(&((w * k * 4096.0).round().clamp(-32767.0, 32767.0) as i16).to_le_bytes()); }
        self.b[i + w.len() * 2..][..4].copy_from_slice(&((b * k * 256.0) as i32).to_le_bytes());
    }
    fn m(&self) -> Modelo<'_> { Modelo::de(&self.b).unwrap() }
}
const VENTANAS: usize = VENTANA * 2 + 4;
const UNA: usize = DERECHA * 2 + 4;
fn bytes(t: &[i16]) -> Tira { t.iter().map(|v| *v as u8).collect() }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (salida, hilos, cuantas) = (&a[0], a[1].parse::<usize>().unwrap(), a[2].parse::<usize>().unwrap());
    let (mut aprende, mut mide, mut i) = (vec![], vec![], 3);
    while i < a.len() {
        let r = fotos::pgm(Path::new(&a[i]));
        let (x, y) = match (a.get(i + 1).and_then(|v| v.parse::<usize>().ok()), a.get(i + 2).and_then(|v| v.parse::<usize>().ok())) { (Some(x), Some(y)) => { i += 2; (x, y) } _ => (0, 0) };
        for (k, r) in r.iter().enumerate() {
            let (Some(c), Some(o)) = (Cruda::lee(r), fotos::ojos(r)) else { continue };
            if (x..y).contains(&k) { mide.push(Foto { c, o }) } else { aprende.push(Foto { c, o }) }
        }
        i += 1;
    }
    println!("aprende de {} fotos; mide con {}", aprende.len(), mide.len());
    let n = aprende.len() * cuantas;
    let vista = |i: usize, vuelta: u64| {
        let mut a = Azar(i as u64 * 31 + vuelta * 1_000_003 + 7);
        if i < n { varia(&aprende[i % aprende.len()], &mut a) } else { dibujada(&mut a, i % 4 != 0) }
    };
    let total = n + n / 5;
    let mut e = Escribe { b: vec![0; Modelo::MIDE] };
    // 1. la ventana
    let (mut si, mut no): (Vec<Tira>, Vec<Tira>) = (vec![], vec![]);
    for vuelta in 0..4u64 {
        let m = e.m();
        let (pesos, b) = tira(&m, 0, VENTANA);
        let r = todos(total, hilos, |i| {
            let v = vista(i, vuelta);
            let (mut s, mut f, mut a) = (vec![], vec![], Azar(i as u64 + vuelta * 77));
            con(&v.p, |_, g, t| niveles(g, t, |t, cw, ch, k| for y in 0..=ch - VH { for x in 0..=cw - VW {
                let (p, z) = v.o.map_or((9.0, 9.0), |o| lejos(&de_ventana(x, y, k), &o));
                let esta = || -> Tira { (0..VH).flat_map(|f| bytes(&t[((y + f) * cw + x) * RUMBOS..][..VW * RUMBOS])).collect() };
                if p < 0.12 && z.abs() < 0.1 { s.push(esta()); }
                else if p > 0.45 || z.abs() > 0.4 {
                    if vuelta == 0 { if a.n() % 700 == 0 { f.push((0, esta())); } }
                    else {
                        let q = ((0..VH).fold(0i32, |s, f| s.wrapping_add(por(&t[((y + f) * cw + x) * RUMBOS..][..VW * RUMBOS], &pesos[f * VW * RUMBOS..][..VW * RUMBOS]))) >> 4) + b >> 8;
                        if q > -100 { f.push((q, esta())); }
                    }
                }
            } }));
            // de cada imagen, las que más engañan
            f.sort_by_key(|x| -x.0);
            f.truncate(if vuelta == 0 { 40 } else { 25 });
            (s, f)
        });
        let antes = no.len();
        for (s, f) in r { if vuelta < 3 { si.extend(s); } no.extend(f.into_iter().map(|x| x.1)); }
        println!("ventana, vuelta {vuelta}: {} que si, {} que no ({} nuevas)", si.len(), no.len(), no.len() - antes);
        let (w, b) = separa(&si, &no, 8, 1e-5);
        e.pon(0, &w, b, 100.0);
    }
    drop((si, no));
    // 2. los ojos, en tres pasos: cada uno aprende de lo que deja el anterior
    let mut vistas = todos(total, hilos, |i| {
        let mut a = Azar(i as u64 * 17 + 3);
        let v = vista(i, 9);
        let Some(o) = v.o else { return vec![] };
        let d = (o[2] - o[0]).hypot(o[3] - o[1]);
        (0..4).map(|_| {
            // como lo deja la ventana: derecha, algo corrida y de otro tamaño; o como estaba en la imagen de antes
            let (x, y, k, g) = ((o[0] + o[2]) / 2.0 + a.normal() * 0.07 * d, (o[1] + o[3]) / 2.0 + a.normal() * 0.07 * d, (a.normal() * 0.07).exp() * d / 2.0, if a.n() % 3 == 0 { (o[3] - o[1]).atan2(o[2] - o[0]) + a.normal() * 0.06 } else { 0.0 });
            let q = |x: f32| (x * 256.0) as i32;
            (Cara { izq: (q(x - k * g.cos()), q(y - k * g.sin())), der: (q(x + k * g.cos()), q(y + k * g.sin())), nota: 0 }, o, i)
        }).collect()
    }).concat();
    for paso in 0..PASOS {
        let juntas: Vec<_> = vistas.chunks(4).collect();
        let x = todos(juntas.len(), hilos, |k| {
            let p = vista(juntas[k][0].2, 9).p;
            let g = Gris::nueva(&p, W, H).unwrap();
            juntas[k].iter().map(|(c, o, _)| {
                // dónde quedan los de verdad, con la cara puesta derecha
                let (dx, dy) = ((c.der.0 - c.izq.0) as f32 / 256.0, (c.der.1 - c.izq.1) as f32 / 256.0);
                let q = dx * dx + dy * dy;
                let en = |x: f32, y: f32| { let (u, v) = (x - c.izq.0 as f32 / 256.0, y - c.izq.1 as f32 / 256.0); ((u * dx + v * dy) / q * CD as f32, (v * dx - u * dy) / q * CD as f32) };
                let (a, b) = (en(o[0], o[1]), en(o[2], o[3]));
                (bytes(&derecha(g, c)), [a.0, a.1, b.0 - CD as f32, b.1])
            }).collect::<Vec<_>>()
        }).concat();
        for (k, (w, b)) in ajusta(&x, hilos, 0.02).iter().enumerate() { e.pon(VENTANAS + (paso * 4 + k) * UNA, w, *b, 256.0); }
        let m = e.m();
        let w: [_; 4] = std::array::from_fn(|k| tira(&m, VENTANAS + (paso * 4 + k) * UNA, DERECHA));
        for ((c, _, _), (t, _)) in vistas.iter_mut().zip(&x) {
            let t: Vec<i16> = t.iter().map(|v| *v as i16).collect();
            *c = corre(c, std::array::from_fn(|k| ((por(&t, &w[k].0) >> 4) + w[k].1) >> 8));
        }
        let mut er: Vec<f32> = vistas.iter().map(|(c, o, _)| error(c, o)).collect();
        er.sort_by(f32::total_cmp);
        println!("ojos, paso {paso}: error {:.3} la mitad, {:.3} nueve de cada diez", er[er.len() / 2], er[er.len() * 9 / 10]);
    }
    // 3. si lo es, ya derecha
    let (mut si, mut no): (Vec<Tira>, Vec<Tira>) = (vec![], vec![]);
    for vuelta in 0..2u64 {
        let m = e.m();
        let r = todos(total, hilos, |i| {
            let v = vista(i, 20 + vuelta);
            let (mut s, mut f, mut a) = (vec![], vec![], Azar(i as u64 + 5));
            let g = Gris::nueva(&v.p, W, H).unwrap();
            con(&v.p, |g, h, t| {
                let (p, b) = tira(&m, 0, VENTANA);
                let mut c = vec![];
                niveles(h, t, |t, cw, ch, k| for y in 0..=ch - VH { for x in 0..=cw - VW {
                    let q = ((0..VH).fold(0i32, |s, f| s.wrapping_add(por(&t[((y + f) * cw + x) * RUMBOS..][..VW * RUMBOS], &p[f * VW * RUMBOS..][..VW * RUMBOS]))) >> 4) + b >> 8;
                    if q > -150 { c.push((q, de_ventana(x, y, k))); }
                } });
                c.sort_by_key(|c| -c.0);
                for c in c.iter().take(40).filter_map(|c| coloca(&m, g, &c.1, 0)) {
                    match v.o.map_or(9.0, |o| error(&c, &o)) { x if x < 0.1 => if s.len() < 3 { s.push(bytes(&derecha(g, &c))) }, x if x > 0.25 => if vuelta == 0 || nota(&m, g, &c) > -100 { f.push(bytes(&derecha(g, &c))) }, _ => {} }
                }
            });
            // y la de verdad, mal puesta
            if let Some(o) = v.o { for _ in 0..2 {
                let d = (o[2] - o[0]).hypot(o[3] - o[1]);
                let (x, y) = (a.de(-0.7, 0.7) * d, a.de(-0.7, 0.7) * d);
                if x.abs().max(y.abs()) > 0.3 * d { let q = |x: f32| (x * 256.0) as i32; f.push(bytes(&derecha(g, &Cara { izq: (q(o[0] + x), q(o[1] + y)), der: (q(o[2] + x), q(o[3] + y)), nota: 0 }))); }
            } }
            f.truncate(20);
            (s, f)
        });
        for (s, f) in r { si.extend(s); no.extend(f); }
        println!("si lo es, vuelta {vuelta}: {} que si, {} que no", si.len(), no.len());
        let (w, b) = separa(&si, &no, 10, 1e-5);
        e.pon(VENTANAS + PASOS * 4 * UNA, &w, b, 100.0);
    }
    std::fs::write(salida, &e.b).unwrap();
    // con las que no ha visto
    if mide.is_empty() { return; }
    let m = e.m();
    for pide in [-150, -100, -50, 0] {
        let r = todos(mide.len(), hilos, |i| {
            let (p, dx, dy) = mide[i].c.encaja(mide[i].c.llena());
            let k = mide[i].c.llena();
            let o = [mide[i].o[0] * k + dx, mide[i].o[1] * k + dy, mide[i].o[2] * k + dx, mide[i].o[3] * k + dy];
            con(&p, |g, h, t| { let mut c = [Cara::NADA; 4]; let n = busca_con(&m, g, h, t, pide, &mut c); (n, n > 0 && error(&c[0], &o) < 0.15, if n > 0 { error(&c[0], &o) } else { 9.0 }) })
        });
        let mut er: Vec<f32> = r.iter().filter(|r| r.1).map(|r| r.2).collect();
        er.sort_by(f32::total_cmp);
        println!("sin haberlas visto, pidiendo {pide}: {:.1} % bien; ninguna en {}; error {:.3} la mitad, {:.3} nueve de cada diez", er.len() as f32 * 100.0 / r.len() as f32, r.iter().filter(|r| r.0 == 0).count(), er[er.len() / 2], er[er.len() * 9 / 10]);
    }
}
fn tira(m: &Modelo, i: usize, n: usize) -> (Vec<i16>, i32) {
    let b = m.bytes();
    let k = &b[i + n * 2..][..4];
    (b[i..][..n * 2].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect(), i32::from_le_bytes([k[0], k[1], k[2], k[3]]))
}
