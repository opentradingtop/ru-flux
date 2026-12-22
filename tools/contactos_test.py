#!/usr/bin/env python3
"""Contactos en QEMU: python3 -I tools/contactos_test.py CARPETA [usa red]. Traer los de un movil (vCard) y los de una tabla (CSV) sin repetirlos, escribir uno,
buscar, WhatsApp, y los equipos de la Red local. Lo guardado se lee aparte."""
import concurrent.futures, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = sys.argv[1]; P = int(os.environ.get('PUERTO', '4320')); VX, VY = 116, 102
en = lambda x, y: f'click:{VX + x},{VY + y}'; e3 = lambda x, y: en(x + 56, y + 52)   # la tercera ventana sale mas abajo
MOVIL = '''BEGIN:VCARD
VERSION:2.1
N;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:Garc=C3=ADa;Ana;;;
FN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:Ana Garc=C3=ADa
TEL;CELL:600 11 22 33
X-ANDROID-CUSTOM:vnd.android.cursor.item/nickname;Anita;1;;;
END:VCARD
BEGIN:VCARD
VERSION:3.0
FN:Luis Pérez
N:Pérez;Luis;;;
TEL;TYPE=CELL:+44 7911 123456
EMAIL:luis@correo.example
BDAY:1980-12-24
END:VCARD
'''
TABLA = 'Nombre;Apellidos;Teléfono móvil;Correo\nAna;García;+34 600112233;ana@correo.example\nZoe;Ruiz;;zoe@correo.example\n'
def lee(img):
    t = (imgfs.get(img, 'DOCS/CONTACTOS.VCF') or b'').decode().replace('\r\n ', ''); return [dict(l.split(':', 1) for l in c.splitlines() if ':' in l) for c in t.split('BEGIN:VCARD\r\n')[1:]]
def usa():
    img = disco(out, 'usa', {'DOCS/movil.vcf': MOVIL.encode(), 'DOCS/tabla.csv': TABLA.encode()}, 'terminal_logo=0\n')
    t = vm(out, 'usa', img, INI + TERM + ['type:contactos\n', 'wait:contactos: ventana', 'sleep:0.8', 'shot:1-vacio', en(50, 535), 'sleep:0.6', 'type:Marta Vidal', 'key:tab', 'type:600 99 88 77', 'key:tab', 'key:tab', 'key:tab', 'type:marta@correo.example', 'sleep:0.4', 'shot:2-escribe', 'key:ret', 'wait:contactos: guardado, 1 contactos', 'sleep:0.5', 'shot:3-ficha',
        en(730, 126), 'wait:contactos: sin firefox', 'sleep:0.4', en(812, 126), 'wait:contactos: copiado', 'sleep:0.3', 'key:alt-f4', 'wait:(contactos) termino', 'sleep:0.6',
        'type:contactos /sys/DOCS/movil.vcf\n', 'waitcount:contactos: ventana|2', 'sleep:0.8', 'shot:4-pregunta', 'key:ret', 'wait:contactos: traidos: 2 nuevos, 0 completados', 'sleep:0.6', 'key:alt-f4', 'waitcount:(contactos) termino|2', 'sleep:0.6',
        'type:contactos /sys/DOCS/tabla.csv\n', 'waitcount:contactos: ventana|3', 'sleep:0.8', 'key:ret', 'wait:contactos: traidos: 1 nuevos, 1 completados', 'wait:contactos: guardado, 4 contactos', 'sleep:0.6', e3(60, 23), 'sleep:0.3', 'type:garcia', 'sleep:0.3', 'key:ret', 'sleep:0.6', 'shot:5-ana', e3(525, 84), 'waitcount:contactos: guardado, 4|2', 'sleep:0.4',
        e3(60, 23), 'sleep:0.3'] + ['key:backspace'] * 6 + ['type:699 123 123', 'sleep:0.5', 'shot:6-suelto', 'key:esc', 'sleep:0.4', 'key:down', 'key:down', 'sleep:0.5', 'shot:7-luis', 'key:alt-f4', 'waitcount:(contactos) termino|3', 'sleep:0.4', 'type:apagar\n', 'exit:30'], P, timeout='40')
    v = lee(img); bien([c['FN'] for c in v] == ['Marta Vidal', 'Ana García', 'Luis Pérez', 'Zoe Ruiz'], 'los cuatro, sin repetir')
    if len(v) == 4:
        bien(v[0].get('TEL;TYPE=CELL') == '600 99 88 77' and v[0].get('EMAIL;TYPE=INTERNET') == 'marta@correo.example' and len(v[0].get('UID', '')) == 32, 'la escrita a mano')
        bien(v[1].get('TEL;TYPE=CELL') == '600 11 22 33' and v[1].get('EMAIL;TYPE=INTERNET') == 'ana@correo.example' and 'Anita' in v[1].get('X-ANDROID-CUSTOM', ''), 'Ana, con el correo de la tabla y lo que traia del movil')
        bien(v[1].get('X-RUFLUX-FAVORITO') == '1', 'y favorita'); bien(v[2].get('BDAY') == '1980-12-24' and v[2].get('N') == 'Pérez;Luis;;;', 'Luis')
    bien(not any(x in t for x in ('600 11', '600112233', '600998877', 'marta@')), 'ningun numero ni correo en el registro')
def red():
    """los equipos de la Red local: verlos, ponerles un contacto y escribirles"""
    m = '525400123456'; R = {f'ZUNZUN/RED-ID-{m}.TXT': f'id=aaaaaaaa\nnombre=Salon\nmac={m}\n', f'ZUNZUN/RED-{m}.TXT': 'ZRED1\nred=12345678\nnombre=Casa\nclave=' + '5a' * 32 + '\nadmin=aaaaaaaa\nversion=3\nequipo=aaaaaaaa|Salon\nequipo=bbbbbbbb|Portatil de Eva\nequipo=cccccccc|Taller\n',
        'ZUNZUN/RED-525400999999.TXT': 'ZRED1\nred=99999999\nequipo=dddddddd|De otro equipo\n', 'DOCS/CONTACTOS.VCF': 'BEGIN:VCARD\nVERSION:3.0\nFN:Paco Taller\nTEL;TYPE=WORK:952 00 11 22\nX-RUFLUX-RED:cccccccc\nEND:VCARD\n'}
    img = disco(out, 'red', {k: v.encode() for k, v in R.items()}, 'terminal_logo=0\n')
    t = vm(out, 'red', img, INI + TERM + ['type:contactos\n', 'wait:contactos: ventana', 'sleep:0.8', en(200, 55), 'sleep:0.6', en(100, 92), 'sleep:0.6', 'shot:1-red', en(470, 194), 'sleep:0.6', 'shot:2-nuevo', 'key:ret', 'wait:contactos: guardado, 2 contactos', 'sleep:0.6', 'shot:3-eva', en(806, 126), 'wait:red chat con bbbbbbbb', 'sleep:1.5', 'shot:4-chat', 'type:hola\n', 'wait:red chat enviado 0/1', 'sleep:0.5', 'key:alt-f4', 'sleep:0.8', 'key:alt-f4', 'wait:(contactos) termino', 'sleep:0.4', 'type:apagar\n', 'exit:30'], P + 1, timeout='40')
    v = lee(img); bien(' 2 equipos' in t, 'los dos equipos de su red (ni el mismo ni los de otra)'); bien([(c['FN'], c.get('X-RUFLUX-RED')) for c in v] == [('Paco Taller', 'cccccccc'), ('Portatil de Eva', 'bbbbbbbb')], 'cada contacto con su equipo')
    c = (imgfs.get(img, 'ZUNZUN/RED-CHATS.TXT') or b'').decode(); bien(c.startswith('aaaaaaaa,bbbbbbbb|') and '|hola' in c, 'y el mensaje va a su conversacion')
HORA = '''<title>hora</title><script>const d = a => a.getTimezoneOffset(), x = new Date(), q = [d(new Date(2027, 0, 5)), d(new Date(2027, 6, 5)), Intl.DateTimeFormat().resolvedOptions().timeZone, Math.floor(x / 1000), document.lastModified].join("|");
document.title = "hora " + q</script>hora'''
def firefox():
    """con el Firefox de verdad y con Internet: la segunda conversacion de WhatsApp va a la misma pestana. Y la zona horaria y las fechas de los archivos en Linux.
    Los numeros son de los reservados para el cine: no son de nadie"""
    import time; ff = open('build/polen/FIREFOX.ZPK', 'rb').read()
    LIB = ''.join(f'BEGIN:VCARD\nVERSION:3.0\nFN:{n}\nTEL;TYPE=CELL:+1 555 555 01{k}\nEND:VCARD\n' for n, k in (('Ana', '00'), ('Luis', '01')))
    img = disco(out, 'firefox', {'PROGRAMAS/FIREFOX.ZPK': ff, 'DOCS/CONTACTOS.VCF': LIB.encode(), 'DOCS/hora.html': HORA.encode()}, 'zona=Europe/Madrid\nterminal_logo=0\n', mb=900); hecho = time.localtime(); FAM[6].append('renueva'); TERM = M('term') + ['sleep:1.5', 'click:400,300', 'sleep:0.3']; FAM[6].pop()   # con Firefox sale tambien Actualizar Firefox
    t = vm(out, 'firefox', img, INI + TERM + ['type:contactos\n', 'wait:contactos: ventana', 'sleep:0.8', en(100, 92), 'sleep:0.4', en(730, 126), 'wait:contactos: whatsapp, 11 cifras', 'wait:guardia pregunta: zpk.firefox', 'wait:primera ventana', 'sleep:3', 'click:590,470', 'wait:js: abierta', 'sleep:12', 'shot:1-ana',
        'click:365,782', 'sleep:1', 'key:down', 'sleep:0.6', 'shot:2-luis', en(730, 126), 'waitcount:contactos: whatsapp|2', 'wait:js: misma pestana', 'sleep:3', 'shot:3-misma', 'click:200,782', 'sleep:1', 'type:polen /sys/DOCS/hora.html\n', 'wait:js: abierta hora', 'sleep:3', 'shot:4-hora'], P + 2, mem='3072', timeout='200')
    c = re.findall(r'js: abierta hora (.*)', t); bien(len(c) == 1, f'la pagina contesta {c}')
    if c:
        c = c[0].strip().split('|'); bien(c[:3] == ['-60', '-120', 'Europe/Madrid'] and abs(int(c[3]) - time.time()) < 90, f'la zona y la hora en Firefox: {c}'); bien(abs(time.mktime(time.strptime(c[4], '%m/%d/%Y %H:%M:%S')) - time.mktime(hecho)) < 120, f'la fecha del archivo: {c[4]}, y es de las {time.strftime("%H:%M:%S", hecho)}')
    bien('5555550' not in t, 'ningun numero en el registro')
T = {'usa': usa, 'red': red, 'firefox': firefox}
if __name__ == '__main__':
    with concurrent.futures.ThreadPoolExecutor(4) as e: [x.result() for x in [e.submit(T[x]) for x in sys.argv[2:] or ['usa', 'red']]]
    fin('Contactos')
