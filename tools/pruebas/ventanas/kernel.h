/* Cabecera de mentira para compilar kernel/wm.c en el Mac y compararlo con el gestor de ventanas en Rust (igual.rs) */
#pragma once
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned int u32; typedef signed char i8; typedef int i32; typedef unsigned long u64; typedef long i64;
#define ALIGN(x, a) (((x) + (a) - 1) & ~((u64)(a) - 1))
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define HZ 1000
#define PAGE 4096UL
#define PTE_W 2
#define PTE_U 4
#define PTE_NOFREE 512
#define CANVAS_BASE 0x2000000000UL
#define CANVAS_STEP 0x4000000UL
#define P2V(p) ((void *)(p))
#define M_SHIFT 1
#define M_CTRL 2
#define M_ALT 4
#define M_ALTGR 8
#define M_GUI 16
#define M_NUM 32
#define M_CAPS 64
enum { E_NOMEM = -12, E_ACCES = -13, E_INVAL = -22, E_NOSYS = -38 };
enum { EV_NONE, EV_KEY, EV_KEYUP, EV_MOVE, EV_DOWN, EV_UP, EV_WHEEL, EV_CLOSE, EV_RESIZE, EV_FOCUS, EV_BLUR, EV_WINLIST, EV_ENTER, EV_LEAVE, EV_THEME, EV_JOY };
typedef struct { u32 type, win; i32 x, y; u32 key, ch, mods, btn; } zevent_t;
typedef struct { u32 acc, inact, border, ttxt, ttxt2, close, d1, d2, panel1, panel2, ui_acc, ui_acc2, ui_bg, ui_panel, ui_line, ui_text, ui_muted, ui_white; u32 title_sc, text_sc, panel_top, menu_grid, icon_sc, show_icons, motif, lang, gen; } ztheme_t;
typedef struct { i32 x, y, w, h; u32 flags; u64 title; } zwincfg_t;
typedef struct { u32 id; i32 x, y, w, h; u32 flags, state; u64 canvas; char title[64]; int pid; } zwininfo_t;
typedef struct { int kind, a, b, c, d; } inev_t;
typedef struct { int pid; char name[32]; u64 cr3; } proc_t;
typedef struct { proc_t *proc; } task_t;
typedef int mutex_t;
extern task_t *cur, *wm_task; extern u64 ticks; extern struct { u64 fb_addr; u32 fb_w, fb_h, fb_pitch, fb_bpp, fb_rgb; } bi;
void ev_push(task_t *, const zevent_t *); u32 key_translate(u8, int); int proc_kill(int);
static inline u64 irq_save(void) { return 0; } static inline void irq_restore(u64 f) { (void)f; }
static inline void mutex_lock(mutex_t *m) { (void)m; } static inline void mutex_unlock(mutex_t *m) { (void)m; }
static inline int input_pop(inev_t *e) { (void)e; return 0; } static inline void task_block(u64 n) { (void)n; } static inline void task_wake(task_t *t) { (void)t; }
static inline void kbd_set_leds(u8 l) { (void)l; } static inline void kprintf(const char *f, ...) { (void)f; }
static inline void *kmalloc(size_t n) { return calloc(1, n); } static inline void *ioremap_wc(u64 p, u64 n) { (void)p; return calloc(1, n); }
static inline u64 pmm_alloc_contig(u64 n, u64 m) { (void)m; return (u64)calloc(n, PAGE); } static inline void pmm_free_contig(u64 p, u64 n) { (void)n; free((void *)p); }
static inline int vm_map(u64 s, u64 v, u64 p, u64 f) { (void)s; (void)v; (void)p; (void)f; return 0; } static inline void vm_unmap(u64 s, u64 v) { (void)s; (void)v; }
static inline task_t *kthread(const char *n, void (*f)(void *), void *a) { (void)n; (void)f; (void)a; return 0; }
static inline char *strncpy0(char *d, const char *s, size_t n) { size_t i = 0; for (; i + 1 < n && s[i]; i++) d[i] = s[i]; d[i] = 0; return d; }
static inline int utf8_decode(const char **s) { const u8 *p = (const u8 *)*s; int c = *p++; if (c >= 0xC0 && c < 0xE0) { c = (c & 31) << 6 | (*p++ & 63); } else if (c >= 0xE0) { c = (c & 15) << 12 | (p[0] & 63) << 6 | (p[1] & 63); p += 2; } *s = (const char *)p; return c; }
