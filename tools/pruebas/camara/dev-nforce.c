/* La red por cable de un MacBook de 2009 (NVIDIA MCP79, 10de:0ab0) de mentira para QEMU, para probar rust/nucleo/nforce.rs sin tener uno.
 * Codigo propio, con los mismos datos publicos que el controlador: si un dato esta mal, esto no lo descubre. Es estricta a proposito: no
 * mueve nada si no se le quita el sueno, no se la pone en marcha en orden o no va a la velocidad que ha acordado su PHY.
 *   -device nforce,netdev=x[,mbps=1000][,raros=N][,chip=0xc913][,debug=1]
 * Empieza como la deja un firmware: dormida, con el PHY en reinicio y apagado, y con la entrada y la salida a medio abrir.
 * El PHY es un Realtek 8211C (001cc913): no une si no se le hace su ajuste despues de cada reinicio. chip=0xc912: otro, que no lo necesita.
 * mbps: lo que ofrece el otro lado (1000, 100, 10). raros: uno de cada N paquetes llega precedido de uno estropeado y con el final no justo. */
#include "qemu/osdep.h"
#include "qemu/module.h"
#include "qemu/timer.h"
#include "qapi/error.h"
#include "hw/pci/pci_device.h"
#include "hw/core/qdev-properties.h"
#include "net/net.h"
#include "net/eth.h"
#include "migration/vmstate.h"
#include "qom/object.h"

#define TYPE_NFORCE "nforce"
OBJECT_DECLARE_SIMPLE_TYPE(Nforce, NFORCE)
struct Nforce {
    PCIDevice dev; MemoryRegion mem; NICState *nic; NICConf conf; uint32_t mbps, raros, debug;
    uint32_t r[0x1000 / 4]; uint16_t phy[32], pagina5; uint32_t chip; int64_t acordado; uint32_t sale, entra, nsale, nentra, tirados; bool anda;
};
#define R(o) s->r[(o) / 4]
#define DICE(...) do { if (s->debug) fprintf(stderr, "nforce: " __VA_ARGS__); } while (0)

static bool despierta(Nforce *s) { return !(R(0x600) & 0x0F11) && (R(0x26C) & 0x8000); }
static bool ajustado(Nforce *s) { return s->chip != 0xC913 || ((s->phy[0x11] & 8) && (s->pagina5 & 0x200)); }
static bool hay_cable(Nforce *s) { return ajustado(s) && !(s->phy[0] & 0x0C00) && !(R(0x600) & 4) && s->acordado && qemu_clock_get_ns(QEMU_CLOCK_VIRTUAL) >= s->acordado && !qemu_get_queue(s->nic)->link_down; }
static uint32_t velocidad(Nforce *s)   /* lo que ofrecen los dos */
{
    if (s->mbps >= 1000 && (s->phy[9] & 0x200) && (R(0xC0) & 0x10000000)) return 1000;
    return s->mbps >= 100 && (s->phy[4] & 0x100) ? 100 : 10;
}
/* que todo este como tiene que estar para que pase un paquete */
static bool pasa(Nforce *s, uint32_t puerta, const char *que)
{
    uint32_t v = velocidad(s), cod = v == 1000 ? 50 : v == 100 ? 100 : 1000, con = v == 1000 ? 2 : v == 100 ? 1 : 0;
    const char *mal = !despierta(s) ? "esta dormida" : !s->anda ? "no se la ha puesto en marcha" : !(R(puerta) & 1) ? "cerrada" : !hay_cable(s) ? "no hay cable" :
        R(0x110) != (0x10000 | cod) ? "no va a la velocidad acordada" : (R(0xC0) & 0x103) != con ? "la conexion con el PHY no es la acordada" : (R(0x80) & 2) ? "va de uno en uno" : NULL;
    if (mal) DICE("%s: %s\n", que, mal);
    return !mal;
}
static dma_addr_t lista(Nforce *s, uint32_t baja, uint32_t alta, uint32_t i) { return ((uint64_t)R(alta) << 32 | R(baja)) + i * 16; }

static void saca(Nforce *s)
{
    static uint8_t b[16384 + 1]; if (!pasa(s, 0x84, "salida")) return;
    uint32_t n = (R(0x108) & 0xFFFF) + 1;
    for (uint32_t k = 0; k < n; k++) {
        uint32_t a[4]; dma_addr_t d = lista(s, 0x100, 0x148, s->sale); pci_dma_read(&s->dev, d, a, 16); for (int i = 0; i < 4; i++) a[i] = le32_to_cpu(a[i]);
        if (!(a[3] & 0x80000000)) return;
        uint32_t l = (a[3] & 0x3FFF) + 1; if (!(a[3] & 0x20000000)) DICE("salida: el paquete no dice que acaba\n");
        else { pci_dma_read(&s->dev, (uint64_t)a[0] << 32 | a[1], b, l); if (l >= 60) { qemu_send_packet(qemu_get_queue(s->nic), b, l); s->nsale++; } else DICE("salida: %u bytes es poco\n", l); }
        a[3] = cpu_to_le32(a[3] & ~0x80000000); pci_dma_write(&s->dev, d + 12, a + 3, 4); s->sale = (s->sale + 1) % n; R(0) |= 0x10;
    }
}
static bool deja(Nforce *s, const uint8_t *b, size_t l, uint32_t como)
{
    uint32_t n = (R(0x108) >> 16) + 1, a[4]; dma_addr_t d = lista(s, 0x104, 0x14C, s->entra); pci_dma_read(&s->dev, d, a, 16); for (int i = 0; i < 4; i++) a[i] = le32_to_cpu(a[i]);
    if (!(a[3] & 0x80000000) || (a[3] & 0x3FFF) < l || R(0x90) < l) { s->tirados++; DICE("entrada: no hay sitio (%x, %u)\n", a[3], s->tirados); return false; }
    pci_dma_write(&s->dev, (uint64_t)a[0] << 32 | a[1], b, l); a[3] = cpu_to_le32(como | l); pci_dma_write(&s->dev, d + 12, a + 3, 4); s->entra = (s->entra + 1) % n; R(0) |= 2; return true;
}
static ssize_t llega(NetClientState *nc, const uint8_t *b, size_t l)
{
    Nforce *s = qemu_get_nic_opaque(nc); uint8_t m[6]; stl_le_p(m, R(0xA8)); stw_le_p(m + 4, R(0xAC)); static uint8_t c[2048]; static const uint8_t todos[6] = { 255, 255, 255, 255, 255, 255 };
    if (l > 1600 || !pasa(s, 0x94, "entrada")) return l;
    if (memcmp(b, todos, 6) && !((R(0x8C) & 0x20) && !memcmp(b, m, 6))) return l;       /* no es para nosotros */
    memset(c, 0, 64); memcpy(c, b, l); l = MAX(l, 60);
    if (s->raros && ++s->nentra % s->raros == 0) { deja(s, c, l, 0x60400000); deja(s, c, l + 1, 0x63000000); return l; }
    deja(s, c, l, 0x20000000); return l;
}

static uint16_t phy_lee(Nforce *s, int n)
{
    bool c = hay_cable(s); uint32_t v = velocidad(s); if (s->phy[0x1F] == 5 && n != 0x1F) return n == 1 ? s->pagina5 : 0;
    switch (n) {
    case 1: return 0x7949 | (c ? 0x24 : 0);
    case 5: return !c ? 0 : 0xC001 | (s->mbps >= 100 ? 0x1E0 : 0x60);
    case 10: return c && v == 1000 ? 0x3800 : 0;
    }
    return s->phy[n];
}
static void phy_orden(Nforce *s, uint32_t v)
{
    int quien = v >> 5 & 31, n = v & 31; if (R(0x600) & 0x0F15) { DICE("el PHY esta dormido\n"); R(0x194) = 0xFFFF; return; }
    if (quien != 1) { if (!(v & 0x400)) { R(0x194) = 0xFFFF; R(0x180) |= 1; } return; }
    if (!(v & 0x400)) { R(0x194) = phy_lee(s, n); return; }
    if (s->phy[0x1F] == 5 && n != 0x1F) { if (n == 1) s->pagina5 = R(0x194); return; }
    if ((n >= 1 && n <= 3) || n == 0x17) return;
    s->phy[n] = R(0x194);
    if (n == 0 && (s->phy[0] & 0x1200) == 0x1200) { s->phy[0] &= ~0x200; s->acordado = qemu_clock_get_ns(QEMU_CLOCK_VIRTUAL) + 1500 * SCALE_MS; DICE("PHY: acordando\n"); }
}
static void phy_de_cero(Nforce *s) { memset(s->phy, 0, sizeof s->phy); s->phy[0] = 0x1800; s->phy[2] = 0x001C; s->phy[3] = s->chip; s->phy[4] = 0x01E1; s->pagina5 = 0; s->acordado = 0; }

static uint64_t lee(void *o, hwaddr d, unsigned n) { Nforce *s = o; return R(d & 0xFFC); }
static void escribe(void *o, hwaddr d, uint64_t v, unsigned n)
{
    Nforce *s = o; d &= 0xFFC;
    switch (d) {
    case 0x000: case 0x130: case 0x180: R(d) &= ~v; return;
    case 0x034: if (v == 0xF3) { uint32_t con = R(0xC0); memset(s->r, 0, 0x180); R(0xC0) = con; s->anda = false; } return;
    case 0x144:
        R(d) = v & ~1u;
        if (v & 0x10) { s->sale = s->entra = 0; s->anda = false; }
        else if (v & 4) { }
        else if ((v & 0xC02300) != 0xC02200) DICE("mando: la forma de los avisos no es la suya (%x)\n", (unsigned)v);
        else if ((v & 3) == 3) DICE("mando: arrancar y mandar no van juntos\n");
        else if (v & 2) { s->anda = true; R(0x130) |= 0x80000000; DICE("en marcha\n"); }
        else if (v & 1) saca(s);
        return;
    case 0x190: phy_orden(s, v); return;
    case 0x600: if ((v & 4) && !(R(d) & 4)) phy_de_cero(s); R(d) = v; return;
    case 0x088: case 0x098: return;
    default: R(d) = v;
    }
}
static const MemoryRegionOps ops = { .read = lee, .write = escribe, .endianness = DEVICE_LITTLE_ENDIAN, .valid = { .min_access_size = 1, .max_access_size = 4 }, .impl = { .min_access_size = 4, .max_access_size = 4 } };
static void reinicio(DeviceState *d)
{
    Nforce *s = NFORCE(d); memset(s->r, 0, sizeof s->r); phy_de_cero(s); s->anda = false; s->sale = s->entra = 0;
    R(0xA8) = ldl_le_p(s->conf.macaddr.a); R(0xAC) = lduw_le_p(s->conf.macaddr.a + 4); R(0xC0) = 0x10000000; R(0x600) = 0x0F05; R(0x84) = R(0x94) = 1; R(0x04) = 0xDF;
}
static NetClientInfo red = { .type = NET_CLIENT_DRIVER_NIC, .size = sizeof(NICState), .receive = llega };
static void nace(PCIDevice *p, Error **errp)
{
    Nforce *s = NFORCE(p); memory_region_init_io(&s->mem, OBJECT(s), &ops, s, "nforce", 0x1000); pci_register_bar(p, 0, PCI_BASE_ADDRESS_SPACE_MEMORY, &s->mem);
    p->config[PCI_INTERRUPT_PIN] = 1; qemu_macaddr_default_if_unset(&s->conf.macaddr);
    s->nic = qemu_new_nic(&red, &s->conf, object_get_typename(OBJECT(p)), DEVICE(p)->id, &DEVICE(p)->mem_reentrancy_guard, s); qemu_format_nic_info_str(qemu_get_queue(s->nic), s->conf.macaddr.a);
}
static void muere(PCIDevice *p) { Nforce *s = NFORCE(p); DICE("mandados %u, tirados %u\n", s->nsale, s->tirados); qemu_del_nic(s->nic); }
static const VMStateDescription vm = { .name = TYPE_NFORCE, .unmigratable = 1 };
static const Property props[] = { DEFINE_NIC_PROPERTIES(Nforce, conf), DEFINE_PROP_UINT32("mbps", Nforce, mbps, 1000), DEFINE_PROP_UINT32("raros", Nforce, raros, 0), DEFINE_PROP_UINT32("chip", Nforce, chip, 0xC913), DEFINE_PROP_UINT32("debug", Nforce, debug, 0) };
static void clase(ObjectClass *k, const void *x)
{
    DeviceClass *d = DEVICE_CLASS(k); PCIDeviceClass *p = PCI_DEVICE_CLASS(k); p->realize = nace; p->exit = muere; p->vendor_id = 0x10DE; p->device_id = 0x0AB0; p->revision = 0xB1; p->class_id = PCI_CLASS_NETWORK_ETHERNET;
    d->vmsd = &vm; d->desc = "Red de los MacBook de 2009, de mentira"; device_class_set_legacy_reset(d, reinicio); device_class_set_props(d, props); set_bit(DEVICE_CATEGORY_NETWORK, d->categories);
}
static const TypeInfo tipo = { .name = TYPE_NFORCE, .parent = TYPE_PCI_DEVICE, .instance_size = sizeof(Nforce), .class_init = clase, .interfaces = (const InterfaceInfo[]){ { INTERFACE_CONVENTIONAL_PCI_DEVICE }, { } } };
static void registra(void) { type_register_static(&tipo); }
type_init(registra)
