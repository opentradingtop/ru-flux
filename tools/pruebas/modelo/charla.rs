//! Prueba en el Mac del motor de LUMEN con modelos de verdad (tools/pruebas/modelo/prueba.sh).
//!   charla MODELO.gguf info | fichas TEXTO | lineas ARCHIVO | puntos 1,2,3 [CUANTOS] | di "PREGUNTA" [MAX] | crudo "TEXTO" MAX | velocidad
//! lineas: las fichas de cada renglón. puntos: las que mejor siguen a esas fichas, con el logaritmo de su probabilidad. PIENSA=1, SISTEMA=...
use ru_modelo::{cabe, charla::*, cuadrilla::Cuadrilla, fichas::Vocabulario, gguf::*, red::*};
use std::io::Write;
use std::os::unix::fs::FileExt;
struct F(std::fs::File, u64);
impl Lee for F {
    fn lee(&mut self, desde: u64, b: &mut [u8]) -> bool { self.0.read_exact_at(b, desde).is_ok() }
    fn largo(&self) -> u64 { self.1 }
}
static C: Cuadrilla = Cuadrilla::nueva(|n| if n > 200 { std::thread::sleep(std::time::Duration::from_micros(200)) } else { std::thread::yield_now() });
unsafe extern "C" { fn mmap(a: *mut u8, n: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut u8; }
/// El archivo entero como si estuviera en la memoria: el sistema lee y suelta lo que haga falta. Vale para modelos que casi la llenan.
fn mapa(f: &std::fs::File, n: usize) -> &'static [u8] {
    // SEGURIDAD: solo se lee, y el archivo no cambia mientras dura la prueba.
    unsafe { let p = mmap(std::ptr::null_mut(), n, 1, 1, std::os::fd::AsRawFd::as_raw_fd(f), 0); assert!(p as isize != -1); std::slice::from_raw_parts(p, n) }
}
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
    eprintln!("{:?}", cabe::juzga(&cabe::Equipo { memoria: 16000, libre: 14000, disco: 50000, tope_archivo: 0, ritmo: 10000 }, &cabe::Pide { archivo: n, parametros: c.parametros, por_ficha: m.por_ficha() as u32, de_paso: m.de_paso() as u32, contexto: m.contexto as u32, esta: 1, por_palabra: m.por_palabra }));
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
    if a[2] == "lineas" {
        for l in std::fs::read_to_string(&a[3]).unwrap().split('\n') {
            let mut o = Vec::new();
            v.parte(l, false, &mut o);
            let mut b = Vec::new();
            o.iter().for_each(|f| v.junta(*f, &mut b));
            assert_eq!(String::from_utf8_lossy(&b), l);
            println!("{}", o.iter().map(u32::to_string).collect::<Vec<_>>().join(","));
        }
        return;
    }
    let datos = &mapa(&f.0, n as usize)[de as usize..(de + cuanto) as usize];
    let mut red = Red::nueva(&c, datos, 4096.min(m.contexto), &C).unwrap();
    if a[2] == "puntos" {
        let fs: Vec<u32> = a[3].split(',').map(|x| x.parse().unwrap()).collect();
        let mut antes = 0;
        for f in fs.chunks(TANDA) { assert!(red.lee(f, antes, antes + f.len() == fs.len(), &mut || true)); antes += f.len(); }
        let mayor = red.puntos.iter().copied().fold(f32::MIN, f32::max) as f64;
        let suma = red.puntos.iter().map(|p| (*p as f64 - mayor).exp()).sum::<f64>().ln() + mayor;
        let mut o: Vec<(f64, usize)> = red.puntos.iter().enumerate().map(|(i, p)| (*p as f64 - suma, i)).collect();
        o.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (p, i) in o.iter().take(a.get(4).map_or(10, |x| x.parse().unwrap())) { println!("{i} {p:.5}"); }
        return;
    }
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
        let s = std::env::var("SISTEMA").unwrap_or_default();
        let ms = [Mensaje { de: Quien::Sistema, texto: &s }, Mensaje { de: Quien::Tu, texto: &a[3] }];
        ch.contesta(&ms[s.is_empty() as usize..], std::env::var("PIENSA").is_ok(), max, g, &mut di)
    };
    let l = leido.unwrap_or_default();
    eprintln!("\n{r:?}: lee {:.1} fichas/s, dice {:.1} fichas/s", r.releidas as f64 / l.as_secs_f64(), r.de_respuesta as f64 / (t.elapsed() - l).as_secs_f64());
}
