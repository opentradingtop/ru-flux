#include "kernel.h"
#define UCHK(p, n) do { if (!user_ok((void *)(p), (n))) return E_INVAL; } while (0)
#define PATHW(var, uptr, w) char var[256]; if (user_str((const char *)(uptr), var, 256) < 0) return E_INVAL; { int pe_ = sess_path(var, (w)); if (pe_) return pe_; }
#define PATH(var, uptr) PATHW(var, uptr, 0)
/* portapapeles: texto o imagen ("ZIMG" + ancho + alto + pixeles), hasta 32 MB */
static u8 *clip; static u32 clip_n, clip_cap, clip_gen;   /* clip_gen: sube con cada cambio (el escritorio remoto lo vigila) */

typedef struct { u64 mem_total, mem_free, uptime_ms; u32 scr_w, scr_h, nproc, boot_mode; char cpu[49]; char pad[7]; u64 tsc_khz; int layout; u8 hwmac[6], pad2[2]; } zsys_t;
typedef struct { u8 bus, dev, fn, cls, sub, pif; u16 vendor, device; } zpci_t;
typedef struct { char name[16]; char model[41]; u64 sectors; u32 ssize; u32 removable; } zdisk_t;
typedef struct { char name[16]; u64 start, sectors; } zpart_t;

int fd_alloc(file_t *f) { proc_t *p = cur->proc; for (int i = 0; i < MAXFD; i++) if (!p->fds[i]) { p->fds[i] = f; return i; } return E_NOMEM; }
static file_t *getfd(u64 i) { return i < MAXFD ? cur->proc->fds[i] : 0; }
#define FD(v, n) file_t *v = getfd(n); if (!v) return E_BADF

u64 syscall_dispatch(regs_t *r) {
    SC_ARGS(r, a, b, c, d, e);
    if (SC_NUM(r) >= 95 && SC_NUM(r) <= 101 && sess_guest()) return E_ACCES; /* el invitado no accede a los discos en bruto */
    if (jaula() && !jaula_llamada(SC_NUM(r), a)) return E_ACCES;   /* una pagina web: solo lo suyo (jaula.c) */
    switch (SC_NUM(r)) {
    case 0: proc_exit((int)a);
    case 1: yield(); return 0;
    case 2: msleep(a); return 0;
    case 3: return ticks * 1000 / HZ;
    case 4: { UCHK(a, 24); rtc_read((u32 *)a); return 0; }
    case 5: { char p[256]; if (user_str((const char *)a, p, 256) < 0) return E_INVAL; if (!jaula()) { int e_ = sess_path(p, 0); if (e_) return e_; } if (!sess_spawn_ok(p)) return E_ACCES; char ar[1024] = ""; if (b && user_str((char *)b, ar, 1024) < 0) return E_INVAL; if (jaula() && !jaula_lanza(p, ar)) return E_ACCES; return proc_spawn(p, ar); }
    case 6: if (a == 1 && cur->proc->pid != 1) return E_ACCES; return proc_kill(a);
    case 7: { UCHK(a, b * sizeof(zproc_t)); return proc_list((zproc_t *)a, b); }
    case 8: { UCHK(a, sizeof(zsys_t)); zsys_t *s = (zsys_t *)a; zproc_t t[64];
        { extern u8 net_first_mac[6]; memcpy(s->hwmac, net_first_mac, 6); } s->mem_total = pmm_total_pages() * 4096; s->mem_free = pmm_free_pages() * 4096; s->uptime_ms = ticks * 1000 / HZ; s->scr_w = scr_w; s->scr_h = scr_h;
        s->nproc = proc_list(t, 64); s->boot_mode = bi.boot_mode; memcpy(s->cpu, cpu_brand, 49); s->tsc_khz = tsc_khz; s->layout = key_layout; return 0; }
    case 9: { proc_t *p = cur->proc; u64 o = p->brk; i64 inc = a; if (inc < 0 || o + inc > USER_BRK_MAX) return 0;
        for (int i = 0; i < p->nvr; i++) if (o + inc > p->vr[i].lo && o < p->vr[i].hi) return 0;   /* no pisar las zonas de z_vmem */
        p->brk = o + ALIGN(inc, 16); return o; }
    case 10: UCHK(b - 8, 8); return thread_create(a, b, c);
    case 11: UCHK(a, 1024); memcpy((void *)a, cur->proc->args, 1024); return 0;
    case 12: { char m[256]; if (user_str((char *)a, m, 256) < 0) return E_INVAL; kprintf("[%s] %s\n", cur->proc->name, m); return 0; }
    case 13: { UCHK(a, b); return dmesg_read((char *)a, b); }
    case 14: key_layout = a < 3 ? (int)a : 1; return 0;   /* 0 EE. UU., 1 Espana, 2 Alemania */
    case 15: { UCHK(a, b); u32 n = MIN(b, 32u << 20); if (n > clip_cap) { u8 *nb = kmalloc(n); if (!nb) return E_NOMEM; kfree(clip); clip = nb; clip_cap = n; } memcpy(clip, (void *)a, n); clip_n = n; clip_gen++; return n; }
    case 16: { if (!a) return clip_n; UCHK(a, b); u32 n = MIN(b, clip_n); if (n) memcpy((void *)a, clip, n); return n; } /* a = 0: tamano */

    case 20: { UCHK(a, sizeof(zwincfg_t)); zwincfg_t cf = *(zwincfg_t *)a; char t[64] = ""; if (cf.title && user_str((char *)cf.title, t, 64) < 0) return E_INVAL; return wm_create(&cf, t); }
    case 21: return wm_destroy(a);
    case 22: return wm_present(a, b, c, d, e);
    case 23: return wm_op(a, b, c, d);
    case 24: UCHK(b, sizeof(zwininfo_t)); return wm_info(a, (zwininfo_t *)b);
    case 25: UCHK(a, b * sizeof(zwininfo_t)); return wm_list((zwininfo_t *)a, b);
    case 26: UCHK(a, sizeof(zevent_t)); return ev_pop((zevent_t *)a, (i64)b);
    case 27: return wm_resize(a, b, c);
    case 28: { char t[64]; if (user_str((char *)b, t, 64) < 0) return E_INVAL; return wm_set_title(a, t); }

    case 40: { PATHW(p, a, b & (O_WRITE | O_CREATE | O_TRUNC | O_APPEND)); file_t *f; int x = vfs_open(p, b, &f); if (x) return x; x = fd_alloc(f); if (x < 0) vfs_close(f); return x; }
    case 41: { FD(f, a); cur->proc->fds[a] = 0; vfs_close(f); return 0; }
    case 42: { FD(f, a); UCHK(b, c); return vfs_read(f, (void *)b, c); }
    case 43: { FD(f, a); UCHK(b, c); return vfs_write(f, (void *)b, c); }
    case 44: { FD(f, a); return vfs_seek(f, b, c); }
    case 45: { PATH(p, a); UCHK(b, sizeof(zdirent_t)); return vfs_stat(p, (zdirent_t *)b); }
    case 46: { PATH(p, a); UCHK(c, sizeof(zdirent_t)); return vfs_readdir(p, b, (zdirent_t *)c); }
    case 47: { PATHW(p, a, 1); return vfs_mkdir(p); }
    case 48: { PATHW(p, a, 1); return vfs_unlink(p); }
    case 49: { PATHW(p, a, 1); PATHW(q, b, 1); return vfs_rename(p, q); }
    case 50: UCHK(a, b * sizeof(zmount_t)); return vfs_mounts((zmount_t *)a, b);
    case 51: vfs_sync(); blk_sync(); return 0;

    case 60: { file_t *f = sock_file(a); if (!f) return E_NOMEM; int x = fd_alloc(f); if (x < 0) sock_close(f); return x; }
    case 61: { FD(f, a); return sock_connect(f, b, c, d); }
    case 62: { FD(f, a); UCHK(b, c); return sock_send(f, (void *)b, c); }
    case 63: { FD(f, a); UCHK(b, c); return sock_recv(f, (void *)b, c, (int)d); }
    case 64: { char p[256]; if (user_str((const char *)a, p, 256) < 0) return E_INVAL; UCHK(b, 4); return net_dns(p, (u32 *)b); }
    case 65: return net_ping(a, b, c);
    case 66: UCHK(a, sizeof(znet_t)); return net_info((znet_t *)a);
    case 67: { FD(f, a); return sock_bind(f, b); }
    case 68: { FD(f, a); file_t *n; int x = sock_accept(f, (int)b, &n); if (x) return x; x = fd_alloc(n); if (x < 0) sock_close(n); return x; }
    case 69: { FD(f, a); UCHK(d, e); return sock_sendto(f, b, c, (void *)d, e); }
    case 70: { FD(f, a); UCHK(b, c); UCHK(e, 8); i64 r = sock_recv(f, (void *)b, c, (int)d); if (r >= 0) { u32 ip; u16 pt; sock_from(f, &ip, &pt); ((u32 *)e)[0] = ip; ((u32 *)e)[1] = pt; } return r; }
    case 71: { FD(f, a); UCHK(b, 8); if (!f->is_sock) return E_INVAL; u32 ip; u16 pt; sock_from(f, &ip, &pt); ((u32 *)b)[0] = ip; ((u32 *)b)[1] = pt; return 0; }   /* el otro extremo de una conexion */

    case 80: UCHK(a, b); if (c) { UCHK(c, 8); u64 q = *(u64 *)c; i64 r = snd_mix(&q, (void *)a, b, d); *(u64 *)c = q; return r; } return snd_write((void *)a, b);   /* con c: mezclado con lo que ya suena, desde esa posicion */
    case 81: UCHK(a, b); return snd_info((char *)a, b);
    case 82: if ((int)a > 0) ec_con_sonido(); return snd_volume((int)a);
    case 83: if ((int)a == 2) return snd_pending(b) + snd_ahead(); return (int)a == 1 ? snd_corta() : snd_space();   /* 1: callar ya */
    case 84: { if (!rec_hay()) return E_NOSYS; int g = guard_aparato('M'); return g ? g : rec_start(); }
    case 85: UCHK(a, b); return rec_read((void *)a, b);
    case 86: rec_stop(); return 0;
    case 87: { extern int rec_oyentes(void); if ((int)a == -1) return rec_oyentes(); if ((int)a == -2) { extern int rec_mudo(void); return rec_mudo(); } rec_gain(a); return 0; }   /* -1: cuantos estan escuchando ahora; -2: callar el microfono o devolverlo */

    case 93: return backlight_set(a);
    case 94: return backlight_get();
    case 95: case 96: { char n[16]; if (user_str((char *)a, n, 16) < 0) return E_INVAL; blkdev_t *k = blk_find(n); if (!k) return E_NOENT; if (c > 2048 || b + c > k->sectors) return E_INVAL; UCHK(d, c * k->ssize); return SC_NUM(r) == 95 ? blk_read(k, b, c, (void *)d) : blk_write(k, b, c, (void *)d); }
    case 97: { char n[16]; if (user_str((char *)a, n, 16) < 0) return E_INVAL; blkdev_t *k = blk_find(n); if (!k) return E_NOENT; vfs_sync(); blk_sync(); return blk_rescan(k); }
    case 98: { char n[16]; if (user_str((char *)a, n, 16) < 0) return E_INVAL; UCHK(b, c * sizeof(zpart_t)); blkdev_t *k = blk_find(n); if (!k) return E_NOENT; zpart_t *o = (zpart_t *)b; int m = 0; for (int i = 0; i < blk_count && m < (int)c; i++) { blkdev_t *p = blkdevs[i]; if (p && p->parent == k) { memcpy(o[m].name, p->name, 16); o[m].start = p->offset; o[m].sectors = p->sectors; m++; } } return m; }
    case 99: { char n[16]; if (user_str((char *)a, n, 16) < 0) return E_INVAL; return vfs_set_ro(n, b); }
    case 100: { char n[16]; if (user_str((char *)a, n, 16) < 0) return E_INVAL; blkdev_t *k = blk_find(n); return k ? blk_add_part(k, b, c) : E_NOENT; }
    case 101: { PATHW(p, a, 1); UCHK(c, 8); return vfs_contig(p, b, (u64 *)c); }
    case 102: UCHK(a, sizeof(ztheme_t)); wm_theme_get((ztheme_t *)a); return 0;
    case 103: UCHK(a, sizeof(ztheme_t)); wm_theme_set((ztheme_t *)a); return 0;
    case 104: if (!a) { extern int rtc_desfase(int, int); return rtc_desfase((int)b, (int)c); } UCHK(a, 24); rtc_write((u32 *)a); return 0;
    case 105: input_joy(a, (int)b, (int)c, 0x5A5A0001); return 0;
    case 107: { UCHK(a, b * 256); extern int usbprn_list(void *, int); return usbprn_list((void *)a, b); }
    case 110: { extern volatile u64 last_input, last_sound, last_view; extern i64 quieto_ms(volatile u64 *); if (a == 2) { last_view = ticks; return 0; }
        return quieto_ms(a == 1 ? &last_sound : a == 3 ? &last_view : &last_input); }   /* tiempo sin teclado ni raton (0), sin que suene nada (1) o sin video (3); 2: hay un video en marcha */
    case 112: { UCHK(a, b * 4); extern int wm_capture(u32 *, u64); return wm_capture((u32 *)a, b); }
    case 111: { extern int screen_power(int); return screen_power(a); }
    case 114: { if (a == 0) { char n[24]; if (user_str((char *)b, n, 24) < 0) return E_INVAL; if (cur->proc && cur->proc->pid != 1 && !guard_admin() && !guard_instala(n)) return E_ACCES; return guard_syscall(0, (u64)n, c); }
        if (a == 1) { UCHK(b, c * sizeof(zrule_t)); } else if (a == 2) { UCHK(b, c * sizeof(gl_t)); } else if (a == 3) { UCHK(b, sizeof(zask_t)); }
        if ((a == 4 || a == 5) && cur->proc && cur->proc->pid != 1 && !guard_admin()) return E_ACCES;   /* contestar y cambiar reglas: escritorio o Configuracion */
        return guard_syscall(a, b, c); }
    case 115: { char pw[200] = ""; if (b && user_str((char *)b, pw, 200) < 0) return E_INVAL; long r = crypt_syscall((int)a, pw); memset(pw, 0, sizeof pw); return r; }
    case 113: { int o[5]; int r = acpi_battery(o); if (r) return r; UCHK(a, sizeof o); memcpy((void *)a, o, sizeof o); return 0; }
    /* escritorio remoto: 0 puntero (x, y, forma), 1 tecla (HID, pulsada), 2 raton (x, y, botones, rueda), 3 copia del sonido
       (1 empezar, 0 parar), 4 leerla (PCM 48 kHz, 16 bits, estereo), 5 contador de cambios del portapapeles.
       Mover el raton, teclear y oir el equipo solo puede hacerlo el programa remoto y fuera de la sesion de invitado. */
    case 122: {
        if (a >= 1 && a <= 4 && (strcmp(cur->proc->name, "remoto") || sess_guest())) return E_ACCES;
        switch (a) {
        case 0: { UCHK(b, 12); extern void wm_cursor(i32 *); wm_cursor((i32 *)b); return 0; }
        case 1: if (b < 4 || b > 0xE7) return E_INVAL; input_key((u8)b, !!c); return 0;
        case 2: input_abs((int)MAX(0, MIN((i64)b, (i64)scr_w - 1)), (int)MAX(0, MIN((i64)c, (i64)scr_h - 1)), scr_w - 1, scr_h - 1, (int)(d & 7), (int)e); return 0;
        case 3: { extern int snd_monitor(int); return snd_monitor((int)b); }
        case 4: { UCHK(b, c); extern i64 snd_monitor_read(void *, u64); return snd_monitor_read((void *)b, c); }
        case 5: return clip_gen;
        }
        return E_INVAL; }
    case 121: { if ((a == 1 || a == 2) && cur->proc->pid != 1) return E_ACCES;   /* limite de carga y bateria simulada: solo el escritorio */
        if (a == 3) { char m[48]; acpi_bat_ctl(3, (long)m, 0); UCHK(b, 48); memcpy((void *)b, m, 48); return 0; } return acpi_bat_ctl(a, b, c); }
    case 109: { if (a >= 7 && a <= 11) return sess_cara(a, b, c, d); char pb[32] = "", pc[8] = ""; if (b && user_str((char *)b, pb, a == 13 || a == 15 ? 32 : 8) < 0) return E_INVAL; if (c && user_str((char *)c, pc, 8) < 0) return E_INVAL; return sess_syscall(a, b ? pb : 0, c ? pc : 0); }
    case 108: { UCHK(b, c); extern long usbprn_write(int, const void *, long); return usbprn_write(a, (const void *)b, c); }
    case 106: { char n[16]; if (user_str((char *)a, n, 16) < 0) return E_INVAL; return blk_eject(n); }
    /* clonador: 0 desmontar todas las particiones de un disco (sin retirarlo), 1 contador de escrituras del disco,
       2 congelar sus unidades (solo lectura tras escribir lo pendiente), 3 descongelarlas; 4 y 5, abajo */
    case 117: { if (sess_guest()) return E_ACCES; if ((a == 1 || a == 2) && c > 0) UCHK(b, c); extern long imux_sys(long, long, long, long); return imux_sys(a, b, c, d); }   /* usbmux del iPhone */
    case 116: { if (a == 4) { UCHK(b, 16); char m[16] = ""; long r = blk_espera_sys(0, m); memcpy((void *)b, m, 16); return r; } if (a == 5) return blk_espera_sys(1, 0);   /* un disco que se ha ido: cuanto se le espera todavia, y no esperarle mas */
        char n[16]; if (user_str((char *)b, n, 16) < 0) return E_INVAL; blkdev_t *k = blk_find(n); if (!k) return E_NOENT; while (k->parent) k = k->parent;
        if (a == 0) { vfs_sync(); blk_sync(); vfs_umount_dev(k); return 0; } if (a == 1) return (long)(k->wcount & (~0UL >> 2)); if (a == 2 || a == 3) return vfs_freeze(k, a == 2); return E_INVAL; }
    /* Nectar (programas de Windows): 118 reservar memoria en una direccion concreta; 119 bases FS/GS del hilo
       (0 poner FS, 1 poner GS, 2 leer FS, 3 leer GS) */
    case 118: return vmem_sys(a, b, c);
    case 125:   /* puertos serie por USB (rust/nucleo/usb/serie.rs): 0 lista, 1 abrir, 2 leer, 3 escribir, 4 cerrar, 5 velocidad */
#ifndef __x86_64__
        return E_NOSYS;
#else
        { extern long serie_sys(long, long, void *, long); if (sess_guest()) return E_ACCES; if (a == 0) { if (d < 1 || d > 64) return E_INVAL; UCHK(c, d * 112); } else if (a == 1) UCHK(c, 16); else if (a == 2 || a == 3) UCHK(c, d); return serie_sys(a, b, (void *)c, d); }
#endif
    case 127: { PATHW(p, a, 1); return acpi_guarda(p); }   /* tablas ACPI a un archivo, con el diagnostico */
    case 128: if (a >= 2) { if (a > 6 || (a == 6 && b > 255 ? 0 : a != 2 && a != 4 && cur->proc->pid != 1)) return E_ACCES; return ps2_panel((int)a - 2, b); }   /* panel tactil: 2 que hay, 3 gustos (solo el escritorio), 4 paquete de mentira (solo en maquina virtual), 5 gustos del teclado de Apple y 6 su luz (cambiarla, solo el escritorio) */
        return ps2_dedo(a != 0, cur->proc ? cur->proc->pid : 0);   /* panel tactil en "modo dedo" (para firmar): 1 si queda puesto */
    case 126:   /* camaras USB (rust/nucleo/usb/camara.rs): 0 lista, 1 encender, 2 ultima imagen, 3 apagar, 4 cuantas hay encendidas, 5 la de dentro
                   de un X220 o un E560 que no aparece (acpi_camara) */
#ifndef __x86_64__
        return E_NOSYS;
#else
        { extern long camara_sys(long, long, void *, long); if (a == 4) return camara_sys(4, 0, 0, 0); if (sess_guest()) return E_ACCES; if (a == 5) return acpi_camara(b); if (a == 0) { if (d < 1 || d > 4) return E_INVAL; UCHK(c, d * 380); } else if (a == 1) { UCHK(c, 28); int g = guard_aparato('C'); if (g) return g; } else if (a == 2) UCHK(c, d); return camara_sys(a, b, (void *)c, d); }
#endif
    case 129:   /* WiFi (rust/nucleo/wifi.rs): 0 estado (128 bytes en b), 1 redes (48 bytes cada una, c bytes en b), 2 buscar,
                   3 conectar (nombre en b; c = largo del nombre | largo de la contrasena << 8; contrasena en d), 4 desconectar,
                   5 olvidar (nombre en b, largo en c). El invitado puede mirar pero no cambiar nada */
#ifndef __x86_64__
        return E_NOSYS;
#else
        { extern long wifi_sys(long, long, long, long);
          if (a == 0) UCHK(b, 128);
          else if (a == 1) { if (c < 48 || c > 32 * 48) return E_INVAL; UCHK(b, c); }
          else if (a >= 3 && a <= 5) { if (sess_guest()) return E_ACCES; if (a != 4) { u64 n = c & 0xff, k = a == 3 ? (c >> 8) & 0xff : 0; if (n < 1 || n > 32 || k > 63) return E_INVAL; UCHK(b, n); if (k) UCHK(d, k); } }
          else if (a != 2) return E_INVAL;
          return wifi_sys(a, b, c, d); }
#endif
    case 130:   /* que frena al equipo (rust/nucleo/bus.rs): 0 lo medido (104 bytes en b), 1 lo que espera cada programa (24 bytes cada uno, c en total), 2 numeros de mentira (maquina virtual) */
#ifndef __x86_64__
        return E_NOSYS;
#else
        { extern long bus_sys(int, void *, u64); if (a == 0) UCHK(b, 104); else if (a == 1) { if (c > 65536) return E_INVAL; UCHK(b, c); } else if (a != 2) return E_INVAL; return bus_sys((int)a, a == 2 ? 0 : (void *)b, a == 2 ? b : c); }
#endif
#ifdef __x86_64__
    case 131: { extern void lx_random(void *, u64); if (b > 4096) return E_INVAL; UCHK(a, b); lx_random((void *)a, b); return 0; }   /* b bytes al azar en a */
#endif
#ifdef __x86_64__
    /* ventanas de dentro (los marcos de las apps web): 0 mandarle un suceso a la otra (zevent_t en b), 1 la imagen de la de dentro (c puntos en b) */
    case 132: { extern int wm_manda(int, const zevent_t *), wm_imagen(int, u32 *, u64); if (a == 0) { UCHK(c, sizeof(zevent_t)); zevent_t e = *(zevent_t *)c; return wm_manda((int)b, &e); } if (a != 1 || d > 4096 * 4096) return E_INVAL; UCHK(c, d * 4); return wm_imagen((int)b, (u32 *)c, d); }
#endif
#ifdef __x86_64__
    /* lector de huella (rust/nucleo/usb/huella.rs): 0 como esta (24 bytes en b), 1 empezar a usarlo, 2 las lineas de la ultima lectura (c bytes en b),
       3 dejarlo. Lo que ve el lector solo se le da al programa Huella que trae el sistema, y con el administrador */
    case 133: { extern long huella_sys(long, void *, u64); if (sess_guest()) return E_ACCES; if (a == 0) UCHK(b, 24); else { if (a > 3 || !sess_huella()) return E_ACCES; if (a == 2) UCHK(b, c); } return huella_sys(a, a == 0 || a == 2 ? (void *)b : 0, a == 2 ? c : 0); }
#endif
    case 120: thread_exit((int)a);   /* terminar solo este hilo */
#ifdef __x86_64__
    case 123: { extern long lx_native(u64, u64, u64); return lx_native(a, b, c); }   /* Polen (programas de Linux): kernel/polen/sys.c */
#endif
    case 124:   /* nucleos: 0 tiempo de trabajo de cada uno (b numeros en a), 1 usar solo a (0 todos), 2 cuantos se usan */
#ifndef __x86_64__
        return E_NOSYS;
#else
        if (a == 0) { if (c < 1 || c > 256) return E_INVAL; UCHK(b, c * 8); return cpus_info((u64 *)b, c); }
        if (a == 1) return sess_guest() ? E_ACCES : cpus_usa((int)b);
        return a == 2 ? cpus_activos() : E_INVAL;
#endif
    case 119:
#ifndef __x86_64__
        return E_NOSYS;
#else
        if (a == 2) return cur->fsb; if (a == 3) return cur->gsb;
        if (a > 1 || b >= USER_TOP) return E_INVAL;
        if (!cur->segs) { cur->segs = 1; __asm__ volatile("mov %%fs, %0" : "=r"(cur->fss)); __asm__ volatile("mov %%gs, %0" : "=r"(cur->gss)); }
        if (a == 0) { cur->fsb = b; wrmsr(0xC0000100, b); } else { cur->gsb = b; wrmsr(0xC0000101, b); }
        return 0;
#endif
    case 90: if (a == 1) acpi_reboot(); else acpi_poweroff(); return 0;
    case 91: { UCHK(a, b * sizeof(zpci_t)); zpci_t *o = (zpci_t *)a; int n = MIN((int)b, pci_count);
        for (int i = 0; i < n; i++) { pci_t *p = &pci_devs[i]; o[i] = (zpci_t){p->bus, p->dev, p->fn, p->cls, p->sub, p->pif, p->vendor, p->device}; } return n; }
    case 92: { UCHK(a, b * sizeof(zdisk_t)); zdisk_t *o = (zdisk_t *)a; int n = 0;
        for (int i = 0; i < blk_count && n < (int)b; i++) { blkdev_t *d2 = blkdevs[i]; if (!d2 || d2->parent) continue; memcpy(o[n].name, d2->name, 16); memcpy(o[n].model, d2->model, 41); o[n].sectors = d2->sectors; o[n].ssize = d2->ssize; o[n].removable = d2->removable; n++; } return n; }
    }
    return E_NOSYS;
}
