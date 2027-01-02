# LUMEN — Chat IA para ZunzúnOS

Versión nativa de [LUMEN](https://tonyfluxa.top), el cliente de chat con los modelos de
[OpenRouter](https://openrouter.ai), escrita en C para ZunzúnOS. El navegador de ZunzúnOS no ejecuta
JavaScript, así que LUMEN no es una página web: es un programa del sistema (`user/apps/lumen.c`) que
habla directamente con la API por HTTPS (TLS 1.3/1.2 con certificados verificados), usando el
cliente HTTP del propio sistema.

**Autor:** [tonyfluxa.top](https://tonyfluxa.top)

---

## Inicio rápido

1. Conecta el equipo a la red (Ethernet o anclaje USB del móvil) y comprueba que la **fecha y hora**
   son correctas (Configuración → Fecha y hora): sin ellas no se pueden verificar los certificados.
2. Crea una API key gratuita en <https://openrouter.ai/keys> (empieza por `sk-or-v1-`).
3. Abre **Inicio → Internet → LUMEN** y pulsa **Añadir API key**.
4. Pega la clave (botón **Pegar** o `Ctrl+V`) y pulsa **Guardar y comprobar**.
5. Escribe abajo y pulsa `Intro`.

La clave se guarda **solo en esta memoria** (`/sys/ZUNZUN/LUMEN.TXT`) y las peticiones van directamente
a `https://openrouter.ai/api/v1`. No hay intermediarios ni telemetría.

---

## Estado de la clave

| Estado | Significado |
|---|---|
| **Clave válida** | OpenRouter la acepta (se comprueba con `/api/v1/key` y, si ese punto falla, con una petición real de 1 token). Se muestra lo gastado y el límite. |
| **Clave no válida** | OpenRouter la rechaza (401/403). Se ve el código HTTP y el mensaje del servidor. |
| **Sin verificar** | No se pudo contactar con el servidor (red, DNS, certificado o fecha del equipo). **No** significa que la clave esté mal. |

La clave se limpia al guardarla (espacios, comillas, caracteres invisibles o un `Bearer` delante).

---

## Proveedores

En **Ajustes → Proveedor** se elige con quién habla LUMEN. Cada proveedor guarda su propia clave y su modelo:

- **OpenRouter**: cientos de modelos, muchos gratuitos. Clave en <https://openrouter.ai/keys> (`sk-or-v1-...`).
- **Lyceum (UE)**: API compatible con OpenAI en servidores europeos (París y Finlandia). Según Lyceum, no guarda
  los mensajes ni los usa para entrenar. Se paga por uso. Clave en <https://dashboard.lyceum.technology> (`lk_...`).
  Modelo por defecto `lyceum/router`, que elige el modelo y acepta imágenes.
- **Otro servidor**: cualquier servidor compatible con OpenAI, por ejemplo Ollama o LM Studio en la red local.
- **Modelo local**: el modelo se ejecuta en este mismo equipo, sin red, sin clave y sin que nada salga de él (solo en Ru Flux, 64 bits).

## Modelo local

**Modelo ▼ → Guardados** enseña los modelos que hay en los discos; **Buscar en Hugging Face** los busca y los descarga a
`/sys/MODELOS`. También vale copiar ahí un archivo `.gguf` desde otro equipo, o abrirlo con **Elegir archivo...** Si está en otro disco, **Copiar** lo trae a
ese, y así no hace falta tenerlo conectado.

Antes de descargar, cada archivo dice si es para este equipo, según su memoria, su procesador y el sitio en el disco: cabe bien, irá
lento, no cabe en la memoria o no cabe en el disco. Es una estimación. Si es demasiado grande para la
memoria se puede descargar, confirmándolo, pero no se intenta ejecutar aquí.

- **Se usa el procesador, no la tarjeta gráfica.** Ru Flux no sabe calcular con ella, y la de un X220 o un Edge tampoco ayudaría.
- **Qué modelos:** GGUF de las familias Llama, Qwen 2 / 2.5 y Qwen 3 (también DeepSeek R1 y otros hechos sobre ellas), y los **de
  expertos** GPT-OSS, Qwen 3 MoE y Mixtral; en Q4_0, Q4_K, Q5_K, Q6_K, Q8_0, MXFP4, F16 y F32. Si es de otra familia, la descarga se para
  al principio y se dice. Los que Hugging Face da ya partidos (`-00001-of-00003`) no valen.
- **De expertos** quiere decir que en cada capa hay muchos bloques de pesos y para cada palabra contestan solo unos pocos. Hay que tenerlo
  entero en la memoria, pero se lee una parte pequeña: GPT-OSS 20B ocupa 12,1 GB y lee unos 2,6 por palabra, así que va como uno de ese
  tamaño. Pide un equipo con 16 GB.
- **Tamaño:** en un portátil de 2011 lo razonable son modelos de 0,5 a 1,5 mil millones de parámetros (de 0,3 a 1 GB). Contestan
  peor que los de Internet y se equivocan más.
- **En partes:** en un disco FAT32, como el de Ru Flux, un archivo no puede pasar de 4 GB. Los modelos más grandes se guardan allí en partes de 4.000 MB,
  `X.gguf.001`, `X.gguf.002`… Son el archivo cortado, sin nada más: en un Mac se hacen con `split` y se juntan con `cat`. LUMEN los enseña y los usa como uno solo.
- Si la descarga se corta, sigue por donde iba.

El motor (`rust/modelo`) es propio. Lo que un modelo dice queda en el chat como con cualquier otro proveedor. GPT-OSS separa lo que piensa
de lo que contesta, y aquí se ve igual: lo primero, en el bloque plegable. Con **Pensar antes de contestar** en No, piensa menos, pero no
deja de hacerlo. No se le dan herramientas ni la fecha de hoy.

**Cómo se comprueba.** `tools/pruebas/modelo/mini.py` hace modelos diminutos de cada familia; `tools/pruebas/modelo/referencia.py` compara las
cuentas y el corte del texto con las de un `llama-server` en el mismo equipo; `tools/pruebas/modelo/intel.sh` comprueba que la versión para
Intel da lo mismo que la hecha a mano, y `tools/local_test.py`, que Ru Flux dice lo mismo que el Mac
(`tools/pruebas/modelo/grande.py`, con un archivo de más de 4 GB). En GPT-OSS hay una diferencia
a propósito: los límites de YaRN (las posiciones largas) no se redondean, como en el código de OpenAI; llama.cpp sí los redondea.

## Imágenes

En **Archivos** se pueden elegir también imágenes (PNG, JPEG, GIF y BMP; hasta 4 por mensaje). Van con el próximo
mensaje, reducidas a 1280 px como mucho y en JPEG. Hace falta un modelo que acepte imágenes.

## Modelos

- **Modelo ▼** abre la lista: pestañas **Gratis** y **Todos**, búsqueda por nombre o identificador,
  precio por millón de tokens y tamaño del contexto. Se descarga de `/api/v1/models` y se guarda en
  `/sys/ZUNZUN/LUMEN-MODELOS.TXT` (se renueva cada pocas horas o con **Actualizar lista**).
- El modelo por defecto es **Free Models Router** (`openrouter/free`), que elige un modelo gratuito
  disponible. Cada respuesta muestra el modelo que contestó de verdad.
- Sin conexión se muestra una lista básica para poder elegir igualmente.

---

## Funciones

**Chat**
- Respuestas en vivo (SSE), con **Detener** (`Esc`) y **Reintentar** (`Ctrl+R`).
- Markdown: títulos, negrita, código en línea, listas, citas, enlaces, separadores, **tablas con
  bordes** y bloques de código con **Copiar**.
- Bloque plegable de **razonamiento** (DeepSeek R1 y similares).
- Botón derecho en un mensaje: copiar, copiar el código, editar y reenviar, regenerar, borrar.
- Tokens de entrada/salida y tiempo en cada respuesta.
- Los emojis se quitan y los símbolos sin dibujo en la tipografía del sistema se sustituyen.

**Conversaciones**
- Se guardan solas en `/sys/ZUNZUN/LUMEN/` (un archivo de texto por chat), ordenadas por fecha.
- Botón derecho en la lista: renombrar, guardar como Markdown, copiar todo, borrar.
- **Exportar** (`Ctrl+S`) guarda el chat en Markdown en `/sys/DOCS` (se abre con Escritor o Editor).
- **Imprimir** (`Ctrl+P`) usa el diálogo de impresión del sistema (también "Guardar como PDF").

**Ajustes**
- Instrucciones de sistema para todos los chats y, aparte, solo para el chat abierto.
- Temperatura, máximo de tokens y respuesta en vivo (sí/no).
- **Servidor de la API**: cualquier servidor compatible con la API de OpenAI, también en la red local
  (por ejemplo `http://192.168.1.20:11434/v1` para Ollama o `http://192.168.1.20:1234/v1` para
  LM Studio). Con servidores locales la clave es opcional.
- **Borrar todos los chats**.

**Sistema**
- Bilingüe ES / EN (EE. UU.): sigue el idioma de la bandera del panel.
- Ventana redimensionable; la lista de chats se oculta con **Chats** o en ventanas estrechas.
- Atajos: `Intro` enviar, `Mayús+Intro` nueva línea, `Esc` detener o cerrar panel, `Ctrl+N` nuevo
  chat, `Ctrl+L` elegir modelo, `Ctrl+R` reintentar, `Ctrl+S` exportar, `Ctrl+P` imprimir,
  `RePág`/`AvPág` y la rueda para desplazarse.

---

## Diferencias con la versión web

| Web (`index.html`) | ZunzúnOS |
|---|---|
| JavaScript en el navegador | Programa nativo en C, sin JavaScript |
| `localStorage` | Archivos de texto en `/sys/ZUNZUN` (se ven también desde Windows, macOS y Linux) |
| Imágenes adjuntas, dictado y lectura en voz alta | No disponibles |
| Tipografías web y emojis | Tipografía VGA del sistema (CP437) |
| Exportar/importar JSON | Exportar a Markdown, copiar e imprimir |

---

## Si algo falla

- **"certificado no fiable" / "certificado caducado"**: revisa la fecha y hora del equipo.
- **"No hay conexión con el servidor de la API"**: revisa la red (el icono del panel) y el servidor en Ajustes.
- **429**: el modelo gratuito está saturado o has llegado al límite por minuto; espera o elige otro.
- **402**: el modelo es de pago y la cuenta no tiene saldo; usa la pestaña **Gratis**.
- Los errores también quedan en `DIAGNOST.TXT` (raíz de `/sys`) al apagar.

---

## Pruebas

`tools/local_test.py` prueba el modelo local con dos modelos diminutos hechos a propósito y un Hugging Face simulado (`tools/fake_hf.py`).

`tools/fake_openrouter.py` imita la API de OpenRouter (modelos, clave, respuestas en vivo y de una vez,
error 429) y `tools/lumen_test.py` maneja LUMEN en QEMU de principio a fin; está incluida en
`tools/regresion.sh`.
