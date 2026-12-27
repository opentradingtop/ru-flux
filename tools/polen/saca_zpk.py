#!/usr/bin/env python3
"""Saca un archivo de un paquete .zpk (los de Polen).  Uso: saca_zpk.py paquete.zpk ruta/dentro salida     (sin ruta: lista lo que hay)"""
import struct, sys

def lz4(s, n):
    """Un trozo LZ4 suelto (formato de bloque)."""
    o = bytearray(); i = 0
    while i < len(s):
        t = s[i]; i += 1; l = t >> 4
        if l == 15:
            while True:
                b = s[i]; i += 1; l += b
                if b != 255: break
        o += s[i:i + l]; i += l
        if i >= len(s): break
        d = s[i] | s[i + 1] << 8; i += 2; m = (t & 15) + 4
        if t & 15 == 15:
            while True:
                b = s[i]; i += 1; m += b
                if b != 255: break
        p = len(o) - d
        if d >= m: o += o[p:p + m]
        else:
            for k in range(m): o.append(o[p + k])
    return bytes(o[:n])

def abre(f):
    mg, ver, nn, sh, idx, idxn, ctab, nch, data, tot = struct.unpack('<4sIIIQQQQQQ', f.read(64))
    assert mg == b'ZPK1', 'no es un paquete ZPK'
    f.seek(idx); b = f.read(idxn); f.seek(ctab); ct = struct.unpack(f'<{nch + 1}Q', f.read(8 * (nch + 1)))
    nodos = [(0, 0, 0, 0, '')]; i = 0; ruta = ['']
    for k in range(nn):
        pa, mode, size, off, nl, ll = struct.unpack('<IIQQHH', b[i:i + 28]); i += 28
        nm = b[i:i + nl].decode('utf-8', 'replace'); i += nl + ll
        nodos.append((pa, mode, size, off, nm)); ruta.append((ruta[pa] + '/' if ruta[pa] else '') + nm)
    return nodos, ruta, ct, data, 1 << sh

def lee(f, nodo, ct, data, cs):
    _, _, size, off, _ = nodo; r = b''; c = off // cs; ini = off - c * cs
    while len(r) < ini + size:
        a, z = ct[c] & ~(1 << 63), ct[c + 1] & ~(1 << 63); f.seek(data + a); s = f.read(z - a)
        r += s if ct[c] >> 63 else lz4(s, cs); c += 1
    return r[ini:ini + size]

if __name__ == '__main__':
    with open(sys.argv[1], 'rb') as f:
        nodos, ruta, ct, data, cs = abre(f)
        if len(sys.argv) < 4: print('\n'.join(f'{n[2]:>10} {r}' for n, r in zip(nodos, ruta) if len(sys.argv) < 3 or sys.argv[2] in r)); sys.exit()
        k = [i for i, r in enumerate(ruta) if r == sys.argv[2] or r.endswith('/' + sys.argv[2])]
        if not k: sys.exit('no está: ' + sys.argv[2])
        d = lee(f, nodos[k[0]], ct, data, cs); open(sys.argv[3], 'wb').write(d); print(f'{ruta[k[0]]}: {len(d)} bytes')
