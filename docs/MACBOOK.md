# Ru Flux en los MacBook de 2009 a 2015

Desde la 0.9.0, la misma memoria USB que arranca los ThinkPad arranca también los MacBook con procesador Intel de esos años.

**Está probado en QEMU, con piezas de Mac simuladas. De verdad, solo en un MacBook Pro de 2009:** con la 0.9.6 va todo (teclado, panel, luces, sonido,
cámara, red por cable, WiFi y apagado), desde la memoria; y arranca también instalado en su disco. Desde la memoria tardaba cerca de dos minutos en arrancar. Con la 0.9.14
debería tardar mucho menos: el cargador lee solo el núcleo con el USB del Mac, que es lo lento, y lo demás lo lee el sistema con su propio controlador (falta verlo en el Mac).
Si así no arranca, pulsa la tecla **T** cuando salga el nombre del sistema: carga todo como antes.
Lo de abajo es lo que el sistema sabe hacer, no lo que se ha visto funcionar en cada modelo. Las piezas simuladas se han escrito para este proyecto con los mismos datos
públicos que los controladores: si un dato está mal, la prueba no lo descubre.

## Arrancar

1. Con el Mac apagado, enchufa la memoria.
2. Enciéndelo con la tecla **Opción (⌥)** pulsada hasta que salgan los discos.
3. Elige **Ru Flux** o **EFI Boot** con las flechas y pulsa Intro. Sale el nombre del sistema con una barra debajo: mientras avanza, está leyendo la memoria.

Si no sale ninguno de los dos, la memoria lleva el reparto antiguo (MBR). Muchos Mac lo aceptan, pero hay MacBook Pro de 2009 que no la enseñan.
Se le cambia el formato desde un Mac, sin borrar nada, con `MAC=1 tools/actualizar-usb.sh /dev/diskN`: queda con reparto GUID y con un
volumen pequeño de Apple que lleva el cargador, como los discos de macOS. Sigue arrancando los PC.

No hace falta cambiar nada en el Mac. Ru Flux no entiende los discos de macOS (HFS+ y APFS), y los discos de dentro están protegidos contra
escritura hasta que se desbloquean a propósito.
**El programa Instalar borra el disco que se elija, también el de macOS.** Para probar, mejor solo desde la memoria.

## Qué funciona y qué no

| Pieza | Estado |
|---|---|
| Arranque | EFI de Apple, con las tres formas en que esos años entregan la pantalla |
| Pantalla | A su tamaño. En las Retina, todo al doble para que se lea. Sin aceleración gráfica |
| Teclado | El de dentro, con Fn, Expulsar (captura de pantalla), Cmd y las teclas º y < de los europeos |
| Fila de arriba | Brillo, escritorio, Inicio, luz del teclado, música, silencio y volumen. En Configuración → Panel táctil se cambia a F1–F12 |
| Panel táctil | Puntero, toques, hundirlo, arrastrar, dos dedos para desplazar y para el botón derecho, y pellizcar para acercar |
| Batería, luz del teclado | Por el controlador del Mac (SMC). La carga no se puede limitar al 80 % |
| Brillo | Gráficas Intel y NVIDIA, y los de 15 y 17 pulgadas con dos gráficas. Si no se encuentra quién lo lleva, se oscurece la imagen |
| Discos | SATA, los SSD de Apple por PCIe (AHCI) y el NVMe del MacBook de 12 pulgadas |
| USB | 1.1 (UHCI y OHCI), 2 y 3 |
| Sonido | Altavoces y auriculares: se encienden los amplificadores de los codecs Cirrus y Realtek de Apple. Suena en el de 2009; los demás, sin probar |
| Cámara (iSight) | Las que van por USB (hasta 2012, más o menos), con imagen YUY2, UYVY o JPEG. La de 2009, hasta 640 × 480. Desde 2013 van por PCIe: **no** |
| Red por cable de 2009 y 2010 | La de NVIDIA (chipsets MCP79 y MCP89): a 10, 100 y 1000 Mbit/s |
| **WiFi de 2008 a 2010** | La tarjeta Broadcom BCM4322 (`14e4:432b` y `14e4:432c`), en la banda de 2,4 GHz y con WPA2, hasta 54 Mbit/s. Va en el MacBook Pro de 2009. Necesita un programa de Broadcom en la memoria (abajo) |
| **WiFi de los demás** | **No.** Los otros MacBook llevan otras tarjetas Broadcom, y para esas no hay controlador |
| **Las otras redes por cable** | **No** la de Broadcom (los de 15 y 17 pulgadas de 2010, y todos desde 2011) ni los adaptadores de Apple, por USB o Thunderbolt |
| Dormir al cerrar la tapa | No |

**Para tener Internet:** el WiFi en los que llevan la BCM4322 y el cable de red en los que llevan la de NVIDIA. En los demás, el cable de un iPhone, un móvil Android con el módem USB activado, o un adaptador de red USB de los que siguen la
norma CDC-ECM.

## Por modelos

| Modelo | Año | Qué esperar |
|---|---|---|
| MacBook blanco (5,2) | 2009 | Todo menos los gestos: su panel hace de ratón normal |
| MacBook blanco (6,1 y 7,1) | 2009–2010 | Lo de la tabla, con la red por cable |
| **MacBook Pro 13, 15 y 17** | 2009 | Lo de la tabla, con la red por cable y, si lleva la BCM4322, el WiFi |
| MacBook Pro 13, 15 y 17 | 2010–2012 | Lo de la tabla. Red por cable, solo el de 13 pulgadas de 2010 |
| MacBook Air 11 y 13 | 2009–2012 | Lo de la tabla. No llevan red por cable |
| MacBook Air 11 y 13 | 2013–2015 | Sin cámara |
| MacBook Pro Retina 13 y 15 | 2012–2015 | Desde finales de 2013, sin cámara |
| **MacBook 12 (8,1)** | 2015 | Arranca, pero su **teclado y su panel no funcionan** (no van por USB): hacen falta unos USB |

Qué tarjeta WiFi lleva cada uno no se sabe por el modelo: sale en `DIAGNOST.TXT`, entre las piezas PCI, como `14e4:` y cuatro cifras.

## El WiFi (Broadcom BCM4322)

La tarjeta no funciona sin un programa de Broadcom que se carga dentro de ella. No se puede escribir uno propio, y no va en el sistema ni en el proyecto.

**Ponerlo.** En la ventana de red (el icono de abajo a la derecha), el botón **Ponerlo**. Descarga una vez el controlador que publicó Broadcom (13,5 MB), de los mismos sitios que OpenWrt y
Debian, saca de él el programa de la tarjeta, comprueba que es el bueno y lo guarda. La tarjeta se enciende sola en unos segundos. Hace falta Internet por el cable de red o por el móvil con USB; si no hay, se baja en otro equipo
`broadcom-wl-5.100.138.tar.bz2` y se elige allí mismo. Con el botón **Programa**, en el mismo sitio, se quita sin dejar nada en el disco. En el Terminal es `brcm`.

**A mano.** Son
tres archivos (versión 666.2) que se copian en la memoria, en `ZUNZUN/FIRMWARE/`: `ucode16_mimo.fw`, `n0initvals16.fw` y `n0bsinitvals16.fw`. Instalar y Actualizar los
pasan al disco. Si faltan, o si alguien los ha cambiado, la ventana de red lo dice y la tarjeta no se enciende.

**De dónde salen.** No consta que Broadcom permita repartirlos, así que no se dan con Ru Flux: cada uno los saca para su propia tarjeta.

- De un Linux en el que ya funcione el WiFi de ese Mac con el controlador b43: están en `/lib/firmware/b43/`.
- O del controlador que publicó Broadcom (`broadcom-wl-5.100.138.tar.bz2`), de donde los sacan todos los Linux:
  `python3 -I tools/firmware_b43.py broadcom-wl-5.100.138/linux/wl_apsta.o CARPETA`. Dice si son los que tienen que ser.

Los que hay en linux-firmware (`bcm43xx-0.fw` y `bcm43xx_hdr-0.fw`, versión 610.812) **no valen**: son para tarjetas más nuevas. Con ellos no arranca, comprobado en un MacBook
Pro de 2009.

- **Lo que hace:** buscar redes en los canales 1 a 13, entrar con contraseña (WPA2) o en redes abiertas, recordar, volver sola si se corta y elegir la velocidad según llegue la señal.
- **Lo que no:** la banda de 5 GHz, las velocidades de 802.11n, WEP, WPA antiguo, WPA3 y las redes de empresa.
- **La potencia** no pasa de 100 mW contando las antenas, el tope europeo, ni de lo que la tarjeta trae marcado de fábrica.

**Con qué se ha comprobado.** La radio de esta tarjeta se ajusta con decenas de miles de lecturas y escrituras en registros sin documentación pública, así que no basta con que la simulada conteste:

- La parte de la radio se comparó con el controlador que publicó Broadcom (brcmsmac), los dos sobre la misma radio de mentira: 900 tarjetas inventadas, más 25
  estropeadas, y unos 85 millones de órdenes. Todas iguales y en el mismo orden.
- El encendido, el bus, las colas y los registros se compararon con los controladores de Linux (b43 y ssb), los dos sobre la misma tarjeta simulada. Dan los mismos pasos y la dejan
  igual, menos en lo que se ha decidido hacer de otra manera: las velocidades con que se contesta (las de la norma), la potencia y las dos antenas a la vez.
- `tools/brcm_test.py` arranca el sistema con esa tarjeta y baja y sube archivos, comprobando que llegan enteros: con la señal mala, con la tarjeta averiada, con la red que se va y vuelve,
  con una tarjeta que solo arranca de una de las dos maneras, con el programa que no es...
- Y con Firefox: un Mac simulado, arrancado desde una memoria con formato de Mac, entra en la red y abre una página con 60 imágenes y un archivo de 12 MB, que llega entero.

Nada de eso dice cómo se oye una radio de verdad. Tampoco dijo que el programa de linux-firmware no valiera: la tarjeta simulada arrancaba con cualquiera. Ya no.

**Si no va:** apaga el Mac del todo (no reiniciar) y vuelve a encenderlo. Si sigue igual, deja la ventana de red abierta dos minutos y apaga: `DIAGNOST.TXT` dice en qué paso se queda.

## La primera prueba en un MacBook Pro de 2009

Sin instalar nada, desde la memoria. En este orden, para que cada paso diga algo aunque falle el siguiente:

1. Que arranque hasta el escritorio, y que respondan el teclado y el panel táctil.
2. El cable de red al router, y esperar unos 10 segundos: la dirección sale en Configuración → Red, o con `red` en el Terminal.
3. Abrir **Cámara**. Si no aparece ninguna, sus datos quedan enteros en el registro.
4. Brillo, luz del teclado, volumen y música.
5. Apagar desde el menú y guardar `DIAGNOST.TXT`: con él se ve qué ha hecho cada pieza, también las que no hayan ido.

## Si algo va mal

Si el teclado del Mac no responde, espera medio minuto y mantén pulsada una tecla un par de segundos: si el sistema ve que está pulsada y que no le ha avisado, cambia de camino.
Si no responde el panel, espera medio minuto y pasa el dedo unas cuantas veces: si no sabe contar los dedos, se queda como un ratón.

Si no sale la memoria al encender con Opción, enchúfala cuando ya se vean los discos. Si el sistema dice que no ha podido abrirla, haz una foto de esa
pantalla: lleva las últimas líneas del registro.

En la memoria queda `DIAGNOST.TXT`, con el modelo, las piezas y lo que ha pasado al arrancar cada una. Con ese archivo se arregla.

## Probarlo sin un Mac

`tools/mac_test.py` usa un QEMU con un teclado, un panel, un SMC, una red y una cámara simulados (`tools/pruebas/camara/LEEME.md`):

    QEMU=/ruta/bin/qemu-system-x86_64 python3 -I tools/mac_test.py CARPETA entero retina red
    QEMU=/ruta/bin/qemu-system-x86_64 python3 -I tools/mac_test.py CARPETA dormilones
    QEMU=/ruta/bin/qemu-system-x86_64 python3 -I tools/mac_test.py CARPETA teclas callado
    QEMU=/ruta/bin/qemu-system-x86_64 python3 -I tools/mac_test.py CARPETA nvidia sordo
    QEMU=/ruta/bin/qemu-system-x86_64 python3 -I tools/mac_test.py CARPETA ohci uhci xhci 0x0237 0x0291
    QEMU=/ruta/bin/qemu-system-x86_64 RU_FIRMWARE_BROADCOM=CARPETA python3 -I tools/brcm_test.py CARPETA DISCOS
    python3 -I tools/cargador_test.py CARPETA

`entero` es un Mac de 2009 completo: EFI, sin teclado PS/2, USB 1.1, batería, luces, red por cable y cámara. `red` prueba la red a cada velocidad, con
paquetes estropeados y quitando el cable. `retina`, uno de 2015 con la pantalla de 2560 × 1600. `dormilones`, uno de 2009 en el que el
teclado, el panel o la memoria del sistema tardan en contestar. `nvidia`, uno en el que el USB 2 guarda tarde su copia de las colas, con una memoria que
deja de contestar un rato, y con un teclado que no avisa. `teclas` lo hace todo con el teclado del Mac, con sus informes numerados, como los del de verdad, y
sin numerar. `callado`, con un panel que se calla al rato. `sordo`, uno en el que el USB 1.1 no atiende al teclado ni al panel, y un panel que no cuenta los dedos. Lo otro prueba cada panel con cada controlador USB.
Pellizcar se comprueba en las pruebas de `rust/entrada`, no aquí. `cargador_test.py` arranca por EFI con el sistema en trozos sueltos, en otra partición, con sectores de 4096 bytes
y con un disco lento.
