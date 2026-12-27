#!/usr/bin/env python3
"""El formato de memoria que ensenan los Mac al arrancar con la tecla Opcion. Lo usa actualizar_usb.py con MAC=1.

Una memoria normal lleva el reparto antiguo (MBR) y una particion FAT32. Muchos Mac la ofrecen como «EFI Boot», pero hay MacBook Pro
de 2009 que no. Con este formato lleva lo mismo que un disco de arranque de Apple:
  - reparto GUID (GPT), con su copia al final del disco;
  - la particion FAT32 de siempre, en el mismo sitio (sector 2048) y con todos sus archivos: solo pierde los ultimos sectores, vacios;
  - un volumen de Apple (HFS+) de 992 KB en el hueco que habia antes de ella, con nuestro cargador en
    System/Library/CoreServices/boot.efi y marcado como arranque. El cargador busca el sistema en la particion de al lado.
Los PC siguen arrancando: con UEFI, por EFI/BOOT/BOOTX64.EFI; con BIOS, por el sector 0, que carga la segunda parte del sector 34
porque el 1 es ahora el de la tabla GUID."""
import os, plistlib, struct, subprocess, sys, tempfile, uuid, zlib
SEC = 512; FAT0 = 2048; BIOS2 = 34; HFS0 = 64; HFSN = FAT0 - HFS0; COLA = 33
T_FAT = uuid.UUID('EBD0A0A2-B9E5-4433-87C0-68B6B72699C7'); T_HFS = uuid.UUID('48465300-0000-11AA-AA11-00306543ECAC')

def orden(*a):
    r = subprocess.run(a, capture_output=True, text=True)
    if r.returncode: raise RuntimeError(f'{a[0]}: {(r.stderr or r.stdout).strip()}')
    return r.stdout

def volumen(efi, version):
    """El volumen de Apple con el cargador: 992 KB."""
    with tempfile.TemporaryDirectory(prefix='ruflux-mac-') as t:
        img = os.path.join(t, 'v.img'); mnt = os.path.join(t, 'm'); os.mkdir(mnt)
        with open(img, 'wb') as f: f.truncate(HFSN * SEC)
        d = orden('hdiutil', 'attach', '-imagekey', 'diskimage-class=CRawDiskImage', '-nomount', img).split()[0]
        try:
            orden('newfs_hfs', '-v', 'Ru Flux', '-b', '4096', d); orden('diskutil', 'mount', 'nobrowse', '-mountPoint', mnt, d)
            c = os.path.join(mnt, 'System/Library/CoreServices'); os.makedirs(c)
            def pon(p, b):
                with open(os.path.join(mnt, p), 'wb') as f: f.write(b)
            pon('System/Library/CoreServices/boot.efi', efi)
            pon('System/Library/CoreServices/SystemVersion.plist', plistlib.dumps({'ProductName': 'Ru Flux', 'ProductVersion': version, 'ProductUserVisibleVersion': version, 'ProductBuildVersion': version}))
            pon('mach_kernel', b'Ru Flux: el sistema va en la particion ZUNZUN.\n'); pon('.metadata_never_index', b'')
            subprocess.run(['bless', '--folder', c, '--label', 'Ru Flux'], capture_output=True)      # el nombre que sale debajo del icono; sin el, arranca igual
            carpeta, archivo = os.stat(c).st_ino, os.stat(os.path.join(c, 'boot.efi')).st_ino
            for x in ('.fseventsd', '.Trashes', '.Spotlight-V100'): subprocess.run(['rm', '-rf', os.path.join(mnt, x)], capture_output=True)
            orden('diskutil', 'unmount', d)
        finally: subprocess.run(['hdiutil', 'detach', '-force', d], capture_output=True)
        b = bytearray(open(img, 'rb').read())
    # la marca de arranque: carpeta, archivo y carpeta de Mac OS X, en la cabecera del volumen y en su copia
    for k in (1024, len(b) - 1024):
        if b[k:k + 2] != b'H+': raise RuntimeError('el volumen de Apple no ha salido bien')
        struct.pack_into('>II', b, k + 80, carpeta, archivo); struct.pack_into('>I', b, k + 100, carpeta)
    if bytes(efi) not in bytes(b): raise RuntimeError('el cargador no ha quedado seguido')
    return bytes(b)

def tabla(sectores, fin_fat, disco, partes):
    """(MBR de proteccion sin codigo, cabecera, entradas, cola): las dos copias de la tabla GUID."""
    e = b''.join(t.bytes_le + u.bytes_le + struct.pack('<QQQ', a, b, 0) + n.encode('utf-16le').ljust(72, b'\0') for t, u, a, b, n in partes).ljust(128 * 128, b'\0')
    def cab(yo, otra, ent):
        h = struct.pack('<8sIIIIQQQQ16sQIII', b'EFI PART', 0x10000, 92, 0, 0, yo, otra, BIOS2, sectores - COLA - 1, disco.bytes_le, ent, 128, 128, zlib.crc32(e))
        return (h[:16] + struct.pack('<I', zlib.crc32(h)) + h[20:]).ljust(SEC, b'\0')
    mbr = b'\0\0\x02\0\xEE\xFF\xFF\xFF' + struct.pack('<II', 1, min(sectores - 1, 0xFFFFFFFF))
    return mbr, cab(1, sectores - 1, 2), e, e + cab(sectores - 1, 1, sectores - COLA)

def primero(viejo, boot, campos32, campos, sectores, vol):
    """El primer mega y los ultimos 33 sectores. campos: donde estan KERNEL.BIN e INITRD.BIN; viejo: el primer mega de antes."""
    if len(boot) > (HFS0 - BIOS2 + 1) * SEC: raise RuntimeError('el cargador de BIOS no cabe en su hueco')
    viejo_gpt = viejo[512:520] == b'EFI PART'
    ids = [uuid.UUID(bytes_le=viejo[512 + 56:512 + 72])] + [uuid.UUID(bytes_le=viejo[1024 + 128 * k + 16:1024 + 128 * k + 32]) for k in (0, 1)] if viejo_gpt else [uuid.uuid4() for _ in range(3)]
    mbr, cab, ent, cola = tabla(sectores, sectores - COLA - 1, ids[0], [(T_FAT, ids[1], FAT0, sectores - COLA - 1, 'ZUNZUN'), (T_HFS, ids[2], HFS0, FAT0 - 1, 'Ru Flux')])
    s = bytearray(FAT0 * SEC); s[:440] = boot[:440]; s[440:446] = viejo[440:446]; s[446:462] = mbr; s[510:512] = b'\x55\xAA'
    leer = b'\x10\0\x18\0\0\x7E\0\0' + struct.pack('<Q', 1)           # la orden de lectura de la segunda parte: 24 sectores desde el 1
    if s[:440].count(leer) != 1: raise RuntimeError('no se reconoce el cargador de BIOS')
    k = s.index(leer); struct.pack_into('<Q', s, k + 8, BIOS2)
    dos = bytearray(boot[512:]); struct.pack_into('<IIII', dos, 8, *campos); dos[24:40] = campos32
    s[512:1024] = cab; s[1024:1024 + len(ent)] = ent; s[BIOS2 * SEC:BIOS2 * SEC + len(dos)] = dos; s[HFS0 * SEC:] = vol
    return bytes(s), cola

def recorta(lee, sectores):
    """La particion FAT32 tiene que dejar libres los ultimos 33 sectores. Devuelve [(sector, contenido)] con lo que cambia (nada si ya los deja)."""
    v = bytearray(lee(FAT0, SEC)); n = struct.unpack_from('<I', v, 32)[0]; nuevo = sectores - COLA - FAT0
    if n <= nuevo: return []
    spc, res, fz = v[13], struct.unpack_from('<H', v, 14)[0], struct.unpack_from('<I', v, 36)[0]; copias = v[16]; bk = struct.unpack_from('<H', v, 50)[0]; fi = struct.unpack_from('<H', v, 48)[0]
    datos = res + copias * fz; antes, ahora = (n - datos) // spc, (nuevo - datos) // spc
    if ahora < 65525: raise RuntimeError('la particion se queda pequena para FAT32')
    f = struct.unpack(f'<{antes + 2}I', lee(FAT0 + res, (antes + 2) * 4))
    if any(x & 0x0FFFFFFF for x in f[ahora + 2:]): raise RuntimeError('hay archivos al final de la memoria: no se puede cambiar de formato sin moverlos')
    struct.pack_into('<I', v, 32, nuevo); r = [(FAT0, bytes(v)), (FAT0 + bk, bytes(v))]
    i = bytearray(lee(FAT0 + fi, SEC))
    if i[:4] == b'RRaA':
        libres = sum(1 for x in f[2:ahora + 2] if not x & 0x0FFFFFFF); sig = next((k for k in range(2, ahora + 2) if not f[k] & 0x0FFFFFFF), 0xFFFFFFFF)
        struct.pack_into('<II', i, 488, libres, sig); r += [(FAT0 + fi, bytes(i)), (FAT0 + bk + 1, bytes(i))]
    return r
