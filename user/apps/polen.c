/* Polen: ejecuta programas de Linux empaquetados (.zpk) en ZunzunOS. Ver docs/POLEN.md.
   Uso: polen                                  abre Firefox (o explica como instalarlo)
        polen PAQUETE.zpk                      instala el paquete si no esta en /sys/PROGRAMAS y lo abre
        polen ARCHIVO | URL                    lo abre en Firefox; si ya esta abierto, en una pestana nueva
        polen --imprimir ARCHIVO               lo abre en Firefox con el dialogo de imprimir
        polen --prueba PAQUETE.zpk [orden...]  ejecuta una orden del paquete y escribe el resultado en el registro
   La capa del kernel esta en kernel/polen; el servidor de ventanas, en polen/wl.c. */
#include "z.h"
#include "polen/lx.h"
#define M_ALTGR 8
static void plog(const char *f, ...) { char b[400]; va_list a; va_start(a, f); vsnprintf(b, 400, f, a); va_end(a); z_log(b); }
static char name[64];   /* el programa: abajo */
#include "polen/wl.c"
#include "renueva/cambio.c"
#ifdef LIBRE
#define LO 1
#else
#define LO 0
#endif
static int nino;   /* la sesion de los ninos: Firefox con su propio perfil, sin tocar la version instalada y solo a las webs permitidas (el nucleo no deja salir a las demas) */
static char env[8192]; static int envn; static char name[64] = PROG, cmd[2048]; static int test;
static void setenv_(const char *s) { int l = strlen(s) + 1; if (envn + l < (int)sizeof env) { memcpy(env + envn, s, l); envn += l; } }
static int run(const char *c) {   /* palabras separadas por espacios; "..." las agrupa */
    static char b[16384]; int n = 0; const char *p = c; while (*p && n < 6000) { while (*p == ' ') p++; if (!*p) break; int q = 0; while (*p && (q || *p != ' ')) { if (*p == '"') q = !q; else b[n++] = *p; p++; } b[n++] = 0; } b[n++] = 0; memcpy(b + n, env, envn); n += envn; b[n++] = 0; return pl_spawn(b, n);
}

/* ---------- ventana de espera e instalacion ---------- */
static zwin *sw; static char smsg[300]; static int sperc = -1; static u64 st0;
static void s_draw(void) {
    if (!sw) return; g_clear(sw, UI_BG); g_icono(sw, 24, 26, 56, PROC, PCOL); g_text2(sw, 98, 28, name, UI_TEXT, 2); g_text(sw, 98, 62, smsg, UI_MUTED);
    int W = sw->w - 48; g_round(sw, 24, 104, W, 8, 4, UI_LINE); if (sperc >= 0) g_round(sw, 24, 104, MAX(8, W * sperc / 100), 8, 4, UI_ACC); else { int p = (int)((z_ms() - st0) / 6 % (W - 90)); g_round(sw, 24 + p, 104, 90, 8, 4, UI_ACC); } zw_present(sw);
}
static void s_open(const char *m) { strncpy0(smsg, m, 300); if (!sw) { zsys s; z_sysinfo(&s); st0 = z_ms(); sw = zw_new(name, (s.scr_w - 460) / 2, (s.scr_h - 132) / 2, 460, 132, WF_DECOR); } s_draw(); }
static int s_closed; static void s_ev(zevent *e) { if (e->type == EV_THEME) z_theme_get(&TH); if (sw && e->win == (u32)sw->id && e->type == EV_CLOSE) s_closed = 1; }
static void s_close(void) { if (sw) zw_close(sw); sw = 0; }
static void box(const char *msg) { if (test) { plog("polen: %s", msg); return; } s_close(); zsys s; z_sysinfo(&s); zwin *w = zw_new(name, (s.scr_w - 520) / 2, (s.scr_h - 200) / 2, 520, 200, WF_DECOR); zevent e; if (!w) return;
    for (;;) { g_clear(w, UI_BG); g_parrafo(w, 20, 20, 480, msg, UI_TEXT); ui_button(w, 400, 154, 100, 30, "Aceptar", 2); zw_present(w); if (!z_event(&e, -1) || e.win != (u32)w->id) continue; if (e.type == EV_CLOSE || (e.type == EV_KEY && (e.ch == 27 || e.ch == '\n')) || (e.type == EV_DOWN && ui_in(e.x, e.y, 400, 154, 100, 30))) break; } zw_close(w); }
static const char *base(const char *p) { const char *b = strrchr(p, '/'); return b ? b + 1 : p; }
static void titulo(const char *p, char *o) { int k = 0; for (p = base(p); *p && *p != '.' && k < 60; p++, k++) o[k] = k && *p >= 'A' && *p <= 'Z' ? *p | 32 : *p; o[k] = 0; }   /* FIREFOX.ZPK -> Firefox */
static int is_zpk(const char *p) { char m[4]; int f = z_open(p, O_READ); if (f < 0) return 0; long r = z_read(f, m, 4); z_close(f); return r == 4 && !memcmp(m, "ZPK1", 4); }
static int install(const char *src, char *dst) {   /* copia el paquete a /sys/PROGRAMAS; 0 si queda instalado */
    zdirent d; char m[400], t[240]; if (z_stat(src, &d)) return -2; snprintf(dst, 200, "/sys/PROGRAMAS/%s", LO ? PAQ ".ZPK" : base(src)); snprintf(t, 240, "%s.parte", dst); zdirent o; u64 old = z_stat(dst, &o) ? 0 : o.size;
    zmount mn[24]; int k = z_mounts(mn, 24); for (int i = 0; i < k; i++) if (!strcmp(mn[i].name, "sys") || !strcmp(mn[i].name, "/sys")) if (mn[i].free_b < d.size + (8 << 20)) { snprintf(m, 400, _("No hay sitio: el programa ocupa %lu MB y en el disco del sistema quedan %lu MB libres."), d.size >> 20, mn[i].free_b >> 20); box(m); return -28; }
    z_mkdir("/sys/PROGRAMAS"); int f = z_open(src, O_READ), g = z_open(t, O_WRITE | O_CREATE | O_TRUNC), e = 0; if (f < 0 || g < 0) { if (f >= 0) z_close(f); if (g >= 0) z_close(g); return -5; } char *b = malloc(1 << 20); u64 n = 0; long r; s_closed = 0; s_open(_("Instalando...")); u64 ti = 0;
    while ((r = z_read(f, b, 1 << 20)) > 0) { if (z_write(g, b, r) != r) { e = -28; break; } n += r; if (z_ms() - ti > 120) { ti = z_ms(); sperc = d.size ? (int)(n * 100 / d.size) : 0; s_draw(); zevent ev; while (z_event(&ev, 0)) s_ev(&ev); if (s_closed) { e = -125; break; } } } if (r < 0) e = r; free(b); z_close(f); z_close(g); if (!e && n != d.size) e = -5;
    if (e) { z_unlink(t); sperc = -1; if (e != -125) box(_("No se pudo copiar el programa al disco del sistema.")); else s_close(); return e; } if (!strcasecmp(dst, ZPK)) { z_unlink(NUE); if (old) { ff_aparta(); z_cfg_set(AJU "_nuevo", 1); } } z_unlink(dst); e = z_rename(t, dst); z_sync(); sperc = -1; plog("polen: instalado %s (%lu MB)", dst, n >> 20); z_notify(); return e;
}
static int find(char *o) { static const char *N = PAQ ".ZPK"; zdirent d; strcpy(o, ZPK); if (!z_stat(o, &d)) return 1; if (nino) return 0; zmount m[24]; int k = z_mounts(m, 24); for (int i = 0; i < k; i++) { const char *r = m[i].name[0] == '/' ? m[i].name + 1 : m[i].name; if (!strcmp(r, "rd")) continue; snprintf(o, 200, "/%s/%s", r, N); if (!z_stat(o, &d)) return 2; snprintf(o, 200, "/%s/PROGRAMAS/%s", r, N); if (!z_stat(o, &d)) return 2; } return 0; }
#ifdef LIBRE
static int missing(char *o) { z_spawn("/rd/bin/librea", ""); return 0; }   /* el instalador: user/apps/librea.c */
#else
static int missing(char *o) {   /* no hay paquete: explicar y dejar elegirlo. 1 si se eligio uno */
    zsys s; z_sysinfo(&s); zwin *w = zw_new(name, (s.scr_w - 560) / 2, (s.scr_h - 270) / 2, 560, 270, WF_DECOR); zevent e; int r = -1; if (!w) return 0;
    while (r < 0) { g_clear(w, UI_BG); g_round(w, 24, 24, 56, 56, 14, 0xEA580C); g_text2(w, 36, 36, "Ff", 0xFFFFFF, 2); g_text2(w, 98, 34, _("Firefox no está instalado"), UI_TEXT, 2);
        g_parrafo(w, 24, 100, 512, _("Firefox se instala aparte porque no es parte de Ru Flux. Copia el archivo FIREFOX.ZPK en una memoria USB o en cualquier disco y conéctalo a este equipo, o elige aquí el archivo si ya lo tienes."), UI_TEXT);
        ui_button(w, 24, 222, 100, 32, "Cancelar", 0); ui_button(w, 356, 222, 180, 32, "Elegir archivo...", 2); zw_present(w); if (!z_event(&e, -1)) continue; if (e.win != (u32)w->id) continue; if (e.type == EV_CLOSE || (e.type == EV_KEY && e.ch == 27)) r = 0; else if (e.type == EV_DOWN) { if (ui_in(e.x, e.y, 24, 222, 100, 32)) r = 0; else if (ui_in(e.x, e.y, 356, 222, 180, 32) && z_pick_file(tr("Elegir programa"), "zpk", o, 200)) r = 1; } }
    zw_close(w); return r; }
#endif

/* lo que se pierde o no de sus datos, al cambiar de version */
#ifdef LIBRE
#define SIGUEN "LibreOffice no llegó a abrirse bien la última vez. ¿Volver a la versión anterior? Tus documentos y ajustes se quedan como están."
#define REINSTALA "Tus documentos siguen guardados. Si no se arregla al reiniciar, desinstálalo en Configuración y vuelve a instalarlo."
#define NINGUNA "No se ha abierto ni esta versión de LibreOffice ni la anterior, así que no parece culpa de la actualización. Se ha dejado todo como estaba. Reinicia el equipo y, si sigue igual, desinstálalo en Configuración y vuelve a instalarlo."
#else
#define SIGUEN "Firefox no llegó a abrirse bien la última vez. ¿Volver a la versión anterior? Tus marcadores y contraseñas se quedan como están."
#define REINSTALA "Tus datos siguen guardados. Si no se arregla al reiniciar, instálalo otra vez abriendo un archivo FIREFOX.ZPK."
#define NINGUNA "No se ha abierto ni esta versión de Firefox ni la anterior, así que no parece culpa de la actualización. Se ha dejado todo como estaba y tus datos siguen guardados. Reinicia el equipo y, si sigue igual, instálalo otra vez abriendo un archivo FIREFOX.ZPK."
#endif
#include "polen/perfil.c"

/* ---------- la version nueva que ha preparado Actualizar Firefox (user/apps/renueva.c) ---------- */
/* antes de estrenarla se guarda una copia de los datos del usuario, por si la nueva los cambia de forma y se quiere volver */
static void copia_datos(void) {
    static const char *const X[] = {"DAT", "DIA"}; char a[80], b[80]; u64 t = 0; zdirent d; for (int i = 0; i < 2; i++) { snprintf(a, 80, "/sys/ZUNZUN/POLEN/" PAQ ".%s", X[i]); if (!z_stat(a, &d)) t += d.size; }
    zmount mn[24]; int k = z_mounts(mn, 24); for (int i = 0; i < k; i++) if ((!strcmp(mn[i].name, "sys") || !strcmp(mn[i].name, "/sys")) && mn[i].free_b < t + (64 << 20)) { plog("polen: sin sitio para copiar los datos antes de cambiar de version"); return; }
    z_mkdir("/sys/ZUNZUN/POLEN/ANTES"); for (int i = 0; i < 2; i++) { snprintf(a, 80, "/sys/ZUNZUN/POLEN/" PAQ ".%s", X[i]); snprintf(b, 80, "/sys/ZUNZUN/POLEN/ANTES/" PAQ ".%s", X[i]); z_unlink(b); int f = z_open(a, O_READ), g = f < 0 ? -1 : z_open(b, O_WRITE | O_CREATE | O_TRUNC), mal = 0; char *m = malloc(1 << 20); long r; while (g >= 0 && m && (r = z_read(f, m, 1 << 20)) > 0) if (z_write(g, m, r) != r) { mal = 1; break; } free(m); if (f >= 0) z_close(f); if (g >= 0) z_close(g); if (mal) z_unlink(b); } }
static void cambia(void) {
    if (ff_recupera()) { plog("polen: cambio de version a medias, acabado"); return; } if (!hay(NUE)) return; int z = hay(ZPK);
    s_open(_("Poniendo la versión nueva...")); copia_datos(); if (z && ff_aparta()) { plog("polen: no se pudo guardar la version de antes"); return; }
    int e = z_rename(NUE, ZPK); if (e) z_rename(ANT, ZPK); else z_cfg_set(AJU "_nuevo", 1); z_sync(); plog("polen: version nueva puesta: %d", e); }
/* ---------- si no se abre: a la ultima que funcionaba ---------- */
static int suyo;                 /* se esta abriendo el Firefox instalado, y no otro paquete ni la sesion de los ninos */
static int ninguna;              /* no se ha abierto ni esta version ni la de antes */
static char version[32] = "?";   /* la del paquete que se esta abriendo */
static void lee_version(void) { char b[200]; int f = l_open("/usr/share/licenses/PAQUETES.TXT", 0, 0); if (f < 0) return; long n = l_read(f, b, 199); l_close(f); if (n <= 0) return; b[n] = 0; char *p = strchr(b, ' '), *e = p ? strchr(p + 1, ' ') : 0; if (!e) return; *e = 0; strncpy0(version, p + 1, 32); }
static int abre_antes(const char *ped) {   /* con el mismo encargo */
    int e = ff_vuelve(); plog("polen: vuelta a la version de antes: %d", e); if (e) return 0; char a[440]; snprintf(a, 440, "--vuelta %s%s", ped[0] == 'I' ? "--imprimir " : "", ped[0] == 'A' || ped[0] == 'I' ? ped + 2 : ""); z_spawn("/rd/bin/" PROC, a); return 1; }
/* El equipo se apago a medio abrir, o el usuario se canso de esperar: no se sabe si es culpa del paquete, y se pregunta. 1 si se ha vuelto */
static int no_va(const char *ped) {
    if (!ff_hay_antes() || !ui_confirm(PROG, _(SIGUEN))) { if (ff_est()) z_cfg_set(AJU "_nuevo", 1); return 0; }   /* sigue sin saberse si va */
    return abre_antes(ped); }
/* Firefox ha terminado sin abrir su ventana, o el paquete no se puede leer. Sin preguntar, se abre la ultima version que si se abria; la que
   ha fallado no se borra hasta ver que la otra va. Si tampoco va, se deja todo como estaba y se dice. 1 si se ha vuelto */
static int otra_vez(const char *ped) {
    if (!suyo) return 0; pl_olvida(); s_close(); int n = ff_est(); plog("polen: Firefox %s no se ha abierto (%d)", version, n);
    if (!hay(ANT)) { if (n) z_cfg_set(AJU "_nuevo", 0); return 0; }
    if (n == 3) { ninguna = 1; n = ff_vuelve(); z_cfg_set(AJU "_nuevo", 0); z_cfg_sets(AJU "_fallo", ""); plog("polen: tampoco la de antes; todo como estaba: %d", n); return 0; }
    z_cfg_sets(AJU "_fallo", version); return abre_antes(ped); }
static void buena(void *x) { ff_buena(); }   /* aparte: borrar un paquete tarda, y Firefox ya esta en marcha */
/* Cada 10 minutos, en el registro: cuanto ocupa y lo que mas ha tardado el equipo en contestar a quien solo pide dormir medio segundo.
   Tiene que salir igual al cabo de horas que al principio; si un dia no es asi, los diagnosticos dicen desde cuando */
static void vigia(void *x) {
    u64 ini = z_ms(), peor = 0, lentos = 0; for (int n = 1;; n++) {
        u64 t = z_ms(); z_sleep(500); t = z_ms() - t; t = t > 500 ? t - 500 : 0; if (t > peor) peor = t; if (t > 200) lentos++; if (n % 1200 && n != 120) continue;
        u64 o[4] = {0}; zsys s; pl_info(o); z_sysinfo(&s); plog("polen: a los %lu min: %lu procesos, %lu hilos, %lu MB; libres %lu MB; peor espera %lu ms, %lu de mas de 200 ms", (z_ms() - ini) / 60000, o[0], o[1], o[2] >> 10, s.mem_free >> 20, peor, lentos); peor = lentos = 0; } }
/* /etc/polen.txt del paquete: nombre=, orden=, env= (varias), datos= (carpetas de la casa que se conservan), cada= (segundos entre guardados), campo= (ver sin_campo_vacio) */
static long campo = 0x48F9029;   /* ver sin_campo_vacio */
static char otra[32]; static int otra_n;   /* otra=: codigos con los que el programa pide que se le vuelva a abrir */
static void conf(void) {
    int f = l_open("/etc/polen.txt", 0, 0); if (f < 0) return; static char b[8192]; long n = l_read(f, b, 8191); l_close(f); if (n <= 0) return; b[n] = 0;
    for (char *p = b; *p;) { char *e = strchr(p, '\n'); if (e) *e = 0; if (!strncmp(p, "nombre=", 7)) strncpy0(name, p + 7, 64); else if (!strncmp(p, "orden=", 6)) strncpy0(cmd, p + 6, sizeof cmd); else if (!strncmp(p, "datos=", 6)) strncpy0(datos, p + 6, sizeof datos); else if (!strncmp(p, "campo=", 6)) campo = atoi(p + 6); else if (!strncmp(p, "cada=", 5)) d_cada = MAX(1, atoi(p + 5)) * 1000ul; else if (!strncmp(p, "env=", 4)) setenv_(p + 4); else if (!strncmp(p, "otra=", 5)) strncpy0(otra, p + 5, sizeof otra); if (!e) break; p = e + 1; }
}
/* LibreOffice acaba con 81 o 79 cuando quiere que se le abra otra vez: tras preparar sus datos el primer dia, o al poner una extension */
static int otra_vez_si(int x) { char b[40], c[16]; if (x & 127 || !otra[0] || otra_n >= 5) return 0; snprintf(b, 40, ",%s,", otra); snprintf(c, 16, ",%d,", x >> 8 & 255); if (!strstr(b, c)) return 0; otra_n++; return 1; }
static void casa(void) { char d[440]; strncpy0(d, datos, 400); for (char *p = d; *p;) { char *e = strchr(p, ' '); if (e) *e = 0; char q[460]; snprintf(q, 460, "/home/zunzun/%s", p); for (char *k = q + 13; (k = strchr(k, '/')); k++) { *k = 0; L2(83, q, 0700); *k = '/'; } L2(83, q, 0700); if (!e) break; p = e + 1; } }   /* crea las carpetas de datos */
/* carpetas del usuario (documentos, descargas, escritorio) para los dialogos de abrir y guardar. Va despues de recuperar el perfil */
static void carpetas(void) {
    char d[200], b[1200]; z_docdir(d); char dl[220]; snprintf(dl, 220, "%s/Descargas", d); z_mkdir(dl); int live = strncmp(d, "/sys", 4) != 0; L2(83, "/home/zunzun/.config", 0700); int g = l_open("/home/zunzun/.config/user-dirs.dirs", 0x241, 0600);
    if (g >= 0) { int n = snprintf(b, sizeof b, "XDG_DESKTOP_DIR=\"/zunzun%s/ESCRITORIO\"\nXDG_DOWNLOAD_DIR=\"/zunzun%s\"\nXDG_DOCUMENTS_DIR=\"/zunzun%s\"\nXDG_PICTURES_DIR=\"/zunzun%s\"\nXDG_MUSIC_DIR=\"/zunzun%s\"\nXDG_VIDEOS_DIR=\"/zunzun%s\"\n", live ? "/rd/tmp" : "/sys", dl, d, d, d, d); l_write(g, b, n); l_close(g); }
    L2(83, "/home/zunzun/.config/gtk-3.0", 0700); g = l_open("/home/zunzun/.config/gtk-3.0/bookmarks", 0x241, 0600); if (g >= 0) { int n = snprintf(b, sizeof b, "file:///zunzun %s\n", _("Unidades")); l_write(g, b, n); l_close(g); }
    /* los signos que no tienen las letras del paquete (los de los botones de muchas apps web), con los de Ru Flux */
    long m; char *t = z_readfile("/rd/res/letra-signos.ttf", &m); if (!t) return; L2(83, "/home/zunzun/.local", 0700); L2(83, "/home/zunzun/.local/share", 0700); L2(83, "/home/zunzun/.local/share/fonts", 0700);
    g = l_open("/home/zunzun/.local/share/fonts/signos.ttf", 0x241, 0644); if (g >= 0) { for (long k = 0; k < m;) { long r = l_write(g, t + k, MIN(m - k, 65536)); if (r <= 0) break; k += r; } l_close(g); } free(t);
}
/* La zona y la hora universal, que es la que usan los programas de Linux (user/lib/zhora.c). Sin horario de verano, la zona va como una cuenta fija */
static void zona(void) {
    char z[48], c[80]; z_zona(z, 48); int i = z_zona_num(z); if (i < 0) return; int m = z_zona_min_de(i, z_utc_seg() / 60, z_verano()), a = m < 0 ? -m : m;
    if (z_verano()) snprintf(c, 80, "TZ=%s", z); else snprintf(c, 80, "TZ=<%c%02d%02d>%c%d:%02d", m < 0 ? '-' : '+', a / 60, a % 60, m < 0 ? '+' : '-', a / 60, a % 60); setenv_(c);
    u32 t[6]; z_time(t); pl_offset(z_utc_seg() - z_fecha_seg(t)); plog("polen: zona %s, %d s", c + 3, -m * 60);
}
/* ---------- abrir archivos en el programa ---------- */
static int url_de(const char *p, char *o, int cap) {   /* ruta de ZunzunOS o direccion -> direccion para Firefox; 0 si no se puede */
    static const char H[] = "0123456789ABCDEF"; int web = !strncmp(p, "http://", 7) || !strncmp(p, "https://", 8) || !strncmp(p, "file:///zunzun/", 15), k = 0; char t[400];
    if (!web) { zdirent d; if (p[0] != '/' || z_stat(p, &d)) return 0; if (!strncasecmp(p, "/rd/", 4) && strncasecmp(p, "/rd/tmp/", 8)) {   /* del sistema: Firefox no ve esa carpeta, se le da una copia */
            long n; char *b = z_readfile(p, &n); if (!b) return 0; z_mkdir("/rd/tmp/polen"); snprintf(t, 400, "/rd/tmp/polen/%s", base(p)); int e = z_writefile(t, b, n); free(b); if (e) return 0; p = t; }
        k = snprintf(o, cap, "file:///zunzun"); }
    for (; *p; p++) { u8 c = *p; if (k > cap - 5) return 0; if ((c | 32) - 'a' < 26u || c - '0' < 10u || strchr("-._~/", c) || (web && c > 32 && c < 127 && c != '"')) o[k++] = c; else { o[k++] = '%'; o[k++] = H[c >> 4]; o[k++] = H[c & 15]; } }
    o[k] = 0; return 1; }
static void permite(const char *p) {   /* que Firefox pueda leer la carpeta del archivo (la web app puede llevar al lado sus imagenes y guiones) */
    if (strncasecmp(p, "/sys/", 5)) return; char d[400]; strncpy0(d, p, 400); char *s = strrchr(d, '/'); if (s && s - d > 4) *s = 0; pl_permite(d, LO); }
/* al registro, de las webs solo va el sitio: la direccion entera puede llevar un telefono (WhatsApp desde Contactos) o una clave */
static const char *tapa(const char *s) { static char o[400]; int k = 0; const char *h = strstr(s, "://"); if (!h || (h - s >= 4 && !strncmp(h - 4, "file", 4))) return s; h += 3; while (*h && !strchr("/?#\" ", *h)) h++;
    for (const char *p = s; p < h && k < 300; p++) o[k++] = *p; if (*h && *h != '"' && *h != ' ' && h[1] && h[1] != '"') { strcpy(o + k, "/..."); k += 4; } while (*h && *h != '"' && *h != ' ') h++; snprintf(o + k, sizeof o - k, "%s", h); return o; }
#define PEDIDO "/rd/tmp/." PROC "-abrir"
/* Un programa que ya esta abierto mira si hay pedidos: cada uno es "A ruta", "I ruta" (imprimir), "V" o "V ruta" (ventana nueva) */
static char cola[16][1300]; static int ncola;
static void c_lee(const char *ruta, void (*fn)(char *)) { zdirent d; if (z_stat(ruta, &d)) return; long n; char *t = z_readfile(ruta, &n); z_unlink(ruta); for (char *p = t; p && *p;) { char *e = strchr(p, '\n'); if (e) *e = 0; fn(p); if (!e) break; p = e + 1; } free(t); }
#ifdef LIBRE
#include "polen/libre.c"
#else
static int xlisto;
static void pide(char *l) {
    char u[1200], m[300]; if (!strcmp(l, "V")) { if (ncola < 16) strcpy(cola[ncola++], "ventana\n"); plog("polen: ventana nueva"); return; } if (l[0] && l[1] == ' ') { permite(l + 2); if (!url_de(l + 2, u, sizeof u)) { plog("polen: no se puede abrir %s", tapa(l + 2)); return; } if (ncola < 16) snprintf(cola[ncola++], 1300, "%s %s\n", l[0] == 'I' ? "imprimir" : l[0] == 'V' ? "ventana" : "abrir", u); snprintf(m, 300, "polen: abrir %s", tapa(l + 2)); plog("%s", m); } }
static void c_vacia(void) { if (!xlisto) return; for (int i = 0; i < ncola; i++) if (!x_manda(cola[i])) { plog("polen: se perdio la conexion con el programa"); xlisto = 0; break; } if (xlisto) ncola = 0; }
static void c_mira(void) { c_lee(PEDIDO, pide); if (ncola) c_vacia(); }
/* donde estamos: mientras alguna pagina lo pregunte, se escucha el GPS y se le manda a Firefox cada posicion ("lugar" y siete enteros).
   Firefox ya ha preguntado al usuario si esa pagina puede saberlo */
static int lg_on, lg_hay; static u64 lg_t;
static long en_miles(double v, double k) { return v != v ? -999999999999L : (long)(v * k + (v < 0 ? -0.5 : 0.5)); }
static void c_lugar(void) {
    if (!lg_on || !xlisto) return; u64 t = z_ms(); if (t - lg_t < 40) return; lg_t = t; zlugar g; int r = lugar_paso(t, &g); char m[220];
    if (r == 1) { if (lg_hay != 1) plog("polen: el GPS da la posicion a Firefox"); lg_hay = 1; snprintf(m, 220, "lugar %ld %ld %ld %ld %ld %ld %ld\n", en_miles(g.lat, 1e7), en_miles(g.lon, 1e7), en_miles(g.altura, 100), en_miles(g.error, 100), en_miles(g.error_altura, 100), en_miles(g.rumbo, 100), en_miles(g.velocidad, 100)); x_manda(m); }
    else if (r < 0 && lg_hay >= 0) { lg_hay = -1; x_manda("lugar no\n"); plog("polen: Firefox pregunta la posicion y no hay GPS"); } else if (!r && lg_hay < 0) lg_hay = 0; }
/* sin preguntar nada a nadie por la red: si hace mas de un mes que no se busca una version nueva, se recuerda, una vez por semana */
static int vuelta;   /* se abre porque la otra version no se ha abierto */
static void c_revisar(void) { if (nino) return; if (vuelta) { x_manda("vuelta\n"); plog("polen: se dice que se ha vuelto a la version de antes"); return; } int h = hoy(), m = z_cfg_get(AJU "_mirado", 0); if (!m || m > h) { z_cfg_set(AJU "_mirado", h); return; } if (h - m < 35 || h - z_cfg_get(AJU "_avisado", 0) < 7) return; z_cfg_set(AJU "_avisado", h); x_manda("revisar\n"); plog("polen: toca buscar una version nueva"); }
static void c_orden(char *l) {   /* lo que dice el programa */
    if (!strcmp(l, "listo")) { xlisto = 1; plog("polen: enlace listo"); c_revisar(); } else if (!strcmp(l, "actualizar")) { z_spawn("/rd/bin/renueva", ""); plog("polen: actualizar"); } else if (!strcmp(l, "lugar si")) { if (!lg_on) { lg_on = 1; lg_hay = 0; plog("polen: Firefox pregunta la posicion"); } } else if (!strcmp(l, "lugar no")) { if (lg_on) lugar_deja(); lg_on = 0; } else if (!strncmp(l, "log ", 4)) plog("polen: js: %s", l + 4);
    else if (!strncmp(l, "imprimir ", 9)) { char a[400]; if (strncmp(l + 9, "/zunzun/rd/tmp/polen/", 21) || strstr(l, "..")) return; snprintf(a, 400, "--firefox %s", l + 16); z_spawn("/rd/bin/pdf", a); plog("polen: imprimir %s", l + 16); } }
/* /usr/lib/firefox-esr: el guion de enlace se pone en el arbol en memoria del paquete, asi vale para cualquier FIREFOX.ZPK */
extern const char ffjs[], ffjs_end[]; __asm__(".section .rodata\n.globl ffjs, ffjs_end\nffjs: .incbin \"user/apps/polen/firefox.js\"\nffjs_end: .byte 0\n.text\n");
extern const char udevso[], udevso_end[]; __asm__(".section .rodata\n.globl udevso, udevso_end\n.balign 16\nudevso: .incbin \"build/rs/u/libudev.so.1\"\nudevso_end: .byte 0\n.text\n");
extern const char alsaso[], alsaso_end[]; __asm__(".section .rodata\n.globl alsaso, alsaso_end\n.balign 16\nalsaso: .incbin \"build/rs/u/alsa.so\"\nalsaso_end: .byte 0\n.text\n");
extern const char alsacf[], alsacf_end[]; __asm__(".section .rodata\n.globl alsacf, alsacf_end\nalsacf: .incbin \"tools/polen/asound.conf\"\nalsacf_end: .byte 0\n.text\n");
static void pon(const char *ruta, const char *t, int n) { int g = l_open(ruta, 0x241, 0644); if (g < 0) { plog("polen: %s: %d", ruta, g); return; } l_write(g, t, n); l_close(g); }
/* Firefox, al contar los canales de ALSA (cubeb_alsa.c, alsa_get_max_channel_count), no rellena un campo de las preferencias y despues mira
   en el si se quiere grabar lo que suena: segun lo que hubiera en la memoria se niega, y ese dia las paginas no ven ningun microfono ni
   altavoz. Con ALSA eso nunca se pide, asi que en la copia en memoria (el paquete no se toca) la pregunta queda siempre en que no: test $1 -> test $0.
   Solo si en ese sitio esta exactamente ese codigo. Donde esta en cada version lo busca Actualizar Firefox al hacer el paquete (campo=, en
   etc/polen.txt); si no lo dice, es la 153.9.0 */
static void sin_campo_vacio(void) {
    static const unsigned char ES[] = {0x48, 0xC7, 0x06, 0, 0, 0, 0, 0x41, 0xF6, 0x40, 0x10, 1, 0x0F, 0x85}; unsigned char v[sizeof ES]; int f = l_open("/usr/lib/firefox-esr/libxul.so", 2, 0); if (f < 0) return;
    if (lsc(17, f, (long)v, sizeof v, campo, 0, 0) == sizeof v) { if (!memcmp(v, ES, sizeof v)) { v[11] = 0; lsc(18, f, (long)(v + 11), 1, campo + 11, 0, 0); } else if (v[11] || memcmp(v, ES, 11)) plog("polen: otra version de Firefox: sin el arreglo de ALSA"); } l_close(f);
}
#include "polen/ninos.c"
/* la version que se va a abrir, y su idioma aleman si lo ha traido renueva. Sin el, Firefox sale en ingles y lo ofrece (firefox.js) */
static void aleman(void) {
    char t[2048], r[80], *v, *f; int g = l_open("/usr/lib/firefox-esr/application.ini", 0, 0), n = g < 0 ? 0 : (int)l_read(g, t, sizeof t - 1); if (g >= 0) l_close(g); if (n <= 0) return; t[n] = 0;
    v = strstr(t, "\nVersion="); if (!v) return; v += 9; for (f = v; *f == '.' || (*f >= '0' && *f <= '9'); f++) {} *f = 0; if (strlen(v) > 20) return; snprintf(r, 80, DE_XPI, v); long m; char *b = z_readfile(r, &m); plog("polen: aleman para la %s: %s", v, b ? "puesto" : "no esta"); if (!b) return;
    pon("/usr/lib/firefox-esr/browser/extensions/langpack-de@firefox.mozilla.org.xpi", b, (int)m); free(b); }
static void enlace(void) {
    static const char P[] = "// Ru Flux\npref(\"general.config.filename\", \"zunzun.cfg\");\npref(\"general.config.obscure_value\", 0);\npref(\"general.config.sandbox_enabled\", false);\n"
        /* puertos serie para las paginas (GPS): Firefox pregunta siempre, y deja elegir el puerto. La posicion sale del GPS: ver firefox.js */
        "pref(\"dom.webserial.enabled\", true);\npref(\"dom.webserial.gated\", false);\npref(\"geo.provider.use_geoclue\", false);\n"; zdirent d; (void)d; int f = l_open("/usr/lib/firefox-esr/defaults/pref", 0x10000, 0); if (f < 0) return; l_close(f);
    zprinter pr[12]; int np = zp_printers(pr, 12), carta = TH.lang == L_EN; for (int i = np - 1; i >= 0; i--) if (!i || pr[i].def) { carta = pr[i].paper == 1; if (pr[i].def) break; }
    sb_t b = {0}; for (const char *p = ffjs; p < ffjs_end; p++) { if (!strncmp(p, "@LENGUA@", 8)) { sb_f(&b, "%d", TH.lang); p += 7; } else if (!strncmp(p, "@PAPEL@", 7)) { sb_s(&b, carta ? "na_letter" : "iso_a4"); p += 6; } else if (!strncmp(p, "@NINOS@", 7)) { if (nino) ninos_js(&b); else sb_s(&b, "null"); p += 6; } else sb_add(&b, p, 1); }
    if (nino) ninos_pon_(); if (TH.lang == L_DE) aleman(); sin_campo_vacio(); pon("/usr/lib/libudev.so.1", udevso, udevso_end - udevso); pon("/usr/lib/alsa-lib/libasound_module_pcm_zunzun.so", alsaso, alsaso_end - alsaso); pon("/etc/asound.conf", alsacf, alsacf_end - alsacf); 
    /* la cache de las paginas va en memoria: 1/32 de la que tiene el equipo, hasta 512 MB. Y si falta memoria, Firefox suelta pestanas que no se miran (al volver a ellas se recargan) */
    zsys m; z_sysinfo(&m); static char pr2[sizeof P + 300]; int np2 = snprintf(pr2, sizeof pr2, "%spref(\"browser.cache.disk.smart_size.enabled\", false);\npref(\"browser.cache.disk.capacity\", %lu);\npref(\"browser.tabs.unloadOnLowMemory\", true);\n", P, MIN(MAX(m.mem_total / 32, 32ul << 20), 512ul << 20) >> 10); pon("/usr/lib/firefox-esr/defaults/pref/zunzun-enlace.js", pr2, np2); pon("/usr/lib/firefox-esr/zunzun.cfg", b.p, b.n); free(b.p); xin = c_orden; if (x_abre("/run/user/1000/zunzun")) plog("polen: sin canal de enlace"); }
#endif
static int other(const char *ped) {   /* ya hay otro Polen abierto: darle el pedido y traer sus ventanas */
    zproc p[64]; int n = z_procs(p, 64), me = 0, o = 0; for (int i = 0; i < n; i++) if (!strcmp(p[i].name, PROC) && p[i].pid > me) me = p[i].pid; for (int i = 0; i < n; i++) if (!strcmp(p[i].name, PROC) && p[i].pid != me) o = p[i].pid; if (!o) return 0;
    if (ped[0]) { zdirent d; for (int i = 0; i < 60 && !z_stat(PEDIDO, &d); i++) z_sleep(50); z_writefile(PEDIDO ".n", ped, strlen(ped)); z_unlink(PEDIDO); z_rename(PEDIDO ".n", PEDIDO); }
    zwininfo w[64]; n = zw_list(w, 64); /* las de este escritorio pasan delante; si no hay ninguna, se va a la ultima que se uso */
    int aqui = 0, ult = 0; for (int i = 0; i < n; i++) if (w[i].pid == o) { if (w[i].state & WS_OTRO) ult = w[i].id; else aqui = 1; }
    if (ped[0] == 'V') { } else if (aqui) { for (int i = 0; i < n; i++) if (w[i].pid == o && !(w[i].state & WS_OTRO)) zw_op(w[i].id, 1, 0, 0); } else if (ult) zw_op(ult, 1, 0, 0);
    plog("polen: ya estaba abierto (%d)", o); return 1;
}
int main(const char *args) {
    char pkg[200] = "", dst[200], ped[420] = ""; const char *a = args;
    if (!strncmp(a, "--vuelta", 8)) { vuelta = 1; a += 8; while (*a == ' ') a++; for (int i = 0; i < 200; i++) { zproc p[64]; int n = z_procs(p, 64), o = 0; for (int k = 0; k < n; k++) o += !strcmp(p[k].name, PROC); if (o < 2) break; z_sleep(50); } }   /* a que acabe el que ha fallado */
    if (!strncmp(a, "--prueba ", 9)) { test = 1; a += 9; } if (test) { int k = 0; while (*a && *a != ' ' && k < 199) pkg[k++] = *a++; pkg[k] = 0; while (*a == ' ') a++; } else if (!strncmp(a, "--ventana", 9)) { a += 9; while (*a == ' ') a++; snprintf(ped, sizeof ped, a[0] ? "V %s" : "V", a); }
    else if (a[0]) { int im = !strncmp(a, "--imprimir ", 11); if (im) a += 11; if (im || !z_ends(a, ".zpk")) snprintf(ped, sizeof ped, "%c %s", im ? 'I' : 'A', a); else strncpy0(pkg, a, 200); }
    nino = z_ninos(); if (nino && (test || pkg[0])) { box(_("En el modo niños no se pueden instalar programas.")); return 1; }
    if ((z_sess(0, 0, 0) & 7) == 2) { box(_("Los programas de Linux no se pueden abrir en la sesión de invitado.")); return 1; }
    if (LO && nino) { box(_("LibreOffice no se puede abrir en el modo niños.")); return 1; }
    if (!LO && !strncasecmp(base(pkg), "LIBREOFFICE", 11) && !test) { z_spawn("/rd/bin/libre", pkg); return 0; }   /* es el de LibreOffice: lo suyo esta en libre.c */
    if (!test && other(ped)) return 0;
    if (ped[0] == 'V') { if (ped[1]) ped[0] = 'A'; else ped[0] = 0; }   /* no estaba abierto: abrirlo ya es una ventana nueva */
    if (!test && !pkg[0] && !nino) { cambia(); if (ff_est() == 2 && no_va(ped)) return 0; }
    if (!pkg[0]) { int f = find(pkg); if (!f && nino) { box(_("Firefox no está instalado")); return 0; } if (!f && !missing(pkg)) return 0; }
    suyo = !test && !nino && !strcasecmp(pkg, ZPK); if (!test && !is_zpk(pkg)) { if (otra_vez(ped)) return 1; box(ninguna ? _(NINGUNA) : _("Este archivo no es un programa para Ru Flux.")); return 1; }
    zdirent d; if (!test && strncmp(pkg, "/sys/PROGRAMAS/", 15) && !z_stat("/sys", &d)) { char m[300]; z_stat(pkg, &d); titulo(pkg, name); snprintf(m, 300, _("¿Instalar %s en este equipo? Ocupa %lu MB."), name, d.size >> 20); if (!ui_confirm(_("Instalar programa"), m)) return 0; int e = install(pkg, dst); if (e) return 1; strcpy(pkg, dst); }
    zsys s; z_sysinfo(&s); if (!test && s.mem_total < 1900ul << 20) { char m[300]; snprintf(m, 300, _("Este programa necesita al menos 2 GB de memoria y el equipo tiene %lu MB."), s.mem_total >> 20); box(m); return 1; } suyo = !test && !nino && !strcasecmp(pkg, ZPK); int era = suyo ? ff_est() : 0; if (era == 1) z_cfg_set(AJU "_nuevo", 2);
    if (!test) s_open(vuelta ? _("Volviendo a la versión anterior...") : _("Abriendo...")); u64 t0 = z_ms(); int r = pl_enable(pkg); plog("polen: %s: %d", pkg, r); if (r < 0) { if (otra_vez(ped)) return 1; box(ninguna ? _(NINGUNA) : _("No se pudo abrir el paquete del programa. Puede que esté dañado: cópialo de nuevo.")); return 1; }
    setenv_("PATH=/usr/bin:/bin:/usr/sbin:/sbin"); setenv_("HOME=/home/zunzun"); setenv_("USER=zunzun"); setenv_("LOGNAME=zunzun"); setenv_("TERM=dumb"); setenv_("XDG_RUNTIME_DIR=/run/user/1000"); setenv_("WAYLAND_DISPLAY=wayland-0"); setenv_("XDG_SESSION_TYPE=wayland"); setenv_("GDK_BACKEND=wayland"); setenv_("MOZ_ALLOW_DOWNGRADE=1"); setenv_(Z3("LANG=es_ES.UTF-8", "LANG=en_US.UTF-8", "LANG=de_DE.UTF-8")); setenv_(Z3("LANGUAGE=es_ES:es", "LANGUAGE=en_US:en", "LANGUAGE=de_DE:de"));
    conf(); lee_version(); plog("polen: %s %s, estado %d", name, version, era); casa(); zona(); if (test) { if (a[0]) { strncpy0(cmd, a, sizeof cmd); datos[0] = 0; } } else { int e = d_load(); if (e < 0) { if (era == 1) z_cfg_set(AJU "_nuevo", 1); return 1; } if (e) { char m[400]; snprintf(m, 400, _("Los datos guardados de %s estaban dañados y se usa la copia anterior. Los dañados no se han borrado: están en la carpeta ZUNZUN/POLEN del disco, terminados en .MAL."), name); box(m); } } carpetas(); if (wl_start("/run/user/1000/wayland-0")) { if (era == 1) z_cfg_set(AJU "_nuevo", 1); return 1; }
    if (!test) z_diag();   /* por si el equipo se queda parado: lo ultimo que se supo */
    if (!test) { enlace(); if (ped[0] == 'A') { char u[1200]; permite(ped + 2); if (url_de(ped + 2, u, sizeof u) && strlen(cmd) + strlen(u) < sizeof cmd - 4) { strcat(cmd, " \""); strcat(cmd, u); strcat(cmd, "\""); } } else if (ped[0]) pide(ped); }
    int traza = test && !strncmp(cmd, "--traza ", 8); if (traza) { memmove(cmd, cmd + 8, strlen(cmd + 8) + 1); pl_trace(0, 1); }   /* cada llamada, al registro */
    u64 tg = 0; int pid = run(cmd), fin = 0, st = 0; plog("polen: %s: pid %d", tapa(cmd), pid); if (pid < 0) { if (otra_vez(ped)) return 1; box(ninguna ? _(NINGUNA) : _("No se pudo iniciar el programa.")); return 1; } u64 tf = 0, td = 0; int deja = 0;
    snext = z_ms() + d_cada; u64 tm = z_ms(); if (test) pl_trace(2, 0); else z_thread(vigia, 0, 65536); while (!fin) {
        if (test && z_ms() - tm > 15000) { tm = z_ms(); pl_trace(2, 1); pl_trace(1, 0); { static int nv; if (++nv == 5) pl_trace(2, 3); } zsys q; z_sysinfo(&q); plog("polen: %lu zonas, %lu Mpx, %lu Mpx con mezcla, %lu ms", st_n, st_px >> 20, st_bl >> 20, st_ms / q.tsc_khz); st_n = st_px = st_bl = st_ms = 0; wltr = 12; }
        if (!test) { d_auto(); c_mira(); c_lugar(); } wl_step(sw ? 40 : lg_on ? 50 : 250, s_ev); if (sw) { if (everm) { s_close(); plog("polen: primera ventana a los %lu ms", z_ms() - t0); tg = z_ms() + 40000; } else if (z_ms() - td > 40) { td = z_ms(); s_draw(); } if (s_closed) { l_kill(pid, 15); s_closed = 0; deja = 1; } }
        if (tg && z_ms() > tg) { tg = 0; if (suyo && ff_est()) z_thread(buena, 0, 65536); u64 o[4] = {0}; pl_info(o); plog("polen: %lu procesos, %lu hilos, %lu MB", o[0], o[1], o[2] >> 10); z_diag(); }
        if (test && everm == 1) { everm = 2; plog("polen: primera ventana a los %lu ms", z_ms() - t0); }
        for (;;) { int x = 0; long w = l_wait(&x); if (w <= 0) break; if (w == pid && otra_vez_si(x)) { pid = run(cmd); plog("polen: %s pide que se le vuelva a abrir (%d): pid %d", name, x >> 8, pid); if (pid > 0) continue; } if (w == pid) { st = x; tf = z_ms() + 1; plog("polen: fin %d estado %x", pid, st); } } if (tf && (!cls || z_ms() - tf > 3000)) fin = 1;
    }
    if (test) { pl_trace(1, 0); return 0; } if (everm || !st) d_save(); z_diag();   /* si ha fallado antes de abrir una ventana, el usuario no ha hecho nada que guardar */
    int k = st & 127, roto = everm && tg && era && (k == 4 || k == 6 || k == 7 || k == 8 || k == 11);   /* una version sin estrenar que se cae nada mas abrirse */
    if (everm && !roto) { if (suyo) ff_buena(); return 0; }
    if (deja) { if (era == 1) z_cfg_set(AJU "_nuevo", 1); if (suyo && z_ms() - t0 > 60000 && ff_hay_antes()) no_va(ped); return 0; }
    if (otra_vez(ped)) return 1; if (roto) return 0; char m[500]; int n = snprintf(m, 500, _("%s se cerró sin llegar a abrir su ventana (código %d). El detalle está en el registro del sistema."), name, st >> 8 ? st >> 8 : st);
    if (suyo) snprintf(m + n, 500 - n, " %s", _(REINSTALA)); box(ninguna ? _(NINGUNA) : m); return 0;
}
