# Flamboyán: el navegador de Ru Flux

Un navegador propio, en Inicio → Internet → **Flamboyán**. La forma de trabajar se inspira en Firefox: pestañas, una barra que busca y recuerda, protección contra el
rastreo de fábrica, permisos sitio a sitio, vista de lectura y pestañas privadas. **No es Firefox ni lleva código suyo**: las páginas las pinta Corola y el JavaScript lo
ejecuta Colibrí, los dos hechos para este sistema. Firefox es de Mozilla y su código es libre (licencia MPL 2.0); aquí solo se han tomado ideas, no código, nombre ni logotipo.

Solo en los PC de 64 bits.

## Qué hace

- **Pestañas**: abrir, cerrar, mover, duplicar y recuperar la última cerrada. Se puede pedir que vuelvan todas al abrir.
- **La barra**: escribe una dirección o lo que buscas. Propone del historial, los marcadores y las pestañas abiertas. Con una clave delante busca una vez en otro sitio (`@w flamboyán`, en Wikipedia).
- **Marcadores** (estrella o Ctrl+D), barra de marcadores, y traerlos o llevarlos en el HTML que usan los demás navegadores.
- **Historial y descargas**, cada uno con su página. Las descargas van a Documentos → Descargas.
- **El escudo**: cuenta lo bloqueado, y desde ahí se quita la protección o el JavaScript en un solo sitio y se borran sus datos.
- **Vista de lectura** (F9), buscar en la página (Ctrl+F), zoom por sitio y pantalla completa (F11).
- **Pestañas privadas** (Ctrl+Mayús+P), en morado: no apuntan nada en el historial ni en el registro del sistema, y al cerrarlas se borran sus datos.

| Teclas | |
|---|---|
| Ctrl+T, Ctrl+W, Ctrl+Mayús+T | pestaña nueva, cerrar, recuperar la cerrada |
| Ctrl+Tab, Ctrl+1…9 | cambiar de pestaña |
| Ctrl+L, Ctrl+K, F6 | ir a la barra |
| Alt+←, Alt+→, Alt+Inicio | atrás, adelante, inicio |
| F5, Ctrl+R | volver a cargar |
| Ctrl+D, Ctrl+Mayús+O, Ctrl+Mayús+B | marcador, todos, enseñar la barra |
| Ctrl+H, Ctrl+J | historial, descargas |
| Ctrl+F, F3 | buscar en la página, el siguiente |
| Ctrl++, Ctrl+-, Ctrl+0 | zoom |
| Ctrl+P, F9, F11 | imprimir, lectura, pantalla completa |

## Cómo protege

- **Cada página, un proceso encerrado.** La ventana (barra, pestañas, historial) es un programa y cada página otro. El núcleo solo le deja lo suyo (`kernel/jaula.c`): no ve los archivos
  del usuario ni los datos de otros sitios, no lanza programas y solo sale a la red. Los marcos (`<iframe>`) también van cada uno en el suyo. Si una página se cae, las demás siguen.
- **La ventana no se fía de la página.** Lo que esta pide llega como recados que se comprueban uno a uno. Las páginas del navegador (`flamboyan:ajustes`…) no se pueden abrir desde una web.
- **Rastreadores**: una lista corta hecha a mano (`user/res/rastreadores.txt`). No se les pide nada. No sustituye a las listas de miles de dominios de otros navegadores.
- **Cookies**: `Secure`, `HttpOnly`, `SameSite` y `__Host-`; lo que está dentro de una página y es de otro sitio no guarda nada.
- **La red de casa**: una web de Internet no puede pedir nada al router ni a otros aparatos, ni con `fetch` ni llevando la pestaña.
- **HTTPS** primero cuando se escribe una dirección sin más. Un certificado que no vale se avisa y hay que decir que sí.
- La cámara, el micrófono y los avisos se preguntan, y la respuesta vale para ese sitio.

## Lo que no hace

- WebGL, WebAssembly, vídeo MP4 o WebM, letras WOFF2, shadow DOM ni componentes web, extensiones, ni sincronizar con otros equipos.
- De la política de contenidos (CSP) solo se cumple quién puede enseñar la página dentro de otra (`frame-ancestors`, y `X-Frame-Options`).
- Dos marcos del mismo sitio no se tocan entre sí: se hablan con `postMessage`.
- Las webs muy grandes pueden verse mal o ir despacio, y las que comprueban que no eres un robot pueden no dejar pasar. Para esas, el menú tiene **Abrir en Firefox**, si está instalado (`POLEN.md`).
- **Es joven y no lo ha revisado nadie de fuera.** Para el banco y lo delicado, mejor Firefox.

## Por dentro

| | |
|---|---|
| `rust/programas/flamboyan.rs`, `rust/programas/flamboyan/` | la ventana: pestañas, barra, menús, descargas, páginas propias |
| `rust/navega/` | lo que no toca el sistema, con pruebas: direcciones, búsquedas, historial, marcadores, permisos, sesión |
| `user/corola/pagina.c` | la página: qué se puede pedir a quién, cookies, CORS, rastreadores, marcos |
| `user/corola/js/95-pagina.js` | lo que una web espera de la ventana: enlaces, formularios, módulos |
| `kernel/jaula.c` | lo que el núcleo deja hacer a una página |

Los datos van en `ZUNZUN/NAVEGA`: ajustes, historial, marcadores, sesión y una carpeta por sitio. Los de las pestañas privadas y los del invitado, en memoria.

Pruebas: `make rust-probar` y `tools/flamboyan_test.py CARPETA`, que arranca el sistema en QEMU contra un servidor de mentira.
