#!/usr/bin/env python3
"""Fecha y hora en QEMU, con servidores de hora de mentira. Medio minuto.  tools/hora_test.py CARPETA   (PUERTO=4300, MODO=uefi, NUCLEOS=1 delante)
Las cuentas estan en tools/pruebas/hora/prueba.sh; aqui, el sistema entero: el reloj del equipo, el escritorio que pide la hora solo, Configuracion y el Terminal."""
import concurrent.futures, datetime, os, re, socket, struct, sys, threading, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
out = os.path.abspath(sys.argv[1]); P = int(os.environ.get('PUERTO', '4300')); U = datetime.timezone.utc
def servidor(hora):   # da la hora que se le diga, contando desde que se enciende; se queja si la peticion lleva la hora del equipo
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.bind(('127.0.0.1', 0)); t0 = time.time(); vistas = []
    def va():
        while True:
            d, de = s.recvfrom(200); vistas.append(d); x = hora.timestamp() + time.time() - t0 + 2208988800; q = struct.pack('>II', int(x) & 0xFFFFFFFF, int(x % 1 * 2 ** 32))
            s.sendto(bytes([0x24, 1, 0, 0xEC]) + bytes(8) + b'PRUE' + q + d[40:48] + q + q, de)
    threading.Thread(target=va, daemon=True).start(); return s.getsockname()[1], vistas
def local(t): return [datetime.datetime(*map(int, x)) for x in re.findall(r'hora de Internet: .*ahora (\d+)-(\d+)-(\d+) (\d+):(\d+):(\d+)', t)]
def cerca(a, b, s=90): return bool(a) and abs((a - b).total_seconds()) < s
def una(nombre, k, rtc, ajustes, pasos, hora): p, v = servidor(hora); img = disco(out, nombre, ajustes=ajustes + f'horaserv=10.0.2.2:{p}\n'); return vm(out, nombre, img, INI + pasos, P + k, qemu=f'-rtc base={rtc} -nic user,model=e1000'), v
def sola():   # el reloj del equipo sin pila (2000) y la hora de Internet puesta: el escritorio la pide solo al haber red
    t, v = una('sola', 0, '2000-01-01T00:00:00', 'horared=1\nzona=Europe/Madrid\n', ['wait:hora de Internet:', 'sleep:1', 'shot:barra'], datetime.datetime(2027, 7, 1, 10, 0, tzinfo=U))
    bien(cerca(next(iter(local(t)), None), datetime.datetime(2027, 7, 1, 12, 0)), 'sola: hora de Madrid en verano, pedida por el escritorio'); bien(v and v[0][:1] == b'\x23' and v[0][1:40] == bytes(39), 'sola: la peticion no dice nada del equipo'); bien('guardia pregunta: hora' not in t, 'sola: no hace falta dar permiso otra vez')
def config():   # nada de Internet hasta que se pide; al pedirla se ve que el reloj del equipo lleva la hora universal. Despues, otra zona y sin horario de verano
    C = ['type:config fecha\n', 'sleep:2.5']
    t, v = una('config', 1, '2027-07-01T10:00:00', 'zona=Europe/Madrid\n', TERM + C + ['shot:1-config', 'key:alt-f4', 'sleep:0.5', 'type:hora\n', 'wait:hora de Internet:', 'type:fecha\n', 'sleep:1', 'shot:2-fecha'] + C +
        ['shot:3-config', 'click:882,299', 'sleep:0.8', 'type:CANÁR'.replace('Á', 'A'), 'sleep:0.5', 'shot:4-zonas', 'key:ret', 'wait:fecha: zona 1', 'sleep:0.6', 'shot:5-canarias', 'click:950,421', 'wait:fecha: verano 0', 'sleep:0.6', 'shot:6-sin-verano'], datetime.datetime(2027, 7, 1, 10, 0, tzinfo=U))
    bien(cerca(next(iter(local(t)), None), datetime.datetime(2027, 7, 1, 12, 0)) and 'base 0' in t, 'config: se da cuenta de que el reloj lleva la hora universal'); a = imgfs.get(out + '/config.img', 'ZUNZUN/AJUSTES.TXT').decode(); bien('zona=Atlantic/Canary' in a and 'verano=0' in a and 'zonaauto=0' in a, 'config: la zona elegida y sin horario de verano, guardados')
with concurrent.futures.ThreadPoolExecutor(2) as ej: [f.result() for f in [ej.submit(sola), ej.submit(config)]]
fin('hora')
