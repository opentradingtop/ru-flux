#!/usr/bin/env python3
"""Piezas en Rust: el nucleo encuentra los dispositivos PCI detras de varios puentes y los programas Acerca de y Monitor
funcionan. Uso: rust_test.py DIR"""
import os, re, subprocess, sys
out = sys.argv[1]; os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
Q = ('-M q35 -smp 4 -device pcie-root-port,id=r1,chassis=1 -device pcie-root-port,id=r2,chassis=2 -device e1000e,bus=r1,netdev=n -netdev user,id=n '
     '-device qemu-xhci,bus=r2,id=x -device usb-tablet,bus=x.0 -device usb-kbd,bus=x.0 -device pci-bridge,id=b1,chassis_nr=3 -device ahci,bus=b1,addr=3')
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; f, i, n = 6, 2, 9
r = MH - 6 - n * 28; y0 = max(2, r) if r < 42 else min(42 + f * 28, r); ay = MY + y0 + 28 * i + 14; fy = MY + 42 + 28 * f + 14
s = ['wait:escritorio listo', 'sleep:2', 'click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:1.5',
     'type:acerca\\n', 'wait:acerca abierto', 'sleep:1', 'shot:acerca', 'key:esc', 'sleep:1', 'type:sysmon\\n', 'wait:monitor abierto', 'sleep:2', 'shot:monitor', 'key:alt-f4', 'sleep:1']
subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--abs', '--out', out, '--timeout', '120', '--port', '4710', '--qemu', Q] + s, stdout=subprocess.DEVNULL)
t = open(os.path.join(out, 'serial-bios.log'), errors='replace').read(); mal = 0
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que); mal += not ok
pci = re.findall(r'^pci ([0-9a-f]{2}):([0-9a-f]{2})\.(\d) ([0-9a-f]{4}:[0-9a-f]{4}) ', t, re.M)
m = re.search(r'pci: (\d+) dispositivos \(nucleo en Rust\)', t)
mira(f'PCI: {len(pci)} dispositivos', bool(m) and int(m[1]) == len(pci) == len({p[:3] for p in pci}))
mira('PCI: los de detras de los puentes (red, USB y discos)', {'8086:10d3', '1b36:000d', '8086:2922'} <= {p[3] for p in pci if p[0] != '00'})
mira('Monitor: memoria con su unidad y porcentaje', bool(re.search(r'monitor abierto\. Memoria: \d{1,3}(,\d{1,2})? (MB|GB) de \d{1,3}(,\d{1,2})? (MB|GB) \(\d{1,3},\d %\)', t)))
mira('Monitor: una grafica por nucleo', bool(re.search(r'monitor: total \d+ %, nucleos( \d+){4}\s*$', t, re.M)))
mira('los dos programas se cierran bien', all(re.search(rf'\({p}\) termino: 0', t) for p in ('acerca', 'sysmon')) and 'PANICO' not in t)
sys.exit(mal > 0)
