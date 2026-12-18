/* Prueba de carga de los nucleos: hilos que calculan, que piden y devuelven memoria, que fallan paginas a la vez, que usan
   archivos y que nacen y mueren, todo al mismo tiempo. Uso: estres [segundos por prueba]. Lo usa tools/nucleos_test.py */
#include "z.h"
#define MAXH 16
static int ncpu, seg = 3, malas; static volatile int para, vivos;
/* con "ver" y con "linux" los resultados salen tambien en una ventana: "estres ver", "estres linux" */
static zwin *V; static char VL[24][160]; static int nvl;
static void pinta(void) { g_clear(V, 0x0F172A); for (int i = 0; i < nvl; i++) g_text(V, 10, 10 + i * 18, VL[i], strstr(VL[i], "MAL") ? 0xFCA5A5 : strstr(VL[i], "FIN") ? 0xFDE68A : 0xD1D5DB); zw_present(V); }
static void en_ventana(const char *b) { if (!V) return; if (nvl == 24) { memmove(VL, VL[1], sizeof VL - sizeof VL[0]); nvl--; } strncpy0(VL[nvl++], b, 160); pinta(); }
static void dice(const char *b) { z_log(b); en_ventana(b); }
static void abre(const char *t) { V = zw_new(t, -1, -1, 900, 24 * 18 + 20, WF_DECOR); en_ventana("En marcha. Tarda menos de un minuto."); }
/* deja la ventana abierta con los resultados hasta que se cierre */
static void cierra(void) { if (!V) return; en_ventana("Ya puedes cerrar esta ventana."); zevent e; for (;;) { if (!z_event(&e, -1)) continue; if (e.type == EV_REDRAW) pinta(); else if (e.type == EV_CLOSE) return; } }
/* la prueba con hilos y procesos de Linux: lanza Polen y enseña lo que va dejando en el registro */
static int linux_(void) {
    abre("estres linux"); zdirent d; const char *pk = "/sys/DOCS/POLEN/LX.ZPK"; if (z_stat(pk, &d)) { dice("MAL: no esta /sys/DOCS/POLEN/LX.ZPK en esta memoria"); cierra(); return 1; }
    char a[120], marca[40]; snprintf(marca, sizeof marca, "estres linux %lu", z_ms()); z_log(marca); snprintf(a, sizeof a, "--prueba %s /usr/bin/lx %d", pk, seg); int pid = z_spawn("/rd/bin/polen", a); if (pid < 0) { dice("MAL: no se pudo abrir Polen"); cierra(); return 1; }
    char *l = malloc(262144); int vistas = 0, fin = 0; u64 t0 = z_ms(); zevent e;
    while (!fin && z_ms() - t0 < 180000) {
        if (z_event(&e, 300)) { if (e.type == EV_REDRAW) pinta(); else if (e.type == EV_CLOSE) return 1; }
        int n = z_dmesg(l, 262143), k = 0; if (n < 0) n = 0; l[n] = 0; char *q = strstr(l, marca); for (q = q ? q : l; q && *q; ) { char *f = strchr(q, '\n'); if (f) { *f = 0; if (f > q && f[-1] == '\r') f[-1] = 0; } char *x = strstr(q, "OK lx "); if (!x) x = strstr(q, "MAL lx "); if (!x && (x = strstr(q, "FIN lx: "))) fin = 1; if (x && k++ >= vistas) { en_ventana(x); vistas = k; } q = f ? f + 1 : 0; }
    }
    free(l); if (!fin) dice("MAL: la prueba no ha terminado"); cierra(); return !fin;
}
static void mira(const char *que, int ok, const char *det) { char b[160]; snprintf(b, sizeof b, "%s %s%s%s", ok ? "OK" : "MAL", que, *det ? ": " : "", det); dice(b); malas += !ok; }
typedef struct { int n; u64 v[8]; void (*f)(int, u64 *); } hilo_t;
static hilo_t H[MAXH];
static void entra(void *a) { hilo_t *h = a; h->f(h->n, h->v); __atomic_sub_fetch(&vivos, 1, __ATOMIC_SEQ_CST); SC1(120, 0); }
static void lanza(int n, void (*f)(int, u64 *)) { para = 0; for (int i = 0; i < n; i++) { memset(H[i].v, 0, sizeof H[i].v); H[i].n = i; H[i].f = f; __atomic_add_fetch(&vivos, 1, __ATOMIC_SEQ_CST); static u8 pila[MAXH][65536] __attribute__((aligned(64))); static u64 arg[MAXH][2]; extern void z_thread_entry(void); arg[i][0] = (u64)entra; arg[i][1] = (u64)&H[i]; if (SC3(10, (long)z_thread_entry, (long)(pila[i] + 65536 - 64), (long)arg[i]) < 0) mira("crear hilo", 0, ""); } }
static void espera(void) { para = 1; while (__atomic_load_n(&vivos, __ATOMIC_SEQ_CST)) z_sleep(2); z_sleep(150); }
static void azar(u64 *r) { *r ^= *r << 13; *r ^= *r >> 7; *r ^= *r << 17; }

/* 1. calculo puro: con N hilos tiene que cundir casi N veces mas */
static void f_calc(int n, u64 *v) { u64 r = 88172645463325252UL + n; while (!para) { for (int i = 0; i < 20000; i++) azar(&r); v[0]++; } v[1] = r; }
static u64 calc(int h) { lanza(h, f_calc); z_sleep(seg * 1000); para = 1; u64 s = 0; espera(); for (int i = 0; i < h; i++) s += H[i].v[0]; return s; }
/* 2. todos tocan por primera vez las mismas paginas: si dos pusieran cada uno la suya, se perderian sumas */
#define ZONA 0x1800000000UL
#define ZN 512
static volatile int ronda, listos;
static void f_falla(int n, u64 *v) { for (int k = 1; !para; k++) { while (ronda < k) if (para) return; for (int i = 0; i < ZN; i++) __atomic_add_fetch((u64 *)(ZONA + (u64)((i * 7 + n) % ZN) * 4096 + 8), 1, __ATOMIC_SEQ_CST); __atomic_add_fetch(&listos, 1, __ATOMIC_SEQ_CST); } }
/* 3. un hilo descarta paginas mientras los demas siguen escribiendo en ellas. Quien escriba en una pagina que ya no es suya estropea la de otro */
static void f_ensucia(int n, u64 *v) { u64 r = n + 1; while (!para) { azar(&r); *(volatile u64 *)(ZONA + (r % ZN) * 4096 + 16 * (n + 1)) = 0xBAD0BAD0BAD0BAD0UL; v[0]++; } }
/* 4. coma flotante: cada hilo con sus numeros, cambiando de nucleo y cortado por el reloj */
static void f_fpu(int n, u64 *v) { while (!para) { double a[2] = {n + 1, (n + 1) * 0.5}, s[2]; __asm__ volatile("movupd (%0), %%xmm7; movapd %%xmm7, %%xmm9; xorpd %%xmm8, %%xmm8; mov $30000, %%ecx; 1: addpd %%xmm7, %%xmm8; subpd %%xmm9, %%xmm8; addpd %%xmm7, %%xmm8; dec %%ecx; jnz 1b; movupd %%xmm8, (%1)" : : "r"(a), "r"(s) : "rcx", "memory"); if (s[0] != 30000.0 * a[0] || s[1] != 30000.0 * a[1]) v[1]++; v[0]++; } }
/* 5. archivos: cada hilo el suyo, comprobando lo que lee */
static char base[64];
static void f_arch(int n, u64 *v) { static u8 buf[MAXH][2][60000]; u8 *a = buf[n][0], *b = buf[n][1]; char p[96]; snprintf(p, sizeof p, "%s/E%d.BIN", base, n); u64 r = n * 77 + 5; while (!para) { azar(&r); long l = 1 + r % 60000; for (long i = 0; i < l; i++) a[i] = (u8)(r >> (i & 31)) + i; int f = z_open(p, O_WRITE | O_CREATE | O_TRUNC); if (f < 0) { v[1]++; break; } if (z_write(f, a, l) != l) v[1]++; z_close(f); f = z_open(p, O_READ); memset(b, 0, l); long k = 0, x; while (f >= 0 && k < l && (x = z_read(f, b + k, l - k)) > 0) k += x; if (f >= 0) z_close(f); if (k != l || memcmp(a, b, l)) v[1]++; v[0]++; } z_unlink(p); }
/* 6. llamadas cortas sin parar, con esperas de un milisegundo de vez en cuando */
static void f_llama(int n, u64 *v) { u64 a = z_ms(); while (!para) { u64 b = z_ms(); if (b < a) v[1]++; a = b; if (!(++v[0] & 1023)) z_sleep(1); } }

int main(const char *arg) {
    char b[160]; if (arg && *arg >= '1' && *arg <= '9') seg = *arg - '0';
    if (arg && strstr(arg, "linux")) return linux_();
    if (arg && strstr(arg, "ver")) abre("estres");
    static u64 inf[65]; ncpu = z_cores(2, 0, 0); snprintf(b, sizeof b, "nucleos: %d en uso de %ld", ncpu, z_cores(0, (u64)inf, 65)); dice(b); int h = MIN(MAX(ncpu, 2), MAXH);
    if (arg && strstr(arg, "nace")) z_exit(7);
    if (arg && strstr(arg, "libre")) { zsys s; z_sysinfo(&s); snprintf(b, sizeof b, "libre %lu KB", s.mem_free >> 10); z_log(b); return 0; }
    if (arg && strstr(arg, "registro")) { for (int i = 1; i <= 3000; i++) { snprintf(b, sizeof b, "linea %d para llenar el registro", i); z_log(b); } return 0; }
    if (arg && strstr(arg, "sigue")) { SC3(118, 0, ZONA, ZN * 4096); lanza(h, f_ensucia); z_log("en marcha hasta que lo maten"); for (;;) SC3(118, 2, ZONA, ZN * 4096); }
    zmount m[8]; int nm = z_mounts(m, 8); strncpy0(base, "/rd", sizeof base); for (int i = 0; i < nm; i++) if (!strcmp(m[i].name, "sys") && !m[i].ro) strncpy0(base, "/sys", sizeof base);
    u64 c1 = calc(1), cn = calc(ncpu); snprintf(b, sizeof b, "%lu con 1 hilo, %lu con %d: x%lu.%02lu", c1, cn, ncpu, cn / MAX(c1, 1), cn * 100 / MAX(c1, 1) % 100); mira("calculo", cn > 0, b);
    if (ncpu > 1) { z_cores(1, 1, 0); u64 c = calc(ncpu); snprintf(b, sizeof b, "%lu con %d hilos en 1 nucleo: x%lu.%02lu", c, ncpu, c / MAX(c1, 1), c * 100 / MAX(c1, 1) % 100); int k = z_cores(2, 0, 0); z_cores(1, 0, 0); mira("usar un solo nucleo", k == 1 && c * 10 < cn * (ncpu > 2 ? 6 : 8) && z_cores(2, 0, 0) == ncpu, b); }
    if (SC3(118, 0, ZONA, ZN * 4096)) mira("reservar memoria", 0, ""); else {
        ronda = listos = 0; lanza(h, f_falla); u64 t = z_ms(), rs = 0, mal = 0;
        while (z_ms() - t < (u64)seg * 1000) { listos = 0; __atomic_add_fetch(&ronda, 1, __ATOMIC_SEQ_CST); while (__atomic_load_n(&listos, __ATOMIC_SEQ_CST) < h) __asm__("pause"); for (int i = 0; i < ZN; i++) if (*(u64 *)(ZONA + i * 4096UL + 8) != (u64)h) mal++; SC3(118, 2, ZONA, ZN * 4096); for (int i = 0; i < ZN; i += 97) if (*(u64 *)(ZONA + i * 4096UL + 8)) mal++; SC3(118, 2, ZONA, ZN * 4096); rs++; }
        espera(); snprintf(b, sizeof b, "%lu rondas de %d paginas, %lu mal", rs, ZN, mal); mira("paginas nuevas a la vez", !mal && rs, b);
        /* 3 */
        u64 z2 = ZONA + (1UL << 30), vueltas = 0; mal = 0; SC3(118, 0, z2, ZN * 4096); lanza(h, f_ensucia); t = z_ms();
        while (z_ms() - t < (u64)seg * 1000) { SC3(118, 2, ZONA, ZN * 4096); for (int i = 0; i < ZN; i++) for (int k = 0; k < 512; k++) ((u64 *)(z2 + i * 4096UL))[k] = i * 512 + k; for (int i = 0; i < ZN; i++) for (int k = 0; k < 512; k++) if (((u64 *)(z2 + i * 4096UL))[k] != (u64)(i * 512 + k)) mal++; SC3(118, 2, z2, ZN * 4096); vueltas++; }
        espera(); snprintf(b, sizeof b, "%lu vueltas, %lu datos pisados", vueltas, mal); mira("memoria que cambia de dueno", !mal && vueltas, b); SC3(118, 1, z2, 0); SC3(118, 1, ZONA, 0);
    }
    u64 s = 0, e = 0; lanza(h * 2 > MAXH ? MAXH : h * 2, f_fpu); z_sleep(seg * 1000); espera(); for (int i = 0; i < MAXH; i++) { s += H[i].v[0]; e += H[i].v[1]; H[i].v[0] = H[i].v[1] = 0; } snprintf(b, sizeof b, "%lu cuentas, %lu mal", s, e); mira("coma flotante", s && !e, b);
    lanza(h, f_llama); z_sleep(seg * 1000); espera(); s = e = 0; for (int i = 0; i < h; i++) { s += H[i].v[0]; e += H[i].v[1]; } snprintf(b, sizeof b, "%lu por segundo, %lu veces hacia atras", s / seg, e); mira("llamadas y reloj", s && !e, b);
    lanza(MIN(h, 4), f_arch); z_sleep(seg * 1000); espera(); s = e = 0; for (int i = 0; i < 4; i++) { s += H[i].v[0]; e += H[i].v[1]; } snprintf(b, sizeof b, "%lu escritos y leidos en %s, %lu mal", s, base, e); mira("archivos", s && !e, b);
    /* hilos y programas que nacen y mueren mientras otros calculan */
    u64 t = z_ms(), nh = 0, np = 0; while (z_ms() - t < (u64)seg * 1000) { lanza(h, f_calc); z_sleep(1); para = 1; while (__atomic_load_n(&vivos, __ATOMIC_SEQ_CST)) z_sleep(1); z_sleep(1); nh += h; if (z_spawn("/rd/bin/estres", "1 nace") >= 0) np++; } z_sleep(400);
    static zproc P[64]; int n = z_procs(P, 64), q = 0; for (int i = 0; i < n; i++) if (!strcmp(P[i].name, "estres")) q++; snprintf(b, sizeof b, "%lu hilos y %lu programas, queda %d", nh, np, q); mira("nacer y morir", nh && np && q == 1, b);
    z_cores(0, (u64)inf, 65); u64 a0[65]; memcpy(a0, inf, sizeof a0); z_sleep(1000); z_cores(0, (u64)inf, 65); char *w = b; for (int i = 0; i < ncpu; i++) w += snprintf(w, b + sizeof b - w, " %lu%%", (inf[1 + 2 * i] - a0[1 + 2 * i]) * 100 / MAX(1, inf[0] - a0[0])); snprintf(w, b + sizeof b - w, " (esperando al nucleo en total:"); w += strlen(w); u64 we = 0; for (int i = 0; i < ncpu; i++) we += inf[2 + 2 * i]; snprintf(w, b + sizeof b - w, " %lu ms)", we / 1000); mira("reposo", 1, b);
    snprintf(b, sizeof b, "FIN estres: %d mal", malas); dice(b); cierra(); return malas;
}
