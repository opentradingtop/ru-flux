#!/usr/bin/env python3
"""Receptor GPS de mentira, para el puerto serie de QEMU: las frases de un u-blox 7 (G-MOUSE), una vez por segundo.
Va en un barco por el Elba, en Hamburgo, a 5,4 nudos. Los primeros segundos no tiene posicion, como uno de verdad.
Uso: fake_gps.py PUERTO [SEGUNDOS_SIN_POSICION]
     qemu ... -chardev socket,id=g,host=127.0.0.1,port=PUERTO,reconnect-ms=500 -device usb-serial,chardev=g"""
import math, socket, sys, threading, time
from datetime import datetime, timezone

LAT, LON, RUMBO, NUDOS = 53.5440, 9.9320, 84.4, 5.4   # salida; con esto se comparan las pruebas
SATS = [(2, 45, 120, 38), (5, 60, 210, 42), (12, 20, 50, 30), (15, 10, 300, 0), (25, 75, 10, 45), (29, 33, 270, 33), (30, 5, 180, 12), (33, 28, 200, 35), (18, 2, 90, 0)]

def frase(t): s = 0; b = t.encode(); [s := s ^ c for c in b]; return b'$' + b + b'*%02X\r\n' % s
def grados(v, n): g = int(abs(v)); return f'{g:0{n}d}{(abs(v) - g) * 60:08.5f}'
def donde(t):
    """Posicion a los t segundos de empezar."""
    d = NUDOS * 1852 / 3600 * t / 111320; r = math.radians(RUMBO); return LAT + d * math.cos(r), LON + d * math.sin(r) / math.cos(math.radians(LAT))
def segundo(t, fija):
    a = datetime.now(timezone.utc); h, f = a.strftime('%H%M%S.00'), a.strftime('%d%m%y'); la, lo = donde(t); p = f'{grados(la, 2)},N,{grados(lo, 3)},E' if fija else ',,,'
    v = f'{NUDOS:.3f},{RUMBO:.1f}' if fija else ','; u = [s[0] for s in SATS if s[3] > 20 and s[0] < 33] if fija else []; g = ''.join(f',{x}' for x in u) + ',' * (12 - len(u))
    o = [f'GPRMC,{h},{"A" if fija else "V"},{p},{v},{f},,,{"A" if fija else "N"}', f'GPVTG,{RUMBO:.1f},T,,M,{NUDOS:.3f},N,{NUDOS * 1.852:.3f},K,A' if fija else 'GPVTG,,,,,,,,,N',
         f'GPGGA,{h},{p},{int(fija)},{len(u):02d},{"0.90,12.4,M,45.0,M" if fija else "99.99,,,,"},,', f'GPGSA,A,{3 if fija else 1}{g},{"1.80,0.90,1.50" if fija else "99.99,99.99,99.99"}']
    n = (len(SATS) + 3) // 4
    for k in range(n): o.append(f'GPGSV,{n},{k + 1},{len(SATS):02d}' + ''.join(f',{a:02d},{b:02d},{c:03d},{d or ""}' for a, b, c, d in SATS[k * 4:k * 4 + 4]))
    return b''.join(map(frase, o + [f'GPGLL,{p},{h},{"A" if fija else "V"},{"A" if fija else "N"}']))

def atiende(c, sin, cero):
    try:
        while True: t = time.time() - cero; c.sendall(segundo(t, t >= sin)); time.sleep(1)
    except OSError: pass
if __name__ == '__main__':
    s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); s.bind(('127.0.0.1', int(sys.argv[1]))); s.listen(4); cero = time.time()
    while True: c, _ = s.accept(); threading.Thread(target=atiende, args=(c, float(sys.argv[2]) if len(sys.argv) > 2 else 0, cero), daemon=True).start()
