#!/bin/bash
# Compila una copia de QEMU con la camara (dev-camara.c), el teclado y el panel de un MacBook (dev-macbook.c) , su red por cable (dev-nforce.c), su tarjeta WiFi (../broadcom), el microfono (micro.patch) y aparatos USB que tardan en despertarse (dormilon.patch) de mentira, sin instalar nada ni tocar el QEMU del equipo.
#   tools/pruebas/camara/qemu.sh qemu-11.1.3.tar.xz DESTINO        deja DESTINO/bin/qemu-system-x86_64 y lo que necesita
# El codigo de QEMU se descarga a mano de https://download.qemu.org. Hacen falta, de Homebrew: glib, pixman, libslirp, libpng, ninja y
# python@3.11. Mientras compila ocupa unos GB en DESTINO/obra, que se borra al acabar.
set -e
[ $# = 2 ] || { sed -n 2,5p "$0"; exit 1; }
aqui=$(cd "$(dirname "$0")" && pwd); tar=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); mkdir -p "$2"; d=$(cd "$2" && pwd)
case "$d" in *" "*) echo "la carpeta no puede llevar espacios en el nombre (cosas de QEMU): compila en otra y mueve despues bin y share"; exit 1;; esac
echo "5a8289c7940dc77d3873c81a6c29ba3afe1446fc9d36e77fa1658cdbecb84b22  $tar" | shasum -a 256 -c - || { echo "no es el codigo de QEMU 11.1.3"; exit 1; }
[ ! -e "$d/obra" ] || { echo "ya existe $d/obra, de un intento anterior: borrala y repite"; exit 1; }
mkdir -p "$d/obra/f" "$d/obra/b" "$d/obra/bin"; tar -xf "$tar" -C "$d/obra/f" --strip-components 1; cp "$aqui/pkg-config" "$d/obra/bin/"; cp "$aqui"/dev-*.c "$aqui"/../broadcom/{dev-brcm.c,bcm4322.c,bcm4322.h} "$d/obra/f/hw/usb/"
echo "system_ss.add(when: 'CONFIG_USB', if_true: files('dev-camara.c', 'dev-macbook.c', 'dev-nforce.c', 'dev-brcm.c'))" >> "$d/obra/f/hw/usb/meson.build"; for p in micro smc dormilon; do patch -s -d "$d/obra/f" -p1 < "$aqui/$p.patch"; done
export PATH="$d/obra/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"; cd "$d/obra/b"
../f/configure --python=/opt/homebrew/bin/python3.11 --target-list=x86_64-softmmu --without-default-features --enable-tcg --enable-slirp --enable-png --enable-pixman --disable-download --disable-docs --disable-werror
ninja -j"${N:-4}" qemu-system-x86_64
mkdir -p "$d/bin" "$d/share/qemu"; cp qemu-system-x86_64 "$d/bin/"; cp ../f/pc-bios/*.bin ../f/pc-bios/*.rom "$d/share/qemu/"; rm -rf "$d/obra"; "$d/bin/qemu-system-x86_64" -device help 2>&1 | grep -E 'usb-(camara|macbook)|nforce|brcm'
