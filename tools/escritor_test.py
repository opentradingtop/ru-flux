#!/usr/bin/env python3
"""Prueba el Escritor (rust/escritor por user/apps/escritor.c) en QEMU: un documento con un titulo centrado, negrita y
cursiva, una lista, una tabla, un campo para rellenar, una imagen y el numero de pagina en el pie; se guarda en DOCX, se
exporta a PDF, se guarda como ODT, se busca y cambia una palabra y se guarda otra vez. El Mac comprueba lo guardado:
textutil (lo mismo que TextEdit) lee el DOCX y el ODT, y PDFKit (lo mismo que Vista Previa) lee el PDF con su campo.
Uso: escritor_test.py CARPETA [ver]   ("ver": solo abre el Escritor y hace una captura)"""
import os, shutil, subprocess, sys, zipfile, zlib, struct, io
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out = sys.argv[1]; solo_ver = len(sys.argv) > 2 and sys.argv[2] == 'ver'
os.makedirs(out, exist_ok=True)

def png(w, h):
    """Una imagen de prueba: un degradado con una franja."""
    filas = b''.join(b'\0' + b''.join(bytes((x * 255 // w, y * 255 // h, 160 if 30 < y < 50 else 60)) for x in range(w)) for y in range(h))
    def trozo(t, d): return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + trozo(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + trozo(b'IDAT', zlib.compress(filas)) + trozo(b'IEND', b'')

img = os.path.join(out, 'stick.img'); shutil.copy('build/zunzun.img', img)
imgfs.put(img, {'DOCS/foto.png': png(160, 90)})

# el terminal, desde el menu (igual que tools/firmar_test.py)
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2
def fam_y(f): return MY + 42 + 28 * f + 14
def app_y(f, i, n): r = MH - 6 - n * 28; y0 = max(2, r) if r < 42 else min(42 + f * 28, r); return MY + y0 + 28 * i + 14
def menu_inicio(f, i, n): return ['click:50,782', 'sleep:0.6', f'move:100,{fam_y(f)}', 'sleep:0.5', f'move:350,{app_y(f, i, n)}', 'sleep:0.3', f'click:350,{app_y(f, i, n)}', 'sleep:2']
s = ['wait:escritorio listo', 'wait:vfs: /sys', 'sleep:1'] + menu_inicio(6, 2, 9) + ['click:400,300', 'type:escritor\\n', 'wait:escritor listo', 'sleep:2', 'shot:vacio']

# lo que se pulsa, desde la esquina de la ventana (la anota el Escritor: "escritor listo X,Y"); igual que en escritor.c
ORIGEN = r'escritor listo (\d+),(\d+)'
def pulsa(x, y): return [f'clicklog:{ORIGEN}|={x},{y}', 'sleep:0.6']
MENUS = ['Archivo', 'Editar', 'Insertar', 'Formato', 'Tabla', 'Ver', 'Ayuda']; MX = [6]
for m in MENUS: MX.append(MX[-1] + len(m) * 8 + 20)
def menu(i, k): return pulsa(MX[i] + 14, 15) + pulsa(MX[i] + 40, 30 + 2 + 26 * k + 13)
BW = [136, 84, 52, 30, 30, 30, 34, 34, 34, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30]; HUECO = [0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 1]; BX = []; x = 8
for b in range(len(BW)):
    x += 8 if HUECO[b] else 0; BX.append(x); x += BW[b] + 3
def boton(b): return pulsa(BX[b] + BW[b] // 2, 30 + 5 + 14)
B_VIN = 13
# la tabla de 2 x 3 en la cuadricula, que sale donde el menu Insertar
TABLA = pulsa(MX[2] + 6 + 2 * 22 + 9, 30 + 6 + 22 + 9)
if not solo_ver:
    s += ['key:ctrl-1', 'type:Informe de prueba', 'key:ctrl-e', 'key:ret',
          'type:Texto normal con ', 'key:ctrl-b', 'type:negrita', 'key:ctrl-b', 'type: y ', 'key:ctrl-i', 'type:cursiva', 'key:ctrl-i', 'type:.', 'key:ret']
    s += boton(B_VIN) + ['type:uno\\ndos\\n'] + boton(B_VIN)
    s += menu(2, 0) + ['sleep:0.5'] + TABLA + ['type:Uno', 'key:tab', 'type:Dos', 'key:tab', 'type:Tres', 'key:tab', 'type:Cuatro', 'key:ctrl-end', 'type:Nombre: ']
    s += menu(2, 9) + ['sleep:1', 'key:ret', 'wait:escritor campo Nombre: 0', 'key:ret']
    s += menu(2, 1) + ['wait:selector abierto', 'sleep:1', 'type:foto.png\\n', 'wait:escritor imagen /sys/DOCS/foto.png: 0', 'sleep:1']
    s += menu(3, 8) + menu(2, 4) + ['key:esc', 'sleep:1', 'shot:documento']
    D = '/sys/DOCS/ESCRITOR/Informe de prueba'
    s += ['key:ctrl-s', 'waitcount:selector abierto|2', 'sleep:1', 'shot:guardar', 'key:ret', f'wait:escritor guardo {D}.docx: 0', 'sleep:1']
    s += menu(0, 4) + ['waitcount:selector abierto|3', 'sleep:1', 'key:ret', f'wait:escritor guardo {D}.pdf: 0', 'sleep:1']
    s += ['key:ctrl-shift-s', 'sleep:1'] + pulsa(8 + 40, 30 + 2 + 26 + 13) + ['waitcount:selector abierto|4', 'sleep:1', 'key:ret', f'wait:escritor guardo {D}.odt: 0', 'sleep:1']
    s += ['key:ctrl-h', 'wait:escritor buscar', 'sleep:1', 'type:prueba', 'key:tab', 'type:ensayo', 'shot:buscar',
          'clicklog:escritor buscar (\\d+),(\\d+)|=362,144', 'wait:escritor cambio prueba: 1', 'sleep:1', 'key:esc', 'sleep:1',
          'key:ctrl-s', f'waitcount:escritor guardo {D}.odt: 0|2', 'sleep:1', 'shot:final']
r = subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--out', out, '--timeout', '240', '--port', '4698',
                     '--qemu', f'-device usb-ehci,id=e -device usb-kbd,bus=e.0 -device usb-tablet,bus=e.0 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0'] + s)
if solo_ver: sys.exit(r)

mal = 0
def ok(t, c):
    global mal
    print(('ok   ' if c else 'FALLO: ') + t); mal |= not c
def lee(n):
    b = imgfs.get(img, 'DOCS/ESCRITOR/' + n) or b''; open(os.path.join(out, n), 'wb').write(b); return b
docx, pdf, odt = lee('Informe de prueba.docx'), lee('Informe de prueba.pdf'), lee('Informe de prueba.odt')
ok('se guarda el DOCX, el PDF y el ODT', docx[:2] == b'PK' and pdf[:5] == b'%PDF-' and odt[:2] == b'PK')
if docx[:2] == b'PK':
    z = zipfile.ZipFile(io.BytesIO(docx)); x = z.read('word/document.xml').decode()
    ok('DOCX: titulo, negrita, cursiva, lista, tabla, campo e imagen', all(t in x for t in ['Informe de prueba', '<w:b/>', '<w:i/>', '<w:numPr>', '<w:tbl>', 'Cuatro', 'ruflux|', '<w:drawing>']))
    ok('DOCX: la imagen dentro y el numero de pagina en el pie', any(n.startswith('word/media/') for n in z.namelist()) and any('PAGE' in z.read(n).decode() for n in z.namelist() if n.startswith('word/footer')))
if odt[:2] == b'PK':
    z = zipfile.ZipFile(io.BytesIO(odt)); x = z.read('content.xml').decode()
    ok('ODT: con lo cambiado (ensayo), la tabla y la imagen', 'Informe de ensayo' in x and 'Informe de prueba' not in x and '<table:table ' in x and '<draw:frame' in x)
if shutil.which('textutil'):
    for n, t in [('Informe de prueba.docx', 'Informe de prueba'), ('Informe de prueba.odt', 'Informe de ensayo')]:
        r2 = subprocess.run(['textutil', '-convert', 'txt', '-stdout', os.path.join(out, n)], capture_output=True, text=True).stdout
        ok(f'TextEdit lee {n.split(".")[-1].upper()}: {t}, negrita, Cuatro', all(k in r2 for k in [t, 'negrita', 'Cuatro']))
if shutil.which('xcrun') and pdf[:5] == b'%PDF-':
    m = subprocess.run(['xcrun', 'swift', 'tools/pruebas/pdf/mira.swift', 'texto', os.path.join(out, 'Informe de prueba.pdf')], capture_output=True, text=True).stdout
    open(os.path.join(out, 'mira.txt'), 'w').write(m)
    ok('Vista Previa lee el PDF: el texto, la tabla, el numero de pagina y el campo', all(k in m for k in ['Informe de prueba', 'negrita', 'Cuatro', 'campo Nombre']) and 'titulo 1 Informe de prueba' in m)
sys.exit(1 if mal or r else 0)
