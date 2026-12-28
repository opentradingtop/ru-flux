#!/usr/bin/env python3
"""Apps web instaladas (0.9.7): un HTML queda como un programa mas, sin navegador. Se instala con sus librerias de Internet y los archivos de su
carpeta, sale en el menu, guarda sus datos, se actualiza sin perderlos y se quita. Y sus permisos son suyos. En QEMU, varias a la vez.
  tools/webapps_test.py CARPETA"""
import base64, hashlib, http.server, json, math, os, re, struct, subprocess, sys, threading, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import banco as B, imgfs
from banco import bien, disco, png, INI, TERM
TURNO = threading.BoundedSemaphore(9)
def vm(*a, **k):   # nueve maquinas a la vez como mucho: con mas, los tiempos de espera ya no valen
    with TURNO: return B.vm(*a, **k)
out = os.path.abspath(sys.argv[1]); P = 'tools/pruebas/webapps/'; os.makedirs(out, exist_ok=True); pedidos = []
class H(http.server.BaseHTTPRequestHandler):   # hace de CDN
    def do_GET(s):
        if s.path == '/eco': return s.eco()
        if s.path == '/goteo':
            s.protocol_version = 'HTTP/1.1'; s.send_response(200); s.send_header('Transfer-Encoding', 'chunked'); s.send_header('Access-Control-Allow-Origin', '*'); s.end_headers()
            for t in (b'uno ', b'dos ', b'tres'): s.wfile.write(b'%x\r\n%s\r\n' % (len(t), t)); s.wfile.flush(); time.sleep(0.4)
            s.wfile.write(b'0\r\n\r\n'); s.close_connection = True; return
        pedidos.append(s.path); d = {'/lib/fuera.js': b'window.FUERA="la de fuera";'}.get(s.path); s.send_response(200 if d else 404); s.send_header('Content-Type', 'text/javascript'); s.send_header('Content-Length', str(len(d or b''))); s.end_headers(); s.wfile.write(d or b'')
    def eco(s):   # WebSocket: devuelve lo que llega
        k = base64.b64encode(hashlib.sha1((s.headers['Sec-WebSocket-Key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').encode()).digest()).decode()
        s.wfile.write(f'HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {k}\r\n\r\n'.encode()); s.close_connection = True; b, op = b'', 0
        while 1:
            h = s.rfile.read(2); n = h[1] & 127 if len(h) == 2 else 0
            if len(h) < 2 or not h[1] & 128: return
            if n > 125: n = int.from_bytes(s.rfile.read(2 if n == 126 else 8), 'big')
            m = s.rfile.read(4); d = bytes(c ^ m[i & 3] for i, c in enumerate(s.rfile.read(n))); op = h[0] & 15 or op; b += d
            if h[0] & 128: l = len(b); s.wfile.write(bytes([128 | op]) + (bytes([l]) if l < 126 else b'\x7e' + l.to_bytes(2, 'big') if l < 65536 else b'\x7f' + l.to_bytes(8, 'big')) + b); s.wfile.flush(); b = b''
            if op == 8: return
    def do_OPTIONS(s): s.send_response(204); s.end_headers()
    def do_POST(s):
        b = s.rfile.read(int(s.headers['Content-Length'])); d = json.dumps({'m': s.command, 'x': s.headers.get('X-Uno'), 'b': b.decode()}).encode(); s.send_response(200); s.send_header('Content-Type', 'application/json'); s.send_header('Content-Length', str(len(d))); s.end_headers(); s.wfile.write(d)
    def log_message(s, *a): pass
srv = http.server.ThreadingHTTPServer(('127.0.0.1', 8931), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
W = {f'DOCS/web/lib/{f}': open(P + 'lib/' + f, 'rb').read() for f in os.listdir(P + 'lib')}; W['DOCS/web/cuaderno.html'] = open(P + 'cuaderno.html', 'rb').read()
W['DOCS/web/informe.html'] = '<html><title>Informe añejo</title><body><h1>Señal ñ</h1><script>console.log("informe", document.querySelector("h1").textContent)</script>'.encode('utf-16')
CONV = B.M('conversor'); B.FAM[2].append('app:CUADERNO'); MENU = B.M('app:CUADERNO'); PON = ['type:apps /sys/DOCS/web/cuaderno.html\n', 'wait:apps: ficha Cuaderno', 'sleep:0.7', 'shot:ficha', 'key:ret', 'wait:apps: instalada Cuaderno', 'sleep:1']
SAL = ['key:alt-f4', 'wait:corola: cerrada', 'sleep:0.7']; ABRE = MENU + ['wait:corola: primer cuadro', 'wait:sitios t', 'sleep:0.8']
O = r'primer cuadro a los \d+ ms, en (\d+),(\d+)'
def instalar():
    img = disco(out, 'pon', W); t = vm(out, 'pon', img, INI + TERM + PON + ABRE + ['shot:app', f'clicklog:{O}|sitios t (\\d+),(\\d+)', 'sleep:0.4', 'type:hola nota', 'sleep:0.4', f'clicklog:{O}|sitios t \\d+,\\d+ g (\\d+),(\\d+)', 'wait:guardado hola nota', 'sleep:0.4', 'shot:guardado'] + SAL +
        MENU + ['waitcount:corola: primer cuadro|2', 'sleep:1', 'shot:otra'] + SAL, 4811, timeout='75')
    bien('1 librerias, 0 sin bajar' in t, 'baja su libreria al instalarla'); bien('5 de su carpeta' in t and 'icono suyo' in t, 'encuentra los archivos de su carpeta y su icono')
    bien('visitas 1 uno de casa la de fuera vacio' in t and 'dibujo 40' in t and 'datos 42' in t, 'se abre desde el menu con sus guiones, su imagen y sus datos'); bien('visitas 2 uno de casa la de fuera hola nota' in t, 'al volver a abrirla sigue lo guardado')
    bien('/rd/bin/polen' not in t and '/rd/bin/browser' not in t, 'sin navegador'); L = imgfs.ls(img, 'PROGRAMAS/CUADERNO.APP'); bien({'APP.HTML', 'APP.TXT', 'ICONO.BIN', 'LIB'} <= set(L), f'carpeta de la app: {L}'); bien(b'cuaderno.html' in imgfs.get(img, 'PROGRAMAS/CUADERNO.APP/APP.TXT'), 'recuerda de donde salio')
def quitar():
    a = dict(W); a.update({'PROGRAMAS/VIEJA.APP/APP.HTML': b'<title>x</title><body>vieja<script>console.log("soy la vieja",localStorage.k)</script>', 'PROGRAMAS/VIEJA.APP/APP.TXT': b'nombre=Cuaderno\nfamilia=1\ncolor=0f766e\n', 'PROGRAMAS/OTRA.APP/APP.HTML': b'<title>Otra</title><body>otra<script>console.log("la otra")</script>',
        'PROGRAMAS/OTRA.APP/APP.TXT': b'nombre=Otra app\nfamilia=2\n', 'PROGRAMAS/ROTA.NUE/APP.HTML': b'a medias', 'ZUNZUN/APPS/OTRA/DATO.TXT': b'algo', 'PROGRAMAS/suelta.html': b'<title>Suelta</title><body>suelta<script>console.log("la suelta")</script>'})
    img = disco(out, 'quita', a); t = vm(out, 'quita', img, INI + TERM + ['type:apps /sys/DOCS/web/cuaderno.html\n', 'wait:apps: ficha Cuaderno', 'sleep:0.7', 'shot:ya', 'key:ret', 'wait:apps: actualizada Cuaderno como VIEJA', 'sleep:1', 'shot:lista', 'key:ret', 'wait:visitas 1', 'sleep:1'] + SAL +
        ['key:alt-f4', 'sleep:0.5', 'click:400,300', 'type:apps quita:OTRA\n', 'sleep:2', 'shot:confirma', 'key:ret', 'sleep:1.2', 'shot:datos', 'key:ret', 'wait:apps: quitada Otra app: 0', 'sleep:1', 'shot:queda'], 4812, timeout='75')
    L = imgfs.ls(img, 'PROGRAMAS'); bien('VIEJA.APP' in L and 'OTRA.APP' not in L and not [x for x in L if x.endswith(('.NUE', '.ANT'))], f'actualiza en su sitio, quita la otra y recoge lo que quedo a medias: {L}'); bien('OTRA' not in imgfs.ls(img, 'ZUNZUN/APPS'), 'y sus datos'); bien(b'familia=1' in imgfs.get(img, 'PROGRAMAS/VIEJA.APP/APP.TXT'), 'al actualizar sigue en el mismo menu')
def permisos():
    img = disco(out, 'per', {**W, 'ZUNZUN/PERMISOS-RED.TXT': b'apps=1\n'}); t = vm(out, 'per', img, INI + TERM + ['type:apps /sys/DOCS/web/cuaderno.html\n', 'wait:apps: ficha Cuaderno', 'sleep:0.7', 'click:200,331', 'sleep:0.4', 'shot:sin', 'key:ret', 'wait:apps: instalada', 'sleep:1', 'key:ret', 'wait:sitios t', 'sleep:1', 'key:f2', 'wait:guardia pregunta: app.CUADERNO', 'sleep:1', 'shot:pregunta',
        'click:862,470', 'wait:no salio', 'sleep:0.5', 'key:f2', 'waitcount:no salio|2', 'sleep:0.3'], 4813, timeout='75')
    bien(t.count('guardia pregunta: app.CUADERNO') == 1, 'cuatro peticiones a la vez, y otras cuatro despues, son una sola pregunta'); bien('guardia respuesta' in t and 'corola: cerrada' not in t, 'el permiso se pide a nombre de la app, y sin el no sale'); r = imgfs.get(img, 'ZUNZUN/PERMISOS-RED.TXT').decode(); bien('app.CUADERNO=1' not in r and 'corola' not in r, 'no se le da permiso si no se marca: ' + r.replace('\n', ' '))
def sueltos():
    img = disco(out, 'sue', W); t = vm(out, 'sue', img, INI + TERM + ['type:corola /sys/DOCS/web/informe.html\n', 'wait:informe Señal ñ', 'sleep:1', 'shot:informe', 'key:alt-f4', 'wait:corola: cerrada', 'sleep:0.5', 'click:400,300', 'type:apps\n', 'wait:apps: abierto', 'sleep:0.6', 'shot:vacio', r'clicklog:apps: abierto, 0 instaladas, en (\d+),(\d+)|=300,25', 'wait:apps: buscado', 'sleep:0.6', 'type:cuader', 'sleep:0.5', 'shot:busca', 'key:ret', 'wait:apps: ficha Cuaderno', 'key:esc', 'sleep:0.5', 'shot:fin'], 4814, timeout='75')
    bien('corola: informe abierta' in t, 'abre sin instalar un HTML en UTF-16')
def sesiones():
    """el invitado y los ninos: ni ven ni cambian los datos del administrador; y un HTML suelto no lee los ajustes del sistema"""
    import ninos_test as N
    H = '<title>Vieja</title><script>const a = localStorage.getItem("clave"), b = "c" + Math.random(); localStorage.setItem("clave", b); console.log("vieja lee " + a + " pone " + b)</script>'
    L = '<title>Curioso</title><script>(async () => { for (const r of ["nota.txt", "ZUNZUN/AJUSTES.TXT", "./zunzun/ajustes.txt", "DOCS/../ZUNZUN/AJUSTES.TXT", "ZUNZUN-PUNTOS/P1/AJUSTES.TXT", ".oculto.txt", "%5AUNZUN/AJUSTES.TXT"]) { let t = "nada"; try { const f = await fetch(r); if (f.ok) t = (await f.text()).slice(0, 20).trim() } catch (e) {} console.log("curioso " + r + " = " + t) } console.log("curioso acaba") })()</script>'
    F = {'PROGRAMAS/VIEJA.APP/APP.HTML': H, 'PROGRAMAS/VIEJA.APP/APP.TXT': 'nombre=Vieja\nfamilia=2\n', 'ZUNZUN/SESION.TXT': N.sesion('4321'), 'ZUNZUN-PUNTOS/P1/AJUSTES.TXT': 'zona=secreta', 'curioso.html': L, 'nota.txt': 'se puede leer', '.oculto.txt': 'no se puede'}
    AB = ['type:corola app:VIEJA\n', 'wait:vieja lee', 'sleep:2', 'key:alt-f4', 'wait:corola: cerrada', 'sleep:1']; W = lambda t: re.findall(r'vieja lee (\S+) pone (\S+)', t)
    def uno():
        img = disco(out, 'inv', F, N.AJ); t = vm(out, 'adm', img, N.ENTRA + TERM + AB + ['click:400,300', 'type:corola /sys/curioso.html\n', 'wait:curioso acaba', 'sleep:1'], 4816, timeout='45', mas=N.SIN); a = W(t); c = dict(re.findall(r'curioso (\S+) = (.*)', t))
        bien(len(a) == 1 and a[0][0] == 'null', f'el administrador guarda un dato: {a}'); bien(c.pop('nota.txt', '') == 'se puede leer' and len(c) == 6 and set(x.strip() for x in c.values()) == {'nada'}, f'un HTML suelto lee lo de su carpeta, pero no los ajustes: {c}')
        t = vm(out, 'inv', img, ['wait:sesion: pantalla de inicio', 'wait:vfs: /sys', 'sleep:1.5', 'click:760,400', 'sleep:1', 'key:ret', 'waitcount:sesion: escritorio|1', 'sleep:1.5'] + B.M('term', invitado=True) + ['sleep:1.5', 'click:400,300', 'sleep:0.3'] + AB + ['click:400,300'] + AB, 4816, timeout='45', mas=N.SIN); b = W(t)
        bien(len(b) == 2 and b[0][0] == 'null' and b[1][0] == b[0][1], f'el invitado empieza sin datos y conserva los suyos mientras esta: {b}'); d = json.loads(imgfs.get(img, 'ZUNZUN/APPS/VIEJA/LOCAL.JSON') or '{}'); bien(a and d.get('clave') == a[0][1], f'y en el disco siguen los del administrador: {d}')
    def dos():
        img = disco(out, 'nin', {**F, 'ZUNZUN/NINOS.TXT': N.TXT}, N.AJ); t = vm(out, 'nin', img, N.NINO + N.terminal() + ['type:corola app:VIEJA\n', 'sleep:3', 'shot:ninos'], 4817, timeout='45', mas=N.SIN); bien('vieja lee' not in t and 'sesion: ninos' in t, 'en el modo ninos no se abre')
    h = [threading.Thread(target=f) for f in (uno, dos)]; [x.start() for x in h]; [x.join() for x in h]
HR = """<!doctype html><meta charset=utf-8><title>Rastro</title><script src="http://10.0.2.2:8931/lib/fuera.js"></script><link rel=stylesheet href="lib/estilo.css"><h1>Rastro</h1><script>
localStorage.a = 'x'.repeat(50000); document.cookie = 'mia=1; max-age=999999'; (async () => { const q = indexedDB.open('base', 1); q.onupgradeneeded = () => q.result.createObjectStore('t'); await new Promise(r => q.onsuccess = r); const t = q.result.transaction('t', 'readwrite');
t.objectStore('t').put(new Uint8Array(200000), 'k'); await new Promise(r => t.oncomplete = r); await fetch('http://10.0.2.2:8931/lib/fuera.js').then(r => r.text()); setTimeout(() => { throw new Error('a proposito') }, 50); setTimeout(() => console.log('rastro listo'), 400) })()</script>"""
def serie():
    """un GPS por USB en una app web: se pide permiso una vez, se lee a la velocidad que pide, y si se desenchufa y se vuelve a enchufar, sigue"""
    g = subprocess.Popen([sys.executable, '-I', 'tools/fake_gps.py', '8932']); img = disco(out, 'serie', {'DOCS/serie.html': open(P + 'serie.html', 'rb').read()})
    try: t = vm(out, 'serie', img, INI + TERM + ['type:corola /sys/DOCS/serie.html\n', 'wait:primer cuadro', 'sleep:1', 'click:160,80', 'wait:corola: cuadro', 'sleep:0.8', 'key:ret', 'wait:SERIE lee', 'hmp:device_del gp', 'wait:SERIE disconnect', 'sleep:2.5',
        'hmp:device_add usb-serial,chardev=g,bus=x.0,id=gq', 'waitcount:SERIE lee|2', 'sleep:0.3', 'shot:fin'], 4831, timeout='45', qemu='-device piix3-usb-uhci,id=x -chardev socket,id=g,host=127.0.0.1,port=8932,reconnect-ms=500 -device usb-serial,chardev=g,bus=x.0,id=gp')
    finally: g.kill()
    v = [x.strip() for x in re.findall(r'SERIE (.*)', t)]; bien(v == ['antes 0', 'despues 1', 'abierto', 'lee true', 'disconnect true', 'fin NetworkError', 'connect true', 'abierto', 'lee true'] and t.count('corola: cuadro') == 1, f'GPS por USB: {v}')
BC = dict(pega=590, limpia=809, baja=1026, inst=1129)   # los botones del conversor, con la ventana arriba a la izquierda (se abre asi con el Terminal y el Editor detras)
def conversor():
    """el conversor a HTML, que viene con el sistema: reparte la respuesta de una IA, la enseña funcionando en un marco, y la descarga o la instala"""
    F = {'DOCS/' + f: open(P + f, 'rb').read() for f in ('respuesta.md', 'nido.html', 'cuelga.html', 'trozo.js')}; F['ZUNZUN/PERMISOS-RED.TXT'] = b'apps=1\n'; c = lambda k: f'click:{BC[k]},122'
    AB = lambda f: TERM + [f'type:editor /sys/DOCS/{f}\n', 'sleep:1.8', 'key:ctrl-a', 'sleep:0.3', 'key:ctrl-c', 'sleep:0.5'] + CONV + ['waitcount:primer cuadro|2', 'sleep:0.8', c('pega')]
    def ia():
        img = disco(out, 'cia', F); t = vm(out, 'cia', img, INI + AB('respuesta.md') + ['wait:contador 0', 'waitcount:primer cuadro|3', 'sleep:0.6', 'click:640,321', 'wait:contador 1', 'click:690,361', 'sleep:0.3', 'type:hola', 'wait:eco hola', 'shot:vista', c('baja'), 'wait:aviso Guardado', 'sleep:0.6', c('baja'), 'waitcount:aviso Guardado|2', 'sleep:0.6', c('inst'),
            'wait:apps: ficha', 'sleep:0.8', 'key:ret', 'wait:apps: instalada', 'sleep:1', 'key:ret', 'waitcount:contador 0|2', 'sleep:1', 'shot:app'], 4832, timeout='40')
        h = (imgfs.get(img, 'DOCS/Descargas/Contador & cía.html') or b'').decode(); bien(h.count('<html') == 1 and 'style.css' not in h and 'script.js' not in h and '#fef3c7' in h and "getElementById('mas')" in h and 'http.server' not in h, 'el conversor junta la respuesta de la IA en un solo archivo')
        D = [x for x in imgfs.ls(img, 'DOCS/Descargas') if not x.startswith('.')]; bien(D == ['Contador & cía.html'], f'descargar dos veces lo mismo no deja dos copias: {D}')
        L = [x for x in imgfs.ls(img, 'PROGRAMAS') if x.endswith('.APP')]; bien(len(L) == 1 and 'apps: instalada Contador & cía' in t, f'y la instala con su nombre: {L}'); bien(b'letras=CC' in imgfs.get(img, f'PROGRAMAS/{L[0]}/APP.TXT'), 'y las letras de su icono saltan el &'); bien('guardia pregunta' not in t, 'sin pedir permisos que no hacen falta')
    def nido():
        img = disco(out, 'cni', F); t = vm(out, 'cni', img, INI + AB('nido.html') + ['wait:nido 3', 'wait:dentro 2', 'sleep:0.8', 'shot:nido'], 4833, timeout='45'); bien('dentro 1truetrue2' in t and 'nido 3 true {"eco":2}' in t and 'es de otro sitio' in t, 'marcos dentro de marcos, con sus recados')
    def cuelga():
        img = disco(out, 'ccu', F); t = vm(out, 'ccu', img, INI + AB('cuelga.html') + ['waitcount:primer cuadro|3', 'sleep:1.5', c('limpia'), 'wait:corola: cuadro', 'sleep:0.6', 'key:ret', 'waitcount:primer cuadro|4', 'sleep:0.5', 'shot:limpio', 'key:alt-f4', 'wait:corola: cerrada', 'sleep:1'] + TERM +
            ['type:ls /rd/tmp > /sys/DOCS/tmp.txt\n', 'sleep:0.8', 'type:ps > /sys/DOCS/ps.txt\n', 'sleep:1.2'], 4834, timeout='55'); q = ((imgfs.get(img, 'DOCS/tmp.txt') or b'?MARCO') + (imgfs.get(img, 'DOCS/ps.txt') or b'?corola')).decode()
        bien('MARCO' not in q and 'RECADO' not in q and 'corola' not in q and 'desktop' in q, 'una app colgada no cuelga el conversor, y al cerrarlo no queda nada en marcha ni en /rd/tmp')
    def trozos():   # lo que da una IA, copiado parte a parte: el JavaScript no acaba de texto en la pagina
        img = disco(out, 'ctr', F); t = vm(out, 'ctr', img, INI + AB('trozo.js') + ['wait:trozo hola false', 'sleep:0.6', 'shot:js', 'click:364,781', 'sleep:0.8', 'key:ctrl-a', 'type:<!doctype html><title>Dos</title><p id="x">no</p>', 'sleep:0.4', 'key:ctrl-a', 'sleep:0.3', 'key:ctrl-c', 'sleep:0.5', 'click:532,781', 'sleep:0.8', c('pega'),
            'wait:trozo hola true', 'sleep:0.8', 'shot:dos'], 4835, timeout='45'); bien(t.count('trozo hola') == 2 and 'corola: cuadro' not in t, 'el conversor pone cada trozo suelto en su pestaña, y juntos funcionan')
    h = [threading.Thread(target=f) for f in (ia, nido, cuelga, trozos) if os.environ.get('PARTE', f.__name__) == f.__name__]; [x.start() for x in h]; [x.join() for x in h]
def arbol(img):
    F = imgfs.Fat(img); r = {}
    def baja(c, g):
        for n, dir_, g1, t in F.carpeta(g):
            p = f'{c}{n}'
            if dir_: r[p + '/'] = 0; baja(p + '/', g1)
            else: r[p] = hashlib.sha1(F.datos(g1)[:t] if g1 else b'').hexdigest()
    baja('', 0); return r
def rastro():
    """lo que queda en el disco al desinstalar una app que ha guardado de todo: nada. Tambien si estaba abierta, y si primero se dijo que no a borrar sus datos"""
    D = {**W, 'DOCS/web/rastro.html': HR, 'DOCS/web/nada.html': '<title>Nada</title><script>console.log("nada lista")</script>', 'ZUNZUN/PERMISOS-RED.TXT': b'apps=1\n'}; Z = {}; CIERRA = ['key:alt-f4', 'wait:corola: cerrada', 'sleep:0.8']
    PO = ['type:apps /sys/DOCS/web/rastro.html\n', 'wait:apps: ficha Rastro', 'sleep:0.8', 'key:ret', 'wait:apps: instalada Rastro', 'sleep:0.8', 'key:ret', 'wait:rastro listo', 'sleep:2.5']; VU = CIERRA + ['key:alt-f4', 'sleep:0.6', 'click:400,300']; QU = ['type:apps quita:RASTRO\n', 'sleep:1.2', 'key:ret', 'sleep:1']; QD = QU + ['key:ret', 'wait:apps: quitada Rastro: 0', 'sleep:1']
    P = {'base': ['type:apps\n', 'wait:apps: abierto', 'sleep:1', 'key:alt-f4'], 'todo': PO + VU + QD, 'abierta': PO + ['key:alt-tab', 'sleep:0.8', 'key:alt-f4', 'sleep:0.6'] + TERM + QD + ['key:alt-f4', 'sleep:0.6', 'click:1052,680', 'sleep:0.5'] + CIERRA,
        'deja': PO + VU + QU + ['key:esc', 'wait:apps: quitada Rastro: 0', 'sleep:1', 'shot:queda', 'click:890,240', 'sleep:0.8', 'shot:borrar', 'key:ret', 'wait:apps: datos borrados RASTRO', 'sleep:1'], 'suelto': ['type:corola /sys/DOCS/web/nada.html\n', 'wait:nada lista', 'sleep:2'] + CIERRA}
    def una(n, k): img = disco(out, 'ras-' + n, D); vm(out, 'ras-' + n, img, INI + TERM + P[n] + ['sleep:1.5'], 4821 + k, timeout='50'); Z[n] = arbol(img), (imgfs.get(img, 'ZUNZUN/PERMISOS-RED.TXT') or b'').decode()
    h = [threading.Thread(target=una, args=(n, k)) for k, n in enumerate(P)]; [x.start() for x in h]; [x.join() for x in h]; a = Z['base'][0]
    for n, q in (('todo', 'al desinstalar no queda nada en el disco'), ('abierta', 'ni aunque estuviera abierta'), ('deja', 'si se dejan los datos, se borran luego desde la lista'), ('suelto', 'y un HTML sin instalar que no guarda nada tampoco deja rastro')):
        b, r = Z[n]; d = [x for x in a.keys() | b.keys() if a.get(x) != b.get(x) and x != 'ZUNZUN/PERMISOS-RED.TXT' and not x.startswith(('ZUNZUN/RED-ID', '.fseventsd', 'DIAG')) and (x != 'PROGRAMAS/' or x in b)]; bien(not d and 'app.' not in r, f'{q}: {d} {"app." in r}')
def muchas():
    """120 apps en una seccion del menu: se llega a todas con «Más...»; y quitar una desde Configuracion"""
    f = {k: v for i in range(120) for k, v in ((f'PROGRAMAS/APP{i:02}.APP/APP.HTML', f'<title>App {i}</title><h1>App {i}</h1>'), (f'PROGRAMAS/APP{i:02}.APP/APP.TXT', f'nombre=Mi aplicacion {i:02}\nfamilia=2\n'))}; img = disco(out, 'muc', f)
    t = vm(out, 'muc', img, INI + TERM + ['type:config programas\n', 'sleep:2', 'shot:config', 'click:725,188', 'sleep:0.8', 'key:ret', 'wait:desinstalado', 'sleep:1', 'key:alt-f4', 'sleep:0.6', 'click:50,782', 'sleep:0.6', 'move:100,550', 'sleep:0.3', 'move:100,551', 'sleep:0.8', 'shot:menu', 'click:1050,741', 'sleep:0.6', 'click:1050,741', 'sleep:0.6', 'shot:tercera', 'click:1050,713', 'wait:corola: primer cuadro', 'sleep:0.6', 'shot:abierta'], 4818, timeout='45')
    bien('corola: Mi aplicacion 98 abierta' in t, 'con 120 apps se llega a la tercera pagina del menu'); q = [d for d in imgfs.ls(img, 'PROGRAMAS') if d.endswith('.APP') and d[:2] != '._']; bien(len(q) == 119 and 'APP00.APP' not in q, f'Configuracion quita la que se elige: quedan {len(q)}')
def campos():
    """los campos de texto miden lo que en Chrome (con <!doctype> y sin el), un degradado por borde se ve y los signos de los botones tambien"""
    a = open(P + 'campos.html', encoding='utf-8').read(); img = disco(out, 'cam', {'DOCS/c.html': a, 'DOCS/a.html': a.replace('<!doctype html>', '')})
    t = vm(out, 'cam', img, INI + TERM + ['type:corola /sys/DOCS/c.html\n', 'wait:primer cuadro', 'sleep:1', 'shot:hoy', 'key:alt-f4', 'wait:corola: cerrada', 'sleep:0.5', 'click:400,300', 'type:corola /sys/DOCS/a.html\n', 'waitcount:primer cuadro|2', 'sleep:0.5'], 4836, timeout='35')
    v = re.findall(r'CAMPOS (.*?), flex 310x\d+ ;', t); bien(v == ['texto 318x48, buscar 300x30, clave 318x48, area 318x48, lista 300x30, boton 300x30, envia 300x30, dentro 200x40', 'texto 300x30, buscar 300x30, clave 300x30, area 300x30, lista 300x30, boton 300x30, envia 300x30, dentro 200x40'], f'los campos miden lo que en un navegador: {v}')
    x, y = map(int, re.search(O, t).groups()); w, h, n, F = png(out + '/r-cam/hoy.png'); p = lambda i, j: tuple(F[y + j][(x + i) * n:(x + i) * n + 3]); q = [p(5, 23), p(300, 23), p(595, 23), p(4, 50), p(100, 31), p(100, 77), p(100, 50)]
    bien(q[0][0] > 230 and q[1][1] > 230 and q[2][2] > 230 and 60 < q[3][0] < 200 and q[4][0] > 200 and q[5][2] > 200 and q[6] == (255, 255, 255), f'un degradado por borde: {q}')
def aparatos():
    SND = os.path.join(out, 'sonido.wav'); img = disco(out, 'apa', {'DOCS/aparatos.html': open(P + 'aparatos.html', 'rb').read(), 'DOCS/nota.txt': 'lo de la nota'}); E = r'clicklog:primer cuadro a los \d+ ms, en (\d+),(\d+)|=120,%d'
    t = vm(out, 'apa', img, INI + TERM + ['type:corola /sys/DOCS/aparatos.html\n', 'wait:corola] blob', 'wait:sonido acabado', E % 35, 'sleep:0.6', 'shot:desplegable', 'key:down', 'key:down', 'key:ret', 'wait:elegido', E % 185, 'wait:corola: cuadro', 'sleep:0.5', 'shot:pregunta', 'type:Luis', 'key:ret', 'waitcount:corola: cuadro|2', 'sleep:0.4', 'key:ret', 'wait:corola] dice',
        E % 85, 'sleep:1', 'shot:archivo', 'type:nota.txt', 'sleep:0.3', 'key:ret', 'wait:corola] archivo', E % 135, 'wait:dialogo imprimir abierto', 'sleep:1', 'shot:imprimir', 'key:esc', 'wait:tras imprimir'], 4815, timeout='60', qemu=f'-audiodev wav,id=au,path={SND} -device intel-hda -device hda-output,audiodev=au')
    for q, x in (('WebSocket con texto, octetos y un mensaje largo', '] ws hola ñ 123 70000'), ('y se cierra bien', '] ws cerrado 1000 true'), ('IndexedDB con fechas y octetos', '] idb 1 5 8'), ('envia datos a un servidor', '] post POST 2 {"ñ":1}'), ('lee una respuesta segun va llegando', '] goteo uno dos tres a trozos'),
        ('lienzo con un SVG y guardado en PNG', '] lienzo 0,170,0,255 data:image/png;base64,'), ('una lista desplegable', '] elegido tres'), ('prompt y confirm', '] dice Luis true'), ('abre un archivo elegido', '] archivo nota.txt 13 lo de la nota')): bien(x in t, q + ('' if x in t else ': ' + ' / '.join(re.findall(r'\[corola\] \[corola\] (.*)', t))[-300:]))
    d = [f for f in imgfs.ls(img, 'DOCS/Descargas') if not f.startswith('._')]; bien(d == ['copia de hoy.json'] and imgfs.get(img, 'DOCS/Descargas/copia de hoy.json').decode() == '{"dato":"ñ"}', f'lo que descarga va a Descargas: {d}')
    b = open(SND, 'rb').read(); x = struct.unpack(f'<{(len(b) - 44) // 4 * 2}h', b[44:44 + (len(b) - 44) // 4 * 4])[::2]; hz = struct.unpack('<I', b[24:28])[0]; v = [i for i, y in enumerate(x) if abs(y) > 1500]; y = x[v[0]:v[-1]] if v else [0]; f = sum(1 for i in range(1, len(y)) if (y[i - 1] < 0) != (y[i] < 0)) / 2 / max(len(y) / hz, .01)
    bien(abs(f - 440) < 6 and 1.35 < len(y) / hz < 1.65, f'el sonido sale por los altavoces: {f:.0f} Hz, {len(y) / hz:.2f} s')
T = {f.__name__: f for f in (instalar, quitar, permisos, sueltos, sesiones, muchas, rastro, aparatos, serie, conversor, campos)}; h = [threading.Thread(target=T[n]) for n in (sys.argv[2:] or T)]; [x.start() for x in h]; [x.join() for x in h]; bien(pedidos.count('/lib/fuera.js') == len([n for n in sys.argv[2:] or T if n not in ('sueltos', 'sesiones', 'muchas', 'rastro', 'aparatos', 'serie', 'conversor', 'campos')]) + 3 * ('rastro' in (sys.argv[2:] or T)), f'y al abrirla ya no la pide: {pedidos}'); srv.shutdown(); B.fin('apps web')
