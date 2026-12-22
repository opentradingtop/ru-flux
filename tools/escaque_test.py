#!/usr/bin/env python3
"""ESCAQUE en QEMU: una partida con el raton (pulsando y arrastrando), el entrenador, la pista, deshacer, volver a abrirla donde estaba, y lecciones del tutorial (mal y bien).  tools/escaque_test.py CARPETA   [partida tutorial edge netbook]   (PUERTO=4308, MODO=uefi)"""
import concurrent.futures, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4308')); TX, TY, L = 154, 88, 71   # donde cae el tablero en 1280x800 (lo dice el programa al abrirse)
AJ = 'zona=Europe/Madrid\nterminal_logo=0\n'; NO = 'type:# \n'
def abre_e(arg='', alto=800): return INI + M('term', alto) + ['sleep:1.5', 'click:400,300', 'sleep:0.3'] + [f'type:escaque{arg}\n', 'wait:escaque: abierto', 'sleep:0.6']
def lee_e(img): b = imgfs.get(img, 'ZUNZUN/ESCAQUE.TXT'); return dict(l.split('=', 1) for l in b.decode().splitlines()) if b else {}
def sitio(c, reves=False):
    s = (8 - int(c[1])) * 8 + 'abcdefgh'.index(c[0]); s = 63 - s if reves else s; return TX + (s & 7) * L + L // 2, TY + (s >> 3) * L + L // 2
def pulsa(j, reves=False):
    (a, b), (c, d) = sitio(j[:2], reves), sitio(j[2:4], reves); return [f'click:{a},{b}', 'sleep:0.2', f'click:{c},{d}']
def lleva(j, reves=False):
    (a, b), (c, d) = sitio(j[:2], reves), sitio(j[2:4], reves); return [f'drag:{a},{b},{c},{d}']
def partida():
    """de blancas contra el nivel 1: cuatro jugadas que valen conteste lo que conteste, pista, deshacer, y cerrar y volver a abrir"""
    img = disco(out, 'partida', {'ZUNZUN/ESCAQUE.TXT': b'idioma=0\nnivel=0\nentrenador=1\nriesgos=1\nsonido=1\nleccion=pin\nhechas=center nada\nblancas=1\njugadas=\n'}, AJ)
    s = abre_e() + pulsa('e2e4') + ['waitcount:escaque: motor|1', 'sleep:0.5'] + lleva('g1f3') + ['waitcount:escaque: motor|2', 'sleep:0.5'] + lleva('f1e2') + ['waitcount:escaque: motor|3', 'sleep:0.5', 'shot:1-tres'] + pulsa('e1g1') + ['waitcount:escaque: motor|4', 'sleep:0.4', 'shot:2-enroque']
    s += ['click:%d,%d' % sitio('d2'), 'sleep:0.3', 'shot:3-destinos', 'click:%d,%d' % sitio('d2'), 'sleep:0.2', 'click:815,272', 'wait:escaque: pista', 'sleep:0.4', 'shot:4-pista', 'key:ctrl-z', 'wait:escaque: deshecho, quedan 6', 'sleep:0.3', 'key:esc', 'wait:(escaque) termino', 'sleep:0.4']
    s += ['type:escaque\n', 'waitcount:escaque: abierto|2', 'sleep:0.8', 'shot:5-sigue', 'click:1060,117', 'wait:nueva partida, negras', 'waitcount:escaque: motor|5', 'sleep:0.6', 'shot:6-negras', 'click:942,155', 'sleep:0.5', 'shot:7-niveles', 'key:esc', 'sleep:0.3', 'key:esc', 'sleep:0.5', 'type:apagar\n', 'exit:30']
    t = vm(out, 'partida', img, s, P); j = re.findall(r'escaque: jugada (\S+ \S+) (\w+)', t)
    bien([x[0] for x in j] == ['1. e4', '2. Nf3', '3. Be2', '4. O-O'], f'el entrenador valora las cuatro jugadas: {j}'); bien('abierto, tablero en 154,88 de 71, 0 jugadas' in t, 'el tablero, donde se espera')
    n = [int(x) for x in re.findall(r'escaque: motor .* en (\d+) ms', t)]; bien(len(n) == 5 and min(n) >= 380 and max(n) < 6000, f'el motor contesta sin hacerse esperar ni parecer un relampago: {n} ms'); bien(re.search(r'termino: 0[\s\S]*escaque: abierto, .*, 6 jugadas', t), 'al volver a abrirlo, la partida sigue donde estaba')
    d = lee_e(img); bien(d.get('blancas') == '0' and len(d.get('jugadas', '').split()) == 1 and d.get('nivel') == '0' and d.get('leccion') == 'pin' and d.get('hechas') == 'center', f'queda guardado: {d}')
def tutorial():
    """la primera leccion: mal y luego bien; el enroque por la solucion; y una de las que se ven paso a paso"""
    img = disco(out, 'tutorial', {}, AJ); s = abre_e(' tutorial') + pulsa('a2a4') + ['wait:leccion center: a2a4 no es', 'sleep:0.4', 'shot:1-no', 'sleep:1.8'] + ['click:815,607', 'sleep:0.2', 'click:815,607', 'sleep:0.3', 'shot:2-pistas'] + lleva('g1f3') + ['wait:leccion center hecha', 'sleep:0.5', 'shot:3-bien']
    s += ['click:1111,117', 'wait:leccion 2 castle', 'sleep:0.4', 'shot:4-enroque', 'click:941,SOL', 'wait:leccion castle hecha', 'sleep:0.4', 'click:1111,117', 'wait:leccion 3 openfile', 'sleep:0.3'] + ['key:right', 'sleep:0.4'] * 5 + ['shot:5-paso', 'key:right', 'wait:leccion openfile hecha', 'sleep:0.3', 'click:942,117', 'sleep:0.5', 'shot:6-lista', 'key:esc', 'sleep:0.3', 'click:1082,50', 'sleep:0.4', 'shot:7-ingles', 'click:1123,50', 'sleep:0.4', 'shot:8-aleman', 'key:esc', 'sleep:0.4', 'type:apagar\n', 'exit:30']
    s = [x.replace('SOL', str(SOL)) for x in s]; t = vm(out, 'tutorial', img, s, P + 1); d = lee_e(img); bien(d.get('hechas') == 'center castle openfile' and d.get('idioma') == '2' and d.get('leccion') == 'openfile', f'las lecciones hechas quedan guardadas: {d}')
SOL = 607
def cabe(y, n, p):
    """la pantalla del Edge (1024x768) y una de 1024x600: que quepa todo"""
    img = disco(out, n, {}, AJ); t = vm(out, n, img, abre_e(alto=y) + ['shot:1', 'key:esc', 'sleep:0.4', 'type:escaque tutorial\n', 'waitcount:escaque: abierto|2', 'sleep:0.6', 'shot:2'], p, timeout='60', mas=['--vga', f'VGA,vgamem_mb=32,xres=1024,yres={y}', '--size', f'1024,{y}']); m = re.search(r'tablero en (\d+),(\d+) de (\d+)', t)
    bien(m and int(m[1]) + int(m[3]) * 8 < 700 and int(m[2]) + int(m[3]) * 8 < y - 60, f'{n}: el tablero cabe ({m and m[0]})')
T = {'partida': partida, 'tutorial': tutorial, 'edge': lambda: cabe(768, 'edge', P + 2), 'netbook': lambda: cabe(600, 'netbook', P + 3)}
if __name__ == '__main__':
    with concurrent.futures.ThreadPoolExecutor(4) as e: [f.result() for f in [e.submit(T[x]) for x in sys.argv[2:] or T]]
    fin('ESCAQUE')
