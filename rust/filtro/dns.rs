//! Las consultas de nombres que hacen por su cuenta los programas de Linux (Firefox): qué nombre piden, y la respuesta «no existe» para los que no se permiten.

/// El nombre que pide una consulta DNS, escrito en `o`. `None` si no es una consulta normal de un solo nombre.
pub fn nombre<'a>(q: &[u8], o: &'a mut [u8; 256]) -> Option<&'a str> {
    if q.len() < 17 || q[2] & 0xF8 != 0 || q[4] != 0 || q[5] != 1 { return None; }
    let (mut i, mut k) = (12, 0);
    loop {
        let l = *q.get(i)? as usize;
        i += 1;
        if l == 0 { break; }
        if l > 63 || k + l + 1 > 254 { return None; }
        if k > 0 { o[k] = b'.'; k += 1; }
        for &c in q.get(i..i + l)? { if !(c.is_ascii_alphanumeric() || c == b'-' || c == b'_') { return None; } o[k] = c; k += 1; }
        i += l;
    }
    q.get(i..i + 4)?;
    core::str::from_utf8(&o[..k]).ok().filter(|s| !s.is_empty())
}
/// La respuesta «ese nombre no existe» a una consulta. Da cuánto ocupa.
pub fn no_existe(q: &[u8], o: &mut [u8]) -> usize {
    // la cabecera y la pregunta, sin lo que venga detrás (EDNS)
    let mut i = 12;
    while let Some(&l) = q.get(i) { i += 1 + l as usize; if l == 0 { break; } }
    let n = i + 4;
    if n > q.len() || n > o.len() { return 0; }
    o[..n].copy_from_slice(&q[..n]);
    o[2] = 0x81 | q[2] & 1;
    o[3] = 0x83;
    o[4..12].copy_from_slice(&[0, 1, 0, 0, 0, 0, 0, 0]);
    n
}
/// La respuesta con una dirección puesta por nosotros. Si no se pide una dirección IPv4, que no hay.
pub fn responde(q: &[u8], ip: [u8; 4], o: &mut [u8]) -> usize {
    let n = no_existe(q, o);
    if n == 0 { return 0; }
    o[3] = 0x80;
    if o[n - 4..n] != [0, 1, 0, 1] { return n; }
    let Some(r) = o.get_mut(n..n + 16) else { return 0 };
    // el mismo nombre (está en el byte 12), dirección, Internet, 300 segundos, 4 bytes
    r[..12].copy_from_slice(&[0xC0, 12, 0, 1, 0, 1, 0, 0, 1, 44, 0, 4]);
    r[12..].copy_from_slice(&ip);
    o[7] = 1;
    n + 16
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const Q: &[u8] = b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x01\x02es\x07vikidia\x03org\x00\x00\x1c\x00\x01\x00\x00)\x04\xb0\x00\x00\x00\x00\x00\x00";
    #[test]
    fn se_lee_y_se_niega() {
        let mut o = [0; 256];
        assert_eq!(nombre(Q, &mut o), Some("es.vikidia.org"));
        let mut r = [0; 512];
        let n = no_existe(Q, &mut r);
        assert_eq!(&r[..n], b"\x12\x34\x81\x83\x00\x01\x00\x00\x00\x00\x00\x00\x02es\x07vikidia\x03org\x00\x00\x1c\x00\x01");
        assert_eq!(no_existe(Q, &mut [0; 20]), 0);
    }
    #[test]
    fn la_nuestra() {
        let mut r = [0; 512];
        let n = responde(Q, [1, 2, 3, 4], &mut r);
        assert_eq!((&r[2..8], n), (&[0x81, 0x80, 0, 1, 0, 0][..], 12 + 16 + 4));
        let mut a = std::vec::Vec::from(Q);
        a[29] = 1;
        let n = responde(&a, [1, 2, 3, 4], &mut r);
        assert_eq!(&r[2..8], [0x81, 0x80, 0, 1, 0, 1]);
        assert_eq!(&r[n - 16..n], [0xC0, 12, 0, 1, 0, 1, 0, 0, 1, 44, 0, 4, 1, 2, 3, 4]);
        assert_eq!(responde(&a, [1, 2, 3, 4], &mut [0; 40]), 0);
    }
    #[test]
    fn las_rotas() {
        let mut o = [0; 256];
        for n in 0..32 { assert_eq!(nombre(&Q[..n], &mut o), None, "{n}"); no_existe(&Q[..n], &mut [0; 64]); }
        let mut m = std::vec::Vec::from(Q);
        for i in 0..m.len() { for b in [0, 1, 63, 64, 192, 255] { let a = m[i]; m[i] = b; nombre(&m, &mut o); no_existe(&m, &mut [0; 512]); m[i] = a; } }
    }
}
