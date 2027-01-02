/* LibreOffice, la suite ofimatica: se instala aparte y a peticion del usuario (user/apps/librea.c) y funciona sobre Polen, como Firefox.
   Es el mismo programa que user/apps/polen.c con otro nombre, otro paquete y otro enlace (polen/libre.c): asi los dos pueden estar
   abiertos a la vez, cada uno con sus ventanas y sus datos.
   Uso: libre                    la abre en su pantalla de inicio (o explica como instalarla)
        libre ARCHIVO            abre el documento; si ya esta abierta, en ella
        libre PAQUETE.zpk        instala LIBREOFFICE.ZPK desde un archivo (hecho en otro equipo) y la abre
        libre --prueba PAQUETE.zpk [orden...]   ver polen.c */
#define LIBRE 1
#include "polen.c"
