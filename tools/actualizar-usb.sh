#!/bin/bash
# Pone esta version en una memoria que ya lleva Ru Flux, sin borrar nada. Uso: [DE=carpeta] tools/actualizar-usb.sh /dev/diskN
exec python3 -I "$(dirname "$0")/actualizar_usb.py" "$@"
