// ---------------- una página de Internet (Flamboyán) ----------------
// Lo que una página tiene y una app no: dirección, historial, enlaces que llevan a otro sitio, formularios que se mandan, módulos y hojas de
// estilo de la red. PAG es null en una app. Quién puede pedir qué se decide en C (user/corola/pagina.c); aquí no se guarda nada que importe
const di = (l, b) => Z.sis('di', l, b), limpioT = s => String(s).replace(/[\t\r\n]+/g, ' ');
// al abrirse, y cuando ya se sabe la dirección de verdad
const ponPagina = () => {
  const v = Z.sis('pagina'); PAG.url = v[0]; PAG.ref = v[1]; PAG.origen = v[3]; PAG.base = v[4]; PAG.cuantas = v[5]; PAG.pest = v[6]; PAG.arriba = v[9]; PAG.y = v[10]; PAG.u = new URL(/^\w+:/.test(PAG.url) ? PAG.url : 'about:blank'); historia[0].url = PAG.u.href; doc._base = PAG.base || undefined;
  W.origin = PAG.origen; W.isSecureContext = /^https:/.test(PAG.url) || /^http:\/\/(localhost|127\.|\[::1\])/.test(PAG.url); Object.defineProperty(doc, 'title', { configurable: true, get: () => tituloDe(doc), set(v) { ponTitulo(doc, v); } });
};
const mismoOrigen = u => { try { return new URL(u).origin === PAG.origen; } catch { return false; } };
// irse a otra dirección. o: metodo, destino, tipo y cuerpo (de un formulario), reemplaza, fondo (en una pestaña nueva, sin ir a ella)
const navega = (u, o = {}) => {
  u = resuelve(u); if (/^javascript:/i.test(u)) { correEnlace(u); return true; } if (/^(blob|data):/i.test(u)) { const d = bytesUrl(u); if (d && /^(text\/|image\/|$)/.test(d.tipo) && /^data:|^blob:/i.test(u)) di('muestra\t' + limpioT(d.tipo.split(';')[0] || 'text/plain') + '\t' + (o.destino === '_blank' ? 1 : 0), d.b); return true; }
  if (/^(mailto|tel):/i.test(u)) { di('fuera\t' + limpioT(u)); return true; } if (!o.cuerpo && (!o.destino || o.destino === '_self') && !o.fondo && u.includes('#') && u.split('#')[0] === location.href.split('#')[0]) { vaA(u.slice(u.indexOf('#')), o.reemplaza); return true; }
  if (/^about:blank/i.test(u)) return false; return !!Z.sis('ve', u, o.metodo || 'GET', o.destino || '_self', o.tipo || '', o.cuerpo || null, o.reemplaza ? 1 : estadoDoc !== 'complete' ? 2 : 0, o.fondo ? 1 : 0);
};
const correEnlace = h => { let c = h.replace(/^\s*javascript:/i, ''); try { c = decodeURIComponent(c); } catch {} if (c && c !== 'void(0)' && c !== 'void(0);') Z.corre(c, 'enlace', false); };
// a dónde va: el target del enlace o del formulario, el de <base>, o este mismo sitio
const destinoDe = (e, atr = 'target') => { const t = e.getAttribute(atr) || (doc.querySelector('base[target]') || e).getAttribute('target') || ''; if (!t || t === '_self' || t === W.name) return '_self'; if (/^_(parent|top)$/i.test(t)) return t.toLowerCase(); return '_blank'; };
const enlacePagina = (a, ev) => {
  const h = a.getAttribute('href') ?? a.getAttribute('xlink:href'); if (h === null) return; if (/^\s*javascript:/i.test(h)) return correEnlace(h);
  const u = resuelve(h); if (a.hasAttribute && a.hasAttribute('download')) { if (/^(blob|data):/i.test(u)) return baja(u, a.download); if (mismoOrigen(u)) return void Z.sis('bajaUrl', u, a.download || ''); }
  const t = destinoDe(a), marco = t === '_blank' && MCS.size ? [...MCS.values()].find(e => e.name && e.name === a.getAttribute('target')) : null; if (marco) { marco.src = u; return; }
  const nueva = ev && (ev.ctrlKey || ev.metaKey || ev.button === 1); navega(u, { destino: nueva ? '_blank' : t, fondo: nueva && !ev.shiftKey });
};
const formularioPagina = (f, b) => {
  const at = (n, d) => (b && b.getAttribute('form' + n)) || f.getAttribute(n) || d; let u = resuelve(at('action', '') || location.href); const m = at('method', 'get').toLowerCase(), t = destinoDe(b && b.hasAttribute('formtarget') ? b : f, b && b.hasAttribute('formtarget') ? 'formtarget' : 'target'); if (PAG.san & 8) return; if (/^javascript:/i.test(u)) return correEnlace(u);
  const d = new FormData(f, b), ev = suceso(f, Event, 'formdata'); void ev; if (b && b.type === 'image' && b.localName === 'input') { const n = b.name ? b.name + '.' : ''; d.append(n + 'x', '0'); d.append(n + 'y', '0'); }
  const planos = new URLSearchParams([...d].map(([k, v]) => [k, v instanceof File ? v.name : v.replace(/\r?\n/g, '\r\n')])); if (m !== 'post') { const x = new URL(u); if (/^https?:|^flamboyan:/.test(u)) x.search = planos.toString(); return void navega(x.href, { destino: t }); }
  const e = at('enctype', '').toLowerCase(); let c, tipo; if (e === 'multipart/form-data') [c, tipo] = d._cuerpo(); else if (e === 'text/plain') { c = Z.aUtf8([...d].map(([k, v]) => k + '=' + (v instanceof File ? v.name : v)).join('\r\n') + '\r\n'); tipo = 'text/plain'; } else { c = Z.aUtf8(planos.toString()); tipo = 'application/x-www-form-urlencoded'; } navega(u, { metodo: 'POST', destino: t, tipo, cuerpo: c });
};

// ---- lo que la página carga de la red para sí misma: guiones, hojas, imágenes, letras. modo: 1 como fetch (CORS), 2 como un <script> ----
const trae = (u, modo = 2) => new Promise((si, no) => { const v = []; let c = null; pide('GET', u, new Headers({ accept: '*/*' }), null, { cab(e, t, uf) { c = { ok: e >= 200 && e < 300, tipo: deCabeceras(t).get('content-type') || '', url: uf || u }; }, trozo(b) { v.push(b); }, fin() { c.b = v.length ? juntaBytes(v) : new Uint8Array(0); si(c); }, mal(e) { if (e !== 'rastreador') Z.dice(1, `${u}: ${e}`); no(new TypeError('Failed to fetch')); } }, modo, modo === 1 ? 1 : 2, 0); });
const TRAIDO = new Map(), traeUna = (u, modo) => { const k = modo + ' ' + u; let p = TRAIDO.get(k); if (!p) { p = trae(u, modo); p.catch(nada); TRAIDO.set(k, p); } return p; };
const textoCon = (r, cs) => { const c = /charset=["']?([\w-]+)/i.exec(r.tipo)?.[1] || cs || 'utf-8'; return new TextDecoder(c).decode(r.b); };
// módulos: antes de correr uno se traen los que importa, y los de esos. Los que se piden con import() ya en marcha, entonces
const MODULOS = new Map(), IMPORTA = /(?:^|[;\s}])(?:import|export)\s*(?:[\w$*{}\s,"'-]+?\s*from\s*)?["']([^"'\n]+)["']/g;
const MODVIENE = new Map(), vieneModulo = u => { let p = MODVIENE.get(u); if (!p) { p = traeUna(u, 1).then(r => { if (!r.ok) throw 0; if (/json/i.test(r.tipo)) r.b = Z.aUtf8('export default ' + textoCon(r)); MODULOS.set(u, r.b); return r; }).catch(() => { MODVIENE.delete(u); throw new TypeError('Failed to fetch dynamically imported module: ' + u); }); MODVIENE.set(u, p); } return p; };
const traeModulo = async (u, vistos = new Set()) => { if (vistos.has(u) || /^(data|blob):/i.test(u)) return; vistos.add(u); const r = await vieneModulo(u); await traeImportados(Z.deUtf8(r.b, 0), r.url || u, vistos); };   // vistos: dos que se importan el uno al otro no se esperan para siempre
const traeImportados = async (s, base, vistos = new Set()) => { const v = new Set(); for (const [, x] of s.matchAll(IMPORTA)) try { v.add(cualModulo(x, base)); } catch {} await Promise.all([...v].map(u => traeModulo(u, vistos).catch(e => Z.dice(2, e.message)))); };
// hojas de estilo: las direcciones de dentro son relativas a la hoja, y lo que importan va delante
const hojaDeRed = async (u, hondo = 0) => { const r = await traeUna(u, 2); if (!r.ok) throw r; return hojaArreglada(textoCon(r).replace(/^\ufeff/, ''), r.url || u, hondo); };
const hojaArreglada = async (s, base, hondo = 0) => {
  s = s.replace(/url\(\s*(['"]?)(?!data:|blob:|#|https?:)([^'")]+)\1\s*\)/gi, (m, c, x) => { try { return `url("${new URL(x, base).href}")`; } catch { return m; } }); if (!/@import/i.test(s)) return s;
  const v = []; s = s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/@import\s+(?:url\(\s*)?["']?([^"')\s;]+)["']?\s*\)?\s*([^;]*);/gi, (m, x, medio) => { v.push([x, medio.trim()]); return ''; }); if (hondo > 4) return s;
  const t = await Promise.all(v.map(async ([x, medio]) => { try { const h = await hojaDeRed(new URL(x, base).href, hondo + 1); return medio && !/^(layer|supports)/i.test(medio) ? `@media ${medio}{${h}}` : h; } catch { return ''; } })); return t.join('\n') + '\n' + s;
};
// lo que se puede ir pidiendo mientras tanto, para no esperar de uno en uno
const adelanta = () => { for (const e of doc.querySelectorAll('script[src]')) { const t = (e.getAttribute('type') || '').trim(); if (!esJs(t) || e.hasAttribute('nomodule') || Z.sis('sinGuiones')) continue; const u = resuelve(e.getAttribute('src')); if (!/^https?:/i.test(u)) continue; if (t === 'module') traeModulo(u).catch(nada); else traeUna(u, e.hasAttribute('crossorigin') ? 1 : 2); } };

// ---- lo que se le cuenta a la ventana ----
let ultTitulo = null, ultEnlace = '', ultIcono = null, yBien = 0;
const cuentaPagina = () => { const e = conRaton && conRaton.isConnected && conRaton.closest ? conRaton.closest('a[href],area[href]') : null, h = e ? resuelve(e.getAttribute('href') || '') : ''; if (h !== ultEnlace) { ultEnlace = h; di('enlace\t' + limpioT(h).slice(0, 600)); } const y = Math.round(W.scrollY); if (y !== yBien && !PAG.marco) { yBien = y; di('pos\t' + y); } };
const miraTitulo = () => { const t = doc.title; if (t !== ultTitulo) { ultTitulo = t; Z.sis('titulo', t); } };
const miraIcono = async () => { // el dibujo del sitio, ya descifrado: 32 × 32 puntos
  if (PAG.marco || PAG.interna || !/^https?:/.test(PAG.url)) return; const l = [...doc.querySelectorAll('link[rel~=icon],link[rel="shortcut icon"],link[rel=apple-touch-icon]')].filter(e => e.getAttribute('href')), mejor = l.find(e => /svg|png/i.test(e.type + e.href)) || l[0], u = mejor ? resuelve(mejor.getAttribute('href')) : new URL('/favicon.ico', PAG.url).href; if (u === ultIcono) return; ultIcono = u;
  try { const d = /^(data|blob):/i.test(u) ? bytesUrl(u) : await traeUna(u, 2); if (d.ok === false) return; const b = await createImageBitmap(new Blob([d.b], { type: d.tipo })), c = new OffscreenCanvas(32, 32), x = c.getContext('2d'), k = Math.min(32 / b.width, 32 / b.height); x.drawImage(b, (32 - b.width * k) / 2, (32 - b.height * k) / 2, b.width * k, b.height * k); di('icono\t32', new Uint8Array(x.getImageData(0, 0, 32, 32).data.buffer)); } catch {}
};
const menuPagina = () => { const e = conRaton && conRaton.isConnected ? conRaton : doc.body, a = e && e.closest ? e.closest('a[href],area[href]') : null, i = e && e.localName === 'img' ? e.currentSrc || e.src : '', s = String(seleccion).trim(), esc = !!conFoco && (Z.seEscribe(conFoco) || Z.editable(conFoco)); di(`menu\t${a ? limpioT(resuelve(a.getAttribute('href'))) : ''}\t${/^data:/i.test(i) ? 'data:' : limpioT(i)}\t${esc ? 1 : 0}\t${s ? 1 : 0}`, Z.aUtf8(s.slice(0, 300))); };

// ---- buscar en la página ----
const llano = s => s.normalize ? s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '') : s.toLowerCase(); let halladas = [], hallada = -1, buscado = '';
const textosVistos = function* (n) { for (let c = n.firstChild; c; c = c.nextSibling) if (c.nodeType === 3) yield c; else if (c.nodeType === 1 && !/^(script|style|noscript|template|textarea|select|option|head|title)$/.test(c.localName)) yield* textosVistos(c); };
const buscaEn = (q, dir, otra) => {
  const k = llano(q); if (!k) { halladas = []; hallada = -1; buscado = ''; seleccion.removeAllRanges(); return di('hallado\t0\t0'); }
  if (k !== buscado || otra) { const antes = hallada >= 0 && halladas[hallada] ? halladas[hallada] : null; halladas = []; buscado = k; for (const t of textosVistos(doc.body)) { const s = t.data; if (s.length < k.length && s.length < q.length) continue; const m = llano(s); if (m.length !== s.length) { const u = s.toLowerCase(); for (let i = -1; (i = u.indexOf(q.toLowerCase(), i + 1)) >= 0;) halladas.push([t, i, q.length]); continue; } for (let i = -1; (i = m.indexOf(k, i + 1)) >= 0;) halladas.push([t, i, k.length]); if (halladas.length > 5000) break; }
    halladas = halladas.filter(([t]) => { const p = t.parentNode; return p && p.getClientRects().length > 0; }); hallada = antes ? halladas.findIndex(([t, i]) => t === antes[0] && i >= antes[1]) : halladas.findIndex(([t]) => t.parentNode.getBoundingClientRect().bottom > 0); if (hallada < 0) hallada = 0; }
  else if (halladas.length) hallada = (hallada + dir + halladas.length) % halladas.length;
  if (!halladas.length) { seleccion.removeAllRanges(); return di('hallado\t0\t0'); } const [t, i, l] = halladas[hallada], r = doc.createRange(); r.setStart(t, i); r.setEnd(t, i + l); seleccion.removeAllRanges(); seleccion.addRange(r); const c = r.getBoundingClientRect(); if (c.top < 60 || c.bottom > W.innerHeight - 40 || c.left < 0 || c.right > W.innerWidth) t.parentNode.scrollIntoView({ block: 'center' }); di(`hallado\t${hallada + 1}\t${halladas.length}`);
};

// ---- vista de lectura: el trozo con más texto, solo con sus párrafos, títulos, listas e imágenes ----
const paraLeer = () => {
  const nota = new Map(); for (const p of doc.querySelectorAll('p,pre,blockquote,li')) { const s = p.textContent.trim(); if (s.length < 60 || p.closest('nav,footer,aside,header,form,[role=navigation]')) continue; const enl = [...p.querySelectorAll('a')].reduce((n, a) => n + a.textContent.length, 0); if (enl > s.length / 2) continue; let k = s.length + (s.split(/[,;:.]/).length * 12); for (let q = p.parentNode, i = 0; q && q.nodeType === 1 && q !== doc.documentElement && i < 3; q = q.parentNode, i++, k /= 2) nota.set(q, (nota.get(q) || 0) + k); }
  let mejor = doc.querySelector('article') || null, alta = mejor ? (nota.get(mejor) || 0) * 1.3 : 0; for (const [e, k] of nota) if (k > alta) { mejor = e; alta = k; } if (!mejor || alta < 300) return null;
  const E = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;'), VALE = /^(p|h[1-6]|ul|ol|li|blockquote|pre|code|em|strong|b|i|a|br|figure|figcaption|table|thead|tbody|tr|td|th|sup|sub|hr|dl|dt|dd)$/, FUERA = /^(script|style|noscript|nav|aside|form|button|iframe|svg|footer|input|select|template)$/;
  const f = n => { let r = ''; for (const c of n.childNodes) { if (c.nodeType === 3) r += E(c.data); else if (c.nodeType === 1) { const t = c.localName; if (FUERA.test(t) || c.getAttribute('aria-hidden') === 'true' || (!c.getClientRects().length && t !== 'br')) continue; if (t === 'img') { const u = resuelve(c.currentSrc || c.getAttribute('src') || ''); if (/^https?:/.test(u) && c.naturalWidth !== 1) r += `<img src="${E(u)}" alt="${E(c.alt || '')}">`; continue; } const d = f(c); if (!VALE.test(t)) { r += /^(div|section|article|main|header)$/.test(t) ? `<div>${d}</div>` : d; continue; } r += t === 'a' ? `<a href="${E(resuelve(c.getAttribute('href') || ''))}">${d}</a>` : t === 'br' || t === 'hr' ? `<${t}>` : `<${t}>${d}</${t}>`; } } return r; };
  const h = doc.querySelector('h1'), autor = doc.querySelector('meta[name=author]'); return { t: (h && h.textContent.trim()) || doc.title, a: autor ? autor.content : '', h: f(mejor) };
};

// ---- lo que manda la ventana ----
const ventana = (l, b) => {
  const [q, a, c] = l.split('\t'), s = () => Z.deUtf8(new Uint8Array(b), 0);
  if (q === 'busca') buscaEn(s(), +a, c === '1'); else if (q === 'ir') { const antes = location.href; enHist = +a; while (historia.length <= enHist) historia.push({ st: null, url: antes }); const h = historia[enHist]; h.url = c || h.url; PAG.u = new URL(h.url); Z.sis('direccion', h.url); suceso(W, PopStateEvent, 'popstate', { state: h.st }); if (location.href !== antes) { if (antes.split('#')[0] === location.href.split('#')[0]) { suceso(W, HashChangeEvent, 'hashchange', { oldURL: antes, newURL: location.href }); vaFrag(location.hash); } } }
  else if (q === 'copia') copia(a === '1'); else if (q === 'pegaYa') pega(); else if (q === 'todo') { if (conFoco && Z.seEscribe(conFoco)) conFoco.select(); else ordenEditar('selectall'); } else if (q === 'imprime') W.print();
  else if (q === 'lee') { const r = paraLeer(); if (r) di(`lectura\t${limpioT(r.t)}\t${limpioT(r.a)}`, Z.aUtf8(r.h)); else di('lectura'); } else if (q === 'copiaImagen') { const e = conRaton; if (e && e.localName === 'img') try { const k = new OffscreenCanvas(e.naturalWidth, e.naturalHeight); k.getContext('2d').drawImage(e, 0, 0); di(`copiaimagen\t${k.width}\t${k.height}`, new Uint8Array(k.getContext('2d').getImageData(0, 0, k.width, k.height).data.buffer)); } catch {} } else if (q === 'guardaImagen') { const e = conRaton; if (e && e.localName === 'img') { const u = e.currentSrc; if (/^(data|blob):/i.test(u)) baja(u, 'imagen'); else Z.sis('bajaUrl', u, ''); } }
  else if (q === 'datos') { if (locales) W.localStorage._otra(); }
  else if (q === 'interna') suceso(W, CustomEvent, 'flamboyan', { detail: s() });
};
