#!/usr/bin/env python3
"""El llavero en QEMU: se crea con el PIN, guarda, genera, importa un CSV de Firefox, se cierra al bloquear la pantalla, no se abre con otro PIN y sigue al PIN cuando cambia;
el archivo no lleva nada a la vista, ningun otro programa lo puede leer y el invitado no lo ve.  tools/llavero_test.py CARPETA [usa cambia]   (PUERTO=4316)"""
import concurrent.futures, hashlib, os, sys
if not hasattr(hashlib, 'scrypt'): os.execv('/opt/homebrew/bin/python3', ['python3', '-I'] + sys.argv)   # el Python de Apple no lo trae
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4316')); os.makedirs(out, exist_ok=True)
VX, VY = 116, 102   # la ventana, abierta desde el Terminal en 1280x800
def en(x, y): return f'click:{VX + x},{VY + y}'
PIN = 'pin=000102030405060708090a0b0c0d0e0f:%s\n'
def sesion(p):
    import hashlib; s = bytes(range(16)); h = hashlib.sha256(s + p.encode()).digest()
    for _ in range(20000): h = hashlib.sha256(h + s).digest()
    return (PIN % h.hex()).encode()
AJ = 'zona=Europe/Madrid\nterminal_logo=0\n'
CSV = '"url","username","password","httpRealm","formActionOrigin","guid","timeCreated","timeLastUsed","timePasswordChanged"\r\n"https://uno.example","ana","Zanahoria-7",,"","{1}","1700000000000","0","1700000000000"\r\n"https://dos.example","ana","1234",,"","{2}","1700000000000","0","1700000000000"\r\n"https://tres.example","ana","1234",,"","{3}","1700000000000","0","1700000000000"\r\n'
ENTRA = ['wait:sesion: pantalla de inicio', 'sleep:1', 'key:ret', 'sleep:0.6', 'type:4321', 'wait:sesion: escritorio', 'wait:vfs: /sys', 'sleep:1']
# --- el formato, leido y escrito aparte del sistema (rust/llavero/caja.rs) ---
import hashlib, hmac, struct
HM = lambda k, m: hmac.new(k, m, hashlib.sha256).digest()
def chacha(k, n, d):
    e = [0x61707865, 0x3320646e, 0x79622d32, 0x6b206574, *struct.unpack('<8I', k), 0, *struct.unpack('<3I', n)]; o = bytearray(); m = 0xffffffff
    for c in range(0, len(d), 64):
        e[12] = c // 64; x = e[:]
        for _ in range(10):
            for a, b, cc, dd in ((0, 4, 8, 12), (1, 5, 9, 13), (2, 6, 10, 14), (3, 7, 11, 15), (0, 5, 10, 15), (1, 6, 11, 12), (2, 7, 8, 13), (3, 4, 9, 14)):
                for p, q, r, s in ((a, b, dd, 16), (cc, dd, b, 12), (a, b, dd, 8), (cc, dd, b, 7)): x[p] = x[p] + x[q] & m; v = x[r] ^ x[p]; x[r] = (v << s | v >> 32 - s) & m
        o += bytes(a ^ b for a, b in zip(d[c:c + 64], struct.pack('<16I', *[(a + b) & m for a, b in zip(x, e)])))
    return bytes(o)
def llave(b, pin): n, r, p = b[8:11]; d = hashlib.scrypt(pin.encode(), salt=b[12:28], n=1 << n, r=r, p=p, maxmem=1 << 28, dklen=64); return d[:32], d[32:]
def abre(b, pin):
    assert b[:8] == b'RULLAVE1'; k, f = llave(b, pin)
    if HM(f, b[:72]) != b[72:104]: return None
    l = chacha(k, b[28:40], b[40:72]); n = struct.unpack_from('<I', b, 116)[0]; assert len(b) == 152 + n and HM(HM(l, b'firma'), b[:120 + n]) == b[120 + n:]
    return [x.split('\t') for x in chacha(HM(l, b'cifra'), b[104:116], b[120:120 + n]).decode().splitlines()]
def cierra(fichas, pin):
    l = os.urandom(32); b = b'RULLAVE1' + bytes([16, 8, 2, 0]) + os.urandom(28); k, f = llave(b, pin); b += chacha(k, b[28:40], l); b += HM(f, b); u = os.urandom(12)
    d = chacha(HM(l, b'cifra'), u, ''.join('\t'.join(x) + '\t\n' for x in fichas).encode()); b += u + struct.pack('<I', len(d)) + d; return b + HM(HM(l, b'firma'), b)
CHIP = ['click:50,782', 'sleep:0.6', 'click:170,446', 'sleep:0.8']; LL = ['type:llavero\n', 'wait:llavero: ventana', 'sleep:0.6']
def usa():
    """crear, una ficha con contrasena generada, importar, copiar, y que se cierre al bloquear"""
    img = disco(out, 'usa', {'ZUNZUN/SESION.TXT': sesion('4321'), 'DOCS/claves.csv': CSV.encode()}, AJ)
    t = vm(out, 'usa', img, ENTRA + TERM + LL + ['shot:1-nuevo', 'type:4321', 'wait:llavero: guardado, 0 fichas', 'sleep:0.8', 'shot:2-vacio', en(50, 515), 'sleep:0.4', 'type:Correo', 'key:tab', 'type:correo.example', 'key:tab', 'type:toni', en(800, 241), 'sleep:0.5', 'shot:3-genera', en(794, 400), 'sleep:0.3', 'key:ret', 'wait:llavero: guardado, 1 fichas', 'sleep:0.4', 'shot:4-guardada',
        en(730, 241), 'wait:llavero: copiada', en(134, 515), 'sleep:0.6', 'key:down', 'key:ret', 'wait:selector abierto', 'sleep:0.5', 'type:/sys/DOCS/claves.csv\n', 'wait:llavero: traidas', 'wait:llavero: guardado, 4 fichas', 'sleep:0.8', 'shot:5-csv', 'key:ret', 'wait:llavero: csv borrado', 'sleep:0.4', en(200, 55), 'sleep:0.5', 'shot:6-repasar', 'wait:llavero: portapapeles limpio']
        + CHIP + ['click:215,476', 'wait:sesion: bloqueada', 'wait:llavero: cerrado', 'sleep:0.5', 'type:4321', 'waitcount:sesion: escritorio|2', 'sleep:1', 'shot:7-cerrado', 'type:9999', 'wait:llavero: pin incorrecto', 'sleep:0.5', 'type:4321', 'wait:llavero: abierto, 4 fichas', 'sleep:0.5', 'key:alt-f4', 'wait:(llavero) termino', 'sleep:0.5',
        'type:cat /sys/ZUNZUN/LLAVERO.DAT\n', 'sleep:0.4', 'type:cat /sys/ZUNZUN/./llavero.dat\n', 'sleep:0.4', 'type:cp /sys/ZUNZUN/LLAVERO.DAT /sys/ROBO1.TXT\n', 'sleep:0.4', 'type:cp /sys/DOCS/../ZUNZUN/./SESION.TXT /sys/ROBO2.TXT\n', 'sleep:0.4', 'type:rm /sys/ZUNZUN/LLAVERO.DAT\n', 'sleep:0.4', 'type:cp /rd/bin/llavero /sys/llavero\n', 'sleep:0.8', 'shot:8-robo', 'type:apagar\n', 'exit:30'], P, timeout='100', mas=['--no-login'])
    b = imgfs.get(img, 'ZUNZUN/LLAVERO.DAT'); f = b and abre(b, '4321')
    if bien(f, 'el archivo se abre con el PIN, leido aparte del sistema'):
        bien(abre(b, '4322') is None, 'y no con otro'); bien(f[0][:3] == ['Correo', 'correo.example', 'toni'] and len(f[0][3]) == 20 and len(set(f[0][3])) > 9, 'la ficha escrita, con una contrasena generada de 20'); import time, calendar; bien(abs(int(f[0][5]) - calendar.timegm(time.localtime())) < 600, 'con su fecha'); bien([x[3] for x in f[1:]] == ['Zanahoria-7', '1234', '1234'], 'y las tres de Firefox')
        bien(not any(x in y for y in (b, imgfs.get(img, 'ZUNZUN/LLAVERO.ANT')) for x in (b'Zanahoria', b'correo', b'toni', f[0][3].encode())), 'en los archivos no hay nada a la vista')
        bien(not any(x in t for x in ('Zanahoria', f[0][3], '4321')), 'ni en el registro del sistema')
    bien(imgfs.get(img, 'DOCS/claves.csv') is None, 'el CSV sin cifrar se borro'); bien(not imgfs.get(img, 'ROBO1.TXT') and not imgfs.get(img, 'ROBO2.TXT'), 'ningun otro programa puede leer el llavero ni el PIN, tampoco dando rodeos')
def cambia():
    """el PIN cambia y el llavero con el; un llavero cerrado con otro PIN pide el de antes; y el invitado"""
    F = [['Banco', 'banco.example', 'ana', 'Pera.Luna.42', '', '1700000000', '1700000000', '1'], ['Foro', 'foro.example', 'ana', 'x', 'nota\\ncon dos', '1700000000', '1700000000', '0']]
    img = disco(out, 'cambia', {'ZUNZUN/SESION.TXT': sesion('4321'), 'ZUNZUN/LLAVERO.DAT': cierra(F, '1111')}, AJ)
    t = vm(out, 'cambia', img, ENTRA + TERM + LL + ['type:4321', 'wait:llavero: hace falta el pin anterior', 'sleep:0.5', 'shot:1-anterior', 'type:1111', 'wait:llavero: abierto, 2 fichas', 'wait:llavero: guardado, 2 fichas', 'sleep:0.6', 'key:down', 'sleep:0.4', 'shot:2-abierto', 'key:alt-f4', 'wait:(llavero) termino']
        + CHIP + ['click:235,502', 'wait:sesion: cambiar pin', 'sleep:0.8', 'type:4321', 'sleep:1.2', 'type:7777', 'sleep:0.8', 'type:7777', 'wait:el llavero se abre ya con el PIN nuevo', 'waitcount:sesion: escritorio|2', 'sleep:1', 'type:llavero\n', 'waitcount:llavero: ventana|2', 'sleep:0.5', 'type:7777', 'waitcount:llavero: abierto, 2 fichas|2', 'sleep:0.4', 'key:alt-f4', 'waitcount:(llavero) termino|2']
        + CHIP + ['click:235,528', 'wait:sesion: cerrada', 'sleep:1.2', 'click:760,400', 'wait:sesion: invitado', 'sleep:2.5'] + M('term', invitado=True) + ['sleep:1.5'] + ['type:llavero\n', 'sleep:1', 'type:cat /sys/ZUNZUN/LLAVERO.DAT\n', 'sleep:0.6', 'shot:3-invitado', 'type:apagar\n', 'exit:30'], P + 1, timeout='100', mas=['--no-login'])
    b = imgfs.get(img, 'ZUNZUN/LLAVERO.DAT'); f = b and abre(b, '7777'); bien(f and [x[:5] for x in f] == [x[:5] for x in F] and abre(b, '4321') is None, 'con el PIN nuevo se abre, con el viejo ya no, y esta todo'); bien(t.count('llavero: ventana') == 2, 'el invitado no puede abrirlo')
T = {'usa': usa, 'cambia': cambia}
if __name__ == '__main__':
    with concurrent.futures.ThreadPoolExecutor(4) as e: [x.result() for x in [e.submit(T[x]) for x in sys.argv[2:] or T]]
    fin('Llavero')
