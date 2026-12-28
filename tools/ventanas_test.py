#!/usr/bin/env python3
"""Los 4 escritorios y "Abrir en ventana nueva", en QEMU.
  tools/ventanas_test.py CARPETA [IMAGEN]     (la parte de Firefox, solo si esta build/polen/FIREFOX.ZPK)
  MODO=uefi para arrancar por UEFI en vez de por BIOS"""
import os, re, shutil, subprocess, sys
aqui = os.path.dirname(os.path.abspath(__file__)); out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); fallo = 0; MODO = os.environ.get('MODO', 'bios')
def ok(t, c, e=''):
    global fallo
    print(('ok ventanas: ' if c else 'FALLO: ') + t + ('' if c or not e else ' ' + str(e)))
    if not c: fallo = 1
def vm(nombre, img, pasos, mem='512', timeout='120'):
    d = os.path.join(out, nombre); Q = '-M q35 -device qemu-xhci,id=x -device usb-tablet,bus=x.0 -device usb-kbd,bus=x.0'
    r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', MODO, '--img', img, '--out', d, '--abs', '--mem', mem, '--timeout', timeout, '--port', os.environ.get('PUERTO', '4674'), '--qemu=' + Q] + pasos, capture_output=True, text=True)
    open(os.path.join(d, 'vm.txt'), 'w').write(r.stdout + r.stderr); l = open(os.path.join(d, f'serial-{MODO}.log'), errors='replace').read()
    for x in ('PANICO', 'fallo de pagina', 'excepcion'):
        if x in l: ok('sin errores del nucleo', 0, x)
    if r.returncode: ok('los pasos de ' + nombre, 0, (r.stdout + r.stderr)[-300:])
    return l
NF = [8, 8, 11, 8, 5, 6, 9]   # programas de cada familia del menu Inicio
def M(f, i, n, boton='click'):
    MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; F = (MH - 8) // 28; h = min(n, F) * 28; y0 = max(2, MH - 6 - h) if MH - 6 - h < 42 else min(42 + f * 28, MH - 6 - h); fy = MY + 42 + 28 * f + 14; ay = MY + y0 + 28 * (i % F) + 14; ax = 350 + 250 * (i // F)   # las que no caben de alto van en otra columna
    return ['click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:{ax},{ay}', 'sleep:0.3', f'{boton}:{ax},{ay}'], ay
def menu(x, y, n, i, sc=800):   # punto de la fila i de un menu de n filas abierto en (x, y)
    return f'click:{x + 30},{min(y, sc - n * 26 - 6) + 2 + i * 26 + 13}'
ESC = lambda n: f'click:{823 + (n - 1) * 34},782'   # miniaturas de la barra
def esc(l): return [tuple(map(int, m)) for m in re.findall(r'\[prueba\] escritorio (\d), ventanas en la barra: (\d+)', l)]
def en_orden(l, *t):
    i = 0
    for x in t:
        i = l.find(x, i)
        if i < 0: return False
        i += len(x)
    return True
img = os.path.join(out, 'v.img'); shutil.copy(sys.argv[2] if len(sys.argv) > 2 else 'build/zunzun.img', img)
s = ['wait:escritorio listo', 'sleep:2']; P = []
def paso(nombre, *q): s.extend(q); s.append('sleep:1')
# la barra manda: cada boton de ventana mide 170 desde x = 112
paso('', 'key:meta_l-e', 'sleep:1.5')                                   # Archivos en el 1
paso('', 'key:ctrl-alt-2'); paso('', 'key:ctrl-shift-esc', 'sleep:1.5')  # Monitor en el 2
paso('', 'key:ctrl-alt-left'); paso('', 'key:ctrl-alt-left')             # 1 y, dando la vuelta, 4
paso('', ESC(2)); paso('', 'move:857,782', 'wheel:-1'); paso('', 'wheel:1')   # miniatura, rueda abajo (3) y arriba (2)
paso('', 'key:ctrl-alt-shift-3')                                        # el Monitor, conmigo al 3
paso('', 'rclick:190,782', 'sleep:0.6', 'shot:menu', menu(112, 764 - 2 - 7 * 26 - 4, 7, 2))   # Llevar al escritorio 1 (Monitor: Minimizar, Maximizar, 1, 2, 4, En todos, Cerrar)
paso('', ESC(1)); paso('', 'shot:uno')
paso('', 'rclick:360,782', 'sleep:0.6', menu(282, 764 - 2 - 7 * 26 - 4, 7, 5))   # el Monitor, en todos
paso('', 'key:ctrl-alt-4'); paso('', 'shot:fija')
l = vm('escritorios', img, s); e = esc(l); quiero = [(1, 1), (2, 0), (2, 1), (1, 1), (4, 0), (2, 1), (3, 0), (2, 1), (3, 1), (3, 0), (1, 2), (4, 1)]
ok('4 escritorios: atajos, miniaturas, rueda, llevar ventanas y verlas en todos', e[-len(quiero):] == quiero, e)
# ventana nueva desde Archivos (unidad, carpeta y hueco), el navegador, Discos, el titulo y el menu Inicio
fx, fy = 88, 50; s = ['wait:escritorio listo', 'wait:vfs: /sys', 'sleep:2', 'key:meta_l-e', 'sleep:2', 'shot:archivos']
s += [f'rclick:{fx + 60},{fy + 172}', 'sleep:0.6', 'shot:unidad', menu(fx + 60, fy + 172, 3, 1), 'wait:ventana nueva: files /', 'sleep:1.5', 'key:alt-f4', 'sleep:1']
s += [f'rclick:{fx + 300},{fy + 122}', 'sleep:0.6', 'shot:carpeta', menu(fx + 300, fy + 122, 13, 1), 'waitcount:ventana nueva: files /|2', 'sleep:1.5', 'key:alt-f4', 'sleep:1']
s += [f'rclick:{fx + 500},{fy + 400}', 'sleep:0.6', 'shot:hueco', menu(fx + 500, fy + 400, 13, 1), 'waitcount:ventana nueva: files /|3', 'sleep:1.5', 'key:alt-f4', 'sleep:1', 'key:alt-f4', 'sleep:1']
m, _ = M(2, 0, NF[2]); s += m + ['sleep:2.5', 'shot:navegador', 'rclick:900,600', 'sleep:0.6', 'shot:pagina', menu(900, 600, 6, 5), 'wait:ventana nueva: browser', 'sleep:2', 'key:alt-f4', 'sleep:1', 'key:alt-f4', 'sleep:1']
m, _ = M(0, 2, NF[0]); s += m + ['sleep:1.5', 'shot:discos', 'rclick:150,120', 'sleep:0.6', 'shot:discos-menu', 'key:esc', 'sleep:0.5']
m, y = M(0, 2, NF[0], 'rclick'); s += m + ['sleep:0.6', 'shot:inicio', menu(350, y, 4, 1), 'wait:ventana nueva: discos', 'sleep:1.5', 'shot:dos-discos']
l = vm('nueva', img, s)
ok('Archivos: ventana nueva de una unidad, de una carpeta y de donde se esta', len(re.findall(r'ventana nueva: files /', l)) == 3, re.findall(r'ventana nueva: [^\n]*', l))
ok('navegador: ventana nueva con la misma pagina', re.search(r'ventana nueva: browser \S+', l)); ok('menu Inicio: ventana nueva de Discos', en_orden(l, 'ventana nueva: discos', 'ventanas en la barra: 2'))
F = 'build/polen/FIREFOX.ZPK'
if os.path.exists(F):   # Firefox abierto: otra ventana desde la barra y, en otro escritorio, desde el menu Inicio
    sys.path.insert(0, aqui); import imgfs
    f = os.path.join(out, 'f.img'); subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', 'build/INITRD.BIN', 'docs/LEEME.TXT', f, '--disk-bytes', str(700 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(f, 700 << 20)
    imgfs.put(f, {'PROGRAMAS/FIREFOX.ZPK': open(F, 'rb').read(), 'ZUNZUN/POLEN/.x': '', 'DOCS/Una.html': '<!doctype html><meta charset=utf-8><title>Una</title><body style="background:#fde68a"><h1>Una</h1>'})
    m, y = M(2, 11, 12, 'rclick'); t, _ = M(6, 2, 10)   # con Firefox instalado, Sistema tiene uno mas: Actualizar Firefox
    s = ['wait:escritorio listo', 'wait:vfs: /sys', 'sleep:1'] + t + ['sleep:1.5', 'type:polen /sys/DOCS/Una.html\\n', 'wait:guardia pregunta: zpk.firefox', 'wait:primera ventana', 'sleep:3', 'click:590,470', 'wait:js: abierta Una', 'sleep:4',
        'rclick:365,782', 'sleep:1', 'shot:f-menu', 'click:330,565', 'wait:js: ventana nueva', 'sleep:6', 'shot:f-dos', 'key:ctrl-alt-3', 'sleep:2'] + m + ['sleep:1', menu(600, y, 4, 1), 'waitcount:js: ventana nueva|2', 'sleep:6', 'shot:f-tres', 'key:ctrl-alt-1', 'sleep:3', 'shot:f-uno']
    l = vm('firefox', f, s, '3072', '240'); e = esc(l); ok('Firefox: ventana nueva desde la barra y, en otro escritorio, desde el menu Inicio', l.count('js: ventana nueva') == 2 and e[-3:] == [(3, 0), (3, 1), (1, 3)], e)
else: print('se salta Firefox: falta ' + F)
for x in ('v.img', 'f.img'):
    if os.path.exists(os.path.join(out, x)): os.remove(os.path.join(out, x))
sys.exit(fallo)
