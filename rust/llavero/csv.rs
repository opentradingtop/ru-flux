//! Las contraseñas que se exportan de Firefox, Chrome, Edge, Bitwarden, KeePass...: una tabla CSV con cabecera.
use crate::fichas::Ficha;
use crate::tabla::filas;
use alloc::string::String;
use alloc::vec::Vec;

/// Las fichas de una tabla, o nada si no tiene una columna de contraseñas.
pub fn fichas(t: &str) -> Option<Vec<Ficha>> {
    let f = filas(t);
    let cab: Vec<String> = f.first()?.iter().map(|c| crate::llano::llano(c.trim())).collect();
    let col = |n: &[&str]| n.iter().find_map(|n| cab.iter().position(|c| c == n));
    let clave = col(&["password", "login_password", "contrasena", "contraseña", "clave", "kennwort", "passwort"])?;
    let (nombre, web, usuario, notas, tc, tm) = (col(&["name", "title", "nombre", "titulo", "account"]), col(&["url", "login_uri", "web", "website", "sitio", "web site", "uri"]), col(&["username", "login_username", "usuario", "user", "login name", "login", "email", "benutzername"]), col(&["note", "notes", "notas", "extra", "comments"]), col(&["timecreated"]), col(&["timepasswordchanged"]));
    Some(f[1..].iter().filter_map(|f| {
        let s = |i: Option<usize>| i.and_then(|i| f.get(i)).map(|s| String::from(s.trim())).unwrap_or_default();
        let ms = |i| s(i).parse::<u64>().unwrap_or(0) / 1000;
        let x = Ficha { nombre: s(nombre), web: s(web), usuario: s(usuario), clave: f.get(clave)?.clone(), notas: s(notas), creada: ms(tc), cambiada: ms(tm), ..Ficha::default() };
        (!x.clave.is_empty() || !x.notas.is_empty()).then_some(x)
    }).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn las_de_los_navegadores() {
        // así las exporta Firefox
        let t = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\",\"timeCreated\",\"timeLastUsed\",\"timePasswordChanged\"\r\n\"https://a.com\",\"yo\",\"con,coma \"\"y\"\" más\",,\"https://a.com\",\"{1}\",\"1700000000000\",\"1700000000000\",\"1710000000000\"\r\n\"chrome://FirefoxAccounts\",\"\",\"\",,,,,,\r\n";
        let f = fichas(t).unwrap();
        assert_eq!((f.len(), f[0].web.as_str(), f[0].usuario.as_str(), f[0].clave.as_str(), f[0].creada, f[0].cambiada), (1, "https://a.com", "yo", "con,coma \"y\" más", 1_700_000_000, 1_710_000_000));
        // Chrome y Edge
        let f = fichas("\u{FEFF}name,url,username,password,note\nEjemplo,https://b.com/,ana,s3cr3to,\"dos\nlíneas\"\n").unwrap();
        assert_eq!((f[0].nombre.as_str(), f[0].notas.as_str(), f[0].cambiada), ("Ejemplo", "dos\nlíneas", 0));
        // hecha a mano, con punto y coma
        let f = fichas("Sitio;Usuario;Contraseña\nc.es;pepe; con espacio\n").unwrap();
        assert_eq!((f[0].web.as_str(), f[0].clave.as_str()), ("c.es", " con espacio"));
        assert_eq!(fichas("a,b,c\n1,2,3\n"), None);
        assert_eq!(fichas(""), None);
    }
}
