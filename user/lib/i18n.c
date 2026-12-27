/* Traducciones: la clave es el texto en espanol tal como esta en el programa. Cada idioma es un archivo de /rd/res que hace tools/mki18n.py
   y que se lee la primera vez que hace falta (hasta la 0.9.11 iban todos dentro de cada programa: 14 MB repetidos) */
#include "z.h"
#ifdef Z_LINUX
#include "i18n_tab.h"
#define NS 8192
static short slot[NS]; static int built;
static u32 hs(const char *s) { u32 h = 2166136261u; while (*s) h = (h ^ (u8)*s++) * 16777619u; return h; }
static void build(void) { for (int i = 0; i < NS; i++) slot[i] = -1; int n = sizeof TRT / sizeof TRT[0]; for (int i = 0; i < n; i++) { u32 h = hs(TRT[i][0]) & (NS - 1); while (slot[h] >= 0) h = (h + 1) & (NS - 1); slot[h] = i; } built = 1; }
int zl_is_ro(const void *p);   /* linux/zlinux.c: si p esta en una zona de solo lectura del programa (sus textos fijos) */
const char *trl(const char *s) { return zl_is_ro(s) ? tr(s) : s; }
const char *tr(const char *s) { if (!s || !*s) return s; if (!built) build(); u32 h = hs(s) & (NS - 1); while (slot[h] >= 0) { const char *const *e = TRT[slot[h]]; if (!strcmp(e[0], s)) return TH.lang == L_DE ? e[3] : TH.lang ? e[2] : e[1] ? e[1] : e[0]; h = (h + 1) & (NS - 1); } return s; }
#else
extern const char __ro_start[], __ro_end[];
const char *trl(const char *s) { return s >= __ro_start && s < __ro_end ? tr(s) : s; }
/* "ZTX1", cuantos, casillas; las casillas (numero + 1); de cada texto, sus dos resumenes y donde esta; y los textos. Lo leido no se suelta
   nunca: quien haya pedido un texto lo puede tener guardado aunque se cambie de idioma */
static const u32 *tabla(int l) {
    static const u32 *t[3]; static u8 leida[3]; if (leida[l]) return t[l];
    static const char *const F[] = {"/rd/res/textos-es.bin", "/rd/res/textos-en.bin", "/rd/res/textos-de.bin"}; long n; u32 *p = z_readfile(F[l], &n);
    if (p && (n < 16 || p[0] != 0x3158545A || (u64)n < 12 + 4ul * p[2] + 12ul * p[1])) { free(p); p = 0; }
    t[l] = p; leida[l] = 1; return p; }
const char *tr(const char *s) {
    if (!s || !*s) return s; const u32 *t = tabla(TH.lang > 2 ? 0 : TH.lang); if (!t) return s;
    u32 a = 2166136261u, b = 5381; for (const u8 *p = (const u8 *)s; *p; p++) { a = (a ^ *p) * 16777619u; b = (b * 33) ^ *p; }
    const u32 *c = t + 3, *f = c + t[2]; u32 m = t[2] - 1;
    for (u32 h = a & m; c[h]; h = (h + 1) & m) { const u32 *e = f + 3 * (c[h] - 1); if (e[0] == a && e[1] == b) return (const char *)t + e[2]; }
    return s; }
#endif
