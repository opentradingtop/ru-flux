#!/bin/bash
# Compara en el Mac el gestor de ventanas en Rust (rust/ventanas) con el de C (kernel/wm.c). Uso: prueba.sh CARPETA "rustc ..."
set -e
cd "$(dirname "$0")/../../.."; H="$1"; RC="$2 --edition 2024 -O"; mkdir -p "$H"
cp kernel/font8x16.h tools/pruebas/ventanas/kernel.h tools/pruebas/ventanas/enlace.c "$H/"
# a la copia en C se le corrige un defecto que el de Rust no tiene: en una ventana muy estrecha, los botones se salian de ella
python3 -I - "$H/wm.c" <<'PY'
import sys
s = open('kernel/wm.c', encoding='utf-8').read()
a, b = 'static void draw_win(win_t *w) {', 'static int panel_h(void) {'
assert s.count(a) == 1 and s.count(b) == 1
s = s.replace(a, 'static void draw_win_(win_t *w) {').replace(b, '''static void draw_win(win_t *w) {
    int a = cx0, b = cy0, c = cx1, d = cy1; cx0 = MAX(a, ox(w)); cy0 = MAX(b, oy(w)); cx1 = MIN(c, ox(w) + ow(w)); cy1 = MIN(d, oy(w) + oh(w));
    draw_win_(w); cx0 = a; cy0 = b; cx1 = c; cy1 = d; }
''' + b)
open(sys.argv[1], 'w', encoding='utf-8').write(s)
PY
/usr/bin/clang -O2 -w -c "$H/enlace.c" -o "$H/enlace.o" && rm -f "$H/libwm_c.a" && /usr/bin/ar rcs "$H/libwm_c.a" "$H/enlace.o"
$RC --crate-name ru_ventanas --crate-type rlib --out-dir "$H" rust/ventanas/lib.rs
$RC --test -D warnings -L "$H" --extern ru_ventanas="$H/libru_ventanas.rlib" -o "$H/igual" tools/pruebas/ventanas/igual.rs
mal=0; P=(); for k in 0 1 2 3; do RU_PARTE=$k/4 "$H/igual" >"$H/parte$k.txt" 2>&1 & P+=($!); done
for k in 0 1 2 3; do wait "${P[$k]}" || mal=1; cat "$H/parte$k.txt"; done
exit $mal
