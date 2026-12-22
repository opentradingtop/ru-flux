#!/bin/bash
# PDF en Rust contra Vista Previa: lo que guarda rust/pdf se abre con PDFKit, con los valores puestos; y un formulario hecho
# por PDFKit se rellena con rust/pdf. Uso: prueba.sh CARPETA "RUSTC"   (lo llama make rust-probar; solo en el Mac)
set -e
D="$1"; RC="$2"; R="$(cd "$(dirname "$0")" && pwd)"
command -v xcrun >/dev/null || { echo "pdf: sin Xcode, no se comprueba con Vista Previa"; exit 0; }
rm -rf "$D"; mkdir -p "$D"
$RC --edition 2024 -O -C overflow-checks=on --test -D warnings -o "$D/pdf" "$R/../../../rust/pdf/lib.rs"
xcrun swiftc -o "$D/mira" "$R/mira.swift"
"$D/mira" crea "$D/mac.pdf"
RU_PDF_SALIDA="$D" RU_PDF_ENTRADA="$D/mac.pdf" "$D/pdf" -q --test-threads 1 >"$D/rust.txt" 2>&1 || { cat "$D/rust.txt"; exit 1; }
mal=0
mira() { "$D/mira" mira "$D/$1" 2>/dev/null >"$D/$1.txt"; for e in "${@:2}"; do grep -qxF "$e" "$D/$1.txt" || { echo "pdf: en $1 falta \"$e\""; mal=1; }; done; }
mira formulario-0.pdf "campo nombre = José Peña Ibáñez" "campo nif = 12345678Z" "campo acepto = marcada" "campo sexo = marcada" "campo idioma = Deutsch"
mira formulario-90.pdf "campo nombre = José Peña Ibáñez" "campo acepto = marcada"
mira notas-0.pdf "nota FreeText Hola, Tony" "nota Stamp ✓" "nota Stamp Firma"
mira notas-90.pdf "nota Stamp Firma"
mira notas-quitadas-90.pdf "nota FreeText Hola, Tony" "nota Stamp ✓"
grep -q "nota Stamp Firma" "$D/notas-quitadas-90.pdf.txt" && { echo "pdf: la firma quitada sigue en notas-quitadas-90.pdf"; mal=1; }
mira en-flujo.pdf "nota FreeText hola"
mira de-fuera.pdf "campo apellidos = Fluxá Ñandú" "campo conforme = marcada" "campo pais = Alemania" "nota FreeText Firmado en Wedel"
grep -q "campo grupo" "$D/de-fuera.pdf.txt" && grep -c "campo grupo = marcada" "$D/de-fuera.pdf.txt" | grep -qx 1 || { echo "pdf: el grupo de opciones no queda con una sola marcada"; mal=1; }
[ $mal = 0 ] && echo "pdf: OK, Vista Previa lee lo que guarda Ru Flux ($(ls "$D"/*.pdf | wc -l | tr -d ' ') PDF)"
exit $mal
