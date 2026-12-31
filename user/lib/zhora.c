/* Fecha y hora: zonas horarias, hora de verano, lo que lleva puesto el reloj de cada equipo y la hora de Internet (SNTP).
   La hora que se ve = reloj del equipo - lo que ese reloj va por delante de la universal (su base) + lo que suma la zona ahora. El nucleo guarda la
   resta (z_rtc_desfase) y aqui se calcula. El reloj del equipo no se toca al cambiar la hora de verano: asi no se pisan dos sistemas en el
   mismo equipo, ni la memoria USB con el disco. */
#include "z.h"
#include "zonas_tab.h"
#define NZ (int)(sizeof ZT / sizeof *ZT)
static long dia(int y, int m, int d) { y -= m <= 2; int e = (y >= 0 ? y : y - 399) / 400, ye = y - e * 400, dy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + d - 1; return e * 146097L + ye * 365 + ye / 4 - ye / 100 + dy - 719468; }
long z_fecha_seg(const u32 *t) { return dia(t[5], t[4], t[3]) * 86400 + t[2] * 3600 + t[1] * 60 + t[0]; }
void z_seg_fecha(long s, u32 *t) {
    long d = s / 86400, r = s % 86400; if (r < 0) { r += 86400; d--; } t[0] = r % 60; t[1] = r / 60 % 60; t[2] = r / 3600;
    long z = d + 719468, e = (z >= 0 ? z : z - 146096) / 146097; int de = z - e * 146097, ye = (de - de / 1460 + de / 36524 - de / 146096) / 365, dy = de - (365 * ye + ye / 4 - ye / 100), mp = (5 * dy + 2) / 153;
    t[3] = dy - (153 * mp + 2) / 5 + 1; t[4] = mp < 10 ? mp + 3 : mp - 9; t[5] = ye + e * 400 + (t[4] <= 2); }

/* ---------- reglas de las zonas ("CET-1CEST,M3.5.0,M10.5.0/3"; ver tools/mkzonas.py) ---------- */
static const char *nombre(const char *p) { if (*p == '<') { while (*p && *p != '>') p++; return *p ? p + 1 : p; } while (isalpha(*p)) p++; return p; }
static const char *horas(const char *p, int *o) { int s = 1, h = 0, m = 0; if (*p == '-') { s = -1; p++; } else if (*p == '+') p++; while (isdigit(*p)) h = h * 10 + *p++ - '0'; if (*p == ':') { p++; while (isdigit(*p)) m = m * 10 + *p++ - '0'; } *o = s * (h * 60 + m); return p; }
/* "M3.5.0/1": minutos desde 1970, en la hora de alli, del ultimo (5) o enesimo dia de la semana de ese mes */
static const char *cambio(const char *p, int y, long *o) {
    int v[3] = {0}, h = 120; for (int i = 0; i < 3 && *p; i++) { p++; while (isdigit(*p)) v[i] = v[i] * 10 + *p++ - '0'; } if (*p == '/') p = horas(p + 1, &h);
    long a = dia(y, v[0], 1), b = v[0] == 12 ? dia(y + 1, 1, 1) : dia(y, v[0] + 1, 1), d = a + (v[2] - (a + 4) % 7 + 7) % 7 + 7 * (v[1] - 1); while (d >= b) d -= 7; *o = d * 1440 + h; return p; }
static int regla(const char *r, long t, int verano) {
    int b, v; const char *p = horas(nombre(r), &b); b = -b; if (!*p || !verano) return b; p = nombre(p); if (*p == ',') v = b + 60; else { p = horas(p, &v); v = -v; }
    u32 f[6]; z_seg_fecha((t + b) * 60, f); long a, c; p = cambio(p + 1, f[5], &a); cambio(p + 1, f[5], &c); a -= b; c -= v; return (a < c ? t >= a && t < c : t >= a || t < c) ? v : b; }
int z_zona_n(void) { return NZ; }
int z_zona_num(const char *id) { for (int i = 0; i < NZ; i++) if (!strcmp(id, ZT[i].id)) return i; return -1; }
const char *z_zona_dato(int i, int que) { return que == 0 ? ZT[i].id : que == 1 ? ZT[i].ciudad : que == 2 ? ZT[i].pais : ZT[i].cc; }
/* "Madrid, España"; en ingles y en aleman la ciudad sale del nombre internacional, y en aleman algunas se llaman de otra forma */
static const char *const CDE[][2] = {{"Vienna", "Wien"}, {"Zurich", "Zürich"}, {"Rome", "Rom"}, {"Lisbon", "Lissabon"}, {"Azores", "Azoren"}, {"Canary", "Kanaren"}, {"Brussels", "Brüssel"}, {"Luxembourg", "Luxemburg"}, {"Copenhagen", "Kopenhagen"},
    {"Warsaw", "Warschau"}, {"Prague", "Prag"}, {"Belgrade", "Belgrad"}, {"Athens", "Athen"}, {"Nicosia", "Nikosia"}, {"Bucharest", "Bukarest"}, {"Kyiv", "Kiew"}, {"Moscow", "Moskau"}, {"Reykjavik", "Reykjavík"}, {"Mexico City", "Mexiko-Stadt"},
    {"Havana", "Havanna"}, {"Sao Paulo", "São Paulo"}, {"Algiers", "Algier"}, {"Cairo", "Kairo"}, {"Riyadh", "Riad"}, {"Tehran", "Teheran"}, {"Kolkata", "Kalkutta"}, {"Singapore", "Singapur"}, {"Hong Kong", "Hongkong"}, {"Tokyo", "Tokio"}, {"Taipei", "Taipeh"}};
void z_zona_nombre(int i, char *o, int cap) {
    if (!strcmp(ZT[i].id, "UTC")) { snprintf(o, cap, "%s", _("Hora universal")); return; } char c[40]; if (TH.lang) { const char *q = strrchr(ZT[i].id, '/'); strncpy0(c, q ? q + 1 : ZT[i].id, 40); for (char *k = c; *k; k++) if (*k == '_') *k = ' '; if (TH.lang == L_DE) for (int k = 0; k < (int)(sizeof CDE / sizeof *CDE); k++) if (!strcmp(c, CDE[k][0])) strcpy(c, CDE[k][1]); } else strncpy0(c, ZT[i].ciudad, 40);
    const char *p = _(ZT[i].pais); if (strcmp(c, p)) snprintf(o, cap, "%s, %s", c, p); else snprintf(o, cap, "%s", c); }
int z_zona_min_de(int i, long t, int verano) { if (i < 0 || i >= NZ) return 0; if (verano) for (int k = 0; ZX[k].z >= 0; k++) if (ZX[k].z == i && t >= ZX[k].a && t < ZX[k].b) return ZX[k].min; return regla(ZT[i].regla, t, verano); }
int z_verano(void) { return z_cfg_get("verano", 1); }
/* minutos que hay que sumar a la hora universal (t, en minutos desde 1970) en una zona */
int z_zona_min(const char *zona, long t) { return z_zona_min_de(z_zona_num(zona), t, z_verano()); }
/* el proximo cambio de hora en algo mas de un ano: el minuto en que pasa, y en antes y desp lo que suma la zona; 0 si no hay */
long z_zona_cambio(int i, long t, int *antes, int *desp) {
    int a = z_zona_min_de(i, t, 1); for (long d = t; d < t + 400 * 1440L; d += 1440) if (z_zona_min_de(i, d + 1440, 1) != a) { long lo = d, hi = d + 1440; while (hi - lo > 1) { long m = (lo + hi) / 2; if (z_zona_min_de(i, m, 1) == a) lo = m; else hi = m; } *antes = a; *desp = z_zona_min_de(i, hi, 1); return hi; } return 0; }
/* la zona que se usa; vacia si no se sabe (en ingles, hasta que se elija; en aleman, la de Berlin) */
void z_zona(char *o, int cap) { z_cfg_gets("zona", o, cap); if (z_zona_num(o) < 0) strncpy0(o, TH.lang == L_EN ? "" : TH.lang == L_DE ? "Europe/Berlin" : ZT[0].id, cap); }

/* ---------- el reloj de cada equipo ---------- */
/* "rtc_<equipo>": los minutos que su reloj va por delante de la hora universal (0 si la lleva, como Linux). Con una "s" detras es una suposicion (que
   la primera vez iba bien): se confirma con la hora de Internet, al ponerla a mano o al decir que reloj lleva */
static void equipo(const char *pre, char *k) { zsys s; z_sysinfo(&s); int n = snprintf(k, 24, "%s", pre); for (int i = 0; i < 6; i++) n += snprintf(k + n, 24 - n, "%02x", s.hwmac[i]); }
static long rtc_seg(void) { u32 t[6]; z_time(t); return z_fecha_seg(t) - z_rtc_desfase(0, 0) * 60L; }   /* lo que marca el reloj del equipo, tal cual */
static int local_de(int i, long seg, int ver) { int m = 0; for (int k = 0; k < 3; k++) m = z_zona_min_de(i, seg / 60 - m, ver); return m; }   /* lo que suma la zona cuando alli son seg */
static void base_pon(int b, int supuesta) { char k[24], v[16]; equipo("rtc_", k); snprintf(v, 16, supuesta ? "%ds" : "%d", b); char a[16]; z_cfg_gets(k, a, 16); if (strcmp(a, v)) z_cfg_sets(k, v); }
int z_reloj_base(int *supuesta) {
    char k[24], v[16], z[48]; if (supuesta) *supuesta = 0; equipo("rtc_", k); z_cfg_gets(k, v, 16); if (v[0]) { if (supuesta) *supuesta = strchr(v, 's') != 0; return atoi(v); }
    equipo("utc_", k); if (z_cfg_get(k, 0) == 1) return 0;   /* como se apuntaba hasta la 0.8.7 */
    { char m[48] = ""; z_bat_ctl(0, 0, 0); z_bat_ctl(3, (long)m, 0); if (!strncmp(m, "MacBook", 7) || !strncmp(m, "iMac", 4) || !strncmp(m, "Macmini", 7)) { if (supuesta) *supuesta = 1; return 0; } }   /* macOS la pone en hora universal */
    if (supuesta) *supuesta = 1; z_zona(z, 48); return local_de(z_zona_num(z), rtc_seg(), z_verano()); }
/* pone en el nucleo lo que hay que sumar al reloj del equipo. Se llama al arrancar, al cambiar los ajustes y cada poco, por la hora de verano */
void z_reloj(void) {
    int hay = z_rtc_desfase(0, 0), sup, b = z_reloj_base(&sup); char z[48]; z_zona(z, 48); int i = z_zona_num(z); if (sup && i >= 0) base_pon(b, 1);
    int min = i < 0 ? 0 : z_zona_min_de(i, rtc_seg() / 60 - b, z_verano()) - b; if (min != hay) z_rtc_desfase(1, min); }
long z_utc_seg(void) { return rtc_seg() - z_reloj_base(0) * 60L; }
/* 1 si el reloj de este equipo lleva la hora universal; con pon, se dice cual lleva */
int z_reloj_utc(int pon) { if (pon >= 0) { char z[48]; z_zona(z, 48); base_pon(pon ? 0 : local_de(z_zona_num(z), rtc_seg(), z_verano()), 0); } return z_reloj_base(0) == 0 && (pon < 0 || pon); }
/* cambia de zona. Si no era seguro que la hora fuese buena, lo que se ve no cambia: se entiende que ya era la de aqui */
void z_zona_pon(int i) { int sup; z_reloj_base(&sup); u32 t[6]; z_time(t); long ve = z_fecha_seg(t); z_cfg_sets("zona", ZT[i].id); if (sup) base_pon((int)((rtc_seg() - ve) / 60) + local_de(i, ve, z_verano()), 1); z_reloj(); }
/* la hora la ha puesto una persona, y es la de su zona */
void z_hora_a_mano(const u32 *t) { char z[48]; z_zona(z, 48); int b = z_reloj_base(0); z_rtc_set(t); if (z_zona_num(z) >= 0) base_pon(b, 0); z_reloj(); u32 v[6]; z_time(v); if (v[2] != t[2] || v[1] != t[1]) z_rtc_set(t); }
/* seg: la hora universal, comprobada. Averigua si el reloj del equipo lleva esa, la de la zona o ninguna, lo pone en hora sin cambiarle la costumbre y
   devuelve los segundos que iba mal (lo que se veia menos lo que es) */
long z_hora_pon(long seg) {
    u32 t[6]; z_time(t); char z[48]; z_zona(z, 48); int i = z_zona_num(z), ver = z_verano(), b = z_reloj_base(0), mejor = 99999; long veia = z_fecha_seg(t), rtc = rtc_seg(), d = rtc - seg;
    int c[4] = {b, 0, i < 0 ? 0 : z_zona_min_de(i, seg / 60, 0), i < 0 ? 0 : z_zona_min_de(i, seg / 60, 1)}, nb = b; for (int k = 0; k < 4; k++) { long x = d - c[k] * 60L; if (x < 0) x = -x; if (x < 1200 && x < mejor) { mejor = x; nb = c[k]; } }
    if (mejor >= 2) { u32 n[6]; z_seg_fecha(seg + (nb + z_rtc_desfase(0, 0)) * 60L, n); z_rtc_set(n); }
    base_pon(nb, 0); z_reloj(); return veia - seg - (i < 0 ? nb : z_zona_min_de(i, seg / 60, ver)) * 60L; }

/* ---------- la hora de Internet: SNTP (RFC 4330) ---------- */
/* Se pregunta a varios sitios hasta que dos digan lo mismo: uno solo podria estar mal, o no ser quien dice. El ajuste "horaserv" pone uno propio */
static const char *const SRV[] = {"hora.roa.es", "time.cloudflare.com", "ptbtime1.ptb.de", "time.nist.gov", 0};
static long pregunta(const char *serv, u64 *cuando, int *mal) {   /* milisegundos desde 1970 en el instante *cuando; 0 si no contesta */
    char h[64]; strncpy0(h, serv, 64); int port = 123; char *q = strchr(h, ':'); if (q) { *q = 0; port = atoi(q + 1); } u32 ip; int e = z_parse_ip(h, &ip) ? 0 : z_dns(h, &ip);   /* z_parse_ip: 1 si es una IP */ if (e) { *mal = e; return 0; } int s = z_socket(2); if (s < 0) { *mal = s; return 0; }
    u8 p[48] = {0x23}, r[128]; u32 a = rnd() ^ (u32)z_cycles(), b = rnd() ^ (u32)(z_cycles() >> 7); memcpy(p + 40, &a, 4); memcpy(p + 44, &b, 4); long v = 0;   /* 0x23: version 4, cliente. En vez de la hora de aqui va un numero al azar, que tiene que volver */
    for (int k = 0; k < 2 && !v; k++) { u64 t0 = z_ms(); long w = z_sendto(s, ip, port, p, 48); if (w < 0) { *mal = (int)w; break; }
        for (;;) { long queda = 1500 - (long)(z_ms() - t0); u32 fr[2]; long n = queda > 0 ? z_recvfrom(s, r, 128, (int)queda, fr) : 0; if (n <= 0) break; u64 t1 = z_ms();
            if (n < 48 || fr[0] != ip || (int)fr[1] != port || memcmp(r + 24, p + 40, 8) || (r[0] & 7) != 4 || r[0] >> 6 == 3 || !r[1] || r[1] > 15) continue;
            u32 sg = (u32)r[40] << 24 | r[41] << 16 | r[42] << 8 | r[43], fc = (u32)r[44] << 24 | r[45] << 16 | r[46] << 8 | r[47]; long x = (long)sg + (sg < 0x80000000u ? 4294967296LL : 0) - 2208988800LL;   /* desde 1900; en 2036 da la vuelta */
            if (x < 1767225600LL) continue; v = x * 1000 + (long)((u64)fc * 1000 >> 32) + (long)(t1 - t0) / 2; *cuando = t1; break; } }
    z_close(s); if (!v && !*mal) *mal = -110; return v; }
/* pide la hora y la pone; 0 si ha ido bien. En serv, quien la ha dado, y en iba, los segundos que iba mal */
int z_hora_red(char *serv, int cap, long *iba) {
    char propio[64]; z_cfg_gets("horaserv", propio, 64); long v[5]; u64 w[5]; const char *de[5]; int n = 0, mal = 0, bien = -1;
    for (int k = 0; bien < 0 && (propio[0] ? !k : SRV[k] != 0); k++) { const char *s = propio[0] ? propio : SRV[k]; u64 cu = 0; long x = pregunta(s, &cu, &mal); if (!x) { if (mal == -13) return mal; continue; }
        v[n] = x; w[n] = cu; de[n] = s; for (int j = 0; j < n; j++) { long d = (v[n] - (long)w[n]) - (v[j] - (long)w[j]); if (d > -3000 && d < 3000) bien = n; } n++; }
    if (bien < 0 && n == 1) bien = 0; if (bien < 0) return n ? -74 : mal ? mal : -110;   /* -74: contestan, pero no dicen lo mismo */
    long ms = v[bien] + (long)(z_ms() - w[bien]); z_sleep(1000 - (int)(ms % 1000)); *iba = z_hora_pon((v[bien] + (long)(z_ms() - w[bien]) + 200) / 1000); strncpy0(serv, de[bien], cap); return 0; }
/* la zona del pais que anuncian las redes WiFi de alrededor: su numero en la tabla, o -1. seguro: la dicen dos equipos o mas y casi ninguno la contraria */
int z_zona_wifi(int *seguro) {
    u8 o[128]; *seguro = 0; if (z_wifi(0, o, 0, 0) || !o[0] || !o[113]) return -1; for (int i = 0; i < NZ; i++) { const char *c = ZT[i].cc; for (; *c; c += c[2] ? 3 : 2) if ((u8)c[0] == o[113] && (u8)c[1] == o[114]) { *seguro = o[115] >= 2 && o[115] * 3 >= o[116] * 2; return i; } } return -1; }
/* con la zona automatica: si se esta en otro pais, se cambia. Da la nueva, o -1 */
int z_zona_auto(void) {
    if (!z_cfg_get("zonaauto", 1)) return -1; int seg, i = z_zona_wifi(&seg); if (i < 0 || !seg) return -1; char z[48]; z_zona(z, 48); int k = z_zona_num(z); if (k >= 0 && !strcmp(ZT[k].pais, ZT[i].pais)) return -1; z_zona_pon(i); return i; }
