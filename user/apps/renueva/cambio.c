/* Las versiones de Firefox que hay en el disco y cambiar de una a otra. Va incluido en renueva.c y en polen.c.
     FIREFOX.ZPK  la que se usa        FIREFOX.NUE  la nueva, ya comprobada, que se pondra al abrir Firefox
     FIREFOX.ANT  la de antes          FIREFOX.HAC  una a medio hacer, o a medio cambiar
   Son cambios de nombre: si se va la luz entre uno y otro, al abrir Firefox se acaba lo que falte.
   En los ajustes, firefox_nuevo dice que se sabe de la que se usa:
     0  se ha abierto bien                          1  recien puesta        2  se ha intentado abrir y no se sabe como acabo
     3  es la de antes, a la que se ha vuelto: la otra, en FIREFOX.ANT, es la que no va, y se borra cuando se vea que esta si se abre
   Nunca se borra una que funcionaba mientras no se haya visto abrirse a la que la sustituye */
#define ZPK "/sys/PROGRAMAS/FIREFOX.ZPK"
#define ANT "/sys/PROGRAMAS/FIREFOX.ANT"
#define NUE "/sys/PROGRAMAS/FIREFOX.NUE"
#define HAC "/sys/PROGRAMAS/FIREFOX.HAC"
/* Firefox en aleman: el paquete solo trae el espanol y el ingles, y el aleman va suelto, uno por version, junto al perfil. Lo trae renueva.c y lo pone polen.c */
#define DE_CAR "/sys/ZUNZUN/POLEN"
#define DE_XPI DE_CAR "/DE-%s.XPI"
static int hay(const char *p) { zdirent d; return !z_stat(p, &d); }
static int hoy(void) { u32 t[6]; z_time(t); return t[5] * 372 + t[4] * 31 + t[3]; }   /* un numero que crece con los dias: vale para contarlos por encima */
static int ff_est(void) { return z_cfg_get("firefox_nuevo", 0); }
static int ff_hay_antes(void) { return ff_est() != 3 && hay(ANT); }   /* una de antes que funcionaba */
/* si se fue la luz entre dos cambios de nombre no hay FIREFOX.ZPK: se acaba lo que faltaba. 1 si ha hecho falta */
static int ff_recupera(void) {
    if (hay(ZPK)) return 0; int n = hay(NUE); if ((!n && !hay(ANT)) || z_rename(n ? NUE : ANT, ZPK)) return 0; z_cfg_set("firefox_nuevo", n); z_sync(); return 1; }
/* a la de antes. Se cambian una por otra: la de ahora no se borra hasta ver que la de antes se abre. 0 si ha ido bien */
static int ff_vuelve(void) {
    z_unlink(HAC); int e = z_rename(ZPK, HAC); if (!e && (e = z_rename(ANT, ZPK))) z_rename(HAC, ZPK); if (!e) { z_rename(HAC, ANT); z_cfg_set("firefox_nuevo", 3); } z_sync(); return e; }
/* deja libre el sitio de la que se usa, para poner otra. Se guarda de las dos la que se sepa que funciona */
__attribute__((unused)) static int ff_aparta(void) {
    int n = ff_est(); if (!hay(ZPK)) return 0; if ((n == 1 || n == 2) && hay(ANT)) return z_unlink(ZPK); z_unlink(ANT); return z_rename(ZPK, ANT); }
/* se ha abierto bien */
__attribute__((unused)) static void ff_buena(void) { int n = ff_est(); if (!n) return; if (n == 3) z_unlink(ANT); else z_cfg_sets("firefox_fallo", ""); z_cfg_set("firefox_nuevo", 0); z_sync(); }
