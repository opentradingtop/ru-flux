/* Corola: las paginas de Internet. Flamboyan (rust/programas/flamboyan.rs) pone la ventana, las pestanas y la barra; cada pagina es un proceso de
   corola como este, que pinta en una ventana de dentro y vive en la jaula del nucleo (kernel/jaula.c). Aqui, lo que una pagina no puede saltarse
   desde JavaScript: que galletas lleva y recibe cada peticion, a quien se le puede pedir que, que no se mire la red de casa, los rastreadores y el
   candado. Con la ventana habla por recados: archivos de /rd/tmp que empiezan por su clave, y un EV_DENTRO que avisa de cada uno.
   Los argumentos: carpeta de los datos de su sitio, clave, ventana de fuera, ancho, alto, aumento y cuantas hay encima. Lo demas (la direccion, el
   metodo, el cuerpo...) viene en el archivo de pedido: lineas "nombre<TAB>valor", una vacia y el cuerpo */
#include "prog.h"
#include "pagina.h"
#include "ztls.h"
#include "zcrypto.h"
#include "version.h"
#define UA "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Flamboyan/" ZZ_VERSION " RuFlux"
int g_pagina, g_interna, g_tapada, g_callada;   /* callada: en privado no se escribe nada en el registro del sistema */ u64 g_gesto; char g_clave[48];
enum { O_RASTREO = 1, O_CERTIFICADO = 2, O_PRIVADA = 4, O_SIN_GUIONES = 8, O_GESTO = 16, O_PRUEBA_HTTPS = 32, O_DE_FUERA = 64, O_HTML = 128, O_INTERNA = 256, O_MARCO = 512, O_SIN_TERCEROS = 1024 };
enum { S_GUIONES = 1, S_ORIGEN = 2, S_VENTANAS = 4, S_FORMULARIOS = 8, S_ARRIBA = 16 };   /* lo que quita el atributo sandbox de un <iframe> */
static char carpeta[96], sitio[130], mio[130], org[170], org_arriba[170], zona[48], seg_cab[24]; static char *url, *ref, *de, *base, *tit, *met, *tipo, *cuerpo, *rastros; static long cuerpo_n;
static int opc, san, hist, ses, pest, publica, pos_y, perm; static long desfase; static u32 num_recado;
static int strspn(const char *s, const char *l) { int n = 0; while (s[n] && strchr(l, s[n])) n++; return n; }
static int strcspn(const char *s, const char *l) { int n = 0; while (s[n] && !strchr(l, s[n])) n++; return n; }
static long strtol(const char *s, char **f, int b) { (void)f; long n = 0; int g = 0; while (*s == ' ') s++; if (*s == '-') { g = 1; s++; } for (;; s++) { int d = *s >= '0' && *s <= '9' ? *s - '0' : tolower(*s) >= 'a' && tolower(*s) <= 'f' ? tolower(*s) - 'a' + 10 : 99; if (d >= b || n > 1L << 57) break; n = n * b + d; } return g ? -n : n; }
/* ---------- direcciones ---------- */
typedef struct { int tls, ws, puerto; char host[128]; const char *resto; } dire;
/* parte una direccion http(s) o ws(s). Lo que lleve delante de la arroba se olvida: solo sirve para enganar */
static int parte(const char *u, dire *d) {
    memset(d, 0, sizeof *d); if (!strncasecmp(u, "https://", 8)) { d->tls = 1; u += 8; } else if (!strncasecmp(u, "http://", 7)) u += 7; else if (!strncasecmp(u, "wss://", 6)) { d->tls = d->ws = 1; u += 6; } else if (!strncasecmp(u, "ws://", 5)) { d->ws = 1; u += 5; } else return -1;
    const char *f = u, *p = u; while (*f && !strchr("/?#\\", *f)) f++; for (const char *q = u; q < f; q++) if (*q == '@') p = q + 1; int k = 0;
    for (; p < f && *p != ':'; p++) { int c = tolower(*p); if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '.' || c == '-' || c == '_') || k > 126) return -1; d->host[k++] = (char)c; }
    while (k && d->host[k - 1] == '.') k--; d->host[k] = 0; if (!k || d->host[0] == '.') return -1; d->puerto = d->tls ? 443 : 80;
    if (p < f && p + 1 < f) { long v = 0; for (p++; p < f; p++) { if (*p < '0' || *p > '9' || v > 65535) return -1; v = v * 10 + *p - '0'; } if (v < 1 || v > 65535) return -1; d->puerto = (int)v; } d->resto = f; return 0; }
static void origen_de(const dire *d, char *o, int cap) { int n = snprintf(o, cap, "%s://%s", d->tls ? "https" : "http", d->host); if (d->puerto != (d->tls ? 443 : 80)) snprintf(o + n, cap - n, ":%d", d->puerto); }
/* tal y como se pide: sin usuario ni almohadilla, y con %XX lo que no puede ir en una peticion. 0 si es demasiado larga */
static char *limpia(const dire *d) { sb_t b = {0}; char o[170]; origen_de(d, o, 170); sb_s(&b, o); if (*d->resto != '/' && *d->resto != '\\') sb_s(&b, "/"); for (const char *p = d->resto; *p && *p != '#'; p++) { u8 c = *p; if (c <= 32 || c >= 127 || c == '"' || c == '<' || c == '>') sb_f(&b, "%%%02X", c); else sb_add(&b, c == '\\' ? "/" : p, 1); } if (b.n > 4000) { free(b.p); return 0; } return b.p; }
/* ip en el orden en que viaja: el primer numero es el byte bajo */
static int de_casa(u32 ip) { u8 a = ip & 255, b = ip >> 8 & 255; return !ip || a == 0 || a == 10 || a == 127 || (a == 172 && b >= 16 && b < 32) || (a == 192 && b == 168) || (a == 169 && b == 254) || (a == 100 && b >= 64 && b < 128) || a >= 224; }
/* puertos de servicios que no son la web: una pagina no puede hablar con el correo o la impresora de nadie */
static int puerto_malo(int p) { static const u16 M[] = {1,7,9,11,13,15,17,19,20,21,22,23,25,37,42,43,53,69,77,79,87,95,101,102,103,104,109,110,111,113,115,117,119,123,135,137,139,143,161,179,389,427,465,512,513,514,515,526,530,531,532,540,548,554,556,563,587,601,636,989,990,993,995,1719,1720,1723,2049,3659,4045,4190,5060,5061,6000,6566,6665,6666,6667,6668,6669,6679,6697,9100,10080}; for (unsigned i = 0; i < sizeof M / sizeof *M; i++) if (M[i] == p) return 1; return 0; }
/* /rd/res/rastreadores.txt: un dominio por linea; vale para el y para lo que cuelga de el */
static int rastrea(const char *host) { if (!rastros) return 0; for (const char *h = host; h; h = strchr(h, '.'), h = h ? h + 1 : 0) { char t[140]; int l = snprintf(t, 140, "\n%s\n", h); if (l < 140 && strstr(rastros, t)) return 1; } return 0; }
/* un nombre corto para una carpeta: 60 bits de su SHA-256 */
static void huella(const char *s, char *o) { u8 h[32]; zc_hash(256, s, strlen(s), h); for (int i = 0; i < 12; i++) { int b = i * 5, v = (h[b / 8] << 8 | h[b / 8 + 1]) >> (11 - b % 8) & 31; o[i] = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"[v]; } o[12] = 0; }
static long ahora_utc(void) { u32 t[6]; z_time(t); return z_fecha_seg(t) + desfase; }
/* ---------- galletas ----------
   Cada sitio que se visita tiene su propio tarro, y lo que cargue de otros guarda ahi las suyas: el que esta en mil paginas ve mil personas distintas.
   Una linea por galleta (dominio, camino, marcas, caduca, sesion, nombre, valor), siempre al final del archivo: la ultima es la que vale */
enum { G_SOLO = 1, G_SEGURA = 2, G_OCULTA = 4, G_NADIE = 8, G_ESTRICTA = 16 };   /* solo ese ordenador; solo por https; JavaScript no la ve; va tambien desde otros sitios; ni siquiera al llegar por un enlace */
typedef struct { char *f[7]; int marcas; long exp; } gal;
static volatile int cand_g; static void coge(void) { while (__sync_lock_test_and_set(&cand_g, 1)) z_yield(); } static void suelta(void) { __sync_lock_release(&cand_g); }
static int tarro(char **t, gal **v) {   /* las que valen ahora */
    char p[128]; snprintf(p, 128, "%s/COOKIES.TXT", carpeta); *v = 0; if (!(*t = z_readfile(p, 0))) return 0; int n = 0, c = 0; long ya = ahora_utc();
    for (char *l = *t, *e; (e = strchr(l, '\n')); l = e + 1) { *e = 0; gal g; int k = 0; g.f[k++] = l; for (char *q = l; *q && k < 7; q++) if (*q == '\t') { *q = 0; g.f[k++] = q + 1; } if (k < 7) continue; g.marcas = atoi(g.f[2]); g.exp = strtol(g.f[3], 0, 10);
        for (int i = 0; i < n; i++) if (!strcmp((*v)[i].f[5], g.f[5]) && !strcmp((*v)[i].f[0], g.f[0]) && !strcmp((*v)[i].f[1], g.f[1])) { memmove(*v + i, *v + i + 1, (n - i - 1) * sizeof g); n--; break; }
        if (g.exp ? g.exp <= ya : atoi(g.f[4]) != ses) continue; if (n == c) { gal *w = realloc(*v, (c = c * 2 + 32) * sizeof g); if (!w) return n; *v = w; } (*v)[n++] = g; }
    return n; }
static int cuelga(const char *host, const char *dom) { int h = strlen(host), d = strlen(dom); return d <= h && !strcmp(host + h - d, dom) && (h == d || host[h - d - 1] == '.'); }
static int en_camino(const char *ruta, const char *c) { int l = strlen(c); if (*ruta != '/') ruta = "/"; return !strncmp(ruta, c, l) && (c[l - 1] == '/' || !ruta[l] || strchr("/?#", ruta[l])); }
/* las que van con una peticion, en o ("a=1; b=2"). cruza: la pide otro sitio; llega: es el usuario yendo alli */
static void lleva(sb_t *o, const char *host, const char *ruta, int tls, int cruza, int llega, int js) {
    if (!carpeta[0]) return; coge(); char *t; gal *v; int n = tarro(&t, &v);
    for (int largo = 300, sig; largo >= 0; largo = sig) { sig = -1; for (int i = 0; i < n; i++) { gal *g = &v[i]; int l = MIN((int)strlen(g->f[1]), 300); if (l < largo) { sig = MAX(sig, l); continue; } if (l != largo) continue;   /* primero las de camino mas largo */
            if (g->marcas & G_SOLO ? strcmp(host, g->f[0]) : !cuelga(host, g->f[0])) continue; if (!en_camino(ruta, g->f[1]) || (g->marcas & G_SEGURA && !tls) || (js && g->marcas & G_OCULTA)) continue; if (cruza && !(g->marcas & G_NADIE) && (!llega || g->marcas & G_ESTRICTA)) continue;
            if (o->n > 12000) break; if (o->n) sb_s(o, "; "); if (g->f[5][0]) { sb_s(o, g->f[5]); sb_s(o, "="); } sb_s(o, g->f[6]); } }
    free(v); free(t); suelta(); }
/* una linea Set-Cookie (o lo que escribe la pagina en document.cookie) */
static void guarda_galleta(const char *host, const char *ruta, int tls, const char *s, int cruza, int js) {
    char l[4400]; int n = 0; if (!carpeta[0]) return; while (s[n] && s[n] != '\r' && s[n] != '\n' && n < 4399) { l[n] = s[n] == '\t' ? ' ' : s[n]; if ((u8)l[n] < 32) return; n++; } l[n] = 0; if (n > 4390) return; char *a = strchr(l, ';'); if (a) *a++ = 0;
    char *nom = l, *val = strchr(l, '='); if (val) *val++ = 0; else { val = l; nom = ""; } while (*nom == ' ') nom++; while (*val == ' ') val++; for (char *q = nom + strlen(nom); q > nom && q[-1] == ' ';) *--q = 0; for (char *q = val + strlen(val); q > val && q[-1] == ' ';) *--q = 0; if (!nom[0] && !val[0]) return;
    char dom[128], cam[256] = "/", s1[130]; int m = G_SOLO, edad = 0; long exp = 0, ya = ahora_utc(); strncpy0(dom, host, 128); if (*ruta == '/') { int k = 0, u = 0; while (ruta[k] && !strchr("?#", ruta[k]) && k < 255) { if (ruta[k] == '/') u = k; k++; } if (u) { memcpy(cam, ruta, u); cam[u] = 0; } }
    while (a && *a) { char *f = strchr(a, ';'), *v; if (f) *f++ = 0; while (*a == ' ') a++; v = strchr(a, '='); if (v) *v++ = 0; else v = a + strlen(a); while (*v == ' ') v++; for (char *q = a + strlen(a); q > a && q[-1] == ' ';) *--q = 0; for (char *q = v + strlen(v); q > v && q[-1] == ' ';) *--q = 0;
        if (!strcasecmp(a, "domain") && *v) { while (*v == '.') v++; for (char *q = v; *q; q++) *q = (char)tolower(*q); if (!cuelga(host, v)) return; if (strlen(v) < strlen(z_sitio(host, s1, 130))) return; if (!(strspn(host, "0123456789.") == strlen(host))) { strncpy0(dom, v, 128); m &= ~G_SOLO; } }
        else if (!strcasecmp(a, "path") && *v == '/' && strlen(v) < 255) strcpy(cam, v); else if (!strcasecmp(a, "secure")) m |= G_SEGURA; else if (!strcasecmp(a, "httponly")) m |= G_OCULTA;
        else if (!strcasecmp(a, "samesite")) { if (!strcasecmp(v, "none")) m |= G_NADIE; else if (!strcasecmp(v, "strict")) m |= G_ESTRICTA; }
        else if (!strcasecmp(a, "max-age") && (*v == '-' || (*v >= '0' && *v <= '9'))) { long k = strtol(v, 0, 10); edad = 1; exp = k <= 0 ? 1 : ya + MIN(k, 400L * 86400); } else if (!strcasecmp(a, "expires") && !edad) { long k = z_http_fecha(v); if (k) exp = MIN(MAX(k, 1L), ya + 400L * 86400); }
        a = f; }
    if (js && m & G_OCULTA) return; if (m & G_SEGURA && !tls) return; if (m & G_NADIE && !(m & G_SEGURA)) return; if (cruza && !(m & G_NADIE)) return;   /* a una pagina de otro no se le ponen galletas que no iban para eso */
    if (!strncasecmp(nom, "__Secure-", 9) && !(m & G_SEGURA)) return; if (!strncasecmp(nom, "__Host-", 7) && (!(m & G_SEGURA) || !(m & G_SOLO) || strcmp(cam, "/"))) return;
    coge(); char *t = 0; gal *v = 0; int c = tarro(&t, &v), suyas = 0, vale = 1; for (int i = 0; i < c; i++) { if (!strcmp(v[i].f[0], dom)) suyas++; if (!strcmp(v[i].f[5], nom) && v[i].marcas & (js ? G_OCULTA : 0)) vale = 0; if (!tls && v[i].marcas & G_SEGURA && !strcmp(v[i].f[5], nom) && (cuelga(dom, v[i].f[0]) || cuelga(v[i].f[0], dom))) vale = 0; }   /* ni JavaScript cambia una que no ve, ni http una segura */
    if (vale && suyas < 180 && c < 2000) { static int hecha; if (!hecha) { z_mkdir(carpeta); hecha = 1; } char p[128]; snprintf(p, 128, "%s/COOKIES.TXT", carpeta); sb_t b = {0}; zdirent d;
        if (!z_stat(p, &d) && d.size > 65536) { for (int i = 0; i < c; i++) sb_f(&b, "%s\t%s\t%s\t%s\t%s\t%s\t%s\n", v[i].f[0], v[i].f[1], v[i].f[2], v[i].f[3], v[i].f[4], v[i].f[5], v[i].f[6]); escribe_dato(p, b.p ? b.p : "", b.n); b.n = 0; }   /* de vez en cuando, sin las que ya no valen */
        sb_f(&b, "%s\t%s\t%d\t%ld\t%d\t%s\t%s\n", dom, cam, m, exp, ses, nom, val); int f = z_open(p, O_WRITE | O_CREATE | O_APPEND); if (f >= 0) { z_write(f, b.p, b.n); z_close(f); } free(b.p); }
    free(v); free(t); suelta(); }
/* ---------- las peticiones ---------- */
typedef struct { pet *p; dire d; char o[170], s[130]; int cruza, otro, sucio, con, mal, simple; const char *por; sb_t noms; } viaje;
static int prohibida(const char *k, int l) { static const char *const N[] = {"accept-charset", "accept-encoding", "access-control-request-headers", "access-control-request-method", "connection", "content-length", "cookie", "cookie2", "date", "dnt", "expect", "host", "keep-alive", "origin", "referer", "te", "trailer", "transfer-encoding", "upgrade", "user-agent", "via", "set-cookie"};
    for (unsigned i = 0; i < sizeof N / sizeof *N; i++) if ((int)strlen(N[i]) == l && !strncasecmp(k, N[i], l)) return 1; return (l > 4 && !strncasecmp(k, "sec-", 4)) || (l > 6 && !strncasecmp(k, "proxy-", 6)); }
/* las cabeceras que pide la pagina, menos las que no le tocan a ella. noms: las que hay que consultar antes de pedir a otro origen */
static char *cribadas(const char *h, viaje *v) {
    sb_t b = {0}; sb_s(&b, ""); v->simple = 1; for (const char *p = h; p && *p;) { const char *e = strchr(p, '\n'), *q; int n = e ? (int)(e - p) : (int)strlen(p); while (n && p[n - 1] == '\r') n--; for (q = p; q < p + n && *q != ':'; q++) if (*q <= 32 || (u8)*q >= 127) break; int l = (int)(q - p), bien = l > 0 && q < p + n && *q == ':' && !prohibida(p, l); for (int i = l; bien && i < n; i++) if ((u8)p[i] < 32 && p[i] != '\t') bien = 0;
        if (bien) { sb_add(&b, p, n); sb_s(&b, "\r\n"); const char *w = q + 1; while (*w == ' ') w++; int s = (l == 6 && !strncasecmp(p, "accept", 6)) || (l == 15 && !strncasecmp(p, "accept-language", 15)) || (l == 16 && !strncasecmp(p, "content-language", 16)) || (l == 5 && !strncasecmp(p, "range", 5));
            if (l == 12 && !strncasecmp(p, "content-type", 12)) s = !strncasecmp(w, "text/plain", 10) || !strncasecmp(w, "application/x-www-form-urlencoded", 33) || !strncasecmp(w, "multipart/form-data", 19);
            if (!s) { v->simple = 0; if (v->noms.n) sb_s(&v->noms, ","); for (int i = 0; i < l; i++) { char c = (char)tolower(p[i]); sb_add(&v->noms, &c, 1); } } } p = e ? e + 1 : 0; }
    return b.p; }
static int tiene(const char *lista, const char *n, int l) { for (const char *p = lista; *p && *p != '\r' && *p != '\n';) { while (*p == ' ' || *p == ',') p++; const char *q = p; while (*q && !strchr(", \r\n", *q)) q++; if (q - p == l && !strncasecmp(p, n, l)) return 1; if (q == p) break; p = q; } return 0; }
/* si la respuesta deja que la lea quien la pide (CORS) */
static int permite(viaje *v, const char *h) { const char *a = red_campo(h, "access-control-allow-origin"), *yo = v->sucio ? "null" : org; if (!a) return 0; int l = strcspn(a, "\r\n"); while (l && a[l - 1] == ' ') l--; if (l == 1 && *a == '*') return !v->con; if ((int)strlen(yo) != l || strncmp(a, yo, l)) return 0; if (!v->con) return 1; a = red_campo(h, "access-control-allow-credentials"); return a && !strncmp(a, "true", 4); }
static int sigue(void *c) { return ((viaje *)c)->p->corta; }
static int vale(u32 ip, void *c) { viaje *v = c; if (v->p->modo == 0) { int casa = de_casa(ip); if (casa && opc & O_DE_FUERA && (opc & O_MARCO || strcmp(v->p->met, "GET") || !(opc & O_GESTO))) { v->por = "casa"; return 0; } publica = !casa; return 1; } if (publica && de_casa(ip)) { v->por = "casa"; return 0; } return 1; }
int pag_vale_ip(u32 ip, int puerto) { return !puerto_malo(puerto) && !(publica && de_casa(ip)); }
static int de_sobra(const char *d, long n, void *c) { (void)d; (void)n; (void)c; return 0; }
/* antes de pedirle a otro origen algo que un formulario no podria pedirle, se le pregunta (OPTIONS) */
typedef struct { viaje *v; int si; } previa;
static void previa_cab(int st, const char *h, void *c) { previa *q = c; viaje *v = q->v; if (st < 200 || st > 299 || !permite(v, h)) return; const char *m = red_campo(h, "access-control-allow-methods"), *k = red_campo(h, "access-control-allow-headers"); int simple = !strcmp(v->p->met, "GET") || !strcmp(v->p->met, "HEAD") || !strcmp(v->p->met, "POST");
    if (!simple && !(m && ((*m == '*' && !v->con) || tiene(m, v->p->met, strlen(v->p->met))))) return; for (const char *p = v->noms.p; p && *p;) { int l = strcspn(p, ","); if (!(k && (tiene(k, p, l) || (*k == '*' && !v->con && !(l == 13 && !strncmp(p, "authorization", 13)))))) return; p += l; if (*p) p++; } q->si = 1; }
static int previa_sigue(void *c) { return ((previa *)c)->v->p->corta; } static int previa_ip(u32 ip, void *c) { return vale(ip, ((previa *)c)->v); }
static int pregunta(viaje *v, const char *u) {
    static struct { u32 c; u64 t; } P[32]; static int k; sb_t b = {0}; sb_f(&b, "%s %s %s %s %d", org, v->p->met, u, v->noms.p ? v->noms.p : "", v->con); u32 cr = z_crc32((const u8 *)b.p, b.n); b.n = 0; for (int i = 0; i < 32; i++) if (P[i].c == cr && P[i].t && z_ms() - P[i].t < 60000) { free(b.p); return 1; }
    sb_f(&b, "User-Agent: " UA "\r\nOrigin: %s\r\nAccess-Control-Request-Method: %s\r\n", v->sucio ? "null" : org, v->p->met); if (v->noms.n) sb_f(&b, "Access-Control-Request-Headers: %s\r\n", v->noms.p);
    previa q = { v, 0 }; zhttp_opt o = { b.p, de_sobra, previa_sigue, &q, 60000, previa_cab, 0, previa_ip }; zhttp_info *inf = malloc(sizeof *inf); if (inf) z_http_ex("OPTIONS", u, 0, 0, 0, &o, 0, 0, inf); free(inf); free(b.p); if (q.si) { P[k].c = cr; P[k].t = z_ms(); k = (k + 1) & 31; } return q.si; }
static void llegan(int st, const char *h, void *c) {
    viaje *v = c; pet *p = v->p; p->st = st; if (v->con) for (const char *l = h; l && *l;) { if (!strncasecmp(l, "set-cookie:", 11)) guarda_galleta(v->d.host, v->d.resto, v->d.tls, l + 11, v->otro, 0); l = strchr(l, '\n'); if (l) l++; }
    p->va = st >= 300 && st < 400 && st != 304 && red_campo(h, "location"); if (p->va) return; int cors = p->modo == 1 && v->cruza; if (cors && !permite(v, h)) { v->mal = 1; v->por = "cors"; return; }
    /* lo que la pagina puede saber de la respuesta: nunca las galletas; y de otro origen, lo que el diga */
    static const char *const S[] = {"cache-control", "content-language", "content-length", "content-type", "expires", "last-modified", "pragma"}; const char *x = cors ? red_campo(h, "access-control-expose-headers") : 0; sb_t b = {0}; const char *l = strchr(h, '\n'); sb_s(&b, "");
    for (l = l ? l + 1 : 0; l && *l;) { int n = strcspn(l, "\r\n"), k = strcspn(l, ":\r\n"), si = strncasecmp(l, "set-cookie", 10) != 0; if (si && cors) { si = x && ((*x == '*' && !v->con) || tiene(x, l, k)); for (int i = 0; i < 7 && !si; i++) si = (int)strlen(S[i]) == k && !strncasecmp(l, S[i], k); } else if (si && v->cruza) si = k == 12 && !strncasecmp(l, "content-type", 12); if (si) { sb_add(&b, l, n); sb_s(&b, "\r\n"); } l = strchr(l, '\n'); if (l) l++; }
    red_deja(p->id, 1, st, b.p, b.n, p->url); free(b.p); }
static int trozo(const char *d, long n, void *c) { viaje *v = c; if (v->p->corta || v->mal) return 1; if (!v->p->va) red_deja(v->p->id, 2, 0, d, n, 0); return 0; }
static void referencia(sb_t *b, const viaje *v) {   /* de donde se viene: a otros, solo el origen; de https a http, nada; y lo que mande Referrer-Policy */
    const char *r = v->p->modo ? url : ref; dire d; if (!r || !r[0] || parte(r, &d) || g_interna || !strcmp(seg_cab, "no-referrer")) return; char o[170]; origen_de(&d, o, 170); if (d.tls && !v->d.tls) return; int igual = !strcmp(o, v->o); if (!igual && !strcmp(seg_cab, "same-origin")) return;
    if (igual && strcmp(seg_cab, "origin") && strcmp(seg_cab, "strict-origin")) { char *u = limpia(&d); if (u) sb_f(b, "Referer: %s\r\n", u); free(u); } else sb_f(b, "Referer: %s/\r\n", o); }
void pag_pide(pet *p) {
    viaje v; memset(&v, 0, sizeof v); v.p = p; int e = 0; zhttp_info *inf = malloc(sizeof *inf); char *mias = cribadas(p->cab, &v); const char *ini = p->modo ? org : de;
    if (inf && (!strcasecmp(p->met, "CONNECT") || !strncasecmp(p->met, "TRAC", 4) || strspn(p->met, "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-") != strlen(p->met) || !p->met[0])) v.por = "metodo";
    for (p->hop = 0; inf && !v.por && !p->corta; p->hop++) {
        if (p->hop > 20) { e = -40; break; } if (parte(p->url, &v.d) || v.d.ws) { v.por = "direccion"; break; } if (g_interna) { v.por = "interna"; break; } if (puerto_malo(v.d.puerto)) { v.por = "puerto"; break; }
        if (p->modo && !strncmp(org, "https:", 6) && !v.d.tls) { v.d.tls = 1; if (v.d.puerto == 80) v.d.puerto = 443; }   /* en una pagina segura, todo por https */
        origen_de(&v.d, v.o, 170); z_sitio(v.d.host, v.s, 130); if ((p->modo || opc & O_MARCO) && strcmp(v.s, sitio) && opc & O_RASTREO && rastrea(v.d.host)) { red_deja(-2, 9, 0, v.d.host, strlen(v.d.host), 0); v.por = "rastreador"; break; }
        v.cruza = p->modo && (v.sucio || strcmp(v.o, org)); if (p->modo == 3 && v.cruza) { v.por = "origen"; break; }
        if (p->modo) v.otro = strcmp(v.s, mio) != 0; else { dire x; char s[130]; v.otro = (ini[0] && (parte(ini, &x) || strcmp(z_sitio(x.host, s, 130), v.s))) || (opc & O_MARCO && strcmp(v.s, sitio)); }
        v.con = p->modo == 0 ? 1 : p->cred == 2 ? p->modo == 1 || !v.cruza : p->cred == 1 && !v.cruza; if (opc & O_SIN_TERCEROS && strcmp(v.s, sitio)) v.con = 0; char *u = limpia(&v.d); if (!u) { v.por = "larga"; break; }
        int get = !strcmp(p->met, "GET") || !strcmp(p->met, "HEAD"); if (p->modo == 1 && v.cruza && (!v.simple || (!get && strcmp(p->met, "POST"))) && !pregunta(&v, u)) { free(u); if (!v.por) v.por = "cors"; break; }
        sb_t b = {0}; sb_s(&b, "User-Agent: " UA "\r\n"); if (!p->modo) sb_s(&b, "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\nUpgrade-Insecure-Requests: 1\r\n"); sb_s(&b, mias);
        if (ini[0] && ((p->modo == 1 && v.cruza) || !get)) sb_f(&b, "Origin: %s\r\n", v.sucio ? "null" : ini); referencia(&b, &v); if (opc & O_RASTREO) sb_s(&b, "Sec-GPC: 1\r\n");
        if (v.d.tls) { static const char *const M[] = {"navigate", "cors", "no-cors", "same-origin", "no-cors"}; sb_f(&b, "Sec-Fetch-Site: %s\r\nSec-Fetch-Mode: %s\r\n", !ini[0] ? "none" : v.otro ? "cross-site" : strcmp(ini, v.o) ? "same-site" : "same-origin", M[p->modo % 5]); if (!p->modo) sb_f(&b, "Sec-Fetch-Dest: %s\r\n", opc & O_MARCO ? "iframe" : "document"); }
        if (v.con) { sb_t g = {0}; lleva(&g, v.d.host, v.d.resto, v.d.tls, v.otro, !p->modo && get && !(opc & O_MARCO), 0); if (g.n) sb_f(&b, "Cookie: %s\r\n", g.p); free(g.p); }
        zhttp_opt o = { b.p, trozo, sigue, &v, 120000, llegan, 1, vale }; e = z_http_ex(p->met, u, p->b ? p->b : get ? 0 : "", p->n, 0, &o, 0, 0, inf); free(b.p); free(u); if (v.por || e || !p->va || p->corta) break;
        /* a otro sitio */
        if (p->redir) { v.por = "redireccion"; break; } char *n = malloc(5200); if (!n) break; char *yo = strdup(p->url), *al = strchr(yo, '#'); if (al) *al = 0; red_une(yo, inf->donde, n, 5000); free(yo); dire x; char s[130], no[170]; if (parte(n, &x) || x.ws) { free(n); v.por = "direccion"; break; } z_sitio(x.host, s, 130); origen_de(&x, no, 170);
        int cambia = p->st == 303 ? !get : (p->st == 301 || p->st == 302) && !strcmp(p->met, "POST"); if (cambia) { free(p->met); p->met = strdup("GET"); free(p->b); p->b = 0; p->n = 0; red_quita(mias, "content-type"); }
        if (!p->modo && strcmp(s, mio)) { red_deja(p->id, 8, p->st, n, strlen(n), p->met); free(n); free(mias); free(v.noms.p); free(inf); return; }   /* el documento es de otro sitio: lo abre otro proceso, con los datos de ese */
        if (strcmp(no, v.o)) { red_quita(mias, "authorization"); if (v.cruza) v.sucio = 1; } free(p->url); p->url = strdup(n); free(n); }
    if (!p->corta) { if (v.por && !v.mal) red_deja(p->id, 4, -1, v.por, strlen(v.por), p->url); else if (v.mal) red_deja(p->id, 4, -1, "cors", 4, p->url); else if (e) { const char *t = e == -1004 && inf->err[0] ? inf->err : z_http_err(e); red_deja(p->id, 4, e, t, strlen(t), p->url); } else red_deja(p->id, 3, 0, "", 0, 0); }
    free(mias); free(v.noms.p); free(inf); }
/* ---------- WebSocket ---------- */
int pag_ws(const char *u) { dire d; char s[130]; if (g_interna || parte(u, &d) || !d.ws || puerto_malo(d.puerto)) return 0; if (!d.tls && !strncmp(org, "https:", 6)) return 0; if (strcmp(z_sitio(d.host, s, 130), sitio) && opc & O_RASTREO && rastrea(d.host)) { red_deja(-2, 9, 0, d.host, strlen(d.host), 0); return 0; } return 1; }
void pag_ws_cab(sb_t *r, const char *host, const char *ruta, int tls) { char s[130]; sb_f(r, "Origin: %s\r\nUser-Agent: " UA "\r\n", org); z_sitio(host, s, 130); if (opc & O_SIN_TERCEROS && strcmp(s, sitio)) return; sb_t g = {0}; lleva(&g, host, ruta, tls, strcmp(s, mio) != 0, 0, 0); if (g.n) sb_f(r, "Cookie: %s\r\n", g.p); free(g.p); }
/* ---------- recados con la ventana ---------- */
static void manda(int id, int tipo, u32 key, u32 ch) { zevent e = {tipo, 0, 0, 0, key, ch, 0, 0}; z_dentro(0, id, &e, 0); }
void pag_di(const char *linea, const void *b, long n) { char p[96]; u32 s = ++num_recado; snprintf(p, 96, "/rd/tmp/N%s-P%u", g_clave, s); sb_t t = {0}; sb_s(&t, g_clave); sb_s(&t, "\t"); for (const char *q = linea; *q; q++) sb_add(&t, *q == '\n' || *q == '\r' ? " " : q, 1); sb_s(&t, "\n"); if (b && n > 0) sb_add(&t, b, n); if (!z_writefile(p, t.p, t.n)) manda(g_madre, EV_DENTRO, NAVEGA, s); free(t.p); }
void pag_sube(const char *b, long n) { char p[96]; u32 s = ++num_recado; snprintf(p, 96, "/rd/tmp/N%s-P%u", g_clave, s); if (!z_writefile(p, b, n)) manda(g_madre, EV_DENTRO, NAVEGA, s); }   /* lo de un marco, tal cual */
static void dif(const char *f, ...) { sb_t b = {0}; va_list l; va_start(l, f); sb_s(&b, ""); int n = vsnprintf(0, 0, f, l); va_end(l); char *t = malloc(n + 1); va_start(l, f); vsnprintf(t, n + 1, f, l); va_end(l); pag_di(t, 0, 0); free(t); free(b.p); }
static char *pegado; static long pegado_n; static u64 pegado_t; static int pegado_img;
/* un recado de la ventana (o de la pagina de fuera, si esto es un marco): "clave<TAB>orden<TAB>..." y, detras de la linea, lo que lleve */
void pag_recado(u32 num) { char p[96]; snprintf(p, 96, "/rd/tmp/N%s-V%u", g_clave, num); long n; char *b = z_readfile(p, &n); z_unlink(p); if (!b) return; char *l = strchr(b, '\n'); if (!l) { free(b); return; } *l++ = 0; long m = n - (l - b); char *o = strchr(b, '\t'); if (!o) { free(b); return; } o++;
    if (strncmp(b, g_clave, strlen(g_clave)) || b[strlen(g_clave)] != '\t') { marco_pasa(b, l, m); free(b); return; }
    if (!strncmp(o, "pega", 4)) { if (marco_pasa_foco(o, l, m)) { free(b); return; } free(pegado); pegado = malloc(m + 1); memcpy(pegado, l, m); pegado[m] = 0; pegado_n = m; pegado_t = z_ms(); pegado_img = !strcmp(o, "pegaimagen"); free(b); return; }
    if (JS) { cbv v[2]; u8 *q; v[0] = cb_mkstr(JS, o); v[1] = cb_bytes_new(JS, -1, m, &q); if (v[1] != CB_EMPTY) { memcpy(q, l, m); ap_llama("ventana", 2, v); } } free(b); }
/* pregunta a la ventana y espera. Mientras, lo que llegue se guarda para luego. 1 si dice que si; en *resp, lo que conteste (hay que soltarlo) */
static zevent cola[128]; static int cola_n, espero;
int pag_evento(zevent *e, int ms) { if (cola_n && !espero) { *e = cola[0]; memmove(cola, cola + 1, --cola_n * sizeof *cola); return 1; } return z_event(e, ms); }
int pag_consulta(const char *linea, const void *b, long n, char **resp, long *rn) {
    *resp = 0; *rn = 0; pag_di(linea, b, n); espero++; int r = -1; u64 vista = z_ms(); while (r < 0) { zevent e; if (!z_event(&e, 500)) { zwininfo i; if (z_ms() - vista > 3000) { vista = z_ms(); if (zw_info(W->id, &i)) { g_fin = 1; r = 0; } } continue; }
        if (e.type == EV_CLOSE) { g_fin = 1; r = 0; break; } if (e.type == EV_MOVE || (e.type == EV_DENTRO && e.key == 0)) continue;
        if (e.type == EV_DENTRO && e.key == NAVEGA && !e.x) { char p[96]; snprintf(p, 96, "/rd/tmp/N%s-V%u", g_clave, e.ch); long m; char *t = z_readfile(p, &m), *l = t ? strchr(t, '\n') : 0; int k = strlen(g_clave); if (l && !strncmp(t, g_clave, k) && !strncmp(t + k, "\tcontesta\t", 10)) { z_unlink(p); r = atoi(t + k + 10); *rn = m - (++l - t); *resp = malloc(*rn + 1); memcpy(*resp, l, *rn); (*resp)[*rn] = 0; free(t); break; } free(t); }
        if (cola_n < 128) cola[cola_n++] = e; }
    espero--; if (!*resp) *resp = strdup(""); return r; }
int pag_cuadro(const char *msg, const char *si, const char *no, char *buf, int cap) { sb_t b = {0}; char *t, l[80]; long n; snprintf(l, 80, "cuadro\t%s\t%s\t%d", si, no ? no : "", buf != 0); sb_s(&b, msg); if (buf) { sb_add(&b, "\0", 1); sb_s(&b, buf); } int r = pag_consulta(l, b.p, b.n, &t, &n); if (r == 1 && buf) strncpy0(buf, t, cap); free(t); free(b.p); return r == 1; }
/* lo que dejan los hilos para el programa y no para JavaScript */
void pag_red(rmsg *m) { if (m->que == 9) dif("bloqueado\t%s", m->b); }
/* ---------- el pedido y el documento ---------- */
static char *copia_de(const char *s) { return strdup(s ? s : ""); }
int pagina_abierta(const char *a, int *w, int *h) {
    char *t = strdup(a), *f[7], *p = t; int n = 0; while (n < 7) { f[n++] = p; p = strchr(p, '\t'); if (!p) break; *p++ = 0; } if (n < 7) return -1; g_pagina = 1; strncpy0(carpeta, f[0], 96); strncpy0(g_clave, f[1], 48); g_madre = atoi(f[2]); *w = atoi(f[3]); *h = atoi(f[4]); g_au = atoi(f[5]) / 100.0f; g_hondo = atoi(f[6]); free(t); if (g_madre <= 0 || g_au < 0.2f) return -1;
    char r[96]; long m; snprintf(r, 96, "/rd/tmp/N%s.PED", g_clave); char *b = z_readfile(r, &m); z_unlink(r); if (!b) return -1; url = ref = de = base = tit = met = tipo = 0;
    for (p = b; *p && *p != '\n';) { char *e = strchr(p, '\n'), *v = strchr(p, '\t'); if (!e) return -1; *e = 0; if (v && v < e) { *v++ = 0;
#define EN(k) else if (!strcmp(p, k))
            if (!strcmp(p, "url")) url = copia_de(v); EN("ref") ref = copia_de(v); EN("de") de = copia_de(v); EN("base") base = copia_de(v); EN("tit") tit = copia_de(v); EN("met") met = copia_de(v); EN("tipo") tipo = copia_de(v); EN("zona") strncpy0(zona, v, 48); EN("sitio") strncpy0(sitio, v, 130); EN("arriba") strncpy0(org_arriba, v, 170);
            EN("opc") opc = atoi(v); EN("san") san = atoi(v); EN("hist") hist = atoi(v); EN("ses") ses = atoi(v); EN("pest") pest = atoi(v); EN("pos") pos_y = atoi(v); EN("perm") perm = atoi(v); EN("desfase") desfase = strtol(v, 0, 10); } p = e + 1; }
#undef EN
    if (*p == '\n') p++; cuerpo_n = m - (p - b); cuerpo = malloc(cuerpo_n + 1); memcpy(cuerpo, p, cuerpo_n); cuerpo[cuerpo_n] = 0; free(b); if (!url) return -1; if (!ref) ref = copia_de(0); if (!de) de = copia_de(0); if (!base) base = copia_de(0); if (!tit) tit = copia_de(0); if (!met) met = strdup("GET");
    g_interna = opc & O_INTERNA && !(opc & O_MARCO); g_callada = (opc & O_PRIVADA) != 0; g_sin_guiones = (opc & O_SIN_GUIONES && !g_interna) || san & S_GUIONES; if (opc & O_RASTREO) rastros = z_readfile("/rd/res/rastreadores.txt", 0); g_dat[0] = 0; strcpy(org, "null"); strncpy0(g_nom, "Flamboyán", 64); return 0; }
static void situa(const char *u) {   /* ya se sabe de quien es el documento */
    dire d; if (parte(u, &d) || g_interna) { strncpy0(mio, sitio, 130); return; } z_sitio(d.host, mio, 130); if (!(opc & O_MARCO)) strcpy(sitio, mio); strncpy0(g_nom, d.host, 64); if (san & S_ORIGEN) return; origen_de(&d, org, 170); if (!(opc & O_MARCO)) strcpy(org_arriba, org); char h[13]; huella(org, h); snprintf(g_dat, sizeof g_dat, "%s/O%s", carpeta, h); }
static void esc(sb_t *b, const char *s, long n) { for (long i = 0; i < n; i++) if (s[i] == '<') sb_s(b, "&lt;"); else if (s[i] == '&') sb_s(b, "&amp;"); else if (s[i] == '"') sb_s(b, "&quot;"); else sb_add(b, s + i, 1); }
static void b64(sb_t *b, const u8 *d, long n) { static const char T[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; char o[4096]; int k = 0; for (long i = 0; i < n; i += 3) { u32 v = d[i] << 16 | (i + 1 < n ? d[i + 1] << 8 : 0) | (i + 2 < n ? d[i + 2] : 0); o[k++] = T[v >> 18]; o[k++] = T[v >> 12 & 63]; o[k++] = i + 1 < n ? T[v >> 6 & 63] : '='; o[k++] = i + 2 < n ? T[v & 63] : '='; if (k > 4090) { sb_add(b, o, k); k = 0; } } sb_add(b, o, k); }
static const char *corto(const char *u, char *o, int cap) { const char *q = u + strcspn(u, "?#"), *p = q; while (p > u && p[-1] != '/') p--; int n = MIN((int)(q - p), cap - 1), k = 0; for (int i = 0; i < n; i++) if (p[i] == '%' && i + 2 < n) { char h[3] = {p[i + 1], p[i + 2], 0}; int c = (int)strtol(h, 0, 16); o[k++] = c >= 32 && c != '/' && c != 127 ? (char)c : '_'; i += 2; } else o[k++] = p[i]; o[k] = 0; return o; }
/* lo que no es HTML y se puede ensenar: un texto o una imagen, envuelto en una pagina */
static char *envuelve(const char *t, char *b, long *n) {
    sb_t o = {0}; char nom[200]; corto(url, nom, 200); sb_s(&o, "<!doctype html><meta charset=utf-8><title>"); esc(&o, nom, strlen(nom)); sb_s(&o, "</title>");
    if (!strncmp(t, "image/", 6)) { sb_f(&o, "<style>html,body{height:100%%;margin:0}body{display:flex;align-items:center;justify-content:center;background:#1c1917}img{max-width:100%%;max-height:100%%;background:repeating-conic-gradient(#e7e5e4 0 25%%,#fff 0 50%%) 0 0/20px 20px}img.g{max-width:none;max-height:none}</style><img alt=\"\" onclick=\"this.classList.toggle('g')\" src=\"data:%s;base64,", t); b64(&o, (u8 *)b, *n); sb_s(&o, "\">"); free(b); }
    else if (!strncmp(t, "audio/", 6)) { sb_s(&o, "<style>html,body{height:100%;margin:0}body{display:flex;align-items:center;justify-content:center;background:#1c1917}</style><audio controls autoplay src=\"data:audio/mpeg;base64,"); b64(&o, (u8 *)b, *n); sb_s(&o, "\"></audio>"); free(b); }
    else { b = a_utf8((u8 *)b, n); sb_s(&o, "<style>:root{color-scheme:light dark}body{margin:14px;font:14px/1.45 monospace}pre{white-space:pre-wrap;overflow-wrap:anywhere;margin:0}</style><pre>"); esc(&o, b, *n); sb_s(&o, "</pre>"); free(b); }
    *n = o.n; return o.p; }
static int empieza_por(const char *t, const char *l) { while (*l) { int k = strcspn(l, " "); if (!strncmp(t, l, k)) return 1; l += k; if (*l) l++; } return 0; }
/* 0: HTML, 1: se puede envolver, 2: a Descargas */
static int que_es(const char *t, const char *b, long n) { if (empieza_por(t, "text/html application/xhtml")) return 0; if (empieza_por(t, "image/png image/jpeg image/gif image/webp image/bmp image/svg image/x-icon image/vnd.microsoft.icon audio/mpeg audio/wav audio/x-wav text/ application/json application/javascript application/xml application/ld+json application/manifest+json")) return 1;
    if (t[0] && strncmp(t, "application/x-unknown", 21)) return 2; if (!b) return 1; long i = 0; while (i < n && (u8)b[i] <= 32) i++; if (i < n && b[i] == '<') return 0; for (i = 0; i < n && i < 1000; i++) if ((u8)b[i] < 9) return 2; return 1; }
static char *cabecera(const char *h, const char *k) { const char *v = red_campo(h, k); if (!v) return strdup(""); int n = strcspn(v, "\r\n"); char *o = malloc(n + 1); memcpy(o, v, n); o[n] = 0; return o; }
/* si el que contesta no quiere verse dentro de otra pagina */
static int no_dentro(const char *h) {
    int no = 0; char *c = cabecera(h, "content-security-policy"), *a = strstr(c, "frame-ancestors"); if (a) { a += 15; int l = strcspn(a, ";,"); a[l] = 0; no = 1; char *g = strdup(org_arriba), *q = strstr(g, "://"); q = q ? q + 3 : g; for (char *p = a; *p && no;) { while (*p == ' ') p++; int k = strcspn(p, " "); if (!k) break; char z = p[k]; p[k] = 0; if (!strcmp(p, "*") || !strcmp(p, org_arriba)) no = 0; else if (!strcmp(p, "'self'")) no = strcmp(org, org_arriba) != 0; else { char *s = strstr(p, "://"); s = s ? s + 3 : p; if (!strncmp(s, "*.", 2) ? cuelga(q, s + 2) && strcmp(q, s + 2) : !strcmp(s, q)) no = 0; } p[k] = z; p += k; } free(g); }
    else { char *x = cabecera(h, "x-frame-options"); if (!strncasecmp(x, "deny", 4)) no = 1; else if (!strncasecmp(x, "sameorigin", 10)) no = strcmp(org, org_arriba) != 0; free(x); } free(c); return no; }
static char *nombre_de(const char *disp) {   /* el nombre que propone Content-Disposition, o el de la direccion */
    static char o[200]; const char *p = strstr(disp, "filename*="); int k = 0; if (p && (p = strchr(p, '\'')) && (p = strchr(p + 1, '\''))) { for (p++; *p && *p != ';' && k < 199; p++) if (*p == '%' && p[1] && p[2]) { char h[3] = {p[1], p[2], 0}; o[k++] = (char)strtol(h, 0, 16); p += 2; } else o[k++] = *p; }
    else if ((p = strstr(disp, "filename="))) { p += 9; int c = *p == '"'; if (c) p++; while (*p && *p != (c ? '"' : ';') && k < 199) o[k++] = *p++; } o[k] = 0; for (char *q = o; *q; q++) if ((u8)*q < 32 || *q == '/' || *q == '\\' || *q == '\t') *q = '_'; if (!k) corto(url, o, 200); return o; }
static void a_descargas(const char *u, const char *nom) { dire d; sb_t g = {0}, b = {0}; char s[130]; if (parte(u, &d) || d.ws) return; z_sitio(d.host, s, 130); lleva(&g, d.host, d.resto, d.tls, strcmp(s, mio) != 0, 1, 0); char *l = limpia(&d); if (l) { sb_f(&b, "baja\t%s\t%s\t%s\t", l, nom, strncmp(url, "http", 4) ? "" : url); sb_s(&b, g.p ? g.p : ""); pag_di(b.p, 0, 0); } free(l); free(b.p); free(g.p); }
static void candado(int certificado) { dif("candado\t%d\t%s\t%s", strncmp(org, "https:", 6) ? 0 : certificado ? 2 : 1, publica ? "" : "casa", url); }
static char *no_se_puede(const char *por, long *n) { sb_t b = {0}; sb_f(&b, "<!doctype html><meta charset=utf-8><style>body{margin:0;height:100vh;display:flex;align-items:center;justify-content:center;text-align:center;font:14px sans-serif;background:#fff7ed;color:#9a3412;padding:12px;box-sizing:border-box}</style><div>%s</div>", por); *n = b.n; return b.p; }
int pagina_trae(char **html, long *n, void (*antes)(void)) {
    if (opc & O_HTML) { *html = cuerpo; *n = cuerpo_n; if (!g_interna) { strncpy0(mio, sitio, 130); if (base[0] && !(san & S_ORIGEN)) { dire d; if (!parte(base, &d)) strncpy0(g_nom, d.host, 64); } } antes(); return 0; }
    dire d; if (parte(url, &d) || d.ws) { dif("error\t-22\t%s\tdireccion", url); return -1; } if (opc & O_CERTIFICADO) z_https_allow(d.host); situa(url); g_dat[0] = 0; char *alm = strchr(url, '#'), *frag = alm ? strdup(alm) : strdup("");
    sb_t cab = {0}; sb_s(&cab, ""); if (tipo && tipo[0]) sb_f(&cab, "Content-Type: %s\r\n", tipo); z_http_raices(); red_pide_de(-1, met, url, cab.p, cuerpo_n || strcmp(met, "GET") ? cuerpo : 0, cuerpo_n, 0, 2, 0); dif("pide"); antes();
    sb_t b = {0}; char *h = 0, *ti = 0, *disp = 0; int st = 0, clase = 0; long total = 0; u64 dicho = 0;
    for (;;) { rmsg *m; while ((m = red_saca())) { int q = m->que; if (m->id != -1) { pag_red(m); red_libera(m); continue; }
            if (q == 1) { st = m->st; free(url); sb_t u = {0}; sb_s(&u, m->c); if (!strchr(u.p, '#')) sb_s(&u, frag); url = u.p; free(h); h = strdup(m->b); situa(url); ti = cabecera(h, "content-type"); for (char *x = ti; *x; x++) *x = *x == ';' ? 0 : (char)tolower(*x); disp = cabecera(h, "content-disposition"); char *t = cabecera(h, "content-length"); total = strtol(t, 0, 10); free(t); t = cabecera(h, "referrer-policy"); strncpy0(seg_cab, t, 24); free(t);
                if (st == 204 || st == 205) { dif("nada"); return -1; } if (opc & O_MARCO && no_dentro(h)) { red_corta(-1); *html = no_se_puede(_("Esta página no deja que otras la enseñen dentro."), n); return 0; }
                clase = !strncasecmp(disp, "attachment", 10) ? 2 : que_es(ti, 0, 0); if (clase == 2 && !strcmp(met, "GET")) { red_corta(-1); a_descargas(url, nombre_de(disp)); return -1; } }
            else if (q == 2) { sb_add(&b, m->b, m->n); if (b.n > 200l << 20) { red_corta(-1); dif("error\t-12\t%s\t%s", url, "memoria"); return -1; } if (z_ms() - dicho > 150) { dicho = z_ms(); dif("trae\t%ld\t%ld", b.n, total); } }
            else if (q == 3) { red_libera(m); if (!b.p) sb_s(&b, ""); if (clase == 2) { char l[260]; snprintf(l, 260, "guarda\t%s", nombre_de(disp)); pag_di(l, b.p, b.n); dif("nada"); return -1; } if (!ti[0]) clase = que_es(ti, b.p, b.n);
                if (!b.n && st >= 400) { if (opc & O_MARCO) *html = no_se_puede("", n); else { dif("error\t%d\t%s\thttp", st, url); return -1; } candado(opc & O_CERTIFICADO); return 0; } candado(opc & O_CERTIFICADO); *n = b.n; *html = clase == 0 ? a_utf8((u8 *)b.p, n) : envuelve(ti[0] ? ti : "text/plain", b.p, n); return 0; }
            else if (q == 8) { dif("ve\t%s\t%s\t%s\t\t%s\t\t0\t1\t0\t%d", m->b, m->c, opc & O_MARCO ? "_marco" : "_self", ref, publica << 1); red_libera(m); return -1; }
            else if (q == 4) { if (opc & O_PRUEBA_HTTPS && !strncmp(url, "https://", 8)) { opc &= ~O_PRUEBA_HTTPS; sb_t u = {0}; sb_s(&u, "http://"); sb_s(&u, url + 8); free(url); url = u.p; situa(url); g_dat[0] = 0; red_pide_de(-1, met, url, cab.p, 0, 0, 0, 2, 0); }   /* se escribio sin http: primero por https, y si no contesta, por http */
                else if (opc & O_MARCO) { char t[300]; snprintf(t, 300, "%s<br><small>%s</small>", strcmp(m->b, "rastreador") ? _("No se puede abrir esta parte de la página.") : _("Flamboyán ha bloqueado un rastreador."), d.host); *html = no_se_puede(t, n); red_libera(m); return 0; } else { dif("error\t%d\t%s\t%s", m->st, url, m->b); return -1; } }
            red_libera(m); }
        zevent e; if (z_event(&e, 6)) { if (e.type == EV_CLOSE) return -1; if (e.type == EV_DENTRO && e.win == (u32)W->id) marco_suceso(&e); else if (e.type == EV_RESIZE && e.win == (u32)W->id) zw_resized(W, e.x, e.y); } } }
void pagina_lista(void) { cbv v = CB_UNDEF; ap_llama("pagina", 1, &v); }
/* escribe el pedido de un marco y lo lanza. Los de otro sitio llevan su propia carpeta */
int pag_marco(char *k, const char *u, int html, const void *cu, long n, const char *me, const char *ty, const char *quien, int s, int w, int h) {
    static const char A[] = "abcdefghijklmnopqrstuvwxyz234567"; u8 r[8]; zc_random(r, 8); int l = strlen(g_clave); if (l > 38) return 0; strcpy(k, g_clave); for (int i = 0; i < 8; i++) k[l + i] = A[r[i] & 31]; k[l + 8] = 0; char c[96], st[130], p[96]; strncpy0(c, carpeta, 96); dire d; if (!html) { if (parte(u, &d) || d.ws) return 0; z_sitio(d.host, st, 130); if (strcmp(st, mio)) { char x[13]; if (strlen(c) > 80) return 0; huella(st, x); snprintf(c + strlen(c), 96 - strlen(c), "-F%s", x); } }
    sb_t b = {0}; sb_f(&b, "met\t%s\ntipo\t%s\nurl\t%s\nref\t%s\nde\t%s\nbase\t%s\nzona\t%s\nsitio\t%s\narriba\t%s\nopc\t%d\nsan\t%d\nses\t%d\npest\t%d\ndesfase\t%ld\nperm\t%d\n\n", me && me[0] ? me : "GET", ty ? ty : "", html ? "about:srcdoc" : u, strncmp(url, "http", 4) ? "" : url, quien && quien[0] ? quien : org, strncmp(url, "http", 4) ? base : url, zona, sitio, org_arriba, (opc & (O_RASTREO | O_PRIVADA | O_SIN_GUIONES | O_SIN_TERCEROS)) | O_MARCO | (publica ? O_DE_FUERA : 0) | (html ? O_HTML : 0), s, ses, pest, desfase, perm & 0x70 ? perm & 0x70 : 0);
    if (cu && n > 0) sb_add(&b, cu, n); snprintf(p, 96, "/rd/tmp/N%s.PED", k); int e = z_writefile(p, b.p, b.n); free(b.p); if (e) return 0; char a[400]; snprintf(a, 400, "pagina\t%s\t%s\t%d\t%d\t%d\t%d\t%d", c, k, W->id, w, h, (int)(g_au * 100 + 0.5f), g_hondo + 1); int pid = z_spawn("/rd/bin/corola", a); if (pid <= 0) z_unlink(p); return pid; }
/* ---------- lo que pide JavaScript ---------- */
#define A(i) ((i) < argc ? a[i] : CB_UNDEF)
#define ES(x) !strcmp(q, x)
static char *texto(cbv v) { long n = 0; const char *s = v == CB_UNDEF || v == CB_NULL ? "" : ap_txt(v, &n); return strdup(s ? s : ""); }
static cbv lista(int n, const cbv *v) { cb_obj *o = cb_new_array(JS, 0); for (int i = 0; i < n; i++) cb_arr_push(JS, o, v[i]); return cb_objv(o); }
static double num(cbv v) { double d = cb_isnum(v) ? cb_d(v) : 0; return d == d ? d : 0; }
static int gesto(void) { return g_gesto && z_ms() - g_gesto < 5000; }
/* camara, microfono y avisos: lo pregunta la ventana y lo recuerda ella, donde la pagina no llega. perm: lo que ya se dijo (bit n si, bit n+4 no) */
static int permiso_de(const char *n, int pregunta) { int k = !strcmp(n, "camara") ? 0 : !strcmp(n, "micro") ? 1 : 2; if (perm >> k & 1) return 1; if (perm >> (k + 4) & 1 || !pregunta || !strcmp(org, "null") || (strncmp(org, "https:", 6) && publica)) return 0; if (!gesto() && k < 2) return 0;
    char l[60], *t; long m; snprintf(l, 60, "permiso\t%s", n); int si = pag_consulta(l, 0, 0, &t, &m) == 1; free(t); perm |= 1 << (si ? k : k + 4); return si; }
static int suyo(const char *r) { char p[96]; int l = snprintf(p, 96, "/rd/tmp/N%s-F", g_clave); return !strncmp(r, p, l) && !strchr(r + l, '/'); }
/* 1 si se ha contestado aqui (en *r); 0 si sigue sis.c con lo de siempre. Lo que no este en la lista de abajo, a una pagina no se le hace */
int pag_sis(const char *q, int argc, cbv *a, cbv *r) {
    static const char SI[] = " marcoRaton marcoMide marcoMapa marcoCierra marcoRueda marcoFoco marcoDi madre sinGuiones corta wsManda wsCierra dato ponDato datoMalo pantalla comprime descomprime cripto camaraPinta camaraCierra microLee microCierra grabaCuadro grabaSon grabaAbre grabaSaca descifraAudio idioma nucleos enLinea hz despierto mandos mide arrastre reemplaza ";
    char t[44]; *r = CB_NULL; snprintf(t, 44, " %s ", q); if (strstr(SI, t)) { if (!strcmp(q, "ponDato") || !strcmp(q, "dato") || !strcmp(q, "datoMalo")) { if (!g_dat[0]) return 1; u64 m = 0; if (argc > 1) cb_bytes(a[1], &m); if (m > 32u << 20) { *r = CB_FALSE; return 1; } } return 0; }
    if (ES("pagina")) { cbv v[14] = { cb_mkstr(JS, url), cb_mkstr(JS, strncmp(ref, "http", 4) ? "" : ref), cb_bool(g_interna), cb_mkstr(JS, org), cb_mkstr(JS, base), cb_num(hist), cb_num(pest), cb_num(san), cb_bool(opc & O_MARCO), cb_mkstr(JS, org_arriba), cb_num(pos_y), cb_bool(opc & O_PRIVADA), cb_mkstr(JS, UA), cb_mkstr(JS, tit) }; *r = lista(14, v); return 1; }
    if (ES("tapa")) { g_tapada = cb_truthy(A(0)); return 1; }   /* faltan hojas de estilo: aun no se pinta */
    if (ES("di")) { char *l = texto(A(0)); u64 m = 0; u8 *b = argc > 1 ? cb_bytes(a[1], &m) : 0; static int libres = 3; int no = 0; if (!strncmp(l, "copia", 5)) no = !gesto(); else if (!strncmp(l, "guarda\t", 7) || !strncmp(l, "muestra\t", 8) || !strncmp(l, "imprime", 7)) no = !gesto() && --libres < 0; else if (!strncmp(l, "baja\t", 5) || !strncmp(l, "ve\t", 3) || !strncmp(l, "candado", 7) || !strncmp(l, "error", 5) || !strncmp(l, "bloqueado", 9) || !strncmp(l, "cuadro", 6) || !strncmp(l, "elige", 5) || !strncmp(l, "permiso", 7)) no = 1; if (!no) pag_di(l, b, (long)m); free(l); *r = cb_bool(!no); return 1; }
    if (ES("ve")) {   /* direccion, metodo, destino, tipo del cuerpo, cuerpo, reemplaza, en segundo plano */
        char *u = texto(A(0)), *m = texto(A(1)), *d = texto(A(2)), *ty = texto(A(3)); u64 n = 0; u8 *b = argc > 4 ? cb_bytes(a[4], &n) : 0; int g = gesto(), nueva = !strcmp(d, "_blank"), si = 1; dire x; if (strcmp(d, "_self") && strcmp(d, "_top") && strcmp(d, "_parent")) { nueva = 1; } if (nueva && (!g || san & S_VENTANAS)) si = 0; if (opc & O_MARCO && !nueva && strcmp(d, "_self") && (!g || san & S_ARRIBA)) si = 0;
        if (strncasecmp(u, "flamboyan:", 10) ? parte(u, &x) || x.ws : !g_interna) si = 0; for (char *p = u; *p; p++) if ((u8)*p < 32) si = 0;
        if (si) { sb_t s = {0}; sb_f(&s, "ve\t%s\t%s\t%s\t%s\t%s\t%s\t%d\t%d\t%d\t%d", u, !strcasecmp(m, "POST") ? "POST" : "GET", nueva ? "_blank" : opc & O_MARCO && !strcmp(d, "_self") ? "_marco" : "_self", ty, strncmp(url, "http", 4) || !strcmp(seg_cab, "no-referrer") ? "" : url, org, (int)num(A(5)) != 0, 0, (int)num(A(6)) != 0, g | publica << 1); pag_di(s.p, b, (long)n); free(s.p); if (nueva) g_gesto = 0; }
        free(u); free(m); free(d); free(ty); *r = cb_bool(si); return 1; }
    if (ES("bajaUrl")) { char *u = texto(A(0)), *n = texto(A(1)); for (char *p = n; *p; p++) if ((u8)*p < 32 || *p == '/' || *p == '\\') *p = '_'; char c[200]; if (gesto()) a_descargas(u, n[0] ? n : corto(u, c, 200)); free(u); free(n); *r = CB_TRUE; return 1; }
    if (ES("galletas")) { dire d; *r = cb_mkstr(JS, ""); if (!strcmp(org, "null") || parte(url, &d)) return 1; int otro = opc & O_MARCO && strcmp(mio, sitio); if (argc > 0 && a[0] != CB_UNDEF) { char *t = texto(a[0]); guarda_galleta(d.host, d.resto, d.tls, t, otro, 1); free(t); return 1; } sb_t o = {0}; lleva(&o, d.host, d.resto, d.tls, otro, 0, 1); if (o.n) *r = cb_str_utf8(JS, o.p, o.n); free(o.p); return 1; }
    if (ES("direccion")) { char *u = texto(A(0)); dire d; char o[170]; if (!parte(u, &d)) { origen_de(&d, o, 170); if (!strcmp(o, org) || (!strcmp(org, "null") && !strcmp(u, url))) { free(url); url = strdup(u); } } free(u); return 1; }   /* pushState: la direccion cambia, el origen no */
    if (ES("pide")) { char *m = texto(A(1)), *u = texto(A(2)), *c = texto(A(3)); u64 n = 0; u8 *b = cb_bytes(A(4), &n); *r = cb_bool(red_pide_de((int)num(A(0)), m, u, c, b, (long)n, MAX(1, MIN(4, (int)num(A(5)))), (int)num(A(6)) % 3, (int)num(A(7)) % 3)); free(m); free(u); free(c); return 1; }
    if (ES("wsAbre")) { char *u = texto(A(1)), *p = texto(A(2)); for (char *s = p; *s; s++) if ((u8)*s < 32 || (u8)*s >= 127) *s = 0; *r = cb_bool(pag_ws(u) && red_ws((int)num(A(0)), u, p)); free(u); free(p); return 1; }
    if (ES("marcoAbre")) { u64 n = 0; char *u = A(0) == CB_NULL ? 0 : texto(A(0)); u8 *b = cb_bytes(A(1), &n); *r = cb_num(u || b ? marco_abre_pagina(u ? u : "", b, (long)n, (float)num(A(2)), (float)num(A(3)), (int)num(A(4)) | (san & ~S_ORIGEN)) : 0); free(u); return 1; }
    if (ES("titulo")) { char *s = texto(A(0)); if (opc & O_MARCO) marco_cargado(); else { sb_t b = {0}; sb_s(&b, "titulo\t"); for (char *p = s; *p; p++) if (*p == '\t') *p = ' '; sb_add(&b, s, MIN((long)strlen(s), 600L)); pag_di(b.p, 0, 0); free(b.p); } free(s); return 1; }
    if (ES("avisa") || ES("confirma") || ES("pregunta")) { static int van; static u64 t0; if (z_ms() - t0 > 20000 || gesto()) { t0 = z_ms(); van = 0; } if (++van > 5) return 1; /* una pagina que no para de preguntar */ sb_t b = {0}; char *s = texto(A(0)); sb_add(&b, s, MIN((long)strlen(s), 3000L)); free(s); *r = CB_FALSE;
        if (ES("avisa")) cuadro(b.p, "Aceptar", 0, 0, 0); else if (ES("confirma")) *r = cb_bool(cuadro(b.p, "Aceptar", "Cancelar", 0, 0)); else { char *t = calloc(1, 4096), *x = texto(A(1)); strncpy0(t, x, 4000); free(x); *r = cuadro(b.p, "Aceptar", "Cancelar", t, 4000) ? cb_mkstr(JS, t) : CB_NULL; free(t); } free(b.p); return 1; }
    if (ES("pega")) { *r = pegado && !pegado_img && z_ms() - pegado_t < 4000 ? cb_str_utf8(JS, pegado, pegado_n) : cb_mkstr(JS, ""); return 1; }
    if (ES("pegaImagen")) { if (pegado && pegado_img && z_ms() - pegado_t < 4000) { u8 *b; cbv v = cb_bytes_new(JS, -1, pegado_n, &b); if (v != CB_EMPTY) { memcpy(b, pegado, pegado_n); *r = v; } } return 1; }
    if (ES("copia")) { char *s; long n = 0; const char *x = ap_txt(A(0), &n); if (!gesto() || !x) return 1; s = malloc(n + 1); memcpy(s, x, n); pag_di("copia", s, n); free(s); *r = CB_TRUE; return 1; }
    if (ES("elige")) { char *x = texto(A(0)), *t; long n; sb_t l = {0}; if (!gesto()) { free(x); return 1; } sb_f(&l, "elige\t%s\t%d", x, cb_truthy(A(1))); cb_obj *o = cb_new_array(JS, 0); int k = 0; if (pag_consulta(l.p, 0, 0, &t, &n) == 1) for (char *p = t, *e; *p; p = e + 1) { if ((e = strchr(p, '\n'))) *e = 0; if (suyo(p)) { cb_arr_push(JS, o, cb_mkstr(JS, p)); k++; } if (!e) break; } free(t); free(l.p); free(x); if (k) *r = cb_objv(o); return 1; }
    if (ES("mira") || ES("lee")) { char *p = texto(A(0)); if (suyo(p)) { if (q[0] == 'm') { zdirent d; if (!z_stat(p, &d)) { cbv v[2] = { cb_num((double)d.size), cb_num(d.mtime * 1000.0) }; *r = lista(2, v); } } else { long n; u8 *b = z_readfile(p, &n), *o; if (b) { cbv v = cb_bytes_new(JS, -1, n, &o); if (v != CB_EMPTY) { memcpy(o, b, n); *r = v; } free(b); } } } free(p); return 1; }
    if (ES("zona")) { *r = cb_mkstr(JS, zona); return 1; } if (ES("ahora")) { *r = cb_num((double)ahora_utc()); return 1; }
    if (ES("permiso") || ES("permisoYa")) { char *n = texto(A(0)); *r = cb_bool(!strcmp(n, "camara") || !strcmp(n, "micro") || !strcmp(n, "avisos") ? permiso_de(n, q[7] == 0) : 0); free(n); return 1; }
    if (ES("camaraAbre")) return !permiso_de("camara", 1); if (ES("microAbre")) return !permiso_de("micro", 1);
    if (ES("aviso")) { *r = CB_FALSE; if (!permiso_de("avisos", 0)) return 1; return 0; }
    if (ES("cierra")) { pag_di("cierra", 0, 0); return 1; } if (ES("recarga")) { pag_di(opc & O_MARCO ? "nada" : "recarga", 0, 0); return 1; } if (ES("completa")) { pag_di(num(A(0)) ? "completa\t1" : "completa\t0", 0, 0); *r = CB_TRUE; return 1; }
    *r = CB_NULL; return 1; }
