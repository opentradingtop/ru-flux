//! La red: de una lista de fichas, qué probabilidad tiene cada ficha de ser la siguiente. Sirve para la familia de Llama, que
//! es la de casi todos los modelos pequeños: Llama, Mistral, SmolLM, Qwen 2, 2.5 y 3 (también la parte de texto de Qwen3-VL).
use crate::cuadrilla::Cuadrilla;
use crate::gguf::{Cabecera, Tensor};
use crate::mates::{exp, exp64, ln, raiz, reparte, seno_coseno};
use crate::pesos::{abre, por, por4, por_bytes, Entrada, Tipo};
use crate::Error;
use alloc::vec;
use alloc::vec::Vec;

/// Las clases que se saben ejecutar.
pub fn se_sabe(clase: &str) -> bool { matches!(clase, "llama" | "qwen2" | "qwen3" | "qwen3vl") }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medidas {
    pub capas: usize,
    pub ancho: usize,
    pub cabezas: usize,
    /// Grupos de cabezas que comparten lo guardado.
    pub grupos: usize,
    pub por_cabeza: usize,
    pub vocabulario: usize,
    /// Cuántas fichas admite como mucho.
    pub contexto: usize,
    eps: f32,
    base: f64,
    estira: f64,
    /// Los giros van de dos en dos números seguidos, o con las mitades separadas.
    seguidos: bool,
}
impl Medidas {
    pub fn de(c: &Cabecera) -> Result<Medidas, Error> {
        let clase = c.clase();
        if !se_sabe(clase) || c.suya("expert_count").unwrap_or(0) > 0 {
            return Err(Error::OtroTipo);
        }
        let n = |k: &str, max: i64| c.suya(k).filter(|n| (1..=max).contains(n)).map(|n| n as usize);
        let (capas, ancho, cabezas) = (n("block_count", 200).ok_or(Error::Formato)?, n("embedding_length", 1 << 15).ok_or(Error::Formato)?, n("attention.head_count", 256).ok_or(Error::Formato)?);
        // unas capas con más cabezas que otras: es otro tipo de red
        if c.suya("attention.head_count_kv.varios").is_some() || c.suya("attention.head_count.varios").is_some() {
            return Err(Error::OtroTipo);
        }
        let grupos = n("attention.head_count_kv", 256).unwrap_or(cabezas);
        let por_cabeza = n("attention.key_length", 1024).unwrap_or(ancho / cabezas);
        let voc = c.tensores.get("token_embd.weight").filter(|t| t.ancho == ancho).ok_or(Error::Formato)?.filas;
        if !cabezas.is_multiple_of(grupos) || !por_cabeza.is_multiple_of(2) || por_cabeza == 0 {
            return Err(Error::Formato);
        }
        let clave = alloc::format!("{clase}.rope.scaling.type");
        let estira = if c.texto(&clave) == "linear" { c.suya_decimal("rope.scaling.factor").filter(|f| *f > 0.0).unwrap_or(1.0) } else { 1.0 };
        Ok(Medidas {
            capas, ancho, cabezas, grupos, por_cabeza,
            vocabulario: voc,
            contexto: n("context_length", 1 << 24).unwrap_or(2048),
            eps: c.suya_decimal("attention.layer_norm_rms_epsilon").unwrap_or(1e-5) as f32,
            base: c.suya_decimal("rope.freq_base").filter(|b| *b > 1.0).unwrap_or(10000.0),
            estira,
            seguidos: clase == "llama",
        })
    }
    /// Lo que ocupa recordar cada ficha de la conversación.
    pub fn por_ficha(&self) -> usize { self.capas * self.grupos * 2 * (self.por_cabeza + self.por_cabeza.div_ceil(BLOQUE) * 4) }
    /// Lo que hace falta para trabajar, además de los pesos y de lo recordado.
    pub fn de_paso(&self) -> usize { TANDA * self.ancho * 24 + self.vocabulario * 8 + (8 << 20) }
}
/// Fichas que se calculan juntas al leer lo que escribe el usuario.
pub const TANDA: usize = 32;
/// Lo recordado va en enteros de 8 bits, con una escala cada 32.
const BLOQUE: usize = 32;

/// Una tabla de pesos.
struct Pesos { tipo: Tipo, ancho: usize, filas: usize, desde: usize, fila: usize }
struct Capa {
    norma1: Vec<f32>, norma2: Vec<f32>,
    q: Pesos, k: Pesos, v: Pesos, o: Pesos,
    bq: Vec<f32>, bk: Vec<f32>, bv: Vec<f32>, bo: Vec<f32>,
    nq: Vec<f32>, nk: Vec<f32>,
    puerta: Pesos, sube: Pesos, baja: Pesos,
}
pub struct Red<'a> {
    pub m: Medidas,
    datos: &'a [u8],
    cuadrilla: &'a Cuadrilla,
    entrada: Pesos,
    salida: Pesos,
    norma: Vec<f32>,
    capas: Vec<Capa>,
    giros: Vec<f32>,
    /// Cuántas fichas caben, y lo recordado de cada una: `[capa][grupo][ficha][por_cabeza]`.
    pub caben: usize,
    claves: Vec<i8>, valores: Vec<i8>, e_claves: Vec<f32>, e_valores: Vec<f32>,
    // de paso
    x: Vec<f32>, y: Vec<f32>, h: Vec<Entrada>, tq: Vec<f32>, tk: Vec<f32>, tv: Vec<f32>, f1: Vec<f32>, f2: Vec<f32>,
    pub puntos: Vec<f32>,
}
/// Un sitio donde escriben varios hilos a la vez, cada uno en su parte.
struct Suelto(*mut f32);
// SEGURIDAD: cada trozo de `reparte` escribe en posiciones distintas.
unsafe impl Sync for Suelto {}
impl Suelto {
    /// SEGURIDAD: `i` está dentro del vector y nadie más escribe ahí.
    #[inline]
    unsafe fn pon(&self, i: usize, v: f32) { unsafe { *self.0.add(i) = v } }
    /// SEGURIDAD: igual, para `n` seguidos.
    #[inline]
    #[allow(clippy::mut_from_ref)]
    unsafe fn trozo(&self, i: usize, n: usize) -> &mut [f32] { unsafe { core::slice::from_raw_parts_mut(self.0.add(i), n) } }
}

impl<'a> Red<'a> {
    /// `datos`: los pesos, tal como están en el archivo. `caben`: cuántas fichas se podrán recordar.
    pub fn nueva(c: &Cabecera, datos: &'a [u8], caben: usize, cuadrilla: &'a Cuadrilla) -> Result<Red<'a>, Error> {
        let m = Medidas::de(c)?;
        let tabla = |t: &Tensor, ancho: usize, filas: usize| -> Result<Pesos, Error> {
            if t.ancho != ancho || t.filas != filas || (t.desde + t.bytes) as usize > datos.len() {
                return Err(Error::Formato);
            }
            Ok(Pesos { tipo: t.tipo, ancho, filas, desde: t.desde as usize, fila: t.tipo.bytes(ancho) })
        };
        let lista = |nombre: &str, n: usize| -> Result<Vec<f32>, Error> {
            let Some(t) = c.tensores.get(nombre) else { return Ok(Vec::new()) };
            let p = tabla(t, n, 1)?;
            let mut v = vec![0.0; n];
            abre(p.tipo, &datos[p.desde..p.desde + p.fila], &mut v);
            Ok(v)
        };
        let hace_falta = |v: Vec<f32>| if v.is_empty() { Err(Error::OtroTipo) } else { Ok(v) };
        let (qn, kn) = (m.cabezas * m.por_cabeza, m.grupos * m.por_cabeza);
        let mut capas = Vec::with_capacity(m.capas);
        for i in 0..m.capas {
            let nombre = |s: &str| alloc::format!("blk.{i}.{s}");
            let una = |s: &str, ancho, filas| tabla(c.tensores.get(&nombre(s)).ok_or(Error::OtroTipo)?, ancho, filas);
            let ffn = c.tensores.get(&nombre("ffn_gate.weight")).ok_or(Error::OtroTipo)?.filas;
            capas.push(Capa {
                norma1: hace_falta(lista(&nombre("attn_norm.weight"), m.ancho)?)?,
                norma2: hace_falta(lista(&nombre("ffn_norm.weight"), m.ancho)?)?,
                q: una("attn_q.weight", m.ancho, qn)?,
                k: una("attn_k.weight", m.ancho, kn)?,
                v: una("attn_v.weight", m.ancho, kn)?,
                o: una("attn_output.weight", qn, m.ancho)?,
                bq: lista(&nombre("attn_q.bias"), qn)?,
                bk: lista(&nombre("attn_k.bias"), kn)?,
                bv: lista(&nombre("attn_v.bias"), kn)?,
                bo: lista(&nombre("attn_output.bias"), m.ancho)?,
                nq: lista(&nombre("attn_q_norm.weight"), m.por_cabeza)?,
                nk: lista(&nombre("attn_k_norm.weight"), m.por_cabeza)?,
                puerta: una("ffn_gate.weight", m.ancho, ffn)?,
                sube: una("ffn_up.weight", m.ancho, ffn)?,
                baja: una("ffn_down.weight", ffn, m.ancho)?,
            });
        }
        let ent = c.tensores.get("token_embd.weight").ok_or(Error::Formato)?;
        let mitad = m.por_cabeza / 2;
        // las de Llama 3.1 y 3.2 traen lo que hay que estirar cada giro
        let estira = lista("rope_freqs.weight", mitad)?;
        let giros = (0..mitad).map(|i| (exp64(-ln(m.base) * i as f64 / mitad as f64) / m.estira / estira.get(i).map_or(1.0, |f| (*f as f64).max(1e-3))) as f32).collect();
        let trozos = m.capas * m.grupos * caben * m.por_cabeza.div_ceil(BLOQUE);
        let ffn = capas.iter().map(|c| c.puerta.filas).max().unwrap_or(0);
        Ok(Red {
            entrada: tabla(ent, m.ancho, m.vocabulario)?,
            salida: tabla(c.tensores.get("output.weight").unwrap_or(ent), m.ancho, m.vocabulario)?,
            norma: hace_falta(lista("output_norm.weight", m.ancho)?)?,
            capas, giros, caben, datos, cuadrilla,
            claves: vec![0; m.capas * kn * caben],
            valores: vec![0; m.capas * kn * caben],
            e_claves: vec![0.0; trozos],
            e_valores: vec![0.0; trozos],
            x: vec![0.0; TANDA * m.ancho],
            y: vec![0.0; TANDA * m.ancho.max(qn)],
            h: (0..TANDA).map(|_| Entrada::default()).collect(),
            tq: vec![0.0; TANDA * qn],
            tk: vec![0.0; TANDA * kn],
            tv: vec![0.0; TANDA * kn],
            f1: vec![0.0; TANDA * ffn],
            f2: vec![0.0; TANDA * ffn],
            puntos: vec![0.0; m.vocabulario],
            m,
        })
    }

    /// Lee `f` (no más de `TANDA`), que van detrás de las `antes` que ya se han leído. Si `quiere`, deja en `puntos` lo que
    /// puntúa cada ficha para ir después de la última. `late` se llama en cada capa, para que la ventana siga viva; si dice que
    /// no, se deja a medias y es como si no se hubieran leído.
    pub fn lee(&mut self, f: &[u32], antes: usize, quiere: bool, late: &mut dyn FnMut() -> bool) -> bool {
        let (m, n) = (self.m, f.len());
        assert!(n > 0 && n <= TANDA && antes + n <= self.caben);
        let (a, d) = (m.ancho, m.por_cabeza);
        for (f, x) in f.iter().zip(self.x.chunks_exact_mut(a)) {
            let i = (*f as usize).min(m.vocabulario - 1);
            let p = &self.entrada;
            abre(p.tipo, &self.datos[p.desde + i * p.fila..][..p.fila], x);
        }
        for (ic, c) in self.capas.iter().enumerate() {
            if !late() {
                return false;
            }
            norma(&self.x[..n * a], &c.norma1, m.eps, &mut self.h);
            multiplica(self.cuadrilla, self.datos, &c.q, &self.h[..n], &c.bq, &mut self.tq);
            multiplica(self.cuadrilla, self.datos, &c.k, &self.h[..n], &c.bk, &mut self.tk);
            multiplica(self.cuadrilla, self.datos, &c.v, &self.h[..n], &c.bv, &mut self.tv);
            let por_ficha = |v: &mut [f32], cabezas: usize, normas: &[f32]| for (t, v) in v.chunks_exact_mut(cabezas * d).take(n).enumerate() {
                for v in v.chunks_exact_mut(d) {
                    if !normas.is_empty() {
                        normaliza(v, normas, m.eps);
                    }
                    gira(v, (antes + t) as f32, &self.giros, m.seguidos);
                }
            };
            por_ficha(&mut self.tq, m.cabezas, &c.nq);
            por_ficha(&mut self.tk, m.grupos, &c.nk);
            // recordar las claves y los valores de estas fichas
            let bl = d.div_ceil(BLOQUE);
            for t in 0..n {
                for g in 0..m.grupos {
                    let i = (ic * m.grupos + g) * self.caben + antes + t;
                    let de = (t * m.grupos + g) * d;
                    guarda(&self.tk[de..de + d], &mut self.claves[i * d..][..d], &mut self.e_claves[i * bl..][..bl]);
                    guarda(&self.tv[de..de + d], &mut self.valores[i * d..][..d], &mut self.e_valores[i * bl..][..bl]);
                }
            }
            // a qué fichas de antes atiende cada una, con cada cabeza
            let y = Suelto(self.y.as_mut_ptr());
            let (tq, claves, valores, ek, ev, caben) = (&self.tq, &self.claves, &self.valores, &self.e_claves, &self.e_valores, self.caben);
            let menos = 1.0 / raiz(d as f32);
            self.cuadrilla.reparte(n * m.cabezas, if antes + n > 64 { 1 } else { 4 }, &|ini, fin| {
                let mut w: Vec<f32> = Vec::with_capacity(antes + n);
                let mut q8 = vec![0i8; d];
                let mut eq = vec![0f32; bl];
                for i in ini..fin {
                    let (t, cab) = (i / m.cabezas, i % m.cabezas);
                    let q = &tq[(t * m.cabezas + cab) * d..][..d];
                    guarda(q, &mut q8, &mut eq);
                    let base = (ic * m.grupos + cab * m.grupos / m.cabezas) * caben;
                    let hasta = antes + t + 1;
                    w.clear();
                    w.extend(claves[base * d..][..hasta * d].chunks_exact(d).zip(ek[base * bl..][..hasta * bl].chunks_exact(bl)).map(|(k, e)| {
                        let mut s = 0.0;
                        for (((k, q), e), eq) in k.chunks(BLOQUE).zip(q8.chunks(BLOQUE)).zip(e).zip(&eq) {
                            s += por_bytes(k, q) as f32 * e * eq;
                        }
                        s * menos
                    }));
                    reparte(&mut w);
                    // SEGURIDAD: cada ficha y cabeza tiene su trozo, dentro de `y` (TANDA * cabezas * d).
                    let o = unsafe { y.trozo(i * d, d) };
                    o.fill(0.0);
                    for ((v, e), w) in valores[base * d..][..hasta * d].chunks_exact(d).zip(ev[base * bl..][..hasta * bl].chunks_exact(bl)).zip(&w) {
                        if *w < 1e-7 {
                            continue;
                        }
                        for ((v, o), e) in v.chunks(BLOQUE).zip(o.chunks_mut(BLOQUE)).zip(e) {
                            let e = e * w;
                            for (v, o) in v.iter().zip(o) {
                                *o += *v as f32 * e;
                            }
                        }
                    }
                }
            });
            for (y, h) in self.y.chunks_exact(m.cabezas * d).zip(&mut self.h[..n]) {
                h.pon(y);
            }
            multiplica(self.cuadrilla, self.datos, &c.o, &self.h[..n], &c.bo, &mut self.y);
            self.x[..n * a].iter_mut().zip(&self.y).for_each(|(x, y)| *x += y);
            // y pensar cada una por su cuenta
            norma(&self.x[..n * a], &c.norma2, m.eps, &mut self.h);
            multiplica(self.cuadrilla, self.datos, &c.puerta, &self.h[..n], &[], &mut self.f1);
            multiplica(self.cuadrilla, self.datos, &c.sube, &self.h[..n], &[], &mut self.f2);
            let nf = c.puerta.filas;
            for t in 0..n {
                let (f1, f2) = (&mut self.f1[t * nf..][..nf], &self.f2[t * nf..][..nf]);
                f1.iter_mut().zip(f2).for_each(|(a, b)| *a = *a / (1.0 + exp(-*a)) * b);
                self.h[t].pon(f1);
            }
            multiplica(self.cuadrilla, self.datos, &c.baja, &self.h[..n], &[], &mut self.y);
            self.x[..n * a].iter_mut().zip(&self.y).for_each(|(x, y)| *x += y);
        }
        if quiere {
            norma(&self.x[(n - 1) * a..n * a], &self.norma, m.eps, &mut self.h);
            multiplica(self.cuadrilla, self.datos, &self.salida, &self.h[..1], &[], &mut self.puntos);
        }
        true
    }
}
fn normaliza(v: &mut [f32], pesos: &[f32], eps: f32) {
    let s = 1.0 / raiz(v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32 + eps);
    v.iter_mut().zip(pesos).for_each(|(x, w)| *x *= s * w);
}
fn norma(x: &[f32], pesos: &[f32], eps: f32, h: &mut [Entrada]) {
    let mut v = vec![0.0; pesos.len()];
    for (x, h) in x.chunks_exact(pesos.len()).zip(h) {
        v.copy_from_slice(x);
        normaliza(&mut v, pesos, eps);
        h.pon(&v);
    }
}
/// La posición de cada ficha se dice girando sus números de dos en dos.
fn gira(v: &mut [f32], pos: f32, giros: &[f32], seguidos: bool) {
    let n = giros.len();
    for (i, g) in giros.iter().enumerate() {
        let (s, c) = seno_coseno((pos * g) as f64);
        let (a, b) = if seguidos { (2 * i, 2 * i + 1) } else { (i, i + n) };
        (v[a], v[b]) = (v[a] * c - v[b] * s, v[a] * s + v[b] * c);
    }
}
fn guarda(v: &[f32], q: &mut [i8], e: &mut [f32]) {
    for ((v, q), e) in v.chunks(BLOQUE).zip(q.chunks_mut(BLOQUE)).zip(e) {
        let mayor = v.iter().fold(0f32, |m, x| m.max(x.abs()));
        *e = mayor / 127.0;
        let inv = if mayor > 0.0 { 127.0 / mayor } else { 0.0 };
        v.iter().zip(q).for_each(|(v, q)| *q = (v * inv + if *v < 0.0 { -0.5 } else { 0.5 }) as i32 as i8);
    }
}
/// `o[ficha][fila] = pesos[fila] · h[ficha] + b[fila]`, repartido por filas.
fn multiplica(cu: &Cuadrilla, datos: &[u8], p: &Pesos, h: &[Entrada], b: &[f32], o: &mut [f32]) {
    assert!(o.len() >= h.len() * p.filas && h.iter().all(|h| h.f.len() == p.ancho));
    let s = Suelto(o.as_mut_ptr());
    let datos = &datos[p.desde..p.desde + p.filas * p.fila];
    cu.reparte(p.filas, (p.filas / (cu.hilos() * 8)).clamp(8, 512), &|ini, fin| {
        for (i, f) in (ini..fin).zip(datos[ini * p.fila..fin * p.fila].chunks_exact(p.fila)) {
            let b = b.get(i).copied().unwrap_or(0.0);
            let pon = |t: usize, v: f32| {
                // SEGURIDAD: `t * filas + i` está dentro (se ha comprobado arriba) y esta fila solo la hace este hilo.
                unsafe { s.pon(t * p.filas + i, v + b) }
            };
            let (de4, resto) = h.as_chunks::<4>();
            for (k, h) in de4.iter().enumerate() {
                por4(p.tipo, f, h.each_ref()).into_iter().enumerate().for_each(|(j, v)| pon(4 * k + j, v));
            }
            for (k, h) in resto.iter().enumerate() {
                pon(4 * de4.len() + k, por(p.tipo, f, h));
            }
        }
    });
}
