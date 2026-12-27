/* capa minima para probar user/lib/zhora.c en el Mac: un equipo de mentira con su reloj, sus ajustes, su WiFi y sus servidores de hora */
#pragma once
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <ctype.h>
#include <stdarg.h>
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned u32; typedef int i32; typedef long i64; typedef unsigned long u64;
#define _(s) (s)
enum { L_ES, L_EN, L_DE, L_N };
typedef struct { u8 hwmac[6]; } zsys; static struct { int lang; } TH;
static long rtc; static int desfase, puestas; static u64 reloj_ms = 1000; static u8 wifi[128];
static inline void z_sysinfo(zsys *s) { memset(s, 0, sizeof *s); s->hwmac[5] = 7; }
long z_fecha_seg(const u32 *t); void z_seg_fecha(long s, u32 *t);
static inline void z_time(u32 *t) { z_seg_fecha(rtc + desfase * 60L, t); }
static inline void z_rtc_set(const u32 *t) { rtc = z_fecha_seg(t) - desfase * 60L; puestas++; }
static inline int z_rtc_desfase(int pon, int m) { int v = desfase; if (pon) desfase = m; return v; }
static inline u64 z_ms(void) { return reloj_ms; }
static inline void z_sleep(int ms) { reloj_ms += ms; }
static inline u32 rnd(void) { return rand(); }
static inline u64 z_cycles(void) { return rand(); }
static inline void strncpy0(char *d, const char *s, size_t n) { size_t i = 0; for (; s[i] && i + 1 < n; i++) d[i] = s[i]; d[i] = 0; }
void z_cfg_gets(const char *k, char *o, int cap); void z_cfg_sets(const char *k, const char *v);
static inline int z_cfg_get(const char *k, int d) { char v[64]; z_cfg_gets(k, v, 64); return v[0] ? atoi(v) : d; }
static inline int z_wifi(int op, void *p, long n, const void *q) { memcpy(p, wifi, 128); return 0; }
int z_parse_ip(const char *s, u32 *ip); int z_dns(const char *h, u32 *ip); long z_sendto(int s, u32 ip, int port, const void *b, long n); long z_recvfrom(int s, void *b, long n, int to, u32 *from);
static inline int z_socket(int t) { return 1; }
static inline int z_close(int s) { return 0; }
static inline long z_bat_ctl(int op, long a, long b) { return 0; }   /* no es un Mac */
