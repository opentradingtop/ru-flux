/* Polen, parte nativa: llamadas de Linux desde un programa de ZunzunOS. Tras pl_enable() el programa puede usar a la vez las
   llamadas propias (int 0x40, z.h) y las de Linux (syscall): sockets Unix, memoria compartida, poll... con los programas que lanza. */
#pragma once
#ifndef LX_PRUEBA   /* en las pruebas del Mac las contesta la propia prueba */
static inline long lsc(long n, long a, long b, long c, long d, long e, long f) {
    register long r10 __asm__("r10") = d, r8 __asm__("r8") = e, r9 __asm__("r9") = f; long r;
    __asm__ volatile("syscall" : "=a"(r) : "a"(n), "D"(a), "S"(b), "d"(c), "r"(r10), "r"(r8), "r"(r9) : "rcx", "r11", "memory", "cc"); return r;
}
#endif
#define L0(n) lsc(n, 0, 0, 0, 0, 0, 0)
#define L1(n, a) lsc(n, (long)(a), 0, 0, 0, 0, 0)
#define L2(n, a, b) lsc(n, (long)(a), (long)(b), 0, 0, 0, 0)
#define L3(n, a, b, c) lsc(n, (long)(a), (long)(b), (long)(c), 0, 0, 0)
#define L4(n, a, b, c, d) lsc(n, (long)(a), (long)(b), (long)(c), (long)(d), 0, 0)
#define l_read(f, b, n) L3(0, f, b, n)
#define l_write(f, b, n) L3(1, f, b, n)
#define l_open(p, fl, m) L3(2, p, fl, m)
#define l_close(f) L1(3, f)
#define l_mmap(a, n, pr, fl, fd, o) lsc(9, (long)(a), n, pr, fl, fd, o)
#define l_munmap(a, n) L2(11, a, n)
#define l_getdents(f, b, n) L3(217, f, b, n)
#define l_wait(st) L4(61, -1, st, 1, 0)
#define l_kill(p, s) L2(62, p, s)
#define pl_enable(z) SC2(123, 0, z)
#define pl_olvida() SC2(123, 8, 0)   /* que la proxima vez se monte el paquete de cero */
#define pl_spawn(b, n) SC3(123, 1, b, n)
#define pl_evfd() SC1(123, 2)
#define pl_offset(s) SC2(123, 3, s)
#define pl_ice(v) SC2(123, 6, v)
#define pl_permite(p, w) SC3(123, 7, p, w)   /* deja leer esa carpeta o archivo de /sys a los programas de este paquete; con w, tambien guardar */
/* el GPS enchufado (rust/programa/lugar_c.rs): 1 posicion nueva en o, 0 nada nuevo, -1 no hay ninguno. Lo que no se sabe, en NaN */
typedef struct { double lat, lon, altura, error, error_altura, rumbo, velocidad; } zlugar;
int lugar_paso(u64 ahora, zlugar *o); void lugar_deja(void);
#define pl_info(o) SC2(123, 4, o)
#define pl_trace(a, b) SC3(123, 5, a, b)
