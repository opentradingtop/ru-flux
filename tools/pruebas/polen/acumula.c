/* Prueba de uso prolongado: lo que un navegador va acumulando (zonas de memoria, memoria repartida a trozos, un perfil cada vez
   mayor) no puede hacer mas lenta cada llamada. Programa de Linux sin bibliotecas: se compila en el Mac con clang (ver acumula.sh).
     acumula zonas          lo que tarda mmap con 10, 1000, 5000 y 20000 zonas
     acumula memoria MB     lo que tardan los mensajes de 32 KB entre procesos con la memoria cada vez mas llena y a trozos
     acumula perfil MB SEG  un perfil de MB que cambia un poco cada vez, durante SEG: el mayor paron que ve el programa
     acumula mira           comprueba que ese perfil vuelve igual tras cerrarlo */
typedef unsigned char u8; typedef unsigned int u32; typedef unsigned long u64; typedef long i64;
static long sc(long n, long a, long b, long c, long d, long e, long f) { register long r10 __asm__("r10") = d, r8 __asm__("r8") = e, r9 __asm__("r9") = f; long r; __asm__ volatile("syscall" : "=a"(r) : "a"(n), "D"(a), "S"(b), "d"(c), "r"(r10), "r"(r8), "r"(r9) : "rcx", "r11", "memory"); return r; }
#define S(n, a, b, c) sc(n, (long)(a), (long)(b), (long)(c), 0, 0, 0)
void *memset(void *d, int c, u64 n) { u8 *p = d; while (n--) *p++ = c; return d; }
void *memcpy(void *d, const void *s, u64 n) { u8 *p = d; const u8 *q = s; while (n--) *p++ = *q++; return d; }
static u64 us(void) { struct { long s, n; } t; S(228, 1, &t, 0); return t.s * 1000000ul + t.n / 1000; }
static void duerme(long ms) { struct { long s, n; } t = {ms / 1000, ms % 1000 * 1000000}; S(35, &t, 0, 0); }
static char ln[256]; static int lk; static void ps(const char *s) { while (*s && lk < 250) ln[lk++] = *s++; } static void pn(u64 v) { char b[24]; int k = 24; do b[--k] = '0' + v % 10; while (v /= 10); while (k < 24 && lk < 250) ln[lk++] = b[k++]; } static void fl(void) { ln[lk++] = '\n'; S(1, 1, ln, lk); lk = 0; }
static u64 num(const char *s) { u64 v = 0; while (s && *s >= '0' && *s <= '9') v = v * 10 + *s++ - '0'; return v; }
static int igual(const char *a, const char *b) { while (*a && *a == *b) a++, b++; return *a == *b; }
static void *mapa(u64 n, int prot) { long r = sc(9, 0, n, prot, 0x22, -1, 0); return r < 0 && r > -4096 ? 0 : (void *)r; }
static void zonas(void) {
    static const int N[] = {10, 1000, 5000, 20000}; int hay = 0;
    for (int k = 0; k < 4; k++) {
        while (hay < N[k]) { u8 *p = mapa(1 << 20, 3); if (!p) { ps("MAL sin zonas"); fl(); return; } for (int i = 0; i < 128 && hay < N[k]; i++, hay++) S(11, p + i * 8192, 4096, 0); }   /* huecos de una pagina entre zonas de una pagina */
        u64 t = us(); for (int i = 0; i < 2000; i++) { void *p = mapa(65536, 3); S(11, p, 65536, 0); } t = us() - t; ps("ZONAS "); pn(N[k]); ps(": "); pn(t * 1000 / 2000); ps(" ns cada mmap+munmap"); fl();
    }
}
static u8 msg[32768];
static void mensajes(const char *q, u64 x) { int s[2]; if (sc(53, 1, 1, 0, (long)s, 0, 0)) { ps("MAL socketpair"); fl(); return; } u64 t = us(); int n = 0; for (; n < 2000; n++) { if (S(1, s[0], msg, 32768) != 32768) break; u64 g = 0; while (g < 32768) { long r = S(0, s[1], msg, 32768 - g); if (r <= 0) break; g += r; } } t = us() - t; ps(q); pn(x); ps(" MB: "); pn(t * 1000 / (n ? n : 1)); ps(" ns cada mensaje de 32 KB"); fl(); S(3, s[0], 0, 0); S(3, s[1], 0, 0); }
static void memoria(u64 mb) {   /* se llena la memoria y se suelta una de cada tres paginas: quedan huecos, pero casi ninguno de varias seguidas */
    mensajes("MEMORIA ", 0); u64 paso = mb / 8;
    for (int k = 1; k <= 8; k++) { u8 *p = mapa(paso << 20, 3); if (!p) { ps("MAL sin memoria"); fl(); return; } for (u64 i = 0; i < paso << 20; i += 4096) p[i] = 1; for (u64 i = 0; i < paso << 20; i += 3 * 4096) S(28, p + i, 4096, 4); mensajes("MEMORIA ", paso * k); }
}
static const char *const D = "/home/zunzun/.perfil"; static char ru[96];
static const char *const LIS = "/3870112724rsegmnoittet-es.files";   /* uno de cada diez va donde Firefox deja las listas de Mozilla, que se guardan aparte */
static char *ruta(int i) { int k = 0; for (const char *s = D; *s; s++) ru[k++] = *s; if (i % 10 == 9) for (const char *s = LIS; *s; s++) ru[k++] = *s; ru[k++] = '/'; ru[k++] = 'f'; for (int d = 1000; d; d /= 10) ru[k++] = '0' + i / d % 10; ru[k] = 0; return ru; }
#define NF 400
static u8 bl[65536]; static void llena(u64 sem, u64 n) { for (u64 i = 0; i < n / 8; i++) { sem = sem * 6364136223846793005ul + 1442695040888963407ul; ((u64 *)bl)[i] = sem >> 7; } }
static u64 suma(int fd, u64 h) { long r; while ((r = S(0, fd, bl, 65536)) > 0) for (long i = 0; i < r; i++) h = (h ^ bl[i]) * 1099511628211ul; return h; }
static void resumen(const char *q) { u64 h = 14695981039346656037ul, n = 0; for (int i = 0; i < NF; i++) { int f = S(2, ruta(i), 0, 0); if (f < 0) continue; n++; h = suma(f, h ^ i); S(3, f, 0, 0); } ps(q); pn(n); ps(" archivos, suma "); pn(h); fl(); }
static void perfil(u64 mb, u64 seg) {
    S(83, D, 0700, 0); { char *q = ruta(9); int k = 0; while (q[k]) k++; while (q[k] != '/') k--; q[k] = 0; S(83, q, 0700, 0); } u64 cada = (mb << 20) / NF / 65536 * 65536; if (!cada) cada = 65536; for (int i = 0; i < NF; i++) { int f = S(2, ruta(i), 0x242, 0600); for (u64 o = 0; o < cada; o += 65536) { llena(i * 1000003ul + o, 65536); S(1, f, bl, 65536); } S(3, f, 0, 0); } ps("PERFIL listo"); fl();
    u64 t0 = us(), ant = t0, peor = 0, corte = t0, v = 0, lentos = 0; while (us() - t0 < seg * 1000000) {
        duerme(5); u64 a = us(), d = a - ant; ant = a; if (d > peor) peor = d; if (d > 100000) lentos++;
        if (++v % 20 == 0) { int i = v / 20 % 11; int f = S(2, ruta(i), 2, 0); llena(v, 4096); sc(18, f, (long)bl, 4096, v * 4096 % cada, 0, 0); S(3, f, 0, 0); ant = us(); }
        if (a - corte > 15000000) { ps("PERFIL "); pn((a - t0) / 1000000); ps(" s: peor paron "); pn(peor / 1000); ps(" ms, "); pn(lentos); ps(" de mas de 100 ms"); fl(); corte = a; peor = lentos = 0; ant = us(); }
    }
    resumen("PERFIL al cerrar: ");
}
__attribute__((noreturn)) void inicio(long *sp) {
    long c = sp[0]; char **v = (char **)(sp + 1); const char *q = c > 1 ? v[1] : "";
    if (igual(q, "zonas")) zonas(); else if (igual(q, "memoria")) memoria(num(c > 2 ? v[2] : "1000")); else if (igual(q, "perfil")) perfil(num(c > 2 ? v[2] : "64"), num(c > 3 ? v[3] : "60")); else if (igual(q, "mira")) resumen("MIRA: "); else { ps("MAL orden"); fl(); }
    ps("FIN "); ps(q); fl(); for (;;) S(231, 0, 0, 0);
}
__asm__(".globl _start\n_start: mov %rsp, %rdi\nand $-16, %rsp\ncall inicio\n");
