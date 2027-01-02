#!/usr/bin/env python3
"""Abrir con... y Firefox: web apps propias, PDF, pestana nueva con Firefox ya abierto, imprimir desde Firefox. En QEMU.
  tools/abrir_test.py CARPETA     (necesita build/polen/FIREFOX.ZPK; si falta se salta)"""
import os, re, struct, subprocess, sys, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); fallo = 0; F = 'build/polen/FIREFOX.ZPK'
def mal(t):
    global fallo; fallo = 1; print('FALLO: ' + t)
def ok(t, c, e=''): print('ok abrir: ' + t) if c else mal(t + (' ' + str(e) if e else ''))
if not os.path.exists(F): print('se salta: falta ' + F); sys.exit(0)
APP = '''<!doctype html><html lang="es"><meta charset="utf-8"><title>Mi web app</title><style>@page{margin:12mm}body{font:18px sans-serif;background:#eef}h1{color:#0f766e}.c{background:#0f766e;color:#fff;padding:14px;border-radius:10px;width:300px}</style>
<h1>Mi web app</h1><p>Abierta con Firefox en ZunzúnOS.</p><div class="c">Visitas: <b id="n"></b></div><img id="i" src="datos/punto.svg" width="80"><p><button onclick="print()" style="font-size:24px;padding:10px 30px">Imprimir factura</button>
<script src="datos/lib.js"></script><script>let n=+(localStorage.n||0)+1;localStorage.n=n;document.getElementById('n').textContent=n;onload=()=>document.title='Mi web app '+n+' '+LIB+' '+document.getElementById('i').naturalWidth;</script></html>'''
D = 'DOCS/Web apps/'
def disco(nombre, mas={}):
    img = os.path.join(out, nombre + '.img'); subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', 'build/INITRD.BIN', 'docs/LEEME.TXT', img, '--disk-bytes', str(700 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, 700 << 20)
    imgfs.put(img, {'PROGRAMAS/FIREFOX.ZPK': open(F, 'rb').read(), 'ZUNZUN/POLEN/.x': '', D + 'Mi app ñ 1.html': APP, D + 'datos/punto.svg': '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40"><circle cx="20" cy="20" r="16" fill="orange"/></svg>', D + 'datos/lib.js': 'const LIB="LIB";',
        D + 'Segunda.html': '<!doctype html><meta charset=utf-8><title>Segunda</title><body style="background:#fde68a"><h1>Segunda app</h1>', D + 'factura.pdf': open('tools/pruebas/pdf/factura.pdf', 'rb').read(), 'MISAPPS/otra.html': '<!doctype html><title>Otra</title><h1>Otra</h1>', 'PROGRAMAS/Instalada.html': '<!doctype html><title>App instalada</title><script>1</script>', 'ZUNZUN/SECRETO.HTML': '<!doctype html><title>Secreto a la vista</title>', **mas}); return img
def otro():   # otro disco con una web app de varios archivos
    d = os.path.join(out, 'otro.img'); subprocess.run(['rm', '-f', d]); subprocess.run(['truncate', '-s', '256m', d], check=True); dev = subprocess.check_output(['hdiutil', 'attach', '-nomount', '-imagekey', 'diskimage-class=CRawDiskImage', d]).decode().split()[0]
    try: subprocess.run(['diskutil', 'partitionDisk', dev, '1', 'MBR', 'MS-DOS', 'OTROZZ', '100%'], check=True, stdout=subprocess.DEVNULL)
    finally: subprocess.run(['hdiutil', 'detach', '-quiet', dev])
    imgfs.put(d, {'Mis webs/Juego/index.html': '<!doctype html><meta charset=utf-8><title>sin js</title><body style="background:#bbf7d0"><script src="j.js"></script>', 'Mis webs/Juego/j.js': 'document.title="Juego con JS"'}); return d
def pixel(f, x, y):
    b = open(f, 'rb').read(); w, h, bd, ct = struct.unpack('>IIBB', b[16:26]); n = {2: 3, 6: 4}[ct]; i = 8; z = b''
    while i < len(b): l, t = struct.unpack('>I4s', b[i:i + 8]); z += b[i + 8:i + 8 + l] if t == b'IDAT' else b''; i += 12 + l
    d = zlib.decompress(z); ls = w * n; pr = bytearray(ls)
    for r in range(y + 1):
        o = r * (ls + 1); ft = d[o]; c = bytearray(d[o + 1:o + 1 + ls])
        for k in range(ls):
            a = c[k - n] if k >= n else 0; u = pr[k]; e = pr[k - n] if k >= n else 0
            if ft == 1: c[k] = (c[k] + a) & 255
            elif ft == 2: c[k] = (c[k] + u) & 255
            elif ft == 3: c[k] = (c[k] + (a + u) // 2) & 255
            elif ft == 4: p = a + u - e; pa, pb, pc = abs(p - a), abs(p - u), abs(p - e); c[k] = (c[k] + (a if pa <= pb and pa <= pc else u if pb <= pc else e)) & 255
        pr = c
    return tuple(pr[x * n:x * n + 3])
def vm(nombre, img, pasos, timeout='400', qemu=''):
    d = os.path.join(out, nombre); r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--img', img, '--out', d, '--mem', '3072', '--timeout', timeout, '--port', os.environ.get('PUERTO', '4672')] + (['--qemu=' + qemu] if qemu else []) + pasos, capture_output=True, text=True); open(os.path.join(d, 'vm.txt'), 'w').write(r.stdout + r.stderr)
    return r.returncode, open(os.path.join(d, 'serial-bios.log'), errors='replace').read()
FAM = [['rescate', 'files', 'discos', 'papelera', 'restaurar', 'instalar', 'forense', 'clonar'], ['escritor', 'hoja', 'diapos', 'agenda', 'editor', 'calc', 'pdf', 'contactos', 'libre'], ['browser', 'apps', 'correo', 'lumen', 'redlocal', 'navjs', 'jsconsola', 'nube', 'remoto', 'conversor', 'flamboyan', 'polen'], ['viewer', 'player', 'grabadora', 'paint', 'pantalla', 'video', 'radio', 'camara'], ['snake', 'mines', 'blocks', 'enjambre', 'escaque'], ['mates', 'ingles', 'lengua', 'geografia', 'informatica', 'didacticos'], ['config', 'impresoras', 'term', 'sysmon', 'acerca', 'alquimia', 'nectar', 'gps', 'llavero', 'renueva']]   # Firefox ya esta instalado, y por eso sale tambien Actualizar Firefox
def M(b):
    f = [i for i, l in enumerate(FAM) if b in l][0]; L = FAM[f]; i = L.index(b); MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; h = len(L) * 28
    y0 = max(2, MH - 6 - h) if MH - 6 - h < 42 else min(42 + f * 28, MH - 6 - h); fy = MY + 42 + 28 * f + 14; ay = MY + y0 + 28 * i + 14
    return ['click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}']
INI = ['wait:escritorio listo', 'wait:vfs: /sys', 'sleep:1']; TERM = M('term') + ['sleep:1.5', 'click:400,300', 'sleep:0.3']
T, A, X = 'click:200,782', 'click:365,782', 'click:530,782'   # botones de la barra: terminal, archivos y Firefox
if __name__ == '__main__':
    if len(sys.argv) > 2: rc, log = vm('r1', disco('abrir'), INI + TERM + sys.argv[2:], qemu=os.environ.get('QEMUX', '')); print(rc); sys.exit()   # a mano: los pasos en los argumentos
    AH = f'-device ich9-ahci,id=ah -drive if=none,id=o1,format=raw,file={otro()} -device ide-hd,drive=o1,bus=ah.0'; img = disco('abrir')
    rc, log = vm('r1', img, INI + TERM + ['type:files /sys/DOCS/Web apps\n', 'sleep:2', 'rclick:380,242', 'sleep:0.8', 'click:430,282', 'sleep:0.8', 'shot:menu', 'click:470,282', 'wait:guardia pregunta: zpk.firefox', 'wait:primera ventana', 'sleep:3', 'click:590,470', 'wait:js: abierta', 'sleep:6', 'shot:app1',
        'click:140,422', 'sleep:45', 'shot:imprimir', 'click:1090,702', 'wait:polen: imprimir /rd/tmp/polen/Mi web app', 'wait:dialogo imprimir abierto', 'sleep:3', 'shot:dialogo', 'click:955,625', 'sleep:1', 'key:ret', 'wait:firefox imprimir terminado', 'sleep:1',
        A, 'sleep:2', 'dclick:380,264', 'wait:js: abierta Segunda', 'sleep:3', 'shot:app2', T, 'sleep:3', 'type:polen /ahci0p1/Mis webs/Juego/index.html\n', 'wait:js: abierta Juego', T, 'sleep:3', 'type:polen /sys/MISAPPS/otra.html\n', 'wait:js: abierta Otra',
        T, 'sleep:3', 'type:polen /sys/ZUNZUN/SECRETO.HTML\n', 'sleep:12', T, 'sleep:3', 'type:polen /sys/DOCS/Web apps/factura.pdf\n', 'wait:js: abierta factura', 'sleep:15', 'click:400,400', 'sleep:1', 'key:ctrl-p', 'wait:polen: imprimir /rd/tmp/polen/factura', 'waitcount:dialogo imprimir abierto|2', 'sleep:2', 'shot:pdf', 'key:esc', 'sleep:2', 'shot:trasesc',
        'click:1267,14', 'sleep:6', 'shot:cerrar', 'sleep:6'], timeout='240', qemu=AH)
    S = lambda n: os.path.join(out, 'r1', n + '.png')
    def hay(*t): return all(x in log for x in t)
    ok('Archivos, boton derecho, Abrir con Firefox', hay('abrir con polen: /sys/DOCS/Web apps/Mi app ñ 1.html')); ok('la web app funciona con sus archivos (script, imagen y localStorage)', hay('js: abierta Mi web app 1 LIB 40'))
    ok('se ve en pantalla', os.path.exists(S('app1')) and pixel(S('app1'), 600, 600) == (0xEE, 0xEE, 0xFF))
    ok('imprimir desde la web app: dialogo propio y PDF guardado', re.search(r'pdf guardado /sys/DOCS/Mi web app[^\n]*\((\d+) bytes\): 0', log)); ok('la vista previa no sale en blanco', os.path.exists(S('dialogo')) and pixel(S('dialogo'), 330, 236) == (0x0F, 0x76, 0x6E), os.path.exists(S('dialogo')) and pixel(S('dialogo'), 330, 236))
    ok('otro archivo con Firefox abierto: pestana nueva', hay('js: abierta Segunda') and pixel(S('app2'), 600, 600) == (0xFD, 0xE6, 0x8A)); ok('web app de otro disco, con su JavaScript', hay('js: abierta Juego con JS')); ok('web app de otra carpeta de la memoria', hay('js: abierta Otra'))
    ok('la carpeta ZUNZUN (contrasenas) no se puede abrir', not hay('Secreto a la vista')); ok('imprimir un PDF abierto en Firefox', hay('polen: imprimir /rd/tmp/polen/factura', 'pdf abierto /rd/tmp/polen/factura'))
    if rc: mal('vm=%d' % rc); print(log[-1500:])
    ap = M('apps')
    rc, log = vm('r2', img, INI + TERM + ['type:polen /sys/DOCS/Web apps/Mi app ñ 1.html\n', 'wait:js: abierta', 'sleep:3', 'click:200,782', 'sleep:3', 'type:apps\n', 'wait:apps: abierto', 'sleep:1', 'shot:apps', r'clicklog2:apps: abierto, \d+ instaladas, en (\d+),(\d+)|=250,87', 'wait:corola: Instalada abierta', 'sleep:2', 'shot:fin'], timeout='240')
    ok('los datos de la web app siguen tras apagar', hay('js: abierta Mi web app 2')); ok('Apps web abre los HTML sueltos sin navegador', hay("corola: Instalada abierta") and not hay('js: abierta App instalada'))
    if rc: mal('vm=%d' % rc); print(log[-1500:])
    for x in ('PANICO', 'fallo de pagina', 'excepcion'): x in log and mal(x)
if __name__ == '__main__': sys.exit(fallo)
