#!/usr/bin/env python3
"""Adelanta el reloj interno (ticks) de un ZunzunOS de 64 bits que corre en QEMU con -gdb tcp:127.0.0.1:PUERTO, como si hubiera
pasado ese tiempo sin tocar nada. Sirve para probar lo que ocurre tras horas de inactividad.  Uso: salto.py PUERTO KERNEL.elf MINUTOS [quieto]
Con "quieto" el reloj no cambia: solo retrocede la hora de la ultima pulsacion (para no cortar una descarga en marcha)."""
import socket, struct, subprocess, sys, shutil, os
def simbolo(elf, n):
    for p in ('llvm-nm', '/opt/homebrew/opt/llvm/bin/llvm-nm', 'nm'):
        if shutil.which(p) or os.path.exists(p):
            for l in subprocess.run([p, elf], capture_output=True, text=True).stdout.splitlines():
                q = l.split()
                if len(q) == 3 and q[2] == n: return int(q[0], 16)
    sys.exit(f'FALLO: no encuentro {n} en {elf}')
s = socket.create_connection(('127.0.0.1', int(sys.argv[1])), timeout=10); q = len(sys.argv) > 4; a = simbolo(sys.argv[2], 'last_input' if q else 'ticks')
def orden(t):
    s.sendall(f'${t}#{sum(t.encode()) & 255:02x}'.encode()); b = b''
    while True:
        b += s.recv(4096); i = b.find(b'$'); j = b.find(b'#', i)
        if i >= 0 and j >= 0 and len(b) >= j + 3: s.sendall(b'+'); return b[i + 1:j].decode()
orden('?'); v = struct.unpack('<Q', bytes.fromhex(orden(f'm{a:x},8')))[0]; n = max(0, v - int(float(sys.argv[3]) * 60000)) if q else v + int(float(sys.argv[3]) * 60000)
r = orden(f'M{a:x},8:{struct.pack("<Q", n).hex()}'); s.sendall(b'$D#44'); s.recv(64); print(f'reloj: {v} -> {n} ms ({r})'); sys.exit(r != 'OK')
