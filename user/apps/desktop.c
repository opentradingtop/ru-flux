/* Escritorio: fondo, iconos, panel, menu, idioma, reloj, brillo y volumen */
#include "z.h"
#include "version.h"
#define NAPP z_napps
#define S_ ((int)TH.text_sc)
#define PH (36 + (S_ - 1) * 16)
#define MI (si.scr_h < 600 ? 24 : 28 * S_)   /* filas del menu Inicio (mas bajas en la pantalla de 480x320) */
/* pantalla estrecha (la de 3,5" de la Raspberry Pi, 480x320): iconos pequenos y en filas, como en un movil */
#define NARROW (si.scr_w < 640)
/* micro: el dibujo a la izquierda y el nombre al lado, en una lista apretada */
#define MICRO (!NARROW && TH.icon_sc == 0)
#define IS (NARROW ? 24 : MICRO ? 16 * S_ : TH.icon_sc == 2 ? 32 : 22)
#define IW (NARROW ? 78 : MICRO ? 132 * S_ + 4 : 108 + (S_ - 1) * 92)
#define IH (NARROW ? 52 : MICRO ? 20 * S_ + 2 : IS + (TH.icon_sc == 2 ? 36 : 28) + (S_ - 1) * 16)
#define LY (TH.icon_sc == 2 || NARROW ? 10 : 7)   /* del dibujo al nombre */
#define TRAY (76 * S_)
#define FLAGW 40
static zwin *bg, *bar, *menu, *qs, *cal; static zsys si; static zwininfo wl[64], todas[64]; static int nw, ntodas, esc_n = -1, menu_hover = -1, icon_sel = -1, last_icon = -1, bright = 100, vol = 85, qs_drag, tb_x[64], tb_w, vis[100 + Z_WAPPS], nvis; static u64 menu_closed, qs_closed, cal_closed, last_click; static char clk[48];
static u32 *wall; static int wall_w, wall_h; static char wall_p[160]; static int h24 = 1, secs, dfmt = 1;
static int sess(void) { return z_sess(0, 0, 0); }
static int guest(void) { int m = z_sess(16, 0, 0); if (m < 0) m = sess() & 7; return m >= 2; }   /* invitado o ninos */
/* programas que el invitado no puede abrir (el nucleo tambien lo impide) */
static int admin_only(const char *b) { static const char *L[] = {"config", "instalar", "discos", "rescate", "restaurar", "forense", "nube", "clonar", "polen", "renueva", "libre", "librea", "llavero"}; for (int i = 0; i < 13; i++) if (!strcmp(b, L[i])) return 1; return 0; }
static int bar_y(void) { return TH.panel_top ? 0 : si.scr_h - PH; }
static void T_(zwin *w, int x, int y, const char *s, u32 c) { if (S_ > 1) g_text2(w, x, y, s, c, S_); else g_text(w, x, y, s, c); }
static int has_bin(const char *b) { char p[64]; zdirent d; snprintf(p, 64, "/rd/bin/%s", b); return !z_stat(p, &d); }   /* en la Pi faltan algunos */
/* las apps web instaladas (user/lib/zwapp.c) van detras de los programas de la casa: en vis, del NAPP en adelante */
static zwapp WAP[Z_WAPPS]; static zapp WZ[Z_WAPPS]; static int nwap; static const zapp *AP(int i) { return i < NAPP ? &z_apps[i] : &WZ[i - NAPP]; }
static void visible(void) { nvis = 0; int g = guest(), nn = z_ninos(), ff = z_firefox(), lo = z_libre(); for (int i = 0; i < NAPP && nvis < 100; i++) if (!z_hidden(z_apps[i].bin) && !(g && admin_only(z_apps[i].bin) && !nn) && (!nn || z_sess(13, z_apps[i].bin, 0) == 1) && has_bin(z_apps[i].bin) && (ff || (strcmp(z_apps[i].bin, "polen") && strcmp(z_apps[i].bin, "renueva"))) && (lo || strcmp(z_apps[i].bin, "librea")) && (!nn || strncmp(z_apps[i].bin, "libre", 5))) vis[nvis++] = i;
    z_wapp_olvida(); nwap = has_bin("corola") ? z_wapps(WAP, Z_WAPPS) : 0; for (int i = 0; i < nwap && nvis < 100 + Z_WAPPS; i++) { WZ[i] = (zapp){WAP[i].nombre, WAP[i].bin, WAP[i].col, WAP[i].sim, WAP[i].fam}; if (!nn || z_sess(13, WAP[i].bin, 0) == 1) vis[nvis++] = NAPP + i; } }
static void load_wall(void) { char p[160]; z_cfg_gets("fondo", p, 160); if (!strcmp(p, wall_p) && (wall || !p[0])) return; strcpy(wall_p, p); free(wall); wall = 0; if (p[0] && z_img_load(p, &wall, &wall_w, &wall_h)) wall = 0; }
static int hora_red; static void load_clock(void) { z_reloj(); hora_red = z_cfg_get("horared", 0); h24 = z_cfg_get("reloj24", 1); secs = z_cfg_get("segundos", 0); dfmt = z_cfg_get("fecha", 1); }
static int cfg_ya;   /* ya se han leido los ajustes de la memoria (y con ellos, el idioma) */
static int cfg_load(void) { zdirent st; if (z_stat("/sys", &st)) return 0; cfg_ya = 1; ztheme t; z_theme_get(&t); if (!z_theme_load(&t)) { t.lang = z_cfg_get("idioma", 0); z_theme_set(&t); } else { t.lang = z_cfg_get("idioma", 0); if (t.lang != TH.lang) z_theme_set(&t); } bright = z_cfg_get("brillo", z_bright_get() & 255); z_bright_set(bright); vol = z_cfg_get("volumen", z_audio_vol(-1)); z_audio_vol(vol); z_setlayout(z_cfg_get("teclado", 1)); z_cores(1, MAX(0, z_cfg_get("nucleos", 0)), 0); return 1; }
static void launch(const char *b, const char *arg) { if (!strncmp(b, "app:", 4)) { arg = b; b = "corola"; } char p[64]; snprintf(p, 64, "/rd/bin/%s", b); int r = z_spawn(p, arg ? arg : ""); if (r < 0) { char m[120]; snprintf(m, 120, "%s %s: %s", _("No se pudo abrir"), b, z_errstr(r)); ui_confirm("Error", m); } }
#if defined(__x86_64__)   /* Ru Flux: la imagen la dibuja rust/marca, a la medida de la pantalla y con los colores del tema */
void ru_fondo(u32 *px, int w, int h, int barra, u32 arriba, u32 abajo); void ru_simbolo(u32 *px, int w, int h, int x, int y, int lado, u32 sobre); int ru_nombre(u32 *px, int w, int h, int x, int y, int alto, u32 sobre);
static void draw_motif(zwin *w, int barra) {   /* se dibuja una vez por tema y tamano, y despues se copia */
    static u32 *f, k[5]; u32 q[5] = {w->w, w->h, barra, TH.d1, TH.d2}; long n = (long)w->w * w->h * 4; if (!f || memcmp(k, q, sizeof k)) { free(f); f = malloc(n); memcpy(k, q, sizeof k); if (f) { u64 t = z_ms(); ru_fondo(f, w->w, w->h, barra, TH.d1, TH.d2); char m[60]; snprintf(m, 60, "[prueba] fondo dibujado en %lu ms", (unsigned long)(z_ms() - t)); z_log(m); } }
    if (f) memcpy(w->px, f, n); else g_grad(w, 0, 0, w->w, w->h, TH.d1, TH.d2); }
#define SIMBOLO(w, x, cy, lado, sobre) ru_simbolo((w)->px, (w)->w, (w)->h, x, (cy) - (lado) / 2, lado, sobre)
#else
static void bird(zwin *w, int x, int y, int s, u32 c, u32 d) { for (int i = 0; i < s; i++) { int h = i * 3 / 5; g_rect(w, x + i, y - h / 2 + s / 6, 1, h + 1, c); } g_circle(w, x + s + s / 8, y + s / 8, s / 4, d, 1); g_line(w, x + s + s / 3, y + s / 8, x + s * 2, y, d); for (int i = 0; i < s / 2; i++) g_line(w, x + s / 2 + i, y - i / 8, x + s / 4 + i / 2, y - s / 2 - i / 3, d); }
static void draw_motif(zwin *w, int barra) { g_grad(w, 0, 0, w->w, w->h, TH.d1, TH.d2); for (int i = 0; i < 90; i++) g_circle(w, w->w - 80, w->h + 40, 40 + i * 6, TH.d2 + 0x030303 * (i & 3), 0); bird(w, w->w - 320, w->h - barra - 200, 120, TH.acc, TH.ui_acc2); g_text2(w, w->w - 300, w->h - barra - 110, "ZunzunOS", TH.ui_acc2, 3); }
#define SIMBOLO(w, x, cy, lado, sobre) bird(w, (x) + 2, (cy) + 1, (lado) / 2, 0xFFFFFF, TH.ui_acc2)
#endif
static void draw_wall(zwin *w) { int m = z_cfg_get("fondo_modo", 0), W = w->w, H = w->h; g_rect(w, 0, 0, W, H, TH.d1); if (m == 3) { for (int y = 0; y < H; y += wall_h) for (int x = 0; x < W; x += wall_w) g_image(w, x, y, wall_w, wall_h, wall); return; } if (m == 2) { g_image(w, (W - wall_w) / 2, (H - wall_h) / 2, wall_w, wall_h, wall); return; } long sw = W * 1024LL / wall_w, sh = H * 1024LL / wall_h, s = m == 0 ? MAX(sw, sh) : MIN(sw, sh); int dw = m == 4 ? W : wall_w * s / 1024, dh = m == 4 ? H : wall_h * s / 1024, ox = (W - dw) / 2, oy = (H - dh) / 2; for (int y = MAX(0, oy); y < MIN(H, oy + dh); y++) { u32 *o = w->px + y * W, *r = wall + (long)(y - oy) * wall_h / dh * wall_w; for (int x = MAX(0, ox); x < MIN(W, ox + dw); x++) o[x] = r[(long)(x - ox) * wall_w / dw]; } }
/* iconos del escritorio: apps por familias (una columna nueva por familia) y lo que hay en la carpeta Escritorio */
typedef struct { short kind, idx, x, y; } dic_t; static dic_t IC[256]; static int nic; static char DESK[48];
typedef struct { char name[64]; u8 dir; } dent_t; static dent_t DE[64]; static int nde;
static int desk_lee(const char *dir, dent_t *v) { int n = 0; zdirent d; for (int i = 0; n < 64 && !z_readdir(dir, i, &d); i++) { if (d.name[0] == '.') continue; strncpy0(v[n].name, d.name, 64); v[n].dir = d.is_dir; n++; } return n; }
static int desk_vale;   /* lo que se esta mirando aparte es de despues del ultimo cambio hecho aqui */
static void desk_scan(void) { nde = desk_lee(DESK, DE); desk_vale = 0; }
/* lo de mirar cada poco si ha cambiado algo, en un hilo aparte: si la memoria no contesta, que no se pare el escritorio entero */
static struct { volatile int va, impresoras; int hay, n; char dir[48]; dent_t v[64]; } DM;   /* va: 0 quieto, 1 mirando, 2 hecho */
static int cuantas_impresoras(void) { zprinter pr[12]; return zp_printers(pr, 12); }
static void desk_hilo(void *a) { for (;; z_sleep(300)) if (__atomic_load_n(&DM.va, __ATOMIC_ACQUIRE) == 1) { DM.n = desk_lee(DM.dir, DM.v); DM.impresoras = cuantas_impresoras(); __atomic_store_n(&DM.va, 2, __ATOMIC_RELEASE); } }
static void diag_hilo(void *a) { z_unlink("/sys/DIAGANT.TXT"); z_rename("/sys/DIAGNOST.TXT", "/sys/DIAGANT.TXT"); /* el del arranque anterior se conserva */ z_diag(); z_log("[zz] diagnostico guardado"); }
static int desk_mira(void) {   /* 1 si ha cambiado */
    int va = __atomic_load_n(&DM.va, __ATOMIC_ACQUIRE), cambia = 0; if (va == 1) return 0; if (!DM.hay) DM.hay = z_thread(desk_hilo, 0, 32768) >= 0 ? 1 : -1;
    if (DM.hay < 0) { desk_vale = 1; strcpy(DM.dir, DESK); DM.n = desk_lee(DESK, DM.v); DM.impresoras = cuantas_impresoras(); va = 2; }
    if (va == 2 && desk_vale && !strcmp(DM.dir, DESK)) { cambia = DM.n != nde || (nde && strcmp(DE[0].name, DM.v[0].name)); nde = DM.n; memcpy(DE, DM.v, sizeof DE); }
    strcpy(DM.dir, DESK); desk_vale = 1; __atomic_store_n(&DM.va, DM.hay > 0 ? 1 : 0, __ATOMIC_RELEASE); return cambia; }
/* categorias plegables: al arrancar solo se ven los encabezados (la carpeta Escritorio, abierta); un clic en el
   encabezado abre o cierra su columna. Las posiciones no cambian al abrir o cerrar */
static int CW;   /* ancho de cada columna: IW si caben todas; si no, lo que toque a cada una */
#define CW_MIN ((MICRO ? 96 : 76) * S_)   /* por debajo de esto los nombres no se entienden */
/* Cada escritorio tiene lo suyo: en el primero se ven los encabezados; los demas empiezan recogidos del todo, solo con un triangulo arriba
   a la izquierda que saca los encabezados (y los vuelve a guardar). En la pantalla estrecha no hay escritorios ni triangulo */
static u32 fams[4]; static u8 tits[4]; static int ve;   /* ve: el escritorio que esta pintado */
#define fam_open fams[ve]   /* bit f: familia f abierta; el bit 31 es la carpeta Escritorio */
#define TITS (NARROW || tits[ve])
#define X0 (NARROW ? 12 : 12 + 16 * S_)   /* donde empieza la primera columna: a su izquierda, el triangulo */
static void recoge(void) { memset(fams, 0, sizeof fams); memset(tits, 0, sizeof tits); fams[0] = 1u << 31; tits[0] = 1; }
static int fam_is_open(int f) { return f >= z_nfams ? (fam_open >> 31) & 1 : (fam_open >> f) & 1; }
/* pantalla estrecha: cada grupo es una linea con su titulo y, si esta abierto, sus iconos en filas debajo */
static void layout_narrow(int W, int by, int ty) { int HD = 18, y = ty + 4, per = MAX(1, (W - 12) / CW);
    for (int f = 0; f <= z_nfams; f++) { int n = f < z_nfams ? nvis : nde, cnt = 0;
        for (int k = 0; k < n; k++) { if (f < z_nfams && AP(vis[k])->fam != f) continue;
            if (!cnt) { if (nic >= 256) return; IC[nic++] = (dic_t){-1 - f, 0, 12, y, }; y += HD + 4; }
            if (fam_is_open(f)) { if (nic >= 256) return; IC[nic++] = (dic_t){f < z_nfams ? 0 : 1, k, 8 + (cnt % per) * CW, y + (cnt / per) * IH}; }
            cnt++; }
        if (cnt && fam_is_open(f)) y += ((cnt + per - 1) / per) * IH + 2; } }
/* reserve: cada grupo cerrado guarda el sitio de sus iconos (no se mueve nada al abrir); si asi no caben en el ancho
   (pantallas bajas como 1024x600), los cerrados ocupan una sola columna */
static int layout_cols(int by, int ty, int reserve) { nic = 0; int HD = 18 * S_, col = -1, row = 0, rows = MAX(1, (by - ty - 20 - HD) / IH);
    for (int f = 0; f <= z_nfams; f++) { int any = 0, op = fam_is_open(f); int n = f < z_nfams ? nvis : nde; for (int k = 0; k < n; k++) { if (f < z_nfams && AP(vis[k])->fam != f) continue; if (!any) { col++; row = 0; any = 1; IC[nic] = (dic_t){-1 - f, 0, X0 + col * CW, ty + 6, }; nic++; } else if (row >= rows && (reserve || op)) { col++; row = 0; } if (nic >= 256) return col; if (op) IC[nic++] = (dic_t){f < z_nfams ? 0 : 1, k, X0 + col * CW, ty + 6 + HD + row * IH}; if (reserve || op) row++; } }
    return col; }
/* Todas las columnas dentro de la pantalla: si con los grupos abiertos no caben a su ancho, se estrechan. 0 si quedan demasiado
   estrechas: hay que cerrar alguno */
static int layout(int W, int by, int ty) {
    nic = 0; CW = IW; if (W < 640) { layout_narrow(W, by, ty); return 1; } if (!TITS) return 1; if (X0 + (layout_cols(by, ty, 1) + 1) * CW <= W) return 1;
    int n = layout_cols(by, ty, 0) + 1; CW = MAX(48, MIN(IW, (W - X0) / n)); layout_cols(by, ty, 0); return CW >= CW_MIN; }
static void draw_icon(zwin *w, int x, int y, const zapp *a, const char *n, int sel, int kind) {
    int cx = x + CW / 2 - 2, iy = MICRO ? y + 2 * S_ : y + 6, ix = MICRO ? x + 3 : cx - IS / 2; if (sel) g_round(w, x, y, CW - 4, MICRO ? IH - 1 : IH - 4, MICRO ? 3 : 6, TH.acc);
    if (kind == 1) { int h = IS * 5 / 6, t = iy + (IS - h); g_round(w, ix, t, IS, h, MAX(2, IS / 10), 0xD97706); g_rect(w, ix, t - MAX(2, IS / 12), IS / 2, IS / 5, 0xD97706); g_rect(w, ix + 1, t + IS / 6, IS - 2, 1, 0xFDE68A); }
    else if (kind == 2) { int f = IS * 3 / 4, l = ix + (IS - f) / 2, n_ = IS < 20 ? 3 : 4; g_rect(w, l, iy, f, IS, 0xF8FAFC); g_frame(w, l, iy, f, IS, 0x94A3B8); for (int i = 0; i < n_; i++) g_rect(w, l + MAX(2, IS / 8), iy + IS * (i + 1) / (n_ + 1) - 1, f - 2 * MAX(2, IS / 8), IS < 30 ? 1 : 2, 0x94A3B8); }
    else g_icono(w, ix, iy, IS, a->bin, a->col);
    char t[40]; int m = MICRO ? (CW - IS - 12) / (8 * S_) : NARROW ? 9 : (CW - 4) / (8 * S_); 
    int largo = 0; for (const char *c = n; *c; largo++) utf8_next(&c); if (a && largo > m && !strcmp(n, _(a->name))) { char l[64]; snprintf(l, 64, "%s (icono)", a->name); const char *c = tr(l); if (strcmp(c, l)) n = c; }   /* su nombre corto, si lo tiene en tools/traducciones.tsv */
    strncpy0(t, n, 40); const char *q = t; int k = 0; while (*q && k < m) { utf8_next(&q); k++; } if (*q) { t[q - t] = 0; int l = strlen(t); while (l && (t[l - 1] & 0xC0) == 0x80) l--; if (l) t[l - 1] = 0; strcat(t, "."); }
    int tw = g_textw(t) * S_, tx = MICRO ? ix + IS + 5 : cx - tw / 2, ty = MICRO ? y + (IH - 16 * S_) / 2 : y + IS + LY; T_(w, tx + 1, ty + 1, t, 0); T_(w, tx, ty, t, 0xFFFFFF); }
#define FLECHA (13 * (CW < 100 * S_ ? 10 : 13) / 13)   /* el sitio de la flecha del encabezado */
#define W_TIT (NARROW ? 150 : CW - 5 - FLECHA)
static void triangulo(zwin *w, int ty) { int n = 6 * S_, x = 7 * S_, y = ty + 8 * S_, ab = TITS;   /* hacia la derecha, recogido; hacia abajo, a la vista. Con sombra, que se vea en cualquier fondo */
    for (int s = 1; s >= 0; s--) for (int k = 0; k <= n; k++) { u32 c = s ? 0 : 0xFFFFFF; if (ab) g_rect(w, x + k + s, y + 2 * S_ + k + s, 2 * (n - k) + 1, 1, c); else g_rect(w, x + 2 * S_ + k + s, y + k + s, 1, 2 * (n - k) + 1, c); } }
static int triangulo_en(int x, int y) { int ty = TH.panel_top ? PH : 0, m = TITS ? 0 : 10 * S_; return !NARROW && x < X0 + m && y >= ty && y < ty + 28 * S_ + m; }
static void draw_bg(void) { zwin *w = bg; int by = TH.panel_top ? w->h : w->h - PH, ty = TH.panel_top ? PH : 0; if (wall) draw_wall(w); else if (TH.motif) draw_motif(w, w->h - by); else g_grad(w, 0, 0, w->w, w->h, TH.d1, TH.d2);
    if (TH.show_icons) { layout(w->w, by, ty); if (!NARROW) triangulo(w, ty); for (int i = 0; i < nic; i++) { dic_t *c = &IC[i]; if (c->kind < 0) { int f = -1 - c->kind; const char *h = f < z_nfams ? _(z_fams[f]) : _("Escritorio"); char t[28]; strncpy0(t, h, sizeof t); int tx = c->x + 5, nm = W_TIT / (8 * S_); { const char *q = t; int k = 0; while (*q && k < nm) { utf8_next(&q); k++; } if (*q) { while (q > t + 1 && (q[-1] & 0xC0) == 0x80) q--; strcpy(t + (q - 1 - t), "."); } } int ty2 = c->y + 4 * S_; if (fam_is_open(f)) for (int k = 0; k < 5; k++) g_line(w, tx + k, ty2 + 2 + k, tx + 8 - k, ty2 + 2 + k, 0xE5E7EB); else for (int k = 0; k < 5; k++) g_line(w, tx + 1 + k, ty2 + k, tx + 1 + k, ty2 + 8 - k, 0xE5E7EB);
                tx += FLECHA; T_(w, tx + 1, c->y + 1, t, 0); T_(w, tx, c->y, t, 0xE5E7EB); g_rect(w, c->x + 5, c->y + 16 * S_ + 1, CW - 16, 1, f < z_nfams ? z_famcol[f] : 0xE5E7EB); continue; } if (c->kind == 0) { const zapp *a = AP(vis[c->idx]); draw_icon(w, c->x, c->y, a, _(a->name), i == icon_sel, 0); } else { char lab[64]; strncpy0(lab, DE[c->idx].name, 64); int kd = DE[c->idx].dir ? 1 : 2, lnk = z_ends(lab, ".acceso"); if (lnk) { char p[220], t[400]; zdirent st; snprintf(p, 220, "%s/%s", DESK, DE[c->idx].name); lab[strlen(lab) - 7] = 0; if (!z_shortcut_target(p, t, 400) && !z_stat(t, &st)) kd = st.is_dir ? 1 : 2; if (!strncmp(t, "/rd/bin/", 8)) for (int k = 0; k < z_napps; k++) if (!strcmp(z_apps[k].bin, t + 8)) { kd = 100 + k; break; } }   /* acceso a un programa: su icono */
                if (kd >= 100) draw_icon(w, c->x, c->y, &z_apps[kd - 100], lab, i == icon_sel, 0); else draw_icon(w, c->x, c->y, 0, lab, i == icon_sel, kd); if (lnk) { int b = IS < 30 ? 8 : 12, ax = MICRO ? c->x + 2 : c->x + CW / 2 - IS / 2 - 3, ay = (MICRO ? c->y + 2 * S_ : c->y + 6) + IS - b + 1; g_rect(w, ax, ay, b, b, 0xFFFFFF); g_line(w, ax + 2, ay + b - 3, ax + b - 3, ay + 2, 0x1D4ED8); g_line(w, ax + 3, ay + 2, ax + b - 3, ay + 2, 0x1D4ED8); g_line(w, ax + b - 3, ay + 2, ax + b - 3, ay + b - 4, 0x1D4ED8); } } } } zw_present(w); }
static int head_at(int x, int y) { for (int i = 0; i < nic; i++) if (IC[i].kind < 0 && x >= IC[i].x && x < IC[i].x + (NARROW ? 170 : CW - 4) && y >= IC[i].y - 3 && y < IC[i].y + 16 * S_ + 6) return -1 - IC[i].kind; return -1; }
static int icon_at(int x, int y) { for (int i = 0; i < nic; i++) if (IC[i].kind >= 0 && x >= IC[i].x && x < IC[i].x + CW - 4 && y >= IC[i].y && y < IC[i].y + IH - 4) return i; return -1; }
/* si con el grupo que se acaba de abrir no caben todos, se cierran otros */
static void fam_cabe(u32 bit) { int by = TH.panel_top ? bg->h : bg->h - PH, tp = TH.panel_top ? PH : 0; for (int f = 0; f < 32 && (fam_open & bit) && !layout(bg->w, by, tp); f++) if (1u << f != bit) fam_open &= ~(1u << f); }
static void a_la_vista(void) { tits[ve] = 1; fam_open |= 1u << 31; fam_cabe(1u << 31); }   /* se crea o se pega algo en el escritorio: que se vea donde ha quedado */
static int clock_w(void) { return g_textw(clk) * S_; }
static int tray_x(void) { return bar->w - clock_w() - 16 - TRAY - FLAGW; }
/* iconos de red e impresora, a la izquierda de brillo/volumen */
#define ICW (26 * S_)
/* bateria (solo si el sistema la encuentra): icono y porcentaje a la derecha de la impresora */
static int bat[5], bat_ok; static u64 bat_t;
#define BATW (bat_ok ? 62 * S_ : 0)
/* aviso de camara y de microfono encendidos, a la izquierda de la red: lo dice el nucleo, sea quien sea el que los use */
static int cam_on, mic_on; static u64 cam_t;
#define MICW (mic_on ? ICW + 4 : 0)
#define CAMW (MICW + (cam_on ? ICW + 4 : 0))
static int icons_x(void) { return tray_x() - 2 * ICW - 8 - BATW; }
static int poll_cam(void) { u64 now = z_ms(); if (now - cam_t < 700) return 0; cam_t = now; int a = cam_on, b = mic_on; cam_on = z_camara(4, 0, 0, 0) > 0; mic_on = z_rec_oyentes() > 0;
    char m[60]; if (a != cam_on) { snprintf(m, 60, "[prueba] aviso de camara: %d", cam_on); z_log(m); } if (b != mic_on) { snprintf(m, 60, "[prueba] aviso de microfono: %d", mic_on); z_log(m); } return a != cam_on || b != mic_on; }
static int net_st, prn_st; /* red: 0 sin tarjeta 1 sin cable 2 sin direccion 3 conectada; impresora: 0 ninguna 1 lista 2 imprimiendo 3 error */
static char rj_name[24][64];
static int read_jobs(char (*o)[400], int max) { zdirent e; char nm[24][64]; int c = 0; for (int i = 0; c < 24 && !z_readdir("/rd/tmp/IMPRESION", i, &e); i++) if (e.name[0] != '.') strncpy0(nm[c++], e.name, 64);
    for (int i = 0; i < c; i++) for (int j = i + 1; j < c; j++) if (strcmp(nm[j], nm[i]) > 0) { char x[64]; strcpy(x, nm[i]); strcpy(nm[i], nm[j]); strcpy(nm[j], x); }
    int k = 0; for (int i = 0; i < c && k < max; i++) { char f[120]; snprintf(f, 120, "/rd/tmp/IMPRESION/%s", nm[i]); char *t = z_readfile(f, 0); if (t) { strncpy0(rj_name[k], nm[i], 64); strncpy0(o[k++], t, 400); free(t); } } return k; }
static u64 toast_until; static char toast[160];
/* ===== Bateria: proteger (carga hasta el 80 %, apaga al 20 %) o autonomia maxima (carga al 100 % y llega al final) =====
   El limite de carga lo aplica el controlador del equipo si sabe hacerlo (llamada 121; el ThinkPad X220 si): asi se
   respeta tambien con el equipo apagado. El apagado lo hace el escritorio (bat_tick): avisa, pide a los programas que
   guarden y apaga. Con el cargador enchufado nunca se apaga. Se cambia en Configuracion, Bateria, en cualquier momento. */
#define BAT_LO 75     /* con proteccion empieza a cargar por debajo del 75 %... */
#define BAT_HI 80     /* ...y deja de cargar en el 80 % */
#define BAT_MIN 20    /* con proteccion, sin cargador, se apaga al llegar aqui */
#define BAT_FIN 1     /* sin proteccion se usa hasta el final: a este nivel guarda y se apaga para no perder nada */
#define BOFF_T1 (bat_prot ? 60000 : 30000)   /* cuenta atras antes de cerrar los programas (ms) */
static int bat_prot = 1, bat_applied = -1, bat_lim, bat_sim = -1, bat_sim_ac; static u64 bat_sim_at;
static int boff, boff_lvl; static u64 boff_t0, boff_t1;   /* apagado por bateria: 0 no, 1 cuenta atras, 2 cerrando los programas */
static void bat_cfg(void) {
    bat_prot = z_cfg_get("bateria_proteger", 1);
    { static int leida; char *t = leida ? 0 : z_readfile("/sys/ZUNZUN/BATERIA-SIMULADA.TXT", 0);   /* solo pruebas en QEMU: "nivel cargador [tras_segundos]" */
      if (t) { leida = 1; int v[3] = {0, 0, 0}; char *q = t; for (int i = 0; i < 3 && *q; i++) { v[i] = atoi(q); while (*q && *q != ' ') q++; while (*q == ' ') q++; }
          bat_sim = v[0]; bat_sim_ac = v[1]; bat_sim_at = z_ms() + v[2] * 1000LL; free(t); z_log("[prueba] bateria simulada"); } }
    if (bat_sim >= 0 && z_ms() >= bat_sim_at) { z_bat_ctl(2, bat_sim, bat_sim_ac); bat_sim = -1; bat_applied = -1; bat_t = 0; }
    if (bat_prot == bat_applied) return; bat_applied = bat_prot;
    long st = z_bat_ctl(0, 0, 0); bat_lim = st >= 0 && (st & 2); if (!bat_lim) return;
    int lo = bat_prot ? BAT_LO : 0, hi = bat_prot ? BAT_HI : 100; long r = z_bat_ctl(1, lo, hi);
    char lg[96]; snprintf(lg, 96, "[prueba] bateria limite %d-%d: %s", lo, hi, r ? z_errstr(r) : "OK"); z_log(lg); }
static int poll_bat(void) { u64 now = z_ms(); if (bat_sim >= 0 && now >= bat_sim_at) bat_cfg(); if (bat_t && now - bat_t < 10000) return 0; bat_t = now; int o[5]; int was = bat_ok, op = bat[1], oc = bat[2], oa = bat[3];
    if (z_battery(o) || !o[0]) { bat_ok = 0; return was; } memcpy(bat, o, sizeof o); bat_ok = 1;
    static int warned = 101; int lim = bat_prot ? BAT_MIN : BAT_FIN;
    if (!bat[3] && bat[1] <= (bat_prot ? BAT_MIN + 5 : 10) && bat[1] > lim && bat[1] < warned - 4) { warned = bat[1]; snprintf(toast, 160, bat_prot ? _("Batería al %d %%: al 20 %% se apagará el equipo. Conecta el cargador.") : _("Batería baja: %d %%. Conecta el cargador."), bat[1]); toast_until = now + 8000; } if (bat[3]) warned = 101;
    if (!was || op != bat[1] || oc != bat[2] || oa != bat[3]) { char lg[80]; snprintf(lg, 80, "[prueba] bateria %d%% cargando %d cargador %d", bat[1], bat[2], bat[3]); z_log(lg); return 1; } return 0; }
static const char *bat_text(char *b) { snprintf(b, 120, "%s: %d %%, %s", _("Batería"), bat[1], _(bat[2] ? "cargando" : bat[4] || !bat[3] ? "con la batería" : bat[1] >= 99 ? "cargada y con el cargador" : bat_prot && bat_lim ? "con el cargador, protegida (hasta el 80 %)" : "con el cargador")); return b; }
static int poll_status(void) { int o1 = net_st, o2 = prn_st; int ob = poll_bat(); znet ni; net_st = z_netinfo(&ni) ? 0 : !ni.up ? 1 : !ni.dhcp && !ni.local ? 2 : 3;
    static int leidas; if (!leidas) { leidas = 1; DM.impresoras = cuantas_impresoras(); } int np = DM.impresoras; char j[1][400]; int nj = read_jobs(j, 1); prn_st = !np && !nj ? 0 : 1; if (nj) { int st = atoi(j[0]); if (st < 2) prn_st = 2; else if (st == 3) prn_st = 3; }
    return ob || o1 != net_st || o2 != prn_st; }
static void draw_icons(zwin *w) { int x = icons_x(), cy = PH / 2; if (cam_on) { int cx = x - CAMW; g_round(w, cx, 5, ICW, PH - 10, 4, 0xDC2626); g_round(w, cx + 4, cy - 5, 13, 11, 2, 0xFFFFFF); for (int i = 0; i < 5; i++) g_line(w, cx + 18 + i, cy - 1 - i, cx + 18 + i, cy + 1 + i, 0xFFFFFF); }
    if (mic_on) { int cx = x - MICW, m = cx + ICW / 2; g_round(w, cx, 5, ICW, PH - 10, 4, 0xDC2626); g_round(w, m - 3, cy - 8, 7, 10, 3, 0xFFFFFF); g_line(w, m - 6, cy - 1, m - 6, cy + 2, 0xFFFFFF); g_line(w, m + 6, cy - 1, m + 6, cy + 2, 0xFFFFFF); g_line(w, m - 5, cy + 3, m - 3, cy + 5, 0xFFFFFF); g_line(w, m + 5, cy + 3, m + 3, cy + 5, 0xFFFFFF); g_rect(w, m - 3, cy + 5, 7, 1, 0xFFFFFF); g_rect(w, m, cy + 5, 1, 4, 0xFFFFFF); }
   
    u32 nc = net_st == 3 ? 0x4ADE80 : net_st == 2 ? 0xFBBF24 : 0x6B7280; for (int i = 0; i < 3; i++) g_rect(w, x + 5 + i * 6, cy + 6 - (6 + i * 4), 4, 6 + i * 4, nc); if (net_st < 2) g_line(w, x + 3, cy + 7, x + 22, cy - 9, 0xF87171);
    if (bat_ok) { int bx = icons_x() + 2 * ICW + 6, by = cy - 6, pc = bat[1]; u32 c = bat[2] || bat[3] ? 0x4ADE80 : pc <= 10 ? 0xEF4444 : pc <= 25 ? 0xFBBF24 : 0xE5E7EB;
        g_frame(w, bx, by, 22, 12, 0xE5E7EB); g_rect(w, bx + 22, by + 3, 2, 6, 0xE5E7EB); g_rect(w, bx + 2, by + 2, MAX(1, 18 * pc / 100), 8, c);
        if (bat[2]) { g_line(w, bx + 12, by + 1, bx + 9, by + 6, 0x111827); g_line(w, bx + 9, by + 6, bx + 14, by + 6, 0x111827); g_line(w, bx + 14, by + 6, bx + 11, by + 11, 0x111827); }
        char t[8]; snprintf(t, 8, "%d%%", pc); g_text(w, bx + 27, cy - 8, t, 0xFFFFFF); }
    if (!prn_st) return; x += ICW + 4; u32 pc = prn_st == 3 ? 0xFCA5A5 : 0xE5E7EB; g_rect(w, x + 7, cy - 9, 12, 6, 0xF8FAFC); g_round(w, x + 3, cy - 4, 20, 10, 2, pc); g_rect(w, x + 7, cy + 4, 12, 5, 0xF8FAFC); if (prn_st == 2) g_circle(w, x + 21, cy - 7, 4, 0x38BDF8, 1); if (prn_st == 3) g_circle(w, x + 21, cy - 7, 4, 0xEF4444, 1); }
/* teclado en pantalla (solo con pantalla tactil, p. ej. la Raspberry Pi): boton en la barra, junto a Inicio */
static int osk_ok, osk_shown;
#define KBX (96 * S_ + 12)
#define KBW (34 * S_)
static void draw_kb_btn(zwin *w) { if (!osk_ok) return; osk_shown = zw_op(bar->id, 20, 2, 0) > 0; g_round(w, KBX, 5, KBW - 4, PH - 10, 4, osk_shown ? TH.acc : TH.inact); int x0 = KBX + (KBW - 4) / 2 - 11, y0 = PH / 2 - 7;
    g_round(w, x0, y0, 22, 14, 2, 0xE5E7EB); for (int r = 0; r < 2; r++) for (int c = 0; c < 5; c++) g_rect(w, x0 + 2 + c * 4, y0 + 2 + r * 4, 3, 3, TH.panel2); g_rect(w, x0 + 5, y0 + 10, 12, 2, TH.panel2); }
/* las ventanas, siempre en el mismo orden (el de apertura): los botones de la barra no se mueven al cambiar de ventana */
static void wlist(void) { static int o[64], no; static zwininfo t[64]; nw = zw_list(t, 64); int k = 0; for (int i = 0; i < no; i++) for (int j = 0; j < nw; j++) if ((int)t[j].id == o[i]) { o[k++] = o[i]; break; }
    for (int j = 0; j < nw; j++) { int h = 0; for (int i = 0; i < k; i++) h |= o[i] == (int)t[j].id; if (!h) o[k++] = t[j].id; } no = k; for (int i = 0; i < no; i++) for (int j = 0; j < nw; j++) if ((int)t[j].id == o[i]) todas[i] = t[j];
    ntodas = no; nw = 0; for (int i = 0; i < no; i++) if (!(todas[i].state & WS_OTRO)) wl[nw++] = todas[i]; }   /* en la barra, las del escritorio que se ve */
/* los 4 escritorios: una miniatura de cada uno a la izquierda de los iconos de la barra; si no hay sitio, solo la del que se ve */
#define EMW (30 * S_)
#define EMH (PH - 14)
static int esc_fin(void) { return icons_x() - CAMW; }
static int esc_una(void) { return esc_fin() - 96 * S_ - 16 < (4 * EMW + 24) + 400 * S_; }
static int esc_x(void) { return esc_n < 0 ? esc_fin() : esc_fin() - (esc_una() ? 1 : 4) * (EMW + 4) - 8; }
static int esc_at(int x) { if (esc_n < 0 || x < esc_x() || x >= esc_fin() - 8) return -1; return esc_una() ? (esc_n + 1) % 4 : MIN(3, (x - esc_x()) / (EMW + 4)); }
static void draw_esc(zwin *w) { if (esc_n < 0) return; int una = esc_una(), x = esc_x();
    for (int k = 0; k < 4; k++) { if (una && k != esc_n) continue; int on = k == esc_n, cnt = 0; g_rect(w, x, 7, EMW, EMH, on ? TH.acc : TH.inact); g_frame(w, x, 7, EMW, EMH, on ? 0xFFFFFF : 0x6B7280); zw_clip(w, x + 1, 8, EMW - 2, EMH - 2);
        for (int i = ntodas - 1; i >= 0; i--) { zwininfo *v = &todas[i]; if ((v->state & 1) || (!(v->state & WS_FIJA) && WS_ESC(v->state) != k)) continue; cnt++; int vx = x + 1 + (long)v->x * (EMW - 2) / (int)si.scr_w, vy = 8 + (long)v->y * (EMH - 2) / (int)si.scr_h, vw = MAX(4, (long)v->w * (EMW - 2) / (int)si.scr_w), vh = MAX(4, (long)v->h * (EMH - 2) / (int)si.scr_h);
            g_rect(w, vx, vy, vw, vh, on ? 0xE0E7FF : 0x9CA3AF); g_frame(w, vx, vy, vw, vh, on ? TH.acc : TH.inact); }
        zw_noclip(w); if (una || !cnt) { char n[2] = {(char)('1' + k), 0}; if (cnt) g_rect(w, x + EMW / 2 - 6, 7 + (EMH - 16) / 2, 12, 16, TH.panel2); g_text(w, x + (EMW - 8) / 2, 7 + (EMH - 16) / 2, n, on ? 0xFFFFFF : 0x9CA3AF); } x += EMW + 4; } }
static void esc_va(int n) { zw_op(bar->id, 10, n, 0); }   /* el gestor de ventanas avisa con EV_WINLIST y se vuelve a pintar la barra */
static void esc_log(void) { static int e = -1, n; if (esc_n < 0 || (e == esc_n && n == nw)) return; char m[60]; e = esc_n; n = nw; snprintf(m, 60, "[prueba] escritorio %d, ventanas en la barra: %d", e + 1, n); z_log(m); }
static void draw_bar(void) { zwin *w = bar; g_grad(w, 0, 0, w->w, PH, TH.panel1, TH.panel2); g_rect(w, 0, TH.panel_top ? PH - 1 : 0, w->w, 1, TH.acc); int th = 16 * S_, ty = (PH - th) / 2, bw = 96 * S_; g_round(w, 6, 5, bw, PH - 10, 4, TH.acc); SIMBOLO(w, 10, PH / 2, 24, TH.acc); T_(w, 40, ty, _("Inicio"), 0xFFFFFF); wlist(); esc_n = NARROW ? -1 : zw_op(w->id, 10, -1, 0); esc_log(); if (esc_n >= 0 && esc_n < 4 && esc_n != ve) { ve = esc_n; icon_sel = last_icon = -1; draw_bg(); }   /* cada escritorio, con sus columnas */
    int x = bw + 16 + (osk_ok ? KBW : 0), tx = esc_x(); draw_kb_btn(w); tb_w = nw ? MIN(170 * S_, (tx - x - 6) / nw) : 170; for (int i = 0; i < nw; i++) { int foc = wl[i].state & 0x100, min = wl[i].state & 1; tb_x[i] = x; g_round(w, x, 5, tb_w - 4, PH - 10, 3, foc ? TH.acc : min ? TH.panel2 : TH.inact); zw_clip(w, x + 6, 5, tb_w - 16, PH - 10); T_(w, x + 8, ty, wl[i].title, min ? 0x9CA3AF : 0xFFFFFF); zw_noclip(w); x += tb_w; } draw_esc(w); draw_icons(w); if (toast[0] && z_ms() < toast_until) { int tw = g_textw(toast) + 20, x0 = MAX(bw + 16, esc_x() - tw - 8); g_round(w, x0, 4, tw, PH - 8, 4, 0x065F46); g_text(w, x0 + 10, (PH - 16) / 2, toast, 0xFFFFFF); } tx = tray_x(); g_round(w, tx, 5, TRAY - 8, PH - 10, 4, qs ? TH.acc : TH.inact); g_glyph(w, tx + 10 * S_, PH / 2 - 8, 15, 0xFDE68A); g_glyph(w, tx + 40 * S_, PH / 2 - 8, 14, 0xBFDBFE); z_flag(w, tx + TRAY + 2, PH / 2 - 10, TH.lang); T_(w, w->w - clock_w() - 12, ty, clk, 0xE5E7EB); zw_present(w); }
#define QW 260
#define QH 104
static void draw_qs(void) { zwin *w = qs; g_clear(w, TH.panel1); g_frame(w, 0, 0, w->w, w->h, TH.acc); char b[48]; for (int k = 0; k < 2; k++) { int y = 12 + k * 46, v = k ? vol : bright; snprintf(b, 48, "%s  %d%%", k ? _("Volumen") : _("Brillo"), v); g_text(w, 14, y, b, 0xFFFFFF); g_round(w, 14, y + 20, QW - 28, 8, 3, 0x4B5563); g_round(w, 14, y + 20, MAX(8, (QW - 28) * v / 100), 8, 3, k ? 0x38BDF8 : 0xFBBF24); g_circle(w, 14 + (QW - 28) * v / 100, y + 24, 7, 0xFFFFFF, 1); } zw_present(w); }
/* teclas de volumen del teclado: suben o bajan de 5 en 5, y la de silencio quita y devuelve el sonido. Se guarda al dejar de pulsar */
static int mudo, bri_save; static u64 vol_save;
static void vol_tecla(u32 k) { int v = z_audio_vol(-1); if (v || !mudo) { vol = v; mudo = 0; } if (k == 0x7F && (vol || mudo)) mudo = !mudo; else if (k != 0x7F) { mudo = 0; vol = MAX(0, MIN(100, vol + (k == 0x80 ? 5 : -5))); }
    z_audio_vol(mudo ? 0 : vol); vol_save = z_ms() + 1500; if (mudo) strcpy(toast, _("Sonido apagado")); else snprintf(toast, 160, "%s: %d %%", _("Volumen"), vol); toast_until = z_ms() + 2000; if (qs) draw_qs(); draw_bar(); char lg[60]; snprintf(lg, 60, "[prueba] volumen %d, silencio %d", vol, mudo); z_log(lg); }
/* las del brillo y la luz del teclado, en los Mac */
static void brillo_tecla(u32 k) { int luz = k >= 0xB8, mas = k & 1 ? 1 : -1, v; if (luz) { v = z_panel(4, 1000); if (v < 0) return; v = MAX(0, MIN(100, v + mas * 10)); z_panel(4, v); z_cfg_set("panel_luz", v); }
    else { bright = v = MAX(5, MIN(100, bright + mas * (bright + (mas > 0) > 20 ? 10 : 5))); if (bright > 20) v = bright = bright / 10 * 10; z_bright_set(bright); bri_save = 1; vol_save = z_ms() + 1500; }
    snprintf(toast, 160, "%s: %d %%", luz ? _("Luz del teclado") : _("Brillo"), v); toast_until = z_ms() + 2000; if (qs) draw_qs(); draw_bar(); char lg[60]; snprintf(lg, 60, "[prueba] %s %d", luz ? "luz del teclado" : "brillo", v); z_log(lg); }
/* teclas de la musica (Fn y las flechas en los ThinkPad): el reproductor mira si le han dejado un recado; si no esta abierto, la de tocar lo abre */
static zwin *lk;   /* la pantalla del PIN, si esta puesta */
static void musica_tecla(u32 k) {
    static const char *O[] = {"toca", "para", "anterior", "siguiente"}; zproc p[64]; int n = z_procs(p, 64), hay = 0; for (int i = 0; i < n; i++) if (!strcmp(p[i].name, "player")) hay = 1;
    char b[40]; snprintf(b, 40, "orden %s\n", O[k - 0xB0]); if (hay) z_writefile("/rd/tmp/MUSICA.PIDE", b, strlen(b)); else if (k == 0xB0 && !lk) launch("player", "--sigue"); z_log(b); }
/* las demas de los ThinkPad (rust/entrada/thinkpad.rs) y las de programas de otros teclados. Con la pantalla bloqueada solo llega la del microfono */
static void open_menu(void); static void close_menu(void);
static void menu_act(int i); static void lock_poweroff(const char *why);
static void equipo_tecla(u32 k) {
    const char *que = 0; char lg[48]; snprintf(lg, 48, "[prueba] tecla del equipo %x", k); z_log(lg);
    if (k == 0xBA) { int m = z_rec_mudo(); que = m < 0 ? _("Este equipo no tiene entrada de audio") : m ? _("Micrófono apagado") : _("Micrófono encendido"); }
    else if (k == 0xC4) { static int va; if (lk) lock_poweroff("[zz] apagado: boton de encender"); else if (!va) { va = 1; menu_act(102); va = 0; } }   /* como en el menu: pregunta antes */
    else if (lk) return;
    else if (k == 0xBB) launch("config", 0);
    else if (k == 0xBC || k == 0xBD) { if (menu) close_menu(); else open_menu(); }
    else if (k == 0xBE) launch("files", "");
    else if (k == 0xBF) launch("calc", 0);
    else if (k == 0xC0) launch("browser", 0);
    else if (k == 0xC1) launch("correo", 0);
    else if (k == 0xC2) launch("config", "conexiones");
    else if (k == 0xC3) que = _("Solo se usa la pantalla del equipo");
    if (que) { strncpy0(toast, que, 160); toast_until = z_ms() + 2000; draw_bar(); } }
static void qs_set(int x, int y) { int v = MAX(0, MIN((x - 14) * 100 / (QW - 28), 100)); if (y < 54) { bright = MAX(5, v); z_bright_set(bright); } else { vol = v; mudo = 0; z_audio_vol(vol); } draw_qs(); }
static void close_qs(void) { if (qs) { zw_close(qs); qs = 0; qs_closed = z_ms(); z_cfg_set("brillo", bright); z_cfg_set("volumen", vol); draw_bar(); } }
/* aviso breve en la barra (capturas): toast y toast_until */
/* captura de pantalla: Impr Pant o Win+Mayus+3 = pantalla entera, Alt+Impr Pant o Win+Mayus+4 = ventana activa. Se guarda en Documentos/Capturas */
static u64 shot_at;
static void screenshot(int win_only) { long np = (long)si.scr_w * si.scr_h; u32 *px = malloc(np * 4); if (!px) return; int r = z_capture(px, np); if (r < 0) { free(px); return; }
    int W = r >> 16, H = r & 0xFFFF, x0 = 0, y0 = 0, w = W, h = H; if (win_only) { wlist(); for (int i = 0; i < nw; i++) if ((wl[i].state & 0x100) && !(wl[i].state & 1)) { x0 = MAX(0, wl[i].x); y0 = MAX(0, wl[i].y); w = MIN(wl[i].w, W - x0); h = MIN(wl[i].h, H - y0); } }
    if (x0 || y0 || w != W) for (int y = 0; y < h; y++) memmove(px + (long)y * w, px + (long)(y0 + y) * W + x0, w * 4);
    char dd[120], dir[160], p[220]; z_docdir(dd); snprintf(dir, 160, "%s/Capturas", dd); z_mkdir(dir); u32 t[6]; z_time(t); snprintf(p, 220, "%s/%s-%04u%02u%02u-%02u%02u%02u.png", dir, Z3("captura", "screenshot", "bildschirmfoto"), t[5], t[4], t[3], t[2], t[1], t[0]);
    int e = z_png_save(p, px, w, h); free(px); z_sync(); if (e) snprintf(toast, 160, "%s: %s", _("No se pudo guardar la captura"), z_errstr(e)); else snprintf(toast, 160, "%s: %s", _("Captura guardada en Capturas"), strrchr(p, '/') + 1); toast_until = z_ms() + 5000; draw_bar();   /* sin esto el aviso no salía hasta que algo más repintaba la barra */
    char m[300]; snprintf(m, 300, "[prueba] captura %s %dx%d: %d", p, w, h, e); z_log(m); }
/* ventanas de la red y de la impresora (al pulsar sus iconos) */
static zwin *nwin, *pwin; static u64 nwin_closed, pwin_closed;
/* ---------- WiFi: la llamada 129 (rust/nucleo/wifi.rs). La contrasena va del campo al nucleo y se borra; el nucleo guarda
   solo la clave que sale de ella, en un archivo que ningun programa puede leer ---------- */
#define NETW 390
#define WF_FILAS 8
static u8 wf_st[128], wf_l[32 * 48]; static int wf_n, wf_sel = -1, wf_cur, wf_aviso_n = -1, wf_antes = -1; static char wf_pass[64];
enum { WH_FILA = 1, WH_BUSCA, WH_CONECTA, WH_DESCONECTA, WH_OLVIDA, WH_CLAVE, WH_PROGRAMA };
static struct { short x, y, w, h, a, i; } wf_h[WF_FILAS + 8]; static int wf_nh, net_x, net_y;
static void wf_hit(int x, int y, int w, int h, int a, int i) { if (wf_nh < (int)(sizeof wf_h / sizeof *wf_h)) wf_h[wf_nh++] = (typeof(wf_h[0])){x, y, w, h, a, i}; }
static char *wf_nombre(const u8 *b, int n, char *o) { n = MIN(n, 32); memcpy(o, b, n); o[n] = 0; for (int i = 0; i < n; i++) if ((u8)o[i] < 32) o[i] = '?'; return o; }
static void wf_dice(void) {   /* para las pruebas (WiFi simulada): donde esta cada cosa en la pantalla, cuando cambia. Con una tarjeta de verdad, nada:
                                 llenaba el registro y apuntaba los nombres de las redes de los vecinos */
    static int sim = -1; if (sim < 0) { zdirent d; sim = !z_stat("/sys/ZUNZUN/WIFI-SIMULADA.TXT", &d); } if (!sim) return;
    static const char *A[] = {"", "fila", "buscar", "conectar", "desconectar", "olvidar", "clave", "programa"}; static u32 antes; char lg[120]; u32 h = 5381;
    for (int k = 0; k < wf_nh; k++) h = h * 33 ^ (wf_h[k].x * 7 + wf_h[k].y * 131 + wf_h[k].a * 17 + wf_h[k].i);
    for (int k = 0; k < wf_n; k++) for (int j = 0; j < 32; j++) h = h * 33 ^ wf_l[k * 48 + j];
    if (h == antes) return; antes = h;
    for (int k = 0; k < wf_nh; k++) { char nm[40]; const u8 *e = wf_l + wf_h[k].i * 48; snprintf(lg, 120, "[prueba] wifi %s %s @%d,%d", A[wf_h[k].a], wf_h[k].a == WH_BUSCA || wf_h[k].a == WH_PROGRAMA ? "-" : wf_nombre(e, e[32], nm), net_x + wf_h[k].x + wf_h[k].w / 2, net_y + wf_h[k].y + wf_h[k].h / 2); z_log(lg); } }
static int wifi_poll(void) {   /* 1 si hay tarjeta WiFi; avisa al entrar en una red y cuando algo sale mal, aunque la ventana este cerrada */
    if (z_wifi(0, wf_st, 0, 0) < 0 || !wf_st[0]) { wf_st[0] = 0; wf_n = 0; return 0; }
    int n = wf_st[0] == 1 ? (int)z_wifi(1, wf_l, WF_FILAS * 48, 0) : 0; wf_n = n > 0 ? n : 0; if (wf_sel >= wf_n) wf_sel = -1;
    int an, est = wf_st[1]; char nm[40]; memcpy(&an, wf_st + 104, 4);
    if (est == 4 && wf_antes >= 0 && wf_antes != 4) { snprintf(toast, 160, _("Conectada a la red WiFi %s"), wf_nombre(wf_st + 8, wf_st[4], nm)); toast_until = z_ms() + 5000; z_log("[prueba] wifi conectada"); draw_bar(); }
    else if (wf_aviso_n >= 0 && an != wf_aviso_n && est != 4 && wf_st[40]) { snprintf(toast, 160, "WiFi: %s", _((char *)wf_st + 40)); toast_until = z_ms() + 6000; draw_bar(); }
    wf_aviso_n = an; wf_antes = est; return 1; }
static int draw_wifi(zwin *w, int y) { char nm[40], b[200]; int est = wf_st[1]; u32 c = 0x9CA3AF; const char *t = b, *t2 = 0; wf_nh = 0;
    g_rect(w, 10, y, w->w - 20, 1, 0x4B5563); y += 8; g_textb(w, 14, y + 4, "WiFi", 0xFFFFFF);
    if (wf_st[0] == 1) { ui_button(w, w->w - 104, y, 90, 24, wf_st[6] ? "Buscando" : "Buscar", 0); wf_hit(w->w - 104, y, 90, 24, WH_BUSCA, 0); }
    /* la de los Mac: su programa no viene con el sistema; se pone y se quita con user/apps/brcm.c */
    if (wf_st[117] == 2 && !guest() && !z_ninos() && (wf_st[0] == 1 || wf_st[0] == 2)) { int bx = w->w - (wf_st[0] == 1 ? 202 : 104); ui_button(w, bx, y, 90, 24, wf_st[0] == 1 ? "Programa" : "Ponerlo", wf_st[0] == 1 ? 0 : 2); wf_hit(bx, y, 90, 24, WH_PROGRAMA, 0); } y += 32;
    switch (wf_st[0]) {
    case 2: t = _("Falta el programa de la tarjeta WiFi"); t2 = _(wf_st[117] == 2 ? "Se pone una vez, con el botón Ponerlo" : "Va en la carpeta ZUNZUN/FIRMWARE"); c = 0xF87171; break;
    case 3: t = _("Encendiendo la tarjeta..."); break;
    case 4: t = _("La tarjeta WiFi ha fallado"); t2 = _("Prueba a apagar del todo el equipo"); c = 0xF87171; break;
    case 5: t = _("La radio está apagada con el interruptor"); c = 0xFBBF24; break;
    default: wf_nombre(wf_st + 8, wf_st[4], nm);
        if (est == 4) { snprintf(b, 200, _("Conectada a %s"), nm); c = 0x4ADE80; } else if (est == 3) { snprintf(b, 200, _("Comprobando la contraseña de %s"), nm); c = 0xFBBF24; }
        else if (est) { snprintf(b, 200, _("Conectando a %s"), nm); c = 0xFBBF24; } else if (wf_st[4]) snprintf(b, 200, _("Esperando a %s"), nm); else snprintf(b, 200, "%s", _("Sin conectar")); }
    zw_clip(w, 14, y, w->w - 28, 18); g_text(w, 14, y, t, c); zw_noclip(w); y += 20;
    if (t2) { g_text(w, 14, y, t2, 0x9CA3AF); y += 20; }
    if (wf_st[0] != 1) return y;
    if (est != 4 && wf_st[40]) { zw_clip(w, 14, y, w->w - 28, 18); g_text(w, 14, y, _((char *)wf_st + 40), 0xF87171); zw_noclip(w); } y += 20;   /* con o sin aviso, la lista no se mueve */
    y += 6; if (!wf_n) { g_text(w, 14, y, _(wf_st[6] ? "Buscando redes..." : "No se ve ninguna red"), 0x9CA3AF); return y + 20; }
    static const char *SEG[] = {"abierta", "WEP", "WPA", "WPA2", "WPA3", "WPA2 empresa"};
    for (int i = 0; i < wf_n && i < WF_FILAS; i++) { const u8 *e = wf_l + i * 48; int on = e[37], ok = e[36], rec = e[38], sel = i == wf_sel, s = (signed char)e[33];
        int nb = s > -55 ? 4 : s > -65 ? 3 : s > -75 ? 2 : 1, alto = !sel ? 24 : on || !ok || !e[35] ? 58 : rec ? 88 : 78;
        if (sel) g_round(w, 8, y - 4, w->w - 16, alto, 4, 0x1F2937); wf_hit(8, y - 4, w->w - 16, 24, WH_FILA, i);
        for (int k = 0; k < 4; k++) g_rect(w, 16 + k * 5, y + 14 - (4 + k * 3), 3, 4 + k * 3, k < nb ? (ok ? 0xFFFFFF : 0x6B7280) : 0x374151);
        zw_clip(w, 42, y, 212, 18); g_text(w, 42, y, wf_nombre(e, e[32], nm), on ? 0x4ADE80 : ok ? 0xFFFFFF : 0x6B7280); zw_noclip(w);
        snprintf(b, 200, "%s%s", ok ? _(SEG[e[35] % 6]) : _("no compatible"), rec ? " *" : ""); g_text(w, 262, y, b, 0x9CA3AF); y += 24;
        if (!sel) continue;
        if (on) { ui_button(w, 42, y, 120, 26, "Desconectar", 0); wf_hit(42, y, 120, 26, WH_DESCONECTA, i); if (rec) { ui_button(w, 170, y, 100, 26, "Olvidar", 0); wf_hit(170, y, 100, 26, WH_OLVIDA, i); } y += 34; }
        else if (!ok) { zw_clip(w, 42, y + 4, w->w - 56, 18); g_text(w, 42, y + 4, _("Ru Flux todavía no sabe entrar en este tipo de red"), 0x9CA3AF); zw_noclip(w); y += 34; }
        else if (!e[35]) { ui_button(w, 42, y, 110, 26, "Conectar", 2); wf_hit(42, y, 110, 26, WH_CONECTA, i); if (rec) { ui_button(w, 160, y, 100, 26, "Olvidar", 0); wf_hit(160, y, 100, 26, WH_OLVIDA, i); } y += 34; }
        else { char m[64]; int k = 0, mc = 0; for (int j = 0; wf_pass[j] && k < 63; j++) if (((u8)wf_pass[j] & 0xC0) != 0x80) { if (j < wf_cur) mc++; m[k++] = '*'; } m[k] = 0;   /* la contrasena no se ve */
            ui_input(w, 42, y, 220, 26, m, mc, 1); wf_hit(42, y, 220, 26, WH_CLAVE, i); ui_button(w, 270, y, 100, 26, "Conectar", 2); wf_hit(270, y, 100, 26, WH_CONECTA, i); y += 30;
            g_text(w, 42, y, _(rec && !wf_pass[0] ? "Vacía: la que se recuerda" : "Contraseña de la red"), 0x9CA3AF);
            if (rec) { ui_button(w, 270, y, 100, 24, "Olvidar", 0); wf_hit(270, y, 100, 24, WH_OLVIDA, i); y += 10; } y += 24; } }
    for (int i = 0; i < wf_n && i < WF_FILAS; i++) if (wf_l[i * 48 + 38]) { g_text(w, 14, y + 8, _("* recordada: se conecta sola al estar cerca"), 0x6B7280); y += 28; break; }
    return y; }
static void draw_net(void) { zwin *w = nwin; g_clear(w, TH.panel1); g_frame(w, 0, 0, w->w, w->h, TH.acc); znet ni; int r = z_netinfo(&ni); char a[16], b[200]; int y = 12;
    int wl = !r && ni.name[0] == 'w' && ni.name[1] == 'l';
    g_textb(w, 14, y, _("Red"), 0xFFFFFF); y += 26; static const char *ST[] = {"No hay tarjeta de red compatible", "Sin cable", "Esperando una dirección (DHCP)", "Conectada"};
    g_circle(w, 20, y + 7, 5, net_st == 3 ? 0x4ADE80 : net_st == 2 ? 0xFBBF24 : 0xF87171, 1); g_text(w, 32, y, _(wl && net_st == 1 ? "Sin conectar a ninguna red" : ST[net_st]), 0xFFFFFF); y += 24;
    if (!r) {
    #define LN(k, v) do { g_text(w, 14, y, _(k), 0x9CA3AF); g_text(w, 160, y, v, 0xFFFFFF); y += 20; } while (0)
    snprintf(b, 200, "%s (%s)", ni.name, ni.kind); LN("Conexión", b); if (ni.dhcp) { z_fmt_ip(ni.ip, a); LN("Dirección IP", a); z_fmt_ip(ni.mask, a); LN("Máscara", a); z_fmt_ip(ni.gw, a); LN("Puerta de enlace", a); z_fmt_ip(ni.dns, a); LN("DNS", a); }
    else if (ni.local) { z_fmt_ip(ni.ip, a); LN("Dirección local", a); LN("Tipo", _("cable directo, sin router")); }
    snprintf(b, 200, "%02x:%02x:%02x:%02x:%02x:%02x", ni.mac[0], ni.mac[1], ni.mac[2], ni.mac[3], ni.mac[4], ni.mac[5]); LN("MAC", b); snprintf(b, 200, "%lu / %lu", (unsigned long)ni.rxp, (unsigned long)ni.txp); LN("Paquetes rx/tx", b);
    #undef LN
    }
    if (wf_st[0]) { draw_wifi(w, 206); wf_dice(); }   /* siempre en el mismo sitio: con DHCP lo de arriba llega a 202 */
    zw_present(w); }
static void wifi_pide(int op, int i) { const u8 *e = wf_l + i * 48; int n = MIN(e[32], 32), k = strlen(wf_pass); long r;
    if (op == 3 && e[35] && k && (k < 8 || k > 63)) { snprintf(toast, 160, "%s", _("La contraseña de una red WPA2 tiene de 8 a 63 letras")); toast_until = z_ms() + 5000; draw_bar(); return; }
    if (op == 3 && e[35] && !k && !e[38]) { snprintf(toast, 160, "%s", _("Escribe la contraseña de la red")); toast_until = z_ms() + 4000; draw_bar(); return; }
    r = z_wifi(op, (void *)e, n | (op == 3 ? k : 0) << 8, wf_pass); memset(wf_pass, 0, sizeof wf_pass); wf_cur = 0;
    if (r == -13) snprintf(toast, 160, "%s", _("Solo el administrador puede cambiar la red WiFi")); else if (r < 0) snprintf(toast, 160, "WiFi: %s", z_errstr(r));
    else { char lg[40]; snprintf(lg, 40, "[prueba] wifi orden %d", op); z_log(lg); wf_sel = -1; }
    if (r < 0) { toast_until = z_ms() + 5000; draw_bar(); } wifi_poll(); draw_net(); }
static void close_net(void);
static void net_event(zevent *e) {
    if (e->type == EV_BLUR || (e->type == EV_KEY && e->ch == 27)) { close_net(); return; }
    int clave = wf_sel >= 0 && wf_sel < wf_n && wf_l[wf_sel * 48 + 35] && wf_l[wf_sel * 48 + 36] && !wf_l[wf_sel * 48 + 37];
    if (e->type == EV_KEY) { if (e->ch == '\n' && wf_sel >= 0) wifi_pide(3, wf_sel); else if (clave && ui_input_key(wf_pass, sizeof wf_pass, &wf_cur, e)) draw_net(); return; }
    if (e->type != EV_DOWN) return;
    for (int h = wf_nh - 1; h >= 0; h--) if (ui_in(e->x, e->y, wf_h[h].x, wf_h[h].y, wf_h[h].w, wf_h[h].h)) { int i = wf_h[h].i;
        switch (wf_h[h].a) {
        case WH_FILA: wf_sel = wf_sel == i ? -1 : i; memset(wf_pass, 0, sizeof wf_pass); wf_cur = 0; draw_net(); break;
        case WH_BUSCA: z_wifi(2, 0, 0, 0); z_log("[prueba] wifi buscar"); break;
        case WH_PROGRAMA: close_net(); z_spawn("/rd/bin/brcm", ""); return;
        case WH_CONECTA: wifi_pide(3, i); break;
        case WH_DESCONECTA: wifi_pide(4, i); break;
        case WH_OLVIDA: wifi_pide(5, i); break;
        case WH_CLAVE: ui_input_click(nwin, e, wf_pass, &wf_cur); draw_net(); break; }
        return; } }
static const char *job_state(int st) { return st == 0 ? "Preparando" : st == 1 ? "Enviando" : st == 2 ? "Enviado" : st == 4 ? "Cancelado" : "Error"; }
static char jname[6][64]; static int njv, jst[6], jobs_y0; /* trabajos que se ven en la ventana, para Cancelar */
#define PWW 470
static void draw_prn(void) { zwin *w = pwin; g_clear(w, TH.panel1); g_frame(w, 0, 0, w->w, w->h, TH.acc); int y = 12; char b[300]; g_textb(w, 14, y, _("Impresoras"), 0xFFFFFF); y += 24;
    zprinter pr[12]; int np = zp_printers(pr, 12); zusbprn ul[8]; int nu = zp_usb_list(ul, 8); if (!np) { g_text(w, 14, y, _("Todavía no hay ninguna."), 0x9CA3AF); y += 20; }
    for (int i = 0; i < np && i < 4; i++) { int usb = !strncmp(pr[i].uri, "usb://", 6), on = !usb; for (int k = 0; usb && k < nu; k++) if (!strcmp(ul[k].id, pr[i].uri + 6)) on = 1;
        g_circle(w, 20, y + 7, 5, on ? 0x4ADE80 : 0x6B7280, 1); snprintf(b, 300, "%.40s%s", pr[i].name, pr[i].def ? " *" : ""); zw_clip(w, 32, y, 222, 18); g_text(w, 32, y, b, 0xFFFFFF); zw_noclip(w); g_text(w, 262, y, usb ? (on ? _("USB, conectada") : _("USB, no conectada")) : _("En red"), 0x9CA3AF); y += 20; }
    y += 6; g_rect(w, 10, y, w->w - 20, 1, 0x4B5563); y += 8; g_textb(w, 14, y, _("Trabajos de impresión"), 0xFFFFFF); y += 24; jobs_y0 = y - 3; char j[6][400]; int nj = read_jobs(j, 6); njv = nj; for (int i = 0; i < nj; i++) { strcpy(jname[i], rj_name[i]); jst[i] = atoi(j[i]); } if (!nj) { g_text(w, 14, y, _("No hay trabajos recientes."), 0x9CA3AF); y += 20; }
    for (int i = 0; i < nj; i++) { char *f[6] = {0}; char *p = j[i]; for (int k = 0; k < 6 && p; k++) { f[k] = p; p = strchr(p, '|'); if (p) *p++ = 0; } if (!f[4]) continue; int st = atoi(f[0]); char *nl = strchr(f[5] ? f[5] : f[4], '\n'); if (nl) *nl = 0;
        u32 c = st == 3 ? 0xF87171 : st == 2 ? 0x4ADE80 : st == 4 ? 0x9CA3AF : 0x38BDF8; if (st < 2) { ui_button(w, w->w - 90, y - 3, 80, 22, "Cancelar", 0); } g_text(w, 14, y, f[1], 0x9CA3AF); zw_clip(w, 64, y, 200, 18); g_text(w, 64, y, f[3][0] ? f[3] : "-", 0xFFFFFF); zw_noclip(w); long kb = atoi(f[4]) / 1024; if (st == 3 && f[5] && atoi(f[5])) snprintf(b, 300, "%s: %s", _(job_state(st)), z_errstr(atoi(f[5]))); else if (st == 2) snprintf(b, 300, "%s (%ld KB)", _(job_state(st)), kb); else snprintf(b, 300, "%s", _(job_state(st))); g_text(w, 270, y, b, c); y += 20; }
    ui_button(w, 14, w->h - 36, 150, 26, "Abrir Impresoras", 0); ui_button(w, w->w - 134, w->h - 36, 120, 26, "Borrar lista", 0); zw_present(w); }
static int pop_y(int h) { return TH.panel_top ? PH + 2 : (int)si.scr_h - PH - h - 2; }
static void close_net(void) { if (nwin) { zw_close(nwin); nwin = 0; nwin_closed = z_ms(); memset(wf_pass, 0, sizeof wf_pass); wf_cur = 0; } }
static void close_prn(void) { if (pwin) { zw_close(pwin); pwin = 0; pwin_closed = z_ms(); } }
static void open_net(void) { int wf = wifi_poll(), h = wf ? MIN(206 + 100 + WF_FILAS * 24 + 64, (int)si.scr_h - PH - 8) : 230, ww = wf ? NETW : 350; wf_sel = -1; memset(wf_pass, 0, sizeof wf_pass); wf_cur = 0;
    net_x = MIN(icons_x(), (int)si.scr_w - ww - 4); net_y = pop_y(h); nwin = zw_new("Red", net_x, net_y, ww, h, WF_POPUP); if (wf) z_wifi(2, 0, 0, 0); draw_net(); z_log("[prueba] ventana de red"); }
static void open_prn(void) { int h = 330; pwin = zw_new("Impresoras", MIN(icons_x(), (int)si.scr_w - PWW - 4), pop_y(h), PWW, h, WF_POPUP); draw_prn(); z_log("[prueba] ventana de impresion"); }
static void prn_click(int x, int y) { if (y < pwin->h - 40) { if (x < pwin->w - 90 || y < jobs_y0) return; int i = (y - jobs_y0) / 20; if (i >= 0 && i < njv && jst[i] < 2) { z_mkdir("/rd/tmp/IMPRESION-CANCELAR"); char f[140]; snprintf(f, 140, "/rd/tmp/IMPRESION-CANCELAR/%s", jname[i]); z_writefile(f, "1", 1); char m[200]; snprintf(m, 200, "[prueba] cancelar trabajo %s", jname[i]); z_log(m); draw_prn(); } return; } if (x < 170) { close_prn(); launch("impresoras", 0); } else if (x >= pwin->w - 134) { zdirent e; char f[120]; while (!z_readdir("/rd/tmp/IMPRESION", 0, &e)) { snprintf(f, 120, "/rd/tmp/IMPRESION/%s", e.name); if (z_unlink(f)) break; } poll_status(); draw_prn(); draw_bar(); } }
/* calendario del reloj */
static int cy_, cm_;
static void draw_cal(void) { zwin *w = cal; g_clear(w, TH.panel1); g_frame(w, 0, 0, w->w, w->h, TH.acc); char b[48]; snprintf(b, 48, "%s %d", z_month(cm_), cy_); g_textb(w, 40, 10, b, 0xFFFFFF); g_text(w, 10, 10, "<", 0xFFFFFF); g_text(w, w->w - 18, 10, ">", 0xFFFFFF); static const char *D[] = {"lun", "mar", "mie", "jue", "vie", "sab", "dom"}; for (int i = 0; i < 7; i++) { char s[4]; strncpy0(s, _(D[i]), 3); g_text(w, 10 + i * 34, 36, s, 0x9CA3AF); } u32 t[6]; z_time(t); static const u8 dm[] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31}; int n = dm[cm_ - 1] + (cm_ == 2 && cy_ % 4 == 0), f = z_weekday(cy_, cm_, 1); for (int d = 1; d <= n; d++) { int c = f + d - 1, x = 10 + (c % 7) * 34, y = 58 + (c / 7) * 24; if (d == (int)t[3] && cm_ == (int)t[4] && cy_ == (int)t[5]) g_round(w, x - 4, y - 2, 28, 20, 4, TH.acc); snprintf(b, 8, "%2d", d); g_text(w, x, y, b, 0xFFFFFF); } zw_present(w); }
static void open_cal(void) { u32 t[6]; z_time(t); cy_ = t[5]; cm_ = t[4]; cal = zw_new("Calendario", si.scr_w - 252, TH.panel_top ? PH + 2 : (int)si.scr_h - PH - 210, 248, 206, WF_POPUP); draw_cal(); }
static void close_cal(void) { if (cal) { zw_close(cal); cal = 0; cal_closed = z_ms(); } }
/* menu Inicio: familias a la izquierda y, al pasar por encima, su subpersiana con los programas */
#define GW (112 + (S_ - 1) * 56)
#define GH (84 + (S_ - 1) * 16)
#define MW1 (230 * S_)
#define MW2 (TH.menu_grid ? 3 * GW + 8 : 250 * S_)
static int fsel = -1, mh_, mlast_x, fpend = -1; static u64 fpend_t;
static int menu_h(void) { return 42 + (z_nfams + 3) * MI + 14; }
static int fam_apps(int f, int *o) { int n = 0; for (int k = 0; k < nvis; k++) if (AP(vis[k])->fam == f) o[n++] = k; return n; }
/* con muchas apps instaladas una familia puede no caber de alto: entonces va en varias columnas */
static int sub_filas(void) { return MAX(1, (mh_ - 8) / (TH.menu_grid ? GH : MI)); }
static int sub_cols(int n) { int f = sub_filas(), c = TH.menu_grid ? (((n + f - 1) / f) + 2) / 3 : (n + f - 1) / f, m = MAX(1, ((int)si.scr_w - 8 - MW1) / MW2); return MAX(1, MIN(c, m)); }
/* si los de una familia no caben ni en todas las columnas, van por paginas: el ultimo hueco es MAS y pasa a la siguiente (o la rueda) */
#define MAS 1000
static int mpag; static int fam_pag(int f, int *o) { int n = fam_apps(f, o), c = sub_cols(n) * sub_filas() * (TH.menu_grid ? 3 : 1), m = c - 1; if (n <= c || m < 1) return n; int np = (n + m - 1) / m; mpag = (mpag + np) % np; memmove(o, o + MIN(mpag * m, n - m), m * sizeof *o); o[m] = MAS; return c; }
static int sub_y0(int f, int n) { int c = sub_cols(n), y = 42 + f * MI, h = TH.menu_grid ? (n + 3 * c - 1) / (3 * c) * GH : (c > 1 ? sub_filas() : n) * MI; return mh_ - 6 - h < 42 ? MAX(2, mh_ - 6 - h) : MIN(y, mh_ - 6 - h); }   /* si no cabe debajo del titulo, empieza mas arriba */
static int menu_at(int x, int y) { if (y < 42 && x < MW1) return -1; if (x < MW1) { int r = (y - 42) / MI; if (r < z_nfams) return r; int q = (y - 42 - z_nfams * MI - 8) / MI; if (y >= 42 + z_nfams * MI + 8 && q >= 0 && q < 3) return 100 + q; return -1; } if (fsel < 0) return -1; int o[100 + Z_WAPPS], n = fam_pag(fsel, o), y0 = sub_y0(fsel, n), k = sub_cols(n), i; if (TH.menu_grid) { int c = (x - MW1 - 4) / GW, r = (y - y0) / GH; if (y < y0 || c < 0 || c >= 3 * k) return -1; i = r * 3 * k + c; } else { if (y < y0) return -1; i = (y - y0) / MI; if (k > 1) { if (i >= sub_filas()) return -1; i += (x - MW1) / MW2 * sub_filas(); } } return i >= 0 && i < n ? 200 + o[i] : -1; }
static void draw_menu(void) { zwin *w = menu; g_clear(w, TH.panel1); g_frame(w, 0, 0, w->w, w->h, TH.acc); g_grad(w, 1, 1, w->w - 2, 38, TH.acc, TH.panel1); SIMBOLO(w, 8, 20, 28, TH.acc); g_textb(w, 42, 12, ZZ_NOMBRE, 0xFFFFFF); { const char *u = _(z_ninos() ? "Niños" : guest() ? "Invitado" : "Administrador"); int tw = g_textw(u); g_round(w, MW1 - tw - 22, 8, tw + 14, 24, 6, TH.panel2); g_text(w, MW1 - tw - 15, 12, u, 0xFFFFFF); }
    for (int f = 0; f < z_nfams; f++) { int y = 42 + f * MI; if (f == fsel) g_rect(w, 2, y, MW1 - 4, MI, TH.acc); else if (menu_hover == f) g_rect(w, 2, y, MW1 - 4, MI, TH.panel2); g_round(w, 12, y + 7, 14, 14, 3, z_famcol[f]); T_(w, 36, y + (MI - 16 * S_) / 2, _(z_fams[f]), 0xFFFFFF); g_text(w, MW1 - 20, y + (MI - 16) / 2, ">", 0xFFFFFF); }
    int sy = 42 + z_nfams * MI + 4; g_rect(w, 10, sy, MW1 - 20, 1, 0x4B5563); static const char *SY[] = {"Registro del sistema", "Reiniciar", "Apagar"}; for (int k = 0; k < 3; k++) { int y = sy + 4 + k * MI; if (menu_hover == 100 + k) g_rect(w, 2, y, MW1 - 4, MI, TH.acc); g_rect(w, 12, y + 7, 14, 14, 0x6B7280); T_(w, 36, y + (MI - 16 * S_) / 2, _(SY[k]), 0xFFFFFF); }
    if (fsel >= 0 && w->w > MW1) { g_rect(w, MW1, 1, 1, w->h - 2, TH.acc); int o[100 + Z_WAPPS], n = fam_pag(fsel, o), y0 = sub_y0(fsel, n), nc = sub_cols(n), nf = sub_filas(); if (!n) g_text(w, MW1 + 20, MAX(y0, 42) + 6, _("(vacío)"), 0x9CA3AF); static const zapp OTROS = {"Más...", "", 0x475569, "", 0}; for (int i = 0; i < n; i++) { const zapp *a = o[i] == MAS ? &OTROS : AP(vis[o[i]]); int hv = menu_hover == 200 + o[i]; if (TH.menu_grid) { int x = MW1 + 4 + (i % (3 * nc)) * GW, y = y0 + (i / (3 * nc)) * GH, cx = x + GW / 2; if (hv) g_round(w, x + 2, y + 2, GW - 4, GH - 4, 5, TH.acc); g_icono(w, cx - 19, y + 8, 38, a->bin, a->col); char t[16]; strncpy0(t, _(a->name), 14); int tw = g_textw(t) * S_; T_(w, cx - tw / 2, y + 54, t, 0xFFFFFF); } else { int X = MW1 + (nc > 1 ? i / nf * MW2 : 0), y = y0 + (nc > 1 ? i % nf : i) * MI; if (hv) g_rect(w, X + 2, y, MW2 - 4, MI, TH.acc); { int q = MIN(MI - 6, 20 * S_); g_icono(w, X + 19 - MIN(q, 24) / 2 - 1, y + (MI - q) / 2, q, a->bin, a->col); } zw_clip(w, X, y, MW2 - 4, MI); T_(w, X + 36 + (S_ - 1) * 14, y + (MI - 16 * S_) / 2, _(a->name), 0xFFFFFF); zw_noclip(w); } } }
    zw_present(w); }
static void close_menu(void) { if (menu) { zw_close(menu); menu = 0; menu_closed = z_ms(); menu_hover = -1; fsel = -1; draw_bar(); } }
static void open_menu(void) { mh_ = menu_h(); fsel = -1; fpend = -1; menu = zw_new("Inicio", 4, TH.panel_top ? PH + 2 : (int)si.scr_h - PH - mh_ - 2, MW1, mh_, WF_POPUP); draw_menu(); draw_bar(); }
static void set_fam(int f) { if (f == fsel) return; fsel = f; mpag = 0; int o[100 + Z_WAPPS], ww = f >= 0 ? MW1 + MW2 * sub_cols(fam_apps(f, o)) : MW1; if (menu->w != ww) zw_resized(menu, ww, mh_); draw_menu(); }
static void menu_act(int i) { if (i < 0) return; if (i < z_nfams) { set_fam(i); return; } if (i == 200 + MAS) { mpag++; draw_menu(); return; } close_menu(); if (i >= 200) launch(AP(vis[i - 200])->bin, 0); else if (i == 100) z_spawn("/rd/bin/editor", "--dmesg"); else if (i == 101) { if (ui_confirm("Reiniciar", "¿Reiniciar el equipo?")) { if (!z_firefox_fin(0)) { z_diag(); z_reboot(); } } } else if (ui_confirm("Apagar", "¿Apagar el equipo?")) { if (!z_firefox_fin(0)) { z_diag(); z_poweroff(); } } }
static void app_ctx(int k, int sx, int sy) { static const char *it[] = {"Abrir", "Abrir en ventana nueva", "Ocultar (desinstalar del menú)", "Desinstalar programas..."}, *is[] = {"Abrir", "Ocultar (desinstalar del menú)", "Desinstalar programas..."}; const char *b = AP(vis[k])->bin;
    if (!strncmp(b, "app:", 4)) { static const char *iw[] = {"Abrir", "Ajustar...", "Desinstalar..."}; char q[40]; int r = ui_menu(sx, sy, iw, guest() ? 1 : 3); if (r == 0) launch(b, 0); else if (r > 0) { snprintf(q, 40, "%s:%s", r == 1 ? "ajusta" : "quita", b + 4); launch("apps", q); } return; }
    int nv = z_admite_nueva(b), r = ui_menu(sx, sy, nv ? it : is, (guest() ? 2 : 3) + nv); if (nv && r == 1) { z_ventana_nueva(b, 0); return; } if (nv && r > 1) r--; if (r == 2) { launch("config", "programas"); return; } if (r == 0) launch(AP(vis[k])->bin, 0); else if (r == 1) { z_set_hidden(AP(vis[k])->bin, 1); visible(); draw_bg(); z_log("[prueba] icono oculto"); } }
/* boton derecho en el titulo de una ventana (lo manda el gestor de ventanas) o en su boton de la barra (sy -1: pegado a ella) */
static void win_ctx(int id, int sx, int sy) {
    wlist(); zwininfo *v = 0; for (int i = 0; i < ntodas; i++) if ((int)todas[i].id == id) v = &todas[i]; if (!v) return; char bin[40] = ""; zproc p[64]; int n = z_procs(p, 64); for (int i = 0; i < n; i++) if (p[i].pid == v->pid) strncpy0(bin, p[i].name, 40);
    static char mv[4][48]; const char *it[12]; int op[12], k = 0, st = v->state, d = esc_n < 0 ? -1 : WS_ESC(st); enum { NUEVA = 10, MINI, MAXI, FIJA, CIERRA };
    if (v->pid != 1 && z_admite_nueva(bin)) { it[k] = "Abrir en ventana nueva"; op[k++] = NUEVA; }
    it[k] = st & 1 ? "Mostrar la ventana" : "Minimizar"; op[k++] = MINI; if (!(st & 5)) { it[k] = st & 2 ? "Restaurar el tamaño" : "Maximizar"; op[k++] = MAXI; }
    if (d >= 0 && v->pid != 1) { for (int i = 0; i < 4; i++) if (i != d || (st & WS_FIJA)) { snprintf(mv[i], 48, _("Llevar al escritorio %d"), i + 1); it[k] = mv[i]; op[k++] = i; } it[k] = st & WS_FIJA ? "Ver solo en este escritorio" : "Ver en todos los escritorios"; op[k++] = FIJA; }
    it[k] = "Cerrar"; op[k++] = CIERRA; int r = ui_menu(sx, sy < 0 ? pop_y(k * 26 + 4) : sy, it, k); if (r < 0) { draw_bar(); return; } char m[96]; snprintf(m, 96, "[prueba] ventana de %s: menu %d", bin, op[r]); z_log(m);
    if (op[r] < 4) { if (st & WS_FIJA) zw_op(id, 12, 0, 0); zw_op(id, 11, op[r], 0); } else if (op[r] == NUEVA) z_ventana_nueva(bin, 0); else if (op[r] == MINI) zw_op(id, st & 1 ? 1 : 2, 0, 0); else if (op[r] == MAXI) zw_op(id, 4, 0, 0); else if (op[r] == FIJA) zw_op(id, 12, !(st & WS_FIJA), 0); else zw_op(id, 5, 0, 0);
    draw_bar(); }
static void desk_path(int k, char *o) { snprintf(o, 160, "%s/%s", DESK, DE[k].name); }
static void new_folder(void) { char n[64] = ""; if (!ui_prompt("Nueva carpeta", "Nombre:", n, 60) || !n[0]) return; char p[160]; snprintf(p, 160, "%s/%s", DESK, n); int e = z_mkdir(p); z_sync(); if (e) { ui_confirm("Error", z_errstr(e)); return; } char m[200]; snprintf(m, 200, "[prueba] carpeta creada en el escritorio: %s", n); z_log(m); desk_scan(); a_la_vista(); draw_bg(); }
static void new_doc(void) { char n[64] = ""; if (!ui_prompt("Nuevo documento de texto", "Nombre:", n, 56) || !n[0]) return; if (!z_ends(n, ".txt")) strcat(n, ".txt"); char p[160]; snprintf(p, 160, "%s/%s", DESK, n); int f = z_open(p, O_WRITE | O_CREATE); if (f >= 0) z_close(f); z_sync(); desk_scan(); a_la_vista(); draw_bg(); }
static void desk_ctx(int k, int sx, int sy) {
    char p[160]; desk_path(k, p); int dir = DE[k].dir; static const char *it[] = {"Abrir", "Abrir con...", "Renombrar", "Mover a la papelera", "Copiar", "Cortar"}, *id[] = {"Abrir", "Renombrar", "Mover a la papelera", "Copiar", "Cortar"}; int r = dir ? ui_menu(sx, sy, id, 5) : ui_menu(sx, sy, it, 6); if (!dir && r > 0) { if (r == 1) { z_abrir_con(p, sx + 30, sy + 26); return; } r--; }
    if (r == 3 || r == 4) { char c[200]; int l = snprintf(c, 200, "ZFILES1 %c\n%s\n", r == 4 ? 'X' : 'C', p); z_clip_set(c, l); return; } if (r == 0) z_open_path(p); else if (r == 1) { char n[64]; strncpy0(n, DE[k].name, 64); if (ui_prompt("Renombrar", "Nuevo nombre:", n, 60) && n[0]) { char q[160]; snprintf(q, 160, "%s/%s", DESK, n); z_rename(p, q); z_sync(); } } else if (r == 2) { z_trash(p); z_sync(); } desk_scan(); draw_bg(); }
static void tick_clock(void) { u32 t[6]; z_time(t); static u32 hora = 99; if (t[2] != hora) { z_reloj(); z_time(t); hora = t[2]; }   /* cada hora, por si cambia la de verano */
    char a[24], b[40], n[48]; z_fmt_time(t, h24, secs, a, 24); z_fmt_date(t, dfmt, b, 40); if (b[0]) snprintf(n, 48, "%s  %s", a, b); else strcpy(n, a); if (strcmp(n, clk)) { strcpy(clk, n); draw_bar(); } }
static void make_bar(void) { if (bar) zw_close(bar); bar = zw_new("Panel", 0, bar_y(), si.scr_w, PH, WF_PANEL); int k = zw_op(bar->id, 20, 2, 0); osk_ok = k >= 0; osk_shown = k > 0; }
static void power_cfg(void);
static void reload(void) { power_cfg(); z_theme_get(&TH); visible(); desk_scan(); load_wall(); load_clock(); close_menu(); close_cal(); make_bar(); clk[0] = 0; tick_clock(); draw_bg(); draw_bar(); }
/* la hora de Internet (el programa "hora", si se ha pedido): al haber red, dos veces al dia; si falla, cada vez mas tarde. Y la zona, si las redes WiFi dicen que
   se esta en otro pais */
static void hora_tick(u64 now) {
    static u64 pr, zt; static int esp = 5, va; if (now >= zt) { zt = now + 60000; int z = z_zona_auto(); if (z >= 0) { char n[120]; z_zona_nombre(z, n, 120); snprintf(toast, 160, _("Zona horaria: %s"), n); toast_until = now + 8000; tick_clock(); draw_bar(); char lg[160]; snprintf(lg, 160, "[prueba] zona automatica: %s", z_zona_dato(z, 0)); z_log(lg); } }
    if (va && now >= pr) { va = 0; long n; char *b = z_readfile("/rd/tmp/HORA.TXT", &n); if (b && b[0] == '0') { pr = now + 12 * 3600000UL; esp = 5; } else { pr = now + esp * 60000UL; esp = MIN(esp * 2, 60); } free(b); tick_clock(); return; }
    if (now < pr) return; pr = now + 3000; if (!hora_red) return; znet ni; if (z_netinfo(&ni) || !ni.up || !ni.ip || !ni.dns) return;
    zrule r[256]; int n = z_guard(1, r, 256), pol = 0; for (int i = 0; i < n; i++) if (!strcmp(r[i].name, "hora")) pol = r[i].pol; if (!pol) z_guard(0, "hora", 1); z_unlink("/rd/tmp/HORA.TXT"); launch("hora", ""); va = 1; pr = now + 25000; }
static void set_lang(int l) { ztheme t; z_theme_get(&t); t.lang = l; z_theme_set(&t); z_cfg_set("idioma", l); char m[40]; snprintf(m, 40, "[prueba] idioma %d", l); z_log(m); }
/* ventanas de los programas (las del escritorio son del proceso 1): cuantas hay y pedirles que se cierren (EV_CLOSE con how) */
static int apps_open(void) { zwininfo w[64]; int n = zw_list(w, 64), c = 0; for (int i = 0; i < n; i++) c += w[i].pid != 1; return c; }
static int apps_close(int how) { zwininfo w[64]; int n = zw_list(w, 64), c = 0; for (int i = 0; i < n; i++) if (w[i].pid != 1) { zw_op(w[i].id, 5, how, 0); c++; } return c; }
/* ===== Sesiones: pantalla de inicio, PIN de 4 cifras, bloqueo e invitado ===== */
static zwin *lk; static int lst, unlocking, lsel, lfoc2; /* lsel: 0 administrador, 1 invitado (teclado); lfoc2: boton secundario con Tab */ static char pin[5], pin1[5], pin_old[5], lmsg[96]; static u64 lwait_t, lk_open_t, off_at, off_t0; static int lfails;   /* off_at: tercer PIN incorrecto, se apaga en ese momento */
enum { L_PICK, L_PIN, L_NEW1, L_NEW2, L_WAIT, L_OLD, L_CHG1, L_CHG2, L_CONT, L_CARA };
static int pin_state(void) { return lst == L_PIN || lst == L_NEW1 || lst == L_NEW2 || lst == L_OLD || lst == L_CHG1 || lst == L_CHG2; }
static void ctext(zwin *w, int cx, int y, const char *s, u32 c, int sc) { int tw = g_textw(s) * sc; if (sc > 1) g_text2(w, cx - tw / 2, y, s, c, sc); else g_text(w, cx - tw / 2, y, s, c); }
static void lbtn(zwin *w, int x, int y, int bw, int bh, const char *s, u32 bgc) { g_round(w, x, y, bw, bh, 8, bgc); ctext(w, x + bw / 2, y + bh / 2 - 8, s, 0xFFFFFF, 1); }
#define LCX ((int)lk->w / 2)
#define LCY ((int)lk->h / 2)
/* ===== Entrar con la cara =====
   Un atajo para el administrador: el PIN vale siempre. La camara y la descripcion de la cara van en rust/escritorio/cara.rs; la ficha la
   guarda y la compara el nucleo. Se mira al arrancar y al volver del salvapantallas; si se bloquea a mano, cuando se toca algo */
#if defined(__x86_64__)
int ru_cara_abre(int alta); void ru_cara_cierra(void); int ru_cara_mira(u64 ms); const u8 *ru_cara_rasgos(long *n); int ru_cara_apunta(u64 ms); const u8 *ru_cara_apuntadas(long *n); int ru_cara_faltan(void); int ru_cara_datos(void);
int ru_cara_dibuja(u32 *px, int w, int h, int x, int y, int a, int b, u32 color);
#else
static int ru_cara_abre(int alta) { return -1; } static void ru_cara_cierra(void) { } static int ru_cara_mira(u64 ms) { return -1; } static const u8 *ru_cara_rasgos(long *n) { return 0; } static int ru_cara_apunta(u64 ms) { return 1; } static const u8 *ru_cara_apuntadas(long *n) { return 0; }
static int ru_cara_faltan(void) { return 1; } static int ru_cara_datos(void) { return 0; } static int ru_cara_dibuja(u32 *px, int w, int h, int x, int y, int a, int b, u32 color) { return 0; }
#endif
static int lsmall(void);
enum { CR_NO, CR_ENTRA, CR_ALTA, CR_PRUEBA };   /* para que esta encendida la camara */
#define CR_T 25000                              /* al entrar, lo que se mira antes de apagarla */
static int cr, cr_pide, cr_vez, cr_n, cr_caras, cr_mejor, cr_fin, cr_gris; static u64 cr_t0, cr_desde; static char cr_msg[2][96];   /* cr_vez: ya se ha mirado esta vez; cr_desde: no antes de esto, y al tocar algo */
static void cr_di(const char *a, const char *b) { strncpy0(cr_msg[0], _(a), 96); strncpy0(cr_msg[1], _(b), 96); }
static void cr_para(void) { if (cr) ru_cara_cierra(); cr = CR_NO; }
static void cr_ve(int que) { cr_para(); cr_fin = cr_n = cr_caras = cr_mejor = 0; cr_vez = 1; cr_t0 = z_ms(); int r = ru_cara_abre(que == CR_ALTA); if (!r) { cr = que; cr_di("Mira a la cámara", ""); }
    else { cr_di(r == -1 ? "No hay ninguna cámara" : r == -2 ? "Otro programa está usando la cámara" : "La cámara no contesta", que == CR_ENTRA ? "Escribe tu PIN" : ""); char b[80]; snprintf(b, 80, "[zz] cara: la camara no se enciende (%d)", r); z_log(b); } }
/* en la pantalla de inicio o la de bloqueo: se enciende sola si hay una cara registrada */
static void cr_tal_vez(int tocado) { if (cr || cr_vez || (lst != L_PICK && lst != L_PIN) || lsmall() || off_at) return; if (cr_desde && (!tocado || z_ms() < cr_desde)) return; int st = sess(); if ((st & 7) == 2 || (st & 96) != 32) return; cr_ve(CR_ENTRA); }
#define CR_W 288
#define CR_H 268
/* a la derecha; si la pantalla es estrecha no cabe lo que se ve, y solo se dice */
static int cr_rect(int *x, int *y) { *x = LCX + 266; *y = LCY - 134; return *x + CR_W + 8 <= (int)lk->w; }
static void draw_cara(zwin *w) {
    if (lst != L_PICK && lst != L_PIN) return; if (!cr && !cr_msg[0][0]) return; int x, y, si = cr_rect(&x, &y); if (!si) { x = LCX - CR_W / 2; y = LCY + 246; if (y + 24 > (int)lk->h) return; g_round(w, x, y, CR_W, 24, 8, TH.panel1); ctext(w, LCX, y + 4, cr_msg[0], 0xE5E7EB, 1); return; }
    g_round(w, x, y, CR_W, CR_H, 14, TH.panel1); if (!cr || !ru_cara_dibuja(w->px, w->w, w->h, x + 16, y + 16, 256, 192, 0x67E8F9)) { g_rect(w, x + 16, y + 16, 256, 192, 0x111827); g_circle(w, x + 144, y + 112, 46, 0x475569, 0); g_circle(w, x + 128, y + 100, 5, 0x475569, 1); g_circle(w, x + 160, y + 100, 5, 0x475569, 1); g_rect(w, x + 128, y + 130, 33, 3, 0x475569); }
    ctext(w, x + CR_W / 2, y + 216, cr_msg[0], 0xFFFFFF, 1); ctext(w, x + CR_W / 2, y + 240, cr_msg[1], 0x9CA3AF, 1);
}
/* registrar o probar: una ventana con lo que se ve y un ovalo donde ponerse */
static int raiz(int q) { int r = 0; while ((r + 1) * (r + 1) <= q) r++; return r; }
static void ovalo(zwin *w, int cx, int cy, int a, int b, u32 c) {   /* a puntos: los lados por filas, y arriba y abajo por columnas */
    for (int k = -b * 4 / 5; k <= b * 4 / 5; k += 7) { int d = raiz(b * b - k * k) * a / b; g_rect(w, cx - d - 1, cy + k, 3, 3, c); g_rect(w, cx + d - 1, cy + k, 3, 3, c); }
    for (int k = -a * 3 / 5 + 6; k < a * 3 / 5; k += 7) { int d = raiz(a * a - k * k) * b / a; g_rect(w, cx + k, cy - d - 1, 3, 3, c); g_rect(w, cx + k, cy + d - 1, 3, 3, c); } }
static void draw_alta(zwin *w) { int cx = LCX, cy = LCY; g_round(w, cx - 290, cy - 280, 580, 560, 14, TH.panel1); ctext(w, cx, cy - 264, _(cr_pide == 2 ? "Probar la cara" : "Registrar tu cara"), 0xFFFFFF, 1);
    if (!cr || !ru_cara_dibuja(w->px, w->w, w->h, cx - 240, cy - 236, 480, 360, 0x67E8F9)) g_rect(w, cx - 240, cy - 236, 480, 360, 0x111827); else ovalo(w, cx, cy - 56, 108, 140, 0xE5E7EB);
    if (cr_pide == 1) { g_round(w, cx - 240, cy + 134, 480, 10, 5, TH.inact); if (cr_n) g_round(w, cx - 240, cy + 134, MAX(10, 480 * cr_n / ru_cara_faltan()), 10, 5, 0x34D399); }
    ctext(w, cx, cy + 156, cr_msg[0], cr_gris ? 0xCBD5E1 : 0xFFFFFF, 1); ctext(w, cx, cy + 180, cr_msg[1], 0x9CA3AF, 1); lbtn(w, cx - 90, cy + 220, 180, 40, _(cr_fin ? "Aceptar" : cr_pide == 2 ? "Cerrar" : "Cancelar"), cr_fin ? TH.acc : TH.panel2); }
static const char *ltitle(void) { switch (lst) { case L_PIN: return unlocking ? "Pantalla bloqueada: introduce tu PIN" : "Introduce tu PIN"; case L_NEW1: return "Crea un PIN de 4 cifras para el administrador"; case L_NEW2: case L_CHG2: return "Repite el PIN"; case L_OLD: return cr_pide ? "Tu PIN, para registrar la cara" : "PIN actual"; case L_CHG1: return "PIN nuevo"; } return ""; }
static const char *lsecond(void) { return lst == L_NEW1 || lst == L_NEW2 ? "Ahora no" : lst >= L_OLD && lst <= L_CHG2 ? "Cancelar" : 0; }
/* pantalla pequena (la de 3,5" de la Raspberry Pi, 480x320): todo en una sola pagina, sin el reloj grande */
static int lsmall(void) { return lk->h < 600; }
static int lsmall_scr(void) { return si.scr_h < 600; }
static void card_xy(int k, int *x, int *y, int *sz) { if (lsmall()) { *sz = 190; *x = LCX - 200 + k * 210; *y = 46; } else { *sz = 200; *x = LCX - 220 + k * 240; *y = LCY - 100; } }
static void kp_rect(int i, int *x, int *y, int *bw, int *bh) { int r = i / 3, c = i % 3; if (lsmall()) { *bw = 64; *bh = 50; *x = (int)lk->w - 232 + c * 72; *y = 46 + r * 56; } else { *bw = 72; *bh = 56; *x = LCX - 120 + c * 84; *y = LCY - 100 + r * 68; } }
static int pin_cx(void) { return lsmall() ? ((int)lk->w - 232) / 2 + 4 : LCX; }
static void sb_rect(int *x, int *y) { if (lsmall()) { *x = pin_cx() - 90; *y = 210; } else { *x = LCX - 90; *y = LCY + 186; } }
/* pantalla de inicio (sin sesion): idioma en la esquina de arriba a la izquierda y apagar en la de la derecha, para que
   quien no sepa espanol pueda leerla en ingles o en aleman desde el primer momento (y al reves). En la de 3,5" van abajo. */
static int lfirst(void) { return !unlocking && lst < L_OLD; }
static void lang_rect(int i, int *x, int *y) { if (lsmall()) { *x = 14 + i * 100; *y = lk->h - 44; } else { *x = 20 + i * 104; *y = 20; } }   /* 96 x 32 */
static void off_rect(int *x, int *y) { *x = lk->w - (lsmall() ? 14 : 20) - 136; *y = lsmall() ? lk->h - 44 : 20; }                         /* 136 x 32 */
static void draw_corners(zwin *w) {
    static const char *LN[L_N] = {"Español", "English", "Deutsch"}; int x, y; char nm[12];   /* cada idioma en su propio idioma: copiado fuera de las constantes, g_text no lo traduce */
    for (int i = 0; i < L_N; i++) { lang_rect(i, &x, &y); strcpy(nm, LN[i]); if (lst == L_PICK && lsel == 2 && TH.lang == i) g_round(w, x - 3, y - 3, 102, 38, 10, 0xFFFFFF); g_round(w, x, y, 96, 32, 8, TH.lang == i ? TH.acc : TH.panel1); ctext(w, x + 48, y + 8, nm, TH.lang == i ? 0xFFFFFF : 0xCBD5E1, 1); }
    off_rect(&x, &y); u32 c = 0x991B1B; if (lst == L_PICK && lsel == 3) g_round(w, x - 3, y - 3, 142, 38, 10, 0xFFFFFF); g_round(w, x, y, 136, 32, 8, c);
    int ix = x + 20, iy = y + 16; g_circle(w, ix, iy, 8, 0xFFFFFF, 0); g_circle(w, ix, iy, 7, 0xFFFFFF, 0); g_rect(w, ix - 4, iy - 10, 9, 7, c); g_rect(w, ix - 1, iy - 11, 3, 10, 0xFFFFFF);   /* simbolo de apagar */
    g_text(w, x + 38, y + 8, _("Apagar"), 0xFFFFFF); }
/* Esperando la memoria con la que se ha arrancado, que es donde estan el PIN y los archivos. Sigue probando siempre; a los 10 s deja entrar sin ella,
   avisando de lo que se pierde, y ensena lo ultimo que ha dicho el nucleo de los USB: sin la memoria no hay donde guardar DIAGNOST.TXT, y una foto de
   la pantalla vale lo mismo */
static int sin_mem, saved_diag; static u64 mem_t;   /* se ha entrado sin la memoria; cuando ha aparecido */
static u64 calla;   /* el PIN que se pide de repente no hace caso del teclado hasta que lleva un segundo quieto: lo que se estaba escribiendo contaria como PIN equivocados, y a los tres se apaga */
static int wait_larga(void) { return z_ms() - lwait_t >= 10000; }
static void wait_rect(int *x, int *y) { *x = LCX - 130; *y = lsmall() ? (int)lk->h - 100 : LCY - 60; }   /* 260 x 40 */
static void draw_wait(zwin *w) {
    int cx = LCX, sm = lsmall(), g = wait_larga(), a = MIN((int)w->w - 20, 660), y = sm ? (int)w->h - 190 : LCY - 180; g_round(w, cx - a / 2, y, a, g ? 180 : 100, 14, TH.panel1);
    ctext(w, cx, y + (g ? 24 : 42), _(g ? "No se ha podido abrir la memoria del sistema" : "Esperando la memoria del sistema..."), 0xFFFFFF, 1); static u64 dicho; if (!g) return;
    if (dicho != lwait_t) { dicho = lwait_t; z_log("[zz] sesion: la memoria del sistema tarda"); }
    ctext(w, cx, y + 52, _("Se sigue probando. Si no aparece, sácala y vuelve a ponerla."), 0xCBD5E1, 1); if (!sm) ctext(w, cx, y + 78, _("Si entras sin ella, lo que hagas se perderá al apagar."), 0xFCD34D, 1);
    int bx, by; wait_rect(&bx, &by); lbtn(w, bx, by, 260, 40, _("Entrar sin la memoria"), TH.panel2); if (sm) return;
    int y0 = LCY + 24, cab = MIN(((int)w->h - y0 - 48) / 16, 24), an = MIN((int)w->w - 40, 1240); if (cab < 4) return; char *b = malloc(65600); if (!b) return; int n = z_dmesg(b, 65536); b[MAX(n, 0)] = 0;
    static const char *const Q[] = {"usb", "ehci", "ohci", "uhci", "xhci", "disco", "vfs", "fat", "timer"}; const char *l[24]; int k = 0;
    for (char *p = b; *p;) { char *f = strchr(p, '\n'); if (f) *f = 0; int si = 0; for (unsigned i = 0; i < sizeof Q / sizeof *Q; i++) si |= !strncmp(p, Q[i], strlen(Q[i])); if (si && strncmp(p, "usb:   ", 7)) { for (int i = 0; i < k; i++) if (!strncmp(l[i], p, 28)) { memmove(l + i, l + i + 1, (k - 1 - i) * sizeof *l); k--; break; }   /* lo que se repite, solo la ultima vez */ if (k == cab) { memmove(l, l + 1, (k - 1) * sizeof *l); k--; } l[k++] = p; } if (!f) break; p = f + 1; }
    g_round(w, cx - an / 2, y0, an, k * 16 + 40, 10, 0x0B1220); g_text(w, cx - an / 2 + 12, y0 + 8, _("Lo que dice el sistema (una foto de esto sirve de diagnóstico):"), 0x9CA3AF);
    for (int i = 0; i < k; i++) { char t[160]; int m = MIN((an - 24) / 8, 159); snprintf(t, m + 1, "%s", l[i]); char *cr = strchr(t, '\r'); if (cr) *cr = 0; g_text(w, cx - an / 2 + 12, y0 + 30 + i * 16, t, 0xE5E7EB); }
    free(b); }
static void lock_poweroff(const char *why) { char fd[16]; z_log(why); if (z_falta(fd)) z_no_esperar();   /* ya se ha pedido apagar: no hay a que esperar */
    z_firefox_fin(1); z_diag(); z_sync(); z_poweroff(); }
/* recien arrancado, la memoria tarda un par de segundos en aparecer: hasta entonces no se sabe el idioma, y se espera (4 s como mucho) con el reloj solo */
static u64 lk_t0; static int lk_espera(void) { return lk && lst == L_PICK && !cfg_ya && z_ms() - lk_t0 < 4000; }
static void draw_lock(void) {
    zwin *w = lk; int cx = LCX, cy = LCY, sm = lsmall(); if (wall) draw_wall(w); else if (TH.motif && !sm) draw_motif(w, TH.panel_top ? 0 : PH); else g_grad(w, 0, 0, w->w, w->h, TH.d1, TH.d2);
    u32 t[6]; z_time(t); char a[24], b[40]; z_fmt_time(t, h24, 0, a, 24); z_fmt_date(t, 1, b, 40);
    if ((!sm || lst == L_WAIT) && lst != L_CARA) { ctext(w, cx + 2, 42, a, 0, 4); ctext(w, cx, 40, a, 0xFFFFFF, 4); ctext(w, cx + 1, 111, b, 0, 1); ctext(w, cx, 110, b, 0xE5E7EB, 1); }
    if (!lk_t0) lk_t0 = z_ms(); if (lk_espera()) { zw_present(w); return; }
    if (lst == L_PICK || lst == L_CONT) {
        if (sm) { g_round(w, 6, 6, w->w - 12, w->h - 12, 14, TH.panel1); ctext(w, cx, 18, _(lst == L_PICK ? "¿Quién va a usar el equipo?" : "Pantalla bloqueada"), 0xFFFFFF, 1); }
        else { g_round(w, cx - 250, cy - 170, 500, 330, 14, TH.panel1); ctext(w, cx, cy - 145, _(lst == L_PICK ? "¿Quién va a usar el equipo?" : "Pantalla bloqueada"), 0xFFFFFF, 1); if (lst == L_PICK) ctext(w, cx, cy + 130, _("Flechas o Tab para elegir, Intro para entrar"), 0x9CA3AF, 1); }
        if (lst == L_CONT) { lbtn(w, cx - 100, cy - 40, 200, 80, _("Continuar"), TH.acc); }
        else for (int k = 0; k < 2; k++) { int x, y, cs, st = sess(), nn = st & 128; card_xy(k, &x, &y, &cs); if (k == lsel) g_round(w, x - 5, y - 5, cs + 10, cs + 10, 15, 0xFFFFFF); g_round(w, x, y, cs, cs, 12, k ? nn ? 0xB45309 : TH.panel2 : TH.acc);
            if (k && nn) { int fx = x + 100, fy = y + 70; u32 ic = 0xB45309; g_circle(w, fx, fy, 40, 0xFEF3C7, 1); g_circle(w, fx - 14, fy - 10, 5, ic, 1); g_circle(w, fx + 14, fy - 10, 5, ic, 1); for (int i = -18; i <= 18; i++) { int q = 18 - i * i / 24; g_rect(w, fx + i, fy + q - 2, 2, 4, ic); } }   /* una cara que sonrie */
            else { u32 ic = k ? TH.panel2 : TH.acc; g_circle(w, x + 100, y + 70, 40, 0xFFFFFF, 1); g_circle(w, x + 100, y + 58, 14, ic, 1); g_round(w, x + 78, y + 76, 44, 22, 10, ic); if (!k) { g_circle(w, x + 128, y + 96, 11, TH.ui_acc2, 1); g_text(w, x + 125, y + 89, "*", 0xFFFFFF); } }
            ctext(w, x + 100, y + 128, _(k ? nn ? "Niños" : "Invitado" : "Administrador"), 0xFFFFFF, 1); ctext(w, x + 100, y + 154, _(k ? nn ? "Escuela, juegos y webs" : "Se borra al salir" : (st & 16) && !(st & 8) ? "Sin PIN" : "Con PIN"), 0xCBD5E1, 1); }
    } else if (lst == L_CARA) draw_alta(w);
    else if (lst == L_WAIT) draw_wait(w);
    else {
        int pcx = pin_cx(), dy = sm ? 100 : cy - 150, my = sm ? 150 : cy + 166;
        if (sm) { g_round(w, 6, 6, w->w - 12, w->h - 12, 14, TH.panel1); ctext(w, cx, 18, _(ltitle()), 0xFFFFFF, 1); }
        else { g_round(w, cx - 200, cy - 230, 400, 470, 14, TH.panel1); ctext(w, cx, cy - 205, _(ltitle()), 0xFFFFFF, 1); }
        for (int i = 0; i < 4; i++) g_circle(w, pcx - 54 + i * 36, dy, 10, 0xFFFFFF, i < (int)strlen(pin));
        static const char *KP[12] = {"1", "2", "3", "4", "5", "6", "7", "8", "9", "Borrar", "0", "Volver"};
        for (int i = 0; i < 12; i++) { int bx, by, bw, bh; kp_rect(i, &bx, &by, &bw, &bh); if (i == 11 && (unlocking && lst == L_PIN)) continue; lbtn(w, bx, by, bw, bh, i == 9 || i == 11 ? _(KP[i]) : KP[i], i == 9 || i == 11 ? TH.panel2 : TH.inact); }
        if (lmsg[0]) ctext(w, pcx, my, lmsg, 0xFCA5A5, 1);
        const char *s2 = lsecond(); if (s2) { int sx, sy; sb_rect(&sx, &sy); if (lfoc2) g_round(w, sx - 4, sy - 4, 188, 44, 10, 0xFFFFFF); lbtn(w, sx, sy, 180, 36, _(s2), TH.panel2); }
    }
    if (lst == L_PICK || lst == L_PIN) draw_cara(w);
    if (lfirst() && !off_at) draw_corners(w);
    if (boff) { char b[160]; int left = (int)((BOFF_T1 - (long)MIN(z_ms() - boff_t0, (u64)BOFF_T1) + 999) / 1000); int bh = unlocking ? 52 : 34, y = sm ? 4 : (int)w->h - bh - 24;
        g_round(w, 8, y, w->w - 16, bh, 10, 0xB91C1C); snprintf(b, 160, _("Batería al %d %%: el equipo se apagará en %d s. Conecta el cargador."), boff_lvl, boff == 1 ? left : 0); ctext(w, cx, y + 9, b, 0xFFFFFF, 1);
        if (unlocking) ctext(w, cx, y + 28, _("Desbloquea para guardar tus cambios."), 0xFECACA, 1); }
    zw_present(w);
}
/* Red local: su servicio corre durante la sesion del administrador (con la del invitado no, sus datos son otros) */
static void red_stop(void) { zproc p[64]; int n = z_procs(p, 64); for (int i = 0; i < n; i++) if (!strcmp(p[i].name, "redlocal") || !strcmp(p[i].name, "remoto")) z_kill(p[i].pid); }   /* al salir: tambien el escritorio remoto */
/* iPhone enchufado (el nucleo ve su usbmux): /rd/bin/iphone lo empareja y abre la sesion para que comparta Internet */
static void iphone_tick(void) { static long visto; long g = z_imux(0, 0, 0, 0); if (g <= 0 || g == visto || guest() || lk) return; zproc p[64]; int n = z_procs(p, 64); for (int i = 0; i < n; i++) if (!strcmp(p[i].name, "iphone")) return;   /* el de la conexion anterior aun no ha visto el cambio: se prueba en la siguiente vuelta */
    visto = g; z_spawn("/rd/bin/iphone", 0); }
static void red_start(void) { if (guest()) return; zproc p[64]; int n = z_procs(p, 64); for (int i = 0; i < n; i++) if (!strcmp(p[i].name, "redlocal")) return; z_spawn("/rd/bin/redlocal", "--servicio"); }
/* escritorio remoto: si esta activado, su servicio (si ya hay uno en marcha, el nuevo se va solo) */
static void remoto_start(void) { if (!guest() && z_cfg_get("remoto_activo", 0)) z_spawn("/rd/bin/remoto", "--servicio"); }
/* guardia: un programa sin permiso quiere salir a Internet, o encender la camara o el microfono; el nucleo espera la respuesta (60 s como mucho) */
static void guard_ask(void) { zask q; memset(&q, 0, sizeof q); if (z_guard(3, &q, 0) != 1) return; char dest[80], b[200]; int ap = !strncmp(q.name, "cam:", 4) ? 1 : !strncmp(q.name, "mic:", 4) ? 2 : 0; if (ap) strncpy0(dest, ap == 1 ? _("Cámara") : _("Micrófono"), 80); else if (q.host[0]) strncpy0(dest, q.host, 80); else { char ip[20]; z_fmt_ip(q.ip, ip); if (q.port) snprintf(dest, 80, "%s:%u", ip, q.port); else snprintf(dest, 80, "%s", ip); }
    char lg[160]; snprintf(lg, 160, "[prueba] guardia pregunta: %s -> %s", q.name, dest); z_log(lg);
    int w = 560, h = 210; zwin *d = zw_new(ap == 1 ? "Permiso de cámara" : ap ? "Permiso de micrófono" : "Permiso de Internet", (si.scr_w - w) / 2, (si.scr_h - h) / 2, w, h, WF_DECOR); if (!d) { z_guard(4, (void *)(long)q.id, 3); return; }
    int r = 0; u64 t0 = z_ms(); zevent e; static const char *B[] = {"Permitir siempre", "Solo esta vez", "Bloquear"}; int bx[3], bw[3], x = w - 16; for (int i = 2; i >= 0; i--) { bw[i] = g_textw(_(B[i])) + 26; x -= bw[i]; bx[i] = x; x -= 8; }
    while (!r && z_ms() - t0 < 58000) { g_clear(d, UI_BG); snprintf(b, 200, ap == 1 ? _("%s quiere verte con la cámara:") : ap ? _("%s quiere oírte con el micrófono:") : _("%s quiere conectarse a Internet:"), z_app_name(q.name + (ap ? 4 : 0))); g_textb(d, 20, 20, b, UI_TEXT); g_text2(d, 20, 50, dest, UI_ACC, 2);
        g_text(d, 20, 96, _("Si no lo esperabas, bloquéalo."), UI_MUTED); g_text(d, 20, 114, _("Lo puedes cambiar en Configuración, Conexiones."), UI_MUTED);
        for (int i = 0; i < 3; i++) ui_button(d, bx[i], h - 50, bw[i], 32, B[i], i == 1 ? 2 : 0); zw_present(d);
        if (!z_event(&e, 500)) { zwininfo v[64], *m = 0; int n = zw_list(v, 64), tap = 0; for (int i = 0; i < n; i++) { if (v[i].id == (u32)d->id) m = &v[i]; else if (m && !(v[i].state & (1 | WS_OTRO)) && v[i].x <= m->x && v[i].y <= m->y && v[i].x + v[i].w >= m->x + m->w && v[i].y + v[i].h >= m->y + m->h) tap = 1; } if (tap) zw_op(d->id, 1, 0, 0); continue; }   /* la ha tapado otra ventana: arriba otra vez */
        if (e.win != (u32)d->id) continue; if (e.type == EV_CLOSE || (e.type == EV_KEY && e.ch == 27)) r = 3;
        else if (e.type == EV_DOWN && e.y >= h - 50 && e.y < h - 18) for (int i = 0; i < 3; i++) if (e.x >= bx[i] && e.x < bx[i] + bw[i]) r = i == 0 ? 2 : i == 1 ? 1 : 4; }
    zw_close(d); if (!r) r = 3; z_guard(4, (void *)(long)q.id, r); if (r == 2 || r == 4) z_rules_save(); snprintf(lg, 160, "[prueba] guardia respuesta %d", r); z_log(lg); }
/* datos cifrados: se pide la frase al entrar el administrador (el invitado no usa los datos de la memoria) */
static void crypt_unlock(void) { int st = z_crypt(0, 0); if (!(st & 1) || (st & 2) || guest()) return; char p[200]; z_log("[prueba] cifrado pide la frase");
    for (int tries = 0; ; tries++) { if (!z_pass_dialog("Abrir tus datos", tries ? "Frase incorrecta. Vuelve a escribirla:" : "Tus datos están cifrados. Frase de paso:", p, 190)) { z_log("[prueba] cifrado sin abrir"); break; }
        long r = z_crypt(1, p); memset(p, 0, sizeof p); if (!r) { z_log("[prueba] cifrado abierto"); cfg_load(); reload(); break; } } }
static void lock_done(void) { cr_para(); cr_pide = 0; memset(pin_old, 0, sizeof pin_old); zw_close(lk); lk = 0; unlocking = 0; cfg_load(); reload(); z_log("[zz] sesion: escritorio"); crypt_unlock(); z_recover_tmp("/sys", 6); z_rules_load(); red_start(); remoto_start(); if (z_sess_cara(11, 0, 0, 0) > 0) { strcpy(toast, _("He aprendido cómo se te ve ahora: la próxima vez te reconoceré mejor")); toast_until = z_ms() + 6000; draw_bar(); } }
static void open_lock(int mode) { /* 0 inicio, 1 bloqueo, 2 cambiar PIN, 3 registrar la cara, 4 probarla */
    cr_para(); cr_vez = 0; cr_desde = 0; cr_msg[0][0] = cr_msg[1][0] = 0; cr_pide = mode == 3 ? 1 : mode == 4 ? 2 : 0;
    pin[0] = lmsg[0] = 0; int st = sess(); unlocking = mode == 1;
    if (mode == 0) lst = L_PICK; else if (mode == 1) lst = (st & 7) == 1 && (st & 8) ? L_PIN : L_CONT; else if (mode == 4) lst = L_CARA; else lst = st & 8 ? L_OLD : L_CHG1;
    if (!lk) lk = zw_new("Sesion", 0, 0, si.scr_w, si.scr_h, WF_LOCK); lk_open_t = z_ms(); if (mode == 4) cr_ve(CR_PRUEBA); draw_lock();
    if (mode == 1) z_writefile("/rd/tmp/LLAVERO.CIERRA", "1", 1);   /* si el llavero esta abierto, que se cierre */
    z_log(mode == 0 ? "[zz] sesion: pantalla de inicio" : mode == 1 ? "[zz] sesion: bloqueada" : mode == 3 ? "[zz] sesion: registrar la cara" : mode == 4 ? "[zz] sesion: probar la cara" : "[zz] sesion: cambiar pin");
}
static void admin_enter(void) { int st = sess(); if (!(st & 16)) { lst = L_WAIT; return; } if (st & 8) lst = L_PIN; else { lst = L_NEW1; z_log("[zz] sesion: crear pin"); } }
/* la otra tarjeta: el invitado o, si estan activados, los ninos. Los ninos tienen sus ajustes, pero el idioma, el teclado y la hora son los del equipo */
static void otro_enter(void) {
    if (!(sess() & 128)) { z_sess(2, 0, 0); lock_done(); return; }
    long n; char *aj = z_readfile("/sys/ZUNZUN/AJUSTES.TXT", &n); int e = z_sess(14, 0, 0); if (e) { free(aj); snprintf(lmsg, 96, "%s", z_errstr(e)); char m[80]; snprintf(m, 80, "[zz] sesion: ninos: %d", e); z_log(m); draw_lock(); return; }
    static const char *const N[] = {"idioma=", "teclado=", "horared=", "zona=", "zonaauto=", "verano=", "rtc_", "panel_"};
    for (char *p = aj; p && *p;) { char *q = strchr(p, '\n'); if (q) *q++ = 0; char *v = strchr(p, '='); int si = 0; for (int i = 0; i < 8; i++) si |= !strncmp(p, N[i], strlen(N[i])); if (v && si) { *v++ = 0; int l = strlen(v); while (l && v[l - 1] == '\r') v[--l] = 0; char hay[80]; z_cfg_gets(p, hay, 80); if (strcmp(hay, v)) z_cfg_sets(p, v); } p = q; }
    free(aj); lock_done(); }
static void wait_sin(void) { sin_mem = 1; z_sess(1, 0, 0); z_log("[zz] sesion: sin la memoria del sistema"); lock_done(); snprintf(toast, 160, "%s", _("Sin la memoria del sistema: lo que hagas se perderá al apagar.")); toast_until = z_ms() + 15000; draw_bar(); }
/* ha aparecido la memoria despues de entrar sin ella: si tiene PIN, hay que escribirlo antes de seguir */
static void mem_llega(void) { mem_t = z_ms(); if (!sin_mem) return; sin_mem = 0; if ((sess() & 7) != 1) return; z_log("[zz] sesion: ha aparecido la memoria del sistema"); if (lk) lock_done(); if (sess() & 8) { close_menu(); open_lock(1); cr_desde = z_ms() + 3000; calla = z_ms(); } else { crypt_unlock(); z_recover_tmp("/sys", 6); z_rules_load(); red_start(); remoto_start(); snprintf(toast, 160, "%s", _("Ya está abierta la memoria del sistema.")); toast_until = z_ms() + 8000; draw_bar(); } }
static void pin_full(void) {
    int r; char m[96];
    switch (lst) {
    case L_PIN: r = unlocking ? z_sess(5, pin, 0) : z_sess(1, pin, 0); if (!r) { lfails = 0; lock_done(); return; }
        if (r == SESS_APAGAR) { strcpy(lmsg, _("PIN incorrecto 3 veces: se apaga el equipo")); off_t0 = z_ms(); off_at = off_t0 + 2500; z_log("[zz] sesion: 3 PIN incorrectos, se apaga");
            if ((sess() & 7) && apps_close(CLOSE_APAGAR_YA)) off_at = off_t0 + 12000; break; }   /* pantalla bloqueada: los programas guardan sin preguntar antes de apagar */
        if (r > 0) { snprintf(m, 96, _("Demasiados intentos. Espera %d s"), r); strcpy(lmsg, m); } else { lfails++; strcpy(lmsg, _(lfails == 1 ? "PIN incorrecto. Quedan 2 intentos" : lfails == 2 ? "PIN incorrecto. Al siguiente fallo se apaga" : "PIN incorrecto")); } break;
    case L_NEW1: case L_CHG1: strcpy(pin1, pin); lst = lst == L_NEW1 ? L_NEW2 : L_CHG2; lmsg[0] = 0; break;
    case L_NEW2: case L_CHG2: if (strcmp(pin, pin1)) { strcpy(lmsg, _("Los PIN no coinciden")); lst = lst == L_NEW2 ? L_NEW1 : L_CHG1; break; }
        if (lst == L_NEW2) { z_sess(1, 0, 0); r = z_sess(4, 0, pin1); } else r = z_sess(4, pin_old, pin1);
        if (r) { snprintf(m, 96, "%s: %s", _("No se pudo guardar el PIN"), z_errstr(r)); strcpy(lmsg, m); lst = lst == L_NEW2 ? L_NEW1 : L_CHG1; break; }
        z_log("[zz] sesion: pin guardado");
#ifdef __x86_64__
        if (lst == L_CHG2 && pin_old[0]) { extern int ru_llavero_pin(const char *, const char *); if (ru_llavero_pin(pin_old, pin1) > 0) z_log("[zz] sesion: el llavero se abre ya con el PIN nuevo"); }
#endif
        lock_done(); return;
    case L_OLD: r = z_sess(6, pin, 0); if (r) { strcpy(lmsg, r > 0 ? _("Demasiados intentos") : _("PIN incorrecto")); break; } strcpy(pin_old, pin); lmsg[0] = 0; if (cr_pide) { lst = L_CARA; cr_ve(CR_ALTA); } else lst = L_CHG1; break;
    }
    pin[0] = 0;
}
static void pin_key(int ch) { int n = strlen(pin); if (ch >= '0' && ch <= '9' && n < 4) { pin[n] = ch; pin[n + 1] = 0; if (n == 3) { draw_lock(); pin_full(); } } else if ((ch == 8 || ch == 127) && n) pin[n - 1] = 0; }
static void lock_back(void) { pin[0] = lmsg[0] = 0; if (lst >= L_OLD && lst <= L_CHG2) lock_done(); else if (lst == L_PIN && unlocking) return; else lst = L_PICK; }
static void lock_second(void) { if (lst == L_NEW1 || lst == L_NEW2) { z_sess(1, 0, 0); lock_done(); } else lock_done(); }
static void cr_otra(void) { cr_vez = 0; cr_desde = 0; cr_tal_vez(1); }
/* una imagen mas, si la hay */
static void cr_tick(void) {
    u64 now = z_ms(); int r = ru_cara_mira(now); long n = 0; char b[160]; if (!r) { if (cr == CR_ENTRA && now - cr_t0 > CR_T) goto tarde; return; }
    if (r < 0) { cr_para(); cr_di("La cámara no contesta", lst == L_CARA ? "" : "Escribe tu PIN"); z_log("[zz] cara: la camara no contesta"); goto pinta; }
    if (cr == CR_ENTRA) {
        if (r & 2) { cr_caras++; if (!(r & 4) && z_cfg_get("cara_parpadeo", 1)) cr_di("Parpadea", "Así se sabe que no es una foto"); else { const u8 *f = ru_cara_rasgos(&n); long q = z_sess_cara(7, f, n, 0); int d = ru_cara_datos();
            if (!q) { snprintf(b, 160, "[zz] cara: reconocida a los %d ms, ojos a %d puntos, nota %d", (int)(now - cr_t0), d >> 16, d & 0xFFFF); z_log(b); z_log("[zz] sesion: con la cara"); lfails = 0; lock_done(); return; }
            if (q > 0) cr_mejor = MAX(cr_mejor, (int)q - 1); cr_di("Mira a la cámara", "Comprobando..."); if (q < 0 || q == 2000) { cr_para(); cr_di("No te reconozco", "Escribe tu PIN"); snprintf(b, 160, "[zz] cara: ya no se mira mas (%d), hasta que se escriba el PIN", (int)q); z_log(b); goto pinta; } } }
        else cr_di("Mira a la cámara", "Que la luz te dé de frente");
        if (now - cr_t0 > CR_T) { tarde: snprintf(b, 160, "[zz] cara: sin reconocer en %d s: se vio una cara en %d imagenes, la que mas se parecio %d", CR_T / 1000, cr_caras, cr_mejor); z_log(b); cr_para(); cr_di("Escribe tu PIN", "o toca aquí para probar otra vez"); }
    } else if (cr == CR_ALTA) {
        static const char *P[4] = {"Mira a la cámara, de frente", "Gira un poco la cabeza hacia un lado", "Ahora un poco hacia el otro lado", "Muévete un poco: más cerca, más lejos"}, *Q[6] = {"", "", "Ponte en medio, dentro del óvalo", "Acércate un poco", "Aléjate un poco", "Esa no parece la misma cara que al empezar"};
        int p = 1; if (r & 2) { p = ru_cara_apunta(now); cr_n = p >> 4; p &= 15; } int t = ru_cara_faltan(); cr_gris = p > 1 || !(r & 2); cr_di(P[MIN(cr_n * 4 / t, 3)], r & 2 ? Q[p] : "No te veo bien: que la luz te dé de frente");
        if (cr_n == t) { const u8 *f = ru_cara_apuntadas(&n); long q = z_sess_cara(8, f, n, pin_old); snprintf(b, 160, "[zz] cara: registrada (%d)", (int)q); z_log(b); cr_para(); cr_fin = 1; cr_gris = 0; if (!q) cr_di("Listo: ya puedes entrar con la cara", "El PIN sigue valiendo siempre"); else cr_di("No ha salido bien", "Prueba otra vez con más luz"); }
    } else { cr_gris = 1; if (!(r & 2)) cr_di("No te veo bien: que la luz te dé de frente", ""); else { const u8 *f = ru_cara_rasgos(&n); long q = z_sess_cara(10, f, n, 0); int d = ru_cara_datos(), si = q > 0 && (q & 0xFFFF) >= q >> 16; cr_gris = !si; cr_di(si ? "Te reconozco" : "No te reconozco", "");
        snprintf(cr_msg[1], 96, _("Parecido: %d de %d. Parpadeo: %s"), q > 0 ? (int)(q & 0xFFFF) : 0, q > 0 ? (int)(q >> 16) : 0, r & 4 ? _("visto") : _("todavía no")); static u64 l; if (now - l > 1000) { l = now; snprintf(b, 160, "[zz] cara: prueba: parecido %d de %d, ojos a %d puntos, nota %d, parpadeo %d", q > 0 ? (int)(q & 0xFFFF) : 0, q > 0 ? (int)(q >> 16) : 0, d >> 16, d & 0xFFFF, !!(r & 4)); z_log(b); } } }
pinta: if (lst == L_CARA) draw_alta(lk); else draw_cara(lk); zw_present(lk);
}
static void lock_ev(zevent *e) {
    if (calla && e->type == EV_KEY) { u64 t = z_ms(); if (t - calla < 1000) { calla = t; return; } calla = 0; }
    int cx = LCX, cy = LCY; if (off_at) return;
    if (e->type == EV_KEY || e->type == EV_DOWN || e->type == EV_MOVE) cr_tal_vez(1);
    if (lst == L_CARA) { if ((e->type == EV_KEY && (e->ch == 27 || (cr_fin && (e->ch == '\n' || e->ch == 13)))) || (e->type == EV_DOWN && e->x >= cx - 90 && e->x < cx + 90 && e->y >= cy + 220 && e->y < cy + 260)) lock_done(); else if (e->type == EV_DOWN) draw_lock(); return; }
    if (!cr && cr_vez && lst == L_PIN && !pin[0] && e->type == EV_KEY && (e->ch == '\n' || e->ch == 13)) { cr_otra(); draw_lock(); return; }
    if (e->type == EV_KEY && lst == L_PICK) { /* elegir usuario sin raton */
        if (e->key == K_TAB) lsel = (lsel + ((e->mods & M_SHIFT) ? 3 : 1)) % 4;
        else if (e->key == K_LEFT || e->key == K_RIGHT || e->key == K_UP || e->key == K_DOWN) { if (lsel == 2) { set_lang((TH.lang + (e->key == K_LEFT || e->key == K_UP ? L_N - 1 : 1)) % L_N); z_theme_get(&TH); } else lsel = lsel < 2 ? !lsel : 0; }
        else if (e->ch == '\n' || e->ch == 13 || e->ch == ' ') { if (lsel == 2) { set_lang((TH.lang + 1) % L_N); z_theme_get(&TH); } else if (lsel == 3) { lock_poweroff("[zz] sesion: apagado desde la pantalla de inicio"); return; } else if (lsel == 0) { lwait_t = z_ms(); admin_enter(); } else { otro_enter(); return; } }
        if (lk) draw_lock(); return; }
    if (e->type == EV_KEY && pin_state() && lsecond() && (e->key == K_TAB || (lfoc2 && (e->ch == '\n' || e->ch == 13)))) { if (e->key == K_TAB) lfoc2 = !lfoc2; else { lfoc2 = 0; lock_second(); return; } if (lk) draw_lock(); return; }
    if (lst == L_WAIT && e->type == EV_KEY) { if (e->ch == 27) { lst = L_PICK; draw_lock(); } else if (wait_larga() && (e->ch == '\n' || e->ch == 13 || e->ch == ' ')) wait_sin(); return; }
    if (e->type == EV_KEY) { if (pin_state()) { lfoc2 = 0; if (e->ch == 27) lock_back(); else pin_key(e->ch); } else if (lst == L_CONT && (e->ch == '\n' || e->ch == 13 || e->ch == ' ')) { lock_done(); return; } if (lk) draw_lock(); return; }
    if (e->type != EV_DOWN || z_ms() - lk_open_t < 700) return; int x = e->x, y = e->y; /* el clic que despierta la pantalla no cuenta como tecla */
    if (lfirst()) { int bx, by; for (int i = 0; i < L_N; i++) { lang_rect(i, &bx, &by); if (x >= bx && x < bx + 96 && y >= by && y < by + 32) { if (TH.lang != i) { set_lang(i); z_theme_get(&TH); } lmsg[0] = 0; draw_lock(); return; } }
        off_rect(&bx, &by); if (x >= bx && x < bx + 136 && y >= by && y < by + 32) { lock_poweroff("[zz] sesion: apagado desde la pantalla de inicio"); return; } }
    { int bx, by; if (!cr && cr_vez && (lst == L_PICK || lst == L_PIN) && cr_rect(&bx, &by) && x >= bx && x < bx + CR_W && y >= by && y < by + CR_H) { cr_otra(); draw_lock(); return; } }
    if (lst == L_PICK) { for (int k = 0; k < 2; k++) { int bx, by, cs; card_xy(k, &bx, &by, &cs); if (x < bx || x >= bx + cs || y < by || y >= by + cs) continue; if (!k) { lwait_t = z_ms(); admin_enter(); } else { otro_enter(); return; } } }
    else if (lst == L_WAIT) { int bx, by; wait_rect(&bx, &by); if (wait_larga() && x >= bx && x < bx + 260 && y >= by && y < by + 40) { wait_sin(); return; } }
    else if (lst == L_CONT) { if (x >= cx - 100 && x < cx + 100 && y >= cy - 40 && y < cy + 40) { lock_done(); return; } }
    else if (pin_state()) {
        for (int i = 0; i < 12; i++) { int bx, by, bw, bh; kp_rect(i, &bx, &by, &bw, &bh); if (x < bx || x >= bx + bw || y < by || y >= by + bh) continue; if (i == 9) pin_key(8); else if (i == 11) lock_back(); else pin_key(i == 10 ? '0' : '1' + i); break; }
        int sx, sy; if (lk) sb_rect(&sx, &sy); if (lk && lsecond() && x >= sx && x < sx + 180 && y >= sy && y < sy + 36) { lock_second(); return; }
    }
    if (lk) draw_lock();
}
static void lock_tick(void) { static u64 last; u64 now = z_ms(); if (off_at && (now >= off_at || (now - off_t0 >= 2500 && !apps_open()))) lock_poweroff("[zz] apagado: 3 PIN incorrectos"); if (off_at && cr) cr_para(); if (cr) { cr_tick(); if (!lk) return; } { static int esp; int ea = esp; esp = lk_espera(); if (now - last < 1000 && esp == ea) return; } last = now; cr_tal_vez(0); if (lst == L_WAIT && (sess() & 16)) { cfg_load(); admin_enter(); } draw_lock(); }
static void logout(void) { close_menu(); red_stop(); z_sess(3, 0, 0); recoge(); if (esc_n > 0) esc_va(0); cfg_load(); reload(); open_lock(0); cr_desde = z_ms() + 3000; }
static void sess_menu(int sx, int sy) {
    int g = guest(); static const char *A[] = {"Bloquear", "Cambiar PIN", "Cerrar sesión"}, *G[] = {"Bloquear", "Cerrar sesión"};
    int r = ui_menu(sx, sy, g ? G : A, g ? 2 : 3); if (r < 0) return; if (g && r == 1) r = 2;
    if (r == 0) { open_lock(1); cr_desde = z_ms() + 3000; } else if (r == 1) open_lock(2); else if (r == 2) logout();
}
/* ===== Energia: salvapantallas, pantalla apagada y apagado por inactividad =====
   El apagado viene desactivado: solo lo hace si se pide en Configuracion. Aun asi avisa durante un minuto (cualquier tecla o
   mover el raton lo para), los programas guardan y, si alguno no puede cerrarse, el equipo sigue encendido. */
static int ioff, ioff_no; static u64 ioff_t, ver_t;   /* ioff: 1 cuenta atras, 2 cerrando los programas; ioff_no: no repetir hasta que se use el equipo */
#define IOFF_T1 60000
#define IOFF_T2 25000
static zwin *ss; static u32 *ssi[3]; static int ssw[3], ssh[3], nss, scr_off, ss_min = 10, off_min = 20, off_h = 0, pin_back = 1; static u64 ss_t0, ss_frame, ss_ask; static int cara_ask;   /* 1 registrar la cara, 2 probarla, 3 borrarla: lo pide Configuracion */
static void power_cfg(void) { bat_cfg(); z_panel(1, (z_cfg_get("panel_gestos", 1) != 0) | (z_cfg_get("panel_movil", 0) != 0) << 1); z_panel(3, (z_cfg_get("panel_efes", 0) != 0) | (z_cfg_get("panel_cruzadas", 0) != 0) << 1); z_panel(4, z_cfg_get("panel_luz", 40)); { int v = z_cfg_get("cara_pide", 0); if (v) { z_cfg_set("cara_pide", 0); cara_ask = v; } } ss_min = z_cfg_get("salvapantallas", 10); off_min = z_cfg_get("pantalla_off", 20); off_h = z_cfg_get("apagar_h", 0); pin_back = z_cfg_get("pin_al_volver", 1); if (z_cfg_get("salvapantallas_ya", 0)) { z_cfg_set("salvapantallas_ya", 0); ss_ask = z_ms() + 1500; } }
static void ss_draw(void) {
    zwin *w = ss; int W = w->w, H = w->h; u64 now = z_ms(), el = now - ss_t0; const u64 D = 20000; int i = nss ? (int)(el / D) % nss : 0; long t = (long)(el % D) * 1024 / D; /* 0..1024 */
    if (!nss) { g_clear(w, 0); } else {
        int iw = ssw[i], ih = ssh[i]; long s0 = MAX((long)W * 65536 / iw, (long)H * 65536 / ih), z = (i & 1) ? 1150 - 150 * t / 1024 : 1000 + 150 * t / 1024, sc = s0 * z / 1000; /* escala 16.16 */
        long vw = (long)W * 65536 / sc, vh = (long)H * 65536 / sc, ox = (iw - vw) * ((i & 1) ? t : 1024 - t) / 1024, oy = (ih - vh) / 2; long step = (long)65536 * 65536 / sc;
        int f = t < 40 ? (int)t * 256 / 40 : t > 984 ? (int)(1024 - t) * 256 / 40 : 256; /* fundido a negro entre imagenes */
        for (int y = 0; y < H; y++) { long sy = oy + ((long)y * step >> 16); if (sy >= ih) sy = ih - 1; const u32 *r = ssi[i] + sy * iw; u32 *o = w->px + (long)y * W; long sx = (long)ox << 16;
            if (f >= 256) for (int x = 0; x < W; x++, sx += step) o[x] = r[MIN(sx >> 16, iw - 1)];
            else for (int x = 0; x < W; x++, sx += step) { u32 c = r[MIN(sx >> 16, iw - 1)]; o[x] = (((c >> 16 & 255) * f >> 8) << 16) | (((c >> 8 & 255) * f >> 8) << 8) | ((c & 255) * f >> 8); } }
    }
    u32 tm[6]; z_time(tm); char a[24]; z_fmt_time(tm, h24, 0, a, 24); int k = (int)(tm[1] + tm[2] * 7) % 9, cx = W / 6 + (k % 3) * W / 3, cy = H / 6 + (k / 3) * H / 3; /* el reloj cambia de sitio cada minuto */
    ctext(w, cx + 2, cy + 2, a, 0, 3); ctext(w, cx, cy, a, 0xFFFFFF, 3);
    if (ioff) { char b[160]; int bw_ = MIN(W - 20, 760), y = H / 2 - 60; long r = ((long)IOFF_T1 - (long)(now - ioff_t) + 999) / 1000; g_round(w, (W - bw_) / 2, y, bw_, 120, 8, 0x111827);
        ctext(w, W / 2, y + 22, _(ioff == 1 ? "El equipo se va a apagar por inactividad" : "Guardando y cerrando los programas..."), 0xFFFFFF, bw_ >= 740 ? 2 : 1);
        if (ioff == 1) { snprintf(b, 160, _("Quedan %d s. Pulsa una tecla o mueve el ratón para seguir."), (int)MAX(0L, r)); ctext(w, W / 2, y + 74, b, 0xFDE68A, 1); } }
    zw_present(w); ss_frame = now;
}
static void ss_start(void) {
    if (ss) return; static const char *IM[3] = {"/rd/res/fondo-amanecer.png", "/rd/res/fondo-selva.png", "/rd/res/fondo-noche.png"}; nss = 0;
    for (int i = 0; i < 3; i++) if (!z_img_load(IM[i], &ssi[nss], &ssw[nss], &ssh[nss])) nss++;
    close_menu(); ss = zw_new("Salvapantallas", 0, 0, si.scr_w, si.scr_h, WF_LOCK); ss_t0 = z_ms(); ss_draw(); z_log("[zz] salvapantallas");
}
static void ss_stop(void) {
    if (!ss) return; zw_close(ss); ss = 0; for (int i = 0; i < nss; i++) free(ssi[i]); nss = 0; if (scr_off) { z_screen(1); scr_off = 0; } z_log("[zz] salvapantallas: fin");
    int st = sess(); if (!lk && (st & 7) == 1 && (st & 8) && pin_back) open_lock(1);
}
/* tareas que duran horas sin tocar el teclado (clonar, rescatar, copiar a la nube...): con esos programas abiertos no se apaga solo */
static int copying(void) { static const char *const L[] = {"clonar", "rescate", "discos", "instalar", "restaurar", "nube", "alquimia", "forense", "remoto", "grabadora", "pantalla"}; zproc p[64]; int n = z_procs(p, 64);
    for (int i = 0; i < n; i++) for (u32 k = 0; k < sizeof L / sizeof *L; k++) if (!strcmp(p[i].name, L[k])) return 1; return 0; }
/* una descarga o una subida en marcha: mas de 50 KB/s de media en el ultimo minuto. Se mide siempre, para tener el dato a tiempo */
static u64 red_t;
static void red_tick(u64 now) { static u64 lt, lb; if (now - lt < 60000) return; znet n; u64 b = z_netinfo(&n) ? 0 : n.rxb + n.txb; if (lt && b > lb && (b - lb) / ((now - lt) / 1000) > 50000) red_t = now; lt = now; lb = b; }
/* alguien esta mirando aunque no toque nada: Video en marcha, Firefox activo y sonando, o una presentacion a pantalla completa */
static int mirando(void) {
    if (z_viendo_ms() < 10000) return 1;
    zwininfo w[64]; int n = zw_list(w, 64), pid = 0; for (int i = 0; i < n; i++) if ((w[i].state & 0x100) && !(w[i].state & 1)) pid = w[i].pid;
    if (pid <= 1) return 0; zproc p[64]; n = z_procs(p, 64); const char *a = ""; for (int i = 0; i < n; i++) if (p[i].pid == pid) a = p[i].name;
    return !strcmp(a, "polen") && z_quiet_ms() < 60000; }   /* Vídeos, una presentacion y el escritorio remoto a pantalla completa avisan con z_viendo */
static void power_tick(void) {
    u64 now = z_ms(); red_tick(now); long real = z_idle_ms(), idle = real; if (boff) { ioff = 0; if (ss) ss_stop(); return; }   /* apagado por bateria en marcha: que se vea el aviso */
    if (!ss && idle >= 60000) { static u64 lm; if (now - lm >= 5000) { lm = now; if (mirando()) ver_t = now; } } if (ver_t) idle = MIN(idle, (long)(now - ver_t));
    if (real < 60000) ioff_no = 0;
    if (ioff && (!ss || real <= (long)(now - ioff_t) + 20)) {   /* sin tocar nada, real es de horas: cualquier pulsacion desde el aviso lo para, hasta la del primer instante */
        ioff = 0; z_log("[zz] apagado por inactividad: cancelado"); ss_stop(); return; }
    if (ss) { if (real + 300 < (long)(now - ss_t0)) { ss_stop(); return; } if (!scr_off && now - ss_frame >= 70) ss_draw(); }
    if (ss_ask && now >= ss_ask) { ss_ask = 0; ss_start(); return; }
    if (cara_ask && !lk) { int k = cara_ask, st = sess(); cara_ask = 0; if ((st & 7) == 1 && (st & 8) && !lsmall_scr()) { if (k == 3) { long r = z_sess_cara(9, 0, 0, 0); strcpy(toast, r ? z_errstr(r) : _("Cara borrada: ahora solo vale el PIN")); toast_until = now + 4000; draw_bar(); } else if (k == 1 || (st & 32)) open_lock(k == 1 ? 3 : 4); } }
    if (!ss && ss_min && idle >= ss_min * 60000LL) ss_start();
    if (!scr_off && !ioff && off_min && idle >= off_min * 60000LL) { if (!ss) ss_start(); z_screen(0); scr_off = 1; z_log("[zz] pantalla apagada"); }
    if (!ioff && off_h && !ioff_no && idle >= off_h * 3600000LL) {
        if (copying() || z_quiet_ms() < 600000 || (red_t && now - red_t < 600000)) { static u64 ld; if (!ld || now - ld > 3600000) { ld = now; z_log("[zz] apagado por inactividad aplazado: hay una tarea o suena algo"); } return; }
        if (!ss) ss_start(); if (scr_off) { z_screen(1); scr_off = 0; } ioff = 1; ioff_t = now; z_log("[zz] apagado por inactividad: aviso"); return; }
    if (ioff == 1 && now - ioff_t >= IOFF_T1) { ioff = 2; ioff_t = now; apps_close(CLOSE_APAGAR_YA); z_log("[zz] apagado por inactividad: cerrando programas"); }
    if (ioff == 2 && now - ioff_t >= 1000) { if (!apps_open()) lock_poweroff("[zz] apagado por inactividad"); else if (now - ioff_t >= IOFF_T2) { ioff = 0; ioff_no = 1; z_log("[zz] apagado por inactividad: anulado, hay programas sin cerrar"); } }
}
/* ===== Apagado por bateria: con proteccion al 20 %, sin ella al final; nunca con el cargador enchufado =====
   1) aviso con cuenta atras (60 s con proteccion, 30 s sin ella): "Guardar y apagar ahora" o, con proteccion, seguir sin
      ella; 2) se pide a cada programa que se cierre (EV_CLOSE con CLOSE_APAGAR): los que tienen cambios preguntan si se
      guardan; 3) cuando no queda ninguno, o se acaba el plazo, se apaga. Con la pantalla bloqueada nadie puede contestar:
      se pide CLOSE_APAGAR_YA (guardan sin preguntar). En la pantalla de inicio no hay programas: se apaga al acabar. */
static zwin *bw; static char boff_names[160];
#define BW_W 640
#define BW_H 206
static void app_names(void) { zwininfo w[64]; int n = zw_list(w, 64); boff_names[0] = 0;
    for (int i = 0; i < n; i++) if (w[i].pid != 1 && strlen(boff_names) + strlen(w[i].title) + 3 < sizeof boff_names) { if (boff_names[0]) strcat(boff_names, ", "); strcat(boff_names, w[i].title); } }
static u64 boff_t2(void) { int st = sess(); return !(st & 7) || lk ? 10000 : bat_prot ? 120000 : 40000; }   /* plazo para que los programas guarden */
static void boff_draw(void) {
    zwin *d = bw; if (!d) return; char b[220]; u64 now = z_ms(); g_clear(d, UI_BG);
    snprintf(b, 220, _("Batería al %d %%"), boff_lvl); g_text2(d, 20, 16, b, 0xDC2626, 2);
    if (boff == 1) { int left = (int)((BOFF_T1 - (long)MIN(now - boff_t0, (u64)BOFF_T1) + 999) / 1000);
        g_text(d, 20, 60, _(bat_prot ? "Para proteger la batería, el equipo se apaga al llegar al 20 %." : "La batería se está agotando."), UI_TEXT);
        snprintf(b, 220, _("Guarda tus cambios: el equipo se apagará en %d s."), left); g_textb(d, 20, 82, b, UI_TEXT);
        g_text(d, 20, 104, _("Si conectas el cargador, no se apaga."), UI_MUTED);
        if (bat_prot && !guest()) ui_button(d, 16, BW_H - 46, 270, 30, "Seguir sin proteger la batería", 0);
        ui_button(d, BW_W - 246, BW_H - 46, 230, 30, "Guardar y apagar ahora", 2); }
    else { int left = (int)(((long)boff_t2() - (long)MIN(now - boff_t1, boff_t2()) + 999) / 1000); app_names();
        g_text(d, 20, 60, _("Cerrando los programas. Si preguntan, contesta si quieres guardar."), UI_TEXT);
        snprintf(b, 220, "%s %s", _("Esperando a:"), boff_names); zw_clip(d, 20, 80, BW_W - 40, 20); g_text(d, 20, 82, b, UI_MUTED); zw_noclip(d);
        snprintf(b, 220, _("Se apagará en %d s como mucho."), left); g_text(d, 20, 104, b, UI_MUTED);
        ui_button(d, BW_W - 156, BW_H - 46, 140, 30, "Apagar ya", 0); }
    zw_present(d); }
static void boff_close(void) { if (bw) { zw_close(bw); bw = 0; } }
static void boff_now(void) { boff_close(); lock_poweroff("[zz] apagado por bateria"); }
static void boff_go(int nadie) {   /* paso 2: pedir a los programas que se cierren (cada ventana una sola vez: sus dialogos no) */
    boff = 2; boff_t1 = z_ms(); int c = apps_close(nadie ? CLOSE_APAGAR_YA : CLOSE_APAGAR);
    char lg[80]; snprintf(lg, 80, "[zz] bateria: cerrando %d ventanas%s", c, nadie ? " (guardar sin preguntar)" : ""); z_log(lg); }
static void boff_cancel(const char *why) { boff = 0; boff_close(); snprintf(toast, 160, "%s", _(why)); toast_until = z_ms() + 6000; draw_bar(); char lg[120]; snprintf(lg, 120, "[zz] bateria: no se apaga (%s)", why); z_log(lg); if (lk) draw_lock(); }
static void bat_tick(void) {
    static u64 last; u64 now = z_ms(); if (now - last < 500) return; last = now;
    if (!bat_ok) { if (boff) boff_cancel("Batería no encontrada: el equipo no se apaga."); return; }
    int lim = bat_prot ? BAT_MIN : BAT_FIN;
    if (!boff) { if (bat[3] || bat[1] > lim) return; boff = 1; boff_lvl = bat[1]; boff_t0 = now; ss_stop(); close_menu();
        char lg[96]; snprintf(lg, 96, "[zz] bateria: %d%% sin cargador, apagado en %d s", bat[1], BOFF_T1 / 1000); z_log(lg); }
    if (bat[3]) { boff_cancel("Cargador conectado: el equipo no se apaga."); return; }
    if (bat[1] > lim) { boff_cancel("Protección desactivada: el equipo no se apaga."); return; }
    boff_lvl = bat[1]; int st = sess(), open_s = (st & 7) != 0;
    if (boff == 1) {
        if (!open_s) { if (now - boff_t0 >= BOFF_T1) { boff_now(); return; } }
        else { if (!lk && !bw) { bw = zw_new("Batería", (si.scr_w - BW_W) / 2, (si.scr_h - BW_H) / 2, BW_W, BW_H, WF_DECOR); z_log("[zz] bateria: aviso"); } if (lk) boff_close();
            if (now - boff_t0 >= BOFF_T1) boff_go(lk != 0); } }
    if (boff == 2 && (!apps_open() || now - boff_t1 >= boff_t2())) { boff_now(); return; }
    if (bw) boff_draw(); else if (lk) draw_lock(); }
static void boff_ev(zevent *e) {
    if (e->type == EV_REDRAW) { boff_draw(); return; } if (e->type == EV_CLOSE) return;   /* no se puede cerrar: solo el cargador lo para */
    if (e->type != EV_DOWN || e->y < BW_H - 46 || e->y >= BW_H - 16) return;
    if (boff == 1 && e->x >= BW_W - 246 && e->x < BW_W - 16) { z_log("[zz] bateria: guardar y apagar ahora"); boff_go(0); boff_draw(); }
    else if (boff == 1 && bat_prot && !guest() && e->x >= 16 && e->x < 286) { z_cfg_set("bateria_proteger", 0); z_log("[prueba] bateria: seguir sin proteger"); bat_cfg(); boff_cancel("Protección desactivada: el equipo no se apaga."); }
    else if (boff == 2 && e->x >= BW_W - 156 && e->x < BW_W - 16) boff_now(); }
/* ===== La memoria USB del sistema (o la de un programa en marcha) se ha desconectado sola =====
   El nucleo la espera y los programas se quedan parados donde estaban (kernel/blk.c). Aqui solo se dice, para que nadie apague ni crea que se ha
   colgado; un corte de menos de un segundo no llega a ensenarse */
static zwin *mw; static char mw_d[16]; static u64 mw_t; static long mw_s;
#define MW_W 600
#define MW_H 176
static void falta_draw(void) {
    if (!mw) return; char b[160]; g_clear(mw, UI_BG); g_text2(mw, 20, 16, _("La memoria USB se ha desconectado"), 0xDC2626, 2);
    g_text(mw, 20, 60, _("Vuelve a conectarla. Los programas la esperan y seguirán donde estaban."), UI_TEXT);
    snprintf(b, 160, _("Se la espera %ld s más."), mw_s); g_text(mw, 20, 84, b, UI_MUTED); ui_button(mw, MW_W - 206, MW_H - 46, 186, 30, "No esperar más", 0); zw_present(mw); }
static void falta_tick(void) {
    static u64 last; u64 now = z_ms(); if (now - last < 400) return; last = now; char d[16]; long s = z_falta(d);
    if (s) { mw_s = s; if (!mw_t) { mw_t = now; strcpy(mw_d, d); ss_stop(); } if (!mw && !lk && now - mw_t > 1200) { close_menu(); mw = zw_new("Memoria USB", (si.scr_w - MW_W) / 2, (si.scr_h - MW_H) / 3, MW_W, MW_H, WF_DECOR); z_log("[zz] memoria: aviso de que falta"); } falta_draw(); return; }
    if (!mw_t) return; zmount m[32]; int n = z_mounts(m, 32), esta = 0, l = strlen(mw_d); for (int i = 0; i < n; i++) esta |= !strncmp(m[i].dev, mw_d, l) && (!m[i].dev[l] || m[i].dev[l] == 'p');
    if (mw) { zw_close(mw); mw = 0; } mw_t = 0; snprintf(toast, 160, "%s", _(esta ? "La memoria USB se había desconectado y ya ha vuelto: todo sigue igual." : "La memoria USB no ha vuelto como estaba. Los programas que la usaban pueden cerrarse.")); toast_until = now + 8000; draw_bar(); z_log(esta ? "[zz] memoria: ha vuelto" : "[zz] memoria: no ha vuelto"); }
int main(const char *a) {
    recoge(); { zdirent d; strcpy(DESK, z_stat("/sys", &d) ? "/rd/tmp/ESCRITORIO" : "/sys/ESCRITORIO"); if (!z_stat("/rd/tmp", &d) || DESK[1] == 's') z_mkdir(DESK); } desk_scan(); z_sysinfo(&si); bg = zw_new("Escritorio", 0, 0, si.scr_w, si.scr_h, WF_DESKTOP); visible(); make_bar(); load_clock(); tick_clock(); draw_bg(); draw_bar(); z_log("[zz] escritorio listo"); zevent e; u64 t0 = z_ms(); int cfgd = cfg_load(); if (cfgd) reload(); open_lock(0);
    for (;;) { int got = z_event(&e, lk && cr ? 15 : ss ? 40 : lk_espera() ? 200 : menu ? 80 : secs ? 250 : 1000); if (menu && fpend >= 0 && z_ms() - fpend_t > 300) { if (menu_hover == fpend) set_fam(fpend); fpend = -1; } tick_clock(); if (lk) lock_tick(); power_tick(); bat_tick(); falta_tick(); guard_ask(); u64 now = z_ms(); hora_tick(now); if (shot_at && now >= shot_at) { shot_at = 0; screenshot(0); } if (toast[0] && now >= toast_until) { toast[0] = 0; draw_bar(); } if (vol_save && now >= vol_save) { vol_save = 0; z_cfg_set("volumen", vol); if (bri_save) { bri_save = 0; z_cfg_set("brillo", bright); } } if (poll_cam()) draw_bar(); { static u64 lp; if (now - lp > 1500) { lp = now; if (poll_status()) draw_bar(); iphone_tick(); wifi_poll(); if (nwin) draw_net(); if (pwin) draw_prn(); } } if (!cfgd && (cfgd = cfg_load())) { strcpy(DESK, "/sys/ESCRITORIO"); z_mkdir(DESK); reload(); if (qs) draw_qs(); mem_llega(); } { static u64 ls; if (now - ls > 3000) { ls = now; if (desk_mira()) draw_bg(); } } if (!saved_diag && cfgd && now - t0 > 30000 && now - mem_t > 5000) { saved_diag = 1; if (z_thread(diag_hilo, 0, 32768) < 0) diag_hilo(0); } if (!got) continue; int ty = TH.panel_top ? PH : 0;
        if (ss && e.win == (u32)ss->id) { if (e.type == EV_DOWN || e.type == EV_KEY) ss_stop(); continue; }
        if (lk && e.win == (u32)lk->id) { if (e.type == EV_REDRAW) draw_lock(); else lock_ev(&e); continue; }
        if (bw && e.win == (u32)bw->id) { boff_ev(&e); continue; }
        if (mw && e.win == (u32)mw->id) { if (e.type == EV_REDRAW) falta_draw(); else if (e.type == EV_DOWN && e.x >= MW_W - 206 && e.x < MW_W - 20 && e.y >= MW_H - 46 && e.y < MW_H - 16) { z_log("[zz] memoria: no esperar"); z_no_esperar(); } continue; }
        if (e.type == EV_REDRAW) { reload(); if (lk) draw_lock(); continue; } if (e.type == EV_WINLIST) { draw_bar(); continue; }
        if (qs && e.win == (u32)qs->id) { if (e.type == EV_DOWN) { qs_drag = 1; qs_set(e.x, e.y); } else if (e.type == EV_MOVE && qs_drag) qs_set(e.x, e.y); else if (e.type == EV_UP) qs_drag = 0; else if (e.type == EV_BLUR || (e.type == EV_KEY && e.ch == 27)) close_qs(); }
        else if (nwin && e.win == (u32)nwin->id) net_event(&e);
        else if (pwin && e.win == (u32)pwin->id) { if (e.type == EV_DOWN) prn_click(e.x, e.y); else if (e.type == EV_BLUR || (e.type == EV_KEY && e.ch == 27)) close_prn(); }
        else if (cal && e.win == (u32)cal->id) { if (e.type == EV_DOWN && e.y < 30) { if (e.x < 30) { if (--cm_ < 1) { cm_ = 12; cy_--; } } else if (e.x > cal->w - 30) { if (++cm_ > 12) { cm_ = 1; cy_++; } } draw_cal(); } else if (e.type == EV_BLUR || (e.type == EV_KEY && e.ch == 27)) close_cal(); }
        else if (menu && e.win == (u32)menu->id) { if (e.type == EV_MOVE) { int h = menu_at(e.x, e.y); if (h >= 0 && h < z_nfams && h != fsel) { if (fsel >= 0 && e.x > mlast_x) { fpend = h; fpend_t = now; } else { set_fam(h); fpend = -1; } } else if (h == fsel || h >= 200) fpend = -1; else if (h >= 100 && h < 200 && fsel >= 0) { set_fam(-1); fpend = -1; } mlast_x = e.x; if (h != menu_hover) { menu_hover = h; draw_menu(); } } else if (e.type == EV_DOWN) { if (e.y < 42 && e.x >= MW1 - 130 && e.x < MW1) { int sx, sy; zw_screen(menu, e.x, 36, &sx, &sy); close_menu(); sess_menu(sx, sy); continue; } int i = menu_at(e.x, e.y); if ((e.btn & 2) && i >= 200 && i != 200 + MAS) { int sx, sy; zw_screen(menu, e.x, e.y, &sx, &sy); close_menu(); app_ctx(i - 200, sx, sy); } else menu_act(i); } else if (e.type == EV_WHEEL && fsel >= 0) { mpag += (int)e.key > 0 ? -1 : 1; draw_menu(); } else if (e.type == EV_BLUR) close_menu(); else if (e.type == EV_KEY && e.ch == 27) close_menu(); }
        else if (e.win == (u32)bar->id && e.type == EV_KEY && e.key == 0x46) screenshot(!!(e.mods & M_ALT));
        else if (e.win == (u32)bar->id && e.type == EV_KEY && (e.key == 0x105 || e.key == 0x106)) screenshot(e.key == 0x106);   /* Win+Mayus+3 y Win+Mayus+4 */
        else if (e.win == (u32)bar->id && e.type == EV_KEY && e.key >= 0x7F && e.key <= 0x81) vol_tecla(e.key);
        else if (e.win == (u32)bar->id && e.type == EV_KEY && e.key >= 0xB0 && e.key <= 0xB3) musica_tecla(e.key);
        else if (e.win == (u32)bar->id && e.type == EV_KEY && e.key >= 0xB4 && e.key <= 0xB9) brillo_tecla(e.key);
        else if (e.win == (u32)bar->id && e.type == EV_KEY && e.key >= 0xBA && e.key <= 0xC4) equipo_tecla(e.key);
        /* atajos del sistema (el gestor de ventanas los manda a la barra): Win, Win+E, Win+L, Ctrl+Mayus+Esc */
        else if (e.win == (u32)bar->id && e.type == EV_KEY && e.key >= 0x100 && e.key <= 0x103) { if (e.key == 0x100) { if (menu) close_menu(); else open_menu(); } else if (e.key == 0x101) launch("files", ""); else if (e.key == 0x102) open_lock(1); else launch("sysmon", ""); char lg[48]; snprintf(lg, 48, "[prueba] atajo %x", e.key); z_log(lg); }
        else if (e.win == (u32)bar->id && e.type == EV_KEY && e.key == 0x104) win_ctx(e.ch, e.x, e.y);
        else if (e.win == (u32)bar->id && e.type == EV_WHEEL) { if (esc_at(e.x) >= 0) { int q = esc_n - ((int)e.key > 0 ? 1 : -1); if (q >= 0 && q < 4) esc_va(q); } }
        else if (e.win == (u32)bar->id && e.type == EV_DOWN && esc_at(e.x) >= 0) esc_va(esc_at(e.x));
        else if (e.win == (u32)bar->id && e.type == EV_DOWN && (e.btn & 2) && e.x < esc_x()) { for (int i = 0; i < nw; i++) if (e.x >= tb_x[i] && e.x < tb_x[i] + tb_w) { win_ctx(wl[i].id, tb_x[i], -1); break; } }
        else if (e.win == (u32)bar->id && e.type == EV_DOWN) { int tx = tray_x(); if (osk_ok && e.x >= KBX && e.x < KBX + KBW - 4) { osk_shown = zw_op(bar->id, 20, -1, 0) > 0; draw_bar(); } else if (e.x < 8 + 96 * S_) { if (menu) close_menu(); else if (now - menu_closed > 200) open_menu(); } else if (e.x >= tx && e.x < tx + TRAY - 8) { if (qs) close_qs(); else if (now - qs_closed > 200) { qs = zw_new("Ajustes rápidos", MIN(tx, (int)si.scr_w - QW - 4), TH.panel_top ? PH + 2 : (int)si.scr_h - PH - QH - 2, QW, QH, WF_POPUP); draw_qs(); draw_bar(); } } else if ((cam_on || mic_on) && e.x >= icons_x() - CAMW && e.x < icons_x() - 4) { snprintf(toast, 160, "%s", e.x >= icons_x() - MICW ? _("El micrófono está encendido: lo está usando un programa.") : _("La cámara está encendida: la está usando un programa.")); toast_until = now + 5000; draw_bar(); } else if (e.x >= icons_x() && e.x < icons_x() + ICW) { if (nwin) close_net(); else if (now - nwin_closed > 200) open_net(); } else if (bat_ok && e.x >= icons_x() + 2 * ICW + 4 && e.x < tray_x() - 4) { char b[120]; snprintf(toast, 160, "%s", bat_text(b)); toast_until = now + 5000; draw_bar(); } else if (prn_st && e.x >= icons_x() + ICW + 4 && e.x < icons_x() + 2 * ICW + 4) { if (pwin) close_prn(); else if (now - pwin_closed > 200) open_prn(); } else if (e.x >= tx + TRAY && e.x < tx + TRAY + FLAGW) set_lang((TH.lang + 1) % L_N); else if (e.x >= bar->w - clock_w() - 16) { if (cal) close_cal(); else if (now - cal_closed > 200) open_cal(); } else for (int i = 0; i < nw; i++) if (e.x >= tb_x[i] && e.x < tb_x[i] + tb_w) { if ((wl[i].state & 0x100) && !(wl[i].state & 1)) zw_op(wl[i].id, 2, 0, 0); else zw_op(wl[i].id, 1, 0, 0); } }
        else if (e.win == (u32)bg->id && e.type == EV_DOWN) { int k = TH.show_icons ? icon_at(e.x, e.y) : -1; (void)ty;
            if (TH.show_icons && !(e.btn & 2) && triangulo_en(e.x, e.y)) { tits[ve] ^= 1; icon_sel = last_icon = -1; draw_bg(); char lg[64]; snprintf(lg, 64, "[prueba] escritorio %d encabezados %s", ve + 1, tits[ve] ? "a la vista" : "recogidos"); z_log(lg); continue; }
            int hf = TH.show_icons && !(e.btn & 2) ? head_at(e.x, e.y) : -1;
            if (hf >= 0) { u32 bit = hf >= z_nfams ? 1u << 31 : 1u << hf; fam_open ^= bit; icon_sel = last_icon = -1; fam_cabe(bit); draw_bg(); int fin = 0; for (int i = 0; i < nic; i++) fin = MAX(fin, IC[i].x + CW); char lg[120]; snprintf(lg, 120, "[prueba] escritorio categoria %d %s, columnas de %d hasta %d de %d", hf, fam_open & bit ? "abierta" : "cerrada", CW, fin, bg->w); z_log(lg); continue; }
            if (e.btn & 2) { int sx = e.x, sy = e.y; if (k >= 0 && IC[k].kind == 0) app_ctx(IC[k].idx, sx, sy); else if (k >= 0) desk_ctx(IC[k].idx, sx, sy); else { static const char *it[] = {"Nueva carpeta", "Nuevo documento de texto", "Abrir la carpeta Escritorio", "Cambiar el fondo", "Configuración", "Papelera", "Capturar pantalla", "Pegar"}, *ig[] = {"Nueva carpeta", "Nuevo documento de texto", "Abrir la carpeta Escritorio", "Papelera", "Capturar pantalla", "Pegar"}; int gu = guest(); int r = ui_menu(sx, sy, gu ? ig : it, gu ? 6 : 8); if (gu && r >= 3) r = r == 3 ? 5 : r == 4 ? 6 : 7; if (r == 6) { shot_at = z_ms() + 700; continue; } if (r == 7) { a_la_vista(); draw_bg(); char a2[200]; snprintf(a2, 200, "--pegar %s", DESK); z_spawn("/rd/bin/files", a2); continue; } if (r == 0) new_folder(); else if (r == 1) new_doc(); else if (r == 2) z_spawn("/rd/bin/files", DESK); else if (r == 3) launch("config", "fondo"); else if (r == 4) launch("config", 0); else if (r == 5) launch("papelera", 0); } continue; }
            if (k >= 0 && k == last_icon && now - last_click < 700) { if (IC[k].kind == 0) launch(AP(vis[IC[k].idx])->bin, 0); else { char p[160]; desk_path(IC[k].idx, p); z_open_path(p); } last_icon = -1; } else { last_icon = k; last_click = now; } if (k != icon_sel) { icon_sel = k; draw_bg(); } }
    }
}
