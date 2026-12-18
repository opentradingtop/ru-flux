/* Cabecera de mentira para compilar kernel/input.c en el Mac y compararlo con rust/entrada (igual.rs) */
#pragma once
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned int u32; typedef signed char i8; typedef int i32; typedef unsigned long u64; typedef long i64;
#define M_SHIFT 1
#define M_CTRL 2
#define M_ALTGR 8
#define M_CAPS 64
#define HZ 1000
typedef struct { int kind, a, b, c, d; } inev_t; typedef struct { int x; } task_t; static u64 ticks; static u32 scr_w = 1366, scr_h = 768;
static inline u64 irq_save(void) { return 0; } static inline void irq_restore(u64 f) { (void)f; } static inline void task_wake(task_t *t) { (void)t; }
static inline void udelay(u64 n) { (void)n; } static inline void kprintf(const char *f, ...) { (void)f; }
/* puertos: los bytes que van llegando, cada uno con su estado */
static u8 pst[64], pda[64]; static int pn, pi;
static inline u8 inb(int p) { return p == 0x64 ? (pi < pn ? pst[pi] : 0) : pda[pi++]; } static inline void outb(int p, u8 v) { (void)p; (void)v; }
void input_key(u8, int); void input_mouse(int, int, int, int); void input_abs(int, int, int, int, int, int); void kbd_set_leds(u8); void ps2_poll(void); int input_pop(inev_t *);
