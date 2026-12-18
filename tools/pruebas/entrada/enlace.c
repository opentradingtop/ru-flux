#include "input.c"
u32 c_letra(int u, int m, int es) { key_layout = es; return key_translate(u, m); }
void c_rueda(int si) { has_wheel = si; ps2_ok = 1; mi = e0 = 0; }
int c_byte(int raton, int d, int *o) { pst[0] = raton ? 0x21 : 1; pda[0] = d; pn = 1; pi = 0; ps2_poll(); inev_t e; if (!input_pop(&e)) return 0; o[0] = e.kind; o[1] = e.a; o[2] = e.b; o[3] = e.c; o[4] = e.d; return 1; }
