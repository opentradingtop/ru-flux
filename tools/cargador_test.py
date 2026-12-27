#!/usr/bin/env python3
"""El cargador EFI: que lea el sistema directamente del disco, este como este (seguido, a trozos desordenados, con sectores de 4096 bytes, en otra
particion del mismo disco), que se apane si el firmware no admite lecturas grandes, que
si no puede lo haga con el firmware, y que mientras tanto se vea la barra. Y, con el USB de un Mac viejo (0,25 MB por segundo), que solo traiga el nucleo y lo demas lo lea
el sistema con su controlador; que con la T lo cargue todo; que si la memoria no aparece lo diga y siga al volver; y que un disco interno lento no cuente.
Uso:  cargador_test.py CARPETA [seguido trozos sectores aparte poco firmware lento mac tecla noesta sata]     PUERTO=n (por defecto 4971)"""
import os, random, re, shutil, struct, subprocess, sys, zlib
out = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.makedirs(out, exist_ok=True); mal = 0
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que, flush=True); mal += not ok
class Fat:
    """Lo justo de FAT32 para mover de sitio los trozos de un archivo."""
    def __init__(s, img, ini):
        s.f = open(img, 'r+b'); s.ini = ini; b = s.lee(0, 512); s.ss, s.por, s.res, s.nf = struct.unpack_from('<HBHB', b, 11); s.fz, = struct.unpack_from('<I', b, 36); s.raiz, = struct.unpack_from('<I', b, 44); s.grupo = s.ss * s.por
        s.fat = bytearray(s.lee(s.res * s.ss, s.fz * s.ss)); s.datos = (s.res + s.nf * s.fz) * s.ss
    def lee(s, o, n): s.f.seek(s.ini + o); return s.f.read(n)
    def pon(s, o, b): s.f.seek(s.ini + o); s.f.write(b)
    def de(s, c): return struct.unpack_from('<I', s.fat, c * 4)[0] & 0xFFFFFFF
    def cadena(s, c):
        l = []
        while 2 <= c < 0xFFFFFF8: l.append(c); c = s.de(c)
        return l
    def busca(s, carpeta, nombre):
        for c in s.cadena(carpeta):
            b = s.lee(s.datos + (c - 2) * s.grupo, s.grupo)
            for o in range(0, len(b), 32):
                if b[o:o + 11] == nombre and not b[o + 11] & 8: return struct.unpack_from('<H', b, o + 20)[0] << 16 | struct.unpack_from('<H', b, o + 26)[0], s.datos + (c - 2) * s.grupo + o
    def desordena(s, ruta, cada, azar):
        c = s.raiz
        for n in ruta: c, donde = s.busca(c, n)
        l = s.cadena(c); trozos = [l[i:i + cada] for i in range(0, len(l), cada)]; cola = trozos.pop(); orden = trozos[:]; azar.shuffle(orden)
        datos = {x: s.lee(s.datos + (t[0] - 2) * s.grupo, len(t) * s.grupo) for x, t in enumerate(trozos)}      # los trozos son seguidos: asi los deja mkimage
        for x, t in enumerate(orden): s.pon(s.datos + (t[0] - 2) * s.grupo, datos[x])
        nueva = [y for t in orden for y in t] + cola
        for a, b in zip(nueva, nueva[1:]): struct.pack_into('<I', s.fat, a * 4, b)
        for k in range(s.nf): s.pon((s.res + k * s.fz) * s.ss, s.fat)
        e = bytearray(s.lee(donde, 32)); struct.pack_into('<H', e, 20, nueva[0] >> 16); struct.pack_into('<H', e, 26, nueva[0] & 0xFFFF); s.pon(donde, e); s.f.flush(); return len(orden)
def png(f):
    b = open(f, 'rb').read(); w, h = struct.unpack('>II', b[16:24]); n = 3 if b[25] == 2 else 4; d = b''; o = 8
    while o < len(b): l, = struct.unpack('>I', b[o:o + 4]); d += b[o + 8:o + 8 + l] if b[o + 4:o + 8] == b'IDAT' else b''; o += 12 + l
    d = zlib.decompress(d); filas = []; a = bytearray(w * n)
    for y in range(h):
        t = d[y * (w * n + 1)]; r = bytearray(d[y * (w * n + 1) + 1:(y + 1) * (w * n + 1)])
        for i in range(len(r)):
            iz = r[i - n] if i >= n else 0; ar = a[i]; di = a[i - n] if i >= n else 0
            if t == 1: r[i] = r[i] + iz & 255
            elif t == 2: r[i] = r[i] + ar & 255
            elif t == 3: r[i] = r[i] + (iz + ar >> 1) & 255
            elif t == 4: p = iz + ar - di; x = min((abs(p - iz), 0, iz), (abs(p - ar), 1, ar), (abs(p - di), 2, di)); r[i] = r[i] + x[2] & 255
        filas.append(r); a = r
    return w, h, n, filas
FRENO = {'lento': 3000000, 'mac': 260000, 'tecla': 1500000, 'noesta': 700000, 'sata': 1500000}; LIBRE = ['wait:Ru Flux', 'wait:arrancando', 'hmp:block_set_io_throttle st 0 0 0 0 0 0']
def una(n, k, prepara=None, disco='-device usb-ehci,id=e -device usb-storage,bus=e.0,drive=st,bootindex=0', pasos=(), arranca=True, quiere='del disco'):
    o = os.path.join(out, n); shutil.rmtree(o, ignore_errors=True); os.makedirs(o); img = os.path.join(o, 's.img'); shutil.copy('build/zunzun.img', img)
    if prepara: prepara(img)
    q = f'-machine q35 -smbios type=1,manufacturer=Apple\\ Inc.,product=MacBookPro5,,4 -drive if=none,id=st,format=raw,file={img}{f",throttling.bps-read={FRENO[n]}" if n in FRENO else ""} {disco}'
    r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'uefi', '--no-disk', '--no-login', '--out', o, '--timeout', '100', '--port', str(int(os.environ.get('PUERTO', '4971')) + k), '--qemu=' + q, *(p.replace('IMAGEN', img) for p in pasos), 'wait:cargador: empieza'] + (['wait:vfs: /sys', 'wait:pantalla de inicio'] if arranca else ['wait:sistema listo']), capture_output=True, text=True)
    open(os.path.join(o, 'pasos.txt'), 'w').write(r.stdout + r.stderr); t = open(os.path.join(o, 'serial-uefi.log'), errors='replace').read(); os.remove(img)
    x = re.search(r'cargador: .*', t); return n, 'FALLO' not in r.stdout and not re.search('PANICO|panic', t) and x is not None and quiere in x.group(0), x.group(0).strip() if x else 'el nucleo no llega a arrancar'
def cargador(img, marca):
    """Pone en la imagen un cargador compilado con una marca de prueba."""
    d = os.path.join(out, marca.lower()); os.makedirs(d, exist_ok=True); efi = os.path.join(d, 'BOOTX64.EFI')
    subprocess.run(f'clang -target x86_64-unknown-windows -std=gnu11 -O2 -D{marca} -w -ffreestanding -fno-builtin -fshort-wchar -mno-red-zone -mno-stack-arg-probe -fno-stack-protector -c boot/uefi.c -o {d}/u.obj && lld-link /nologo /subsystem:efi_application /entry:efi_main /nodefaultlib /out:{efi} {d}/u.obj', shell=True, check=True, env={**os.environ, 'PATH': '/opt/homebrew/opt/llvm/bin:/opt/homebrew/opt/lld/bin:/opt/homebrew/bin:' + os.environ['PATH']})
    f = Fat(img, INI); c = f.raiz
    for n in (b'EFI        ', b'BOOT       ', b'BOOTX64 EFI'): c, donde = f.busca(c, n)
    b = open(efi, 'rb').read(); l = f.cadena(c); assert len(b) <= len(l) * f.grupo, 'el cargador de prueba no cabe donde el otro'
    f.pon(f.datos + (c - 2) * f.grupo, b.ljust(len(l) * f.grupo, b'\0')); e = bytearray(f.lee(donde, 32)); struct.pack_into('<I', e, 28, len(b)); f.pon(donde, e); f.f.close()
INI = struct.unpack_from('<I', open('build/zunzun.img', 'rb').read(512), 454)[0] * 512
def trozos(img):
    f = Fat(img, INI); a = random.Random(5); n = f.desordena((b'ZUNZUN     ', b'INITRD  BIN'), 37, a), f.desordena((b'ZUNZUN     ', b'KERNEL  BIN'), 3, a); f.f.close(); print('    trozos:', *n)
def sectores(img):
    """Un disco de sectores de 4096 bytes, con el mismo contenido. El nucleo lo llega a leer o no: lo que se mira es el cargador."""
    t = {}; f = Fat(img, INI)
    for r in ((b'EFI        ', b'BOOT       ', b'BOOTX64 EFI'), (b'ZUNZUN     ', b'KERNEL  BIN'), (b'ZUNZUN     ', b'INITRD  BIN')):
        c = f.raiz
        for n in r: c, donde = f.busca(c, n)
        l = f.cadena(c); m, = struct.unpack_from('<I', f.lee(donde, 32), 28); t[r] = f.lee(f.datos + (c - 2) * f.grupo, len(l) * f.grupo)[:m]
    f.f.close(); S = 4096; total = 70000; fz = 70; res = 32; ini = 256; fat = bytearray(fz * S); struct.pack_into('<II', fat, 0, 0xFFFFFF8, 0xFFFFFFF); sig = [2]; dat = {}
    def mete(b):
        n = max(1, (len(b) + S - 1) // S); a = sig[0]; sig[0] += n
        for i in range(n): struct.pack_into('<I', fat, (a + i) * 4, a + i + 1 if i < n - 1 else 0xFFFFFFF)
        dat[a] = b.ljust(n * S, b'\0'); return a
    def ent(n, a, c, m): return n + bytes([a]) + bytes(8) + struct.pack('<HHHHI', c >> 16, 0, 0, c & 0xFFFF, m)
    raiz = mete(b''); e = {n[-1]: (mete(b), len(b)) for n, b in t.items()}; bt = mete(ent(b'BOOTX64 EFI', 0x20, *e[b'BOOTX64 EFI'])); ef = mete(ent(b'BOOT       ', 0x10, bt, 0)); zz = mete(b''.join(ent(n, 0x20, *e[n]) for n in (b'KERNEL  BIN', b'INITRD  BIN')))
    dat[raiz] = (ent(b'EFI        ', 0x10, ef, 0) + ent(b'ZUNZUN     ', 0x10, zz, 0)).ljust(S, b'\0'); b = bytearray(S); b[:3] = b'\xeb\x58\x90'; b[3:11] = b'RUFLUX  '
    struct.pack_into('<HBHBHHBHHHII', b, 11, S, 1, res, 2, 0, 0, 0xF8, 0, 32, 2, ini, total); struct.pack_into('<IHHIHH', b, 36, fz, 0, 0, raiz, 1, 6); b[66] = 0x29; struct.pack_into('<I', b, 67, 0x4B4B4B4B); b[71:82] = b'ZUNZUN     '; b[82:90] = b'FAT32   '; b[510:512] = b'\x55\xaa'
    m = bytearray(S); struct.pack_into('<BBBBBBBBII', m, 446, 0x80, 0, 0, 0, 0xEF, 0, 0, 0, ini, total); m[510:512] = b'\x55\xaa'
    with open(img, 'wb') as g:
        g.write(m); g.seek(ini * S); g.write(b)
        for k in range(2): g.seek((ini + res + k * fz) * S); g.write(fat)
        for a, x in dat.items(): g.seek((ini + res + 2 * fz + a - 2) * S); g.write(x)
        g.truncate((ini + total) * S)
def aparte(img):
    """El cargador en una particion FAT12 pequena, y el sistema en la otra: como en las memorias con formato de Mac."""
    f = Fat(img, INI); c = f.raiz
    for n in (b'EFI        ', b'BOOT       ', b'BOOTX64 EFI'): c, donde = f.busca(c, n)
    m, = struct.unpack_from('<I', f.lee(donde, 32), 28); efi = f.lee(f.datos + (c - 2) * f.grupo, m); f.pon(donde, b'\xe5'); f.f.close()
    S = 512; n = (len(efi) + S - 1) // S; sec = 2 + 2 * 6 + 32 + 1200; fat = bytearray(6 * S); fat[:3] = b'\xf8\xff\xff'
    def pon(c, v): o = c * 3 // 2; w = fat[o] | fat[o + 1] << 8; w = (w & 0x000F | v << 4) if c & 1 else (w & 0xF000 | v); fat[o], fat[o + 1] = w & 255, w >> 8
    def ent(n, a, c, m): return n + bytes([a]) + bytes(14) + struct.pack('<HI', c, m)
    pon(2, 0xFFF); pon(3, 0xFFF)
    for i in range(n): pon(4 + i, 5 + i if i < n - 1 else 0xFFF)
    b = bytearray(S); b[:3] = b'\xeb\x3c\x90'; b[3:11] = b'RUFLUX  '; struct.pack_into('<HBHBHHBHHHII', b, 11, S, 1, 2, 2, 512, sec, 0xF8, 6, 32, 2, 0, 0); b[38] = 0x29; b[43:54] = b'CARGADOR   '; b[54:62] = b'FAT12   '; b[510:512] = b'\x55\xaa'
    v = bytes(b) + bytes(S) + bytes(fat) * 2 + ent(b'EFI        ', 0x10, 2, 0).ljust(32 * S, b'\0') + ent(b'BOOT       ', 0x10, 3, 0).ljust(S, b'\0') + ent(b'BOOTX64 EFI', 0x20, 4, len(efi)).ljust(S, b'\0') + efi
    with open(img, 'r+b') as g:
        m = bytearray(g.read(512)); g.seek(0, 2); fin = -(-g.tell() // (1 << 20)) << 20; fin = max(fin, struct.unpack_from('<I', m, 458)[0] * 512 + INI); g.seek(fin); g.write(v.ljust(sec * S, b'\0')); m[446 + 16:446 + 32] = struct.pack('<BBBBBBBBII', 0, 0, 0, 0, 0xEF, 0, 0, 0, fin // 512, sec); g.seek(0); g.write(m)
MEM = '-device usb-ehci,id=e -device usb-storage,id=m,bus=e.0,drive=st,bootindex=0'
TODO = [p for _ in range(6) for p in ('key:t', 'sleep:0.4')]   # con la T lo carga todo el firmware, por lento que vaya
CASOS = {
    'seguido': dict(), 'trozos': dict(prepara=trozos, pasos=TODO), 'aparte': dict(prepara=aparte),
    'sectores': dict(prepara=sectores, arranca=False, disco='-device virtio-blk-pci,drive=st,logical_block_size=4096,physical_block_size=4096,bootindex=0'),
    'poco': dict(prepara=lambda i: cargador(i, 'PRUEBA_LEE_POCO=40000')),
    'firmware': dict(prepara=lambda i: cargador(i, 'PRUEBA_SIN_DIRECTO'), quiere='con el firmware'),
    'lento': dict(pasos=[*TODO, 'sleep:3', 'shot:carga1', 'sleep:3', 'shot:carga2']),
    'mac': dict(prepara=aparte, pasos=['sleep:4', 'shot:carga1', *LIBRE], quiere='solo el nucleo', disco=MEM),
    'tecla': dict(pasos=TODO, disco=MEM),
    'noesta': dict(pasos=['wait:arrancando', 'hmp:device_del m', 'wait:no aparece', 'sleep:1', 'shot:aviso', 'hmp:drive_add 0 if=none,id=n,format=raw,file=IMAGEN', 'hmp:device_add usb-storage,id=m2,bus=e.0,drive=n'], quiere='solo el nucleo', disco=MEM),
    'sata': dict(disco='-device ide-hd,drive=st,bootindex=0'),
}
pide = [c for c in CASOS if c in sys.argv[2:]] or list(CASOS)
from concurrent.futures import ThreadPoolExecutor
with ThreadPoolExecutor(3) as ex:
    for n, ok, x in ex.map(lambda c: una(c, list(CASOS).index(c), **CASOS[c]), pide): mira(f'{n}: {x}', ok)
if 'mac' in pide:
    t = open(os.path.join(out, 'mac', 'serial-uefi.log'), errors='replace').read(); x = re.search(r'sistema: leido con el USB propio en (\d+) ms.*', t); mira('mac: ' + (x.group(0) if x else 'no lo lee el sistema'), x is not None)
if 'lento' in pide:
    v = []
    for k in (1, 2):
        w, h, n, f = png(os.path.join(out, 'lento', f'carga{k}.png')); azul = max(sum(1 for x in range(w) if r[x * n + 2] > 200 and r[x * n] < 120) for r in f); clara = sum(1 for r in f for x in range(w) if min(r[x * n:x * n + 3]) > 220); v.append((azul, clara))
    mira(f'lento: mientras carga se ve el nombre y la barra avanza {v}', v[0][1] > 500 and 0 < v[0][0] < v[1][0])
sys.exit(mal > 0)
