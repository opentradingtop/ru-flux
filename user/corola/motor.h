/* Corola: el motor de las apps web. Lo de Rust (rust/corola/c.rs) visto desde C, y lo que ofrece pega.c al programa */
#pragma once
#include "cbi.h"
#include "cbhost.h"
typedef struct Co Co;
typedef unsigned int nid;
Co *co_nuevo(int w, int h); void co_fin(Co *); const char *co_texto(Co *, size_t *n); const u32 *co_ids(Co *, size_t *n);
int co_letra(Co *, const char *nombre, size_t nl, int peso, int cursiva, int propia, const u8 *p, size_t n);
void co_html(Co *, const char *s, size_t n); void co_mide(Co *, int w, int h, float aumento); float co_imprime(Co *, float w, float h, float aumento); void co_hoja_en(Co *, float y); void co_oscuro(Co *, int si); void co_idioma(Co *, int n); int co_vivo(Co *); void co_ventana(Co *, float *w, float *h);
int co_cuadro(Co *, double t); const u32 *co_px(Co *); void co_repinta(Co *); void co_tiempo(Co *, double t);
int co_pide_letra(Co *); u32 co_pide_imagen(Co *); u32 co_imagen_de(Co *, const char *u, size_t n);
void co_pon_imagen(Co *, u32 m, int w, int h, const u32 *px, int liso); void co_pon_dibujo(Co *, u32 m, const char *s, size_t n); void co_cuadro_video(Co *, u32 m, int w, int h, const u32 *px);
int co_mapa_mide(Co *, u32 m, int *w, int *h); u32 co_mapa(Co *, nid i); void co_pon_mapa(Co *, nid i, u32 m);
nid co_doc(Co *); nid co_cuerpo(Co *); int co_tipo(Co *, nid i); u32 co_clase_de(Co *, nid i); u32 co_cuantos(Co *); void co_cimas(Co *, u32 *o); int co_que_cargar(Co *, nid i);
const char *co_tag(Co *, nid i, size_t *n, int *svg); nid co_ve(Co *, nid i, int a); void co_hijos(Co *, nid i, int que); nid co_crea(Co *, int que, const char *s, size_t n); void co_con_js(Co *, nid i, int si);
int co_mete(Co *, nid p, nid i, nid r); void co_quita(Co *, nid i); nid co_copia(Co *, nid i, int honda); int co_dentro(Co *, nid i, nid a); int co_en_doc(Co *, nid i); int co_antes(Co *, nid a, nid b);
int co_vale(Co *, nid i); int co_libera(Co *, nid i); nid co_cima(Co *, nid i);
int co_atributo(Co *, nid i, const char *s, size_t n); void co_pon_atributo(Co *, nid i, int quita, const char *s, size_t n, const char *v, size_t m); void co_atributos(Co *, nid i);
void co_texto_de(Co *, nid i); void co_pon_texto(Co *, nid i, const char *s, size_t n); void co_html_de(Co *, nid i, int fuera); void co_pon_html(Co *, nid i, const char *s, size_t n); void co_pon_xml(Co *, nid i, const char *s, size_t n); void co_visible(Co *, nid i);
nid co_con_id(Co *, const char *s, size_t n); int co_busca(Co *, nid raiz, int uno, const char *s, size_t n); i64 co_cumple(Co *, nid i, int sube, const char *s, size_t n);
int co_clase(Co *, nid i, int op, const char *s, size_t n); int co_estilo(Co *, nid i, const char *s, size_t n); void co_pon_estilo(Co *, nid i, int imp, const char *s, size_t n, const char *v, size_t m); void co_calculado(Co *, nid i, int falso, const char *s, size_t n);
int co_cumple_medio(Co *, const char *s, size_t n); int co_vale_css(Co *, const char *s, size_t n, const char *v, size_t m); int co_vale_sel(Co *, const char *s, size_t n); void co_hoja(Co *, nid i, const char *s, size_t n);
void co_rect(Co *, nid i, float r[4]); void co_medidas(Co *, nid i, float r[12]); nid co_padre_colocado(Co *, nid i); void co_rects(Co *, nid i); void co_rects_texto(Co *, nid i, u32 a, u32 b);
void co_desplaza(Co *, nid i, float x, float y, int suave); void co_ensena(Co *, nid i, int donde, int suave); int co_rueda(Co *, nid i, float dx, float dy); int co_movidos(Co *); nid co_aviso(Co *);
nid co_en(Co *, float x, float y); void co_encima(Co *, nid i); void co_pulsado(Co *, nid i); void co_foco(Co *, nid i, int tecla); int co_enfocable(Co *, nid i); nid co_sigue_foco(Co *, nid i, int atras); int co_cursor(Co *, nid i); void co_parpadea(Co *, int si);
int co_desactivado(Co *, nid i); int co_editable(Co *, nid i); u32 co_est(Co *, nid i); void co_pon_est(Co *, nid i, u32 que, int si); void co_valor(Co *, nid i); void co_pon_valor(Co *, nid i, const char *s, size_t n);
nid co_opciones(Co *, nid i); void co_elige(Co *, nid i, nid o); int co_valido(Co *, nid i); int co_se_escribe(Co *, nid i);
void co_campo_raton(Co *, nid i, float x, float y, u32 fase, int mayus); u32 co_campo_tecla(Co *, nid i, u32 mods, const char *s, size_t n); int co_campo_mete(Co *, nid i, const char *s, size_t n);
void co_campo_elige(Co *, nid i, int a, int b); int co_campo_sitios(Co *, nid i, int *b); void co_campo_elegido(Co *, nid i); int co_barra(Co *, nid i, float x); int co_pasos(Co *, nid i, float n);
int co_abre_flota(Co *, nid i, const int hoy[5]); void co_cierra_flota(Co *); nid co_flota(Co *); u32 co_flota_raton(Co *, float x, float y, u32 fase, float dy); u32 co_flota_tecla(Co *, const char *s, size_t n);
void co_elige_texto(Co *, float x, float y, u32 fase); void co_elegido(Co *); int co_sitios(Co *, u32 r[4]); void co_pon_sitios(Co *, nid a, u32 i, nid b, u32 j);
u32 co_lienzo(Co *, int w, int h); void co_lienzo_mide(Co *, u32 m, int w, int h); u32 co_ctx(Co *, u32 m); double co_pinta(Co *, u32 x, u32 op, const double *a, size_t na, const char *s, size_t n); void co_matriz(Co *, u32 x, double r[6]);
i64 co_color(Co *, const char *s, size_t n); void co_lee_puntos(Co *, u32 m, int x, int y, int w, int h, u8 *o); void co_pon_puntos(Co *, u32 m, int x, int y, int w, int h, const int parte[4], const u8 *p, size_t n); void co_puntos(Co *, u32 m, u32 *o); void co_suelta_mapa(Co *, u32 m);
void co_bbox(Co *, nid i, float r[4]); float co_largo(Co *, nid i); void co_punto(Co *, nid i, float l, float r[2]); void co_matriz_de(Co *, nid i, float r[6]);

/* imagenes con su transparencia, en 0xAARRGGBB sin multiplicar, y comprimir (que: 0 deflate, 1 zlib, 2 gzip). La memoria se pide con pide */
u8 *co_foto(const u8 *b, size_t n, int *w, int *h, void *(*pide)(size_t)); u8 *co_png(const u32 *px, int w, int h, size_t *n, void *(*pide)(size_t)); u8 *co_encoge(const u8 *b, size_t m, int si, int que, size_t *n, void *(*pide)(size_t));
char *co_mira(const char *s, size_t n, int que, const char *base, void *(*pide)(size_t)); int co_une(const char *base, const char *s, char *o, size_t cap);   /* el instalador: ver rust/corola/instala.rs */
int co_lugar(u64 ahora, double o[6]);   /* el GPS: latitud, longitud, precision, altura, rumbo, velocidad */

/* sonido: un grafo de Web Audio. cs_pinta calcula n bloques de 128 muestras en estereo */
typedef struct Cs Cs;
Cs *cs_nuevo(float hz); void cs_fin(Cs *); double cs_ahora(Cs *); u32 cs_nodo(Cs *, u32 k, float x); void cs_une(Cs *, u32 a, int sale, u32 b, int entra, int p); void cs_separa(Cs *, u32 a, int b, int p);
void cs_param(Cs *, u32 i, u32 p, u32 op, float v, double t, float x, const float *c, size_t n); float cs_valor(Cs *, u32 i, u32 p); void cs_ajusta(Cs *, u32 i, u32 que, double x); void cs_datos(Cs *, u32 i, u32 canal, const float *d, size_t n, float hz);
void cs_empieza(Cs *, u32 i, double t, double desde, double dura); void cs_para(Cs *, u32 i, double t); void cs_olvida(Cs *, u32 i); size_t cs_saca(Cs *, u32 i, float *o, size_t n); void cs_mete(Cs *, u32 i, const float *d, size_t n, size_t canales); size_t cs_pendiente(Cs *, u32 i);
void cs_analiza(Cs *, u32 i, u32 que, float *o, size_t n); void cs_pinta(Cs *, float *o, size_t n); int cs_acabado(Cs *); float cs_respuesta(u32 clase, const float p[4], float hz, float f, float *fase);

/* ---- pega.c: el documento con su JavaScript ---- */
extern Co *D; extern cb_rt *JS;
int ap_abre(int w, int h);                                   /* prepara el motor y JavaScript; -1 si falla */
void ap_cierra(void);
cbv ap_llama(const char *que, int argc, cbv *a);             /* una funcion de las que devuelve app.js; CB_UNDEF si falla (y lo anota) */
double ap_paso(void);                                        /* temporizadores y promesas; cuantos ms faltan para el siguiente (-1: ninguno) */
void ap_error(const char *donde);                            /* anota la excepcion en curso */
int ap_corre(const char *src, long n, const char *nombre, int modulo);   /* un guion */
char *ap_txt(cbv v, long *n);                                /* texto en UTF-8, en una memoria que se reutiliza pronto; 0 si lanza */
cbv ap_nodo(nid i); nid ap_id(cbv v);
extern int ap_errores;
/* ---- lo que pone el programa (user/apps/corola.c) o, en el Mac, las pruebas ---- */
double pl_ahora(void);                                       /* ms desde que se abrio, con decimales */
void pl_dice(int nivel, const char *s, long n);
int pl_imagen(const u8 *b, long n, u32 **px, int *w, int *h);
int pl_codifica(const u32 *px, int w, int h, int jpeg, u8 **o, long *n);   /* jpeg: 0 PNG, o la calidad de 1 a 100 */
/* sonido: pl_son(1) pide que alguien vaya llamando a son_pinta desde otro hilo; el candado evita que entren dos a la vez */
void pl_son(int si); void pl_candado(int si); extern int son_vivo; void son_pinta(float *o, int bloques);
cbv pl_sis(cb_rt *R, const char *que, int argc, cbv *a);
