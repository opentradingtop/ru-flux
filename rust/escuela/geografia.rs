//! Geografía: capitales, continentes, banderas, España por comunidades, ríos y el mapa para tocar. Los datos, en `datos/geografia.txt`.
use crate::ingles::{de, uno};
use crate::{act, cuestiones, di, mapa, opciones, Actividad, Azar, Dibujo, Pregunta, Responde};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub const DATOS: &str = include_str!("datos/geografia.txt");
pub const ACTIVIDADES: &[Actividad] = &[
    act("geo.capitales", "Capitales del mundo", "Capitals of the world", 8, 14),
    act("geo.continentes", "Continentes", "Continents", 8, 13),
    act("geo.banderas", "Banderas", "Flags", 8, 14),
    act("geo.mundo", "La Tierra", "The Earth", 8, 14),
    act("geo.mapa", "El mapa del mundo", "The world map", 8, 14),
    act("geo.espana", "España: provincias y comunidades", "Spain: provinces and regions", 9, 14),
    act("geo.mapaesp", "El mapa de España", "The map of Spain", 8, 14),
    act("geo.rios", "Ríos de España", "Rivers of Spain", 9, 14),
];
const CONTINENTES: [(&str, &str, &str); 6] = [("europa", "Europa", "Europe"), ("asia", "Asia", "Asia"), ("africa", "África", "Africa"), ("norte", "América del Norte y Central", "North and Central America"), ("sur", "América del Sur", "South America"), ("oceania", "Oceanía", "Oceania")];
/// Los sitios del mapa del mundo o del de España, para esa edad: nombre, longitud y latitud.
pub fn sitios(espana: bool, edad: u32, es: bool) -> Vec<(String, f32, f32)> {
    let n = |t: &str| t.parse::<f32>().unwrap_or(0.0);
    let cabe = |t: &str| t.parse::<u32>().is_ok_and(|e| e <= edad);
    if espana { de(DATOS, "ciu", 5).iter().filter(|p| cabe(p[1])).map(|p| (p[2].to_string(), n(p[3]), n(p[4]))).collect() }
    else { de(DATOS, "pais", 9).iter().filter(|p| cabe(p[1])).map(|p| (if es { format!("{} ({})", p[4], p[2]) } else { format!("{} ({})", p[5], p[3]) }, n(p[7]), n(p[8]))).collect() }
}
/// A cuántos grados se da por bueno.
pub fn margen(espana: bool, edad: u32) -> f32 { if espana { if edad < 10 { 1.3 } else { 0.9 } } else if edad < 10 { 12.0 } else { 9.0 } }
fn capital_igual(p: &[&str]) -> bool { p[2] == p[4] } // Túnez es capital de Túnez: no sirve para preguntar
pub fn pregunta(a: &str, edad: u32, nivel: u32, es: bool, r: &mut Azar) -> Option<Pregunta> {
    let nada = |pide: String, grande: String, dibujo: Dibujo, responde: Responde, explica: String| Some(Pregunta { pide, grande, dibujo, responde, explica });
    let paises = de(DATOS, "pais", 9);
    let (np, nc) = if es { (2, 4) } else { (3, 5) };
    match a {
        "capitales" => {
            let v: Vec<Vec<&str>> = paises.iter().filter(|p| !capital_igual(p)).cloned().collect();
            let p = uno(&v, edad, r);
            let al_reves = r.n(3) == 0;
            let (pide, bien, col) = if al_reves { (if es { format!("¿De qué país es capital {}?", p[nc]) } else { format!("{} is the capital of which country?", p[nc]) }, p[np], np) } else { (if es { format!("¿Cuál es la capital de {}?", p[np]) } else { format!("What is the capital of {}?", p[np]) }, p[nc], nc) };
            // los de más nivel, con capitales del mismo continente
            let mut m: Vec<String> = v.iter().filter(|x| x[2] != p[2] && (edad + nivel < 10 || x[6] == p[6] || p[6] == "oceania")).map(|x| x[col].to_string()).collect();
            r.baraja(&mut m);
            let explica = if es { format!("{} es la capital de {}.", p[nc], p[np]) } else { format!("{} is the capital of {}.", p[nc], p[np]) };
            // escribirla, para quien ya acierta
            if !al_reves && nivel == 2 && r.n(2) == 0 { return nada(pide, String::new(), Dibujo::Nada, Responde::Escribe { vale: alloc::vec![p[4].to_string(), p[5].to_string()] }, explica); }
            nada(pide, String::new(), Dibujo::Nada, opciones(bien.to_string(), m, r), explica)
        }
        "continentes" => {
            let p = uno(&paises, edad, r);
            let n = |c: &(&str, &str, &str)| if es { c.1 } else { c.2 }.to_string();
            let c = CONTINENTES.iter().find(|c| c.0 == p[6])?;
            // Rusia y Turquía están en dos: que no salga el otro como respuesta mala
            let dos = ["Rusia", "Turquía"].contains(&p[2]);
            let mut m: Vec<String> = CONTINENTES.iter().filter(|x| x.0 != c.0 && !(dos && ["europa", "asia"].contains(&x.0))).map(n).collect();
            r.baraja(&mut m);
            let mas = if dos { di(es, " Tiene una parte en Europa y otra en Asia.", " Part of it is in Europe and part in Asia.") } else { "" };
            nada(if es { format!("¿En qué continente está {}?", p[np]) } else { format!("Which continent is {} in?", p[np]) }, String::new(), Dibujo::Nada, opciones(n(c), m, r), format!("{}: {}.{mas}", p[np], n(c)))
        }
        "banderas" => {
            let v = de(DATOS, "ban", 5);
            let p = uno(&v, edad, r);
            let mut m: Vec<String> = v.iter().filter(|x| x[2] != p[2]).map(|x| x[if es { 2 } else { 3 }].to_string()).collect();
            r.baraja(&mut m);
            let b = p[if es { 2 } else { 3 }].to_string();
            nada(di(es, "¿De qué país es esta bandera?", "Which country does this flag belong to?").to_string(), String::new(), Dibujo::Bandera(p[4]), opciones(b.clone(), m, r), b)
        }
        "mundo" => cuestiones::una(DATOS, "mun", edad, es, r),
        "mapa" | "mapaesp" => {
            let espana = a == "mapaesp";
            let s = sitios(espana, edad, es);
            let (n, lon, lat) = r.elige(&s).clone();
            nada(if es { format!("Toca en el mapa: {n}") } else { format!("Find it on the map: {n}") }, String::new(), Dibujo::Nada, Responde::Mapa { espana, lon, lat, lejos: margen(espana, edad) }, n)
        }
        "espana" => {
            let coms = de(DATOS, "com", 6);
            let provs = de(DATOS, "prov", 3);
            let en = |c: &str| if es { c.to_string() } else { coms.iter().find(|x| x[1] == c).map(|x| x[2].to_string()).unwrap_or(match c { "Canarias" => "Canary Islands", "Castilla y León" => "Castile and León", _ => c }.to_string()) };
            if r.n(3) == 0 {
                let c = r.elige(&coms);
                let mut m: Vec<String> = coms.iter().filter(|x| x[3] != c[3]).map(|x| x[3].to_string()).chain(["León", "Bilbao", "Málaga", "Cáceres"].map(String::from)).collect();
                r.baraja(&mut m);
                return nada(if es { format!("¿Cuál es la capital de {}?", c[1]) } else { format!("What is the capital of {}?", c[2]) }, String::new(), Dibujo::Nada, opciones(c[3].to_string(), m, r), format!("{}: {}", en(c[1]), c[3]));
            }
            let p = r.elige(&provs);
            let mut m: Vec<String> = Vec::new();
            for x in &provs { let n = en(x[2]); if x[2] != p[2] && !m.contains(&n) { m.push(n); } }
            r.baraja(&mut m);
            nada(if es { format!("¿En qué comunidad autónoma está {}?", p[1]) } else { format!("Which Spanish region is {} in?", p[1]) }, String::new(), Dibujo::Nada, opciones(en(p[2]), m, r), format!("{}: {}", p[1], en(p[2])))
        }
        "rios" => {
            const DATO: [(&str, &str, &str); 8] = [("Miño", "el Atlántico", "the Atlantic"), ("Duero", "el Atlántico", "the Atlantic"), ("Tajo", "el Atlántico", "the Atlantic"), ("Guadiana", "el Atlántico", "the Atlantic"), ("Guadalquivir", "el Atlántico", "the Atlantic"), ("Ebro", "el Mediterráneo", "the Mediterranean"), ("Júcar", "el Mediterráneo", "the Mediterranean"), ("Segura", "el Mediterráneo", "the Mediterranean")];
            const PASA: [(&str, &str); 8] = [("Miño", "Lugo"), ("Miño", "Ourense"), ("Duero", "Soria"), ("Duero", "Zamora"), ("Tajo", "Toledo"), ("Ebro", "Logroño"), ("Guadiana", "Mérida"), ("Segura", "Murcia")];
            let n = |i: usize| if es { mapa::RIOS[i].0 } else { mapa::RIOS[i].1 }.to_string();
            let i = r.n(mapa::RIOS.len());
            let mar = if es { DATO[i].1 } else { DATO[i].2 };
            let explica = if es { format!("El {} desemboca en {mar}.", n(i)) } else { format!("The {} flows into {mar}.", n(i)) };
            let otros = |i: usize, r: &mut Azar| { let mut m: Vec<String> = (0..mapa::RIOS.len()).filter(|&x| x != i).map(n).collect(); r.baraja(&mut m); m };
            match r.n(4) {
                0 => nada(if es { format!("¿Dónde desemboca el {}?", n(i)) } else { format!("Where does the {} flow into?", n(i)) }, String::new(), Dibujo::Rio(i), opciones(mar.to_string(), if es { alloc::vec!["el Mediterráneo".to_string(), "el Atlántico".to_string(), "el Cantábrico".to_string()] } else { alloc::vec!["the Mediterranean".to_string(), "the Atlantic".to_string(), "the Bay of Biscay".to_string()] }, r), explica),
                1 => { let (rio, c) = *r.elige(&PASA); let i = mapa::RIOS.iter().position(|x| x.0 == rio)?; let m = otros(i, r); nada(if es { format!("¿Qué río pasa por {c}?") } else { format!("Which river goes through {c}?") }, String::new(), Dibujo::Nada, opciones(n(i), m, r), format!("{c}: {}", n(i))) }
                _ => { let m = otros(i, r); nada(di(es, "¿Qué río es el que está marcado?", "Which river is the highlighted one?").to_string(), String::new(), Dibujo::Rio(i), opciones(n(i), m, r), explica) }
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
        for (n, x, y) in sitios(false, 14, true) { assert!(cerca(mapa::TIERRAS, x, y, 1.6), "{n}"); }
        let mut e: Vec<&[(f32, f32)]> = mapa::ISLAS.to_vec();
        e.push(mapa::ESPANA);
        for (n, x, y) in sitios(true, 14, true) { if n != "Ceuta" && n != "Melilla" { assert!(cerca(&e, x, y, 0.12), "{n}"); } }
        for c in de(DATOS, "com", 6) { let (x, y) = (c[4].parse().unwrap(), c[5].parse().unwrap()); assert!(cerca(&e, x, y, 0.12), "{c:?}"); }
    }
    #[test]
    fn los_datos_estan_bien_escritos() {
        let (mut p, mut c, mut b) = (HashSet::new(), HashSet::new(), HashSet::new());
        for l in DATOS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let f: Vec<&str> = l.split('|').collect();
            match f[0] {
                "pais" => { assert!(f.len() == 9 && CONTINENTES.iter().any(|x| x.0 == f[6]) && f[7].parse::<f32>().is_ok() && f[8].parse::<f32>().is_ok(), "{l}"); assert!(p.insert(f[2]) && c.insert(f[4]), "repetido {l}"); }
                "com" => assert_eq!(f.len(), 6, "{l}"), "prov" => assert_eq!(f.len(), 3, "{l}"), "ciu" => assert_eq!(f.len(), 5, "{l}"),
                "ban" => { assert!(f.len() == 5 && b.insert(f[4]), "bandera repetida: {l}"); let mut t = f[4].split(' '); let k = t.next().unwrap(); assert!("hvno".contains(k), "{l}"); for x in t { let (c, g) = x.split_once(':').unwrap_or((x, "1")); assert!(u32::from_str_radix(c, 16).is_ok() && c.len() == 6 && g.parse::<u32>().is_ok(), "{l}"); } }
                "mun" => assert_eq!(f.len(), 8, "{l}"), x => panic!("{x}: {l}"),
            }
        }
        for x in de(DATOS, "prov", 3) { assert!(["Castilla y León", "Canarias"].contains(&x[2]) || de(DATOS, "com", 6).iter().any(|c| c[1] == x[2]), "{x:?}"); }
        assert_eq!(mapa::RIOS.iter().map(|r| r.0).collect::<Vec<_>>(), ["Miño", "Duero", "Tajo", "Guadiana", "Guadalquivir", "Ebro", "Júcar", "Segura"]);
    }
}
