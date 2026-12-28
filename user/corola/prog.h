/* Corola: lo que comparten la ventana (user/apps/corola.c) y los servicios que piden las apps (sis.c) */
#pragma once
#include "z.h"
#include "motor.h"
#include "comun.h"
#include "red.h"
extern zwin *W; extern char g_id[16], g_dir[64], g_dat[64], g_nom[64], g_junto[256];   /* la app: su id, su carpeta, la de sus datos, su nombre y la carpeta del HTML suelto */
extern float g_au; extern int g_x, g_y, g_oscuro;                       /* aumento, donde esta el raton (en la ventana) y si el sistema va en oscuro */
extern int g_fin, g_recarga; extern char *g_busca, *g_nuevo; extern int g_despierto, g_fijo;   /* cerrar; volver a cargar (con esa busqueda, o con ese HTML); que no salte el salvapantallas; raton fijo */
extern u32 g_mandos; extern struct mando { int hay, x, y; u32 b; } g_mando[4];
void anuncio(const char *s, const char *ruta);                          /* un aviso breve abajo; al pulsarlo se abre ruta */
int cuadro(const char *msg, const char *si, const char *no, char *buf, int cap);   /* cuadro propio: con buf, pide un texto; 1 si, 0 no */
void revisa(void);                                                      /* despues de un cuadro: por si la ventana ha cambiado mientras */
int quita(const char *r);
/* ---------- marcos (marco.c) ---------- */
extern int g_madre, g_hondo, g_sin_guiones;   /* si esta app es un marco de otra: la ventana de fuera, cuantas hay encima y si no se corren sus guiones */
int marco_abierto(const char *a, char *ruta, int *w, int *h); void marco_cargado(void); void marco_suceso(const zevent *e); int marco_tecla(const zevent *e); void marcos_pinta(void); void marco_tic(void); void marcos_fin(void);
int marco_abre(const char *s, long n, float w, float h, int sin); void marco_cierra(int i); void marco_mapa(int i, u32 mapa); void marco_mide(int i, float w, float h, float x, float y); void marco_raton(int i, int que, float x, float y, int b); void marco_rueda(int i, float x, float y, double dx, double dy); void marco_foco(int i); void marco_di(int i, const void *b, long n);
int marco_abre_pagina(const char *u, const void *html, long n, float w, float h, int san); void marco_pasa(const char *cab, const char *b, long n); int marco_pasa_foco(const char *orden, const char *b, long n);
extern int g_sis;   /* es una app de las que trae el sistema (el conversor): puede instalar y abrir en Firefox lo que hace */
void sis_cierra(void); void sis_red(void); int dato_lee(const char *clave, char *o, int cap); void dato_pon(const char *clave, const char *v);
int escribe_dato(const char *ruta, const void *b, long n); void crea_datos(void); void sis_sincro(int ya); void imprime_html(const char *s, long n);
