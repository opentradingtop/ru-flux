#!/usr/bin/env python3
"""Hace user/lib/zonas_tab.h: las zonas horarias de tools/zonas.tsv con las reglas oficiales de la base de datos tz (dominio publico), leidas de
/usr/share/zoneinfo. De cada una va la regla que vale de aqui en adelante (la cadena POSIX del final de cada archivo) y, aparte, los cambios ya
anunciados que se salen de ella (el invierno de 2026 en Cuba, por ejemplo). Uso: python3 -I tools/mkzonas.py; hay que repetirlo cuando salga una tz nueva."""
import os, struct, datetime, sys
from zoneinfo import ZoneInfo
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); Z = '/usr/share/zoneinfo/'
def lee(z):
    d = open(Z + z, 'rb').read(); assert d[:4] == b'TZif'; g = lambda o: struct.unpack('>6I', d[o + 20:o + 44]); a = g(0); o = 44 + a[3] * 5 + a[4] * 6 + a[5] + a[2] * 8 + a[1] + a[0]
    isut, isstd, leap, nt, ntyp, nch = g(o); o += 44; t = struct.unpack(f'>{nt}q', d[o:o + 8 * nt]); i = d[o + 8 * nt:o + 9 * nt]; o += 9 * nt; ty = [struct.unpack('>iBB', d[o + 6 * k:o + 6 * k + 6]) for k in range(ntyp)]
    return [(x, ty[k][0] // 60, ty[k][1]) for x, k in zip(t, i)], d.rstrip(b'\n').split(b'\n')[-1].decode()
sys.path.insert(0, 'tools'); import tzposix
DESDE = int(datetime.datetime(2026, 1, 1, tzinfo=datetime.timezone.utc).timestamp())
filas, exc = [], []
for l in open('tools/zonas.tsv', encoding='utf8').read().splitlines():
    z, ciudad, pais, cc = (l + '\t\t\t').split('\t')[:4]
    if z == 'UTC': filas.append((z, ciudad, pais, cc, 'UTC0')); continue
    tr, regla = lee(z)
    # trozos entre cambios explicitos que no salen de la regla
    ts = [x for x in tr if x[0] >= DESDE]; antes = [x for x in tr if x[0] < DESDE][-1:]
    puntos = [(DESDE, antes[0][1])] if antes else []; puntos += [(x[0], x[1]) for x in ts]
    for k, (a, m) in enumerate(puntos):
        b = puntos[k + 1][0] if k + 1 < len(puntos) else a
        for h in range(a // 60, b // 60, 60 * 24):
            if tzposix.minutos(regla, h) != m: exc.append((len(filas), a // 60, b // 60, m)); break
    filas.append((z, ciudad, pais, cc, regla))
v = open(Z + '+VERSION').read().strip() if os.path.exists(Z + '+VERSION') else '?'
with open('user/lib/zonas_tab.h', 'w', encoding='utf8') as f:
    f.write(f'/* Generado por tools/mkzonas.py con la base de datos tz {v} (dominio publico). No editar a mano */\n#define TZ_VERSION "{v}"\n')
    f.write('static const struct { const char *id, *ciudad, *pais, *cc, *regla; } ZT[] = {\n' + ''.join('    {"%s", "%s", "%s", "%s", "%s"},\n' % x for x in filas) + '};\n')
    f.write('/* lo anunciado que se sale de la regla: zona, desde y hasta (minutos desde 1970) y minutos que hay que sumar */\nstatic const struct { short z, min; int a, b; } ZX[] = {' + ', '.join('{%d, %d, %d, %d}' % (z, m, a, b) for z, a, b, m in exc) + (', ' if exc else '') + '{-1, 0, 0, 0}};\n')
print(len(filas), 'zonas, tz', v, '; excepciones:', [(filas[z][0], datetime.datetime.fromtimestamp(a * 60, datetime.timezone.utc).date().isoformat(), datetime.datetime.fromtimestamp(b * 60, datetime.timezone.utc).date().isoformat(), m) for z, a, b, m in exc])
