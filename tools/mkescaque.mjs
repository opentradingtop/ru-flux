#!/usr/bin/env node
// Saca de ESCAQUE (el juego en HTML) las lecciones y los textos en español, ingles y aleman para rust/ajedrez.
//   node tools/mkescaque.mjs ESCAQUE.html     escribe rust/ajedrez/lecciones.txt y textos.txt (un dato por linea, separado por tabuladores)
import fs from 'node:fs'; import vm from 'node:vm';
const h = fs.readFileSync(process.argv[2], 'utf8'), entre = (a, b, d = 0) => { const i = h.indexOf(a, d) ; return h.slice(i, h.indexOf(b, i)); };
const L = vm.runInNewContext(entre('var LESSONS=[', '</script>') + ';({LESSONS,CHECKLIST})'), I = vm.runInNewContext('(' + entre('es:{sub:', '\n};').replace(/^/, '{') + '\n})');
const tres = o => [o.es, o.en ?? o.es, o.de ?? o.es].map(x => { if (/[\t\n]/.test(x)) throw x; return x; }).join('\t'), sal = [];
for (const l of L.LESSONS) {
  sal.push(['L', l.id, l.cat, l.type, l.fen].join('\t'));
  for (const [k, c] of [['t', 'titulo'], ['c', 'idea'], ['r', 'riesgo'], ['task', 'tarea'], ['ok', 'bien'], ['alt', 'otra']]) if (l[k]) sal.push(c + '\t' + tres(l[k]));
  if (l.marks) sal.push('marcas\t' + l.marks.map(x => x.join('')).join(' ')); if (l.arrows) sal.push('flechas\t' + l.arrows.map(x => x.join('')).join(' '));
  if (l.accept) sal.push('vale\t' + l.accept.join(' ')); if (l.mate1) sal.push('mate\t' + l.sol); if (l.hint) sal.push('pista\t' + l.hint);
  for (const [k, v] of Object.entries(l.after || {})) sal.push('sigue\t' + k + '\t' + v.join(' '));
  for (const s of l.steps || []) sal.push(['paso', s.m, tres(s.x), (s.marks || []).map(x => x.join('')).join(' '), (s.arrows || []).map(x => x.join('')).join(' ')].join('\t'));
  const raras = Object.keys(l).filter(k => !['id', 'cat', 'type', 'fen', 't', 'c', 'r', 'task', 'ok', 'alt', 'marks', 'arrows', 'accept', 'mate1', 'sol', 'hint', 'after', 'steps'].includes(k)); if (raras.length) throw 'campos nuevos: ' + raras; }
sal.push('lista\t' + tres(L.CHECKLIST.t)); L.CHECKLIST.i.es.forEach((x, i) => sal.push('punto\t' + tres({ es: x, en: L.CHECKLIST.i.en[i], de: L.CHECKLIST.i.de[i] })));
fs.writeFileSync('rust/ajedrez/lecciones.txt', sal.join('\n').replaceAll('…', '...') + '\n');
const t = [], anda = (p, a, b, c) => { for (const k of Object.keys(a)) if (typeof a[k] === 'object') anda(p + k + '.', a[k], b[k], c[k]); else t.push(p + k + '\t' + tres({ es: a[k], en: b[k], de: c[k] })); };
anda('', I.es, I.en, I.de); fs.writeFileSync('rust/ajedrez/textos.txt', t.join('\n').replaceAll('…', '...') + '\n'); console.log(L.LESSONS.length, 'lecciones,', t.length, 'textos');
