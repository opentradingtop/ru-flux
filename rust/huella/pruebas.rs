use crate::datos::{Datos, MARCA, TABLAS};
use crate::guion::{sigue, Mal, INICIO, LECTURA, MAYOR, Paso};
use crate::imagen::{aclara, arma, Imagen, Taller, ALTO, CAMINO, PARECIDOS, SITIOS};
use crate::lineas::{Toma, ANCHO, CABEN, LINEA, POCAS};
use crate::mentira::{onda, Averia, Lector, Pasada};

fn archivo() -> Vec<u8> {
    let mut v = MARCA.to_vec();
    v.extend([1, TABLAS.len() as u8]);
    for (id, n) in TABLAS { v.extend([id, 0, n as u8, (n >> 8) as u8]); v.extend((0..n).map(|k| k as u8 ^ id)) }
    v
}
const NORMAL: Pasada = Pasada { de: 110, a: 110, al_reves: false, largo: 300 };
fn pasa(p: Pasada) -> (Toma, Vec<u8>) {
    let (a, mut l) = (archivo(), Lector::nuevo(p));
    let d = Datos::de(&a).unwrap();
    assert_eq!(sigue(&mut l, &d, INICIO), Ok(0));
    assert!(!l.armado());
    assert_eq!(sigue(&mut l, &d, LECTURA), Ok(0));
    assert!(l.armado());
    lee(&mut l)
}
fn lee(l: &mut Lector) -> (Toma, Vec<u8>) {
    let (mut t, mut mem, mut b) = (Toma::default(), vec![0; CABEN * LINEA], vec![0; LINEA * 32]);
    for _ in 0..4000 {
        let n = l.lineas(&mut b);
        if t.mete(&b[..n], &mut mem) { mem.truncate(t.n * LINEA); return (t, mem) }
    }
    panic!("no se acaba");
}
fn monta(l: &[u8]) -> (Option<Imagen>, Vec<u8>) {
    let (mut a, mut b, mut c, mut o) = (vec![0; PARECIDOS], vec![0; CAMINO], vec![0; SITIOS], vec![0; ALTO * ANCHO]);
    let i = arma(l, &mut Taller { parecidos: &mut a, camino: &mut b, sitios: &mut c }, &mut o);
    (i, o)
}
/// Lo que se aparta la imagen del dedo inventado, de media, con el mejor desplazamiento.
fn diferencia(i: &Imagen, o: &[u8]) -> i64 {
    (-15i64..=15).map(|d| {
        let (mut s, mut n) = (0, 0);
        for y in 16..i.alto.min(298) as i64 - 4 {
            for x in 0..ANCHO as i64 { s += (o[y as usize * ANCHO + x as usize] as i64 - onda(x, (y + d) * 256)).abs(); n += 1 }
        }
        s / n
    }).min().unwrap()
}

#[test]
fn el_archivo_tiene_que_estar_entero() {
    let a = archivo();
    let d = Datos::de(&a).unwrap();
    assert!(TABLAS.iter().all(|(id, n)| d.tabla(*id).unwrap().len() == *n as usize && d.tabla(*id).unwrap()[0] == *id));
    assert!(d.tabla(19).is_none());
    assert!(Datos::de(&a[..a.len() - 1]).is_none() && Datos::de(&a[1..]).is_none() && Datos::de(b"RUHUELLA").is_none() && Datos::de(&[]).is_none());
    let mut mas = a.clone(); mas.push(0);
    assert!(Datos::de(&mas).is_none());
    let mut otra = a.clone(); otra[10] = 7; // la tabla 0 dice ser la 7
    assert!(Datos::de(&otra).is_none());
}
/// Con `RU_VFS5011=archivo`, que el de verdad se entienda.
#[test]
fn el_archivo_de_verdad() {
    if let Ok(a) = std::env::var("RU_VFS5011") { assert!(Datos::de(&std::fs::read(a).unwrap()).is_some()); println!("archivo de verdad: bien") }
}
#[test]
fn los_guiones_piden_lo_que_hay() {
    for g in [INICIO, LECTURA] {
        for p in g {
            match p { Paso::Tabla(t) => assert!(TABLAS.iter().any(|x| x.0 == *t)), Paso::Sobra(n) => assert!(*n as usize <= MAYOR), _ => {} }
        }
    }
    assert!(TABLAS.iter().all(|t| INICIO.contains(&Paso::Tabla(t.0)) != LECTURA.contains(&Paso::Tabla(t.0))));
}
#[test]
fn si_no_contesta_dice_donde() {
    let a = archivo();
    let d = Datos::de(&a).unwrap();
    for id in [0u8, 5, 13, 18] {
        let paso = INICIO.iter().position(|p| *p == Paso::Tabla(id)).unwrap() + 2;
        let mut l = Lector::nuevo(NORMAL);
        l.averia = Averia::Callado(id);
        assert_eq!(sigue(&mut l, &d, INICIO), Err((paso, Mal::Callado)));
        if id == 0 { continue } // de esa da igual lo que diga
        let mut l = Lector::nuevo(NORMAL);
        l.averia = Averia::DiceNo(id);
        assert_eq!(sigue(&mut l, &d, INICIO), Err((paso, Mal::DiceNo(2, [0x5A, 0xA5]))));
    }
}
#[test]
fn a_velocidad_fija_sale_el_dedo() {
    for v in [90, 128, 200, 400, 700] {
        let (t, l) = pasa(Pasada { de: v, a: v, ..NORMAL });
        assert!(t.n >= 60, "{v}: {t:?}");
        let (i, o) = monta(&l);
        let i = i.unwrap();
        assert!(!i.al_reves && i.opuestas && i.parecido > 800, "{v}: {i:?}");
        assert!((270..=315).contains(&i.alto), "{v}: {i:?}");
        assert!(diferencia(&i, &o) < 40, "{v}: {i:?} {}", diferencia(&i, &o));
    }
}
#[test]
fn cambiando_de_velocidad_tambien() {
    for (de, a) in [(90, 260), (260, 90), (400, 110)] {
        let (_, l) = pasa(Pasada { de, a, ..NORMAL });
        let (i, o) = monta(&l);
        let i = i.unwrap();
        assert!(i.parecido > 750 && (270..=315).contains(&i.alto), "{de}-{a}: {i:?}");
        assert!(diferencia(&i, &o) < 40, "{de}-{a}: {i:?} {}", diferencia(&i, &o));
    }
}
#[test]
fn al_reves_sale_igual() {
    let (_, l) = pasa(Pasada { al_reves: true, ..NORMAL });
    let (i, o) = monta(&l);
    let i = i.unwrap();
    assert!(i.al_reves && i.parecido > 800, "{i:?}");
    assert!(diferencia(&i, &o) < 25, "{i:?} {}", diferencia(&i, &o));
}
#[test]
fn dos_lecturas_seguidas() {
    let (a, mut l) = (archivo(), Lector::nuevo(NORMAL));
    let d = Datos::de(&a).unwrap();
    sigue(&mut l, &d, INICIO).unwrap();
    for _ in 0..3 {
        assert_eq!(sigue(&mut l, &d, LECTURA), Ok(0));
        assert!(lee(&mut l).0.n >= POCAS);
    }
}
#[test]
fn sin_dedo_no_empieza_y_lo_raro_no_rompe() {
    let (mut t, mut mem) = (Toma::default(), vec![0; CABEN * LINEA]);
    assert!(!t.mete(&[128; LINEA * 300], &mut mem) && !t.empezada() && t.n == 0);
    assert!(!t.mete(&[7; 100], &mut mem)); // ni una línea entera
    assert!(monta(&[]).0.is_none() && monta(&vec![90; LINEA * 500]).0.is_none());
    // ruido puro: puede no salir imagen, pero no se rompe nada
    let mut s = 1u32;
    for n in [60, 61, 500, CABEN, CABEN + 9] {
        let l: Vec<u8> = (0..n * LINEA).map(|_| { s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (s >> 24) as u8 }).collect();
        if let Some(i) = monta(&l).0 { assert!(i.alto <= ALTO && i.parecido < 700) }
    }
    // un dedo que no se va: se corta sola
    let (mut t, mut vueltas) = (Toma::default(), 0u32);
    loop {
        let l: Vec<u8> = (0..LINEA * 16).map(|k| if (k / 5 + vueltas as usize) % 2 == 0 { 30 } else { 220 }).collect();
        vueltas += 1;
        if t.mete(&l, &mut mem) { break }
        assert!(vueltas < 10_000);
    }
    assert!(t.n <= CABEN);
}
#[test]
fn se_aclara() {
    let mut v: Vec<u8> = (0..1000).map(|k| 100 + (k % 50) as u8).collect();
    aclara(&mut v);
    assert!(v.contains(&0) && v.contains(&255));
    let mut igual = [77u8; 50];
    aclara(&mut igual);
    assert_eq!(igual, [77; 50]);
}
/// Con `RU_HUELLA=carpeta` deja ahí lo que sale, para verlo (PGM).
#[test]
fn para_mirar() {
    let Ok(d) = std::env::var("RU_HUELLA") else { return };
    for (k, p) in [NORMAL, Pasada { de: 90, a: 260, ..NORMAL }].into_iter().enumerate() {
        let (_, l) = pasa(p);
        let (i, mut o) = monta(&l);
        let n = i.unwrap().alto * ANCHO;
        aclara(&mut o[..n]);
        let mut f = format!("P5 {ANCHO} {} 255\n", n / ANCHO).into_bytes();
        f.extend(&o[..n]);
        std::fs::write(format!("{d}/dedo{k}.pgm"), f).unwrap();
    }
}
/// Con `RU_AJUSTE=1` dice cómo sale cada velocidad.
#[test]
fn tabla_de_ajuste() {
    if std::env::var("RU_AJUSTE").is_err() { return }
    for (de, a) in [(70, 70), (90, 90), (128, 128), (200, 200), (300, 300), (400, 400), (700, 700), (900, 900), (90, 260), (260, 90), (400, 110), (110, 400), (600, 200)] {
        let (t, l) = pasa(Pasada { de, a, ..NORMAL });
        let (i, o) = monta(&l);
        let i = i.unwrap();
        println!("{de:4}-{a:4} lineas {:4} alto {} parecido {} paso {} difer {}", t.n, i.alto, i.parecido, i.paso, diferencia(&i, &o));
    }
}
