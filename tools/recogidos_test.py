#!/usr/bin/env python3
"""Los 4 escritorios y sus columnas: en el primero se ven los encabezados; en los demas, solo un triangulo arriba a la izquierda que los saca, y
cada escritorio se acuerda de lo suyo. Uso: recogidos_test.py CARPETA [CASO...]   PUERTO=4920 (usa uno por caso)"""
import concurrent.futures, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4920'))
def tema(sc, arriba=0, texto=1): return f'ZTEMA1\nf766e\n3b4252\n111827\nffffff\nc8cdd6\nc0392b\nb3b3c\n134e4a\n1f2937\n111827\nf766e\ncfe3e2\nf3f4f6\ne5e7eb\nc4c9d2\n1f2937\n6b7280\nffffff\n1\n{texto}\n{arriba}\n0\n{sc}\n1\n1\n0\n'.encode()
def claros(f, x0, y0, x1, y1):   # puntos casi blancos en ese trozo: los de las letras y las flechas
    w, h, n, F = png(f); return sum(min(F[y][x * n:x * n + 3]) > 200 for y in range(y0, y1) for x in range(x0, x1))
def caso(k, i):
    W, H, sc, arr = {'x220': (1024, 768, 0, 0), 'grandes': (1280, 800, 2, 0), 'arriba': (1280, 800, 1, 1)}[k]; Y = 36 if arr else 0; T = f'click:14,{Y + 14}'; C = f'click:60,{Y + 14}'; L = 'move:700,500'; r = out + '/r-' + k + '/'   # L: el puntero, fuera de lo que se cuenta
    # en uno, con la letra a cero: un tema estropeado no puede dejar sin escritorio
    img = disco(out, k, {'ZUNZUN/TEMA.TXT': tema(sc, arr, 0 if k == 'x220' else 1), 'ESCRITORIO/Uno.txt': b'x'}, 'terminal_logo=0\n')
    t = vm(out, k, img, INI + ['key:ctrl-alt-1', 'sleep:1.5', L, 'shot:uno', 'key:ctrl-alt-2', 'wait:escritorio 2, ventanas', 'sleep:0.8', 'shot:dos', C, 'sleep:0.5', T, 'wait:escritorio 2 encabezados a la vista', 'sleep:0.4', L, 'sleep:0.2', 'shot:dos-titulos',
        C, 'wait:categoria 0 abierta', 'sleep:0.4', L, 'sleep:0.2', 'shot:dos-abierta', 'key:ctrl-alt-1', 'sleep:1', L, 'sleep:0.2', 'shot:uno-otra', C, 'waitcount:categoria 0 abierta|2', 'key:ctrl-alt-2', 'sleep:0.8', L, 'sleep:0.2', 'shot:dos-otra', C, 'wait:categoria 0 cerrada', T, 'wait:escritorio 2 encabezados recogidos', 'sleep:0.4', L, 'sleep:0.2', 'shot:dos-recogido',
        'key:ctrl-alt-3', 'wait:escritorio 3, ventanas', 'sleep:0.8', 'shot:tres', 'rclick:500,400', 'sleep:0.6', 'click:560,415', 'sleep:0.8', 'type:Cartas\n', 'wait:carpeta creada en el escritorio: Cartas', 'sleep:0.8', 'shot:tres-carpeta', 'key:ctrl-alt-4', 'wait:escritorio 4, ventanas', 'sleep:0.8', 'shot:cuatro'], P + i, timeout='25', mas=['--size', f'{W},{H}', '--vga', f'VGA,vgamem_mb=32,xres={W},yres={H}'])
    tit = lambda f: claros(r + f + '.png', 30, Y, W, Y + 24); tri = lambda f: claros(r + f + '.png', 4, Y + 4, 28, Y + 28); col = lambda f: claros(r + f + '.png', 30, Y + 30, 130, Y + 130)
    v = {f: (tri(f), tit(f), col(f)) for f in ('uno', 'dos', 'dos-titulos', 'dos-abierta', 'uno-otra', 'dos-otra', 'dos-recogido', 'tres', 'tres-carpeta', 'cuatro')}
    bien(v['uno'][1] > 300 and all(v[f][1] == 0 for f in ('dos', 'dos-recogido', 'tres', 'cuatro')), f'{k}: encabezados en el primero y en los demas no {v}')
    bien(all(x[0] > 25 for x in v.values()), f'{k}: el triangulo esta siempre')
    bien(t.count('categoria 0 abierta') == 2 and v['dos-titulos'][1] == v['uno'][1], f'{k}: recogido no se abre nada a ciegas, y el triangulo saca los mismos encabezados')
    bien(v['dos-abierta'][2] > 100 and v['uno-otra'] == v['uno'] and v['dos-otra'] == v['dos-abierta'], f'{k}: cada escritorio se acuerda de lo suyo')
    bien(v['tres-carpeta'][1] == v['uno'][1], f'{k}: al crear una carpeta en un escritorio recogido, se ve')
C = sys.argv[2:] or ['x220', 'grandes', 'arriba']
with concurrent.futures.ThreadPoolExecutor(3) as ej: [f.result() for f in [ej.submit(caso, k, i) for i, k in enumerate(C)]]
fin('escritorios recogidos')
