#!/usr/bin/env python3
"""Prueba de la Radio contra tools/fake_radio.py (catalogo y emision en el puerto 8096):
la lista de populares (solo MP3: la emisora AAC no debe salir), tocar una emisora que redirige, el titulo de los
metadatos ICY, marcarla como favorita, grabarla en MP3, pararla, y la lista de paises; y grabar una emisora que se corta: se vuelve a
conectar y sigue en el mismo archivo. Las grabaciones se comprueban con afinfo y afconvert de macOS. Lo que sale por la tarjeta de sonido de QEMU
se graba en un WAV: tienen que oirse los dos tonos de la emision (440 Hz a la izquierda y 660 Hz a la derecha).
Uso: radio_test.py DIR_SALIDA"""
import os, re, shutil, struct, subprocess, sys, tempfile, time, unicodedata
out = sys.argv[1]; os.makedirs(out, exist_ok=True); img = os.path.join(out, 'stick.img'); shutil.copy('build/zunzun.img', img)
# el tono MP3, con el codificador propio (compilado en el Mac con el z.h de las pruebas de MP3)
b = os.path.join(out, 'mktono'); os.makedirs(b, exist_ok=True)
for f in ['user/lib/zmp3.c', 'user/lib/mp3tab.h', 'tools/pruebas/mp3/z.h', 'tools/pruebas/radio/mktono.c']: shutil.copy(f, b)
subprocess.check_call(['cc', '-O2', '-w', '-std=gnu11', '-I' + b, '-o', os.path.join(b, 'mktono'), os.path.join(b, 'mktono.c'), os.path.join(b, 'zmp3.c'), '-lm'])
tono = os.path.join(out, 'tono.mp3'); subprocess.check_call([os.path.join(b, 'mktono'), tono], stdout=subprocess.DEVNULL)


def stick(fn):
    dev = subprocess.check_output(['hdiutil', 'attach', '-nomount', '-imagekey', 'diskimage-class=CRawDiskImage', img]).decode().split()[0]; mnt = tempfile.mkdtemp()
    try:
        subprocess.check_call(['mount', '-t', 'msdos', dev + 's1', mnt]); r = fn(mnt)
        for junk in ['.fseventsd', '.Spotlight-V100', '.Trashes']: shutil.rmtree(os.path.join(mnt, junk), ignore_errors=True)
        return r
    finally:
        subprocess.call(['umount', mnt]); subprocess.call(['hdiutil', 'detach', '-quiet', dev]); os.rmdir(mnt)


def setup(m):
    os.makedirs(os.path.join(m, 'ZUNZUN'), exist_ok=True); open(os.path.join(m, 'ZUNZUN', 'RADIO.TXT'), 'w').write('servidor=http://10.0.2.2:8096\npais=ES\n')
stick(setup)
web = os.path.join(out, 'radio'); shutil.rmtree(web, ignore_errors=True)
log_fr = open(os.path.join(out, 'fake_radio.log'), 'w'); fr = subprocess.Popen(['python3', '-I', 'tools/fake_radio.py', web, tono], stdout=log_fr, stderr=log_fr); time.sleep(1)
SND = os.path.abspath(os.path.join(out, 'sonido.wav'))
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2
FAM = [['rescate', 'files', 'discos', 'papelera', 'restaurar', 'instalar', 'forense'], ['escritor', 'hoja', 'diapos', 'agenda', 'editor', 'calc', 'pdf', 'contactos', 'libre'], ['browser', 'apps', 'correo', 'lumen', 'redlocal', 'navjs', 'jsconsola', 'nube', 'remoto', 'conversor', 'flamboyan'], ['viewer', 'player', 'grabadora', 'paint', 'pantalla', 'video', 'radio', 'camara'], ['snake', 'mines', 'blocks', 'enjambre', 'escaque'], ['mates', 'ingles', 'lengua', 'geografia', 'informatica', 'didacticos'], ['config', 'impresoras', 'term', 'sysmon', 'acerca', 'alquimia', 'nectar', 'gps', 'llavero']]
def M(b):
    f = [i for i, l in enumerate(FAM) if b in l][0]; L = FAM[f]; i = L.index(b); r = MH - 6 - len(L) * 28; y0 = max(2, r) if r < 42 else min(42 + f * 28, r); fy = MY + 42 + 28 * f + 14; ay = MY + y0 + 28 * i + 14
    return ['click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:2']
s = ['wait:escritorio listo', 'sleep:1'] + M('radio') + ['wait:radio emisoras', 'wait:radio lista', 'sleep:1', 'shot:r-lista',
     'clicklog:fila0 en (\\d+),(\\d+)', 'wait:radio sonando Radio Tono de Prueba', 'wait:radio titulo: Tono de prueba - ZunzunOS', 'sleep:7', 'shot:r-sonando',
     'clicklog:favorita en (\\d+),(\\d+)', 'wait:radio favoritas 1', 'sleep:0.3', 'shot:r-fav1', 'sleep:0.2', 'shot:r-fav2', 'clicklog:grabar en (\\d+),(\\d+)', 'wait:radio grabando', 'sleep:12', 'shot:r-grabando', 'clicklog:grabar en (\\d+),(\\d+)', 'wait:radio grabacion guardada', 'sleep:0.5', 'shot:r-guardada', 'clicklog:parar en (\\d+),(\\d+)', 'wait:radio parada Radio Tono', 'sleep:1',
     'clicklog:paises en (\\d+),(\\d+)', 'wait:radio paises: 2', 'sleep:0.5', 'shot:r-paises',
     'clicklog:populares en (\\d+),(\\d+)', 'waitcount:radio emisoras|2', 'sleep:0.5', 'clicklog:fila2 en (\\d+),(\\d+)', 'wait:radio sonando Radio Se', 'sleep:1', 'clicklog:grabar en (\\d+),(\\d+)', 'waitcount:radio grabando|2', 'wait:radio reconecta 1', 'sleep:1', 'shot:r-corte', 'sleep:14', 'clicklog:parar en (\\d+),(\\d+)', 'waitcount:radio grabacion guardada|2', 'sleep:2', 'shot:r-fin']
q = (f'-nic user,model=e1000 -audiodev wav,id=au,path={SND} -device intel-hda -device hda-output,audiodev=au -device usb-ehci,id=e -device usb-kbd,bus=e.0 -device usb-tablet,bus=e.0 '
     f'-drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0')
try:
    r = subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--out', out, '--timeout', '60', '--port', '4702', '--qemu', q] + s)
finally:
    fr.kill()
log = open(os.path.join(out, 'serial-bios.log'), errors='replace').read(); bad = []
m = re.search(r'radio emisoras [^:]*: (\d+)', log)
if not m or m.group(1) != '3': bad.append('la lista inicial deberia tener 3 emisoras MP3 (la AAC fuera): %s' % (m and m.group(0)))
m = re.search(r'radio parada Radio Tono de Prueba: (\d+) bytes, (\d+) cuadros', log)
if not m or int(m.group(2)) < 200: bad.append('se decodificaron pocos cuadros: %s' % (m and m.group(0)))
for need in ['radio sonando Radio Tono de Prueba: 44100 Hz, 2 canales', 'radio metadatos cada 16000 bytes', 'radio titulo: Tono de prueba - ZunzunOS', 'radio favoritas 1', 'radio paises: 2']:
    if need not in log: bad.append('falta en el registro: ' + need)
pet = open(os.path.join(web, 'peticiones.txt')).read() if os.path.exists(os.path.join(web, 'peticiones.txt')) else ''
if 'codec=MP3' not in pet or '/json/url/uuid-tono' not in pet or '/emision | 1' not in pet: bad.append('peticiones al catalogo o a la emision: ' + pet[:300].replace('\n', ' / '))
# las grabaciones: cuadros MP3 tal cual, con su etiqueta; duracion y tonos segun macOS
def grab(m):
    d = os.path.join(m, 'DOCS', 'GRABACIONES'); return {unicodedata.normalize('NFC', f): open(os.path.join(d, f), 'rb').read() for f in os.listdir(d) if f.endswith('.mp3') and not f.startswith('._')} if os.path.isdir(d) else {}
G = stick(grab); SM = dict((os.path.basename(a), int(b)) for a, b in re.findall(r'radio grabacion guardada (.*?): \d+ bytes, (\d+) muestras', log))
if len(G) != 2: bad.append('grabaciones en el disco: %s' % list(G))
def tono_de(x, rate):
    z = sum(1 for k in range(1, len(x)) if (x[k - 1] < 0) != (x[k] < 0)); return z / 2 / (len(x) / rate)
for f, b_ in sorted(G.items()):
    p = os.path.join(out, 'grab.mp3'); w = os.path.join(out, 'grab.wav'); open(p, 'wb').write(b_); info = subprocess.run(['afinfo', p], capture_output=True, text=True).stdout; m = re.search(r'estimated duration: ([\d.]+)', info); seg = float(m.group(1)) if m else 0
    subprocess.run(['afconvert', '-f', 'WAVE', '-d', 'LEI16', p, w], capture_output=True); raw = open(w, 'rb').read() if os.path.exists(w) else b''; i = raw.find(b'data') + 8; a = struct.unpack('<%dh' % ((len(raw) - i) // 2), raw[i:i + (len(raw) - i) // 2 * 2]); c = a[44100 * 2 * 2:44100 * 2 * 4]; fl = tono_de(c[0::2], 44100); fr_ = tono_de(c[1::2], 44100); os.path.exists(w) and os.remove(w)
    esp = SM.get(f, 0) / 44100; print('grabacion %s: %.1f s (el programa dice %.1f), %.0f y %.0f Hz' % (f, seg, esp, fl, fr_))
    if b_[:3] != b'ID3' or seg < 9 or abs(seg - esp) > 0.3 or abs(fl - 440) > 15 or abs(fr_ - 660) > 15: bad.append('grabacion mal: ' + f)
if not re.search(r'radio reconecta 1', log): bad.append('no se volvio a conectar')
# el sonido: tramo con senal y frecuencia de cada canal por cruces por cero
try:
    raw = open(SND, 'rb').read(); ch = struct.unpack('<H', raw[22:24])[0]; rate = struct.unpack('<I', raw[24:28])[0]; d = raw[44:]; d = d[:len(d) // (2 * ch) * 2 * ch]   # QEMU no cierra la cabecera si se corta
    a = struct.unpack('<%dh' % (len(d) // 2), d); L = a[0::ch]; R = a[1::ch] if ch > 1 else L
    loud = [i for i in range(0, len(L), rate // 10) if max(abs(x) for x in L[i:i + rate // 10] or [0]) > 2000]
    secs = len(loud) / 10
    def freq(x):
        if not loud: return 0
        i0 = loud[len(loud) // 4]; seg = x[i0:i0 + rate]; z = sum(1 for k in range(1, len(seg)) if (seg[k - 1] < 0) != (seg[k] < 0)); return z / 2 / (len(seg) / rate)
    fl, fr_ = freq(L), freq(R)
    print('sonido: %.1f s con senal, izquierda %.0f Hz, derecha %.0f Hz' % (secs, fl, fr_))
    if secs < 4 or abs(fl - 440) > 15 or abs(fr_ - 660) > 15: bad.append('el sonido no es el de la emision (%.1f s, %.0f Hz y %.0f Hz)' % (secs, fl, fr_))
except Exception as e: bad.append('no se pudo leer el sonido: %s' % e)
for x in ('PANICO', 'fallo de pagina', 'excepcion', 'termino: -'):
    if x in log: bad.append(x)
print('radio:', 'OK (catalogo, emision con redireccion y metadatos, favoritas y sonido)' if r == 0 and not bad else 'FALLO\n  ' + '\n  '.join(bad + ([] if r == 0 else ['vm=%d' % r]))); sys.exit(0 if r == 0 and not bad else 1)
