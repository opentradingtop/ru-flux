// ---------------- nodos ----------------
const ilegal = () => { throw new TypeError('Illegal constructor'); };
class Node extends EventTarget {
  constructor() { super(); ilegal(); }
  get ownerDocument() { return this === doc ? null : doc; }
  get baseURI() { return doc._base || W.location.href; }
  hasChildNodes() { return this.firstChild !== null; }
  replaceChild(n, v) { if (v.parentNode !== this) throw falla('NotFoundError', "Failed to execute 'replaceChild' on 'Node': The node to be replaced is not a child of this node."); if (n === v) return v; this.insertBefore(n, v); this.removeChild(v); return v; }
  getRootNode() { return Z.cima(this); }
  isSameNode(o) { return this === o; }
  isEqualNode(o) { return !!o && this.nodeType === o.nodeType && (this._fuera || this.textContent) === (o._fuera || o.textContent); }
  normalize() { let n = this.firstChild; while (n) { const s = n.nextSibling; if (n.nodeType === 3) { if (!n.data) n.remove(); else if (s && s.nodeType === 3) { n.data += s.data; s.remove(); continue; } } else n.normalize(); n = s; } }
  lookupNamespaceURI() { return null; }
}
for (const [k, v] of Object.entries({ ELEMENT_NODE: 1, ATTRIBUTE_NODE: 2, TEXT_NODE: 3, CDATA_SECTION_NODE: 4, PROCESSING_INSTRUCTION_NODE: 7, COMMENT_NODE: 8, DOCUMENT_NODE: 9, DOCUMENT_TYPE_NODE: 10, DOCUMENT_FRAGMENT_NODE: 11, DOCUMENT_POSITION_DISCONNECTED: 1, DOCUMENT_POSITION_PRECEDING: 2, DOCUMENT_POSITION_FOLLOWING: 4, DOCUMENT_POSITION_CONTAINS: 8, DOCUMENT_POSITION_CONTAINED_BY: 16 })) { Object.defineProperty(Node, k, { value: v }); Object.defineProperty(Node.prototype, k, { value: v }); }
class NodeList {
  item(i) { return this[i] || null; } forEach(f, t) { Array.prototype.forEach.call(this, f, t); }
  entries() { return Array.prototype.entries.call(this); } keys() { return Array.prototype.keys.call(this); } values() { return Array.prototype.values.call(this); }
  namedItem(n) { for (const e of this) if (e.id === n || e.getAttribute('name') === n) return e; return null; }
}
Object.defineProperty(NodeList.prototype, Symbol.iterator, { value: Array.prototype[Symbol.iterator], configurable: true, writable: true });
const HTMLCollection = NodeList;
const lista = v => Object.setPrototypeOf(v, NodeList.prototype);
class CharacterData extends Node {
  get data() { return this.textContent; } set data(v) { this.textContent = v; } get length() { return this.textContent.length; }
  appendData(s) { this.data += s; } deleteData(o, n) { const d = this.data; this.data = d.slice(0, o) + d.slice(o + n); } insertData(o, s) { const d = this.data; this.data = d.slice(0, o) + s + d.slice(o); }
  replaceData(o, n, s) { const d = this.data; this.data = d.slice(0, o) + s + d.slice(o + n); } substringData(o, n) { return this.data.substr(o, n); }
}
class Text extends CharacterData {
  constructor(s = '') { return doc.createTextNode(s); }
  get wholeText() { return this.data; }
  splitText(o) { const d = this.data, n = doc.createTextNode(d.slice(o)); this.data = d.slice(0, o); if (this.parentNode) this.parentNode.insertBefore(n, this.nextSibling); return n; }
}
class Comment extends CharacterData { constructor(s = '') { return doc.createComment(s); } }
class DocumentFragment extends Node { constructor() { return doc.createDocumentFragment(); } getElementById(id) { return this.querySelector('#' + CSS.escape(id)); } }
class CSSStyleDeclaration {
  constructor() { ilegal(); }
  get length() { return this._nombres().length; } item(i) { return this._nombres()[i] || ''; }
  _nombres() { return this.cssText.split(';').map(x => x.split(':')[0].trim()).filter(Boolean); }
  getPropertyPriority(n) { return new RegExp('(^|;)\\s*' + n + '\\s*:[^;]*!important', 'i').test(this.cssText) ? 'important' : ''; }
  [Symbol.iterator]() { return this._nombres()[Symbol.iterator](); }
}
class DOMTokenList {
  constructor() { ilegal(); }
  get length() { return this._lista().length; } get value() { return this._lista().join(' '); } item(i) { return this._lista()[i] || null; }
  forEach(f, t) { this._lista().forEach(f, t); } toString() { return this.value; } entries() { return this._lista().entries(); } keys() { return this._lista().keys(); } values() { return this._lista().values(); }
  supports() { return true; } [Symbol.iterator]() { return this._lista()[Symbol.iterator](); }
}
class DOMRectReadOnly {
  constructor(x = 0, y = 0, w = 0, h = 0) { this.x = x; this.y = y; this.width = w; this.height = h; }
  get left() { return this.width < 0 ? this.x + this.width : this.x; } get top() { return this.height < 0 ? this.y + this.height : this.y; } get right() { return this.width < 0 ? this.x : this.x + this.width; } get bottom() { return this.height < 0 ? this.y : this.y + this.height; }
  toJSON() { return { x: this.x, y: this.y, width: this.width, height: this.height, top: this.top, right: this.right, bottom: this.bottom, left: this.left }; }
  static fromRect(r = {}) { return new this(r.x, r.y, r.width, r.height); }
}
class DOMRect extends DOMRectReadOnly {}
class Attr { constructor(e, n) { this.ownerElement = e; this.name = this.localName = n; this.specified = true; } get value() { return this.ownerElement.getAttribute(this.name) ?? ''; } set value(v) { this.ownerElement.setAttribute(this.name, v); } get nodeValue() { return this.value; } get nodeName() { return this.name; } }

const aGuion = k => k.replace(/[A-Z]/g, c => '-' + c.toLowerCase()), aLomo = k => k.replace(/-([a-z])/g, (_, c) => c.toUpperCase());
const deDatos = {
  get(e, k) { if (typeof k === 'symbol') return undefined; const v = e._e.getAttribute('data-' + aGuion(k)); return v === null ? undefined : v; },
  set(e, k, v) { e._e.setAttribute('data-' + aGuion(k), v); return true; }, has(e, k) { return typeof k === 'string' && e._e.hasAttribute('data-' + aGuion(k)); },
  deleteProperty(e, k) { e._e.removeAttribute('data-' + aGuion(k)); return true; },
  ownKeys(e) { return e._e.getAttributeNames().filter(n => n.startsWith('data-')).map(n => aLomo(n.slice(5))); },
  getOwnPropertyDescriptor(e, k) { const v = deDatos.get(e, k); return v === undefined ? undefined : { value: v, writable: true, enumerable: true, configurable: true }; },
};
const DS = Symbol('dataset'), hueco = () => Object.create(null);
const SVG = 'http://www.w3.org/2000/svg', XHTML = 'http://www.w3.org/1999/xhtml';
class Element extends Node {
  get namespaceURI() { return this instanceof SVGElement ? SVG : XHTML; } get prefix() { return null; }
  get className() { return this.getAttribute('class') || ''; } set className(v) { this.setAttribute('class', v); }
  get attributes() { const l = this.getAttributeNames().map(n => new Attr(this, n)); for (const a of l) if (!(a.name in l)) l[a.name] = a; l.getNamedItem = n => l.find(a => a.name === n) || null; l.item = i => l[i] || null; return l; }
  getAttributeNode(n) { return this.hasAttribute(n) ? new Attr(this, n) : null; }
  hasAttributes() { return this.getAttributeNames().length > 0; }
  getAttributeNS(n, a) { return this.getAttribute(a); } hasAttributeNS(n, a) { return this.hasAttribute(a); }
  setAttributeNS(n, a, v) { if (n === 'http://www.w3.org/1999/xlink' && !a.includes(':')) a = 'xlink:' + a; this.setAttribute(a, v); } removeAttributeNS(n, a) { this.removeAttribute(a); }
  get outerHTML() { return this._fuera; } set outerHTML(v) { const p = this.parentNode; if (!p) return; const f = trozoDe(v); this.replaceWith(f); }
  insertAdjacentHTML(d, s) { this.insertAdjacent_(d, trozoDe(s)); } insertAdjacentText(d, s) { this.insertAdjacent_(d, doc.createTextNode(s)); } insertAdjacentElement(d, e) { this.insertAdjacent_(d, e); return e; }
  insertAdjacent_(d, n) { switch (String(d).toLowerCase()) { case 'beforebegin': this.before(n); break; case 'afterbegin': this.prepend(n); break; case 'beforeend': this.append(n); break; case 'afterend': this.after(n); break; default: throw falla('SyntaxError', `The value provided ('${d}') is not one of 'beforeBegin', 'afterBegin', 'beforeEnd', or 'afterEnd'.`); } }
  setHTMLUnsafe(s) { this.innerHTML = s; } getHTML() { return this.innerHTML; }
  scrollTo(x, y) { const o = typeof x === 'object' && x ? x : { left: x, top: y }, r = this.parentNode === doc ? doc : this; Z.desplaza(r, o.left === undefined ? this.scrollLeft : +o.left || 0, o.top === undefined ? this.scrollTop : +o.top || 0, o.behavior === 'smooth'); }
  scroll(x, y) { this.scrollTo(x, y); }
  scrollBy(x, y) { const o = typeof x === 'object' && x ? x : { left: x, top: y }; this.scrollTo({ left: this.scrollLeft + (+o.left || 0), top: this.scrollTop + (+o.top || 0), behavior: o.behavior }); }
  scrollIntoView(o) { const b = o === false ? 'end' : o && o.block || 'start'; Z.ensena(this, b === 'center' ? 1 : b === 'end' ? 2 : b === 'nearest' ? 3 : 0, !!(o && o.behavior === 'smooth')); }
  scrollIntoViewIfNeeded() { Z.ensena(this, 3, false); }
  setPointerCapture(id) { captura = this; if (!ratonDebajo) return; suceso(this, PointerEvent, 'gotpointercapture', { bubbles: true, pointerId: id }); }
  releasePointerCapture(id) { if (captura === this) { captura = null; suceso(this, PointerEvent, 'lostpointercapture', { bubbles: true, pointerId: id }); } } hasPointerCapture() { return captura === this; }
  requestPointerLock() { return fijaRaton(this); }
  requestFullscreen() { return pantallaCompleta(this); } webkitRequestFullscreen() { return pantallaCompleta(this); }
  checkVisibility() { const r = this.getClientRects(); return r.length > 0; }
  attachShadow() { const s = doc.createDocumentFragment(); s.host = this; s.mode = 'open'; Object.defineProperty(this, 'shadowRoot', { value: this, configurable: true }); return this; }
  get shadowRoot() { return null; }
  getElementsByTagName(n) { return this.querySelectorAll(n === '*' ? '*' : nombreSel(n)); } getElementsByTagNameNS(u, n) { return this.getElementsByTagName(n); } getElementsByClassName(c) { return this.querySelectorAll(String(c).trim().split(/\s+/).map(x => '.' + CSS.escape(x)).join('')); }
  animate(m, o) { return animaJs(this, m, o); } getAnimations() { return []; }
  get part() { return this.classList; } get slot() { return ''; }
}
const nombreSel = n => String(n).replace(/[^\w-]/g, c => '\\' + c);
const trozoDe = s => { const t = doc.createDocumentFragment(); Z.ponHtml(t, String(s)); return t; };
Z.refleja(Element.prototype, 'id', 'id', 0, '');
class HTMLElement extends Element {
  get dataset() { let d = this[DS]; if (!d) { const o = hueco(); Object.defineProperty(o, '_e', { value: this, configurable: true }); d = new Proxy(o, deDatos); Object.defineProperty(this, DS, { value: d }); } return d; }
  get tabIndex() { const v = this.getAttribute('tabindex'); return v !== null ? parseInt(v) || 0 : Z.enfocable(this) ? 0 : -1; } set tabIndex(v) { this.setAttribute('tabindex', v); }
  get contentEditable() { const v = this.getAttribute('contenteditable'); return v === null ? 'inherit' : v === '' ? 'true' : v; } set contentEditable(v) { this.setAttribute('contenteditable', v); }
  get isContentEditable() { return Z.editable(this); }
  get draggable() { return this.getAttribute('draggable') === 'true'; } set draggable(v) { this.setAttribute('draggable', !!v); }
  get spellcheck() { return false; } set spellcheck(v) { this.setAttribute('spellcheck', !!v); }
  get dir() { return this.getAttribute('dir') || ''; } set dir(v) { this.setAttribute('dir', v); }
  focus(o) { enfoca(this, false, o && o.preventScroll); } blur() { if (doc.activeElement === this) enfoca(null); }
  click() { if (Z.desactivado(this)) return; clicDe(this, 0, 0, {}); }
  get popover() { const v = this.getAttribute('popover'); return v === null ? null : /^(manual|hint)$/i.test(v) ? v.toLowerCase() : v && !/^auto$/i.test(v) ? 'manual' : 'auto'; } set popover(v) { if (v === null || v === undefined) this.removeAttribute('popover'); else this.setAttribute('popover', v); }
  _popover(abre) {   // los de tipo auto se cierran unos a otros, menos el que lleva dentro al que se abre
    if (this.popover === null) throw falla('NotSupportedError', 'Not supported on elements that do not have a valid value for the popover attribute.'); if (this.hasAttribute('_pop') === abre) return; const [a, b] = abre ? ['closed', 'open'] : ['open', 'closed'];
    if (suceso(this, ToggleEvent, 'beforetoggle', { oldState: a, newState: b, cancelable: abre }).defaultPrevented && abre) return; if (abre && this.popover === 'auto') cierraPopovers(this);
    this.toggleAttribute('_pop', abre); if (abre) { const f = this.querySelector('[autofocus]'); if (f) f.focus(); } tarea(() => suceso(this, ToggleEvent, 'toggle', { oldState: a, newState: b })); }
  showPopover() { this._popover(true); } hidePopover() { this._popover(false); } togglePopover(f) { const v = typeof f === 'boolean' ? f : f && typeof f.force === 'boolean' ? f.force : !this.hasAttribute('_pop'); this._popover(v); return this.hasAttribute('_pop'); }
  attachInternals() { return {}; }
}
const refleja = (C, s, clase, vale) => { for (const x of s.split(' ')) { const [p, a] = x.split(':'); Z.refleja(C.prototype, p, a || p.toLowerCase(), clase, vale); } };
refleja(HTMLElement, 'title lang accessKey enterKeyHint inputMode nonce', 0, ''); refleja(HTMLElement, 'hidden autofocus inert', 1);
conOn(HTMLElement.prototype, ON_ELEM);
class SVGElement extends Element {
  get dataset() { return Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'dataset').get.call(this); }
  get className() { const e = this; return { get baseVal() { return e.getAttribute('class') || ''; }, set baseVal(v) { e.setAttribute('class', v); }, get animVal() { return this.baseVal; }, toString() { return this.baseVal; } }; } set className(v) { this.setAttribute('class', v); }
  get ownerSVGElement() { return this.parentElement && this.parentElement.closest('svg'); } get viewportElement() { return this.ownerSVGElement; }
  getBBox() { return Z.bbox(this); } getCTM() { return this.getScreenCTM(); } getScreenCTM() { return new DOMMatrix(Z.matrizDe(this)); }
  getTotalLength() { return Z.largo(this); } getPointAtLength(l) { return Z.punto(this, l); }
  createSVGPoint() { return new DOMPoint(); } createSVGMatrix() { return new DOMMatrix(); } createSVGRect() { return new DOMRect(); }
  focus(o) { enfoca(this, false, o && o.preventScroll); } blur() { if (doc.activeElement === this) enfoca(null); }
  get tabIndex() { return +(this.getAttribute('tabindex') ?? -1); } set tabIndex(v) { this.setAttribute('tabindex', v); }
  get viewBox() { const v = (this.getAttribute('viewBox') || '0 0 0 0').split(/[\s,]+/).map(Number); return { baseVal: new DOMRect(v[0], v[1], v[2], v[3]) }; }
  pauseAnimations() {} unpauseAnimations() {} beginElement() {}
}
for (const k of ['x', 'y', 'width', 'height', 'cx', 'cy', 'r', 'rx', 'ry', 'x1', 'y1', 'x2', 'y2']) Object.defineProperty(SVGElement.prototype, k, { configurable: true, get() { const e = this, l = { get value() { return parseFloat(e.getAttribute(k)) || 0; }, set value(v) { e.setAttribute(k, v); }, get valueInSpecifiedUnits() { return this.value; } }; return { baseVal: l, animVal: l }; } });
conOn(SVGElement.prototype, ON_ELEM);

// ---------------- cada elemento ----------------
const C = {}, deTag = {};
const elem = (n, tags, cuerpo = class extends HTMLElement {}) => { Object.defineProperty(cuerpo, 'name', { value: n, configurable: true }); nombra(cuerpo, n); C[n] = cuerpo; for (const t of tags.split(' ')) if (t) deTag[t] = cuerpo; return cuerpo; };
for (const [n, t] of Object.entries({ Div: 'div', Span: 'span', Paragraph: 'p', Heading: 'h1 h2 h3 h4 h5 h6', UList: 'ul', DList: 'dl', Html: 'html', Head: 'head', Body: 'body', Br: 'br', HR: 'hr', Pre: 'pre', Quote: 'blockquote q', FieldSet: 'fieldset', Legend: 'legend', DataList: 'datalist', TableCol: 'col colgroup', TableCaption: 'caption', Picture: 'picture', Map: 'map', Area: 'area', Mod: 'ins del', Time: 'time', Title: 'title', Base: 'base', Meta: 'meta', Param: 'param', Slot: 'slot', Track: 'track', Unknown: '' })) elem(`HTML${n}Element`, t);
C.HTMLBRElement = C.HTMLBrElement;
const oido = e => e.closest('form');
class ValidityState { constructor(e) { const v = Z.valido(e), m = e._propio || ''; this.valid = v && !m; this.customError = !!m; this.valueMissing = !v && !e.value; this.typeMismatch = !v && !!e.value; this.badInput = this.patternMismatch = this.rangeOverflow = this.rangeUnderflow = this.stepMismatch = this.tooLong = this.tooShort = false; } }
const conValidez = K => oculto(K.prototype, {
  get form() { const f = this.getAttribute('form'); return f ? doc.getElementById(f) : oido(this); }, get labels() { return lista([...(this.id ? doc.querySelectorAll(`label[for="${CSS.escape(this.id)}"]`) : []), ...(this.closest('label') ? [this.closest('label')] : [])]); },
  get validity() { return new ValidityState(this); }, get willValidate() { return !this.disabled; }, get validationMessage() { return this._propio || (Z.valido(this) ? '' : this.value ? DI('El valor no es válido.', 'The value is not valid.', 'Der Wert ist ungültig.') : DI('Rellena este campo.', 'Please fill in this field.', 'Bitte fülle dieses Feld aus.')); }, setCustomValidity(m) { Object.defineProperty(this, '_propio', { value: String(m), writable: true, configurable: true }); },
  checkValidity() { if (this.validity.valid) return true; suceso(this, Event, 'invalid', { cancelable: true }); return false; }, reportValidity() { const b = this.checkValidity(); if (!b) { this.focus(); burbuja(this, this.validationMessage); } return b; },
});
const conSeleccion = K => oculto(K.prototype, {
  get selectionStart() { return Z.campoSitios(this)[0]; }, set selectionStart(v) { Z.campoElige(this, v, Math.max(v, this.selectionEnd)); }, get selectionEnd() { return Z.campoSitios(this)[1]; }, set selectionEnd(v) { Z.campoElige(this, Math.min(v, this.selectionStart), v); },
  get selectionDirection() { return 'forward'; }, set selectionDirection(v) {}, setSelectionRange(a, b) { Z.campoElige(this, a, b); }, select() { Z.campoElige(this, 0, this.value.length); },
  setRangeText(s, a = this.selectionStart, b = this.selectionEnd, modo) { const v = this.value; this.value = v.slice(0, a) + s + v.slice(b); const f = a + s.length; if (modo === 'select') Z.campoElige(this, a, f); else Z.campoElige(this, f, f); },
});
const HTMLInputElement = elem('HTMLInputElement', 'input', class extends HTMLElement {
  get type() { const t = (this.getAttribute('type') || 'text').toLowerCase(); return TIPOS.has(t) ? t : 'text'; } set type(v) { this.setAttribute('type', v); }
  get files() { if (this.type !== 'file') return null; if (!this._archivos) this._pon([]); return this._archivos; } set files(v) { this._pon([...v]); }
  _pon(v) { Object.defineProperty(this, '_archivos', { value: listaArchivos(v), writable: true, configurable: true }); this.setAttribute('_nombres', v.length > 1 ? `${v.length} archivos` : v.length ? v[0].name : ''); }
  get valueAsNumber() { const v = this.value, t = this.type; if (t === 'date' || t === 'month' || t === 'datetime-local') return Date.parse(v + (t === 'datetime-local' ? 'Z' : '')); return v === '' ? NaN : +v; } set valueAsNumber(v) { this.value = this.type === 'date' ? new Date(v).toISOString().slice(0, 10) : String(v); }
  get valueAsDate() { const n = this.valueAsNumber; return n === n ? new Date(n) : null; } set valueAsDate(d) { this.value = d ? d.toISOString().slice(0, 10) : ''; }
  get list() { const l = this.getAttribute('list'); return l ? doc.getElementById(l) : null; }
  stepUp(n = 1) { Z.pasos(this, n); } stepDown(n = 1) { Z.pasos(this, -n); } showPicker() { abrePropio(this); }
  get width() { return this.offsetWidth; } get height() { return this.offsetHeight; }
});
const TIPOS = new Set('text password checkbox radio button submit reset file hidden image range color date time month week datetime-local number email url tel search'.split(' '));
refleja(HTMLInputElement, 'name placeholder accept alt min max step pattern autocomplete src formAction dirName capture defaultValue:value', 0, ''); refleja(HTMLInputElement, 'disabled readOnly required multiple defaultChecked:checked', 1); refleja(HTMLInputElement, 'maxLength minLength', 2, -1); refleja(HTMLInputElement, 'size', 2, 20);
const HTMLTextAreaElement = elem('HTMLTextAreaElement', 'textarea', class extends HTMLElement { get type() { return 'textarea'; } get textLength() { return this.value.length; } get defaultValue() { return this.textContent; } set defaultValue(v) { this.textContent = v; } });
refleja(HTMLTextAreaElement, 'name placeholder wrap autocomplete', 0, ''); refleja(HTMLTextAreaElement, 'disabled readOnly required', 1); refleja(HTMLTextAreaElement, 'maxLength minLength', 2, -1); refleja(HTMLTextAreaElement, 'rows', 2, 2); refleja(HTMLTextAreaElement, 'cols', 2, 20);
const HTMLButtonElement = elem('HTMLButtonElement', 'button', class extends HTMLElement { get type() { const t = (this.getAttribute('type') || '').toLowerCase(); return t === 'button' || t === 'reset' ? t : 'submit'; } set type(v) { this.setAttribute('type', v); } });
refleja(HTMLButtonElement, 'name value formAction', 0, ''); refleja(HTMLButtonElement, 'disabled', 1);
const HTMLSelectElement = elem('HTMLSelectElement', 'select', class extends HTMLElement {
  get type() { return this.multiple ? 'select-multiple' : 'select-one'; }
  get options() { const s = this, l = Z.opciones(this)[1]; Object.defineProperties(l, { add: { value: (o, a) => s.add(o, a) }, remove: { value: i => s.remove(i) }, selectedIndex: { get: () => s.selectedIndex, set: v => { s.selectedIndex = v; } } }); return new Proxy(l, { set(t, k, v) { if (k === 'length') s.length = v; else if (v === null) s.remove(+k); else if (t[k]) t[k].replaceWith(v); else s.appendChild(v); return true; } }); }
  get length() { return Z.opciones(this)[1].length; } set length(n) { const v = Z.opciones(this)[1]; for (let i = v.length - 1; i >= n; i--) v[i].remove(); }
  get selectedIndex() { const [e, l] = Z.opciones(this); return e ? l.indexOf(e) : -1; } set selectedIndex(i) { Z.elige(this, Z.opciones(this)[1][i] || null); }
  get selectedOptions() { return lista([...Z.opciones(this)[1]].filter(o => o.selected)); }
  add(o, a) { if (a === undefined || a === null) this.appendChild(o); else { const r = typeof a === 'number' ? Z.opciones(this)[1][a] || null : a; (r ? r.parentNode : this).insertBefore(o, r); } }
  remove(i) { if (i === undefined) Element.prototype.remove.call(this); else { const o = Z.opciones(this)[1][i]; if (o) o.remove(); } }
  item(i) { return Z.opciones(this)[1][i] || null; } namedItem(n) { return Z.opciones(this)[1].namedItem(n); } showPicker() { abrePropio(this); } [Symbol.iterator]() { return Z.opciones(this)[1][Symbol.iterator](); }
});
refleja(HTMLSelectElement, 'name autocomplete', 0, ''); refleja(HTMLSelectElement, 'disabled multiple required', 1); refleja(HTMLSelectElement, 'size', 2, 0);
const HTMLOptionElement = elem('HTMLOptionElement', 'option', class extends HTMLElement {
  get selected() { const s = this.closest('select'); if (!s) return this.hasAttribute('selected'); return s.multiple ? (Z.est(this) & 1024) > 0 : Z.opciones(s)[0] === this; }
  set selected(v) { const s = this.closest('select'); if (s && !s.multiple) { if (v) Z.elige(s, this); else if (this.selected) Z.elige(s, null); } else { if (s) Z.ponEst(s, 512, true); Z.ponEst(this, 1024, !!v); } }
  get text() { return this.textContent.trim().replace(/\s+/g, ' '); } set text(v) { this.textContent = v; } get index() { const s = this.closest('select'); return s ? Z.opciones(s)[1].indexOf(this) : 0; } get label() { return this.getAttribute('label') || this.text; } set label(v) { this.setAttribute('label', v); } get form() { return oido(this); }
});
oculto(HTMLOptionElement.prototype, { get value() { const v = this.getAttribute('value'); return v === null ? this.text : v; }, set value(v) { this.setAttribute('value', v); } }); refleja(HTMLOptionElement, 'disabled defaultSelected:selected', 1);
elem('HTMLOptGroupElement', 'optgroup'); refleja(C.HTMLOptGroupElement, 'label', 0, ''); refleja(C.HTMLOptGroupElement, 'disabled', 1); refleja(C.HTMLFieldSetElement, 'disabled', 1); refleja(C.HTMLFieldSetElement, 'name', 0, '');
for (const K of [HTMLInputElement, HTMLTextAreaElement, HTMLSelectElement, HTMLButtonElement, C.HTMLFieldSetElement]) conValidez(K);
conSeleccion(HTMLInputElement); conSeleccion(HTMLTextAreaElement);
elem('HTMLOutputElement', 'output', class extends HTMLElement { get value() { return this.textContent; } set value(v) { this.textContent = v; } });
const CAMPOS = 'input,select,textarea,button,fieldset,output';
const HTMLFormElement = elem('HTMLFormElement', 'form', class extends HTMLElement {
  get elements() { const v = [...this.querySelectorAll(CAMPOS)]; if (this.id) for (const e of doc.querySelectorAll(`[form="${CSS.escape(this.id)}"]`)) if (!v.includes(e)) v.push(e); const l = lista([...v]); for (const e of v) for (const k of [e.name, e.id]) if (k && !(k in l)) { const g = v.filter(x => x.name === k); Object.defineProperty(l, k, { value: g.length > 1 ? Object.defineProperty(lista(g), 'value', { get: () => (g.find(x => x.checked) || { value: '' }).value }) : e, configurable: true }); } return l; }
  get length() { return this.elements.length; }
  submit() { enviaForm(this, null); } requestSubmit(b) { pideEnvio(this, b || null); }
  reset() { if (suceso(this, Event, 'reset', { bubbles: true, cancelable: true }).defaultPrevented) return; for (const e of this.elements) { const t = e.localName; if (t === 'input') { if (e.type === 'checkbox' || e.type === 'radio') e.checked = e.defaultChecked; else if (e.type === 'file') e._pon([]); else e.value = e.defaultValue; } else if (t === 'textarea') e.value = e.defaultValue; else if (t === 'select') { const o = Z.opciones(e)[1]; const d = [...o].find(x => x.defaultSelected); Z.elige(e, d || o[0] || null); } } }
  checkValidity() { let b = true; for (const e of this.elements) if (e.checkValidity && !e.checkValidity()) b = false; return b; } reportValidity() { for (const e of this.elements) if (e.reportValidity && !e.reportValidity()) return false; return true; }
});
refleja(HTMLFormElement, 'name method action target enctype autocomplete', 0, ''); refleja(HTMLFormElement, 'noValidate', 1);
elem('HTMLLabelElement', 'label', class extends HTMLElement { get control() { const f = this.htmlFor; return f ? doc.getElementById(f) : this.querySelector('input,select,textarea,button,meter,progress'); } get form() { const c = this.control; return c && c.form; } }); refleja(C.HTMLLabelElement, 'htmlFor:for', 0, '');
const numAttr = (K, s) => { for (const x of s.split(' ')) { const [p, d] = x.split(':'); Object.defineProperty(K.prototype, p, { configurable: true, enumerable: true, get() { const v = parseFloat(this.getAttribute(p.toLowerCase())); return v === v ? v : +d; }, set(v) { this.setAttribute(p.toLowerCase(), v); } }); } };
elem('HTMLProgressElement', 'progress', class extends HTMLElement { get position() { return this.hasAttribute('value') ? this.value / this.max : -1; } }); numAttr(C.HTMLProgressElement, 'value:0 max:1');
elem('HTMLMeterElement', 'meter'); numAttr(C.HTMLMeterElement, 'value:0 min:0 max:1 low:0 high:1 optimum:0.5'); elem('HTMLLIElement', 'li'); numAttr(C.HTMLLIElement, 'value:0'); elem('HTMLOListElement', 'ol'); numAttr(C.HTMLOListElement, 'start:1'); refleja(C.HTMLOListElement, 'type', 0, ''); refleja(C.HTMLOListElement, 'reversed', 1);
elem('HTMLDataElement', 'data'); refleja(C.HTMLDataElement, 'value', 0, ''); refleja(C.HTMLTimeElement, 'dateTime', 0, '');
elem('HTMLDetailsElement', 'details', class extends HTMLElement { get open() { return this.hasAttribute('open'); } set open(v) { if (!!v === this.open) return; this.toggleAttribute('open', !!v); if (v && this.name) for (const d of doc.querySelectorAll('details[open]')) if (d !== this && d.name === this.name) d.open = false; tarea(() => suceso(this, ToggleEvent, 'toggle', { oldState: v ? 'closed' : 'open', newState: v ? 'open' : 'closed' })); } }); refleja(C.HTMLDetailsElement, 'name', 0, '');
elem('HTMLDialogElement', 'dialog', class extends HTMLElement {
  show() { this.setAttribute('open', ''); } showModal() { if (!this.isConnected) throw falla('InvalidStateError', "Failed to execute 'showModal' on 'HTMLDialogElement': The element is not in a Document."); this.setAttribute('open', ''); Z.ponEst(this, 4096, true); Object.defineProperty(this, '_vuelve', { value: doc.activeElement, writable: true, configurable: true }); const f = this.querySelector('[autofocus]') || this.querySelector('button,input,select,textarea,a[href],[tabindex]'); if (f) f.focus(); }
  close(v) { if (!this.open) return; this.removeAttribute('open'); Z.ponEst(this, 4096, false); if (v !== undefined) this.returnValue = v; if (this._vuelve && this._vuelve.isConnected) this._vuelve.focus(); tarea(() => avisa(this, 'close')); } requestClose(v) { this.close(v); }
  get returnValue() { return this._r || ''; } set returnValue(v) { Object.defineProperty(this, '_r', { value: String(v), writable: true, configurable: true }); }
}); refleja(C.HTMLDialogElement, 'open', 1);
const deUrl = (K, a) => Object.defineProperty(K.prototype, a, { configurable: true, enumerable: true, get() { const v = this.getAttribute(a); return v === null ? '' : resuelve(v); }, set(v) { this.setAttribute(a, v); } });
elem('HTMLAnchorElement', 'a', class extends HTMLElement { get text() { return this.textContent; } set text(v) { this.textContent = v; } toString() { return this.href; } }); refleja(C.HTMLAnchorElement, 'target rel download hreflang type name', 0, ''); deUrl(C.HTMLAnchorElement, 'href');
for (const k of ['protocol', 'host', 'hostname', 'port', 'pathname', 'search', 'hash', 'origin']) Object.defineProperty(C.HTMLAnchorElement.prototype, k, { configurable: true, get() { try { return new URL(this.href)[k]; } catch { return ''; } }, set(v) { try { const u = new URL(this.href); u[k] = v; this.href = u.href; } catch {} } });
elem('HTMLLinkElement', 'link', class extends HTMLElement { get sheet() { return hojaDe(this); } }); refleja(C.HTMLLinkElement, 'rel media type as crossOrigin integrity', 0, ''); refleja(C.HTMLLinkElement, 'disabled', 1); deUrl(C.HTMLLinkElement, 'href');
elem('HTMLStyleElement', 'style', class extends HTMLElement { get sheet() { return hojaDe(this); } }); refleja(C.HTMLStyleElement, 'media type', 0, ''); refleja(C.HTMLStyleElement, 'disabled', 1);
elem('HTMLScriptElement', 'script', class extends HTMLElement { get text() { return this.textContent; } set text(v) { this.textContent = v; } static supports(t) { return t === 'classic' || t === 'module'; } }); refleja(C.HTMLScriptElement, 'type charset crossOrigin integrity', 0, ''); refleja(C.HTMLScriptElement, 'async defer noModule', 1); deUrl(C.HTMLScriptElement, 'src');
refleja(C.HTMLMetaElement, 'name content httpEquiv:http-equiv', 0, ''); refleja(C.HTMLTrackElement, 'src kind srclang label', 0, '');
elem('HTMLTemplateElement', 'template', class extends HTMLElement { get content() { if (!this._c) { const f = doc.createDocumentFragment(); while (this.firstChild) f.appendChild(this.firstChild); Object.defineProperty(this, '_c', { value: f, configurable: true }); } return this._c; } get innerHTML() { const d = doc.createElement('div'); d.appendChild(this.content.cloneNode(true)); return d.innerHTML; } set innerHTML(v) { this.content.replaceChildren(trozoDe(v)); } });
elem('HTMLIFrameElement', 'iframe', class extends HTMLElement { get contentWindow() { return ventanaMarco(this); } get contentDocument() { const s = this.getAttribute('sandbox'); if (s !== null || !this.isConnected) return null; const v = ventanaMarco(this); return v._lejos ? null : v.document; } }); refleja(C.HTMLIFrameElement, 'srcdoc allow name sandbox loading', 0, ''); deUrl(C.HTMLIFrameElement, 'src'); elem('HTMLObjectElement', 'object'); elem('HTMLEmbedElement', 'embed'); deUrl(C.HTMLEmbedElement, 'src');
// tablas
const filasDe = t => lista([...t.querySelectorAll('tr')].filter(r => r.closest('table') === t || r.parentNode === t));
const conFilas = { insertRow(i = -1) { const r = doc.createElement('tr'), v = this.rows; if (i < 0 || i >= v.length) { let b = this; if (this.localName === 'table') { b = v.length ? v[v.length - 1].parentNode : this.tBodies[0]; if (!b) { b = doc.createElement('tbody'); this.appendChild(b); } } b.appendChild(r); } else v[i].before(r); return r; }, deleteRow(i) { const v = this.rows; v[i < 0 ? v.length - 1 : i].remove(); } };
elem('HTMLTableElement', 'table', class extends HTMLElement {
  get rows() { return filasDe(this); } get tBodies() { return lista([...this.children].filter(e => e.localName === 'tbody')); } get tHead() { return [...this.children].find(e => e.localName === 'thead') || null; } get tFoot() { return [...this.children].find(e => e.localName === 'tfoot') || null; } get caption() { return this.querySelector('caption'); }
  createTHead() { let t = this.tHead; if (!t) { t = doc.createElement('thead'); this.prepend(t); } return t; } createTFoot() { let t = this.tFoot; if (!t) { t = doc.createElement('tfoot'); this.append(t); } return t; } createTBody() { const t = doc.createElement('tbody'); this.append(t); return t; } createCaption() { let t = this.caption; if (!t) { t = doc.createElement('caption'); this.prepend(t); } return t; } deleteTHead() { if (this.tHead) this.tHead.remove(); }
}); oculto(C.HTMLTableElement.prototype, conFilas);
elem('HTMLTableSectionElement', 'tbody thead tfoot', class extends HTMLElement { get rows() { return lista([...this.children].filter(e => e.localName === 'tr')); } }); oculto(C.HTMLTableSectionElement.prototype, conFilas);
elem('HTMLTableRowElement', 'tr', class extends HTMLElement { get cells() { return lista([...this.children].filter(e => e.localName === 'td' || e.localName === 'th')); } get rowIndex() { const t = this.closest('table'); return t ? t.rows.indexOf(this) : -1; } get sectionRowIndex() { return this.parentNode && this.parentNode.rows ? this.parentNode.rows.indexOf(this) : -1; } insertCell(i = -1) { const c = doc.createElement('td'), v = this.cells; if (i < 0 || i >= v.length) this.appendChild(c); else v[i].before(c); return c; } deleteCell(i) { const v = this.cells; v[i < 0 ? v.length - 1 : i].remove(); } });
elem('HTMLTableCellElement', 'td th', class extends HTMLElement { get cellIndex() { return this.parentNode ? this.parentNode.cells.indexOf(this) : -1; } }); refleja(C.HTMLTableCellElement, 'colSpan rowSpan', 2, 1); refleja(C.HTMLTableCellElement, 'headers scope abbr', 0, ''); C.HTMLTableDataCellElement = C.HTMLTableHeaderCellElement = C.HTMLTableCellElement;
for (const n of ['indexOf', 'map', 'filter', 'some', 'every', 'find', 'reduce', 'slice', 'includes']) Object.defineProperty(NodeList.prototype, '_' + n, { value: Array.prototype[n] });   // solo para aquí dentro
Object.defineProperty(NodeList.prototype, 'indexOf', { value: Array.prototype.indexOf, configurable: true });

// ---------------- document ----------------
const tituloDe = d => { const t = d.querySelector('title'); return t ? t.textContent.trim().replace(/\s+/g, ' ') : ''; }, ponTitulo = (d, v) => { let t = d.querySelector('title'); if (!t) { t = d.createElement('title'); (d.head || d.documentElement).append(t); } t.textContent = v; if (!PAG) Z.sis('titulo', String(v)); };
class Document extends Node {
  get documentElement() { return this.firstElementChild; } get defaultView() { return this === doc ? W : null; } get URL() { return W.location.href; } get documentURI() { return this.URL; } get location() { return W.location; } set location(v) { W.location = v; }
  get body() { return this === doc ? Z.cuerpo() : this.querySelector('body'); } set body(v) { const b = this.body; if (b) b.replaceWith(v); else this.documentElement.append(v); } get head() { return this.querySelector('head'); }
  get title() { return tituloDe(this); } set title(v) { ponTitulo(this, v); }
  get characterSet() { return 'UTF-8'; } get charset() { return 'UTF-8'; } get contentType() { return 'text/html'; } get compatMode() { return 'CSS1Compat'; } get doctype() { return { name: 'html', publicId: '', systemId: '', nodeType: 10 }; } get referrer() { return PAG ? PAG.ref : ''; } get domain() { return PAG ? PAG.u.hostname : ''; } set domain(v) {} get lastModified() { return ''; }
  get cookie() { return galletas(); } set cookie(v) { galletas(v); }
  get activeElement() { return conFoco && conFoco.isConnected ? conFoco : this.body; } hasFocus() { return conVentana; }
  get hidden() { return !aLaVista; } get visibilityState() { return aLaVista ? 'visible' : 'hidden'; } get webkitHidden() { return !aLaVista; }
  get styleSheets() { return [...this.querySelectorAll('style,link[rel=stylesheet]')].map(hojaDe); } get forms() { return this.querySelectorAll('form'); } get images() { return this.querySelectorAll('img'); } get links() { return this.querySelectorAll('a[href],area[href]'); } get scripts() { return this.querySelectorAll('script'); } get all() { return this.querySelectorAll('*'); } get embeds() { return lista([]); }
  get scrollingElement() { return this.documentElement; } get fullscreenElement() { return enCompleta; } get webkitFullscreenElement() { return enCompleta; } get fullscreenEnabled() { return true; } exitFullscreen() { return pantallaCompleta(null); } webkitExitFullscreen() { return pantallaCompleta(null); } get pointerLockElement() { return ratonFijo; } exitPointerLock() { sueltaRaton(); }
  get currentScript() { return guionActual; } get implementation() { return { createHTMLDocument: t => { const d = nuevoDoc('<!doctype html><html><head><title></title></head><body></body></html>', 'text/html'); if (t) d.querySelector('title').textContent = t; return d; }, createDocument: () => nuevoDoc('', 'text/xml'), hasFeature: () => true }; }
  createElementNS(n, t) { return n === SVG ? Z.creaSvg(null, String(t)) : this.createElement(t); } createAttribute(n) { let v = ''; return { name: n, get value() { return v; }, set value(x) { v = String(x); } }; } createCDATASection(s) { return this.createTextNode(s); } createProcessingInstruction() { return this.createComment(''); }
  createEvent(t) { const K = { customevent: CustomEvent, mouseevent: MouseEvent, mouseevents: MouseEvent, keyboardevent: KeyboardEvent, uievent: UIEvent, uievents: UIEvent }[String(t).toLowerCase()] || Event; return new K(''); }
  createRange() { return new Range(); } createTreeWalker(r, q, f) { return new TreeWalker(r, q, f); } createNodeIterator(r, q, f) { return new TreeWalker(r, q, f, true); }
  importNode(n, h) { return n.cloneNode(h); } adoptNode(n) { n.remove && n.remove(); return n; } getSelection() { return W.getSelection(); }
  getElementsByName(n) { return this.querySelectorAll(`[name="${CSS.escape(n)}"]`); }
  elementFromPoint(x, y) { return Z.en(x, y); } elementsFromPoint(x, y) { const v = []; let e = Z.en(x, y); while (e && e.nodeType === 1) { v.push(e); e = e.parentElement; } return v; } caretRangeFromPoint(x, y) { return cursorEn(x, y); } caretPositionFromPoint(x, y) { const r = cursorEn(x, y); return r && { offsetNode: r.startContainer, offset: r.startOffset }; }
  execCommand(c, u, v) { return ordenEditar(String(c).toLowerCase(), v); } queryCommandSupported() { return true; } queryCommandEnabled() { return true; } queryCommandState(c) { return estadoEditar(String(c).toLowerCase()); } queryCommandValue(c) { return valorEditar(String(c).toLowerCase()); }
  write(...s) { escribeDoc(this, s.join('')); } writeln(...s) { escribeDoc(this, s.join('') + '\n'); } open() { this._abierto = true; return this; } close() { cierraDoc(this); }
  get fonts() { return letras; } get timeline() { return { currentTime: Z.ahora() - T0 }; } getAnimations() { return []; } get pictureInPictureEnabled() { return false; } get designMode() { return 'off'; } set designMode(v) { if (v === 'on') this.body.contentEditable = 'true'; } startViewTransition(f) { const p = Promise.resolve().then(f); return { finished: p, ready: p, updateCallbackDone: p, skipTransition: nada }; } get readyState() { return estadoDoc; } get prerendering() { return false; }
}
for (const k of ['getElementsByTagName', 'getElementsByTagNameNS', 'getElementsByClassName']) Object.defineProperty(Document.prototype, k, { value: Element.prototype[k], writable: true, configurable: true });
class HTMLDocument extends Document {}
class XMLDocument extends Document {}
conOn(Document.prototype, ON_ELEM + ' readystatechange visibilitychange pointerlockchange pointerlockerror selectionchange');
let estadoDoc = 'loading', guionActual = null, conFoco = null, conVentana = true, aLaVista = true, captura = null, ratonDebajo = null, enCompleta = null, ratonFijo = null;
// otro documento suelto (DOMParser, document.implementation): un trozo que se porta como documento
const nuevoDoc = (s, tipo) => { const f = doc.createDocumentFragment(); if (/xml|svg/.test(tipo)) { Z.ponXml(f, s); Object.setPrototypeOf(f, XMLDocument.prototype); } else { Z.ponHtml(f, /<html[\s>]/i.test(s) ? s : `<html><head></head><body>${s}</body></html>`); Object.setPrototypeOf(f, HTMLDocument.prototype); } return f; };
class DOMParser { parseFromString(s, t = 'text/html') { return nuevoDoc(String(s), t); } }
class XMLSerializer { serializeToString(n) { let s = n._fuera || n.innerHTML || (n.documentElement ? n.documentElement._fuera : n.textContent); if (n instanceof SVGElement && !/^<[^>]*\sxmlns=/.test(s)) s = s.replace(/^<([\w:-]+)/, `<$1 xmlns="${SVG}"`); return s; } }
class NodeFilter {} for (const [k, v] of Object.entries({ FILTER_ACCEPT: 1, FILTER_REJECT: 2, FILTER_SKIP: 3, SHOW_ALL: 0xFFFFFFFF, SHOW_ELEMENT: 1, SHOW_TEXT: 4, SHOW_COMMENT: 128 })) Object.defineProperty(NodeFilter, k, { value: v, enumerable: true });
class TreeWalker {
  constructor(r, q = 0xFFFFFFFF, f = null, it = false) { this.root = r; this.whatToShow = q; this.filter = f; this.currentNode = r; this._it = it; this._pr = it; }
  _vale(n) { if (!(this.whatToShow >>> (n.nodeType - 1) & 1)) return 3; if (!this.filter) return 1; return typeof this.filter === 'function' ? this.filter(n) : this.filter.acceptNode(n); }
  nextNode() { let n = this.currentNode; if (this._pr) { this._pr = false; if (this._vale(n) === 1) return n; } let r = 1; for (;;) { let s = r !== 2 && n.firstChild; while (!s) { if (n === this.root || !n) return null; s = n.nextSibling; if (!s) n = n.parentNode; } n = s; r = this._vale(n); if (r === 1) return this.currentNode = n; } }
  previousNode() { let n = this.currentNode; while (n && n !== this.root) { let s = n.previousSibling; if (s) { while (s.lastChild) s = s.lastChild; n = s; } else n = n.parentNode; if (n && this._vale(n) === 1) return this.currentNode = n; } return null; }
  parentNode() { let n = this.currentNode; while (n && n !== this.root) { n = n.parentNode; if (n && this._vale(n) === 1) return this.currentNode = n; } return null; }
  firstChild() { for (let n = this.currentNode.firstChild; n; n = n.nextSibling) if (this._vale(n) === 1) return this.currentNode = n; return null; } nextSibling() { for (let n = this.currentNode.nextSibling; n; n = n.nextSibling) if (this._vale(n) === 1) return this.currentNode = n; return null; }
  [Symbol.iterator]() { const t = this; return { next() { const v = t.nextNode(); return { value: v, done: !v }; }, [Symbol.iterator]() { return this; } }; }
}
// hojas de estilo vistas desde JavaScript: insertRule añade texto al <style>
const HJ = Symbol('hoja');
const trocearReglas = s => { const v = []; let n = 0, i = 0; for (let k = 0; k < s.length; k++) { const c = s[k]; if (c === '{') n++; else if (c === '}') { if (--n === 0) { v.push(s.slice(i, k + 1).trim()); i = k + 1; } } } return v; };
class CSSStyleSheet {
  constructor() { this.ownerNode = null; this.disabled = false; this._t = ''; this.media = { mediaText: '', length: 0 }; }
  get cssRules() { return trocearReglas(this.ownerNode ? this.ownerNode.textContent : this._t).map(t => { const p = t.indexOf('{'), sel = t.slice(0, p).trim(); return { cssText: t, selectorText: sel, type: sel[0] === '@' ? 4 : 1, style: { cssText: t.slice(p + 1, -1).trim() } }; }); } get rules() { return this.cssRules; }
  insertRule(r, i = 0) { const v = trocearReglas(this.ownerNode ? this.ownerNode.textContent : this._t); v.splice(i, 0, r); this.replaceSync(v.join('\n')); return i; } deleteRule(i) { const v = trocearReglas(this.ownerNode ? this.ownerNode.textContent : this._t); v.splice(i, 1); this.replaceSync(v.join('\n')); } addRule(s, r) { this.insertRule(`${s}{${r}}`, this.cssRules.length); }
  replaceSync(s) { this._t = s; if (this.ownerNode) this.ownerNode.textContent = s; } replace(s) { this.replaceSync(s); return Promise.resolve(this); }
}
const hojaDe = e => { let h = e[HJ]; if (!h) { h = new CSSStyleSheet(); h.ownerNode = e; Object.defineProperty(e, HJ, { value: h }); } return h; };
let adoptadas = []; Object.defineProperty(Document.prototype, 'adoptedStyleSheets', { configurable: true, get() { return adoptadas; }, set(v) { adoptadas = [...v]; for (const h of adoptadas) if (!h.ownerNode) { const s = doc.createElement('style'); s.textContent = h._t; doc.head.append(s); h.ownerNode = s; } } });
const CSS = W.CSS = { escape: s => String(s).replace(/[\0-\x1f\x7f]|^-?\d|^-$|[^\w\u0080-\uffff-]/g, (c, i) => c === '\0' ? '\ufffd' : /[\0-\x1f\x7f\d]/.test(c) ? (c.length > 1 ? '-' : '') + '\\' + c.charCodeAt(c.length - 1).toString(16) + ' ' : '\\' + c), supports(a, b) { if (b !== undefined) return Z.valeCss(a, String(b)); const s = String(a), m = /^\s*selector\((.*)\)\s*$/s.exec(s); if (m) return Z.valeCss(m[1]); if (/\b(and|or|not)\b/.test(s)) return s.split(/\band\b/).every(x => { const n = /^\s*not\b/.test(x), q = /\(([^():]+):(.*)\)/s.exec(x); const v = q ? Z.valeCss(q[1].trim(), q[2].trim()) : false; return n ? !v : v; }); const q = /^\s*\(?\s*([\w-]+)\s*:\s*(.*?)\s*\)?\s*$/s.exec(s); return q ? Z.valeCss(q[1], q[2]) : false; }, registerProperty: nada, px: v => v + 'px' };

// la clase de cada nodo nuevo
const protoDe = (tag, svg, tipo) => {
  if (tipo === 3) return Text.prototype; if (tipo === 8) return Comment.prototype; if (tipo === 9) return HTMLDocument.prototype; if (tipo === 11) return DocumentFragment.prototype;
  if (svg) return (deSvg[tag] || SVGElement).prototype;
  return (Object.prototype.hasOwnProperty.call(deTag, tag) ? deTag[tag] : tag.includes('-') || !/^(abbr|address|article|aside|b|bdi|bdo|big|center|cite|code|dd|dfn|dt|em|figcaption|figure|footer|header|hgroup|i|kbd|main|mark|nav|noscript|rp|rt|ruby|s|samp|search|section|small|strong|sub|summary|sup|u|var|wbr)$/.test(tag) ? C.HTMLUnknownElement : HTMLElement).prototype;
};
class SVGGraphicsElement extends SVGElement {} class SVGSVGElement extends SVGGraphicsElement {} class SVGGeometryElement extends SVGGraphicsElement {} class SVGPathElement extends SVGGeometryElement {} class SVGTextElement extends SVGGraphicsElement {} class SVGGradientElement extends SVGElement {}
const deSvg = { __proto__: null, svg: SVGSVGElement, path: SVGPathElement, text: SVGTextElement }; for (const [n, B] of [['A G Use Image:image Switch ForeignObject:foreignObject Defs Symbol ClipPath:clipPath Mask Marker Pattern', SVGGraphicsElement], ['Rect Circle Ellipse Line Polyline Polygon', SVGGeometryElement], ['TSpan:tspan TextPath:textPath', SVGTextElement], ['LinearGradient:linearGradient RadialGradient:radialGradient', SVGGradientElement], ['Stop Title Desc Style Script Filter Metadata Animate', SVGElement]]) for (const t of n.split(' ')) { const [k, e] = t.split(':'), K = { ['SVG' + k + 'Element']: class extends B {} }['SVG' + k + 'Element']; C[K.name] = K; deSvg[e || k.toLowerCase()] = K; }
// un popover auto se va al pulsar fuera de el, al pulsar Escape y al abrir otro
const cierraPopovers = (e, n = e && e.nodeType === 1 ? e : e && e.parentNode) => { for (const p of doc.querySelectorAll(':popover-open')) if (p.popover === 'auto' && !(n && (p.contains(n) || n.closest && n.closest(`[popovertarget="${CSS.escape(p.id)}"]`)))) p.hidePopover(); };
Object.setPrototypeOf(doc, HTMLDocument.prototype);
