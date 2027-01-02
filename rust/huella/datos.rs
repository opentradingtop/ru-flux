//! El archivo con las tablas del lector, `VFS5011.BIN`. Lo hace `tools/huella_datos.py`. Lleva «RUHUELLA», la versión (1), cuántas tablas
//! hay y, de cada una, su número, un cero, cuánto mide (dos bytes) y ella.
pub const MARCA: &[u8; 8] = b"RUHUELLA";
pub const ARCHIVO: &str = "VFS5011.BIN";
/// Las de preparar el lector van de la 0 a la 18, y las de preparar cada lectura, desde esta.
pub const PREPARA: u8 = 32;
/// Qué tablas tiene que haber, y cuánto mide cada una.
pub const TABLAS: [(u8, u16); 24] = [(0, 39), (1, 40), (2, 578), (3, 2354), (4, 2221), (5, 2770), (6, 2855), (7, 2503), (8, 2516), (9, 2742), (10, 2612), (11, 2625),
    (12, 2666), (13, 57), (14, 2561), (15, 3794), (16, 2565), (17, 117), (18, 2903), (32, 578), (33, 3794), (34, 2565), (35, 117), (36, 2903)];
/// Lo más que mide una.
pub const MAYOR: usize = 3794;

#[derive(Clone, Copy)]
pub struct Datos<'a> { b: &'a [u8] }
impl<'a> Datos<'a> {
    /// `None`: no es ese archivo, o no está entero.
    pub fn de(b: &'a [u8]) -> Option<Datos<'a>> {
        let d = Datos { b: b.strip_prefix(MARCA)?.strip_prefix(&[1, TABLAS.len() as u8])? };
        let (mut resto, mut n) = (d.b, 0);
        while let Some((_, t, r)) = una(resto) {
            n += 1;
            resto = r;
            if t.len() > MAYOR { return None }
        }
        let todas = TABLAS.iter().all(|(id, n)| d.tabla(*id).is_some_and(|t| t.len() == *n as usize));
        (resto.is_empty() && n == TABLAS.len() && todas).then_some(d)
    }
    pub fn tabla(&self, id: u8) -> Option<&'a [u8]> {
        let mut resto = self.b;
        while let Some((cual, t, r)) = una(resto) {
            if cual == id { return Some(t) }
            resto = r;
        }
        None
    }
}
fn una(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (c, r) = b.split_first_chunk::<4>()?;
    let (t, r) = r.split_at_checked(u16::from_le_bytes([c[2], c[3]]) as usize)?;
    (c[1] == 0).then_some((c[0], t, r))
}
