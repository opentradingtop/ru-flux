use crate::dibujo::{Lamina, dibuja};
use crate::letras::{Familia, Letras, SUFIJOS};
use crate::ttf::Letra;
use crate::{xml, zip};
use std::vec::Vec;

fn letra(n: &str) -> Vec<u8> { std::fs::read(format!("user/res/letra-{n}.ttf")).unwrap() }
fn todas() -> Letras {
    let mut l = Letras::nuevas();
    for (f, nombre) in ["sans", "serif", "mono"].iter().enumerate() {
        for (k, s) in SUFIJOS.iter().enumerate() {
            assert!(l.pon(f * 4 + k, letra(&format!("{nombre}{s}"))), "{nombre}{s}");
        }
    }
    assert!(l.pon(12, letra("simbolos")));
    l
}

#[test]
fn medidas_como_las_letras_basicas_de_pdf() {
    // Liberation mide lo mismo que Helvetica y Times: los anchos (en milésimas) tienen que coincidir con las tablas de PDF
    let l = todas();
    for c in ' '..='~' {
        let w = (l.ancho(Familia::Sans, false, false, c, 1000.0)).round() as u16;
        assert_eq!(w, ru_pdf::anchos::HELVETICA[c as usize - 32], "Helvetica {c:?}");
        let w = (l.ancho(Familia::Serif, true, false, c, 1000.0)).round() as u16;
        assert_eq!(w, ru_pdf::anchos::TIMES_NEGRITA[c as usize - 32], "Times-Bold {c:?}");
        assert_eq!(l.ancho(Familia::Mono, false, true, c, 1000.0).round(), 600.0);
    }
    for c in "áéíóúñÑüÜ¿¡€".chars() {
        assert!(l.glifo(Familia::Serif, false, true, c).unwrap().1 != 0, "{c}");
    }
    // lo que no tiene la familia sale de la de símbolos
    assert_eq!(l.glifo(Familia::Sans, false, false, '✓').unwrap().0, 12);
    let (sube, baja, linea) = l.medidas(Familia::Sans, 10.0);
    assert!((8.0..10.0).contains(&sube) && (1.5..3.0).contains(&baja) && (11.0..12.0).contains(&linea), "{sube} {baja} {linea}");
}

#[test]
fn contornos_y_dibujo() {
    let a = Letra::abre(letra("sans")).unwrap();
    // la "o" tiene dos contornos cerrados; la "á" es compuesta (a + tilde)
    for c in ['o', 'á', 'H', 'g'] {
        let t = a.contorno(a.glifo(c));
        assert!(t.len() > 3, "{c}");
        let m = dibuja(&t, 48.0 / a.unidades, 0.0);
        let llenos = m.a.iter().filter(|v| **v > 200).count();
        let medios = m.a.iter().filter(|v| (20..200).contains(*v)).count();
        assert!(llenos > 40 && medios > 10, "{c}: {llenos} llenos, {medios} suaves");
    }
    // la "o" a 48 puntos: el centro, vacío; el anillo, lleno
    let m = dibuja(&a.contorno(a.glifo('o')), 48.0 / a.unidades, 0.0);
    assert_eq!(m.a[(m.alto / 2) * m.ancho + m.ancho / 2], 0);
    assert!(m.a[(m.alto / 2) * m.ancho + 2] > 200);
    let caja = a.caja(a.glifo('o')).unwrap();
    assert!((m.ancho as f32 - (caja[2] - caja[0]) * 48.0 / a.unidades).abs() < 3.0);
    // escribir en una lámina
    let mut l = todas();
    let mut px = vec![0xFFFFFFu32; 200 * 60];
    let mut lam = Lamina { px: &mut px, paso: 200, recorte: [0, 0, 200, 60] };
    let mut x = 5.0;
    for c in "Ñandú".chars() {
        l.pinta(&mut lam, Familia::Serif, false, true, c, x, 40.0, 28.0, 0x000000);
        x += l.ancho(Familia::Serif, false, true, c, 28.0);
    }
    let tinta = px.iter().filter(|p| **p != 0xFFFFFF).count();
    assert!(tinta > 400, "{tinta}");
    if let Ok(d) = std::env::var("OFICINA_SALIDA") {
        let mut b = format!("P6 200 60 255\n").into_bytes();
        px.iter().for_each(|p| b.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
        std::fs::write(format!("{d}/letras.ppm"), b).unwrap();
    }
}

#[test]
fn zip_y_xml() {
    let mut z = zip::Zip::default();
    z.pon("mimetype", b"application/vnd.oasis.opendocument.text");
    z.pon("content.xml", "<a>hola &amp; adiós</a>".as_bytes());
    let b = z.fin();
    assert_eq!(zip::indice(&b).len(), 2);
    assert_eq!(zip::saca(&b, "content.xml").unwrap(), "<a>hola &amp; adiós</a>".as_bytes());
    assert_eq!(zip::crc32(b"123456789"), 0xCBF4_3926);
    // uno comprimido de verdad, hecho por el zip del Mac
    let dir = std::env::temp_dir().join(format!("oficina-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.txt"), "lo mismo ".repeat(500)).unwrap();
    let ok = std::process::Command::new("zip").current_dir(&dir).args(["-q", "-9", "t.zip", "t.txt"]).status().map(|s| s.success()).unwrap_or(false);
    if ok {
        let d = std::fs::read(dir.join("t.zip")).unwrap();
        assert!(d.len() < 1000);
        assert_eq!(zip::saca(&d, "t.txt").unwrap(), "lo mismo ".repeat(500).as_bytes());
    }
    let _ = std::fs::remove_dir_all(&dir);

    let p = xml::piezas(r#"<?xml version="1.0"?><!-- nota --><w:p w:val="a &amp; b" x='1'><w:t xml:space="preserve"> A&#233;&#xF1;</w:t><w:br/></w:p>"#);
    assert_eq!(p.len(), 6);
    let xml::Pieza::Abre { nombre, atributos, vacia } = &p[0] else { panic!() };
    assert_eq!((*nombre, *vacia), ("w:p", false));
    assert_eq!(xml::atributo(atributos, "w:val").as_deref(), Some("a & b"));
    assert_eq!(xml::atributo(atributos, "x").as_deref(), Some("1"));
    assert_eq!(xml::atributo(atributos, "val"), None);
    assert_eq!(p[2], xml::Pieza::Texto(" Aéñ".into()));
    assert_eq!(p[4], xml::Pieza::Abre { nombre: "w:br", atributos: "", vacia: true });
    let mut s = String::new();
    xml::escapa(&mut s, "a<b>&\"c\u{1}");
    assert_eq!(s, "a&lt;b&gt;&amp;&quot;c");
}

#[test]
fn comprimir() {
    use crate::encoger::{deflate, zlib};
    use ru_pdf::inflar::{inflar, inflar_crudo};
    let mut muestras: Vec<Vec<u8>> = vec![Vec::new(), b"a".to_vec(), b"abcabcabcabcabcabc".to_vec(), vec![7u8; 100_000]];
    let mut x = 12345u32;
    muestras.push((0..70_000).map(|_| { x = x.wrapping_mul(1103515245).wrapping_add(12345); (x >> 16) as u8 }).collect());
    muestras.push(std::fs::read("rust/oficina/xml.rs").unwrap());
    muestras.push(std::fs::read("user/res/letra-sans.ttf").unwrap());
    for m in &muestras {
        let c = deflate(m);
        let (d, ok) = inflar_crudo(&c, m.len() + 10);
        assert!(ok && d == *m, "{} bytes", m.len());
        let z = zlib(m);
        assert_eq!(inflar(&z, m.len() + 10).0, *m);
    }
    let xml = &muestras[5];
    assert!(deflate(xml).len() * 5 < xml.len() * 2, "{} de {}", deflate(xml).len(), xml.len());
}
