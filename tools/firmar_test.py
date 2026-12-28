#!/usr/bin/env python3
"""Prueba rellenar y firmar PDF en el Lector PDF (rust/lector con rust/pdf): un cuestionario con campos de texto, una casilla,
un desplegable y un campo de firma. Se rellena con el teclado y el raton, se dibuja una firma con el raton (el panel tactil
en modo dedo solo esta en el X220 de verdad), se escribe texto y una marca encima y se guarda con otro nombre (Guardar como).
Despues se abre lo guardado, se quita la firma, se firma otra vez y se guarda. El Mac (PDFKit, lo mismo que Vista Previa)
comprueba que lee lo puesto, con una sola firma, que el original sigue intacto al principio del archivo y que el cuestionario
sin rellenar no ha cambiado.
Uso: firmar_test.py CARPETA [ver]   ("ver": solo abre el cuestionario y hace una captura)"""
import os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out = sys.argv[1]; solo_ver = len(sys.argv) > 2 and sys.argv[2] == 'ver'
os.makedirs(out, exist_ok=True)

def forma(c): return b"<</Type /XObject /Subtype /Form /BBox [0 0 16 16] /Length %d>>\nstream\n" % len(c) + c + b"\nendstream"
def cuestionario():
    """Un formulario como los de la administracion: campos con /AcroForm, una casilla con sus apariencias y un campo de firma."""
    texto = (b"BT /F1 18 Tf 72 770 Td (Cuestionario de inscripci\\363n) Tj ET "
             b"BT /F1 11 Tf 72 706 Td (Nombre:) Tj 0 -40 Td (Fecha:) Tj 0 -40 Td (Acepto las condiciones) Tj 0 -40 Td (Provincia:) Tj 0 -80 Td (Firma:) Tj ET "
             b"0.6 G 150 478 m 400 478 l S")
    o = [b"<</Type /Catalog /Pages 2 0 R /AcroForm <</Fields [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] /DA (/Helv 0 Tf 0 g) /DR <</Font <</Helv 10 0 R>>>>>>>>",
         b"<</Type /Pages /Kids [4 0 R] /Count 1>>",
         b"<</Length %d>>\nstream\n" % len(texto) + texto + b"\nendstream",
         b"<</Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources <</Font <</F1 10 0 R>>>> /Contents 3 0 R /Annots [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R]>>",
         b"<</Type /Annot /Subtype /Widget /FT /Tx /T (nombre) /TU (Nombre y apellidos) /Rect [150 700 450 722] /P 4 0 R /F 4 /MK <</BC [0.5 0.5 0.5]>>>>",
         b"<</Type /Annot /Subtype /Widget /FT /Tx /T (fecha) /MaxLen 10 /Rect [150 660 300 682] /P 4 0 R /F 4 /MK <</BC [0.5 0.5 0.5]>>>>",
         b"<</Type /Annot /Subtype /Widget /FT /Btn /T (acepto) /V /Off /AS /Off /Rect [210 620 226 636] /P 4 0 R /F 4 /MK <</BC [0.3 0.3 0.3]>> /AP <</N <</Si 11 0 R /Off 12 0 R>>>>>>",
         b"<</Type /Annot /Subtype /Widget /FT /Ch /Ff 131072 /T (provincia) /Opt [(Madrid) (Sevilla) (Valencia)] /Rect [150 580 350 602] /P 4 0 R /F 4 /MK <</BC [0.5 0.5 0.5]>>>>",
         b"<</Type /Annot /Subtype /Widget /FT /Sig /T (firma) /Rect [150 480 400 540] /P 4 0 R /F 4>>",
         b"<</Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding>>",
         forma(b"0.3 G 0.5 0.5 15 15 re S 3 8 m 7 3 l 13 13 l S"), forma(b"0.3 G 0.5 0.5 15 15 re S")]
    b = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n"); pos = []
    for i, x in enumerate(o):
        pos.append(len(b)); b += b"%d 0 obj\n" % (i + 1) + x + b"\nendobj\n"
    t = len(b); b += b"xref\n0 %d\n0000000000 65535 f \n" % (len(o) + 1)
    for p in pos: b += b"%010d 00000 n \n" % p
    b += b"trailer\n<</Size %d /Root 1 0 R>>\nstartxref\n%d\n%%%%EOF\n" % (len(o) + 1, t)
    return bytes(b)

orig = cuestionario(); open(os.path.join(out, 'cuestionario.pdf'), 'wb').write(orig)
img = os.path.join(out, 'stick.img'); shutil.copy('build/zunzun.img', img)
imgfs.put(img, {'DOCS/cuestionario.pdf': orig})

# el terminal, desde el menu (igual que tools/print_test.py)
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2
def fam_y(f): return MY + 42 + 28 * f + 14
def app_y(f, i, n): r = MH - 6 - n * 28; y0 = max(2, r) if r < 42 else min(42 + f * 28, r); return MY + y0 + 28 * i + 14
def menu(f, i, n): return ['click:50,782', 'sleep:0.6', f'move:100,{fam_y(f)}', 'sleep:0.5', f'move:350,{app_y(f, i, n)}', 'sleep:0.3', f'click:350,{app_y(f, i, n)}', 'sleep:2']
s = ['wait:escritorio listo', 'wait:vfs: /sys', 'sleep:1'] + menu(6, 2, 9) + ['click:400,300', 'type:pdf /sys/DOCS/cuestionario.pdf\\n', 'wait:pdf editable', 'sleep:3', 'shot:abierto']

# La ventana del lector: la pagina, ajustada al ancho, empieza en (PX, PY) y mide K pixeles por punto
WX, WY = 116, 26          # esquina de la ventana (sin el marco), de la captura "abierto"
K = (860 - 34) / 595.0
PX, PY = WX + 17, WY + 36 + 10
def pt(x, y): return f'{int(PX + x * K)},{int(PY + (842 - y) * K)}'   # de un punto del PDF a la pantalla
def boton(i):   # botones de la barra: "Abrir", "<", ">", "-", "+", "Ajustar", "Imprimir", "Guardar", "Buscar", "Texto", "Marca", "Firmar"
    t = ["Abrir", "<", ">", "-", "+", "Ajustar", "Imprimir", "Guardar", "Buscar", "Texto", "Marca", "Firmar"]; x = 6
    for k in range(i): x += len(t[k]) * 8 + 18
    return f'{WX + x + 20},{WY + 5 + 13}'
if not solo_ver:
    s += [f'click:{pt(300, 711)}', 'sleep:1', 'type:Antonia Peña', 'key:tab', 'wait:pdf campo escrito: nombre', 'sleep:1', 'type:15/12/2026\\n', 'wait:pdf campo escrito: fecha', 'sleep:1',
          f'click:{pt(218, 628)}', 'wait:pdf casilla cambiada: acepto', 'sleep:1',
          f'click:{pt(250, 591)}', 'sleep:1', 'shot:desplegable', f'click:{int(PX + 170 * K)},{int(PY + (842 - 580) * K) + 13 + 26}', 'wait:pdf opcion elegida: provincia', 'sleep:1',
          f'click:{pt(275, 510)}', 'sleep:2', 'shot:firmar']
    # la ventana de firmar (captura "firmar"): la superficie de 560 x 300 empieza en (20, 68) dentro de la ventana
    FX, FY = 144 + 20, 128 + 68
    for a, b, c, d in [(60, 220, 120, 80), (120, 80, 170, 210), (170, 210, 230, 90), (230, 90, 290, 220), (320, 150, 480, 130)]:
        s += [f'drag:{FX + a},{FY + b},{FX + c},{FY + d},0.4', 'sleep:0.3']
    s += ['shot:firma', 'key:ret', 'wait:pdf firmado en el campo', 'sleep:2', 'shot:firmado',
          f'click:{boton(9)}', 'sleep:0.5', f'click:{pt(300, 440)}', 'sleep:0.5', 'type:Conforme, Antonia Peña\\n', 'wait:pdf texto puesto', 'sleep:1', 'key:esc',
          f'click:{boton(10)}', 'sleep:0.8', f'click:{boton(10).split(",")[0]},{WY + 36 + 2 + 13}', 'sleep:0.5', f'click:{pt(320, 628)}', 'wait:pdf marca puesta', 'sleep:1', 'key:esc', 'sleep:1', 'shot:relleno',
          # Guardar como: el dialogo de guardar propone el mismo nombre, con el cursor antes de ".pdf"
          f'click:{boton(7)}', 'sleep:0.8', f'click:{boton(7).split(",")[0]},{WY + 36 + 2 + 13 + 26}', 'wait:selector abierto', 'sleep:1', 'type: firmado', 'sleep:0.5', 'shot:guardar-como',
          'key:ret', 'wait:pdf guardado /sys/DOCS/cuestionario firmado.pdf', 'sleep:2', 'shot:guardado',
          # se abre lo guardado, se quita la firma (estaba ya en el PDF), se firma otra vez con la firma guardada y se guarda
          f'click:{boton(0)}', 'waitcount:selector abierto|2', 'sleep:1', 'type:cuestionario firmado.pdf\n', 'waitcount:pdf editable|2', 'sleep:2',
          f'click:{pt(275, 510)}', 'sleep:1', 'shot:elegida', 'key:delete', 'wait:pdf nota quitada', 'sleep:1.5', 'shot:quitada',
          f'click:{pt(275, 510)}', 'sleep:1.5', 'shot:lista-firmas', f'click:{int(PX + 250 * K)},{int(PY + (842 - 480) * K) + 26 + 2 + 30}', 'waitcount:pdf firmado en el campo|2', 'sleep:1.5',
          f'click:{boton(7)}', 'sleep:0.8', f'click:{boton(7).split(",")[0]},{WY + 36 + 2 + 13}', 'waitcount:pdf guardado /sys/DOCS/cuestionario firmado.pdf|2', 'sleep:2', 'shot:refirmado']
r = subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--out', out, '--timeout', '200', '--port', '4697',
                     '--qemu', f'-device usb-ehci,id=e -device usb-kbd,bus=e.0 -device usb-tablet,bus=e.0 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0'] + s)
if solo_ver: sys.exit(r)

# lo guardado: el original intacto al principio, y PDFKit lee lo puesto
mal = 0
def ok(t, c):
    global mal
    print(('ok   ' if c else 'FALLO: ') + t); mal |= not c
ok('Guardar como deja el cuestionario sin rellenar como estaba', imgfs.get(img, 'DOCS/cuestionario.pdf') == orig)
g = imgfs.get(img, 'DOCS/cuestionario firmado.pdf') or b''; open(os.path.join(out, 'guardado.pdf'), 'wb').write(g)
ok('se guarda como actualizacion: el original sigue entero al principio', len(g) > len(orig) and g.startswith(orig))
ok('dos guardados: dos actualizaciones', g.count(b'%%EOF') == 3)
if not shutil.which('xcrun'): print('pdf: sin Xcode, no se comprueba con Vista Previa'); sys.exit(1 if mal or r else 0)
m = subprocess.run(['xcrun', 'swift', 'tools/pruebas/pdf/mira.swift', 'mira', os.path.join(out, 'guardado.pdf'), os.path.join(out, 'guardado.png')], capture_output=True, text=True).stdout
open(os.path.join(out, 'mira.txt'), 'w').write(m)
for e in ['campo nombre = Antonia Peña', 'campo fecha = 15/12/2026', 'campo acepto = marcada', 'campo provincia = Sevilla', 'nota Stamp Firma', 'nota FreeText Conforme, Antonia Peña', 'nota Stamp ✓']:
    ok(f'Vista Previa lee "{e}" una vez', m.splitlines().count(e) == 1)
ok('Vista Previa no da errores al leerlo', 'CoreGraphics' not in subprocess.run(['xcrun', 'swift', 'tools/pruebas/pdf/mira.swift', 'mira', os.path.join(out, 'guardado.pdf')], capture_output=True, text=True).stderr)
sys.exit(1 if mal or r else 0)
