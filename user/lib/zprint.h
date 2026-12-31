/* piezas comunes de la impresion: documento (zprint.c) y trazado para la impresora (ztrama.c) */
#pragma once
#include "z.h"
#include "zpdf.h"
enum { IT_PAGE = 1, IT_TEXT, IT_RECT, IT_LINE, IT_IMG, IT_PDF };
typedef struct { u8 t, font, rot, marca; float x, y, w, h, size, lw; u32 c, c2; u32 *px; int iw, ih; char *s; zpdf *pdf; } zpi;   /* IT_PDF: iw = pagina, w y h el hueco ya girado (rot: cuartos de vuelta a la derecha); w = 0: aun sin colocar. marca: 1, el numero de pagina que pone zp_flow; 2, el texto y los puntos son de otro documento */
struct zpdoc { zpi *it; int n, cap, pages; double pw, ph, mx, my; int aj; };
typedef struct { u8 *p; long n, cap; } ob_t;
void ob_add(ob_t *b, const void *s, long n); void ob_s(ob_t *b, const char *s); void ob_f(ob_t *b, const char *f, ...); void ob_c(ob_t *b, int c); void ob_be32(ob_t *b, u32 v); void ob_be16(ob_t *b, u32 v);
#define ZP_CANCELADO (-125)
int zp_cancelled(void); extern void (*zp_avance)(void *ctx, int pag, int total); extern void *zp_avance_ctx;   /* aviso de que pagina se esta preparando */
/* el librillo (rust/librillo, solo en 64 bits): otro documento con las paginas de o, de dos en dos en hojas apaisadas. Usa los textos y las imagenes de o, que no se
   puede soltar antes. pasada: 0, todas las caras; 1, los anversos; 2, los dorsos; 3, los dorsos empezando por la ultima hoja */
zpdoc *zp_librillo(zpdoc *o, const zpset *s, int pasada, int numera); int librillo_caras(int paginas, int pasada);
int zp_page_start(zpdoc *d, int pg); int zp_sel_page(const zpset *s, int pg); int zp_winansi(u32 c); u32 zp_gray(u32 c); double zp_adv(int font, u32 u), zp_ancho(int font, u32 u);   /* avance en milesimas: de la letra de contorno, y el que se usa (metricas de Helvetica y Times) */
/* las paginas de PDF se dibujan y copian a traves de esta tabla, para que solo lleven el motor los programas que las usan */
typedef struct { int (*draw)(zpdf *, int, const double *, u32 *, int, int, int, int (*)(void *), void *); int (*copy)(zpdf *, int, const zpcopia *, int **); int (*text)(zpdf *, int, void (*)(void *, u32, double, double, double, double), void *); void (*size)(zpdf *, int, double *, double *); } zpdfops; extern const zpdfops *zp_pdfops;
int zp_has(zpdoc *d, int pg, int t);   /* la pagina tiene algun elemento del tipo t */
void zp_pdfmat(zpdoc *d, zpi *e, double *m);   /* de puntos de la pagina PDF a puntos de la hoja */
const zout *zp_contorno(int font, u32 u); int zp_ps_page(zpdoc *d, const zpset *s, int pg, ob_t *b);
/* dibuja los elementos de la pagina en px (ya blanco); m: de puntos de la hoja a pixeles; bin: sin suavizado */
void zp_draw(zpdoc *d, int pg, const double *m, u32 *px, int w, int h, int bin, int (*stop)(void *), void *ctx);
/* trama de laser: 1 = negro. l: fila a tramar con filas validas desde l-4*st hasta l+4*st; c: medio periodo (4 = 106 lineas a 600 ppp); hx: 2 si x va al doble de resolucion */
void zp_trama(const u32 *l, int st, int w, int y, int c, int hx, u8 *o);
