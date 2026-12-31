/* Impresion: un documento es una lista de dibujo (texto, rectangulos, lineas, imagenes) en puntos (1/72").
   Salidas: PDF, PostScript y texto (aqui), PCL 5, PWG Raster (IPP Everywhere) y Samsung QPDL (ztrama.c). Envio: USB, red (9100), IPP o archivo. */
#include "zprint.h"
#include "zp_metrics.h"
const zpdfops *zp_pdfops; void (*zp_avance)(void *, int, int); void *zp_avance_ctx;

/* ---------- documento ---------- */
static zpi *add(zpdoc *d, int t) { if (d->n == d->cap) { d->cap = d->cap ? d->cap * 2 : 256; d->it = realloc(d->it, d->cap * sizeof(zpi)); } zpi *i = &d->it[d->n++]; memset(i, 0, sizeof *i); i->t = t; return i; }
zpdoc *zp_new(const zpset *s) { zpdoc *d = calloc(1, sizeof *d); d->pw = s->land ? s->ph : s->pw; d->ph = s->land ? s->pw : s->ph; d->mx = s->land ? s->my : s->mx; d->my = s->land ? s->mx : s->my; d->aj = s->ajuste; return d; }
void zp_page(zpdoc *d) { add(d, IT_PAGE); d->pages++; }
static void need_page(zpdoc *d) { if (!d->pages) zp_page(d); }
int zp_npages(zpdoc *d) { return d->pages; }
double zp_pw(zpdoc *d) { return d->pw; }
double zp_ph(zpdoc *d) { return d->ph; }
void zp_free(zpdoc *d) { if (!d) return; for (int i = 0; i < d->n; i++) if (!(d->it[i].marca & 2)) { free(d->it[i].s); free(d->it[i].px); } free(d->it); free(d); }
void zp_text(zpdoc *d, double x, double y, int font, double size, u32 col, const char *s) { need_page(d); zpi *i = add(d, IT_TEXT); i->x = x; i->y = y; i->font = font; i->size = size; i->c = col; i->s = strdup(s); }
void zp_rect(zpdoc *d, double x, double y, double w, double h, u32 fill, u32 stroke, double lw) { need_page(d); zpi *i = add(d, IT_RECT); i->x = x; i->y = y; i->w = w; i->h = h; i->c = fill; i->c2 = stroke; i->lw = lw; }
void zp_line(zpdoc *d, double x0, double y0, double x1, double y1, u32 col, double lw) { need_page(d); zpi *i = add(d, IT_LINE); i->x = x0; i->y = y0; i->w = x1; i->h = y1; i->c = col; i->lw = lw; }
void zp_image(zpdoc *d, double x, double y, double w, double h, const u32 *px, int iw, int ih) { need_page(d); zpi *i = add(d, IT_IMG); i->x = x; i->y = y; i->w = w; i->h = h; i->iw = iw; i->ih = ih; i->px = malloc((long)iw * ih * 4); memcpy(i->px, px, (long)iw * ih * 4); }

/* ---------- texto: UTF-8 -> WinAnsi y anchuras ---------- */
int zp_winansi(u32 c) {
    if (c < 0x80 || (c >= 0xA0 && c <= 0xFF)) return c;
    static const u16 m[][2] = {{0x20AC, 0x80}, {0x201A, 0x82}, {0x0192, 0x83}, {0x201E, 0x84}, {0x2026, 0x85}, {0x2020, 0x86}, {0x2021, 0x87}, {0x02C6, 0x88}, {0x2030, 0x89}, {0x0160, 0x8A}, {0x2039, 0x8B}, {0x0152, 0x8C}, {0x017D, 0x8E}, {0x2018, 0x91}, {0x2019, 0x92}, {0x201C, 0x93}, {0x201D, 0x94}, {0x2022, 0x95}, {0x2013, 0x96}, {0x2014, 0x97}, {0x02DC, 0x98}, {0x2122, 0x99}, {0x0161, 0x9A}, {0x203A, 0x9B}, {0x0153, 0x9C}, {0x017E, 0x9E}, {0x0178, 0x9F}};
    for (unsigned i = 0; i < sizeof m / sizeof m[0]; i++) if (m[i][0] == c) return m[i][1];
    return '?';
}
static int to_win(const char *s, u8 *o, int cap) { int n = 0, c; while (n < cap - 1 && (c = utf8_next(&s))) { if (c == '\t') c = ' '; if (c < 32) continue; o[n++] = zp_winansi(c); } o[n] = 0; return n; }
static int cw(int font, int c) { if (c < 32) return 0; if (font >= ZPF_MONO) return 600; return ZPW[font & 3][c - 32]; }
double zp_ancho(int font, u32 u) { int c = zp_winansi(u); return c != '?' || u == '?' ? cw(font, c) : zp_adv(font, u); }
double zp_textw(int font, double size, const char *s) { double w = 0; int u; while ((u = utf8_next(&s))) { if (u == '\t') u = ' '; if (u >= 32) w += zp_ancho(font, u); } return w * size / 1000.0; }
static int raro(const char *s) { int u; while ((u = utf8_next(&s))) if (u > 127 && zp_winansi(u) == '?') return 1; return 0; }   /* tiene letras que las fuentes basicas de PDF y PostScript no traen */

/* flujo de parrafos con salto de linea por palabras y de pagina automatico */
void zp_flow_init(zpflow *f, zpdoc *d, double margin) { f->d = d; f->x0 = margin; f->x1 = d->pw - margin; f->ytop = margin; f->ybot = d->ph - margin; f->y = f->ytop; f->started = 0; f->num = 0; }
void zp_flow_newpage(zpflow *f) { zp_page(f->d); f->y = f->ytop; f->started = 1; if (f->num) { char t[16]; snprintf(t, 16, "%d", zp_npages(f->d)); zp_text(f->d, (f->x0 + f->x1) / 2 - zp_textw(ZPF_SERIF, 10, t) / 2, f->ybot + 30, ZPF_SERIF, 10, 0x444444, t); f->d->it[f->d->n - 1].marca = 1; } }
void zp_para(zpflow *f, int font, double size, u32 col, const char *text, int align, double after) {
    if (!f->started) zp_flow_newpage(f);
    double lh = size * 1.3, maxw = f->x1 - f->x0; const char *p = text; char line[1024];
    if (!*p) { f->y += lh; if (f->y > f->ybot) zp_flow_newpage(f); return; }
    while (*p) {
        int n = 0, last_sp = -1; const char *q = p, *cut = 0;
        while (*q && *q != '\n' && n < 1000) { const char *q0 = q; int c = utf8_next(&q); int l = q - q0; memcpy(line + n, q0, l); n += l; line[n] = 0; if (c == ' ') { last_sp = n - 1; cut = q; } if (zp_textw(font, size, line) > maxw) { if (last_sp > 0) { n = last_sp; q = cut; } else { n -= l; q = q0; } break; } }
        line[n] = 0; if (f->y + size > f->ybot) zp_flow_newpage(f);
        double x = f->x0, w = zp_textw(font, size, line); if (align == 1) x = f->x0 + (maxw - w) / 2; else if (align == 2) x = f->x1 - w;
        zp_text(f->d, x, f->y + size, font, size, col, line); f->y += lh;
        if (*q == '\n') q++; while (*q == ' ' && q != p) q++; if (q == p) break; p = q;
    }
    f->y += after;
}

/* ---------- buffer de salida ---------- */
void ob_add(ob_t *b, const void *s, long n) { if (b->n + n > b->cap) { b->cap = MAX(b->cap * 2, b->n + n + 65536); b->p = realloc(b->p, b->cap); } memcpy(b->p + b->n, s, n); b->n += n; }
void ob_s(ob_t *b, const char *s) { ob_add(b, s, strlen(s)); }
void ob_f(ob_t *b, const char *f, ...) { char t[512]; va_list a; va_start(a, f); int n = vsnprintf(t, sizeof t, f, a); va_end(a); ob_add(b, t, MIN(n, (int)sizeof t - 1)); }
void ob_c(ob_t *b, int c) { u8 x = c; ob_add(b, &x, 1); }
void ob_be32(ob_t *b, u32 v) { u8 x[4] = {v >> 24, v >> 16, v >> 8, v}; ob_add(b, x, 4); }
void ob_be16(ob_t *b, u32 v) { u8 x[2] = {v >> 8, v}; ob_add(b, x, 2); }
static double R(u32 c) { return ((c >> 16) & 255) / 255.0; } static double G(u32 c) { return ((c >> 8) & 255) / 255.0; } static double B(u32 c) { return (c & 255) / 255.0; }
u32 zp_gray(u32 c) { int g = (((c >> 16) & 255) * 30 + ((c >> 8) & 255) * 59 + (c & 255) * 11) / 100; return g << 16 | g << 8 | g; }
/* imprime un numero con 2 decimales sin depender de printf %f */
static void ob_num(ob_t *b, double v) { long x = (long)(v * 100 + (v < 0 ? -0.5 : 0.5)); if (x < 0) { ob_c(b, '-'); x = -x; } ob_f(b, "%ld.%02ld ", x / 100, x % 100); }
int zp_sel_page(const zpset *s, int pg) { return (s->from <= 0 || pg >= s->from) && (s->to <= 0 || pg <= s->to); }
/* recorre las paginas elegidas: devuelve el indice del primer elemento de la pagina o -1 */
int zp_page_start(zpdoc *d, int pg) { int p = 0; for (int i = 0; i < d->n; i++) if (d->it[i].t == IT_PAGE && ++p == pg) return i + 1; return -1; }
int zp_has(zpdoc *d, int pg, int t) { for (int i = zp_page_start(d, pg); i >= 0 && i < d->n && d->it[i].t != IT_PAGE; i++) if (d->it[i].t == t) return 1; return 0; }
/* ---------- librillo ---------- */
#ifdef __x86_64__
u32 librillo_cara(int paginas, int pasada, int i); void librillo_sitio(double hw, double hh, double pw, double ph, double escrito, int numera, int derecha, double *o);
static double abajo(zpdoc *d, zpi *e) { if (e->marca & 1) return 0; if (e->t == IT_PDF && zp_pdfops) { double m[6]; zp_pdfmat(d, e, m); } return e->t == IT_TEXT ? e->y + e->size * 0.25 : e->t == IT_LINE ? MAX(e->y, e->h) : e->y + e->h; }   /* de paso, coloca las paginas de PDF */
zpdoc *zp_librillo(zpdoc *o, const zpset *s, int pasada, int numera) {
    zpset S = *s; S.land = 1; zpdoc *d = zp_new(&S); int *pg = malloc((o->pages + 1) * sizeof(int)), n = 0; if (!pg) return d; double esc = 0;   /* pg: donde empieza cada pagina elegida */
    for (int i = 0, p = 0, si = 0; i < o->n; i++) { zpi *e = &o->it[i]; if (e->t == IT_PAGE) { si = zp_sel_page(s, ++p); if (si) pg[n++] = i + 1; } else if (si) esc = MAX(esc, abajo(o, e)); }
    for (int c = 0; c < librillo_caras(n, pasada); c++) { u32 v = librillo_cara(n, pasada, c); zp_page(d);
        for (int der = 0; der < 2; der++) { int q = der ? v & 0xFFFF : v >> 16; if (!q) continue; double t[3]; librillo_sitio(d->pw, d->ph, o->pw, o->ph, esc, numera, der, t); double k = t[0], X = t[1], Y = t[2];
            for (int i = pg[q - 1]; i < o->n && o->it[i].t != IT_PAGE; i++) { zpi e = o->it[i]; if (numera && e.marca & 1) continue; int lin = e.t == IT_LINE; e.x = X + e.x * k; e.y = Y + e.y * k; e.w = (lin ? X : 0) + e.w * k; e.h = (lin ? Y : 0) + e.h * k; e.size *= k; e.lw *= k; e.marca |= 2; *add(d, e.t) = e; }
            if (numera) { char m[12]; snprintf(m, 12, "%d", q); zp_text(d, d->pw * (der ? 0.75 : 0.25) - zp_textw(ZPF_SANS, 8, m) / 2, d->ph - MAX(15, d->my + 3), ZPF_SANS, 8, 0x374151, m); } } }
    free(pg); return d; }
#else
zpdoc *zp_librillo(zpdoc *o, const zpset *s, int pasada, int numera) { (void)o; (void)pasada; (void)numera; return zp_new(s); }
int librillo_caras(int paginas, int pasada) { (void)paginas; (void)pasada; return 0; }
#endif
/* texto como trazados, con las letras del sistema: cada palabra con simbolos que no estan en las fuentes basicas */
static void trazos(ob_t *b, const zpi *e, double ph) { const char *s = e->s; double x = e->x, z = e->size; int u; while ((u = utf8_next(&s))) { if (u == '\t') u = ' '; if (u < 32) continue; const zout *o = u == ' ' ? 0 : zp_contorno(e->font, u); int c = 0; double px = 0, py = 0; if (o) { for (int i = 0; i < o->n; i++) { const float *f = o->c + c; int k = o->op[i] == 'Z' ? 0 : o->op[i] == 'Q' ? 2 : o->op[i] == 'C' ? 3 : 1; double v[6]; for (int j = 0; j < k; j++) { v[j * 2] = x + f[j * 2] * z; v[j * 2 + 1] = ph - e->y + f[j * 2 + 1] * z; } c += k * 2; if (k == 2) { double qx = v[0], qy = v[1]; v[4] = v[2]; v[5] = v[3]; v[0] = px + (qx - px) * 2 / 3; v[1] = py + (qy - py) * 2 / 3; v[2] = v[4] + (qx - v[4]) * 2 / 3; v[3] = v[5] + (qy - v[5]) * 2 / 3; k = 3; } for (int j = 0; j < k * 2; j++) ob_num(b, v[j]); if (k) { px = v[k * 2 - 2]; py = v[k * 2 - 1]; } ob_s(b, k == 0 ? "h " : k == 1 ? (o->op[i] == 'M' ? "m " : "l ") : "c "); } ob_s(b, "f\n"); } x += zp_ancho(e->font, u) * z / 1000; } }

/* ---------- PDF ---------- */
static const char *PDFN[] = {"Helvetica", "Helvetica-Bold", "Times-Roman", "Times-Bold", "Courier", "Courier-Bold"};
static void pdf_str(ob_t *b, const char *s) { u8 t[1024]; int n = to_win(s, t, sizeof t); ob_c(b, '('); for (int i = 0; i < n; i++) { if (t[i] == '(' || t[i] == ')' || t[i] == '\\') ob_c(b, '\\'); ob_c(b, t[i]); } ob_c(b, ')'); }
typedef struct { ob_t *b; long *off; int cap, next; } pdfw; static int pw_nuevo(void *v) { return ((pdfw *)v)->next++; } static void pw_abre(void *v, int n) { pdfw *k = v; if (n >= k->cap) { int c = n * 2 + 256; k->off = realloc(k->off, c * sizeof(long)); memset(k->off + k->cap, 0, (c - k->cap) * sizeof(long)); k->cap = c; } k->off[n] = k->b->n; ob_f(k->b, "%d 0 obj\n", n); } static void pw_esc(void *v, const void *p, long n) { ob_add(((pdfw *)v)->b, p, n); }
static void pw_fin(pdfw *k, int no) { if (no >= k->cap) { k->off = realloc(k->off, (no + 1) * sizeof(long)); memset(k->off + k->cap, 0, (no + 1 - k->cap) * sizeof(long)); k->cap = no + 1; } }
static void num5(ob_t *b, double v) { long a = (long)(z_fabs(v) * 1e5 + 0.5); ob_f(b, "%s%ld.%05ld ", v < 0 && a ? "-" : "", a / 100000, a % 100000); }
long zp_render_pdf(zpdoc *d, const zpset *s, u8 **out) {
    ob_t b = {0}; pdfw K = {&b, 0, 0, 9}; struct { zpdf *p; int pg, n, *map; } cp[1024]; int ncp = 0; zpcopia cc = {&K, pw_nuevo, pw_abre, pw_esc}; ob_s(&b, "%PDF-1.7\n%\xE2\xE3\xCF\xD3\n");
    int pages[1024], np = 0; for (int c = 0; c < MAX(1, s->copies) && c < 99; c++) for (int p = 1; p <= d->pages && np < 1024; p++) if (zp_sel_page(s, p)) pages[np++] = p;
    /* objetos: 1 catalogo, 2 paginas, 3..8 fuentes, luego por pagina: pagina, contenido e imagenes */
    int pobj[1024]; ob_t cont = {0};
    #define OBJ(N_) pw_abre(&K, N_)
    OBJ(1); ob_s(&b, "<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    for (int f = 0; f < 6; f++) { OBJ(3 + f); ob_f(&b, "<< /Type /Font /Subtype /Type1 /BaseFont /%s /Encoding /WinAnsiEncoding >>\nendobj\n", PDFN[f]); }
    for (int k = 0; k < np; k++) {
        int st = zp_page_start(d, pages[k]); int imgs[256], ni = 0, forms[64], nf = 0; cont.n = 0; if (zp_avance) zp_avance(zp_avance_ctx, k + 1, np); if (zp_cancelled()) { free(b.p); free(cont.p); free(K.off); *out = 0; return ZP_CANCELADO; }
        for (int i = st; i >= 0 && i < d->n && d->it[i].t != IT_PAGE; i++) { zpi *e = &d->it[i]; u32 c = s->color ? e->c : zp_gray(e->c);
            if (e->t == IT_TEXT && raro(e->s)) { ob_num(&cont, R(c)); ob_num(&cont, G(c)); ob_num(&cont, B(c)); ob_s(&cont, "rg "); trazos(&cont, e, d->ph); }
            else if (e->t == IT_PDF && zp_pdfops && nf < 64) { int x = -1; for (int j = 0; j < ncp; j++) if (cp[j].p == e->pdf && cp[j].pg == e->iw) x = j; if (x < 0 && ncp < 1024) { int *mp = 0; for (int j = 0; j < ncp; j++) if (cp[j].p == e->pdf) mp = cp[j].map; int f = zp_pdfops->copy(e->pdf, e->iw, &cc, &mp); cp[ncp].p = e->pdf; cp[ncp].pg = e->iw; cp[ncp].n = f; cp[ncp].map = mp; x = ncp++; } if (x >= 0 && cp[x].n) { double m[6], W, H; zp_pdfmat(d, e, m); zp_pdfops->size(e->pdf, e->iw, &W, &H);
                    /* m va de la pagina (origen arriba) a la hoja (origen arriba); el objeto tiene el origen abajo */ ob_s(&cont, "q "); num5(&cont, m[0]); num5(&cont, -m[1]); num5(&cont, -m[2]); num5(&cont, m[3]); num5(&cont, m[2] * H + m[4]); num5(&cont, d->ph - m[3] * H - m[5]); ob_f(&cont, "cm /Pg%d Do Q\n", nf); forms[nf++] = cp[x].n; } }
            else if (e->t == IT_TEXT) { ob_num(&cont, R(c)); ob_num(&cont, G(c)); ob_num(&cont, B(c)); ob_f(&cont, "rg BT /F%d ", e->font + 1); ob_num(&cont, e->size); ob_s(&cont, "Tf 1 0 0 1 "); ob_num(&cont, e->x); ob_num(&cont, d->ph - e->y); ob_s(&cont, "Tm "); pdf_str(&cont, e->s); ob_s(&cont, " Tj ET\n"); }
            else if (e->t == IT_RECT) { if (e->c != ZP_NONE) { ob_num(&cont, R(c)); ob_num(&cont, G(c)); ob_num(&cont, B(c)); ob_s(&cont, "rg "); ob_num(&cont, e->x); ob_num(&cont, d->ph - e->y - e->h); ob_num(&cont, e->w); ob_num(&cont, e->h); ob_s(&cont, "re f\n"); } if (e->c2 != ZP_NONE) { u32 c2 = s->color ? e->c2 : zp_gray(e->c2); ob_num(&cont, R(c2)); ob_num(&cont, G(c2)); ob_num(&cont, B(c2)); ob_s(&cont, "RG "); ob_num(&cont, e->lw); ob_s(&cont, "w "); ob_num(&cont, e->x); ob_num(&cont, d->ph - e->y - e->h); ob_num(&cont, e->w); ob_num(&cont, e->h); ob_s(&cont, "re S\n"); } }
            else if (e->t == IT_LINE) { ob_num(&cont, R(c)); ob_num(&cont, G(c)); ob_num(&cont, B(c)); ob_s(&cont, "RG "); ob_num(&cont, e->lw); ob_s(&cont, "w "); ob_num(&cont, e->x); ob_num(&cont, d->ph - e->y); ob_s(&cont, "m "); ob_num(&cont, e->w); ob_num(&cont, d->ph - e->h); ob_s(&cont, "l S\n"); }
            else if (e->t == IT_IMG && ni < 256) { imgs[ni] = i; ob_s(&cont, "q "); ob_num(&cont, e->w); ob_s(&cont, "0 0 "); ob_num(&cont, e->h); ob_num(&cont, e->x); ob_num(&cont, d->ph - e->y - e->h); ob_f(&cont, "cm /Im%d Do Q\n", ni); ni++; } }
        pobj[k] = K.next; int cobj = K.next + 1, iobj = K.next + 2; K.next += 2 + ni;
        OBJ(pobj[k]); ob_s(&b, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 "); ob_num(&b, d->pw); ob_num(&b, d->ph); ob_s(&b, "] /Resources << /Font << "); for (int f = 0; f < 6; f++) ob_f(&b, "/F%d %d 0 R ", f + 1, 3 + f); ob_s(&b, ">> /XObject << "); for (int j = 0; j < ni; j++) ob_f(&b, "/Im%d %d 0 R ", j, iobj + j); for (int j = 0; j < nf; j++) ob_f(&b, "/Pg%d %d 0 R ", j, forms[j]); ob_f(&b, ">> >> /Contents %d 0 R >>\nendobj\n", cobj);
        OBJ(cobj); ob_f(&b, "<< /Length %ld >>\nstream\n", cont.n); ob_add(&b, cont.p, cont.n); ob_s(&b, "\nendstream\nendobj\n");
        for (int j = 0; j < ni; j++) { zpi *e = &d->it[imgs[j]]; long sz = (long)e->iw * e->ih * (s->color ? 3 : 1); OBJ(iobj + j); ob_f(&b, "<< /Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace /%s /BitsPerComponent 8 /Length %ld >>\nstream\n", e->iw, e->ih, s->color ? "DeviceRGB" : "DeviceGray", sz);
            for (long p = 0; p < (long)e->iw * e->ih; p++) { u32 c = e->px[p]; if (s->color) { u8 x[3] = {c >> 16, c >> 8, c}; ob_add(&b, x, 3); } else ob_c(&b, zp_gray(c) & 255); } ob_s(&b, "\nendstream\nendobj\n"); }
    }
    OBJ(2); ob_s(&b, "<< /Type /Pages /Kids ["); for (int k = 0; k < np; k++) ob_f(&b, "%d 0 R ", pobj[k]); ob_f(&b, "] /Count %d >>\nendobj\n", np);
    for (int i = 0; i < ncp; i++) { int dup = 0; for (int j = 0; j < i; j++) if (cp[j].map == cp[i].map) dup = 1; if (!dup) free(cp[i].map); }
    int no = K.next - 1; pw_fin(&K, no); long xr = b.n; ob_f(&b, "xref\n0 %d\n0000000000 65535 f \n", no + 1); for (int i = 1; i <= no; i++) { if (K.off[i]) ob_f(&b, "%010ld 00000 n \n", K.off[i]); else ob_s(&b, "0000000000 65535 f \n"); } free(K.off);
    ob_f(&b, "trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%ld\n%%%%EOF\n", no + 1, xr); free(cont.p); *out = b.p; return b.n;
    #undef OBJ
}

/* ---------- PostScript ---------- */
static const char *PSN[] = {"Helvetica", "Helvetica-Bold", "Times-Roman", "Times-Bold", "Courier", "Courier-Bold"};
static void ps_str(ob_t *b, const char *s) { u8 t[1024]; int n = to_win(s, t, sizeof t); ob_c(b, '('); for (int i = 0; i < n; i++) { int c = t[i]; if (c >= 0x80 && c < 0xA0) c = c == 0x80 ? 'E' : c == 0x91 || c == 0x92 ? '\'' : c == 0x93 || c == 0x94 ? '"' : c == 0x96 || c == 0x97 ? '-' : c == 0x95 ? 0xB7 : '?'; if (c == '(' || c == ')' || c == '\\') ob_c(b, '\\'); if (c >= 0x80) ob_f(b, "\\%03o", c); else ob_c(b, c); } ob_c(b, ')'); }
long zp_render_ps(zpdoc *d, const zpset *s, u8 **out) {
    ob_t b = {0}; int np = 0; for (int p = 1; p <= d->pages; p++) np += zp_sel_page(s, p);
    ob_s(&b, "%!PS-Adobe-3.0\n%%Creator: Ru Flux\n"); ob_f(&b, "%%%%Pages: %d\n%%%%BoundingBox: 0 0 %d %d\n%%%%EndComments\n", np, (int)d->pw, (int)d->ph);
    ob_s(&b, "/ISOF { exch findfont dup length dict begin { 1 index /FID ne { def } { pop pop } ifelse } forall /Encoding ISOLatin1Encoding def currentdict end definefont pop } def\n");
    for (int f = 0; f < 6; f++) ob_f(&b, "/%s /ZF%d ISOF\n", PSN[f], f);
    ob_s(&b, "/m { moveto } bind def /l { lineto } bind def /c { curveto } bind def /h { closepath } bind def /f { fill } bind def\n<< /PageSize ["); ob_num(&b, d->pw); ob_num(&b, d->ph); ob_f(&b, "] /NumCopies %d >> setpagedevice\n", MAX(1, s->copies));
    int k = 0;
    for (int p = 1; p <= d->pages; p++) { if (!zp_sel_page(s, p)) continue; ob_f(&b, "%%%%Page: %d %d\n", p, ++k); if (zp_avance) zp_avance(zp_avance_ctx, k, np); if (zp_cancelled()) { free(b.p); *out = 0; return ZP_CANCELADO; } if (zp_has(d, p, IT_PDF)) { int e = zp_ps_page(d, s, p, &b); if (e) { free(b.p); *out = 0; return e; } ob_s(&b, "showpage\n"); continue; }
        for (int i = zp_page_start(d, p); i >= 0 && i < d->n && d->it[i].t != IT_PAGE; i++) { zpi *e = &d->it[i]; u32 c = s->color ? e->c : zp_gray(e->c);
            if (e->t == IT_TEXT && raro(e->s)) { ob_num(&b, R(c)); ob_num(&b, G(c)); ob_num(&b, B(c)); ob_s(&b, "setrgbcolor "); trazos(&b, e, d->ph); }
            else if (e->t == IT_TEXT) { ob_num(&b, R(c)); ob_num(&b, G(c)); ob_num(&b, B(c)); ob_f(&b, "setrgbcolor /ZF%d ", e->font); ob_num(&b, e->size); ob_s(&b, "selectfont "); ob_num(&b, e->x); ob_num(&b, d->ph - e->y); ob_s(&b, "moveto "); ps_str(&b, e->s); ob_s(&b, " show\n"); }
            else if (e->t == IT_RECT) { if (e->c != ZP_NONE) { ob_num(&b, R(c)); ob_num(&b, G(c)); ob_num(&b, B(c)); ob_s(&b, "setrgbcolor "); ob_num(&b, e->x); ob_num(&b, d->ph - e->y - e->h); ob_num(&b, e->w); ob_num(&b, e->h); ob_s(&b, "rectfill\n"); } if (e->c2 != ZP_NONE) { u32 c2 = s->color ? e->c2 : zp_gray(e->c2); ob_num(&b, R(c2)); ob_num(&b, G(c2)); ob_num(&b, B(c2)); ob_s(&b, "setrgbcolor "); ob_num(&b, e->lw); ob_s(&b, "setlinewidth "); ob_num(&b, e->x); ob_num(&b, d->ph - e->y - e->h); ob_num(&b, e->w); ob_num(&b, e->h); ob_s(&b, "rectstroke\n"); } }
            else if (e->t == IT_LINE) { ob_num(&b, R(c)); ob_num(&b, G(c)); ob_num(&b, B(c)); ob_s(&b, "setrgbcolor "); ob_num(&b, e->lw); ob_s(&b, "setlinewidth newpath "); ob_num(&b, e->x); ob_num(&b, d->ph - e->y); ob_s(&b, "moveto "); ob_num(&b, e->w); ob_num(&b, d->ph - e->h); ob_s(&b, "lineto stroke\n"); }
            else if (e->t == IT_IMG) { int col = s->color; ob_s(&b, "gsave "); ob_num(&b, e->x); ob_num(&b, d->ph - e->y - e->h); ob_s(&b, "translate "); ob_num(&b, e->w); ob_num(&b, e->h); ob_f(&b, "scale\n%d %d 8 [%d 0 0 -%d 0 %d] currentfile /ASCIIHexDecode filter %s\n", e->iw, e->ih, e->iw, e->ih, e->ih, col ? "false 3 colorimage" : "image");
                static const char hx[] = "0123456789ABCDEF"; int lc = 0; for (long q = 0; q < (long)e->iw * e->ih; q++) { u32 v = e->px[q]; u8 x[3] = {v >> 16, v >> 8, v}; if (!col) x[0] = zp_gray(v) & 255; for (int j = 0; j < (col ? 3 : 1); j++) { ob_c(&b, hx[x[j] >> 4]); ob_c(&b, hx[x[j] & 15]); } if ((lc += col ? 6 : 2) >= 72) { ob_c(&b, '\n'); lc = 0; } } ob_s(&b, ">\ngrestore\n"); } }
        ob_s(&b, "showpage\n"); }
    ob_s(&b, "%%EOF\n"); *out = b.p; return b.n;
}

/* cancelar: el escritorio crea /rd/tmp/IMPRESION-CANCELAR/<trabajo>; se mira en cada banda al preparar y entre trozos de 64 KB al enviar */
static char q_name[64];
int zp_cancelled(void) { if (!q_name[0]) return 0; char f[120]; zdirent d; snprintf(f, 120, "/rd/tmp/IMPRESION-CANCELAR/%s", q_name); return !z_stat(f, &d); }
/* ---------- texto plano (impresoras de agujas o de lineas) ---------- */
typedef struct { char (*pg)[81]; const double *m; double w, h; } ptc; static void pt_cb(void *v, u32 u, double x, double y, double w, double z) { ptc *q = v; double X = q->m[0] * x + q->m[2] * y + q->m[4], Y = q->m[1] * x + q->m[3] * y + q->m[5]; int r = (int)(Y / q->h * 66), c = (int)(X / q->w * 80); if (r >= 0 && r < 66 && c >= 0 && c < 80 && u > 32) { int t = zp_winansi(u); q->pg[r][c] = t < 0x80 ? t : t >= 0xC0 ? "AAAAAAACEEEEIIIIDNOOOOOxOUUUUYPsaaaaaaaceeeeiiiidnooooo/ouuuuypy"[t - 0xC0] : '?'; } }
long zp_render_txt(zpdoc *d, const zpset *s, u8 **out) {
    ob_t b = {0}; int first = 1;
    for (int p = 1; p <= d->pages; p++) { if (!zp_sel_page(s, p)) continue; if (!first) ob_c(&b, '\f'); first = 0; static char pg[66][81]; memset(pg, ' ', sizeof pg);
        for (int i = zp_page_start(d, p); i >= 0 && i < d->n && d->it[i].t != IT_PAGE; i++) { zpi *e = &d->it[i]; if (e->t == IT_PDF && zp_pdfops) { double m[6]; zp_pdfmat(d, e, m); ptc q = {pg, m, d->pw, d->ph}; zp_pdfops->text(e->pdf, e->iw, pt_cb, &q); } if (e->t != IT_TEXT) continue; int r = (int)(e->y / d->ph * 66), c = (int)(e->x / d->pw * 80); if (r < 0 || r >= 66) continue; u8 t[1024]; int n = to_win(e->s, t, sizeof t); for (int j = 0; j < n && c + j < 80; j++) if (c + j >= 0) pg[r][c + j] = t[j] < 0x80 ? t[j] : t[j] >= 0xC0 && t[j] <= 0xFF ? "AAAAAAACEEEEIIIIDNOOOOOxOUUUUYPsaaaaaaaceeeeiiiidnooooo/ouuuuypy"[t[j] - 0xC0] : '?'; }
        int last = 65; while (last > 0) { int e = 0; for (int c = 0; c < 80; c++) if (pg[last][c] != ' ') e = 1; if (e) break; last--; }
        for (int r = 0; r <= last; r++) { int e = 79; while (e >= 0 && pg[r][e] == ' ') e--; ob_add(&b, pg[r], e + 1); ob_s(&b, "\r\n"); } }
    ob_c(&b, '\f'); *out = b.p; return b.n;
}

/* ---------- impresoras guardadas ---------- */
#define PFILE "/sys/ZUNZUN/IMPRESORAS.TXT"
int zp_printers(zprinter *o, int max) { char *t = z_readfile(PFILE, 0); if (!t) { int n = zp_net_printers(o, max); if (n) o[0].def = 1; return n; }   /* sin impresoras propias: las de la red, la primera la predeterminada */ int n = 0; char *p = t;
    while (*p && n < max) { char *e = strchr(p, '\n'); if (e) *e = 0; zprinter *r = &o[n]; memset(r, 0, sizeof *r); char *f[8]; int k = 0; f[k++] = p; for (char *q = p; *q && k < 8; q++) if (*q == '|') { *q = 0; f[k++] = q + 1; }
        if (k >= 6) { strncpy0(r->name, f[0], 64); strncpy0(r->uri, f[1], 160); strncpy0(r->lang, f[2], 8); r->paper = atoi(f[3]); r->color = atoi(f[4]); r->def = atoi(f[5]); r->dpi = k > 6 ? atoi(f[6]) : 300; if (k > 7) strncpy0(r->model, f[7], 64); n++; }
        if (!e) break; p = e + 1; }
    free(t); return n + zp_net_printers(o + n, max - n); }
/* impresoras que el administrador de la Red local ha compartido (en /sys/ZUNZUN/RED.TXT), menos las de este equipo:
   "impresora=id|nombre|equipo|impresora_del_equipo|lenguaje|papel|ppp|color|modelo" */
int zp_net_printers(zprinter *o, int max) { zsys sy; z_sysinfo(&sy); char mac[13]; for (int i = 0; i < 6; i++) { mac[2 * i] = "0123456789abcdef"[sy.hwmac[i] >> 4]; mac[2 * i + 1] = "0123456789abcdef"[sy.hwmac[i] & 15]; } mac[12] = 0;
    char fc[64], fi[64]; snprintf(fc, 64, "/sys/ZUNZUN/RED-%s.TXT", mac); snprintf(fi, 64, "/sys/ZUNZUN/RED-ID-%s.TXT", mac); char *t = z_readfile(fc, 0), *idf = z_readfile(fi, 0); int n = 0; char me[16] = "";
    if (idf) { char *p = strstr(idf, "id="); if (p) { int i = 0; p += 3; while (p[i] && p[i] != '\n' && i < 15) { me[i] = p[i]; i++; } me[i] = 0; } free(idf); }
    for (char *p = t; p && *p && n < max; ) { char *e = strchr(p, '\n'); if (e) *e = 0;
        if (!strncmp(p, "impresora=", 10)) { char *f[10]; int k = 0; f[k++] = p + 10; for (char *q = p + 10; *q && k < 10; q++) if (*q == '|') { *q = 0; f[k++] = q + 1; }
            if (k >= 8 && strcmp(f[2], me)) { zprinter *r = &o[n++]; memset(r, 0, sizeof *r); snprintf(r->name, 64, "%s", f[1]); snprintf(r->uri, 160, "red://%s/%s", f[2], f[0]); strncpy0(r->lang, f[4], 8); r->paper = atoi(f[5]); r->dpi = atoi(f[6]); r->color = atoi(f[7]); if (k > 8) strncpy0(r->model, f[8], 64); } }
        p = e ? e + 1 : 0; }
    free(t); return n; }
int zp_save_printers(const zprinter *o, int n) { ob_t b = {0}; for (int i = 0; i < n; i++) if (strncmp(o[i].uri, "red://", 6)) ob_f(&b, "%s|%s|%s|%d|%d|%d|%d|%s\n", o[i].name, o[i].uri, o[i].lang, o[i].paper, o[i].color, o[i].def, o[i].dpi, o[i].model); int e = z_writefile(PFILE, b.p ? (char *)b.p : "", b.n); free(b.p); z_sync(); return e; }

/* ---------- envio ---------- */
static int host_port(const char *s, u32 *ip, int *port, char *path, int defp) { char h[128]; int i = 0; while (*s && *s != ':' && *s != '/' && i < 127) h[i++] = *s++; h[i] = 0; *port = defp; if (*s == ':') { *port = atoi(s + 1); while (*s && *s != '/') s++; } if (path) strcpy(path, *s ? s : "/ipp/print"); return z_parse_ip(h, ip) ? 0 : z_dns(h, ip); }
static int send_all(int sk, const u8 *d, long n) { long o = 0; while (o < n) { if (zp_cancelled()) return ZP_CANCELADO; long r = z_send(sk, d + o, MIN(65536LL, n - o)); if (r <= 0) return r < 0 ? (int)r : -5; o += r; } return 0; }
static const char *mime(const char *lang) { return !strcmp(lang, "pdf") ? "application/pdf" : !strcmp(lang, "ps") ? "application/postscript" : !strcmp(lang, "pcl") ? "application/vnd.hp-PCL" : !strcmp(lang, "pwg") ? "image/pwg-raster" : "text/plain"; }
static void ipp_attr(ob_t *b, int tag, const char *name, const char *val, int vlen) { ob_c(b, tag); ob_be16(b, strlen(name)); ob_s(b, name); ob_be16(b, vlen < 0 ? (int)strlen(val) : vlen); ob_add(b, val, vlen < 0 ? (long)strlen(val) : vlen); }
static int ipp_call(const char *uri, int op, const char *fmt, const char *job, const u8 *doc, long dlen, u8 **resp, long *rlen) {
    u32 ip; int port; char path[128]; if (host_port(uri, &ip, &port, path, 631)) return -2; ob_t b = {0}; ob_be16(&b, 0x0200); ob_be16(&b, op); ob_be32(&b, 1); ob_c(&b, 0x01);
    ipp_attr(&b, 0x47, "attributes-charset", "utf-8", -1); ipp_attr(&b, 0x48, "attributes-natural-language", "en", -1); char pu[200]; snprintf(pu, 200, "ipp://%s", uri); ipp_attr(&b, 0x45, "printer-uri", pu, -1); ipp_attr(&b, 0x42, "requesting-user-name", "zunzun", -1);
    if (op == 2) { ipp_attr(&b, 0x42, "job-name", job, -1); ipp_attr(&b, 0x49, "document-format", fmt, -1); }
    else { ipp_attr(&b, 0x44, "requested-attributes", "printer-make-and-model", -1); static const char *more[] = {"document-format-supported", "color-supported", "printer-state", "media-default", "printer-resolution-default"}; for (int i = 0; i < 5; i++) ipp_attr(&b, 0x44, "", more[i], -1); }
    ob_c(&b, 0x03); if (doc) ob_add(&b, doc, dlen);
    int sk = z_socket(1); if (sk < 0) { free(b.p); return sk; } int e = z_connect(sk, ip, port, 8000); if (e) { z_close(sk); free(b.p); return e; }
    char hp[128]; strncpy0(hp, uri, 128); { char *sl = strchr(hp, '/'); if (sl) *sl = 0; } char hd[300]; int hl = snprintf(hd, 300, "POST %s HTTP/1.1\r\nHost: %s\r\nContent-Type: application/ipp\r\nContent-Length: %ld\r\nConnection: close\r\n\r\n", path, hp, b.n); e = send_all(sk, (u8 *)hd, hl); if (!e) e = send_all(sk, b.p, b.n); free(b.p); if (e) { z_close(sk); return e; }
    long cap = 65536, got = 0; u8 *r = malloc(cap); for (;;) { if (got == cap) { cap *= 2; r = realloc(r, cap); } long n = z_recv(sk, r + got, cap - got, 20000); if (n <= 0) break; got += n; } z_close(sk);
    u8 *body = 0; for (long i = 0; i + 3 < got; i++) if (!memcmp(r + i, "\r\n\r\n", 4)) { body = r + i + 4; break; } if (!body || got < 12 || memcmp(r + 9, "200", 3)) { free(r); return -5; }
    long bl = got - (body - r); if (bl < 8) { free(r); return -5; } int st = body[2] << 8 | body[3]; if (resp) { *resp = malloc(bl); memcpy(*resp, body, bl); *rlen = bl; } free(r); return st < 0x100 ? 0 : -(1000 + st);
}
int zp_ipp_query(const char *uri, char *model, int mcap, char *formats, int fcap, int *color) {
    u8 *r; long n; int e = ipp_call(uri, 0x000B, 0, 0, 0, 0, &r, &n); if (e) return e; if (model) model[0] = 0; if (formats) formats[0] = 0; if (color) *color = 0; char last[64] = "";
    long p = 8; while (p < n) { int tag = r[p++]; if (tag == 3) break; if (tag < 0x10) continue; if (p + 2 > n) break; int nl = r[p] << 8 | r[p + 1]; p += 2; char name[64] = ""; if (nl) { memcpy(name, r + p, MIN(nl, 63)); name[MIN(nl, 63)] = 0; strcpy(last, name); } else strcpy(name, last); p += nl; if (p + 2 > n) break; int vl = r[p] << 8 | r[p + 1]; p += 2; if (p + vl > n) break;
        if (!strcmp(name, "printer-make-and-model") && model) { memcpy(model, r + p, MIN(vl, mcap - 1)); model[MIN(vl, mcap - 1)] = 0; }
        else if (!strcmp(name, "document-format-supported") && formats && (long)strlen(formats) + vl + 2 < fcap) { { int fl = strlen(formats); memcpy(formats + fl, r + p, vl); formats[fl + vl] = ','; formats[fl + vl + 1] = 0; } }
        else if (!strcmp(name, "color-supported") && color && vl == 1) *color = r[p];
        p += vl; }
    free(r); return 0; }
int zp_usb_list(zusbprn *o, int max) { return SC2(107, o, max); }
int zp_send(const zprinter *pr, const u8 *data, long len, const char *job) {
    const char *u = pr->uri;
    if (!strncmp(u, "file:", 5)) return z_writefile(u + 5, (const char *)data, len);
    if (!strncmp(u, "socket://", 9)) { u32 ip; int port; if (host_port(u + 9, &ip, &port, 0, 9100)) return -2; int sk = z_socket(1); if (sk < 0) return sk; int e = z_connect(sk, ip, port, 8000); if (!e) e = send_all(sk, data, len); z_close(sk); return e; }
    if (!strncmp(u, "ipp://", 6)) return ipp_call(u + 6, 0x0002, mime(pr->lang), job, data, len, 0, 0);
    if (!strncmp(u, "red://", 6)) { z_mkdir("/rd/tmp"); z_mkdir("/rd/tmp/RED-IMPRIMIR"); char b[200], f[160]; unsigned long id = (unsigned long)z_ms(); snprintf(b, 200, "/rd/tmp/RED-IMPRIMIR/%012lu", id);
        snprintf(f, 160, "%s.bin", b); int e = z_writefile(f, (const char *)data, len); if (e) return e; char inf[400]; int l = snprintf(inf, 400, "%s|%s", u + 6, job ? job : "Ru Flux"); for (int i = 0; i < l; i++) if (inf[i] == '\n') inf[i] = ' ';
        snprintf(f, 160, "%s.inf", b); z_writefile(f, inf, l); char res[160]; snprintf(res, 160, "%s.res", b); u64 t0 = z_ms();
        /* el servicio de la Red local lo recoge (lo renombra a .env), lo manda al equipo de la impresora y deja el resultado en .res */
        for (;;) { char *r = z_readfile(res, 0); if (r) { int rc = atoi(r); free(r); z_unlink(res); return rc; }
            if (zp_cancelled()) { char g[160]; snprintf(g, 160, "%s.inf", b); if (!z_unlink(g)) { snprintf(g, 160, "%s.bin", b); z_unlink(g); } return ZP_CANCELADO; }
            if (z_ms() - t0 > 180000) return -110; z_sleep(200); } }
    if (!strncmp(u, "usb://", 6)) { zusbprn l[8]; int n = zp_usb_list(l, 8), k = -1; for (int i = 0; i < n; i++) if (!strcmp(l[i].id, u + 6) || (k < 0 && atoi(u + 6) == i && isdigit(u[6]))) k = i; if (k < 0) return -2; long o = 0; while (o < len) { if (zp_cancelled()) { SC3(108, k, "\x1B%-12345X", 9); return ZP_CANCELADO; } long r = SC3(108, k, data + o, MIN(65536LL, len - o)); if (r <= 0) return r < 0 ? (int)r : -5; o += r; } return 0; }
    return -22;
}
long zp_render(zpdoc *d, const zpset *s, const char *lang, u8 **out) { if (!strcmp(lang, "pdf")) return zp_render_pdf(d, s, out); if (!strcmp(lang, "ps")) return zp_render_ps(d, s, out); if (!strcmp(lang, "pcl")) return zp_render_pcl(d, s, out); if (!strcmp(lang, "pwg")) return zp_render_pwg(d, s, out); if (!strcmp(lang, "qpdl")) return zp_render_qpdl(d, s, out); return zp_render_txt(d, s, out); }
/* cola de impresion visible: un archivo por trabajo en /rd/tmp/IMPRESION con "estado|hora|impresora|titulo|bytes|error"
   (estado 0 preparando, 1 enviando, 2 enviado, 3 error). La barra de tareas lo lee. */
#define QDIR "/rd/tmp/IMPRESION"
static void q_set(const char *f, int st, const char *pr, const char *job, long n, int err) { u32 t[6]; z_time(t); char b[400]; int l = snprintf(b, 400, "%d|%02u:%02u|%s|%s|%ld|%d\n", st, t[2], t[1], pr, job ? job : "", n, err); z_writefile(f, b, l); }
static void q_trim(void) { zdirent e; char nm[40][64]; int c = 0; for (int i = 0; c < 40 && !z_readdir(QDIR, i, &e); i++) if (e.name[0] != '.') strncpy0(nm[c++], e.name, 64); if (c <= 20) return; for (int i = 0; i < c; i++) for (int j = i + 1; j < c; j++) if (strcmp(nm[j], nm[i]) < 0) { char x[64]; strcpy(x, nm[i]); strcpy(nm[i], nm[j]); strcpy(nm[j], x); } for (int i = 0; i < c - 20; i++) { char f[120]; snprintf(f, 120, QDIR "/%s", nm[i]); z_unlink(f); } }
int zp_print(zpdoc *d, const zprinter *p, const zpset *s, const char *job) { z_mkdir("/rd/tmp"); z_mkdir(QDIR); q_trim(); char qf[120]; snprintf(q_name, 64, "%012lu.txt", (unsigned long)z_ms()); snprintf(qf, 120, QDIR "/%s", q_name); q_set(qf, 0, p->name, job, 0, 0);
    zpset S = *s; if (!strcmp(p->lang, "qpdl") && (p->dpi >= 1200 || S.dpi >= 1200)) S.calidad = S.dpi == 600 ? 0 : 1; s = &S;
    u8 *o; long n = zp_render(d, s, p->lang, &o); if (n == ZP_CANCELADO || (n > 0 && zp_cancelled())) { if (n > 0) free(o); q_set(qf, 4, p->name, job, 0, 0); q_name[0] = 0; char m[200]; snprintf(m, 200, "[prueba] imprimir %s (%s): cancelado", p->name, p->lang); z_log(m); return ZP_CANCELADO; } if (n <= 0) { q_set(qf, 3, p->name, job, 0, -12); return -12; } q_set(qf, 1, p->name, job, n, 0); int e = zp_send(p, o, n, job); free(o); q_set(qf, e == ZP_CANCELADO ? 4 : e ? 3 : 2, p->name, job, n, e == ZP_CANCELADO ? 0 : e); q_name[0] = 0; char m[200]; snprintf(m, 200, "[prueba] imprimir %s (%s, %ld bytes): %d", p->name, p->lang, n, e); z_log(m); return e; }
int zp_send_job(const zprinter *p, const u8 *data, long len, const char *job) { z_mkdir("/rd/tmp"); z_mkdir(QDIR); q_trim(); char qf[120]; snprintf(q_name, 64, "%012lu.txt", (unsigned long)z_ms()); snprintf(qf, 120, QDIR "/%s", q_name);
    q_set(qf, 1, p->name, job, len, 0); int e = zp_send(p, data, len, job); q_set(qf, e == ZP_CANCELADO ? 4 : e ? 3 : 2, p->name, job, len, e == ZP_CANCELADO ? 0 : e); q_name[0] = 0; return e; }
/* elige el lenguaje a partir del IEEE 1284 (USB) o de los formatos IPP */
const char *zp_guess_lang(const char *s) {
    if (!s) return 0; char u[600]; int i = 0; for (; s[i] && i < 599; i++) u[i] = toupper(s[i]); u[i] = 0;
    /* Samsung con SPL2/QPDL (lenguaje "GDI" que ZunzunOS genera, en pruebas) */
    if (strstr(u, "SAMSUNG") && (strstr(u, "ML-1640") || strstr(u, "ML-2240") || strstr(u, "QPDL") || strstr(u, "SPL2"))) return "qpdl";
    if (strstr(u, "SPL") || strstr(u, "ZJS") || strstr(u, "CAPT") || strstr(u, "GDI") || strstr(u, "QPDL") || strstr(u, "LIDIL") || strstr(u, "HBP")) { if (!strstr(u, "PCL") && !strstr(u, "POSTSCRIPT") && !strstr(u, "PDF") && !strstr(u, "PWG")) return 0; }
    if (strstr(u, "APPLICATION/PDF") || strstr(u, "CMD:PDF") || strstr(u, ",PDF")) return "pdf";
    if (strstr(u, "PWG") || strstr(u, "IMAGE/PWG-RASTER")) return "pwg";
    if (strstr(u, "POSTSCRIPT") || strstr(u, "BR-SCRIPT") || strstr(u, "PS;") || strstr(u, ",PS,") || strstr(u, "PS3")) return "ps";
    if (strstr(u, "PCL")) return "pcl";
    if (strstr(u, "TEXT/PLAIN") || strstr(u, "ESC/P") || strstr(u, "ESCP") || strstr(u, "EPSON")) return "txt";
    return 0;
}

/* ---------- dialogo Imprimir ---------- */
typedef struct { zwin *w; zpset s; zprinter pr[12]; int npr, sel, page; zpdoc *doc, *orig; int lib, num;   /* lib: en librillo (doc son las caras de las hojas, y orig, el documento) */ u32 *pv; int pvw, pvh; char msg[160]; void (*build)(zpdoc *, const zpset *, void *); void *ctx; const char *title; int aj; } dlg_t; static void dlg_draw(dlg_t *g);
#define DX 330
#define FY 194
#ifdef __x86_64__
static int dlg_puede(dlg_t *g) { return !g->sel || strcmp(g->pr[g->sel - 1].lang, "txt"); }   /* las de agujas no pueden encoger la letra */
#else
static int dlg_puede(dlg_t *g) { (void)g; return 0; }
#endif
static int dlg_np(dlg_t *g) { return zp_npages(g->orig ? g->orig : g->doc); }   /* paginas del documento */
static int dlg_eleg(dlg_t *g) { int n = 0; for (int p = 1; p <= dlg_np(g); p++) n += zp_sel_page(&g->s, p); return n; }
static zpset dlg_set(dlg_t *g) { zpset s = g->s; if (g->lib) { s.land = 1; s.from = s.to = 0; } return s; }   /* lo que se manda ya son las caras */
static void dlg_build(dlg_t *g) { zp_free(g->doc); zp_free(g->orig); g->orig = 0; if (!dlg_puede(g)) g->lib = 0; zpset b = g->s; if (g->lib) { b.ajuste = 1; b.mx = b.my = MAX(b.mx, b.my) * 1.42; }
    g->doc = zp_new(&b); g->build(g->doc, &b, g->ctx); if (!zp_npages(g->doc)) zp_page(g->doc); if (g->lib) { g->orig = g->doc; g->doc = zp_librillo(g->orig, &g->s, 0, g->num); if (!zp_npages(g->doc)) zp_page(g->doc); } if (g->page > zp_npages(g->doc)) g->page = 1; free(g->pv); g->pv = 0; }
static void dlg_preview(dlg_t *g) { if (g->pv) return; double pw = zp_pw(g->doc), ph = zp_ph(g->doc); int dpi = (int)MIN(296 * 72 / pw, 396 * 72 / ph); zpset s = g->s; s.color = g->s.color; g->pv = zp_raster(g->doc, &s, g->page, MAX(dpi, 8), &g->pvw, &g->pvh); }
static void opt(zwin *w, int x, int y, const char *a, const char *b, int v) { ui_button(w, x, y, 120, 26, a, v == 0 ? 2 : 0); int m = MAX(120, g_textw(tr(b)) + 16); ui_button(w, x + 126, y, m, 26, b, v == 1 ? 2 : 0); }
static void num(zwin *w, int x, int y, int v, const char *zero) { ui_button(w, x, y, 26, 26, "-", 0); char t[16]; if (!v && zero) strncpy0(t, tr(zero), 16); else snprintf(t, 16, "%d", v); g_rect(w, x + 30, y, 56, 26, UI_WHITE); g_frame(w, x + 30, y, 56, 26, UI_LINE); g_text(w, x + 58 - g_textw(t) / 2, y + 5, t, UI_TEXT); ui_button(w, x + 90, y, 26, 26, "+", 0); }
static const char *dlg_lang(dlg_t *g) { return g->sel ? g->pr[g->sel - 1].lang : "pdf"; }
static int dlg_ppp(dlg_t *g) { if (!g->sel) return 0; int q = !strcmp(dlg_lang(g), "qpdl"); if (g->s.calidad) return q ? 1200 : 600; int d = g->pr[g->sel - 1].dpi; return q ? 600 : d == 150 ? 150 : 300; }
/* papel, color, calidad y margen fisico de la impresora elegida */
static void dlg_prn(dlg_t *g) { g->s.mx = g->s.my = 0; g->s.dpi = 300; if (!g->sel) { g->s.color = 1; return; } zprinter *p = &g->pr[g->sel - 1]; int q = !strcmp(p->lang, "qpdl"); g->s.paper = p->paper; g->s.color = p->color; g->s.calidad = p->dpi >= (q ? 1200 : 600); g->s.mx = q ? 11.6 : 12.2; g->s.my = q ? 15 : 12.2; }
static void dlg_av(void *c, int k, int t) { dlg_t *g = c; if (t > 1) snprintf(g->msg, 160, "%s %d / %d...", tr("Preparando la página"), k, t); else strcpy(g->msg, tr("Preparando la página...")); dlg_draw(g); }
static void dlg_draw(dlg_t *g) {
    zwin *w = g->w; g_clear(w, UI_BG); dlg_preview(g); g_rect(w, 10, 10, 304, 404, 0x6B7280);
    if (g->pv) { int x = 12 + (300 - g->pvw) / 2, y = 12 + (400 - g->pvh) / 2; g_rect(w, x + 3, y + 3, g->pvw, g->pvh, 0x374151); g_image(w, x, y, g->pvw, g->pvh, g->pv); }
    if (g->pv && g->lib) { int y = 12 + (400 - g->pvh) / 2; for (int k = 0; k < g->pvh; k += 8) g_rect(w, 162, y + k, 1, MIN(4, g->pvh - k), 0x94A3B8); }   /* por donde se dobla */
    char t[64]; if (g->lib) snprintf(t, 64, "%d / %d  %s", g->page, zp_npages(g->doc), tr(g->page & 1 ? "anverso" : "dorso")); else snprintf(t, 64, "%d / %d", g->page, zp_npages(g->doc)); ui_button(w, 10, 422, 40, 26, "<", 0); g_text(w, 162 - g_textw(t) / 2, 427, t, UI_TEXT); ui_button(w, 274, 422, 40, 26, ">", 0);
    g_textb(w, DX, 10, tr("Impresora"), UI_TEXT); for (int i = 0; i <= g->npr && i < 6; i++) { int y = 32 + i * 26; if (i == g->sel) g_rect(w, DX, y, 410, 26, UI_ACC2); const char *n = i == 0 ? tr("Guardar como PDF") : g->pr[i - 1].name; g_circle(w, DX + 14, y + 13, 7, UI_MUTED, 1); g_circle(w, DX + 14, y + 13, 6, UI_WHITE, 1); if (i == g->sel) g_circle(w, DX + 14, y + 13, 4, UI_ACC, 1); g_text(w, DX + 28, y + 5, n, UI_TEXT); if (i && g->pr[i - 1].def) g_text(w, DX + 410 - g_textw(tr("predeterminada")) - 6, y + 5, tr("predeterminada"), UI_MUTED); }
    int y = FY; g_text(w, DX, y + 5, tr("Papel"), UI_TEXT); opt(w, DX + 110, y, "A4", "Carta (EE. UU.)", g->s.paper); y += 34;
    g_text(w, DX, y + 5, tr("Orientación"), UI_TEXT); opt(w, DX + 110, y, "Vertical", "Horizontal", g->s.land); y += 34;
    g_text(w, DX, y + 5, tr("Color"), UI_TEXT); opt(w, DX + 110, y, "Color", "Escala de grises", !g->s.color); y += 34;
    g_text(w, DX, y + 5, tr("Copias"), UI_TEXT); num(w, DX + 110, y, g->s.copies, 0); if (dlg_puede(g)) ui_button(w, DX + 246, y, 164, 26, "Librillo", g->lib ? 2 : 0); y += 34;
    g_text(w, DX, y + 5, tr("Páginas"), UI_TEXT); num(w, DX + 110, y, g->s.from, "1"); g_text(w, DX + 232, y + 5, "-", UI_TEXT); num(w, DX + 246, y, g->s.to, "última"); y += 34;
    if (g->sel && strcmp(dlg_lang(g), "txt")) { g_text(w, DX, y + 5, tr("Calidad"), UI_TEXT); opt(w, DX + 110, y, "Normal", "Máxima", g->s.calidad); snprintf(t, 64, "%d %s", dlg_ppp(g), tr("ppp")); g_text(w, DX + 364, y + 5, t, UI_MUTED); } y += 34;
    if (g->lib) { g_text(w, DX, y + 5, tr("Librillo"), UI_TEXT); ui_button(w, DX + 110, y, 146, 26, "Numerar páginas", g->num ? 2 : 0); int n = dlg_eleg(g); snprintf(t, 64, "%d %s, %d %s", n, tr(n == 1 ? "página" : "páginas"), (n + 3) / 4, tr(n <= 4 ? "hoja" : "hojas")); g_text(w, DX + 264, y + 5, t, UI_MUTED); }
    else if (g->aj) { static const char *A[] = {"Automático", "Ajustar", "Real 100 %"}; g_text(w, DX, y + 5, tr("Tamaño"), UI_TEXT); for (int i = 0; i < 3; i++) ui_button(w, DX + 110 + i * 102, y, 98, 26, A[i], g->s.ajuste == i ? 2 : 0); }
    g_text(w, DX, 437, g->msg, UI_MUTED); if (g->sel) ui_button(w, w->w - 402, w->h - 40, 156, 30, "Guardar como PDF", 0); ui_button(w, w->w - 236, w->h - 40, 110, 30, "Cancelar", 0); ui_button(w, w->w - 120, w->h - 40, 110, 30, g->sel ? "Imprimir" : "Guardar", 2); zw_present(w);
}
static int hit(zevent *e, int x, int y, int w, int h) { return e->x >= x && e->x < x + w && e->y >= y && e->y < y + h; }
static void dlg_paper(dlg_t *g) { g->s.pw = g->s.paper == 1 ? 612 : 595.28; g->s.ph = g->s.paper == 1 ? 792 : 841.89; }
/* cambia el destino (0 = PDF) con su papel, color y margenes */
static void dlg_dest(dlg_t *g, int q) { g->sel = q; dlg_prn(g); dlg_paper(g); char m[120]; snprintf(m, 120, "[prueba] destino de impresion: %s", q ? g->pr[q - 1].name : "pdf"); z_log(m); }
/* librillo: los anversos ya estan mandados; explica como volver a poner las hojas y espera. 1: a por los dorsos (*rev: empezando por la ultima hoja) */
static int dlg_vuelta(int hojas, int *rev, const char *msg) {
    zsys sy; z_sysinfo(&sy); int w = MIN(620, (int)sy.scr_w), h = 262, r = -1; zwin *d = zw_new("Librillo: ahora, los dorsos", ((int)sy.scr_w - w) / 2, ((int)sy.scr_h - h) / 2, w, h, WF_DECOR); if (!d) return 0; z_log("[prueba] librillo: a dar la vuelta"); zevent e; int pinta = 1;
    while (r < 0) { if (pinta) { char t[160]; g_clear(d, UI_BG); snprintf(t, 160, "1. %s (%d).", tr("Espera a que salgan todas las hojas"), hojas); g_text(d, 16, 14, t, UI_TEXT);
            g_text(d, 16, 36, tr("2. Vuelve a ponerlas en la bandeja tal como han salido, sin girarlas."), UI_TEXT); g_text(d, 16, 58, tr("3. Pulsa Imprimir los dorsos."), UI_TEXT);
            g_text(d, 16, 97, tr("Empezar por"), UI_TEXT); ui_button(d, 150, 92, 170, 26, "La última hoja", *rev ? 2 : 0); ui_button(d, 326, 92, 170, 26, "La primera hoja", *rev ? 0 : 2);
            g_text(d, 16, 132, tr("Si los dorsos no caen detrás de su cara, cambia por dónde empezar."), UI_MUTED); g_text(d, 16, 152, tr("Si salen boca abajo, gira el montón media vuelta en la bandeja."), UI_MUTED); g_text(d, 16, 182, msg, 0xB91C1C);
            ui_button(d, w - 316, h - 42, 100, 30, "Cancelar", 0); ui_button(d, w - 206, h - 42, 190, 30, "Imprimir los dorsos", 2); zw_present(d); pinta = 0; }
        if (!z_event(&e, -1)) continue; if (e.type == EV_REDRAW) { pinta = 1; continue; } if (e.win != (u32)d->id) continue;
        if (e.type == EV_CLOSE || (e.type == EV_KEY && e.ch == 27)) r = 0; else if (e.type == EV_KEY && e.ch == '\n') r = 1;
        else if (e.type == EV_DOWN) { if (ui_in(e.x, e.y, w - 316, h - 42, 100, 30)) r = 0; else if (ui_in(e.x, e.y, w - 206, h - 42, 190, 30)) r = 1; else if (ui_in(e.x, e.y, 150, 92, 346, 26)) { *rev = e.x < 323; pinta = 1; } } }
    zw_close(d); return r; }
/* manda el librillo a la impresora en dos pasadas: devuelve lo mismo que zp_print */
static int dlg_librillo(dlg_t *g, const zpset *s) {
    const zprinter *p = &g->pr[g->sel - 1]; int n = dlg_eleg(g), er; char job[160], v[8] = "", err[160] = ""; if (!n) return -22;
    zpdoc *d = zp_librillo(g->orig, &g->s, 1, g->num); snprintf(job, 160, "%s - %s", tr(g->title), tr("anversos")); er = zp_print(d, p, s, job); zp_free(d); if (er || !librillo_caras(n, 2)) return er;
    z_cfg_gets("librillo_orden", v, sizeof v); int rev = strcmp(v, "primera") != 0;
    for (;;) { if (!dlg_vuelta(librillo_caras(n, 1) * MAX(1, s->copies), &rev, err)) return ZP_CANCELADO; z_cfg_sets("librillo_orden", rev ? "ultima" : "primera");
        strcpy(g->msg, tr("Enviando a la impresora...")); dlg_draw(g); d = zp_librillo(g->orig, &g->s, rev ? 3 : 2, g->num); snprintf(job, 160, "%s - %s", tr(g->title), tr("dorsos")); er = zp_print(d, p, s, job); zp_free(d); if (!er || er == ZP_CANCELADO) return er;
        snprintf(err, 160, "%s: %s", tr("No se pudo imprimir"), er <= -1000 ? tr("la impresora rechazó el trabajo") : z_errstr(er)); } }   /* los anversos ya estan en papel: se puede volver a intentar */
int zp_default_land, zp_default_page, zp_con_ajuste;
int zp_dialog(const char *title, void (*build)(zpdoc *, const zpset *, void *), void *ctx) {
    static dlg_t G; dlg_t *g = &G; memset(g, 0, sizeof *g); g->build = build; g->ctx = ctx; g->title = title; g->npr = zp_printers(g->pr, 12); g->page = MAX(1, zp_default_page); g->aj = zp_con_ajuste; g->num = 1; g->s.copies = 1; g->s.color = 1; g->s.land = zp_default_land; zp_default_land = zp_default_page = zp_con_ajuste = 0;
    for (int i = 0; i < g->npr; i++) if (g->pr[i].def) g->sel = i + 1; dlg_prn(g);
    dlg_paper(g); zsys sy; z_sysinfo(&sy); char wt[120]; snprintf(wt, 120, "%s - %s", tr("Imprimir"), tr(title)); g->w = zw_new(wt, (sy.scr_w - 760) / 2, MAX(0, ((int)sy.scr_h - 500) / 2), 760, 500, WF_DECOR);
    dlg_build(g); dlg_draw(g); z_log("[prueba] dialogo imprimir abierto"); zevent e; int res = -1;
    for (;;) { if (!z_event(&e, -1)) continue; if (e.type == EV_REDRAW) { dlg_draw(g); continue; } if (e.win != (u32)g->w->id) continue; if (e.type == EV_CLOSE || (e.type == EV_KEY && e.ch == 27)) break;
        int ir = e.type == EV_KEY && e.ch == '\n', np = zp_npages(g->doc), nd = dlg_np(g); if (e.type == EV_KEY && !ir) { int ds = e.key == K_DOWN ? 1 : e.key == K_UP ? -1 : 0; if (ds) { int q = g->sel + ds; if (q >= 0 && q <= MIN(g->npr, 5)) { dlg_dest(g, q); dlg_build(g); dlg_draw(g); } continue; } int d = e.key == K_PGDN || e.key == K_RIGHT ? 1 : e.key == K_PGUP || e.key == K_LEFT ? -1 : 0; if (d && g->page + d >= 1 && g->page + d <= np) { g->page += d; free(g->pv); g->pv = 0; dlg_draw(g); } continue; }
        if (e.type != EV_DOWN && !ir) continue; int rb = 0, y = FY; g->msg[0] = 0;
        if (ir) { e.x = g->w->w - 100; e.y = g->w->h - 30; }
        /* PDF siempre a un clic, aunque haya una impresora predeterminada: pasa al destino PDF y sigue como el boton Guardar */
        else if (g->sel && hit(&e, g->w->w - 402, g->w->h - 40, 156, 30)) { dlg_dest(g, 0); dlg_build(g); dlg_draw(g); np = zp_npages(g->doc); nd = dlg_np(g); e.x = g->w->w - 100; e.y = g->w->h - 30; }
        if (hit(&e, 10, 422, 40, 26) && g->page > 1) { g->page--; free(g->pv); g->pv = 0; }
        else if (hit(&e, 274, 422, 40, 26) && g->page < np) { g->page++; free(g->pv); g->pv = 0; }
        else if (hit(&e, DX, 32, 410, 26 * (MIN(g->npr, 5) + 1))) { dlg_dest(g, (e.y - 32) / 26); rb = 1; }
        else if (hit(&e, DX + 110, y, 262, 26)) { g->s.paper = e.x >= DX + 236; dlg_paper(g); rb = 1; }
        else if (hit(&e, DX + 110, y + 34, 262, 26)) { g->s.land = e.x >= DX + 236; rb = 1; }
        else if (hit(&e, DX + 110, y + 68, 262, 26)) { g->s.color = e.x < DX + 236; free(g->pv); g->pv = 0; }
        else if (hit(&e, DX + 110, y + 102, 26, 26)) g->s.copies = MAX(1, g->s.copies - 1); else if (hit(&e, DX + 200, y + 102, 26, 26)) g->s.copies = MIN(99, g->s.copies + 1);
        else if (dlg_puede(g) && hit(&e, DX + 246, y + 102, 164, 26)) { g->lib = !g->lib; g->page = 1; rb = 1; char m[80]; snprintf(m, 80, "[prueba] librillo: %s", g->lib ? "si" : "no"); z_log(m); }
        else if (hit(&e, DX + 110, y + 136, 26, 26)) { g->s.from = MAX(0, g->s.from - 1); rb = g->lib; } else if (hit(&e, DX + 200, y + 136, 26, 26)) { g->s.from = MIN(nd, MAX(g->s.from, 1) + 1); rb = g->lib; }
        else if (hit(&e, DX + 246, y + 136, 26, 26)) { g->s.to = g->s.to ? g->s.to - 1 : nd - 1; rb = g->lib; } else if (hit(&e, DX + 336, y + 136, 26, 26)) { g->s.to = !g->s.to || g->s.to >= nd - 1 ? 0 : g->s.to + 1; rb = g->lib; }
        else if (g->sel && hit(&e, DX + 110, y + 170, 246, 26)) g->s.calidad = e.x >= DX + 236;
        else if (g->lib && hit(&e, DX + 110, y + 204, 146, 26)) { g->num = !g->num; rb = 1; }
        else if (!g->lib && g->aj && hit(&e, DX + 110, y + 204, 306, 26)) { g->s.ajuste = (e.x - DX - 110) / 102; rb = 1; }
        else if (hit(&e, g->w->w - 236, g->w->h - 40, 110, 30)) break;
        else if (hit(&e, g->w->w - 120, g->w->h - 40, 110, 30)) { zp_avance = dlg_av; zp_avance_ctx = g;
            if (!g->sel) { zp_avance = 0; char p[200], d[120]; z_docdir(d); char nm[80]; strncpy0(nm, tr(title), 80); { char *x = strrchr(nm, '.'); if (x && x > nm && strlen(x) < 6) *x = 0; } for (char *q = nm; *q; q++) if (strchr("/\\:*?\"<>|", *q)) *q = '_'; snprintf(p, 200, "%s/%s.pdf", d, nm); if (!ui_prompt("Guardar como PDF", "Ruta del archivo PDF:", p, 190) || !p[0]) { dlg_draw(g); continue; } if (!z_ends(p, ".pdf")) strcat(p, ".pdf");
                strcpy(g->msg, tr("Creando el PDF...")); dlg_draw(g); u8 *o; zpset S = dlg_set(g); long n = zp_render(g->doc, &S, "pdf", &o); int er = z_writefile(p, (char *)o, n); free(o); z_sync(); char m[300]; snprintf(m, 300, "[prueba] pdf guardado %s (%ld bytes): %d", p, n, er); z_log(m); if (er) { snprintf(g->msg, 160, "Error: %s", z_errstr(er)); dlg_draw(g); continue; } res = 0; break; }
            strcpy(g->msg, tr("Enviando a la impresora...")); dlg_draw(g); g->s.dpi = dlg_ppp(g); zpset S = dlg_set(g); int er = g->lib ? dlg_librillo(g, &S) : zp_print(g->doc, &g->pr[g->sel - 1], &g->s, tr(title)); zp_avance = 0; if (er == ZP_CANCELADO) break; if (er) { snprintf(g->msg, 160, "%s: %s", tr("No se pudo imprimir"), er <= -1000 ? tr("la impresora rechazó el trabajo") : z_errstr(er)); dlg_draw(g); continue; } res = 0; break; }
        if (rb) dlg_build(g); dlg_draw(g); }
    zw_close(g->w); zp_free(g->doc); zp_free(g->orig); g->doc = g->orig = 0; free(g->pv); g->pv = 0; return res;
}
/* ---------- ayudas para que cualquier programa pueda imprimir ---------- */
typedef struct { const char *title, *text, *sub; int mono; const u32 *px; int w, h; } zpq_t;
static void q_head(zpflow *f, const zpq_t *q) { zp_para(f, ZPF_SANSB, 15, 0x111827, q->title, 0, q->sub ? 2 : 10); if (q->sub) zp_para(f, ZPF_SANS, 9, 0x6B7280, q->sub, 0, 10); }
static void q_text(zpdoc *d, const zpset *s, void *c) { zpq_t *q = c; zpflow f; zp_flow_init(&f, d, 50); f.num = 1; q_head(&f, q); const char *p = q->text; char ln[1024];
    while (*p) { int n = 0; while (p[n] && p[n] != '\n' && n < 1023) n++; memcpy(ln, p, n); ln[n] = 0; if (q->mono) for (int i = 0; i < n; i++) if (ln[i] == '\t') ln[i] = ' '; zp_para(&f, q->mono ? ZPF_MONO : ZPF_SANS, q->mono ? 9 : 11, 0x111827, ln, 0, q->mono ? 0 : 3); p += n; if (*p == '\n') p++; } }
static void q_img(zpdoc *d, const zpset *s, void *c) { zpq_t *q = c; zpflow f; zp_flow_init(&f, d, 40); q_head(&f, q); double mw = f.x1 - f.x0, mh = f.ybot - f.y, k = MIN(mw / q->w, mh / q->h); if (k > 2.0) k = 2.0; double w = q->w * k, h = q->h * k; zp_image(d, f.x0 + (mw - w) / 2, f.y, w, h, q->px, q->w, q->h); }
/* imprime un texto (mono = letra de ancho fijo para tablas y terminal); sub es una linea gris bajo el titulo */
int zp_print_text(const char *title, const char *sub, const char *text, int mono) { zpq_t q = {title, text, sub, mono, 0, 0, 0}; return zp_dialog(title, q_text, &q); }
/* imprime una imagen ajustada a la hoja (horizontal si la imagen es apaisada) */
int zp_print_image(const char *title, const u32 *px, int w, int h) { zpq_t q = {title, 0, 0, 0, px, w, h}; zp_default_land = w > h * 5 / 4; return zp_dialog(title, q_img, &q); }
