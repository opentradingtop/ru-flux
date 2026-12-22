#!/usr/bin/env python3
"""Inactividad: el equipo no se apaga solo si no se ha pedido; si se pide, avisa, se puede parar, guarda los documentos y no
se apaga mientras suena algo. Las horas se adelantan con tools/salto.py.  Uso: inactividad_test.py DIR_SALIDA"""
import http.server, math, os, shutil, struct, subprocess, sys, threading, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); malo = 0
if subprocess.call(['make', 'build/KERNEL.ELF'], stdout=subprocess.DEVNULL): sys.exit('FALLO: build/KERNEL.ELF')
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; FY = MY + 42 + 28 * 6 + 14; AY = MY + max(42, min(42 + 6 * 28, MH - 6 - 9 * 28)) + 28 * 2 + 14
TERM = ['click:50,782', 'sleep:0.6', f'move:100,{FY}', 'sleep:0.5', f'move:245,{FY}', 'sleep:0.3', f'move:350,{AY}', 'sleep:0.3', f'click:350,{AY}', 'sleep:2']
INI = ['wait:escritorio listo', 'wait:vfs: /sys', 'wait:HID puntero', 'sleep:1', 'move:640,300', 'sleep:1']
def salto(m, q=''): return f'sh:python3 -I tools/salto.py 4752 build/KERNEL.ELF {m} {q}'
class Web(http.server.BaseHTTPRequestHandler):   # una descarga larga a 300 KB/s
    def log_message(self, *a): pass
    def do_GET(self):
        self.send_response(200); self.send_header('Content-Length', str(200 << 20)); self.end_headers()
        try:
            while 1: self.wfile.write(b'x' * 65536); time.sleep(0.2)
        except OSError: pass
def tono(seg):
    d = b''.join(struct.pack('<hh', *[int(9000 * math.sin(2 * math.pi * 440 * i / 48000))] * 2) for i in range(48000 * seg))
    return b'RIFF' + struct.pack('<I', 36 + len(d)) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 1, 2, 48000, 192000, 4, 16) + b'data' + struct.pack('<I', len(d)) + d
def prueba(n, pasos, ajustes='', docs=None):
    img = f'{out}/{n}.img'; shutil.copy('build/zunzun.img', img); f = dict(docs or {})
    if ajustes: f['ZUNZUN/AJUSTES.TXT'] = ajustes
    if f: imgfs.put(img, f)
    q = f'-gdb tcp:127.0.0.1:4752 -device usb-ehci,id=e -device usb-kbd,bus=e.0 -device usb-tablet,bus=e.0 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0 -audiodev none,id=au -device intel-hda -device hda-output,audiodev=au'
    r = subprocess.run(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--out', f'{out}/{n}', '--timeout', '260', '--port', '4751', '--qemu', q] + INI + pasos, capture_output=True, text=True)
    open(f'{out}/{n}.txt', 'w').write(r.stdout); return r.returncode, open(f'{out}/{n}/serial-bios.log', errors='replace').read(), img
def ver(t, si, extra=''):
    global malo
    print(('ok inactividad: ' if si else 'FALLO: inactividad: ') + t, '' if si else extra); malo |= not si
# 1. tal como viene: tras 5 horas y tras 3 dias sigue encendido, y vuelve al mover el raton
r, l, _ = prueba('fabrica', [salto(21), 'wait:pantalla apagada', salto(300), 'sleep:4', salto(4320), 'sleep:75', 'move:500,300', 'wait:salvapantallas: fin', 'sleep:1', 'shot:vuelve'] + TERM + ['type:echo sigue vivo\\n', 'sleep:1', 'shot:vivo'])
ver('de fabrica no se apaga nunca y vuelve al mover el raton', r == 0 and 'apagado por inactividad' not in l, l[-300:])
# 2. activado: avisa y se para al mover el raton
r, l, _ = prueba('parar', [salto(21), 'wait:pantalla apagada', salto(50), 'wait:apagado por inactividad: aviso', 'sleep:5', 'shot:aviso', 'move:500,300', 'wait:apagado por inactividad: cancelado', 'sleep:70', 'shot:despues'], 'apagar_h=1\n')
ver('activado, avisa y se para al mover el raton', r == 0 and 'cerrando programas' not in l, l[-300:])
# 3. activado, con un documento sin guardar: lo guarda y se apaga
r, l, img = prueba('guardar', TERM + ['type:editor\\n', 'sleep:2', 'type:texto sin guardar', 'sleep:1', salto(75), 'wait:apagado por inactividad: aviso', 'wait:cerrando programas', 'exit:120'], 'apagar_h=1\n')
g = imgfs.get(img, 'DOCS/Guardado al apagar.txt') if r == 0 else None
ver('activado, guarda el documento y se apaga', r == 0 and bool(g) and b'texto sin guardar' in g, f'{r} {g} {l[-300:]}')
ver('el registro guardado dice por que se apago', b'apagado por inactividad' in (imgfs.get(img, 'DIAGNOST.TXT') or b''))
# 4. activado, pero sonando musica: se aplaza
r, l, _ = prueba('musica', TERM + ['type:player /sys/DOCS/tono.wav\\n', 'sleep:3', 'click:176,218', 'sleep:3', 'shot:suena', salto(75), 'wait:aplazado', 'sleep:5'], 'apagar_h=1\n', {'DOCS/tono.wav': tono(60)})
ver('no se apaga mientras suena musica', r == 0 and 'inactividad: aviso' not in l, l[-300:])
# 5. activado, con una descarga en marcha: se aplaza
sv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Web); threading.Thread(target=sv.serve_forever, daemon=True).start()
r, l, _ = prueba('descarga', [salto(70), 'wait:apagado por inactividad: aviso', 'move:600,300', 'wait:salvapantallas: fin', 'sleep:1'] + TERM + [f'type:wget http://10.0.2.2:{sv.server_port}/x.bin\\n', 'sleep:100', 'shot:baja', salto(65, 'quieto'), 'wait:aplazado', 'sleep:5'], 'apagar_h=1\n')
ver('no se apaga con una descarga en marcha', r == 0 and l.count('inactividad: aviso') == 1, l[-300:])
# 6. un video sin sonido en marcha: con el salvapantallas a 1 minuto no salta; al parar el video, si (hace falta ffmpeg)
if shutil.which('ffmpeg'):
    avi = f'{out}/v.avi'; subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'lavfi', '-i', 'testsrc=size=320x240:rate=5:duration=100', '-c:v', 'mjpeg', '-pix_fmt', 'yuvj420p', avi], check=True)
    r, l, _ = prueba('video', TERM + ['type:video /sys/DOCS/v.avi\\n', 'wait:video reproduciendo', 'sleep:40', 'shot:a', 'wait:video terminado', 'wait:salvapantallas'], 'salvapantallas=1\n', {'DOCS/v.avi': open(avi, 'rb').read()})
    ver('el salvapantallas espera a que acabe el video', r == 0 and l.index('video terminado') < l.index('[zz] salvapantallas'), l[-300:])
# 7. una presentacion a pantalla completa: no salta; al salir de ella con Esc, si
r, l, _ = prueba('presentar', TERM + ['type:diapos\\n', 'sleep:3', 'key:f5', 'wait:diapos presentando', 'sleep:100', 'shot:a', 'key:esc', 'wait:diapos fin de la presentacion', 'wait:[zz] salvapantallas'], 'salvapantallas=1\n')
ver('el salvapantallas no salta en una presentacion', r == 0 and l.index('fin de la presentacion') < l.index('[zz] salvapantallas'), l[-300:])
sys.exit(malo)
