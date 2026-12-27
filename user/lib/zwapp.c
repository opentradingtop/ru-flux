/* Apps web instaladas: un HTML que se comporta como un programa mas (menu, icono, permisos y datos propios). Cada una es una carpeta
   /sys/PROGRAMAS/<ID>.APP con APP.HTML (el original), APP.TXT (clave=valor), ICONO.BIN (64 x 64 puntos 0xAARRGGBB) y LIB/ (lo que se
   bajo de Internet al instalarla). Lo que guarda la app va aparte, en /sys/ZUNZUN/APPS/<ID>. Las abre el programa corola */
#include "z.h"
static int con_disco(void) { zdirent d; return !z_stat("/sys", &d); }
void z_wapp_dir(const char *id, char *o) { snprintf(o, 64, "%s/%s.APP", con_disco() ? "/sys/PROGRAMAS" : "/rd/tmp/PROGRAMAS", id); }
/* la carpeta de sus datos; con crea, la hace si falta */
void z_wapp_datos(const char *id, char *o, int crea) { const char *b = con_disco() ? "/sys/ZUNZUN/APPS" : "/rd/tmp/APPS"; snprintf(o, 64, "%s/%s", b, id); if (!crea) return; if (con_disco()) z_mkdir("/sys/ZUNZUN"); z_mkdir(b); z_mkdir(o); }
/* un dato de un archivo de lineas clave=valor; 0 si no esta */
int z_wapp_val(const char *txt, const char *clave, char *o, int cap) { int l = strlen(clave); o[0] = 0; for (const char *p = txt; p && *p;) { if (!strncmp(p, clave, l) && p[l] == '=') { p += l + 1; int k = 0; while (*p && *p != '\n' && *p != '\r' && k < cap - 1) o[k++] = *p++; o[k] = 0; return 1; } p = strchr(p, '\n'); if (p) p++; } return 0; }
static u32 hex(const char *s) { u32 v = 0; for (; *s; s++) { int c = *s | 32; if (c >= '0' && c <= '9') v = v << 4 | (c - '0'); else if (c >= 'a' && c <= 'f') v = v << 4 | (c - 'a' + 10); } return v; }
int z_wapp(const char *id, zwapp *a) {
    memset(a, 0, sizeof *a); if (!id[0] || strlen(id) > 14) return -1; strncpy0(a->id, id, sizeof a->id); snprintf(a->bin, sizeof a->bin, "app:%s", a->id); z_wapp_dir(id, a->dir);
    char p[96], v[64]; snprintf(p, 96, "%s/APP.TXT", a->dir); long n; char *t = z_readfile(p, &n); if (!t) return -1;
    if (!z_wapp_val(t, "nombre", a->nombre, sizeof a->nombre)) strcpy(a->nombre, a->id); z_wapp_val(t, "letras", a->sim, sizeof a->sim); a->col = z_wapp_val(t, "color", v, 64) ? hex(v) & 0xFFFFFF : 0x6D28D9; a->fam = z_wapp_val(t, "familia", v, 64) ? atoi(v) : 2; if (a->fam < 0 || a->fam >= z_nfams) a->fam = 2;
    a->w = z_wapp_val(t, "ancho", v, 64) ? atoi(v) : 0; a->h = z_wapp_val(t, "alto", v, 64) ? atoi(v) : 0; free(t); return 0; }
static int porn(const void *a, const void *b) { return strcasecmp(((const zwapp *)a)->nombre, ((const zwapp *)b)->nombre); }
int z_wapps(zwapp *v, int max) { int k = 0; zdirent d; const char *b = con_disco() ? "/sys/PROGRAMAS" : "/rd/tmp/PROGRAMAS"; for (int i = 0; k < max && !z_readdir(b, i, &d); i++) { if (!d.is_dir || !z_ends(d.name, ".APP")) continue; char id[24]; int l = strlen(d.name) - 4; if (l < 1 || l > 14) continue; memcpy(id, d.name, l); id[l] = 0; if (!z_wapp(id, &v[k])) k++; }
    qsort(v, k, sizeof *v, porn); return k; }
/* el icono, de 64 x 64 con su transparencia; se guarda por si se vuelve a pedir. 0 si no tiene */
#define NICO 96
static struct { char id[16]; u32 *px; } IC[NICO]; static int nic;
static struct { char id[16], n[48]; } NM[NICO]; static int nnm;
void z_wapp_olvida(void) { for (int i = 0; i < nic; i++) free(IC[i].px); nic = nnm = 0; }
/* como se llama (el nombre que le puso el usuario), o 0 si ya no esta */
const char *z_wapp_nombre(const char *id) { for (int i = 0; i < nnm; i++) if (!strcmp(NM[i].id, id)) return NM[i].n[0] ? NM[i].n : 0; zwapp a; int e = z_wapp(id, &a); if (nnm == NICO) nnm = 0; strncpy0(NM[nnm].id, id, 16); strcpy(NM[nnm].n, e ? "" : a.nombre); nnm++; return e ? 0 : NM[nnm - 1].n; }
const u32 *z_wapp_icono(const char *id) {
    for (int i = 0; i < nic; i++) if (!strcmp(IC[i].id, id)) return IC[i].px; if (nic == NICO) z_wapp_olvida();
    char p[96]; z_wapp_dir(id, p); strcat(p, "/ICONO.BIN"); long n; u32 *t = z_readfile(p, &n); if (t && n < 64 * 64 * 4) { free(t); t = 0; } strncpy0(IC[nic].id, id, 16); IC[nic++].px = t; return t; }
/* lo pinta en un cuadrado de lado s, reducido por zonas (cada punto, la media de los que caen en el) */
int z_wapp_pinta(zwin *w, int x, int y, int s, const char *id) {
    const u32 *t = z_wapp_icono(id); if (!t || s < 8 || s > 256) return 0;
    for (int j = 0; j < s; j++) for (int i = 0; i < s; i++) { int X = x + i, Y = y + j; if (X < w->cx0 || Y < w->cy0 || X >= w->cx1 || Y >= w->cy1) continue;
        int x0 = i * 64 / s, x1 = MAX(x0 + 1, (i + 1) * 64 / s), y0 = j * 64 / s, y1 = MAX(y0 + 1, (j + 1) * 64 / s); u32 a = 0, r = 0, g = 0, b = 0, k = 0;
        for (int v = y0; v < y1; v++) for (int u = x0; u < x1; u++) { u32 c = t[v * 64 + u], q = c >> 24; a += q; r += (c >> 16 & 255) * q; g += (c >> 8 & 255) * q; b += (c & 255) * q; k++; }
        if (!a) continue; r /= a; g /= a; b /= a; a /= k; u32 *d = &w->px[Y * w->w + X], f = *d; *d = ((r * a + (f >> 16 & 255) * (255 - a)) / 255) << 16 | ((g * a + (f >> 8 & 255) * (255 - a)) / 255) << 8 | (b * a + (f & 255) * (255 - a)) / 255; }
    return 1; }
/* borra una carpeta entera. Un Mac deja al lado de cada archivo otro oculto ("._nombre") que aqui no sale en las listas, y con el dentro la carpeta no se deja borrar */
static void con_mac(const char *r, const char *n) { char p[300]; snprintf(p, 300, "%s/._%s", r, n); z_unlink(p); snprintf(p, 300, "%s/%s", r, n); z_unlink(p); }
void z_wapp_borra(const char *r) { zdirent d; char p[300]; while (!z_readdir(r, 0, &d)) { snprintf(p, 300, "%s/%s", r, d.name); if (d.is_dir) z_wapp_borra(p); else con_mac(r, d.name); zdirent e; if (!z_stat(p, &e)) break; }
    if (z_unlink(r) == -39) { con_mac(r, ".DS_Store"); con_mac(r, "APP.HTML"); con_mac(r, "APP.TXT"); con_mac(r, "ICONO.BIN"); z_unlink(r); } char b[300]; strncpy0(b, r, 300); char *n = strrchr(b, '/'); if (n) { *n = 0; snprintf(p, 300, "%s/._%s", b, n + 1); z_unlink(p); } }
/* desinstala; con datos, borra tambien lo que la app tenia guardado */
int z_wapp_quita(const char *id, int datos) { char p[64]; zdirent d; if (!id[0]) return -1; z_wapp_dir(id, p); z_wapp_borra(p); int e = !z_stat(p, &d) ? -5 : 0; if (datos && !e) { z_wapp_datos(id, p, 0); z_wapp_borra(p); } if (!e) { char r[24]; static const char *const X[] = {"app.", "cam:app.", "mic:app."}; for (int i = 0; i < 3; i++) { snprintf(r, 24, "%s%s", X[i], id); z_guard(0, r, 0); } z_rules_save(); z_unlink("/sys/ZUNZUN/APPS"); }   /* si era la ultima: con algo dentro no se deja */
    z_sync(); z_wapp_olvida(); z_notify(); return e; }
