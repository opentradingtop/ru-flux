/* El teclado y el panel tactil de un MacBook, de mentira, para QEMU (tools/pruebas/camara/LEEME.md). Codigo propio; se compila dentro de una
 * copia de QEMU que no se publica. Tres interfaces, como los de verdad: el teclado, el panel (que solo habla si se le pide contar los dedos)
 * y el raton que es mientras no se le pida.
 *   -device usb-macbook,id=m,bus=x.0[,modelo=0x0237][,europeo=1][,numero=0][,debug=1]
 * Los informes del teclado llevan delante un numero, como se le vio al de 2009 de verdad (05ac:0237) el 24/12/2026: diez bytes, y el primero nunca a cero.
 * Que el numero sea el 1, y que Expulsar y Fn vayan en el ultimo byte, es una suposicion. Con numero=0 no lo llevan, y Expulsar y Fn ocupan un byte cada una.
 * Se maneja desde el monitor:  qom-set /machine/peripheral/m orden ...
 *   t:00003a00000000000000                 un informe del teclado (10 bytes en hexadecimal, como si no llevara numero)
 *   g:MS:HUNDIDO:x,y,x2,y2[;...]           cada dedo va de un sitio a otro, en decimas de mm desde arriba a la izquierda, y se levanta
 * Las ordenes se hacen una detras de otra. El panel manda 125 paquetes por segundo. */
#include "qemu/osdep.h"
#include "qemu/module.h"
#include "qemu/timer.h"
#include "qapi/error.h"
#include "hw/usb/usb.h"
#include "migration/vmstate.h"
#include "desc.h"
#include "hw/core/qdev-properties.h"
#include "qom/object.h"

#define W16(n) (n) & 255, (n) >> 8
enum { T_FAB = 1, T_PROD };
static const USBDescStrings textos = { [T_FAB] = "Pruebas", [T_PROD] = "Teclado y panel de mentira" };
static const uint8_t TECLADO[] = { 0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x95, 0x01, 0x75, 0x08, 0x81, 0x01,
    0x95, 0x05, 0x75, 0x01, 0x05, 0x08, 0x19, 0x01, 0x29, 0x05, 0x91, 0x02, 0x95, 0x01, 0x75, 0x03, 0x91, 0x01, 0x95, 0x06, 0x75, 0x08, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x05, 0x07, 0x19, 0x00,
    0x2A, 0xFF, 0x00, 0x81, 0x00, 0x05, 0x0C, 0x75, 0x01, 0x95, 0x01, 0x09, 0xB8, 0x25, 0x01, 0x81, 0x02, 0x95, 0x07, 0x81, 0x01, 0x05, 0xFF, 0x09, 0x03, 0x75, 0x08, 0x95, 0x01, 0x81, 0x02, 0xC0 };
static const uint8_t NUMERADO[] = { 0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x85, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x95, 0x01, 0x75, 0x08, 0x81, 0x01,
    0x95, 0x05, 0x75, 0x01, 0x05, 0x08, 0x19, 0x01, 0x29, 0x05, 0x91, 0x02, 0x95, 0x01, 0x75, 0x03, 0x91, 0x01, 0x95, 0x06, 0x75, 0x08, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x05, 0x07, 0x19, 0x00,
    0x2A, 0xFF, 0x00, 0x81, 0x00, 0x05, 0x0C, 0x75, 0x01, 0x95, 0x01, 0x09, 0xB8, 0x25, 0x01, 0x81, 0x02, 0x05, 0xFF, 0x09, 0x03, 0x81, 0x02, 0x95, 0x06, 0x81, 0x01, 0xC0 };
/* lo que manda el panel no lo describe: solo dice que son 64 bytes de algo suyo */
static const uint8_t PANEL[] = { 0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x09, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x40, 0x81, 0x02, 0xC0 };
static const uint8_t RATON[] = { 0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x09, 0x01, 0xA1, 0x00, 0x05, 0x09, 0x19, 0x01, 0x29, 0x03, 0x15, 0x00, 0x25, 0x01, 0x85, 0x02, 0x95, 0x03, 0x75, 0x01, 0x81, 0x02, 0x95, 0x01,
    0x75, 0x05, 0x81, 0x01, 0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x15, 0x81, 0x25, 0x7F, 0x75, 0x08, 0x95, 0x02, 0x81, 0x06, 0xC0, 0xC0 };

#define HID(pais, n) (USBDescOther[]){ { .data = (const uint8_t[]){ 9, 0x21, 0x11, 0x01, pais, 1, 0x22, W16(n) } } }
#define AVISO(dir, paquete, cada) (USBDescEndpoint[]){ { .bEndpointAddress = dir, .bmAttributes = 3, .wMaxPacketSize = paquete, .bInterval = cada } }
#define APARATO(nombre, pais, teclado) \
static const USBDescIface nombre##_ifs[] = { \
    { .bInterfaceNumber = 0, .bNumEndpoints = 1, .bInterfaceClass = 3, .bInterfaceSubClass = 1, .bInterfaceProtocol = 1, .ndesc = 1, .descs = HID(pais, sizeof teclado), .eps = AVISO(0x83, 10, 8) }, \
    { .bInterfaceNumber = 1, .bNumEndpoints = 1, .bInterfaceClass = 3, .ndesc = 1, .descs = HID(0, sizeof PANEL), .eps = AVISO(0x81, 64, 2) }, \
    { .bInterfaceNumber = 2, .bNumEndpoints = 1, .bInterfaceClass = 3, .bInterfaceSubClass = 1, .bInterfaceProtocol = 2, .ndesc = 1, .descs = HID(0, sizeof RATON), .eps = AVISO(0x84, 8, 8) } }; \
static const USBDescDevice nombre = { .bcdUSB = 0x0200, .bMaxPacketSize0 = 8, .bNumConfigurations = 1, .confs = (USBDescConfig[]){ \
    { .bNumInterfaces = 3, .bConfigurationValue = 1, .bmAttributes = USB_CFG_ATT_ONE, .bMaxPower = 20, .nif = 3, .ifs = nombre##_ifs } } }; \
static const USBDesc nombre##_desc = { .id = { .idVendor = 0x05AC, .idProduct = 0x0237, .bcdDevice = 0x0077, .iManufacturer = T_FAB, .iProduct = T_PROD }, .full = &nombre, .str = textos }
APARATO(americano, 33, TECLADO); APARATO(europeo, 13, TECLADO); APARATO(americano_n, 33, NUMERADO); APARATO(europeo_n, 13, NUMERADO);

#define TYPE_USB_MACBOOK "usb-macbook"
OBJECT_DECLARE_SIMPLE_TYPE(Mac, USB_MACBOOK)
typedef struct { int tipo, ms, hundido, n, d[11][4]; uint8_t t[10]; } Hace;
struct Mac {
    USBDevice dev; uint32_t modelo, eu, numero, debug; USBDesc desc;
    QEMUTimer *reloj; int64_t empezo; GQueue *cola;
    uint8_t teclas[10], raton[4], trozo[512], trato[8]; bool hay_t, hay_r, cuenta, puesto_raton; int n, van, protocolo, ax, ay, avisos, dichos;
};
static int64_t ya(void) { return qemu_clock_get_ms(QEMU_CLOCK_VIRTUAL); }
static int tipo(Mac *s) { int m = s->modelo; return m < 0x0236 ? 1 : m >= 0x0290 ? 3 : m >= 0x0272 ? 4 : 2; }
static void avisa(Mac *s, int ep) { usb_wakeup(usb_ep_get(&s->dev, USB_TOKEN_IN, ep), 0); }

/* RU_MACBOOK, una o varias separadas por comas:
 *   mudo       no manda nada por sus canales, aunque contesta si se le pregunta que teclas tiene pulsadas
 *   torpe      dice que si a contar los dedos, pero entonces no manda nada
 *   sinteclas  las teclas no salen por su canal; el panel si
 *   basura     si se le pregunta que teclas tiene pulsadas, contesta siempre que Intro; por su canal salen las de verdad
 *   calla=N    tras N paquetes con dedos se calla del todo, hasta que se le vuelve a poner de raton */
static int cuanto(const char *que)
{
    size_t n = strlen(que);
    for (const char *e = getenv("RU_MACBOOK"); e && *e; e = strchr(e, ','), e = e ? e + 1 : e) {
        if (!strncmp(e, que, n) && (!e[n] || e[n] == ',' || e[n] == '=')) return e[n] == '=' ? atoi(e + n + 1) : 1;
    }
    return 0;
}
static bool es(const char *que) { return cuanto(que) != 0; }
static bool mudo(void) { return es("mudo"); }
/* un informe del teclado, como sale por el cable */
static int informe(Mac *s, uint8_t *b)
{
    if (!s->protocolo || !s->numero) { memcpy(b, s->teclas, 10); return s->protocolo ? 10 : 8; }
    b[0] = 1; memcpy(b + 1, s->teclas, 8); b[9] = (s->teclas[8] & 1) | (s->teclas[9] ? 2 : 0); return 10;
}
static void pinta(Mac *s, Hace *h, int parte, int n)
{
    static const int CABEZA[5] = { 0, 26, 30, 38, 46 }, BOTON[5] = { 0, 0, 15, 23, 31 };
    int t = tipo(s), cada = t == 4 ? 30 : 28, salta = t == 4 ? 2 : 0;
    if (!s->cuenta) {                                   /* como raton: lo que se mueve el primer dedo */
        int x = h->d[0][0] + (h->d[0][2] - h->d[0][0]) * parte / 256, y = h->d[0][1] + (h->d[0][3] - h->d[0][1]) * parte / 256;
        uint8_t b[4] = { 2, n ? h->hundido : 0, parte && n ? x - s->ax : 0, parte && n ? y - s->ay : 0 };
        s->ax = x; s->ay = y; memcpy(s->raton, b, 4); s->hay_r = true; avisa(s, 4); return;
    }
    if (es("torpe")) return;
    memset(s->trozo, 0, sizeof s->trozo); s->trozo[0] = 2; s->van = 0; s->n = CABEZA[t] + n * cada;
    if (t == 1) { uint8_t b[4] = { 2, n ? h->hundido : 0, 0, 0 }; if (memcmp(b, s->raton, 4)) { memcpy(s->raton, b, 4); s->hay_r = true; avisa(s, 4); } }
    else s->trozo[BOTON[t]] = n ? h->hundido : 0;
    for (int i = 0; i < n; i++) {
        uint8_t *p = s->trozo + CABEZA[t] + i * cada + salta; const int *d = h->d[(i + parte / 40) % n];   /* cambian de orden */
        int x = d[0] * 256 + (d[2] - d[0]) * parte, y = d[1] * 256 + (d[3] - d[1]) * parte;
        /* limites de los modelos de esta prueba: 0223, 0237, 0263, 0291 y 0273 */
        int L[5][4] = { { 0 }, { -4824, 5342, -172, 5820 }, { -4460, 5166, -75, 6700 }, { -4620, 5140, -150, 6600 }, { -4828, 5345, -203, 6803 } };
        if (s->modelo >= 0x0252 && s->modelo <= 0x0264) { L[2][0] = -4750; L[2][1] = 5280; L[2][2] = -150; L[2][3] = 6730; }
        const int *l = L[t]; stw_le_p(p + 2, l[0] + (int64_t)x * (l[1] - l[0]) / 1050 / 256); stw_le_p(p + 4, l[3] - (int64_t)y * (l[3] - l[2]) / 750 / 256); stw_le_p(p + 16, 300);
    }
    avisa(s, t >= 3 ? 1 : 1);
}
static void late(void *o)
{
    Mac *s = o; Hace *h = g_queue_peek_head(s->cola); if (!h) return;
    int64_t t = ya(); if (!s->empezo) s->empezo = t;
    if (h->tipo == 't') { memcpy(s->teclas, h->t, 10); s->hay_t = true; avisa(s, 3); }
    else {
        int64_t va = t - s->empezo; bool fin = va > h->ms;
        pinta(s, h, h->ms ? MIN(va, h->ms) * 256 / h->ms : 256, fin ? 0 : h->n);
        if (!fin) { timer_mod(s->reloj, t + 8); return; }
    }
    g_free(g_queue_pop_head(s->cola)); s->empezo = 0; if (!g_queue_is_empty(s->cola)) timer_mod(s->reloj, t + 30);
}
static char *lee_orden(Object *o, Error **e) { return g_strdup(""); }
static void pon_orden(Object *o, const char *v, Error **e)
{
    Mac *s = USB_MACBOOK(o); Hace *h = g_new0(Hace, 1); int va = 0; h->tipo = v[0];
    if (v[0] == 't') { if (strlen(v) != 22) goto mal; for (int i = 0; i < 10; i++) { unsigned b; if (sscanf(v + 2 + i * 2, "%2x", &b) != 1) goto mal; h->t[i] = b; } }
    else if (v[0] == 'g') {
        if (sscanf(v, "g:%d:%d:%n", &h->ms, &h->hundido, &va) < 2 || !va) goto mal;
        for (const char *p = v + va; *p && h->n < 11; p += va, p += *p == ';', h->n++) { int *d = h->d[h->n]; if (va = 0, sscanf(p, "%d,%d,%d,%d%n", d, d + 1, d + 2, d + 3, &va) < 4) goto mal; }
    } else goto mal;
    bool sola = g_queue_is_empty(s->cola); g_queue_push_tail(s->cola, h); if (sola) timer_mod(s->reloj, ya() + 1);
    return;
mal: g_free(h); error_setg(e, "no entiendo la orden \"%s\"", v);
}
static void mac_control(USBDevice *dev, USBPacket *p, int request, int value, int index, int length, uint8_t *data)
{
    Mac *s = USB_MACBOOK(dev); int t = tipo(s), valor = t == 4 ? 0x0302 : 0x0300, iface = t == 4 ? 2 : 0, n = t == 4 ? 2 : 8, cual = t == 4 ? 1 : 0;
    if (s->debug) fprintf(stderr, "macbook: pide %x %x %x %d (%02x %02x)\n", request, value, index, length, length ? data[0] : 0, length > 1 ? data[1] : 0);
    if (usb_desc_handle_control(dev, p, request, value, index, length, data) >= 0) return;
    switch (request) {
    case InterfaceRequest | USB_REQ_GET_DESCRIPTOR: {
        const uint8_t *d[3] = { s->numero ? NUMERADO : TECLADO, PANEL, RATON }; const int m[3] = { s->numero ? sizeof NUMERADO : sizeof TECLADO, sizeof PANEL, sizeof RATON };
        if (value != 0x2200 || index > 2) goto no;
        length = MIN(length, m[index]); memcpy(data, d[index], length); p->actual_length = length; break; }
    case ClassInterfaceOutRequest | 0x0A: break;
    case ClassInterfaceOutRequest | 0x0B: if (index == 0) s->protocolo = value; break;
    case ClassInterfaceRequest | 0x01:
        if ((value == 0x0100 || (value == 0x0101 && s->numero)) && index == 0) {      /* sin decir el numero, como contesto el de verdad: ceros */
            uint8_t b[10]; int n = informe(s, b); if (value == 0x0100 && s->numero) memset(b, 0, 10);
            if (es("basura")) b[2 + s->numero] = 0x28;
            length = MIN(length, n); memcpy(data, b, length); p->actual_length = length; break; }
        if (t == 3 || value != valor || index != iface || length != n) goto no;
        memcpy(data, s->trato, n); p->actual_length = n; break;
    case ClassInterfaceOutRequest | 0x09:
        if (value >> 8 == 2 && index == 0) {
            if ((value & 255) != s->numero || length != 1 + (int)s->numero || (s->numero && data[0] != 1)) fprintf(stderr, "macbook: FALLO: esas luces no son del informe %d\n", s->numero);
            else fprintf(stderr, "macbook: luces %d\n", data[s->numero]);
            break; }
        if (t == 3 || value != valor || index != iface || length != n) goto no;
        for (int i = 0; i < n; i++) if (i != cual && data[i] != s->trato[i]) { fprintf(stderr, "macbook: FALLO: ha cambiado el byte %d\n", i); goto no; }
        s->trato[cual] = data[cual];
        if (data[cual] == (t == 4 ? 0 : 8)) { s->cuenta = false; s->puesto_raton = true; } else if (data[cual] == 1) s->cuenta = s->puesto_raton;   /* solo si antes se ha puesto de raton */
        if (!s->cuenta) s->dichos = 0;
        fprintf(stderr, "macbook: %s\n", s->cuenta ? "cuenta los dedos" : "es un raton"); break;
    default: no:
        fprintf(stderr, "macbook: no a %x %x %x %d\n", request, value, index, length); p->status = USB_RET_STALL;
    }
}
static void mac_datos(USBDevice *dev, USBPacket *p)
{
    Mac *s = USB_MACBOOK(dev); int ep = p->ep->nr;
    if (p->pid != USB_TOKEN_IN) { p->status = USB_RET_STALL; return; }
    int calla = cuanto("calla");
    if (ep == 1 && s->avisos) { uint8_t b[2] = { 0x60, 3 - s->avisos-- }; usb_packet_copy(p, b, MIN(p->iov.size, 2)); return; }      /* al empezar: 6001 y 6002 */
    if (mudo() || (ep == 3 && es("sinteclas")) || (calla && s->dichos >= calla)) { p->status = USB_RET_NAK; return; }
    if (ep == 3 && s->hay_t) { uint8_t b[10]; int n = informe(s, b); usb_packet_copy(p, b, MIN(p->iov.size, n)); s->hay_t = false; return; }
    if (ep == 4 && s->hay_r) { usb_packet_copy(p, s->raton, MIN(p->iov.size, 4)); s->hay_r = false; return; }
    if (ep == 1 && s->van < s->n) { int n = MIN(p->iov.size, s->n - s->van); usb_packet_copy(p, s->trozo + s->van, n); s->van += n; s->dichos += s->van >= s->n; return; }
    p->status = USB_RET_NAK;
}
static void mac_reinicio(USBDevice *dev)
{
    Mac *s = USB_MACBOOK(dev); static const uint8_t T[8] = { 8, 0x21, 0x43, 0x65, 7, 6, 5, 4 }; memcpy(s->trato, T, 8);
    if (tipo(s) == 4) { s->trato[0] = 2; s->trato[1] = 0; }
    s->cuenta = tipo(s) == 3; s->puesto_raton = false; s->protocolo = 1; s->hay_t = s->hay_r = false; s->n = s->van = s->dichos = 0; s->avisos = 2;
}
static void mac_nace(USBDevice *dev, Error **errp)
{
    Mac *s = USB_MACBOOK(dev); s->desc = s->numero ? s->eu ? europeo_n_desc : americano_n_desc : s->eu ? europeo_desc : americano_desc; s->desc.id.idProduct = s->modelo; dev->usb_desc = &s->desc;
    usb_desc_init(dev); s->cola = g_queue_new(); s->reloj = timer_new_ms(QEMU_CLOCK_VIRTUAL, late, s); mac_reinicio(dev);
}
static void mac_muere(USBDevice *dev) { Mac *s = USB_MACBOOK(dev); timer_free(s->reloj); g_queue_free_full(s->cola, g_free); }

static const VMStateDescription mac_vm = { .name = TYPE_USB_MACBOOK, .unmigratable = 1 };
static const Property mac_prop[] = { DEFINE_PROP_UINT32("modelo", Mac, modelo, 0x0237), DEFINE_PROP_UINT32("europeo", Mac, eu, 0), DEFINE_PROP_UINT32("numero", Mac, numero, 1), DEFINE_PROP_UINT32("debug", Mac, debug, 0) };
static void mac_clase(ObjectClass *klass, const void *data)
{
    DeviceClass *dc = DEVICE_CLASS(klass); USBDeviceClass *k = USB_DEVICE_CLASS(klass);
    dc->vmsd = &mac_vm; device_class_set_props(dc, mac_prop); set_bit(DEVICE_CATEGORY_INPUT, dc->categories); object_class_property_add_str(klass, "orden", lee_orden, pon_orden);
    k->product_desc = "Teclado y panel de un MacBook, de mentira"; k->realize = mac_nace; k->unrealize = mac_muere; k->handle_attach = usb_desc_attach;
    k->handle_reset = mac_reinicio; k->handle_control = mac_control; k->handle_data = mac_datos;
}
static const TypeInfo mac_tipo = { .name = TYPE_USB_MACBOOK, .parent = TYPE_USB_DEVICE, .instance_size = sizeof(Mac), .class_init = mac_clase };
static void mac_registra(void) { type_register_static(&mac_tipo); }
type_init(mac_registra)
