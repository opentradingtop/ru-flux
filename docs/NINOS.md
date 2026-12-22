# Modo niños y Escuela

Solo en la versión de 64 bits.

## Ponerlo

1. Hace falta un **PIN** de administrador: Inicio, pulsar el nombre del usuario (arriba) y *Cambiar PIN*.
2. **Configuración → Modo niños**: activar, elegir la **edad** (de 8 a 14) y qué hacer con Internet.
3. Cerrar la sesión. En la pantalla de inicio, la tarjeta *Invitado* pasa a ser **Niños**, y entra sin PIN. Para volver a la tuya, tu PIN.

| Internet | Qué deja |
|---|---|
| **Nada** | Ningún programa puede salir |
| **Solo la lista** (de partida) | Las webs marcadas en la hoja *Webs*, según la edad, y las que añadas. Es lo más seguro |
| **Filtro familiar** | Todas menos las que cierra el servicio 1.1.1.3 de Cloudflare (adultos y virus). Google, Bing, DuckDuckGo y YouTube, en su modo restringido |

En *Programas* se elige cuáles se pueden abrir. La Escuela sale siempre. La lista de webs está en `user/res/ninos.txt`, elegida a mano.

## Qué hace el sistema

- **Lo hace cumplir el núcleo**, no el navegador (`rust/filtro`, `rust/nucleo/ninos.rs`): un programa solo puede hablar con las direcciones que
  salen de un nombre permitido. Vale igual para Firefox y para el navegador de Ru Flux.
- **Los niños tienen su carpeta** (`/sys/NINOS`), con sus documentos, sus ajustes y su propio perfil de Firefox. No ven los documentos, las
  contraseñas ni las cuentas de los mayores, ni los discos de dentro del equipo.
- **En Firefox** no hay ventanas privadas, complementos ni `about:config`.
- Al salir no se borra nada suyo: a diferencia del invitado, lo encuentran al volver.

## Qué no hace

- **Ningún filtro es infalible.** Con el familiar se cuelan páginas que Cloudflare no conoce. La lista es más segura, pero las webs de la lista
  también pueden enseñar vídeos o enlaces que no se han revisado.
- No pone horario ni límite de tiempo, y no apunta lo que hacen.
- Quien pueda **arrancar el equipo con otra memoria USB** se lo salta. Para evitarlo hay que poner contraseña a la BIOS.
- La carpeta de los niños no se cifra aunque esté puesto el Cifrado de datos, porque entran sin frase.
- Un teléfono o una tableta en la misma casa no tienen este filtro.

## Escuela

| Programa | Qué lleva |
|---|---|
| **Matemáticas** | Cálculo mental, tablas, la hora, problemas, medidas, geometría, fracciones, múltiplos y divisores, porcentajes, potencias y ecuaciones |
| **Inglés** | Palabras, escribir, números, gramática, ordenar frases, lecturas, verbos irregulares y falsos amigos |
| **Lengua** | Ortografía, tildes, sílabas, sinónimos, palabras que se confunden, verbos, clases de palabras, frases, sujeto y predicado, y lecturas |
| **Geografía** | Capitales, continentes, banderas, la Tierra, España y sus ríos, y dos mapas en los que señalar |
| **Informática** | Piezas del ordenador, archivos, seguridad en Internet, teclado, leer programas y números binarios |
| **Juegos didácticos** | Robot que se programa (15 niveles), cálculo rápido, parejas, palabra secreta, sopa de letras, cifras, mecanografía y explorador |

Cada actividad son diez preguntas que van con la edad; al fallar explica por qué. Da hasta tres estrellas y se guarda la mejor marca en
`ZUNZUN/ESCUELA.TXT`. En la sesión de los niños la edad es la de Configuración; en la tuya se cambia arriba a la derecha. No usa Internet ni
envía nada. Los contenidos se han escrito para Ru Flux y **no los ha revisado un docente**: si algo está mal, está en `rust/escuela/datos`.

Pruebas: `tools/ninos_test.py` y `tools/escuela_test.py` (contesta todas las preguntas de todas las actividades).
