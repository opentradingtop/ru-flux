/* Corola: los marcos (<iframe>) de una app. Cada uno es otro proceso de corola que pinta en una ventana de dentro (WF_DENTRO): no sale en
   la pantalla. La app de fuera recoge su imagen, la pone en su <iframe> como si fuera un video, y le pasa el raton y las teclas. Asi, si lo
   de dentro se cuelga o falla, la app sigue. Lo que guarda un marco se borra con el. Los recados (postMessage) van en archivos de
   /rd/tmp, que es memoria. Ver js/90-marcos.js y las ventanas de dentro en rust/ventanas */
#include "prog.h"
#include "pagina.h"
#define NM 8
enum { DIBUJA, RECADO, CARGADO, TAMANO, FIN = 0xFFFFFFFF };   /* key de EV_DENTRO */
static struct marco { int pid, id, w, h, x, y, sucio; float au; u32 mapa; char r[40], k[48]; int san; } M[NM];   /* k: si es una pagina de Internet (pagina.c), su clave */ static int foco, seq, cuenta;
int g_madre, g_hondo, g_sin_guiones;
static void manda(int id, int tipo, int x, int y, u32 key, u32 ch, u32 btn) { zevent e = {tipo, 0, x, y, key, ch, 0, btn}; z_dentro(0, id, &e, 0); }
/* ---------- desde dentro: "marco", la ventana de fuera, medidas, aumento, si van los guiones, cuantos hay encima, archivo, app, nombre y carpeta ---------- */
int marco_abierto(const char *a, char *ruta, int *w, int *h) {
    char *t = strdup(a), *f[10], *p = t; int n = 0; while (n < 10) { f[n++] = p; p = strchr(p, '\t'); if (!p) break; *p++ = 0; } if (n < 10) return -1;
    g_madre = atoi(f[0]); *w = atoi(f[1]); *h = atoi(f[2]); g_au = atoi(f[3]) / 100.0f; g_sin_guiones = atoi(f[4]); g_hondo = atoi(f[5]); snprintf(ruta, 256, "%s.HTM", f[6]); strncpy0(g_dat, f[6], 64); strncpy0(g_id, f[7], 16); strncpy0(g_nom, f[8], 64); strncpy0(g_junto, f[9], 256);
    zwapp q; if (g_id[0] && !z_wapp(g_id, &q)) strcpy(g_dir, q.dir); free(t); return g_madre > 0 && g_au > 0.2f ? 0 : -1; }
void marco_cargado(void) { manda(g_madre, EV_DENTRO, 0, 0, CARGADO, 0, 0); }
/* ---------- desde fuera ---------- */
static int vale(int i) { return i >= 1 && i <= NM && M[i - 1].pid; }
int marco_abre(const char *s, long n, float w, float h, int sin) {
    int i = 0; while (i < NM && M[i].pid) i++; if (i == NM || g_hondo >= 2) return 0; struct marco *m = &M[i]; memset(m, 0, sizeof *m); snprintf(m->r, 40, "/rd/tmp/MARCO%d", W->id * 1000 + ++cuenta % 1000); char r[60], a[700]; snprintf(r, 60, "%s.HTM", m->r); if (z_writefile(r, s, n)) return 0;
    m->w = MAX(1, (int)(w * g_au + 0.5f)); m->h = MAX(1, (int)(h * g_au + 0.5f)); m->au = g_au; snprintf(a, 700, "marco\t%d\t%d\t%d\t%d\t%d\t%d\t%s\t%s\t%s\t%s", W->id, m->w, m->h, (int)(g_au * 100 + 0.5f), sin, g_hondo + 1, m->r, g_id, g_nom, g_junto);
    m->pid = z_spawn("/rd/bin/corola", a); if (m->pid <= 0) { m->pid = 0; z_unlink(r); return 0; } return i + 1; }
static void suelta(struct marco *m);
/* en una pagina de Internet, sus <iframe> son otras paginas: con su proceso, su jaula y, si son de otro sitio, sus propios datos */
static int lanza_pagina(struct marco *m, const char *u, int html, const void *b, long n, const char *met, const char *tipo, const char *de) { m->pid = pag_marco(m->k, u, html, b, n, met, tipo, de, m->san, m->w, m->h); m->id = 0; if (m->pid <= 0) { m->pid = 0; return 0; } snprintf(m->r, 40, "MARCO%d", W->id * 1000 + ++cuenta % 1000); return 1; }
int marco_abre_pagina(const char *u, const void *html, long n, float w, float h, int san) {
    int i = 0; while (i < NM && M[i].pid) i++; if (i == NM || g_hondo >= 2) return 0; struct marco *m = &M[i]; memset(m, 0, sizeof *m); m->w = MAX(1, (int)(w * g_au + 0.5f)); m->h = MAX(1, (int)(h * g_au + 0.5f)); m->au = g_au; m->san = san; return lanza_pagina(m, u, html != 0, html, n, 0, 0, 0) ? i + 1 : 0; }
/* un recado de la ventana para uno de los marcos (o para otro mas adentro) */
static u32 pasados; static void entrega(struct marco *m, const char *cab, const char *b, long n) { if (!m->id) return; char p[96]; snprintf(p, 96, "/rd/tmp/N%s-V%u", m->k, ++pasados); sb_t t = {0}; sb_f(&t, "%s\n", cab); sb_add(&t, b, n); if (!z_writefile(p, t.p, t.n)) manda(m->id, EV_DENTRO, 0, 0, NAVEGA, pasados, 0); free(t.p); }
void marco_pasa(const char *cab, const char *b, long n) { for (int i = 0; i < NM; i++) if (M[i].pid && M[i].k[0] && !strncmp(cab, M[i].k, strlen(M[i].k))) entrega(&M[i], cab, b, n); }
int marco_pasa_foco(const char *orden, const char *b, long n) { if (!foco || !vale(foco) || !M[foco - 1].k[0]) return 0; char c[200]; snprintf(c, 200, "%s\t%s", M[foco - 1].k, orden); entrega(&M[foco - 1], c, b, n); return 1; }
/* y uno de un marco para la ventana. Si es que se va a otra direccion, aqui mismo: se cierra ese proceso y se abre otro en su sitio */
static void sube(int i, u32 num) {
    struct marco *m = &M[i - 1]; char p[96]; snprintf(p, 96, "/rd/tmp/N%s-P%u", m->k, num); long n; char *b = z_readfile(p, &n); z_unlink(p); if (!b) return; int k = strlen(m->k); char *l = strchr(b, '\n'), *f[12]; if (!l || strncmp(b, m->k, k)) { free(b); return; }
    if (b[k] == '\t' && !strncmp(b + k, "\tve\t", 4)) { *l = 0; char *c = strdup(b); int q = 0; for (char *s = c + k + 1; q < 12; ) { f[q++] = s; s = strchr(s, '\t'); if (!s) break; *s++ = 0; }
        if (q > 7 && !strcmp(f[3], "_marco")) { char dir[4200], met[8], tipo[128], de[170]; strncpy0(dir, f[1], 4200); strncpy0(met, f[2], 8); strncpy0(tipo, f[4], 128); strncpy0(de, f[6], 170); z_kill(m->pid); struct marco v = *m; suelta(m); *m = v; m->k[0] = 0; if (!lanza_pagina(m, dir, 0, l + 1, n - (l + 1 - b), met, tipo, de)) memset(m, 0, sizeof *m); free(c); free(b); return; } free(c); *l = '\n'; }
    pag_sube(b, n); free(b); }
/* lo que deja un marco en la memoria (lo de las paginas de Internet lo barre la ventana del navegador): su HTML, sus datos y los recados que no llego a leer. Un segundo despues, cuando ya ha terminado del todo */
static struct { char r[40]; int id; u64 t; } B[16];
static void barre(int k) { char p[64], x[40]; if (!B[k].r[0]) return; snprintf(p, 64, "%s.HTM", B[k].r); z_unlink(p); quita(B[k].r); B[k].r[0] = 0; if (!B[k].id) return; int l = snprintf(x, 40, "RECADO%d-", B[k].id); zdirent d; for (int i = 0; i < 4000 && !z_readdir("/rd/tmp", i, &d);) if (!strncmp(d.name, x, l)) { snprintf(p, 64, "/rd/tmp/%.40s", d.name); if (z_unlink(p)) i++; } else i++; }
void marco_tic(void) { for (int k = 0; k < 16; k++) if (B[k].r[0] && z_ms() > B[k].t) barre(k); for (int i = 0; i < NM; i++) if (M[i].id) M[i].sucio = 1; }
static void suelta(struct marco *m) { if (m->k[0]) { if (foco == m - M + 1) foco = 0; memset(m, 0, sizeof *m); return; } int k = 0; while (k < 15 && B[k].r[0]) k++; barre(k); strcpy(B[k].r, m->r); B[k].id = m->id; B[k].t = z_ms() + 1000; if (foco == m - M + 1) foco = 0; memset(m, 0, sizeof *m); }
void marco_cierra(int i) { if (!vale(i)) return; z_kill(M[i - 1].pid); suelta(&M[i - 1]); }
void marcos_fin(void) { int hay = 0; for (int i = 1; i <= NM; i++) if (vale(i)) { hay |= !M[i - 1].k[0]; marco_cierra(i); } if (hay) z_sleep(60); for (int k = 0; k < 16; k++) barre(k); }
void marco_mapa(int i, u32 mapa) { if (vale(i)) M[i - 1].mapa = mapa; }
static void ajusta(struct marco *m) { manda(m->id, EV_DENTRO, 0, 0, TAMANO, (u32)(m->au * 100 + 0.5f), 0); manda(m->id, EV_RESIZE, m->w, m->h, 0, 0, 0); zw_op(m->id, 3, m->x, m->y); }
void marco_mide(int i, float w, float h, float x, float y) { if (!vale(i)) return; struct marco *m = &M[i - 1]; int nw = MAX(1, (int)(w * g_au + 0.5f)), nh = MAX(1, (int)(h * g_au + 0.5f)), nx = (int)(x * g_au), ny = (int)(y * g_au), otro = nw != m->w || nh != m->h || m->au != g_au; if (!otro && nx == m->x && ny == m->y) return; m->w = nw; m->h = nh; m->x = nx; m->y = ny; m->au = g_au; if (!m->id) return; if (otro) ajusta(m); else zw_op(m->id, 3, nx, ny); }
void marco_raton(int i, int que, float x, float y, int b) { if (!vale(i) || !M[i - 1].id) return; manda(M[i - 1].id, que == 0 ? EV_MOVE : que == 1 ? EV_DOWN : que == 2 ? EV_UP : EV_LEAVE, (int)(x * g_au), (int)(y * g_au), 0, 0, que == 1 || que == 2 ? (b == 0 ? 1 : b == 2 ? 2 : 4) : 0); }
void marco_rueda(int i, float x, float y, double dx, double dy) { if (!vale(i) || !M[i - 1].id) return; const double k = 25400.0 / 96; marco_raton(i, 0, x, y, 0); manda(M[i - 1].id, EV_DESLIZA, 0, 0, (u32)(i32)(dy * k), (u32)(i32)(dx * k), 0); }
void marco_foco(int i) { if (i == foco) return; if (vale(foco)) manda(M[foco - 1].id, EV_BLUR, 0, 0, 0, 0, 0); foco = vale(i) ? i : 0; if (foco && M[foco - 1].id) manda(M[foco - 1].id, EV_FOCUS, 0, 0, 0, 0, 0); }
/* el teclado, si el foco lo tiene un marco: 1 si se lo ha llevado el. F11 sigue siendo de la ventana */
int marco_tecla(const zevent *e) { if (!foco || !vale(foco) || !M[foco - 1].id) return 0; if ((e->type == EV_KEY || e->type == EV_KEYUP) && e->key == 0x44) return 0; z_dentro(0, M[foco - 1].id, e, 0); return 1; }
static void recado_de(char *p, int i, char c, u32 s) { if (g_pagina) snprintf(p, 96, "/rd/tmp/N%s-R%c%u", i ? M[i - 1].k : g_clave, c, s); else snprintf(p, 96, "/rd/tmp/RECADO%d-%c%u", i ? M[i - 1].id : W->id, c, s); }
void marco_di(int i, const void *b, long n) { int id = i ? vale(i) ? M[i - 1].id : 0 : W->id; if (!id || (!i && !g_madre)) return; char p[96]; u32 s = ++seq; recado_de(p, i, i ? 'F' : 'D', s); if (!z_writefile(p, b, n)) manda(i ? id : g_madre, EV_DENTRO, 0, 0, RECADO, s, 0); }
static void a_js(int i, int que, const void *b, long n) { cbv v[3] = { cb_num(i), cb_num(que), CB_NULL }; if (b) { u8 *q; v[2] = cb_bytes_new(JS, -1, n, &q); if (v[2] == CB_EMPTY) return; memcpy(q, b, n); } ap_llama("marco", 3, v); }
void marco_suceso(const zevent *e) {
    int i = 0; if (e->x) {   /* de uno de los de dentro */ for (i = NM; i > 0 && !(M[i - 1].id == e->x && M[i - 1].pid == e->y); i--) ; if (!i && e->key == FIN) for (i = NM; i > 0 && !(M[i - 1].pid == e->y && !M[i - 1].id); i--) ;   /* se ha ido sin decir nada. e->y, su programa: los numeros de ventana se repiten */
        if (!i && e->key != FIN) { zwininfo f; if (!zw_info(e->x, &f)) for (int k = 1; k <= NM; k++) if (vale(k) && !M[k - 1].id && M[k - 1].pid == f.pid && f.pid == e->y) { struct marco *m = &M[(i = k) - 1]; m->id = e->x; if (f.w != m->w || f.h != m->h) ajusta(m); else zw_op(m->id, 3, m->x, m->y); if (foco == k) manda(m->id, EV_FOCUS, 0, 0, 0, 0, 0); break; } } if (!i) return; }
    if (e->key == DIBUJA) { if (i) M[i - 1].sucio = 1; } else if (e->key == FIN) { if (i) { suelta(&M[i - 1]); a_js(i, 3, 0, 0); } }
    else if (e->key == NAVEGA) { if (i) sube(i, e->ch); else pag_recado(e->ch); }
    else if (e->key == TAMANO && !i) { g_au = MAX(20u, e->ch) / 100.0f; }
    else if (e->key == CARGADO) a_js(i, 2, 0, 0);
    else if (e->key == RECADO) { char p[96]; recado_de(p, i, i ? 'D' : 'F', e->ch); long n; u8 *b = z_readfile(p, &n); z_unlink(p); if (b) a_js(i, 1, b, n); free(b); } }
/* las imagenes que hayan cambiado, a sus <iframe> */
void marcos_pinta(void) { static u32 *px; static long cap; for (int i = 0; i < NM; i++) { struct marco *m = &M[i]; if (!m->sucio || !m->id || !m->mapa) continue; m->sucio = 0; for (int k = 0; k < 2; k++) { long r = z_dentro(1, m->id, px, cap); if (r <= 0) break; int w = (int)(r >> 16), h = (int)(r & 0xFFFF); if ((long)w * h > cap) { free(px); cap = (long)w * h; px = malloc(cap * 4); if (!px) { cap = 0; break; } continue; } co_cuadro_video(D, m->mapa, w, h, px); break; } } }
