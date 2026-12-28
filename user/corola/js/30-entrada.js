// ---------------- foco, ratón y teclado ----------------
let conRaton = null, ratonX = 0, ratonY = 0, botonesR = 0, arrastra = null, valorAntes = null, campoDe = null, pulsoEn = null, clicsR = 0, eligiendo = false, conBarra = null;
const esCampo = e => !!e && (e.localName === 'input' || e.localName === 'textarea' || e.localName === 'select');
const enfocableDesde = e => { while (e && e.nodeType === 1) { if (Z.enfocable(e)) return e; e = e.parentNode; } return null; };
const enfoca = (e, tecla = false, quieto = false) => {
  if (e && !Z.enfocable(e)) { if (e.localName === 'label' && e.control) return enfoca(e.control, tecla); return; }
  if (e === conFoco) return;
  const a = conFoco; conFoco = e; Z.foco(e, tecla); if (a && a._mc || e && e._mc) Z.sis('marcoFoco', e && e._mc ? e._mc.i : 0);
  if (a) { cambiado(a); if (a.isConnected) { suceso(a, FocusEvent, 'blur', { relatedTarget: e }); suceso(a, FocusEvent, 'focusout', { bubbles: true, relatedTarget: e }); } }
  if (conFoco !== e) return;
  if (e) { if (esCampo(e)) { campoDe = e; valorAntes = e.value; } if (tecla && Z.seEscribe(e) && e.localName === 'input') e.select(); suceso(e, FocusEvent, 'focus', { relatedTarget: a }); suceso(e, FocusEvent, 'focusin', { bubbles: true, relatedTarget: a }); if (tecla && !quieto && conFoco === e) Z.ensena(e, 3, false); }
};
// «change» al salir de un campo en el que se ha escrito
const cambiado = e => { if (campoDe === e && valorAntes !== null && Z.seEscribe(e) && e.value !== valorAntes) { valorAntes = e.value; avisa(e, 'change', true); } };
const entradaDe = (e, tipo = 'insertText', data = null) => suceso(e, InputEvent, 'input', { bubbles: true, inputType: tipo, data });
const decide = e => { valorAntes = e.value; avisa(e, 'change', true); };
const modsDe = m => ({ shiftKey: !!(m & 1), ctrlKey: !!(m & 2), altKey: !!(m & 4), metaKey: !!(m & 8) });
const ratonDe = (x, y, o) => ({ bubbles: true, cancelable: true, composed: true, view: W, clientX: x, clientY: y, screenX: x, screenY: y, ...o });
const puntero = o => ({ pointerId: 1, pointerType: 'mouse', isPrimary: true, width: 1, height: 1, pressure: o.buttons ? 0.5 : 0, ...o });
const caminoDe = e => { const v = []; while (e && e.nodeType === 1) { v.push(e); e = e.parentNode; } return v; };
const cambiaEncima = (a, b, o) => {
  if (a === b) return; const va = caminoDe(a), vb = caminoDe(b), sa = new Set(va), sb = new Set(vb);
  const uno = (e, n, rel, bur) => { suceso(e, PointerEvent, 'pointer' + n, puntero({ ...o, bubbles: bur, cancelable: bur, relatedTarget: rel })); suceso(e, MouseEvent, 'mouse' + n, { ...o, bubbles: bur, cancelable: bur, relatedTarget: rel }); };
  if (a && a.isConnected) uno(a, 'out', b, true); for (const e of va) if (!sb.has(e) && e.isConnected) uno(e, 'leave', b, false);
  if (b) uno(b, 'over', a, true); for (const e of vb.reverse()) if (!sa.has(e)) uno(e, 'enter', a, false);
};
const clicDe = (e, x, y, o, n = 1) => { const ev = suceso(e, PointerEvent, 'click', puntero(ratonDe(x, y, { ...o, detail: n, button: 0, buttons: 0, pressure: 0 }))); return deOficio(e, ev); };
const antesDelClic = e => { const c = e.closest && e.closest('input'); return c && (c.type === 'checkbox' || c.type === 'radio') ? c : null; };
// casillas: cambian antes de avisar del clic y, si alguien lo impide, vuelven a como estaban
const clicEntero = (e, x, y, o, n) => {
  const c = antesDelClic(e); if (!c || Z.desactivado(c)) return clicDe(e, x, y, o, n);
  return clicCasilla(c, () => suceso(e, PointerEvent, 'click', puntero(ratonDe(x, y, { ...o, detail: n, button: 0, buttons: 0, pressure: 0 }))));
};
const clicCasilla = (c, avisaClic) => {
  const era = c.checked, duda = c.indeterminate, otro = c.type === 'radio' && c.name ? [...(c.form || doc).querySelectorAll('input[type=radio]')].find(r => r !== c && r.name === c.name && r.checked) : null;
  if (c.type === 'checkbox') { c.indeterminate = false; c.checked = !era; } else c.checked = true;
  const ev = avisaClic(); if (ev.defaultPrevented) { c.checked = era; c.indeterminate = duda; if (otro) otro.checked = true; } else if (c.checked !== era) { entradaDe(c, ''); avisa(c, 'change', true); }
  return ev;
};
HTMLInputElement.prototype.click = function () { if (Z.desactivado(this)) return; if (this.type === 'checkbox' || this.type === 'radio') clicCasilla(this, () => suceso(this, PointerEvent, 'click', puntero(ratonDe(0, 0, {})))); else clicDe(this, 0, 0, {}); };
Object.defineProperty(HTMLInputElement.prototype, 'click', { enumerable: false });

// lo que hace cada elemento por sí solo cuando nadie lo impide
const deOficio = (e, ev) => {
  if (ev.defaultPrevented) return ev;
  if (ev.type === 'click') {
    for (let p = e; p && p.nodeType === 1; p = p.parentNode) {
      const n = p.localName;
      if (n === 'a' || n === 'area') { if (p.getAttribute('href') !== null || p.hasAttribute('xlink:href')) { sigueEnlace(p, ev); break; } }
      else if (n === 'button') { if (Z.desactivado(p)) break; const f = p.form, pop = p.getAttribute('popovertarget'); if (pop) { const d = doc.getElementById(pop); const q = (p.getAttribute('popovertargetaction') || '').toLowerCase(); if (d && d.popover !== null) d.togglePopover(q === 'show' ? true : q === 'hide' ? false : undefined); } if (f) { if (p.type === 'submit') pideEnvio(f, p); else if (p.type === 'reset') f.reset(); } break; }
      else if (n === 'input') { const t = p.type; if (Z.desactivado(p)) break; if (t === 'submit' || t === 'image') { if (p.form) pideEnvio(p.form, p); } else if (t === 'reset') { if (p.form) p.form.reset(); } else if (t === 'file') eligeArchivos(p); break; }
      else if (n === 'label') { const c = p.control; if (c && c !== e && !c.contains(e) && !Z.desactivado(c)) { const t = c.type; if (t !== 'checkbox' && t !== 'radio' && t !== 'button') enfoca(c); c.click(); } break; }
      else if (n === 'summary') { const d = p.parentNode; if (d && d.localName === 'details' && d.querySelector('summary') === p) { d.open = !d.open; break; } }
      else if (n === 'select' || n === 'textarea' || n === 'option') break;
    }
  } else if (ev.type === 'submit') enviaForm(e, ev.submitter);
  return ev;
};
const pideEnvio = (f, b) => { if (!f.noValidate && !(b && b.hasAttribute('formnovalidate')) && !f.reportValidity()) return; const ev = suceso(f, SubmitEvent, 'submit', { bubbles: true, cancelable: true, submitter: b }); if (!ev.defaultPrevented) enviaForm(f, b); };
const enviaForm = (f, b) => { if ((f.getAttribute('method') || '').toLowerCase() === 'dialog' || (b && b.getAttribute('formmethod') === 'dialog')) { const d = f.closest('dialog'); if (d) d.close(b ? b.value : undefined); return; } if (PAG) return formularioPagina(f, b); const a = f.getAttribute('action') || ''; if (/^mailto:|^https?:/i.test(a)) { const q = new URLSearchParams([...new FormData(f)].map(([k, v]) => [k, String(v)])).toString(); Z.sis('abre', a + (a.includes('?') ? '&' : '?') + q); } };
const sigueEnlace = (a, ev) => {
  if (PAG) return enlacePagina(a, ev);
  const h = a.getAttribute('href') ?? a.getAttribute('xlink:href'); if (/^\s*javascript:/i.test(h)) { const c = decodeURIComponent(h.replace(/^\s*javascript:/i, '')); if (c && c !== 'void(0)' && c !== 'void(0);') Z.corre(c, 'enlace', false); return; }
  if (a.hasAttribute && a.hasAttribute('download')) { baja(a.href, a.download); return; }
  if (h[0] === '#') { vaA(h); return; } if (h === '') return;
  const u = resuelve(h); if (/^blob:|^data:/.test(u)) { baja(u, '', a.target === '_blank'); return; } Z.sis('abre', u);
};
const vaFrag = h => { let id = h.slice(1); try { id = decodeURIComponent(id); } catch {} const e = id ? doc.getElementById(id) || doc.querySelector(`a[name="${CSS.escape(id)}"]`) : null; if (e) e.scrollIntoView(); else if (!id || id === 'top') W.scrollTo(0, 0); };
const vaA = (h, reemplaza) => { if (PAG) { const antes = PAG.u.href, u = antes.split('#')[0] + (h === '#' ? '' : h), otra = u !== antes; if (otra) ponEstado(null, u, !reemplaza); vaFrag(h); if (otra) tarea(() => { suceso(W, PopStateEvent, 'popstate', { state: null }); suceso(W, HashChangeEvent, 'hashchange', { oldURL: antes, newURL: PAG.u.href }); }); return; } const antes = W.location.href; sitio.hash = h === '#' ? '' : h; const id = decodeURIComponent(h.slice(1)), e = id ? doc.getElementById(id) || doc.querySelector(`a[name="${CSS.escape(id)}"]`) : null; if (e) e.scrollIntoView(); else if (h === '#' || h === '#top') W.scrollTo(0, 0); if (W.location.href !== antes) { historia.push({ st: null, url: W.location.href }); enHist = historia.length - 1; tarea(() => { suceso(W, PopStateEvent, 'popstate', { state: null }); suceso(W, HashChangeEvent, 'hashchange', { oldURL: antes, newURL: W.location.href }); }); } };

const hoy = () => { const d = new Date(); return [d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes()]; };
const abrePropio = e => { if (Z.desactivado(e) || (e.localName === 'input' && e.readOnly)) return false; if (e.localName === 'input' && e.type === 'file') { eligeArchivos(e); return true; } campoDe = e; valorAntes = e.value; return Z.abreFlota(e, ...hoy()); };
const TIENE_FLOTA = new Set(['date', 'time', 'datetime-local', 'month', 'week', 'color']);
const flotaDice = (e, r) => { if (r >= 2) entradaDe(e, ''); if (r === 3) decide(e); };

// un movimiento o un botón del ratón. que: 0 mueve, 1 pulsa, 2 suelta, 3 sale de la ventana
const raton = (que, x, y, boton, mods, clics) => {
  const mx = x - ratonX, my = y - ratonY; if (!ratonFijo) { ratonX = x; ratonY = y; } const fuera = que === 3;
  if (que === 1) botonesR |= boton === 0 ? 1 : boton === 2 ? 2 : 4; else if (que === 2) botonesR &= ~(boton === 0 ? 1 : boton === 2 ? 2 : 4);
  const f = Z.flota(); if (f && !fuera) { const r = Z.flotaRaton(x, y, que === 1 ? 1 : que === 2 ? 2 : 0, 0); if (r) { flotaDice(f, r); return 1; } if (que === 1) Z.cierraFlota(); }
  let e = fuera ? null : ratonFijo || Z.en(x, y); const o = ratonDe(ratonX, ratonY, { ...modsDe(mods), buttons: botonesR, button: que === 0 ? 0 : boton, movementX: mx, movementY: my });
  if (arrastra) return arrastraDice(que, x, y, e, o);
  // encima de un marco, es para lo de dentro; si el botón se pulsó dentro, hasta que se suelte
  const mq = marcoPul || (e && e._mc && !captura && !eligiendo && !conBarra && !ratonDebajo ? e : null);
  if (mq) { if (fuera) return 0; if (conRaton !== mq) { const a = conRaton; conRaton = mq; Z.encima(mq); cambiaEncima(a, mq, o); } if (que === 1) { marcoPul = mq; enfoca(mq); } aMarco(mq, que, x, y, boton); if (que === 2 && !botonesR) marcoPul = null; marcoEn = mq; return 0; }
  if (marcoEn) { aMarco(marcoEn, 3, x, y, 0); marcoEn = null; }
  if (que === 0 || fuera) {
    if (conBarra) { if (Z.barra(conBarra, x)) entradaDe(conBarra, ''); }
    else if (eligiendo) { if (campoDe && eligiendo === campoDe) Z.campoRaton(campoDe, x, y, 0, false); else { Z.eligeTexto(x, y, 0); eligeDice(); } }
    else if (pulsoEn && botonesR === 1 && (Math.abs(x - pulsoEn.x) > 4 || Math.abs(y - pulsoEn.y) > 4) && pulsoEn.arr) { const a = pulsoEn.arr; pulsoEn.arr = null; if (empiezaArrastre(a, x, y, o)) return 1; }
    if (fuera && botonesR) return 0;
    const d = captura || e; if (d !== conRaton && !captura) { const a = conRaton; conRaton = d; Z.encima(d); cambiaEncima(a, d, o); }
    if (d && d.isConnected) { suceso(d, PointerEvent, 'pointermove', puntero(o)); suceso(d, MouseEvent, 'mousemove', o); } return 0;
  }
  if (!e) { if (que === 2) { eligiendo = false; conBarra = null; } return 0; }
  const d = captura || e;
  if (que === 1) {
    ratonDebajo = e; clicsR = clics; cierraPopovers(d); const pr = suceso(d, PointerEvent, 'pointerdown', puntero(o)).defaultPrevented, md = pr || Z.desactivado(e) ? pr : suceso(d, MouseEvent, 'mousedown', { ...o, detail: clics }).defaultPrevented; toque('touchstart', d, x, y);
    if (boton === 0) Z.pulsado(e);
    pulsoEn = { x, y, e, arr: boton === 0 ? e.closest && (e.closest('[draggable="true"]')) : null }; if (md || boton === 1) return 0;
    const c = esCampo(e) ? e : null, foc = enfocableDesde(e); if (foc || conFoco) enfoca(foc); if (boton !== 0) return 0;
    if (c && !Z.desactivado(c)) {
      const t = c.type; if (c.localName === 'select' && !c.multiple) { if (Z.flota() === c) Z.cierraFlota(); else abrePropio(c); }
      else if (c.localName === 'select') { const op = Z.en(x, y); if (op && op.localName === 'option') { if (!o.ctrlKey) for (const q of c.options) q.selected = false; op.selected = !op.selected; entradaDe(c, ''); decide(c); } }
      else if (t === 'range') { conBarra = c; if (Z.barra(c, x)) entradaDe(c, ''); } else if (TIENE_FLOTA.has(t)) abrePropio(c);
      else if (Z.seEscribe(c)) { campoDe = c; if (valorAntes === null) valorAntes = c.value; if (t === 'number' && x > c.getBoundingClientRect().right - 20) { if (Z.pasos(c, y < c.getBoundingClientRect().top + c.offsetHeight / 2 ? 1 : -1)) { entradaDe(c, ''); decide(c); } } else { Z.campoRaton(c, x, y, Math.min(clics, 3), o.shiftKey); eligiendo = c; } }
      return 0;
    }
    if (pulsoEn.arr) return 0; if (o.shiftKey && Z.sitios()) Z.eligeTexto(x, y, 0); else Z.eligeTexto(x, y, Math.min(clics, 3)); eligiendo = true; eligeDice(); return 0;
  }
  // suelta
  const barra = conBarra; eligiendo = false; conBarra = null; Z.pulsado(null); toque('touchend', d, x, y);
  suceso(d, PointerEvent, 'pointerup', puntero(o)); if (!Z.desactivado(e)) suceso(d, MouseEvent, 'mouseup', { ...o, detail: clicsR }); if (captura) { const c = captura; captura = null; suceso(c, PointerEvent, 'lostpointercapture', { bubbles: true, pointerId: 1 }); }
  if (barra) decide(barra); const ab = ratonDebajo; ratonDebajo = null; if (!ab || !e.isConnected && !captura) return 0;
  let com = e; if (ab !== e) { const s = new Set(caminoDe(ab)); while (com && com.nodeType === 1 && !s.has(com)) com = com.parentNode; if (!com || com.nodeType !== 1) return 0; }
  if (Z.desactivado(com)) return 0;
  if (boton === 0) { clicEntero(com, x, y, o, clicsR); if (clicsR === 2) suceso(com, MouseEvent, 'dblclick', { ...o, detail: 2 }); }
  else if (boton === 2) { if (!suceso(com, PointerEvent, 'contextmenu', puntero({ ...o, button: 2 })).defaultPrevented) return 2; } else { const ev = suceso(com, PointerEvent, 'auxclick', puntero(o)); if (PAG && boton === 1 && !ev.defaultPrevented) { const a = com.closest('a[href],area[href]'); if (a) enlacePagina(a, { button: 1 }); } }
  return 0;
};
// los toques: solo para quien mira touchstart y no tiene nada para el ratón (juegos pensados para el móvil)
let conToque = false; empieza.touchstart = () => { conToque = true; };
const toque = (tipo, e, x, y) => { if (!conToque || !e.isConnected) return; let hay = false, ot = false; for (let p = e; p; p = p.parentNode) { const m = p[OY]; if (m) { hay = hay || !!(m.touchstart && m.touchstart.length); ot = ot || !!((m.mousedown && m.mousedown.length) || (m.pointerdown && m.pointerdown.length) || (m.click && m.click.length)); } } if (!hay || ot) return; const t = { identifier: 1, target: e, clientX: x, clientY: y, pageX: x + W.scrollX, pageY: y + W.scrollY, screenX: x, screenY: y, radiusX: 1, radiusY: 1, force: 1 }, v = tipo === 'touchend' ? [] : [t]; suceso(e, TouchEvent, tipo, { bubbles: true, cancelable: true, touches: v, targetTouches: v, changedTouches: [t] }); };
const rueda = (x, y, dx, dy, mods) => { const f = Z.flota(); if (f && Z.flotaRaton(x, y, 3, dy)) return; const e = Z.en(x, y) || doc.documentElement; if (e._mc) { const c = caraMarco(e); Z.sis('marcoRueda', e._mc.i, (x - c.x) / c.sx, (y - c.y) / c.sy, dx, dy); return; } const ev = suceso(e, WheelEvent, 'wheel', ratonDe(x, y, { ...modsDe(mods), deltaX: dx, deltaY: dy, buttons: botonesR })); if (ev.defaultPrevented) return; if (f) Z.cierraFlota(); if (e === conFoco && e.type === 'number' && Z.pasos(e, dy < 0 ? 1 : -1)) { entradaDe(e, ''); return; } Z.rueda(e, mods & 1 ? dy : dx, mods & 1 ? 0 : dy); };

const CLAVES = { Enter: 13, Escape: 27, Tab: 9, Backspace: 8, Delete: 46, Insert: 45, Home: 36, End: 35, PageUp: 33, PageDown: 34, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Shift: 16, Control: 17, Alt: 18, Meta: 91, CapsLock: 20, ' ': 32, Pause: 19, ScrollLock: 145, NumLock: 144, ContextMenu: 93, ';': 186, '=': 187, ',': 188, '-': 189, '.': 190, '/': 191, '`': 192, '[': 219, '\\': 220, ']': 221, "'": 222 };
const claveDe = k => CLAVES[k] || (/^F\d+$/.test(k) ? 111 + +k.slice(1) : k.length === 1 ? k.toUpperCase().charCodeAt(0) : 0);
// una tecla. Devuelve 1 si la app (o el campo) se la ha quedado
const tecla = (baja, k, code, mods, repite) => {
  const e = conFoco && conFoco.isConnected ? conFoco : doc.body || doc.documentElement, o = { ...modsDe(mods), key: k, code, keyCode: claveDe(k), repeat: !!repite, bubbles: true, cancelable: true, composed: true, view: W, location: /Right$/.test(code) && /^(Shift|Control|Alt|Meta)/.test(code) ? 2 : code.startsWith('Numpad') ? 3 : 0 };
  if (!e) return 0; if (!baja) { suceso(e, KeyboardEvent, 'keyup', o); return 0; }
  const f = Z.flota(); if (suceso(e, KeyboardEvent, 'keydown', o).defaultPrevented) return 1;
  if (f && Z.flota() === f) { const r = Z.flotaTecla(k); if (r) { flotaDice(f, r); return 1; } }
  if ((k.length === 1 || k === 'Enter') && !o.ctrlKey && !o.altKey && !o.metaKey) { if (suceso(e, KeyboardEvent, 'keypress', { ...o, charCode: k === 'Enter' ? 13 : k.codePointAt(0), keyCode: k === 'Enter' ? 13 : k.codePointAt(0) }).defaultPrevented) return 1; }
  if (o.ctrlKey && !o.altKey) { const l = k.toLowerCase(); if (l === 'c' || l === 'x') return copia(l === 'x') ? 1 : 0; if (l === 'v') return pega() ? 1 : 0; }
  if (Z.editable(e)) return teclaEditable(e, k, o) ? 1 : 0;
  if (esCampo(e) || e.localName === 'button') {
    if (Z.seEscribe(e) && !o.ctrlKey && (k.length === 1 || k === 'Enter' || k === 'Backspace' || k === 'Delete')) { const ev = suceso(e, InputEvent, 'beforeinput', { bubbles: true, cancelable: true, data: k.length === 1 ? k : null, inputType: k === 'Enter' ? 'insertLineBreak' : k === 'Backspace' ? 'deleteContentBackward' : k === 'Delete' ? 'deleteContentForward' : 'insertText' }); if (ev.defaultPrevented) return 1; }
    if (e.localName === 'input' && e.type === 'radio' && /^Arrow/.test(k)) { const g = [...(e.form || doc).querySelectorAll('input[type=radio]')].filter(r => r.name === e.name && !r.disabled), i = g.indexOf(e), n = g[(i + (k === 'ArrowDown' || k === 'ArrowRight' ? 1 : g.length - 1)) % g.length]; if (n && n !== e) { enfoca(n, true); n.click(); } return 1; }
    if (e.localName === 'button' && (k === 'Enter' || k === ' ')) { e.click(); return 1; }
    const r = Z.campoTecla(e, mods & 3, k);
    if (r & 2) entradaDe(e, k === 'Backspace' ? 'deleteContentBackward' : k === 'Delete' ? 'deleteContentForward' : k === 'Enter' ? 'insertLineBreak' : 'insertText', k.length === 1 ? k : null); if (r & 8) decide(e);
    if (r & 4) { cambiado(e); const fo = e.form; if (fo) { const b = [...fo.elements].find(x => (x.localName === 'button' || x.localName === 'input') && (x.type === 'submit' || x.type === 'image')); if (b) { if (!b.disabled) b.click(); } else if ([...fo.elements].filter(x => Z.seEscribe(x) && x.localName === 'input').length < 2) pideEnvio(fo, null); } }
    if (r & 16) { if (e.localName === 'select' || TIENE_FLOTA.has(e.type)) abrePropio(e); else if (k === ' ' || e.type !== 'checkbox' && e.type !== 'radio') e.click(); }
    if (r) return 1;
  }
  if (k === 'Tab' && !o.ctrlKey && !o.altKey) { const n = Z.sigueFoco(conFoco, o.shiftKey); if (n) enfoca(n, true); return 1; }
  if (k === 'Escape') { const po = [...doc.querySelectorAll(':popover-open')].filter(p => p.popover === 'auto').pop(); if (po) { po.hidePopover(); return 1; } const d = [...doc.querySelectorAll('dialog[open]')].filter(d => Z.est(d) & 4096).pop(); if (d) { if (!suceso(d, Event, 'cancel', { cancelable: true }).defaultPrevented) d.close(); return 1; } if (ratonFijo) { sueltaRaton(); return 1; } if (enCompleta) { pantallaCompleta(null); return 1; } }
  if (k === 'Enter' && e.localName === 'a') { e.click(); return 1; } if ((k === 'Enter' || k === ' ') && e.localName === 'summary') { e.click(); return 1; }
  if (o.ctrlKey && k.toLowerCase() === 'a') { Z.eligeTexto(0, 0, 5); eligeDice(); return 1; } if (o.ctrlKey && k.toLowerCase() === 'p') { W.print(); return 1; }
  if (o.ctrlKey || o.altKey || o.metaKey) return 0;
  const alto = W.innerHeight * 0.88, d = { ArrowDown: [0, 48], ArrowUp: [0, -48], ArrowRight: [48, 0], ArrowLeft: [-48, 0], PageDown: [0, alto], PageUp: [0, -alto], ' ': [0, o.shiftKey ? -alto : alto], Home: [0, -1e7], End: [0, 1e7] }[k]; if (d) { Z.rueda(e, d[0], d[1]); return 1; }
  return 0;
};

// ---- arrastrar y soltar ----
class DataTransferItem { constructor(k, t, v) { this.kind = k; this.type = t; this._v = v; } getAsString(f) { if (this.kind === 'string' && f) tarea(() => f(this._v)); } getAsFile() { return this.kind === 'file' ? this._v : null; } webkitGetAsEntry() { const f = this._v; return this.kind !== 'file' ? null : { isFile: true, isDirectory: false, name: f.name, fullPath: '/' + f.name, file: c => tarea(() => c(f)) }; } getAsFileSystemHandle() { return Promise.resolve(this._v && this._v._ruta ? new FileSystemFileHandle(this._v._ruta) : null); } }
class DataTransfer {
  constructor() { this._d = new Map(); this._f = []; this.dropEffect = 'none'; this.effectAllowed = 'all'; }
  setData(t, v) { this._d.set(t === 'text' ? 'text/plain' : String(t).toLowerCase(), String(v)); } getData(t) { return this._d.get(t === 'text' ? 'text/plain' : String(t).toLowerCase()) || ''; } clearData(t) { if (t) this._d.delete(t); else this._d.clear(); } setDragImage() {}
  get types() { const v = [...this._d.keys()]; if (this._f.length) v.push('Files'); return v; } get files() { return listaArchivos(this._f); }
  get items() { const s = this, v = [...[...this._d].map(([t, x]) => new DataTransferItem('string', t, x)), ...this._f.map(f => new DataTransferItem('file', f.type, f))]; v.add = (x, t) => { if (typeof x === 'string') s.setData(t, x); else s._f.push(x); }; v.clear = () => { s._d.clear(); s._f = []; }; return v; }
}
const empiezaArrastre = (a, x, y, o) => { const dt = new DataTransfer(); dt.dropEffect = 'move'; const h = a.localName === 'a' && a.href; if (h) { dt.setData('text/uri-list', h); dt.setData('text/plain', h); } if (suceso(a, DragEvent, 'dragstart', { ...o, dataTransfer: dt }).defaultPrevented) return false; eligiendo = false; Z.eligeTexto(0, 0, 4); arrastra = { a, dt, en: null, vale: false }; Z.pulsado(null); Z.sis('arrastre', 1); return true; };
const arrastraDice = (que, x, y, e, o) => {
  const g = arrastra, dt = g.dt, di = (t, n, m) => suceso(t, DragEvent, n, { ...o, cancelable: m !== false, dataTransfer: dt, relatedTarget: null });
  if (que === 0 || que === 3) { if (g.a && g.a.isConnected) di(g.a, 'drag'); if (e !== g.en) { const v = g.en; g.en = e; if (e) di(e, 'dragenter'); if (v && v.isConnected) di(v, 'dragleave', false); } g.vale = false; if (e) { const t = di(e, 'dragover'); g.vale = t.defaultPrevented || Z.editable(e) || esCampo(e) && Z.seEscribe(e); } return 1; }
  if (que === 2) { arrastra = null; ratonDebajo = null; Z.sis('arrastre', 0); if (e && g.vale) { const s = di(e, 'drop'); if (!s.defaultPrevented) { const tx = dt.getData('text/plain'); if (dt._f.length && e.localName === 'input' && e.type === 'file') { e.files = dt._f; entradaDe(e, ''); avisa(e, 'change', true); } else if (tx && (Z.editable(e) || Z.seEscribe(e))) { enfoca(enfocableDesde(e)); meteTexto(tx); } } } else if (g.en && g.en.isConnected) di(g.en, 'dragleave', false); if (!g.vale) dt.dropEffect = 'none'; if (g.a && g.a.isConnected) di(g.a, 'dragend', false); return 1; }
  return 1;
};
// archivos soltados desde el escritorio
const sueltan = (x, y, rutas) => { const dt = new DataTransfer(); dt._f = rutas.map(archivoDe); dt.dropEffect = 'copy'; const e = Z.en(x, y) || doc.body, o = ratonDe(x, y, {}); arrastra = { a: null, dt, en: null, vale: false }; arrastraDice(0, x, y, e, o); const v = arrastra.vale; if (!v && e.localName === 'input' && e.type === 'file') arrastra.vale = true; arrastraDice(2, x, y, e, o); return v; };

// ---- portapapeles ----
const PP = { texto: '', html: '' };
const meteTexto = s => { const e = conFoco; if (!e) return false; if (Z.editable(e)) { meteEnSitio(String(s)); return true; } if (Z.seEscribe(e) && Z.campoMete(e, String(s))) { entradaDe(e, 'insertFromPaste', String(s)); return true; } return false; };
const copia = corta => {
  const e = conFoco, campo = e && Z.seEscribe(e), dt = new DataTransfer(), ev = suceso(e || doc.body, ClipboardEvent, corta ? 'cut' : 'copy', { bubbles: true, cancelable: true, clipboardData: dt });
  if (ev.defaultPrevented) { const t = dt.getData('text/plain'); PP.html = dt.getData('text/html'); PP.texto = t; Z.sis('copia', t); return true; }
  const t = campo ? Z.campoElegido(e) : Z.elegido(); if (!t) return false; PP.texto = t; PP.html = !campo && e && Z.editable(e) ? htmlElegido() : ''; Z.sis('copia', t);
  if (corta) { if (campo) { if (Z.campoMete(e, '')) entradaDe(e, 'deleteByCut'); } else if (e && Z.editable(e)) borraElegido(e, 'deleteByCut'); } return true;
};
const pega = () => {
  const t = Z.sis('pega') || '', dt = new DataTransfer(); if (t) dt.setData('text/plain', t); if (t && t === PP.texto && PP.html) dt.setData('text/html', PP.html); const im = Z.sis('pegaImagen'); if (im) dt._f.push(new File([im], 'imagen.png', { type: 'image/png' }));
  const e = conFoco || doc.body; if (suceso(e, ClipboardEvent, 'paste', { bubbles: true, cancelable: true, clipboardData: dt }).defaultPrevented) return true; if (!t) return false;
  if (Z.editable(e) && dt.getData('text/html')) { meteHtml(dt.getData('text/html')); return true; } return meteTexto(t);
};

// ---- lo elegido y los trozos (Selection, Range) ----
const largoDe = n => n.nodeType === 3 || n.nodeType === 8 ? n.data.length : n.childNodes.length;
const indiceDe = n => { let i = 0; while ((n = n.previousSibling)) i++; return i; };
const compara = (a, i, b, j) => { if (a === b) return i < j ? -1 : i > j ? 1 : 0; const p = a.compareDocumentPosition(b); if (p & 16) { let c = b; while (c.parentNode !== a) c = c.parentNode; return indiceDe(c) < i ? 1 : -1; } if (p & 8) { let c = a; while (c.parentNode !== b) c = c.parentNode; return indiceDe(c) < j ? -1 : 1; } return p & 4 ? -1 : 1; };
class Range {
  constructor() { this.startContainer = this.endContainer = doc; this.startOffset = this.endOffset = 0; }
  get collapsed() { return this.startContainer === this.endContainer && this.startOffset === this.endOffset; }
  get commonAncestorContainer() { let a = this.startContainer; while (a && !a.contains(this.endContainer)) a = a.parentNode; return a; }
  setStart(n, o) { this.startContainer = n; this.startOffset = o; if (compara(n, o, this.endContainer, this.endOffset) > 0 || Z.cima(n) !== Z.cima(this.endContainer)) { this.endContainer = n; this.endOffset = o; } }
  setEnd(n, o) { this.endContainer = n; this.endOffset = o; if (compara(this.startContainer, this.startOffset, n, o) > 0 || Z.cima(n) !== Z.cima(this.startContainer)) { this.startContainer = n; this.startOffset = o; } }
  setStartBefore(n) { this.setStart(n.parentNode, indiceDe(n)); } setStartAfter(n) { this.setStart(n.parentNode, indiceDe(n) + 1); } setEndBefore(n) { this.setEnd(n.parentNode, indiceDe(n)); } setEndAfter(n) { this.setEnd(n.parentNode, indiceDe(n) + 1); }
  selectNode(n) { this.setStartBefore(n); this.setEndAfter(n); } selectNodeContents(n) { this.startContainer = this.endContainer = n; this.startOffset = 0; this.endOffset = largoDe(n); }
  collapse(ini) { if (ini) { this.endContainer = this.startContainer; this.endOffset = this.startOffset; } else { this.startContainer = this.endContainer; this.startOffset = this.endOffset; } }
  cloneRange() { const r = new Range(); r.startContainer = this.startContainer; r.startOffset = this.startOffset; r.endContainer = this.endContainer; r.endOffset = this.endOffset; return r; } detach() {}
  compareBoundaryPoints(h, r) { const [a, i] = h === 0 || h === 3 ? [this.startContainer, this.startOffset] : [this.endContainer, this.endOffset], [b, j] = h === 0 || h === 1 ? [r.startContainer, r.startOffset] : [r.endContainer, r.endOffset]; return compara(a, i, b, j); }
  comparePoint(n, o) { return compara(n, o, this.startContainer, this.startOffset) < 0 ? -1 : compara(n, o, this.endContainer, this.endOffset) > 0 ? 1 : 0; } isPointInRange(n, o) { return this.comparePoint(n, o) === 0; }
  intersectsNode(n) { const p = n.parentNode; if (!p) return true; const i = indiceDe(n); return compara(p, i, this.endContainer, this.endOffset) < 0 && compara(p, i + 1, this.startContainer, this.startOffset) > 0; }
  // los textos que toca, con la parte de cada uno
  _textos() { const v = [], c = this.commonAncestorContainer; if (!c) return v; const mira = n => { if (n.nodeType === 3) { if (!this.intersectsNode(n) && n !== this.startContainer && n !== this.endContainer) return; const a = n === this.startContainer ? this.startOffset : 0, b = n === this.endContainer ? this.endOffset : n.data.length; if (b > a) v.push([n, a, b]); } else for (let h = n.firstChild; h; h = h.nextSibling) if (this.intersectsNode(h)) mira(h); }; mira(c); return v; }
  toString() { return this._textos().map(([n, a, b]) => n.data.slice(a, b)).join(''); }
  cloneContents() { return this._saca(false); } extractContents() { return this._saca(true); } deleteContents() { this._saca(true); }
  _saca(quita) {
    const f = doc.createDocumentFragment(); if (this.collapsed) return f; let { startContainer: a, startOffset: i, endContainer: b, endOffset: j } = this;
    if (a === b && a.nodeType === 3) { f.append(a.data.slice(i, j)); if (quita) { a.data = a.data.slice(0, i) + a.data.slice(j); this.collapse(true); } return f; }
    const c = this.commonAncestorContainer, parte = n => { // copia de n con solo lo de dentro del trozo
      const ini = compara(n.parentNode, indiceDe(n), a, i) >= 0, fin = compara(n.parentNode, indiceDe(n) + 1, b, j) <= 0; if (ini && fin) { if (quita) return n; return n.cloneNode(true); }
      if (n.nodeType === 3) { const p = n === a ? i : 0, q = n === b ? j : n.data.length, t = doc.createTextNode(n.data.slice(p, q)); if (quita) n.data = n.data.slice(0, p) + n.data.slice(q); return t; }
      const k = n.cloneNode(false); for (const h of [...n.childNodes]) if (this.intersectsNode(h) || h === a || h === b) k.appendChild(parte(h)); return k; };
    const v = [...c.childNodes].filter(h => this.intersectsNode(h)); const antesDe = quita && c.contains(a) && a !== c ? (() => { let x = a; while (x.parentNode !== c) x = x.parentNode; return x; })() : null;
    for (const h of v) f.appendChild(parte(h)); if (quita) { if (a.nodeType === 3 && a.isConnected) { this.setStart(a, Math.min(i, a.data.length)); this.collapse(true); } else if (antesDe && antesDe.parentNode === c) { this.setStart(c, indiceDe(antesDe) + 1); this.collapse(true); } else { this.setStart(c, Math.min(i, c.childNodes.length)); this.collapse(true); } } return f;
  }
  insertNode(n) { let { startContainer: a, startOffset: i } = this; const u = n.nodeType === 11 ? n.lastChild : n; if (a.nodeType === 3) { const r = i >= a.data.length ? a.nextSibling : i === 0 ? a : a.splitText(i); a.parentNode.insertBefore(n, r); } else a.insertBefore(n, a.childNodes[i] || null); if (u && this.collapsed) this.setEndAfter(u); }
  surroundContents(n) { const f = this.extractContents(); n.replaceChildren(f); this.insertNode(n); this.selectNode(n); }
  createContextualFragment(s) { return trozoDe(s); }
  getClientRects() { const v = []; for (const [n, a, b] of this._textos()) v.push(...Z.rectsTexto(n, a, b)); if (!v.length) { let n = this.startContainer; if (n.nodeType === 3) { const i = this.startOffset, q = Z.rectsTexto(n, Math.max(0, i - 1), Math.max(1, i)); if (q && q.length) { const r = q[q.length - 1]; v.push(new DOMRect(i ? r.right : r.x, r.y, 0, r.height)); } } else if (n.getBoundingClientRect && this.commonAncestorContainer) { const h = n.childNodes[this.startOffset]; if (h && h.getBoundingClientRect) v.push(h.getBoundingClientRect()); } } return v; }
  getBoundingClientRect() { const v = this.getClientRects(); if (!v.length) return new DOMRect(); let a = 1e9, b = 1e9, c = -1e9, d = -1e9; for (const r of v) { a = Math.min(a, r.left); b = Math.min(b, r.top); c = Math.max(c, r.right); d = Math.max(d, r.bottom); } return new DOMRect(a, b, c - a, d - b); }
}
for (const [k, v] of Object.entries({ START_TO_START: 0, START_TO_END: 1, END_TO_END: 2, END_TO_START: 3 })) { Object.defineProperty(Range, k, { value: v }); Object.defineProperty(Range.prototype, k, { value: v }); }
class Selection {
  _s() { const v = Z.sitios(); return v && v[0] && v[2] ? v : null; }
  get anchorNode() { const s = this._s(); return s && s[0]; } get anchorOffset() { const s = this._s(); return s ? s[1] : 0; } get focusNode() { const s = this._s(); return s && s[2]; } get focusOffset() { const s = this._s(); return s ? s[3] : 0; } get baseNode() { return this.anchorNode; } get extentNode() { return this.focusNode; }
  get isCollapsed() { const s = this._s(); return !s || s[0] === s[2] && s[1] === s[3]; } get rangeCount() { return this._s() ? 1 : 0; } get type() { return !this._s() ? 'None' : this.isCollapsed ? 'Caret' : 'Range'; } get direction() { return 'forward'; }
  getRangeAt() { const s = this._s(); if (!s) throw falla('IndexSizeError', "Failed to execute 'getRangeAt' on 'Selection': 0 is not a valid index."); const r = new Range(), al = compara(s[0], s[1], s[2], s[3]) > 0; [r.startContainer, r.startOffset, r.endContainer, r.endOffset] = al ? [s[2], s[3], s[0], s[1]] : s; return r; }
  _pon(a, i, b, j) { const [x, p] = aTexto(a, i), [y, q] = aTexto(b, j); Z.ponSitios(x, p, y, q); const ed = x && (x.nodeType === 1 ? x : x.parentNode), r = ed && Z.editable(ed) ? raizEditable(ed) : null; if (r && r !== conFoco) enfoca(r); eligeDice(); }
  removeAllRanges() { Z.eligeTexto(0, 0, 4); eligeDice(); } empty() { this.removeAllRanges(); } removeRange() { this.removeAllRanges(); } addRange(r) { this._pon(r.startContainer, r.startOffset, r.endContainer, r.endOffset); }
  collapse(n, o = 0) { if (!n) this.removeAllRanges(); else this._pon(n, o, n, o); } setPosition(n, o) { this.collapse(n, o); } collapseToStart() { const r = this.getRangeAt(0); this.collapse(r.startContainer, r.startOffset); } collapseToEnd() { const r = this.getRangeAt(0); this.collapse(r.endContainer, r.endOffset); }
  extend(n, o = 0) { const s = this._s(); if (s) this._pon(s[0], s[1], n, o); } setBaseAndExtent(a, i, b, j) { this._pon(a, i, b, j); } selectAllChildren(n) { this._pon(n, 0, n, largoDe(n)); }
  toString() { return Z.elegido(); } containsNode(n, p) { const s = this._s(); return !!s && this.getRangeAt(0).intersectsNode(n); } deleteFromDocument() { if (this._s()) this.getRangeAt(0).deleteContents(); }
  modify(a, d, g) { const s = this._s(); if (!s) return; const [n, o] = mueveSitio(s[2], s[3], d === 'forward' || d === 'right' ? 1 : -1, g === 'word'); if (a === 'extend') this._pon(s[0], s[1], n, o); else this._pon(n, o, n, o); }
}
const seleccion = new Selection(); let pendienteElige = false;
const eligeDice = () => { if (pendienteElige) return; pendienteElige = true; tarea(() => { pendienteElige = false; avisa(doc, 'selectionchange'); }); };
const raizEditable = e => { if (!e) return null; if (e.nodeType !== 1) e = e.parentNode; let r = null; while (e && e.nodeType === 1 && Z.editable(e)) { r = e; e = e.parentNode; } return r; };
// un sitio (nodo, número de hijo) como sitio dentro de un texto, si lo hay
const aTexto = (n, o) => { if (n.nodeType === 3) return [n, Math.min(o, n.data.length)]; const baja = (x, fin) => { while (x && x.nodeType === 1) { const h = fin ? x.lastChild : x.firstChild; if (!h) break; x = h; } return x; }; const h = n.childNodes; if (!h.length) return [n, 0]; if (o < h.length) { const t = baja(h[o], false); if (t && t.nodeType === 3) return [t, 0]; if (o > 0) { const u = baja(h[o - 1], true); if (u && u.nodeType === 3) return [u, u.data.length]; } return [n, o]; } const t = baja(h[h.length - 1], true); return t && t.nodeType === 3 ? [t, t.data.length] : [n, h.length]; };
const cursorEn = (x, y) => { const v = Z.sitios(); Z.eligeTexto(x, y, 1); const s = Z.sitios(); if (v) Z.ponSitios(v[0], v[1], v[2], v[3]); else Z.eligeTexto(0, 0, 4); if (!s || !s[0]) return null; const r = new Range(); r.setStart(s[0], s[1]); r.collapse(true); return r; };

// ---- escribir en un contenteditable ----
const BLOQUE = /^(address|article|aside|blockquote|dd|div|dl|dt|figure|footer|form|h[1-6]|header|hr|li|main|nav|ol|p|pre|section|table|tbody|td|tfoot|th|thead|tr|ul)$/;
const esBloque = n => n.nodeType === 1 && BLOQUE.test(n.localName);
const bloqueDe = (n, raiz) => { while (n && n !== raiz && !esBloque(n)) n = n.parentNode; return n || raiz; };
const textosDe = raiz => { const v = [], w = new TreeWalker(raiz, 4); while (w.nextNode()) v.push(w.currentNode); return v; };
const mueveSitio = (n, o, d, palabra) => {
  const raiz = raizEditable(n) || doc.body; if (n.nodeType !== 3) [n, o] = aTexto(n, o);
  if (n.nodeType === 3) { const s = n.data; if (palabra) { let k = o; if (d > 0) { while (k < s.length && /\s/.test(s[k])) k++; while (k < s.length && !/\s/.test(s[k])) k++; } else { while (k > 0 && /\s/.test(s[k - 1])) k--; while (k > 0 && !/\s/.test(s[k - 1])) k--; } if (k !== o) return [n, k]; } else if (d > 0 && o < s.length) return [n, o + (/[\ud800-\udbff]/.test(s[o]) ? 2 : 1)]; else if (d < 0 && o > 0) return [n, o - (/[\udc00-\udfff]/.test(s[o - 1]) ? 2 : 1)]; }
  const v = textosDe(raiz).filter(t => t.data.trim() || t === n), i = v.indexOf(n), t = v[i + d]; if (!t) return [n, o]; const mismo = bloqueDe(t, raiz) === bloqueDe(n, raiz); return d > 0 ? [t, mismo ? Math.min(1, t.data.length) : 0] : [t, mismo ? Math.max(0, t.data.length - 1) : t.data.length];
};
let columna = null; const pasado = { v: [], i: 0, raiz: null }, haPasado = (raiz, tipo) => { const h = raiz.innerHTML; if (pasado.raiz !== raiz) { pasado.raiz = raiz; pasado.v = []; pasado.i = 0; } if (pasado.v[pasado.i - 1] !== h) { pasado.v.length = pasado.i; pasado.v.push(h); if (pasado.v.length > 100) pasado.v.shift(); pasado.i = pasado.v.length; } };
const vuelve = (raiz, d) => { if (pasado.raiz !== raiz) return false; if (d < 0 && pasado.i === pasado.v.length && pasado.v[pasado.i - 1] !== raiz.innerHTML) { pasado.v.push(raiz.innerHTML); pasado.i = pasado.v.length; } const k = pasado.i + d; if (k < 1 || k > pasado.v.length) return true; pasado.i = k; raiz.innerHTML = pasado.v[k - 1]; seleccion.selectAllChildren(raiz); seleccion.collapseToEnd(); entradaDe(raiz, d < 0 ? 'historyUndo' : 'historyRedo'); return true; };
const antesDe = (raiz, tipo, data) => !suceso(raiz, InputEvent, 'beforeinput', { bubbles: true, cancelable: true, inputType: tipo, data }).defaultPrevented;
const sitioActual = raiz => { if (!seleccion.rangeCount || !raiz.contains(seleccion.anchorNode)) { seleccion.selectAllChildren(raiz); if (seleccion.rangeCount) seleccion.collapseToEnd(); } if (seleccion.rangeCount) return seleccion.getRangeAt(0); const r = new Range(); r.selectNodeContents(raiz); r.collapse(false); return r; };
const vaciaBloque = b => { if (!b.textContent && !b.querySelector('br,img,canvas,svg,video,input')) b.append(doc.createElement('br')); };
const borraElegido = (raiz, tipo) => { raiz = raizEditable(raiz); const r = seleccion.getRangeAt(0); if (r.collapsed) return false; haPasado(raiz); const a = bloqueDe(r.startContainer, raiz), b = bloqueDe(r.endContainer, raiz); r.deleteContents(); if (a !== b && b !== raiz && b.isConnected && a.isConnected && !b.contains(a) && a !== raiz) { while (b.firstChild) a.append(b.firstChild); b.remove(); } vaciaBloque(a); seleccion.collapse(r.startContainer, Math.min(r.startOffset, largoDe(r.startContainer))); if (tipo) entradaDe(raiz, tipo); return true; };
const meteEnSitio = (s, tipo = 'insertText') => {
  const raiz = raizEditable(conFoco); if (!raiz) return; if (!antesDe(raiz, tipo, s)) return; let r = sitioActual(raiz); if (!r.collapsed) { borraElegido(raiz, null); r = seleccion.getRangeAt(0); } haPasado(raiz);
  const lin = s.split(/\r?\n/), pre = /^pre/.test(getComputedStyle(raiz).whiteSpace); if (lin.length > 1 && !pre) { lin.forEach((l, i) => { if (i) parteBloque(raiz); if (l) meteEnSitio1(l); }); } else meteEnSitio1(s); entradaDe(raiz, tipo, s);
};
const meteEnSitio1 = s => { const raiz = raizEditable(conFoco), r = sitioActual(raiz); let [n, o] = [r.startContainer, r.startOffset]; const pre = /^pre/.test(getComputedStyle(raiz).whiteSpace); if (n.nodeType !== 3) { const t = doc.createTextNode(''), h = n.childNodes[o] || null; if (h && h.localName === 'br' && !h.nextSibling) h.replaceWith(t); else n.insertBefore(t, h); n = t; o = 0; } let d = n.data; if (!pre) { if (s === ' ' && (o === 0 || o >= d.length || /[ \u00a0]/.test(d[o - 1]))) s = '\u00a0'; else if (o > 0 && d[o - 1] === '\u00a0' && s !== '\u00a0' && o > 1 && d[o - 2] !== ' ') { d = d.slice(0, o - 1) + ' ' + d.slice(o); } } n.data = d.slice(0, o) + s + d.slice(o); seleccion.collapse(n, o + s.length); };
const parteBloque = raiz => {
  const r = sitioActual(raiz); let b = bloqueDe(r.startContainer, raiz); if (b === raiz) { const p = doc.createElement('div'), linea = []; let n = r.startContainer; while (n !== raiz && n.parentNode !== raiz) n = n.parentNode; if (n === raiz) n = raiz.childNodes[Math.min(r.startOffset, raiz.childNodes.length - 1)] || null; let a = n; while (a && a.previousSibling && !esBloque(a.previousSibling) && a.previousSibling.localName !== 'br') a = a.previousSibling; let c = a; while (c && !esBloque(c)) { linea.push(c); const br = c.localName === 'br'; c = c.nextSibling; if (br) break; } const sit = [r.startContainer, r.startOffset]; raiz.insertBefore(p, a || null); for (const x of linea) p.append(x); b = p; if (sit[0] === raiz) r.selectNodeContents(p), r.collapse(false); else { r.setStart(sit[0], sit[1]); r.collapse(true); } }
  if (b.localName === 'li' && !b.textContent.trim()) { const l = b.parentNode, p = doc.createElement('div'); p.append(doc.createElement('br')); l.after(p); b.remove(); if (!l.children.length) l.remove(); seleccion.collapse(p, 0); return; }
  if (b.localName === 'pre' || b.localName === 'td' || b.localName === 'th') { r.insertNode(doc.createElement('br')); r.collapse(false); seleccion.collapse(r.startContainer, r.startOffset); return; }
  const fin = r.cloneRange(); fin.setEnd(b, b.childNodes.length); const f = fin.extractContents(), n = /^h[1-6]$/.test(b.localName) && !f.textContent ? doc.createElement('div') : b.cloneNode(false); n.removeAttribute('id'); n.append(f); b.after(n); vaciaBloque(b); vaciaBloque(n); seleccion.collapse(n, 0);
};
const juntaBloque = (raiz, atras) => { const r = seleccion.getRangeAt(0), b = bloqueDe(r.startContainer, raiz); if (b === raiz) return false; const o = atras ? b.previousElementSibling : b.nextElementSibling; if (b.localName === 'li' && atras && !o) { ordenEditar('outdent'); return true; } if (!o || !raiz.contains(o)) return false; const [a, c] = atras ? [o, b] : [b, o]; if (a.localName === 'hr' || a.localName === 'table') { a.remove(); return true; } let d = a; while (d.lastElementChild && esBloque(d.lastElementChild)) d = d.lastElementChild; const br = d.lastChild; if (br && br.localName === 'br') br.remove(); const [n, k] = aTexto(d, d.childNodes.length), s = d.childNodes.length; while (c.firstChild) d.append(c.firstChild); c.remove(); vaciaBloque(d); if (n.nodeType === 3) seleccion.collapse(n, k); else seleccion.collapse(d, s); return true; };
const teclaEditable = (e, k, o) => {
  const raiz = raizEditable(e), mover = (n, f) => { if (o.shiftKey) seleccion.extend(n, f); else seleccion.collapse(n, f); return true; };
  if (k !== 'ArrowUp' && k !== 'ArrowDown') columna = null;
  if (o.ctrlKey) { switch (k.toLowerCase()) { case 'b': return ordenEditar('bold'); case 'i': return ordenEditar('italic'); case 'u': return ordenEditar('underline'); case 'z': return vuelve(raiz, o.shiftKey ? 1 : -1); case 'y': return vuelve(raiz, 1); case 'a': seleccion.selectAllChildren(raiz); return true; } }
  const r = sitioActual(raiz);
  switch (k) {
    case 'ArrowLeft': case 'ArrowRight': { const d = k === 'ArrowRight' ? 1 : -1; if (!r.collapsed && !o.shiftKey) { if (d < 0) seleccion.collapseToStart(); else seleccion.collapseToEnd(); return true; } const [n, f] = mueveSitio(seleccion.focusNode, seleccion.focusOffset, d, o.ctrlKey); return mover(n, f); }
    case 'ArrowUp': case 'ArrowDown': { const q = new Range(); q.setStart(seleccion.focusNode, seleccion.focusOffset); q.collapse(true); const c = q.getBoundingClientRect(); if (columna === null) columna = c.x; for (let i = 1; i < 5; i++) { const y = k === 'ArrowUp' ? c.top - c.height * 0.5 * i : c.bottom + c.height * 0.5 * i, s = cursorEn(columna + 0.5, y); if (s && raiz.contains(s.startContainer) && (s.startContainer !== q.startContainer || s.startOffset !== q.startOffset)) { const z = s.getBoundingClientRect(); if (Math.abs(z.top - c.top) > 2) return mover(s.startContainer, s.startOffset); } } return true; }
    case 'Home': case 'End': { if (o.ctrlKey) { const [n, f] = aTexto(raiz, k === 'Home' ? 0 : raiz.childNodes.length); return mover(n, f); } const q = r.getBoundingClientRect(), z = raiz.getBoundingClientRect(), s = cursorEn(k === 'Home' ? z.left + 1 : z.right - 1, q.top + q.height / 2); return s ? mover(s.startContainer, s.startOffset) : true; }
    case 'Backspace': case 'Delete': { const at = k === 'Backspace'; if (!antesDe(raiz, at ? 'deleteContentBackward' : 'deleteContentForward', null)) return true; haPasado(raiz); if (!r.collapsed) borraElegido(raiz, null); else { const [n, f] = [r.startContainer, r.startOffset], [m, g] = mueveSitio(n, f, at ? -1 : 1, o.ctrlKey), b = bloqueDe(n, raiz); if (n === m && f === g || bloqueDe(m, raiz) !== b) { if (!juntaBloque(raiz, at) && n.nodeType === 1) { const h = n.childNodes[at ? f - 1 : f]; if (h && raiz.contains(h)) h.remove(); } } else { const q = new Range(); if (at) { q.setStart(m, g); q.setEnd(n, f); } else { q.setStart(n, f); q.setEnd(m, g); } q.deleteContents(); vaciaBloque(b); seleccion.collapse(q.startContainer, q.startOffset); } } entradaDe(raiz, at ? 'deleteContentBackward' : 'deleteContentForward'); return true; }
    case 'Enter': { if (!antesDe(raiz, o.shiftKey ? 'insertLineBreak' : 'insertParagraph', null)) return true; haPasado(raiz); if (!r.collapsed) borraElegido(raiz, null); if (o.shiftKey || raiz.getAttribute('contenteditable') === 'plaintext-only') { if (/^pre/.test(getComputedStyle(raiz).whiteSpace)) meteEnSitio1('\n'); else { const q = sitioActual(raiz), br = doc.createElement('br'); q.insertNode(br); if (!br.nextSibling || br.nextSibling.nodeType === 3 && !br.nextSibling.data) br.after(doc.createElement('br')); seleccion.collapse(br.parentNode, indiceDe(br) + 1); } } else parteBloque(raiz); entradaDe(raiz, o.shiftKey ? 'insertLineBreak' : 'insertParagraph'); return true; }
    case 'Tab': return false; case 'Escape': return false;
  }
  if (k.length > 2 && /^[A-Z]/.test(k) || o.ctrlKey || o.altKey || o.metaKey) return false; meteEnSitio(k); return true;
};
const htmlElegido = () => { if (!seleccion.rangeCount) return ''; const d = doc.createElement('div'); d.append(seleccion.getRangeAt(0).cloneContents()); return d.innerHTML; };
const meteHtml = h => { const raiz = raizEditable(conFoco || seleccion.anchorNode); if (!raiz) return false; haPasado(raiz); let r = sitioActual(raiz); if (!r.collapsed) { borraElegido(raiz, null); r = seleccion.getRangeAt(0); } const f = trozoDe(h), u = f.lastChild; if (!u) return true; for (const s of f.querySelectorAll('script,style,meta,link,title')) s.remove(); r.insertNode(f); if (u.isConnected) { if (u.nodeType === 3) seleccion.collapse(u, u.data.length); else seleccion.collapse(u.parentNode, indiceDe(u) + 1); } entradaDe(raiz, 'insertHTML'); return true; };
const ETIQ = { bold: ['b', 'strong'], italic: ['i', 'em'], underline: ['u'], strikethrough: ['s', 'strike', 'del'], subscript: ['sub'], superscript: ['sup'] };
const dentroDe = (n, tags, raiz) => { if (n && n.nodeType !== 1) n = n.parentNode; while (n && n !== raiz && n.nodeType === 1) { if (tags.includes(n.localName)) return n; n = n.parentNode; } return null; };
// lo elegido, envuelto trozo a trozo; f recibe cada texto (ya partido) y deja el elegido como estaba
const porTrozos = f => { const r = seleccion.getRangeAt(0), v = []; for (let [n, a, b] of r._textos()) { if (b < n.data.length) n.splitText(b); if (a > 0) n = n.splitText(a); v.push(n); } if (!v.length) return []; for (const n of v) f(n); seleccion.setBaseAndExtent(v[0], 0, v[v.length - 1], v[v.length - 1].data.length); return v; };
const envuelve = (n, e) => { n.replaceWith(e); e.append(n); };
const desenvuelve = (n, e) => { // saca a n de e: parte e (y lo que haya entre los dos) por delante y por detrás
  const corta = (p, x) => { const d = p.cloneNode(false); while (x.nextSibling) d.append(x.nextSibling); return d; };
  while (n.parentNode !== e) { const p = n.parentNode, d = corta(p, n), m = p.cloneNode(false); m.append(n); p.after(m); if (d.childNodes.length) m.after(d); if (!p.childNodes.length) p.remove(); n = m; }
  const d = corta(e, n); e.after(n); if (d.childNodes.length) n.after(d); if (!e.childNodes.length) e.remove();
};
const ordenEditar = (c, v) => {
  if (c === 'copy') return copia(false); if (c === 'cut') return copia(true); if (c === 'paste') return pega();
  const campo = conFoco && Z.seEscribe(conFoco) && !Z.editable(conFoco) ? conFoco : null; if (campo) { if (c === 'inserttext') { if (Z.campoMete(campo, String(v))) entradaDe(campo, 'insertText', String(v)); return true; } if (c === 'selectall') { campo.select(); return true; } if (c === 'delete') { Z.campoTecla(campo, 0, 'Backspace'); entradaDe(campo, 'deleteContentBackward'); return true; } if (c === 'undo' || c === 'redo') { if (Z.campoTecla(campo, 2, c === 'undo' ? 'z' : 'y') & 2) entradaDe(campo, 'historyUndo'); return true; } return false; }
  if (c === 'selectall') { Z.eligeTexto(0, 0, 5); eligeDice(); return true; }
  const raiz = raizEditable(conFoco) || raizEditable(seleccion.anchorNode); if (!raiz) return false; if (c === 'undo' || c === 'redo') return vuelve(raiz, c === 'undo' ? -1 : 1); if (c === 'stylewithcss' || c === 'defaultparagraphseparator') return true;
  haPasado(raiz); const r = sitioActual(raiz), fin = () => { entradaDe(raiz, 'format' + c); eligeDice(); return true; };
  if (ETIQ[c]) { const tags = ETIQ[c], esta = estadoEditar(c); if (r.collapsed) { if (esta) { const e = dentroDe(r.startContainer, tags, raiz), t = doc.createTextNode('\u200b'); if (e) { e.after(t); seleccion.collapse(t, 1); } } else { const e = doc.createElement(tags[0]); e.append('\u200b'); r.insertNode(e); seleccion.collapse(e.firstChild, 1); } return fin(); } porTrozos(n => { const e = dentroDe(n, tags, raiz); if (esta) { if (e) desenvuelve(n, e); } else if (!e && n.data) envuelve(n, doc.createElement(tags[0])); }); return fin(); }
  const est = { forecolor: 'color', hilitecolor: 'background-color', backcolor: 'background-color', fontname: 'font-family', fontsize: 'font-size' }[c]; if (est) { const val = c === 'fontsize' && /^\d$/.test(v) ? ['', '10px', '13px', '16px', '18px', '24px', '32px', '48px'][+v] : v; porTrozos(n => { const p = n.parentNode; if (p.localName === 'span' && p.childNodes.length === 1) p.style.setProperty(est, val); else { const s = doc.createElement('span'); s.style.setProperty(est, val); envuelve(n, s); } }); return fin(); }
  const bloques = () => { const v = [], q = r._textos(); const mete = n => { let b = bloqueDe(n, raiz); if (b === raiz) { const p = doc.createElement('div'); let a = n; while (a.parentNode !== raiz && a.parentNode) a = a.parentNode; if (a === raiz) { raiz.append(p); vaciaBloque(p); } else { while (a.previousSibling && !esBloque(a.previousSibling) && a.previousSibling.localName !== 'br') a = a.previousSibling; raiz.insertBefore(p, a); while (p.nextSibling && !esBloque(p.nextSibling)) { const x = p.nextSibling; p.append(x); if (x.localName === 'br') break; } } b = p; } if (!v.includes(b)) v.push(b); }; if (q.length) q.forEach(x => mete(x[0])); else mete(r.startContainer === raiz ? raiz.childNodes[r.startOffset] || raiz : r.startContainer); return v; };
  const guarda = [r.startContainer, r.startOffset, r.endContainer, r.endOffset], repon = () => { if (guarda[0].isConnected && guarda[2].isConnected) try { seleccion.setBaseAndExtent(guarda[0], Math.min(guarda[1], largoDe(guarda[0])), guarda[2], Math.min(guarda[3], largoDe(guarda[2]))); } catch {} };
  switch (c) {
    case 'inserttext': meteEnSitio(String(v)); return true; case 'inserthtml': return meteHtml(String(v)); case 'insertlinebreak': return teclaEditable(raiz, 'Enter', { shiftKey: true }); case 'insertparagraph': return teclaEditable(raiz, 'Enter', {}); case 'delete': return teclaEditable(raiz, 'Backspace', {}); case 'forwarddelete': return teclaEditable(raiz, 'Delete', {});
    case 'insertimage': return meteHtml(`<img src="${String(v).replace(/"/g, '&quot;')}">`); case 'inserthorizontalrule': return meteHtml('<hr><div><br></div>');
    case 'createlink': porTrozos(n => { const e = dentroDe(n, ['a'], raiz); if (e) e.href = v; else { const a = doc.createElement('a'); a.href = v; envuelve(n, a); } }); return fin(); case 'unlink': { const h = new Set(); for (const [n] of r._textos()) { const e = dentroDe(n, ['a'], raiz); if (e) h.add(e); } for (const e of h) e.replaceWith(...e.childNodes); repon(); return fin(); }
    case 'removeformat': porTrozos(n => { let e; while ((e = dentroDe(n, ['b', 'strong', 'i', 'em', 'u', 's', 'strike', 'del', 'sub', 'sup', 'span', 'font', 'mark'], raiz))) desenvuelve(n, e); }); return fin();
    case 'formatblock': { const t = String(v).replace(/[<>]/g, '').toLowerCase(); for (const b of bloques()) { if (b.localName === 'li') { const n = doc.createElement(t); n.append(...b.childNodes); b.append(n); } else { const n = doc.createElement(t); n.append(...b.childNodes); b.replaceWith(n); } } repon(); return fin(); }
    case 'justifyleft': case 'justifycenter': case 'justifyright': case 'justifyfull': for (const b of bloques()) b.style.textAlign = { justifyleft: 'left', justifycenter: 'center', justifyright: 'right', justifyfull: 'justify' }[c]; repon(); return fin();
    case 'insertunorderedlist': case 'insertorderedlist': { const t = c === 'insertorderedlist' ? 'ol' : 'ul', v = bloques(), ya = v[0].closest('li'), l = ya && ya.parentNode; if (l && raiz.contains(l) && l.localName === t) { for (const b of v) { const li = b.closest('li'), d = doc.createElement('div'); if (!li) continue; d.append(...li.childNodes); l.before(d); li.remove(); } if (!l.children.length) l.remove(); } else if (l && raiz.contains(l)) { const n = doc.createElement(t); n.append(...l.childNodes); l.replaceWith(n); } else { const n = doc.createElement(t); v[0].before(n); for (const b of v) { const li = doc.createElement('li'); li.append(...b.childNodes); n.append(li); b.remove(); } } repon(); return fin(); }
    case 'indent': for (const b of bloques()) { const li = b.closest('li'); if (li && raiz.contains(li)) { const p = li.previousElementSibling, l = doc.createElement(li.parentNode.localName); if (p) { l.append(li); p.append(l); } } else b.style.marginLeft = (parseFloat(b.style.marginLeft) || 0) + 40 + 'px'; } repon(); return fin();
    case 'outdent': for (const b of bloques()) { const li = b.closest('li'); if (li && raiz.contains(li)) { const l = li.parentNode, p = l.parentNode; if (p.localName === 'li') p.after(li); else { const d = doc.createElement('div'); d.append(...li.childNodes); l.before(d); li.remove(); } if (!l.children.length) l.remove(); } else b.style.marginLeft = Math.max(0, (parseFloat(b.style.marginLeft) || 0) - 40) + 'px'; } repon(); return fin();
  } return false;
};
const estadoEditar = c => { const n = seleccion.anchorNode; if (!n) return false; const raiz = raizEditable(n) || doc.body, e = n.nodeType === 1 ? n : n.parentNode; if (ETIQ[c]) { if (dentroDe(n, ETIQ[c], raiz)) return true; const s = getComputedStyle(e); return c === 'bold' ? +s.fontWeight >= 600 : c === 'italic' ? s.fontStyle === 'italic' : false; } if (c === 'insertunorderedlist') return !!dentroDe(n, ['ul'], raiz); if (c === 'insertorderedlist') return !!dentroDe(n, ['ol'], raiz); if (c.startsWith('justify')) { const a = getComputedStyle(bloqueDe(n, raiz)).textAlign; return ({ justifyleft: ['left', 'start'], justifycenter: ['center'], justifyright: ['right', 'end'], justifyfull: ['justify'] }[c] || []).includes(a); } return false; };
const valorEditar = c => { const n = seleccion.anchorNode; if (!n) return ''; const e = n.nodeType === 1 ? n : n.parentNode, s = getComputedStyle(e); switch (c) { case 'forecolor': return s.color; case 'backcolor': case 'hilitecolor': return s.backgroundColor; case 'fontname': return s.fontFamily; case 'fontsize': return '3'; case 'formatblock': { const b = bloqueDe(n, raizEditable(n)); return b === raizEditable(n) ? '' : b.localName; } } return ''; };
