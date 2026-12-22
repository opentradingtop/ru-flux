/* Configuracion > Fecha y hora. Entra por #include en user/apps/config.c. A la izquierda el reloj y como se ve; a la derecha la zona, la hora de verano e
   Internet. En una ventana estrecha van en dos hojas */
static char dbuf[16], hbuf[16]; static int dcur, hcur, dfoc, hoja;
static const char *DF[] = {"Sin fecha", "Numérica", "Día y mes", "ISO 8601", "Con día de la semana"};
#define DOS (W->w >= X0 + 380 + 280)
#define RX (DOS ? X0 + 380 : X0)
static int zona_num(void) { char z[48]; z_zona(z, 48); return z_zona_num(z); }
static void utc_txt(int min, char *o) { int m = min < 0 ? -min : min; if (m % 60) snprintf(o, 16, "UTC%c%d:%02d", min < 0 ? '-' : '+', m / 60, m % 60); else snprintf(o, 16, "UTC%c%d", min < 0 ? '-' : '+', m / 60); }
static void casilla(int x, int y, int si, const char *t) { g_frame(W, x, y, 18, 18, UI_TEXT); if (si) g_rect(W, x + 4, y + 4, 10, 10, UI_ACC); g_text(W, x + 26, y + 1, _(t), UI_TEXT); }
static void hhmm(long min, char *o) { u32 t[6]; z_seg_fecha(min * 60, t); z_fmt_time(t, z_cfg_get("reloj24", 1), 0, o, 24); }

/* ---------- elegir la zona: se escribe parte de la ciudad o del pais ---------- */
static int elige_zona(void) {
    zsys s; z_sysinfo(&s); int w = MIN(560, (int)s.scr_w - 20), h = MIN(460, (int)s.scr_h - 60); zwin *d = zw_new("Zona horaria", -1, 0, w, h, WF_DECOR); if (!d) return -1;
    char q[40] = ""; int cur = 0, sel = -1, top = 0, res = -2, *L = malloc(z_zona_n() * sizeof *L), n = 0, filas = (h - 60) / 26, otra = 1, actual = zona_num(); zevent e;
    while (res == -2) {
        if (otra) { otra = 0; char f[40]; z_llano(q, f, 40); n = 0; for (int i = 0; i < z_zona_n(); i++) { char a[120], b[160]; z_zona_nombre(i, a, 120); snprintf(b, 160, "%s %s", a, z_zona_dato(i, 0)); z_llano(b, b, 160); if (strstr(b, f)) { if (sel < 0 ? i == actual : 0) sel = n; L[n++] = i; } }
            if (q[0] || sel < 0) sel = 0; top = MAX(0, MIN(sel - filas / 2, n - filas)); }
        g_clear(d, UI_BG); ui_input(d, 12, 12, w - 24, 26, q, cur, 1); if (!q[0]) g_text(d, 24, 17, _("Escribe una ciudad o un país"), UI_MUTED); long t = z_utc_seg() / 60;
        for (int r = 0; r < filas && top + r < n; r++) { int i = L[top + r], y = 50 + r * 26, m = z_zona_min_de(i, t, z_verano()); char a[120], b[24], u[16], c[48]; if (top + r == sel) g_round(d, 8, y, w - 16, 26, 4, UI_ACC); u32 co = top + r == sel ? 0xFFFFFF : UI_TEXT; z_zona_nombre(i, a, 120); hhmm(t + m, b); utc_txt(m, u); snprintf(c, 48, "%s   %s", u, b); g_text(d, 18, y + 5, a, co); g_text(d, w - 24 - g_textw(c), y + 5, c, co); }
        if (!n) g_text(d, 18, 56, _("No hay ninguna que se llame así"), UI_MUTED); zw_present(d);
        if (!z_event(&e, 5000) || e.win != (u32)d->id) continue;
        if (e.type == EV_CLOSE) res = -1; else if (e.type == EV_WHEEL) top = MAX(0, MIN(top - (int)e.key * 3, n - filas));
        else if (e.type == EV_DOWN && e.y >= 50) { int r = top + (e.y - 50) / 26; if (r < n) res = L[r]; } else if (e.type == EV_DOWN) ui_input_click(d, &e, q, &cur);
        else if (e.type == EV_KEY) { if (e.ch == 27) res = -1; else if (e.ch == '\n') { if (n) res = L[sel]; } else if (e.key == K_UP || e.key == K_DOWN || e.key == K_PGUP || e.key == K_PGDN) { sel += e.key == K_UP ? -1 : e.key == K_DOWN ? 1 : e.key == K_PGUP ? -filas : filas; sel = MAX(0, MIN(sel, n - 1)); if (sel < top) top = sel; if (sel >= top + filas) top = sel - filas + 1; } else if (ui_input_key(q, 40, &cur, &e)) otra = 1; }
    }
    zw_close(d); free(L); return res; }

/* ---------- lo que dijo la ultima vez el programa "hora" ---------- */
static int hora_dijo(char *o1, char *o2) {
    long n; char *b = z_readfile("/rd/tmp/HORA.TXT", &n), *p = b, *f[4] = {0}; o1[0] = o2[0] = 0; for (int i = 0; p && i < 4; i++) { f[i] = p; p = strchr(p, '|'); if (p) *p++ = 0; } if (!f[3]) { free(b); return 0; }
    int e = atoi(f[0]); long iba = atoi(f[2]), hace = (z_utc_seg() - atoi(f[3])) / 60; if (iba < 0) iba = -iba;
    if (e) { snprintf(o1, 100, "%s", _("No se pudo tomar la hora")); snprintf(o2, 100, "%s", e == -13 ? _("Está bloqueado en Conexiones") : e == -74 ? _("Los servidores no coinciden") : z_errstr(e)); free(b); return 1; }
    if (hace < 1) snprintf(o1, 100, "%s", _("En hora. Puesto ahora mismo")); else if (hace < 120) snprintf(o1, 100, _("En hora. Puesto hace %ld min"), hace); else snprintf(o1, 100, _("En hora. Puesto hace %ld h"), hace / 60);
    char q[30]; if (iba < 2) strcpy(q, _("ya iba bien")); else if (iba < 120) snprintf(q, 30, _("iba %ld s mal"), iba); else if (iba < 7200) snprintf(q, 30, _("iba %ld min mal"), iba / 60); else if (iba < 172800) snprintf(q, 30, _("iba %ld h mal"), iba / 3600); else snprintf(q, 30, _("iba %ld días mal"), iba / 86400);
    snprintf(o2, 100, "%s: %s", f[1], q); free(b); return 1; }
static void hora_ya(void) { zrule r[64]; int n = z_guard(1, r, 64), hay = 0; for (int i = 0; i < n; i++) if (!strcmp(r[i].name, "hora")) hay = r[i].pol; if (!hay && z_guard(0, "hora", 1) >= 0) z_rules_save(); z_unlink("/rd/tmp/HORA.TXT"); z_spawn("/rd/bin/hora", ""); }

static void d_reloj(void) {
    u32 now[6]; z_time(now); int h24 = z_cfg_get("reloj24", 1), sg = z_cfg_get("segundos", 0), df = z_cfg_get("fecha", 1); char a[40], b[40]; z_fmt_time(now, h24, 1, a, 40); z_fmt_date(now, 4, b, 40); g_text2(W, X0, 56, a, UI_ACC, 3); g_text(W, X0, 110, b, UI_TEXT); g_text(W, X0, 140, _("Reloj"), UI_MUTED);
    ui_button(W, X0, 158, 110, 26, "24 horas", h24 ? 2 : 0); ui_button(W, X0 + 116, 158, 110, 26, "12 horas", h24 ? 0 : 2); ui_button(W, X0 + 240, 158, 120, 26, sg ? "Con segundos" : "Sin segundos", sg ? 2 : 0); g_text(W, X0, 196, _("Fecha en la barra"), UI_MUTED);
    for (int i = 0; i < 5; i++) { char p[40]; z_fmt_date(now, i, p, 40); char l[80]; snprintf(l, 80, "%s  %s", _(DF[i]), p); ui_button(W, X0, 214 + i * 30, 360, 26, l, df == i ? 2 : 0); }
    g_text(W, X0, 374, _("Cambiar la hora del equipo"), UI_MUTED); g_text(W, X0, 398, _(TH.lang ? "Fecha (mm/dd/aaaa)" : "Fecha (dd/mm/aaaa)"), UI_TEXT); ui_input(W, X0 + 150, 394, 110, 24, dbuf, dcur, dfoc == 1); g_text(W, X0, 428, _("Hora (hh:mm)"), UI_TEXT); ui_input(W, X0 + 150, 424, 110, 24, hbuf, hcur, dfoc == 2); ui_button(W, X0 + 270, 408, 90, 28, "Aplicar", 2); }
static void d_zona(void) {
    int i = zona_num(), ver = z_verano(), red = z_cfg_get("horared", 0), seg, w = z_zona_wifi(&seg), a, b; long t = z_utc_seg() / 60; char n[120], u[16], c[120];
    g_text(W, RX, 140, _("Zona horaria"), UI_MUTED); if (i >= 0) z_zona_nombre(i, n, 120); ui_button(W, RX, 158, 280, 26, i < 0 ? "Sin indicar" : n, 0);
    long cam = i < 0 ? 0 : z_zona_cambio(i, t, &a, &b); int m = i < 0 ? 0 : z_zona_min_de(i, t, ver); utc_txt(m, u); if (i >= 0) { snprintf(c, 120, cam && ver ? m > z_zona_min_de(i, t, 0) ? _("%s, horario de verano") : _("%s, horario de invierno") : "%s", u); g_text(W, RX, 190, c, UI_TEXT); }
    casilla(RX, 212, z_cfg_get("zonaauto", 1), "Cambiarla sola en otro país"); if (w >= 0) snprintf(c, 120, _("Las redes WiFi de aquí dicen: %s"), _(z_zona_dato(w, 2))); else strcpy(c, _("Lo dicen las redes WiFi que se ven")); g_text(W, RX, 234, c, UI_MUTED);
    g_text(W, RX, 262, _("Horario de verano"), UI_MUTED); ui_button(W, RX, 280, 137, 26, "Automático", ver ? 2 : 0); ui_button(W, RX + 143, 280, 137, 26, "No usar", ver ? 0 : 2);
    if (i >= 0 && !cam) g_text(W, RX, 312, _("En esta zona la hora no cambia"), UI_TEXT); else if (i >= 0 && ver) { u32 f[6]; char d[40], x[24], y[24]; z_seg_fecha(cam * 60, f); z_fmt_date(f, 1, d, 40); hhmm(cam + a, x); hhmm(cam + b, y); snprintf(c, 120, _("Próximo cambio: %s"), d); g_text(W, RX, 312, c, UI_TEXT); snprintf(c, 120, _("a las %s serán las %s"), x, y); g_text(W, RX, 330, c, UI_TEXT); } else if (i >= 0) g_text(W, RX, 312, _("Siempre la hora de invierno"), UI_TEXT);
    g_text(W, RX, 358, _("Tomar la hora de Internet"), UI_MUTED); ui_button(W, RX, 376, 56, 26, "Sí", red ? 2 : 0); ui_button(W, RX + 62, 376, 56, 26, "No", red ? 0 : 2); ui_button(W, RX + 128, 376, 152, 26, "Poner en hora ya", 0);
    char l1[100], l2[100]; if (hora_dijo(l1, l2)) { g_text(W, RX, 408, l1, UI_TEXT); g_text(W, RX, 426, l2, UI_MUTED); } else g_text(W, RX, 408, _(red ? "Dos veces al día" : "No se conecta para nada"), UI_MUTED);
    int sup; z_reloj_base(&sup); g_text(W, RX, 454, _("El reloj de este equipo lleva la"), UI_MUTED); ui_button(W, RX, 472, 280, 26, z_reloj_utc(-1) ? "Hora universal (Linux)" : "Hora local (Windows)", 0); }
static void d_fecha(void) { hdr("Fecha y hora"); if (DOS || !hoja) d_reloj(); if (DOS || hoja) d_zona(); if (!DOS) ui_button(W, W->w - 176, 100, 160, 26, hoja ? "Reloj" : "Zona e Internet", 0); }
static void f_init(void) { u32 n[6]; z_time(n); if (TH.lang) snprintf(dbuf, 16, "%02u/%02u/%u", n[4], n[3], n[5]); else snprintf(dbuf, 16, "%02u/%02u/%u", n[3], n[4], n[5]); snprintf(hbuf, 16, "%02u:%02u", n[2], n[1]); dcur = strlen(dbuf); hcur = strlen(hbuf); }
static void f_cambio(const char *que, long v) { char m[90]; z_reloj(); f_init(); snprintf(m, 90, "[prueba] fecha: %s %ld", que, v); z_log(m); z_notify(); }
static void k_reloj(zevent *e) {
    if (in(X0, 158, 110, 26, e)) { z_cfg_set("reloj24", 1); z_notify(); } else if (in(X0 + 116, 158, 110, 26, e)) { z_cfg_set("reloj24", 0); z_notify(); } else if (in(X0 + 240, 158, 120, 26, e)) { z_cfg_set("segundos", !z_cfg_get("segundos", 0)); z_notify(); }
    else if (e->x < X0 + 360 && e->y >= 214 && e->y < 364) { z_cfg_set("fecha", (e->y - 214) / 30); z_notify(); } else if (in(X0 + 150, 394, 110, 24, e)) { dfoc = 1; ui_input_click(W, e, dbuf, &dcur); } else if (in(X0 + 150, 424, 110, 24, e)) { dfoc = 2; ui_input_click(W, e, hbuf, &hcur); }
    else if (in(X0 + 270, 408, 90, 28, e)) { int a = atoi(dbuf), b = atoi(dbuf + 3), y = atoi(dbuf + 6), h = atoi(hbuf), mi = atoi(hbuf + 3); int d = TH.lang ? b : a, m = TH.lang ? a : b; if (d < 1 || d > 31 || m < 1 || m > 12 || y < 2000 || y > 2099 || h > 23 || mi > 59) strcpy(msg, _("Fecha u hora no válida")); else { u32 n[6] = {0, (u32)mi, (u32)h, (u32)d, (u32)m, (u32)y}; z_hora_a_mano(n); strcpy(msg, _("Hora cambiada")); z_log("[prueba] hora cambiada"); z_notify(); } } }
static void k_zona(zevent *e) {
    if (in(RX, 158, 280, 26, e)) { int r = elige_zona(); if (r >= 0) { z_cfg_set("zonaauto", 0); z_zona_pon(r); f_cambio("zona", r); } } else if (in(RX, 210, 280, 22, e)) { int v = !z_cfg_get("zonaauto", 1); z_cfg_set("zonaauto", v); if (v) z_zona_auto(); f_cambio("zona automatica", v); }
    else if (in(RX, 280, 137, 26, e) || in(RX + 143, 280, 137, 26, e)) { int v = e->x < RX + 140; z_cfg_set("verano", v); f_cambio("verano", v); } else if (in(RX, 376, 56, 26, e) || in(RX + 62, 376, 56, 26, e)) { int v = e->x < RX + 60; z_cfg_set("horared", v); if (v) hora_ya(); f_cambio("internet", v); } else if (in(RX + 128, 376, 152, 26, e)) hora_ya();
    else if (in(RX, 472, 280, 26, e)) { z_reloj_utc(!z_reloj_utc(-1)); f_cambio("reloj del equipo, base", z_reloj_base(0)); } }
static void k_fecha(zevent *e) {
    if (e->type == EV_KEY && dfoc) { if (e->ch == '\n') dfoc = 0; else if (dfoc == 1) ui_input_key(dbuf, 12, &dcur, e); else ui_input_key(hbuf, 8, &hcur, e); return; } if (e->type != EV_DOWN) return; dfoc = 0;
    if (!DOS && in(W->w - 176, 100, 160, 26, e)) { hoja = !hoja; return; } if (DOS || !hoja) k_reloj(e); if (DOS || hoja) k_zona(e); }
