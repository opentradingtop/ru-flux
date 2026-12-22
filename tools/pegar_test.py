#!/usr/bin/env python3
"""Copiar y pegar en el Terminal (teclas, menu, boton central y desde Firefox), y las teclas de volumen. En QEMU.
  tools/pegar_test.py CARPETA     (la parte de Firefox necesita build/polen/FIREFOX.ZPK; si falta se salta)"""
import os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); fallo = 0; F = 'build/polen/FIREFOX.ZPK'
def ok(t, c, e=''):
    global fallo
    if c: print('ok pegar: ' + t)
    else: fallo = 1; print('FALLO: ' + t + (' ' + repr(e) if e != '' else ''))
src = open('tools/abrir_test.py').read(); ns = {'os': os, 'sys': sys, 'subprocess': subprocess, 'imgfs': imgfs, 'out': out, 'F': F, 'APP': ''}
exec(src[src.index("D = 'DOCS/"):src.index('def otro():')] + src[src.index('def vm('):src.index("if __name__ == '__main__'")], ns); vm, INI, TERM, disco = ns['vm'], ns['INI'], ns['TERM'], ns['disco']
sf = ns['FAM'][-1]; quita = 'renueva' in sf and not sf.remove('renueva'); SINFF = ns['M']('term') + ['sleep:1.5', 'click:400,300', 'sleep:0.3']; quita and sf.append('renueva')   # sin Firefox, el menu Sistema tiene un programa menos
def lee(img, n):
    try: return imgfs.get(img, n).decode()
    except Exception as e: return 'no esta: %r' % e
# ---- sin Firefox
LARGO = ' '.join('palabra%d' % i for i in range(1, 31))
img = out + '/a.img'; shutil.copy('build/zunzun.img', img); imgfs.put(img, {'ZUNZUN/AJUSTES.TXT': b'terminal_logo=0\n'})   # sin el logo, que mueve las filas
rc, log = vm('r1', img, INI + ['key:volumedown', 'sleep:.3', 'key:volumedown', 'sleep:.3', 'shot:vol', 'key:audiomute', 'sleep:.4', 'shot:mudo', 'key:audiomute', 'sleep:.3', 'key:volumeup', 'sleep:2.5'] + SINFF + [
    'type:echo uno > /sys/P1.TXT', 'key:ctrl-a', 'key:ctrl-insert', 'key:ret', 'sleep:.5', 'type:rm /sys/P1.TXT\n', 'sleep:.3', 'key:shift-insert', 'sleep:.3', 'key:ret', 'sleep:.5',      # Ctrl+Ins y Mayus+Ins
    'type:echo dos > /sys/P2.TXT\n', 'sleep:.4', 'rclick:300,150', 'sleep:.6', 'click:350,190', 'sleep:.4', 'type:rm /sys/P2.TXT\n', 'sleep:.3', 'shot:copialinea', 'rclick:500,300', 'sleep:.6', 'click:540,312', 'sleep:.4', 'key:ret', 'sleep:.5',   # Copiar la linea pulsada y Pegar, con el menu
    'type:echo tres > /sys/P3.TXT', 'key:ctrl-a', 'key:ctrl-c', 'key:ret', 'sleep:.4', 'type:rm /sys/P3.TXT\n', 'sleep:.3', 'mclick:500,350', 'sleep:.4', 'key:ret', 'sleep:.4',      # boton central
    'rclick:300,480', 'sleep:.6', 'click:350,520', 'sleep:.4', 'key:ctrl-v', 'sleep:.3', 'type:x\n', 'sleep:.3',    # copiar una linea vacia no borra lo copiado
    'type:limpiar\n', 'sleep:.3', f'type:echo {LARGO} > /sys/P4.TXT', 'sleep:.5', 'shot:larga', 'key:home', 'sleep:.3', 'shot:larga2', 'key:ret', 'sleep:.5', 'type:rm /sys/P4.TXT\n', 'sleep:.3', 'rclick:300,118', 'sleep:.6', 'click:350,158', 'sleep:.4', 'key:ctrl-v', 'sleep:.4', 'shot:larga3', 'key:ret', 'sleep:.5',   # una orden de varias filas: se ve entera, se copia entera y se pega entera
    'type:MEM\n', 'sleep:.6', 'shot:fin', 'type:apagar\n', 'exit:30'], timeout='120')
ok('teclas de volumen: bajar, silencio y subir', re.findall(r'\[prueba\] volumen (\d+), silencio (\d)', log) == [('80', '0'), ('75', '0'), ('75', '1'), ('75', '0'), ('80', '0')], re.findall(r'\[prueba\] volumen (\d+), silencio (\d)', log))
for n, t, v in ((1, 'Ctrl+Insert y Mayus+Insert', 'uno'), (2, 'menu: Copiar la linea pulsada y Pegar', 'dos'), (3, 'boton central', 'tres')): ok('Terminal, ' + t, lee(img, f'P{n}.TXT').strip() == v, lee(img, f'P{n}.TXT'))
ok('Terminal: una orden de varias filas se copia y se pega entera', lee(img, 'P4.TXT').strip() == LARGO, lee(img, 'P4.TXT')); ok('Terminal: copiar una linea vacia no borra lo copiado', lee(img, 'P3.TXTx').strip() == 'tres', lee(img, 'P3.TXTx')); ok('Terminal: orden en mayusculas', 'mem libre' in log)
if rc: ok('vm=%d' % rc, 0, log[-1500:])
# ---- de Firefox al Terminal
if not os.path.exists(F): print('se salta la parte de Firefox: falta ' + F); sys.exit(fallo)
PAG = '''<!doctype html><html lang="es"><meta charset="utf-8"><title>Copia</title><body style="margin:0;font:20px sans-serif"><button id=b style="position:fixed;left:0;top:300px;width:100%%;height:300px" onclick="navigator.clipboard.writeText('echo boton > /sys/F2.TXT').then(()=>document.title='Copiado con boton')">Copiar</button><code>%s</code>'''
LIN = 'echo hola —mundo “largo” ' + 'abcdefghij ' * 12 + '> /sys/F1.TXT'
img = disco('firefox', {'DOCS/Web apps/copia.html': PAG % LIN})
rc, log = vm('r2', img, INI + TERM + ['type:polen /sys/DOCS/Web apps/copia.html\n', 'wait:guardia pregunta: zpk.firefox', 'wait:js: abierta Copia', 'sleep:3', 'click:590,470', 'sleep:6', 'click:900,250', 'sleep:1', 'key:ctrl-a', 'sleep:.5', 'key:ctrl-c', 'sleep:1.5', 'shot:copiado', 'click:200,782', 'sleep:2', 'key:ctrl-v', 'sleep:1', 'shot:pegado', 'key:ret', 'sleep:1',
    'click:365,782', 'sleep:2', 'click:600,500', 'sleep:2', 'shot:boton', 'click:200,782', 'sleep:2', 'key:ctrl-v', 'sleep:1', 'shot:pegado2', 'key:ret', 'sleep:1'], timeout='240')
ok('de Firefox al Terminal: seleccionar y Ctrl+C', lee(img, 'F1.TXT').split() == LIN.replace('—', '--').replace('“', '').replace('”', '').split()[1:-2], lee(img, 'F1.TXT')); ok('de Firefox al Terminal: boton de copiar de una pagina', lee(img, 'F2.TXT').strip() == 'boton', lee(img, 'F2.TXT'))
if rc: ok('vm=%d' % rc, 0, log[-1500:])
for x in ('PANICO', 'fallo de pagina', 'excepcion'): x in log and ok(x, 0)
sys.exit(fallo)
