#include "kernel.h"
#include "../user/lib/version.h"
bootinfo_t bi;

/* El reloj del equipo puede llevar la hora local (Windows) o la universal (Linux). rtc_min son los minutos que hay que sumarle para tener la
   local; los pone z_reloj (user/lib/zmisc.c) segun el ajuste de cada equipo y su zona */
static int rtc_min;
static i64 civ(i64 y, i64 m, i64 d) { y -= m <= 2; i64 e = (y >= 0 ? y : y - 399) / 400, ye = y - e * 400, dy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + d - 1; return e * 146097 + ye * 365 + ye / 4 - ye / 100 + dy - 719468; }
static void mueve(u32 *o, int mi) {
    if (!mi) return; i32 dia = civ(o[5], o[4], o[3]), t = o[2] * 60 + o[1] + mi; while (t < 0) { t += 1440; dia--; } while (t >= 1440) { t -= 1440; dia++; } o[2] = t / 60; o[1] = t % 60;
    i32 z = dia + 719468, e = z / 146097, de = z - e * 146097, ye = (de - de / 1460 + de / 36524 - de / 146096) / 365, dy = de - (365 * ye + ye / 4 - ye / 100), mp = (5 * dy + 2) / 153; o[3] = dy - (153 * mp + 2) / 5 + 1; o[4] = mp < 10 ? mp + 3 : mp - 9; o[5] = ye + e * 400 + (o[4] <= 2);
}
int rtc_desfase(int pon, int mi) { int v = rtc_min; if (pon && mi > -1600 && mi < 1600) rtc_min = mi; return v; }
void rtc_read(u32 *o) {
    static const u8 regs[6] = {0, 2, 4, 7, 8, 9}; u8 v[6], w[6];
    #define CM(r) (outb(0x70, r), inb(0x71))
    for (int t = 0; t < 100; t++) {
        while (CM(10) & 0x80);
        for (int i = 0; i < 6; i++) v[i] = CM(regs[i]);
        for (int i = 0; i < 6; i++) w[i] = CM(regs[i]);
        if (!memcmp(v, w, 6)) break;
    }
    u8 b = CM(11);
    for (int i = 0; i < 6; i++) {
        u8 x = v[i]; int pm = i == 2 && (x & 0x80); if (i == 2) x &= 0x7F;
        if (!(b & 4)) x = (x >> 4) * 10 + (x & 15);
        if (i == 2 && !(b & 2)) x = (x % 12) + (pm ? 12 : 0);
        o[i] = x;
    }
    o[5] += 2000; mueve(o, rtc_min);
}

void rtc_write(const u32 *t) {
    #define CW_(r, v) (outb(0x70, r), outb(0x71, v))
    u8 b = (outb(0x70, 11), inb(0x71)); u32 w[6]; memcpy(w, t, sizeof w); mueve(w, -rtc_min); u32 v[6] = {w[0], w[1], w[2], w[3], w[4], w[5] % 100}; static const u8 regs[6] = {0, 2, 4, 7, 8, 9};
    u64 f = irq_save(); CW_(11, b | 0x80);
    for (int i = 0; i < 6; i++) { u8 x = v[i]; if (!(b & 4)) x = (x / 10) << 4 | (x % 10); CW_(regs[i], x); }
    CW_(11, b & 0x7F); irq_restore(f);
}
/* Con UEFI, en que se ha ido el tiempo antes de llegar aqui. Lo primero cuenta desde que se encendio el equipo, con lo que se haya tardado en elegir el disco */
static void cargador(void) {
    if (bi.boot_mode != 2 || !bi.t[0] || tsc_khz < 1000) return;
    u64 r[4] = {0, bi.t[0], bi.t[1], bi.t[2]}, a[4] = {bi.t[0], bi.t[1], bi.t[2], bi.t[3]}; u32 ms[4]; for (int i = 0; i < 4; i++) ms[i] = a[i] > r[i] ? (a[i] - r[i]) / tsc_khz : 0;
    kprintf("cargador: empieza a los %u ms de encender, encuentra el sistema en %u ms, lo lee en %u ms (%u KB, %s) y sale en %u ms\n", ms[0], ms[1], ms[2], (u32)(bi.initrd_size >> 10), bi.leido == 3 ? "solo el nucleo: el USB del equipo es muy lento" : bi.leido == 1 ? "del disco" : "con el firmware", ms[3]);
}
#ifdef __x86_64__
/* El cargador solo ha traido el nucleo (boot/uefi.c, directamente): lo demas se lee aqui de la misma memoria, en cuanto el USB la encuentra */
static void espera_sistema(void) {
    u64 t0 = ticks, t1; int dicho = 0; file_t *f = 0; u8 *b = 0; u64 n = 0, va = 0; const char *mal = 0;
    for (;;) {
        wm_carga(0, 100, mal); if (vfs_hay("sys") && !vfs_open("/sys/ZUNZUN/INITRD.BIN", O_READ, &f)) {
            t1 = ticks; n = f->size; va = 0; b = n > 1 << 20 ? kmalloc(n) : 0; i64 r = b ? 1 : -1;
            while (b && va < n && (r = vfs_read(f, b + va, MIN(n - va, (u64)262144))) > 0) { va += r; wm_carga(va, n, 0); }
            vfs_close(f); if (b && va == n && !vfs_pon_rd(b, n)) break;
            kprintf("sistema: no se ha podido leer INITRD.BIN (%u de %u KB)\n", (u32)(va >> 10), (u32)(n >> 10)); if (b) kfree(b); mal = "INITRD.BIN"; msleep(1000); }
        if (!dicho && ticks - t0 > 40000) { dicho = 1; mal = mal ? mal : ""; kprintf("sistema: la memoria con la que se ha arrancado no aparece\n"); }
        msleep(50); }
    kprintf("sistema: leido con el USB propio en %u ms (%u KB), a los %u ms de empezar a esperar\n", (u32)(ticks - t1), (u32)(n >> 10), (u32)(ticks - t0)); }
#endif
void kmain(bootinfo_t *p) {
    serial_init();
    memcpy(&bi, p, sizeof bi);
    kprintf("\n%s arrancando (%s%s)\n", ZZ_SISTEMA, bi.boot_mode == 2 ? "UEFI" : "BIOS", sizeof(void *) == 4 ? ", 32 bits" : "");
    if (bi.magic != 0x31544F424F4E555AUL) panic("bootinfo no valido");
    cpu_init(); mm_init(); acpi_init(); timer_init(); cargador(); sched_init();
    __asm__("sti");
    kprintf("cpu: %s\n", cpu_brand);
#ifdef __x86_64__
    { extern void lx_init(void); lx_init(); }
#endif
    vfs_init(); pci_init(); input_init(); wm_init();
#ifdef __x86_64__
    mac_init();
#endif
    backlight_init();
    acpi_usb_interno();   /* antes de buscar aparatos USB: en los ThinkPad, la corriente de la camara y los de dentro */
#ifdef __x86_64__
    acpi_teclas();
#endif
    ata_init(); ahci_init(); nvme_init(); sdhci_init(); xhci_init(); ehci_init(); uhci_init();
#ifdef __x86_64__
    ohci_init();   /* los companeros de los EHCI de NVIDIA y AMD; en los MacBook de 2009 y 2010, el teclado y el panel */
#endif
    netdrv_init(); net_init(); snd_init();
#ifdef __x86_64__
    wifi_init();   /* espera en su propia tarea al programa de la tarjeta, que esta en la memoria USB */
    cpus_init();   /* los demas nucleos, cuando los aparatos ya estan listos */
    if (bi.leido == 3) espera_sistema();
#endif
    if (wm_ready()) {
        int r = proc_spawn("/rd/bin/desktop", "");
        if (r < 0) kprintf("no se pudo iniciar el escritorio: %d\n", r);
    }
    kprintf("[zz] sistema listo\n");
    for (;;) msleep(1000);
}
