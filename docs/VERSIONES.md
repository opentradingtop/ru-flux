# Versiones de Ru Flux y ZunzúnOS

Las cifras están en `user/lib/version.h` (`RU_VERSION` la de Ru Flux, `ZZ_VERSION` la de ZunzúnOS de la que parte) y suben con cada actualización que se graba en la memoria USB o se publica.
Se ve en Acerca de y en la primera línea del registro de arranque (y por tanto en `DIAGNOST.TXT`).

## Ru Flux 0.9.26 — 02/01/2027 (probada en un equipo de verdad)

**LibreOffice completo, opcional.** Writer, Calc, Impress, Draw, Math y Base se instalan desde Inicio → Oficina → LibreOffice: los descarga el equipo de Alpine Linux
(unos 340 MB) y Ru Flux no los lleva. Ver `docs/LIBREOFFICE.md`.

- **Instalar** sigue por donde iba si se corta o se para, y también vale el archivo de otro equipo. **Actualizar LibreOffice** descarga solo lo que cambia y vuelve a la versión
  anterior si la nueva no se abre. Se quita en Configuración.
- Va con el sistema: imprime por el cuadro de Ru Flux, abre los enlaces en Firefox, guarda en Documentos, copia y pega con los demás programas y habla español, inglés o alemán.
- Firefox y LibreOffice pueden estar abiertos a la vez.
- Al apagar o reiniciar con documentos de LibreOffice sin guardar, espera a que se conteste o deja echarse atrás.

**Los programas de Linux ya acortan archivos de los discos.** Al guardar encima de un archivo algo más corto quedaba detrás la cola del anterior, y un documento así salía dañado.
Arreglado en FAT y en exFAT. Además, a esos programas los archivos cifrados les decían 16 bytes de más.

- **Memoria USB que se suelta un momento, con USB 1:** según el instante, la copia en marcha se daba por perdida con un «disco lleno» que no era verdad, en vez de esperar a que volviera. Ya espera.
  Y si falla el disco, dice error de lectura o escritura.
- **Memoria que vuelve cambiada por otro equipo:** el sistema le podía escribir lo que tenía pendiente antes de notar el cambio, y dañar lo nuevo. Ahora la compara entera primero.
- En Desinstalar programas, Firefox y LibreOffice salen los primeros.
- Pruebas nuevas: `tools/libre_test.py`, y los discos en `tools/polen_test.py capa`, que después repasa con las herramientas del Mac.

## Ru Flux 0.9.25 — 02/01/2027

**Los modelos grandes, en el disco de Ru Flux.** Se instala en FAT32, que no admite archivos de más de 4 GB, y GPT-OSS 20B ocupa 12,1.

- **LUMEN guarda los grandes en partes** (`X.gguf.001`, `.002`… de 4.000 MB, el archivo cortado sin más) y los lee como uno solo. En la lista sale uno; Borrar se los lleva todos.
- **Copiar**, en Modelo → Guardados: trae al disco elegido un modelo que está en otro. Dice cuánto falta, se puede parar con Esc sin dejar nada y, al acabar, lo lee otra vez para
  comprobar que es igual. Si era el que se estaba usando, sigue con la copia sin volver a cargarlo.
- **Descargar de Hugging Face** los de más de 4 GB ya funciona en FAT32, también en partes, y sigue donde se quedó si se corta.
- Un modelo que costó mucho cargar se queda más tiempo en la memoria sin usarse: diez veces lo que tardó, y no diez minutos siempre.

**exFAT lee de una vez lo que va seguido en el disco.** Antes pedía cada bloque por su lado, y en una memoria con bloques de 128 KB eso eran dos órdenes cada vez, de 120 y de 8 KB.
En una SanDisk Cruzer Blade, pidiendo igual desde el Mac, da un 25 o 30 % menos; cuánto gana dentro de Ru Flux está sin medir. Los archivos a trozos tampoco se recorren ya desde el principio para cada bloque.

- El registro apunta cómo lee cada disco USB al llegar a 256 MB y a 4 GB: cuántas órdenes y cuánto se va en cada paso.
- Prueba nueva: `tools/partes_test.py`.

## Ru Flux 0.9.24 — 01/01/2027 (GPT-OSS 20B, probado en un ThinkPad E560)

**LUMEN y los modelos de expertos.** La 0.9.23 con esto de más; para probar GPT-OSS 20B en un equipo con 16 GB.

- **LUMEN ejecuta modelos de expertos** en el propio equipo: GPT-OSS, Qwen 3 MoE y Mixtral, y los pesos en MXFP4. Ocupan mucho, pero para cada
  palabra leen solo una parte. Lo que dice LUMEN de la velocidad antes de descargarlos ya lo tiene en cuenta. Ver `docs/LUMEN.md`.
- GPT-OSS 20B sale en los recomendados de Hugging Face. Pide 16 GB de memoria y un disco que no sea FAT32.
- LUMEN ya no enseña como dañados los archivos ocultos `._…` que deja macOS al copiar un modelo a un disco exFAT.
- **Cuentas más finas**, que GPT-OSS necesitaba (su error baja a la mitad o menos; en Qwen2.5 7B se queda igual): lo recordado de la conversación se guarda con una escala cada 8 números en vez de cada 32, y lo que
  entra en los pesos Q4_0, Q8_0 y MXFP4, con una cada 32 en vez de cada 256. Cuesta un tercio más de memoria para recordar y algo de velocidad en
  conversaciones muy largas.
- Probado en el Mac con el GPT-OSS 20B de verdad: elige la misma palabra que llama.cpp en los cuatro largos probados (1, 8, 40 y 160 fichas), contesta
  bien en español a unas 4 fichas por segundo, y la versión para Intel dice lo mismo letra por letra. Dentro de Ru Flux, en QEMU, también: lo carga
  desde un disco exFAT (11.847 MB) y dice lo mismo que en el Mac.
- **Probado el 02/01/2027 en un ThinkPad E560** (i5-6200U, 16 GB): contesta a 2,0 y 2,1 fichas por segundo, sin un fallo en el registro. Cargarlo desde
  una memoria exFAT costó 28 minutos y medio (7,3 MB/s). En el X220 de 16 GB no está probado; LUMEN midió en él casi lo mismo (5.111 MB/s, y 5.033 en el E560).

## Ru Flux 0.9.23 — 01/01/2027 (probada en un ThinkPad E560)

**USB 3 (xHCI): lo que no contesta se reinicia antes de cada intento**, como hacen Linux y Windows. Antes la toma quedaba activa tras el primer fallo y casi todos los intentos siguientes iban
sin reiniciarla. La cámara del ThinkPad E560 sigue sin contestar: tampoco la BIOS se entiende con ella. El registro apunta además cómo deja la BIOS cada toma y, en el
E560, si tiene la cámara activada. El lector de huella de la 0.9.22 lee bien en el equipo.

## Ru Flux 0.9.22 — 01/01/2027 (probada en un ThinkPad E560)

**Primer paso con el lector de huella del ThinkPad E560 (Validity VFS5011, 138a:0011).** El sistema lo prepara, lee el dedo al pasarlo y monta la imagen. Se prueba en Configuración, Entrar
con la cara, Probar el lector. Todavía no sirve para entrar. Necesita `ZUNZUN/FIRMWARE/VFS5011.BIN`, que no viene en Ru Flux y se hace con `tools/huella_datos.py`. Probado con un lector de
mentira (`tools/huella_test.py`); con el de verdad, lee bien desde esta versión. El programa solo lo puede usar el administrador, y las lecturas no se guardan si no se pide.

## Ru Flux 0.9.21 — 01/01/2027 (probada en un ThinkPad E560)

**El panel ALPS del ThinkPad E560 vuelve a mover el puntero.** En la 0.9.20 entraba bien en su modo y mandaba los dedos, pero se leía mal cómo dice que no hay un segundo dedo, y con uno
se veían dos. También se leían mal sus medidas (96 x 53 mm). Las pruebas llevan ahora los paquetes que mandó el panel de verdad. Probada en el equipo el 1/1/2027: los gestos van.

## Ru Flux 0.9.20 — 01/01/2027 (probada en un ThinkPad E560)

**Gestos en el panel del ThinkPad E560, que es de ALPS.** Probada en el equipo el 1/1/2027: el panel no movía el puntero (ver 0.9.21).

- **Paneles táctiles ALPS de la versión 7** (`rust/entrada/alps.rs`): un dedo, el puntero; un toque, pulsar; dos, deslizar la página; tres, acercar o alejar. Abajo a la derecha, o con
  dos dedos, el botón derecho. El TrackPoint y sus tres botones van por el mismo sitio. Si el panel no acepta ese modo, o se sale de él cinco veces, se queda como ratón.
- El registro apunta el primer paquete de cada clase (`ps2: panel ALPS, ...`).

## Ru Flux 0.9.19 — 01/01/2027 (probada en un ThinkPad E560)

**WiFi en el ThinkPad E560.** Probada en el equipo el 1/1/2027: el WiFi va a la primera. Los gestos no, porque el panel no es Synaptics (ver 0.9.20).

- **WiFi Intel 3165** (`rust/nucleo/iwm.rs` y `rust/wifi/ordenes7.rs`), de otra generación que las que ya se llevaban. Redes de 2,4 GHz, abiertas o con WPA2; las de 5 GHz no se
  ven. Necesita `iwlwifi-7265D-29.ucode`, de Intel, en `ZUNZUN/FIRMWARE/`, con su licencia. Si el programa de la tarjeta se cuelga, se arranca otra vez.
- **Panel táctil**: a veces un panel Synaptics se tomaba por un ratón y se quedaba sin gestos. Bastaba con soltar una tecla mientras se le preguntaba, o con que la BIOS lo dejara
  mandando. Ahora se pregunta con el teclado callado y, si no contesta como un Synaptics, se reinicia y se pregunta otra vez. Si aun así no lo es, el registro dice sus firmas.
- **Botones del TrackPoint** en los ThinkPad desde 2014, que van cableados al panel.

Pruebas nuevas: `tools/iwm_test.py` (el controlador de verdad contra una 3165 de mentira: WPA2, datos, cuelgues) y `tools/ps2_test.py` (una tecla en 480 momentos de las preguntas).

## Ru Flux 0.9.18 — 01/01/2027 (probada en un ThinkPad E560)

**Lo que enseñó el primer arranque en el ThinkPad E560.** Probada en el equipo el 1/1/2027: van las teclas Fn, el botón de encender y la impresora. La toma 7 del USB sigue sin contestar.

- **Teclas Fn**: no llegaba ningún aviso, porque en el modo antiguo se los queda la BIOS. En el E560 se pasa a modo ACPI al arrancar.
- **Botón de encender**, también en el E560: pregunta si apagar, como el menú; con la pantalla bloqueada, apaga. En ese modo ya no lo atiende la BIOS.
- **USB 3**: a lo que no acepta su dirección se le prueba también como hacen Linux y Windows (preguntar, reiniciar y empezar), y cada tres fallos se le corta la corriente a su toma. El
  registro dice el código del error. Es por la toma 7 del E560, que por descarte es la cámara.
- **`DIAGACPI.BIN`** se guarda otra vez si el que hay en la memoria es de otro equipo.

## Ru Flux 0.9.17 — 01/01/2027 (probada en un ThinkPad E560)

**Primera tanda para el ThinkPad E560 (20EV, Skylake).** Qué lleva ese equipo, qué va y qué falta: `THINKPAD-E560.md`. En los PC de 64 bits. Arrancada en un E560 el 1/1/2027: van la pantalla, la red por cable y las teclas de calculadora, navegador y carpeta; las de Fn, no (ver 0.9.18).

- **Brillo de la pantalla** con la gráfica Intel de Skylake (HD 520). Antes solo se oscurecía la imagen.
- **Red por cable** Intel I219.
- **Sonido**: la tarjeta de Skylake se reconoce aunque diga ser de otra clase, y se reinicia sin perder el códec.
- **USB 3**: en los Intel sin controlador USB 2 ya no se escribe en unos registros que no son de eso.
- **Teclas especiales de los ThinkPad E560** (micrófono, brillo, radio, ajustes, buscar, programas y archivos): las avisa el controlador del equipo, y cuál es cada una se lee de la tabla
  de la BIOS. Con las de calculadora, navegador, equipo y correo, que valen en cualquier teclado PS/2, se abre el programa. Con la pantalla bloqueada no abren nada.
- **Callar el micrófono** con su tecla: los programas siguen escuchando, pero solo oyen silencio.

Pruebas nuevas: `rust/entrada/thinkpad.rs` (en `make rust-probar`) y `tools/thinkpad_test.py`. QEMU no tiene esa gráfica, esa red ni ese controlador: esas partes solo se han compilado.

## Ru Flux 0.9.16 — 31/12/2026

**Librillos: cualquier documento, en páginas A5 para doblar por la mitad.** En los PC de 64 bits.

- **Imprimir → Librillo**, en todos los programas que imprimen. Pone las páginas de dos en dos en hojas A4 apaisadas (o Carta), ya ordenadas para que al doblar el montón se lean
  seguidas, y con su número al pie (**Numerar páginas** lo quita; si el programa ya las numeraba, no sale dos veces). La vista previa enseña cada cara y por dónde se dobla, y dice
  cuántas hojas hacen falta. Se puede sacar solo un trozo del documento, con «Páginas».
- **Para impresoras que solo imprimen por una cara.** Salen primero todos los anversos; una ventana dice cómo volver a poner las hojas y espera; después salen los dorsos. Viene preparado
  para las láser que dejan las hojas boca abajo, como la Samsung ML-1640: se ponen en la bandeja tal como han salido, sin girarlas. Para las demás se elige si se empieza por la última
  hoja o por la primera, y se recuerda. Lo mejor es probar antes con un documento de cuatro a ocho páginas. Si los dorsos fallan se pueden volver a mandar sin repetir los anversos.
- **Guardado como PDF**, cada anverso va seguido de su dorso: sirve para una impresora que imprima por las dos caras (girando por el lado corto) o para una copistería.
- Las impresoras de agujas y tickets no lo ofrecen: no pueden encoger la letra.
- **A Rust: el programa Impresoras** entero (`rust/programas/impresoras.rs`), con lo que hace falta para imprimir desde cualquier programa en Rust (`rust/programa/impresora.rs`), y las
  cuentas del librillo (`rust/librillo`). Hace lo mismo que el de C: con los mismos clics salen las mismas ventanas y los mismos trabajos. Los botones «Carta» y «Escala de grises» ya no se
  salen de su sitio.
- **Dos fallos de antes, corregidos.** Una impresora de red no se podía añadir por su nombre, solo por su dirección; y la hora de Internet no llegaba a sus servidores, que van por nombre:
  en los dos casos el sistema llamaba a una dirección cualquiera.

Pruebas nuevas: las de `rust/librillo` (en `make rust-probar`; una imprime, da la vuelta, dobla y lee librillos de 1 a 200 páginas) y `tools/librillo_test.py`. Solo se ha probado en QEMU
con impresoras de mentira: falta ver en papel que los dorsos caen en su sitio.

**Flamboyán, un navegador propio.** Pestañas, barra que busca y recuerda, bloqueo de rastreadores, permisos sitio a sitio, vista de lectura y pestañas privadas. La forma de
trabajar se inspira en Firefox; el código es de aquí (Corola pinta, Colibrí ejecuta el JavaScript). Cada página corre en un proceso encerrado por el núcleo. Detalles y límites en `FLAMBOYAN.md`.

- **Está en Inicio → Internet → Flamboyán**, en los PC de 64 bits. El navegador de antes y Firefox siguen igual, y un HTML se abre con doble clic con el mismo programa que antes;
  Flamboyán sale en «Abrir con…».
- **El motor**, también para las apps web instaladas: módulos de JavaScript como en los navegadores (lo exportado es la variable y no una copia, los que se importan uno al otro,
  `await` fuera de una función, `import()` que falla), popovers, y las clases de SVG. Los guiones esperan a las hojas de estilo que vienen por la red.
- **Fallo grave de antes, corregido (discos FAT, el de la memoria de arranque incluido)**: al guardar, crear o mover algo a una carpeta que ya no existe, el sistema apuntaba el
  archivo nuevo en un sitio cualquiera del disco, a veces dentro de otro archivo; en las pruebas estropeó `KERNEL.BIN`, y lo que se movía se perdía. Pasaba, por ejemplo, al desinstalar una
  app web abierta. Ahora da un error y no toca nada.
- **Otro fallo de antes, corregido**: una función `async` que llamaba muy hondo, o que hacía maquetar, podía pasarse de su pila sin aviso.

Pruebas nuevas: `tools/flamboyan_test.py`, `tools/carpeta_test.py` y las de `rust/navega` (dentro de `make rust-probar`). Solo se ha probado en QEMU, no en un equipo de verdad.

## Ru Flux 0.9.15 — 28/12/2026

**Guardar en una carpeta que ya no existe no estropea otros archivos.** Es la 0.9.14 con este arreglo y nada más; conviene ponerla cuanto antes.

- **El fallo**, en los discos FAT (el de la memoria de arranque incluido): al guardar, crear o mover algo a una carpeta que ya no estaba, el sistema apuntaba el archivo nuevo en un
  sitio cualquiera del disco, a veces dentro de otro archivo. En las pruebas estropeó `KERNEL.BIN`, y lo que se movía se perdía. Pasaba, por ejemplo, al desinstalar una app web abierta.
  Ahora da un error y no toca nada. Los discos exFAT no lo tenían.
- Esta versión evita que vuelva a pasar, pero no repara lo que ya estuviera estropeado. Al ponerla se cambian el núcleo y los programas del sistema; los archivos propios no.

Prueba nueva: `tools/carpeta_test.py`. Probada en QEMU, no en un equipo de verdad.

## Ru Flux 0.9.14 — 27/12/2026

**Una memoria USB que se suelta ya no cierra nada.**

- **La memoria que se cae.** Si se suelta un momento, el sistema espera a que vuelva y sigue por donde iba: los programas abiertos siguen, y lo que se estaba guardando se
  termina de guardar. Si tarda, una ventana pide enchufarla otra vez y cuenta los segundos, con un botón para no esperar más. Al volver se comprueba que es la misma y que
  nadie la ha cambiado mientras tanto; si no, no se escribe en ella. A la del sistema se la espera dos minutos y a las demás diez segundos. Al apagar no se espera.
- **El perfil de Firefox** (marcadores, contraseñas, historial). Si falta el disco del sistema al abrirlo, se pide el disco en vez de empezar uno vacío. Nunca se escribe encima
  de un perfil que no sea el que se leyó, y los apartados por dañados se guardan sin borrar los anteriores. El aviso dice si falta el disco o si está lleno.
- **Arranque en el MacBook de 2009 desde la memoria.** El cargador lee solo el núcleo con el USB del Mac, que es lentísimo, y lo demás lo lee ya el sistema con su propio
  controlador. En el simulador, con un USB tan lento como el suyo, la lectura baja de cerca de 100 segundos a unos 7. Con la tecla **T** al salir el nombre del sistema se carga todo como antes.
- **El WiFi de los MacBook de 2008 a 2010**, sin tener que buscar archivos. La ventana de red ofrece ponerlo: descarga el controlador que publicó Broadcom, de los mismos
  sitios que OpenWrt y Debian, saca de él el programa de la tarjeta y comprueba que es el bueno. La tarjeta se enciende sin reiniciar. Sin Internet, se elige el archivo bajado en otro equipo. Desde ahí
  mismo se quita, sin dejar restos. Ese programa sigue sin ir en Ru Flux, porque Broadcom no permite repartirlo.

## Ru Flux 0.9.13 — 26/12/2026 (probada en un X220)

**Lo que faltaba en alemán.** Al probar la 0.9.12 en un X220 quedaban textos en español. Faltaban también en inglés.

- **Actualizar Firefox**: los tres pasos (descargar, rehacer, comprobar).
- **Las carpetas del sistema se ven en el idioma elegido**, como en un Mac: «Capturas» sale como «Bildschirmfotos» en Archivos, en las ventanas de abrir y guardar y en los
  avisos de «guardado en». En el disco se siguen llamando igual (y así las ven el Terminal, Firefox y otros equipos): cambiar de idioma no mueve ni duplica nada. `MODELOS`, la de la IA local, se ve siempre así, porque también la crea uno a mano.
- **Radio**: los países, con su nombre en español, inglés o alemán (antes, siempre en inglés), y «Mi país» es el del idioma y la zona horaria mientras no se elija otro.
- **Apps web instaladas**: elegir archivo, fechas (26.12.2026), calendario, botones y los mensajes del GPS, la cámara y el micrófono.
- **Escritor**: el letrero de los huecos para firmar. **Red local** y **conexiones seguras**: los avisos de error. **Impresoras**: la frase de la página de prueba.
- **Forense**: los títulos del informe (arranque, actualizaciones, pantallazos…). **Rescate**: el informe y los nombres de las carpetas donde deja lo rescatado
  (`RETTUNG-…`, con `RETTUNG.TXT`).
- **Pantalla de inicio**: ya no asoma un segundo en español al encender. Hasta que aparece la memoria con los ajustes no se sabe el idioma, y se espera solo con el reloj
  (4 segundos como mucho).
- **Textos que no cabían**, buscados en todos los programas: avisos de Rescate, Grabadora, Forense y Hoja (algunos también se cortaban en español).
- Los fondos de pantalla del sistema, por su nombre («Dschungel», no `fondo-selva.png`).
- Los nombres que propone el sistema (capturas, dibujos, hojas de cálculo, el informe de Forense, grabaciones de pantalla, el del equipo en la red local) salen en el idioma elegido; los que ya existen no cambian.
- Siguen en español la guía en PDF, las webs para niños y el registro de diagnóstico.

Prueba nueva: `tools/textos_test.py` mira en el código los 3800 textos que se enseñan y falla si alguno no tiene inglés y alemán, o si un programa crea una carpeta sin nombre en esos idiomas (la pasa `tools/regresion.sh`). Además se han
abierto los programas en alemán en una compilación de prueba que apunta cada texto que pinta, pulsando sus botones uno a uno. `tools/aleman_test.py` tiene un caso
nuevo, `inicio`: la memoria aparece tarde y la pantalla de inicio sale directamente en alemán. La grabación se ha ensayado en una imagen del tamaño de la memoria, que arranca
como Mac, como PC y como Eee PC.

## Ru Flux 0.9.12 — 26/12/2026 (probada en un X220)

**En alemán.** El alemán en todo el sistema, y un repaso. En el X220, Firefox baja su alemán de Mozilla. Quedaron textos sin traducir: ver la 0.9.13.

- **Tercer idioma, en todo**: escritorio, programas, Configuración, ayuda, órdenes del Terminal (`hilfe`, `datum`, `kalender`…), Escuela (preguntas, juegos, teclados), páginas de
  inicio del navegador, conversor de HTML, LÉEME de la memoria y sistema de 32 bits. La bandera pasa por español, inglés y alemán, también al iniciar sesión.
- **A la alemana**: 26.12.2026, 1.234,5, los nombres de las funciones de la Hoja (`SUMME`, `WENN`…), y las webs reciben el alemán como idioma preferido.
- **Teclado alemán** (QWERTZ), con ä, ö, ü, ß, @ y €. Se elige aparte del idioma, en Configuración › Idioma y teclado.
- **Firefox en alemán**: su idioma va suelto (medio mega, de Mozilla). Lo ofrece el propio Firefox, o Actualizar Firefox. Detalles en `POLEN.md`.
- **El sistema ocupa menos**: los textos iban repetidos dentro de cada programa. Ahora hay un archivo por idioma: de 35,9 a 22,4 MB, con un idioma más.
- **Hoja y Excel** (fallo de antes): al guardar en XLSX, un decimal dentro de una fórmula (`=A1*1,5`) iba con coma y otros programas no lo entendían. Va con punto.
- **Botones que se ajustan al texto** en Hoja, Presentar y Editor, y nombres cortos en el escritorio para lo que salía cortado («Grabar panta.», «Escritorio r.»).
- **Páginas de inicio del navegador**: rehechas, con tildes y con los enlaces comprobados.
- **El sistema de 32 bits de la memoria también se actualiza** (`tools/actualizar_usb.py`, si la carpeta trae `KERNEL32.BIN` e `INITRD32.BIN`). Ocupa 10,5 MB en vez de 14.
- Se quedan en español la guía en PDF y las webs que se ofrecen a los niños.

Pruebas nuevas: `tools/aleman_test.py`, el caso `de` de `tools/escuela_test.py` y el caso `aleman` de `tools/renueva_test.py` (con un idioma de mentira: el de Mozilla no se
ha descargado). La grabación se ha ensayado en una imagen del tamaño de la memoria, que arranca como Mac, como PC y como Eee PC. Las conversiones de Alquimia (imagen, sonido, vídeo y
documentos) no se han vuelto a comparar con otros programas, porque faltan módulos de Python en el Mac: su código no ha cambiado. `tools/pi_test.py` sabe ya
entrar sin tarjeta SD.

## Ru Flux 0.9.11 — 26/12/2026 (probada en un X220)

**Cada escritorio, en orden.** Los escritorios 2, 3 y 4 ya no repiten los mismos iconos.

- **Escritorios 2, 3 y 4, recogidos**: al entrar solo se ve un triángulo arriba a la izquierda. Un clic saca los encabezados de las secciones, y un clic en cada uno, su
  columna. El 1 empieza como hasta ahora, con los encabezados a la vista. Cada escritorio recuerda lo suyo hasta cerrar la sesión. Al crear o pegar algo en un escritorio
  recogido, se despliega para que se vea. En los equipos de 32 bits hay un solo escritorio: el triángulo sirve allí para recogerlo.
- **Apps web, más parecidas a un navegador**: los campos de texto miden lo mismo que en Chrome, los bordes de colores se ven (la raya de AZULEJO salía blanca) y hay 40 signos
  más para botones. Firefox usa ahora esos mismos signos.
- **Descargar dos veces lo mismo no hace otra copia.**
- **Un ajuste de colores estropeado ya no tira el escritorio**: con un tamaño de letra de cero en `TEMA.TXT`, el escritorio se cerraba al arrancar.
- **WiFi y cable a la vez**: el registro avisaba de paquetes perdidos. No se perdía nada: eran avisos generales de la red que llegaban por el WiFi mientras se usaba el cable.
- **Icono de letras de las apps**: «Calculadora de Suma» es CS, no CD. (Para poner uno propio: Apps web → Ajustar → Icono…)

## Ru Flux 0.9.10 — 26/12/2026 (probada en un X220)

**Lo que enseñó la prueba de la 0.9.9.** En un X220, una app de cartas náuticas instalada baja sus mapas y recibe la posición del GPS por USB.

- **Conversor a HTML**: si se copia solo una parte de lo que da una IA (el JavaScript por un lado, el HTML por otro), cada una va a su pestaña y se juntan. Antes, el
  JavaScript suelto acababa como texto en la página.
- **Cerrar una app web que lleva horas abierta**: una, tras casi tres horas, no se cerraba y hubo que forzarla. Al cerrar se soltaba la memoria pieza a pieza, y eso tarda más
  cuanto más tiempo lleva abierta (en el simulador, de 0,24 s recién abierta a 1,16 s a los siete minutos). Ahora la recoge el sistema de una vez. El atasco del X220 no se ha
  podido repetir: el registro apunta ya cuánto tarda cada parte, por si volviera a pasar.

## Ru Flux 0.9.9 — 26/12/2026 (probada en un X220)

**El conversor de código a HTML, dentro del sistema; y las apps instaladas, con mapas y GPS.** En dos X220, instalar, usar y quitar va bien, pero una app de cartas náuticas
instalada no bajaba mapas ni conectaba con el GPS por USB, y en Firefox sí. El registro lo explicaba: eran dos fallos del sistema, no de la app.

- **Conversor a HTML** (Inicio → Internet). Se pega el código, o la respuesta entera de una IA (LUMEN u otra), y lo reparte solo en HTML, CSS y JavaScript,
  con su título. Se ve funcionando al lado mientras se escribe, y con un botón se descarga en un solo archivo, se instala como programa o se abre en Firefox.
- **Mapas**: algunos servidores exigen una clase de cifrado (P-384) y piden repetir el saludo; el sistema lo dejaba ahí. Ahora sigue. Vale para todo lo que se conecta a Internet
  desde Ru Flux, menos Firefox, que lleva lo suyo.
- **GPS y otros aparatos por USB en una app instalada**: se abrían a una velocidad equivocada. Y si se desenchufa y se vuelve a enchufar, la app se entera, como en un navegador.
- **Marcos (`<iframe>`)** en las apps web: una página dentro de otra, cada una en su propio proceso; si la de dentro se cuelga, la de fuera sigue.
- **Inglés**: 96 textos de la 0.9.7 y la 0.9.8 estaban traducidos pero no llegaban al sistema. Ahora la tabla sale sola al compilar.
- Detalles: el texto de los botones altos sale centrado, y ya no va dentro del sistema un programa que solo era para pruebas (`estres`).

## Ru Flux 0.9.8 — 26/12/2026 (probada en dos X220)

**Desinstalar una app web no deja nada en el equipo.** Al comparar el disco entero antes y después, quedaba un poco.

- **Al desinstalar se va todo**: la app, sus librerías, sus datos y sus permisos, aunque estuviera abierta. El disco ocupa lo mismo que si nunca se hubiera instalado. La
  0.9.7 dejaba tres renglones de permisos con su nombre y las cookies de los sitios de donde bajaba las librerías, mezcladas con las del Navegador.
- **Abrir un HTML sin instalarlo ya no deja una carpeta** por cada archivo. Solo la crea si la página guarda algo.
- **Si se elige conservar los datos**, Apps web los enseña con su tamaño y un botón para borrarlos. Antes se quedaban sin manera de verlos.

## Ru Flux 0.9.7 — 25/12/2026

**Web apps, instaladas como programas.** Se elige un HTML y queda en el menú de Inicio con su icono, su ventana y sus datos, **sin Firefox ni ningún
navegador**. Todo está en `docs/COROLA.md`.

- **Apps web es ahora un instalador.** Elige un HTML, lo busca en los discos o lo baja de una dirección; enseña una ficha con el nombre, el icono, el sitio en el menú y los
  permisos, y guarda con la app sus librerías y los archivos de su carpeta, para que funcione sin conexión. Actualizar conserva los datos.
- **Corola**, el motor que las ejecuta: página, estilos, dibujos, sonido, red y aparatos, escrito desde cero en Rust, con Colibrí para el JavaScript. De 160 HTML
  propios, 137 se abren sin errores. No tiene todavía gráficos 3D, WebAssembly, voz, vídeo MP4 ni videollamadas; la ficha lo avisa.
- **Permisos por app**: Internet, cámara, micrófono, posición, puerto serie y avisos. Se pregunta una sola vez, aunque la app pida veinte cosas a la vez.
- **Abrir con…** tiene dos entradas nuevas para los HTML: «Abrir como app» e «Instalar como app». El doble clic sigue como estaba.
- **Un fallo de seguridad que ya existía, corregido.** Cualquier programa podía darse a sí mismo permiso para salir a Internet, porque el sistema cambiaba la regla antes de
  comprobar quién lo pedía. Ahora solo pueden el escritorio y Configuración, y el instalador únicamente para las apps web.
- **JavaScript (Colibrí)**: `a?.b.c` daba error si no había `a`, cuando debe dar «nada». También lo usa el Navegador JS.
- **El menú de Inicio** pone «Más…» cuando los programas de una sección no caben, y Configuración → Desinstalar programas enseña primero las apps. Caben hasta 200.
- **Desinstalar** borra también los archivos ocultos que deja un Mac al copiar; con ellos dentro, la carpeta se quedaba sin borrar.

## Ru Flux 0.9.6 — 25/12/2026 (probada en un MacBook Pro de 2009)

**Probada en el Mac el 25/12/2026: el WiFi va desde el principio**, con Firefox, varias páginas y vídeo. El programa arranca en 119 ms, a la primera y de la manera de
Broadcom; de 217 000 tramas oídas, ninguna mala. La barra se ve, pero **el arranque desde la memoria tarda**: 109 segundos solo en leer 28 MB con el USB del propio Mac.
**Fallos vistos:** la memoria USB se desconectó sola dos veces en los tres primeros minutos y Firefox, que se ejecuta desde ella, se cerró. Y al abrirlo mientras faltaba, el
sistema creyó que no había perfil, empezó uno vacío y al cerrar lo guardó en lugar del bueno, que quedó apartado como `.MAL` y `.MJL`. Por corregir.

**Lo que falló al probar la 0.9.5 en ese Mac el 24/12/2026**: al elegir la memoria, el Mac estuvo cerca de un minuto sin responder ni enseñar nada antes de
arrancar, y el WiFi no encontró ninguna red.

- **El WiFi llevaba el programa equivocado.** El que Broadcom deja repartir (el 610.812, de linux-firmware) es para tarjetas más nuevas. En la del Mac entra
  entero y se queda parado nada más empezar: el registro lo enseñó cuatro veces, siempre igual, y los de Linux cuentan lo mismo de otra de la misma
  época. Ahora se usa el 666.2, con el que esta misma tarjeta funciona en Linux.
- **Ese programa no se puede repartir.** Son tres archivos (`ucode16_mimo.fw`, `n0initvals16.fw` y `n0bsinitvals16.fw`) que cada uno tiene que sacar por su cuenta;
  cómo, en `docs/MACBOOK.md`. Si solo está el otro, el sistema lo prueba, dice que no vale y pide los que faltan.
- **Dos maneras de poner en marcha la tarjeta**: la de Broadcom y la de Linux. Si con una no arranca, no puede leer la memoria o no oye nada, se prueba la otra.
- **Al reiniciar o apagar el equipo, la tarjeta se deja parada.** En Linux, si se la pilla en marcha, a veces no vuelve a funcionar hasta que se apaga el equipo del todo.
- **Las pruebas no lo vieron porque la tarjeta simulada arrancaba con cualquier programa.** Ahora se queda parada con ese, igual que la de verdad, y lleva
  además los datos de la placa de ese Mac, que tiene el amplificador fuera del chip. Con ellos, la radio propia da las mismas órdenes que la de Broadcom.
- **El arranque en los Mac y en los PC con UEFI.** Desde el primer momento sale el nombre del sistema y una barra que avanza. El cargador ya no hace que el Mac
  busque en todos sus aparatos, y lee el sistema directamente del disco, en trozos grandes; si algo no le cuadra, lo hace como antes. Se creía que el minuto se
  iba en esa búsqueda, y no: el registro, que ahora dice cuánto tarda cada parte, enseña que encontrar el sistema son 45 ms y todo lo demás es leerlo.
- **El registro** cuenta mucho más cuando la tarjeta falla: por dónde va su programa y cómo están sus relojes y su corriente.

## Ru Flux 0.9.5 — 24/12/2026 (probada en un MacBook Pro de 2009)

**Probada en el Mac ese mismo día:** Firefox y la red por cable van bien, desde la memoria y desde el disco de dentro. El WiFi no: el programa de la tarjeta no
llega a arrancar (ver la 0.9.6). Y desde que se elige la memoria hasta que arranca pasa cerca de un minuto con el Mac sin responder.

**El WiFi de los MacBook de 2008 a 2010.** Con la 0.9.4 va ya todo en el MacBook Pro de 2009 menos eso. Su tarjeta es una Broadcom BCM4322 y no tenía
controlador; ahora sí, propio y en Rust. **Está probado con una tarjeta simulada, y todavía no en el Mac.** Detalles y límites, en `docs/MACBOOK.md`.

- **La tarjeta**: se enciende, busca redes, entra con contraseña (WPA2) o en redes abiertas y vuelve sola si se corta. Si se queda colgada, se reinicia; si
  se calienta, vuelve a ajustar la radio; si la apagan con el interruptor, lo dice. Mientras está conectada busca otras redes sin perder lo que llega.
- **Hace falta el programa de Broadcom** (`bcm43xx-0.fw` y `bcm43xx_hdr-0.fw`) en `ZUNZUN/FIRMWARE/`, como el de Intel en los ThinkPad. No va en el sistema.
- **Los números con que se ajusta la radio son de Broadcom**, de su controlador libre, y están en un archivo aparte con su licencia (ver `NOTICE`). El resto es propio.
- **Descargas por WiFi a tirones (fallo desde la 0.8, también en los ThinkPad).** Si el sistema tenía más paquetes que mandar de los que cabían en la tarjeta,
  tiraba los que sobraban sin decirlo, y la otra parte esperaba uno o dos segundos. Ahora esperan su turno. Con la tarjeta simulada, de 0,4 a unos 4 MB/s.
- **Si el punto de acceso no contesta**, se vuelve a probar a los diez segundos y no al minuto. El cifrado del WiFi va el doble de rápido.
- **El registro** enseña qué ha contestado un disco USB cuando contesta mal.

## Ru Flux 0.9.4 — 24/12/2026 (probada en un MacBook Pro de 2009)

**Probada en el Mac ese mismo día:** el teclado y el panel van desde el primer momento, y con ellos todo menos el WiFi. En la sesión
el teclado mandó 1545 informes y el panel 18 272, sin un fallo. Instalada en el disco de dentro, arranca desde él.

**El teclado de ese Mac.** Con la 0.9.3 va todo menos el teclado de dentro y el WiFi, que no tiene controlador. El registro enseñó por qué: el teclado
estuvo avisando toda la sesión (760 informes, ningún error) y era el sistema el que tiraba las teclas.

- **El fallo era del sistema, y estaba desde la 0.9.0.** Los informes de ese teclado llevan un número delante, y en el mismo van las teclas y la de
  Expulsar, que aquí se trata como una de volumen. Se atendía esa y, si el informe llevaba número, no se miraba el resto. Le habría pasado igual a
  cualquier teclado, ratón o mando con las teclas de volumen en el mismo informe numerado.
- **Las pruebas no lo vieron porque el teclado simulado no llevaba número.** Ahora es como el de verdad: con él, la 0.9.3 falla igual que en el Mac y deja en
  el registro las mismas líneas; con la 0.9.4 se crea el PIN, se escribe en el Terminal y se apaga. También se prueba sin número.
- **Preguntarle qué teclas tiene pulsadas**, que en ese Mac no hace falta, queda de reserva: solo si en 20 segundos no ha llegado ninguna, y sin hacer caso a
  un teclado que conteste siempre lo mismo.
- **La luz de mayúsculas** se pide con ese número, y **Fn** se reconoce en cualquiera de los tres códigos que usa Apple.
- **El registro** apunta cómo se describe el teclado. Son datos del aparato: las teclas que se pulsan siguen sin apuntarse.

## Ru Flux 0.9.3 — 24/12/2026 (probada en un MacBook Pro de 2009)

**El teclado y el panel de ese Mac.** Al probar la 0.9.2 en él, el panel dejó de responder a los pocos segundos y el teclado no llegó a escribir nada. Su
registro enseñó un fallo seguro y dejó una causa sin saber.

**Probada en el Mac ese mismo día:** va todo menos el teclado de dentro (ver la 0.9.4) y el WiFi. El panel no se volvió a callar, y ninguno de los
remedios de abajo tuvo que actuar. Qué lo curó no es seguro: o que ya no se le pide que avise solo cuando cambie algo, o que hace de ratón hasta entrar.

- **El otro camino del teclado no llegaba a usarse (fallo de la 0.9.2).** Se retiraba en cuanto llegaba algo. Ahora se compara lo que el teclado dice tener
  pulsado con lo que ha avisado, y si dos veces seguidas no cuadra, se le pregunta siempre. Si vuelve a avisar, se deja de preguntar.
  Aquí ponía que los dos informes que llegaron con la 0.9.2 iban casi seguro en blanco. Era falso: eran una tecla de verdad, y el sistema la tiró.
- **Si un teclado o un panel no avisan, se va probando**: empezar de nuevo, la otra lista del controlador, no contar los dedos y, si no era eso, volver a contarlos.
- **El panel que se calla.** Por qué lo hace en ese Mac no se sabe. Tras cuatro segundos sin decir nada se le repite que cuente los dedos, y cada cinco el controlador
  relee su cola; si nada de eso sirve, hace de ratón. Hasta que se entra en la sesión es un ratón, como al encender el equipo.
- **USB 1.1 (OHCI) más sufrido**: si el controlador deja escrita una cola vieja encima de la nueva, o se deja un aviso sin apuntar, se arregla en vez de quedarse esperando.
- **El registro dice más**: cuántos informes llegan de cada canal y cuántos traen algo, cada 20 segundos los primeros cinco minutos, y cómo son los primeros. Del teclado
  solo se apunta que había algo, nunca qué tecla.

## Ru Flux 0.9.2 — 24/12/2026 (probada en un MacBook Pro de 2009)

**Lo que falló al probar la 0.9.1 en ese Mac el 24/12/2026**: la memoria del sistema se identificaba y no se dejaba leer, ni el teclado ni el panel
respondían, y el equipo se quedó parado al guardar una foto. No era que tardasen en contestar, como se pensó en la 0.9.1.

**Probada en el Mac ese mismo día:** la memoria se abre a la primera, pide el PIN y guarda, y el sistema va bien. El panel se calla a los pocos segundos y
el teclado no escribe (ver la 0.9.3).

- **La memoria que se identifica pero no se lee.** El controlador USB 2 trabaja con una copia de su cola, y el sistema cambiaba la cola cuando él ya había
  terminado, pero a lo mejor aún no la había guardado: su copia pisaba lo nuevo. Imitándolo en el simulador, la 0.9.1 falla igual que en el Mac, y la
  0.9.2 no. Ahora la cola no se toca mientras está en marcha: se añade detrás, como manda la norma.
- **USB 1.1 (OHCI), rehecho de la misma manera.** Además, cada aparato se consulta al ritmo que pide, y no todos mil veces por segundo.
- **Teclado y panel de Apple, con otro camino.** Por qué callan en ese Mac no se sabe todavía. Si el teclado dice que tiene una tecla pulsada pero no
  avisa, el sistema se la pregunta, y prueba con él y con el panel por otra lista del controlador. Si el panel no manda nada al contar los dedos, hace
  de ratón.
- **Una memoria que deja de contestar ya no para el equipo.** Cada operación podía tener a todos esperando minuto y medio, también al escritorio, que mira
  su carpeta en la memoria cada tres segundos. Ahora lo hace aparte, cada unidad lleva su propio cerrojo, y con la que no contesta se deja antes y se
  empieza otra vez. El programa que esté guardando en ella sí espera, y avisa si no ha podido.
- **La pantalla de espera** no repite líneas, y el registro dice en qué paso falla un disco, qué teclados y ratones han mandado algo, y cómo está el
  controlador por dentro.

## Ru Flux 0.9.1 — 24/12/2026 (probada en un MacBook Pro de 2009)

**Arreglos de los USB, después de probar la 0.9.0 en un MacBook Pro de 2009 de verdad.** Los fallos de ese Mac (sin teclado ni panel, la memoria sin
abrir, casi congelado al principio) salen iguales en el simulador si los aparatos tardan unos segundos en contestar. Que sea eso mismo lo que pasa en el
Mac está por comprobar.

- **Lo que no contesta ya no se abandona.** Antes se probaba tres veces en un segundo y se daba por perdido hasta desenchufarlo, y lo de dentro de un
  portátil no se puede desenchufar. Ahora se insiste, cada vez más despacio, y cada tres intentos se le corta la corriente o se le cambia de controlador.
- **Un aparato que no contesta ya no para a los demás.** Teclados y ratones se atienden en una tarea aparte de la que busca aparatos nuevos.
- **Un aparato callado ya no estropea al siguiente**: su toma quedaba encendida y los dos respondían a la vez.
- **Si la memoria del sistema tarda**, la pantalla de espera lo dice, enseña las últimas líneas del registro de los USB (una foto sirve de diagnóstico) y
  deja entrar sin ella, avisando de que lo que se haga se perderá. Antes entraba sola a los 30 segundos y sin avisar.
- **Si la memoria aparece después**, se cargan los ajustes y se guarda `DIAGNOST.TXT`. Si tiene PIN, lo pide, y hasta que se escribe no la abre ningún
  programa. Antes se quedaba abierta sin pedirlo. Lo que se estuviera escribiendo en ese momento no cuenta como PIN.
- **Otra memoria con Ru Flux** sirve si la del arranque no aparece en 15 segundos.
- La cámara avisa si la foto o el vídeo se van a perder al apagar.
- **Copias que se paraban unos segundos con el USB 1.1 de Intel** (portátiles y PC antiguos): el sistema mandaba lo siguiente un instante antes de que el
  controlador diera por cerrado lo anterior, y a veces se perdía. Pasaba también en las versiones de antes.

## Ru Flux 0.9.0 — 24/12/2026 (probada en un MacBook Pro de 2009)

**Arranca también en los MacBook de 2009 a 2015.** Es la misma imagen para todos los equipos. Primera prueba en un MacBook Pro de 2009 de verdad
(24/12/2026): van la red por cable, la cámara, el sonido y un teclado USB. No van su teclado ni su panel, el sistema no llega a abrir la
memoria de la que ha arrancado, y al principio va muy lento; por averiguar. Lo demás, con piezas simuladas: `MACBOOK.md`.

- **Arranque**: el firmware de Apple entrega la pantalla de tres maneras según el año, y ahora se entienden las tres. En las pantallas Retina
  todo se dibuja al doble.
- **Memorias con formato de Mac**: el MacBook Pro de 2009 no enseñaba la memoria al arrancar. Ahora se le puede poner reparto GUID y un volumen de
  arranque de Apple, sin borrar nada (`MAC=1 tools/actualizar-usb.sh`). El cargador busca el sistema en la partición de al lado. Con él, el MacBook Pro de
  2009 la enseña y arranca (24/12/2026).
- **Teclado y panel táctil de Apple**: Fn, la fila de arriba con brillo, volumen y luz del teclado, y los gestos de la 0.8.7. Los ajustes
  salen en Configuración → Panel táctil solo si el equipo es un Mac.
- **Batería, luz del teclado y brillo**, por el controlador de Apple y por las gráficas Intel y NVIDIA.
- **USB 1.1 de tipo OHCI**, el de los Mac de 2009. Hasta ahora solo estaba el de Intel (UHCI). Vale para cualquier PC que lo lleve.
- **Red por cable de los MacBook de 2009 y 2010** (NVIDIA MCP79 y MCP89): controlador nuevo, a 10, 100 y 1000 Mbit/s.
- **Cámara iSight**: la de 2009 entrega a veces sus propios datos con algún byte estropeado, y hasta ahora se descartaba. Ahora se perdonan. También
  se entiende UYVY, el formato de las anteriores.
  Si una cámara solo tiene formatos que no se entienden, el registro dice cuáles.
- **Sonido y NVMe de Apple**: escritos con los datos que hay, sin poder probarlos.
- **Las luces de Bloq Mayús, Bloq Num y Bloq Despl de los teclados USB estaban cambiadas** entre sí, en todos los equipos. Arreglado.
- **No hay WiFi en los Mac**: todos llevan Broadcom. Internet, por cable donde la red es de NVIDIA, y con el cable del móvil en los
  demás. Tampoco va el teclado del MacBook de 12 pulgadas.

## Ru Flux 0.8.9 — 22/12/2026 (probada en el X220: Firefox se actualiza y se abre)

**Firefox vuelve a abrirse, y si una versión no se abre, el sistema vuelve solo a la última que sí.** Son arreglos: no hay programas nuevos.

- **Firefox no se abría después de actualizarlo** (X220 con la 0.8.8: `Couldn't find the application directory`). Eran dos fallos de la 0.8.7:
  - El paquete que hacía *Actualizar Firefox* llevaba una carpeta `/proc` vacía, de Alpine, que tapaba la del sistema; sin ella, Firefox no
    encuentra su propio programa. Ahora esas carpetas no se ponen, se quitan de los paquetes que ya las tengan y, por si acaso, el núcleo
    pone siempre las suyas: **los paquetes ya estropeados también se abren.**
  - El núcleo seguía usando el paquete de antes hasta reiniciar. Por eso el nuevo se dio por bueno sin haberse abierto, y volver al de antes
    tampoco servía hasta apagar. Ahora se mira en cada arranque de Firefox si el paquete es otro.
- **Vuelta automática**: si Firefox termina sin abrir su ventana, o el paquete está estropeado, se abre sin preguntar la última versión que
  funcionaba, con lo que se le había pedido, y Firefox lo dice con una barra. No se borra una versión que funcionaba hasta haber visto abrirse la que
  la sustituye. Si no se abre ninguna de las dos, se deja todo como estaba y se explica qué hacer.
- **El paquete nuevo se comprueba más**: que estén el programa y todas las bibliotecas que pide, y que no traiga nada que tape lo del sistema.
- Si Firefox falla antes de abrir su ventana, al cerrarse no se vuelven a escribir los datos del usuario.
- **Las columnas del escritorio se salían por la derecha** en las pantallas de 1024 puntos, desde que Escuela es la octava. Ahora se estrechan lo
  justo para que quepan todas; si con varias abiertas no hay sitio, se cierra otra.

**Lo que dicen los diagnósticos de la 0.8.8** (X220, 22/12/2026): el sistema, estable, sin errores ni paradas. Lo único que fallaba era Firefox.

## Ru Flux 0.8.8 — 22/12/2026 (probada en el X220: el sistema bien, Firefox no se abría tras actualizarlo)

**Hora sola, Terminal, ajedrez, música, llavero, contactos y modo niños con su Escuela.** Todo está probado en QEMU, con Firefox de verdad
donde hace falta. El llavero, los contactos, ESCAQUE, el reproductor, el modo niños y la Escuela son solo de la versión de 64 bits.

- **Fecha y hora** (Configuración → Fecha y hora): el horario de verano cambia solo, según las reglas de cada zona; si se pide, la hora se toma
  de Internet dos veces al día (se pregunta a varios servidores hasta que dos coinciden); y la zona se cambia sola al ir a otro país, porque las redes WiFi dicen en cuál se está. Todo se
  puede apagar. Hay 109 zonas para elegir. También la siguen Firefox y los programas de Linux.
- **Terminal**: unas 75 órdenes, con las de Linux y su nombre en español; tuberías, redirecciones, comodines, alias, historial y guiones. El
  tabulador completa los nombres. Al abrirse saluda con el logo de Ru Flux en letras y los datos del equipo (`sistema no` lo quita).
- **ESCAQUE** (Juegos): el ajedrez de Tony, con su entrenador y sus lecciones, hecho programa del sistema. Juega igual que el original: se
  comparan miles de posiciones con el de JavaScript. Sin Internet y en español, inglés o alemán.
- **Música**: un reproductor inspirado en los de los años 90, con espectro, ecualizador de diez bandas, listas, azar y repetición; y una
  biblioteca con las grabaciones propias y la música de la memoria y de los discos, por artista, álbum y más oídas. Toca MP3 y WAV.
- **Llavero** (Sistema): contraseñas cifradas (scrypt, ChaCha20 y HMAC) que se abren con el PIN del administrador. Las genera, avisa de las repetidas,
  flojas o viejas, las trae de un navegador (CSV) y hace copias cifradas. Ningún otro programa puede leer su archivo, y los invitados y los
  niños no lo ven. Límite: quien se lleve la memoria puede probar los 10.000 PIN; para eso está el Cifrado de datos.
- **Contactos** (Oficina): con foto, teléfonos, correo y cumpleaños. Un botón abre la conversación en WhatsApp Web (siempre en la misma pestaña
  de Firefox) y otro, el chat de la Red local. Se traen del móvil en vCard o CSV, sin repetirlos.
- **Modo niños** (Configuración → Modo niños; necesita un PIN): una sesión aparte, sin PIN, en la que se abren solo los programas elegidos y se
  sale solo a las webs elegidas, o a todas menos las que cierra el filtro familiar de Cloudflare. Lo hace cumplir el núcleo, también con Firefox.
  Los niños tienen su carpeta y su perfil, y no ven los documentos de los mayores. **Ningún filtro es infalible**: con el familiar se escapan cosas.
- **Escuela**: Matemáticas, Inglés, Lengua, Geografía, Informática y Juegos didácticos, de 8 a 14 años. La edad se pone en Configuración y las
  preguntas van con ella; cada actividad explica los fallos y guarda las estrellas. Entre los juegos hay un robot que se programa.
- **Los puntos de restauración no se podían crear completos si había un PIN**, y al volver a uno antiguo se habrían borrado los ajustes de lo
  que entonces no existía. Arregladas las dos cosas. No llevan dentro el PIN, la cara, las claves WiFi ni el llavero, ni los tocan.
- **Potencias con decimales mal calculadas desde el principio** (`z_exp`, `user/lib/libz.c`): 2^0,5 daba 0,707 en lugar de 1,414 en la
  Calculadora y en la Hoja, y ensuciaba algo el sonido al grabar en MP3. **Conviene repasar las hojas que las usen.**
- **Actualizar Firefox** avisaba de un arreglo del micrófono que no reconocía cuando en realidad Firefox no había cambiado (visto en el Edge).
- El registro (`DIAGNOST.TXT`) ya no apunta direcciones completas de webs ni títulos de páginas: solo el sitio.

**Lo que dicen los diagnósticos de la 0.8.7** (X220 y Edge, 22/12/2026): ni errores ni paradas. En los dos funcionan los gestos de dos y tres
dedos, también en el Edge. Peor espera del sistema: 2 ms en el X220 y 8 ms en el Edge. El bus del X220 iba al 1 % de lo que puede.

Sin hacer: en el Edge la pantalla es de 1366 × 768 y arranca a 1024 × 768, que es lo que ofrece su BIOS.

## Ru Flux 0.8.7 — 22/12/2026 (probada en el X220 y en el ThinkPad Edge)

**Gestos en el panel táctil, el bus de memoria en el Monitor, un modelo local en LUMEN y Firefox que se actualiza.** Todo está
probado en QEMU con aparatos y servidores simulados. En los portátiles, según Tony, parece funcionar todo.

- **Gestos en el panel táctil** (`rust/entrada/panel.rs`): dos dedos que se deslizan desplazan la página, tres que se separan la
  acercan y tres que se juntan la alejan. También: un toque pulsa, un toque con dos dedos es el botón derecho, y dos dedos con Ctrl
  acercan y alejan. Funciona en Firefox, el Lector PDF, el navegador y los programas del sistema. En **Configuración → Panel
  táctil** se apagan o se cambia el sentido. Si el panel no sabe contar dedos, se desplaza con un dedo por el borde
  derecho, y para el zoom queda Ctrl. (El del Edge sí sabe.)
- **El Monitor dice qué frena al equipo**: cuánto se mueve por el bus de memoria, qué parte del tiempo pasa el procesador esperando
  a la memoria (en total y por programa) y cuánto trabaja el disco; y lo resume en una frase. Un medidor del *bus de direcciones*
  no existe como tal: los procesadores no lo cuentan. El tráfico del bus solo lo dan los Intel de 2.ª a 4.ª generación (el X220);
  el Edge da la espera y el disco. Donde no se puede medir, lo dice.
- **LUMEN habla con un modelo que se ejecuta en el propio equipo**, sin red ni clave, con un motor propio (`rust/modelo`). Se buscan
  y se descargan desde LUMEN en **Hugging Face**, y cada archivo dice antes si cabe en la memoria y en el disco y a qué velocidad
  irá aproximadamente. Usa solo el procesador: Ru Flux no sabe calcular con la tarjeta gráfica. Ver `docs/LUMEN.md`.
- **Actualizar Firefox** (Inicio → Sistema, o el botón de *Acerca de Firefox*): busca la versión nueva en Alpine Linux, comprueba la
  firma, descarga solo lo que cambia, hace el paquete y lo estrena la próxima vez que se abre. Guarda la versión anterior y ofrece
  volver a ella si la nueva no arranca. En la página de descargas de Mozilla, un aviso dice que lo de allí no funciona aquí.
  Ver `docs/POLEN.md`.
- **Cámara:** cerrada como buena en el ThinkPad Edge. Los X220 de Tony no la llevan, y el programa ya no da a entender que falle.
- Arreglado de paso: las descargas largas podían pararse a la espera de que el otro lado supiera que volvía a haber sitio (`kernel/net.c`).
- **Arranque por BIOS más resistente** (`boot/bios.S`): un solo error al leer la memoria USB paraba el arranque con «error leyendo el
  sistema». Ahora reinicia el disco y lo intenta hasta ocho veces antes de rendirse.

Sin hacer: modelos Qwen 3.5, Gemma 4, LFM y los de mezcla de expertos (LUMEN los reconoce y avisa de que no sabe ejecutarlos).

## Ru Flux 0.8.6 — 22/12/2026 (WiFi y cámara probadas en el ThinkPad Edge)

**WiFi para el ThinkPad Edge y para otros X220, y la cámara del X220 que no aparece.** En el Edge funcionan las dos, según Tony. En los
X220 la cámara no aparecía porque no la llevan: solo la tenía uno antiguo, averiado.

- **WiFi con la Intel Centrino Wireless-N 1000** (la del Edge, `8086:0084`), **la 6200 y la 6300**, además de la 6205
  (`rust/wifi/modelos.rs`). Cada una carga su propio programa de Intel desde `ZUNZUN/FIRMWARE/`, comprobado por su huella:
  `iwlwifi-1000-5.ucode` la 1000, `iwlwifi-6000-4.ucode` la 6200 y la 6300. Los archivos no van en el sistema.
- **El registro dice qué tarjeta WiFi hay** aunque no se sepa llevar, con su identificación completa.
- **Buscar redes estando conectado ya no debería quedarse a medias:** en cada canal se escuchaba 120 ms, más de lo que la tarjeta
  admite cuando atiende a un router que avisa cada 100.
- **Cámara del X220:** si no aparece, el programa Cámara dice si está desactivada en la BIOS (y dónde se activa) o deja pulsar
  **Buscar la cámara**, que prueba en unos 15-20 segundos lo que Linux hace y Ru Flux no. A la BIOS solo se le pregunta: no se
  le cambia nada. Los pasos y sus resultados quedan en `DIAGNOST.TXT` (`camara:` y `bios:`).
- **La ventana de la red ya no apunta en el registro los nombres de las redes de alrededor.** Era una ayuda para las pruebas que
  se había quedado puesta; además lo llenaba. Ahora solo lo hace con el WiFi simulado.
- Las pruebas de batería y de búsqueda de la cámara (`tools/pruebas/bateria`) llevaban versiones sin compilar y la regresión no lo decía:
  arregladas, y ahora avisa.

Sin hacer: la tarjeta Realtek RTL8188CE, que Lenovo también montó en estos modelos.

## Ru Flux 0.8.5 — 20/12/2026 (probada en el X220, sin bloqueos)

**Para que el sistema no vaya a peor cuanto más se usa Firefox.** Confirmado por Tony en el X220. Sale de los diagnósticos del X220 con el sistema en el SSD: al cerrar
Firefox se reescribían 134 MB en 52 s y otros 34 MB en 13 s, y al abrirlo se tardaba unos 40 s en leerlos.

- **Los datos de Firefox se guardan por cambios** (`user/apps/polen/perfil.c`). Antes se reescribía el perfil entero, y crecía
  con el uso. Ahora hay una copia base y un diario con lo que cambia; se escribe en un hilo aparte, sin parar las ventanas, cada
  3 minutos (antes 10). En QEMU, con un perfil de 128 MB y un disco a la velocidad del X220: al cerrar, de 38,5 s a 11 ms.
- **Los datos están mejor protegidos.** Cada apunte lleva su suma; un corte de luz deja el estado anterior entero. Si el disco da
  errores al leer, se pregunta y no se toca nada; si algo está dañado se usa la copia anterior y lo dañado se aparta, no se
  borra. Si falta sitio al cerrar, se avisa (antes solo quedaba en el registro). Al apagar se espera a Firefox un minuto; eran 25 s,
  menos de lo que tardaba en guardar. Los perfiles anteriores se pasan solos al formato nuevo.
- **Los discos IDE, y los SATA en modo compatible (el SSD del X220), copian por DMA**: el procesador ya no mueve los datos
  palabra a palabra. En QEMU, 46 MB pasan de 4,3 s a 0,25 s. Si el disco no sabe o falla, se sigue como antes.
- **Reparto de memoria nuevo** (`rust/memoria`): por bloques que se parten y se juntan. Con el anterior, cuando ya se había dado la
  vuelta a toda la memoria, pedir varias páginas seguidas costaba hasta 200 veces más; ahora siempre lo mismo.
- **Miles de zonas de memoria por programa** sin coste: crear y soltar una con 20 000 pasa de 787 µs a 3 µs. Borrar un archivo
  ya no recorre su carpeta entera.
- La caché de páginas de Firefox, que está en memoria, se limita a 1/32 de la del equipo (hasta 512 MB), y si falta memoria Firefox
  suelta las pestañas que no se miran.
- El registro anota cada 10 minutos cuánta memoria usa Firefox y la peor espera del equipo, para ver si algo se degrada.
- **Un error del disco ya no pasa por «fin del archivo»** (`kernel/fat.c`). Con un sector ilegible, el archivo parecía más corto:
  copiarlo lo dejaba cortado sin avisar, y moverlo a otra unidad borraba además el original. Ahora da error y el original se queda.
- Los avisos largos se parten en varias líneas; en pantallas pequeñas no cabían.
- El registro anota bien cómo termina un programa con varios hilos: salía «-9» aunque hubiera cerrado con normalidad.
- Pruebas nuevas: `tools/acumula_test.py` (está en `tools/regresion.sh`) y `tools/pruebas/polen/perfil.c`.

Lo que no se ha reproducido en QEMU: la lentitud con Firefox de verdad tras horas de uso. Con él, en sesiones de 4 minutos, la
0.8.4 no se degrada; el efecto del reparto de memoria y de las zonas está medido con programas de prueba.

## Ru Flux 0.8.4 — en la memoria USB desde el 16/12/2026 (privada, en desarrollo)

**El WiFi funciona en el X220.** Probada por Tony el 16/12/2026: la tarjeta arranca, se asocia (canal 7, -54 dBm) y
conecta desde el principio, Firefox abre páginas y el sistema sigue estable. La tarea del WiFi llega a usar 17 KB de sus
32 de pila (con la red ya conectada): cabe con holgura, pero es más de lo que daban las cuentas.

La 0.8.3 paró el sistema en el X220 nada más arrancar («las tareas se han tocado desde fuera del núcleo»), con la luz del
WiFi parpadeando: la tarjeta había arrancado por primera vez, y al pasar a buscar redes la tarea del WiFi se quedó sin pila.
Cada tarea del núcleo tiene 32 KB, y el núcleo apunta al fondo de cada una en qué procesador está; al pasarse, ese dato se
pisaba. El arranque de la tarjeta reservaba 9,4 KB, la parte que la atiende 14,6 KB, y la segunda se llamaba desde dentro
de la primera; con la búsqueda de redes, el registro y el reloj se llegaba a los 32 KB. En QEMU no se veía: el WiFi simulado
no pasa por el arranque de la tarjeta.

- La tarjeta va en memoria del núcleo y no en la pila; su memoria de 4 KB para lo que llega se pide ya a cero, sin pasar por
  la pila.
- Primero se arranca la tarjeta y luego, ya libre ese sitio, se atiende; lo que se monta para atenderla va aparte. En las
  cuentas, la parte que se queda funcionando usaba unos 12 KB; en el X220 llega a 17 KB.
- La tarea del WiFi apunta en el registro cuánta pila ha llegado a usar, y avisa si pasa de tres cuartos.

## Ru Flux 0.8.3 — 16/12/2026 (privada, en desarrollo; paró el sistema en el X220)

Tercera vuelta al WiFi en el X220. Con la 0.8.2 el programa de Intel ya llegaba bien y la calibración funcionaba, pero el
programa normal fallaba nada más empezar a recibir órdenes, y los reintentos no servían: el fallo del primero se quedaba
apuntado y los otros dos se daban por perdidos al momento.

- Los resultados de la calibración se guardan enteros, como OpenBSD; hasta ahora se cortaban a 512 bytes, y si alguno era más
  largo el programa normal lo recibía cortado. Es la única diferencia con OpenBSD que había en lo que se le manda.
- Si la tarjeta falla, se apunta en el registro lo que apunta ella (el nombre del fallo de Intel, dónde y sus datos) y la
  lista de órdenes que le han llegado; al arrancar se espera un momento tras cada orden, para saber cuál ha sido.
- Los reintentos son de verdad (hasta cinco). Si falla con una orden que no es imprescindible (WiMAX, Bluetooth, la luz, un
  resultado de la calibración…), el intento siguiente se la salta; si falla dos veces con una imprescindible, se prueba a
  describir la radio a la tarjeta como lo hace Linux en vez de como OpenBSD.
- Como OpenBSD, el nodo de difusión va antes que la potencia; y, como Linux, un respiro de 5 ms antes de la primera orden.

## Ru Flux 0.8.2 — 16/12/2026 (privada, en desarrollo)

Segunda vuelta al WiFi en el X220. El registro de la 0.8.1 lo dejó claro: de lo cargado dentro de la tarjeta, los primeros
64 KB eran iguales al archivo y lo de después no. En la tarjeta, en 0x10434, estaba lo que el archivo tiene en 0x20434: el
programa se copiaba por trozos de 64 KB, y el trozo siguiente se ponía en la memoria de intercambio mientras la tarjeta
todavía leía el anterior. El aviso de «carga terminada» de la tarjeta son los bits 0 y 1 de FH_INT (como en Linux y
OpenBSD); se borraba el 9, el aviso seguía puesto y cada trozo se daba por terminado al instante.

- Se borra el aviso bueno antes y después de cada carga, y se espera además a que el canal de carga esté parado.
- Cada parte del programa (instrucciones y datos) va de una vez, con una memoria de intercambio de 256 KB, como OpenBSD.
- Antes de poner en marcha la tarjeta se comparan 16 palabras de cada parte con el archivo; si no son iguales, se apunta y
  se vuelve a empezar (hasta tres veces, ahora también para el segundo programa).

## Ru Flux 0.8.1 — 15/12/2026 (privada, en desarrollo)

Arreglos de la primera prueba del WiFi en el X220. Con la 0.8, la tarjeta se veía, se leía su memoria y se cargaba el
archivo de Intel, pero el programa de la tarjeta no daba señales de vida.

- **Se vuelve a pedir la tarjeta antes de cada carga.** Después de leer su memoria, la tarjeta se reinicia, y en ese
  reinicio puede volver a manos de la gestión remota de Intel (AMT), que llevan muchos X220. Linux y OpenBSD la piden otra
  vez («prepare») antes de cargar el programa; la 0.8 solo lo hacía una vez, al principio. Es la causa más probable.
- La carga espera el mismo aviso de fin que esperan Linux y OpenBSD, y cada escritura en la tarjeta lleva una barrera de
  memoria, como en Linux.
- Si aun así no arranca: el registro dice si lo cargado dentro de la tarjeta es igual al archivo, apunta más registros de
  la tarjeta, y se prueba otra vez (tres veces en total).
- **El archivo de Intel también se busca en la memoria USB** cuando el sistema arranca del disco de dentro, y **Instalar**
  lo copia al disco al instalar o actualizar (con la 0.8, el disco de dentro decía «Falta el programa de la tarjeta»).
- **Solo se carga el archivo de Intel exacto:** se comprueba su huella (SHA-256) antes de usarlo. La tarjeta lee y escribe
  en toda la memoria del equipo; un archivo cambiado en una memoria ajena podría tomar el control del sistema.
- Pruebas nuevas en QEMU: la búsqueda del archivo en otra memoria y el rechazo de uno cambiado (`tools/wifi_test.py`, con
  `RU_FIRMWARE_WIFI`), y que Instalar copia la carpeta al instalar y al actualizar.

## Ru Flux 0.8 — 15/12/2026 (privada, en desarrollo)

Fase 5 del plan, primera entrega: **WiFi** con la tarjeta del X220 (Intel Centrino Advanced-N 6205, `8086:0085`). Probada
con un aire de mentira en el Mac y en QEMU (lista de redes, contraseña mala y buena, dirección por DHCP, recordar, entrar
sola y olvidar). **Falta verla en el X220:** QEMU no imita esa tarjeta, así que el controlador de verdad no ha corrido
nunca todavía. Para esta primera prueba el registro (`DIAGNOST.TXT`) apunta cada paso.

**Qué se ve**
- El icono de la red de la barra abre la ventana de **Red** con una parte **WiFi**: las redes a la vista con su señal y su
  seguridad (abierta, WPA2...). Se pulsa una, se escribe la contraseña (sale con asteriscos) e Intro o **Conectar**.
- Si la contraseña no es correcta, lo dice en rojo. Al entrar, aviso en la barra («Conectada a la red WiFi ...»).
- Las redes en las que se ha entrado se **recuerdan** (marcadas con `*`): al arrancar, o si se pierde la conexión, se
  entra sola en la mejor que esté cerca. **Desconectar** deja de intentarlo hasta que se pida; **Olvidar** la borra.
- Con cable y WiFi a la vez se usa el cable; si se quita el cable, se pasa al WiFi solo.
- Solo el administrador cambia de red; los invitados la usan.
- Seguridad: redes abiertas y **WPA2 personal** (la de casa y la de casi todos los routers). WPA3, WEP y las de empresa
  (usuario y contraseña) salen en la lista como «no compatible». De momento solo 2,4 GHz (los canales que permite la tarjeta: en Europa, del 1 al 13).

**El archivo de Intel**
- La tarjeta no funciona sin un programa de Intel que se carga dentro de ella (`iwlwifi-6000g2a-6.ucode`, versión
  18.168.6.1). No va en el sistema ni en el repositorio: se copia en la memoria, en `ZUNZUN/FIRMWARE/`, con su licencia
  (`LICENCE.iwlwifi-firmware`), que permite copiarlo sin cambiarlo. Sin él la ventana dice «Falta el programa de la tarjeta: ZUNZUN/FIRMWARE».
- Todo lo demás es propio y está en Rust: el controlador (`rust/nucleo/wifi.rs`), y las tramas, las órdenes de la tarjeta,
  el saludo de WPA2 (EAPOL), el cifrado CCMP y la lista de redes (`rust/wifi`, sin `unsafe`). El controlador de OpenBSD
  (`iwn`, licencia ISC) sirvió solo de guía para el orden de los pasos y el sitio de cada dato.

**Privacidad**
- No se guarda la contraseña: se guarda la clave de la red que sale de ella (PMK), en `/sys/ZUNZUN/WIFI.TXT`. Ningún
  programa puede leer ese archivo. No va cifrado con el cifrado de la memoria, porque hace falta antes de entrar con el
  PIN (como el PIN mismo): quien tenga la memoria en la mano puede sacar de ahí la clave de las redes recordadas.
- El registro apunta solo la mitad de la MAC de la tarjeta.

**Pruebas**
- `rust/wifi`: 25 pruebas en el Mac (`make rust-probar`), con un router de mentira (`rust/wifi/simulada.rs`) que hace todo
  el saludo de WPA2 y el DHCP.
- `tools/wifi_test.py` en QEMU (en la regresión): con `ZUNZUN/WIFI-SIMULADA.TXT` en la memoria, el núcleo crea una tarjeta
  de mentira con tres redes («Casa de pruebas», WPA2; «Cafeteria», abierta; «Vecino antiguo», WEP).
- Impr Pant ahora avisa en la barra en cuanto guarda la captura (antes el aviso esperaba al siguiente dibujo).

**Cambia el orden del plan:** la Hoja y Presentar, que iban a ser la 0.8 y la 0.9, pasan a después del WiFi.

## Ru Flux 0.7 — 15/12/2026 (privada, en desarrollo)

Fase 7 del plan, segunda entrega: **el Escritor nuevo**, un procesador de textos que se ve como quedará en papel. Lleva
también los arreglos de Impr Pant que iban a ser la 0.6.2. Probada en QEMU (escribir, dar formato, tabla, campo, imagen,
pie con número de página, guardar en DOCX, PDF y ODT, buscar y cambiar) y en el Mac: TextEdit abre el DOCX y el ODT, y
Vista Previa el PDF, con su campo para rellenar. **Falta verlo en el X220.**

**Escritor**
- **Páginas A4 (o carta) como en papel**, con márgenes, zoom (25–400 % o ajustado al ancho) y el número de página y de
  palabras abajo. Letras Liberation (Sans, Serif y Mono, que miden igual que Arial, Times y Courier), suavizadas, con
  negrita y cursiva de verdad; griego, flechas y símbolos con DejaVu.
- **Formato:** estilos (Normal, Título, Subtítulo, Título 1–3, Cita, Código), tipo y tamaño de letra, negrita, cursiva,
  subrayado, tachado, superíndice y subíndice, color del texto y resaltado; alinear a la izquierda, centro, derecha o
  justificado; interlineado; sangría; listas de viñetas y numeradas (1. / a. / i.) con niveles.
- **Insertar:** tablas (se elige el tamaño en una cuadrícula; Tab salta de celda; filas y columnas se añaden y quitan),
  imágenes (PNG, JPEG, GIF; también pegadas del portapapeles, por ejemplo una captura de pantalla), salto de página,
  índice automático con los títulos y su página, número de página y total de páginas, enlaces, la fecha de hoy y símbolos.
- **Cabecera y pie de página:** doble clic en el margen de arriba o de abajo (o menú Formato); Esc vuelve al texto.
- **Formularios:** campos de texto, casillas, opciones, listas desplegables y sitios para firmar. Se rellenan con un clic
  y se cambian con el botón derecho. Al exportar a PDF salen como campos de verdad, que se rellenan en el Lector PDF, en
  Vista Previa o en Acrobat; el sitio para firmar se firma después en el Lector PDF.
- **Editar:** deshacer y rehacer, cortar, copiar y pegar (con formato dentro del Escritor), seleccionar con el ratón
  (doble clic: palabra; triple: párrafo), buscar y buscar y cambiar (sin distinguir tildes ni mayúsculas, si no se pide).
- **Archivos:** guarda en **DOCX** (Word, por omisión) y **ODT** (LibreOffice); exporta a **PDF** (con índice lateral,
  enlaces y campos), TXT, Markdown, HTML y RTF. Abre DOCX, ODT, TXT, Markdown, RTF, HTML y los libros `.zes` del Escritor
  de antes (cada sección pasa a ser un título con su texto). Una vez guardado a mano, se guarda solo unos segundos después
  de dejar de escribir. Al cerrar con cambios pregunta si se guardan. Imprimir pasa por el Lector PDF.
- **Atajos:** los de siempre (Ctrl+S, Ctrl+O, Ctrl+N, Ctrl+P, Ctrl+Z, Ctrl+Y, Ctrl+B, Ctrl+I, Ctrl+U, Ctrl+F, Ctrl+H...);
  la lista completa en el menú **Ayuda** o con F1.
- Cómo está hecho: el documento, las páginas, el dibujo y los formatos están en Rust (`rust/oficina`, que servirá también a
  la Hoja y a Presentar, y `rust/escritor`); `user/apps/escritor.c` es solo la ventana. 14 pruebas en el Mac
  (`make rust-probar`) y `tools/escritor_test.py` en QEMU.
- Los sistemas de 32 bits y la Raspberry Pi siguen con el Escritor de libros de antes.
- Límite conocido: el Escritor rehace todas las páginas con cada tecla. Con 113 páginas tarda unos 10 ms por tecla en el
  Mac (en el X220, unas cuatro veces más); con documentos de cientos de páginas puede notarse al escribir.

**Impr Pant (lo que iba a ser la 0.6.2)**
- En QEMU la tecla captura con teclado PS/2 y USB; en el X220 no se ha encontrado por qué no hacía nada. Ahora el registro
  del sistema (y `DIAGNOST.TXT`) dice si la tecla llega (`teclado: Impr Pant llega (PS/2)` o `(USB)`) y apunta, una vez
  cada una, las teclas que llegan y no hacen nada (`teclado: tecla sin uso, ...`).
- **Atajos de reserva:** **Win+Mayús+3** captura la pantalla entera y **Win+Mayús+4** la ventana activa (como en el Mac).
  Salen en la ayuda de Configuración.
- La tecla Pausa ya no se lee como Ctrl + Bloq Num.

## Ru Flux 0.6.1 — 15/12/2026 (privada, en desarrollo)

Arregla dos fallos de la 0.6 vistos en el X220 (rellenar y firmar con el dedo funcionó bien):

- **Guardar como.** El diálogo solo tenía «Cancelar» y «Abrir», y no dejaba poner un nombre nuevo. Ahora es un diálogo de
  guardar: casilla «Nombre:» con el nombre del documento ya escrito (el cursor antes de `.pdf`), botón «Guardar», y se puede
  elegir otra carpeta. Si el archivo ya existe pregunta antes de reemplazarlo. Así se guarda el cuestionario rellenado y firmado
  aparte y el original queda sin tocar. Lo usa el Lector PDF; los demás programas pueden usarlo (`z_pick_save`).
- **Las firmas y notas ya guardadas se pueden elegir, mover y quitar.** Al abrir un PDF firmado, pulsar sobre la firma pinchaba
  el campo de firma de debajo y empezaba otra: al guardar quedaban las dos, una encima de otra. Ahora las anotaciones que ya
  trae el PDF (las de Ru Flux y las de otros programas: firmas, sellos, textos, dibujos, subrayados) se eligen con un clic: la
  firma se mueve y cambia de tamaño, el texto se mueve y se cambia con doble clic, y cualquiera se quita con Supr o con el
  botón derecho. Ctrl+Z la vuelve a poner. Al guardar, la quitada sale de la página (sigue dentro del archivo, en la parte
  original, como hace Acrobat). Cada nota lleva un nombre único con la fecha, para que no se repita en otra sesión.
- La lista de firmas guardadas tiene título, y el cuestionario de prueba (`tools/firmar_test.py`) ya no tiene mal contadas
  las longitudes de sus dibujos (Vista Previa avisaba).

Probada en QEMU: rellenar, firmar, «Guardar como» con otro nombre, abrir lo guardado, quitar la firma, firmar otra vez y
guardar; Vista Previa ve **una sola firma** y el cuestionario sin rellenar sigue igual. También con el documento firmado en el
X220: sus dos firmas superpuestas salen como dos notas y se pueden quitar.

## Ru Flux 0.6 — 15/12/2026 (privada, en desarrollo)

Fase 7 del plan, primera entrega: **rellenar y firmar PDF**. Probada en QEMU (rellenar, firmar con el ratón y guardar) y con
Vista Previa del Mac, que lee todo lo que guarda Ru Flux. **El modo dedo del panel táctil solo se puede probar en el X220.**

- **Formularios PDF en el Lector PDF.** Los campos se ven en azul claro, como en el Mac. Pulsar un campo y escribir; el
  tabulador pasa al siguiente. Las casillas y opciones se marcan con un clic y las listas se eligen en un menú. Los campos
  obligatorios vacíos llevan un borde naranja.
- **Escribir, ✓ y ✗ en cualquier sitio**, también en PDF sin campos o escaneados: botones **Texto** y **Marca**. Lo puesto se
  mueve arrastrándolo, se cambia con doble clic y se quita con Supr o con el botón derecho. Ctrl+Z deshace.
- **Firmar.** Botón **Firmar**, o pulsar un campo de firma. La primera vez se crea la firma: en el X220 con el dedo sobre el panel
  táctil, como en el Mac (Ru Flux pone el panel en "modo dedo" mientras se firma, con posición y presión, y luego lo devuelve a
  ratón); en otros equipos, arrastrando con el ratón. Se pueden guardar hasta seis. La firma va dentro del PDF como trazos, no
  como foto. Se mueve arrastrándola y cambia de tamaño desde la esquina.
- **Guardar** añade lo nuevo al final del archivo y deja el original intacto dentro, como Acrobat. Si el archivo no se puede
  escribir, va a Documentos. También **Guardar como** y **Guardar el texto**.
- Las firmas se guardan en `ZUNZUN/FIRMAS.TXT`, en la memoria; en la sesión de invitado, en su carpeta de paso, que se borra al
  salir.
- Todavía no: PDF cifrados (se ven, pero no se cambian), formularios solo XFA (se escribe encima, pero sus campos no se rellenan)
  y firma con certificado (FNMT o DNIe). Los campos de varias líneas se escriben en una sola casilla, y el texto se reparte en
  líneas al guardarlo.
- En los PC de 32 bits el Lector PDF sigue igual que antes: solo ve.
- Código nuevo en Rust: leer y escribir PDF (`rust/pdf`), lo que une el lector con eso y la ventana de firmar (`rust/lector`), y el
  modo dedo del panel Synaptics (`rust/entrada`, `rust/nucleo/entrada.rs`). Al arrancar, si hay panel Synaptics, el registro lo
  dice (`ps2: panel Synaptics ...`).

## Ru Flux 0.5.2 — 15/12/2026 (privada, en desarrollo)

Lo que dijo la 0.5.1 en el X220: la corriente USB de dentro ya estaba encendida, las patillas del chipset están igual que las deja
coreboot (con el que la cámara funciona) y la toma de la cámara (puerto 13 del chipset, toma 6 del concentrador de 00:1a.0) tiene
corriente pero nada conectado. El firmware no tiene código para la cámara. El Bluetooth y el módem sí están apagados en el
controlador del ThinkPad (DCBD y DCWW a 0), y por eso tampoco aparecen.

- **Puerto de la cámara en el chipset.** Se lee qué puertos USB tiene desactivados el chipset (USBPDO) y, si es el de la cámara,
  se activa. Solo en el X220. En el X220 no lo estaba (USBPDO `c0`): la cámara queda aparcada (con Debian funciona; ver PLAN).
- En el registro, además, la configuración USB del chipset y de cada controlador EHCI. Leerla no cambia nada.

## Ru Flux 0.5.1 — 15/12/2026 (privada, en desarrollo)

Lo que salió al probar la 0.5 en el X220: la cámara no aparece, ni en modo BIOS ni en UEFI. No es el programa: el sistema no la
recibe por el USB, y tampoco el Bluetooth ni el módem. En los registros antiguos solo se vio una vez, el 26/11/2026, con ZunzúnOS
y con Windows en el disco del equipo. Estos aparatos de dentro los alimenta el controlador del ThinkPad (EC), y Windows y Linux
ejecutan para ello el código del firmware (AML), que Ru Flux no ejecuta.

- **Corriente de los USB de dentro del X220.** Al arrancar, si el controlador la tiene apagada (registro 0x3b, bit 4, como lo
  describe coreboot), se enciende. Solo en el X220; los radios (Bluetooth, módem) no se tocan.
- **Más pistas en el registro, para lo que falte:** el estado de cada toma de los concentradores USB (al darles corriente y a los
  20 s), el controlador del ThinkPad entero y los nombres que le da el firmware, y las patillas del chipset. Leerlos no cambia nada.
- **`DIAGACPI.BIN`** en la memoria, junto a `DIAGNOST.TXT`: las tablas del firmware (DSDT, SSDT, ECDT), para ver en el Mac qué
  hace Windows para encender la cámara. Se guarda una vez; no lleva datos personales.

## Ru Flux 0.5 — 15/12/2026 (privada, en desarrollo)

Fase 4 del plan: cámara, micrófono y entrar con la cara. **Probada solo con una cámara y un micrófono simulados. El reconocimiento se ha
ajustado con fotos de gente de verdad, pero la cámara del X220 no se ha visto aún.**

**Cámara y micrófono**
- Programa nuevo **Cámara** (Inicio → Multimedia → Cámara): verse como en un espejo, elegir el tamaño, hacer **fotos** y grabar
  **vídeos con sonido**. Van a `Fotos` y `Videos`, dentro de los documentos, y no salen del revés. No usa la red. Los vídeos (AVI) se
  abren con Vídeo.
- **Firefox ve la cámara y el micrófono**, como en cualquier equipo: es lo que piden las videollamadas de WhatsApp Web. Probado con una
  página que se llama a sí misma; con WhatsApp, no.
- **Permiso por programa.** La primera vez que un programa quiere la cámara o el micrófono, se pregunta, con el nombre del programa.
  Se recuerda y se cambia en Configuración → Conexiones. Cámara y Grabadora, que son del sistema y solo hacen eso, no preguntan. Un
  programa que no es del sistema sale siempre como tal, aunque se llame igual que uno que sí lo es.
- **Avisos rojos en la barra** mientras haya una cámara o un micrófono encendidos, sea cual sea el programa. Los da el núcleo.
- La cámara la usa un programa cada vez; si se cierra o se cuelga, se apaga sola. El micrófono lo pueden usar varios. Los invitados no
  pueden usar ninguno de los dos.
- Micrófonos con un lado del revés (los dos canales se anulaban al mezclarlos): se nota y se arregla solo.

**Entrar con la cara** (Configuración → Entrar con la cara). Apagado mientras no se registre una.
- Se registra mirando a la cámara unos segundos y moviendo un poco la cabeza. Desde entonces, al encender y al volver del
  salvapantallas, basta mirar. Se puede probar, repetir y borrar.
- El PIN vale siempre, y los datos cifrados siguen pidiendo su frase. **Es más cómodo, no más seguro**: una cámara corriente no ve el
  relieve. Se pide un parpadeo, que descarta una foto, pero un vídeo o alguien muy parecido podrían engañarla.
- Tras 100 imágenes de una cara que no es la registrada, solo vale el PIN hasta que se escriba.
- **Aprende sola.** Si un día no te reconoce (otra luz, otro peinado, las gafas) y escribes bien el PIN, se queda con cómo se te veía y
  lo dice. Solo si ya te parecías bastante a lo registrado, que no cambia nunca: así no se va pareciendo a otra persona.
- Cuánto acierta, medido con 62 personas de dos colecciones de fotos: registrándose un día y volviendo otro con otra luz, entra 7 de
  cada 10 veces; cuando ya ha aprendido, 8 de cada 10. Si no, el PIN. Con la cara de otra persona, ninguna de 793.
- No se guarda ninguna foto, solo números, en un archivo que ningún programa puede leer. Lo compara el núcleo. Nada sale del equipo.

**Por dentro** (todo en Rust): vídeo USB para USB 2 y 3, con YUY2 y JPEG (`rust/nucleo/usb/camara.rs`, `rust/usb/video.rs`); el
micrófono (`rust/nucleo/microfono.rs`, `rust/sonido`); la cámara y la tarjeta de sonido que ven los programas de Linux
(`rust/nucleo/usb/v4l.rs`, `rust/polen/alsa.rs`); y el reconocimiento de caras (`rust/cara`), escrito desde cero y sin redes neuronales:
son sumas, con unos pesos aprendidos en el Mac de dos colecciones hechas para investigar (BioID y la de AT&T). En el sistema van los
pesos, no las fotos. Si se pierde un paquete de vídeo se descarta esa imagen y no se enseña a medias.

## Ru Flux 0.4.2 — 14/12/2026 (privada, en desarrollo)

Lo que salió al probar la 0.4.1 en el X220: todo bien (clics, GPS en ARPA, pegar en el Terminal, quitar y poner el dock, y las dos
pruebas de `estres` con los 4 núcleos y 0 fallos), menos los mapas de ARPA.

- **Mapas de ARPA.** No era del sistema: OpenStreetMap rechaza ahora ("Access blocked") las páginas que no dicen de dónde vienen, y
  una abierta desde un archivo no puede decirlo. Abierta así, ARPA usa TopPlusOpen, el mapa abierto del servicio geodésico alemán
  (BKG), y nombra la fuente al pie; publicada en la web, sigue con OpenStreetMap. Donde ese mapa tiene menos detalle (fuera de
  Europa), amplía el último nivel que hay. La app va en la memoria USB, no en este repositorio.
- **El registro ya no pierde el arranque.** Guarda lo último, y una prueba larga lo llenaba y borraba el principio, que es lo que
  hace falta para un diagnóstico. Ahora los primeros 16 KB se guardan aparte y se avisa de lo que falta en medio.
- `apagar` y `reiniciar` en el Terminal también guardan `DIAGNOST.TXT`, como Inicio → Apagar.
- Desde el Mac, `tools/actualizar-usb.sh` ya no depende de cómo reparta macOS los huecos de la memoria: se asegura de que el sistema
  quede en un solo trozo, que es lo que necesita el arranque, y lo comprueba en el disco antes de cambiar nada.

## Ru Flux 0.4.1 — 14/12/2026 (privada, en desarrollo)

Lo que salió al probar la 0.4 en el X220. El G-MOUSE, bien: lo encontró solo y dio la posición.

- **Ratones USB que perdían clics.** Muchos ratones mandan informes de 4 bytes. El USB nuevo pedía 8 como mínimo, así que esperaba
  a juntar dos informes, usaba el primero y tiraba el segundo: el clic llegaba tarde y el soltar no llegaba. Ahora pide lo que mide
  el informe, que lo dice el propio ratón, y lo apunta en el registro. Prueba nueva: `tools/raton_test.py`.
- Archivos: **Apps web** en Lugares. Las web apps están en `PROGRAMAS`, y por ese nombre no había manera de encontrarlas.
- Desde el Mac, `tools/actualizar-usb.sh` pone la versión nueva en una memoria que ya lleva Ru Flux sin borrar nada.

## Ru Flux 0.4 — 14/12/2026 (privada, en desarrollo)

Fase 3 del plan: todo el USB en Rust y GPS. Y lo que salió al probar la 0.3 en el X220.

**GPS**
- Programa nuevo **GPS** (Sistema → GPS): posición, velocidad en km/h y nudos, rumbo, altura, margen de error, hora universal, el
  cielo con los satélites y la fuerza con que se oye cada uno. "Copiar la posición" la deja lista para pegar en un mapa. Busca solo
  el receptor y su velocidad, y aguanta que se desenchufe. No usa la red.
- **Firefox lee el GPS de dos maneras.** Por el puerto serie (Web Serial), que es como lo hace la web app ARPA: Firefox pregunta
  y deja elegir el puerto. Y por la ubicación del navegador: si hay un GPS enchufado, la posición sale de él y no de Internet.
  Las dos a la vez y con el programa GPS abierto. Solo Firefox ve los puertos serie; los demás programas de Linux, no.
- Orden `serie` en el Terminal: los puertos que hay, y lo que llega por uno.
- Puertos serie USB: CDC-ACM (el u-blox 7 del G-MOUSE), FTDI, PL2303, CP210x y CH340.

**USB en Rust:** los controladores de USB 1, 2 y 3, concentradores, discos, teclados, ratones, mandos, impresora, iPhone y
adaptadores de red (`rust/usb`, sin `unsafe` y con pruebas propias, y `rust/nucleo/usb`). Sustituyen a siete archivos en C. Cada
uno se comparó con el anterior: hacen lo mismo y a la misma velocidad.

**Corregido, visto en el X220**
- Las teclas de volumen y silencio del ThinkPad.
- Pegar en el Terminal (Ctrl+V, botón derecho o botón central) y copiar lo que se selecciona.
- Firefox: en su panel de imprimir ya no hay una lista con una sola cosa. Dice que la impresora, o guardar como PDF, se elige en la
  ventana siguiente, y el botón es "Imprimir…", con puntos suspensivos.

**Corregido de paso**
- Tras desenchufar cuatro veces un adaptador de red USB, el siguiente no se podía usar de repuesto; y si era la única red, al
  volver a enchufarlo seguía con la dirección antigua en vez de pedir otra.

## Ru Flux 0.3 — 14/12/2026 (privada, en desarrollo)

Fase 2 del plan: el sistema usa todos los núcleos del procesador.

**Varios núcleos a la vez**
- Al arrancar se ponen en marcha todos los núcleos e hilos que anuncia el equipo, hasta 32 (el X220 tiene 2 núcleos y 4
  hilos). Los programas se reparten solos entre ellos, y uno con varios hilos puede usarlos todos a la vez. Firefox ve
  cuántos hay y reparte su trabajo.
- Cada programa vuelve, si puede, al núcleo en el que estaba; y se ocupan antes los núcleos libres que el segundo hilo de uno
  ya ocupado. Un núcleo sin nada que hacer se para del todo, sin reloj, para no gastar batería.
- Dentro del sistema sigue trabajando un solo núcleo cada vez (leer un archivo, la red, pintar ventanas). Es a propósito: todo
  lo que queda en C puede seguir dando por hecho que está solo. Cada módulo que pase a Rust irá trayendo su propio cerrojo.
- Configuración → Sistema: cuántos núcleos se usan. Lo normal es todos; con uno se comporta como antes, por si algún equipo
  diera problemas. Se recuerda al volver a arrancar.

**Monitor del sistema:** una gráfica por núcleo, el uso total del procesador y lo que gasta ahora cada programa. El tiempo de
los hilos que ya han terminado se suma al de su programa (antes se perdía).

**En Rust:** la memoria (`rust/memoria`), el reparto de tareas, el cerrojo del sistema y la lista de procesadores
(`rust/nucleos`), sin `unsafe` y con pruebas propias; y sus enlaces con el hardware en `rust/nucleo`: `memoria.rs`, `cpu.rs`,
`nucleos.rs`, `tareas.rs` y `procesos.rs`. Sustituyen a `mm.c`, `kmem.c`, `cpu.c` y `sched.c`, que se quedan para los sistemas
de 32 bits y la Raspberry.

**Más seguro de paso**
- Cada pila del núcleo lleva una marca al final: si se desborda, el sistema lo dice en vez de estropear otra cosa en silencio.
- Un fallo doble o un fallo grave con varios núcleos para a todos, y el aviso se puede leer.
- Esperar un archivo o la red ocupados ya no gasta procesador: quien espera se duerme.

**Corregido para que varios hilos convivan:** la memoria que piden los programas propios (`malloc`) no estaba preparada para
dos hilos a la vez; un hilo propio que terminaba se quedaba dando vueltas; y en Néctar dos hilos podían llevarse el mismo aviso
(evento, semáforo o mutex de Windows). En Polen, una de las operaciones con las que los hilos de Linux se avisan entre sí
(`FUTEX_WAKE_OP`) se hacía en dos pasos y otro núcleo podía colarse en medio.

**Corregido en Polen:** si la pregunta de permiso de Internet salía justo al abrirse Firefox, la ventana se quedaba a medio
maximizar.

Pruebas nuevas: `tools/nucleos_test.py` (carga con 1, 2, 4 y 8 núcleos: cálculo, páginas nuevas a la vez, memoria que cambia de
dueño, coma flotante, reloj, archivos, hilos y programas que nacen y mueren, terminar a la fuerza, reiniciar, apagar y usar
menos núcleos; y la misma clase de carga con un programa de Linux: hilos, avisos, memoria compartida y protegida, `fork` y
procesos que se matan) y `tools/pruebas/memoria/prueba.sh`. `tools/regresion.sh` prueba ahora todo con 4 núcleos en paralelo, y lo
básico también con uno.

## Ru Flux 0.2 — 13/12/2026 (privada, en desarrollo)

Fase 1 del plan: el escritorio.

**4 escritorios**
- Cuatro miniaturas en la barra, con las ventanas de cada uno. Se cambia con un clic, con la rueda encima de ellas, con
  Ctrl+Alt+flechas o con Ctrl+Alt+1 a 4. Al cambiar sale un momento un aviso con los cuatro.
- Con Mayús además (Ctrl+Alt+Mayús+…), la ventana activa se viene contigo. También la que estés arrastrando con el ratón.
- Botón derecho en el título de una ventana o en su botón de la barra: llevarla a otro escritorio, verla en todos,
  minimizar, maximizar, cerrar o abrir otra igual.
- La barra enseña solo las ventanas del escritorio que se ve. Con texto grande o poco sitio, las miniaturas se quedan en una.

**Abrir en ventana nueva**
- Firefox: desde su botón de la barra, el título, el menú Inicio o el icono. Antes solo se podía traer delante la que ya
  estaba abierta; ahora la nueva sale en el escritorio en el que estés. Si ya está abierto en otro escritorio, «Abrir» va a él.
- Archivos: en una unidad, en un lugar, en una carpeta o en un hueco. También con Ctrl+N.
- Navegador y Navegador JS: la página o el enlace que hay debajo. Discos: otra ventana, o ver los archivos del disco.

**Nombre e imagen**
- Símbolo, nombre y fondo propios, dibujados por el sistema a la medida de cada pantalla (`rust/marca`): el zunzún de
  siempre, con el cuerpo en verde azulado y las alas en cobre. Se adaptan a los temas claros y oscuros.
- Tema nuevo «Ru Flux», que es el de partida. «Zunzún» sigue en Configuración → Apariencia; quien tenga un tema guardado
  lo conserva.

**En Rust:** el gestor de ventanas (`rust/ventanas`) y el teclado, el ratón y los mandos (`rust/entrada`), con sus enlaces
en `rust/nucleo`. La lógica no usa `unsafe`. Con un solo escritorio se comporta igual que el de C: se comparan los dos en el
Mac, imagen a imagen y evento a evento, con acciones al azar. De paso se corrigen tres defectos del de C:
- en una ventana muy estrecha, los botones se pintaban fuera de ella;
- el puntero podía quedarse sin dibujar al cerrarse la ventana de debajo;
- una ventana a pantalla completa no salía en la lista de ventanas, así que el salvapantallas y el apagado no la veían.

**Corregido además:** el salvapantallas podía saltar en mitad de una presentación o del escritorio remoto a pantalla completa
(en ZunzúnOS 2.20 se daba por arreglado y no lo estaba).

Pruebas nuevas: `tools/ventanas_test.py` (con `MODO=uefi` arranca por UEFI), una más en `tools/inactividad_test.py`, y
`tools/pruebas/ventanas/prueba.sh` y `tools/pruebas/entrada/prueba.sh` (dentro de
`make rust-probar`).

## Ru Flux 0.1 — 13/12/2026 (privada, en desarrollo)

Primera piedra de Ru Flux, sobre ZunzúnOS 2.20.
- **Rust dentro del sistema** (`rust/`, `rust.mk`): el bus PCI del núcleo, el Monitor del sistema y Acerca de. El resto
  sigue en C y se irá cambiando pieza a pieza. Los sistemas de 32 bits no cambian.
- **Monitor del sistema:** porcentaje de memoria en uso y cantidades en KB, MB o GB según convenga.
- **Acerca de Ru Flux:** versión, datos del equipo, firma y Made in Germany.
- **Imprimir:** botón «Guardar como PDF» siempre a la vista aunque haya una impresora predeterminada; el destino se marca
  con un botón redondo y se cambia también con las flechas arriba y abajo; al pasar a PDF se vuelve al color.

Pruebas nuevas: `make rust-probar`, `tools/rust_test.py` y `tools/destino_test.py`.

## 2.20 — 13/12/2026

**El equipo ya no se apaga solo por inactividad.** Desde la primera versión había un apagado automático a las 4 horas sin
tocar teclado ni ratón, activado de fábrica, que no avisaba, no guardaba nada y no tenía en cuenta si sonaba la radio o
había un vídeo puesto.
- Ahora viene **desactivado**. Se puede activar en Configuración → Energía y bloqueo → Apagar el equipo.
- Si se activa, avisa durante un minuto (una tecla o mover el ratón lo para), los programas guardan sus documentos y, si
  alguno no puede cerrarse, el equipo sigue encendido. No se apaga mientras suena algo, con una descarga en curso ni
  con una tarea larga abierta (clonar, rescatar, nube, Alquimia, escritorio remoto, grabar…).
- El salvapantallas ya no salta mientras Vídeo está reproduciendo, con Firefox delante y sonando, ni en una presentación a
  pantalla completa.
- El contador de inactividad podía dar, con muy mala suerte, un valor enorme si se pulsaba una tecla justo mientras se
  leía, y eso también habría apagado el equipo. Corregido.
- Quitado de Configuración el ajuste «Suspender», que todavía no hacía nada.
- El registro del arranque anterior se conserva en `DIAGANT.TXT`, para saber por qué se apagó un equipo.

Prueba nueva: `tools/inactividad_test.py` (adelanta el reloj del equipo virtual con `tools/salto.py`).

## 2.19 — 12/12/2026

**Abrir con… y web apps con Firefox**
- Botón derecho sobre cualquier archivo (en Archivos, en el escritorio y en Apps web) → **Abrir con…**: la lista de
  programas que pueden con él, el de siempre marcado, y «Abrir siempre con…» para cambiarlo.
- Con Firefox instalado, las web apps propias (HTML con su JavaScript, estilos e imágenes), SVG, WebP, MP4 y otros se
  abren con Firefox con doble clic, estén en la memoria de ZunzúnOS o en otro disco. Los PDF los abre el Lector PDF y, si
  se elige, Firefox. Si Firefox ya está abierto, en una pestaña nueva. Lo que guardan las web apps (`localStorage`…) sigue
  ahí después de apagar.
- Firefox solo puede leer la carpeta del archivo que se abre, los documentos y los demás discos; nunca los ajustes ni las
  contraseñas de ZunzúnOS.
- **Apps web**: doble clic abre (también los HTML encontrados en las unidades, sin instalarlos), se filtra escribiendo y
  caben 3000. **Navegador**: «Abrir en Firefox» en Más y en el botón derecho.

**Imprimir**
- Motor PDF nuevo, propio, que dibuja los documentos como son: letras incrustadas (TrueType, OpenType/CFF y Type 1),
  imágenes JPEG, JPEG 2000, CCITT y JBIG2, transparencias, degradados, patrones, formularios y PDF con contraseña. Los
  códigos de barras y QR salen completos. Lo usan el Lector PDF, la vista previa y la impresión.
- En las Samsung SPL2 (ML-1640) el texto y las líneas salen a 600 ppp sin trama y las fotos con una trama fina; nueva
  calidad **Máxima** de 1200 x 600 ppp (hecha a partir de la descripción del formato, todavía sin probar en una impresora
  de verdad).
- El diálogo Imprimir muestra la hoja tal como saldrá, con calidad, intervalo de páginas y tamaño (automático, ajustar o
  real 100 %). Página de prueba nueva con marco, regla en milímetros, letras de 5 a 14 puntos, grises y códigos de barras.
- **Imprimir desde Firefox**: el botón Imprimir (y `Ctrl+P`, y el de las web apps) lleva al diálogo de ZunzúnOS, con sus
  impresoras. Los PDF abiertos en Firefox se imprimen con el archivo original.
- El Lector PDF busca texto (`Ctrl+F`, `F3`).

**Radio**
- Estrella de favoritas: al guardarla parpadea en verde unos segundos y sale «Guardada en favoritas». Se puede pulsar
  también en la lista.
- **Grabar**: guarda la emisión en MP3, sin volver a comprimirla, en `DOCS/GRABACIONES`, con el nombre de la emisora y la
  fecha. Se ve el tiempo y el tamaño mientras graba.
- Si la emisora se corta, se vuelve a conectar sola, y la grabación sigue en el mismo archivo.

**Escritorio**
- Iconos dibujados de nuevo para cada programa, nítidos a cualquier tamaño. Tamaños en Configuración → Apariencia:
  **Grandes** (los pequeños de antes), **Medianos** y **Micro**, que los pone en lista con el nombre al lado.
- Los botones de la barra de tareas ya no cambian de sitio al pasar de una ventana a otra.

Pruebas nuevas: `tools/abrir_test.py` (Firefox), `tools/pruebas/pdf` y más pasos en `print_test.py` y `radio_test.py`.

## 2.18 — 12/12/2026

**Firefox no cargaba ninguna página en un PC de verdad** (visto en un ThinkPad X220 con la 2.17). El fallo no era de
Firefox, sino del TCP de ZunzúnOS, y en QEMU no se notaba porque su red no pierde, desordena ni limita paquetes:
- Cada servidor anuncia el tamaño máximo de segmento que admite (Google 1412, Wikipedia 1432…). ZunzúnOS no lo leía y
  enviaba siempre 1460, así que el saludo TLS de Firefox, que ocupa más de un paquete, se perdía. Ahora lo respeta, hace
  caso de los avisos de los routers (ICMP «hace falta fragmentar») y, si un router calla, prueba con paquetes menores.
  Podía afectar también a otros envíos largos, como los adjuntos del Correo.
- Los paquetes que llegaban **desordenados** se tiraban y el servidor tenía que repetirlos todos. Ahora se guardan.
- Tres acuses repetidos hacen reenviar lo que falta sin esperar al reloj.
- Pruebas nuevas con redes como las de verdad: `tools/cable.py` y `tools/tcp_test.py`.

Comprobado después en el mismo X220: Firefox carga páginas y reproduce vídeos de YouTube.

Además:
- **Reloj del equipo en hora universal** (Configuración → Fecha y hora): para los PC que también tienen Linux, donde la
  hora salía atrasada o adelantada. Se guarda por equipo y sigue los cambios de verano e invierno de la zona elegida.
- El registro ya no se llena con los datos de la tarjeta de red cuando no hay cable: en `DIAGNOST.TXT` se conserva el
  arranque.
- Los archivos de los programas de Linux tenían la fecha adelantada y Firefox revisaba las letras cada 30 segundos.

## 2.17 — 12/12/2026

**Firefox en ZunzúnOS.** Se puede instalar Firefox completo, sin modificar, desde el archivo `FIREFOX.ZPK`, que se hace
con `tools/polen/firefox.sh` y no forma parte del sistema (docs/POLEN.md). Solo en PC de 64 bits con 2 GB de memoria o
más; probado en QEMU, todavía no en un PC de verdad.
- **Polen**, capa propia del núcleo (`kernel/polen`) que ejecuta programas de Linux x86-64: procesos, hilos, señales,
  `futex`, `epoll`, memoria compartida, sockets, filtros seccomp y archivos. Con un servidor Wayland propio
  (`user/apps/polen`): ventanas, menús, teclado, ratón, portapapeles y arrastrar y soltar.
- Se instala con doble clic, sale en Inicio → Internet y se quita en Configuración → Desinstalar programas. Sus datos se
  guardan al cerrarlo, cada 10 minutos y al apagar o reiniciar el equipo (también desde el Terminal).
- La **Guardia de red** lo trata como a un programa más, y ahora pregunta con el nombre del sitio. Los programas de Linux
  solo ven los documentos y los demás discos, no los ajustes del sistema.
- **Varios programas pueden sonar a la vez**: el núcleo mezcla el sonido de los programas de Linux.
- **Zona horaria** en Configuración → Fecha y hora (la usa Firefox).
- La ventana de permiso de la Guardia ya no puede quedar tapada por otra ventana.
- `DIAGNOST.TXT` se guarda también al abrir y al cerrar Firefox.
- Corregido: la **rueda del ratón** iba al revés en los ratones PS/2 (y en el Terminal, en los USB).

## 2.16 — 03/12/2026

**Sistema de 32 bits para PC antiguos** (Asus Eee PC 701, 900, 900A, 901, 1000, 1000H, 1001, 1005, 1015, y PC con
Pentium M, Celeron M o Atom N270/N280). La misma memoria USB sirve para los dos: el cargador mira el procesador y, si no
tiene modo de 64 bits, arranca `ZUNZUN/KERNEL32.BIN` e `INITRD32.BIN` (docs/EEEPC.md).
- Núcleo i686 propio (`kernel/i386`): paginación de dos niveles con páginas de 4 MB, temporizador del APIC local o, si
  no lo hay, el PIT; hasta 1,5 GB de RAM. Los programas se compilan para Pentium M (SSE2). Faltan, de momento, el
  Navegador JS, la Consola JavaScript y Néctar.
- **Instalar** y **Actualizar** copian y conservan los dos sistemas; el arranque de un disco sigue funcionando en los
  dos tipos de procesador.
- **USB 1.1 (UHCI)**: teclados, ratones, hubs, impresoras y memorias de baja y plena velocidad en los chipsets Intel
  ICH6/ICH7/NM10 y VIA (también sirve en PC de 64 bits con ICH8-ICH10, que antes no veían esos aparatos).
- **Red por cable Atheros** de los Eee PC: L1c/L2c/L2c-b (AR8131, AR8132, AR8151, AR8152), L1e (AR8121/AR8113/AR8114)
  y L2. Sin poder probarlas en QEMU: anotan su estado en el registro (DIAGNOST.TXT).
- **Pantallas pequeñas** (1024x600 y 800x480): el cargador pide el modo del ancho del panel; con gráficas Intel GMA se
  apaga el escalador del panel para que la imagen quede 1:1. Las ventanas que no caben se muestran reducidas, los
  grupos del escritorio se juntan y la pantalla de inicio se adapta.
- **Brillo** con las gráficas Intel GMA 900/950/3150 (Eee PC) y X3100/4500 (GM965, GM45).
- Corregido: los volúmenes de NTFS con saltos de más de 2 GB entre fragmentos se leían mal en 32 bits.

## 2.15 — 01/12/2026

Escritorio remoto, más fácil de poner en marcha:
- La ventana muestra la **dirección local** de este equipo debajo de su número, y la lista «En la red local» la de
  cada equipo encontrado: se puede conectar escribiendo la dirección, sin depender de la búsqueda.
- **Mensajes claros** al fallar: si nadie contesta con ese número en la red local (qué comprobar: la casilla, el número,
  el cortafuegos con `sudo ufw allow 7143`), si contesta pero tiene el puerto cerrado, si el relé no contesta, no se
  encuentra, no acepta la clave o el equipo no espera en él, si es el número de este mismo equipo, o si una dirección
  pública no responde (reenvío del puerto 7143 y que desde dentro de la casa hay que usar la local).
- **Ventana del relé** (botón «Relé…»): explica qué es (un punto de encuentro que tiene que estar en marcha en una
  máquina a la que lleguen los dos equipos; no es la IP del otro equipo ni la del router), con **Probar** (dice si
  contesta y con qué IP pública ve a este equipo), Guardar y Quitar el relé; avisa si se escribe un número de equipo.
  La ventana principal dice además por qué el relé no funciona (no contesta, no se encuentra, clave).
- Debian: el relé viene en el paquete como **`zzremoto-rele`**, con el servicio de systemd `zzremoto-rele`
  (`sudo systemctl enable --now zzremoto-rele`); la dirección que se muestra es la de la tarjeta por la que sale a la
  red (no la de Docker u otras virtuales).

## 2.14 — 01/12/2026

- **Escritorio remoto** (menú Internet; `docs/REMOTO.md`): ver y controlar otro equipo, **ZunzúnOS o Linux** (Debian con
  escritorio X11), por la red local o por Internet:
  - número de 9 cifras (huella de la clave del equipo) y **contraseña de un solo uso** que cambia tras cada sesión, o
    contraseña fija, o **Pedir permiso** (Aceptar/Rechazar en el otro equipo); el equipo controlado muestra siempre
    «Controlado por …» con **Desconectar**;
  - pantalla por mosaicos (liso, paleta, color sin pérdida o JPEG con repaso sin pérdida), en ventana ajustada o a
    **pantalla completa**; puntero propio; calidad máxima, equilibrada o rápida;
  - **todo el teclado** (también Mayús, Ctrl, Alt, Windows y los atajos) y el ratón;
  - **portapapeles en los dos sentidos**: texto, imágenes y **archivos y carpetas** (Archivos de ZunzúnOS y los
    gestores de archivos de Linux); **sonido** del otro equipo (MP3 de 128 kbps); **Enviar archivos…** a
    Documentos/Recibidos;
  - cifrado de extremo a extremo con **Noise XX** (X25519, AES-256-GCM, SHA-256); la contraseña nunca viaja (PBKDF2 +
    HMAC ligado a la sesión); bloqueo tras 5 fallos; aviso si la clave de un equipo conocido cambia;
  - en la red local los equipos se encuentran solos (UDP 7143); por Internet, dirección directa (TCP 7143) o el **relé**
    de Red local (`tools/zred-rele.py`), que no ve nada de lo que pasa.
- **Versión para Debian**: `zzremoto` es el mismo programa compilado con la capa `linux/zlinux.c` (Xlib, XShm, XTest,
  XFixes y PulseAudio); paquete `.deb` con `linux/paquete.sh` (amd64 y arm64), entrada en el menú de aplicaciones y
  arranque automático del servicio.
- Núcleo: llamada 122 `z_remote` (puntero, inyectar teclas y ratón, copia de lo que suena, contador de cambios del
  portapapeles); `zw_op` 6 (la ventana pinta su propio puntero) y 7 (todas las teclas tal cual a la ventana con el
  foco); la captura de pantalla ya no recompone la pantalla entera, solo la zona del puntero.
- Batería: al pasar a «máxima autonomía» se vuelve a poner en el X220 la parada de fábrica (0, que es el 100 %), que es
  la que el controlador traía (`DIAGNOST.TXT` del X220: «antes 0-0»).
- Pruebas: `tools/pruebas/remoto` (Mac), `tools/remoto_test.py` (dos ZunzúnOS en QEMU), `tools/remoto_linux_test.py`
  (dos Debian en Docker, también relé, contraseña equivocada y permiso) y `tools/remoto_cruzada_test.py` (ZunzúnOS ↔
  Debian en los dos sentidos).

## 2.13 — 01/12/2026

- **Pantalla de inicio**: desde el primer momento, el idioma (**Español / English**, arriba a la izquierda) y un botón
  **Apagar** (arriba a la derecha); en la pantalla de 3,5" de la Raspberry Pi van abajo. Con el teclado, Tab recorre
  Administrador, Invitado, idioma y Apagar. El idioma elegido ahí es el del sistema.
- **Tres PIN incorrectos seguidos apagan el equipo** (no lo bloquean), al entrar y al desbloquear. Tras el primer fallo
  avisa «Quedan 2 intentos» y tras el segundo «Al siguiente fallo se apaga». Desde el tercero el núcleo ya no admite más
  intentos (llamada 109 → `SESS_APAGAR`); para probar otro PIN hay que volver a arrancar. Al cambiar el PIN con la sesión
  abierta se mantiene la espera de antes (operación 6).
- **Proteger la batería** (Configuración → Batería; activado de serie):
  - carga hasta el **80 %** y, con el cargador enchufado, no pasa de ahí (vuelve a cargar por debajo del 75 %);
  - sin cargador se usa hasta el **20 %**: aviso «Batería al 20 %» con cuenta atrás de 60 s, «Guardar y apagar ahora» o
    «Seguir sin proteger la batería». Después se pide a cada programa que se cierre (`EV_CLOSE` con `CLOSE_APAGAR`):
    Editor, Hoja y Presentar preguntan «¿Guardar los cambios?» y Escritor guarda solo; cuando no queda ninguno (o tras
    2 minutos) se apaga. Con la pantalla bloqueada guardan sin preguntar (`CLOSE_APAGAR_YA`; si el documento no tenía
    nombre, «Guardado al apagar» en Documentos). En la pantalla de inicio se apaga al acabar la cuenta atrás;
  - al enchufar el cargador se cancela; con el cargador enchufado nunca se apaga por la batería;
  - **máxima autonomía** (protección desactivada): carga al 100 % y se usa hasta el final; al 1 % pide guardar y apaga
    (cuenta atrás de 30 s). Se cambia en cualquier momento.
  - El límite de carga lo aplica el **controlador del ThinkPad X220** (EC: bit 2 del registro 0x03 elige el umbral de
    inicio o el de parada, el registro 0x24 lleva el porcentaje con el bit 7; documentado por coreboot), así que se
    respeta también con el equipo apagado. Solo se toca en el X220, reconocido por el DSDT (`LENOVO TP-8D`) o por la
    SMBIOS (`ThinkPad X220`), y se comprueba leyendo los umbrales de vuelta. En otros equipos Configuración dice que no
    se puede limitar la carga; el apagado al 20 % funciona igual.
- Núcleo: llamada 121 `z_bat_ctl` (estado y umbrales, fijarlos —solo el escritorio—, batería simulada y modelo); lectura
  de la SMBIOS; `DIAGNOST.TXT` incluye `bateria: modelo ...` y `bateria: limite de carga 75-80 % (...) comprobado`.
- Pruebas: `tools/bateria_test.py` (batería simulada con `/sys/ZUNZUN/BATERIA-SIMULADA.TXT`, cuatro arranques: guardar y
  apagar con el Editor, cargador y cambio de modo, seguir sin proteger, pantalla de inicio), `tools/sesion_test.py` con
  los tres PIN y el idioma y el apagado en la pantalla de inicio, y `tools/pruebas/bateria` con los umbrales del EC y la
  detección del modelo.

## 2.12 — 29/11/2026

- **iPhone: con la 2.11 ya empareja, abre la sesión (TLS 1.2) y recibe dirección por DHCP, pero no pasaba nada más.**
  - `iphone` ya no se cierra al tener dirección: sigue vivo mientras el iPhone esté enchufado y vacía su canal usbmux,
    como hace usbmuxd en Linux (si nadie lo lee, el iPhone puede quedarse atascado). Al desenchufarlo lo anota.
  - Al recibir la dirección por DHCP se pregunta enseguida por la MAC de la puerta de enlace: el iPhone nunca pregunta
    por la nuestra. Y una consulta DNS que no puede salir porque aún falta esa MAC espera la respuesta del ARP en vez
    de gastar los tres intentos en el mismo instante.
  - `DIAGNOST.TXT`: durante los 3 primeros minutos con dirección, una línea `red:` cada 10 s con lo recibido y enviado
    y si la puerta contesta; `red: DNS sin respuesta (...)`; `usb-red: el iPhone ha dejado de aceptar datos` /
    `vuelve a aceptar datos`. La dirección de la línea `COMPARTE INTERNET` sale en el orden correcto.
  - Escritorio: si se desenchufa y se vuelve a enchufar el iPhone muy deprisa, `iphone` se lanza igualmente.
  - **Probado en el X220: hay Internet por el cable del iPhone**, el navegador abre páginas HTTPS y la Radio suena.
    Pendiente: si la pantalla del iPhone se bloquea, deja de aceptar datos hasta desenchufarlo y enchufarlo.

## 2.11 — 29/11/2026

- **iPhone: la sesión no se abría tras pulsar «Confiar».** `z_time` da {segundo, minuto, hora, día, mes, año} y el
  programa `iphone` lo leía al revés, así que los certificados del emparejamiento salían con fechas imposibles
  (`00242417291126Z`). El iPhone los guardaba al emparejar, pero luego no podía montar con ellos el TLS de la sesión y
  cortaba la conexión («respuesta no válida del servidor 55/00»); sin sesión, iOS no deja pasar datos por el cable
  (`rx=0 tx=0`). En el Mac no se veía porque la prueba toma la fecha del Mac.
  - Los registros guardados con esas fechas se borran y se empareja de nuevo (el iPhone vuelve a pedir «Confiar»).
  - Los certificados con fechas imposibles ya no se crean (`zx509_make` los rechaza; prueba en `t_cert`).
  - `DIAGNOST.TXT` dice más: el error del usbmux junto al del TLS, «el servidor no contesta al saludo o cierra la
    conexión» en vez de `55/00`, y `usb-red: el iPhone no acepta datos ... (error N)` / `el iPhone ya acepta datos`.

## 2.10 — 29/11/2026

- **Néctar** (`docs/NECTAR.md`): ejecuta programas de Windows (`.exe` de 32 y 64 bits, de consola y de ventanas), al
  estilo de Wine y con código propio: cargador PE, puente entre los modos de 32 y 64 bits del procesador y versiones
  propias de kernel32, msvcrt/ucrt, user32 y gdi32 (ventanas, menús, diálogos de los recursos, controles estándar,
  dibujo GDI, consola con colores, archivos, hilos). Está en Inicio → Sistema → Néctar; los `.exe` se abren con
  doble clic en Archivos.
- Núcleo: cabecera de programa `ZUNAPP02` con dirección de carga; llamadas 118 `z_vmem` (memoria en una dirección
  concreta), 119 (bases de `fs` y `gs` de cada hilo) y 120 (terminar un hilo); segmento de código de 32 bits.
- Escritorio: un acceso directo a un programa (`ZACCESO1` + `/rd/bin/programa`) lo abre y se dibuja con su icono.
- Terminal: un programa con varios argumentos recibe el resto de la línea.
- Pruebas: `tools/nectar_test.py` (8 programas de Windows propios, 66 comprobaciones en QEMU).
- Se grabó en la memoria junto con lo de la 2.9 (emparejamiento del iPhone).

## 2.9 — 28/11/2026

- **iPhone: emparejamiento propio** (`docs/IPHONE.md`). iOS solo comparte Internet por el cable con un ordenador en el
  que se ha pulsado «Confiar». Al enchufar el iPhone, el escritorio lanza `iphone`, que lo empareja la primera vez
  (ventana con «Desbloquea el iPhone» y «pulsa Confiar») y en las siguientes abre la sesión con el registro guardado
  en `/sys/ZUNZUN/IPHONE`. Cada paso queda en `DIAGNOST.TXT` (líneas `iphone:`).
  - usbmux (`user/lib/zusbmux.c`): saludo de versión 2, `SETUP` y TCP reducido hasta el lockdownd (puerto 62078).
  - lockdownd (`user/lib/ziphone.c`): `Pair` con certificados propios y `StartSession` con TLS y certificado del equipo.
  - Probado desde el Mac contra un iPhone SE de 2.ª generación con iOS 27.2.1: empareja y abre la sesión (TLS 1.2).
    Falta comprobar en el X220 que, emparejado, el iPhone pasa datos.
- Criptografía: generar claves RSA (Miller-Rabin) y firmar con PKCS#1 v1.5 y PSS; certificados X.509 y claves PEM
  (`user/lib/zcert.c`); listas de propiedades de Apple en XML (`user/lib/zplist.c`).
- TLS: presenta certificado de cliente cuando el programa lo da (TLS 1.3 con RSA-PSS y TLS 1.2 con PKCS#1); sin nombre
  de servidor no envía SNI.
- Núcleo: canales usbmux del iPhone en EHCI y xHCI (aún no en la Raspberry Pi) y llamada 117 `z_imux`.
- Pruebas: `tools/pruebas/iphone/correr.sh` (RSA, plist, certificados y TLS contra OpenSSL y Python; con un iPhone
  emparejado en el Mac, usbmux propio de ida y vuelta hasta el iPhone de verdad).

## 2.8 — 28/11/2026

- **Red local por Internet** (`docs/RED.md`): los equipos de una misma red se conectan también entre casas
  distintas, con las mismas carpetas, impresoras y mensajes. Pestaña **Internet** en Red local:
  - el servicio abre el puerto TCP 7141 en el router con PCP, UPnP IGD (SSDP y SOAP) o NAT-PMP y lo renueva;
    detecta CGNAT y doble NAT; direcciones a mano con IP o nombre DNS (`*:7141` = la IP pública del momento);
    IP pública por el router, el relé o un servidor STUN opcional;
  - cada equipo anuncia sus direcciones con número de secuencia y los equipos se pasan las de los demás: un
    equipo que cambia de IP se reencuentra; comprobación cada minuto (punto verde «en línea por Internet»);
  - **invitación por Internet** con un código `ZRED1-…@dirección` (secreto de 80 bits, un solo uso, 2 días) y el
    mismo código de 6 cifras en las dos pantallas;
  - **relé** opcional `tools/zred-rele.py` (Python 3) para CGNAT y móviles: solo pasa bytes cifrados de extremo a
    extremo y no sabe de qué red es nadie;
  - seguridad: por Internet solo se atiende lo autenticado (saludo `HOLA2` sin datos en claro e invitaciones con
    código), bloqueo de direcciones que fallan, límite de saludos, plazo de 8 s por saludo; el acceso por Internet
    se activa y desactiva en cada equipo.
- **Adjuntos en los mensajes** (red local e Internet): hasta 10 archivos de 64 MB, por partes con SHA-256, barra
  de progreso, reanudación tras un corte y cola de mensajes pendientes que el servicio reintenta. Se guardan en
  Documentos/Red/Adjuntos y se abren con su programa desde la conversación.
- Núcleo: multidifusión IPv4 de salida (SSDP), dirección del otro extremo de una conexión TCP (`z_peer`), como
  mucho 16 conexiones a medio abrir por puerto y se liberan las que no terminan.
- Pruebas: `tools/red_internet_test.py` (tres casas con routers falsos UPnP, NAT-PMP y CGNAT, y el relé) y
  `tools/imgfs.py` para que las pruebas que miran dentro de la imagen funcionen también en Linux (mtools).
- **Alquimia** (`docs/ALQUIMIA.md`), familia Sistema: las web apps PRESSA / PRESSA PRO y ALQUIMIA en un solo
  programa nativo, con tres pestañas:
  - **Comprimir**: ZIP, TAR.GZ, TAR y GZ con deflate propio por flujo (Rápida, Normal, Máxima); contraseña opcional
    WinZip AES-256 (AE-2) en ZIP; manómetro del espacio ahorrado;
  - **Extraer**: ZIP (AES AE-1/AE-2, ZipCrypto, ZIP64, nombres UTF-8 o CP437), TAR (GNU y pax), TAR.GZ y GZ, con
    comprobación de CRC y HMAC, selección de lo que se extrae y rutas peligrosas contenidas en el destino;
  - **Convertir**: imágenes, sonido, vídeo AVI, documentos, tablas y comprimidos entre sí, y cualquier archivo a
    Base64, HEX, data URI o SHA-256.
  - Archivos: botón derecho → **Comprimir o convertir...**; doble clic en un `.zip/.tar/.gz/.tgz` lo abre en Alquimia.
  - Biblioteca: `z_pick_dir` (el selector sirve también para carpetas) y `zc_aes_key`/`zc_aes_enc`.
  - Pruebas en el Mac o Linux sin arrancar el sistema: `tools/alquimia_test.sh` (219 comprobaciones contra unzip,
    tar, gzip, Python, PIL, ffmpeg, pdftotext… y capturas de la interfaz).
- Raspberry Pi: `make pi` vuelve a compilar (`redlocal.c` usaba `long long`, que en ARM no se puede escribir).

## 2.7 — 26/11/2026

- ZunzúnOS arranca en la **Raspberry Pi 2 Model B** (BCM2836, ARMv7 de 32 bits) con la pantalla táctil de 3,5"
  de 480x320 del conector GPIO. Guía: `docs/RASPBERRY.md`.
  - Kernel ARM propio en `kernel/pi`: arranque desde el firmware (`kernel7.img`), MMU con tablas de dos niveles,
    excepciones, temporizador genérico, UART, buzón del firmware, tarjeta SD (EMMC) y apagado/reinicio. El resto
    del kernel (gestor de ventanas, VFS, FAT, planificador, llamadas al sistema...) es el mismo que en x86_64.
  - Pantalla ILI9486 por SPI (se envían solo las zonas que cambian) y táctil XPT2046 con calibración de tres
    puntos, que se guarda en `ZUNZUN/TACTIL.TXT`. Un toque es un clic.
  - Teclado en pantalla con la distribución española o inglesa: se abre con el botón del teclado de la barra y
    sirve en todas las ventanas.
  - Pantalla pequeña: la pantalla de inicio, el PIN y el menú Inicio caben en 480x320; las ventanas que no caben
    se muestran reducidas. Los grupos del escritorio van uno por línea, con iconos pequeños en filas. El
    Navegador ocupa toda la pantalla y pone su barra en dos filas: botones y menú «Más» (marcadores, historial,
    imprimir) arriba y la dirección debajo; al tocar la dirección sale el teclado en pantalla.
  - USB con un controlador propio para el DWC2 de la Pi: teclado, ratón, memorias, impresoras, hubs y la red de
    la placa (LAN9514), que recibe dirección por DHCP. Probado en la Pi 2 de verdad: red, teclado y ratón USB.
  - El LED verde late mientras todo va bien y parpadea rápido si hay un error fatal; el registro del arranque se
    guarda en `ARRANQUE.TXT` de la tarjeta. `tools/grabar-sd.sh` graba la tarjeta desde el Mac.
  - Todas las aplicaciones menos el Navegador JS y la Consola JS (el motor Colibrí aún no tiene su parte ARM).
    Sin sonido todavía.
  - `make pi` hace `build/pi/kernel7.img`; `make pi-sd` la tarjeta SD. Prueba en QEMU: `tools/pi_test.py`.
- El código de los programas usa sufijos `LL`/`ULL` en las constantes de 64 bits (igual en x86_64).

## 2.6 — 26/11/2026

- Clonar: copia exacta de una unidad entera en otra, sector a sector, para cambiar el disco duro o el SSD de un equipo
  o duplicar una memoria USB. Sirve para cualquier sistema (ZunzúnOS, Windows, Linux) y la copia arranca igual que
  el original.
  - Destino mayor: se copia todo y el espacio de más queda libre al final. Destino menor: solo si todas las
    particiones caben.
  - GPT: la cabecera, su copia de seguridad (que va al final del disco) y el MBR protector se ajustan al tamaño del
    destino.
  - Sectores ilegibles: se reintentan uno a uno y quedan a cero; se avisa de cuántos y dónde.
  - Se puede clonar el sistema en uso: mientras se copia, el origen queda en solo lectura.
  - Comprobación final opcional: se vuelve a leer el destino y se compara con lo escrito.
  - Con Clonar abierto, el equipo no se apaga solo por inactividad.

## 2.5 — 25/11/2026

- Correo: ya se puede enviar con Gmail. Su servidor de envío pide un certificado de cliente opcional y el TLS propio
  se paraba ahí; ahora contesta sin certificado y sigue (TLS 1.3 y 1.2).

## 2.4 — 25/11/2026

- Radio: emisoras de todo el mundo (catálogo abierto Radio Browser): populares, mi país, países, géneros, búsqueda
  y favoritas. Emisiones MP3 por HTTP y HTTPS con el título de lo que suena (metadatos ICY) y redirecciones.
- Traducciones con rutas de Windows (barra invertida) arregladas en inglés.

## 2.3 — 25/11/2026

- Nube: archivos de pCloud (entrar con correo y contraseña; en la memoria solo queda la llave de la sesión).
  Navegar, abrir, guardar en Documentos, subir, nueva carpeta, cambiar nombre y borrar.
- El lector JSON acepta valores ausentes sin fallar.

## 2.2 — 24/11/2026

- Mensajes de la Red local como conversaciones: el primer mensaje decide el grupo (uno o varios equipos) y las
  respuestas van a todo el grupo; diálogo con burbujas y aviso de mensajes sin leer.
- Escritorio con categorías plegables.
- Correo: guardar borradores y carpetas de borradores y enviados.
- Navegador JS: ya no se cierra al pasar de una página con JavaScript a otra. Botón Historial en los navegadores y
  borrar las visitas elegidas.
- Forense: rastreador de desastres de sistemas (Windows, NTFS y registro) con Labs de IA (protocolo zz-forense/1).
- Clics en el texto: 1 clic pone el cursor, 2 eligen la palabra, 3 todo.
- Colibrí, motor JavaScript propio; decodificador MP3 propio; adjuntos en Correo.
- Red local: impresoras compartidas, guardia de red, identidad por equipo, añadir equipos de otra red.
- LUMEN (chat con IA), copiar y pegar entre ventanas, cookies, Sitios y 80 funciones en la Hoja.

## 2.1 — 19/11/2026

- Primera versión grabada en el ThinkPad X220: kernel de 64 bits, escritorio, red, sonido y programas propios.
