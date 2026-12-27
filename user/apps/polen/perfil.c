/* Los datos del programa (en Firefox, el perfil: marcadores, historial, contrasenas...) estan en memoria mientras se usa y aqui se
   guardan en /sys/ZUNZUN/POLEN. Cuesta segun lo que ha cambiado, no segun lo que ocupa todo: con meses de uso va igual que el primer dia.

   Hay dos grupos: 0, los datos del usuario; 1, las listas que publica Mozilla, que ocupan mucho y se pueden volver a bajar. De cada uno:
     base    (.DAT, .EXT)  "ZPD1" y, por cada archivo, {u32 largo del nombre, u32 permisos, u64 tamano} nombre datos. Al final
                           {0, "ZID1", suma}. Los de antes de la 0.8.5 acaban en ceros y se leen igual
     diario  (.DIA, .EXJ)  "ZPJ1", u32 1, u64 suma de su base. Detras, un apunte por guardado: {"ZPT1", u32 cuantos, u64 numero}, los
                           cambios y {"ZPF1", u32 cuantos, u64 suma}. Un cambio es {u32 que, u32 largo del nombre, u32 permisos, u32 trozos,
                           u64 tamano} nombre y, por cada trozo, {u64 donde, u64 largo} datos. Que: 1 cambia, 2 se borra
   La suma de cada apunte sigue a la del anterior: si se va la luz a medias, ese apunte no cuadra y se queda todo como estaba antes de el.
   Cuando mas de la mitad de lo que hay en el disco ya no vale se hace otra base. La anterior, con su diario, se queda como .ANT y .ANJ; si un dia la buena
   esta estropeada, se usa esa y la estropeada se guarda como .MAL (y .MJL). Si el disco da errores al leer no se toca nada sin preguntar.
   Si falta el disco del sistema no se empieza un perfil vacio: se pide. Y antes de escribir se mira que lo que hay en el disco sea lo que se
   leyo: a otra base no se le pone detras un diario que no es suyo, y una que no estaba al abrir no se aparta ni se borra.

   Para copiar no se para el programa: se lee todo lo cambiado con el en marcha y solo se para para volver a leer lo que haya cambiado
   mientras tanto. Asi las bases de datos quedan coherentes y el paron es de milisegundos. Lo lento, escribir en el disco, va en su hilo. */
#define BLO 4096
#ifndef DIARIO_MIN
#define DIARIO_MIN (12l << 20)   /* lo que se deja de mas antes de rehacer la base */
#endif
#define NOMBRE_MAX 1000
typedef struct { u8 *b; long n, cap; int err; } of_t;
static void of_put(of_t *o, const void *p, long n) { if (o->n + n > o->cap) { long c = MAX(o->cap + o->cap / 2, o->n + n + 256); u8 *q = realloc(o->b, c); if (!q) { o->err = 1; return; } o->b = q; o->cap = c; } memcpy(o->b + o->n, p, n); o->n += n; }
typedef struct { u64 sz, cam, *h; u32 m; } ver_t;                                  /* como es un archivo: tamano, numero de cambio, suma de cada bloque y permisos */
typedef struct pend { ver_t v; int nr; of_t d; } pend_t;                          /* lo que hay que escribir: nr trozos */
typedef struct arch { struct arch *sig; ver_t v; pend_t *p; int hecho, visto, toca; char n[]; } arch_t;   /* v: lo que hay en el disco, si hecho */
typedef struct { arch_t *t[4096]; int n, hay, vio; u64 id, cad, num; long jfin, base; } grupo_t;         /* hay: hay base; vio: al abrir habia una, aunque no se pudiera usar; jfin: hasta donde vale el diario (0: no hay) */
static grupo_t G[2]; static int vuelta; static char datos[400]; static int d_mal;
static const char *const EXT[2][4] = {{"DAT", "DIA", "ANT", "ANJ"}, {"EXT", "EXJ", 0, 0}};

static u64 sigue(u64 h, u64 x) { h = (h ^ x) * 1099511628211ul; return h ^ h >> 29; }
#define SUMA0 14695981039346656037ul
static u64 suma(const u8 *b, long n) { u64 h = SUMA0, x; for (; n >= 8; b += 8, n -= 8) { memcpy(&x, b, 8); h = sigue(h, x); } if (n) { x = (u64)n << 56; memcpy(&x, b, n); h = sigue(h, x); } return h; }
static u32 nsuma(const char *s) { u32 h = 2166136261u; while (*s) h = (h ^ (u8)*s++) * 16777619u; return h; }
static arch_t *busca(grupo_t *g, const char *n, int crea) {
    arch_t **p = &g->t[nsuma(n) % 4096]; for (arch_t *a = *p; a; a = a->sig) if (!strcmp(a->n, n)) return a; if (!crea) return 0;
    long l = strlen(n); arch_t *a = calloc(1, sizeof *a + l + 1); if (!a) return 0; memcpy(a->n, n, l + 1); a->sig = *p; *p = a; g->n++; return a; }
static void p_deja(arch_t *a) { if (a->p) { free(a->p->v.h); free(a->p->d.b); free(a->p); a->p = 0; } }
static void olvida(grupo_t *g, arch_t *x) { arch_t **p = &g->t[nsuma(x->n) % 4096]; while (*p != x) p = &(*p)->sig; *p = x->sig; p_deja(x); free(x->v.h); free(x); g->n--; }
#define CADA(g, a) for (int i_ = 0; i_ < 4096; i_++) for (arch_t *a = (g)->t[i_], *s_; a && (s_ = a->sig, 1); a = s_)
static int skip(const char *n) { static const char *X[] = {"cache2", "startupCache", "shader-cache", "lock", ".parentlock", "crashes", "minidumps", "datareporting", "saved-telemetry-pings", "Crash Reports", "Pending Pings", "thumbnails", ".startup-incomplete", "safebrowsing", "jumpListCache", "cache"}; for (unsigned i = 0; i < sizeof X / sizeof *X; i++) if (!strcmp(n, X[i])) return 1; return 0; }
static int extra(const char *n) { return !strcmp(n, "security_state") || strstr(n, "rsegmnoittet-es") != 0; }   /* bloqueos, certificados y ajustes remotos, con sus archivos ("remote-settings" escrito como Firefox nombra sus bases) */
static int es_lista(const char *n) { char b[NOMBRE_MAX + 1]; strncpy0(b, n, sizeof b); for (char *p = b, *e; p; p = e) { if ((e = strchr(p, '/'))) *e++ = 0; if (extra(p)) return 1; } return 0; }
/* antes de la 0.8.5 las listas iban con los datos: lo que aun este alli y ya tenga el grupo 1 no manda */
static int ajeno(int gi, const char *n) { return !gi && es_lista(n) && busca(&G[1], n, 0); }
static void dfile(char *o, const char *x) { char n[40]; int k = 0; for (const char *p = name; *p && k < 30; p++) if ((*p | 32) >= 'a' && (*p | 32) <= 'z') n[k++] = *p & ~32; n[k] = 0; snprintf(o, 120, "/sys/ZUNZUN/POLEN/%s.%s", n, x); }
#ifndef LX_PRUEBA
static int hay_disco(void) { zdirent d; return !z_stat("/sys", &d); }
#endif
static void casa_de(char *o, const char *rel) { snprintf(o, 1100, "/home/zunzun/%s", rel); }
/* f(ruta completa) con cada carpeta de datos= */
static void por_carpeta(void (*f)(const char *, void *), void *x) { char d[440]; strncpy0(d, datos, 400); for (char *p = d; *p;) { char *e = strchr(p, ' '); if (e) *e = 0; char q[460]; snprintf(q, 460, "/home/zunzun/%s", p); f(q, x); if (!e) break; p = e + 1; } }
static char *lista(const char *dir, long *n) {   /* lo que hay en una carpeta: tipo y nombre, seguidos; con free() */
    of_t o = {0}; *n = 0; int f = l_open(dir, 0x10000, 0); if (f < 0) { if (f != -2) d_mal = 1; return 0; } char *b = malloc(32768); long r = -1;
    while (b && (r = l_getdents(f, b, 32768)) > 0) for (long i = 0; i < r;) { char *e = b + i; i += *(u16 *)(e + 16); const char *m = e + 19; if (!strcmp(m, ".") || !strcmp(m, "..")) continue; of_put(&o, e + 18, 1); of_put(&o, m, strlen(m) + 1); }
    free(b); l_close(f); if (o.err || r < 0) { free(o.b); d_mal = 1; return 0; } *n = o.n; return (char *)o.b; }

/* ---------- mirar que ha cambiado ---------- */
static u8 lect[262144];
static void mira(arch_t *a, const char *p, u64 *st, int todo, int parado) {
    u64 sz = st[6], cam = st[17]; u32 m = (u32)st[3] & 0777; a->visto = vuelta;
    if (a->p && cam && a->p->v.cam == cam && a->p->v.m == m) return;                /* ya copiado en la primera vuelta */
    if (!todo && a->hecho && cam && a->v.cam == cam && a->v.m == m && a->v.sz == sz) { p_deja(a); return; }
    if (!cam && !parado) return;                                                    /* otro lo esta escribiendo por su cuenta: luego */
    p_deja(a); int f = l_open(p, 0, 0); if (f < 0) { if (f == -2) a->visto = 0; else d_mal = 1; return; }
    pend_t *q = calloc(1, sizeof *q); long nb = (sz + BLO - 1) / BLO, va = a->hecho ? (long)((a->v.sz + BLO - 1) / BLO) : 0, ini = -1; if (q) q->v.h = malloc(nb * 8 + 8); if (!q || !q->v.h) { free(q); l_close(f); d_mal = 1; return; }
    q->v.sz = sz; q->v.cam = cam; q->v.m = m; if (todo && (q->d.b = malloc(sz + 32))) q->d.cap = sz + 32;
    for (long i = 0, k = 0, hay = 0; i < nb; i++, k++) {
        if (k == hay) { long pide = MIN((long)sizeof lect, (long)(sz - i * BLO)), r, g = 0; while (g < pide && (r = l_read(f, lect + g, pide - g)) > 0) g += r; memset(lect + g, 0, sizeof lect - g); hay = (pide + BLO - 1) / BLO; k = 0; }
        long l = MIN((u64)BLO, sz - i * BLO); u64 h = q->v.h[i] = suma(lect + k * BLO, l);
        if (!todo && i < va && a->v.h[i] == h) { ini = -1; continue; }
        if (ini < 0) { u64 t[2] = {i * BLO, 0}; ini = q->d.n; of_put(&q->d, t, 16); q->nr++; } if (q->d.err) break;
        of_put(&q->d, lect + k * BLO, l); if (q->d.err) break; ((u64 *)(q->d.b + ini))[1] += l;
    }
    l_close(f); a->p = q; if (q->d.err) { p_deja(a); d_mal = 1; return; }
    if (!todo && a->hecho && !q->nr && a->v.sz == sz && a->v.m == m) { a->v.cam = cam; p_deja(a); }   /* se ha escrito lo mismo que habia */
}
typedef struct { int g, in, todo, parado, hondo; } rec_t;
static void recorre(const char *dir, void *x) {
    rec_t r = *(rec_t *)x; long n; char *ns = lista(dir, &n); if (!ns) return; char *p = malloc(1100); if (!p) { d_mal = 1; free(ns); return; }
    for (long i = 0; i < n;) {
        int t = ns[i++]; const char *e = ns + i; i += strlen(e) + 1; if (skip(e)) continue; int x1 = r.in || extra(e); if (t == 4 ? r.hondo >= 16 || (!r.g && x1) : t != 8 || x1 != r.g) continue;
        if (snprintf(p, 1100, "%s/%s", dir, e) >= NOMBRE_MAX) { plog("polen: nombre demasiado largo, no se guarda"); continue; }
        if (t == 4) { rec_t h = r; h.in = x1; h.hondo++; recorre(p, &h); continue; }
        u64 st[18]; long er = L2(6, p, st); if (er) { if (er != -2) d_mal = 1; continue; } arch_t *a = busca(&G[r.g], p + 13, 1); if (!a) { d_mal = 1; continue; } mira(a, p, st, r.todo, r.parado);
    }
    free(p); free(ns); }

/* ---------- escribir ---------- */
typedef struct { int f, err; u8 *b; long n, tot; } sal_t;
#define SAL_N 131072
static void s_echa(sal_t *s) { if (s->n && !s->err && z_write(s->f, s->b, s->n) != s->n) s->err = 1; s->tot += s->n; s->n = 0; }
static void s_put(sal_t *s, const void *p, long n) { const u8 *q = p; while (n && !s->err) { long c = MIN(n, SAL_N - s->n); memcpy(s->b + s->n, q, c); s->n += c; q += c; n -= c; if (s->n == SAL_N) s_echa(s); } }
static int s_abre(sal_t *s, const char *p, int fl, long desde) { memset(s, 0, sizeof *s); s->b = malloc(SAL_N); s->f = s->b ? z_open(p, fl) : -1; if (s->f < 0) { free(s->b); return -1; } if (desde && z_seek(s->f, desde, 0) != desde) s->err = 1; return 0; }
static int s_fin(sal_t *s) { s_echa(s); z_close(s->f); free(s->b); if (!s->err) z_sync(); return s->err; }
static void hecho(grupo_t *g) { CADA(g, a) { if (a->p) { free(a->v.h); a->v = a->p->v; a->p->v.h = 0; a->hecho = 1; p_deja(a); } else if (a->visto != vuelta) olvida(g, a); } }
static u64 suma_datos(u64 c, const ver_t *v, long de, long n) { for (long i = de / BLO; n > 0; i++, n -= BLO) c = sigue(c, v->h[i]); return c; }
/* lo estropeado no se borra: lo nuevo queda siempre como .MAL y, de lo que ya hubiera asi, lo mas antiguo, que suele ser lo que mas vale (.MA2 y .MA3) */
static void aparta(const char *a, int diario) {
    static const char *const M[2][3] = {{"MAL", "MA2", "MA3"}, {"MJL", "MJ2", "MJ3"}}; char m[120], v[120]; zdirent z; if (z_stat(a, &z)) return; dfile(m, M[diario][0]);
    if (!z_stat(m, &z)) { for (int i = 1; i < 3; i++) { dfile(v, M[diario][i]); if (z_stat(v, &z) == -2 && !z_rename(m, v)) break; } if (!z_stat(m, &z)) z_unlink(m); } z_rename(a, m); }
static long escribe_base(int gi) {   /* todos los archivos estan en p */
    grupo_t *g = &G[gi]; char t[120], a[120], b[120], c[120], d[120]; sal_t s; zdirent e; dfile(t, gi ? "NUX" : "NUE"); dfile(a, EXT[gi][0]); dfile(b, EXT[gi][1]); z_unlink(t); if (s_abre(&s, t, O_WRITE | O_CREATE | O_TRUNC, 0)) return -1;
    u64 id = SUMA0; s_put(&s, "ZPD1", 4); CADA(g, x) if (x->p) { struct { u32 l, m; u64 s; } h = {strlen(x->n), x->p->v.m, x->p->v.sz}; s_put(&s, &h, 16); s_put(&s, x->n, h.l); if (h.s) s_put(&s, x->p->d.b + 16, h.s); id = sigue(sigue(sigue(id, (u64)h.l << 32 | h.m), h.s), nsuma(x->n)); id = suma_datos(id, &x->p->v, 0, h.s); }
    struct { u32 l; char q[4]; u64 s; } z = {0, {'Z', 'I', 'D', '1'}, id}; s_put(&s, &z, 16); if (s_fin(&s)) { z_unlink(t); return -1; }
    /* en cada momento hay una base entera con su diario: si se va la luz en medio, d_load la encuentra */
    dfile(c, g->hay ? "ANT" : "MAL"); dfile(d, "ANJ"); if (gi) z_unlink(a); else if (!g->hay) { aparta(a, 0); aparta(b, 1); } else if (!z_stat(a, &e)) { z_unlink(c); z_unlink(d); z_rename(a, c); }   /* sin hay: la que esta no se pudo leer bien */
    if (z_rename(t, a)) { if (!gi) z_rename(c, a); return -1; } if (gi) z_unlink(b); else if (g->hay) z_rename(b, d); z_sync();
    g->hay = g->vio = 1; g->id = g->cad = id; g->num = 0; g->jfin = 0; g->base = s.tot; hecho(g); return s.tot; }
static long escribe_diario(int gi, int cambios) {
    grupo_t *g = &G[gi]; char b[120]; sal_t s; dfile(b, EXT[gi][1]); long desde = g->jfin; if (s_abre(&s, b, O_WRITE | O_CREATE | (desde ? 0 : O_TRUNC), desde)) return -1;
    if (!desde) { struct { char q[4]; u32 v; u64 id; } h = {{'Z', 'P', 'J', '1'}, 1, g->id}; s_put(&s, &h, 16); }
    struct { char q[4]; u32 n; u64 x; } c = {{'Z', 'P', 'T', '1'}, cambios, g->num + 1}; s_put(&s, &c, 16); u64 k = sigue(sigue(g->cad, c.n), c.x);
    CADA(g, x) { int borra = !x->p; if (borra && (x->visto == vuelta || !x->hecho)) continue;
        struct { u32 q, l, m, nr; u64 s; } h = {borra ? 2 : 1, strlen(x->n), borra ? 0 : x->p->v.m, borra ? 0 : x->p->nr, borra ? 0 : x->p->v.sz}; s_put(&s, &h, 24); s_put(&s, x->n, h.l); k = sigue(sigue(sigue(sigue(k, (u64)h.q << 32 | h.l), (u64)h.m << 32 | h.nr), h.s), nsuma(x->n));
        if (borra) continue; s_put(&s, x->p->d.b, x->p->d.n); u8 *q = x->p->d.b; for (u32 i = 0; i < h.nr; i++) { u64 t[2]; memcpy(t, q, 16); k = suma_datos(sigue(sigue(k, t[0]), t[1]), &x->p->v, t[0], t[1]); q += 16 + t[1]; } }
    memcpy(c.q, "ZPF1", 4); c.x = k; s_put(&s, &c, 16); if (s_fin(&s)) return -1; g->cad = k; g->num++; g->jfin = desde + s.tot; hecho(g); return s.tot; }

/* ---------- guardar ---------- */
static int d_avisado;
static void d_falla(const char *q) { if (!d_avisado) plog("polen: %s", q); d_avisado = 1; }   /* se vuelve a intentar en el siguiente; en el registro, una vez */
static int sin_pasar(arch_t *x) { arch_t *y; u64 st[18]; char p[1100]; if (!x->hecho || !es_lista(x->n) || ((y = busca(&G[1], x->n, 0)) && y->hecho)) return 0; casa_de(p, x->n); return !L2(6, p, st); }
static int por_pasar(void) { int n = 0; CADA(&G[0], x) n += sin_pasar(x); return n; }
static int diario_de(const char *a, u64 id);
static int mia(int gi) {   /* 1: lo que hay en el disco es lo que se leyo o se escribio la ultima vez; 0: es otra cosa, o no esta; -1: no se sabe */
    grupo_t *g = &G[gi]; char a[120]; zdirent z; struct { u32 l; char q[4]; u64 s; } h; dfile(a, EXT[gi][0]); int r = z_stat(a, &z); if (r) return r == -2 ? 0 : -1; if ((long)z.size != g->base) return 0;
    int f = z_open(a, O_READ); if (f < 0) return -1; z_seek(f, g->base - 16, 0); long k = z_read(f, &h, 16); z_close(f); if (k < 0) return -1; if (k != 16 || h.l || (!memcmp(h.q, "ZID1", 4) && h.s != g->id)) return 0;
    if (!g->jfin) return 1; dfile(a, EXT[gi][1]); r = z_stat(a, &z); return r ? r == -2 ? 0 : -1 : (long)z.size >= g->jfin && diario_de(a, g->id); }
static int guarda(int gi, int vivo) {   /* vivo: los programas de Linux estan en marcha. 0: no hay nada pendiente */
    grupo_t *g = &G[gi]; if (!gi && por_pasar()) guarda(1, vivo);   /* las listas se borran de aqui cuando ya estan alli */
    int pasar = !gi && por_pasar(); u64 t0 = z_ms(), tp = 0; zsys s; z_sysinfo(&s); d_mal = 0; long pesa = 0; CADA(g, x) pesa += x->v.sz;
    int es = g->hay ? mia(gi) : 1; if (es < 0) { d_falla("el disco no se deja leer; se intentara despues"); return hay_disco() ? -1 : -28; }
    if (!gi && !g->hay && !g->vio) { char a[120]; zdirent z; dfile(a, EXT[0][0]); if (!z_stat(a, &z)) { d_falla("en el disco hay otros datos, que no estaban al abrir: no se tocan, y lo de ahora no se guarda"); return -17; } }
    if (!es) plog("polen: lo que hay en el disco no es lo que se leyo: se escribe todo");
    int todo = !g->hay || !es || (!pasar && g->base + g->jfin > 2 * pesa + (vivo ? DIARIO_MIN : 8 * DIARIO_MIN) && s.mem_free > 2ul * pesa + (256ul << 20));   /* base nueva: mas de la mitad de lo que hay en el disco ya no vale. Al cerrar corre prisa (puede estar apagandose el equipo): casi siempre se deja para otro dia */
    rec_t r = {gi, 0, todo, 0, 0}; if (vivo) { vuelta++; por_carpeta(recorre, &r); tp = z_ms(); pl_ice(1); } vuelta++; r.parado = 1; por_carpeta(recorre, &r); if (vivo) { pl_ice(0); tp = z_ms() - tp; }
    int n = 0, b = 0; CADA(g, x) { if (pasar && !todo && x->visto != vuelta && sin_pasar(x)) { p_deja(x); x->visto = vuelta; } if (x->visto != vuelta) { p_deja(x); if (x->hecho) b++; else olvida(g, x); } else if (x->p) n++; }
    /* si algo no se ha podido mirar no se sabe que ha cambiado, y una carpeta que de pronto sale vacia no es que se haya borrado todo: lo guardado no se toca */
    if (d_mal || (b > 4 && b == g->n)) { CADA(g, x) p_deja(x); d_falla(d_mal ? "no se han podido leer todos los datos; se intentara despues" : "los datos salen vacios; se conserva lo guardado"); return -1; } if (!n && !b) return 0;
    z_mkdir("/sys/ZUNZUN"); z_mkdir("/sys/ZUNZUN/POLEN"); long k = todo ? escribe_base(gi) : escribe_diario(gi, n + b);
    if (k < 0) { CADA(g, x) p_deja(x); d_falla(hay_disco() ? "no hay sitio para guardar los datos" : "falta el disco del sistema: los datos no se han guardado"); return -28; } d_avisado = 0;
    plog("polen: datos guardados (%ld KB%s, %d de %d archivos, %lu ms, parado %lu ms)", k >> 10, todo ? " enteros" : "", n + b, g->n, z_ms() - t0, tp); return 0; }
/* el hilo que guarda: 0 nada que hacer, 1 pedido */
static volatile u32 d_pide; static int d_hilo; static u64 snext; static int cuantas;
#define l_futex(p, op, v) lsc(202, (long)(p), (op) | 128, v, 0, 0, 0)
static void d_bucle(void *x) { for (;;) { while (!d_pide) l_futex(&d_pide, 0, 0); if (d_pide & 2) guarda(1, 1); guarda(0, 1); d_pide = 0; l_futex(&d_pide, 1, 99); } }
static u64 d_cada = 180000;   /* cada 3 minutos (cada= en el paquete lo cambia, en segundos); las listas de Mozilla, cada media hora */
static void d_auto(void) { if (!datos[0] || d_pide || z_ms() < snext) return; if (!d_hilo) d_hilo = z_thread(d_bucle, 0, 131072) >= 0 ? 1 : -1; snext = z_ms() + d_cada; if (d_hilo < 0) return; d_pide = cuantas++ % 10 ? 1 : 3; l_futex(&d_pide, 1, 99); }
static void d_save(void) { if (!datos[0]) return; u32 v; while ((v = d_pide)) l_futex(&d_pide, 0, v); d_avisado = 0;   /* al cerrar */
    int r; while ((r = guarda(0, 0)) == -28 && ui_confirm(name, hay_disco() ? _("No se han podido guardar los últimos cambios porque falta sitio en el disco del sistema. Borra algo y pulsa Aceptar para volver a intentarlo.") : _("No se han podido guardar los últimos cambios porque el disco del sistema está desconectado. Vuelve a conectarlo y pulsa Aceptar."))) d_avisado = 0;
    if (r == -17) box(_("Lo de esta sesión no se ha guardado: en el disco hay otros datos guardados que no estaban al abrir, y no se han tocado."));
    guarda(1, 0); }

/* ---------- recuperar ---------- */
typedef struct { int f; u8 *b; long k, n, pos; } ent_t;   /* pos: por donde va en el archivo */
#define ENT_N (1 << 20)
static int d_io;   /* el disco ha dado un error al leer: lo que falta puede estar bien */
static int e_abre(ent_t *e, const char *p) { memset(e, 0, sizeof *e); e->f = z_open(p, O_READ); if (e->f < 0) return -1; e->b = malloc(ENT_N); if (!e->b) { z_close(e->f); return -1; } return 0; }
static void e_cierra(ent_t *e) { z_close(e->f); free(e->b); }
static void e_ve(ent_t *e, long p) { z_seek(e->f, p, 0); e->k = e->n = 0; e->pos = p; }
static int e_lee(ent_t *e, void *p, long n) { u8 *q = p; while (n > 0) { if (e->k == e->n) { e->n = z_read(e->f, e->b, ENT_N); e->k = 0; if (e->n <= 0) { if (e->n < 0) d_io = 1; e->n = 0; return 0; } } long c = MIN(n, e->n - e->k); memcpy(q, e->b + e->k, c); e->k += c; e->pos += c; q += c; n -= c; } return 1; }
static int nombre_vale(const char *n) { for (const char *p = n; *p;) { if (p[0] == '.' && p[1] == '.' && (p[2] == '/' || !p[2])) return 0; p = strchr(p, '/'); if (!p) break; p++; } return n[0] && n[0] != '/'; }
static void caminos(char *p) { for (char *q = p + 13; (q = strchr(q, '/')); q++) { *q = 0; L2(83, p, 0700); *q = '/'; } }
static int carga_base(int gi, const char *a) {   /* 0: entera */
    grupo_t *g = &G[gi]; ent_t e; if (e_abre(&e, a)) return -2; char m[4], n[NOMBRE_MAX + 1], p[1100]; u64 id = SUMA0; int ok = 0, k = 0;
    if (e_lee(&e, m, 4) && !memcmp(m, "ZPD1", 4)) for (;;) {
        struct { u32 l, m; u64 s; } h; if (!e_lee(&e, &h, 16)) break; if (!h.l) { ok = memcmp(&h.m, "ZID1", 4) || h.s == id; break; } if (h.l > NOMBRE_MAX || !e_lee(&e, n, h.l)) break; n[h.l] = 0; if (!nombre_vale(n)) break;
        casa_de(p, n); int aj = ajeno(gi, n); if (!aj) caminos(p); id = sigue(sigue(sigue(id, (u64)h.l << 32 | h.m), h.s), nsuma(n)); arch_t *x = busca(g, n, 1); u64 *v = h.s >> 40 ? 0 : malloc((h.s + BLO - 1) / BLO * 8 + 8); if (!x || !v) { free(v); break; } free(x->v.h); x->v = (ver_t){h.s, 0, v, h.m & 0777}; x->hecho = 1;
        int f = aj ? -1 : l_open(p, 0x241, h.m); u64 s = h.s; for (long i = 0; s;) { long c = MIN(s, sizeof lect); if (!e_lee(&e, lect, c)) break; if (f >= 0) l_write(f, lect, c); for (long o = 0; o < c; o += BLO) id = sigue(id, v[i++] = suma(lect + o, MIN((long)BLO, c - o))); s -= c; }
        if (f >= 0) l_close(f); if (s) { if (!aj) L1(87, p); olvida(g, x); break; } k++; }
    g->base = e.pos; g->id = g->cad = id; g->num = 0; g->jfin = 0; g->hay = ok; e_cierra(&e); plog("polen: datos de %s: %d archivos%s", a, k, ok ? "" : ", incompleto"); return ok ? 0 : -1; }
static int apunte(int gi, ent_t *e, int pon, u64 *cad) {   /* lee un apunte del diario; con pon lo aplica. 1: esta entero y cuadra */
    grupo_t *g = &G[gi]; struct { char q[4]; u32 n; u64 x; } c, z; char n[NOMBRE_MAX + 1], p[1100]; if (!e_lee(e, &c, 16) || memcmp(c.q, "ZPT1", 4) || c.x != g->num + 1) return 0; u64 k = sigue(sigue(g->cad, c.n), c.x);
    for (u32 i = 0; i < c.n; i++) {
        struct { u32 q, l, m, nr; u64 s; } h; if (!e_lee(e, &h, 24) || h.l > NOMBRE_MAX || (h.q != 1 && h.q != 2) || !e_lee(e, n, h.l)) return 0; n[h.l] = 0; if (!nombre_vale(n)) return 0;
        k = sigue(sigue(sigue(sigue(k, (u64)h.q << 32 | h.l), (u64)h.m << 32 | h.nr), h.s), nsuma(n)); casa_de(p, n); arch_t *x = busca(g, n, pon && h.q == 1); int f = -1;
        int aj = pon && ajeno(gi, n); if (pon && h.q == 2) { if (!aj) L1(87, p); if (x) olvida(g, x); } else if (pon && !aj) { caminos(p); f = l_open(p, 0x41, h.m); if (x) x->toca = x->hecho = 1; }
        for (u32 j = 0; j < h.nr; j++) { u64 t[2]; if (!e_lee(e, t, 16) || t[0] % BLO || t[0] > h.s || t[1] > h.s - t[0]) return 0; k = sigue(sigue(k, t[0]), t[1]);
            while (t[1]) { long l = MIN(t[1], sizeof lect); if (!e_lee(e, lect, l)) return 0; if (f >= 0) lsc(18, f, (long)lect, l, t[0], 0, 0); for (long o = 0; o < l; o += BLO) k = sigue(k, suma(lect + o, MIN((long)BLO, l - o))); t[0] += l; t[1] -= l; } }
        if (f >= 0) { L2(77, f, h.s); L2(91, f, h.m); l_close(f); } }
    if (!e_lee(e, &z, 16) || memcmp(z.q, "ZPF1", 4) || z.n != c.n || z.x != k) return 0; *cad = k; return 1; }
static int falta(const char *a) { zdirent z; int r = z_stat(a, &z); if (r == -5) d_io = 1; return r; }   /* distinto de 0: no esta, o no se puede saber (d_io) */
static int diario_de(const char *a, u64 id) { struct { char q[4]; u32 v; u64 id; } h; int f = z_open(a, O_READ); if (f < 0) { if (!falta(a)) d_io = 1; return 0; } long k = z_read(f, &h, 16); if (k < 0) d_io = 1; int r = k == 16 && !memcmp(h.q, "ZPJ1", 4) && h.v == 1 && h.id == id; z_close(f); return r; }
static void carga_diario(int gi, const char *a) {
    grupo_t *g = &G[gi]; ent_t e; int k = 0; if (!diario_de(a, g->id)) return; if (e_abre(&e, a)) { d_io = 1; return; } g->jfin = 16;
    for (u64 c;; k++) { e_ve(&e, g->jfin); if (!apunte(gi, &e, 0, &c)) break; e_ve(&e, g->jfin); if (!apunte(gi, &e, 1, &c)) { d_io = 1; break; } g->cad = c; g->num++; g->jfin = e.pos; }
    e_cierra(&e); plog("polen: diario de %s: %d apuntes, %ld KB", a, k, g->jfin >> 10); }
static void vacia(const char *dir, void *x) {   /* borra lo que hay dentro */
    long n; char *ns = lista(dir, &n); if (!ns) return; char *p = malloc(1100); for (long i = 0; p && i < n;) { int t = ns[i++]; snprintf(p, 1100, "%s/%s", dir, ns + i); i += strlen(ns + i) + 1; if (t == 4) { vacia(p, x); L1(84, p); } else L1(87, p); } free(p); free(ns); }
static void tira(int gi) { CADA(&G[gi], x) { char p[1100]; casa_de(p, x->n); if (!ajeno(gi, x->n)) L1(87, p); olvida(&G[gi], x); } }   /* fuera lo leido a medias */
static int d_otra;   /* el disco se ha ido mientras se leia: se empieza de nuevo cuando vuelva */
static int d_sigue(void) { if (!hay_disco()) { d_otra = 1; return 0; } return ui_confirm(name, _("El disco da errores al leer los datos guardados. Si sigues puede faltar lo último que hiciste; si no, no se cambia nada. ¿Abrir de todas formas?")); }
static int carga(int gi, const char *a, const char *t) {   /* la base; si no esta pero hay una nueva entera, se fue la luz justo al cambiarlas */
    if (falta(a) && !d_io && !falta(t)) { if (!carga_base(gi, t)) { z_rename(t, a); return 0; } tira(gi); if (d_io) return -1; z_unlink(t); } int r = carga_base(gi, a); if (r == -2 && !falta(a)) { d_io = 1; r = -1; } if (!r) z_unlink(t); return r; }
static int d_lee(void) {   /* 0 bien; 1 se usa la copia anterior; -1 no se ha podido */
    char a[120], b[120], c[120], d[120], t[120]; u64 t0 = z_ms(); int res = 0;
    /* si ya se abrio antes sin reiniciar, en memoria queda lo de entonces: manda lo guardado. Lo temporal no se acumula */
    por_carpeta(vacia, 0); vacia("/home/zunzun/.cache", 0); vacia("/tmp", 0); vacia("/var/tmp", 0); vacia("/dev/shm", 0);
    d_io = 0; dfile(a, "EXT"); dfile(b, "EXJ"); dfile(t, "NUX"); if (!carga(1, a, t)) carga_diario(1, b); else G[1].hay = 0;
    if (d_io) G[1].hay = d_io = 0; if (!G[1].hay) CADA(&G[1], x) x->hecho = 0;   /* se aprovecha lo leido, y se escribira de nuevo */
    dfile(a, "DAT"); dfile(b, "DIA"); dfile(c, "ANT"); dfile(d, "ANJ"); dfile(t, "NUE"); int r = carga(0, a, t); if (d_io && !d_sigue()) return -1; d_io = 0;
    if (r && !falta(c)) {   /* no esta, o esta estropeada: la anterior, con su diario */
        tira(0); if (!carga_base(0, c)) {
            int mio = diario_de(b, G[0].id), suyo = !mio && diario_de(d, G[0].id); if (d_io && !d_sigue()) return -1;
            if (r == -1) { aparta(a, 0); res = 1; } z_rename(c, a); if (suyo) { aparta(b, 1); z_rename(d, b); } plog("polen: se usa la copia anterior"); r = 0; }
        else { if (d_io && !d_sigue()) return -1; tira(0); carga_base(0, a); } } else if (r && d_io && !d_sigue()) return -1;   /* tampoco: lo que se pueda de la primera */
    if (!r) { d_io = 0; int mio = diario_de(b, G[0].id); if (!mio && !d_io && !falta(b)) { z_unlink(d); z_rename(b, d); } if (mio) carga_diario(0, b); if (d_io) { if (!d_sigue()) return -1; r = -1; } }   /* el diario de la otra base se queda con ella */
    if (r) { G[0].hay = 0; CADA(&G[0], x) x->hecho = 0; }   /* lo que hay en el disco no sirve para seguir: se escribira todo de nuevo */
    for (int i = 0; i < 2; i++) CADA(&G[i], x) {   /* las sumas de lo que ha tocado el diario, y por que numero de cambio va cada uno */
        char p[1100]; casa_de(p, x->n); u64 st[18]; if (L2(6, p, st)) { olvida(&G[i], x); continue; } if (x->toca) { int k = x->hecho; x->hecho = x->toca = 0; d_mal = 0; mira(x, p, st, 1, 1); if (x->p) { free(x->v.h); x->v = x->p->v; x->p->v.h = 0; p_deja(x); x->hecho = k; } } else x->v.cam = st[17]; }
    if (!hay_disco()) { d_otra = 1; return -1; } G[0].vio = !falta(a); plog("polen: datos leidos en %lu ms", z_ms() - t0); return res; }
#ifndef LX_PRUEBA
#define ESPERA_DISCO 100
#endif
static int d_load(void) {   /* 0 bien; 1 se usa la copia anterior; -1 no hay que abrir el programa */
    if (!datos[0]) return 0;
    for (;;) {
        for (int i = 0; i < ESPERA_DISCO && !hay_disco(); i++) z_sleep(100);
        if (!hay_disco()) {   /* un perfil vacio pareceria que se ha perdido todo; y al volver el disco se guardaria encima */
            plog("polen: falta el disco del sistema"); if (ui_confirm(name, _("El disco del sistema está desconectado, y ahí están tus marcadores, contraseñas e historial. Vuelve a conectarlo y pulsa Aceptar."))) continue;
            if (!ui_confirm(name, _("¿Abrir sin tus datos? Lo que hagas no se guardará; los tuyos no se tocan."))) return -1; plog("polen: se abre sin datos, y sin guardar"); datos[0] = 0; return 0; }
        d_otra = 0; int r = d_lee(); if (r >= 0 || !d_otra) return r; for (int i = 0; i < 2; i++) { CADA(&G[i], x) olvida(&G[i], x); G[i].hay = G[i].vio = 0; } } }
