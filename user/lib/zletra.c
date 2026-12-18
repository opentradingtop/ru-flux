/* Letras de contorno: TrueType (glyf), OpenType y CFF (Type 2) y Type 1. Sin ajuste a la rejilla: se dibuja el contorno exacto,
   que es lo que pide la impresion. Todas las posiciones se comprueban: una letra estropeada da un glifo vacio, nunca una lectura fuera. */
#include "zpdf.h"
#include "zp_glifos.h"
typedef struct { long off; int n, sz; long data; } cidx;   /* INDEX de CFF */
typedef struct { const u8 *p; int n; } cs_t;
struct zfont {
    const u8 *d, *td; long n; int own, kind, ngl, upem;   /* td: el archivo entero; d, n: la tabla CFF, si la hay */
    zout **gl; double fm[6];
    /* TrueType */ long glyf, loca, hmtx, cmapo, post; long glyfn, hmtxn, cmapn, postn, locan; int nhm, locfmt;
    /* CFF */ cidx cs, gs, str; u16 *chs; int cid, nfd; u8 *fds; struct { cidx ls; double dw, nw, fm[6]; int hasfm; } *fd; u16 cenc[256]; int stdenc;
    /* Type 1 */ u8 *t1; cs_t *subr; int nsubr; char **gname; cs_t *gcs; int leniv; char *enc1[256];
};
static u32 u16b(const u8 *p) { return p[0] << 8 | p[1]; } static u32 u32b(const u8 *p) { return (u32)p[0] << 24 | p[1] << 16 | p[2] << 8 | p[3]; } static int s16b(const u8 *p) { return (short)u16b(p); }
#define OK(o, l) ((o) >= 0 && (l) >= 0 && (i64)(o) + (l) <= f->n)

/* ---------- nombres ---------- */
static const char **zgn; static const char **zgs;
static void names(void) { if (zgn) return; const char **a = malloc((ZG_N + 1) * sizeof *a), **b = malloc(392 * sizeof *b); const char *p = ZG_NAMES; for (int i = 0; i < ZG_N; i++) { a[i] = p; p += strlen(p) + 1; } p = ZG_STD; for (int i = 0; i < 391; i++) { b[i] = p; p += strlen(p) + 1; } zgs = b; zgn = a; }
const char *zg_std(int sid) { names(); return sid >= 0 && sid < 391 ? zgs[sid] : 0; }
static int hx(int c) { return c >= '0' && c <= '9' ? c - '0' : c >= 'A' && c <= 'F' ? c - 'A' + 10 : c >= 'a' && c <= 'f' ? c - 'a' + 10 : -1; }
u32 zg_uni(const char *n) {
    names(); if (!n || !*n) return 0; int lo = 0, hi = ZG_N - 1; while (lo <= hi) { int m = (lo + hi) / 2, c = strcmp(n, zgn[m]); if (!c) return ZG_UNI[m]; if (c < 0) hi = m - 1; else lo = m + 1; }
    if (!strncmp(n, "uni", 3) && hx(n[3]) >= 0 && hx(n[4]) >= 0 && hx(n[5]) >= 0 && hx(n[6]) >= 0) return hx(n[3]) << 12 | hx(n[4]) << 8 | hx(n[5]) << 4 | hx(n[6]);
    if (n[0] == 'u' && hx(n[1]) >= 0) { u32 v = 0; int k = 1; while (hx(n[k]) >= 0 && k < 8) v = v * 16 + hx(n[k++]); if (k >= 5 && (!n[k] || n[k] == '.')) return v; }
    const char *dot = strchr(n, '.'); if (dot && dot != n) { char b[40]; int l = MIN((int)(dot - n), 39); memcpy(b, n, l); b[l] = 0; return zg_uni(b); }
    return 0;
}

/* ---------- contornos ---------- */
static void og(zout *o, int op, const double *c, int nc) { if (o->n == o->co) { o->co = o->co ? o->co * 2 : 32; o->op = realloc(o->op, o->co); } o->op[o->n++] = op; if (o->nc + nc > o->cc) { o->cc = MAX(o->cc * 2, 128); o->c = realloc(o->c, o->cc * sizeof(float)); } for (int i = 0; i < nc; i++) o->c[o->nc++] = c[i]; }
void zt_glyph(zpath *p, const zout *o, const double *m) {
    const float *c = o->c;
    #define X(i) (m[0] * c[i] + m[2] * c[(i) + 1] + m[4])
    #define Y(i) (m[1] * c[i] + m[3] * c[(i) + 1] + m[5])
    for (int i = 0; i < o->n; i++) switch (o->op[i]) { case 'M': zt_move(p, X(0), Y(0)); c += 2; break; case 'L': zt_line(p, X(0), Y(0)); c += 2; break; case 'Q': zt_quad(p, X(0), Y(0), X(2), Y(2)); c += 4; break; case 'C': zt_curve(p, X(0), Y(0), X(2), Y(2), X(4), Y(4)); c += 6; break; default: zt_close(p); }
    #undef X
    #undef Y
}

/* ---------- TrueType ---------- */
/* desplazamientos leidos del archivo: con tope, para que las sumas no se pasen de 31 bits */
static long ofs(const u8 *p) { u32 v = u32b(p); return v > 0x3FFFFFFF ? 0x3FFFFFFF : (long)v; }
static long gloc(zfont *f, int g, long *len) { if (g < 0 || g >= f->ngl) return -1; long a, b; if (f->locfmt) { if ((g + 2) * 4l > f->locan) return -1; a = ofs(f->td + f->loca + g * 4l); b = ofs(f->td + f->loca + g * 4l + 4); } else { if ((g + 2) * 2l > f->locan) return -1; a = u16b(f->td + f->loca + g * 2l) * 2l; b = u16b(f->td + f->loca + g * 2l + 2) * 2l; } if (b > f->glyfn) b = f->glyfn; if (b <= a || a < 0) return -1; *len = b - a; return f->glyf + a; }
static void tt_glyph(zfont *f, zout *o, int g, const double *m, int depth) {
    long len, p = gloc(f, g, &len); if (p < 0 || len < 10 || depth > 6) return; const u8 *q = f->td + p, *e = q + len; int nc = s16b(q); q += 10;
    if (nc >= 0) {
        if (q + nc * 2 + 2 > e) return; const u8 *ends = q; int np = nc ? (int)u16b(q + nc * 2 - 2) + 1 : 0; q += nc * 2; int il = u16b(q); q += 2 + il; if (q > e || !np) return;
        u8 *fl = malloc(np); int *xy = malloc(np * 2 * sizeof(int)); int i = 0; while (i < np) { if (q >= e) goto bad; int b = *q++; fl[i++] = b; if (b & 8) { if (q >= e) goto bad; int r = *q++; while (r-- && i < np) fl[i++] = b; } }
        for (int a = 0; a < 2; a++) { int v = 0, sh = a ? 4 : 2, sm = a ? 32 : 16; for (i = 0; i < np; i++) { if (fl[i] & sh) { if (q >= e) goto bad; int d = *q++; v += fl[i] & sm ? d : -d; } else if (!(fl[i] & sm)) { if (q + 2 > e) goto bad; v += s16b(q); q += 2; } xy[i * 2 + a] = v; } }
        #define PX(i) (m[0] * xy[(i) * 2] + m[2] * xy[(i) * 2 + 1] + m[4])
        #define PY(i) (m[1] * xy[(i) * 2] + m[3] * xy[(i) * 2 + 1] + m[5])
        int s = 0; for (int c = 0; c < nc; c++) { int t = u16b(ends + c * 2); if (t < s || t >= np) break; int n = t - s + 1; if (n < 2) { s = t + 1; continue; }
            int k0 = 0; while (k0 < n && !(fl[s + k0] & 1)) k0++; double st[2], ct[4]; int have = 0; if (k0 == n) { k0 = 0; st[0] = (PX(s) + PX(t)) / 2; st[1] = (PY(s) + PY(t)) / 2; k0 = -1; } else { st[0] = PX(s + k0); st[1] = PY(s + k0); } og(o, 'M', st, 2);
            for (int k = 1; k <= n; k++) { int j = s + (k0 + k + n) % n; if (k0 >= 0 && k == n) break; double x = PX(j), y = PY(j); if (fl[j] & 1) { if (have) { ct[2] = x; ct[3] = y; og(o, 'Q', ct, 4); have = 0; } else { double l[2] = {x, y}; og(o, 'L', l, 2); } } else { if (have) { double nx = (ct[0] + x) / 2, ny = (ct[1] + y) / 2; ct[2] = nx; ct[3] = ny; og(o, 'Q', ct, 4); } ct[0] = x; ct[1] = y; have = 1; } }
            if (have) { ct[2] = st[0]; ct[3] = st[1]; og(o, 'Q', ct, 4); } og(o, 'Z', 0, 0); s = t + 1; }
        #undef PX
        #undef PY
bad:    free(fl); free(xy); return;
    }
    for (int cnt = 0; cnt < 64; cnt++) { /* compuesto */
        if (q + 4 > e) return; int fg = u16b(q), gi = u16b(q + 2); q += 4; double a1, a2; if (fg & 1) { if (q + 4 > e) return; a1 = s16b(q); a2 = s16b(q + 2); q += 4; } else { if (q + 2 > e) return; a1 = (signed char)q[0]; a2 = (signed char)q[1]; q += 2; } if (!(fg & 2)) a1 = a2 = 0;
        double t[6] = {1, 0, 0, 1, a1, a2}; int w = fg & 8 ? 1 : fg & 0x40 ? 2 : fg & 0x80 ? 4 : 0; if (q + w * 2 > e) return; if (w == 1) t[0] = t[3] = s16b(q) / 16384.0; else if (w == 2) { t[0] = s16b(q) / 16384.0; t[3] = s16b(q + 2) / 16384.0; } else if (w == 4) { t[0] = s16b(q) / 16384.0; t[1] = s16b(q + 2) / 16384.0; t[2] = s16b(q + 4) / 16384.0; t[3] = s16b(q + 6) / 16384.0; } q += w * 2;
        double r[6] = {t[0] * m[0] + t[1] * m[2], t[0] * m[1] + t[1] * m[3], t[2] * m[0] + t[3] * m[2], t[2] * m[1] + t[3] * m[3], t[4] * m[0] + t[5] * m[2] + m[4], t[4] * m[1] + t[5] * m[3] + m[5]}; tt_glyph(f, o, gi, r, depth + 1); if (!(fg & 0x20)) return; }
}

/* ---------- CFF ---------- */
static long idx_read(zfont *f, long o, cidx *x) { memset(x, 0, sizeof *x); if (!OK(o, 2)) return -1; x->n = u16b(f->d + o); if (!x->n) return o + 2; if (!OK(o + 2, 1)) return -1; x->sz = f->d[o + 2]; if (x->sz < 1 || x->sz > 4 || !OK(o + 3, (x->n + 1l) * x->sz)) { x->n = 0; return -1; } x->off = o + 3; x->data = o + 3 + (x->n + 1l) * x->sz - 1; u32 e_ = 0; for (int i = 0; i < x->sz; i++) e_ = e_ << 8 | f->d[x->off + (long)x->n * x->sz + i]; long e = e_ > 0x3FFFFFFF ? 0x3FFFFFFF : (long)e_; return OK(x->data, e) ? x->data + e : f->n; }
static const u8 *idx_get(zfont *f, const cidx *x, int i, int *n) { if (i < 0 || i >= x->n) return 0; u32 a = 0, b = 0; for (int k = 0; k < x->sz; k++) { a = a << 8 | f->d[x->off + (long)i * x->sz + k]; b = b << 8 | f->d[x->off + (i + 1l) * x->sz + k]; } if (b < a || b > 0x3FFFFFFF || !OK(x->data + (long)a, (long)(b - a))) return 0; *n = b - a; return f->d + x->data + a; }
typedef struct { double v[48]; int n; } dop;
static double dnum(const u8 **pp, const u8 *e) {   /* un numero de un DICT; ya se sabe que no es operador */
    const u8 *p = *pp; int b = *p++; double r = 0; if (b >= 32 && b <= 246) r = b - 139; else if (b >= 247 && b <= 250 && p < e) r = (b - 247) * 256 + *p++ + 108; else if (b >= 251 && b <= 254 && p < e) r = -(b - 251) * 256 - *p++ - 108; else if (b == 28 && p + 2 <= e) { r = s16b(p); p += 2; } else if (b == 29 && p + 4 <= e) { r = (int)u32b(p); p += 4; }
    else if (b == 30) { char t[40]; int k = 0, end = 0; while (p < e && !end) { int c = *p++; for (int h = 0; h < 2; h++) { int v = h ? c & 15 : c >> 4; if (v == 15) { end = 1; break; } const char *s = v < 10 ? 0 : v == 10 ? "." : v == 11 ? "e" : v == 12 ? "e-" : v == 14 ? "-" : ""; if (!s) { if (k < 38) t[k++] = '0' + v; } else while (*s && k < 38) t[k++] = *s++; } } t[k] = 0; char *x = strchr(t, 'e'); int ex = 0; if (x) { *x = 0; ex = atoi(x + 1); } r = atof(t); while (ex > 0) { r *= 10; ex--; } while (ex < 0) { r /= 10; ex++; } }
    *pp = p; return r; }
static int dict_op(const u8 **pp, const u8 *e, dop *o) { o->n = 0; while (*pp < e) { int b = **pp; if (b <= 21) { (*pp)++; if (b == 12) { if (*pp >= e) return -1; return 1200 + *(*pp)++; } return b; } double v = dnum(pp, e); if (o->n < 48) o->v[o->n++] = v; } return -1; }
static void priv(zfont *f, int i, long off, long len) { f->fd[i].dw = f->fd[i].nw = 0; if (!OK(off, len)) return; const u8 *p = f->d + off, *e = p + len; dop o; int op; while ((op = dict_op(&p, e, &o)) >= 0) { if (op == 20 && o.n) f->fd[i].dw = o.v[0]; else if (op == 21 && o.n) f->fd[i].nw = o.v[0]; else if (op == 19 && o.n) idx_read(f, off + (long)o.v[0], &f->fd[i].ls); } }
static int cff_open(zfont *f, long base) {
    /* las posiciones son relativas a la tabla: se trabaja como si empezara en 0 */
    f->d += base; f->n -= base; if (f->n < 4) return -1; long p = f->d[2]; cidx nm, td; p = idx_read(f, p, &nm); if (p < 0) return -1; p = idx_read(f, p, &td); if (p < 0) return -1; p = idx_read(f, p, &f->str); if (p < 0) return -1; idx_read(f, p, &f->gs);
    int tl; const u8 *t = idx_get(f, &td, 0, &tl), *e = t + tl; if (!t) return -1; dop o; int op; long cso = 0, cho = 0, eno = 0, po = 0, pl = 0, fda = 0, fds = 0; static const double id[6] = {0.001, 0, 0, 0.001, 0, 0}; memcpy(f->fm, id, sizeof id); int hasfm = 0;
    while ((op = dict_op(&t, e, &o)) >= 0) { if (op == 17 && o.n) cso = (long)o.v[0]; else if (op == 15 && o.n) cho = (long)o.v[0]; else if (op == 16 && o.n) eno = (long)o.v[0]; else if (op == 18 && o.n > 1) { pl = (long)o.v[0]; po = (long)o.v[1]; } else if (op == 1207 && o.n >= 6) { for (int i = 0; i < 6; i++) f->fm[i] = o.v[i]; hasfm = 1; } else if (op == 1230) f->cid = 1; else if (op == 1236 && o.n) fda = (long)o.v[0]; else if (op == 1237 && o.n) fds = (long)o.v[0]; }
    if (idx_read(f, cso, &f->cs) < 0 || !f->cs.n) return -1; f->ngl = f->cs.n; f->kind = 2;
    if (f->cid) { cidx a; if (idx_read(f, fda, &a) < 0) return -1; f->nfd = MAX(1, a.n); f->fd = calloc(f->nfd, sizeof *f->fd); for (int i = 0; i < a.n; i++) { int l; const u8 *q = idx_get(f, &a, i, &l); if (!q) continue; const u8 *qe = q + l; while ((op = dict_op(&q, qe, &o)) >= 0) { if (op == 18 && o.n > 1) priv(f, i, (long)o.v[1], (long)o.v[0]); else if (op == 1207 && o.n >= 6) { for (int k = 0; k < 6; k++) f->fd[i].fm[k] = o.v[k]; f->fd[i].hasfm = 1 + hasfm; } } }
        f->fds = calloc(f->ngl, 1); if (OK(fds, 1)) { int fm = f->d[fds]; if (fm == 0 && OK(fds + 1, f->ngl)) memcpy(f->fds, f->d + fds + 1, f->ngl); else if (fm == 3 && OK(fds + 1, 2)) { int nr = u16b(f->d + fds + 1); if (OK(fds + 3, nr * 3l + 2)) for (int i = 0; i < nr; i++) { const u8 *q = f->d + fds + 3 + i * 3; int a0 = u16b(q), b0 = u16b(q + 3); for (int g = a0; g < b0 && g < f->ngl; g++) f->fds[g] = q[2]; } } } }
    else { f->nfd = 1; f->fd = calloc(1, sizeof *f->fd); if (pl) priv(f, 0, po, pl); }
    /* charset: nombre (SID) o CID de cada glifo */
    f->chs = calloc(f->ngl, 2); if (cho > 2 && OK(cho, 1)) { int fm = f->d[cho]; long q = cho + 1; if (fm == 0) { for (int g = 1; g < f->ngl && OK(q, 2); g++, q += 2) f->chs[g] = u16b(f->d + q); } else for (int g = 1; g < f->ngl && OK(q, fm == 2 ? 4 : 3);) { int s = u16b(f->d + q), k = fm == 2 ? (int)u16b(f->d + q + 2) : f->d[q + 2]; q += fm == 2 ? 4 : 3; for (int i = 0; i <= k && g < f->ngl; i++) f->chs[g++] = s + i; } } else for (int g = 0; g < f->ngl; g++) f->chs[g] = f->cid ? g : cho == 0 ? (g < 229 ? g : 0) : 0;
    if (!f->cid) { if (eno > 1 && OK(eno, 2)) { int fm = f->d[eno] & 127, k = f->d[eno + 1]; long q = eno + 2; if (fm == 0) { for (int i = 0; i < k && OK(q, 1); i++) f->cenc[f->d[q++]] = i + 1; } else { int g = 1; for (int i = 0; i < k && OK(q, 2); i++, q += 2) for (int j = 0; j <= f->d[q + 1]; j++) if (f->d[q] + j < 256) f->cenc[f->d[q] + j] = g++; } if (f->d[eno] & 128 && OK(q, 1)) { int ns = f->d[q++]; for (int i = 0; i < ns && OK(q, 3); i++, q += 3) { int sid = u16b(f->d + q + 1); for (int g = 1; g < f->ngl; g++) if (f->chs[g] == sid) { f->cenc[f->d[q]] = g; break; } } } } else f->stdenc = 1; }
    return 0;
}
static const char *cff_gname(zfont *f, int g, char *b, int cap) { int s = f->chs[g]; if (s < 391) return zg_std(s); int l; const u8 *p = idx_get(f, &f->str, s - 391, &l); if (!p) return 0; l = MIN(l, cap - 1); memcpy(b, p, l); b[l] = 0; return b; }
typedef struct { zfont *f; zout *o; double st[64]; int n, nh, fdi, open, wseen, steps; double x, y, w; double tr[32]; } t2_t;
static void t2_mv(t2_t *s, double dx, double dy) { if (s->open) og(s->o, 'Z', 0, 0); s->x += dx; s->y += dy; double c[2] = {s->x, s->y}; og(s->o, 'M', c, 2); s->open = 1; }
static void t2_ln(t2_t *s, double dx, double dy) { s->x += dx; s->y += dy; double c[2] = {s->x, s->y}; og(s->o, 'L', c, 2); }
static void t2_cv(t2_t *s, double a, double b, double c, double d, double e, double g) { double q[6]; q[0] = s->x + a; q[1] = s->y + b; q[2] = q[0] + c; q[3] = q[1] + d; q[4] = q[2] + e; q[5] = q[3] + g; s->x = q[4]; s->y = q[5]; og(s->o, 'C', q, 6); }
static int t2_run(t2_t *s, const u8 *p, int n, int depth);
static void t2_w(t2_t *s, int want) { if (s->wseen) return; s->wseen = 1; if (s->n > want) { s->w = s->f->fd[s->fdi].nw + s->st[0]; s->n--; memmove(s->st, s->st + 1, s->n * sizeof(double)); } else s->w = s->f->fd[s->fdi].dw; }
static int t2_run(t2_t *s, const u8 *p, int n, int depth) {   /* 1: fin del glifo */
    if (depth > 12) return 1; const u8 *e = p + n; double *v = s->st; zfont *f = s->f;
    while (p < e) { if (++s->steps > 200000) return 1; int b = *p++;
        if (b >= 32 || b == 28) { double r; if (b == 28) { if (p + 2 > e) return 1; r = s16b(p); p += 2; } else if (b <= 246) r = b - 139; else if (b <= 250) { if (p >= e) return 1; r = (b - 247) * 256 + *p++ + 108; } else if (b <= 254) { if (p >= e) return 1; r = -(b - 251) * 256 - *p++ - 108; } else { if (p + 4 > e) return 1; r = (int)u32b(p) / 65536.0; p += 4; } if (s->n < 60) v[s->n++] = r; continue; }
        int k = 0, N = s->n;
        switch (b) {
        case 1: case 3: case 18: case 23: t2_w(s, s->n & ~1); s->nh += s->n / 2; s->n = 0; break;
        case 19: case 20: t2_w(s, s->n & ~1); s->nh += s->n / 2; s->n = 0; p += (s->nh + 7) / 8; break;
        case 21: t2_w(s, 2); if (s->n >= 2) t2_mv(s, v[0], v[1]); s->n = 0; break; case 22: t2_w(s, 1); if (s->n) t2_mv(s, v[0], 0); s->n = 0; break; case 4: t2_w(s, 1); if (s->n) t2_mv(s, 0, v[0]); s->n = 0; break;
        case 5: for (; k + 1 < N; k += 2) t2_ln(s, v[k], v[k + 1]); s->n = 0; break;
        case 6: case 7: { int h = b == 6; for (; k < N; k++, h = !h) if (h) t2_ln(s, v[k], 0); else t2_ln(s, 0, v[k]); s->n = 0; break; }
        case 8: for (; k + 5 < N; k += 6) t2_cv(s, v[k], v[k + 1], v[k + 2], v[k + 3], v[k + 4], v[k + 5]); s->n = 0; break;
        case 24: for (; k + 7 < N; k += 6) t2_cv(s, v[k], v[k + 1], v[k + 2], v[k + 3], v[k + 4], v[k + 5]); if (k + 1 < N) t2_ln(s, v[k], v[k + 1]); s->n = 0; break;
        case 25: for (; k + 7 < N; k += 2) t2_ln(s, v[k], v[k + 1]); if (k + 5 < N) t2_cv(s, v[k], v[k + 1], v[k + 2], v[k + 3], v[k + 4], v[k + 5]); s->n = 0; break;
        case 26: { double x1 = 0; if (N & 1) x1 = v[k++]; for (; k + 3 < N; k += 4) { t2_cv(s, x1, v[k], v[k + 1], v[k + 2], 0, v[k + 3]); x1 = 0; } s->n = 0; break; }
        case 27: { double y1 = 0; if (N & 1) y1 = v[k++]; for (; k + 3 < N; k += 4) { t2_cv(s, v[k], y1, v[k + 1], v[k + 2], v[k + 3], 0); y1 = 0; } s->n = 0; break; }
        case 30: case 31: { int h = b == 31; for (; k + 3 < N; k += 4, h = !h) { double l = N - k == 5 ? v[k + 4] : 0; if (h) t2_cv(s, v[k], 0, v[k + 1], v[k + 2], l, v[k + 3]); else t2_cv(s, 0, v[k], v[k + 1], v[k + 2], v[k + 3], l); } s->n = 0; break; }
        case 10: case 29: { if (!s->n) return 1; const cidx *x = b == 10 ? &f->fd[s->fdi].ls : &f->gs; int i = (int)v[--s->n] + (x->n < 1240 ? 107 : x->n < 33900 ? 1131 : 32768), l; const u8 *q = idx_get(f, x, i, &l); if (!q) return 1; if (t2_run(s, q, l, depth + 1)) return 1; break; }
        case 11: return 0;
        case 14: { t2_w(s, s->n >= 4 ? 4 : 0); if (s->open) { og(s->o, 'Z', 0, 0); s->open = 0; }
            if (s->n >= 4 && depth < 8) { /* acento compuesto a la antigua */ double ax = v[0], ay = v[1]; int bc = (int)v[2] & 255, ac = (int)v[3] & 255, sid[2] = {ZE_STD[bc], ZE_STD[ac]}; double w = s->w; for (int q = 0; q < 2; q++) for (int g = 1; g < f->ngl; g++) if (f->chs[g] == sid[q] && sid[q]) { int l; const u8 *cp = idx_get(f, &f->cs, g, &l); s->n = s->nh = 0; s->wseen = 0; s->x = q ? ax : 0; s->y = q ? ay : 0; if (cp) t2_run(s, cp, l, depth + 8); if (s->open) { og(s->o, 'Z', 0, 0); s->open = 0; } break; } s->w = w; } return 1; }
        case 12: { if (p >= e) return 1; int c = *p++; double t;
            switch (c) {
            case 34: if (N >= 7) { double y0 = s->y; t2_cv(s, v[0], 0, v[1], v[2], v[3], 0); t2_cv(s, v[4], 0, v[5], y0 - s->y, v[6], 0); } s->n = 0; break;
            case 35: if (N >= 12) { t2_cv(s, v[0], v[1], v[2], v[3], v[4], v[5]); t2_cv(s, v[6], v[7], v[8], v[9], v[10], v[11]); } s->n = 0; break;
            case 36: if (N >= 9) { double y0 = s->y; t2_cv(s, v[0], v[1], v[2], v[3], v[4], 0); t2_cv(s, v[5], 0, v[6], v[7], v[8], y0 - (s->y + v[7])); } s->n = 0; break;
            case 37: if (N >= 11) { double x0 = s->x, y0 = s->y, dx = v[0] + v[2] + v[4] + v[6] + v[8], dy = v[1] + v[3] + v[5] + v[7] + v[9]; t2_cv(s, v[0], v[1], v[2], v[3], v[4], v[5]); double ex = s->x + v[6] + v[8], ey = s->y + v[7] + v[9]; if (z_fabs(dx) > z_fabs(dy)) t2_cv(s, v[6], v[7], v[8], v[9], v[10], y0 - ey); else t2_cv(s, v[6], v[7], v[8], v[9], x0 - ex, v[10]); } s->n = 0; break;
            #define A2 if (s->n < 2) { s->n = 0; break; } t = v[--s->n];
            case 3: A2 v[s->n - 1] = v[s->n - 1] && t; break; case 4: A2 v[s->n - 1] = v[s->n - 1] || t; break; case 5: if (s->n) v[s->n - 1] = !v[s->n - 1]; break; case 9: if (s->n) v[s->n - 1] = z_fabs(v[s->n - 1]); break;
            case 10: A2 v[s->n - 1] += t; break; case 11: A2 v[s->n - 1] -= t; break; case 12: A2 v[s->n - 1] = t ? v[s->n - 1] / t : 0; break; case 14: if (s->n) v[s->n - 1] = -v[s->n - 1]; break; case 15: A2 v[s->n - 1] = v[s->n - 1] == t; break; case 18: if (s->n) s->n--; break;
            case 20: A2 if ((u32)t < 32) s->tr[(int)t] = v[s->n - 1]; s->n--; break; case 21: if (s->n) { int i = (int)v[s->n - 1]; v[s->n - 1] = (u32)i < 32 ? s->tr[i] : 0; } break;
            case 22: if (s->n >= 4) { s->n -= 3; v[s->n - 1] = v[s->n + 1] <= v[s->n + 2] ? v[s->n - 1] : v[s->n]; } break; case 23: if (s->n < 60) v[s->n++] = 0.5; break; case 24: A2 v[s->n - 1] *= t; break; case 26: if (s->n) v[s->n - 1] = z_sqrt(MAX(0.0, v[s->n - 1])); break; case 27: if (s->n && s->n < 60) { v[s->n] = v[s->n - 1]; s->n++; } break; case 28: A2 { double u = v[s->n - 1]; v[s->n - 1] = t; v[s->n++] = u; } break;
            case 29: if (s->n) { int i = (int)v[s->n - 1]; if (i < 0) i = 0; if (s->n - 2 - i >= 0) v[s->n - 1] = v[s->n - 2 - i]; } break;
            case 30: if (s->n >= 2) { int j = (int)v[--s->n], m = (int)v[--s->n]; if (m > 0 && m <= s->n) { j = ((j % m) + m) % m; double q[64]; for (int i = 0; i < m; i++) q[(i + j) % m] = v[s->n - m + i]; memcpy(v + s->n - m, q, m * sizeof(double)); } } break;
            #undef A2
            default: s->n = 0; } break; }
        default: s->n = 0; } }
    return 0;
}

/* ---------- Type 1 ---------- */
static void dec1(u8 *d, long n, u32 r) { for (long i = 0; i < n; i++) { u8 c = d[i]; d[i] = c ^ (r >> 8); r = ((c + r) * 52845 + 22719) & 0xFFFF; } }
static int isw(int c) { return c == ' ' || c == '\n' || c == '\r' || c == '\t' || c == 0 || c == '\f'; }
static int isd(int c) { return isw(c) || c == '/' || c == '[' || c == ']' || c == '{' || c == '}' || c == '(' || c == ')' || c == '<' || c == '>' || c == '%'; }
static const u8 *find(const u8 *p, const u8 *e, const char *s) { int l = strlen(s); for (; p + l <= e; p++) if (*p == (u8)*s && !memcmp(p, s, l)) return p; return 0; }
static int tok(const u8 **pp, const u8 *e, char *o, int cap) { const u8 *p = *pp; while (p < e && isw(*p)) p++; int k = 0; if (p >= e) { *pp = p; return 0; } if (isd(*p) && *p != '/') { o[k++] = *p++; } else { o[k++] = *p++; while (p < e && !isd(*p)) { if (k < cap - 1) o[k++] = *p; p++; } } o[k] = 0; *pp = p; return k; }
static int t1_open(zfont *f) {
    const u8 *d = f->d, *e = d + f->n; u8 *flat = 0;
    if (f->n > 6 && d[0] == 0x80) { flat = malloc(f->n); long k = 0, p = 0; while (p + 6 <= f->n && d[p] == 0x80 && d[p + 1] != 3) { long l = d[p + 2] | d[p + 3] << 8 | d[p + 4] << 16 | (long)d[p + 5] << 24; p += 6; if (l < 0 || p + l > f->n) l = f->n - p; memcpy(flat + k, d + p, l); k += l; p += l; } d = flat; e = d + k; }   /* PFB */
    const u8 *x = find(d, e, "eexec"); if (!x) { free(flat); return -1; } const u8 *head = d, *he = x; x += 5; while (x < e && (*x == ' ' || *x == '\t' || *x == '\r' || *x == '\n')) x++; if (e - x < 8) { free(flat); return -1; }
    int hex = 1; for (int i = 0; i < 4; i++) if (hx(x[i]) < 0) hex = 0; u8 *t = malloc(e - x + 1); long tn = 0; if (hex) { int hi = -1; for (; x < e; x++) { int v = hx(*x); if (v < 0) { if (isw(*x)) continue; break; } if (hi < 0) hi = v; else { t[tn++] = hi << 4 | v; hi = -1; } } } else { tn = e - x; memcpy(t, x, tn); } dec1(t, tn, 55665); f->t1 = t;
    static const double id[6] = {0.001, 0, 0, 0.001, 0, 0}; memcpy(f->fm, id, sizeof id); char w[128]; const u8 *q = find(head, he, "/FontMatrix"); if (q) { q += 11; while (q < he && *q != '[' && *q != '{') q++; q++; double v[6]; int k = 0; while (k < 6 && tok(&q, he, w, 128) && w[0] != ']') { char *ex = strchr(w, 'e'); if (!ex) ex = strchr(w, 'E'); int en = 0; if (ex) { *ex = 0; en = atoi(ex + 1); } v[k] = atof(w); while (en > 0) { v[k] *= 10; en--; } while (en < 0) { v[k] /= 10; en++; } k++; } if (k == 6 && v[0] != 0) memcpy(f->fm, v, sizeof v); }
    q = find(head, he, "/Encoding"); if (q) { q += 9; const u8 *q2 = q; tok(&q2, he, w, 128); if (!strcmp(w, "StandardEncoding")) f->stdenc = 1; else { while (tok(&q, he, w, 128)) { if (!strcmp(w, "def") || !strcmp(w, "readonly")) break; if (strcmp(w, "dup")) continue; char a[32], b[128]; if (!tok(&q, he, a, 32) || !tok(&q, he, b, 128)) break; int c = atoi(a); if (!strncmp(a, "8#", 2)) { c = 0; for (char *z = a + 2; *z; z++) c = c * 8 + *z - '0'; } if (c >= 0 && c < 256 && b[0] == '/') { free(f->enc1[c]); f->enc1[c] = strdup(b + 1); } } } } else f->stdenc = 1;
    const u8 *p = t + 4, *te = t + tn; f->leniv = 4; q = find(p, te, "/lenIV"); if (q) { q += 6; tok(&q, te, w, 128); f->leniv = atoi(w); }
    const u8 *cs = find(p, te, "/CharStrings"); q = find(p, te, "/Subrs"); if (q) { q += 6; tok(&q, te, w, 128); f->nsubr = MAX(0, MIN(atoi(w), 65536)); f->subr = calloc(f->nsubr + 1, sizeof *f->subr);
        while (tok(&q, te, w, 128)) { if (cs && q > cs && f->nsubr && cs > find(p, te, "/Subrs")) break; if (!strcmp(w, "ND") || !strcmp(w, "|-") || !strcmp(w, "def")) break; if (strcmp(w, "dup")) continue; char a[32], b[32]; if (!tok(&q, te, a, 32) || !tok(&q, te, b, 32) || !tok(&q, te, w, 128)) break; int i = atoi(a), l = atoi(b); q++; if (l < 0 || q + l > te) break; if (i >= 0 && i < f->nsubr) { dec1((u8 *)q, l, 4330); int k = MIN(l, MAX(f->leniv, 0)); f->subr[i].p = q + k; f->subr[i].n = l - k; } q += l; } }
    if (!cs) { free(flat); return -1; } q = cs + 12; tok(&q, te, w, 128); int cap = MAX(16, MIN(atoi(w) + 8, 65000)); f->gname = calloc(cap, sizeof(char *)); f->gcs = calloc(cap, sizeof *f->gcs); f->ngl = 1; f->gname[0] = strdup(".notdef");
    while (tok(&q, te, w, 128) && f->ngl < cap) { if (!strcmp(w, "end")) break; if (w[0] != '/') continue; char a[32], b[32]; if (!tok(&q, te, a, 32) || !tok(&q, te, b, 32)) break; int l = atoi(a); q++; if (l < 0 || q + l > te) break; dec1((u8 *)q, l, 4330); int k = MIN(l, MAX(f->leniv, 0)), g = !strcmp(w + 1, ".notdef") ? 0 : f->ngl++; if (g) f->gname[g] = strdup(w + 1); f->gcs[g].p = q + k; f->gcs[g].n = l - k; q += l; }
    f->kind = 3; free(flat); return f->ngl > 1 ? 0 : -1;
}
typedef struct { zfont *f; zout *o; double st[64], ps[32], x, y, w, fx[16]; int n, np, open, flex, nf, steps; } t1_t;
static int t1_name(zfont *f, const char *s) { for (int g = 0; g < f->ngl; g++) if (f->gname[g] && !strcmp(f->gname[g], s)) return g; return -1; }
static void t1_mv(t1_t *s, double dx, double dy) { s->x += dx; s->y += dy; if (s->flex) { if (s->nf < 7) { s->fx[s->nf * 2] = s->x; s->fx[s->nf * 2 + 1] = s->y; s->nf++; } return; } if (s->open) og(s->o, 'Z', 0, 0); double c[2] = {s->x, s->y}; og(s->o, 'M', c, 2); s->open = 1; }
static void t1_ln(t1_t *s, double dx, double dy) { s->x += dx; s->y += dy; double c[2] = {s->x, s->y}; og(s->o, 'L', c, 2); }
static void t1_cv(t1_t *s, double a, double b, double c, double d, double e, double g) { double q[6] = {s->x + a, s->y + b}; q[2] = q[0] + c; q[3] = q[1] + d; q[4] = q[2] + e; q[5] = q[3] + g; s->x = q[4]; s->y = q[5]; og(s->o, 'C', q, 6); }
static int t1_run(t1_t *s, const u8 *p, int n, int depth) {
    if (depth > 12 || !p) return 1; const u8 *e = p + n; double *v = s->st; zfont *f = s->f;
    while (p < e) { if (++s->steps > 200000) return 1; int b = *p++;
        if (b >= 32) { double r; if (b <= 246) r = b - 139; else if (b <= 250) { if (p >= e) return 1; r = (b - 247) * 256 + *p++ + 108; } else if (b <= 254) { if (p >= e) return 1; r = -(b - 251) * 256 - *p++ - 108; } else { if (p + 4 > e) return 1; r = (int)u32b(p); p += 4; } if (s->n < 60) v[s->n++] = r; continue; }
        int N = s->n;
        switch (b) {
        case 13: if (N >= 2) { s->x = v[0]; s->y = 0; s->w = v[1]; } s->n = 0; break; case 1: case 3: s->n = 0; break;
        case 21: if (N >= 2) t1_mv(s, v[N - 2], v[N - 1]); s->n = 0; break; case 22: if (N) t1_mv(s, v[N - 1], 0); s->n = 0; break; case 4: if (N) t1_mv(s, 0, v[N - 1]); s->n = 0; break;
        case 5: if (N >= 2) t1_ln(s, v[0], v[1]); s->n = 0; break; case 6: if (N) t1_ln(s, v[0], 0); s->n = 0; break; case 7: if (N) t1_ln(s, 0, v[0]); s->n = 0; break;
        case 8: if (N >= 6) t1_cv(s, v[0], v[1], v[2], v[3], v[4], v[5]); s->n = 0; break; case 30: if (N >= 4) t1_cv(s, 0, v[0], v[1], v[2], v[3], 0); s->n = 0; break; case 31: if (N >= 4) t1_cv(s, v[0], 0, v[1], v[2], 0, v[3]); s->n = 0; break;
        case 9: if (s->open) { og(s->o, 'Z', 0, 0); s->open = 0; } s->n = 0; break;
        case 10: { if (!N) return 1; int i = (int)v[--s->n]; if (i < 0 || i >= f->nsubr) return 1; if (t1_run(s, f->subr[i].p, f->subr[i].n, depth + 1)) return 1; break; }
        case 11: return 0; case 14: if (s->open) { og(s->o, 'Z', 0, 0); s->open = 0; } return 1;
        case 12: { if (p >= e) return 1; int c = *p++;
            if (c == 6 && N >= 5) { double ax = v[1] - v[0], ay = v[2], w = s->w, sb = s->x; int bc = (int)v[3] & 255, ac = (int)v[4] & 255; const char *nm[2] = {zg_std(ZE_STD[bc]), zg_std(ZE_STD[ac])}; for (int q = 0; q < 2; q++) { int g = nm[q] ? t1_name(f, nm[q]) : -1; if (g < 0 || depth > 6) continue; t1_t z = {.f = f, .o = s->o}; int k0 = s->o->nc; t1_run(&z, f->gcs[g].p, f->gcs[g].n, depth + 6); if (z.open) og(s->o, 'Z', 0, 0); if (q) for (int i = k0; i + 1 < s->o->nc; i += 2) { s->o->c[i] += ax + sb; s->o->c[i + 1] += ay; } } s->w = w; return 1; }
            else if (c == 7) { if (N >= 4) { s->x = v[0]; s->y = v[1]; s->w = v[2]; } s->n = 0; } else if (c == 12) { if (N >= 2) { v[N - 2] = v[N - 1] ? v[N - 2] / v[N - 1] : 0; s->n--; } }
            else if (c == 16) { if (N < 2) return 1; int o = (int)v[--s->n], k = (int)v[--s->n]; if (k < 0 || k > s->n) k = s->n; s->np = 0;
                if (o == 1) { s->flex = 1; s->nf = 0; } else if (o == 2) ; else if (o == 0) { s->flex = 0; if (s->nf == 7) { og(s->o, 'C', s->fx + 2, 6); og(s->o, 'C', s->fx + 8, 6); s->x = s->fx[12]; s->y = s->fx[13]; } s->ps[0] = s->y; s->ps[1] = s->x; s->np = 2; s->n -= k; break; } else if (o == 3) { s->ps[0] = 3; s->np = 1; s->n -= k; break; }
                for (int i = 0; i < k && s->np < 30; i++) s->ps[s->np++] = v[--s->n]; }
            else if (c == 17) { if (s->n < 60) v[s->n++] = s->np ? s->ps[--s->np] : 0; } else if (c == 33) { if (N >= 2) { s->x = v[0]; s->y = v[1]; } s->n = 0; } else s->n = 0; break; }
        default: s->n = 0; } }
    return 0;
}

/* ---------- comun ---------- */
zfont *zf_open(const u8 *d, long n, int own) {
    if (n < 8) { if (own) free((void *)d); return 0; } zfont *f = calloc(1, sizeof *f); f->d = f->td = d; f->n = n; f->own = own; const u8 *base = d; int r = -1; u32 t = u32b(d);
    if (t == 0x74746366 && n > 16) { long o = ofs(d + 12); if (o + 12 < n) t = u32b(d + o); else o = 0; d += o; }   /* coleccion: la primera */
    if (t == 0x00010000 || t == 0x74727565 || t == 0x4F54544F) { int nt = u16b(d + 4); long cff = -1, head = -1, maxp = -1, hhea = -1;
        for (int i = 0; i < nt && (d - base) + 12 + i * 16l + 16 <= n; i++) { const u8 *q = d + 12 + i * 16; long o = ofs(q + 8), l = ofs(q + 12); if (o >= n) continue; if (o + l > n) l = n - o;
            #define T(s) (!memcmp(q, s, 4))
            if (T("glyf")) { f->glyf = o; f->glyfn = l; } else if (T("loca")) { f->loca = o; f->locan = l; } else if (T("head") && l >= 54) head = o; else if (T("maxp") && l >= 6) maxp = o; else if (T("hhea") && l >= 36) hhea = o; else if (T("hmtx")) { f->hmtx = o; f->hmtxn = l; } else if (T("cmap")) { f->cmapo = o; f->cmapn = l; } else if (T("post")) { f->post = o; f->postn = l; } else if (T("CFF ")) cff = o; }
            #undef T
        f->upem = head >= 0 ? u16b(base + head + 18) : 1000; if (!f->upem) f->upem = 1000; f->locfmt = head >= 0 ? u16b(base + head + 50) : 0; f->ngl = maxp >= 0 ? u16b(base + maxp + 4) : 0; if (hhea >= 0) f->nhm = u16b(base + hhea + 34);
        if (cff >= 0) { r = cff_open(f, cff); f->postn = 0; } else if (f->glyfn && f->locan) { f->kind = 1; if (!f->ngl) f->ngl = f->locan / (f->locfmt ? 4 : 2) - 1; r = 0; } }
    else if (d[0] == 1 && d[1] <= 5 && d[2] >= 4 && d[2] < 32 && !find(d, d + MIN(n, 1024l), "%!")) r = cff_open(f, 0);
    else if (find(d, d + MIN(n, 4096l), "%!") || d[0] == 0x80 || find(d, d + n, "eexec")) r = t1_open(f);
    if (r) { zf_close(f); return 0; } f->gl = calloc(f->ngl + 1, sizeof *f->gl); return f;
}
void zf_close(zfont *f) {
    if (!f) return; if (f->gl) for (int i = 0; i < f->ngl; i++) if (f->gl[i]) { free(f->gl[i]->op); free(f->gl[i]->c); free(f->gl[i]); } free(f->gl); free(f->chs); free(f->fds); free(f->fd); free(f->t1); free(f->subr); if (f->gname) for (int i = 0; i < f->ngl; i++) free(f->gname[i]); free(f->gname); free(f->gcs); for (int i = 0; i < 256; i++) free(f->enc1[i]);
    if (f->own) free((void *)f->td); free(f);
}
int zf_ngl(zfont *f) { return f->ngl; } int zf_kind(zfont *f) { return f->kind; } int zf_iscid(zfont *f) { return f->cid; }
int zf_cid(zfont *f, int c) { if (f->kind != 2 || !f->cid) return c < f->ngl ? c : 0; if (c == 0) return 0; if (c < f->ngl && f->chs[c] == c) return c; for (int g = 1; g < f->ngl; g++) if (f->chs[g] == c) return g; return 0; }
static const u8 *cm_sub(zfont *f, int pl, int en, long *len) { if (f->cmapn < 4) return 0; const u8 *c = f->td + f->cmapo; int n = u16b(c + 2); for (int i = 0; i < n && 4 + i * 8 + 8 <= f->cmapn; i++) { const u8 *q = c + 4 + i * 8; if ((int)u16b(q) == pl && (en < 0 || (int)u16b(q + 2) == en)) { long o = ofs(q + 4); if (o + 6 > f->cmapn) continue; *len = f->cmapn - o; return c + o; } } return 0; }
int zf_hascmap(zfont *f, int pl, int en) { long l; return cm_sub(f, pl, en, &l) != 0; }
int zf_cmap(zfont *f, int pl, int en, u32 c) {
    long l; const u8 *s = cm_sub(f, pl, en, &l); if (!s) return 0; int fm = u16b(s);
    if (fm == 0) return c < 256 && l >= 262 ? s[6 + c] : 0;
    if (fm == 4 && l >= 16) { int sc = u16b(s + 6) / 2; if (16 + sc * 8l > l + 2 || c > 0xFFFF) return 0; const u8 *e = s + 14, *st = e + sc * 2 + 2, *dl = st + sc * 2, *ro = dl + sc * 2; int lo = 0, hi = sc - 1; while (lo < hi) { int m = (lo + hi) / 2; if (u16b(e + m * 2) < c) lo = m + 1; else hi = m; } if (lo >= sc || u16b(st + lo * 2) > c || u16b(e + lo * 2) < c) return 0; int r = u16b(ro + lo * 2); if (!r) return (c + u16b(dl + lo * 2)) & 0xFFFF; long q = (ro - s) + lo * 2 + r + (c - u16b(st + lo * 2)) * 2l; if (q + 2 > l) return 0; int g = u16b(s + q); return g ? (g + u16b(dl + lo * 2)) & 0xFFFF : 0; }
    if (fm == 6 && l >= 10) { u32 a = u16b(s + 6), n = u16b(s + 8); return c >= a && c < a + n && 10 + (c - a) * 2l + 2 <= l ? (int)u16b(s + 10 + (c - a) * 2) : 0; }
    if (fm == 12 && l >= 16) { long n = ofs(s + 12); for (long i = 0; i < n && 16 + i * 12 + 12 <= l; i++) { const u8 *q = s + 16 + i * 12; u32 a = u32b(q), b = u32b(q + 4); if (c >= a && c <= b) return u32b(q + 8) + (c - a); } }
    return 0;
}
int zf_uni(zfont *f, u32 u) {
    if (!u) return 0; if (f->cmapn) { int g = zf_cmap(f, 3, 10, u); if (!g) g = zf_cmap(f, 3, 1, u); if (!g) g = zf_cmap(f, 0, -1, u); if (g) return g; }
    if (f->kind == 1) return 0; char b[64]; for (int g = 1; g < f->ngl; g++) { if (f->cid) break; const char *n = f->kind == 2 ? cff_gname(f, g, b, 64) : f->gname[g]; if (n && zg_uni(n) == u) return g; } return 0;
}
static const char *const MACG = ".notdef\0.null\0nonmarkingreturn\0space\0exclam\0quotedbl\0numbersign\0dollar\0percent\0ampersand\0quotesingle\0parenleft\0parenright\0asterisk\0plus\0comma\0hyphen\0period\0slash\0zero\0one\0two\0three\0four\0five\0six\0seven\0eight\0nine\0colon\0semicolon\0less\0equal\0greater\0question\0at\0A\0B\0C\0D\0E\0F\0G\0H\0I\0J\0K\0L\0M\0N\0O\0P\0Q\0R\0S\0T\0U\0V\0W\0X\0Y\0Z\0bracketleft\0backslash\0bracketright\0asciicircum\0underscore\0grave\0a\0b\0c\0d\0e\0f\0g\0h\0i\0j\0k\0l\0m\0n\0o\0p\0q\0r\0s\0t\0u\0v\0w\0x\0y\0z\0braceleft\0bar\0braceright\0asciitilde\0Adieresis\0Aring\0Ccedilla\0Eacute\0Ntilde\0Odieresis\0Udieresis\0aacute\0agrave\0acircumflex\0adieresis\0atilde\0aring\0ccedilla\0eacute\0egrave\0ecircumflex\0edieresis\0iacute\0igrave\0icircumflex\0idieresis\0ntilde\0oacute\0ograve\0ocircumflex\0odieresis\0otilde\0uacute\0ugrave\0ucircumflex\0udieresis\0dagger\0degree\0cent\0sterling\0section\0bullet\0paragraph\0germandbls\0registered\0copyright\0trademark\0acute\0dieresis\0notequal\0AE\0Oslash\0infinity\0plusminus\0lessequal\0greaterequal\0yen\0mu\0partialdiff\0summation\0product\0pi\0integral\0ordfeminine\0ordmasculine\0Omega\0ae\0oslash\0questiondown\0exclamdown\0logicalnot\0radical\0florin\0approxequal\0Delta\0guillemotleft\0guillemotright\0ellipsis\0nonbreakingspace\0Agrave\0Atilde\0Otilde\0OE\0oe\0endash\0emdash\0quotedblleft\0quotedblright\0quoteleft\0quoteright\0divide\0lozenge\0ydieresis\0Ydieresis\0fraction\0currency\0guilsinglleft\0guilsinglright\0fi\0fl\0daggerdbl\0periodcentered\0quotesinglbase\0quotedblbase\0perthousand\0Acircumflex\0Ecircumflex\0Aacute\0Edieresis\0Egrave\0Iacute\0Icircumflex\0Idieresis\0Igrave\0Oacute\0Ocircumflex\0apple\0Ograve\0Uacute\0Ucircumflex\0Ugrave\0dotlessi\0circumflex\0tilde\0macron\0breve\0dotaccent\0ring\0cedilla\0hungarumlaut\0ogonek\0caron\0Lslash\0lslash\0Scaron\0scaron\0Zcaron\0zcaron\0brokenbar\0Eth\0eth\0Yacute\0yacute\0Thorn\0thorn\0minus\0multiply\0onesuperior\0twosuperior\0threesuperior\0onehalf\0onequarter\0threequarters\0franc\0Gbreve\0gbreve\0Idotaccent\0Scedilla\0scedilla\0Cacute\0cacute\0Ccaron\0ccaron\0dcroat\0";
int zf_name(zfont *f, const char *s) {
    if (!s) return 0; if (f->kind == 3) { int g = t1_name(f, s); return MAX(g, 0); } if (f->kind == 2) { if (f->cid) return 0; char b[64]; for (int g = 1; g < f->ngl; g++) { const char *n = cff_gname(f, g, b, 64); if (n && !strcmp(n, s)) return g; } return 0; }
    if (f->postn >= 34 && u32b(f->td + f->post) == 0x00020000) { const u8 *p = f->td + f->post + 32; int n = u16b(p); if (34 + n * 2l > f->postn) return 0; int want = -1, i = 0; for (const char *q = MACG; i < 258; i++, q += strlen(q) + 1) if (!strcmp(q, s)) { want = i; break; } if (want < 0) { const u8 *q = p + 2 + n * 2, *e = f->td + f->post + f->postn; int sl = strlen(s); for (i = 258; q < e; i++) { int l = *q++; if (q + l > e) break; if (l == sl && !memcmp(q, s, l)) { want = i; break; } q += l; } } if (want >= 0) for (int g = 0; g < n; g++) if ((int)u16b(p + 2 + g * 2) == want) return g; }
    return 0;
}
int zf_code(zfont *f, int c) {   /* la codificacion que trae la propia letra */
    c &= 255; if (f->kind == 2) { if (!f->stdenc) return f->cenc[c]; int sid = ZE_STD[c]; if (sid) for (int g = 1; g < f->ngl; g++) if (f->chs[g] == sid) return g; return 0; }
    if (f->kind == 3) { const char *n = f->stdenc ? zg_std(ZE_STD[c]) : f->enc1[c]; return n ? MAX(0, t1_name(f, n)) : 0; }
    int g = zf_cmap(f, 3, 0, 0xF000 + c); if (!g) g = zf_cmap(f, 3, 0, c); if (!g) g = zf_cmap(f, 1, 0, c); if (!g && !zf_hascmap(f, 3, 0)) g = zf_cmap(f, 3, 1, ZE_WIN[c]); return g;
}
const zout *zf_glyph(zfont *f, int g) {
    if (g < 0 || g >= f->ngl) return 0; if (f->gl[g]) return f->gl[g]; zout *o = calloc(1, sizeof *o); f->gl[g] = o;
    if (f->kind == 1) { double k = 1.0 / f->upem, m[6] = {k, 0, 0, k, 0, 0}; tt_glyph(f, o, g, m, 0); return o; }
    const double *m = f->fm; double t[6];
    if (f->kind == 2) { int l, fi = f->fds ? MIN((int)f->fds[g], f->nfd - 1) : 0; const u8 *p = idx_get(f, &f->cs, g, &l); t2_t s = {.f = f, .o = o, .fdi = fi}; if (p) t2_run(&s, p, l, 0); if (s.open) og(o, 'Z', 0, 0); if (f->fd[fi].hasfm) { const double *a = f->fd[fi].fm, *b = f->fm; if (f->fd[fi].hasfm == 2) { t[0] = a[0] * b[0] + a[1] * b[2]; t[1] = a[0] * b[1] + a[1] * b[3]; t[2] = a[2] * b[0] + a[3] * b[2]; t[3] = a[2] * b[1] + a[3] * b[3]; t[4] = t[5] = 0; m = t; } else m = a; } }
    else { t1_t s = {.f = f, .o = o}; t1_run(&s, f->gcs[g].p, f->gcs[g].n, 0); if (s.open) og(o, 'Z', 0, 0); }
    for (int i = 0; i + 1 < o->nc; i += 2) { double x = o->c[i], y = o->c[i + 1]; o->c[i] = x * m[0] + y * m[2] + m[4]; o->c[i + 1] = x * m[1] + y * m[3] + m[5]; } return o;
}
double zf_adv(zfont *f, int g) {
    if (g < 0 || g >= f->ngl) return 0; if (f->hmtxn && f->nhm > 0) { long o = (long)MIN(g, f->nhm - 1) * 4; if (o + 2 <= f->hmtxn) return (double)u16b(f->td + f->hmtx + o) / f->upem; }
    zout o = {0}; double w = 0; if (f->kind == 2) { int l, fi = f->fds ? MIN((int)f->fds[g], f->nfd - 1) : 0; const u8 *p = idx_get(f, &f->cs, g, &l); t2_t s = {.f = f, .o = &o, .fdi = fi}; if (p) t2_run(&s, p, l, 0); w = s.w * z_fabs(f->fd[fi].hasfm == 1 ? f->fd[fi].fm[0] : f->fm[0]); } else if (f->kind == 3) { t1_t s = {.f = f, .o = &o}; t1_run(&s, f->gcs[g].p, f->gcs[g].n, 0); w = s.w * z_fabs(f->fm[0]); } free(o.op); free(o.c); return w;
}
#ifndef ZP_LETRAS
#define ZP_LETRAS "/rd/res/"
#endif
zfont *zf_sis(int fam, int bold, int ital) {
    static zfont *F[4][4]; static u8 tried[4][4]; fam &= 3; int st = fam == ZF_SIMB ? 0 : (bold ? 1 : 0) | (ital ? 2 : 0); if (tried[fam][st]) return F[fam][st]; tried[fam][st] = 1;
    static const char *const N[] = {"sans", "serif", "mono", "simbolos"}, *const S[] = {"", "-n", "-c", "-nc"}; char p[200]; snprintf(p, 200, "%sletra-%s%s.ttf", ZP_LETRAS, N[fam], S[st]); long n; u8 *d = z_readfile(p, &n); if (d) F[fam][st] = zf_open(d, n, 1); if (!F[fam][st] && st) F[fam][st] = zf_sis(fam, 0, 0); return F[fam][st];
}
