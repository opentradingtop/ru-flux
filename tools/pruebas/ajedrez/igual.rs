// Contesta por la salida a lo mismo que tools/pruebas/ajedrez/original.mjs, para compararlos. Con `hoja`, una lamina de las piezas en PPM.
use ru_ajedrez::*;
fn azar(s: &mut u32) -> u32 { *s ^= *s << 13; *s ^= *s >> 17; *s ^= *s << 5; *s }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "hoja" {
        let (l, mut px) = (96, vec![]); let p: Vec<_> = b"KQRBNPkqrbnp".iter().map(|&p| piezas::dibuja(p, l)).collect();
        for y in 0..2 * l { for x in 0..6 * l { let (f, c) = (y / l, x / l); let v = p[f * 6 + c][y % l * l + x % l]; let g = if (f + c) % 2 == 0 { 0xFFE2A1u32 } else { 0xE0782F }; let k = v >> 24; for s in [16, 8, 0] { px.push((((g >> s & 255) * (255 - k) + (v >> s & 255) * k) / 255) as u8); } } }
        use std::io::Write; let mut o = std::io::stdout(); write!(o, "P6 {} {} 255\n", 6 * l, 2 * l).unwrap(); o.write_all(&px).unwrap(); return;
    }
    let (n, semilla): (usize, u32) = (a[1].parse().unwrap(), a[2].parse().unwrap()); let (mut s, mut p, mut fuera) = (semilla, Pos::nueva(), 0);
    for (f, d) in [(INICIO, 4), ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 3), ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 4), ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 3)] { println!("perft {}", Pos::de(f).cuenta(d)); }
    for i in 0..n {
        let l = p.legales(); let fin = p.fin();
        println!("{} {}", p.fen(), p.valora()); println!(" {}", l.iter().map(|&m| p.san(m)).collect::<Vec<_>>().join(" "));
        println!(" {:?} {} {}", fin, [true, false].map(|c| p.sueltas(c).iter().map(|h| format!("{}{}", h.s, h.pieza as char)).collect::<Vec<_>>().join(",")).join(";"), p.amenaza_de_mate().map_or("-".into(), |x| x.1));
        if i % 7 == 0 && fin.is_none() { let r = piensa(&p, Piensa { prof: if i % 21 == 0 { 3 } else { 2 }, ms: 1 << 40, ruido: 0 }, &mut 1, &mut || Some(0)); println!(" motor {} {} {} {}", r.m.unwrap().uci(), r.nota, r.prof, r.nodos); }
        if fin.is_some() || fuera > 160 { p = Pos::nueva(); fuera = 0; continue; }
        p.juega(l[azar(&mut s) as usize % l.len()]); fuera += 1;
    }
}
