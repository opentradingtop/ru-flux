/* Las paginas de Internet en Corola (pagina.c): lo que usan de el los demas */
#pragma once
#include "z.h"
#include "red.h"
#include "prog.h"
extern int g_pagina, g_interna, g_callada, g_tapada; extern u64 g_gesto; extern char g_clave[48];   /* si esto es una pagina de Flamboyan; si la ha escrito el navegador (inicio, historial...); cuando se pulso algo por ultima vez; con lo que empiezan sus archivos de paso */
enum { NAVEGA = 10 };   /* key de EV_DENTRO: un recado entre la ventana del navegador y la pagina */
int pagina_abierta(const char *args, int *w, int *h);          /* lee los argumentos y el pedido */
int pagina_trae(char **html, long *n, void (*antes)(void));    /* pide el documento y espera; 0 si ya esta en html, -1 si no hay nada que ensenar aqui */
void pagina_lista(void);                                       /* el motor ya tiene JavaScript: decirle su direccion */
void pag_pide(pet *p); int pag_vale_ip(u32 ip, int puerto); int pag_ws(const char *url); void pag_ws_cab(sb_t *r, const char *host, const char *ruta, int tls);
void pag_red(rmsg *m); void pag_sube(const char *b, long n); void pag_recado(u32 num); void pag_di(const char *linea, const void *b, long n); int pag_evento(zevent *e, int ms); int pag_consulta(const char *linea, const void *b, long n, char **resp, long *rn);   /* pregunta a la ventana y espera su respuesta */
int pag_cuadro(const char *msg, const char *si, const char *no, char *buf, int cap);
/* lanza un marco: con html, ese texto; sin el, la direccion url (b: el cuerpo, si es un POST). de: quien lo pide; vacio, esta pagina */
int pag_marco(char *clave, const char *url, int html, const void *b, long n, const char *met, const char *tipo, const char *de, int san, int w, int h);
int pag_sis(const char *q, int argc, cbv *a, cbv *r);
