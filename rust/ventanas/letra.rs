//! La letra de 8x16 de los títulos, leída de `kernel/font8x16.h` al compilar.

const fn lee(t: &[u8]) -> [u8; 4096] {
    let mut o = [0u8; 4096];
    // se empieza detrás de la llave, para saltar el comentario y el tamaño de la tabla
    let mut i = 0;
    while t[i] != b'{' {
        i += 1;
    }
    let (mut n, mut v, mut hay) = (0, 0u32, false);
    while i < t.len() {
        let c = t[i];
        if c.is_ascii_digit() {
            v = v * 10 + (c - b'0') as u32;
            hay = true;
        } else if hay {
            assert!(v < 256);
            o[n] = v as u8;
            n += 1;
            v = 0;
            hay = false;
        }
        i += 1;
    }
    assert!(n == 4096);
    o
}
static LETRA: [u8; 4096] = lee(include_bytes!("../../kernel/font8x16.h"));

/// Las 16 filas de una letra; el bit más alto es el punto de la izquierda.
pub fn dibujo(c: char) -> &'static [u8] {
    let i = cp437(c) as usize * 16;
    &LETRA[i..i + 16]
}

fn cp437(c: char) -> u8 {
    const M: [(char, u8); 32] = [
        ('á', 160), ('é', 130), ('í', 161), ('ó', 162), ('ú', 163), ('ñ', 164), ('Ñ', 165), ('ü', 129), ('Ü', 154),
        ('É', 144), ('¿', 168), ('¡', 173), ('º', 167), ('ª', 166), ('ç', 135), ('Ç', 128), ('à', 133), ('è', 138),
        ('ò', 149), ('Á', 65), ('Í', 73), ('Ó', 79), ('Ú', 85), ('·', 250), ('¬', 170), ('´', 39), ('¨', 34),
        ('ä', 132), ('ö', 148), ('Ä', 142), ('Ö', 153), ('ß', 225),
    ];
    if c.is_ascii() {
        return c as u8;
    }
    M.iter().find(|m| m.0 == c).map_or(b'?', |m| m.1)
}
