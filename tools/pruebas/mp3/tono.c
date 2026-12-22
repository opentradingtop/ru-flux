/* Un MP3 con un tono, hecho con el codificador del sistema (para las pruebas en QEMU).  tono SALIDA hercios segundos frecuencia [kbps] [canales] */
#include <stdio.h>
#include "z.h"
zmp3 *mp3e_new(int, int, int); long mp3e_put(zmp3 *, const short *, long, u8 *); long mp3e_end(zmp3 *, u8 *);
int main(int c, char **v) {
    if (c < 5) return 1; int hz = atoi(v[2]), kb = c > 5 ? atoi(v[5]) : 128, ch = c > 6 ? atoi(v[6]) : 2; double s = atof(v[3]), f = atof(v[4]); long n = hz * s, w = 0;
    zmp3 *e = mp3e_new(hz, ch, kb); short *x = malloc(1152 * 2 * ch); u8 *o = malloc(n / 1152 * 1500 + 9000); if (!e) return 1;
    for (long i = 0; i < n; i += 1152) { int k = n - i < 1152 ? n - i : 1152; for (int j = 0; j < k * ch; j++) x[j] = 9000 * sin(2 * M_PI * f * (i + j / ch) / hz); w += mp3e_put(e, x, k, o + w); }
    w += mp3e_end(e, o + w); FILE *g = fopen(v[1], "wb"); fwrite(o, 1, w, g); return fclose(g); }
