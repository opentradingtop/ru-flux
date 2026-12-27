#!/usr/bin/env python3
"""Pone esta version en una memoria que ya lleva Ru Flux, SIN borrar nada: cambia el sistema (KERNEL.BIN, INITRD.BIN y el arranque) y
deja los archivos, los ajustes y los programas instalados como estaban (macOS).
  tools/actualizar-usb.sh /dev/diskN              con lo compilado en build/
  DE=carpeta tools/actualizar-usb.sh /dev/diskN   KERNEL.BIN e INITRD.BIN de otra carpeta; si dentro hay una carpeta FIRMWARE, sus
                                                  archivos (los programas de las tarjetas WiFi) van a ZUNZUN/FIRMWARE; y si
                                                  estan KERNEL32.BIN e INITRD32.BIN, se cambia tambien el sistema de 32 bits
  MAC=1 ... tools/actualizar-usb.sh /dev/diskN    ademas le cambia el formato por el que ensenan los Mac al arrancar, sin borrar nada
                                                  (tools/formato_mac.py). Las que ya lo llevan lo conservan sin pedirlo
IMAGEN=1 es para ensayar: el disco es una imagen conectada con hdiutil, que no necesita permisos.

El arranque BIOS no busca el sistema por su nombre: lleva apuntado en el sector 1 (el 34 con formato de Mac) donde empieza cada archivo y cuanto ocupa, y lo lee
del tiron. Asi que cada uno tiene que quedar en un solo trozo, y macOS, que empieza siempre por los huecos del principio, lo parte si no
caben. Aqui se mira en la tabla del disco cuanto suman los huecos que hay antes del primero donde cabe todo, se tapan mientras se copia,
y se comprueba en el propio disco antes de cambiar ningun nombre. Lo ultimo que cambia es el arranque: si algo falla antes, la memoria
sigue arrancando lo de siempre."""
import os, plistlib, re, socket, struct, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import formato_mac
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.environ['COPYFILE_DISABLE'] = '1'
DISCO = sys.argv[1] if len(sys.argv) == 2 else ''; DE = os.environ.get('DE', 'build'); IMAGEN = bool(os.environ.get('IMAGEN')); MAC = bool(os.environ.get('MAC')); MB = 1 << 20
def mal(q): sys.exit(f'ERROR: {q}')
def di(q): print(q, flush=True)
def orden(*a): return subprocess.run(a, capture_output=True, text=True)
def info(d): r = subprocess.run(['diskutil', 'info', '-plist', d], capture_output=True); return plistlib.loads(r.stdout) if r.returncode == 0 else {}
if not re.fullmatch(r'/dev/disk\d+', DISCO): print(orden('diskutil', 'list', 'external', 'physical').stdout); mal('uso: tools/actualizar-usb.sh /dev/diskN')
i = info(DISCO); CRUDO, VOL = DISCO.replace('/dev/', '/dev/r'), DISCO + 's1'
if IMAGEN and i.get('BusProtocol') != 'Disk Image': mal(f'{DISCO} no es una imagen')
if not IMAGEN and (i.get('BusProtocol') != 'USB' or i.get('Internal') is not False or not i.get('WholeDisk')): mal(f'{DISCO} no es una memoria USB')

def abre(modo):
    if IMAGEN: return os.open(CRUDO, modo)
    a, b = socket.socketpair(); p = subprocess.Popen(['/usr/libexec/authopen', '-stdoutpipe', '-o', str(modo), CRUDO], stdout=b); b.close()
    try: fds = socket.recv_fds(a, 1024, 1)[1]
    except OSError: fds = []
    p.wait(); a.close()
    que = 'leer el disco' if modo == os.O_RDONLY else 'escribir el arranque. El sistema nuevo ya esta copiado, pero la memoria esta a medias: repite la actualizacion'
    if not fds: mal(f'macOS no ha dado permiso, o el disco sigue ocupado (authopen acaba con {p.returncode}), para {que}')
    return fds[0]
def monta():
    for _ in range(10):
        p = info(VOL).get('MountPoint')
        if p: return p
        orden('diskutil', 'mount', VOL); time.sleep(0.5)
    mal('no se puede montar la memoria')
def suelta():
    """Que macOS suelte la memoria. Con formato de Mac son dos volumenes, y con cualquiera de ellos montado no deja escribir en el disco."""
    for _ in range(10):
        if not any(info(DISCO + s).get('MountPoint') for s in ('s1', 's2')): return
        orden('diskutil', 'unmountDisk', DISCO); time.sleep(1)
    mal('macOS no suelta la memoria: cierra lo que la este usando')

class Fat:
    """La particion, leida del disco sin pasar por macOS."""
    def __init__(s, fd):
        s.fd = fd; s.m = os.pread(fd, MB, 0); v = os.pread(fd, 512, 2048 * 512)
        s.gpt = s.m[512:520] == b'EFI PART'; s.dos = 34 * 512 if s.gpt else 512          # donde esta la segunda parte del arranque BIOS
        if s.m[510:512] != b'\x55\xAA' or s.m[s.dos:s.dos + 8] != b'ZZBOOT01': mal('no es una memoria de Ru Flux')
        if s.gpt and struct.unpack_from('<Q', s.m, 1024 + 32)[0] != 2048 or v[11:13] != b'\x00\x02': mal('la particion no tiene la forma esperada')
        if not s.gpt and s.m[450] not in (0x0B, 0x0C) or not s.gpt and struct.unpack_from('<I', s.m, 454)[0] != 2048: mal('la particion no tiene la forma esperada')
        s.spc = v[13]; res = struct.unpack_from('<H', v, 14)[0]; fz = struct.unpack_from('<I', v, 36)[0]; s.raiz = struct.unpack_from('<I', v, 44)[0]
        s.datos = 2048 + res + v[16] * fz; s.cs = s.spc * 512; s.n = (struct.unpack_from('<I', v, 32)[0] - (s.datos - 2048)) // s.spc + 2
        s.f = [x & 0x0FFFFFFF for x in struct.unpack(f'<{fz * 128}I', s.lee(2048 + res, fz * 512))][:s.n]
    def lee(s, sector, n):
        r = b''; n2 = (n + 511) // 512 * 512
        while len(r) < n2:
            t = os.pread(s.fd, min(4 * MB, n2 - len(r)), sector * 512 + len(r))
            if not t: mal('no se puede leer la memoria')
            r += t
        return r[:n]
    def sector(s, c): return s.datos + (c - 2) * s.spc
    def cadena(s, c):
        r = []
        while 2 <= c < 0x0FFFFFF8:
            if len(r) > s.n or c >= s.n: mal('la tabla del disco tiene una vuelta: pasale antes la Utilidad de Discos')
            r.append(c); c = s.f[c]
        return r
    def busca(s, carpeta, nombre):
        for c in s.cadena(carpeta):
            d = s.lee(s.sector(c), s.cs)
            for e in (d[k:k + 32] for k in range(0, s.cs, 32)):
                if e[0] == 0: return None
                if e[0] != 0xE5 and not e[11] & 8 and e[:11] == nombre:   # 8: la etiqueta del disco, que se puede llamar igual, y los nombres largos
                    return struct.unpack_from('<H', e, 20)[0] << 16 | struct.unpack_from('<H', e, 26)[0], struct.unpack_from('<I', e, 28)[0]
    def sistema(s, nombre):
        z = s.busca(s.raiz, b'ZUNZUN     '); return z and s.busca(z[0], nombre)
    def relleno(s, hacen_falta):
        """Cuantos bytes hay que tapar para que lo siguiente caiga en un hueco de ese tamano."""
        antes = 0; c = 2
        while c < s.n:
            if s.f[c]: c += 1; continue
            a = c
            while c < s.n and s.f[c] == 0: c += 1
            if (c - a) * s.cs >= hacen_falta: return antes * s.cs
            antes += c - a
        mal('no hay sitio seguido para el sistema en la memoria')
    def seguido(s, nombre, bueno):
        """El sector donde empieza, si va en un solo trozo y es identico; si no, por que no."""
        e = s.sistema(nombre)
        if not e or e[1] != len(bueno): return None, 'no esta'
        k = s.cadena(e[0]); trozos = 1 + sum(b != a + 1 for a, b in zip(k, k[1:]))
        if trozos > 1: return None, f'en {trozos} trozos'
        return (s.sector(k[0]), '') if s.lee(s.sector(k[0]), len(bueno)) == bueno else (None, 'no es identico')
def mira(fd, nombres):
    """Lee el disco hasta que macOS haya terminado de escribir."""
    for _ in range(8):
        time.sleep(1.5); f = Fat(fd); r = {n: f.seguido(n, b) for n, b in nombres.items()}
        if not any(x[1] in ('no esta', 'no es identico') for x in r.values()): break
    return f, r

def escribe(a, d):
    with open(a, 'wb') as f: f.write(d); f.flush(); os.fsync(f.fileno())
def borra(*a):
    for x in a:
        for y in (x, os.path.join(os.path.dirname(x), '._' + os.path.basename(x))):   # lo que apunta macOS aparte
            if os.path.exists(y): orden('chflags', 'nouchg', y); os.unlink(y)
kern, ird = (open(os.path.join(DE, n), 'rb').read() for n in ('KERNEL.BIN', 'INITRD.BIN')); boot, efi = (open('build/' + n, 'rb').read() for n in ('boot.bin', 'BOOTX64.EFI'))
if kern[:8] != b'ZUNKERN1' or ird[:4] != b'ZRD1' or boot[512:520] != b'ZZBOOT01' or len(boot) > MB: mal('los archivos nuevos no son un Ru Flux')
V = monta(); Z = os.path.join(V, 'ZUNZUN')
if not all(os.path.exists(os.path.join(Z, n)) for n in ('KERNEL.BIN', 'INITRD.BIN')): mal(f'en {DISCO} no hay un Ru Flux')
nuevos = {'INITRD': ird, 'KERNEL': kern}
if os.path.exists(os.path.join(DE, 'KERNEL32.BIN')):   # y el sistema de 32 bits, si viene; si no, el que lleve la memoria se queda como esta
    k32, i32 = (open(os.path.join(DE, n), 'rb').read() for n in ('KERNEL32.BIN', 'INITRD32.BIN'))
    if k32[:8] != b'ZUNKERN1' or i32[:4] != b'ZRD1': mal('el sistema de 32 bits nuevo no es el que tiene que ser')
    nuevos |= {'INITRD32': i32, 'KERNEL32': k32}
NEW = {f'{n:8}NEW'.encode(): b for n, b in nuevos.items()}; BIN = {f'{n:8}BIN'.encode(): b for n, b in nuevos.items()}
di(f'Memoria: {V}. macOS puede pedir tu contrasena para leer el disco.'); fd = abre(os.O_RDONLY)
hace_falta = sum(len(b) for b in nuevos.values()) + 4 * MB
SECTORES = i['TotalSize'] // 512; mac = MAC or Fat(fd).gpt; version = re.search(r'"(\d+\.\d+\.\d+)"', open('user/lib/version.h', encoding='utf8').read()).group(1)
def recorte():
    try: return formato_mac.recorta(Fat(fd).lee, SECTORES)
    except RuntimeError as x: mal(f'{x}. La memoria sigue con su sistema de antes')
if mac:
    try: vol = formato_mac.volumen(efi, version)          # antes de tocar nada, por si algo no sale
    except (RuntimeError, OSError) as x: mal(f'no se puede preparar el arranque de Mac: {x}')
    recorte()
borra(*(os.path.join(Z, n + '.NEW') for n in nuevos), *(os.path.join(Z, n + '.BIN.NEW') for n in nuevos), os.path.join(Z, 'HUECOS.TMP'))
for vez in range(5):
    suelta(); time.sleep(2); f = Fat(fd); tapa = f.relleno(hace_falta); V = monta(); Z = os.path.join(V, 'ZUNZUN'); H = os.path.join(Z, 'HUECOS.TMP')
    di(f'Copiando el sistema (tapando {tapa / MB:.1f} MB de huecos)...')
    try:
        if tapa:
            with open(H, 'wb') as h:
                for k in range(0, tapa, MB): h.write(bytes(min(MB, tapa - k)))
                h.flush(); os.fsync(h.fileno())
        for n, b in nuevos.items(): escribe(os.path.join(Z, n + '.NEW'), b)
    finally: borra(H)
    suelta(); f, r = mira(fd, NEW)
    if all(x[0] for x in r.values()): break
    di('  ha quedado ' + ', '.join(f'{n.decode()[:8].strip()} {x[1] or "bien"}' for n, x in r.items()) + ': se prueba otra vez')
    # lo copiado se queda ocupando su sitio mientras se prueba en otro
    Z = os.path.join(monta(), 'ZUNZUN'); [os.rename(os.path.join(Z, n + '.NEW'), os.path.join(Z, f'{n[0]}{n[-2:]}{vez}.OLD')) for n in nuevos]
else: mal('no hay manera de que quede seguido. La memoria sigue con su sistema de antes')
di('Cambiando el sistema...'); V = monta(); Z = os.path.join(V, 'ZUNZUN'); borra(*(os.path.join(Z, f'{n[0]}{n[-2:]}{k}.OLD') for n in nuevos for k in range(vez)))
# antes de cambiar nada: si esto falla, la memoria sigue como estaba
for n in sorted(os.listdir(os.path.join(DE, 'FIRMWARE'))) if os.path.isdir(os.path.join(DE, 'FIRMWARE')) else []:
    if n.startswith('.'): continue
    b = open(os.path.join(DE, 'FIRMWARE', n), 'rb').read(); d = os.path.join(Z, 'FIRMWARE'); p = os.path.join(d, n); os.makedirs(d, exist_ok=True)
    if os.path.exists(p) and open(p, 'rb').read() == b: continue
    escribe(p + '.NEW', b); orden('chflags', 'nouchg', p); os.replace(p + '.NEW', p); borra(p + '.NEW')
    for x in (os.path.join(d, '._' + n), os.path.join(Z, '._FIRMWARE')): os.path.exists(x) and os.unlink(x)   # lo que apunta macOS aparte
    if open(p, 'rb').read() != b: mal(f'{n} no ha quedado bien. La memoria sigue con su sistema de antes')
    di(f'FIRMWARE/{n}: copiado')
def cambia(nuevo, viejo): orden('chflags', 'nouchg', viejo); os.replace(nuevo, viejo); orden('chflags', 'uchg', viejo); borra(nuevo); a = os.path.join(os.path.dirname(viejo), '._' + os.path.basename(viejo)); os.path.exists(a) and os.unlink(a)
for n in nuevos: cambia(os.path.join(Z, n + '.NEW'), os.path.join(Z, n + '.BIN'))
e = os.path.join(V, 'EFI/BOOT/BOOTX64.EFI')
if open(e, 'rb').read() != efi: escribe(e[:-3] + 'NEW', efi); cambia(e[:-3] + 'NEW', e)
suelta(); f, r = mira(fd, BIN)
if not all(x[0] for x in r.values()): mal('el sistema nuevo no ha quedado bien: ' + str(r))
def donde(*nombres):
    c = []
    for n in nombres: s0 = r[f'{n:8}BIN'.encode()][0]; c += [s0, (len(nuevos[n]) + 511) // 512]; di(f'{n}.BIN: sector {s0}, {c[-1]} sectores, en un trozo e identico')
    return c
campos = donde('KERNEL', 'INITRD'); de32 = struct.pack('<IIII', *donde('KERNEL32', 'INITRD32')) if 'KERNEL32' in nuevos else None
cambios = []
if mac:
    cambios = recorte(); s, cola = formato_mac.primero(f.m, boot, de32 or f.m[f.dos + 24:f.dos + 40], campos, SECTORES, vol); cambios.append((SECTORES - formato_mac.COLA, cola)); di('Formato de Mac: reparto GUID y volumen de arranque de Apple.')
else:
    s = bytearray(f.m); s[:len(boot)] = boot; s[440:512] = f.m[440:512]         # la firma del disco y la tabla de particiones, como estaban
    struct.pack_into('<IIII', s, 520, *campos); s[536:552] = de32 or f.m[536:552]   # y el sistema de 32 bits, si lo lleva
cambios.append((0, bytes(s)))                                                   # el primer mega, lo ultimo: hasta entonces sigue el reparto de antes
di(f'Ajustando el arranque ({sum(a != b for a, b in zip(s, f.m))} bytes). macOS puede pedir tu contrasena otra vez.')
suelta(); w = abre(os.O_RDWR)
for sector, b in cambios:
    if os.pwrite(w, b, sector * 512) != len(b): mal('no se ha podido escribir el arranque: repite la actualizacion')
os.close(w); time.sleep(1)
for sector, b in cambios:
    if os.pread(fd, len(b), sector * 512) != b: mal('el arranque no ha quedado bien: repite la actualizacion')
os.close(fd); di('Actualizacion correcta.')
