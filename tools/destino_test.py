#!/usr/bin/env python3
"""Dialogo Imprimir con una impresora instalada y predeterminada: siempre se puede guardar como PDF (boton directo,
fila de la lista y teclado) y volver a la impresora. Uso: destino_test.py DIR IMAGEN   (la imagen se modifica)."""
import os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out, img = sys.argv[1:3]; os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); shutil.copyfile('build/zunzun.img', img)
imgfs.put(img, {'ZUNZUN/IMPRESORAS.TXT': 'Samsung ML-1640|usb://04e8:3292|qpdl|0|0|1|600|MFG:Samsung;CMD:GDI,FWV;MDL:ML-1640 Series;\n'})
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; f, i, n = 1, 4, 8; DX, DY = 260, 150
r = MH - 6 - n * 28; y0 = max(2, r) if r < 42 else min(42 + f * 28, r); ay = MY + y0 + 28 * i + 14; fy = MY + 42 + 28 * f + 14
def abre(k): return ['key:ctrl-p', f'waitcount:dialogo imprimir abierto|{k}', 'sleep:1']
def guarda(nom, k): return ['sleep:1', 'key:ctrl-a', f'type:/sys/DOCS/{nom}.pdf\\n', f'waitcount:pdf guardado|{k}', 'sleep:0.8']
s = ['wait:escritorio listo', 'wait:vfs: /sys', 'sleep:2', 'click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:2', 'type:Prueba de destino\\n']
s += abre(1) + ['shot:1-impresora', f'click:{DX + 760 - 324},{DY + 475}'] + guarda('boton', 1)                                     # boton directo
s += abre(2) + [f'click:{DX + 400},{DY + 45}', 'sleep:0.8', 'shot:2-fila', f'click:{DX + 695},{DY + 475}'] + guarda('fila', 2)       # fila de la lista
s += abre(3) + ['key:up', 'sleep:0.8', 'shot:3-teclado', 'key:down', 'sleep:0.6', 'key:up', 'sleep:0.6', 'key:ret'] + guarda('teclado', 3)   # teclado
s += ['key:alt-f4', 'sleep:2']
q = f'-device usb-ehci,id=e -device usb-kbd,bus=e.0 -device usb-tablet,bus=e.0 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0'
subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--out', out, '--timeout', '120', '--port', '4702', '--qemu', q] + s, stdout=subprocess.DEVNULL)
t = open(os.path.join(out, 'serial-bios.log'), errors='replace').read(); mal = 0
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que); mal += not ok
for nom in ('boton', 'fila', 'teclado'):
    d = imgfs.get(img, f'DOCS/{nom}.pdf'); mira(f'PDF guardado con {nom}', bool(d) and d[:5] == b'%PDF-' and f'pdf guardado /sys/DOCS/{nom}.pdf' in t)
mira('el teclado vuelve a la impresora', [x.strip() for x in re.findall(r'destino de impresion: (.*)', t)][-3:] == ['pdf', 'Samsung ML-1640', 'pdf'])
sys.exit(mal > 0)
