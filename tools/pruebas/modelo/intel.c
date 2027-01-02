/* El motor de LUMEN tal como va en Ru Flux (rust/modelo/c.rs, para procesadores Intel), en el Mac con Rosetta. Aqui estan las pocas
   cosas que le da el sistema. intel (solo las cuentas) o intel MODELO.gguf "PREGUNTA" [MAX] [HILOS] */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <pthread.h>
#include <sched.h>
#include <time.h>
#include <sys/mman.h>
#include <stdint.h>
typedef uint64_t u64; typedef uint32_t u32;
#include "../../../user/apps/lumen/local.h"
static int hilos = 4; int mo_nucleos(void) { return hilos; }
int mo_archivo(const char *p) { return open(p, O_RDONLY); } void mo_suelta(int f) { close(f); } long mo_ve(int f, long o, int w) { return lseek(f, o, w); }
/* los pesos de mas de 4 GB no se copian: se usa el archivo tal cual, que no llena la memoria del Mac */
static const char *el_archivo; static char *ma; static u64 mn;
static void *za; static u64 zn; void *mo_zona(u64 n) { if (!n) { if (ma) munmap(ma, mn); else if (zn) munmap(za, zn); ma = 0; zn = 0; return 0; } zn = n;
    if (n >> 32) { int f = open(el_archivo, O_RDONLY); mn = lseek(f, 0, 2); ma = mmap(0, mn, PROT_READ, MAP_PRIVATE, f, 0); close(f); if (ma == MAP_FAILED || mn < n) { ma = 0; zn = 0; return 0; } return za = ma + (mn - n); } za = mmap(0, n, PROT_READ | PROT_WRITE, MAP_ANON | MAP_PRIVATE, -1, 0); return za == MAP_FAILED ? 0 : za; }
long mo_lee(int f, void *b, long n) { if (ma && (char *)b >= ma && (char *)b < ma + mn) { if (lseek(f, 0, 1) != (char *)b - ma) { fprintf(stderr, "los pesos no llegan al final del archivo\n"); return -1; } return lseek(f, n, 1) < 0 ? -1 : n; } return read(f, b, n); }
void mo_duerme(int ms) { if (ms) usleep(ms * 1000); else sched_yield(); } u64 mo_ms(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000 + t.tv_nsec / 1000000; }
typedef struct { void (*f)(void *); void *a; } ar; static void *va(void *x) { ar *r = x; r->f(r->a); return 0; } int z_thread(void (*f)(void *), void *a, int p) { ar *r = malloc(sizeof *r); r->f = f; r->a = a; pthread_t t; return pthread_create(&t, 0, va, r); }
static u64 t0, t1; static int di(void *c, int q, const char *b, long n) { if (q == 2 && n) { if (!t1) t1 = mo_ms(); fwrite(b, 1, n, stdout); fflush(stdout); } return 0; }
int iguales(void); int main(int n, char **a) {
    { int m = iguales(); fprintf(stderr, "cuentas de Intel distintas de las hechas a mano: %d\n", m); if (m) return 9; }
    if (n > 4) hilos = atoi(a[4]); fprintf(stderr, "ritmo: %u MB/s\n", mo_ritmo()); if (n < 3) return 0;
    el_archivo = a[1]; mo_pide p; char cl[24]; int e = mo_mira(a[1], &p, cl, 24, 0); mo_equipo q = {16000, 14000, 50000, 0, 10000}; mo_juicio j; mo_juzga(&q, &p, &j); fprintf(stderr, "%s: error %d, cabe %d, necesita %u MB, %u,%u fichas/s, recuerda %u\n", cl, e, j.cabe, j.necesita, j.decimas / 10, j.decimas % 10, j.fichas); if (e) return e;
    t0 = mo_ms(); e = mo_abre(a[1], 2048, di, 0); fprintf(stderr, "abre: %d en %lu ms\n", e, (long)(mo_ms() - t0)); if (e) return e;
    const char *t[4] = {a[2]}; int w[4] = {1}; mo_cuentas o; t0 = mo_ms(); e = mo_charla(w, t, 1, 0, n > 3 ? atoi(a[3]) : 40, 0, di, 0, &o); u64 f = mo_ms();
    fprintf(stderr, "\n%d: %u de pregunta, %u leidas a %.1f/s, %u dichas a %.1f/s\n", e, o.de_pregunta, o.releidas, o.releidas * 1000.0 / (t1 - t0 + 1), o.de_respuesta, o.de_respuesta * 1000.0 / (f - t1 + 1)); mo_cierra(); return e; }
