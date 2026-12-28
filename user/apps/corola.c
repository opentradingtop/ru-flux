/* Corola: abre una app web (un HTML) como un programa del sistema, sin navegador. "app:ID" es una instalada (user/lib/zwapp.c); una ruta,
   un HTML suelto. El documento lo lleva el motor de rust/corola, el JavaScript es Colibri (user/colibri) y lo que las apps le piden al
   sistema esta en user/corola/sis.c. Aqui, la ventana, el teclado y el raton, los cuadros, el sonido y el bucle */
#include "prog.h"
#include "pagina.h"
zwin *W; char g_id[16], g_dir[64], g_dat[64], g_nom[64], g_junto[256]; float g_au = 1; int g_x, g_y, g_oscuro, g_fin, g_recarga, g_despierto, g_fijo, g_sis; char *g_busca, *g_nuevo; u32 g_mandos; struct mando g_mando[4];
static char *html; static long html_n; static char ruta[256]; static int listo, conw, conh; static float base_au = 1;
/* ---------- reloj, con decimas de milisegundo: el del sistema va de uno en uno y entre medias se cuentan los ciclos ---------- */
static u64 khz, r_ms, r_cic; static double r_ult;
double pl_ahora(void) { u64 m = z_ms(), c = z_cycles(); if (m != r_ms) { r_ms = m; r_cic = c; } double f = khz ? (double)(c - r_cic) / khz : 0; double t = m + (f < 0 ? 0 : f > 0.99 ? 0.99 : f); static double t0; if (t0 == 0) t0 = t - 1; t -= t0; if (t < r_ult) t = r_ult; return r_ult = t; }
/* ---------- lo que dice la app (console.log y los fallos): los errores se guardan con sus datos, para poder mirar que paso ---------- */
static sb_t dicho; static int nerr, ndicho;
void pl_dice(int nivel, const char *s, long n) {
    char b[300]; int l = (int)MIN(n, 230L); while (l > 0 && l < n && (s[l] & 0xC0) == 0x80) l--; snprintf(b, 300, "[corola] %s%.*s", nivel == 2 ? "ERROR " : nivel ? "aviso " : "", l, s); if (!g_callada && (ndicho++ < 60 || nivel == 2)) z_log(b);
    if (nivel == 2) nerr++; if (dicho.n < 60000) { sb_s(&dicho, nivel == 2 ? "ERROR  " : nivel ? "aviso  " : "       "); sb_add(&dicho, s, MIN(n, 2000L)); sb_s(&dicho, "\n"); } }
static void guarda_dicho(void) { if (!nerr || !g_dat[0] || !g_dir[0]) return; cbv f = JS ? ap_llama("faltan", 0, 0) : CB_UNDEF; long n = 0; const char *s = JS ? ap_txt(f, &n) : 0; if (s && n) { sb_s(&dicho, _("\nNo disponible: ")); sb_add(&dicho, s, n); sb_s(&dicho, "\n"); } char p[96]; crea_datos(); snprintf(p, 96, "%s/ERRORES.TXT", g_dat); escribe_dato(p, dicho.p, dicho.n); }
/* ---------- sonido: un hilo que va por delante de los altavoces ---------- */
static volatile int cand, son_hay; void pl_candado(int si) { if (si) while (__sync_lock_test_and_set(&cand, 1)) z_yield(); else __sync_lock_release(&cand); }
#define BL 8
static void sonador(void *x) { (void)x; static float f[BL * 256]; static short o[BL * 256]; u64 pos = 0; const u32 lim = 48 * 4 * 70;   /* 70 ms de adelanto */
    for (;;) { if (!son_vivo) { pos = 0; z_sleep(15); continue; } son_pinta(f, BL); for (int i = 0; i < BL * 256; i++) { float v = f[i] * 32767; o[i] = v > 32767 ? 32767 : v < -32768 ? -32768 : (short)v; }
        const char *p = (const char *)o; long q = sizeof o; int van = 0; while (q > 0 && son_vivo) { long r = z_audio_mezcla(&pos, p, q, lim); if (r < 0) { z_sleep(20); break; } p += r; q -= r; if (q > 0) { z_sleep(4); if (++van > 250) break; } } } }
void pl_son(int si) { if (si && !son_hay) { son_hay = 1; if (z_thread(sonador, 0, 4 << 20) < 0) son_hay = 0; } }
static int oscuro(void) { u32 c = TH.ui_bg; return (c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255) < 1280; }
/* ---------- cuadros: avisar, preguntar y pedir un texto. El texto lo pinta el motor, con sus letras y dibujos ---------- */
static Co *AV; static zwin *cua;
static void cua_pinta(int h, int ah, const char *si, const char *no, char *buf, int cur) {
    co_cuadro(AV, 0); int aw = cua->w - 40; const u32 *p = co_px(AV); g_clear(cua, UI_BG); for (int y = 0; y < ah; y++) memcpy(cua->px + (20 + y) * (long)cua->w + 20, p + (long)y * aw, aw * 4); if (buf) ui_input(cua, 20, h - 94, cua->w - 40, 28, buf, cur, 1);
    int b = MAX(96, g_textw(tr(si)) + 28), x = cua->w - 20 - b; ui_button(cua, x, h - 46, b, 30, si, 2); if (no) { int c = MAX(96, g_textw(tr(no)) + 28); ui_button(cua, x - 10 - c, h - 46, c, 30, no, 0); } zw_present(cua); }
int cuadro(const char *msg, const char *si, const char *no, char *buf, int cap) {
    if (g_pagina) return pag_cuadro(msg, si, no, buf, cap);   /* una pagina no abre ventanas: se lo pide al navegador */
    zsys s; z_sysinfo(&s); int w = MIN(480, (int)s.scr_w - 40), aw = w - 40; if (!AV) { AV = co_nuevo(aw, 100); if (!AV) return 0; letras_en(AV); }
    sb_t h = {0}; sb_f(&h, "<body style=\"margin:0;font:15px/1.45 sans-serif;color:#%06x;background:#%06x;white-space:pre-wrap;overflow-wrap:anywhere\">", UI_TEXT & 0xFFFFFF, UI_BG & 0xFFFFFF); for (const char *p = msg; *p; p++) if (*p == '<') sb_s(&h, "&lt;"); else if (*p == '&') sb_s(&h, "&amp;"); else sb_add(&h, p, 1);
    co_mide(AV, aw, 100, 1); co_html(AV, h.p, h.n); free(h.p); float r[12]; co_medidas(AV, co_cuerpo(AV), r); int ah = (int)r[3] + 1, tope = (int)s.scr_h - 260; ah = ah < 22 ? 22 : ah > tope ? tope : ah; co_mide(AV, aw, ah, 1); int hh = ah + 80 + (buf ? 46 : 0);
    zwininfo in; int x = ((int)s.scr_w - w) / 2, y = ((int)s.scr_h - hh) / 2; if (W && !zw_info(W->id, &in) && !(in.state & 1)) { x = in.x + (in.w - w) / 2; y = in.y + (in.h - hh) / 3; } x = MAX(4, MIN(x, (int)s.scr_w - w - 4)); y = MAX(30, MIN(y, (int)s.scr_h - hh - 40));
    cua = zw_new(g_nom, x, y, w, hh, WF_DECOR); if (!cua) return 0; int cur = buf ? strlen(buf) : 0, res = -1; if (buf) ui_input_selall(buf, &cur); zevent e; cua_pinta(hh, ah, si, no, buf, cur); { char m[200]; snprintf(m, 200, "[prueba] corola: cuadro %d %d %d %d: %.120s", x, y, w, hh, msg); z_log(m); }
    while (res < 0) { if (!z_event(&e, -1)) continue; if (e.type == EV_CLOSE && W && e.win == (u32)W->id) { g_fin = 1 + (e.x == CLOSE_APAGAR_YA); res = 0; break; } if (e.type == EV_REDRAW || e.type == EV_THEME) z_theme_get(&TH); else if (e.win != (u32)cua->id) continue;
        if (e.type == EV_CLOSE) res = no ? 0 : 1; else if (e.type == EV_WHEEL) co_rueda(AV, co_cuerpo(AV), 0, -(i32)e.key * 48.0f);
        else if (e.type == EV_KEY) { if (e.ch == 27) res = no ? 0 : 1; else if (e.ch == '\n') res = 1; else if (buf) ui_input_key(buf, cap, &cur, &e); }
        else if (e.type == EV_DOWN) { int b = MAX(96, g_textw(tr(si)) + 28), bx = w - 20 - b; if (buf && ui_in(e.x, e.y, 20, hh - 94, w - 40, 28)) { if (e.btn & 2) ui_input_menu(cua, buf, cap, &cur, &e); else ui_input_click(cua, &e, buf, &cur); } else if (e.y >= hh - 46 && e.y < hh - 16) { int c = no ? MAX(96, g_textw(tr(no)) + 28) : 0; if (e.x >= bx && e.x < bx + b) res = 1; else if (no && e.x >= bx - 10 - c && e.x < bx - 10) res = 0; } }
        else if (e.type == EV_MOVE || e.type == EV_UP) continue; if (res < 0) cua_pinta(hh, ah, si, no, buf, cur); }
    zw_close(cua); cua = 0; revisa(); return res; }
/* ---------- avisos breves, abajo ---------- */
static char an[300], an_r[420]; static u64 an_t; static int an_x, an_y, an_w;
void anuncio(const char *s, const char *r) { strncpy0(an, s, 300); strncpy0(an_r, r ? r : "", 420); an_t = z_ms() + (r ? 7000 : 5000); char m[400]; snprintf(m, 400, "[prueba] corola: aviso %s", g_callada ? "" : an); z_log(m); }
static void trozo(int x, int y, int w, int h) { if (x < 0) { w += x; x = 0; } if (y < 0) { h += y; y = 0; } w = MIN(w, W->w - x); h = MIN(h, W->h - y); if (w <= 0 || h <= 0 || !D) return; const u32 *p = co_px(D); for (int j = 0; j < h; j++) memcpy(W->px + (long)(y + j) * W->w + x, p + (long)(y + j) * W->w + x, w * 4L); }
static void an_pinta(void) { static int visto; if (!an[0]) { if (visto) { visto = 0; trozo(an_x, an_y, an_w, 38); zw_present_rect(W, an_x, an_y, an_w, 38); } return; }
    int w = MIN(z_rotulo(0, 0, 0, an, 15, 0, 0) + 32, W->w - 20); if (visto) trozo(an_x, an_y, an_w, 38); int vx = an_x, vw = an_w; an_w = w; an_x = (W->w - w) / 2; an_y = W->h - 54; trozo(an_x, an_y, an_w, 38); g_round(W, an_x, an_y, an_w, 38, 8, 0x1F2937); zw_clip(W, an_x + 14, an_y, an_w - 28, 38); z_rotulo(W, an_x + 16, an_y + 10, an, 15, 0xFFFFFF, 0); zw_noclip(W); if (visto && vw > an_w) zw_present_rect(W, vx, an_y, vw, 38); else zw_present_rect(W, an_x, an_y, an_w, 38); visto = 1; }
/* ---------- la pagina ---------- */
static cbv llama0(const char *f) { return ap_llama(f, 0, 0); } static int siz(cbv v) { return JS && v != CB_EMPTY && cb_truthy(v); }
static void medida(void) { conw = W->w; conh = W->h; co_mide(D, conw, conh, g_au); }
static int co_lang;   /* el idioma que sabe el motor */
static int hecho; static int motor(void) { listo = 0; if (ap_abre((int)(W->w / g_au), (int)(W->h / g_au))) { z_log("[corola] no arranca el motor"); return -1; } co_oscuro(D, g_oscuro); co_idioma(D, co_lang = TH.lang); letras_en(D); hecho = 1; return 0; }
static void primeros(void) { if (!hecho) motor(); }   /* mientras llega una pagina de Internet, se va preparando el motor */
static int abre_pagina(void) { double t0 = pl_ahora(); if (!hecho && motor()) return -1; hecho = 0; medida(); double t1 = pl_ahora(); if (g_busca) { cbv q = cb_mkstr(JS, g_busca); ap_llama("base", 1, &q); }
    if (g_pagina) pagina_lista(); const char *s = g_nuevo ? g_nuevo : html; co_html(D, s, g_nuevo ? (long)strlen(g_nuevo) : html_n); double t2 = pl_ahora(); llama0("abre"); double t3 = pl_ahora(); listo = 1; char m[200]; snprintf(m, 200, "[prueba] corola: %s abierta en %d x %d: motor %d, leer %d, guiones %d ms", g_callada ? "privada" : g_nom, W->w, W->h, (int)(t1 - t0), (int)(t2 - t1), (int)(t3 - t2)); z_log(m); return 0; }
/* fin: el programa termina, y el sistema recoge su memoria entera de una vez. Soltarla pieza a pieza (el documento son cientos de miles) tardaba mas cuanto mas
   tiempo llevara abierta la app: en un X220, tras casi tres horas, hubo que cerrarla a la fuerza */
void son_cierra(void); static u64 g_naci;
static void cierra_pagina(int fin) { if (!JS) return; u64 t = z_ms(); llama0("cierra"); guarda_dicho();
    if (fin) { zwininfo v; zproc p[64]; int n = zw_info(W->id, &v) ? 0 : z_procs(p, 64); u64 kb = 0; for (int i = 0; i < n; i++) if (p[i].pid == v.pid) kb = p[i].mem_kb; char m[120]; snprintf(m, 120, "[prueba] corola: guardado en %d ms, abierta %d min, %d MB", (int)(z_ms() - t), (int)((t - g_naci) / 60000), (int)(kb >> 10)); z_log(m); }
    sis_cierra(); if (fin) { son_cierra(); return; } ap_cierra(); listo = 0; g_mandos = 0; z_joy_raw = 0; }
void revisa(void) { zwininfo i; if (W && !zw_info(W->id, &i) && (i.w != W->w || i.h != W->h) && i.w > 0) zw_resized(W, i.w, i.h); }
/* un cuadro: lo que hayan cambiado los guiones, a la ventana. Dice si conviene otro enseguida */
static int primero = 1;
static int pinta(void) {
    if (g_tapada) return 0;
    marcos_pinta(); if (conw != W->w || conh != W->h) { medida(); llama0("mide"); primero |= 2; }
    cbv t = cb_num(pl_ahora()); int sigue = siz(ap_llama("cuadro", 1, &t)); if (co_cuadro(D, pl_ahora())) { size_t n; const u32 *r = co_ids(D, &n); if (W->w == conw && W->h == conh) { const u32 *p = co_px(D); int toca = 0; for (size_t i = 0; i + 3 < n; i += 4) { int x = r[i], y = r[i + 1], w = MIN((int)r[i + 2], W->w - x), h = MIN((int)r[i + 3], W->h - y); if (w <= 0 || h <= 0) continue; for (int j = 0; j < h; j++) memcpy(W->px + (long)(y + j) * W->w + x, p + (long)(y + j) * W->w + x, w * 4L); if (an[0] && y + h > an_y) { toca = 1; } if (!primero) zw_present_rect(W, x, y, w, h); }
            if (primero) { zw_present(W); if (primero & 1) { char m[100]; int sx, sy; zw_screen(W, 0, 0, &sx, &sy); snprintf(m, 100, "[prueba] corola: primer cuadro a los %d ms, en %d,%d", (int)pl_ahora(), sx, sy); z_log(m); } primero = 0; } if (toca) an_pinta(); } }
    llama0("despues"); if (co_movidos(D)) { size_t n; const u32 *l = co_ids(D, &n); cb_obj *o = cb_new_array(JS, 0); u32 *c = malloc(n * 4 + 4); memcpy(c, l, n * 4); for (size_t i = 0; i < n; i++) cb_arr_push(JS, o, ap_nodo(c[i])); free(c); cbv v = cb_objv(o); ap_llama("desplazado", 1, &v); }
    nid i; for (int k = 0; k < 100 && (i = co_aviso(D)); k++) { size_t n; const char *s = co_texto(D, &n); cbv v[2]; v[1] = cb_str_utf8(JS, s, n); v[0] = ap_nodo(i); ap_llama("aviso", 2, v); } return sigue || co_vivo(D); }
/* ---------- teclado ---------- */
static const char *const COD[] = {"Enter","Escape","Backspace","Tab","Space","Minus","Equal","BracketLeft","BracketRight","Backslash","IntlHash","Semicolon","Quote","Backquote","Comma","Period","Slash","CapsLock","F1","F2","F3","F4","F5","F6","F7","F8","F9","F10","F11","F12","PrintScreen","ScrollLock","Pause","Insert","Home","PageUp","Delete","End","PageDown","ArrowRight","ArrowLeft","ArrowDown","ArrowUp","NumLock","NumpadDivide","NumpadMultiply","NumpadSubtract","NumpadAdd","NumpadEnter","Numpad1","Numpad2","Numpad3","Numpad4","Numpad5","Numpad6","Numpad7","Numpad8","Numpad9","Numpad0","NumpadDecimal","IntlBackslash","ContextMenu"};
static const char *const MODK[] = {"ControlLeft","ShiftLeft","AltLeft","MetaLeft","ControlRight","ShiftRight","AltRight","MetaRight"}, *const MODN[] = {"Control","Shift","Alt","Meta","Control","Shift","AltGraph","Meta"};
static char baj[256][8]; static u8 pul[256];
static int tecla(zevent *e) {
    int u = e->key & 255, baja = e->type == EV_KEY; char c[16], k[24] = ""; if (u >= 4 && u < 0x1E) snprintf(c, 16, "Key%c", 'A' + u - 4); else if (u >= 0x1E && u < 0x28) snprintf(c, 16, "Digit%c", "1234567890"[u - 0x1E]); else if (u >= 0x28 && u < 0x28 + (int)(sizeof COD / sizeof *COD)) strcpy(c, COD[u - 0x28]); else if (u >= 0xE0 && u < 0xE8) strcpy(c, MODK[u - 0xE0]); else strcpy(c, "Unidentified");
    u32 ch = e->ch; int mods = e->mods & 7; if (e->mods & 8) mods &= ~6;   /* AltGr escribe: no es Ctrl ni Alt */
    if (u >= 0xE0 && u < 0xE8) strcpy(k, MODN[u - 0xE0]); else if ((ch >= 32 && ch != 127) || (ch && ch < 27 && u >= 4 && u < 0x1E)) { if (ch < 27) ch = ch + (mods & 1 ? 64 : 96); k[pon8(k, ch)] = 0; }
    else if ((u >= 0x28 && u < 0x2C) || (u >= 0x39 && u < 0x54) || u == 0x65) strcpy(k, c); else if (u == 0x58) strcpy(k, "Enter"); else if (!baja && baj[u][0]) strcpy(k, baj[u]); else if (!ch && u) { static const char *const NV[] = {"End","ArrowDown","PageDown","ArrowLeft","Clear","ArrowRight","Home","ArrowUp","PageUp","Insert","Delete"}; strcpy(k, u >= 0x59 && u < 0x64 ? NV[u - 0x59] : "Dead"); } else strcpy(k, "Unidentified");
    int rep = 0; if (baja) { rep = pul[u]; pul[u] = 1; if (strlen(k) < 8) strcpy(baj[u], k); } else pul[u] = 0; cbv v[5]; v[0] = cb_bool(baja); v[1] = cb_mkstr(JS, k); v[2] = cb_mkstr(JS, c); v[3] = cb_num(mods); v[4] = cb_bool(rep); return cb_d(cb_num(siz(ap_llama("tecla", 5, v)))) != 0; }
static void aumenta(int que) { static const float P[] = {0.5f, 0.67f, 0.75f, 0.8f, 0.9f, 1, 1.1f, 1.25f, 1.5f, 1.75f, 2, 2.5f, 3}; int i = 0; float r = g_au / base_au; while (i < 12 && P[i] < r - 0.01f) i++; i = que ? MAX(0, MIN(12, i + que)) : 5; g_au = base_au * P[i]; char b[60]; snprintf(b, 60, _("Tamaño de la página: %d %%"), (int)(P[i] * 100 + 0.5f)); medida(); llama0("mide"); anuncio(b, 0); an_t = z_ms() + 1500; snprintf(b, 60, "%d", (int)(P[i] * 100 + 0.5f)); dato_pon("aumento", b); primero |= 2; }
static void suelta_todo(void) { for (int i = 0; i < 256; i++) if (pul[i]) { zevent e = {EV_KEYUP, 0, 0, 0, i, 0, 0, 0}; tecla(&e); } }
static int pega_archivos(void) {   /* lo copiado en Archivos, sobre la app: como soltarlo encima */
    int n = z_clip_get(0, 0); if (n < 12) return 0; char *t = malloc(n + 1); n = MAX(0, z_clip_get(t, n)); t[n] = 0; if (strncmp(t, "ZFILES1 ", 8)) { free(t); return 0; } cb_obj *o = cb_new_array(JS, 0); int k = 0; char *p = strchr(t, '\n'); while (p && *++p) { char *f = strchr(p, '\n'); if (f) *f = 0; zdirent d; if (*p && !z_stat(p, &d) && !d.is_dir) { cb_arr_push(JS, o, cb_mkstr(JS, p)); k++; } p = f; } free(t); if (!k) return 0; cbv v[3] = { cb_num(g_x / g_au), cb_num(g_y / g_au), cb_objv(o) }; int r = siz(ap_llama("sueltan", 3, v)); if (!r) anuncio(_("Aquí no se pueden soltar archivos: pon el ratón encima de donde van y pega otra vez."), 0); return 1; }
static void menu(void) {
    if (g_pagina) { llama0("menuPagina"); return; }   /* el menu lo ensena el navegador */
    int esc = siz(llama0("teclado")), sx, sy; const char *it[12]; int op[12], k = 0; enum { COPIA, CORTA, PEGA, TODO, IMPR, RECA, MAS, MENOS, NORMAL, ERR };
    if (esc) { it[k] = "Cortar"; op[k++] = CORTA; } it[k] = "Copiar"; op[k++] = COPIA; it[k] = "Pegar"; op[k++] = PEGA; it[k] = "Seleccionar todo"; op[k++] = TODO; it[k] = "Imprimir"; op[k++] = IMPR; it[k] = "Volver a cargar"; op[k++] = RECA; it[k] = "Aumentar"; op[k++] = MAS; it[k] = "Reducir"; op[k++] = MENOS; if (g_au != base_au) { it[k] = "Tamaño normal"; op[k++] = NORMAL; } if (nerr) { it[k] = "Ver los errores de la app"; op[k++] = ERR; }
    zw_screen(W, g_x, g_y, &sx, &sy); int r = ui_menu(sx, sy, it, k); revisa(); if (r < 0) return; cbv v = cb_bool(op[r] == CORTA);
    switch (op[r]) { case COPIA: case CORTA: ap_llama("copia", 1, &v); break; case PEGA: if (!pega_archivos()) llama0("pega"); break; case TODO: llama0("eligeTodo"); break; case IMPR: { cbv s = cb_getp(JS, cb_objv(JS->global), "print"); cb_call_v(JS, s, CB_UNDEF, 0, 0); break; } case RECA: g_recarga = 1; break; case MAS: aumenta(1); break; case MENOS: aumenta(-1); break; case NORMAL: aumenta(0); break; case ERR: { guarda_dicho(); char p[96]; snprintf(p, 96, "%s/ERRORES.TXT", g_dat); z_open_path(p); } } }
/* ---------- sucesos de la ventana ---------- */
static int mueve, mv_mods; static u64 parp; static int parp_on = 1;
static void raton(int que, int x, int y, int b, int mods, int cl) { cbv v[6] = { cb_num(que), cb_num(x / g_au), cb_num(y / g_au), cb_num(b), cb_num(mods & 7), cb_num(cl) }; cbv r = ap_llama("raton", 6, v); if (cb_isnum(r) && cb_d(r) == 2) menu(); }
static void di_mueve(void) { if (mueve) { mueve = 0; raton(0, g_x, g_y, 0, mv_mods, 0); } }
static int suceso(zevent *e) {   /* 1 si hay que cerrar */
    if (e->type == EV_REDRAW || e->type == EV_THEME) { z_theme_get(&TH); if (co_lang != TH.lang) { co_idioma(D, co_lang = TH.lang); primero |= 2; } int o = oscuro(); if (o != g_oscuro) { g_oscuro = o; co_oscuro(D, o); llama0("tema"); } if (!e->win || e->win == (u32)W->id) { revisa(); co_repinta(D); primero |= 2; } return 0; }
    if (e->type == EV_DENTRO && e->win == (u32)W->id) { float au = g_au; marco_suceso(e); if (au != g_au) { medida(); llama0("mide"); primero |= 2; } return 0; }
    if (e->type == EV_JOY) { int i = 0; g_mando[i].hay = 1; g_mando[i].x = e->x; g_mando[i].y = e->y; g_mando[i].b = e->btn; return 0; } if (e->win != (u32)W->id) return 0; if (e->type != EV_MOVE) di_mueve();
    if (e->type == EV_DOWN || e->type == EV_KEY || e->type == EV_UP) g_gesto = z_ms();
    switch (e->type) {
    case EV_CLOSE: if (e->x != CLOSE_APAGAR_YA && siz(llama0("quiereCerrar")) && !cuadro(_("Puede que haya cambios sin guardar en esta app. ¿Cerrarla?"), "Cerrar", "Seguir aquí", 0, 0)) return g_fin != 0; return 1;
    case EV_RESIZE: zw_resized(W, e->x, e->y); break;
    case EV_FOCUS: case EV_BLUR: { cbv v = cb_bool(e->type == EV_FOCUS); if (e->type == EV_BLUR) suelta_todo(); ap_llama("foco", 1, &v); marco_tecla(e); break; }
    case EV_LEAVE: raton(3, g_x, g_y, 0, 0, 0); break;
    case EV_MOVE: g_x = e->x; g_y = e->y; mueve = 1; mv_mods = e->mods; break;
    case EV_DOWN: g_x = e->x; g_y = e->y; if (an[0] && an_r[0] && ui_in(e->x, e->y, an_x, an_y, an_w, 38)) { z_open_path(an_r); an_t = 0; break; } raton(0, g_x, g_y, 0, e->mods, 0); raton(1, g_x, g_y, e->btn & 1 ? 0 : e->btn & 2 ? 2 : 1, e->mods, ui_clicks(e)); parp = z_ms(); parp_on = 1; co_parpadea(D, 1); break;
    case EV_UP: g_x = e->x; g_y = e->y; for (int b = 0; b < 3; b++) if (e->btn & 1u << b) raton(2, g_x, g_y, b == 0 ? 0 : b == 1 ? 2 : 1, e->mods, 1); break;
    case EV_WHEEL: { if (e->mods & 2) { aumenta((i32)e->key > 0 ? 1 : -1); break; } cbv v[5] = { cb_num(g_x / g_au), cb_num(g_y / g_au), cb_num(0), cb_num(-(i32)e->key * 100.0), cb_num(e->mods & 7) }; ap_llama("rueda", 5, v); break; }
    case EV_DESLIZA: { double k = 96 / 25400.0; cbv v[5] = { cb_num(g_x / g_au), cb_num(g_y / g_au), cb_num((i32)e->ch * k), cb_num((i32)e->key * k), cb_num(e->mods & 7) }; if (e->key || e->ch) ap_llama("rueda", 5, v); break; }
    case EV_KEY: case EV_KEYUP: { if (marco_tecla(e)) break; parp = z_ms(); parp_on = 1; co_parpadea(D, 1); if (e->type == EV_KEY && e->ch == 22 && pega_archivos()) break; if (tecla(e) || e->type == EV_KEYUP) break; int c = e->mods & 2, u = e->key;
        if (c && (u == 0x57 || e->ch == '+' || e->ch == '=')) aumenta(1); else if (c && (u == 0x56 || e->ch == '-')) aumenta(-1); else if (c && (u == 0x27 || u == 0x62)) aumenta(0); else if (u == 0x3E || (c && u == 0x15)) g_recarga = 1; else if (u == 0x44) { static int co; co = !siz(llama0("completa")) && !co; zw_op(W->id, 9, co, 0); } else if (u == 0x65) menu(); break; } }
    return g_fin != 0; }
static void guarda_ventana(void) { zwininfo i; if (g_madre || zw_info(W->id, &i) || i.state & 5) return; char b[60]; snprintf(b, 60, "%d %d %d %d %d", i.x, i.y, i.w, i.h, i.state >> 1 & 1); if (!(i.state & 2)) dato_pon("ventana", b); else { char v[60]; if (dato_lee("ventana", v, 60) && strlen(v) > 2) { v[strlen(v) - 1] = '1'; dato_pon("ventana", v); } } }
int main(const char *a) {
    z_sin_galletas = 1; z_theme_get(&TH); zsys s; z_sysinfo(&s); khz = s.tsc_khz; pl_ahora(); g_oscuro = oscuro(); int w = 0, h = 0; base_au = TH.text_sc > 1 ? 1.5f : 1; z_joy_raw = 0;
    if (!strncmp(a, "pagina\t", 7)) { if (pagina_abierta(a + 7, &w, &h)) return 1; base_au = g_au; }   /* una pagina de Internet en Flamboyan: ver user/corola/pagina.c */
    else if (!strncmp(a, "marco\t", 6)) { if (marco_abierto(a + 6, ruta, &w, &h)) return 1; base_au = g_au; }   /* un <iframe> de otra app: ver user/corola/marco.c */
    else if (z_sess(15, "conversor", 0) == 1) { g_sis = 1; strcpy(g_id, "SIS-CONVERSOR"); strncpy0(g_nom, _("Conversor a HTML"), 64); strcpy(ruta, "/rd/res/CONVERSOR.HTML"); w = 1180; h = 760; }   /* el mismo programa con otro nombre (tools/mkinitrd.py): la app que trae el sistema */
    else if (!strncmp(a, "app:", 4)) { zwapp p; if (z_wapp(a + 4, &p)) { cuadro(_("Esta app ya no está instalada."), "Aceptar", 0, 0, 0); return 1; } strcpy(g_id, p.id); strcpy(g_dir, p.dir); strncpy0(g_nom, p.nombre, 64); snprintf(ruta, 256, "%s/APP.HTML", g_dir); w = p.w; h = p.h; snprintf(g_junto, 256, "%s/LIB/JUNTO", g_dir); }
    else { while (*a == ' ') a++; if (!a[0]) { if (!z_pick_file(_("Abrir una app web"), "html,htm", ruta, 256)) return 0; } else strncpy0(ruta, a, 256); snprintf(g_id, 16, "f%08x", z_crc32((const u8 *)ruta, strlen(ruta))); const char *b = strrchr(ruta, '/'); strncpy0(g_nom, b ? b + 1 : ruta, 64); char *q = strrchr(g_nom, '.'); if (q && q > g_nom) *q = 0; strncpy0(g_junto, ruta, 256); q = strrchr(g_junto, '/'); if (q) *q = 0; }
    if (g_pagina) { W = zw_new(g_nom, g_madre, 0, MAX(1, w), MAX(1, h), WF_DENTRO); if (!W) return 1; if (pagina_trae(&html, &html_n, primeros)) { zw_close(W); return 0; } } else {
    if (!g_madre) z_wapp_datos(g_id, g_dat, 0); u8 *b = z_readfile(ruta, &html_n); if (g_madre) z_unlink(ruta); if (!b) { char m[340]; snprintf(m, 340, _("No se puede abrir %s"), ruta); cuadro(m, "Aceptar", 0, 0, 0); return 1; } html = a_utf8(b, &html_n); }
    int x = -1, y = 0, mx = 0; char v[60]; if (!g_madre && dato_lee("ventana", v, 60)) { const char *p = v; int n[5] = {0}; for (int i = 0; i < 5; i++) { n[i] = atoi(p); p = strchr(p, ' '); if (!p) break; p++; } if (n[2] >= 200 && n[3] >= 120) { x = MAX(0, MIN(n[0], (int)s.scr_w - 100)); y = MAX(0, MIN(n[1], (int)s.scr_h - 80)); w = n[2]; h = n[3]; mx = n[4]; } } if (!g_madre) { if (dato_lee("aumento", v, 60) && atoi(v) >= 50) g_au = base_au * atoi(v) / 100.0f; else g_au = base_au; }
    if (g_pagina) ; else if (g_madre) { W = zw_new(g_nom, g_madre, 0, w, h, WF_DENTRO); if (!W) return 1; } else {
    if (w < 200) w = 1080; if (h < 120) h = 720; w = MIN(w, (int)s.scr_w - 20); h = MIN(h, (int)s.scr_h - 90); W = zw_new(g_nom, x, y, w, h, WF_DECOR | WF_RESIZE); if (!W) return 1; SC2(28, W->id, g_nom); zw_op(W->id, 8, 1, 0); zw_op(W->id, 13, 1, 0); if (mx) { zw_op(W->id, 4, 0, 0); revisa(); }
    g_clear(W, g_oscuro ? 0x1F2937 : 0xFFFFFF); { int t = z_rotulo(0, 0, 0, g_nom, 22, 0, 0); if (g_dir[0]) z_wapp_pinta(W, W->w / 2 - 32, W->h / 2 - 60, 64, g_id); z_rotulo(W, (W->w - t) / 2, W->h / 2 + 16, g_nom, 22, g_oscuro ? 0xE5E7EB : 0x475569, 0); } zw_present(W); }
    if (abre_pagina()) { cuadro(_("No hay memoria para abrir esta app."), "Aceptar", 0, 0, 0); return 1; }
    g_naci = z_ms(); zevent e; double sig = 0; int vivo = 1, falta = 1; u64 viendo = 0; int visible = 1, linea = -1; u64 mira = 0;
    for (;;) {
        double f = ap_paso(); sis_red(); if (g_recarga) { g_recarga = 0; if (g_pagina && !g_nuevo) { pag_di("recarga", 0, 0); continue; } if (!g_nuevo) nerr = 0, dicho.n = 0; cierra_pagina(0); primero = 2; if (abre_pagina()) break; free(g_nuevo); g_nuevo = 0; continue; } if (g_fin) break;
        double t = pl_ahora(); if (t >= sig) { di_mueve(); if (an[0] && z_ms() >= an_t) { an[0] = 0; an_pinta(); } else if (an[0]) { static u64 ap; if (ap != an_t) { ap = an_t; an_pinta(); } } vivo = pinta(); falta = 0; sig = t + 15.5; if (g_recarga || g_fin) continue; } else falta = 1;
        u64 n = z_ms(); if (g_despierto && n - viendo > 5000) { viendo = n; z_viendo(); g_despierto &= 1; } sis_sincro(0);
        if (n - parp > 530) { parp = n; if (siz(llama0("teclado"))) { parp_on = !parp_on; co_parpadea(D, parp_on); falta = 1; } else if (!parp_on) co_parpadea(D, parp_on = 1); }
        if (n - mira > 1000) { mira = n; marco_tic(); zwininfo i; if (!zw_info(W->id, &i)) { int q = !(i.state & 1); if (q != visible) { visible = q; cbv c = cb_bool(q); ap_llama("visible", 1, &c); } } znet z; int l = !z_netinfo(&z) && z.up && z.ip; if (l != linea) { if (linea >= 0) { cbv c = cb_bool(l); ap_llama("enLinea", 1, &c); } linea = l; } if (g_mandos && (u32)n - g_mandos > 5000) { g_mandos = 0; z_joy_raw = 0; } }
        double q = 1000; if (vivo || falta || mueve) q = sig - pl_ahora(); if (f >= 0 && f < q) q = f; if (red_viva() && q > 6) q = 6; if (n < parp + 530 && q > (double)(parp + 531 - n)) q = (double)(parp + 531 - n); if (an[0] && an_t > n && q > (double)(an_t - n)) q = (double)(an_t - n);
        int ms = q <= 0 ? 0 : (int)(q + 0.999), fin = 0; for (int k = 0; k < 64 && (g_pagina ? pag_evento(&e, ms) : z_event(&e, ms)); k++) { ms = 0; if ((fin = suceso(&e))) break; if (g_recarga) break; } if (fin) break; }
    guarda_ventana(); cierra_pagina(1); zw_close(W); z_log("[prueba] corola: cerrada"); return 0; }
