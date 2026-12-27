// ---------------- marcos (<iframe>) ----------------
// Cada marco es otro programa (user/corola/marco.c) que pinta aparte: aquí se le dice dónde está y cuánto mide, se le pasan el ratón y las
// teclas, y se hablan con postMessage. Lo de dentro no se puede tocar desde fuera (contentDocument), igual que en un <iframe sandbox>
const MCS = new Map(); let marcoPul = null, marcoEn = null;   // número → elemento; el que tiene un botón pulsado dentro; el que está debajo del ratón
const caraMarco = e => { const r = e.getBoundingClientRect(), sx = e.offsetWidth ? r.width / e.offsetWidth || 1 : 1, sy = e.offsetHeight ? r.height / e.offsetHeight || 1 : 1; return { x: r.left + e.clientLeft * sx, y: r.top + e.clientTop * sy, w: e.clientWidth, h: e.clientHeight, sx, sy }; };
const cierraMarco = e => { const m = e._mc; if (!m) return; MCS.delete(m.i); oc(e, '_mc', null); if (marcoPul === e) marcoPul = null; if (marcoEn === e) marcoEn = null; Z.sis('marcoCierra', m.i); };
const cargaMarco = e => { if (e._mp) return; oc(e, '_mp', true); tarea(() => { oc(e, '_mp', false); if (e.isConnected) abreMarco(e); }); };
const abreMarco = e => { // un documento propio (srcdoc, blob:, data: o el que vino con la app); lo de fuera no se abre dentro
  const s = e.getAttribute('srcdoc'), u = s === null && e.getAttribute('src'); let b = null; if (s !== null) b = '\ufeff' + s; else if (u) { const r = resuelve(u), d = /^(data|blob):/i.test(r) ? bytesUrl(r) : incluido(r); if (d && /^$|html/i.test(d.tipo)) b = d.b; else if (/^https?:/.test(r)) Z.dice(1, `<iframe>: ${r} es de otro sitio y no se abre dentro de la app`); }
  cierraMarco(e); oc(e, '_html', b); if (b === null) { Z.mapa(e, 0); avisa(e, 'load'); return; }
  const c = caraMarco(e), sb = e.getAttribute('sandbox'), i = Z.sis('marcoAbre', b instanceof Uint8Array ? b : Z.aUtf8(b), c.w, c.h, sb !== null && !/(^|\s)allow-scripts(\s|$)/i.test(sb)); if (!i) { Z.dice(1, 'No se puede abrir otro <iframe>: hay demasiados'); avisa(e, 'load'); return; }
  if (!Z.mapa(e)) { const m = Z.lienzo(1, 1); Z.mapa(e, m); oc(e, '_g', Z.guarda(m)); } Z.sis('marcoMapa', i, Z.mapa(e)); oc(e, '_mc', { i, k: '', listo: false, cola: [] }); MCS.set(i, e); if (conFoco === e) Z.sis('marcoFoco', i);
};
const miraMarcos = () => { for (const [i, e] of [...MCS]) { if (!e.isConnected) { cierraMarco(e); continue; } const c = caraMarco(e), m = e._mc, k = [c.w, c.h, c.x, c.y, Z.ancho()].join(); if (k !== m.k) { m.k = k; Z.sis('marcoMide', i, c.w, c.h, c.x, c.y); } } };
const aMarco = (e, que, x, y, b) => { if (!e._mc) return; const c = caraMarco(e); Z.sis('marcoRaton', e._mc.i, que, (x - c.x) / c.sx, (y - c.y) / c.sy, b); };
// lo que se ve de un marco desde fuera
class VentanaMarco {
  constructor(e) { oculto(this, { _e: e }); } postMessage(d) { const m = this._e._mc; if (!m) return; const b = empaca(clona(d)); if (m.listo) Z.sis('marcoDi', m.i, b); else m.cola.push(b); }
  focus() { this._e.focus(); } blur() {} close() {} get closed() { return !this._e.isConnected; } get parent() { return W; } get top() { return W; } get length() { return 0; } get name() { return this._e.name; }
  print() { const b = this._e._html; if (b) Z.sis('imprimeHtml', typeof b === 'string' ? b : Z.deUtf8(b, 0)); }
  get document() { const e = this._e; let s = ''; return { open() { s = ''; return this; }, write(...a) { s += a.join(''); }, writeln(...a) { s += a.join('') + '\n'; }, close() { e.srcdoc = s; }, get readyState() { return e._mc && !e._mc.listo ? 'loading' : 'complete'; } }; }
}
const ventanaMarco = e => { if (!e.isConnected) return null; if (!e._vm) oc(e, '_vm', new VentanaMarco(e)); return e._vm; };
// si esta app es, a su vez, un marco de otra
const deFuera = Z.sis('madre') ? { postMessage(d) { Z.sis('marcoDi', 0, empaca(clona(d))); }, closed: false, focus() {}, blur() {} } : null; if (deFuera) { oculto(deFuera, { window: deFuera, self: deFuera, parent: deFuera, top: deFuera }); W.parent = W.top = deFuera; }
const diceMarco = (i, que, b) => { // que: 1 un recado, 2 ha terminado de cargar, 3 se ha cerrado
  const e = i ? MCS.get(i) : null; if (i && !e) return; if (que === 1) { suceso(W, MessageEvent, 'message', { data: desempaca(new Uint8Array(b)), origin: 'null', source: i ? ventanaMarco(e) : deFuera }); return; }
  if (que === 2) { const m = e._mc; m.listo = true; for (const x of m.cola.splice(0)) Z.sis('marcoDi', i, x); avisa(e, 'load'); } else if (que === 3) { MCS.delete(i); oc(e, '_mc', null); if (marcoPul === e) marcoPul = null; if (marcoEn === e) marcoEn = null; }
};
// lo que solo tienen las apps que trae el sistema (el conversor): instalar lo que hacen y abrirlo en Firefox
{ const d = Z.sis('delSistema'); if (d) { const f = que => (n, s) => !!Z.sis(que, String(n).replace(/[/\\:*?"<>|\0-\x1f]/g, '_'), Z.aUtf8(String(s))); W.ruflux = Object.freeze({ firefox: !!d[0], lengua: +d[1], instala: f('instala'), abre: f('abreFuera') }); } }
