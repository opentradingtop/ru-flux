use crate::doc::*;
use crate::editor::{CTRL, Editor, MAYUS, Pos};
use ru_oficina::letras::{Letras, SUFIJOS};

pub fn letras() -> Letras {
    let mut l = Letras::nuevas();
    for (f, nombre) in ["sans", "serif", "mono"].iter().enumerate() {
        for (k, s) in SUFIJOS.iter().enumerate() {
            assert!(l.pon(f * 4 + k, std::fs::read(format!("user/res/letra-{nombre}{s}.ttf")).unwrap()));
        }
    }
    l.pon(12, std::fs::read("user/res/letra-simbolos.ttf").unwrap());
    l
}
pub fn editor() -> Editor { Editor::nuevo(Documento::nuevo(), letras()) }
fn texto(e: &Editor) -> Vec<String> { e.d.cuerpo.iter().map(|p| p.texto()).collect() }
fn teclea(e: &mut Editor, t: &str) {
    for c in t.chars() {
        match c {
            '\n' => e.tecla(0x28, 10, 0),
            c => e.tecla(0, c as u32, 0),
        };
    }
}

#[test]
fn escribir_borrar_y_deshacer() {
    let mut e = editor();
    teclea(&mut e, "Hola mundo\nSegunda línea");
    assert_eq!(texto(&e), ["Hola mundo", "Segunda línea"]);
    e.tecla(0x2A, 8, CTRL); // borra la palabra
    assert_eq!(texto(&e), ["Hola mundo", "Segunda "]);
    e.tecla(0x4A, 0, CTRL); // al principio
    e.tecla(0x4F, 0, CTRL | MAYUS); // elige "Hola "
    assert_eq!(e.sel(), (Pos { p: 0, i: 0 }, Pos { p: 0, i: 5 }));
    e.tecla(0x05, 2, CTRL); // negrita
    assert!(e.d.fmt(e.d.cuerpo[0].letras[0].f).negrita && !e.d.fmt(e.d.cuerpo[0].letras[5].f).negrita);
    e.tecla(0x4F, 0, 0);
    e.tecla(0x4D, 0, 0);
    e.tecla(0x4C, 0, 0); // Supr al final une los párrafos
    assert_eq!(texto(&e), ["Hola mundoSegunda "]);
    e.deshaz();
    assert_eq!(texto(&e), ["Hola mundo", "Segunda "]);
    e.deshaz();
    assert!(!e.d.fmt(e.d.cuerpo[0].letras[0].f).negrita);
    e.deshaz();
    assert_eq!(texto(&e), ["Hola mundo", "Segunda línea"]);
    e.rehaz();
    e.rehaz();
    assert!(e.d.fmt(e.d.cuerpo[0].letras[0].f).negrita);
    // deshacer va palabra a palabra
    let mut e = editor();
    teclea(&mut e, "una dos tres");
    e.deshaz();
    assert_eq!(texto(&e), ["una dos "]);
}

#[test]
fn listas_titulos_y_tablas() {
    let mut e = editor();
    e.pon_estilo(Estilo::T1);
    teclea(&mut e, "Capítulo\nTexto normal\n");
    assert_eq!(e.d.cuerpo[1].estilo, Estilo::Normal);
    // un título centrado no centra lo que se escribe después
    let mut c = editor();
    c.pon_estilo(Estilo::T1);
    c.cambia_parrafos(|p| p.alin = Alin::Centro);
    teclea(&mut c, "Centrado\nNormal");
    assert_eq!((c.d.cuerpo[0].alin, c.d.cuerpo[1].alin, c.d.cuerpo[1].estilo), (Alin::Centro, Alin::Izq, Estilo::Normal));
    // y la viñeta de una lista centrada va delante del texto
    c.alterna_lista(Lista::Vinetas);
    c.cambia_parrafos(|p| p.alin = Alin::Centro);
    let l = c.q.lineas.iter().find(|l| l.marca.is_some()).unwrap();
    assert!(l.marca.as_ref().unwrap().1 > l.x + 100.0, "la viñeta se queda en el margen");
    e.alterna_lista(Lista::Numeros);
    teclea(&mut e, "uno\ndos\n");
    e.tecla(0x2B, 9, 0); // Tab: un nivel más
    teclea(&mut e, "dos punto uno\n\n\n"); // dos Intro vacíos: sube de nivel y sale de la lista
    assert_eq!(e.d.cuerpo[4].nivel, 1);
    assert_eq!(e.d.cuerpo.last().unwrap().lista, Lista::Nada);
    let marcas: Vec<String> = e.q.lineas.iter().filter_map(|l| l.marca.as_ref().map(|m| m.0.clone())).collect();
    assert_eq!(marcas, ["1.", "2.", "a."]);
    // una tabla de 2 × 3; Tab pasa de celda en celda, y en la última añade una fila
    e.inserta_tabla(2, 3);
    teclea(&mut e, "a");
    for t in ["b", "c", "d", "e", "f", "g"] {
        e.tecla(0x2B, 9, 0);
        teclea(&mut e, t);
    }
    let celdas: Vec<(u16, u16, String)> = e.d.cuerpo.iter().filter_map(|p| p.celda.map(|c| (c.fila, c.col, p.texto()))).collect();
    assert_eq!(celdas.len(), 9);
    assert_eq!(celdas[6], (2, 0, "g".into()));
    assert!(e.d.cuerpo.last().unwrap().celda.is_none(), "detrás de la tabla hay dónde escribir");
    // Retroceso al principio de una celda no la une con la anterior
    e.tecla(0x4A, 0, 0);
    e.tecla(0x2A, 8, 0);
    assert_eq!(e.d.cuerpo.iter().filter(|p| p.celda.is_some()).count(), 9);
    e.tabla_anade(true);
    assert_eq!(e.d.cuerpo.iter().filter(|p| p.celda.is_some()).count(), 12);
    e.tabla_quita(false);
    assert_eq!(e.d.cuerpo.iter().filter(|p| p.celda.is_some()).count(), 8);
    // las rayas de la tabla: 2 filas × (2 horizontales + 5 verticales)
    assert_eq!(e.q.rayas.len(), 2 * (2 + 5));
}

#[test]
fn paginas_cabecera_pie_e_indice() {
    let mut e = editor();
    e.pon_objeto(Objeto::Indice);
    for k in 1..=3 {
        e.tecla(0x28, 0, CTRL);
        e.pon_estilo(Estilo::T1);
        teclea(&mut e, &format!("Parte {k}\n"));
        e.escribe(&"Lorem ipsum dolor sit amet, consectetur adipiscing elit. ".repeat(120));
    }
    assert!(e.q.paginas >= 7, "{} páginas", e.q.paginas);
    let t: Vec<(String, usize)> = e.q.titulos.iter().map(|t| (t.texto.clone(), t.pagina)).collect();
    assert_eq!(t.len(), 3);
    assert_eq!(t[0].1, 1);
    // el índice tiene una línea por título, con el número de su página
    let ind: Vec<usize> = e.q.lineas.iter().filter(|l| l.indice.is_some()).map(|l| l.numero).collect();
    assert_eq!(ind, t.iter().map(|x| x.1 + 1).collect::<Vec<_>>());
    // pie con "Página N de M"
    e.parte = Parte::Pie;
    let p = e.d.parrafo(Estilo::Normal);
    e.d.pie.push(p);
    e.cur = Pos::default();
    e.ancla = e.cur;
    teclea(&mut e, "Página ");
    e.pon_objeto(Objeto::Pagina);
    teclea(&mut e, " de ");
    e.pon_objeto(Objeto::Paginas);
    e.cambia_parrafos(|p| p.alin = Alin::Centro);
    let pies: Vec<(usize, usize)> = e.q.lineas.iter().filter(|l| l.parte == Parte::Pie).map(|l| (l.pagina, l.numero)).collect();
    assert_eq!(pies.len(), e.q.paginas);
    assert!(pies.iter().all(|(p, n)| *n == p + 1));
    // el pie está dentro de la hoja, debajo del texto
    let l = e.q.lineas.iter().find(|l| l.parte == Parte::Pie).unwrap();
    assert!(l.y > e.d.hoja.alto - e.d.hoja.margenes[2] && l.y + l.alto < e.d.hoja.alto);
}

#[test]
fn cursor_y_raton() {
    let mut e = editor();
    teclea(&mut e, &"palabra ".repeat(40));
    assert!(e.q.lineas.len() >= 3);
    // bajar y subir conserva la columna
    e.tecla(0x4A, 0, CTRL);
    for _ in 0..3 {
        e.tecla(0x4F, 0, 0);
    }
    e.tecla(0x51, 0, 0);
    let (_, x1, y1, _) = e.q.cursor(Parte::Cuerpo, e.cur.p, e.cur.i, 0).unwrap();
    e.tecla(0x52, 0, 0);
    assert_eq!(e.cur, Pos { p: 0, i: 3 });
    let (_, x0, y0, _) = e.q.cursor(Parte::Cuerpo, 0, 3, 0).unwrap();
    assert!((x1 - x0).abs() < 8.0 && y1 > y0);
    // pulsar donde está una letra pone el cursor ahí; doble clic elige la palabra
    let l = &e.q.lineas[1];
    let (x, y) = (l.x + (l.xs[2] + l.xs[3]) / 2.0 - 0.5, l.y + l.alto / 2.0);
    e.pulsa(0, x, y, false, 1);
    assert_eq!(e.cur, Pos { p: 0, i: e.q.lineas[1].ini + 2 });
    e.pulsa(0, x, y, false, 2);
    let (a, b) = e.sel();
    assert_eq!(b.i - a.i, 7);
    // buscar y reemplazar
    assert!(e.busca("PALABRA", false, false));
    assert_eq!(e.reemplaza_todo("palabra", "voz", false), 40);
    assert_eq!(e.d.cuerpo[0].texto(), "voz ".repeat(40));
    e.deshaz();
    assert_eq!(e.d.cuerpo[0].texto(), "palabra ".repeat(40));
}

#[test]
fn copiar_y_pegar_con_formato() {
    let mut e = editor();
    teclea(&mut e, "uno dos\ntres");
    e.tecla(0x4A, 0, CTRL);
    e.tecla(0x4F, 0, CTRL | MAYUS);
    e.alterna_cursiva();
    e.tecla(0x04, 1, CTRL);
    let t = e.copia();
    assert_eq!(t, "uno dos\ntres");
    e.tecla(0x4D, 0, CTRL);
    e.pega(&t);
    assert_eq!(texto(&e), ["uno dos", "tresuno dos", "tres"]);
    assert!(e.d.fmt(e.d.cuerpo[1].letras[4].f).cursiva);
    // lo que no viene de aquí se pega como texto
    e.pega("x\ny");
    assert_eq!(texto(&e), ["uno dos", "tresuno dos", "tresx", "y"]);
}

#[test]
fn pintar_paginas() {
    use crate::pinta::{FONDO, Vista, pinta};
    let mut e = editor();
    e.pon_estilo(Estilo::Titulo);
    teclea(&mut e, "Ñandú y compañía\n");
    teclea(&mut e, "Texto con ");
    e.alterna_negrita();
    teclea(&mut e, "negrita");
    e.alterna_negrita();
    teclea(&mut e, " y un campo: ");
    e.pon_objeto(Objeto::Campo(Campo::nuevo(TipoCampo::Texto, "nombre")));
    let mut k = Campo::nuevo(TipoCampo::Casilla, "acepto");
    k.marcada = true;
    e.pon_objeto(Objeto::Campo(k));
    e.intro();
    e.inserta_tabla(2, 2);
    teclea(&mut e, "celda");
    let v = Vista { ancho: 900, alto: 700, ..Vista::default() };
    let mut px = vec![0u32; 900 * 700];
    pinta(&mut e, &v, &mut px, 900);
    let (hx, hy) = v.hoja(&e.d, 0);
    assert_eq!(px[5 * 900 + 5], FONDO);
    assert_eq!(px[(hy as usize + 20) * 900 + hx as usize + 20], 0xFFFFFF);
    let oscuros = px.iter().filter(|c| (**c & 0xFF) < 0x40 && (**c >> 16) < 0x40).count();
    assert!(oscuros > 500, "{oscuros} puntos oscuros");
    if let Ok(dir) = std::env::var("OFICINA_SALIDA") {
        let mut b = format!("P6 900 700 255\n").into_bytes();
        for c in &px {
            b.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]);
        }
        std::fs::write(format!("{dir}/escritor.ppm"), b).unwrap();
    }
}

/// Un documento con un poco de todo, para guardar y volver a abrir.
pub fn muestra() -> Editor {
    let mut e = editor();
    e.d.titulo = "Prueba".into();
    e.pon_estilo(Estilo::Titulo);
    teclea(&mut e, "Informe de prueba\n");
    e.pon_objeto(Objeto::Indice);
    e.intro();
    e.pon_estilo(Estilo::T1);
    teclea(&mut e, "Primera parte\n");
    teclea(&mut e, "Texto ");
    e.alterna_negrita();
    teclea(&mut e, "negrita");
    e.alterna_negrita();
    teclea(&mut e, ", ");
    e.alterna_cursiva();
    teclea(&mut e, "cursiva");
    e.alterna_cursiva();
    teclea(&mut e, " y ");
    e.cambia_formato(|f| {
        f.color = 0xC00000;
        f.fondo = 0xFFFF00;
        f.subrayado = true;
    });
    teclea(&mut e, "color");
    e.cambia_formato(|f| {
        f.color = 0;
        f.fondo = SIN;
        f.subrayado = false;
    });
    teclea(&mut e, ". Nombre: ");
    e.pon_objeto(Objeto::Campo(Campo { valor: "Ana".into(), ..Campo::nuevo(TipoCampo::Texto, "nombre") }));
    teclea(&mut e, " Acepto ");
    e.pon_objeto(Objeto::Campo(Campo { marcada: true, ..Campo::nuevo(TipoCampo::Casilla, "acepto") }));
    teclea(&mut e, " Ciudad ");
    e.pon_objeto(Objeto::Campo(Campo { opciones: vec!["Madrid".into(), "Lima".into()], valor: "Lima".into(), ..Campo::nuevo(TipoCampo::Lista, "ciudad") }));
    e.intro();
    e.alterna_lista(Lista::Vinetas);
    teclea(&mut e, "uno\ndos\n");
    e.alterna_lista(Lista::Vinetas);
    e.alterna_lista(Lista::Numeros);
    teclea(&mut e, "primero\nsegundo\n");
    e.tecla(0x2B, 9, 0);
    teclea(&mut e, "dentro\n\n\n");
    e.cambia_parrafos(|p| p.alin = Alin::Just);
    teclea(&mut e, "Párrafo justificado con un tabulador\taquí.");
    e.intro();
    e.inserta_tabla(2, 2);
    for t in ["A1", "B1", "A2", "B2"] {
        teclea(&mut e, t);
        e.tecla(0x2B, 9, 0);
    }
    // el Tab de la última celda añade una fila: se quita
    e.tabla_quita(false);
    let n = e.d.cuerpo.len() - 1;
    e.cur = Pos { p: n, i: 0 };
    e.ancla = e.cur;
    e.salto_de_pagina();
    e.pon_estilo(Estilo::T2);
    teclea(&mut e, "Segunda parte\n");
    e.pon_objeto(Objeto::Campo(Campo::nuevo(TipoCampo::Firma, "firma")));
    e.parte = Parte::Pie;
    let p = e.d.parrafo(Estilo::Normal);
    e.d.pie.push(p);
    e.cur = Pos::default();
    e.ancla = e.cur;
    teclea(&mut e, "Página ");
    e.pon_objeto(Objeto::Pagina);
    teclea(&mut e, " de ");
    e.pon_objeto(Objeto::Paginas);
    e.parte = Parte::Cuerpo;
    e.cur = Pos::default();
    e.ancla = e.cur;
    e.rehaz_paginas();
    e
}

/// Lo que se compara de dos documentos: texto, estilo, lista, alineación, celda y formato de cada letra.
fn resumen(d: &Documento) -> Vec<String> {
    let mut v = Vec::new();
    for (k, ps) in [&d.cuerpo, &d.cabecera, &d.pie].iter().enumerate() {
        for p in ps.iter() {
            let mut s = format!("{k} {:?} {:?}{} {:?} {:?} salto={} |", p.estilo, p.lista, p.nivel, p.alin, p.celda.map(|c| (c.fila, c.col)), p.salto);
            for c in &p.letras {
                let f = d.fmt(c.f);
                match d.obj(c.c) {
                    Some(Objeto::Campo(k)) => s += &format!("[{:?} {} {} {} {:?}]", k.tipo, k.nombre, k.valor, k.marcada, k.opciones),
                    Some(o) => s += &format!("[{o:?}]"),
                    None => {
                        s.push(c.c);
                        if f.negrita {
                            s.push('ᴮ');
                        }
                        if f.cursiva {
                            s.push('ᴵ');
                        }
                        if f.subrayado {
                            s.push('ᵁ');
                        }
                        if f.color != p.estilo.formato().color {
                            s += &format!("#{:06x}", f.color);
                        }
                        if f.fondo != SIN {
                            s += &format!("^{:06x}", f.fondo);
                        }
                        if f.familia != p.estilo.formato().familia || (f.tam - p.estilo.formato().tam).abs() > 0.01 {
                            s += &format!("<{:?}{}>", f.familia, f.tam);
                        }
                    }
                }
            }
            v.push(s);
        }
    }
    v
}
fn sin_imagenes(_: &[u8]) -> Option<(Vec<u32>, u32, u32)> { None }

#[test]
fn docx_ida_y_vuelta() {
    let e = muestra();
    let z = crate::docx::guarda(&e.d, &e.q.titulos);
    if let Ok(dir) = std::env::var("OFICINA_SALIDA") {
        std::fs::write(format!("{dir}/muestra.docx"), &z).unwrap();
    }
    let d = crate::docx::abre(&z, &sin_imagenes).unwrap();
    let (a, b) = (resumen(&e.d), resumen(&d));
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x, y);
    }
    assert_eq!(a.len(), b.len(), "{b:#?}");
    let e2 = Editor::nuevo(d, letras());
    assert_eq!(e2.q.paginas, e.q.paginas);
}

#[test]
fn odt_ida_y_vuelta() {
    let e = muestra();
    let z = crate::odt::guarda(&e.d, &e.q.titulos);
    if let Ok(dir) = std::env::var("OFICINA_SALIDA") {
        std::fs::write(format!("{dir}/muestra.odt"), &z).unwrap();
    }
    let d = crate::odt::abre(&z, &sin_imagenes).unwrap();
    let (a, b) = (resumen(&e.d), resumen(&d));
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x, y);
    }
    assert_eq!(a.len(), b.len(), "{b:#?}");
    let e2 = Editor::nuevo(d, letras());
    assert_eq!(e2.q.paginas, e.q.paginas);
}

#[test]
fn exportar_pdf() {
    let mut e = muestra();
    // algo que no cabe en WinAnsi: esa letra va metida en el archivo
    e.cur = Pos { p: 0, i: 0 };
    e.ancla = e.cur;
    e.escribe("Ωμέγα ");
    let b = crate::pdf::exporta(&e.letras, &e.d, &e.q);
    if let Ok(dir) = std::env::var("OFICINA_SALIDA") {
        std::fs::write(format!("{dir}/muestra.pdf"), &b).unwrap();
    }
    assert!(b.starts_with(b"%PDF-1.7"));
    let mut doc = ru_pdf::Documento::abre(b.clone()).expect("se lee con rust/pdf");
    assert_eq!(doc.paginas().len(), e.q.paginas);
    let campos = ru_pdf::formulario::campos(&mut doc);
    let nombres: Vec<String> = campos.iter().map(|c| c.nombre.clone()).collect();
    assert!(nombres.contains(&"nombre".to_string()) && nombres.contains(&"acepto".to_string()) && nombres.contains(&"firma".to_string()), "{nombres:?}");
    let s = String::from_utf8_lossy(&b);
    // la griega va metida; la cursiva, que no la usa, como la básica de PDF
    assert!(s.contains("/Outlines") && s.contains("/FontFile2") && s.contains("/Helvetica-Oblique"));
}

#[test]
fn formatos_de_texto() {
    use crate::texto::*;
    let e = muestra();
    let t = &e.q.titulos;
    let txt = a_txt(&e.d, t);
    assert!(txt.contains("Primera parte\n=============") && txt.contains("\u{2022} uno") && txt.contains("1. primero") && txt.contains("A1\tB1"), "{txt}");
    let md = a_md(&e.d, t);
    assert!(md.contains("# Primera parte") && md.contains("**negrita**") && md.contains("*cursiva*") && md.contains("- uno\n- dos") && md.contains("| A1 | B1 |"), "{md}");
    let html = a_html(&e.d, t);
    assert!(html.contains("<h1 id=\"t1\">Primera parte</h1>") && html.contains("<b>negrita</b>") && html.contains("<ol><li>primero</li><li>segundo<ol><li>dentro</li></ol></li></ol>") && html.contains("<input type=\"checkbox\" name=\"acepto\" checked>"), "{html}");
    let rtf = String::from_utf8(a_rtf(&e.d, t)).unwrap();
    assert!(rtf.starts_with("{\\rtf1") && rtf.contains("\\b negrita") && rtf.contains("\\cell") && rtf.matches('{').count() == rtf.matches('}').count() + rtf.matches("\\{").count() - rtf.matches("\\}").count());
    if let Ok(dir) = std::env::var("OFICINA_SALIDA") {
        std::fs::write(format!("{dir}/muestra.html"), &html).unwrap();
        std::fs::write(format!("{dir}/muestra.rtf"), &rtf).unwrap();
        std::fs::write(format!("{dir}/muestra.md"), &md).unwrap();
    }
    // y de vuelta: el Markdown guarda títulos, listas, negritas y tablas
    let d = de_md(&md);
    let r = resumen(&d);
    assert!(d.cuerpo.iter().any(|p| p.estilo == Estilo::T1 && p.texto() == "Primera parte"), "{r:#?}");
    assert!(r.iter().any(|x| x.contains("Vinetas0") && x.contains("|uno")));
    assert!(r.iter().any(|x| x.contains("Numeros1") && x.contains("|dentro")));
    assert!(r.iter().any(|x| x.contains("nᴮeᴮgᴮrᴮiᴮtᴮaᴮ")));
    assert!(r.iter().any(|x| x.contains("Some((1, 1))") && x.contains("|B2")));
    // los libros de antes
    let d = de_zes("ZESCRITOR1\nMi libro\n\u{1e}Portada\n\u{1e}Capitulo 1\nHabía una vez\ny otra\u{1e}Notas\n").unwrap();
    assert_eq!(d.cuerpo.iter().map(|p| p.texto()).collect::<Vec<_>>(), ["Mi libro", "Capitulo 1", "Había una vez", "y otra"]);
    assert_eq!(d.cuerpo[1].estilo, Estilo::T1);
    let d = de_txt("uno\r\ndos\u{c}tres\n");
    assert_eq!(d.cuerpo.iter().map(|p| (p.texto(), p.salto)).collect::<Vec<_>>(), [("uno".into(), false), ("dos".into(), false), ("tres".into(), true)]);
}
