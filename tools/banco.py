"""Lo comun de las pruebas en QEMU desde la 0.8.8: discos con archivos y ajustes puestos, maquinas virtuales y lo que se comprueba. Se importa con sys.path."""
import os, re, shutil, struct, subprocess, sys, zlib
RAIZ = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'); os.chdir(RAIZ); sys.path.insert(0, 'tools'); import imgfs
fallos = []; MODO = os.environ.get('MODO', 'bios'); NUC = os.environ.get('NUCLEOS', '2')
def bien(c, t):
    print(('ok ' if c else 'FALLO: ') + t, flush=True); c or fallos.append(t); return c
def disco(out, nombre, archivos=None, ajustes='', mb=200, extra=None):
    """Un disco con el sistema. archivos: {ruta: bytes}; ajustes: texto para AJUSTES.TXT; extra: programas de prueba que van dentro del sistema"""
    os.makedirs(out, exist_ok=True); img = os.path.join(out, nombre + '.img'); ini = 'build/INITRD.BIN'
    if extra:
        rd = os.path.join(out, 'rd-' + nombre); shutil.rmtree(rd, ignore_errors=True); shutil.copytree('build/rd', rd); [shutil.copy(x, rd) for x in extra]; ini = os.path.join(out, nombre + '-INITRD.BIN')
        subprocess.run([sys.executable, '-I', 'tools/mkinitrd.py', ini, rd, 'user/res', 'build/inst', 'build/textos'], check=True, stdout=subprocess.DEVNULL)
    subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', ini, 'docs/LEEME.TXT', img, '--disk-bytes', str(mb << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, mb << 20)
    a = dict(archivos or {}); a['ZUNZUN/AJUSTES.TXT'] = ('ajustes=1\n' + ajustes).encode(); imgfs.put(img, a); return img
def vm(out, nombre, img, pasos, puerto, mem='768', timeout='120', qemu='', mas=()):
    """Arranca el disco, da los pasos (ver tools/vm.py) y devuelve el registro del sistema"""
    d = os.path.join(out, 'r-' + nombre); r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', MODO, '--img', img, '--out', d, '--mem', mem, '--timeout', timeout, '--port', str(puerto), f'--qemu=-smp {NUC} {qemu}', *mas] + pasos, capture_output=True, text=True)
    open(os.path.join(d, 'vm.txt'), 'w').write(r.stdout + r.stderr); t = open(os.path.join(d, f'serial-{MODO}.log'), errors='replace').read(); mal = re.findall(r'.*(?:PANICO|\[fallo\]|Rust: ).*', t)
    bien(not r.returncode and not mal, f'{nombre}: la maquina llega al final' + ('' if not r.returncode else ' ' + (r.stdout + r.stderr)[-400:]) + ' '.join(mal[:2])); return t
FAM = [['rescate', 'files', 'discos', 'papelera', 'restaurar', 'instalar', 'forense', 'clonar'], ['escritor', 'hoja', 'diapos', 'agenda', 'editor', 'calc', 'pdf', 'contactos', 'libre'], ['browser', 'apps', 'correo', 'lumen', 'redlocal', 'navjs', 'jsconsola', 'nube', 'remoto', 'conversor', 'flamboyan'], ['viewer', 'player', 'grabadora', 'paint', 'pantalla', 'video', 'radio', 'camara'], ['snake', 'mines', 'blocks', 'enjambre', 'escaque'], ['mates', 'ingles', 'lengua', 'geografia', 'informatica', 'didacticos'], ['config', 'impresoras', 'term', 'sysmon', 'acerca', 'alquimia', 'nectar', 'gps', 'llavero']]
SOLO_ADMIN = {'config', 'instalar', 'discos', 'rescate', 'restaurar', 'forense', 'nube', 'clonar', 'polen', 'renueva', 'libre', 'librea', 'llavero'}   # admin_only() de desktop.c
SIEMPRE = ['mates', 'ingles', 'lengua', 'geografia', 'informatica', 'didacticos', 'impresoras', 'acerca']   # rust/filtro
def M(b, alto=800, invitado=False, nino=None):   # alto: el de la pantalla; nino: los programas que tiene en el modo ninos
    f = 2 if b == 'polen' else [i for i, l in enumerate(FAM) if b in l][0]; L = [x for x in FAM[f] + (['polen'] if f == 2 and nino else []) if not (invitado and x in SOLO_ADMIN) and (nino is None or x in nino.split(',') + SIEMPRE)]; i = L.index(b); MH = 42 + 10 * 28 + 14; MY = alto - 36 - MH - 2; F = (MH - 8) // 28; h = min(len(L), F) * 28   # las que no caben de alto van en otra columna
    y0 = max(2, MH - 6 - h) if MH - 6 - h < 42 else min(42 + f * 28, MH - 6 - h); fy = MY + 42 + 28 * f + 14; ay = MY + y0 + 28 * (i % F) + 14; ax = 350 + 250 * (i // F)
    return [f'click:50,{alto - 18}', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:{ax},{ay}', 'sleep:0.3', f'click:{ax},{ay}']
INI = ['wait:escritorio listo', 'wait:vfs: /sys', 'sleep:1']; TERM = M('term') + ['sleep:1.5', 'click:400,300', 'sleep:0.3']
def abre(prog, args=''):   # por el Terminal: el menu cambia con cada programa nuevo
    return [f'type:{prog} {args}\n']
def png(f, filas=200):   # ancho, alto, octetos por punto y las primeras filas
    b = open(f, 'rb').read(); w, h, _, t = struct.unpack('>IIBB', b[16:26]); n = {2: 3, 6: 4}[t]; d = b''; i = 8
    while i < len(b):
        l, k = struct.unpack('>I4s', b[i:i + 8]); d += b[i + 8:i + 8 + l] if k == b'IDAT' else b''; i += l + 12
    r = zlib.decompress(d); S = w * n; F = []; a = bytearray(S)
    for y in range(h):
        q, x = r[y * (S + 1)], bytearray(r[y * (S + 1) + 1:(y + 1) * (S + 1)])
        for j in range(S):
            A = x[j - n] if j >= n else 0; B = a[j]; C = a[j - n] if j >= n else 0
            if q == 1: x[j] = (x[j] + A) & 255
            elif q == 2: x[j] = (x[j] + B) & 255
            elif q == 3: x[j] = (x[j] + (A + B) // 2) & 255
            elif q == 4: p = A + B - C; m = min((abs(p - A), 0, A), (abs(p - B), 1, B), (abs(p - C), 2, C))[2]; x[j] = (x[j] + m) & 255
        F.append(x); a = x
        if y > filas: break
    return w, h, n, F
def fin(t):
    print(f'{t}: ' + ('BIEN' if not fallos else f'{len(fallos)} FALLOS')); sys.exit(bool(fallos))
