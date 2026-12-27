/* La tarjeta WiFi de los MacBook de 2008 a 2010 (Broadcom BCM4322) para QEMU: aqui solo se conecta al equipo; como es por dentro esta en
 * bcm4322.c. El aire es otro programa (aire.rs), con el que se habla por una red de QEMU en la que cada paquete es un recado:
 *   -netdev dgram,id=a,local.type=inet,local.host=127.0.0.1,local.port=P,remote.type=inet,remote.host=127.0.0.1,remote.port=Q -device brcm,netdev=a
 *   [,programa=.../ucode16_mimo.fw] comprueba que el programa le llega entero     [,ajeno=.../bcm43xx-0.fw] con este se queda colgada
 *   [,quiere=corta|entera|nunca] como hay que ponerla en marcha, y [,sino=arranca|lee|oye] que es lo que no hace si no
 *   [,aparato=0x432c] la que solo va a 2,4 GHz
 *   [,cristal=0] empieza apagada     [,usada=1] la dejo en marcha quien arranco el equipo     [,dormida=1] empieza en D3
 *   [,enlace=N] revision de su PCI Express     [,grados=N]     [,unacola=1]     [,terco=1] sus motores no dicen que se paren     [,placa=otra] con el amplificador dentro del chip     [,tardona=N]     [,averia=MS:cuelga|muda|nopara] a los MS del primer arranque
 *   [,diario=ARCHIVO] donde dice lo que pasa (si no, por la salida de errores)
 * Se le puede decir algo en marcha:  qom-set /machine/peripheral/ID orden averia:cuelga | orden grados:70 | orden foto:ARCHIVO */
#include "qemu/osdep.h"
#include "qemu/module.h"
#include "qemu/timer.h"
#include "qapi/error.h"
#include "hw/pci/pci_device.h"
#include "hw/core/qdev-properties.h"
#include "net/net.h"
#include "migration/vmstate.h"
#include "qom/object.h"
#include "bcm4322.c"

#define TYPE_BRCM "brcm"
OBJECT_DECLARE_SIMPLE_TYPE(Brcm, BRCM)
struct Brcm {
    PCIDevice dev; MemoryRegion mem; NICState *nic; NICConf conf; QEMUTimer *reloj, *estropea, *contador; Bcm *b; char *programa, *ajeno, *quiere, *sino, *placa, *averia, *diario, *traza; FILE *di, *tr;
    uint32_t enlace, grados, tardona, aparato; bool cristal, usada, dormida, unacola, terco, visto; GQueue espera;
};
static uint64_t b_ahora(void *o) { return qemu_clock_get_ns(QEMU_CLOCK_VIRTUAL); }
static void b_memoria(void *o, uint64_t d, void *b, size_t n, bool escribe) { Brcm *s = o; if (escribe) pci_dma_write(&s->dev, d, b, n); else pci_dma_read(&s->dev, d, b, n); }
static void G_GNUC_PRINTF(2, 3) di_que(Brcm *s, const char *f, ...) { va_list a; va_start(a, f); fprintf(s->di, "%.3f brcm: ", b_ahora(s) / 1e9); vfprintf(s->di, f, a); fputc('\n', s->di); fflush(s->di); va_end(a); }
static void b_avisa(void *o, const char *q) { di_que(o, "%s", q); }
/* los recados: 16 bytes (que, canal, velocidad, la de reserva, senal, senal, relleno, veces, ficha, largo) y la trama */
static void recado(Brcm *s, uint8_t que, uint8_t canal, uint8_t v, uint8_t vr, uint8_t marca, uint32_t ficha, const uint8_t *t, size_t n)
{
    uint8_t b[16 + 2400] = { que, canal, v, vr, 0, 0, marca, 0 }; if (n > 2400) return; stl_le_p(b + 8, ficha); stw_le_p(b + 12, n); if (n) memcpy(b + 16, t, n);
    qemu_send_packet(qemu_get_queue(s->nic), b, 16 + n);
}
static void b_emite(void *o, const struct bcm_envio *e, const uint8_t *t, size_t n) { recado(o, 'T', e->canal, e->v, e->v_reserva, e->cola, e->ficha, t, n); }
static bool duerme(Brcm *s) { return pci_get_word(s->dev.config + 0x44) & 3; }
static void oye(Brcm *s, const uint8_t *b) { recado(s, 'A', b[1], 0, 0, !duerme(s) && bcm_oye(s->b, b[1], b[2], b[4], b[5], b[6], b + 16, lduw_le_p(b + 12)), ldl_le_p(b + 8), NULL, 0); }
static void sigue(void *o)
{
    Brcm *s = o; uint64_t t = bcm_tic(s->b);
    while (!s->b->enviando && s->espera.length) { g_autofree uint8_t *b = g_queue_pop_head(&s->espera); oye(s, b); t = bcm_tic(s->b); }   /* nadie habla mientras habla ella */
    if (t) timer_mod(s->reloj, t); else timer_del(s->reloj);
    if (!s->visto && bcm_en_marcha(s->b)) { s->visto = true; if (s->averia) timer_mod(s->estropea, qemu_clock_get_ns(QEMU_CLOCK_VIRTUAL) + atoll(s->averia) * SCALE_MS); }
}
static int modo_de_averia(const char *c) { return strstr(c, "cuelga") ? BCM_CUELGA : strstr(c, "muda") ? BCM_MUDA : strstr(c, "nopara") ? BCM_NO_PARA : BCM_BIEN; }
static void se_estropea(void *o) { Brcm *s = o; int m = modo_de_averia(s->averia); di_que(s, "averia %d", m); bcm_averia(s->b, m); }
static ssize_t llega(NetClientState *nc, const uint8_t *b, size_t l)
{
    Brcm *s = qemu_get_nic_opaque(nc); if (l < 16) return l; uint32_t ficha = ldl_le_p(b + 8); size_t n = lduw_le_p(b + 12); if (16 + n > l) return l;
    if (b[0] == 'S') bcm_salio(s->b, ficha, b[7], b[6]);
    else if (b[0] == 'R') { if (!s->b->enviando) oye(s, b); else if (s->espera.length < 400) g_queue_push_tail(&s->espera, g_memdup2(b, 16 + n)); }
    sigue(s); return l;
}
static uint64_t lee(void *o, hwaddr d, unsigned n) { Brcm *s = o; if (duerme(s)) { di_que(s, "MAL: lectura en %x, y esta dormida", (unsigned)d); return ~0ull; } uint64_t v = bcm_lee(s->b, d, n); if (s->tr) fprintf(s->tr, "%08x L%u %04x %x %" PRIu64 "\n", s->b->ventana, n, (unsigned)d, (unsigned)v, b_ahora(s) / 1000); sigue(s); return v; }
static void escribe(void *o, hwaddr d, uint64_t v, unsigned n) { Brcm *s = o; if (duerme(s)) { di_que(s, "MAL: escritura en %x, y esta dormida", (unsigned)d); return; } if (s->tr) fprintf(s->tr, "%08x E%u %04x %x %" PRIu64 "\n", s->b->ventana, n, (unsigned)d, (unsigned)v, b_ahora(s) / 1000); bcm_escribe(s->b, d, n, v); sigue(s); }
static const MemoryRegionOps ops = { .read = lee, .write = escribe, .endianness = DEVICE_LITTLE_ENDIAN, .valid = { .min_access_size = 1, .max_access_size = 4 }, .impl = { .min_access_size = 1, .max_access_size = 4 } };
static uint32_t c_lee(PCIDevice *p, uint32_t r, int n)
{
    Brcm *s = BRCM(p); uint32_t v; if (bcm_config(s->b, r & ~3, &v, false)) { v >>= 8 * (r & 3); return n == 4 ? v : v & ((1u << 8 * n) - 1); }
    return pci_default_read_config(p, r, n);
}
static void c_escribe(PCIDevice *p, uint32_t r, uint32_t v, int n)
{
    Brcm *s = BRCM(p); bool antes = duerme(s); if (n == 4 && bcm_config(s->b, r, &v, true)) return;
    pci_default_write_config(p, r, v, n);
    if (antes && !duerme(s)) { di_que(s, "se despierta"); pci_default_write_config(p, 0x10, 0, 4); pci_default_write_config(p, 0x14, 0, 4); pci_default_write_config(p, 4, 0, 2); pci_default_write_config(p, 0x3c, 0, 1); pci_default_write_config(p, 0x0c, 0, 1); }
}
static NetClientInfo red = { .type = NET_CLIENT_DRIVER_NIC, .size = sizeof(NICState), .receive = llega };
static void reinicio(DeviceState *d) { Brcm *s = BRCM(d); timer_del(s->reloj); bcm_enciende(s->b); if (s->dormida) pci_set_word(s->dev.config + 0x44, 3); }
static void cuenta(Brcm *s) { struct cuenta *n = &s->b->n; di_que(s, "%u males; oidas %u, sordas %u, sin hueco %u, mandadas %u, mal canal %u, reloj de la radio reiniciado %u veces", bcm_males(s->b), n->oidas, n->sordas, n->sin_hueco, n->salen, n->mal_canal, s->b->relojes); }
static void cada_poco(void *o) { Brcm *s = o; cuenta(s); timer_mod(s->contador, qemu_clock_get_ns(QEMU_CLOCK_VIRTUAL) + 5 * NANOSECONDS_PER_SECOND); }
/* las instrucciones de un archivo de b43 (del reves, detras de ocho bytes) o del de linux-firmware (del derecho, en su sitio) */
static uint32_t *instrucciones(const char *camino, size_t *cuantas)
{
    g_autofree char *t = NULL; gsize n; if (!g_file_get_contents(camino, &t, &n, NULL) || n < 20000) return NULL;
    bool suelto = t[0] == 'u' && t[1] == 1; if (!suelto && n < 0x9bd8) return NULL; const uint8_t *p = (uint8_t *)t + (suelto ? 8 : 0x20); *cuantas = suelto ? ldl_be_p(t + 4) / 4 : 0x9bb8 / 4; if (suelto && 8 + *cuantas * 4 != n) return NULL;
    uint32_t *r = g_new(uint32_t, *cuantas); for (size_t i = 0; i < *cuantas; i++) r[i] = suelto ? ldl_be_p(p + 4 * i) : ldl_le_p(p + 4 * i); return r;
}
static void nace(PCIDevice *p, Error **errp)
{
    Brcm *s = BRCM(p); qemu_macaddr_default_if_unset(&s->conf.macaddr); s->di = s->diario ? fopen(s->diario, "w") : stderr; s->tr = s->traza ? fopen(s->traza, "w") : NULL; if (!s->di) { error_setg(errp, "no se puede escribir %s", s->diario); return; } struct bcm_fuera f = { s, b_ahora, b_memoria, b_emite, b_avisa };
    struct bcm_gustos g = { .enlace_rev = s->enlace, .grados = s->grados, .sin_cristal = !s->cristal, .usada = s->usada, .una_cola = s->unacola, .tardona = s->tardona, .terco = s->terco, .otra_placa = s->placa && !strcmp(s->placa, "otra") }; memcpy(g.mac, s->conf.macaddr.a, 6);
    if (s->programa && !(g.programa = instrucciones(s->programa, &g.n_programa))) { error_setg(errp, "no se puede leer %s", s->programa); return; }
    if (s->ajeno && !(g.ajeno = instrucciones(s->ajeno, &g.n_ajeno))) { error_setg(errp, "no se puede leer %s", s->ajeno); return; }
    if (s->quiere) g.quiere = !strcmp(s->quiere, "corta") ? BCM_CORTA : !strcmp(s->quiere, "entera") ? BCM_ENTERA : BCM_NUNCA;
    if (s->sino) g.si_no = !strcmp(s->sino, "lee") ? BCM_NO_LEE : !strcmp(s->sino, "oye") ? BCM_SORDA : BCM_NO_ARRANCA;
    s->b = bcm_nueva(&f, &g); s->reloj = timer_new_ns(QEMU_CLOCK_VIRTUAL, sigue, s); s->estropea = timer_new_ns(QEMU_CLOCK_VIRTUAL, se_estropea, s); s->contador = timer_new_ns(QEMU_CLOCK_VIRTUAL, cada_poco, s); timer_mod(s->contador, 5 * NANOSECONDS_PER_SECOND);
    pci_set_word(p->config + PCI_DEVICE_ID, s->aparato); memory_region_init_io(&s->mem, OBJECT(s), &ops, s, "brcm", 0x4000); pci_register_bar(p, 0, PCI_BASE_ADDRESS_SPACE_MEMORY | PCI_BASE_ADDRESS_MEM_TYPE_64, &s->mem);
    p->config[PCI_INTERRUPT_PIN] = 1; if (pci_add_capability(p, PCI_CAP_ID_PM, 0x40, 8, errp) < 0) return; pci_set_word(p->config + 0x42, 0xce03); pci_set_word(p->wmask + 0x44, 3);
    s->nic = qemu_new_nic(&red, &s->conf, object_get_typename(OBJECT(p)), DEVICE(p)->id, &DEVICE(p)->mem_reentrancy_guard, s); qemu_format_nic_info_str(qemu_get_queue(s->nic), s->conf.macaddr.a);
}
static void muere(PCIDevice *p) { Brcm *s = BRCM(p); qemu_del_nic(s->nic); }
static char *no_dice(Object *o, Error **errp) { return g_strdup(""); }
static void foto_linea(void *x, const char *zona, uint32_t d, uint32_t v) { fprintf(x, "%s|%x|%x\n", zona, d, v); }
static void orden(Object *o, const char *q, Error **errp)
{
    Brcm *s = BRCM(o); if (!s->b) return;
    if (g_str_has_prefix(q, "averia:")) bcm_averia(s->b, modo_de_averia(q)); else if (g_str_has_prefix(q, "grados:")) bcm_grados(s->b, atoi(q + 7)); else if (!strcmp(q, "cuenta")) cuenta(s); else if (g_str_has_prefix(q, "foto:")) { FILE *f = fopen(q + 5, "w"); if (f) { bcm_foto(s->b, foto_linea, f); fclose(f); } } else error_setg(errp, "no se entiende");
}
static const VMStateDescription vm = { .name = TYPE_BRCM, .unmigratable = 1 };
static const Property props[] = {
    DEFINE_NIC_PROPERTIES(Brcm, conf), DEFINE_PROP_UINT32("enlace", Brcm, enlace, 11), DEFINE_PROP_UINT32("grados", Brcm, grados, 50), DEFINE_PROP_UINT32("tardona", Brcm, tardona, 0), DEFINE_PROP_UINT32("aparato", Brcm, aparato, 0x432b),
    DEFINE_PROP_STRING("ajeno", Brcm, ajeno), DEFINE_PROP_STRING("quiere", Brcm, quiere), DEFINE_PROP_STRING("sino", Brcm, sino), DEFINE_PROP_STRING("placa", Brcm, placa),
    DEFINE_PROP_BOOL("cristal", Brcm, cristal, true), DEFINE_PROP_BOOL("usada", Brcm, usada, false), DEFINE_PROP_BOOL("dormida", Brcm, dormida, false), DEFINE_PROP_BOOL("unacola", Brcm, unacola, false), DEFINE_PROP_BOOL("terco", Brcm, terco, false), DEFINE_PROP_STRING("programa", Brcm, programa), DEFINE_PROP_STRING("averia", Brcm, averia), DEFINE_PROP_STRING("traza", Brcm, traza), DEFINE_PROP_STRING("diario", Brcm, diario) };
static void clase(ObjectClass *k, const void *x)
{
    DeviceClass *d = DEVICE_CLASS(k); PCIDeviceClass *p = PCI_DEVICE_CLASS(k); p->realize = nace; p->exit = muere; p->config_read = c_lee; p->config_write = c_escribe; p->vendor_id = 0x14E4; p->device_id = 0x432B; p->revision = 1; p->class_id = PCI_CLASS_NETWORK_OTHER;
    p->subsystem_vendor_id = 0x106B; p->subsystem_id = 0x008D; d->vmsd = &vm; d->desc = "WiFi Broadcom BCM4322 de los MacBook, de mentira"; device_class_set_legacy_reset(d, reinicio); device_class_set_props(d, props); set_bit(DEVICE_CATEGORY_NETWORK, d->categories);
    object_class_property_add_str(k, "orden", no_dice, orden);
}
static const TypeInfo tipo = { .name = TYPE_BRCM, .parent = TYPE_PCI_DEVICE, .instance_size = sizeof(Brcm), .class_init = clase, .interfaces = (const InterfaceInfo[]){ { INTERFACE_CONVENTIONAL_PCI_DEVICE }, { } } };
static void registra(void) { type_register_static(&tipo); }
type_init(registra)
