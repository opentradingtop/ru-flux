# ThinkPad E560 (20EV)

El equipo: Core i5-6200U (Skylake), 16 GB, teclado alemán con numérico y lector de huella de deslizar.

Componentes confirmados en un equipo de verdad (1/1/2027, arranque BIOS). BIOS con DSDT `LENOVO TP-R00`.

| Componente | Número | Estado |
|---|---|---|
| Gráfica Intel HD 520 | 8086:1916 | Imagen a 1920x1080: **va**, y el brillo |
| Red por cable Intel I219-V | 8086:1570 | **Va** (dirección por DHCP y webs abiertas) |
| Sonido Intel con Conexant CX11852 | 8086:9d70, códec 14f1:5111 | **Va** |
| Disco SATA (AHCI) | 8086:9d03 | **Va**: ve el disco y sus tres particiones NTFS |
| USB 3 | 8086:9d2f | **Va** (memoria y ratón) |
| Cámara | 04f2:b541 (de otros E560) | **No contesta**. Está en la toma USB 7 (lo dice la BIOS, `WCAM`): se anuncia como de velocidad plena y da error (código 4) de las dos maneras de saludar. En Windows funcionaba. Con la 0.9.23 (un reinicio por intento) sigue igual, y **tampoco la BIOS se entiende con ella**: deja esa toma en `6e1` (conectada, sin activar) y las del Bluetooth y el lector de huella en `663` (activas), con la cámara activada en sus ajustes. Apunta a la cámara o a su cable |
| Batería | controlador del ThinkPad | **Va** (carga y cargador) |
| Teclas de calculadora, navegador y carpeta | PS/2 | **Van** |
| Teclas Fn | controlador del ThinkPad | **Van** desde la 0.9.18 (modo ACPI). Fn+Esc no enseña nada |
| Botón de encender | ACPI | **Va** desde la 0.9.18 |
| Panel y TrackPoint | PS/2, `LEN2020` | ALPS versión 7 (E7 `73 03 0a`, EC `88 b0 13`). Como ratón, **van** hasta la 0.9.19. Con gestos, la 0.9.20 no movía el puntero; corregido en la 0.9.21: **los gestos van en el equipo** (1/1/2027) |
| WiFi Intel 3165 | 8086:3166 | **Va** desde la 0.9.19 (WPA2, canal 8). Solo 2,4 GHz. Necesita `ZUNZUN/FIRMWARE/iwlwifi-7265D-29.ucode` |
| Lector de huella Validity VFS5011 | 138a:0011 | Lee bien en el equipo (0.9.22; Configuración, Entrar con la cara). Para entrar, todavía no. Necesita `ZUNZUN/FIRMWARE/VFS5011.BIN` |
| Lector de tarjetas Realtek RTS522A | 10ec:522a | **No va**: no es SDHCI |
| Bluetooth Intel | 8087:0a2a | **No va**: Ru Flux no tiene Bluetooth |

**LUMEN con GPT-OSS 20B:** con 16 GB de memoria, contesta a unas 2 fichas por segundo usando solo el procesador (2/1/2027). Ver `LUMEN.md`.
