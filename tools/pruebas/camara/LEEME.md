# Probar la cámara y el micrófono sin tenerlos

QEMU no trae ninguna cámara USB. `dev-camara.c` le añade una de mentira, escrita para este proyecto a partir de la norma UVC, y con ella
`tools/camara_test.py` comprueba la recepción de vídeo, el programa Cámara, los vídeos con sonido, los permisos y las videollamadas en
Firefox, y `tools/cara_test.py`, entrar con la cara.

| Archivo | Qué es |
|---|---|
| `dev-camara.c` | La cámara: `-device usb-camara,bus=x.0[,jpeg=ARCHIVO][,yuy2=ARCHIVO][,fallos=N][,debug=1]` |
| `micro.patch` | El micrófono: con `RU_MICRO=440` la tarjeta de sonido oye un tono de 440 Hz; con `440i`, el lado derecho va del revés |
| `pagina.html` | Una página que hace lo que las de videollamadas, llamándose a sí misma, para Firefox |
| `qemu.sh` | Compila una copia aparte de QEMU 11.1.3 con ella dentro. No instala nada |
| `pkg-config` | Lo justo de `pkg-config` para `qemu.sh`, porque el Mac no lo trae |
| `camara.c` | El programa de prueba de dentro (`camprueba SEGUNDOS FORMATO ANCHO ALTO RITMO [real]`) |

**Qué da.** Sin comprimir (YUY2): 640 x 480 a 30 y 15 por segundo, y 1280 x 720 a 10. En JPEG: 640 x 480 a 30 y 15, y 1280 x 720 a 30,
con las imágenes de `jpeg=`. Las imágenes sin comprimir son barras de colores con un cuadrado blanco que se mueve, y llevan su número
en los cuatro primeros bytes: así se sabe si falta alguna o si ha llegado cambiada. `fallos=N` pierde uno de cada N paquetes.
Con `yuy2=` enseña las imágenes de ese archivo (640 x 480, una detrás de otra) en vez de las barras, y lo vuelve a leer cada vez que se
enciende: así se cambia quién está delante. Las caras las dibuja `tools/pruebas/cara/pinta.rs`; no son de nadie.

**Usarla.**

    tools/pruebas/camara/qemu.sh qemu-11.1.3.tar.xz /ruta/sin/espacios
    QEMU=/ruta/sin/espacios/bin/qemu-system-x86_64 python3 -I tools/camara_test.py CARPETA [ehci xhci programa permiso video firefox]
    QEMU=/ruta/sin/espacios/bin/qemu-system-x86_64 python3 -I tools/cara_test.py CARPETA

**Lo que no demuestra.** Que funcione la cámara del X220: es otra, con sus rarezas. Y el reloj del emulador en el Mac va más lento que el
de verdad, así que dentro se cuentan unas 39-45 imágenes por segundo donde la cámara manda 30.

## Las caras

`tools/pruebas/cara/pinta.rs` dibuja caras con cuentas, para probar sin fotos de nadie. Lo que sabe el reconocimiento se ha aprendido, en
cambio, con fotos de verdad, que no están en el proyecto ni deben estarlo. Son dos colecciones hechas para investigar: BioID (1521 fotos, con
los ojos apuntados a mano) y la de AT&T Laboratories Cambridge, "ORL" (400 fotos de 40 personas). Los programas se
compilan y se usan con `medir.sh CARPETA_DE_TRABAJO PROGRAMA ...`, desde la carpeta del proyecto:

    medir.sh T aprende rust/cara/modelo.bin 4 4 BIOID          encontrar caras y sus ojos
    medir.sh T quien rust/cara/quien.bin 4 GENTE=0 ORL=2       distinguir a unas personas de otras; va después del anterior
    medir.sh T quien mide 4 GENTE=0 ORL=2                      cuánto distingue, con personas de las que no ha aprendido
    medir.sh T medir ojos BIOID                                cuántas caras encuentra y con qué error pone los ojos
    medir.sh T medir parpadeo BIOID                            si ve un parpadeo, y si una foto que se mueve lo parece

BIOID tiene las fotos `.pgm` con sus `.eye`; ORL, una carpeta por persona; y GENTE, las de BioID repartidas también en una carpeta por
persona, con el nombre empezando por la sesión (`a-0012.pgm`). BioID no dice quién es cada uno: el reparto (22
personas en 61 sesiones) se hizo mirándolas.
