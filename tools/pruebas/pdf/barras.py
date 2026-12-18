#!/usr/bin/env python3
"""Comprueba que la factura de prueba (factura.pdf) llego a la impresora con sus codigos de barras: cuenta las barras del Code 128
y del EAN-13 en la pagina QPDL que recibio la impresora falsa, a 600 y a 1200 x 600 ppp.  Uso: barras.py TRABAJO..."""
import os, struct, subprocess, sys, tempfile, zlib
RAIZ = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'); malo = 0; vistas = set()
for t in sys.argv[1:]:
    with tempfile.TemporaryDirectory() as d:
        r = subprocess.run([sys.executable, '-I', os.path.join(RAIZ, 'qpdl2png.py'), t, d + '/p'], capture_output=True, text=True)
        if r.returncode: print('FALLO: QPDL de', os.path.basename(t), r.stderr.strip()[-200:]); malo = 1; continue
        b = open(d + '/p-1.png', 'rb').read(); w, h = struct.unpack('>II', b[16:24]); i = 8; z = b''
        while i < len(b): l, k = struct.unpack('>I4s', b[i:i + 8]); z += b[i + 8:i + 8 + l] if k == b'IDAT' else b''; i += 12 + l
        m = zlib.decompress(z); ls = (w + 7) // 8; dx = w / 4960
        def barras(y, x0, x1): o = y * (ls + 1) + 1; v = [m[o + (x >> 3)] >> (7 - (x & 7)) & 1 for x in range(int(x0 * dx), int(x1 * dx))]; return sum(1 for a, c in zip(v, v[1:]) if a and not c)
        a = [barras(y, 230, 2400) for y in (3620, 3800, 4000)]; e = [barras(y, 2480, 3780) for y in (3620, 3800, 4000)]
        if len(set(a)) == 1 and len(set(e)) == 1 and a[0] == 46 and e[0] == 30: vistas.add(w); print('barras completas:', os.path.basename(t), f'{w} puntos de ancho')
        elif '-v' in os.environ.get('V', ''): print(t, a, e)
if len(vistas) < 2: print('FALLO: la factura con codigos de barras no llego bien en las dos resoluciones', vistas); malo = 1
sys.exit(malo)
