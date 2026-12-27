# Corola: apps web instaladas como programas

Desde la 0.9.7, un archivo HTML puede quedar instalado en Ru Flux como un programa más: con su icono en el menú de Inicio, su ventana, sus permisos
y sus datos. **No pasa por Firefox ni por ningún navegador.** Lo ejecuta Corola, un motor propio hecho para eso.

Solo en los PC de 64 bits. En los de 32 bits y en la Raspberry Pi, «Apps web» sigue como estaba.

## Instalar una app

Inicio → Internet → **Apps web**:

- **Instalar un HTML…**: se elige el archivo.
- **Buscar en los discos**: enseña todos los HTML que haya en la memoria y en los discos; escribiendo se filtra la lista.
- **Desde Internet…**: se escribe la dirección.

También con el botón derecho sobre un HTML, en Archivos: **Abrir con… → Instalar como app**. O **Abrir como app**, que lo abre igual pero sin instalarlo.

Antes de instalar sale una ficha para cambiar el nombre, el icono (coge el que traiga el HTML), en qué parte del menú va y qué permisos tiene. Avisa si la app
lleva algo que aquí todavía no funciona.

Al instalarla se guarda todo lo que necesita: el HTML, los archivos de su carpeta que use y las librerías y letras que pida a Internet, para que después
funcione sin conexión. Si una librería no se puede bajar, se instala igual y la pide al abrirse.

**Actualizar**: se instala el HTML nuevo con el mismo nombre. Conserva sus datos, sus permisos y su sitio en el menú.
**Ajustar o desinstalar**: en Apps web, en Configuración → Desinstalar programas, o con el botón derecho sobre la app en el menú de Inicio. Al desinstalar pregunta si se borran también sus datos.

**Qué queda al desinstalar: nada.** Cada app lleva dentro de su carpeta sus propias librerías; no instala nada en el sistema ni comparte piezas con otras, así que al
quitarla se va todo con ella: programa, librerías, permisos y datos. Si se elige conservar los datos, siguen en la lista de Apps web, con su tamaño y un botón **Borrar**.
No se tocan el HTML original ni lo que la app haya descargado en `Descargas`: eso es del usuario.

## El conversor a HTML

Inicio → Internet → **Conversor a HTML**. Viene con el sistema: es una web app (`user/res/CONVERSOR.HTML`), que se ejecuta con Corola. Sirve para pasar de código a app:

1. Se escribe o se copia el código; por ejemplo, la respuesta de LUMEN (al pulsar un mensaje suyo se copia entero).
2. **Pegar código** reconoce los bloques de HTML, CSS y JavaScript, o un documento ya completo, y los pone en su sitio. Lo que no es de la página (órdenes de terminal, JSON…) lo deja fuera.
3. La **vista previa** lo enseña funcionando y avisa si el código tiene un error. **Ampliar** la pone a toda la ventana.
4. **Descargar .html** lo guarda en Descargas, **Instalar** lo pasa a Apps web y **Abrir en Firefox** (si está instalado) lo abre allí.

Lo que está escrito sigue ahí al volver a abrirlo. En el modo niños no está.

**¿Instalada o en Firefox?** Instalada, para apps pequeñas y medianas de uso diario: abre al momento y tiene su icono, sus permisos y sus datos. En Firefox, para las muy grandes, las de uso
puntual o las que usan algo de lo que aquí todavía no hay.

## Permisos

Cada app tiene los suyos: Internet, cámara, micrófono, posición, puerto serie y avisos. Lo que no se marca al instalar, lo pregunta la primera vez. Se cambian
en Apps web → Ajustar o en Configuración. Solo el administrador puede instalar.

El invitado puede abrir las apps instaladas, pero empieza sin datos: no ve los del administrador, y lo que guarde se borra al salir. En el modo niños no se abren.

Una app instalada no ve los archivos del equipo: solo lo que se le da al elegir un archivo o al soltarlo encima. Un HTML abierto sin instalar puede leer además
lo de su propia carpeta, pero no los ajustes ni las contraseñas del sistema. Lo que descarga va a `Descargas`; si ya hay un archivo igual, con el mismo contenido, no hace otra copia.

## Qué funciona

Se hizo mirando qué usan 160 HTML propios, y se comparó con Safari cómo salen en pantalla.

| Parte | Qué hay |
|---|---|
| Página | HTML, CSS moderno (rejillas, flex, variables, animaciones, filtros, consultas de tamaño), SVG, emojis en color, letras propias |
| Dibujo | `canvas` 2D completo, también fuera de pantalla |
| JavaScript | Colibrí, el motor propio: clases, módulos, `async`, generadores, expresiones regulares, `Intl` |
| Datos | `localStorage`, `sessionStorage`, IndexedDB; se guardan en el disco |
| Red | `fetch` (también a trozos), `XMLHttpRequest`, WebSocket |
| Sonido | Web Audio: osciladores, filtros, efectos, analizador, micrófono; archivos MP3 y WAV |
| Aparatos | Cámara, micrófono, GPS y puerto serie USB, mandos de juego |
| Archivos | Elegir, soltar, pegar, descargar |
| Marcos | `<iframe>` con `srcdoc`, `blob:`, `data:` o archivos de la propia app, y sus recados (`postMessage`). Las páginas de otros sitios no se abren dentro |
| Otros | Imprimir y guardar en PDF, avisos, portapapeles, pantalla completa, tema claro y oscuro |

## Qué no funciona todavía

Gráficos 3D (WebGL) y WebGPU, WebAssembly, la voz que lee textos y el dictado, los vídeos MP4 y WebM, las videollamadas, Bluetooth, USB directo y teclados MIDI. Una app
que dependa de eso se instala, pero esa parte no irá: la ficha lo dice antes. Para esas sigue estando Firefox (**Abrir con… → Firefox**).

De los 160 HTML, 137 se abren sin ningún error. De los otros 23: 12 piden librerías de Internet que en la prueba no se bajaron (el instalador las baja), 6 necesitan
gráficos 3D, 1 necesita WebAssembly y 4 llevan el fallo dentro de la propia página.

Al imprimir, la página sale como imagen: se lee bien, pero en el PDF no se puede seleccionar el texto.

## Dónde está cada cosa

| Sitio | Qué es |
|---|---|
| `PROGRAMAS/<ID>.APP/` | La app: `APP.HTML`, `APP.TXT` (nombre, menú, origen), `ICONO.BIN` y `LIB/` (librerías y archivos de su carpeta) |
| `ZUNZUN/APPS/<ID>/` | Sus datos y sus permisos |
| `ZUNZUN/APPS/<ID>/ERRORES.TXT` | Los errores de la app, si los hay. Se ven con el botón derecho dentro de ella |

Se instala primero en una carpeta aparte y se cambia de nombre al final: si se va la luz a medias, queda la versión de antes.

## Cómo está hecho

| Parte | Dónde | En qué |
|---|---|---|
| Leer el HTML y el CSS, colocar, dibujar, editar texto, sonido, imágenes | `rust/corola/` | Rust, sin código de terceros |
| `document`, `window`, sucesos, formularios, red, datos | `user/corola/js/` | JavaScript, sobre Colibrí |
| Enlace entre las dos cosas y con el sistema | `user/corola/*.c` | C |
| Marcos: cada uno es otro proceso, con una ventana que no se ve y cuya imagen recoge la app de fuera | `user/corola/marco.c`, `rust/ventanas/`, `kernel/guardia.c` (los permisos son los de la app de fuera) | C y Rust |
| Lanzador, y el conversor (`bin/conversor` es el mismo programa con otro nombre) | `user/apps/corola.c`, `tools/mkinitrd.py` | C |
| Instalador | `user/apps/apps/instala.c`, `rust/corola/instala.rs` | C y Rust |
| Letra con los signos que faltaban (flechas, teclas, Braille, formas de botón); la usa también Firefox | `tools/haz_signos.py` | Dibujo propio |

**Pruebas:** `tools/webapps_test.py CARPETA` (instalar, actualizar, quitar, permisos, HTML sueltos, invitado y niños, muchas apps, aparatos, GPS por USB, conversor, y medidas de los campos comparadas con Chrome) y las de Rust, con `make rust-probar`.
