//! Las etiquetas de una canción: ID3 (las tres versiones que hay y la antigua del final), y la lista INFO de los WAV.
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Etiquetas { pub titulo: String, pub artista: String, pub album: String, pub genero: String, pub anio: u16, pub pista: u16, pub portada: Option<Vec<u8>> }
const GENEROS: &str = "Blues,Classic Rock,Country,Dance,Disco,Funk,Grunge,Hip-Hop,Jazz,Metal,New Age,Oldies,Other,Pop,R&B,Rap,Reggae,Rock,Techno,Industrial,Alternative,Ska,Death Metal,Pranks,Soundtrack,Euro-Techno,Ambient,Trip-Hop,Vocal,Jazz+Funk,Fusion,Trance,Classical,Instrumental,Acid,House,Game,Sound Clip,Gospel,Noise,Alternative Rock,Bass,Soul,Punk,Space,Meditative,Instrumental Pop,Instrumental Rock,Ethnic,Gothic,Darkwave,Techno-Industrial,Electronic,Pop-Folk,Eurodance,Dream,Southern Rock,Comedy,Cult,Gangsta,Top 40,Christian Rap,Pop/Funk,Jungle,Native US,Cabaret,New Wave,Psychadelic,Rave,Showtunes,Trailer,Lo-Fi,Tribal,Acid Punk,Acid Jazz,Polka,Retro,Musical,Rock & Roll,Hard Rock";

/// Los textos «Latin-1» son a menudo UTF-8 sin decirlo: si lo es, se lee como tal.
fn viejo(b: &[u8]) -> String {
    let b = b.split(|&c| c == 0).next().unwrap_or(b);
    match core::str::from_utf8(b) { Ok(s) => s.trim().to_string(), Err(_) => b.iter().map(|&c| c as char).collect::<String>().trim().to_string() }
}
fn ancho(b: &[u8], mut al_reves: bool) -> String {
    let b = match b { [0xFF, 0xFE, r @ ..] => { al_reves = false; r } [0xFE, 0xFF, r @ ..] => { al_reves = true; r } _ => b };
    let u = b.chunks_exact(2).map(|c| if al_reves { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).take_while(|&c| c != 0);
    char::decode_utf16(u).map(|c| c.unwrap_or('?')).collect::<String>().trim().to_string()
}
fn texto(b: &[u8]) -> String {
    let t = match b { [1, r @ ..] => ancho(r, false), [2, r @ ..] => ancho(r, true), [_, r @ ..] => viejo(r), [] => String::new() };
    t.chars().filter(|c| !c.is_control()).take(200).collect()
}
fn numero(t: &str) -> u16 { t.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).take(5).collect::<String>().parse().unwrap_or(0) }
/// «(17)», «17» o «Rock».
fn genero(t: &str) -> String {
    let s = t.strip_prefix('(').and_then(|s| s.split_once(')')).map_or(t, |(n, resto)| if resto.is_empty() { n } else { resto });
    match s.parse::<usize>() { Ok(n) => GENEROS.split(',').nth(n).unwrap_or("").to_string(), Err(_) => s.to_string() }
}
/// Lo que sigue a un texto dentro de un cuadro (tras su cero, o su par de ceros).
fn tras(b: &[u8], ancho: bool) -> &[u8] {
    if ancho { b.chunks_exact(2).position(|c| c == [0, 0]).map_or(&[][..], |i| &b[i * 2 + 2..]) } else { b.iter().position(|&c| c == 0).map_or(&[][..], |i| &b[i + 1..]) }
}

/// La etiqueta del principio. `b` es la etiqueta entera, o lo que se haya leído de ella. La portada pesa: solo si se pide.
pub fn id3v2(b: &[u8], con_portada: bool) -> Etiquetas {
    let mut e = Etiquetas::default();
    let Some(largo) = super::formato::largo_id3(b) else { return e };
    let (version, marcas) = (b[3], b[5]);
    if !(2..=4).contains(&version) { return e; }
    let cuerpo = &b[10..b.len().min(largo as usize)];
    // «desincronizada»: detrás de cada 0xFF metieron un cero
    let limpio: Vec<u8>;
    let mut d = if marcas & 0x80 != 0 && version < 4 { limpio = sin_ceros(cuerpo); &limpio[..] } else { cuerpo };
    let grande = |b: &[u8], siete: bool| b.iter().fold(0usize, |a, &x| a << if siete { 7 } else { 8 } | x as usize);
    if marcas & 0x40 != 0 && version > 2 && d.len() > 4 {
        let n = grande(&d[..4], version == 4) + if version == 3 { 4 } else { 0 };
        d = d.get(n..).unwrap_or(&[]);
    }
    let (cn, ch) = if version == 2 { (3, 6) } else { (4, 10) };
    while d.len() > ch && d[0].is_ascii_uppercase() {
        let mut n = grande(&d[cn..cn * 2], version == 4);
        // hay programas que en la 2.4 ponen el tamaño como en la 2.3
        if version == 4 && n > 127 && d.get(ch + n).is_some_and(|c| *c != 0 && !c.is_ascii_uppercase()) { n = grande(&d[cn..cn * 2], false); }
        let (nombre, marca) = (&d[..cn], if version == 2 { 0 } else { d[9] });
        let corta = ch + n > d.len();
        let v = &d[ch..(ch + n).min(d.len())];
        let v2: Vec<u8>;
        let v = if version == 4 && marca & 2 != 0 { v2 = sin_ceros(v.get(if marca & 1 != 0 { 4 } else { 0 }..).unwrap_or(&[])); &v2[..] } else { v };
        match nombre {
            b"TIT2" | b"TT2" => e.titulo = texto(v),
            b"TPE1" | b"TP1" => e.artista = texto(v),
            b"TPE2" | b"TP2" if e.artista.is_empty() => e.artista = texto(v),
            b"TALB" | b"TAL" => e.album = texto(v),
            b"TCON" | b"TCO" => e.genero = genero(&texto(v)),
            b"TYER" | b"TYE" | b"TDRC" => e.anio = numero(&texto(v)),
            b"TRCK" | b"TRK" => e.pista = numero(&texto(v)),
            b"APIC" | b"PIC" if con_portada && e.portada.is_none() && !corta && v.len() > 8 => {
                let dos = matches!(v[0], 1 | 2);
                let r = if version == 2 { &v[4..] } else { tras(&v[1..], false) }; // tras el tipo de imagen
                let r = tras(r.get(1..).unwrap_or(&[]), dos); // la clase de portada y su descripción
                if r.len() > 64 { e.portada = Some(r.to_vec()); }
            }
            _ => {}
        }
        if corta { break; }
        d = &d[ch + n..];
    }
    e
}
fn sin_ceros(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    for (i, &c) in b.iter().enumerate() { if !(c == 0 && i > 0 && b[i - 1] == 0xFF) { o.push(c); } }
    o
}
/// La etiqueta antigua: los 128 últimos bytes.
pub fn id3v1(b: &[u8]) -> Option<Etiquetas> {
    let b = b.get(b.len().checked_sub(128)?..)?;
    if !b.starts_with(b"TAG") { return None; }
    let t = |a: usize, n: usize| viejo(&b[a..a + n]);
    Some(Etiquetas { titulo: t(3, 30), artista: t(33, 30), album: t(63, 30), anio: numero(&t(93, 4)), pista: if b[125] == 0 { b[126] as u16 } else { 0 }, genero: GENEROS.split(',').nth(b[127] as usize).unwrap_or("").to_string(), portada: None })
}
/// La lista INFO de un WAV.
pub fn info(b: &[u8]) -> Etiquetas {
    let (mut e, mut o) = (Etiquetas::default(), 12);
    let largo = |o: usize| b.get(o + 4..o + 8).map(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize);
    while let Some(n) = largo(o) {
        if &b[o..o + 4] == b"LIST" && b.get(o + 8..o + 12) == Some(b"INFO") {
            let (mut p, fin) = (o + 12, (o + 8 + n).min(b.len()));
            while p + 8 <= fin {
                let n = largo(p).unwrap_or(0);
                let v = viejo(b.get(p + 8..(p + 8 + n).min(fin)).unwrap_or(&[]));
                match &b[p..p + 4] { b"INAM" => e.titulo = v, b"IART" => e.artista = v, b"IPRD" => e.album = v, b"IGNR" => e.genero = v, b"ICRD" => e.anio = numero(&v), b"ITRK" => e.pista = numero(&v), _ => {} }
                p += 8 + n + (n & 1);
            }
        }
        if n > 1 << 30 { break; }
        o += 8 + n + (n & 1);
    }
    e
}
/// Sin etiquetas, por el nombre del archivo: «07 - Artista - Título.mp3», «Artista - Título.mp3» o «07 Título.mp3».
pub fn del_nombre(ruta: &str) -> Etiquetas {
    let n = ruta.rsplit('/').next().unwrap_or(ruta);
    let n = n.rsplit_once('.').map_or(n, |x| x.0).replace('_', " ");
    let mut e = Etiquetas::default();
    let mut t = n.trim();
    let cifras = t.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=3).contains(&cifras) {
        let r = t[cifras..].trim_start_matches([' ', '.', '-', ')']);
        if r.len() < t.len() - cifras && !r.is_empty() { (e.pista, t) = (numero(&t[..cifras]), r); }
    }
    match t.split_once(" - ") { Some((a, b)) if !a.trim().is_empty() && !b.trim().is_empty() => (e.artista, e.titulo) = (a.trim().into(), b.trim().into()), _ => e.titulo = t.into() }
    e
}
impl Etiquetas {
    /// Lo que falte, de otra.
    pub fn completa(mut self, o: Etiquetas) -> Etiquetas {
        for (a, b) in [(&mut self.titulo, o.titulo), (&mut self.artista, o.artista), (&mut self.album, o.album), (&mut self.genero, o.genero)] { if a.is_empty() { *a = b; } }
        if self.anio == 0 { self.anio = o.anio; }
        if self.pista == 0 { self.pista = o.pista; }
        self
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn cuadro(v: u8, n: &str, d: &[u8]) -> Vec<u8> {
        let mut o = n.as_bytes().to_vec();
        let l = d.len();
        match v { 2 => o.extend(&(l as u32).to_be_bytes()[1..]), 3 => { o.extend((l as u32).to_be_bytes()); o.extend([0, 0]) } _ => { o.extend([(l >> 21) as u8 & 127, (l >> 14) as u8 & 127, (l >> 7) as u8 & 127, l as u8 & 127]); o.extend([0, 0]) } }
        o.extend(d);
        o
    }
    fn etiqueta(v: u8, marcas: u8, c: Vec<u8>) -> Vec<u8> {
        let l = c.len();
        let mut o = vec![b'I', b'D', b'3', v, 0, marcas, (l >> 21) as u8 & 127, (l >> 14) as u8 & 127, (l >> 7) as u8 & 127, l as u8 & 127];
        o.extend(c);
        o
    }
    #[test]
    fn las_tres_versiones() {
        let foto: Vec<u8> = (0..300).map(|i| i as u8).collect();
        for v in 2..=4 {
            let n = |a: &'static str, b: &'static str| if v == 2 { a } else { b };
            let mut c = cuadro(v, n("TT2", "TIT2"), "\u{0}Canci\u{f3}n".chars().map(|c| c as u8).collect::<Vec<_>>().as_slice());
            let mut u = vec![1, 0xFF, 0xFE];
            u.extend("Peña 🎵".encode_utf16().flat_map(|x| x.to_le_bytes()));
            c.extend(cuadro(v, n("TP1", "TPE1"), &u));
            c.extend(cuadro(v, n("TCO", "TCON"), b"\0(17)"));
            let mut p = if v == 2 { b"\0JPG\x03tapa\0".to_vec() } else { b"\0image/jpeg\0\x03tapa\0".to_vec() };
            p.extend(&foto);
            c.extend(cuadro(v, n("PIC", "APIC"), &p));
            c.extend(cuadro(v, n("TRK", "TRCK"), b"\x007/12"));
            c.extend(cuadro(v, n("TYE", if v == 4 { "TDRC" } else { "TYER" }), b"\x031998-03-02"));
            c.extend([0; 40]);
            let b = etiqueta(v, 0, c);
            let e = id3v2(&b, true);
            assert_eq!((e.titulo.as_str(), e.artista.as_str(), e.genero.as_str(), e.pista, e.anio), ("Canción", "Peña 🎵", "Rock", 7, 1998), "2.{v}");
            assert_eq!(e.portada.as_deref(), Some(&foto[..]));
            assert!(id3v2(&b, false).portada.is_none());
            for n in 0..b.len() { id3v2(&b[..n], true); } // cortada por cualquier sitio, no falla
        }
        // desincronizada
        let e = id3v2(&etiqueta(3, 0x80, cuadro(3, "TIT2", b"\x01\xFF\0\xFE").into_iter().chain([b'a', 0, 0, 0]).collect()), false);
        assert_eq!(e.titulo, ""); // el tamaño cuenta sin los ceros: aquí solo importa que no se pierda
    }
    #[test]
    fn la_antigua_la_del_wav_y_el_nombre() {
        let mut b = vec![0u8; 500];
        b.extend(b"TAG"); b.resize(628, 0);
        b[503..507].copy_from_slice(b"Hola"); b[533..536].copy_from_slice(b"Ana"); b[593..597].copy_from_slice(b"2001"); b[626] = 9; b[627] = 17;
        let e = id3v1(&b).unwrap();
        assert_eq!((e.titulo.as_str(), e.artista.as_str(), e.anio, e.pista, e.genero.as_str()), ("Hola", "Ana", 2001, 9, "Rock"));
        assert!(id3v1(&b[1..200]).is_none() && id3v1(&[]).is_none());
        let e = info(b"RIFF\0\0\0\0WAVELIST\x1e\0\0\0INFOINAM\x05\0\0\0Voz1\0\0IART\x04\0\0\0Eva\0data\0\0\0\0");
        assert_eq!((e.titulo.as_str(), e.artista.as_str()), ("Voz1", "Eva"));
        for (n, a, t, p) in [("/a/07 - Los Tal - Mi canción.mp3", "Los Tal", "Mi canción", 7), ("Eva_-_Luz.mp3", "Eva", "Luz", 0), ("12. Fin.wav", "", "Fin", 12), ("1999.mp3", "", "1999", 0), ("voz-20261222-101500.wav", "", "voz-20261222-101500", 0), ("99.mp3", "", "99", 0)] {
            let e = del_nombre(n);
            assert_eq!((e.artista.as_str(), e.titulo.as_str(), e.pista), (a, t, p), "{n}");
        }
        assert_eq!(genero("(9)Heavy") + &genero("200") + &genero("8"), "HeavyJazz");
    }
}
