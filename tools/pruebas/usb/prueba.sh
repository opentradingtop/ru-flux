#!/bin/bash
# Compara en el Mac los teclados, ratones y mandos USB en Rust (rust/usb) con los de C (kernel/hid.c). Uso: prueba.sh CARPETA "rustc ..."
set -e
cd "$(dirname "$0")/../../.."; H="$1"; RC="$2 --edition 2024 -O"; mkdir -p "$H"
grep -v 'kernel.h' kernel/hid.c > "$H/hid.c"; cp kernel/usb.h tools/pruebas/usb/enlace.c "$H/"
/usr/bin/clang -O1 -fsanitize=undefined -fsanitize-trap=undefined -fno-sanitize=shift -w -c "$H/enlace.c" -o "$H/enlace.o" && rm -f "$H/libusb_c.a" && /usr/bin/ar rcs "$H/libusb_c.a" "$H/enlace.o"
$RC --crate-name ru_usb --crate-type rlib --out-dir "$H" rust/usb/lib.rs
$RC --test -D warnings -L "$H" --extern ru_usb="$H/libru_usb.rlib" -o "$H/igual" tools/pruebas/usb/igual.rs
"$H/igual"
