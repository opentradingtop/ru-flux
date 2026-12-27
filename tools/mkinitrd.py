#!/usr/bin/env python3
"""Empaqueta programas y recursos en INITRD.BIN (formato ZRD1)."""
import os, struct, sys
out, *dirs = sys.argv[1:]
files = []
prefixes = ['bin', 'res', 'inst', 'res']   # la cuarta: los textos de cada idioma (tools/mki18n.py)
for d, pre in zip(dirs, prefixes):
    if not os.path.isdir(d):
        continue
    for n in sorted(os.listdir(d)):
        p = os.path.join(d, n)
        if os.path.isfile(p) and not n.startswith('.'):
            files.append((f'{pre}/{n}', open(p, 'rb').read()))
# la Escuela es un solo programa con seis nombres: cada uno, una materia por la que empezar
ESCUELA = ['mates', 'ingles', 'lengua', 'geografia', 'informatica', 'didacticos']
files = [f for f in files if f[0] != 'bin/escuela'] + [(f'bin/{n}', d) for p, d in files if p == 'bin/escuela' for n in ESCUELA]
# el conversor es una app web que viene con el sistema (res/CONVERSOR.HTML): el programa que la abre es corola, con otro nombre. En 32 bits
# y en la Pi no hay corola, y tampoco conversor
corola = [d for p, d in files if p == 'bin/corola']
files = files + [('bin/conversor', d) for d in corola] if corola else [f for f in files if f[0] != 'res/CONVERSOR.HTML']
hdr_size = 16 + 64 * len(files)
off = hdr_size
body = bytearray()
table = bytearray()
sitio = {}
for name, data in files:
    # lo que ya esta no se repite: los dos nombres apuntan al mismo sitio
    if id(data) in sitio:
        table += struct.pack('<52sII I'.replace(' ', ''), name.encode(), sitio[id(data)], len(data), 0)
        continue
    sitio[id(data)] = off
    table += struct.pack('<52sII I'.replace(' ', ''), name.encode(), off, len(data), 0)
    body += data + bytes(-len(data) % 16)
    off = hdr_size + len(body)
open(out, 'wb').write(b'ZRD1' + struct.pack('<III', len(files), off, 0) + table + body)
print(f'{out}: {len(files)} archivos, {off} bytes')
