#!/usr/bin/env python3
"""Los textos del sistema en cada idioma, desde tools/traducciones.tsv (clave<TAB>espanol o -<TAB>ingles<TAB>aleman).
  mki18n.py CARPETA        textos-es.bin, textos-en.bin y textos-de.bin: van en /rd/res y los lee user/lib/i18n.c. Hasta la 0.9.11 la tabla iba dentro de cada programa
  mki18n.py --tabla F.h    la tabla en C, para el escritorio remoto de Linux, que no tiene /rd"""
import os, re, struct, sys
src = 'tools/traducciones.tsv'; fmt = lambda x: re.findall(r'%[-+0-9.*]*l?[a-z%]', x); seen = {}
for n, ln in enumerate(open(src, encoding='utf-8'), 1):
    ln = ln.rstrip('\n')
    if not ln: continue
    c = ln.split('\t')
    if len(c) != 4 or not all(c): sys.exit('%s:%d faltan columnas (clave, espanol o -, ingles, aleman): %s' % (src, n, ln[:80]))
    k, es, en, de = c
    for t in (en, de, *([es] if es != '-' else [])):
        if fmt(k) != fmt(t): sys.exit('%s:%d formato distinto: %s | %s' % (src, n, k, t))
    seen.setdefault(k, (es, en, de))
def texto(s):   # \n y \t del archivo son escapes de C; cualquier otra barra invertida (rutas de Windows: WinSxS\pending.xml) es literal
    return re.sub(r'\\([nt\\])', lambda m: {'n': '\n', 't': '\t', '\\': '\\'}[m.group(1)], s)
if sys.argv[1] == '--tabla':
    q = lambda s: '"' + texto(s).replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n').replace('\t', '\\t') + '"'
    with open(sys.argv[2], 'w', encoding='utf-8') as o:
        o.write('/* Generado por tools/mki18n.py: {clave, espanol con acentos o 0, ingles (EE. UU.), aleman} */\nstatic const char *const TRT[][4] = {\n')
        for k, (es, en, de) in seen.items(): o.write('    {%s, %s, %s, %s},\n' % (q(k), '0' if es == '-' else q(es), q(en), q(de)))
        o.write('};\n')
    print(sys.argv[2], len(seen)); sys.exit(0)
def h1(b):
    h = 2166136261
    for c in b: h = (h ^ c) * 16777619 & 0xffffffff
    return h
def h2(b):
    h = 5381
    for c in b: h = (h * 33 ^ c) & 0xffffffff
    return h
def archivo(v):   # 'ZTX1', cuantos, casillas; casillas (numero + 1); de cada uno, sus dos resumenes y donde esta el texto; y los textos
    ns = 1
    while ns < len(v) * 2: ns *= 2
    cas = [0] * ns; fila = []; t = bytearray(); base = 12 + 4 * ns + 12 * len(v); vistos = set()
    for i, (k, x) in enumerate(v):
        k = texto(k).encode(); a, b = h1(k), h2(k); assert (a, b) not in vistos, k; vistos.add((a, b)); p = a & ns - 1
        while cas[p]: p = p + 1 & ns - 1
        cas[p] = i + 1; fila.append(struct.pack('<III', a, b, base + len(t))); t += texto(x).encode() + b'\0'
    return b'ZTX1' + struct.pack('<II', len(v), ns) + struct.pack('<%dI' % ns, *cas) + b''.join(fila) + t
os.makedirs(sys.argv[1], exist_ok=True)
for i, l in enumerate(('es', 'en', 'de')):
    v = [(k, c[i]) for k, c in seen.items() if c[i] != '-']; d = archivo(v); open('%s/textos-%s.bin' % (sys.argv[1], l), 'wb').write(d); print(l, len(v), 'textos,', len(d), 'octetos')
