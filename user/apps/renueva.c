/* Actualizar Firefox. Mozilla solo publica Firefox para los Linux corrientes (glibc), y eso aqui no funciona: el nuestro sale de Alpine
   Linux (musl), y de alli se actualiza. Se leen sus indices, se comprueba que los firma Alpine, se descarga lo que haya cambiado y se hace
   con ello un FIREFOX.ZPK nuevo (rust/paquete). No se toca ni el que hay puesto ni los datos del usuario: el nuevo se deja al lado, como
   FIREFOX.NUE, y es Polen quien los cambia la proxima vez que se abra Firefox (cambia, en user/apps/polen.c). El anterior se guarda como
   FIREFOX.ANT, y desde aqui se puede volver a el.
   De donde se descarga y la clave de Alpine: user/res/alpine.txt */
#include "z.h"
#include "zcert.h"
#include "zcrypto.h"
#include "renueva/paquete.h"
#include "renueva/cambio.c"
#ifdef LIBRE
#define LO 1
#define CAR "/sys/ZUNZUN/INSTALA"
#define SITIOS "/rd/res/libreoffice.txt"
#define TIT (recien || !hay(ZPK) ? "Instalar LibreOffice" : "Actualizar LibreOffice")
#define RL "[prueba] librea "
#define NO_TOCA "Tus documentos y ajustes no se tocan, y la versión de ahora se guarda por si quieres volver a ella. Puedes seguir usando LibreOffice mientras tanto."
#define VOLVER "¿Volver a LibreOffice %s? Tus documentos y ajustes se quedan como están. La versión %s se borra; se puede volver a descargar."
#define ULTIMA "LibreOffice está al día: la %s es la última que hay en Alpine Linux para esta versión de Ru Flux."
#define DANADO "No se puede leer el LibreOffice de este equipo: puede que esté dañado. Desinstálalo en Configuración y vuelve a instalarlo."
#define PREGUNTA "Preguntando a Alpine Linux, de donde se descarga LibreOffice, qué versiones hay..."
#else
#define LO 0
#define CAR "/sys/ZUNZUN/RENUEVA"
#define SITIOS "/rd/res/alpine.txt"
#define TIT "Actualizar Firefox"
#define RL "[prueba] renueva "
#define NO_TOCA "Tus marcadores, contraseñas y ajustes no se tocan, y la versión de ahora se guarda por si quieres volver a ella. Puedes seguir usando Firefox mientras tanto."
#define VOLVER "¿Volver a Firefox %s? Tus marcadores y contraseñas se quedan como están. La versión %s se borra; se puede volver a descargar."
#define ULTIMA "Firefox está al día: la %s es la última de su clase (ESR, la de soporte largo, que recibe los arreglos de seguridad cada mes)."
#define DANADO "No se puede leer el FIREFOX.ZPK de este equipo: puede que esté dañado. Cópialo de nuevo."
#define PREGUNTA "Preguntando a Alpine Linux, de donde sale el Firefox de Ru Flux, qué versiones hay..."
#endif
#define SEMILLA "/rd/res/libreoffice.zpk"   /* de donde se parte si LibreOffice no esta puesta */
#define XPI CAR "/es.xpi"
#define AW 620
#define AH 372

/* ---------- lo que necesita la pieza de Rust ---------- */
int pa_archivo(const char *p, int esc) { return z_open(p, esc ? O_WRITE | O_CREATE | O_TRUNC : O_READ); }
void pa_suelta(int f) { z_close(f); }
long pa_lee(int f, void *b, long n) { return z_read(f, b, n); }
long pa_pone(int f, const void *b, long n) { return z_write(f, b, n); }
long pa_ve(int f, long o, int w) { return z_seek(f, o, w); }

/* ---------- ventana ---------- */
enum { OFRECE, MIRANDO, AL_DIA, HAY, BAJANDO, HACIENDO, PREPARADO, VUELTO, MAL };
static zwin *W; static int est = MIRANDO, paso, parte = -1, quiere_parar, fuera, trabaja, foco = 1; static char msg[600], linea[200], puesta[32], nueva[32], antes[32]; static u64 t_dib, t_ini; static pa_cuentas C; static int recien;   /* se acaba de instalar */
static void rlog(const char *f, ...) { char b[400]; int n = snprintf(b, 400, RL); va_list a; va_start(a, f); vsnprintf(b + n, 400 - n, f, a); va_end(a); z_log(b); }
static u64 mide(const char *p) { zdirent d; return z_stat(p, &d) ? 0 : d.size; }
static int firefox_abierto(void) { zproc p[64]; int n = z_procs(p, 64); for (int i = 0; i < n; i++) if (!strcmp(p[i].name, PROC)) return 1; return 0; }
static const char *mb(u64 b, char *o) { u64 d = b * 10 >> 20; if (d < 100) snprintf(o, 24, "%lu%c%lu MB", d / 10, COMA, d % 10); else snprintf(o, 24, "%lu MB", d / 10); return o; }
static int nueva_(void) { return LO && !hay(ZPK); }   /* no esta puesta: se instala */
static const char *b_si(void) { return est == OFRECE || (est == HAY && nueva_()) ? "Instalar" : est == HAY ? "Actualizar" : est == MAL || est == AL_DIA || est == VUELTO ? "Buscar otra vez" : est == PREPARADO && !firefox_abierto() ? _("Abrir Firefox") : 0; }
static int se_vuelve(void) { return est == OFRECE || (!trabaja && antes[0] && (est == AL_DIA || est == HAY || est == MAL || est == PREPARADO)); }
static void dibuja(void) {
    g_clear(W, UI_BG); g_icono(W, 24, 22, 56, PROC, PCOL); g_text2(W, 98, 24, _(TIT), UI_TEXT, 2); char l[160]; if (nueva_()) snprintf(l, 160, "%s", _("Sin instalar")); else snprintf(l, 160, _("Instalada: %s"), puesta[0] ? puesta : "?"); g_text(W, 98, 60, l, UI_MUTED);
    int y = g_parrafo(W, 24, 100, AW - 48, msg, est == MAL ? 0xDC2626 : UI_TEXT);
    if (trabaja && est >= BAJANDO) { static const char *const P[] = {"1. Descargar", "2. Rehacer el paquete", "3. Comprobarlo"}; y += 12; for (int i = 0, x = 24; i < 3; i++) { g_text(W, x, y, _(P[i]), i == paso ? UI_ACC : UI_MUTED); if (i == paso) g_rect(W, x, y + 18, g_textw(_(P[i])), 2, UI_ACC); x += g_textw(_(P[i])) + 28; } y += 32; }
    if (trabaja) { y += 6; g_round(W, 24, y, AW - 48, 8, 4, UI_LINE); if (parte >= 0) g_round(W, 24, y, MAX(8, (AW - 48) * parte / 1000), 8, 4, UI_ACC); else g_round(W, 24 + (int)((z_ms() - t_ini) / 5 % (AW - 48 - 90)), y, 90, 8, 4, UI_ACC); zw_clip(W, 24, y + 14, AW - 48, 20); g_text(W, 24, y + 18, linea, UI_MUTED); zw_noclip(W); }
    if (se_vuelve()) { if (est == OFRECE) snprintf(l, 160, "%s", _("Desde un archivo...")); else if (hay(NUE)) snprintf(l, 160, "%s", _("No ponerla")); else snprintf(l, 160, _("Volver a la %s"), antes); ui_button(W, 24, AH - 50, 210, 32, l, foco == 2 ? 1 : 0); }
    const char *b = b_si(); if (b) ui_button(W, AW - 184, AH - 50, 160, 32, b, 2); ui_button(W, AW - 184 - (b ? 116 : -56), AH - 50, 104, 32, trabaja ? "Parar" : "Cerrar", 0); zw_present(W); t_dib = z_ms(); }
static void di(int e, const char *t) { est = e; strncpy0(msg, t, sizeof msg); linea[0] = 0; parte = -1; dibuja(); }
static int accion;   /* 1 el boton principal, 2 volver, 3 cerrar o parar */
static void evento(zevent *e) {
    if (e->type == EV_THEME) { z_theme_get(&TH); dibuja(); return; } if (e->win != (u32)W->id) return;
    if (e->type == EV_CLOSE) { accion = 3; fuera = 1; } else if (e->type == EV_KEY) { if (e->ch == 27) accion = 3; else if (e->ch == '\n' && b_si()) accion = 1; }
    else if (e->type == EV_DOWN && e->y >= AH - 50 && e->y < AH - 18) { int b = b_si() != 0, xc = AW - 184 - (b ? 116 : -56); if (b && ui_in(e->x, e->y, AW - 184, AH - 50, 160, 32)) accion = 1; else if (ui_in(e->x, e->y, xc, AH - 50, 104, 32)) accion = 3; else if (se_vuelve() && ui_in(e->x, e->y, 24, AH - 50, 210, 32)) accion = 2; }
    if (e->type == EV_REDRAW) dibuja(); }
/* mientras se trabaja: 1 si hay que dejarlo */
static int atiende(void) {
    zevent e; while (z_event(&e, 0)) evento(&e); if (accion == 3) { accion = 0; if (fuera || est < BAJANDO || ui_confirm(_(TIT), nueva_() ? _("¿Dejarlo a medias? Lo que ya ha llegado no se pierde: la próxima vez se sigue por donde iba.") : _("¿Dejarlo a medias? Firefox se queda como está, y la próxima vez se sigue por donde iba."))) quiere_parar = 1; } if (accion) accion = 0;
    if (z_ms() - t_dib > 120) dibuja(); return quiere_parar; }
static int bombea(void *x) { (void)x; return atiende(); }

/* ---------- de donde, y la clave de Alpine ---------- */
static char espejo[200], mozilla[200], clave_n[120]; static u8 clave_d[800]; static int clave_l;
static int b64(char c) { return c >= 'A' && c <= 'Z' ? c - 'A' : c >= 'a' && c <= 'z' ? c - 'a' + 26 : c >= '0' && c <= '9' ? c - '0' + 52 : c == '+' ? 62 : c == '/' ? 63 : -1; }
/* lo que no sale de Alpine: los diccionarios y una letra (solo al instalar LibreOffice). Cada uno, con su suma y para que idioma del sistema es */
static struct suelto { char url[220], suma[68], destino[90]; u64 tam; } SU[24]; static int nsu; static u64 su_b;
static void suelto(char *p) {
    char *v[5]; int k = 0; while (p && k < 5) { v[k++] = p; if ((p = strchr(p, ' '))) *p++ = 0; } if (k < 5 || nsu >= 24 || strlen(v[1]) != 64 || (v[4][0] != '*' && strcmp(v[4], Z3("es", "en", "de")))) return;
    struct suelto *s = &SU[nsu++]; strncpy0(s->url, v[0], sizeof s->url); strncpy0(s->suma, v[1], sizeof s->suma); s->tam = atoi(v[2]); strncpy0(s->destino, v[3], sizeof s->destino); su_b += s->tam; }
static void lee_sitios(const char *ruta) {
    long n; char *b = z_readfile(ruta, &n); if (!b) return; int en = 0, k = 0; u32 v = 0;
    for (char *p = b, *e; *p; p = e) { e = strchr(p, '\n'); if (e) *e++ = 0; else e = p + strlen(p);
        if (!strncmp(p, "espejo=", 7)) { strncpy0(espejo, p + 7, 200); en = 0; } else if (!strncmp(p, "mozilla=", 8)) { strncpy0(mozilla, p + 8, 200); en = 0; } else if (!strncmp(p, "suelto=", 7)) { suelto(p + 7); en = 0; } else if (!strncmp(p, "clave=", 6)) { strncpy0(clave_n, p + 6, 120); en = 1; }
        else if (en) for (; *p; p++) { int x = b64(*p); if (x < 0) continue; v = v << 6 | x; k += 6; if (k >= 8) { k -= 8; if (clave_l < (int)sizeof clave_d) clave_d[clave_l++] = v >> k; } } }
    free(b); }
static int es_de_alpine(const char *nombre, int de_sha256, const u8 *firma, int fl, const u8 *suma) {
    const u8 *n, *e; int nl, el; if (strcmp(nombre, clave_n) || zrsa_pub_parse(clave_d, clave_l, &n, &nl, &e, &el)) { rlog("clave desconocida %s", nombre); return 1; }
    return de_sha256 ? rsa_verify_pkcs1(n, nl, e, el, firma, fl, 256, suma) : rsa_verify_sha1(n, nl, e, el, firma, fl, suma); }

/* ---------- que ha pasado ---------- */
static void fallo(int e) {
    const char *t; if (quiere_parar || e == PA_PARADO || e == -125) { di(MAL, nueva_() ? _("Parado. Lo que ya ha llegado no se pierde.") : _("Parado. Firefox sigue como estaba.")); rlog("parado"); return; }
    switch (e) {
    case PA_FIRMA: t = _("La lista de versiones no lleva la firma de Alpine Linux que conoce Ru Flux, así que no se usa. Si pasa siempre, Alpine habrá cambiado de clave y hace falta una versión nueva de Ru Flux."); break;
    case PA_SUMA: t = _("Un archivo ha llegado con errores y se ha borrado. Prueba otra vez."); break;
    case PA_FORMATO: case PA_FALTA: t = nueva_() ? _("Alpine Linux ha cambiado sus paquetes y esta versión de Ru Flux no los entiende.") : _("Alpine Linux ha cambiado sus paquetes y esta versión de Ru Flux no los entiende. Firefox sigue como estaba."); break;
    case PA_ESCRITURA: case -28: t = nueva_() ? _("No se pudo escribir en el disco: está lleno o falla.") : _("No se pudo escribir en el disco: está lleno o falla. Firefox sigue como estaba."); break;
    default: t = 0; }
    char m[400]; if (!t) { snprintf(m, 400, e > 100 ? _("El servidor no ha dado lo que se le pedía (%d). Prueba dentro de un rato.") : _("No se pudo descargar: revisa la red. Lo que ya ha llegado no se pierde. (%d)"), e); t = m; } di(MAL, t); rlog("error %d", e); }
/* algo pequeno, a la memoria. Devuelve 0, el error o lo que ha contestado el servidor */
static int trae(const char *url, char **b, long *n) { zhttp_info inf; memset(&inf, 0, sizeof inf); zhttp_opt o = {"", 0, bombea, 0, 60000}; *b = 0; int e = z_http_ex("GET", url, 0, 0, 0, &o, b, n, &inf); if (!e && inf.status != 200) e = inf.status; if (e || !*b) { free(*b); *b = 0; return e ? e : -5; } return 0; }

/* ---------- buscar ---------- */
static const char *const REPO[2] = {"community", "main"};
static int solo_de;   /* Firefox al dia, y lo que falta es su idioma aleman */
static int sin_aleman(const char *ver) { char r[80]; snprintf(r, 80, DE_XPI, ver); return !LO && TH.lang == L_DE && ver[0] && !hay(r); }
static void busca(void) {
    trabaja = 1; quiere_parar = 0; t_ini = z_ms(); C = (pa_cuentas){0}; int r = pa_abre(nueva_() ? SEMILLA : ZPK); if (r) { trabaja = 0; rlog("paquete %d", r); di(MAL, _(DANADO)); return; }
    di(MIRANDO, _(PREGUNTA));
    for (int i = 0; i < 2 && !r; i++) { char u[300], *b; long n; snprintf(u, 300, "%s/%s/x86_64/APKINDEX.tar.gz", espejo, REPO[i]); if (!(r = trae(u, &b, &n))) { rlog("indice %s %ld", REPO[i], n); r = pa_indice(i, (u8 *)b, n, es_de_alpine); free(b); } }
    if (!r) r = pa_calcula(&C, nueva, sizeof nueva); trabaja = 0; if (r) { fallo(r); return; }
    if (nueva_()) C.bytes += su_b; z_cfg_set(AJU "_mirado", hoy()); rlog("puesta %s, hay %s, %u paquetes, %lu KB", puesta, nueva, C.paquetes, C.bytes >> 10);
    char m[600], a[24]; solo_de = !C.paquetes && sin_aleman(puesta); if (solo_de) { snprintf(m, 600, _("Firefox está al día: es el %s. Falta ponerlo en alemán: el idioma se descarga de Mozilla y ocupa medio mega."), puesta); rlog("falta el aleman"); di(HAY, m); return; }
    if (!C.paquetes) { snprintf(m, 600, _(ULTIMA), puesta); di(AL_DIA, m); return; }
    if (nueva_()) { snprintf(m, 600, _("Se instalará LibreOffice %s. Se descargan %s."), nueva, mb(C.bytes, a)); di(HAY, m); return; }
    if (C.firefox) snprintf(m, 600, _("Hay una versión nueva de Firefox: la %s. Se descargan %s."), nueva, mb(C.bytes, a)); else snprintf(m, 600, _("Firefox ya es el último, el %s, pero hay %u componentes suyos con arreglos. Se descargan %s."), puesta, C.paquetes, mb(C.bytes, a));
    int l = strlen(m); snprintf(m + l, 600 - l, "\n%s", _(NO_TOCA));
    char f[32]; z_cfg_gets(AJU "_fallo", f, sizeof f); if (f[0] && !strcmp(f, nueva)) { l = strlen(m); snprintf(m + l, 600 - l, "\n%s", _("La última vez que se puso esta versión no llegó a abrirse y se volvió sola a la anterior.")); rlog("ya fallo %s", f); } di(HAY, m); }

/* ---------- actualizar ---------- */
static u64 bj_antes; static const char *bj_nom;
static int bj_sigue(zbaja *x) {
    char a[24], b[24], c[24]; u64 h = bj_antes + x->pos + x->n, v = z_baja_ritmo(x); parte = (int)(h * 1000 / MAX(C.bytes, 1)); int l = snprintf(linea, 200, _("%s de %s"), mb(h, a), mb(C.bytes, b)); if (v) l += snprintf(linea + l, 200 - l, _(" a %s por segundo"), mb(v, c)); snprintf(linea + l, 200 - l, "  ·  %.70s", bj_nom); return atiende(); }
static int hd_di(void *x, u64 a, u64 b) { (void)x; parte = (int)(a * 1000 / MAX(b, 1)); int p = parte >= 667 ? 2 : 1; if (p != paso) { paso = p; t_dib = 0; } return atiende(); }
static void limpia(int todo) {   /* lo que quede en la carpeta de otro dia */
    zdirent d; for (int i = 0; !z_readdir(CAR, i, &d);) { char n[140], p[200]; int r, vale = 0; u64 t; for (u32 k = 0; !todo && pa_uno(k, n, 140, &r, &t); k++) if (!strcmp(n, d.name)) vale = 1; if (vale || d.is_dir) { i++; continue; } snprintf(p, 200, CAR "/%s", d.name); if (z_unlink(p)) i++; } }
static int suma_mal(const char *b, long n, const char *suma) { zsha256 h; u8 o[32]; char x[65]; sha256_init(&h); sha256_up(&h, b, n); sha256_end(&h, o); for (int i = 0; i < 32; i++) snprintf(x + 2 * i, 3, "%02x", o[i]); return strncmp(x, suma, 64) != 0; }
/* un idioma de Mozilla: tiene que ser de la misma version, y se comprueba con las sumas que publica */
static int trae_idioma(const char *ver, const char *cual, const char *ruta) {
    char u[400], l[80], *s, *b, *p; long n, m; snprintf(u, 400, "%s/%sesr/SHA256SUMS", mozilla, ver); int e = trae(u, &s, &n); if (e) return e; snprintf(l, 80, "  linux-x86_64/xpi/%s.xpi\n", cual); p = strstr(s, l); if (!p || p - s < 64) { free(s); return PA_FALTA; }
    snprintf(u, 400, "%s/%sesr/linux-x86_64/xpi/%s.xpi", mozilla, ver, cual); if (!(e = trae(u, &b, &m))) { e = suma_mal(b, m, p - 64) ? PA_SUMA : z_writefile(ruta, b, m) ? PA_ESCRITURA : 0; free(b); } free(s); return e; }
/* el aleman de una version, y fuera los de las que ya no estan */
static int trae_aleman(const char *ver) {
    char r[80], q[3][80]; zdirent d; z_mkdir("/sys/ZUNZUN"); z_mkdir(DE_CAR); const char *const v[3] = {ver, puesta, antes}; for (int i = 0; i < 3; i++) snprintf(q[i], 80, DE_XPI, v[i]);
    for (int i = 0; !z_readdir(DE_CAR, i, &d);) { int n = strlen(d.name); snprintf(r, 80, DE_CAR "/%.40s", d.name); if (d.is_dir || n < 8 || n > 40 || strncmp(d.name, "DE-", 3) || strcmp(d.name + n - 4, ".XPI") || !strcmp(r, q[0]) || !strcmp(r, q[1]) || !strcmp(r, q[2]) || z_unlink(r)) i++; }
    int e = trae_idioma(ver, "de", q[0]); rlog("aleman de la %s: %d", ver, e); z_sync(); return e; }
static int descarga(void) {
    char n[140], p[200], u[500]; int r, e; u64 t; bj_antes = 0; z_mkdir("/sys/ZUNZUN"); z_mkdir("/sys/PROGRAMAS"); z_mkdir(CAR); limpia(0);
    for (u32 i = 0; pa_uno(i, n, 140, &r, &t); i++) { snprintf(p, 200, CAR "/%s", n); snprintf(u, 500, "%s/%s/x86_64/%s", espejo, REPO[r], n); bj_nom = n;
        for (int v = 0;; v++) { zbaja x = {.url = u, .ruta = p, .total = t, .sigue = bj_sigue}; if ((e = z_baja(&x))) return x.mal == -28 ? -28 : e; e = pa_mira(i, p); if (!e) break; rlog("%s: %d", n, e); z_unlink(p); if (v || e != PA_SUMA) return e; } bj_antes += t; }
    for (int i = 0; nueva_() && i < nsu; i++) {
        struct suelto *s = &SU[i]; const char *b = strrchr(s->destino, '/') + 1; snprintf(p, 200, CAR "/%s", b); bj_nom = b; long m; char *q;
        for (int v = 0;; v++) { zbaja x = {.url = s->url, .ruta = p, .total = s->tam, .sigue = bj_sigue}; if ((e = z_baja(&x))) return x.mal == -28 ? -28 : e; q = z_readfile(p, &m); e = !q ? -5 : m != (long)s->tam || suma_mal(q, m, s->suma) ? PA_SUMA : 0; free(q); if (!e) break; rlog("%s: %d", b, e); z_unlink(p); if (v || e != PA_SUMA) return e; }
        bj_antes += s->tam; if ((e = pa_suelto(p, s->destino))) return e; }
    rlog("descargado"); if (LO) return 0; int e2 = C.firefox ? trae_idioma(nueva, "es-ES", XPI) : 0; const char *q = C.firefox ? nueva : puesta; if (!e2 && sin_aleman(q)) trae_aleman(q);   /* si el aleman no llega, se actualiza igual y se ofrece otro dia */
    return e2; }
static void pon_aleman(void) {
    trabaja = 1; quiere_parar = 0; t_ini = z_ms(); di(MIRANDO, _("Descargando el alemán de Firefox...")); int e = trae_aleman(puesta); trabaja = 0; if (e) { fallo(e); return; } solo_de = 0;
    di(PREPARADO, firefox_abierto() ? _("Ya está. Cierra Firefox y vuelve a abrirlo para verlo en alemán.") : _("Ya está. La próxima vez que abras Firefox saldrá en alemán.")); }
static void actualiza(void) {
    zmount mn[24]; int k = z_mounts(mn, 24); u64 falta = mide(ZPK) + C.bytes * (nueva_() ? 9 : 8) / 4 + (32 << 20), libre = 0; char m[500], a[24], b[24]; for (int i = 0; i < k; i++) if (!strcmp(mn[i].name, "sys") || !strcmp(mn[i].name, "/sys")) libre = mn[i].free_b;
    if (ff_est() == 3 && hay(ANT) && libre < falta) { libre += mide(ANT); z_unlink(ANT); }   /* la que no se abria */
    if (libre < falta && !ff_est() && hay(ANT) && libre + mide(ANT) >= falta) { snprintf(m, 500, _("Para hacer sitio hay que borrar la versión anterior (%s). ¿Borrarla?"), antes); if (!ui_confirm(_(TIT), m)) return; z_unlink(ANT); antes[0] = 0; libre = falta; }
    if (libre < falta) { snprintf(m, 500, _("No hay sitio en el disco del sistema: hacen falta %s y quedan %s."), mb(falta, a), mb(libre, b)); di(MAL, m); rlog("sin sitio"); return; }
    trabaja = 1; quiere_parar = 0; t_ini = z_ms(); paso = 0; int pon = nueva_(); snprintf(m, 500, pon ? _("Instalando LibreOffice %s. Puedes seguir usando el equipo.") : C.firefox ? _("Actualizando Firefox a la %s. Puedes seguir usando el equipo.") : _("Actualizando los componentes de Firefox. Puedes seguir usando el equipo."), nueva); di(BAJANDO, m);
    int e = descarga(), campo = 0; u64 tb = z_ms(); if (!e) { est = HACIENDO; paso = 1; parte = 0; linea[0] = 0; t_dib = 0; e = pa_rehace(HAC, CAR, C.firefox && !LO ? XPI : 0, hd_di, 0, &campo); z_sync(); }
    const char *q = pon ? ZPK : NUE; if (!e) { z_unlink(q); if (z_rename(HAC, q)) e = PA_ESCRITURA; else if (pon) z_cfg_set(AJU "_nuevo", 1); } if (e) z_unlink(HAC); if (!e) limpia(1); z_sync(); trabaja = 0; if (e) { fallo(e); return; }
    rlog("preparado %s en %lu ms, %lu MB, campo %d", nueva, z_ms() - tb, mide(q) >> 20, campo); int ab = firefox_abierto();
    if (pon) { recien = 1; strcpy(puesta, nueva); z_notify(); di(PREPARADO, _("LibreOffice ya está instalado: lo tienes en Inicio, en Oficina. Para ponerlo al día está Actualizar LibreOffice, en Sistema; para quitarlo, Desinstalar programas, en Configuración.")); return; }
    snprintf(m, 500, "%s %s%s", _("Ya está preparado."), ab ? _("Cierra Firefox y vuelve a abrirlo para usar la versión nueva.") : _("La próxima vez que abras Firefox será el nuevo."), campo || LO ? "" : _(" Aviso: en esta versión, Ru Flux no reconoce un arreglo que usa para el micrófono. Si las llamadas no lo encuentran, vuelve a la anterior.")); di(PREPARADO, m); }

/* ---------- volver a la anterior ---------- */
static void vuelve(void) {
    char m[400]; if (firefox_abierto()) { ui_confirm(_(TIT), _("Cierra Firefox antes de volver a la versión anterior.")); return; }
    if (hay(NUE)) { snprintf(m, 400, _("Hay una versión preparada que aún no se ha usado. ¿Descartarla y seguir con la %s?"), puesta); if (!ui_confirm(_(TIT), m)) return; z_unlink(NUE); z_sync(); rlog("descartada"); di(VUELTO, _("Hecho. Firefox sigue como estaba.")); return; }
    snprintf(m, 400, _(VOLVER), antes, puesta); if (!ui_confirm(_(TIT), m)) return; pa_cierra();
    int e = ff_vuelve(); rlog("vuelta a %s: %d", antes, e);
    if (e) { fallo(-28); return; } strcpy(puesta, antes); antes[0] = 0; snprintf(m, 400, _("Hecho: Firefox vuelve a ser el %s."), puesta); di(VUELTO, m); }

/* ---------- instalar LibreOffice ---------- */
static void ofrece(void) { char m[600], a[24], b[24]; snprintf(m, 600, _("LibreOffice es una suite ofimática completa, libre y gratuita: Writer, Calc, Impress, Draw, Base y Math. Abre y guarda los documentos de Word, Excel y PowerPoint.\nNo viene con Ru Flux y es opcional: se descarga de Alpine Linux (unos %s) y ocupa unos %s en el disco del sistema. Si ya lo tienes en otro equipo con Ru Flux, puedes traer en una memoria su archivo LIBREOFFICE.ZPK, que está en PROGRAMAS."), mb((331ul << 20) + su_b, a), mb((374ul << 20) + su_b / 2, b)); rlog("se ofrece"); di(OFRECE, m); }
static int archivo(void) { char p[200]; if (!z_pick_file(tr("Elegir programa"), "zpk", p, 200)) return 0; rlog("desde %s", p); z_spawn("/rd/bin/libre", p); return 1; }

int main(const char *args) {
    (void)args; zproc p[64]; int n = z_procs(p, 64), yo = 0, otro = 0; for (int i = 0; i < n; i++) if (!strcmp(p[i].name, LO ? "librea" : "renueva")) { if (p[i].pid > yo) { otro = yo; yo = p[i].pid; } else otro = p[i].pid; } if (otro) { zwininfo w[64]; n = zw_list(w, 64); for (int i = 0; i < n; i++) if (w[i].pid == otro) zw_op(w[i].id, 1, 0, 0); return 0; }
    z_theme_get(&TH); zsys s; z_sysinfo(&s); W = zw_new(_(TIT), ((int)s.scr_w - AW) / 2, ((int)s.scr_h - AH) / 2, AW, AH, WF_DECOR); if (!W) return 1; lee_sitios("/rd/res/alpine.txt"); if (LO) lee_sitios(SITIOS); if (ff_recupera()) rlog("cambio a medias, acabado"); z_unlink(HAC);
    if (z_sess(0, 0, 0) & 2) di(MAL, _("Los programas de Linux no se pueden abrir en la sesión de invitado.")); else if (nueva_()) ofrece(); else if (!hay(ZPK)) di(MAL, _("Firefox no está instalado en el disco del sistema, así que no hay nada que actualizar. Se instala abriendo FIREFOX.ZPK."));
    else { pa_version(ZPK, puesta, sizeof puesta); if (ff_hay_antes()) pa_version(ANT, antes, sizeof antes); if (hay(NUE) && !pa_version(NUE, nueva, sizeof nueva)) { char m[300]; if (!antes[0]) strcpy(antes, puesta); snprintf(m, 300, _("Firefox %s ya está preparado: se pone solo la próxima vez que se abra Firefox."), nueva); di(PREPARADO, m); } else busca(); }
    while (!fuera) { if (accion) { int a = accion; accion = 0; if (a == 3) break; if (est == OFRECE && a == 2) { if (archivo()) break; } else if (est == OFRECE || (a == 1 && nueva_() && est == MAL)) { busca(); if (est == HAY) actualiza(); } else if (a == 2 && se_vuelve()) vuelve(); else if (a == 1 && est == HAY) { if (solo_de) pon_aleman(); else actualiza(); } else if (a == 1 && est == PREPARADO) { z_spawn("/rd/bin/" PROC, ""); break; } else if (a == 1 && b_si() && puesta[0]) busca(); continue; }
        zevent e; if (z_event(&e, 1000)) evento(&e); else if (est == PREPARADO) dibuja(); }
    pa_cierra(); zw_close(W); return 0; }
