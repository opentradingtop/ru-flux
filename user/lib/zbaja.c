/* Descargar un archivo grande a un disco: sigue donde se quedo, aguanta cortes y que manden a otra direccion.
   Lo usan LUMEN (modelos) y Actualizar Firefox */
#include "z.h"
#define TROZO (1l << 20)
static int suelta(zbaja *x) { if (x->n && z_write(x->f, x->b, x->n) != x->n) { x->mal = -28; return 1; } x->pos += x->n; x->n = 0; return 0; }
static int llega(const char *d, long n, void *c) {
    zbaja *x = c; if (!x->ya && x->inf.status == 200 && (x->pos || x->n)) { z_close(x->f); x->f = z_open(x->ruta, O_WRITE | O_CREATE | O_TRUNC); x->pos = x->n = x->desde = 0; if (x->f < 0) { x->mal = x->f; return 1; } } x->ya = 1;   /* el servidor empieza desde el principio */
    if (x->pos + x->n + n > x->total) { x->mal = -5; return 1; }
    while (n) { long k = MIN(n, TROZO - x->n); memcpy(x->b + x->n, d, k); x->n += k; d += k; n -= k; if (x->n == TROZO && suelta(x)) return 1; }
    return (x->paro = x->sigue(x)); }
static int mira(void *c) { zbaja *x = c; return (x->paro = x->sigue(x)); }
u64 z_baja_ritmo(const zbaja *x) { u64 t = z_ms() - x->t0; return t > 800 ? (x->pos + x->n - x->desde) * 1000 / t : 0; }   /* bytes por segundo; 0: aun no se sabe */
/* 0: ya esta entero en x->ruta. -125: lo ha parado x->sigue. Mas de 0: lo que ha contestado el servidor. Menos de 0: el error, de la red o,
   si esta en x->mal, del disco. Lo descargado se queda para la proxima vez */
int z_baja(zbaja *x) {
    zdirent d; int e = 0, vacias = 0; x->pos = x->n = x->desde = x->mal = x->paro = 0; if (!z_stat(x->ruta, &d) && d.size <= x->total) x->pos = d.size; else z_unlink(x->ruta); if (x->pos == x->total) return 0;
    x->b = malloc(TROZO); x->f = z_open(x->ruta, O_WRITE | O_CREATE | (x->pos ? O_APPEND : O_TRUNC)); if (x->f < 0) x->mal = x->f; if (!x->b) x->mal = -12;
    while (!x->mal && x->pos < x->total) {
        char rg[60], *u = strdup(x->url); snprintf(rg, 60, "Range: bytes=%lu-\r\n", x->pos); u64 antes = x->desde = x->pos; x->t0 = z_ms();
        for (int s = 0; s < 6; s++) {
            zhttp_opt o = {x->pos ? rg : "", llega, mira, x, 60000}; char *b = 0; long bl; x->ya = 0; e = z_http_ex("GET", u, 0, 0, 0, &o, &b, &bl, &x->inf); free(b); if (e || x->inf.status < 300 || x->inf.status > 399 || !x->inf.donde[0]) break;
            sb_t v = {0}; if (x->inf.donde[0] == '/') { char *c = strchr(u + 8, '/'); if (c) *c = 0; sb_s(&v, u); } sb_s(&v, x->inf.donde); free(u); u = v.p; }
        free(u); if (!x->mal) suelta(x); if (x->mal || x->paro || e == -125) break; if (!e && (x->inf.status < 200 || x->inf.status > 299)) { e = x->inf.status; break; } if (x->pos >= x->total) break;
        vacias = x->pos > antes ? 0 : vacias + 1; if (vacias > 4) { e = e ? e : -5; break; } for (int k = 0; k < 20 && !(x->paro = x->sigue(x)); k++) z_sleep(100); if (x->paro) break; }   /* se corto: sigue donde estaba */
    if (x->f >= 0) z_close(x->f); free(x->b); z_sync(); return x->mal ? x->mal : x->paro || e == -125 ? -125 : x->pos >= x->total ? 0 : e ? e : -5; }
