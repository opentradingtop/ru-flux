#!/usr/bin/env python3
"""El sistema en aleman, desde la 0.9.12: la bandera de la barra pasa por los tres idiomas y se guarda, el teclado aleman escribe sus letras, el
Terminal entiende las ordenes en aleman, y las fechas, los numeros y la Hoja de calculo van a la alemana. Y la pantalla de inicio no asoma en espanol. Uso: aleman_test.py CARPETA [CASO...]   PUERTO=4940 (usa uno por caso)"""
import concurrent.futures, io, os, re, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4940')); ZY = str.maketrans('yzYZ', 'zyZY')
def de(s): return 'type:' + s.translate(ZY)   # vm.py pulsa las teclas del teclado espanol: en el aleman, la y y la z estan cambiadas
def lee(img, r): return (imgfs.get(img, r) or b'').decode('utf-8', 'replace')
def bandera(i):
    img = disco(out, 'bandera', {}, 'idioma=0\n'); t = vm(out, 'bandera', img, INI + sum([['click:1104,782', f'waitcount:[prueba] idioma {n}|1', 'sleep:1', f'shot:{q}'] for n, q in ((1, 'ingles'), (2, 'aleman'), (0, 'espanol'))], []) + ['click:1104,782', 'waitcount:[prueba] idioma 1|2', 'click:1104,782', 'waitcount:[prueba] idioma 2|2', 'sleep:2.5'], P + i, timeout='40')
    bien(re.findall(r'\[prueba\] idioma (\d)', t) == list('12012'), 'la bandera pasa por ingles, aleman y espanol'); bien('idioma=2' in lee(img, 'ZUNZUN/AJUSTES.TXT').split('\n'), 'y el que se deja puesto se guarda')
def teclado(i):
    img = disco(out, 'teclado', {}, 'idioma=2\nteclado=2\nterminal_logo=0\n')
    k = ['y', 'z', 'bracket_left', 'semicolon', 'apostrophe', 'minus', 'shift-bracket_left', 'shift-semicolon', 'shift-apostrophe', 'alt_r-q', 'alt_r-e']
    t = vm(out, 'teclado', img, INI + TERM + [de('echo ')] + ['key:' + x for x in k] + [de(' > /sys/LETRAS.TXT\n'), 'sleep:0.6', de('datum > /sys/FECHA.TXT\n'), 'sleep:0.6', de('kalender 12 2026 > /sys/MES.TXT\n'), 'sleep:0.6', de('hilfe > /sys/HILFE.TXT\n'), 'sleep:0.6', de('gibtesnicht\n'), 'sleep:0.6', 'shot:terminal'], P + i, timeout='40')
    v = lee(img, 'LETRAS.TXT').strip(); bien(v == 'zyüöäßÜÖÄ@€', f'el teclado aleman escribe lo suyo: {v}')
    f = lee(img, 'FECHA.TXT').strip(); bien(bool(re.match(r'(Mo|Di|Mi|Do|Fr|Sa|So), \d{1,2}\. (Januar|Februar|März|April|Mai|Juni|Juli|August|September|Oktober|November|Dezember) \d{4}, \d\d:\d\d', f)), f'datum da la fecha a la alemana: {f}')
    m = lee(img, 'MES.TXT'); bien('Dezember 2026' in m and 'mo di mi do fr sa so' in m, f'kalender, tambien: {m[:60]!r}'); h = lee(img, 'HILFE.TXT'); bien('Dateien' in h and 'Netzwerk' in h, 'hilfe sale en aleman')
def hoja(i):
    img = disco(out, 'hoja', {}, 'idioma=2\nteclado=2\n'); C = ['=SUMME(2;3)*1,5', '=MITTELWERT(1;2;6)', '=WENN(A1>7;"ja";"nein")', '1234,5', '=WENN(WAHR;$A$4;0)+0,25+SUMME(A1;2)']
    vm(out, 'hoja', img, INI + TERM + [de('hoja\n'), 'sleep:2'] + [de(c + '\n') for c in C] + ['sleep:0.5', 'shot:hoja', 'key:ctrl-s', 'sleep:1', 'shot:guardar', 'key:ret', 'sleep:2'], P + i, timeout='40')
    x = zipfile.ZipFile(io.BytesIO(imgfs.get(img, 'DOCS/Tabelle.xlsx'))); h = x.read(next(n for n in x.namelist() if 'worksheets/' in n and n.endswith('.xml'))).decode()   # en el archivo va como lo entienden los demas programas: en ingles, con coma y con punto
    bien(all(q in h for q in ('SUM(2,3)*1.5', 'AVERAGE(1,2,6)', 'IF(A1', '<v>7.5</v>', '<v>3</v>', '1234.5', 'IF(TRUE,$A$4,0)+0.25+SUM(A1,2)', '<v>1244.25</v>')), 'la Hoja calcula con las funciones en aleman, el punto y coma y la coma decimal: ' + ' '.join(re.findall(r'<c .*?</c>', h))[:700])
def inicio(i):   # en un equipo de verdad la memoria USB aparece un par de segundos despues que la pantalla de inicio: hasta entonces, solo el reloj, y luego en su idioma
    img = disco(out, 'inicio', {}, 'idioma=2\n'); d = os.path.join(out, 'r-inicio'); st = 'usb-storage,bus=x.0,drive=n,id='
    r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--no-login', '--out', d, '--mem', '768', '--timeout', '60', '--port', str(P + i),
        f'--qemu=-smp {NUC} -device qemu-xhci,id=x -blockdev driver=raw,node-name=n,file.driver=file,file.filename={img} -device {st}a,bootindex=0', 'wait:pci: ', 'hmp:device_del a', 'wait:sesion: pantalla', 'sleep:0.8', 'shot:sin',
        f'hmp:device_add {st}b', 'wait:velocidad super toma 2', 'sleep:3', 'shot:con'], capture_output=True, text=True); bien(not r.returncode, 'inicio: la maquina llega al final ' + (r.stdout + r.stderr)[-200:] * bool(r.returncode))
    def boton(q): _, _, n, F = png(f'{d}/{q}.png', 26); return [tuple(F[24][x * n:x * n + 3]) for x in (32, 136, 240)]   # un punto de cada boton: Espanol, English, Deutsch
    a, b = boton('sin'), boton('con'); bien(b[0] == b[1] != b[2] and b[2] not in a and b[0] not in a, f'la pantalla de inicio espera a saber el idioma y sale en aleman: {a} {b}')
CASOS = [bandera, teclado, hoja, inicio]; Q = sys.argv[2:]
with concurrent.futures.ThreadPoolExecutor(3) as ej: [f.result() for f in [ej.submit(c, i) for i, c in enumerate(CASOS) if not Q or c.__name__ in Q]]
fin('el sistema en aleman')
