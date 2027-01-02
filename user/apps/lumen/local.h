/* El motor de LUMEN para usar modelos en el propio equipo, sin internet (rust/modelo). Las formas son las de rust/modelo/c.rs y cabe.rs */
typedef struct { u32 memoria, libre, disco, tope_archivo, ritmo; } mo_equipo;   /* MB y MB por segundo */
typedef struct { u64 archivo, parametros; u32 por_ficha, de_paso, contexto, esta; u64 por_palabra; } mo_pide;   /* por_palabra: los de expertos no leen el archivo entero para cada palabra */
typedef struct { int cabe; u32 necesita, decimas, fichas; } mo_juicio;          /* cabe: ver CABE_ */
enum { CABE_BIEN, CABE_JUSTO, CABE_LENTO, CABE_CERRANDO, CABE_NO, CABE_SIN_DISCO, CABE_MUY_GRANDE };
enum { MO_LECTURA = 1, MO_FORMATO, MO_OTRO_TIPO, MO_OTROS_PESOS, MO_MEMORIA, MO_PARADO };
typedef struct { u32 de_pregunta, releidas, de_respuesta, sin_sitio; } mo_cuentas;
typedef int (*mo_di)(void *ctx, int que, const char *b, long n);   /* que: 0 cargando (n %), 1 leyendo la pregunta (n %), 2 trozo de respuesta, 3 sigue. Distinto de 0: que pare */
int mo_sabe(const char *clase); int mo_mira(const char *ruta, mo_pide *p, char *clase, long cap, int parte);   /* parte: el archivo todavia no esta entero */
 u64 mo_lee_de(const char *clase, u64 parametros, u64 archivo); void mo_juzga(const mo_equipo *e, const mo_pide *p, mo_juicio *o); u32 mo_ritmo(void);
int mo_abre(const char *ruta, u32 fichas, mo_di di, void *ctx); void mo_cierra(void); int mo_abierto(void);
int mo_charla(const int *quien, const char *const *textos, int n, int piensa, int max, int calor, mo_di di, void *ctx, mo_cuentas *o);
