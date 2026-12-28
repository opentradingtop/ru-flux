/* La red de las apps web (red.c) */
#pragma once
#include "z.h"
typedef struct rmsg { struct rmsg *sig; int id, que, st; long n; char *b, *c; } rmsg;   /* que: 1 cabeceras (st, b, c la direccion final), 2 trozo, 3 fin, 4 fallo, 5 WebSocket abierto, 6 mensaje (st 1: texto), 7 cerrado (st) */
rmsg *red_saca(void); void red_libera(rmsg *m); int red_viva(void);
int red_pide(int id, const char *metodo, const char *url, const char *cabeceras, const void *b, long n); void red_corta(int id);
int red_ws(int id, const char *url, const char *protocolos); void red_ws_manda(int id, const void *b, long n, int texto); void red_ws_cierra(int id, int codigo, const char *razon);
/* una peticion. modo: en una pagina de Internet (pagina.c), para que es: 0 el documento, 1 fetch (CORS), 2 una imagen, un guion..., 3 solo de su origen, 4 fetch con no-cors; cred: 0 sin galletas, 1 solo a su origen, 2 siempre; redir: 0 sigue, 1 falla, 2 se queda ahi */
typedef struct pet { struct pet *sig; int id; char *met, *url, *cab; char *b; long n; volatile int corta; int va, hop, st, modo, cred, redir; } pet;
int red_pide_de(int id, const char *metodo, const char *url, const char *cabeceras, const void *b, long n, int modo, int cred, int redir);
void red_deja(int id, int que, int st, const void *b, long n, const char *c); const char *red_campo(const char *h, const char *k); void red_quita(char *h, const char *k);
void red_sha1(const u8 *d, u64 n, u8 *o); void red_une(const char *base, const char *r, char *o, int cap);
