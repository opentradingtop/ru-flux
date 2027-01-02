/* Lo que hace la pieza de Rust (rust/paquete/c.rs) para Actualizar Firefox */
#pragma once
enum { PA_LECTURA = 1, PA_ESCRITURA, PA_FORMATO, PA_FIRMA, PA_SUMA, PA_FALTA, PA_PARADO };   /* 0 es que ha ido bien */
typedef struct { u32 paquetes, firefox; u64 bytes; } pa_cuentas;
int pa_version(const char *zpk, char *o, u64 cap);
int pa_abre(const char *zpk); void pa_cierra(void);
int pa_indice(int repo, const u8 *b, long n, int (*clave)(const char *nombre, int de_sha256, const u8 *firma, int fl, const u8 *suma));
int pa_calcula(pa_cuentas *c, char *version, u64 cap);
int pa_uno(u32 i, char *nombre, u64 cap, int *repo, u64 *tam); int pa_mira(u32 i, const char *ruta);
int pa_suelto(const char *ruta, const char *destino);   /* un archivo que no sale de Alpine, ya comprobado */
int pa_rehace(const char *nuevo, const char *carpeta, const char *xpi, int (*di)(void *ctx, u64 a, u64 b), void *ctx, int *campo);
