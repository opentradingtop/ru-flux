//! Matemáticas: todas las preguntas se hacen al momento, con números al azar a la medida de la edad.
use crate::{act, di, escribe, numeros, opciones, Actividad, Azar, Dibujo, Pregunta, Responde};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

pub const ACTIVIDADES: &[Actividad] = &[
    act("mat.calculo", "Cálculo mental", "Mental maths", 8, 14),
    act("mat.tablas", "Tablas de multiplicar", "Times tables", 8, 11),
    act("mat.reloj", "La hora", "Telling the time", 8, 10),
    act("mat.problemas", "Problemas", "Word problems", 8, 14),
    act("mat.medidas", "Medidas", "Measures", 8, 12),
    act("mat.geometria", "Geometría", "Geometry", 8, 14),
    act("mat.fracciones", "Fracciones", "Fractions", 9, 14),
    act("mat.divisores", "Múltiplos y divisores", "Multiples and factors", 10, 14),
    act("mat.porcentajes", "Porcentajes", "Percentages", 11, 14),
    act("mat.potencias", "Potencias y raíces", "Powers and roots", 12, 14),
    act("mat.ecuaciones", "Ecuaciones", "Equations", 12, 14),
];
fn p(pide: &str, grande: String, dibujo: Dibujo, responde: Responde, explica: String) -> Option<Pregunta> { Some(Pregunta { pide: pide.to_string(), grande, dibujo, responde, explica }) }
pub fn mcd(a: i64, b: i64) -> i64 { if b == 0 { a.abs() } else { mcd(b, a % b) } }
/// 35 con un decimal es «3,5» en español y «3.5» en inglés.
fn decimal(n: i64, es: bool) -> String { let s = if n < 0 { "-" } else { "" }; if n % 10 == 0 { (n / 10).to_string() } else { format!("{s}{}{}{}", n.abs() / 10, if es { ',' } else { '.' }, n.abs() % 10) } }
fn entre_par(n: i64) -> String { if n < 0 { format!("({n})") } else { n.to_string() } }

pub fn pregunta(a: &str, edad: u32, nivel: u32, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let k = (edad + nivel) as i64; // la dificultad de verdad: de 8 a 16
    match a { "calculo" => calculo(k, es, r), "tablas" => tablas(k, es, r), "reloj" => reloj(k, es, r), "problemas" => problemas(edad as i64, k, es, r), "medidas" => medidas(k, es, r), "geometria" => geometria(edad as i64, k, es, r), "fracciones" => fracciones(edad as i64, k, es, r), "divisores" => divisores(k, es, r), "porcentajes" => porcentajes(k, es, r), "potencias" => potencias(k, es, r), "ecuaciones" => ecuaciones(k, es, r), _ => None }
}
fn calculo(k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let cuanto = di(es, "¿Cuánto es?", "How much is it?");
    let op = r.n(if k < 9 { 2 } else if k < 11 { 4 } else { 6 });
    let (t, b, por): (String, i64, String) = match op {
        0 => { let m = if k < 9 { 60 } else if k < 11 { 300 } else { 900 }; let (x, y) = (r.entre(m / 6, m), r.entre(m / 10, m)); (format!("{x} + {y}"), x + y, format!("{x} + {y} = {}", x + y)) }
        1 => { let m = if k < 9 { 70 } else if k < 11 { 400 } else { 1000 }; let x = r.entre(m / 3, m); let y = if k >= 13 { r.entre(m / 3, m + m / 3) } else { r.entre(m / 10, x) }; (format!("{x} - {y}"), x - y, format!("{x} - {y} = {}", x - y)) }
        2 => { let (x, y) = if k < 11 { (r.entre(2, 10), r.entre(3, 12)) } else { (r.entre(3, 9), r.entre(11, if k < 13 { 40 } else { 99 })) }; (format!("{x} × {y}"), x * y, format!("{x} × {y} = {}", x * y)) }
        3 => { let (x, y) = (r.entre(2, 9), r.entre(3, if k < 11 { 10 } else { 30 })); (format!("{} : {x}", x * y), y, format!("{x} × {y} = {}", x * y)) }
        4 if k >= 13 => { let (x, y) = (-r.entre(2, 12), r.entre(-12, 12)); if r.n(2) == 0 { (format!("{x} + {}", entre_par(y)), x + y, format!("{x} + {} = {}", entre_par(y), x + y)) } else { let y = if y == 0 { 3 } else { y }; (format!("{x} × {}", entre_par(y)), x * y, di(es, "Signos distintos dan menos; iguales, más.", "Different signs give minus; equal signs, plus.").to_string()) } }
        4 => { let (x, y) = (r.entre(11, 99), r.entre(11, 99)); let s = x + y; let g = format!("{} + {}", decimal(x, es), decimal(y, es)); return p(cuanto, g.clone(), Dibujo::Nada, Responde::Escribe { vale: vec![decimal(s, es)] }, format!("{g} = {}", decimal(s, es))); }
        _ => { let (x, y, z) = (r.entre(2, 20), r.entre(2, 9), r.entre(2, 9)); if r.n(2) == 0 { (format!("{x} + {y} × {z}"), x + y * z, format!("{} {y} × {z} = {}, {x} + {} = {}", di(es, "Primero la multiplicación:", "First the multiplication:"), y * z, y * z, x + y * z)) } else { (format!("({x} + {y}) × {z}"), (x + y) * z, format!("{} {x} + {y} = {}, {} × {z} = {}", di(es, "Primero el paréntesis:", "First the brackets:"), x + y, x + y, (x + y) * z)) } }
    };
    let cerca = [b + 10, b - 10, b + 1, b - 1, b + 2];
    p(cuanto, t, Dibujo::Nada, if k < 10 || r.n(3) == 0 { numeros(b, &cerca, k >= 13, r) } else { escribe(b) }, por)
}
fn tablas(k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let (x, y) = (r.entre(2, if k < 10 { 10 } else { 12 }), r.entre(2, 10));
    let por = format!("{x} × {y} = {}", x * y);
    if r.n(3) == 0 { p(di(es, "¿Qué número falta?", "Which number is missing?"), format!("{x} × ? = {}", x * y), Dibujo::Nada, escribe(y), por) }
    else if r.n(2) == 0 { p(di(es, "¿Cuánto es?", "How much is it?"), format!("{x} × {y}"), Dibujo::Nada, escribe(x * y), por) }
    else { p(di(es, "¿Cuánto es?", "How much is it?"), format!("{x} × {y}"), Dibujo::Nada, numeros(x * y, &[x * (y + 1), x * (y - 1), (x + 1) * y, (x - 1) * y, x + y], false, r), por) }
}
fn hora(h: i64, m: i64) -> String { format!("{h}:{m:02}") }
fn reloj(k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let paso = if k < 9 { 15 } else if k < 11 { 5 } else { 1 };
    let (h, m) = (r.entre(1, 12), r.n(60 / paso) as i64 * paso as i64);
    // los fallos de siempre: cambiar las agujas, la hora de después, el minutero leído como hora
    let otra = |h: i64| (h - 1).rem_euclid(12) + 1;
    let malas = vec![hora(otra(h + 1), m), hora(otra((m + 2) / 5), (h * 5) % 60), hora(h, (m + 30) % 60), hora(otra(h - 1), m), hora(h, (m + 15) % 60)];
    p(di(es, "¿Qué hora marca el reloj?", "What time does the clock show?"), String::new(), Dibujo::Reloj { h: h as u32, m: m as u32 }, opciones(hora(h, m), malas, r), format!("{} {}. {}", di(es, "Son las", "It is"), hora(h, m), di(es, "La aguja corta dice la hora y la larga, los minutos (de cinco en cinco).", "The short hand tells the hour and the long one the minutes (five by five).")))
}
fn problemas(edad: i64, k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    const N: [&str; 10] = ["Lucía", "Hugo", "Nora", "Leo", "Vera", "Omar", "Alba", "Bruno", "Inés", "Teo"];
    let n = *r.elige(&N);
    let grande = if k > edad { 3 } else { 1 };
    let total = [4, 6, 9, 11, 13, 15, 16][(edad - 8).clamp(0, 6) as usize];
    // sobre todo los de su edad; los primeros son fáciles para los mayores
    let desde = [0, 0, 2, 4, 5, 7, 9][(edad - 8).clamp(0, 6) as usize];
    let (t, b, por): (String, i64, String) = match desde + r.n(total - desde) {
        0 => { let (a, b) = (r.entre(12, 60 * grande), r.entre(5, 40)); (if es { format!("{n} tiene {a} cromos y le regalan {b}. ¿Cuántos tiene ahora?") } else { format!("{n} has {a} stickers and is given {b} more. How many now?") }, a + b, format!("{a} + {b} = {}", a + b)) }
        1 => { let b = r.entre(5, 40); let a = b + r.entre(8, 60 * grande); (if es { format!("En una caja hay {a} lápices y se gastan {b}. ¿Cuántos quedan?") } else { format!("There are {a} pencils in a box and {b} get used up. How many are left?") }, a - b, format!("{a} - {b} = {}", a - b)) }
        2 => { let (a, b, c) = (r.entre(20, 50), r.entre(3, 15), r.entre(3, 15)); (if es { format!("Un autobús lleva {a} personas. En una parada bajan {b} y suben {c}. ¿Cuántas van ahora?") } else { format!("A bus carries {a} people. At a stop {b} get off and {c} get on. How many are there now?") }, a - b + c, format!("{a} - {b} + {c} = {}", a - b + c)) }
        3 => { let (a, b) = (r.entre(3, 9 * grande), r.entre(4, 8)); (if es { format!("Hay {a} mesas con {b} sillas cada una. ¿Cuántas sillas hay en total?") } else { format!("There are {a} tables with {b} chairs each. How many chairs in total?") }, a * b, format!("{a} × {b} = {}", a * b)) }
        4 => { let (a, b) = (r.entre(4, 12 * grande), r.entre(3, 9)); (if es { format!("Se reparten {} caramelos entre {b} personas, a partes iguales. ¿Cuántos tocan a cada una?", a * b) } else { format!("{} sweets are shared equally among {b} people. How many does each one get?", a * b) }, a, format!("{} : {b} = {a}", a * b)) }
        5 => { let (d, t) = (r.entre(8, 20), r.entre(6, 15 * grande)); (if es { format!("Un libro tiene {} páginas y {n} lee {d} cada día. ¿Cuántos días tarda en acabarlo?", d * t) } else { format!("A book has {} pages and {n} reads {d} a day. How many days does it take to finish it?", d * t) }, t, format!("{} : {d} = {t}", d * t)) }
        6 => { let (a, b, c, d) = (r.entre(2, 6), r.entre(1, 3), r.entre(2, 6), r.entre(2, 9)); (if es { format!("Un cuaderno cuesta {a} euros y un rotulador, {b}. ¿Cuántos euros cuestan {c} cuadernos y {d} rotuladores?") } else { format!("A notebook costs {a} euros and a marker {b}. How many euros are {c} notebooks and {d} markers?") }, a * c + b * d, format!("{a} × {c} + {b} × {d} = {}", a * c + b * d)) }
        7 => { let (v, t) = (r.entre(6, 12) * 10, r.entre(2, 6)); (if es { format!("Un coche recorre {v} km cada hora. ¿Cuántos kilómetros hace en {t} horas?") } else { format!("A car covers {v} km every hour. How many kilometres does it cover in {t} hours?") }, v * t, format!("{v} × {t} = {}", v * t)) }
        8 => { let (h, m, t) = (r.entre(7, 20), r.entre(1, 11) * 5, r.entre(4, 22) * 5); let f = h * 60 + m + t; let s = hora(f / 60, f % 60); return p(&if es { format!("Un tren sale a las {} y tarda {t} minutos. ¿A qué hora llega? (como 9:05)", hora(h, m)) } else { format!("A train leaves at {} and takes {t} minutes. What time does it arrive? (like 9:05)", hora(h, m)) }, String::new(), Dibujo::Nada, Responde::Escribe { vale: vec![s.clone()] }, format!("{} + {t} min = {s}", hora(h, m))); }
        9 => { let (a, b, c) = (r.entre(2, 5), r.entre(3, 9), r.entre(2, 6)); (if es { format!("Con {a} kg de harina se hacen {b} panes. ¿Cuántos kg hacen falta para {} panes?", b * c) } else { format!("{a} kg of flour make {b} loaves. How many kg are needed for {} loaves?", b * c) }, a * c, format!("{} : {b} = {c}; {c} × {a} = {}", b * c, a * c)) }
        10 => { let (a, b, c) = (r.entre(3, 12), r.entre(3, 9), r.entre(1, 5)); (if es { format!("De una cuerda de {} metros se cortan {b} trozos iguales y sobran {c} metros. ¿Cuánto mide cada trozo?", a * b + c) } else { format!("A {} metre rope is cut into {b} equal pieces and {c} metres are left over. How long is each piece?", a * b + c) }, a, format!("{} - {c} = {}; {} : {b} = {a}", a * b + c, a * b, a * b)) }
        11 => { let (q, d) = (r.entre(4, 30) * 20, *r.elige(&[10, 15, 20, 25, 30, 40])); (if es { format!("Una bicicleta de {q} euros tiene un {d} % de descuento. ¿Cuántos euros se pagan?") } else { format!("A {q} euro bicycle has {d}% off. How many euros do you pay?") }, q - q * d / 100, format!("{q} × {d} : 100 = {}; {q} - {} = {}", q * d / 100, q * d / 100, q - q * d / 100)) }
        12 => { let (m, x, y) = (r.entre(5, 8), r.entre(4, 9), r.entre(4, 9)); let z = m * 3 - x - y; let (z, m) = if (0..=10).contains(&z) { (z, m) } else { (m, m) }; let (x, y) = if x + y + z == m * 3 { (x, y) } else { (m - 1, m + 1) }; (if es { format!("La media de tres notas es {m}. Dos de ellas son {x} y {y}. ¿Cuál es la tercera?") } else { format!("The average of three marks is {m}. Two of them are {x} and {y}. What is the third?") }, z, format!("{m} × 3 = {}; {} - {x} - {y} = {z}", m * 3, m * 3)) }
        13 => { let a = r.entre(8, 80); (if es { format!("La suma de dos números seguidos es {}. ¿Cuál es el menor?", 2 * a + 1) } else { format!("Two consecutive numbers add up to {}. Which is the smaller one?", 2 * a + 1) }, a, format!("x + (x + 1) = {}; 2x = {}; x = {a}", 2 * a + 1, 2 * a)) }
        14 => { let (q, x) = (r.entre(2, 5), r.entre(4, 14)); (if es { format!("{n} tiene {q} veces la edad de su prima. Entre las dos personas suman {} años. ¿Cuántos tiene la prima?", (q + 1) * x) } else { format!("{n} is {q} times as old as a cousin. Together they are {} years old. How old is the cousin?", (q + 1) * x) }, x, format!("x + {q}x = {}; {}x = {}; x = {x}", (q + 1) * x, q + 1, (q + 1) * x)) }
        _ => { let (e, s, t) = (r.entre(9, 20), r.entre(2, 7), r.entre(5, 30)); (if es { format!("Un grifo echa {e} litros por minuto y un desagüe quita {s}. ¿Cuántos minutos tarda en llenarse un depósito de {} litros?", (e - s) * t) } else { format!("A tap pours {e} litres a minute and a drain takes away {s}. How many minutes does it take to fill a {} litre tank?", (e - s) * t) }, t, format!("{e} - {s} = {}; {} : {} = {t}", e - s, (e - s) * t, e - s)) }
    };
    p(&t, String::new(), Dibujo::Nada, escribe(b), por)
}
fn medidas(k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    // de la grande a la pequeña, y cuántas hay
    const U: [(&str, &str, &str, &str, i64, i64); 12] = [("metros", "metres", "centímetros", "centimetres", 100, 8), ("kilos", "kilos", "gramos", "grams", 1000, 8), ("minutos", "minutes", "segundos", "seconds", 60, 8), ("días", "days", "horas", "hours", 24, 8), ("kilómetros", "kilometres", "metros", "metres", 1000, 8), ("litros", "litres", "mililitros", "millilitres", 1000, 9), ("horas", "hours", "minutos", "minutes", 60, 9), ("centímetros", "centimetres", "milímetros", "millimetres", 10, 9), ("toneladas", "tonnes", "kilos", "kilos", 1000, 10), ("horas", "hours", "segundos", "seconds", 3600, 11), ("metros cuadrados", "square metres", "centímetros cuadrados", "square centimetres", 10000, 12), ("hectáreas", "hectares", "metros cuadrados", "square metres", 10000, 12)];
    let v: Vec<_> = U.iter().filter(|u| u.5 <= k).collect();
    let u = *r.elige(&v);
    let (g, q) = if es { (u.0, u.2) } else { (u.1, u.3) };
    let n = r.entre(2, if k < 10 { 9 } else { 30 });
    let por = format!("1 {} = {} {q}", if es { u.0.trim_end_matches(" cuadrados").trim_end_matches('s') } else { u.1.trim_end_matches('s') }, u.4);
    if k >= 10 && u.4 % 10 == 0 && r.n(3) == 0 && u.4 != 60 && u.4 != 3600 { // con decimales
        let m = n * 10 + r.entre(1, 9);
        return p(&if es { format!("¿Cuántos {q} son {} {g}?", decimal(m, es)) } else { format!("How many {q} are {} {g}?", decimal(m, es)) }, String::new(), Dibujo::Nada, escribe(m * u.4 / 10), por);
    }
    if k >= 9 && r.n(2) == 0 { p(&if es { format!("¿Cuántos {g} son {} {q}?", n * u.4).replace("Cuántos toneladas", "Cuántas toneladas").replace("Cuántos horas", "Cuántas horas").replace("Cuántos hectáreas", "Cuántas hectáreas") } else { format!("How many {g} are {} {q}?", n * u.4) }, String::new(), Dibujo::Nada, escribe(n), por) }
    else { p(&if es { format!("¿Cuántos {q} son {n} {g}?").replace("Cuántos horas", "Cuántas horas") } else { format!("How many {q} are {n} {g}?") }, String::new(), Dibujo::Nada, numeros(n * u.4, &[n * u.4 * 10, n * u.4 / 10, n + u.4, n * 100], false, r), por) }
}
fn geometria(edad: i64, k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    const F: [(&str, &str, u32); 7] = [("triángulo", "triangle", 3), ("cuadrado", "square", 4), ("pentágono", "pentagon", 5), ("hexágono", "hexagon", 6), ("heptágono", "heptagon", 7), ("octógono", "octagon", 8), ("decágono", "decagon", 10)];
    let (a, b) = (r.entre(3, 12 + k), r.entre(2, 9 + k / 2));
    let (a, b) = if a == b { (a + 1, b) } else { (a, b) };
    let ops: &[usize] = match edad { 8 => &[0, 1, 2], 9 => &[0, 1, 2, 2], 10 => &[0, 2, 3, 3], 11 => &[2, 3, 4, 5], 12 => &[3, 4, 5, 6], 13 => &[4, 5, 6, 7], _ => &[4, 6, 7, 8, 8] };
    match *r.elige(ops) {
        0 => { let f = r.elige(&F); let n = |f: &(&str, &str, u32)| if es { f.0 } else { f.1 }.to_string(); p(di(es, "¿Cómo se llama esta figura?", "What is this shape called?"), String::new(), Dibujo::Poligono(f.2), { let mut m: Vec<String> = F.iter().filter(|x| x.2 != f.2).map(n).collect(); r.baraja(&mut m); opciones(n(f), m, r) }, if es { format!("Tiene {} lados: es un {}.", f.2, f.0) } else { format!("It has {} sides: it is {} {}.", f.2, if f.2 == 8 { "an" } else { "a" }, f.1) }) }
        1 => { let f = r.elige(&F); p(&if es { format!("¿Cuántos lados tiene un {}?", f.0) } else { format!("How many sides does {} {} have?", if f.2 == 8 { "an" } else { "a" }, f.1) }, String::new(), Dibujo::Nada, numeros(f.2 as i64, &[f.2 as i64 + 1, f.2 as i64 - 1, f.2 as i64 + 2], false, r), if es { format!("Un {} tiene {} lados.", f.0, f.2) } else { format!("{} sides.", f.2) }) }
        2 => p(di(es, "¿Cuánto mide el perímetro (todo el borde), en centímetros?", "What is the perimeter (the whole edge), in centimetres?"), String::new(), Dibujo::Rectangulo { a: a as u32, b: b as u32 }, if k < 10 { numeros(2 * (a + b), &[a + b, a * b, 2 * a + b], false, r) } else { escribe(2 * (a + b)) }, format!("{a} + {b} + {a} + {b} = {} cm", 2 * (a + b))),
        3 => p(di(es, "¿Cuánto mide el área (lo de dentro), en centímetros cuadrados?", "What is the area (the inside), in square centimetres?"), String::new(), Dibujo::Rectangulo { a: a as u32, b: b as u32 }, escribe(a * b), format!("{a} × {b} = {} cm²", a * b)),
        4 => { let b2 = b * 2; p(di(es, "¿Cuánto mide el área del triángulo, en centímetros cuadrados?", "What is the area of the triangle, in square centimetres?"), String::new(), Dibujo::Triangulo { b: b2 as u32, h: a as u32, recto: false }, escribe(b2 * a / 2), format!("{} {b2} × {a} : 2 = {} cm²", di(es, "Base por altura entre dos:", "Base times height over two:"), b2 * a / 2)) }
        5 => { let x = r.entre(20, 100); let y = r.entre(20, 160 - x); p(&if es { format!("Dos ángulos de un triángulo miden {x}° y {y}°. ¿Cuántos grados mide el tercero?") } else { format!("Two angles of a triangle are {x}° and {y}°. How many degrees is the third?") }, String::new(), Dibujo::Nada, escribe(180 - x - y), format!("180 - {x} - {y} = {}", 180 - x - y)) }
        6 => { let f = r.elige(&F[2..]); let n = f.2 as i64; p(&if es { format!("¿Cuántos grados suman los ángulos de dentro de un {}?", f.0) } else { format!("How many degrees do the inside angles of {} {} add up to?", if n == 8 { "an" } else { "a" }, f.1) }, String::new(), Dibujo::Poligono(f.2), numeros((n - 2) * 180, &[n * 180, (n - 1) * 180, 360, (n - 2) * 90], false, r), format!("({n} - 2) × 180 = {}°", (n - 2) * 180)) }
        7 => { let c = r.entre(1, 10); if r.n(2) == 0 { p(di(es, "¿Cuánto mide el área del círculo, en centímetros cuadrados? Usa 3,14 como pi.", "What is the area of the circle, in square centimetres? Use 3.14 for pi."), String::new(), Dibujo::Circulo { r: (c * 10) as u32 }, escribe(314 * c * c), format!("3{}14 × {} × {} = {} cm²", if es { ',' } else { '.' }, c * 10, c * 10, 314 * c * c)) } else { p(di(es, "¿Cuánto mide la circunferencia (el borde), en centímetros? Usa 3,14 como pi.", "What is the circumference (the edge), in centimetres? Use 3.14 for pi."), String::new(), Dibujo::Circulo { r: (c * 50) as u32 }, escribe(314 * c), format!("2 × 3{}14 × {} = {} cm", if es { ',' } else { '.' }, c * 50, 314 * c)) } }
        _ => { const T: [(i64, i64, i64); 5] = [(3, 4, 5), (5, 12, 13), (8, 15, 17), (7, 24, 25), (20, 21, 29)]; let t = r.elige(&T); let m = r.entre(1, if t.2 < 14 { 5 } else { 2 }); let (x, y, z) = (t.0 * m, t.1 * m, t.2 * m); let d = Dibujo::Triangulo { b: y as u32, h: x as u32, recto: true }; p(di(es, "Es un triángulo rectángulo. ¿Cuántos centímetros mide el lado largo (la hipotenusa)?", "It is a right-angled triangle. How many centimetres is the long side (the hypotenuse)?"), String::new(), d, escribe(z), format!("{x}² + {y}² = {} = {z}²", z * z)) }
    }
}
fn frac(n: i64, d: i64) -> String { let g = mcd(n, d).max(1); if d / g == 1 { (n / g).to_string() } else { format!("{}/{}", n / g, d / g) } }
fn fracciones(edad: i64, k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let ops: &[usize] = match edad { 9 => &[0, 0, 1], 10 => &[0, 1, 2, 3], 11 => &[1, 2, 3, 3, 4], 12 => &[2, 3, 4, 4, 5], _ => &[2, 4, 5, 5, 6] };
    let simple = di(es, "Escríbelo como 3/4, simplificado.", "Write it like 3/4, in its simplest form.");
    match *r.elige(ops) {
        0 => { let d = r.entre(2, 8 + (k - 9).min(4)); let n = r.entre(1, d - 1); let malas = vec![format!("{n}/{}", d - n + 1), format!("{}/{d}", d - n), format!("{d}/{n}"), format!("{}/{d}", n + 1), format!("{n}/{}", d + 1)]; let bien = format!("{n}/{d}"); let malas = malas.into_iter().filter(|m| { let (x, y) = m.split_once('/').unwrap_or(("1", "1")); let (x, y): (i64, i64) = (x.parse().unwrap_or(1), y.parse().unwrap_or(1)); x * d != n * y }).collect(); p(di(es, "¿Qué parte está pintada?", "What part is coloured?"), String::new(), Dibujo::Fraccion { n: n as u32, d: d as u32, circulo: r.n(2) == 0 }, opciones(bien, malas, r), if es { format!("Hay {d} partes iguales. Pintadas: {n}. Se escribe {n}/{d}.") } else { format!("There are {d} equal parts. Coloured: {n}. We write {n}/{d}.") }) }
        1 => { let d = r.entre(3, 9); let (n, m) = (r.entre(1, d - 2), r.entre(2, d - 1)); let m = if m == n { n + 1 } else { m }; p(di(es, "¿Cuál es mayor?", "Which one is greater?"), String::new(), Dibujo::Nada, if r.n(2) == 0 { opciones(format!("{}/{d}", n.max(m)), vec![format!("{}/{d}", n.min(m))], r) } else { opciones(format!("{n}/{}", d), vec![format!("{n}/{}", d + r.entre(1, 5))], r) }, di(es, "Con el mismo número abajo, gana el de arriba más grande; con el mismo arriba, el de abajo más pequeño.", "With the same bottom number, the bigger top wins; with the same top, the smaller bottom.").to_string()) }
        2 => { let (n, d) = loop { let d = r.entre(2, 9); let n = r.entre(1, d - 1); if mcd(n, d) == 1 { break (n, d); } }; let m = r.entre(2, 6); p(&if es { format!("Simplifica {}/{} todo lo que se pueda.", n * m, d * m) } else { format!("Simplify {}/{} as much as possible.", n * m, d * m) }, format!("{}/{}", n * m, d * m), Dibujo::Nada, Responde::Escribe { vale: vec![format!("{n}/{d}")] }, if es { format!("Se dividen los dos entre {m}: {n}/{d}.") } else { format!("Divide both by {m}: {n}/{d}.") }) }
        3 => { let d = r.entre(4, 12); let x = r.entre(1, d - 2); let y = r.entre(1, d - x); p(simple, format!("{x}/{d} + {y}/{d}"), Dibujo::Nada, Responde::Escribe { vale: vec![frac(x + y, d), format!("{}/{d}", x + y)] }, format!("{x}/{d} + {y}/{d} = {}/{d}{}", x + y, if mcd(x + y, d) > 1 { format!(" = {}", frac(x + y, d)) } else { String::new() })) }
        4 => { let (a, b) = (r.entre(2, 6), r.entre(2, 6)); let b = if a == b { a + 1 } else { b }; let (x, y) = (r.entre(1, a - 1), r.entre(1, b - 1)); let menos = r.n(2) == 0 && x * b > y * a; let n = if menos { x * b - y * a } else { x * b + y * a }; let s = if menos { '-' } else { '+' }; p(simple, format!("{x}/{a} {s} {y}/{b}"), Dibujo::Nada, Responde::Escribe { vale: vec![frac(n, a * b)] }, format!("{}/{} {s} {}/{} = {}", x * b, a * b, y * a, a * b, frac(n, a * b))) }
        5 => { let (a, b, x, y) = (r.entre(2, 9), r.entre(2, 9), r.entre(1, 7), r.entre(1, 7)); if r.n(2) == 0 { p(simple, format!("{x}/{a} × {y}/{b}"), Dibujo::Nada, Responde::Escribe { vale: vec![frac(x * y, a * b)] }, format!("({x} × {y})/({a} × {b}) = {}/{} = {}", x * y, a * b, frac(x * y, a * b))) } else { p(simple, format!("{x}/{a} : {y}/{b}"), Dibujo::Nada, Responde::Escribe { vale: vec![frac(x * b, a * y)] }, format!("({x} × {b})/({a} × {y}) = {}", frac(x * b, a * y))) } }
        _ => { let d = r.entre(3, 9); let n = r.entre(2, d - 1); let t = r.entre(3, 12) * d; p(&if es { format!("¿Cuánto es {n}/{d} de {t}?") } else { format!("How much is {n}/{d} of {t}?") }, String::new(), Dibujo::Nada, escribe(t / d * n), format!("{t} : {d} = {}; {} × {n} = {}", t / d, t / d, t / d * n)) }
    }
}
fn primo(n: i64) -> bool { n > 1 && (2..n).take_while(|d| d * d <= n).all(|d| n % d != 0) }
fn divisores(k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    match r.n(if k < 11 { 3 } else { 5 }) {
        0 => { let d = r.entre(3, 9); let b = d * r.entre(4, 12); let mut m: Vec<String> = Vec::new(); while m.len() < 3 { let x = r.entre(d * 3, d * 13); if x % d != 0 && !m.contains(&x.to_string()) { m.push(x.to_string()); } } p(&if es { format!("¿Cuál es múltiplo de {d}?") } else { format!("Which one is a multiple of {d}?") }, String::new(), Dibujo::Nada, opciones(b.to_string(), m, r), format!("{d} × {} = {b}", b / d)) }
        1 => { let b = *r.elige(&[7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71]); let mut m: Vec<i64> = vec![9, 15, 21, 27, 33, 39, 49, 51, 57, 63, 69, 77, 87, 91]; r.baraja(&mut m); debug_assert!(primo(b) && m.iter().all(|&x| !primo(x))); p(di(es, "¿Cuál es un número primo?", "Which one is a prime number?"), String::new(), Dibujo::Nada, opciones(b.to_string(), m.iter().take(3).map(|x| x.to_string()).collect(), r), if es { format!("{b} solo se puede dividir exactamente entre 1 y entre {b}.") } else { format!("{b} can only be divided exactly by 1 and by {b}.") }) }
        2 => { let n = *r.elige(&[12, 18, 20, 24, 28, 30, 36, 40, 42, 45, 48, 60]); let d: Vec<i64> = (2..n).filter(|d| n % d == 0).collect(); let no: Vec<String> = (2..n).filter(|d| n % d != 0).map(|d| d.to_string()).collect(); let b = *r.elige(&d); let mut no = no; r.baraja(&mut no); p(&if es { format!("¿Cuál es divisor de {n}?") } else { format!("Which one is a factor of {n}?") }, String::new(), Dibujo::Nada, opciones(b.to_string(), no, r), format!("{b} × {} = {n}", n / b)) }
        3 => { let g = r.entre(2, 9); let (x, y) = loop { let (x, y) = (r.entre(2, 7), r.entre(2, 7)); if x != y && mcd(x, y) == 1 { break (x, y); } }; p(&if es { format!("¿Cuál es el máximo común divisor de {} y {}?", g * x, g * y) } else { format!("What is the greatest common factor of {} and {}?", g * x, g * y) }, String::new(), Dibujo::Nada, escribe(g), format!("{} = {g} × {x}; {} = {g} × {y}", g * x, g * y)) }
        _ => { let (x, y) = loop { let (x, y) = (r.entre(3, 12), r.entre(4, 15)); if x != y { break (x, y); } }; let m = x * y / mcd(x, y); p(&if es { format!("¿Cuál es el mínimo común múltiplo de {x} y {y}?") } else { format!("What is the least common multiple of {x} and {y}?") }, String::new(), Dibujo::Nada, escribe(m), format!("{x} × {} = {m}; {y} × {} = {m}", m / x, m / y)) }
    }
}
fn porcentajes(k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let d = *r.elige(if k < 12 { &[10, 20, 25, 50][..] } else { &[5, 10, 15, 20, 25, 30, 40, 60, 75, 80][..] });
    let q = r.entre(2, 30) * 20;
    match r.n(if k < 13 { 2 } else { 4 }) {
        0 | 1 => p(&if es { format!("¿Cuánto es el {d} % de {q}?") } else { format!("How much is {d}% of {q}?") }, String::new(), Dibujo::Nada, escribe(q * d / 100), format!("{q} × {d} : 100 = {}", q * d / 100)),
        2 => { let t = *r.elige(&[20, 25, 40, 50, 80, 200]); let n = t * d / 100; let d = n * 100 / t; p(&if es { format!("En una clase de {t} personas, {n} van en bici. ¿Qué porcentaje es?") } else { format!("In a group of {t} people, {n} ride a bike. What percentage is it?") }, String::new(), Dibujo::Nada, escribe(d), format!("{n} × 100 : {t} = {d} %")) }
        _ => { p(&if es { format!("Algo cuesta {q} euros y sube un {d} %. ¿Cuánto cuesta ahora?") } else { format!("Something costs {q} euros and goes up {d}%. How much is it now?") }, String::new(), Dibujo::Nada, escribe(q + q * d / 100), format!("{q} + {} = {}", q * d / 100, q + q * d / 100)) }
    }
}
fn potencias(k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    const S: [&str; 10] = ["⁰", "¹", "²", "³", "⁴", "⁵", "⁶", "⁷", "⁸", "⁹"];
    let cuanto = di(es, "¿Cuánto es?", "How much is it?");
    match r.n(if k < 14 { 3 } else { 4 }) {
        0 => { let (b, e) = *r.elige(&[(2, 3), (2, 4), (2, 5), (2, 6), (3, 3), (3, 4), (4, 3), (5, 3), (10, 3), (10, 4), (7, 2), (8, 2), (9, 2), (12, 2), (6, 3), (1, 7)]); let mut v = 1; for _ in 0..e { v *= b; } p(cuanto, format!("{b}{}", S[e as usize]), Dibujo::Nada, escribe(v), format!("{}= {v}", format!("{b} × ").repeat(e as usize).trim_end_matches("× "))) }
        1 => { let n = r.entre(3, 15); p(cuanto, format!("√{}", n * n), Dibujo::Nada, escribe(n), format!("{n} × {n} = {}", n * n)) }
        2 => { let n = r.entre(11, 20); p(cuanto, format!("{n}²"), Dibujo::Nada, escribe(n * n), format!("{n} × {n} = {}", n * n)) }
        _ => { let (b, x, y) = (*r.elige(&[2, 3, 5, 7, 10]), r.entre(2, 4), r.entre(2, 5)); let por = r.n(2) == 0; let (x, y) = if por { (x, y) } else { (x + y, y) }; let e = if por { x + y } else { x - y }; p(di(es, "¿Con qué exponente queda en una sola potencia?", "Which exponent does it have as a single power?"), format!("{b}{} {} {b}{} = {b}?", S[x as usize % 10], if por { '×' } else { ':' }, S[y as usize % 10]), Dibujo::Nada, escribe(e), if por { format!("{x} + {y} = {e}") } else { format!("{x} - {y} = {e}") }) }
    }
}
fn ecuaciones(k: i64, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let q = di(es, "¿Cuánto vale x?", "What is x?");
    let x = if k < 13 { r.entre(1, 12) } else { r.entre(-9, 12) };
    match r.n(if k < 13 { 2 } else if k < 14 { 3 } else { 4 }) {
        0 => { let b = r.entre(2, 20); p(q, format!("x + {b} = {}", x + b), Dibujo::Nada, escribe(x), format!("x = {} - {b} = {x}", x + b)) }
        1 => { let (a, b) = (r.entre(2, 9), r.entre(1, 15)); p(q, format!("{a}x + {b} = {}", a * x + b), Dibujo::Nada, escribe(x), format!("{a}x = {} - {b} = {}; x = {} : {a} = {x}", a * x + b, a * x, a * x)) }
        2 => { let (a, c) = (r.entre(4, 9), r.entre(1, 3)); let b = r.entre(1, 12); let d = (a - c) * x + b; let s = if d < 0 { format!("- {}", -d) } else { format!("+ {d}") }; let cx = if c == 1 { "x".to_string() } else { format!("{c}x") }; p(q, format!("{a}x + {b} = {cx} {s}"), Dibujo::Nada, escribe(x), format!("{a}x - {cx} = {d} - {b}; {}x = {}; x = {x}", a - c, d - b)) }
        _ => { let (a, b) = (r.entre(2, 7), r.entre(1, 9)); p(q, format!("{a}(x + {b}) = {}", a * (x + b)), Dibujo::Nada, escribe(x), format!("x + {b} = {} : {a} = {}; x = {x}", a * (x + b), x + b)) }
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    /// Cada cuenta se vuelve a hacer aparte a partir de lo que se lee en pantalla.
    #[test]
    fn las_cuentas_estan_bien() {
        fn valor(t: &str) -> Option<i64> { // a op b, y a + b × c, (a + b) × c
            let f = |s: &str| s.trim().trim_matches(['(', ')']).parse::<i64>().ok();
            if let Some((a, b)) = t.strip_prefix('(').and_then(|t| t.split_once(") × ")) { let (x, y) = a.split_once(" + ")?; return Some((f(x)? + f(y)?) * f(b)?); }
            for (s, op) in [(" + ", 0), (" - ", 1), (" × ", 2), (" : ", 3)] { if let Some((a, b)) = t.split_once(s) { let (x, y) = (f(a)?, valor(b).or_else(|| f(b))?); return Some(match op { 0 => x + y, 1 => x - y, 2 => x * y, _ => { assert_eq!(x % y, 0); x / y } }); } }
            f(t)
        }
        let mut r = Azar::nuevo(77);
        let mut n = 0;
        for k in 8..=16 { for _ in 0..600 { let q = calculo(k, true, &mut r).unwrap(); if let Some(v) = valor(&q.grande) { assert_eq!(q.responde.buena(), v.to_string(), "{q:?}"); n += 1; } } }
        assert!(n > 4000, "{n}");
        for _ in 0..2000 { let q = ecuaciones(16, true, &mut r).unwrap(); let x: i64 = q.responde.buena().parse().unwrap(); if let Some((a, b)) = q.grande.split_once(" = ") { if let Ok(b) = b.parse::<i64>() { if let Some((c, d)) = a.split_once("x + ").filter(|_| !a.contains('(')) { let c: i64 = if c.is_empty() { 1 } else { c.parse().unwrap() }; assert_eq!(c * x + d.parse::<i64>().unwrap(), b, "{q:?}"); } } } }
    }
    #[test]
    fn fracciones_y_problemas_enteros() {
        let mut r = Azar::nuevo(5);
        assert_eq!((frac(6, 8), frac(8, 4), frac(3, 7)), ("3/4".to_string(), "2".to_string(), "3/7".to_string()));
        for e in 8..=14 { for k in 0..3 { for _ in 0..400 { let q = problemas(e, e + k, true, &mut r).unwrap(); let b = q.responde.buena(); assert!(b.contains(':') || b.parse::<i64>().is_ok_and(|n| n >= 0), "{q:?}"); } } }
        for _ in 0..3000 { let q = porcentajes(14, true, &mut r).unwrap(); assert!(q.explica.ends_with(&q.responde.buena()) || q.explica.ends_with('%'), "{q:?}"); }
    }
}
