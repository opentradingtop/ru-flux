/* La red de las apps web: cada peticion va en un hilo de los de aqui, y lo que llega se deja en una cola que el programa vacia en su
   bucle (los hilos no tocan ni el documento ni JavaScript). Los WebSocket, cada uno con su hilo */
#include "z.h"
#include "ztls.h"
#include "red.h"
#include "pagina.h"
static volatile int llave; static void coge(void) { while (__sync_lock_test_and_set(&llave, 1)) z_yield(); } static void suelta(void) { __sync_lock_release(&llave); }
static rmsg *cola, *colaf; static u64 mov;   /* mov: cuando se pidio o llego algo por ultima vez */
#define deja red_deja
#define campo red_campo
#define quita_cab red_quita
void deja(int id, int que, int st, const void *b, long n, const char *c) { rmsg *m = calloc(1, sizeof *m); if (!m) return; m->id = id; m->que = que; m->st = st; m->b = malloc(n + 1); if (m->b) { memcpy(m->b, b, n); m->b[n] = 0; m->n = n; } m->c = c ? strdup(c) : 0;
    coge(); if (colaf) colaf->sig = m; else cola = m; colaf = m; mov = z_ms(); suelta(); }
rmsg *red_saca(void) { if (!cola) return 0; coge(); rmsg *m = cola; if (m) { cola = m->sig; if (!cola) colaf = 0; } suelta(); return m; }
void red_libera(rmsg *m) { free(m->b); free(m->c); free(m); }
/* ---------- peticiones ---------- */
static pet *pend, *vivas; static int nhil, nlibre;
static int sigue(void *c) { return ((pet *)c)->corta; }
const char *campo(const char *h, const char *k) { int l = strlen(k); for (const char *p = h; p && *p;) { if (!strncasecmp(p, k, l) && p[l] == ':') { p += l + 1; while (*p == ' ') p++; return p; } p = strchr(p, '\n'); if (p) p++; } return 0; }
static void cabeceras(int st, const char *h, void *c) { pet *p = c; p->st = st; p->va = st >= 300 && st < 400 && st != 304 && p->hop < 10 && campo(h, "location"); if (!p->va) deja(p->id, 1, st, h, strlen(h), p->url); }
static int trozo(const char *d, long n, void *c) { pet *p = c; if (p->corta) return 1; if (!p->va) deja(p->id, 2, 0, d, n, 0); return 0; }
void quita_cab(char *h, const char *k) { char *p = (char *)campo(h, k); if (!p) return; while (p > h && p[-1] != '\n') p--; char *e = strchr(p, '\n'); if (e) memmove(p, e + 1, strlen(e + 1) + 1); else *p = 0; }
static void sitio_de(const char *u, char *o, int n) { const char *p = strstr(u, "://"); int k = 0; for (p = p ? p + 3 : u; *p && !strchr("/?#", *p) && k < n - 1; p++) o[k++] = *p; o[k] = 0; }
/* une una direccion relativa con la de partida */
void red_une(const char *base, const char *r, char *o, int cap) {
    if (strstr(r, "://") && strstr(r, "://") - r < 8) { strncpy0(o, r, cap); return; } const char *s = strstr(base, "://"); if (!s) { strncpy0(o, r, cap); return; }
    if (r[0] == '/' && r[1] == '/') { snprintf(o, cap, "%.*s%s", (int)(s - base + 1), base, r); return; }
    const char *h = s + 3; while (*h && !strchr("/?#", *h)) h++; if (r[0] == '/') { snprintf(o, cap, "%.*s%s", (int)(h - base), base, r); return; }
    const char *q = h; while (*q && *q != '?' && *q != '#') q++; const char *b = q; if (r[0] != '?') { while (b > h && b[-1] != '/') b--; }
    while (r[0] == '.') { if (r[1] == '/') r += 2; else if (r[1] == '.' && r[2] == '/') { r += 3; if (b > h + 1) { b--; while (b > h && b[-1] != '/') b--; } } else break; }
    snprintf(o, cap, "%.*s%s%s", (int)(b - base), base, b == h && r[0] != '?' ? "/" : "", r); }
static void hace(pet *p) {
    zhttp_opt o = { 0, trozo, sigue, p, 120000, cabeceras }; int e = 0; zhttp_info *inf = malloc(sizeof *inf); if (!inf) return;
    for (p->hop = 0; p->hop < 11; p->hop++) { o.hdrs = p->cab; e = z_http_ex(p->met, p->url, p->b, p->n, 0, &o, 0, 0, inf); if (e || !p->va || p->corta) break;
        char a[128], b[128], *u = malloc(4200); if (!u) break; red_une(p->url, inf->donde, u, 4200); sitio_de(p->url, a, 128); sitio_de(u, b, 128); if (strcmp(a, b)) quita_cab(p->cab, "authorization"); free(p->url); p->url = strdup(u); free(u);
        if (p->st == 303 || ((p->st == 301 || p->st == 302) && !strcmp(p->met, "POST"))) { free(p->met); p->met = strdup("GET"); free(p->b); p->b = 0; p->n = 0; quita_cab(p->cab, "content-type"); } }
    if (!p->corta) { if (e) deja(p->id, 4, e, z_http_err(e), strlen(z_http_err(e)), 0); else deja(p->id, 3, 0, "", 0, 0); } free(inf); }
static void obrero(void *x) { (void)x;
    for (;;) { coge(); pet *p = pend; if (p) { pend = p->sig; p->sig = vivas; vivas = p; nlibre--; } suelta(); if (!p) { z_sleep(z_ms() - mov < 3000 ? 4 : 50); continue; }
        if (!p->corta) { if (g_pagina) pag_pide(p); else hace(p); } coge(); for (pet **q = &vivas; *q; q = &(*q)->sig) if (*q == p) { *q = p->sig; break; } nlibre++; mov = z_ms(); suelta(); free(p->met); free(p->url); free(p->cab); free(p->b); free(p); } }
int red_pide(int id, const char *met, const char *url, const char *cab, const void *b, long n) { return red_pide_de(id, met, url, cab, b, n, 0, 0, 0); }
int red_pide_de(int id, const char *met, const char *url, const char *cab, const void *b, long n, int modo, int cred, int redir) {
    z_http_raices(); pet *p = calloc(1, sizeof *p); if (!p) return 0; p->id = id; p->modo = modo; p->cred = cred; p->redir = redir; p->met = strdup(met); p->url = strdup(url); long l = strlen(cab); p->cab = malloc(l + 3); memcpy(p->cab, cab, l + 1); if (l && p->cab[l - 1] != '\n') strcpy(p->cab + l, "\r\n");
    if (b) { p->b = malloc(n + 1); memcpy(p->b, b, n); p->n = n; } coge(); pet **q = &pend; int k = 1; while (*q) { q = &(*q)->sig; k++; } *q = p; mov = z_ms(); int mas = k > nlibre && nhil < 8; if (mas) { nhil++; nlibre++; } suelta(); if (mas && z_thread(obrero, 0, 262144) < 0) { coge(); nhil--; nlibre--; suelta(); return nhil > 0; } return 1; }
void red_corta(int id) { coge(); for (pet *p = pend; p; p = p->sig) if (p->id == id) p->corta = 1; for (pet *p = vivas; p; p = p->sig) if (p->id == id) p->corta = 1; suelta(); }
/* ---------- WebSocket ---------- */
typedef struct envio { struct envio *sig; int op; long n; u8 *d; } envio;
typedef struct ws { struct ws *sig; int id, s, tls, port; char host[128], *ruta, *prot; ztls *t; envio *sal, *salf; volatile int cierra, corta; int err, dentro, mandado; u64 pide, t0; } ws;
static ws *wss; static int nws;
static int ws_manda(ws *w, const void *d, long n) { if (w->t) return tls_write(w->t, d, n) == n ? 0 : -1; const u8 *p = d; while (n > 0) { long r = z_send(w->s, p, n); if (r <= 0) return -1; p += r; n -= r; } return 0; }
static int marco(ws *w, int op, const u8 *d, long n) { u8 h[14]; int k = 2; h[0] = 0x80 | op; if (n < 126) h[1] = 0x80 | n; else if (n < 65536) { h[1] = 0x80 | 126; h[2] = n >> 8; h[3] = n; k = 4; } else { h[1] = 0x80 | 127; for (int i = 0; i < 8; i++) h[2 + i] = (u8)(n >> (56 - 8 * i)); k = 10; }
    u8 m[4]; zc_random(m, 4); memcpy(h + k, m, 4); k += 4; if (ws_manda(w, h, k)) return -1; u8 b[2048]; for (long i = 0; i < n;) { int j = 0; while (j < 2048 && i < n) { b[j++] = d[i] ^ m[i & 3]; i++; } if (ws_manda(w, b, j)) return -1; } return 0; }
/* lo que haya por mandar. Se llama mientras se espera a que llegue algo: nunca a medias de otro envio, porque es el mismo hilo */
static void ws_vacia(ws *w) { if (w->dentro || !w->mandado) return; w->dentro = 1; for (;;) { coge(); envio *e = w->sal; if (e) { w->sal = e->sig; if (!w->sal) w->salf = 0; } suelta(); if (!e) break; if (marco(w, e->op, e->d, e->n)) w->corta = 1; free(e->d); free(e); } w->dentro = 0; }
static long ws_rcv(void *io, void *d, long n, int to) { (void)to; ws *w = io; for (;;) { ws_vacia(w); if (w->corta) return -125; long r = z_recv(w->s, d, n, w->mandado && z_ms() - mov > 3000 ? 40 : 15); if (r != -110) { if (r < 0) w->err = (int)r; else if (r > 0) mov = z_ms(); return r; } if (w->cierra && z_ms() - w->pide > 3000) return -110; if (!w->mandado && z_ms() - w->t0 > 20000) return -110; } }
static long ws_snd(void *io, const void *d, long n) { const u8 *p = d; long o = 0; while (o < n) { long r = z_send(((ws *)io)->s, p + o, n - o); if (r <= 0) return -1; o += r; } return n; }
static void *pide_mem(long n) { return malloc(n); }
static int ws_lee(ws *w, void *d, long n) { u8 *p = d; while (n > 0) { long r = w->t ? tls_read(w->t, p, n) : ws_rcv(w, p, n, 0); if (r <= 0) return -1; p += r; n -= r; } return 0; }
void red_sha1(const u8 *d, u64 n, u8 *o) {
    u32 h[5] = {0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0}; u64 tot = (n + 72) / 64 * 64; for (u64 b = 0; b < tot; b += 64) { u32 w[80]; for (int i = 0; i < 16; i++) { w[i] = 0; for (int k = 0; k < 4; k++) { u64 p = b + i * 4 + k; u8 c = p < n ? d[p] : p == n ? 0x80 : p >= tot - 8 ? (u8)(n * 8 >> (8 * (tot - 1 - p))) : 0; w[i] = w[i] << 8 | c; } }
#define RL(x, k) ((x) << (k) | (x) >> (32 - (k)))
        for (int i = 16; i < 80; i++) { u32 x = w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]; w[i] = RL(x, 1); } u32 a = h[0], B = h[1], c = h[2], e = h[3], f = h[4];
        for (int i = 0; i < 80; i++) { u32 k = i < 20 ? 0x5A827999 : i < 40 ? 0x6ED9EBA1 : i < 60 ? 0x8F1BBCDC : 0xCA62C1D6, q = i < 20 ? (B & c) | (~B & e) : i >= 40 && i < 60 ? (B & c) | (B & e) | (c & e) : B ^ c ^ e, t = RL(a, 5) + q + f + k + w[i]; f = e; e = c; c = RL(B, 30); B = a; a = t; }
        h[0] += a; h[1] += B; h[2] += c; h[3] += e; h[4] += f; } for (int i = 0; i < 20; i++) o[i] = h[i / 4] >> (24 - 8 * (i & 3)); }
static void b64(const u8 *d, int n, char *o) { static const char T[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; for (int i = 0; i < n; i += 3) { u32 v = d[i] << 16 | (i + 1 < n ? d[i + 1] << 8 : 0) | (i + 2 < n ? d[i + 2] : 0); *o++ = T[v >> 18]; *o++ = T[v >> 12 & 63]; *o++ = i + 1 < n ? T[v >> 6 & 63] : '='; *o++ = i + 2 < n ? T[v & 63] : '='; } *o = 0; }
static long ahora_num(void) { u32 t[6]; z_time(t); return (long)t[5] * 10000000000L + (long)t[4] * 100000000L + (long)t[3] * 1000000L + t[2] * 10000 + t[1] * 100 + t[0]; }
static int ws_abre(ws *w, char *prot) {   /* 0 si se ha abierto */
    u32 ip; if (z_dns(w->host, &ip)) return -1; if (g_pagina && !pag_vale_ip(ip, w->port)) return -1; w->s = z_socket(1); if (w->s < 0) return -1; if (z_connect(w->s, ip, w->port, 10000)) return -1;
    if (w->tls) { ztls *t = calloc(1, sizeof *t); if (!t) return -1; t->io = w; t->snd = ws_snd; t->rcv = ws_rcv; t->alloc = pide_mem; t->free_ = free; w->t = t; if (tls_handshake(t, w->host, ahora_num()) || t->cert_status) return -1; }
    u8 k[16], h[20]; char kb[32], ac[64], vale[40]; zc_random(k, 16); b64(k, 16, kb); snprintf(ac, 64, "%s258EAFA5-E914-47DA-95CA-C5AB0DC85B11", kb); red_sha1((u8 *)ac, strlen(ac), h); b64(h, 20, vale);
    sb_t r = {0}; sb_f(&r, "GET %s HTTP/1.1\r\nHost: %s", w->ruta, w->host); if (w->port != (w->tls ? 443 : 80)) sb_f(&r, ":%d", w->port); sb_f(&r, "\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n", kb); if (g_pagina) pag_ws_cab(&r, w->host, w->ruta, w->tls); else sb_f(&r, "Origin: %s://%s\r\nUser-Agent: Mozilla/5.0 Corola\r\n", w->tls ? "https" : "http", w->host); if (w->prot[0]) sb_f(&r, "Sec-WebSocket-Protocol: %s\r\n", w->prot); sb_s(&r, "\r\n");
    int e = ws_manda(w, r.p, r.n); free(r.p); if (e) return -1; char b[8192]; int n = 0; while (n < 8190) { if (ws_lee(w, b + n, 1)) return -1; n++; if (n > 3 && !memcmp(b + n - 4, "\r\n\r\n", 4)) break; } b[n] = 0;
    const char *sp = strchr(b, ' '), *a = campo(b, "sec-websocket-accept"), *p = campo(b, "sec-websocket-protocol"); if (!sp || atoi(sp + 1) != 101 || !a || strncmp(a, vale, 28)) return -1; prot[0] = 0; if (p) { int i = 0; while (p[i] && p[i] != '\r' && i < 99) { prot[i] = p[i]; i++; } prot[i] = 0; } return 0; }
static void ws_hilo(void *x) { ws *w = x; char prot[100]; int cod = 1006; char razon[128] = ""; u8 *acc = 0; long an = 0; int aop = 0;
    if (!ws_abre(w, prot)) { w->mandado = 1; deja(w->id, 5, 0, prot, strlen(prot), 0);
        for (;;) { u8 h[10]; if (ws_lee(w, h, 2)) break; int op = h[0] & 15, fin = h[0] >> 7, mas = h[1] >> 7; u64 n = h[1] & 127; if (n == 126) { if (ws_lee(w, h, 2)) break; n = h[0] << 8 | h[1]; } else if (n == 127) { if (ws_lee(w, h, 8)) break; n = 0; for (int i = 0; i < 8; i++) n = n << 8 | h[i]; } u8 m[4] = {0}; if (mas && ws_lee(w, m, 4)) break; if (n > 200u << 20) break;
            u8 *d = malloc(n + 1); if (!d || ws_lee(w, d, n)) { free(d); break; } if (mas) for (u64 i = 0; i < n; i++) d[i] ^= m[i & 3];
            if (op == 9) marco(w, 10, d, n); else if (op == 8) { if (n >= 2) { cod = d[0] << 8 | d[1]; int l = MIN((int)n - 2, 126); memcpy(razon, d + 2, l); razon[l] = 0; } else cod = 1005; if (!w->cierra) marco(w, 8, d, n); free(d); break; }
            else if (op < 3) { if (op) { aop = op; an = 0; } acc = realloc(acc, an + n + 1); memcpy(acc + an, d, n); an += n; if (fin) { deja(w->id, 6, aop == 1, acc, an, 0); an = 0; } } free(d); } }
    deja(w->id, 7, cod, razon, strlen(razon), 0); free(acc); coge(); for (ws **q = &wss; *q; q = &(*q)->sig) if (*q == w) { *q = w->sig; break; } nws--; while (w->sal) { envio *e = w->sal; w->sal = e->sig; free(e->d); free(e); } suelta();
    if (w->s >= 0) z_close(w->s); free(w->t); free(w->ruta); free(w->prot); free(w); }
int red_ws(int id, const char *url, const char *prot) { z_http_raices(); if (nws >= 12) return 0; ws *w = calloc(1, sizeof *w); if (!w) return 0; w->id = id; w->s = -1; w->t0 = z_ms(); w->tls = !strncasecmp(url, "wss:", 4) || !strncasecmp(url, "https:", 6); const char *p = strstr(url, "://"); if (!p) { free(w); return 0; } p += 3; int k = 0; while (*p && !strchr("/:?#", *p) && k < 127) w->host[k++] = *p++; w->port = w->tls ? 443 : 80; if (*p == ':') { w->port = atoi(p + 1); while (*p && !strchr("/?#", *p)) p++; }
    w->ruta = malloc(strlen(p) + 3); snprintf(w->ruta, strlen(p) + 3, "%s%s", *p == '/' ? "" : "/", p); char *g = strchr(w->ruta, '#'); if (g) *g = 0; w->prot = strdup(prot); mov = z_ms(); coge(); w->sig = wss; wss = w; nws++; suelta(); if (z_thread(ws_hilo, w, 262144) < 0) { coge(); wss = w->sig; nws--; suelta(); free(w->ruta); free(w->prot); free(w); return 0; } return 1; }
static ws *ws_de(int id) { for (ws *w = wss; w; w = w->sig) if (w->id == id) return w; return 0; }
static void encola(int id, int op, const void *d, long n) { envio *e = calloc(1, sizeof *e); e->op = op; e->n = n; e->d = malloc(n + 1); memcpy(e->d, d, n); coge(); ws *w = ws_de(id); if (w) { if (w->salf) w->salf->sig = e; else w->sal = e; w->salf = e; if (op == 8) { w->cierra = 1; w->pide = z_ms(); } mov = z_ms(); e = 0; } suelta(); if (e) { free(e->d); free(e); } }
void red_ws_manda(int id, const void *b, long n, int texto) { encola(id, texto ? 1 : 2, b, n); }
void red_ws_cierra(int id, int cod, const char *r) { u8 b[126]; int l = MIN((int)strlen(r), 122); b[0] = cod >> 8; b[1] = cod; memcpy(b + 2, r, l); encola(id, 8, b, l + 2); }
int red_viva(void) { return pend || vivas || wss || cola; }
