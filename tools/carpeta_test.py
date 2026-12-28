#!/usr/bin/env python3
"""Guardar, crear o mover algo a una carpeta que no existe (o que acaban de borrar) falla y no toca nada mas del disco. Antes la entrada nueva se
apuntaba en un cluster cualquiera, a veces dentro de otro archivo, y lo que se movia se perdia.   tools/carpeta_test.py CARPETA"""
import hashlib, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import banco as B, imgfs
from banco import bien, disco, vm, INI, TERM
def arbol(img, c=''):
    r = {}
    for n in imgfs.ls(img, c) or []:
        f = f'{c}/{n}'.strip('/'); b = imgfs.get(img, f)
        if b is None: r[f] = 'carpeta'; r.update(arbol(img, f))
        else: r[f] = hashlib.sha256(b).hexdigest()
    return r
if __name__ == '__main__':
    out = os.path.abspath(sys.argv[1]); img = disco(out, 'car', {'DOCS/mio.txt': b'lo mio\n', 'DOCS/otro.txt': b'otro\n'}); a = arbol(img)
    O = [f'{o}\n' for i in range(6) for o in (f'touch /sys/NOHAY{i}/nada{i}', f'cp /sys/DOCS/otro.txt /sys/NOHAY{i}/copia', f'mkdir /sys/NOHAY{i}/dentro')] + ['mv /sys/DOCS/mio.txt /sys/NOHAY/mio.txt\n', 'touch /sys/DOCS/si.txt\n', 'mkdir /sys/DOCS/nueva\n', 'mv /sys/DOCS/otro.txt /sys/DOCS/nueva/otro.txt\n', 'sync\n']
    t = vm(out, 'car', img, INI + TERM + [x for o in O for x in ('type:' + o, 'sleep:0.25')] + ['sleep:2', 'shot:fin'], 4715, timeout='60'); b = arbol(img)
    suyo = lambda f: f.startswith(('DIAG', 'ESCRITORIO')) or f.startswith(('ZUNZUN/', 'PROGRAMAS')) and not f.endswith(('.BIN', '.EFI'))   # lo que el sistema apunta por su cuenta
    mal = sorted(f for f in {*a, *b} if a.get(f) != b.get(f) and not suyo(f) and f not in ('DOCS/si.txt', 'DOCS/nueva', 'DOCS/nueva/otro.txt', 'DOCS/otro.txt'))
    bien(not mal, f'nada mas ha cambiado: {mal}'); bien(imgfs.get(img, 'DOCS/mio.txt') == b'lo mio\n', 'lo que no se puede mover sigue en su sitio')
    bien(imgfs.get(img, 'DOCS/nueva/otro.txt') == b'otro\n' and imgfs.get(img, 'DOCS/otro.txt') is None and 'DOCS/si.txt' in b, 'y donde si hay carpeta, todo como siempre'); B.fin('carpeta que no existe')
