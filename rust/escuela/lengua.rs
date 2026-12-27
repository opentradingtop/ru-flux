//! Lengua española: ortografía, tildes, sílabas, verbos, vocabulario, clases de palabras, frases y lecturas. Los datos, en `datos/lengua.txt`.
//! Partir en sílabas y saber si una palabra lleva tilde lo hace el programa con las reglas; las pruebas lo comparan con palabras ya partidas a mano.
use crate::ingles::{de, lectura, ordena, para, uno};
use crate::{act, di, opciones, Actividad, Azar, Dibujo, Habla, Pregunta, Responde};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub const DATOS: &str = include_str!("datos/lengua.txt");
pub const ACTIVIDADES: &[Actividad] = &[
    act("len.ortografia", "Ortografía", "Spelling", "Rechtschreibung", 8, 14),
    act("len.tildes", "Las tildes", "Accents", "Die Akzente", 8, 14),
    act("len.silabas", "Sílabas", "Syllables", "Silben", 8, 12),
    act("len.vocabulario", "Sinónimos y contrarios", "Synonyms and opposites", "Synonyme und Gegenteile", 8, 14),
    act("len.confusas", "Palabras que se confunden", "Words that get mixed up", "Verwechselbare Wörter", 8, 14),
    act("len.verbos", "Verbos", "Verbs", "Verben", 8, 14),
    act("len.clases", "Clases de palabras", "Parts of speech", "Wortarten", 8, 14),
    act("len.frases", "Ordena la frase", "Put it in order", "Bring den Satz in Ordnung", 8, 12),
    act("len.sujeto", "Sujeto y predicado", "Subject and predicate", "Subjekt und Prädikat", 10, 13),
    act("len.lectura", "Lee y contesta", "Read and answer", "Lies und antworte", 8, 14),
];
fn sin_tilde(c: char) -> char { match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' => 'u', _ => c } }
fn con_tilde(c: char) -> char { match c { 'a' => 'á', 'e' => 'é', 'i' => 'í', 'o' => 'ó', 'u' => 'ú', _ => c } }
fn vocal(c: char) -> bool { "aeiouáéíóúü".contains(c) }
fn fuerte(c: char) -> bool { "aeoáéíóú".contains(c) }
/// Parte una palabra en sílabas.
pub fn silabas(p: &str) -> Vec<String> {
    let c: Vec<char> = p.to_lowercase().chars().collect();
    // los núcleos: vocales que van juntas. La u de que, qui, gue, gui no suena
    let muda = |i: usize| c[i] == 'u' && i > 0 && i + 1 < c.len() && ((c[i - 1] == 'q') || (c[i - 1] == 'g' && "eiéí".contains(c[i + 1])));
    let suena = |i: usize| (vocal(c[i]) && !muda(i)) || (c[i] == 'y' && i + 1 == c.len());
    let mut corte = Vec::new(); // dónde empieza cada sílaba, menos la primera
    let mut antes: Option<usize> = None; // la última vocal vista
    for i in 0..c.len() {
        if !suena(i) { continue; }
        if let Some(a) = antes {
            // las consonantes que hay entre medias
            let entre: Vec<usize> = (a + 1..i).filter(|&k| !muda(k)).collect();
            if entre.is_empty() {
                if (fuerte(c[a]) && fuerte(c[i])) || c[a] == c[i] { corte.push(i); } // dos fuertes: hiato
            } else {
                // el grupo de consonantes: ch, ll, rr y consonante + l o r van juntas
                let u = i - (if muda(i - 1) { 1 } else { 0 });
                let ini = a + 1;
                let k = u - ini; // cuántas letras
                let junta = |x: char, y: char| matches!((x, y), ('c', 'h') | ('l', 'l') | ('r', 'r') | ('q', _)) || ("pbcgf".contains(x) && "lr".contains(y)) || ("td".contains(x) && y == 'r');
                let atras = if k >= 2 && junta(c[u - 2], c[u - 1]) { 2 } else { 1 };
                corte.push(u - atras);
            }
        }
        antes = Some(i);
    }
    let mut v = Vec::new();
    let mut d = 0;
    for x in corte.into_iter().chain([c.len()]) { if x > d { v.push(c[d..x].iter().collect()); d = x; } }
    v
}
/// La sílaba fuerte, contando desde el final: 1 aguda, 2 llana, 3 esdrújula.
pub fn tonica(p: &str) -> usize {
    let s = silabas(p);
    if let Some(i) = s.iter().rposition(|x| x.chars().any(|c| "áéíóú".contains(c))) { return s.len() - i; }
    if s.len() < 2 { 1 } else if p.ends_with(|c: char| vocal(c) || c == 'n' || c == 's') { 2 } else { 1 }
}
fn clase(n: usize, idi: Habla) -> &'static str { match n { 1 => di(idi, "aguda", "aguda (stress at the end)", "aguda (Betonung am Ende)"), 2 => di(idi, "llana", "llana (stress on the last but one)", "llana (vorletzte Silbe betont)"), _ => di(idi, "esdrújula", "esdrújula (stress before that)", "esdrújula (davor betont)") } }
fn por_que_tilde(p: &str, idi: Habla) -> String {
    let fin = p.chars().last().unwrap_or(' ');
    let ns = vocal(fin) || fin == 'n' || fin == 's';
    let c: Vec<char> = p.chars().collect();
    // hiato: i o u con tilde al lado de a, e, o
    let hiato = c.iter().enumerate().any(|(i, x)| "íú".contains(*x) && ((i > 0 && "aeo".contains(c[i - 1])) || (i + 1 < c.len() && "aeo".contains(c[i + 1]))));
    if hiato { return di(idi, "La i o la u fuerte junto a otra vocal lleva siempre tilde.", "A stressed i or u next to another vowel always has an accent.", "Ein betontes i oder u neben einem anderen Vokal hat immer einen Akzent.").to_string(); }
    match tonica(p) { 1 => di(idi, "Es aguda y acaba en vocal, n o s: lleva tilde.", "The stress is at the end and it ends in a vowel, n or s: it has an accent.", "Die Betonung liegt am Ende, und das Wort endet auf Vokal, n oder s: mit Akzent."), 2 if !ns || p.ends_with("ps") => di(idi, "Es llana y no acaba en vocal, n o s: lleva tilde.", "The stress is on the last but one and it does not end in a vowel, n or s: it has an accent.", "Die vorletzte Silbe ist betont, und das Wort endet nicht auf Vokal, n oder s: mit Akzent."), 2 => di(idi, "Es llana.", "The stress is on the last but one.", "Die vorletzte Silbe ist betont."), _ => di(idi, "Es esdrújula: todas llevan tilde.", "The stress is before the last two syllables: all of them have an accent.", "Die Betonung liegt vor den letzten beiden Silben: immer mit Akzent.") }.to_string()
}
pub const PERSONAS: [(&str, &str, &str); 6] = [("yo", "I", "ich"), ("tú", "you", "du"), ("ella", "she", "sie"), ("nosotros", "we", "wir"), ("vosotros", "you (plural)", "ihr"), ("ellos", "they", "sie, Mehrzahl")];
const TIEMPOS: [(&str, &str, &str, u32, &str); 6] = [("presente", "hoy", "present: today", 8, "Gegenwart: heute"), ("pasado", "ayer", "past: yesterday", 9, "Vergangenheit: gestern"), ("futuro", "mañana", "future: tomorrow", 9, "Zukunft: morgen"), ("imperfecto", "antes, siempre", "imperfect: I used to...", 11, "Imperfekt: früher immer"), ("condicional", "si pudiera", "conditional: I would...", 12, "Konditional: ich würde..."), ("subjuntivo", "ojalá", "subjunctive: I wish...", 12, "Subjunktiv: hoffentlich")];
/// La forma de un verbo regular.
pub fn conjuga(v: &str, tiempo: &str, persona: usize) -> Option<String> {
    let raiz = v.get(..v.len().checked_sub(2)?)?;
    let ar = v.ends_with("ar");
    let ir = v.ends_with("ir");
    let t: [&str; 6] = match tiempo {
        "presente" => if ar { ["o", "as", "a", "amos", "áis", "an"] } else if ir { ["o", "es", "e", "imos", "ís", "en"] } else { ["o", "es", "e", "emos", "éis", "en"] },
        "pasado" => if ar { ["é", "aste", "ó", "amos", "asteis", "aron"] } else { ["í", "iste", "ió", "imos", "isteis", "ieron"] },
        "imperfecto" => if ar { ["aba", "abas", "aba", "ábamos", "abais", "aban"] } else { ["ía", "ías", "ía", "íamos", "íais", "ían"] },
        "futuro" => return Some(format!("{v}{}", ["é", "ás", "á", "emos", "éis", "án"].get(persona)?)),
        "condicional" => return Some(format!("{v}{}", ["ía", "ías", "ía", "íamos", "íais", "ían"].get(persona)?)),
        "subjuntivo" => if ar { ["e", "es", "e", "emos", "éis", "en"] } else { ["a", "as", "a", "amos", "áis", "an"] },
        _ => return None,
    };
    Some(format!("{raiz}{}", t.get(persona)?))
}
pub fn pregunta(a: &str, edad: u32, nivel: u32, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let nada = |pide: &str, grande: String, responde: Responde, explica: String| Some(Pregunta { pide: pide.to_string(), grande, dibujo: Dibujo::Nada, responde, explica });
    let hueco = |clase: &str, r: &mut Azar| -> Option<Pregunta> {
        let v = de(DATOS, clase, 7);
        let g = uno(&v, edad, r);
        let mut o = g[3].split(';').map(String::from);
        let b = o.next()?;
        Some(Pregunta { pide: di(idi, "¿Qué falta en la frase?", "What is missing?", "Was fehlt im Satz?").to_string(), grande: g[2].to_string(), dibujo: Dibujo::Nada, responde: opciones(b, o.collect(), r), explica: g[[4, 5, 6][idi as usize]].to_string() })
    };
    match a {
        "ortografia" => {
            let v = de(DATOS, "ort", 6);
            let p = uno(&v, edad, r);
            let regla = de(DATOS, "reg", 5).into_iter().find(|x| x[1] == p[5]).map(|x| x[2 + idi as usize]).unwrap_or("");
            let bien = p[2].replace('_', p[3]);
            nada(di(idi, "¿Qué letra falta?", "Which letter is missing?", "Welcher Buchstabe fehlt?"), p[2].to_string(), opciones(p[3].to_string(), alloc::vec![p[4].to_string()], r), if regla.is_empty() { bien } else { format!("{bien}. {regla}") })
        }
        "tildes" => {
            if edad >= 10 && r.n(3) == 0 { return hueco("dia", r); }
            let v = de(DATOS, "til", 3);
            let p = uno(&v, edad, r);
            let c: Vec<char> = p[2].chars().collect();
            let limpia: Vec<char> = c.iter().map(|&x| sin_tilde(x)).collect();
            let mut m: Vec<String> = Vec::new();
            for i in 0..c.len() { if "aeiou".contains(limpia[i]) && limpia[i] == c[i] { let mut x = limpia.clone(); x[i] = con_tilde(x[i]); m.push(x.into_iter().collect()); } }
            r.baraja(&mut m);
            m.truncate(2);
            m.insert(0, limpia.iter().collect());
            nada(di(idi, "¿Cuál está bien escrita?", "Which one is spelled correctly?", "Welches ist richtig geschrieben?"), String::new(), opciones(p[2].to_string(), m, r), format!("{}. {}", p[2], por_que_tilde(p[2], idi)))
        }
        "silabas" => {
            let v = de(DATOS, "sil", 4);
            let p = uno(&v, edad, r);
            let (junta, n) = (p[2].replace('-', ""), p[2].split('-').count());
            let fuerte: usize = p[3].parse().unwrap_or(2);
            if edad >= 9 && r.n(2) == 0 { return nada(di(idi, "¿Qué clase de palabra es, según su sílaba fuerte?", "What kind of word is it, by its stressed syllable?", "Was für ein Wort ist es, nach seiner betonten Silbe?"), junta, { let m = (1..=3).filter(|&x| x != fuerte).map(|x| clase(x, idi).to_string()).collect(); opciones(clase(fuerte, idi).to_string(), m, r) }, format!("{}: {}", p[2], clase(fuerte, idi))); }
            nada(di(idi, "¿Cuántas sílabas tiene?", "How many syllables does it have?", "Wie viele Silben hat es?"), junta, { let m = [n + 1, n.saturating_sub(1), n + 2].iter().filter(|&&x| x > 0).map(|x| x.to_string()).collect(); opciones(n.to_string(), m, r) }, p[2].to_string())
        }
        "vocabulario" => {
            let igual = r.n(2) == 0;
            let v = de(DATOS, if igual { "sin" } else { "ant" }, 4);
            let p = uno(&v, edad, r);
            let (x, y) = if r.n(2) == 0 { (p[2], p[3]) } else { (p[3], p[2]) };
            // las malas: de otros renglones de la misma clase, y en los sinónimos se cuela a veces su contrario
            let mut m: Vec<String> = v.iter().filter(|q| q[2] != p[2] && q[3] != p[3] && ![q[2], q[3]].contains(&x) && ![q[2], q[3]].contains(&y)).map(|q| q[2 + r.n(2)].to_string()).collect();
            r.baraja(&mut m);
            nada(if igual { di(idi, "¿Cuál significa casi lo mismo?", "Which one means almost the same?", "Welches bedeutet fast dasselbe?") } else { di(idi, "¿Cuál es lo contrario?", "Which one is the opposite?", "Welches ist das Gegenteil?") }, x.to_string(), opciones(y.to_string(), m, r), format!("{x} {} {y}", if igual { "=" } else { di(idi, "es lo contrario de", "is the opposite of", "ist das Gegenteil von") }))
        }
        "confusas" => hueco("hom", r),
        "verbos" => {
            let irr = de(DATOS, "irr", 10);
            let irr = para(&irr, 1, edad, r);
            let persona = r.n(6);
            let (verbo, tiempo, forma) = if edad >= 9 && r.n(2) == 0 && !irr.is_empty() { let i = *r.elige(&irr); (i[2].to_string(), i[3], i[4 + persona].to_string()) } else {
                let v = de(DATOS, "reg2", 3);
                let v = uno(&v, edad, r)[2];
                let t: Vec<_> = TIEMPOS.iter().filter(|t| t.3 <= edad + nivel.min(1)).collect();
                let t = r.elige(&t).0;
                (v.to_string(), t, conjuga(v, t, persona)?)
            };
            let t = TIEMPOS.iter().find(|t| t.0 == tiempo)?;
            let (pes, pen, pde) = PERSONAS[persona];
            let pide = match idi { Habla::Es => format!("Escribe el verbo «{verbo}» en {} ({})", t.0, t.1), Habla::En => format!("Write the verb \"{verbo}\" in the {}", t.2), Habla::De => format!("Schreib das Verb „{verbo}“ ({})", t.4) };
            nada(&pide, match idi { Habla::Es => format!("{pes} ..."), Habla::En => format!("{pes} ({pen}) ..."), Habla::De => format!("{pes} ({pde}) ...") }, Responde::Escribe { vale: alloc::vec![forma.clone(), format!("{pes} {forma}")] }, format!("{pes} {forma}"))
        }
        "clases" => {
            const C: [(&str, &str, u32, &str); 8] = [("sustantivo", "noun", 8, "Nomen"), ("verbo", "verb", 8, "Verb"), ("adjetivo", "adjective", 8, "Adjektiv"), ("determinante", "determiner", 9, "Artikel oder Begleiter"), ("adverbio", "adverb", 10, "Adverb"), ("pronombre", "pronoun", 10, "Pronomen"), ("preposición", "preposition", 11, "Präposition"), ("conjunción", "conjunction", 11, "Konjunktion")];
            let v = de(DATOS, "cla", 4);
            let p = uno(&v, edad, r);
            let n = |c: &(&str, &str, u32, &str)| di(idi, c.0, c.1, c.3).to_string();
            let b = C.iter().find(|c| c.0 == p[3])?;
            let mut m: Vec<String> = C.iter().filter(|c| c.0 != p[3] && c.2 <= edad.max(9)).map(n).collect();
            r.baraja(&mut m);
            let palabra = p[2].split(['[', ']']).nth(1)?;
            nada(&match idi { Habla::Es => format!("¿Qué clase de palabra es «{palabra}»?"), Habla::En => format!("What part of speech is \"{palabra}\"?"), Habla::De => format!("Welche Wortart ist „{palabra}“?") }, p[2].replace(['[', ']'], ""), opciones(n(b), m, r), format!("«{palabra}»: {}", n(b)))
        }
        "frases" => { let v = de(DATOS, "fra", 4); let f = uno(&v, edad, r); Some(ordena(f[2], di(idi, "Pon las palabras en orden", "Put the words in order", "Bring die Wörter in die richtige Reihenfolge"), String::new(), f[2].to_string(), r)) }
        "sujeto" => {
            let v = de(DATOS, "suj", 4);
            let p = uno(&v, edad, r);
            let suj = r.n(2) == 0;
            let (b, m) = if suj { (p[2], p[3]) } else { (p[3], p[2]) };
            // trozos que no lo son: la primera palabra sola y la última
            let frase = format!("{} {}.", p[2], p[3]);
            let ultima = p[3].rsplit(' ').next().unwrap_or("").to_string();
            nada(if suj { di(idi, "¿Cuál es el sujeto (quién lo hace)?", "Which is the subject (who does it)?", "Was ist das Subjekt (wer tut es)?") } else { di(idi, "¿Cuál es el predicado (lo que se dice)?", "Which is the predicate (what is said)?", "Was ist das Prädikat (was wird gesagt)?") }, frase, opciones(b.to_string(), alloc::vec![m.to_string(), ultima], r), format!("{} | {}", p[2], p[3]))
        }
        "lectura" => lectura(DATOS, edad, r),
        _ => None,
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;
    /// Las reglas parten igual que las palabras partidas a mano.
    #[test]
    fn parte_en_silabas() {
        for p in de(DATOS, "sil", 4) {
            let junta = p[2].replace('-', "");
            assert_eq!(silabas(&junta).join("-"), p[2]);
            assert_eq!(tonica(&junta).to_string(), p[3], "{}", p[2]);
        }
    }
    #[test]
    fn verbos() {
        for (v, t, p, b) in [("cantar", "presente", 0, "canto"), ("vivir", "presente", 3, "vivimos"), ("comer", "pasado", 2, "comió"), ("saltar", "imperfecto", 3, "saltábamos"), ("beber", "futuro", 5, "beberán"), ("abrir", "condicional", 1, "abrirías"), ("correr", "subjuntivo", 4, "corráis")] { assert_eq!(conjuga(v, t, p).unwrap(), b); }
        for i in de(DATOS, "irr", 10) { assert!(TIEMPOS.iter().any(|t| t.0 == i[3]), "{i:?}"); }
    }
    #[test]
    fn los_datos_estan_bien_escritos() {
        let mut vistas = HashSet::new();
        let reglas: HashSet<&str> = de(DATOS, "reg", 5).iter().map(|x| x[1]).collect();
        for l in DATOS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let p: Vec<&str> = l.split('|').collect();
            let campos = match p[0] { "ort" => 6, "dia" | "hom" => 7, "reg" => 5, "sin" | "ant" | "cla" | "suj" | "fra" | "lec" | "q" | "sil" => 4, "til" | "reg2" => 3, "irr" => 10, x => panic!("{x}: {l}") };
            assert_eq!(p.len(), campos, "{l}");
            assert!(p.iter().all(|c| c.trim() == *c), "{l}");
            match p[0] {
                "ort" => { assert!(p[2].matches('_').count() == 1 && p[3] != p[4] && (p[5].is_empty() || reglas.contains(p[5])), "{l}"); assert!(vistas.insert(p[2]), "repetida {l}"); }
                "dia" | "hom" => assert!(p[2].matches("___").count() == 1 && p[3].contains(';'), "{l}"),
                "til" => assert!(p[2].chars().filter(|c| "áéíóú".contains(*c)).count() == 1, "{l}"),
                "cla" => assert!(p[2].contains('[') && p[2].contains(']'), "{l}"),
                "q" => assert!(DATOS.contains(&format!("lec|{}|", p[1])), "{l}"),
                _ => {}
            }
        }
        // un sinónimo que saliera en dos renglones daría dos respuestas buenas
        for c in ["sin", "ant"] { let mut v = HashSet::new(); for p in de(DATOS, c, 4) { assert!(v.insert(p[2]) && v.insert(p[3]), "{p:?}"); } }
    }
}
