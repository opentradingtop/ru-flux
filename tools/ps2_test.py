#!/usr/bin/env python3
"""Prueba en el Mac como se reconoce el panel tactil (rust/nucleo/entrada.rs, tal cual) con un controlador PS/2 de mentira: solo, con el teclado hablando
en cualquier momento de las preguntas, mandando ya, pidiendo que se repita, y cuando hace falta reiniciarlo.   Uso: ps2_test.py [otro entrada.rs]"""
import os, re, shutil, subprocess, sys
RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); os.chdir(RAIZ); H = os.path.abspath('build/rs/h/ps2'); os.makedirs(H, exist_ok=True)
RC = [shutil.which('rustup') or '/opt/homebrew/bin/rustup', 'run', '1.100.0', 'rustc', '--edition', '2024', '-O', '-C', 'overflow-checks=on', '-A', 'warnings']
s = open(sys.argv[1] if len(sys.argv) > 1 else 'rust/nucleo/entrada.rs', encoding='utf8').read()
s = re.sub(r'#\[unsafe\(no_mangle\)\]', '', s) + '\npub fn arranca() { input_init() }\npub fn gestos() -> bool { PS2.coge().gestos }\npub fn pon_gestos(v: u64) { ps2_panel(1, v); }\n'
open(H + '/entrada.rs', 'w', encoding='utf8').write(s); shutil.copy('tools/pruebas/ps2/controlador.rs', H)
for c in ('comun', 'entrada', 'usb'): subprocess.check_call(RC + ['-L', H, '--crate-type', 'rlib', '--crate-name', 'ru_' + c, '-o', f'{H}/libru_{c}.rlib', f'rust/{c}/lib.rs'])
subprocess.check_call(RC + ['-L', H, '--extern', f'ru_entrada={H}/libru_entrada.rlib', '--extern', f'ru_usb={H}/libru_usb.rlib', '-o', H + '/controlador', H + '/controlador.rs'])
mal = []
def prueba(nombre, *a, quiere, dice=''):
    r = subprocess.run([H + '/controlador', *map(str, a)], capture_output=True, text=True); o = r.stdout + r.stderr[-600:]
    if not (o.startswith(quiere) and dice in o): mal.append(f'{nombre}: {o.strip()[:400]}')
    return o
B = '(2, 0, 0, 1)'
for n in ('synaptics', 'mandando', 'repite', 'atascado'): print(n, '->', prueba(n, n, quiere='GESTOS modo c5', dice=B).strip()[:150])
print('raton ->', prueba('raton', 'raton', quiere='RATON', dice='id 000264').strip()); print('alps ->', prueba('alps', 'alps', quiere='RATON', dice='E6 000064, E7 730328, EC 88b022').strip()); print('nada ->', prueba('nada', 'nada', quiere='RATON').strip())
o = prueba('alps7', 'alps7', quiere='GESTOS', dice='panel ALPS 7 en modo absoluto, registros 00 4f 04 00, 96000x52800 micras'); print('alps7 ->', o.strip())
def cifra(que, r): m = re.search(rf'^{que}: puntero \((-?\d+), (-?\d+)\) pagina (-?\d+) zoom (-?\d+) botones (.*)$', o, re.M); m and r(*map(int, m.groups()[:4]), m[5]) or mal.append(f'alps7, {que}: {m and m[0]}')
cifra('un dedo', lambda x, y, d, z, b: x > 150 and abs(y) < 9 and d == z == 0 and b == '[0]')
for q in ('dos dedos', 'puestos'): cifra(q, lambda x, y, d, z, b: x == y == z == 0 and 20000 < d < 25000)
cifra('tres dedos', lambda x, y, d, z, b: x == y == d == 0 and z >= 5); cifra('trackpoint', lambda x, y, d, z, b: (x, y) == (5, -3) and b == '[1, 0]')
if 'quitados: (0, true, 2) false' not in o or 'repuesto: 2' not in o: mal.append('alps7: quitar, poner o reponer los gestos')
print('alps7sordo ->', prueba('alps7 que no acepta ordenes', 'alps7sordo', quiere='RATON', dice='no acepta el modo absoluto').strip()[:330])
t = list(range(0, 120_000, 250)); n = len(mal)
from concurrent.futures import ThreadPoolExecutor
with ThreadPoolExecutor(6) as h: list(h.map(lambda x: (prueba(f'tecla a los {x} us', 'synaptics', x, quiere='GESTOS modo c5', dice=B), prueba(f'ALPS, tecla a los {x * 8} us', 'alps7', x * 8, quiere='GESTOS', dice='repuesto: 2')), t))
print(f'una tecla que se suelta en {len(t)} momentos distintos: falla en {len(mal) - n}')
print('\n'.join('FALLO ' + m for m in mal[:6])); print('ps2: bien' if not mal else f'ps2: {len(mal)} FALLOS'); sys.exit(bool(mal))
