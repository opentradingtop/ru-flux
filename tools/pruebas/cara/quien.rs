//! Aprende a distinguir a unas personas de otras, y escribe lo aprendido (`rust/cara/quien.bin`). Solo en el Mac.
//!   quien SALIDA HILOS CARPETA=AMPLIA ...       cada carpeta tiene dentro una por persona, con sus fotos .pgm; AMPLIA: 0, lo que quepa
//!   quien mide HILOS CARPETA=AMPLIA ...         no escribe nada: aprende cinco veces, cada una sin un quinto de las personas, y las mide
//! Si el nombre de las fotos empieza por una letra y un guion (A-1234.pgm), lo de antes del guion es la sesión: se mide registrándose en una
//! y entrando en otra. Solo se aprende de gente de verdad: con caras dibujadas, que son todas parecidas, distingue peor a las reales.
#[allow(dead_code)]
#[path = "fotos.rs"]
mod fotos;
#[allow(dead_code)]
#[path = "../../../rust/cara/mentira.rs"]
mod mentira;
use fotos::{Cruda, H, W};
use mentira::Azar;
use ru_cara::busca::*;
use ru_cara::imagen::{mitad, Gris};
use ru_cara::ficha::*;
use ru_cara::rasgos::{Quien, Rasgos, N};
use ru_cara::trazos::sitio;
use std::path::PathBuf;

/// Lo que se le quita a lo que cambia dentro de cada persona, para no fiarse demasiado.
const FRENO: f64 = 0.1;
struct Foto { persona: usize, sesion: String, t: [i16; DERECHA] }

fn cara(p: &[u8]) -> Option<[i16; DERECHA]> {
    let (mut m, n) = (vec![0; W * H / 4], sitio(W / 2, H / 2));
    let g = Gris::nueva(p, W, H)?;
    mitad(g, &mut m);
    let (mut a, mut b, mut c, mut o) = (vec![0; m.len()], vec![0; n], vec![0; n], [Cara::NADA; 1]);
    (busca(g, Gris::nueva(&m, W / 2, H / 2)?, &mut Taller { nivel: &mut a, cuentas: &mut b, trazos: &mut c }, &mut o) > 0).then(|| derecha(g, &o[0]))
}
fn por(a: &[f32], b: &[f32]) -> f32 {
    let (x, y) = (a.chunks_exact(8), b.chunks_exact(8));
    let r: f32 = x.remainder().iter().zip(y.remainder()).map(|(a, b)| a * b).sum();
    let mut s = [0f32; 8];
    for (x, y) in x.zip(y) { for k in 0..8 { s[k] += x[k] * y[k]; } }
    s.iter().sum::<f32>() + r
}
/// Deja las tiras derechas entre sí y midiendo 1.
fn endereza(v: &mut [Vec<f32>]) {
    for i in 0..v.len() {
        let (a, b) = v.split_at_mut(i);
        for _ in 0..2 { for a in a.iter() { let k = por(a, &b[0]); b[0].iter_mut().zip(a).for_each(|(x, y)| *x -= k * y); } }
        let n = por(&b[0], &b[0]).sqrt().max(1e-12);
        b[0].iter_mut().for_each(|x| *x /= n);
    }
}
/// Valores y vectores propios de una matriz simétrica, por giros de Jacobi.
fn propios(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| (i == j) as u8 as f64).collect()).collect();
    for _ in 0..12 {
        for p in 0..n { for q in p + 1..n {
            let x = a[p][q];
            if x.abs() < 1e-14 { continue; }
            let th = (a[q][q] - a[p][p]) / (2.0 * x);
            let t = th.signum() / (th.abs() + (th * th + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for f in a.iter_mut() { let (x, y) = (f[p], f[q]); (f[p], f[q]) = (c * x - s * y, s * x + c * y); }
            for m in [&mut a, &mut v] { let (u, w) = m.split_at_mut(q); u[p].iter_mut().zip(w[0].iter_mut()).for_each(|(x, y)| (*x, *y) = (c * *x - s * *y, s * *x + c * *y)); }
        } }
    }
    ((0..n).map(|i| a[i][i]).collect(), v)
}
fn reparte<T: Send>(n: usize, hilos: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut v: Vec<(usize, T)> = std::thread::scope(|s| {
        let h: Vec<_> = (0..hilos).map(|k| { let f = &f; s.spawn(move || (k..n).step_by(hilos).map(|i| (i, f(i))).collect::<Vec<_>>()) }).collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}
/// Primero, las N direcciones en que más cambian las caras; luego, dentro de ellas, se encoge lo que cambia en una misma persona.
fn aprende(f: &[&Foto], hilos: usize) -> Vec<u8> {
    let mut c: Vec<Vec<f32>> = f.iter().map(|f| { let v: Vec<f32> = f.t.iter().map(|v| *v as f32).collect(); let n = por(&v, &v).sqrt().max(1.0); v.into_iter().map(|x| x / n).collect() }).collect();
    let mut m = vec![0f32; DERECHA];
    for v in &c { m.iter_mut().zip(v).for_each(|(m, v)| *m += v / c.len() as f32); }
    for v in &mut c { v.iter_mut().zip(&m).for_each(|(v, m)| *v -= m); }
    let mut a = Azar(5);
    let mut b: Vec<Vec<f32>> = (0..N).map(|_| (0..DERECHA).map(|_| a.normal()).collect()).collect();
    let mut y = vec![];
    for vuelta in 0..10 {
        endereza(&mut b);
        y = reparte(c.len(), hilos, |i| b.iter().map(|b| por(b, &c[i])).collect::<Vec<f32>>());
        if vuelta < 9 { b = reparte(N, hilos, |k| { let mut o = vec![0f32; DERECHA]; for (v, y) in c.iter().zip(&y) { let q = y[k]; o.iter_mut().zip(v).for_each(|(o, v)| *o += q * v); } o }); }
    }
    let mut de: std::collections::BTreeMap<usize, (Vec<f64>, f64)> = Default::default();
    for (y, f) in y.iter().zip(f) { let e = de.entry(f.persona).or_insert((vec![0.0; N], 0.0)); e.1 += 1.0; e.0.iter_mut().zip(y).for_each(|(a, b)| *a += *b as f64); }
    for (m, n) in de.values_mut() { m.iter_mut().for_each(|x| *x /= *n); }
    let mut w = vec![vec![0f64; N]; N];
    for (y, f) in y.iter().zip(f) {
        let (m, n) = &de[&f.persona]; // todas las personas pesan lo mismo, tengan las fotos que tengan
        let e: Vec<f64> = y.iter().zip(m).map(|(y, m)| *y as f64 - m).collect();
        for i in 0..N { let k = e[i] / n / de.len() as f64; w[i].iter_mut().zip(&e).for_each(|(w, e)| *w += k * e); }
    }
    let media = (0..N).map(|i| w[i][i]).sum::<f64>() / N as f64;
    for (i, w) in w.iter_mut().enumerate() { w[i] += FRENO * media; }
    let (va, ve) = propios(w);
    // en enteros, como lo lee rust/cara/rasgos.rs
    let mut o = vec![];
    for (va, ve) in va.iter().zip(&ve) {
        let mut p = vec![0f32; DERECHA];
        for (q, b) in ve.iter().zip(&b) { let q = (q / va.sqrt()) as f32; p.iter_mut().zip(b).for_each(|(p, b)| *p += q * b); }
        let mayor = p.iter().fold(0f32, |m, p| m.max(p.abs()));
        let k = 127.0 / mayor;
        o.extend(p.iter().map(|p| (p * k).round() as i8 as u8));
        let resta: f32 = p.iter().zip(&m).map(|(p, m)| (p * k).round() * m).sum();
        o.extend(((resta * 4096.0).round() as i32).to_le_bytes());
        o.extend(((mayor / 127.0 * 65536.0 * 4.0).round() as i32).to_le_bytes());
    }
    o
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let hilos = a[1].parse::<usize>().unwrap();
    let mut r: Vec<(usize, PathBuf, f32)> = vec![];
    let mut personas = 0;
    for c in &a[2..] {
        let (c, k) = c.rsplit_once('=').unwrap();
        let mut v: Vec<_> = std::fs::read_dir(c).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.is_dir()).collect();
        v.sort();
        for d in v { r.extend(fotos::pgm(&d).into_iter().map(|f| (personas, f, k.parse().unwrap()))); personas += 1; }
    }
    let f: Vec<Foto> = reparte(r.len(), hilos, |i| {
        let (persona, r, k) = &r[i];
        let c = Cruda::lee(r)?;
        let t = cara(&c.encaja(if *k == 0.0 { c.llena() } else { *k }).0)?;
        Some(Foto { persona: *persona, sesion: r.file_name()?.to_str()?.split_once('-').map_or(String::new(), |x| x.0.to_string()), t })
    }).into_iter().flatten().collect();
    println!("{personas} personas, {} fotos; en {} no se ve la cara", f.len(), r.len() - f.len());
    if a[0] != "mide" {
        std::fs::write(&a[0], aprende(&f.iter().collect::<Vec<_>>(), hilos)).unwrap();
        return;
    }
    // cada persona se registra en su primera sesión y vuelve en las demás; si no entra, escribe el PIN y la ficha aprende
    let (mut suyas, mut ajenas, mut crecidas) = (vec![], vec![], vec![]);
    let (mut dias, mut dias2, mut aprende_de_otro) = ([0usize; 2], [0usize; 2], [0usize; 2]);
    let (mut entran, mut entran2) = ([0usize; 2], [0usize; 2]);
    for parte in 0..5 {
        let b = aprende(&f.iter().filter(|f| f.persona % 5 != parte).collect::<Vec<_>>(), hilos);
        let q = Quien::de(&b).unwrap();
        let mut ses: Vec<(usize, &str, Vec<Rasgos>)> = vec![];
        for f in f.iter().filter(|f| f.persona % 5 == parte) {
            if ses.last().is_none_or(|s| (s.0, s.1) != (f.persona, &f.sesion[..])) { ses.push((f.persona, &f.sesion, vec![])); }
            ses.last_mut().unwrap().2.push(q.rasgos(&f.t));
        }
        // se registra en cada una de las sesiones por turno, para tener más casos
        for (i, (p, _, v)) in ses.iter().enumerate().filter(|(_, s)| !s.1.is_empty() && s.2.len() >= 12) {
            let n = v.len().min(MUESTRAS);
            let r: Vec<u8> = (0..n).flat_map(|i| v[i * v.len() / n]).collect();
            let mut f = vec![0; TOPE];
            let Some(mut n) = haz(&r, &mut f) else { println!("no vale para registrarse: {p} {i}"); continue };
            let prueba = |f: &[u8], v: &[Rasgos], notas: &mut Vec<i32>| -> (bool, Recuerdo) {
                let (f, mut j, mut m, mut si) = (Ficha::de(f).unwrap(), Juez::nuevo(), Recuerdo::nuevo(), false);
                for (k, r) in v.iter().enumerate() {
                    let (p, ms) = (f.parecido(r).unwrap(), 1000 + k as u64 * 300);
                    notas.push(p);
                    if !si { m.apunta(r, f.al_registro(r).unwrap(), ms); si = j.oye(p, ms) == Fallo::Entra; }
                }
                (si, m)
            };
            let mut otros = |f: &[u8], notas: &mut Vec<i32>, e: &mut [usize; 2]| for (_, _, v) in ses.iter().filter(|s| s.0 != *p && s.2.len() >= 5) {
                let (si, m) = prueba(f, v, notas);
                e[0] += si as usize;
                e[1] += 1;
                aprende_de_otro[0] += (m.buenas(1000 + v.len() as u64 * 300).count() > 0) as usize;
                aprende_de_otro[1] += 1;
            };
            otros(&f[..n], &mut ajenas, &mut entran);
            let dias_de: Vec<_> = ses.iter().enumerate().filter(|(j, s)| *j != i && s.0 == *p && s.2.len() >= 5).map(|(_, s)| &s.2).collect();
            for (k, v) in dias_de.iter().enumerate() {
                let (si, m) = prueba(&f[..n], v, &mut suyas);
                let d = if k == 0 { &mut dias } else { &mut dias2 };
                d[0] += si as usize;
                d[1] += 1;
                if !si { for r in m.buenas(1000 + v.len() as u64 * 300) { n = suma(&mut f, n, r).unwrap(); } }
            }
            if n > 12 + r.len() { otros(&f[..n], &mut crecidas, &mut entran2); }
        }
    }
    let pct = |v: &Vec<i32>, u: i32| v.iter().filter(|x| **x >= u).count() as f32 * 100.0 / v.len().max(1) as f32;
    for u in [PIDE - 100, PIDE - 50, PIDE, PIDE + 50] { println!("  pidiendo {u}: imagenes suyas {:.1} %, ajenas {:.3} %, ajenas con lo aprendido {:.3} %", pct(&suyas, u), pct(&ajenas, u), pct(&crecidas, u)); }
    println!("otro dia entra en {} de {}; los siguientes, habiendo aprendido, en {} de {}", dias[0], dias[1], dias2[0], dias2[1]);
    println!("con la cara de otro entra en {} de {}; con la ficha ya crecida, en {} de {}; y se aprenderia de otro en {} de {}", entran[0], entran[1], entran2[0], entran2[1], aprende_de_otro[0], aprende_de_otro[1]);
}
