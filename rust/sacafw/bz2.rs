//! Descomprimir bzip2. Cada bloque lleva su suma y se comprueba; lo que no cuadra es un error, nunca un pánico.
use crate::{Error, Res};
use alloc::vec;
use alloc::vec::Vec;

struct Bits<'a> { b: &'a [u8], pos: usize, junto: u64, n: u32 }
impl Bits<'_> {
    fn llena(&mut self) {
        while self.n <= 56 && self.pos < self.b.len() {
            self.junto |= (self.b[self.pos] as u64) << (56 - self.n);
            self.pos += 1;
            self.n += 8;
        }
    }
    fn coge(&mut self, cuantos: u32) -> Res<u32> {
        if self.n < cuantos {
            self.llena();
            if self.n < cuantos {
                return Err(Error::Formato);
            }
        }
        let v = (self.junto >> 32 >> (32 - cuantos)) as u32;
        self.junto <<= cuantos;
        self.n -= cuantos;
        Ok(v)
    }
}
/// Los códigos de un grupo: hasta qué valor llegan los de cada largo, dónde empiezan los suyos, y los símbolos en orden.
struct Codigos { tope: [u32; 21], desde: [u32; 21], simbolos: Vec<u16> }
impl Codigos {
    fn nuevos(largos: &[u8]) -> Codigos {
        let mut c = Codigos { tope: [0; 21], desde: [0; 21], simbolos: Vec::with_capacity(largos.len()) };
        let mut codigo = 0u32;
        for l in 1..=20u8 {
            codigo <<= 1;
            c.desde[l as usize] = codigo.wrapping_sub(c.simbolos.len() as u32);
            c.simbolos.extend((0..largos.len() as u16).filter(|&s| largos[s as usize] == l));
            codigo = c.desde[l as usize].wrapping_add(c.simbolos.len() as u32);
            c.tope[l as usize] = codigo;
        }
        c
    }
    fn lee(&self, b: &mut Bits) -> Res<u16> {
        let mut v = 0;
        for l in 1..=20 {
            v = v << 1 | b.coge(1)?;
            if v < self.tope[l] {
                return self.simbolos.get(v.wrapping_sub(self.desde[l]) as usize).copied().ok_or(Error::Formato);
            }
        }
        Err(Error::Formato)
    }
}
const fn tabla() -> [u32; 256] {
    let (mut t, mut i) = ([0u32; 256], 0);
    while i < 256 {
        let (mut c, mut k) = ((i as u32) << 24, 0);
        while k < 8 {
            c = if c & 1 << 31 != 0 { c << 1 ^ 0x04c1_1db7 } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}
const SUMA: [u32; 256] = tabla();

/// Un bloque, hasta antes de darle la vuelta: la última letra de cada fila, y cuál es la fila del texto.
fn bloque(b: &mut Bits, cabe: usize, v: &mut Vec<u32>) -> Res<usize> {
    v.clear();
    if b.coge(1)? != 0 {
        return Err(Error::Formato); // «al azar»: solo lo hacían las primeras versiones, hace treinta años
    }
    let fila = b.coge(24)? as usize;
    let grupos = b.coge(16)?;
    let mut letras = Vec::with_capacity(256);
    for g in (0..16).filter(|g| grupos >> (15 - g) & 1 != 0) {
        let m = b.coge(16)?;
        letras.extend((0..16).filter(|k| m >> (15 - k) & 1 != 0).map(|k| (g * 16 + k) as u8));
    }
    let (tablas, cuantos) = (b.coge(3)? as usize, b.coge(15)? as usize);
    if letras.is_empty() || !(2..=6).contains(&tablas) || cuantos == 0 {
        return Err(Error::Formato);
    }
    let mut orden: [u8; 6] = [0, 1, 2, 3, 4, 5];
    let mut elige = Vec::with_capacity(cuantos);
    for _ in 0..cuantos {
        let mut k = 0;
        while b.coge(1)? != 0 {
            k += 1;
            if k >= tablas {
                return Err(Error::Formato);
            }
        }
        orden[..=k].rotate_right(1);
        elige.push(orden[0]);
    }
    let fin = letras.len() as u16 + 1;
    let mut codigos = Vec::with_capacity(tablas);
    for _ in 0..tablas {
        let (mut l, mut largos) = (b.coge(5)?, Vec::with_capacity(258));
        for _ in 0..=fin {
            loop {
                if !(1..=20).contains(&l) {
                    return Err(Error::Formato);
                }
                if b.coge(1)? == 0 {
                    break;
                }
                l = if b.coge(1)? == 0 { l + 1 } else { l - 1 };
            }
            largos.push(l as u8);
        }
        codigos.push(Codigos::nuevos(&largos));
    }
    let (mut veces, mut peso) = (0usize, 1usize);
    for g in elige {
        let c = &codigos[g as usize];
        for _ in 0..50 {
            let s = c.lee(b)?;
            if s <= 1 {
                // cuántas veces se repite la de delante, en base 2 con las cifras 1 y 2
                veces += peso << s;
                peso <<= 1;
                if veces > cabe {
                    return Err(Error::Formato);
                }
                continue;
            }
            if veces > 0 {
                if v.len() + veces > cabe {
                    return Err(Error::Formato);
                }
                v.extend(core::iter::repeat_n(letras[0] as u32, veces));
                (veces, peso) = (0, 1);
            }
            if s == fin {
                return if fila < v.len() { Ok(fila) } else { Err(Error::Formato) };
            }
            let k = s as usize - 1;
            if k >= letras.len() || v.len() >= cabe {
                return Err(Error::Formato);
            }
            letras[..=k].rotate_right(1);
            v.push(letras[0] as u32);
        }
    }
    Err(Error::Formato)
}

/// `da` recibe cada trozo y por qué byte de `b` se va; si contesta `false`, no hace falta más.
pub fn abre(b: &[u8], mut da: impl FnMut(&[u8], usize) -> Res<bool>) -> Res<()> {
    let nivel = match b.get(..4) {
        Some([b'B', b'Z', b'h', n @ b'1'..=b'9']) => (n - b'0') as usize,
        _ => return Err(Error::Formato),
    };
    let cabe = nivel * 100_000;
    let mut e = Bits { b, pos: 4, junto: 0, n: 0 };
    let (mut v, mut sale, mut total): (Vec<u32>, Vec<u8>, u32) = (Vec::with_capacity(cabe), Vec::with_capacity(cabe + cabe / 8), 0);
    loop {
        let marca = (e.coge(24)?, e.coge(24)?);
        let suma = e.coge(32)?;
        match marca {
            (0x314159, 0x265359) => {}
            (0x177245, 0x385090) => return if suma == total { Ok(()) } else { Err(Error::Formato) },
            _ => return Err(Error::Formato),
        }
        let fila = bloque(&mut e, cabe, &mut v)?;
        // darle la vuelta: en los 24 bits de arriba de cada casilla, cuál va detrás
        let mut cuenta = vec![0u32; 257];
        v.iter().for_each(|x| cuenta[(x & 255) as usize + 1] += 1);
        (1..257).for_each(|i| cuenta[i] += cuenta[i - 1]);
        for i in 0..v.len() {
            let c = &mut cuenta[(v[i] & 255) as usize];
            v[*c as usize] |= (i as u32) << 8;
            *c += 1;
        }
        // y las repeticiones: tras cuatro iguales va cuántas más hay
        let (mut p, mut antes, mut iguales, mut crc) = (v[fila] >> 8, 256u32, 0, !0u32);
        sale.clear();
        for _ in 0..v.len() {
            let x = v[p as usize];
            p = x >> 8;
            let l = x & 255;
            if iguales == 4 {
                sale.extend(core::iter::repeat_n(antes as u8, l as usize));
                (iguales, antes) = (0, 256);
                continue;
            }
            iguales = if l == antes { iguales + 1 } else { 1 };
            antes = l;
            sale.push(l as u8);
        }
        for x in &sale {
            crc = crc << 8 ^ SUMA[(crc >> 24) as usize ^ *x as usize];
        }
        if !crc != suma {
            return Err(Error::Formato);
        }
        total = total.rotate_left(1) ^ suma;
        if !da(&sale, e.pos)? {
            return Ok(());
        }
    }
}
