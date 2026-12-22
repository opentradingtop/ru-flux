#!/bin/bash
# Las matematicas de los programas (user/lib/libz.c, con el x87) contra las del Mac. Uso: prueba.sh CARPETA. Hace falta poder correr programas de Intel (Rosetta)
set -e; cd "$(dirname "$0")/../../.."; D="${1:-/tmp/zz-mate}"; mkdir -p "$D"
{ echo '#include <stdio.h>
#include <math.h>'; grep -E '^double z_(sqrt|sin|cos|tan|atan|ln|exp|pow|floor)\(' user/lib/libz.c; cat tools/pruebas/mate/t.c; } > "$D/t.c"
cc -arch x86_64 -O2 -w -std=gnu11 -o "$D/t" "$D/t.c" -lm && "$D/t"
