/* Dibujo de trazados: relleno por cobertura exacta de cada pixel, plumas con esquinas y remates, recortes y mezclas. */
#include "zpdf.h"
#define FMIN(a, b) ((a) < (b) ? (a) : (b))
#define FMAX(a, b) ((a) > (b) ? (a) : (b))
static inline int ifl(double v) { int i = (int)v; return v < i ? i - 1 : i; }

/* ---------- construir ---------- */
void zt_reset(zpath *p) { p->n = p->ns = 0; }
void zt_free(zpath *p) { free(p->v); free(p->s); free(p->cl); memset(p, 0, sizeof *p); }
static void pt(zpath *p, double x, double y) {
    if (p->n == p->cap) { p->cap = p->cap ? p->cap * 2 : 64; p->v = realloc(p->v, p->cap * sizeof(zpt)); }
    if (!(x > -1e7)) x = -1e7; if (!(x < 1e7)) x = 1e7; if (!(y > -1e7)) y = -1e7; if (!(y < 1e7)) y = 1e7;   /* tambien quita los que no son numeros */
    p->v[p->n].x = x; p->v[p->n++].y = y;
}
void zt_move(zpath *p, double x, double y) {
    if (p->ns && p->n - p->s[p->ns - 1] == 1 && !p->cl[p->ns - 1]) p->n--;   /* un punto suelto antes de otro no cuenta */
    else { if (p->ns == p->cs) { p->cs = p->cs ? p->cs * 2 : 16; p->s = realloc(p->s, p->cs * sizeof(int)); p->cl = realloc(p->cl, p->cs); } p->s[p->ns] = p->n; p->cl[p->ns++] = 0; }
    pt(p, x, y);
}
void zt_line(zpath *p, double x, double y) { if (!p->ns) { zt_move(p, x, y); return; } if (p->cl[p->ns - 1]) { zpt a = p->v[p->s[p->ns - 1]]; zt_move(p, a.x, a.y); } pt(p, x, y); }
void zt_curve(zpath *p, double x1, double y1, double x2, double y2, double x3, double y3) {
    if (!p->ns) zt_move(p, x1, y1); if (p->cl[p->ns - 1]) { zpt a = p->v[p->s[p->ns - 1]]; zt_move(p, a.x, a.y); }
    double x0 = p->v[p->n - 1].x, y0 = p->v[p->n - 1].y, dx = FMAX(z_fabs(x0 - 2 * x1 + x2), z_fabs(x1 - 2 * x2 + x3)), dy = FMAX(z_fabs(y0 - 2 * y1 + y2), z_fabs(y1 - 2 * y2 + y3));
    double e = FMIN(dx + dy, 4e6); int k = (int)z_sqrt(e * 6) + 1; if (k > 200) k = 200;   /* error por debajo de una octava parte de pixel */
    for (int i = 1; i < k; i++) { double t = (double)i / k, u = 1 - t, a = u * u * u, b = 3 * u * u * t, c = 3 * u * t * t, d = t * t * t; pt(p, a * x0 + b * x1 + c * x2 + d * x3, a * y0 + b * y1 + c * y2 + d * y3); }
    pt(p, x3, y3);
}
void zt_quad(zpath *p, double x1, double y1, double x2, double y2) { if (!p->ns) zt_move(p, x1, y1); zpt a = p->v[p->n - 1]; zt_curve(p, a.x + (x1 - a.x) * 2 / 3, a.y + (y1 - a.y) * 2 / 3, x2 + (x1 - x2) * 2 / 3, y2 + (y1 - y2) * 2 / 3, x2, y2); }
void zt_close(zpath *p) { if (p->ns) p->cl[p->ns - 1] = 1; }
int zt_rect(const zpath *p, double *r) {
    if (p->ns != 1) return 0; int n = p->n - p->s[0]; const zpt *v = p->v + p->s[0]; if (n == 5 && z_fabs(v[4].x - v[0].x) < 1e-3 && z_fabs(v[4].y - v[0].y) < 1e-3) n = 4; if (n != 4) return 0;
    #define EQ(a, b) (z_fabs((a) - (b)) < 0.02)
    if (!((EQ(v[0].x, v[1].x) && EQ(v[1].y, v[2].y) && EQ(v[2].x, v[3].x) && EQ(v[3].y, v[0].y)) || (EQ(v[0].y, v[1].y) && EQ(v[1].x, v[2].x) && EQ(v[2].y, v[3].y) && EQ(v[3].x, v[0].x)))) return 0;
    #undef EQ
    r[0] = FMIN(v[0].x, v[2].x); r[1] = FMIN(v[0].y, v[2].y); r[2] = FMAX(v[0].x, v[2].x); r[3] = FMAX(v[0].y, v[2].y); return 1;
}

/* ---------- pluma: cada segmento, esquina y remate es un poligono convexo; se rellenan juntos ---------- */
typedef struct { zpath *o; double a, b, c, d; } pen_t;   /* de coordenadas de pluma a pixeles */
static void poly(pen_t *k, const double *q, int n) {   /* siempre con el mismo sentido de giro, para que los solapes sumen y no se anulen */
    double ar = 0, x[40], y[40]; if (n > 40) n = 40; for (int i = 0; i < n; i++) { x[i] = k->a * q[i * 2] + k->c * q[i * 2 + 1]; y[i] = k->b * q[i * 2] + k->d * q[i * 2 + 1]; }
    for (int i = 0; i < n; i++) { int j = (i + 1) % n; ar += x[i] * y[j] - x[j] * y[i]; } if (ar == 0) return;
    for (int i = 0; i < n; i++) { int j = ar > 0 ? i : n - 1 - i; if (i) zt_line(k->o, x[j], y[j]); else zt_move(k->o, x[j], y[j]); } zt_close(k->o);
}
static void disc(pen_t *k, double x, double y, double r, int nseg) { double q[80]; for (int i = 0; i < nseg; i++) { double t = 6.283185307179586 * i / nseg; q[i * 2] = x + r * z_cos(t); q[i * 2 + 1] = y + r * z_sin(t); } poly(k, q, nseg); }
static void seg(pen_t *k, zpt a, zpt b, double r) { double dx = b.x - a.x, dy = b.y - a.y, l = z_sqrt(dx * dx + dy * dy); if (l < 1e-9) return; dx *= r / l; dy *= r / l; double q[8] = {a.x - dy, a.y + dx, b.x - dy, b.y + dx, b.x + dy, b.y - dx, a.x + dy, a.y - dx}; poly(k, q, 4); }
static void join(pen_t *k, zpt a, zpt b, zpt c, double r, const zpen *pn, int ns) {
    double ux = b.x - a.x, uy = b.y - a.y, vx = c.x - b.x, vy = c.y - b.y, lu = z_sqrt(ux * ux + uy * uy), lv = z_sqrt(vx * vx + vy * vy); if (lu < 1e-9 || lv < 1e-9) return; ux /= lu; uy /= lu; vx /= lv; vy /= lv;
    double cr = ux * vy - uy * vx, dt = ux * vx + uy * vy; if (z_fabs(cr) < 1e-4 && dt > 0) return; if (pn->join == 1) { disc(k, b.x, b.y, r, ns); return; }
    double s = cr > 0 ? -1 : 1, p[8]; p[0] = b.x; p[1] = b.y; p[2] = b.x - s * uy * r; p[3] = b.y + s * ux * r; p[4] = b.x - s * vy * r; p[5] = b.y + s * vx * r;   /* lado de fuera de la esquina */
    double h2 = (1 + dt) / 2; if (pn->join == 0 && h2 > 1e-9 && 1 / h2 <= pn->miter * pn->miter) { double mx = -(uy + vy) * s, my = (ux + vx) * s, ml = z_sqrt(mx * mx + my * my), L = r / z_sqrt(h2); p[6] = p[4]; p[7] = p[5]; p[4] = b.x + mx / ml * L; p[5] = b.y + my / ml * L; poly(k, p, 4); } else poly(k, p, 3);
}
static void capp(pen_t *k, zpt a, zpt b, double r, int cap, int ns) { /* remate en a, saliendo de b */ if (!cap) return; if (cap == 1) { disc(k, a.x, a.y, r, ns); return; } double dx = a.x - b.x, dy = a.y - b.y, l = z_sqrt(dx * dx + dy * dy); if (l < 1e-9) return; zpt e = {a.x + dx / l * r, a.y + dy / l * r}; seg(k, a, e, r); }
static void line_(pen_t *k, const zpt *v, int n, int closed, double r, const zpen *pn, int ns) {
    zpt *w = malloc((n + 1) * sizeof *w); int m = 0; for (int i = 0; i < n; i++) if (!m || z_fabs(v[i].x - w[m - 1].x) + z_fabs(v[i].y - w[m - 1].y) > 1e-7) w[m++] = v[i];
    if (closed && m > 1 && z_fabs(w[0].x - w[m - 1].x) + z_fabs(w[0].y - w[m - 1].y) <= 1e-7) m--;
    if (m < 2) { if (m && pn->cap == 1) disc(k, w[0].x, w[0].y, r, ns); else if (m && pn->cap == 2) { zpt a = {w[0].x - r, w[0].y}, b = {w[0].x + r, w[0].y}; seg(k, a, b, r); } free(w); return; }
    for (int i = 0; i + 1 < m; i++) seg(k, w[i], w[i + 1], r); if (closed && m > 2) seg(k, w[m - 1], w[0], r);
    for (int i = 1; i + 1 < m; i++) join(k, w[i - 1], w[i], w[i + 1], r, pn, ns);
    if (closed && m > 2) { join(k, w[m - 2], w[m - 1], w[0], r, pn, ns); join(k, w[m - 1], w[0], w[1], r, pn, ns); } else { capp(k, w[0], w[1], r, pn->cap, ns); capp(k, w[m - 1], w[m - 2], r, pn->cap, ns); }
    free(w);
}
void zt_stroke(zpath *o, const zpath *p, const zpen *pn, const double *m) {
    double a = m[0], b = m[1], c = m[2], d = m[3], det = a * d - b * c, sc = z_sqrt(z_fabs(det)), w = pn->w; if (sc < 1e-9) { a = d = 1; b = c = 0; det = sc = 1; }
    double mn = pn->min > 0 ? pn->min : 1; if (w * sc < mn) { w = mn / sc; double lo = FMIN(z_sqrt(a * a + b * b), z_sqrt(c * c + d * d)); if (lo > 1e-9 && sc / lo > 1.5) { a = d = 1; b = c = 0; det = 1; w = mn; } }   /* nunca tan fina que se pierda */
    pen_t k = {o, a, b, c, d}; double r = w / 2; int ns = (int)FMIN(z_sqrt(r * z_sqrt(z_fabs(det))) * 5, 40.0) + 8; if (ns > 40) ns = 40; zpt *u = malloc((p->n + 2) * sizeof *u); for (int i = 0; i < p->n; i++) { double x = p->v[i].x, y = p->v[i].y; u[i].x = (x * d - y * c) / det; u[i].y = (y * a - x * b) / det; }
    /* la unidad de los guiones es la del usuario: si la pluma paso a pixeles, se ajusta */
    double du = (a == 1 && d == 1 && b == 0 && c == 0) ? sc : 1, tot = 0; for (int i = 0; i < pn->ndash; i++) tot += pn->dash[i] * du;
    for (int s = 0; s < p->ns; s++) {
        int i0 = p->s[s], n = (s + 1 < p->ns ? p->s[s + 1] : p->n) - i0; if (n < 1) continue;
        if (!pn->ndash || tot < 1e-6 || tot * sc < 0.2) { line_(&k, u + i0, n, p->cl[s], r, pn, ns); continue; }
        double ph = pn->phase * du; int di = 0; while (ph < 0) ph += tot * 2; while (ph >= tot * 2) ph -= tot * 2 * z_floor(ph / (tot * 2)); while (ph >= pn->dash[di % pn->ndash] * du) { ph -= pn->dash[di % pn->ndash] * du; di++; }
        double left = pn->dash[di % pn->ndash] * du - ph; int on = !(di & 1), cn = 0, N = n + (p->cl[s] ? 1 : 0); zpt *q = malloc((N + 2) * sizeof *q); if (on) q[cn++] = u[i0]; long guard = 0;
        for (int i = 1; i < N; i++) { zpt A = u[i0 + i - 1], B = u[i0 + (i % n)]; double dx = B.x - A.x, dy = B.y - A.y, l = z_sqrt(dx * dx + dy * dy), t = 0; while (l - t > left && guard++ < 400000) { t += left; zpt X = {A.x + dx * t / l, A.y + dy * t / l}; if (on) { q[cn++] = X; line_(&k, q, cn, 0, r, pn, ns); cn = 0; } else { cn = 0; q[cn++] = X; } on = !on; di++; left = pn->dash[di % pn->ndash] * du; if (left <= 0) left = 1e-9; } left -= l - t; if (on) q[cn++] = B; }
        if (on && cn > 1) line_(&k, q, cn, 0, r, pn, ns); free(q);
    }
    free(u);
}

/* ---------- relleno ---------- */
typedef struct { float x0, y0, x1, y1; int dir, next; } edge_t;
typedef void (*span_f)(void *ctx, int y, int x0, int x1, const u8 *cov);
static edge_t *E; static int cE; static float *A; static int cA; static int *Bk; static int cB; static u8 *Cv;
/* suma en A[] la parte de un segmento que cae en una fila; d es el alto con signo */
static void acc(double xa, double xb, double d, int W, int *lo, int *hi) {
    if (xa > xb) { double t = xa; xa = xb; xb = t; }
    if (xb <= 0) { A[0] += d; *lo = 0; if (*hi < 1) *hi = 1; return; } if (xa >= W) { if (*hi < W) *hi = W; return; }
    if (xa < 0) { double f = -xa / (xb - xa); A[0] += d * f; d -= d * f; xa = 0; *lo = 0; } if (xb > W) { double f = (xb - W) / (xb - xa); d -= d * f; xb = W; }   /* lo que sale por la derecha no tapa nada */
    int i0 = (int)xa, i1 = (int)xb; if (i0 >= W) i0 = W - 1; if (i0 < *lo) *lo = i0; if (i1 + 2 > *hi) *hi = i1 + 2;
    if (i1 == i0 || xb - xa < 1e-6) { double f = (xa + xb) / 2 - i0; A[i0] += d * (1 - f); A[i0 + 1] += d * f; return; }
    double s = d / (xb - xa), x = xa; for (int i = i0; i <= i1; i++) { double e = i + 1 < xb ? i + 1 : xb, w = e - x; if (w <= 0) break; double q = s * w, f = (x + e) / 2 - i; A[i] += q * (1 - f); A[i + 1] += q * f; x = e; }
}
static void scan(const zpath *p, int eo, int bin, int X0, int Y0, int X1, int Y1, span_f fn, void *ctx) {
    int W = X1 - X0, H = Y1 - Y0; if (W <= 0 || H <= 0 || p->n < 2) return;
    if (p->n + p->ns + 4 > cE) { cE = p->n + p->ns + 1024; free(E); E = malloc((long)cE * sizeof *E); } if (W + 8 > cA) { cA = W + 1024; free(A); free(Cv); A = calloc(cA, sizeof *A); Cv = malloc(cA); } if (H + 1 > cB) { cB = H + 1024; free(Bk); Bk = malloc(cB * sizeof *Bk); }
    int ne = 0, ymin = H, ymax = 0; for (int i = 0; i < H; i++) Bk[i] = -1;
    for (int s = 0; s < p->ns; s++) { int i0 = p->s[s], n = (s + 1 < p->ns ? p->s[s + 1] : p->n) - i0; if (n < 2) continue;
        for (int i = 0; i < n; i++) { zpt a = p->v[i0 + i], b = p->v[i0 + (i + 1 == n ? 0 : i + 1)]; if (a.y == b.y) continue; float y0 = a.y - Y0, y1 = b.y - Y0, x0 = a.x - X0, x1 = b.x - X0; int dir = 1; if (y0 > y1) { float t = y0; y0 = y1; y1 = t; t = x0; x0 = x1; x1 = t; dir = -1; } if (y1 <= 0 || y0 >= H) continue;
            if (y0 < 0) { x0 += (x1 - x0) * (0 - y0) / (y1 - y0); y0 = 0; } if (y1 > H) { x1 = x0 + (x1 - x0) * (H - y0) / (y1 - y0); y1 = H; } int k = (int)y0; if (k >= H) continue; edge_t *e = &E[ne]; e->x0 = x0; e->y0 = y0; e->x1 = x1; e->y1 = y1; e->dir = dir; e->next = Bk[k]; Bk[k] = ne++; if (k < ymin) ymin = k; int m = (int)y1 + 1; if (m > ymax) ymax = m; } }
    if (!ne) return; if (ymax > H) ymax = H; int act = -1;
    for (int y = ymin; y < ymax; y++) {
        for (int i = Bk[y]; i >= 0;) { int nx = E[i].next; E[i].next = act; act = i; i = nx; } int lo = W, hi = 0, *pp = &act;
        while (*pp >= 0) { edge_t *e = &E[*pp]; double ya = e->y0 > y ? e->y0 : y, yb = e->y1 < y + 1 ? e->y1 : y + 1; if (yb > ya) { double k = (e->x1 - e->x0) / (e->y1 - e->y0); acc(e->x0 + (ya - e->y0) * k, e->x0 + (yb - e->y0) * k, (yb - ya) * e->dir, W, &lo, &hi); } if (e->y1 <= y + 1) *pp = e->next; else pp = &e->next; }
        if (hi > W) hi = W; if (lo >= hi) { A[W] = A[W + 1] = 0; continue; } float c = 0; int any = 0;
        for (int x = lo; x < hi; x++) { c += A[x]; A[x] = 0; float t = c < 0 ? -c : c; if (eo) { t -= 2 * (int)(t / 2); if (t > 1) t = 2 - t; } else if (t > 1) t = 1; int v = bin ? (t >= 0.5f ? 255 : 0) : (int)(t * 255 + 0.5f); Cv[x] = v; any |= v; }
        for (int x = hi; x < W + 2 && x < hi + 3; x++) A[x] = 0; A[W] = A[W + 1] = 0;
        if (any) { while (lo < hi && !Cv[lo]) lo++; while (hi > lo && !Cv[hi - 1]) hi--; fn(ctx, y + Y0, lo + X0, hi + X0, Cv + lo); }
    }
}

/* ---------- recortes ---------- */
zclip *zc_rect(int x0, int y0, int x1, int y1) { zclip *c = calloc(1, sizeof *c); c->ref = 1; c->x0 = x0; c->y0 = y0; c->x1 = MAX(x0, x1); c->y1 = MAX(y0, y1); return c; }
zclip *zc_keep(zclip *c) { c->ref++; return c; }
void zc_drop(zclip *c) { if (c && !--c->ref) { free(c->m); free(c); } }
static void bbox(const zpath *p, int *r) { double x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9; for (int i = 0; i < p->n; i++) { zpt v = p->v[i]; if (v.x < x0) x0 = v.x; if (v.x > x1) x1 = v.x; if (v.y < y0) y0 = v.y; if (v.y > y1) y1 = v.y; } r[0] = ifl(x0); r[1] = ifl(y0); r[2] = ifl(x1) + 1; r[3] = ifl(y1) + 1; }
static void cl_span(void *ctx, int y, int x0, int x1, const u8 *cov) { zclip *n = ((zclip **)ctx)[0], *c = ((zclip **)ctx)[1]; u8 *o = n->m + (long)(y - n->y0) * (n->x1 - n->x0) + x0 - n->x0; if (!c->m) { memcpy(o, cov, x1 - x0); return; } const u8 *q = c->m + (long)(y - c->y0) * (c->x1 - c->x0) + x0 - c->x0; for (int i = 0; i < x1 - x0; i++) o[i] = cov[i] == 255 ? q[i] : q[i] == 255 ? cov[i] : cov[i] * q[i] / 255; }
zclip *zc_path(zclip *c, const zpath *p, int eo, int bin) {
    int b[4] = {0, 0, 0, 0}; double r[4]; if (p->n) bbox(p, b); int rect = zt_rect(p, r); if (rect) for (int i = 0; i < 4; i++) b[i] = ifl(r[i] + 0.5); if (rect) { if (b[2] == b[0] && r[2] > r[0]) { b[0] = ifl(r[0]); b[2] = b[0] + 1; } if (b[3] == b[1] && r[3] > r[1]) { b[1] = ifl(r[1]); b[3] = b[1] + 1; } }
    zclip *n = zc_rect(MAX(c->x0, b[0]), MAX(c->y0, b[1]), MIN(c->x1, b[2]), MIN(c->y1, b[3])); int w = n->x1 - n->x0, h = n->y1 - n->y0;
    if (w <= 0 || h <= 0) { n->x1 = n->x0; n->y1 = n->y0; } else if (rect && !c->m) ; else { n->m = calloc((long)w * h, 1); if (!n->m) { n->x1 = n->x0; } else if (rect) for (int y = 0; y < h; y++) memcpy(n->m + (long)y * w, c->m + (long)(y + n->y0 - c->y0) * (c->x1 - c->x0) + n->x0 - c->x0, w); else { zclip *v[2] = {n, c}; scan(p, eo, bin, n->x0, n->y0, n->x1, n->y1, cl_span, v); } }
    zc_drop(c); return n;
}

/* ---------- mezclas ---------- */
static inline int mul8(int a, int b) { int t = a * b + 128; return (t + (t >> 8)) >> 8; }
static int bl1(int m, int b, int s) {
    switch (m) {
    case ZB_MULTIPLY: return mul8(b, s); case ZB_SCREEN: return b + s - mul8(b, s); case ZB_OVERLAY: return b < 128 ? mul8(2 * b, s) : 255 - mul8(2 * (255 - b), 255 - s); case ZB_HARD: return s < 128 ? mul8(2 * s, b) : 255 - mul8(2 * (255 - s), 255 - b);
    case ZB_DARKEN: return MIN(b, s); case ZB_LIGHTEN: return MAX(b, s); case ZB_DODGE: return !b ? 0 : s >= 255 ? 255 : MIN(255, b * 255 / (255 - s)); case ZB_BURN: return b >= 255 ? 255 : !s ? 0 : 255 - MIN(255, (255 - b) * 255 / s);
    case ZB_SOFT: { double B = b / 255.0, S = s / 255.0, r; if (S <= 0.5) r = B - (1 - 2 * S) * B * (1 - B); else { double D = B <= 0.25 ? ((16 * B - 12) * B + 4) * B : z_sqrt(B); r = B + (2 * S - 1) * (D - B); } return (int)(r * 255 + 0.5); }
    case ZB_DIFF: return b > s ? b - s : s - b; case ZB_EXCL: return b + s - 2 * mul8(b, s); }
    return s;
}
static int lumi(const int *c) { return (c[0] * 77 + c[1] * 151 + c[2] * 28) >> 8; }
static void setlum(int *c, int l) { int d = l - lumi(c); for (int i = 0; i < 3; i++) c[i] += d; int L = lumi(c), n = MIN(c[0], MIN(c[1], c[2])), x = MAX(c[0], MAX(c[1], c[2])); if (n < 0 && L != n) for (int i = 0; i < 3; i++) c[i] = L + (c[i] - L) * L / (L - n); if (x > 255 && x != L) for (int i = 0; i < 3; i++) c[i] = L + (c[i] - L) * (255 - L) / (x - L); }
static int satu(const int *c) { return MAX(c[0], MAX(c[1], c[2])) - MIN(c[0], MIN(c[1], c[2])); }
static void setsat(int *c, int s) { int n = MIN(c[0], MIN(c[1], c[2])), x = MAX(c[0], MAX(c[1], c[2])); for (int i = 0; i < 3; i++) c[i] = x > n ? (c[i] - n) * s / (x - n) : 0; }
static u32 blend(int m, u32 back, u32 src) {   /* colores 0x00RRGGBB opacos */
    int b[3] = {(back >> 16) & 255, (back >> 8) & 255, back & 255}, s[3] = {(src >> 16) & 255, (src >> 8) & 255, src & 255};
    if (m < ZB_HUE) return bl1(m, b[0], s[0]) << 16 | bl1(m, b[1], s[1]) << 8 | bl1(m, b[2], s[2]);
    int r[3]; if (m == ZB_HUE) { memcpy(r, s, sizeof r); setsat(r, satu(b)); setlum(r, lumi(b)); } else if (m == ZB_SAT) { memcpy(r, b, sizeof r); setsat(r, satu(s)); setlum(r, lumi(b)); } else if (m == ZB_COLOR) { memcpy(r, s, sizeof r); setlum(r, lumi(b)); } else { memcpy(r, b, sizeof r); setlum(r, lumi(s)); }
    for (int i = 0; i < 3; i++) r[i] = MAX(0, MIN(255, r[i])); return r[0] << 16 | r[1] << 8 | r[2];
}
static inline void put(u32 *d, int tr, u32 c, int a, int bm) {   /* c: 0x00RRGGBB; a: 0-255 */
    if (!a) return; u32 o = *d;
    if (bm) { if (!tr) c = blend(bm, o, c); else { int ab = o >> 24; if (ab) { u32 b = o & 0xFFFFFF; if (ab < 255) b = MIN(255u, ((o >> 16) & 255) * 255 / ab) << 16 | MIN(255u, ((o >> 8) & 255) * 255 / ab) << 8 | MIN(255u, (o & 255) * 255 / ab); u32 x = blend(bm, b, c); c = (u32)(mul8((c >> 16) & 255, 255 - ab) + mul8((x >> 16) & 255, ab)) << 16 | (u32)(mul8((c >> 8) & 255, 255 - ab) + mul8((x >> 8) & 255, ab)) << 8 | (u32)(mul8(c & 255, 255 - ab) + mul8(x & 255, ab)); } } }
    if (a == 255) { *d = tr ? c | 0xFF000000u : c; return; } int i = 255 - a;
    u32 r = mul8((c >> 16) & 255, a) + mul8((o >> 16) & 255, i), g = mul8((c >> 8) & 255, a) + mul8((o >> 8) & 255, i), b = mul8(c & 255, a) + mul8(o & 255, i); if (r > 255) r = 255; if (g > 255) g = 255; if (b > 255) b = 255;
    *d = r << 16 | g << 8 | b | (tr ? (u32)MIN(255, a + mul8(o >> 24, i)) << 24 : 0);
}
static inline int smask(const zlay *m, int x, int y) { x -= m->x0; y -= m->y0; return x < 0 || y < 0 || x >= m->w || y >= m->h ? 0 : m->px[(long)y * m->w + x] & 255; }
void zl_span(zlay *l, const zclip *c, int y, int x0, int x1, const u8 *cov, const zpaint *k) {
    int cx0 = MAX(c->x0, l->x0), cx1 = MIN(c->x1, l->x0 + l->w); if (y < c->y0 || y >= c->y1 || y < l->y0 || y >= l->y0 + l->h) return; if (x0 < cx0) { if (cov) cov += cx0 - x0; x0 = cx0; } if (x1 > cx1) x1 = cx1; if (x0 >= x1) return;
    u32 *d = l->px + (long)(y - l->y0) * l->w - l->x0; const u8 *m = c->m ? c->m + (long)(y - c->y0) * (c->x1 - c->x0) - c->x0 : 0;
    if (!k->at && !k->bm && !k->sm && !m && k->alpha == 255) { u32 v = (k->rgb & 0xFFFFFF) | (l->tr ? 0xFF000000u : 0); if (!cov) { for (int x = x0; x < x1; x++) d[x] = v; return; } for (int x = x0; x < x1; x++) { int a = cov[x - x0]; if (a == 255) d[x] = v; else if (a) put(d + x, l->tr, k->rgb, a, 0); } return; }
    u32 fl[256]; int f0 = 0, f1 = 0;   /* fl: colores ya calculados de f0 a f1-1 */
    for (int x = x0; x < x1; x++) { int a = cov ? cov[x - x0] : 255; if (!a) continue; if (m) { if (!m[x]) continue; a = mul8(a, m[x]); } if (k->sm) a = mul8(a, smask(k->sm, x, y)); if (!a) continue; u32 v = k->rgb; if (k->at) { if (k->fila) { if (x >= f1) { f0 = x; f1 = MIN(x1, x + 256); k->fila(k->ctx, x, y, f1 - x, fl); } v = fl[x - f0]; } else v = k->at(k->ctx, x, y); int va = v >> 24; if (!va) continue; if (va < 255) a = mul8(a, va); } if (k->alpha != 255) a = mul8(a, k->alpha); put(d + x, l->tr, v & 0xFFFFFF, a, k->bm); }
}
typedef struct { zlay *l; const zclip *c; const zpaint *k; } fl_t;
static void fl_span(void *ctx, int y, int x0, int x1, const u8 *cov) { fl_t *f = ctx; zl_span(f->l, f->c, y, x0, x1, cov, f->k); }
void zl_fill(zlay *l, const zclip *c, const zpath *p, int eo, int bin, const zpaint *k) {
    if (!p->n || c->x0 >= c->x1 || c->y0 >= c->y1) return; double r[4]; int b[4];
    if (zt_rect(p, r) && (bin || r[2] - r[0] < 1 || r[3] - r[1] < 1)) {   /* rectangulos rectos: a pixeles enteros al imprimir; los muy finos (filetes, barras de codigos) nunca desaparecen */
        if (bin) { for (int i = 0; i < 4; i++) b[i] = ifl(r[i] + 0.5); if (b[2] == b[0]) { b[0] = ifl((r[0] + r[2]) / 2); b[2] = b[0] + 1; } if (b[3] == b[1]) { b[1] = ifl((r[1] + r[3]) / 2); b[3] = b[1] + 1; } for (int y = MAX(b[1], c->y0); y < MIN(b[3], c->y1); y++) zl_span(l, c, y, b[0], b[2], 0, k); return; }
        static zpath q; zt_reset(&q); if (r[2] - r[0] < 0.6) { double m = (r[0] + r[2]) / 2; r[0] = m - 0.3; r[2] = m + 0.3; } if (r[3] - r[1] < 0.6) { double m = (r[1] + r[3]) / 2; r[1] = m - 0.3; r[3] = m + 0.3; } zt_move(&q, r[0], r[1]); zt_line(&q, r[2], r[1]); zt_line(&q, r[2], r[3]); zt_line(&q, r[0], r[3]); fl_t f = {l, c, k}; bbox(&q, b); scan(&q, 0, 0, MAX(b[0], c->x0), MAX(b[1], c->y0), MIN(b[2], c->x1), MIN(b[3], c->y1), fl_span, &f); return; }
    bbox(p, b); fl_t f = {l, c, k}; scan(p, eo, bin, MAX(b[0], c->x0), MAX(b[1], c->y0), MIN(b[2], c->x1), MIN(b[3], c->y1), fl_span, &f);
}
void zl_merge(zlay *l, const zclip *c, const zlay *g, const zpaint *k) {
    int X0 = MAX(MAX(c->x0, l->x0), g->x0), X1 = MIN(MIN(c->x1, l->x0 + l->w), g->x0 + g->w), Y0 = MAX(MAX(c->y0, l->y0), g->y0), Y1 = MIN(MIN(c->y1, l->y0 + l->h), g->y0 + g->h);
    for (int y = Y0; y < Y1; y++) { const u32 *s = g->px + (long)(y - g->y0) * g->w - g->x0; u32 *d = l->px + (long)(y - l->y0) * l->w - l->x0; const u8 *m = c->m ? c->m + (long)(y - c->y0) * (c->x1 - c->x0) - c->x0 : 0;
        for (int x = X0; x < X1; x++) { u32 v = s[x]; int a = v >> 24; if (!a) continue; u32 col = v & 0xFFFFFF; if (a < 255) col = MIN(255u, ((v >> 16) & 255) * 255 / a) << 16 | MIN(255u, ((v >> 8) & 255) * 255 / a) << 8 | MIN(255u, (v & 255) * 255 / a); if (m) a = mul8(a, m[x]); if (k->alpha != 255) a = mul8(a, k->alpha); if (k->sm) a = mul8(a, smask(k->sm, x, y)); put(d + x, l->tr, col, a, k->bm); } }
}
