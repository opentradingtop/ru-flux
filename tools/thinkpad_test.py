#!/usr/bin/env python3
"""Teclas de programas del ThinkPad E560 (calculadora, navegador, equipo y correo) por el teclado PS/2: abren lo suyo, y con la pantalla
bloqueada no abren nada. Las que avisa el controlador del equipo (brillo, microfono...) no se pueden probar aqui: QEMU no lo tiene; lo que
se puede, en rust/entrada/thinkpad.rs. Uso: thinkpad_test.py DIR"""
import os, re, subprocess, sys
out = sys.argv[1]; IMG = os.environ.get('IMG', 'build/zunzun.img'); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
s = ['wait:escritorio listo', 'sleep:2']
for q, c, b in (('calculator', 'bf', 'calc'), ('computer', 'be', 'files'), ('ac_home', 'c0', 'browser'), ('mail', 'c1', 'correo')):
    s += [f'key:{q}', f'wait:tecla del equipo {c}', f'wait:bin/{b}', 'sleep:1.5', f'shot:{b}', 'key:alt-f4', f'wait:({b}) termino', 'sleep:0.6']
s += ['key:meta_l-l', 'wait:atajo 102', 'sleep:1.5', 'key:calculator', 'key:computer', 'sleep:2', 'shot:bloqueado']
r = subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--abs', '--out', out, '--timeout', '60', '--port', '4747', '--img', IMG, '--qemu', '-smp 2 -usb -device usb-tablet -audiodev none,id=au -device intel-hda -device hda-duplex,audiodev=au'] + s, stdout=subprocess.DEVNULL)
t = open(os.path.join(out, 'serial-bios.log'), errors='replace').read(); mal = 0
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que); mal += not ok
mira('el guion llega al final', r == 0)
for b in ('calc', 'files', 'browser', 'correo'): mira(f'se abre {b}, una vez', len(re.findall(rf'proceso \d+: /rd/bin/{b}\b', t)) == 1)
mira('bloqueado, las teclas no llegan', 'tecla del equipo' not in t[t.find('atajo 102'):] and 'atajo 102' in t)
mira('sin fallos', not re.search('PANICO|fallo de pagina|excepcion', t))
sys.exit(mal > 0)
