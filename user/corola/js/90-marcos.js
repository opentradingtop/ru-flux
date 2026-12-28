// ---------------- marcos (<iframe>) ----------------
// Cada marco es otro programa (user/corola/marco.c) que pinta aparte: aquí se le dice dónde está y cuánto mide, se le pasan el ratón y las
// teclas, y se hablan con postMessage. Lo de dentro no se puede tocar desde fuera (contentDocument), igual que en un <iframe sandbox>
const MCS = new Map(); let marcoPul = null, marcoEn = null;   // número → elemento; el que tiene un botón pulsado dentro; el que está debajo del ratón
const caraMarco = e => { const r = e.getBoundingClientRect(), sx = e.offsetWidth ? r.width / e.offsetWidth || 1 : 1, sy = e.offsetHeight ? r.height / e.offsetHeight || 1 : 1; return { x: r.left + e.clientLeft * sx, y: r.top + e.clientTop * sy, w: e.clientWidth, h: e.clientHeight, sx, sy }; };
const cierraMarco = e => { const m = e._mc; if (!m) return; MCS.delete(m.i); oc(e, '_mc', null); if (marcoPul === e) marcoPul = null; if (marcoEn === e) marcoEn = null; Z.sis('marcoCierra', m.i); };
const cargaMarco = e => { if (e._mp) return; oc(e, '_mp', true); tarea(() => { oc(e, '_mp', false); if (e.isConnected) abreMarco(e); }); };
const abreMarco = e => { if (PAG) return abreMarcoPagina(e); // un documento propio (srcdoc, blob:, data: o el que vino con la app); lo de fuera no se abre dentro
  const s = e.getAttribute('srcdoc'), u = s === null && e.getAttribute('src'); let b = null; if (s !== null) b = '\ufeff' + s; else if (u) { const r = resuelve(u), d = /^(data|blob):/i.test(r) ? bytesUrl(r) : incluido(r); if (d && /^$|html/i.test(d.tipo)) b = d.b; else if (/^https?:/.test(r)) Z.dice(1, `<iframe>: ${r} es de otro sitio y no se abre dentro de la app`); }
  cierraMarco(e); oc(e, '_html', b); if (b === null) { Z.mapa(e, 0); avisa(e, 'load'); return; }
  const c = caraMarco(e), sb = e.getAttribute('sandbox'), i = Z.sis('marcoAbre', b instanceof Uint8Array ? b : Z.aUtf8(b), c.w, c.h, sb !== null && !/(^|\s)allow-scripts(\s|$)/i.test(sb)); if (!i) { Z.dice(1, 'No se puede abrir otro <iframe>: hay demasiados'); avisa(e, 'load'); return; }
  if (!Z.mapa(e)) { const m = Z.lienzo(1, 1); Z.mapa(e, m); oc(e, '_g', Z.guarda(m)); } Z.sis('marcoMapa', i, Z.mapa(e)); oc(e, '_mc', { i, k: '', listo: false, cola: [] }); MCS.set(i, e); if (conFoco === e) Z.sis('marcoFoco', i);
};
// en una página de Internet, lo de dentro es otra página, con su dirección. sandbox quita: 1 guiones, 2 su origen, 4 ventanas, 8 formularios, 16 llevarse la de fuera
const abreMarcoPagina = e => {
  const s = e.getAttribute('srcdoc'), u = s === null ? resuelve(e.getAttribute('src') || 'about:blank') : '', sb = e.getAttribute('sandbox'), P = x => new RegExp('(^|\\s)allow-' + x + '(\\s|$)', 'i').test(sb); let san = sb === null ? 0 : (P('scripts') ? 0 : 1) | (P('same-origin') ? 0 : 2) | (P('popups') ? 0 : 4) | (P('forms') ? 0 : 8) | (P('top-navigation(-by-user-activation)?') ? 0 : 16), b = null; if (s !== null) b = Z.aUtf8('\ufeff' + s); else if (/^(data|blob):/i.test(u)) { const d = bytesUrl(u); if (d && /^$|html/i.test(d.tipo)) b = d.b; san |= 2; }
  cierraMarco(e); oc(e, '_html', b); if (b === null && !/^https?:/i.test(u)) { Z.mapa(e, 0); avisa(e, 'load'); return; } const c = caraMarco(e), i = Z.sis('marcoAbre', b ? null : u, b, c.w, c.h, san); if (!i) { avisa(e, 'load'); return; }
  if (!Z.mapa(e)) { const m = Z.lienzo(1, 1); Z.mapa(e, m); oc(e, '_g', Z.guarda(m)); } Z.sis('marcoMapa', i, Z.mapa(e)); oc(e, '_mc', { i, k: '', listo: false, cola: [] }); MCS.set(i, e); if (conFoco === e) Z.sis('marcoFoco', i);
};
// los recados entre páginas dicen de qué origen son y para cuál van
const recadoDe = (d, t) => { if (!PAG) return empaca(clona(d)); if (typeof t === 'object' && t) t = t.targetOrigin; t = t === undefined || t === '/' ? PAG.origen : String(t); if (t !== '*') try { t = new URL(t).origin; } catch {} return empaca({ o: PAG.origen, t, d: clona(d) }); };
const miraMarcos = () => { for (const [i, e] of [...MCS]) { if (!e.isConnected) { cierraMarco(e); continue; } const c = caraMarco(e), m = e._mc, k = [c.w, c.h, c.x, c.y, Z.ancho()].join(); if (k !== m.k) { m.k = k; Z.sis('marcoMide', i, c.w, c.h, c.x, c.y); } } };
const aMarco = (e, que, x, y, b) => { if (!e._mc) return; const c = caraMarco(e); Z.sis('marcoRaton', e._mc.i, que, (x - c.x) / c.sx, (y - c.y) / c.sy, b); };
// lo que se ve de un marco desde fuera
class VentanaMarco {
  constructor(e) { oculto(this, { _e: e }); } postMessage(d, t) { const m = this._e._mc; if (!m) return; const b = recadoDe(d, t); if (m.listo) Z.sis('marcoDi', m.i, b); else m.cola.push(b); }
  focus() { this._e.focus(); } blur() {} close() {} get closed() { return !this._e.isConnected; } get parent() { return W; } get top() { return W; } get length() { return 0; } get name() { return this._e.name; }
  print() { const b = this._e._html; if (b) Z.sis('imprimeHtml', typeof b === 'string' ? b : Z.deUtf8(b, 0)); }
  get _lejos() { const e = this._e; if (!PAG || e.hasAttribute('srcdoc')) return false; try { const u = new URL(resuelve(e.getAttribute('src') || 'about:blank')); return /^https?:$/.test(u.protocol) && u.origin !== PAG.origen; } catch { return false; } }
  get location() { if (this._lejos) return sitioAjeno(u => { this._e.src = u; }); const e = this._e; return { get href() { return e.src || 'about:blank'; }, set href(u) { e.src = u; }, replace(u) { e.src = u; }, reload() { e.src = e.src; }, toString() { return this.href; } }; } set location(u) { this._e.src = u; }
  get document() { const e = this._e; if (this._lejos) ajeno('document'); let s = ''; return { open() { s = ''; return this; }, write(...a) { s += a.join(''); }, writeln(...a) { s += a.join('') + '\n'; }, close() { e.srcdoc = s; }, get readyState() { return e._mc && !e._mc.listo ? 'loading' : 'complete'; } }; }
}
const ventanaMarco = e => { if (!e.isConnected) return null; if (!e._vm) oc(e, '_vm', new VentanaMarco(e)); return e._vm; };
// si esta app es, a su vez, un marco de otra
// de otro sitio no se puede mirar nada: ni su documento ni su dirección
const ajeno = q => { throw falla('SecurityError', `Failed to read a named property '${q}' from 'Window': Blocked a frame with origin "${PAG ? PAG.origen : 'null'}" from accessing a cross-origin frame.`); };
const sitioAjeno = va => ({ get href() { return ajeno('href'); }, set href(u) { va(u); }, get origin() { return ajeno('origin'); }, get hostname() { return ajeno('hostname'); }, get pathname() { return ajeno('pathname'); }, get search() { return ajeno('search'); }, get hash() { return ajeno('hash'); }, replace(u) { va(u); }, toString() { return ajeno('toString'); } });
const deFuera = Z.sis('madre') && (!PAG || PAG.marco) ? { postMessage(d, t) { Z.sis('marcoDi', 0, recadoDe(d, t)); }, closed: false, focus() {}, blur() {}, get document() { return ajeno('document'); }, get location() { return sitioAjeno(() => {}); }, set location(u) {}, get localStorage() { return ajeno('localStorage'); }, get frameElement() { return ajeno('frameElement'); } } : null; if (deFuera) { oculto(deFuera, { window: deFuera, self: deFuera, parent: deFuera, top: deFuera }); W.parent = W.top = deFuera; }
const diceMarco = (i, que, b) => { // que: 1 un recado, 2 ha terminado de cargar, 3 se ha cerrado
  const e = i ? MCS.get(i) : null; if (i && !e) return; if (que === 1 && PAG) { const r = desempaca(new Uint8Array(b)); if (!r || typeof r !== 'object' || r.t !== '*' && r.t !== PAG.origen) return; suceso(W, MessageEvent, 'message', { data: r.d, origin: String(r.o), source: i ? ventanaMarco(e) : deFuera }); return; } if (que === 1) { suceso(W, MessageEvent, 'message', { data: desempaca(new Uint8Array(b)), origin: 'null', source: i ? ventanaMarco(e) : deFuera }); return; }
  if (que === 2) { const m = e._mc; m.listo = true; for (const x of m.cola.splice(0)) Z.sis('marcoDi', i, x); avisa(e, 'load'); } else if (que === 3) { MCS.delete(i); oc(e, '_mc', null); if (marcoPul === e) marcoPul = null; if (marcoEn === e) marcoEn = null; }
};
// lo que solo tienen las apps que trae el sistema (el conversor): instalar lo que hacen y abrirlo en Firefox
{ const d = Z.sis('delSistema'); if (d) { const f = que => (n, s) => !!Z.sis(que, String(n).replace(/[/\\:*?"<>|\0-\x1f]/g, '_'), Z.aUtf8(String(s))); W.ruflux = Object.freeze({ firefox: !!d[0], lengua: +d[1], instala: f('instala'), abre: f('abreFuera') }); } }
