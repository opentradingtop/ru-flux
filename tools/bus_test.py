#!/usr/bin/env python3
"""El medidor de «que frena al equipo» del Monitor, en QEMU. Medio minuto.
  tools/bus_test.py CARPETA          NUCLEOS=1, MODO=uefi o PUERTO=4760 delante
Una maquina virtual no tiene contadores de memoria: primero se mira que lo diga y que el disco si se mida; despues, con numeros de
mentira (`sysmon simula LEE ESCRIBE ESPERA`, solo en maquinas virtuales), que las cuentas y el veredicto salgan bien."""
import os, re, subprocess, sys
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True)
MODO = os.environ.get('MODO', 'bios'); NUC = os.environ.get('NUCLEOS', '2'); PUERTO = os.environ.get('PUERTO', '4760'); fallos = []
ns = {}; src = open('tools/polen_test.py', encoding='utf8').read(); exec(src[src.index('FAM = '):src.index('def vm(')], ns); INI, TERM = ns['INI'], ns['TERM']
def bien(c, t): print(('ok ' if c else 'FALLO: ') + t, flush=True); c or fallos.append(t)
img = out + '/bus.img'
subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', 'build/INITRD.BIN', 'docs/LEEME.TXT', img, '--disk-bytes', str(300 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, 300 << 20)
pasos = INI + TERM + ['type:sysmon\n', 'sleep:6', 'shot:1-real', 'key:alt-f4', 'sleep:0.5', 'type:sysmon simula 9000 6000 55\n', 'sleep:6', 'shot:2-bus', 'key:alt-f4', 'sleep:0.5', 'type:sysmon simula 1200 300 20\n', 'sleep:6', 'shot:3-normal', 'key:alt-f4', 'sleep:0.5', 'type:apagar\n', 'sleep:3']
r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', MODO, '--img', img, '--out', out + '/r', '--mem', '1024', '--timeout', '80', '--port', PUERTO, f'--qemu=-smp {NUC}'] + pasos, capture_output=True, text=True)
t = open(f'{out}/r/serial-{MODO}.log', errors='replace').read(); L = re.findall(r'\[prueba\] monitor: bus.*', t); print('\n'.join(L))
bien(not r.returncode and 'PANICO' not in t, 'la maquina llega al final' + ('' if not r.returncode else ' ' + (r.stdout + r.stderr)[-600:]))
bien(any('bus 0 de 0 MB/s, espera None' in l for l in L), 'una maquina virtual dice que no lo mide')
bien(any('bus 15000 de 21328' in l and 'frena Bus' in l for l in L), 'con el bus casi lleno, el que frena es el bus')
bien(any('bus 1500 de 21328' in l and 'Some(20)' in l and 'frena Bus' not in l for l in L), 'con poco trafico, el bus no frena')
print('BIEN' if not fallos else 'FALLOS: ' + '; '.join(fallos)); sys.exit(bool(fallos))
