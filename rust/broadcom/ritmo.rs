//! A qué velocidad se manda. Cuanto más deprisa, mejor tiene que oírse: se lleva la cuenta de cuántas llegan a cada velocidad y se
//! usa la que más datos pasa de verdad. De vez en cuando se prueba otra, por si las cosas han cambiado.
use crate::tramas::{INTENTOS, VELOCIDADES, tarda};

const N: usize = VELOCIDADES.len();
/// Cada cuánto se hacen cuentas, en milisegundos.
const VENTANA: u64 = 100;
/// Una de cada tantas tramas sirve para probar otra velocidad.
const PRUEBA: u32 = 16;
/// Con qué señal empieza a oírse cada velocidad, en dBm.
const HACE_FALTA: [i8; N] = [-92, -89, -87, -84, -84, -83, -81, -79, -76, -72, -68, -66];

#[derive(Clone, Copy, Default)]
struct Cuenta {
    intentos: u16,
    bien: u16,
    /// Cuántas de cada mil llegan.
    acierto: u16,
}
pub struct Ritmo {
    /// Las velocidades que entiende el punto de acceso (un bit cada una, por el orden de [`VELOCIDADES`]).
    valen: u16,
    c: [Cuenta; N],
    mejor: usize,
    reserva: usize,
    tramas: u32,
    probada: usize,
    hechas: u64,
}
impl Ritmo {
    pub fn nuevo(valen: u16, senal: i8) -> Ritmo {
        let valen = if valen & 0xfff == 0 { 0xfff } else { valen & 0xfff };
        let c = HACE_FALTA.map(|h| Cuenta {
            acierto: match senal as i16 - h as i16 {
                8.. => 900,
                3.. => 600,
                0.. => 300,
                _ => 50,
            },
            ..Default::default()
        });
        let mut r = Ritmo { valen, c, mejor: 0, reserva: 0, tramas: 0, probada: 0, hechas: 0 };
        r.decide();
        r
    }
    fn vale(&self, k: usize) -> bool {
        self.valen >> k & 1 != 0
    }
    /// Datos que pasarían por segundo con una de cada mil perdida o no: sirve para comparar.
    fn da(&self, k: usize, acierto: u16) -> u32 {
        if acierto < 100 { 0 } else { acierto.min(950) as u32 * 1000 / (tarda(VELOCIDADES[k], 1200) + 160) }
    }
    fn decide(&mut self) {
        let valen = (0..N).filter(|&k| self.vale(k));
        let mejor = valen.clone().max_by_key(|&k| (self.da(k, self.c[k].acierto), self.c[k].acierto, N - k)).unwrap_or(0);
        // la de reserva: la más rápida de las seguras que sea más lenta; si no hay ninguna segura, la que más llega
        let mas_lentas = valen.filter(|&k| VELOCIDADES[k] < VELOCIDADES[mejor]);
        self.reserva = mas_lentas.max_by_key(|&k| (self.c[k].acierto.min(850), self.da(k, 950), N - k)).unwrap_or(mejor);
        self.mejor = mejor;
    }
    /// La velocidad para la próxima trama, y la de reserva.
    pub fn elige(&mut self) -> [u8; 2] {
        self.tramas = self.tramas.wrapping_add(1);
        if self.tramas % PRUEBA == 0 {
            // solo las que, si llegaran todas, darían más que la mejor; y alguna vez las demás, para saber cómo están
            let da = self.da(self.mejor, self.c[self.mejor].acierto);
            let todas = self.tramas % (PRUEBA * 8) == 0;
            let otra = (1..=N).map(|d| (self.probada + d) % N).find(|&k| self.vale(k) && k != self.mejor && (todas && self.c[k].acierto >= 100 || self.da(k, 950) > da));
            if let Some(k) = otra {
                self.probada = k;
                return [VELOCIDADES[k], VELOCIDADES[self.mejor]];
            }
        }
        [VELOCIDADES[self.mejor], VELOCIDADES[self.reserva]]
    }
    /// Lo que pasó con una trama mandada a esas velocidades.
    pub fn apunta(&mut self, v: [u8; 2], veces: u8, llego: bool, ahora: u64) {
        let veces = veces.clamp(1, INTENTOS.1);
        let primeras = veces.min(INTENTOS.0);
        for (v, n, bien) in [(v[0], primeras, llego && veces <= INTENTOS.0), (v[1], veces - primeras, llego)] {
            if let Some(c) = VELOCIDADES.iter().position(|&x| x == v).map(|k| &mut self.c[k]).filter(|_| n > 0) {
                c.intentos = c.intentos.saturating_add(n as u16);
                c.bien = c.bien.saturating_add(bien as u16);
            }
        }
        if ahora.saturating_sub(self.hechas) >= VENTANA {
            self.hechas = ahora;
            for c in self.c.iter_mut().filter(|c| c.intentos > 0) {
                let ahora = (c.bien as u32 * 1000 / c.intentos as u32) as u16;
                // cuantas más se han mandado, más cuenta lo nuevo
                let peso = c.intentos.min(12);
                c.acierto = ((c.acierto as u32 * (16 - peso) as u32 + ahora as u32 * peso as u32) / 16) as u16;
                (c.intentos, c.bien) = (0, 0);
            }
            self.decide();
        }
    }
    /// La que se usa ahora.
    pub fn mejor(&self) -> u8 {
        VELOCIDADES[self.mejor]
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    struct Azar(u32);
    impl Azar {
        fn da(&mut self) -> u32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            self.0 >> 8 & 0x3ff
        }
    }
    /// Manda tramas a un sitio donde cada velocidad llega con su probabilidad (de cada 1024); da a cuál se queda.
    fn anda(r: &mut Ritmo, t: &mut u64, n: usize, llega: impl Fn(u8) -> u32) -> u8 {
        let mut a = Azar(*t as u32 | 1);
        for _ in 0..n {
            let v = r.elige();
            let mut veces = 0;
            let mut bien = false;
            while veces < INTENTOS.1 && !bien {
                bien = a.da() < llega(v[(veces >= INTENTOS.0) as usize]);
                veces += 1;
            }
            *t += 2;
            r.apunta(v, veces, bien, *t);
        }
        r.mejor()
    }
    #[test]
    fn se_acomoda() {
        let mut t = 1000;
        // cerca: empieza y sigue arriba
        let mut r = Ritmo::nuevo(0xfff, -45);
        assert_eq!(r.mejor(), 108);
        assert_eq!(anda(&mut r, &mut t, 2000, |_| 1000), 108);
        // se aleja: solo llegan hasta 24 Mbit/s
        let lejos = |v: u8| if v <= 48 { 960 } else { 60 };
        assert_eq!(anda(&mut r, &mut t, 1500, lejos), 48);
        // más lejos: solo las antiguas
        assert_eq!(anda(&mut r, &mut t, 3000, |v| if v <= 4 { 900 } else { 30 }), 4);
        // y vuelve
        assert_eq!(anda(&mut r, &mut t, 6000, |_| 1000), 108);
        // la más rápida llega la mitad de las veces: compensa la de debajo
        assert_eq!(anda(&mut r, &mut t, 6000, |v| if v == 108 { 500 } else { 1000 }), 96);
    }
    #[test]
    fn solo_las_que_valen() {
        // una red sin las antiguas
        let mut r = Ritmo::nuevo(0xff0, -88);
        let mut t = 1000;
        for _ in 0..400 {
            let v = r.elige();
            assert!(v.iter().all(|&v| VELOCIDADES[4..].contains(&v)));
            t += 3;
            r.apunta(v, 7, false, t);
        }
        // y si no dice cuáles, todas
        assert_eq!(Ritmo::nuevo(0, -40).mejor(), 108);
        let mut r = Ritmo::nuevo(1, -40);
        assert_eq!((r.elige(), r.mejor()), ([2, 2], 2));
    }
}
