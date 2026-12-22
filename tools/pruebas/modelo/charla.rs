//! Prueba en el Mac del motor de LUMEN con modelos de verdad (tools/pruebas/modelo/prueba.sh).
//!   charla MODELO.gguf info | fichas TEXTO | di "PREGUNTA" [MAX] | crudo "TEXTO" MAX | velocidad
use ru_modelo::{cabe, charla::*, cuadrilla::Cuadrilla, fichas::Vocabulario, gguf::*, red::*};
use std::io::Write;
use std::os::unix::fs::FileExt;
struct F(std::fs::File, u64);
impl Lee for F {
    fn lee(&mut self, desde: u64, b: &mut [u8]) -> bool { self.0.read_exact_at(b, desde).is_ok() }
    fn largo(&self) -> u64 { self.1 }
}
static C: Cuadrilla = Cuadrilla::nueva(|n| if n > 200 { std::thread::sleep(std::time::Duration::from_micros(200)) } else { std::thread::yield_now() });
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let hilos: usize = std::env::var("HILOS").ok().and_then(|h| h.parse().ok()).unwrap_or(4);
    for _ in 1..hilos { std::thread::spawn(|| C.trabaja()); }
    while C.hilos() < hilos { std::thread::yield_now(); }
    if a[2] == "velocidad" {
        let m = cabe::muestra(96);
        for _ in 0..4 { let t = std::time::Instant::now(); let (b, r) = cabe::mide(&C, &m); println!("{:.1} GB/s {r}", b as f64 / t.elapsed().as_secs_f64() / 1e9); }
        return;
    }
    let f = std::fs::File::open(&a[1]).unwrap();
    let n = f.metadata().unwrap().len();
    let mut f = F(f, n);
    let t = std::time::Instant::now();
    let mut c = Cabecera::lee(&mut f, true).unwrap_or_else(|e| { println!("{e:?}"); std::process::exit(1) });
    let m = Medidas::de(&c);
    eprintln!("{} {:?} {} M parámetros, cabecera en {:?}; {:?}", c.clase(), m, c.parametros / 1_000_000, t.elapsed(), Molde::de(c.texto("tokenizer.chat_template")));
    let m = m.unwrap();
    eprintln!("{:?}", cabe::juzga(&cabe::Equipo { memoria: 16000, libre: 14000, disco: 50000, tope_archivo: 0, ritmo: 10000 }, &cabe::Pide { archivo: n, parametros: c.parametros, por_ficha: m.por_ficha() as u32, de_paso: m.de_paso() as u32, contexto: m.contexto as u32, esta: 1 }));
    if a[2] == "info" { return; }
    let (de, cuanto) = (c.pesos, c.pesos_n);
    let v = Vocabulario::de(&mut c).unwrap();
    if a[2] == "fichas" {
        let mut o = v.principio.into_iter().collect::<Vec<_>>();
        v.parte(&a[3], true, &mut o);
        println!("{o:?}");
        let mut b = Vec::new();
        o.iter().for_each(|f| v.junta(*f, &mut b));
        assert_eq!(String::from_utf8_lossy(&b).trim_start(), a[3].trim_start());
        return;
    }
    let t = std::time::Instant::now();
    let mut datos = vec![0; cuanto as usize];
    assert!(f.lee(de, &mut datos));
    eprintln!("pesos leídos en {:?}", t.elapsed());
    let red = Red::nueva(&c, &datos, 4096.min(m.contexto), &C).unwrap();
    let mut ch = Charla::nueva(&c, v, red, 1);
    let max = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(60);
    let g = Gusto { calor: std::env::var("CALOR").ok().and_then(|h| h.parse().ok()).unwrap_or(0.0), repite: std::env::var("REPITE").ok().and_then(|h| h.parse().ok()).unwrap_or(1.1) };
    let t = std::time::Instant::now();
    let mut leido = None;
    let mut di = |p: Paso| { if let Paso::Dice(b) = p { leido.get_or_insert_with(|| t.elapsed()); std::io::stdout().write_all(b).unwrap(); std::io::stdout().flush().unwrap(); } true };
    let r = if a[2] == "crudo" {
        let mut o = ch.v.principio.into_iter().collect::<Vec<_>>();
        ch.v.parte(&a[3], true, &mut o);
        ch.sigue(o, max, g, &mut di)
    } else {
        ch.contesta(&[Mensaje { de: Quien::Tu, texto: &a[3] }], false, max, g, &mut di)
    };
    let l = leido.unwrap_or_default();
    eprintln!("\n{r:?}: lee {:.1} fichas/s, dice {:.1} fichas/s", r.releidas as f64 / l.as_secs_f64(), r.de_respuesta as f64 / (t.elapsed() - l).as_secs_f64());
}
