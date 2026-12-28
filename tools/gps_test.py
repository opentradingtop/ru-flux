#!/usr/bin/env python3
"""GPS por USB, con un receptor de mentira (tools/fake_gps.py) en el puerto serie USB de QEMU: el programa GPS, la orden serie del
Terminal, desenchufarlo y volverlo a enchufar; y en Firefox (si esta build/polen/FIREFOX.ZPK) una pagina que lo lee por el puerto serie (Web
Serial), otra vez tras desenchufarlo, y la ubicacion, que sale del GPS. Uso: gps_test.py DIR"""
import os, re, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import fake_gps
out = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.makedirs(out, exist_ok=True); mal = 0; P = 8731
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que, flush=True); mal += not ok
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2
def M(i, f=6, n=9): r = MH - 6 - n * 28; y0 = max(2, r) if r < 42 else min(42 + f * 28, r); fy = MY + 42 + 28 * f + 14; ay = MY + y0 + 28 * i + 14; return ['click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:245,{fy}', 'sleep:0.3', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:1']
g = subprocess.Popen([sys.executable, '-I', 'tools/fake_gps.py', str(P), '25'])
for mando in ('qemu-xhci', 'usb-ehci', 'piix3-usb-uhci'):
    if mando == 'usb-ehci': continue   # el puerto serie de QEMU es de velocidad plena: en el USB 2 solo va detras de un USB 1
    o = os.path.join(out, mando); t0 = time.time()
    q = f'-device {mando},id=x -device usb-tablet,bus=x.0 -chardev socket,id=g,host=127.0.0.1,port={P},reconnect-ms=500'
    s = ['wait:escritorio listo', 'wait:HID puntero', 'sleep:1', *M(7), 'wait:gps: puertos false', 'shot:sin', 'hmp:device_add usb-serial,id=s1,chardev=g,bus=x.0', 'wait:puerto serie ttyUSB0', 'wait:receptor true (ttyUSB0)', 'sleep:1.5', 'shot:buscando',
         'wait:posicion Completo', 'sleep:2.5', 'shot:fijo', 'click:200,512', 'wait:posicion copiada', 'shot:copiada', 'hmp:device_del s1', 'waitcount:gps: puertos false|2', 'sleep:1', 'shot:quitado', 'hmp:device_add usb-serial,id=s2,chardev=g,bus=x.0', 'waitcount:posicion Completo|2', 'key:esc', 'sleep:1',
         *M(2), 'type:serie\\n', 'wait:puertos serie: 1', 'type:serie ttyUSB0 9600\\n', 'sleep:4', 'shot:terminal', 'key:esc', 'wait:[prueba] serie: ', 'key:alt-f4', 'sleep:1']
    r = subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--abs', '--out', o, '--timeout', '60', '--port', '4713', '--qemu', q] + s, stdout=open(o + '.txt', 'w'))
    t = open(os.path.join(o, 'serial-bios.log'), errors='replace').read(); mira(f'{mando}: buscar, encontrar, desenchufar y volver a enchufar', r == 0 and 'PANICO' not in t and 'Rust: pan' not in t)
    v = re.findall(r'posicion Completo: ([-0-9.]+), ([-0-9.]+)', t); la, lo = map(float, v[0]) if v else (0, 0); a, b = fake_gps.donde(t0 - t0 + 30)
    mira(f'{mando}: la posicion es la del receptor ({la}, {lo})', abs(la - a) < 0.002 and abs(lo - b) < 0.01)
    n = re.findall(r'\[prueba\] serie: (\d+) bytes', t); mira(f'{mando}: el Terminal ve las frases ({n} bytes)', bool(n) and int(n[0]) > 1000); mira(f'{mando}: los programas acaban bien', len(re.findall(r'\((?:gps|term)\) termino: 0', t)) == 2)
g.kill()

# la pagina cambia de color con lo que va pasando, y eso se mira en la captura: el fondo con la ubicacion, y abajo a la izquierda con el puerto serie
PAGINA = '''<!doctype html><meta charset="utf-8"><title>GPS</title><body style="background:#ffffff"><button id="b" style="font-size:24px;padding:20px 40px">Conectar</button> <button id="l" style="font-size:24px;padding:20px 40px">Lugar</button><pre id="o"></pre><div id="s" style="position:fixed;left:0;bottom:0;width:50%%;height:25%%"></div><script>
const di = (t, c) => { o.textContent = t + '\\n' + o.textContent.slice(0, 900); if (c) (t.startsWith('lugar') || t.startsWith('sin') ? document.body : s).style.background = c; }; let port, vez = 0, n;
// el bucle de casi todas las paginas: si el sistema no avisa bien de que el puerto se ha ido, no acaba nunca
async function lee() { let t = '', d = new TextDecoder(); n = 0; vez++; while (port && port.readable) { const r = port.readable.getReader(); try { for (;;) { const x = await r.read(); if (x.done) break; t += d.decode(x.value); let k; while ((k = t.indexOf('\\n')) >= 0) { const f = t.slice(0, k); t = t.slice(k + 1);
  if (/^.GPRMC,[0-9.]+,A,5332/.test(f) && ++n == 3) di('frases ' + vez + ': ' + f, vez == 1 ? '#22aa44' : '#aa22aa'); } } } catch (e) {} finally { r.releaseLock(); } } }
b.onclick = async () => { try { port = await navigator.serial.requestPort(); await port.open({ baudRate: 9600 }); lee(); } catch (e) { di('' + e, '#ff0000'); } };
navigator.serial.addEventListener('disconnect', () => di('desconectado', '#ffaa00')); navigator.serial.addEventListener('connect', async e => { port = e.target; await port.open({ baudRate: 9600 }); lee(); });
l.onclick = () => navigator.geolocation.watchPosition(p => { const c = p.coords; di('lugar ' + c.latitude + ' ' + c.longitude + ' ' + c.speed + ' ' + c.accuracy, Math.abs(c.latitude - %f) < 0.01 && Math.abs(c.longitude - %f) < 0.05 && c.speed > 2 && c.accuracy < 10 ? '#2244cc' : '#ff0000'); }, e => di('sin lugar ' + e.message, '#888888'));
</script>''' % (fake_gps.LAT, fake_gps.LON)
if os.path.exists('build/polen/FIREFOX.ZPK'):
    from abrir_test import disco, pixel; import imgfs
    o = os.path.join(out, 'ff'); img = disco('gps'); imgfs.put(img, {'DOCS/gps.html': PAGINA}); g = subprocess.Popen([sys.executable, '-I', 'tools/fake_gps.py', str(P)])
    q = f'-device qemu-xhci,id=x -device usb-tablet,bus=x.0 -chardev socket,id=g,host=127.0.0.1,port={P},reconnect-ms=500'
    B, L = 'click:105,155', 'click:282,155'   # los dos botones; Permitir sale un poco mas abajo, segun cuantos iconos haya delante
    s = ['wait:escritorio listo', 'wait:HID puntero', 'sleep:1', *M(2, 6, 10), 'sleep:1', 'type:polen /sys/DOCS/gps.html\\n', 'wait:js: abierta GPS', 'sleep:8', 'click:590,470', 'sleep:3', L, 'sleep:5', 'click:618,230', 'wait:no hay GPS', 'sleep:6', 'shot:nada',
         'hmp:device_add usb-serial,id=s1,chardev=g,bus=x.0', 'wait:el GPS da la posicion', 'sleep:4', 'shot:lugar', B, 'sleep:5', 'shot:pregunta', 'click:655,238', 'sleep:6', 'shot:serie', 'hmp:device_del s1', 'sleep:4', 'shot:quitado', 'hmp:device_add usb-serial,id=s2,chardev=g,bus=x.0', 'sleep:7', 'shot:otra', 'sleep:1']
    r = subprocess.call([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--abs', '--img', img, '--mem', '3072', '--out', o, '--timeout', '200', '--port', '4713', '--qemu', q] + s, stdout=open(o + '.txt', 'w')); g.kill()
    t = open(os.path.join(o, 'serial-bios.log'), errors='replace').read(); mira('Firefox: pasos', r == 0 and 'PANICO' not in t)
    def ve(n, que, lugar, serie): v = ['%02x%02x%02x' % pixel(os.path.join(o, n + '.png'), x, 700) if os.path.exists(os.path.join(o, n + '.png')) else '' for x in (1000, 300)]; mira('Firefox: ' + que, v == [lugar, serie or lugar])
    ve('nada', 'sin GPS, la pagina lo sabe', '888888', ''); ve('lugar', 'al enchufarlo, la ubicacion sale del GPS', '2244cc', ''); ve('serie', 'y a la vez lo lee por el puerto serie', '2244cc', '22aa44')
    ve('quitado', 'al desenchufarlo la pagina se entera y no se atasca', '888888', 'ffaa00'); ve('otra', 'al volver a enchufarlo sigue', '2244cc', 'aa22aa')
sys.exit(mal > 0)
