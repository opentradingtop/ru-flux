# Probar la cámara y el micrófono sin tenerlos

QEMU no trae ninguna cámara USB. `dev-camara.c` le añade una de mentira, escrita para este proyecto a partir de la norma UVC, y con ella
`tools/camara_test.py` comprueba la recepción de vídeo, el programa Cámara, los vídeos con sonido, los permisos y las videollamadas en
Firefox, y `tools/cara_test.py`, entrar con la cara.

| Archivo | Qué es |
|---|---|
| `dev-camara.c` | La cámara: `-device usb-camara,bus=x.0[,jpeg=ARCHIVO][,yuy2=ARCHIVO][,fallos=N][,isight=1&#124;2][,debug=1]` |
| `micro.patch` | El micrófono: con `RU_MICRO=440` la tarjeta de sonido oye un tono de 440 Hz; con `440i`, el lado derecho va del revés |
| `dev-macbook.c` | El teclado y el panel táctil de un MacBook, para `tools/mac_test.py` (abajo). `RU_MACBOOK=mudo`: no manda nada por sus canales; `torpe`: dice que cuenta los dedos y no los cuenta; `sinteclas`: las teclas no salen por su canal; `basura`: si se le pregunta qué teclas tiene pulsadas, contesta siempre que Intro; `calla=N`: se calla tras N paquetes con dedos, hasta que se le vuelve a poner de ratón. Se pueden juntar con comas |
| `dev-nforce.c` | La red por cable de los MacBook de 2009: `-device nforce,netdev=x[,mbps=1000][,raros=N][,chip=0xc913][,debug=1]` |
| `../broadcom/` | La tarjeta WiFi de los MacBook de 2008 a 2010 y el aire que la rodea (abajo) |
| `smc.patch` | El controlador de los Mac: `RU_SMC="CLAVE=hex,..."` pone lo que contesta (batería, luz del teclado) |
| `dormilon.patch` | Aparatos que tardan en contestar: `RU_DORMILON="vid:pid=ms:modo:N,..."` los duerme `ms` milisegundos desde el reinicio N del controlador. Modos: `mudo` (no contesta), `nak` (dice que espere), `lento` (no parece de USB 2) y `enferma` (a los `ms` y durante N segundos, solo contesta a las órdenes). Y controladores con manías: `RU_EHCI_TARDON=µs`, un USB 2 que guarda su copia de la cola ese tiempo después de haber terminado, encima de lo que haya; y tres para el USB 1.1, con los avisos de los aparatos de 12 Mbit/s: `RU_OHCI_SORDO=1`, no los atiende; `RU_OHCI_ATRASO=N`, tras uno de cada N vuelve a escribir la cola como estaba; `RU_OHCI_OLVIDA=N`, de uno de cada N no apunta que ha terminado |
| `pagina.html` | Una página que hace lo que las de videollamadas, llamándose a sí misma, para Firefox |
| `qemu.sh` | Compila una copia aparte de QEMU 11.1.3 con ella dentro. No instala nada |
| `pkg-config` | Lo justo de `pkg-config` para `qemu.sh`, porque el Mac no lo trae |
| `camara.c` | El programa de prueba de dentro (`camprueba SEGUNDOS FORMATO ANCHO ALTO RITMO [real]`) |

**Qué da.** Sin comprimir (YUY2): 640 x 480 a 30 y 15 por segundo, y 1280 x 720 a 10. En JPEG: 640 x 480 a 30 y 15, y 1280 x 720 a 30,
con las imágenes de `jpeg=`. Las imágenes sin comprimir son barras de colores con un cuadrado blanco que se mueve, y llevan su número
en los cuatro primeros bytes: así se sabe si falta alguna o si ha llegado cambiada. `fallos=N` pierde uno de cada N paquetes.
Con `yuy2=` enseña las imágenes de ese archivo (640 x 480, una detrás de otra) en vez de las barras, y lo vuelve a leer cada vez que se
enciende: así se cambia quién está delante. Con `isight=1` es la de un MacBook Pro de
2009 (05ac:8507): sus cinco tamaños, sin JPEG, y los datos que se le han visto dar estropeados. Con `isight=2`, una más antigua, que manda en UYVY. Las caras las dibuja `tools/pruebas/cara/pinta.rs`; no son de nadie.

**Usarla.**

    tools/pruebas/camara/qemu.sh qemu-11.1.3.tar.xz /ruta/sin/espacios
    QEMU=/ruta/sin/espacios/bin/qemu-system-x86_64 python3 -I tools/camara_test.py CARPETA [ehci xhci programa permiso video firefox]
    QEMU=/ruta/sin/espacios/bin/qemu-system-x86_64 python3 -I tools/cara_test.py CARPETA

**Lo que no demuestra.** Que funcione la cámara del X220: es otra, con sus rarezas. Y el reloj del emulador en el Mac va más lento que el
de verdad, así que dentro se cuentan unas 39-45 imágenes por segundo donde la cámara manda 30.

## Un MacBook de mentira

`-device usb-macbook,id=m,bus=x.0[,modelo=0x0237][,europeo=1][,numero=0]` es el aparato USB de dentro de un MacBook: teclado, panel táctil y el ratón que
hace de panel hasta que se le pide que cuente los dedos. Los informes del teclado llevan un número delante, como los de un MacBook Pro de 2009 de verdad
(se vio el 24/12/2026 en su registro); con `numero=0` no lo llevan. Se maneja por QMP (`qom-set`), y de eso se encarga `tools/mac_test.py`:

    QEMU=/ruta/sin/espacios/bin/qemu-system-x86_64 python3 -I tools/mac_test.py CARPETA entero retina red
    QEMU=/ruta/sin/espacios/bin/qemu-system-x86_64 python3 -I tools/mac_test.py CARPETA teclas callado sordo nvidia dormilones
    QEMU=/ruta/sin/espacios/bin/qemu-system-x86_64 python3 -I tools/mac_test.py CARPETA [xhci uhci ohci] [0x0223 0x0237 0x0263 0x0273 0x0291]

La red (`-device nforce`) no mueve un paquete si no se la despierta, no se la pone en marcha en orden o no va a la velocidad acordada, y `debug=1` dice
por qué. Con `TARJETA=nforce`, `tools/tcp_test.py` la usa en vez de la de siempre. Con `CAMARA=isight=2`, `tools/camara_test.py` usa la cámara UYVY; `camara_test.py CARPETA isight` prueba la de 2009.

El formato de los dedos sale de los mismos datos que el controlador (`rust/usb/apple.rs`): sirve para ver que todo encaja, desde el USB hasta el
escritorio, no para saber si el panel de verdad los manda así.

## El WiFi de los MacBook

`../broadcom` son dos programas. `bcm4322.c` hace de tarjeta por dentro (el bus, el encendido, la radio, las colas) y `dev-brcm.c` la enchufa a QEMU: `-device brcm,netdev=x`,
con las opciones que cuenta su primer comentario (averías, otra revisión, haberse quedado encendida...). Se queja con «MAL» de todo lo que una
tarjeta de verdad no admitiría. `aire.rs` es lo que hay al otro lado de la antena: cinco puntos de acceso que mandan faros, hacen el saludo de WPA2,
cifran, pierden tramas y desaparecen cuando se les pide.

    export RU_FIRMWARE_BROADCOM=CARPETA    con los tres archivos de docs/MACBOOK.md y, además, bcm43xx-0.fw y bcm43xx_hdr-0.fw (linux-firmware, carpeta brcm), que no valen
                                           y tienen que dejarla parada. No están en el proyecto
    QEMU=/ruta/sin/espacios/bin/qemu-system-x86_64 python3 -I tools/brcm_test.py CARPETA DISCOS [normal usada apagada trece busca cuelga muda unacola
                                           inunda apagon grados archivos ajeno noarranca nolee nooye nunca siempre terco adios]

`make rp-broadcom` prueba sin emulador la parte de la radio: lo que escribe en ella para seis tarjetas inventadas tiene que ser siempre lo mismo.
Con qué se comparó la primera vez está en `docs/MACBOOK.md`.

La tarjeta simulada lleva los datos de placa de la del MacBook Pro de 2009, con el amplificador fuera del chip; con `placa=otra`, uno dentro. Se prueban las dos.

**Lo que no demuestra.** Que la radio se oiga: aquí el aire es una red de paquetes, y a la simulada le da igual cómo suene.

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
