// Corola: lo que una app web espera encontrar (window, document, sucesos, formularios, archivos, red...), hecho sobre las piezas de pega.c.
// Los archivos de esta carpeta se juntan por orden de nombre en una sola función: comparten todo lo declarado aquí.
// Z son las piezas en C; W, el objeto global. Lo que devuelve el último archivo es lo que llama el programa desde fuera.
(function (Z, W) {
'use strict';
// sin recogida a medias: la referencia débil sujeta lo que apunta (correcto, aunque gaste algo más de memoria)
if (!W.WeakRef) { W.WeakRef = class WeakRef { #o; constructor(o) { if (Object(o) !== o) throw new TypeError('WeakRef: invalid target'); this.#o = o; } deref() { return this.#o; } }; W.FinalizationRegistry = class FinalizationRegistry { register() {} unregister() { return false; } }; }
const T0 = Z.ahora(), nada = () => {}, doc = Z.doc();
const oculto = (o, props) => { for (const k of Reflect.ownKeys(props)) { const d = Object.getOwnPropertyDescriptor(props, k); d.enumerable = false; d.configurable = true; Object.defineProperty(o, k, d); } return o; };
const global = props => oculto(W, props);
const nombra = (C, n) => Object.defineProperty(C.prototype, Symbol.toStringTag, { value: n || C.name, configurable: true });
const tarea = f => setTimeout(f, 0);
const DOMEXC = { IndexSizeError: 1, HierarchyRequestError: 3, InvalidCharacterError: 5, NotFoundError: 8, NotSupportedError: 9, InvalidStateError: 11, SyntaxError: 12, InvalidAccessError: 15, SecurityError: 18, NetworkError: 19, AbortError: 20, QuotaExceededError: 22, TimeoutError: 23, DataCloneError: 25 };
class DOMException extends Error { constructor(m = '', n = 'Error') { super(m); Object.defineProperty(this, 'name', { value: String(n), configurable: true, writable: true }); this.code = DOMEXC[n] || 0; } }
const falla = (n, m) => new DOMException(m, n);

// ---------------- sucesos ----------------
const OY = Symbol('oyentes');
class Event {
  constructor(type, o) {
    if (type === undefined) throw new TypeError("Failed to construct 'Event': 1 argument required, but only 0 present.");
    this.type = String(type); this.target = this.currentTarget = null; this.eventPhase = 0; this.defaultPrevented = false; this.timeStamp = Z.ahora() - T0; this.isTrusted = false;
    this.bubbles = !!(o && o.bubbles); this.cancelable = !!(o && o.cancelable); this.composed = !!(o && o.composed); this._para = 0; this._cam = null;
  }
  preventDefault() { if (this.cancelable) this.defaultPrevented = true; }
  stopPropagation() { this._para |= 1; } stopImmediatePropagation() { this._para = 3; }
  get returnValue() { return !this.defaultPrevented; } set returnValue(v) { if (!v) this.preventDefault(); }
  get cancelBubble() { return (this._para & 1) > 0; } set cancelBubble(v) { if (v) this._para |= 1; }
  get srcElement() { return this.target; }
  composedPath() { return this._cam ? this._cam.slice() : []; }
  initEvent(t, b, c) { this.type = String(t); this.bubbles = !!b; this.cancelable = !!c; }
}
for (const [k, v] of [['NONE', 0], ['CAPTURING_PHASE', 1], ['AT_TARGET', 2], ['BUBBLING_PHASE', 3]]) { Object.defineProperty(Event, k, { value: v }); Object.defineProperty(Event.prototype, k, { value: v }); }
// cada clase de suceso, con lo que añade a la de arriba y lo que vale si no se dice
const clase = (n, B, campos) => {
  const ks = Object.keys(campos);
  const C = { [n]: class extends B { constructor(t, o) { super(t, o); for (let i = 0; i < ks.length; i++) { const k = ks[i], v = o ? o[k] : undefined; this[k] = v === undefined ? campos[k] : v; } } } }[n];
  nombra(C, n); return C;
};
nombra(Event, 'Event');
const CustomEvent = clase('CustomEvent', Event, { detail: null });
oculto(CustomEvent.prototype, { initCustomEvent(t, b, c, d) { this.initEvent(t, b, c); this.detail = d; } });
const UIEvent = clase('UIEvent', Event, { detail: 0, view: null });
const conMods = { ctrlKey: false, shiftKey: false, altKey: false, metaKey: false };
oculto(UIEvent.prototype, { getModifierState(k) { return !!(k === 'Control' ? this.ctrlKey : k === 'Shift' ? this.shiftKey : k === 'Alt' ? this.altKey : k === 'Meta' ? this.metaKey : false); }, get which() { return this.keyCode || (this.button + 1) || 0; } });
const MouseEvent = clase('MouseEvent', UIEvent, { ...conMods, clientX: 0, clientY: 0, screenX: 0, screenY: 0, button: 0, buttons: 0, relatedTarget: null, movementX: 0, movementY: 0 });
oculto(MouseEvent.prototype, {
  get x() { return this.clientX; }, get y() { return this.clientY; }, get pageX() { return this.clientX + W.scrollX; }, get pageY() { return this.clientY + W.scrollY; },
  get offsetX() { const t = this.target; if (!t || !t.getBoundingClientRect) return this.clientX; const r = t.getBoundingClientRect(); return this.clientX - r.x - (t.clientLeft || 0); },
  get offsetY() { const t = this.target; if (!t || !t.getBoundingClientRect) return this.clientY; const r = t.getBoundingClientRect(); return this.clientY - r.y - (t.clientTop || 0); },
  get layerX() { return this.offsetX; }, get layerY() { return this.offsetY; },
});
const WheelEvent = clase('WheelEvent', MouseEvent, { deltaX: 0, deltaY: 0, deltaZ: 0, deltaMode: 0 });
oculto(WheelEvent.prototype, { get wheelDelta() { return -this.deltaY * 1.2 || -this.deltaX * 1.2; }, get wheelDeltaY() { return -this.deltaY * 1.2; }, get wheelDeltaX() { return -this.deltaX * 1.2; } });
const PointerEvent = clase('PointerEvent', MouseEvent, { pointerId: 0, width: 1, height: 1, pressure: 0, tangentialPressure: 0, tiltX: 0, tiltY: 0, twist: 0, pointerType: '', isPrimary: false });
oculto(PointerEvent.prototype, { getCoalescedEvents() { return [this]; }, getPredictedEvents() { return []; } });
const DragEvent = clase('DragEvent', MouseEvent, { dataTransfer: null });
const KeyboardEvent = clase('KeyboardEvent', UIEvent, { ...conMods, key: '', code: '', location: 0, repeat: false, isComposing: false, keyCode: 0, charCode: 0 });
const InputEvent = clase('InputEvent', UIEvent, { data: null, inputType: '', isComposing: false, dataTransfer: null });
oculto(InputEvent.prototype, { getTargetRanges() { return []; } });
const FocusEvent = clase('FocusEvent', UIEvent, { relatedTarget: null });
const CompositionEvent = clase('CompositionEvent', UIEvent, { data: '' });
const TouchEvent = clase('TouchEvent', UIEvent, { ...conMods, touches: [], targetTouches: [], changedTouches: [] });
const ClipboardEvent = clase('ClipboardEvent', Event, { clipboardData: null });
const MessageEvent = clase('MessageEvent', Event, { data: null, origin: '', lastEventId: '', source: null, ports: [] });
const ErrorEvent = clase('ErrorEvent', Event, { message: '', filename: '', lineno: 0, colno: 0, error: null });
const PromiseRejectionEvent = clase('PromiseRejectionEvent', Event, { promise: null, reason: undefined });
const ProgressEvent = clase('ProgressEvent', Event, { lengthComputable: false, loaded: 0, total: 0 });
const StorageEvent = clase('StorageEvent', Event, { key: null, oldValue: null, newValue: null, url: '', storageArea: null });
const PopStateEvent = clase('PopStateEvent', Event, { state: null });
const HashChangeEvent = clase('HashChangeEvent', Event, { oldURL: '', newURL: '' });
const AnimationEvent = clase('AnimationEvent', Event, { animationName: '', elapsedTime: 0, pseudoElement: '' });
const TransitionEvent = clase('TransitionEvent', Event, { propertyName: '', elapsedTime: 0, pseudoElement: '' });
const SubmitEvent = clase('SubmitEvent', Event, { submitter: null });
const CloseEvent = clase('CloseEvent', Event, { wasClean: false, code: 0, reason: '' });
const GamepadEvent = clase('GamepadEvent', Event, { gamepad: null });
const DeviceOrientationEvent = clase('DeviceOrientationEvent', Event, { alpha: null, beta: null, gamma: null, absolute: false });
const DeviceMotionEvent = clase('DeviceMotionEvent', Event, { acceleration: null, accelerationIncludingGravity: null, rotationRate: null, interval: 0 });
const MediaQueryListEvent = clase('MediaQueryListEvent', Event, { media: '', matches: false });
const ToggleEvent = clase('ToggleEvent', Event, { oldState: '', newState: '' });
const PageTransitionEvent = clase('PageTransitionEvent', Event, { persisted: false });
const BeforeUnloadEvent = clase('BeforeUnloadEvent', Event, {});
const TrackEvent = clase('TrackEvent', Event, { track: null });
const IDBVersionChangeEvent = clase('IDBVersionChangeEvent', Event, { oldVersion: 0, newVersion: null });

const yoDe = t => t === undefined || t === null ? W : t;
class EventTarget {
  addEventListener(tipo, f, o) {
    if (!f) return; const t = yoDe(this); tipo = String(tipo);
    const cap = typeof o === 'boolean' ? o : !!(o && o.capture), una = !!(o && o.once), sen = o && typeof o === 'object' ? o.signal : null;
    if (sen && sen.aborted) return;
    let m = t[OY]; if (!m) { m = Object.create(null); Object.defineProperty(t, OY, { value: m }); }
    const v = m[tipo] || []; for (const x of v) if (x.f === f && x.cap === cap && !x.on) return;
    m[tipo] = v.concat({ f, cap, una, on: false, fuera: false }); if (empieza[tipo]) empieza[tipo](t);
    if (sen) sen.addEventListener('abort', () => t.removeEventListener(tipo, f, cap));
  }
  removeEventListener(tipo, f, o) {
    const t = yoDe(this), m = t[OY], v = m && m[tipo]; if (!v) return; const cap = typeof o === 'boolean' ? o : !!(o && o.capture);
    m[tipo] = v.filter(x => { if (x.f === f && x.cap === cap && !x.on) { x.fuera = true; return false; } return true; });
  }
  dispatchEvent(e) {
    if (!(e instanceof Event)) throw new TypeError("Failed to execute 'dispatchEvent' on 'EventTarget': parameter 1 is not of type 'Event'.");
    const t = yoDe(this); e.isTrusted = false; lanza(t, e); if (t.nodeType && !e.defaultPrevented) deOficio(t, e); return !e.defaultPrevented;
  }
}
// algo que hay que poner en marcha cuando alguien pide un suceso (mandos, posición del aparato...)
const empieza = Object.create(null);
const enLinea = new Map();   // el código de los onclick="..." ya preparado
const deAtributo = (t, tipo) => { const s = t.getAttribute('on' + tipo); if (s === null) return null; let f = enLinea.get(s); if (f === undefined) { f = Z.funcion(s); enLinea.set(s, f); } return f; };
const llama = (t, e, cap) => {
  const m = t[OY], v = m && m[e.type];
  e.currentTarget = t;
  if (!cap && t.nodeType === 1 && !(v && v.on)) { const f = deAtributo(t, e.type); if (f) { try { if (f.call(t, e) === false) e.preventDefault(); } catch (x) { Z.error(x); } if (e._para & 2) return; } }
  if (!v) return;
  for (let i = 0; i < v.length; i++) {
    const x = v[i]; if (x.fuera || x.cap !== cap) continue;
    if (x.una) t.removeEventListener(e.type, x.f, cap);
    try {
      if (x.on) { const r = e.type === 'error' && t === W ? x.f.call(t, e.message, e.filename, e.lineno, e.colno, e.error) : x.f.call(t, e); if (e.type === 'error' && t === W ? r === true : r === false) e.preventDefault(); else if (e.type === 'beforeunload' && r !== undefined && r !== null) e.defaultPrevented = true; }
      else if (typeof x.f === 'function') x.f.call(t, e); else if (typeof x.f.handleEvent === 'function') x.f.handleEvent(e);
    } catch (err) { Z.error(err); }
    if (e._para & 2) break;
  }
};
const lanza = (t, e) => {
  const cam = [t]; e.target = t; e._para = 0; if (e.cancelable) e.defaultPrevented = false;
  if (t.nodeType) { let p = t; while ((p = p.parentNode)) cam.push(p); if (cam[cam.length - 1] === doc && e.type !== 'load') cam.push(W); } else if (t._sube) cam.push(t._sube);
  e._cam = cam; const antes = W.event; W.event = e;
  e.eventPhase = 1; for (let i = cam.length - 1; i > 0 && !(e._para & 1); i--) if (cam[i][OY]) llama(cam[i], e, true);
  if (!(e._para & 1)) { e.eventPhase = 2; llama(t, e, true); if (!(e._para & 2)) llama(t, e, false); }
  if (e.bubbles) { e.eventPhase = 3; for (let i = 1; i < cam.length && !(e._para & 1); i++) llama(cam[i], e, false); }
  e.eventPhase = 0; e.currentTarget = null; W.event = antes; return !e.defaultPrevented;
};
// un suceso de verdad (del sistema)
const suceso = (t, C, tipo, o) => { const e = new C(tipo, o); e.isTrusted = true; lanza(t, e); return e; };
const avisa = (t, tipo, burbuja) => suceso(t, Event, tipo, burbuja ? { bubbles: true } : undefined);
// propiedades onclick, onload...: van en la misma lista que los demás
const conOn = (P, tipos) => { for (const tipo of tipos.split(' ')) Object.defineProperty(P, 'on' + tipo, { configurable: true, enumerable: true,
  get() { const t = yoDe(this), v = t[OY] && t[OY][tipo], x = v && v.find(x => x.on); return x ? x.f : t.nodeType === 1 ? deAtributo(t, tipo) : null; },
  set(f) { const t = yoDe(this); let m = t[OY]; if (!m) { m = Object.create(null); Object.defineProperty(t, OY, { value: m }); } let v = m[tipo] || []; const i = v.findIndex(x => x.on); v = v.slice();
    if (typeof f !== 'function') { if (i >= 0) { v[i].fuera = true; v.splice(i, 1); } } else if (i >= 0) v[i] = { f, cap: false, una: false, on: true, fuera: false }; else { v.push({ f, cap: false, una: false, on: true, fuera: false }); if (empieza[tipo]) empieza[tipo](t); }
    v.on = v.some(x => x.on); m[tipo] = v; } }); };
const ON_ELEM = 'abort animationcancel animationend animationiteration animationstart auxclick beforeinput blur cancel canplay canplaythrough change click close contextmenu copy cuechange cut dblclick drag dragend dragenter dragleave dragover dragstart drop durationchange emptied ended error focus focusin focusout formdata fullscreenchange gotpointercapture input invalid keydown keypress keyup load loadeddata loadedmetadata loadstart lostpointercapture mousedown mouseenter mouseleave mousemove mouseout mouseover mouseup mousewheel paste pause play playing pointercancel pointerdown pointerenter pointerleave pointermove pointerout pointerover pointerup progress ratechange reset resize scroll scrollend securitypolicyviolation seeked seeking select selectionchange selectstart stalled submit suspend timeupdate toggle touchcancel touchend touchmove touchstart transitionend transitionstart volumechange waiting wheel';
conOn(W, ON_ELEM + ' afterprint beforeprint beforeunload hashchange languagechange message messageerror offline online pagehide pageshow popstate rejectionhandled storage unhandledrejection unload devicemotion deviceorientation gamepadconnected gamepaddisconnected');
for (const k of ['addEventListener', 'removeEventListener', 'dispatchEvent']) Object.defineProperty(W, k, { value: EventTarget.prototype[k], writable: true, configurable: true });

class AbortSignal extends EventTarget {
  constructor() { super(); this.aborted = false; this.reason = undefined; }
  throwIfAborted() { if (this.aborted) throw this.reason; }
  _corta(r) { if (this.aborted) return; this.aborted = true; this.reason = r === undefined ? falla('AbortError', 'signal is aborted without reason') : r; avisa(this, 'abort'); }
  static abort(r) { const s = new AbortSignal(); s._corta(r); return s; }
  static timeout(ms) { const s = new AbortSignal(); setTimeout(() => s._corta(falla('TimeoutError', 'signal timed out')), ms); return s; }
  static any(l) { const s = new AbortSignal(); for (const x of l) { if (x.aborted) { s._corta(x.reason); break; } x.addEventListener('abort', () => s._corta(x.reason)); } return s; }
}
conOn(AbortSignal.prototype, 'abort');
class AbortController { constructor() { this.signal = new AbortSignal(); } abort(r) { this.signal._corta(r); } }
