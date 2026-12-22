#!/usr/bin/env python3
"""Cambiar un paquete de Linux por otro con el mismo nombre, sin reiniciar: que se abra siempre el que hay en el disco y que la memoria del
anterior se devuelva. Uso: paquetes_test.py CARPETA   (PUERTO=4950)"""
import os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *; from fake_alpine import tar
out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); subprocess.run(['cc', '-O2', '-w', '-o', out + '/mkzpk', 'tools/polen/mkzpk.c'], check=True); VUELTAS = 12
def paquete(n):   # muchos archivos, como el de Firefox; con lo que trae Alpine y es cosa del sistema, que no debe tapar lo del sistema
    v = [(c, None) for c in ('proc/', 'dev/', 'dev/shm/', 'sys/', 'zunzun/')] + [('etc/hosts', b'x'), ('etc/resolv.conf', 'no-existe'), ('dev/null', b'esto no es /dev/null'), ('usr/share/licenses/PAQUETES.TXT', f'Firefox {n}.0 para Ru Flux\n'.encode())] + [(f'usr/c{i}/', None) for i in range(60)] + [(f'usr/c{i % 60}/archivo-{i}', b'%d' % i * 20) for i in range(4000)]
    open(f'{out}/{n}.tar', 'wb').write(tar(v)); subprocess.run([out + '/mkzpk', f'{out}/{n}.zpk', f'{out}/{n}.tar'], check=True, stdout=subprocess.DEVNULL); return open(f'{out}/{n}.zpk', 'rb').read()
img = disco(out, 'paquetes', {'A.ZPK': paquete('1'), 'B.ZPK': paquete('2')}, 'terminal_logo=0\n', mb=300)
una = lambda i: ['type:polen --prueba /sys/A.ZPK /usr/no\n', f'waitcount:(polen) termino|{i}', 'sleep:0.3', 'type:mv /sys/A.ZPK /sys/C.ZPK\n', 'type:mv /sys/B.ZPK /sys/A.ZPK\n', 'type:mv /sys/C.ZPK /sys/B.ZPK\n', 'sleep:0.3']
mide = lambda k: [f'type:mem > /sys/M{k}.TXT\n', 'sleep:0.5']
pasos = sum([una(i) + (mide(i) if i in (4, VUELTAS) else []) for i in range(1, VUELTAS + 1)], []) + ['type:polen --prueba /sys/B.ZPK /usr/no\n', f'waitcount:(polen) termino|{VUELTAS + 1}', 'type:apagar\n', 'exit:30']
t = vm(out, 'paquetes', img, INI + TERM + pasos, int(os.environ.get('PUERTO', '4950')), mem='2100', timeout='40')
v = re.findall(r'polen: \S+ (\d)\.0, estado', t); bien(v[:VUELTAS] == ['1', '2'] * (VUELTAS // 2), f'se abre siempre el que hay en el disco: {"".join(v)}')
m = [(imgfs.get(img, f'M{k}.TXT') or b'').decode(errors='replace') for k in (4, VUELTAS)]; L = [int(x[1]) if x else -1 for x in (re.search(r'Memoria: (\d+) MB libres', x) for x in m)]; bien(L[0] > 0 and L[0] - L[1] <= 3, f'la memoria de los paquetes de antes se devuelve: {L[0]} MB libres tras 4 cambios y {L[1]} tras {VUELTAS}'); fin('paquetes')
