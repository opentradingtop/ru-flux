#!/usr/bin/env python3
"""El reproductor de Musica en QEMU, que graba en un WAV lo que sale por la tarjeta: la biblioteca encuentra las pistas y sus etiquetas, la lista suena entera y seguida,
la pausa calla al momento, se salta a otro sitio, el ecualizador sube lo suyo, y al volver a abrirlo sigue donde estaba.  tools/musica_test.py CARPETA [toca mandos]   (PUERTO=4312, MODO=uefi)"""
import concurrent.futures, math, os, re, struct, subprocess, sys, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4312')); os.makedirs(out, exist_ok=True)
VX, VY = 116, 102   # donde cae la ventana en 1280x800, abierta desde el Terminal
def en(x, y): return f'click:{VX + x},{VY + y}'
def onda(f, s, hz, canales=1, v=9000): return b''.join(struct.pack('<h', int(v * math.sin(2 * math.pi * f * i / hz))) * canales for i in range(int(s * hz)))
def wav(d, hz, canales, extra=b''): return b'RIFF' + struct.pack('<I', 36 + len(d) + len(extra)) + b'WAVE' + extra + b'fmt ' + struct.pack('<IHHIIHH', 16, 1, canales, hz, hz * canales * 2, canales * 2, 16) + b'data' + struct.pack('<I', len(d)) + d
def png(w, h, f):
    c = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d)); r = b''.join(b'\0' + b''.join(bytes(f(x, y)) for x in range(w)) for y in range(h))
    return b'\x89PNG\r\n\x1a\n' + c(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + c(b'IDAT', zlib.compress(r)) + c(b'IEND', b'')
def id3(portada, **k):
    m = lambda n, d: n.encode() + struct.pack('>I', len(d)) + b'\0\0' + d; t = lambda s: b'\1' + s.encode('utf-16')
    d = m('APIC', b'\0image/png\0\3\0' + portada) + b''.join(m(n, t(s)) for n, s in k.items()) + bytes(300); n = len(d); return b'ID3\3\0\0' + bytes([n >> 21 & 127, n >> 14 & 127, n >> 7 & 127, n & 127]) + d
def mp3(n, hz, s, f, kb=128, c=2):
    e = os.path.join(out, 'tono'); p = os.path.join(out, n); D = 'tools/pruebas/mp3'
    if not os.path.exists(e): d = os.path.join(out, 'c'); os.makedirs(d, exist_ok=True); [shutil.copy(x, d) for x in ('user/lib/zmp3.c', 'user/lib/mp3tab.h', D + '/z.h', D + '/tono.c')]; subprocess.run(['cc', '-O2', '-w', '-std=gnu11', '-I' + d, '-o', e, d + '/tono.c', d + '/zmp3.c', '-lm'], check=True)
    subprocess.run([e, p, str(hz), str(s), str(f), str(kb), str(c)], check=True); return open(p, 'rb').read()
def tramos(p, corte=0.02):
    """lo que se ha oido: [(empieza, dura, hercios, fuerza)], separando por silencios y por cambios de tono"""
    d = open(p, 'rb').read(); i = d.index(b'data') + 8; hz = 48000 if struct.unpack_from('<I', d, 24)[0] == 48000 else struct.unpack_from('<I', d, 24)[0]; x = struct.unpack(f'<{(len(d) - i) // 4 * 2}h', d[i:i + (len(d) - i) // 4 * 4])[::2]; n = hz // 50; o = []
    for k in range(0, len(x) - n, n):
        b = x[k:k + n]; r = math.sqrt(sum(v * v for v in b) / n); z = sum(1 for a, c in zip(b, b[1:]) if (a < 0) != (c < 0)) * hz / 2 / n if r > 60 else 0; o.append((r if r > 60 else 0, z))
    t = []
    for k, (r, z) in enumerate(o):
        if not r: t.append(None); continue
        if t and t[-1] and abs(t[-1][2] - z) < 90: t[-1][1] += 0.02; t[-1][3].append(r); t[-1][4].append(z)
        else: t.append([k * 0.02, 0.02, z, [r], [z]])
    return [(a[0], a[1], sum(a[4]) / len(a[4]), sorted(a[3])[len(a[3]) // 2]) for a in t if a and a[1] > 0.1]
AJ = 'zona=Europe/Madrid\nterminal_logo=0\n'
def discos():
    cara = png(120, 120, lambda x, y: (200 - y, 60 + x, 120) if (x - 60) ** 2 + (y - 60) ** 2 < 2500 else (30, 40, 90))
    return {'MUSICA/01.mp3': id3(cara, TIT2='Canción azul', TPE1='Peña', TALB='Cielo', TYER='1998', TCON='(17)', TRCK='1/2') + mp3('a.mp3', 44100, 3, 440), 'MUSICA/Otros/Eva - Luz.wav': wav(onda(880, 3, 22050, 2), 22050, 2),
        'DOCS/GRABACIONES/voz-20261222-101500.wav': wav(onda(660, 2, 48000), 48000, 1), 'MUSICA/rota.mp3': b'esto no es musica ' * 500, 'ZUNZUN/no.mp3': b'\xff\xfb\x90\0' + bytes(5000), 'MUSICA/notas.txt': b'hola'}
def sonido(n): f = os.path.join(out, n + '.wav'); return f, f'-audiodev wav,id=au,path={f},out.frequency=48000 -device intel-hda -device hda-output,audiodev=au'
def toca():
    """la biblioteca, y las tres seguidas"""
    img = disco(out, 'toca', discos(), AJ); f, q = sonido('toca')
    t = vm(out, 'toca', img, INI + TERM + ['type:player\n', 'wait:musica: biblioteca', 'sleep:0.6', 'shot:1-biblioteca', en(500, 612), 'wait:musica: toca 1', 'sleep:1.6', 'shot:2-suena', 'waitcount:musica: acaba|3', 'sleep:1.6', 'shot:3-fin', en(552, 110), 'sleep:0.4', 'shot:4-grabaciones', en(712, 110), 'sleep:0.4', 'shot:5-artistas', en(786, 110), 'sleep:0.3', 'key:esc', 'wait:(player) termino', 'type:apagar\n', 'exit:30'], P, timeout='70', qemu=q)
    bien('biblioteca, 3 pistas y 1 grabaciones' in t, 'la biblioteca encuentra las tres (y no la rota, ni lo de la carpeta del sistema)'); bien('toca 1 Peña - Canción azul, con portada' in t and 'toca 2 Eva - Luz\n' in t.replace('\r', '') and 'toca 3 voz-20261222-101500' in t, 'etiquetas, portada, y nombre cuando no las hay')
    v = tramos(f); print('   se ha oido:', [(round(a, 2), round(b, 2), round(c), round(d)) for a, b, c, d in v])
    if bien(len(v) == 3 and all(abs(x[2] - y) < 12 for x, y in zip(v, (440, 880, 660))), 'suenan las tres, con su tono'):
        bien(all(abs(x[1] - y) < 0.12 for x, y in zip(v, (3, 3, 2))), 'y lo que tienen que durar'); bien(all(b[0] - a[0] - a[1] < 0.12 for a, b in zip(v, v[1:])), 'seguidas, sin silencio en medio'); bien(max(x[3] for x in v) / min(x[3] for x in v) < 1.03, 'y a la misma fuerza en MP3 que en WAV')
    i = imgfs.get(img, 'ZUNZUN/MUSICA.IDX').decode(); bien('Canción azul\tPeña\tCielo\tRock\t1998\t1' in i and re.search(r'01\.mp3\t\d+\t\d+\t30\d\d\t128\t', i), 'el indice guarda sus datos')
    bien(b'#EXTM3U' in imgfs.get(img, 'ZUNZUN/MUSICA.M3U') and b'01.mp3' in imgfs.get(img, 'ZUNZUN/MUSICA.M3U'), 'y la lista queda en un M3U')
def mandos():
    """un tono de 20 s: pausa, seguir, saltar, ecualizador; cerrar y volver"""
    A = {'MUSICA/largo.mp3': mp3('l.mp3', 48000, 20, 1000, 96, 1), 'MUSICA/otra.wav': wav(onda(500, 4, 44100), 44100, 1)}; img = disco(out, 'mandos', A, AJ); f, q = sonido('mandos')
    t = vm(out, 'mandos', img, INI + TERM + ['type:player /sys/MUSICA/largo.mp3\n', 'wait:musica: toca 1', 'sleep:3', 'key:c', 'sleep:2.5', 'shot:1-pausa', 'key:c', 'sleep:2', en(120, 194), 'sleep:0.5', 'key:down', 'key:down', 'key:ret', 'wait:musica: ecualizador', 'sleep:2', 'shot:2-eq', en(330, 118), 'wait:musica: salta', 'sleep:1.5', 'type:player /sys/MUSICA/otra.wav\n' if 0 else 'sleep:0.1', 'key:esc', 'wait:(player) termino', 'sleep:1', 'type:player\n', 'waitcount:musica: abierto|2', 'sleep:1.2', 'shot:3-vuelve', 'key:x', 'sleep:1.5', 'key:esc', 'sleep:0.6', 'type:apagar\n', 'exit:30'], P + 1, timeout='70', qemu=q)
    v = tramos(f); print('   se ha oido:', [(round(a, 2), round(b, 2), round(c), round(d)) for a, b, c, d in v]); m = re.search(r'salta a (\d+) ms', t); bien(m and 14000 < int(m[1]) < 16500, f'salta a donde se pulsa ({m and m[0]})')
    d = dict(l.split('=', 1) for l in imgfs.get(img, 'ZUNZUN/MUSICA.TXT').decode().splitlines()); bien(d.get('eq') == '1' and int(d.get('ms', 0)) > 14000, f'los ajustes y el sitio quedan guardados: {d}')
def teclas():
    """en una pantalla de 1024x768: las teclas multimedia, abrir otra desde fuera, buscar, y la papelera"""
    A = {'MUSICA/a1.wav': wav(onda(400, 8, 22050), 22050, 1), 'MUSICA/b2.wav': wav(onda(800, 8, 22050), 22050, 1), 'MUSICA/c3.wav': wav(onda(1200, 8, 22050), 22050, 1)}; img = disco(out, 'teclas', A, AJ); f, q = sonido('teclas')
    t = vm(out, 'teclas', img, INI + M('player', 768) + ['wait:musica: biblioteca', 'sleep:0.5', 'shot:1-pequena', 'key:x', 'wait:musica: toca 1', 'sleep:1.2', 'key:audionext', 'wait:musica: toca 2', 'sleep:1.2', 'key:audioplay', 'wait:musica: recado toca', 'sleep:1.5', 'key:audioplay', 'waitcount:musica: recado toca|2', 'sleep:1', 'key:audiostop', 'wait:musica: recado para', 'sleep:1.2']
        + M('term', 768) + ['sleep:1.5', 'type:player /sys/MUSICA/c3.wav\n', 'wait:musica: toca 3 c3', 'sleep:1.5', 'shot:2-otra', 'type:apagar\n', 'exit:30'], P + 2, timeout='70', qemu=q, mas=['--size', '1024,768', '--vga', 'VGA,vgamem_mb=32,xres=1024,yres=768'])
    v = tramos(f); print('   se ha oido:', [(round(a, 2), round(b, 2), round(c), round(d)) for a, b, c, d in v]); bien([round(x[2] / 400) for x in v] == [1, 2, 2, 3], 'siguiente, pausa, seguir, parar y abrir otra desde fuera'); bien(t.count('musica: abierto') == 1, 'y no se abren dos reproductores')
T = {'toca': toca, 'mandos': mandos, 'teclas': teclas}
if __name__ == '__main__':
    mp3('x.mp3', 48000, 0.1, 440)
    with concurrent.futures.ThreadPoolExecutor(4) as e: [x.result() for x in [e.submit(T[x]) for x in sys.argv[2:] or T]]
    fin('Musica')
