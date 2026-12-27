//! Las tramas como las quiere y como las da el programa de la tarjeta: delante de cada una que se envía van 118 bytes que dicen cómo
//! hay que mandarla, y delante de cada una que llega, 38 que cuentan cómo se ha oído.
//!
//! Las velocidades van en medios megabits por segundo, como en los faros: 2 es 1 Mbit/s y 108, 54.

/// Lo que va delante de una trama que se envía.
pub const ENVIO: usize = 118;
/// Dónde empieza una trama que llega, contando desde el principio de su hueco.
pub const LLEGADA: usize = 38;
/// La suma de comprobación del final, que la tarjeta pone al enviar y deja al recibir.
const SUMA: usize = 4;
/// Las antiguas (802.11b) y las normales (802.11g), cada una por su orden.
pub const VELOCIDADES: [u8; 12] = [2, 4, 11, 22, 12, 18, 24, 36, 48, 72, 96, 108];
/// Cuántas veces se prueba con la primera velocidad antes de pasar a la de reserva, y cuántas en total.
pub const INTENTOS: (u8, u8) = (3, 7);

/// Es una de las normales (se modula con muchas portadoras a la vez).
pub fn normal(v: u8) -> bool {
    !matches!(v, 2 | 4 | 11 | 22)
}
/// Cómo se llama a cada velocidad en la cabecera que va por el aire.
pub fn codigo(v: u8) -> u8 {
    match v {
        12 => 0xb,
        18 => 0xf,
        24 => 0xa,
        36 => 0xe,
        48 => 0x9,
        72 => 0xd,
        96 => 0x8,
        108 => 0xc,
        _ => v * 5,
    }
}
fn de_codigo(plcp: u8, normal: bool) -> u8 {
    let c = if normal { plcp & 0xf } else { plcp };
    VELOCIDADES.into_iter().find(|&v| self::normal(v) == normal && codigo(v) == c).unwrap_or(0)
}
/// Cómo se modula: anchura del canal (20 MHz), de cada cuántos bits uno es de repaso, y cuántos caben en cada portadora. Las
/// normales salen por las dos antenas con un poco de retraso entre ellas, para que no se anulen.
fn modo(v: u8) -> u16 {
    const DOS_ANTENAS: u16 = 0x8;
    let (repaso, bits) = match v {
        12 => (0, 0),
        18 => (2, 0),
        24 => (0, 1),
        36 => (2, 1),
        48 => (0, 2),
        72 => (2, 2),
        96 => (1, 3),
        108 => (2, 3),
        _ => return 2,
    };
    2 | DOS_ANTENAS | repaso << 8 | bits << 11
}
/// La cabecera que va por el aire, a la velocidad más lenta: con qué velocidad viene lo demás y cuánto es (con la suma del final).
fn anuncio(v: u8, octetos: usize) -> [u8; 4] {
    if normal(v) {
        return (codigo(v) as u32 | (octetos as u32 & 0xfff) << 5).to_le_bytes();
    }
    let us = (octetos * 16).div_ceil(v as usize);
    // a 11 Mbit/s, un microsegundo puede no decir cuántos bytes son: un bit aparte lo aclara
    let sobra = v == 22 && us * 22 - octetos * 16 >= 16;
    let [a, b] = (us as u16).to_le_bytes();
    [codigo(v), if sobra { 0x84 } else { 0x04 }, a, b]
}
/// Lo que tarda en el aire una trama de tantos bytes, en microsegundos.
pub fn tarda(v: u8, octetos: usize) -> u32 {
    let bits = (octetos + SUMA) * 8;
    (if normal(v) {
        // en grupos de 4 µs, con 22 bits de más, y 6 µs de silencio al final
        20 + 4 * (bits + 22).div_ceil(2 * v as usize) + 6
    } else {
        192 + (bits * 2).div_ceil(v as usize)
    }) as u32
}
/// Lo que hay que esperar por el acuse de una trama: la pausa y el acuse, a la velocidad obligatoria que le toca.
pub fn acuse(v: u8) -> u16 {
    let suya = match v {
        2 => 2,
        4 | 11 | 22 => 4,
        12 | 18 => 12,
        24 | 36 => 24,
        _ => 48,
    };
    10 + tarda(suya, 10) as u16
}

/// Va para todos, así que nadie contesta.
fn para_todos(t: &[u8]) -> bool {
    t[4] & 1 != 0
}
/// La duración que hay que poner en la propia trama: el tiempo que los demás tienen que callar para que llegue el acuse.
pub fn duracion(t: &[u8], v: u8) -> u16 {
    if para_todos(t) { 0 } else { acuse(v) }
}
/// Lo que va delante de `t` (una trama 802.11 entera, sin la suma del final). `v`: la velocidad y la de reserva. `resguardo`: lo que
/// vuelve al acabar, para saber de cuál se habla.
pub fn envio(t: &[u8], v: [u8; 2], canal: u8, resguardo: u16) -> [u8; ENVIO] {
    const ESPERA_ACUSE: u32 = 0x1;
    const PRIMER_TROZO: u32 = 0x8;
    const NUMERA: u32 = 0x10;
    let mut o = [0; ENVIO];
    let mut pon = |i: usize, d: &[u8]| o[i..i + d.len()].copy_from_slice(d);
    let octetos = t.len() + SUMA;
    pon(0, &(PRIMER_TROZO | NUMERA | if para_todos(t) { 0 } else { ESPERA_ACUSE }).to_le_bytes());
    pon(4, &t[..2]);
    // de qué tipo es, y por las dos antenas
    pon(8, &(normal(v[0]) as u16 | 0xc0).to_le_bytes());
    pon(10, &modo(v[0]).to_le_bytes());
    pon(12, &modo(v[1]).to_le_bytes());
    pon(18, &[codigo(v[0])]);
    pon(20, &[normal(v[1]) as u8, canal]);
    pon(38, &t[4..10]);
    pon(54, &anuncio(v[1], octetos));
    pon(60, &duracion(t, v[1]).to_le_bytes());
    pon(76, &resguardo.to_le_bytes());
    pon(112, &anuncio(v[0], octetos));
    o
}

/// Lo que pasó con una trama enviada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enviada {
    pub resguardo: u16,
    pub veces: u8,
    pub llego: bool,
}
/// Lo que dice la tarjeta al acabar con una trama. `None`: nada nuevo. `Some(None)`: un aviso que no cuenta.
pub fn enviada(v: u32) -> Option<Option<Enviada>> {
    if v & 1 == 0 {
        return None;
    }
    // a medias, o de un grupo de tramas, que aquí no se mandan
    Some((v & 0x60 == 0).then_some(Enviada { resguardo: (v >> 16) as u16, veces: (v >> 12 & 0xf) as u8, llego: v & 2 != 0 }))
}

/// Una trama que ha llegado bien.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recibida<'a> {
    pub trama: &'a [u8],
    pub canal: u8,
    /// En dBm.
    pub senal: i8,
    pub velocidad: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mala {
    Corta,
    /// No cuadra la suma del final, o la del anuncio.
    Suma,
}
/// Cuánto ocupa lo que ha llegado, contando lo de delante: está en los dos primeros bytes, y es 0 mientras no ha llegado.
pub fn ocupa(b: [u8; 2]) -> usize {
    match u16::from_le_bytes(b) {
        0 => 0,
        n => LLEGADA + n as usize,
    }
}
/// Lee lo que ha dejado la tarjeta en un hueco (los primeros [`ocupa`] bytes).
pub fn recibida(b: &[u8]) -> Result<Recibida<'_>, Mala> {
    const ANUNCIO: usize = 6;
    let n16 = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    if b.len() < LLEGADA + ANUNCIO {
        return Err(Mala::Corta);
    }
    let (radio, estado, canal) = (n16(4), n16(16), n16(22));
    if estado & 1 != 0 || radio & 0x300 != 0 {
        return Err(Mala::Suma);
    }
    let anuncio = LLEGADA + if estado & 4 != 0 { 2 } else { 0 };
    let fin = b.len() - SUMA;
    let trama = b.get(anuncio + ANUNCIO..fin).filter(|t| t.len() >= 10).ok_or(Mala::Corta)?;
    // cada antena dice lo que ha oído; la primera no siempre lo sabe, y entonces vale la tercera
    let [a, b_, c] = [b[6] as i8, b[7] as i8, b[8] as i8];
    let senal = if matches!(a, 16 | 32) { b_.max(c) } else { a.max(b_) };
    Ok(Recibida { trama, canal: (canal >> 3) as u8, senal, velocidad: de_codigo(b[anuncio], radio & 3 == 1) })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn velocidades() {
        assert_eq!(VELOCIDADES.map(codigo), [0x0a, 0x14, 0x37, 0x6e, 0xb, 0xf, 0xa, 0xe, 0x9, 0xd, 0x8, 0xc]);
        for v in VELOCIDADES {
            assert_eq!(de_codigo(codigo(v) | if normal(v) { 0x60 } else { 0 }, normal(v)), v);
        }
        assert_eq!([12, 24, 48, 108, 22].map(modo), [0x000a, 0x080a, 0x100a, 0x1a0a, 2]);
        // los de siempre: un acuse a 1 Mbit/s son 314 µs con su pausa, y a 24, 44
        assert_eq!([2u8, 11, 12, 36, 108].map(acuse), [314, 258, 60, 48, 44]);
        assert_eq!((tarda(108, 1496), tarda(2, 24)), (20 + 4 * 56 + 6, 192 + 224));
    }
    #[test]
    fn anuncios() {
        assert_eq!(anuncio(108, 1500), (0xcu32 | 1500 << 5).to_le_bytes());
        assert_eq!(anuncio(2, 28), [0x0a, 4, 224, 0]);
        assert_eq!(anuncio(11, 28), [0x37, 4, 41, 0]);
        // a 11 Mbit/s: 1023, 1024 y 1025 bytes
        assert_eq!([1023, 1024, 1025].map(|n| anuncio(22, n)), [[0x6e, 4, 744u16.to_le_bytes()[0], 2], [0x6e, 4, 745u16.to_le_bytes()[0], 2], [0x6e, 4, 746u16.to_le_bytes()[0], 2]]);
        for n in 14..1600 {
            // quien la recibe tiene que poder sacar cuántos bytes eran
            let a = anuncio(22, n);
            let us = u16::from_le_bytes([a[2], a[3]]) as usize;
            assert_eq!(us * 11 / 8 - (a[1] >> 7) as usize, n);
        }
    }
    #[test]
    fn lo_de_delante() {
        let mut t = [0u8; 60];
        t[0] = 0x08;
        t[1] = 0x41;
        t[4..10].copy_from_slice(&[2, 3, 4, 5, 6, 7]);
        let o = envio(&t, [108, 22], 11, 0x2005);
        assert_eq!((&o[..12], &o[12..14], &o[18..22]), (&[0x19, 0, 0, 0, 0x08, 0x41, 0, 0, 0xc1, 0, 0x0a, 0x1a][..], &[2, 0][..], &[0xc, 0, 0, 11][..]));
        assert_eq!((&o[38..44], &o[54..60], &o[60..62], &o[76..78]), (&t[4..10], &[0x6e, 4, 47, 0, 0, 0][..], &258u16.to_le_bytes()[..], &[5, 0x20][..]));
        assert_eq!(o[112..], [0x0c, 0x08, 0, 0, 0, 0]);
        t[4] = 0xff;
        let o = envio(&t, [2, 2], 1, 1);
        assert_eq!((o[0], o[8], o[20], &o[60..62], duracion(&t, 2)), (0x18, 0xc0, 0, &[0, 0][..], 0));
    }
    #[test]
    fn acabadas() {
        assert_eq!(enviada(0x1234_0000), None);
        assert_eq!(enviada(0x2005_2003), Some(Some(Enviada { resguardo: 0x2005, veces: 2, llego: true })));
        assert_eq!(enviada(0x2005_7001), Some(Some(Enviada { resguardo: 0x2005, veces: 7, llego: false })));
        assert_eq!(enviada(0x2005_1043), Some(None));
    }
    fn llega(relleno: bool, senales: [i8; 3], estado: u8) -> std::vec::Vec<u8> {
        let mut b = std::vec![0u8; LLEGADA];
        b[4] = 1;
        for k in 0..3 {
            b[6 + k] = senales[k] as u8;
        }
        b[16] = estado | if relleno { 4 } else { 0 };
        b[22..24].copy_from_slice(&(6u16 << 3 | 4).to_le_bytes());
        b.extend(std::iter::repeat_n(0xee, if relleno { 2 } else { 0 }));
        b.extend([0x2b, 0, 0, 0, 0, 0]);
        b.extend(1..=30u8);
        b.extend([9; 4]);
        let n = (b.len() - LLEGADA) as u16;
        b[..2].copy_from_slice(&n.to_le_bytes());
        b
    }
    #[test]
    fn llegan() {
        for relleno in [false, true] {
            let b = llega(relleno, [-50, -47, 0], 0);
            assert_eq!(ocupa([b[0], b[1]]), b.len());
            let r = recibida(&b).unwrap();
            assert_eq!((r.trama.len(), r.trama[0], r.trama[29], r.canal, r.senal, r.velocidad), (30, 1, 30, 6, -47, 12));
        }
        assert_eq!(recibida(&llega(false, [16, -60, -52], 0)).unwrap().senal, -52);
        assert_eq!(recibida(&llega(false, [-50; 3], 1)), Err(Mala::Suma));
        let b = llega(true, [-50; 3], 0);
        for n in 0..b.len() {
            let _ = recibida(&b[..n]);
        }
        assert_eq!((recibida(&b[..58]), ocupa([0, 0])), (Err(Mala::Corta), 0));
    }
}
