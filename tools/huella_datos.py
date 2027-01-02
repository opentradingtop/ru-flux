#!/usr/bin/env python3
"""Hace VFS5011.BIN, el archivo que necesita el lector de huella Validity VFS5011 (138a:0011) de algunos ThinkPad.
Uso: huella_datos.py vfs5011_proto.h VFS5011.BIN      y luego se copia a ZUNZUN/FIRMWARE/ de la memoria.
Las tablas son del controlador libre de libfprint (LGPL 2.1 o posterior): no van en Ru Flux ni en su repositorio, y aqui solo se dice como se
llaman. Del archivo .h solo se leen los numeros; no se ejecuta ni se compila nada. El formato, en rust/huella/datos.rs."""
import hashlib, re, sys
if len(sys.argv) != 3: sys.exit(__doc__)
t = re.sub(r'/\*.*?\*/|//[^\n]*', '', open(sys.argv[1], encoding='latin1').read(), flags=re.S)
hay = {n: bytes(int(x, 0) for x in re.findall(r'0x[0-9a-fA-F]+|\b\d+\b', d)) for n, d in re.findall(r'(\w+)\s*\[\s*\w*\s*\]\s*=\s*\{(.*?)\}\s*;', t, re.S)}
o = b'RUHUELLA' + bytes([1, 24])
for k, n in [(k, f'vfs5011_init_{k:02}') for k in range(19)] + [(32 + k, f'vfs5011_prepare_{k:02}') for k in range(5)]:
    if n not in hay: sys.exit(f'falta {n}: no es el archivo que hace falta')
    o += bytes([k, 0]) + len(hay[n]).to_bytes(2, 'little') + hay[n]
open(sys.argv[2], 'wb').write(o); print(f'{sys.argv[2]}: {len(o)} bytes, SHA-256 {hashlib.sha256(o).hexdigest()}')
