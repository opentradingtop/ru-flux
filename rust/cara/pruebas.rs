use crate::alta::{Alta, Paso};
use crate::busca::{busca, Cara, Taller};
use crate::ficha::{haz, suma, Fallo, Ficha, Juez, Recuerdo, APRENDE, APRENDIDAS, MUESTRAS, PIDE, TOPE};
use crate::imagen::*;
use crate::mentira::*;
use crate::mirada::Mirada;
use crate::rasgos::{parecido, N};
use crate::trazos::{encoge, sitio, trazos, CASILLA, RUMBOS};

fn encuentra(p: &[u8]) -> Option<Cara> { candidatas(p).first().copied() }
fn con<T>(p: &[u8], f: impl FnOnce(Gris, Gris, &mut Taller) -> T) -> T {
    let g = Gris::nueva(p, W, H).unwrap();
    let mut m = vec![0; W * H / 4];
    assert!(mitad(g, &mut m));
    let m = Gris::nueva(&m, W / 2, H / 2).unwrap();
    let n = sitio(W / 2, H / 2);
    f(g, m, &mut Taller { nivel: &mut vec![0; W * H / 4], cuentas: &mut vec![0; n], trazos: &mut vec![0; n] })
}
fn candidatas(p: &[u8]) -> Vec<Cara> {
    let mut o = [Cara::NADA; 4];
    let n = con(p, |g, m, t| busca(g, m, t, &mut o));
    o[..n].to_vec()
}
fn describe(p: &[u8]) -> Option<[u8; N]> {
    Some(crate::rasgos::describe(Gris::nueva(p, W, H).unwrap(), &encuentra(p)?))
}
/// Como se sienta uno delante del portátil: nunca igual dos veces.
fn toma(a: &mut Azar, k: f32) -> Toma {
    Toma { x: 320.0 + a.de(-90.0, 90.0) * k, y: 200.0 + a.de(-50.0, 50.0) * k, d: 64.0 + a.de(-18.0, 26.0) * k, giro: a.de(-0.15, 0.15) * k, lado: a.de(-0.25, 0.25) * k,
        luz: (a.de(-0.5, 0.5) * k, -0.3 + a.de(-0.3, 0.2) * k), fuerza: 1.0 - a.de(0.0, 0.5) * k, ojos: a.de(0.75, 1.0), ruido: a.de(2.0, 4.0), s: a.n() }
}

#[test]
fn los_trazos() {
    // una raya que sube y otra tumbada: cada una cae en un rumbo, y ninguna en el de la otra
    let (w, h) = (32, 32);
    let mayor = |f: fn(usize, usize) -> bool| {
        let p: Vec<u8> = (0..w * h).map(|i| if f(i % w, i / w) { 200 } else { 40 }).collect();
        let (mut a, mut b) = (vec![0; sitio(w, h)], vec![0; sitio(w, h)]);
        assert!(trazos(Gris::nueva(&p, w, h).unwrap(), &mut a, &mut b));
        (0..RUMBOS).max_by_key(|k| b.chunks_exact(RUMBOS).map(|c| c[*k] as i32).sum::<i32>()).unwrap()
    };
    let v = [mayor(|x, _| x >= 14), mayor(|_, y| y >= 14), mayor(|x, y| x + y >= 32), mayor(|x, y| x > y)];
    assert!((0..4).all(|i| (0..i).all(|j| v[i] != v[j])), "{v:?}");
    let p = vec![7; w * h];
    let g = Gris::nueva(&p, w, h).unwrap();
    assert!(!trazos(g, &mut [], &mut []) && Gris::nueva(&p, w, h + 1).is_none());
    assert_eq!(sitio(w, h), (w / CASILLA) * (h / CASILLA) * RUMBOS);
    // encoger una imagen lisa la deja igual de lisa, y sin sitio no se hace
    let mut q = p.clone();
    assert!(encoge(&mut q, (w, h), (28, 28)) && q[..28 * 28].iter().all(|v| *v == 7) && !encoge(&mut q[..10], (w, h), (28, 28)));
}

/// Lo que se equivoca en el peor ojo, en partes de lo que hay de uno a otro.
fn error(t: &Toma, c: &Cara) -> f32 {
    let (s, k) = t.giro.sin_cos();
    [(c.izq, -0.5f32), (c.der, 0.5)].iter().map(|(o, u)| {
        ((o.0 as f32 / 256.0 - t.x - u * k * t.d).powi(2) + (o.1 as f32 / 256.0 - t.y - u * s * t.d).powi(2)).sqrt() / t.d
    }).fold(0.0, f32::max)
}
#[test]
fn encuentra_los_ojos() {
    let (mut a, mut bien, mut primera, mut peor, mut tarda) = (Azar(1), 0, 0, 0.0f32, std::time::Duration::ZERO);
    for i in 0..200 {
        let t = toma(&mut a, 1.0);
        let p = pinta(&persona(i), &t);
        let antes = std::time::Instant::now();
        let c = candidatas(&p);
        tarda += antes.elapsed();
        if let Some(k) = c.iter().position(|c| error(&t, c) < 0.12) { bien += 1; primera += (k == 0) as u32; peor = peor.max(error(&t, &c[k])) }
    }
    println!("ojos: {bien} de 200, {primera} a la primera; el peor {peor:.3}; {:?} cada una", tarda / 200);
    assert!(bien >= 190);
}
#[test]
fn donde_no_hay_nadie() {
    let mut a = Azar(2);
    let n = (0..40).filter(|_| { let t = toma(&mut a, 1.0); encuentra(&fotograma(None, &t)).is_some() }).count();
    println!("caras donde no hay: {n} de 40");
    assert!(n <= 2);
    // lisas, a rayas y en degradado
    for (k, p) in [vec![0; W * H], vec![255; W * H], (0..W * H).map(|i| (i % 2 * 255) as u8).collect(), (0..W * H).map(|i| (i / W / 2) as u8).collect()].iter().enumerate() {
        assert!(encuentra(p).is_none(), "{k}");
    }
}
fn ficha(quien: u64, a: &mut Azar) -> Vec<u8> {
    let (p, mut r) = (persona(quien), vec![]);
    while r.len() < MUESTRAS * N {
        if let Some(d) = describe(&pinta(&p, &toma(a, 0.5))) { r.extend(d) }
    }
    let mut o = vec![0; TOPE];
    let n = haz(&r, &mut o).unwrap();
    o.truncate(n);
    o
}
/// Cuánto distingue a personas de verdad se mide con fotos (`tools/pruebas/cara/quien.rs`), que no están en el proyecto. Las dibujadas son
/// todas primas: aquí solo se mira que la cadena entera funcione, con parejas que sí son distintas.
#[test]
fn distingue_a_unos_de_otros() {
    let mut a = Azar(3);
    let (mut propios, mut ajenos) = (vec![], vec![]);
    for (q, otro) in [(3u64, 16u64), (7, 17), (9, 16), (12, 16), (5, 3), (16, 3)] {
        let f = ficha(q, &mut a);
        let f = Ficha::de(&f).unwrap();
        for _ in 0..16 {
            if let Some(d) = describe(&pinta(&persona(q), &toma(&mut a, 0.8))) { propios.push(f.parecido(&d).unwrap() - PIDE) }
        }
        for _ in 0..16 {
            if let Some(d) = describe(&pinta(&persona(otro), &toma(&mut a, 0.8))) { ajenos.push(f.parecido(&d).unwrap() - PIDE) }
        }
    }
    propios.sort_unstable();
    ajenos.sort_unstable();
    let (si, no) = (propios.iter().filter(|x| **x >= 0).count(), ajenos.iter().filter(|x| **x >= 0).count());
    println!("propios: {si} de {} (los peores {:?}); ajenos: {no} de {} (los que más {:?})", propios.len(), &propios[..5], ajenos.len(), &ajenos[ajenos.len() - 5..]);
    assert!(no == 0 && si * 10 >= propios.len() * 8);
}
#[test]
fn parecido_consigo() {
    let d = describe(&pinta(&persona(4), &Toma::default())).unwrap();
    assert!(parecido(&d, &d).unwrap() > 985);
    assert!(parecido(&d, &d[1..]).is_none() && parecido(&[], &[]).is_none());
    assert!(parecido(&[0; N], &d).unwrap() < 10);
}
#[test]
fn fichas_rotas() {
    let mut a = Azar(5);
    let f = ficha(1, &mut a);
    assert!(Ficha::de(&f).is_some() && Ficha::de(&f[..f.len() - 1]).is_none() && Ficha::de(&[]).is_none() && Ficha::de(&f[..5]).is_none());
    for (i, v) in [(0, 0), (8, 3), (8, 200), (9, 1), (9, 255), (10, 24), (11, 1)] {
        let mut g = f.clone();
        g[i] = v;
        assert!(Ficha::de(&g).is_none(), "{i} {v}");
    }
    assert!(haz(&f[..N * 3], &mut [0; TOPE]).is_none() && haz(&[0; N * 8 + 1], &mut [0; TOPE]).is_none() && haz(&[0; N * 8], &mut [0; 100]).is_none());
}
#[test]
fn la_decision() {
    let mut j = Juez::nuevo();
    assert_eq!([0, 100, 200].map(|t| j.oye(800, 1000 + t)), [Fallo::Aun, Fallo::Aun, Fallo::Entra]);
    // la misma imagen tres veces no vale, ni tres muy separadas, ni con otra en medio
    assert_eq!([0, 10, 20].map(|t| j.oye(800, 5000 + t)), [Fallo::Aun; 3]);
    assert_eq!([9000, 11000, 12100, 14000].map(|t| j.oye(800, t)), [Fallo::Aun; 4]);
    let mut j = Juez::nuevo();
    assert_eq!([(800, 0), (800, 100), (400, 200), (800, 300), (800, 400)].map(|(p, t)| j.oye(p, 100 + t)), [Fallo::Aun; 5]);
    let mut j = Juez::nuevo();
    let v: Vec<Fallo> = (0..Juez::FALLOS).map(|i| j.oye(100, 1000 + i as u64 * 100)).collect();
    assert!(v[..v.len() - 1].iter().all(|x| *x == Fallo::Aun) && v[v.len() - 1] == Fallo::SoloPin);
    assert!((0..5).all(|i| j.oye(999, 100_000 + i * 100) == Fallo::SoloPin) && j.solo_pin());
    j.con_pin();
    assert!(!j.solo_pin());
}
/// Descripciones inventadas, con lo que se parecen a `base`: de 0, nada, a 1, iguales.
fn cerca(base: &[u8; N], k: f32, a: &mut Azar) -> [u8; N] {
    core::array::from_fn(|i| ((base[i] as i8) as f32 * k + a.normal() * 42.0 * (1.0 - k * k).sqrt()).clamp(-127.0, 127.0) as i8 as u8)
}
#[test]
fn aprende_de_quien_es() {
    let mut a = Azar(9);
    let yo: [u8; N] = cerca(&[0; N], 0.0, &mut a);
    let r: Vec<u8> = (0..MUESTRAS).flat_map(|_| cerca(&yo, 0.9, &mut a)).collect();
    let mut f = vec![0; TOPE];
    let n = haz(&r, &mut f).unwrap();
    // con otra luz se queda corto
    let hoy: [u8; N] = cerca(&yo, 0.42, &mut a);
    let vistas: Vec<[u8; N]> = (0..8).map(|_| cerca(&hoy, 0.93, &mut a)).collect();
    let cuanto = |f: &[u8]| vistas.iter().map(|v| Ficha::de(f).unwrap().parecido(v).unwrap()).min().unwrap();
    let antes = cuanto(&f[..n]);
    let recuerda = |v: &[[u8; N]]| { let mut m = Recuerdo::nuevo(); v.iter().enumerate().for_each(|(i, v)| m.apunta(v, Ficha::de(&f[..n]).unwrap().al_registro(v).unwrap(), 1000 + i as u64 * 300)); m };
    let m = recuerda(&vistas);
    let buenas: Vec<[u8; N]> = m.buenas(5000).copied().collect();
    assert!(antes < PIDE && buenas.len() >= 4 && m.buenas(60_000).count() == 0, "{antes} {}", buenas.len());
    // de otra persona no se aprende, ni de una sola imagen; y las que llegan juntas cuentan como una
    let otra: Vec<[u8; N]> = (0..8).map(|_| cerca(&[0; N], 0.0, &mut a)).collect();
    assert_eq!((recuerda(&otra).buenas(5000).count(), recuerda(&vistas[..1]).buenas(1500).count()), (0, 0));
    let mut m = Recuerdo::nuevo();
    (0..20).for_each(|i| m.apunta(&vistas[0], APRENDE, 1000 + i));
    assert_eq!(m.buenas(2000).count(), 0);
    let mut k = n;
    for v in &buenas { k = suma(&mut f, k, v).unwrap(); }
    assert!(cuanto(&f[..k]) >= PIDE && Ficha::de(&f[..k]).unwrap().aprendidas() == buenas.len());
    // cuando no caben más se van las más viejas, y lo registrado no se toca
    for _ in 0..APRENDIDAS * 2 { k = suma(&mut f, k, &otra[0]).unwrap(); }
    let l = Ficha::de(&f[..k]).unwrap();
    assert!(k == TOPE && l.aprendidas() == APRENDIDAS && l.al_registro(&yo).unwrap() > 800 && cuanto(&f[..k]) == antes);
    assert!(suma(&mut f, k - 1, &otra[0]).is_none() && suma(&mut f, k, &otra[0][1..]).is_none() && suma(&mut [], 0, &otra[0]).is_none());
}
/// Lo que se ve durante unos segundos, a 12 imágenes por segundo.
fn rato(quien: u64, n: usize, mut t: impl FnMut(usize, &mut Azar) -> Toma) -> bool {
    let (p, mut v, mut a) = (persona(quien), Mirada::default(), Azar(quien + 50));
    (0..n).any(|i| {
        con(&pinta(&p, &t(i, &mut a)), |g, m, t| v.mira(g, m, t, 1000 + i as u64 * 83));
        v.parpadeo(1000 + i as u64 * 83)
    })
}
#[test]
fn ve_parpadear() {
    let quieto = |i: usize, a: &mut Azar, ojos: f32| Toma { x: 320.0 + (i as f32 / 9.0).sin() * 4.0 + a.de(-0.5, 0.5), y: 200.0 + a.de(-0.5, 0.5), ojos, s: a.n(), ..Toma::default() };
    let parpadea = |i: usize| match i % 30 { 14 => 0.45, 15 | 16 => 0.0, 17 => 0.5, _ => 1.0 };
    let si = (0..20).filter(|q| rato(*q, 30, |i, a| quieto(i, a, parpadea(i)))).count();
    // una foto en la mano: se mueve, se tuerce y se acerca, pero no parpadea
    let foto = (0..20).filter(|q| rato(*q, 60, |i, a| { let t = i as f32 / 5.0; Toma { x: 320.0 + t.sin() * 14.0, y: 200.0 + (t * 1.3).cos() * 9.0, d: 64.0 + (t * 0.7).sin() * 5.0, giro: (t * 0.9).sin() * 0.08, fuerza: 0.85 + 0.1 * (t * 2.0).sin(), s: a.n(), ..Toma::default() } })).count();
    let cerrados = (0..10).filter(|q| rato(*q, 40, |i, a| quieto(i, a, if i > 15 { 0.0 } else { 1.0 }))).count();
    println!("parpadeos vistos: {si} de 20; en una foto: {foto} de 20; ojos que se cierran y no se abren: {cerrados} de 10");
    assert!(si >= 17 && foto == 0 && cerrados == 0);
}
#[test]
fn registrar() {
    let (mut a, mut al, mut o, mut pasos) = (Azar(8), Alta::default(), vec![0; MUESTRAS * N], vec![]);
    let mut mira = |al: &mut Alta, quien: u64, t: Toma, ms: u64| {
        let p = pinta(&persona(quien), &t);
        let Some(c) = encuentra(&p) else { return None };
        let r = crate::rasgos::describe(Gris::nueva(&p, W, H).unwrap(), &c);
        Some(al.mira(&c, W as i32, H as i32, &r, &mut o, ms))
    };
    let en = |x, y, d| Toma { x, y, d, ..Toma::default() };
    assert_eq!([en(120.0, 200.0, 60.0), en(320.0, 200.0, 40.0), en(320.0, 180.0, 138.0)].map(|t| mira(&mut al, 3, t, 0)), [Some(Paso::Centrate), Some(Paso::Acercate), Some(Paso::Alejate)]);
    for i in 0..200 {
        let mut t = toma(&mut a, 0.3);
        t.lado = [0.0, 0.25, -0.25, 0.1][al.postura().min(3)];
        pasos.push(mira(&mut al, 3, t, 1000 + i * 100));
        if i == 30 { assert!((0..5).all(|k| mira(&mut al, 16, en(320.0, 200.0, 64.0), 4000 + k) == Some(Paso::OtraCara))) }
        if al.acabada() { break }
    }
    println!("registrada en {} imagenes", pasos.len());
    assert!(al.acabada() && pasos.len() < 150 && haz(&o, &mut vec![0; TOPE]).is_some());
}
