#!/usr/bin/env python3
"""El librillo del dialogo Imprimir: un texto de varias paginas sale en dos pasadas (anversos y, tras la pausa, dorsos), con cada pagina en su
mitad y su numero; desde la ultima hoja o desde la primera; tambien guardado en PDF, desde un PDF y en una impresora Samsung (QPDL).
Uso: librillo_test.py DIR"""
import glob, os, re, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
shutil.rmtree(out, ignore_errors=True); os.makedirs(out); img = out + '/disco.img'; shutil.copyfile('build/zunzun.img', img); mal = 0
def mira(que, ok, mas=''):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que + ('' if ok else f'   {mas}')); mal += not ok
# 330 lineas numeradas: 6 paginas
imgfs.put(img, {'ZUNZUN/IMPRESORAS.TXT': 'Falsa|ipp://10.0.2.2:8631/ipp/print|pdf|0|1|1|300|\nSamsung|socket://10.0.2.2:9100|qpdl|0|0|0|600|\nAgujas|socket://10.0.2.2:9100|txt|0|0|0|300|\n',
                'DOCS/largo.txt': '\n'.join(f'LINEA {i:03d} del documento largo' for i in range(1, 331)), 'DOCS/factura.pdf': open('tools/pruebas/pdf/factura.pdf', 'rb').read()})
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; f, i, n = 6, 2, 9; r = MH - 6 - n * 28; y0 = max(2, r) if r < 42 else min(42 + f * 28, r); fy = MY + 42 + 28 * f + 14; ay = MY + y0 + 28 * i + 14
DX, DY = 260, 150; MX = DX + 330; VX, VY = 330, 269   # el dialogo, su columna derecha y la ventana de dar la vuelta
def abre(k): return ['key:ctrl-p', f'waitcount:dialogo imprimir abierto|{k}', 'sleep:1']
def imprimir(k): return [f'click:{DX+695},{DY+475}', f'waitcount:librillo: a dar la vuelta|{k}', 'sleep:0.8']
LIB = [f'click:{MX+328},{DY+194+115}', 'sleep:1']; dorsos = lambda k: [f'click:{VX+620-110},{VY+262-27}', f'waitcount:[prueba] imprimir |{k}', 'sleep:1']
s = ['wait:escritorio listo', 'wait:vfs: /sys', 'wait:red: IP', 'sleep:1', 'click:50,782', 'sleep:0.6', f'move:100,{fy}', 'sleep:0.5', f'move:350,{ay}', 'sleep:0.3', f'click:350,{ay}', 'sleep:2', 'type:editor /sys/DOCS/largo.txt\\n', 'sleep:3']
s += abre(1) + [f'click:{DX+695},{DY+475}', 'waitcount:[prueba] imprimir |1', 'sleep:1']                                                    # 1: normal
s += abre(2) + LIB + ['shot:dialogo'] + imprimir(1) + ['shot:vuelta'] + dorsos(3)                                                                # 2 y 3: librillo
s += abre(3) + LIB + imprimir(2) + [f'click:{VX+411},{VY+105}', 'sleep:0.4'] + dorsos(5)                                                         # 4 y 5: desde la primera hoja
s += abre(4) + LIB + [f'click:{MX+183},{DY+194+217}', 'sleep:0.6', 'shot:sin-numero', f'click:{DX+760-324},{DY+475}', 'sleep:1', 'key:ctrl-a', 'type:/sys/DOCS/lib.pdf\\n', 'waitcount:pdf guardado|1', 'sleep:1']   # en PDF, con el numero del editor
s += abre(5) + LIB + imprimir(3) + ['key:esc', 'sleep:1']                                                                                        # 6: solo los anversos, y se deja
s += abre(6) + LIB + ['key:down', 'key:down', 'sleep:1', 'shot:agujas', 'key:up', 'sleep:1'] + LIB + [f'click:{MX+213},{DY+194+149}'] * 1 + ['sleep:0.5', f'click:{MX+213},{DY+194+149}', 'sleep:0.8', 'shot:desde-3'] + imprimir(4) + dorsos(8)   # 7 y 8: Samsung, desde la pagina 3
s += ['key:alt-f4', 'sleep:1', 'type:pdf /sys/DOCS/factura.pdf\\n', 'wait:pdf abierto', 'sleep:2'] + abre(7) + LIB + ['shot:pdf', f'click:{DX+695},{DY+475}', 'waitcount:[prueba] imprimir |9', 'sleep:2', 'shot:fin']                          # 9: un PDF de una hoja
fp = subprocess.Popen([sys.executable, '-I', 'tools/fake_printer.py', out + '/trabajos'], stdout=open(out + '/impresora.log', 'w')); time.sleep(1)
q = f'-nic user,model=e1000 -device usb-ehci,id=e -device usb-kbd,bus=e.0 -device usb-tablet,bus=e.0 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0'
try: r = subprocess.run([sys.executable, '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--out', out, '--timeout', '90', '--port', '4731', '--qemu', q] + s, capture_output=True, text=True)
finally: fp.kill()
mira('todos los pasos', r.returncode == 0, r.stdout[-400:]); t = open(out + '/serial-bios.log', errors='replace').read()
for m in ('PANICO', 'fallo de pagina', 'excepcion', 'Rust:'): mira(f'sin «{m}»', m not in t)
def paginas(d):   # de cada pagina, su ancho y sus textos: (x, y, tamano, texto)
    ob = {int(m[1]): m[2] for m in re.finditer(rb'(?s)(?:^|\n)(\d+) 0 obj\n(.*?)\nendobj', d)}; o = []
    kids = [int(x) for x in re.findall(rb'(\d+) 0 R', re.search(rb'/Kids \[(.*?)\]', ob[2])[1])]
    for k in kids:
        c = ob[int(re.search(rb'/Contents (\d+)', ob[k])[1])]
        o.append((float(re.search(rb'MediaBox \[0 0\s+([\d.]+)', ob[k])[1]), [(float(m[2]), float(m[3]), float(m[1]), m[4].decode('latin1')) for m in re.finditer(rb'/F\d ([\d.]+) Tf 1 0 0 1 ([\d.]+) ([\d.]+) Tm \((.*?)\) Tj', c)]))
    return o
def mitades(d):   # de cada cara, lo de la izquierda y lo de la derecha: (numero al pie, lineas)
    v = []
    for w, ts in paginas(d):
        for der in (0, 1):
            a = [x for x in ts if (x[0] >= w / 2) == bool(der)]; pie = [x[3] for x in a if x[3].isdigit()]; v.append((int(pie[0]) if len(pie) == 1 else 0 if not pie else -1, [x[3] for x in a if x[3].startswith('LINEA')]))
            if a: mira_dentro.append(max(x[0] + len(x[3]) * 0.6 * x[2] for x in a) <= w / 2 * (der + 1) + 1 and min(x[1] for x in a) >= 12)
    return [(v[i], v[i + 1]) for i in range(0, len(v), 2)]
tr = lambda k: open((glob.glob(f'{out}/trabajos/trabajo-{k:02d}.*') + ['/dev/null'])[0], 'rb').read(); mira_dentro = []
P = [[x[3] for x in ts if x[3].startswith('LINEA')] for _, ts in paginas(tr(1))]; n = len(P); hojas = (n + 3) // 4; mira(f'el documento tiene varias paginas ({n})', n >= 5 and sum(map(len, P)) == 330)
pag = lambda k: (k, P[k - 1]) if k <= n else (0, [])
an = [(pag(4 * hojas - 2 * h), pag(2 * h + 1)) for h in range(hojas)]; do = [(pag(2 * h + 2), pag(4 * hojas - 2 * h - 1)) for h in range(hojas)]
mira('anversos: cada pagina en su mitad y con su numero', mitades(tr(2)) == an); mira('dorsos, desde la ultima hoja', mitades(tr(3)) == do[::-1])
mira('anversos otra vez', mitades(tr(4)) == an); mira('dorsos, desde la primera hoja', mitades(tr(5)) == do)
mira('en PDF van anverso y dorso seguidos', mitades(imgfs.get(img, 'DOCS/lib.pdf') or tr(1)) == [c for h in range(hojas) for c in (an[h], do[h])])
mira('nada se sale de su mitad', all(mira_dentro) and len(mira_dentro) > 10); mira('al cancelar se quedan solo los anversos', mitades(tr(6)) == an)
mira('la orden de las hojas se recuerda', 'librillo_orden=primera' in (imgfs.get(img, 'ZUNZUN/AJUSTES.TXT') or b'').decode('latin1').replace(' ', ''))
for k, c in ((7, 1), (8, 1)): mira(f'Samsung, pasada {k - 6}', b'QPDL' in tr(k)[:400], tr(k)[:100])
for k in (7, 8): subprocess.run([sys.executable, '-I', 'tools/qpdl2png.py', (glob.glob(f'{out}/trabajos/trabajo-{k:02d}.*') + ['/dev/null'])[0], f'{out}/samsung-{k - 6}'], capture_output=True)
mira('Samsung: una hoja por pasada (paginas 3 a 6)', [len(glob.glob(f'{out}/samsung-{k}-*.png')) for k in (1, 2)] == [1, 1])
mira('un PDF de una pagina no pide dar la vuelta', tr(9).count(b'/Type /Page ') == 1 and t.count('a dar la vuelta') == 4, (tr(9).count(b'/Type /Page '), t.count('a dar la vuelta')))
sys.exit(mal > 0)
