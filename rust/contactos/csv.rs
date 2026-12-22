//! Los contactos en una tabla CSV: Google Contactos (en español o inglés), Outlook, o una hecha a mano con su cabecera.
use crate::libreta::{Contacto, Fecha, Tipo};
use crate::llano::llano;
use crate::tabla::filas;
use alloc::string::String;
use alloc::vec::Vec;

/// Los contactos de una tabla, o nada si no tiene ni nombres ni teléfonos ni correos.
pub fn contactos(t: &str) -> Option<Vec<Contacto>> {
    let f = filas(t);
    let cab: Vec<String> = f.first()?.iter().map(|c| llano(c.trim())).collect();
    let col = |n: &[&str]| n.iter().find_map(|n| cab.iter().position(|c| c == n));
    let entero = col(&["name", "nombre completo", "full name", "display name", "nombre y apellidos", "contacto"]);
    let pila = col(&["first name", "given name", "nombre", "nombre de pila"]);
    let medio = col(&["middle name", "additional name", "segundo nombre"]);
    let apellido = col(&["last name", "family name", "apellidos", "apellido"]);
    let empresa = col(&["organization name", "company", "empresa", "organizacion", "organization 1 - name", "compania"]);
    let notas = col(&["notes", "notas", "nota", "note"]);
    let cumple = col(&["birthday", "cumpleanos", "cumpleaños", "fecha de nacimiento"]);
    let dir = col(&["address 1 - formatted", "direccion", "address", "home street", "calle"]);
    // las de teléfono y de correo pueden ser muchas; Google pone el tipo en la columna de al lado
    let es_tel = |c: &str| (c.contains("phone") || c.contains("telefono") || c.contains("movil") || c.contains("fax")) && !["type", "label", "tipo", "etiqueta"].iter().any(|x| c.ends_with(x));
    let es_mail = |c: &str| (c.contains("mail") || c.contains("correo")) && !["type", "label", "tipo", "etiqueta", "display name"].iter().any(|x| c.ends_with(x));
    let tels: Vec<usize> = (0..cab.len()).filter(|&i| es_tel(&cab[i])).collect();
    let mails: Vec<usize> = (0..cab.len()).filter(|&i| es_mail(&cab[i])).collect();
    if entero.is_none() && pila.is_none() || tels.is_empty() && mails.is_empty() { return None; }
    Some(f[1..].iter().filter_map(|f| {
        let s = |i: Option<usize>| i.and_then(|i| f.get(i)).map(|s| String::from(s.trim())).unwrap_or_default();
        let mut c = Contacto { nombre: s(entero), empresa: s(empresa), notas: s(notas), direccion: s(dir).replace("\r\n", "\n").replace('\n', ", "), ..Contacto::default() };
        if c.nombre.is_empty() { c.nombre = [s(pila), s(medio), s(apellido)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "); }
        for &i in &tels {
            let t = if i > 0 && ["type", "label", "tipo", "etiqueta"].iter().any(|x| cab[i - 1].ends_with(x)) { llano(&s(Some(i - 1))) } else { String::new() };
            let t = if t.is_empty() { cab[i].clone() } else { t };
            let t = if ["mobile", "movil", "cell"].iter().any(|x| t.contains(x)) { Tipo::Movil } else if t.contains("fax") { Tipo::Fax } else if ["home", "casa", "particular"].iter().any(|x| t.contains(x)) { Tipo::Casa } else if ["work", "trabajo", "business"].iter().any(|x| t.contains(x)) { Tipo::Trabajo } else { Tipo::Otro };
            for n in s(Some(i)).split(":::").map(str::trim).filter(|n| !n.is_empty()) { if !c.telefonos.iter().any(|t| t.1 == n) { c.telefonos.push((t, n.into())); } }
        }
        for &i in &mails { for m in s(Some(i)).split(":::").map(str::trim).filter(|m| m.contains('@')) { if !c.correos.iter().any(|x| x.eq_ignore_ascii_case(m)) { c.correos.push(m.into()); } } }
        c.cumple = Fecha::lee(&s(cumple));
        if c.nombre.is_empty() { c.nombre = [&c.empresa, c.telefonos.first().map_or(&c.empresa, |t| &t.1), c.correos.first().unwrap_or(&c.empresa)].into_iter().find(|s| !s.is_empty()).cloned()?; }
        Some(c)
    }).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn las_de_google_y_outlook() {
        let v = contactos("First Name,Middle Name,Last Name,Organization Name,Birthday,Notes,Labels,E-mail 1 - Label,E-mail 1 - Value,Phone 1 - Label,Phone 1 - Value,Phone 2 - Label,Phone 2 - Value\nAna,,García,Clínica,1990-05-04,\"dos\nlíneas\",* myContacts,* Home,ana@correo.example,Mobile,+34 600 11 22 33,Work,952001122 ::: 952001123\n,,,,,,,,,,,,\n").unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].nombre.as_str(), v[0].empresa.as_str(), v[0].notas.as_str(), v[0].correos[0].as_str(), v[0].cumple), ("Ana García", "Clínica", "dos\nlíneas", "ana@correo.example", Some(Fecha { ano: 1990, mes: 5, dia: 4 })));
        assert_eq!(v[0].telefonos, [(Tipo::Movil, "+34 600 11 22 33".into()), (Tipo::Trabajo, "952001122".into()), (Tipo::Trabajo, "952001123".into())]);
        let v = contactos("Nombre;Apellidos;Teléfono móvil;Teléfono particular;Dirección de correo electrónico\nPepe;Pérez;600112233;;pepe@x.example\n").unwrap();
        assert_eq!((v[0].nombre.as_str(), &v[0].telefonos[..], v[0].correos.len()), ("Pepe Pérez", &[(Tipo::Movil, "600112233".into())][..], 1));
        assert!(contactos("a,b\n1,2\n").is_none() && contactos("").is_none() && contactos("nombre,edad\nAna,3\n").is_none());
    }
}
