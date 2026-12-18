//! Redondeos y raíz cuadrada: sin la biblioteca estándar, `core` no los trae.
pub trait Mates: Copy {
    fn suelo(self) -> Self;
    fn techo(self) -> Self;
    fn redondo(self) -> Self;
    fn raiz(self) -> Self;
}
impl Mates for f32 {
    fn suelo(self) -> f32 {
        if !(self.abs() < 8_388_608.0) {
            return self;
        }
        let t = self as i32 as f32;
        if t > self { t - 1.0 } else { t }
    }
    fn techo(self) -> f32 {
        if !(self.abs() < 8_388_608.0) {
            return self;
        }
        let t = self as i32 as f32;
        if t < self { t + 1.0 } else { t }
    }
    fn redondo(self) -> f32 { if self < 0.0 { -(-self).redondo() } else { (self + 0.5).suelo() } }
    fn raiz(self) -> f32 {
        if !(self > 0.0) {
            return 0.0;
        }
        let mut x = f32::from_bits((self.to_bits() >> 1) + 0x1fbd_1df5);
        for _ in 0..4 {
            x = 0.5 * (x + self / x);
        }
        x
    }
}
