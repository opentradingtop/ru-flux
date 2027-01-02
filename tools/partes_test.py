#!/usr/bin/env python3
"""Los modelos de LUMEN en partes, en QEMU: copiar uno de una memoria exFAT al disco del sistema (FAT32), usarlo, descargarlo en partes, pararlo a medias y borrarlo.
  tools/partes_test.py CARPETA         PUERTO=4870 delante (usa seis seguidos); SOLO=copia,para para hacer solo algunas
Para no mover gigas, las partes se hacen de pocos MB (`partes=` en LUMEN.TXT). Hace falta un Mac: la memoria exFAT la formatea macOS. Un minuto."""
import concurrent.futures, os, re, subprocess, sys, threading, time
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); sys.path.insert(0, 'tools'); import imgfs
PUERTO = int(os.environ.get('PUERTO', '4870')); MODO = os.environ.get('MODO', 'bios'); B = os.environ.get('BUILD', 'build'); PY = [sys.executable, '-I']; fallos = []; TURNO = threading.Lock(); t0 = time.time()
ns = {}; s = open('tools/polen_test.py', encoding='utf8').read(); exec(s[s.index('FAM = '):s.index('def vm(')], ns)
def bien(c, t): print(('ok ' if c else 'FALLO: ') + t, flush=True); c or fallos.append(t)
RC = [next((p for p in ('/opt/homebrew/bin/rustup', '/opt/homebrew/opt/rustup/bin/rustup') if os.path.exists(p)), 'rustup'), 'run', '1.100.0', 'rustc', '--edition', '2024', '-C', 'opt-level=3']
subprocess.run(RC + ['--crate-type', 'rlib', '--crate-name', 'ru_modelo', '-o', out + '/libru_modelo.rlib', 'rust/modelo/lib.rs'], check=True); subprocess.run(RC + ['--extern', f'ru_modelo={out}/libru_modelo.rlib', '-o', out + '/charla', 'tools/pruebas/modelo/charla.rs'], check=True)
def huella(modelo, texto):
    h = 2166136261
    for b in subprocess.run([out + '/charla', modelo, 'di', texto, '40'], capture_output=True, check=True).stdout: h = (h ^ b) * 16777619 & 0xffffffff
    return f'{h:08x}'
for n, a in (('dice', ['dice']), ('expertos', ['azar', '2', 'gpt-oss'])): subprocess.run(PY + ['tools/pruebas/modelo/mini.py', f'{out}/{n}.gguf'] + a, check=True)
ORI = {n: open(f'{out}/{n}.gguf', 'rb').read() for n in ('dice', 'expertos')}; HU = huella(out + '/expertos.gguf', 'Hola'); MINI = huella(out + '/dice.gguf', 'Quien eres?')
def exfat(d, suelto):
    """Una memoria exFAT con bloques de 128 KB, como las que se compran. `suelto`: el modelo, en trozos salteados por el disco."""
    N = 524288; ex = d + '/ex.img'; m = bytearray(512); m[446:462] = bytes(4) + b'\x07' + bytes(3) + (32).to_bytes(4, 'little') + (N - 32).to_bytes(4, 'little'); m[510:] = b'\x55\xAA'
    with open(ex, 'wb') as f: f.truncate(N * 512); f.write(m)
    disco = subprocess.run(['hdiutil', 'attach', '-nomount', '-imagekey', 'diskimage-class=CRawDiskImage', ex], capture_output=True, text=True, check=True).stdout.split()[0]; v = disco + 's1'
    try:
        subprocess.run(['newfs_exfat', '-b', '131072', '-v', 'ISY', v.replace('/disk', '/rdisk')], check=True, stdout=subprocess.DEVNULL); M = d + '/monta'; os.makedirs(M, exist_ok=True); subprocess.run(['diskutil', 'mount', '-mountPoint', M, v], check=True, stdout=subprocess.DEVNULL); os.makedirs(M + '/MODELOS')
        with open(M + '/MODELOS/Expertos.gguf', 'wb') as f, open(M + '/otro.bin', 'wb') as g:
            b = ORI['expertos']; K = 393216 if suelto else len(b)
            for i in range(0, len(b), K):
                f.write(b[i:i + K]); f.flush(); os.fsync(f.fileno())
                if suelto: g.write(bytes(131072)); g.flush(); os.fsync(g.fileno())
    finally: subprocess.run(['hdiutil', 'detach', '-force', disco], stdout=subprocess.DEVNULL)
    return ex
ABRE = ns['INI'] + ['wait:red: IP'] + ns['TERM'] + ['type:lumen\n', 'wait:lumen listo', 'sleep:1', 'key:ctrl-l', 'wait:nucleos', 'sleep:1']; HOLA = ['sleep:0.5', 'type:Hola\n', 'wait:lumen respuesta', 'sleep:0.7']
COPIA = os.environ.get('COPIA', '976,222'); BORRA = os.environ.get('BORRA', '1053,264')
USB = '-device {c},id=e -drive if=none,id=gr,format=raw,file={f}{t} -device usb-storage,bus=e.0,drive=gr'
PARTES = {
    'copia': ('qemu-xhci', '', False, ABRE + ['shot:antes', 'click:' + COPIA, 'sleep:0.8', 'shot:pregunta', 'key:ret', 'wait:lumen copia', 'sleep:0.8', 'shot:copiado', 'key:ret', 'wait:lumen modelo local /sys/MODELOS/Expertos.gguf.001'] + HOLA + ['shot:contesta']),
    'suelto': ('usb-ehci', '', True, ABRE + ['click:' + COPIA, 'sleep:0.8', 'key:ret', 'wait:lumen copia', 'sleep:0.8', 'click:' + BORRA, 'sleep:0.8', 'shot:borrar', 'key:ret', 'sleep:1.5', 'shot:borrado', 'key:ret', 'wait:lumen modelo local /usb0p1/MODELOS/Expertos.gguf'] + HOLA),
    'usado': ('qemu-xhci', '', False, ABRE + ['key:ret', 'wait:lumen modelo local /usb0p1'] + HOLA + ['key:ctrl-l', 'sleep:1.5', 'click:' + COPIA, 'sleep:0.8', 'key:ret', 'wait:lumen copia', 'sleep:0.8', 'key:ret', 'wait:lumen modelo local /sys/MODELOS/Expertos.gguf.001', 'sleep:0.5', 'type:Y ahora?\n', 'waitcount:lumen respuesta|2', 'sleep:0.7']),
    'para': ('usb-ehci', ',throttling.bps-read=3000000', False, ABRE + ['click:' + COPIA, 'sleep:0.8', 'key:ret', 'sleep:3', 'shot:copiando', 'key:esc', 'wait:lumen copia: a medias', 'sleep:1', 'shot:parada']),
    'baja': ('usb-ehci', '', False, ABRE + ['type:gguf\n', 'waitcount:lumen hf: 5 encontrados|1', 'sleep:0.6', 'key:down', 'sleep:0.2', 'key:ret', 'sleep:1', 'key:ret', 'sleep:0.8', 'key:ret', 'wait:lumen descarga: entera', 'sleep:0.8', 'shot:bajado', 'key:ret', 'sleep:1', 'key:ret', 'wait:lumen modelo local /sys/MODELOS/Mini-Q4_K_M.gguf.001', 'sleep:0.5', 'type:Quien eres?\n', 'wait:lumen respuesta', 'sleep:0.7']),
    'lento': ('usb-ehci', ',throttling.bps-read=4000000', False, ABRE + ['key:ret', 'wait:lumen modelo local'] + HOLA),
    'lentox': ('qemu-xhci', ',throttling.bps-read=4000000', False, ABRE + ['key:ret', 'wait:lumen modelo local'] + HOLA),
    'falta': ('usb-ehci', '', False, ABRE + ['shot:falta', 'key:ret', 'sleep:1', 'shot:no-se-puede'])}
PARTES = {k: v for k, v in PARTES.items() if k in os.environ.get('SOLO', ','.join(PARTES)).split(',')}
def corre(i, n):
    d = f'{out}/{n}'; os.makedirs(d, exist_ok=True); img, p = d + '/d.img', PUERTO + 2 * i; con, lento, suelto, pasos = PARTES[n]
    subprocess.run(PY + ['tools/mkimage.py', *(f'{B}/{x}' for x in ('boot.bin', 'BOOTX64.EFI', 'KERNEL.BIN', 'INITRD.BIN')), 'docs/LEEME.TXT', img, '--disk-bytes', str(400 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, 400 << 20)
    falta = {'MODELOS/Roto.gguf.001': ORI['expertos'][:4 << 20], 'MODELOS/Roto.gguf.002': ORI['expertos'][4 << 20:8 << 20]} if n == 'falta' else {}
    with TURNO: imgfs.put(img, {'ZUNZUN/LUMEN.TXT': f'proveedor=3\ntemperatura=0\nmax_tokens=40\nen_vivo=1\nlateral=1\npartes=4\nhuggingface=http://10.0.2.2:{p + 1}\n', **falta}); ex = exfat(d, suelto) if n not in ('baja', 'falta') else ''
    hf = subprocess.Popen(PY + ['tools/fake_hf.py', str(p + 1), out + '/dice.gguf', d]) if n == 'baja' else None; time.sleep(0.5)
    r = subprocess.run(PY + ['tools/vm.py', '--mode', MODO, '--img', img, '--out', d, '--mem', '1024', '--timeout', '30', '--port', str(p), '--qemu=-smp 2 ' + (USB.format(c=con, f=ex, t=lento) if ex else '')] + pasos, capture_output=True, text=True); hf and hf.terminate()
    t = open(f'{d}/serial-{MODO}.log', errors='replace').read()
    with TURNO:
        try: q = sorted(x for x in imgfs.ls(img, 'MODELOS') if not x.startswith('.'))
        except Exception: q = []
        junto = b''.join(imgfs.get(img, 'MODELOS/' + x) for x in q)
    for x in (img, ex): x and os.remove(x)
    return re.findall(r'\[prueba\] lumen.*|usb: .*(?:falla|leidos).*', t), q, junto, (not r.returncode and 'PANICO' not in t, (r.stdout + r.stderr)[-300:])
with concurrent.futures.ThreadPoolExecutor(3) as ej: R = dict(zip(PARTES, ej.map(lambda a: corre(*a), enumerate(PARTES))))
for n, (L, q, _, r) in R.items(): print(f'--- {n}\n' + '\n'.join(L)); bien(r[0], f'{n}: la maquina llega al final' + ('' if r[0] else ' ' + r[1]))
print(f'{time.time() - t0:.0f} s')
def tiene(n, x): return any(x in l for l in R[n][0])
def partes(nom, b): return [f'{nom}.{i + 1:03d}' for i in range(-(-len(b) // (4 << 20)))]
if 'copia' in R: bien(R['copia'][1] == partes('Expertos.gguf', ORI['expertos']) and R['copia'][2] == ORI['expertos'], f"la copia esta en partes y juntas son el original: {R['copia'][1]}"); bien(tiene('copia', HU), f'y contesta lo mismo que en el Mac ({HU})')
if 'suelto' in R: bien(tiene('suelto', 'lumen copia: entera'), 'copia uno que esta a trozos en la memoria'); bien(R['suelto'][1] == [], f"Borrar se lleva todas las partes: {R['suelto'][1]}"); bien(tiene('suelto', HU), 'y leido de la memoria, a trozos, contesta lo mismo')
if 'usado' in R: bien(tiene('usado', 'lumen copia: entera') and sum('local abierto' in l for l in R['usado'][0]) == 1, 'copiar el que se usa no obliga a cargarlo otra vez')
if 'para' in R: bien(tiene('para', 'lumen copia: a medias') and R['para'][1] == [], f"Esc la para y no deja nada: {R['para'][1]}")
if 'baja' in R:
    bien(R['baja'][1] == partes('Mini-Q4_K_M.gguf', ORI['dice']) and R['baja'][2] == ORI['dice'], f"lo descargado queda en partes y es lo del servidor: {len(R['baja'][1])} partes"); bien(tiene('baja', MINI), f'y contesta lo suyo ({MINI})')
    cd = [l for l in open(out + '/baja/hf.txt').read().split('\n') if l.startswith('/cdn/Mini')]; bien(len(cd) == 2 and 'bytes=' in cd[1], 'despues del corte sigue donde estaba')
for n in ('lento', 'lentox'):
    if n in R: bien(tiene(n, HU), f'{n}: de una memoria lenta se carga bien' + (' (repitiendo alguna orden: el EHCI de QEMU da a veces los datos a medias)' if tiene(n, 'falla') else ''))
if 'falta' in R: bien(not tiene('falta', 'lumen modelo local'), 'uno al que le faltan partes no se puede elegir')
print('BIEN' if not fallos else 'FALLOS: ' + '; '.join(fallos)); sys.exit(bool(fallos))
