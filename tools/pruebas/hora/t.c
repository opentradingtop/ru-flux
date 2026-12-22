#include "zhora.c"
#include "mueve.c"
static struct { char k[24], v[64]; } C[32]; static int nc;
void z_cfg_gets(const char *k, char *o, int cap) { o[0] = 0; for (int i = 0; i < nc; i++) if (!strcmp(C[i].k, k)) strncpy0(o, C[i].v, cap); }
void z_cfg_sets(const char *k, const char *v) { int i = 0; while (i < nc && strcmp(C[i].k, k)) i++; if (i == nc) nc++; strncpy0(C[i].k, k, 24); strncpy0(C[i].v, v, 64); }
/* cuatro servidores: lo que se desvia cada uno en segundos, o 9999 si no contesta; que: 1 no devuelve la marca, 2 dice que no esta en hora */
static int desvio[4], que[4], ult = -1, enviado; static long utc0; static u8 sello[8];   /* utc0: la hora de verdad en reloj_ms = 0 */
static long utc(void) { return utc0 + reloj_ms / 1000; }
int z_parse_ip(const char *s, u32 *ip) { return -1; }
int z_dns(const char *h, u32 *ip) { for (int i = 0; SRV[i]; i++) if (!strcmp(h, SRV[i])) { *ip = i + 1; return 0; } return -2; }
long z_sendto(int s, u32 ip, int port, const void *b, long n) { ult = ip - 1; enviado = 1; memcpy(sello, (u8 *)b + 40, 8); return n; }
long z_recvfrom(int s, void *b, long n, int to, u32 *from) { u8 *r = b; if (!enviado || desvio[ult] == 9999) { reloj_ms += to; return -110; } enviado = 0; reloj_ms += 40; from[0] = ult + 1; from[1] = 123;
    memset(r, 0, 48); r[0] = 0x24 | (que[ult] == 2 ? 0xC0 : 0); r[1] = 1; memcpy(r + 24, sello, 8); if (que[ult] == 1) r[24] ^= 1; u32 x = (u32)(utc() + desvio[ult] + 2208988800LL); for (int i = 0; i < 4; i++) r[40 + i] = x >> (24 - 8 * i); return 48; }
static int mal, van; static void ve(const char *q, long a, long b) { van++; if (a != b) { mal++; printf("MAL %s: %ld, y es %ld\n", q, a, b); } }
static long S(int y, int m, int d, int h, int mi) { u32 t[6] = {0, mi, h, d, m, y}; return z_fecha_seg(t); }
static long visto(void) { u32 t[6]; z_time(t); return z_fecha_seg(t); }
static void nuevo(long reloj, const char *zona) { nc = 0; desfase = 0; rtc = reloj; puestas = 0; memset(desvio, 0, sizeof desvio); memset(que, 0, sizeof que); if (zona) z_cfg_sets("zona", zona); z_reloj(); }
static int red(long *iba) { char s[64]; long x; int e = z_hora_red(s, 64, iba ? iba : &x); return e; }
int main(int c, char **a) {
    if (c > 1) { for (int i = 0; i < z_zona_n(); i++) { printf("%s", z_zona_dato(i, 0)); for (long t = 29453760; t < 35765280; t += 60) printf(" %d", z_zona_min_de(i, t, 1)); puts(""); } return 0; }
    for (long s = -86400L * 200; s < 86400L * 60000; s += 86399L * 3) { u32 t[6]; z_seg_fecha(s, t); if (z_fecha_seg(t) != s) { ve("fecha", z_fecha_seg(t), s); break; } }
    for (int i = 0; i < 200000; i++) { u32 o[6], b[6]; long s = 946684800 + (i * 7919L * 60) % (25000000L * 60); int mi = i % 3199 - 1599; z_seg_fecha(s, b); memcpy(o, b, sizeof o); mueve(o, mi); if (z_fecha_seg(o) != s + mi * 60L) { ve("el del nucleo", z_fecha_seg(o), s + mi * 60L); break; } }
    /* reloj en hora local (Windows): en invierno no se toca; en verano se le suma la hora sin tocarlo */
    nuevo(S(2026, 12, 22, 18, 0), "Europe/Madrid"); ve("invierno, reloj local", visto(), S(2026, 12, 22, 18, 0)); ve("utc", z_utc_seg(), S(2026, 12, 22, 17, 0));
    rtc = S(2027, 7, 1, 12, 0); z_reloj(); ve("verano, reloj local", visto(), S(2027, 7, 1, 13, 0)); ve("sin escribir en el reloj", puestas, 0); rtc = S(2027, 12, 1, 12, 0); z_reloj(); ve("otra vez invierno", visto(), S(2027, 12, 1, 12, 0));
    /* el minuto del cambio: a las 2:00 son las 3:00, y en octubre a las 3:00 vuelven a ser las 2:00 */
    rtc = S(2027, 3, 28, 1, 59); z_reloj(); ve("un minuto antes", visto(), S(2027, 3, 28, 1, 59)); rtc += 60; z_reloj(); ve("al cambiar", visto(), S(2027, 3, 28, 3, 0));
    rtc = S(2027, 10, 31, 1, 59); z_reloj(); ve("octubre, antes", visto(), S(2027, 10, 31, 2, 59)); rtc += 60; z_reloj(); ve("octubre, despues", visto(), S(2027, 10, 31, 2, 0));
    /* sin hora de verano */
    z_cfg_sets("verano", "0"); rtc = S(2027, 7, 1, 12, 0); z_reloj(); ve("sin hora de verano", visto(), S(2027, 7, 1, 12, 0));
    /* reloj universal, apuntado como en la 0.8.7 */
    nuevo(S(2026, 12, 22, 17, 0), "Europe/Madrid"); nc = 1; z_cfg_sets("utc_000000000007", "1"); z_reloj(); ve("reloj universal", visto(), S(2026, 12, 22, 18, 0)); rtc = S(2027, 7, 1, 12, 0); z_reloj(); ve("reloj universal en verano", visto(), S(2027, 7, 1, 14, 0)); ve("dice universal", z_reloj_utc(-1), 1);
    /* cambiar de zona sin saber si iba bien: no cambia lo que se ve. Sabiendolo, si */
    nuevo(S(2026, 12, 22, 18, 0), 0); z_zona_pon(z_zona_num("Atlantic/Canary")); ve("otra zona, sin confirmar", visto(), S(2026, 12, 22, 18, 0)); ve("utc en Canarias", z_utc_seg(), S(2026, 12, 22, 18, 0));
    utc0 = S(2026, 12, 22, 18, 0) - reloj_ms / 1000; ve("pedir la hora", red(0), 0); z_zona_pon(z_zona_num("Europe/Madrid")); ve("otra zona, confirmada", visto() / 60, S(2026, 12, 22, 19, 0) / 60);
    /* Internet averigua que lleva el reloj y lo pone en hora sin cambiarselo */
    long iba; nuevo(S(2027, 7, 1, 10, 3), "Europe/Madrid"); utc0 = S(2027, 7, 1, 10, 0) - reloj_ms / 1000; ve("red, reloj universal", red(&iba), 0); ve("base", z_reloj_base(0), 0); ve("se ve", visto() / 60, S(2027, 7, 1, 12, 0) / 60); ve("reloj universal corregido", labs(rtc - utc()) <= 1, 1); ve("iba mal", (iba - 30) / 60, -117);
    nuevo(S(2027, 7, 1, 11, 58), "Europe/Madrid"); utc0 = S(2027, 7, 1, 10, 0) - reloj_ms / 1000; red(&iba); ve("red, reloj con la hora de verano (Windows)", z_reloj_base(0), 120); ve("se ve", visto() / 60, S(2027, 7, 1, 12, 0) / 60);
    nuevo(S(2000, 1, 1, 0, 0), "Europe/Madrid"); utc0 = S(2026, 12, 22, 17, 0) - reloj_ms / 1000; ve("red, sin pila", red(&iba), 0); ve("se ve", visto() / 60, S(2026, 12, 22, 18, 0) / 60); ve("reloj local", z_reloj_base(0), 60);
    puestas = 0; red(&iba); ve("ya en hora, no se escribe", puestas, 0); ve("iba bien", labs(iba) <= 1, 1);
    /* servidores que no contestan, mienten o no estan en hora */
    nuevo(S(2026, 12, 22, 18, 0), "Europe/Madrid"); utc0 = S(2026, 12, 22, 17, 0) - reloj_ms / 1000; desvio[0] = 9999; desvio[1] = 86400 * 30; red(&iba); ve("uno miente", visto() / 60, S(2026, 12, 22, 18, 0) / 60);
    desvio[0] = 0; desvio[1] = 9999; desvio[2] = 400; desvio[3] = -400; ve("ninguno coincide", red(&iba), -74); for (int i = 0; i < 4; i++) desvio[i] = 9999; ve("nadie", red(&iba), -110); for (int i = 0; i < 4; i++) { desvio[i] = 0; que[i] = 1 + i % 2; } ve("falsas o sin hora", red(&iba), -110);
    que[2] = 0; ve("una sola", red(&iba), 0);
    /* a mano */
    nuevo(S(2026, 12, 22, 9, 0), "Europe/Madrid"); u32 m[6]; z_seg_fecha(S(2027, 7, 1, 12, 34), m); z_hora_a_mano(m); ve("a mano, en otra estacion", visto(), S(2027, 7, 1, 12, 34)); ve("utc a mano", z_utc_seg(), S(2027, 7, 1, 10, 34));
    /* la WiFi */
    int seg; wifi[0] = 1; wifi[113] = 'F'; wifi[114] = 'R'; wifi[115] = 1; wifi[116] = 1; nuevo(S(2026, 12, 22, 18, 0), "Europe/London"); ve("un solo equipo no basta", z_zona_auto(), -1); ve("pero lo dice", z_zona_wifi(&seg), z_zona_num("Europe/Paris")); wifi[115] = 3; wifi[116] = 4; ve("tres de cuatro", z_zona_auto(), z_zona_num("Europe/Paris")); ve("ya esta", z_zona_auto(), -1);
    wifi[113] = 'E'; wifi[114] = 'S'; z_cfg_sets("zona", "Atlantic/Canary"); ve("Canarias es Espana", z_zona_auto(), -1); wifi[113] = 'M'; wifi[114] = 'E'; ve("Montenegro va con Belgrado", z_zona_auto(), z_zona_num("Europe/Belgrade")); wifi[113] = 'F'; z_cfg_sets("zonaauto", "0"); ve("sin la automatica", z_zona_auto(), -1);
    int x, y; ve("el proximo cambio", z_zona_cambio(z_zona_num("Europe/Madrid"), S(2026, 12, 22, 0, 0) / 60, &x, &y), S(2027, 3, 28, 1, 0) / 60); ve("de", x, 60); ve("a", y, 120); ve("en Bogota, ninguno", z_zona_cambio(z_zona_num("America/Bogota"), S(2026, 12, 22, 0, 0) / 60, &x, &y), 0);
    printf(mal ? "FALLO: hora: %d de %d\n" : "hora: ajustes, reloj e Internet, %2$d comprobaciones: BIEN\n", mal, van); return mal != 0;
}
