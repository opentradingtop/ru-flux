/* Terminal. Esta la ventana y la linea que se escribe; la linea de ordenes (tuberias, comodines) esta en term/shell.c, las ordenes en term/ordenes.c y el
   logo en term/logo.h */
#include "z.h"
#include "zcrypto.h"
#include "version.h"
int z_http_get(const char *, char **, long *, char *, int, int *);
#define COLS 200
#define TS ((int)TH.text_sc)
#define CW_ (8 * TS)
#define CH_ (16 * TS)
#define ROWS 1500
static zwin *W; static u16 *scr; static u8 *attr; static int cx, top, cols = 88, vis = 26, view; static u32 col = 0; static char cwd[256] = "/rd", cwd_antes[256] = "/"; static char line[512]; static int ll, lc; static char hist[32][512]; static int nh, hi; static int cy;
static int ps_len, ps_y, cr, ed;   /* donde empieza la orden que se escribe, la fila del cursor, y si se esta escribiendo */
static sb_t *SAL;
/* 0 texto, 1 verde agua, 2 rojo, 3 amarillo, 4 azul (carpetas), 5 y 6 cobre (las alas), 7 y 8 agua (el cuerpo), 9 gris, 10 verde, 11 violeta */
static const u32 pal[] = {0xD1D5DB, 0x5EEAD4, 0xFCA5A5, 0xFDE68A, 0x93C5FD, 0xFDBA74, 0xF97316, 0x67E8F9, 0x22A3B8, 0x94A3B8, 0x86EFAC, 0xD8B4FE};
#define L(y) (scr + ((y) % ROWS) * COLS)
#define A(y) (attr + ((y) % ROWS) * COLS)
/* Imprimir: todo el texto de la terminal (lo que hay desde el principio del historial) */
static void print_(void) { sb_t b = {0}; sb_s(&b, ""); for (int y = top; y <= cy; y++) { u16 *r = L(y); int n = COLS; while (n > 0 && (!r[n - 1] || r[n - 1] == ' ')) n--; for (int x = 0; x < n; x++) { u32 c = r[x] ? r[x] : ' '; char u[4]; int k = 0; if (c < 0x80) u[k++] = c; else if (c < 0x800) { u[k++] = 0xC0 | c >> 6; u[k++] = 0x80 | (c & 63); } else { u[k++] = 0xE0 | c >> 12; u[k++] = 0x80 | (c >> 6 & 63); u[k++] = 0x80 | (c & 63); } sb_add(&b, u, k); } sb_s(&b, "\n"); }
    char sub_[300]; snprintf(sub_, 300, "%s: %s", _("Carpeta"), cwd); zp_print_text("Terminal", sub_, b.p, 1); free(b.p); }
/* seleccion con el raton: filas absolutas (y) y columnas */
static int tsa_y = -1, tsa_x, tsb_y = -1, tsb_x, tdrag;
static int first_row(void) { return MAX(top, cy - vis + 1 - view); }
static void cell_at(int px, int py, int *y, int *x) { *y = MIN(cy, first_row() + MAX(0, (py - 3) / CH_)); *x = MAX(0, MIN(cols, (px - 4 + CW_ / 2) / CW_)); }
static int tsel_has(void) { return tsa_y >= 0 && (tsa_y != tsb_y || tsa_x != tsb_x); }
static void tsel_ord(int *y0, int *x0, int *y1, int *x1) { if (tsa_y < tsb_y || (tsa_y == tsb_y && tsa_x <= tsb_x)) { *y0 = tsa_y; *x0 = tsa_x; *y1 = tsb_y; *x1 = tsb_x; } else { *y0 = tsb_y; *x0 = tsb_x; *y1 = tsa_y; *x1 = tsa_x; } }
static void tsel_copy(void) { if (!tsel_has()) return; int y0, x0, y1, x1; tsel_ord(&y0, &x0, &y1, &x1); sb_t b = {0}; sb_s(&b, ""); for (int y = y0; y <= y1; y++) { u16 *r = L(y); int a = y == y0 ? x0 : 0, e = y == y1 ? x1 : COLS; int sigue = r[cols - 1] != 0; if (sigue && y != y1) e = cols; else if (y != y1) { while (e > a && (!r[e - 1] || r[e - 1] == ' ')) e--; } for (int x = a; x < e; x++) { char u[4]; int k = utf8_put(r[x] ? r[x] : ' ', u); sb_add(&b, u, k); } if (y != y1 && !sigue) sb_s(&b, "\n"); } z_clip_set(b.p, b.n); char m[80]; snprintf(m, 80, "[prueba] term copio %ld bytes", b.n); z_log(m); free(b.p); }
/* "Copiar la linea": la que se ha pulsado, sin lo que pone el terminal delante; si esta vacia no se toca el portapapeles */
static void copia_linea(int py) { int y, x; cell_at(4, py, &y, &x); while (y > top && L(y - 1)[cols - 1]) y--;
    sb_t b = {0}; sb_s(&b, ""); for (int f = 1; ; f = 0, y++) { u16 *r = L(y); int a = 0, e = cols, sigue = y < cy && r[cols - 1]; while (!sigue && e > 0 && (!r[e - 1] || r[e - 1] == ' ')) e--; if (f && r[0] == '/') for (int i = 0; i + 1 < e; i++) if (r[i] == ' ') { if (r[i + 1] == '$') a = i + 3; break; }
        for (int i = a; i < e; i++) { char u[4]; int k = utf8_put(r[i] ? r[i] : ' ', u); sb_add(&b, u, k); } if (!sigue) break; }
    if (b.n) z_clip_set(b.p, b.n); free(b.p); }
static void newline(void) { cy++; cx = 0; memset(L(cy), 0, COLS * 2); memset(A(cy), 0, COLS); if (cy - top >= ROWS - 1) top++; }
static void draw(void) {
    g_clear(W, 0x0F172A); int first = MAX(top, cy - vis + 1 - view);
    if (tsel_has()) { int y0, x0, y1, x1; tsel_ord(&y0, &x0, &y1, &x1); for (int y = MAX(y0, first); y <= y1 && y < first + vis; y++) { int a = y == y0 ? x0 : 0, e = y == y1 ? x1 : cols; if (e > a) g_rect(W, 4 + a * CW_, 3 + (y - first) * CH_, (e - a) * CW_, CH_, 0x1E40AF); } }
    for (int r = 0; r < vis && first + r <= cy; r++) { int y = first + r; for (int x = 0; x < cols; x++) { u16 c = L(y)[x]; if (c) { char u[4]; int n = utf8_put(c, u); u[n] = 0; if (TS > 1) g_text2(W, 4 + x * CW_, 3 + r * CH_, u, pal[A(y)[x]], TS); else g_text(W, 4 + x * 8, 3 + r * 16, u, pal[A(y)[x]]); } } }
    if (!view) g_rect(W, 4 + cx * CW_, 3 + ((ed ? cr : cy) - first) * CH_ + CH_ - 3, CW_, 2, 0x5EEAD4);
    zw_present(W);
}
static void putc2(int c) { if (SAL) { char u[4]; int k = utf8_put(c, u); sb_add(SAL, u, k); return; } if (c == '\n') { newline(); return; } if (c == '\r') return; if (c == '\t') { do putc2(' '); while (cx % 8); return; } if (cx >= cols) newline(); L(cy)[cx] = c; A(cy)[cx] = col; cx++; }
static void puts2(const char *s) { if (SAL) { sb_s(SAL, s); return; } int c; while ((c = utf8_next(&s))) putc2(c); }
static void say(const char *f, ...) { char b[1024]; va_list a; va_start(a, f); vsnprintf(b, sizeof b, tr(f), a); va_end(a); puts2(b); }
static void flush2(void) { if (!SAL) draw(); }
static void path_of(const char *a, char *o) {
    char t[512]; if (a[0] == '/') strncpy0(t, a, 512); else snprintf(t, 512, "%s/%s", cwd, a);
    char *p = t; int n = 0; o[0] = 0; char st[32][128]; int d = 0; (void)n;
    while (*p) { while (*p == '/') p++; if (!*p) break; char *e = p; while (*e && *e != '/') e++; int l = MIN(e - p, 127); char c[128]; memcpy(c, p, l); c[l] = 0; p = e; if (!strcmp(c, ".")) continue; if (!strcmp(c, "..")) { if (d) d--; continue; } if (d < 32) strcpy(st[d++], c); }
    int k = 0; for (int i = 0; i < d; i++) k += snprintf(o + k, 256 - k, "/%s", st[i]); if (!d) strcpy(o, "/");
}
/* las quejas van siempre a la pantalla, aunque lo demas vaya a un archivo o a otra orden */
static void queja(const char *f, ...) { char b[1024]; va_list a; va_start(a, f); vsnprintf(b, sizeof b, tr(f), a); va_end(a); sb_t *s = SAL; SAL = 0; if (cx && !ed) putc2('\n'); col = 2; puts2(b); col = 0; SAL = s; }
static void err(const char *w, int e) { queja("%s: %s\n", w, z_errstr(e)); }
static void human(u64 n, char *o) { if (n >= 1ULL << 30) snprintf(o, 16, "%lu.%lu GB", n >> 30, ((n >> 20) & 1023) * 10 / 1024); else if (n >= 1 << 20) snprintf(o, 16, "%lu MB", n >> 20); else if (n >= 1024) snprintf(o, 16, "%lu KB", n >> 10); else snprintf(o, 16, "%lu B", n); }
static int copy(const char *a, const char *b) {
    int f = z_open(a, O_READ); if (f < 0) return f; int g = z_open(b, O_WRITE | O_CREATE | O_TRUNC); if (g < 0) { z_close(f); return g; }
    char *buf = malloc(65536); long r; int e = 0; while ((r = z_read(f, buf, 65536)) > 0) { long w = z_write(g, buf, r); if (w != r) { e = w < 0 ? (int)w : -28; break; } } if (r < 0) e = r; free(buf); z_close(f); z_close(g); return e;
}
/* prueba completa de un volumen: escribe, relee, nombres largos, renombra, borra */
static int t_ok, t_bad; static void chk(const char *n, int ok) { char m[128]; snprintf(m, 128, "[prueba] %s: %s", n, ok ? "OK" : "FALLO"); z_log(m); col = ok ? 1 : 2; say("%s\n", m); col = 0; flush2(); if (ok) t_ok++; else t_bad++; }
static void test_fs(const char *root) {
    char dir[256], f[320], g[320]; snprintf(dir, 256, "%s/Prueba Zunzun", root); t_ok = t_bad = 0; zdirent st;
    z_unlink(dir); chk("crear carpeta", z_mkdir(dir) == 0); snprintf(f, 320, "%s/Archivo con nombre muy largo y acentos áé ñ.dat", dir); long sz = 300000; u8 *a = malloc(sz), *b = malloc(sz);
    for (long i = 0; i < sz; i++) a[i] = (i * 7 + (i >> 8)) & 255; chk("escribir 300 KB", z_writefile(f, a, sz) == 0);
    int h = z_open(f, O_READ); long got = 0, r; while (h >= 0 && (r = z_read(h, b + got, MIN(7777, sz - got))) > 0) got += r; if (h >= 0) z_close(h); { long bad = -1; for (long i = 0; i < got && i < sz; i++) if (a[i] != b[i]) { bad = i; break; } char m[100]; if (got != sz || bad >= 0) { snprintf(m, 100, "[prueba] detalle: leidos %ld de %ld, primer error en %ld", got, sz, bad); z_log(m); } } chk("releer y comparar", got == sz && !memcmp(a, b, sz));
    chk("stat tamano", !z_stat(f, &st) && st.size == (u64)sz);
    h = z_open(f, O_WRITE); z_seek(h, 123456, 0); z_write(h, "ZUNZUN", 6); z_close(h); memcpy(a + 123456, "ZUNZUN", 6); long n2; u8 *c = z_readfile(f, &n2); chk("escritura parcial", c && n2 == sz && !memcmp(a, c, sz)); free(c);
    int cnt = 0, i = 0; while (i < 40) { snprintf(g, 320, "%s/f%d.txt", dir, i); if (z_writefile(g, "hola", 4)) break; i++; cnt++; } chk("40 archivos (directorio crece)", cnt == 40); zdirent d; int seen = 0; while (!z_readdir(dir, seen, &d)) seen++; chk("listar 41 entradas", seen == 41);
    for (i = 0; i < 40; i++) { snprintf(g, 320, "%s/f%d.txt", dir, i); z_unlink(g); } snprintf(g, 320, "%s/renombrado.bin", dir); chk("renombrar", !z_rename(f, g) && !z_stat(g, &st) && st.size == (u64)sz); chk("carpeta no vacia protegida", z_unlink(dir) == -39); chk("borrar archivo", !z_unlink(g)); chk("borrar carpeta", !z_unlink(dir) && z_stat(dir, &st) == -2);
    free(a); free(b); char m[80]; snprintf(m, 80, "[prueba] resultado fs %s: %d ok, %d fallos", root, t_ok, t_bad); z_log(m); say("%s\n", m);
}
static void test_ro(const char *p) { long n; char *d = z_readfile(p, &n); char m[320]; snprintf(m, 320, "[prueba] lectura %s: %s (%ld bytes) [%.20s]", p, d ? "OK" : "FALLO", d ? n : 0, d ? d : ""); z_log(m); say("%s\n", m); free(d); }
static void tone(int hz, int ms) { int n = 48 * ms; short *b = malloc(n * 4); double ph = 0, st = 6.283185307 * hz / 48000; for (int i = 0; i < n; i++) { short v = z_sin(ph) * 9000; b[i * 2] = v; b[i * 2 + 1] = v; ph += st; if (ph > 6.283185307) ph -= 6.283185307; } z_audio(b, n * 4); free(b); }
static void cambia_tam(zevent *e) { zw_resized(W, e->x, e->y); cols = MIN((W->w - 8) / CW_, COLS); vis = (W->h - 6) / CH_; char m[50]; snprintf(m, 50, "[prueba] term %dx%d", W->w, W->h); z_log(m); }
static const char *casa(void) { static char c[64]; z_docdir(c); return c; }   /* lo que quiere decir ~ */
static const char *memchr_(const char *s, int c, long n) { for (long i = 0; i < n; i++) if (s[i] == (char)c) return s + i; return 0; }
typedef struct { const char *n, *en, *uso, *que; int g; int (*f)(int, char **); } ord_t;
static const ord_t *orden(const char *c); static const char *parecida(const char *c);
#include "term/logo.h"
#include "term/shell.c"
/* la fila f de los datos del equipo: el titulo, la raya, "Dato: valor" y al final los colores */
static void dato_linea(char D[][2][120], int k, int f, int pinta) {
    if (f < k) { col = f == 1 ? 9 : 6; puts2(D[f][0]); if (f > 1) puts2(":"); col = 0; if (f > 1) { puts2(" "); int sitio = SAL ? 200 : cols - cx - 1; const char *p = D[f][1]; while (*p && sitio-- > 0) putc2(utf8_next(&p)); } return; }
    if (f == k || !pinta || f > k + 2) return; static const u8 C[2][6] = {{2, 5, 3, 10, 1, 7}, {6, 11, 4, 8, 9, 0}}; for (int i = 0; i < 6; i++) { col = C[f - k - 1][i]; for (int j = 0; j < 3; j++) putc2(0x2588); } col = 0; }
#include "term/ordenes.c"
static void prompt(void) { col = 1; say("%s", cwd); col = 3; say(" $ "); col = 0; ps_len = cx; ps_y = cr = cy; ed = 1; }
/* la orden que se escribe ocupa las filas que le hagan falta: cy es la ultima, y el cursor esta en cr, cx */
static void redraw_line(void) {
    for (int y = ps_y; y <= cy; y++) { int a = y == ps_y ? ps_len : 0; memset(L(y) + a, 0, (COLS - a) * 2); memset(A(y) + a, 0, COLS - a); }
    cy = ps_y; int x = ps_len, px = -1, py = 0, c; const char *s = line;
    for (;;) { if (x >= cols) { newline(); x = 0; } if (px < 0 && s - line >= lc) { px = x; py = cy; } if (!(c = utf8_next(&s))) break; L(cy)[x++] = c; }
    cx = px < 0 ? x : px; cr = px < 0 ? cy : py; ed = 1; }
/* ---------- Tabulador ---------- */
static char **op_; static int nop; static void cabe(const char *n, const char *pre, int dir) { if (strncasecmp(n, pre, strlen(pre)) || nop >= 400) return; for (int i = 0; i < nop; i++) if (!strncasecmp(op_[i], n, strlen(n)) && strlen(op_[i]) - dir == strlen(n)) return; char *s = malloc(strlen(n) + 2); strcpy(s, n); if (dir) strcat(s, "/"); op_[nop++] = s; }
static void completa(void) {
    int a = lc, com = 0; while (a > 0 && !(isspace(line[a - 1]) && !(a > 1 && line[a - 2] == '\\')) && !strchr("|;><&", line[a - 1])) a--; int q = 0; for (int i = 0; i < a; i++) if (line[i] == '"') q ^= 1; if (q) { a = lc; while (a > 0 && line[a - 1] != '"') a--; com = 1; } else if (line[a] == '"') { a++; com = 1; }
    char w[512]; int k = 0; for (int i = a; i < lc; i++) if (com || line[i] != '\\') w[k++] = line[i]; w[k] = 0; int b = a - com; while (b > 0 && isspace(line[b - 1])) b--; int prim = !b || line[b - 1] == '|' || line[b - 1] == ';' || line[b - 1] == '&'; op_ = malloc(400 * sizeof *op_); nop = 0; const char *hoja = strrchr(w, '/'); hoja = hoja ? hoja + 1 : w; zdirent d;
    if (prim && hoja == w) { for (int i = 0; i < NORD; i++) if (ORD[i].g != 9) cabe(ORD[i].n, w, 0); for (int i = 0; i < nal; i++) cabe(AL[i][0], w, 0); if (k) for (int i = 0; !z_readdir("/rd/bin", i, &d); i++) if (!d.is_dir) cabe(d.name, w, 0); }
    else { char dir[512], p[256]; memcpy(dir, w, hoja - w); dir[hoja - w] = 0; if (dir[0] == '~') { char t[512]; snprintf(t, 512, "%s%s", casa(), dir + 1); strcpy(dir, t); } path_of(dir[0] ? dir : ".", p); for (int i = 0; !z_readdir(p, i, &d); i++) if (d.name[0] != '.' || hoja[0] == '.') cabe(d.name, hoja, d.is_dir); }
    if (nop) { int c = strlen(op_[0]); for (int i = 1; i < nop; i++) { int j = 0; while (j < c && tolower(op_[0][j]) == tolower(op_[i][j])) j++; c = j; } while (c > 0 && (op_[0][c] & 0xC0) == 0x80) c--; int hl = strlen(hoja);
        if (nop == 1 || c > hl) { char n[1100]; int j = 0; memcpy(n, w, hoja - w); j = hoja - w; memcpy(n + j, op_[0], c); j += c; n[j] = 0; char o[1200]; int m = 0; int comillas = !com && strchr(n, ' ') != 0; if (comillas) o[m++] = '"'; memcpy(o + m, n, j); m += j; if (nop == 1 && n[j - 1] != '/') { if (com || comillas) o[m++] = '"'; o[m++] = ' '; } o[m] = 0; if (a + m + (ll - lc) < 500) { memmove(line + a + m, line + lc, ll - lc + 1); memcpy(line + a, o, m); lc = a + m; ll = strlen(line); } redraw_line(); }
        else { qsort(op_, nop, sizeof *op_, por_nombre); int g = lc; lc = ll; redraw_line(); newline(); int an = 0; for (int i = 0; i < nop; i++) an = MAX(an, ancho_de(op_[i]) + 2); int cs = MAX(1, cols / an); for (int i = 0; i < nop && i < 120; i++) { col = op_[i][strlen(op_[i]) - 1] == '/' ? 4 : 0; if ((i + 1) % cs && i + 1 < nop) ancho(op_[i], an); else { puts2(op_[i]); newline(); } } col = 0; if (cx) newline(); prompt(); lc = g; redraw_line(); } }
    for (int i = 0; i < nop; i++) free(op_[i]); free(op_); }
int main(const char *a) {
    zsys sy; z_sysinfo(&sy); cols = MIN(cols, ((int)sy.scr_w - 60) / CW_); vis = MIN(vis, ((int)sy.scr_h - 110) / CH_); W = zw_new("Terminal", -1, 0, cols * CW_ + 8, vis * CH_ + 6, WF_DECOR | WF_RESIZE); scr = calloc(COLS * ROWS, 2); attr = calloc(COLS, ROWS);
    ui_pega_llano = 1; alias_lee(); if (z_cfg_get("terminal_logo", 1)) { char *v[] = {"sistema"}; o_sistema(1, v); }
    col = 1; say(_("Ru Flux - terminal. Escribe ayuda para ver las ordenes.\n")); col = 0; prompt(); draw(); zevent e;
    for (;;) {
        if (!evento(&e, -1)) continue;
        if (e.type == EV_REDRAW) { draw(); continue; }
        if (e.type == EV_DOWN && (e.btn & 2)) { static const char *it[] = {"Pegar", "Copiar la línea", "Imprimir", "Copiar"}; int sx, sy; zw_screen(W, e.x, e.y, &sx, &sy); int r = ui_menu(sx, sy, it, tsel_has() ? 4 : 3); if (r == 1) { copia_linea(e.y); continue; } if (r == 2) { print_(); draw(); continue; } if (r == 3) { tsel_copy(); continue; } if (r != 0) continue; e.type = EV_KEY; e.ch = 22; e.key = 0x19; e.mods = M_CTRL; }
        if (e.type == EV_CLOSE) z_exit(0);
        if (e.type == EV_RESIZE) { cambia_tam(&e); if (ps_len < cols) redraw_line(); draw(); }
        if (e.type == EV_WHEEL) { view = MAX(0, MIN(view + (int)e.key * 3, MAX(0, cy - top - vis + 1))); draw(); }
        if (e.type == EV_DOWN && (e.btn & 4)) { if (tsel_has()) tsel_copy(); e.type = EV_KEY; e.ch = 22; e.key = 0x19; e.mods = M_CTRL; }   /* boton central: pega, como en Linux */
        if (e.type == EV_DOWN && !(e.btn & 2)) { cell_at(e.x, e.y, &tsa_y, &tsa_x); tsb_y = tsa_y; tsb_x = tsa_x; tdrag = 1; draw(); continue; }
        if (e.type == EV_MOVE && tdrag) { cell_at(e.x, e.y, &tsb_y, &tsb_x); draw(); continue; }
        if (e.type == EV_UP && tdrag) { tdrag = 0; if (!tsel_has()) tsa_y = -1; draw(); continue; }
        if (e.type != EV_KEY) continue;
        if (e.ch == 3 && tsel_has() && !ll) { tsel_copy(); tsa_y = -1; draw(); continue; }
        if (e.ch == 16) { print_(); draw(); continue; }
        if (e.ch == 3 && !ui_input_hassel(line, lc)) { view = 0; lc = ll; redraw_line(); ed = 0; col = 9; puts2("^C"); col = 0; newline(); line[0] = 0; ll = lc = 0; hi = nh; prompt(); draw(); continue; }   /* Ctrl+C sin nada elegido: se deja la orden a medias */
        if (e.ch == 12) { o_limpiar(0, 0); prompt(); redraw_line(); draw(); continue; }
        if (e.ch == '\t') { completa(); draw(); continue; }
        view = 0;
        if (e.ch == '\n') { lc = ll; redraw_line(); ed = 0; if (cx || cy == ps_y) putc2('\n'); if (ll && !(nh && !strcmp(hist[(nh - 1) % 32], line))) { strcpy(hist[nh % 32], line); nh++; } hi = nh; char c[512]; strcpy(c, line); line[0] = 0; ll = lc = 0; draw(); parado = 0; linea(c, 0); parado = 0; col = 0; if (cx) putc2('\n'); prompt(); }
        else if (e.key == K_UP) { if (hi > 0 && hi > nh - 32) { hi--; strcpy(line, hist[hi % 32]); ll = lc = strlen(line); redraw_line(); } }
        else if (e.key == K_DOWN) { if (hi < nh) { hi++; if (hi == nh) line[0] = 0; else strcpy(line, hist[hi % 32]); ll = lc = strlen(line); redraw_line(); } }
        else if (e.key == K_PGUP) { view = MIN(vis, MAX(0, cy - top - vis + 1)); }
        else if (ui_input_key(line, 500, &lc, &e)) { ll = strlen(line); redraw_line(); }
        draw();
    }
}
