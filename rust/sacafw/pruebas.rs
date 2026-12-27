use super::*;
use std::io::Write;
use std::process::{Command, Stdio};
/// Un azar que siempre es el mismo.
struct Azar(u64);
impl Azar {
    fn n(&mut self, hasta: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % hasta as u64) as usize
    }
}
/// El `bzip2` del equipo, que es de donde sale el archivo de verdad.
fn bzip2(d: &[u8], nivel: &str) -> Vec<u8> {
    let mut p = Command::new("bzip2").args(["-c", nivel]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut e, d) = (p.stdin.take().unwrap(), d.to_vec());
    let h = std::thread::spawn(move || e.write_all(&d).unwrap());
    let o = p.wait_with_output().unwrap().stdout;
    h.join().unwrap();
    o
}
fn abre(b: &[u8]) -> Res<Vec<u8>> {
    let mut o = Vec::new();
    bz2::abre(b, |d, _| { o.extend_from_slice(d); Ok(true) }).map(|_| o)
}
fn datos(a: &mut Azar, n: usize) -> Vec<u8> {
    let (tipo, mut o) = (a.n(5), Vec::new());
    while o.len() < n {
        match tipo {
            0 => o.push(a.n(256) as u8),
            1 => { let (c, k) = (a.n(4) as u8, 1 + a.n(700)); o.extend(core::iter::repeat_n(c, k)) }
            2 => o.extend(b"una frase que se repite, "[..1 + a.n(25)].iter()),
            3 => o.push(65),
            _ => { let (c, k) = (a.n(256) as u8, 3 + a.n(4)); o.extend(core::iter::repeat_n(c, k)) }
        }
    }
    o.truncate(n);
    o
}
#[test]
fn igual_que_bzip2() {
    let mut a = Azar(7);
    for k in 0..60 {
        let n = [0, 1, 4, 5, 259, 260, 99_999, 100_000, 100_001, 1 + a.n(400_000)][k % 10];
        let d = datos(&mut a, n);
        for nivel in ["-1", "-9"] {
            assert!(abre(&bzip2(&d, nivel)) == Ok(d.clone()), "{k}: {n} bytes, {nivel}");
        }
    }
}
#[test]
fn estropeado() {
    let mut a = Azar(11);
    for k in 0..400 {
        let n = 1 + a.n(20_000);
        let d = datos(&mut a, n);
        let mut b = bzip2(&d, "-1");
        let i = a.n(b.len());
        if k % 4 == 0 { b.truncate(i) } else { b[i] ^= 1 << a.n(8) }
        // o se nota, o lo cambiado eran los bits que sobran al final
        if let Ok(x) = abre(&b) {
            assert!(x == d, "{k}");
        }
    }
    assert!(abre(b"BZh9") == Err(Error::Formato) && abre(b"BZh0aaaaaaaaaaaaaaa") == Err(Error::Formato) && abre(b"") == Err(Error::Formato));
}
/// Un `.tar` con estos archivos.
fn tar(l: &[(&str, &[u8])]) -> Vec<u8> {
    let mut o = Vec::new();
    for (n, d) in l {
        let mut c = [0u8; 512];
        c[..n.len()].copy_from_slice(n.as_bytes());
        c[124..135].copy_from_slice(format!("{:011o}", d.len()).as_bytes());
        c[148..156].fill(b' ');
        c[156] = b'0';
        let s: u32 = c.iter().map(|x| *x as u32).sum();
        c[148..155].copy_from_slice(format!("{s:06o}\0").as_bytes());
        o.extend(c);
        o.extend(*d);
        o.resize(o.len().next_multiple_of(512), 0);
    }
    o.resize(o.len() + 1024, 0);
    o
}
/// Un archivo objeto con estos símbolos.
fn elf(l: &[(&[u8], Vec<u8>)]) -> Vec<u8> {
    let (mut dat, mut letras, mut tabla) = (vec![9u8; 5], vec![0u8], vec![0u8; 16]);
    for (n, d) in l {
        for v in [letras.len() as u32, dat.len() as u32, d.len() as u32] { tabla.extend(v.to_le_bytes()) }
        tabla.extend([1, 0, 1, 0]);
        letras.extend(*n);
        letras.push(0);
        dat.extend(d);
    }
    let mut b = vec![0u8; 52];
    b[..6].copy_from_slice(b"\x7fELF\x01\x01");
    let mut sec = vec![[0u32; 10]];
    for (tipo, con, d) in [(1, 0, dat), (3, 0, letras), (2, 2, tabla)] {
        sec.push([0, tipo, 0, 0, b.len() as u32, d.len() as u32, con, 0, 0, 0]);
        b.extend(d);
    }
    let n = b.len() as u32;
    b[32..36].copy_from_slice(&n.to_le_bytes());
    b[46..50].copy_from_slice(&[40, 0, 4, 0]);
    b.extend(sec.iter().flatten().flat_map(|v| v.to_le_bytes()));
    b
}
/// Lo contrario de `forma`: como iría en el controlador.
fn al_reves(f: &[Vec<u8>; 3]) -> [Vec<u8>; 3] {
    let v = |t: &[u8]| {
        let (mut o, mut k) = (Vec::new(), 8);
        while k < t.len() {
            let r = u16::from_be_bytes([t[k], t[k + 1]]);
            let l = r & 0x8000 != 0;
            o.extend((r & 0x7fff).to_le_bytes());
            o.extend(if l { [4, 0, t[k + 5], t[k + 4], t[k + 3], t[k + 2]] } else { [2, 0, t[k + 3], t[k + 2], 0, 0] });
            k += if l { 6 } else { 4 };
        }
        o.extend([0xff, 0xff, 0, 0, 0, 0, 0, 0]);
        o
    };
    [f[0][8..].chunks(4).flat_map(|w| [w[3], w[2], w[1], w[0]]).collect(), v(&f[1]), v(&f[2])]
}
fn controlador(t: &[Vec<u8>; 3]) -> Vec<u8> { elf(&[(b"otra", vec![1, 2, 3]), (TROZOS[0], t[0].clone()), (b"d11ucode16_mimosz", vec![4; 4]), (TROZOS[2], t[2].clone()), (TROZOS[1], t[1].clone())]) }
#[test]
fn formas() {
    let t = [vec![1, 2, 3, 4, 5, 6, 7, 8], vec![0x60, 1, 4, 0, 0x78, 0x56, 0x34, 0x12, 0x92, 4, 2, 0, 0xcd, 0xab, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0], vec![0x88, 6, 2, 0, 9, 0, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 7]];
    let b = controlador(&t);
    let [i, v, w] = objeto(&b).unwrap();
    assert!(i == t[0] && v == t[1] && w == t[2]);
    let f = [instrucciones(i).unwrap(), valores(v).unwrap(), valores(w).unwrap()];
    assert_eq!(f[0], [b'u', 1, 0, 0, 0, 0, 0, 8, 4, 3, 2, 1, 8, 7, 6, 5]);
    assert_eq!(f[1], [b'i', 1, 0, 0, 0, 0, 0, 2, 0x81, 0x60, 0x12, 0x34, 0x56, 0x78, 0x04, 0x92, 0xab, 0xcd]);
    assert_eq!(al_reves(&f)[..2], t[..2]);
    // bien hecho, pero no es el que se conoce; sin uno de los trozos; y cosas que no son
    assert_eq!(saca(&b, |_| true).err(), Some(Error::Otro));
    assert_eq!(saca(&elf(&[(TROZOS[0], t[0].clone())]), |_| true).err(), Some(Error::Falta));
    let z = bzip2(&tar(&[("a/leeme", b"hola"), ("a/linux/wl_apsta.o", &b)]), "-9");
    assert_eq!(saca(&z, |_| true).err(), Some(Error::Otro));
    assert_eq!(saca(&z, |_| false).err(), Some(Error::Parado));
    assert_eq!(saca(&bzip2(&tar(&[("a/leeme", b"hola")]), "-9"), |_| true).err(), Some(Error::Falta));
    assert_eq!(saca(&bzip2(&[7; 5000], "-9"), |_| true).err(), Some(Error::Formato));
    assert!(saca(b"", |_| true).is_err() && saca(b"BZh9", |_| true).is_err() && instrucciones(&[1, 2, 3]).is_err() && valores(&t[1][..16]).is_err());
    // con lo de dentro cambiado al azar, ningún pánico
    let mut a = Azar(3);
    for _ in 0..20_000 {
        let mut m = b.clone();
        for _ in 0..1 + a.n(3) { let i = a.n(m.len()); m[i] = a.n(256) as u8 }
        m.truncate(m.len() - a.n(3));
        let _ = del_objeto(&m);
    }
}
/// Con el programa de verdad, si está (`RU_FIRMWARE_BROADCOM`): se mete en un controlador de mentira y tiene que salir igual.
#[test]
fn los_de_verdad() {
    let Ok(d) = std::env::var("RU_FIRMWARE_BROADCOM") else { return };
    let f = programa::JUEGOS[0].archivos.iter().map(|a| std::fs::read(std::path::Path::new(&d).join(a.0)).unwrap()).collect::<Vec<_>>().try_into().unwrap();
    let b = controlador(&al_reves(&f));
    let mut a = Azar(5);
    let otro = datos(&mut a, 3_000_000);
    let z = bzip2(&tar(&[("broadcom-wl-5.100.138/linux/", b""), ("broadcom-wl-5.100.138/linux/wl.o", &otro), ("broadcom-wl-5.100.138/linux/wl_apsta.o", &b), ("broadcom-wl-5.100.138/x", &otro)]), "-9");
    let mut va = 0;
    assert!(saca(&z, |p| { assert!(p >= va && p <= 1000); va = p; true }).unwrap() == f && saca(&b, |_| true).unwrap() == f);
    // con un solo bit cambiado, no
    let mut m = b.clone();
    m[5000] ^= 1;
    assert_eq!(del_objeto(&m).err(), Some(Error::Otro));
    if let Ok(p) = std::env::var("RU_CONTROLADOR") { std::fs::write(p, z).unwrap() } // para probar el programa en QEMU
}
