//! Matemáticas: todas las preguntas se hacen al momento, con números al azar a la medida de la edad.
use crate::{act, di, escribe, numeros, opciones, Actividad, Azar, Dibujo, Habla, Pregunta, Responde};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

pub const ACTIVIDADES: &[Actividad] = &[
    act("mat.calculo", "Cálculo mental", "Mental maths", "Kopfrechnen", 8, 14),
    act("mat.tablas", "Tablas de multiplicar", "Times tables", "Einmaleins", 8, 11),
    act("mat.reloj", "La hora", "Telling the time", "Die Uhrzeit", 8, 10),
    act("mat.problemas", "Problemas", "Word problems", "Textaufgaben", 8, 14),
    act("mat.medidas", "Medidas", "Measures", "Maße", 8, 12),
    act("mat.geometria", "Geometría", "Geometry", "Geometrie", 8, 14),
    act("mat.fracciones", "Fracciones", "Fractions", "Brüche", 9, 14),
    act("mat.divisores", "Múltiplos y divisores", "Multiples and factors", "Vielfache und Teiler", 10, 14),
    act("mat.porcentajes", "Porcentajes", "Percentages", "Prozentrechnung", 11, 14),
    act("mat.potencias", "Potencias y raíces", "Powers and roots", "Potenzen und Wurzeln", 12, 14),
    act("mat.ecuaciones", "Ecuaciones", "Equations", "Gleichungen", 12, 14),
];
fn p(pide: &str, grande: String, dibujo: Dibujo, responde: Responde, explica: String) -> Option<Pregunta> { Some(Pregunta { pide: pide.to_string(), grande, dibujo, responde, explica }) }
pub fn mcd(a: i64, b: i64) -> i64 { if b == 0 { a.abs() } else { mcd(b, a % b) } }
/// 35 con un decimal es «3,5» en español y en alemán, y «3.5» en inglés.
fn decimal(n: i64, idi: Habla) -> String { let s = if n < 0 { "-" } else { "" }; if n % 10 == 0 { (n / 10).to_string() } else { format!("{s}{}{}{}", n.abs() / 10, idi.coma(), n.abs() % 10) } }
fn entre_par(n: i64) -> String { if n < 0 { format!("({n})") } else { n.to_string() } }

pub fn pregunta(a: &str, edad: u32, nivel: u32, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let k = (edad + nivel) as i64; // la dificultad de verdad: de 8 a 16
    match a { "calculo" => calculo(k, idi, r), "tablas" => tablas(k, idi, r), "reloj" => reloj(k, idi, r), "problemas" => problemas(edad as i64, k, idi, r), "medidas" => medidas(k, idi, r), "geometria" => geometria(edad as i64, k, idi, r), "fracciones" => fracciones(edad as i64, k, idi, r), "divisores" => divisores(k, idi, r), "porcentajes" => porcentajes(k, idi, r), "potencias" => potencias(k, idi, r), "ecuaciones" => ecuaciones(k, idi, r), _ => None }
}
fn calculo(k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let cuanto = di(idi, "¿Cuánto es?", "How much is it?", "Wie viel ist das?");
    let op = r.n(if k < 9 { 2 } else if k < 11 { 4 } else { 6 });
    let (t, b, por): (String, i64, String) = match op {
        0 => { let m = if k < 9 { 60 } else if k < 11 { 300 } else { 900 }; let (x, y) = (r.entre(m / 6, m), r.entre(m / 10, m)); (format!("{x} + {y}"), x + y, format!("{x} + {y} = {}", x + y)) }
        1 => { let m = if k < 9 { 70 } else if k < 11 { 400 } else { 1000 }; let x = r.entre(m / 3, m); let y = if k >= 13 { r.entre(m / 3, m + m / 3) } else { r.entre(m / 10, x) }; (format!("{x} - {y}"), x - y, format!("{x} - {y} = {}", x - y)) }
        2 => { let (x, y) = if k < 11 { (r.entre(2, 10), r.entre(3, 12)) } else { (r.entre(3, 9), r.entre(11, if k < 13 { 40 } else { 99 })) }; (format!("{x} × {y}"), x * y, format!("{x} × {y} = {}", x * y)) }
        3 => { let (x, y) = (r.entre(2, 9), r.entre(3, if k < 11 { 10 } else { 30 })); (format!("{} : {x}", x * y), y, format!("{x} × {y} = {}", x * y)) }
        4 if k >= 13 => { let (x, y) = (-r.entre(2, 12), r.entre(-12, 12)); if r.n(2) == 0 { (format!("{x} + {}", entre_par(y)), x + y, format!("{x} + {} = {}", entre_par(y), x + y)) } else { let y = if y == 0 { 3 } else { y }; (format!("{x} × {}", entre_par(y)), x * y, di(idi, "Signos distintos dan menos; iguales, más.", "Different signs give minus; equal signs, plus.", "Verschiedene Vorzeichen ergeben minus, gleiche ergeben plus.").to_string()) } }
        4 => { let (x, y) = (r.entre(11, 99), r.entre(11, 99)); let s = x + y; let g = format!("{} + {}", decimal(x, idi), decimal(y, idi)); return p(cuanto, g.clone(), Dibujo::Nada, Responde::Escribe { vale: vec![decimal(s, idi)] }, format!("{g} = {}", decimal(s, idi))); }
        _ => { let (x, y, z) = (r.entre(2, 20), r.entre(2, 9), r.entre(2, 9)); if r.n(2) == 0 { (format!("{x} + {y} × {z}"), x + y * z, format!("{} {y} × {z} = {}, {x} + {} = {}", di(idi, "Primero la multiplicación:", "First the multiplication:", "Zuerst die Multiplikation:"), y * z, y * z, x + y * z)) } else { (format!("({x} + {y}) × {z}"), (x + y) * z, format!("{} {x} + {y} = {}, {} × {z} = {}", di(idi, "Primero el paréntesis:", "First the brackets:", "Zuerst die Klammer:"), x + y, x + y, (x + y) * z)) } }
    };
    let cerca = [b + 10, b - 10, b + 1, b - 1, b + 2];
    p(cuanto, t, Dibujo::Nada, if k < 10 || r.n(3) == 0 { numeros(b, &cerca, k >= 13, r) } else { escribe(b) }, por)
}
fn tablas(k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let (x, y) = (r.entre(2, if k < 10 { 10 } else { 12 }), r.entre(2, 10));
    let por = format!("{x} × {y} = {}", x * y);
    if r.n(3) == 0 { p(di(idi, "¿Qué número falta?", "Which number is missing?", "Welche Zahl fehlt?"), format!("{x} × ? = {}", x * y), Dibujo::Nada, escribe(y), por) }
    else if r.n(2) == 0 { p(di(idi, "¿Cuánto es?", "How much is it?", "Wie viel ist das?"), format!("{x} × {y}"), Dibujo::Nada, escribe(x * y), por) }
    else { p(di(idi, "¿Cuánto es?", "How much is it?", "Wie viel ist das?"), format!("{x} × {y}"), Dibujo::Nada, numeros(x * y, &[x * (y + 1), x * (y - 1), (x + 1) * y, (x - 1) * y, x + y], false, r), por) }
}
fn hora(h: i64, m: i64) -> String { format!("{h}:{m:02}") }
fn reloj(k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let paso = if k < 9 { 15 } else if k < 11 { 5 } else { 1 };
    let (h, m) = (r.entre(1, 12), r.n(60 / paso) as i64 * paso as i64);
    // los fallos de siempre: cambiar las agujas, la hora de después, el minutero leído como hora
    let otra = |h: i64| (h - 1).rem_euclid(12) + 1;
    let malas = vec![hora(otra(h + 1), m), hora(otra((m + 2) / 5), (h * 5) % 60), hora(h, (m + 30) % 60), hora(otra(h - 1), m), hora(h, (m + 15) % 60)];
    p(di(idi, "¿Qué hora marca el reloj?", "What time does the clock show?", "Wie spät ist es auf der Uhr?"), String::new(), Dibujo::Reloj { h: h as u32, m: m as u32 }, opciones(hora(h, m), malas, r), format!("{} {}. {}", di(idi, "Son las", "It is", "Es ist"), hora(h, m), di(idi, "La aguja corta dice la hora y la larga, los minutos (de cinco en cinco).", "The short hand tells the hour and the long one the minutes (five by five).", "Der kurze Zeiger zeigt die Stunde, der lange die Minuten (in Fünferschritten).")))
}
fn problemas(edad: i64, k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    const N: [&str; 10] = ["Lucía", "Hugo", "Nora", "Leo", "Vera", "Omar", "Alba", "Bruno", "Inés", "Teo"];
    let n = *r.elige(&N);
    let grande = if k > edad { 3 } else { 1 };
    let total = [4, 6, 9, 11, 13, 15, 16][(edad - 8).clamp(0, 6) as usize];
    // sobre todo los de su edad; los primeros son fáciles para los mayores
    let desde = [0, 0, 2, 4, 5, 7, 9][(edad - 8).clamp(0, 6) as usize];
    let (t, b, por): (String, i64, String) = match desde + r.n(total - desde) {
        0 => { let (a, b) = (r.entre(12, 60 * grande), r.entre(5, 40)); (match idi { Habla::Es => format!("{n} tiene {a} cromos y le regalan {b}. ¿Cuántos tiene ahora?"), Habla::En => format!("{n} has {a} stickers and is given {b} more. How many now?"), Habla::De => format!("{n} hat {a} Sticker und bekommt {b} geschenkt. Wie viele sind es jetzt?") }, a + b, format!("{a} + {b} = {}", a + b)) }
        1 => { let b = r.entre(5, 40); let a = b + r.entre(8, 60 * grande); (match idi { Habla::Es => format!("En una caja hay {a} lápices y se gastan {b}. ¿Cuántos quedan?"), Habla::En => format!("There are {a} pencils in a box and {b} get used up. How many are left?"), Habla::De => format!("In einer Schachtel sind {a} Bleistifte, und {b} werden verbraucht. Wie viele bleiben übrig?") }, a - b, format!("{a} - {b} = {}", a - b)) }
        2 => { let (a, b, c) = (r.entre(20, 50), r.entre(3, 15), r.entre(3, 15)); (match idi { Habla::Es => format!("Un autobús lleva {a} personas. En una parada bajan {b} y suben {c}. ¿Cuántas van ahora?"), Habla::En => format!("A bus carries {a} people. At a stop {b} get off and {c} get on. How many are there now?"), Habla::De => format!("In einem Bus sind {a} Personen. An einer Haltestelle steigen {b} aus und {c} ein. Wie viele sind jetzt im Bus?") }, a - b + c, format!("{a} - {b} + {c} = {}", a - b + c)) }
        3 => { let (a, b) = (r.entre(3, 9 * grande), r.entre(4, 8)); (match idi { Habla::Es => format!("Hay {a} mesas con {b} sillas cada una. ¿Cuántas sillas hay en total?"), Habla::En => format!("There are {a} tables with {b} chairs each. How many chairs in total?"), Habla::De => format!("Es gibt {a} Tische mit je {b} Stühlen. Wie viele Stühle sind es insgesamt?") }, a * b, format!("{a} × {b} = {}", a * b)) }
        4 => { let (a, b) = (r.entre(4, 12 * grande), r.entre(3, 9)); (match idi { Habla::Es => format!("Se reparten {} caramelos entre {b} personas, a partes iguales. ¿Cuántos tocan a cada una?", a * b), Habla::En => format!("{} sweets are shared equally among {b} people. How many does each one get?", a * b), Habla::De => format!("{} Bonbons werden gerecht auf {b} Personen verteilt. Wie viele bekommt jede?", a * b) }, a, format!("{} : {b} = {a}", a * b)) }
        5 => { let (d, t) = (r.entre(8, 20), r.entre(6, 15 * grande)); (match idi { Habla::Es => format!("Un libro tiene {} páginas y {n} lee {d} cada día. ¿Cuántos días tarda en acabarlo?", d * t), Habla::En => format!("A book has {} pages and {n} reads {d} a day. How many days does it take to finish it?", d * t), Habla::De => format!("Ein Buch hat {} Seiten, und {n} liest jeden Tag {d}. Nach wie vielen Tagen ist es ausgelesen?", d * t) }, t, format!("{} : {d} = {t}", d * t)) }
        6 => { let (a, b, c, d) = (r.entre(2, 6), r.entre(1, 3), r.entre(2, 6), r.entre(2, 9)); (match idi { Habla::Es => format!("Un cuaderno cuesta {a} euros y un rotulador, {b}. ¿Cuántos euros cuestan {c} cuadernos y {d} rotuladores?"), Habla::En => format!("A notebook costs {a} euros and a marker {b}. How many euros are {c} notebooks and {d} markers?"), Habla::De => format!("Ein Heft kostet {a} Euro und ein Filzstift {b}. Wie viel Euro kosten {c} Hefte und {d} Filzstifte?") }, a * c + b * d, format!("{a} × {c} + {b} × {d} = {}", a * c + b * d)) }
        7 => { let (v, t) = (r.entre(6, 12) * 10, r.entre(2, 6)); (match idi { Habla::Es => format!("Un coche recorre {v} km cada hora. ¿Cuántos kilómetros hace en {t} horas?"), Habla::En => format!("A car covers {v} km every hour. How many kilometres does it cover in {t} hours?"), Habla::De => format!("Ein Auto fährt {v} km in der Stunde. Wie viele Kilometer fährt es in {t} Stunden?") }, v * t, format!("{v} × {t} = {}", v * t)) }
        8 => { let (h, m, t) = (r.entre(7, 20), r.entre(1, 11) * 5, r.entre(4, 22) * 5); let f = h * 60 + m + t; let s = hora(f / 60, f % 60); return p(&match idi { Habla::Es => format!("Un tren sale a las {} y tarda {t} minutos. ¿A qué hora llega? (como 9:05)", hora(h, m)), Habla::En => format!("A train leaves at {} and takes {t} minutes. What time does it arrive? (like 9:05)", hora(h, m)), Habla::De => format!("Ein Zug fährt um {} ab und braucht {t} Minuten. Wann kommt er an? (wie 9:05)", hora(h, m)) }, String::new(), Dibujo::Nada, Responde::Escribe { vale: vec![s.clone()] }, format!("{} + {t} min = {s}", hora(h, m))); }
        9 => { let (a, b, c) = (r.entre(2, 5), r.entre(3, 9), r.entre(2, 6)); (match idi { Habla::Es => format!("Con {a} kg de harina se hacen {b} panes. ¿Cuántos kg hacen falta para {} panes?", b * c), Habla::En => format!("{a} kg of flour make {b} loaves. How many kg are needed for {} loaves?", b * c), Habla::De => format!("Aus {a} kg Mehl werden {b} Brote. Wie viele kg braucht man für {} Brote?", b * c) }, a * c, format!("{} : {b} = {c}; {c} × {a} = {}", b * c, a * c)) }
        10 => { let (a, b, c) = (r.entre(3, 12), r.entre(3, 9), r.entre(1, 5)); (match idi { Habla::Es => format!("De una cuerda de {} metros se cortan {b} trozos iguales y sobran {c} metros. ¿Cuánto mide cada trozo?", a * b + c), Habla::En => format!("A {} metre rope is cut into {b} equal pieces and {c} metres are left over. How long is each piece?", a * b + c), Habla::De => format!("Ein {} Meter langes Seil wird in {b} gleiche Stücke geschnitten, und {c} Meter bleiben übrig. Wie viele Meter lang ist jedes Stück?", a * b + c) }, a, format!("{} - {c} = {}; {} : {b} = {a}", a * b + c, a * b, a * b)) }
        11 => { let (q, d) = (r.entre(4, 30) * 20, *r.elige(&[10, 15, 20, 25, 30, 40])); (match idi { Habla::Es => format!("Una bicicleta de {q} euros tiene un {d} % de descuento. ¿Cuántos euros se pagan?"), Habla::En => format!("A {q} euro bicycle has {d}% off. How many euros do you pay?"), Habla::De => format!("Ein Fahrrad für {q} Euro ist um {d} % reduziert. Wie viel Euro bezahlt man?") }, q - q * d / 100, format!("{q} × {d} : 100 = {}; {q} - {} = {}", q * d / 100, q * d / 100, q - q * d / 100)) }
        12 => { let (m, x, y) = (r.entre(5, 8), r.entre(4, 9), r.entre(4, 9)); let z = m * 3 - x - y; let (z, m) = if (0..=10).contains(&z) { (z, m) } else { (m, m) }; let (x, y) = if x + y + z == m * 3 { (x, y) } else { (m - 1, m + 1) }; (match idi { Habla::Es => format!("La media de tres notas es {m}. Dos de ellas son {x} y {y}. ¿Cuál es la tercera?"), Habla::En => format!("The average of three marks is {m}. Two of them are {x} and {y}. What is the third?"), Habla::De => format!("Der Durchschnitt von drei Zahlen ist {m}. Zwei davon sind {x} und {y}. Wie lautet die dritte?") }, z, format!("{m} × 3 = {}; {} - {x} - {y} = {z}", m * 3, m * 3)) }
        13 => { let a = r.entre(8, 80); (match idi { Habla::Es => format!("La suma de dos números seguidos es {}. ¿Cuál es el menor?", 2 * a + 1), Habla::En => format!("Two consecutive numbers add up to {}. Which is the smaller one?", 2 * a + 1), Habla::De => format!("Zwei aufeinanderfolgende Zahlen ergeben zusammen {}. Welche ist die kleinere?", 2 * a + 1) }, a, format!("x + (x + 1) = {}; 2x = {}; x = {a}", 2 * a + 1, 2 * a)) }
        14 => { let (q, x) = (r.entre(2, 5), r.entre(4, 14)); (match idi { Habla::Es => format!("{n} tiene {q} veces la edad de su prima. Entre las dos personas suman {} años. ¿Cuántos tiene la prima?", (q + 1) * x), Habla::En => format!("{n} is {q} times as old as a cousin. Together they are {} years old. How old is the cousin?", (q + 1) * x), Habla::De => format!("{n} ist {q}-mal so alt wie die Cousine. Zusammen sind sie {} Jahre alt. Wie alt ist die Cousine?", (q + 1) * x) }, x, format!("x + {q}x = {}; {}x = {}; x = {x}", (q + 1) * x, q + 1, (q + 1) * x)) }
        _ => { let (e, s, t) = (r.entre(9, 20), r.entre(2, 7), r.entre(5, 30)); (match idi { Habla::Es => format!("Un grifo echa {e} litros por minuto y un desagüe quita {s}. ¿Cuántos minutos tarda en llenarse un depósito de {} litros?", (e - s) * t), Habla::En => format!("A tap pours {e} litres a minute and a drain takes away {s}. How many minutes does it take to fill a {} litre tank?", (e - s) * t), Habla::De => format!("Aus einem Hahn fließen {e} Liter pro Minute, und durch den Abfluss gehen {s} verloren. Wie viele Minuten dauert es, bis ein Becken mit {} Litern voll ist?", (e - s) * t) }, t, format!("{e} - {s} = {}; {} : {} = {t}", e - s, (e - s) * t, e - s)) }
    };
    p(&t, String::new(), Dibujo::Nada, escribe(b), por)
}
fn medidas(k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    // de la grande a la pequeña, y cuántas hay
    const U: [([&str; 3], [&str; 3], i64, i64); 12] = [(["metros", "metres", "Meter"], ["centímetros", "centimetres", "Zentimeter"], 100, 8), (["kilos", "kilos", "Kilogramm"], ["gramos", "grams", "Gramm"], 1000, 8), (["minutos", "minutes", "Minuten"], ["segundos", "seconds", "Sekunden"], 60, 8), (["días", "days", "Tage"], ["horas", "hours", "Stunden"], 24, 8), (["kilómetros", "kilometres", "Kilometer"], ["metros", "metres", "Meter"], 1000, 8), (["litros", "litres", "Liter"], ["mililitros", "millilitres", "Milliliter"], 1000, 9), (["horas", "hours", "Stunden"], ["minutos", "minutes", "Minuten"], 60, 9), (["centímetros", "centimetres", "Zentimeter"], ["milímetros", "millimetres", "Millimeter"], 10, 9), (["toneladas", "tonnes", "Tonnen"], ["kilos", "kilos", "Kilogramm"], 1000, 10), (["horas", "hours", "Stunden"], ["segundos", "seconds", "Sekunden"], 3600, 11), (["metros cuadrados", "square metres", "Quadratmeter"], ["centímetros cuadrados", "square centimetres", "Quadratzentimeter"], 10000, 12), (["hectáreas", "hectares", "Hektar"], ["metros cuadrados", "square metres", "Quadratmeter"], 10000, 12)];
    let v: Vec<_> = U.iter().filter(|u| u.3 <= k).collect();
    let u = *r.elige(&v);
    let (g, q) = (u.0[idi as usize], u.1[idi as usize]);
    let n = r.entre(2, if k < 10 { 9 } else { 30 });
    let por = format!("1 {} = {} {q}", match idi { Habla::Es => g.trim_end_matches(" cuadrados").trim_end_matches('s'), Habla::En => g.trim_end_matches('s'), Habla::De => if g == "Tage" { "Tag" } else { g.trim_end_matches('n') } }, u.2);
    if k >= 10 && u.2 % 10 == 0 && r.n(3) == 0 && u.2 != 60 && u.2 != 3600 { // con decimales
        let m = n * 10 + r.entre(1, 9);
        return p(&match idi { Habla::Es => format!("¿Cuántos {q} son {} {g}?", decimal(m, idi)), Habla::En => format!("How many {q} are {} {g}?", decimal(m, idi)), Habla::De => format!("Wie viele {q} sind {} {g}?", decimal(m, idi)) }, String::new(), Dibujo::Nada, escribe(m * u.2 / 10), por);
    }
    if k >= 9 && r.n(2) == 0 { p(&match idi { Habla::Es => format!("¿Cuántos {g} son {} {q}?", n * u.2).replace("Cuántos toneladas", "Cuántas toneladas").replace("Cuántos horas", "Cuántas horas").replace("Cuántos hectáreas", "Cuántas hectáreas"), Habla::En => format!("How many {g} are {} {q}?", n * u.2), Habla::De => format!("Wie viele {g} sind {} {q}?", n * u.2) }, String::new(), Dibujo::Nada, escribe(n), por) }
    else { p(&match idi { Habla::Es => format!("¿Cuántos {q} son {n} {g}?").replace("Cuántos horas", "Cuántas horas"), Habla::En => format!("How many {q} are {n} {g}?"), Habla::De => format!("Wie viele {q} sind {n} {g}?") }, String::new(), Dibujo::Nada, numeros(n * u.2, &[n * u.2 * 10, n * u.2 / 10, n + u.2, n * 100], false, r), por) }
}
fn geometria(edad: i64, k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    const F: [(&str, &str, u32, &str); 7] = [("triángulo", "triangle", 3, "Dreieck"), ("cuadrado", "square", 4, "Quadrat"), ("pentágono", "pentagon", 5, "Fünfeck"), ("hexágono", "hexagon", 6, "Sechseck"), ("heptágono", "heptagon", 7, "Siebeneck"), ("octógono", "octagon", 8, "Achteck"), ("decágono", "decagon", 10, "Zehneck")];
    let (a, b) = (r.entre(3, 12 + k), r.entre(2, 9 + k / 2));
    let (a, b) = if a == b { (a + 1, b) } else { (a, b) };
    let ops: &[usize] = match edad { 8 => &[0, 1, 2], 9 => &[0, 1, 2, 2], 10 => &[0, 2, 3, 3], 11 => &[2, 3, 4, 5], 12 => &[3, 4, 5, 6], 13 => &[4, 5, 6, 7], _ => &[4, 6, 7, 8, 8] };
    match *r.elige(ops) {
        0 => { let f = r.elige(&F); let n = |f: &(&str, &str, u32, &str)| di(idi, f.0, f.1, f.3).to_string(); p(di(idi, "¿Cómo se llama esta figura?", "What is this shape called?", "Wie heißt diese Figur?"), String::new(), Dibujo::Poligono(f.2), { let mut m: Vec<String> = F.iter().filter(|x| x.2 != f.2).map(n).collect(); r.baraja(&mut m); opciones(n(f), m, r) }, match idi { Habla::Es => format!("Tiene {} lados: es un {}.", f.2, f.0), Habla::En => format!("It has {} sides: it is {} {}.", f.2, if f.2 == 8 { "an" } else { "a" }, f.1), Habla::De => format!("Sie hat {} Seiten: Es ist ein {}.", f.2, f.3) }) }
        1 => { let f = r.elige(&F); p(&match idi { Habla::Es => format!("¿Cuántos lados tiene un {}?", f.0), Habla::En => format!("How many sides does {} {} have?", if f.2 == 8 { "an" } else { "a" }, f.1), Habla::De => format!("Wie viele Seiten hat ein {}?", f.3) }, String::new(), Dibujo::Nada, numeros(f.2 as i64, &[f.2 as i64 + 1, f.2 as i64 - 1, f.2 as i64 + 2], false, r), match idi { Habla::Es => format!("Un {} tiene {} lados.", f.0, f.2), Habla::En => format!("{} sides.", f.2), Habla::De => format!("Ein {} hat {} Seiten.", f.3, f.2) }) }
        2 => p(di(idi, "¿Cuánto mide el perímetro (todo el borde), en centímetros?", "What is the perimeter (the whole edge), in centimetres?", "Wie groß ist der Umfang (der ganze Rand) in Zentimetern?"), String::new(), Dibujo::Rectangulo { a: a as u32, b: b as u32 }, if k < 10 { numeros(2 * (a + b), &[a + b, a * b, 2 * a + b], false, r) } else { escribe(2 * (a + b)) }, format!("{a} + {b} + {a} + {b} = {} cm", 2 * (a + b))),
        3 => p(di(idi, "¿Cuánto mide el área (lo de dentro), en centímetros cuadrados?", "What is the area (the inside), in square centimetres?", "Wie groß ist die Fläche (das Innere) in Quadratzentimetern?"), String::new(), Dibujo::Rectangulo { a: a as u32, b: b as u32 }, escribe(a * b), format!("{a} × {b} = {} cm²", a * b)),
        4 => { let b2 = b * 2; p(di(idi, "¿Cuánto mide el área del triángulo, en centímetros cuadrados?", "What is the area of the triangle, in square centimetres?", "Wie groß ist die Fläche des Dreiecks in Quadratzentimetern?"), String::new(), Dibujo::Triangulo { b: b2 as u32, h: a as u32, recto: false }, escribe(b2 * a / 2), format!("{} {b2} × {a} : 2 = {} cm²", di(idi, "Base por altura entre dos:", "Base times height over two:", "Grundseite mal Höhe durch zwei:"), b2 * a / 2)) }
        5 => { let x = r.entre(20, 100); let y = r.entre(20, 160 - x); p(&match idi { Habla::Es => format!("Dos ángulos de un triángulo miden {x}° y {y}°. ¿Cuántos grados mide el tercero?"), Habla::En => format!("Two angles of a triangle are {x}° and {y}°. How many degrees is the third?"), Habla::De => format!("Zwei Winkel eines Dreiecks haben {x}° und {y}°. Wie viel Grad hat der dritte?") }, String::new(), Dibujo::Nada, escribe(180 - x - y), format!("180 - {x} - {y} = {}", 180 - x - y)) }
        6 => { let f = r.elige(&F[2..]); let n = f.2 as i64; p(&match idi { Habla::Es => format!("¿Cuántos grados suman los ángulos de dentro de un {}?", f.0), Habla::En => format!("How many degrees do the inside angles of {} {} add up to?", if n == 8 { "an" } else { "a" }, f.1), Habla::De => format!("Wie viel Grad haben die Innenwinkel zusammen? Figur: {}", f.3) }, String::new(), Dibujo::Poligono(f.2), numeros((n - 2) * 180, &[n * 180, (n - 1) * 180, 360, (n - 2) * 90], false, r), format!("({n} - 2) × 180 = {}°", (n - 2) * 180)) }
        7 => { let c = r.entre(1, 10); if r.n(2) == 0 { p(di(idi, "¿Cuánto mide el área del círculo, en centímetros cuadrados? Usa 3,14 como pi.", "What is the area of the circle, in square centimetres? Use 3.14 for pi.", "Wie groß ist die Kreisfläche in Quadratzentimetern? Rechne mit 3,14 für Pi."), String::new(), Dibujo::Circulo { r: (c * 10) as u32 }, escribe(314 * c * c), format!("3{}14 × {} × {} = {} cm²", idi.coma(), c * 10, c * 10, 314 * c * c)) } else { p(di(idi, "¿Cuánto mide la circunferencia (el borde), en centímetros? Usa 3,14 como pi.", "What is the circumference (the edge), in centimetres? Use 3.14 for pi.", "Wie groß ist der Kreisumfang (der Rand) in Zentimetern? Rechne mit 3,14 für Pi."), String::new(), Dibujo::Circulo { r: (c * 50) as u32 }, escribe(314 * c), format!("2 × 3{}14 × {} = {} cm", idi.coma(), c * 50, 314 * c)) } }
        _ => { const T: [(i64, i64, i64); 5] = [(3, 4, 5), (5, 12, 13), (8, 15, 17), (7, 24, 25), (20, 21, 29)]; let t = r.elige(&T); let m = r.entre(1, if t.2 < 14 { 5 } else { 2 }); let (x, y, z) = (t.0 * m, t.1 * m, t.2 * m); let d = Dibujo::Triangulo { b: y as u32, h: x as u32, recto: true }; p(di(idi, "Es un triángulo rectángulo. ¿Cuántos centímetros mide el lado largo (la hipotenusa)?", "It is a right-angled triangle. How many centimetres is the long side (the hypotenuse)?", "Es ist ein rechtwinkliges Dreieck. Wie viele Zentimeter lang ist die lange Seite (die Hypotenuse)?"), String::new(), d, escribe(z), format!("{x}² + {y}² = {} = {z}²", z * z)) }
    }
}
fn frac(n: i64, d: i64) -> String { let g = mcd(n, d).max(1); if d / g == 1 { (n / g).to_string() } else { format!("{}/{}", n / g, d / g) } }
fn fracciones(edad: i64, k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let ops: &[usize] = match edad { 9 => &[0, 0, 1], 10 => &[0, 1, 2, 3], 11 => &[1, 2, 3, 3, 4], 12 => &[2, 3, 4, 4, 5], _ => &[2, 4, 5, 5, 6] };
    let simple = di(idi, "Escríbelo como 3/4, simplificado.", "Write it like 3/4, in its simplest form.", "Schreib es wie 3/4, vollständig gekürzt.");
    match *r.elige(ops) {
        0 => { let d = r.entre(2, 8 + (k - 9).min(4)); let n = r.entre(1, d - 1); let malas = vec![format!("{n}/{}", d - n + 1), format!("{}/{d}", d - n), format!("{d}/{n}"), format!("{}/{d}", n + 1), format!("{n}/{}", d + 1)]; let bien = format!("{n}/{d}"); let malas = malas.into_iter().filter(|m| { let (x, y) = m.split_once('/').unwrap_or(("1", "1")); let (x, y): (i64, i64) = (x.parse().unwrap_or(1), y.parse().unwrap_or(1)); x * d != n * y }).collect(); p(di(idi, "¿Qué parte está pintada?", "What part is coloured?", "Welcher Teil ist ausgemalt?"), String::new(), Dibujo::Fraccion { n: n as u32, d: d as u32, circulo: r.n(2) == 0 }, opciones(bien, malas, r), match idi { Habla::Es => format!("Hay {d} partes iguales. Pintadas: {n}. Se escribe {n}/{d}."), Habla::En => format!("There are {d} equal parts. Coloured: {n}. We write {n}/{d}."), Habla::De => format!("Es gibt {d} gleiche Teile. Ausgemalt: {n}. Man schreibt {n}/{d}.") }) }
        1 => { let d = r.entre(3, 9); let (n, m) = (r.entre(1, d - 2), r.entre(2, d - 1)); let m = if m == n { n + 1 } else { m }; p(di(idi, "¿Cuál es mayor?", "Which one is greater?", "Was ist größer?"), String::new(), Dibujo::Nada, if r.n(2) == 0 { opciones(format!("{}/{d}", n.max(m)), vec![format!("{}/{d}", n.min(m))], r) } else { opciones(format!("{n}/{}", d), vec![format!("{n}/{}", d + r.entre(1, 5))], r) }, di(idi, "Con el mismo número abajo, gana el de arriba más grande; con el mismo arriba, el de abajo más pequeño.", "With the same bottom number, the bigger top wins; with the same top, the smaller bottom.", "Steht unten die gleiche Zahl, gewinnt die größere obere; steht oben die gleiche, gewinnt die kleinere untere.").to_string()) }
        2 => { let (n, d) = loop { let d = r.entre(2, 9); let n = r.entre(1, d - 1); if mcd(n, d) == 1 { break (n, d); } }; let m = r.entre(2, 6); p(&match idi { Habla::Es => format!("Simplifica {}/{} todo lo que se pueda.", n * m, d * m), Habla::En => format!("Simplify {}/{} as much as possible.", n * m, d * m), Habla::De => format!("Kürze {}/{} so weit wie möglich.", n * m, d * m) }, format!("{}/{}", n * m, d * m), Dibujo::Nada, Responde::Escribe { vale: vec![format!("{n}/{d}")] }, match idi { Habla::Es => format!("Se dividen los dos entre {m}: {n}/{d}."), Habla::En => format!("Divide both by {m}: {n}/{d}."), Habla::De => format!("Beide werden durch {m} geteilt: {n}/{d}.") }) }
        3 => { let d = r.entre(4, 12); let x = r.entre(1, d - 2); let y = r.entre(1, d - x); p(simple, format!("{x}/{d} + {y}/{d}"), Dibujo::Nada, Responde::Escribe { vale: vec![frac(x + y, d), format!("{}/{d}", x + y)] }, format!("{x}/{d} + {y}/{d} = {}/{d}{}", x + y, if mcd(x + y, d) > 1 { format!(" = {}", frac(x + y, d)) } else { String::new() })) }
        4 => { let (a, b) = (r.entre(2, 6), r.entre(2, 6)); let b = if a == b { a + 1 } else { b }; let (x, y) = (r.entre(1, a - 1), r.entre(1, b - 1)); let menos = r.n(2) == 0 && x * b > y * a; let n = if menos { x * b - y * a } else { x * b + y * a }; let s = if menos { '-' } else { '+' }; p(simple, format!("{x}/{a} {s} {y}/{b}"), Dibujo::Nada, Responde::Escribe { vale: vec![frac(n, a * b)] }, format!("{}/{} {s} {}/{} = {}", x * b, a * b, y * a, a * b, frac(n, a * b))) }
        5 => { let (a, b, x, y) = (r.entre(2, 9), r.entre(2, 9), r.entre(1, 7), r.entre(1, 7)); if r.n(2) == 0 { p(simple, format!("{x}/{a} × {y}/{b}"), Dibujo::Nada, Responde::Escribe { vale: vec![frac(x * y, a * b)] }, format!("({x} × {y})/({a} × {b}) = {}/{} = {}", x * y, a * b, frac(x * y, a * b))) } else { p(simple, format!("{x}/{a} : {y}/{b}"), Dibujo::Nada, Responde::Escribe { vale: vec![frac(x * b, a * y)] }, format!("({x} × {b})/({a} × {y}) = {}", frac(x * b, a * y))) } }
        _ => { let d = r.entre(3, 9); let n = r.entre(2, d - 1); let t = r.entre(3, 12) * d; p(&match idi { Habla::Es => format!("¿Cuánto es {n}/{d} de {t}?"), Habla::En => format!("How much is {n}/{d} of {t}?"), Habla::De => format!("Wie viel ist {n}/{d} von {t}?") }, String::new(), Dibujo::Nada, escribe(t / d * n), format!("{t} : {d} = {}; {} × {n} = {}", t / d, t / d, t / d * n)) }
    }
}
fn primo(n: i64) -> bool { n > 1 && (2..n).take_while(|d| d * d <= n).all(|d| n % d != 0) }
fn divisores(k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    match r.n(if k < 11 { 3 } else { 5 }) {
        0 => { let d = r.entre(3, 9); let b = d * r.entre(4, 12); let mut m: Vec<String> = Vec::new(); while m.len() < 3 { let x = r.entre(d * 3, d * 13); if x % d != 0 && !m.contains(&x.to_string()) { m.push(x.to_string()); } } p(&match idi { Habla::Es => format!("¿Cuál es múltiplo de {d}?"), Habla::En => format!("Which one is a multiple of {d}?"), Habla::De => format!("Welche Zahl ist ein Vielfaches von {d}?") }, String::new(), Dibujo::Nada, opciones(b.to_string(), m, r), format!("{d} × {} = {b}", b / d)) }
        1 => { let b = *r.elige(&[7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71]); let mut m: Vec<i64> = vec![9, 15, 21, 27, 33, 39, 49, 51, 57, 63, 69, 77, 87, 91]; r.baraja(&mut m); debug_assert!(primo(b) && m.iter().all(|&x| !primo(x))); p(di(idi, "¿Cuál es un número primo?", "Which one is a prime number?", "Welche Zahl ist eine Primzahl?"), String::new(), Dibujo::Nada, opciones(b.to_string(), m.iter().take(3).map(|x| x.to_string()).collect(), r), match idi { Habla::Es => format!("{b} solo se puede dividir exactamente entre 1 y entre {b}."), Habla::En => format!("{b} can only be divided exactly by 1 and by {b}."), Habla::De => format!("{b} ist nur durch 1 und durch {b} ohne Rest teilbar.") }) }
        2 => { let n = *r.elige(&[12, 18, 20, 24, 28, 30, 36, 40, 42, 45, 48, 60]); let d: Vec<i64> = (2..n).filter(|d| n % d == 0).collect(); let no: Vec<String> = (2..n).filter(|d| n % d != 0).map(|d| d.to_string()).collect(); let b = *r.elige(&d); let mut no = no; r.baraja(&mut no); p(&match idi { Habla::Es => format!("¿Cuál es divisor de {n}?"), Habla::En => format!("Which one is a factor of {n}?"), Habla::De => format!("Welche Zahl ist ein Teiler von {n}?") }, String::new(), Dibujo::Nada, opciones(b.to_string(), no, r), format!("{b} × {} = {n}", n / b)) }
        3 => { let g = r.entre(2, 9); let (x, y) = loop { let (x, y) = (r.entre(2, 7), r.entre(2, 7)); if x != y && mcd(x, y) == 1 { break (x, y); } }; p(&match idi { Habla::Es => format!("¿Cuál es el máximo común divisor de {} y {}?", g * x, g * y), Habla::En => format!("What is the greatest common factor of {} and {}?", g * x, g * y), Habla::De => format!("Was ist der größte gemeinsame Teiler von {} und {}?", g * x, g * y) }, String::new(), Dibujo::Nada, escribe(g), format!("{} = {g} × {x}; {} = {g} × {y}", g * x, g * y)) }
        _ => { let (x, y) = loop { let (x, y) = (r.entre(3, 12), r.entre(4, 15)); if x != y { break (x, y); } }; let m = x * y / mcd(x, y); p(&match idi { Habla::Es => format!("¿Cuál es el mínimo común múltiplo de {x} y {y}?"), Habla::En => format!("What is the least common multiple of {x} and {y}?"), Habla::De => format!("Was ist das kleinste gemeinsame Vielfache von {x} und {y}?") }, String::new(), Dibujo::Nada, escribe(m), format!("{x} × {} = {m}; {y} × {} = {m}", m / x, m / y)) }
    }
}
fn porcentajes(k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let d = *r.elige(if k < 12 { &[10, 20, 25, 50][..] } else { &[5, 10, 15, 20, 25, 30, 40, 60, 75, 80][..] });
    let q = r.entre(2, 30) * 20;
    match r.n(if k < 13 { 2 } else { 4 }) {
        0 | 1 => p(&match idi { Habla::Es => format!("¿Cuánto es el {d} % de {q}?"), Habla::En => format!("How much is {d}% of {q}?"), Habla::De => format!("Wie viel sind {d} % von {q}?") }, String::new(), Dibujo::Nada, escribe(q * d / 100), format!("{q} × {d} : 100 = {}", q * d / 100)),
        2 => { let t = *r.elige(&[20, 25, 40, 50, 80, 200]); let n = t * d / 100; let d = n * 100 / t; p(&match idi { Habla::Es => format!("En una clase de {t} personas, {n} van en bici. ¿Qué porcentaje es?"), Habla::En => format!("In a group of {t} people, {n} ride a bike. What percentage is it?"), Habla::De => format!("In einer Gruppe von {t} Personen fahren {n} mit dem Rad. Wie viel Prozent sind das?") }, String::new(), Dibujo::Nada, escribe(d), format!("{n} × 100 : {t} = {d} %")) }
        _ => { p(&match idi { Habla::Es => format!("Algo cuesta {q} euros y sube un {d} %. ¿Cuánto cuesta ahora?"), Habla::En => format!("Something costs {q} euros and goes up {d}%. How much is it now?"), Habla::De => format!("Etwas kostet {q} Euro und wird {d} % teurer. Wie viel kostet es jetzt?") }, String::new(), Dibujo::Nada, escribe(q + q * d / 100), format!("{q} + {} = {}", q * d / 100, q + q * d / 100)) }
    }
}
fn potencias(k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    const S: [&str; 10] = ["⁰", "¹", "²", "³", "⁴", "⁵", "⁶", "⁷", "⁸", "⁹"];
    let cuanto = di(idi, "¿Cuánto es?", "How much is it?", "Wie viel ist das?");
    match r.n(if k < 14 { 3 } else { 4 }) {
        0 => { let (b, e) = *r.elige(&[(2, 3), (2, 4), (2, 5), (2, 6), (3, 3), (3, 4), (4, 3), (5, 3), (10, 3), (10, 4), (7, 2), (8, 2), (9, 2), (12, 2), (6, 3), (1, 7)]); let mut v = 1; for _ in 0..e { v *= b; } p(cuanto, format!("{b}{}", S[e as usize]), Dibujo::Nada, escribe(v), format!("{}= {v}", format!("{b} × ").repeat(e as usize).trim_end_matches("× "))) }
        1 => { let n = r.entre(3, 15); p(cuanto, format!("√{}", n * n), Dibujo::Nada, escribe(n), format!("{n} × {n} = {}", n * n)) }
        2 => { let n = r.entre(11, 20); p(cuanto, format!("{n}²"), Dibujo::Nada, escribe(n * n), format!("{n} × {n} = {}", n * n)) }
        _ => { let (b, x, y) = (*r.elige(&[2, 3, 5, 7, 10]), r.entre(2, 4), r.entre(2, 5)); let por = r.n(2) == 0; let (x, y) = if por { (x, y) } else { (x + y, y) }; let e = if por { x + y } else { x - y }; p(di(idi, "¿Con qué exponente queda en una sola potencia?", "Which exponent does it have as a single power?", "Welchen Exponenten hat es als eine einzige Potenz?"), format!("{b}{} {} {b}{} = {b}?", S[x as usize % 10], if por { '×' } else { ':' }, S[y as usize % 10]), Dibujo::Nada, escribe(e), if por { format!("{x} + {y} = {e}") } else { format!("{x} - {y} = {e}") }) }
    }
}
fn ecuaciones(k: i64, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let q = di(idi, "¿Cuánto vale x?", "What is x?", "Wie viel ist x?");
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
        for k in 8..=16 { for _ in 0..600 { let q = calculo(k, Habla::Es, &mut r).unwrap(); if let Some(v) = valor(&q.grande) { assert_eq!(q.responde.buena(), v.to_string(), "{q:?}"); n += 1; } } }
        assert!(n > 4000, "{n}");
        for _ in 0..2000 { let q = ecuaciones(16, Habla::Es, &mut r).unwrap(); let x: i64 = q.responde.buena().parse().unwrap(); if let Some((a, b)) = q.grande.split_once(" = ") { if let Ok(b) = b.parse::<i64>() { if let Some((c, d)) = a.split_once("x + ").filter(|_| !a.contains('(')) { let c: i64 = if c.is_empty() { 1 } else { c.parse().unwrap() }; assert_eq!(c * x + d.parse::<i64>().unwrap(), b, "{q:?}"); } } } }
    }
    #[test]
    fn fracciones_y_problemas_enteros() {
        let mut r = Azar::nuevo(5);
        assert_eq!((frac(6, 8), frac(8, 4), frac(3, 7)), ("3/4".to_string(), "2".to_string(), "3/7".to_string()));
        for e in 8..=14 { for k in 0..3 { for _ in 0..400 { let q = problemas(e, e + k, Habla::Es, &mut r).unwrap(); let b = q.responde.buena(); assert!(b.contains(':') || b.parse::<i64>().is_ok_and(|n| n >= 0), "{q:?}"); } } }
        for _ in 0..3000 { let q = porcentajes(14, Habla::Es, &mut r).unwrap(); assert!(q.explica.ends_with(&q.responde.buena()) || q.explica.ends_with('%'), "{q:?}"); }
    }
}
