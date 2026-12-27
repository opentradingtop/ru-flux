#!/usr/bin/env python3
"""La Escuela en QEMU, contestando de verdad: un piloto lee en el registro que se pregunta y pulsa o escribe la respuesta.
Todas las actividades de cada materia (con algun fallo a proposito), los ocho juegos hasta el final, lo que se guarda, la edad del modo ninos, en ingles y en pantallas pequenas.
tools/escuela_test.py CARPETA [mates ingles lengua geografia informatica juegos1 juegos2 en edge netbook nino]"""
import concurrent.futures, hashlib, os, re, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
def pin(p):
    s = bytes(range(16)); h = hashlib.sha256(s + p.encode()).digest()
    for _ in range(20000): h = hashlib.sha256(h + s).digest()
    return f'pin={s.hex()}:{h.hex()}\n'.encode()
AJ = 'zona=Europe/Madrid\nterminal_logo=0\nescuela_prueba=1\n'; ESTE = os.path.abspath(__file__)
Z_MATERIA, Z_MENOS, Z_MAS, Z_VOLVER, Z_ABRE, OTRA, CAMBIA = 100000, 100010, 100011, 100013, 100100, 9000, 9100
SIGUE = 301; VALE = 300; PIEZA = 100

class Piloto:
    def __init__(s, h): s.h, s.desde, s.vistas = h, 0, set(); m = re.findall(r'escuela: ventana en (\d+),(\d+)', h.serial()); s.x, s.y = map(int, m[-1])
    def reg(s): return s.h.serial()
    def espera(s, exp, desde=0, seg=15):
        t0 = time.time()
        while time.time() - t0 < seg:
            m = re.compile(exp).search(s.reg(), desde)
            if m: return m
            time.sleep(0.05)
        raise RuntimeError('no aparece ' + exp)
    def fin(s): return len(s.reg())
    def zonas(s):
        t = s.reg(); i = t.rfind('escuela: zonas\n'); j = t.find('fin de zonas', i)
        while j < 0: time.sleep(0.05); t = s.reg(); i = t.rfind('escuela: zonas\n'); j = t.find('fin de zonas', i)
        return {int(a): (int(x), int(y)) for a, x, y in re.findall(r'(\d+)=(-?\d+),(-?\d+)', t[i:j])}
    def punto(s, x, y): s.h.goto(s.x + x, s.y + y); s.h.click()
    def pulsa(s, a, seg=6):
        t0 = time.time()
        while a not in (z := s.zonas()):
            if time.time() - t0 > seg: raise RuntimeError(f'no hay zona {a}: {sorted(z)}')
            time.sleep(0.05)
        s.punto(*z[a])
    def teclea(s, t):
        for c in t:
            if c in 'áéíóúÁÉÍÓÚ': s.h.keys(['apostrophe']); s.h.typ('aeiouAEIOU'['áéíóúÁÉÍÓÚ'.index(c)])
            elif c == 'ü': s.h.keys(['shift', 'apostrophe']); s.h.typ('u')
            elif c == "'": s.h.keys(['minus'])
            elif c in '¿¡': s.h.keys((['shift'] if c == '¿' else []) + ['equal'])
            else: s.h.typ(c)
    def foto(s, n):
        if n not in s.vistas: s.vistas.add(n); time.sleep(0.15); s.h.goto(s.x + 5, s.y + 90); time.sleep(0.15); s.h.shot(n)
    def tanda(s, k, n=10, mal=()):
        """abre la actividad k de la portada y hace las diez; en las de `mal` falla a proposito"""
        d = s.fin(); s.pulsa(Z_ABRE + k); ide = s.espera(r'abre (\S+) a los', d)[1]; bien_ = 0
        for i in range(1, 11):
            m = s.espera(rf'clase (.*)\n(?:.*\n)*?.*buena (.*)\n(?:.*\n)*?.*pide (.*)\n(?:.*\n)*?.*dibujo (\w+)(?:.*\n)*?.*pregunta {i} de {re.escape(ide)}', d); clase, buena, pide, dib = m[1].strip(), m[2].rstrip('\r'), m[3], m[4]
            d = m.end(); s.foto(f'{ide}-{clase.split()[0]}-{dib}'); falla = i in mal; ti = clase.split()[0]
            if ti == 'opcion': b = int(clase.split()[1]); s.h.typ(str((b + 1) % 2 + 1 if falla else b + 1)); bi = not falla or (b + 1) % 2 == b
            elif ti == 'escribe': s.teclea('9999' if falla else buena); s.h.keys(['ret']); bi = not falla
            elif ti == 'ordena':
                piezas = clase.split(' ', 1)[1].split('|'); pal = buena.split(' '); usadas = []; orden = []
                # las piezas pueden llevar espacios: se busca un reparto que de la frase
                def busca(resto, us):
                    if not resto: return us
                    for q, p in enumerate(piezas):
                        if q not in us and (resto == p or resto.startswith(p + ' ')):
                            r = busca(resto[len(p) + 1:], us + [q])
                            if r is not None: return r
                orden = busca(buena, []); assert orden is not None, (buena, piezas)
                if falla: orden = orden[::-1]
                for q in orden:   # al poner una, las demas se recolocan: hasta que no se dibuja, sus sitios son los de antes
                    v = s.reg().count('fin de zonas'); s.pulsa(PIEZA + q); t0 = time.time()
                    while s.reg().count('fin de zonas') == v and time.time() - t0 < 5: time.sleep(0.03)
                s.pulsa(VALE); bi = not falla
            else: x, y = map(int, s.espera(r'sitio (-?\d+),(-?\d+)', d).groups()); s.punto(x + (170 if x < 400 else -170 if falla else 0), y) if falla else s.punto(x, y); bi = not falla
            m = s.espera(r'contestada (bien|mal)', d); assert (m[1] == 'bien') == bi, f'{ide} {i}: {clase} / {buena} / {pide}: dice {m[1]}'
            bien_ += bi; d = m.end()
            if falla: s.foto(f'{ide}-mal')
            elif i == 2: s.foto(f'{ide}-bien')
            s.h.keys(['ret'])
        m = s.espera(rf'apuntado {re.escape(ide)}: (\d) estrellas, (\d+)', d); assert int(m[2]) == bien_ and int(m[1]) == (3 if bien_ == 10 else 2 if bien_ >= 8 else 1 if bien_ >= 6 else 0), (ide, m[0], bien_)
        s.foto('fin-' + str(m[1])); s.pulsa(Z_VOLVER); return ide, bien_
    def materia(s, i): s.pulsa(Z_MATERIA + i); time.sleep(0.2)
    def cuantas(s): return sum(a >= Z_ABRE for a in s.zonas())

def guarda(h, f):
    try: r = f(); print('piloto:', r); return True
    except Exception as e: print('FALLO: piloto', type(e).__name__, e); h.shot('fallo'); return False
def ejercicios(h):
    """todas las actividades de la materia con que se ha abierto; en la primera, dos fallos seguidos y uno suelto"""
    def f():
        s = Piloto(h); s.foto('portada'); n = s.cuantas(); r = [s.tanda(k, mal=(4, 5, 8) if k == 0 else (3,) if k == 1 else ()) for k in range(n)]; s.foto('portada-fin'); h.keys(['alt', 'f4']); time.sleep(1); return r
    return guarda(h, f)

# ------------------------------------------------------------------ los juegos
def abre(s, k): d = s.fin(); s.pulsa(Z_ABRE + k); s.espera(r'abre \S+ a los', d); return d
def robot(s):
    """los quince niveles, con las soluciones de rust/escuela/robot.rs; antes, un programa que choca"""
    src = open('rust/escuela/robot.rs', encoding='utf8').read(); sol = re.findall(r'\], \d+, \d, "([^"]+)"', src); assert len(sol) == 15
    d = abre(s, 0); s.espera('robot nivel 1', d); s.foto('robot-0'); s.pulsa(1); s.pulsa(0); s.pulsa(500); s.espera('robot acaba Choca', d); time.sleep(1.5); s.foto('robot-choca'); s.pulsa(502)
    for i, t in enumerate(sol):
        p = s.fin(); pila = []
        for c in t:
            if c in 'AID': s.h.keys([{'A': 'up', 'I': 'left', 'D': 'right'}[c]])
            elif c.isdigit(): s.h.typ('r'); s.h.typ(c)
            elif c == 'W': s.h.typ('m')
            elif c == ']': s.h.keys(['down'])
        time.sleep(0.2); s.foto(f'robot-{i + 1}') if i in (1, 8, 13, 14) else None; s.h.keys(['ret']); m = s.espera(r'robot acaba (\w+) en (\d+)', p); assert m[1] == 'Llega', (i + 1, t, m[1])
        if i == 8: time.sleep(1.2); s.vistas.discard('robot-anda'); s.foto('robot-anda')
        s.espera(rf'apuntado jue.robot: \d estrellas, {i + 1}', p, 200)
        if i < 14: s.h.keys(['ret']); s.espera(f'robot nivel {i + 2}', p)
    s.foto('robot-fin'); s.pulsa(Z_VOLVER); return 'robot 15'
def rapido(s):
    d = abre(s, 1); n = 0; t0 = 0; s.foto('rapido-0')
    while True:
        t = s.reg(); m = re.compile(r'rapido (.*) opcion (\d)').search(t, d); f = re.compile(r'apuntado jue.rapido: (\d) estrellas, (\d+)').search(t, d)
        if f: break
        if m: d = m.end(); mal = n == 3; b = int(m[2]); s.h.typ(str((b + 1) % 2 + 1 if mal and (b + 1) % 2 != b else b + 1)); n += 1; t0 = t0 or time.time()
        if n == 6: s.foto('rapido')
        if n == 24: time.sleep(max(0, 45 - (time.time() - t0)))
        time.sleep(0.05); assert not t0 or time.time() - t0 < 200
    s.foto('rapido-fin'); s.pulsa(Z_VOLVER); assert int(f[2]) >= 20 and f[1] in '23', f[0]; return f[0]
def parejas(s):
    r = []; abre(s, 2)
    for b in range(4):
        d = s.fin(); s.pulsa(CAMBIA + b); v = list(map(int, s.espera(r'parejas ([\d ]+)', d)[1].split()))
        if b == 0: a = 0; c = next(i for i in range(1, len(v)) if v[i] != v[0]); s.pulsa(a); s.pulsa(c); s.foto('parejas-mal'); time.sleep(1.3)
        for k in range(len(v) // 2):
            for i in [i for i, x in enumerate(v) if x == k]: s.pulsa(i); time.sleep(0.1)
            if k == 2: s.foto(f'parejas-{b}')
        m = s.espera(r'apuntado jue.parejas: (\d) estrellas, (\d+)', d); assert m[1] == '3', m[0]; r.append(m[2])
    s.foto('parejas-fin'); s.pulsa(Z_VOLVER); return r
def palabra(s):
    abre(s, 3); r = []
    for k in range(3):   # espanol acertando a la tercera; ingles a la primera con el raton; espanol sin acertar
        d = s.fin(); s.pulsa(CAMBIA + (k == 1)); w = s.espera(r'secreta (\S+)', d)[1]
        if k == 1:
            for c in w: s.pulsa(ord(c)); time.sleep(0.05)
            s.pulsa(ord('>'))
        else:
            for x in (['peras', 'mundo', w] if k == 0 else ['zzzzz'] * 6): s.h.typ(x); s.h.keys(['ret']); time.sleep(0.15); s.foto(f'palabra-{k}') if x == 'mundo' else None
        m = s.espera(r'apuntado jue.palabra: (\d) estrellas, (\d+)', d); r.append((w, m[1], m[2])); s.foto(f'palabra-fin-{k}')
    assert [x[2] for x in r] in (['4', '6', '0'], ['5', '6', '0']), r; s.pulsa(Z_VOLVER); return r
def sopa(s):
    abre(s, 4); r = []; ALTO = 640
    for k in range(2):
        d = s.fin(); s.pulsa(CAMBIA + k); m = s.espera(r'sopa lado (\d+): (.*)', d); n = int(m[1]); pal = [(a, int(b), int(c)) for a, b, c in re.findall(r'(\S+) (\d+) (\d+)', m[2])]
        an, al = map(int, re.findall(r'escuela: medidas (\d+),(\d+)', s.reg())[-1]); c = min((al - 126) // n, (an - 230) // n); x0, y0 = 22, 100 + (al - 126 - c * n) // 2
        cel = lambda i: (s.x + x0 + i % n * c + c // 2, s.y + y0 + i // n * c + c // 2)
        for j, (w, a, b) in enumerate(pal):
            if j % 2: s.h.goto(*cel(a)); s.h.btn('left', True); s.h.goto(*cel(b)); s.h.btn('left', False)
            else: s.h.goto(*cel(b)); s.h.click(); s.h.goto(*cel(a)); s.h.click()
            time.sleep(0.1)
            if j == 3: s.foto(f'sopa-{k}')
        q = s.espera(r'apuntado jue.sopa: (\d) estrellas, (\d+)', d); r.append((len(pal), q[1]))
    s.foto('sopa-fin'); s.pulsa(Z_VOLVER); return r
def cifras(s):
    d = abre(s, 5)
    for k in range(5):
        m = s.espera(r'cifras \[([\d, ]+)\] meta (\d+): (.*)', d); d = m.end(); v = list(map(int, m[1].split(', '))); cuentas = re.findall(r'(\d+)(\D)(\d+)=(\d+)', m[3])
        if k == 0: s.foto('cifras-0')
        if k == 3: s.pulsa(201); time.sleep(0.2); s.foto('cifras-solucion'); s.pulsa(202); continue
        for q, (a, o, b, z) in enumerate(cuentas):
            i = v.index(int(a)); w = v[:]; w[i] = None; j = w.index(int(b)); s.pulsa(i); s.pulsa(100 + '+-×:'.index(o)); s.pulsa(j); v[i] = None; v[j] = int(z); time.sleep(0.1)
            if k == 1 and q == 0: s.foto('cifras-1'); s.pulsa(200); v[i], v[j] = int(a), int(b); time.sleep(0.1); s.pulsa(i); s.pulsa(100 + '+-×:'.index(o)); s.pulsa(j); v[i] = None; v[j] = int(z); time.sleep(0.1)
        s.foto('cifras-bien'); s.pulsa(202)
    m = s.espera(r'apuntado jue.cifras: (\d) estrellas, (\d+)', d); assert m[2] == '4' and m[1] == '2', m[0]; s.pulsa(Z_VOLVER); return m[0]
def mecano(s):
    abre(s, 6); r = []
    for lec in (1, 4, 5):
        d = s.fin(); s.pulsa(CAMBIA + lec - 1); t = s.espera(r'mecano leccion \d: (.*)', d)[1].rstrip('\r').split(' / '); s.h.typ('9') if lec == 1 else None
        for i, x in enumerate(t):
            s.teclea(x[:6]); s.foto(f'mecano-{lec}') if i == 1 else None; s.teclea(x[6:])
        m = s.espera(r'apuntado jue.mecano: (\d) estrellas, (\d+)', d); assert m[1] == '3', (lec, t, m[0]); r.append(m[2]); s.foto('mecano-fin')
    s.pulsa(Z_VOLVER); return r
def explorador(s):
    abre(s, 7); r = []
    for k in range(2):
        d = s.fin(); s.pulsa(CAMBIA + k)
        for i in range(8):
            m = s.espera(r'sitio (-?\d+),(-?\d+)', d); d = m.end(); x, y = int(m[1]), int(m[2]); s.punto(x + (60 if i == 2 else 0), y); time.sleep(0.2)
            if i in (2, 5): s.foto(f'explorador-{k}-{i}')
            s.h.keys(['ret'])
        m = s.espera(r'apuntado jue.explorador: (\d) estrellas, (\d+)', d); assert int(m[2]) >= 690, m[0]; r.append(m[0])
    s.foto('explorador-fin'); s.pulsa(Z_VOLVER); return r
def juegos(h, v): return guarda(h, lambda: (lambda s: [f(s) for f in v] + [s.foto('portada-fin'), h.keys(['alt', 'f4']), time.sleep(1)][:0])(Piloto(h)))
def juegos1(h): return juegos(h, [robot])
def juegos2(h): return juegos(h, [rapido, parejas, palabra, mecano])
def juegos3(h): return juegos(h, [sopa, cifras, explorador])
def edad(h):   # subir y bajar la edad cambia lo que hay; el sonido se apaga
    def f():
        s = Piloto(h); a = s.cuantas(); s.foto('10'); [s.pulsa(Z_MAS) or time.sleep(0.25) for _ in range(6)]; b = s.cuantas(); s.foto('14'); [s.pulsa(Z_MENOS) or time.sleep(0.25) for _ in range(9)]; c = s.cuantas(); s.foto('8'); s.pulsa(100012); time.sleep(0.4); s.foto('mudo')
        assert a > c and b > c, (a, b, c); s.tanda(0); h.keys(['alt', 'f4']); time.sleep(1); return a, b, c
    return guarda(h, f)
def pequena(h):   # en 1024x600: que lo que hay que pulsar este dentro, en cada juego y en un ejercicio de cada materia
    def f():
        s = Piloto(h); an, al = map(int, re.findall(r'escuela: medidas (\d+),(\d+)', s.reg())[-1])
        def dentro(q):
            z = s.zonas(); f = {a: p for a, p in z.items() if not (0 <= p[0] < an and 0 <= p[1] < al - 4)}; assert not f, (q, an, al, f)
        for m in range(6):
            s.materia(m); s.foto(f'portada-{m}')
            for k in range(8 if m == 5 else 1):
                if Z_ABRE + k not in s.zonas(): continue
                d = s.fin(); s.pulsa(Z_ABRE + k); i = s.espera(r'abre (\S+) a los', d)[1]; time.sleep(0.4); s.foto(i); dentro(i); s.pulsa(Z_VOLVER); time.sleep(0.2)
        h.keys(['alt', 'f4']); time.sleep(1); return an, al
    return guarda(h, f)

def lee(img, p='ZUNZUN/ESCUELA.TXT'): b = imgfs.get(img, p); return dict(l.split('=', 1) for l in b.decode().splitlines()) if b else {}
def enlasuya(h):
    def f(): s = Piloto(h); z = s.zonas(); assert Z_MAS not in z and Z_MENOS not in z and ', fija' in h.serial() and '13 anos' in h.serial(), 'la edad no es fija'; s.foto('nino'); return s.tanda(0)
    return guarda(h, f)
if __name__ == '__main__':
    out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4340')); PU = {}
    def corre(n, prog, fun, aj='', alto=800, ancho=1280, archivos=None, t='300'):
        img = disco(out, n, archivos or {}, AJ + aj); s = INI + M('term', alto) + ['sleep:1.2', 'click:400,300', 'sleep:0.3', f'type:{prog}\n', 'wait:fin de zonas', f'piloto:{ESTE}|{fun}', 'sleep:0.5']
        r = vm(out, n, img, s, P + (list(T).index(n) if n in T else 20 + ord(n[-1]) % 10), timeout=t, mas=() if alto == 800 else ('--size', f'{ancho},{alto}', '--vga', f'VGA,vgamem_mb=32,xres={ancho},yres={alto}')); return img, r
    def clase(n, prog, edad):
        img, t = corre(n, prog, 'ejercicios', archivos={'ZUNZUN/ESCUELA.TXT': f'edad={edad}\nsonido=1\n'.encode()}); d = lee(img); h = [k for k in d if '.' in k]
        bien(d.get('edad') == str(edad) and len(h) >= 5 and [d[k].split(',')[0] for k in h[:3]] == ['1', '2', '3'] and all(d[k].startswith('3,') for k in h[2:]), f'{n}: {len(h)} actividades a los {edad}, y queda guardado: {d}')
    def unos(n, fun, ids):
        img, t = corre(n, 'didacticos', fun, archivos={'ZUNZUN/ESCUELA.TXT': f'edad={13 if n == "juegos3" else 10}\nsonido=1\n'.encode()}); d = lee(img); bien(all('jue.' + i in d for i in ids), f'{n}: guardado {d}')
    def laedad(): img, t = corre('edad', 'mates', 'edad'); d = lee(img); bien(d.get('edad') == '8' and d.get('sonido') == '0' and any(v.startswith('3,') for v in d.values()), f'edad y sonido guardados: {d}')
    def eningles(): img, t = corre('en', 'geografia', 'ejercicios', aj='idioma=1\nlang=en\n', archivos={'ZUNZUN/ESCUELA.TXT': b'edad=12\nsonido=0\n'}); d = lee(img); bien(len(d) > 6, f'en ingles: {d}')
    def enaleman():
        for p in ('geografia', 'informatica'): img, t = corre('de' + p[0], p, 'ejercicios', aj='idioma=2\n', archivos={'ZUNZUN/ESCUELA.TXT': b'edad=12\nsonido=0\n'}); d = lee(img); bien(len(d) > 5, f'en aleman, {p}: {d}')
    def nino():
        """en la sesion de los ninos: la edad de Configuracion, sin poder cambiarla, y lo suyo aparte"""
        img = disco(out, 'nino', {'ZUNZUN/NINOS.TXT': b'activo=1\nedad=13\nweb=lista\nprogramas=snake\n', 'ZUNZUN/ESCUELA.TXT': b'edad=9\nsonido=1\nmat.calculo=1,0,1,5\n', 'ZUNZUN/SESION.TXT': pin('4321')}, AJ)
        vm(out, 'nino', img, ['wait:sesion: pantalla de inicio', 'wait:vfs: /sys', 'sleep:1.5', 'click:760,400', 'wait:sesion: ninos', 'waitcount:sesion: escritorio|1', 'sleep:1.5'] + M('mates', nino='snake') + ['wait:fin de zonas', f'piloto:{ESTE}|enlasuya', 'sleep:0.5'], P + list(T).index('nino'), timeout='200', mas=('--no-login',))
        a, b = lee(img), lee(img, 'NINOS/ZUNZUN/ESCUELA.TXT'); bien(a.get('mat.calculo') == '1,0,1,5' and len(a) == 3 and any(v.startswith('3,') for v in b.values()), f'lo suyo, aparte: {b}')
    T = {'mates': lambda: clase('mates', 'mates', 11), 'ingles': lambda: clase('ingles', 'ingles', 12), 'lengua': lambda: clase('lengua', 'lengua', 12), 'geografia': lambda: clase('geografia', 'geografia', 9), 'informatica': lambda: clase('informatica', 'informatica', 12),
        'juegos1': lambda: unos('juegos1', 'juegos1', ['robot']), 'juegos2': lambda: unos('juegos2', 'juegos2', ['rapido', 'parejas', 'palabra', 'mecano']), 'juegos3': lambda: unos('juegos3', 'juegos3', ['sopa', 'cifras', 'explorador']),
        'edad': laedad, 'en': eningles, 'de': enaleman, 'netbook': lambda: corre('netbook', 'mates', 'pequena', alto=600, ancho=1024), 'edge': lambda: corre('edge', 'mates', 'pequena', alto=768, ancho=1024), 'nino': nino}
    with concurrent.futures.ThreadPoolExecutor(5) as e: [f.result() for f in [e.submit(T[x]) for x in sys.argv[2:] or T]]
    fin('escuela_test')
