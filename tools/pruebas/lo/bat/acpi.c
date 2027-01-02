#include "kernel.h"
typedef struct PACKED { char sig[4]; u32 len; u8 rev, sum; char oem[6], tid[8]; u32 orev, cid, crev; } sdt_t;
static u32 pm1a, pm1b; static u16 slp_a, slp_b; static int have_s5; static u8 reset_val; static u64 reset_addr; static int reset_space = -1;
static u32 smi_cmd; static u8 acpi_en, acpi_dis; static u16 pm1a_ev, pm1b_ev, gpe0; static u8 pm1_n, gpe0_n; u32 acpi_pm_tmr;
const u8 *acpi_madt; u32 acpi_madt_n;   /* tabla de procesadores: la lee rust/nucleo/nucleos.rs */
static u8 *dsdt_p; static u32 dsdt_len; static u16 ec_cmd = 0x66, ec_dat = 0x62;
static sdt_t *otras[24]; static int n_otras;   /* SSDT y ECDT, para guardarlas con el diagnostico (acpi_guarda) */

static sdt_t *map_table(u64 pa) {
    sdt_t *h = ioremap(pa, 4096);
    if (h->len > 4096 && h->len < (16u << 20)) h = ioremap(pa, h->len);
    return h;
}
static u64 find_rsdp(void) {
    if (bi.rsdp) return bi.rsdp;
    u16 ebda = *(u16 *)P2V(0x40E);
    u64 ranges[2][2] = {{(u64)ebda << 4, ((u64)ebda << 4) + 1024}, {0xE0000, 0x100000}};
    for (int r = 0; r < 2; r++) for (u64 a = ranges[r][0]; a + 16 < ranges[r][1]; a += 16) if (!memcmp(P2V(a), "RSD PTR ", 8)) return a;
    return 0;
}
static void parse_fadt(u8 *f, u32 len) {
    acpi_pm_tmr = *(u32 *)(f + 76); pm1a = *(u32 *)(f + 64); pm1b = *(u32 *)(f + 68); smi_cmd = *(u32 *)(f + 48); acpi_en = f[52]; acpi_dis = f[53];
    pm1a_ev = *(u32 *)(f + 56); pm1b_ev = *(u32 *)(f + 60); pm1_n = f[88]; gpe0 = *(u32 *)(f + 80); gpe0_n = f[92];
    u64 dsdt = *(u32 *)(f + 40);
    if (len >= 148 && *(u64 *)(f + 140)) dsdt = *(u64 *)(f + 140);
    if (len >= 129 && (*(u32 *)(f + 112) & (1 << 10))) { reset_space = f[116]; reset_addr = *(u64 *)(f + 120); reset_val = f[128]; }
    if (!dsdt) return;
    sdt_t *d = map_table(dsdt); u8 *p = (u8 *)d; dsdt_p = p; dsdt_len = d->len;
    for (u32 i = 36; i + 16 < d->len; i++) {
        if (memcmp(p + i, "_S5_", 4)) continue;
        u8 *q = p + i + 4;
        if (*q != 0x12) continue;
        q++; q += ((*q >> 6) & 3) + 1; q++;
        if (*q == 0x0A) q++;
        slp_a = *q++ ; if (*q == 0x0A) q++;
        slp_b = *q; have_s5 = 1;
        break;
    }
}
void acpi_init(void) {
    u64 ra = find_rsdp();
    if (!ra) { kprintf("acpi: no encontrado\n"); return; }
    u8 *r = ioremap(ra, 64); u64 x = 0; int w = 4; u64 root = *(u32 *)(r + 16);
    if (r[15] >= 2 && (x = *(u64 *)(r + 24))) { root = x; w = 8; }
    sdt_t *t = map_table(root); int n = (t->len - 36) / w;
    for (int i = 0; i < n; i++) {
        u8 *e = (u8 *)t + 36 + i * w;
        u64 pa = w == 8 ? *(u64 *)e : *(u32 *)e;
        sdt_t *s = map_table(pa);
        if (!memcmp(s->sig, "FACP", 4)) parse_fadt((u8 *)s, s->len);
        if (!memcmp(s->sig, "APIC", 4) && !acpi_madt && s->len < 65536) { acpi_madt = (u8 *)s; acpi_madt_n = s->len; }
        if ((!memcmp(s->sig, "SSDT", 4) || !memcmp(s->sig, "ECDT", 4)) && n_otras < 24 && s->len < (1u << 20)) otras[n_otras++] = s;
        if (!memcmp(s->sig, "ECDT", 4) && s->len >= 60 && ((u8 *)s)[36] == 1 && ((u8 *)s)[48] == 1) { ec_cmd = *(u64 *)((u8 *)s + 40); ec_dat = *(u64 *)((u8 *)s + 52); }
    }
    kprintf("acpi: PM1a=%x S5=%d reset=%d\n", pm1a, have_s5, reset_space);
}
void acpi_poweroff(void) {
#ifdef __x86_64__
    wifi_apaga();
#endif
    vfs_sync(); blk_sync();
    __asm__("cli");
    if (have_s5 && pm1a) {
        if (smi_cmd && acpi_en && !(inw(pm1a) & 1)) { outb(smi_cmd, acpi_en); for (int i = 0; i < 300 && !(inw(pm1a) & 1); i++) mdelay_busy(10); }
        outw(pm1a, slp_a << 10 | 1 << 13);
        if (pm1b) outw(pm1b, slp_b << 10 | 1 << 13);
        mdelay_busy(2000);
    }
    outw(0x604, 0x2000); outw(0xB004, 0x2000);
    kprintf("no se pudo apagar: ya puedes cortar la corriente\n");
    for (;;) __asm__("hlt");
}
void acpi_reboot(void) {
#ifdef __x86_64__
    wifi_apaga();
#endif
    vfs_sync(); blk_sync();
    __asm__("cli");
    if (reset_space == 1) outb(reset_addr, reset_val);
    else if (reset_space == 0) { volatile u8 *p = ioremap(reset_addr, 1); *p = reset_val; }
    mdelay_busy(50);
    outb(0xCF9, 2); outb(0xCF9, 6); mdelay_busy(50);
    for (int i = 0; i < 1000 && (inb(0x64) & 2); i++) udelay(10);
    outb(0x64, 0xFE); mdelay_busy(50);
    struct PACKED { u16 l; u64 b; } z = {0, 0};
    __asm__("lidt %0; int3" : : "m"(z));
    for (;;) __asm__("hlt");
}

/* ===== Bateria =====
   Sin interprete de AML, la bateria se lee como hace el propio AML de los ThinkPad: del controlador empotrado (EC).
   Las posiciones no se escriben a mano: se sacan de las definiciones Field de la region EmbeddedControl del DSDT
   (nombres HB0S/HB0A estado, HIID pagina, SBRC/SBFC capacidad restante y total, HPAC cargador). Si el DSDT no
   tiene esos nombres (equipo que no es ThinkPad), no se muestra nada. */
typedef struct { char n[5]; u16 bit, bits; } ecf_t;
static ecf_t ECF[] = {{"HB0S"}, {"HB0A"}, {"HIID"}, {"SBRC"}, {"SBFC"}, {"HPAC"}, {"SBAC"}};
enum { F_HB0S, F_HB0A, F_HIID, F_SBRC, F_SBFC, F_HPAC, F_SBAC, NF };
static int bat_state = -1;   /* -1 sin mirar, 0 no hay, 1 hay */
static u32 pkglen(u8 **pp) { u8 *p = *pp; u8 b = *p++; int n = b >> 6; u32 l = n ? b & 15 : b & 63; for (int i = 0; i < n; i++) l |= (u32)*p++ << (4 + 8 * i); *pp = p; return l; }
static void nameseg_last(u8 **pp, char *o) {   /* NameString: deja en o el ultimo segmento de 4 letras */
    u8 *p = *pp; while (*p == '\\' || *p == '^') p++; int n = 1; if (*p == 0x2E) { n = 2; p++; } else if (*p == 0x2F) { p++; n = *p++; } else if (*p == 0) { o[0] = 0; *pp = p + 1; return; }
    for (int i = 0; i < n; i++) { memcpy(o, p, 4); p += 4; } o[4] = 0; *pp = p; }
static int ec_wait(int bit, int set) { for (int i = 0; i < 20000; i++) { u8 st = inb(ec_cmd); if (!!(st & bit) == set) return 0; udelay(5); } return -1; }
static int ec_rd(u8 a) { if (ec_wait(2, 0)) return -1; outb(ec_cmd, 0x80); if (ec_wait(2, 0)) return -1; outb(ec_dat, a); if (ec_wait(1, 1)) return -1; return inb(ec_dat); }
static int ec_wr(u8 a, u8 v) { if (ec_wait(2, 0)) return -1; outb(ec_cmd, 0x81); if (ec_wait(2, 0)) return -1; outb(ec_dat, a); if (ec_wait(2, 0)) return -1; outb(ec_dat, v); return ec_wait(2, 0); }
static void bat_scan(void) {
    bat_state = 0; if (!dsdt_p) return; char regs[16][5]; int nr = 0;
    for (u32 i = 36; i + 8 < dsdt_len && nr < 16; i++) if (dsdt_p[i] == 0x5B && dsdt_p[i + 1] == 0x80) {   /* OperationRegion */
        u8 *q = dsdt_p + i + 2; char n[5]; nameseg_last(&q, n); if (n[0] && *q == 0x03) memcpy(regs[nr++], n, 5); }
    if (!nr) return; int found = 0;
    for (u32 i = 36; i + 8 < dsdt_len; i++) if (dsdt_p[i] == 0x5B && dsdt_p[i + 1] == 0x81) {   /* Field */
        u8 *q = dsdt_p + i + 2, *st = q; u32 len = pkglen(&q); u8 *end = st + len; if (end > dsdt_p + dsdt_len) continue; char rn[5]; nameseg_last(&q, rn); int ec = 0;
        for (int r = 0; r < nr; r++) if (!memcmp(rn, regs[r], 4)) ec = 1; if (!ec) continue; q++;   /* flags */
        u32 bit = 0;
        while (q < end) { if (*q == 0x00) { q++; bit += pkglen(&q); } else if (*q == 0x01) q += 3; else if (*q == 0x03) q += 4; else if (*q == 0x02) break;
            else { char fn[5]; memcpy(fn, q, 4); fn[4] = 0; q += 4; u32 w = pkglen(&q);
                for (int f = 0; f < NF; f++) if (!ECF[f].bits && !memcmp(fn, ECF[f].n, 4)) { ECF[f].bit = bit; ECF[f].bits = w; found++; }
                bit += w; } } }
    if (ECF[F_HB0S].bits && ECF[F_HIID].bits && ECF[F_SBRC].bits && ECF[F_SBFC].bits) bat_state = 1;
    kprintf("bateria: %s (EC %x/%x, HB0S %d HIID %d SBRC %d SBFC %d HPAC %d)\n", bat_state ? "controlador ThinkPad" : "no se encontro", ec_cmd, ec_dat, ECF[F_HB0S].bit / 8, ECF[F_HIID].bit / 8, ECF[F_SBRC].bit / 8, ECF[F_SBFC].bit / 8, ECF[F_HPAC].bits ? ECF[F_HPAC].bit : -1); }
/* los ThinkPad tienen un silencio aparte, que pone la propia tecla (registro 0x30, bit 6): al volver a subir el volumen se quita */
void ec_con_sonido(void) { if (bat_state != 1) return; u64 f = irq_save(); int r = ec_rd(0x30), k = r > 0 && r != 0xFF && (r & 0x40) ? ec_wr(0x30, r & ~0x40) : 1; irq_restore(f); if (k < 1) kprintf("volumen: silencio del ThinkPad quitado (%x): %d\n", r, k); }
static int ec_field(int f) { ecf_t *e = &ECF[f]; if (!e->bits) return -1; u32 v = 0; int nb = (e->bit % 8 + e->bits + 7) / 8;
    for (int i = 0; i < nb && i < 4; i++) { int b = ec_rd(e->bit / 8 + i); if (b < 0) return -1; v |= (u32)b << (8 * i); } v >>= e->bit % 8; if (e->bits < 32) v &= (1u << e->bits) - 1; return (int)v; }
static int sim = -1, sim_ac, sim_lo, sim_hi = 100;   /* bateria simulada para las pruebas en QEMU (llamada 121, operacion 2) */
/* o[0] hay bateria, o[1] porcentaje, o[2] cargando, o[3] con cargador, o[4] descargando. Devuelve 0 o error */
int acpi_battery(int *o) {
    static u64 last; static int cache[5], ok;
    if (sim >= 0) { o[0] = 1; o[1] = sim; o[3] = sim_ac; o[2] = sim_ac && sim < sim_hi; o[4] = !sim_ac; return 0; }
#ifdef __x86_64__
    if (bi.apple) return mac_bateria(o) ? 0 : E_NOENT;
#endif
    if (bat_state < 0) bat_scan(); if (bat_state != 1) return E_NOENT;
    if (ok && ticks - last < 5 * HZ) { memcpy(o, cache, sizeof cache); return 0; }
    u64 f = irq_save(); int st = ec_field(F_HB0S), at = ECF[F_HB0A].bits ? ec_field(F_HB0A) : 1, ac = ECF[F_HPAC].bits ? ec_field(F_HPAC) : -1, rc = -1, fc = -1;
    if (st >= 0 && at > 0 && ec_wr(ECF[F_HIID].bit / 8, 0) == 0) { rc = ec_field(F_SBRC); fc = ec_field(F_SBFC); }
    irq_restore(f);
    static int fails; if (st < 0) { if (++fails >= 3) { bat_state = 0; kprintf("bateria: el controlador no responde\n"); } return E_IO; } fails = 0;
    cache[0] = at > 0 && rc >= 0 && fc > 0; cache[1] = cache[0] ? MIN(100, (int)((u64)rc * 100 / fc)) : 0; cache[2] = !!(st & 0x20); cache[4] = !!(st & 0x40);
    cache[3] = ac >= 0 ? ac : !cache[4]; last = ticks; ok = 1;
    static int lp = -1; if (cache[1] / 10 != lp) { lp = cache[1] / 10; kprintf("bateria: %d%% %s\n", cache[1], cache[2] ? "cargando" : cache[4] ? "descargando" : cache[3] ? "con cargador" : ""); }
    memcpy(o, cache, sizeof cache); return 0; }

/* ===== Aparatos USB de dentro de los ThinkPad (camara, Bluetooth, modem) =====
   No llevan corriente propia: se la da el controlador H8 (EC). Asi lo describe coreboot (src/ec/lenovo/h8), que la
   enciende en cada arranque: registro 0x3b bit 4, corriente de los USB de dentro; 0x3a bit 4 Bluetooth, bit 5 WiFi,
   bit 6 modem. Windows y Linux, ademas, ejecutan el AML del firmware, y Ru Flux no: en el X220 la camara no aparece.
   Aqui se enciende la corriente USB si esta apagada (los radios no se tocan), solo en el X220 (DSDT LENOVO TP-8D), y
   en todos los ThinkPad se apunta lo que ayude a saber que mas falta: el controlador entero, los nombres que le da el
   DSDT y, con el diagnostico, las tablas (acpi_guarda). Leer el controlador no cambia nada. */
static int es_thinkpad(void) { if (bat_state < 0) bat_scan(); return bat_state == 1 && dsdt_len >= 16 && !memcmp(dsdt_p + 10, "LENOVO", 6); }
static void ec_campos(void) {   /* "NOMBRE byte.bit/bits" de cada campo de la region EmbeddedControl */
    char regs[16][5]; int nr = 0, k = 0; char l[200]; int n = 0;
    for (u32 i = 36; i + 8 < dsdt_len && nr < 16; i++) if (dsdt_p[i] == 0x5B && dsdt_p[i + 1] == 0x80) { u8 *q = dsdt_p + i + 2; char nm[5]; nameseg_last(&q, nm); if (nm[0] && *q == 0x03) memcpy(regs[nr++], nm, 5); }
    for (u32 i = 36; i + 8 < dsdt_len; i++) if (dsdt_p[i] == 0x5B && dsdt_p[i + 1] == 0x81) {
        u8 *q = dsdt_p + i + 2, *st = q; u32 len = pkglen(&q); u8 *end = st + len; if (end > dsdt_p + dsdt_len) continue; char rn[5]; nameseg_last(&q, rn); int ec = 0;
        for (int r = 0; r < nr; r++) if (!memcmp(rn, regs[r], 4)) ec = 1; if (!ec) continue; q++; u32 bit = 0;
        while (q < end) { if (*q == 0x00) { q++; bit += pkglen(&q); } else if (*q == 0x01) q += 3; else if (*q == 0x03) q += 4; else if (*q == 0x02) break;
            else { char fn[5]; memcpy(fn, q, 4); fn[4] = 0; q += 4; u32 w = pkglen(&q);
                n += snprintf(l + n, sizeof l - n, " %s %x.%d/%d", fn, bit / 8, bit % 8, w); bit += w;
                if (++k % 10 == 0) { kprintf("ec campos%s\n", l); n = 0; } } } }
    if (n) kprintf("ec campos%s\n", l); }
/* Los puertos USB que el chipset (Intel serie 6) tiene desactivados: registro USBPDO, un bit por puerto (0-13), en la zona RCBA
   que dice el puente LPC (registro 0xF0). En el X220 la camara es el puerto 13 (toma 6 del concentrador de 00:1a.0, segun
   coreboot), el Bluetooth el 11 y el lector de huellas el 10. Si la BIOS ha dejado la camara desactivada pese a decir que esta
   activada, aqui se activa; los demas no se tocan. */
static void usb_chipset(pci_t *lpc) {
    u32 r = pci_read(lpc, 0xF0); if (!(r & 1)) { kprintf("usb chipset: sin RCBA (%x)\n", r); return; }
    volatile u8 *rc = ioremap(r & 0xFFFFC000, 0x4000); u32 pdo = R32(rc + 0x359C);
    kprintf("usb chipset: RCBA %x, puertos desactivados %x (camara %d, Bluetooth %d, huellas %d)\n", r & 0xFFFFC000, pdo, pdo >> 13 & 1, pdo >> 11 & 1, pdo >> 10 & 1);
    for (int o = 0x3500; o < 0x35B0; o += 0x20) kprintf("rcba %x: %08x %08x %08x %08x %08x %08x %08x %08x\n", o, R32(rc + o), R32(rc + o + 4), R32(rc + o + 8), R32(rc + o + 12), R32(rc + o + 16), R32(rc + o + 20), R32(rc + o + 24), R32(rc + o + 28));
    if ((pdo & 1 << 13) && !memcmp(dsdt_p + 16, "TP-8D", 5)) { R32(rc + 0x359C) = pdo & ~(1u << 13); kprintf("usb chipset: puerto de la camara activado (%x)\n", R32(rc + 0x359C)); } }
void acpi_usb_interno(void) {
    if (!es_thinkpad()) return;
    u64 f = irq_save(); int a = ec_rd(0x3a), b = ec_rd(0x3b), sci = pm1a ? inw(pm1a) & 1 : -1; irq_restore(f);
    kprintf("usb interno: EC 3a=%x (Bluetooth %d, WiFi %d, modem %d) 3b=%x (corriente USB %d), modo ACPI %d\n", a, a >> 4 & 1, a >> 5 & 1, a >> 6 & 1, b, b >> 4 & 1, sci);
    if (b >= 0 && !(b & 0x10) && !memcmp(dsdt_p + 16, "TP-8D", 5)) { f = irq_save(); int r = ec_wr(0x3b, b | 0x10), c = ec_rd(0x3b); irq_restore(f); kprintf("usb interno: corriente USB encendida (%d, 3b=%x)\n", r, c); }
    for (int i = 0; i < 256; i += 16) { u8 v[16]; int mal = 0; f = irq_save(); for (int j = 0; j < 16 && !mal; j++) { int x = ec_rd(i + j); v[j] = x; mal = x < 0; } irq_restore(f);
        if (mal) { kprintf("ec %02x: no contesta\n", i); break; }
        kprintf("ec %02x: %02x %02x %02x %02x %02x %02x %02x %02x  %02x %02x %02x %02x %02x %02x %02x %02x\n", i, v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12], v[13], v[14], v[15]); }
    ec_campos();
    /* y las patillas del chipset Intel (GPIO): uso, sentido y nivel de cada una, por si la corriente de algo depende de ellas */
    for (int i = 0; i < pci_count; i++) { pci_t *p = &pci_devs[i]; if (p->bus || p->dev != 0x1f || p->fn || p->vendor != 0x8086) continue;
        if ((p->device & 0xFF00) == 0x9D00) break;   /* Skylake: ni las patillas ni la zona RCBA estan ahi */
        u16 g = pci_read(p, 0x48) & 0xFF80; if (g)
        kprintf("gpio %x: uso %08x %08x %08x  entrada %08x %08x %08x  nivel %08x %08x %08x\n", g, inl(g), inl(g + 0x30), inl(g + 0x40), inl(g + 4), inl(g + 0x34), inl(g + 0x44), inl(g + 0xC), inl(g + 0x38), inl(g + 0x48));
        usb_chipset(p); break; }
    for (int i = 0; i < pci_count; i++) { pci_t *p = &pci_devs[i]; if (p->bus || p->vendor != 0x8086 || p->cls != 0x0C || p->sub != 3 || p->pif != 0x20) continue;
        u32 v[16]; for (int j = 0; j < 16; j++) v[j] = pci_read(p, 0x40 + j * 4);   /* configuracion propia de Intel de cada EHCI */
        kprintf("ehci %02x.%d: %08x %08x %08x %08x %08x %08x %08x %08x  %08x %08x %08x %08x %08x %08x %08x %08x\n", p->dev, p->fn, v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12], v[13], v[14], v[15]); } }
/* ===== La camara del X220 que no aparece =====
   En el X220 principal, la toma USB de la camara tiene corriente y nadie contesta; en otro X220 aparece sola. Dos cosas:
   1. (Tambien en el E560.) Preguntar a la BIOS si la tiene permitida (Security > I/O Port Access > Integrated Camera). Su DSDT dice como: la zona de
      memoria MNVS lleva la peticion (CMD, PAR0-3), se escribe 0xF5 en el puerto 0xB2 y contesta el firmware; es lo que hacen
      Windows y Linux (think-lmi) para leer los ajustes. Es solo leer: la orden 0x10 con PAR0 = 0 no cambia nada.
      Los sitios se buscan por su nombre en el DSDT, que cambia con cada version de la BIOS.
   2. Si el usuario lo pide (programa Camara), probar lo que hace Debian y Ru Flux no: quitar y dar corriente a su toma, cortar y
      dar la de todos los USB (EC 3b bit 4: en el DSDT es el interruptor PUBS de los dos controladores, que Linux maneja; se
      salta si hay un disco USB), y pasar un momento a modo ACPI. Siempre se vuelve al modo de antes: sin quien atienda los avisos, en modo ACPI no irian las
      teclas de brillo ni el boton de apagar. Todo queda en el registro. */
#if defined(__x86_64__) || defined(ZZ_PRUEBA)
static int es_x220(void) { return es_thinkpad() && !memcmp(dsdt_p + 16, "TP-8D", 5); }
static long campo(const char *region, const char *nombre) {   /* en que bit de su region esta un campo; -1 si no esta */
    for (u32 i = 36; i + 12 < dsdt_len; i++) if (dsdt_p[i] == 0x5B && dsdt_p[i + 1] == 0x81) {
        u8 *q = dsdt_p + i + 2, *st = q; u32 len = pkglen(&q); u8 *end = st + len; if (len < 8 || end > dsdt_p + dsdt_len) continue;
        char rn[5]; nameseg_last(&q, rn); if (memcmp(rn, region, 4)) continue; q++; u32 bit = 0;
        while (q < end) { if (*q == 0x00) { q++; bit += pkglen(&q); } else if (*q == 0x01) q += 3; else if (*q == 0x03) q += 4; else if (*q == 0x02) break;
            else { int es = !memcmp(q, nombre, 4); q += 4; u32 w = pkglen(&q); if (es) return bit; bit += w; } } }
    return -1; }
static u32 region_mem(const char *n, u32 *largo) {   /* direccion de una zona de memoria del DSDT: OperationRegion (n, SystemMemory, u32, u16) */
    for (u32 i = 36; i + 16 < dsdt_len; i++) { u8 *q = dsdt_p + i; if (q[0] == 0x5B && q[1] == 0x80 && !memcmp(q + 2, n, 4) && q[6] == 0 && q[7] == 0x0C && q[12] == 0x0B) { *largo = q[13] | q[14] << 8; return q[8] | q[9] << 8 | q[10] << 16 | (u32)q[11] << 24; } }
    return 0; }
static int ajuste_num(const char *nombre) {   /* que numero hace un ajuste en la lista ITEM del DSDT: un paquete de (tipo, "nombre") */
    for (u32 i = 36; i + 16 < dsdt_len; i++) if (!memcmp(dsdt_p + i, "\x08ITEM\x12", 6)) {
        u8 *q = dsdt_p + i + 6, *st = q; u8 *end = st + pkglen(&q); if (end > dsdt_p + dsdt_len) return -1; int n = strlen(nombre); q++;
        for (int k = 0; q + 4 < end && *q == 0x12; k++) { q++; u8 *a = q; u8 *fin = a + pkglen(&q); if (fin > end || fin <= q) return -1;
            for (u8 *t = q; t + n + 2 <= fin; t++) if (*t == 0x0D && !memcmp(t + 1, nombre, n + 1)) return k;
            q = fin; }
        return -1; }
    return -1; }
static int bios_ajuste(const char *nombre) {   /* lo que tiene puesto la BIOS: 0 desactivado, 1 activado; -1 no se sabe */
    static u8 *z; static int mal; static long cmd, err, par, item, val; int k; if (mal || (k = ajuste_num(nombre)) < 0) return -1;
    if (!z) { u32 n = 0, pa = region_mem("MNVS", &n); cmd = campo("MNVS", "CMD_"); err = campo("MNVS", "ERR_"); par = campo("MNVS", "PAR0"); item = campo("MNVS", "WITM"); val = campo("MNVS", "WSEL");
        if (!pa || smi_cmd != 0xB2 || cmd < 0 || err < 0 || par < 0 || item < 0 || val < 0 || (cmd | err | par | item | val) & 7 || par / 8 + 16 > n || err / 8 + 4 > n) { mal = 1; kprintf("bios: no se sabe preguntar por sus ajustes (%x, %x)\n", pa, smi_cmd); return -1; }
        z = ioremap(pa, n); cmd /= 8; err /= 8; par /= 8; item /= 8; val /= 8; }
    /* se pregunta por la posicion k; si la BIOS las cuenta de otra manera (lo dice WITM), se recorren hasta dar con el ajuste */
    int bien = 0; for (int p = -1; p < 160 && !bien; p++) {
        u32 v[4] = {0, p < 0 ? k : p, 0, 0}, e = 0, r; z[cmd] = 0x10; memcpy(z + par, v, 16); outb(0xB2, 0xF5);
        for (int i = 0; i < 20; i++) { memcpy(&e, z + err, 4); if (e != 1) break; msleep(100); outb(0xB2, 0xF5); }
        memcpy(&r, z + par, 4); if (e == 1) { kprintf("bios: %s: no contesta\n", nombre); return -1; }
        if (r) { if (p >= 0) break; continue; } bien = z[item] == k; }
    if (!bien) { kprintf("bios: %s: no da ese ajuste\n", nombre); return -1; }
    kprintf("bios: %s: %s\n", nombre, z[val] == 1 ? "activado" : z[val] == 0 ? "desactivado" : "?"); return z[val] > 1 ? -1 : z[val]; }
int camara_cuantas(void); void usb_toma_camara(void);   /* rust/nucleo/usb */
static volatile int cam_bios = -2, cam_busca;   /* -2: sin preguntar; busqueda: 0 no se ha hecho, 1 en marcha, 2 hecha */
static int cam_espera(int ms) { for (; ms > 0 && !camara_cuantas(); ms -= 100) msleep(100); return camara_cuantas(); }
static int modo_acpi(int si) { if (!!(inw(pm1a) & 1) == si) return 1; outb(smi_cmd, si ? acpi_en : acpi_dis); for (int i = 0; i < 300 && !!(inw(pm1a) & 1) != si; i++) msleep(10); return !!(inw(pm1a) & 1) == si; }
static void cam_ec(const char *cuando) { u64 f = irq_save(); int a = ec_rd(0x3a), b = ec_rd(0x3b); irq_restore(f); kprintf("camara: %s: EC 3a=%x 3b=%x, modo ACPI %d\n", cuando, a, b, inw(pm1a) & 1); }
static int disco_usb(void) { for (int i = 0; i < blk_count; i++) if (blkdevs[i] && !strncmp(blkdevs[i]->name, "usb", 3)) return 1; return 0; }
static int cam_corriente(void) {   /* 1 si se ha cortado y dado la corriente de los USB. Se insiste en volver a darla */
    if (disco_usb()) { kprintf("camara: hay un disco USB: no se corta la corriente de los USB\n"); return 0; }
    u64 f = irq_save(); int b = ec_rd(0x3b), r = b < 0 ? -1 : ec_wr(0x3b, b & ~0x10); irq_restore(f); if (b < 0) return 0; if (!r) msleep(1000);
    for (int i = 0; i < 5; i++) { f = irq_save(); int e = ec_wr(0x3b, b | 0x10), c = ec_rd(0x3b); irq_restore(f); if (!e && c >= 0 && c & 0x10) return !r; msleep(200); }
    kprintf("camara: la corriente de los USB NO vuelve (vuelve al reiniciar)\n"); return 0; }
static void cam_prueba(void *x) { (void)x;
    kprintf("camara: se busca la de dentro del X220 (la BIOS dice %s)\n", cam_bios == 1 ? "activada" : cam_bios == 0 ? "desactivada" : "que no se sabe"); cam_ec("antes");
    usb_toma_camara(); int hay = cam_espera(4000); kprintf("camara: al quitar y dar corriente a su toma: %s\n", hay ? "APARECE" : "nada");
    if (!hay && cam_corriente()) { hay = cam_espera(6000); cam_ec("tras cortar la corriente de los USB"); kprintf("camara: al cortar y dar la corriente de los USB: %s\n", hay ? "APARECE" : "nada"); }
    if (!hay && smi_cmd && acpi_en && acpi_dis && pm1a && pm1a_ev && pm1_n >= 4 && !(inw(pm1a) & 1)) {
        /* sin avisos: nadie los atiende */
        u16 ea = inw(pm1a_ev + pm1_n / 2), eb = pm1b_ev ? inw(pm1b_ev + pm1_n / 2) : 0; u8 g[16]; int ng = gpe0 ? MIN(gpe0_n / 2, 16) : 0;
        outw(pm1a_ev + pm1_n / 2, 0); if (pm1b_ev) outw(pm1b_ev + pm1_n / 2, 0); for (int i = 0; i < ng; i++) { g[i] = inb(gpe0 + gpe0_n / 2 + i); outb(gpe0 + gpe0_n / 2 + i, 0); }
        int r = modo_acpi(1); cam_ec(r ? "en modo ACPI" : "no entra en modo ACPI"); hay = cam_espera(3000); if (!hay) { usb_toma_camara(); hay = cam_espera(4000); }
        kprintf("camara: en modo ACPI: %s\n", hay ? "APARECE" : "nada");
        r = modo_acpi(0); outw(pm1a_ev + pm1_n / 2, ea); if (pm1b_ev) outw(pm1b_ev + pm1_n / 2, eb); for (int i = 0; i < ng; i++) outb(gpe0 + gpe0_n / 2 + i, g[i]);
        cam_ec(r ? "otra vez como antes" : "NO vuelve al modo de antes (vuelve al reiniciar)"); if (hay) { msleep(3000); kprintf("camara: fuera del modo ACPI %s\n", camara_cuantas() ? "sigue" : "se va"); } }
    cam_busca = 2; kprintf("camara: busqueda terminada: %s\n", camara_cuantas() ? "aparece" : "no aparece"); }
/* Llamada 126, operacion 5. a = 1: buscarla. Bits: 0 es un X220 sin camara a la vista, 1 la BIOS la tiene desactivada, 2 la tiene
   activada, 3 se esta buscando, 4 ya se ha buscado y no aparece */
static int es_e560(void) { return es_thinkpad() && !memcmp(dsdt_p + 16, "TP-R00", 6); }
int acpi_camara(int a) {
    if ((!es_x220() && !es_e560()) || camara_cuantas()) return 0;
    static volatile int turno; if (cam_bios == -2 && !__sync_lock_test_and_set(&turno, 1)) cam_bios = bios_ajuste("IntegratedCameraAccess");
    if (!es_x220()) return cam_bios == 0 ? 3 : 0;   /* lo de buscarla es de aquel equipo; aqui solo se dice si la BIOS la tiene desactivada */
    if (a == 1 && cam_bios != -2 && __sync_bool_compare_and_swap(&cam_busca, cam_busca == 2 ? 2 : 0, 1) && !kthread("camara", cam_prueba, 0)) cam_busca = 0;
    return 1 | (cam_bios == 0 ? 2 : 0) | (cam_bios == 1 ? 4 : 0) | (cam_busca == 1 ? 8 : 0) | (cam_busca == 2 ? 16 : 0); }
#endif
/* El DSDT, las SSDT y la ECDT seguidas, cada una con su cabecera (firma y largo): para leerlas en otro equipo */
long acpi_guarda(const char *ruta) {
    if (!dsdt_p) return E_NOENT; file_t *fl; u8 ya[36];
    if (!vfs_open(ruta, O_READ, &fl)) { i64 n = vfs_read(fl, ya, 36); vfs_close(fl); if (n == 36 && !memcmp(ya, dsdt_p, 36)) return 0; }   /* ya estan las de este equipo; la memoria puede venir de otro */
    int e = vfs_open(ruta, O_WRITE | O_CREATE | O_TRUNC, &fl); if (e) return e;
    i64 w = vfs_write(fl, dsdt_p, dsdt_len), t = w; for (int i = 0; i < n_otras && w > 0; i++) { w = vfs_write(fl, otras[i], otras[i]->len); t += w; }
    vfs_close(fl); vfs_sync(); return w < 0 ? w : t; }

/* ===== Limite de carga (proteger la bateria) =====
   El controlador H8 de los ThinkPad guarda dos umbrales: por debajo del de inicio empieza a cargar y al llegar al de
   parada deja de cargar. Los aplica el propio controlador, asi que se respetan tambien con el equipo apagado (hasta que
   se quita la bateria). En el X220 estan en el EC: el bit 2 del registro 0x03 elige cual se lee o escribe (0 inicio,
   1 parada) y el registro 0x24 lleva el porcentaje en los bits 0-6, con el bit 7 puesto al escribir (0 = el de fabrica; la parada de fabrica es el 100 %, y para
   "maxima autonomia" se vuelve a escribir 0, que es lo que el X220 trae de serie).
   Asi lo describe coreboot para este controlador (ticket 38, comprobado en un X220). Otros modelos lo tienen en otro
   sitio o no lo tienen: solo se toca en los modelos comprobados, que se reconocen por el DSDT (LENOVO TP-8D, la BIOS
   8DET del X220) o por la tabla SMBIOS (version "ThinkPad X220"). */
#define EC_THR_SEL 0x03
#define EC_THR_VAL 0x24
static int thr_state = -1;   /* -1 sin mirar, 0 este equipo no deja, 1 si */
static char bat_model[48];
static int smb_str(u8 *t, u8 *end, int idx, char *o, int cap) {   /* cadena numero idx (desde 1) tras la parte fija */
    u8 *p = t + t[1]; o[0] = 0; if (!idx) return -1;
    for (int k = 1; p < end && *p; k++) { int n = 0; while (p + n < end && p[n]) n++; if (k == idx) { int m = MIN(n, cap - 1); memcpy(o, p, m); o[m] = 0; while (m && o[m - 1] == ' ') o[--m] = 0; return 0; } p += n + 1; }
    return -1; }
/* SMBIOS: el punto de entrada (_SM_ o _SM3_) lo dice el cargador con UEFI; si no, esta en 0xF0000-0xFFFFF */
static void smbios_model(char *o, int cap) {
    o[0] = 0; u64 tab = 0; u32 len = 0;
    for (u64 a = bi.smbios ? 0xEFFF0 : 0xF0000; a < 0x100000 && !tab; a += 16) { u8 *e = a < 0xF0000 ? ioremap(bi.smbios, 32) : P2V(a);
        if (!memcmp(e, "_SM3_", 5) && e[6] >= 24 && e[6] <= 32) { u8 sum = 0; for (int i = 0; i < e[6]; i++) sum += e[i]; if (!sum) { tab = *(u64 *)(e + 16); len = *(u32 *)(e + 12); } }
        else if (!memcmp(e, "_SM_", 4) && e[5] >= 31 && e[5] <= 32 && !memcmp(e + 16, "_DMI_", 5)) { u8 sum = 0; for (int i = 0; i < e[5]; i++) sum += e[i]; if (!sum) { tab = *(u32 *)(e + 24); len = *(u16 *)(e + 22); } } }
    if (!tab || !len || len > (1u << 20)) return;
    u8 *t = ioremap(tab, len), *end = t + len; char man[24] = "", ver[48] = "";
    while (t + 4 <= end && t[1] >= 4) { u8 *nx = t + t[1]; while (nx + 1 < end && (nx[0] || nx[1])) nx++; nx += 2;
        if (t[0] == 1 && t[1] >= 8) { smb_str(t, end, t[4], man, 24); smb_str(t, end, t[strncmp(man, "Apple", 5) ? 6 : 5], ver, 48); if (!strncmp(man, "Apple", 5)) man[0] = 0; break; }
        if (t[0] == 127) break; t = nx; }
    if (ver[0]) snprintf(o, cap, "%s%s%s", strncmp(ver, "ThinkPad", 8) && man[0] ? man : "", strncmp(ver, "ThinkPad", 8) && man[0] ? " " : "", ver); }
static int has_sub(const char *h, const char *n) { int l = strlen(n); for (; *h; h++) if (!strncmp(h, n, l)) return 1; return 0; }
static void thr_scan(void) {
    thr_state = 0; if (bat_state < 0) bat_scan(); char oem[7] = "", tid[9] = "";
    if (dsdt_p && dsdt_len >= 36) { memcpy(oem, dsdt_p + 10, 6); memcpy(tid, dsdt_p + 16, 8); for (int i = 7; i >= 0 && (tid[i] == ' ' || !tid[i]); i--) tid[i] = 0; for (int i = 5; i >= 0 && (oem[i] == ' ' || !oem[i]); i--) oem[i] = 0; }
    smbios_model(bat_model, sizeof bat_model);
    int x220 = (!memcmp(oem, "LENOVO", 6) && !memcmp(tid, "TP-8D", 5)) || has_sub(bat_model, "X220");
    if (!bat_model[0] && oem[0]) snprintf(bat_model, sizeof bat_model, "%s %s", oem, tid);
    if (bat_state == 1 && x220) { u64 f = irq_save(); int r = ec_rd(EC_THR_SEL); irq_restore(f); thr_state = r >= 0; }
    kprintf("bateria: modelo \"%s\" (DSDT %s %s): limite de carga %s\n", bat_model, oem, tid, thr_state ? "por el controlador" : "no disponible"); }
static int thr_get(int which) {   /* 0 inicio, 1 parada; -1 si el EC no contesta */
    int r = ec_rd(EC_THR_SEL); if (r < 0 || ec_wr(EC_THR_SEL, which ? r | 4 : r & ~4)) return -1; udelay(1000); int v = ec_rd(EC_THR_VAL); return v < 0 ? -1 : which && !(v & 0x7F) ? 100 : v & 0x7F; }   /* parada 0 = la de fabrica: hasta el 100 % */
static int thr_set(int which, int pct) {
    int r = ec_rd(EC_THR_SEL); if (r < 0 || ec_wr(EC_THR_SEL, which ? r | 4 : r & ~4)) return -1; udelay(1000); if (which && pct >= 100) pct = 0; return ec_wr(EC_THR_VAL, (pct & 0x7F) | 0x80); }   /* 100 % = volver a la de fabrica */
#ifdef __x86_64__
/* ===== Teclas especiales de los ThinkPad =====
   En el E560 el brillo y las demas de F4 a F12 no las atiende la BIOS: el controlador levanta un aviso (bit 5 de su estado) y espera
   a que se le pregunte cual (orden 0x84). Que tecla es cada numero lo dice el DSDT (rust/entrada/thinkpad.rs). Solo en los modelos de
   la lista: en los X220 las atiende el firmware y no hay que quitarselas. */
int thinkpad_avisos(const u8 *tabla, u32 n, u16 *en); int thinkpad_tecla(u16 codigo); void input_key(u8, int);
static u16 avisos[256];
static int ec_aviso(void) { if (ec_wait(2, 0)) return -1; outb(ec_cmd, 0x84); return ec_wait(1, 1) ? -1 : inb(ec_dat); }
/* En el modo de antes, los avisos del controlador se los queda la BIOS, y no llega ninguno (visto en el E560). En modo ACPI los deja para el
   sistema. Se entra sin pedir interrupciones, porque aqui se pregunta; y el boton de encender, que en este modo tampoco atiende la BIOS, se
   mira tambien aqui (bit 8 del estado) y se avisa como una tecla mas. */
static int modo_acpi(int si);
static int teclas_modo(void) {
    if (!smi_cmd || !acpi_en || !pm1a || !pm1a_ev || pm1_n < 4) return 0; if (inw(pm1a) & 1) return 1;
    outw(pm1a_ev + pm1_n / 2, 0); if (pm1b_ev) outw(pm1b_ev + pm1_n / 2, 0); for (int i = 0; gpe0 && i < gpe0_n / 2; i++) outb(gpe0 + gpe0_n / 2 + i, 0);
    int r = modo_acpi(1); if (!r) return 0;
    outw(pm1a_ev + pm1_n / 2, 0); if (pm1b_ev) outw(pm1b_ev + pm1_n / 2, 0); for (int i = 0; gpe0 && i < gpe0_n / 2; i++) outb(gpe0 + gpe0_n / 2 + i, 0);
    outw(pm1a_ev, 1 << 8); return 1; }
static void teclas_hilo(void *x) { (void)x; static u8 visto[256]; int fallos = 0, modo = teclas_modo(); kprintf("teclas: modo ACPI %d\n", modo);
    for (;;) { msleep(30); if (modo && inw(pm1a_ev) & 1 << 8) { outw(pm1a_ev, 1 << 8); kprintf("teclas: boton de encender\n"); input_key(0xC4, 1); input_key(0xC4, 0); }
        if (fallos >= 20 || !(inb(ec_cmd) & 0x20)) continue;
        u64 f = irq_save(); int q = ec_aviso(); irq_restore(f);
        if (q < 0) { if (++fallos == 20) kprintf("teclas: el controlador no dice que avisa\n"); continue; }
        fallos = 0; if (!q) continue; int t = thinkpad_tecla(avisos[q]);
        if (visto[q] < 2) { visto[q]++; kprintf("teclas: aviso %02x del controlador, codigo %x, tecla %x\n", q, avisos[q], t); }
        if (t) { input_key(t, 1); input_key(t, 0); } } }
void acpi_teclas(void) {
    if (!es_thinkpad()) return; if (thr_state < 0) thr_scan(); if (!has_sub(bat_model, "E560")) return;
    int n = thinkpad_avisos(dsdt_p, dsdt_len, avisos); for (int i = 0; i < n_otras; i++) n += thinkpad_avisos((u8 *)otras[i], otras[i]->len, avisos);
    kprintf("teclas: %d del controlador segun el DSDT, modo ACPI %d:", n, pm1a ? inw(pm1a) & 1 : -1); for (int i = 0; i < 256; i++) if (avisos[i]) kprintf(" %02x=%x", i, avisos[i]); kprintf("\n");
    kthread("teclas", teclas_hilo, 0); }
#endif
/* llamada 121. op 0: estado = 1 hay bateria, 2 se puede limitar la carga, 4 simulada; bits 8-15 umbral de inicio y
   16-23 de parada (255 si no se sabe). op 1: umbrales a (inicio) y b (parada), 0-100. op 2: simular la bateria
   (a = porcentaje o -1 para dejarlo, b = cargador). op 3: nombre del modelo en a (48 bytes) */
long acpi_bat_ctl(int op, long a, long b) {
    if (thr_state < 0) thr_scan();
    if (op == 0) {
        if (sim >= 0) return 1 | 2 | 4 | sim_lo << 8 | sim_hi << 16;
        int hay[5] = {0}, st = (bat_state == 1 || (bi.apple && !acpi_battery(hay) && hay[0])) | (thr_state == 1) << 1, lo = 255, hi = 255;
        if (thr_state == 1) { u64 f = irq_save(); lo = thr_get(0); hi = thr_get(1); irq_restore(f); if (lo < 0) lo = 255; if (hi < 0) hi = 255; }
        return st | lo << 8 | hi << 16; }
    if (op == 1) {
        if (a < 0 || a > 100 || b < 1 || b > 100 || (a && a >= b)) return E_INVAL;
        if (sim >= 0) { sim_lo = a; sim_hi = b; kprintf("bateria: limite de carga %ld-%ld %% (simulado)\n", a, b); return 0; }
        if (thr_state != 1) return E_NOSYS;
        u64 f = irq_save(); int lo = thr_get(0), hi = thr_get(1), e = 0;
        if (lo != a) e |= thr_set(0, a); if (hi != b) e |= thr_set(1, b); int lo2 = thr_get(0), hi2 = thr_get(1); irq_restore(f);
        int ok = !e && lo2 == a && hi2 == b;
        kprintf("bateria: limite de carga %ld-%ld %% (antes %d-%d, ahora %d-%d)%s\n", a, b, lo, hi, lo2, hi2, ok ? " comprobado" : " NO SE APLICO: el controlador no lo acepta");
        if (!ok) thr_state = 0;   /* no decir que se puede limitar si no se ha podido */
        return ok ? 0 : E_IO; }
    if (op == 2) { sim = a < 0 ? -1 : MIN(a, 100); sim_ac = !!b; if (a >= 0) kprintf("bateria: simulada %ld %% %s\n", a, b ? "con cargador" : "sin cargador"); return 0; }
    if (op == 3) { strncpy0((char *)a, bat_model, 48); return 0; }
    return E_INVAL; }
