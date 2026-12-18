#!/bin/bash
# Compara en el Mac el reparto de paginas en Rust (rust/memoria) con el de C (kernel/kmem.c). Uso: prueba.sh CARPETA "rustc ..."
set -e
cd "$(dirname "$0")/../../.."; H="$1"; RC="$2 --edition 2024 -O"; mkdir -p "$H"
cp kernel/kmem.c tools/pruebas/memoria/kernel.h tools/pruebas/memoria/enlace.c "$H/"
/usr/bin/clang -O2 -w -c "$H/enlace.c" -o "$H/enlace.o" && rm -f "$H/libmemoria_c.a" && /usr/bin/ar rcs "$H/libmemoria_c.a" "$H/enlace.o"
$RC --crate-name ru_memoria --crate-type rlib --out-dir "$H" rust/memoria/lib.rs
$RC --test -D warnings -L "$H" --extern ru_memoria="$H/libru_memoria.rlib" -o "$H/igual" tools/pruebas/memoria/igual.rs
"$H/igual"
