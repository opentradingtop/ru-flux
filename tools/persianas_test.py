#!/usr/bin/env python3
"""Las columnas de programas del escritorio (persianas): que en cualquier pantalla, tamano de iconos e idioma queden enteras dentro, cerradas
y abiertas. Uso: persianas_test.py CARPETA [CASO...]   (por defecto todos, de cuatro en cuatro)   PUERTO=4900 (usa uno por caso)"""
import concurrent.futures, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4900'))
TEMA = 'ZTEMA1\nf766e\n3b4252\n111827\nffffff\nc8cdd6\nc0392b\nb3b3c\n134e4a\n1f2937\n111827\nf766e\ncfe3e2\nf3f4f6\ne5e7eb\nc4c9d2\n1f2937\n6b7280\nffffff\n1\n1\n0\n0\n%d\n1\n1\n0\n'
CASOS = {'x220': (1024, 768, 0, 0), 'edge-grandes': (1024, 768, 2, 1), 'normales': (1024, 768, 1, 0), 'baja': (1024, 600, 2, 0), 'chica': (800, 480, 0, 1), 'ancha': (1280, 800, 0, 0)}   # ancho, alto, iconos (0 lista, 1 normales, 2 grandes), idioma
N = [len(f) for f in FAM] + [3]   # y la carpeta Escritorio, con tres cosas
def plan(W, H, sc, abiertas):   # lo mismo que layout() de desktop.c: el ancho y donde empieza cada encabezado
    IH = 22 if sc == 0 else 68 if sc == 2 else 50; rows = max(1, (H - 32 - 38) // IH); IW = 136 if sc == 0 else 108
    def pon(cw, res):
        col, x = -1, []
        for f, n in enumerate(N): col += 1; x.append(12 + col * cw); col += (n - 1) // rows if res or f in abiertas else 0
        return x, col + 1
    x, n = pon(IW, 1)
    if 12 + n * IW <= W: return IW, x, 1
    n = pon(IW, 0)[1]; cw = max(48, min(IW, (W - 12) // n)); return cw, pon(cw, 0)[0], cw >= (96 if sc == 0 else 76)
def caso(k, i):
    W, H, sc, idi = CASOS[k]; img = disco(out, k, {'ZUNZUN/TEMA.TXT': (TEMA % sc).encode(), 'ESCRITORIO/Notas de clase.txt': b'x', 'ESCRITORIO/Fotos/a.txt': b'x', 'ESCRITORIO/Uno.txt': b'x'}, f'idioma={idi}\nterminal_logo=0\n')
    ab, pasos, espera = {len(FAM)}, [], []
    for f in [6, 0, 3, 5, 1, 2, 4]:   # se abren todas, de una en una; si ya no caben, el escritorio cierra otras
        x = plan(W, H, sc, ab)[1][f]; ab.add(f)
        for g in list(range(7)) + [7]:
            if plan(W, H, sc, ab)[2]: break
            if g != f: ab.discard(g)
        cw = plan(W, H, sc, ab)[0]; espera.append((f, cw)); pasos += [f'click:{x + 30},14', f'wait:escritorio categoria {f} abierta, columnas de {cw} ', 'sleep:0.4', f'shot:{len(espera)}-{f}']
    t = vm(out, k, img, INI + ['shot:0'] + pasos, P + i, timeout='25', mas=['--size', f'{W},{H}', '--vga', f'VGA,vgamem_mb=32,xres={W},yres={H}'])
    v = [tuple(map(int, x)) for x in re.findall(r'columnas de (\d+) hasta (\d+) de (\d+)', t)]; bien(len(v) == 7 and all(b <= c == W for _, b, c in v), f'{k}: todo dentro de la pantalla {v}')
C = sys.argv[2:] or list(CASOS)
with concurrent.futures.ThreadPoolExecutor(4) as ej: [f.result() for f in [ej.submit(caso, k, i) for i, k in enumerate(C)]]
fin('persianas')
