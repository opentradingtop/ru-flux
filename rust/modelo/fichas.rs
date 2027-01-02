//! Partir el texto en fichas (trozos de palabra con número) y volver a juntarlas. Hay dos familias: la de GPT-2, que parte por
//! palabras y va uniendo parejas según una lista (Llama 3, Qwen, SmolLM...), y la de SentencePiece, que une las parejas con
//! mejor puntuación (Llama 2, Mistral, Gemma).
use crate::gguf::{Cabecera, Textos};
use crate::Error;
use alloc::string::String;
use alloc::vec::Vec;

/// Tabla de números a números, a medio llenar como mucho.
struct Tabla { k: Vec<u64>, v: Vec<u32>, mascara: usize }
const VACIO: u64 = u64::MAX;
impl Tabla {
    fn para(n: usize) -> Tabla {
        let t = (n * 2 + 16).next_power_of_two();
        Tabla { k: alloc::vec![VACIO; t], v: alloc::vec![0; t], mascara: t - 1 }
    }
    fn sitio(&self, k: u64) -> usize {
        let mut i = (k.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 29) as usize & self.mascara;
        while self.k[i] != VACIO && self.k[i] != k {
            i = i + 1 & self.mascara;
        }
        i
    }
    fn pon(&mut self, k: u64, v: u32) {
        let i = self.sitio(k);
        if self.k[i] == VACIO {
            (self.k[i], self.v[i]) = (k, v); // si se repite, vale la primera
        }
    }
    fn busca(&self, k: u64) -> Option<u32> {
        let i = self.sitio(k);
        (self.k[i] == k).then(|| self.v[i])
    }
}
fn picadillo(b: &[u8]) -> u64 { b.iter().fold(0xCBF2_9CE4_8422_2325, |h, c| (h ^ *c as u64).wrapping_mul(0x100_0000_01B3)) & (u64::MAX >> 1) }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Corte { Gpt2, CifraSuelta, Llama3, Qwen, O200k }
pub struct Vocabulario {
    textos: Textos,
    puntos: Vec<f32>,
    clases: Vec<u8>,
    por_texto: Tabla,
    /// Pareja de fichas → en qué orden se une. Y con qué ficha queda.
    parejas: Tabla,
    juntas: Vec<u32>,
    de_byte: [u32; 256],
    espm: bool,
    corte: Corte,
    /// SentencePiece pone un espacio delante de todo.
    delante: bool,
    pub principio: Option<u32>,
    pub finales: Vec<u32>,
}
/// La letra con la que GPT-2 escribe cada byte.
fn letra_de(b: u8) -> char {
    let normal = |b: u8| matches!(b, 33..=126 | 161..=172 | 174..=255);
    if normal(b) { b as char } else { char::from_u32(256 + (0..b).filter(|x| !normal(*x)).count() as u32).unwrap_or('?') }
}
fn byte_de(c: char) -> Option<u8> {
    match c as u32 {
        n @ (33..=126 | 161..=172 | 174..=255) => Some(n as u8),
        n @ 256..=323 => (0..=255u8).find(|b| letra_de(*b) as u32 == n),
        _ => None,
    }
}
const ESPACIO: &str = "\u{2581}";
/// Las fichas con las que un modelo dice que ha terminado.
const FINALES: [&str; 13] = ["<|return|>", "<|call|>", "<|im_end|>", "<|eot_id|>", "<|end|>", "<|EOT|>", "<end_of_turn>", "<|endoftext|>", "</s>", "<|end_of_text|>", "<｜end▁of▁sentence｜>", "<|eom_id|>", "<|endofturn|>"];

impl Vocabulario {
    /// Se queda con las listas de la cabecera.
    pub fn de(c: &mut Cabecera) -> Result<Vocabulario, Error> {
        let espm = match c.texto("tokenizer.ggml.model") {
            "gpt2" => false,
            "llama" => true,
            _ => return Err(Error::OtroTipo),
        };
        let corte = match c.texto("tokenizer.ggml.pre") {
            "llama-bpe" | "llama3" | "llama-v3" | "smaug-bpe" | "dbrx" => Corte::Llama3,
            "smollm" | "starcoder" | "refact" | "command-r" | "codeshell" => Corte::CifraSuelta,
            "gpt-4o" | "kanana2" => Corte::O200k,
            "gpt-2" | "default" | "" | "phi-2" | "mpt" | "olmo" => Corte::Gpt2,
            _ => Corte::Qwen,
        };
        let numero = |k: &str| c.numero(k).filter(|n| *n >= 0).map(|n| n as u32);
        let (principio, final_, vuelta) = (numero("tokenizer.ggml.bos_token_id"), numero("tokenizer.ggml.eos_token_id"), numero("tokenizer.ggml.eot_token_id"));
        let con_principio = c.numero("tokenizer.ggml.add_bos_token").map_or(espm, |n| n != 0);
        let delante = c.numero("tokenizer.ggml.add_space_prefix").is_none_or(|n| n != 0);
        let (textos, puntos, clases, mezclas) = (core::mem::take(&mut c.fichas), core::mem::take(&mut c.puntos), core::mem::take(&mut c.clases), core::mem::take(&mut c.mezclas));
        let n = textos.cuantos();
        if n < 256 || espm && puntos.len() < n || !espm && mezclas.cuantos() == 0 {
            return Err(Error::Formato);
        }
        let mut por_texto = Tabla::para(n);
        for i in 0..n {
            por_texto.pon(picadillo(textos.texto(i)), i as u32);
        }
        let mut v = Vocabulario { textos, puntos, clases, por_texto, parejas: Tabla::para(mezclas.cuantos()), juntas: Vec::with_capacity(mezclas.cuantos()), de_byte: [0; 256], espm, corte, delante, principio: None, finales: Vec::new() };
        for b in 0..=255u8 {
            let mut s = String::new();
            if espm { s = alloc::format!("<0x{b:02X}>") } else { s.push(letra_de(b)) }
            v.de_byte[b as usize] = v.busca(s.as_bytes()).unwrap_or(0);
        }
        let mut junto = Vec::new();
        for i in 0..mezclas.cuantos() {
            let m = mezclas.texto(i);
            // el espacio que separa la pareja es el único que puede haber: dentro van escritos con otra letra
            let Some(k) = m.iter().position(|c| *c == b' ').filter(|k| *k > 0) else { v.juntas.push(0); continue };
            let (a, b) = (&m[..k], &m[k + 1..]);
            junto.clear();
            junto.extend_from_slice(a);
            junto.extend_from_slice(b);
            let (Some(a), Some(b), Some(c)) = (v.busca(a), v.busca(b), v.busca(&junto)) else { v.juntas.push(0); continue };
            v.parejas.pon((a as u64) << 32 | b as u64, i as u32);
            v.juntas.push(c);
        }
        v.principio = principio.filter(|p| con_principio && (*p as usize) < n);
        v.finales = final_.into_iter().chain(vuelta).chain(FINALES.iter().filter_map(|t| v.especial(t))).collect();
        // en GPT-OSS `<|end|>` solo acaba lo que piensa: después viene la respuesta
        if let (Some(_), Some(_), Some(f)) = (v.especial("<|return|>"), v.especial("<|call|>"), v.especial("<|end|>")) {
            v.finales.retain(|x| *x != f);
        }
        Ok(v)
    }
    pub fn cuantas(&self) -> usize { self.textos.cuantos() }
    fn busca(&self, t: &[u8]) -> Option<u32> { self.por_texto.busca(picadillo(t)).filter(|i| self.textos.texto(*i as usize) == t) }
    /// Una de las fichas de control del modelo, por su nombre. Lo que escribe el usuario nunca se convierte en una de estas.
    pub fn especial(&self, t: &str) -> Option<u32> { self.busca(t.as_bytes()).filter(|i| self.clases.get(*i as usize).is_none_or(|c| *c != 1)) }
    /// Una marca del modelo, no texto.
    pub fn es_marca(&self, f: u32) -> bool { self.clases.get(f as usize) == Some(&3) }
    pub fn es_final(&self, f: u32) -> bool { self.finales.contains(&f) }

    /// Parte `t` y añade las fichas a `o`. `primero`: no hay texto delante.
    pub fn parte(&self, t: &str, primero: bool, o: &mut Vec<u32>) {
        if t.is_empty() {
            return;
        }
        if self.espm {
            let mut s = String::with_capacity(t.len() + 8);
            if primero && self.delante {
                s.push_str(ESPACIO);
            }
            t.chars().for_each(|c| if c == ' ' { s.push_str(ESPACIO) } else { s.push(c) });
            // ninguna ficha tiene un espacio después de una letra: se puede partir ahí
            let mut a = 0;
            let mut antes = true;
            for (i, c) in s.char_indices() {
                let esp = c == '\u{2581}';
                if esp && !antes {
                    self.une_mejores(&s[a..i], o);
                    a = i;
                }
                antes = esp;
            }
            self.une_mejores(&s[a..], o);
        } else {
            let mut r = t;
            while !r.is_empty() {
                let n = corta(r, self.corte);
                self.une_parejas(&r.as_bytes()[..n], o);
                r = &r[n..];
            }
        }
    }
    fn une_parejas(&self, t: &[u8], o: &mut Vec<u32>) {
        for t in t.chunks(400) {
            let a = o.len();
            o.extend(t.iter().map(|b| self.de_byte[*b as usize]));
            loop {
                let mejor = o[a..].windows(2).enumerate().filter_map(|(i, p)| self.parejas.busca((p[0] as u64) << 32 | p[1] as u64).map(|r| (r, i))).min();
                let Some((r, i)) = mejor else { break };
                o[a + i] = self.juntas[r as usize];
                o.remove(a + i + 1);
            }
        }
    }
    fn une_mejores(&self, t: &str, o: &mut Vec<u32>) {
        if t.is_empty() {
            return;
        }
        let mut c: Vec<usize> = t.char_indices().map(|(i, _)| i).collect();
        c.push(t.len());
        let b = t.as_bytes();
        while c.len() > 2 && c.len() < 2000 {
            let mut mejor: Option<(f32, usize)> = None;
            for (i, w) in c.windows(3).enumerate() {
                if let Some(f) = self.busca(&b[w[0]..w[2]]) && mejor.is_none_or(|m| self.puntos[f as usize] > m.0) {
                    mejor = Some((self.puntos[f as usize], i));
                }
            }
            let Some((_, i)) = mejor else { break };
            c.remove(i + 1);
        }
        for w in c.windows(2) {
            match self.busca(&b[w[0]..w[1]]) {
                Some(f) => o.push(f),
                None => o.extend(b[w[0]..w[1]].iter().map(|b| self.de_byte[*b as usize])),
            }
        }
    }
    /// Los bytes de una ficha (pueden ser media letra). Las de control no dicen nada.
    pub fn junta(&self, f: u32, o: &mut Vec<u8>) {
        let t = self.textos.texto(f as usize);
        match self.clases.get(f as usize).copied().unwrap_or(1) {
            2 | 3 | 5 => {}
            6 => o.extend(core::str::from_utf8(t).ok().and_then(|t| t.strip_prefix("<0x")).and_then(|t| u8::from_str_radix(t.trim_end_matches('>'), 16).ok())),
            4 => o.extend_from_slice(t),
            _ => {
                let Ok(t) = core::str::from_utf8(t) else { return };
                for c in t.chars() {
                    if self.espm && c == '\u{2581}' {
                        o.push(b' ');
                    } else if let Some(b) = byte_de(c).filter(|_| !self.espm) {
                        o.push(b);
                    } else {
                        o.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                    }
                }
            }
        }
    }
    /// El nombre con el que está en la lista, también el de las de control.
    pub fn nombre(&self, f: u32) -> &[u8] { self.textos.texto(f as usize) }
}

/// Acentos y demás marcas que van sobre la letra de antes.
fn marca(c: char) -> bool { matches!(c as u32, 0x300..=0x36F | 0x483..=0x489 | 0x591..=0x5BD | 0x610..=0x61A | 0x64B..=0x65F | 0x93C | 0x94D | 0x951..=0x954 | 0x9BC | 0x9CD | 0xA3C | 0xA4D | 0xABC | 0xACD | 0xB3C | 0xB4D | 0xBCD | 0xC4D | 0xCBC | 0xCCD | 0xD4D | 0xDCA | 0xE3A | 0xE47..=0xE4E | 0xEC8..=0xECC | 0x1037 | 0x1039 | 0x103A | 0x17C9..=0x17D3 | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0x3099 | 0x309A | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F) }
/// Los números romanos de un solo signo son números, no letras.
fn letra(c: char) -> bool { c.is_alphabetic() && !c.is_numeric() }
/// La palabra con la que empieza `t` para GPT-4o y GPT-OSS, si empieza por una: una letra cualquiera delante, mayúsculas,
/// minúsculas, y la contracción inglesa pegada. Las letras que no tienen mayúscula (chino, árabe...) valen de las dos.
fn palabra_o200k(t: &str) -> Option<usize> {
    let sin = |c: char| marca(c) || matches!(c, 'ª' | 'º') || letra(c) && !c.is_uppercase() && !c.is_lowercase();
    let (alta, baja) = (|c: char| c.is_uppercase() && letra(c) || sin(c), |c: char| c.is_lowercase() && letra(c) || sin(c));
    let desde = |a: usize| -> Option<usize> {
        let r = &t[a..];
        let n = r.find(|c| !alta(c)).unwrap_or(r.len());
        let m = r[n..].find(|c| !baja(c)).unwrap_or(r.len() - n);
        if m > 0 {
            return Some(a + n + m);
        }
        // sin minúsculas detrás: hasta la última que también pueda serlo; si no hay ninguna, todas las mayúsculas
        r[..n].char_indices().rev().find(|(_, c)| baja(*c)).map(|(i, c)| a + i + c.len_utf8()).or((n > 0).then_some(a + n))
    };
    let c = t.chars().next()?;
    let suelta = !matches!(c, '\r' | '\n') && !letra(c) && !c.is_numeric();
    let n = if suelta { desde(c.len_utf8()) } else { None }.or_else(|| desde(0))?;
    let pegada = t[n..].strip_prefix('\'').and_then(|r| ["s", "t", "re", "ve", "m", "ll", "d"].iter().find(|s| r.get(..s.len()).is_some_and(|x| x.eq_ignore_ascii_case(s))));
    Some(n + pegada.map_or(0, |s| 1 + s.len()))
}
/// Cuántos bytes tiene la primera «palabra» de `t`, según la familia del modelo.
fn corta(t: &str, como: Corte) -> usize {
    let cifra = |c: char| c.is_numeric();
    let otro = |c: char| !c.is_whitespace() && !letra(c) && !cifra(c);
    let mientras = |t: &str, f: &dyn Fn(char) -> bool| t.find(|c| !f(c)).unwrap_or(t.len());
    let c = t.chars().next().unwrap_or(' ');
    let nuevo = matches!(como, Corte::Llama3 | Corte::Qwen | Corte::O200k);
    if como == Corte::O200k && let Some(n) = palabra_o200k(t) {
        return n;
    }
    // 's, 't, 're...
    if c == '\'' && como != Corte::O200k {
        for s in ["s", "t", "re", "ve", "m", "ll", "d"] {
            if let Some(x) = t.get(1..1 + s.len()) && (x == s || nuevo && x.eq_ignore_ascii_case(s)) {
                return 1 + s.len();
            }
        }
    }
    let resto = &t[c.len_utf8()..];
    let segundo = resto.chars().next();
    if letra(c) {
        return mientras(t, &letra);
    }
    if cifra(c) {
        return match como {
            Corte::Gpt2 => mientras(t, &cifra),
            Corte::Llama3 | Corte::O200k => t.char_indices().take(3).take_while(|(_, c)| cifra(*c)).map(|(i, c)| i + c.len_utf8()).last().unwrap_or(1),
            _ => c.len_utf8(),
        };
    }
    // un signo o un espacio pegado a la palabra que sigue
    if segundo.is_some_and(letra) && (c == ' ' || nuevo && c != '\r' && c != '\n') {
        return c.len_utf8() + mientras(resto, &letra);
    }
    if como == Corte::Gpt2 && c == ' ' && segundo.is_some_and(cifra) {
        return 1 + mientras(resto, &cifra);
    }
    if otro(c) || c == ' ' && segundo.is_some_and(otro) {
        let d = if c == ' ' { 1 } else { 0 };
        let n = d + mientras(&t[d..], &otro);
        return if nuevo { n + mientras(&t[n..], &|c| c == '\r' || c == '\n' || c == '/' && como == Corte::O200k) } else { n };
    }
    // espacios: hasta el último salto de línea; si no hay, todos menos el que va pegado a la palabra siguiente
    let n = mientras(t, &char::is_whitespace);
    if nuevo && let Some(k) = t[..n].rfind(['\r', '\n']) {
        return k + 1;
    }
    if n == t.len() || como == Corte::CifraSuelta && t[n..].starts_with(cifra) {
        return n;
    }
    let ultimo = t[..n].chars().next_back().map_or(1, char::len_utf8);
    if n > ultimo { n - ultimo } else { n }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn palabras(t: &str, c: Corte) -> Vec<&str> {
        let (mut r, mut o) = (t, Vec::new());
        while !r.is_empty() {
            let n = corta(r, c);
            assert!(n > 0 && r.is_char_boundary(n), "{r:?}");
            o.push(&r[..n]);
            r = &r[n..];
        }
        o
    }
    #[test]
    fn cortes() {
        assert_eq!(palabras("Hello world 12345, it's  me\n\n  ok ", Corte::Qwen), ["Hello", " world", " ", "1", "2", "3", "4", "5", ",", " it", "'s", " ", " me", "\n\n", " ", " ok", " "]);
        assert_eq!(palabras("x=12345;\n(años)", Corte::Llama3), ["x", "=", "123", "45", ";\n", "(años", ")"]);
        assert_eq!(palabras("a 123  b", Corte::Gpt2), ["a", " 123", " ", " b"]);
        assert_eq!(palabras("a 123  b", Corte::CifraSuelta), ["a", " ", "1", "2", "3", " ", " b"]);
        assert_eq!(palabras("¿Qué?!  \n x", Corte::Qwen), ["¿Qué", "?!", "  \n", " x"]);
        assert_eq!(palabras("It's XMLHttpRequest DON'T 12345 a/b!!/\n\n  ok", Corte::O200k), ["It's", " XMLHttp", "Request", " DON'T", " ", "123", "45", " a", "/b", "!!/\n\n", " ", " ok"]);
        assert_eq!(palabras("ÁRBOL ñandú 日本Ab日B e\u{301}l ❤\u{fe0f}'", Corte::O200k), ["ÁRBOL", " ñandú", " 日本Ab日", "B", " e\u{301}l", " ❤\u{fe0f}'"]);
        for c in [Corte::Gpt2, Corte::CifraSuelta, Corte::Llama3, Corte::Qwen, Corte::O200k] {
            for t in ["", " ", "'", "' ", "\u{a0}ñ\u{301}\t\t", "你好,世界 ½ 🙂🙂", "\r\n\r\n a\u{3000}b"] {
                assert_eq!(palabras(t, c).concat(), t);
            }
        }
    }
    #[test]
    fn letras_de_bytes() {
        for b in 0..=255u8 {
            assert_eq!(byte_de(letra_de(b)), Some(b));
        }
        assert_eq!((letra_de(b' '), letra_de(b'\n')), ('Ġ', 'Ċ'));
    }
}
