#!/usr/bin/env python3
"""Prueba del WiFi de los MacBook de 2008 a 2010 (Broadcom BCM4322) con una tarjeta y un aire de mentira: tools/pruebas/broadcom.
Hace falta el QEMU de pruebas (tools/pruebas/camara/qemu.sh); en la carpeta que diga RU_FIRMWARE_BROADCOM, los archivos del programa de la
tarjeta, que no estan en el proyecto (los tres que saca tools/firmware_b43.py y los dos de linux-firmware); y build/polen/PRUEBA.ZPK, para mover
datos.
  QEMU=.../qemu-system-x86_64 RU_FIRMWARE_BROADCOM=CARPETA brcm_test.py DIR_SALIDA DIR_DISCOS [caso ...]      A_LA_VEZ=2"""
import hashlib, os, random, re, shutil, signal, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
AQUI = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, AQUI); import imgfs
FW = os.environ.get('RU_FIRMWARE_BROADCOM', ''); ARCHIVOS, OTROS = ['ucode16_mimo.fw', 'n0initvals16.fw', 'n0bsinitvals16.fw'], ['bcm43xx-0.fw', 'bcm43xx_hdr-0.fw']; PAQUETE = 'build/polen/PRUEBA.ZPK'
CASA, CLAVE = 'Casa de pruebas', 'contrasena-de-prueba'   # las de aire.rs
src = open(AQUI + '/polen_test.py', encoding='utf8').read(); ns = {}; exec(src[src.index('FAM = '):src.index('def vm(')], ns); TERM = ns['TERM']

class Web(BaseHTTPRequestHandler):   # lo que baja y sube RED.PY, con su suma
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def da(self, b, h=''): self.send_response(200); self.send_header('X-Suma', h); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self): b = random.Random(7).randbytes(int(self.path.rsplit('/', 1)[1])); self.da(b, hashlib.sha1(b).hexdigest())
    def do_POST(self): self.da(hashlib.sha1(self.rfile.read(int(self.headers['Content-Length']))).hexdigest().encode())

def clave(red): return hashlib.pbkdf2_hmac('sha1', CLAVE.encode(), red.encode(), 4096, 32).hex()
def recuerda(red, abierta=False): return {'ZUNZUN/WIFI.TXT': f'red {red.encode().hex()} {"-" if abierta else clave(red)}\n'}
BOOT = ['wait:escritorio listo', 'wait:wifi: lista', 'wait:red: wlan0', 'sleep:2']
DENTRO = ['wait:escritorio listo', 'wait:wifi: conectada', 'wait:red: IP 10.0.2.15']
RED = ['click:957,782', 'wait:[prueba] ventana de red', 'wait:[prueba] wifi fila ' + CASA, 'wait:[prueba] wifi fila Trastero', 'sleep:0.6']
def en(que, nombre): return 'clicklog:\\[prueba\\] wifi ' + que + ' ' + nombre + ' @(\\d+),(\\d+)'
def entra(red, n=1): return [en('fila', red), f'waitcount:[prueba] wifi clave {red}|{n}', 'sleep:0.4', 'type:' + CLAVE + '\\n']
def orden(q): return f'hmp:qom-set /machine/peripheral/wifi orden {q}'
def baja(b, s): return TERM + [f'type:polen --prueba /sys/DOCS/POLEN/PRUEBA.ZPK /usr/bin/python3 /zunzun/sys/DOCS/POLEN/RED.PY 10.0.2.2:{web.server_port} {b} {s}\n']
FIN = ['wait:(polen) termino', 'sleep:0.5']

def lee_fw(l): return {'ZUNZUN/FIRMWARE/' + a: open(os.path.join(FW, a), 'rb').read() for a in l}
def corre(caso, pasos, puerto, tarjeta='', aire=(), pon=None, firmware=True, timeout=90, extra=''):
    if caso in ('trece', 'unacola', 'apagon', 'noarranca'): tarjeta += ',placa=otra'   # la otra placa, con el amplificador dentro del chip; los demas, con la del MacBook Pro de 2009
    img = os.path.join(K, f'brcm-{caso}.img'); subprocess.check_call(['cp', '-c', base, img] if sys.platform == 'darwin' else ['cp', base, img]); o = os.path.join(out, caso); shutil.rmtree(o, ignore_errors=True); os.makedirs(o)
    todo = {'ZUNZUN/WIFI-SIMULADA.TXT': 'marcas de prueba\n'}; todo.update(pon or {})
    if firmware is True: todo.update(lee_fw(ARCHIVOS + OTROS))
    elif firmware: todo.update(firmware)
    with candado: imgfs.put(img, todo)
    a, t, c, r = puerto + 1, puerto + 2, puerto + 3, puerto + 4; diario = os.path.join(o, 'tarjeta.txt'); udp = lambda n, l, m: f'-netdev dgram,id={n},local.type=inet,local.host=127.0.0.1,local.port={l},remote.type=inet,remote.host=127.0.0.1,remote.port={m}'
    ap = subprocess.Popen([f'{H}/aire', str(a), str(t), str(c), str(r)] + list(aire), stdout=open(os.path.join(o, 'aire.txt'), 'w'))
    q = f'-nic none -cpu Penryn -device usb-ehci,id=e -device usb-kbd,bus=e.0 -device usb-tablet,bus=e.0 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0 ' \
        + f'{udp("w", t, a)} -device brcm,id=wifi,netdev=w,mac=00:25:00:11:22:33,programa={os.path.join(FW, ARCHIVOS[0])},ajeno={os.path.join(FW, OTROS[0])},diario={diario}{tarjeta} ' \
        + f'{udp("l", r, c)} -netdev user,id=u -netdev hubport,id=h1,hubid=0,netdev=l -netdev hubport,id=h2,hubid=0,netdev=u ' + extra
    try:
        with open(o + '.txt', 'w') as f:
            v = subprocess.call([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--mem', '2048', '--out', o, '--timeout', str(timeout), '--port', str(puerto), '--qemu', q] + pasos, stdout=f, stderr=subprocess.STDOUT)
    finally: ap.send_signal(signal.SIGTERM); ap.wait()
    lee = lambda x: open(x, errors='replace').read()
    log, dia, air = lee(os.path.join(o, 'serial-bios.log')), lee(diario), lee(os.path.join(o, 'aire.txt')); mal = []
    if v: mal.append('no acaba: ' + next((l for l in lee(o + '.txt').splitlines() if 'FALLO' in l), 'mira ' + o + '.txt'))
    mal += ['tarjeta: ' + l for l in dia.splitlines() if 'MAL' in l][:8] + ['aire: ' + l for l in air.splitlines() if 'MAL' in l][:8]
    if not os.environ.get('DEJA'): os.remove(img)
    return mal, log, dia, air
def falta(log, *marcas): return [f'falta {m!r}' for m in marcas if m not in log]
def trafico(log, minimo=0.0):   # lo que dice RED.PY
    v = re.findall(r'RED (baja|sube) (bien|MAL) \d+ bytes ([\d.]+) MB/s', log)
    return ([] if 'RED fin bien' in log and all(float(x[2]) >= minimo for x in v) else ['los datos: ' + str(re.findall(r'RED [^\r\n]*', log))]), ', '.join(f'{a} {x} MB/s' for a, _, x in v)

# ---- los casos: cada uno da lo que ha ido mal y algo que contar ----
def normal(p):   # a mano: la lista, la contrasena, y mover datos
    mal, log, dia, air = corre('normal', BOOT + RED + ['shot:lista'] + entra(CASA) + ['wait:wifi: conectada', 'wait:red: IP 10.0.2.15', 'wait:[prueba] wifi conectada', 'sleep:1', 'shot:dentro', 'key:esc', 'sleep:0.5'] + baja(3, 2) + FIN, p)
    m, t = trafico(log); return mal + m + falta(log, 'BCM4322', 'wifi: programa de Broadcom 666.2', 'wifi: radio encendida', 'wifi: radio ajustada', 'wifi: la primera trama ha llegado'), t
def usada(p):    # la dejo en marcha quien arranco el equipo, y dormida; entra sola en la red recordada
    mal, log, dia, air = corre('usada', DENTRO + baja(1, 1) + FIN, p, ',usada=on,dormida=on', pon=recuerda(CASA)); m, t = trafico(log); return mal + m + falta(log, 'la tarjeta estaba dormida (D3)', 'wifi: red recordada'), t
def apagada(p):  # con el cristal apagado, la version que solo va a 2,4 GHz y un enlace mas antiguo; red abierta y solo 802.11b
    mal, log, dia, air = corre('apagada', DENTRO + baja(0.5, 0.3) + FIN, p, ',cristal=off,aparato=0x432c,enlace=8', pon=recuerda('Radio vieja', True)); m, t = trafico(log); return mal + m + falta(log, '14e4:432c', 'canal 3'), t
def trece(p):    # el canal 13, en el que solo se escucha, con tramas perdidas, repetidas y raras y lejos: hay que ir mas despacio
    mal, log, dia, air = corre('trece', DENTRO + baja(1.5, 1) + FIN, p, ',tardona=5', ('pierde=20', 'tope=48', 'repite=6', 'qos=3', 'relleno=4'), pon=recuerda('Trastero')); m, t = trafico(log)
    v = {int(a): int(b) for a, b in re.findall(r'(\d+): (\d+)', (re.findall(r'suyas \d+ \(\{([^}]*)\}', air) or [''])[-1])}; tarde = sum(n for a, n in v.items() if a > 48)
    return mal + m + falta(log, 'canal 13') + ([] if sum(v.values()) and tarde < sum(v.values()) * 0.3 else [f'no baja de velocidad: {v}']), t + f', velocidades {v}'
def busca(p):    # buscar redes sin salirse de la suya ni perder nada
    mal, log, dia, air = corre('busca', DENTRO + baja(6, 3) + ['wait:RED baja', 'click:957,782', 'wait:[prueba] ventana de red', 'waitcount:[prueba] wifi buscar -|1', 'sleep:0.3', en('buscar', '-'), 'sleep:5', 'shot:lista', en('buscar', '-')] + FIN + ['sleep:3'], p, pon=recuerda(CASA)); m, t = trafico(log)
    d = re.findall(r'durmio (\d+) veces y se le guardaron (\d+)', air); return mal + m + (['no se fue a mirar otros canales'] if not d or int(d[-1][0]) < 12 else []) + ([x for x in air.splitlines() if 'no ha dicho que durmiera' in x][:3]), t + (f', durmio {d[-1][0]} veces y se le guardaron {d[-1][1]}' if d else '')
def cuelga(p):   # el programa se queda colgado a media descarga: se arranca otra vez y sigue
    mal, log, dia, air = corre('cuelga', DENTRO + baja(8, 2) + ['wait:python3', 'sleep:9', orden('averia:cuelga')] + FIN, p, pon=recuerda(CASA)); m, t = trafico(log); return mal + m + falta(log, 'wifi: la tarjeta no dice nada', 'se vuelve a arrancar (1)'), t
def muda(p):     # la tarjeta deja de contestar para siempre: el equipo sigue como si nada
    mal, log, dia, air = corre('muda', DENTRO + ['sleep:2', orden('averia:muda'), 'wait:wifi: la tarjeta ha dejado de contestar', 'sleep:4'] + TERM + ['wait:se deja apagada', 'sleep:1', 'click:957,782', 'wait:[prueba] ventana de red', 'sleep:1', 'shot:red'], p, pon=recuerda(CASA)); return mal, ''
def unacola(p):  # si no dice nada de lo que se le manda, se prueba con las colas de la otra manera
    mal, log, dia, air = corre('unacola', DENTRO + baja(1, 1) + FIN, p, ',unacola=on', ('una=1',), pon=recuerda(CASA)); m, t = trafico(log); return mal + m + falta(log, 'colas a una'), t
def inunda(p):   # de golpe, mas tramas de las que caben; y el punto de acceso la echa a los 20 segundos
    mal, log, dia, air = corre('inunda', DENTRO + baja(4, 2) + FIN + ['wait:wifi: conectando', 'waitcount:wifi: conectada|2', 'waitcount:red: IP 10.0.2.15|2'], p, '', ('inunda=250', 'echa=20'), pon=recuerda(CASA)); m, t = trafico(log)
    h = re.findall(r'sin hueco (\d+)', dia); return mal + m + (['no se llego a llenar'] if not h or not int(h[-1]) else []), t + (f', sin hueco {h[-1]}' if h else '')
def apagon(p):   # la red desaparece 25 segundos y vuelve
    mal, log, dia, air = corre('apagon', DENTRO + ['wait:(se ha perdido la señal)', 'waitcount:wifi: conectada|2', 'sleep:2'] + baja(1, 1) + FIN, p, '', ('apagon=6',), pon=recuerda(CASA)); m, t = trafico(log); return mal + m, t
def terco(p):    # sus motores no llegan a decir que estan parados: se sigue, y anda
    mal, log, dia, air = corre('terco', DENTRO + ['sleep:0.5'] + baja(1, 1) + FIN, p, ',terco=on', pon=recuerda(CASA)); m, t = trafico(log); return mal + m + falta(log, 'hay motores que no dicen que estén parados (100)'), t
def grados(p):   # se calienta: hay que volver a ajustar la radio, sin que se corte nada
    mal, log, dia, air = corre('grados', DENTRO + ['sleep:3', orden('grados:75'), 'wait:radio ajustada otra vez'] + baja(1, 1) + FIN, p, pon=recuerda(CASA)); m, t = trafico(log); return mal + m + falta(log, 'wifi: de 50 a 74'), t
def archivos(p): # sin el programa de la tarjeta, o con uno cambiado, se dice y no se usa
    f = lee_fw(ARCHIVOS); b = bytearray(f['ZUNZUN/FIRMWARE/' + ARCHIVOS[0]]); b[5000] ^= 1; f['ZUNZUN/FIRMWARE/' + ARCHIVOS[0]] = bytes(b)
    mal, log, dia, air = corre('archivos', ['wait:escritorio listo', 'wait:no es el archivo de Broadcom', 'sleep:3', 'click:957,782', 'wait:[prueba] ventana de red', 'sleep:1', 'shot:red'], p, firmware=f)
    return mal + (['se ha puesto en marcha con un programa cambiado'] if 'el programa arranca' in dia else []), ''
def instala(p):  # sin el programa: la ventana de red lo ofrece, se pone (del controlador para Linux) y la tarjeta anda sin reiniciar; y se quita sin dejar nada
    z = os.environ.get('RU_CONTROLADOR', '')
    if not os.path.exists(z): return [], 'sin RU_CONTROLADOR no se prueba'
    mal, log, dia, air = corre('instala', ['wait:escritorio listo', 'wait:wifi: falta ZUNZUN/FIRMWARE/', 'click:957,782', 'wait:[prueba] ventana de red', 'wait:[prueba] wifi programa', 'sleep:0.5', 'shot:falta', en('programa', '-'), 'wait:[prueba] brcm abierto, falta, tarjeta 1', 'sleep:0.6', 'shot:ofrece', 'key:esc']
        + TERM + ['type:brcm /sys/DOCS/DRIVER.BZ2\n', 'wait:[prueba] brcm guardado', 'sleep:0.5', 'shot:puesto', 'wait:wifi: lista', 'wait:wifi: conectada', 'wait:red: IP 10.0.2.15', 'key:esc', 'sleep:1', 'click:957,782', 'waitcount:[prueba] ventana de red|2', 'sleep:1.5', 'shot:dentro'], p, pon={**recuerda(CASA), 'DOCS/DRIVER.BZ2': open(z, 'rb').read()}, firmware=None, timeout=200)
    return mal, ''
def ajeno(p):    # solo con el programa que Broadcom deja repartir, que es para otras: se dice, y en cuanto aparece otra memoria con el bueno, anda
    m2 = os.path.join(K, 'brcm-ajeno2.img'); subprocess.check_call(['cp', '-c', base, m2] if sys.platform == 'darwin' else ['cp', base, m2])
    with candado: imgfs.put(m2, lee_fw(ARCHIVOS))
    mal, log, dia, air = corre('ajeno', ['wait:escritorio listo', 'wait:es para otras', 'wait:wifi: falta ZUNZUN/FIRMWARE/ucode16_mimo.fw, n0initvals16.fw, n0bsinitvals16.fw', 'sleep:1', 'click:957,782', 'wait:[prueba] ventana de red', 'sleep:1', 'shot:falta',
        'hmp:device_add usb-storage,bus=e.0,drive=dos,id=otra', 'wait:wifi: lista', 'wait:wifi: conectada', 'wait:red: IP 10.0.2.15', 'sleep:1', 'shot:dentro'], p, pon=recuerda(CASA), firmware=lee_fw(OTROS), extra=f'-drive if=none,id=dos,format=raw,file={m2} ')
    os.remove(m2); return mal + ([] if dia.count('ese programa no es para esta tarjeta') == 2 else ['no se probo de las dos maneras']), ''
def manera(p, como, marca):   # la primera manera de ponerla en marcha no le va: hay que probar la otra
    mal, log, dia, air = corre('no' + como, DENTRO + ['sleep:1'], p, ',quiere=corta,sino=' + como, pon=recuerda(CASA)); return mal + falta(log, marca, 'el programa va por', 'wifi: relojes') + ([] if 'de la manera corta' in dia else ['no se probo de la manera corta']), ''
def noarranca(p): return manera(p, 'arranca', 'el programa no arranca, puesto en marcha de la manera Entera')
def nolee(p): return manera(p, 'lee', 'no puede leer o escribir en la memoria')
def nooye(p): return manera(p, 'oye', 'no oye nada en ningún canal')
def nunca(p):    # no hay manera: se dice, y el equipo sigue como si nada
    mal, log, dia, air = corre('nunca', ['wait:escritorio listo', 'wait:intento 4 de 4', 'waitcount:wifi: el programa no arranca|4', 'sleep:2', 'click:957,782', 'wait:[prueba] ventana de red', 'sleep:1', 'shot:red', 'key:esc'] + TERM + ['type:apagar\n', 'exit:20'], p, ',quiere=nunca')
    return mal + ([] if dia.count('de la manera') == 0 and dia.count('puesta en marcha entera') == 2 and dia.count('puesta en marcha corta') == 2 else ['no se probo dos veces de cada manera']), ''
def siempre(p):  # arranca, pero falla una y otra vez: se deja apagada, y apagar el equipo no la espera
    mal, log, dia, air = corre('siempre', ['wait:escritorio listo', 'wait:falla una y otra vez; se deja apagada', 'sleep:1', 'click:957,782', 'wait:[prueba] ventana de red', 'sleep:1', 'shot:red', 'key:esc'] + TERM + ['type:apagar\\n', 'exit:20'], p, ',quiere=nunca,sino=lee', pon=recuerda(CASA)); l = [x for x in dia.splitlines() if 'males;' not in x]
    return mal + (['ha esperado a la tarjeta'] if 'no se ha podido parar' in log else []) + ([] if l and 'la radio se queda apagada' in l[-1] else ['la tarjeta se queda en marcha: ' + (l or [''])[-1]]), ''
def adios(p):    # al apagar el equipo, la tarjeta queda parada
    mal, log, dia, air = corre('adios', DENTRO + ['sleep:1'] + TERM + ['type:apagar\n', 'exit:20'], p, pon=recuerda(CASA)); l = [x for x in dia.splitlines() if 'males;' not in x]
    return mal + falta(log, 'wifi: tarjeta parada en') + ([] if l and 'la radio se queda apagada' in l[-1] else ['la tarjeta se queda en marcha: ' + (l or [''])[-1]]), ''.join(re.findall(r'tarjeta parada en \d+ ms', log))
CASOS = {f.__name__: f for f in (normal, usada, apagada, trece, busca, cuelga, muda, unacola, inunda, apagon, grados, archivos, instala, ajeno, noarranca, nolee, nooye, nunca, siempre, terco, adios)}

if __name__ == '__main__':
    out, K = sys.argv[1], sys.argv[2]; os.makedirs(out, exist_ok=True); os.makedirs(K, exist_ok=True); candado = threading.Lock()
    if not all(os.path.exists(os.path.join(FW, a)) for a in ARCHIVOS + OTROS): print('brcm: sin RU_FIRMWARE_BROADCOM, no se prueba el WiFi de los Mac'); sys.exit(0)
    if not os.path.exists(PAQUETE): print('brcm: falta ' + PAQUETE); sys.exit(0)
    H = 'build/rs/h'; os.makedirs(H, exist_ok=True); RC = [shutil.which('rustup') or '/opt/homebrew/bin/rustup', 'run', '1.100.0', 'rustc', '--edition', '2024', '-O']
    subprocess.check_call(RC + ['--crate-type', 'rlib', '--crate-name', 'ru_wifi', '-o', f'{H}/libru_wifi_aire.rlib', 'rust/wifi/lib.rs'])
    subprocess.check_call(RC + ['-A', 'dead_code', '--extern', f'ru_wifi={H}/libru_wifi_aire.rlib', '-o', f'{H}/aire', 'tools/pruebas/broadcom/aire.rs'])
    base = os.path.join(K, 'brcm-base.img')
    if not (os.path.exists(base) and os.path.getmtime(base) > os.path.getmtime('build/zunzun.img')):
        d = os.path.join(K, 'docs', 'POLEN'); shutil.rmtree(d, ignore_errors=True); os.makedirs(d); shutil.copy(PAQUETE, d); shutil.copy(AQUI + '/pruebas/tcp/red.py', d + '/RED.PY')
        subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', 'build/INITRD.BIN', 'docs/LEEME.TXT', base, '--disk-bytes', str(400 << 20), '--docs', d], check=True, stdout=subprocess.DEVNULL); os.truncate(base, 400 << 20)
    web = ThreadingHTTPServer(('127.0.0.1', 0), Web); web.handle_error = lambda *a: None; threading.Thread(target=web.serve_forever, daemon=True).start()
    ok = True; quiere = sys.argv[3:] or list(CASOS)
    with ThreadPoolExecutor(int(os.environ.get('A_LA_VEZ', 2))) as h:
        for c, r in [(c, h.submit(CASOS[c], 6101 + 10 * list(CASOS).index(c))) for c in quiere]:
            m, t = r.result(); print(f'brcm {c}: ' + ('bien' if not m else 'FALLO') + (f' ({t})' if t else ''), flush=True); [print('   ', x) for x in m]; ok &= not m
    print('brcm: bien' if ok else 'brcm: FALLO'); sys.exit(0 if ok else 1)
