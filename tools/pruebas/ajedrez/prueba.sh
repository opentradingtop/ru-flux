#!/bin/bash
# El motor de ESCAQUE en Rust contra el original en JavaScript: las mismas partidas al azar, y tiene que contestar lo mismo a todo (posicion, valoracion,
# jugadas, piezas sueltas, amenazas, y lo que juega el motor y cuantas posiciones mira). Sin el HTML original o sin node solo se cuentan posiciones.
#   tools/pruebas/ajedrez/prueba.sh CARPETA "rustup run 1.100.0 rustc" [ESCAQUE.html]     (o ESCAQUE=ruta del HTML)
set -e; cd "$(dirname "$0")/../../.."; O="$1"; mkdir -p "$O"; H="${3:-$ESCAQUE}"
$2 --edition 2024 -O -C overflow-checks=on --crate-type rlib --crate-name ru_ajedrez -o "$O/libru_ajedrez.rlib" rust/ajedrez/lib.rs
$2 --edition 2024 -O --extern ru_ajedrez="$O/libru_ajedrez.rlib" -o "$O/igual" tools/pruebas/ajedrez/igual.rs
if [ -z "$H" ] || ! command -v node >/dev/null; then "$O/igual" 1 1 | head -4 | tr '\n' ' ' | grep -q "perft 197281 perft 97862 perft 43238 perft 9467 " && echo "ajedrez: BIEN (sin comparar con el original)"; exit; fi
for s in 11 22 33 44; do ( "$O/igual" 1500 $s > "$O/r$s"; node tools/pruebas/ajedrez/original.mjs "$H" 1500 $s > "$O/j$s"; cmp "$O/r$s" "$O/j$s" ) & P="$P $!"; done
for p in $P; do wait $p || F=1; done; [ -z "$F" ] && echo "ajedrez: BIEN ($(cat "$O"/r?? | grep -c motor) jugadas pensadas y $(cat "$O"/r?? | wc -l | tr -d ' ') lineas iguales al original)" || { echo "ajedrez: FALLO"; exit 1; }
