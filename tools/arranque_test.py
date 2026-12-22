#!/usr/bin/env python3
"""Prueba del cargador BIOS con errores de lectura en la memoria USB (blkdebug de QEMU): con cuatro errores sueltos, dos de ellos
seguidos en el mismo sector, arranca; si un sector no se puede leer nunca, no arranca y lo dice en pantalla.
Uso: arranque_test.py DIR_SALIDA"""
import os, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
out = sys.argv[1]; os.makedirs(out, exist_ok=True); img = os.path.join(out, 'usb.img'); shutil.copy('build/zunzun.img', img); P = int(os.environ.get('PUERTO', '4730'))
d = open(img, 'rb').read(); i = d.find(b'ZRD1')
while i % 512: i = d.find(b'ZRD1', i + 1)
Z = i // 512; del d
def caso(n, sectores, siempre, puerto):
    c = os.path.join(out, n + '.cfg'); o = os.path.join(out, n); os.makedirs(o, exist_ok=True)
    open(c, 'w').write(''.join(f'[inject-error]\nevent = "read_aio"\nsector = "{Z + s}"\nerrno = "5"\nonce = "{"off" if siempre else "on"}"\n\n' for s in sectores))
    q = f'-device usb-ehci,id=x -device usb-kbd,bus=x.0 -device usb-tablet,bus=x.0 -drive if=none,id=st,format=raw,file=blkdebug:{c}:{img},snapshot=on -device usb-storage,bus=x.0,drive=st,bootindex=0'
    subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--abs', '--no-disk', '--no-login', '--out', o, '--timeout', '30', '--port', str(puerto), '--qemu', q, 'sleep:25', 'shot:pantalla', 'wait:escritorio listo', 'wait:vfs: /sys'], capture_output=True)
    t = open(os.path.join(o, 'serial-bios.log'), errors='replace').read(); return 'escritorio listo' in t and 'vfs: /sys' in t
with ThreadPoolExecutor(2) as p: a, b = p.map(lambda x: caso(*x), [('sueltos', (1000, 1000, 9000, 30000), False, P), ('roto', (1000,), True, P + 10)])
print('ok' if a else 'FALLO:', 'arranca aunque la memoria falle alguna lectura'); print('ok' if not b else 'FALLO:', 'con un sector ilegible no arranca a medias'); os.remove(img); sys.exit(0 if a and not b else 1)
