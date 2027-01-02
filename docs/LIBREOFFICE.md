# LibreOffice en Ru Flux

La suite ofimática completa, opcional: **Writer, Calc, Impress, Draw, Math y Base**, sin cambiarle nada. La ejecuta Polen, igual que
a Firefox ([POLEN.md](POLEN.md)). Escritor, Hoja y Presentar siguen siendo los programas propios, que se abren al instante y no necesitan nada.

**LibreOffice no es parte de Ru Flux** ni viene con él. Lo descarga cada equipo de Alpine Linux cuando su dueño lo pide.

## Instalar

**Inicio → Oficina → LibreOffice**, e Instalar. Se descargan unos 340 MB y queda en `/sys/PROGRAMAS/LIBREOFFICE.ZPK`, de unos 380.

- La Guardia de red pregunta si puede salir a Internet, como con los demás programas.
- Se puede seguir usando el equipo. Si se corta o se para, la próxima vez sigue por donde iba.
- Sin Internet: con `LIBREOFFICE.ZPK` de otro equipo en una memoria, **Desde un archivo…** o doble clic en él.
- Para quitarlo: **Configuración → Desinstalar programas**. Pregunta aparte por los ajustes; los documentos no se tocan.
- Para ponerlo al día: **Inicio → Sistema → Actualizar LibreOffice**. Descarga solo lo que cambia y guarda la versión anterior; si la nueva no
  se abre, vuelve a la que funcionaba.

**Hace falta** un PC de 64 bits, 2 GB de memoria (mejor 4) y unos 800 MB libres mientras se instala. Solo lo abre el administrador: no está en la
sesión de invitado ni en el modo niños, ni en los sistemas de 32 bits o de la Raspberry Pi.

## Usarlo

- **Los documentos se guardan en Documentos** (`/sys/DOCS`), que es la carpeta que sale al guardar. La «Carpeta personal» de LibreOffice está en
  memoria y solo conserva los ajustes.
- **Qué abre él al hacer doble clic:** lo que los programas propios no entienden o entienden peor (DOC, XLS, PPT, PPTX, ODS, ODP, ODG, ODB, Visio,
  Publisher…). DOCX, ODT, RTF, XLSX, CSV y TXT siguen abriéndose con Escritor, Hoja y Editor; con **Abrir con… → LibreOffice** se abren con él, y
  **Abrir siempre con…** lo deja así.
- **Imprimir** lleva al cuadro de imprimir de Ru Flux, con sus impresoras y «Guardar como PDF».
- **Los enlaces y la ayuda** se abren en Firefox si está instalado, y si no en el navegador del sistema. La ayuda es la de Internet.
- **Idioma:** el del sistema (español, inglés o alemán), con su corrector, separación de sílabas y sinónimos.
- **Al apagar** con documentos sin guardar, LibreOffice pregunta, y se puede decir que no se apague.
- Un disco o una memoria en solo lectura lo es también para LibreOffice: se cambia en Archivos.

## Qué no hay

- Sin probar: las macros en Python, LibreLogo, las transiciones en 3D de Impress (no hay aceleración gráfica) y trabajar con servidores remotos.
- Las letras de Microsoft no se pueden repartir. En su lugar van otras con las mismas medidas: Carlito (Calibri), Caladea (Cambria) y
  Liberation (Arial, Times New Roman y Courier New).

## Cómo está hecho

Ru Flux lleva solo una semilla de 96 KB (`user/res/libreoffice.zpk`): la lista de los 189 componentes, nuestras piezas y unos índices que en un
Linux se hacen al instalar. Con ella, el instalador lee las listas de Alpine 3.25, comprueba su firma, calcula qué hace falta, lo descarga con su
suma comprobada y monta el `.ZPK`. Los diccionarios y la letra Caladea vienen de sus repositorios, en una versión fija y con su SHA-256
(`user/res/libreoffice.txt`).

| Archivo | Qué hay |
|---|---|
| `user/apps/libre.c` | LibreOffice: lo mismo que `polen.c`, compilado para él |
| `user/apps/polen/libre.c` | Lo suyo: otro documento en el que ya está abierto, impresora, enlaces, carpeta de documentos |
| `user/apps/librea.c` | Instalar y actualizar: lo mismo que `renueva.c` |
| `rust/paquete` | Las listas y paquetes de Alpine, y hacer el `.ZPK` |
| `tools/polen/libreoffice/` | La lista de componentes, `semilla.sh` (hace la semilla) y `repo.sh` (descarga todo para las pruebas) |

## Pruebas

```bash
tools/polen/libreoffice/repo.sh
```

```bash
tools/libre_test.py CARPETA
```

Doce partes en QEMU, contra un Alpine de este mismo equipo: instalar desde cero con una descarga cortada, otra estropeada y dejándolo a medias; actualizar;
instalar de un archivo; escribir, guardar e imprimir un documento de Word; una base de datos con su tabla; la ayuda en Firefox con los dos abiertos; apagar
con cambios sin guardar; alemán; poca memoria, y desinstalar.
