/* Version del sistema: una sola cifra para todo (Acerca de, registro de arranque y DIAGNOST.TXT; docs/VERSIONES.md).
   Ru Flux es el sistema de 64 bits; ZZ_VERSION es la de ZunzunOS de la que parte, que es la que llevan los de 32 bits. */
#define ZZ_VERSION "2.20"
#define ZZ_VERSION_FECHA "13/12/2026"
#define RU_VERSION "0.9.15"
#define RU_FECHA "28/12/2026"
#if defined(__x86_64__)
#define ZZ_NOMBRE "Ru Flux"
#define ZZ_SISTEMA ZZ_NOMBRE " " RU_VERSION
#else
#define ZZ_NOMBRE "ZunzunOS"
#define ZZ_SISTEMA ZZ_NOMBRE " " ZZ_VERSION
#endif
