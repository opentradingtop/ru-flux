#!/usr/bin/env python3
"""LibreOffice en QEMU. Uso: libre_test.py CARPETA [parte...]   (por defecto, todas; tres maquinas a la vez)
usa        una carta de Word: escribir, guardarla como Word, mandarla a la impresora del sistema, cerrar, y volver a abrirla en menos tiempo
fuera      un documento de otra carpeta se guarda en su sitio, y no quedan restos
base       Base crea una base de datos y una tabla (con Java), y quedan guardadas
ayuda      los enlaces y la ayuda se abren en Firefox, con los dos en marcha
apaga      apagar con un documento sin guardar: pregunta, lo guarda y se apaga     noapaga  con dos, y decir que no se apague
aleman     el programa y el corrector, en aleman                                   poca     con 1 GB de memoria avisa y no se abre
quita      desinstalarlo desde Configuracion
instala    instalarlo entero desde cero, contra un Alpine de este equipo, con una descarga cortada, otra estropeada y dejandolo a medias
actualiza  hay un componente nuevo: se descarga solo ese, se rehace el paquete, se abre y los ajustes siguen      archivo  instalarlo de un archivo
Necesita build/polen/alpine (tools/polen/libreoffice/repo.sh); «ayuda», ademas, build/polen/FIREFOX.ZPK. Con PUERTO=5100 delante usa otros puertos."""
import concurrent.futures, hashlib, io, os, re, shutil, struct, subprocess, sys, tarfile, threading, zipfile, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); out = os.path.abspath(sys.argv[1]); import banco as B, imgfs; from banco import bien; from fake_alpine import Alpine, Clave
ZPK, FF, REPO, SU = 'build/polen/LIBREOFFICE.ZPK', 'build/polen/FIREFOX.ZPK', 'build/polen/alpine', 'build/polen/semilla/sueltos'; PUERTO = int(os.environ.get('PUERTO', '5100')); PY = [sys.executable, '-I']; TURNO = threading.Lock(); os.makedirs(out, exist_ok=True)
if not os.path.exists(REPO + '/todo'): print('sin build/polen/alpine (tools/polen/libreoffice/repo.sh): no se prueba'); sys.exit(0)
INDICES = [f'{REPO}/{r}/APKINDEX.tar.gz' for r in ('community', 'main')]; SUELTOS = [l[7:].split(' ') for l in open('user/res/libreoffice.txt').read().split('\n') if l.startswith('suelto=')]
def hace():   # el paquete, hecho aqui con lo mismo que lo hace el equipo
    if os.path.exists(ZPK) and all(os.path.getmtime(x) < os.path.getmtime(ZPK) for x in INDICES + ['user/res/libreoffice.zpk', 'rust/paquete/rehace.rs', 'rust/paquete/indice.rs']): return
    subprocess.run(['tools/pruebas/paquete/hace.sh', out + '/h'], check=True); open(out + '/sueltos.txt', 'w').write(''.join(f'{os.path.abspath(SU)}/{os.path.basename(s[3])} {s[3]}\n' for s in SUELTOS if s[4] in ('-', 'es', 'de')))
    subprocess.run([out + '/h/paquete', 'hace', 'user/res/libreoffice.zpk', ZPK, REPO + '/todo', out + '/sueltos.txt'] + INDICES, check=True)
def p(t): return f'<w:p><w:r><w:t xml:space="preserve">{t}</w:t></w:r></w:p>'
def zipde(v):
    b = io.BytesIO(); z = zipfile.ZipFile(b, 'w', zipfile.ZIP_DEFLATED); [z.writestr(n, t) for n, t in v.items()]; z.close(); return b.getvalue()
X = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'; TI = 'http://schemas.openxmlformats.org/package/2006/content-types'; RE = 'http://schemas.openxmlformats.org/package/2006/relationships'; OD = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships'
def rel(t, d): return f'{X}<Relationships xmlns="{RE}"><Relationship Id="r1" Type="{OD}/{t}" Target="{d}"/></Relationships>'
def tipos(*v): return f'{X}<Types xmlns="{TI}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>' + ''.join(f'<Override PartName="/{a}" ContentType="application/vnd.openxmlformats-officedocument.{b}+xml"/>' for a, b in v) + '</Types>'
DOCX = zipde({'[Content_Types].xml': tipos(('word/document.xml', 'wordprocessingml.document.main')), '_rels/.rels': rel('officeDocument', 'word/document.xml'),
    'word/document.xml': f'{X}<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>' + p('Carta de prueba, con canción, pingüino y ñandú.') + p('Segunda línea.') + '</w:body></w:document>'})
XLSX = zipde({'[Content_Types].xml': tipos(('xl/workbook.xml', 'spreadsheetml.sheet.main'), ('xl/worksheets/sheet1.xml', 'spreadsheetml.worksheet')), '_rels/.rels': rel('officeDocument', 'xl/workbook.xml'), 'xl/_rels/workbook.xml.rels': rel('worksheet', 'worksheets/sheet1.xml'),
    'xl/workbook.xml': f'{X}<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{OD}"><sheets><sheet name="Cuentas" sheetId="1" r:id="r1"/></sheets></workbook>',
    'xl/worksheets/sheet1.xml': f'{X}<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>100</v></c><c r="B1"><f>A1*1.21</f></c></row></sheetData></worksheet>'})
ODS = zipde({'mimetype': 'application/vnd.oasis.opendocument.spreadsheet', 'META-INF/manifest.xml': f'<?xml version="1.0" encoding="UTF-8"?><m:manifest xmlns:m="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"><m:file-entry m:full-path="/" m:media-type="application/vnd.oasis.opendocument.spreadsheet"/><m:file-entry m:full-path="content.xml" m:media-type="text/xml"/></m:manifest>',
    'content.xml': '<?xml version="1.0" encoding="UTF-8"?><o:document-content xmlns:o="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:t="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:x="urn:oasis:names:tc:opendocument:xmlns:text:1.0" o:version="1.2"><o:body><o:spreadsheet><t:table t:name="Uno"><t:table-row><t:table-cell o:value-type="float" o:value="7"><x:p>7</x:p></t:table-cell></t:table-row></t:table></o:spreadsheet></o:body></o:document-content>'})
DOC = {'Cartas/lista.ods': ODS, 'DOCS/carta.docx': DOCX, 'Cartas/fuera.docx': DOCX, 'DOCS/cuentas.xlsx': XLSX, 'ZUNZUN/PERMISOS-RED.TXT': b'zpk.firefox=1\nzpk.libreoffice=1\n'}
def term(lo=1, ff=0):
  with TURNO: L = B.FAM[-1]; L[:] = [x for x in L if x not in ('librea', 'renueva')] + ['librea'] * lo + ['renueva'] * ff; return B.INI + B.M('term') + ['sleep:1.5', 'click:400,300', 'sleep:0.3']
def disco(n, lo=1, ff=0, aj='', mb=1100, mas={}):
    with TURNO: return B.disco(out, n, {**DOC, **({'PROGRAMAS/LIBREOFFICE.ZPK': open(ZPK, 'rb').read()} if lo else {}), **({'PROGRAMAS/FIREFOX.ZPK': open(FF, 'rb').read()} if ff else {}), **mas}, aj, mb + 300 * ff)
def vm(n, img, pasos, i, mem='2048', t='90'): return B.vm(out, n, img, pasos, PUERTO + 2 * i, mem, t)
def lee(img, r):
    with TURNO: return imgfs.get(img, r)
def lista(img, r):
    with TURNO: return sorted(x for x in imgfs.ls(img, r) or [] if not x.startswith('._'))
def word(img, r): b = lee(img, r); return zipfile.ZipFile(io.BytesIO(b)).read('word/document.xml').decode() if b else ''
ABRE = ['wait:primera ventana||!PANICO', 'sleep:10']; WORD = 'click:797,473'   # «Usar formato Documento de Word» en la pregunta de LibreOffice
def ms(t): return [int(x) for x in re.findall(r'primera ventana a los (\d+) ms', t)]

def usa(i):
    img = disco('usa'); t = vm('usa', img, term() + ['type:libre /sys/DOCS/carta.docx\n'] + ABRE + ['key:ctrl-end', 'sleep:0.5', 'type: Hecho en casa.', 'key:ctrl-g', 'sleep:3', WORD, 'sleep:3', 'shot:guardado', 'key:ctrl-p', 'sleep:5', 'key:ret', 'wait:dialogo imprimir abierto', 'sleep:1', 'shot:imprimir', 'key:esc', 'sleep:1', 'key:esc', 'sleep:1', 'click:640,500',
        'key:ctrl-q', 'wait:polen: fin', 'sleep:1', 'type:libre /sys/DOCS/carta.docx\n', 'waitcount:primera ventana|2', 'sleep:6', 'shot:otra-vez'], i)
    v = ms(t); bien('Hecho en casa.' in word(img, 'DOCS/carta.docx'), 'usa: lo escrito queda en el archivo de Word'); bien('.pdf: 1 pagina' in t, 'usa: lo que se imprime llega al dialogo del sistema'); bien('datos guardados' in t and 'LIBREOFFICE.DAT' in lista(img, 'ZUNZUN/POLEN'), 'usa: los ajustes se guardan al cerrar')
    bien(len(v) == 2 and v[1] < v[0], f'usa: se abre en {v} ms, y la segunda vez antes')
def fuera(i):
    img = disco('fuera'); t = vm('fuera', img, term() + ['type:libre /sys/Cartas/fuera.docx\n'] + ABRE + ['key:ctrl-end', 'sleep:0.5', 'type: En su sitio.', 'key:ctrl-g', 'sleep:3', WORD, 'sleep:3', 'key:ctrl-q', 'wait:polen: fin', 'sleep:2', 'type:abrir /sys/Cartas/lista.ods\n', 'waitcount:primera ventana|2', 'sleep:7', 'shot:hoja', 'key:ctrl-q', 'waitcount:polen: fin|2', 'sleep:1'], i)
    bien('En su sitio.' in word(img, 'Cartas/fuera.docx') and lista(img, 'Cartas') == ['fuera.docx', 'lista.ods'], f'fuera: se guarda en su carpeta y no deja restos: {lista(img, "Cartas")}'); bien(word(img, 'DOCS/carta.docx') == word_de(DOCX), 'fuera: los demas documentos, como estaban'); bien('soffice.bin --nologo "file:///zunzun/sys/Cartas/lista.ods' in t, 'fuera: «abrir» usa LibreOffice con lo que solo entiende el')
def word_de(b): return zipfile.ZipFile(io.BytesIO(b)).read('word/document.xml').decode()
def base(i):
    img = disco('base'); t = vm('base', img, term() + ['type:libre\n'] + ABRE + ['click:141,515', 'sleep:6', 'click:927,634', 'sleep:5', 'type:prueba', 'sleep:1', 'key:ret', 'sleep:12', 'click:270,38', 'sleep:2', 'click:272,138', 'sleep:3', 'type:CREATE TABLE "gente" ("id" INTEGER PRIMARY KEY, "nombre" VARCHAR(40))', 'sleep:1', 'click:705,262', 'sleep:2', 'shot:sql', 'click:795,682', 'sleep:1', 'key:ctrl-g', 'sleep:3', 'key:ctrl-q', 'wait:polen: fin', 'sleep:1'], i, t='110')
    b = lee(img, 'DOCS/prueba.odb'); s = zipfile.ZipFile(io.BytesIO(b)) if b else None; bien(bool(s) and 'database/script' in s.namelist() and b'TABLE "gente"' in s.read('database/script') and not s.testzip(), 'base: la base de datos y su tabla quedan en DOCS')
def ayuda(i):
    if not os.path.exists(FF): return print('sin FIREFOX.ZPK: «ayuda» no se prueba')
    img = disco('ayuda', ff=1); t = vm('ayuda', img, term(1, 1) + ['type:libre /sys/DOCS/carta.docx\n'] + ABRE + ['key:f1', 'sleep:6', 'shot:ayuda', 'click:502,493', 'wait:polen: enlace', 'waitcount:primera ventana|2', 'sleep:3', 'shot:los-dos'], i, '3072')
    bien('enlace https://help.libreoffice.org/' in t and 'firefox-esr' in t, 'ayuda: la ayuda en linea se abre en Firefox')
def apaga(i):
    img = disco('apaga'); t = vm('apaga', img, term() + ['type:libre /sys/DOCS/carta.docx\n'] + ABRE + ['type:Al apagar. ', 'click:195,781', 'sleep:1', 'type:apagar\n', 'sleep:5', 'shot:pregunta', 'click:800,437', 'sleep:3', 'shot:formato', WORD, 'exit:40'], i)
    bien('Al apagar. ' in word(img, 'DOCS/carta.docx') and 'apagado: cerrando LibreOffice' in t, 'apaga: se guarda lo que faltaba y se apaga'); bien(not [x for x in lista(img, 'DOCS') if 'lock' in x], 'apaga: sin restos')
def noapaga(i):
    img = disco('noapaga'); t = vm('noapaga', img, term() + ['type:libre /sys/DOCS/carta.docx\n'] + ABRE + ['type:Al apagar. ', 'click:195,781', 'sleep:1', 'type:libre /sys/DOCS/cuentas.xlsx\n', 'wait:polen: abrir', 'sleep:9', 'type:77\n', 'sleep:1', 'shot:dos', 'click:195,781', 'sleep:1', 'type:apagar\n', 'sleep:4', 'click:472,132', 'wait:no se apaga', 'sleep:2', 'shot:sigue'], i)
    bien('ya estaba abierto' in t and 'polen: fin' not in t.split('no se apaga')[-1], 'noapaga: el segundo documento va al LibreOffice abierto, y al decir que no, todo sigue')
def aleman(i):
    img = disco('aleman', aj='idioma=2\n'); t = vm('aleman', img, term() + ['type:libre\n'] + ABRE + ['click:141,295', 'sleep:7', 'type:Das ist ein Hausz und ein Haus.', 'sleep:3', 'shot:aleman'], i)
    w, h, n, F = B.png(f'{out}/r-aleman/aleman.png', 320); rojo = [sum(1 for x in range(250, 700) if f[x * n] > 180 and f[x * n + 1] < 110 and f[x * n + 2] < 110) for f in F[240:270]]; bien(5 < sum(rojo) < 120, f'aleman: el corrector subraya solo la palabra mal escrita ({sum(rojo)} puntos rojos)')
def poca(i):
    img = disco('poca'); t = vm('poca', img, term() + ['type:libre\n', 'sleep:4', 'shot:poca'], i, '1024'); bien('soffice' not in t, 'poca: con 1 GB no se abre')
def quita(i):
    img = disco('quita', mas={'ZUNZUN/POLEN/LIBREOFFICE.DAT': b'x' * 90}); t = vm('quita', img, term() + ['type:config programas\n', 'sleep:2', 'click:726,188', 'sleep:2', 'shot:pregunta', 'key:ret', 'sleep:2', 'key:ret', 'wait:] desinstalado', 'sleep:1', 'shot:quitado'], i, '1024')
    bien(not lista(img, 'PROGRAMAS') and not lista(img, 'ZUNZUN/POLEN'), f'quita: no queda nada: {lista(img, "PROGRAMAS")} {lista(img, "ZUNZUN/POLEN")}'); bien(len(lista(img, 'DOCS')) >= 2, 'quita: los documentos siguen')

class Carpeta(dict):   # los .apk de verdad se leen del disco cuando se piden
    def get(s, r, d=None):
        if r in s: return s[r]
        f = f'{SU}/{os.path.basename(r)}' if r.startswith('/su/') else f'{REPO}/todo/{os.path.basename(r)}'; return open(f, 'rb').read() if os.path.isfile(f) else d
def apk(f):   # lo que lleva un .apk: el tercer gzip
    b = open(f, 'rb').read(); v = []
    while b: o = zlib.decompressobj(31); v.append(o.decompress(b)); b = o.unused_data
    t = tarfile.open(fileobj=io.BytesIO(v[-1])); return [(m.name + '/' * m.isdir(), None if m.isdir() else m.linkname if m.issym() else t.extractfile(m).read()) for m in t if m.isdir() or m.issym() or m.isfile()]
def alpine(nuevo=None):
    al = Alpine(CL); al.archivos = Carpeta()
    for r, f in zip(('community', 'main'), INDICES):
        for g in tarfile.open(f).extractfile('APKINDEX').read().decode().strip().split('\n\n'):
            d = dict(l.split(':', 1) for l in g.split('\n'))
            if nuevo and d['P'] == nuevo: al.pon(r, nuevo, d['V'].rsplit('-r', 1)[0] + '-r99', apk(f'{REPO}/todo/{nuevo}-{d["V"]}.apk'), d.get('D', ''), d.get('p', ''))
            else: al.fichas[r].append(g + '\n')
    al.indices(); return al
def inicio(n, al, pu):   # el sistema, con las direcciones y la clave de mentira
    d = f'{out}/s-{n}'; shutil.rmtree(d, ignore_errors=True); shutil.copytree('user/res', d); open(d + '/alpine.txt', 'w').write(al.sitios(pu)); al.sirve(pu); t = re.sub(r'espejo=.*', f'espejo=http://10.0.2.2:{pu}', open(d + '/libreoffice.txt').read())
    open(d + '/libreoffice.txt', 'w').write(re.sub(r'suelto=\S+( \S+ \S+ )(\S+)', lambda m: f'suelto=http://10.0.2.2:{pu}/su/{os.path.basename(m[2])}{m[1]}{m[2]}', t)); subprocess.run(PY + ['tools/mkinitrd.py', d + '.BIN', 'build/rd', d, 'build/inst', 'build/textos'], check=True, stdout=subprocess.DEVNULL); return d + '.BIN'
def disco_con(n, ini, lo, mb, mas={}):
    img = f'{out}/{n}.img'; subprocess.run(PY + ['tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', ini, 'docs/LEEME.TXT', img, '--disk-bytes', str(mb << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, mb << 20)
    with TURNO: imgfs.put(img, {**DOC, 'ZUNZUN/AJUSTES.TXT': b'ajustes=1\n', **({'PROGRAMAS/LIBREOFFICE.ZPK': open(ZPK, 'rb').read()} if lo else {}), **mas}); return img
def instala(i):
    al = alpine(); pu = PUERTO + 2 * i + 1; c = next(x for x in os.listdir(REPO + '/todo') if x.startswith('libreoffice-common-')); m = next(x for x in os.listdir(REPO + '/todo') if x.startswith('gtk+3.0-')); al.corta.add(c); al.rompe.add(m); img = disco_con('instala', inicio('instala', al, pu), 0, 1500)
    t = vm('instala', img, term(0) + ['type:libre\n', 'wait:librea se ofrece||!PANICO', 'sleep:1', 'shot:ofrece', 'key:ret', 'wait:librea puesta', 'sleep:6', 'shot:descarga', 'key:esc', 'sleep:2', 'shot:dejado', 'type:librea\n', 'sleep:2', 'shot:seguir', 'key:ret', 'wait:librea descargado||!librea error', 'sleep:3', 'shot:rehace', 'wait:librea preparado||!librea error', 'sleep:1', 'shot:puesto', 'key:ret', 'wait:primera ventana', 'sleep:9', 'shot:abierto'], i, t='170')
    P = [x for x in al.pedido if '.apk' in x]; s = lambda n: [x for x in P if n in x]; bien(any('bytes=' in x for x in s('/' + c)), f'instala: tras el corte sigue donde estaba {s("/" + c)}'); bien(len(s('/' + m)) == 2, f'instala: lo estropeado se vuelve a pedir {s("/" + m)}')
    sobra = [x for x in set(y.split(' ')[0] for y in P) if len([1 for y in P if y == x]) > 1 and m not in x]; bien(len(sobra) <= 1, f'instala: al seguir no se descarga otra vez lo que ya estaba {sobra}'); bien('librea preparado' in t and lista(img, 'PROGRAMAS') == ['LIBREOFFICE.ZPK'] and not lista(img, 'ZUNZUN/INSTALA'), f'instala: queda puesto y sin restos: {lista(img, "PROGRAMAS")} {lista(img, "ZUNZUN/INSTALA")}')
    b = lee(img, 'PROGRAMAS/LIBREOFFICE.ZPK'); open(out + '/puesto.zpk', 'wb').write(b or b''); r = subprocess.run([H(), 'vale', out + '/puesto.zpk'], capture_output=True, text=True); bien(r.stdout.startswith('Ok'), 'instala: el paquete esta entero ' + r.stdout.strip())
def H():
    h = out + '/h/paquete'
    with TURNO: os.path.exists(h) or subprocess.run(['tools/pruebas/paquete/hace.sh', out + '/h'], check=True)
    return h
def actualiza(i):
    n = 'libreoffice-math'; al = alpine(n); img = disco_con('actualiza', inicio('actualiza', al, PUERTO + 2 * i + 1), 1, 1700); t = vm('actualiza', img, term() + ['type:libre /sys/DOCS/carta.docx\n'] + ABRE + ['key:ctrl-q', 'wait:polen: fin', 'sleep:2', 'type:librea\n', 'wait:librea puesta', 'sleep:1', 'shot:hay', 'key:ret', 'wait:librea preparado||!librea error', 'sleep:1', 'shot:preparado', 'key:ret', 'waitcount:primera ventana|2', 'sleep:9', 'shot:abierto'], i, t='170')
    P = [x for x in al.pedido if '.apk' in x or '/su/' in x]; bien(len(P) == 1 and n in P[0], f'actualiza: solo se descarga lo que cambia {P}'); bien('version nueva puesta: 0' in t and 'LIBREOFFICE.DAT: ' in t, 'actualiza: se abre la nueva, con los ajustes de antes')
    bien(sorted(x for x in lista(img, 'PROGRAMAS')) == ['LIBREOFFICE.ANT', 'LIBREOFFICE.ZPK'], f'actualiza: la de antes se guarda por si acaso {lista(img, "PROGRAMAS")}')
def archivo(i):
    img = disco('archivo', 0, mas={'DOCS/LIBREOFFICE.ZPK': open(ZPK, 'rb').read()}, mb=1700); t = vm('archivo', img, term(0) + ['type:abrir /sys/DOCS/LIBREOFFICE.ZPK\n', 'sleep:3', 'shot:pregunta', 'key:ret'] + ABRE + ['shot:abierto'], i); bien(lista(img, 'PROGRAMAS') == ['LIBREOFFICE.ZPK'], 'archivo: queda en PROGRAMAS')

T = dict(instala=instala, actualiza=actualiza, usa=usa, base=base, ayuda=ayuda, apaga=apaga, noapaga=noapaga, fuera=fuera, archivo=archivo, aleman=aleman, quita=quita, poca=poca); QUE = sys.argv[2:] or list(T); hace(); CL = Clave(out, 'prueba.rsa.pub')
def una(q):
    try: T[q](list(T).index(q))
    except Exception as e: bien(False, f'{q}: {type(e).__name__} {e}')
with concurrent.futures.ThreadPoolExecutor(3) as ex: list(ex.map(una, QUE))
B.fin('libre')
