/* Descompresores que usan los PDF: Flate y LZW (aprovechan lo que se pueda de un flujo cortado), CCITT G3/G4, JPEG (tambien
   progresivo y CMYK) y JBIG2. JPEG 2000 esta en zjpx.c. */
#include "zpdf.h"

/* ---------- Flate ---------- */
typedef struct { const u8 *p, *e; u32 b; int n, over; u8 *o; long on, oc; } fl_t;
static int fbits(fl_t *f, int n) { while (f->n < n) { if (f->p < f->e) f->b |= (u32)*f->p++ << f->n; else f->over++; f->n += 8; } int v = f->b & ((1u << n) - 1); f->b >>= n; f->n -= n; return v; }
static int fput(fl_t *f, int c) { if (f->on == f->oc) { long k = f->oc * 2; if (k > 1l << 30) return -1; u8 *q = realloc(f->o, k + 1); if (!q) return -1; f->o = q; f->oc = k; } f->o[f->on++] = c; return 0; }
typedef struct { u16 fast[512]; u16 cnt[16], sym[288]; } hf_t;
static void hf_make(hf_t *h, const u8 *l, int n) { memset(h, 0, sizeof *h); u16 of[17] = {0}, nx[17] = {0}; for (int i = 0; i < n; i++) h->cnt[l[i]]++; h->cnt[0] = 0; u32 c = 0; for (int i = 1; i < 16; i++) { of[i + 1] = of[i] + h->cnt[i]; c = (c + (i > 1 ? h->cnt[i - 1] : 0)) << 1; nx[i] = c; } u16 o2[17]; memcpy(o2, of, sizeof o2);
    for (int i = 0; i < n; i++) if (l[i]) { h->sym[o2[l[i]]++] = i; u32 k = nx[l[i]]++; if (l[i] <= 9) { u32 r = 0; for (int b = 0; b < l[i]; b++) r |= ((k >> b) & 1) << (l[i] - 1 - b); for (u32 j = r; j < 512; j += 1u << l[i]) h->fast[j] = l[i] << 12 | i; } } }
static int hf_get(fl_t *f, const hf_t *h) { while (f->n < 15) { if (f->p < f->e) f->b |= (u32)*f->p++ << f->n; else f->over++; f->n += 8; } int q = h->fast[f->b & 511]; if (q) { f->b >>= q >> 12; f->n -= q >> 12; return q & 4095; } int c = 0, a = 0, ix = 0; u32 b = f->b; for (int i = 1; i < 16; i++) { c |= b & 1; b >>= 1; int k = h->cnt[i]; if (c - k < a) { f->b >>= i; f->n -= i; return h->sym[ix + c - a]; } ix += k; a = (a + k) << 1; c <<= 1; } return -1; }
long zi_flate(const u8 *d, long n, u8 **out) {
    fl_t f = {0}; f.p = d; f.e = d + n; if (n > 2 && (d[0] & 15) == 8 && ((d[0] << 8 | d[1]) % 31) == 0) f.p += 2; f.oc = MAX(n * 4, 4096l); f.o = malloc(f.oc + 1); if (!f.o) return -1; hf_t *L = malloc(sizeof *L), *D = malloc(sizeof *D); int last = 0;
    static const u16 lb[] = {3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258}, db[] = {1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577}; static const u8 le[] = {0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0}, de[] = {0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13};
    while (!last && f.over < 5) { last = fbits(&f, 1); int t = fbits(&f, 2);
        if (t == 0) { f.n = f.n & ~7; while (f.n >= 8 && f.p > d) { f.p--; f.n -= 8; } f.b = 0; f.n = 0; if (f.p + 4 > f.e) break; long l = f.p[0] | f.p[1] << 8; f.p += 4; l = MIN(l, f.e - f.p); for (long i = 0; i < l; i++) if (fput(&f, f.p[i])) goto end; f.p += l; continue; }
        if (t == 3) break; u8 l[320]; if (t == 1) { for (int i = 0; i < 288; i++) l[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8; hf_make(L, l, 288); memset(l, 5, 30); hf_make(D, l, 30); }
        else { int nl = fbits(&f, 5) + 257, nd = fbits(&f, 5) + 1, nc = fbits(&f, 4) + 4; static const u8 od[19] = {16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15}; memset(l, 0, 19); for (int i = 0; i < nc; i++) l[od[i]] = fbits(&f, 3); hf_make(L, l, 19); memset(l, 0, sizeof l); int i = 0; while (i < nl + nd) { int s = hf_get(&f, L); if (s < 0 || f.over > 4) goto end; if (s < 16) l[i++] = s; else { int v = s == 16 ? (i ? l[i - 1] : 0) : 0, r = s == 16 ? 3 + fbits(&f, 2) : s == 17 ? 3 + fbits(&f, 3) : 11 + fbits(&f, 7); while (r-- && i < nl + nd) l[i++] = v; } } hf_make(D, l + nl, nd); hf_make(L, l, nl); }
        for (;;) { int s = hf_get(&f, L); if (s < 0 || f.over > 4) goto end; if (s < 256) { if (fput(&f, s)) goto end; continue; } if (s == 256) break; s -= 257; if (s > 28) goto end; int ln = lb[s] + fbits(&f, le[s]), q = hf_get(&f, D); if (q < 0 || q > 29) goto end; long ds = db[q] + fbits(&f, de[q]); if (ds > f.on) goto end; while (ln--) if (fput(&f, f.o[f.on - ds])) goto end; } }
end: free(L); free(D); f.o[f.on] = 0; *out = f.o; return f.on;
}
/* ---------- LZW ---------- */
long zi_lzw(const u8 *d, long n, int early, u8 **out) {
    fl_t f = {0}; f.oc = MAX(n * 4, 4096l); f.o = malloc(f.oc + 1); if (!f.o) return -1; int *pre = malloc(4097 * sizeof(int)); u8 *suf = malloc(4097), *st = malloc(4100); int w = 9, nx = 258, old = -1, first = 0; u32 b = 0; int nb = 0; long p = 0;
    for (int i = 0; i < 256; i++) { pre[i] = -1; suf[i] = i; }
    for (;;) { while (nb < w && p < n) { b = b << 8 | d[p++]; nb += 8; } if (nb < w) break; int c = (b >> (nb - w)) & ((1 << w) - 1); nb -= w; if (c == 256) { w = 9; nx = 258; old = -1; continue; } if (c == 257) break;
        int in = c, k = 0; if (old < 0) { if (c > 255) break; first = c; if (fput(&f, c)) break; old = c; continue; } if (c > nx) break; if (c == nx) { st[k++] = first; c = old; } while (c >= 258 && k < 4096) { st[k++] = suf[c]; c = pre[c]; } first = c; st[k++] = c; while (k) if (fput(&f, st[--k])) goto end;
        if (nx < 4096) { pre[nx] = old; suf[nx] = first; nx++; if (nx + early >= 1 << w && w < 12) w++; } old = in; }
end: free(pre); free(suf); free(st); f.o[f.on] = 0; *out = f.o; return f.on;
}

/* ---------- CCITT (fax G3 y G4) ---------- */
static const char *const WT = "00110101 000111 0111 1000 1011 1100 1110 1111 10011 10100 00111 01000 001000 000011 110100 110101 101010 101011 0100111 0001100 0001000 0010111 0000011 0000100 0101000 0101011 0010011 0100100 0011000 00000010 00000011 00011010 00011011 00010010 00010011 00010100 00010101 00010110 00010111 00101000 00101001 00101010 00101011 00101100 00101101 00000100 00000101 00001010 00001011 01010010 01010011 01010100 01010101 00100100 00100101 01011000 01011001 01011010 01011011 01001010 01001011 00110010 00110011 00110100 "
    "11011 10010 010111 0110111 00110110 00110111 01100100 01100101 01101000 01100111 011001100 011001101 011010010 011010011 011010100 011010101 011010110 011010111 011011000 011011001 011011010 011011011 010011000 010011001 010011010 011000 010011011 ";
static const char *const BT = "0000110111 010 11 10 011 0011 0010 00011 000101 000100 0000100 0000101 0000111 00000100 00000111 000011000 0000010111 0000011000 0000001000 00001100111 00001101000 00001101100 00000110111 00000101000 00000010111 00000011000 000011001010 000011001011 000011001100 000011001101 000001101000 000001101001 000001101010 000001101011 000011010010 000011010011 000011010100 000011010101 000011010110 000011010111 000001101100 000001101101 000011011010 000011011011 000001010100 000001010101 000001010110 000001010111 000001100100 000001100101 000001010010 000001010011 000000100100 000000110111 000000111000 000000100111 000000101000 000001011000 000001011001 000000101011 000000101100 000001011010 000001100110 000001100111 "
    "0000001111 000011001000 000011001001 000001011011 000000110011 000000110100 000000110101 0000001101100 0000001101101 0000001001010 0000001001011 0000001001100 0000001001101 0000001110010 0000001110011 0000001110100 0000001110101 0000001110110 0000001110111 0000001010010 0000001010011 0000001010100 0000001010101 0000001011010 0000001011011 0000001100100 0000001100101 ";
static const char *const XT = "00000001000 00000001100 00000001101 000000010010 000000010011 000000010100 000000010101 000000010110 000000010111 000000011100 000000011101 000000011110 000000011111 ";
static u16 *FT[2];   /* por los 13 bits siguientes: largo << 12 | indice (0-63 sueltos, 64-.. multiplos de 64) */
static void ft_add(u16 *t, const char *s, int ix) { while (*s) { int v = 0, n = 0; while (*s != ' ') { v = v * 2 + *s++ - '0'; n++; } s++; for (int i = 0; i < 1 << (13 - n); i++) t[v << (13 - n) | i] = n << 12 | ix; ix++; } }
static void ft_init(void) { if (FT[0]) return; for (int i = 0; i < 2; i++) { u16 *t = calloc(8192, 2); ft_add(t, i ? BT : WT, 0); ft_add(t, XT, 91); FT[i] = t; } }
typedef struct { const u8 *d; long n, b; } cb_t;
static u32 cpeek(cb_t *c, int n) { u32 v = 0; long p = c->b >> 3; for (int i = 0; i < 4; i++) v = v << 8 | (p + i < c->n ? c->d[p + i] : 0); return (v << (c->b & 7)) >> (32 - n); }
static int crun(cb_t *c, int blk) { int r = 0; for (;;) { int t = FT[blk][cpeek(c, 13)]; if (!t) return -1; c->b += t >> 12; int i = t & 4095; if (i < 64) return r + i; r += (i - 63) * 64; if (r > 1 << 20) return -1; } }
/* una fila: cambios de color en cur[] (terminados con w), a partir de ref[]; devuelve -1 si no se entiende */
static int crow(cb_t *c, int *cur, const int *ref, int w, int two) {
    int a0 = 0, col = 0, n = 0, b = 0, start = 1;
    if (!two) { while (a0 < w) { int r = crun(c, col); if (r < 0) return -1; a0 = MIN(w, a0 + r); cur[n++] = a0; col ^= 1; } cur[n] = cur[n + 1] = cur[n + 2] = w; return n; }
    while (a0 < w) {   /* b1: primer cambio de la fila de arriba pasado a0 y hacia el color contrario al actual */
        if (b > 1) b -= 2; else b = 0; if ((b & 1) != col) b++; while (ref[b] < w && ref[b] <= a0 && !start) { if (ref[b + 1] >= w) { b++; break; } b += 2; } int b1 = ref[b], b2 = b1 < w ? ref[b + 1] : w; u32 v = cpeek(c, 7);
        if (v >> 6) { c->b++; a0 = b1; cur[n++] = a0; col ^= 1; } else if (v >> 4 == 3) { c->b += 3; a0 = b1 + 1; cur[n++] = a0; col ^= 1; } else if (v >> 4 == 2) { c->b += 3; a0 = b1 - 1; cur[n++] = a0; col ^= 1; } else if (v >> 4 == 1) { c->b += 3; int r1 = crun(c, col), r2 = r1 < 0 ? -1 : crun(c, col ^ 1); if (r2 < 0) return -1; cur[n++] = MIN(w, a0 + r1); a0 = MIN(w, a0 + r1 + r2); cur[n++] = a0; }
        else if (v >> 3 == 1) { c->b += 4; a0 = b2; } else if (v >> 1 == 3) { c->b += 6; a0 = b1 + 2; cur[n++] = a0; col ^= 1; } else if (v >> 1 == 2) { c->b += 6; a0 = b1 - 2; cur[n++] = a0; col ^= 1; } else if (v == 3) { c->b += 7; a0 = b1 + 3; cur[n++] = a0; col ^= 1; } else if (v == 2) { c->b += 7; a0 = b1 - 3; cur[n++] = a0; col ^= 1; } else return -1;
        if (n > 1 && cur[n - 1] < cur[n - 2]) return -1; if (a0 < 0) { a0 = 0; if (n) cur[n - 1] = 0; } if (a0 > w) { a0 = w; if (n) cur[n - 1] = w; } start = 0; if (n > w + 2) return -1; }
    cur[n] = cur[n + 1] = cur[n + 2] = w; return n;
}
static long ccitt(const u8 *d, long n, int k, int w, int h, int black1, int align, u8 **out, long *used) {
    ft_init(); if (w < 1 || w > 60000) return -1; int wb = (w + 7) / 8; long cap = h > 0 ? h : 4096; if (ZP_GRANDE(cap, wb)) return -1; u8 *o = malloc(cap * wb + 1); int *a = malloc((w + 8) * sizeof(int)), *r = malloc((w + 8) * sizeof(int)), y = 0; if (!o || !a || !r) { free(o); free(a); free(r); return -1; } for (int i = 0; i < 4; i++) r[i] = w; cb_t c = {d, n, 0}; int bad = 0;
    while ((h <= 0 || y < h) && c.b < n * 8) {
        if (align) c.b = (c.b + 7) & ~7l; int two = k < 0;
        if (k >= 0) { int z = 0; long s = c.b; while (c.b < n * 8 && !cpeek(&c, 1)) { c.b++; z++; } if (z >= 11) { c.b++; if (k > 0) { two = !cpeek(&c, 1); c.b++; } int e = 1; while (cpeek(&c, 12) == 1) { c.b += 12 + (k > 0); if (++e >= 6) break; } if (e >= 2) break; } else { c.b = s; if (k > 0) { two = !cpeek(&c, 1); c.b++; } } }
        else if (cpeek(&c, 24) == 0x1001) { c.b += 24; break; } else if (cpeek(&c, 12) == 1) { c.b += 12; break; }
        int m = crow(&c, a, r, w, two); if (m < 0) { if (k < 0 || ++bad > 200) break; while (c.b < n * 8 && cpeek(&c, 12) != 1) c.b++; memcpy(a, r, (w + 8) * sizeof(int)); }
        if (y == cap) { cap *= 2; if (ZP_GRANDE(cap, wb)) break; u8 *q = realloc(o, cap * wb + 1); if (!q) break; o = q; } u8 *q = o + (long)y * wb; memset(q, 0, wb); for (int i = 0; a[i] < w; i += 2) { int x0 = a[i], x1 = a[i + 1]; for (int x = x0; x < x1; x++) { if (!(x & 7) && x + 8 <= x1) { q[x >> 3] = 255; x += 7; } else q[x >> 3] |= 128 >> (x & 7); } if (x1 >= w) break; }
        y++; int *t = a; a = r; r = t; }
    if (h > 0) { if (y < h) memset(o + (long)y * wb, 0, (long)(h - y) * wb); y = h; } if (!black1) for (long i = 0; i < (long)y * wb; i++) o[i] = ~o[i]; if (used) *used = (c.b + 7) >> 3; free(a); free(r); *out = o; return (long)y * wb;
}
long zi_ccitt(const u8 *d, long n, int k, int cols, int rows, int black1, int align, int eol, u8 **out) { (void)eol; return ccitt(d, n, k, cols, rows, black1, align, out, 0); }

/* ---------- JPEG ---------- */
typedef struct { u8 fast[512]; u8 fl[512]; int minc[17], maxc[18], vp[17]; u8 val[256]; } jh_t;
typedef struct { const u8 *p, *e; u32 b; int n, mk; } jb_t;
static void jh_build(jh_t *h, const u8 *cnt, const u8 *v, int nv) { memset(h, 0, sizeof *h); memcpy(h->val, v, MIN(nv, 256)); int code = 0, k = 0; for (int l = 1; l <= 16; l++) { h->vp[l] = k; h->minc[l] = code; for (int i = 0; i < cnt[l - 1]; i++, k++, code++) if (l <= 9 && k < 256) for (int j = 0; j < 1 << (9 - l); j++) { int x = code << (9 - l) | j; if (x < 512) { h->fast[x] = h->val[k]; h->fl[x] = l; } } h->maxc[l] = cnt[l - 1] ? code - 1 : -1; code <<= 1; } h->maxc[17] = 0x7FFFFFFF; }
static void jfill(jb_t *b) { while (b->n <= 24) { int c = 0; if (!b->mk && b->p < b->e) { c = *b->p++; if (c == 0xFF) { int q = b->p < b->e ? *b->p : 0xD9; if (q == 0) b->p++; else { b->p--; b->mk = 1; c = 0; } } } b->b |= (u32)c << (24 - b->n); b->n += 8; } }
static inline int jbits(jb_t *b, int n) { if (!n) return 0; if (b->n < n) jfill(b); int v = b->b >> (32 - n); b->b <<= n; b->n -= n; return v; }
static inline int jdec(jb_t *b, const jh_t *h) { if (b->n < 16) jfill(b); int x = b->b >> 23, l = h->fl[x]; if (l) { b->b <<= l; b->n -= l; return h->fast[x]; } l = 10; int c = b->b >> 22; while (l <= 16 && c > h->maxc[l]) { l++; c = b->b >> (32 - l); } if (l > 16) { b->b <<= 16; b->n -= 16; return 0; } b->b <<= l; b->n -= l; return h->val[(h->vp[l] + c - h->minc[l]) & 255]; }
static inline int jext(int v, int s) { return s && v < 1 << (s - 1) ? v - (1 << s) + 1 : v; }
static const u8 ZZ[64] = {0,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63};
static void idct(const short *c, const u16 *q, u8 *d, int st) {   /* separable, en coma flotante */
    static float T[8][8]; if (T[0][0] == 0) for (int u = 0; u < 8; u++) for (int x = 0; x < 8; x++) T[u][x] = (u ? 0.5f : 0.35355339f) * (float)z_cos((2 * x + 1) * u * 3.14159265358979 / 16);
    float t[64]; int ac = 0; for (int i = 1; i < 64; i++) ac |= c[i]; if (!ac) { int v = (int)(c[0] * q[0] / 8.0f + 128.5f); v = v < 0 ? 0 : v > 255 ? 255 : v; for (int y = 0; y < 8; y++) memset(d + y * st, v, 8); return; }
    for (int y = 0; y < 8; y++) { const short *s = c + y * 8; const u16 *k = q + y * 8; float e[8] = {0}; int any = 0; for (int u = 0; u < 8; u++) if (s[u]) { float v = s[u] * k[u]; any = 1; for (int x = 0; x < 8; x++) e[x] += v * T[u][x]; } if (any) memcpy(t + y * 8, e, sizeof e); else memset(t + y * 8, 0, sizeof e); }
    for (int x = 0; x < 8; x++) { float e[8] = {0}; for (int u = 0; u < 8; u++) { float v = t[u * 8 + x]; if (v != 0) for (int y = 0; y < 8; y++) e[y] += v * T[u][y]; } for (int y = 0; y < 8; y++) { int v = (int)(e[y] + 128.5f); d[y * st + x] = v < 0 ? 0 : v > 255 ? 255 : v; } }
}
static inline int clamp(int v) { return v < 0 ? 0 : v > 255 ? 255 : v; }
int zi_jpeg(const u8 *d, long n, int transform, u8 **out, int *ow, int *oh, int *onc) {
    while (n > 2 && !(d[0] == 0xFF && d[1] == 0xD8)) { d++; n--; } if (n < 4) return -1; u16 qt[4][64]; memset(qt, 0, sizeof qt); jh_t *H = calloc(8, sizeof *H); int W = 0, Hh = 0, nc = 0, prog = 0, cid[4], ch[4], cv[4], cq[4], cdc[4] = {0}, cac[4] = {0}, hm = 1, vm = 1, dri = 0, mx = 0, my = 0, bw[4] = {0}, bh[4] = {0}, adobe = -1, ok = -1; short *cf[4] = {0}; u8 *pl[4] = {0}; long p = 2;
    while (p + 4 <= n) {
        if (d[p] != 0xFF) { p++; continue; } int m = d[p + 1]; if (m == 0xFF) { p++; continue; } p += 2; if (m == 0xD8 || (m >= 0xD0 && m <= 0xD7) || m == 1 || m == 0) continue; if (m == 0xD9) break; int len = d[p] << 8 | d[p + 1]; const u8 *s = d + p + 2, *se = d + p + len; if (len < 2 || p + len > n) break;
        if (m == 0xDB) { for (const u8 *q = s; q < se;) { int pq = *q >> 4, t = *q & 3; q++; if (q + (pq ? 128 : 64) > se) break; for (int i = 0; i < 64; i++) { qt[t][ZZ[i]] = pq ? q[0] << 8 | q[1] : q[0]; q += pq ? 2 : 1; } } }
        else if (m == 0xC0 || m == 0xC1 || m == 0xC2) { if (cf[0] || len < 8) break; prog = m == 0xC2; Hh = s[1] << 8 | s[2]; W = s[3] << 8 | s[4]; nc = s[5]; if (s[0] != 8 || (nc != 1 && nc != 3 && nc != 4) || !W || !Hh || len < 8 + nc * 3 || ZP_GRANDE(W, Hh)) goto out;
            for (int i = 0; i < nc; i++) { cid[i] = s[6 + i * 3]; ch[i] = s[7 + i * 3] >> 4; cv[i] = s[7 + i * 3] & 15; cq[i] = s[8 + i * 3] & 3; if (ch[i] < 1 || ch[i] > 4 || cv[i] < 1 || cv[i] > 4) goto out; if (ch[i] > hm) hm = ch[i]; if (cv[i] > vm) vm = cv[i]; }
            mx = (W + 8 * hm - 1) / (8 * hm); my = (Hh + 8 * vm - 1) / (8 * vm); for (int c = 0; c < nc; c++) { bw[c] = mx * ch[c]; bh[c] = my * cv[c]; cf[c] = calloc((long)bw[c] * bh[c] * 64, sizeof(short)); if (!cf[c]) goto out; } }
        else if (m == 0xC3 || (m >= 0xC5 && m <= 0xCF && m != 0xC8 && m != 0xCC)) goto out;
        else if (m == 0xC4) { for (const u8 *q = s; q + 17 <= se;) { int tc = (*q >> 4) & 1, th = *q & 3, tot = 0; for (int i = 0; i < 16; i++) tot += q[1 + i]; if (q + 17 + tot > se) break; jh_build(&H[tc * 4 + th], q + 1, q + 17, tot); q += 17 + tot; } }
        else if (m == 0xDD) dri = s[0] << 8 | s[1]; else if (m == 0xEE && len >= 14 && !memcmp(s, "Adobe", 5)) adobe = s[11];
        else if (m == 0xDA && cf[0]) {
            int ns = s[0], sc[4], k = 0; if (ns < 1 || ns > 4 || len < 6 + ns * 2) break; for (int i = 0; i < ns; i++) for (int c = 0; c < nc; c++) if (cid[c] == s[1 + i * 2]) { sc[k++] = c; cdc[c] = (s[2 + i * 2] >> 4) & 3; cac[c] = s[2 + i * 2] & 3; break; } if (k < ns) break;
            const u8 *t = s + 1 + 2 * ns; int Ss = prog ? t[0] : 0, Se = prog ? MIN(t[1], 63) : 63, Ah = prog ? t[2] >> 4 : 0, Al = prog ? t[2] & 15 : 0; jb_t b = {t + 3, d + n, 0, 0, 0}; int pred[4] = {0}, cnt = 0, eob = 0, c0 = sc[0];
            int cw = ((W * ch[c0] + hm - 1) / hm + 7) / 8, chh = ((Hh * cv[c0] + vm - 1) / vm + 7) / 8; long units = ns == 1 ? (long)cw * chh : (long)mx * my;
            for (long u = 0; u < units; u++) {
                if (dri && cnt == dri) { b.n = 0; b.b = 0; b.mk = 0; while (b.p + 1 < b.e && !(b.p[0] == 0xFF && b.p[1] != 0 && b.p[1] != 0xFF)) b.p++; if (b.p + 1 < b.e && b.p[1] >= 0xD0 && b.p[1] <= 0xD7) b.p += 2; else break; memset(pred, 0, sizeof pred); eob = 0; cnt = 0; } cnt++; if (b.mk && b.n < -64) break;
                for (int kk = 0; kk < ns; kk++) { int c = sc[kk], nby = ns == 1 ? 1 : cv[c], nbx = ns == 1 ? 1 : ch[c];
                    for (int by = 0; by < nby; by++) for (int bx = 0; bx < nbx; bx++) { long X = ns == 1 ? u % cw : (u % mx) * ch[c] + bx, Y = ns == 1 ? u / cw : (u / mx) * cv[c] + by; short *co = cf[c] + (Y * bw[c] + X) * 64;
                        if (Ss == 0) { if (!Ah) { int q = jdec(&b, &H[cdc[c]]) & 15; pred[c] += jext(jbits(&b, q), q); co[0] = pred[c] * (1 << Al); } else if (jbits(&b, 1)) co[0] |= 1 << Al; if (prog) continue;
                            for (int z = 1; z < 64;) { int rs = jdec(&b, &H[4 + cac[c]]), r = rs >> 4, sz = rs & 15; if (sz) { z += r; if (z > 63) break; co[ZZ[z++]] = jext(jbits(&b, sz), sz); } else { if (r != 15) break; z += 16; } } continue; }
                        const jh_t *h = &H[4 + cac[c]]; if (!Ah) { if (eob) { eob--; continue; } for (int z = Ss; z <= Se; z++) { int rs = jdec(&b, h), r = rs >> 4, sz = rs & 15; if (!sz) { if (r < 15) { eob = (1 << r) - 1; if (r) eob += jbits(&b, r); break; } z += 15; } else { z += r; if (z > 63) break; co[ZZ[z]] = jext(jbits(&b, sz), sz) * (1 << Al); } } continue; }
                        int p1 = 1 << Al, m1 = -p1, z = Ss; if (!eob) for (; z <= Se; z++) { int rs = jdec(&b, h), r = rs >> 4, sz = rs & 15, v = 0; if (!sz) { if (r < 15) { eob = 1 << r; if (r) eob += jbits(&b, r); break; } } else v = jbits(&b, 1) ? p1 : m1; while (z <= Se) { short *q = &co[ZZ[z]]; if (*q) { if (jbits(&b, 1) && !(*q & p1)) *q += *q >= 0 ? p1 : m1; } else { if (!r) { if (v) *q = v; break; } r--; } z++; } }
                        if (eob) { for (; z <= Se; z++) { short *q = &co[ZZ[z]]; if (*q && jbits(&b, 1) && !(*q & p1)) *q += *q >= 0 ? p1 : m1; } eob--; } } } }
            const u8 *q = b.p; while (q + 1 < d + n && !(q[0] == 0xFF && q[1] && q[1] != 0xFF && !(q[1] >= 0xD0 && q[1] <= 0xD7))) q++; p = q - d; continue; }
        p += len; }
    if (!cf[0]) goto out;
    for (int c = 0; c < nc; c++) { int st = bw[c] * 8; pl[c] = malloc((long)st * bh[c] * 8); if (!pl[c]) goto out; for (int y = 0; y < bh[c]; y++) for (int x = 0; x < bw[c]; x++) idct(cf[c] + ((long)y * bw[c] + x) * 64, qt[cq[c]], pl[c] + (long)y * 8 * st + x * 8, st); free(cf[c]); cf[c] = 0; }
    { u8 *o = malloc((long)W * Hh * nc + 1), *ln = malloc((long)W * nc + 16); if (!o || !ln) { free(o); free(ln); goto out; } int yc = adobe >= 0 ? adobe != 0 : transform >= 0 ? transform : nc == 3 ? !(cid[0] == 'R' && cid[1] == 'G' && cid[2] == 'B') : 0;
      for (int y = 0; y < Hh; y++) { u8 *q = o + (long)y * W * nc;
        for (int c = 0; c < nc; c++) { int st = bw[c] * 8, cwm = (W * ch[c] + hm - 1) / hm, chm = (Hh * cv[c] + vm - 1) / vm; if (ch[c] == hm && cv[c] == vm) { const u8 *s = pl[c] + (long)y * st; for (int x = 0; x < W; x++) q[x * nc + c] = s[x]; continue; }
            float fy = (y + 0.5f) * cv[c] / vm - 0.5f; int y0 = fy < 0 ? 0 : (int)fy, y1 = MIN(y0 + 1, chm - 1), wy = fy < 0 ? 0 : (int)((fy - y0) * 16); const u8 *a = pl[c] + (long)y0 * st, *b = pl[c] + (long)y1 * st;   /* color interpolado: sin escalones en los bordes */
            for (int x = 0; x < W; x++) { float fx = (x + 0.5f) * ch[c] / hm - 0.5f; int x0 = fx < 0 ? 0 : (int)fx, x1 = MIN(x0 + 1, cwm - 1), wx = fx < 0 ? 0 : (int)((fx - x0) * 16); q[x * nc + c] = ((a[x0] * (16 - wx) + a[x1] * wx) * (16 - wy) + (b[x0] * (16 - wx) + b[x1] * wx) * wy + 128) >> 8; } }
        if (nc >= 3 && yc) for (int x = 0; x < W; x++) { u8 *v = q + x * nc; int Y = v[0], cb = v[1] - 128, cr = v[2] - 128; v[0] = clamp(Y + ((91881 * cr + 32768) >> 16)); v[1] = clamp(Y - ((22554 * cb + 46802 * cr + 32768) >> 16)); v[2] = clamp(Y + ((116130 * cb + 32768) >> 16));}
        }
      free(ln); *out = o; *ow = W; *oh = Hh; *onc = nc; ok = adobe >= 0 ? 1 : 0; }
out: for (int c = 0; c < 4; c++) { free(pl[c]); free(cf[c]); } free(H); return ok;
}

/* ---------- JBIG2 ---------- */
#include "pdf/mq.h"
typedef struct { int w, h; u8 *d; } bm_t;   /* un byte por punto: 1 = negro */
static bm_t *bm_new(int w, int h) { if (w < 0 || h < 0 || ZP_GRANDE(w, h)) return 0; bm_t *b = malloc(sizeof *b); b->w = w; b->h = h; b->d = calloc((long)w * h + 1, 1); if (!b->d) { free(b); return 0; } return b; }
static void bm_free(bm_t *b) { if (b) { free(b->d); free(b); } }
static inline int bg(const bm_t *b, int x, int y) { return x < 0 || y < 0 || x >= b->w || y >= b->h ? 0 : b->d[(long)y * b->w + x]; }
static void bm_put(bm_t *d, const bm_t *s, int x, int y, int op) { for (int j = 0; j < s->h; j++) { int Y = y + j; if (Y < 0 || Y >= d->h) continue; u8 *q = d->d + (long)Y * d->w; const u8 *r = s->d + (long)j * s->w; for (int i = 0; i < s->w; i++) { int X = x + i; if (X < 0 || X >= d->w) continue; int a = q[X], b = r[i]; q[X] = op == 0 ? a | b : op == 1 ? a & b : op == 2 ? a ^ b : op == 3 ? !(a ^ b) : b; } } }
static int ja_int(mq_t *m, u8 *cx, int *out) { int prev = 1, s, v = 0, n, off; 
    #define B() ({ int b_ = mq_bit(m, cx + prev); prev = prev < 256 ? prev << 1 | b_ : (((prev << 1 | b_) & 511) | 256); b_; })
    s = B(); if (!B()) { n = 2; off = 0; } else if (!B()) { n = 4; off = 4; } else if (!B()) { n = 6; off = 20; } else if (!B()) { n = 8; off = 84; } else if (!B()) { n = 12; off = 340; } else { n = 32; off = 4436; } for (int i = 0; i < n; i++) v = (int)((u32)v << 1 | B()); i64 r = (i64)(u32)v + off; if (s && !r) return 1; r = s ? -r : r; *out = r > (1 << 28) ? 1 << 28 : r < -(1 << 28) ? -(1 << 28) : (int)r; return 0; }
static int ja_iaid(mq_t *m, u8 *cx, int len) { int prev = 1; for (int i = 0; i < len; i++) prev = prev << 1 | mq_bit(m, cx + prev); return prev - (1 << len); }
static bm_t *j_generic(mq_t *m, u8 *cx, int w, int h, int tpl, int tpgd, const signed char *at, const bm_t *skip) {
    bm_t *b = bm_new(w, h); if (!b) return 0; int ltp = 0; static const u16 tc[4] = {0x9B25, 0x0795, 0x00E5, 0x0195};
    for (int y = 0; y < h; y++) { if (tpgd) { ltp ^= mq_bit(m, cx + tc[tpl]); if (ltp) { if (y) memcpy(b->d + (long)y * w, b->d + (long)(y - 1) * w, w); continue; } } u8 *q = b->d + (long)y * w;
        for (int x = 0; x < w; x++) { if (skip && bg(skip, x, y)) continue; u32 c;
            #define G(dx, dy) bg(b, x + (dx), y + (dy))
            #define AT(i) bg(b, x + at[(i) * 2], y + at[(i) * 2 + 1])
            if (tpl == 0) c = G(-1, 0) | G(-2, 0) << 1 | G(-3, 0) << 2 | G(-4, 0) << 3 | AT(0) << 4 | G(2, -1) << 5 | G(1, -1) << 6 | G(0, -1) << 7 | G(-1, -1) << 8 | G(-2, -1) << 9 | AT(1) << 10 | AT(2) << 11 | G(1, -2) << 12 | G(0, -2) << 13 | G(-1, -2) << 14 | AT(3) << 15;
            else if (tpl == 1) c = G(-1, 0) | G(-2, 0) << 1 | G(-3, 0) << 2 | AT(0) << 3 | G(2, -1) << 4 | G(1, -1) << 5 | G(0, -1) << 6 | G(-1, -1) << 7 | G(-2, -1) << 8 | G(2, -2) << 9 | G(1, -2) << 10 | G(0, -2) << 11 | G(-1, -2) << 12;
            else if (tpl == 2) c = G(-1, 0) | G(-2, 0) << 1 | AT(0) << 2 | G(1, -1) << 3 | G(0, -1) << 4 | G(-1, -1) << 5 | G(-2, -1) << 6 | G(1, -2) << 7 | G(0, -2) << 8 | G(-1, -2) << 9;
            else c = G(-1, 0) | G(-2, 0) << 1 | G(-3, 0) << 2 | G(-4, 0) << 3 | AT(0) << 4 | G(1, -1) << 5 | G(0, -1) << 6 | G(-1, -1) << 7 | G(-2, -1) << 8 | G(-3, -1) << 9;
            q[x] = mq_bit(m, cx + c); } }
    return b;
}
static bm_t *j_refine(mq_t *m, u8 *cx, int w, int h, int tpl, const bm_t *r, int dx, int dy, int tpgr, const signed char *at) {
    bm_t *b = bm_new(w, h); if (!b) return 0; int ltp = 0;
    for (int y = 0; y < h; y++) { if (tpgr) ltp ^= mq_bit(m, cx + (tpl ? 0x0080 : 0x0100)); for (int x = 0; x < w; x++) { int rx = x - dx, ry = y - dy; if (ltp) { int v = bg(r, rx, ry), s = 1; for (int j = -1; j < 2 && s; j++) for (int i = -1; i < 2; i++) if (bg(r, rx + i, ry + j) != v) s = 0; if (s) { b->d[(long)y * w + x] = v; continue; } } u32 c;
            #define R(i, j) bg(r, rx + (i), ry + (j))
            if (!tpl) c = G(-1, 0) | G(1, -1) << 1 | G(0, -1) << 2 | AT(0) << 3 | R(1, 1) << 4 | R(0, 1) << 5 | R(-1, 1) << 6 | R(1, 0) << 7 | R(0, 0) << 8 | R(-1, 0) << 9 | R(1, -1) << 10 | R(0, -1) << 11 | bg(r, rx + at[2], ry + at[3]) << 12;
            else c = G(-1, 0) | G(1, -1) << 1 | G(0, -1) << 2 | G(-1, -1) << 3 | R(1, 1) << 4 | R(0, 1) << 5 | R(1, 0) << 6 | R(0, 0) << 7 | R(-1, 0) << 8 | R(0, -1) << 9;
            b->d[(long)y * w + x] = mq_bit(m, cx + c); } }
    return b;
    #undef R
    #undef G
    #undef AT
}
typedef struct { u8 dt[512], fs[512], ds[512], it[512], ri[512], rdw[512], rdh[512], rdx[512], rdy[512], *id, *gr; } tx_t;
typedef struct { int refine, logs, ref, trans, op, defp, dsoff, rtpl, idl; u32 ninst; signed char rat[4]; } tp_t;
/* sumas con tope: en un archivo danado los desplazamientos pueden ser cualquier cosa */
static int js_(i64 r) { return r > (1 << 28) ? 1 << 28 : r < -(1 << 28) ? -(1 << 28) : (int)r; }
static bm_t *j_text(mq_t *m, tx_t *X, const tp_t *t, int w, int h, bm_t **sy, int ns) {
    bm_t *b = bm_new(w, h); if (!b) return 0; if (t->defp) memset(b->d, 1, (long)w * h); int st, dt, sb = 1 << t->logs, firsts = 0; if (ja_int(m, X->dt, &st)) st = 0; st = js_(-(i64)st * sb); u32 ni = 0; long guard = 0;
    while (ni < t->ninst && guard++ < 10000000) { if (ja_int(m, X->dt, &dt)) break; st = js_(st + (i64)dt * sb); int first = 1, curs = 0;
        for (;;) { int v; if (first) { if (ja_int(m, X->fs, &v)) break; firsts = js_((i64)firsts + v); curs = firsts; first = 0; } else { if (ja_int(m, X->ds, &v)) break; curs = js_((i64)curs + v + t->dsoff); } if (ni >= t->ninst) break; int ct = 0; if (sb > 1) { if (ja_int(m, X->it, &ct)) ct = 0; } int ti = js_((i64)st + ct), id = ja_iaid(m, X->id, t->idl), ri = 0; if (t->refine && ja_int(m, X->ri, &ri)) ri = 0; bm_t *g = id < ns ? sy[id] : 0, *own = 0; ni++; if (!g) continue;
            if (ri) { int rw = 0, rh = 0, rx = 0, ry = 0; ja_int(m, X->rdw, &rw); ja_int(m, X->rdh, &rh); ja_int(m, X->rdx, &rx); ja_int(m, X->rdy, &ry); own = j_refine(m, X->gr, js_((i64)g->w + rw), js_((i64)g->h + rh), t->rtpl, g, js_((i64)(rw >> 1) + rx), js_((i64)(rh >> 1) + ry), 0, t->rat); if (!own) continue; g = own; }
            if (!t->trans && t->ref > 1) curs += g->w - 1; else if (t->trans && !(t->ref & 1)) curs += g->h - 1; int s = curs, x, y;
            if (!t->trans) { x = t->ref > 1 ? s - g->w + 1 : s; y = t->ref & 1 ? ti : ti - g->h + 1; } else { y = t->ref & 1 ? s : s - g->h + 1; x = t->ref > 1 ? ti - g->w + 1 : ti; }
            bm_put(b, g, x, y, t->op); if (!t->trans && t->ref < 2) curs += g->w - 1; else if (t->trans && (t->ref & 1)) curs += g->h - 1; bm_free(own); } }
    return b;
}
typedef struct { u32 num; int type, n; bm_t **s; } jseg;   /* diccionario de simbolos o de tramas */
static u32 g32(const u8 *p) { return (u32)p[0] << 24 | p[1] << 16 | p[2] << 8 | p[3]; } static int g16(const u8 *p) { return p[0] << 8 | p[1]; }
static tx_t *tx_new(int idl) { tx_t *X = calloc(1, sizeof *X); X->id = calloc(2l << idl, 1); X->gr = calloc(8192, 1); return X; } static void tx_free(tx_t *X) { free(X->id); free(X->gr); free(X); }
static int lg2(u32 n) { int l = 0; while ((1ul << l) < n) l++; return l; }
static void j_symdict(jseg *o, const u8 *p, const u8 *e, bm_t **in, int nin) {
    if (e - p < 10) return; int fl = g16(p); p += 2; if (fl & 1) { z_log("pdf: JBIG2 con tablas Huffman: no se admite"); return; } int refagg = fl >> 1 & 1, tpl = fl >> 10 & 3, rt = fl >> 12 & 1; signed char at[8] = {0}, rat[4] = {0}; int na = tpl ? 2 : 8; if (p + na + 12 > e) return; memcpy(at, p, na); p += na; if (refagg && !rt) { if (p + 12 > e) return; memcpy(rat, p, 4); p += 4; }
    u32 nex = g32(p), nnew = g32(p + 4); p += 8; if (nnew > 65536 || nex > 131072) return; bm_t **S = calloc(nin + nnew + 1, sizeof *S); for (int i = 0; i < nin; i++) S[i] = in[i]; mq_t m; mq_init(&m, p, e); u8 *cx = calloc(65536, 1); int idl = lg2(nin + nnew); tx_t *X = tx_new(idl); u8 *dh = calloc(512, 1), *dw = calloc(512, 1), *ex = calloc(512, 1), *ai = calloc(512, 1); u32 k = 0; int hc = 0;
    while (k < nnew) { int v; if (ja_int(&m, dh, &v)) break; hc += v; int sw = 0; if (hc < 0 || hc > 65535) break;
        for (;;) { if (ja_int(&m, dw, &v)) break; if (k >= nnew) break; sw += v; if (sw < 0 || sw > 65535) goto done; bm_t *b = 0;
            if (!refagg) b = j_generic(&m, cx, sw, hc, tpl, 0, at, 0);
            else { int ni = 0; if (ja_int(&m, ai, &ni)) goto done; if (ni == 1) { int id = ja_iaid(&m, X->id, idl), rx = 0, ry = 0; ja_int(&m, X->rdx, &rx); ja_int(&m, X->rdy, &ry); if (id < nin + (int)k && S[id]) b = j_refine(&m, X->gr, sw, hc, rt, S[id], rx, ry, 0, rat); } else { tp_t t = {.refine = 1, .ref = 1, .rtpl = rt, .idl = idl, .ninst = ni}; memcpy(t.rat, rat, 4); b = j_text(&m, X, &t, sw, hc, S, nin + k); } }
            if (!b) goto done; S[nin + k++] = b; } }
done: { u8 fx[512]; memcpy(fx, ex, 0); int i = 0, cur = 0, tot = nin + nnew; o->s = calloc(nex + 1, sizeof *o->s); o->n = 0; while (i < tot) { int r; if (ja_int(&m, ex, &r) || r < 0 || i + r > tot) break; if (cur) for (int j = 0; j < r && o->n < (int)nex; j++) { bm_t *b = S[i + j]; bm_t *c = b ? bm_new(b->w, b->h) : bm_new(1, 1); if (b && c) memcpy(c->d, b->d, (long)b->w * b->h); o->s[o->n++] = c; } if (!r && i && !cur && 0) break; i += r; cur ^= 1; } }
    for (u32 i = 0; i < nnew; i++) bm_free(S[nin + i]); free(S); free(cx); free(dh); free(dw); free(ex); free(ai); tx_free(X);
}
typedef struct { bm_t *pg; jseg seg[512]; int ns; } jb2;
static void j_chunk(jb2 *J, const u8 *p, const u8 *e) {
    while (e - p >= 11) {
        u32 num = g32(p); int fl = p[4], ty = fl & 63; p += 5; int rc = *p >> 5; if (rc == 7) { if (e - p < 4) return; rc = g32(p) & 0x1FFFFFFF; p += 4 + (rc + 8) / 8; } else p++; int rs = num <= 256 ? 1 : num <= 65536 ? 2 : 4; if (rc > 4096 || e - p < (long)rc * rs + 5) return; u32 rf[64]; int nr = 0; for (int i = 0; i < rc; i++) { u32 r = rs == 1 ? p[0] : rs == 2 ? (u32)g16(p) : g32(p); p += rs; if (nr < 64) rf[nr++] = r; } p += fl & 64 ? 4 : 1; if (e - p < 4) return; u32 len = g32(p); p += 4; const u8 *q = p, *qe = len == 0xFFFFFFFF || len > (u32)(e - p) ? e : p + len; p = qe;
        if (ty == 48 && qe - q >= 19) { u32 w = g32(q), h = g32(q + 4); if (h == 0xFFFFFFFF) h = J->pg ? J->pg->h : 0; if (J->pg && (q[16] & 4)) memset(J->pg->d, 1, (long)J->pg->w * J->pg->h); (void)w; continue; }
        bm_t **S = 0; int nsy = 0; if (ty == 0 || ty == 4 || ty == 6 || ty == 7 || ty == 20 || ty == 22 || ty == 23) { for (int i = 0; i < nr; i++) for (int j = 0; j < J->ns; j++) if (J->seg[j].num == rf[i]) nsy += J->seg[j].n; S = calloc(nsy + 1, sizeof *S); int k = 0; for (int i = 0; i < nr; i++) for (int j = 0; j < J->ns; j++) if (J->seg[j].num == rf[i]) for (int z = 0; z < J->seg[j].n; z++) S[k++] = J->seg[j].s[z]; }
        if (ty == 0 && J->ns < 512) { jseg *o = &J->seg[J->ns]; memset(o, 0, sizeof *o); o->num = num; j_symdict(o, q, qe, S, nsy); J->ns++; }
        else if (ty == 16 && J->ns < 512 && qe - q >= 7) { jseg *o = &J->seg[J->ns]; memset(o, 0, sizeof *o); o->num = num; int f = q[0], pw = q[1], ph = q[2], tpl = f >> 1 & 3; u32 gm = g32(q + 3); q += 7; if (gm < 65536) { int W = (gm + 1) * pw; bm_t *b = 0; if (f & 1) { u8 *r; long l = ccitt(q, qe - q, -1, W, ph, 1, 0, &r, 0); if (l > 0) { b = bm_new(W, ph); for (int y = 0; b && y < ph; y++) for (int x = 0; x < W; x++) b->d[(long)y * W + x] = r[(long)y * ((W + 7) / 8) + (x >> 3)] >> (7 - (x & 7)) & 1; free(r); } } else { signed char at[8] = {-pw, 0, -3, -1, 2, -2, -2, -2}; mq_t m; mq_init(&m, q, qe); u8 *cx = calloc(65536, 1); b = j_generic(&m, cx, W, ph, tpl, 0, at, 0); free(cx); } if (b) { o->s = calloc(gm + 2, sizeof *o->s); for (u32 i = 0; i <= gm; i++) { bm_t *c = bm_new(pw, ph); if (c) for (int y = 0; y < ph; y++) for (int x = 0; x < pw; x++) c->d[y * pw + x] = bg(b, i * pw + x, y); o->s[o->n++] = c; } bm_free(b); } } J->ns++; }
        else if ((ty == 4 || ty == 6 || ty == 7 || ty == 20 || ty == 22 || ty == 23 || ty == 36 || ty == 38 || ty == 39 || ty == 40 || ty == 42 || ty == 43) && qe - q > 18) {
            int w = g32(q), h = g32(q + 4), x = js_((int)g32(q + 8)), y = js_((int)g32(q + 12)), op = q[16] & 7; q += 17; bm_t *b = 0;
            if (ty >= 36 && ty < 40) { int f = *q++, tpl = f >> 1 & 3; if (f & 1) { u8 *r; long l = ccitt(q, qe - q, -1, w, h, 1, 0, &r, 0); if (l > 0) { b = bm_new(w, h); int wb = (w + 7) / 8; for (int j = 0; b && j < h; j++) for (int i = 0; i < w; i++) b->d[(long)j * w + i] = r[(long)j * wb + (i >> 3)] >> (7 - (i & 7)) & 1; free(r); } } else { signed char at[8] = {0}; int na = tpl ? 2 : 8; if (qe - q > na) { memcpy(at, q, na); q += na; mq_t m; mq_init(&m, q, qe); u8 *cx = calloc(65536, 1); b = j_generic(&m, cx, w, h, tpl, f >> 3 & 1, at, 0); free(cx); } } }
            else if (ty >= 40) { int f = *q++; signed char at[4] = {0}; if (!(f & 1) && qe - q > 4) { memcpy(at, q, 4); q += 4; } mq_t m; mq_init(&m, q, qe); u8 *cx = calloc(8192, 1); b = j_refine(&m, cx, w, h, f & 1, J->pg, -x, -y, f >> 1 & 1, at); free(cx); op = 4; }
            else if (ty >= 20) { int f = *q++, tpl = f >> 1 & 3, hop = f >> 4 & 7, en = f >> 3 & 1; if (qe - q > 20 && nsy) { int gw = g32(q), gh = g32(q + 4), gx = g32(q + 8), gy = g32(q + 12), rx = g16(q + 16), ry = g16(q + 18); q += 20; int bpp = lg2(nsy), pw = S[0]->w, ph = S[0]->h; b = bm_new(w, h); if (b && f >> 7) memset(b->d, 1, (long)w * h); if (b && gw > 0 && gh > 0 && (i64)gw * gh < 100000000 && bpp > 0) { bm_t *sk = 0; if (en) { sk = bm_new(gw, gh); for (int mg = 0; sk && mg < gh; mg++) for (int ng = 0; ng < gw; ng++) { int X = (gx + mg * ry + ng * rx) >> 8, Y = (gy + mg * rx - ng * ry) >> 8; sk->d[(long)mg * gw + ng] = X + pw <= 0 || X >= w || Y + ph <= 0 || Y >= h; } } int *gi = calloc((long)gw * gh, sizeof(int)); bm_t *pr = 0; signed char at[8] = {tpl <= 1 ? 3 : 2, -1, -3, -1, 2, -2, -2, -2}; mq_t m; mq_init(&m, q, qe); u8 *cx = calloc(65536, 1); cb_t c0 = {q, qe - q, 0};
                        for (int j = bpp - 1; j >= 0; j--) { bm_t *g = 0; if (f & 1) { u8 *r; long us = 0, l = ccitt(c0.d, c0.n, -1, gw, gh, 1, 0, &r, &us); if (l > 0) { g = bm_new(gw, gh); int wb = (gw + 7) / 8; for (int yy = 0; g && yy < gh; yy++) for (int i = 0; i < gw; i++) g->d[(long)yy * gw + i] = r[(long)yy * wb + (i >> 3)] >> (7 - (i & 7)) & 1; free(r); c0.d += MIN(us, c0.n); c0.n -= MIN(us, c0.n); } } else g = j_generic(&m, cx, gw, gh, tpl, 0, at, sk); if (!g) break; for (long i = 0; i < (long)gw * gh; i++) { if (pr) g->d[i] ^= pr->d[i]; gi[i] |= g->d[i] << j; } bm_free(pr); pr = g; }
                        bm_free(pr); free(cx); bm_free(sk); for (int mg = 0; mg < gh; mg++) for (int ng = 0; ng < gw; ng++) { int X = (gx + mg * ry + ng * rx) >> 8, Y = (gy + mg * rx - ng * ry) >> 8, v = gi[(long)mg * gw + ng]; if (v >= nsy) v = nsy - 1; if (S[v]) bm_put(b, S[v], X, Y, hop); } free(gi); } } }
            else { int f = g16(q); q += 2; if (f & 1) z_log("pdf: JBIG2 con tablas Huffman: no se admite"); else { tp_t t = {.refine = f >> 1 & 1, .logs = f >> 2 & 3, .ref = f >> 4 & 3, .trans = f >> 6 & 1, .op = f >> 7 & 3, .defp = f >> 9 & 1, .dsoff = f >> 10 & 31, .rtpl = f >> 15 & 1, .idl = lg2(nsy)}; if (t.dsoff > 15) t.dsoff -= 32; if (t.refine && !t.rtpl && qe - q > 8) { memcpy(t.rat, q, 4); q += 4; } if (qe - q > 4) { t.ninst = g32(q); q += 4; mq_t m; mq_init(&m, q, qe); tx_t *X = tx_new(t.idl); b = j_text(&m, X, &t, w, h, S, nsy); tx_free(X); } } }
            if (b && J->pg) bm_put(J->pg, b, x, y, op); bm_free(b); }
        free(S); }
}
int zi_jbig2(const u8 *d, long n, const u8 *glob, long gn, int w, int h, u8 **out) {
    jb2 *J = calloc(1, sizeof *J); J->pg = bm_new(w, h); if (!J->pg) { free(J); return -1; } if (glob) j_chunk(J, glob, glob + gn); j_chunk(J, d, d + n); int wb = (w + 7) / 8; u8 *o = calloc((long)wb * h + 1, 1); if (o) for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) if (J->pg->d[(long)y * w + x]) o[(long)y * wb + (x >> 3)] |= 128 >> (x & 7);
    bm_free(J->pg); for (int i = 0; i < J->ns; i++) { for (int k = 0; k < J->seg[i].n; k++) bm_free(J->seg[i].s[k]); free(J->seg[i].s); } free(J); *out = o; return o ? 0 : -1;
}
