/* Una tarjeta WiFi Broadcom BCM4322 (la de los MacBook de 2008 a 2010) de mentira. No sabe nada de quien la usa: habla con el a traves de
 * struct bcm_fuera. La usan dev-brcm.c (QEMU) y las comprobaciones que se hacen en el Mac. Codigo propio, hecho con los mismos datos
 * publicos que el controlador: si un dato esta mal, esto no lo descubre; lo que descubre es que el controlador no los siga.
 * Es estricta a proposito: todo lo que una tarjeta de verdad no perdonaria lo dice con avisa("...") y lo cuenta en bcm_males(). */
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

struct bcm_envio { uint32_t ficha; uint8_t canal, v, v_reserva, cola; bool contestan; };
struct bcm_fuera {
    void *yo;
    uint64_t (*ahora)(void *yo);                                                  /* nanosegundos */
    void (*memoria)(void *yo, uint64_t dir, void *b, size_t n, bool escribe);     /* la del equipo */
    void (*emite)(void *yo, const struct bcm_envio *e, const uint8_t *t, size_t n);   /* una trama sale al aire; se contesta con bcm_salio */
    void (*avisa)(void *yo, const char *que);
};
struct bcm_gustos {
    uint8_t mac[6];
    uint32_t enlace_rev;      /* revision de la pieza PCI Express (11, la del MacBook Pro de 2009) */
    int32_t grados;           /* lo que marca su termometro */
    bool sin_cristal;         /* empieza con el cristal apagado */
    bool usada;               /* quien arranco el equipo la dejo en marcha */
    bool una_cola;            /* si las colas van cada una por su cuenta, no dice nada de lo que manda */
    uint32_t tardona;         /* cada cuantas tramas la longitud aparece un poco despues que el aviso */
    const uint32_t *programa; /* el que hay que cargarle, para comprobar que llega entero; NULL si no se sabe */
    size_t n_programa;        /* en palabras */
    const uint32_t *ajeno;    /* uno de otras tarjetas: con el se queda colgada nada mas empezar, como la de verdad con el de linux-firmware */
    size_t n_ajeno;
    int quiere, si_no;        /* como hay que ponerla en marcha para que ande, y que hace si no */
    bool otra_placa;          /* una placa con el amplificador dentro del chip; si no, como la del MacBook Pro de 2009, que lo lleva fuera */
    bool terco;               /* sus motores de llegada nunca dicen que esten parados, aunque lo esten */
};
enum { BCM_BIEN, BCM_CUELGA, BCM_MUDA, BCM_NO_PARA };                              /* averias */
enum { BCM_COMO_SEA, BCM_CORTA, BCM_ENTERA, BCM_NUNCA };                           /* quiere: sin tocar el reloj de la radio, como b43; o entera, como brcmsmac */
enum { BCM_NO_ARRANCA, BCM_NO_LEE, BCM_SORDA };                                    /* si_no */

typedef struct Bcm Bcm;
Bcm *bcm_nueva(const struct bcm_fuera *f, const struct bcm_gustos *g);
void bcm_enciende(Bcm *b);                                                        /* como recien conectada */
uint32_t bcm_lee(Bcm *b, uint32_t dir, int n);
void bcm_escribe(Bcm *b, uint32_t dir, int n, uint32_t v);
bool bcm_config(Bcm *b, int reg, uint32_t *v, bool escribe);                      /* los registros de configuracion que son suyos */
int bcm_oye(Bcm *b, uint8_t canal, uint8_t v, int8_t s0, int8_t s1, bool relleno, const uint8_t *t, size_t n);   /* 1: la ha oido */
void bcm_salio(Bcm *b, uint32_t ficha, int veces, bool llego);
uint64_t bcm_tic(Bcm *b);                                                         /* hace lo que toque; da cuando toca lo siguiente (0, nada) */
void bcm_averia(Bcm *b, int cual);
void bcm_grados(Bcm *b, int g);
unsigned bcm_males(Bcm *b);
bool bcm_en_marcha(Bcm *b);
/* para comparar como la dejan dos controladores: todo lo que se le ha escrito, con nombre y en orden */
void bcm_foto(Bcm *b, void (*di)(void *x, const char *zona, uint32_t dir, uint32_t v), void *x);
