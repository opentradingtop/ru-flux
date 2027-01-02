# Ru Flux

[English](README.md) · **Español** · [Deutsch](README.de.md)

**Un sistema operativo de 64 bits con núcleo propio, escrito desde cero y que pasa a Rust pieza a pieza.**

Versión **0.9.26** · Creado por **Tony Fluxá** · Licencia **0BSD** · [Web](https://tonyfluxa.top/) · [Descarga](https://github.com/opentradingtop/ru-flux/releases/tag/v0.9.26) · Manual: [Español](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Manual-ES.pdf), [English](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Manual-EN.pdf), [Deutsch](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Handbuch-DE.pdf)

Ru Flux no está basado en Linux, BSD ni ningún otro núcleo existente. El cargador de arranque, el núcleo, los controladores, el gestor
de ventanas, la red, la criptografía y los programas son código original. Es el hermano mayor de
[ZunzúnOS](https://github.com/opentradingtop/zunzunos) 2.20, un sistema escrito desde cero en C: Ru Flux cambia sus módulos de C, uno a
uno, por módulos de Rust con los mismos símbolos, y así el sistema arranca y funciona en cada paso. Hoy son unas 91.000 líneas de Rust
y 52.000 de C.

El sistema habla tres idiomas: español, inglés de EE. UU. y alemán. Se cambia con un clic en la bandera de la barra.

![Menú de inicio de Ru Flux (QEMU)](docs/screenshots/es/menu.png)

## Una IA de 20.000 millones de parámetros en un portátil, sin Internet

El 2 de enero de 2027, **LUMEN**, el programa de IA de Ru Flux, mantuvo una conversación con **GPT-OSS 20B**, un modelo de mezcla de
expertos de 12,1 GB, en un ThinkPad E560 con un Core i5-6200U de dos núcleos y 16 GB de memoria. Usó solo el procesador y contestó a
**unos 2 tokens por segundo**. Nada de lo escrito salió del equipo.

Un modelo de mezcla de expertos ocupa mucha memoria, pero para cada palabra solo lee una parte, y por eso cabe en un equipo así. Cargarlo
desde una memoria USB tardó 28 minutos; LUMEN puede copiarlo al disco interno. LUMEN ejecuta modelos Llama, Qwen 2, 2.5 y 3, Qwen 3 MoE,
Mixtral y GPT-OSS en formato GGUF, con su propio motor. El manual lo explica paso a paso.

![LUMEN (QEMU)](docs/screenshots/es/lumen.png)

## Probado en equipos de verdad

Ru Flux ha funcionado en estos equipos:

### Lenovo ThinkPad X220 (Core i5-2520M, 2 núcleos y 4 hilos)

- Arranca desde una memoria USB en modo **BIOS y UEFI**, y se ha instalado en el disco interno.
- **Los 4 hilos** del procesador en uso; la prueba de esfuerzo `estres` del propio sistema terminó con 0 errores.
- **WiFi**: Intel Centrino Advanced-N 6205 con el controlador propio de Ru Flux, WPA2, conectado desde el arranque.
- **Red por cable** (Intel 82579) y la **base** del ThinkPad (su concentrador USB y su red se conectan y desconectan bien).
- **Firefox** navegando por WiFi dentro de Ru Flux, estable en sesiones largas y **actualizado desde el propio sistema**.
- El **panel táctil** como bolígrafo, para **firmar documentos PDF con el dedo**.
- Teclado y ratones USB, memorias USB, nivel y límite de carga de la batería, sonido y radio por Internet.
- Un **receptor GPS** USB (u-blox 7) en el programa GPS, en Firefox (Web Serial) y en una web app instalada.
- **Web apps** instaladas como programas a partir de un solo archivo HTML, usadas y desinstaladas.

### Lenovo ThinkPad Edge (Core i3 U 380, 2 núcleos y 4 hilos)

- Arranca desde una memoria USB en modo BIOS.
- **WiFi**: Intel Centrino Wireless-N 1000, con el mismo controlador.
- **Cámara integrada**: fotos y vídeo con el programa Cámara.
- **Gestos con dos y tres dedos** en el panel táctil, y Firefox actualizado desde el propio sistema.

### Lenovo ThinkPad E560 (Core i5-6200U, 2 núcleos y 4 hilos, 16 GB)

- Arranca desde una memoria USB en modo BIOS, con **brillo de la pantalla**, sonido, batería y teclas especiales.
- **WiFi**: Intel Wireless-AC 3165 (solo 2,4 GHz), con el controlador propio de Ru Flux. **Red por cable**: Intel I219-V.
- **Gestos en el panel táctil** ALPS, y el TrackPoint.
- **LUMEN con GPT-OSS 20B**, a unos 2 tokens por segundo.
- No funcionan la cámara integrada, el Bluetooth ni el lector de tarjetas. El lector de huellas lee, pero aún no sirve para entrar.
  Los detalles están en [docs/THINKPAD-E560.md](docs/THINKPAD-E560.md).

### Apple MacBook Pro de 15" (2009)

- Arranca desde una memoria USB (manteniendo pulsada la tecla Opción) y desde su disco interno.
- **Teclado, panel táctil, luces, sonido, cámara y red por cable** (NVIDIA MCP79), con controladores propios de Ru Flux.
- **WiFi**: Broadcom BCM4322, controlador propio, WPA2 en 2,4 GHz, con **Firefox** y vídeo.
- Lo que tarda en arrancar por USB depende de la memoria: con una SanDisk Cruzer Blade, la 0.9.26 lee el sistema (24 MB) en 1,1 segundos;
  con una PNY, la 0.9.6 tardó 109. Para las memorias lentas, la 0.9.14 añadió un atajo que de momento solo se ha comprobado en QEMU.

### Impresora láser Samsung ML-1640

- Imprime por USB con el controlador propio de Samsung SPL2 (600 ppp y 1200 × 600 ppp), desde el panel de impresión del sistema.

Todo se prueba además en QEMU, con una batería automática de pruebas que maneja el escritorio con teclado y ratón.

## Qué trae

| Área | Qué hay |
|---|---|
| Arranque | BIOS (con código MBR propio) y UEFI (`BOOTX64.EFI`, también en los MacBook con Intel) en la misma memoria USB. Si la memoria se desconecta sin querer, el sistema la espera y sigue cuando vuelve |
| Núcleo | x86-64, multitarea apropiativa, hilos, procesos aislados en anillo 3, paginación bajo demanda y **varios núcleos (SMP)**. La memoria, las tareas, las interrupciones, el PCI, la entrada y el gestor de ventanas ya están en Rust |
| Escritorio | Gestor de ventanas con composición, **4 escritorios virtuales**, Alt+Tab, menú de inicio, iconos, menús del botón derecho, papelera, **gestos en el panel táctil** (desplazar con dos dedos, ampliar con tres) y horario de verano, zona horaria y hora de Internet automáticos |
| USB | xHCI, EHCI, UHCI y OHCI, concentradores, conexión en caliente, teclados, ratones, tabletas, mandos, discos, impresoras, adaptadores serie (CDC-ACM, FTDI, PL2303, CP210x, CH340) y cámaras UVC; todo el USB está escrito en Rust |
| WiFi | Controlador propio en Rust para las Intel Centrino 6205, 1000, 6200 y 6300, la Intel 3165 y la Broadcom BCM4322 (MacBook de 2008 a 2010), con WPA2 (CCMP) propio y redes guardadas |
| Red | Pila TCP/IP propia (ARP, IPv4, ICMP, UDP, TCP, DHCP, DNS), Intel e1000/e1000e/8257x/I217/I218, Realtek RTL8139/8168/8169, NVIDIA MCP79/MCP89, virtio, Ethernet USB (CDC-ECM) e Internet por el cable de un Android (RNDIS) o un iPhone |
| Seguridad | Criptografía propia (SHA-2, AES-GCM, X25519, ECDH/ECDSA P-256/P-384, RSA) y cliente TLS 1.3 y 1.2 con los certificados raíz de Mozilla; **guardián de la red** (cortafuegos por programa, con registro de conexiones); cifrado AES-256 opcional de tus datos; **llavero de contraseñas** cifrado que se abre con el PIN del administrador |
| Web apps | Un archivo HTML se puede **instalar como programa**, con su icono, su ventana, sus datos y sus permisos. Funciona con **Corola**, un motor propio en Rust (HTML, CSS, canvas, sonido, red, cámara, GPS, serie USB), sin ningún navegador. Al desinstalarlo no queda nada. Un conversor convierte código, o la respuesta entera de una IA, en una app HTML que funciona |
| Navegador | **Flamboyán**, un navegador propio con pestañas, inspirado en la manera de trabajar de Firefox y sin código suyo: barra que busca y recuerda, marcadores, historial, descargas, bloqueo de rastreadores, permisos por sitio, modo lectura y pestañas privadas. Cada página va en su propio proceso, encerrado por el núcleo. Es joven, solo se ha comprobado en QEMU y no tiene WebGL, WebAssembly ni MP4/WebM; ver [docs/FLAMBOYAN.md](docs/FLAMBOYAN.md) |
| Programas de Linux | **Polen**, una capa de llamadas al sistema de Linux x86-64 con su propio servidor Wayland, ejecuta **Firefox ESR** sin modificar (no incluido; se prepara con un script). Un actualizador comprueba las firmas de Alpine y baja solo lo que ha cambiado; si una versión nueva no abre, se vuelve a la última que funcionó. La suite **LibreOffice** completa se instala desde el menú de inicio (no incluida: cada equipo la baja de Alpine Linux) y se ha usado en un equipo de verdad; ver [docs/LIBREOFFICE.md](docs/LIBREOFFICE.md) |
| Programas de Windows | **Néctar** ejecuta programas `.exe` sencillos de 32 y 64 bits, con su propio cargador PE y una parte de Win32 |
| Oficina | **Escritor** (DOCX y ODT, exporta a PDF con campos de formulario; reescrito en Rust), **lector de PDF** con formularios, anotaciones y **firma con el dedo** (Rust), Hoja, Presentar, Agenda, Editor, Calculadora y Contactos (vCard y CSV) |
| Impresión | Panel de impresión con vista previa y «Guardar como PDF»; librillos A5, con doble cara a mano para las impresoras de una sola cara; impresoras Samsung SPL2 (ML-1640, ML-2240), IPP Everywhere / AirPrint, PCL 5 y PostScript |
| Multimedia | Cámara (fotos, vídeo con sonido), reproductor de música con biblioteca, ecualizador y decodificador MP3 propio, grabadora con codificador MP3 propio y radio por Internet |
| Niños | **Modo niños**: una sesión aparte, limitada a los programas y sitios que elijas y vigilada por el núcleo, y una **Escuela** con matemáticas, inglés, español, geografía, informática y juegos para aprender, de 8 a 14 años |
| Entrada | Administrador con PIN o sesión de invitado; **entrar con la cara** es opcional, con un reconocedor propio (sin redes neuronales) |
| Archivos y rescate | FAT12/16/32 y exFAT para leer y escribir; NTFS, ext2/3/4 e ISO 9660 solo para leer; MBR y GPT; rescate de datos, recuperación de borrados, imágenes y clonado de discos, y análisis de fallos de Windows |
| Más | Motor de JavaScript propio (Colibrí), terminal con unas 75 órdenes, gestor de archivos, monitor del sistema con gráficas por núcleo y de la memoria, programa GPS, red local con carpetas e impresoras compartidas, escritorio remoto, **LUMEN**, un chat de IA que ejecuta **modelos de lenguaje en el propio equipo**, hasta GPT-OSS 20B con 16 GB de memoria, o usa el servicio que elijas, **ESCAQUE** (ajedrez con entrenador y lecciones) y juegos |

## Capturas

LibreOffice Writer en Ru Flux 0.9.26 (QEMU):

![LibreOffice Writer en Ru Flux](docs/screenshots/es/libreoffice.png)

Más programas, en QEMU:

| Acerca de | Monitor del sistema |
|---|---|
| ![Acerca de Ru Flux](docs/screenshots/es/acerca.png) | ![Monitor del sistema](docs/screenshots/es/monitor.png) |

| ESCAQUE, ajedrez con entrenador | Escuela: geografía |
|---|---|
| ![ESCAQUE](docs/screenshots/es/escaque.png) | ![Escuela](docs/screenshots/es/escuela.png) |

| Terminal |
|---|
| ![Terminal](docs/screenshots/es/terminal.png) |

En un ThinkPad X220 de verdad, con versiones 0.x anteriores:

| Escritorio | Escritor y el cambio de escritorio virtual |
|---|---|
| ![Escritorio en el X220](docs/screenshots/x220-desktop.png) | ![Escritor en el X220](docs/screenshots/x220-writer-virtual-desktops.png) |

| Archivos | Ajustes |
|---|---|
| ![Archivos en el X220](docs/screenshots/x220-files.png) | ![Ajustes en el X220](docs/screenshots/x220-settings.png) |

## Lo que aún no hace

Ru Flux es un sistema experimental, anterior a la 1.0. Lee esto antes de probarlo.

- **Probado en pocos equipos.** Además de en QEMU, Ru Flux solo ha funcionado en portátiles ThinkPad X220, ThinkPad Edge y ThinkPad E560 y en
  un MacBook Pro de 2009. Otros PC pueden arrancar, pero a muchos aparatos les faltará el controlador. Pruébalo desde una memoria USB y no lo
  instales en un equipo con datos que necesites.
- **Solo PC x86-64.** No va en los Mac con Apple Silicon ni en ARM. Las versiones para PC de 32 bits y Raspberry Pi 2 que siguen en este
  repositorio son ZunzúnOS 2.20 (C), no Ru Flux.
- **El paso a Rust no ha terminado.** Muchas partes del núcleo y la mayoría de los programas siguen en C. Con varios núcleos hay un único
  cerrojo: los programas corren en paralelo en todos, pero dentro del sistema solo trabaja uno cada vez.
- **El WiFi solo funciona con unas pocas tarjetas Intel y la Broadcom BCM4322**, y con WPA2-Personal (AES/CCMP). La 6205, la 1000 y la 6300 se han
  usado en portátiles de verdad; la 6200 está escrita pero sin probar, y la 3165 (ThinkPad E560) va solo en 2,4 GHz. La Realtek RTL8188CE no
  funciona. Las redes solo WPA3, WPA2-Enterprise y TKIP aún no. El controlador pregunta a la tarjeta en lugar de usar interrupciones. El
  firmware de las tarjetas **no está incluido** (ver más abajo).
- **Sin aceleración gráfica.** Todo lo dibuja el procesador, así que las webs pesadas y los mapas pueden ir lentos en Firefox. Sin vídeo
  protegido con DRM.
- **Sin suspensión ni hibernación.**
- **Hay que desactivar Secure Boot**: el cargador UEFI no está firmado.
- **Entrar con la cara solo se ha comprobado con una cámara simulada.** Es una comodidad, no más seguridad: la cámara no tiene infrarrojos ni
  sensor de profundidad, y el PIN funciona siempre.
- **Ningún filtro web es infalible.** El modo niños no sustituye a un adulto, y ningún maestro ha revisado los contenidos de la Escuela.
- **Las web apps instaladas** aún no tienen gráficos 3D (WebGL), WebAssembly, voz, vídeo MP4 ni videollamadas; el instalador avisa si una app
  los necesita.
- **Firefox no es parte de Ru Flux.** Se prepara con `tools/polen/firefox.sh`, que baja Firefox ESR y las bibliotecas de Alpine Linux que
  necesita, y pide 2 GB de RAM.
- **LibreOffice tampoco es parte de Ru Flux**: es opcional, baja unos 340 MB y pide 2 GB de RAM.
- No escribe en NTFS ni ext; no lee HFS+ ni APFS. Sin paneles táctiles I2C. Sin WiFi en los MacBook con otras tarjetas Broadcom.
- El Escritor se vuelve lento con documentos de cientos de páginas.
- Solo se ha compilado en macOS.
- Los documentos de `docs/` y los comentarios del código están solo en español.

## Compilar y ejecutar

En macOS hace falta el `clang` del sistema, `brew install lld qemu` y la versión de Rust que fija el proyecto (Ru Flux no usa
bibliotecas de terceros, solo el `core` de Rust, compilado desde su código):

```bash
rustup toolchain install 1.100.0 --component rust-src
```

Hacer la imagen del disco:

```bash
make
```

Ejecutarla en QEMU (BIOS):

```bash
make run
```

Ejecutarla en QEMU (UEFI):

```bash
make run-uefi
```

Las pruebas de Rust y la batería completa del escritorio (tarda más de una hora):

```bash
make rust-probar
```

```bash
tools/regresion.sh
```

## Grabarlo en una memoria USB

Lo más fácil es bajar la imagen de la [página de descarga](https://github.com/opentradingtop/ru-flux/releases/tag/v0.9.26) y grabarla con
balenaEtcher en una memoria de 4 GB o más. Si lo has compilado tú, usa el script.

**Esto borra la memoria USB entera.** Sin argumentos, el script enseña los discos externos; después, dile cuál quieres usar:

```bash
tools/grabar-usb.sh
```

```bash
tools/grabar-usb.sh /dev/diskN
```

Para el WiFi, copia en la carpeta `ZUNZUN/FIRMWARE/` de la memoria el firmware de Intel de tu tarjeta, `iwlwifi-6000g2a-6.ucode` (6205),
`iwlwifi-1000-5.ucode` (1000), `iwlwifi-6000-4.ucode` (6200 y 6300) o `iwlwifi-7265D-29.ucode` (3165), del proyecto
[linux-firmware](https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git), junto con su archivo de licencia.

En un MacBook con la Broadcom BCM4322 no hay que copiar nada: con un cable de red o un teléfono (Internet por USB) conectado, pulsa el icono
de la red y después **Ponerlo**. Ru Flux baja el controlador que publicó Broadcom, de los mismos sitios que OpenWrt y Debian, saca de él
el firmware de la tarjeta, lo comprueba y la enciende. Ese firmware no se puede redistribuir, así que no es parte de Ru Flux.

Para arrancar en un PC, abre el menú de arranque (F12 en los ThinkPad; F10, F9, F8 o Esc en otros), elige la memoria USB y desactiva Secure
Boot si arrancas en modo UEFI. En un MacBook con Intel (de 2009 a 2015), mantén pulsada la tecla Opción al encenderlo y elige la memoria. Si un
MacBook Pro de 2009 no la enseña, ejecuta una vez `MAC=1 tools/actualizar-usb.sh /dev/diskN`, que le da un reparto que los Mac aceptan, sin
borrar nada.

## Licencia

Ru Flux se publica con la licencia **0BSD** (ver [LICENSE](LICENSE)): cualquiera puede usarlo, copiarlo, modificarlo y venderlo sin pedir
permiso. Las excepciones están en [NOTICE](NOTICE): la letra VGA de SeaBIOS (LGPL 3.0), los certificados raíz de Mozilla (MPL 2.0), las partes de
las letras Liberation (SIL OFL 1.1) y DejaVu Sans (licencias Bitstream Vera y Arev), la letra Twemoji (CC BY 4.0 y Apache 2.0), las tablas de
radio del controlador Broadcom (ISC) y la biblioteca `core` de Rust (MIT / Apache 2.0).

Los pesos del reconocimiento de caras (`rust/cara/modelo.bin`, `rust/cara/quien.bin`) no contienen fotos; se aprendieron de dos colecciones
de investigación que no se distribuyen aquí, la BioID Face Database y «The Database of Faces» de AT&T Laboratories Cambridge. Consulta sus
condiciones antes de cualquier uso comercial.

Los controladores del WiFi, de la red NVIDIA y de los MacBook son código original. Se consultaron controladores libres de OpenBSD, Linux y
FreeBSD para conocer los números de registro y el orden de encendido, pero no se copió código suyo; `NOTICE` los nombra.

## Autor

Ru Flux y ZunzúnOS son obra de **Tony Fluxá**, que los diseña, dirige su desarrollo y los prueba en equipos de verdad. Se desarrollan con
ayuda de IA.
