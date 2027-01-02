#!/usr/bin/env python3
"""La memoria USB de la que se ha arrancado se desconecta sola y vuelve: el sistema la espera, comprueba que es la misma y sigue como si nada.
Uso: cae_test.py CARPETA [corte largo tocada nadie suelta programa perfil]     (MANDO=xhci|ehci|uhci|ohci)
  corte    dos cortes de dos segundos a media copia: lo copiado sale identico
  largo    ocho segundos: se avisa en pantalla, y al volver se quita el aviso y se dice
  tocada   vuelve con otra cosa escrita desde fuera: no se sigue con ella, se empieza de nuevo
  nadie    no vuelve, y se pulsa "No esperar más": el sistema sigue vivo
  suelta   otra memoria, sin nada abierto: se retira en el acto, como siempre
  programa un programa de Linux (como Firefox) que se ejecuta y guarda su perfil en ella: dos cortes, sigue, y al reiniciar su perfil esta entero
  perfil   se abre ese programa, desde otra memoria, con la del sistema quitada: la pide, y al volver sale su perfil"""
import concurrent.futures, hashlib, os, random, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); out = os.path.abspath(sys.argv[1]); from banco import *; os.makedirs(out, exist_ok=True)
MANDO = os.environ.get('MANDO', 'xhci'); PUERTO = int(os.environ.get('PUERTO', 5310))
Q = {'xhci': '-device qemu-xhci,id=x', 'ehci': '-device usb-ehci,id=x', 'uhci': '-device piix3-usb-uhci,id=x', 'ohci': '-device pci-ohci,id=x,num-ports=6'}[MANDO]
VEL = '-object throttle-group,id=v,x-bps-total=8000000 '; azar = random.Random(5); GRANDE = azar.randbytes({'xhci': 24, 'ehci': 12}.get(MANDO, 3) << 20)   # con xhci, a 8 MB por segundo; los demas ya van despacio en QEMU
def una(nombre, pasos, k, archivos=None, mas='', mem='768'):
    img = disco(out, nombre, {'DOCS/GRANDE.BIN': GRANDE, **(archivos or {})}, 'idioma=0\n', mb=300)
    lento = MANDO == 'xhci'; b = f'{VEL}-blockdev driver=throttle,throttle-group=v,node-name=st,file.driver=raw,file.file.driver=file,file.file.filename={img}' if lento else f'-blockdev driver=raw,node-name=st,file.driver=file,file.filename={img}'
    q = f'{Q} {b} -device usb-storage,id=m0,bus=x.0,drive=st,bootindex=0 {mas}'
    d = os.path.join(out, 'r-' + nombre); r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', MODO, '--no-disk', '--out', d, '--mem', mem, '--timeout', '90', '--port', str(PUERTO + k), f'--qemu=-smp 2 {q}'] + INI + TERM + pasos(img), capture_output=True, text=True)
    t = open(os.path.join(d, f'serial-{MODO}.log'), errors='replace').read(); mal = [l for l in t.split('\n') if 'PANICO' in l or 'Rust: ' in l]
    bien(not r.returncode and not mal, f'{nombre}: la maquina llega al final' + ('' if not r.returncode else ' ' + (r.stdout + r.stderr)[-300:]) + ' '.join(mal[:2])); return img, t
quita = lambda n: [f'hmp:device_del m{n}', 'wait:se ha ido sin avisar']; pon = lambda n: [f'hmp:device_add usb-storage,id=m{n + 1},bus=x.0,drive=st']
def sano(img):   # las dos copias de la tabla y lo que hay en las carpetas, con el programa de macOS
    d, m = imgfs._attach(img, True); x = subprocess.run(['diskutil', 'info', '-plist', m], capture_output=True).stdout; import plistlib; p = plistlib.loads(x)['DeviceNode']; subprocess.run(['diskutil', 'unmount', m], capture_output=True)
    r = subprocess.run(['fsck_msdos', '-n', p], capture_output=True, text=True); subprocess.run(['hdiutil', 'detach', d], capture_output=True); return r.returncode == 0, (r.stdout + r.stderr)[-300:]
def corte():
    e = float(os.environ.get("CORTE", "1.5"))   # en que momento de la copia se suelta
    img, t = una('corte', lambda i: ['type:cp /sys/DOCS/GRANDE.BIN /sys/DOCS/COPIA.BIN; echo HECHO\n', f'sleep:{e}', *quita(0), 'sleep:2', *pon(0), 'waitcount:; se sigue con el|1', f'sleep:{e}', 'hmp:device_del m1', 'waitcount:se ha ido sin avisar|2', 'sleep:2', *pon(1), 'waitcount:; se sigue con el|2', 'sleep:' + ('8' if MANDO == 'xhci' else '20'), 'shot:fin', 'type:sync\n', 'sleep:2'], 0)
    c = imgfs.get(img, 'DOCS/COPIA.BIN'); bien(c == GRANDE, f'corte: la copia es identica ({len(c or b"")} de {len(GRANDE)})'); s = sano(img); bien(s[0], 'corte: el disco queda sano ' + ('' if s[0] else s[1]))
    n = [int(x) for x in re.findall(r'se sigue con el \((\d+) a medias', t)]; bien(len(n) == 2 and min(n) > 0, f'corte: las dos veces habia algo a medias esperando: {n}')
    bien('no ha vuelto' not in t and 'otras cosas dentro' not in t and t.count('es el mismo (') == 2, 'corte: se reconoce las dos veces: ' + '; '.join(l.strip() for l in t.split('\n') if 'es el mismo (' in l))
def largo():
    img, t = una('largo', lambda i: ['type:cp /sys/DOCS/GRANDE.BIN /sys/DOCS/COPIA.BIN\n', 'sleep:1.5', *quita(0), 'wait:memoria: aviso de que falta', 'sleep:3', 'shot:aviso', *pon(0), 'wait:memoria: ha vuelto', 'sleep:1', 'shot:vuelta', 'sleep:' + ('8' if MANDO == 'xhci' else '20')], 1)
    bien(imgfs.get(img, 'DOCS/COPIA.BIN') == GRANDE, 'largo: la copia es identica')
def tocada():
    # el archivo nuevo deja la tabla del disco y su resumen recien escritos: no se le puede volver a escribir encima de lo que se cambie fuera
    def pasos(i): return ['type:echo hola > /sys/DOCS/NUEVA.TXT; sync\n', 'sleep:0.5', 'type:cat /sys/DOCS/NOTA.TXT\n', 'sleep:0.5', 'type:cp /sys/DOCS/GRANDE.BIN /rd/tmp/G.BIN\n', 'sleep:0.2', *quita(0), 'sleep:1', 'waitfile:' + os.path.join(out, 'tocada.txt') + '|ya', *pon(0), 'wait:ha vuelto con otras cosas', 'wait:vfs: /sys (fat32)', 'sleep:3', 'type:cat /sys/DOCS/NOTA.TXT\n', 'sleep:1', 'shot:fin']
    aviso = os.path.join(out, 'tocada.txt'); open(aviso, 'w').close(); reg = os.path.join(out, 'r-tocada', f'serial-{MODO}.log')
    def desde_fuera():
        import time
        for _ in range(900):
            if os.path.exists(reg) and 'se ha ido sin avisar' in open(reg, errors='replace').read(): break
            time.sleep(0.1)
        time.sleep(0.5); imgfs.put(os.path.join(out, 'tocada.img'), {'DOCS/NOTA.TXT': b'la nota de fuera\r\n' * 40, 'DOCS/OTRA.TXT': b'x'}); open(aviso, 'w').write('ya\n')
    if os.path.exists(reg): os.remove(reg)
    with concurrent.futures.ThreadPoolExecutor(1) as x: f = x.submit(desde_fuera); img, t = una('tocada', pasos, 2, {'DOCS/NOTA.TXT': b'la nota\r\n'}); f.result()
    bien(t.count('vfs: /sys (fat32)') == 2 and imgfs.get(img, 'DOCS/NOTA.TXT').startswith(b'la nota de fuera'), 'tocada: se vuelve a abrir desde el principio, con lo de fuera'); s = sano(img); bien(s[0], 'tocada: el disco queda sano ' + ('' if s[0] else s[1]))
def nadie():
    img, t = una('nadie', lambda i: ['type:cp /sys/DOCS/GRANDE.BIN /sys/DOCS/COPIA.BIN\n', 'sleep:1.5', *quita(0), 'wait:memoria: aviso de que falta', 'sleep:1', 'shot:aviso', 'click:837,349', 'wait:memoria: no esperar', 'wait:disco retirado', 'wait:memoria: no ha vuelto', 'sleep:1', 'shot:despues', 'click:400,300', 'type:echo SIGUE > /rd/tmp/A\n', 'sleep:0.5', 'type:sysmon\n', 'wait:monitor abierto'], 3)
def suelta():
    pe = os.path.join(out, 'pen.img'); shutil.copy(disco(out, 'pen0', mb=100), pe)
    img, t = una('suelta', lambda i: ['wait:disco usb1', 'sleep:2', 'hmp:device_del p', 'wait:disco retirado: usb1', 'sleep:0.5'], 4, mas=f'-blockdev driver=raw,node-name=pe,file.driver=file,file.filename={pe} -device usb-storage,id=p,bus=x.0,drive=pe')
    bien('se le espera' not in t, 'suelta: no se espera a quien nadie usa')
def paquetes(n):
    d = os.path.join(out, 'acu-' + n); subprocess.run(['tools/pruebas/polen/acumula.sh', d, '16', '40', '6'], check=True, stdout=subprocess.DEVNULL); return {n: open(f'{d}/{n}.ZPK', 'rb').read() for n in ('PERFIL', 'MIRA')}
SUMA = r'(\d+ archivos, suma \d+)'
def programa():
    z = paquetes('programa'); e = 6; img, t = una('programa', lambda i: ['type:polen /sys/DOCS/PERFIL.ZPK\n', 'sleep:2', 'click:805,428', 'wait:polen: instalado', 'waitcount:datos guardados|1', f'sleep:{e}', *quita(0), 'sleep:4', *pon(0), 'waitcount:; se sigue con el|1', f'sleep:{e}',
        'hmp:device_del m1', 'waitcount:se ha ido sin avisar|2', 'sleep:3', *pon(1), 'waitcount:; se sigue con el|2', 'wait:PERFIL al cerrar', 'sleep:3', 'shot:fin', 'key:ret', 'wait:(polen) termino', 'sleep:1'], 5, {f'DOCS/{n}.ZPK': b for n, b in z.items()}, mem='2560')
    b = vm(out, 'programa2', img, INI + TERM + ['type:polen /sys/DOCS/MIRA.ZPK\n', 'sleep:2', 'click:805,428', 'wait:MIRA:', 'sleep:1'], PUERTO + 6, mem='2560')
    s = re.findall(SUMA, t) + re.findall(SUMA, b); bien(len(s) == 2 and s[0] == s[1] and 'incompleto' not in b, f'programa: el perfil es el mismo tras los cortes y reiniciar: {s}'); bien('no es lo que se leyo' not in t, 'programa: se sigue con el mismo diario')
def perfil():
    z = paquetes('perfil'); img = disco(out, 'perfil', {'DOCS/PERFIL.ZPK': z['PERFIL']}, 'idioma=0\n', mb=300); a = vm(out, 'perfil0', img, INI + TERM + ['type:polen /sys/DOCS/PERFIL.ZPK\n', 'sleep:2', 'click:805,428', 'wait:PERFIL al cerrar', 'sleep:3', 'key:ret', 'wait:(polen) termino', 'sleep:1'], PUERTO + 7, mem='2560')
    antes = imgfs.get(img, 'ZUNZUN/POLEN/PERFIL.DAT'); pe = os.path.join(out, 'pen2.img'); shutil.copy(disco(out, 'pen1', {'MIRA.ZPK': z['MIRA']}, mb=100), pe); b = f'-blockdev driver=raw,node-name=st,file.driver=file,file.filename={img} -device usb-storage,id=m0,bus=x.0,drive=st,bootindex=0 -blockdev driver=raw,node-name=pe,file.driver=file,file.filename={pe} -device usb-storage,id=p,bus=x.0,drive=pe'
    t = vm(out, 'perfil', img, INI + ['wait:disco usb1'] + TERM + [*quita(0), 'wait:memoria: aviso de que falta', 'sleep:1', 'click:837,349', 'wait:disco retirado: usb0', 'sleep:1', 'click:400,300', 'type:polen /usb1p1/MIRA.ZPK\n', 'sleep:2', 'shot:antes', 'click:805,428', 'sleep:2', 'shot:antes2', 'wait:falta el disco del sistema', 'sleep:1', 'shot:pide', *pon(0), 'waitcount:vfs: /sys (fat32)|2', 'sleep:1', 'key:ret', 'wait:MIRA:', 'sleep:1', 'shot:fin'], PUERTO + 7, mem='2560', qemu=f'{Q} {b}', mas=['--no-disk'])
    s = re.findall(SUMA, a) + re.findall(SUMA, t); bien(len(s) == 2 and s[0] == s[1], f'perfil: sale el de siempre al volver a conectar: {s}'); bien(antes and antes == imgfs.get(img, 'ZUNZUN/POLEN/PERFIL.DAT') and not imgfs.get(img, 'ZUNZUN/POLEN/PERFIL.MAL'), 'perfil: la base no se ha tocado')
que = sys.argv[2:] or ['corte', 'largo', 'tocada', 'nadie', 'suelta', 'programa', 'perfil']
def haz(q):
    try: globals()[q]()
    except Exception as e: bien(False, f'{q}: {e!r}')
with concurrent.futures.ThreadPoolExecutor(3) as x: list(x.map(haz, que))
fin('la memoria que se cae, ' + MANDO)
