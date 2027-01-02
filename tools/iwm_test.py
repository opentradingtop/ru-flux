#!/usr/bin/env python3
"""Prueba en el Mac el controlador de la Intel 3165 (rust/nucleo/iwm.rs, tal cual) contra una tarjeta de mentira, estricta, con la estacion y
el aire simulado de rust/wifi: arranque, busqueda, WPA2, datos, cuelgues y reinicios. No hace falta QEMU ni el archivo de Intel; si
RU_FIRMWARES dice en que carpeta esta iwlwifi-7265D-29.ucode, se repite con el de verdad.   Uso: iwm_test.py [-v]"""
import os, re, shutil, subprocess, sys
RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); os.chdir(RAIZ); H = os.path.abspath('build/rs/h/iwm'); os.makedirs(H, exist_ok=True)
RC = [shutil.which('rustup') or '/opt/homebrew/bin/rustup', 'run', '1.100.0', 'rustc', '--edition', '2024', '-O', '-C', 'overflow-checks=on']
s = open('rust/nucleo/wifi.rs', encoding='utf8').read()
def trozo(a, b):
    i = s.index(a); return s[i:s.index(b, i)]
# lo que iwm.rs usa de wifi.rs, sacado de alli mismo
piezas = trozo('// Registros de la tarjeta.\n', '/// Lo que pasa con la tarjeta, para el escritorio.') + trozo('const LLEGADA: usize', '/// Paquetes (Ethernet)') + trozo('struct Cola {', 'const RANURA_ORDEN') + trozo('const RANURA_TRAMA', 'const TX_TRAMA') \
    + 'struct Tarjeta;\nimpl Tarjeta {\n' + trozo('    fn descriptor(', '    /// Manda una orden') + '}\n'
open(H + '/piezas.rs', 'w', encoding='utf8').write(piezas)
open(H + '/iwm.rs', 'w', encoding='utf8').write(open('rust/nucleo/iwm.rs', encoding='utf8').read().replace('pub(super)', 'pub'))   # solo cambia quien lo ve
fuente = open('tools/pruebas/iwm/tarjeta.rs', encoding='utf8').read().replace('#[path = "iwm.rs"]', f'#[path = "{H}/iwm.rs"]'); open(H + '/tarjeta.rs', 'w', encoding='utf8').write(fuente)
for c in ('comun', 'wifi'): subprocess.check_call(RC + ['--crate-type', 'rlib', '--crate-name', 'ru_' + c, '-o', f'{H}/libru_{c}.rlib', f'rust/{c}/lib.rs'])
subprocess.check_call(RC + ['-A', 'unused', '-A', 'private_interfaces', '-L', H, '--extern', f'ru_wifi={H}/libru_wifi.rlib', '--extern', f'ru_comun={H}/libru_comun.rlib', '-o', H + '/tarjeta', H + '/tarjeta.rs'], env={**os.environ, 'IWM_PIEZAS': H})
f = os.path.join(os.environ.get('RU_FIRMWARES', ''), 'iwlwifi-7265D-29.ucode'); ok = True
for que, a in [('con un archivo inventado', [])] + ([('con el archivo de Intel', [f])] if os.path.exists(f) else []):
    r = subprocess.run([H + '/tarjeta'] + a, capture_output=True, text=True); bien = r.returncode == 0 and r.stdout.rstrip().endswith('iwm: bien'); ok &= bien
    if '-v' in sys.argv or not bien: print(r.stdout[-9000:] + r.stderr[-3000:])
    print(f'iwm {que}: ' + ('bien' if bien else 'FALLO'))
sys.exit(0 if ok else 1)
