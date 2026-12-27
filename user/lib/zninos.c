/* El modo ninos visto desde los programas: los ajustes (NINOS.TXT), la lista de webs (/rd/res/ninos.txt) y dos paginas, la de inicio y la de "esta
   no esta en la lista". Aqui solo se ensena y se escribe: quien no deja salir a otro sitio es el nucleo (rust/filtro). En la sesion de los ninos
   NINOS.TXT es una copia, y cambiarla no cambia nada */
#include "z.h"
#define F "/sys/ZUNZUN/NINOS.TXT"
int z_ninos(void) { int m = z_sess(16, 0, 0); return (m < 0 ? (int)z_sess(0, 0, 0) & 7 : m) == 3; }
static char *lista; static char *campo(char **p) { char *a = *p; if (!a) return (char *)""; char *e = strchr(a, '|'); if (e) *e++ = 0; *p = e; return a; }
static zninoweb *W; static int nw;
static void carga(void) {
    if (lista) return; long n; lista = z_readfile("/rd/res/ninos.txt", &n); if (!lista) return; W = malloc(80 * sizeof *W);
    for (char *p = lista; p && *p && nw < 80;) { char *e = strchr(p, '\n'); if (e) *e++ = 0; if (*p != '#' && strchr(p, '|')) { zninoweb *w = &W[nw++]; w->dominio = campo(&p); w->edad = atoi(campo(&p)); w->materia = campo(&p); w->nombre = campo(&p); w->es = campo(&p); w->en = campo(&p); w->entrada = campo(&p); w->otros = campo(&p); w->de = campo(&p); if (!w->de[0]) w->de = w->en; } p = e; } }
int z_ninos_webs(const zninoweb **w) { carga(); *w = W; return nw; }
/* los ajustes. 0 si no hay archivo (se dan los de partida) */
int z_ninos_lee(znino *a) {
    memset(a, 0, sizeof *a); a->edad = 10; a->web = 1; strcpy(a->prog, NINOS_PROG); long n; char *b = z_readfile(F, &n); if (!b) return 0;
    for (char *p = b; p && *p;) { char *e = strchr(p, '\n'); if (e) *e++ = 0; int l = strlen(p); while (l && (p[l - 1] == '\r' || p[l - 1] == ' ')) p[--l] = 0;
        if (!strncmp(p, "activo=", 7)) a->activo = p[7] == '1'; else if (!strncmp(p, "edad=", 5)) a->edad = MAX(8, MIN(atoi(p + 5), 14)); else if (!strncmp(p, "web=", 4)) a->web = p[4] == 'n' ? 0 : p[4] == 'f' ? 2 : 1;
        else if (!strncmp(p, "programas=", 10)) strncpy0(a->prog, p + 10, sizeof a->prog); else if (!strncmp(p, "sitio=", 6) && a->ns < 48) strncpy0(a->sitio[a->ns++], p + 6, 64); else if (!strncmp(p, "sin=", 4) && a->nq < 80) strncpy0(a->sin[a->nq++], p + 4, 64);
        p = e; } free(b); return 1; }
int z_ninos_guarda(const znino *a) {
    static const char *const V[] = {"nada", "lista", "familiar"}; sb_t b = {0}; sb_f(&b, "activo=%d\nedad=%d\nweb=%s\nprogramas=%s\n", a->activo, a->edad, V[a->web], a->prog);
    for (int i = 0; i < a->ns; i++) sb_f(&b, "sitio=%s\n", a->sitio[i]); for (int i = 0; i < a->nq; i++) sb_f(&b, "sin=%s\n", a->sin[i]); z_mkdir("/sys/ZUNZUN"); int e = z_writefile(F, b.p, b.n); free(b.p); z_sync(); return e; }
int z_ninos_quitada(const znino *a, const char *dom) { for (int i = 0; i < a->nq; i++) if (!strcasecmp(a->sin[i], dom)) return i + 1; return 0; }
int z_ninos_prog(const znino *a, const char *bin) { char h[620], k[32]; snprintf(h, 620, ",%s,", a->prog); snprintf(k, 32, ",%s,", bin); return strstr(h, k) != 0; }

/* ---------- las paginas: sencillas, para que se vean igual en Firefox y en el navegador de Ru Flux ---------- */
static const char *const EST = "<style>body{background:#f3f7fb;color:#1f2937;font-family:sans-serif;font-size:17px;margin:24px}h1{color:#0e7490}h2{color:#ffffff;padding:6px 12px;margin:22px 0 6px 0}p{margin:6px 0}a{color:#0369a1}.c{background:#ffffff;border:1px solid #cbd5e1;padding:14px;margin:12px 0}</style>";
static const char *color(const char *m) { static const char *const C[] = {"#7c3aed", "#0369a1", "#15803d", "#be123c", "#b45309", "#0f766e", "#334155"}; u32 h = 7; for (; *m; m++) h = h * 31 + (u8)*m; return C[h % 7]; }
void z_ninos_inicio(sb_t *b) {
    znino a; z_ninos_lee(&a); carga(); sb_f(b, "<html><head><meta charset=\"utf-8\"><title>%s</title>%s</head><body><h1>%s</h1>", _("Internet para aprender"), EST, _("Internet para aprender"));
    if (!a.web) { sb_f(b, "<p>%s</p></body></html>", _("Ahora mismo Internet está apagado en el modo niños.")); return; }
    if (!z_ninos_quitada(&a, "es.vikidia.org")) sb_f(b, "<div class=\"c\"><form action=\"https://%s.vikidia.org/w/index.php\" method=\"get\"><b>%s</b> <input type=\"text\" name=\"search\" size=\"40\"> <input type=\"submit\" value=\"%s\"></form></div>", Z3("es", "en", "de"), _("Busca en la Vikidia:"), _("Buscar"));
    if (a.web == 2) sb_f(b, "<div class=\"c\"><form action=\"https://safe.duckduckgo.com/\" method=\"get\"><b>%s</b> <input type=\"text\" name=\"q\" size=\"40\"> <input type=\"submit\" value=\"%s\"></form></div>", _("Busca en Internet:"), _("Buscar"));
    if (a.ns) { sb_f(b, "<h2 style=\"background:#ca8a04\">%s</h2>", _("Elegidas en casa")); for (int i = 0; i < a.ns; i++) sb_f(b, "<p><a href=\"https://%s/\"><b>%s</b></a></p>", a.sitio[i], a.sitio[i]); }
    for (int i = 0; i < nw; i++) { int antes = 0; for (int k = 0; k < i; k++) antes |= !strcmp(W[k].materia, W[i].materia); if (antes) continue; int t = 0;
        for (int k = i; k < nw; k++) { const zninoweb *w = &W[k]; if (strcmp(w->materia, W[i].materia) || w->edad > a.edad || z_ninos_quitada(&a, w->dominio)) continue; if (!t++) sb_f(b, "<h2 style=\"background:%s\">%s</h2>", color(w->materia), _(w->materia));
            sb_f(b, "<p><a href=\"%s\"><b>%s</b></a> - %s</p>", w->entrada, w->nombre, Z3(w->es, w->en, w->de)); } }
    sb_s(b, "</body></html>"); }
void z_ninos_no(sb_t *b, const char *sitio, const char *inicio) {
    znino a; z_ninos_lee(&a); const char *t = a.web == 2 ? _("El filtro familiar no deja abrir esta web") : _("Esta web no está en la lista");
    sb_f(b, "<html><head><meta charset=\"utf-8\"><title>%s</title>%s</head><body><h1>%s</h1><div class=\"c\"><p><b id=\"s\">", t, EST, t); sb_esc(b, sitio, strlen(sitio));
    if (!sitio[0]) sb_s(b, "</b><script>document.getElementById('s').textContent=decodeURIComponent(location.hash.slice(1))</script><b>");
    sb_f(b, "</b></p><p>%s</p><p>%s</p></div><p><a href=\"%s\"><b>%s</b></a></p></body></html>", a.web == 2 ? _("En el modo niños no se abren las webs para adultos ni las que llevan virus.") : _("En el modo niños solo se abren las webs que ha elegido una persona mayor."),
        a.web == 2 ? _("Si crees que es un error, díselo a una persona mayor.") : _("Si la necesitas para clase, pídesela: la puede añadir en Configuración, Modo niños."), inicio, _("Volver a la página de inicio")); }
