/* Prueba en el Mac de user/apps/polen/perfil.c (como se guardan los datos de Firefox) con un disco y una memoria de mentira: cambios al
   azar, cortes de luz en cualquier escritura, disco lleno, errores al leer, archivos estropeados y el formato de antes. Despues de cada reinicio tiene que
   salir exactamente uno de los estados que se guardaron: nunca una mezcla, y nunca nada vacio. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdarg.h>
#include <setjmp.h>
#include <stdint.h>
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned int u32; typedef unsigned long u64; typedef long i64;
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define strncpy0(d, s, n) snprintf(d, n, "%s", s)
/* ----- archivos de mentira ----- */
#define NF 6000
typedef struct { char *n; u8 *d; long l, cap; u32 m; u64 cam; } fi; typedef struct { fi f[NF]; int n; } fs; static fs mem, disco; static u64 cuenta;
static fi *fb(fs *s, const char *n) { for (int i = 0; i < s->n; i++) if (!strcmp(s->f[i].n, n)) return &s->f[i]; return 0; }
static void fx(fs *s, fi *f) { free(f->n); free(f->d); *f = s->f[--s->n]; }
static fi *fc(fs *s, const char *n, u32 m) { fi *f = fb(s, n); if (f) return f; if (s->n == NF) abort(); f = &s->f[s->n++]; *f = (fi){strdup(n), 0, 0, 0, m, ++cuenta}; return f; }
static void ft(fi *f, long l) { if (l > f->cap) { f->cap = l * 2 + 64; f->d = realloc(f->d, f->cap); } if (l > f->l) memset(f->d + f->l, 0, l - f->l); f->l = l; f->cam = ++cuenta; }
static void fw(fi *f, long o, const void *b, long n) { if (o + n > f->l) ft(f, o + n); memcpy(f->d + o, b, n); f->cam = ++cuenta; }
static void fv(fs *s) { while (s->n) fx(s, &s->f[0]); }
static void fcopia(fs *d, const fs *s) { fv(d); for (int i = 0; i < s->n; i++) { const fi *f = &s->f[i]; u8 *b = malloc(f->l + 1); memcpy(b, f->d, f->l); d->f[d->n++] = (fi){strdup(f->n), b, f->l, f->l, f->m, f->cam}; } }
static int figual(const fs *a, fs *b) { if (a->n != b->n) return 0; for (int i = 0; i < a->n; i++) { const fi *f = &a->f[i], *g = fb(b, f->n); if (!g || f->l != g->l || f->m != g->m || memcmp(f->d, g->d, f->l)) return 0; } return 1; }
/* ----- el disco: se puede ir la luz (corte) o llenarse (lleno) en una operacion dada ----- */
static long corte = -1, lleno = -1; static int sin_sitio; static jmp_buf apagon; static struct { char n[200]; long p; int on, dir; char dn[1200]; } ab[64];
static int luz(void) { if (corte < 0) return 0; if (corte-- == 0) { corte = -1; return 1; } return 0; }
static int abre(const char *n) { for (int i = 3; i < 64; i++) if (!ab[i].on) { memset(&ab[i], 0, sizeof ab[i]); ab[i].on = 1; snprintf(ab[i].dn, 1200, "%s", n); return i; } abort(); }
/* lo escrito desde el ultimo z_sync: un disco de verdad lo graba en el orden que quiere, y en un corte puede faltar lo de en medio y estar el final */
static char u_n[1200]; static long u_de, u_a; static void desorden(void) { fi *f = fb(&disco, u_n); if (f && u_a > u_de) for (int k = 1 + rand() % 3; k; k--) { long o = u_de + rand() % (u_a - u_de), n = 1 + rand() % 600; for (; n && o < MIN(u_a, f->l); n--, o++) f->d[o] = 0x5A; } }
enum { O_READ = 1, O_WRITE = 2, O_CREATE = 4, O_TRUNC = 8 };
typedef struct { u64 size; u32 is_dir; } zdirent; typedef struct { u64 mem_free; } zsys;
static u64 libre = 1ul << 33; static void z_sysinfo(zsys *s) { s->mem_free = libre; } static u64 z_ms(void) { return 0; }
static long lee_mal = -1; static int leyo_mal; 
static int z_open(const char *n, int fl) { if (!(fl & O_CREATE) && lee_mal >= 0 && !lee_mal--) { leyo_mal = 1; return -5; } fi *f = fb(&disco, n); if (!f && !(fl & O_CREATE)) return -2; if (fl & (O_CREATE | O_TRUNC) && luz()) longjmp(apagon, 1); if (!f) f = fc(&disco, n, 0); if (fl & O_TRUNC) ft(f, 0); return abre(n); }
static long z_read(int h, void *b, long n) { if (lee_mal >= 0 && !lee_mal--) { leyo_mal = 1; return -5; } fi *f = fb(&disco, ab[h].dn); n = f ? MAX(0, MIN(n, f->l - ab[h].p)) : 0; if (n) memcpy(b, f->d + ab[h].p, n); ab[h].p += n; return n; }
static long z_write(int h, const void *b, long n) { fi *f = fb(&disco, ab[h].dn); if (lleno >= 0 && (lleno -= n) < 0) { long k = MAX(0, n + lleno); lleno = 0; sin_sitio = 1; fw(f, ab[h].p, b, k); ab[h].p += k; return k ? k : -28; } if (strcmp(u_n, ab[h].dn) || u_a != ab[h].p) { strcpy(u_n, ab[h].dn); u_de = u_a = ab[h].p; } if (luz()) { long k = rand() % (n + 1); fw(f, ab[h].p, b, k); u_a += k; if (rand() % 2) desorden(); longjmp(apagon, 1); } fw(f, ab[h].p, b, n); u_a += n; ab[h].p += n; return n; }
static long z_seek(int h, long o, int w) { return ab[h].p = o; } static int z_close(int h) { ab[h].on = 0; return 0; } static void z_sync(void) { if (luz()) { desorden(); longjmp(apagon, 1); } u_de = u_a; u_n[0] = 0; }
static int z_stat(const char *n, zdirent *d) { if (lee_mal >= 0 && !lee_mal--) { leyo_mal = 1; return -5; } fi *f = fb(&disco, n); if (!f) return -2; d->size = f->l; return 0; }
static int z_unlink(const char *n) { fi *f = fb(&disco, n); if (!f) return -2; if (luz()) longjmp(apagon, 1); fx(&disco, f); return 0; }
static int z_rename(const char *a, const char *b) { fi *f = fb(&disco, a); if (!f) return -2; if (fb(&disco, b)) return -17; if (luz()) longjmp(apagon, 1); free(f->n); f->n = strdup(b); return 0; }
static void z_mkdir(const char *n) { } static int z_thread(void (*f)(void *), void *a, int s) { return -1; }
static int callado = 1; static void plog(const char *f, ...) { if (callado) return; va_list a; va_start(a, f); vprintf(f, a); va_end(a); puts(""); }
/* ----- la memoria: las llamadas de Linux que usa perfil.c ----- */
static int roto;   /* 1: las carpetas no se pueden abrir */
static long lsc(long n, long a, long b, long c, long d, long e, long f_) {
    const char *p = (const char *)a;
    if (n == 2) { if (b & 0x10000) { if (roto) return -24; long l = strlen(p); for (int i = 0; i < mem.n; i++) if (!strncmp(mem.f[i].n, p, l) && mem.f[i].n[l] == '/') { int h = abre(p); ab[h].dir = 1; return h; } return -2; } fi *f = fb(&mem, p); if (!f && !(b & 0x40)) return -2; if (!f) f = fc(&mem, p, c); if (b & 0x200) ft(f, 0); return abre(p); }
    if (n == 3) { ab[a].on = 0; return 0; }
    if (n == 0) { fi *f = fb(&mem, ab[a].dn); long k = MAX(0, MIN(c, f->l - ab[a].p)); memcpy((void *)b, f->d + ab[a].p, k); ab[a].p += k; return k; }
    if (n == 1) { fw(fb(&mem, ab[a].dn), ab[a].p, (void *)b, c); ab[a].p += c; return c; }
    if (n == 18) { fw(fb(&mem, ab[a].dn), d, (void *)b, c); return c; }
    if (n == 77) { fi *f = fb(&mem, ab[a].dn); if (f->l != b) ft(f, b); return 0; } if (n == 91) { fb(&mem, ab[a].dn)->m = b; return 0; }
    if (n == 6) { fi *f = fb(&mem, p); if (!f) return -2; u64 *s = (u64 *)b; memset(s, 0, 144); s[6] = f->l; s[3] = 0100000 | f->m; s[17] = f->cam; return 0; }
    if (n == 87) { fi *f = fb(&mem, p); if (!f) return -2; fx(&mem, f); return 0; } if (n == 83 || n == 84) return 0;
    if (n == 217) {   /* p: cuantos nombres van ya dichos */
        long l = strlen(ab[a].dn), o = 0; static char dicho[NF][256]; static int nd; if (!ab[a].p) { nd = 0; for (int i = 0; i < mem.n; i++) { const char *q = mem.f[i].n; if (strncmp(q, ab[a].dn, l) || q[l] != '/') continue; char t[256]; q += l + 1; const char *s = strchr(q, '/'); int k = s ? (int)(s - q) : (int)strlen(q); t[0] = s ? 4 : 8; memcpy(t + 1, q, k); t[k + 1] = 0; int j = 0; if (s) while (j < nd && strcmp(dicho[j], t)) j++; else j = nd; if (j == nd) memcpy(dicho[nd++], t, k + 2); } }
        while (ab[a].p < nd) { char *t = dicho[ab[a].p]; int r = (19 + strlen(t + 1) + 1 + 7) & ~7; if (o + r > c) break; u8 *q = (u8 *)b + o; memset(q, 0, r); *(u16 *)(q + 16) = r; q[18] = t[0]; strcpy((char *)q + 19, t + 1); o += r; ab[a].p++; } return o; }
    printf("llamada %ld sin atender\n", n); abort(); }
static void (*al_parar)(void); static long SC2(int n, long a, long v) { if (a == 6 && v && al_parar) al_parar(); return 0; }
static char name[64] = "Firefox"; static int sigo, preguntas; static int sin_disco, dormido, responde[8], nresp; static int hay_disco(void) { return !sin_disco; } static void z_sleep(int ms) { dormido++; }
static int ui_confirm(const char *a, const char *b) { preguntas++; if (nresp) { int r = responde[0]; memmove(responde, responde + 1, sizeof responde - sizeof *responde); nresp--; if (r == 2) { sin_disco = 0; return 1; } return r; } return sigo; } static int cajas; static void box(const char *m) { cajas++; }
#define ESPERA_DISCO 3
#define _(x) (x)
#define LX_PRUEBA
#define DIARIO_MIN 60000
#include "../../../user/apps/polen/lx.h"
#include "../../../user/apps/polen/perfil.c"

/* ----- la prueba ----- */
static int fallos; static const char *que = ""; static long semilla;
#define C(x, ...) do { if (!(x)) { if (fallos++ < 10) { printf("FALLO: %s (semilla %ld): ", que, semilla); printf(__VA_ARGS__); puts(""); } } } while (0)
static const char *const R = "/home/zunzun/.mozilla/zunzun/"; static int az(int n) { return rand() % n; }
static void nombre(char *o, int nuevo) { static const char *const S[] = {"places.sqlite", "logins.db", "key4.db", "prefs.js", "storage/default/https+++a..b.com/idb/x..y.sqlite", "storage/default/s%d/ls/data.sqlite", "storage/permanent/chrome/idb/3870112724rsegmnoittet-es.files/%d", "security_state/f%d.filter", "ext/%d/a"}; char t[200]; snprintf(t, 200, S[az(9)], az(nuevo)); snprintf(o, 1100, "%s%s", R, t); }
static void cambia(void) {   /* una cosa de las que hace un navegador */
    char n[1100], m[1100]; nombre(n, 12); fi *f = fb(&mem, n); u8 b[9000]; for (unsigned i = 0; i < sizeof b; i++) b[i] = rand() >> 7;
    switch (az(8)) { case 0: if (f && mem.n > 12) fx(&mem, f); return; case 1: nombre(m, 12); if (f && strcmp(n, m)) { fi *g = fb(&mem, m); if (g) fx(&mem, g); f = fb(&mem, n); free(f->n); f->n = strdup(m); } return; case 2: if (f) ft(f, az(f->l + 5000)); return; case 3: if (f) f->m = az(2) ? 0600 : 0644; return;
        case 4: if (f) { ft(f, 0); fw(f, 0, b, az(9000)); } return; default: f = fc(&mem, n, 0600); fw(f, az(4) ? az(40) * 4096 : az(60000), b, az(3) ? 4096 : 1 + az(8999)); } }
static void apaga(void) { for (int i = 0; i < 64; i++) ab[i].on = 0; for (int i = 0; i < 2; i++) { CADA(&G[i], a) olvida(&G[i], a); memset(&G[i], 0, sizeof G[i]); } fv(&mem); }
static int de_lista(const char *n) { return strstr(n, "rsegmnoittet-es") || strstr(n, "security_state"); }
static void parte(fs *d, const fs *s, int g) { fcopia(d, s); for (int i = 0; i < d->n;) if (de_lista(d->f[i].n) != g) fx(d, &d->f[i]); else i++; }
static fs bueno[2], ahora, ahora1, ahora2; static int paradas; static void al_azar_parado(void) { for (int i = az(6); i; i--) cambia(); fcopia(&ahora, &mem); if (!paradas++) fcopia(&ahora1, &mem); }   /* ahora1: en la primera parada; si hay listas que pasar es la del grupo 1 */
/* listas que estaban con los datos en el formato de antes: mientras no se guarden los datos, una que el programa borro puede volver a salir */
static fs vieja1; static void sin_vueltas(const fs *e) { for (int i = 0; i < ahora2.n;) { fi *f = &ahora2.f[i], *o = fb(&vieja1, f->n); if (!fb((fs *)e, f->n) && o && o->l == f->l && !memcmp(o->d, f->d, f->l)) fx(&ahora2, f); else i++; } }
static void borradas(void) { for (int i = 0; i < bueno[1].n;) { char *n = bueno[1].f[i].n; if (fb(&vieja1, n) && !fb(&ahora, n) && !busca(&G[1], n + 13, 0)) fx(&bueno[1], &bueno[1].f[i]); else i++; } }   /* y si no se han pasado aun, el borrado se apunta con los datos */
static void igual_a(int g, const char *t) { parte(&ahora2, &mem, g); if (g) sin_vueltas(&bueno[1]); C(figual(&bueno[g], &ahora2), "grupo %d, %s: %d archivos y habia %d", g, t, ahora2.n, bueno[g].n); }
static void vieja(void) {   /* el formato de antes */
    of_t o = {0}; of_put(&o, "ZPD1", 4); for (int i = 0; i < mem.n; i++) { fi *f = &mem.f[i]; struct { u32 l, m; u64 s; } h = {strlen(f->n + 13), f->m, f->l}; of_put(&o, &h, 16); of_put(&o, f->n + 13, h.l); of_put(&o, f->d, f->l); } u64 z[2] = {0, 0}; of_put(&o, z, 16); fw(fc(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.DAT", 0), 0, o.b, o.n); free(o.b); }
static void sesiones(int vueltas) {
    que = "sesiones"; for (int i = 0; i < 40; i++) cambia(); fcopia(&ahora, &mem); fv(&vieja1); if (az(2)) { parte(&vieja1, &mem, 1); vieja(); apaga(); d_load(); C(figual(&ahora, &mem), "el formato de antes no sale igual"); fcopia(&ahora, &mem); for (int i = 0; i < 2; i++) parte(&bueno[i], &ahora, i); } else { fv(&bueno[0]); fv(&bueno[1]); }
    for (int v = 0; v < vueltas; v++) {
        for (int i = az(25); i; i--) cambia(); int g = az(3) == 0, vivo = az(2); libre = az(5) ? 1ul << 33 : 0; al_parar = vivo ? al_azar_parado : 0; paradas = 0; fcopia(&ahora, &mem); fcopia(&ahora1, &mem); int cae = az(4) == 0, llena = !cae && az(6) == 0; corte = cae ? az(az(2) ? 8 : 25) : -1; lleno = llena ? az(200000) : -1;
        if (setjmp(apagon)) {   /* se fue la luz: vale lo de antes o lo nuevo, entero */
            al_parar = 0; apaga(); d_load(); fs *n = calloc(1, sizeof *n); for (int k = 0; k < 2; k++) { parte(&ahora2, &mem, k); if (figual(&bueno[k], &ahora2)) continue; parte(n, k != g ? &ahora1 : &ahora, k); if (k) sin_vueltas(n); if ((k == g || k) && figual(n, &ahora2)) fcopia(&bueno[k], n); else { if (k && !g && !figual(&bueno[1], &ahora2)) borradas(); igual_a(k, k == g ? "tras un corte de luz" : "tras un corte, el otro"); } } fv(n); free(n); continue; }
        long antes = G[g].num, antes1 = G[1].num; u64 id = G[g].id, id1 = G[1].id; d_avisado = sin_sitio = 0; guarda(g, vivo); corte = -1; int harto = sin_sitio; lleno = -1; if (!g && (G[1].num != (u64)antes1 || G[1].id != id1)) parte(&bueno[1], &ahora1, 1); if (!harto) { parte(&bueno[g], &ahora, g); if (!g) { borradas(); if (!por_pasar()) fv(&vieja1); } } else C(G[g].num == (u64)antes && G[g].id == id, "con el disco lleno se da por guardado");
        if (az(4) == 0) { al_parar = 0; apaga();
            if (az(2)) {   /* el disco falla al leer una vez: o se pregunta y no se toca nada, o era de las listas */
                lee_mal = az(20); leyo_mal = 0; int q = d_load(); lee_mal = -1; C(!q || leyo_mal, "no se abre sin motivo"); if (!q) igual_a(0, "con un error en las listas"); else if (az(3) == 0) { apaga(); lee_mal = az(8); sigo = 1; d_load(); lee_mal = -1; sigo = 0; cambia(); guarda(0, 0); guarda(1, 0); for (int k = 0; k < 2; k++) parte(&bueno[k], &mem, k); fv(&vieja1); apaga(); d_load(); for (int k = 0; k < 2; k++) if (!bueno[k].n) parte(&bueno[k], &mem, k); } apaga(); }   /* si no quedo nada, no se guarda: sigue lo del disco */
            d_load(); igual_a(0, "al reiniciar"); igual_a(1, "al reiniciar"); } }
    apaga(); fv(&disco); }
static void estropeada(void) {   /* la base buena se rompe: sale la anterior entera con su diario */
    que = "estropeada"; al_parar = 0; libre = 1ul << 33; for (int i = 0; i < 30; i++) cambia(); fc(&mem, "/home/zunzun/.mozilla/zunzun/places.sqlite", 0600); guarda(0, 0); guarda(1, 0); for (int i = 0; i < 3; i++) { cambia(); cambia(); guarda(0, 0); } parte(&bueno[0], &mem, 0); G[0].jfin = 1l << 40; cambia(); fw(fc(&mem, "/home/zunzun/.mozilla/zunzun/prefs.js", 0600), 0, &semilla, 8); guarda(0, 0);
    fi *d = fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.DAT"); C(d && fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.ANT"), "no hay base nueva y anterior"); if (!d) return; if (az(2)) ft(d, az(d->l)); else d->d[az(d->l - 8)] ^= 1 + az(255);
    apaga(); d_load(); parte(&ahora2, &mem, 0); C(figual(&bueno[0], &ahora2), "no sale la anterior (%d archivos, habia %d)", ahora2.n, bueno[0].n); C(fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.MAL") != 0, "la estropeada no se conserva");
    if (az(3) == 0) {   /* y si no hay otra: se aprovecha lo que se pueda y la estropeada tampoco se borra */
        guarda(0, 0); guarda(1, 0); fi *e = fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.MAL"); if (e) fx(&disco, e); if ((e = fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.ANT"))) fx(&disco, e); e = fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.DAT"); ft(e, e->l - 1 - az(e->l / 2)); long l = e->l; apaga(); d_load(); cambia(); fw(fc(&mem, "/home/zunzun/.mozilla/zunzun/prefs.js", 0600), 0, "x", 1); guarda(0, 0); e = fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.MAL"); C(e && e->l == l, "sin otra copia, la estropeada se pierde"); }
    cambia(); guarda(0, 0); parte(&bueno[0], &mem, 0); apaga(); d_load(); igual_a(0, "despues de recuperarla"); apaga(); fv(&disco); }
static void falta_el_disco(void) {   /* no esta al abrir, vuelve o no vuelve; y lo que hay en el disco no es lo que se leyo */
    que = "falta el disco"; al_parar = 0; libre = 1ul << 33; const char *D = "/sys/ZUNZUN/POLEN/FIREFOX.DAT"; for (int i = 0; i < 30; i++) cambia(); fw(fc(&mem, "/home/zunzun/.mozilla/zunzun/prefs.js", 0600), 0, "bueno", 5); guarda(0, 0); guarda(1, 0); for (int i = 0; i < 4; i++) cambia(); guarda(0, 0); guarda(1, 0); for (int k = 0; k < 2; k++) parte(&bueno[k], &mem, k); fs *era = calloc(1, sizeof *era), *q = calloc(1, sizeof *q); fcopia(era, &disco); apaga();
    char dat[400]; strcpy(dat, datos); sin_disco = 1; responde[0] = responde[1] = 0; nresp = 2; C(d_load() == -1 && !mem.n, "sin el disco se abre"); C(figual(era, &disco), "sin el disco se ha tocado algo");
    responde[0] = 0; responde[1] = 1; nresp = 2; C(!d_load() && !datos[0], "no deja abrir sin los datos"); sin_disco = 0; cambia(); d_save(); C(figual(era, &disco), "se ha guardado un perfil vacio encima"); strcpy(datos, dat); apaga();
    sin_disco = 1; responde[0] = 1; responde[1] = 2; nresp = 2; C(!d_load(), "al volver el disco no se abre"); C(!nresp, "no ha preguntado"); igual_a(0, "al volver el disco"); igual_a(1, "al volver el disco"); C(figual(era, &disco), "abrir ha cambiado el disco");
    /* el disco del sistema se cambia por el mismo con otras cosas dentro: la base que hay no es la que se leyo */
    fcopia(q, &disco); fi *d = fb(&disco, D); int c = az(4); if (c == 0) ft(d, d->l - 1 - az(d->l / 2)); else if (c == 1) fx(&disco, d); else if (c == 2) d->d[d->l - 1] ^= 3; else { d = fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.DIA"); if (d) az(2) ? ft(d, d->l - 1) : fx(&disco, d); } fw(fc(&mem, "/home/zunzun/.mozilla/zunzun/prefs.js", 0600), 0, &semilla, 8); C(!guarda(0, 0), "no se guarda (%d)", c); parte(&bueno[0], &mem, 0); apaga(); C(!d_load(), "no se lee (%d)", c); igual_a(0, "con otra base en el disco"); apaga();
    /* al abrir no habia nada y al guardar si */
    fv(&disco); C(!d_load() && !mem.n, "un disco vacio no abre vacio"); cambia(); fw(fc(&mem, "/home/zunzun/.mozilla/zunzun/prefs.js", 0600), 0, "nuevo", 5); fcopia(&disco, q); { fi *l = 0; for (int i = 0; i < disco.n;) if (strstr(disco.f[i].n, ".EX")) { l = &disco.f[i]; fx(&disco, l); } else i++; } fcopia(q, &disco); cajas = 0; d_save(); for (int i = 0; i < disco.n;) if (strstr(disco.f[i].n, ".EX")) fx(&disco, &disco.f[i]); else i++; C(figual(q, &disco) && cajas == 1, "se han tocado unos datos que no estaban al abrir"); apaga();
    /* falta al guardar: se pide, y al volver se guarda */
    fcopia(&disco, era); d_load(); fw(fc(&mem, "/home/zunzun/.mozilla/zunzun/prefs.js", 0600), 0, "ultimo", 6); parte(&bueno[0], &mem, 0); lleno = 0; preguntas = 0; responde[0] = 0; nresp = 1; d_save(); lleno = -1; C(preguntas == 1, "no pregunta al no poder guardar"); d_save(); apaga(); d_load(); igual_a(0, "guardado al volver el disco"); apaga();
    /* lo estropeado no borra lo estropeado de antes */
    fv(&disco); fw(fc(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.MAL", 0), 0, "primero", 7); for (int i = 0; i < 4; i++) { fw(fc(&mem, "/home/zunzun/.mozilla/zunzun/prefs.js", 0600), 0, "x", 1); fw(fc(&disco, D, 0), 0, "roto", 4); G[0].hay = 0; G[0].vio = 1; guarda(0, 0); } d = fb(&disco, "/sys/ZUNZUN/POLEN/FIREFOX.MA2"); C(d && d->l == 7 && !memcmp(d->d, "primero", 7), "se ha borrado lo que ya estaba apartado");
    apaga(); fv(&disco); fv(era); fv(q); free(era); free(q); }
static void raros(void) {
    que = "raros"; al_parar = 0; char n[1100]; for (int i = 0; i < 3000; i++) { snprintf(n, 1100, "%sstorage/default/https+++un-sitio-con-un-nombre-bastante-largo-%d.example.com", R, i); fw(fc(&mem, n, 0600), 0, &i, 4); } snprintf(n, 1100, "%sstorage/default/", R); for (int i = strlen(n); i < 800; i++) n[i] = i % 200 ? 'x' : '/', n[i + 1] = 0; fw(fc(&mem, n, 0600), 0, "a", 1);
    guarda(0, 0); parte(&bueno[0], &mem, 0); roto = 1; guarda(0, 0); roto = 0; apaga(); d_load(); igual_a(0, "3000 archivos en una carpeta"); fs *v = malloc(sizeof *v); v->n = 0; fcopia(v, &mem); fv(&mem); guarda(0, 0); apaga(); d_load(); C(figual(v, &mem), "un perfil vacio ha borrado lo guardado"); fv(v); free(v); apaga(); fv(&disco); }
/* un perfil de verdad, solo leido y en memoria: pasa al formato nuevo y vuelve igual. Dice cuantos archivos son, nunca cuales */
static int real(const char *carpeta) {
    static const char *const X[] = {"DAT", "DIA", "ANT", "ANJ", "EXT", "EXJ"}; for (int i = 0; i < 6; i++) { char p[1100], q[200]; snprintf(p, 1100, "%s/FIREFOX.%s", carpeta, X[i]); FILE *f = fopen(p, "rb"); if (!f) continue; snprintf(q, 200, "/sys/ZUNZUN/POLEN/FIREFOX.%s", X[i]); fi *d = fc(&disco, q, 0); static u8 b[1 << 20]; long k; while ((k = fread(b, 1, sizeof b, f)) > 0) fw(d, d->l, b, k); fclose(f); }
    callado = 0; int e = d_load(); fs *a = calloc(1, sizeof *a); fcopia(a, &mem); d_save(); apaga(); e |= d_load(); int ok = !e && a->n && figual(a, &mem); printf("%s: %d archivos tras pasarlos al formato nuevo, guardar y volver a abrir\n", ok ? "ok iguales" : "FALLO distintos", mem.n); return !ok; }
int main(int c, char **v) {
    strcpy(datos, ".mozilla/zunzun .config/gtk-3.0"); if (c > 2 && !strcmp(v[1], "real")) return real(v[2]); long n = c > 1 ? atol(v[1]) : 1500, d = c > 2 ? atol(v[2]) : 1; callado = c < 4; setvbuf(stdout, 0, _IOLBF, 0);
    for (semilla = d; semilla < d + n && fallos < 10; semilla++) { srand(semilla); sesiones(12); estropeada(); falta_el_disco(); } semilla = 0; raros();
    printf(fallos ? "FALLO: perfil: %d fallos\n" : "ok perfil: %ld historias con cortes de luz, disco lleno y archivos rotos\n", fallos ? (long)fallos : n); return !!fallos; }
