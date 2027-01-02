/* Las versiones de Firefox que hay en el disco y cambiar de una a otra. Va incluido en renueva.c y en polen.c. Con LIBRE (librea.c y
   libre.c), lo mismo para LibreOffice: LIBREOFFICE.ZPK... y libre_nuevo.
     FIREFOX.ZPK  la que se usa        FIREFOX.NUE  la nueva, ya comprobada, que se pondra al abrir Firefox
     FIREFOX.ANT  la de antes          FIREFOX.HAC  una a medio hacer, o a medio cambiar
   Son cambios de nombre: si se va la luz entre uno y otro, al abrir Firefox se acaba lo que falte.
   En los ajustes, firefox_nuevo dice que se sabe de la que se usa:
     0  se ha abierto bien                          1  recien puesta        2  se ha intentado abrir y no se sabe como acabo
     3  es la de antes, a la que se ha vuelto: la otra, en FIREFOX.ANT, es la que no va, y se borra cuando se vea que esta si se abre
   Nunca se borra una que funcionaba mientras no se haya visto abrirse a la que la sustituye */
#ifdef LIBRE
#define PAQ "LIBREOFFICE"
#define PROG "LibreOffice"
#define PROC "libre"
#define AJU "libre"
#define PCOL 0x18A303
/* los avisos son los mismos que los de Firefox, con el otro nombre: se traducen y se cambia. Valen los ultimos ocho */
static const char *lo_(const char *s) {
    static char b[8][700]; static int n; s = tr(s); if (!strstr(s, "Firefox") && !strstr(s, "FIREFOX")) return s; char *o = b[n++ & 7]; int k = 0;
    while (*s && k < 680) { int m = !strncmp(s, "Firefox", 7), M = !strncmp(s, "FIREFOX", 7); if (m || M) { strcpy(o + k, m ? PROG : PAQ); k += strlen(o + k); s += 7; } else o[k++] = *s++; } o[k] = 0; return o; }
#undef _
#define _(s) lo_(s)
#else
#define PAQ "FIREFOX"
#define PROG "Firefox"
#define PROC "polen"
#define AJU "firefox"
#define PCOL 0xEA580C
#endif
#define ZPK "/sys/PROGRAMAS/" PAQ ".ZPK"
#define ANT "/sys/PROGRAMAS/" PAQ ".ANT"
#define NUE "/sys/PROGRAMAS/" PAQ ".NUE"
#define HAC "/sys/PROGRAMAS/" PAQ ".HAC"
/* Firefox en aleman: el paquete solo trae el espanol y el ingles, y el aleman va suelto, uno por version, junto al perfil. Lo trae renueva.c y lo pone polen.c */
#define DE_CAR "/sys/ZUNZUN/POLEN"
#define DE_XPI DE_CAR "/DE-%s.XPI"
static int hay(const char *p) { zdirent d; return !z_stat(p, &d); }
__attribute__((unused)) static int hoy(void) { u32 t[6]; z_time(t); return t[5] * 372 + t[4] * 31 + t[3]; }   /* un numero que crece con los dias: vale para contarlos por encima */
static int ff_est(void) { return z_cfg_get(AJU "_nuevo", 0); }
static int ff_hay_antes(void) { return ff_est() != 3 && hay(ANT); }   /* una de antes que funcionaba */
/* si se fue la luz entre dos cambios de nombre no hay FIREFOX.ZPK: se acaba lo que faltaba. 1 si ha hecho falta */
static int ff_recupera(void) {
    if (hay(ZPK)) return 0; int n = hay(NUE); if ((!n && !hay(ANT)) || z_rename(n ? NUE : ANT, ZPK)) return 0; z_cfg_set(AJU "_nuevo", n); z_sync(); return 1; }
/* a la de antes. Se cambian una por otra: la de ahora no se borra hasta ver que la de antes se abre. 0 si ha ido bien */
static int ff_vuelve(void) {
    z_unlink(HAC); int e = z_rename(ZPK, HAC); if (!e && (e = z_rename(ANT, ZPK))) z_rename(HAC, ZPK); if (!e) { z_rename(HAC, ANT); z_cfg_set(AJU "_nuevo", 3); } z_sync(); return e; }
/* deja libre el sitio de la que se usa, para poner otra. Se guarda de las dos la que se sepa que funciona */
__attribute__((unused)) static int ff_aparta(void) {
    int n = ff_est(); if (!hay(ZPK)) return 0; if ((n == 1 || n == 2) && hay(ANT)) return z_unlink(ZPK); z_unlink(ANT); return z_rename(ZPK, ANT); }
/* se ha abierto bien */
__attribute__((unused)) static void ff_buena(void) { int n = ff_est(); if (!n) return; if (n == 3) z_unlink(ANT); else z_cfg_sets(AJU "_fallo", ""); z_cfg_set(AJU "_nuevo", 0); z_sync(); }
