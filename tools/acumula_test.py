#!/usr/bin/env python3
"""Que el sistema no vaya mas lento cuanto mas se usa, y que los datos de Firefox no se pierdan. Un minuto o dos; todo a la vez.
  tools/acumula_test.py CARPETA [mac] [uso] [perfil] [corte] [malo]      (sin nada: todo)
mac     como se guarda el perfil (user/apps/polen/perfil.c), en el Mac: cortes de luz, disco lleno, archivos rotos y el formato de antes
uso     en QEMU: mmap con miles de zonas y mensajes entre procesos tras repartir toda la memoria; el ultimo cuesta como el primero
perfil  en QEMU: un perfil de 64 MB que cambia; se guarda solo lo cambiado, sin parones, y vuelve igual tras reiniciar
corte   en QEMU: apagar de golpe mientras se guarda; el perfil vuelve entero
malo    en QEMU: un sector que no se puede leer, en el perfil y en un archivo: se pregunta antes de abrir, y mover el archivo no borra el original
No necesita Docker. MODO=uefi, NUCLEOS=1, MEM=8192 o DE=carpeta (BOOTX64.EFI, boot.bin, KERNEL.BIN e INITRD.BIN de otra compilacion) delante."""
import concurrent.futures, os, random, re, shutil, struct, subprocess, sys
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); out = os.path.abspath(sys.argv[1]); que = sys.argv[2:] or ['mac', 'uso', 'perfil', 'corte', 'malo']; os.makedirs(out, exist_ok=True)
sys.path.insert(0, 'tools'); import imgfs
DE = os.environ.get('DE', 'build'); MODO = os.environ.get('MODO', 'bios'); MEM = os.environ.get('MEM', '2048'); PUERTO = int(os.environ.get('PUERTO', '4680')); fallos = []
ns = {}; src = open('tools/polen_test.py', encoding='utf8').read(); exec(src[src.index('FAM = '):src.index('def vm(')], ns); INI, TERM = ns['INI'], ns['TERM']
def mal(t): fallos.append(t); print('FALLO: ' + t, flush=True)
def bien(c, t): print('ok ' + t, flush=True) if c else mal(t)
def disco(nombre, zpk, mb=900):
    d = os.path.join(out, 'd-' + nombre, 'POLEN'); shutil.rmtree(d, ignore_errors=True); os.makedirs(d); [shutil.copy(os.path.join(out, 'acu', z), d) for z in zpk]; img = os.path.join(out, nombre + '.img')
    subprocess.run([sys.executable, '-I', 'tools/mkimage.py', DE + '/boot.bin', DE + '/BOOTX64.EFI', DE + '/KERNEL.BIN', DE + '/INITRD.BIN', 'docs/LEEME.TXT', img, '--disk-bytes', str(mb << 20), '--docs', d], check=True, stdout=subprocess.DEVNULL); os.truncate(img, mb << 20); return img
def vm(nombre, img, pasos, puerto, timeout='90', conf=None):
    d = os.path.join(out, 'r-' + nombre); r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', MODO, *(['--no-disk', f'--qemu=-drive if=ide,format=raw,rerror=report,file=blkdebug:{conf}:{img}'] if conf else ['--img', img]), '--out', d, '--mem', MEM, '--timeout', timeout, '--port', str(puerto)] + pasos, capture_output=True, text=True)
    log = open(os.path.join(d, f'serial-{MODO}.log'), errors='replace').read()
    for m in re.findall(r'[^\n]*(?:PANICO|\] MAL)[^\n]*', log): mal(f'{nombre}: {m}')
    if r.returncode: mal(f'{nombre}: {(r.stdout + r.stderr)[-200:]}')
    return log
def abre(z): return INI + TERM + [f'type:polen /sys/DOCS/POLEN/{z}.ZPK\n', 'sleep:2', 'click:805,428', 'wait:polen: instalado']
def mac():
    x = os.path.join(out, 'perfil'); subprocess.run(['cc', '-O1', '-w', '-fsanitize=address,undefined', '-o', x, 'tools/pruebas/polen/perfil.c'], check=True)
    ps = [subprocess.Popen([x, '300', str(1 + k * 1000)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) for k in range(3)]; rs = [p.communicate()[0] for p in ps]
    bien(not any(p.returncode for p in ps), 'guardar el perfil, en el Mac: 900 historias' + ''.join(r[-400:] for r, p in zip(rs, ps) if p.returncode))
def uso():
    mb = int(MEM) * 2 // 3; log = vm('uso', disco('uso', ['ACUMULA.ZPK'], 400), INI + TERM + [p for k, c in enumerate(['zonas', f'memoria {mb}']) for p in (f'type:polen --prueba /sys/DOCS/POLEN/ACUMULA.ZPK /usr/bin/acumula {c}\n', f'waitcount:(polen) termino|{k + 1}', 'sleep:1')], PUERTO)
    for q, n in (('ZONAS', 4), ('MEMORIA', 9)): v = [int(x) for x in re.findall(q + r' \d+[^:]*: (\d+) ns', log)]; bien(len(v) >= n and max(v[1:]) < 3 * max(v[0], 2000) and max(v) < 200000, f'uso, {q.lower()}: {v} ns')
def perfil():
    img = disco('perfil', ['PERFIL.ZPK', 'MIRA.ZPK']); a = vm('perfil', img, abre('PERFIL') + ['wait:PERFIL al cerrar', 'sleep:3', 'key:ret', 'wait:(polen) termino', 'sleep:1'], PUERTO + 1); b = vm('perfil2', img, abre('MIRA') + ['wait:MIRA:', 'sleep:1'], PUERTO + 1)
    s = re.findall(r'(\d+ archivos, suma \d+)', a) + re.findall(r'(\d+ archivos, suma \d+)', b); bien(len(s) == 2 and s[0] == s[1] and s[0].startswith('400 '), f'perfil: igual tras reiniciar {s}')
    g = [(int(k), int(n), int(m), int(p)) for k, n, m, p in re.findall(r'datos guardados \((\d+) KB[^,]*, (\d+) de \d+ archivos, (\d+) ms, parado (\d+) ms', a)]; bien(len(g) > 3 and max(x[0] for x in g[2:]) < 2048 and max(x[3] for x in g) < 100, f'perfil: solo lo cambiado (KB, archivos, ms, parado): {g}')
    bien(not [x for x in re.findall(r'(\d+) de mas de 100 ms', a) if int(x) > 2], 'perfil: el programa no nota los guardados: ' + ', '.join(re.findall(r'peor paron \d+ ms', a)))
def malo():
    img = disco('malo', ['MIRA.ZPK'], 300); azar = random.Random(7); P = 'ZUNZUN/POLEN/PERFIL.DAT'; G = 'DOCS/POLEN/GRANDE.BIN'; b = b'ZPD1'; grande = azar.randbytes(3 << 20)
    for i in range(40): n = f'.mozilla/zunzun/a{i}.bin'.encode(); d = azar.randbytes(65536); b += struct.pack('<IIQ', len(n), 0o600, len(d)) + n + d
    b += bytes(16); imgfs.put(img, {P: b, G: grande}); t = open(img, 'rb').read(); s = [t.index(x[len(x) // 1024 * 512:][:512]) for x in (b, grande)]; del t; conf = os.path.join(out, 'malo.conf')
    open(conf, 'w').write(''.join(f'[inject-error]\nevent = "read_aio"\nerrno = "5"\nsector = "{x // 512}"\nonce = "off"\n' for x in s))
    a = vm('malo', img, INI + TERM + ['type:mv /sys/DOCS/POLEN/GRANDE.BIN /rd/tmp/G.BIN\n', 'sleep:4', 'shot:mover', 'type:polen /sys/DOCS/POLEN/MIRA.ZPK\n', 'sleep:2', 'click:805,428', 'wait:PERFIL.DAT', 'sleep:2', 'shot:pregunta', 'key:esc', 'wait:(polen) termino', 'sleep:1'], PUERTO + 3, conf=conf)
    bien(imgfs.get(img, G) == grande, 'malo: mover un archivo con un sector ilegible deja el original'); bien('MIRA:' not in a and 'datos guardados' not in a and imgfs.get(img, P) == b, 'malo: con el perfil ilegible se pregunta y, si no se sigue, no se toca nada')
def corte():
    img = disco('corte', ['CORTE.ZPK', 'MIRA.ZPK']); vm('corte', img, abre('CORTE') + ['waitcount:polen: datos guardados|3', 'sleep:2.6'], PUERTO + 2); b = vm('corte2', img, abre('MIRA') + ['wait:MIRA:', 'sleep:1'], PUERTO + 2)
    bien('MIRA: 400 archivos' in b and 'incompleto' not in b, 'corte: ' + '; '.join(re.findall(r'(?:datos|diario) de /sys/ZUNZUN/POLEN/([^\n]*)', b)))
acu = os.path.join(out, 'acu'); subprocess.run(['tools/pruebas/polen/acumula.sh', acu, '64', '60', '1'], check=True, stdout=subprocess.DEVNULL); os.rename(acu + '/PERFIL.ZPK', acu + '/CORTE.ZPK'); subprocess.run(['tools/pruebas/polen/acumula.sh', acu, '64', '35', '8'], check=True, stdout=subprocess.DEVNULL)
def haz(q):
    try: globals()[q]()
    except Exception as e: mal(f'{q}: {e!r}')
with concurrent.futures.ThreadPoolExecutor(4) as x: list(x.map(haz, que))
sys.exit(bool(fallos))
