/* Prueba de la camara: la enciende y comprueba cada imagen. Con la camara de mentira (dev-camara.c) y YUY2 se sabe como tiene que ser
   cada punto; con JPEG se apunta la suma de cada imagen y la compara quien lanza la prueba.
   Uso: camara [@]SEGUNDOS FORMATO ANCHO ALTO RITMO [real]     real: no se compara con las barras. Lo usa tools/camara_test.py */
#include "z.h"
static const u8 C[8][3] = { {235,128,128}, {210,16,146}, {170,166,16}, {145,54,34}, {106,202,222}, {81,90,240}, {41,240,110}, {16,128,128} };
static int barras(const u8 *b, int w, int h, u32 num) {
    int x0 = num * 8 % (w - 64), mal = 0;
    for (int y = 0; y < h; y++) for (int x = y ? 0 : 2; x < w; x += 2) {
        const u8 *c = C[x * 8 / w], *p = b + (y * w + x) * 2; int k = x >= x0 && x < x0 + 64 && y >= h / 2 - 32 && y < h / 2 + 32;
        mal += p[0] != (k ? 235 : c[0]) || p[2] != p[0] || p[1] != (k ? 128 : c[1]) || p[3] != (k ? 128 : c[2]);
    }
    return mal;
}
int main(const char *arg) {
    if (arg[0] == '@') return z_spawn("/sys/camara", arg + 1) < 0;   /* "@1 0 640...": lanza la copia de la memoria, que se llama como el programa Camara */
    char t[200]; zcamara f[4]; int v[5] = {3, 0, 640, 480, 333333}, real = strstr(arg, "real") != 0; const char *q = arg;
    for (int i = 0; i < 5; i++) { while (*q == ' ') q++; if (*q < '0' || *q > '9') break; v[i] = 0; while (*q >= '0' && *q <= '9') v[i] = v[i] * 10 + *q++ - '0'; }
    long n = z_camara(0, 0, f, 4); snprintf(t, sizeof t, "[prueba] camaras: %ld", n); z_log(t); if (n < 1) return 1;
    for (u32 i = 0; i < f[0].n; i++) { snprintf(t, sizeof t, "[prueba] %s (%s) %04x:%04x ofrece %dx%d formato %u cada %u", f[0].nombre, f[0].producto, f[0].fabricante, f[0].modelo, f[0].medidas[i].ancho, f[0].medidas[i].alto, f[0].medidas[i].formato, f[0].medidas[i].ritmo); z_log(t); }
    zcamara_pide p = {0}; strncpy0(p.nombre, f[0].nombre, 16); p.m = (zmedida){v[2], v[3], v[1], v[4]};
    long h = z_camara(1, 0, &p, 0); snprintf(t, sizeof t, "[prueba] encender: %ld, %dx%d formato %u cada %u", h, p.m.ancho, p.m.alto, p.m.formato, p.m.ritmo); z_log(t); if (h < 1) return 1;
    zcamara_pide otra = p; long h2 = z_camara(1, 0, &otra, 0);
    u8 *b = malloc(p.m.ancho * p.m.alto * 2); u32 primera = 0, ultima = 0, num; int van = 0, mal = 0, fallo = 0; u64 t0 = z_ms(), t1 = 0;
    while (z_ms() - t0 < (u64)v[0] * 1000) {
        long k = z_camara(2, h, b, p.m.ancho * p.m.alto * 2); if (k == 0) { z_sleep(3); continue; } if (k < 0) { fallo = k; break; }
        if (!van) t1 = z_ms();
        if (p.m.formato) { u32 s = 2166136261u; for (long i = 0; i < k; i++) s = (s ^ b[i]) * 16777619u; num = van; if (van < 400) { snprintf(t, sizeof t, "[prueba] jpeg %ld %08x", k, s); z_log(t); } }
        else if (real) num = van; else { num = b[0] | b[1] << 8 | b[2] << 16 | (u32)b[3] << 24; int m = k == p.m.ancho * p.m.alto * 2 ? barras(b, p.m.ancho, p.m.alto, num) : -1; if (m) { mal++; snprintf(t, sizeof t, "[prueba] la imagen %u tiene %d puntos mal", num, m); z_log(t); } if (van && num <= ultima) { mal++; z_log("[prueba] imagen repetida o atrasada"); } }
        if (!van++) primera = num; ultima = num;
    }
    u64 ms = t1 ? z_ms() - t1 : 1; long enc = z_camara(4, 0, 0, 0), c = z_camara(3, h, 0, 0);
    snprintf(t, sizeof t, "[prueba] FIN camara: %d imagenes de %u, %d mal, %d.%d por segundo, fallo %d, otra vez %ld, encendidas %ld y %ld, apagar %ld", van, van ? ultima - primera + 1 : 0, mal, (int)(van * 1000 / ms), (int)(van * 10000 / ms % 10), fallo, h2, enc, z_camara(4, 0, 0, 0), c); z_log(t);
    free(b); return mal != 0;
}
