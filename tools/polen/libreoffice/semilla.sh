#!/bin/bash
# Hace lo que Ru Flux lleva dentro para poder instalar LibreOffice: user/res/libreoffice.zpk (la semilla) y user/res/libreoffice.txt.
# Uso: tools/polen/libreoffice/semilla.sh   Necesita Docker y red. Solo hay que repetirlo al cambiar de rama de Alpine o de componentes.
# La semilla no lleva LibreOffice: solo la lista de componentes (componentes.txt), lo nuestro (polen.txt, bwrap, el usuario) y los indices
# que en un Linux se hacen al instalar (esquemas de GTK, tipos de archivo). LibreOffice lo descarga cada uno de Alpine Linux, y los
# diccionarios y la letra Caladea, de sus repositorios (sueltos.txt), con su suma comprobada: user/apps/libre.c
set -euo pipefail
cd "$(dirname "$0")/../../.."; R=$PWD; T=$R/tools/polen/libreoffice; W=$R/build/polen/semilla; mkdir -p "$W/sueltos" "$R/build/polen"
RAMA=v3.25; DIC=7d59c5eeec19771aa9208920865b5377445b2249; LET=13c010f766052c13fa9cc8c656008cee55fb4775
DICU=https://raw.githubusercontent.com/LibreOffice/dictionaries/$DIC; LETU=https://raw.githubusercontent.com/google/fonts/$LET/ofl/caladea
[ "$R/build/polen/mkzpk" -nt "$R/tools/polen/mkzpk.c" ] || cc -O2 -o "$R/build/polen/mkzpk" "$R/tools/polen/mkzpk.c"
cp "$R/tools/polen/bwrap.c" "$T/componentes.txt" "$W/"
# lo de Docker solo se repite si se borra build/polen/semilla
[ -s "$W/immodules.cache" ] || docker run --rm --platform linux/amd64 -v "$W:/t" "alpine:${RAMA#v}" sh -ec '
  apk add -q --no-cache gcc musl-dev linux-headers; gcc -O2 -static -s -o /t/bwrap /t/bwrap.c
  apk add -q --no-cache gtk+3.0 gdk-pixbuf shared-mime-info libreoffice-gtk alpine-baselayout-data
  cp /usr/share/glib-2.0/schemas/gschemas.compiled /usr/share/mime/mime.cache /usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache /usr/lib/gtk-3.0/3.0.0/immodules.cache /t/
  { cat /etc/passwd; echo "zunzun:x:1000:1000:Ru Flux:/home/zunzun:/bin/sh"; } > /t/passwd; { cat /etc/group; echo "zunzun:x:1000:"; } > /t/group'
{ echo "LibreOffice 0 para Ru Flux: componentes, version, licencia y pagina"; echo; sed 's/$/  0/' "$T/componentes.txt"
  echo "Caladea (letra)  ${LET:0:12}  OFL-1.1  https://github.com/google/fonts/tree/main/ofl/caladea"
  echo "Diccionarios de LibreOffice  25.8.7.3  GPL-3.0/LGPL-3.0/LGPL-2.1/MPL-1.1/BSD (WordNet)  https://github.com/LibreOffice/dictionaries"; } > "$W/PAQUETES.TXT"
# direccion, suma, tamano, destino e idioma
{ echo "De donde se instala LibreOffice (user/apps/libre.c). Lo escribe tools/polen/libreoffice/semilla.sh. La clave de Alpine esta en alpine.txt"; echo "espejo=https://dl-cdn.alpinelinux.org/alpine/$RAMA"
  grep -v '^#' "$T/sueltos.txt" | while read -r k f d l; do u=$([ "$k" = dic ] && echo "$DICU" || echo "$LETU")/$f; o="$W/sueltos/$(basename "$d")"; [ -s "$o" ] || curl -fsSL --retry 3 -o "$o" "$u"
    echo "suelto=$u $(shasum -a 256 "$o" | cut -d' ' -f1) $(stat -f %z "$o" 2>/dev/null || stat -c %s "$o") $d $l"; done; } > "$R/user/res/libreoffice.txt"
mkdir -p "$W/raiz"; tar -C "$W/raiz" -cf "$W/raiz.tar" .
"$R/build/polen/mkzpk" "$R/user/res/libreoffice.zpk" "$W/raiz.tar" -a etc/polen.txt="$T/polen.txt" -a etc/passwd="$W/passwd" -a etc/group="$W/group" -a usr/bin/bwrap="$W/bwrap" -a usr/share/licenses/PAQUETES.TXT="$W/PAQUETES.TXT" \
  -a usr/share/glib-2.0/schemas/gschemas.compiled="$W/gschemas.compiled" -a usr/share/mime/mime.cache="$W/mime.cache" -a usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache="$W/loaders.cache" -a usr/lib/gtk-3.0/3.0.0/immodules.cache="$W/immodules.cache"
ls -la "$R/user/res/libreoffice.zpk" "$R/user/res/libreoffice.txt"
