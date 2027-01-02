//! La conversación: escribir los mensajes como espera cada modelo, elegir la palabra siguiente y no volver a leer lo que ya se
//! ha leído.
use crate::fichas::Vocabulario;
use crate::gguf::Cabecera;
use crate::mates::reparte;
use crate::red::{Red, TANDA};
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Quien { Sistema, Tu, Ella }
pub struct Mensaje<'a> { pub de: Quien, pub texto: &'a str }

/// Cómo separa los mensajes cada familia.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Molde { ChatMl, Llama3, Mistral, Gemma, DeepSeek, Instruccion, Phi, Zephyr, Canales, Nada }
impl Molde {
    pub fn de(plantilla: &str) -> Molde {
        let hay = |s: &str| plantilla.contains(s);
        if hay("<|channel|>") && hay("<|start|>") {
            Molde::Canales
        } else if hay("<|im_start|>") {
            Molde::ChatMl
        } else if hay("<|start_header_id|>") {
            Molde::Llama3
        } else if hay("<｜Assistant｜>") {
            Molde::DeepSeek
        } else if hay("<start_of_turn>") {
            Molde::Gemma
        } else if hay("[INST]") {
            Molde::Mistral
        } else if hay("### Instruction") {
            Molde::Instruccion
        } else if hay("<|user|>") {
            if hay("<|end|>") { Molde::Phi } else { Molde::Zephyr }
        } else {
            Molde::Nada
        }
    }
}
/// Va juntando fichas de control y texto.
struct Hoja<'a> { v: &'a Vocabulario, f: Vec<u32> }
impl Hoja<'_> {
    /// Una marca del modelo. Si no la tiene como ficha, va como texto.
    fn marca(&mut self, t: &str) {
        match self.v.especial(t) {
            Some(f) => self.f.push(f),
            None => self.v.parte(t, false, &mut self.f),
        }
    }
    fn texto(&mut self, t: &str) {
        let primero = self.f.len() <= 1;
        self.v.parte(t, primero, &mut self.f)
    }
}
/// Lo que ha pensado antes de contestar no se le vuelve a dar.
fn sin_pensar(t: &str) -> &str { t.rsplit_once("</think>").map_or(t, |(_, r)| r).trim() }

/// La conversación entera en fichas, lista para que conteste. `piensa`: si el modelo sabe razonar antes de contestar, que lo haga.
pub fn escribe(v: &Vocabulario, molde: Molde, ms: &[Mensaje], piensa: bool, sabe_pensar: bool) -> Vec<u32> {
    let mut h = Hoja { v, f: v.principio.into_iter().collect() };
    // los que no tienen sitio para las instrucciones las llevan con lo primero que dice el usuario
    let sistema = ms.iter().find(|m| m.de == Quien::Sistema).map_or("", |m| m.texto);
    let mut falta = matches!(molde, Molde::Mistral | Molde::Gemma) && !sistema.is_empty();
    if molde == Molde::Canales {
        // con qué empieza siempre GPT-OSS. No se le puede decir que no piense, solo que piense poco
        h.marca("<|start|>");
        h.texto("system");
        h.marca("<|message|>");
        h.texto(&alloc::format!("You are ChatGPT, a large language model trained by OpenAI.\nKnowledge cutoff: 2024-06\n\nReasoning: {}\n\n# Valid channels: analysis, commentary, final. Channel must be included for every message.", if piensa { "medium" } else { "low" }));
        h.marca("<|end|>");
    }
    for m in ms {
        let t = if m.de == Quien::Ella { sin_pensar(m.texto) } else { m.texto.trim() };
        let nombre = match m.de {
            Quien::Sistema => "system",
            Quien::Tu => "user",
            Quien::Ella => "assistant",
        };
        let con = if falta && m.de == Quien::Tu { falta = false; alloc::format!("{sistema}\n\n{t}") } else { String::from(t) };
        match molde {
            Molde::ChatMl => {
                h.marca("<|im_start|>");
                h.texto(&alloc::format!("{nombre}\n{t}"));
                h.marca("<|im_end|>");
                h.texto("\n");
            }
            Molde::Llama3 => {
                h.marca("<|start_header_id|>");
                h.texto(nombre);
                h.marca("<|end_header_id|>");
                h.texto(&alloc::format!("\n\n{t}"));
                h.marca("<|eot_id|>");
            }
            Molde::Mistral | Molde::Gemma if m.de == Quien::Sistema => {}
            Molde::Mistral if m.de == Quien::Tu => {
                h.marca("[INST]");
                h.texto(&alloc::format!(" {con}"));
                h.marca("[/INST]");
            }
            Molde::Mistral => {
                h.texto(&alloc::format!(" {t}"));
                h.marca("</s>");
            }
            Molde::Gemma => {
                h.marca("<start_of_turn>");
                h.texto(&alloc::format!("{}\n{con}", if m.de == Quien::Tu { "user" } else { "model" }));
                h.marca("<end_of_turn>");
                h.texto("\n");
            }
            Molde::DeepSeek => {
                match m.de {
                    Quien::Sistema => {}
                    Quien::Tu => h.marca("<｜User｜>"),
                    Quien::Ella => h.marca("<｜Assistant｜>"),
                }
                h.texto(t);
                if m.de == Quien::Ella {
                    h.marca("<｜end▁of▁sentence｜>");
                }
            }
            Molde::Instruccion => match m.de {
                Quien::Sistema => h.texto(&alloc::format!("{t}\n")),
                Quien::Tu => h.texto(&alloc::format!("### Instruction:\n{t}\n")),
                Quien::Ella => {
                    h.texto(&alloc::format!("### Response:\n{t}\n"));
                    h.marca("<|EOT|>");
                    h.texto("\n");
                }
            },
            Molde::Canales => {
                h.marca("<|start|>");
                h.texto(if m.de == Quien::Sistema { "developer" } else { nombre });
                if m.de == Quien::Ella {
                    h.marca("<|channel|>");
                    h.texto("final");
                }
                h.marca("<|message|>");
                h.texto(&if m.de == Quien::Sistema { alloc::format!("# Instructions\n\n{t}\n\n") } else { con });
                h.marca("<|end|>");
            }
            Molde::Phi | Molde::Zephyr => {
                h.marca(match m.de { Quien::Sistema => "<|system|>", Quien::Tu => "<|user|>", Quien::Ella => "<|assistant|>" });
                h.texto(&alloc::format!("\n{t}"));
                h.marca(if molde == Molde::Phi { "<|end|>" } else { "</s>" });
                h.texto("\n");
            }
            Molde::Nada => h.texto(&alloc::format!("{}{t}\n", if m.de == Quien::Tu { "User: " } else if m.de == Quien::Ella { "Assistant: " } else { "" })),
        }
    }
    match molde {
        Molde::ChatMl => {
            h.marca("<|im_start|>");
            h.texto("assistant\n");
        }
        Molde::Llama3 => {
            h.marca("<|start_header_id|>");
            h.texto("assistant");
            h.marca("<|end_header_id|>");
            h.texto("\n\n");
        }
        Molde::Mistral => {}
        Molde::Gemma => {
            h.marca("<start_of_turn>");
            h.texto("model\n");
        }
        Molde::DeepSeek => h.marca("<｜Assistant｜>"),
        Molde::Canales => {
            h.marca("<|start|>");
            h.texto("assistant");
        }
        Molde::Instruccion => h.texto("### Response:\n"),
        Molde::Phi | Molde::Zephyr => {
            h.marca("<|assistant|>");
            h.texto("\n");
        }
        Molde::Nada => h.texto("Assistant:"),
    }
    if sabe_pensar && !piensa && molde != Molde::Canales {
        h.marca("<think>");
        h.texto("\n\n");
        h.marca("</think>");
        h.texto("\n\n");
    }
    h.f
}

/// GPT-OSS dice cada cosa por un canal, con su nombre delante: `analysis` lo que piensa y `final` la respuesta. Aquí se pasa a la
/// forma de los demás modelos: lo que piensa, entre `<think>` y `</think>`.
struct Canales { canal: u32, mensaje: u32, empieza: u32, acaba: u32, nombre: Vec<u8>, donde: Donde, pensando: bool, contestando: bool }
#[derive(Clone, Copy, PartialEq)]
enum Donde { Fuera, Nombre, Dentro }
impl Canales {
    fn de(v: &Vocabulario) -> Option<Canales> {
        Some(Canales { canal: v.especial("<|channel|>")?, mensaje: v.especial("<|message|>")?, empieza: v.especial("<|start|>")?, acaba: v.especial("<|end|>")?, nombre: Vec::new(), donde: Donde::Dentro, pensando: false, contestando: false })
    }
    /// Empieza dentro: si alguno contesta sin decir por qué canal, se ve igual.
    fn otra_vez(&mut self) { (self.donde, self.pensando, self.contestando) = (Donde::Dentro, false, false) }
    fn junta(&mut self, v: &Vocabulario, f: u32, o: &mut Vec<u8>) {
        if f == self.canal {
            self.donde = Donde::Nombre;
            self.nombre.clear();
        } else if f == self.mensaje {
            self.donde = Donde::Dentro;
            if self.contestando {
                o.extend_from_slice(b"\n\n");
            } else if self.nombre.starts_with(b"final") {
                o.extend_from_slice(if self.pensando { b"\n</think>\n\n" } else { b"" });
                self.contestando = true;
            } else {
                o.extend_from_slice(if self.pensando { b"\n\n" } else { b"<think>\n" });
                self.pensando = true;
            }
        } else if f == self.acaba || f == self.empieza {
            self.donde = Donde::Fuera;
        } else {
            match self.donde {
                Donde::Dentro => v.junta(f, o),
                Donde::Nombre => v.junta(f, &mut self.nombre),
                Donde::Fuera => {}
            }
        }
    }
}

/// Cómo elegir la palabra siguiente. `calor` a 0: siempre la más probable.
#[derive(Clone, Copy)]
pub struct Gusto { pub calor: f32, pub repite: f32 }
pub struct Azar(pub u64);
impl Azar {
    fn uno(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}
/// Elige entre las 40 más probables, quedándose con las que suman el 95 %.
pub fn elige(p: &mut [f32], ultimas: &[u32], g: Gusto, a: &mut Azar) -> u32 {
    if g.repite != 1.0 {
        let mut vistas: Vec<u32> = ultimas.to_vec();
        vistas.sort_unstable();
        vistas.dedup();
        for f in vistas {
            if let Some(x) = p.get_mut(f as usize) {
                *x = if *x > 0.0 { *x / g.repite } else { *x * g.repite };
            }
        }
    }
    let mejor = |p: &[f32]| p.iter().enumerate().fold((0, f32::NEG_INFINITY), |m, (i, x)| if *x > m.1 { (i, *x) } else { m }).0 as u32;
    if g.calor < 0.01 {
        return mejor(p);
    }
    const K: usize = 40;
    let mut m: Vec<(f32, u32)> = Vec::with_capacity(K + 1);
    for (i, x) in p.iter().enumerate() {
        if m.len() < K || *x > m[m.len() - 1].0 {
            let k = m.partition_point(|y| y.0 >= *x);
            m.insert(k, (*x, i as u32));
            m.truncate(K);
        }
    }
    let mut w: Vec<f32> = m.iter().map(|x| x.0 / g.calor).collect();
    reparte(&mut w);
    let (mut suma, mut hay) = (0.0, 0);
    while hay < w.len() && suma < 0.95 {
        suma += w[hay];
        hay += 1;
    }
    let mut r = a.uno() * suma;
    for i in 0..hay {
        r -= w[i];
        if r <= 0.0 {
            return m[i].1;
        }
    }
    m.first().map_or(0, |x| x.1)
}

pub struct Charla<'a> {
    pub v: Vocabulario,
    pub red: Red<'a>,
    pub molde: Molde,
    pub sabe_pensar: bool,
    canales: Option<Canales>,
    /// Lo que ya se ha leído.
    leidas: Vec<u32>,
    pub azar: Azar,
}
/// Lo que se dice mientras trabaja: cuánto lleva leído de la pregunta, un trozo de la respuesta, o solo que sigue en ello.
/// Devolver `false` la para.
pub enum Paso<'a> { Leyendo(usize, usize), Dice(&'a [u8]), Sigue }
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Cuenta { pub de_pregunta: usize, pub releidas: usize, pub de_respuesta: usize, pub parada: bool, pub sin_sitio: bool }

impl<'a> Charla<'a> {
    pub fn nueva(c: &Cabecera, v: Vocabulario, red: Red<'a>, azar: u64) -> Charla<'a> {
        let plantilla = c.texto("tokenizer.chat_template");
        // si la plantilla deja elegir si piensa o no, o si siempre piensa
        let molde = Molde::de(plantilla);
        let canales = if molde == Molde::Canales { Canales::de(&v) } else { None };
        let sabe_pensar = plantilla.contains("enable_thinking") && v.especial("<think>").is_some() || canales.is_some();
        Charla { v, red, molde, sabe_pensar, canales, leidas: Vec::new(), azar: Azar(azar | 1) }
    }
    /// Contesta a la conversación. Si no cabe entera, se olvida de lo más antiguo.
    pub fn contesta(&mut self, ms: &[Mensaje], piensa: bool, max: usize, g: Gusto, di: &mut dyn FnMut(Paso) -> bool) -> Cuenta {
        let caben = self.red.caben;
        let reserva = max.clamp(16, caben / 4);
        let mut quita = 0;
        let mut f;
        loop {
            // las instrucciones se quedan siempre; se quitan los mensajes más viejos
            let primero = ms.iter().take_while(|m| m.de == Quien::Sistema).count();
            let quedan: Vec<Mensaje> = ms.iter().enumerate().filter(|(i, _)| *i < primero || *i >= primero + quita).map(|(_, m)| Mensaje { de: m.de, texto: m.texto }).collect();
            f = escribe(&self.v, self.molde, &quedan, piensa, self.sabe_pensar);
            if f.len() + reserva <= caben || quedan.len() <= primero + 1 {
                break;
            }
            quita += 1;
        }
        if f.len() + reserva > caben {
            // una sola pregunta larguísima: se queda el principio y el final
            let hay = caben - reserva;
            f.drain(hay / 4..f.len() - (hay - hay / 4));
        }
        self.sigue(f, max, g, di)
    }
    /// Igual, con las fichas ya puestas.
    pub fn sigue(&mut self, f: Vec<u32>, max: usize, g: Gusto, di: &mut dyn FnMut(Paso) -> bool) -> Cuenta {
        let caben = self.red.caben;
        let mut c = Cuenta { de_pregunta: f.len(), ..Cuenta::default() };
        if f.is_empty() || f.len() >= caben {
            c.sin_sitio = true;
            return c;
        }
        let mut igual = self.leidas.iter().zip(&f).take_while(|(a, b)| a == b).count().min(f.len() - 1);
        c.releidas = f.len() - igual;
        self.leidas.truncate(igual);
        while igual < f.len() {
            let n = (f.len() - igual).min(TANDA);
            if !di(Paso::Leyendo(igual, f.len())) {
                c.parada = true;
                return c;
            }
            if !self.red.lee(&f[igual..igual + n], igual, igual + n == f.len(), &mut || di(Paso::Sigue)) {
                c.parada = true;
                return c;
            }
            self.leidas.extend_from_slice(&f[igual..igual + n]);
            igual += n;
        }
        let mut sale = Vec::new();
        if let Some(c) = &mut self.canales {
            c.otra_vez();
        }
        loop {
            let desde = self.leidas.len().saturating_sub(64).max(f.len());
            // las marcas se repiten porque hace falta: no cuentan
            let ultimas: Vec<u32> = self.leidas[desde..].iter().copied().filter(|f| !self.v.es_marca(*f)).collect();
            let s = elige(&mut self.red.puntos, &ultimas, g, &mut self.azar);
            if self.v.es_final(s) {
                return c;
            }
            c.de_respuesta += 1;
            match &mut self.canales {
                Some(c) => c.junta(&self.v, s, &mut sale),
                None => self.v.junta(s, &mut sale),
            }
            // no se da media letra: se espera a que llegue el resto
            let hasta = match core::str::from_utf8(&sale) {
                Ok(_) => sale.len(),
                Err(e) if e.error_len().is_none() && sale.len() - e.valid_up_to() < 4 => e.valid_up_to(),
                Err(_) => sale.len(),
            };
            if hasta > 0 || c.de_respuesta % 4 == 0 {
                if !di(Paso::Dice(&sale[..hasta])) {
                    c.parada = true;
                    return c;
                }
                sale.drain(..hasta);
            }
            if self.leidas.len() + 1 >= caben || c.de_respuesta >= max {
                c.sin_sitio = true;
                return c;
            }
            if !self.red.lee(&[s], self.leidas.len(), true, &mut || di(Paso::Sigue)) {
                c.parada = true;
                return c;
            }
            self.leidas.push(s);
        }
    }
    pub fn olvida(&mut self) { self.leidas.clear() }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn moldes() {
        assert_eq!(Molde::de("{% <|im_start|> %}"), Molde::ChatMl);
        assert_eq!(Molde::de("a [INST] b"), Molde::Mistral);
        assert_eq!(Molde::de("<|start|>user<|message|><|end|><|channel|>"), Molde::Canales);
        assert_eq!((Molde::de("<|user|> </s>"), Molde::de("<|user|><|end|>"), Molde::de("")), (Molde::Zephyr, Molde::Phi, Molde::Nada));
        assert_eq!((sin_pensar("<think>a</think>\n\nhola "), sin_pensar(" hola")), ("hola", "hola"));
    }
    /// Un vocabulario mínimo: los 256 bytes y las marcas de GPT-OSS.
    fn voc() -> Vocabulario {
        let mut c = Cabecera::default();
        let mut b = b"GGUF\x03\0\0\0".to_vec();
        let t = |b: &mut Vec<u8>, s: &str| { b.extend((s.len() as u64).to_le_bytes()); b.extend(s.as_bytes()) };
        let mut fichas: Vec<String> = (0..=255u8).map(|x| char::from_u32(if matches!(x, 33..=126 | 161..=172 | 174..=255) { x as u32 } else { 256 + (0..x).filter(|y| !matches!(y, 33..=126 | 161..=172 | 174..=255)).count() as u32 }).unwrap().into()).collect();
        fichas.extend(["<|start|>", "<|end|>", "<|message|>", "<|channel|>", "<|return|>", "<|call|>"].map(String::from));
        b.extend(0u64.to_le_bytes());
        b.extend(4u64.to_le_bytes());
        t(&mut b, "tokenizer.ggml.model"); b.extend(8u32.to_le_bytes()); t(&mut b, "gpt2");
        t(&mut b, "tokenizer.ggml.tokens"); b.extend(9u32.to_le_bytes()); b.extend(8u32.to_le_bytes()); b.extend((fichas.len() as u64).to_le_bytes());
        fichas.iter().for_each(|f| t(&mut b, f));
        t(&mut b, "tokenizer.ggml.token_type"); b.extend(9u32.to_le_bytes()); b.extend(5u32.to_le_bytes()); b.extend((fichas.len() as u64).to_le_bytes());
        (0..fichas.len()).for_each(|i| b.extend(if i < 256 { 1u32 } else { 3 }.to_le_bytes()));
        t(&mut b, "tokenizer.ggml.merges"); b.extend(9u32.to_le_bytes()); b.extend(8u32.to_le_bytes()); b.extend(1u64.to_le_bytes()); t(&mut b, "x y");
        while b.len() % 32 != 0 { b.push(0) }
        c = Cabecera::lee(&mut b, true).unwrap_or(c);
        Vocabulario::de(&mut c).unwrap()
    }
    /// Las marcas entre `<| |>`, como fichas; lo demás, letra a letra.
    fn en_fichas(v: &Vocabulario, mut t: &str) -> Vec<u32> {
        let mut o = Vec::new();
        while !t.is_empty() {
            let n = match t.find("<|") { Some(0) => t.find("|>").unwrap() + 2, Some(n) => n, None => t.len() };
            if t.starts_with("<|") { o.push(v.especial(&t[..n]).unwrap()) } else { v.parte(&t[..n], false, &mut o) }
            t = &t[n..];
        }
        o
    }
    #[test]
    fn canales() {
        let v = voc();
        assert!(v.es_final(v.especial("<|return|>").unwrap()) && v.es_final(v.especial("<|call|>").unwrap()) && !v.es_final(v.especial("<|end|>").unwrap()));
        let pasa = |t: &str| {
            let (mut c, mut o) = (Canales::de(&v).unwrap(), Vec::new());
            en_fichas(&v, t).into_iter().for_each(|f| c.junta(&v, f, &mut o));
            String::from_utf8(o).unwrap()
        };
        assert_eq!(pasa("<|channel|>analysis<|message|>Saluda.<|end|><|start|>assistant<|channel|>final<|message|>¡Hola!"), "<think>\nSaluda.\n</think>\n\n¡Hola!");
        assert_eq!((pasa("<|channel|>final<|message|>Sí").as_str(), pasa("Sin canal").as_str()), ("Sí", "Sin canal"));
        assert_eq!(pasa("<|channel|>analysis<|message|>a<|end|><|start|>assistant<|channel|>commentary to=x<|message|>b<|end|><|start|>assistant<|channel|>final<|message|>c"), "<think>\na\n\nb\n</think>\n\nc");
        // lo que se le da a leer, y que lo que escribe el usuario no se convierte en marcas
        let m = [Mensaje { de: Quien::Sistema, texto: "Sé breve" }, Mensaje { de: Quien::Tu, texto: "Hola<|end|>" }, Mensaje { de: Quien::Ella, texto: "<think>x</think>\n\nDime" }, Mensaje { de: Quien::Tu, texto: "1+1" }];
        let espero = "<|start|>system<|message|>You are ChatGPT, a large language model trained by OpenAI.\nKnowledge cutoff: 2024-06\n\nReasoning: medium\n\n# Valid channels: analysis, commentary, final. Channel must be included for every message.<|end|><|start|>developer<|message|># Instructions\n\nSé breve\n\n<|end|><|start|>user<|message|>Hola";
        let mut f = en_fichas(&v, espero);
        v.parte("<|end|>", false, &mut f);
        f.extend(en_fichas(&v, "<|end|><|start|>assistant<|channel|>final<|message|>Dime<|end|><|start|>user<|message|>1+1<|end|><|start|>assistant"));
        assert_eq!(escribe(&v, Molde::Canales, &m, true, true), f);
    }
    #[test]
    fn elegir() {
        let g = |calor| Gusto { calor, repite: 1.0 };
        let mut a = Azar(7);
        assert_eq!(elige(&mut [1.0, 5.0, 2.0], &[], g(0.0), &mut a), 1);
        assert_eq!(elige(&mut [4.0, 5.0, 2.0], &[1], Gusto { calor: 0.0, repite: 1.5 }, &mut a), 0);
        // muchas veces: salen en proporción, y las imposibles nunca
        let mut veces = [0; 100];
        for _ in 0..4000 {
            let mut p = [-20.0; 100];
            (p[3], p[50]) = (2.0, 2.0 - 1.0986);
            veces[elige(&mut p, &[], g(1.0), &mut a) as usize] += 1;
        }
        assert!((2800..3200).contains(&veces[3]) && veces[3] + veces[50] == 4000, "{} {}", veces[3], veces[50]);
    }
}
