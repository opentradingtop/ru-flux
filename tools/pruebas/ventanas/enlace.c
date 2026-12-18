/* El gestor de ventanas en C, con las mismas entradas que el de Rust */
#include "wm.c"
static task_t tareas[8]; static proc_t procs[8]; task_t *cur = &tareas[1], *wm_task; u64 ticks;
__typeof__(bi) bi; static struct { int d; zevent_t e; } cola[4096]; static int nc;
void fb_fit_panel(void) {}
void ev_push(task_t *t, const zevent_t *e) { if (nc < 4096) { cola[nc].d = (int)(t - tareas); cola[nc++].e = *e; } }
u32 key_translate(u8 u, int m) { (void)m; return u >= 4 && u < 30 ? u + 93 : 0; }
int proc_kill(int p) { (void)p; return 0; }
static void quien(int p) { tareas[p].proc = &procs[p]; procs[p].pid = p; cur = &tareas[p]; }
void c_inicio(int w, int h) { bi.fb_addr = 1; bi.fb_w = w; bi.fb_h = h; bi.fb_pitch = w * 4; bi.fb_bpp = 32; memset(wins, 0, sizeof wins); nz = 0; focus = grab = hover = dragw = 0; drag_mode = cur_kind = cascade = mbtn = rep_u = 0; ticks = 0; nc = 0; T.title_sc = 1; T.panel_top = 0; wm_init(); }
int c_abre(int p, int x, int y, int w, int h, u32 f, const char *t, u32 color) { quien(p); zwincfg_t c = {x, y, w, h, f, 0}; int id = wm_create(&c, t); if (id > 0) { win_t *v = &wins[id - 1]; for (int i = 0; i < v->cw * v->ch; i++) v->px[i] = color + i * 7; } return id; }
void c_cierra(int p, int id) { quien(p); wm_destroy(id); }
int c_mide(int p, int id, int w, int h, u32 color) { quien(p); int r = wm_resize(id, w, h); if (!r) { win_t *v = &wins[id - 1]; for (int i = 0; i < v->cw * v->ch; i++) v->px[i] = color + i * 7; } return r; }
int c_orden(int p, int id, int op, i64 a, i64 b) { quien(p); return wm_op(id, op, a, b); }
void c_raton(int x, int y, int b, int r) { on_mouse(x, y, b, r); }
void c_tecla(int u, int d) { on_key(u, d); }
void c_tema(int sc, int arriba) { ztheme_t t; wm_theme_get(&t); t.title_sc = sc; t.panel_top = arriba; wm_theme_set(&t); }
void c_colores(const ztheme_t *t) { T = *t; }   /* los de partida son otros en Ru Flux */
void c_tiempo(u64 ms) { ticks += ms; key_repeat(); }
const u32 *c_imagen(void) { dirty(0, 0, scr_w, scr_h); compose(); return bb; }
int c_evento(int *d, zevent_t *e) { static int i; if (i >= nc) { i = nc = 0; return 0; } *d = cola[i].d; *e = cola[i++].e; return 1; }
int c_info(int id, zwininfo_t *o) { return wm_info(id, o); }
