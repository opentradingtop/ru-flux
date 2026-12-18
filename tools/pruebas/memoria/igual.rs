//! Las mismas peticiones de páginas, al azar, al reparto en C y al de Rust: tienen que dar las mismas.
use ru_memoria::Paginas;
#[link(name = "memoria_c", kind = "static")]
unsafe extern "C" {
    safe fn c_inicio(tope: u64);
    safe fn pmm_alloc() -> u64;
    safe fn pmm_free(a: u64);
    safe fn pmm_alloc_contig_al(n: u64, limite: u64, multiplo: u64) -> u64;
    safe fn pmm_free_pages() -> u64;
}
struct Azar(u64);
impl Azar { fn n(&mut self, m: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 % m } }

#[test]
fn igual_que_en_c() {
    for semilla in 1..=60u64 {
        let mut r = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let tope = 300 + r.n(6000) as usize;
        let mut m = vec![0u64; tope.div_ceil(64)];
        let mut p = Paginas::nuevas(&mut m, tope);
        c_inicio(tope as u64);
        for i in 0..tope {
            if r.n(20) != 0 { p.suelta(i); pmm_free((i as u64) << 12); }
        }
        let mut mias: Vec<usize> = vec![];
        for paso in 0..4000 {
            let sitio = format!("semilla {semilla} paso {paso}");
            match r.n(if paso / 500 % 2 == 0 { 6 } else { 14 }) {
                0..=3 => {
                    let (a, b) = (p.pide(), pmm_alloc());
                    assert_eq!(a.unwrap_or(0) as u64, b >> 12, "{sitio}");
                    mias.extend(a);
                }
                4 | 5 => {
                    let (n, al) = (1 + r.n(40), [1, 1, 2, 8, 16, 512][r.n(6) as usize]);
                    let lim = if r.n(3) == 0 { r.n(tope as u64 + 500) + 1 } else { 0 };
                    let a = p.pide_seguidas(n as usize, if lim == 0 { usize::MAX } else { lim as usize }, al as usize);
                    assert_eq!(a.unwrap_or(0) as u64, pmm_alloc_contig_al(n, lim << 12, al) >> 12, "{sitio}: {n} por debajo de {lim}, multiplo de {al}");
                    if let Some(a) = a { mias.extend(a..a + n as usize); }
                }
                _ => {
                    // alguna ya libre o que no existe, para ver que no pasa nada
                    let q = if mias.is_empty() || r.n(50) == 0 { r.n(tope as u64 + 50) as usize } else { let k = r.n(mias.len() as u64) as usize; mias.swap_remove(k) };
                    p.suelta(q);
                    pmm_free((q as u64) << 12);
                }
            }
            assert_eq!(p.libres() as u64, pmm_free_pages(), "{sitio}");
        }
    }
}
