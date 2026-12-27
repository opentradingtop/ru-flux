//! Cámaras USB (UVC): qué imágenes ofrece una cámara, cómo se acuerda una con ella y cómo se montan las que manda, que llegan
//! partidas en paquetes pequeños sin garantía: alguno se puede perder o venir mal, y entonces se tira la imagen entera.
use crate::descriptores::{cada, Clase, Punto};
use crate::{u16_en, u32_en, Control, Fallo, Lista, Orden, Resultado};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Formato {
    /// Cada imagen es un JPEG.
    Mjpeg,
    /// Sin comprimir, dos bytes por punto.
    Yuy2,
}
/// Una imagen que la cámara sabe dar: su tamaño y cada cuánto, en unidades de 100 ns (333 333 son 30 por segundo).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tamano { pub formato: Formato, al_reves: bool, n_formato: u8, n_cuadro: u8, pub ancho: u16, pub alto: u16, pub ritmos: Lista8 }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Lista8 { v: [u32; 8], n: usize }
impl Lista8 {
    /// De 1 a 250 por segundo: lo demás es un dato estropeado.
    fn pon(&mut self, r: u32) {
        if (40_000..=10_000_000).contains(&r) && self.n < 8 && !self.como_lista().contains(&r) {
            self.v[self.n] = r;
            self.n += 1;
        }
    }
    pub fn como_lista(&self) -> &[u32] { &self.v[..self.n] }
}
impl Tamano {
    /// La cámara lo manda en UYVY (el color antes que el brillo). `Montador` lo deja en YUY2.
    pub fn al_reves(&self) -> bool { self.al_reves }
    /// Lo más que puede ocupar una imagen. Un JPEG no llega a lo que ocuparía sin comprimir.
    pub fn tope(&self) -> usize { self.ancho as usize * self.alto as usize * 2 }
    /// De los ritmos que ofrece, el más parecido al que se quiere.
    pub fn ritmo(&self, quiero: u32) -> Option<u32> { self.ritmos.como_lista().iter().copied().min_by_key(|r| r.abs_diff(quiero)) }
}
/// Uno de los ajustes de la interfaz de vídeo: cuanto más ancho, más sitio reserva en el cable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Alterna {
    pub alterna: u8,
    pub punto: Punto,
    /// Bytes en cada marco (125 µs a alta velocidad), contando que a alta velocidad pueden ir hasta tres paquetes juntos.
    pub por_marco: u32,
}
#[derive(Clone, Copy)]
pub struct Video {
    /// La versión de la norma que sigue, en BCD (0x0100 es la 1.0).
    pub version: u16,
    pub control: u8,
    pub flujo: u8,
    pub tamanos: Lista<Tamano, 32>,
    pub alternas: Lista<Alterna, 16>,
}

/// El identificador de un formato sin comprimir: cuatro letras y una cola igual para todos.
const COLA: [u8; 12] = [0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71];
/// `Some(true)`: UYVY, lo mismo que YUY2 con los bytes de cada par al revés. Lo dan las iSight más antiguas.
/// La iSight de los MacBook de 2009 (05ac:8507) da YUY2, pero según el arranque entrega estos datos con algún byte estropeado: se
/// perdona hasta una letra, o dos bytes de la cola.
fn sin_comprimir(id: &[u8]) -> Option<bool> {
    let (letras, cola) = id.split_at_checked(4)?;
    let iguales = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(x, y)| x == y).count();
    let c = iguales(cola, &COLA);
    [(b"YUY2", false), (b"YUYV", false), (b"UYVY", true)].into_iter().find(|(l, _)| match iguales(letras, *l) { 4 => c >= 10, 3 => c == 12, _ => false }).map(|x| x.1)
}
/// Los formatos sin comprimir de una configuración que no se entienden: sus cuatro letras. Para el registro.
pub fn desconocidos(c: &[u8]) -> impl Iterator<Item = [u8; 4]> + '_ {
    let mut en_video = false;
    cada(c).filter_map(move |(t, x)| match t {
        4 if x.len() >= 9 => { en_video = (x[5], x[6]) == (0x0E, 2); None }
        0x24 if en_video && matches!(x.get(2), Some(4 | 16)) && x.len() >= 22 && sin_comprimir(&x[5..21]).is_none() => Some([x[5], x[6], x[7], x[8]]),
        _ => None,
    })
}

/// ¿Dice que es una cámara, aunque luego no se entienda?
pub fn lo_parece(c: &[u8]) -> bool { cada(c).any(|(t, x)| t == 4 && x.len() >= 9 && (x[5], x[6]) == (0x0E, 1)) }

/// Busca una cámara en la configuración. Solo interesa si manda por un canal continuo y en un formato conocido.
pub fn camara(c: &[u8]) -> Option<Video> {
    let mut v = Video { version: 0x0100, control: 0, flujo: 0, tamanos: Lista::nueva(), alternas: Lista::nueva() };
    #[derive(PartialEq)]
    enum En { Nada, Control, Flujo(u8) }
    let (mut en, mut hay_control, mut flujo) = (En::Nada, false, None::<u8>);
    let mut formato = None::<(Formato, bool, u8)>;
    for (t, x) in cada(c) {
        match (t, &en) {
            (4, _) if x.len() >= 9 => {
                let (n, alt) = (x[2], x[3]);
                en = match (x[5], x[6]) {
                    (0x0E, 1) if !hay_control => {
                        (hay_control, v.control) = (true, n);
                        En::Control
                    }
                    // algunas traen dos flujos (el segundo, para fotos): vale el primero
                    (0x0E, 2) if hay_control && flujo.is_none_or(|f| f == n) => {
                        flujo = Some(n);
                        En::Flujo(alt)
                    }
                    _ => En::Nada,
                };
                formato = None;
            }
            (0x24, En::Control) if x.get(2) == Some(&1) && x.len() >= 5 => v.version = u16_en(x, 3),
            (0x24, En::Flujo(_)) => match x.get(2) {
                Some(4) if x.len() >= 22 => formato = sin_comprimir(&x[5..21]).map(|r| (Formato::Yuy2, r, x[3])),
                Some(6) if x.len() >= 5 => formato = Some((Formato::Mjpeg, false, x[3])),
                Some(5 | 7) if x.len() >= 26 => {
                    let Some((f, al_reves, n_formato)) = formato else { continue };
                    let (ancho, alto) = (u16_en(x, 5), u16_en(x, 7));
                    let mut ritmos = Lista8::default();
                    ritmos.pon(u32_en(x, 21)); // el suyo de siempre
                    if x[25] == 0 {
                        // cualquiera entre dos: los dos, y 30 por segundo si cae dentro
                        let (a, b) = (u32_en(x, 26), u32_en(x, 30));
                        [a, b].into_iter().for_each(|r| ritmos.pon(r));
                        if (a..=b).contains(&333_333) { ritmos.pon(333_333) }
                    } else {
                        (0..x[25] as usize).for_each(|i| ritmos.pon(u32_en(x, 26 + i * 4)));
                    }
                    if ritmos.n == 0 { ritmos.pon(333_333) } // todos estropeados: lo que dan casi todas
                    // ni vacías ni tan grandes que no haya memoria para ellas
                    if (16..=4096).contains(&ancho) && (16..=4096).contains(&alto) {
                        v.tamanos.pon(Tamano { formato: f, al_reves, n_formato, n_cuadro: x[3], ancho, alto, ritmos });
                    }
                }
                Some(4 | 16 | 18) => formato = None, // otro formato, que no se entiende
                _ => {}
            },
            (5, En::Flujo(alterna)) => {
                let Some(punto) = Punto::de(x) else { continue };
                if punto.entra && punto.clase == Clase::Continua && *alterna != 0 {
                    let veces = 1 + (u16_en(x, 4) >> 11 & 3).min(2) as u32;
                    v.alternas.pon(Alterna { alterna: *alterna, punto, por_marco: punto.paquete as u32 * veces });
                }
            }
            _ => {}
        }
    }
    v.flujo = flujo?;
    (v.tamanos.cuantos() != 0 && v.alternas.cuantos() != 0).then_some(v)
}

/// Lo que se ha acordado con la cámara.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Trato { pub tamano: Tamano, pub ritmo: u32, pub alterna: Alterna }
impl Video {
    /// El tamaño que más se parece a lo que se pide, en ese formato.
    pub fn parecido(&self, f: Formato, ancho: u16, alto: u16) -> Option<&Tamano> {
        self.tamanos.iter().filter(|t| t.formato == f).min_by_key(|t| t.ancho.abs_diff(ancho) as u32 + t.alto.abs_diff(alto) as u32)
    }
    /// El ajuste más estrecho en el que cabe. Pedir de más le quita sitio a lo demás que cuelgue del mismo controlador.
    fn ajuste(&self, por_marco: u32) -> Option<Alterna> { self.alternas.iter().filter(|a| a.por_marco >= por_marco).min_by_key(|a| a.por_marco).copied() }
    /// Le propone a la cámara un tamaño y un ritmo, mira qué contesta y lo acepta. Después hay que elegir el ajuste que diga.
    pub fn acuerda(&self, c: &mut impl Control, t: &Tamano, quiero: u32) -> Resultado<Trato> {
        let ritmo = t.ritmo(quiero).ok_or(Fallo::Malo)?;
        let n = match self.version { ..0x0110 => 26, ..0x0150 => 34, _ => 48 };
        let mut b = [0u8; 48];
        b[0] = 1; // el ritmo es lo que no se toca
        (b[2], b[3]) = (t.n_formato, t.n_cuadro);
        b[4..8].copy_from_slice(&ritmo.to_le_bytes());
        let (flujo, prueba, firme) = (self.flujo as u16, 0x0100, 0x0200);
        c.manda(Orden::nueva(0x21, 1, prueba, flujo), &b[..n])?;
        let mut r = [0u8; 48];
        if c.pide(Orden::nueva(0xA1, 0x81, prueba, flujo), &mut r[..n])? < 26 {
            return Err(Fallo::Malo);
        }
        // si cambia de imagen, lo que llegue no es lo que se espera
        if (r[2], r[3]) != (b[2], b[3]) {
            return Err(Fallo::Malo);
        }
        let por_marco = u32_en(&r, 22);
        // alguna no dice cuánto va a mandar o dice de más: se le da el ajuste más ancho
        let alterna = self.ajuste(por_marco.max(1)).filter(|_| por_marco != 0).or_else(|| self.alternas.iter().max_by_key(|a| a.por_marco).copied()).ok_or(Fallo::Malo)?;
        c.manda(Orden::nueva(0x21, 1, firme, flujo), &r[..n])?;
        let dado = u32_en(&r, 4);
        Ok(Trato { tamano: *t, ritmo: if dado != 0 { dado } else { ritmo }, alterna })
    }
}

/// Monta las imágenes a partir de los paquetes. La memoria la pone quien lo usa.
pub struct Montador {
    formato: Formato,
    al_reves: bool,
    tope: usize,
    n: usize,
    /// El bit que la cámara cambia en cada imagen.
    vez: Option<bool>,
    /// A esta imagen le falta algo: se espera a la siguiente.
    mala: bool,
    pub buenas: u32,
    pub perdidas: u32,
}
impl Montador {
    pub fn nuevo(t: &Tamano) -> Montador { Montador { formato: t.formato, al_reves: t.al_reves, tope: t.tope(), n: 0, vez: None, mala: true, buenas: 0, perdidas: 0 } }
    /// Llega un paquete. `im` es la imagen a medias; si con esto se completa una, se llama a `lista` con ella.
    pub fn paquete(&mut self, p: &[u8], im: &mut [u8], mut lista: impl FnMut(&[u8])) {
        let Some((&cabecera, &que)) = p.first().zip(p.get(1)) else { return }; // muchos vienen vacíos: no tenía nada que mandar
        let datos = match p.get(cabecera as usize..) {
            Some(d) if cabecera >= 2 => d,
            _ => {
                self.mala = true;
                return;
            }
        };
        let (vez, fin, error) = (que & 1 != 0, que & 2 != 0, que & 0x40 != 0);
        if self.vez != Some(vez) {
            // empieza otra. La anterior, si no avisó de que acababa, acaba aquí; con la primera no se sabe si se ha cogido entera
            if self.vez.is_some() {
                self.cierra(im, &mut lista);
                self.mala = false;
            }
            self.vez = Some(vez);
            self.n = 0;
        }
        self.mala |= error;
        if !self.mala {
            match im.get_mut(..self.tope).and_then(|im| im.get_mut(self.n..self.n + datos.len())) {
                Some(d) => {
                    if self.al_reves { cruza(im, self.n, datos) } else { d.copy_from_slice(datos) }
                    self.n += datos.len();
                }
                _ => self.mala = true,
            }
        }
        if fin {
            self.cierra(im, &mut lista);
            // lo que venga hasta que cambie el bit ya no es de ninguna
            (self.n, self.mala) = (0, true);
        }
    }
    /// Se ha perdido un paquete: no se sabe de qué trozo era.
    pub fn perdido(&mut self) { self.mala = true }
    fn cierra(&mut self, im: &[u8], lista: &mut impl FnMut(&[u8])) {
        if self.n == 0 {
            return; // no había empezado ninguna, o ya se cerró
        }
        let d = im.get(..self.n).unwrap_or(&[]);
        let buena = match self.formato {
            Formato::Yuy2 => (self.n == self.tope).then_some(d),
            // algunas rellenan con ceros detrás del final
            Formato::Mjpeg if d.starts_with(&[0xFF, 0xD8]) => d.windows(2).rposition(|x| x == [0xFF, 0xD9]).map(|i| &d[..i + 2]),
            Formato::Mjpeg => None,
        };
        match buena {
            Some(d) if !self.mala => {
                self.buenas += 1;
                lista(d);
            }
            _ => self.perdidas += 1,
        }
        self.n = 0;
    }
}

/// Copia `datos` a partir de `n` con los bytes de cada par cambiados. Los paquetes pueden cortar un par por la mitad.
fn cruza(im: &mut [u8], n: usize, datos: &[u8]) {
    for (i, &b) in datos.iter().enumerate() {
        if let Some(d) = im.get_mut((n + i) ^ 1) { *d = b }
    }
}

#[cfg(test)]
pub(crate) mod pruebas {
    use super::*;

    fn interfaz(n: u8, alt: u8, pts: u8, sub: u8) -> Vec<u8> { vec![9, 4, n, alt, pts, 0x0E, sub, 0, 0] }
    fn formato(n: u8, yuy2: bool) -> Vec<u8> {
        if !yuy2 { return vec![11, 0x24, 6, n, 2, 1, 1, 0, 0, 0, 0] }
        let mut d = vec![27, 0x24, 4, n, 2];
        d.extend(b"YUY2");
        d.extend(COLA);
        d.extend([16, 1, 0, 0, 0, 0]);
        d
    }
    fn cuadro(tipo: u8, n: u8, w: u16, h: u16, ritmos: &[u32]) -> Vec<u8> {
        let mut d = vec![0, 0x24, tipo, n, 0];
        d.extend(w.to_le_bytes());
        d.extend(h.to_le_bytes());
        d.extend([0; 12]);
        d.extend(ritmos[0].to_le_bytes());
        d.push(ritmos.len() as u8);
        ritmos.iter().for_each(|r| d.extend(r.to_le_bytes()));
        d[0] = d.len() as u8;
        d
    }
    fn canal(n: u16) -> Vec<u8> { vec![7, 5, 0x81, 5, n as u8, (n >> 8) as u8, 1] }
    /// Como las de los portátiles de 2011: YUY2 y JPEG, 640x480 y 1280x720, y seis anchos.
    pub(crate) fn portatil() -> Vec<u8> {
        let mut c = vec![9, 2, 0, 0, 2, 1, 0, 0x80, 250];
        let trozos = [
            vec![8, 0x0B, 0, 2, 0x0E, 3, 0, 0], interfaz(0, 0, 1, 1), vec![13, 0x24, 1, 0, 1, 0x4D, 0, 0x80, 0xC3, 0xC9, 1, 1, 1], vec![7, 5, 0x83, 3, 16, 0, 6],
            interfaz(1, 0, 0, 2), vec![15, 0x24, 1, 2, 0, 0, 0x81, 0, 3, 0, 0, 0, 1, 0, 0],
            formato(1, true), cuadro(5, 1, 640, 480, &[333_333, 666_666]), cuadro(5, 2, 1280, 720, &[1_000_000]),
            formato(2, false), cuadro(7, 1, 640, 480, &[333_333, 400_000]), cuadro(7, 2, 1280, 720, &[333_333]),
            interfaz(1, 1, 1, 2), canal(0x0080), interfaz(1, 2, 1, 2), canal(0x0200), interfaz(1, 3, 1, 2), canal(0x0400),
            interfaz(1, 4, 1, 2), canal(0x0B20), interfaz(1, 5, 1, 2), canal(0x0C00), interfaz(1, 6, 1, 2), canal(0x1400),
        ];
        trozos.iter().for_each(|t| c.extend(t));
        let n = c.len() as u16;
        c[2..4].copy_from_slice(&n.to_le_bytes());
        c
    }
    /// Una cámara de mentira: contesta a la propuesta con lo que va a mandar en cada marco.
    struct Mentira { por_marco: u32, cambia: bool, trato: Vec<u8>, firme: bool }
    impl Control for Mentira {
        fn manda(&mut self, o: Orden, d: &[u8]) -> Resultado<()> {
            assert_eq!((o.tipo, o.que, o.indice), (0x21, 1, 1));
            match o.valor { 0x0100 => self.trato = d.to_vec(), 0x0200 => { assert_eq!(d, self.trato); self.firme = true } v => panic!("{v:x}") }
            Ok(())
        }
        fn pide(&mut self, o: Orden, d: &mut [u8]) -> Resultado<usize> {
            assert_eq!((o.tipo, o.que, o.valor, o.indice), (0xA1, 0x81, 0x0100, 1));
            self.trato[22..26].copy_from_slice(&self.por_marco.to_le_bytes());
            if self.cambia { self.trato[3] ^= 3 }
            d.copy_from_slice(&self.trato);
            Ok(d.len())
        }
    }

    #[test]
    fn que_ofrece() {
        let v = camara(&portatil()).unwrap();
        assert_eq!((v.version, v.control, v.flujo), (0x0100, 0, 1));
        let t: Vec<_> = v.tamanos.iter().map(|t| (t.formato, t.ancho, t.alto, t.ritmos.como_lista().to_vec())).collect();
        assert_eq!(t, [(Formato::Yuy2, 640, 480, vec![333_333, 666_666]), (Formato::Yuy2, 1280, 720, vec![1_000_000]), (Formato::Mjpeg, 640, 480, vec![333_333, 400_000]), (Formato::Mjpeg, 1280, 720, vec![333_333])]);
        // el ancho cuenta los paquetes que van juntos
        assert_eq!(v.alternas.iter().map(|a| (a.alterna, a.por_marco)).collect::<Vec<_>>(), [(1, 128), (2, 512), (3, 1024), (4, 1600), (5, 2048), (6, 3072)]);
        assert_eq!(v.parecido(Formato::Mjpeg, 800, 600).map(|t| (t.ancho, t.alto)), Some((640, 480)));
    }
    #[test]
    fn no_es_una_camara() {
        assert!(camara(&crate::descriptores::pruebas::ublox()).is_none() && !lo_parece(&crate::descriptores::pruebas::ublox()) && lo_parece(&portatil()));
        // con los dos formatos que no se entienden, tampoco
        let mut c = portatil();
        let i = c.windows(4).position(|x| x == b"YUY2").unwrap();
        c[i..i + 4].copy_from_slice(b"NV12");
        assert_eq!(camara(&c).unwrap().tamanos.iter().filter(|t| t.formato == Formato::Yuy2).count(), 0);
    }
    #[test]
    fn trato() {
        let v = camara(&portatil()).unwrap();
        let t = *v.parecido(Formato::Yuy2, 640, 480).unwrap();
        for (pide, alterna) in [(2600, 6), (1500, 4), (1600, 4), (1601, 5), (100, 1), (0, 6), (99_999, 6)] {
            let mut m = Mentira { por_marco: pide, cambia: false, trato: vec![], firme: false };
            let r = v.acuerda(&mut m, &t, 333_333).unwrap();
            assert_eq!((r.alterna.alterna, r.ritmo, m.firme, m.trato.len()), (alterna, 333_333, true, 26), "{pide}");
            assert_eq!(m.trato[2..8], [1, 1, 0x15, 0x16, 5, 0]);
        }
        for (version, mide) in [(0x0090, 26), (0x0100, 26), (0x0110, 34), (0x0150, 48), (0x0151, 48)] {
            let mut m = Mentira { por_marco: 100, cambia: false, trato: vec![], firme: false };
            assert!(Video { version, ..v }.acuerda(&mut m, &t, 333_333).is_ok() && m.firme && m.trato.len() == mide, "{version:x}");
        }
        let mut m = Mentira { por_marco: 100, cambia: true, trato: vec![], firme: false };
        assert_eq!(v.acuerda(&mut m, &t, 333_333), Err(Fallo::Malo));
        assert!(!m.firme, "no se acepta lo que no se ha pedido");
    }

    fn jpeg(n: usize, semilla: u8) -> Vec<u8> {
        let mut j = vec![0xFF, 0xD8];
        j.extend((0..n).map(|i| (i as u8).wrapping_mul(7).wrapping_add(semilla) & 0x7F));
        j.extend([0xFF, 0xD9]);
        j
    }
    /// Parte una imagen como hace una cámara; `fin`: avisa en el último.
    fn parte(im: &[u8], vez: bool, cuanto: usize, fin: bool) -> Vec<Vec<u8>> {
        let n = im.chunks(cuanto).count();
        im.chunks(cuanto).enumerate().map(|(i, d)| { let mut p = vec![12, 0x80 | vez as u8 | if fin && i + 1 == n { 2 } else { 0 }]; p.resize(12, 0); p.extend(d); p }).collect()
    }
    fn monta(t: &Tamano, ps: &[Vec<u8>]) -> (Vec<Vec<u8>>, u32, u32) {
        let (mut m, mut im, mut r) = (Montador::nuevo(t), vec![0; t.tope()], vec![]);
        ps.iter().for_each(|p| m.paquete(p, &mut im, |x| r.push(x.to_vec())));
        (r, m.buenas, m.perdidas)
    }
    fn mj() -> Tamano { *camara(&portatil()).unwrap().parecido(Formato::Mjpeg, 640, 480).unwrap() }

    #[test]
    fn montar() {
        let im: Vec<_> = (0..5).map(|i| jpeg(5000 + i * 777, i as u8)).collect();
        for fin in [true, false] {
            let mut ps = vec![vec![], vec![12, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]];
            for (i, x) in im.iter().enumerate() {
                ps.extend(parte(x, i % 2 == 0, 1012, fin));
                ps.push(vec![]); // y vacíos por medio
                ps.push(vec![2, 0x80 | (i % 2 == 0) as u8]);
            }
            let (r, buenas, perdidas) = monta(&mj(), &ps);
            // sin aviso, la última no se sabe que ha acabado hasta que empiece otra
            assert_eq!((r, perdidas), (im[..if fin { 5 } else { 4 }].to_vec(), 0), "fin {fin}");
            assert_eq!(buenas, if fin { 5 } else { 4 });
        }
    }
    #[test]
    fn empezar_a_medias() {
        let (a, b) = (jpeg(4000, 1), jpeg(4000, 2));
        let mut ps = parte(&a, true, 1012, true);
        ps.remove(0);
        ps.extend(parte(&b, false, 1012, true));
        assert_eq!(monta(&mj(), &ps).0, [b]);
    }
    #[test]
    fn perder_y_estropear() {
        let im: Vec<_> = (0..3).map(|i| jpeg(6000, i)).collect();
        let todo = || { let mut p = vec![vec![2, 0x81]]; im.iter().enumerate().for_each(|(i, x)| p.extend(parte(x, i % 2 != 0, 1012, true))); p };
        assert_eq!(monta(&mj(), &todo()).0, im);
        // la cámara dice que la segunda va mal: se tira, y las otras dos se salvan
        let mut p = todo();
        p[9][1] |= 0x40;
        let (r, _, perdidas) = monta(&mj(), &p);
        assert_eq!((r, perdidas), (vec![im[0].clone(), im[2].clone()], 1));
        // una cabecera que dice medir más que el paquete
        let mut p = todo();
        p[10][0] = 255;
        p[10].truncate(40);
        assert_eq!(monta(&mj(), &p).0, [im[0].clone(), im[2].clone()]);
        // un paquete que se pierde: lo dice el controlador
        let (mut m, mut mem, mut r) = (Montador::nuevo(&mj()), vec![0; mj().tope()], vec![]);
        for (i, x) in todo().iter().enumerate() { if i == 3 { m.perdido() } else { m.paquete(x, &mut mem, |x| r.push(x.to_vec())) } }
        assert_eq!(r, im[1..]);
    }
    #[test]
    fn sin_comprimir() {
        let t = Tamano { ancho: 64, alto: 16, ..*camara(&portatil()).unwrap().parecido(Formato::Yuy2, 640, 480).unwrap() };
        let im: Vec<u8> = (0..2048u32).map(|i| (i * 31 >> 3) as u8).collect();
        let mut p = vec![vec![2, 0x80]];
        p.extend(parte(&im, true, 500, true));
        p.extend(parte(&im[..2000], false, 500, true)); // corta
        p.extend(parte(&[&im[..], &[0; 9]].concat(), true, 500, true)); // larga
        p.extend(parte(&im, false, 500, true));
        let (r, buenas, perdidas) = monta(&t, &p);
        assert_eq!((r.len(), buenas, perdidas), (2, 2, 2));
        assert!(r.iter().all(|x| *x == im));
    }
    /// Las iSight más antiguas: UYVY. Sale YUY2 aunque un paquete corte un par por la mitad.
    #[test]
    fn al_reves() {
        let mut c = portatil();
        let i = c.windows(4).position(|x| x == b"YUY2").unwrap();
        c[i..i + 4].copy_from_slice(b"UYVY");
        assert_eq!(desconocidos(&c).count(), 0);
        let t = *camara(&c).unwrap().parecido(Formato::Yuy2, 640, 480).unwrap();
        assert!(t.al_reves() && !mj().al_reves());
        let t = Tamano { ancho: 64, alto: 16, ..t };
        let bien: Vec<u8> = (0..2048u32).map(|i| (i * 31 >> 3) as u8).collect();
        let manda: Vec<u8> = bien.chunks(2).flat_map(|p| [p[1], p[0]]).collect();
        for cuanto in [500, 501, 7, 2048] {
            let mut p = vec![vec![2, 0x80]];
            p.extend(parte(&manda, true, cuanto, true));
            assert_eq!(monta(&t, &p), (vec![bien.clone()], 1, 0), "{cuanto}");
        }
        c[i..i + 4].copy_from_slice(b"NV12");
        assert_eq!(desconocidos(&c).collect::<Vec<_>>(), [*b"NV12"]);
    }
    /// La iSight de un MacBook Pro de 2009 (05ac:8507), con los datos que publicó quien la tenía y los bytes que se han visto estropeados.
    fn isight(cola: &[u8], ritmo: u32) -> Vec<u8> {
        let interfaz = |n: u8, alt: u8, puntos: u8, que: u8| vec![9, 4, n, alt, puntos, 0x0E, que, 0, 0];
        let mut d = vec![9, 2, 0, 0, 3, 1, 0, 0x80, 250, 8, 11, 0, 2, 0x0E, 3, 0, 0];
        d.extend(interfaz(0, 0, 1, 1));
        d.extend([13, 0x24, 1, 0, 1, 51, 0, 0x00, 0x09, 0x3D, 0, 1, 1]);
        d.extend([18, 0x24, 2, 1, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0x0A, 0, 0]);
        d.extend([9, 0x24, 3, 2, 1, 1, 0, 170, 0]); // cuelga de la 3, pero dice 170, que no existe
        d.extend([11, 0x24, 5, 3, 1, 0, 0, 2, 0x7F, 0x15, 0]);
        d.extend([7, 5, 0x81, 3, 8, 0, 6, 5, 0x25, 3, 8, 0]);
        d.extend(interfaz(1, 0, 0, 2));
        d.extend([14, 0x24, 1, 1, 0xA7, 1, 0x82, 0, 2, 2, 0, 0, 1, 27]);
        d.extend([27, 0x24, 4, 1, 5, b'Y', b'U', b'Y', b'2']);
        d.extend(cola);
        d.extend([16, 5, 0, 0, 0, 0]);
        for (i, (w, h)) in [(160u16, 120u16), (176, 144), (320, 240), (352, 288), (640, 480)].into_iter().enumerate() {
            d.extend([70, 0x24, 5, i as u8 + 1, 0]);
            [w, h].iter().for_each(|x| d.extend(x.to_le_bytes()));
            [24_576_000, 147_456_000, w as u32 * h as u32 * 2, 333_333].iter().for_each(|x: &u32| d.extend(x.to_le_bytes()));
            d.push(11);
            [if w == 640 { ritmo } else { 333_333 }, 363_636, 400_000, 444_444, 500_000, 571_428, 666_667, 800_000, 1_000_000, 1_333_333, 2_000_000].iter().for_each(|x: &u32| d.extend(x.to_le_bytes()));
        }
        d.extend([6, 0x24, 13, 1, 1, 1]);
        for (alt, paquete) in (1..).zip([0x0080u16, 0x0200, 0x0400, 0x0B00, 0x0C00, 0x1380, 0x1400]) {
            d.extend(interfaz(1, alt, 1, 2));
            d.extend([7, 5, 0x82, 5, paquete as u8, (paquete >> 8) as u8, 1]);
        }
        d.extend([9, 4, 2, 0, 0, 255, 0, 0, 0]);
        let n = d.len() as u16;
        d[2..4].copy_from_slice(&n.to_le_bytes());
        d
    }
    #[test]
    fn la_de_2009() {
        let (mut a35, mut a00) = (COLA, COLA);
        a00[7] = 0;
        (a35[7], a35[9]) = (0, 0x35);
        for cola in [COLA, a00, a35] {
            for ritmo in [333_333, 3_758_429_717] {
                let c = isight(&cola, ritmo);
                let v = camara(&c).unwrap();
                assert_eq!((v.version, v.flujo, v.tamanos.cuantos(), v.alternas.cuantos(), desconocidos(&c).count()), (0x0100, 1, 5, 7, 0));
                let t = v.parecido(Formato::Yuy2, 640, 480).unwrap();
                assert_eq!((t.ancho, t.alto, t.al_reves(), t.ritmo(333_333)), (640, 480, false, Some(333_333)));
                assert!(t.ritmos.como_lista().iter().all(|r| *r < 1_000_001));
                // 640 x 480 a 30 por segundo caben en el sexto, no en el quinto
                assert_eq!(v.ajuste(2316).unwrap().alterna, 6);
            }
        }
        // con todos los ritmos estropeados, 30
        let mut c = isight(&COLA, 333_333);
        let i = c.windows(4).position(|x| x == [160, 0, 120, 0]).unwrap() - 5;
        c[i + 21..i + 25].fill(0xEE);
        c[i + 26..i + 70].fill(0xEE);
        assert_eq!(camara(&c).unwrap().tamanos.iter().next().unwrap().ritmos.como_lista(), [333_333]);
    }
    #[test]
    fn letras_parecidas() {
        let f = |l: &[u8; 4], c: [u8; 12]| super::sin_comprimir(&[&l[..], &c].concat());
        let mut dos = COLA;
        (dos[0], dos[11]) = (9, 9);
        let mut tres = dos;
        tres[5] = 9;
        assert_eq!((f(b"YUY2", dos), f(b"YUY2", tres), f(b"YUY\0", COLA), f(b"YUY\0", dos)), (Some(false), None, Some(false), None));
        for l in [b"NV12", b"YV12", b"I420", b"M420", b"Y800", b"RGBP", b"BGR3"] { assert_eq!(f(l, COLA), None) }
        assert_eq!(super::sin_comprimir(b"YUY2"), None);
    }
    #[test]
    fn relleno_detras() {
        let j = jpeg(3000, 9);
        let mut p = vec![vec![2, 0x80]];
        p.extend(parte(&[&j[..], &[0; 700]].concat(), true, 1012, true));
        assert_eq!(monta(&mj(), &p).0, [j]);
    }
    /// Nada de lo que mande una cámara rota puede salirse del sitio ni colgar esto.
    #[test]
    fn cualquier_cosa() {
        let bueno = portatil();
        for i in 0..bueno.len() {
            camara(&bueno[..i]);
            for v in [0, 1, 2, 3, 5, 0x24, 0x7F, 0xFF] {
                let mut m = bueno.clone();
                m[i] = v;
                if let Some(v) = camara(&m) {
                    v.tamanos.iter().for_each(|t| assert!(t.tope() <= 4096 * 4096 * 2 && t.ritmo(333_333).is_some()));
                }
            }
        }
        let t = Tamano { ancho: 16, alto: 16, ..mj() };
        let (mut m, mut im, mut s) = (Montador::nuevo(&t), [0; 400], 12345u32);
        for _ in 0..200_000 {
            let mut az = || { s = s.wrapping_mul(1_103_515_245).wrapping_add(12345); (s >> 16) as u8 };
            let n = az() as usize % 70;
            let p: Vec<u8> = (0..n).map(|i| if i == 0 { az() % 16 } else { az() }).collect();
            m.paquete(&p, &mut im, |x| assert!(x.starts_with(&[0xFF, 0xD8]) && x.len() <= 512));
        }
    }
}
