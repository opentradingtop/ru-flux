#!/bin/bash
# Compila acumula.c y hace dos paquetes: ACUMULA.ZPK (para polen --prueba) y PERFIL.ZPK (un programa con perfil, como Firefox).
# Uso: tools/pruebas/polen/acumula.sh CARPETA [MB del perfil] [segundos] [segundos entre guardados]     No necesita Docker.
set -euo pipefail
cd "$(dirname "$0")/../../.."; W=$1; mkdir -p "$W"; cc -O2 -o "$W/mkzpk" tools/polen/mkzpk.c
clang -target x86_64-unknown-linux-gnu -O2 -ffreestanding -fno-builtin -fno-stack-protector -fno-pic -mno-sse -nostdinc -c tools/pruebas/polen/acumula.c -o "$W/acumula.o"; ld.lld -static -e _start -o "$W/acumula" "$W/acumula.o"
printf '#!/bin/sh\n' > "$W/nada"; rm -rf "$W/raiz"; mkdir -p "$W/raiz/etc" "$W/raiz/usr/bin" "$W/raiz/bin"; tar -C "$W/raiz" -cf "$W/raiz.tar" .
"$W/mkzpk" "$W/ACUMULA.ZPK" "$W/raiz.tar" -a "usr/bin/acumula=$W/acumula"
# PERFIL escribe y cambia el perfil; MIRA.ZPK se llama igual por dentro, asi que recibe ese mismo perfil, y solo lo comprueba
printf 'nombre=Perfil\norden=/usr/bin/acumula perfil %s %s\ndatos=.perfil\ncada=%s\n' "${2:-64}" "${3:-60}" "${4:-10}" > "$W/polen.txt"; "$W/mkzpk" "$W/PERFIL.ZPK" "$W/raiz.tar" -a "usr/bin/acumula=$W/acumula" -a "etc/polen.txt=$W/polen.txt"
printf 'nombre=Perfil\norden=/usr/bin/acumula mira\ndatos=.perfil\n' > "$W/polen.txt"; "$W/mkzpk" "$W/MIRA.ZPK" "$W/raiz.tar" -a "usr/bin/acumula=$W/acumula" -a "etc/polen.txt=$W/polen.txt"
