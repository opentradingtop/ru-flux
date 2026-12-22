//! El archivo de Intel que la tarjeta carga dentro de sí (`iwlwifi-6000g2a-6.ucode` para la 6205; el de cada una, en
//! `modelos.rs`). Aquí solo se lee su índice: qué trozos trae y dónde empieza cada uno. El contenido no se mira ni se cambia: la licencia de Intel no lo permite.

/// Un programa de la tarjeta: sus instrucciones y sus datos.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Programa { pub texto: (usize, usize), pub datos: (usize, usize) }
impl Programa {
    pub fn vale(&self) -> bool { self.texto.1 > 0 && self.datos.1 > 0 }
}
/// Lo que se saca del índice. Los trozos van como (dónde empieza, cuánto mide) dentro del archivo.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Firmware {
    /// El que calibra la radio al arrancar.
    pub inicio: Programa,
    /// El que se queda funcionando.
    pub normal: Programa,
    pub version: u32,
    pub rasgos: u32,
    /// Qué calibración de ganancia hay que pedir al conectarse (de 0 a 253).
    pub ganancia: Option<u8>,
    /// Admite la sensibilidad "mejorada".
    pub sensibilidad: bool,
    /// Dónde apunta cada programa (el de calibrar y el normal) qué le ha pasado si falla, dentro de la tarjeta.
    pub fallos_inicio: u32,
    pub fallos_normal: u32,
}
pub const RASGO_BUSQUEDA_NUEVA: u32 = 1 << 1;
const FIRMA: u32 = 0x0a4c_5749; // "IWL\n"

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Fallo { Corto, NoEsDeIntel, Antiguo, Incompleto }

fn u32_de(b: &[u8], i: usize) -> Option<u32> { b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) }

pub fn lee(b: &[u8]) -> Result<Firmware, Fallo> {
    if b.len() < 88 {
        return Err(Fallo::Corto);
    }
    if u32_de(b, 0) != Some(0) {
        return antiguo(b);
    }
    if u32_de(b, 4) != Some(FIRMA) {
        return Err(Fallo::NoEsDeIntel);
    }
    let mut f = Firmware { version: u32_de(b, 72).unwrap_or(0), ..Default::default() };
    let otros = u64::from_le_bytes(b[80..88].try_into().unwrap_or([0; 8]));
    // la variante 1, o la más alta por debajo que traiga
    let mut variante = 1u16;
    while variante > 0 && otros & (1 << variante) == 0 {
        variante -= 1;
    }
    let mut p = 88;
    while p + 8 <= b.len() {
        let tipo = u16::from_le_bytes([b[p], b[p + 1]]);
        let alt = u16::from_le_bytes([b[p + 2], b[p + 3]]);
        let n = u32_de(b, p + 4).unwrap_or(0) as usize;
        p += 8;
        if n > b.len() - p {
            return Err(Fallo::Corto);
        }
        if alt == 0 || alt == variante {
            let t = (p, n);
            match tipo {
                1 => f.normal.texto = t,
                2 => f.normal.datos = t,
                3 => f.inicio.texto = t,
                4 => f.inicio.datos = t,
                14 if n == 0 => f.sensibilidad = true,
                15 if n == 4 => {
                    let v = u32_de(b, p).unwrap_or(u32::MAX);
                    if v <= 253 {
                        f.ganancia = Some(v as u8);
                    }
                }
                18 if n >= 4 && n.is_multiple_of(4) => f.rasgos = u32_de(b, p).unwrap_or(0),
                10 if n == 4 => f.fallos_inicio = u32_de(b, p).unwrap_or(0),
                13 if n == 4 => f.fallos_normal = u32_de(b, p).unwrap_or(0),
                _ => {}
            }
        }
        p += n.div_ceil(4) * 4;
    }
    cabe(f)
}
/// Que estén las cuatro partes y que quepan en la tarjeta.
fn cabe(f: Firmware) -> Result<Firmware, Fallo> {
    if [f.normal, f.inicio].iter().all(|p| p.vale() && p.texto.1 <= 256 * 1024 && p.datos.1 <= 80 * 1024) { Ok(f) } else { Err(Fallo::Incompleto) }
}
/// El formato de antes de los índices (el de la 6200 y la 6300): versión, número de compilación, lo que mide cada parte y las
/// partes seguidas.
fn antiguo(b: &[u8]) -> Result<Firmware, Fallo> {
    let n = |i: usize| u32_de(b, i).unwrap_or(0) as usize;
    let version = n(0) as u32;
    if !(3..=9).contains(&(version >> 8 & 0xff)) {
        return Err(Fallo::Antiguo);
    }
    let mut p = 28usize;
    let mut parte = |i: usize| {
        let t = (p, n(i));
        p = p.saturating_add(t.1);
        t
    };
    let normal = Programa { texto: parte(8), datos: parte(12) };
    let inicio = Programa { texto: parte(16), datos: parte(20) };
    if p > b.len() {
        return Err(Fallo::Corto);
    }
    // este formato no dice la calibración de ganancia: es la 18
    cabe(Firmware { inicio, normal, version, ganancia: Some(18), ..Default::default() })
}
/// La versión como la escribe Intel (18.168.6.1).
pub fn version(v: u32) -> [u8; 4] { v.to_be_bytes() }

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn indice() {
        // un archivo con la misma forma que el de Intel, pero con relleno
        let mut b = std::vec![0u8; 88];
        b[4..8].copy_from_slice(&FIRMA.to_le_bytes());
        b[72..76].copy_from_slice(&0x12a8_0601u32.to_le_bytes());
        b[80..88].copy_from_slice(&2u64.to_le_bytes());
        let mut pon = |tipo: u16, alt: u16, d: &[u8]| {
            b.extend_from_slice(&tipo.to_le_bytes());
            b.extend_from_slice(&alt.to_le_bytes());
            b.extend_from_slice(&(d.len() as u32).to_le_bytes());
            b.extend_from_slice(d);
            while b.len() % 4 != 0 {
                b.push(0);
            }
        };
        pon(1, 0, &[1; 10]);
        pon(2, 0, &[2; 8]);
        pon(3, 0, &[3; 6]);
        pon(4, 0, &[4; 4]);
        pon(1, 2, &[9; 3]); // otra variante: no cuenta
        pon(15, 0, &22u32.to_le_bytes());
        pon(18, 0, &11u32.to_le_bytes());
        pon(14, 0, &[]);
        pon(10, 0, &0x0080_3de8u32.to_le_bytes());
        pon(13, 0, &0x0080_3d44u32.to_le_bytes());
        let f = lee(&b).unwrap();
        assert_eq!((f.fallos_inicio, f.fallos_normal), (0x0080_3de8, 0x0080_3d44));
        assert_eq!(f.normal.texto, (96, 10));
        assert_eq!(f.normal.datos.1, 8);
        assert_eq!(f.inicio.texto.1, 6);
        assert_eq!(f.ganancia, Some(22));
        assert!(f.sensibilidad && f.rasgos & RASGO_BUSQUEDA_NUEVA != 0);
        assert_eq!(version(f.version), [18, 168, 6, 1]);
        assert_eq!(lee(&b[..50]), Err(Fallo::Corto));
        let mut x = b.clone();
        x[4] = 0;
        assert_eq!(lee(&x), Err(Fallo::NoEsDeIntel));
    }
    #[test]
    fn sin_indice() {
        let mut b: std::vec::Vec<u8> = [0x09dd_0401u32, 0x63bc, 8, 4, 12, 4, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
        b.extend_from_slice(&[7; 60]);
        let f = lee(&b).unwrap();
        assert_eq!((f.normal.texto, f.normal.datos, f.inicio.texto, f.inicio.datos), ((28, 8), (36, 4), (40, 12), (52, 4)));
        assert_eq!((version(f.version), f.ganancia, f.sensibilidad, f.rasgos), ([9, 221, 4, 1], Some(18), false, 0));
        b[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(lee(&b), Err(Fallo::Corto));
        b[1] = 1;
        assert_eq!(lee(&b), Err(Fallo::Antiguo));
    }
    /// Con el archivo de verdad, si se dice dónde está (no va en el proyecto: es de Intel).
    #[test]
    fn el_de_intel() {
        let Ok(camino) = std::env::var("RU_FIRMWARE_WIFI") else { return };
        let b = std::fs::read(camino).unwrap();
        let f = lee(&b).unwrap();
        assert_eq!(version(f.version), [18, 168, 6, 1]);
        assert_eq!((f.normal.texto.1, f.normal.datos.1, f.inicio.texto.1, f.inicio.datos.1), (154704, 81920, 133224, 81920));
        assert_eq!((f.ganancia, f.sensibilidad, f.rasgos & RASGO_BUSQUEDA_NUEVA != 0), (Some(22), true, true));
        assert_eq!((f.fallos_inicio, f.fallos_normal), (0x0080_3de8, 0x0080_3d44));
    }
}
