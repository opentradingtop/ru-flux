#!/usr/bin/env python3
"""Junta los .js de una carpeta, por orden de nombre, en una cabecera de C: junta_js.py CARPETA SALIDA.h NOMBRE"""
import glob, os, sys
src, out, name = sys.argv[1:4]
v = sorted(glob.glob(os.path.join(src, '*.js')))
t = '\n'.join(open(f, encoding='utf-8').read().rstrip('\n') for f in v)
tr = {i: '\\%03o' % i for i in range(256)}
tr.update({i: chr(i) for i in range(32, 127)}); tr[34] = '\\"'; tr[92] = '\\\\'; tr[63] = '\\?'
lin = ['/* Generado por tools/junta_js.py a partir de %s. No editar. */' % src, 'static const char %s[] =' % name]
lin += ['    "%s\\n"' % ''.join(tr[b] for b in l.encode('utf-8')) for l in t.split('\n')]
lin[-1] += ';'
open(out, 'w').write('\n'.join(lin) + '\n')
