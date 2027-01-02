#!/usr/bin/env python3
"""Los modelos en el propio equipo de LUMEN, en QEMU, con modelos diminutos hechos aqui y un Hugging Face de mentira. Un minuto: cuatro maquinas, de tres en tres.
  tools/local_test.py CARPETA          NUCLEOS=1, MODO=uefi o PUERTO=4770 delante (usa ocho puertos seguidos)
Lo que contesta el modelo al azar tiene que ser, letra por letra, lo mismo que con el motor compilado para el Mac."""
import concurrent.futures, os, re, subprocess, sys, threading, time
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); sys.path.insert(0, 'tools'); import imgfs
MODO = os.environ.get('MODO', 'bios'); NUC = os.environ.get('NUCLEOS', '2'); PUERTO = int(os.environ.get('PUERTO', '4770')); fallos = []
ns = {}; src = open('tools/polen_test.py', encoding='utf8').read(); exec(src[src.index('FAM = '):src.index('def vm(')], ns); INI, TERM = ns['INI'], ns['TERM']
def bien(c, t): print(('ok ' if c else 'FALLO: ') + t, flush=True); c or fallos.append(t)
PY = [sys.executable, '-I']; RC = [next((p for p in ('/opt/homebrew/bin/rustup', '/opt/homebrew/opt/rustup/bin/rustup') if os.path.exists(p)), 'rustup'), 'run', '1.100.0', 'rustc', '--edition', '2024', '-C', 'opt-level=3']
subprocess.run(RC + ['--crate-type', 'rlib', '--crate-name', 'ru_modelo', '-o', out + '/libru_modelo.rlib', 'rust/modelo/lib.rs'], check=True); subprocess.run(RC + ['--extern', f'ru_modelo={out}/libru_modelo.rlib', '-o', out + '/charla', 'tools/pruebas/modelo/charla.rs'], check=True)
def huella(modelo, texto):
    h = 2166136261; t = subprocess.run([out + '/charla', modelo, 'di', texto, '40'], capture_output=True, check=True).stdout
    for b in t: h = (h ^ b) * 16777619 & 0xffffffff
    return f'{h:08x}', t
for n, a in (('dice', ['dice']), ('azar', ['azar', '12']), ('expertos', ['azar', '2', 'gpt-oss'])): subprocess.run(PY + ['tools/pruebas/modelo/mini.py', f'{out}/{n}.gguf'] + a, check=True)
expertos = huella(out + '/expertos.gguf', 'Hola')[0]   # de expertos, como GPT-OSS
azar, mini = huella(out + '/azar.gguf', 'Hola')[0], huella(out + '/dice.gguf', 'Quien eres?')[0]
def baja(veces): return ['key:down', 'sleep:0.2'] * veces
ABRE = INI + ['wait:red: IP'] + TERM + ['type:lumen\n', 'wait:lumen listo', 'sleep:1', 'key:ctrl-l', 'wait:nucleos', 'sleep:1']; CONTESTA = lambda n: [f'waitcount:lumen respuesta|{n}', 'sleep:1']
def busca(t, n, vez=1): return ['key:tab', 'sleep:0.4', f'type:{t}\n', f'waitcount:lumen hf: {n} encontrados|{vez}', 'sleep:0.6']
PARTES = {
    'habla': ABRE + ['shot:guardados', 'key:ret', 'wait:lumen modelo local /sys/MODELOS/Azar.gguf', 'sleep:0.5', 'type:Hola\n'] + CONTESTA(1) + ['type:Y ahora?\n'] + CONTESTA(2) + ['shot:azar', 'type:Para ya\n', 'sleep:3', 'key:esc'] + CONTESTA(3) + ['shot:parada', 'click:478,45', 'sleep:0.7', 'shot:ajustes'],
    'expertos': ABRE + ['shot:guardados', 'key:ret', 'wait:lumen modelo local /sys/MODELOS/Expertos.gguf', 'sleep:0.5', 'type:Hola\n'] + CONTESTA(1) + ['shot:expertos'],
    'baja': ABRE + ['key:tab', 'sleep:0.4', 'shot:recomendados', 'key:tab'] + busca('gguf', '5') + ['shot:buscados', 'key:ret', 'sleep:1', 'shot:enorme', 'key:ret', 'sleep:0.8', 'shot:no-cabe', 'key:left', 'sleep:0.4'] + baja(1) + ['key:ret', 'sleep:1', 'shot:archivos', 'key:ret', 'sleep:0.8', 'shot:pregunta', 'key:ret', 'wait:lumen descarga: entera', 'sleep:1', 'shot:descargado',
        'key:ret', 'sleep:1', 'key:ret', 'wait:lumen modelo local /sys/MODELOS/Mini-Q4_K_M.gguf', 'sleep:0.5',   # el segundo Intro, por si avisa de que ira lento
        'type:Quien eres?\n'] + CONTESTA(1) + ['shot:dice'],
    'mal': ABRE + busca('roto', '1') + ['key:ret', 'sleep:1', 'key:ret', 'sleep:0.6', 'key:ret', 'wait:lumen descarga: a medias', 'sleep:0.6', 'shot:roto', 'key:tab'] + busca('enga', '1', 2) + ['key:ret', 'sleep:1', 'key:ret', 'sleep:0.6', 'key:ret', 'waitcount:lumen descarga: a medias|2', 'sleep:0.6', 'shot:enganoso']}
def corre(i, n):
    d = f'{out}/{n}'; os.makedirs(d, exist_ok=True); img, p = d + '/d.img', PUERTO + 2 * i
    subprocess.run(PY + ['tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', 'build/INITRD.BIN', 'docs/LEEME.TXT', img, '--disk-bytes', str(400 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, 400 << 20)
    with TURNO: imgfs.put(img, {'ZUNZUN/LUMEN.TXT': f'proveedor=3\ntemperatura=0\nmax_tokens=40\nen_vivo=1\nlateral=1\nhuggingface=http://10.0.2.2:{p + 1}\n', **({'MODELOS/Expertos.gguf': open(out + '/expertos.gguf', 'rb').read()} if n == 'expertos' else {'MODELOS/Azar.gguf': open(out + '/azar.gguf', 'rb').read()}), 'MODELOS/Nada.gguf': 'esto no es un modelo'})
    hf = subprocess.Popen(PY + ['tools/fake_hf.py', str(p + 1), out + '/dice.gguf', d]); time.sleep(0.7)
    r = subprocess.run(PY + ['tools/vm.py', '--mode', MODO, '--img', img, '--out', d, '--mem', '1024', '--timeout', '30', '--port', str(p), f'--qemu=-smp {NUC}'] + PARTES[n], capture_output=True, text=True); hf.terminate()
    t = open(f'{d}/serial-{MODO}.log', errors='replace').read()
    with TURNO: q = sorted(x for x in imgfs.ls(img, 'MODELOS') if not x.startswith('.')); igual = n == 'baja' and imgfs.get(img, 'MODELOS/Mini-Q4_K_M.gguf') == open(out + '/dice.gguf', 'rb').read()
    os.remove(img); return re.findall(r'\[prueba\] lumen.*', t), q, igual, (not r.returncode and 'PANICO' not in t, (r.stdout + r.stderr)[-300:])
TURNO = threading.Lock(); t0 = time.time()
with concurrent.futures.ThreadPoolExecutor(3) as ej: R = dict(zip(PARTES, ej.map(lambda a: corre(*a), enumerate(PARTES))))
for n, (L, q, _, r) in R.items(): print(f'--- {n}\n' + '\n'.join(L)); bien(r[0], f'{n}: la maquina llega al final' + ('' if r[0] else ' ' + r[1]))
print(f'{time.time() - t0:.0f} s'); L = R['habla'][0]; H = [l for l in L if 'huella' in l]
bien(len(H) > 0 and azar in H[0], f'el modelo al azar dice lo mismo que en el Mac ({azar})')
bien(len(H) > 1 and (m := re.search(r'(\d+) leidos de (\d+)', H[1])) and int(m[1]) <= int(m[2]) - 20, 'en la segunda pregunta no vuelve a leer lo que ya sabia')
bien(len(H) > 2 and (m := re.search(r'(\d+) dichos', H[2])) and int(m[1]) < 40, 'Esc lo para a medias')
bien(any(expertos in l for l in R['expertos'][0] if 'huella' in l), f'el de expertos dice lo mismo que en el Mac ({expertos})')
L, q, igual, _ = R['baja']; bien(any(mini in l for l in L), f'el descargado contesta lo suyo ({mini})')
bien(any('lumen respuesta 68 letras, razonamiento 19, error: no' in l for l in L), 'lo que piensa va aparte de lo que contesta')
cd = [l for l in open(out + '/baja/hf.txt').read().split('\n') if l.startswith('/cdn/Mini')]; bien(len(cd) == 2 and 'bytes' not in cd[0] and 'bytes=' in cd[1], 'despues del corte sigue donde estaba')
bien(igual and q == ['Azar.gguf', 'Mini-Q4_K_M.gguf', 'Nada.gguf'], f'el descargado es identico al del servidor: {q}')
L, q, _, _ = R['mal']; bien(any('llegó con errores' in l for l in L), 'el que llega roto se nota'); bien(any('error 1003' in l for l in L), 'el que no se sabe ejecutar se deja de descargar enseguida'); bien(q == ['Azar.gguf', 'Nada.gguf'], f'y no dejan nada en el disco: {q}')
print('BIEN' if not fallos else 'FALLOS: ' + '; '.join(fallos)); sys.exit(bool(fallos))
