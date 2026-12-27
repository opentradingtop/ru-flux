/* Escritor: procesador de textos (DOCX, ODT, PDF con campos para rellenar, TXT, Markdown, HTML y RTF).
   El documento, las paginas, como se pinta y como se guarda estan en Rust (rust/escritor, por las funciones re_* de
   rust/escritor/c.rs); aqui esta la ventana: menus, barra de formato, dialogos y portapapeles.
   En los sistemas de 32 bits y en la Raspberry Pi sigue el Escritor de libros de antes (user/apps/escritor/libro.c). */
#include "z.h"
#if !defined(__x86_64__)
#include "escritor/libro.c"
#else
typedef struct re re;
typedef struct { int negrita, cursiva, subrayado, tachado, familia, tam10; u32 color, fondo; int alto, estilo, alin, lista, nivel, interlineado, pagina, paginas, palabras, en_tabla, parte, zoom, deshacer, cambiado, seleccion, hoja, objeto, desp, total, enlace; } re_estado_t;   /* igual que ReEstado */
re *re_crea(void); void re_idioma(int n); void re_nuevo(re *); int re_abre(re *, const char *ruta); void re_texto(re *, const char *t, const char *titulo); int re_guarda(re *, const char *ruta);
void re_titulo(re *, char *o, int n); void re_meta(re *, const char *titulo, const char *autor); int re_url(re *, char *o, int n);
void re_vista(re *, int w, int h, int zoom); void re_pinta(re *, u32 *px, int paso, int w, int h, int cursor); void re_rueda(re *, int d); void re_estado(re *, re_estado_t *);
int re_tecla(re *, u32 tecla, u32 letra, u32 mods); int re_raton(re *, int tipo, int x, int y, u32 mods, int clics);
int re_formato(re *, int que, int v); void re_enlace(re *, const char *url); void re_escribe(re *, const char *t);
char *re_copia(re *, int cortar); void re_pega(re *, const char *t); int re_busca(re *, const char *t, const char *por, int mayus, int modo);
void re_campo(re *, int tipo, const char *nombre, const char *opciones); int re_campo_info(re *, char *n, int nn, char *v, int nv, char *o, int no);
void re_campo_pon(re *, const char *valor); void re_campo_ajusta(re *, const char *nombre, const char *opciones, int ancho); void re_campo_suelta(re *);
int re_imagen(re *, const char *ruta); int re_imagen_px(re *, const u32 *px, int w, int h); int re_simbolo(re *, u32 c, u32 *px, int paso, int w, int h, u32 color);

#define M1 30          /* barra de menus */
#define M2 38          /* barra de formato */
#define TOP (M1 + M2)
#define PIE 26         /* barra de estado */
#define SB 12          /* barra de desplazamiento */
#define SOLO_COLOCAR 0x100
static zwin *W; static re *R; static re_estado_t ES;
static char ruta[320], carpeta[220], aviso[160], autor[80], qb[120], qr[120];
static int zoom = 100, parp = 1, arr, barra, barra_y0, barra_d0, solo, sobre = -1, qm, zx[4];   /* solo: se guarda solo (ya se guardo a mano) */
static u64 t_cambio, t_guardado, t_aviso;
static void dibuja(void);

static void avisa(const char *s) { strncpy0(aviso, s, sizeof aviso); t_aviso = z_ms(); }
static int dw(void) { return MAX(1, W->w - SB); }
static int dh(void) { return MAX(1, W->h - TOP - PIE); }
static void vista(void) { re_vista(R, dw(), dh(), zoom); }
static int acaba(const char *s, const char *e) { int n = strlen(s), m = strlen(e); if (n < m) return 0; for (int i = 0; i < m; i++) if (tolower((u8)s[n - m + i]) != e[i]) return 0; return 1; }
static const char *nombre_de(const char *p) { const char *b = strrchr(p, '/'); return b ? b + 1 : p; }
static void titulo_ventana(void) { char t[100], v[140]; if (ruta[0]) strncpy0(t, nombre_de(ruta), sizeof t); else { re_titulo(R, t, sizeof t); if (!t[0]) strcpy(t, _("Documento nuevo")); } snprintf(v, sizeof v, "%s - %s", tr("Escritor"), t); zw_title(W->id, v); }
static void prueba(const char *que, const char *p, int r) { char m[400]; snprintf(m, sizeof m, "[prueba] escritor %s %s: %d", que, p, r); z_log(m); }

/* ---------- dialogos ---------- */
/* una pregunta con tres botones: 0 el primero (Intro), 2 el ultimo (Esc) */
static int pregunta(const char *tit, const char *q, const char *a, const char *b, const char *c) {
    const char *bt[3] = {a, b, c}; int bw[3], tw = 0; for (int i = 0; i < 3; i++) { bw[i] = MAX(96, g_textw(tr(bt[i])) + 24); tw += bw[i] + 8; }
    int w = MAX(400, MAX(tw + 24, g_textw(tr(q)) + 40)), h = 118; zsys s; z_sysinfo(&s);
    zwin *d = zw_new(tit, (s.scr_w - w) / 2, (s.scr_h - h) / 2, w, h, WF_DECOR); if (!d) return 2; int r = -1; zevent e;
    while (r < 0) {
        g_clear(d, UI_BG); g_text(d, 20, 26, q, UI_TEXT); int x = w - 16; for (int i = 2; i >= 0; i--) { x -= bw[i]; ui_button(d, x, h - 44, bw[i], 28, bt[i], i == 0 ? 2 : 0); x -= 8; } zw_present(d);
        if (!z_event(&e, -1)) continue; if (e.type == EV_REDRAW && e.win == (u32)W->id) { dibuja(); continue; } if (e.win != (u32)d->id) continue;
        if (e.type == EV_CLOSE || (e.type == EV_KEY && e.key == K_ESC)) r = 2; else if (e.type == EV_KEY && e.key == K_ENTER) r = 0;
        else if (e.type == EV_DOWN) { x = w - 16; for (int i = 2; i >= 0; i--) { x -= bw[i]; if (ui_in(e.x, e.y, x, h - 44, bw[i], 28)) r = i; x -= 8; } }
    }
    zw_close(d); return r;
}
/* colores para el texto y para resaltar: -1 nada, -2 automatico (o sin resaltado) */
static const u32 PAL[40] = {0x000000, 0x404040, 0x595959, 0x7F7F7F, 0xA6A6A6, 0xBFBFBF, 0xD9D9D9, 0xF2F2F2, 0xFFFFFF, 0x1F3864,
    0xC00000, 0xFF0000, 0xFFC000, 0xFFFF00, 0x92D050, 0x00B050, 0x00B0F0, 0x0070C0, 0x002060, 0x7030A0,
    0xFFCCCC, 0xFCE4D6, 0xFFF2CC, 0xFFFFCC, 0xE2EFDA, 0xC6E0B4, 0xDDEBF7, 0xBDD7EE, 0xD9E1F2, 0xE4DFEC,
    0x7F0000, 0x993300, 0x806000, 0x7F7F00, 0x385723, 0x006100, 0x1F4E78, 0x203864, 0x3F3F76, 0x4B2A68};
static int elige_color(int sx, int sy, int fondo) {
    int w = 10 * 24 + 10, h = 36 + 4 * 24 + 6; zwin *m = zw_new("color", sx, sy, w, h, WF_POPUP); if (!m) return -1; int hv = -1, r = -1, go = 1; zevent e;
    while (go) {
        g_clear(m, UI_WHITE); g_frame(m, 0, 0, w, h, UI_LINE); if (hv == 99) g_rect(m, 3, 3, w - 6, 26, UI_ACC2);
        if (fondo) { g_frame(m, 10, 9, 16, 16, UI_LINE); g_line(m, 10, 24, 25, 9, 0xC00000); } else g_rect(m, 10, 9, 16, 16, 0);
        g_text(m, 34, 9, fondo ? "Sin resaltado" : "Automático (negro)", UI_TEXT);
        for (int i = 0; i < 40; i++) { int x = 6 + (i % 10) * 24, y = 36 + (i / 10) * 24; if (i == hv) g_rect(m, x - 2, y - 2, 24, 24, UI_ACC); g_rect(m, x, y, 20, 20, PAL[i]); g_frame(m, x, y, 20, 20, UI_LINE); }
        zw_present(m); if (!z_event(&e, -1) || e.win != (u32)m->id) continue;
        int cx = (e.x - 6) / 24, cy = (e.y - 36) / 24, k = e.y < 32 ? 99 : (e.x >= 6 && e.y >= 36 && cx < 10 && cy < 4) ? cy * 10 + cx : -1;
        if (e.type == EV_MOVE) hv = k; else if (e.type == EV_DOWN) { r = k == 99 ? -2 : k >= 0 ? (int)PAL[k] : -1; go = 0; } else if (e.type == EV_BLUR || (e.type == EV_KEY && e.key == K_ESC)) go = 0;
    }
    zw_close(m); return r;
}
/* cuadricula para elegir filas y columnas de una tabla: filas * 100 + columnas, o 0 */
static int elige_tabla(int sx, int sy) {
    enum { C = 10, F = 8, L = 22 }; int w = C * L + 12, h = F * L + 40; zwin *m = zw_new("tabla", sx, sy, w, h, WF_POPUP); if (!m) return 0; int hf = 0, hc = 0, r = 0, go = 1; zevent e;
    while (go) {
        g_clear(m, UI_WHITE); g_frame(m, 0, 0, w, h, UI_LINE);
        for (int f = 0; f < F; f++) for (int c = 0; c < C; c++) { int x = 6 + c * L, y = 6 + f * L, on = f < hf && c < hc; g_rect(m, x, y, L - 3, L - 3, on ? UI_ACC2 : UI_WHITE); g_frame(m, x, y, L - 3, L - 3, on ? UI_ACC : UI_LINE); }
        char t[40]; if (hf) snprintf(t, sizeof t, _("%d filas x %d columnas"), hf, hc); else strcpy(t, _("Elige el tamaño")); g_text(m, (w - g_textw(t)) / 2, h - 28, t, UI_TEXT);
        zw_present(m); if (!z_event(&e, -1) || e.win != (u32)m->id) continue;
        int c = (e.x - 6) / L + 1, f = (e.y - 6) / L + 1, den = e.x >= 6 && e.y >= 6 && c <= C && f <= F;
        if (e.type == EV_MOVE) { hf = den ? f : 0; hc = den ? c : 0; } else if (e.type == EV_DOWN) { r = den ? f * 100 + c : 0; go = 0; } else if (e.type == EV_BLUR || (e.type == EV_KEY && e.key == K_ESC)) go = 0;
    }
    zw_close(m); return r;
}
/* simbolos, pintados con las letras del documento (los que no tienen, no salen) */
static const u32 SIM[] = {0xA9, 0xAE, 0x2122, 0x20AC, 0xA3, 0xA5, 0xA2, 0xA7, 0xB6, 0xB0, 0xB1, 0xD7, 0xF7, 0x2264, 0x2265, 0x2260, 0x2248, 0x221E, 0x221A, 0x2211, 0x3C0, 0x3A9, 0x3B1, 0x3B2,
    0x3B3, 0x3B4, 0x3BB, 0xB5, 0x2192, 0x2190, 0x2191, 0x2193, 0x2194, 0x21D2, 0x2022, 0x2026, 0x2013, 0x2014, 0xAB, 0xBB, 0xBF, 0xA1, 0x201C, 0x201D, 0x2713, 0x2717, 0x2610, 0x2612,
    0x2605, 0x2606, 0x2665, 0x2666, 0x2663, 0x2660, 0xBD, 0xBC, 0xBE, 0xB2, 0xB3, 0x2030};
static u32 elige_simbolo(int sx, int sy) {
    enum { C = 12, L = 34 }; int n = sizeof SIM / sizeof SIM[0], fl = (n + C - 1) / C, w = C * L + 12, h = fl * L + 12; zwin *m = zw_new("simbolos", sx, sy, w, h, WF_POPUP); if (!m) return 0;
    int hv = -1, go = 1; u32 r = 0; zevent e; u8 hay[64];
    while (go) {
        g_clear(m, UI_WHITE); g_frame(m, 0, 0, w, h, UI_LINE);
        for (int i = 0; i < n; i++) { int x = 6 + (i % C) * L, y = 6 + (i / C) * L; if (i == hv) g_rect(m, x, y, L - 2, L - 2, UI_ACC2); g_frame(m, x, y, L - 2, L - 2, UI_LINE); hay[i] = (u8)re_simbolo(R, SIM[i], m->px + (y + 1) * m->w + x + 1, m->w, L - 4, L - 4, 0x202020); }
        zw_present(m); if (!z_event(&e, -1) || e.win != (u32)m->id) continue;
        int c = (e.x - 6) / L, f = (e.y - 6) / L, k = e.x >= 6 && e.y >= 6 && c < C && f * C + c < n ? f * C + c : -1; if (k >= 0 && !hay[k]) k = -1;
        if (e.type == EV_MOVE) hv = k; else if (e.type == EV_DOWN) { r = k >= 0 ? SIM[k] : 0; go = 0; } else if (e.type == EV_BLUR || (e.type == EV_KEY && e.key == K_ESC)) go = 0;
    }
    zw_close(m); return r;
}
/* buscar (y cambiar): Intro busca el siguiente; Esc cierra */
static void buscar(int cambiar) {
    zsys s; z_sysinfo(&s); int w = 560, h = cambiar ? 172 : 136, cb = strlen(qb), cr = strlen(qr), foc = 0, fin = 0; char m[100] = "";
    zwin *d = zw_new(cambiar ? "Buscar y cambiar" : "Buscar", (s.scr_w - w) / 2, MAX(40, (int)s.scr_h / 6), w, h, WF_DECOR); if (!d) return; zevent e;
    static const char *B1[] = {"Anterior", "Siguiente", "Cerrar"}, *B2[] = {"Anterior", "Siguiente", "Cambiar", "Cambiar todos", "Cerrar"};
    const char **bt = cambiar ? B2 : B1; int nb = cambiar ? 5 : 3, ix = 140, yc = cambiar ? 88 : 52, by = h - 42;
    { int sx, sy; char t[80]; zw_screen(d, 0, 0, &sx, &sy); snprintf(t, sizeof t, "[prueba] escritor buscar %d,%d", sx, sy); z_log(t); }
    while (!fin) {
        g_clear(d, UI_BG); g_text(d, 16, 20, "Buscar:", UI_TEXT); ui_input(d, ix, 14, w - ix - 16, 28, qb, cb, foc == 0);
        if (cambiar) { g_text(d, 16, 56, "Cambiar por:", UI_TEXT); ui_input(d, ix, 50, w - ix - 16, 28, qr, cr, foc == 1); }
        g_rect(d, 16, yc + 2, 16, 16, UI_WHITE); g_frame(d, 16, yc + 2, 16, 16, UI_LINE); if (qm) g_text(d, 20, yc + 2, "x", UI_ACC); g_text(d, 40, yc + 2, "Distinguir mayúsculas y tildes", UI_TEXT);
        g_text(d, w - 16 - g_textw(m), yc + 2, m, UI_ACC);
        int x = 16; for (int i = 0; i < nb; i++) { int bw = MAX(84, g_textw(tr(bt[i])) + 20); ui_button(d, x, by, bw, 28, bt[i], i == 1 ? 2 : 0); x += bw + 8; } zw_present(d);
        if (!z_event(&e, -1)) continue; if (e.type == EV_REDRAW && e.win == (u32)W->id) { dibuja(); continue; } if (e.win != (u32)d->id) continue;
        int act = -1;
        if (e.type == EV_CLOSE) fin = 1;
        else if (e.type == EV_KEY) { if (e.key == K_ESC) fin = 1; else if (e.key == K_ENTER || e.key == K_F1 + 2) act = (e.mods & M_SHIFT) ? 0 : 1; else if (e.key == K_TAB && cambiar) foc = !foc; else if (foc) ui_input_key(qr, sizeof qr - 2, &cr, &e); else ui_input_key(qb, sizeof qb - 2, &cb, &e); }
        else if (e.type == EV_DOWN) {
            if (ui_in(e.x, e.y, ix, 14, w - ix - 16, 28)) { foc = 0; ui_input_click(d, &e, qb, &cb); }
            else if (cambiar && ui_in(e.x, e.y, ix, 50, w - ix - 16, 28)) { foc = 1; ui_input_click(d, &e, qr, &cr); }
            else if (ui_in(e.x, e.y, 12, yc, 300, 22)) qm = !qm;
            else { int x = 16; for (int i = 0; i < nb; i++) { int bw = MAX(84, g_textw(tr(bt[i])) + 20); if (ui_in(e.x, e.y, x, by, bw, 28)) act = i == nb - 1 ? 9 : i; x += bw + 8; } }
        }
        if (act == 9) fin = 1; else if (act >= 0 && qb[0]) {
            int r = re_busca(R, qb, qr, qm, act); t_cambio = z_ms(); if (act == 3) prueba("cambio", qb, r);
            if (act == 3) snprintf(m, sizeof m, _("Cambiados: %d"), r); else strcpy(m, r ? "" : _("No se encuentra"));
            dibuja();
        }
    }
    zw_close(d);
}
static void ayuda(void) {
    static const char *L[] = {"Ctrl+N  documento nuevo        Ctrl+O  abrir", "Ctrl+S  guardar                Ctrl+Mayús+S  guardar como", "Ctrl+P  imprimir               Ctrl+F  buscar     Ctrl+H  buscar y cambiar",
        "Ctrl+Z  deshacer               Ctrl+Y  rehacer", "Ctrl+X  cortar    Ctrl+C  copiar    Ctrl+V  pegar (también imágenes)", "Ctrl+B  negrita   Ctrl+I  cursiva   Ctrl+U  subrayado",
        "Ctrl+L, Ctrl+E, Ctrl+R, Ctrl+J  izquierda, centro, derecha, justificado", "Ctrl+0  texto normal           Ctrl+1 a Ctrl+3  títulos", "Ctrl+K  enlace                 Ctrl+Espacio  quitar el formato",
        "Ctrl+Intro  salto de página    Mayús+Intro  salto de línea", "Tab  más sangría (en una lista) o la celda siguiente (en una tabla)", "Ctrl + rueda del ratón, Ctrl+más, Ctrl+menos  zoom",
        "", "Doble clic en el margen de arriba o de abajo: escribir en la cabecera o el pie.", "Clic en un campo: rellenarlo. Botón derecho: cambiarlo.", "Ctrl+clic en un enlace: abrirlo."};
    int n = sizeof L / sizeof L[0], w = 640, h = n * 20 + 70; zsys s; z_sysinfo(&s); zwin *d = zw_new("Atajos del Escritor", (s.scr_w - w) / 2, (s.scr_h - h) / 2, w, h, WF_DECOR); if (!d) return; zevent e;
    for (;;) {
        g_clear(d, UI_BG); for (int i = 0; i < n; i++) g_text(d, 20, 16 + i * 20, L[i], UI_TEXT); ui_button(d, w - 116, h - 42, 100, 28, "Cerrar", 2); zw_present(d);
        if (!z_event(&e, -1)) continue; if (e.type == EV_REDRAW && e.win == (u32)W->id) { dibuja(); continue; } if (e.win != (u32)d->id) continue;
        if (e.type == EV_CLOSE || (e.type == EV_KEY && (e.key == K_ESC || e.key == K_ENTER)) || (e.type == EV_DOWN && ui_in(e.x, e.y, w - 116, h - 42, 100, 28))) break;
    }
    zw_close(d);
}

/* ---------- archivos ---------- */
static const char *FX[] = {"docx", "odt", "pdf", "txt", "md", "html", "rtf"};
static const char *FN[] = {"Documento de Word (.docx)", "Documento OpenDocument (.odt)", "PDF, con los campos para rellenar (.pdf)", "Solo el texto (.txt)", "Markdown (.md)", "Página web (.html)", "Texto enriquecido (.rtf)"};
static int guarda_en(const char *p) { int r = re_guarda(R, p); prueba("guardo", p, r); return r; }
static void error_guardar(int r) { char m[160]; snprintf(m, sizeof m, _("No se pudo guardar: %s"), z_errstr(r)); avisa(m); ui_confirm("Escritor", m); }
static int guardar_como(int k) {
    if (k < 0) { int sx, sy; zw_screen(W, 8, M1, &sx, &sy); k = ui_menu(sx, sy, FN, 7); if (k < 0) return 0; }
    char t[100], d[240], p[320]; re_titulo(R, t, sizeof t); if (!t[0]) strcpy(t, _("Documento"));
    if (ruta[0]) { strncpy0(d, ruta, sizeof d); char *b = strrchr(d, '/'); if (b) *b = 0; } else strncpy0(d, carpeta, sizeof d);
    snprintf(p, sizeof p, "%s/%s.%s", d, t, FX[k]);
    if (!z_pick_save(k == 2 ? "Exportar a PDF" : "Guardar como", FX[k], p, sizeof p)) return 0;
    int r = guarda_en(p); if (r) { error_guardar(r); return 0; }
    if (k <= 1) { strncpy0(ruta, p, sizeof ruta); solo = 1; t_guardado = z_ms(); titulo_ventana(); avisa(_("Guardado")); }
    else { char m[200]; snprintf(m, sizeof m, _("Exportado: %s"), nombre_de(p)); avisa(m); }
    return 1;
}
static int guardar(void) {
    if (!ruta[0]) return guardar_como(0);
    int r = guarda_en(ruta); if (r) { error_guardar(r); return 0; }
    solo = 1; t_guardado = z_ms(); avisa(_("Guardado")); return 1;
}
/* antes de dejar el documento: 1 si se puede */
static int puede_dejar(void) {
    re_estado(R, &ES); if (!ES.cambiado) return 1;
    int r = pregunta("Escritor", "¿Guardar los cambios del documento?", "Guardar", "No guardar", "Cancelar");
    return r == 0 ? guardar() : r == 1;
}
static void abre(const char *p) {
    int r = re_abre(R, p);
    if (r == -22) { long n; char *d = doc_import(p, &n); if (d) { char t[100]; strncpy0(t, nombre_de(p), sizeof t); char *x = strrchr(t, '.'); if (x) *x = 0; re_texto(R, d, t); free(d); r = 0; } }
    prueba("abrio", p, r);
    if (r) { char m[200]; snprintf(m, sizeof m, _("No se pudo abrir %s"), nombre_de(p)); avisa(m); return; }
    ruta[0] = 0; solo = 0; if (acaba(p, ".docx") || acaba(p, ".odt")) strncpy0(ruta, p, sizeof ruta);
    vista(); titulo_ventana();
}
static void abrir(void) { if (!puede_dejar()) return; char p[320]; strncpy0(p, ruta[0] ? ruta : carpeta, sizeof p); if (z_pick_file("Abrir", "docx,odt,txt,md,zes,rtf,html,htm,doc", p, sizeof p)) abre(p); }
static void nuevo(void) { if (!puede_dejar()) return; re_nuevo(R); ruta[0] = 0; solo = 0; vista(); titulo_ventana(); }
static void imprime(void) {
    z_mkdir("/rd/tmp"); char p[120], a[160]; snprintf(p, sizeof p, "/rd/tmp/escritor-%lu.pdf", (unsigned long)(z_ms() % 100000000));
    if (guarda_en(p)) { avisa(_("No se pudo preparar la impresión")); return; }
    snprintf(a, sizeof a, "--firefox %s", p); z_spawn("/rd/bin/pdf", a); avisa(_("Abriendo la impresión..."));   /* el Lector PDF imprime y lo borra */
}
static void propiedades(void) { char t[100]; re_titulo(R, t, sizeof t); if (!ui_prompt("Propiedades", "Título del documento:", t, sizeof t)) return; if (!ui_prompt("Propiedades", "Autor:", autor, sizeof autor)) return; re_meta(R, t, autor); titulo_ventana(); }
static void autoguarda(u64 now) {
    if (!solo || !ruta[0] || now - t_cambio < 4000 || now - t_guardado < 15000) return;
    re_estado(R, &ES); if (!ES.cambiado) return;
    t_guardado = now; if (!guarda_en(ruta)) avisa(_("Guardado automáticamente"));
}

/* ---------- portapapeles, enlaces, campos ---------- */
static void copia(int cortar) { char *t = re_copia(R, cortar); if (t) { z_clip_set(t, strlen(t)); free(t); } }
static void pega(void) {
    long n = z_clip_get(0, 0); if (n <= 0) return; char *b = malloc(n + 1); if (!b) return; n = z_clip_get(b, n); b[MAX(0, n)] = 0;
    if (n >= 12 && !memcmp(b, "ZIMG", 4)) { int w, h; u32 *px = z_clip_get_img(&w, &h); if (px) { if (re_imagen_px(R, px, w, h)) avisa(_("La imagen no se pudo pegar")); free(px); } }
    else re_pega(R, b);
    free(b);
}
static void abre_enlace(void) { char u[400]; if (re_url(R, u, sizeof u) > 0) { z_spawn("/rd/bin/browser", u); avisa(_("Abriendo el enlace...")); } }
static void enlace(void) {
    char u[400] = "https://"; re_url(R, u, sizeof u);
    if (!ui_prompt("Enlace", "Dirección del enlace (vacía para quitarlo):", u, sizeof u)) return;
    if (!strcmp(u, "https://")) u[0] = 0; re_enlace(R, u);
}
static float decimal(const char *s) { float v = 0, k = 1; int f = 0; for (; *s; s++) { if (*s >= '0' && *s <= '9') { if (f) { k /= 10; v += (*s - '0') * k; } else v = v * 10 + (*s - '0'); } else if (*s == ',' || *s == '.') f = 1; } return v; }
static float cm_a_pt(const char *s) { return decimal(s) * 72.0f / 2.54f; }
static void comas(char *s, char a, char b) { for (; *s; s++) if (*s == a) *s = b; }
static void nuevo_campo(int t) {
    static const char *TI[] = {"Campo de texto", "Casilla para marcar", "Opción", "Lista desplegable", "Sitio para firmar"}, *NI[] = {"Nombre", "Acepto", "Opcion", "Lista", "Firma"};
    char n[100], o[1000] = ""; strncpy0(n, tr(NI[t]), sizeof n);
    if (!ui_prompt(TI[t], t == 2 ? "Grupo (de las opciones que se excluyen entre sí):" : "Nombre del campo:", n, sizeof n)) return;
    if (t == 2 && !ui_prompt(TI[t], "Valor de esta opción:", o, sizeof o)) return;
    if (t == 3) { strcpy(o, tr("Sí,No")); if (!ui_prompt(TI[t], "Opciones, separadas por comas:", o, sizeof o)) return; comas(o, ',', '\n'); }
    re_campo(R, t, n, o); prueba("campo", n, t);
}
static void ajusta_campo(void) {
    char n[100], v[400], o[1000], a[16] = ""; int t = re_campo_info(R, n, sizeof n, v, sizeof v, o, sizeof o); if (t < 0) return;
    if (!ui_prompt("Cambiar el campo", "Nombre del campo:", n, sizeof n)) goto fin;
    comas(o, '\n', ',');
    if ((t == 2 || t == 3) && !ui_prompt("Cambiar el campo", t == 3 ? "Opciones, separadas por comas:" : "Valor de esta opción:", o, sizeof o)) goto fin;
    comas(o, ',', '\n');
    if (t == 0 || t == 3 || t == 4) ui_prompt("Cambiar el campo", "Ancho en centímetros (vacío para dejarlo como está):", a, sizeof a);
    re_campo_ajusta(R, n, o, (int)cm_a_pt(a));
fin: re_campo_suelta(R);
}
/* se pulso un campo de texto o de firma (2) o una lista (3) */
static void rellena(int r, int sx, int sy) {
    char n[100], v[400], o[1000]; int t = re_campo_info(R, n, sizeof n, v, sizeof v, o, sizeof o); if (t < 0) return;
    if (r == 3) { const char *it[24]; int k = 0; char *p = o; while (*p && k < 24) { it[k++] = p; char *e = strchr(p, '\n'); if (!e) break; *e = 0; p = e + 1; } if (k) { int i = ui_menu(sx, sy, it, k); if (i >= 0) re_campo_pon(R, it[i]); } }
    else if (t == 4) { if (ui_prompt("Sitio para firmar", "Nombre de quien firma (la firma se pone después, en el Lector PDF):", v, sizeof v)) re_campo_pon(R, v); }
    else { char q[160]; snprintf(q, sizeof q, "%s:", n[0] ? n : _("Valor")); if (ui_prompt("Rellenar el campo", q, v, sizeof v)) re_campo_pon(R, v); }
    re_campo_suelta(R);
}
static void inserta_imagen(void) {
    char p[320]; z_docdir(p); if (!z_pick_file("Insertar una imagen", "png,jpg,jpeg,gif", p, sizeof p)) return;
    int r = re_imagen(R, p); prueba("imagen", p, r); if (r) avisa(_("No se pudo leer la imagen"));
}
static void fecha(void) { u32 t[6]; z_time(t); char f[80]; if (TH.lang == L_EN) snprintf(f, sizeof f, "%s %u, %u", z_month(t[4]), t[3], t[5]); else snprintf(f, sizeof f, TH.lang == L_DE ? "%u. %s %u" : "%u de %s de %u", t[3], z_month(t[4]), t[5]); re_escribe(R, f); }
static void simbolo(int sx, int sy) { u32 c = elige_simbolo(sx, sy); if (!c) return; char b[8]; int n = 0; if (c < 0x800) { b[n++] = 0xC0 | c >> 6; b[n++] = 0x80 | (c & 63); } else { b[n++] = 0xE0 | c >> 12; b[n++] = 0x80 | ((c >> 6) & 63); b[n++] = 0x80 | (c & 63); } b[n] = 0; re_escribe(R, b); }
static void zoom_paso(int d) {
    static const short Z[] = {25, 33, 50, 67, 75, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400}; int z = zoom ? zoom : ES.zoom, i = 0;
    if (d > 0) { while (i < 14 && Z[i] <= z) i++; } else { i = 14; while (i > 0 && Z[i] >= z) i--; }
    zoom = Z[i]; vista();
}

/* ---------- menus ---------- */
static const char *MENUS[] = {"Archivo", "Editar", "Insertar", "Formato", "Tabla", "Ver (menú)", "Ayuda"};
#define NM 7
static int mx[NM + 1];
static void accion(int a, int sx, int sy);
static void menu(int i) {
    static const char *A[] = {"Nuevo            Ctrl+N", "Abrir...         Ctrl+O", "Guardar          Ctrl+S", "Guardar como...  Ctrl+Mayús+S", "Exportar a PDF...", "Imprimir...      Ctrl+P", "Propiedades...", "Cerrar"};
    static const char *E[] = {"Deshacer         Ctrl+Z", "Rehacer          Ctrl+Y", "Cortar           Ctrl+X", "Copiar           Ctrl+C", "Pegar            Ctrl+V", "Seleccionar todo Ctrl+A", "Buscar...        Ctrl+F", "Buscar y cambiar...  Ctrl+H"};
    static const char *I[] = {"Tabla...", "Imagen...", "Salto de página    Ctrl+Intro", "Índice (tabla de contenidos)", "Número de página", "Total de páginas", "Enlace...          Ctrl+K", "Fecha de hoy", "Símbolo...",
        "Campo de texto...", "Casilla para marcar...", "Opción (una de varias)...", "Lista desplegable...", "Sitio para firmar..."};
    static const char *F[] = {"Tachado", "Superíndice", "Subíndice", "Color del texto...", "Resaltado...", "Quitar el formato  Ctrl+Espacio", "Interlineado...", "Escribir en la cabecera", "Escribir en el pie de página", "Volver al texto    Esc", "Tamaño de la hoja...", "Márgenes..."};
    static const char *T[] = {"Insertar una tabla...", "Añadir una fila debajo", "Añadir una columna a la derecha", "Quitar la fila", "Quitar la columna"};
    static const char *V[] = {"Acercar           Ctrl+más", "Alejar            Ctrl+menos", "Tamaño real (100 %)", "Ajustar al ancho"};
    static const char **M[] = {A, E, I, F, T, V}; static const int N[] = {8, 8, 14, 12, 5, 4};
    if (i == 6) { ayuda(); return; }
    int sx, sy; zw_screen(W, mx[i], M1, &sx, &sy); int k = ui_menu(sx, sy, M[i], N[i]); if (k >= 0) accion(i * 100 + k, sx, sy);
}
static void accion(int a, int sx, int sy) {
    t_cambio = z_ms(); re_estado(R, &ES);
    switch (a) {
    case 0: nuevo(); break; case 1: abrir(); break; case 2: guardar(); break; case 3: guardar_como(-1); break; case 4: guardar_como(2); break; case 5: imprime(); break; case 6: propiedades(); break;
    case 7: if (puede_dejar()) { zw_close(W); z_exit(0); } break;
    case 100: re_formato(R, 27, 0); break; case 101: re_formato(R, 28, 0); break; case 102: copia(1); break; case 103: copia(0); break; case 104: pega(); break;
    case 105: re_tecla(R, 0x04, 0, M_CTRL); break; case 106: buscar(0); break; case 107: buscar(1); break;
    case 200: { int v = elige_tabla(sx, sy); if (v) re_formato(R, 16, v); break; }
    case 201: inserta_imagen(); break; case 202: re_formato(R, 15, 0); break; case 203: re_formato(R, 21, 0); break; case 204: re_formato(R, 22, 0); break; case 205: re_formato(R, 23, 0); break;
    case 206: enlace(); break; case 207: fecha(); break; case 208: simbolo(sx, sy); break;
    case 209: case 210: case 211: case 212: case 213: nuevo_campo(a - 209); break;
    case 300: re_formato(R, 4, 0); break; case 301: re_formato(R, 9, ES.alto == 1 ? 0 : 1); break; case 302: re_formato(R, 9, ES.alto == -1 ? 0 : -1); break;
    case 303: { int c = elige_color(sx, sy, 0); if (c != -1) re_formato(R, 7, c == -2 ? 0 : c); break; }
    case 304: { int c = elige_color(sx, sy, 1); if (c != -1) re_formato(R, 8, c == -2 ? -1 : c); break; }
    case 305: re_formato(R, 29, 0); break;
    case 306: { static const char *L[] = {"Sencillo (1,0)", "1,15", "1,5", "Doble (2,0)"}; static const int V[] = {100, 115, 150, 200}; int k = ui_menu(sx, sy, L, 4); if (k >= 0) re_formato(R, 14, V[k]); break; }
    case 307: re_formato(R, 24, 1); avisa(_("Escribiendo en la cabecera. Esc: volver al texto")); break;
    case 308: re_formato(R, 24, 2); avisa(_("Escribiendo en el pie de página. Esc: volver al texto")); break;
    case 309: re_formato(R, 24, 0); aviso[0] = 0; break;
    case 310: { static const char *L[] = {"A4 (21 x 29,7 cm)", "Carta (21,6 x 27,9 cm)"}; int k = ui_menu(sx, sy, L, 2); if (k >= 0) re_formato(R, 25, k); break; }
    case 311: { static const char *L[] = {"Normales (2,5 cm)", "Estrechos (1,27 cm)", "Anchos (3,8 cm)"}; static const int V[] = {71, 36, 108}; int k = ui_menu(sx, sy, L, 3); if (k >= 0) re_formato(R, 26, V[k]); break; }
    case 400: { int v = elige_tabla(sx, sy); if (v) re_formato(R, 16, v); break; }
    case 401: re_formato(R, 17, 0); break; case 402: re_formato(R, 18, 0); break; case 403: re_formato(R, 19, 0); break; case 404: re_formato(R, 20, 0); break;
    case 500: zoom_paso(1); break; case 501: zoom_paso(-1); break; case 502: zoom = 100; vista(); break; case 503: zoom = 0; vista(); break;
    /* menu del boton derecho */
    case 900: ajusta_campo(); break; case 901: re_formato(R, 30, 125); break; case 902: re_formato(R, 30, 80); break; case 903: abre_enlace(); break;
    }
    titulo_ventana();
}
static void contexto(zevent *e) {
    if (!ES.seleccion) re_raton(R, 0, e->x, e->y - TOP, SOLO_COLOCAR, 1);
    re_estado(R, &ES); const char *it[14]; int ac[14], n = 0;
#define IT(s, a) (it[n] = (s), ac[n++] = (a))
    IT("Cortar", 102); IT("Copiar", 103); IT("Pegar", 104);
    if (ES.objeto >= 0 && ES.objeto <= 4) IT("Cambiar el campo...", 900);
    if (ES.objeto == 10) { IT("Imagen más grande", 901); IT("Imagen más pequeña", 902); }
    if (ES.en_tabla) { IT("Añadir una fila debajo", 401); IT("Añadir una columna a la derecha", 402); IT("Quitar la fila", 403); IT("Quitar la columna", 404); }
    IT(ES.enlace ? "Cambiar el enlace..." : "Enlace...", 206); if (ES.enlace) IT("Abrir el enlace", 903);
#undef IT
    int sx, sy; zw_screen(W, e->x, e->y, &sx, &sy); int k = ui_menu(sx, sy, it, n); if (k >= 0) accion(ac[k], sx, sy);
}

/* ---------- barra de formato ---------- */
enum { B_ESTILO, B_LETRA, B_TAM, B_NEG, B_CUR, B_SUB, B_TACH, B_COLOR, B_RESALTA, B_IZQ, B_CEN, B_DCHA, B_JUST, B_VIN, B_NUM, B_MENOS, B_MAS, B_TABLA, B_IMAGEN, B_DESHAZ, B_REHAZ, B_BUSCA, NB };
static const short BW[NB] = {136, 84, 52, 30, 30, 30, 34, 34, 34, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30};
static const u8 HUECO[NB] = {0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 1};
static const char *PISTA[NB] = {"Estilo del párrafo (Ctrl+0 normal, Ctrl+1 a Ctrl+3 títulos)", "Tipo de letra", "Tamaño de la letra", "Negrita (Ctrl+B)", "Cursiva (Ctrl+I)", "Subrayado (Ctrl+U)", "Tachado",
    "Color del texto", "Resaltar", "Alinear a la izquierda (Ctrl+L)", "Centrar (Ctrl+E)", "Alinear a la derecha (Ctrl+R)", "Justificar (Ctrl+J)", "Lista con viñetas", "Lista numerada",
    "Menos sangría (Mayús+Tab)", "Más sangría (Tab)", "Insertar una tabla", "Insertar una imagen", "Deshacer (Ctrl+Z)", "Rehacer (Ctrl+Y)", "Buscar y cambiar (Ctrl+F)"};
static const char *ESTILOS[] = {"Normal", "Título", "Subtítulo", "Título 1", "Título 2", "Título 3", "Cita", "Código"};
static int bx[NB], by0 = M1 + 5, bh = 28;
static void caja(int x, int y, int w, int h, int on) { g_round(W, x, y, w, h, 3, on ? UI_ACC : UI_LINE); g_round(W, x + 1, y + 1, w - 2, h - 2, 2, on ? UI_ACC2 : UI_WHITE); }
static void cifra(int x, int y, int d, u32 c) { static const u16 F[] = {0, 0x2C97, 0x73E7, 0x73CF}; for (int j = 0; j < 5; j++) for (int i = 0; i < 3; i++) if (F[d] >> (14 - j * 3 - i) & 1) g_pixel(W, x + i, y + j, c); }
static void icono(int b, int x, int y, u32 c) {
    int cx = x + 15, cy = y + 14;
    switch (b) {
    case B_NEG: g_textb(W, cx - 4, cy - 8, Z3("N", "B", "F"), c); break;
    case B_CUR: { const u8 *g = z_glyph(Z3('C', 'I', 'K')); for (int j = 0; j < 16; j++) for (int i = 0; i < 8; i++) if (g[j] & (0x80 >> i)) g_pixel(W, cx - 4 + i + (15 - j) / 4 - 2, cy - 8 + j, c); break; }
    case B_SUB: g_text(W, cx - 4, cy - 9, TH.lang ? "U" : "S", c); g_rect(W, cx - 5, cy + 7, 10, 1, c); break;
    case B_TACH: g_text(W, cx - 12, cy - 8, "abc", c); g_rect(W, cx - 13, cy, 26, 1, c); break;
    case B_COLOR: g_text(W, cx - 4, cy - 11, "A", c); g_rect(W, cx - 7, cy + 5, 14, 4, ES.color & 0xFFFFFF); break;
    case B_RESALTA: g_rect(W, cx - 9, cy + 5, 18, 4, ES.fondo >> 24 ? 0xFFFF00 : ES.fondo & 0xFFFFFF); g_text(W, cx - 8, cy - 11, "ab", c); break;
    case B_IZQ: case B_CEN: case B_DCHA: case B_JUST: { static const u8 L[] = {14, 9, 14, 7}; for (int i = 0; i < 4; i++) { int l = b == B_JUST ? 14 : L[i], x0 = b == B_IZQ || b == B_JUST ? cx - 7 : b == B_CEN ? cx - l / 2 : cx + 7 - l; g_rect(W, x0, cy - 6 + i * 4, l, 2, c); } break; }
    case B_VIN: case B_NUM: for (int i = 0; i < 3; i++) { int yy = cy - 7 + i * 5; if (b == B_VIN) g_rect(W, cx - 8, yy + 1, 2, 2, c); else cifra(cx - 9, yy, i + 1, c); g_rect(W, cx - 3, yy + 2, 11, 1, c); } break;
    case B_MENOS: case B_MAS: for (int i = 0; i < 4; i++) { int corta = i == 1 || i == 2; g_rect(W, corta ? cx - 1 : cx - 8, cy - 6 + i * 4, corta ? 9 : 16, 1, c); }
        for (int k = 0; k < 4; k++) { int a = b == B_MAS ? 3 - k : k; g_rect(W, cx - 8 + k, cy - a, 1, 2 * a + 1, c); } break;
    case B_TABLA: g_frame(W, cx - 9, cy - 7, 18, 14, c); g_rect(W, cx - 9, cy - 2, 18, 1, c); g_rect(W, cx - 9, cy + 2, 18, 1, c); g_rect(W, cx - 3, cy - 7, 1, 14, c); g_rect(W, cx + 3, cy - 7, 1, 14, c); break;
    case B_IMAGEN: g_frame(W, cx - 9, cy - 7, 18, 14, c); g_circle(W, cx + 4, cy - 3, 2, c, 1); g_line(W, cx - 8, cy + 5, cx - 3, cy - 1, c); g_line(W, cx - 3, cy - 1, cx + 1, cy + 3, c); g_line(W, cx + 1, cy + 3, cx + 3, cy + 1, c); g_line(W, cx + 3, cy + 1, cx + 8, cy + 5, c); break;
    case B_DESHAZ: case B_REHAZ: { int s = b == B_DESHAZ ? 1 : -1; g_line(W, cx - 6 * s, cy - 3, cx + 4 * s, cy - 3, c); g_line(W, cx + 4 * s, cy - 3, cx + 7 * s, cy, c); g_line(W, cx + 7 * s, cy, cx + 4 * s, cy + 4, c); g_line(W, cx + 4 * s, cy + 4, cx - 3 * s, cy + 4, c);
        g_line(W, cx - 6 * s, cy - 3, cx - 3 * s, cy - 6, c); g_line(W, cx - 6 * s, cy - 3, cx - 3 * s, cy, c); break; }
    case B_BUSCA: g_circle(W, cx - 2, cy - 2, 5, c, 0); g_line(W, cx + 2, cy + 2, cx + 7, cy + 7, c); g_line(W, cx + 3, cy + 2, cx + 7, cy + 6, c); break;
    }
}
static void lista_boton(int x, int y, int w, const char *t) { caja(x, y, w, bh, 0); zw_clip(W, x + 2, y, w - 18, bh); g_text(W, x + 8, y + 6, t, UI_TEXT); zw_noclip(W); g_glyph(W, x + w - 14, y + 6, 31, UI_MUTED); }
static void barra_formato(void) {
    g_rect(W, 0, M1, W->w, M2, UI_BG); g_rect(W, 0, TOP - 1, W->w, 1, UI_LINE);
    int x = 8; char t[24];
    for (int b = 0; b < NB; b++) {
        if (HUECO[b]) { g_rect(W, x + 3, by0 + 4, 1, bh - 8, UI_LINE); x += 8; }
        bx[b] = x; if (x + BW[b] > W->w - 4) { bx[b] = -1000; continue; }
        if (b == B_ESTILO) lista_boton(x, by0, BW[b], ESTILOS[MIN(7, MAX(0, ES.estilo))]);
        else if (b == B_LETRA) { static const char *F[] = {"Sans", "Serif", "Mono"}; lista_boton(x, by0, BW[b], F[MIN(2, MAX(0, ES.familia))]); }
        else if (b == B_TAM) { if (ES.tam10 % 10) snprintf(t, sizeof t, "%d,%d", ES.tam10 / 10, ES.tam10 % 10); else snprintf(t, sizeof t, "%d", ES.tam10 / 10); lista_boton(x, by0, BW[b], t); }
        else {
            int on = (b == B_NEG && ES.negrita) || (b == B_CUR && ES.cursiva) || (b == B_SUB && ES.subrayado) || (b == B_TACH && ES.tachado) || (b >= B_IZQ && b <= B_JUST && ES.alin == b - B_IZQ) || (b == B_VIN && ES.lista == 1) || (b == B_NUM && ES.lista == 2);
            caja(x, by0, BW[b], bh, on); icono(b, x + (BW[b] - 30) / 2, by0, UI_TEXT);
        }
        x += BW[b] + 3;
    }
}
static int boton_en(int x, int y) { if (y < by0 || y >= by0 + bh) return -1; for (int b = 0; b < NB; b++) if (bx[b] >= 0 && x >= bx[b] && x < bx[b] + BW[b]) return b; return -1; }
static void boton(int b) {
    int sx, sy; zw_screen(W, bx[b], by0 + bh, &sx, &sy); t_cambio = z_ms();
    switch (b) {
    case B_ESTILO: { int k = ui_menu(sx, sy, ESTILOS, 8); if (k >= 0) re_formato(R, 10, k); break; }
    case B_LETRA: { static const char *F[] = {"Sans (Liberation Sans)", "Serif (Liberation Serif)", "Mono (Liberation Mono)"}; int k = ui_menu(sx, sy, F, 3); if (k >= 0) re_formato(R, 5, k); break; }
    case B_TAM: { static const char *T[] = {"8", "9", "10", "11", "12", "14", "16", "18", "20", "24", "28", "32", "36", "48", "72", "Otro..."}; int k = ui_menu(sx, sy, T, 16); if (k < 0) break;
        if (k < 15) re_formato(R, 6, atoi(T[k]) * 10); else { char v[12] = ""; if (ui_prompt("Tamaño de la letra", "Tamaño en puntos (por ejemplo 13 o 10,5):", v, sizeof v) && v[0]) re_formato(R, 6, (int)(decimal(v) * 10 + 0.5f)); } break; }
    case B_NEG: case B_CUR: case B_SUB: case B_TACH: re_formato(R, 1 + b - B_NEG, 0); break;
    case B_COLOR: { int c = elige_color(sx, sy, 0); if (c != -1) re_formato(R, 7, c == -2 ? 0 : c); break; }
    case B_RESALTA: { int c = elige_color(sx, sy, 1); if (c != -1) re_formato(R, 8, c == -2 ? -1 : c); break; }
    case B_IZQ: case B_CEN: case B_DCHA: case B_JUST: re_formato(R, 11, b - B_IZQ); break;
    case B_VIN: re_formato(R, 12, 1); break; case B_NUM: re_formato(R, 12, 2); break;
    case B_MENOS: re_formato(R, 13, 0); break; case B_MAS: re_formato(R, 13, 1); break;
    case B_TABLA: { int v = elige_tabla(sx, sy); if (v) re_formato(R, 16, v); break; }
    case B_IMAGEN: inserta_imagen(); break;
    case B_DESHAZ: re_formato(R, 27, 0); break; case B_REHAZ: re_formato(R, 28, 0); break;
    case B_BUSCA: buscar(1); break;
    }
}

/* ---------- pintar ---------- */
static void barra_menus(void) {
    g_rect(W, 0, 0, W->w, M1, UI_PANEL); g_rect(W, 0, M1 - 1, W->w, 1, UI_LINE);
    int x = 6; for (int i = 0; i < NM; i++) { mx[i] = x; int w = g_textw(tr(MENUS[i])) + 20; g_text(W, x + 10, 7, MENUS[i], UI_TEXT); x += w; } mx[NM] = x;
    char t[160], n[100]; if (ruta[0]) strncpy0(n, nombre_de(ruta), sizeof n); else { re_titulo(R, n, sizeof n); if (!n[0]) strcpy(n, _("Documento nuevo")); }
    snprintf(t, sizeof t, ES.cambiado ? _("%s (sin guardar)") : "%s", n); int tw = g_textw(t), tx = MAX(x + 20, W->w - tw - 12);
    zw_clip(W, x + 10, 0, W->w - x - 10, M1); g_text(W, tx, 7, t, UI_MUTED); zw_noclip(W);
}
static void barra_estado(void) {
    int y = W->h - PIE; g_rect(W, 0, y, W->w, PIE, UI_PANEL); g_rect(W, 0, y, W->w, 1, UI_LINE);
    char t[200]; int x = 10; snprintf(t, sizeof t, _("Página %d de %d"), ES.pagina, ES.paginas); x += g_text(W, x, y + 5, t, UI_TEXT) + 24;
    snprintf(t, sizeof t, ES.palabras == 1 ? _("%d palabra") : _("%d palabras"), ES.palabras); x += g_text(W, x, y + 5, t, UI_TEXT) + 24;
    if (ES.parte) { x += g_text(W, x, y + 5, ES.parte == 1 ? "Cabecera (Esc: volver al texto)" : "Pie de página (Esc: volver al texto)", UI_ACC) + 24; }
    int zw0 = W->w - 250; zw_clip(W, x, y, MAX(0, zw0 - x - 8), PIE);
    if (sobre >= 0) g_text(W, x, y + 5, PISTA[sobre], UI_MUTED); else if (aviso[0] && z_ms() - t_aviso < 8000) g_text(W, x, y + 5, aviso, UI_ACC);
    zw_noclip(W);
    /* zoom: [-] 100 % [+] [Ancho] */
    zx[0] = zw0 + 40; zx[1] = zx[0] + 92; zx[2] = zx[1] + 30;
    ui_button(W, zx[0], y + 3, 26, 20, "-", 0); snprintf(t, sizeof t, "%d %%", ES.zoom); g_text(W, zx[0] + 30 + (58 - g_textw(t)) / 2, y + 5, t, UI_TEXT); ui_button(W, zx[1], y + 3, 26, 20, "+", 0);
    ui_button(W, zx[2], y + 3, 72, 20, "Ancho", zoom == 0);
}
static int barra_pos(int *ty, int *th) {
    int h = dh(); if (ES.total <= h) { *ty = TOP; *th = h; return 0; }
    *th = MAX(28, (int)((long)h * h / ES.total)); *ty = TOP + (int)((long)(h - *th) * ES.desp / (ES.total - h)); return 1;
}
static void barra_despl(void) {
    int x = W->w - SB, ty, th; g_rect(W, x, TOP, SB, dh(), 0xE4E6EA); g_rect(W, x, TOP, 1, dh(), UI_LINE);
    if (barra_pos(&ty, &th)) g_round(W, x + 2, ty + 2, SB - 4, th - 4, 3, barra ? UI_ACC : 0xA8ADB5);
}
static void dibuja(void) {
    re_estado(R, &ES);
    re_pinta(R, W->px + TOP * W->w, W->w, dw(), dh(), parp);
    re_estado(R, &ES);
    barra_menus(); barra_formato(); barra_despl(); barra_estado();
    zw_present(W);
}

/* ---------- teclado y raton ---------- */
static void tecla(zevent *e) {
    u32 k = e->key, m = e->mods; int ctrl = (m & M_CTRL) && !(m & M_ALT), sh = m & M_SHIFT;
    parp = 1; t_cambio = z_ms(); sobre = -1;
    if (ctrl) switch (k) {
        case 0x16: if (sh) guardar_como(-1); else guardar(); return;
        case 0x12: abrir(); return; case 0x11: nuevo(); return; case 0x13: imprime(); return;
        case 0x09: buscar(0); return; case 0x0B: buscar(1); return;
        case 0x06: copia(0); return; case 0x1B: copia(1); return; case 0x19: pega(); return;
        case 0x0E: enlace(); return; case 0x2C: re_formato(R, 29, 0); return;
        case 0x57: case 0x30: case 0x2E: zoom_paso(1); return;
        case 0x56: case 0x38: case 0x2D: zoom_paso(-1); return;
    }
    if (k == K_F1) { ayuda(); return; }
    if (k == K_F1 + 2) { if (qb[0]) { if (!re_busca(R, qb, "", qm, sh ? 1 : 0)) avisa(_("No se encuentra")); } else buscar(0); return; }
    if (k == K_ESC) { re_estado(R, &ES); if (ES.parte) { re_formato(R, 24, 0); aviso[0] = 0; return; } }
    re_tecla(R, k, e->ch, m & 15);
}
static void pulsa(zevent *e) {
    t_cambio = z_ms(); parp = 1;
    if (e->y < M1) { for (int i = 0; i < NM; i++) if (e->x >= mx[i] && e->x < mx[i + 1]) { menu(i); return; } return; }
    if (e->y < TOP) { int b = boton_en(e->x, e->y); if (b >= 0) boton(b); return; }
    if (e->y >= W->h - PIE) {
        int y = W->h - PIE + 3; if (ui_in(e->x, e->y, zx[0], y, 26, 20)) zoom_paso(-1); else if (ui_in(e->x, e->y, zx[1], y, 26, 20)) zoom_paso(1); else if (ui_in(e->x, e->y, zx[2], y, 72, 20)) { zoom = zoom ? 0 : 100; vista(); }
        return;
    }
    if (e->x >= W->w - SB) { int ty, th; if (!barra_pos(&ty, &th)) return; if (e->y >= ty && e->y < ty + th) { barra = 1; barra_y0 = e->y; barra_d0 = ES.desp; } else re_rueda(R, e->y < ty ? -dh() * 9 / 10 : dh() * 9 / 10); return; }
    if (e->btn & 2) { contexto(e); return; }
    int clics = ui_clicks(e), r = re_raton(R, 0, e->x, e->y - TOP, e->mods & 15, clics);
    if (r >= 2) { int sx, sy; zw_screen(W, e->x, e->y + 8, &sx, &sy); dibuja(); rellena(r, sx, sy); return; }
    arr = 1;
    if (e->mods & M_CTRL) { re_estado(R, &ES); if (ES.enlace && !ES.seleccion) { arr = 0; abre_enlace(); } }
}

int main(const char *a) {
    int imprimir; a = z_print_arg(a, &imprimir);
    char base[120]; z_docdir(base); snprintf(carpeta, sizeof carpeta, "%s/ESCRITOR", base); z_mkdir(carpeta);
    zsys s; z_sysinfo(&s); W = zw_new("Escritor", -1, 0, MIN(1120, (int)s.scr_w - 40), MIN(780, (int)s.scr_h - 60), WF_DECOR | WF_RESIZE); if (!W) return 1;
    re_idioma(TH.lang); R = re_crea(); vista(); if (a[0]) abre(a); titulo_ventana(); dibuja(); { int sx, sy; char m[80]; zw_screen(W, 0, 0, &sx, &sy); snprintf(m, sizeof m, "[prueba] escritor listo %d,%d", sx, sy); z_log(m); }
    if (imprimir) imprime();
    zevent e;
    for (;;) {
        int g = z_event(&e, 530); u64 now = z_ms();
        if (!g) { parp = !parp; autoguarda(now); dibuja(); continue; }
        if (e.type == EV_REDRAW) { re_idioma(TH.lang); dibuja(); continue; }
        if (e.win != (u32)W->id) continue;
        switch (e.type) {
        case EV_CLOSE: if (puede_dejar()) { zw_close(W); return 0; } break;
        case EV_RESIZE: zw_resized(W, e.x, e.y); vista(); break;
        case EV_KEY: tecla(&e); break;
        case EV_DOWN: pulsa(&e); break;
        case EV_MOVE:
            if (barra) { int ty, th; barra_pos(&ty, &th); int h = dh(), d = barra_d0 + (int)((long)(e.y - barra_y0) * (ES.total - h) / MAX(1, h - th)); re_rueda(R, d - ES.desp); }
            else if (arr) re_raton(R, 1, e.x, e.y - TOP, e.mods & 15, 1);
            else { int b = e.y >= M1 && e.y < TOP ? boton_en(e.x, e.y) : -1; if (b == sobre) continue; sobre = b; }
            break;
        case EV_UP: if (arr) re_raton(R, 2, e.x, e.y - TOP, 0, 1); arr = 0; barra = 0; break;
        case EV_WHEEL: if (e.mods & M_CTRL) zoom_paso((int)e.key > 0 ? 1 : -1); else re_rueda(R, -(int)e.key * 60); break;
        case EV_LEAVE: if (sobre < 0) continue; sobre = -1; break;
        default: continue;
        }
        dibuja();
    }
}
#endif
