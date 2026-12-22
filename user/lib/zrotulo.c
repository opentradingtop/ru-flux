/* Rotulos: texto de bordes suaves y de cualquier tamano en una ventana, con las letras de contorno del sistema (las mismas de los PDF y la impresion).
   Cada letra se rellena una vez por tamano y se guarda; lo que se guarda es cuanto cubre de cada punto. El texto se escribe tal cual, sin traducir. */
#include "zpdf.h"
#define RN 1024
typedef struct { u32 k; short x, y, w, h; float adv; u8 *a; } rot;   /* k: letra, clase y cuerpo; x, y: su esquina respecto a la linea de base */
static rot R[RN]; static int rn;
static rot *letra(int fam, int cuerpo, u32 u) {
    u32 k = (u & 0x1FFFFF) | (u32)fam << 21 | (u32)cuerpo << 23; int i = (k * 2654435761u) >> 22; while (R[i].k && R[i].k != k) i = (i + 1) % RN; if (R[i].k) return &R[i];
    if (rn >= RN * 3 / 4) { for (int j = 0; j < RN; j++) free(R[j].a); memset(R, 0, sizeof R); rn = 0; i = (k * 2654435761u) >> 22; }
    rot *r = &R[i]; r->k = k; rn++; zfont *f = zf_sis(fam == 2 ? ZF_MONO : ZF_SANS, fam == 1, 0); int g = f ? zf_uni(f, u) : 0;
    if (!g) { zfont *s = zf_sis(ZF_SIMB, 0, 0); int q = s ? zf_uni(s, u) : 0; if (q) f = s, g = q; else if (f) g = zf_uni(f, '?'); } if (!f) { r->adv = cuerpo / 2.0; return r; }
    r->adv = zf_adv(f, g) * cuerpo; const zout *o = zf_glyph(f, g); if (!o || !o->n) return r;
    zpath p = {0}; double m[6] = {cuerpo, 0, 0, -cuerpo, 0, 0}; zt_glyph(&p, o, m); if (!p.n) { zt_free(&p); return r; }
    float x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9; for (int j = 0; j < p.n; j++) { x0 = MIN(x0, p.v[j].x); x1 = MAX(x1, p.v[j].x); y0 = MIN(y0, p.v[j].y); y1 = MAX(y1, p.v[j].y); }
    int a = (int)z_floor(x0), b = (int)z_floor(y0), w = (int)z_floor(x1) + 1 - a, h = (int)z_floor(y1) + 1 - b; u32 *px = w > 0 && h > 0 && w < 2000 && h < 2000 ? calloc((size_t)w * h, 4) : 0;
    if (px) { zlay l = {px, a, b, w, h, 0}; zclip c = {1, a, b, a + w, b + h, 0}; zpaint t = {.rgb = 0xFFFFFF, .alpha = 255}; zl_fill(&l, &c, &p, 0, 0, &t); if ((r->a = malloc((size_t)w * h))) { for (int j = 0; j < w * h; j++) r->a[j] = px[j]; r->x = a; r->y = b; r->w = w; r->h = h; } free(px); }
    zt_free(&p); return r; }
/* y: por arriba del renglon; fam: 0 normal, 1 negrita, 2 de ancho fijo. Devuelve lo que ocupa; con w = 0 solo mide */
int z_rotulo(zwin *w, int x, int y, const char *s, int cuerpo, u32 c, int fam) {
    float t = 0; int u; cuerpo = MAX(6, MIN(cuerpo, 255)); int base = y + cuerpo * 9 / 10; while ((u = utf8_next(&s))) { rot *r = letra(fam & 3, cuerpo, u); int X = x + (int)(t + 0.5f) + r->x, Y = base + r->y; t += r->adv; if (!w || !r->a) continue;
        for (int j = MAX(0, w->cy0 - Y); j < r->h && Y + j < w->cy1; j++) for (int i = MAX(0, w->cx0 - X); i < r->w && X + i < w->cx1; i++) { u32 k = r->a[j * r->w + i]; if (!k) continue; u32 *q = &w->px[(Y + j) * w->w + X + i], v = 0; for (int e = 0; e < 24; e += 8) v |= ((*q >> e & 255) * (255 - k) + (c >> e & 255) * k + 127) / 255 << e; *q = v; } }
    return (int)(t + 0.5f); }
