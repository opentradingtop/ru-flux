#!/usr/bin/env python3
"""Prueba del WiFi con el aire de mentira (rust/wifi/simulada.rs): QEMU no tiene tarjeta WiFi; la memoria lleva
ZUNZUN/WIFI-SIMULADA.TXT y el nucleo crea una tarjeta simulada con tres redes (WPA2, abierta y WEP). Sin cable de red.
  A) la lista en la ventana de Red; contrasena mala (aviso); la buena: entra, pide direccion por DHCP y recuerda la red.
     WIFI.TXT lleva el nombre y la clave de la red, nunca la contrasena;
  B) al arrancar entra sola en la red recordada; se olvida (y se sale); se entra en la abierta.
  C) solo si RU_FIRMWARE_WIFI dice donde esta el archivo de Intel (no va en el proyecto): el disco del sistema lleva un
     archivo cambiado, que no se usa por su huella, y el bueno se encuentra en otra memoria USB.
Uso: wifi_test.py DIR_SALIDA DIR_DISCOS"""
import os, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import imgfs
out, K = sys.argv[1], sys.argv[2]; os.makedirs(out, exist_ok=True); os.makedirs(K, exist_ok=True)
ok = True
img = os.path.join(K, 'wifi.img'); shutil.copy('build/zunzun.img', img); imgfs.put(img, {'ZUNZUN/WIFI-SIMULADA.TXT': 'tres redes\n'})
CASA, CLAVE = 'Casa de pruebas', 'contrasena-de-prueba'   # las de rust/wifi/simulada.rs
def run(name, steps, timeout=100, img=img, otro=''):
    q = f'-nic none -device usb-ehci,id=e -device usb-kbd,bus=e.0 -device usb-tablet,bus=e.0 -drive if=none,id=st,format=raw,file={img} -device usb-storage,bus=e.0,drive=st,bootindex=0'
    if otro: q += f' -drive if=none,id=st2,format=raw,file={otro} -device usb-storage,bus=e.0,drive=st2,bootindex=1'
    o = os.path.join(out, name)
    with open(o + '.txt', 'w') as f:
        r = subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', 'bios', '--no-disk', '--abs', '--out', o, '--timeout', str(timeout), '--port', '4681', '--qemu', q] + steps, stdout=f)
    if r: print(f'FALLO: arranque {name} (mira {o}.txt)')
    return r == 0, open(os.path.join(o, 'serial-bios.log'), errors='replace').read()
def en(que, nombre): return 'clicklog:\\[prueba\\] wifi ' + que + ' ' + nombre + ' @(\\d+),(\\d+)'
def falta(log, marcas, que):
    global ok
    for m in marcas:
        if m not in log: print(f'FALLO {que}: falta {m!r}'); ok = False
BOOT = ['wait:escritorio listo', 'wait:wifi: simulada', 'wait:red: wlan0', 'sleep:2']
RED = ['click:957,782', 'wait:[prueba] ventana de red']

# A) lista, contrasena mala, la buena
A = BOOT + RED + ['wait:[prueba] wifi fila Vecino antiguo', 'sleep:0.6', 'shot:a-lista',
     en('fila', CASA), 'waitcount:[prueba] wifi clave ' + CASA + '|1', 'sleep:0.4', 'type:mala-de-prueba-1', 'sleep:0.4', 'shot:a-clave', 'key:ret',
     'wait:wifi: conectando', 'wait:no es correcta)', 'sleep:1.7', 'shot:a-mala',
     en('fila', CASA), 'waitcount:[prueba] wifi clave ' + CASA + '|2', 'sleep:0.4', 'type:' + CLAVE + '\\n',
     'wait:wifi: conectada', 'wait:red: IP 192.168.50.20', 'wait:la puerta de enlace contesta', 'wait:[prueba] wifi conectada', 'sleep:2', 'shot:a-conectada', 'key:esc', 'sleep:1.5']
bien, log = run('a', A)
ok &= bien
falta(log, ['red: wlan0 (WiFi simulada)', 'wifi: sin conectar (la contrase', 'wifi: comprobando la contrase', '[prueba] wifi orden 3'], 'A')
t = imgfs.get(img, 'ZUNZUN/WIFI.TXT')
t = t.decode(errors='replace') if isinstance(t, (bytes, bytearray)) else (t or '')
lineas = [l.split(' ') for l in t.splitlines()]
if len(lineas) != 1 or lineas[0][:2] != ['red', CASA.encode().hex()] or len(lineas[0][2]) != 64: print('FALLO: WIFI.TXT no recuerda la red:', lineas); ok = False
if CLAVE in t or CLAVE.encode().hex() in t or 'mala-de-prueba' in t: print('FALLO: WIFI.TXT lleva la contrasena'); ok = False

# B) entra sola, se olvida, la abierta
B = BOOT + ['wait:wifi: red recordada a la vista', 'wait:wifi: conectada', 'wait:red: IP 192.168.50.20', 'sleep:1'] + RED + [
     'wait:[prueba] wifi fila ' + CASA, 'sleep:0.4', en('fila', CASA), 'wait:[prueba] wifi olvidar ' + CASA, 'sleep:0.4', 'shot:b-conectada', en('olvidar', CASA),
     'wait:wifi: red olvidada', 'sleep:1', en('fila', 'Cafeteria'), 'wait:[prueba] wifi conectar Cafeteria', 'sleep:0.4', en('conectar', 'Cafeteria'),
     'wait:red: IP 10.9.0.20', 'sleep:2', 'shot:b-abierta', 'key:esc', 'sleep:1.5']
bien, log = run('b', B)
ok &= bien
i, j = log.find('red recordada a la vista'), log.find('[prueba] wifi orden 3')
if i < 0 or (0 <= j < i): print('FALLO: B no entro sola en la red recordada'); ok = False
t = imgfs.get(img, 'ZUNZUN/WIFI.TXT')
t = t.decode(errors='replace') if isinstance(t, (bytes, bytearray)) else (t or '')
if CASA.encode().hex() in t or ('red ' + b'Cafeteria'.hex() + ' -') not in t: print('FALLO: WIFI.TXT despues de olvidar:', t.splitlines()); ok = False

# C) el archivo de Intel: el del disco del sistema esta cambiado (no se usa) y el bueno esta en otra memoria
fw = os.environ.get('RU_FIRMWARE_WIFI', '')
if fw and os.path.exists(fw):
    FW = 'ZUNZUN/FIRMWARE/iwlwifi-6000g2a-6.ucode'
    s1, s2 = os.path.join(K, 'wifi-fw-sys.img'), os.path.join(K, 'wifi-fw-usb.img')
    shutil.copy('build/zunzun.img', s1); shutil.copy('build/zunzun.img', s2)
    imgfs.put(s1, {'ZUNZUN/WIFI-SIMULADA.TXT': 'firmware\n', FW: b'esto no es el archivo de Intel\n' * 200})
    imgfs.put(s2, {FW: open(fw, 'rb').read()})
    bien, log = run('c', ['wait:escritorio listo', 'wait:wifi: prueba del archivo de Intel', 'sleep:1'], img=s1, otro=s2)
    ok &= bien
    falta(log, ['no es el archivo de Intel 18.168.6.1', 'wifi: el programa de la tarjeta est', 'wifi: prueba del archivo de Intel: bien (677296 bytes)'], 'C')
    os.remove(s1); os.remove(s2)
else:
    print('wifi: sin RU_FIRMWARE_WIFI, no se prueba la busqueda del archivo de Intel')
print('wifi: bien' if ok else 'wifi: FALLO')
sys.exit(0 if ok else 1)
