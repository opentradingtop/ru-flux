#!/usr/bin/env python3
"""Un raton USB de los de informes de 4 bytes (el de QEMU, y muchos de verdad), con cada tipo de controlador: cada clic cuenta una vez,
tambien sin mover el raton, y el puntero llega adonde tiene que llegar. Uso: raton_test.py DIR [xhci ehci uhci ohci]"""
import os, shutil, subprocess, sys
out = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.makedirs(out, exist_ok=True)
MANDOS = {'xhci': 'qemu-xhci', 'ehci': 'usb-ehci', 'uhci': 'piix3-usb-uhci', 'ohci': 'pci-ohci'}; CLICS = 8; mal = 0
for nombre in sys.argv[2:] or MANDOS:
    o = os.path.join(out, nombre); os.makedirs(o, exist_ok=True); img = os.path.join(o, 's.img'); shutil.copy('build/zunzun.img', img)
    # en la cabecera de una categoria del escritorio: cada clic la abre o la cierra
    pasos = ['wait:vfs: /sys', 'wait:HID puntero', 'wait:sesion: pantalla de inicio', 'sleep:1', 'key:ret', 'wait:sesion: crear pin', 'sleep:0.6', 'key:tab', 'key:ret', 'wait:sesion: escritorio', 'sleep:2',
             'move:598,14', 'sleep:0.5'] + ['click:598,14', 'sleep:0.8'] * CLICS + ['shot:fin']   # se entra con el teclado: solo se prueba el raton
    subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--no-login', '--img', img, '--out', o, '--timeout', '60', '--port', os.environ.get('PUERTO', '4713'), '--qemu', f'-device {MANDOS[nombre]},id=x -device usb-mouse,bus=x.0'] + pasos,
                    stdout=open(os.path.join(o, 'pasos.txt'), 'w'))
    t = open(os.path.join(o, 'serial-bios.log'), errors='replace').read(); n = t.count('escritorio categoria 5 '); ok = n == CLICS and 'PANICO' not in t
    print(('bien: ' if ok else 'FALLO: ') + f'{nombre}: {CLICS} clics en "Sistema", llegan {n}', flush=True); mal += not ok; os.remove(img)
sys.exit(mal > 0)
