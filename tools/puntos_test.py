#!/usr/bin/env python3
"""Puntos de restauracion completos en un sistema en uso, con PIN, llavero, redes WiFi, contactos y ninos. Uso: puntos_test.py CARPETA
Crear un punto no puede fallar por los archivos privados, no los puede llevar dentro, y volver a el no puede borrar datos que el punto no conocia."""
import hashlib, os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from banco import *
import imgfs
S = os.path.abspath(sys.argv[1]); os.makedirs(S, exist_ok=True); sal = bytes(range(16)); h = hashlib.sha256(sal + b'2468').digest()
for _ in range(20000): h = hashlib.sha256(h + sal).digest()
D = {'ZUNZUN/LLAVERO.DAT': b'RULLAVE1' + bytes(range(200)), 'ZUNZUN/WIFI.TXT': b'red=casa\n', 'ZUNZUN/CONTACTOS.VCF': b'BEGIN:VCARD\nVERSION:3.0\nFN:Ana\nEND:VCARD\n', 'ZUNZUN/POLEN/FIREFOX.DAT': b'perfil', 'NINOS/DOCS/dibujo.txt': b'hola', 'DOCS/carta.txt': b'querida'}
img = disco(S, 'sis', dict(D, **{'ZUNZUN/SESION.TXT': f'pin={sal.hex()}:{h.hex()}\n'.encode()}), 'terminal_logo=0\n'); otro = os.path.join(S, 'otro.img')
subprocess.run([sys.executable, '-I', 'tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', 'build/INITRD.BIN', 'docs/LEEME.TXT', otro, '--disk-bytes', str(300 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(otro, 300 << 20)
# en el Terminal, despues de crear el punto: datos nuevos (de los que el punto no sabe nada), un documento nuevo y uno cambiado
rx, ry = 88, 76; X, BY = rx + 264, ry + 378
t = vm(S, 'puntos', img, ['wait:pantalla de inicio', 'sleep:1', 'type:2468', 'wait:escritorio listo', 'wait:vfs: /sys', 'sleep:1'] + M('restaurar') + ['sleep:1.5', 'shot:a', f'click:{rx + 60},{ry + 185}', 'sleep:0.6', 'shot:b', f'click:{X + 55},{BY + 15}', 'sleep:0.6', 'type:base\n', 'wait:restaurar: Punto creado', 'sleep:0.6', 'shot:c', 'key:alt-f4', 'sleep:0.6']
    + M('term') + ['sleep:1.5', 'type:mkdir /sys/ZUNZUN/NUEVO\n', 'type:echo cosa > /sys/ZUNZUN/NUEVO/UNO.TXT\n', 'type:echo cosa > /sys/ZUNZUN/MUSICA.TXT\n', 'type:echo cosa > /sys/ZUNZUN/POLEN/FIREFOX.D01\n', 'type:echo cosa > /sys/DOCS/nuevo.txt\n', 'type:echo otra > /sys/DOCS/carta.txt\n', 'type:rm /sys/ZUNZUN/CONTACTOS.VCF\n', 'sleep:1', 'shot:d', 'key:alt-f4', 'sleep:0.6']
    + M('restaurar') + ['sleep:1.5', f'click:{rx + 116},{ry + 237}', 'sleep:0.5', f'click:{X + 156},{ry + 98}', 'sleep:0.4', 'shot:e', f'click:{X + 227},{BY + 67}', 'sleep:0.6', 'type:RESTAURAR\n', 'wait:restaurar: Restaurado', 'sleep:1', 'shot:f'],
    4332, qemu=f'-device ich9-ahci,id=a -drive if=none,id=h1,format=raw,file={otro} -device ide-hd,drive=h1,bus=a.1')
def mira(im, r):
    try: return imgfs.get(im, r)
    except (KeyError, FileNotFoundError, SystemExit, OSError): return None
pto = [x for x in imgfs.ls(otro, 'ZUNZUN-PUNTOS')]; bien(len(pto) == 1, f'un punto en el otro disco: {pto}'); b = f'ZUNZUN-PUNTOS/{pto[0]}' if pto else ''
bien(mira(otro, b + '/files/DOCS/carta.txt') == D['DOCS/carta.txt'] and mira(otro, b + '/files/ZUNZUN/CONTACTOS.VCF') is not None and mira(otro, b + '/files/NINOS/DOCS/dibujo.txt') == b'hola', 'el punto lleva los documentos, los contactos y lo de los ninos')
bien(not any(mira(otro, f'{b}/files/ZUNZUN/{x}') for x in ('SESION.TXT', 'LLAVERO.DAT', 'WIFI.TXT')), 'el punto no lleva el PIN, el llavero ni las claves WiFi')
bien(all(mira(img, k) == v for k, v in D.items()), f'todo lo de antes esta como estaba: {[k for k, v in D.items() if mira(img, k) != v]}'); bien(mira(img, 'ZUNZUN/SESION.TXT') is not None, 'el PIN sigue')
bien(mira(img, 'ZUNZUN/MUSICA.TXT') is not None and mira(img, 'ZUNZUN/NUEVO/UNO.TXT') is not None, 'los datos que el punto no conocia se quedan')
bien(mira(img, 'ZUNZUN/POLEN/FIREFOX.D01') is None and mira(img, 'DOCS/nuevo.txt') is None, 'lo de despues, en lo que el punto si conocia, se quita'); fin('puntos_test')
