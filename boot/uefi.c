/* Ru Flux - cargador UEFI (\EFI\BOOT\BOOTX64.EFI). Vale para PC y para los Mac de 2009 a 2015, que llevan EFI 1.10 */
typedef unsigned char u8; typedef unsigned short u16; typedef unsigned int u32;
typedef unsigned long long u64; typedef u64 UINTN; typedef u64 STATUS;
typedef void *HANDLE;
typedef struct { u32 a; u16 b, c; u8 d[8]; } GUID;
typedef struct { u64 sig; u32 rev, size, crc, res; } HDR;

typedef struct { u32 type, pad; u64 phys, virt, pages, attr; } MEMDESC;

typedef struct {
    HDR h;
    void *raise, *restore;
    STATUS (*AllocatePages)(u32 type, u32 memtype, UINTN pages, u64 *addr);
    STATUS (*FreePages)(u64, UINTN);
    STATUS (*GetMemoryMap)(UINTN *size, void *map, UINTN *key, UINTN *dsize, u32 *dver);
    STATUS (*AllocatePool)(u32, UINTN, void **);
    void *FreePool, *ev[6], *pif[3];
    STATUS (*HandleProtocol)(HANDLE, GUID *, void **);
    void *res, *rpn, *lh;
    void *ih, *ict;
    void *load, *start, *exit, *unload;
    STATUS (*ExitBootServices)(HANDLE, UINTN);
    void *mono; STATUS (*Stall)(UINTN us);
    STATUS (*SetWatchdogTimer)(UINTN, u64, UINTN, void *);
    STATUS (*ConnectController)(HANDLE, HANDLE *, void *, u8 todo);
    void *dc, *op, *cp, *ope, *pph;
    STATUS (*LocateHandleBuffer)(u32 como, GUID *, void *, UINTN *n, HANDLE **);
    STATUS (*LocateProtocol)(GUID *, void *, void **);
} BOOTSVC;

typedef struct { GUID guid; void *table; } CFGTAB;
typedef struct {
    void *pad; void *Reset; STATUS (*OutputString)(void *, u16 *);
} CONOUT;
typedef struct { void *Reset; STATUS (*ReadKey)(void *, u16 *); } CONIN;
typedef struct {
    HDR h; u16 *vendor; u32 rev; HANDLE ci; CONIN *in; HANDLE co; CONOUT *out;
    HANDLE se; void *err; void *rt; BOOTSVC *bs; UINTN ntab; CFGTAB *tab;
} SYSTAB;

typedef struct { u32 rev; HANDLE parent; SYSTAB *st; HANDLE device; } LOADED;
typedef struct FILE_ {
    u64 rev;
    STATUS (*Open)(struct FILE_ *, struct FILE_ **, u16 *, u64, u64);
    STATUS (*Close)(struct FILE_ *);
    void *Delete;
    STATUS (*Read)(struct FILE_ *, UINTN *, void *);
    void *Write;
    STATUS (*GetPos)(struct FILE_ *, u64 *);
    STATUS (*SetPos)(struct FILE_ *, u64);
} FILE;
typedef struct { u64 rev; STATUS (*OpenVolume)(void *, FILE **); } SFS;

typedef struct { u32 ver, w, h, fmt, mask[4], ppl; } GOPINFO;
typedef struct { u32 max, mode; GOPINFO *info; UINTN isz; u64 fb; UINTN fbsz; } GOPMODE;
typedef struct GOP_ {
    STATUS (*Query)(struct GOP_ *, u32, UINTN *, GOPINFO **);
    STATUS (*Set)(struct GOP_ *, u32);
    void *blt;
    GOPMODE *mode;
} GOP;

static GUID g_loaded = {0x5B1B31A1,0x9562,0x11d2,{0x8E,0x3F,0,0xA0,0xC9,0x69,0x72,0x3B}};
static GUID g_sfs = {0x964E5B22,0x6459,0x11d2,{0x8E,0x39,0,0xA0,0xC9,0x69,0x72,0x3B}};
typedef struct { u32 id; u8 rem, pres, lp, ro, wc, p[3]; u32 bs; } BMEDIA;
typedef struct BIO_ { u64 rev; BMEDIA *m; void *reset; STATUS (*Read)(struct BIO_ *, u32, u64, UINTN, void *); } BIO;
static GUID g_bio = {0x964E5B21,0x6459,0x11d2,{0x8E,0x39,0,0xA0,0xC9,0x69,0x72,0x3B}};
static GUID g_camino = {0x09576E91,0x6D3F,0x11D2,{0x8E,0x39,0,0xA0,0xC9,0x69,0x72,0x3B}};
static GUID g_gop = {0x9042A9DE,0x23DC,0x4A38,{0x96,0xFB,0x7A,0xDE,0xD0,0x80,0x51,0x6A}};
/* Lo que usan los Mac: UGA es la pantalla de EFI 1.10, y ConsoleControl pasa de la manzana al texto */
typedef STATUS (*BLT)(void *yo, u32 *puntos, u32 que, UINTN sx, UINTN sy, UINTN dx, UINTN dy, UINTN w, UINTN h, UINTN paso);
typedef struct UGA_ { STATUS (*GetMode)(struct UGA_ *, u32 *w, u32 *h, u32 *bits, u32 *hz); void *set; BLT blt; } UGA;
typedef struct CONCTL_ { void *get; STATUS (*Set)(struct CONCTL_ *, u32 modo); } CONCTL;
static GUID g_uga = {0x982C298B,0xF4FA,0x41CB,{0xB8,0x38,0x77,0xAA,0x68,0x8F,0xB8,0x39}};
static GUID g_conctl = {0xF42F7782,0x012E,0x4C12,{0x99,0x56,0x49,0xF9,0x43,0x04,0xF7,0x21}};
static GUID g_conout = {0xD3B36F2C,0xD551,0x11D4,{0x9A,0x46,0,0x90,0x27,0x3F,0xC1,0x4D}};
static GUID g_smb = {0xEB9D2D31,0x2D88,0x11D3,{0x9A,0x16,0,0x90,0x27,0x3F,0xC1,0x4D}};
static GUID g_smb3 = {0xF2FD1544,0x9794,0x4A2C,{0x99,0x2E,0xE5,0xBB,0xCF,0x20,0xE3,0x94}};
static GUID g_acpi2 = {0x8868E871,0xE4F1,0x11D3,{0xBC,0x22,0,0x80,0xC7,0x3C,0x88,0x81}};
static GUID g_acpi1 = {0xEB9D2D30,0x2D88,0x11D3,{0x9A,0x16,0,0x90,0x27,0x3F,0xC1,0x4D}};

typedef struct __attribute__((packed)) {
    u64 magic, fb_addr; u32 fb_w, fb_h, fb_pitch, fb_bpp;
    u64 mmap; u32 mmap_count, boot_mode;
    u64 kernel_phys, kernel_size, initrd_phys, initrd_size, rsdp, arena_phys, arena_size;
    u32 fb_rgb, boot_serial;
    u16 native_w, native_h; u64 smbios; u32 apple;
    u32 leido; u64 t[4];                             /* como bootinfo_t de kernel/kernel.h */
} BOOTINFO;
typedef struct { u64 base, len; u32 type, acpi; } MMENT;

#define ARENA_PAGES 1024
#define EFI_OK 0
static SYSTAB *ST; static BOOTSVC *BS; static int apple;

static void say(const char *s) {
    static u16 b[128]; int i = 0;
    while (*s && i < 126) b[i++] = (u8)*s++;
    b[i++] = '\r'; b[i++] = '\n'; b[i] = 0;
    ST->out->OutputString(ST->out, b);
}
static void die(const char *s) {   /* los Mac arrancan en modo grafico, donde el texto no se ve */
    CONCTL *c = 0; if (BS->LocateProtocol(&g_conctl, 0, (void **)&c) == EFI_OK && c) c->Set(c, 0);
    say(s); for (;;) __asm__("hlt");
}
static int gueq(GUID *a, GUID *b) {
    u8 *x = (u8 *)a, *y = (u8 *)b;
    for (int i = 0; i < 16; i++) if (x[i] != y[i]) return 0;
    return 1;
}
static void zero(void *p, u64 n) { __asm__("rep stosb" : "+D"(p), "+c"(n) : "a"(0)); }
void *memset(void *p, int v, u64 n) { u8 *d = p; while (n--) *d++ = (u8)v; return p; }
void *memcpy(void *a, const void *b, u64 n) { void *r = a; __asm__("rep movsb" : "+D"(a), "+S"(b), "+c"(n)); return r; }

/* --- PCI, por los puertos de siempre --- */
static inline void out32(u16 p, u32 v) { __asm__ volatile("outl %0, %1" :: "a"(v), "Nd"(p)); }
static inline u32 in32(u16 p) { u32 v; __asm__ volatile("inl %1, %0" : "=a"(v) : "Nd"(p)); return v; }
static u32 pci_lee(u32 bdf, u32 r) { out32(0xCF8, 0x80000000u | bdf << 8 | r); return in32(0xCFC); }
static void pci_pon(u32 bdf, u32 r, u32 v) { out32(0xCF8, 0x80000000u | bdf << 8 | r); out32(0xCFC, v); }
/* Llama a f con cada aparato (bus << 8 | aparato << 3 | funcion) y su clase */
static void pci_todos(void (*f)(u32 bdf, u32 clase, void *), void *x) {
    for (u32 d = 0; d < 0x2000; d++) {
        u32 b = d << 3; if ((pci_lee(b, 0) & 0xFFFF) == 0xFFFF) continue;
        int n = pci_lee(b, 12) >> 23 & 1 ? 8 : 1;
        for (int i = 0; i < n; i++) if ((pci_lee(b + i, 0) & 0xFFFF) != 0xFFFF) f(b + i, pci_lee(b + i, 8) >> 8, x);
    }
}
/* El firmware de Apple deja la tarjeta WiFi, y a veces el USB, escribiendo en memoria despues de ExitBootServices: esa memoria ya es del
   nucleo. Se les quita el permiso (y la linea de interrupcion); cada controlador se lo devuelve cuando ya lo ha reiniciado. */
static void calla(u32 bdf, u32 clase, void *x) {
    (void)x; if (clase >> 16 != 0x02 && clase >> 8 != 0x0C03) return;
    pci_pon(bdf, 4, (pci_lee(bdf, 4) & 0xFFFF & ~4u) | 0x400);
}

/* --- pantalla --- */
#define MARCA_A 0x00C3A55Au
#define MARCA_B 0x005A3CC3u
#define MARCA_C 0x003C5AA5u
typedef struct { u32 w; u64 fb; u32 paso; } BUSCA;
/* La primera linea se ha pintado de B, el resto de A, y el primer punto de la segunda linea de C: donde empieza la B esta la memoria de
   video, y lo que hay hasta la C es lo que mide una linea. Solo se mira memoria "prefetchable", que se puede leer sin efectos. */
static void busca_en(u32 bdf, u32 clase, void *x) {
    BUSCA *q = x; if (q->fb || clase >> 16 != 3) return;
    for (int i = 0; i < 6 && !q->fb; i++) {
        u32 r = 0x10 + i * 4, v = pci_lee(bdf, r), alta = 0; if (v & 1) continue;
        if ((v & 6) == 4) { alta = pci_lee(bdf, r + 4); i++; }
        if (!(v & 8) || alta || !(v & ~15u)) continue;
        u64 f; __asm__ volatile("pushfq; pop %0; cli" : "=r"(f));   /* cuanto mide: mientras, nadie puede tocar la pantalla */
        pci_pon(bdf, r, ~0u); u32 mide = ~(pci_lee(bdf, r) & ~15u) + 1; pci_pon(bdf, r, v);
        if (f & 0x200) __asm__ volatile("sti");
        if (mide > 32u << 20) mide = 32u << 20;
        volatile u32 *m = (volatile u32 *)(u64)(v & ~15u);
#define ES(o, c) ((m[o] & 0xFFFFFF) == (c))
        for (u32 o = 0; o + q->w * 4 < mide / 4 && !q->fb; o += 16) {
            if (!ES(o, MARCA_B) || !ES(o + 1, MARCA_B) || !ES(o + q->w / 2, MARCA_B) || !ES(o + q->w - 1, MARCA_B)) continue;
            for (u32 p = q->w; p < q->w + 4096 && o + p < mide / 4; p++) if (ES(o + p, MARCA_C)) { q->fb = (u64)&m[o]; q->paso = p * 4; break; }
        }
    }
}
static int busca_video(BOOTINFO *bi, void *yo, BLT blt, u32 w, u32 h) {
    if (!blt || w < 640 || h < 400 || w > 8192 || h > 8192) return 0;
    u32 a = MARCA_A, b = MARCA_B, c = MARCA_C; BUSCA q = {w, 0, 0};
    if (blt(yo, &a, 0, 0, 0, 0, 0, w, h, 0) != EFI_OK) return 0;
    blt(yo, &b, 0, 0, 0, 0, 0, w, 1, 0); blt(yo, &c, 0, 0, 0, 0, 1, 1, 1, 0);
    pci_todos(busca_en, &q);
    a = 0; blt(yo, &a, 0, 0, 0, 0, 0, w, h, 0);
    if (!q.fb) return 0;
    bi->fb_addr = q.fb; bi->fb_w = w; bi->fb_h = h; bi->fb_pitch = q.paso; bi->fb_bpp = 32; bi->fb_rgb = 0; return 1;
}
/* 1 si los puntos son azul-verde-rojo, 2 si son rojo-verde-azul, 0 si no se admiten */
static int orden(GOPINFO *i) {
    if (i->fmt < 2) return i->fmt == 1 ? 1 : 2;
    if (i->fmt != 2 || i->mask[1] != 0xFF00) return 0;
    return i->mask[0] == 0xFF0000 && i->mask[2] == 0xFF ? 1 : i->mask[0] == 0xFF && i->mask[2] == 0xFF0000 ? 2 : 0;
}
#ifdef PRUEBA_SIN_LINEAL   /* para probar la busqueda en el simulador, donde el firmware si da la direccion */
#define LINEAL(g) 0
#else
#define LINEAL(g) ((g)->mode && (g)->mode->info && (g)->mode->fb && orden((g)->mode->info))
#endif
/* En los Mac con dos graficas hay varias pantallas: la buena es la que tiene memoria directa y, si se sabe, la de la consola */
static GOP *elige_gop(void) {
    GOP *g = 0; if (BS->LocateProtocol(&g_gop, 0, (void **)&g) != EFI_OK) g = 0;
    if (g && !apple && LINEAL(g)) return g;
    HANDLE *hs = 0; UINTN n = 0; int nota = g && LINEAL(g) ? 1 : 0;
    if (BS->LocateHandleBuffer(2, &g_gop, 0, &n, &hs) != EFI_OK) return g;
    for (UINTN i = 0; i < n; i++) {
        GOP *o = 0; void *co = 0; if (BS->HandleProtocol(hs[i], &g_gop, (void **)&o) != EFI_OK || !o || !LINEAL(o)) continue;
        int v = BS->HandleProtocol(hs[i], &g_conout, &co) == EFI_OK ? 3 : 2;
        if (v > nota) { nota = v; g = o; }
    }
    return g;
}
static void setup_video(BOOTINFO *bi) {
    GOP *gop = elige_gop();
    if (gop && LINEAL(gop)) {
        u32 best = gop->mode->mode; u64 score = 0; GOPINFO *cur = gop->mode->info;
        /* los Mac arrancan siempre en el tamano del panel; en los Retina el nucleo dibuja cada punto con cuatro */
        if (cur->w < 800 || !orden(cur) || (!apple && (cur->w > 1920 || cur->h > 1200))) for (u32 m = 0; m < gop->mode->max; m++) {
            GOPINFO *i; UINTN sz;
            if (gop->Query(gop, m, &sz, &i) != EFI_OK) continue;
            if (!orden(i) || i->w > 1920 || i->h > 1200) continue;
            u64 s = (u64)i->w * i->h;
            if (s > score) { score = s; best = m; }
        }
        if (best != gop->mode->mode) gop->Set(gop, best);
        GOPINFO *i = gop->mode->info;
        bi->fb_addr = gop->mode->fb; bi->fb_w = i->w; bi->fb_h = i->h;
        bi->fb_pitch = i->ppl * 4; bi->fb_bpp = 32; bi->fb_rgb = orden(i) == 2;
        return;
    }
    if (gop && gop->mode && gop->mode->info && busca_video(bi, gop, (BLT)gop->blt, gop->mode->info->w, gop->mode->info->h)) return;
    UGA *uga = 0; u32 w = 0, h = 0, b = 0, z = 0;
    if (BS->LocateProtocol(&g_uga, 0, (void **)&uga) == EFI_OK && uga && uga->GetMode(uga, &w, &h, &b, &z) == EFI_OK) busca_video(bi, uga, uga->blt, w, h);
}

/* --- lo que se ve mientras carga: el nombre y una barra. Los Mac no ensenan el texto, y sin esto parece que se han quedado parados --- */
static struct { void *yo; BLT blt; u32 w, h, x, y, ancho, alto, total, va, hasta; } barra;
static void caja(u32 x, u32 y, u32 w, u32 h, u32 color) { if (barra.blt && w && h) barra.blt(barra.yo, &color, 0, 0, 0, x, y, w, h, 0); }
static void pon_barra(void) {
    static const u8 LETRAS[5][7] = {{30,17,17,30,20,18,17}, {17,17,17,17,17,17,14}, {31,16,16,30,16,16,16}, {16,16,16,16,16,16,31}, {17,17,10,4,10,17,17}}, RUFLUX[7] = {0, 1, 9, 2, 3, 1, 4};
    GOP *g = elige_gop(); UGA *u = 0; u32 b = 0, z = 0;
    if (g && g->blt && g->mode && g->mode->info) { barra.yo = g; barra.blt = (BLT)g->blt; barra.w = g->mode->info->w; barra.h = g->mode->info->h; }
    else if (BS->LocateProtocol(&g_uga, 0, (void **)&u) == EFI_OK && u && u->GetMode(u, &barra.w, &barra.h, &b, &z) == EFI_OK) { barra.yo = u; barra.blt = u->blt; }
    if (barra.w < 320 || barra.h < 200) { barra.blt = 0; return; }
    u32 e = barra.h / 130 + 1, x = (barra.w - 41 * e) / 2, y = barra.h / 2 - 9 * e;
    caja(0, 0, barra.w, barra.h, 0);
    for (int i = 0; i < 7; i++) if (RUFLUX[i] < 5) for (u32 f = 0; f < 7; f++) for (u32 c = 0; c < 5; c++)
        if (LETRAS[RUFLUX[i]][f] >> (4 - c) & 1) caja(x + (i * 6 + c) * e, y + f * e, e, e, 0xE8ECF0);
    barra.ancho = 41 * e; barra.alto = e; barra.x = x; barra.y = y + 11 * e; caja(barra.x, barra.y, barra.ancho, barra.alto, 0x303840);
}
static int todo;   /* se ha pulsado la T: cargarlo todo con el firmware */
static void teclas(void) { u16 k[2]; for (int i = 0; i < 16 && ST->in && ST->in->ReadKey(ST->in, k) == EFI_OK; i++) todo |= (k[1] | 32) == 't'; }
static void avanza(u64 n) {
    teclas();
    barra.va += n; u32 x = barra.total ? (u64)barra.ancho * barra.va / barra.total : 0; if (x > barra.ancho) x = barra.ancho;
    if (x > barra.hasta) { caja(barra.x + barra.hasta, barra.y, x - barra.hasta, barra.alto, 0x4C9AFF); barra.hasta = x; }
}

/* --- leer un archivo con el firmware --- */
#define TROZO (256u << 10)
static u8 *pide(u64 total, u64 align) {
    u64 a = 0; if (BS->AllocatePages(0, 2, ((total + 4095) >> 12) + (align >> 12), &a) != EFI_OK) die("Ru Flux: sin memoria / out of memory");
    return (u8 *)((a + align - 1) & ~(align - 1));
}
static u8 *load_file(FILE *root, u16 *name, u64 *size, u64 extra, u64 align) {
    FILE *f; u64 sz = 0;
    if (root->Open(root, &f, name, 1, 0) != EFI_OK) die("Ru Flux: falta un archivo del sistema / missing system file");
    f->SetPos(f, ~0ULL); f->GetPos(f, &sz); f->SetPos(f, 0);
    u8 *a = pide(sz + extra, align); zero(a + sz, extra);
    for (u64 va = 0; va < sz; ) {
        UINTN n = sz - va < TROZO * 4 ? sz - va : TROZO * 4;
        if (f->Read(f, &n, a + va) != EFI_OK || !n) die("Ru Flux: error de lectura / read error");
        va += n; avanza(n);
    }
    f->Close(f); *size = sz; return a;
}

/* --- leer el sistema directamente del disco --- */
/* En los Mac viejos, encontrar con el firmware la particion del sistema (hay que hacerle abrir todos los aparatos) y leer sus 30 MB llega a
   tardar un minuto. Aqui se busca la particion FAT32 en el disco del que ha salido este cargador, y todo lo que esta seguido se lee de una vez.
   Si algo no es como se espera, se hace con el firmware */
#define L16(p) (*(u16 *)(p))
#define L32(p) (*(u32 *)(p))
#define TABLA (64u << 10)
typedef struct { BIO *b; u32 ss, grupo, fat, datos, n, carpeta, serie, tengo; u8 *tabla, *dir; } VOL;
/* Por si el firmware no admite lecturas tan grandes: la que falla se repite por mitades */
static int lee(VOL *v, u64 sector, u32 bytes, u8 *a) {
#ifdef PRUEBA_LEE_POCO   /* para probar eso mismo */
    if (bytes <= PRUEBA_LEE_POCO)
#endif
    if (v->b->Read(v->b, v->b->m->id, sector * (v->ss / v->b->m->bs), bytes, a) == EFI_OK) return 1;
    u32 m = bytes / 2 & ~(v->ss - 1); if (bytes <= 16u << 10 || !m) return 0;
    return lee(v, sector, m, a) && lee(v, sector + m / v->ss, bytes - m, a + m);
}
static u64 donde(VOL *v, u32 c) { return v->datos + (u64)(c - 2) * (v->grupo / v->ss); }
/* El grupo que va detras de c. 0 si no se puede leer */
static u32 sigue(VOL *v, u32 c) {
    u32 caben = TABLA / 4, parte = c / caben;
    if (v->tengo != parte + 1) { v->tengo = 0; if (!lee(v, v->fat + (u64)parte * (TABLA / v->ss), TABLA, v->tabla)) return 0; v->tengo = parte + 1; }
    return ((u32 *)v->tabla)[c % caben] & 0x0FFFFFFF;
}
/* Busca en la carpeta que empieza en c. que: 0x10 una carpeta, 0 un archivo */
static u32 entrada(VOL *v, u32 c, const char *nombre, u32 que, u32 *mide) {
    for (u32 k = 0; k < 1024 && c >= 2 && c < v->n; k++, c = sigue(v, c)) {
        if (!lee(v, donde(v, c), v->grupo, v->dir)) return 0;
        for (u8 *e = v->dir; e < v->dir + v->grupo; e += 32) {
            int i = 0; if (!e[0]) return 0;
            while (i < 11 && e[i] == (u8)nombre[i]) i++;
            if (i == 11 && (e[11] & 0x18) == que) { *mide = L32(e + 28); return (u32)L16(e + 20) << 16 | L16(e + 26); }
        }
    }
    return 0;
}
static int monta(HANDLE h, VOL *v) {
    BIO *b = 0; u8 *s = v->dir; if (BS->HandleProtocol(h, &g_bio, (void **)&b) != EFI_OK || !b || !b->m || !b->m->pres) return 0;
    u32 bs = b->m->bs; if (bs < 512 || bs > 4096 || bs & (bs - 1) || b->Read(b, b->m->id, 0, 4096, s) != EFI_OK) return 0;
    u32 ss = L16(s + 11), por = s[13], res = L16(s + 14), nf = s[16], tot = L32(s + 32), fz = L32(s + 36), raiz = L32(s + 44), m; u64 datos = res + (u64)nf * fz;
    if (s[510] != 0x55 || s[511] != 0xAA || L16(s + 17) || L16(s + 22) || !fz || ss < bs || ss > 4096 || ss & (ss - 1) || !por || por & (por - 1) || por * ss > TABLA || !res || !nf || datos >= tot) return 0;
    v->b = b; v->ss = ss; v->grupo = por * ss; v->fat = res; v->datos = datos; v->n = (tot - datos) / por + 2; v->serie = L32(s + 67); v->tengo = 0;
    if (v->n > (u64)fz * (ss / 4)) return 0;
    return (v->carpeta = entrada(v, raiz, "ZUNZUN     ", 0x10, &m)) >= 2;
}
static u8 *directo(VOL *v, u32 c, u32 mide, u64 extra, u64 align) {
    u8 *a = pide(mide + extra + 4096, align);
    for (u64 va = 0; va < mide; ) {
        u32 ini = c, n = 0; if (c < 2 || c >= v->n) return 0;   /* la lista de grupos se acaba antes que el archivo, o se sale */
        do c = sigue(v, ini + n++); while (c == ini + n && va + (u64)n * v->grupo < mide && (n + 1) * v->grupo <= TROZO);
        u64 b = (u64)n * v->grupo; if (b > mide - va) b = (mide - va + v->ss - 1) & ~(u64)(v->ss - 1);
        if (!lee(v, donde(v, ini), b, a + va)) return 0;
        va += b; avanza(b);
    }
    zero(a + mide, extra + 4096); return a;
}

/* --- que equipo es --- */
static int empieza(const u8 *a, const char *b) { while (*b) if (*a++ != (u8)*b++) return 0; return 1; }
/* El fabricante segun la tabla del equipo (SMBIOS, estructura 1) */
static int smb_apple(u8 *e) {
    u8 *t, *fin;
    if (empieza(e, "_SM3_")) { t = (u8 *)*(u64 *)(e + 16); fin = t + *(u32 *)(e + 12); }
    else if (empieza(e, "_SM_")) { t = (u8 *)(u64)*(u32 *)(e + 24); fin = t + *(u16 *)(e + 22); }
    else return 0;
    while (t && t + 4 < fin && t[1] >= 4 && t[0] != 127) {
        u8 *s = t + t[1]; int n = t[0] == 1 && t[1] > 4 ? t[4] : 0;
        for (int k = 1; s + 1 < fin && *s; k++) { if (k == n) return empieza(s, "Apple"); while (s < fin && *s) s++; s++; }
        if (n) return 0;
        t += t[1]; while (t + 1 < fin && (t[0] || t[1])) t++;
        t += 2;
    }
    return 0;
}

/* --- donde esta el sistema --- */
static FILE *carpeta(HANDLE h) {
    SFS *v = 0; FILE *r = 0, *d = 0, *k = 0;
    if (BS->HandleProtocol(h, &g_sfs, (void **)&v) != EFI_OK || !v || v->OpenVolume(v, &r) != EFI_OK || !r) return 0;
    if (r->Open(r, &d, L"\\ZUNZUN", 1, 0) == EFI_OK && d) { if (d->Open(d, &k, L"KERNEL.BIN", 1, 0) == EFI_OK && k) { k->Close(k); r->Close(r); return d; } d->Close(d); }
    r->Close(r); return 0;
}
/* Dos particiones del mismo disco: sus caminos son iguales hasta el tramo que dice cual es (tipo 4, particion) */
static int mismo_disco(HANDLE a, HANDLE b) {
    u8 *x = 0, *y = 0;
    if (BS->HandleProtocol(a, &g_camino, (void **)&x) != EFI_OK || BS->HandleProtocol(b, &g_camino, (void **)&y) != EFI_OK || !x || !y) return 0;
    for (;;) {
        u32 n = x[2] | x[3] << 8, m = y[2] | y[3] << 8;
        if (n < 4 || (x[0] & 0x7F) == 0x7F || x[0] != y[0] || x[1] != y[1]) return 0;
        if (x[0] == 4 && x[1] == 1) return 1;
        if (n != m) return 0;
        for (u32 i = 0; i < n; i++) if (x[i] != y[i]) return 0;
        x += n; y += n;
    }
}
/* Lo normal es que este en el mismo volumen que este cargador. En las memorias con formato de Mac no: el cargador va en un volumen
   pequeno de Apple, que es lo que ensenan los Mac al arrancar, y el sistema en la particion FAT de al lado */
static FILE *busca_sistema(HANDLE propio, HANDLE *de) {
    FILE *d = carpeta(propio); UINTN n = 0; HANDLE *hs = 0; *de = propio; if (d) return d;
    for (int vez = 0; vez < 2; vez++) {      /* la segunda, despues de pedir al equipo que abra todos los discos: algunos solo abren el de arranque */
        if (vez && BS->LocateHandleBuffer(0, 0, 0, &n, &hs) == EFI_OK) for (UINTN i = 0; i < n; i++) BS->ConnectController(hs[i], 0, 0, 1);
        n = 0; if (BS->LocateHandleBuffer(2, &g_sfs, 0, &n, &hs) != EFI_OK) continue;
        for (int otro = 0; otro < 2; otro++) for (UINTN i = 0; i < n; i++) if (mismo_disco(propio, hs[i]) != otro && (d = carpeta(hs[i]))) { *de = hs[i]; return d; }
    }
    return 0;
}

/* Este cargador ha salido de un aparato USB: en su camino hay un tramo de mensajes (3) de USB (5, 15 y 16) */
static int por_usb(HANDLE h) {
    u8 *x = 0; if (BS->HandleProtocol(h, &g_camino, (void **)&x) != EFI_OK || !x) return 0;
    for (u32 n; (n = x[2] | x[3] << 8) >= 4 && (x[0] & 0x7F) != 0x7F; x += n) if (x[0] == 3 && (x[1] == 5 || x[1] == 15 || x[1] == 16)) return 1;
    return 0;
}
static u64 reloj(void) { u32 a, d; __asm__ volatile("rdtsc" : "=a"(a), "=d"(d)); return (u64)d << 32 | a; }
/* El sistema, sin el firmware. Primero en el volumen de este cargador y luego en los demas del mismo disco */
static int directamente(HANDLE propio, u8 *tabla, u8 **k, u8 **ird, u64 *isz, BOOTINFO *bi) {
#ifdef PRUEBA_SIN_DIRECTO   /* para probar la lectura con el firmware */
    return 0;
#endif
    VOL v = {0}; HANDLE *hs = 0; UINTN n = 0; u32 km = 0, im = 0; v.tabla = tabla; v.dir = tabla + TABLA; int esta = monta(propio, &v);
    if (!esta && BS->LocateHandleBuffer(2, &g_bio, 0, &n, &hs) == EFI_OK) for (UINTN i = 0; i < n && !esta; i++) esta = hs[i] != propio && mismo_disco(propio, hs[i]) && monta(hs[i], &v);
    if (!esta) return 0;
    bi->t[1] = reloj(); u32 kc = entrada(&v, v.carpeta, "KERNEL  BIN", 0, &km), ic = entrada(&v, v.carpeta, "INITRD  BIN", 0, &im); if (kc < 2 || ic < 2 || !km || !im) return 0;
    barra.total = km + im; u64 t = reloj(); if (!(*k = directo(&v, kc, km, 16ULL << 20, 2ULL << 20))) { barra.va = 0; return 0; }
    /* El USB del firmware de los Mac de 2009 lee a 250 KB por segundo: casi dos minutos para el sistema entero. Con lo que ha tardado el nucleo se
       sabe, y entonces lo demas lo lee el nucleo con su propio controlador, cien veces mas deprisa (espera_sistema, kernel/main.c). Con la T, no */
    t = reloj() - t; if (apple && por_usb(propio) && !todo) {
        u64 r = reloj(); BS->Stall(20000); r = (reloj() - r) / 20; if (r && t / r * (im >> 10) / ((km >> 10) + 1) > 8000) { teclas(); if (!todo) { *ird = 0; *isz = 0; bi->boot_serial = v.serie; bi->leido = 3; return 1; } } }
    if (!(*ird = directo(&v, ic, im, 0, 4096))) { barra.va = 0; return 0; }
    *isz = im; bi->boot_serial = v.serie; bi->leido = 1; return 1;
}
STATUS efi_main(HANDLE img, SYSTAB *st) {
    u64 t0 = reloj(); ST = st; BS = st->bs;
    BS->SetWatchdogTimer(0, 0, 0, 0);
    u8 *smb = 0;
    for (UINTN i = 0; i < st->ntab; i++) if (gueq(&st->tab[i].guid, &g_smb) || (!smb && gueq(&st->tab[i].guid, &g_smb3))) smb = st->tab[i].table;
    { static const char A[] = "Apple"; int k = 0; while (st->vendor && A[k] && st->vendor[k] == (u8)A[k]) k++; apple = (st->vendor && !A[k]) || (smb && smb_apple(smb)); }
    say("Ru Flux: cargando... / loading..."); pon_barra();

    u64 arena = 0;
    if (BS->AllocatePages(0, 2, ARENA_PAGES, &arena) != EFI_OK) die("Ru Flux: sin memoria / out of memory");
    zero((void *)arena, ARENA_PAGES * 4096ULL);
    BOOTINFO *bi = (BOOTINFO *)arena;
    MMENT *mm = (MMENT *)(arena + 0x1000);
    u8 *rawmap = (u8 *)(arena + 0x20000);
    u64 *pt = (u64 *)(arena + 0x60000);
    int ptn = 0;
#define NEWPT() ((u64 *)((u8 *)pt + 4096ULL * ptn++))

    LOADED *li; HANDLE disco; FILE *dir; u8 *k = 0, *ird = 0; u64 isz = 0; bi->t[0] = t0;
    if (BS->HandleProtocol(img, &g_loaded, (void **)&li) != EFI_OK) die("Ru Flux: sin LoadedImage / no LoadedImage");
    /* memsz real en la cabecera: el nucleo se lee con margen de 16 MB para el BSS */
    if (!directamente(li->device, pide(2 * TABLA, 4096), &k, &ird, &isz, bi)) {
        if (!(dir = busca_sistema(li->device, &disco))) die("Ru Flux: falta la carpeta ZUNZUN / ZUNZUN folder missing");
        u64 ksz; bi->t[1] = reloj(); bi->leido = 2; if (!barra.total) barra.total = 32u << 20;
        k = load_file(dir, L"KERNEL.BIN", &ksz, 16ULL << 20, 2ULL << 20); ird = load_file(dir, L"INITRD.BIN", &isz, 0, 4096);
        BIO *b = 0; if (BS->HandleProtocol(disco, &g_bio, (void **)&b) == EFI_OK && b && b->m->bs <= 4096 && b->Read(b, b->m->id, 0, b->m->bs, rawmap) == EFI_OK) bi->boot_serial = *(u32 *)(rawmap + 67);
    }
    bi->t[2] = reloj(); if (((u64 *)k)[0] != 0x314E52454B4E555AULL) die("Ru Flux: kernel no valido / invalid kernel");
    setup_video(bi);
    bi->magic = 0x31544F424F4E555AULL;
    bi->boot_mode = 2; bi->smbios = (u64)smb; bi->apple = apple;
    bi->kernel_phys = (u64)k; bi->initrd_phys = (u64)ird; bi->initrd_size = isz;
    bi->arena_phys = arena; bi->arena_size = ARENA_PAGES * 4096ULL;
    bi->mmap = (u64)mm;
    for (UINTN i = 0; i < st->ntab; i++) {
        if (gueq(&st->tab[i].guid, &g_acpi2)) { bi->rsdp = (u64)st->tab[i].table; break; }
        if (gueq(&st->tab[i].guid, &g_acpi1)) bi->rsdp = (u64)st->tab[i].table;
    }

    UINTN msz, key, dsz; u32 dver; STATUS s;
    for (int tries = 0; ; tries++) {
        msz = 0x40000;
        s = BS->GetMemoryMap(&msz, rawmap, &key, &dsz, &dver);
        if (s != EFI_OK) die("Ru Flux: error en el mapa de memoria / memory map error");
        if (tries == 0) {
            /* identidad hasta el final de la RAM (minimo 4 GB, maximo 64 GB) */
            u64 top = 4ULL << 30;
            for (UINTN o = 0; o < msz; o += dsz) {
                MEMDESC *d = (MEMDESC *)(rawmap + o);
                u64 e = d->phys + (d->pages << 12);
                if (e > top && d->type != 11 && d->type != 12) top = e;
            }
            if (top > (64ULL << 30)) top = 64ULL << 30;
            u64 *pml4 = NEWPT(), *low = NEWPT(), *hi = NEWPT(), *kpd = NEWPT();
            pml4[0] = (u64)low | 3; pml4[511] = (u64)hi | 3;
            hi[510] = (u64)kpd | 3;
            for (int i = 0; i < 16; i++) kpd[i] = ((u64)k + (u64)i * (2ULL << 20)) | 0x83;
            for (u64 g = 0; g * (1ULL << 30) < top; g++) {
                u64 *pd = NEWPT();
                low[g] = (u64)pd | 3;
                for (int j = 0; j < 512; j++)
                    pd[j] = (g * (1ULL << 30) + (u64)j * (2ULL << 20)) | 0x83;
            }
            bi->kernel_size = (u64)pml4;   /* guardado temporal: CR3 */
        }
        int n = 0;
        for (UINTN o = 0; o < msz && n < 4000; o += dsz) {
            MEMDESC *d = (MEMDESC *)(rawmap + o);
            u32 t = 2;
            if (d->type >= 1 && d->type <= 4) t = 1;
            else if (d->type == 7) t = 1;
            else if (d->type == 9) t = 3;
            else if (d->type == 10) t = 4;
            if (n && mm[n-1].type == t && mm[n-1].base + mm[n-1].len == d->phys) {
                mm[n-1].len += d->pages << 12;
                continue;
            }
            mm[n].base = d->phys; mm[n].len = d->pages << 12; mm[n].type = t; mm[n].acpi = 1; n++;
        }
        bi->mmap_count = n;
        if (BS->ExitBootServices(img, key) == EFI_OK) break;
        if (tries > 8) die("Ru Flux: ExitBootServices fallo / failed");
    }
    __asm__ volatile("cli"); if (apple) pci_todos(calla, 0);
    bi->t[3] = reloj();
    u64 cr3 = bi->kernel_size; bi->kernel_size = 0;
    u64 entry = ((u64 *)k)[1];
    __asm__("cli; mov %0, %%cr3; mov %1, %%rcx; mov %2, %%rdi; sub $64, %%rsp; and $-16, %%rsp; jmp *%%rcx"
            :: "r"(cr3), "r"(entry), "r"(bi) : "rcx", "rdi");
    return 0;
}
