//! La página de prueba: el borde de lo que se puede imprimir, una regla, letras, grises, colores, líneas finas y códigos de barras.
use crate::nombre_de;
use alloc::format;
use ru_programa::impresora::*;
use ru_programa::*;

/// Código de barras Code 39 (se puede leer con el móvil): nueve tiras por letra, tres de ellas anchas.
fn code39(d: &mut Papel, mut x: f64, y: f64, alto: f64, u: f64, t: &str) {
    const LETRAS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. *";
    const TIRAS: [u16; 40] = [
        0x034, 0x121, 0x061, 0x160, 0x031, 0x130, 0x070, 0x025, 0x124, 0x064, 0x109, 0x049, 0x148, 0x019, 0x118, 0x058, 0x00D, 0x10C, 0x04C, 0x01C,
        0x103, 0x043, 0x142, 0x013, 0x112, 0x052, 0x007, 0x106, 0x046, 0x016, 0x181, 0x0C1, 0x1C0, 0x091, 0x190, 0x0D0, 0x085, 0x184, 0x0C4, 0x094,
    ];
    for c in t.chars() {
        let v = LETRAS.find(c).map_or(0x094, |i| TIRAS[i]);
        for i in (0..9).rev() {
            let w = if v >> i & 1 == 1 { 2.5 * u } else { u };
            if i & 1 == 0 { d.rect((x, y, w, alto), 0, NADA, 0.0); }
            x += w;
        }
        x += u;
    }
}
fn gris(g: i32) -> u32 { (g as u32) * 0x01_01_01 }

/// La hoja que le toca a esa impresora: su papel, su resolución y el margen al que no llega.
pub fn hoja(p: &Impresora) -> Hoja {
    let (ancho, alto) = if p.carta != 0 { (612.0, 792.0) } else { (595.28, 841.89) };
    let (mx, my) = if p.lengua() == "qpdl" { (11.6, 15.0) } else { (12.2, 12.2) };
    Hoja { ancho, alto, carta: p.carta, copias: 1, color: p.color, ppp: p.ppp, mx, my, ..Hoja::default() }
}
pub fn dibuja(d: &mut Papel, p: &Impresora) {
    let h = d.hoja;
    let (ancho, alto, m, mm) = (h.ancho, h.alto, 50.0, 72.0 / 25.4);
    d.pagina();
    let (bx, by) = (h.mx + 0.5, h.my + 0.5);
    d.rect((bx, by, ancho - 2.0 * bx, alto - 2.0 * by), NADA, 0x111827, 0.5);
    d.escribe(bx + 6.0, by + 10.0, NORMAL, 7.0, 0x374151, trad_t(c"Este marco es el borde de la zona que se imprime: tiene que verse entero y centrado en la hoja."));
    d.rect((m, 40.0, ancho - 2.0 * m, 52.0), 0x0F766E, NADA, 0.0);
    d.escribe(m + 16.0, 74.0, NEGRITA, 24.0, 0xFFFFFF, concat!("Ru Flux ", env!("RU_VERSION")));
    let titulo = trad_t(c"Página de prueba");
    d.escribe(ancho - m - 16.0 - ancho_impreso(NORMAL, 13.0, titulo), 72.0, NORMAL, 13.0, 0xFFFFFF, titulo);
    d.escribe(m, 110.0, NORMAL, 10.0, 0, &format!("{}: {}   {}: {}", trad_t(c"Impresora"), p.nombre(), trad_t(c"Conexión"), p.direccion()));
    let doble = if p.lengua() == "qpdl" && p.ppp >= 1200 { " x 600" } else { "" };
    d.escribe(m, 125.0, NORMAL, 10.0, 0, &format!("{}: {}   {}: {}{} {}", trad_t(c"Lenguaje"), nombre_de(&p.lengua()), trad_t(c"Resolución"), p.ppp, doble, trad_t(c"ppp")));
    // una regla en milímetros
    let y = 142.0;
    d.linea((m, y), (m + 170.0 * mm, y), 0, 0.4);
    for i in 0..=170 {
        let x = m + i as f64 * mm;
        d.linea((x, y), (x, y + if i % 10 == 0 { 8.0 } else if i % 5 == 0 { 5.0 } else { 3.5 }), 0, 0.3);
        if i % 10 == 0 {
            let t = format!("{}", i / 10);
            d.escribe(x - ancho_impreso(NORMAL, 6.0, &t) / 2.0, y + 15.0, NORMAL, 6.0, 0, &t);
        }
    }
    d.escribe(m + 172.0 * mm, y + 6.0, NORMAL, 6.0, 0, "cm");
    // letras de varios tamaños, en el idioma del sistema
    let frase = ["El veloz murciélago hindú comía feliz cardillo y kiwi. ÑÁÉÍÓÚ 0123456789 €", "The quick brown fox jumps over the lazy dog. 0123456789 €", "Zwölf Boxkämpfer jagen Viktor quer über den Sylter Deich. ÄÖÜß 0123456789 €"][idioma()];
    let mut y = 176.0;
    for (i, z) in [5.0, 6.0, 7.0, 8.0, 10.0, 12.0, 14.0].into_iter().enumerate() {
        y += z * 1.25;
        d.escribe(m, y, if i & 1 == 1 { ROMANA } else { NORMAL }, z, 0, &format!("{z} pt  {frase}"));
    }
    y += 18.0;
    for (letra, c) in [(NEGRITA, 0), (ROMANA_NEGRITA, 0x4B5563), (FIJA, 0)] {
        d.escribe(m, y, letra, 11.0, c, "Pack my box with five dozen liquor jugs. 0123456789");
        y += 15.0;
    }
    y += 2.0;
    d.escribe(m, y + 8.0, NORMAL, 8.0, 0x374151, trad_t(c"Grises"));
    for i in 0..=10 { d.rect((m + i as f64 * 44.0, y + 13.0, 44.0, 28.0), gris(255 - i * 255 / 10), NADA, 0.0); }
    d.rect((m, y + 13.0, 484.0, 28.0), NADA, 0, 0.4);
    for i in 0..242 { d.rect((m + i as f64 * 2.0, y + 45.0, 2.05, 18.0), gris(255 - i * 255 / 241), NADA, 0.0); }
    d.rect((m, y + 45.0, 484.0, 18.0), NADA, 0, 0.4);
    y += 72.0;
    if h.color != 0 {
        for (i, c) in [0x00AEEF, 0xEC008C, 0xFFF200, 0xE11D48, 0x16A34A, 0x2563EB, 0xF97316, 0x7C3AED].into_iter().enumerate() { d.rect((m + i as f64 * 60.5, y, 56.0, 26.0), c, NADA, 0.0); }
        y += 34.0;
    }
    d.escribe(m, y + 8.0, NORMAL, 8.0, 0x374151, trad_t(c"Líneas finas"));
    for (i, (l, t)) in [(0.1, "0.10 pt"), (0.25, "0.25 pt"), (0.5, "0.50 pt"), (1.0, "1.00 pt"), (2.0, "2.00 pt")].into_iter().enumerate() {
        let k = i as f64 * 11.0;
        d.escribe(m, y + 22.0 + k, NORMAL, 7.0, 0, t);
        d.linea((m + 36.0, y + 20.0 + k), (m + 200.0, y + 20.0 + k), 0, l);
    }
    // una estrella y rayas de un punto, de pie y tumbadas: ahí se ve si se atasca o se corre
    let (cx, cy) = (m + 290.0, y + 42.0);
    for i in 0..72 {
        let (c, s) = giro(i as f64 * 3.14159265 / 36.0);
        d.linea((cx + 5.0 * c, cy + 5.0 * s), (cx + 38.0 * c, cy + 38.0 * s), 0, 0.3);
    }
    for i in 0..24 { d.rect((m + 350.0 + i as f64 * 2.0, y + 6.0, 1.0, 72.0), 0, NADA, 0.0); }
    for i in 0..36 { d.rect((m + 404.0, y + 6.0 + i as f64 * 2.0, 80.0, 1.0), 0, NADA, 0.0); }
    y += 92.0;
    code39(d, m, y, 40.0, 0.9, "*RU FLUX*");
    d.escribe(m + 30.0, y + 50.0, FIJA, 8.0, 0, "RU FLUX");
    code39(d, m + 290.0, y, 24.0, 0.6, "*RU FLUX*");
    y += 66.0;
    d.escribe(m, y.min(alto - 30.0), NORMAL, 9.0, 0x374151, trad_t(c"Si ves los textos nítidos, el marco entero y las barras sin huecos, la impresora está bien configurada."));
}
