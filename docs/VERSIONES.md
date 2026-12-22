# Versiones de Ru Flux y ZunzúnOS

Las cifras están en `user/lib/version.h` (`RU_VERSION` la de Ru Flux, `ZZ_VERSION` la de ZunzúnOS de la que parte) y suben con cada actualización que se graba en la memoria USB o se publica.
Se ve en Acerca de y en la primera línea del registro de arranque (y por tanto en `DIAGNOST.TXT`).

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
