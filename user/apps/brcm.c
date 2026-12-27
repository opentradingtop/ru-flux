/* El programa de la tarjeta WiFi Broadcom BCM4322, la de los MacBook de 2008 a 2010. Es de Broadcom y no se puede repartir con Ru Flux, asi que
   cada uno lo baja para su equipo: del controlador para Linux que publico Broadcom, de los mismos sitios de los que lo toman OpenWrt y Debian
   (firmware-b43-installer). Aqui se descarga a la memoria, se saca (rust/sacafw), se comprueba que es exactamente el que se conoce y solo
   entonces se guarda: tres archivos en ZUNZUN/FIRMWARE, y nada mas. Desde aqui mismo se quita, sin dejar restos.
   Se abre desde la ventana de Red, o escribiendo brcm en el Terminal; brcm RUTA o brcm DIRECCION, con otro sitio de donde sacarlo. */
#include "z.h"
#define AW 640
#define AH 330
#define CAR "/sys/ZUNZUN/FIRMWARE"
#define MIDE 13514651l       /* para la barra; si midiera otra cosa, da igual */
#define TOPE (64l << 20)
#define PAQ "broadcom-wl-5.100.138.tar.bz2"
int sf_saca(const u8 *b, u64 n, int (*sigue)(void *, u32), void *ctx); const u8 *sf_archivo(int i, char *nombre24, u64 *n);
static const char *const SITIOS[] = {"https://sources.openwrt.org/" PAQ, "https://github.com/minios-linux/b43-firmware/releases/download/b43-firmware/" PAQ};
enum { FALTA, PUESTO, BAJANDO, SACANDO, HECHO, QUITADO, MAL, VETO };
static zwin *W; static int est, parte, trabaja, quiere_parar, fuera, accion; static char msg[700], linea[160]; static const char *otro = ""; static u64 t_dib;
static void rlog(const char *f, ...) { char b[300]; int n = snprintf(b, 300, "[prueba] brcm "); va_list a; va_start(a, f); vsnprintf(b + n, 300 - n, f, a); va_end(a); z_log(b); }
static int invitado(void) { return (z_sess(0, 0, 0) & 7) >= 2 || z_ninos(); }
static void ruta(int i, char *o) { char n[24]; u64 l; sf_archivo(i, n, &l); snprintf(o, 120, CAR "/%s", n); }
static int puesto(void) { char p[120]; zdirent d; for (int i = 0; i < 3; i++) { ruta(i, p); if (z_stat(p, &d) || !d.size) return 0; } return 1; }
static int tarjeta(u8 *o) { u8 st[128] = {0}; if (z_wifi(0, st, 0, 0) < 0) st[0] = st[117] = 0; if (o) *o = st[0]; return st[117] == 2; }   /* hay una de estas en el equipo; o: como esta */

/* ---------- ventana ---------- */
static const char *boton(int k) {   /* 0 el principal, 1 el otro */
    if (trabaja || est == VETO) return 0; int f = est == FALTA || est == MAL || est == QUITADO; return k ? f ? "Elegir un archivo" : "Quitarlo del equipo" : f ? est == MAL ? "Descargar otra vez" : "Descargar" : 0; }
static void dibuja(void) {
    g_clear(W, UI_BG); g_icono(W, 24, 22, 48, "config", 0x0E7490); g_text2(W, 88, 20, _("WiFi Broadcom de los Mac"), UI_TEXT, 2); g_text(W, 88, 54, _("El programa de la tarjeta BCM4322"), UI_MUTED);
    int y = g_parrafo(W, 24, 92, AW - 48, msg, est == MAL ? 0xDC2626 : UI_TEXT);
    if (trabaja) { y += 14; g_round(W, 24, y, AW - 48, 8, 4, UI_LINE); g_round(W, 24, y, MAX(8, (AW - 48) * MIN(parte, 1000) / 1000), 8, 4, UI_ACC); g_text(W, 24, y + 18, linea, UI_MUTED); }
    if (boton(1)) ui_button(W, 24, AH - 50, 190, 32, boton(1), 0); int p = boton(0) != 0; if (p) ui_button(W, AW - 204, AH - 50, 180, 32, boton(0), 2); ui_button(W, AW - (p ? 324 : 128), AH - 50, 104, 32, trabaja ? "Parar" : "Cerrar", 0); zw_present(W); t_dib = z_ms(); }
static void di(int e, const char *t) { est = e; strncpy0(msg, t, sizeof msg); linea[0] = 0; dibuja(); }
static void evento(zevent *e) {
    if (e->type == EV_THEME) { z_theme_get(&TH); dibuja(); return; } if (e->win != (u32)W->id) return;
    if (e->type == EV_CLOSE) { accion = 3; fuera = 1; } else if (e->type == EV_KEY) { if (e->ch == 27) accion = 3; else if (e->ch == '\n' && boton(0)) accion = 1; } else if (e->type == EV_REDRAW) dibuja();
    else if (e->type == EV_DOWN && e->y >= AH - 50 && e->y < AH - 18) { int p = boton(0) != 0; if (p && e->x >= AW - 204 && e->x < AW - 24) accion = 1; else if (e->x >= AW - (p ? 324 : 128) && e->x < AW - (p ? 220 : 24)) accion = 3; else if (boton(1) && e->x >= 24 && e->x < 214) accion = 2; } }
static int atiende(void) { zevent e; while (z_event(&e, 0)) evento(&e); if (accion == 3) quiere_parar = 1; accion = 0; if (z_ms() - t_dib > 100) dibuja(); return quiere_parar; }

/* ---------- que se dice ---------- */
static void situacion(void) {
    char m[700]; int si = tarjeta(0);
    if (puesto()) { di(PUESTO, si ? _("El programa ya está puesto en este equipo y el WiFi lo usa.") : _("El programa ya está puesto en este disco. En este equipo no hay ninguna tarjeta de estas; servirá en el Mac que la lleve.")); return; }
    snprintf(m, 700, "%s\n%s", _("Esta tarjeta necesita un programa que es de Broadcom y que no se puede repartir con Ru Flux: por eso no viene puesto. Se descarga una vez, para este equipo, de donde lo toman OpenWrt y Debian (13,5 MB), y se comprueba que es el bueno antes de guardarlo."),
        _("Hace falta Internet por cable o con el móvil por USB. Si no hay, baja en otro equipo el archivo broadcom-wl-5.100.138.tar.bz2 y elígelo aquí.")); di(FALTA, m); }
static void fallo(const char *t) { trabaja = 0; if (quiere_parar) { rlog("parado"); di(MAL, _("Parado. No se ha guardado nada.")); } else di(MAL, t); }

/* ---------- descargar ---------- */
typedef struct { u8 *b; long n, cap; } bajado;
static int bombea(void *x) { (void)x; return atiende(); }
static int llega(const char *d, long n, void *x) {
    bajado *q = x; if (q->n + n > q->cap) { long c = MAX(q->n + n, MIN(MAX(q->cap * 2, MIDE + 65536), TOPE)); u8 *p = c > TOPE ? 0 : realloc(q->b, c); if (!p) return 1; q->b = p; q->cap = c; } memcpy(q->b + q->n, d, n); q->n += n;
    parte = (int)(q->n * 900 / MIDE); snprintf(linea, 160, _("Descargando: %ld de %ld KB"), q->n >> 10, MAX(MIDE, q->n) >> 10); return atiende(); }
static int baja(const char *url, bajado *q) {   /* 0, el error de la red, o lo que ha contestado el servidor */
    char *u = strdup(url); int e = -5; zhttp_info inf; for (int s = 0; s < 6; s++) {
        q->n = 0; memset(&inf, 0, sizeof inf); zhttp_opt o = {"", llega, bombea, q, 60000}; char *b = 0; long bl; e = z_http_ex("GET", u, 0, 0, 0, &o, &b, &bl, &inf); free(b); if (e || inf.status < 300 || inf.status > 399 || !inf.donde[0]) break;
        sb_t v = {0}; if (inf.donde[0] == '/') { char *c = strchr(u + 8, '/'); if (c) *c = 0; sb_s(&v, u); } sb_s(&v, inf.donde); free(u); u = v.p; }
    free(u); return quiere_parar ? -125 : e ? e : inf.status != 200 ? inf.status : q->n ? 0 : -5; }

/* ---------- sacarlo y guardarlo ---------- */
static int va(void *x, u32 p) { (void)x; parte = 900 + p / 10; return atiende(); }
static int borra(void) {   /* los tres, el papel que los acompana en las memorias preparadas a mano, lo que macOS les pone al lado (._nombre), y la carpeta si se queda vacia */
    char p[120], n[24]; u64 l; int mal = 0; zdirent d; for (int i = 0; i < 3; i++) { sf_archivo(i, n, &l); snprintf(p, 120, CAR "/._%s", n); z_unlink(p); ruta(i, p); z_unlink(p); mal |= !z_stat(p, &d); }
    z_unlink(CAR "/LEEME-BROADCOM.TXT"); z_unlink(CAR "/._LEEME-BROADCOM.TXT"); if (!z_unlink(CAR)) z_unlink("/sys/ZUNZUN/._FIRMWARE"); z_sync(); return mal; }
static int guarda(void) {
    z_mkdir("/sys/ZUNZUN"); z_mkdir(CAR);
    for (int i = 0; i < 3; i++) { char p[120], n[24]; u64 l; const u8 *d = sf_archivo(i, n, &l); ruta(i, p); int f = z_open(p, O_WRITE | O_CREATE | O_TRUNC), mal = f < 0 || z_write(f, d, l) != (long)l; if (f >= 0) z_close(f);
        long k; char *v = mal ? 0 : z_readfile(p, &k); if (!v || k != (long)l || memcmp(v, d, l)) mal = 1; free(v); if (mal) { borra(); return -1; } }
    z_sync(); return 0; }
static void pon(const u8 *b, long n) {
    di(SACANDO, _("Descargado. Se saca de él el programa de la tarjeta y se comprueba...")); strncpy0(linea, _("Descomprimiendo"), sizeof linea); int e = sf_saca(b, n, va, 0); rlog("sacar %d", e);
    if (e == 1) fallo(_("El archivo está cortado o dañado, o no es el controlador de Broadcom. No se ha guardado nada.")); else if (e) fallo(_("Ese archivo no lleva dentro el programa que Ru Flux conoce. Tiene que ser broadcom-wl-5.100.138.tar.bz2. No se ha guardado nada."));
    else if (guarda()) fallo(_("No se ha podido escribir en el disco del sistema: está lleno o desconectado.")); else {
        trabaja = 0; rlog("guardado"); di(HECHO, tarjeta(0) ? _("Puesto. La tarjeta se enciende sola en unos segundos: elige después tu red en el icono de la red, abajo a la derecha.") : _("Puesto. Este equipo no lleva una de estas tarjetas; cuando arranques con este disco el Mac que la lleva, el WiFi estará listo.")); } }
static void de_archivo(const char *p) {
    long n; zdirent d; trabaja = 1; quiere_parar = 0; parte = 0; char *b = !z_stat(p, &d) && d.size <= (u64)TOPE ? z_readfile(p, &n) : 0; if (!b) fallo(_("No se puede leer ese archivo.")); else pon((u8 *)b, n); free(b); trabaja = 0; dibuja(); }
static void descarga(void) {
    bajado q = {0}; int e = -5; trabaja = 1; quiere_parar = 0; parte = 0; di(BAJANDO, _("Descargando el controlador de Broadcom para Linux, de donde se saca el programa de la tarjeta..."));
    for (int i = 0; i < (otro[0] ? 1 : 2); i++) { const char *u = otro[0] ? otro : SITIOS[i]; e = baja(u, &q); rlog("descarga %d: %d, %ld bytes", i, e, q.n); if (!e || quiere_parar) break; }
    if (!e) pon(q.b, q.n); else { char m[400]; if (e > 0) snprintf(m, 400, _("El servidor no ha dado el archivo (%d). Prueba dentro de un rato, o bájalo en otro equipo y elígelo aquí."), e);
        else snprintf(m, 400, "%s: %s.\n%s", _("No se pudo descargar"), z_http_err(e), _("Conecta el cable de red, o el móvil por USB, y prueba otra vez. También puedes bajarlo en otro equipo y elegirlo aquí.")); fallo(m); }
    free(q.b); trabaja = 0; dibuja(); }

int main(const char *a) {
    zsys s; z_sysinfo(&s); W = zw_new("WiFi Broadcom", (s.scr_w - AW) / 2, (s.scr_h - AH) / 2 - 20, AW, AH, WF_DECOR); if (!W) return 1;
    if (invitado()) { rlog("invitado"); di(VETO, _("Para poner o quitar programas del equipo hay que entrar con el PIN.")); a = 0; } else situacion();
    rlog("abierto, %s, tarjeta %d", puesto() ? "puesto" : "falta", tarjeta(0)); if (a && a[0] == '/') de_archivo(a); else if (a && a[0]) otro = a;
    while (!fuera) {
        zevent e; if (z_event(&e, 1000)) evento(&e); int q = accion; accion = 0;
        if (q == 3) break; if (q == 1) descarga(); else if (q == 2 && est != PUESTO && est != HECHO) { char p[300] = ""; if (z_pick_file(_("Elegir un archivo"), "bz2,o", p, sizeof p)) de_archivo(p); else dibuja(); }
        else if (q == 2 && ui_confirm(_("WiFi Broadcom"), _("¿Quitar de este equipo el programa de la tarjeta? El WiFi de este Mac dejará de funcionar al reiniciar."))) { int mal = borra(); rlog("quitado %d", mal); di(mal ? MAL : QUITADO, mal ? _("No se ha podido borrar: el disco del sistema no deja escribir.") : _("Quitado: no queda nada de él en el disco. El WiFi sigue hasta que se apague el equipo.")); } }
    zw_close(W); return 0; }
