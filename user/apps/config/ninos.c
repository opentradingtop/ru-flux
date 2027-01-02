/* Configuracion > Modo ninos. Entra por #include en user/apps/config.c (solo en 64 bits). Lo que se elige va a NINOS.TXT (user/lib/zninos.c); lo
   aplica el nucleo al entrar en la sesion de los ninos */
static znino N; static int nhoja, ntop, nfoc, nscur; static char nweb[64]; static int NL[80], nnl;
/* los que se pueden dejar o no: ni los de administrar el equipo (el nucleo no los abre), ni los que son para hablar con otros o para otros equipos */
static int n_vale(const char *b) { static const char *const NO[] = {"config", "instalar", "discos", "rescate", "restaurar", "forense", "nube", "clonar", "renueva", "llavero", "redlocal", "remoto", "correo", "lumen", "nectar", "navjs", "impresoras", "acerca", "contactos", "conversor", "flamboyan", "libre", "librea"};
    for (unsigned i = 0; i < sizeof NO / sizeof *NO; i++) if (!strcmp(b, NO[i])) return 0; char p[64]; zdirent d; snprintf(p, 64, "/rd/bin/%s", b); return !z_stat(p, &d); }
static void n_lista(void) {   /* NL: en Programas, el numero en z_apps; en Webs, las anadidas (-1, -2...) y las de la lista que tocan a esa edad */
    nnl = 0; if (!nhoja) { for (int i = 0; i < z_napps && nnl < 80; i++) if (strcmp(z_fams[z_apps[i].fam], "Escuela") && n_vale(z_apps[i].bin) && (strcmp(z_apps[i].bin, "polen") || z_firefox())) NL[nnl++] = i; }
    else { const zninoweb *w; int n = z_ninos_webs(&w); for (int i = 0; i < N.ns; i++) NL[nnl++] = -1 - i; for (int i = 0; i < n && nnl < 80; i++) if (w[i].edad <= N.edad) NL[nnl++] = i; } }
static void n_init(void) { z_ninos_lee(&N); n_lista(); ntop = 0; nfoc = 0; }
#define N_Y 234
#define N_FIL MAX(1, (W->h - N_Y - (nhoja ? 66 : 32)) / 24)
#define N_COL (nhoja ? 2 : 3)
#define N_ANCHO ((W->w - X0 - 12) / N_COL)
static void d_ninos(void) {
    hdr("Modo niños"); int pin = z_sess(0, 0, 0) & 8, ac = N.activo && pin; g_parrafo(W, X0, 50, W->w - X0 - 12, _("Al iniciar sale «Niños» en lugar de «Invitado»: sin PIN, con la Escuela y con los programas y webs que elijas. Sus cosas se guardan aparte."), UI_MUTED);
    ui_button(W, X0, 98, 110, 28, "Activado", ac ? 2 : 0); ui_button(W, X0 + 116, 98, 110, 28, "Desactivado", ac ? 0 : 2);
    if (!pin) g_text(W, X0 + 240, 104, _("Pon antes un PIN: Inicio, tu nombre (arriba)"), 0xB91C1C); else { g_text(W, X0 + 250, 104, _("Edad"), UI_TEXT); for (int i = 8; i <= 14; i++) { char t[4]; snprintf(t, 4, "%d", i); ui_button(W, X0 + 300 + (i - 8) * 40, 98, 36, 28, t, N.edad == i ? 2 : 0); } }
    g_text(W, X0, 140, _("Internet"), UI_TEXT); static const char *const T[] = {"Nada", "Solo la lista", "Filtro familiar"}; for (int i = 0; i < 3; i++) ui_button(W, X0 + 80 + i * 146, 134, 140, 28, T[i], N.web == i ? 2 : 0);
    static const char *const D[] = {"Ningún programa puede salir a Internet.", "Solo se abren las webs marcadas en la hoja Webs. Es lo más seguro.", "Todas menos las de adultos, según el servicio 1.1.1.3 de Cloudflare. Se escapan cosas."}; g_text(W, X0, 170, _(D[N.web]), N.web == 2 ? 0xB45309 : UI_MUTED);
    ui_button(W, X0, 196, 130, 28, "Programas", nhoja ? 0 : 2); ui_button(W, X0 + 136, 196, 130, 28, "Webs", nhoja ? 2 : 0); int fil = N_FIL, por = fil * N_COL; ntop = MAX(0, MIN(ntop, (nnl - 1) / N_COL - fil + 1)); const zninoweb *w; z_ninos_webs(&w); int gris = nhoja && N.web != 1;
    for (int i = 0; i < por && ntop * N_COL + i < nnl; i++) { int k = NL[ntop * N_COL + i], x = X0 + i % N_COL * N_ANCHO, y = N_Y + i / N_COL * 24, si; char t[90];
        if (!nhoja) { si = z_ninos_prog(&N, z_apps[k].bin); strncpy0(t, _(z_apps[k].name), 90); g_icono(W, x + 26, y, 18, z_apps[k].bin, z_apps[k].col); } else if (k < 0) { si = 1; strncpy0(t, N.sitio[-1 - k], 90); } else { si = !z_ninos_quitada(&N, w[k].dominio); snprintf(t, 90, "%s (%s)", w[k].nombre, _(w[k].materia)); }
        int cabe = (N_ANCHO - (nhoja ? 32 : 52)) / 8; if ((int)strlen(t) > cabe && cabe < 90) t[cabe] = 0; g_frame(W, x, y + 1, 16, 16, gris ? UI_LINE : UI_TEXT); if (si) g_rect(W, x + 4, y + 5, 8, 8, gris ? UI_MUTED : UI_ACC); g_text(W, x + (nhoja ? 24 : 50), y + 1, t, gris ? UI_MUTED : k < 0 && nhoja ? UI_ACC : UI_TEXT); }
    if (nnl > por) { char t[60]; snprintf(t, 60, _("%d de %d: la rueda enseña más"), MIN((ntop + fil) * N_COL, nnl), nnl); g_text(W, X0 + 290, 202, t, UI_MUTED); }
    if (nhoja) { int y = W->h - 56; g_text(W, X0, y + 5, _("Añadir una web:"), UI_TEXT); ui_input(W, X0 + 136, y, W->w - X0 - 136 - 112, 26, nweb, nscur, nfoc); ui_button(W, W->w - 104, y, 92, 26, "Añadir", 0); } }
static void n_guarda(const char *q) { int e = z_ninos_guarda(&N); char m[120]; snprintf(m, 120, "[prueba] ninos: %s (activo %d, edad %d, web %d, %d anadidas, %d quitadas): %d", q, N.activo, N.edad, N.web, N.ns, N.nq, e); z_log(m); if (e) snprintf(msg, 120, "%s: %s", _("No se pudo guardar"), z_errstr(e)); }
static void n_anade(void) {   /* "https://www.Ejemplo.com/cosas" -> ejemplo.com */
    char d[64]; const char *p = nweb; while (*p == ' ') p++; const char *q = strstr(p, "://"); if (q) p = q + 3; if (!strncasecmp(p, "www.", 4)) p += 4; int k = 0, pt = 0, mal = 0; for (; *p && *p != '/' && *p != '?' && *p != '#' && *p != ':' && *p != ' ' && k < 63; p++) { char c = *p >= 'A' && *p <= 'Z' ? *p + 32 : *p; pt += c == '.'; mal |= !((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '.' || c == '-'); d[k++] = c; } d[k] = 0;
    if (mal || !pt || k < 4 || d[0] == '.' || d[k - 1] == '.') { strcpy(msg, _("Escribe la dirección de la web, como ejemplo.com")); return; } for (int i = 0; i < N.ns; i++) if (!strcmp(N.sitio[i], d)) { strcpy(msg, _("Esa web ya está")); return; } if (N.ns == 48) { strcpy(msg, _("Ya no caben más webs")); return; }
    strcpy(N.sitio[N.ns++], d); nweb[0] = 0; nscur = 0; n_lista(); ntop = 0; snprintf(msg, 120, _("Añadida: %s y todo lo que cuelga de ella"), d); n_guarda(d); }
static void n_pulsa(int i) {
    int k = NL[i]; char q[80]; if (nhoja && k < 0) { k = -1 - k; snprintf(q, 80, "fuera %s", N.sitio[k]); memmove(N.sitio[k], N.sitio[k + 1], (N.ns - k - 1) * 64); N.ns--; n_lista(); n_guarda(q); return; }
    if (nhoja) { const zninoweb *w; z_ninos_webs(&w); int f = z_ninos_quitada(&N, w[k].dominio); if (f) { memmove(N.sin[f - 1], N.sin[f], (N.nq - f) * 64); N.nq--; } else if (N.nq < 80) strncpy0(N.sin[N.nq++], w[k].dominio, 64); snprintf(q, 80, "%s %s", f ? "pon" : "quita", w[k].dominio); n_guarda(q); return; }
    const char *b = z_apps[k].bin; char o[620] = "", *p = N.prog; int hay = 0; while (*p) { char *c = strchr(p, ','); if (c) *c = 0; if (!strcmp(p, b)) hay = 1; else if (*p) { if (o[0]) strcat(o, ","); strcat(o, p); } if (!c) break; p = c + 1; } if (!hay && strlen(o) + strlen(b) < 590) { if (o[0]) strcat(o, ","); strcat(o, b); }
    strncpy0(N.prog, o, sizeof N.prog); snprintf(q, 80, "%s %s", hay ? "quita" : "pon", b); n_guarda(q); }
static void k_ninos(zevent *e) {
    if (e->type == EV_WHEEL) { ntop -= (int)e->key; return; } if (e->type == EV_KEY && nhoja) { if (e->ch == '\n') n_anade(); else if (nfoc) { ui_input_key(nweb, 63, &nscur, e); msg[0] = 0; } return; } if (e->type != EV_DOWN) return; int pin = z_sess(0, 0, 0) & 8; nfoc = 0;
    if (in(X0, 98, 110, 28, e)) { if (!pin) return; N.activo = 1; n_guarda("activado"); strcpy(msg, _("La próxima vez que se cierre la sesión, saldrá la tarjeta Niños")); return; } if (in(X0 + 116, 98, 110, 28, e)) { N.activo = 0; n_guarda("desactivado"); msg[0] = 0; return; }
    if (pin) for (int i = 8; i <= 14; i++) if (in(X0 + 300 + (i - 8) * 40, 98, 36, 28, e)) { N.edad = i; n_lista(); n_guarda("edad"); return; }
    for (int i = 0; i < 3; i++) if (in(X0 + 80 + i * 146, 134, 140, 28, e)) { N.web = i; n_guarda("internet"); return; }
    for (int i = 0; i < 2; i++) if (in(X0 + i * 136, 196, 130, 28, e)) { nhoja = i; ntop = 0; n_lista(); return; }
    if (nhoja && e->y >= (int)W->h - 56 && e->y < (int)W->h - 30) { if (e->x >= (int)W->w - 104) n_anade(); else if (e->x >= X0 + 136) { nfoc = 1; ui_input_click(W, e, nweb, &nscur); } return; }
    int f = (e->y - N_Y) / 24, c = (e->x - X0) / N_ANCHO, i = (ntop + f) * N_COL + c; if (e->y >= N_Y && f < N_FIL && e->x >= X0 && c < N_COL && i < nnl) n_pulsa(i); }
