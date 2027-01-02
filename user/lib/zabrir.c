/* Abrir con...: que programas pueden abrir cada archivo, cual lo abre con doble clic y el menu para elegir otro.
   Lo elegido con "Abrir siempre con..." se guarda en AJUSTES.TXT: abrir=html:polen,pdf:pdf */
#include "z.h"
int z_ff(void) { int m = z_sess(0, 0, 0) & 7; return z_firefox() && m != 2 && (m != 3 || z_sess(13, "polen", 0) == 1); }   /* instalado, y en esta sesion se puede abrir */
static int z_lo(void) { int m = z_sess(0, 0, 0) & 7; return z_libre() && m != 2 && m != 3; }
/* los documentos que aqui solo entiende LibreOffice: si esta instalado, los abre el. Los de Escritor, Hoja y Diapos siguen siendo suyos, y "Abrir con..." da a elegir */
static const char OFI[] = " doc dot dotx docm xls xlsm xlsb xlt xltx ppt pptx pptm pps ppsx pot potx ods ots odp otp odg otg odb odf ott odm fodt fods fodp fodg sxw sxc sxi vsd vsdx pub wpd wps ";
/* lo que solo entiende Firefox o entiende mucho mejor: si esta instalado lo abre el */
static const char WEB[] = " html htm xhtml xht shtml mhtml svg webp avif ico mp4 m4v webm ogv ogg oga opus flac m4a aac ";
static const struct { const char *bin, *ex; } AB[] = {
#ifdef __x86_64__
    {"flamboyan", " html htm xhtml "}, {"corola", " html htm "},   /* en el navegador, o como un programa sin el */
#endif
    {"pdf", " pdf "}, {"browser", " html htm xhtml "}, {"navjs", " html htm "}, {"apps", " html htm "}, {"viewer", " png bmp jpg jpeg gif "}, {"player", " wav mp3 "}, {"video", " avi "},
    {"escritor", " zes docx odt rtf txt md "}, {"hoja", " xlsx csv "}, {"diapos", " zdp "},
#if !defined(__arm__) && !defined(__i386__)
    {"libre", " docx odt rtf txt xlsx csv tsv "}, {"libre", OFI},
#endif
    {"alquimia", " zip tar gz tgz docx xlsx odt "},
#if !defined(__arm__) && !defined(__i386__)
    {"nectar", " exe "}, {"contactos", " vcf "},
#endif
    {"editor", 0} };   /* el editor abre cualquier cosa */
static void ext(const char *p, char *o) {   /* " html " en minusculas; "  " si no tiene */
    const char *b = strrchr(p, '/'), *d = strrchr(b ? b : p, '.'); int k = 0; o[k++] = ' '; if (d) for (d++; *d && *d != ' ' && k < 14; d++) o[k++] = *d >= 'A' && *d <= 'Z' ? *d | 32 : *d; o[k++] = ' '; o[k] = 0; }
static int cfgfind(char *c, const char *e, char **val) {   /* busca "html:" en la lista; e va sin espacios */
    int l = strlen(e); for (char *p = c; *p;) { if (!strncmp(p, e, l) && p[l] == ':') { *val = p + l + 1; return 1; } p = strchr(p, ','); if (!p) break; p++; } return 0; }
static int puede(const char *bin) { if (!strcmp(bin, "polen")) return z_ff(); if (!strcmp(bin, "libre")) return z_lo(); char p[64]; zdirent d; snprintf(p, 64, "/rd/bin/%s", bin); return !z_stat(p, &d); }
/* el programa de doble clic: 1 si hay uno elegido por el usuario o le toca a Firefox; si no, decide z_app_for */
int z_abrir_def(const char *path, char *bin, int cap) {
    char e[20], c[400], *v; ext(path, e); int l = strlen(e); if (l > 2) { e[l - 1] = 0; z_cfg_gets("abrir", c, 400); if (cfgfind(c, e + 1, &v)) { char *q = strchr(v, ','); if (q) *q = 0; if (puede(v)) { strncpy0(bin, v, cap); return 1; } } e[l - 1] = ' '; }
    if (l > 2 && strstr(WEB, e) && z_ff()) { strncpy0(bin, "polen", cap); return 1; } if (l > 2 && strstr(OFI, e) && z_lo()) { strncpy0(bin, "libre", cap); return 1; } return 0;
}
static void pon_def(const char *path, const char *bin) {
    char e[20], c[400], o[440] = "", *v; ext(path, e); int l = strlen(e); if (l <= 2) return; e[l - 1] = 0; z_cfg_gets("abrir", c, 400);
    for (char *p = c; *p;) { char *q = strchr(p, ','); if (q) *q = 0; char *t = p; if (*p && !cfgfind(t, e + 1, &v) && strlen(o) + strlen(p) < 340) { if (o[0]) strcat(o, ","); strcat(o, p); } if (!q) break; p = q + 1; }
    if (o[0]) strcat(o, ","); strcat(o, e + 1); strcat(o, ":"); strcat(o, bin); z_cfg_sets("abrir", o); }
int z_abrir_lista(const char *path, const char **bin, int max) {
    char e[20]; ext(path, e); int l = strlen(e), n = 0, ff = z_ff(), web = l > 2 && strstr(WEB, e) != 0; if (ff && web) bin[n++] = "polen";
    for (unsigned i = 0; i < sizeof AB / sizeof *AB && n < max - 1; i++) if (!AB[i].ex || (l > 2 && strstr(AB[i].ex, e))) if (puede(AB[i].bin)) bin[n++] = AB[i].bin;
    if (ff && !web) { if (n > 1) { memmove(bin + 2, bin + 1, (n - 1) * sizeof *bin); bin[1] = "polen"; } else bin[n] = "polen"; n++; } return n;
}
static const char *nombre(const char *bin) { if (!strcmp(bin, "corola")) return "Abrir como app"; if (!strcmp(bin, "apps")) return "Instalar como app"; for (int i = 0; i < z_napps; i++) if (!strcmp(z_apps[i].bin, bin)) return z_apps[i].name; return !strcmp(bin, "polen") ? "Firefox" : bin; }
int z_abrir_prog(const char *bin, const char *path) { char a[64], m[500]; snprintf(a, 64, "/rd/bin/%s", bin); int r = z_spawn(a, path); snprintf(m, 500, "[prueba] abrir con %s: %s", bin, path); z_log(m); return r; }
/* "Abrir en ventana nueva": otra ventana del programa, con la carpeta, la pagina o el archivo que se le pida (o nada). Los
   programas de la casa abren una ventana cada vez que se lanzan; a Firefox, que ya esta abierto, hay que pedirsela */
int z_admite_nueva(const char *bin) { char t[40]; snprintf(t, 40, " %s ", bin); return bin[0] && strstr(" polen flamboyan browser navjs corola libre files discos editor term escritor hoja diapos pdf viewer calc ", t) != 0; }
int z_ventana_nueva(const char *bin, const char *arg) {
    char a[64], b[1200], m[300]; snprintf(a, 64, "/rd/bin/%s", bin); if (!arg) arg = ""; int ff = !strcmp(bin, "polen") || !strcmp(bin, "libre"); snprintf(b, sizeof b, ff ? "--ventana %s" : "%s", arg);
    int r = z_spawn(a, b); snprintf(m, 300, "[prueba] ventana nueva: %s %s", bin, arg); z_log(m); return r; }
/* menu de "Abrir con..." en ese punto de la pantalla; 1 si se abrio algo */
int z_abrir_con(const char *p, int sx, int sy) {
    char t[400]; zdirent d; if (!z_shortcut_target(p, t, 400)) { if (z_stat(t, &d) || d.is_dir) return 0; p = t; } const char *bin[14], *it[15]; static char nm[14][64]; int n = z_abrir_lista(p, bin, 14); const char *def = z_app_for(p);
    for (int i = 0; i < n; i++) { if (!strcmp(bin[i], def)) snprintf(nm[i], 64, "%s  (%s)", tr(nombre(bin[i])), tr("predeterminado")); else snprintf(nm[i], 64, "%s", tr(nombre(bin[i]))); it[i] = nm[i]; }
    char e[20]; ext(p, e); int s = n > 1 && strlen(e) > 2; if (s) it[n] = "Abrir siempre con..."; int r = ui_menu(sx, sy, it, n + s); if (r < 0) return 0;
    if (r == n) { r = ui_menu(sx + 24, sy + 24, it, n); if (r < 0) return 0; pon_def(p, bin[r]); char m[120]; snprintf(m, 120, "[prueba] siempre con %s", bin[r]); z_log(m); }
    z_abrir_prog(bin[r], p); return 1;
}
