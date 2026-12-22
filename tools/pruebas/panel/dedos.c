/* Dedos de mentira sobre un panel tactil de mentira, para probar los gestos en QEMU, que no tiene un panel Synaptics: manda al nucleo
   los mismos paquetes que mandaria el de verdad (rust/entrada/panel.rs). Solo funciona dentro de una maquina virtual.
   Uso: dedos [espera MS] GESTO...    x220 o edge (el tipo de panel, lo primero), baja MM MS, sube MM MS, abre MM MS, cierra MM MS,
        ctrl-no hace falta (se manda con el teclado), mueve X Y MS (decimas de milimetro), toca N, pausa MS */
#include "z.h"
static int clase = 28, otro;   /* 4 manda el segundo dedo, 8 los cuenta, 16 el panel es un boton */
static void manda(const u8 *b) { u64 v = (u64)clase << 48; for (int i = 0; i < 6; i++) v |= (u64)b[i] << (i * 8); if (z_panel(2, v)) { z_log("[prueba] dedos: aqui no se puede"); z_exit(1); } }
/* n dedos en p (decimas de milimetro desde arriba a la izquierda) */
static void dedos(int p[][2], int n) {
    otro = n > 1 && !otro; int *q = p[otro], x = 1472 + q[0] * 6, y = 4448 - q[1] * 75 / 10, w = clase & 8 && n > 1 ? n > 2 : 5, z = n ? 60 : 0; if (!n) x = y = 0;
    if (otro) { x /= 2; y /= 2; u8 b[6] = {0x84, x, y, 0xC0 | 0x10, (y >> 8 & 15) << 4 | (x >> 8 & 15), 0x10 | 14}; manda(b); }
    else { u8 b[6] = {0x80 | (w >> 2 & 3) << 4 | (w >> 1 & 1) << 2, (y >> 8 & 15) << 4 | (x >> 8 & 15), z, 0xC0 | (y >> 12 & 1) << 5 | (x >> 12 & 1) << 4 | (w & 1) << 2, x, y}; manda(b); }
    z_sleep(12);
}
static void van(int a[][2], int b[][2], int n, int ms) { int k = MAX(1, ms / 12), p[3][2]; for (int i = 0; i <= k; i++) { for (int j = 0; j < n; j++) for (int c = 0; c < 2; c++) p[j][c] = a[j][c] + (b[j][c] - a[j][c]) * i / k; dedos(p, n); } dedos(p, 0); dedos(p, 0); }
int main(const char *a) {
    char t[400], *w[60]; int n = 0; strncpy0(t, a, 400); for (char *p = t; *p && n < 60;) { while (*p == ' ') *p++ = 0; if (*p) w[n++] = p; while (*p && *p != ' ') p++; }
    #define V(k) (i + (k) < n ? atoi(w[i + (k)]) : 0)
    for (int i = 0; i < n; i++) { char *o = w[i];
        if (!strcmp(o, "x220")) clase = 28; else if (!strcmp(o, "edge")) clase = 4; else if (!strcmp(o, "pausa") || !strcmp(o, "espera")) { z_sleep(V(1)); i++; }
        else if (!strcmp(o, "baja") || !strcmp(o, "sube")) { int d = V(1) * 10, y0 = *o == 'b' ? 20 : 20 + d, y1 = *o == 'b' ? 20 + d : 20, p[2][2] = {{300, y0}, {450, y0}}, q[2][2] = {{300, y1}, {450, y1}}; van(p, q, 2, V(2)); i += 2; }
        else if (!strcmp(o, "abre") || !strcmp(o, "cierra")) { int d = V(1) * 5, p[3][2] = {{300, 200}, {360, 200}, {330, 150}}, q[3][2] = {{300 - d, 200}, {360 + d, 200}, {330, 150 - MIN(d, 100)}}; if (*o == 'a') van(p, q, 3, V(2)); else van(q, p, 3, V(2)); i += 2; }
        else if (!strcmp(o, "mueve")) { int p[1][2] = {{330, 200}}, q[1][2] = {{330 + V(1), 200 + V(2)}}; van(p, q, 1, V(3)); i += 3; }
        else if (!strcmp(o, "toca")) { int p[3][2] = {{300, 200}, {450, 200}, {380, 150}}, k = V(1); for (int j = 0; j < 6; j++) dedos(p, k); dedos(p, 0); z_sleep(250); i++; } }
    z_log("[prueba] dedos: hecho"); return 0;
}
