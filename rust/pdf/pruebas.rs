//! Pruebas en el Mac: PDF hechos aquí (tablas clásicas, en flujo, con flujos de objetos y rotos), rellenar, poner notas y
//! firmar, guardar y volver a abrir. Con `RU_PDF_SALIDA=carpeta` deja además los PDF guardados, para que
//! `tools/pruebas/pdf/prueba.sh` los compruebe con PDFKit (Vista Previa).
use crate::documento::Documento;
use crate::firma::{Firma, Punto};
use crate::formulario::{self, Tipo};
use crate::inflar::{datos_flujo, inflar};
use crate::notas::{self, Contenido, Nota};
use crate::objeto::{Dic, Lector, Obj};
use crate::texto;
use std::vec::Vec;

/// Un PDF con tabla clásica: los objetos van numerados desde 1 y el catálogo es el 1.
fn arma(objs: &[&[u8]]) -> Vec<u8> {
    let mut b = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut pos = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        pos.push(b.len());
        b.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        b.extend_from_slice(o);
        b.extend_from_slice(b"\nendobj\n");
    }
    let x = b.len();
    b.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", objs.len() + 1).as_bytes());
    for p in pos {
        b.extend_from_slice(format!("{p:010} 00000 n\r\n").as_bytes());
    }
    b.extend_from_slice(format!("trailer\n<</Size {} /Root 1 0 R /ID [<0102> <0102>]>>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    b
}

/// Formulario de prueba: texto (con acentos y DA automática), peine de 9 casillas, multilínea, casilla, dos opciones,
/// desplegable y lista; una página A4 girada si `giro`.
fn formulario_prueba(giro: i32) -> Vec<u8> {
    let pagina = format!(
        "<</Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Rotate {giro} /Resources <</Font <</F1 14 0 R>>>> /Contents 3 0 R /Annots [5 0 R 6 0 R 7 0 R 8 0 R 10 0 R 11 0 R 12 0 R 13 0 R]>>"
    );
    arma(&[
        b"<</Type /Catalog /Pages 2 0 R /AcroForm <</Fields [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 12 0 R 13 0 R] /DA (/Helv 0 Tf 0 g) /DR <</Font <</Helv 14 0 R>>>> /XFA [(x) 15 0 R]>>>>",
        b"<</Type /Pages /Kids [4 0 R] /Count 1>>",
        b"<</Length 43>>\nstream\nBT /F1 12 Tf 72 780 Td (Cuestionario) Tj ET\nendstream",
        pagina.as_bytes(),
        b"<</Type /Annot /Subtype /Widget /FT /Tx /T (nombre) /TU (Nombre y apellidos) /Rect [100 700 400 720] /P 4 0 R /MK <</BC [0 0 1] /BG [0.9 0.9 1]>>>>",
        b"<</Type /Annot /Subtype /Widget /FT /Tx /T (nif) /Ff 16777216 /MaxLen 9 /Rect [100 660 280 680] /P 4 0 R /DA (/Helv 0 Tf 0 0 0.5 rg)>>",
        b"<</Type /Annot /Subtype /Widget /FT /Tx /T (observaciones) /Ff 4096 /DA (/Helv 10 Tf 0 g) /Rect [100 560 500 640] /P 4 0 R>>",
        b"<</Type /Annot /Subtype /Widget /FT /Btn /T (acepto) /V /Off /AS /Off /Rect [100 520 115 535] /P 4 0 R /AP <</N <</Si 16 0 R /Off 17 0 R>>>>>>",
        b"<</FT /Btn /Ff 49152 /T (sexo) /V /Off /Kids [10 0 R 11 0 R]>>",
        b"<</Type /Annot /Subtype /Widget /Parent 9 0 R /AS /Off /Rect [100 480 115 495] /AP <</N <</M 16 0 R /Off 17 0 R>>>>>>",
        b"<</Type /Annot /Subtype /Widget /Parent 9 0 R /AS /Off /Rect [150 480 165 495] /AP <</N <</F 16 0 R /Off 17 0 R>>>>>>",
        b"<</Type /Annot /Subtype /Widget /FT /Ch /Ff 131072 /T (provincia) /Opt [(Madrid) (M\\341laga) [(HH) (Hamburgo)]] /Rect [100 440 300 460] /P 4 0 R /DA (/TiRo 11 Tf 0 g)>>",
        b"<</Type /Annot /Subtype /Widget /FT /Ch /T (idioma) /Opt [(Espa\\361ol) (Deutsch) (English)] /Rect [100 360 300 420] /P 4 0 R>>",
        b"<</Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding>>",
        b"<</Length 0>>\nstream\n\nendstream",
        b"<</Type /XObject /Subtype /Form /BBox [0 0 15 15] /Length 14>>\nstream\n0 0 15 15 re f\nendstream",
        b"<</Type /XObject /Subtype /Form /BBox [0 0 15 15] /Length 0>>\nstream\n\nendstream",
    ])
}

/// Cada entrada de la tabla nueva tiene que apuntar a `n g obj` de verdad.
fn tablas_bien(b: &[u8]) {
    let d = Documento::abre(b.to_vec()).expect("se abre");
    assert!(!d.rehecho, "las tablas guardadas tienen que valer sin rehacerlas");
    for (n, l) in d.lugares_todos() {
        if let crate::documento::Lugar::Archivo(p, _) = l {
            let mut lec = Lector::nuevo(b, p);
            assert_eq!(lec.entero(), Some(n as i64), "objeto {n} en {p}");
        }
    }
}

fn salida(nombre: &str, b: &[u8]) {
    if let Ok(dir) = std::env::var("RU_PDF_SALIDA") {
        std::fs::write(format!("{dir}/{nombre}"), b).unwrap();
    }
}

#[test]
fn numeros_y_objetos() {
    let mut l = Lector::nuevo(b"<< /A 1 /B -2.5 /C [true null (a\\(b\\)c) <414> /N#20x] /D 3 0 R /E .5 /F --4 >>", 0);
    let o = l.objeto().unwrap();
    let d = o.como_dic().unwrap();
    assert_eq!(d.get(b"A"), Some(&Obj::Entero(1)));
    assert_eq!(d.num(b"B"), Some(-2.5));
    let c = d.get(b"C").unwrap().como_lista().unwrap();
    assert_eq!(c[2], Obj::Cadena(b"a(b)c".to_vec()));
    assert_eq!(c[3], Obj::Cadena(b"A@".to_vec()));
    assert_eq!(c[4], Obj::Nombre(b"N x".to_vec()));
    assert_eq!(d.get(b"D"), Some(&Obj::Ref(3, 0)));
    assert_eq!(d.num(b"E"), Some(0.5));
    assert_eq!(d.get(b"F"), Some(&Obj::Entero(4)));
    // escribir y volver a leer da lo mismo
    let mut b = Vec::new();
    crate::escribir::escribe(&mut b, &o);
    assert_eq!(Lector::nuevo(&b, 0).objeto().unwrap(), o);
    let mut n = Vec::new();
    for v in [0.0, 12.0, -3.25, 0.12345, 1e-9, -0.00004] {
        n.clear();
        crate::escribir::num(&mut n, v);
        n.push(b' ');
    }
    let mut n = Vec::new();
    crate::escribir::num(&mut n, -3.25);
    assert_eq!(n, b"-3.25");
    n.clear();
    crate::escribir::num(&mut n, 0.12345);
    assert_eq!(n, b"0.1235");
}

#[test]
fn descomprimir() {
    let dinamico = include_bytes!("../../tools/pruebas/pdf/z_dinamico.bin");
    let esperado: Vec<u8> = (0..200).flat_map(|i| format!("linea {i} del flujo de prueba con algo de texto repetido\n").into_bytes()).collect();
    let (v, ok) = inflar(dinamico, 1 << 20);
    assert!(ok);
    assert_eq!(v, esperado);
    let (v, ok) = inflar(include_bytes!("../../tools/pruebas/pdf/z_fijo.bin"), 1 << 20);
    assert!(ok);
    assert_eq!(v, b"hola ".repeat(50));
    let (v, ok) = inflar(include_bytes!("../../tools/pruebas/pdf/z_guardado.bin"), 1 << 20);
    assert!(ok);
    assert_eq!(v, (0..3000).map(|i| ((i * 7) % 26 + 97) as u8).collect::<Vec<u8>>());
    // cortado: da lo que pueda, sin colgarse
    let (v, ok) = inflar(&dinamico[..300], 1 << 20);
    assert!(!ok && !v.is_empty() && esperado.starts_with(&v));
    // basura
    for i in 0..200u32 {
        let b: Vec<u8> = (0..64).map(|j| (i.wrapping_mul(2654435761).wrapping_add(j * 40503) >> 13) as u8).collect();
        let _ = inflar(&b, 1 << 16);
    }
    // predictor PNG "arriba" (el de las tablas en flujo)
    let d = Dic::nuevo().con(b"Predictor", Obj::Entero(12)).con(b"Columns", Obj::Entero(3));
    let v = crate::inflar::predictor(vec![2, 1, 2, 3, 2, 1, 1, 1], Some(&d));
    assert_eq!(v, vec![1, 2, 3, 2, 3, 4]);
    let f = Dic::nuevo().con(b"Filter", Obj::nombre(b"ASCIIHexDecode"));
    assert_eq!(datos_flujo(&f, b"48 6F6c61>", 100).unwrap(), b"Hola");
    let f = Dic::nuevo().con(b"Filter", Obj::nombre(b"ASCII85Decode"));
    assert_eq!(datos_flujo(&f, b"87cURD]i,\"Ebo7~>", 100).unwrap(), b"Hello World");
}

#[test]
fn textos() {
    assert_eq!(texto::de_pdf(b"M\xe1laga \x80"), "Málaga •");
    assert_eq!(texto::de_pdf(b"\xfe\xff\x00J\x04\x10"), "JА");
    assert_eq!(texto::a_pdf("Málaga"), b"M\xe1laga");
    assert_eq!(texto::a_pdf("€"), b"\xa0");
    assert_eq!(texto::a_pdf("Ω"), b"\xfe\xff\x03\xa9");
    assert_eq!(texto::a_winansi("Peña € ✓"), b"Pe\xf1a \x80 ?");
    let l = texto::parte("uno dos tres cuatro", texto::Letra::Helvetica, 10.0, 40.0);
    assert!(l.len() >= 2 && l.iter().all(|x| texto::Letra::Helvetica.mide(x, 10.0) <= 40.0));
    assert_eq!(texto::Letra::parecida(b"TimesNewRomanPS-BoldMT"), texto::Letra::TimesNegrita);
    assert_eq!(texto::Letra::parecida(b"Cour"), texto::Letra::Courier);
}

#[test]
fn rellenar_y_guardar() {
    for giro in [0, 90] {
        let original = formulario_prueba(giro);
        let mut d = Documento::abre(original.clone()).unwrap();
        assert_eq!(d.paginas().len(), 1);
        assert!(formulario::es_xfa(&mut d));
        let c = formulario::campos(&mut d);
        let nombres: Vec<&str> = c.iter().map(|c| c.nombre.as_str()).collect();
        assert_eq!(nombres, ["nombre", "nif", "observaciones", "acepto", "sexo", "provincia", "idioma"]);
        assert_eq!(c[0].ayuda, "Nombre y apellidos");
        assert!(c[1].peine());
        assert!(c[2].multilinea());
        assert_eq!(c[3].tipo, Tipo::Casilla);
        assert_eq!(c[3].widgets[0].encendido, b"Si");
        assert_eq!(c[4].tipo, Tipo::Opcion);
        assert_eq!(c[4].widgets.len(), 2);
        assert_eq!(c[4].widgets[1].pagina, 0);
        assert_eq!(c[5].tipo, Tipo::Desplegable);
        assert_eq!(c[5].opciones[1].1, "Málaga");
        assert_eq!(c[5].opciones[2], ("HH".into(), "Hamburgo".into()));
        assert_eq!(c[6].tipo, Tipo::Lista);
        assert!(formulario::pon_texto(&mut d, &c[0], "José Peña Ibáñez"));
        assert!(formulario::pon_texto(&mut d, &c[1], "12345678Z y más"));
        assert!(formulario::pon_texto(&mut d, &c[2], "Primera línea muy larga que no cabe en el ancho del campo y se tiene que partir.\nSegunda."));
        assert!(formulario::pon_marca(&mut d, &c[3], 0, true));
        assert!(formulario::pon_marca(&mut d, &c[4], 1, true));
        assert!(formulario::pon_texto(&mut d, &c[5], "Hamburgo"));
        assert!(formulario::pon_opcion(&mut d, &c[6], 1));
        let b = crate::escribir::guarda(&mut d);
        assert!(b.starts_with(&original), "el original queda intacto delante");
        tablas_bien(&b);
        salida(&format!("formulario-{giro}.pdf"), &b);
        let mut d = Documento::abre(b).unwrap();
        assert!(!formulario::es_xfa(&mut d), "se quita el XFA al rellenar");
        let c = formulario::campos(&mut d);
        assert_eq!(formulario::texto(&mut d, &c[0]), "José Peña Ibáñez");
        assert_eq!(formulario::texto(&mut d, &c[1]), "12345678Z", "como mucho 9 letras");
        assert!(formulario::marcada(&mut d, &c[3], 0));
        assert!(!formulario::marcada(&mut d, &c[4], 0) && formulario::marcada(&mut d, &c[4], 1));
        assert_eq!(formulario::texto(&mut d, &c[5]), "Hamburgo");
        let v = d.obj(c[5].obj);
        assert_eq!(v.como_dic().unwrap().get(b"V"), Some(&Obj::Cadena(b"HH".to_vec())), "en la lista se guarda el valor");
        assert_eq!(formulario::texto(&mut d, &c[6]), "Deutsch");
        // la apariencia del nombre lleva el texto en WinAnsi y la letra
        let w = d.obj(c[0].widgets[0].obj);
        let ap = w.como_dic().unwrap().get(b"AP").unwrap().como_dic().unwrap().get(b"N").unwrap().clone();
        let Obj::Flujo(fd, datos) = d.resuelve(&ap) else { panic!("apariencia") };
        assert!(datos.windows(32).any(|x| x == b"4A6F73E9205065F161204962E1F1657A"), "en WinAnsi");
        assert!(fd.get(b"Resources").is_some());
        if giro == 0 {
            assert!(fd.get(b"Matrix").is_none());
        }
        // desmarcar la casilla
        assert!(formulario::pon_marca(&mut d, &c[3], 0, false));
        assert!(!formulario::marcada(&mut d, &c[3], 0));
    }
}

#[test]
fn notas_y_firma() {
    let mut f = Firma::default();
    for t in 0..3 {
        for i in 0..40 {
            let x = t * 300 + i * 6;
            let y = 100 + ((i * 37 + t * 11) % 60) - 30;
            f.punto(i == 0, Punto { x, y, p: (60 + i * 4) as u8 });
        }
    }
    f.punto(true, Punto { x: 950, y: 40, p: 120 });
    let t = f.a_texto();
    assert_eq!(Firma::de_texto(&t), Some(f.clone()));
    assert!(Firma::de_texto(b"otra cosa").is_none());
    let mut px = vec![0u32; 200 * 80];
    f.pinta(&mut px, 200, 80, 0xff0000ff);
    assert!(px.iter().filter(|&&p| p != 0).count() > 200);
    let pdf = f.a_pdf(150.0, 60.0, b"0 0 1 RG");
    assert!(pdf.windows(2).filter(|w| w == b" c").count() > 100);
    for giro in [0, 90] {
        let mut d = Documento::abre(formulario_prueba(giro)).unwrap();
        let n1 = Nota { pagina: 0, u: 0.1, v: 0.5, ancho: 0.3, contenido: Contenido::Texto("Hola, Tony\nsegunda línea".into(), 12.0) };
        let n2 = Nota { pagina: 0, u: 0.5, v: 0.6, ancho: 0.03, contenido: Contenido::Marca(true) };
        let n3 = Nota { pagina: 0, u: 0.55, v: 0.8, ancho: 0.3, contenido: Contenido::Firma(f.clone()) };
        for (i, n) in [&n1, &n2, &n3].iter().enumerate() {
            assert!(notas::pon(&mut d, n, i as u32, [2026, 12, 15, 9, 30, 0]).is_some());
        }
        // el rectángulo, de vuelta a la página vista, es donde se pidió
        let (r, _, _) = notas::rectangulo(&mut d, &n3);
        let (u0, v0) = d.de_pdf(0, r[0], r[1]);
        let (u1, v1) = d.de_pdf(0, r[2], r[3]);
        assert!((u0.min(u1) - 0.55).abs() < 1e-6 && (v0.min(v1) - 0.8).abs() < 1e-6);
        let b = crate::escribir::guarda(&mut d);
        tablas_bien(&b);
        salida(&format!("notas-{giro}.pdf"), &b);
        let mut d = Documento::abre(b).unwrap();
        let p = d.obj(d.paginas()[0]);
        let a = d.lista(p.como_dic().unwrap().get(b"Annots"));
        assert_eq!(a.len(), 11);
        assert_eq!(notas::fecha_pdf([2026, 1, 5, 9, 3, 0]), b"D:20260105090300");
        // al volver a abrirlo, las tres están, con lo que son; la firma se quita y el texto se mueve
        let original = crate::escribir::guarda(&mut d);
        let mut d = Documento::abre(original.clone()).unwrap();
        let pr = notas::previas(&mut d);
        let clases: Vec<_> = pr.iter().map(|p| p.clase).collect();
        assert_eq!(clases, [notas::Clase::Texto, notas::Clase::Marca(true), notas::Clase::Firma], "giro {giro}");
        assert_eq!((pr[0].texto.as_str(), pr[0].tam), ("Hola, Tony\nsegunda línea", 12.0));
        let [u, v, ..] = notas::se_ve(&mut d, 0, pr[2].rect);
        assert!((u - 0.55).abs() < 1e-6 && (v - 0.8).abs() < 1e-6, "la firma se ve donde se puso: {u} {v}");
        let ancho = notas::se_ve(&mut d, 0, pr[0].rect)[2];
        notas::quita(&mut d, pr[2].pagina, pr[2].obj);
        let r = notas::movido(&mut d, 0, pr[0].rect, 0.2, 0.3, ancho);
        notas::recoloca(&mut d, pr[0].obj, r);
        let b = crate::escribir::guarda(&mut d);
        tablas_bien(&b);
        assert!(b.starts_with(&original), "lo de antes sigue entero dentro");
        salida(&format!("notas-quitadas-{giro}.pdf"), &b);
        let mut d = Documento::abre(b).unwrap();
        let pr = notas::previas(&mut d);
        assert_eq!(pr.len(), 2);
        let [u, v, w, _] = notas::se_ve(&mut d, 0, pr[0].rect);
        assert!((u - 0.2).abs() < 1e-6 && (v - 0.3).abs() < 1e-6 && (w - ancho).abs() < 1e-6, "el texto, movido: {u} {v} {w}");
        let p = d.obj(d.paginas()[0]);
        assert_eq!(d.lista(p.como_dic().unwrap().get(b"Annots")).len(), 10);
    }
}

#[test]
fn tabla_en_flujo_y_flujo_de_objetos() {
    // los objetos 2 y 3 dentro de un flujo de objetos (sin comprimir); tabla en flujo con predictor PNG "arriba"
    let mut b = b"%PDF-1.5\n".to_vec();
    let o1 = b.len();
    b.extend_from_slice(b"1 0 obj\n<</Type /Catalog /Pages 2 0 R>>\nendobj\n");
    let (a, c) = (&b"<</Type /Pages /Kids [3 0 R] /Count 1>> "[..], &b"<</Type /Page /Parent 2 0 R /MediaBox [0 0 200 100]>>"[..]);
    let cab = format!("2 0 3 {} ", a.len());
    let dentro = [cab.as_bytes(), a, c].concat();
    let o4 = b.len();
    b.extend_from_slice(format!("4 0 obj\n<</Type /ObjStm /N 2 /First {} /Length {}>>\nstream\n", cab.len(), dentro.len()).as_bytes());
    b.extend_from_slice(&dentro);
    b.extend_from_slice(b"\nendstream\nendobj\n");
    let o5 = b.len();
    let filas: Vec<[u8; 4]> = vec![[0, 0, 0, 0], [1, 0, o1 as u8, 0], [2, 0, 4, 0], [2, 0, 4, 1], [1, 0, o4 as u8, 0], [1, 0, o5 as u8, 0]];
    let mut datos = Vec::new();
    let mut previa = [0u8; 4];
    for f in &filas {
        datos.push(2);
        for i in 0..4 {
            datos.push(f[i].wrapping_sub(previa[i]));
        }
        previa = *f;
    }
    b.extend_from_slice(
        format!(
            "5 0 obj\n<</Type /XRef /Size 6 /W [1 2 1] /Root 1 0 R /DecodeParms <</Predictor 12 /Columns 4>> /Filter /FlateDecode /Length {}>>\nstream\n",
            datos.len() + 11
        )
        .as_bytes(),
    );
    // zlib con un bloque guardado tal cual (sin comprimir) y la suma de comprobación al final
    b.extend_from_slice(&[0x78, 0x01, 1, datos.len() as u8, 0, !(datos.len() as u8), 0xff]);
    b.extend_from_slice(&datos);
    b.extend_from_slice(&[0, 0, 0, 0]);
    b.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{o5}\n%%EOF\n").as_bytes());
    assert!(o5 < 256);
    let mut d = Documento::abre(b.clone()).unwrap();
    assert!(d.tabla_en_flujo && !d.rehecho);
    assert_eq!(d.paginas(), &[3]);
    assert_eq!(d.tamano_visto(0), (200.0, 100.0));
    let n = Nota { pagina: 0, u: 0.1, v: 0.1, ancho: 0.5, contenido: Contenido::Texto("hola".into(), 10.0) };
    notas::pon(&mut d, &n, 1, [2026, 12, 15, 0, 0, 0]).unwrap();
    let g = crate::escribir::guarda(&mut d);
    assert!(g.starts_with(&b));
    let mut e = Documento::abre(g.clone()).unwrap();
    assert!(e.tabla_en_flujo && !e.rehecho);
    let p = e.obj(3);
    assert_eq!(e.lista(p.como_dic().unwrap().get(b"Annots")).len(), 1);
    salida("en-flujo.pdf", &g);
}

#[test]
fn documento_roto() {
    // tabla con posiciones falsas: se rehace buscando los objetos
    let mut b = formulario_prueba(0);
    let x = crate::objeto::busca(&b, b"xref\n0 ", 0).unwrap();
    for c in &mut b[x + 40..x + 200] {
        if c.is_ascii_digit() {
            *c = b'1';
        }
    }
    let mut d = Documento::abre(b.clone()).unwrap();
    assert!(d.rehecho);
    let c = formulario::campos(&mut d);
    assert_eq!(c.len(), 7);
    formulario::pon_texto(&mut d, &c[0], "roto");
    let g = crate::escribir::guarda(&mut d);
    let mut e = Documento::abre(g).unwrap();
    assert!(!e.rehecho, "la tabla nueva es completa");
    let c = formulario::campos(&mut e);
    assert_eq!(formulario::texto(&mut e, &c[0]), "roto");
    // sin xref ni trailer
    let mut b = formulario_prueba(0);
    let x = crate::objeto::busca(&b, b"xref\n", 0).unwrap();
    b.truncate(x);
    let mut d = Documento::abre(b).unwrap();
    assert!(d.rehecho);
    assert_eq!(formulario::campos(&mut d).len(), 7);
    // cosas que no son PDF o están vacías
    assert!(Documento::abre(Vec::new()).is_none());
    assert!(Documento::abre(b"%PDF-1.4\nnada".to_vec()).is_none());
    for corte in [20, 200, 900, 1500] {
        let b = formulario_prueba(0);
        let _ = Documento::abre(b[..corte].to_vec()).map(|mut d| formulario::campos(&mut d).len());
    }
}

/// Con `RU_PDF_ENTRADA=archivo.pdf`: rellena cada campo de un formulario hecho por otro programa (en `prueba.sh`, uno de
/// PDFKit) y lo deja en `RU_PDF_SALIDA/de-fuera.pdf`.
#[test]
fn formulario_de_fuera() {
    let Ok(f) = std::env::var("RU_PDF_ENTRADA") else { return };
    let mut d = Documento::abre(std::fs::read(f).unwrap()).expect("se abre");
    let c = formulario::campos(&mut d);
    assert!(!c.is_empty(), "tiene campos");
    let mut marcadas = std::collections::BTreeSet::new();
    for x in &c {
        let ok = match x.tipo {
            Tipo::Texto => formulario::pon_texto(&mut d, x, "Fluxá Ñandú"),
            Tipo::Casilla => formulario::pon_marca(&mut d, x, 0, true),
            Tipo::Opcion => marcadas.insert(x.nombre.clone()) && formulario::pon_marca(&mut d, x, x.widgets.len() - 1, true),
            Tipo::Desplegable | Tipo::Lista => formulario::pon_opcion(&mut d, x, 1),
            _ => true,
        };
        assert!(ok, "{} {:?}", x.nombre, x.tipo);
        println!("campo {} {:?} {} sitios", x.nombre, x.tipo, x.widgets.len());
    }
    let n = Nota { pagina: 0, u: 0.6, v: 0.85, ancho: 0.3, contenido: Contenido::Texto("Firmado en Wedel".into(), 11.0) };
    notas::pon(&mut d, &n, 7, [2026, 12, 15, 10, 0, 0]).unwrap();
    let b = crate::escribir::guarda(&mut d);
    tablas_bien(&b);
    salida("de-fuera.pdf", &b);
}
