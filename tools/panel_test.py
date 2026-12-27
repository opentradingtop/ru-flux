#!/usr/bin/env python3
"""Los gestos del panel tactil, en QEMU con un panel de mentira (tools/pruebas/panel/dedos.c). Un minuto; las partes, a la vez.
  tools/panel_test.py CARPETA [sistema] [firefox]      (sin nada: todo)
sistema  el puntero, los toques, la rueda y el zoom en programas nuestros, y los ajustes de Configuracion
firefox  dos dedos desplazan la pagina y tres la acercan o la alejan (necesita build/polen/FIREFOX.ZPK)
NUCLEOS=1, MODO=uefi o PUERTO=4720 delante."""
import concurrent.futures, http.server, os, shutil, struct, subprocess, sys, threading, urllib.parse, zlib
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); out = os.path.abspath(sys.argv[1]); que = sys.argv[2:] or ['sistema', 'firefox']; os.makedirs(out, exist_ok=True)
MODO = os.environ.get('MODO', 'bios'); PUERTO = int(os.environ.get('PUERTO', '4720')); NUC = os.environ.get('NUCLEOS', '2'); fallos = []
ns = {}; src = open('tools/polen_test.py', encoding='utf8').read(); exec(src[src.index('FAM = '):src.index('def vm(')], ns); INI, TERM, M = ns['INI'], ns['TERM'], ns['M']
def bien(c, t):
    print(('ok ' if c else 'FALLO: ') + t, flush=True); c or fallos.append(t)
subprocess.run(['make', '-s', 'build/pru/dedos'], check=True, stdout=subprocess.DEVNULL); rd = os.path.join(out, 'rd'); shutil.rmtree(rd, ignore_errors=True); shutil.copytree('build/rd', rd); shutil.copy('build/pru/dedos', rd)
subprocess.run([sys.executable, '-I', 'tools/mkinitrd.py', out + '/INITRD.BIN', rd, 'user/res', 'build/inst', 'build/textos'], check=True, stdout=subprocess.DEVNULL)
def disco(nombre, mb, docs=None):
    img = os.path.join(out, nombre + '.img'); subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', out + '/INITRD.BIN', 'docs/LEEME.TXT', img, '--disk-bytes', str(mb << 20)] + (['--docs', docs] if docs else []), check=True, stdout=subprocess.DEVNULL); os.truncate(img, mb << 20); return img
def vm(nombre, img, pasos, puerto, mem='1024', timeout='90'):
    d = os.path.join(out, 'r-' + nombre); r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', MODO, '--img', img, '--out', d, '--mem', mem, '--timeout', timeout, '--port', str(puerto), f'--qemu=-smp {NUC}'] + pasos, capture_output=True, text=True)
    t = open(os.path.join(d, f'serial-{MODO}.log'), errors='replace').read(); bien(not r.returncode and 'PANICO' not in t, f'{nombre}: la maquina llega al final' + ('' if not r.returncode else ' ' + (r.stdout + r.stderr)[-300:])); return t
def trozo(f, x0, y0, x1, y1):   # los puntos de un trozo de una captura (PNG de 8 bits)
    b = open(f, 'rb').read(); an = struct.unpack('>I', b[16:20])[0]; n = {2: 3, 6: 4}[b[25]]; i = 8; z = b''
    while i < len(b): l = struct.unpack('>I', b[i:i + 4])[0]; z += b[i + 8:i + 8 + l] if b[i + 4:i + 8] == b'IDAT' else b''; i += l + 12
    d = zlib.decompress(z); fila = an * n; antes = bytearray(fila); o = []
    for y in range(y1):
        t = d[y * (fila + 1)]; r = bytearray(d[y * (fila + 1) + 1:(y + 1) * (fila + 1)])
        for x in range(fila) if t else ():
            a = r[x - n] if x >= n else 0; b_ = antes[x]; c = antes[x - n] if x >= n else 0; p = a + b_ - c
            r[x] = (r[x] + (a if t == 1 else b_ if t == 2 else (a + b_) // 2 if t == 3 else min((abs(p - a), 0, a), (abs(p - b_), 1, b_), (abs(p - c), 2, c))[2])) & 255
        antes = r
        if y >= y0: o.append(bytes(r[x0 * n:x1 * n]))
    return b''.join(o)
def sistema():
    # el Terminal cuenta lineas al subir; el raton se deja encima de cada cosa y los dedos de mentira hacen el resto
    img = disco('sistema', 300); n = [0]
    def dedos(o): n[0] += 1; return [f'type:dedos {o}\n', f'waitcount:dedos: hecho|{n[0]}', 'sleep:0.4']
    t = vm('sistema', img, INI + TERM + ['type:dmesg\n', 'sleep:0.8'] + dedos('x220 pausa 10') + ['shot:1-antes'] + dedos('sube 30 300 pausa 300') + ['shot:2-arriba'] + dedos('sube 30 300 baja 40 300') + ['shot:3-abajo'] +
        dedos('mueve 150 0 400') + ['shot:4-puntero', 'type:config panel\n', 'sleep:1.5', 'shot:5-config', 'key:alt-f4', 'sleep:0.5'] + dedos('toca 2') + ['sleep:0.5', 'shot:6-derecho', 'key:esc', 'sleep:0.3', 'type:apagar\n', 'exit:20'], PUERTO)
    v = [trozo(f'{out}/r-sistema/{k}.png', 90, 80, 780, 400) for k in ('1-antes', '2-arriba', '3-abajo')]; bien(v[0] != v[1] and v[1] != v[2], 'sistema: dos dedos desplazan el Terminal')
    q = [trozo(f'{out}/r-sistema/{k}.png', 0, 0, 1280, 760) for k in ('3-abajo', '4-puntero')]; bien(q[0] != q[1], 'sistema: un dedo mueve el puntero')
def firefox():
    if not os.path.exists('build/polen/FIREFOX.ZPK'): print('se salta Firefox: falta build/polen/FIREFOX.ZPK'); return
    d = os.path.join(out, 'd', 'POLEN'); shutil.rmtree(d, ignore_errors=True); os.makedirs(d); os.link('build/polen/FIREFOX.ZPK', d + '/FIREFOX.ZPK'); ANOTA = os.path.join(out, 'visto.txt'); open(ANOTA, 'w').close(); V = []
    pag = '''<!doctype html><meta charset=utf8><title>Gestos</title><style>body{margin:0}div{height:200px;font:20px sans-serif;border-top:1px solid}</style><script>
let c=[];const di=t=>c.push(t);setInterval(()=>{if(c.length){let t=c.join('~');c=[];fetch('/r/'+encodeURIComponent(t))}},200);
addEventListener('wheel',e=>di('W '+e.deltaMode+' '+Math.round(e.deltaY*10)/10+' '+Math.round(e.deltaX*10)/10+' '+(e.ctrlKey?1:0)),{passive:true});
let y=-1,z=0;setInterval(()=>{let n=Math.round(scrollY);if(n!=y){y=n;di('Y '+n)}let d=Math.round(devicePixelRatio*100);if(d!=z){z=d;di('Z '+d)}},50);
addEventListener('contextmenu',e=>di('DERECHO'));addEventListener('click',e=>di('CLIC'));onload=()=>di('LISTO');</script>'''.encode() + b''.join(b'<div>%d</div>' % i for i in range(200))
    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a): pass
        def do_GET(self):
            p = urllib.parse.unquote(self.path); b = pag if p == '/' else b'ok'
            if p.startswith('/r/'): v = p[3:].split('~'); V.extend(v); open(ANOTA, 'a').write('\n'.join(v) + '\n')
            try: self.send_response(200); self.send_header('Content-Type', 'text/html'); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
            except OSError: pass
    sv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H); threading.Thread(target=sv.serve_forever, daemon=True).start(); url = f'10.0.2.2:{sv.server_port}/'; n = [0]
    def dedos(o, marca): n[0] += 1; return ['key:alt-tab', 'sleep:0.7', f'type:dedos x220 espera 2000 {o}\n', 'key:alt-tab', f'waitcount:dedos: hecho|{n[0]}', 'sleep:2.5', f'shot:{marca}']
    t = vm('firefox', disco('firefox', 900, d), INI + TERM + ['type:polen /sys/DOCS/POLEN/FIREFOX.ZPK\n', 'sleep:2', 'click:805,428', 'wait:polen: instalado', 'wait:guardia pregunta: zpk.firefox', 'wait:primera ventana', 'sleep:3', 'click:590,470', 'sleep:4', 'click:640,90', f'type:{url}\n', f'waitfile:{ANOTA}|LISTO', 'sleep:2', 'move:640,500', 'sleep:0.5'] + dedos('baja 20 400', '1-baja') + dedos('sube 5 300', '2-sube') + dedos('abre 30 500', '3-zoom') + dedos('cierra 30 500 pausa 300 cierra 20 400', '4-lejos') + dedos('toca 1 pausa 500 toca 2', '5-toques') +
        ['key:esc', 'sleep:0.3'], PUERTO + 1, mem='3072', timeout='300')
    Y = [int(v[2:]) for v in V if v.startswith('Y ')]; Z = [int(v[2:]) for v in V if v.startswith('Z ')]; print('  paginas:', Y[:3], '...', max(Y, default=0), '->', Y[-1:], 'zoom:', Z, 'ruedas:', [v for v in V if v.startswith('W ')][:6], len([v for v in V if v.startswith('W ')]), flush=True)
    bien(max(Y, default=0) > 150, f'firefox: dos dedos bajan la pagina ({max(Y, default=0)} puntos)'); bien(max(Z, default=0) >= 133, 'firefox: tres dedos la acercan'); bien(Z and Z[-1] <= 100, 'firefox: y la alejan'); bien('CLIC' in V and 'DERECHO' in V, 'firefox: un toque pulsa y con dos dedos es el boton derecho')
with concurrent.futures.ThreadPoolExecutor(2) as ex:
    for f in [ex.submit(globals()[q]) for q in que]: f.result()
print('panel: todo bien' if not fallos else f'panel: {len(fallos)} FALLOS'); sys.exit(bool(fallos))
