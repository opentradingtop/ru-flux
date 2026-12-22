//! Tablas CSV, separadas por comas, puntos y coma o tabuladores. La usan varias piezas (con `#[path]`).
use alloc::string::String;
use alloc::vec::Vec;

pub fn filas(t: &str) -> Vec<Vec<String>> {
    let t = t.strip_prefix('\u{FEFF}').unwrap_or(t);
    // la separa lo que más salga en la primera línea
    let l = t.lines().next().unwrap_or("");
    let sep = [',', ';', '\t'].into_iter().max_by_key(|c| l.matches(*c).count()).unwrap_or(',');
    let (mut o, mut fila, mut c, mut dentro) = (Vec::new(), Vec::new(), String::new(), false);
    let mut i = t.chars().peekable();
    while let Some(x) = i.next() {
        match x {
            '"' if dentro && i.peek() == Some(&'"') => { i.next(); c.push('"'); }
            '"' if dentro || c.is_empty() => dentro = !dentro,
            '\r' if !dentro => {}
            '\n' if !dentro => { fila.push(core::mem::take(&mut c)); o.push(core::mem::take(&mut fila)); }
            x if x == sep && !dentro => fila.push(core::mem::take(&mut c)),
            x => c.push(x),
        }
    }
    if !c.is_empty() || !fila.is_empty() { fila.push(c); o.push(fila); }
    o.retain(|f| f.iter().any(|c| !c.trim().is_empty()));
    o
}
