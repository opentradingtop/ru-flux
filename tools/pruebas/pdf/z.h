/* Sustituto de user/lib/z.h para probar el motor de PDF en el Mac */
#pragma once
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <stdarg.h>
#include <math.h>
#include <stdint.h>
typedef uint8_t u8; typedef uint16_t u16; typedef uint32_t u32; typedef uint64_t u64; typedef int32_t i32; typedef int64_t i64;
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define z_sqrt sqrt
#define z_fabs fabs
#define z_sin sin
#define z_cos cos
#define z_atan atan
#define z_pow pow
#define z_ln log
#define z_exp exp
#define z_floor floor
static inline void z_log(const char *s) { fprintf(stderr, "%s\n", s); }
static inline u64 z_ms(void) { return 0; } typedef struct { int x; } znet; static inline int z_netinfo(znet *n) { return 1; } static inline void z_time(u32 *t) { memset(t, 0, 24); } static inline u64 z_cycles(void) { return 0; }
static inline void *z_readfile(const char *p, long *n) { FILE *f = fopen(p, "rb"); if (!f) return 0; fseek(f, 0, SEEK_END); long s = ftell(f); rewind(f); u8 *b = malloc(s + 1); s = fread(b, 1, s, f); b[s] = 0; fclose(f); if (n) *n = s; return b; }

/* ---- lo que usa la impresion (ztrama.c) ---- */
enum { ZPF_SANS, ZPF_SANSB, ZPF_SERIF, ZPF_SERIFB, ZPF_MONO, ZPF_MONOB };
#define ZP_NONE 0xFF000000u
typedef struct zpdoc zpdoc;
typedef struct { double pw, ph; int paper, land, copies, from, to, color, dpi, calidad, ajuste; double mx, my; } zpset;
typedef struct { long mem_free; } zsys; static inline void z_sysinfo(zsys *s) { s->mem_free = getenv("POCA") ? 100000 : 4000000; }
static inline const u8 *z_glyph(int c) { static const u8 g[16] = {0}; return g; }
static inline int utf8_next(const char **s) { const u8 *p = (const u8 *)*s; if (!*p) return 0; int c = *p++, n = c >= 0xF0 ? 3 : c >= 0xE0 ? 2 : c >= 0xC0 ? 1 : 0; if (n) c &= 0x3F >> n; while (n--) c = c << 6 | (*p++ & 63); *s = (const char *)p; return c; }
