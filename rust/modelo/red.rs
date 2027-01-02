//! La red: de una lista de fichas, qué probabilidad tiene cada ficha de ser la siguiente. Sirve para la familia de Llama, que
//! es la de casi todos los modelos pequeños: Llama, Mistral, SmolLM, Qwen 2, 2.5 y 3 (también la parte de texto de Qwen3-VL).
//! Y para los de expertos de esa familia (Mixtral, Qwen 3 MoE) y GPT-OSS: cada capa tiene muchas redes pequeñas, los expertos, y
//! a cada ficha le contestan solo unas pocas. Ocupan mucho, pero para cada palabra se lee solo una parte.
use crate::cuadrilla::Cuadrilla;
use crate::gguf::{Cabecera, Tensor};
use crate::mates::{exp, exp64, ln, raiz, reparte, seno_coseno};
use crate::pesos::{a_tramos, abre, por, por4, por_tramos, suma_tramos, Entrada, Tipo, TRAMO};
use crate::Error;
use alloc::vec;
use alloc::vec::Vec;

/// Las clases que se saben ejecutar.
pub fn se_sabe(clase: &str) -> bool { matches!(clase, "llama" | "qwen2" | "qwen3" | "qwen3vl" | "qwen3moe" | "gpt-oss") }

/// Cómo se alarga el contexto en GPT-OSS (YaRN): los giros rápidos se dejan como estaban y los lentos se estiran.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Yarn { factor: f64, antes: f64, rapidos: f64, lentos: f64 }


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
    /// Cuántos expertos hay en cada capa y cuántos contestan a cada ficha. 0 si no los hay.
    pub expertos: usize,
    pub contestan: usize,
    /// Las capas pares solo ven estas últimas fichas. 0: todas lo ven todo.
    ventana: usize,
    yarn: Option<Yarn>,
    gpt_oss: bool,
    /// Bytes de pesos que se leen para decir cada ficha. 0: el archivo entero.
    pub por_palabra: u64,
}
impl Medidas {
    pub fn de(c: &Cabecera) -> Result<Medidas, Error> {
        let clase = c.clase();
        if !se_sabe(clase) {
            return Err(Error::OtroTipo);
        }
        let gpt_oss = clase == "gpt-oss";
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
        let expertos = match c.suya("expert_count").unwrap_or(0) {
            0 => 0,
            n @ 1..=1024 => n as usize,
            _ => return Err(Error::Formato),
        };
        let contestan = if expertos == 0 { 0 } else { n("expert_used_count", expertos as i64).ok_or(Error::Formato)? };
        // de los expertos se lee solo la parte que contesta; de la tabla de entrada, si no es también la de salida, una fila
        let por_palabra = if expertos == 0 { 0 } else {
            let junta = !c.tensores.contains_key("output.weight");
            c.tensores.iter().map(|(k, t)| if k.contains("_exps.") { t.bytes / expertos as u64 * contestan as u64 } else if k == "token_embd.weight" && !junta { 0 } else { t.bytes }).sum()
        };
        let clave = alloc::format!("{clase}.rope.scaling.type");
        let yarn = if gpt_oss && c.texto(&clave) == "yarn" {
            let d = |k: &str, si_no: f64| c.suya_decimal(k).filter(|x| *x > 0.0).unwrap_or(si_no);
            Some(Yarn { factor: d("rope.scaling.factor", 1.0).max(1.0), antes: d("rope.scaling.original_context_length", 4096.0), rapidos: d("rope.scaling.yarn_beta_fast", 32.0), lentos: d("rope.scaling.yarn_beta_slow", 1.0) })
        } else { None };
        let estira = if c.texto(&clave) == "linear" { c.suya_decimal("rope.scaling.factor").filter(|f| *f > 0.0).unwrap_or(1.0) } else { 1.0 };
        Ok(Medidas {
            capas, ancho, cabezas, grupos, por_cabeza,
            vocabulario: voc,
            contexto: n("context_length", 1 << 24).unwrap_or(2048),
            eps: c.suya_decimal("attention.layer_norm_rms_epsilon").unwrap_or(1e-5) as f32,
            base: c.suya_decimal("rope.freq_base").filter(|b| *b > 1.0).unwrap_or(10000.0),
            estira,
            seguidos: clase == "llama",
            expertos, contestan, yarn, gpt_oss, por_palabra,
            ventana: if gpt_oss { n("attention.sliding_window", 1 << 24).unwrap_or(0) } else { 0 },
        })
    }
    /// Lo que ocupa recordar cada ficha de la conversación.
    pub fn por_ficha(&self) -> usize { self.capas * self.grupos * 2 * (self.por_cabeza + self.por_cabeza.div_ceil(TRAMO) * 4) }
    /// Lo que hace falta para trabajar, además de los pesos y de lo recordado.
    pub fn de_paso(&self) -> usize { TANDA * self.ancho * 24 + self.vocabulario * 8 + (8 << 20) }
}
/// Fichas que se calculan juntas al leer lo que escribe el usuario.
pub const TANDA: usize = 32;

/// Una tabla de pesos.
#[derive(Clone, Copy)]
struct Pesos { tipo: Tipo, ancho: usize, filas: usize, desde: usize, fila: usize }
impl Pesos {
    /// Las de los expertos van seguidas: la del experto `e`.
    fn de(mut self, e: usize) -> Pesos {
        self.desde += e * self.filas * self.fila;
        self
    }
    /// Una fila, en números normales.
    fn fila(&self, datos: &[u8], i: usize) -> Vec<f32> {
        let mut v = vec![0.0; self.ancho];
        abre(self.tipo, &datos[self.desde + i * self.fila..][..self.fila], &mut v);
        v
    }
}
/// Lo que tienen de más las capas con expertos: con qué se elige quién contesta, y lo que cada experto suma a lo suyo.
struct Reparto { elige: Pesos, suma: Vec<f32>, bpuerta: Option<Pesos>, bsube: Option<Pesos>, bbaja: Option<Pesos> }
struct Capa {
    norma1: Vec<f32>, norma2: Vec<f32>,
    q: Pesos, k: Pesos, v: Pesos, o: Pesos,
    bq: Vec<f32>, bk: Vec<f32>, bv: Vec<f32>, bo: Vec<f32>,
    nq: Vec<f32>, nk: Vec<f32>,
    /// Con expertos, las del primero.
    puerta: Pesos, sube: Pesos, baja: Pesos,
    reparto: Option<Reparto>,
    /// A cada cabeza, cuánto puede no atender a nada (GPT-OSS).
    sumidero: Vec<f32>,
    /// Cuántas fichas hacia atrás ve. 0: todas.
    ventana: usize,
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
    /// Lo que crecen los números al girarlos.
    crece: f32,
    /// Cuántas fichas caben, y lo recordado de cada una: `[capa][grupo][ficha][por_cabeza]`.
    pub caben: usize,
    claves: Vec<i8>, valores: Vec<i8>, e_claves: Vec<f32>, e_valores: Vec<f32>,
    // de paso
    x: Vec<f32>, y: Vec<f32>, h: Vec<Entrada>, h2: Vec<Entrada>, tq: Vec<f32>, tk: Vec<f32>, tv: Vec<f32>, f1: Vec<f32>, f2: Vec<f32>,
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
            // hay modelos con unas capas de expertos y otras normales
            let nx = if c.tensores.contains_key(&nombre("ffn_gate_inp.weight")) { m.expertos } else { 0 };
            let (fin, cada) = if nx > 0 { ("_exps.weight", nx) } else { (".weight", 1) };
            let red = |s: &str| alloc::format!("ffn_{s}{fin}");
            let ffn = c.tensores.get(&nombre(&red("gate"))).filter(|t| t.filas.is_multiple_of(cada)).ok_or(Error::OtroTipo)?.filas / cada;
            let de_uno = |s: &str, ancho, filas: usize| una(&red(s), ancho, filas * cada).map(|p| Pesos { filas, ..p });
            let suma = |s: &str, ancho| c.tensores.get(&nombre(&alloc::format!("ffn_{s}_exps.bias"))).map(|t| tabla(t, ancho, nx)).transpose();
            let reparto = if nx > 0 {
                Some(Reparto { elige: una("ffn_gate_inp.weight", m.ancho, nx)?, suma: lista(&nombre("ffn_gate_inp.bias"), nx)?, bpuerta: suma("gate", ffn)?, bsube: suma("up", ffn)?, bbaja: suma("down", m.ancho)? })
            } else { None };
            capas.push(Capa {
                norma1: hace_falta(lista(&nombre("attn_norm.weight"), m.ancho)?)?,
                norma2: hace_falta(lista(&nombre(if m.gpt_oss { "post_attention_norm.weight" } else { "ffn_norm.weight" }), m.ancho)?)?,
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
                puerta: de_uno("gate", m.ancho, ffn)?,
                sube: de_uno("up", m.ancho, ffn)?,
                baja: de_uno("down", ffn, m.ancho)?,
                reparto,
                sumidero: if m.gpt_oss { hace_falta(lista(&nombre("attn_sinks.weight"), m.cabezas)?)? } else { Vec::new() },
                ventana: if i % 2 == 0 { m.ventana } else { 0 },
            });
        }
        let ent = c.tensores.get("token_embd.weight").ok_or(Error::Formato)?;
        let mitad = m.por_cabeza / 2;
        // las de Llama 3.1 y 3.2 traen lo que hay que estirar cada giro
        let estira = lista("rope_freqs.weight", mitad)?;
        let giro = |i: usize| exp64(-ln(m.base) * i as f64 / mitad as f64);
        let (giros, crece) = match m.yarn {
            Some(y) => {
                // en qué giro se da `n` vueltas a lo largo del contexto con el que se hizo el modelo
                let cual = |n: f64| mitad as f64 * ln(y.antes / (n * core::f64::consts::TAU)) / ln(m.base);
                let (a, b) = (cual(y.rapidos).max(0.0), cual(y.lentos).min(m.por_cabeza as f64 - 1.0));
                let g = (0..mitad).map(|i| {
                    let estirado = ((i as f64 - a) / (b - a).max(1e-3)).clamp(0.0, 1.0);
                    (giro(i) * (estirado / y.factor + 1.0 - estirado)) as f32
                });
                (g.collect(), (0.1 * ln(y.factor) + 1.0) as f32)
            }
            None => ((0..mitad).map(|i| (giro(i) / m.estira / estira.get(i).map_or(1.0, |f| (*f as f64).max(1e-3))) as f32).collect(), 1.0),
        };
        let trozos = m.capas * m.grupos * caben * m.por_cabeza.div_ceil(TRAMO);
        let ffn = capas.iter().map(|c| c.puerta.filas).max().unwrap_or(0);
        Ok(Red {
            entrada: tabla(ent, m.ancho, m.vocabulario)?,
            salida: tabla(c.tensores.get("output.weight").unwrap_or(ent), m.ancho, m.vocabulario)?,
            norma: hace_falta(lista("output_norm.weight", m.ancho)?)?,
            capas, giros, crece, caben, datos, cuadrilla,
            claves: vec![0; m.capas * kn * caben],
            valores: vec![0; m.capas * kn * caben],
            e_claves: vec![0.0; trozos],
            e_valores: vec![0.0; trozos],
            x: vec![0.0; TANDA * m.ancho],
            y: vec![0.0; TANDA * m.ancho.max(qn)],
            h: (0..TANDA).map(|_| Entrada::default()).collect(),
            h2: (0..TANDA).map(|_| Entrada::default()).collect(),
            tq: vec![0.0; TANDA * qn],
            tk: vec![0.0; TANDA * kn],
            tv: vec![0.0; TANDA * kn],
            f1: vec![0.0; TANDA * ffn.max(m.expertos)],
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
            multiplica(self.cuadrilla, self.datos, &c.q, &todas(&self.h[..n]), &c.bq, &mut self.tq);
            multiplica(self.cuadrilla, self.datos, &c.k, &todas(&self.h[..n]), &c.bk, &mut self.tk);
            multiplica(self.cuadrilla, self.datos, &c.v, &todas(&self.h[..n]), &c.bv, &mut self.tv);
            let por_ficha = |v: &mut [f32], cabezas: usize, normas: &[f32]| for (t, v) in v.chunks_exact_mut(cabezas * d).take(n).enumerate() {
                for v in v.chunks_exact_mut(d) {
                    if !normas.is_empty() {
                        normaliza(v, normas, m.eps);
                    }
                    gira(v, (antes + t) as f32, &self.giros, self.crece, m.seguidos);
                }
            };
            por_ficha(&mut self.tq, m.cabezas, &c.nq);
            por_ficha(&mut self.tk, m.grupos, &c.nk);
            // recordar las claves y los valores de estas fichas
            let bl = d.div_ceil(TRAMO);
            for t in 0..n {
                for g in 0..m.grupos {
                    let i = (ic * m.grupos + g) * self.caben + antes + t;
                    let de = (t * m.grupos + g) * d;
                    a_tramos(&self.tk[de..de + d], &mut self.claves[i * d..][..d], &mut self.e_claves[i * bl..][..bl]);
                    a_tramos(&self.tv[de..de + d], &mut self.valores[i * d..][..d], &mut self.e_valores[i * bl..][..bl]);
                }
            }
            // a qué fichas de antes atiende cada una, con cada cabeza
            let y = Suelto(self.y.as_mut_ptr());
            let (tq, claves, valores, ek, ev, caben) = (&self.tq, &self.claves, &self.valores, &self.e_claves, &self.e_valores, self.caben);
            let menos = 1.0 / raiz(d as f32);
            self.cuadrilla.reparte(n * m.cabezas, if antes + n > 64 { 1 } else { 4 }, &|ini, fin| {
                let mut w: Vec<f32> = Vec::with_capacity(antes + n + 1);
                let mut q8 = vec![0i8; d];
                let mut eq = vec![0f32; bl];
                for i in ini..fin {
                    let (t, cab) = (i / m.cabezas, i % m.cabezas);
                    let q = &tq[(t * m.cabezas + cab) * d..][..d];
                    a_tramos(q, &mut q8, &mut eq);
                    // desde qué ficha ve, y cuántas son con ella misma
                    let desde = if c.ventana > 0 { (antes + t + 1).saturating_sub(c.ventana) } else { 0 };
                    let base = (ic * m.grupos + cab * m.grupos / m.cabezas) * caben + desde;
                    let hasta = antes + t + 1 - desde;
                    w.clear();
                    w.extend(claves[base * d..][..hasta * d].chunks_exact(d).zip(ek[base * bl..][..hasta * bl].chunks_exact(bl)).map(|(k, e)| por_tramos(k, e, &q8, &eq) * menos));
                    // el sumidero se lleva su parte, pero no aporta nada
                    w.extend(c.sumidero.get(cab));
                    reparte(&mut w);
                    // SEGURIDAD: cada ficha y cabeza tiene su trozo, dentro de `y` (TANDA * cabezas * d).
                    let o = unsafe { y.trozo(i * d, d) };
                    o.fill(0.0);
                    for ((v, e), w) in valores[base * d..][..hasta * d].chunks_exact(d).zip(ev[base * bl..][..hasta * bl].chunks_exact(bl)).zip(&w) {
                        if *w >= 1e-7 {
                            suma_tramos(v, e, *w, o);
                        }
                    }
                }
            });
            for (y, h) in self.y.chunks_exact(m.cabezas * d).zip(&mut self.h[..n]) {
                h.pon(y);
            }
            multiplica(self.cuadrilla, self.datos, &c.o, &todas(&self.h[..n]), &c.bo, &mut self.y);
            self.x[..n * a].iter_mut().zip(&self.y).for_each(|(x, y)| *x += y);
            // y pensar cada una por su cuenta
            norma(&self.x[..n * a], &c.norma2, m.eps, &mut self.h);
            let nf = c.puerta.filas;
            let Some(r) = &c.reparto else {
                let h = todas(&self.h[..n]);
                multiplica(self.cuadrilla, self.datos, &c.puerta, &h, &[], &mut self.f1);
                multiplica(self.cuadrilla, self.datos, &c.sube, &h, &[], &mut self.f2);
                for t in 0..n {
                    abre_puerta(&mut self.f1[t * nf..][..nf], &self.f2[t * nf..][..nf], m.gpt_oss);
                    self.h[t].pon(&self.f1[t * nf..][..nf]);
                }
                multiplica(self.cuadrilla, self.datos, &c.baja, &todas(&self.h[..n]), &[], &mut self.y);
                self.x[..n * a].iter_mut().zip(&self.y).for_each(|(x, y)| *x += y);
                continue;
            };
            multiplica(self.cuadrilla, self.datos, &r.elige, &todas(&self.h[..n]), &r.suma, &mut self.f1);
            // (experto, ficha, cuánto cuenta), por expertos: así cada uno contesta de una vez a todas las suyas
            let mut quien: Vec<(usize, usize, f32)> = Vec::with_capacity(n * m.contestan);
            for (t, p) in self.f1.chunks_exact(m.expertos).take(n).enumerate() {
                quien.extend(elige_expertos(p, m.contestan).into_iter().map(|(e, w)| (e, t, w)));
            }
            quien.sort_unstable_by_key(|q| (q.0, q.1));
            for q in quien.chunk_by(|a, b| a.0 == b.0) {
                let e = q[0].0;
                let suma = |p: &Option<Pesos>| p.as_ref().map_or(Vec::new(), |p| p.fila(self.datos, e));
                let h: Vec<&Entrada> = q.iter().map(|q| &self.h[q.1]).collect();
                multiplica(self.cuadrilla, self.datos, &c.puerta.de(e), &h, &suma(&r.bpuerta), &mut self.f1);
                multiplica(self.cuadrilla, self.datos, &c.sube.de(e), &h, &suma(&r.bsube), &mut self.f2);
                for (k, h) in self.h2[..q.len()].iter_mut().enumerate() {
                    abre_puerta(&mut self.f1[k * nf..][..nf], &self.f2[k * nf..][..nf], m.gpt_oss);
                    h.pon(&self.f1[k * nf..][..nf]);
                }
                multiplica(self.cuadrilla, self.datos, &c.baja.de(e), &todas(&self.h2[..q.len()]), &suma(&r.bbaja), &mut self.y);
                for (q, y) in q.iter().zip(self.y.chunks_exact(a)) {
                    self.x[q.1 * a..][..a].iter_mut().zip(y).for_each(|(x, y)| *x += y * q.2);
                }
            }
        }
        if quiere {
            norma(&self.x[(n - 1) * a..n * a], &self.norma, m.eps, &mut self.h);
            multiplica(self.cuadrilla, self.datos, &self.salida, &todas(&self.h[..1]), &[], &mut self.puntos);
        }
        true
    }
}
fn todas(h: &[Entrada]) -> Vec<&Entrada> { h.iter().collect() }
/// Lo que deja pasar la puerta de lo que sube. En GPT-OSS, con topes y otra cuesta.
fn abre_puerta(puerta: &mut [f32], sube: &[f32], gpt_oss: bool) {
    if gpt_oss {
        puerta.iter_mut().zip(sube).for_each(|(a, b)| {
            let x = a.min(7.0);
            *a = x / (1.0 + exp(-1.702 * x)) * (b.clamp(-7.0, 7.0) + 1.0);
        });
    } else {
        puerta.iter_mut().zip(sube).for_each(|(a, b)| *a = *a / (1.0 + exp(-*a)) * b);
    }
}
/// Los `k` con más puntos, y cuánto cuenta lo que diga cada uno: entre todos suman uno.
fn elige_expertos(puntos: &[f32], k: usize) -> Vec<(usize, f32)> {
    let mut v: Vec<(usize, f32)> = puntos.iter().copied().enumerate().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(k);
    let mut w: Vec<f32> = v.iter().map(|v| v.1).collect();
    reparte(&mut w);
    v.iter_mut().zip(w).for_each(|(v, w)| v.1 = w);
    v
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
fn gira(v: &mut [f32], pos: f32, giros: &[f32], crece: f32, seguidos: bool) {
    let n = giros.len();
    for (i, g) in giros.iter().enumerate() {
        let (s, c) = seno_coseno((pos * g) as f64);
        let (s, c) = (s * crece, c * crece);
        let (a, b) = if seguidos { (2 * i, 2 * i + 1) } else { (i, i + n) };
        (v[a], v[b]) = (v[a] * c - v[b] * s, v[a] * s + v[b] * c);
    }
}
/// `o[ficha][fila] = pesos[fila] · h[ficha] + b[fila]`, repartido por filas.
fn multiplica(cu: &Cuadrilla, datos: &[u8], p: &Pesos, h: &[&Entrada], b: &[f32], o: &mut [f32]) {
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
                por4(p.tipo, f, *h).into_iter().enumerate().for_each(|(j, v)| pon(4 * k + j, v));
            }
            for (k, h) in resto.iter().enumerate() {
                pon(4 * de4.len() + k, por(p.tipo, f, h));
            }
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn expertos() {
        let v = elige_expertos(&[0.5, 3.0, -1.0, 2.0, f32::NEG_INFINITY], 2);
        assert_eq!((v[0].0, v[1].0), (1, 3));
        assert!((v[0].1 - 0.731_058_6).abs() < 1e-5 && (v[0].1 + v[1].1 - 1.0).abs() < 1e-6);
        // los topes de GPT-OSS
        let (mut a, b) = ([9.0, 7.0, 0.0, -50.0], [0.0, 20.0, 1.0, 1.0]);
        abre_puerta(&mut a, &b, true);
        assert!((a[0] - 7.0).abs() < 1e-3 && (a[1] - 56.0).abs() < 1e-3 && a[2] == 0.0 && a[3].abs() < 1e-3, "{a:?}");
    }
}
