//! La pieza `rust/paquete` en el Mac, con archivos de verdad. Órdenes:
//!   ver PAQUETE.zpk [RUTA SALIDA]           lo que lleva; con RUTA, saca ese archivo
//!   indice PAQUETE.zpk INDICE...            comprueba que se leen los índices y dice qué habría que descargar
//!   saca PAQUETE.zpk PREFIJO CARPETA        escribe en CARPETA los archivos que empiecen por PREFIJO
//!   hace PAQUETE.zpk SALIDA.zpk CARPETA SUELTOS INDICE...   lo que hace el equipo: el paquete nuevo con los .apk de CARPETA
//!                                           (SUELTOS: una línea por archivo, "archivo destino", o /dev/null)
//!   vale PAQUETE.zpk                        si está completo y se podría abrir
//!   sumas PAQUETE.zpk                       una línea por archivo: modo, tamaño, suma SHA-256 y a dónde apunta
use ru_paquete::{indice, rehace, sumas, zpk, Escribe, Lee};
use std::os::unix::fs::FileExt;
struct A(std::fs::File);
impl Lee for A {
    fn lee(&mut self, d: u64, b: &mut [u8]) -> bool { self.0.read_exact_at(b, d).is_ok() }
    fn largo(&self) -> u64 { self.0.metadata().unwrap().len() }
}
struct S(std::fs::File);
impl Escribe for S {
    fn pon(&mut self, b: &[u8]) -> bool { std::io::Write::write_all(&mut self.0, b).is_ok() }
    fn en(&mut self, d: u64, b: &[u8]) -> bool { self.0.write_all_at(b, d).is_ok() }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut p = zpk::Paquete::abre(A(std::fs::File::open(&a[2]).unwrap())).unwrap();
    let t = String::from_utf8(p.entero(rehace::LISTA).unwrap()).unwrap();
    let (version, l) = rehace::lista(&t);
    match &*a[1] {
        "ver" => {
            println!("{} {version}, {} componentes, {} nodos, {} trozos", rehace::programa(&mut p).unwrap().nombre, l.len(), p.arbol.len(), p.trozos());
            if let [_, _, _, r, o] = &a[..] {
                std::fs::write(o, p.entero(r).unwrap()).unwrap();
            }
        }
        "indice" => {
            let textos: Vec<String> = a[3..].iter().map(|r| {
                let b = std::fs::read(r).unwrap();
                let f = indice::firma(&b).unwrap();
                println!("{r}: clave {}, firma de {} bytes, suma SHA-1 {}", f.clave, f.firma.len(), sumas::hex(&sumas::Sha1::de(&b[f.desde..])));
                indice::texto(&b, &f).unwrap()
            }).collect();
            let mut v = Vec::new();
            textos.iter().enumerate().for_each(|(i, t)| indice::lee(t, i as u8, &mut v));
            let puestos: Vec<_> = l.iter().map(|x| (x[0].clone(), x[1].clone())).collect();
            let r = indice::plan(&puestos, &rehace::sin(&mut p).unwrap(), &v).unwrap();
            println!("{} paquetes en el índice; quedan {}, se descargan {}: {} KB", v.len(), r.queda.len(), r.baja.len(), r.baja.iter().map(|i| v[*i].tam).sum::<u64>() >> 10);
            r.baja.iter().for_each(|i| println!("  {} {}", v[*i].nombre, v[*i].version));
        }
        "hace" => {
            let textos: Vec<String> = a[6..].iter().map(|r| { let b = std::fs::read(r).unwrap(); let f = indice::firma(&b).unwrap(); indice::texto(&b, &f).unwrap() }).collect();
            let mut v = Vec::new();
            textos.iter().enumerate().for_each(|(i, t)| indice::lee(t, i as u8, &mut v));
            let puestos: Vec<_> = l.iter().map(|x| (x[0].clone(), x[1].clone())).collect();
            let r = indice::plan(&puestos, &rehace::sin(&mut p).unwrap(), &v).unwrap();
            let mut sueltos = Vec::new();
            for (f, d) in std::fs::read_to_string(&a[5]).unwrap().lines().filter_map(|l| l.split_once(' ')) {
                let b = std::fs::read(f).unwrap();
                if let Some(r) = d.strip_suffix(".dat") { sueltos.push((format!("{r}.idx"), rehace::indice_sinonimos(&b).unwrap())); }
                sueltos.push((d.to_string(), b));
            }
            let x = rehace::Encargo { cambian: r.baja.iter().map(|i| &v[*i]).collect(), quedan: r.queda.iter().map(|i| &v[*i]).collect(), sueltos };
            let hay: Vec<_> = std::fs::read_dir(&a[4]).unwrap().map(|e| e.unwrap().path()).collect();
            let mut trae = |i: usize| {
                // tal cual, o como los guarda apk en su caché: nombre-versión.8cifras.apk
                let n = format!("{}-{}.", x.cambian[i].nombre, x.cambian[i].version);
                let f = hay.iter().find(|f| f.file_name().unwrap().to_str().unwrap().strip_prefix(&*n).is_some_and(|q| q == "apk" || (q.len() == 12 && q.ends_with(".apk"))));
                f.map(|f| std::fs::read(f).unwrap()).ok_or_else(|| { println!("falta {n}apk"); ru_paquete::Error::Lectura })
            };
            let mut o = S(std::fs::File::create(&a[3]).unwrap());
            let h = rehace::rehace(&mut p, &mut o, &x, &mut trae, &mut |_, _| true).unwrap();
            println!("{}: {} componentes descargados ({} MB), {} MB", h.version, x.cambian.len(), x.cambian.iter().map(|p| p.tam).sum::<u64>() >> 20, h.total >> 20);
            rehace::repasa(A(std::fs::File::open(&a[3]).unwrap()), &h, &mut |_, _| true).unwrap();
        }
        "saca" => {
            for (r, n) in p.arbol.clone().iter().filter(|(r, n)| r.starts_with(&a[3]) && n.es(zpk::ARCHIVO)) {
                let d = std::path::Path::new(&a[4]).join(r);
                std::fs::create_dir_all(d.parent().unwrap()).unwrap();
                std::fs::write(&d, p.entero(r).unwrap()).unwrap();
                std::os::unix::fs::PermissionsExt::set_mode(&mut std::fs::metadata(&d).unwrap().permissions(), n.modo & 0o777);
            }
        }
        "sumas" => {
            for (r, n) in p.arbol.clone() {
                let s = if n.es(zpk::ARCHIVO) { sumas::hex(&sumas::Sha256::de(&p.entero(&r).unwrap())) } else { String::new() };
                println!("{:o} {} {s} {r} {}", n.modo, n.tam, n.enlace);
            }
        }
        "vale" => println!("{:?}", rehace::vale(&mut p)),
        _ => panic!("ver, indice, saca, vale o sumas"),
    }
}
