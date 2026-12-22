#!/bin/bash
# Prueba en el Mac el reparto de paginas (rust/memoria) con peticiones al azar. Uso: prueba.sh CARPETA "rustc ..."
set -e
cd "$(dirname "$0")/../../.."; H="$1"; RC="$2 --edition 2024 -O -C overflow-checks=on"; mkdir -p "$H"
$RC --crate-name ru_memoria --crate-type rlib --out-dir "$H" rust/memoria/lib.rs
$RC --test -D warnings -L "$H" --extern ru_memoria="$H/libru_memoria.rlib" -o "$H/azar" tools/pruebas/memoria/azar.rs
"$H/azar"
