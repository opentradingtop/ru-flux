#!/bin/bash
# Compila para el Mac la herramienta que lee y comprueba paquetes .zpk (real.rs). Uso: hace.sh CARPETA   (deja CARPETA/paquete)
set -e; cd "$(dirname "$0")/../../.."; O=$1; mkdir -p "$O"; RC="rustup run ${RU_RUST:-1.100.0} rustc --edition 2024 -O -D warnings"
$RC --crate-type rlib --crate-name ru_paquete -o "$O/libru_paquete.rlib" rust/paquete/lib.rs
$RC --extern ru_paquete="$O/libru_paquete.rlib" -o "$O/paquete" tools/pruebas/paquete/real.rs
