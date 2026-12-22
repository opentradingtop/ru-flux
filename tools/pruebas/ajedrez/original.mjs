// El motor del ESCAQUE original en HTML, contestando a lo mismo que igual.rs.   node original.mjs ESCAQUE.html CUANTAS SEMILLA
import fs from 'node:fs'; const h = fs.readFileSync(process.argv[2], 'utf8'), i = h.indexOf('<script id="eng">') + 17; (0, eval)(h.slice(i, h.indexOf('</script>', i))); const { Pos, search, perft, START } = globalThis.ESQ;
let s = +process.argv[4] >>> 0; const azar = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s; }; const sal = [];
for (const [f, d] of [[START, 4], ['r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1', 3], ['8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1', 4], ['r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1', 3]]) sal.push('perft ' + perft(new Pos(f), d));
const FIN = { mate: 'Mate', stalemate: 'Ahogado', fifty: 'Cincuenta', insufficient: 'Insuficiente', threefold: 'Triple' }; let p = new Pos(), fuera = 0;
for (let k = 0; k < +process.argv[3]; k++) {
  const l = p.legal(), fin = p.status(); sal.push(p.fen() + ' ' + p.evaluate(), ' ' + l.map(m => p.san(m)).join(' '), ' ' + (fin ? `Some(${FIN[fin]})` : 'None') + ' ' + ['w', 'b'].map(c => p.hanging(c).map(x => x.s + x.t).join(',')).join(';') + ' ' + (p.threatMate(p.turn)?.san ?? '-'));
  if (k % 7 === 0 && !fin) { const r = search(new Pos(p.fen()), { depth: k % 21 === 0 ? 3 : 2, time: 1e12 }); sal.push(` motor ${r.uci} ${r.score} ${r.depth} ${r.nodes}`); }
  if (fin || fuera > 160) { p = new Pos(); fuera = 0; continue; } p.play(l[azar() % l.length]); fuera++; }
console.log(sal.join('\n'));
