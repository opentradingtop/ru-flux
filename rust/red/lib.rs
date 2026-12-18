//! La red del equipo, contada como la cuenta Linux: qué interfaces hay, con qué dirección y por dónde se sale. Lo preguntan los programas
//! de Linux por dos caminos, las órdenes `SIOCGIF…` y los mensajes de «netlink»; Firefox, para las videollamadas. Solo se puede mirar,
//! y la dirección física de la tarjeta (la MAC, que identifica al equipo) no se cuenta. Sin `unsafe` y con pruebas en el Mac.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

/// Cómo está la red. Las direcciones, byte a byte tal como van por el cable; a cero si no hay.
#[derive(Clone, Copy, Default, Debug)]
pub struct Red { pub ip: [u8; 4], pub mascara: [u8; 4], pub puerta: [u8; 4], pub cable: bool }
/// Una de las dos interfaces: la de dentro y la de fuera.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Cara { num: u32, nombre: &'static [u8], ip: [u8; 4], mascara: [u8; 4], rasgos: u32, clase: u16, mtu: u32 }
pub const E_NODEV: i64 = -19;
const E_INVAL: i64 = -22;
const E_NOTTY: i64 = -25;
const E_OPNOTSUPP: i32 = -95;
const E_ADDRNOTAVAIL: i64 = -99;

impl Red {
    fn caras(&self) -> [Cara; 2] {
        [
            // encendida, en marcha, hacia dentro
            Cara { num: 1, nombre: b"lo", ip: [127, 0, 0, 1], mascara: [255, 0, 0, 0], rasgos: 0x1_0049, clase: 772, mtu: 65536 },
            // encendida, con difusión y multidifusión, y en marcha si hay cable
            Cara { num: 2, nombre: b"eth0", ip: self.ip, mascara: self.mascara, rasgos: 0x1003 | if self.cable { 0x1_0040 } else { 0 }, clase: 1, mtu: 1500 },
        ]
    }
    fn con_ip(&self) -> impl Iterator<Item = Cara> { self.caras().into_iter().filter(|c| c.ip != [0; 4]) }
}
impl Cara {
    fn difusion(&self) -> [u8; 4] { core::array::from_fn(|i| self.ip[i] | !self.mascara[i]) }
    fn largo(&self) -> u8 { u32::from_be_bytes(self.mascara).leading_ones() as u8 }
    /// Para quién vale la dirección: para todos, para el cable o para dentro.
    fn alcance(&self) -> u8 { if self.num == 1 { 254 } else if self.ip[..2] == [169, 254] { 253 } else { 0 } }
}

/// Lo que ocupa la ficha de una interfaz en las órdenes (`struct ifreq`): el nombre y un dato.
pub type Ficha = [u8; 40];
fn pon_direccion(b: &mut Ficha, ip: [u8; 4]) {
    b[16..32].fill(0);
    b[16] = 2;
    b[20..24].copy_from_slice(&ip);
}
fn pon_nombre(b: &mut Ficha, c: &Cara) {
    b[..16].fill(0);
    b[..c.nombre.len()].copy_from_slice(c.nombre);
}
/// Una orden sobre la ficha `b`.
pub fn ordena(que: u32, b: &mut Ficha, red: &Red) -> Result<(), i64> {
    let caras = red.caras();
    let dato = |b: &mut Ficha, v: u32| b[16..20].copy_from_slice(&v.to_le_bytes());
    if que == 0x8910 {
        // el nombre, por el número
        let n = u32::from_le_bytes([b[16], b[17], b[18], b[19]]);
        pon_nombre(b, caras.iter().find(|c| c.num == n).ok_or(E_NODEV)?);
        return Ok(());
    }
    let nombre = b[..16].split(|c| *c == 0).next().unwrap_or(&[]);
    let c = caras.iter().find(|c| c.nombre == nombre).ok_or(E_NODEV)?;
    let ip = if c.ip == [0; 4] { Err(E_ADDRNOTAVAIL) } else { Ok(c.ip) };
    match que {
        0x8913 => b[16..18].copy_from_slice(&(c.rasgos as u16).to_le_bytes()),
        0x8915 => pon_direccion(b, ip?),
        0x8919 => pon_direccion(b, ip.map(|_| c.difusion())?),
        0x891B => pon_direccion(b, ip.map(|_| c.mascara)?),
        0x8921 => dato(b, c.mtu),
        0x8933 => dato(b, c.num),
        0x8900..=0x89FF => return Err(E_NODEV),
        _ => return Err(E_NOTTY),
    }
    Ok(())
}
/// Las fichas de las que tienen dirección, para `SIOCGIFCONF`.
pub fn lista(red: &Red) -> impl Iterator<Item = Ficha> {
    red.con_ip().map(|c| {
        let mut b = [0; 40];
        pon_nombre(&mut b, &c);
        pon_direccion(&mut b, c.ip);
        b
    })
}

/// Donde se escribe la respuesta. Si no cabe, el mensaje entero se queda fuera.
struct Hoja<'a> { b: &'a mut [u8], n: usize }
/// De quién es la pregunta: se repite en cada respuesta.
#[derive(Clone, Copy)]
struct Vuelta { orden: u32, quien: u32, varios: bool }
impl Hoja<'_> {
    fn pon(&mut self, v: &[u8]) -> Option<()> {
        self.b.get_mut(self.n..self.n + v.len())?.copy_from_slice(v);
        self.n += v.len();
        let hueco = self.n.next_multiple_of(4);
        self.b.get_mut(self.n..hueco)?.fill(0);
        self.n = hueco;
        Some(())
    }
    fn dato(&mut self, tipo: u16, v: &[u8]) -> Option<()> {
        let [a, b] = (v.len() as u16 + 4).to_le_bytes();
        let [c, d] = tipo.to_le_bytes();
        self.pon(&[a, b, c, d])?;
        self.pon(v)
    }
    fn mensaje(&mut self, tipo: u16, v: Vuelta, llena: impl FnOnce(&mut Self) -> Option<()>) {
        let de = self.n;
        let mut cabeza = [0; 16];
        cabeza[4..6].copy_from_slice(&tipo.to_le_bytes());
        cabeza[6] = (v.varios as u8) << 1;
        cabeza[8..12].copy_from_slice(&v.orden.to_le_bytes());
        cabeza[12..].copy_from_slice(&v.quien.to_le_bytes());
        if self.pon(&cabeza).and_then(|_| llena(self)).is_none() {
            self.n = de;
            return;
        }
        let l = (self.n - de) as u32;
        self.b[de..de + 4].copy_from_slice(&l.to_le_bytes());
    }
    fn interfaz(&mut self, c: &Cara, v: Vuelta) {
        self.mensaje(16, v, |h| {
            let [a, b] = c.clase.to_le_bytes();
            h.pon(&[0, 0, a, b])?;
            h.pon(&c.num.to_le_bytes())?;
            h.pon(&c.rasgos.to_le_bytes())?;
            h.pon(&[0; 4])?;
            h.nombre(3, c)?;
            h.dato(4, &c.mtu.to_le_bytes())
        })
    }
    /// Los nombres van acabados en cero.
    fn nombre(&mut self, tipo: u16, c: &Cara) -> Option<()> {
        let mut b = [0; 16];
        b[..c.nombre.len()].copy_from_slice(c.nombre);
        self.dato(tipo, &b[..c.nombre.len() + 1])
    }
    fn direccion(&mut self, c: &Cara, v: Vuelta) {
        self.mensaje(20, v, |h| {
            h.pon(&[2, c.largo(), 0x80, c.alcance()])?;
            h.pon(&c.num.to_le_bytes())?;
            h.dato(1, &c.ip)?;
            h.dato(2, &c.ip)?;
            if c.num != 1 {
                h.dato(4, &c.difusion())?;
            }
            h.nombre(3, c)
        })
    }
    /// Por dónde se va a la red de `c` o, con `puerta`, a todas las demás.
    fn camino(&mut self, c: &Cara, puerta: Option<[u8; 4]>, v: Vuelta) {
        self.mensaje(24, v, |h| {
            let alcance = if puerta.is_some() { 0 } else { 253 };
            h.pon(&[2, if puerta.is_some() { 0 } else { c.largo() }, 0, 0, 254, 2, alcance, 1])?;
            h.pon(&[0; 4])?;
            match puerta {
                Some(p) => h.dato(5, &p)?,
                None => h.dato(1, &core::array::from_fn::<u8, 4, _>(|i| c.ip[i] & c.mascara[i]))?,
            }
            h.dato(4, &c.num.to_le_bytes())
        })
    }
    /// 0: hecho.
    fn fallo(&mut self, e: i32, pregunta: &[u8], v: Vuelta) {
        self.mensaje(2, v, |h| {
            h.pon(&e.to_le_bytes())?;
            h.pon(&pregunta[..16])
        })
    }
}
/// Responde en `sal` a las preguntas de netlink que hay en `pet`; `quien` es el número de quien pregunta. Da lo que ocupa.
pub fn responde(mut pet: &[u8], quien: u32, red: &Red, sal: &mut [u8]) -> usize {
    let mut h = Hoja { b: sal, n: 0 };
    let num = |b: &[u8]| b.first_chunk().map_or(0, |b| u32::from_le_bytes(*b));
    while pet.len() >= 16 {
        let l = num(pet) as usize;
        let Some(uno) = pet.get(..l).filter(|_| l >= 16) else { break };
        pet = pet.get(l.next_multiple_of(4)..).unwrap_or(&[]);
        let (tipo, pide, cuerpo) = (u16::from_le_bytes([uno[4], uno[5]]), u16::from_le_bytes([uno[6], uno[7]]), &uno[16..]);
        let todas = pide & 0x300 != 0;
        let v = Vuelta { orden: num(&uno[8..]), quien, varios: todas };
        // de qué familia: la 4 de Internet o la que sea. De la 6 no hay
        let nuestra = matches!(cuerpo.first(), None | Some(0 | 2));
        match tipo {
            18 if todas => red.caras().iter().for_each(|c| h.interfaz(c, v)),
            22 if todas => red.con_ip().filter(|_| nuestra).for_each(|c| h.direccion(&c, v)),
            26 if todas => {
                for c in red.con_ip().filter(|c| nuestra && c.num != 1) {
                    if red.puerta != [0; 4] {
                        h.camino(&c, Some(red.puerta), v);
                    }
                    h.camino(&c, None, v);
                }
            }
            18 => match red.caras().iter().find(|c| cuerpo.len() >= 8 && c.num == num(&cuerpo[4..])) {
                Some(c) => h.interfaz(c, v),
                None => { h.fallo(E_NODEV as i32, uno, v); continue }
            },
            // 2 y 3 son respuestas, y por debajo de 16 no hay preguntas: se dejan pasar
            0..16 => continue,
            _ => { h.fallo(E_OPNOTSUPP, uno, v); continue }
        }
        if todas {
            h.mensaje(3, v, |h| h.pon(&[0; 4]));
        } else if pide & 4 != 0 {
            h.fallo(0, uno, v);
        }
    }
    h.n
}
/// Lo que hay que dar a quien se apunta a los avisos (`grupos`). No se dan: un programa que los espere creería que nunca cambia nada.
pub fn se_apunta(grupos: u32) -> i64 { if grupos == 0 { 0 } else { -1 } }
/// Comprueba la dirección con la que se ata un socket de netlink: da sus grupos.
pub fn ata(b: &[u8]) -> Result<u32, i64> {
    match b.first_chunk::<12>() {
        Some(b) if b[..2] == [16, 0] => Ok(u32::from_le_bytes([b[8], b[9], b[10], b[11]])),
        _ => Err(E_INVAL),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const RED: Red = Red { ip: [192, 168, 1, 37], mascara: [255, 255, 255, 0], puerta: [192, 168, 1, 1], cable: true };
    fn pide(tipo: u16, rasgos: u16, cuerpo: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend((16 + cuerpo.len() as u32).to_le_bytes());
        b.extend(tipo.to_le_bytes());
        b.extend((rasgos | 1).to_le_bytes());
        b.extend(77u32.to_le_bytes());
        b.extend([0; 4]);
        b.extend(cuerpo);
        b
    }
    /// Los mensajes de una respuesta: tipo y cuerpo. De paso se mira que estén bien formados.
    fn parte(mut b: &[u8]) -> Vec<(u16, Vec<u8>)> {
        let mut v = Vec::new();
        while !b.is_empty() {
            let l = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
            assert!(l >= 16 && l % 4 == 0 && l <= b.len());
            assert_eq!((u32::from_le_bytes(b[8..12].try_into().unwrap()), u32::from_le_bytes(b[12..16].try_into().unwrap())), (77, 9));
            v.push((u16::from_le_bytes([b[4], b[5]]), b[16..l].to_vec()));
            b = &b[l..];
        }
        v
    }
    fn datos(mut b: &[u8]) -> Vec<(u16, Vec<u8>)> {
        let mut v = Vec::new();
        while b.len() >= 4 {
            let l = u16::from_le_bytes([b[0], b[1]]) as usize;
            v.push((u16::from_le_bytes([b[2], b[3]]), b[4..l].to_vec()));
            b = &b[l.next_multiple_of(4)..];
        }
        assert!(b.is_empty());
        v
    }
    fn di(pet: &[u8], red: &Red) -> Vec<(u16, Vec<u8>)> {
        let mut o = [0xAA; 1024];
        let n = responde(pet, 9, red, &mut o);
        parte(&o[..n])
    }
    #[test]
    fn direcciones() {
        let v = di(&pide(22, 0x300, &[0; 8]), &RED);
        assert_eq!(v.iter().map(|m| m.0).collect::<Vec<_>>(), [20, 20, 3]);
        assert_eq!(v[0].1[..8], [2, 8, 0x80, 254, 1, 0, 0, 0]);
        assert_eq!(v[1].1[..8], [2, 24, 0x80, 0, 2, 0, 0, 0]);
        assert_eq!(datos(&v[1].1[8..]), [(1, vec![192, 168, 1, 37]), (2, vec![192, 168, 1, 37]), (4, vec![192, 168, 1, 255]), (3, b"eth0\0".to_vec())]);
        assert_eq!(v[2].1, [0; 4]);
        // sin red queda la de dentro; de la versión 6 no hay ninguna
        assert_eq!(di(&pide(22, 0x100, &[0]), &Red::default()).len(), 2);
        assert_eq!(di(&pide(22, 0x300, &[10]), &RED).iter().map(|m| m.0).collect::<Vec<_>>(), [3]);
    }
    #[test]
    fn interfaces_y_caminos() {
        let v = di(&pide(18, 0x300, &[0; 16]), &RED);
        assert_eq!(v.iter().map(|m| m.0).collect::<Vec<_>>(), [16, 16, 3]);
        assert_eq!(datos(&v[1].1[16..]), [(3, b"eth0\0".to_vec()), (4, 1500u32.to_le_bytes().to_vec())]);
        let mut una = [0; 16];
        una[4] = 1;
        let v = di(&pide(18, 4, &una), &RED);
        assert_eq!((v.len(), v[0].0, v[1].0, &v[1].1[..4]), (2, 16, 2, &[0; 4][..]));
        una[4] = 7;
        assert_eq!(di(&pide(18, 0, &una), &RED)[0].1[..4], (-19i32).to_le_bytes());
        let v = di(&pide(26, 0x300, &[0; 12]), &RED);
        assert_eq!(v.iter().map(|m| m.0).collect::<Vec<_>>(), [24, 24, 3]);
        assert_eq!(datos(&v[0].1[12..]), [(5, vec![192, 168, 1, 1]), (4, vec![2, 0, 0, 0])]);
        assert_eq!((v[1].1[1], datos(&v[1].1[12..])), (24, vec![(1, vec![192, 168, 1, 0]), (4, vec![2, 0, 0, 0])]));
    }
    #[test]
    fn lo_raro() {
        // cambiar algo no se puede; lo mal hecho no responde, y si no cabe no se escribe a medias
        assert_eq!(di(&pide(20, 4, &[0; 8]), &RED)[0].1[..4], (-95i32).to_le_bytes());
        for b in [&[][..], &[1; 15], &[255; 40], &[0; 16], &[16, 0, 0, 0]] {
            assert_eq!(responde(b, 9, &RED, &mut [0; 1024]), 0);
        }
        let mut doble = pide(22, 0x300, &[0]);
        doble.resize(20, 0);
        doble.extend(pide(18, 0x300, &[0; 16]));
        assert_eq!(di(&doble, &RED).len(), 6);
        for n in 0..300 {
            let mut o = vec![0; n];
            let k = responde(&doble, 9, &RED, &mut o);
            parte(&o[..k]);
        }
        assert_eq!((ata(&[16, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0]), ata(&[2; 16]), ata(&[16, 0]), se_apunta(0), se_apunta(5)), (Ok(5), Err(-22), Err(-22), 0, -1));
    }
    #[test]
    fn ordenes() {
        let ficha = |n: &[u8]| { let mut b = [0; 40]; b[..n.len()].copy_from_slice(n); b };
        let mira = |que, n: &[u8], red: &Red| { let mut b = ficha(n); ordena(que, &mut b, red).map(|_| b[16..24].to_vec()) };
        assert_eq!(mira(0x8915, b"eth0", &RED), Ok(vec![2, 0, 0, 0, 192, 168, 1, 37]));
        assert_eq!(mira(0x8919, b"eth0", &RED).unwrap()[4..], [192, 168, 1, 255]);
        assert_eq!(mira(0x891B, b"lo", &RED).unwrap()[4..], [255, 0, 0, 0]);
        assert_eq!(mira(0x8913, b"eth0", &RED).unwrap()[..2], [0x43, 0x10]);
        assert_eq!(mira(0x8913, b"eth0", &Red::default()).unwrap()[..2], [0x03, 0x10]);
        assert_eq!(mira(0x8933, b"eth0", &RED).unwrap()[..4], [2, 0, 0, 0]);
        assert_eq!((mira(0x8915, b"eth0", &Red::default()), mira(0x8915, b"wlan0", &RED), mira(0x8927, b"eth0", &RED), mira(0x8946, b"eth0", &RED), mira(0x1234, b"lo", &RED)), (Err(-99), Err(-19), Err(-19), Err(-19), Err(-25)));
        let mut b = ficha(&[0; 16]);
        b[16] = 2;
        assert_eq!((ordena(0x8910, &mut b, &RED), &b[..5]), (Ok(()), &b"eth0\0"[..]));
        b[16] = 3;
        assert_eq!(ordena(0x8910, &mut b, &RED), Err(-19));
        assert_eq!((lista(&RED).count(), lista(&Red::default()).count()), (2, 1));
    }
}
