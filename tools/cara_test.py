#!/usr/bin/env python3
"""Entrar con la cara, con la camara de mentira enseñando caras dibujadas (tools/pruebas/cara): se registra una, se entra con ella al bloquear
y al arrancar, y no entran otra persona, ni una foto suya, ni nadie. Quien llega algo cambiado (otro dibujo, que se le parece a medias) escribe el
PIN una vez y a la siguiente ya entra. Despues se borra. Hace falta el QEMU de tools/pruebas/camara.
   [QEMU=.../qemu-system-x86_64] [PUERTO=4894] cara_test.py CARPETA"""
import os, re, subprocess, sys, shutil
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.makedirs(out, exist_ok=True); mal = 0
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que, flush=True); mal += not ok
pinta, cam = os.path.join(out, 'pinta'), os.path.join(out, 'camara.yuy2'); RU = shutil.which('rustup') or '/opt/homebrew/opt/rustup/bin/rustup'
subprocess.run([RU, 'run', re.search(r'RU_RUST := (\S+)', open('rust.mk').read())[1], 'rustc', '--edition', '2024', '-O', '-o', pinta, 'tools/pruebas/cara/pinta.rs'], check=True)
for n, (quien, como, k) in {'ana': (3, 'viva', 120), 'cambiada': (21, 'viva', 120), 'berta': (16, 'viva', 120), 'foto': (3, 'foto', 60), 'nadie': (0, 'nadie', 2)}.items(): subprocess.run([pinta, str(quien), como, str(k), os.path.join(out, n + '.yuy2')], check=True)
img = os.path.join(out, 'cara.img'); shutil.copy('build/zunzun.img', img)
Q = f'-smp {os.environ.get("NUCLEOS", "2")} -device usb-ehci,id=x -device usb-camara,id=c1,bus=x.0,yuy2={cam}'
def ve(n): return f'sh:cp {out}/{n}.yuy2 {cam}'
def vm(nombre, *pasos):
    d = os.path.join(out, nombre)
    r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--img', img, '--no-login', '--out', d, '--mem', '1024', '--timeout', '90', '--port', os.environ.get('PUERTO', '4894'), '--qemu=' + Q, *pasos], capture_output=True, text=True)
    t = open(os.path.join(d, 'serial-bios.log'), errors='replace').read(); mira(f'{nombre}: todos los pasos, sin nada raro', 'FALLO' not in r.stdout and not re.search(r'PANICO|panic|excepcion|fallo de pagina', t))
    if 'FALLO' in r.stdout: print(r.stdout[-700:])
    for x in re.findall(r'(?:\[zz\] cara|sesion): .*', t): print('   ', x)
    return t
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; F = 6; y0 = min(42 + F * 28, MH - 6 - 9 * 28); fy = MY + 42 + 28 * F + 14; ay = MY + y0 + 28 * 2 + 14
TERM = ['click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:2', 'click:400,300', 'sleep:0.3']
BLOQUEA = ['click:50,782', 'sleep:0.6', 'click:170,446', 'sleep:0.8', 'click:215,476']
BOOT = ['wait:pantalla de inicio', 'wait:vfs: /sys', 'wait:camara video0', 'sleep:1']; CONFIG = ['type:config cara\\n', 'sleep:2']
def bloqueo(n, quien, *pasos): return [ve(quien), *BLOQUEA, f'waitcount:sesion: bloqueada|{n}', 'sleep:4', 'move:500,600', 'move:300,300', 'sleep:2', 'move:500,600', 'move:300,300', *pasos]   # dos veces: hasta 3 s despues de bloquear no se hace caso
shutil.copy(os.path.join(out, 'ana.yuy2'), cam)
t = vm('registrar', *BOOT, 'click:520,400', 'wait:crear pin', 'sleep:0.8', 'type:1234', 'sleep:0.5', 'type:1234', 'wait:pin guardado', 'sleep:1.5', *TERM, *CONFIG, 'shot:config-sin',
    'click:417,250', 'wait:registrar la cara', 'sleep:0.8', 'type:1234', 'sleep:2.5', 'shot:registrando', 'wait:cara: registrada', 'sleep:0.5', 'shot:registrada', 'key:ret', 'sleep:1', 'shot:config-con',
    'click:567,250', 'wait:probar la cara', 'sleep:5', 'shot:probar', 'key:esc', 'sleep:1', *BLOQUEA, 'wait:sesion: bloqueada', 'sleep:2', 'shot:quieta', 'sleep:2.5', 'move:300,300', 'sleep:0.7', 'shot:mirando', 'wait:sesion: con la cara', 'sleep:1', 'shot:dentro',
    *bloqueo(2, 'berta', 'sleep:3', 'shot:otra', 'wait:ya no se mira mas', 'sleep:0.5', 'shot:otra-no', 'type:1234', 'waitcount:sesion: escritorio|3', 'sleep:1'),
    *bloqueo(3, 'foto', 'sleep:3', 'shot:foto', 'wait:sin reconocer en', 'sleep:0.5', 'shot:foto-no', 'type:1234', 'waitcount:sesion: escritorio|4', 'sleep:1'),
    *bloqueo(4, 'ana', 'waitcount:sesion: con la cara|2', 'sleep:1'),
    *bloqueo(5, 'cambiada', 'waitcount:ya no se mira mas|2', 'type:1234', 'wait:la ficha de la cara aprende', 'waitcount:sesion: escritorio|6', 'sleep:1', 'shot:aprende'),
    *bloqueo(6, 'cambiada', 'waitcount:sesion: con la cara|3', 'sleep:1'))
mira('se registra', 'cara: registrada (0)' in t and re.search(r'cara guardada, \d+ bytes', t) is not None)
p = [(int(a), int(b)) for a, b in re.findall(r'prueba: parecido (\d+) de (\d+)', t)]; mira(f'al probarla se parece: {p}', bool(p) and sum(a >= b for a, b in p) * 10 >= len(p) * 7)
mira('entra quien se registro, y despues de los fallos tambien', t.count('sesion: con la cara') == 3); mira('de quien se parece a medias se aprende al escribir el PIN, y de otra persona no', t.count('la ficha de la cara aprende') == 1 and t.index('la ficha de la cara aprende') > t.index('sin reconocer en')); mira('otra persona no entra: acaba valiendo solo el PIN', 'ya no se mira mas' in t)
mira('una foto suya tampoco: no parpadea', 'sin reconocer en' in t)
t = vm('arrancar', *BOOT, 'wait:sesion: con la cara', 'wait:sesion: escritorio', 'sleep:2', *TERM, 'type:cat /sys/ZUNZUN/CARA.DAT\\n', 'sleep:1', 'shot:nadie-la-lee', *CONFIG, 'click:687,250', 'sleep:0.8', 'shot:borrar', 'key:ret', 'wait:cara borrada', 'sleep:1.5', 'shot:borrada',
    *BLOQUEA, 'wait:sesion: bloqueada', 'sleep:4', 'move:300,300', 'sleep:3', 'shot:sin-cara', 'type:1234', 'waitcount:sesion: escritorio|2')
mira('al arrancar entra sola', 'sesion: administrador (cara)' in t); mira('borrada, solo vale el PIN', 'cara borrada (0)' in t and t.count('con la cara') == 1)
d = open(img, 'rb').read(); mira('en la memoria no queda la ficha', imgfs.get(img, 'ZUNZUN/CARA.DAT') is None)
shutil.copy(os.path.join(out, 'nadie.yuy2'), cam)
for n in ('ana', 'cambiada', 'berta', 'foto', 'nadie', 'camara'): os.path.exists(f'{out}/{n}.yuy2') and os.remove(f'{out}/{n}.yuy2')
print('todo bien' if not mal else f'{mal} fallos'); sys.exit(mal > 0)
