/* Lector PDF: dibuja cada pagina tal como es (letras incrustadas, trazados, imagenes, transparencias y formularios) con el motor de zpdf.c,
   permite seleccionar y buscar texto, guardarlo, e imprime a la resolucion de la impresora.
   Ademas rellena formularios, escribe texto y marcas en cualquier sitio y firma con el dedo en el panel tactil (rust/lector, con rust/pdf):
   lo cambiado se guarda como una actualizacion al final del PDF, que deja el original intacto dentro del archivo. */
#include "z.h"
#include "zpdf.h"
/* ---------- rellenar, escribir y firmar: rust/lector (en los PC de 32 bits y en la Pi, el lector solo ve) ---------- */
typedef struct { int tipo, pagina, banderas, marcada, opciones, max; float u, v, w, h; char nombre[96], valor[400], ayuda[160]; } rl_campo_t;   /* igual que RlCampo */
typedef struct { int pagina, tipo; float u, v, w, h; char texto[400]; } rl_nota_t;   /* igual que RlNota */
typedef struct rl_ed rl_ed;
#if defined(__x86_64__)
rl_ed *rl_abre(const u8 *d, long n); void rl_cierra(rl_ed *h); int rl_estado(rl_ed *h); void rl_guardado(rl_ed *h); int rl_deshaz(rl_ed *h); long rl_pdf(rl_ed *h, u8 **o);
int rl_ncampos(rl_ed *h); int rl_campo(rl_ed *h, int i, rl_campo_t *o); int rl_opcion(rl_ed *h, int i, int k, char *o, int n);
int rl_pon_texto(rl_ed *h, int i, const char *s); int rl_alterna(rl_ed *h, int i); int rl_elige(rl_ed *h, int i, int k);
int rl_nota(rl_ed *h, int pag, float u, float v, float w, float alto, int tipo, const char *t, int firma); int rl_nnotas(rl_ed *h); int rl_nota_info(rl_ed *h, int i, rl_nota_t *o);
int rl_nota_mueve(rl_ed *h, int i, float u, float v, float w); int rl_nota_texto(rl_ed *h, int i, const char *t); int rl_nota_quita(rl_ed *h, int i);
int rl_firmas(void); int rl_firma_pinta(int i, u32 *px, int w, int h, u32 color); int rl_firma_borra(int i); int rl_firma_nueva(void);
#define RL_HAY 1
#else
#define RL_HAY 0
static inline rl_ed *rl_abre(const u8 *d, long n) { (void)d; (void)n; return 0; } static inline void rl_cierra(rl_ed *h) { (void)h; } static inline int rl_estado(rl_ed *h) { (void)h; return 0; }
static inline void rl_guardado(rl_ed *h) { (void)h; } static inline int rl_deshaz(rl_ed *h) { (void)h; return 0; } static inline long rl_pdf(rl_ed *h, u8 **o) { (void)h; (void)o; return 0; }
static inline int rl_ncampos(rl_ed *h) { (void)h; return 0; } static inline int rl_campo(rl_ed *h, int i, rl_campo_t *o) { (void)h; (void)i; (void)o; return 0; } static inline int rl_opcion(rl_ed *h, int i, int k, char *o, int n) { (void)h; (void)i; (void)k; (void)o; (void)n; return 0; }
static inline int rl_pon_texto(rl_ed *h, int i, const char *s) { (void)h; (void)i; (void)s; return 0; } static inline int rl_alterna(rl_ed *h, int i) { (void)h; (void)i; return 0; } static inline int rl_elige(rl_ed *h, int i, int k) { (void)h; (void)i; (void)k; return 0; }
static inline int rl_nota(rl_ed *h, int pag, float u, float v, float w, float alto, int tipo, const char *t, int firma) { (void)h; (void)pag; (void)u; (void)v; (void)w; (void)alto; (void)tipo; (void)t; (void)firma; return -1; }
static inline int rl_nnotas(rl_ed *h) { (void)h; return 0; } static inline int rl_nota_info(rl_ed *h, int i, rl_nota_t *o) { (void)h; (void)i; (void)o; return 0; }
static inline int rl_nota_mueve(rl_ed *h, int i, float u, float v, float w) { (void)h; (void)i; (void)u; (void)v; (void)w; return 0; } static inline int rl_nota_texto(rl_ed *h, int i, const char *t) { (void)h; (void)i; (void)t; return 0; } static inline int rl_nota_quita(rl_ed *h, int i) { (void)h; (void)i; return 0; }
static inline int rl_firmas(void) { return 0; } static inline int rl_firma_pinta(int i, u32 *px, int w, int h, u32 c) { (void)i; (void)px; (void)w; (void)h; (void)c; return 0; } static inline int rl_firma_borra(int i) { (void)i; return 0; } static inline int rl_firma_nueva(void) { return -1; }
#endif
static zwin *W; static char path[300], msg[200]; static zpdf *P; static u8 *F; static int NPG, cur, zoom = 100, scy, scx, fit = 1; static u32 *IMG; static int iw_, ih_; static double esc_;
/* ---------- texto de la pagina ---------- */
typedef struct { u32 u; float x, y, w, s; } chr; static chr *C; static int nc, cc, cpg = -1;
static void cb(void *v, u32 u, double x, double y, double w, double s) { if (nc == cc) C = realloc(C, (cc = cc * 2 + 1024) * sizeof *C); if (u == 0xA0) u = ' '; if (u < 32) return; C[nc++] = (chr){u, (float)x, (float)y, (float)w, (float)s}; }
static void textof(int pg) { if (cpg == pg) return; nc = 0; cpg = pg; zpdf_text(P, pg, cb, 0); }
static int sep(int i) { if (!i) return 0; chr *a = &C[i - 1], *b = &C[i]; double s = MAX(a->s, b->s); if (z_fabs(b->y - a->y) > s * 0.45) return 2; double g = b->x - a->x - a->w; return g < -s * 1.5 ? 2 : g > s * 0.18 ? 1 : 0; }   /* 2: otra linea, 1: hueco */
static void dump(sb_t *b) { char t[6]; for (int p = 0; p < NPG; p++) { textof(p); int l = 0; for (int i = 0; i < nc; i++) { int k = sep(i); if (k == 2) sb_s(b, "\n"); else if (k == 1 && C[i].u != ' ' && C[i - 1].u != ' ') sb_s(b, " "); l = utf8_put(C[i].u, t); sb_add(b, t, l); } sb_s(b, "\n\f\n"); } }
/* ---------- buscar ---------- */
static char q_[80]; static int hp = -1, h0, h1;   /* pagina y letras encontradas */
static u32 low(u32 c) { if (c < 128) return tolower(c); if (c >= 0xC0 && c <= 0xDE) c += 32; static const char *A = "aaaaaaaceeeeiiiidnooooo/ouuuuyy"; if (c >= 0xE0 && c <= 0xFD) return A[c - 0xE0] ? (u32)A[c - 0xE0] : c; return c; }   /* sin mayusculas ni acentos */
static int find_(int from) {   /* desde la letra from de la pagina actual, y despues las demas paginas */
    u32 k[80]; int n = 0, u; const char *s = q_; while ((u = utf8_next(&s)) && n < 79) k[n++] = low(u); if (!n) return 0;
    for (int t = 0; t <= NPG; t++) { int p = (cur + t) % NPG; textof(p); for (int i = t ? 0 : from; i < nc; i++) { int j = i, m = 0; while (m < n && j < nc) { if (j > i && sep(j) && C[j].u != ' ' && k[m] == ' ') { m++; continue; } if (low(C[j].u) != k[m]) break; m++; j++; } if (m == n) { hp = p; h0 = i; h1 = j; return 1; } } }
    return 0; }
/* ---------- interfaz ---------- */
#define TB 36
static const char *BT[] = {"Abrir", "<", ">", "-", "+", "Ajustar", "Imprimir", "Guardar", "Buscar", "Texto", "Marca", "Firmar"};
#define NBT 12
static rl_ed *ED; static int EST;         /* lo que se esta cambiando; EST: rl_estado (1 sin guardar, 2 cifrado, 4 XFA, 8 con campos) */
static rl_campo_t *CF; static int ncf;      /* los sitios de los campos, en el orden del formulario */
static rl_nota_t *NT; static int nnt;       /* lo escrito, marcado y firmado */
static int herr, firma_k;                 /* herramienta: 0 ninguna, 1 texto, 2 marca de si, 3 marca de no, 4 firma (la firma_k) */
static int edi = -1, edn = -1, edpg, ec; static float edu, edv; static char eb[400];   /* casilla abierta: el campo edi, la nota edn o una nota nueva (edn -2) en edpg,edu,edv */
static int seln = -1, arr, arrx, arry, movida; static float aru, arv, arw;   /* nota elegida; arr: se arrastra (1) o se cambia de tamano (2) */
static int bx(int i) { int x = 6; for (int k = 0; k < i; k++) x += g_textw(_(BT[k])) + 18; return x; }
static void render(void) {
    free(IMG); IMG = 0; if (!P || !W) return; double pw, ph; zpdf_size(P, cur, &pw, &ph); int dpi = 96 * zoom / 100; double k = fit ? (W->w - 34) / pw : dpi / 72.0; k = MAX(0.1, MIN(k, 4.2)); while (pw * k * ph * k > 40e6) k *= 0.9; esc_ = k; zoom = fit ? (int)(k * 75 + 0.5) : zoom; iw_ = MAX(1, (int)(pw * k + 0.5)); ih_ = MAX(1, (int)(ph * k + 0.5)); zs_clear(W);
    IMG = malloc((long)iw_ * ih_ * 4); if (!IMG) { strcpy(msg, _("No hay memoria para esta página")); return; } for (long i = 0; i < (long)iw_ * ih_; i++) IMG[i] = 0xFFFFFF; double m[6] = {k, 0, 0, k, 0, 0}; zpdf_draw(P, cur, m, IMG, iw_, ih_, 0, 0, 0); textof(cur); }
static void runs(int ox, int oy) {   /* donde cae cada letra, para seleccionar con el raton */
    static char s[4100]; static short cx[1001]; for (int i = 0; i < nc;) { int j = i, n = 0; double x0 = C[i].x, e = 0; while (j < nc && j - i < 1000 && (j == i || !sep(j))) { n += utf8_put(C[j].u, s + n); cx[j - i] = (short)((C[j].x - x0) * esc_); e = C[j].w; j++; } s[n] = 0; double z = C[i].s * esc_; zs_add(W, ox + (int)(x0 * esc_), oy + (int)(C[i].y * esc_ - z * 0.9), MAX(4, (int)(z * 1.15)), s, cx, j - i, MAX(1, (int)(e * esc_))); i = j; } }
/* ---------- campos y notas sobre la pagina ---------- */
static void org(int *x, int *y) { *x = iw_ + 20 <= W->w ? (W->w - iw_) / 2 : 10 - scx; *y = TB + 10 - scy; }   /* donde se dibuja la pagina */
static void caja(float u, float v, float w, float h, int *r) { int x, y; org(&x, &y); r[0] = x + (int)(u * iw_); r[1] = y + (int)(v * ih_); r[2] = MAX(4, (int)(w * iw_ + 0.5)); r[3] = MAX(4, (int)(h * ih_ + 0.5)); }
static void tinte(const int *r, u32 c) {   /* multiplica por c, dentro de la zona de la pagina: el blanco toma el color y lo escrito sigue igual de oscuro */
    int x0 = MAX(r[0], 0), y0 = MAX(r[1], TB), x1 = MIN(r[0] + r[2], W->w), y1 = MIN(r[1] + r[3], W->h - 22); u32 cr = c >> 16 & 255, cg = c >> 8 & 255, cb = c & 255;
    for (int j = y0; j < y1; j++) for (int i = x0; i < x1; i++) { u32 *p = &W->px[(long)j * W->w + i], v = *p; *p = ((v >> 16 & 255) * cr / 255) << 16 | ((v >> 8 & 255) * cg / 255) << 8 | (v & 255) * cb / 255; } }
static void caja_nota(int i, int *r) { rl_nota_t *n = &NT[i]; if (arr && i == seln) caja(aru, arv, arw, n->h * arw / MAX(n->w, 1e-4f), r); else caja(n->u, n->v, n->w, n->h, r); }
static int firmado(const rl_campo_t *c) {   /* un campo de firma con una firma encima */
    for (int i = 0; i < nnt; i++) if (NT[i].tipo == 3 && NT[i].pagina == c->pagina && NT[i].u < c->u + c->w && NT[i].u + NT[i].w > c->u && NT[i].v < c->v + c->h && NT[i].v + NT[i].h > c->v) return 1; return 0; }
static void capa(void) {   /* los campos en azul claro (como en el Mac) y la nota elegida con su asa */
    int r[4]; for (int i = 0; i < ncf; i++) { rl_campo_t *c = &CF[i]; if (c->pagina != cur || c->tipo < 0 || c->tipo == 6 || i == edi || (c->tipo == 5 && firmado(c))) continue; caja(c->u, c->v, c->w, c->h, r); tinte(r, c->banderas & 1 ? 0xE5E7EB : 0xC4DAFB); if (c->banderas & 2 && !c->valor[0] && !c->marcada) g_frame(W, r[0], r[1], r[2], r[3], 0xF59E0B); }
    if (seln >= 0 && seln < nnt && NT[seln].pagina == cur) { caja_nota(seln, r); g_frame(W, r[0] - 2, r[1] - 2, r[2] + 4, r[3] + 4, UI_ACC); if (NT[seln].tipo == 3) g_rect(W, r[0] + r[2] - 2, r[1] + r[3] - 2, 8, 8, UI_ACC); } }
static void casilla(void) {   /* donde se escribe: encima del campo o de la nota */
    int r[4]; if (edi >= 0) { rl_campo_t *c = &CF[edi]; caja(c->u, c->v, c->w, c->h, r); ui_input(W, r[0], r[1], MAX(r[2], 90), MAX(22, MIN(r[3], 28)), eb, ec, 1); if (c->ayuda[0]) { int w = g_textw(c->ayuda) + 12; g_rect(W, r[0], r[1] - 22, w, 20, 0xFFF7D6); g_frame(W, r[0], r[1] - 22, w, 20, UI_LINE); g_text(W, r[0] + 6, r[1] - 20, c->ayuda, UI_TEXT); } }
    else if (edn != -1) { if (edn >= 0) caja(NT[edn].u, NT[edn].v, 0, 0, r); else if (edpg == cur) caja(edu, edv, 0, 0, r); else return; ui_input(W, r[0], r[1], MAX(220, g_textw(eb) + 30), 24, eb, ec, 1); } }
static void cargar(void) {   /* los campos y las notas, de nuevo */
    free(CF); free(NT); CF = 0; NT = 0; ncf = nnt = 0; if (!ED) return; EST = rl_estado(ED); if (EST & 2) return;
    int n = rl_ncampos(ED); CF = calloc(n + 1, sizeof *CF); if (!CF) return; for (int i = 0; i < n; i++) if (!rl_campo(ED, i, &CF[i])) CF[i].tipo = -1; ncf = n;
    n = rl_nnotas(ED); NT = calloc(n + 1, sizeof *NT); if (!NT) return; for (int i = 0; i < n; i++) rl_nota_info(ED, i, &NT[i]); nnt = n; }
static void draw(void) {
    g_clear(W, 0x525659); g_rect(W, 0, 0, W->w, TB, UI_PANEL); for (int i = 0; i < NBT; i++) ui_button(W, bx(i), 5, g_textw(_(BT[i])) + 14, 26, BT[i], (i == 5 && fit) || (i == 9 && herr == 1) || (i == 10 && (herr == 2 || herr == 3)) || (i == 11 && herr == 4) ? 2 : 0);
    char t[120]; snprintf(t, 120, "%s %d / %d   %d %%", _("Página"), NPG ? cur + 1 : 0, NPG, zoom); g_text(W, bx(NBT) + 4, 10, t, UI_TEXT);
    if (IMG) { int vh = W->h - TB - 22, x, y; org(&x, &y); zw_clip(W, 0, TB, W->w, vh); g_rect(W, x + 4, y + 4, iw_, ih_, 0x2A2C2E); g_image(W, x, y, iw_, ih_, IMG); if (ED) capa();
        if (hp == cur) for (int i = h0; i < h1 && i < nc; i++) { int X = x + (int)(C[i].x * esc_), Y = y + (int)((C[i].y - C[i].s * 0.9) * esc_), w = MAX(2, (int)(C[i].w * esc_)), h = MAX(4, (int)(C[i].s * 1.15 * esc_)); g_rect(W, X, Y + h, w, 2, 0xF59E0B); g_rect(W, X, Y - 1, w, 2, 0xF59E0B); }
        zs_area(W, 0, TB, W->w, vh, scy); runs(x, y); zs_stop(W); zs_show(W); if (ED) { zw_clip(W, 0, TB, W->w, vh); casilla(); } if (ih_ + 20 > vh) { int bh = MAX(24, vh * vh / (ih_ + 20)), by = (vh - bh) * scy / MAX(1, ih_ + 20 - vh); g_rect(W, W->w - 8, TB, 8, vh, 0x3F4246); g_round(W, W->w - 7, TB + by, 6, bh, 3, 0xA1A5AB); } zw_noclip(W); }
    else g_text(W, 20, TB + 20, NPG ? _("Esta página no tiene contenido legible.") : _("Abre un archivo PDF con el botón Abrir."), 0xFFFFFF);
    g_rect(W, 0, W->h - 22, W->w, 22, UI_PANEL); g_text(W, 8, W->h - 19, msg, UI_TEXT); zw_present(W); }
static int maxy(void) { return MAX(0, ih_ + 20 - (W->h - TB - 22)); } static int maxx(void) { return MAX(0, iw_ + 20 - W->w); }
static void clampv(void) { scy = MAX(0, MIN(scy, maxy())); scx = MAX(0, MIN(scx, maxx())); }
static const char *base(void) { const char *b = strrchr(path, '/'); return b ? b + 1 : path; }
static void save_text(void) { char p[320]; strcpy(p, path); char *dot = strrchr(p, '.'); if (dot) *dot = 0; strcat(p, ".txt"); sb_t b = {0}; sb_s(&b, ""); dump(&b); textof(cur); int e = z_writefile(p, b.p, b.n); free(b.p); snprintf(msg, 200, "%s %s", e ? z_errstr(e) : _("Texto guardado en"), e ? "" : z_ruta(p)); }
static int preg;   /* preguntar la contrasena aunque no haya ventana */
static int open_(const char *p) {
    long n; u8 *d = z_readfile(p, &n); if (!d) { snprintf(msg, 200, "%s %s", _("No se puede abrir"), p); return -1; } int e; zpdf *q = zpdf_open(d, n, "", &e); char pw[64] = "";
    while (!q && e == ZPDF_CLAVE && (W || preg)) { pw[0] = 0; if (!ui_prompt("Documento protegido", "Contraseña del PDF:", pw, 60) || !pw[0]) break; q = zpdf_open(d, n, pw, &e); }
    if (!q) { free(d); strcpy(msg, e == ZPDF_CLAVE ? _("El documento está protegido con contraseña") : e == ZPDF_NO ? _("No es un archivo PDF") : _("El PDF está dañado y no se puede leer")); char m[400]; snprintf(m, 400, "[prueba] pdf no abierto %s: %d", p, e); z_log(m); return -1; }
    if (P) { zpdf_close(P); free(F); } P = q; F = d; NPG = zpdf_npages(P); strncpy0(path, p, 300); cur = scy = scx = 0; cpg = hp = -1;
    if (ED) rl_cierra(ED); ED = W ? rl_abre(d, n) : 0; herr = arr = 0; seln = edi = edn = -1; cargar(); render(); if (W) zw_title(W->id, base()); snprintf(msg, 200, "%d %s, %ld KB", NPG, NPG == 1 ? _("página") : _("páginas"), n / 1024);
    if (ED && EST & 8) { int l = strlen(msg); snprintf(msg + l, 200 - l, ". %s", _("Tiene campos para rellenar: pulsa en ellos")); }
    char m[400]; snprintf(m, 400, "[prueba] pdf abierto %s: %d paginas", p, NPG); z_log(m); if (ED) { snprintf(m, 400, "[prueba] pdf editable: %d campos, estado %d", ncf, EST); z_log(m); } return 0; }
/* sin ventana: pdf --texto ENTRADA|SALIDA guarda el texto de todas las paginas (lo usa LUMEN para leer PDF) */
static int text_only(const char *a) { char in[300]; const char *bar = strchr(a, '|'); if (!bar || bar - a >= 300) return 2; memcpy(in, a, bar - a); in[bar - a] = 0; if (open_(in)) return 1; sb_t b = {0}; sb_s(&b, ""); dump(&b); int e = z_writefile(bar + 1, b.p, b.n); free(b.p); return e ? 1 : 0; }
static void go(int p, int end) { if (p < 0 || p >= NPG) return; cur = p; render(); scy = end ? maxy() : 0; }
static void scroll(int d) { int o = scy; scy += d; clampv(); if (scy == o && d) { if (d > 0 && cur + 1 < NPG) go(cur + 1, 0); else if (d < 0 && cur > 0) go(cur - 1, 1); } }   /* al llegar al final, la pagina siguiente */
static void show_hit(void) { if (hp != cur) { cur = hp; render(); } textof(cur); scy = (int)(C[h0].y * esc_) - (W->h - TB) / 2; scx = iw_ > W->w ? (int)(C[h0].x * esc_) - W->w / 2 : 0; clampv(); }
static void search(int next) { if (!NPG) return; if (!next && (!ui_prompt("Buscar", "Texto que se busca en el documento:", q_, 78) || !q_[0])) return; if (!q_[0]) return; int f = next && hp == cur ? h0 + 1 : 0; if (find_(f)) { show_hit(); snprintf(msg, 200, _("«%s» en la página %d. F3: siguiente"), q_, hp + 1); } else { hp = -1; textof(cur); snprintf(msg, 200, _("No se ha encontrado «%s»"), q_); } char m[200]; snprintf(m, 200, "[prueba] pdf buscar %s: %d", q_, hp + 1); z_log(m); }
/* ---------- rellenar, escribir y firmar ---------- */
static void rehaz(void) {   /* despues de cada cambio se vuelve a leer el PDF con todo puesto, y se ve tal como quedara */
    u8 *d = 0; long n = rl_pdf(ED, &d); int e; zpdf *q = n > 0 ? zpdf_open(d, n, "", &e) : 0;
    if (!q) { free(d); strcpy(msg, _("No se ha podido poner el cambio en el PDF")); cargar(); return; }
    zpdf_close(P); free(F); P = q; F = d; cpg = hp = -1; render(); cargar(); if (seln >= nnt) seln = -1; }
static int cuenta(const char *s) { int n = 0; while (utf8_next(&s)) n++; return n; }
static void cierra_casilla(int vale) {   /* Intro (vale) o Esc */
    int c = 0; char m[200];
    if (vale && edi >= 0 && strcmp(eb, CF[edi].valor)) { c = rl_pon_texto(ED, edi, eb); snprintf(m, 200, "[prueba] pdf campo escrito: %s", CF[edi].nombre); z_log(m); }
    else if (vale && edn >= 0 && strcmp(eb, NT[edn].texto)) { c = rl_nota_texto(ED, edn, eb); seln = -1; }
    else if (vale && edn == -2 && eb[0]) { int k = rl_nota(ED, edpg, edu, edv, 0, 0, 0, eb, 0); if (k >= 0) { seln = k; c = 1; z_log("[prueba] pdf texto puesto"); } }
    edi = edn = -1; if (c) rehaz(); }
static void abre_campo(int i) {
    rl_campo_t *c = &CF[i]; if (c->banderas & 1) { strcpy(msg, _("Este campo es solo de lectura")); return; }
    if (c->pagina != cur) go(c->pagina, 0); int r[4]; caja(c->u, c->v, c->w, c->h, r); if (r[1] < TB + 30 || r[1] + r[3] > W->h - 40) { scy += r[1] - (W->h + TB) / 2; clampv(); }
    edi = i; seln = -1; strncpy0(eb, c->valor, sizeof eb); ec = strlen(eb); }
static void sigue(int d) {   /* Tab: el campo de texto siguiente (Mayusculas+Tab: el anterior) */
    if (!ncf) return; int i = edi >= 0 ? edi : d > 0 ? -1 : ncf; cierra_casilla(1);
    for (int k = 1; k <= ncf; k++) { int j = ((i + d * k) % ncf + ncf) % ncf; if (CF[j].tipo == 0 && !(CF[j].banderas & 1)) { abre_campo(j); return; } } }
static void menu_campo(int i, int sx, int sy) {   /* listas y desplegables: las opciones en un menu, de 25 en 25 */
    int n = CF[i].opciones, ed = CF[i].banderas & 16; char nom[96]; strcpy(nom, CF[i].nombre); static char op[25][100]; const char *it[27];
    for (int o = 0;;) { int m = 0; for (; m < 25 && o + m < n; m++) { if (!rl_opcion(ED, i, o + m, op[m], 100)) op[m][0] = 0; it[m] = op[m]; } int k = m, mas = o + m < n; if (mas) it[m++] = "Más..."; if (ed) it[m++] = "Escribir otro...";
        int r = ui_menu(sx, sy, it, m); if (r < 0) return;
        if (r < k) { if (rl_elige(ED, i, o + r)) { char t[160]; snprintf(t, 160, "[prueba] pdf opcion elegida: %s", nom); z_log(t); rehaz(); } return; }
        if (mas && r == k) { o += 25; continue; } abre_campo(i); return; } }
#define FT 26   /* alto del titulo de la lista de firmas */
static int fila_firma(int y, int n) { y -= FT; if (y < 2) return -1; int f = (y - 2) / 72; return f < n ? f : y - 2 - n * 72 < 34 ? n : -1; }
static int elige_firma(int sx, int sy) {   /* las firmas guardadas, con su dibujo; la x borra una. -1: ninguna */
    for (;;) { int n = MIN(rl_firmas(), 6); if (!n) return rl_firma_nueva();
        int w = 320, h = FT + n * 72 + 38, tw = w - 56, th = 62; zsys s; z_sysinfo(&s); sx = MIN(sx, (int)s.scr_w - w - 2); sy = MIN(sy, (int)s.scr_h - h - 2);
        u32 *im = malloc((long)tw * th * 4 * n); if (!im) return -1; for (long i = 0; i < (long)tw * th * n; i++) im[i] = 0xFFFFFF; for (int i = 0; i < n; i++) rl_firma_pinta(i, im + (long)i * tw * th, tw, th, 0x0D1A59);
        zwin *m = zw_new("menu", sx, sy, w, h, WF_POPUP); if (!m) { free(im); return -1; } int hv = -1, r = -3; zevent e;
        while (r == -3) { g_clear(m, UI_WHITE); g_frame(m, 0, 0, w, h, UI_LINE); g_text(m, 12, 7, _("Firmas guardadas"), UI_MUTED); g_rect(m, 8, FT - 1, w - 16, 1, UI_LINE);
            for (int i = 0; i <= n; i++) { int y = FT + 2 + i * 72; if (i == hv) g_rect(m, 2, y, w - 4, i < n ? 72 : 34, UI_ACC2); if (i < n) { g_image(m, 10, y + 5, tw, th, im + (long)i * tw * th); g_frame(m, 10, y + 5, tw, th, UI_LINE); g_text(m, w - 30, y + 28, "×", UI_TEXT); } else g_text(m, 14, y + 9, _("Nueva firma..."), UI_TEXT); }
            zw_present(m); if (!z_event(&e, -1) || e.win != (u32)m->id) continue;
            if (e.type == EV_MOVE) hv = fila_firma(e.y, n); else if (e.type == EV_DOWN) { int f = fila_firma(e.y, n); r = f < 0 ? -1 : f == n ? -2 : e.x > w - 42 ? -10 - f : f; } else if (e.type == EV_BLUR || (e.type == EV_KEY && e.ch == 27)) r = -1; }
        zw_close(m); free(im);
        if (r == -2) return rl_firma_nueva();
        if (r <= -10) { if (ui_confirm("Firmas", "¿Borrar esta firma guardada?")) rl_firma_borra(-10 - r); continue; }
        return r; } }
static void firma_en_campo(int i, int sx, int sy) { rl_campo_t c = CF[i]; int k = elige_firma(sx, sy); if (k < 0) return; int s = rl_nota(ED, c.pagina, c.u, c.v, c.w, c.h, 3, 0, k); if (s >= 0) { seln = s; z_log("[prueba] pdf firmado en el campo"); rehaz(); } }
static int escribe_pdf(const char *p) { u8 *d = 0; long n = rl_pdf(ED, &d); if (n <= 0) return -1; int e = z_writefile(p, d, n); free(d); z_sync();
    if (!e) { rl_guardado(ED); EST &= ~1; char m[400]; snprintf(m, 400, "[prueba] pdf guardado %s: %ld bytes", p, n); z_log(m); } return e; }
static void guardar(int como) {
    char p[300]; strncpy0(p, path, 300); if (como && !z_pick_save("Guardar PDF como", "pdf", p, 296)) return;
    int e = escribe_pdf(p); if (e && !como) { char d[200]; z_docdir(d); snprintf(p, 300, "%s/%s", d, base()); e = escribe_pdf(p); }   /* donde no se puede escribir (los ejemplos del sistema): a Documentos */
    if (e) { snprintf(msg, 200, "%s: %s", _("No se ha podido guardar"), z_errstr(e)); return; } strncpy0(path, p, 300); zw_title(W->id, base()); snprintf(msg, 200, "%s %s", _("Guardado en"), z_ruta(p)); }
static int puede_dejar(void) { return !ED || !(rl_estado(ED) & 1) || ui_confirm("Lector PDF", "Hay cambios sin guardar. ¿Dejarlos sin guardar?"); }
static void boton_guardar(void) { static const char *it[] = {"Guardar", "Guardar como...", "Guardar el texto"}; int sx, sy; zw_screen(W, bx(7), TB, &sx, &sy);
    int r = ED && !(EST & 2) ? ui_menu(sx, sy, it, 3) : 2; if (r == 0) guardar(0); else if (r == 1) guardar(1); else if (r == 2) save_text(); }
static void herramienta(int b) {   /* Texto, Marca y Firmar */
    if (!NPG) { strcpy(msg, _("Abre un archivo PDF con el botón Abrir.")); return; } if (!RL_HAY) { strcpy(msg, _("Escribir y firmar PDF está en el sistema de 64 bits")); return; }
    if (!ED) { strcpy(msg, _("Este PDF no se puede cambiar")); return; } if (EST & 2) { strcpy(msg, _("Este PDF está cifrado: de momento solo se puede ver")); return; }
    cierra_casilla(1); seln = -1; int sx, sy; zw_screen(W, bx(b), TB, &sx, &sy);
    if (b == 9) { herr = herr == 1 ? 0 : 1; strcpy(msg, herr ? _("Pulsa en la página donde quieras escribir. Esc: terminar") : ""); }
    else if (b == 10) { static const char *it[] = {"✓  Marca de sí", "✗  Marca de no"}; int r = ui_menu(sx, sy, it, 2); if (r >= 0) { herr = 2 + r; strcpy(msg, _("Pulsa en cada sitio donde quieras la marca. Esc: terminar")); } }
    else { int k = elige_firma(sx, sy); if (k >= 0) { herr = 4; firma_k = k; strcpy(msg, _("Pulsa donde quieras poner la firma")); } } }
static int en_pagina(zevent *e) { return IMG && e->y >= TB && e->y < W->h - 22; }
static int nota_en(int mx, int my, int *esq) { int r[4]; for (int i = nnt - 1; i >= 0; i--) { if (NT[i].pagina != cur) continue; caja(NT[i].u, NT[i].v, NT[i].w, NT[i].h, r); if (ui_in(mx, my, r[0] - 3, r[1] - 3, r[2] + 9, r[3] + 9)) { *esq = NT[i].tipo == 3 && mx >= r[0] + r[2] - 6 && my >= r[1] + r[3] - 6; return i; } } return -1; }
static int campo_en(int mx, int my) { int r[4]; for (int i = ncf - 1; i >= 0; i--) { rl_campo_t *c = &CF[i]; if (c->pagina != cur || c->tipo < 0 || c->tipo == 6) continue; caja(c->u, c->v, c->w, c->h, r); if (ui_in(mx, my, r[0], r[1], r[2], r[3])) return i; } return -1; }
static int edita(zevent *e) {   /* lo que toca a campos, notas y herramientas; 0 si no es para esto */
    if (!ED || EST & 2) return 0; int abierta = edi >= 0 || edn != -1;
    if (abierta && e->type == EV_KEY) {
        if (e->ch == '\n') cierra_casilla(1); else if (e->ch == 27) cierra_casilla(0); else if (e->ch == '\t' && edi >= 0) sigue(e->mods & M_SHIFT ? -1 : 1);
        else { char a[sizeof eb]; int ac = ec; memcpy(a, eb, sizeof a); ui_input_key(eb, sizeof eb, &ec, e); if (edi >= 0 && CF[edi].max > 0 && cuenta(eb) > CF[edi].max) { memcpy(eb, a, sizeof a); ec = ac; } }
        return 1; }
    if (abierta && e->type == EV_DOWN) { int r[4];
        if (edi >= 0) { rl_campo_t *c = &CF[edi]; caja(c->u, c->v, c->w, c->h, r); r[2] = MAX(r[2], 90); r[3] = MAX(22, MIN(r[3], 28)); } else { if (edn >= 0) caja(NT[edn].u, NT[edn].v, 0, 0, r); else caja(edu, edv, 0, 0, r); r[2] = MAX(220, g_textw(eb) + 30); r[3] = 24; }
        if (ui_in(e->x, e->y, r[0], r[1], r[2], r[3])) { if (e->btn & 2) ui_input_menu(W, eb, sizeof eb, &ec, e); else ui_input_click(W, e, eb, &ec); return 1; }
        cierra_casilla(1); if (!en_pagina(e)) return 0; }
    else if (abierta && (e->type == EV_MOVE || e->type == EV_UP)) return 1;
    if (arr) { rl_nota_t *n = &NT[seln]; int dx = e->x - arrx, dy = e->y - arry;
        if (e->type == EV_MOVE) { if (arr == 1) { aru = n->u + (float)dx / iw_; arv = n->v + (float)dy / ih_; } else arw = MAX(0.03f, n->w + (float)dx / iw_); movida |= dx * dx + dy * dy > 9; return 1; }
        if (e->type == EV_UP) { int a = arr; arr = 0; if (movida && rl_nota_mueve(ED, seln, aru, arv, a == 2 ? arw : 0)) rehaz(); return 1; } }
    if (e->type == EV_KEY) {
        if (e->ch == 26) { if (rl_deshaz(ED)) { seln = -1; rehaz(); strcpy(msg, _("Deshecho")); } return 1; }   /* Ctrl+Z */
        if (e->ch == 27 && (herr || seln >= 0)) { herr = 0; seln = -1; msg[0] = 0; return 1; }
        if ((e->key == K_DEL || e->ch == 8) && seln >= 0) { if (rl_nota_quita(ED, seln)) { seln = -1; z_log("[prueba] pdf nota quitada"); rehaz(); strcpy(msg, _("Quitada. Ctrl+Z la vuelve a poner")); } return 1; }
        if (e->ch == '\t' && ncf) { sigue(e->mods & M_SHIFT ? -1 : 1); return 1; }
        return 0; }
    if (e->type != EV_DOWN || !en_pagina(e)) return 0;
    int x, y, sx, sy; org(&x, &y); float u = (float)(e->x - x) / iw_, v = (float)(e->y - y) / ih_; zw_screen(W, e->x, e->y, &sx, &sy);
    if (herr == 1) { edn = -2; edpg = cur; edu = u; edv = v - 11.0f / ih_; eb[0] = 0; ec = 0; seln = -1; return 1; }
    if (herr == 2 || herr == 3) { int k = rl_nota(ED, cur, u, v, 0, 0, herr == 2 ? 1 : 2, 0, 0); if (k >= 0) { seln = k; z_log("[prueba] pdf marca puesta"); rehaz(); } return 1; }
    if (herr == 4) { int k = rl_nota(ED, cur, u, v, 0.28f, 0, 3, 0, firma_k); herr = 0; if (k >= 0) { seln = k; z_log("[prueba] pdf firma puesta"); rehaz(); strcpy(msg, _("Arrastra la firma para moverla, o su esquina para cambiar el tamaño")); } return 1; }
    int esq, n = nota_en(e->x, e->y, &esq);
    if (n >= 0) { seln = n; int ed = NT[n].tipo == 0;
        if (e->btn & 2) { const char *it[2]; int m = 0; if (ed) it[m++] = "Cambiar el texto"; it[m++] = "Quitar"; int r = ui_menu(sx, sy, it, m);
            if (r == 0 && ed) { edn = n; strncpy0(eb, NT[n].texto, sizeof eb); ec = strlen(eb); } else if (r >= 0 && r == m - 1 && rl_nota_quita(ED, n)) { seln = -1; z_log("[prueba] pdf nota quitada"); rehaz(); strcpy(msg, _("Quitada. Ctrl+Z la vuelve a poner")); } return 1; }
        if (ed && ui_clicks(e) >= 2) { edn = n; strncpy0(eb, NT[n].texto, sizeof eb); ec = strlen(eb); return 1; }
        static const char *AV[] = {"Doble clic: cambiar el texto. Arrastrar: moverlo. Supr: quitarlo", "Arrastrar: moverla. Supr: quitarla", "Arrastrar: moverla. Supr: quitarla",
            "Arrastrar: moverla; desde la esquina, cambiar el tamaño. Supr: quitarla", "Supr: quitarla"}; strcpy(msg, _(AV[MIN(MAX(NT[n].tipo, 0), 4)]));
        if (NT[n].tipo == 4) return 1;
        arr = esq ? 2 : 1; movida = 0; arrx = e->x; arry = e->y; aru = NT[n].u; arv = NT[n].v; arw = NT[n].w; return 1; }
    seln = -1; int i = campo_en(e->x, e->y); if (i < 0) return 0;
    rl_campo_t *c = &CF[i]; int r[4]; caja(c->u, c->v, c->w, c->h, r); zw_screen(W, r[0], r[1] + r[3], &sx, &sy);
    if (c->banderas & 1) { strcpy(msg, _("Este campo es solo de lectura")); return 1; }
    if (c->tipo == 0) abre_campo(i);
    else if (c->tipo == 1 || c->tipo == 2) { char t[160]; snprintf(t, 160, "[prueba] pdf casilla cambiada: %s", c->nombre); if (rl_alterna(ED, i)) { z_log(t); rehaz(); } }
    else if (c->tipo == 3 || c->tipo == 4) menu_campo(i, sx, sy);
    else if (c->tipo == 5) firma_en_campo(i, sx, sy);
    return 1; }
/* lo que manda imprimir Firefox: un PDF de paso, directo al dialogo de imprimir */
static int de_firefox(const char *p) { preg = 1; if (!open_(p) && NPG) zp_print_pdf(base(), P, 1); else ui_confirm("Imprimir", msg); z_unlink(p); char m[300]; snprintf(m, 300, "[prueba] firefox imprimir terminado: %s", p); z_log(m); return 0; }
int main(const char *a) { int wp; if (!strncmp(a, "--firefox ", 10)) return de_firefox(a + 10); if (!strncmp(a, "--texto ", 8)) return text_only(a + 8); a = z_print_arg(a, &wp);
    zsys sy; z_sysinfo(&sy); W = zw_new("Lector PDF", -1, 0, MIN(860, (int)sy.scr_w - 40), MIN(720, (int)sy.scr_h - 80), WF_DECOR | WF_RESIZE); if (a[0]) open_(a); draw(); if (wp && NPG) { zp_print_pdf(base(), P, 1); draw(); } zevent e;
    for (;;) { if (!z_event(&e, -1)) continue; if (e.type == EV_REDRAW) { draw(); continue; } if (e.win != (u32)W->id) continue; if (e.type == EV_CLOSE) { if (puede_dejar()) return 0; draw(); continue; } if (e.type == EV_RESIZE) { zw_resized(W, e.x, e.y); render(); clampv(); draw(); continue; }
        if (edita(&e)) { draw(); continue; }
        if (IMG && zs_event(W, &e)) { draw(); continue; }
        int b = -1, vh = W->h - TB - 60; if (e.type == EV_DOWN && e.y < TB) { for (int i = NBT - 1; i >= 0; i--) if (e.x >= bx(i)) { if (e.x < bx(i) + g_textw(_(BT[i])) + 14) b = i; break; } }
        if (e.type == EV_KEY) { if (e.key == K_PGDN || e.ch == ' ') { if (scy < maxy()) scroll(vh); else b = 2; } else if (e.key == K_PGUP) { if (scy > 0) scroll(-vh); else if (cur > 0) go(cur - 1, 1); } else if (e.key == K_RIGHT) { if (maxx()) { scx += 60; clampv(); } else b = 2; } else if (e.key == K_LEFT) { if (maxx()) { scx -= 60; clampv(); } else b = 1; } else if (e.key == K_DOWN) scroll(50); else if (e.key == K_UP) scroll(-50); else if (e.key == K_HOME) go(0, 0); else if (e.key == K_END) go(NPG - 1, 0); else if (e.key == K_F1 + 2) search(1); else if (e.ch == 6) b = 8; else if (e.ch == 16) b = 6; else if (e.ch == 15) b = 0; else if (e.ch == '+') b = 4; else if (e.ch == '-') b = 3; else continue; }
        else if (e.type == EV_WHEEL && e.mods & M_CTRL) b = (int)e.key > 0 ? 4 : 3; else if (e.type == EV_WHEEL) scroll(-(int)e.key * 60); else if (e.type != EV_DOWN) continue;
        if (b == 0) { char p[300]; strncpy0(p, path, 300); if (puede_dejar() && z_pick_file("Abrir PDF", "pdf", p, 300)) open_(p); }
        else if (b == 1) go(cur - 1, 0); else if (b == 2) go(cur + 1, 0);
        else if (b == 3 || b == 4) { fit = 0; zoom = b == 3 ? MAX(20, zoom * 4 / 5) : MIN(400, zoom * 5 / 4); render(); clampv(); } else if (b == 5) { fit = 1; render(); clampv(); }
        else if (b == 6 && NPG) zp_print_pdf(base(), P, cur + 1); else if (b == 7 && NPG) boton_guardar(); else if (b == 8) search(0); else if (b >= 9) herramienta(b);
        draw(); }
}
