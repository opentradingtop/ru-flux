/* Prueba de carga de los nucleos para la capa de Linux (Polen), sin biblioteca de C: hilos, futex, memoria que se suelta y se protege
   mientras otros escriben, fork con hilos en marcha y procesos que se matan. Se compila en el Mac (tools/nucleos_test.py).
   Uso: lx [segundos por prueba] */
typedef unsigned long u64; typedef long i64; typedef unsigned u32; typedef unsigned char u8;
static long sc(long n, long a, long b, long c, long d, long e, long f) { register long r10 __asm__("r10") = d, r8 __asm__("r8") = e, r9 __asm__("r9") = f; long r; __asm__ volatile("syscall" : "=a"(r) : "a"(n), "D"(a), "S"(b), "d"(c), "r"(r10), "r"(r8), "r"(r9) : "rcx", "r11", "memory"); return r; }
#define S(...) S_(__VA_ARGS__, 0, 0, 0, 0, 0, 0, 0)
#define S_(n, a, b, c, d, e, f, ...) sc(n, (long)(a), (long)(b), (long)(c), (long)(d), (long)(e), (long)(f))
enum { WRITE = 1, MMAP = 9, MPROTECT, MUNMAP, SIGACTION = 13, YIELD = 24, MADVISE = 28, NANOSLEEP = 35, GETPID = 39, CLONE = 56, FORK, EXIT = 60, WAIT4, KILL, FUTEX = 202, AFINIDAD = 204, RELOJ = 228, GRUPO = 231 };
void *memset(void *d, int v, u64 n) { u8 *p = d; while (n--) *p++ = v; return d; } void *memcpy(void *d, const void *s, u64 n) { u8 *p = d; const u8 *q = s; while (n--) *p++ = *q++; return d; }
static int malas, ncpu, seg = 2;
static char L[256]; static int ln; static void t(const char *s) { while (*s) L[ln++] = *s++; } static void num(u64 v) { char b[24]; int i = 24; do b[--i] = '0' + v % 10; while (v /= 10); while (i < 24) L[ln++] = b[i++]; }
static void fin(void) { L[ln++] = '\n'; S(WRITE, 1, L, ln); ln = 0; }
static void mira(const char *que, int ok, u64 a, const char *ta, u64 b, const char *tb) { t(ok ? "OK lx " : "MAL lx "); t(que); t(": "); num(a); t(ta); num(b); t(tb); fin(); malas += !ok; }
static u64 ms(void) { i64 v[2]; S(RELOJ, 1, v); return v[0] * 1000 + v[1] / 1000000; } static void duerme(long m) { i64 v[2] = {m / 1000, m % 1000 * 1000000}; S(NANOSLEEP, v); }
static volatile int para;
/* ---- hilos ---- */
#define MAXH 8
typedef struct { void (*f)(int, u64 *); int n; volatile int tid; u64 v[4]; } hilo_t; static hilo_t H[MAXH]; static u8 pila[MAXH + 1][65536] __attribute__((aligned(64))); static int nh;
long nace(long fl, void *sp, void *ptid, void *ctid, void *f, void *arg);
__asm__(".globl nace\nnace:\n mov %rcx,%r10\n sub $16,%rsi\n mov %r8,(%rsi)\n mov %r9,8(%rsi)\n xor %r8d,%r8d\n mov $56,%eax\n syscall\n test %rax,%rax\n jnz 1f\n xor %ebp,%ebp\n pop %rax\n pop %rdi\n call *%rax\n xor %edi,%edi\n mov $60,%eax\n syscall\n1: ret\n");
static void entra(hilo_t *h) { h->f(h->n, h->v); }
static void lanza(int n, void (*f)(int, u64 *)) { para = 0; nh = n; for (int i = 0; i < n; i++) { H[i].f = f; H[i].n = i; memset(H[i].v, 0, sizeof H[i].v); if (nace(0x10000 | 0x100 | 0x200 | 0x400 | 0x800 | 0x40000 | 0x200000 | 0x100000, pila[i] + 65536, (void *)&H[i].tid, (void *)&H[i].tid, entra, &H[i]) < 0) mira("crear hilo", 0, i, "", 0, ""); } }
static void espera(void) { para = 1; for (int i = 0; i < nh; i++) for (int v; (v = H[i].tid);) S(FUTEX, &H[i].tid, 0, v); }
static void azar(u64 *r) { *r ^= *r << 13; *r ^= *r >> 7; *r ^= *r << 17; }
/* ---- 1. cerrojo con futex ---- */
static volatile int mx; static u64 suma; static void coge(void) { int c = __sync_val_compare_and_swap(&mx, 0, 1); if (!c) return; if (c != 2) c = __sync_lock_test_and_set(&mx, 2); while (c) { S(FUTEX, &mx, 128, 2); c = __sync_lock_test_and_set(&mx, 2); } }
static void suelta(void) { if (__sync_fetch_and_sub(&mx, 1) != 1) { __sync_lock_release(&mx); S(FUTEX, &mx, 129, 1); } }
static void f_mutex(int n, u64 *v) { while (!para) { coge(); suma++; for (volatile int i = 0; i < 20; i++) {} suelta(); v[0]++; } }
/* ---- 2. FUTEX_WAKE_OP suma en la memoria del programa mientras otros suman a la vez ---- */
static volatile u32 op_[16]; static void f_op(int n, u64 *v) { while (!para) { if (n & 1) __sync_fetch_and_add(&op_[8], 1); else S(FUTEX, &op_[0], 133, 1, 1, &op_[8], 1u << 28 | 1u << 12); v[0]++; } }
/* ---- 3. una region que se vacia mientras otros escriben en ella; las paginas van a otra region ---- */
#define PAG 256
static u8 *R, *Z; static void f_ensucia(int n, u64 *v) { u64 r = n + 1; while (!para) { azar(&r); *(volatile u64 *)(R + r % PAG * 4096 + 16 * (n + 1)) = 0xBAD0BAD0BAD0BAD0UL; v[0]++; } }
/* ---- 4. fork con hilos escribiendo: el hijo no puede ver nada de lo que se escriba despues ---- */
static u64 resumen(void) { u64 s = 0; for (int i = 0; i < PAG; i++) for (int k = 0; k < 20; k++) s = s * 31 + ((volatile u64 *)(R + i * 4096))[k]; return s; }
static void f_cuenta(int n, u64 *v) { u64 r = n + 1; while (!para) { azar(&r); ++*(volatile u64 *)(R + r % PAG * 4096 + 16 * (n + 1)); v[0]++; } }
/* ---- 5. proteger contra escritura mientras otros escriben: mientras esta protegida no puede cambiar ---- */
static volatile int avisos; static void h_segv(int s) { __sync_fetch_and_add(&avisos, 1); S(YIELD); }
void vuelve(void); __asm__(".globl vuelve\nvuelve: mov $15,%eax\n syscall\n");
static void f_gira(int n, u64 *v) { for (;;) v[0]++; }
void inicio(long *sp) {
    long argc = sp[0]; char **argv = (char **)(sp + 1); if (argc > 1) seg = argv[1][0] - '0';
    u64 m[16] = {0}; S(AFINIDAD, 0, sizeof m, m); for (int i = 0; i < 16; i++) ncpu += __builtin_popcountl(m[i]); int h = ncpu < 2 ? 2 : ncpu > MAXH ? MAXH : ncpu; t("lx nucleos: "); num(ncpu); fin();
    R = (u8 *)S(MMAP, 0, PAG * 4096, 3, 0x22, -1, 0); Z = (u8 *)S(MMAP, 0, PAG * 4096, 3, 0x22, -1, 0);
    u64 s = 0; lanza(h, f_mutex); duerme(seg * 1000); espera(); for (int i = 0; i < h; i++) s += H[i].v[0]; mira("cerrojo con futex", s == suma && s, s, " veces, suma ", suma, "");
    s = 0; lanza(h, f_op); duerme(seg * 1000); espera(); for (int i = 0; i < h; i++) s += H[i].v[0]; mira("FUTEX_WAKE_OP", (u32)s == op_[8], s, " sumas, quedan ", op_[8], "");
    u64 mal = 0, n = 0, fin_; lanza(h - 1, f_ensucia); fin_ = ms() + seg * 1000;
    while (ms() < fin_) { S(MADVISE, R, PAG * 4096, 4); for (int i = 0; i < PAG; i++) for (int k = 0; k < 512; k += 2) ((volatile u64 *)(Z + i * 4096))[k] = i * 512 + k; for (int i = 0; i < PAG; i++) for (int k = 0; k < 512; k += 2) mal += ((volatile u64 *)(Z + i * 4096))[k] != (u64)(i * 512 + k);
        if (++n & 1) S(MADVISE, Z, PAG * 4096, 4); else { S(MUNMAP, Z, PAG * 4096); Z = (u8 *)S(MMAP, 0, PAG * 4096, 3, 0x22, -1, 0); } } espera(); mira("memoria que cambia de dueno", !mal && n, n, " vueltas, ", mal, " datos pisados");
    mal = n = 0; lanza(h - 1, f_cuenta); fin_ = ms() + seg * 1000;
    while (ms() < fin_) { long p = S(FORK); if (!p) { u64 a = resumen(); duerme(3); u64 b = resumen(); S(GRUPO, a != b); } int st = -1; if (p < 0 || S(WAIT4, p, &st, 0, 0) != p || st) mal++; n++; } espera(); mira("fork con hilos escribiendo", !mal && n, n, " hijos, ", mal, " vieron cambios");
    struct { void (*f)(int); u64 fl; void (*r)(void); u64 ma; } sa = {h_segv, 0x44000000, vuelve, 0}; S(SIGACTION, 11, &sa, 0, 8);
    mal = n = 0; lanza(h - 1, f_cuenta); fin_ = ms() + seg * 1000;
    while (ms() < fin_) { S(MPROTECT, R, PAG * 4096, 1); u64 a = resumen(); for (volatile int i = 0; i < 20000; i++) {} mal += a != resumen(); S(MPROTECT, R, PAG * 4096, 3); n++; } espera(); mira("proteger mientras otros escriben", !mal && n && avisos, n, " veces, ", mal, " cambiaron estando protegidas");
    mal = n = 0; fin_ = ms() + seg * 1000; while (ms() < fin_) { long p = S(FORK); if (!p) { lanza(h, f_gira); f_gira(0, H[0].v); } duerme(n % 7); S(KILL, p, 9); int st = 0; if (S(WAIT4, p, &st, 0, 0) != p || st != 9) mal++; n++; } mira("matar procesos con hilos en marcha", !mal && n, n, " procesos, ", mal, " mal");
    t("FIN lx: "); num(malas); t(" mal"); fin(); S(GRUPO, malas);
}
__asm__(".globl _start\n_start: xor %ebp,%ebp\n mov %rsp,%rdi\n and $-16,%rsp\n call inicio\n");
