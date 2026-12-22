//! Piezas puras que usan el núcleo y los programas de Ru Flux. Sin `unsafe` y con pruebas en el Mac (`make rust-probar`).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
pub mod bus;

use core::ffi::CStr;
use core::fmt::{self, Write};

/// Texto de tamaño fijo terminado en cero, para escribir con `write!` sin pedir memoria.
/// Si no cabe, se corta por el último carácter completo: nunca se sale del sitio.
pub struct Cadena<const N: usize> {
    b: [u8; N],
    n: usize,
}

impl<const N: usize> Cadena<N> {
    pub const fn nueva() -> Self {
        Cadena { b: [0; N], n: 0 }
    }
    pub fn texto(&self) -> &str {
        core::str::from_utf8(&self.b[..self.n]).unwrap_or("")
    }
    /// Todo el sitio, con ceros detrás del texto.
    pub fn relleno(&self) -> [u8; N] { self.b }
    /// El mismo texto para las funciones en C. Un cero intercalado lo corta, igual que en C.
    pub fn c(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.b).unwrap_or(c"")
    }
}

impl<const N: usize> Write for Cadena<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let libre = N.saturating_sub(self.n + 1);
        let mut k = s.len().min(libre);
        while !s.is_char_boundary(k) {
            k -= 1;
        }
        self.b[self.n..self.n + k].copy_from_slice(&s.as_bytes()[..k]);
        self.n += k;
        if k == s.len() { Ok(()) } else { Err(fmt::Error) }
    }
}

/// Cantidad de memoria o de disco en la unidad que se lee mejor: 812 KB, 41,3 MB, 1,52 GB, 15,9 GB.
/// Siempre tres cifras como mucho; `coma` pone la coma decimal (español) en vez del punto (inglés).
pub struct Tamano {
    pub bytes: u64,
    pub coma: bool,
}

impl fmt::Display for Tamano {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const U: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
        let (mut u, mut div) = (0, 1u128 << 10);
        // se cambia de unidad al llegar a 1000 (y no a 1024) para no enseñar nunca cuatro cifras
        while u + 1 < U.len() && (self.bytes as u128 + div / 2) / div >= 1000 {
            u += 1;
            div <<= 10;
        }
        let sep = if self.coma { ',' } else { '.' };
        let cent = (self.bytes as u128 * 100 + div / 2) / div;
        let dec = (self.bytes as u128 * 10 + div / 2) / div;
        if u == 0 || dec >= 1000 {
            write!(f, "{} {}", (self.bytes as u128 + div / 2) / div, U[u])
        } else if cent >= 1000 || u == 1 {
            write!(f, "{}{}{} {}", dec / 10, sep, dec % 10, U[u])
        } else {
            write!(f, "{}{}{:02} {}", cent / 100, sep, cent % 100, U[u])
        }
    }
}

/// Tanto por ciento con un decimal. Con `total` 0 es 0, y nunca pasa de 100.
pub struct Porcentaje {
    pub parte: u64,
    pub total: u64,
    pub coma: bool,
}

impl fmt::Display for Porcentaje {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let t = self.total.max(1) as u128;
        let d = ((self.parte as u128 * 1000 + t / 2) / t).min(1000);
        write!(f, "{}{}{} %", d / 10, if self.coma { ',' } else { '.' }, d % 10)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn t(bytes: u64) -> String {
        Tamano { bytes, coma: true }.to_string()
    }
    #[test]
    fn unidades() {
        assert_eq!(t(0), "0 KB");
        assert_eq!(t(812 << 10), "812 KB");
        assert_eq!(t(999 << 10), "999 KB");
        assert_eq!(t(1000 << 10), "1,0 MB");
        assert_eq!(t((41 << 20) + (300 << 10)), "41,3 MB");
        assert_eq!(t(512 << 20), "512 MB");
        assert_eq!(t(1023 << 20), "1,00 GB");
        assert_eq!(t((3 << 30) / 2), "1,50 GB");
        assert_eq!(t(16271 << 20), "15,9 GB");
        assert_eq!(t(500 << 30), "500 GB");
        assert_eq!(t(4 << 40), "4,00 TB");
        assert_eq!(Tamano { bytes: 16271 << 20, coma: false }.to_string(), "15.9 GB");
    }
    #[test]
    fn nunca_mas_de_tres_cifras() {
        for e in 0..54u32 {
            for k in [-1i64, 0, 1] {
                let v = (1u64 << e).wrapping_add_signed(k);
                let s = t(v);
                assert!(s.chars().filter(char::is_ascii_digit).count() <= 3, "{v}: {s}");
            }
        }
    }
    #[test]
    fn porcentajes() {
        let p = |parte, total| Porcentaje { parte, total, coma: true }.to_string();
        assert_eq!(p(1, 4), "25,0 %");
        assert_eq!(p(1, 3), "33,3 %");
        assert_eq!(p(0, 0), "0,0 %");
        assert_eq!(p(5, 4), "100,0 %");
        assert_eq!(p(u64::MAX, u64::MAX), "100,0 %");
    }
    #[test]
    fn cadena_corta_sin_romper_letras() {
        let mut c = Cadena::<6>::nueva();
        assert!(write!(c, "añoñ").is_err());
        assert_eq!(c.texto(), "año");
        assert_eq!(c.c().to_bytes(), "año".as_bytes());
    }
}
