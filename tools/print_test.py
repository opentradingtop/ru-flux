#!/usr/bin/env python3
"""Prueba la impresion: impresoras IPP (PDF y PWG) y de red 9100 (PCL y PostScript) contra tools/fake_printer.py,
el dialogo Imprimir del Editor (imprimir y guardar como PDF) y un PDF con codigos de barras desde el Lector PDF hasta
la impresora Samsung (QPDL) a 600 y a 1200 x 600 ppp."""
import os, re, subprocess, sys
out, q = sys.argv[1:3]; part = sys.argv[3] if len(sys.argv) > 3 else 'all'
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2
def fam_y(f): return MY + 42 + 28 * f + 14
def app_y(f, i, n): r = MH - 6 - n * 28; y0 = max(2, r) if r < 42 else min(42 + f * 28, r); return MY + y0 + 28 * i + 14
def menu(f, i, n): return ['click:50,782', 'sleep:0.6', f'move:100,{fam_y(f)}', 'sleep:0.5', f'move:350,{app_y(f, i, n)}', 'sleep:0.3', f'click:350,{app_y(f, i, n)}', 'sleep:2']
s = ['wait:escritorio listo', 'wait:vfs: /sys', 'wait:red: IP', 'sleep:1']
OX, OY = 88, 76
if part in ('all', 'prn'):
    s += menu(6, 1, 9)
    def add(h, extra=()): return [f'click:{OX+168},{OY+20}', 'sleep:0.6', f'type:{h}\\n', 'sleep:1.5', *extra, 'wait:impresora anadida', 'sleep:0.5']
    test = [f'click:{OX+452},{OY+20}', 'sleep:0.5']
    s += add('10.0.2.2:8631') + test + ['wait:(pdf,', 'sleep:0.5', 'shot:pr-1']
    s += add('10.0.2.2:8632') + test + ['wait:(pwg,', 'sleep:0.5']
    s += add('10.0.2.2', ['shot:pr-menu', f'click:{OX+180},{OY+40+15}']) + test + ['wait:(pcl,', 'sleep:0.5']
    s += add('10.0.2.2', [f'click:{OX+180},{OY+40+41}']) + test + ['wait:(ps,', 'sleep:0.5', 'shot:pr-2']
    lang = f'click:{OX+380+150},{OY+80+13}'  # boton Lenguaje: PostScript -> PCL -> Texto -> Samsung SPL2
    s += [lang, 'sleep:0.4', lang, 'sleep:0.4', lang, 'sleep:0.6', 'shot:pr-qpdl'] + test + ['wait:(qpdl,', 'sleep:1', 'key:alt-f4', 'sleep:0.6']
if part in ('all', 'dlg'):
    s += menu(1, 4, 8) + ['type:Hola, impresora. Texto con acentos: canción, niño, pingüino y 25 €.\\n', 'type:Segunda línea del documento de prueba.\\n', 'key:ctrl-p', 'wait:dialogo imprimir abierto', 'sleep:1.5', 'shot:dlg-1']
    DX, DY = 260, 150
    s += [f'click:{DX+760-65},{DY+500-25}', 'wait:imprimir ', 'sleep:1', 'key:ctrl-p', 'wait:dialogo imprimir abierto', 'sleep:1', f'click:{DX+400},{DY+32+13}', 'sleep:0.8', 'shot:dlg-2', f'click:{DX+760-65},{DY+500-25}', 'sleep:0.8', 'key:ret', 'wait:pdf guardado', 'sleep:0.5', 'shot:dlg-3']
if part in ('all', 'pdf'):
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
    imgfs.put(re.search(r'file=([^,]*stick\.img)', q).group(1), {'DOCS/factura.pdf': open('tools/pruebas/pdf/factura.pdf', 'rb').read()}); DX, DY = 260, 150
    s += menu(6, 2, 9) + ['sleep:1', 'click:400,300', 'type:pdf /sys/DOCS/factura.pdf\\n', 'wait:pdf abierto', 'sleep:2']
    for k in range(2): s += ['key:ctrl-p', f'waitcount:dialogo imprimir abierto|{k + (3 if part == "all" else 1)}', 'sleep:2'] + [f'click:{DX+400},{DY+32+26*4+13}', 'sleep:1.5'] + ([f'click:{DX+625},{DY+378}', 'sleep:0.6'] if k else []) + [f'shot:pdf-{k}', f'click:{DX+760-65},{DY+500-25}', f'waitcount:(qpdl,|{k + (2 if part == "all" else 1)}', 'sleep:1']
sys.exit(subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--out', out, '--timeout', '240', '--port', '4690', '--qemu', q] + s))
