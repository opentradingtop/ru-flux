/* La tarjeta: vease bcm4322.h. Por dentro son cuatro piezas (lo comun, la radio, un USB que no se usa y el enlace PCI Express) que se ven de
 * una en una por una ventana. La de la radio lleva un programa; aqui se hace lo que el haria. */
#include "bcm4322.h"
#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { COMUN, RADIO, USB, ENLACE, PIEZAS };
static const struct { uint16_t codigo; uint8_t rev; const char *nombre; } LISTA[PIEZAS] = { { 0x800, 23, "comun" }, { 0x812, 16, "radio" }, { 0x81a, 5, "usb" }, { 0x820, 11, "enlace" } };
struct pieza { uint32_t bajo, ims, vec; bool limpia, error; };
struct motor { uint32_t mando, hasta, lo, hi, por; };
struct cuenta { uint32_t oidas, sordas, sin_hueco, salen, mal_canal; };
struct Bcm {
    struct bcm_fuera f; struct bcm_gustos g; unsigned males; int averia; uint64_t azar;
    uint32_t ventana, patas, patas_salen; uint64_t cristal;
    struct pieza p[PIEZAS]; uint16_t sprom[220];
    uint32_t co[0x400], chipctl[8], regctl[8], pll[32], relojes;
    uint32_t en[0x400], en_ind[0x400], mdio_mando; uint16_t mdio[32][32]; int mdio_bloque; uint64_t mdio_hasta; uint32_t mdio_dato;
    /* la radio: registros de 32 bits, de 16, y las memorias a las que se llega por ellos */
    uint32_t r32[0x100], control, avisos, avisos_cuales, razon[6], mascara[6]; uint16_t r16[0x400];
    uint32_t zona, programa[0x4000]; uint32_t cargadas; uint16_t shm[0x1000], cuentas[256], hw[256]; uint32_t claves[128]; uint8_t plantilla[0x4000]; uint32_t plantilla_dir;
    uint16_t filtro[8][3]; int filtro_i; bool filtro_listo;
    struct motor tx[6], rx[6];
    bool anda; uint64_t arranca, para, fin, libre; uint32_t ficha; bool enviando, contestada; uint64_t limite;
    struct bcm_envio va; uint16_t va_cookie; size_t va_n; int va_veces; bool va_llego; uint32_t estados[64][2]; int est_i, est_n; uint16_t numero;
    uint64_t tarde; uint64_t tarde_dir; uint16_t tarde_v; uint32_t llegadas;
    uint16_t phy[0x10000], rad[0x10000], phy_dir, rad_dir; uint32_t tab[64][1024], med[2][4]; uint64_t ocupa[8];
    bool phy_reposo; struct cuenta n; uint64_t rapido; bool con_reloj, atascado, a_disgusto;
};
static uint64_t ahora(Bcm *b) { return b->f.ahora(b->f.yo); }
static uint32_t rnd(Bcm *b) { b->azar ^= b->azar << 13; b->azar ^= b->azar >> 7; b->azar ^= b->azar << 17; return (uint32_t)(b->azar >> 16); }
__attribute__((format(printf, 2, 3))) static void mal(Bcm *b, const char *f, ...)
{
    char s[240]; va_list a; if (++b->males > 60) return;
    va_start(a, f); int n = snprintf(s, sizeof s, "MAL: "); vsnprintf(s + n, sizeof s - n, f, a); va_end(a); b->f.avisa(b->f.yo, s);
}
__attribute__((format(printf, 2, 3))) static void di(Bcm *b, const char *f, ...) { char s[240]; va_list a; va_start(a, f); vsnprintf(s, sizeof s, f, a); va_end(a); b->f.avisa(b->f.yo, s); }

/* ---------- la memoria de calibracion ---------- */
static uint8_t suma8(const uint16_t *p, int n)   /* x^8 + x^7 + x^6 + x^4 + x^2 + 1, con los bits al reves */
{
    uint8_t s = 0xff; for (int i = 0; i < 2 * n - 1; i++) { s ^= p[i / 2] >> (i & 1 ? 8 : 0); for (int k = 0; k < 8; k++) s = s & 1 ? s >> 1 ^ 0xab : s >> 1; } return ~s;
}
static void graba_sprom(Bcm *b)
{
    static const uint16_t v[][2] = {   /* los sitios, en bytes, son los de la revision 8 (ssb_regs.h); los valores, inventados y creibles */
        { 0x04, 0x008d }, { 0x06, 0x106b }, { 0x80, 0x5372 }, { 0x82, 0x1305 }, { 0x84, 0x0a01 }, { 0x86, 0x0000 }, { 0x88, 0x0000 }, { 0x8a, 0x0000 }, { 0x92, 0x5830 }, { 0x9c, 0x0303 }, { 0x9e, 0x0202 }, { 0xa0, 0xffff },
        { 0xa2, 0x0033 }, { 0xae, 0x1d95 }, { 0xb2, 0xff20 }, { 0xbc, 0x0014 }, { 0xc0, 0x324c }, { 0xc2, 0xfe9c }, { 0xc4, 0x16b0 }, { 0xc6, 0xfa9e }, { 0xe0, 0x324c }, { 0xe2, 0xfea2 }, { 0xe4, 0x16d4 }, { 0xe6, 0xfa99 },
        { 0x140, 0x0000 }, { 0x142, 0x2222 }, { 0x144, 0x4422 }, { 0x152, 0x2222 }, { 0x154, 0x4442 }, { 0x156, 0x2222 }, { 0x158, 0x4442 }, { 0x15a, 0x2222 }, { 0x15c, 0x4442 }, { 0x15e, 0x2222 }, { 0x160, 0x4442 }, { 0x192, 0 }, { 0x194, 0 }, { 0x196, 0 }, { 0x198, 0 } };
    memset(b->sprom, 0xff, sizeof b->sprom); for (size_t i = 0; i < sizeof v / sizeof *v; i++) b->sprom[v[i][0] / 2] = v[i][1];
    /* lo que dice la del MacBook Pro de 2009 en su registro; no dice hacia donde crece la medida ni el aislamiento: son los de otras parecidas */
    static const uint16_t mac[][2] = { { 0x82, 0x2502 }, { 0x84, 0x0a00 }, { 0x88, 0x0201 }, { 0xae, 0x1301 } };
    if (!b->g.otra_placa) for (size_t i = 0; i < sizeof mac / sizeof *mac; i++) b->sprom[mac[i][0] / 2] = mac[i][1];
    for (int i = 0; i < 3; i++) b->sprom[0x8c / 2 + i] = b->g.mac[2 * i] << 8 | b->g.mac[2 * i + 1];
    b->sprom[219] = 0xff08; b->sprom[219] = 0x08 | suma8(b->sprom, 220) << 8;
}

/* ---------- la radio: los registros que mide y mueve el controlador (lo de dentro es como una tarjeta que no se queja) ---------- */
static bool phy_ocupado(Bcm *b, int k, uint16_t r, uint16_t bits) { if ((b->phy[r] & bits) && ahora(b) >= b->ocupa[k]) b->phy[r] &= ~bits; return false; }
static void phy_se_ocupa(Bcm *b, int k, uint16_t v, uint16_t bits) { if (v & bits) b->ocupa[k] = ahora(b) + (rnd(b) & 3) * 9000; }
static uint16_t seis(int v) { return (v & 0x3f) | (v & 0x3f) << 8; }
static uint16_t phy_lee(Bcm *b, uint16_t r)
{
    uint16_t v; int id = b->phy[0x72] >> 10 & 63, off = b->phy[0x72] & 1023;
    switch (r) {
    case 0x73: { uint32_t e = b->tab[id][off]; if (id == 31 || id == 33) e &= 0x3ffffff; b->phy[0x74] = e >> 16; b->phy[0x72] = id << 10 | ((off + 1) & 1023); return e; }
    case 0xa4: phy_ocupado(b, 0, r, 0xffff); break;
    case 0xc0: phy_ocupado(b, 1, r, 0xc000); break;
    case 0x129: phy_ocupado(b, 2, r, 1); break;
    case 0x78: phy_ocupado(b, 3, r, 3); break;
    case 0x2be: phy_ocupado(b, 4, r, 0xffff); break;
    case 0xc7: return (b->phy[0xc3] & 3) == 1 ? 1 : b->phy[0xc2] & 0x8000 ? 2 : 0;
    case 0x1e9: return 0;
    case 0x219: case 0x21a:   /* el conversor: la temperatura, la potencia del tono, o el nivel de lo que se oye (callado) */
        if ((b->phy[0xa6] & 0xf00) == 0xa00) return seis((int)lround((64.0 * b->g.grados - 3987) / 252));
        if ((b->phy[0xa6] & 0xf00) == 0xf00) return seis(-28);
        return seis((int)(rnd(b) & 1));
    }
    if (r >= 0x12c && r <= 0x139) {   /* las sumas de lo que se recoge: dos partes parecidas y con poco en comun */
        int k = (r - 0x12c) & 7, c = r >= 0x134;
        if (k == 3) {
            double p = 5200.0 * (b->phy[0x12b] ? b->phy[0x12b] : 1) * (1 + (rnd(b) % 100) / 2000.0); b->med[c][1] = (uint32_t)p; b->med[c][2] = (uint32_t)(p * 1.04); b->med[c][0] = (uint32_t)(int32_t)(p * 0.02);
        }
        return k & 1 ? b->med[c][k / 2] >> 16 : b->med[c][k / 2];
    }
    v = b->phy[r]; return v;
}
static void phy_escribe(Bcm *b, uint16_t r, uint16_t v)
{
    int id = b->phy[0x72] >> 10 & 63, off = b->phy[0x72] & 1023;
    if (r == 0x74) { b->phy[0x74] = v; return; }
    if (r == 0x73) { b->tab[id][off] = (uint32_t)b->phy[0x74] << 16 | v; b->phy[0x72] = id << 10 | ((off + 1) & 1023); return; }
    b->phy[r] = v;
    if (r == 0xa3) { b->phy[0xa4] = v; phy_se_ocupa(b, 0, v, 0xffff); }
    if (r == 0xc3 && (v & 1)) { b->phy[0xa4] |= 1; phy_se_ocupa(b, 0, 1, 1); }
    if (r == 0xc0) phy_se_ocupa(b, 1, v, 0xc000);
    if (r == 0x129) phy_se_ocupa(b, 2, v, 1);
    if (r == 0x78) phy_se_ocupa(b, 3, v, 3);
    if (r == 0x2be) phy_se_ocupa(b, 4, v, 0xffff);
}
static void rad_escribe(Bcm *b, uint16_t r, uint16_t v)
{
    int q = r >> 12, x = r & 0xfff; b->rad[r] = v;
    if (q == 0xe) b->rad[0x2000 | x] = b->rad[0x3000 | x] = v;   /* a la vez en las dos antenas */
    if (q == 0xf) b->rad[0x6000 | x] = b->rad[0x7000 | x] = v;
}
static void phy_de_cero(Bcm *b)
{
    memset(b->phy, 0, sizeof b->phy); memset(b->rad, 0, sizeof b->rad); memset(b->tab, 0, sizeof b->tab); memset(b->ocupa, 0, sizeof b->ocupa);
    b->phy[0xb0] = 7; b->phy[0x78] = 0x80; b->phy[0xc2] = 0; for (int i = 0; i < 128; i++) b->tab[26][i] = b->tab[27][i] = i < 64 ? 80 - i : 10;
}
/* en que canal esta de verdad: lo dicen los registros que le ajustan la anchura, que salen de la frecuencia */
static int sintonizado(Bcm *b)
{
    int f = (int)lround(b->phy[0x1ce] / 0.4 - 10); if (f == 2484 || f == 2485 || f == 2483) return 14;
    for (int c = 1; c < 14; c++) { int d = f - (2407 + 5 * c); if (d >= -2 && d <= 2) return c; }
    return 0;
}
static bool viva(Bcm *b, int p) { return p == COMUN || (b->p[p].limpia && (b->p[p].bajo & 0x10007) == 0x10000); }
/* que pueda oir y emitir; que: para contarlo si no */
static const char *radio_pega(Bcm *b)
{
    uint32_t t = b->p[RADIO].bajo;
    if (!viva(b, RADIO)) return "la pieza de la radio no esta en marcha";
    if ((t & 0xc0000) != 0x40000 || !b->phy_reposo) return "la radio no se ha reiniciado, o no tiene reloj";
    if (!(t & 0x20000000) || !(b->control & 0x80000000)) return "no esta en la banda de 2,4 GHz";
    if (!(t & 0x100000)) return "el programa no tiene reloj para hablar con la radio";
    if (!(b->phy[0x78] & 0x400)) return "la radio esta apagada";
    if ((b->phy[0xb0] & 7) != 7) return "la radio no atiende a todas las senales";
    if (b->phy[0x2c] == 0xffff || b->phy[0x42] == 0xffff) return "la radio se ha quedado sorda";
    if (b->phy[0x01] & 0x4001) return "la radio esta en reinicio o en 5 GHz";
    if (!sintonizado(b)) return "no esta en ningun canal";
    return NULL;
}

/* ---------- los motores que leen y escriben la memoria del equipo ---------- */
static uint64_t de_equipo(Bcm *b, uint32_t lo, uint32_t hi, const char *que)
{
    if (hi >> 30 != 2) mal(b, "%s: la direccion %08x:%08x no dice que es del equipo", que, hi, lo);
    return (uint64_t)(hi & 0x3fffffff) << 32 | lo;
}
static bool descriptor(Bcm *b, struct motor *m, uint32_t d[4], const char *que)
{
    uint64_t a = de_equipo(b, m->lo, m->hi, que); if (a & 0x1fff) { mal(b, "%s: el anillo (%llx) no empieza en multiplo de 8 KB", que, (unsigned long long)a); return false; }
    if (!a) { mal(b, "%s: sin anillo", que); return false; }
    b->f.memoria(b->f.yo, a + m->por * 16, d, 16, false); return true;
}
static void avanza(Bcm *b, struct motor *m, const uint32_t d[4]) { (void)b; m->por = d[0] & 0x10000000 || m->por == 511 ? 0 : m->por + 1; }
static void avisa_de(Bcm *b, uint32_t que) { b->avisos |= que; }

/* ---------- lo que se manda ---------- */
static const uint8_t VEL[12] = { 2, 4, 11, 22, 12, 18, 24, 36, 48, 72, 96, 108 };
static const uint8_t COD[12] = { 0x0a, 0x14, 0x37, 0x6e, 0xb, 0xf, 0xa, 0xe, 0x9, 0xd, 0x8, 0xc };
static bool ofdm(uint8_t v) { return v != 2 && v != 4 && v != 11 && v != 22; }
static uint8_t vel_de(bool normal, uint8_t cod) { for (int i = normal ? 4 : 0; i < (normal ? 12 : 4); i++) if (COD[i] == cod) return VEL[i]; return 0; }
static int tarda(uint8_t v, int n) { if (!ofdm(v)) return 192 + (n * 16 + v - 1) / v; int s = 2 * v; return 20 + 4 * ((16 + 8 * n + 6 + s - 1) / s) + 6; }
/* el anuncio que va delante por el aire: velocidad y tamano (0: no se entiende) */
static int anuncio(const uint8_t *p, bool normal, uint8_t *v)
{
    uint32_t x = p[0] | p[1] << 8 | p[2] << 16 | (uint32_t)p[3] << 24;
    if (normal) { *v = vel_de(true, x & 0xf); return *v && !(x & 0x10) && !(x >> 17) ? x >> 5 & 0xfff : 0; }
    *v = vel_de(false, p[0]); if (!*v || !(p[1] & 4)) return 0;
    int us = p[2] | p[3] << 8; return us * *v / 16 - (*v == 22 && p[1] & 0x80 ? 1 : 0);
}
static uint16_t l16(const uint8_t *p) { return p[0] | p[1] << 8; }
static uint32_t l32(const uint8_t *p) { return l16(p) | (uint32_t)l16(p + 2) << 16; }
static uint16_t modo_de(uint8_t v)   /* anchura, repaso y bits por portadora (sin contar como salen las antenas) */
{
    switch (v) { case 12: return 0x0002; case 18: return 0x0202; case 24: return 0x0802; case 36: return 0x0a02; case 48: return 0x1002; case 72: return 0x1202; case 96: return 0x1902; case 108: return 0x1a02; default: return 2; }
}
static bool mira_cabecera(Bcm *b, const uint8_t *h, const uint8_t *t, size_t n, int cola, uint8_t v[2])
{
    unsigned antes = b->males; uint32_t mac = l32(h); uint16_t phy = l16(h + 8), m1 = l16(h + 10), m2 = l16(h + 12); bool todos = t[4] & 1, o = phy & 3, o2 = h[20] & 3;
    int l = anuncio(h + 112, o, &v[0]), l2 = anuncio(h + 54, o2, &v[1]);
    if (l != (int)n + 4) mal(b, "envio: el anuncio dice %d bytes y son %zu", l, n + 4);
    if (l2 != (int)n + 4) mal(b, "envio: el anuncio de reserva dice %d bytes y son %zu", l2, n + 4);
    if ((phy & 3) > 1 || (h[20] & 3) > 1) mal(b, "envio: modulacion que no existe");
    if (h[18] != (o ? COD[0] * 0 + (h[112] & 0xf) : h[112])) mal(b, "envio: la velocidad (%x) no es la del anuncio (%x)", h[18], h[112]);
    if ((m1 & ~0x38) != modo_de(v[0]) || (m2 & ~0x38) != modo_de(v[1])) mal(b, "envio: el modo %04x/%04x no es el de %d/%d", m1, m2, v[0], v[1]);
    if ((m1 & 0x38) != (o ? 8 : 0) || (m2 & 0x38) != (o2 ? 8 : 0)) mal(b, "envio: las antenas van como %x/%x", m1 & 0x38, m2 & 0x38);
    if (l16(h + 4) != l16(t)) mal(b, "envio: el tipo de trama copiado no es el suyo");
    if (memcmp(h + 38, t + 4, 6)) mal(b, "envio: el destino copiado no es el suyo");
    if ((mac & 1) == todos) mal(b, "envio: pide acuse a todos, o no lo pide a uno");
    if ((mac & ~1u) != 0x18) mal(b, "envio: mando %08x", mac);
    if ((phy & 0x3c0) != 0xc0) mal(b, "envio: antenas %x", phy & 0x3c0);
    if (phy & 0x10) mal(b, "envio: preambulo corto");
    if (l16(h + 76) >> 12 != cola + 1) mal(b, "envio: el resguardo %04x no es del motor %d", l16(h + 76), cola);
    int d = l16(t + 2), d2 = l16(h + 60), min = ofdm(v[0]) ? 10 + tarda(48, 14) - 6 : 10 + tarda(22, 14), max = ofdm(v[0]) ? 70 : 10 + tarda(2, 14);
    if (todos ? d : (d < min - 6 || d > max)) mal(b, "envio: duracion %d a %d", d, v[0]);
    if (todos ? d2 : (d2 < 40 || d2 > 320)) mal(b, "envio: duracion de reserva %d a %d", d2, v[1]);
    for (int i = 14; i < 118; i++) if (h[i] && !(i >= 18 && i < 22) && !(i >= 38 && i < 44) && !(i >= 54 && i < 62) && i != 76 && i != 77 && i < 112) { mal(b, "envio: %02x en el byte %d de la cabecera", h[i], i); break; }
    return b->males == antes;
}
static void pon_estado(Bcm *b, uint16_t cookie, int veces, int por, bool llego)
{
    if (b->est_n == 64) { mal(b, "nadie recoge lo que se dice de los envios"); return; }
    int i = (b->est_i + b->est_n++) % 64; b->estados[i][0] = (uint32_t)cookie << 16 | veces << 12 | por << 2 | (llego ? 2 : 0) | 1; b->estados[i][1] = b->numero; avisa_de(b, 0x20000000);
}
static void manda(Bcm *b)
{
    static const int orden[] = { 3, 2, 1, 0, 4 };
    if (b->enviando || !b->anda || !(b->control & 1) || b->averia == BCM_CUELGA || b->para) return;
    for (int k = 0; k < 5; k++) {
        struct motor *m = &b->tx[orden[k]]; if (!(m->mando & 1) || m->mando & 2 || m->por == m->hasta) continue;
        uint32_t d[4]; uint8_t h[118], t[2400]; size_t n = 0; bool primera = true, bien = true;
        for (;;) {
            if (m->por == m->hasta) { mal(b, "motor %d: la trama no acaba", orden[k]); b->razon[orden[k]] |= 1 << 11; return; }
            if (!descriptor(b, m, d, "motor de envio")) { b->razon[orden[k]] |= 1 << 10; m->mando = 0; return; }
            size_t l = d[1] & 0x1fff; uint64_t a = de_equipo(b, d[2], d[3], "descriptor de envio");
            if (!!(d[0] & 0x80000000) != primera) { mal(b, "motor %d: principio de trama donde no es (descriptor %u: %08x %08x)", orden[k], m->por, d[0], d[1]); bien = false; }
            if (primera) { if (l != 118) { mal(b, "motor %d: lo de delante mide %zu", orden[k], l); bien = false; } else b->f.memoria(b->f.yo, a, h, 118, false); }
            else if (n + l <= sizeof t) { b->f.memoria(b->f.yo, a, t + n, l, false); n += l; } else bien = false;
            primera = false; bool fin = d[0] & 0x40000000; if (fin && !(d[0] & 0x20000000)) mal(b, "motor %d: la trama no avisa al acabar", orden[k]);
            avanza(b, m, d); if (fin) break;
        }
        if (!bien || n < 24) { mal(b, "motor %d: trama de %zu bytes", orden[k], n); continue; }
        uint8_t v[2] = { 0, 0 }; if (!mira_cabecera(b, h, t, n, orden[k], v)) di(b, "la trama era %02x%02x, de %zu bytes", t[0], t[1], n);
        uint16_t cookie = l16(h + 76); const char *pega = radio_pega(b); int c = sintonizado(b);
        if (h[21] != (b->shm[0xa0 / 2] & 0xff)) { b->n.mal_canal++; pon_estado(b, cookie, 0, 4, false); continue; }
        if (pega) { mal(b, "se manda algo y %s", pega); pon_estado(b, cookie, 0, 0, false); avisa_de(b, 0x800); continue; }
        if (c != h[21]) mal(b, "al programa se le ha dicho el canal %d y la radio esta en el %d", h[21], c);
        if (b->shm[0x5e / 2] & 0x100) {   /* cada cola con sus turnos */
            const uint16_t *q = &b->shm[(0x240 + 32 * orden[k]) / 2]; if (!(b->r16[0x288 / 2] & 4)) mal(b, "las colas van por su cuenta y los turnos no");
            if (!q[1] || q[2] < q[1] || q[3] < q[1] || q[3] > q[2] || !q[4] || q[6] != q[5] + q[4]) mal(b, "turnos de la cola %d: %x %x %x %x %x %x %x", orden[k], q[0], q[1], q[2], q[3], q[4], q[5], q[6]);
            if (b->g.una_cola) { b->n.salen++; return; }
        }
        t[22] = (t[22] & 0xf) | (uint8_t)(b->numero << 4); t[23] = b->numero >> 4; b->numero = (b->numero + 1) & 0xfff;
        b->va = (struct bcm_envio){ ++b->ficha, h[21], v[0], v[1], orden[k], !(t[4] & 1) }; b->va_cookie = cookie; b->va_n = n; b->enviando = true; b->contestada = false; b->limite = ahora(b) + 40000000; b->n.salen++;
        b->f.emite(b->f.yo, &b->va, t, n); return;
    }
}
void bcm_salio(Bcm *b, uint32_t ficha, int veces, bool llego)
{
    if (!b->enviando || b->contestada || ficha != b->va.ficha) return;
    if (!b->va.contestan) { veces = 1; llego = false; }
    int us = 0, limite = b->cuentas[6], primeras = b->shm[0x44 / 2]; if (!limite || !primeras) mal(b, "no se ha dicho cuantas veces se prueba (%d, %d)", limite, primeras);
    if (veces > limite || !llego) veces = b->va.contestan ? limite : 1;
    for (int i = 0; i < veces; i++) { uint8_t v = i < primeras ? b->va.v : b->va.v_reserva; us += 100 + tarda(v, b->va_n + 4) + (b->va.contestan ? 44 : 0); }
    /* el aire queda libre cuando acaba esta; se cuenta desde que acabo la anterior, porque los avisos del reloj del emulador llegan tarde */
    uint64_t t = ahora(b), desde = b->libre + 2000000 > t ? b->libre : t; b->va_veces = veces; b->va_llego = llego; b->contestada = true; b->fin = b->libre = desde + us * 1000ull;
}
static void acaba(Bcm *b) { b->enviando = false; b->fin = 0; if (b->averia != BCM_CUELGA) pon_estado(b, b->va_cookie, b->va_veces, 0, b->va_llego); }

/* ---------- lo que llega ---------- */
static bool para_mi(Bcm *b, const uint8_t *t)
{
    uint8_t yo[6], red[6]; for (int i = 0; i < 6; i++) { yo[i] = b->filtro[0][i / 2] >> (i & 1 ? 8 : 0); red[i] = b->filtro[3][i / 2] >> (i & 1 ? 8 : 0); }
    if (b->control & 0x1000000 || !memcmp(t + 4, yo, 6)) return true;
    if (!(t[4] & 1)) return false;
    if ((t[0] & 0xfc) == 0x80 && b->control & 0x100000) return true;        /* los faros de todas */
    return !memcmp((t[0] & 0x0c) == 8 ? t + 10 : t + 16, red, 6);           /* lo que va para todos, solo si es de su red */
}
int bcm_oye(Bcm *b, uint8_t canal, uint8_t v, int8_t s0, int8_t s1, bool relleno, const uint8_t *t, size_t n)
{
    static uint8_t o[4096]; if ((b->a_disgusto && b->g.si_no == BCM_SORDA) || b->averia || !b->anda || !(b->control & 1) || radio_pega(b) || sintonizado(b) != canal || n < 10 || n > 2346 || b->enviando) { b->n.sordas++; return 0; }
    if (!para_mi(b, t)) return 0;
    struct motor *m = &b->rx[0]; size_t delante = 38 + (relleno ? 2 : 0), l = delante + 6 + n + 4; uint32_t d[4]; bool normal = ofdm(v);
    if (!(m->mando & 1)) { mal(b, "llega una trama y no se ha puesto donde dejarla"); return 0; }
    if ((m->mando >> 1 & 0x7f) != 38) mal(b, "el sitio de lo que llega empieza en %u", m->mando >> 1 & 0x7f);
    if (m->por == m->hasta) { b->razon[0] |= 1 << 13; b->n.sin_hueco++; return 0; }
    memset(o, 0xee, 40); o[0] = (l - 38) & 0xff; o[1] = (l - 38) >> 8; o[2] = o[3] = 0; o[4] = normal; o[5] = 0; o[6] = s0; o[7] = s1; o[8] = 0; o[9] = 0; o[10] = o[11] = o[12] = o[13] = o[14] = o[15] = 0;
    uint32_t est = 0x01000000 | (relleno ? 4 : 0) | (t[4] & 1 ? 0 : 2); memcpy(o + 16, &est, 4); uint16_t us = (uint16_t)(ahora(b) / 1000), ch = (b->shm[0xa0 / 2] & 0xff) << 3 | 4; memcpy(o + 20, &us, 2); memcpy(o + 22, &ch, 2);
    uint8_t *p = o + delante; int k = 0; while (VEL[k] != v && k < 11) k++;
    uint32_t a = normal ? COD[k] | (uint32_t)(n + 4) << 5 : COD[k] | 4 << 8 | (uint32_t)(((n + 4) * 16 + v - 1) / v) << 16; memcpy(p, &a, 4); p[4] = p[5] = 0; memcpy(p + 6, t, n); memset(p + 6 + n, 0xcc, 4);
    for (size_t i = 0; i < l;) {
        if (m->por == m->hasta || !descriptor(b, m, d, "motor de llegada")) { b->razon[0] |= 1 << 13; return 0; }
        size_t cabe = d[1] & 0x1fff, x = l - i < cabe ? l - i : cabe; uint64_t dir = de_equipo(b, d[2], d[3], "hueco"); if (cabe < 2390) { mal(b, "un hueco de %zu bytes es pequeno", cabe); return 0; }
        if (i == 0 && b->g.tardona && ++b->llegadas % b->g.tardona == 0 && !b->tarde) { b->tarde_v = l16(o); b->tarde_dir = dir; b->tarde = ahora(b) + 4000; o[0] = o[1] = 0; }
        b->f.memoria(b->f.yo, dir, o + i, x, true); i += x; avanza(b, m, d);
    }
    b->razon[0] |= 1 << 16; b->n.oidas++; return !(t[4] & 1);
}

/* ---------- el programa: arrancar, pararse ---------- */
static bool reloj_rapido(Bcm *b) { return b->anda || (b->r32[0x1e0 / 4] & 2 && ahora(b) >= b->rapido); }
static uint32_t distintas(Bcm *b, const uint32_t *p, size_t n) { uint32_t malas = 0; for (size_t i = 0; i < n; i++) malas += b->programa[i] != p[i]; return malas; }
static void arranca_programa(Bcm *b)
{
    if (b->g.ajeno && b->cargadas >= b->g.n_ajeno && !distintas(b, b->g.ajeno, b->g.n_ajeno)) { b->atascado = true; b->shm[0x40 / 2] = 1; di(b, "ese programa no es para esta tarjeta: se queda colgado"); return; }
    uint32_t quiere = b->g.programa ? b->g.n_programa : 5000, malas = b->g.programa ? distintas(b, b->g.programa, quiere) : 0;
    if (malas || b->cargadas < quiere) { mal(b, "el programa ha llegado mal: %u palabras de %u, %u distintas", b->cargadas, quiere, malas); return; }
    for (int i = 0; i < 0x800; i++) if (b->shm[i]) { mal(b, "la memoria comun no estaba limpia (%x)", i * 2); break; }
    bool entera = b->con_reloj && reloj_rapido(b) && b->control & 0x4000000; b->a_disgusto = b->g.quiere == BCM_NUNCA || (b->g.quiere && (b->g.quiere == BCM_ENTERA) != entera);
    if (b->a_disgusto && b->g.si_no == BCM_NO_ARRANCA) { b->atascado = true; b->shm[0x40 / 2] = 1; di(b, "puesta en marcha %s: el programa no arranca", entera ? "entera" : "corta"); return; }
    b->anda = true; b->shm[0] = 666; b->shm[1] = 2; b->shm[2] = 0xb217; b->shm[3] = 0x09e7; b->shm[0x40 / 2] = 3; avisa_de(b, 1); di(b, "el programa arranca, puesto en marcha de la manera %s", entera ? "entera" : "corta");
}
static void pon_control(Bcm *b, uint32_t v)
{
    uint32_t antes = b->control; b->control = v;
    if ((v & 6) == 6) mal(b, "el programa, en marcha y al principio a la vez");
    if ((v & 2) && !(antes & 2)) { if (!(antes & 4)) mal(b, "el programa se arranca sin ponerlo antes al principio"); b->arranca = ahora(b) + 3000000; b->anda = false; }
    if (!(v & 2) && (antes & 2)) { b->anda = b->atascado = false; b->arranca = 0; }
    if ((v & 1) && !(antes & 1)) {
        if (b->a_disgusto && b->g.si_no == BCM_NO_LEE) b->razon[0] |= 1 << 10;
        if (!b->anda) mal(b, "se pone en marcha el programa y no ha arrancado"); b->shm[0x40 / 2] = 2; b->para = 0;
        const char *p = radio_pega(b); if (p) mal(b, "se pone en marcha el programa y %s", p);
        if (!(v & 0x100) || !(v & 0x400)) mal(b, "control %08x: el programa no puede usar sus memorias", v);
    }
    if (!(v & 1) && (antes & 1)) b->para = ahora(b) + 6000;
    if ((v & 0x6000000) == 0x2000000) mal(b, "se deja dormir al programa");
}
uint64_t bcm_tic(Bcm *b)
{
    uint64_t t = ahora(b), s = 0;
    if (b->arranca && t >= b->arranca) { b->arranca = 0; arranca_programa(b); }
    if (b->tarde && t >= b->tarde) { b->f.memoria(b->f.yo, b->tarde_dir, &b->tarde_v, 2, true); b->tarde = 0; }
    if (b->enviando && !b->contestada && t >= b->limite) bcm_salio(b, b->va.ficha, 7, false);
    if (b->fin && t >= b->fin) acaba(b);
    if (b->para && t >= b->para && !b->enviando) { b->para = 0; if (b->averia != BCM_NO_PARA && b->averia != BCM_CUELGA) { avisa_de(b, 1); b->shm[0x40 / 2] = 3; } }
    manda(b);
    uint64_t c[] = { b->arranca, b->tarde, b->fin, b->para && !b->enviando ? b->para : 0, b->enviando && !b->contestada ? b->limite : 0 };
    for (int i = 0; i < 5; i++) if (c[i] && (!s || c[i] < s)) s = c[i];
    return s;
}

/* ---------- registros ---------- */
static uint16_t *comun16(Bcm *b, uint32_t dir) { static uint16_t nada; if (dir >= sizeof b->shm) { mal(b, "memoria comun: %x esta fuera", dir); return &nada; } return &b->shm[dir / 2]; }
static uint32_t zona_lee(Bcm *b, bool alta, int n)
{
    uint32_t z = b->zona >> 16, i = b->zona & 0xffff, v = 0;
    switch (z & 0xff) {
    case 0: v = i < 0x4000 ? b->programa[i] : 0; break;
    case 1: v = n == 4 ? *comun16(b, i * 4) | (uint32_t)*comun16(b, i * 4 + 2) << 16 : *comun16(b, i * 4 + (alta ? 2 : 0)); break;
    case 2: v = i < 256 ? b->cuentas[i] : 0; break;
    case 3: v = i < 256 ? b->hw[i] : 0; break;
    case 4: v = i < 128 ? b->claves[i] : 0; break;
    default: mal(b, "zona %x", z);
    }
    if (z & 0x200) b->zona = z << 16 | ((i + 1) & 0xffff);
    return n == 2 ? v & 0xffff : v;
}
static void zona_escribe(Bcm *b, bool alta, int n, uint32_t v)
{
    uint32_t z = b->zona >> 16, i = b->zona & 0xffff;
    switch (z & 0xff) {
    case 0: if (n != 4 || alta) mal(b, "las instrucciones van de cuatro en cuatro bytes"); if (b->control & 2) mal(b, "se cambia el programa en marcha"); if (i < 0x4000) { b->programa[i] = v; if (i == 0) b->cargadas = 0; if (i == b->cargadas) b->cargadas++; } break;
    case 1: if (n == 4) { *comun16(b, i * 4) = v; *comun16(b, i * 4 + 2) = v >> 16; } else *comun16(b, i * 4 + (alta ? 2 : 0)) = v; break;
    case 2: if (alta) mal(b, "las cuentas del programa son de 16 bits"); if (i < 256) b->cuentas[i] = v; break;   /* las tablas del fabricante las escriben con 32 */
    case 3: if (i < 256) b->hw[i] = v; break;
    case 4: if (i < 128) b->claves[i] = v; else mal(b, "clave %u", i); break;
    default: mal(b, "zona %x", z);
    }
    if (z & 0x100) b->zona = z << 16 | ((i + 1) & 0xffff);
}
static uint32_t radio_lee(Bcm *b, uint32_t d, int n)
{
    if (d >= 0x20 && d < 0x50) { uint32_t i = (d - 0x20) / 8; if (n != 4) mal(b, "avisos de motor con %d bytes", n); return d & 4 ? b->mascara[i] : b->razon[i]; }
    if (d >= 0x200 && d < 0x380) {
        int i = (d - 0x200) / 0x40, x = d & 0x3f; struct motor *m = x < 0x20 ? &b->tx[i] : &b->rx[i]; if (n != 4) mal(b, "motor con %d bytes", n);
        switch (x & 0x1f) { case 0: return m->mando; case 4: return m->hasta * 16; case 8: return m->lo; case 0xc: return m->hi;
        case 0x10: return (!(m->mando & 1) ? (b->g.terco && x >= 0x20 ? 4u : 0) : m->mando & 2 && x < 0x20 ? 4u : m->por != m->hasta && x < 0x20 ? 1u : 2u) << 28 | (m->por * 16 & 0x1fff); default: return 0; }
    }
    switch (d) {
    case 0x120: return b->control;
    case 0x128: { uint32_t v = b->avisos; for (int i = 0; i < 6; i++) if (b->razon[i] & b->mascara[i]) v |= 0x8000; return v; }
    case 0x12c: return b->avisos_cuales;
    case 0x130: return b->plantilla_dir;
    case 0x134: { uint32_t v; memcpy(&v, b->plantilla + (b->plantilla_dir & 0x3ffc), 4); return v; }
    case 0x154: return b->atascado ? 0x00ff8c97 : 0x00ff8000 | (rnd(b) & 0x1fff); case 0x158: return 0; case 0x15c: return 0x00200a5f;
    case 0x1e0: return (b->r32[0x1e0 / 4] & 0xffff) | 0x10000 | (reloj_rapido(b) ? 0x20000 : 0);
    case 0x160: return b->zona; case 0x164: return zona_lee(b, false, n); case 0x166: return zona_lee(b, true, n);
    case 0x170: return b->est_n ? b->estados[b->est_i][0] : 0;
    case 0x174: { uint32_t v = b->est_n ? b->estados[b->est_i][1] : 0; if (b->est_n) { b->est_i = (b->est_i + 1) % 64; b->est_n--; } return v; }
    case 0x180: return (uint32_t)(ahora(b) / 1000); case 0x184: return (uint32_t)(ahora(b) / 1000 >> 32);
    case 0x3e0: return 8 << 12 | 4 << 8 | 4;
    case 0x3f8: return b->rad_dir == 1 ? 3u << 12 | 0x2056 >> 4 : 0;
    case 0x3fa: if (b->rad_dir == 1) return (0x2056 & 0xf) << 12 | 0x17f; if (!(b->rad_dir & 0x100)) mal(b, "la radio se lee en %x, sin decir que es para leer", b->rad_dir); return b->rad[b->rad_dir & ~0x100];
    case 0x3fc: return b->phy_dir; case 0x3fe: return phy_lee(b, b->phy_dir);
    case 0x422: return 0; case 0x65a: return rnd(b) & 0xffff;
    }
    if (d >= 0x400) { if (n != 2) mal(b, "registro %x con %d bytes", d, n); if (!(b->control & 0x400)) mal(b, "registro %x sin haberlos abierto", d); return b->r16[(d - 0x400) / 2 & 0x3ff]; }
    if (d >= 0x3e0) return b->r16[0x3f0 + (d & 0x1f) / 2];
    uint32_t v = b->r32[d / 4]; return n == 2 ? v >> (d & 2 ? 16 : 0) & 0xffff : v;
}
static void radio_escribe(Bcm *b, uint32_t d, int n, uint32_t v)
{
    if (d >= 0x20 && d < 0x50) { uint32_t i = (d - 0x20) / 8; if (n != 4) mal(b, "avisos de motor con %d bytes", n); if (d & 4) b->mascara[i] = v; else b->razon[i] &= ~v; return; }
    if (d >= 0x200 && d < 0x380) {
        int i = (d - 0x200) / 0x40, x = d & 0x3f; bool envio = x < 0x20; struct motor *m = envio ? &b->tx[i] : &b->rx[i]; if (n != 4) mal(b, "motor con %d bytes", n);
        switch (x & 0x1f) {
        case 0: if (!(v & 1)) m->por = 0; if ((v & 1) && v & 0x30000) mal(b, "motor %d: direccion alta %x", i, v); m->mando = v; return;
        case 4: if (v & 15 || v >= 0x2000) mal(b, "motor %d: hasta %x", i, v); if (!(m->mando & 1)) mal(b, "motor %d: se le da trabajo apagado", i); m->hasta = v >> 4 & 511; return;
        case 8: m->lo = v; m->por = 0; if (envio) m->hasta = 0; return;
        case 0xc: m->hi = v; return;
        } return;
    }
    if ((b->control & 1) && b->anda && !b->averia && (d == 0x3fe || d == 0x3fa || (d == 0x3fc && n == 4)) && !b->para) { static unsigned veces; if (veces++ < 20) mal(b, "la radio se toca con el programa en marcha (%s %x)", d == 0x3fa ? "radio" : "registro", d == 0x3fa ? b->rad_dir : d == 0x3fc ? v & 0xffff : b->phy_dir); }
    if (d >= 0x3f6 && d < 0x400 && (b->p[RADIO].bajo & 0xc0000) != 0x40000) mal(b, "la radio se toca en reposo o sin reloj");
    switch (d) {
    case 0x120: if (n != 4) mal(b, "control con %d bytes", n); pon_control(b, v); return;
    case 0x128: b->avisos &= ~v; return;
    case 0x12c: b->avisos_cuales = v; return;
    case 0x130: b->plantilla_dir = v; return;
    case 0x134: memcpy(b->plantilla + (b->plantilla_dir & 0x3ffc), &v, 4); b->plantilla_dir += 4; return;
    case 0x160: if (n != 4) mal(b, "la zona se elige con %d bytes", n); b->zona = v; return;
    case 0x164: zona_escribe(b, false, n, v); return; case 0x166: zona_escribe(b, true, n, v); return;
    case 0x3f6: b->rad_dir = v; return; case 0x3fa: rad_escribe(b, b->rad_dir, v); return;
    case 0x3fc: b->phy_dir = v; if (n == 4) phy_escribe(b, b->phy_dir, v >> 16); return;
    case 0x3fe: phy_escribe(b, b->phy_dir, v); return;
    case 0x420: if ((v & 0x20) == 0) mal(b, "filtro: %x", v); b->filtro_i = (v & 7) * 3; return;
    case 0x422: if (b->filtro_i < 24) { b->filtro[b->filtro_i / 3][b->filtro_i % 3] = v; b->filtro_i++; } return;
    }
    if (d >= 0x400) { if (n != 2) mal(b, "registro %x con %d bytes", d, n); if (!(b->control & 0x400)) mal(b, "registro %x sin haberlos abierto", d); b->r16[(d - 0x400) / 2 & 0x3ff] = v; return; }
    if (d >= 0x3e0) { b->r16[0x3f0 + (d & 0x1f) / 2] = v; return; }
    if (d == 0x1e0) { if (n != 4) mal(b, "el reloj se pide con %d bytes", n); if (v & 2 && !(b->r32[d / 4] & 2)) b->rapido = ahora(b) + 150000; }
    if (n == 4) b->r32[d / 4] = v; else { uint32_t *r = &b->r32[d / 4]; *r = d & 2 ? (*r & 0xffff) | v << 16 : (*r & 0xffff0000) | (v & 0xffff); }
}
static void radio_de_cero(Bcm *b)
{
    b->control = 0; b->avisos = 0; b->avisos_cuales = 0; memset(b->razon, 0, sizeof b->razon); memset(b->mascara, 0, sizeof b->mascara); memset(b->tx, 0, sizeof b->tx); memset(b->rx, 0, sizeof b->rx); memset(b->r32, 0, sizeof b->r32); memset(b->r16, 0, sizeof b->r16);
    for (int i = 0; i < 0x1000; i++) b->shm[i] = rnd(b); for (int i = 0; i < 0x4000; i++) b->programa[i] = rnd(b); for (int i = 0; i < 256; i++) b->cuentas[i] = rnd(b); for (int i = 0; i < 128; i++) b->claves[i] = rnd(b);
    memset(b->filtro, 0, sizeof b->filtro); b->zona = 0; b->cargadas = 0; b->anda = b->enviando = false; b->arranca = b->para = b->fin = b->tarde = 0; b->est_n = b->est_i = 0; b->phy_reposo = false; b->con_reloj = b->atascado = b->a_disgusto = false;
}
/* el enlace: sus registros de lejos y su bus pequeno */
static uint32_t enlace_lee(Bcm *b, uint32_t d)
{
    switch (d) {
    case 0x128: return b->mdio_mando | (b->mdio_hasta && ahora(b) >= b->mdio_hasta ? 0x100 : 0);
    case 0x12c: return b->mdio_dato; case 0x134: return b->en_ind[b->en[0x130 / 4] / 4 & 0x3ff];
    }
    return b->en[d / 4];
}
static void enlace_escribe(Bcm *b, uint32_t d, uint32_t v)
{
    switch (d) {
    case 0x128: b->mdio_mando = v & ~0x100; if (v && v != 0x82) mal(b, "bus pequeno: mando %x", v); b->mdio_hasta = 0; return;
    case 0x12c: {
        if (!(b->mdio_mando & 0x80)) mal(b, "bus pequeno: sin abrirlo"); if ((v >> 30) != 1 || (v >> 16 & 3) != 2) mal(b, "bus pequeno: orden %08x", v);
        int r = v >> 18 & 31, a; b->mdio_hasta = ahora(b) + 25000;
        if (b->g.enlace_rev >= 10) { if (v >> 23 & 0x1f) mal(b, "bus pequeno: aparato en la orden, y es de bloques"); if (r == 0x1f && v & 0x10000000) { b->mdio_bloque = v >> 4 & 0x1f; return; } a = b->mdio_bloque; } else { a = v >> 22 & 0x1f; r &= 15; }
        if (v & 0x20000000) b->mdio_dato = b->mdio[a][r]; else b->mdio[a][r] = v; return; }
    case 0x134: b->en_ind[b->en[0x130 / 4] / 4 & 0x3ff] = v; return;
    }
    b->en[d / 4] = v;
}
static uint32_t comun_lee(Bcm *b, uint32_t d)
{
    switch (d) {
    case 0x00: return 0x4322 | 1 << 16 | 10 << 20 | PIEZAS << 24;
    case 0x04: return 0x50000000 | 0x40000 | 0x5; case 0x2c: return 0x2; case 0x604: return 0x04583002;
    /* con el reloj lento mientras nadie pida el rapido, como la de verdad */
    case 0x608: return viva(b, RADIO) && reloj_rapido(b) ? 0x3e : 0x2a; case 0x60c: return viva(b, RADIO) && reloj_rapido(b) ? 0x7ffff : 0xcbb; case 0x618: return 0xcbb; case 0x61c: return 0x7ffff;
    case 0x654: return b->chipctl[b->co[0x650 / 4] & 7]; case 0x65c: return b->regctl[b->co[0x658 / 4] & 7]; case 0x664: return b->pll[b->co[0x660 / 4] & 31];
    }
    return b->co[d / 4];
}
static void comun_escribe(Bcm *b, uint32_t d, uint32_t v)
{
    if (d == 0x654) { uint32_t *c = &b->chipctl[b->co[0x650 / 4] & 7]; if ((b->co[0x650 / 4] & 7) == 0 && (*c & 4) && !(v & 4)) { b->relojes++; if (viva(b, RADIO) && !b->anda && reloj_rapido(b)) b->con_reloj = true; } *c = v; return; }
    if (d == 0x65c) { b->regctl[b->co[0x658 / 4] & 7] = v; return; }
    if (d == 0x664) { b->pll[b->co[0x660 / 4] & 31] = v; return; }
    b->co[d / 4] = v; if (d == 0x600) b->co[d / 4] &= ~0x400u;
}
static uint32_t pieza_lee(Bcm *b, int p, uint32_t d, int n)
{
    struct pieza *z = &b->p[p];
    switch (d) {
    case 0xf90: return z->ims; case 0xf94: return z->vec; case 0xf98: return z->bajo; case 0xf9c: return (p == RADIO ? 0x10000000 | 0x30000 : 0) | z->error;
    case 0xff8: return 6u << 28 | (p == RADIO || p == ENLACE ? 0x80 : 0); case 0xffc: { uint32_t r = p == ENLACE ? b->g.enlace_rev : LISTA[p].rev; return 0x4243u << 16 | LISTA[p].codigo << 4 | (r & 0xf) | (r & 0x70) << 8; }
    }
    if (!viva(b, p)) { mal(b, "se lee %x de la pieza %s sin encenderla", d, LISTA[p].nombre); return ~0u; }
    if (p == COMUN || p == ENLACE) { uint32_t v = p == COMUN ? comun_lee(b, d & ~3) : enlace_lee(b, d & ~3); return n == 2 ? v >> (d & 2 ? 16 : 0) & 0xffff : v; }
    return p == RADIO ? radio_lee(b, d, n) : 0;
}
static void pieza_escribe(Bcm *b, int p, uint32_t d, int n, uint32_t v)
{
    struct pieza *z = &b->p[p];
    switch (d) {
    case 0xf90: z->ims = v & ~0x1800000u; return; case 0xf94: z->vec = v; return; case 0xf9c: z->error = false; return;
    case 0xf98: {
        uint32_t antes = z->bajo; if (n != 4) mal(b, "encendido con %d bytes", n); z->bajo = v;
        if ((v & 0x30001) == 0x30001) { if (!z->limpia || (antes & 0x30001) != 0x30001) { z->limpia = true; if (p == RADIO) { radio_de_cero(b); if (b->averia == BCM_CUELGA || b->averia == BCM_NO_PARA) b->averia = BCM_BIEN; } } }
        else if ((v & 1) && !(v & 0x10000)) { if (p == RADIO && z->limpia) di(b, "la radio se queda apagada"); z->limpia = false; }
        else if (!(v & 1) && (antes & 1) && !(v & 0x20000)) mal(b, "la pieza %s sale del reposo sin el reloj seguido", LISTA[p].nombre);
        if (p == RADIO) {
            if (!(v & 1) && (v & 0xc0000) == 0xc0000) { phy_de_cero(b); b->phy_reposo = true; }
            if (!(v & 7) && !(v & 0x400000) && (antes & 0x400000)) mal(b, "la radio pierde la anchura de 20 MHz");
        }
        return; }
    }
    if (!viva(b, p)) { mal(b, "se escribe %x en %x de la pieza %s sin encenderla", v, d, LISTA[p].nombre); return; }
    if (p == COMUN || p == ENLACE) {
        if (n == 2) { uint32_t a = p == COMUN ? comun_lee(b, d & ~3) : enlace_lee(b, d & ~3); v = d & 2 ? (a & 0xffff) | v << 16 : (a & 0xffff0000) | (v & 0xffff); }
        if (p == COMUN) comun_escribe(b, d & ~3, v); else enlace_escribe(b, d & ~3, v);
    } else if (p == RADIO) radio_escribe(b, d, n, v);
}
static bool despierta(Bcm *b)
{
    if (b->averia == BCM_MUDA) return false;
    if ((b->patas & b->patas_salen & 0xc0) != 0x40 || ahora(b) < b->cristal) { mal(b, "se usa la tarjeta sin cristal o sin reloj"); return false; }
    return true;
}
static int cual(Bcm *b) { uint32_t k = (b->ventana - 0x18000000) >> 12; if (b->ventana < 0x18000000 || k >= PIEZAS) { mal(b, "la ventana (%08x) no da a ninguna pieza", b->ventana); return -1; } return k; }
uint32_t bcm_lee(Bcm *b, uint32_t d, int n)
{
    uint32_t todo = n == 4 ? ~0u : (1u << 8 * n) - 1; if (!despierta(b)) return todo; if (d & (n - 1)) mal(b, "lectura de %d en %x", n, d);
    bcm_tic(b);
    if (d >= 0x1000 && d < 0x2000) { if (n != 2) mal(b, "la calibracion se lee de dos en dos bytes, no de %d", n); d -= 0x1000; return d < 440 ? b->sprom[d / 2] : 0xffff; }
    if (d >= 0x1000) { mal(b, "lectura en %x", d); return todo; }
    int p = cual(b); return p < 0 ? todo : pieza_lee(b, p, d, n) & todo;
}
void bcm_escribe(Bcm *b, uint32_t d, int n, uint32_t v)
{
    if (!despierta(b)) return; if (d & (n - 1)) mal(b, "escritura de %d en %x", n, d); if (n == 1) mal(b, "escritura de un byte en %x", d);
    bcm_tic(b);
    if (d >= 0x1000) { mal(b, "escritura en %x%s", d, d < 0x2000 ? ": es la calibracion" : ""); return; }
    int p = cual(b); if (p >= 0) pieza_escribe(b, p, d, n, v);
    bcm_tic(b);
}
bool bcm_config(Bcm *b, int r, uint32_t *v, bool escribe)
{
    if (r != 0x80 && r != 0xb0 && r != 0xb4 && r != 0xb8) return false;
    if (b->averia == BCM_MUDA) { if (!escribe) *v = ~0u; return true; }
    if (escribe) { uint32_t antes = b->patas & b->patas_salen & 0xc0; if (r == 0x80) b->ventana = *v & ~0xfffu; if (r == 0xb4) b->patas = *v; if (r == 0xb8) b->patas_salen = *v; if ((b->patas & b->patas_salen & 0xc0) != antes) b->cristal = ahora(b) + 2000000; }
    else *v = r == 0x80 ? b->ventana : r == 0xb0 ? b->patas & b->patas_salen : r == 0xb4 ? b->patas : b->patas_salen;
    return true;
}

/* ---------- lo demas ---------- */
void bcm_enciende(Bcm *b)
{
    b->averia = 0; b->ventana = 0x18000000; b->patas = b->patas_salen = b->g.sin_cristal ? 0 : 0x40; b->cristal = 0; memset(b->p, 0, sizeof b->p);
    for (int i = 0; i < PIEZAS; i++) b->p[i].bajo = i == COMUN ? 0x10000 : 1;
    b->p[COMUN].limpia = b->p[ENLACE].limpia = true; b->p[ENLACE].bajo = 0x10000; memset(b->co, 0, sizeof b->co); memset(b->en, 0, sizeof b->en); memset(b->en_ind, 0, sizeof b->en_ind); memset(b->mdio, 0, sizeof b->mdio);
    b->en[0x800 / 4] = 0x0000; b->en_ind[0x204 / 4] = 0x10; b->mdio[0x1d][1] = 0x4a0c; radio_de_cero(b); phy_de_cero(b);
    if (b->g.usada) { b->p[RADIO].limpia = b->phy_reposo = true; b->p[RADIO].bajo = 0x20550000; b->p[RADIO].error = true; b->p[RADIO].ims = 0x20000; b->control = 0x84020501; b->rx[0].mando = 0x4d; b->rx[0].hi = 0x80000000; b->rx[0].lo = 0x2000; }
}
Bcm *bcm_nueva(const struct bcm_fuera *f, const struct bcm_gustos *g)
{
    Bcm *b = calloc(1, sizeof *b); b->f = *f; b->g = *g; b->azar = 0x9E3779B97F4A7C15ull; if (!b->g.enlace_rev) b->g.enlace_rev = 11; graba_sprom(b); bcm_enciende(b); return b;
}
void bcm_averia(Bcm *b, int c) { b->averia = c; }
void bcm_grados(Bcm *b, int g) { b->g.grados = g; }
unsigned bcm_males(Bcm *b) { return b->males; }
bool bcm_en_marcha(Bcm *b) { return b->anda && b->control & 1; }
void bcm_foto(Bcm *b, void (*di)(void *, const char *, uint32_t, uint32_t), void *x)
{
    di(x, "control", 0, b->control); di(x, "avisos pedidos", 0, b->avisos_cuales); for (int i = 0; i < 6; i++) di(x, "avisos de motor", i, b->mascara[i]);
    for (int i = 0; i < 0x100; i++) if (b->r32[i]) di(x, "r32", i * 4, b->r32[i]);
    for (int i = 0; i < 0x400; i++) if (b->r16[i]) di(x, "r16", i < 0x3f0 ? 0x400 + i * 2 : 0x3e0 + (i - 0x3f0) * 2, b->r16[i]);
    for (int i = 0; i < 0x1000; i++) di(x, "comun", i * 2, b->shm[i]);
    for (int i = 0; i < 64; i++) di(x, "cuentas", i, b->cuentas[i]);
    for (int i = 0; i < 100; i++) di(x, "claves", i, b->claves[i]);
    for (int i = 0; i < 0x4000; i += 4) { uint32_t v; memcpy(&v, b->plantilla + i, 4); if (v) di(x, "plantilla", i, v); }
    for (int i = 0; i < 24; i++) di(x, "filtro", i, b->filtro[i / 3][i % 3]);
    for (int i = 0; i < 6; i++) { di(x, "envio: mando", i, b->tx[i].mando); di(x, "llegada: mando", i, b->rx[i].mando); }
    for (int i = 0; i < 0x400; i++) if (b->co[i]) di(x, "lo comun", i * 4, b->co[i]);
    for (int i = 0; i < 8; i++) { di(x, "chip", i, b->chipctl[i]); di(x, "corriente", i, b->regctl[i]); } for (int i = 0; i < 32; i++) di(x, "reloj", i, b->pll[i]);
    for (int i = 0; i < 0x400; i++) { if (b->en[i]) di(x, "enlace", i * 4, b->en[i]); if (b->en_ind[i]) di(x, "enlace lejos", i * 4, b->en_ind[i]); } for (int i = 0; i < 1024; i++) if (b->mdio[i / 32][i % 32]) di(x, "bus pequeno", i, b->mdio[i / 32][i % 32]);
    for (int i = 0; i < PIEZAS; i++) { di(x, "encendido", i, b->p[i].bajo); di(x, "pieza avisa", i, b->p[i].vec); }
    for (int i = 0; i < 0x10000; i++) { if (b->phy[i]) di(x, "phy", i, b->phy[i]); } for (int i = 0; i < 0x10000; i++) if (b->rad[i]) di(x, "radio", i, b->rad[i]);
    for (int i = 0; i < 64; i++) for (int k = 0; k < 1024; k++) if (b->tab[i][k]) di(x, "tabla", i << 12 | k, b->tab[i][k]);
}
