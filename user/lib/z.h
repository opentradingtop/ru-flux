/* libz - biblioteca de las aplicaciones de ZunzunOS */
#pragma once
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned int u32;
typedef int i32;
#if defined(__arm__) || defined(__i386__)
/* Raspberry Pi (ARMv7) y PC de 32 bits (i686): los punteros y size_t miden 32 bits. El codigo de los programas usa long como
   entero de 64 bits (tamanos, tiempos, fechas de certificados...), como en x86_64; para que siga igual, en la Pi
   long se convierte en long long. Por eso, a partir de aqui no se puede escribir "long long": se usa i64 o u64. */
typedef unsigned long long u64; typedef long long i64; typedef __SIZE_TYPE__ size_t;
#define long long long
#else
typedef unsigned long u64; typedef long i64; typedef unsigned long size_t;
#endif
typedef __builtin_va_list va_list;
#define va_start __builtin_va_start
#define va_end __builtin_va_end
#define va_arg __builtin_va_arg
#define NULL ((void *)0)
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define MAX(a, b) ((a) > (b) ? (a) : (b))
const char *tr(const char *s); const char *trl(const char *s); const unsigned char *z_glyph(int cp);
#define _(s) tr(s)

#if defined(Z_LINUX)
/* Linux (escritorio remoto para Debian): las llamadas al sistema las atiende linux/zlinux.c con X11, PulseAudio y POSIX */
long sc5(long n, long a, long b, long c, long d, long e); u64 z_cycles(void);
#elif defined(__arm__)
/* llamada al sistema: svc #0 con el numero en r7 y los argumentos (32 bits) en r0-r4; el resultado vuelve en r0:r1 */
static inline long sc5(int n, int a, int b, int c, int d, int e) {
    register int r0 __asm__("r0") = a, r1 __asm__("r1") = b, r2 __asm__("r2") = c, r3 __asm__("r3") = d, r4 __asm__("r4") = e, r7 __asm__("r7") = n;
    __asm__ volatile("svc #0" : "+r"(r0), "+r"(r1) : "r"(r2), "r"(r3), "r"(r4), "r"(r7) : "memory", "cc");
    return (long)((u64)(u32)r1 << 32 | (u32)r0);
}
/* contador del temporizador generico (el kernel deja leerlo desde los programas) */
static inline u64 z_cycles(void) { u32 lo, hi; __asm__ volatile("isb; mrrc p15, 1, %0, %1, c14" : "=r"(lo), "=r"(hi)); return (u64)hi << 32 | lo; }
#elif defined(__i386__)
/* llamada al sistema: int $0x40 con el numero en eax y los argumentos (32 bits) en ebx, ecx, edx, esi y edi;
   el resultado (64 bits) vuelve en edx:eax */
static inline long sc5(int n, int a, int b, int c, int d, int e) {
    u32 lo, hi; __asm__ volatile("int $0x40" : "=a"(lo), "=d"(hi) : "0"(n), "b"(a), "c"(b), "1"(c), "S"(d), "D"(e) : "memory", "cc");
    return (long)((u64)hi << 32 | lo);
}
static inline u64 z_cycles(void) { return __builtin_ia32_rdtsc(); }
#else
static inline long sc5(long n, long a, long b, long c, long d, long e) {
    long r; __asm__ volatile("int $0x40" : "=a"(r) : "a"(n), "b"(a), "c"(b), "d"(c), "S"(d), "D"(e) : "memory", "cc"); return r;
}
static inline u64 z_cycles(void) { return __builtin_ia32_rdtsc(); }
#endif
#define SC0(n) sc5(n, 0, 0, 0, 0, 0)
#define SC1(n, a) sc5(n, (long)(a), 0, 0, 0, 0)
#define SC2(n, a, b) sc5(n, (long)(a), (long)(b), 0, 0, 0)
#define SC3(n, a, b, c) sc5(n, (long)(a), (long)(b), (long)(c), 0, 0)
#define SC4(n, a, b, c, d) sc5(n, (long)(a), (long)(b), (long)(c), (long)(d), 0)
#define SC5(n, a, b, c, d, e) sc5(n, (long)(a), (long)(b), (long)(c), (long)(d), (long)(e))

typedef struct { u32 acc, inact, border, ttxt, ttxt2, close, d1, d2, panel1, panel2, ui_acc, ui_acc2, ui_bg, ui_panel, ui_line, ui_text, ui_muted, ui_white; u32 title_sc, text_sc, panel_top, menu_grid, icon_sc, show_icons, motif, lang, gen; } ztheme;
extern ztheme TH;
enum { L_ES, L_EN, L_DE, L_N };   /* TH.lang: espanol, ingles, aleman */
#define Z3(es, en, de) (TH.lang == L_DE ? (de) : TH.lang == L_EN ? (en) : (es))
#define COMA (TH.lang == L_EN ? '.' : ',')   /* la de los decimales */
typedef struct { u32 type, win; i32 x, y; u32 key, ch, mods, btn; } zevent;
enum { EV_NONE, EV_KEY, EV_KEYUP, EV_MOVE, EV_DOWN, EV_UP, EV_WHEEL, EV_CLOSE, EV_RESIZE, EV_FOCUS, EV_BLUR, EV_WINLIST, EV_ENTER, EV_LEAVE, EV_THEME, EV_JOY, EV_REDRAW, EV_DEDO, EV_DESLIZA, EV_DENTRO };   /* EV_DEDO: panel en modo dedo (z_dedo): x,y del panel (y hacia arriba), key = presion | ancho << 8, button = botones */
enum { K_ENTER = 0x28, K_ESC = 0x29, K_BS = 0x2A, K_TAB = 0x2B, K_F1 = 0x3A, K_F5 = 0x3E, K_INS = 0x49, K_HOME = 0x4A, K_PGUP = 0x4B, K_DEL = 0x4C, K_END = 0x4D, K_PGDN = 0x4E, K_RIGHT = 0x4F, K_LEFT = 0x50, K_DOWN = 0x51, K_UP = 0x52 };
#define M_SHIFT 1
#define M_CTRL 2
#define M_ALT 4
#define WF_DECOR 1
#define WF_RESIZE 2
#define WF_DESKTOP 4
#define WF_PANEL 8
#define WF_POPUP 16
#define WF_LOCK 32
#define WF_DENTRO 128   /* un trozo de otra ventana (la de fuera, en x): no sale en la pantalla; la de fuera recoge su imagen y le manda los sucesos con z_dentro. En los EV_DENTRO que le llegan: x, la ventana; y, su programa */
/* zwininfo.state: 1 minimizada, 2 maximizada, 4 pantalla completa, 0x100 con el foco y, con varios escritorios (Ru Flux): */
#define WS_OTRO 0x200    /* en un escritorio que no se esta viendo */
#define WS_FIJA 0x400    /* se ve en todos */
#define WS_ESC(s) ((int)((s) >> 12 & 3))   /* su escritorio, de 0 a 3 */
#define O_READ 1
#define O_WRITE 2
#define O_CREATE 4
#define O_TRUNC 8
#define O_APPEND 16
typedef struct { i32 x, y, w, h; u32 flags; u64 title; } zwincfg;
typedef struct { u32 id; i32 x, y, w, h; u32 flags, state; u64 canvas; char title[64]; int pid; } zwininfo;
typedef struct { u64 size; u32 is_dir; u32 mtime; char name[256]; } zdirent;
typedef struct { int pid; int threads; char name[32]; u64 mem_kb; u64 cpu; } zproc;
typedef struct { u64 mem_total, mem_free, uptime_ms; u32 scr_w, scr_h, nproc, boot_mode; char cpu[49]; char pad[7]; u64 tsc_khz; int layout; u8 hwmac[6], pad2[2]; } zsys;   /* hwmac: tarjeta de red integrada, identifica al equipo */
typedef struct { char name[16]; char fstype[8]; char label[16]; u64 total, free_b; char dev[16]; u32 ro, pad; } zmount;
typedef struct { u8 mac[6]; u8 up, dhcp, local; u32 ip, mask, gw, dns; u64 rxp, txp, rxb, txb; char name[8]; char kind[16]; } znet;
typedef struct { u8 bus, dev, fn, cls, sub, pif; u16 vendor, device; } zpci;
typedef struct { char name[16]; char model[41]; u64 sectors; u32 ssize; u32 removable; } zdisk;
typedef struct { char name[16]; u64 start, sectors; } zpart;

/* sistema */
static inline void z_exit(int c) { SC1(0, c); for (;;); }
static inline void z_yield(void) { SC0(1); }
static inline void z_sleep(int ms) { SC1(2, ms); }
static inline u64 z_ms(void) { return SC0(3); }
static inline void z_time(u32 *t) { SC1(4, t); }
static inline int z_spawn(const char *p, const char *a) { return SC2(5, p, a); }
static inline int z_kill(int p) { return SC1(6, p); }
static inline int z_procs(zproc *o, int n) { return SC2(7, o, n); }
static inline void z_sysinfo(zsys *s) { SC1(8, s); }
static inline void *z_sbrk(long n) { return (void *)SC1(9, n); }
static inline void z_log(const char *s) { SC1(12, s); }
static inline int z_dmesg(char *b, int n) { return SC2(13, b, n); }
static inline void z_setlayout(int l) { SC1(14, l); }
static inline void z_clip_set(const char *b, int n) { SC2(15, b, n); }
extern int ui_pega_llano;   /* al pegar, guiones largos y comillas tipograficas se vuelven normales (terminal) */
static inline int z_clip_get(char *b, int n) { return SC2(16, b, n); }
static inline void z_reboot(void) { SC1(90, 1); }
static inline void z_poweroff(void) { SC1(90, 0); }
/* "--imprimir RUTA": abrir el archivo y mostrar enseguida el dialogo Imprimir (lo usa Archivos) */
static inline const char *z_print_arg(const char *a, int *p) { const char *k = "--imprimir "; int i = 0; while (k[i] && a[i] == k[i]) i++; *p = !k[i]; return *p ? a + 11 : a; }
/* sesion: 0 consulta (bits 0-2 modo 1 admin 2 invitado, 8 hay PIN, 16 hay /sys), 1 entrar como admin, 2 invitado, 3 cerrar, 4 cambiar PIN, 5 comprobar PIN */
static inline int z_sess(int op, const char *a, const char *b) { return SC3(109, op, a, b); }
static inline long z_sess_cara(int op, const void *r, long n, const char *pin) { return SC4(109, op, r, n, pin); }   /* 7 entrar con la cara (0: dentro), 8 guardarla, 9 borrarla, 10 probarla, 11 si ha aprendido; ver kernel/sesion.c */
#define SESS_APAGAR (-200)   /* z_sess 1 (entrar) y 5 (desbloquear): tercer PIN incorrecto seguido, el escritorio apaga el equipo */
/* guardia de red: registro de conexiones y permiso de Internet por programa (kernel/guardia.c) */
typedef struct { u64 t, t0; u32 seq, ip; u16 port; u8 proto, verdict; u32 count; char app[24]; char host[48]; u64 tx, rx; } zconn;   /* verdict 1 Internet, 2 bloqueado, 3 red local */
typedef struct { char name[24]; u32 pol; } zrule;   /* pol 0 preguntar, 1 permitir, 2 bloquear */
typedef struct { u32 id; int pid; char name[24], host[48]; u32 ip; u32 port; } zask;
static inline long z_guard(int op, const void *a, long b) { return SC3(114, op, a, b); }
/* cifrado de datos: op 0 estado (1 activado, 2 abierto, 4 desactivandose), 1 abrir, 2 activar, 3 empezar a desactivar, 4 terminar */
static inline long z_crypt(int op, const char *pass) { return SC2(115, op, pass); }
int z_pick_file(const char *title, const char *exts, char *out, int cap);   /* selector de archivos (zpick.c) */
int z_pick_save(const char *title, const char *exts, char *out, int cap);   /* lo mismo para guardar: out trae el nombre que se propone (con su carpeta) y vuelve con el elegido */
int z_pick_files(const char *title, const char *exts, char *out, int cap);   /* varios: una ruta por linea */
int z_pick_dir(const char *title, char *out, int cap);   /* el mismo selector para elegir una carpeta */
int z_pass_dialog(const char *title, const char *msg, char *buf, int cap); int z_crypt_rewrite(void (*progress)(int n, void *ctx), void *ctx);
int z_rules_load(void); int z_rules_save(void); const char *z_app_name(const char *bin);
/* bateria: o[0] hay, o[1] %, o[2] cargando, o[3] con cargador, o[4] descargando; error si no se puede leer */
static inline int z_battery(int o[5]) { return SC1(113, o); }
/* limite de carga: op 0 estado (1 bateria, 2 limitable, 4 simulada; bits 8-15 inicio, 16-23 parada), 1 umbrales (inicio, parada),
   2 simular (porcentaje o -1, cargador), 3 modelo (48 bytes en a) */
static inline long z_bat_ctl(int op, long a, long b) { return op == 3 ? SC2(121, 3, a) : SC3(121, op, a, b); }
#define CLOSE_APAGAR 1     /* EV_CLOSE con e.x = 1: el equipo se apaga; si hay cambios, preguntar si se guardan */
#define CLOSE_APAGAR_YA 2  /* e.x = 2: se apaga sin nadie delante (pantalla bloqueada): guardar sin preguntar */
static inline long z_idle_ms(void) { return SC0(110); } /* tiempo sin tocar teclado ni raton */
static inline long z_quiet_ms(void) { return SC1(110, 1); } /* tiempo sin que suene nada */
static inline void z_viendo(void) { SC1(110, 2); } /* hay un video en marcha: que no salte el salvapantallas (repetir cada pocos segundos) */
static inline long z_viendo_ms(void) { return SC1(110, 3); }
/* escritorio remoto (llamada 122): 0 puntero (x, y, forma 0 flecha, 1-4 flechas de cambiar tamano), 1 tecla (HID, pulsada),
   2 raton (x, y, botones, rueda), 3 copia de lo que suena (1/0), 4 leerla (PCM 48 kHz estereo 16 bits), 5 contador de cambios
   del portapapeles. 1-4 solo para el programa remoto. Ventanas: zw_op(id, 6, 1) no pintar el puntero encima (el programa
   pinta el suyo), zw_op(id, 7, 1) recibir todas las teclas tal cual con el foco (tambien Mayus, Ctrl, Alt y los atajos) */
static inline long z_remote(int op, long a, long b, long c, long d) { return SC5(122, op, a, b, c, d); }
static inline int z_screen(int on) { return SC1(111, on); }
static inline int z_capture(u32 *px, long npix) { return SC2(112, px, npix); } /* devuelve ancho << 16 | alto */
int z_png_save(const char *path, const u32 *px, int w, int h);
/* video: JPEG y AVI (MJPEG + PCM) */
long z_jpeg_encode(const u32 *px, int w, int h, int quality, u8 **out);
typedef struct { int fd, w, h, fps, arate, frames, nidx, cap; long movi, pos, asamples; u8 *idx; } zavi_t;
typedef struct { int fd; long n; int w, h, nf, capf, na, capa, vstream, astream, achan, arate, abits; u32 us_frame; long *fo, *fl, *ao, *al; } zavi_r;
int zavi_open(zavi_t *a, const char *path, int w, int h, int fps, int arate); int zavi_frame(zavi_t *a, const u8 *jpg, long n); int zavi_audio(zavi_t *a, const short *pcm, long samples); int zavi_close(zavi_t *a);
int zavi_load(zavi_r *r, const char *path); u8 *zavi_read(zavi_r *r, int i, long *n); u8 *zavi_read_audio(zavi_r *r, int i, long *n); void zavi_free(zavi_r *r);
/* imagen en el portapapeles */
int z_clip_set_img(const u32 *px, int w, int h); u32 *z_clip_get_img(int *w, int *h);
int z_shortcut_target(const char *path, char *out, int cap); int z_make_shortcut(const char *target, const char *dir, char *made, int cap);
static inline int z_pci(zpci *o, int n) { return SC2(91, o, n); }
static inline int z_acpi_guarda(const char *ruta) { return SC1(127, ruta); }   /* tablas ACPI del equipo (DSDT, SSDT, ECDT) */
static inline int z_dedo(int si) { return SC1(128, si); }   /* panel tactil en "modo dedo" (posicion y presion del dedo, para firmar): 1 si queda puesto, 0 si el equipo no lo admite */
static inline long z_panel(int op, u64 v) { return SC2(128, op + 2, v); }   /* panel tactil Synaptics: 0 que hay (1 panel, 2 gestos puestos, 4 manda el segundo dedo, 8 los cuenta, 16 todo el es un boton),
   1 gustos (1 con gestos, 2 la pagina sigue a los dedos; solo el escritorio), 2 paquete de mentira (pruebas en maquina virtual), 3 gustos del teclado de Apple (1 las F son F, 2 la tecla º y la de < cambiadas;
   solo el escritorio), 4 su luz (de 0 a 100, o mas de 255 para saberla; menos de 0 si no tiene). En 0, ademas: 32 el panel es de Apple, 64 hay teclado de Apple. EV_DESLIZA (solo tras zw_op(id, 13, 1)): key y ch, micras que baja y va a la derecha la pagina; btn 1, fin */
static inline int z_disks(zdisk *o, int n) { return SC2(92, o, n); }
static inline int z_bright_set(int p) { return SC1(93, p); }
static inline int z_bright_get(void) { return SC0(94); }
static inline int z_disk_read(const char *n, u64 l, int c, void *b) { return SC4(95, n, l, c, b); }
static inline int z_disk_write(const char *n, u64 l, int c, const void *b) { return SC4(96, n, l, c, b); }
static inline int z_disk_rescan(const char *n) { return SC1(97, n); }
static inline int z_parts(const char *n, zpart *o, int m) { return SC3(98, n, o, m); }
static inline int z_fat_contig(const char *p, u64 size, u64 *lba) { return SC3(101, p, size, lba); }
static inline void z_theme_get(ztheme *t) { SC1(102, t); }
static inline void z_rtc_set(const u32 *t) { SC1(104, t); }
static inline int z_rtc_desfase(int pon, int min) { return (int)SC3(104, 0, pon, min); }
static inline void z_joy_inject(u32 b, int dx, int dy) { SC3(105, b, dx, dy); }
static inline int z_eject(const char *dev) { return SC1(106, dev); }
static inline long z_falta(char *nombre16) { return SC2(116, 4, nombre16); }   /* segundos que se va a esperar aun al disco del sistema, que se ha ido; 0 si esta */
static inline void z_no_esperar(void) { SC1(116, 5); }
/* clonador: 0 desmonta las particiones de un disco, 1 cuenta sus escrituras, 2 congela sus unidades (solo lectura), 3 las descongela */
static inline long z_disk_ctl(int op, const char *dev) { return SC2(116, op, dev); }
typedef struct { char nombre[16]; u16 fabricante, modelo; u32 abierto; char chip[8], producto[80]; } zserie;   /* puerto serie por USB */
static inline long z_serie(int op, long h, void *p, long n) { return SC4(125, op, h, p, n); } /* 0 lista (n fichas), 1 abrir (nombre, baudios), 2 leer sin esperar, 3 escribir, 4 cerrar, 5 baudios */
typedef struct { u16 ancho, alto; u32 formato, ritmo; } zmedida;   /* formato: 0 YUY2, 1 JPEG; ritmo: cada cuanto, en unidades de 100 ns */
typedef struct { char nombre[16], producto[64]; u16 fabricante, modelo; u32 ocupada, n; zmedida medidas[24]; } zcamara;
typedef struct { char nombre[16]; zmedida m; } zcamara_pide;
static inline long z_wifi(int op, void *p, long n, const void *q) { return SC4(129, op, p, n, q); } /* 0 estado (128 bytes), 1 redes (48 bytes cada una), 2 buscar, 3 conectar (p nombre, n = largo | largo de la contrasena << 8, q contrasena), 4 desconectar, 5 olvidar (p nombre, n largo) */
static inline long z_camara(int op, long h, void *p, long n) { return SC4(126, op, h, p, n); } /* 0 lista (n fichas), 1 encender (zcamara_pide, que vuelve con lo que hay), 2 la ultima imagen si es nueva, 3 apagar, 4 cuantas hay encendidas */
static inline long z_huella(int op, void *p, long n) { return SC3(133, op, p, n); } /* lector de huella: 0 como esta (6 u32: si hay, estado, lecturas, lineas, vistas, paso); lo demas, solo el programa Huella */
static inline long z_imux(int op, void *buf, long n, int ms) { return SC4(117, op, buf, n, ms); } /* usbmux del iPhone: 0 conexion, 1 escribir, 2 leer */
static inline void z_theme_set(const ztheme *t) { SC1(103, t); }
static inline int z_set_ro(const char *mnt, int ro) { return SC2(99, mnt, ro); }
static inline int z_add_part(const char *d, u64 st, u64 n) { return SC3(100, d, st, n); }
/* nucleos del procesador (Ru Flux): 0 en a, la hora y dos numeros por nucleo (trabajando y, de eso, esperando al sistema), todo en us, y
   devuelve cuantos hay en marcha; 1 usar solo a (0, todos); 2 cuantos se usan. En los demas sistemas, error */
static inline long z_cores(int op, u64 a, long n) { return SC3(124, op, a, n); }
int z_thread(void (*fn)(void *), void *arg, int stack);

/* ventanas */
/* ordenes sobre una ventana: 1 traerla delante (o ir a su escritorio), 2 minimizar, 3 moverla a (a, b), 4 maximizar o restaurar, 5 pedirle
   que se cierre, 9 pantalla completa; con varios escritorios (solo Ru Flux; en los demas, error): 10 pasar al escritorio a (0 a 3; -1 solo preguntar) y
   devuelve el que se ve, 11 llevar la ventana al escritorio a (con b, se va detras), 12 verla en todos (1) o solo en este (0) */
static inline int zw_op(int id, int op, long a, long b) { return SC4(23, id, op, a, b); }
static inline long z_dentro(int op, int id, const void *p, long n) { return SC4(132, op, id, p, n); }   /* 0 mandar un zevent a la de dentro (o EV_DENTRO, con key, a la de fuera), 1 la imagen de la de dentro en p (caben n puntos): ancho << 16 | alto. Dibujar en la de dentro manda a la de fuera EV_DENTRO con x = cual y key = 0; cerrarla, key = ~0 */
static inline int zw_info(int id, zwininfo *i) { return SC2(24, id, i); }
static inline int zw_list(zwininfo *o, int n) { return SC2(25, o, n); }
static inline int z_event_raw(zevent *e, long ms) { return SC2(26, e, ms); }
int z_event(zevent *e, long ms); extern int z_joy_raw;
static inline int zw_title(int id, const char *t) { extern void z_title_key(int, const char *); z_title_key(id, t); return SC2(28, id, tr(t)); }

/* archivos */
static inline int z_open(const char *p, int f) { return SC2(40, p, f); }
static inline int z_close(int f) { return SC1(41, f); }
static inline long z_read(int f, void *b, long n) { return SC3(42, f, b, n); }
static inline long z_write(int f, const void *b, long n) { return SC3(43, f, b, n); }
static inline long z_seek(int f, long o, int w) { return SC3(44, f, o, w); }
static inline int z_stat(const char *p, zdirent *d) { return SC2(45, p, d); }
static inline int z_readdir(const char *p, int i, zdirent *d) { return SC3(46, p, i, d); }
static inline int z_mkdir(const char *p) { return SC1(47, p); }
static inline int z_unlink(const char *p) { return SC1(48, p); }
static inline int z_rename(const char *a, const char *b) { return SC2(49, a, b); }
static inline int z_mounts(zmount *o, int n) { return SC2(50, o, n); }
static inline void z_sync(void) { SC0(51); }
void *z_readfile(const char *p, long *size);
int z_writefile(const char *p, const void *b, long n); int z_recover_tmp(const char *dir, int depth);
const char *z_errstr(int e);

/* red */
static inline int z_socket(int t) { return SC1(60, t); }
static inline int z_connect(int s, u32 ip, int port, int to) { return SC4(61, s, ip, port, to); }
static inline long z_send(int s, const void *b, long n) { return SC3(62, s, b, n); }
static inline long z_recv(int s, void *b, long n, int to) { return SC4(63, s, b, n, to); }
static inline int z_dns(const char *h, u32 *ip) { return SC2(64, h, ip); }
static inline int z_ping(u32 ip, int to, int seq) { return SC3(65, ip, to, seq); }
static inline int z_netinfo(znet *n) { return SC1(66, n); }
static inline int z_bind(int s, int p) { return SC2(67, s, p); }
static inline int z_accept(int s, int to) { return SC2(68, s, to); }
static inline long z_sendto(int s, u32 ip, int port, const void *b, long n) { return SC5(69, s, ip, port, b, n); }
/* recibe un datagrama UDP; from[0] = IP de quien lo envia, from[1] = su puerto */
static inline long z_recvfrom(int s, void *b, long n, int to, u32 from[2]) { return SC5(70, s, b, n, to, from); }
static inline int z_peer(int s, u32 from[2]) { return SC2(71, s, from); }   /* direccion y puerto del otro extremo (TCP) */
int z_parse_ip(const char *s, u32 *ip); void z_fmt_ip(u32 ip, char *o);

/* sonido */
static inline long z_audio(const void *b, long n) { return SC2(80, b, n); }
char *strncpy0(char *, const char *, size_t); static inline int z_audio_info(char *b, int n) { int r = SC2(81, b, n); const char *t = tr(b); if (t != b) strncpy0(b, t, n); return r; }
static inline int z_audio_vol(int v) { return SC1(82, v); }
static inline int z_audio_space(void) { return SC1(83, 0); }
/* mezclado con lo que suenen los demas, en vez de a la cola: *pos es la posicion del flujo (empieza en 0) y lim cuanto se puede adelantar; dice cuanto ha cabido */
static inline long z_audio_mezcla(u64 *pos, const void *b, long n, u32 lim) { return SC4(80, b, n, pos, lim); }
static inline long z_audio_falta(u64 pos) { return SC2(83, 2, pos); }   /* bytes que faltan por oirse */
static inline int z_audio_corta(void) { return SC1(83, 1); }   /* callar ya, sin esperar a que acabe lo que la tarjeta tiene pendiente */
static inline int z_rec_start(void) { return SC0(84); }
static inline long z_rec_read(void *b, long n) { return SC2(85, b, n); }
static inline void z_rec_stop(void) { SC0(86); }
static inline void z_rec_gain(int g) { SC1(87, g); }
static inline int z_rec_mudo(void) { return SC1(87, -2); }   /* calla el microfono, o lo devuelve: 1 si queda callado */
static inline int z_rec_oyentes(void) { return SC1(87, -1); }   /* cuantos programas estan escuchando el microfono */

/* C */
void *memcpy(void *, const void *, size_t); void *memset(void *, int, size_t); void *memmove(void *, const void *, size_t);
int memcmp(const void *, const void *, size_t); size_t strlen(const char *); int strcmp(const char *, const char *);
int strncmp(const char *, const char *, size_t); int strncasecmp(const char *, const char *, size_t); int strcasecmp(const char *, const char *); char *strcpy(char *, const char *);
char *strncpy0(char *, const char *, size_t); char *strchr(const char *, int); char *strrchr(const char *, int); char *strstr(const char *, const char *);
char *strcasestr(const char *, const char *); char *strcat(char *, const char *); int atoi(const char *); double atof(const char *);
size_t z_msize(void *); void *malloc(size_t); void *calloc(size_t, size_t); void *realloc(void *, size_t); void free(void *); char *strdup(const char *);
int vsnprintf(char *, size_t, const char *, va_list); int snprintf(char *, size_t, const char *, ...);
int utf8_next(const char **); int utf8_put(u32, char *); int tolower(int); int toupper(int); int isspace(int); int isdigit(int); int isalpha(int);
void qsort(void *, size_t, size_t, int (*)(const void *, const void *));
u32 rnd(void);
/* MP3: codificador propio (zmp3.c, MPEG-1 Layer III CBR: 32/44,1/48 kHz, 32-320 kbps) y decodificador propio (zmp3d.c: capas I, II y III de MPEG-1, 2 y 2.5) */
typedef struct zmp3 zmp3; zmp3 *mp3e_new(int rate, int ch, int kbps); long mp3e_put(zmp3 *e, const short *pcm, long frames, u8 *out); long mp3e_end(zmp3 *e, u8 *out); void mp3e_free(zmp3 *e);
typedef struct zmp3d zmp3d; zmp3d *mp3d_new(void); int mp3d_frame(zmp3d *d, const u8 *b, long n, short *pcm, int *used, int *hz, int *ch);
double z_sqrt(double); double z_pow(double, double); double z_sin(double); double z_cos(double); double z_tan(double); double z_atan(double); double z_ln(double); double z_exp(double); double z_floor(double); double z_fabs(double);

/* grafica */
typedef struct { int id, w, h; u32 *px; int cx0, cy0, cx1, cy1; void *zs; } zwin;
/* seleccionar texto con el raton (zsel.c): zs_area al empezar a dibujar la zona, zs_show antes de presentar, zs_event con cada evento */
void zs_area(zwin *, int x, int y, int w, int h, int scroll); void zs_stop(zwin *); void zs_show(zwin *); int zs_event(zwin *, zevent *); int zs_has(zwin *); int zs_copy(zwin *); char *zs_text(zwin *); void zs_clear(zwin *); void zs_all(zwin *); int zs_dragging(zwin *);
void zs_rec(zwin *, int x, int y, int sc, const char *s); void zs_add(zwin *, int x, int y, int h, const char *s, const short *cx, int n, int cw);
zwin *zw_new(const char *title, int x, int y, int w, int h, u32 flags);
void zw_close(zwin *); void zw_present(zwin *); void zw_present_rect(zwin *, int, int, int, int); void zw_resized(zwin *, int, int);
void zw_clip(zwin *, int, int, int, int); void zw_noclip(zwin *);
void g_clear(zwin *, u32); void g_rect(zwin *, int, int, int, int, u32); void g_frame(zwin *, int, int, int, int, u32);
void g_pixel(zwin *, int, int, u32); void g_line(zwin *, int, int, int, int, u32); void g_circle(zwin *, int, int, int, u32, int fill);
void g_grad(zwin *, int, int, int, int, u32, u32); void g_round(zwin *, int, int, int, int, int, u32); void g_icono(zwin *, int x, int y, int lado, const char *bin, u32 fondo);
int g_text(zwin *, int x, int y, const char *, u32); int g_textb(zwin *, int x, int y, const char *, u32); int g_text2(zwin *, int x, int y, const char *, u32, int scale);
int g_textw(const char *); int g_parrafo(zwin *, int x, int y, int ancho, const char *, u32); void g_image(zwin *, int, int, int, int, const u32 *);
void g_glyph(zwin *, int x, int y, int cp, u32 c);

/* controles */
#define UI_BG TH.ui_bg
#define UI_PANEL TH.ui_panel
#define UI_LINE TH.ui_line
#define UI_TEXT TH.ui_text
#define UI_MUTED TH.ui_muted
#define UI_ACC TH.ui_acc
#define UI_ACC2 TH.ui_acc2
#define UI_WHITE TH.ui_white
int ui_in(int mx, int my, int x, int y, int w, int h);
void ui_button(zwin *, int x, int y, int w, int h, const char *, int state);
/* una barra de botones desde x = 6: cada uno mide an, y mas si su texto no cabe en el idioma puesto; paso es el hueco entre dos */
int ui_barra_x(const char *const *B, int i, int an, int hueco); int ui_barra_en(const char *const *B, int n, int an, int hueco, int px); void ui_barra(zwin *, int y, int al, const char *const *B, int n, int an, int hueco, int fuerte);
int ui_input_key(char *buf, int cap, int *cur, zevent *e); int ui_input_menu(zwin *, char *buf, int cap, int *cur, zevent *e);
void ui_input(zwin *, int x, int y, int w, int h, const char *txt, int cur, int focus);
/* clics en casillas: 1 pone el cursor, 2 eligen la palabra, 3 todo; devuelve cuantos clics seguidos van */
int ui_input_click(zwin *, zevent *, const char *buf, int *cur); int ui_clicks(zevent *e); void ui_input_selall(const char *buf, int *cur); int ui_input_hassel(const char *buf, int cur);
int ui_prompt(const char *title, const char *msg, char *buf, int cap);
int ui_confirm(const char *title, const char *msg);
int z_png_decode(const u8 *d, long n, u32 **out, int *w, int *h);
int z_bmp_decode(const u8 *d, long n, u32 **out, int *w, int *h);
int z_img_load(const char *p, u32 **out, int *w, int *h);
/* idioma */
/* fecha y hora (zhora.c): zonas de zonas_tab.h por su numero (dato 0 nombre IANA, 1 ciudad, 2 pais, 3 letras del pais); t, minutos desde 1970 en hora universal */
int z_zona_n(void); int z_zona_num(const char *id); const char *z_zona_dato(int i, int que); void z_zona_nombre(int i, char *o, int cap); int z_zona_min_de(int i, long t, int verano); int z_zona_min(const char *zona, long t); long z_zona_cambio(int i, long t, int *antes, int *desp);
void z_zona(char *out, int cap); void z_zona_pon(int i); int z_zona_wifi(int *seguro); int z_zona_auto(void); int z_verano(void); long z_fecha_seg(const u32 *t); void z_seg_fecha(long s, u32 *t); long z_utc_seg(void);
int z_reloj_utc(int pon); int z_reloj_base(int *supuesta); void z_reloj(void); void z_hora_a_mano(const u32 *t); long z_hora_pon(long seg); int z_hora_red(char *serv, int cap, long *iba);
/* ajustes guardados en /sys/ZUNZUN/AJUSTES.TXT */
int z_cfg_get(const char *key, int def); void z_cfg_gets(const char *key, char *out, int cap); void z_cfg_set(const char *key, int v); void z_cfg_sets(const char *key, const char *v);
int z_rotulo(zwin *w, int x, int y, const char *s, int cuerpo, u32 c, int fam);   /* zrotulo.c: texto suave; fam 0 normal, 1 negrita, 2 fija; w = 0, solo mide */
typedef struct { const char *name, *bin; u32 col; const char *sym; int fam; } zapp; extern const char *const z_fams[]; extern const u32 z_famcol[]; extern const int z_nfams; const char *z_app_for(const char *path); int z_open_path(const char *path); extern const zapp z_apps[]; extern const int z_napps; int z_firefox(void); int z_ff(void); int z_abrir_def(const char *path, char *bin, int cap); int z_abrir_lista(const char *path, const char **bin, int max); int z_abrir_prog(const char *bin, const char *path); int z_abrir_con(const char *path, int sx, int sy); int z_firefox_fin(int nadie); int z_libre(void); void z_diag(void); int z_hidden(const char *bin); void z_set_hidden(const char *bin, int hide); void z_notify(void); void z_flag(zwin *w, int x, int y, int lang);
/* papelera, menus y fechas */
/* apps web instaladas (zwapp.c): bin es "app:ID" y las abre corola */
typedef struct { char id[16], bin[20], nombre[48], sim[8], dir[64]; u32 col; int fam, w, h; } zwapp;

#define Z_WAPPS 200   /* las apps web que se pueden tener instaladas */
int z_wapps(zwapp *v, int max); int z_wapp(const char *id, zwapp *a); void z_wapp_dir(const char *id, char *o); void z_wapp_datos(const char *id, char *o, int crea); int z_wapp_val(const char *txt, const char *clave, char *o, int cap); const u32 *z_wapp_icono(const char *id); int z_wapp_pinta(zwin *w, int x, int y, int s, const char *id); const char *z_wapp_nombre(const char *id); int z_wapp_quita(const char *id, int datos); void z_wapp_borra(const char *carpeta); void z_wapp_olvida(void);
int z_admite_nueva(const char *bin); int z_ventana_nueva(const char *bin, const char *arg); int ui_edit_menu(zwin *w, zevent *e); int z_trash(const char *path); int ui_menu(int sx, int sy, const char **items, int n); void zw_screen(zwin *w, int x, int y, int *sx, int *sy);
void z_fmt_date(const u32 *t, int fmt, char *o, int cap); void z_fmt_time(const u32 *t, int h24, int secs, char *o, int cap); int z_weekday(int y, int m, int d); const char *z_month(int m);
int z_jpeg_decode(const u8 *d, long n, u32 **out, int *w, int *h); int z_gif_decode(const u8 *d, long n, u32 **out, int *w, int *h); int z_png_encode(const u32 *px, int w, int h, u8 **out, long *n);
/* ofimatica */
typedef struct { char *p; long n, cap; } sb_t;
void sb_add(sb_t *, const void *, long); void sb_s(sb_t *, const char *); void sb_f(sb_t *, const char *, ...); void sb_esc(sb_t *, const char *, long);
/* zninos.c: el modo ninos. web: 0 sin Internet, 1 solo la lista, 2 filtro familiar */
#define NINOS_PROG "escaque,snake,mines,blocks,enjambre,paint,calc,escritor,diapos,editor,viewer,player,pdf,files,papelera,browser,polen"
typedef struct { int activo, edad, web, ns, nq; char prog[600], sitio[48][64], sin[80][64]; } znino; typedef struct { const char *dominio, *materia, *nombre, *es, *en, *entrada, *otros, *de; int edad; } zninoweb;
int z_ninos(void); int z_ninos_webs(const zninoweb **w); int z_ninos_lee(znino *a); int z_ninos_guarda(const znino *a); int z_ninos_quitada(const znino *a, const char *dom); int z_ninos_prog(const znino *a, const char *bin); void z_ninos_inicio(sb_t *b); void z_ninos_no(sb_t *b, const char *sitio, const char *inicio);
long z_inflate(const u8 *in, long n, u8 *out, long cap); u32 z_crc32(const u8 *, long); u32 z_crc_add(u32, const u8 *, long);
u8 *zip_get(const u8 *z, long n, const char *name, long *out); int zip_save(const char *path, int cnt, const char **names, const char **data, const long *lens);
char *doc_import(const char *path, long *len);
/* busqueda en documentos para la IA (zrag.c) */
int z_letra(u32 c); void z_llano(const char *s, char *o, int cap);   /* minuscula y sin tilde, para buscar */
typedef struct { char name[64], path[200]; char *txt; long n; int nch; long *co; int *cl; } zrdoc;
char *zr_read(const char *path, long *len, char *err, int ecap, int (*pump)(void *), void *ctx); int zr_chunk(zrdoc *d); int zr_search(zrdoc *D, int nd, const char *q, long budget, sb_t *out, int *docs); void zr_free(zrdoc *d); int z_theme_save(const ztheme *); int z_theme_load(ztheme *); void z_docdir(char *o); const char *z_carpeta(const char *dir, const char *nom); const char *z_ruta(const char *p); int z_ends(const char *s, const char *e);
typedef struct { char *t; long len, cap, cur, sel; long *ln; int nl, lcap, cols, top, changed; void *undo; } te_t;
void te_init(te_t *); void te_set(te_t *, const char *, long); void te_layout(te_t *, int cols); int te_key(te_t *, zevent *, int page); void te_draw(zwin *, te_t *, int x, int y, int h, int sc, u32 fg, u32 selc, u32 curc, int center); void te_click(te_t *, int rx, int ry, int sc, int extend); int te_menu(zwin *, te_t *, zevent *); int te_words(const char *, long); int te_line_of(te_t *, long);
/* discos: formateo e instalacion */
enum { DK_FAT32, DK_FAT16, DK_EXFAT, DK_EXT2 };
typedef void (*dk_cb)(int pct, const char *msg);
int dk_mkfs(const char *dev, u64 base, u64 total, u32 ss, int fs, const char *label, u64 hidden, dk_cb cb);
int dk_format_disk(const char *disk, u64 total, u32 ss, int fs, const char *label, dk_cb cb);
int dk_format_part(const char *disk, const zpart *p, u32 ss, int fs, const char *label, dk_cb cb);
int dk_install(const char *disk, u64 total, u32 ss, dk_cb cb);
int dk_sys_disk(char *out);
int dk_update_system(const char *mnt, const char *dev, const char *k, const char *i, const char *e, const char *boot, dk_cb cb); void dk_root(const char *dev, char *o);
int dk_update_all(const char *mnt, const char *dev, dk_cb cb);   /* el sistema que funciona y el de la otra arquitectura (32/64 bits) */

/* impresion (zprint.c) */
enum { ZPF_SANS, ZPF_SANSB, ZPF_SERIF, ZPF_SERIFB, ZPF_MONO, ZPF_MONOB };
#define ZP_NONE 0xFF000000u
typedef struct zpdoc zpdoc;
typedef struct { double pw, ph; int paper, land, copies, from, to, color, dpi, calidad, ajuste; double mx, my; } zpset;   /* calidad: 1 maxima; ajuste (paginas de PDF): 0 automatico, 1 a la hoja, 2 tamano real; mx, my: margen que la impresora no alcanza */
typedef struct { zpdoc *d; double x0, x1, y, ytop, ybot; int started, num; } zpflow;
typedef struct { char name[64], uri[160], lang[8], model[64]; int paper, color, def, dpi; } zprinter;
typedef struct { char id[16], devid[240]; } zusbprn;
zpdoc *zp_new(const zpset *s); void zp_free(zpdoc *d); void zp_page(zpdoc *d); int zp_npages(zpdoc *d); double zp_pw(zpdoc *d); double zp_ph(zpdoc *d);
void zp_text(zpdoc *d, double x, double y, int font, double size, u32 col, const char *s);
void zp_rect(zpdoc *d, double x, double y, double w, double h, u32 fill, u32 stroke, double lw);
void zp_line(zpdoc *d, double x0, double y0, double x1, double y1, u32 col, double lw);
void zp_image(zpdoc *d, double x, double y, double w, double h, const u32 *px, int iw, int ih);
double zp_textw(int font, double size, const char *s);
void zp_flow_init(zpflow *f, zpdoc *d, double margin); void zp_flow_newpage(zpflow *f); void zp_para(zpflow *f, int font, double size, u32 col, const char *text, int align, double after);
long zp_render(zpdoc *d, const zpset *s, const char *lang, u8 **out); u32 *zp_raster(zpdoc *d, const zpset *s, int pg, int dpi, int *w, int *h); long zp_render_qpdl(zpdoc *d, const zpset *s, u8 **out); int zp_print_text(const char *title, const char *sub, const char *text, int mono); int zp_print_image(const char *title, const u32 *px, int w, int h);
int zp_printers(zprinter *o, int max); int zp_save_printers(const zprinter *o, int n); int zp_send(const zprinter *p, const u8 *data, long len, const char *job); int zp_net_printers(zprinter *o, int max); int zp_send_job(const zprinter *p, const u8 *data, long len, const char *job);
int zp_print(zpdoc *d, const zprinter *p, const zpset *s, const char *job); int zp_ipp_query(const char *uri, char *model, int mcap, char *formats, int fcap, int *color);
int zp_usb_list(zusbprn *o, int max); const char *zp_guess_lang(const char *devid_or_formats);
long zp_render_pdf(zpdoc *d, const zpset *s, u8 **out); long zp_render_ps(zpdoc *d, const zpset *s, u8 **out); long zp_render_pcl(zpdoc *d, const zpset *s, u8 **out); long zp_render_pwg(zpdoc *d, const zpset *s, u8 **out); long zp_render_txt(zpdoc *d, const zpset *s, u8 **out);
struct zpdf; void zp_pdfpage(zpdoc *d, struct zpdf *p, int pg); int zp_print_pdf(const char *title, struct zpdf *p, int pg);   /* zppdf.c */
extern int zp_default_land, zp_default_page, zp_con_ajuste; int zp_dialog(const char *title, void (*build)(zpdoc *d, const zpset *s, void *ctx), void *ctx);
/* HTTP y HTTPS (zhttp.c) */
typedef struct { int status, tls, cert; char ctype[96]; char final[1100]; char err[96]; int icy; char donde[4096]; } zhttp_info;   /* icy: cada cuantos bytes van los metadatos de una radio (icy-metaint); final: en z_http_ex, a donde redirige un 3xx; donde: lo mismo, entero aunque sea muy largo */
int z_http(const char *method, const char *url, const char *body, long bl, const char *ctype, char **out, long *len, zhttp_info *inf);
int z_cookies_count(void); int z_cookies_clear(void); /* cookies del navegador */
/* gestor de cookies: politica 0 todas, 1 solo del sitio visitado, 2 ninguna; regla por sitio 0 ninguna, 1 permitir, 2 bloquear (-1 = consultar) */
int z_cookies_policy(int set); int z_cookies_rule(const char *dom, int set); void z_cookies_site(const char *host); int z_cookies_rejected(void); int z_cookies_list(char *o, int cap); int z_cookies_del(const char *regdom); const char *z_regdom(const char *h, char *o, int cap);
const char *z_sitio(const char *h, char *o, int cap);   /* como z_regdom, pero en los alojamientos donde cada nombre es de una persona (algo.github.io) el sitio es el nombre entero */
long z_http_fecha(const char *s);   /* una fecha de una cabecera, en segundos desde 1970; 0 si no se entiende */
/* peticiones para APIs: cabeceras propias (lineas con \r\n), lectura progresiva (cb) y ventana viva (pump) */
typedef struct { const char *hdrs; int (*cb)(const char *d, long n, void *ctx); int (*pump)(void *ctx); void *ctx; int timeout_ms;
    void (*cab)(int estado, const char *cabeceras, void *ctx);   /* con cab (las apps web): se avisa de las cabeceras, cb recibe la respuesta sea cual sea el estado, y no se añade nada que ya vaya en hdrs */
    int gzip; int (*vale_ip)(u32 ip, void *ctx); } zhttp_opt;   /* gzip: con cab, admite la respuesta comprimida (llega entera al final). vale_ip: con la direccion ya averiguada y antes de conectar; 0 si no se puede ir */
void z_http_raices(void);   /* lee los certificados raiz: antes de pedir cosas desde varios hilos */
int z_http_ex(const char *method, const char *url, const char *body, long bl, const char *ctype, const zhttp_opt *o, char **out, long *len, zhttp_info *inf);
/* descargar un archivo de tamano conocido (zbaja.c). Se rellena la primera linea; sigue() se llama a menudo y para si no devuelve 0 */
typedef struct zbaja { const char *url, *ruta; u64 total; int (*sigue)(struct zbaja *); void *ctx;
    u64 pos, desde, t0; int f, mal, paro, ya; long n; char *b; zhttp_info inf; u64 tope; } zbaja;   /* tope: si no es 0, se guarda en partes de ese tamano, ruta.001, ruta.002... */
int z_baja(zbaja *x); int z_baja_abre(zbaja *x, int nueva); void z_baja_borra(const zbaja *x, u64 i); u64 z_baja_ritmo(const zbaja *x);
extern int z_sin_galletas; extern int z_https_allow_bad; void z_https_allow(const char *host); const char *z_http_err(int e);
/* JSON (zjson.c): sobre el texto, sin copiarlo; v/obj/arr apuntan al inicio de un valor y e al final del texto */
const char *zj_skip(const char *p, const char *e); const char *zj_get(const char *obj, const char *e, const char *key); const char *zj_item(const char *arr, const char *e, int i);
int zj_str(const char *v, const char *e, char *out, int cap); int zj_milli(const char *v, const char *e, long *out); int zj_true(const char *v, const char *e); long zj_escape(const char *s, char *out, long cap);

