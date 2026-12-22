/* La linea de ordenes: palabras y comillas, comodines, tuberias ( | ), a un archivo ( > >> ), desde un archivo ( < ), seguidas ( ; && ) y Ctrl+C.
   Cada orden de una tuberia acaba antes de que empiece la siguiente: lo que escribe se guarda en memoria */
static sb_t *SAL;                 /* adonde va lo que se escribe; 0, la pantalla */
static char *ENT; static long ENTN;   /* lo que llega de la orden de antes; 0 si nada */
static int parado;                /* se ha pulsado Ctrl+C */
static zevent COLA[256]; static int cola_n, cola_i;   /* lo que se ha tecleado mientras trabajaba una orden */
static int evento(zevent *e, long ms) { if (cola_i < cola_n) { *e = COLA[cola_i++]; if (cola_i == cola_n) cola_i = cola_n = 0; return 1; } return z_event(e, ms); }
/* lo llaman a menudo las ordenes largas: atiende la ventana y dice si hay que parar */
static int corta(void) {
    static u64 ult; u64 t = z_ms(); if (parado) return 1; if (t - ult < 40) return 0; ult = t; zevent e;
    while (z_event(&e, 0)) { if (e.type == EV_REDRAW) draw(); else if (e.type == EV_CLOSE) z_exit(0); else if (e.type == EV_RESIZE) cambia_tam(&e); else if (e.type == EV_KEY && e.ch == 3) parado = 1; else if (e.type == EV_KEY && cola_n < 256) COLA[cola_n++] = e; }
    return parado; }
static int espera_ms(int ms) { u64 f = z_ms() + ms; while (z_ms() < f) { if (corta()) return 1; z_sleep(MIN(50, (int)(f - z_ms()) + 1)); } return 0; }

static int patron(const char *p, const char *s) {   /* comodines: * y ? sin distinguir mayusculas */
    for (; *p; p++, s++) { if (*p == '*') { while (p[1] == '*') p++; if (!p[1]) return 1; for (; *s; s++) if (patron(p + 1, s)) return 1; return patron(p + 1, s); } if (!*s) return 0; if (*p != '?' && tolower(*p) != tolower(*s)) return 0; if (*p == '?') while ((s[1] & 0xC0) == 0x80) s++; }
    return !*s; }
#define NARG 512
typedef struct { char *v[NARG + 1]; int n; } args_t;
static void arg_mas(args_t *a, const char *s) { if (a->n < NARG) a->v[a->n++] = strdup(s); }
static int por_nombre(const void *a, const void *b) { return strcasecmp(*(char *const *)a, *(char *const *)b); }
static void arg_glob(args_t *a, const char *s) {
    const char *b = strrchr(s, '/'); char dir[256], ruta[256], *pat = strdup(b ? b + 1 : s); if (b) { int l = MIN((int)(b - s) + 1, 255); memcpy(dir, s, l); dir[l] = 0; } else dir[0] = 0; path_of(dir[0] ? dir : ".", ruta);
    int n0 = a->n; zdirent d; for (int i = 0; !z_readdir(ruta, i, &d); i++) if ((d.name[0] != '.' || pat[0] == '.') && patron(pat, d.name)) { char q[520]; snprintf(q, 520, "%s%s", dir, d.name); arg_mas(a, q); }
    free(pat); if (a->n == n0) arg_mas(a, s); else qsort(a->v + n0, a->n - n0, sizeof(char *), por_nombre); }
static int o_buscar(int n, char **v);   /* recibe sus comodines sin desplegar */
static const char *yo(void) { int m = z_sess(0, 0, 0) & 7; return m == 3 ? "ninos" : m == 2 ? "invitado" : "admin"; }

/* ---------- una orden con sus palabras ---------- */
static int esc_pal(const char **pp, char *o, int cap, int *lit) {   /* la siguiente palabra; devuelve 0 si no hay, 1 palabra, 2 operador */
    const char *p = *pp; int k = 0, url = 0; *lit = 0; while (isspace(*p)) p++; if (!*p) { *pp = p; return 0; }
    static const char *op[] = {"&&", "||", ">>", "|", ";", ">", "<"}; for (int i = 0; i < 7; i++) { int l = strlen(op[i]); if (!strncmp(p, op[i], l)) { strcpy(o, op[i]); *pp = p + l; return 2; } }
    while (*p && k < cap - 1) {
        if (*p == '"' || *p == '\'') { char q = *p++; *lit = 1; while (*p && *p != q && k < cap - 1) o[k++] = *p++; if (*p) p++; continue; }
        if (*p == '\\' && (p[1] == ' ' || p[1] == '"' || p[1] == '\'' || p[1] == '\\' || p[1] == '*')) { p++; *lit = 1; o[k++] = *p++; continue; }
        if (isspace(*p)) break; if (!url && (*p == '|' || *p == ';' || *p == '>' || *p == '<' || (*p == '&' && p[1] == '&'))) break; if (*p == ':' && p[1] == '/' && p[2] == '/') url = 1; o[k++] = *p++; }   /* en una direccion web, ; y & son letras como las demas */
    o[k] = 0; *pp = p; return 1; }
static int ultimo;   /* 0 si la ultima orden fue bien */
static void variables(const char *s, char *o, int cap) {   /* $HOME, $PWD, $USER, $? */
    int k = 0; while (*s && k < cap - 1) { const char *v = 0; char n[16]; int l = 0; if (*s == '$') { if (!strncmp(s, "$HOME", 5)) { v = casa(); l = 5; } else if (!strncmp(s, "$PWD", 4)) { v = cwd; l = 4; } else if (!strncmp(s, "$USER", 5)) { v = yo(); l = 5; } else if (s[1] == '?') { snprintf(n, 16, "%d", ultimo); v = n; l = 2; } } if (!v) { o[k++] = *s++; continue; } s += l; while (*v && k < cap - 1) o[k++] = *v++; } o[k] = 0; }
static char AL[40][2][200]; static int nal;   /* los alias propios */
static const char *alias_de(const char *n) { for (int i = 0; i < nal; i++) if (!strcmp(AL[i][0], n)) return AL[i][1]; return 0; }

static void programa(const char *c, const char *resto) { char p[256]; snprintf(p, 256, "/rd/bin/%s", c); int e = z_spawn(p, resto); ultimo = e < 0; if (e < 0) err(c, e); }
static int es_programa(const char *c) { char p[300]; zdirent d; if (strchr(c, '/') || !c[0]) return 0; snprintf(p, 300, "/rd/bin/%s", c); return !z_stat(p, &d) && !d.is_dir; }
static void linea(const char *ln, int nivel);

static void linea(const char *ln, int nivel) {
    const char *p = ln; sb_t *sal0 = SAL; char *ent0 = ENT; long entn0 = ENTN; char *tubo = 0; long tubon = 0; int corre = 1;   /* corre: 0 si un && o un || dicen que esta orden no toca */
    while (!parado) {
        /* la orden: se perdonan las mayusculas y el espacio olvidado antes de las opciones (polen--prueba) */
        while (isspace(*p)) p++; if (!*p || *p == '#') break; char c[128]; int k = 0; const char *q = p; while (*q && !isspace(*q) && !strchr("|;><\"'", *q) && !(k && q[0] == '-' && q[1] == '-') && k < 127) c[k++] = tolower(*q++); c[k] = 0;
        const char *al = corre && nivel < 8 ? alias_de(c) : 0; if (al && !(nivel && !strncmp(al, c, k) && (al[k] == ' ' || !al[k]))) {   /* un alias: se cambia por lo que dice y se sigue leyendo */
            sb_t b = {0}; sb_s(&b, al); sb_s(&b, q); ENT = tubo ? tubo : ent0; ENTN = tubo ? tubon : entn0; linea(b.p, nivel + 1); free(b.p); free(tubo); tubo = 0; ENT = ent0; ENTN = entn0; break; }
        const ord_t *o = orden(c); if (corre && !o && k && es_programa(c)) {   /* un programa: recibe el resto de la linea tal cual (nectar RUTA.exe args) */
            while (isspace(*q)) q++; char r[1024]; strncpy0(r, q, 1024); int l = strlen(r); while (l && isspace(r[l - 1])) r[--l] = 0; if (l > 1 && r[0] == '"' && strchr(r + 1, '"') == r + l - 1) { r[l - 1] = 0; memmove(r, r + 1, l); } programa(c, r); break; }
        args_t *a = calloc(1, sizeof *a); arg_mas(a, c); char w[1200], x[1200], op[4] = "", fuera[256] = ""; int lit, t, mas = 0; p = q; char *lee = 0; long leen = 0; int mal = 0;
        while ((t = esc_pal(&p, w, 1200, &lit)) != 0) {
            if (t == 2 && (w[0] == '>' || w[0] == '<')) { char de = w[0]; mas = w[1] == '>'; if (esc_pal(&p, w, 1200, &lit) != 1) { queja(_("falta el nombre del archivo\n")); mal = 1; break; } if (!corre) continue; variables(w, x, 1200); if (de == '>') { path_of(x, fuera); if (!mas) { int f = z_open(fuera, O_WRITE | O_CREATE | O_TRUNC); if (f < 0) { err(fuera, f); mal = 1; break; } z_close(f); } } else { char r[256]; path_of(x, r); lee = z_readfile(r, &leen); if (!lee) { err(r, -2); mal = 1; break; } } continue; }
            if (t == 2) { strcpy(op, w); break; } variables(w, x, 1200); if (!lit && x[0] == '~' && (!x[1] || x[1] == '/')) { snprintf(w, 1200, "%s%s", casa(), x + 1); strcpy(x, w); } if (!lit && !(o && o->f == o_buscar) && (strchr(x, '*') || strchr(x, '?')) && !strstr(x, "://")) arg_glob(a, x); else arg_mas(a, x); }
        sb_t b = {0}; int hacia = op[0] == '|' && !op[1]; ENT = lee ? lee : tubo ? tubo : ent0; ENTN = lee ? leen : tubo ? tubon : entn0; if (hacia || fuera[0]) { sb_s(&b, ""); SAL = &b; } else SAL = sal0;
        if (!corre) ; else if (!mal) { if (o) { col = 0; ultimo = o->f(a->n, a->v); col = 0; } else { ultimo = 1; queja(_("%s: orden desconocida (prueba con ayuda)\n"), c); sb_t *s = SAL; SAL = 0; const char *pa = parecida(c); if (pa) say(_("¿Querías decir %s?\n"), pa); SAL = s; } } else ultimo = 1;
        SAL = sal0; ENT = ent0; ENTN = entn0; free(tubo); free(lee); tubo = 0; for (int i = 0; i < a->n; i++) free(a->v[i]); free(a);
        if (fuera[0] && !mal && corre) { int f = z_open(fuera, O_WRITE | O_CREATE | (mas ? O_APPEND : O_TRUNC)); long r = f < 0 ? f : 0; if (f >= 0) { if (mas) z_seek(f, 0, 2); r = b.n ? z_write(f, b.p, b.n) : 0; z_close(f); z_sync(); } if (r < 0) { err(fuera, (int)r); ultimo = 1; } free(b.p); b.p = 0; b.n = 0; if (hacia) sb_s(&b, ""); }
        if (hacia) { tubo = b.p; tubon = b.n; } else if (!fuera[0]) free(b.p); if (!op[0] || mal) break; if (!strcmp(op, ";")) corre = 1; else if (!strcmp(op, "&&")) corre = !ultimo; else if (!strcmp(op, "||")) corre = ultimo; }
    free(tubo); SAL = sal0; ENT = ent0; ENTN = entn0; }
