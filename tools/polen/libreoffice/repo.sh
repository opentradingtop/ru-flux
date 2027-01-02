#!/bin/bash
# Descarga a build/polen/alpine los componentes de LibreOffice y sus indices, para probar la instalacion sin red (tools/libre_test.py). 331 MB.
# Uso: tools/polen/libreoffice/repo.sh   Necesita Docker y red, y haber hecho antes semilla.sh
set -euo pipefail
cd "$(dirname "$0")/../../.."; R=$PWD; RAMA=v3.25; A=$R/build/polen/alpine; mkdir -p "$A/community" "$A/main" "$A/todo"
for r in community main; do curl -fsSL --retry 3 -o "$A/$r/APKINDEX.tar.gz" "https://dl-cdn.alpinelinux.org/alpine/$RAMA/$r/x86_64/APKINDEX.tar.gz"; done
docker run --rm --platform linux/amd64 -v "$A:/t" -v "$R/tools/polen/libreoffice:/c:ro" "alpine:${RAMA#v}" sh -ec 'apk update -q; apk fetch -q -o /t/todo $(cat /c/componentes.txt)'
ls "$A/todo" | wc -l
