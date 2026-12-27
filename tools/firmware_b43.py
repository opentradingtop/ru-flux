#!/usr/bin/env python3
"""Saca de un controlador de Broadcom el programa que corre dentro de la tarjeta WiFi BCM4322 (la de los MacBook de 2008 a 2010), en los tres
archivos que usa Linux: ucode16_mimo.fw, n0initvals16.fw y n0bsinitvals16.fw. Hace lo mismo que b43-fwcutter, y salen iguales byte a byte:
quien tenga un Linux con esa tarjeta los tiene ya en /lib/firmware/b43. Son de Broadcom: no van en Ru Flux ni se pueden repartir con el.
  firmware_b43.py broadcom-wl-5.100.138/linux/wl_apsta.o CARPETA      dice ademas si son los que Ru Flux conoce
  firmware_b43.py --prueba CARPETA_BRCM CARPETA                       de mentira, para la tarjeta de mentira: los de linux-firmware (bcm43xx-0.fw
                                                                      y bcm43xx_hdr-0.fw) con esta forma y las instrucciones cambiadas"""
import hashlib, os, re, struct, sys
# el objeto del controlador 5.100.138 (su MD5), y cuantas instrucciones y valores lleva: los datos son de la lista de b43-fwcutter
CONOCIDO, CUANTOS = 'e1b05e268bcdbfef3560c28fc161f30e', (9822, 479, 35)
NOMBRES = (('d11ucode16_mimo', 'ucode16_mimo.fw', b'u'), ('d11n0initvals16', 'n0initvals16.fw', b'i'), ('d11n0bsinitvals16', 'n0bsinitvals16.fw', b'i'))

def instrucciones(b):
    """Palabras de 32 bits, al reves de como van en el controlador, y delante ocho bytes: que es, la version 1 y cuantos bytes hay."""
    if len(b) % 4 or not b: raise ValueError('las instrucciones no van de cuatro en cuatro bytes')
    n = len(b) // 4; return b'u\1\0\0' + struct.pack('>I', len(b)) + struct.pack(f'>{n}I', *struct.unpack(f'<{n}I', b))
def valores(b):
    """Cada valor es registro, tamano y valor (8 bytes), hasta una marca; en el archivo, el tamano va en el bit de arriba del registro."""
    v = []
    for r, t, x in struct.iter_unpack('<HHI', b[:len(b) // 8 * 8]):
        if r == 0xFFFF: break
        if t not in (2, 4) or r >= 0x1000 or r % t or t == 2 and x > 0xFFFF: raise ValueError(f'valor sin sentido: {r:x} {t} {x:x}')
        v.append(struct.pack('>HI', r | 0x8000, x) if t == 4 else struct.pack('>HH', r, x))
    else: raise ValueError('los valores no acaban')
    return b'i\1\0\0' + struct.pack('>I', len(v)) + b''.join(v)

def simbolos(b):
    """De un archivo objeto (ELF de 32 bits, sin enlazar): nombre -> lo que guarda."""
    if b[:6] != b'\x7fELF\1\1': raise ValueError('no es un objeto ELF de 32 bits')
    donde, = struct.unpack_from('<I', b, 32); mide, n = struct.unpack_from('<HH', b, 46); s = [struct.unpack_from('<10I', b, donde + i * mide) for i in range(n)]; r = {}
    for t in (x for x in s if x[1] == 2):                       # las tablas de simbolos
        letras = b[s[t[6]][4]:s[t[6]][4] + s[t[6]][5]]
        for o in range(t[4], t[4] + t[5], 16):
            nombre, valor, largo, _, _, sec = struct.unpack_from('<IIIBBH', b, o)
            if largo and 0 < sec < n and s[sec][1] != 8: a = s[sec][4] + valor; r[letras[nombre:letras.index(b'\0', nombre)].decode('latin1')] = b[a:a + largo]
    return r
def huellas():
    """Las que conoce Ru Flux (rust/broadcom/programa.rs), en el mismo orden que NOMBRES."""
    t = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../rust/broadcom/programa.rs'), encoding='utf8').read(); return re.findall(r'huella\("([0-9a-f]{64})"\)', t)[:3]
def de_mentira(carpeta):
    todo = open(os.path.join(carpeta, 'bcm43xx-0.fw'), 'rb').read(); d = {q: todo[a:a + n] for a, n, q in struct.iter_unpack('<III', open(os.path.join(carpeta, 'bcm43xx_hdr-0.fw'), 'rb').read())}
    i = bytearray(d[10]); i[::7] = bytes(x ^ 0x5A for x in i[::7]); return {'d11ucode16_mimo': bytes(i), 'd11n0initvals16': d[9], 'd11n0bsinitvals16': d[8]}

if __name__ == '__main__':
    if len(sys.argv) not in (3, 4): sys.exit(__doc__)
    prueba = sys.argv[1] == '--prueba'; sale = sys.argv[-1]; os.makedirs(sale, exist_ok=True); mal = 0
    if prueba: s = de_mentira(sys.argv[2])
    else:
        o = open(sys.argv[1], 'rb').read(); s = simbolos(o); mal += hashlib.md5(o).hexdigest() != CONOCIDO; print('es el controlador 5.100.138' if not mal else 'no es el controlador 5.100.138')
    for (que, nombre, t), h, debe in zip(NOMBRES, huellas(), CUANTOS):
        if que not in s: sys.exit(f'el controlador no lleva {que}')
        b = (instrucciones if t == b'u' else valores)(s[que]); open(os.path.join(sale, nombre), 'wb').write(b); x = hashlib.sha256(b).hexdigest(); n = struct.unpack('>I', b[4:8])[0] // (4 if t == b'u' else 1)
        pega = [] if prueba else [q for q, si in ((f'tendrian que ser {debe}', n != debe), ('no es el que Ru Flux conoce', x != h)) if si]; mal += len(pega); print(f'{nombre}: {len(b)} bytes, {n} {"instrucciones" if t == b"u" else "valores"}, {x}' + ''.join(f' ({q})' for q in pega))
    sys.exit(1 if mal else 0)
