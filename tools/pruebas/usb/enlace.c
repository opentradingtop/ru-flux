/* kernel/hid.c con una cabecera de mentira: los sucesos se apuntan para compararlos con los de rust/usb (igual.rs) */
#include <stdint.h>
#include <string.h>
typedef uint8_t u8; typedef uint16_t u16; typedef uint32_t u32; typedef uint64_t u64; typedef int8_t i8; typedef int16_t i16;
#define MIN(a, b) ((a) < (b) ? (a) : (b))
static int *sal, nsal;
static void pon(int a, int b, int c, int d, int e, int f, int g) { int v[7] = {a, b, c, d, e, f, g}; if (nsal < 600) memcpy(sal + 7 * nsal++, v, sizeof v); }
static void input_key(u8 u, int d) { pon(1, u, d, 0, 0, 0, 0); }
static void input_mouse(int x, int y, int b, int w) { pon(2, x, y, b, w, 0, 0); }
static void input_abs(int x, int y, int mx, int my, int b, int w) { pon(3, x, y, mx, my, b, w); }
static void input_joy(u32 b, int x, int y, u32 id) { pon(4, b, x, y, 0, 0, 0); }
#define SIN_KERNEL_H
#include "hid.c"
static hidif_t H; static u8 rep[4096];
void c_nuevo(int kbd, const u8 *d, int n) { memset(&H, 0, sizeof H); H.rep = rep; H.is_kbd = kbd; if (!kbd) hid_parse(&H, d, n); }
int c_clase(void) { return H.is_kbd || H.kb ? 0 : H.joy ? 1 : H.xs ? 2 : 3; }
int c_informe(const u8 *r, int n, int *o) { memset(rep, 0, 600); memcpy(rep, r, n); sal = o; nsal = 0; hid_report(&H, n); return nsal; }
