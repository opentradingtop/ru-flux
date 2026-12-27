//! Geografía: capitales, continentes, banderas, España por comunidades, ríos y el mapa para tocar. Los datos, en `datos/geografia.txt`.
use crate::ingles::{de, uno};
use crate::{act, cuestiones, di, mapa, opciones, Actividad, Azar, Dibujo, Habla, Pregunta, Responde};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub const DATOS: &str = include_str!("datos/geografia.txt");
pub const ACTIVIDADES: &[Actividad] = &[
    act("geo.capitales", "Capitales del mundo", "Capitals of the world", "Hauptstädte der Welt", 8, 14),
    act("geo.continentes", "Continentes", "Continents", "Kontinente", 8, 13),
    act("geo.banderas", "Banderas", "Flags", "Flaggen", 8, 14),
    act("geo.mundo", "La Tierra", "The Earth", "Die Erde", 8, 14),
    act("geo.mapa", "El mapa del mundo", "The world map", "Die Weltkarte", 8, 14),
    act("geo.espana", "España: provincias y comunidades", "Spain: provinces and regions", "Spanien: Provinzen und Regionen", 9, 14),
    act("geo.mapaesp", "El mapa de España", "The map of Spain", "Die Karte von Spanien", 8, 14),
    act("geo.rios", "Ríos de España", "Rivers of Spain", "Flüsse in Spanien", 9, 14),
];
const CONTINENTES: [(&str, [&str; 3]); 6] = [("europa", ["Europa", "Europe", "Europa"]), ("asia", ["Asia", "Asia", "Asien"]), ("africa", ["África", "Africa", "Afrika"]), ("norte", ["América del Norte y Central", "North and Central America", "Nord- und Mittelamerika"]), ("sur", ["América del Sur", "South America", "Südamerika"]), ("oceania", ["Oceanía", "Oceania", "Ozeanien"])];
/// En qué columna está el nombre de un país, y el de su capital, en cada idioma.
pub const PAIS: [usize; 3] = [2, 3, 9];
pub const CAPITAL: [usize; 3] = [4, 5, 10];
/// Los sitios del mapa del mundo o del de España, para esa edad: nombre, longitud y latitud.
pub fn sitios(espana: bool, edad: u32, idi: Habla) -> Vec<(String, f32, f32)> {
    let n = |t: &str| t.parse::<f32>().unwrap_or(0.0);
    let cabe = |t: &str| t.parse::<u32>().is_ok_and(|e| e <= edad);
    if espana { de(DATOS, "ciu", 5).iter().filter(|p| cabe(p[1])).map(|p| (p[2].to_string(), n(p[3]), n(p[4]))).collect() }
    else { de(DATOS, "pais", 11).iter().filter(|p| cabe(p[1])).map(|p| (format!("{} ({})", p[CAPITAL[idi as usize]], p[PAIS[idi as usize]]), n(p[7]), n(p[8]))).collect() }
}
/// A cuántos grados se da por bueno.
pub fn margen(espana: bool, edad: u32) -> f32 { if espana { if edad < 10 { 1.3 } else { 0.9 } } else if edad < 10 { 12.0 } else { 9.0 } }
fn capital_igual(p: &[&str]) -> bool { p[2] == p[4] } // Túnez es capital de Túnez: no sirve para preguntar
pub fn pregunta(a: &str, edad: u32, nivel: u32, idi: Habla, r: &mut Azar) -> Option<Pregunta> {
    let nada = |pide: String, grande: String, dibujo: Dibujo, responde: Responde, explica: String| Some(Pregunta { pide, grande, dibujo, responde, explica });
    let paises = de(DATOS, "pais", 11);
    let (np, nc) = (PAIS[idi as usize], CAPITAL[idi as usize]);
    match a {
        "capitales" => {
            let v: Vec<Vec<&str>> = paises.iter().filter(|p| !capital_igual(p)).cloned().collect();
            let p = uno(&v, edad, r);
            let al_reves = r.n(3) == 0;
            let (pide, bien, col) = if al_reves { (match idi { Habla::Es => format!("¿De qué país es capital {}?", p[nc]), Habla::En => format!("{} is the capital of which country?", p[nc]), Habla::De => format!("{} ist die Hauptstadt welches Landes?", p[nc]) }, p[np], np) } else { (match idi { Habla::Es => format!("¿Cuál es la capital de {}?", p[np]), Habla::En => format!("What is the capital of {}?", p[np]), Habla::De => format!("{}: Wie heißt die Hauptstadt?", p[np]) }, p[nc], nc) };
            // los de más nivel, con capitales del mismo continente
            let mut m: Vec<String> = v.iter().filter(|x| x[2] != p[2] && (edad + nivel < 10 || x[6] == p[6] || p[6] == "oceania")).map(|x| x[col].to_string()).collect();
            r.baraja(&mut m);
            let explica = match idi { Habla::Es => format!("{} es la capital de {}.", p[nc], p[np]), Habla::En => format!("{} is the capital of {}.", p[nc], p[np]), Habla::De => format!("{}: Die Hauptstadt ist {}.", p[np], p[nc]) };
            // escribirla, para quien ya acierta
            if !al_reves && nivel == 2 && r.n(2) == 0 { return nada(pide, String::new(), Dibujo::Nada, Responde::Escribe { vale: CAPITAL.iter().map(|&c| p[c].to_string()).collect() }, explica); }
            nada(pide, String::new(), Dibujo::Nada, opciones(bien.to_string(), m, r), explica)
        }
        "continentes" => {
            let p = uno(&paises, edad, r);
            let n = |c: &(&str, [&str; 3])| c.1[idi as usize].to_string();
            let c = CONTINENTES.iter().find(|c| c.0 == p[6])?;
            // Rusia y Turquía están en dos: que no salga el otro como respuesta mala
            let dos = ["Rusia", "Turquía"].contains(&p[2]);
            let mut m: Vec<String> = CONTINENTES.iter().filter(|x| x.0 != c.0 && !(dos && ["europa", "asia"].contains(&x.0))).map(n).collect();
            r.baraja(&mut m);
            let mas = if dos { di(idi, " Tiene una parte en Europa y otra en Asia.", " Part of it is in Europe and part in Asia.", " Ein Teil liegt in Europa und ein Teil in Asien.") } else { "" };
            nada(match idi { Habla::Es => format!("¿En qué continente está {}?", p[np]), Habla::En => format!("Which continent is {} in?", p[np]), Habla::De => format!("{}: Auf welchem Kontinent liegt das?", p[np]) }, String::new(), Dibujo::Nada, opciones(n(c), m, r), format!("{}: {}.{mas}", p[np], n(c)))
        }
        "banderas" => {
            let v = de(DATOS, "ban", 6);
            let ban = [2, 3, 5][idi as usize];
            let p = uno(&v, edad, r);
            let mut m: Vec<String> = v.iter().filter(|x| x[2] != p[2]).map(|x| x[ban].to_string()).collect();
            r.baraja(&mut m);
            let b = p[ban].to_string();
            nada(di(idi, "¿De qué país es esta bandera?", "Which country does this flag belong to?", "Zu welchem Land gehört diese Flagge?").to_string(), String::new(), Dibujo::Bandera(p[4]), opciones(b.clone(), m, r), b)
        }
        "mundo" => cuestiones::una(DATOS, "mun", edad, idi, r),
        "mapa" | "mapaesp" => {
            let espana = a == "mapaesp";
            let s = sitios(espana, edad, idi);
            let (n, lon, lat) = r.elige(&s).clone();
            nada(match idi { Habla::Es => format!("Toca en el mapa: {n}"), Habla::En => format!("Find it on the map: {n}"), Habla::De => format!("Zeig es auf der Karte: {n}") }, String::new(), Dibujo::Nada, Responde::Mapa { espana, lon, lat, lejos: margen(espana, edad) }, n)
        }
        "espana" => {
            let coms = de(DATOS, "com", 7);
            let provs = de(DATOS, "prov", 3);
            let en = |c: &str| coms.iter().find(|x| x[1] == c).map(|x| x[[1, 2, 6][idi as usize]]).unwrap_or(match c { "Canarias" => di(idi, "Canarias", "Canary Islands", "Kanarische Inseln"), "Castilla y León" => di(idi, "Castilla y León", "Castile and León", "Kastilien und León"), _ => c }).to_string();
            if r.n(3) == 0 {
                let c = r.elige(&coms);
                let mut m: Vec<String> = coms.iter().filter(|x| x[3] != c[3]).map(|x| x[3].to_string()).chain(["León", "Bilbao", "Málaga", "Cáceres"].map(String::from)).collect();
                r.baraja(&mut m);
                return nada(match idi { Habla::Es => format!("¿Cuál es la capital de {}?", c[1]), Habla::En => format!("What is the capital of {}?", c[2]), Habla::De => format!("{}: Wie heißt die Hauptstadt?", c[6]) }, String::new(), Dibujo::Nada, opciones(c[3].to_string(), m, r), format!("{}: {}", en(c[1]), c[3]));
            }
            let p = r.elige(&provs);
            let mut m: Vec<String> = Vec::new();
            for x in &provs { let n = en(x[2]); if x[2] != p[2] && !m.contains(&n) { m.push(n); } }
            r.baraja(&mut m);
            nada(match idi { Habla::Es => format!("¿En qué comunidad autónoma está {}?", p[1]), Habla::En => format!("Which Spanish region is {} in?", p[1]), Habla::De => format!("{}: In welcher spanischen Region liegt das?", p[1]) }, String::new(), Dibujo::Nada, opciones(en(p[2]), m, r), format!("{}: {}", p[1], en(p[2])))
        }
        "rios" => {
            const ATLANTICO: [&str; 3] = ["el Atlántico", "the Atlantic", "in den Atlantik"];
            const MEDITERRANEO: [&str; 3] = ["el Mediterráneo", "the Mediterranean", "ins Mittelmeer"];
            const DATO: [(&str, [&str; 3]); 8] = [("Miño", ATLANTICO), ("Duero", ATLANTICO), ("Tajo", ATLANTICO), ("Guadiana", ATLANTICO), ("Guadalquivir", ATLANTICO), ("Ebro", MEDITERRANEO), ("Júcar", MEDITERRANEO), ("Segura", MEDITERRANEO)];
            const PASA: [(&str, &str); 8] = [("Miño", "Lugo"), ("Miño", "Ourense"), ("Duero", "Soria"), ("Duero", "Zamora"), ("Tajo", "Toledo"), ("Ebro", "Logroño"), ("Guadiana", "Mérida"), ("Segura", "Murcia")];
            let n = |i: usize| if idi == Habla::En { mapa::RIOS[i].1 } else { mapa::RIOS[i].0 }.to_string();
            let i = r.n(mapa::RIOS.len());
            let mar = DATO[i].1[idi as usize];
            let explica = match idi { Habla::Es => format!("El {} desemboca en {mar}.", n(i)), Habla::En => format!("The {} flows into {mar}.", n(i)), Habla::De => format!("Der {} mündet {mar}.", n(i)) };
            let otros = |i: usize, r: &mut Azar| { let mut m: Vec<String> = (0..mapa::RIOS.len()).filter(|&x| x != i).map(n).collect(); r.baraja(&mut m); m };
            match r.n(4) {
                0 => nada(match idi { Habla::Es => format!("¿Dónde desemboca el {}?", n(i)), Habla::En => format!("Where does the {} flow into?", n(i)), Habla::De => format!("Wohin mündet der {}?", n(i)) }, String::new(), Dibujo::Rio(i), opciones(mar.to_string(), alloc::vec![MEDITERRANEO[idi as usize].to_string(), ATLANTICO[idi as usize].to_string(), di(idi, "el Cantábrico", "the Bay of Biscay", "in den Golf von Biskaya").to_string()], r), explica),
                1 => { let (rio, c) = *r.elige(&PASA); let i = mapa::RIOS.iter().position(|x| x.0 == rio)?; let m = otros(i, r); nada(match idi { Habla::Es => format!("¿Qué río pasa por {c}?"), Habla::En => format!("Which river goes through {c}?"), Habla::De => format!("Welcher Fluss fließt durch {c}?") }, String::new(), Dibujo::Nada, opciones(n(i), m, r), format!("{c}: {}", n(i))) }
                _ => { let m = otros(i, r); nada(di(idi, "¿Qué río es el que está marcado?", "Which river is the highlighted one?", "Welcher Fluss ist markiert?").to_string(), String::new(), Dibujo::Rio(i), opciones(n(i), m, r), explica) }
            }
        }
        _ => None,
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;
    /// Cada capital cae en tierra (o muy cerca de la costa) en nuestro mapa, y las de España, dentro de España.
    #[test]
    fn los_sitios_caen_en_su_sitio() {
        let cerca = |v: &[&[(f32, f32)]], x: f32, y: f32, g: f32| (0..16).any(|i| { let a = [(0.0, 0.0), (1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7), (-1.0, 0.0), (-0.7, -0.7), (0.0, -1.0), (0.7, -0.7), (0.5, 0.0), (0.0, 0.5), (-0.5, 0.0), (0.0, -0.5), (0.4, 0.4), (-0.4, 0.4), (0.4, -0.4)][i]; v.iter().any(|t| mapa::dentro(t, x + a.0 * g, y + a.1 * g)) });
        for (n, x, y) in sitios(false, 14, Habla::Es) { assert!(cerca(mapa::TIERRAS, x, y, 1.6), "{n}"); }
        let mut e: Vec<&[(f32, f32)]> = mapa::ISLAS.to_vec();
        e.push(mapa::ESPANA);
        for (n, x, y) in sitios(true, 14, Habla::Es) { if n != "Ceuta" && n != "Melilla" { assert!(cerca(&e, x, y, 0.12), "{n}"); } }
        for c in de(DATOS, "com", 7) { let (x, y) = (c[4].parse().unwrap(), c[5].parse().unwrap()); assert!(cerca(&e, x, y, 0.12), "{c:?}"); }
    }
    #[test]
    fn los_datos_estan_bien_escritos() {
        let (mut p, mut c, mut b) = (HashSet::new(), HashSet::new(), HashSet::new());
        for l in DATOS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let f: Vec<&str> = l.split('|').collect();
            match f[0] {
                "pais" => { assert!(f.len() == 11 && CONTINENTES.iter().any(|x| x.0 == f[6]) && f[7].parse::<f32>().is_ok() && f[8].parse::<f32>().is_ok(), "{l}"); assert!(p.insert(f[2]) && c.insert(f[4]), "repetido {l}"); }
                "com" => assert_eq!(f.len(), 7, "{l}"), "prov" => assert_eq!(f.len(), 3, "{l}"), "ciu" => assert_eq!(f.len(), 5, "{l}"),
                "ban" => { assert!(f.len() == 6 && b.insert(f[4]), "bandera repetida: {l}"); let mut t = f[4].split(' '); let k = t.next().unwrap(); assert!("hvno".contains(k), "{l}"); for x in t { let (c, g) = x.split_once(':').unwrap_or((x, "1")); assert!(u32::from_str_radix(c, 16).is_ok() && c.len() == 6 && g.parse::<u32>().is_ok(), "{l}"); } }
                "mun" => assert_eq!(f.len(), 11, "{l}"), x => panic!("{x}: {l}"),
            }
        }
        for x in de(DATOS, "prov", 3) { assert!(["Castilla y León", "Canarias"].contains(&x[2]) || de(DATOS, "com", 7).iter().any(|c| c[1] == x[2]), "{x:?}"); }
        assert_eq!(mapa::RIOS.iter().map(|r| r.0).collect::<Vec<_>>(), ["Miño", "Duero", "Tajo", "Guadiana", "Guadalquivir", "Ebro", "Júcar", "Segura"]);
    }
}
