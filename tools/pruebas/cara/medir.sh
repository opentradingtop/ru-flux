#!/bin/bash
# Compila uno de los programas de esta carpeta (medir, aprende o quien) con rust/cara, en la carpeta que se diga, y lo usa con lo demas:
#   medir.sh CARPETA medir|aprende|quien ...
set -e; cd "$(dirname "$0")/../../.."; d="$1"; p="$2"; shift 2; mkdir -p "$d"
V=$(sed -n 's/^RU_RUST := //p' rust.mk); R=$(command -v rustup || echo /opt/homebrew/opt/rustup/bin/rustup)
"$R" run "$V" rustc --edition 2024 -O --crate-type rlib --crate-name ru_cara -o "$d/libru_cara.rlib" rust/cara/lib.rs
"$R" run "$V" rustc --edition 2024 -O -C target-cpu=native --extern ru_cara="$d/libru_cara.rlib" -o "$d/$p" "tools/pruebas/cara/$p.rs"
"$d/$p" "$@"
