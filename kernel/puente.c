/* Las estructuras que comparten el nucleo en C y el de Rust (rust/nucleo/c.rs) tienen que medir lo mismo en los dos lados.
   Si alguien cambia una en kernel.h, aqui falla la compilacion, y en c.rs hay las mismas comprobaciones */
#include "kernel.h"
#ifdef __x86_64__
#define EN(t, c, n) _Static_assert(__builtin_offsetof(t, c) == n, #t "." #c ": cambialo tambien en rust/nucleo/c.rs")
#define MIDE(t, n) _Static_assert(sizeof(t) == n, #t ": cambialo tambien en rust/nucleo/c.rs")
EN(task_t, name, 16); EN(task_t, proc, 48); EN(task_t, fx, 608); EN(task_t, evh, 4720); EN(task_t, cpu_ticks, 4736); EN(task_t, segs, 4764); EN(task_t, ceder, 4766); EN(task_t, lx, 4768); EN(task_t, ru, 4776); MIDE(task_t, 4824);
EN(proc_t, pid, 0); EN(proc_t, name, 4); EN(proc_t, cr3, 40); EN(proc_t, fds, 80); EN(proc_t, killed, 336); EN(proc_t, mem_pages, 1368); EN(proc_t, vr, 1400); EN(proc_t, lx, 2176); EN(proc_t, cpu_idos, 2184); EN(proc_t, fabrica, 2192); EN(proc_t, padre, 2196); MIDE(proc_t, 2200);
MIDE(regs_t, 176); MIDE(zproc_t, 56);
MIDE(mutex_t, 16); MIDE(inev_t, 20); MIDE(zevent_t, 32); MIDE(zwincfg_t, 32); MIDE(zwininfo_t, 112); MIDE(ztheme_t, 108);
EN(zwininfo_t, canvas, 32); EN(zwininfo_t, title, 40); EN(zwininfo_t, pid, 104); EN(zwincfg_t, title, 24);
EN(bootinfo_t, fb_addr, 8); EN(bootinfo_t, fb_bpp, 28); EN(bootinfo_t, fb_rgb, 104); EN(bootinfo_t, mmap, 32); EN(bootinfo_t, arena_phys, 88); EN(bootinfo_t, apple, 124); EN(bootinfo_t, t, 132); MIDE(bootinfo_t, 164); MIDE(mment_t, 24);
MIDE(pci_t, 36); EN(pci_t, bar, 12);
EN(blkdev_t, sectors, 24); EN(blkdev_t, read, 56); EN(blkdev_t, model, 76); EN(blkdev_t, lock, 120); EN(blkdev_t, flush, 160); EN(blkdev_t, ausente, 176); MIDE(blkdev_t, 216);
EN(netdev_t, priv, 16); EN(netdev_t, kind, 32); EN(netdev_t, gone, 72); MIDE(netdev_t, 112);
#endif
