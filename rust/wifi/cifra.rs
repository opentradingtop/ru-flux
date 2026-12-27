//! Las cuentas del WPA2, escritas aquí: SHA-1 y HMAC, la clave de la red a partir de la contraseña (PBKDF2), la función que
//! reparte las claves (PRF de 802.11i), AES-128, desenvolver la clave de grupo (RFC 3394) y CCMP (AES-CCM, RFC 3610), que es
//! como van cifradas las tramas. Sin tablas copiadas: la caja de sustitución de AES se calcula al compilar.

// ---------- SHA-1 ----------

/// SHA-1 por partes.
#[derive(Clone)]
pub struct Sha1 { h: [u32; 5], largo: u64, buf: [u8; 64], n: usize }
impl Default for Sha1 {
    fn default() -> Self { Sha1::nuevo() }
}
impl Sha1 {
    pub const fn nuevo() -> Sha1 { Sha1 { h: [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0], largo: 0, buf: [0; 64], n: 0 } }
    fn bloque(h: &mut [u32; 5], b: &[u8; 64]) {
        let mut w = [0u32; 80];
        for (i, c) in b.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b2, mut c, mut d, mut e] = *h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => ((b2 & c) | (!b2 & d), 0x5A82_7999),
                1 => (b2 ^ c ^ d, 0x6ED9_EBA1),
                2 => ((b2 & c) | (b2 & d) | (c & d), 0x8F1B_BCDC),
                _ => (b2 ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b2.rotate_left(30);
            b2 = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b2, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    pub fn mete(&mut self, mut d: &[u8]) {
        self.largo += d.len() as u64;
        while !d.is_empty() {
            let k = (64 - self.n).min(d.len());
            self.buf[self.n..self.n + k].copy_from_slice(&d[..k]);
            self.n += k;
            d = &d[k..];
            if self.n == 64 {
                let b = self.buf;
                Sha1::bloque(&mut self.h, &b);
                self.n = 0;
            }
        }
    }
    pub fn acaba(mut self) -> [u8; 20] {
        let bits = self.largo * 8;
        self.mete(&[0x80]);
        while self.n != 56 {
            self.mete(&[0]);
        }
        self.mete(&bits.to_be_bytes());
        let mut o = [0u8; 20];
        for (c, v) in o.chunks_exact_mut(4).zip(self.h) {
            c.copy_from_slice(&v.to_be_bytes());
        }
        o
    }
}
pub fn sha1(d: &[u8]) -> [u8; 20] {
    let mut s = Sha1::nuevo();
    s.mete(d);
    s.acaba()
}

/// HMAC-SHA1 preparado para una clave: se reutiliza en PBKDF2, donde se calcula miles de veces.
#[derive(Clone)]
pub struct Hmac { dentro: Sha1, fuera: Sha1 }
impl Hmac {
    pub fn nuevo(clave: &[u8]) -> Hmac {
        let mut k = [0u8; 64];
        if clave.len() > 64 {
            k[..20].copy_from_slice(&sha1(clave));
        } else {
            k[..clave.len()].copy_from_slice(clave);
        }
        let (mut dentro, mut fuera) = (Sha1::nuevo(), Sha1::nuevo());
        dentro.mete(&k.map(|b| b ^ 0x36));
        fuera.mete(&k.map(|b| b ^ 0x5c));
        Hmac { dentro, fuera }
    }
    pub fn de(&self, partes: &[&[u8]]) -> [u8; 20] {
        let mut d = self.dentro.clone();
        for p in partes {
            d.mete(p);
        }
        let mut f = self.fuera.clone();
        f.mete(&d.acaba());
        f.acaba()
    }
}
pub fn hmac_sha1(clave: &[u8], partes: &[&[u8]]) -> [u8; 20] { Hmac::nuevo(clave).de(partes) }

/// La clave de la red (PMK) a partir de la contraseña y el nombre de la red: PBKDF2-HMAC-SHA1, 4096 vueltas, 32 bytes.
pub fn clave_de_red(contrasena: &[u8], red: &[u8]) -> [u8; 32] {
    let h = Hmac::nuevo(contrasena);
    let mut o = [0u8; 32];
    for (bloque, trozo) in o.chunks_mut(20).enumerate() {
        let mut u = h.de(&[red, &(bloque as u32 + 1).to_be_bytes()]);
        let mut t = u;
        for _ in 1..4096 {
            u = h.de(&[&u]);
            for (x, y) in t.iter_mut().zip(u) {
                *x ^= y;
            }
        }
        trozo.copy_from_slice(&t[..trozo.len()]);
    }
    o
}

/// PRF de 802.11i: HMAC-SHA1(clave, etiqueta 0 datos i) seguidos, hasta llenar `o`.
pub fn prf(clave: &[u8], etiqueta: &[u8], datos: &[u8], o: &mut [u8]) {
    let h = Hmac::nuevo(clave);
    for (i, trozo) in o.chunks_mut(20).enumerate() {
        let r = h.de(&[etiqueta, &[0], datos, &[i as u8]]);
        trozo.copy_from_slice(&r[..trozo.len()]);
    }
}

// ---------- AES-128 ----------

const fn por(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    while b != 0 {
        if b & 1 != 0 {
            p ^= a;
        }
        let alto = a & 0x80;
        a <<= 1;
        if alto != 0 {
            a ^= 0x1b;
        }
        b >>= 1;
    }
    p
}
/// La caja de sustitución: el inverso en GF(2^8) y la transformación afín de la norma.
const fn caja() -> [u8; 256] {
    let mut s = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let x = i as u8;
        let mut inv = 0u8;
        if x != 0 {
            let (mut r, mut b, mut e) = (1u8, x, 254u32);
            while e > 0 {
                if e & 1 != 0 {
                    r = por(r, b);
                }
                b = por(b, b);
                e >>= 1;
            }
            inv = r;
        }
        s[i] = inv ^ inv.rotate_left(1) ^ inv.rotate_left(2) ^ inv.rotate_left(3) ^ inv.rotate_left(4) ^ 0x63;
        i += 1;
    }
    s
}
const fn caja_inversa(s: &[u8; 256]) -> [u8; 256] {
    let mut v = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        v[s[i] as usize] = i as u8;
        i += 1;
    }
    v
}
const CAJA: [u8; 256] = caja();
const CAJA_INV: [u8; 256] = caja_inversa(&CAJA);

/// Una vuelta de un byte de la primera fila, con la caja y la mezcla de columnas ya hechas. Los de las otras filas son estos mismos,
/// girados. Así una vuelta entera son 16 miradas a la tabla: lo que cifra y descifra una tarjeta que no sabe hacerlo sola (la de los
/// Mac) pasa todo por aquí.
const VUELTA: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let s = CAJA[i];
        t[i] = u32::from_le_bytes([por(s, 2), s, s, por(s, 3)]);
        i += 1;
    }
    t
};

#[inline(always)]
fn columnas(b: &[u8; 16]) -> [u32; 4] { core::array::from_fn(|c| u32::from_le_bytes([b[4 * c], b[4 * c + 1], b[4 * c + 2], b[4 * c + 3]])) }
#[inline(always)]
fn bytes(s: [u32; 4]) -> [u8; 16] {
    let [a, b, c, d] = s.map(u32::to_le_bytes);
    [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], c[0], c[1], c[2], c[3], d[0], d[1], d[2], d[3]]
}
#[inline(always)]
fn xor(a: [u32; 4], b: [u32; 4]) -> [u32; 4] { [a[0] ^ b[0], a[1] ^ b[1], a[2] ^ b[2], a[3] ^ b[3]] }

/// AES-128 con sus 11 claves de vuelta ya calculadas, por columnas.
#[derive(Clone)]
pub struct Aes { k: [[u32; 4]; 11] }
impl Aes {
    pub fn nuevo(clave: &[u8; 16]) -> Aes {
        let mut w = [[0u8; 4]; 44];
        for (i, c) in clave.chunks_exact(4).enumerate() {
            w[i].copy_from_slice(c);
        }
        let mut rcon = 1u8;
        for i in 4..44 {
            let mut t = w[i - 1];
            if i % 4 == 0 {
                t = [CAJA[t[1] as usize] ^ rcon, CAJA[t[2] as usize], CAJA[t[3] as usize], CAJA[t[0] as usize]];
                rcon = por(rcon, 2);
            }
            for j in 0..4 {
                w[i][j] = w[i - 4][j] ^ t[j];
            }
        }
        Aes { k: core::array::from_fn(|r| core::array::from_fn(|c| u32::from_le_bytes(w[4 * r + c]))) }
    }
    fn suma_clave(&self, s: &mut [u8; 16], r: usize) {
        for (c, k) in s.chunks_exact_mut(4).zip(self.k[r]) {
            for (a, b) in c.iter_mut().zip(k.to_le_bytes()) {
                *a ^= b;
            }
        }
    }
    pub fn cifra(&self, b: &[u8; 16]) -> [u8; 16] { bytes(self.vueltas(columnas(b))) }
    #[inline(always)]
    fn vueltas(&self, b: [u32; 4]) -> [u32; 4] {
        let k = &self.k;
        let mut s = xor(b, k[0]);
        // de qué columna viene cada fila: las giradas
        let byte = |s: &[u32; 4], c: usize, f: usize| (s[(c + f) & 3] >> (8 * f) & 0xff) as usize;
        for kr in &k[1..10] {
            s = core::array::from_fn(|c| {
                VUELTA[byte(&s, c, 0)] ^ VUELTA[byte(&s, c, 1)].rotate_left(8) ^ VUELTA[byte(&s, c, 2)].rotate_left(16) ^ VUELTA[byte(&s, c, 3)].rotate_left(24) ^ kr[c]
            });
        }
        // la última no mezcla
        core::array::from_fn(|c| u32::from_le_bytes([CAJA[byte(&s, c, 0)], CAJA[byte(&s, c, 1)], CAJA[byte(&s, c, 2)], CAJA[byte(&s, c, 3)]]) ^ k[10][c])
    }
    pub fn descifra(&self, b: &[u8; 16]) -> [u8; 16] {
        let mut s = *b;
        self.suma_clave(&mut s, 10);
        for r in (0..10).rev() {
            let mut t = [0u8; 16];
            for c in 0..4 {
                for f in 0..4 {
                    t[f + 4 * c] = CAJA_INV[s[f + 4 * ((c + 4 - f) % 4)] as usize];
                }
            }
            self.suma_clave(&mut t, r);
            if r > 0 {
                for c in 0..4 {
                    let a = [t[4 * c], t[4 * c + 1], t[4 * c + 2], t[4 * c + 3]];
                    t[4 * c] = por(a[0], 14) ^ por(a[1], 11) ^ por(a[2], 13) ^ por(a[3], 9);
                    t[4 * c + 1] = por(a[0], 9) ^ por(a[1], 14) ^ por(a[2], 11) ^ por(a[3], 13);
                    t[4 * c + 2] = por(a[0], 13) ^ por(a[1], 9) ^ por(a[2], 14) ^ por(a[3], 11);
                    t[4 * c + 3] = por(a[0], 11) ^ por(a[1], 13) ^ por(a[2], 9) ^ por(a[3], 14);
                }
            }
            s = t;
        }
        s
    }
}

/// Desenvuelve (RFC 3394) lo que manda el punto de acceso cifrado con la KEK: `c` mide 8 más que `o`. Falso si no cuadra.
pub fn desenvuelve(kek: &[u8; 16], c: &[u8], o: &mut [u8]) -> bool {
    let n = o.len() / 8;
    if c.len() != o.len() + 8 || !o.len().is_multiple_of(8) || n < 2 {
        return false;
    }
    let aes = Aes::nuevo(kek);
    let mut a = [0u8; 8];
    a.copy_from_slice(&c[..8]);
    o.copy_from_slice(&c[8..]);
    for j in (0..6).rev() {
        for i in (1..=n).rev() {
            let t = (n * j + i) as u64;
            let mut b = [0u8; 16];
            for (k, x) in t.to_be_bytes().iter().enumerate() {
                b[k] = a[k] ^ x;
            }
            b[8..].copy_from_slice(&o[(i - 1) * 8..i * 8]);
            let r = aes.descifra(&b);
            a.copy_from_slice(&r[..8]);
            o[(i - 1) * 8..i * 8].copy_from_slice(&r[8..]);
        }
    }
    a == [0xA6; 8]
}
/// Lo contrario (lo usa el punto de acceso de las pruebas): `o` mide 8 más que `p`.
pub fn envuelve(kek: &[u8; 16], p: &[u8], o: &mut [u8]) {
    let n = p.len() / 8;
    let aes = Aes::nuevo(kek);
    let mut a = [0xA6u8; 8];
    o[8..].copy_from_slice(p);
    for j in 0..6 {
        for i in 1..=n {
            let mut b = [0u8; 16];
            b[..8].copy_from_slice(&a);
            b[8..].copy_from_slice(&o[i * 8..i * 8 + 8]);
            let r = aes.cifra(&b);
            let t = ((n * j + i) as u64).to_be_bytes();
            for k in 0..8 {
                a[k] = r[k] ^ t[k];
            }
            o[i * 8..i * 8 + 8].copy_from_slice(&r[8..]);
        }
    }
    o[..8].copy_from_slice(&a);
}

// ---------- CCM y CCMP ----------

/// AES-CCM con 8 bytes de comprobación y 2 de largo (los de CCMP). Cifra o descifra `m` en su sitio y da la comprobación
/// calculada sobre el texto claro.
fn ccm(aes: &Aes, nonce: &[u8; 13], aad: &[u8], m: &mut [u8], cifrando: bool) -> [u8; 8] {
    let bloque = |marca: u8, n: u16| {
        let mut b = [0u8; 16];
        b[0] = marca;
        b[1..14].copy_from_slice(nonce);
        b[14..].copy_from_slice(&n.to_be_bytes());
        columnas(&b)
    };
    // lo que se suma a cada trozo: solo cambia el número, que va en los dos últimos bytes
    let cero = bloque(1, 0);
    let contador = |i: u16| aes.vueltas([cero[0], cero[1], cero[2], cero[3] | (i.swap_bytes() as u32) << 16]);
    // la comprobación (CBC-MAC): primero lo que no se cifra
    let mut x = aes.vueltas(bloque(0x59, m.len() as u16));
    let mut b = [0u8; 16];
    let mut n = 2;
    b[..2].copy_from_slice(&(aad.len() as u16).to_be_bytes());
    for &v in aad {
        b[n] = v;
        n += 1;
        if n == 16 {
            x = aes.vueltas(xor(x, columnas(&b)));
            (b, n) = ([0; 16], 0);
        }
    }
    if n > 0 {
        x = aes.vueltas(xor(x, columnas(&b)));
    }
    // y los datos, cifrando y comprobando a la vez
    let mut i = 0;
    let (enteros, cola) = m.as_chunks_mut::<16>();
    for t in enteros {
        i += 1;
        let v = columnas(t);
        let w = xor(v, contador(i));
        x = aes.vueltas(xor(x, if cifrando { v } else { w }));
        *t = bytes(w);
    }
    if !cola.is_empty() {
        let s = bytes(contador(i + 1));
        let mut claro = [0u8; 16];
        for (k, t) in cola.iter_mut().enumerate() {
            let v = *t;
            *t ^= s[k];
            claro[k] = if cifrando { v } else { *t };
        }
        x = aes.vueltas(xor(x, columnas(&claro)));
    }
    let o = bytes(xor(x, contador(0)));
    core::array::from_fn(|k| o[k])
}

/// Largo de la cabecera 802.11 de una trama de datos (con dirección 4 y control de calidad si los lleva).
pub fn cabecera_datos(t: &[u8]) -> usize {
    let mut n = 24;
    if t.len() >= 2 && t[1] & 3 == 3 {
        n += 6;
    }
    if t.len() >= 1 && t[0] & 0x80 != 0 {
        n += 2; // datos con calidad de servicio
        if t.len() >= 2 && t[1] & 0x80 != 0 {
            n += 4; // control HT
        }
    }
    n
}
/// El número de paquete (PN) de la cabecera CCMP que sigue a la 802.11.
pub fn pn_de(ccmp: &[u8]) -> u64 {
    u64::from_le_bytes([ccmp[0], ccmp[1], ccmp[4], ccmp[5], ccmp[6], ccmp[7], 0, 0])
}
fn nonce_y_aad(t: &[u8], h: usize, pn: u64, aad: &mut [u8; 32]) -> ([u8; 13], usize) {
    let qos = t[0] & 0x80 != 0;
    let mut nonce = [0u8; 13];
    nonce[0] = if qos { t[h - 2 - if t[1] & 0x80 != 0 { 4 } else { 0 }] & 0x0f } else { 0 };
    nonce[1..7].copy_from_slice(&t[10..16]);
    nonce[7..13].copy_from_slice(&pn.to_be_bytes()[2..]);
    // control de trama con los bits que cambian al reenviar a cero, y "protegida" puesto
    aad[0] = t[0] & if t[0] & 0x0c == 0x08 { 0x8f } else { 0xff };
    aad[1] = (t[1] & !(0x08 | 0x10 | 0x20 | if qos { 0x80 } else { 0 })) | 0x40;
    aad[2..20].copy_from_slice(&t[4..22]);
    aad[20] = t[22] & 0x0f; // del número de secuencia solo queda el fragmento
    aad[21] = 0;
    let mut n = 22;
    if t[1] & 3 == 3 {
        aad[22..28].copy_from_slice(&t[24..30]);
        n = 28;
    }
    if qos {
        let q = h - 2 - if t[1] & 0x80 != 0 { 4 } else { 0 };
        aad[n] = t[q] & 0x0f;
        aad[n + 1] = 0;
        n += 2;
    }
    (nonce, n)
}
/// Descifra una trama CCMP en su sitio: cabecera 802.11, 8 de cabecera CCMP, datos y 8 de comprobación. Devuelve el número de
/// paquete si la comprobación cuadra; los datos claros quedan tras la cabecera CCMP.
pub fn ccmp_abre(tk: &[u8; 16], t: &mut [u8]) -> Option<u64> {
    let h = cabecera_datos(t);
    if t.len() < h + 16 || t[h + 3] & 0x20 == 0 {
        return None;
    }
    let pn = pn_de(&t[h..h + 8]);
    let mut aad = [0u8; 32];
    let (nonce, na) = nonce_y_aad(t, h, pn, &mut aad);
    let fin = t.len() - 8;
    let mut mic = [0u8; 8];
    mic.copy_from_slice(&t[fin..]);
    let calc = ccm(&Aes::nuevo(tk), &nonce, &aad[..na], &mut t[h + 8..fin], false);
    (calc == mic).then_some(pn)
}
/// Cifra una trama ya preparada (cabecera 802.11 con "protegida", 8 bytes para la cabecera CCMP, datos y 8 libres al final).
pub fn ccmp_cierra(tk: &[u8; 16], pn: u64, id: u8, t: &mut [u8]) {
    let h = cabecera_datos(t);
    let p = pn.to_le_bytes();
    t[h..h + 8].copy_from_slice(&[p[0], p[1], 0, 0x20 | id << 6, p[2], p[3], p[4], p[5]]);
    let mut aad = [0u8; 32];
    let (nonce, na) = nonce_y_aad(t, h, pn, &mut aad);
    let fin = t.len() - 8;
    let mic = ccm(&Aes::nuevo(tk), &nonce, &aad[..na], &mut t[h + 8..fin], true);
    t[fin..].copy_from_slice(&mic);
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn hex(s: &str) -> std::vec::Vec<u8> {
        let s: std::string::String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }
    #[test]
    fn sha1_y_hmac() {
        assert_eq!(sha1(b"abc").to_vec(), hex("a9993e364706816aba3e25717850c26c9cd0d89d"));
        assert_eq!(sha1(&[b'a'; 1000]).to_vec(), hex("291e9a6c66994949b57ba5e650361e98fc36b1ba"));
        assert_eq!(hmac_sha1(&[0x0b; 20], &[b"Hi There"]).to_vec(), hex("b617318655057264e28bc0b6fb378c8ef146be00"));
        assert_eq!(hmac_sha1(b"Jefe", &[b"what do ya want ", b"for nothing?"]).to_vec(), hex("effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"));
    }
    #[test]
    fn contrasena_a_clave() {
        // los ejemplos de la norma 802.11i (H.4)
        assert_eq!(clave_de_red(b"password", b"IEEE").to_vec(), hex("f42c6fc52df0ebef9ebb4b90b38a5f902e83fe1b135a70e23aed762e9710a12e"));
        assert_eq!(clave_de_red(b"ThisIsAPassword", b"ThisIsASSID").to_vec(), hex("0dc0d6eb90555ed6419756b9a15ec3e3209b63df707dd508d14581f8982721af"));
    }
    #[test]
    fn prf_de_la_norma() {
        let mut o = [0u8; 64];
        prf(&[0x0b; 20], b"prefix", b"Hi There", &mut o);
        assert_eq!(o.to_vec(), hex("bcd4c650b30b9684951829e0d75f9d54b862175ed9f00606e17d8da35402ffee75df78c3d31e0f889f012120c0862beb67753e7439ae242edb8373698356cf5a"));
    }
    #[test]
    fn aes() {
        assert_eq!(CAJA[0], 0x63);
        assert_eq!(CAJA[0x53], 0xed);
        assert_eq!(CAJA_INV[0x63], 0);
        let k: [u8; 16] = core::array::from_fn(|i| i as u8);
        let p: [u8; 16] = core::array::from_fn(|i| (i as u8) * 0x11);
        let a = Aes::nuevo(&k);
        let c = a.cifra(&p);
        assert_eq!(c.to_vec(), hex("69c4e0d86a7b0430d8cdb78070b4c55a"));
        assert_eq!(a.descifra(&c), p);
    }
    #[test]
    fn envolver_claves() {
        let k: [u8; 16] = core::array::from_fn(|i| i as u8);
        let p = hex("00112233445566778899AABBCCDDEEFF");
        let mut c = [0u8; 24];
        envuelve(&k, &p, &mut c);
        assert_eq!(c.to_vec(), hex("1FA68B0A8112B447 AEF34BD8FB5A7B82 9D3E862371D2CFE5"));
        let mut o = [0u8; 16];
        assert!(desenvuelve(&k, &c, &mut o));
        assert_eq!(o.to_vec(), p);
        c[3] ^= 1;
        assert!(!desenvuelve(&k, &c, &mut o));
    }
    #[test]
    fn ccm_rfc3610() {
        // RFC 3610, paquete 1
        let k: [u8; 16] = core::array::from_fn(|i| 0xC0 + i as u8);
        let nonce: [u8; 13] = hex("00000003020100A0A1A2A3A4A5").try_into().unwrap();
        let aad = hex("0001020304050607");
        let mut m = hex("08090A0B0C0D0E0F101112131415161718191A1B1C1D1E");
        let mic = ccm(&Aes::nuevo(&k), &nonce, &aad, &mut m, true);
        assert_eq!(m, hex("588C979A61C663D2F066D0C2C0F989806D5F6B61DAC384"));
        assert_eq!(mic.to_vec(), hex("17E8D12CFDF926E0"));
    }
    #[test]
    fn rapidez() {
        let tk = [9u8; 16];
        let mut t = std::vec![0u8; 24 + 8 + 1500 + 8];
        t[0] = 0x08;
        t[1] = 0x41;
        let n = 2000;
        let i = std::time::Instant::now();
        for pn in 1..=n {
            ccmp_cierra(&tk, pn, 0, &mut t);
        }
        let us = i.elapsed().as_micros() as u64 / n;
        std::println!("CCMP: {us} µs por trama de 1500 bytes");
        assert!(us < 400);
    }
    #[test]
    fn ccmp_de_la_norma() {
        // 802.11, anexo de ejemplos de CCMP
        let tk: [u8; 16] = hex("c97c1f67ce371185514a8a19f2bdd52f").try_into().unwrap();
        let cab = hex("08 48 c3 2c 0f d2 e1 28 a5 7c 50 30 f1 84 44 08 ab ae a5 b8 fc ba 80 33");
        let claro = hex("f8 ba 1a 55 d0 2f 85 ae 96 7b b6 2f b6 cd a8 eb 7e 78 a0 50");
        let mut t = cab.clone();
        t.extend_from_slice(&[0; 8]);
        t.extend_from_slice(&claro);
        t.extend_from_slice(&[0; 8]);
        ccmp_cierra(&tk, 0xB503_9776_E70C, 0, &mut t);
        assert_eq!(t[24..32].to_vec(), hex("0c e7 00 20 76 97 03 b5"));
        assert_eq!(t[32..52].to_vec(), hex("f3 d0 a2 fe 9a 3d bf 23 42 a6 43 e4 32 46 e8 0c 3c 04 d0 19"));
        assert_eq!(t[52..].to_vec(), hex("78 45 ce 0b 16 f9 76 23"));
        assert_eq!(ccmp_abre(&tk, &mut t), Some(0xB503_9776_E70C));
        assert_eq!(t[32..52].to_vec(), claro);
        t[40] ^= 1;
        assert_eq!(ccmp_abre(&tk, &mut t), None);
    }
}
