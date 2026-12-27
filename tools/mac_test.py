#!/usr/bin/env python3
"""El teclado y el panel tactil de un MacBook, con uno de mentira (tools/pruebas/camara/dev-macbook.c): que el panel se ponga a contar los
dedos y un dedo mueva el puntero, un toque pulse, dos dedos sean el boton derecho y la rueda, hundirlo pulse, y Fn y la fila de arriba.
Uso:  QEMU=.../qemu-system-x86_64 mac_test.py CARPETA [xhci uhci ohci] [0x0237 ...]     PUERTO=n (por defecto 4951)
      mac_test.py CARPETA [entero] [retina] [red]     un Mac completo de 2009 (EFI, bateria, luces, red y camara), uno de 2015, y la red por cable
      mac_test.py CARPETA dormilones                  un Mac de 2009 en el que el teclado, el panel o la memoria tardan en contestar
      mac_test.py CARPETA nvidia                      el USB 2 que escribe tarde sus colas, un disco que enferma y un teclado que no avisa
      mac_test.py CARPETA sordo                       el USB 1 que no atiende al teclado ni al panel, y un panel que no cuenta los dedos
      mac_test.py CARPETA teclas                      todo con el teclado del Mac, con sus informes numerados (como el de 2009 de verdad) y sin numerar
      mac_test.py CARPETA callado                     un teclado que no manda nada por su canal, y un panel que se calla al rato
      mac_test.py CARPETA formato                     la memoria con reparto GUID y volumen de Apple (tools/formato_mac.py); solo en macOS"""
import os, re, shutil, subprocess, sys
out = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.makedirs(out, exist_ok=True); mal = 0
MANDOS = {'xhci': 'qemu-xhci', 'uhci': 'piix3-usb-uhci', 'ohci': 'pci-ohci'}
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que, flush=True); mal += not ok
def orden(v): return f'hmp:qom-set /machine/peripheral/m orden {v}'
def tecla(*t, fn=0, expulsar=0, mod=0):
    b = bytes([mod, 0] + list(t) + [0] * (6 - len(t)) + [expulsar, fn]); return [orden('t:' + b.hex()), 'sleep:0.15', orden('t:' + '00' * 10), 'sleep:0.4']
def dedos(ms, *d, hundido=0): return [orden(f'g:{ms}:{hundido}:' + ';'.join(','.join(map(str, x if len(x) == 4 else x * 2)) for x in d)), f'sleep:{ms / 1000 * 1.6 + 0.5:.1f}']
import struct, zlib
ns = {'struct': struct, 'zlib': zlib}; src = open('tools/polen_test.py', encoding='utf8').read(); exec(src[src.index('FAM = '):src.index('def vm(')], ns); TERM = ns['TERM']
src = open('tools/panel_test.py', encoding='utf8').read(); exec(src[src.index('def trozo('):src.index('def sistema(')], ns); trozo = ns['trozo']
sys.path.insert(0, 'tools'); import imgfs
# al teclado que no manda ninguna tecla no se le pregunta hasta los 20 s de dentro, que en QEMU pueden ser 30 de fuera
PACIENCIA = ['wait:canal 83: 0 informes', 'sleep:5']
def entero():
    """Un Mac como los de verdad: EFI, sin teclado PS/2, el teclado y el panel por OHCI, la memoria USB por EHCI, la pantalla de 1280x800 y su SMC."""
    o = os.path.join(out, 'entero'); os.makedirs(o, exist_ok=True); img = os.path.join(o, 's.img'); shutil.copy('build/zunzun.img', img)
    pasos = ['wait:vfs: /sys', 'wait:panel de Apple', 'wait:sesion: pantalla de inicio', 'sleep:1', *tecla(0x28), 'wait:sesion: crear pin', 'sleep:0.6', *tecla(0x2B), *tecla(0x28), 'wait:sesion: escritorio', 'sleep:2.5',
             *tecla(0x3F), *tecla(0x3F), *tecla(0x3E), *tecla(0x3A), *tecla(0x3A), *tecla(0x3B), 'sleep:0.5', 'shot:brillo', *TERM, 'type:config panel\n', 'sleep:1.5', 'shot:ajustes', 'key:alt-f4', 'sleep:0.5', 'type:config bateria\n', 'sleep:1.5', 'shot:bateria', 'key:alt-f4', 'sleep:0.5', 'type:camara\n', 'wait:camara: Viendo 640x480 formato 0, imagen 1', 'sleep:2', 'shot:camara']
    q = f'-machine q35,i8042=off -cpu Penryn -smp 2 -smbios type=1,manufacturer=Apple\ Inc.,product=MacBookPro5,,5 -device isa-applesmc -device pci-ohci,id=o -device usb-ehci,id=e -device usb-macbook,id=m,bus=o.0,modelo=0x0237,europeo=1 -device qemu-xhci,id=y -device usb-kbd,bus=y.0 -device usb-tablet,bus=y.0 -audiodev none,id=au -device ich9-intel-hda -device hda-output,audiodev=au -netdev user,id=u -device nforce,netdev=u -device usb-camara,bus=e.0,isight=1 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0'
    r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'uefi', '--no-disk', '--abs', '--no-login', '--out', o, '--timeout', '90', '--port', os.environ.get('PUERTO', '4951'), '--qemu=' + q] + pasos, capture_output=True, text=True,
                       env={**os.environ, 'RU_SMC': 'LKSB=0000,BNum=01,B0RM=0dac,B0FC=1388,BSIn=43,B0AC=04b0,BATP=00'})
    open(os.path.join(o, 'pasos.txt'), 'w').write(r.stdout + r.stderr); t = open(os.path.join(o, 'serial-uefi.log'), errors='replace').read(); os.remove(img)
    mira('entero: arranca con EFI y se entra con su teclado', 'FALLO' not in r.stdout and not re.search('PANICO|panic', t) and 'sesion: escritorio' in t)
    mira('entero: red por cable y camara iSight', 'nforce: cable a 1000 Mbit/s' in t and 'red: IP' in t and re.search(r'encendida, Yuy2 de 640x480, 30 por segundo', t))
    mira('entero: bateria al 70 % y cargando, y teclado con luz', 'mac: con bateria, teclado con luz' in t and 'smc: LKSB = 66 00' in r.stdout)
    mira('entero: F6 sube la luz del teclado y F5 la baja', [x for x in re.findall(r'smc: LKSB = (\w\w) 00', r.stdout)][-4:] == ['66', '7f', '99', '7f']); mira('entero: F1 y F2 cambian el brillo', re.findall(r'\[prueba\] brillo (\d+)', t) == ['90', '80', '90'])
def dormilones():
    """Lo de un Mac que tarda en contestar despues de empezar con los USB (RU_DORMILON, tools/pruebas/camara/dormilon.patch): se insiste hasta que contesta, lo demas
    funciona mientras tanto, y si es la memoria del sistema se puede entrar sin ella. El raton cuelga del mismo controlador que el teclado y el panel."""
    solo, comp = ('o.0', ''), ('e.0', ',masterbus=e.0,firstport=0,num-ports=3')   # el USB 1 por su cuenta, o de companero del USB 2, como en los Mac
    def una(n, dormidos, pasos, como=solo, img='build/zunzun.img', guarda=0):
        o = os.path.join(out, 'dormilon-' + n); os.makedirs(o, exist_ok=True); d = os.path.join(o, 's.img'); shutil.copy(img, d); b, c = como
        q = (f'-machine q35,i8042=off -cpu Penryn -smp 2 -smbios type=1,manufacturer=Apple\\ Inc.,product=MacBookPro5,,5 -device isa-applesmc -device {"ich9-usb-ehci1" if c else "usb-ehci"},id=e,addr=5.7,multifunction=on -device pci-ohci,id=o,addr=5.0,multifunction=on{c} '
             f'-device usb-macbook,id=m,bus={b},modelo=0x0237,europeo=1 -device usb-mouse,bus={b} -device qemu-xhci,id=y -device usb-kbd,bus=y.0 -drive if=none,id=st,format=raw,file={d} -device usb-storage,bus=e.0,drive=st,bootindex=0')
        r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'uefi', '--no-disk', '--no-login', '--out', o, '--timeout', '60', '--port', str(int(os.environ.get('PUERTO', '4951')) + 1 + PUERTOS.index(n)), '--qemu=' + q] + pasos, capture_output=True, text=True,
                           env={**os.environ, 'RU_DORMILON': dormidos, 'RU_SMC': 'LKSB=0000,BNum=01,B0RM=0dac,B0FC=1388,BSIn=43,B0AC=04b0,BATP=00'})
        open(os.path.join(o, 'pasos.txt'), 'w').write(r.stdout + r.stderr); t = open(os.path.join(o, 'serial-uefi.log'), errors='replace').read(); diag = imgfs.get(d, 'ZUNZUN/DIAGNOST.TXT') or imgfs.get(d, 'DIAGNOST.TXT') or b''
        if not guarda: os.remove(d)
        return n, 'FALLO' not in r.stdout and not re.search('PANICO|panic', t), t, diag, d
    PUERTOS = ['mudos', 'nak', 'lento', 'pin', 'sin', 'sin-pin']; TODO = ['wait:vfs: /sys', 'wait:panel de Apple', 'wait:0627:0001']; INTRO = tecla(0x28); LISTA = ['wait:pantalla de inicio', 'wait:panel de Apple', 'wait:0627:0001', 'sleep:1']
    SIN = [*LISTA, *INTRO, 'sleep:3', 'shot:1-espera', 'wait:sistema tarda', 'sleep:1', 'shot:2-que-pasa', *INTRO, 'wait:sin la memoria del sistema', 'wait:sesion: escritorio', 'sleep:2', 'shot:3-sin-ella']
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(4) as ex:
        v = [ex.submit(una, 'mudos', '05ac:0237=3000:mudo:1,46f4:0001=3000:mudo:3', TODO), ex.submit(una, 'nak', '05ac:0237=12000:nak:1', TODO), ex.submit(una, 'lento', '46f4:0001=6000:lento:3,05ac:0237=2000:mudo:3', TODO, comp),
             ex.submit(una, 'pin', '46f4:0001=14000:mudo:3', [*LISTA, *INTRO, 'sleep:2', 'shot:1-espera', 'wait:vfs: /sys', 'wait:crear pin', 'sleep:1', 'type:1234', 'sleep:0.5', 'type:1234', 'wait:pin guardado', 'wait:sesion: escritorio', 'sleep:3'], solo, 'build/zunzun.img', 1),
             ex.submit(una, 'sin', '46f4:0001=34000:mudo:3', [*SIN, 'wait:ha aparecido la memoria', 'sleep:2', 'shot:4-aparece', 'wait:diagnostico guardado', 'sleep:2'])]
        r = {x[0]: x[1:] for x in (f.result() for f in v)}
        r['sin-pin'] = una('sin-pin', '46f4:0001=34000:mudo:3', [*SIN, *TERM, 'wait:ha aparecido la memoria', 'wait:sesion: bloqueada', 'type:33333333333333333333', 'sleep:2', 'shot:4-pide-pin', 'type:0000', 'sleep:2', 'type:1234', 'waitcount:sesion: escritorio|2', 'sleep:1', 'shot:5-dentro', 'wait:diagnostico guardado', 'sleep:2'], solo, r['pin'][3])[1:]
    os.remove(r['pin'][3])
    for n, que in (('mudos', 'el teclado, el panel y la memoria tardan 3 s en contestar'), ('nak', 'el teclado se pasa 12 s diciendo que espere'), ('lento', 'la memoria tarda 6 s en portarse como de USB 2, y el USB 1 es companero')):
        ok, t = r[n][:2]; mira(f'dormilones: {que}, y acaban funcionando', ok and 'ha contestado al intento' in t)
    i = lambda n, x: r[n][1].find(x); mira('dormilones: el raton funciona sin esperar al teclado', 0 < i('mudos', '0627:0001 clase') < i('mudos', '05ac:0237 clase') and 0 < i('nak', '0627:0001 clase') < i('nak', '05ac:0237 clase'))
    mira('dormilones: la memoria aparece mientras se la espera, y se sigue con el PIN', r['pin'][0]); mira('dormilones: se entra sin la memoria; al aparecer se abre, y el diagnostico se guarda', r['sin'][0] and b'intento' in r['sin'][2])
    t = r['sin-pin'][1]; mira('dormilones: si la memoria tiene PIN, al aparecer lo pide', r['sin-pin'][0] and 'PIN incorrectos' not in t and t.find('ha aparecido la memoria') < t.find('sesion: bloqueada') and b'intento' in r['sin-pin'][2])
def nvidia():
    """Lo que paso en el MacBook Pro de 2009 de verdad: el controlador USB 2 escribe su copia de la cola despues de dar el trozo por hecho (RU_EHCI_TARDON). Con la 0.9.1, la
    memoria se identificaba pero no se dejaba leer, y al aparecer tarde dejaba el equipo parado. Y dos cosas mas: que un disco que deja de contestar no pare a los demas, y que el
    teclado sirva aunque no llegue nada por su canal (RU_MACBOOK=mudo)."""
    ENTRA = ['wait:vfs: /sys', 'wait:pantalla de inicio', 'sleep:1', 'key:ret', 'wait:crear pin', 'sleep:1', 'key:tab', 'key:ret', 'wait:sesion: escritorio', 'sleep:2']; CAMARA = [*TERM, 'type:camara\n', 'wait:camara: Viendo', 'sleep:2']
    INTRO = [orden('t:00002800000000000000'), 'sleep:0.6', orden('t:' + '00' * 10), 'sleep:0.4']; FOTO = ['key:ret', 'wait:foto guardada', 'sleep:2']
    v = varias([(f'tardon-{us}', [*ENTRA, *CAMARA, *FOTO], {'RU_EHCI_TARDON': str(us)}) for us in (5, 50)] + [
        ('enferma', [*ENTRA, *CAMARA, 'sleep:12', 'key:ret', 'sleep:2', 'shot:1-atascada', 'key:meta_l', 'sleep:2', 'shot:2-menu', 'key:esc', 'wait:camara: foto ', 'sleep:14', 'key:ret', 'wait:foto guardada', 'sleep:2'], {'RU_DORMILON': '46f4:0001=22000:enferma:26'}),
        ('mudo', ['wait:vfs: /sys', 'wait:pantalla de inicio', *PACIENCIA, *INTRO, 'wait:se le pregunta', 'wait:crear pin', 'sleep:0.6', *tecla(0x2B), *tecla(0x28), 'wait:sesion: escritorio', 'sleep:1'], {'RU_MACBOOK': 'mudo'})], 10)
    for us in (5, 50): ok, t, foto = v[f'tardon-{us}']; mira(f'nvidia: con un USB 2 que escribe sus colas {us} us tarde, la memoria va y la foto se guarda', ok and 'Tarde' not in t and 'dejado de contestar' not in t and bool(foto) and foto[:4] == b'\x89PNG')
    ok, t, foto = v['enferma']; mira('nvidia: la memoria deja de contestar un rato a media foto; al volver ella, las fotos se guardan', ok and 'ha fallado (Tarde)' in t and bool(foto) and foto[:4] == b'\x89PNG')
    a, b = (trozo(f'{out}/nvidia-enferma/{x}.png', 4, 430, 230, 760) for x in ('1-atascada', '2-menu')); mira('nvidia: mientras no contesta, el menu de Inicio se abre', a != b)
    mira('nvidia: el teclado del Mac sirve aunque no mande nada por su canal', v['mudo'][0])
def sordo():
    """Un USB 1 que solo hace caso de los avisos de los aparatos de 1,5 Mbit/s (RU_OHCI_SORDO), que es lo que parecia pasar en ese Mac, y un panel que no sabe contar los dedos
    (RU_MACBOOK=torpe)."""
    INTRO = [orden('t:00002800000000000000'), 'sleep:0.6', orden('t:' + '00' * 10), 'sleep:0.4']; MUEVE = [*dedos(500, (300, 300, 700, 300)), 'sleep:1']
    DENTRO = lambda *a: ['wait:vfs: /sys', 'wait:pantalla de inicio', 'wait:panel de Apple', *a, *INTRO, 'wait:crear pin', 'sleep:0.6', *tecla(0x2B), *tecla(0x28), 'wait:sesion: escritorio', 'sleep:2']
    # desde la segunda tecla que se ve preguntando, se va probando por donde avise
    v = varias([('lista', [*DENTRO(*PACIENCIA), *[*tecla(0x51), 'sleep:0.8'] * 3, 'wait:canal 81: se prueba por la otra lista', 'shot:1-quieto', *MUEVE, 'shot:2-puntero'], {'RU_OHCI_SORDO': '1'}),
                ('torpe', [*DENTRO('sleep:1'), 'wait:como un raton (Ok(([1,', *MUEVE * 4, 'wait:se queda como un raton', 'sleep:0.5', 'shot:1-quieto', *dedos(500, (700, 300, 300, 500)), 'sleep:1', 'shot:2-puntero'], {'RU_MACBOOK': 'torpe'})], 20)
    ve = lambda n: trozo(f'{out}/nvidia-{n}/1-quieto.png', 0, 0, 1280, 760) != trozo(f'{out}/nvidia-{n}/2-puntero.png', 0, 0, 1280, 760)
    mira('sordo: el teclado y el panel del Mac sirven aunque el USB 1 no atienda su lista', v['lista'][0] and 'canal 83: ya avisa' in v['lista'][1] and 'canal 81: ya avisa' in v['lista'][1] and ve('lista'))
    mira('sordo: un panel que no cuenta los dedos acaba moviendo el puntero como un raton', v['torpe'][0] and ve('torpe'))
def teclas():
    """El teclado del MacBook Pro de 2009 de verdad: sus informes llevan un numero delante, y en el mismo van las teclas y la de Expulsar. Hasta la 0.9.3 se atendia esa y las demas
    se perdian. Con el se crea el PIN, se enciende la luz de mayusculas, se escribe en el Terminal y se apaga: con los informes numerados y sin numerar."""
    def letras(t): return [x for c in t for x in tecla(0x28 if c == '\n' else 0x1E + (int(c) + 9) % 10 if c.isdigit() else 4 + ord(c) - 97)]
    PASOS = ['wait:vfs: /sys', 'wait:pantalla de inicio', 'wait:panel de Apple', 'sleep:2', *tecla(0x28), 'wait:crear pin', 'sleep:0.6', *letras('1234'), 'sleep:0.5', *letras('1234'), 'wait:pin guardado', 'wait:sesion: escritorio', 'sleep:2',
             *tecla(0x39), *tecla(0x39), *TERM, *letras('dmesg\n'), 'sleep:0.8', 'shot:1-abajo', *tecla(0x52, fn=1), 'sleep:0.4', 'shot:2-arriba', *letras('apagar\n'), 'exit:20']
    v = varias([('numerado', PASOS, {}), ('sin-numerar', PASOS, {'_mac': ',numero=0'}), ('basura', [*PASOS[:3], *PACIENCIA, 'sleep:3', *tecla(0x28), 'wait:crear pin', 'sleep:1'], {'RU_MACBOOK': 'basura'})], 44)
    ok, t, _ = v['basura']; mira('teclas: si al preguntarle contesta siempre lo mismo, no se le hace caso', ok and 0 < t.find('canal 83: informe de 10') < t.find('sesion: crear pin') and 'se le pregunta' not in t)
    for n, que, lineas in (('numerado', 'numerados, como el de 2009', r'01[x.]{9}'), ('sin-numerar', 'sin numerar', r'[x.]{10}')):
        ok, t, _ = v[n]; r = open(f'{out}/nvidia-{n}/pasos.txt').read(); f = [f'{out}/nvidia-{n}/{x}.png' for x in ('1-abajo', '2-arriba')]
        mira(f'teclas: con informes {que}, el teclado crea el PIN, escribe en el Terminal y apaga', ok and 'se le pregunta' not in t)
        mira(f'teclas: {que}: Fn y arriba es Re Pag', all(map(os.path.exists, f)) and trozo(f[0], 90, 80, 780, 400) != trozo(f[1], 90, 80, 780, 400))
        mira(f'teclas: {que}: la luz de mayusculas se enciende y se apaga', re.findall(r'macbook: luces (\d+)', r)[-2:] == ['2', '0'] and 'esas luces no son' not in r)
        x = re.findall(r'canal 83: informe de 10: (.*)', t); mira(f'teclas: {que}: el registro dice como es el teclado, y no que teclas se pulsan', 'se describe con' in t and x and all(re.fullmatch(lineas, y.strip()) for y in x))
def callado():
    """Un teclado que no manda las teclas por su canal, pero las dice si se le pregunta (RU_MACBOOK=sinteclas); un panel que se calla a los pocos segundos, como hizo el del MacBook Pro
    de 2009 de verdad con la 0.9.2 (calla=N); y dos rarezas que se cuentan de los USB 1: RU_OHCI_ATRASO y RU_OHCI_OLVIDA."""
    INTRO = [orden('t:00002800000000000000'), 'sleep:0.6', orden('t:' + '00' * 10), 'sleep:0.6']; MUEVE = lambda ms, *d: [*dedos(ms, d), f'sleep:{ms / 1000 + 0.6}']
    ENTRA = [*INTRO, 'wait:crear pin', 'sleep:0.6', *tecla(0x2B), 'sleep:0.4', *tecla(0x28), 'wait:sesion: escritorio', 'sleep:2']; DENTRO = ['wait:vfs: /sys', 'wait:pantalla de inicio', 'wait:panel de Apple', 'sleep:2', *ENTRA]
    v = varias([('sinteclas', [*DENTRO[:3], *PACIENCIA, *ENTRA, 'shot:1-quieto', *MUEVE(500, 300, 300, 700, 300), 'shot:2-puntero'], {'RU_MACBOOK': 'sinteclas'}),
                ('calla', [*DENTRO, *MUEVE(2500, 300, 300, 700, 300), *MUEVE(500, 700, 300, 300, 300), 'sleep:7', 'shot:1-quieto', *MUEVE(500, 300, 300, 700, 500), 'shot:2-puntero', *tecla(0x3D), 'sleep:1', 'shot:3-inicio'], {'RU_MACBOOK': 'calla=150'}),
                *((n, [*DENTRO, *MUEVE(1500, 300, 300, 700, 300), *MUEVE(500, 700, 300, 300, 300), 'sleep:1', 'shot:1-quieto', *MUEVE(500, 300, 300, 700, 500), 'shot:2-puntero', *tecla(0x3D), 'sleep:1', 'shot:3-inicio'], {f'RU_OHCI_{n.upper()}': '7'}) for n in ('atraso', 'olvida'))], 40)
    ve = lambda n, a, b: trozo(f'{out}/nvidia-{n}/{a}.png', 0, 0, 1280, 760) != trozo(f'{out}/nvidia-{n}/{b}.png', 0, 0, 1280, 760)
    mira('callado: el teclado del Mac sirve aunque no lleguen las teclas por su canal', v['sinteclas'][0] and 'se le pregunta' in v['sinteclas'][1])
    mira('callado: y el panel, con el', v['sinteclas'][0] and ve('sinteclas', '1-quieto', '2-puntero'))
    mira('callado: un panel que se calla a los pocos segundos vuelve solo', v['calla'][0] and ve('calla', '1-quieto', '2-puntero'))
    mira('callado: y el teclado, con el', v['calla'][0] and ve('calla', '2-puntero', '3-inicio'))
    for n, que, dice in (('atraso', 'un USB 1 que vuelve a escribir una cola vieja', 'ha vuelto atras: se arregla'), ('olvida', 'un USB 1 que se deja un bloque sin apuntar', 'sin apuntar: se arregla')):
        mira(f'callado: {que} no para el teclado ni el panel', v[n][0] and dice in v[n][1] and ve(n, '1-quieto', '2-puntero') and ve(n, '2-puntero', '3-inicio'))
    mira('callado: el registro no cuenta que teclas se pulsan', all(re.fullmatch(r'10: 01[x.]{9}', x.strip()) for t in (v['sinteclas'][1], v['calla'][1]) for x in re.findall(r'canal 83: informe de (.*)', t)))
def varias(q, puerto):
    def una(n, k, pasos, e):
        o = os.path.join(out, 'nvidia-' + n); os.makedirs(o, exist_ok=True); d = os.path.join(o, 's.img'); shutil.copy(os.environ.get('IMAGEN', 'build/zunzun.img'), d)
        q = ('-machine q35,i8042=off -cpu Penryn -smp 2 -smbios type=1,manufacturer=Apple\\ Inc.,product=MacBookPro5,,5 -device isa-applesmc -device usb-ehci,id=e -device pci-ohci,id=o -device usb-macbook,id=m,bus=o.0,modelo=0x0237,europeo=1' + e.get('_mac', '') +
             f' -device usb-mouse,bus=o.0 -device qemu-xhci,id=y -device usb-kbd,bus=y.0 -device usb-camara,bus=e.0,isight=1 -drive if=none,id=st,format=raw,file={d} -device usb-storage,bus=e.0,drive=st,bootindex=0')
        r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'uefi', '--no-disk', '--no-login', '--out', o, '--timeout', '60', '--port', str(int(os.environ.get('PUERTO', '4951')) + puerto + k), '--qemu=' + q] + pasos, capture_output=True, text=True,
                           env={**os.environ, 'RU_SMC': 'LKSB=0000,BNum=01,B0RM=0dac,B0FC=1388,BSIn=43,B0AC=04b0,BATP=00', **e})
        open(os.path.join(o, 'pasos.txt'), 'w').write(r.stdout + r.stderr); t = open(os.path.join(o, 'serial-uefi.log'), errors='replace').read(); f = re.search(r'foto guardada /sys/(\S+)', t)
        foto = imgfs.get(d, f[1]) if f else None; os.remove(d); return 'FALLO' not in r.stdout and 'sistema listo' in t and not re.search('PANICO|panic', t), t, foto
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(4) as ex: return dict(zip([x[0] for x in q], ex.map(lambda k: una(q[k][0], k, *q[k][1:]), range(len(q)))))
def retina():
    """Un MacBook Pro de 2015: EFI, pantalla de 2560x1600, y el teclado, el panel y la memoria por USB 3."""
    o = os.path.join(out, 'retina'); os.makedirs(o, exist_ok=True); img = os.path.join(o, 's.img'); shutil.copy('build/zunzun.img', img)
    pasos = ['wait:vfs: /sys', 'wait:panel de Apple', 'wait:sesion: pantalla de inicio', 'sleep:1', *tecla(0x28), 'wait:sesion: crear pin', 'sleep:0.6', *tecla(0x2B), *tecla(0x28), 'wait:sesion: escritorio', 'sleep:2.5',
             'shot:1-antes', *dedos(400, (200, 300, 450, 300)), 'shot:2-puntero', *tecla(0x3D), 'sleep:0.8', 'shot:3-inicio']
    q = f'-machine q35,i8042=off -cpu Broadwell-v4 -smp 2 -smbios type=1,manufacturer=Apple\\ Inc.,product=MacBookPro12,,1 -device isa-applesmc -device qemu-xhci,id=x -device usb-macbook,id=m,bus=x.0,modelo=0x0273,numero=0 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=x.0,drive=st,bootindex=0'
    r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'uefi', '--no-disk', '--no-login', '--out', o, '--timeout', '90', '--port', os.environ.get('PUERTO', '4951'), '--vga', 'VGA,vgamem_mb=64,xres=2560,yres=1600', '--size', '2560,1600', '--qemu=' + q] + pasos, capture_output=True, text=True,
                       env={**os.environ, 'RU_SMC': 'LKSB=0000,BNum=01,B0RM=0dac,B0FC=1388,BSIn=43,B0AC=04b0,BATP=00'})
    open(os.path.join(o, 'pasos.txt'), 'w').write(r.stdout + r.stderr); t = open(os.path.join(o, 'serial-uefi.log'), errors='replace').read(); os.remove(img)
    mira('retina: arranca con EFI y se entra con su teclado', 'FALLO' not in r.stdout and not re.search('PANICO|panic', t) and 'sesion: escritorio' in t)
    f = [f'{o}/{k}.png' for k in ('1-antes', '2-puntero', '3-inicio')]
    if not all(map(os.path.exists, f)): mira('retina: faltan capturas', False); return
    b = open(f[0], 'rb').read(); mira('retina: la pantalla es de 2560x1600', struct.unpack('>II', b[16:24]) == (2560, 1600))
    p = trozo(f[0], 0, 0, 2560, 400); n = len(p) // 400 // 2560; fila = 2560 * n
    mira('retina: cada punto va al doble', all(p[y * fila:(y + 1) * fila] == p[(y + 1) * fila:(y + 2) * fila] and all(p[y * fila + x * n:y * fila + (x + 1) * n] == p[y * fila + (x + 1) * n:y * fila + (x + 2) * n] for x in range(0, 2560, 2)) for y in range(0, 400, 8)) and len(set(p)) > 8)
    v = [trozo(x, 0, 0, 2560, 1500) for x in f]; mira('retina: un dedo mueve el puntero y F4 abre Inicio', v[0] != v[1] and v[1] != v[2])
def red():
    """La red por cable de los de 2009: a cada velocidad, con paquetes estropeados por medio, y quitando y poniendo el cable."""
    def una(v):
        o = os.path.join(out, f'red-{v}'); os.makedirs(o, exist_ok=True); img = os.path.join(o, 's.img'); shutil.copy('build/zunzun.img', img)
        pasos = ['wait:escritorio listo', f'wait:nforce: cable a {v} Mbit/s', 'wait:red: IP', 'sleep:1', *TERM, 'type:ping 10.0.2.2\n', 'sleep:5', 'shot:ping', 'hmp:set_link n off', 'wait:nforce: sin cable', 'sleep:1', 'hmp:set_link n on', f'waitcount:nforce: cable a {v} Mbit/s|2', 'waitcount:red: IP|2']
        r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--abs', '--img', img, '--out', o, '--timeout', '60', '--port', str(int(os.environ.get('PUERTO', '4951')) + {1000: 0, 100: 1, 10: 2}[v]),
                            f'--qemu=-usb -device usb-tablet -netdev user,id=u -device nforce,id=n,netdev=u,mbps={v},raros=5,chip={0xC912 if v == 100 else 0xC913},debug=1'] + pasos, capture_output=True, text=True)
        open(os.path.join(o, 'pasos.txt'), 'w').write(r.stdout + r.stderr); t = open(os.path.join(o, 'serial-bios.log'), errors='replace').read(); os.remove(img); return v, r.stdout + r.stderr, t
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(3) as ex:
        for v, r, t in ex.map(una, (1000, 100, 10)):
            mira(f'red a {v}: hay direccion, y otra vez al volver a enchufar el cable', 'FALLO' not in r and not re.search('PANICO|panic', t) and '(NVIDIA nForce)' in t)
            n = re.findall(r'bytes es poco|no dice que acaba|nforce: mando: |nforce: salida: .*', r); mira(f'red a {v}: lo que manda esta bien hecho', not n and 'nforce: en marcha' in r); print('   ', *re.findall(r'nforce: .*|red: IP.*', t)[:6], sep='\n    ')
def formato():
    """Una memoria normal pasa al formato de Mac sin perder archivos, y arranca por EFI, por BIOS y con el cargador en una particion aparte."""
    o = os.path.join(out, 'formato'); os.makedirs(o, exist_ok=True); img = os.path.join(o, 'm.img'); shutil.copy('build/zunzun.img', img); os.truncate(img, 256 << 20)
    def manda(*a, **k): return subprocess.run(a, capture_output=True, text=True, **k)
    def conecta(f): return manda('hdiutil', 'attach', '-imagekey', 'diskimage-class=CRawDiskImage', '-nomount', f).stdout.split()[0]
    def dentro(d, hace):
        manda('diskutil', 'mount', d + 's1'); v = re.search(r'Mount Point: +(.+)', manda('diskutil', 'info', d + 's1').stdout).group(1); r = hace(v); manda('diskutil', 'unmount', d + 's1'); return r
    def archivos(v): return {os.path.relpath(os.path.join(a, x), v): open(os.path.join(a, x), 'rb').read() for a, _, c in os.walk(v) if '/.' not in a[len(v):] for x in c if not x.startswith('.')}
    d = conecta(img)
    try:
        def nota(v): open(os.path.join(v, 'NOTA.TXT'), 'w').write('del usuario\n'); return archivos(v)
        antes = dentro(d, nota); r = manda(sys.executable, '-I', 'tools/actualizar_usb.py', d, env={**os.environ, 'MAC': '1', 'IMAGEN': '1', 'DE': 'build'})
        mira('formato: se cambia de formato' + ('' if not r.returncode else ' ' + (r.stdout + r.stderr)[-300:]), not r.returncode); mira('formato: los archivos siguen iguales', dentro(d, archivos) == antes)
        t = manda('gpt', '-r', 'show', d).stdout; mira('formato: reparto GUID con sus dos copias', 'Pri GPT header' in t and 'Sec GPT header' in t and '48465300-0000-11AA-AA11-00306543ECAC' in t)
        manda('diskutil', 'unmount', d + 's1'); manda('diskutil', 'unmount', d + 's2'); mira('formato: las dos particiones estan sanas', not manda('fsck_msdos', '-n', d + 's1').returncode and not manda('fsck_hfs', '-n', '-f', d + 's2').returncode)
        manda('diskutil', 'mount', d + 's2'); v = re.search(r'Mount Point: +(.+)', manda('diskutil', 'info', d + 's2').stdout).group(1); t = manda('bless', '--info', v).stdout
        mira('formato: Apple lo da por volumen de arranque', re.search(r'Blessed System File is .*/System/Library/CoreServices/boot.efi', t) is not None and open(v + '/System/Library/CoreServices/boot.efi', 'rb').read() == open('build/BOOTX64.EFI', 'rb').read())
    finally: manda('hdiutil', 'detach', '-force', d)
    # el firmware de QEMU no lee los volumenes de Apple: se cambia por uno FAT12 con el mismo cargador, y se quita el de la particion del sistema
    ap = os.path.join(o, 'aparte.img'); shutil.copy(img, ap); d = conecta(ap)
    try:
        def quita(v): e = os.path.join(v, 'EFI/BOOT/BOOTX64.EFI'); manda('chflags', 'nouchg', e); os.remove(e)
        dentro(d, quita); manda('diskutil', 'unmount', d + 's2'); manda('newfs_msdos', '-F', '12', '-v', 'CARGADOR', d + 's2'); v = os.path.join(o, 'v'); os.makedirs(v, exist_ok=True)
        r = manda('mount', '-t', 'msdos', d + 's2', v)         # diskutil no monta FAT en una particion marcada como de Apple
        if r.returncode: mira('formato: no se puede montar el cargador aparte: ' + r.stderr, False); return
        os.makedirs(v + '/EFI/BOOT', exist_ok=True); shutil.copyfile('build/BOOTX64.EFI', v + '/EFI/BOOT/BOOTX64.EFI'); manda('umount', v)
    finally: manda('hdiutil', 'detach', '-force', d)
    p = []
    for k, (n, modo, f) in enumerate((('efi', 'uefi', img), ('bios', 'bios', img), ('aparte', 'uefi', ap))):
        c = os.path.join(o, n); os.makedirs(c, exist_ok=True); q = f'-machine {"q35" if modo == "uefi" else "pc"} -snapshot -device usb-ehci,id=e -drive if=none,id=st,format=raw,file={f} -device usb-storage,bus=e.0,drive=st,bootindex=0'
        p.append((n, c, modo, subprocess.Popen([sys.executable, '-I', 'tools/vm.py', '--mode', modo, '--no-disk', '--abs', '--no-login', '--out', c, '--timeout', '55', '--port', str(int(os.environ.get('PUERTO', '4951')) + k), '--qemu=' + q, 'wait:vfs: /sys', 'wait:sesion: pantalla de inicio'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)))
    for n, c, modo, x in p:
        r = x.communicate()[0]; t = open(os.path.join(c, f'serial-{modo}.log'), errors='replace').read(); mira(f'formato: arranca y monta la memoria ({n})', not x.returncode and 'FALLO' not in r and 'vfs: /sys (fat32)' in t and not re.search('PANICO|panic', t))
    os.remove(img); os.remove(ap)
enteros = [f for f in (entero, retina, red, dormilones, nvidia, sordo, teclas, callado, formato) if f.__name__ in sys.argv[2:]]
if enteros: [f() for f in enteros]; sys.exit(mal > 0)
mandos = [a for a in sys.argv[2:] if a in MANDOS] or ['xhci', 'uhci', 'ohci']; modelos = [a for a in sys.argv[2:] if a.startswith('0x')] or ['0x0237']
for m in mandos:
    for modelo in modelos:
        # ademas de lo del Mac hay un raton y un teclado normales: con ellos se llega a cada sitio, y el panel hace el resto
        n = f'{m}-{modelo[2:]}'; o = os.path.join(out, n); os.makedirs(o, exist_ok=True); img = os.path.join(o, 's.img'); shutil.copy('build/zunzun.img', img)
        pasos = ['wait:vfs: /sys', 'wait:panel de Apple', 'wait:sesion: pantalla de inicio', 'sleep:1', *tecla(0x28), 'wait:sesion: crear pin', 'sleep:0.6', *tecla(0x2B), *tecla(0x28), 'wait:sesion: escritorio', 'sleep:2.5',
            *tecla(0x45), *tecla(0x45), *tecla(0x44), *tecla(0x43), *tecla(expulsar=1), 'wait:captura /sys/DOCS/Capturas', 'sleep:0.5',
            'move:598,14', 'sleep:0.4', *dedos(60, (300, 300)), 'sleep:0.6', *dedos(200, (300, 300), hundido=1), 'sleep:0.6',
            'move:640,300', 'sleep:0.3', 'shot:1-quieto', *dedos(400, (200, 300, 450, 300)), 'shot:2-puntero', *dedos(60, (500, 350), (700, 360)), 'shot:3-derecho', *tecla(0x29), 'sleep:0.4',
            *TERM, 'type:dmesg\n', 'sleep:0.8', 'move:400,300', 'sleep:0.4', 'shot:4-abajo', *dedos(400, (300, 500, 300, 100), (500, 500, 500, 100)), 'sleep:0.4', 'shot:5-arriba', *dedos(400, (300, 200, 300, 400), (500, 200, 500, 400)), 'sleep:0.4', 'shot:6-abajo',
            *tecla(0x52, fn=1), 'sleep:0.4', 'type:apagar\n', 'exit:20']
        r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--abs', '--no-login', '--img', img, '--out', o, '--timeout', '60', '--port', os.environ.get('PUERTO', '4951'), f'--qemu=-machine pc,i8042=off -device {MANDOS[m]},id=x -device usb-macbook,id=m,bus=x.0,modelo={modelo} -device qemu-xhci,id=y -device usb-kbd,bus=y.0 -device usb-tablet,bus=y.0'] + pasos, capture_output=True, text=True)
        open(os.path.join(o, 'pasos.txt'), 'w').write(r.stdout + r.stderr); t = open(os.path.join(o, 'serial-bios.log'), errors='replace').read(); os.remove(img)
        mira(f'{n}: entra con el teclado y llega al final', not r.returncode and 'FALLO' not in r.stdout and not re.search('PANICO|panic', t))
        if not all(os.path.exists(f'{o}/{k}.png') for k in ('1-quieto', '2-puntero', '3-derecho', '4-abajo', '5-arriba', '6-abajo')): mira(f'{n}: faltan capturas', False); continue
        mira(f'{n}: volumen, silencio y captura con la fila de arriba', re.findall(r'\[prueba\] volumen (\d+), silencio (\d)', t) == [('90', '0'), ('95', '0'), ('90', '0'), ('90', '1')] and 'captura /sys/DOCS/Capturas' in t)
        mira(f'{n}: un toque pulsa, y hundir el panel tambien', t.count('escritorio categoria 5 ') == 2)
        v = [trozo(f'{o}/{k}.png', 0, 0, 1280, 760) for k in ('1-quieto', '2-puntero', '3-derecho')]; mira(f'{n}: un dedo mueve el puntero, y un toque con dos abre el menu', v[0] != v[1] and v[1] != v[2])
        v = [trozo(f'{o}/{k}.png', 90, 80, 780, 400) for k in ('4-abajo', '5-arriba', '6-abajo')]; mira(f'{n}: dos dedos desplazan el Terminal', v[0] != v[1] and v[1] != v[2])
sys.exit(mal > 0)
