//! Los marcadores: los que se enseñan en la barra y los demás. Se pueden sacar y traer en el HTML que usan los otros navegadores.
use crate::direccion::parte;
use crate::{campo, escapa, llano};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub struct Marcador { pub url: String, pub titulo: String, /** se ve en la barra de marcadores */ pub barra: bool }
#[derive(Default)]
pub struct Marcadores { pub v: Vec<Marcador>, pub cambiados: bool }
impl Marcadores {
    pub fn lee(t: &str) -> Marcadores { Marcadores { v: t.lines().filter_map(|l| { let mut c = l.split('\t'); let (b, u) = (c.next()?, c.next()?); parte(u)?; Some(Marcador { url: u.to_string(), titulo: c.next().unwrap_or("").to_string(), barra: b == "1" }) }).collect(), cambiados: false } }
    pub fn texto(&self) -> String { self.v.iter().map(|m| format!("{}\t{}\t{}\n", m.barra as u8, campo(&m.url), campo(&m.titulo))).collect() }
    pub fn esta(&self, url: &str) -> bool { self.v.iter().any(|m| m.url == url) }
    pub fn pon(&mut self, url: &str, titulo: &str, barra: bool) -> bool {
        if parte(url).is_none() || self.esta(url) || self.v.len() >= 5000 { return false; }
        self.v.push(Marcador { url: url.to_string(), titulo: if titulo.trim().is_empty() { url.to_string() } else { titulo.trim().to_string() }, barra });
        self.cambiados = true;
        true
    }
    pub fn quita(&mut self, url: &str) { let n = self.v.len(); self.v.retain(|m| m.url != url); self.cambiados |= n != self.v.len(); }
    pub fn busca(&self, t: &str, tope: usize) -> Vec<&Marcador> {
        let t = llano(t);
        let p: Vec<&str> = t.split_whitespace().collect();
        if p.is_empty() { return Vec::new(); }
        self.v.iter().filter(|m| { let s = llano(&format!("{} {}", m.url, m.titulo)); p.iter().all(|p| s.contains(p)) }).take(tope).collect()
    }
    /// El formato de siempre (NETSCAPE-Bookmark-file-1), que entienden todos.
    pub fn a_html(&self) -> String {
        let mut o = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n");
        for m in &self.v { o.push_str(&format!("    <DT><A HREF=\"{}\">{}</A>\n", escapa(&m.url), escapa(&m.titulo))); }
        o + "</DL><p>\n"
    }
    /// Trae los de otro navegador. Devuelve cuántos eran nuevos.
    pub fn de_html(&mut self, t: &str) -> usize {
        let (mut n, mut r) = (0, t);
        let sin = |s: &str| s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
        while let Some(i) = r.find("<A ").or_else(|| r.find("<a ")) {
            r = &r[i + 3..];
            let Some(f) = r.find('>') else { break };
            let (cab, resto) = r.split_at(f);
            let u = cab.find("HREF=\"").or_else(|| cab.find("href=\"")).and_then(|i| cab[i + 6..].split('"').next()).unwrap_or("");
            let ti = resto[1..].split('<').next().unwrap_or("");
            n += self.pon(&sin(u), &sin(ti), false) as usize;
            r = resto;
        }
        n
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test] fn todo() {
        let mut m = Marcadores::default();
        assert!(m.pon("https://a.es/", " Casa\tde <A> ", true) && !m.pon("https://a.es/", "otra", true) && !m.pon("flamboyan:x", "", true));
        m.pon("https://b.es/?a=1&b=\"2\"", "", false);
        let k = Marcadores::lee(&m.texto());
        assert_eq!((k.v.len(), k.v[0].titulo.as_str(), k.v[0].barra, k.v[1].titulo.as_str()), (2, "Casa de <A>", true, "https://b.es/?a=1&b=\"2\""));
        let mut o = Marcadores::default();
        assert_eq!((o.de_html(&k.a_html()), o.de_html(&k.a_html())), (2, 0));
        assert_eq!((o.v[0].titulo.as_str(), o.v[1].url.as_str()), ("Casa de <A>", "https://b.es/?a=1&b=\"2\""));
        assert_eq!(o.busca("cása", 9).len(), 1);
        o.quita("https://a.es/");
        assert_eq!(o.v.len(), 1);
        for s in ["<A ", "<A HREF=\"", "<A HREF=\"x\">", "<a href=\"javascript:1\">x</a>"] { assert_eq!(o.de_html(s), 0); }
    }
}
