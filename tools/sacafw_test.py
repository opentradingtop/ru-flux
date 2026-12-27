#!/usr/bin/env python3
"""«Programa del WiFi Broadcom» (user/apps/brcm.c): descargarlo, comprobarlo, guardarlo y quitarlo sin dejar restos.
Uso: RU_CONTROLADOR=archivo.tar.bz2 sacafw_test.py CARPETA [baja malos quita invitado]
El archivo lo hace la prueba de rust/sacafw a partir de los tres del programa (RU_FIRMWARE_BROADCOM), que no van en el proyecto; la direccion es de aqui."""
import concurrent.futures, http.server, os, sys, threading, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); out = os.path.abspath(sys.argv[1]); TODO = os.path.abspath(os.environ.get('RU_CONTROLADOR', 'no')); from banco import *
PUERTO = int(os.environ.get('PUERTO', 5410)); FW = os.environ.get('RU_FIRMWARE_BROADCOM', ''); N = ['ucode16_mimo.fw', 'n0initvals16.fw', 'n0bsinitvals16.fw']
if not os.path.exists(TODO) or not os.path.exists(os.path.join(FW, N[0])): print('sacafw: sin RU_CONTROLADOR y RU_FIRMWARE_BROADCOM no se prueba'); sys.exit(0)
bueno = open(TODO, 'rb').read(); piezas = {n: open(os.path.join(FW, n), 'rb').read() for n in N}; pedidos = []
class Web(http.server.BaseHTTPRequestHandler):
    def log_message(s, *a): pass
    def do_GET(s):
        pedidos.append(s.path)
        if s.path == '/va': s.send_response(302); s.send_header('Location', '/bueno'); s.send_header('Content-Length', '0'); s.end_headers(); return
        if s.path not in ('/bueno', '/cortado', '/lento'): s.send_response(404); s.send_header('Content-Length', '0'); s.end_headers(); return
        s.send_response(200); s.send_header('Content-Length', str(len(bueno))); s.end_headers()
        if s.path == '/bueno': s.wfile.write(bueno)
        elif s.path == '/cortado': s.wfile.write(bueno[:len(bueno) // 2])
        else:
            for i in range(0, len(bueno), 65536):
                s.wfile.write(bueno[i:i + 65536]); time.sleep(0.4)
web = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Web); web.handle_error = lambda *a: None; threading.Thread(target=web.serve_forever, daemon=True).start(); U = f'http://10.0.2.2:{web.server_port}'
RED = ['wait:red: IP']; PON = ['wait:[prueba] brcm abierto', 'sleep:0.6', 'key:ret']; Y = 235 - 20 + 330 - 34; CERRAR = ['key:esc', 'sleep:0.5']   # la ventana, en 1280x800
def hay(img): return [n for n in N if imgfs.get(img, 'ZUNZUN/FIRMWARE/' + n) == piezas[n]]
def baja():
    img = disco(out, 'baja', {}, 'idioma=0\n'); t = vm(out, 'baja', img, INI + RED + TERM + [f'type:brcm {U}/va\n', 'wait:[prueba] brcm abierto, falta, tarjeta 0', 'sleep:0.6', 'shot:antes', 'key:ret', 'wait:[prueba] brcm guardado', 'sleep:0.6', 'shot:puesto', 'key:esc', 'sleep:0.5', 'type:sync\n', 'sleep:1'], PUERTO)
    bien(len(hay(img)) == 3, 'baja: con una redireccion, los tres archivos son identicos a los de siempre'); bien(sorted(imgfs.Fat(img).ls('ZUNZUN/FIRMWARE')) == sorted(imgfs.Fat(img).ls('ZUNZUN/FIRMWARE')) and len([x for x in imgfs.Fat(img).ls('ZUNZUN/FIRMWARE') if x not in ('.', '..')]) == 3, f"baja: y no hay nada mas {imgfs.Fat(img).ls('ZUNZUN/FIRMWARE')}")
def malos():
    img = disco(out, 'malos', {'DOCS/OTRO.BZ2': b'esto no es', 'DOCS/ROTO.BZ2': bueno[:3000000] + bytes([bueno[3000000] ^ 1]) + bueno[3000001:]}, 'idioma=2\n')
    pasos = INI + RED + TERM
    for k, (q, marca) in enumerate(((f'{U}/no', 'descarga 0: 404'), (f'{U}/cortado', 'brcm sacar 1'), ('/sys/DOCS/OTRO.BZ2', 'brcm sacar 1'), ('/sys/DOCS/ROTO.BZ2', 'brcm sacar 1'))):
        pasos += [f'type:brcm {q}\n', f'waitcount:[prueba] brcm abierto|{k + 1}', 'sleep:0.6'] + (['key:ret'] if q[0] == 'h' else []) + ([f'wait:{marca}'] if k == 0 else [f'waitcount:{marca}|{k}']) + ['sleep:0.6', f'shot:malo{k}', *CERRAR]
    pasos += [f'type:brcm {U}/lento\n', 'waitcount:[prueba] brcm abierto|5', 'sleep:0.6', 'key:ret', 'sleep:2.5', 'shot:bajando', 'key:esc', 'wait:[prueba] brcm parado', 'sleep:0.6', 'shot:parado', *CERRAR, 'type:sync\n', 'sleep:1']
    t = vm(out, 'malos', img, pasos, PUERTO + 1); bien(not hay(img) and 'brcm guardado' not in t and 'FIRMWARE' not in imgfs.Fat(img).ls('ZUNZUN'), 'malos: no se guarda nada, ni una carpeta vacia')
def quita():
    img = disco(out, 'quita', {**{'ZUNZUN/FIRMWARE/' + n: b for n, b in piezas.items()}, 'ZUNZUN/FIRMWARE/LEEME-BROADCOM.TXT': b'x'}, 'idioma=1\n')
    t = vm(out, 'quita', img, INI + TERM + ['type:brcm\n', 'wait:[prueba] brcm abierto, puesto', 'sleep:0.6', 'shot:puesto', f'click:440,{Y}', 'sleep:0.8', 'shot:pregunta', 'key:ret', 'wait:[prueba] brcm quitado 0', 'sleep:0.6', 'shot:quitado', 'key:esc', 'type:sync\n', 'sleep:1'], PUERTO + 2)
    bien(not [x for x in imgfs.Fat(img).ls('ZUNZUN') if 'FIRMWARE' in x], 'quita: no queda ni la carpeta')
    img = disco(out, 'quita2', {**{'ZUNZUN/FIRMWARE/' + n: b for n, b in piezas.items()}, 'ZUNZUN/FIRMWARE/OTRO.FW': b'de otra tarjeta'}, 'idioma=0\n')
    vm(out, 'quita2', img, INI + TERM + ['type:brcm\n', 'wait:[prueba] brcm abierto, puesto', 'sleep:0.6', f'click:440,{Y}', 'sleep:0.8', 'key:ret', 'wait:[prueba] brcm quitado 0', 'key:esc', 'type:sync\n', 'sleep:1'], PUERTO + 2)
    bien([x for x in imgfs.Fat(img).ls('ZUNZUN/FIRMWARE') if x[:1] != '.'] == ['OTRO.FW'] and not hay(img), 'quita: lo de otras tarjetas no se toca')
que = sys.argv[2:] or ['baja', 'malos', 'quita']
def haz(q):
    try: globals()[q]()
    except Exception as e: bien(False, f'{q}: {e!r}')
with concurrent.futures.ThreadPoolExecutor(3) as x: list(x.map(haz, que))
fin('el programa del WiFi Broadcom')
