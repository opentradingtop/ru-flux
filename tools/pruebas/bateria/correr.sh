#!/bin/bash
# Prueba en el Mac de la bateria y de la busqueda de la camara del X220 (kernel/acpi.c) con un DSDT, un EC y un firmware simulados. Uso: correr.sh DIR
set -e; cd "$(dirname "$0")"; D="${1:-/tmp/zz-bateria}"; mkdir -p "$D"; cp ../../../kernel/acpi.c "$D/acpi.c"; cp kernel.h t.c "$D/"
cc -w -std=gnu11 -I"$D" -o "$D/t" "$D/t.c" || { echo "FALLO: la prueba de la bateria no se compila"; exit 1; }
"$D/t"
