#!/usr/bin/env python3
"""LUMEN en QEMU con un archivo de mas de 4 GB en un disco exFAT: el modelo diminuto de expertos, con un hueco de 4,5 GB entre medias. Tiene que
decir lo mismo que en el Mac. Usa unos 5 GB de disco y otros tantos de memoria: no va en la regresion. Necesita macOS (hdiutil) y build/zunzun.img.
  tools/pruebas/modelo/grande.py CARPETA   (la que dejo tools/local_test.py: de ahi salen expertos.gguf y charla)      PUERTO=4830 delante"""
import os, re, struct, subprocess, sys, time
d = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../..')); sys.path.insert(0, 'tools'); import imgfs
PUERTO = os.environ.get('PUERTO', '4830'); HUECO = 4608 << 20; PY = [sys.executable, '-I']; t0 = time.time()
def estira(de, a):
    """La segunda mitad de las matrices, 4,5 GB mas alla."""
    b = open(de, 'rb').read(); p = 24; u32 = lambda: struct.unpack_from('<I', b, p)[0]; u64 = lambda: struct.unpack_from('<Q', b, p)[0]; n, c = struct.unpack_from('<QQ', b, 8); T = {0: 1, 1: 1, 2: 2, 3: 2, 4: 4, 5: 4, 6: 4, 7: 1, 10: 8, 11: 8, 12: 8}
    def valor(t):
        nonlocal p
        if t == 8: p += 8 + u64()
        elif t == 9:
            k = u32(); p += 4; m = u64(); p += 8
            for _ in range(m): valor(k)
        else: p += T[t]
    alin = 32
    for _ in range(c):
        m = u64(); clave = b[p + 8:p + 8 + m]; p += 8 + m; t = u32(); p += 4
        if clave == b'general.alignment': alin = u32()
        valor(t)
    O = []
    for _ in range(n): p += 8 + u64(); p += 4 + 8 * u32() + 4; O.append((p, u64())); p += 8
    ini = (p + alin - 1) // alin * alin; corte = sorted(o for _, o in O)[n // 2]; cab = bytearray(b[:ini])
    for q, o in O:
        if o >= corte: struct.pack_into('<Q', cab, q, o + HUECO)
    with open(a, 'wb') as f: f.write(cab + b[ini:ini + corte]); f.seek(ini + corte + HUECO); f.write(b[ini + corte:])
    return os.path.getsize(a)
def huella(m):
    h = 2166136261
    for x in subprocess.run([d + '/charla', m, 'di', 'Hola', '40'], capture_output=True, check=True).stdout: h = (h ^ x) * 16777619 & 0xffffffff
    return f'{h:08x}'
ns = {}; s = open('tools/polen_test.py', encoding='utf8').read(); exec(s[s.index('FAM = '):s.index('def vm(')], ns); img, ex, disp = d + '/g.img', d + '/ex.img', ''
try:
    with open(ex, 'wb') as f: f.truncate(HUECO + (200 << 20))
    disp = subprocess.run(['hdiutil', 'attach', '-nomount', '-imagekey', 'diskimage-class=CRawDiskImage', ex], capture_output=True, text=True, check=True).stdout.split()[0]
    subprocess.run(['newfs_exfat', '-v', 'GRANDE', disp.replace('/disk', '/rdisk')], check=True, stdout=subprocess.DEVNULL); punto = d + '/monta'; os.makedirs(punto, exist_ok=True); subprocess.run(['diskutil', 'mount', '-mountPoint', punto, disp], check=True, stdout=subprocess.DEVNULL)
    os.makedirs(punto + '/MODELOS'); n = estira(d + '/expertos.gguf', punto + '/MODELOS/Grande.gguf'); H = huella(punto + '/MODELOS/Grande.gguf'); print(f'{n} bytes; en el Mac dice {H} (sin estirar, {huella(d + "/expertos.gguf")}); {time.time() - t0:.0f} s', flush=True)
    subprocess.run(['hdiutil', 'detach', disp], check=True, stdout=subprocess.DEVNULL); disp = ''
    subprocess.run(PY + ['tools/mkimage.py', 'build/boot.bin', 'build/BOOTX64.EFI', 'build/KERNEL.BIN', 'build/INITRD.BIN', 'docs/LEEME.TXT', img, '--disk-bytes', str(400 << 20)], check=True, stdout=subprocess.DEVNULL); os.truncate(img, 400 << 20)
    imgfs.put(img, {'ZUNZUN/LUMEN.TXT': 'proveedor=3\ntemperatura=0\nmax_tokens=40\nen_vivo=1\nlateral=1\n'})
    r = subprocess.run(PY + ['tools/vm.py', '--mode', 'bios', '--img', img, '--out', d, '--mem', '6144', '--timeout', '60', '--port', PUERTO, f'--qemu=-smp 4 -device ich9-ahci,id=g -drive if=none,id=gr,format=raw,file={ex} -device ide-hd,drive=gr,bus=g.0'] + ns['INI'] + ns['TERM'] +
        ['type:lumen\n', 'wait:lumen listo', 'sleep:1', 'key:ctrl-l', 'wait:nucleos', 'sleep:2', 'shot:grande-lista', 'key:ret', 'wait:lumen modelo local', 'sleep:0.5', 'type:Hola\n', 'wait:lumen respuesta', 'sleep:1', 'shot:grande'], capture_output=True, text=True)
    t = open(d + '/serial-bios.log', errors='replace').read(); print('\n'.join(re.findall(r'\[prueba\] lumen.*', t))); bien = not r.returncode and 'PANICO' not in t and f'huella {H}' in t
    print(('ok' if bien else 'FALLO: ' + (r.stdout + r.stderr)[-400:]) + f' archivo de mas de 4 GB en exFAT; {time.time() - t0:.0f} s')
finally:
    if disp: subprocess.run(['hdiutil', 'detach', '-force', disp], stdout=subprocess.DEVNULL)
    for x in (img, ex): os.path.exists(x) and os.remove(x)
sys.exit(not bien)
