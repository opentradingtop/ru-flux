//! Los teclados, ratones y mandos USB en Rust dan los mismos sucesos que los de C: con descriptores de aparatos corrientes y con
//! cientos de miles inventados. Quedan fuera las teclas de sonido (página 0x0C), que el C no entiende.
use ru_usb::hid::*;
#[link(name = "usb_c", kind = "static")]
unsafe extern "C" {
    fn c_nuevo(basico: i32, d: *const u8, n: i32);
    safe fn c_clase() -> i32;
    fn c_informe(r: *const u8, n: i32, o: *mut i32) -> i32;
}
struct Azar(u64);
impl Azar {
    fn n(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 >> 11 }
    fn de(&mut self, k: u64) -> u64 { self.n() % k }
    fn uno<T: Copy>(&mut self, v: &[T]) -> T { v[self.de(v.len() as u64) as usize] }
}
/// Compara los informes `rs` uno detrás de otro con el mismo aparato.
fn compara(basico: bool, d: &[u8], rs: &[Vec<u8>], cuenta: &mut [usize; 5]) {
    let mut h = Hid::nuevo(basico);
    h.describe(d);
    // SEGURIDAD: las longitudes son las de los trozos.
    unsafe { c_nuevo(basico as i32, d.as_ptr(), d.len() as i32) };
    assert_eq!(h.clase() as i32, [0, 1, 2, 3][c_clase() as usize], "clase de {d:x?}");
    // un 1 en la tercera casilla es "demasiadas teclas": el C pierde ahí los cambios de Mayús y Ctrl, y en Rust está corregido
    for r in rs.iter().filter(|r| !basico || r[2] != 1) {
        let mut o = vec![0i32; 4200];
        // SEGURIDAD: escribe como mucho 600 sucesos de siete enteros.
        let n = unsafe { c_informe(r.as_ptr(), r.len() as i32, o.as_mut_ptr()) } as usize;
        o.truncate(n * 7);
        let mut v = vec![];
        h.informe(r, |s| v.extend(match s {
            Suceso::Tecla { tecla, baja } => [1, tecla as i32, baja as i32, 0, 0, 0, 0],
            Suceso::Raton { dx, dy, botones, rueda } => [2, dx, dy, botones, rueda, 0, 0],
            Suceso::Sitio { x, y, mx, my, botones, rueda } => [3, x, y, mx, my, botones, rueda],
            Suceso::Mando { botones, dx, dy } => [4, botones as i32, dx, dy, 0, 0, 0],
        }));
        assert_eq!(o, v, "informe {r:x?} de {d:x?}");
        v.chunks(7).for_each(|s| cuenta[s[0] as usize] += 1);
    }
}
#[test]
fn igual_que_en_c() {
    let mut cuenta = [0; 5];
    let mut a = Azar(0x9E37_79B9_7F4A_7C15);
    let raton = [0x05, 1, 9, 2, 0xA1, 1, 9, 1, 0xA1, 0, 5, 9, 0x19, 1, 0x29, 3, 0x15, 0, 0x25, 1, 0x95, 3, 0x75, 1, 0x81, 2, 0x95, 1, 0x75, 5, 0x81, 1, 5, 1, 9, 0x30, 9, 0x31, 9, 0x38, 0x15, 0x81, 0x25, 0x7F, 0x75, 8, 0x95, 3, 0x81, 6, 0xC0, 0xC0];
    let tableta = [0x05, 1, 9, 2, 0xA1, 1, 9, 1, 0xA1, 0, 5, 9, 0x19, 1, 0x29, 3, 0x15, 0, 0x25, 1, 0x95, 3, 0x75, 1, 0x81, 2, 0x95, 1, 0x75, 5, 0x81, 1, 5, 1, 9, 0x30, 9, 0x31, 0x15, 0, 0x26, 0xFF, 0x7F, 0x35, 0, 0x46, 0xFF, 0x7F, 0x75, 16, 0x95, 2, 0x81, 2, 5, 1, 9, 0x38, 0x15, 0x81, 0x25, 0x7F, 0x75, 8, 0x95, 1, 0x81, 6, 0xC0, 0xC0];
    let teclado = [0x05, 1, 9, 6, 0xA1, 1, 5, 7, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0, 0x25, 1, 0x75, 1, 0x95, 8, 0x81, 2, 0x95, 1, 0x75, 8, 0x81, 1, 0x95, 6, 0x75, 8, 0x15, 0, 0x25, 0xFF, 5, 7, 0x19, 0, 0x29, 0xFF, 0x81, 0, 0xC0];
    let mando = [0x05, 1, 9, 4, 0xA1, 1, 0xA1, 2, 0x75, 8, 0x95, 5, 0x15, 0, 0x26, 0xFF, 0, 0x35, 0, 0x46, 0xFF, 0, 9, 0x30, 9, 0x30, 9, 0x30, 9, 0x30, 9, 0x31, 0x81, 2, 0x75, 4, 0x95, 1, 0x25, 7, 0x46, 0x3B, 1, 0x65, 0x14, 9, 0, 0x81, 0x42, 0x65, 0, 0x75, 1, 0x95, 10, 0x25, 1, 0x45, 1, 5, 9, 0x19, 1, 0x29, 10, 0x81, 2, 0xC0, 0xC0];
    for d in [&raton[..], &tableta, &teclado, &mando] {
        for _ in 0..3000 {
            let rs: Vec<_> = (0..8).map(|_| (0..8).map(|_| if a.de(3) == 0 { 0 } else { a.n() as u8 }).collect()).collect();
            compara(false, d, &rs, &mut cuenta);
            compara(true, d, &rs, &mut cuenta);
        }
    }
    cuenta = [0; 5];
    // inventados, con las piezas que usan los de verdad
    for _ in 0..300_000 {
        let mut d = vec![];
        for _ in 0..a.de(5) + 1 {
            let usos = [0x30u8, 0x31, 0x38, 0x39, 0x32, 1, 2, 0xE0, 4];
            d.extend([5, a.uno(&[1u8, 1, 7, 9, 8]), 9, a.uno(&[2u8, 4, 5, 6, 0x80]), 0xA1, 1]);
            if a.de(3) == 0 { d.extend([0x85, a.de(4) as u8 + 1]) }
            for _ in 0..a.de(5) + 1 {
                d.extend([5, a.uno(&[1u8, 1, 1, 7, 7, 9])]);
                match a.de(3) {
                    0 => d.extend([0x19, a.uno(&[0u8, 1, 4, 0xE0]), 0x29, a.uno(&[3u8, 8, 0x65, 0xE7])]),
                    _ => (0..a.de(4)).for_each(|_| d.extend([9, a.uno(&usos)])),
                }
                d.extend([0x15, a.uno(&[0u8, 0, 1, 0x81, 0x80]), 0x75, a.uno(&[1u8, 1, 4, 8, 8, 10, 12, 16])]);
                if a.de(2) == 0 { d.extend([0x25, a.uno(&[1u8, 7, 0x7F, 0xFF])]) } else { d.extend([0x26, a.n() as u8, a.uno(&[0u8, 1, 0x7F, 0xFF])]) }
                d.extend([0x95, a.de(9) as u8, 0x81, a.uno(&[0u8, 1, 2, 2, 2, 6, 6, 3])]);
            }
            if a.de(4) != 0 { d.push(0xC0) }
        }
        let rs: Vec<_> = (0..4).map(|_| (0..64).map(|i| if i == 0 && a.de(2) == 0 { a.de(5) as u8 } else if a.de(3) == 0 { 0 } else { a.n() as u8 }).collect()).collect();
        compara(false, &d, &rs, &mut cuenta);
    }
    assert!(cuenta[1..].iter().all(|n| *n > 5000), "la prueba no está probando casi nada: {cuenta:?}");
}
