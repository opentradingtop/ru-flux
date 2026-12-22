//! Los teléfonos: de como los escribe cada uno («600 11 22 33», «0034-600112233», «+34 600...») al número internacional que pide WhatsApp Web.
use alloc::format;
use alloc::string::String;

/// País, prefijo internacional y lo que se marca delante dentro del país (y no se marca desde fuera).
static PAISES: &[(&str, &str, &str)] = &[
    ("ES", "34", ""), ("AD", "376", ""), ("PT", "351", ""), ("FR", "33", "0"), ("IT", "39", ""), ("SM", "378", ""), ("VA", "39", ""), ("DE", "49", "0"), ("AT", "43", "0"), ("CH", "41", "0"), ("LI", "423", "0"),
    ("GB", "44", "0"), ("GG", "44", "0"), ("JE", "44", "0"), ("IM", "44", "0"), ("GI", "350", ""), ("IE", "353", "0"), ("NL", "31", "0"), ("BE", "32", "0"), ("LU", "352", ""), ("MC", "377", ""), ("DK", "45", ""), ("NO", "47", ""), ("SE", "46", "0"), ("FI", "358", "0"), ("IS", "354", ""), ("FO", "298", ""), ("GL", "299", ""),
    ("PL", "48", ""), ("CZ", "420", ""), ("SK", "421", "0"), ("HU", "36", "06"), ("RO", "40", "0"), ("BG", "359", "0"), ("GR", "30", ""), ("CY", "357", ""), ("MT", "356", ""), ("SI", "386", "0"), ("HR", "385", "0"), ("BA", "387", "0"), ("RS", "381", "0"), ("ME", "382", "0"), ("MK", "389", "0"), ("AL", "355", "0"), ("XK", "383", "0"), ("MD", "373", "0"),
    ("UA", "380", "0"), ("BY", "375", "80"), ("LT", "370", "0"), ("LV", "371", ""), ("EE", "372", ""), ("RU", "7", "8"), ("KZ", "7", "8"), ("TR", "90", "0"), ("GE", "995", "0"), ("AM", "374", "0"), ("AZ", "994", "0"),
    ("US", "1", "1"), ("CA", "1", "1"), ("PR", "1", "1"), ("DO", "1", "1"), ("JM", "1", "1"), ("BS", "1", "1"), ("BB", "1", "1"), ("TT", "1", "1"), ("MX", "52", "01"), ("GT", "502", ""), ("SV", "503", ""), ("HN", "504", ""), ("NI", "505", ""), ("CR", "506", ""), ("PA", "507", ""), ("CU", "53", "0"), ("HT", "509", ""),
    ("AR", "54", "0"), ("CL", "56", "0"), ("UY", "598", "0"), ("PY", "595", "0"), ("BO", "591", "0"), ("PE", "51", "0"), ("EC", "593", "0"), ("CO", "57", "0"), ("VE", "58", "0"), ("BR", "55", "0"), ("GY", "592", ""), ("SR", "597", "0"),
    ("MA", "212", "0"), ("EH", "212", "0"), ("DZ", "213", "0"), ("TN", "216", ""), ("LY", "218", "0"), ("EG", "20", "0"), ("MR", "222", ""), ("SN", "221", ""), ("GQ", "240", ""), ("NG", "234", "0"), ("GH", "233", "0"), ("CI", "225", ""), ("CM", "237", ""), ("KE", "254", "0"), ("ET", "251", "0"), ("TZ", "255", "0"), ("UG", "256", "0"), ("AO", "244", ""), ("MZ", "258", ""), ("CV", "238", ""), ("ZA", "27", "0"), ("ZW", "263", "0"), ("SD", "249", "0"),
    ("IL", "972", "0"), ("PS", "970", "0"), ("LB", "961", "0"), ("JO", "962", "0"), ("SY", "963", "0"), ("IQ", "964", "0"), ("IR", "98", "0"), ("SA", "966", "0"), ("AE", "971", "0"), ("QA", "974", ""), ("KW", "965", ""), ("BH", "973", ""), ("OM", "968", ""), ("YE", "967", "0"),
    ("IN", "91", "0"), ("PK", "92", "0"), ("BD", "880", "0"), ("LK", "94", "0"), ("NP", "977", "0"), ("AF", "93", "0"), ("UZ", "998", ""), ("CN", "86", "0"), ("HK", "852", ""), ("MO", "853", ""), ("TW", "886", "0"), ("JP", "81", "0"), ("KR", "82", "0"), ("MN", "976", "0"), ("TH", "66", "0"), ("VN", "84", "0"), ("KH", "855", "0"), ("MM", "95", "0"), ("MY", "60", "0"), ("SG", "65", ""), ("ID", "62", "0"), ("PH", "63", "0"),
    ("AU", "61", "0"), ("NZ", "64", "0"), ("FJ", "679", ""), ("PG", "675", ""),
];
/// El prefijo de un país (dos letras).
pub fn prefijo(pais: &str) -> Option<&'static str> { PAISES.iter().find(|p| p.0 == pais).map(|p| p.1) }
/// El primer país con ese prefijo.
pub fn pais_del_prefijo(p: &str) -> Option<&'static str> { let p = p.trim().trim_start_matches(['+', '0']); PAISES.iter().find(|x| x.1 == p).map(|x| x.0) }
/// El país que toca por el nombre de sus dos letras dentro de una lista separada por espacios («CH LI»); si no, España.
pub fn pais_de(cc: &str) -> &'static str { cc.split(' ').find_map(|c| PAISES.iter().find(|p| p.0 == c)).map_or("ES", |p| p.0) }

/// Solo las cifras (y el + del principio, si lo hay). `None` si tiene letras o no es un teléfono.
fn cifras(s: &str) -> Option<(bool, String)> {
    // copiado de una web o de WhatsApp trae marcas que no se ven
    let s = s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{200e}' | '\u{200f}'));
    let (mas, s) = match s.strip_prefix('+') { Some(s) => (true, s), None => (false, s) };
    // «+44 (0)20...»: ese cero no se marca
    let s = if mas { s.replacen("(0)", "", 1) } else { s.into() };
    // las extensiones y las pausas no son parte del número
    let s = s.split([',', ';', 'x', 'p', 'w']).next().unwrap_or("");
    let mut o = String::new();
    for c in s.chars() { match c { '0'..='9' => o.push(c), ' ' | '-' | '.' | '(' | ')' | '/' | '\u{a0}' | '\u{202a}'..='\u{202e}' | '\u{2010}'..='\u{2015}' | '\u{2060}'..='\u{2069}' | '\u{200e}' | '\u{200f}' => {} _ => return None } }
    Some((mas, o))
}
/// El número con el prefijo del país y sin nada más («34600112233»), o nada si no puede ser un número de fuera (112, 1004, una centralita...).
pub fn internacional(s: &str, pais: &str) -> Option<String> {
    let (mas, n) = cifras(s)?;
    let &(cc, pre, tronco) = PAISES.iter().find(|p| p.0 == pais)?;
    let norte = pre == "1";
    let n: String = if mas { n }
        else if let Some(r) = n.strip_prefix("00") { r.into() }
        else if let Some(r) = n.strip_prefix("011").filter(|r| norte && r.len() > 7) { r.into() }
        else {
            // el prefijo de dentro del país se quita solo si está
            let r = if norte { if n.len() == 11 { n.strip_prefix('1')? } else { &n } }
                else if cc == "RU" || cc == "KZ" { if n.len() == 11 { n.strip_prefix(['7', '8']).unwrap_or(&n) } else { &n } }
                else if cc == "MX" { ["045", "044", "01"].iter().find_map(|p| n.strip_prefix(p)).unwrap_or(&n) }
                else if tronco.is_empty() { &n } else { n.strip_prefix(tronco).unwrap_or(&n) };
            if norte && r.len() != 10 { return None; }
            // lo que ya empieza por el prefijo y es demasiado largo para ser de dentro
            if cc == "ES" && r.len() == 11 && r.starts_with("34") { r.into() } else if r.len() < 6 { return None } else { format!("{pre}{r}") }
        };
    // los móviles de Argentina llevan un 9 detrás del prefijo y pierden el 15
    let n = match n.strip_prefix("54") {
        Some(r) if !r.starts_with('9') && r.len() == 12 => match (2..=4).find(|&i| r[i..].starts_with("15")) { Some(i) => format!("549{}{}", &r[..i], &r[i + 2..]), None => n },
        _ => n,
    };
    ((8..=15).contains(&n.len()) && !n.starts_with('0')).then_some(n)
}
/// ¿Son el mismo teléfono, escrito como sea?
pub fn mismo(a: &str, b: &str, pais: &str) -> bool {
    match (internacional(a, pais), internacional(b, pais)) { (Some(a), Some(b)) => a == b, _ => matches!((cifras(a), cifras(b)), (Some(a), Some(b)) if a.1 == b.1 && !a.1.is_empty()) }
}
/// Para leerlo: «+34 600 112 233».
pub fn bonito(s: &str, pais: &str) -> String {
    let Some(n) = internacional(s, pais) else { return s.trim().into() };
    let Some(p) = PAISES.iter().filter(|p| n.starts_with(p.1)).max_by_key(|p| (p.1.len(), p.0 == pais)) else { return format!("+{n}") };
    let r = &n[p.1.len()..];
    let mut o = format!("+{}", p.1);
    // de tres en tres, y lo que sobre, en parejas o cuatro al final
    let mut i = 0;
    while i < r.len() { let q = r.len() - i; let t = if q == 4 || q == 2 { q.min(4) } else { 3.min(q) }; o.push(' '); o.push_str(&r[i..i + t]); i += t; }
    o
}
pub fn whatsapp(s: &str, pais: &str) -> Option<String> { internacional(s, pais).map(|n| format!("https://web.whatsapp.com/send?phone={n}")) }

#[cfg(test)]
mod pruebas {
    use super::*;
    fn i(s: &str, p: &str) -> String { internacional(s, p).unwrap_or("-".into()) }
    #[test]
    fn de_casa_y_de_fuera() {
        for s in ["600 11 22 33", "600112233", "600-11-22-33", "+34 600 11 22 33", "0034600112233", "34600112233", "+34 600\u{a0}112\u{2011}233", "\u{202a}+34 600 11 22 33\u{202c}"] {
            assert_eq!(i(s, "ES"), "34600112233", "{s}");
        }
        for (s, p, r) in [("06 12 34 56 78", "FR", "33612345678"), ("07911 123456", "GB", "447911123456"), ("+44 (0)20 7946 0958", "ES", "442079460958"), ("0171 1234567", "DE", "491711234567"), ("06 1234 5678", "IT", "390612345678"), ("(555) 123-4567", "US", "15551234567"), ("1-555-123-4567", "US", "15551234567"), ("011 34 600112233", "US", "34600112233"),
            ("8 912 345-67-89", "RU", "79123456789"), ("06 30 123 4567", "HU", "36301234567"), ("044 55 1234 5678", "MX", "525512345678"), ("011 15 1234-5678", "AR", "5491112345678"), ("+54 9 11 1234 5678", "ES", "5491112345678"), ("0412-1234567", "VE", "584121234567"), ("(11) 91234-5678", "BR", "5511912345678"), ("600112233,,12", "ES", "34600112233")] { assert_eq!(i(s, p), r, "{s} {p}"); }
        for s in ["112", "1004", "", "ana", "hola 600112233", "+", "00", "123456789012345678"] { assert_eq!(internacional(s, "ES"), None, "{s}"); }
    }
    #[test]
    fn iguales_y_bonitos() {
        assert!(mismo("+34 600 11 22 33", "600112233", "ES") && !mismo("600112233", "600112234", "ES") && mismo("1004", "10 04", "ES") && !mismo("", "", "ES") && !mismo("ana", "ana", "ES"));
        assert_eq!((bonito("600112233", "ES"), bonito("1004", "ES"), bonito("+1 5551234567", "ES")), ("+34 600 112 233".into(), "1004".into(), "+1 555 123 4567".into()));
        assert_eq!(whatsapp("600112233", "ES").unwrap(), "https://web.whatsapp.com/send?phone=34600112233");
        assert_eq!((pais_de("CH LI"), pais_de(""), prefijo("MX")), ("CH", "ES", Some("52")));
    }
    #[test]
    fn la_tabla() { for (k, p) in PAISES.iter().enumerate() { assert!(p.0.len() == 2 && (1..=3).contains(&p.1.len()) && p.1.bytes().all(|b| b.is_ascii_digit()) && !PAISES[..k].iter().any(|q| q.0 == p.0), "{p:?}"); } }
}
