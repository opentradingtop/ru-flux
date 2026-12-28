/* La jaula de las paginas web. Cada pagina que abre Flamboyan es un proceso (corola "pagina<TAB>carpeta<TAB>clave<TAB>...") que lee lo que
   manda cualquiera por Internet. Si alguien encontrara en el un fallo y consiguiera mandar desde dentro, no debe llegar a nada que no sea de esa
   pagina. Por eso aqui, y no en el programa, se le dice lo unico que puede hacer:
     - leer los recursos del sistema (/rd/res) y leer y escribir la carpeta de los datos de su sitio (la primera palabra de sus argumentos);
     - en la memoria (/rd/tmp), solo los archivos que empiezan por N y su clave (la segunda): los recados con la ventana y con sus marcos;
     - lanzar otras paginas como esta, para sus <iframe>, con la misma carpeta (o una que cuelga de ella) y una clave que empieza por la suya;
     - Internet, sus ventanas, el sonido, y la camara y el microfono si la guardia dice que si.
   Lo demas (otros archivos, procesos, discos, la pantalla, el portapapeles, los ajustes...) contesta que no hay permiso */
#include "kernel.h"
int proc_padre(int pid);
int jaula(void) { return cur && cur->proc && cur->proc->fabrica == JAULA; }
int es_pagina(const char *prog, const char *args) { return !strcmp(prog, "/rd/bin/corola") && args && !strncmp(args, "pagina\t", 7); }
/* la palabra n (0, 1...) de los argumentos de una pagina; su largo, o 0 si falta */
static int palabra(const char *a, int n, const char **o) { a += 7; while (n--) { a = strchr(a, '\t'); if (!a) return 0; a++; } const char *f = strchr(a, '\t'); *o = a; return f ? (int)(f - a) : 0; }
/* sin vueltas atras ni barras dobles: una ruta que empieza por una carpeta esta dentro de ella */
static int llana(const char *p) { for (; *p; p++) if (*p == '/' && (p[1] == '.' || p[1] == '/')) return 0; return 1; }
/* si la pagina puede usar esa ruta */
int jaula_ruta(const char *p, int escribe) {
    const char *a = cur->proc->args, *d, *k; int dl = palabra(a, 0, &d), kl = palabra(a, 1, &k); if (dl < 8 || kl < 8 || !llana(p)) return 0;
    if (!escribe && !strncmp(p, "/rd/res/", 8)) return 1;
    if (!strncmp(p, d, dl) && (!p[dl] || p[dl] == '/')) return 1;
    return !strncmp(p, "/rd/tmp/N", 9) && !strncmp(p + 9, k, kl) && !strchr(p + 9, '/'); }
/* si puede lanzar eso: solo un marco suyo */
int jaula_lanza(const char *prog, const char *args) {
    if (!es_pagina(prog, args)) return 0; const char *a = cur->proc->args, *d, *k, *D, *K; int dl = palabra(a, 0, &d), kl = palabra(a, 1, &k), Dl = palabra(args, 0, &D), Kl = palabra(args, 1, &K);
    if (dl < 8 || kl < 8 || Dl < dl || Kl <= kl || strncmp(D, d, dl) || strncmp(K, k, kl)) return 0;
    if (Dl > dl && strncmp(D + dl, "-F", 2)) return 0; for (int i = dl; i < Dl; i++) if (D[i] == '/' || D[i] == '.') return 0;
    for (int i = kl; i < Kl; i++) if (!((K[i] >= 'a' && K[i] <= 'z') || (K[i] >= '0' && K[i] <= '9'))) return 0; return 1; }
static int ventana_suya(int id) { zwininfo_t i; if (wm_info(id, &i)) return 0; return i.pid == cur->proc->pid || proc_padre(i.pid) == cur->proc->pid; }
/* si puede hacer esa llamada. Lo que no este aqui, no */
int jaula_llamada(u64 n, u64 a) {
    switch (n) {
    case 0: case 1: case 2: case 3: case 4: case 8: case 9: case 10: case 11: case 12: case 118: case 119: case 120: case 131: return 1;   /* terminar, esperar, el reloj, memoria, hilos, el registro, azar */
    case 5: return 1;                                                                   /* lanzar: jaula_lanza */
    case 6: return proc_padre((int)a) == cur->proc->pid;                                /* terminar: solo sus marcos */
    case 20: case 26: case 102: case 132: return 1;                                     /* ventanas y sucesos (132 mira el parentesco), el tema */
    case 21: case 22: case 23: case 24: case 27: case 28: return ventana_suya((int)a);
    case 40: case 41: case 42: case 43: case 44: case 45: case 46: case 47: case 48: case 49: case 51: return 1;   /* archivos: jaula_ruta */
    case 60: case 61: case 62: case 63: case 64: case 66: return 1;                     /* salir a Internet; ni escuchar ni UDP */
    case 80: case 81: case 83: case 84: case 85: case 86: case 126: return 1;           /* sonido, microfono y camara (los dos ultimos los vigila la guardia) */
    case 109: return a == 0 || a == 13 || a == 15;
    case 110: return a == 2;                                                            /* se esta viendo un video */
    case 124: return a == 2; }
    return 0; }
