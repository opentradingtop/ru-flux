#!/usr/bin/env python3
"""Actualizar Firefox en QEMU, contra un Alpine de mentira (tools/fake_alpine.py). Uso: renueva_test.py CARPETA [mini|firefox|vuelta|aleman...]   (por defecto, todas a la vez)
mini     con un paquete pequeno: indice firmado por otro, descarga cortada y descarga estropeada, dejarlo a medias, y que el paquete nuevo
         lleve exactamente lo que tiene que llevar
firefox  con build/polen/FIREFOX.ZPK, si esta: se usa, se rehace entero, se abre el nuevo, tambien al reiniciar, se vuelve al de antes; y los datos siguen
vuelta   con el mismo: la version nueva no se abre, o el paquete esta estropeado, o se apago el equipo al estrenarla: se abre la que funcionaba
aleman   con el mismo y el sistema en aleman: Firefox sale en ingles y ofrece su idioma, se descarga suelto y al abrirlo otra vez ya sale en aleman
Con NUCLEOS=1, MODO=uefi o PUERTO=4780 delante se cambia lo que se prueba (usa ocho puertos)."""
import concurrent.futures, hashlib, io, os, random, re, shutil, subprocess, sys, threading, time, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); import imgfs; from fake_alpine import Alpine, Clave, tar
out = os.path.abspath(sys.argv[1]); QUE = sys.argv[2:] or ['mini', 'firefox', 'vuelta', 'aleman']; NUC, MODO, PUERTO = os.environ.get('NUCLEOS', '4'), os.environ.get('MODO', 'bios'), int(os.environ.get('PUERTO', '4780')); PY = [sys.executable, '-I']; fallos = []; DICE = threading.Lock()
os.makedirs(out, exist_ok=True); ZPK = 'build/polen/FIREFOX.ZPK'; FE = 'usr/lib/firefox-esr/'; XPI = FE + 'browser/extensions/langpack-es-ES@firefox.mozilla.org.xpi'; CAMPO = b'\x48\xC7\x06\0\0\0\0\x41\xF6\x40\x10\x01\x0F\x85'
def bien(c, t):
    with DICE: print(('ok ' if c else 'FALLO: ') + t, flush=True)
    if not c: fallos.append(t)
ns = {}; src = open('tools/polen_test.py', encoding='utf8').read(); exec(src[src.index('FAM = '):src.index('def vm(')], ns)
def term(ff): ns['FAM'][-1] = [x for x in ns['FAM'][-1] if x != 'renueva'] + ['renueva'] * ff; return ns['INI'] + ns['M']('term') + ['sleep:1.5', 'click:400,300', 'sleep:0.3']
subprocess.run(['tools/pruebas/paquete/hace.sh', out + '/h'], check=True); subprocess.run(['cc', '-O2', '-w', '-o', out + '/h/mkzpk', 'tools/polen/mkzpk.c'], check=True); H = out + '/h/paquete'
CL, MALA = Clave(out, 'prueba.rsa.pub'), Clave(out, 'otra.rsa.pub'); TURNO = threading.Lock()
BASE = [(c, None) for c in ('dev/', 'dev/pts/', 'dev/shm/', 'proc/', 'sys/', 'run/', 'tmp/')] + [('etc/hosts', b'127.0.0.1 localhost\n'), ('etc/hostname', b'localhost\n'), ('etc/resolv.conf', b''), ('etc/mtab', '../proc/mounts')]   # alpine-baselayout: esa /proc vacia tapaba la del sistema y Firefox no se abria
def cambia_ajuste(img, k, v):
    with TURNO: a = [l for l in (imgfs.get(img, 'ZUNZUN/AJUSTES.TXT') or b'').decode().split('\n') if l and not l.startswith(k + '=')]; imgfs.put(img, {'ZUNZUN/AJUSTES.TXT': '\n'.join(a + [f'{k}={v}']) + '\n'})
def dentro(z):   # ruta -> (tipo, suma o a donde apunta)
    r = {}
    for l in subprocess.run([H, 'sumas', z], check=True, capture_output=True, text=True).stdout.split('\n')[:-1]: m, _, s, p = l.split(' ', 3); p, _, e = p.rpartition(' '); r[p] = (m[:-3], s if m[:-3] == '100' else e)
    return r
def maquina(n, i, al, zpk, mem, mb, pasos, extra={}):
    d = f'{out}/{n}'; os.makedirs(d, exist_ok=True); img, p = d + '/d.img', PUERTO + 2 * i; res = d + '/res'; shutil.rmtree(res, ignore_errors=True); shutil.copytree('user/res', res); open(res + '/alpine.txt', 'w').write(al.sitios(p + 1)); al.sirve(p + 1)
    subprocess.run(PY + ['tools/mkinitrd.py', d + '/INITRD.BIN', 'build/rd', res, 'build/inst', 'build/textos'], check=True, stdout=subprocess.DEVNULL)
    subprocess.run(PY + ['tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', d + '/INITRD.BIN', 'docs/LEEME.TXT', img, '--disk-bytes', str(mb << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, mb << 20)
    with TURNO: imgfs.put(img, {'PROGRAMAS/FIREFOX.ZPK': open(zpk, 'rb').read(), 'ZUNZUN/POLEN/.x': '', **extra})
    def corre(k, pasos, seg):
        r = subprocess.run(PY + ['tools/vm.py', '--mode', MODO, '--img', img, '--out', f'{d}/{k}', '--mem', str(mem), '--timeout', str(seg), '--port', str(p), f'--qemu=-smp {NUC}'] + pasos, capture_output=True, text=True); t = open(f'{d}/{k}/serial-{MODO}.log', errors='replace').read()
        with DICE: print(f'--- {n} {k}\n' + '\n'.join(re.findall(r'(?:\[prueba\] renueva|polen: (?:version|vuelta|cambio|js: a|actua|toca|primera|Firefox|tampoco|el paquete|se dice)).*', t)), flush=True)
        bien(not r.returncode and 'PANICO' not in t, f'{n} {k}: la maquina llega al final' + ('' if not r.returncode else ' ' + (r.stdout + r.stderr)[-300:])); return t
    return img, corre
def saca(img, r, a):
    with TURNO: b = imgfs.get(img, r)
    if b is None: return None
    open(a, 'wb').write(b); return a

def mini():
    z = random.Random(7); xul = bytearray(z.randbytes(3_000_000) + bytes(3_000_000)); xul[2_999_990:2_999_990 + len(CAMPO)] = CAMPO; xul = bytes(xul); grande = z.randbytes(700_000)
    L = 'usr/share/licenses/PAQUETES.TXT'; puestos = [('bubblewrap', '0.13.1-r1'), ('busybox-binsh', '1-r0'), ('firefox-esr', '153.9.0-r0'), ('libxml2', '2.13.9-r5'), ('zlib', '1.4-r0'), ('es-ES.xpi', '153.9.0'), ('alpine-baselayout', '3-r0')]
    viejo = {L: ('Firefox 153.9.0 para ZunzunOS\n\n' + ''.join(f'{a}  {b}  MIT  https://x\n' for a, b in puestos)).encode(), 'etc/polen.txt': b'nombre=Firefox\norden=/usr/lib/firefox-esr/no\n', FE + 'libxul.so': b'viejo' * 90000, FE + 'sobra.so': b'fuera', XPI: b'idioma viejo', FE + 'browser/defaults/preferences/zunzun.js': b'nuestro',
        'usr/bin/bwrap': b'\x7fELF nuestro', 'usr/lib/libz.so.1.4': grande, 'usr/lib/libz.so.1': 'libz.so.1.4', 'usr/lib/libxml2.so.2.13.9': b'xml viejo', 'usr/lib/libxml2.so.2': 'libxml2.so.2.13.9', 'usr/share/mime/mime.cache': b'cache' * 5000}
    open(out + '/mini.tar', 'wb').write(tar(sorted(viejo.items()))); subprocess.run([out + '/h/mkzpk', out + '/mini.zpk', out + '/mini.tar'], check=True, stdout=subprocess.DEVNULL)
    al = Alpine(CL); al.pon('community', 'firefox-esr', '153.10.0-r0', [(FE, None), (FE + 'libxul.so', xul), (FE + 'nuevo.so', b'nuevo'), (FE + 'no', b'esto no se puede abrir'), (FE + 'crashreporter', b'no')], 'so:libz.so.1 so:libnueva.so.3 /bin/sh', 'cmd:firefox-esr=153.10.0-r0'); al.pon('main', 'libxml2', '2.15.4-r0', [('usr/lib/libxml2.so.16', 'libxml2.so.16.1'), ('usr/lib/libxml2.so.16.1', b'xml nuevo' * 100)], '', 'so:libxml2.so.16=16.1')
    al.pon('main', 'libnueva', '3-r0', [('usr/lib/libnueva.so.3', b'hacia falta')], '', 'so:libnueva.so.3=3'); al.pon('main', 'bubblewrap', '0.14-r0', [('usr/bin/bwrap', b'el de Alpine'), ('usr/share/man/man1/bwrap.1', b'no')]); al.pon('main', 'alpine-baselayout', '3-r1', BASE); al.ficha('main', 'zlib', '1.4-r0', da='so:libz.so.1=1.4'); al.ficha('main', 'busybox-binsh', '1-r0', da='/bin/sh'); al.idioma('153.10.0', b'idioma nuevo' * 2000)
    al.indices(MALA); al.otra = {k: v for k, v in al.archivos.items() if 'community' in k and 'APKINDEX' in k}; al.indices(); al.corta.add('firefox-esr-153.10.0-r0.apk'); al.rompe.add('libxml2-2.15.4-r0.apk')
    img, corre = maquina('mini', 0, al, out + '/mini.zpk', 2200, 300, None, {'ZUNZUN/RENUEVA/vieja-1-r0.apk': 'de otro dia'})
    t = corre('r1', term(1) + ['wait:red: IP', 'type:renueva\n', 'wait:renueva error 4', 'sleep:0.6', 'shot:firma', 'key:ret', 'wait:renueva puesta', 'sleep:0.6', 'shot:hay', 'key:ret', 'wait:renueva preparado', 'sleep:1', 'shot:preparado', 'key:esc', 'sleep:1', 'type:renueva\n', 'sleep:2', 'shot:otra-vez', 'key:esc', 'sleep:1'], 60)
    bien('puesta 153.9.0, hay 153.10.0, 5 paquetes' in t, 'mini: sabe que hay que descargar, con lo que ahora hace falta y antes no'); bien('renueva clave desconocida' in t, 'mini: un indice firmado por otro no vale')
    P = al.pedido; ff = [x for x in P if 'firefox-esr-' in x]; bien(len(ff) == 2 and 'bytes=' in ff[1], f'mini: tras el corte sigue donde estaba {ff}'); bien(sum('libxml2-' in x for x in P) == 2, 'mini: lo que llega estropeado se vuelve a pedir')
    with TURNO: q = sorted(x for x in imgfs.ls(img, 'PROGRAMAS') if not x.startswith('.')); r = [x for x in imgfs.ls(img, 'ZUNZUN/RENUEVA') if not x.startswith('.')]
    bien('FIREFOX.NUE' in q and 'FIREFOX.ZPK' in q and 'FIREFOX.HAC' not in q and not r, f'mini: queda preparado al lado, sin restos: {q} {r}'); n = saca(img, 'PROGRAMAS/FIREFOX.NUE', out + '/mini/nue.zpk')
    if n:
        s = lambda b: ('100', hashlib.sha256(b).hexdigest()); g = dentro(n); e = {FE + 'libxul.so': s(xul), FE + 'nuevo.so': s(b'nuevo'), FE + 'no': s(b'esto no se puede abrir'), XPI: s(b'idioma nuevo' * 2000), FE + 'browser/defaults/preferences/zunzun.js': s(b'nuestro'), 'usr/bin/bwrap': s(viejo['usr/bin/bwrap']), 'usr/lib/libz.so.1.4': s(grande), 'usr/lib/libz.so.1': ('120', 'libz.so.1.4'), 'usr/lib/libxml2.so.16.1': s(b'xml nuevo' * 100), 'usr/lib/libxml2.so.16': ('120', 'libxml2.so.16.1'),
            'usr/lib/libnueva.so.3': s(b'hacia falta'), 'usr/share/mime/mime.cache': s(b'cache' * 5000), 'etc/mtab': ('120', '../proc/mounts'), 'etc/polen.txt': s(b'nombre=Firefox\norden=/usr/lib/firefox-esr/no\ncampo=2999990\n')}
        bien(not [k for k in g if k.split('/')[0] in ('dev', 'proc', 'sys') or k in ('etc/hosts', 'etc/hostname', 'etc/resolv.conf')], 'mini: sin lo que pone el sistema'); x = {k: v for k, v in g.items() if v[0] != '40' and 'PAQUETES' not in k}; bien(x == e, 'mini: el paquete nuevo lleva justo lo que tiene que llevar' + ('' if x == e else f': sobra {sorted(set(x) - set(e))}, falta {sorted(set(e) - set(x))}, distinto {[k for k in e if k in x and x[k] != e[k]]}'))
    # ni el nuevo ni el de antes se abren: se prueban los dos, se dice y se deja como estaba. Y si se fue la luz entre dos cambios de nombre, se acaba lo que falte
    with TURNO: imgfs.put(img, {'ZUNZUN/POLEN/FIREFOX.DAT': 'los datos'})
    t = corre('r2', term(1) + ['type:polen\n', 'wait:polen: version nueva puesta: 0', 'wait:polen: vuelta a la version de antes: 0', 'wait:polen: tampoco la de antes; todo como estaba: 0', 'sleep:2', 'shot:ninguna', 'key:ret', 'sleep:1', 'click:300,480', 'type:ls /sys/PROGRAMAS\n', 'sleep:1', 'shot:los-dos', 'type:rm /sys/PROGRAMAS/FIREFOX.ZPK\n', 'sleep:1', 'type:polen\n', 'wait:polen: cambio de version a medias, acabado', 'waitcount:no se ha abierto|3', 'sleep:2', 'shot:recupera', 'key:ret', 'sleep:1', 'click:300,480',
        'type:mv /sys/PROGRAMAS/FIREFOX.ZPK /sys/PROGRAMAS/FIREFOX.NUE\n', 'type:cp /rd/res/tono.wav /sys/PROGRAMAS/FIREFOX.HAC\n', 'sleep:1'] + ns['M']('renueva') + ['wait:renueva cambio a medias, acabado', 'wait:renueva puesta', 'sleep:1', 'shot:recupera2'], 60)
    bien('Firefox 153.10.0 no se ha abierto (2)' in t and 'Firefox 153.9.0 no se ha abierto (3)' in t, 'mini: se prueba el nuevo y despues el de antes')
    with TURNO: q = sorted(x for x in imgfs.ls(img, 'PROGRAMAS') if not x.startswith('.')); a = imgfs.get(img, 'ZUNZUN/POLEN/ANTES/FIREFOX.DAT'); b = imgfs.get(img, 'ZUNZUN/POLEN/FIREFOX.DAT')
    bien(q == ['FIREFOX.ZPK'] and saca(img, 'PROGRAMAS/FIREFOX.ZPK', out + '/mini/fin.zpk') and open(out + '/mini/fin.zpk', 'rb').read() == open(out + '/mini.zpk', 'rb').read(), f'mini: el de antes sigue entero: {q}'); bien(a == b'los datos' and b == b'los datos', 'mini: los datos del usuario siguen, y hay copia')
    os.remove(img)

UNO = '<!doctype html><title>Uno</title><body><script>let n=+(localStorage.n||0)+1;localStorage.n=n;document.title="Pagina uno "+n+"."</script>'
ABRE = ['type:polen /sys/DOCS/Web apps/uno.html\n']   # la pagina cuenta las veces que se ha abierto: si los datos siguen, sigue la cuenta
listo = lambda k, n=0: [f'waitcount:primera ventana|{k}', f'waitcount:js: abierta Pagina uno {n or k}.|1', 'sleep:2']; cierra = lambda k: ['key:alt-f4', f'waitcount:(polen) termino|{k}', 'sleep:1', 'click:300,480', 'sleep:0.3']
def firefox():
    if not os.path.exists(ZPK): print('se salta firefox: falta ' + ZPK); return
    d = out + '/ff'; shutil.rmtree(d, ignore_errors=True); subprocess.run([H, 'saca', ZPK, FE, d], check=True); subprocess.run([H, 'saca', ZPK, 'usr/share/licenses/', d], check=True); puestos = [l.split('  ')[:2] for l in open(d + '/usr/share/licenses/PAQUETES.TXT').read().split('\n')[2:] if '  ' in l]
    v = []; xpi = b''
    for c, _, fs in os.walk(d + '/' + FE):
        for f in sorted(fs):
            r = os.path.relpath(os.path.join(c, f), d); b = open(os.path.join(c, f), 'rb').read()
            if r == XPI: xpi = b
            elif not r.endswith('zunzun.js'): v.append((r, b.replace(b'Version=153.9.0', b'Version=153.99.0') if r.endswith('application.ini') else b))
    al = Alpine(CL); al.pon('community', 'firefox-esr', '153.99.0-r0', v)
    for a, b in puestos:
        if a not in ('firefox-esr', 'es-ES.xpi', 'es_ES (hunspell)', 'alpine-baselayout'): al.ficha('main', a, b)
    al.pon('main', 'alpine-baselayout', '99-r0', BASE); al.idioma('153.99.0', xpi); al.indices(); shutil.rmtree(d)
    img, corre = maquina('firefox', 1, al, ZPK, 3072, 1600, None, {'DOCS/Web apps/uno.html': UNO})
    # Acerca de Firefox tiene el boton; se actualiza con Firefox abierto; al cerrarlo y abrirlo es el nuevo; al reiniciar tambien; y se vuelve al de antes
    t = corre('r1', term(1) + ['wait:red: IP'] + ABRE + ['wait:guardia pregunta: zpk.firefox', 'wait:primera ventana', 'sleep:3', 'click:590,470'] + listo(1) + ['sleep:2', 'click:1255,90', 'sleep:3', 'shot:0-menu', 'click:1043,340', 'wait:js: acerca con boton', 'sleep:2', 'shot:1-acerca', 'click:1034,330', 'wait:renueva puesta', 'sleep:1', 'shot:2-hay',
        'key:ret', 'sleep:4', 'shot:3-baja', 'wait:renueva preparado', 'sleep:1', 'shot:4-preparado', 'key:esc', 'sleep:1'] + cierra(1) + ABRE + ['wait:polen: version nueva puesta: 0'] + listo(2) + ['shot:5-nuevo'] + cierra(2), 240)
    bien('puesta 153.9.0, hay 153.99.0, 2 paquetes' in t, 'firefox: solo se descarga lo que cambia'); bien('polen: el paquete ha cambiado' in t and 'Firefox 153.99.0, estado 1' in t, 'firefox: al abrirlo otra vez, sin reiniciar, ya es el nuevo')
    with TURNO: q = sorted(x for x in imgfs.ls(img, 'PROGRAMAS') if not x.startswith('.'))
    n = saca(img, 'PROGRAMAS/FIREFOX.ZPK', out + '/firefox/nuevo.zpk'); v = subprocess.run([H, 'vale', n], capture_output=True, text=True).stdout.strip(); bien(q == ['FIREFOX.ANT', 'FIREFOX.ZPK'] and v == 'Ok(())', f'firefox: el paquete nuevo esta completo y se guarda el de antes: {q} {v}'); os.remove(n)
    t = corre('r2', term(1) + ['wait:red: IP'] + ABRE + listo(1, 3) + ['shot:6-al-reiniciar'] + cierra(1) + ['type:renueva\n', 'wait:renueva puesta', 'sleep:1', 'shot:7-al-dia', 'click:459,552', 'sleep:1', 'shot:8-pregunta', 'key:ret', 'wait:renueva vuelta a 153.9.0: 0', 'sleep:1', 'shot:9-vuelto', 'key:esc', 'sleep:1', 'click:300,480'] + ABRE + listo(2, 4) + cierra(2), 150)
    bien('puesta 153.99.0, hay 153.99.0, 0 paquetes' in t, 'firefox: despues ya esta al dia'); bien('Firefox 153.99.0, estado 0' in t and 'Firefox 153.9.0, estado 3' in t, 'firefox: el nuevo se abre tambien al reiniciar, y al volver se abre el de antes')
    with TURNO: q = sorted(x for x in imgfs.ls(img, 'PROGRAMAS') if not x.startswith('.')); a = sorted(x for x in imgfs.ls(img, 'ZUNZUN/POLEN/ANTES') if not x.startswith('.')); c = (imgfs.get(img, 'ZUNZUN/AJUSTES.TXT') or b'').decode()
    bien(q == ['FIREFOX.ZPK'] and saca(img, 'PROGRAMAS/FIREFOX.ZPK', out + '/firefox/fin.zpk') and open(out + '/firefox/fin.zpk', 'rb').read() == open(ZPK, 'rb').read(), f'firefox: al volver queda el de antes, identico: {q}'); bien('FIREFOX.DAT' in a, f'firefox: antes de estrenar la nueva se guarda copia de los datos: {a}'); bien('firefox_nuevo=0' in c or 'firefox_nuevo' not in c, 'firefox: la nueva se da por buena al ver que se abre'); os.remove(img); os.remove(out + '/firefox/fin.zpk')

def vuelta():
    if not os.path.exists(ZPK): print('se salta vuelta: falta ' + ZPK); return
    def roto(n, v): f = f'{out}/roto-{n}'; open(f + '.tar', 'wb').write(tar([('usr/share/licenses/PAQUETES.TXT', f'Firefox {v} para Ru Flux\n\nfirefox-esr  {v}-r0  MPL  u\n'.encode()), ('etc/polen.txt', b'nombre=Firefox\norden=/usr/lib/firefox-esr/no\n'), (FE + 'no', b'no es un programa')])); subprocess.run([out + '/h/mkzpk', f + '.zpk', f + '.tar'], check=True, stdout=subprocess.DEVNULL); return open(f + '.zpk', 'rb').read()
    al = Alpine(CL); al.pon('community', 'firefox-esr', '153.77.0-r0', [(FE + 'x', b'x')]); al.indices(); bueno = open(ZPK, 'rb').read(); img, corre = maquina('vuelta', 2, al, ZPK, 3072, 1600, None, {'DOCS/Web apps/uno.html': UNO, 'PROGRAMAS/FIREFOX.NUE': roto('a', '153.77.0')})
    en = lambda: sorted(x for x in imgfs.ls(img, 'PROGRAMAS') if not x.startswith('.')); igual = lambda: imgfs.get(img, 'PROGRAMAS/FIREFOX.ZPK') == bueno
    # la nueva no se abre: sin preguntar nada se abre la de antes, con lo que se habia pedido, y se dice. Despues, en vez del paquete hay otra cosa
    t = corre('r1', term(1) + ABRE + ['wait:guardia pregunta: zpk.firefox', 'shot:1-permiso', 'click:590,470', 'wait:polen: vuelta a la version de antes: 0', 'wait:primera ventana', 'sleep:3', 'click:590,470'] + listo(1) + ['wait:js: aviso vuelta', 'sleep:1', 'shot:2-aviso'] + cierra(2) + ['type:mv /sys/PROGRAMAS/FIREFOX.ZPK /sys/PROGRAMAS/FIREFOX.ANT\n', 'type:cp /rd/res/tono.wav /sys/PROGRAMAS/FIREFOX.ZPK\n', 'sleep:2'] + ABRE + ['waitcount:polen: vuelta a la version de antes: 0|2'] + listo(2) + cierra(4), 150)
    bien('Firefox 153.77.0 no se ha abierto (2)' in t and 'Firefox 153.9.0, estado 3' in t, 'vuelta: la nueva no se abre y se abre sola la de antes')
    with TURNO: bien(en() == ['FIREFOX.ZPK'] and igual(), f'vuelta: queda la que funciona, entera: {en()}'); imgfs.put(img, {'PROGRAMAS/FIREFOX.ANT': bueno, 'PROGRAMAS/FIREFOX.ZPK': bueno[:90_000_000]})
    # el paquete esta cortado; y despues, se apago el equipo mientras se estrenaba una: se pregunta
    t = corre('r2', term(1) + ABRE + ['wait:polen: vuelta a la version de antes: 0'] + listo(1, 3) + cierra(2), 100); bien('estado 3' in t and 'no se ha abierto (0)' in t, 'vuelta: con el paquete cortado, tambien')
    with TURNO: bien(en() == ['FIREFOX.ZPK'] and igual(), f'vuelta: queda la que funciona, entera: {en()}'); imgfs.put(img, {'PROGRAMAS/FIREFOX.ANT': bueno, 'PROGRAMAS/FIREFOX.ZPK': roto('b', '153.76.0')})
    cambia_ajuste(img, 'firefox_nuevo', 2); cambia_ajuste(img, 'firefox_fallo', '153.77.0')
    t = corre('r3', term(1) + ['wait:red: IP', 'type:renueva\n', 'wait:renueva ya fallo 153.77.0', 'sleep:1', 'shot:4-ya-fallo', 'key:esc', 'sleep:1', 'click:300,480'] + ABRE + ['sleep:3', 'shot:3-pregunta', 'key:ret', 'wait:polen: vuelta a la version de antes: 0'] + listo(1, 4) + ['waitcount:procesos, |1', 'sleep:3', 'type:x'], 130); bien('Firefox 153.9.0, estado 3' in t, 'vuelta: si se apago al estrenarla, se pregunta')
    with TURNO: bien(en() == ['FIREFOX.ZPK'] and igual(), f'vuelta: la que no va se borra a los 40 s de verse que la otra si: {en()}')
    os.remove(img)
def en_aleman(xpi):   # el idioma espanol cambiado de nombre: vale para ver que se pone, no para leerlo
    a, b = zipfile.ZipFile(io.BytesIO(xpi)), io.BytesIO()
    with zipfile.ZipFile(b, 'w', zipfile.ZIP_DEFLATED) as z:
        for n in a.namelist():
            if n.startswith('META-INF/'): continue
            d = a.read(n); z.writestr(n.replace('es-ES', 'de'), d.replace(b'es-ES', b'de') if n.endswith(('.json', '.manifest')) else d.replace(b'Nueva ventana', b'Neues Fenster') if n.endswith('.ftl') else d)
    return b.getvalue()
def aleman():
    if not os.path.exists(ZPK): print('se salta aleman: falta ' + ZPK); return
    d = out + '/de'; shutil.rmtree(d, ignore_errors=True); subprocess.run([H, 'saca', ZPK, XPI, d], check=True); subprocess.run([H, 'saca', ZPK, 'usr/share/licenses/', d], check=True); puestos = [l.split('  ')[:2] for l in open(d + '/usr/share/licenses/PAQUETES.TXT').read().split('\n')[2:] if '  ' in l]
    al = Alpine(CL); ver = next(b for a, b in puestos if a == 'firefox-esr').rsplit('-', 1)[0]; xpi = open(f'{d}/{XPI}', 'rb').read(); de = en_aleman(xpi); shutil.rmtree(d)
    for a, b in puestos:
        if '.xpi' not in a and 'hunspell)' not in a: al.ficha('community' if a == 'firefox-esr' else 'main', a, b)
    al.idioma(ver, xpi, de); al.indices(); al.rompe.add('de.xpi'); img, corre = maquina('aleman', 3, al, ZPK, 3072, 700, None, {'DOCS/Web apps/uno.html': UNO, 'ZUNZUN/POLEN/DE-150.1.0.XPI': 'el de una version que ya no esta'}); cambia_ajuste(img, 'idioma', 2)
    t = corre('r1', term(1) + ['wait:red: IP'] + ABRE + ['wait:guardia pregunta: zpk.firefox', 'wait:primera ventana', 'sleep:3', 'click:590,470'] + listo(1) + ['wait:js: idioma ', 'sleep:2', 'shot:1-ingles', 'type:x', 'click:300,480'] + cierra(1) + ['type:renueva\n', 'wait:renueva falta el aleman', 'sleep:1', 'shot:2-falta', 'key:ret',
        f'wait:renueva aleman de la {ver}: ', 'sleep:1', 'shot:3-estropeado', 'key:ret', 'waitcount:renueva falta el aleman|2', 'sleep:1', 'key:ret', f'wait:renueva aleman de la {ver}: 0', 'sleep:1', 'shot:4-puesto', 'key:esc', 'sleep:1', 'click:300,480'] + ABRE + listo(2) + ['waitcount:js: idioma |2', 'sleep:2', 'shot:5-aleman', 'click:1255,90', 'sleep:2', 'shot:6-menu'], 220)
    bien(f'aleman para la {ver}: no esta' in t and 'js: idioma en-' in t, 'aleman: sin su idioma sale en ingles'); bien(f'aleman para la {ver}: puesto' in t and re.search(r'js: idioma de\b', t), 'aleman: con el, sale en aleman')
    with TURNO: q = sorted(x for x in imgfs.ls(img, 'ZUNZUN/POLEN') if x.startswith('DE-')); bien(q == [f'DE-{ver}.XPI'] and imgfs.get(img, 'ZUNZUN/POLEN/' + q[0]) == de, f'aleman: queda el de esta version, entero, y el viejo se va: {q}')
    os.remove(img)
with concurrent.futures.ThreadPoolExecutor(4) as ej: [f.result() for f in [ej.submit(globals()[q]) for q in QUE]]
print('BIEN' if not fallos else 'FALLOS: ' + '; '.join(fallos)); sys.exit(bool(fallos))
