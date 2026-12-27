#!/usr/bin/env python3
"""Varios nucleos a la vez: arrancan todos, los programas se reparten entre ellos y nada se estropea cuando muchos hilos piden memoria,
escriben archivos, nacen y mueren al mismo tiempo. Ademas: terminar a la fuerza un programa con hilos, reiniciar y apagar; y lo mismo con un
programa de Linux en Polen. Uso: nucleos_test.py CARPETA [nucleos ...]   (por defecto 1 4)
Con HILOS=1 cada nucleo corre de verdad en un hilo del Mac; SEG=5 alarga cada prueba; MODO=uefi; QX= mas opciones de QEMU."""
import io, os, re, shutil, subprocess, sys, tarfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
out = os.path.abspath(sys.argv[1]); cuantos = [int(x) for x in sys.argv[2:]] or [1, 4]
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.makedirs(out, exist_ok=True); E = os.environ.get; mal = 0
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que); mal += not ok
subprocess.run(['make', 'build/pru/estres'], check=True, stdout=subprocess.DEVNULL)
rd = os.path.join(out, 'rd'); shutil.rmtree(rd, ignore_errors=True); shutil.copytree('build/rd', rd); shutil.copy('build/pru/estres', rd)
# la misma carga con un programa de Linux (Polen), compilado aqui y metido en un paquete
CC = ['clang', '-target', 'x86_64-unknown-linux-gnu', '-O1', '-ffreestanding', '-fno-stack-protector', '-fno-pic', '-mno-red-zone', '-nostdinc', '-Wall', '-Wno-unused-value', '-c', 'tools/pruebas/nucleos/lx.c', '-o', out + '/lx.o']
subprocess.run(CC, check=True); subprocess.run(['ld.lld', '-static', '-o', out + '/lx', out + '/lx.o'], check=True); subprocess.run(['cc', '-O2', '-o', out + '/mkzpk', 'tools/polen/mkzpk.c'], check=True)
with tarfile.open(out + '/raiz.tar', 'w') as tf:
    for d in ('tmp', 'dev', 'proc', 'usr', 'usr/bin', 'etc'): i = tarfile.TarInfo(d); i.type = tarfile.DIRTYPE; i.mode = 0o755; tf.addfile(i)
    b = open(out + '/lx', 'rb').read(); i = tarfile.TarInfo('usr/bin/lx'); i.size = len(b); i.mode = 0o755; tf.addfile(i, io.BytesIO(b))
docs = os.path.join(out, 'docs', 'POLEN'); os.makedirs(docs, exist_ok=True); subprocess.run([out + '/mkzpk', docs + '/LX.ZPK', out + '/raiz.tar'], check=True, stdout=subprocess.DEVNULL)
ini, img = os.path.join(out, 'INITRD.BIN'), os.path.join(out, 'nucleos.img')
subprocess.run([sys.executable, '-I', 'tools/mkinitrd.py', ini, rd, 'user/res', 'build/inst', 'build/textos'], check=True, stdout=subprocess.DEVNULL)
subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', ini, 'docs/LEEME.TXT', img, '--disk-bytes', str(400 << 20), '--docs', docs], check=True, stdout=subprocess.DEVNULL); os.truncate(img, 400 << 20)
m = E('MODO', 'bios'); seg = E('SEG', '2')
# Menu > Sistema > Terminal, con la pantalla de 1280x800
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; F = 6; y0 = min(42 + F * 28, MH - 6 - 9 * 28); fy = MY + 42 + 28 * F + 14; ay = MY + y0 + 28 * 2 + 14
TERM = ['click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:2', 'click:400,300', 'sleep:0.3']
ROTO = r'PANICO|excepcion|fallo de pagina|no contesta|ya estaban libres'
for n in cuantos:
    q = f'-smp {n} ' + ('-accel tcg,thread=multi ' if E('HILOS', '1') == '1' and n > 1 else '') + E('QX', ''); copia = os.path.join(out, 'usar.img'); shutil.copy(img, copia)
    def vm(nombre, *pasos):
        d = os.path.join(out, f'n{n}{nombre}')
        r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', m, '--img', copia, '--out', d, '--mem', '1024', '--timeout', str(90 + 60 * int(seg)), '--port', E('PUERTO', '4731'), '--qemu=' + q.strip(),
            'wait:escritorio listo', 'wait:vfs: /sys', 'sleep:1', *TERM, *pasos], capture_output=True, text=True)
        return r, open(os.path.join(d, f'serial-{m}.log'), errors='replace').read()
    r, t = vm('', f'type:estres {seg} ver\n', 'wait:FIN estres', 'sleep:0.5', 'shot:ventana', 'key:alt-f4', 'sleep:0.5', 'type:reiniciar\n', 'exit:20')
    for l in re.findall(r'\] ((?:OK|MAL) .*)', t): print(f'  {n}: {l}')
    mira(f'{n} nucleos en marcha', ('cpu: ' not in t or 'nucleos en marcha' not in t) if n == 1 else f'cpu: {n} nucleos en marcha' in t)
    fin = re.search(r'FIN estres: (\d+) mal', t); mira(f'{n} nucleos: la prueba de carga termina sin fallos', bool(fin) and fin[1] == '0' and not re.search(ROTO, t))
    mira(f'{n} nucleos: reinicia', 'qemu termino' in r.stdout)
    if not fin: print(t[-1500:])
    AJUSTE = ['type:config sistema\n', 'sleep:2', 'click:575,190', 'wait:nucleos en uso', 'sleep:0.5', 'key:alt-f4', 'sleep:0.5', 'click:400,300', 'sleep:0.3'] if n > 1 else []
    # terminar a la fuerza un programa con todos sus hilos trabajando: se va entero, devuelve su memoria y el sistema sigue
    log = os.path.join(out, f'n{n}-matar', f'serial-{m}.log'); pasos = []
    for k in range(1, 6): pasos += [f'type:estres 1 sigue\n', f'waitcount:hasta que lo maten|{k}', 'sleep:0.4', 'type:kill ', f'typefrom:{log}|proceso (\\d+): /rd/bin/estres', 'type:\n', f'waitcount:(estres) termino|{k + 1}', 'sleep:0.5']
    r, t = vm('-matar', 'type:estres 1 libre\n', 'wait:KB', 'wait:(estres) termino', *pasos, 'type:estres 1 libre\n', 'waitcount: KB|2', 'sleep:0.5', *AJUSTE, 'type:apagar\n', 'exit:20')
    libre = [int(x) for x in re.findall(r'libre (\d+) KB', t)]; print(f'  {n}: memoria libre antes y despues: {libre} KB')
    mira(f'{n} nucleos: terminar a la fuerza un programa con hilos', t.count('(estres) termino: -9') == 5 and len(libre) == 2 and abs(libre[0] - libre[1]) < 400 and not re.search(ROTO, t))
    mira(f'{n} nucleos: apaga', 'qemu termino' in r.stdout)
    if len(libre) < 2: print(r.stdout[-800:], t[-1200:])
    r, t = vm('-linux', f'type:estres {seg} linux\n', 'wait:(polen) termino', 'sleep:1', 'shot:ventana')
    for l in re.findall(r'\] ((?:OK|MAL) lx .*)', t): print(f'  {n}: {l}')
    fin = re.search(r'FIN lx: (\d+) mal', t); mira(f'{n} nucleos: programas de Linux', bool(fin) and fin[1] == '0' and t.count('] OK lx ') == 6 and not re.search(ROTO, t))
    if not fin: print(t[-1500:])
    # el registro se llena de sobra: DIAGNOST.TXT guarda el arranque y lo ultimo
    if n == cuantos[-1]:
        import imgfs
        r, t = vm('-registro', 'type:estres 1 registro\n', 'wait:linea 3000', 'wait:(estres) termino', 'sleep:0.5', 'type:apagar\n', 'exit:30'); d = imgfs.get(copia, 'DIAGNOST.TXT').decode(errors='replace'); ini = next((l for l in t.split('\n') if 'arrancando' in l), '?').strip()
        print(f'  registro: {len(t)} letras por el puerto serie, {len(d)} en DIAGNOST.TXT')
        mira('el registro lleno conserva el arranque, avisa de lo que falta y acaba en lo ultimo', len(t) > 80000 and ini in d and 'vfs: /sys' in d and len(re.findall(r'aqui faltan \d+ KB', d)) == 1 and d.index(ini) < d.index('aqui faltan') < d.index('linea 3000') and 'linea 1500 ' not in d)
    if n > 1:   # en Configuracion > Sistema se ha elegido uno menos: se recuerda al volver a arrancar
        r, t = vm('-ajuste', 'type:estres 1 libre\n', 'wait:KB'); mira(f'{n} nucleos: usar uno menos, y se recuerda', f'nucleos: {n - 1} en uso de {n}' in t)
sys.exit(mal > 0)
