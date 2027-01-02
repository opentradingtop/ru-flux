#!/usr/bin/env python3
"""El lector de huella VFS5011 (rust/nucleo/usb/huella.rs, rust/programas/huella.rs) con uno de mentira, que contesta como el de verdad y deja
pasar un dedo inventado (rust/huella/mentira.rs): se prepara, salen varias lecturas, se guarda una y es la que se ve; se abre desde
Configuracion; y sin lector, sin archivo bueno o con el invitado, no. Lo que no se prueba aqui son los canales USB de verdad.
Uso: huella_test.py DIR [lee config nada roto]   (IMG, PUERTO)"""
import os, re, shutil, subprocess, sys
out = os.path.abspath(sys.argv[1]); IMG = os.path.abspath(os.environ.get('IMG', 'build/zunzun.img')); P = int(os.environ.get('PUERTO', '4700')); AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI); import imgfs
os.makedirs(out, exist_ok=True); os.chdir(os.path.join(AQUI, '..')); mal = 0
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que, flush=True); mal += not ok
T = [39, 40, 578, 2354, 2221, 2770, 2855, 2503, 2516, 2742, 2612, 2625, 2666, 57, 2561, 3794, 2565, 117, 2903, 578, 3794, 2565, 117, 2903]
datos = b'RUHUELLA' + bytes([1, 24]) + b''.join(bytes([k if k < 19 else k + 13, 0]) + n.to_bytes(2, 'little') + bytes((i * 7 + k) & 255 for i in range(n)) for k, n in enumerate(T))
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; y0 = min(42 + 6 * 28, MH - 6 - 9 * 28); fy = MY + 42 + 28 * 6 + 14; ay = MY + y0 + 28 * 2 + 14
TERM = ['click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:2', 'click:400,300', 'sleep:0.3']
ROTO = 'PANICO|fallo de pagina|excepcion|ya estaban libres'
def vm(nombre, k, mas, *pasos):
    d = os.path.join(out, nombre); os.makedirs(d, exist_ok=True); i = os.path.join(d, 'usar.img'); shutil.copy(IMG, i)
    if mas: imgfs.put(i, mas)
    r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--abs', '--img', i, '--out', d, '--timeout', '60', '--port', str(P + k), '--qemu=-smp 2 -usb -device usb-tablet', 'wait:escritorio listo', 'wait:vfs: /sys', 'sleep:1.5', *TERM, *pasos], capture_output=True, text=True)
    t = open(os.path.join(d, 'serial-bios.log'), errors='replace').read()
    for l in re.findall(r'.*huella.*', t): print('   ', l[:170])
    mira(f'{nombre}: el guion llega al final, sin fallos', r.returncode == 0 and not re.search(ROTO, t))
    if r.returncode: print(r.stdout[-600:], r.stderr[-300:])
    return t, i
def lee():
    t, i = vm('lee', 0, {'ZUNZUN/HUELLA-SIMULADA.BIN': datos}, 'type:huella\n', 'wait:huella abierto', 'waitcount:imagen de|2', 'sleep:0.3', 'shot:dedo', r'clicklog:huella abierto: guardar en (\d+),(\d+)', 'wait:lectura guardada', 'sleep:0.4', 'shot:guardada',
        r'clicklog:empezar en (\d+),(\d+)', 'waitcount:huella: preparado|2', 'waitcount:imagen de|4', 'key:esc', 'wait:(huella) termino', 'sleep:1')
    im = [tuple(map(int, x)) for x in re.findall(r'\[prueba\] huella: (\d+) lineas, imagen de (\d+) filas, parecido (\d+), paso \d+, opuestas', t)]
    mira(f'salen las lecturas: {im[:4]}', len(im) >= 4 and all(n >= 160 and 270 <= a <= 320 and p > 800 for n, a, p in im))
    n = [x for x in imgfs.ls(i, 'DOCS') if x.startswith('huella-')]; d = imgfs.get(i, 'DOCS/' + n[0]) if n else b''
    mira(f'guardada una, con sus lineas enteras ({n}, {len(d)} bytes)', len(n) == 1 and len(d) in [x[0] * 240 for x in im] and all(d[k:k + 2] == b'\x01\xfe' for k in range(0, len(d), 240)))
    mira('lo leido no sale en el registro', not re.search(r'huella.*([0-9a-f]{2}, ){20}', t))
def config():
    t, _ = vm('config', 1, {'ZUNZUN/HUELLA-SIMULADA.BIN': datos}, 'type:config cara\n', 'wait:bin/config', 'sleep:1.2', 'shot:config', 'click:416,430', 'wait:huella abierto', 'wait:imagen de', 'shot:desde')
    mira('se abre desde Configuracion y lee', 'imagen de' in t)
def nada():
    t, _ = vm('nada', 2, None, 'type:config cara\n', 'wait:bin/config', 'sleep:1', 'shot:config', 'key:alt-f4', 'sleep:0.5', 'type:huella\n', 'wait:huella abierto', 'sleep:1', 'shot:huella')
    mira('sin lector no se pone a leer', 'imagen de' not in t and 'huella: preparado' not in t)
def roto():
    t, _ = vm('roto', 3, {'ZUNZUN/HUELLA-SIMULADA.BIN': datos[:-5]}, 'type:huella\n', 'wait:huella abierto', 'sleep:2', 'shot:huella')
    mira('con el archivo cortado no se le manda nada', 'huella: preparado' not in t and 'no se prepara' not in t and 'imagen de' not in t)
que = sys.argv[2:] or ['lee', 'config', 'nada', 'roto']
if len(que) == 1: globals()[que[0]](); sys.exit(mal > 0)
# cada una en su maquina, a la vez
q = [subprocess.Popen([sys.executable, '-I', os.path.join(AQUI, 'huella_test.py'), out, x], stdout=subprocess.PIPE, text=True, env={**os.environ, 'IMG': IMG}) for x in que]
for p in q: print(p.communicate()[0], end='')
sys.exit(any(p.returncode for p in q))
