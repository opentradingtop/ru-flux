/* Descargar un archivo grande a un disco: sigue donde se quedo, aguanta cortes y que manden a otra direccion.
   Lo usan LUMEN (modelos) y Actualizar Firefox */
#include "z.h"
#define TROZO (1l << 20)
/* En partes (x->tope: lo mas que puede ocupar cada una): ruta.001, ruta.002... Son el archivo cortado, sin nada mas */
static void parte(const zbaja *x, u64 i, char *o) { if (x->tope) snprintf(o, 220, "%s.%03lu", x->ruta, i + 1); else strncpy0(o, x->ruta, 220); }
/* abre la parte por la que va; `nueva`: desde su principio */
int z_baja_abre(zbaja *x, int nueva) { char r[220]; parte(x, x->tope ? x->pos / x->tope : 0, r); x->f = z_open(r, O_WRITE | O_CREATE | (nueva ? O_TRUNC : O_APPEND)); if (x->f < 0) x->mal = x->f; return x->f < 0; }
/* borra lo descargado, desde la parte i */
void z_baja_borra(const zbaja *x, u64 i) { char r[220]; for (; i < 999; i++) { parte(x, i, r); if (z_unlink(r) || !x->tope) return; } }
/* cuanto hay ya: las partes de detras de una a medias no valen */
static u64 hay(zbaja *x) {
    zdirent d; char r[220]; u64 k = 0; if (!x->tope) { if (!z_stat(x->ruta, &d) && d.size <= x->total) return d.size; z_unlink(x->ruta); return 0; }
    for (u64 i = 0;; i++) { parte(x, i, r); if (z_stat(r, &d)) return k; if (d.size != MIN(x->tope, x->total - k)) { if (k + d.size > x->total || d.size > x->tope) { z_baja_borra(x, i); return k; } z_baja_borra(x, i + 1); return k + d.size; } k += d.size; if (k == x->total) return k; } }
static int suelta(zbaja *x) {
    long h = 0; while (h < x->n) {
        long k = x->n - h; if (x->tope) { u64 q = x->pos % x->tope; if (!q && x->pos) { z_close(x->f); if (z_baja_abre(x, 1)) return 1; } k = MIN((u64)k, x->tope - q); }
        if (z_write(x->f, x->b + h, k) != k) { x->mal = -28; return 1; } x->pos += k; h += k; }
    x->n = 0; return 0; }
static int llega(const char *d, long n, void *c) {
    zbaja *x = c; if (!x->ya && x->inf.status == 200 && (x->pos || x->n)) { z_close(x->f); if (x->tope) z_baja_borra(x, 0); x->pos = x->n = x->desde = 0; if (z_baja_abre(x, 1)) return 1; } x->ya = 1;   /* el servidor empieza desde el principio */
    if (x->pos + x->n + n > x->total) { x->mal = -5; return 1; }
    while (n) { long k = MIN(n, TROZO - x->n); memcpy(x->b + x->n, d, k); x->n += k; d += k; n -= k; if (x->n == TROZO && suelta(x)) return 1; }
    return (x->paro = x->sigue(x)); }
static int mira(void *c) { zbaja *x = c; return (x->paro = x->sigue(x)); }
u64 z_baja_ritmo(const zbaja *x) { u64 t = z_ms() - x->t0; return t > 800 ? (x->pos + x->n - x->desde) * 1000 / t : 0; }   /* bytes por segundo; 0: aun no se sabe */
/* 0: ya esta entero en x->ruta. -125: lo ha parado x->sigue. Mas de 0: lo que ha contestado el servidor. Menos de 0: el error, de la red o,
   si esta en x->mal, del disco. Lo descargado se queda para la proxima vez */
int z_baja(zbaja *x) {
    int e = 0, vacias = 0; x->pos = x->n = x->desde = x->mal = x->paro = 0; if ((x->pos = hay(x)) == x->total) return 0;
    x->b = malloc(TROZO); z_baja_abre(x, !x->pos); if (!x->b) x->mal = -12;
    while (!x->mal && x->pos < x->total) {
        char rg[60], *u = strdup(x->url); snprintf(rg, 60, "Range: bytes=%lu-\r\n", x->pos); u64 antes = x->desde = x->pos; x->t0 = z_ms();
        for (int s = 0; s < 6; s++) {
            zhttp_opt o = {x->pos ? rg : "", llega, mira, x, 60000}; char *b = 0; long bl; x->ya = 0; e = z_http_ex("GET", u, 0, 0, 0, &o, &b, &bl, &x->inf); free(b); if (e || x->inf.status < 300 || x->inf.status > 399 || !x->inf.donde[0]) break;
            sb_t v = {0}; if (x->inf.donde[0] == '/') { char *c = strchr(u + 8, '/'); if (c) *c = 0; sb_s(&v, u); } sb_s(&v, x->inf.donde); free(u); u = v.p; }
        free(u); if (!x->mal) suelta(x); if (x->mal || x->paro || e == -125) break; if (!e && (x->inf.status < 200 || x->inf.status > 299)) { e = x->inf.status; break; } if (x->pos >= x->total) break;
        vacias = x->pos > antes ? 0 : vacias + 1; if (vacias > 4) { e = e ? e : -5; break; } for (int k = 0; k < 20 && !(x->paro = x->sigue(x)); k++) z_sleep(100); if (x->paro) break; }   /* se corto: sigue donde estaba */
    if (x->f >= 0) z_close(x->f); free(x->b); z_sync(); return x->mal ? x->mal : x->paro || e == -125 ? -125 : x->pos >= x->total ? 0 : e ? e : -5; }
