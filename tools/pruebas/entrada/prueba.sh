#!/bin/bash
# Compara en el Mac el teclado y el raton en Rust (rust/entrada) con los de C (kernel/input.c). Uso: prueba.sh CARPETA "rustc ..."
set -e
cd "$(dirname "$0")/../../.."; H="$1"; RC="$2 --edition 2024 -O"; mkdir -p "$H"
cp kernel/input.c tools/pruebas/entrada/kernel.h tools/pruebas/entrada/enlace.c "$H/"
/usr/bin/clang -O2 -w -c "$H/enlace.c" -o "$H/enlace.o" && rm -f "$H/libentrada_c.a" && /usr/bin/ar rcs "$H/libentrada_c.a" "$H/enlace.o"
$RC --crate-name ru_entrada --crate-type rlib --out-dir "$H" rust/entrada/lib.rs
$RC --test -D warnings -L "$H" --extern ru_entrada="$H/libru_entrada.rlib" -o "$H/igual" tools/pruebas/entrada/igual.rs
"$H/igual"
