#!/usr/bin/env python3
"""USB en Rust: con cada tipo de controlador, arranca desde una memoria USB con teclado y raton USB, copia un archivo grande a otra
memoria, la desenchufa en reposo y a mitad de una copia, la vuelve a enchufar y comprueba desde el Mac que lo copiado es identico.
Uso: usb_test.py DIR [xhci ehci uhci ohci nec]     (MODO=uefi: arranca por EFI. Hace falta con RU_EHCI_TARDON, que la BIOS de QEMU no sabe tratar)"""
import hashlib, os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import imgfs
out = os.path.abspath(sys.argv[1]); os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')); os.makedirs(out, exist_ok=True)
MANDOS = {'xhci': '-device qemu-xhci,id=x', 'nec': '-device nec-usb-xhci,id=x', 'ehci': '-device usb-ehci,id=x', 'uhci': '-device piix3-usb-uhci,id=x -device piix3-usb-uhci,id=y', 'ohci': '-device pci-ohci,id=x,num-ports=6'}
MH = 42 + 10 * 28 + 14; MY = 800 - 36 - MH - 2; F, I, N = 6, 2, 9; Y0 = max(42, min(42 + F * 28, MH - 6 - N * 28)); AY = MY + Y0 + 28 * I + 14; FY = MY + 42 + 28 * F + 14
TERMINAL = ['click:50,782', 'sleep:0.6', f'move:100,{FY}', 'sleep:0.5', f'move:350,{AY}', 'sleep:0.3', f'click:350,{AY}', 'sleep:1.5']
MODO = os.environ.get('MODO', 'bios'); GRANDE = 'ZUNZUN/INITRD.BIN'; mal = 0
def mira(que, ok):
    global mal; print(('bien: ' if ok else 'FALLO: ') + que, flush=True); mal += not ok
def pen(f):
    """Una memoria de 96 MB en FAT32, sin particiones."""
    with open(f, 'wb') as a: a.truncate(96 << 20)
    d = subprocess.run(['hdiutil', 'attach', '-nomount', '-imagekey', 'diskimage-class=CRawDiskImage', f], capture_output=True, text=True).stdout.split()[0]
    subprocess.run(['newfs_msdos', '-F', '32', '-v', 'PEN', d.replace('/dev/disk', '/dev/rdisk')], capture_output=True, check=True); subprocess.run(['hdiutil', 'detach', d], capture_output=True)
def dentro(f, n):
    d, m = imgfs._attach(f, True)
    try: p = os.path.join(m, n); return open(p, 'rb').read() if os.path.exists(p) else None
    finally: subprocess.run(['hdiutil', 'detach', d], capture_output=True)
for nombre in sys.argv[2:] or MANDOS:
    o = os.path.join(out, nombre); os.makedirs(o, exist_ok=True); st, pe = os.path.join(o, 'sistema.img'), os.path.join(o, 'pen.img'); shutil.copy('build/zunzun.img', st); pen(pe)
    original = imgfs.get(st, GRANDE); b2 = 'y.0' if nombre == 'uhci' else 'x.0'
    q = (f'{MANDOS[nombre]} -device usb-kbd,bus={b2} -device usb-tablet,bus={b2} -drive if=none,id=st,format=raw,file={st} -device usb-storage,bus=x.0,drive=st,bootindex=0 '
         f'-blockdev driver=raw,node-name=pe,file.driver=file,file.filename={pe} -device usb-storage,id=p1,bus=x.0,drive=pe')
    pausa = {'uhci': 110, 'ohci': 80, 'ehci': 40}.get(nombre, 8)   # QEMU emula el USB 2 a 1 MB/s
    s = ['wait:vfs: /sys', 'wait:HID teclado', 'wait:HID puntero', 'wait:escritorio listo', 'wait:disco usb1', 'sleep:2', *TERMINAL,
         'type:desbloquear /usb1\\n', f'type:cp /sys/{GRANDE} /usb1/A.IMG\\n', 'sleep:0.5', 'type:df\\n', f'sleep:{pausa}', 'shot:copia',
         'hmp:device_del p1', 'wait:disco retirado: usb1', 'sleep:2', f'hmp:device_add usb-storage,id=p2,bus=x.0,drive=pe', 'wait:disco usb2', 'sleep:1',
         'type:desbloquear /usb2\\n', f'type:cp /sys/{GRANDE} /usb2/B.IMG\\n', f'sleep:{0.3 if pausa == 8 else 4}', 'hmp:device_del p2', 'wait:disco retirado: usb2', 'sleep:3', 'shot:quitada',
         f'hmp:device_add usb-storage,id=p3,bus=x.0,drive=pe', 'wait:disco usb3', 'sleep:1', 'type:desbloquear /usb3\\n', f'type:cp /sys/{GRANDE} /usb3/C.IMG\\n', f'sleep:{pausa}', 'type:ls /usb3\\n', 'sleep:1.5', 'shot:final']
    subprocess.call(['python3', '-I', 'tools/vm.py', '--mode', MODO, '--abs', '--no-disk', '--out', o, '--timeout', '60', '--port', os.environ.get('PUERTO', '4711'), '--qemu', q] + s, stdout=open(os.path.join(o, 'pasos.txt'), 'w'))
    t = open(os.path.join(o, f'serial-{MODO}.log'), errors='replace').read(); pasos = open(os.path.join(o, 'pasos.txt')).read()
    mira(f'{nombre}: arranca desde USB, con teclado y raton USB', 'FALLO' not in pasos and 'PANICO' not in t and 'Rust: panic' not in t)
    for n, que in (('A.IMG', 'copia en reposo'), ('C.IMG', 'copia despues de desenchufar a medias')):
        d = dentro(pe, n); mira(f'{nombre}: {que}: {len(original) >> 10} KB identicos', d is not None and hashlib.sha256(d).digest() == hashlib.sha256(original).digest())
    os.remove(st); os.remove(pe)
sys.exit(mal > 0)
