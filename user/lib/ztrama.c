/* De la hoja a los puntos de la impresora: dibuja con letras de contorno a la resolucion real, hace la trama de laser (puntos agrupados
   a 45 grados, texto y lineas negras macizos) y escribe PWG Raster, Samsung SPL2/QPDL, PCL 5 y las imagenes de PostScript. */
#include "zprint.h"

/* ---------- dibujo de los elementos ---------- */
static double px_(const double *m, double x, double y) { return m[0] * x + m[2] * y + m[4]; } static double py_(const double *m, double x, double y) { return m[1] * x + m[3] * y + m[5]; }
static void mul(double *o, const double *a, const double *b) { double t[6] = {a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3], a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]}; memcpy(o, t, sizeof t); }
/* sitio de una pagina de PDF en la hoja: centrada; en automatico a tamano real si lo que lleva cabe en la zona que se imprime, y si no ajustada */
static void coloca(zpdoc *d, zpi *e) {
    double W, H; zp_pdfops->size(e->pdf, e->iw, &W, &H); e->rot = (W > H * 1.02 && d->pw < d->ph) || (H > W * 1.02 && d->pw > d->ph) ? (d->pw < d->ph ? 1 : 3) : 0; double w = e->rot ? H : W, h = e->rot ? W : H, aw = d->pw - 2 * d->mx, ah = d->ph - 2 * d->my, fit = MIN(aw / w, ah / h), k = d->aj == 1 ? fit : 1;
    e->w = w * k; e->h = h * k; e->x = (d->pw - e->w) / 2; e->y = (d->ph - e->h) / 2; if (d->aj || fit >= 1) return;
    double z = 48 / 72.0; int iw = MAX(1, MIN(3000, (int)(W * z + 1))), ih = MAX(1, MIN(3000, (int)(H * z + 1))); u32 *px = malloc((long)iw * ih * 4); if (!px) return; for (long i = 0; i < (long)iw * ih; i++) px[i] = 0xFFFFFF; double m[6] = {z, 0, 0, z, 0, 0}; zp_pdfops->draw(e->pdf, e->iw, m, px, iw, ih, ZPDF_PRINT, 0, 0); int x0 = iw, y0 = ih, x1 = -1, y1 = -1; for (int y = 0; y < ih; y++) for (int x = 0; x < iw; x++) { u32 p = px[(long)y * iw + x]; if ((p & 255) < 245 || (p >> 8 & 255) < 245 || (p >> 16 & 255) < 245) { x0 = MIN(x0, x); x1 = MAX(x1, x); y0 = MIN(y0, y); y1 = MAX(y1, y); } } free(px); if (x1 < 0) return;
    double a[6]; zp_pdfmat(d, e, a); double X[2] = {a[0] * x0 / z + a[2] * y0 / z + a[4], a[0] * (x1 + 1) / z + a[2] * (y1 + 1) / z + a[4]}, Y[2] = {a[1] * x0 / z + a[3] * y0 / z + a[5], a[1] * (x1 + 1) / z + a[3] * (y1 + 1) / z + a[5]}; double t = 1.0;
    if (MIN(X[0], X[1]) < d->mx - t || MAX(X[0], X[1]) > d->pw - d->mx + t || MIN(Y[0], Y[1]) < d->my - t || MAX(Y[0], Y[1]) > d->ph - d->my + t) { e->w = w * fit; e->h = h * fit; e->x = (d->pw - e->w) / 2; e->y = (d->ph - e->h) / 2; } }
void zp_pdfmat(zpdoc *d, zpi *e, double *m) { if (e->w <= 0) coloca(d, e); double W, H; zp_pdfops->size(e->pdf, e->iw, &W, &H); double k = e->rot & 1 ? e->h / W : e->w / W; double q[4][6] = {{k, 0, 0, k, e->x, e->y}, {0, k, -k, 0, e->x + e->w, e->y}, {-k, 0, 0, -k, e->x + e->w, e->y + e->h}, {0, -k, k, 0, e->x, e->y + e->h}}; memcpy(m, q[e->rot & 3], 6 * sizeof(double)); }
static void quad(zpath *p, const double *m, double x, double y, double w, double h) { zt_reset(p); zt_move(p, px_(m, x, y), py_(m, x, y)); zt_line(p, px_(m, x + w, y), py_(m, x + w, y)); zt_line(p, px_(m, x + w, y + h), py_(m, x + w, y + h)); zt_line(p, px_(m, x, y + h), py_(m, x, y + h)); zt_close(p); }
typedef struct { const u32 *s; int iw, ih; double i[6], du, dv; int near; } imgc;
static u32 imgat(void *c, int x, int y) {   /* media de los puntos de la imagen que caen en el punto de la hoja; entre puntos, suavizado */
    imgc *q = c; double X = x + 0.5, Y = y + 0.5, u = q->i[0] * X + q->i[2] * Y + q->i[4], v = q->i[1] * X + q->i[3] * Y + q->i[5];
    if (q->near) { int a = (int)z_floor(u), b = (int)z_floor(v); a = MAX(0, MIN(q->iw - 1, a)); b = MAX(0, MIN(q->ih - 1, b)); return 0xFF000000u | q->s[(long)b * q->iw + a]; }
    if (q->du <= 1 && q->dv <= 1) { u -= 0.5; v -= 0.5; int a = (int)z_floor(u), b = (int)z_floor(v); int fx = (int)((u - a) * 256), fy = (int)((v - b) * 256), r = 0, g = 0, bl = 0; for (int j = 0; j < 2; j++) for (int i = 0; i < 2; i++) { int A = MAX(0, MIN(q->iw - 1, a + i)), B = MAX(0, MIN(q->ih - 1, b + j)), w = (i ? fx : 256 - fx) * (j ? fy : 256 - fy); u32 p = q->s[(long)B * q->iw + A]; r += (p >> 16 & 255) * w; g += (p >> 8 & 255) * w; bl += (p & 255) * w; } return 0xFF000000u | (u32)((r + 32768) >> 16) << 16 | (u32)((g + 32768) >> 16) << 8 | (bl + 32768) >> 16; }
    int a0 = MAX(0, MIN(q->iw - 1, (int)z_floor(u - q->du / 2 + 0.5))), a1 = MAX(a0 + 1, MIN(q->iw, (int)z_floor(u + q->du / 2 + 0.5))), b0 = MAX(0, MIN(q->ih - 1, (int)z_floor(v - q->dv / 2 + 0.5))), b1 = MAX(b0 + 1, MIN(q->ih, (int)z_floor(v + q->dv / 2 + 0.5))); u32 r = 0, g = 0, b = 0, n = (a1 - a0) * (b1 - b0); for (int j = b0; j < b1; j++) { const u32 *s = q->s + (long)j * q->iw; for (int i = a0; i < a1; i++) { r += s[i] >> 16 & 255; g += s[i] >> 8 & 255; b += s[i] & 255; } } return 0xFF000000u | (r + n / 2) / n << 16 | (g + n / 2) / n << 8 | (b + n / 2) / n; }
static zfont *fnt(int font, u32 u, int *g) { static const u8 FAM[] = {ZF_SANS, ZF_SANS, ZF_SERIF, ZF_SERIF, ZF_MONO, ZF_MONO}; zfont *f = zf_sis(FAM[font % 6], font & 1, 0); *g = f ? zf_uni(f, u) : 0; if (f && !*g && u > 32) { zfont *s = zf_sis(ZF_SIMB, 0, 0); int k = s ? zf_uni(s, u) : 0; if (k) { *g = k; return s; } } return f; }
const zout *zp_contorno(int font, u32 u) { int g; zfont *f = fnt(font, u, &g); return f ? zf_glyph(f, g) : 0; }
double zp_adv(int font, u32 u) { int g; zfont *f = fnt(font, u, &g); return f ? zf_adv(f, g) * 1000 : 600; }
static void text(zlay *l, zclip *c, const zpi *e, const double *m, zpath *p, zpaint *k, int bin) {
    const char *s = e->s; double x = e->x; int u; zt_reset(p); int n = 0; while ((u = utf8_next(&s))) { if (u == '\t') u = ' '; if (u < 32) continue; int g; zfont *f = fnt(e->font, u, &g); double a = zp_ancho(e->font, u) * e->size / 1000; if (f && u != ' ' && u != 0xA0) { double q[6] = {e->size, 0, 0, -e->size, x, e->y}, t[6]; mul(t, q, m); const zout *o = zf_glyph(f, g); if (o) { zt_glyph(p, o, t); n++; } }
        else if (!f && u != ' ') { const u8 *b = z_glyph(u); double cw = a / 8, ch = e->size * 1.15 / 16; for (int r = 0; r < 16; r++) for (int i = 0; i < 8; i++) if (b[r] & (0x80 >> i)) { zpath t = {0}; quad(&t, m, x + i * cw, e->y - e->size * 0.92 + r * ch, cw, ch); zl_fill(l, c, &t, 0, bin, k); zt_free(&t); } }   /* sin letras de contorno: la de pantalla */
        x += a; } if (n) zl_fill(l, c, p, 0, bin, k); }
void zp_draw(zpdoc *d, int pg, const double *m, u32 *px, int w, int h, int bin, int (*stop)(void *), void *ctx) {
    zlay l = {px, 0, 0, w, h, 0}; zclip *c = zc_rect(0, 0, w, h); zpath p = {0}, o = {0}; double sc = z_sqrt(z_fabs(m[0] * m[3] - m[1] * m[2]));
    for (int i = zp_page_start(d, pg); i >= 0 && i < d->n && d->it[i].t != IT_PAGE; i++) { zpi *e = &d->it[i]; zpaint k = {0}; k.alpha = 255; k.rgb = e->c; if (stop && (i & 31) == 0 && stop(ctx)) break;
        double bx0 = MIN(px_(m, e->x, e->y), px_(m, e->x + e->w, e->y + e->h)), by0 = MIN(py_(m, e->x, e->y), py_(m, e->x + e->w, e->y + e->h)), by1 = MAX(py_(m, e->x, e->y), py_(m, e->x + e->w, e->y + e->h)); (void)bx0;
        if (e->t == IT_RECT) { double g = e->lw * sc + 2; if (by1 + g < 0 || by0 - g > h) continue; quad(&p, m, e->x, e->y, e->w, e->h); if (e->c != ZP_NONE) zl_fill(&l, c, &p, 0, bin, &k); if (e->c2 != ZP_NONE) { zpen q = {0}; q.w = e->lw; q.miter = 10; q.min = 1; k.rgb = e->c2; zt_reset(&o); zt_stroke(&o, &p, &q, m); zl_fill(&l, c, &o, 0, bin, &k); } }
        else if (e->t == IT_LINE) { zpen q = {0}; q.w = e->lw; q.miter = 10; q.min = 1; zt_reset(&p); zt_move(&p, px_(m, e->x, e->y), py_(m, e->x, e->y)); zt_line(&p, px_(m, e->w, e->h), py_(m, e->w, e->h)); zt_reset(&o); zt_stroke(&o, &p, &q, m); zl_fill(&l, c, &o, 0, bin, &k); }
        else if (e->t == IT_TEXT) { double z = e->size * sc * 1.5; double y0 = py_(m, e->x, e->y); if (z_fabs(m[1]) < 1e-9 && (y0 + z < 0 || y0 - z > h)) continue; text(&l, c, e, m, &p, &k, bin); }
        else if (e->t == IT_IMG) { if (by1 < 0 || by0 > h || e->iw < 1 || e->ih < 1) continue; double q[6] = {e->w / e->iw, 0, 0, e->h / e->ih, e->x, e->y}, t[6]; mul(t, q, m); double dt = t[0] * t[3] - t[1] * t[2]; if (z_fabs(dt) < 1e-12) continue; imgc g = {e->px, e->iw, e->ih, {t[3] / dt, -t[1] / dt, -t[2] / dt, t[0] / dt, (t[2] * t[5] - t[3] * t[4]) / dt, (t[1] * t[4] - t[0] * t[5]) / dt}, 0, 0, 0}; g.du = z_fabs(g.i[0]) + z_fabs(g.i[2]); g.dv = z_fabs(g.i[1]) + z_fabs(g.i[3]); g.near = g.du < 0.25 && g.dv < 0.25; quad(&p, m, e->x, e->y, e->w, e->h); k.at = imgat; k.ctx = &g; zl_fill(&l, c, &p, 0, bin, &k); }
        else if (e->t == IT_PDF && zp_pdfops) { double q[6], t[6]; zp_pdfmat(d, e, q); mul(t, q, m); zp_pdfops->draw(e->pdf, e->iw, t, px, w, h, (bin ? ZPDF_BIN : 0) | ZPDF_PRINT, stop, ctx); } }
    zt_free(&p); zt_free(&o); zc_drop(c); }

/* ---------- trama ---------- */
#define EX 4   /* filas de mas que necesita la trama por arriba y por abajo */
static const u8 *matriz(int c, int hx) {   /* umbrales 0..255 de un mosaico de 4c x 4c puntos (por hx a lo ancho) con 8 celulas a 45 grados */
    static u8 *T[5][3]; if (T[c][hx]) return T[c][hx]; int W = 4 * c * hx, H = 4 * c, N = W * H; u8 *t = malloc(N); float *v = malloc(N * 4); u8 *id = malloc(N); static const u8 ORD[8] = {0, 7, 1, 6, 4, 2, 5, 3};
    for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) { double a = (x + 0.5) / hx, b = y + 0.5, p = (a + b) / (2 * c), q = (a - b) / (2 * c), P = z_floor(p + 0.5), Q = z_floor(q + 0.5); int rp = ((int)P % 4 + 4) % 4, rq = ((int)Q % 4 + 4) % 4; if (rp >= 2) { rp -= 2; rq = (rq + 2) % 4; } id[y * W + x] = ORD[rp * 4 + rq]; v[y * W + x] = (float)(z_cos(6.283185307 * (p - P)) + z_cos(6.283185307 * (q - Q)) - 1e-3 * (a - 4 * c * z_floor(a / (4 * c))) / (4 * c) - 2e-3 * (p - P)); }
    for (int i = 0; i < N; i++) { int r = 0; for (int j = 0; j < N; j++) if (id[j] == id[i] && (v[j] > v[i] || (v[j] == v[i] && j < i))) r++; t[i] = (r * 8 + id[i]) * 255 / N; } free(v); free(id); return T[c][hx] = t; }
void zp_trama(const u32 *l, int st, int w, int y, int c, int hx, u8 *o) {
    static u8 G[256]; if (!G[255]) { for (int i = 0; i < 256; i++) { double a = i / 255.0; G[i] = i < 6 ? 0 : i > 247 ? 255 : (int)(255 * (a * (0.72 + 0.28 * a)) + 0.5); } G[255] = 255; }   /* el toner engorda los puntos: los medios tonos, mas claros */
    const u8 *T = matriz(c, hx) + (y % (4 * c)) * 4 * c * hx; int P = 4 * c * hx; memset(o, 0, (w + 7) / 8); const u32 *a = l - st, *b = l + st;
    #define DK(p) (255 - (int)((((p) >> 16 & 255) * 77 + ((p) >> 8 & 255) * 151 + ((p) & 255) * 28) >> 8))
    for (int x = 0, k = 0; x < w; x++, k = k + 1 == P ? 0 : k + 1) { u32 v = l[x]; if (v == 0xFFFFFF) continue; if (!v) { o[x >> 3] |= 0x80 >> (x & 7); continue; } int q = DK(v), L = x ? DK(l[x - 1]) : q, R = x + 1 < w ? DK(l[x + 1]) : q, U = DK(a[x]), D = DK(b[x]), mn = MIN(MIN(L, R), MIN(U, D));
        if (q >= 105 && q - mn > 70) { o[x >> 3] |= 0x80 >> (x & 7); continue; }   /* borde de letras, lineas y barras: entero */
        if (q >= 165) { int z = q - 80; if ((x >= 4 * hx && (DK(l[x - 2 * hx]) < z || DK(l[x - 4 * hx + (hx > 1)]) < z)) || (x + 4 * hx < w && (DK(l[x + 2 * hx]) < z || DK(l[x + 4 * hx - 1]) < z)) || DK(l[x - 2 * st]) < z || DK(l[x + 2 * st]) < z || DK(l[x - EX * st]) < z || DK(l[x + EX * st]) < z) { o[x >> 3] |= 0x80 >> (x & 7); continue; } }   /* trazos finos oscuros: macizos, sin puntos */
        int s = q + (4 * q - L - R - U - D) / 4; s = s < 0 ? 0 : s > 255 ? 255 : s; if (q < 6) s = 0; if (G[s] > T[k]) o[x >> 3] |= 0x80 >> (x & 7); }
    #undef DK
}

/* ---------- la pagina en bandas ---------- */
static int st_cancel(void *c) { static u32 n; return !(n++ & 255) && zp_cancelled(); }
/* llama a fn con tandas de filas (con EX de mas por arriba y por abajo); r: giro a hoja vertical; ox, oy: primer punto que se manda */
typedef void (*bandfn)(void *ctx, const u32 *row, int st, int y, int rows);
static int bandas(zpdoc *d, int pg, double kx, double ky, int ox, int oy, int W, int H, int vert, int bin, int mult, bandfn fn, void *ctx) {
    double m[6] = {kx, 0, 0, ky, -ox, -oy}; if (vert && d->pw > d->ph) { double q[6] = {0, ky, -kx, 0, d->ph * kx - ox, -oy}; memcpy(m, q, sizeof m); }   /* la hoja apaisada sale girada a la derecha */
    zsys sy; z_sysinfo(&sy); long lim = sy.mem_free > 700000 ? 48l << 20 : sy.mem_free > 250000 ? 24l << 20 : 8l << 20; int n = (int)(lim / 4 / MAX(W, 1)) / mult * mult; n = MAX(mult, MIN(n, (H + mult - 1) / mult * mult)); u32 *px = 0; while (!(px = malloc((long)W * (n + 2 * EX) * 4))) { if (n <= mult) return -12; n = MAX(mult, n / 2 / mult * mult); }
    for (int y = 0; y < H; y += n) { long N = (long)W * (n + 2 * EX); for (long i = 0; i < N; i++) px[i] = 0xFFFFFF; double t[6]; memcpy(t, m, sizeof t); t[5] -= y - EX; zp_draw(d, pg, t, px, W, n + 2 * EX, bin, st_cancel, 0); if (zp_cancelled()) { free(px); return ZP_CANCELADO; } fn(ctx, px + (long)W * EX, W, y, MIN(n, H - y)); } free(px); return 0; }
static int total(zpdoc *d, const zpset *s) { int t = 0; for (int p = 1; p <= d->pages; p++) t += zp_sel_page(s, p); return t; }
static void avisa(int k, int t) { if (zp_avance) zp_avance(zp_avance_ctx, k, t); }

/* vista previa y demas usos de pantalla */
u32 *zp_raster(zpdoc *d, const zpset *s, int pg, int dpi, int *ow, int *oh) { double k = dpi / 72.0, m[6] = {k, 0, 0, k, 0, 0}; int W = MAX(1, (int)(d->pw * k + 0.01)), H = MAX(1, (int)(d->ph * k + 0.01)); u32 *px = malloc((long)W * H * 4); if (!px) return 0; for (long i = 0; i < (long)W * H; i++) px[i] = 0xFFFFFF; zp_draw(d, pg, m, px, W, H, 0, 0, 0); if (s && !s->color) for (long i = 0; i < (long)W * H; i++) px[i] = zp_gray(px[i]); else for (long i = 0; i < (long)W * H; i++) px[i] &= 0xFFFFFF; *ow = W; if (oh) *oh = H; return px; }

/* ---------- PWG Raster (IPP Everywhere) ---------- */
static void pwg_line(ob_t *b, const u8 *l, int npx, int bpp) {
    int i = 0;
    while (i < npx) { int r = 1; while (i + r < npx && r < 128 && !memcmp(l + (i + r) * bpp, l + i * bpp, bpp)) r++;
        if (r > 1) { ob_c(b, r - 1); ob_add(b, l + i * bpp, bpp); i += r; continue; }
        int n = 1; while (i + n < npx && n < 128 && (i + n + 1 >= npx || memcmp(l + (i + n) * bpp, l + (i + n + 1) * bpp, bpp))) n++;
        if (n == 1) { ob_c(b, 0); ob_add(b, l + i * bpp, bpp); } else { ob_c(b, 257 - n); ob_add(b, l + i * bpp, n * bpp); } i += n; }
}
typedef struct { ob_t *b; int W, bpp, rep; u8 *ln, *pv; } pwgc;
static void pwg_flush(pwgc *c) { if (c->rep) { ob_c(c->b, c->rep - 1); pwg_line(c->b, c->pv, c->W, c->bpp); } c->rep = 0; }
static void pwg_rows(void *v, const u32 *r, int st, int y, int n) { pwgc *c = v; for (int j = 0; j < n; j++, r += st) { for (int x = 0; x < c->W; x++) { u32 p = r[x]; if (c->bpp == 3) { c->ln[x * 3] = p >> 16; c->ln[x * 3 + 1] = p >> 8; c->ln[x * 3 + 2] = p; } else c->ln[x] = zp_gray(p) & 255; } if (c->rep && c->rep < 256 && !memcmp(c->ln, c->pv, (long)c->W * c->bpp)) { c->rep++; continue; } pwg_flush(c); u8 *t = c->pv; c->pv = c->ln; c->ln = t; c->rep = 1; } }
long zp_render_pwg(zpdoc *d, const zpset *s, u8 **out) {
    ob_t b = {0}; ob_s(&b, "RaS2"); int dpi = s->dpi > 0 ? s->dpi : 300, col = s->color, bpp = col ? 3 : 1, cp = MAX(1, s->copies), tot = total(d, s) * cp, k = 0; double pw = MIN(d->pw, d->ph), ph = MAX(d->pw, d->ph); int W = (int)(pw * dpi / 72), H = (int)(ph * dpi / 72);
    for (int c = 0; c < cp; c++) for (int p = 1; p <= d->pages; p++) { if (!zp_sel_page(s, p)) continue; avisa(++k, tot);
        u8 h[1796]; memset(h, 0, sizeof h); strcpy((char *)h, "PwgRaster");
        #define P32(o, v) do { u32 v_ = (v); h[o] = v_ >> 24; h[(o) + 1] = v_ >> 16; h[(o) + 2] = v_ >> 8; h[(o) + 3] = v_; } while (0)
        P32(276, dpi); P32(280, dpi); P32(340, 1); P32(352, (u32)pw); P32(356, (u32)ph); P32(372, W); P32(376, H); P32(384, 8); P32(388, bpp * 8); P32(392, W * bpp); P32(396, 0); P32(400, col ? 19 : 18); P32(420, bpp); P32(452, tot); P32(456, 1); P32(460, 1); P32(484, 0);
        strcpy((char *)h + 1732, s->paper == 1 ? "na_letter_8.5x11in" : "iso_a4_210x297mm");
        #undef P32
        ob_add(&b, h, sizeof h); pwgc q = {&b, W, bpp, 0, malloc((long)W * bpp), malloc((long)W * bpp)}; int e = bandas(d, p, dpi / 72.0, dpi / 72.0, 0, 0, W, H, 1, 0, 1, pwg_rows, &q); pwg_flush(&q); free(q.ln); free(q.pv); if (e) { free(b.p); *out = 0; return e; } }
    *out = b.p; return b.n;
}

/* ---------- Samsung SPL2 / QPDL (ML-1640, ML-2240 y otras "GDI" de Samsung) ----------
   Escrito desde la descripcion publica del formato (SpliX, doc/specs-en): bandas de 128 lineas guardadas por columnas, bits invertidos
   (1 = blanco) y compresion 0x11: bloques literales o copias de lo ya escrito a una de las 64 distancias de la tabla de la banda.
   El primer punto que se manda cae en la esquina del margen fisico (10,75 x 15 puntos), no en la del papel. */
#define QB 128
static void qp_comp(ob_t *c, const u8 *d, long n, const u16 *T, int nt) {
    u32 v = 0x09ABCDEF; int ini = 0; for (int i = 0; i < nt; i++) ini = MAX(ini, T[i]); ini = MIN(ini, QB); c->n = 0; ob_add(c, &v, 4); v = ini; ob_add(c, &v, 4); for (int i = 0; i < 64; i++) { u16 p = i < nt ? T[i] : 1; ob_add(c, &p, 2); } ob_add(c, d, ini); long i = ini, lit = -1;
    #define FLUSH() do { while (lit >= 0 && lit < i) { int k = (int)MIN(64, i - lit); ob_c(c, k - 1); ob_add(c, d + lit, k); lit += k; } lit = -1; } while (0)
    while (i < n) { int best = 0, bi = 0, mx = (int)MIN(514l, n - i); for (int q = 0; q < nt && best < mx; q++) { if (T[q] > i) continue; const u8 *a = d + i, *b = a - T[q]; if (best && a[best - 1] != b[best - 1]) continue; int r = 0; while (r < mx && a[r] == b[r]) r++; if (r > best) { best = r; bi = q; } }
        if (best >= 3) { FLUSH(); ob_c(c, 0x80 | ((best - 3) & 0x7F)); ob_c(c, ((best - 3) >> 7 & 3) << 6 | bi); i += best; } else { if (lit < 0) lit = i; i++; } }
    FLUSH();
    #undef FLUSH
}
static void qp_tabla(const u8 *d, long n, u16 *T) {   /* las distancias que mas se repiten en la banda */
    static u32 h[2049]; memset(h, 0, sizeof h); for (long i = 2048; i < n; i += 61) if (d[i] != 0xFF) { u8 v = d[i], w = d[i - 1]; for (int j = 1; j < 2048; j++) if (d[i - j] == v && d[i - j - 1] == w) h[j]++; } h[1] = h[128] = ~0u; h[256] += h[256] ? 1u << 20 : 0; for (int k = 0; k < 64; k++) { int b = 1; for (int j = 1; j <= 2048; j++) if (h[j] > h[b]) b = j; T[k] = h[b] ? b : 1; h[b] = 0; } }
static void qp_band(ob_t *b, const u8 *d, long n, int num, int wpx) {
    static ob_t a, c; static const u16 uno[1] = {1}; u16 T[64]; ob_t *r = &a; qp_comp(&a, d, n, uno, 1); if (a.n > 6000) { qp_tabla(d, n, T); qp_comp(&c, d, n, T, 64); if (c.n < a.n) r = &c; }   /* texto: basta la copia del byte anterior */
    u32 sum = 0; for (long k = 0; k < r->n; k++) sum += r->p[k];
    ob_c(b, 0x0C); ob_c(b, num); ob_be16(b, wpx); ob_be16(b, QB); ob_c(b, 0x11); ob_be32(b, r->n + 4); ob_add(b, r->p, r->n); ob_be32(b, sum);
}
typedef struct { ob_t *b; int W, wb, hx, num, xm, ym; u8 *band, *ln; } qpc;
static void qp_rows(void *v, const u32 *r, int st, int y, int n) { qpc *q = v; for (int j = 0; j < n; j++, r += st) { int k = (y + j) % QB; if (!k) memset(q->band, 0xFF, (long)q->wb * QB); if (y + j < q->ym) { zp_trama(r, st, q->xm, y + j, q->hx == 2 ? 3 : 4, q->hx, q->ln); for (int x = 0; x < (q->xm + 7) / 8; x++) q->band[(long)x * QB + k] = ~q->ln[x]; } if (k == QB - 1) qp_band(q->b, q->band, (long)q->wb * QB, q->num++ & 255, q->wb * 8); } }
long zp_render_qpdl(zpdoc *d, const zpset *s, u8 **out) {
    ob_t b = {0}; const int dpi = 600; int cp = MAX(1, s->copies), fina = s->calidad == 1, hx = fina ? 2 : 1, tot = total(d, s), k = 0; double pw = MIN(d->pw, d->ph), ph = MAX(d->pw, d->ph);
    int wb = ((int)(pw * dpi / 72.0) + 7) / 8 * hx, H = (int)(ph * dpi / 72.0), ox = 96 * hx, oy = 125, alto = H - oy; int nb = H / QB;   /* bandas completas dentro de la hoja: una mas y la ML-1640 imprime "INTERNAL ERROR - FALSE" */
    ob_s(&b, "\x1B%-12345X@PJL ENTER LANGUAGE = QPDL\n");
    for (int p = 1; p <= d->pages; p++) { if (!zp_sel_page(s, p)) continue; avisa(++k, tot);
        u8 h6[17] = {0, 6, cp >> 8, cp, s->paper == 1 ? 0 : 2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0}, h12[17] = {0, 6, cp >> 8, cp, s->paper == 1 ? 0 : 2, (wb * 8) >> 8, wb * 8, alto >> 8, alto, 1, 0, 1, 0, 0, 2, 1, 12}; ob_add(&b, fina ? h12 : h6, 17);
        qpc q = {&b, wb * 8, wb, hx, 0, wb * 8 - 2 * ox, H - 2 * oy, malloc((long)wb * QB), malloc(wb + 1)}; int e = bandas(d, p, hx * dpi / 72.0, dpi / 72.0, ox, oy, wb * 8, nb * QB, 1, 1, QB, qp_rows, &q); free(q.band); free(q.ln); if (e) { free(b.p); *out = 0; return e; }
        ob_c(&b, 1); ob_be16(&b, cp); }
    /* fin del trabajo: tabulador (fin de QPDL) y despues la marca JCL; sin el tabulador la ML-1640
       imprime una hoja "INTERNAL ERROR - FALSE" al final de cada trabajo */
    ob_s(&b, "\t\x1B%-12345X"); *out = b.p; return b.n;
}

/* ---------- PCL 5 (texto con fuentes de la impresora, rectangulos e imagenes en trama; las paginas de PDF, enteras en trama) ---------- */
static int packbits(const u8 *l, int n, u8 *o) { while (n && !l[n - 1]) n--; int k = 0; for (int i = 0; i < n;) { int r = 1; while (i + r < n && r < 128 && l[i + r] == l[i]) r++; if (r > 1) { o[k++] = 257 - r; o[k++] = l[i]; i += r; continue; } int q = 1; while (i + q < n && q < 128 && (i + q + 1 >= n || l[i + q] != l[i + q + 1])) q++; o[k++] = q - 1; memcpy(o + k, l + i, q); k += q; i += q; } return k; }
typedef struct { ob_t *b; int W, dpi, skip; u8 *ln, *pk; } pclc;
static void pcl_rows(void *v, const u32 *r, int st, int y, int n) { pclc *q = v; for (int j = 0; j < n; j++, r += st) { zp_trama(r, st, q->W, y + j, q->dpi >= 600 ? 4 : 2, 1, q->ln); int k = packbits(q->ln, (q->W + 7) / 8, q->pk); if (!k) { q->skip++; continue; } if (q->skip) { ob_f(q->b, "\x1B*b%dY", q->skip); q->skip = 0; } ob_f(q->b, "\x1B*b%dW", k); ob_add(q->b, q->pk, k); } }
long zp_render_pcl(zpdoc *d, const zpset *s, u8 **out) {
    ob_t b = {0}; int land = d->pw > d->ph, tot = total(d, s), kp = 0, rd = s->dpi >= 600 ? 600 : s->dpi == 150 ? 150 : 300; double U = 600 / 72.0, LX = land ? (s->paper == 1 ? 120 : 118) : s->paper == 1 ? 150 : 142;   /* la hoja logica empieza a 1/4 o 1/5 de pulgada del borde */
    ob_s(&b, "\x1B%-12345X@PJL ENTER LANGUAGE=PCL\r\n\x1B" "E"); ob_f(&b, "\x1B&l%dA\x1B&l%dO\x1B&l0E\x1B&l0L\x1B&u600D\x1B&l%dX\x1B(19U\x1B*r0F", s->paper == 1 ? 2 : 26, land, MAX(1, s->copies));
    int first = 1;
    for (int p = 1; p <= d->pages; p++) { if (!zp_sel_page(s, p)) continue; avisa(++kp, tot); if (!first) ob_c(&b, '\f'); first = 0; if (zp_cancelled()) { free(b.p); *out = 0; return ZP_CANCELADO; }
        if (zp_has(d, p, IT_PDF)) { int ox = (int)(LX * rd / 600), W = (int)(d->pw * rd / 72) - 2 * ox, H = (int)(d->ph * rd / 72); ob_f(&b, "\x1B*p0x0Y\x1B*t%dR\x1B*r%dS\x1B*r1A\x1B*b2M", rd, W); pclc q = {&b, W, rd, 0, malloc(W / 8 + 2), malloc(W / 4 + 16)}; int e = bandas(d, p, rd / 72.0, rd / 72.0, ox, 0, W, H, 0, 1, 1, pcl_rows, &q); free(q.ln); free(q.pk); ob_s(&b, "\x1B*rC"); if (e) { free(b.p); *out = 0; return e; } continue; }
        for (int i = zp_page_start(d, p); i >= 0 && i < d->n && d->it[i].t != IT_PAGE; i++) { zpi *e = &d->it[i];
            if (e->t == IT_TEXT) { static const int TF[] = {16602, 16602, 16901, 16901, 4099, 4099}; int sz10 = (int)(e->size * 10 + 0.5); if (e->font >= ZPF_MONO) ob_f(&b, "\x1B(s0p%dh%d.%dv0s%db4099T", (int)(120 / e->size + 0.5), sz10 / 10, sz10 % 10, e->font & 1 ? 3 : 0); else ob_f(&b, "\x1B(s1p%d.%dv0s%db%dT", sz10 / 10, sz10 % 10, e->font & 1 ? 3 : 0, TF[e->font]);
                ob_f(&b, "\x1B*p%dx%dY", (int)(e->x * U - LX), (int)(e->y * U)); const char *q = e->s; int u; while ((u = utf8_next(&q))) if (u >= 32) ob_c(&b, zp_winansi(u)); }
            else if (e->t == IT_RECT || e->t == IT_LINE) { double x0 = e->x, y0 = e->y, w = e->w, h = e->h; u32 c = e->c; if (e->t == IT_LINE) { x0 = MIN(e->x, e->w); y0 = MIN(e->y, e->h); w = MAX(z_fabs(e->w - e->x), e->lw); h = MAX(z_fabs(e->h - e->y), e->lw); }
                for (int pass = 0; pass < (e->t == IT_RECT ? 2 : 1); pass++) { u32 cc = pass ? e->c2 : c; if (cc == ZP_NONE) continue; int g = 100 - (zp_gray(cc) & 255) * 100 / 255; if (g < 3) continue;
                    if (pass) { double t = MAX(e->lw, 0.5); double rr[4][4] = {{x0, y0, w, t}, {x0, y0 + h - t, w, t}, {x0, y0, t, h}, {x0 + w - t, y0, t, h}}; for (int q = 0; q < 4; q++) ob_f(&b, "\x1B*p%dx%dY\x1B*c%da%db%dg%dP", (int)(rr[q][0] * U - LX), (int)(rr[q][1] * U), MAX(1, (int)(rr[q][2] * U)), MAX(1, (int)(rr[q][3] * U)), g, g >= 97 ? 0 : 2); }
                    else ob_f(&b, "\x1B*p%dx%dY\x1B*c%da%db%dg%dP", (int)(x0 * U - LX), (int)(y0 * U), MAX(1, (int)(w * U)), MAX(1, (int)(h * U)), g, g >= 97 ? 0 : 2); } }
            else if (e->t == IT_IMG) { int w = MAX(1, (int)(e->w * rd / 72)), h = MAX(1, (int)(e->h * rd / 72)); zpdoc t = {0}; zpi it[2]; memset(it, 0, sizeof it); it[0].t = IT_PAGE; it[1] = *e; t.it = it; t.n = 2; t.pages = 1; t.pw = e->x + e->w; t.ph = e->y + e->h;   /* la imagen sola, con la misma trama */
                ob_f(&b, "\x1B*p%dx%dY\x1B*t%dR\x1B*r%dS\x1B*r1A\x1B*b2M", (int)(e->x * U - LX), (int)(e->y * U), rd, w); pclc q = {&b, w, rd, 0, malloc(w / 8 + 2), malloc(w / 4 + 16)}; bandas(&t, 1, rd / 72.0, rd / 72.0, (int)(e->x * rd / 72), (int)(e->y * rd / 72), w, h, 0, 1, 1, pcl_rows, &q); free(q.ln); free(q.pk); ob_s(&b, "\x1B*rC"); } } }
    ob_s(&b, "\x1B" "E\x1B%-12345X"); *out = b.p; return b.n;
}

/* ---------- pagina entera como imagen de PostScript (nivel 2): gris en trama a 600 ppp, color a 300 ---------- */
typedef struct { ob_t *b; int W, col, k, lc; u32 v; u8 *ln, *pk; } psc;
static void a85(psc *q, int c) { q->v = q->v << 8 | c; if (++q->k < 4) return; char t[6]; int n = 5; if (!q->v) { t[0] = 'z'; n = 1; } else { u32 v = q->v; for (int i = 4; i >= 0; i--) { t[i] = '!' + v % 85; v /= 85; } } for (int i = 0; i < n; i++) { if (!q->lc && t[i] == '%') ob_c(q->b, ' '); ob_c(q->b, t[i]); if (++q->lc >= 76) { ob_c(q->b, '\n'); q->lc = 0; } } q->v = 0; q->k = 0; }
static void ps_rows(void *v, const u32 *r, int st, int y, int n) { psc *q = v; int L = q->col ? q->W * 3 : (q->W + 7) / 8; for (int j = 0; j < n; j++, r += st) { if (q->col) for (int x = 0; x < q->W; x++) { q->ln[x * 3] = r[x] >> 16; q->ln[x * 3 + 1] = r[x] >> 8; q->ln[x * 3 + 2] = r[x]; } else zp_trama(r, st, q->W, y + j, 4, 1, q->ln);
        for (int i = 0; i < L;) { int z = 1; while (i + z < L && z < 128 && q->ln[i + z] == q->ln[i]) z++; if (z > 2) { a85(q, 257 - z); a85(q, q->ln[i]); i += z; continue; } int c = 1; while (i + c < L && c < 128 && !(i + c + 2 < L && q->ln[i + c] == q->ln[i + c + 1] && q->ln[i + c] == q->ln[i + c + 2])) c++; a85(q, c - 1); for (int x = 0; x < c; x++) a85(q, q->ln[i + x]); i += c; } } }
int zp_ps_page(zpdoc *d, const zpset *s, int pg, ob_t *b) {
    int col = s->color, r = col ? 300 : 600, W = (int)(d->pw * r / 72), H = (int)(d->ph * r / 72); ob_f(b, "gsave %d %d scale\n/%s setcolorspace\n<< /ImageType 1 /Width %d /Height %d /BitsPerComponent %d /Decode [%s] /ImageMatrix [%d 0 0 -%d 0 %d]\n/DataSource currentfile /ASCII85Decode filter /RunLengthDecode filter >> image\n", (int)(d->pw + 0.5), (int)(d->ph + 0.5), col ? "DeviceRGB" : "DeviceGray", W, H, col ? 8 : 1, col ? "0 1 0 1 0 1" : "1 0", W, H, H);
    psc q = {b, W, col, 0, 0, 0, malloc(W * 3 + 8), 0}; int e = bandas(d, pg, r / 72.0, r / 72.0, 0, 0, W, H, 0, !col, 1, ps_rows, &q); a85(&q, 128); if (q.k) { int k = q.k; while (q.k) { q.v <<= 8; if (++q.k == 4) break; } u32 v = q.v; char t[5]; for (int i = 4; i >= 0; i--) { t[i] = '!' + v % 85; v /= 85; } ob_add(b, t, k + 1); } ob_s(b, "~>\ngrestore\n"); free(q.ln); return e; }
