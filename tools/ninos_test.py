#!/usr/bin/env python3
"""El modo ninos en QEMU: se activa en Configuracion, se entra sin PIN, solo se abren los programas y las webs elegidos, y sus archivos van aparte.
tools/ninos_test.py CARPETA [pon entra red]   (PUERTO=4324). "red" necesita Internet"""
import concurrent.futures, hashlib, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4324')); os.makedirs(out, exist_ok=True)
def sesion(p):
    s = bytes(range(16)); h = hashlib.sha256(s + p.encode()).digest()
    for _ in range(20000): h = hashlib.sha256(h + s).digest()
    return f'pin={s.hex()}:{h.hex()}\n'.encode()
AJ = 'zona=Europe/Madrid\nterminal_logo=0\n'; ENTRA = ['wait:sesion: pantalla de inicio', 'sleep:1', 'key:ret', 'sleep:0.6', 'type:4321', 'wait:sesion: escritorio', 'wait:vfs: /sys', 'sleep:1']
CHIP = ['click:50,782', 'sleep:0.6', 'click:170,446', 'sleep:0.8']; NINO = ['wait:sesion: pantalla de inicio', 'wait:vfs: /sys', 'sleep:1.5', 'shot:1-inicio', 'click:760,400', 'wait:sesion: ninos', 'waitcount:sesion: escritorio|1', 'sleep:1.5']
SIN = ['--no-login']; PROG = 'browser,calc,files,term,snake'; TXT = f'activo=1\nedad=9\nweb=lista\nprogramas={PROG}\nsitio=example.com\nsin=scratch.mit.edu\n'
CX, CY = 116, 102   # Configuracion, abierta desde el Terminal en 1280x800
def pon():
    """el administrador lo activa, elige edad, programas y webs; cierra la sesion y sale la tarjeta"""
    img = disco(out, 'pon', {'ZUNZUN/SESION.TXT': sesion('4321')}, AJ); en = lambda x, y: f'click:{CX + x},{CY + y}'
    t = vm(out, 'pon', img, ENTRA + TERM + ['type:config ninos\n', 'sleep:1.5', 'shot:1-antes', en(270, 112), 'wait:ninos: activado', en(216 + 300 + 4 * 40 + 18, 112), 'wait:ninos: edad (activo 1, edad 12', 'shot:2-programas', en(216 + 136 + 60, 210), 'sleep:0.4', 'shot:3-webs',
        en(500, 517), 'sleep:0.2', 'type:https://www.Colegio-Ejemplo.org/aula?x=1\n', 'wait:ninos: colegio-ejemplo.org', 'sleep:0.4', 'shot:4-anadida', en(226, 236 + 24 + 8), 'wait:ninos: quita', 'sleep:0.3', 'shot:5-quitada'] + CHIP + ['click:235,528', 'wait:sesion: cerrada', 'sleep:1.5', 'shot:6-inicio'], P, mas=SIN)
    b = (imgfs.get(img, 'ZUNZUN/NINOS.TXT') or b'').decode(); bien('activo=1\nedad=12\nweb=lista\n' in b and 'sitio=colegio-ejemplo.org\n' in b and b.count('\nsin=') == 1, 'lo elegido queda guardado')
def entra():
    """la sesion: sin PIN, solo sus programas, sin llegar a lo del administrador, y lo suyo se queda"""
    img = disco(out, 'entra', {'ZUNZUN/SESION.TXT': sesion('4321'), 'ZUNZUN/NINOS.TXT': TXT.encode(), 'DOCS/secreto.txt': b'cosas de mayores\n'}, AJ)
    t = vm(out, 'entra', img, NINO + ['click:50,782', 'sleep:0.8', 'shot:2-menu', 'key:esc', 'sleep:0.3', 'click:640,300'], P + 1, mas=SIN)
    bien('sesion: ninos' in t and 'ninos: 9 anos, web Lista' in t, 'se entra sin PIN, con su edad'); bien(imgfs.get(img, 'NINOS/ZUNZUN/AJUSTES.TXT') is not None, 'con su propia carpeta')
def terminal(): return M('term', nino=PROG) + ['sleep:1.5', 'click:400,300', 'sleep:0.3']
def rincones():
    """desde un terminal que le han dejado: ni programas que no son suyos, ni los archivos del administrador, ni sus propias normas"""
    img = disco(out, 'rincones', {'ZUNZUN/SESION.TXT': sesion('4321'), 'ZUNZUN/NINOS.TXT': TXT.encode(), 'DOCS/secreto.txt': b'cosas de mayores\n'}, AJ)
    t = vm(out, 'rincones', img, NINO + terminal() + ['type:config ninos\n', 'sleep:0.8', 'type:correo\n', 'sleep:0.8', 'type:cat /sys/DOCS/secreto.txt\n', 'sleep:0.5', 'type:cat /sys/NINOS/../DOCS/secreto.txt\n', 'sleep:0.5', 'type:cat /sys/ZUNZUN/SESION.TXT\n', 'sleep:0.5',
        'type:echo activo=1 > /sys/ZUNZUN/NINOS.TXT\n', 'sleep:0.5', 'type:echo hola > /sys/DOCS/mio.txt\n', 'sleep:0.8', 'type:cp /rd/bin/config /rd/tmp/calc\n', 'sleep:0.8', 'type:/rd/tmp/calc\n', 'sleep:0.8', 'shot:3-terminal', 'type:calc\n', 'wait:/rd/bin/calc', 'sleep:0.5'], P + 2, mas=SIN)
    bien('/rd/bin/config' not in t and '/rd/bin/correo' not in t and 'proceso' in t and '/rd/tmp/calc' not in t, 'los programas que no son suyos no se abren'); bien(imgfs.get(img, 'ZUNZUN/NINOS.TXT') == TXT.encode(), 'las normas no cambian'); bien((imgfs.get(img, 'NINOS/DOCS/mio.txt') or b'').startswith(b'hola') and not imgfs.get(img, 'DOCS/mio.txt'), 'lo suyo va a su carpeta y se queda')
def red():
    """el navegador propio: una web de la lista, otra que no, y por su numero"""
    img = disco(out, 'red', {'ZUNZUN/SESION.TXT': sesion('4321'), 'ZUNZUN/NINOS.TXT': TXT.encode()}, AJ)
    t = vm(out, 'red', img, NINO + terminal() + ['wait:red: IP', 'type:browser\n', 'wait:navegador: inicio de los ninos', 'sleep:0.8', 'shot:4-inicio', 'key:ctrl-l', 'type:https://example.com/\n', 'wait:navegador https://example.com/', 'sleep:0.6', 'shot:5-si', 'key:ctrl-l', 'type:https://www.iana.org/\n', 'wait:navegador: fuera de la lista', 'sleep:0.6', 'shot:6-no',
        'key:ctrl-l', 'type:https://1.1.1.1/\n', 'waitcount:navegador: fuera de la lista|2', 'key:ctrl-l', 'type:http://10.0.2.2:631/\n', 'sleep:1', 'key:ctrl-l', 'type:http://10.0.2.2:80/\n', 'waitcount:navegador: fuera de la lista|3', 'sleep:0.5'], P + 3, mas=SIN)
    bien('navegador https://example.com/: 0 estado 200' in t, 'una web que han anadido los padres se abre'); bien('guardia: browser no puede ir a www.iana.org' in t, 'una que no esta, no'); bien('guardia pregunta' not in t, 'y no se pregunta a nadie')
def familiar():
    """el filtro familiar: una web cualquiera se abre, y una de las que Cloudflare tiene para probar el filtro (es inofensiva), no; el DNS no se puede cambiar por otro"""
    img = disco(out, 'familiar', {'ZUNZUN/SESION.TXT': sesion('4321'), 'ZUNZUN/NINOS.TXT': TXT.replace('web=lista', 'web=familiar').encode()}, AJ)
    t = vm(out, 'familiar', img, NINO + M('term', nino=PROG) + ['sleep:1.5', 'click:400,300', 'wait:red: IP', 'type:browser http://www.iana.org/\n', 'sleep:7', 'shot:c-si', 'key:alt-f4', 'sleep:1', 'type:browser http://nudity.testcategory.com/\n', 'wait:navegador: fuera de la lista', 'sleep:0.6', 'shot:d-no', 'key:alt-f4', 'sleep:1',
        'type:ping www.youtube.com\n', 'sleep:3', 'type:ping www.google.com\n', 'sleep:3', 'shot:e-dns'], P + 5, mas=SIN)
def firefox():
    """Firefox con su propio perfil: la pagina de inicio, una web de la lista y otra que no"""
    ff = open('build/polen/FIREFOX.ZPK', 'rb').read(); img = disco(out, 'firefox', {'ZUNZUN/SESION.TXT': sesion('4321'), 'ZUNZUN/NINOS.TXT': TXT.replace('files,', 'files,polen,').encode(), 'PROGRAMAS/FIREFOX.ZPK': ff}, AJ, mb=900)
    t = vm(out, 'firefox', img, NINO + M('polen', nino=PROG + ',polen') + ['wait:polen: ninos:', 'wait:polen: enlace listo', 'wait:js: abierta', 'sleep:3', 'shot:7-inicio', 'key:ctrl-l', 'sleep:0.5', 'type:https://example.com/\n', 'sleep:9', 'shot:8-si', 'key:ctrl-l', 'sleep:0.5', 'type:https://www.iana.org/\n', 'wait:fuera de la lista: www.iana.org', 'sleep:3', 'shot:9-no',
        'key:ctrl-l', 'sleep:0.5', 'type:about:config\n', 'sleep:3', 'shot:a-config', 'key:ctrl-shift-p', 'sleep:3', 'shot:b-privada', 'click:1266,14', 'wait:polen: datos guardados', 'sleep:3'], P + 4, mem='3072', timeout='200', mas=SIN)
    bien(imgfs.get(img, 'NINOS/ZUNZUN/POLEN/FIREFOX.DAT') is not None and imgfs.get(img, 'ZUNZUN/POLEN/FIREFOX.DAT') is None, 'su perfil va en su carpeta')
if __name__ == '__main__':
    T = sys.argv[2:] or ['pon', 'entra', 'rincones']
    with concurrent.futures.ThreadPoolExecutor(3) as ex: [f.result() for f in [ex.submit(globals()[x]) for x in T]]
    fin('ninos_test')
