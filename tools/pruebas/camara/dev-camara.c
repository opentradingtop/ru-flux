/* Camara USB (UVC 1.0) de mentira para QEMU, para probar la de Ru Flux sin el X220. Codigo propio; se compila dentro de una copia de
 * QEMU que no se publica (tools/pruebas/camara/LEEME.md). Se comporta como las de portatil de 2011: USB 2, YUY2 y JPEG, 640x480 y
 * 1280x720, seis anchos, un bit que cambia en cada imagen y paquetes que son solo la cabecera cuando no tiene nada que mandar.
 *   -device usb-camara,bus=x.0[,jpeg=ARCHIVO][,yuy2=ARCHIVO][,fallos=N][,isight=1|2][,debug=1]
 * jpeg: imagenes JPEG una detras de otra en un archivo; las repite. yuy2: lo mismo con imagenes YUY2 de 640x480
 * en vez de las barras; se vuelve a leer cada vez que se enciende. fallos: uno de cada N paquetes va mal o se pierde.
 * isight=1: la de un MacBook Pro de 2009 (05ac:8507), con sus cinco tamanos (160x120, 176x144, 320x240, 352x288 y 640x480, sin JPEG) y los bytes que
 * se le han visto estropeados: el identificador del formato, un ritmo imposible y una unidad que no existe. isight=2: una de antes, que manda en UYVY
 * (cada par de bytes, al reves) lo que no va en JPEG.
 * YUY2: barras de color y un cuadro blanco que avanza 8 puntos por imagen; los 4 primeros puntos llevan el numero de la imagen. */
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
#define D32(n) (n) & 255, ((n) >> 8) & 255, ((n) >> 16) & 255, (uint32_t)(n) >> 24
#define R30 333333
#define R15 666666
#define R10 1000000

enum { T_FAB = 1, T_PROD, T_NUM };
static const USBDescStrings textos = { [T_FAB] = "Pruebas", [T_PROD] = "Camara de mentira", [T_NUM] = "1" };

#define OTRO(...) { .length = sizeof((const uint8_t[]){__VA_ARGS__}), .data = (const uint8_t[]){__VA_ARGS__} }
#define CUADRO(tipo, n, w, h, r) OTRO(30, 0x24, tipo, n, 0, W16(w), W16(h), D32((w) * (h) * 16 * 10), D32((w) * (h) * 16 * 30), D32((w) * (h) * 2), D32(r), 1, D32(r))
#define CUADRO2(tipo, n, w, h, r, q) OTRO(34, 0x24, tipo, n, 0, W16(w), W16(h), D32((w) * (h) * 16 * 10), D32((w) * (h) * 16 * 30), D32((w) * (h) * 2), D32(r), 2, D32(r), D32(q))
#define VS(alt, paquete) { .bInterfaceNumber = 1, .bAlternateSetting = alt, .bNumEndpoints = 1, .bInterfaceClass = 0x0E, .bInterfaceSubClass = 2, \
    .eps = (USBDescEndpoint[]){ { .bEndpointAddress = 0x81, .bmAttributes = 5, .wMaxPacketSize = paquete, .bInterval = 1 } } }

/* las cuatro letras son el formato sin comprimir */
#define INTERFACES(L0, L1, L2, L3) { \
    { .bInterfaceNumber = 0, .bNumEndpoints = 1, .bInterfaceClass = 0x0E, .bInterfaceSubClass = 1, .ndesc = 4, .descs = (USBDescOther[]){ \
        OTRO(13, 0x24, 1, W16(0x0100), W16(13 + 18 + 9 + 11), D32(30000000), 1, 1),                                                       \
        OTRO(18, 0x24, 2, 1, W16(0x0201), 0, 0, W16(0), W16(0), W16(0), 3, 0, 0, 0),                                                      \
        OTRO(11, 0x24, 5, 2, 1, W16(0), 2, W16(0), 0),                                                                                    \
        OTRO(9, 0x24, 3, 3, W16(0x0101), 0, 2, 0) },                                                                                      \
      .eps = (USBDescEndpoint[]){ { .bEndpointAddress = 0x83, .bmAttributes = 3, .wMaxPacketSize = 16, .bInterval = 6 } } },              \
    { .bInterfaceNumber = 1, .bInterfaceClass = 0x0E, .bInterfaceSubClass = 2, .ndesc = 9, .descs = (USBDescOther[]){                     \
        OTRO(15, 0x24, 1, 2, W16(15 + 27 + 34 + 30 + 6 + 11 + 34 + 30 + 6), 0x81, 0, 3, 0, 0, 0, 1, 0, 0),                                \
        OTRO(27, 0x24, 4, 1, 2, L0, L1, L2, L3, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71, 16, 1, 0, 0, 0, 0),                 \
        CUADRO2(5, 1, 640, 480, R30, R15), CUADRO(5, 2, 1280, 720, R10), OTRO(6, 0x24, 13, 1, 1, 4),                                      \
        OTRO(11, 0x24, 6, 2, 2, 1, 1, 0, 0, 0, 0),                                                                                        \
        CUADRO2(7, 1, 640, 480, R30, R15), CUADRO(7, 2, 1280, 720, R30), OTRO(6, 0x24, 13, 1, 1, 4) } },                                  \
    VS(1, 0x0080), VS(2, 0x0200), VS(3, 0x0400), VS(4, 0x0B20), VS(5, 0x0C00), VS(6, 0x1400),                                             \
}
static const USBDescIface interfaces[] = INTERFACES('Y', 'U', 'Y', '2'), interfaces_uyvy[] = INTERFACES('U', 'Y', 'V', 'Y');
#define CUADRO11(n, w, h, r) OTRO(70, 0x24, 5, n, 0, W16(w), W16(h), D32(24576000), D32(147456000), D32((w) * (h) * 2), D32(R30), 11, D32(r), D32(363636), D32(400000), \
    D32(444444), D32(500000), D32(571428), D32(666667), D32(800000), D32(1000000), D32(1333333), D32(2000000))
#define VS2(alt, paquete) { .bInterfaceNumber = 1, .bAlternateSetting = alt, .bNumEndpoints = 1, .bInterfaceClass = 0x0E, .bInterfaceSubClass = 2, \
    .eps = (USBDescEndpoint[]){ { .bEndpointAddress = 0x82, .bmAttributes = 5, .wMaxPacketSize = paquete, .bInterval = 1 } } }
static const USBDescIface interfaces_isight[] = {
    { .bInterfaceNumber = 0, .bNumEndpoints = 1, .bInterfaceClass = 0x0E, .bInterfaceSubClass = 1, .ndesc = 4, .descs = (USBDescOther[]){
        OTRO(13, 0x24, 1, W16(0x0100), W16(51), D32(4000000), 1, 1),
        OTRO(18, 0x24, 2, 1, W16(0x0201), 0, 0, W16(0), W16(0), W16(0), 3, 0x0A, 0, 0),
        OTRO(9, 0x24, 3, 2, W16(0x0101), 0, 170, 0),
        OTRO(11, 0x24, 5, 3, 1, W16(0), 2, W16(0x157F), 0) },
      .eps = (USBDescEndpoint[]){ { .bEndpointAddress = 0x81, .bmAttributes = 3, .wMaxPacketSize = 8, .bInterval = 6 } } },
    { .bInterfaceNumber = 1, .bInterfaceClass = 0x0E, .bInterfaceSubClass = 2, .ndesc = 8, .descs = (USBDescOther[]){
        OTRO(14, 0x24, 1, 1, W16(14 + 27 + 5 * 70 + 6), 0x82, 0, 2, 2, 0, 0, 1, 27),
        OTRO(27, 0x24, 4, 1, 5, 'Y', 'U', 'Y', '2', 0, 0, 0x10, 0, 0x80, 0, 0, 0, 0, 0x35, 0x9B, 0x71, 16, 5, 0, 0, 0, 0),
        CUADRO11(1, 160, 120, R30), CUADRO11(2, 176, 144, R30), CUADRO11(3, 320, 240, R30), CUADRO11(4, 352, 288, R30), CUADRO11(5, 640, 480, 3758429717u),
        OTRO(6, 0x24, 13, 1, 1, 1) } },
    VS2(1, 0x0080), VS2(2, 0x0200), VS2(3, 0x0400), VS2(4, 0x0B00), VS2(5, 0x0C00), VS2(6, 0x1380), VS2(7, 0x1400),
    { .bInterfaceNumber = 2, .bInterfaceClass = 0xFF },
};
static const USBDescDevice aparato = {
    .bcdUSB = 0x0200, .bDeviceClass = 0xEF, .bDeviceSubClass = 2, .bDeviceProtocol = 1, .bMaxPacketSize0 = 64, .bNumConfigurations = 1,
    .confs = (USBDescConfig[]){ { .bNumInterfaces = 2, .bConfigurationValue = 1, .bmAttributes = USB_CFG_ATT_ONE, .bMaxPower = 125, .nif_groups = 1,
        .if_groups = (USBDescIfaceAssoc[]){ { .bFirstInterface = 0, .bInterfaceCount = 2, .bFunctionClass = 0x0E, .bFunctionSubClass = 3, .nif = ARRAY_SIZE(interfaces), .ifs = interfaces } } } },
};
static const USBDescDevice aparato_isight = {
    .bcdUSB = 0x0200, .bDeviceClass = 0xEF, .bDeviceSubClass = 2, .bDeviceProtocol = 1, .bMaxPacketSize0 = 64, .bNumConfigurations = 1,
    .confs = (USBDescConfig[]){ { .bNumInterfaces = 3, .bConfigurationValue = 1, .bmAttributes = USB_CFG_ATT_ONE, .bMaxPower = 125, .nif_groups = 1,
        .if_groups = (USBDescIfaceAssoc[]){ { .bFirstInterface = 0, .bInterfaceCount = 2, .bFunctionClass = 0x0E, .bFunctionSubClass = 3, .nif = ARRAY_SIZE(interfaces_isight), .ifs = interfaces_isight } } } },
};
static const USBDescDevice aparato_uyvy = {
    .bcdUSB = 0x0200, .bDeviceClass = 0xEF, .bDeviceSubClass = 2, .bDeviceProtocol = 1, .bMaxPacketSize0 = 64, .bNumConfigurations = 1,
    .confs = (USBDescConfig[]){ { .bNumInterfaces = 2, .bConfigurationValue = 1, .bmAttributes = USB_CFG_ATT_ONE, .bMaxPower = 125, .nif_groups = 1,
        .if_groups = (USBDescIfaceAssoc[]){ { .bFirstInterface = 0, .bInterfaceCount = 2, .bFunctionClass = 0x0E, .bFunctionSubClass = 3, .nif = ARRAY_SIZE(interfaces_uyvy), .ifs = interfaces_uyvy } } } },
};
static const USBDesc camara_desc = {
    .id = { .idVendor = 0x04F2, .idProduct = 0xB217, .bcdDevice = 0x0100, .iManufacturer = T_FAB, .iProduct = T_PROD, .iSerialNumber = T_NUM },
    .high = &aparato, .str = textos,
};
static const USBDesc isight_desc = {
    .id = { .idVendor = 0x05AC, .idProduct = 0x8507, .bcdDevice = 0x0100, .iManufacturer = T_FAB, .iProduct = T_PROD, .iSerialNumber = T_NUM },
    .high = &aparato_isight, .str = textos,
};
static const USBDesc uyvy_desc = {
    .id = { .idVendor = 0x05AC, .idProduct = 0x8501, .bcdDevice = 0x0100, .iManufacturer = T_FAB, .iProduct = T_PROD, .iSerialNumber = T_NUM },
    .high = &aparato_uyvy, .str = textos,
};
static const uint32_t ANCHO[7] = { 0, 128, 512, 1024, 1600, 2048, 3072 }, ANCHO_ISIGHT[8] = { 0, 128, 512, 1024, 1536, 2048, 2688, 3072 };
static const uint16_t MIDE[6][2] = { { 0 }, { 160, 120 }, { 176, 144 }, { 320, 240 }, { 352, 288 }, { 640, 480 } };   /* los tamanos de la iSight */

#define TYPE_USB_CAMARA "usb-camara"
OBJECT_DECLARE_SIMPLE_TYPE(Camara, USB_CAMARA)
struct Camara {
    USBDevice dev;
    char *jpeg, *yuy2; uint32_t fallos, debug, isight;
    uint8_t *vistas; size_t vistas_n;           /* el archivo de YUY2 */
    uint8_t *fotos; size_t fotos_n, foto;       /* el archivo de JPEG y por donde va */
    uint8_t trato[26];
    int alt; bool en_marcha;
    uint8_t *im; size_t im_n, van; uint32_t num, paquetes; uint8_t vez; int64_t toca;
};

static int lado(Camara *s, int *h) { if (s->isight == 1) { *h = MIDE[s->trato[3]][1]; return MIDE[s->trato[3]][0]; } bool g = s->trato[3] == 2; *h = g ? 720 : 480; return g ? 1280 : 640; }
static void hace_barras(Camara *s)
{
    const size_t una = 640 * 480 * 2;
    if (s->vistas && s->trato[3] == (s->isight == 1 ? 5 : 1)) { s->im_n = una; s->im = g_realloc(s->im, una); memcpy(s->im, s->vistas + s->num % (s->vistas_n / una) * una, una); return; }
    static const uint8_t C[8][3] = { {235,128,128}, {210,16,146}, {170,166,16}, {145,54,34}, {106,202,222}, {81,90,240}, {41,240,110}, {16,128,128} };
    int h, w = lado(s, &h), x0 = s->num * 8 % (w - 64);
    s->im_n = w * h * 2; s->im = g_realloc(s->im, s->im_n);
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x += 2) {
        const uint8_t *c = C[x * 8 / w]; bool b = x >= x0 && x < x0 + 64 && y >= h / 2 - 32 && y < h / 2 + 32; uint8_t *p = s->im + (y * w + x) * 2;
        p[0] = p[2] = b ? 235 : c[0]; p[1] = b ? 128 : c[1]; p[3] = b ? 128 : c[2];
    }
    stl_le_p(s->im, s->num);
}
static void barras(Camara *s)
{
    hace_barras(s);
    if (s->isight == 2) for (size_t i = 0; i + 1 < s->im_n; i += 2) { uint8_t a = s->im[i]; s->im[i] = s->im[i + 1]; s->im[i + 1] = a; }
}
/* la siguiente del archivo: desde FFD8 hasta el FFD9 que va seguido de otro FFD8 o del final */
static void foto(Camara *s)
{
    if (!s->fotos) { s->im_n = 0; return; }
    size_t a = s->foto, b = a + 2;
    while (b + 1 < s->fotos_n && !(s->fotos[b] == 0xFF && s->fotos[b + 1] == 0xD9 && (b + 3 >= s->fotos_n || (s->fotos[b + 2] == 0xFF && s->fotos[b + 3] == 0xD8)))) b++;
    b = MIN(b + 2, s->fotos_n); s->im_n = b - a; s->im = g_realloc(s->im, s->im_n); memcpy(s->im, s->fotos + a, s->im_n); s->foto = b >= s->fotos_n ? 0 : b;
}
static uint32_t por_marco(Camara *s)
{
    if (s->isight == 1) { int h, w = lado(s, &h); return MIN(3072, w * h * 2 * (10000000LL / MAX(ldl_le_p(s->trato + 4), 1)) / 8000 + 12); }
    return s->trato[2] == 1 ? 3072 : 1024;
}
static void para(Camara *s) { s->en_marcha = false; s->van = s->im_n = 0; }

static void camara_control(USBDevice *dev, USBPacket *p, int request, int value, int index, int length, uint8_t *data)
{
    Camara *s = USB_CAMARA(dev);
    if (usb_desc_handle_control(dev, p, request, value, index, length, data) >= 0) return;
    int que = value >> 8; bool flujo = (index & 255) == 1 && (que == 1 || que == 2);
    switch (request) {
    case ClassInterfaceOutRequest | 0x01:
        if (!flujo || length < 26) goto no;
        if (s->isight == 1 && (data[2] != 1 || data[3] < 1 || data[3] > 5)) goto no;
        if (s->isight != 1 && (data[2] < 1 || data[2] > 2 || data[3] < 1 || data[3] > 2)) goto no;
        if ((data[2] == 2 && !s->fotos)) goto no;
        memcpy(s->trato, data, 8);
        { int h, w = lado(s, &h); uint32_t r = ldl_le_p(data + 4), bueno = s->isight == 1 ? (r < R30 ? R30 : MIN(r, 2000000)) : s->trato[3] == 1 ? (r > 500000 ? R15 : R30) : s->trato[2] == 1 ? R10 : R30; stl_le_p(s->trato + 4, bueno); stl_le_p(s->trato + 18, w * h * 2); stl_le_p(s->trato + 22, por_marco(s)); }
        if (s->debug && que == 2) fprintf(stderr, "camara: formato %d cuadro %d cada %u\n", s->trato[2], s->trato[3], ldl_le_p(s->trato + 4));
        break;
    case ClassInterfaceRequest | 0x81: case ClassInterfaceRequest | 0x82: case ClassInterfaceRequest | 0x83: case ClassInterfaceRequest | 0x87:
        if (!flujo) goto no;
        length = MIN(length, 26); memcpy(data, s->trato, length); p->actual_length = length; break;
    default: no:
        if (s->debug) fprintf(stderr, "camara: no a %x %x %x %d\n", request, value, index, length);
        p->status = USB_RET_STALL;
    }
}
static void camara_interfaz(USBDevice *dev, int iface, int old, int value)
{
    Camara *s = USB_CAMARA(dev); if (iface != 1) return;
    if (s->debug) fprintf(stderr, "camara: ajuste %d\n", value);
    if (value && s->yuy2) { g_free(s->vistas); s->vistas = NULL; if (!g_file_get_contents(s->yuy2, (char **)&s->vistas, &s->vistas_n, NULL) || s->vistas_n < 640 * 480 * 2) { g_free(s->vistas); s->vistas = NULL; } }
    para(s); s->alt = value; s->en_marcha = value != 0; s->num = s->paquetes = 0; s->vez = 0; s->foto = 0; s->toca = qemu_clock_get_ns(QEMU_CLOCK_VIRTUAL);
}
static void camara_reinicio(USBDevice *dev) { Camara *s = USB_CAMARA(dev); para(s); s->alt = 0; }
static void camara_datos(USBDevice *dev, USBPacket *p)
{
    Camara *s = USB_CAMARA(dev);
    if (p->pid == USB_TOKEN_IN && p->ep->nr == (s->isight == 1 ? 1 : 3)) { p->status = USB_RET_NAK; return; }
    if (p->pid != USB_TOKEN_IN || p->ep->nr != (s->isight == 1 ? 2 : 1)) { p->status = USB_RET_STALL; return; }
    if (!s->en_marcha) return;                                                     /* vacio */
    int64_t t = qemu_clock_get_ns(QEMU_CLOCK_VIRTUAL);
    if (!s->im_n && t >= s->toca) {
        if (s->trato[2] == 1) barras(s); else foto(s);
        s->van = 0; s->toca = MAX(s->toca + ldl_le_p(s->trato + 4) * 100LL, t);
    }
    uint8_t c[12] = { 12, 0x80 | s->vez }; size_t n = 0;
    bool mal = s->im_n && s->fallos && ++s->paquetes % s->fallos == 0;
    if (s->im_n) {
        n = MIN(s->im_n - s->van, MIN(MIN(p->iov.size, (s->isight == 1 ? ANCHO_ISIGHT : ANCHO)[s->alt]), por_marco(s)) - 12);
        if (s->van + n == s->im_n) c[1] |= 2;
    }
    if (mal && s->paquetes / s->fallos % 2) c[1] |= 0x40;                           /* lo dice ella */
    if (mal && s->paquetes / s->fallos % 2 == 0) p->status = USB_RET_IOERROR;       /* o se pierde en el cable */
    else { usb_packet_copy(p, c, 12); if (n) usb_packet_copy(p, s->im + s->van, n); }
    s->van += n;
    if (s->im_n && s->van == s->im_n) { s->im_n = 0; s->num++; s->vez ^= 1; }
}
static void camara_nace(USBDevice *dev, Error **errp)
{
    Camara *s = USB_CAMARA(dev);
    if (s->jpeg && !g_file_get_contents(s->jpeg, (char **)&s->fotos, &s->fotos_n, NULL)) { error_setg(errp, "no se puede leer %s", s->jpeg); return; }
    if (s->fotos && (s->fotos_n < 4 || s->fotos[0] != 0xFF || s->fotos[1] != 0xD8)) { error_setg(errp, "%s no empieza por un JPEG", s->jpeg); return; }
    dev->usb_desc = s->isight == 1 ? &isight_desc : s->isight ? &uyvy_desc : &camara_desc; usb_desc_create_serial(dev); usb_desc_init(dev);
    s->trato[0] = 1; s->trato[2] = 1; s->trato[3] = s->isight == 1 ? 5 : 1; stl_le_p(s->trato + 4, R30); stl_le_p(s->trato + 18, 640 * 480 * 2); stl_le_p(s->trato + 22, 3072);
}
static void camara_muere(USBDevice *dev) { Camara *s = USB_CAMARA(dev); g_free(s->fotos); g_free(s->im); g_free(s->vistas); s->fotos = s->im = s->vistas = NULL; }

static const VMStateDescription camara_vm = { .name = TYPE_USB_CAMARA, .unmigratable = 1 };
static const Property camara_prop[] = {
    DEFINE_PROP_STRING("jpeg", Camara, jpeg), DEFINE_PROP_STRING("yuy2", Camara, yuy2), DEFINE_PROP_UINT32("fallos", Camara, fallos, 0), DEFINE_PROP_UINT32("debug", Camara, debug, 0), DEFINE_PROP_UINT32("isight", Camara, isight, 0),
};
static void camara_clase(ObjectClass *klass, const void *data)
{
    DeviceClass *dc = DEVICE_CLASS(klass); USBDeviceClass *k = USB_DEVICE_CLASS(klass);
    dc->vmsd = &camara_vm; device_class_set_props(dc, camara_prop); set_bit(DEVICE_CATEGORY_MISC, dc->categories);
    k->product_desc = "Camara de mentira"; k->realize = camara_nace; k->unrealize = camara_muere; k->handle_attach = usb_desc_attach; k->handle_reset = camara_reinicio;
    k->handle_control = camara_control; k->handle_data = camara_datos; k->set_interface = camara_interfaz;
}
static const TypeInfo camara_tipo = { .name = TYPE_USB_CAMARA, .parent = TYPE_USB_DEVICE, .instance_size = sizeof(Camara), .class_init = camara_clase };
static void camara_registra(void) { type_register_static(&camara_tipo); }
type_init(camara_registra)
