#!/usr/bin/env python3
"""La camara USB, con una de mentira que manda imagenes conocidas: con USB 2 y USB 3 se comprueba cada punto de cada imagen, que los JPEG
llegan byte a byte, que con paquetes perdidos solo se pierden esas imagenes, que solo la enciende un programa a la vez, y que al
desenchufarla o al terminar a la fuerza quien la usa se apaga todo y se puede volver a encender.
Necesita un QEMU con la camara (tools/pruebas/camara/LEEME.md):  QEMU=.../qemu-system-x86_64 camara_test.py CARPETA [ehci xhci isight programa permiso video firefox]
Lo del video y lo de Firefox necesitan ademas el microfono de mentira, que oye un tono (RU_MICRO); Firefox, build/polen/FIREFOX.ZPK.
NUCLEOS=n (por defecto 2), VECES=n arranques de Firefox (por defecto 1), PUERTO=n, CAMARA=isight=2 (una de Apple que manda en UYVY).
isight: la de un MacBook Pro de 2009, a cada tamano, con los datos estropeados que da la de verdad."""
import http.server, os, re, shutil, struct, subprocess, sys, threading, urllib.parse, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.makedirs(out, exist_ok=True); E = os.environ.get; mal = 0; MAS = E('CAMARA', '') and E('CAMARA') + ','   # opciones de mas para la camara
if 'usb-camara' not in subprocess.run([E('QEMU', 'qemu-system-x86_64'), '-device', 'help'], capture_output=True, text=True).stdout: sys.exit('este QEMU no tiene la camara de mentira (tools/pruebas/camara/LEEME.md)')
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que, flush=True); mal += not ok
def suma(b):
    s = 2166136261
    for x in b: s = (s ^ x) * 16777619 & 0xFFFFFFFF
    return s
# doce imagenes JPEG distintas, hechas con lo que trae el Mac
fotos, con, tablas = [], [], b''
for k in range(12):
    w, h = 640, 480; filas = b''.join(b'\0' + bytes(v for x in range(w) for v in ((x * 2 + k * 20) & 255, (y * 3 + k * 9) & 255, (x ^ y) & 255)) for y in range(h))
    t = lambda n, d: struct.pack('>I', len(d)) + n + d + struct.pack('>I', zlib.crc32(n + d)); f = os.path.join(out, f'f{k}')
    open(f + '.png', 'wb').write(b'\x89PNG\r\n\x1a\n' + t(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + t(b'IDAT', zlib.compress(filas, 1)) + t(b'IEND', b''))
    subprocess.run(['sips', '-s', 'format', 'jpeg', '-s', 'formatOptions', '60', f + '.png', '--out', f + '.jpg'], capture_output=True, check=True); d = open(f + '.jpg', 'rb').read(); p = 2; j = d[:2]
    while d[p + 1] != 0xDA:   # sin las tablas de Huffman, como las mandan muchas camaras: son las de la norma
        n = 2 + (d[p + 2] << 8 | d[p + 3]); es = d[p + 1] == 0xC4; tablas += d[p:p + n] if es and k == 0 else b''; j += b'' if es else d[p:p + n]; p += n
    fotos.append(j + d[p:]); con.append((j, d[p:]))
open(os.path.join(out, 'fotos.mjpeg'), 'wb').write(b''.join(fotos)); buenas = {f'{len(j)} {suma(j):08x}': i for i, j in enumerate(fotos)}
subprocess.run(['make', 'build/pru/camara'], check=True, stdout=subprocess.DEVNULL)
rd = os.path.join(out, 'rd'); shutil.rmtree(rd, ignore_errors=True); shutil.copytree('build/rd', rd); shutil.copy('build/pru/camara', rd + '/camprueba'); ini, img = os.path.join(out, 'INITRD.BIN'), os.path.join(out, 'camara.img')
subprocess.run([sys.executable, '-I', 'tools/mkinitrd.py', ini, rd, 'user/res', 'build/inst', 'build/textos'], check=True, stdout=subprocess.DEVNULL)
subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', ini, 'docs/LEEME.TXT', img, '--disk-bytes', str(256 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, 256 << 20)
imgfs.put(img, {'ZUNZUN/PERMISOS-RED.TXT': 'cam:camprueba=1\n', 'camara': open('build/pru/camara', 'rb').read()})
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; F = 6; y0 = min(42 + F * 28, MH - 6 - 9 * 28); fy = MY + 42 + 28 * F + 14; ay = MY + y0 + 28 * 2 + 14
TERM = ['click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:2', 'click:400,300', 'sleep:0.3']
ROTO = r'PANICO|panic|excepcion|fallo de pagina|no contesta|ya estaban libres|se ha parado'
MANDO = {'ehci': '-device usb-ehci,id=x', 'xhci': '-device qemu-xhci,id=x', 'nec': '-device nec-usb-xhci,id=x'}
def vm(nombre, mando, camara, *pasos, mas={}):
    d = os.path.join(out, nombre); c = os.path.join(out, 'usar.img'); shutil.copy(img, c); mas and imgfs.put(c, mas)
    q = f'-smp {E("NUCLEOS", "2")} {MANDO[mando]} -device usb-camara,id=c1,bus=x.0,{MAS}{camara}jpeg={out}/fotos.mjpeg'
    r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--img', c, '--out', d, '--mem', '1024', '--timeout', '90', '--port', E('PUERTO', '4891'), '--qemu=' + q, 'wait:escritorio listo', 'wait:vfs: /sys', 'wait:camara video0', 'sleep:1', *TERM, *pasos], capture_output=True, text=True)
    return r.stdout, open(os.path.join(d, 'serial-bios.log'), errors='replace').read()
def fines(t): return [dict(zip(('van', 'de', 'mal', 'ritmo', 'fallo', 'otra', 'enc', 'luego', 'apagar'), [float(x) for x in m])) for m in re.findall(r'FIN camara: (\d+) imagenes de (\d+), (\d+) mal, ([\d.]+) por segundo, fallo (-?\d+), otra vez (-?\d+), encendidas (\d+) y (\d+), apagar (-?\d+)', t)]
def limpio(f): return f['mal'] == 0 and f['fallo'] == 0 and f['otra'] == -16 and (f['enc'], f['luego'], f['apagar']) == (1, 0, 0)
for m in [x for x in sys.argv[2:] or ['ehci', 'xhci'] if x not in ('isight', 'programa', 'permiso', 'video', 'firefox')]:
    def corre(*a): return [f'type:camprueba {a[0]}\n', f'waitcount:FIN camara|{a[1]}', 'sleep:0.3']
    o, t = vm(m + '-bien', m, '', *corre('4 0 640 480 333333', 1), *corre('4 0 640 480 666666', 2), *corre('4 0 1280 720 1000000', 3), *corre('4 1 640 480 333333', 4), *corre('2 0 640 480 333333', 5), 'shot:fin'); f = fines(t)
    for x in re.findall(r'\[prueba\] (?:FIN|la imagen|imagen).*|camara video0: .*', t): print('   ', x)
    mira(f'{m}: cinco veces encendida y apagada, sin nada raro', len(f) == 5 and all(map(limpio, f)) and not re.search(ROTO, t))
    for k, (que, r) in enumerate((('YUY2 de 640x480 a 30', 30), ('YUY2 de 640x480 a 15', 15), ('YUY2 de 1280x720 a 10', 10))):
        if k < len(f): mira(f'{m}: {que}: {f[k]["van"]:.0f} imagenes exactas de {f[k]["de"]:.0f}, {f[k]["ritmo"]} por segundo', f[k]['van'] > 5 and f[k]['mal'] == 0 and f[k]['van'] > 0.9 * f[k]['de'])
    j = re.findall(r'\[prueba\] jpeg (\d+ \w{8})', t); ord_ = [buenas.get(x, -1) for x in j]; mira(f'{m}: JPEG: {len(j)} imagenes identicas y en orden', len(j) > 20 and -1 not in ord_ and sum((b - a) % 12 == 1 for a, b in zip(ord_, ord_[1:])) > 0.9 * (len(j) - 1))
    o, t = vm(m + '-fallos', m, 'fallos=4000,', *corre('6 0 640 480 333333', 1), *corre('6 1 640 480 333333', 2)); f = fines(t)
    for x in re.findall(r'\[prueba\] (?:FIN|la imagen|imagen).*|camara video0: apagada.*', t): print('   ', x)
    j = re.findall(r'\[prueba\] jpeg (\d+ \w{8})', t); mira(f'{m}: con paquetes perdidos, las que llegan estan enteras', len(f) == 2 and all(map(limpio, f)) and f[0]['van'] > 5 and len(j) > 20 and all(x in buenas for x in j) and sum(int(x) for x in re.findall(r'y (\d+) estropeadas', t)) > 3 and not re.search(ROTO, t))
    log = os.path.join(out, m + '-quitar', 'serial-bios.log')
    o, t = vm(m + '-quitar', m, '', 'type:camprueba 60 0 640 480 333333\n', 'wait:encender: 1', 'sleep:1.5', 'hmp:device_del c1', 'wait:FIN camara', 'wait:desenchufado', 'sleep:0.5', f'hmp:device_add usb-camara,id=c2,bus=x.0,{MAS}jpeg={out}/fotos.mjpeg', 'waitcount:usb: camara video0|2', 'sleep:0.5',
        *corre('2 0 640 480 333333', 2), 'type:camprueba 60 0 640 480 333333\n', 'waitcount:encender: 1|3', 'sleep:1', 'type:kill ', f'typefrom:{log}|proceso (\\d+): /rd/bin/camprueba', 'type:\n', 'waitcount:(camprueba) termino|3', 'sleep:0.5', *corre('2 1 640 480 333333', 3)); f = fines(t)
    for x in re.findall(r'\[prueba\] (?:FIN|la imagen|imagen).*|camara video0: apagada.*', t): print('   ', x)
    mira(f'{m}: desenchufada en marcha, y otra vez', len(f) == 3 and f[0]['fallo'] == -5 and f[0]['mal'] == 0 and limpio(f[1]) and f[1]['van'] > 10 and not re.search(ROTO, t)); mira(f'{m}: terminar a la fuerza a quien la usa la apaga', t.count('camara video0: apagada') == 4 and len(f) == 3 and limpio(f[2]) and f[2]['van'] > 10)
    if mal: print(o[-600:], t[-900:])
if 'isight' in sys.argv[2:]:
    MAS, antes = 'isight=1,', MAS; P = [(w, h, r) for w, h in ((640, 480), (352, 288), (320, 240), (176, 144), (160, 120)) for r in (333333,)] + [(640, 480, 666667)]
    for m in ('ehci', 'xhci'):
        o, t = vm(m + '-isight', m, '', *[p for i, (w, h, r) in enumerate(P) for p in (f'type:camprueba 2 0 {w} {h} {r}\n', f'waitcount:FIN camara|{i + 1}', 'sleep:0.3')]); f = fines(t)
        for x in re.findall(r'camara video0: enc.*|.*formato que no se entiende.*', t): print('   ', x)
        mira(f'isight {m}: sus cinco tamanos, y a 15, con todas las imagenes exactas: {[int(x["van"]) for x in f]}', len(f) == 6 and all(limpio(x) and x['van'] > 5 and x['van'] > 0.9 * x['de'] for x in f) and not re.search(ROTO, t) and all(f'de {w}x{h}, {10000000 // r} por segundo' in t for w, h, r in P))
        if mal: print(o[-600:], t[-900:])
    MAS = antes
# el programa: verse, hacer fotos, cambiar de tamano, esperar a que otro la deje, y desenchufar y enchufar con la ventana abierta
def puntos(png):
    f = os.path.join(out, 'foto.png'); open(f, 'wb').write(png); subprocess.run(['sips', '-s', 'format', 'bmp', f, '--out', f + '.bmp'], capture_output=True, check=True); b = open(f + '.bmp', 'rb').read()
    o, w, h, bits = struct.unpack_from('<I', b, 10)[0], *struct.unpack_from('<ii', b, 18), struct.unpack_from('<H', b, 28)[0]; n = bits // 8; paso = (w * n + 3) & ~3
    return w, abs(h), lambda x, y: tuple(b[o + (y if h < 0 else h - 1 - y) * paso + x * n:][:3][::-1])
BARRAS = [(255, 255, 255), (255, 255, 0), (0, 255, 255), (0, 255, 0), (255, 0, 255), (255, 0, 0), (0, 0, 255), (0, 0, 0)]
def foto(t, k):
    r = re.findall(r'foto guardada /sys/(\S+)', t)
    return (r[k], imgfs.get(os.path.join(out, 'usar.img'), r[k])) if k < len(r) else ('', b'')
def barras(d, w, h):
    if not d: return False
    a, b, p = puntos(d); return (a, b) == (w, h) and all(max(abs(x - y) for x, y in zip(p(w * k // 8 + w // 16, 20), c)) < 6 for k, c in enumerate(BARRAS))
TAMANO, GRABAR = 'click:300,708', 'click:310,668'; m = 'ehci'; V = 'camara: Viendo '
partes = sys.argv[2:] or ['programa', 'video']
if 'programa' in partes:
    o, t = vm('programa', m, '', 'type:camprueba 4 0 640 480 333333\n', 'wait:encender: 1', 'type:camara\n', 'wait:camara: Ocupada', 'sleep:0.5', 'shot:ocupada', 'wait:FIN camara', f'wait:{V}640x480 formato 0, imagen 1', 'sleep:2.2', 'shot:viendo', 'key:spc', 'waitcount:camara: foto|1', 'sleep:0.7', 'shot:foto',
        TAMANO, f'wait:{V}1280x720 formato 0, imagen 1', 'sleep:2.2', 'shot:grande', 'key:spc', 'waitcount:camara: foto|2', 'sleep:0.5', 'hmp:device_del c1', 'wait:camara: Ninguna', 'sleep:0.5', 'shot:ninguna', f'hmp:device_add usb-camara,id=c2,bus=x.0,{MAS}jpeg={out}/fotos.mjpeg', f'waitcount:{V}1280x720 formato 0, imagen 1|2', 'sleep:2.5', 'shot:otra',
        'key:alt-f4', 'wait:aviso de camara: 0', 'click:400,300', 'sleep:0.5', 'type:camara jpeg\n', f'wait:{V}640x480 formato 1, imagen 1', 'sleep:2', 'shot:jpeg', 'key:spc', 'waitcount:camara: foto|3', 'sleep:0.5', 'key:alt-f4', 'sleep:2.5', 'type:apagar\n', 'exit:30')
    for x in re.findall(r'\[prueba\] (?:camara: .*|aviso de .*)|camara video0: .*', t): print('   ', x)
    mira('programa: espera a que la dejen libre, la ve, cambia de tamano y se recupera al desenchufarla', 'FALLO' not in o and not re.search(ROTO, t)); mira('programa: aviso en la barra solo mientras esta encendida', t.count('aviso de camara: 1') == t.count('aviso de camara: 0') >= 2)
    n1, f1 = foto(t, 0); n2, f2 = foto(t, 1); n3, f3 = foto(t, 2); mira(f'programa: fotos del derecho y con sus colores ({n1}, {n2})', barras(f1, 640, 480) and barras(f2, 1280, 720))
    mira(f'programa: foto en JPEG, completada con sus tablas ({n3})', n3.endswith('.jpg') and f3 in [a + tablas + b for a, b in con])
    if 'FALLO' in o: print(o[-900:])
# el permiso: los programas que no son para eso lo piden una vez; la regla vale hasta que se quite, y no sirve llamarse como uno del sistema
if 'permiso' in partes:
    NO, SI = 'click:860,470', 'click:590,470'; P = 'type:camprueba 1 0 640 480 333333\n'
    o, t = vm('permiso', m, '', P, 'wait:guardia pregunta: cam:camprueba', 'sleep:1', 'shot:pregunta', NO, 'waitcount:(camprueba) termino|1', 'sleep:0.5', P, 'waitcount:(camprueba) termino|2', 'sleep:0.5',
        'type:camprueba @1 0 640 480 333333\n', 'wait:guardia pregunta: cam:~camara', 'sleep:1', 'shot:impostor', NO, 'waitcount:(camara) termino|1', 'sleep:0.5',
        'type:camara\n', f'wait:{V}640x480 formato 0, imagen 1', 'sleep:0.5', 'key:alt-f4', 'sleep:0.5', 'click:400,300', 'type:config\n', 'sleep:2', 'click:200,473', 'sleep:1', 'move:700,300', 'wheel:-9', 'sleep:1', 'shot:ajustes', mas={'ZUNZUN/PERMISOS-RED.TXT': 'cam:grabadora=1\n'})
    for x in re.findall(r'guardia: .*|\[prueba\] (?:guardia .*|encender.*)', t): print('   ', x)
    e = [int(x) for x in re.findall(r'encender: (-?\d+)', t)]; mira('permiso: se pregunta una vez y se respeta', e[:2] == [-13, -13] and t.count('guardia pregunta: cam:camprueba') == 1); mira('permiso: uno de la memoria que se llama como la Camara tiene que pedirlo, y la de verdad no', t.count('guardia pregunta: cam:~camara') == 1 and e[2:] == [-13] and 'guardia pregunta: cam:camara' not in t)
    if mal: print(o[-600:])
# grabar video con el sonido del microfono, que aqui oye un tono de 440 Hz con el lado derecho del reves: de no arreglarlo se anularian
def avi(d):
    if d[:4] != b'RIFF' or d[8:12] != b'AVI ': return [], b'', 0
    ritmo, p = round(1e6 / struct.unpack_from('<I', d, 32)[0]), 324; im, son = [], b''
    while d[p:p + 4] in (b'00dc', b'01wb'):
        n = struct.unpack_from('<I', d, p + 4)[0]; b = d[p + 8:p + 8 + n]; son += b if d[p:p + 4] == b'01wb' else b''; im += [b] if d[p:p + 4] == b'00dc' else []; p += 8 + n + (n & 1)
    return im, son, ritmo
def tono(pcm, lados):   # frecuencia y fuerza, sin el principio ni el final
    x = struct.unpack(f'<{len(pcm) // 2}h', pcm[:len(pcm) & ~1])[::lados]; x = x[len(x) // 4:len(x) * 3 // 4]
    return (sum((a < 0) != (b < 0) for a, b in zip(x, x[1:])) * 48000 / 2 / max(1, len(x)), max(map(abs, x), default=0))
def se_ve(j, f):   # las barras del derecho: la primera blanca y la ultima negra
    open(f, 'wb').write(j); subprocess.run(['sips', '-s', 'format', 'png', f, '--out', f + '.png'], capture_output=True, check=True); a, b, p = puntos(open(f + '.png', 'rb').read())
    return (a, b) == (640, 480) and all(max(abs(x - y) for x, y in zip(p(640 * k // 8 + 40, 20), c)) < 24 for k, c in enumerate(BARRAS))
SON = ' -audiodev none,id=au -device intel-hda -device hda-duplex,audiodev=au'
if {'video', 'firefox'} & set(partes) and b'RU_MICRO' not in open(shutil.which(E('QEMU', 'qemu-system-x86_64')), 'rb').read(): sys.exit('este QEMU no tiene el microfono de mentira (tools/pruebas/camara/LEEME.md)')
if 'video' in partes:
    os.environ['RU_MICRO'] = '440i'; MANDO['ehci'] += SON
    o, t = vm('video', m, '', 'type:camara\n', f'wait:{V}640x480 formato 0, imagen 1', 'sleep:2', GRABAR, 'wait:camara: grabando', 'sleep:5', 'shot:grabando', TAMANO, 'sleep:0.5', GRABAR, 'wait:camara: video de', 'sleep:0.5', 'shot:guardado',
        # a la vez, la Grabadora: los dos oyen todo, y al cerrar uno el otro sigue
        'click:170,64', 'sleep:0.3', 'type:grabadora\n', 'sleep:2', 'key:spc', 'wait:grabacion iniciada', 'sleep:2', 'shot:dos', 'click:350,782', 'sleep:0.5', 'key:alt-f4', 'wait:aviso de camara: 0', 'sleep:2', 'click:520,782', 'sleep:0.5', 'key:spc', 'wait:grabacion guardada', 'wait:aviso de microfono: 0', 'key:alt-f4', 'sleep:0.5',
        'click:170,64', 'sleep:0.3', 'type:camara jpeg\n', f'wait:{V}640x480 formato 1, imagen 1', 'sleep:1.5', 'key:v', 'waitcount:camara: grabando|2', 'sleep:3', 'hmp:device_del c1', 'waitcount:camara: video de|2', 'sleep:0.5', 'shot:quitada', 'key:alt-f4', 'sleep:1', 'type:apagar\n', 'exit:30')
    for x in re.findall(r'\[prueba\] (?:camara: .*|aviso de .*|grabacion .*)|camara video0: .*|microfono: .*', t): print('   ', x)
    v = [(n, avi(imgfs.get(os.path.join(out, 'usar.img'), n))) for n in re.findall(r'grabando /sys/(\S+) a \d+, sonido true, true', t)]; mira('video: dos grabados, sin nada raro', len(v) == 2 and 'FALLO' not in o and not re.search(ROTO, t)); mira('microfono: los lados al reves se notan', 'van al reves; se arregla' in t)
    for k, (n, (im, son, ritmo)) in enumerate(v):
        s = len(im) / max(1, ritmo); vivas = [x for x in im if x]; f, a = tono(son, 1); mira(f'video: {n}: {len(im)} imagenes a {ritmo} ({len(im) - len(vivas)} repetidas), {s:.1f} s, y {len(son) / 96000:.1f} s de sonido a {f:.0f} Hz', s > 2 and abs(s - len(son) / 96000) < 0.3 and im[0] != b'' and len(vivas) > 10 and abs(f - 440) < 5 and 3000 < a < 12000)
        mira('video: del derecho y con sus colores' if k == 0 else 'video: los JPEG de la camara, tal cual', se_ve(vivas[0], os.path.join(out, 'cuadro.jpg')) if k == 0 else all(x in [a + tablas + b for a, b in con] for x in vivas))
    w = re.findall(r'grabacion iniciada wav', t); n = [x for x in imgfs.ls(os.path.join(out, 'usar.img'), 'DOCS/GRABACIONES') if x.lower().startswith('voz')] if w else []; b = imgfs.get(os.path.join(out, 'usar.img'), 'DOCS/GRABACIONES/' + n[0])[44:] if n else b''; f, a = tono(b, 2)
    mira(f'microfono: la Grabadora oye lo mismo a la vez y despues ({len(b) / 192000:.1f} s a {f:.0f} Hz)', len(b) > 3 * 192000 and abs(f - 440) < 5 and 3000 < a < 12000); mira('microfono: aviso en la barra solo mientras alguien escucha', t.count('aviso de microfono: 1') == t.count('aviso de microfono: 0') == 2 and t.count('microfono: encendido') == t.count('microfono: apagado'))
    if 'FALLO' in o: print(o[-900:])
# Firefox: una pagina que pide la camara y el microfono, los mira, los graba y se llama a si misma; cuenta lo que ve por la red
if 'firefox' in partes:
    visto = os.path.join(out, 'visto.txt'); os.environ['RU_MICRO'] = '440'
    class Oye(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a): pass
        def do_GET(self):
            p = urllib.parse.unquote(self.path)
            if p.startswith('/r/'): open(visto, 'a', encoding='utf-8').write(p[3:] + '\n')
            self.send_response(200); self.send_header('Content-Length', '2'); self.end_headers(); self.wfile.write(b'ok')
    sv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Oye); threading.Thread(target=sv.serve_forever, daemon=True).start(); grande = os.path.join(out, 'firefox.img')
    subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', 'build/INITRD.BIN', 'docs/LEEME.TXT', grande, '--disk-bytes', str(700 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(grande, 700 << 20)
    imgfs.put(grande, {'PROGRAMAS/FIREFOX.ZPK': open('build/polen/FIREFOX.ZPK', 'rb').read(), 'ZUNZUN/POLEN/.x': '', 'DOCS/Web apps/camara.html': open('tools/pruebas/camara/pagina.html', encoding='utf-8').read().replace('@DI@', f'http://10.0.2.2:{sv.server_port}/r/')})
    for k in range(int(E('VECES', '1'))):
        open(visto, 'w').close(); c = os.path.join(out, 'usar.img'); shutil.copy(grande, c); d = os.path.join(out, f'firefox{k}'); q = f'-smp {E("NUCLEOS", "2")} {MANDO["ehci"].split(" -audiodev")[0]} -device usb-camara,id=c1,bus=x.0,jpeg={out}/fotos.mjpeg{SON}'
        subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--img', c, '--out', d, '--mem', '3072', '--timeout', '300', '--port', E('PUERTO', '4891'), '--qemu=' + q, 'wait:escritorio listo', 'wait:vfs: /sys', 'wait:camara video0', 'sleep:1', *[p.replace(f'350,{ay}', f'350,{ay - 28}') for p in TERM], 'type:polen /sys/DOCS/Web apps/camara.html\n', 'wait:guardia pregunta: zpk.firefox', 'wait:js: abierta Camara', 'sleep:3', 'click:590,470',
            f'waitfile:{visto}|LISTO', 'sleep:1', 'click:100,140', 'wait:guardia pregunta: cam:zpk.firefox', 'sleep:1', 'shot:camara', 'click:590,470', 'sleep:5', 'shot:pide', 'click:609,501', 'wait:guardia pregunta: mic:zpk.firefox', 'sleep:1', 'shot:microfono', 'click:590,470', f'waitfile:{visto}|COLGADO', 'sleep:2', 'shot:fin'], capture_output=True, text=True)
        v = dict(l.split(' ', 1) for l in open(visto, encoding='utf-8').read().splitlines() if ' ' in l); t = open(os.path.join(d, 'serial-bios.log'), errors='replace').read(); print('   ', v)
        ve = lambda x, w: re.match(w + r' 111 110 011 010 101 100 001 000 a (\d+)', v.get(x, '')); oye = lambda x: re.match(r'(\d+) Hz -(\d+)', v.get(x, ''))
        mira('firefox: encuentra la camara y el microfono', v.get('APARATOS') == 'audioinput videoinput'); mira('firefox: se ve, con sus colores', bool((r := ve('CAMARA', '640x480')) and int(r[1]) > 10)); mira('firefox: se oye el tono', bool((r := oye('MICRO')) and abs(int(r[1]) - 440) < 8 and int(r[2]) < 50))
        mira('firefox: graba video', int((v.get('GRABA', '') + ' 0').split()[-2] if v.get('GRABA') else 0) > 10000); mira('firefox: la llamada conecta, y la imagen y el tono llegan al otro lado', v.get('LLAMADA') == 'connected' and bool(ve('LLEGA', r'\d+x\d+')) and bool((r := re.match(r'OYE (\d+) Hz', v.get('SE', ''))) and abs(int(r[1]) - 440) < 8))
        mira('firefox: al colgar se apagan, y el aviso con ellos', 'MAL' not in v and not re.search(ROTO, t) and all(t.count(f'aviso de {x}: 1') == t.count(f'aviso de {x}: 0') >= 1 for x in ('camara', 'microfono')))
print('todo bien' if not mal else f'{mal} fallos'); sys.exit(mal > 0)
