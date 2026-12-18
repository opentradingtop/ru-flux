/* Motor de documentos: trazados (zras.c), letras de contorno (zletra.c), descompresores de imagen (zimgd.c) y PDF (zpdf.c).
   Lo usan el Lector PDF y la impresion (zprint.c). Todo es codigo propio; las letras son datos de user/res/letra-*.ttf. */
#pragma once
#include "z.h"
/* tope de puntos de una imagen: en los equipos de 32 bits el tamano en bytes tiene que caber en un size_t */
#define ZP_MAXPX (sizeof(void *) == 8 ? (i64)400000000 : (i64)100000000)
#define ZP_GRANDE(a, b) ((i64)(a) * (b) > ZP_MAXPX)

/* ---------- trazados en pixeles (y hacia abajo), con las curvas ya convertidas en segmentos ---------- */
typedef struct { float x, y; } zpt;
typedef struct { zpt *v; int n, cap; int *s; u8 *cl; int ns, cs; } zpath;   /* s: donde empieza cada tramo; cl: cerrado */
void zt_reset(zpath *p); void zt_free(zpath *p);
void zt_move(zpath *p, double x, double y); void zt_line(zpath *p, double x, double y);
void zt_curve(zpath *p, double x1, double y1, double x2, double y2, double x3, double y3); void zt_quad(zpath *p, double x1, double y1, double x2, double y2); void zt_close(zpath *p);
int zt_rect(const zpath *p, double *r);   /* 1 si es un solo rectangulo recto: r = x0 y0 x1 y1 */

typedef struct { double w, miter, dash[16], phase, min; int ndash, cap, join; } zpen;   /* min: grueso minimo en pixeles */
void zt_stroke(zpath *o, const zpath *p, const zpen *k, const double *m);   /* m: matriz del usuario (a b c d), para plumas que no son redondas */

/* recorte: un rectangulo o una mascara; se comparte con contador de usos */
typedef struct { int ref, x0, y0, x1, y1; u8 *m; } zclip;
zclip *zc_rect(int x0, int y0, int x1, int y1); zclip *zc_keep(zclip *c); void zc_drop(zclip *c);
zclip *zc_path(zclip *c, const zpath *p, int evenodd, int bin);   /* interseccion; consume c */

/* lienzo: px con x0,y0 en la esquina; tr: capa transparente (0xAARRGGBB con el color ya multiplicado), si no es opaco (0x00RRGGBB) */
typedef struct { u32 *px; int x0, y0, w, h, tr; } zlay;
typedef u32 (*zcolor)(void *ctx, int x, int y);   /* 0xAARRGGBB sin multiplicar */
typedef struct { u32 rgb; zcolor at; void *ctx; int alpha, bm; const zlay *sm; void (*fila)(void *ctx, int x, int y, int n, u32 *o); } zpaint;   /* alpha 0-255; bm: modo de mezcla; sm: mascara suave (en el canal azul); fila: lo mismo que at para n puntos seguidos, mas rapido */
enum { ZB_NORMAL, ZB_MULTIPLY, ZB_SCREEN, ZB_OVERLAY, ZB_DARKEN, ZB_LIGHTEN, ZB_DODGE, ZB_BURN, ZB_HARD, ZB_SOFT, ZB_DIFF, ZB_EXCL, ZB_HUE, ZB_SAT, ZB_COLOR, ZB_LUM };
void zl_fill(zlay *l, const zclip *c, const zpath *p, int evenodd, int bin, const zpaint *k);
void zl_span(zlay *l, const zclip *c, int y, int x0, int x1, const u8 *cov, const zpaint *k);   /* cov: cobertura de x0..x1-1, o 0 si es total */
void zl_merge(zlay *l, const zclip *c, const zlay *g, const zpaint *k);   /* pone la capa g (transparente) sobre l */

/* ---------- letras ---------- */
typedef struct { u8 *op; float *c; int n, nc, co, cc; } zout;   /* contorno en fracciones de cuerpo, y hacia arriba: op 'M' 'L' 'Q' 'C' 'Z' */
typedef struct zfont zfont;
zfont *zf_open(const u8 *d, long n, int own);   /* TrueType, OpenType, CFF o Type 1; own: liberar d al cerrar */
void zf_close(zfont *f);
int zf_ngl(zfont *f); int zf_kind(zfont *f);   /* 1 TrueType, 2 CFF, 3 Type 1 */
int zf_iscid(zfont *f); int zf_cid(zfont *f, int cid);                 /* CFF con CID: de CID a glifo */
int zf_uni(zfont *f, u32 u); int zf_name(zfont *f, const char *s); int zf_code(zfont *f, int code);   /* glifo, o 0 */
int zf_cmap(zfont *f, int plat, int enc, u32 c); int zf_hascmap(zfont *f, int plat, int enc);
const zout *zf_glyph(zfont *f, int gid); double zf_adv(zfont *f, int gid);
void zt_glyph(zpath *p, const zout *o, const double *m);   /* anade el contorno con la matriz m */
enum { ZF_SANS, ZF_SERIF, ZF_MONO, ZF_SIMB }; zfont *zf_sis(int fam, int bold, int ital);   /* las letras del sistema */
u32 zg_uni(const char *name); const char *zg_std(int sid);

/* ---------- imagenes ---------- */
long zi_ccitt(const u8 *d, long n, int k, int cols, int rows, int black1, int align, int eol, u8 **out);   /* 1 bit por punto, 0 = negro; devuelve los bytes */
int zi_jbig2(const u8 *d, long n, const u8 *glob, long gn, int w, int h, u8 **out);   /* 1 = negro */
int zi_jpeg(const u8 *d, long n, int transform, u8 **out, int *w, int *h, int *nc);   /* muestras entrelazadas; transform -1: lo que diga el archivo */
int zi_jpx(const u8 *d, long n, u8 **out, int *w, int *h, int *nc, int *hasalpha);
long zi_lzw(const u8 *d, long n, int early, u8 **out); long zi_flate(const u8 *d, long n, u8 **out);

/* ---------- PDF ---------- */
typedef struct zpdf zpdf;
enum { ZPDF_NO = -1, ZPDF_CLAVE = -2, ZPDF_MAL = -3, ZPDF_MEM = -4 };
zpdf *zpdf_open(const u8 *d, long n, const char *pass, int *err); void zpdf_close(zpdf *p);
int zpdf_npages(zpdf *p); int zpdf_nobj(zpdf *p); void zpdf_size(zpdf *p, int pg, double *w, double *h);   /* en puntos, con el giro de la pagina */
#define ZPDF_BIN 1     /* sin suavizado: para imprimir */
#define ZPDF_PRINT 2   /* anotaciones de impresion en vez de las de pantalla */
/* dibuja la pagina sobre px (w x h, 0x00RRGGBB); m pasa de puntos de pagina (origen arriba a la izquierda) a pixeles de px */
int zpdf_draw(zpdf *p, int pg, const double *m, u32 *px, int w, int h, int flags, int (*stop)(void *), void *ctx);
/* texto con su sitio: x,y en puntos (linea base, origen arriba), w el avance y size el cuerpo */
int zpdf_text(zpdf *p, int pg, void (*cb)(void *ctx, u32 uni, double x, double y, double w, double size), void *ctx);
/* copia la pagina como objeto de otro PDF (Form XObject de ancho x alto de la pagina, origen abajo a la izquierda) sin tocar letras ni trazados.
   nuevo: reserva un numero de objeto; abre: empieza a escribirlo; escribe: bytes. mapa: numeros ya copiados (empieza a 0; liberar al final) */
typedef struct { void *ctx; int (*nuevo)(void *); void (*abre)(void *, int num); void (*escribe)(void *, const void *, long); } zpcopia;
int zpdf_copia(zpdf *p, int pg, const zpcopia *c, int **mapa);
