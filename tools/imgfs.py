#!/usr/bin/env python3
"""Lee y escribe archivos en la particion FAT de una imagen de ZunzunOS (build/zunzun.img) sin montarla.
En el Mac usa hdiutil; en Linux, mtools (apt install mtools). Las rutas son relativas a la raiz de la
particion, que en ZunzunOS es /sys: 'DOCS/nota.txt' es /sys/DOCS/nota.txt.
  put(img, {'DOCS/nota.txt': 'texto', ...})   get(img, 'DOCS/impreso.qpdl') -> bytes o None"""
import os, shutil, struct, subprocess, sys, tempfile

def _off(img):
    d = open(img, 'rb').read(512); return struct.unpack('<I', d[446 + 8:446 + 12])[0] * 512

def _mac(): return sys.platform == 'darwin' and shutil.which('hdiutil')

def _env(): e = dict(os.environ); e['MTOOLS_SKIP_CHECK'] = '1'; return e

def _attach(img, ro):
    a = subprocess.run(['hdiutil', 'attach'] + (['-readonly'] if ro else []) + ['-imagekey', 'diskimage-class=CRawDiskImage', '-mountrandom', '/tmp', img], capture_output=True, text=True, timeout=60).stdout
    return a.split()[0], [l.split('\t')[-1].strip() for l in a.splitlines() if '/tmp' in l][0]

def put(img, files):
    if _mac():
        dev, mnt = _attach(img, False)
        try:
            for n, d in files.items():
                f = os.path.join(mnt, n); os.makedirs(os.path.dirname(f), exist_ok=True); open(f, 'wb').write(d.encode() if isinstance(d, str) else d)
            for x in os.listdir(mnt):
                if x.startswith('.'): subprocess.run(['rm', '-rf', os.path.join(mnt, x)])
        finally: subprocess.run(['hdiutil', 'detach', dev], capture_output=True)
        return
    im = f'{img}@@{_off(img)}'; tmp = tempfile.mkdtemp()
    try:
        for n, d in files.items():
            parts = n.split('/')
            for i in range(1, len(parts)): subprocess.run(['mmd', '-D', 's', '-i', im, '::/' + '/'.join(parts[:i])], env=_env(), capture_output=True)
            src = os.path.join(tmp, 'f'); open(src, 'wb').write(d.encode() if isinstance(d, str) else d)
            subprocess.run(['mcopy', '-o', '-i', im, src, '::/' + n], env=_env(), check=True, capture_output=True)
    finally: shutil.rmtree(tmp)

class Fat:
    """Lee una particion FAT16 o FAT32 directamente del archivo, sin montarla: montar una imagen con hdiutil cuesta mas de cinco segundos cada vez"""
    def __init__(s, img):
        s.f = open(img, 'rb'); s.o = _off(img); s.f.seek(s.o); b = s.f.read(512)
        if b[510:512] != b'\x55\xAA' or b[3:11] == b'EXFAT   ' or struct.unpack('<H', b[11:13])[0] not in (512, 1024, 2048, 4096): raise ValueError('no es FAT')
        s.bs, s.spc, res, s.nf, s.re, t16, _, f16 = struct.unpack('<HBHBHHBH', b[11:24]); t = t16 or struct.unpack('<I', b[32:36])[0]; s.fsz = f16 or struct.unpack('<I', b[36:40])[0]
        s.rd = res + s.nf * s.fsz; s.dat = s.rd + (s.re * 32 + s.bs - 1) // s.bs; n = (t - s.dat) // s.spc; s.w = 4 if n >= 65525 else 2; s.raiz = struct.unpack('<I', b[44:48])[0] if s.w == 4 else 0
        if n < 4085: raise ValueError('FAT12')
        s.f.seek(s.o + res * s.bs); s.fat = s.f.read(s.fsz * s.bs)
    def cadena(s, c):
        r = []; tope = 0x0FFFFFF8 if s.w == 4 else 0xFFF8
        while 2 <= c < tope and len(r) < len(s.fat): r.append(c); c = int.from_bytes(s.fat[c * s.w:c * s.w + s.w], 'little') & (0x0FFFFFFF if s.w == 4 else 0xFFFF)
        return r
    def datos(s, c):
        o = bytearray()
        for k in s.cadena(c): s.f.seek(s.o + (s.dat + (k - 2) * s.spc) * s.bs); o += s.f.read(s.spc * s.bs)
        return bytes(o)
    def carpeta(s, c):   # (nombre, es carpeta, primer grupo, tamano)
        if not c and s.w == 2: s.f.seek(s.o + s.rd * s.bs); d = s.f.read(s.re * 32)
        else: d = s.datos(c or s.raiz)
        r = []; l = {}
        for i in range(0, len(d) - 31, 32):
            e = d[i:i + 32]
            if not e[0]: break
            if e[0] == 0xE5: l = {}; continue
            if e[11] == 15: l[e[0] & 31] = e[1:11] + e[14:26] + e[28:32]; continue
            if e[11] & 8: l = {}; continue
            corto = e[:8].decode('cp437').rstrip(); ext = e[8:11].decode('cp437').rstrip(); corto = corto.lower() if e[12] & 8 else corto; ext = ext.lower() if e[12] & 16 else ext
            n = b''.join(l[k] for k in sorted(l)).decode('utf-16-le', 'replace').split('\0')[0] if l else corto + ('.' + ext if ext else ''); l = {}
            if n not in ('.', '..'): r.append((n, bool(e[11] & 16), struct.unpack('<H', e[20:22])[0] << 16 | struct.unpack('<H', e[26:28])[0], struct.unpack('<I', e[28:32])[0]))
        return r
    def halla(s, path):
        e = ('', True, 0, 0)
        for p in [x for x in path.split('/') if x]:
            if not e[1]: return None
            e = next((x for x in s.carpeta(e[2]) if x[0].lower() == p.lower()), None)
            if not e: return None
        return e
    def get(s, path): e = s.halla(path); return None if not e or e[1] else s.datos(e[2])[:e[3]] if e[2] else b''
    def ls(s, path): e = s.halla(path); return sorted(x[0] for x in s.carpeta(e[2])) if e and e[1] else []

def get(img, path):
    try: return Fat(img).get(path)
    except ValueError: pass   # exFAT y lo demas, como siempre
    if _mac():
        dev, mnt = _attach(img, True)
        try:
            f = os.path.join(mnt, path); return open(f, 'rb').read() if os.path.exists(f) else None
        finally: subprocess.run(['hdiutil', 'detach', dev], capture_output=True)
    r = subprocess.run(['mtype', '-i', f'{img}@@{_off(img)}', '::/' + path], env=_env(), capture_output=True)
    return r.stdout if r.returncode == 0 else None

def ls(img, path):
    """nombres de una carpeta (lista vacia si no existe)"""
    try: return Fat(img).ls(path)
    except ValueError: pass
    if _mac():
        dev, mnt = _attach(img, True)
        try:
            f = os.path.join(mnt, path); return sorted(os.listdir(f)) if os.path.isdir(f) else []
        finally: subprocess.run(['hdiutil', 'detach', dev], capture_output=True)
    r = subprocess.run(['mdir', '-b', '-i', f'{img}@@{_off(img)}', '::/' + path], env=_env(), capture_output=True, text=True)
    return sorted(os.path.basename(l.rstrip('/')) for l in r.stdout.splitlines() if l.strip()) if r.returncode == 0 else []
