//! Un paquete de Alpine (`.apk`): la firma, la ficha y los archivos, cada parte en su miembro gzip. El índice, que está firmado,
//! dice la suma de la ficha, y la ficha la de los archivos: con eso basta para saber que es el auténtico.
use crate::indice::{coge, Pieza};
use crate::sumas::{hex, Sha1, Sha256};
use crate::{Error, Res};

/// Comprueba el paquete descargado y dice dónde empiezan sus archivos.
pub fn mira(b: &[u8], p: &Pieza) -> Res<usize> {
    if b.len() as u64 != p.tam {
        return Err(Error::Suma);
    }
    let (firma, n) = coge(b, ".SIGN.")?;
    let ficha = if firma.is_empty() { 0 } else { n };
    let (v, n) = coge(&b[ficha..], ".PKGINFO")?;
    let datos = ficha + n;
    let bien = if p.suma.len() == 20 { Sha1::de(&b[ficha..datos])[..] == p.suma[..] } else { Sha256::de(&b[ficha..datos])[..] == p.suma[..] };
    if !bien {
        return Err(Error::Suma);
    }
    let t = v.first().and_then(|x| core::str::from_utf8(&x.1).ok()).ok_or(Error::Formato)?;
    let campo = |k: &str| t.lines().filter_map(|l| l.split_once(" = ")).find(|x| x.0 == k).map(|x| x.1);
    if campo("pkgname") != Some(p.nombre) || campo("pkgver") != Some(p.version) {
        return Err(Error::Suma);
    }
    if campo("datahash").ok_or(Error::Formato)? != hex(&Sha256::de(&b[datos..])) {
        return Err(Error::Suma);
    }
    Ok(datos)
}
