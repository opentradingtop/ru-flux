/* LUMEN: modelos en el propio equipo, sin internet. Va dentro de lumen.c (solo en la version de 64 bits).
   El motor esta en rust/modelo; aqui, la pantalla para elegirlos, el buscador de Hugging Face, la descarga y el aviso de los que son
   demasiado grandes para este equipo. Los modelos son archivos .gguf en la carpeta MODELOS de cualquier disco.
   En FAT32 un archivo no puede pasar de 4 GB, y Ru Flux se instala en FAT32: los mas grandes se guardan alli cortados en partes, X.gguf.001, X.gguf.002...,
   y el motor los lee como si fueran uno solo. */
#include "local.h"
#include "zcrypto.h"
/* ---------- un modelo en partes ---------- */
#define PZ_MAX 16
#define PZ_BASE 1000
typedef struct { int n, f[PZ_MAX]; long ini[PZ_MAX + 1], pos; } pz_t; static pz_t PZ[3];
static int pz_es(const char *p) { return z_ends(p, ".001"); }
int mo_archivo(const char *p) {
    if (!pz_es(p)) return z_open(p, O_READ); int k = 0; while (k < 3 && PZ[k].n) k++; if (k == 3) return -24;
    pz_t *z = &PZ[k]; memset(z, 0, sizeof *z); char q[200]; int l = strlen(p) - 3; if (l > 190) return -2; strcpy(q, p);
    while (z->n < PZ_MAX) { snprintf(q + l, 4, "%03d", z->n + 1); int f = z_open(q, O_READ); if (f < 0) break; long t = z_seek(f, 0, 2); if (t <= 0) { z_close(f); break; } z->f[z->n] = f; z->ini[z->n + 1] = z->ini[z->n] + t; z->n++; }
    return z->n ? PZ_BASE + k : -2; }
void mo_suelta(int f) { if (f < PZ_BASE) { z_close(f); return; } pz_t *z = &PZ[f - PZ_BASE]; for (int i = 0; i < z->n; i++) z_close(z->f[i]); z->n = 0; }
long mo_lee(int f, void *b, long n) {
    if (f < PZ_BASE) return z_read(f, b, n); pz_t *z = &PZ[f - PZ_BASE]; int i = 0; while (i < z->n && z->pos >= z->ini[i + 1]) i++; if (i == z->n) return 0;
    long o = z->pos - z->ini[i], r; if (z_seek(z->f[i], o, 0) != o) return -5; r = z_read(z->f[i], b, MIN(n, z->ini[i + 1] - z->pos)); if (r > 0) z->pos += r; return r; }
long mo_ve(int f, long o, int w) { if (f < PZ_BASE) return z_seek(f, o, w); pz_t *z = &PZ[f - PZ_BASE]; if (w == 2) o += z->ini[z->n]; else if (w == 1) o += z->pos; return z->pos = MAX(o, 0); }
/* base: el nombre sin el .001; n: cuantas partes, o 0 si es un archivo corriente */
static void pz_nombre(const char *base, int i, char *o) { snprintf(o, 200, "%s.%03d", base, i + 1); }
static int pz_borra(const char *base, int n) { if (!n) return z_unlink(base); int e = 0; char a[200]; zdirent d; while (n < PZ_MAX * 2) { pz_nombre(base, n, a); if (z_stat(a, &d)) break; n++; } while (n--) { pz_nombre(base, n, a); int r = z_stat(a, &d) ? 0 : z_unlink(a); if (r) e = r; } return e; }   /* la primera, la ultima: si se corta, se sigue viendo que esta a medias */
static int pz_mueve(const char *de, const char *a, int n) { if (!n) { z_unlink(a); return z_rename(de, a); } pz_borra(a, n); char x[200], y[200]; while (n--) { pz_nombre(de, n, x); pz_nombre(a, n, y); int e = z_rename(x, y); if (e) return e; } return 0; }
static u64 pz_largo(const char *ruta) { int f = mo_archivo(ruta); if (f < 0) return 0; long n = mo_ve(f, 0, 2); mo_suelta(f); return MAX(n, 0); }

void mo_duerme(int ms) { if (ms) z_sleep(ms); else z_yield(); } u64 mo_ms(void) { return z_ms(); } int mo_nucleos(void) { return (int)SC3(124, 2, 0, 0); }
#define MO_ZONA 0x1000000000UL   /* donde van los pesos: lejos de lo demas que usa el programa. Al soltarla, la memoria vuelve al sistema */
void *mo_zona(u64 n) { static int hay; if (hay) SC3(118, 1, MO_ZONA, 0); hay = 0; if (!n || SC3(118, 0, MO_ZONA, n)) return 0; hay = 1; return (void *)MO_ZONA; }

typedef struct { char ruta[128], clase[24]; mo_pide p; int e; mo_juicio j; } lg_t; static lg_t LG[60]; static int nlg;                             /* los guardados */
typedef struct { char id[112], clase[24], lic[24], n[64]; u64 par; long veces; u32 ctx; int sabe; mo_juicio j; } hf_t; static hf_t HF[60]; static int nhf, hf_sel = -1, hf_sug;   /* los encontrados */
typedef struct { char n[140], sha[65]; mo_pide p; mo_juicio j; } ha_t; static ha_t HA[40]; static int nha;                                      /* los archivos del elegido */
static mo_equipo EQ; static int lt, lo_top, lo_cur; static char lo_dir[40], lo_disco[24], lo_abierto[128]; static u64 lo_uso, lo_libre, lo_tope, lo_tarda;   /* lo_tope: de cuanto son las partes en el disco elegido (0: no hacen falta); lo_tarda: lo que se tardo en cargar el modelo */
enum { B_LTAB0 = 5000, B_LTAB1, B_LBUSCA, B_LOTRO, B_LDISCO, B_LATRAS, B_LPIENSA, B_LELIGE, B_LROW = 5100, B_LDEL = 5200, B_LCOPIA = 5300, B_HROW = 5400, B_HFILE = 5500 };

static const char *gb(u64 b, char *o) { u64 m = b / 1000000; if (m < 1000) snprintf(o, 24, "%lu MB", m); else snprintf(o, 24, "%lu%c%lu GB", m / 1000, COMA, m % 1000 / 100); return o; }
static const char *gm(u32 mb, char *o) { return gb((u64)mb << 20, o); }
/* lo que tiene el equipo: memoria, sitio en el disco elegido y a que velocidad hace las cuentas (se mide una vez, medio segundo) */
static void lo_equipo(void) {
    zsys s; z_sysinfo(&s); EQ.memoria = s.mem_total >> 20; EQ.libre = (s.mem_free + (mo_abierto() ? lo_uso : 0)) >> 20; EQ.disco = 0; EQ.tope_archivo = 0; lo_tope = 0; lo_dir[0] = lo_disco[0] = 0; lo_libre = 0;
    zmount m[24]; int n = z_mounts(m, 24), k = -1; for (int i = 0; i < n; i++) { const char *r = m[i].name + (m[i].name[0] == '/'); if (m[i].ro || !strcmp(r, "rd")) continue; if (!strcmp(r, C.disco) || (k < 0 && !strcmp(r, "sys"))) k = i; }
    if (k >= 0) { const char *r = m[k].name + (m[k].name[0] == '/'); snprintf(lo_disco, 24, "%s", r); snprintf(lo_dir, 40, "/%s/MODELOS", r); lo_libre = m[k].free_b; EQ.disco = lo_libre >> 20; if (!strncasecmp(m[k].fstype, "fat", 3)) lo_tope = (u64)(C.partes > 0 ? C.partes : 4000) << 20; }
    if (!EQ.ritmo && !busy) { EQ.ritmo = mo_ritmo(); char l[120]; snprintf(l, 120, "[prueba] lumen local: %u MB, %u libres, %u MB/s con %d nucleos", EQ.memoria, EQ.libre, EQ.ritmo, mo_nucleos()); z_log(l); } }
static void lo_otro_disco(void) { zmount m[24]; int n = z_mounts(m, 24), v = 0; for (int p = 0; p < 2; p++) for (int i = 0; i < n; i++) { const char *r = m[i].name + (m[i].name[0] == '/'); if (m[i].ro || !strcmp(r, "rd")) continue; if (v) { strncpy0(C.disco, r, 16); lo_equipo(); return; } if (!strcmp(r, lo_disco)) v = 1; } }
static int lo_partes(u64 n) { return lo_tope && n > lo_tope ? (int)((n + lo_tope - 1) / lo_tope) : 0; }
/* que decirle al usuario de cada modelo, y de que color */
static u32 lo_frase(const mo_juicio *j, const mo_pide *p, char *o, int cap) {
    char a[24], b[24], v[60] = ""; if (j->decimas >= 100) snprintf(v, 60, tr("unos %u tokens por segundo"), j->decimas / 10); else if (j->decimas) snprintf(v, 60, tr("unos %u%c%u tokens por segundo"), j->decimas / 10, COMA, j->decimas % 10);
    switch (j->cabe) {
    case CABE_BIEN: snprintf(o, cap, "%s%s%s", tr("Va bien en este equipo"), v[0] ? ": " : "", v); return 0x16A34A;
    case CABE_JUSTO: snprintf(o, cap, "%s%s%s", tr("Cabe justo de memoria"), v[0] ? ": " : "", v); return 0xB45309;
    case CABE_LENTO: snprintf(o, cap, "%s%s%s", tr("Lento para este procesador"), v[0] ? ": " : "", v); return 0xB45309;
    case CABE_CERRANDO: snprintf(o, cap, tr("Necesita %s de memoria y hay %s libres: cierra programas"), gm(j->necesita, a), gm(EQ.libre, b)); return 0xDC2626;
    case CABE_NO: snprintf(o, cap, tr("Demasiado grande: necesita %s de memoria y aquí caben %s"), gm(j->necesita, a), gm(MAX(EQ.memoria, 350) - 350, b)); return 0xDC2626;
    case CABE_SIN_DISCO: snprintf(o, cap, tr("No cabe en el disco: ocupa %s y quedan %s"), gb(p->archivo, a), gb(lo_libre, b)); return 0xDC2626;
    default: snprintf(o, cap, tr("El disco es FAT32 y no admite archivos de más de 4 GB: ocupa %s"), gb(p->archivo, a)); return 0xDC2626; } }
static const char *lo_error(int e) { static const char *T[] = {"", "El archivo del modelo no se puede leer o está incompleto", "Este archivo no es un modelo GGUF o está dañado", "Este tipo de modelo todavía no funciona aquí", "Este modelo está comprimido de una forma que todavía no se sabe leer (elige Q4_K_M, Q5_K_M, Q6_K o Q8_0)", "No hay memoria bastante para este modelo", "Detenido"}; return tr(T[e < 0 || e > 6 ? 2 : e]); }
static int lo_cmp(const void *a, const void *b) { return strcasecmp(strrchr(((const lg_t *)a)->ruta, '/'), strrchr(((const lg_t *)b)->ruta, '/')); }
static void lo_pon(const char *ruta) { if (nlg >= 60 || strlen(ruta) > 126) return; for (int i = 0; i < nlg; i++) if (!strcasecmp(LG[i].ruta, ruta)) return; lg_t *g = &LG[nlg++]; memset(g, 0, sizeof *g); strcpy(g->ruta, ruta); g->e = mo_mira(ruta, &g->p, g->clase, 24, 0); mo_juzga(&EQ, &g->p, &g->j); }
static void lo_lista(void) {
    nlg = 0; zmount m[24]; int n = z_mounts(m, 24); for (int i = 0; i < n; i++) for (int k = 0; k < 2; k++) { char d[60], p[320]; const char *r = m[i].name + (m[i].name[0] == '/'); if (!strcmp(r, "rd")) continue; snprintf(d, 60, "/%s/%sMODELOS", r, k ? "DOCS/" : ""); zdirent e;
        for (int j = 0; !z_readdir(d, j, &e); j++) if (!e.is_dir && e.name[0] != '.' && (z_ends(e.name, ".gguf") || z_ends(e.name, ".gguf.001"))) {   /* los ._algo los deja macOS al copiar a exFAT: no son modelos */ snprintf(p, 320, "%s/%s", d, e.name); lo_pon(p); } }
    zdirent e; if (C.prov == 3 && C.model[0] && !z_stat(C.model, &e)) lo_pon(C.model); qsort(LG, nlg, sizeof *LG, lo_cmp); }
/* lo que ocupara el archivo normal de uno que aun no se ha abierto */
static u64 hf_ocupa(const hf_t *h) { return h->par * (strcmp(h->clase, "gpt-oss") ? 64 : 58) / 100; }
static void lo_juzga_todo(void) { for (int i = 0; i < nlg; i++) mo_juzga(&EQ, &LG[i].p, &LG[i].j); for (int i = 0; i < nhf; i++) { mo_pide p = {hf_ocupa(&HF[i]), HF[i].par, 0, 0, HF[i].ctx, 0, mo_lee_de(HF[i].clase, HF[i].par, hf_ocupa(&HF[i]))}; mo_juzga(&EQ, &p, &HF[i].j); } for (int i = 0; i < nha; i++) mo_juzga(&EQ, &HA[i].p, &HA[i].j); }

/* ---------- Hugging Face ---------- */
/* para empezar: modelos pequenos y buenos que funcionan aqui. Entre parentesis, para que */
static const struct { const char *id, *clase, *lic, *n; u32 par, ctx; } SUGE[] = {
    {"unsloth/Qwen3-0.6B-GGUF", "qwen3", "apache-2.0", "el más ligero, piensa antes de contestar", 596, 40960}, {"bartowski/Llama-3.2-1B-Instruct-GGUF", "llama", "llama3.2", "ligero, de Meta", 1236, 131072},
    {"unsloth/Qwen3-1.7B-GGUF", "qwen3", "apache-2.0", "equilibrado, piensa antes de contestar", 1721, 40960}, {"bartowski/Qwen2.5-Coder-1.5B-Instruct-GGUF", "qwen2", "apache-2.0", "para programar", 1544, 32768},
    {"bartowski/Llama-3.2-3B-Instruct-GGUF", "llama", "llama3.2", "mejor redacción, de Meta", 3213, 131072}, {"unsloth/Qwen3-4B-Instruct-2507-GGUF", "qwen3", "apache-2.0", "el más capaz de los pequeños", 4022, 262144},
    {"unsloth/DeepSeek-R1-0528-Qwen3-8B-GGUF", "qwen3", "mit", "razona mucho; para equipos con bastante memoria", 8191, 131072},
    {"ggml-org/gpt-oss-20b-GGUF", "gpt-oss", "apache-2.0", "rápido para lo grande que es; pide 16 GB de memoria", 20915, 131072}};
static void hf_sugiere(void) { nhf = 0; nha = 0; hf_sel = -1; hf_sug = 1; for (unsigned i = 0; i < sizeof SUGE / sizeof *SUGE; i++) { hf_t *h = &HF[nhf++]; memset(h, 0, sizeof *h); strcpy(h->id, SUGE[i].id); strcpy(h->clase, SUGE[i].clase); strcpy(h->lic, SUGE[i].lic); strncpy0(h->n, SUGE[i].n, 64); h->par = SUGE[i].par * 1000000ull; h->ctx = SUGE[i].ctx; h->sabe = 1; } lo_juzga_todo(); lo_top = lo_cur = 0; }
static void urlesc(sb_t *o, const char *s, int barra) { for (; *s; s++) { u8 c = *s; if (isalnum(c) || strchr("-._~", c) || (barra && c == '/')) sb_add(o, s, 1); else sb_f(o, "%%%02X", c); } }
static int hf_pide(const char *ruta, char **body) { sb_t u = {0}; sb_s(&u, C.hf[0] ? C.hf : "https://huggingface.co"); sb_s(&u, ruta); zhttp_opt o = {"", 0, pump, 0, 40000}; zhttp_info inf; long n; *body = 0; stop_req = 0; int e = z_http_ex("GET", u.p, 0, 0, 0, &o, body, &n, &inf); free(u.p);
    if (e) { if (e == -125) strcpy(msg, tr("Cancelado")); else { char t[200]; net_err(e, &inf, t, 200); char *q = strchr(t, '('); snprintf(msg, 300, "%s %s", tr("No se pudo hablar con Hugging Face: revisa la red"), q ? q : ""); } } else if (inf.status == 401 || inf.status == 403) strcpy(msg, tr("Este modelo pide registrarse en Hugging Face: elige otro")); else if (inf.status != 200) snprintf(msg, 300, "Hugging Face: HTTP %d", inf.status); else return 0;
    free(*body); *body = 0; return -1; }
static void hf_busca(void) {
    if (busy) return; if (!md_q[0]) { hf_sugiere(); return; } busy = 1; strcpy(msg, tr("Buscando en Hugging Face...")); draw(); sb_t u = {0}; sb_s(&u, "/api/models?search="); urlesc(&u, md_q, 0); sb_s(&u, "&filter=gguf&sort=downloads&direction=-1&limit=60&expand%5B%5D=gguf&expand%5B%5D=downloads&expand%5B%5D=gated&expand%5B%5D=tags");
    char *b; int e = hf_pide(u.p, &b); free(u.p); busy = 0; stop_req = 0; if (e) return; nhf = nha = 0; hf_sel = -1; hf_sug = 0; lo_top = lo_cur = 0; int sirven = 0; jd_t d; int r = jparse(&d, b);
    /* primero los que se pueden usar aqui */
    for (int v = 0; v < 2 && r >= 0 && d.n[r].t == 2; v++) for (int c = d.n[r].ch; c >= 0 && nhf < 60; c = d.n[c].nx) {
        const char *id = js(&d, jget(&d, c, "id")); int g = jget(&d, c, "gguf"); const char *cl = js(&d, jget(&d, g, "architecture")); if (!id || strlen(id) > 110 || !cl) continue; int s = mo_sabe(cl); if (s == v) continue; hf_t *h = &HF[nhf++]; memset(h, 0, sizeof *h); sirven += s;
        strcpy(h->id, id); strncpy0(h->clase, cl, 24); h->par = (u64)jn(&d, jget(&d, g, "total")); h->ctx = (u32)jn(&d, jget(&d, g, "context_length")); h->veces = (long)jn(&d, jget(&d, c, "downloads")); h->sabe = s;
        for (int t = jget(&d, c, "tags"), k = t < 0 ? -1 : d.n[t].ch; k >= 0; k = d.n[k].nx) { const char *x = js(&d, k); if (x && !strncmp(x, "license:", 8)) strncpy0(h->lic, x + 8, 24); } }
    jfree(&d); free(b); lo_juzga_todo(); snprintf(msg, 300, tr("%d modelos encontrados, %d funcionan aquí"), nhf, sirven); char l[160]; snprintf(l, 160, "[prueba] lumen hf: %d encontrados, %d sirven", nhf, sirven); z_log(l); }
/* los que se saben leer, segun el nombre. Los partidos en varios archivos y los de imagenes, no */
static int ha_vale(const char *n, const char *clase) { static const char *SI[] = {"f16", "mxfp4", "q4_k", "q5_k", "q6_k", "q8_0", "q4_0"}; int oss = !strcmp(clase, "gpt-oss");   /* GPT-OSS viene ya en MXFP4; en lo demas lo mezclan con formas que no se saben leer */ if (!z_ends(n, ".gguf") || strcasestr(n, "-of-0") || strcasestr(n, "mmproj") || strcasestr(n, "imatrix") || strcasestr(n, "q4_0_") || strcasestr(n, "mtp")) return 0; for (int i = 0; i < (oss ? 2 : 7); i++) if (strcasestr(n, SI[i])) return 1; return 0; }
static int ha_cmp(const void *a, const void *b) { u64 x = ((const ha_t *)a)->p.archivo, y = ((const ha_t *)b)->p.archivo; return x < y ? -1 : x > y; }
static void hf_abre(int i) {
    if (i < 0 || i >= nhf || busy) return; hf_t *h = &HF[i]; if (!h->sabe) { snprintf(msg, 300, "%s (%s)", lo_error(MO_OTRO_TIPO), h->clase); return; } busy = 1; strcpy(msg, tr("Buscando en Hugging Face...")); draw(); sb_t u = {0}; sb_s(&u, "/api/models/"); urlesc(&u, h->id, 1); sb_s(&u, "?blobs=true");
    char *b; int e = hf_pide(u.p, &b); free(u.p); busy = 0; stop_req = 0; if (e) return; jd_t d; int r = jparse(&d, b), s = jget(&d, r, "siblings"); nha = 0;
    for (int c = s < 0 ? -1 : d.n[s].ch; c >= 0 && nha < 40; c = d.n[c].nx) { const char *n = js(&d, jget(&d, c, "rfilename")); if (!n || strlen(n) > 138 || !ha_vale(n, h->clase)) continue; ha_t *a = &HA[nha++]; memset(a, 0, sizeof *a); strcpy(a->n, n); int l = jget(&d, c, "lfs"); a->p.archivo = (u64)jn(&d, jget(&d, c, "size")); a->p.parametros = h->par; a->p.contexto = h->ctx; a->p.por_palabra = mo_lee_de(h->clase, h->par, a->p.archivo); const char *x = js(&d, jget(&d, l, "sha256")); if (x) strncpy0(a->sha, x, 65); }
    jfree(&d); free(b); if (!nha) { strcpy(msg, tr("Este modelo no tiene archivos que se puedan usar aquí")); return; } qsort(HA, nha, sizeof *HA, ha_cmp); lo_juzga_todo(); hf_sel = i; lo_top = lo_cur = 0; for (int k = 0; k < nha; k++) if (strcasestr(HA[k].n, "q4_k_m")) lo_cur = k; strcpy(msg, tr("Elige el archivo: los más pequeños van más rápido; los más grandes contestan algo mejor")); }

/* ---------- descargar ---------- */
static struct { zbaja x; int mirado; const char *nombre; } BJ;
static void bj_dice(void) { char a[24], b[24]; zbaja *x = &BJ.x; u64 h = x->pos + x->n, v = z_baja_ritmo(x), q = v ? (x->total - h) / v : 0; snprintf(msg, 300, tr("Descargando %.60s: %lu %%, %s de %s"), BJ.nombre, h * 100 / MAX(x->total, 1), gb(h, a), gb(x->total, b)); int l = strlen(msg); if (v) snprintf(msg + l, 300 - l, q > 90 ? tr(", faltan %lu minutos (Esc para parar)") : tr(", faltan %lu segundos (Esc para parar)"), q > 90 ? (q + 59) / 60 : q); }
static int bj_sigue(zbaja *x) {
    if (!BJ.mirado && x->pos >= 24u << 20) { BJ.mirado = 1; z_close(x->f); mo_pide p; char c[24], r[200]; if (x->tope) pz_nombre(x->ruta, 0, r); else strncpy0(r, x->ruta, 200); int e = mo_mira(r, &p, c, 24, 1); if (z_baja_abre(x, 0)) return 1; if (e == MO_OTRO_TIPO || e == MO_OTROS_PESOS || e == MO_FORMATO) { x->mal = 1000 + e; return 1; } }   /* si no se va a poder usar, mejor saberlo ya */
    bj_dice(); return pump(0) || stop_req || quit; }
static void hf_baja(int i) {
    if (hf_sel < 0 || i < 0 || i >= nha || busy) return; hf_t *h = &HF[hf_sel]; ha_t *a = &HA[i]; char q[700], v[200], t1[24], dst[200]; const char *nom = strrchr(a->n, '/') ? strrchr(a->n, '/') + 1 : a->n; lo_equipo(); mo_juzga(&EQ, &a->p, &a->j); lo_frase(&a->j, &a->p, v, 200);
    if (!lo_dir[0]) { strcpy(msg, tr("Para guardar modelos hace falta un disco: arranca desde la memoria USB o instala Ru Flux")); return; } if (a->j.cabe == CABE_NO && (a->p.archivo >> 20) + 50 > EQ.disco) a->j.cabe = CABE_SIN_DISCO; if (a->j.cabe == CABE_SIN_DISCO || a->j.cabe == CABE_MUY_GRANDE) { snprintf(msg, 300, "%s", v); return; }
    int np = lo_partes(a->p.archivo); char base[200]; snprintf(base, 200, "%s/%s", lo_dir, nom); if (np) pz_nombre(base, 0, dst); else strcpy(dst, base); if (strlen(dst) > 126) { strcpy(msg, tr("El nombre del archivo es demasiado largo")); return; } if (np > PZ_MAX) { strcpy(msg, tr("No cabe en el disco: es demasiado grande para FAT32")); return; } if (pz_largo(dst) == a->p.archivo) { strcpy(msg, tr("Ya lo tienes")); lt = 0; lo_lista(); return; }
    snprintf(q, 700, tr("¿Descargar %.100s? Ocupa %s y se guarda en %s. Licencia: %s."), nom, gb(a->p.archivo, t1), lo_dir, h->lic[0] ? h->lic : "?"); int l = strlen(q); snprintf(q + l, 700 - l, " %s.", v); if (a->j.cabe == CABE_NO || a->j.cabe == CABE_CERRANDO) { l = strlen(q); snprintf(q + l, 700 - l, " %s", tr("ATENCIÓN: así no se podrá usar.")); }
    if (!ui_confirm(tr("Descargar modelo"), q)) return; z_mkdir(lo_dir); char tmp[160], tmp1[200]; snprintf(tmp, 160, "%s.parte", base); if (np) pz_nombre(tmp, 0, tmp1); else strcpy(tmp1, tmp); sb_t u = {0}; sb_s(&u, C.hf[0] ? C.hf : "https://huggingface.co"); sb_s(&u, "/"); urlesc(&u, h->id, 1); sb_s(&u, "/resolve/main/"); urlesc(&u, a->n, 1);
    memset(&BJ, 0, sizeof BJ); BJ.nombre = nom; BJ.x = (zbaja){.url = u.p, .ruta = tmp, .total = a->p.archivo, .sigue = bj_sigue, .tope = np ? lo_tope : 0}; busy = 1; stop_req = 0; char er[300] = ""; bj_dice(); draw(); int e = z_baja(&BJ.x), mal = BJ.x.mal, entera = !e; free(u.p);
    if (e > 0) snprintf(er, 300, e == 401 || e == 403 ? tr("Este modelo pide registrarse en Hugging Face: elige otro") : "Hugging Face: HTTP %d", e); else if (e && e != -125 && !mal) snprintf(er, 300, "%s: %s", tr("La descarga se ha cortado; si la repites, sigue donde se quedó"), tr("revisa la red"));
    if (entera && a->sha[0]) {   /* que haya llegado sin un fallo */
        int f = mo_archivo(tmp1); char *b = malloc(1 << 20); zsha256 s; sha256_init(&s); u64 k = 0; long r; while (f >= 0 && !quit && !stop_req && (r = mo_lee(f, b, 1 << 20)) > 0) { sha256_up(&s, b, r); k += r; snprintf(msg, 300, "%s %lu %%", tr("Comprobando la descarga..."), k * 100 / a->p.archivo); pump(0); } if (f >= 0) mo_suelta(f); free(b);
        u8 o[32]; char x[65]; sha256_end(&s, o); for (int j = 0; j < 32; j++) snprintf(x + 2 * j, 3, "%02x", o[j]); if (!stop_req && !quit && (k != a->p.archivo || strcasecmp(x, a->sha))) { pz_borra(tmp, np); entera = 0; strcpy(er, tr("La descarga llegó con errores y se ha borrado. Prueba otra vez.")); } }
    if (entera && !stop_req && !quit) entera = !pz_mueve(tmp, base, np); z_sync(); int paro = stop_req; busy = 0; stop_req = 0; char l2[260]; snprintf(l2, 260, "[prueba] lumen descarga: %s %lu de %lu, error %d %s", entera ? "entera" : "a medias", BJ.x.pos, a->p.archivo, mal, er); z_log(l2); if (quit) return;
    if (mal > 1000) { pz_borra(tmp, np); snprintf(msg, 300, "%s", lo_error(mal - 1000)); } else if (mal) snprintf(msg, 300, "%s: %s", tr("No se pudo guardar el modelo"), z_errstr(mal)); else if (er[0]) snprintf(msg, 300, "%s", er); else if (paro || !entera) strcpy(msg, tr("Descarga parada; si la repites, sigue donde se quedó"));
    else { strcpy(msg, tr("Modelo descargado: ya puedes elegirlo")); lt = 0; lo_equipo(); lo_lista(); lo_top = 0; for (int k = 0; k < nlg; k++) if (!strcmp(LG[k].ruta, dst)) lo_cur = k; } }

/* ---------- copiar al disco elegido uno que esta en otro ---------- */
/* una suma rapida para saber que lo escrito es lo leido: cuatro cuentas a la vez, de 8 en 8 bytes */
typedef struct { u64 h[4]; } su_t;
static void su_mas(su_t *s, const u8 *b, long n) { static u8 z[32]; const u64 *p = (const u64 *)b; for (; n >= 32; n -= 32, p += 4) for (int i = 0; i < 4; i++) { u64 x = (s->h[i] ^ p[i]) * 0x9E3779B97F4A7C15UL; s->h[i] = x ^ x >> 29; } if (n > 0) { memset(z, 0, 32); memcpy(z, p, n); z[31] ^= n; su_mas(s, z, 32); } }
#define CP_TROZO (4L << 20)
static u64 cp_t0; static void cp_dice(const char *que, const char *nom, u64 h, u64 n) { char a[24], b[24]; u64 t = z_ms() - cp_t0, v = t > 2000 ? h * 1000 / t : 0, q = v ? (n - h) / v : 0; snprintf(msg, 300, que, nom, h * 100 / MAX(n, 1), gb(h, a), gb(n, b)); int l = strlen(msg); if (v) snprintf(msg + l, 300 - l, q > 90 ? tr(", faltan %lu minutos (Esc para parar)") : tr(", faltan %lu segundos (Esc para parar)"), q > 90 ? (q + 59) / 60 : q); }
static int cp_sigue(void) { pump(0); return stop_req || quit; }
static int lo_aqui(const char *ruta) { int l = strlen(lo_dir); return !l || (!strncasecmp(ruta, lo_dir, l) && ruta[l] == '/'); }
static void lo_copia(int i) {
    if (i < 0 || i >= nlg || busy) return; lg_t g = LG[i]; char nom[128], base[200], dst[200], tmp[200], r[200], q[600], a[24], b[24]; const char *s = strrchr(g.ruta, '/'); u64 n = g.p.archivo; lo_equipo(); if (g.e || !lo_dir[0] || lo_aqui(g.ruta)) return;
    strncpy0(nom, s ? s + 1 : g.ruta, 128); if (pz_es(nom)) nom[strlen(nom) - 4] = 0; int np = lo_partes(n); snprintf(base, 200, "%s/%s", lo_dir, nom); if (np) pz_nombre(base, 0, dst); else strcpy(dst, base); snprintf(tmp, 200, "%s.parte", base);
    if (strlen(dst) > 126) { strcpy(msg, tr("El nombre del archivo es demasiado largo")); return; } if (pz_largo(dst) == n) { strcpy(msg, tr("Ya lo tienes")); return; } pz_borra(tmp, np); lo_equipo();
    if (n + (50ul << 20) > lo_libre) { snprintf(msg, 300, tr("No cabe en el disco: ocupa %s y quedan %s"), gb(n, a), gb(lo_libre, b)); return; } if (np > PZ_MAX) { strcpy(msg, tr("No cabe en el disco: es demasiado grande para FAT32")); return; }
    snprintf(q, 600, tr("¿Copiar %.90s a %s? Ocupa %s y quedan %s libres."), nom, lo_dir, gb(n, a), gb(lo_libre, b)); int l = strlen(q); if (np) snprintf(q + l, 600 - l, tr(" Se guarda en %d partes, porque el disco es FAT32; LUMEN lo usa como uno solo."), np); if (!ui_confirm(tr("Copiar modelo"), q)) return;
    z_mkdir(lo_dir); busy = 1; stop_req = 0; u8 *t = malloc(CP_TROZO); int de = mo_archivo(g.ruta), f = -1, e = !t ? -12 : de < 0 ? de : 0, paro = 0; su_t x = {{1, 2, 3, 4}}, y = x; u64 k = 0, t0 = cp_t0 = z_ms(), t1 = t0;
    while (!e && k < n && !(paro = cp_sigue())) {
        long m = MIN((u64)CP_TROZO, n - k), v = 0, w; if (np) m = MIN((u64)m, lo_tope - k % lo_tope); while (v < m && (w = mo_lee(de, t + v, m - v)) > 0) v += w; if (v < m) { e = -5; break; }
        if (!k || (np && k % lo_tope == 0)) { if (f >= 0) z_close(f); if (np) pz_nombre(tmp, k / lo_tope, r); else strcpy(r, tmp); if ((f = z_open(r, O_WRITE | O_CREATE | O_TRUNC)) < 0) { e = f; break; } }
        if (z_write(f, t, m) != m) { e = -28; break; } su_mas(&x, t, m); k += m; cp_dice(tr("Copiando %.60s: %lu %%, %s de %s"), nom, k, n); }
    if (f >= 0) z_close(f); if (de >= 0) mo_suelta(de); z_sync(); t1 = z_ms();
    if (!e && !paro) {   /* leerlo otra vez: que lo que hay en el disco sea lo que habia en el otro */
        cp_t0 = z_ms(); k = 0; if (np) pz_nombre(tmp, 0, r); else strcpy(r, tmp); f = mo_archivo(r); if (f < 0) e = f;
        while (!e && k < n && !(paro = cp_sigue())) { long m = MIN((u64)CP_TROZO, n - k), v = 0, w; if (np) m = MIN((u64)m, lo_tope - k % lo_tope); while (v < m && (w = mo_lee(f, t + v, m - v)) > 0) v += w; if (v < m) { e = -5; break; } su_mas(&y, t, m); k += m; cp_dice(tr("Comprobando la copia de %.60s: %lu %%, %s de %s"), nom, k, n); }
        if (f >= 0) mo_suelta(f); if (!e && !paro && memcmp(&x, &y, sizeof x)) e = 1; }
    if (!e && !paro) e = pz_mueve(tmp, base, np); if (e || paro) pz_borra(tmp, np); z_sync(); free(t); busy = 0; stop_req = 0;
    char o[300]; snprintf(o, 300, "[prueba] lumen copia: %s %lu de %lu en %d partes, error %d, %lu ms y %lu en comprobarla", e || paro ? "a medias" : "entera", k, n, np, e, t1 - t0, z_ms() - t1); z_log(o); if (quit) return;
    if (!e && !paro) { if (!strcmp(C.model, g.ruta)) { strcpy(C.model, dst); cfg_save(); } if (!strcmp(lo_abierto, g.ruta)) strcpy(lo_abierto, dst); }   /* si era el que se usaba, desde ahora el de aqui */
    lo_equipo(); lo_lista(); lo_cur = 0; for (int j = 0; j < nlg; j++) if (!strcmp(LG[j].ruta, e || paro ? g.ruta : dst)) lo_cur = j;
    if (paro) strcpy(msg, tr("Copia parada: no se ha guardado nada")); else if (e == 1) strcpy(msg, tr("La copia no ha salido igual que el original y se ha borrado. Prueba otra vez.")); else if (e) snprintf(msg, 300, "%s: %s", tr("No se pudo copiar el modelo"), z_errstr(e)); else snprintf(msg, 300, tr("Modelo copiado y comprobado en %s: ya no hace falta el otro disco"), lo_dir); }

/* ---------- elegir y conversar ---------- */
static void lo_panel(void) { md_q[0] = 0; qcur = 0; lo_top = lo_cur = 0; strcpy(msg, tr("Midiendo lo que puede este equipo...")); draw(); lo_equipo(); lo_lista(); if (!nlg) lt = 1; if (!nhf || !md_q[0]) hf_sugiere(); for (int i = 0; i < nlg; i++) if (!strcmp(LG[i].ruta, C.model)) lo_cur = lt ? 0 : i; strcpy(msg, tr("Los modelos de esta lista funcionan sin internet: nada de lo que escribes sale del equipo")); }
static void lo_elige(int i) {
    if (i < 0 || i >= nlg || busy) return; lg_t *g = &LG[i]; if (g->e) { snprintf(msg, 300, "%s%s%s%s", lo_error(g->e), g->clase[0] ? " (" : "", g->clase, g->clase[0] ? ")" : ""); return; } lo_equipo(); mo_juzga(&EQ, &g->p, &g->j); char v[200]; lo_frase(&g->j, &g->p, v, 200);
    if (g->j.cabe == CABE_NO) { snprintf(msg, 300, "%s", v); return; } if (g->j.cabe != CABE_BIEN) { char q[400]; snprintf(q, 400, tr("%s. ¿Usarlo de todas formas?"), v); if (!ui_confirm(tr("Modelo grande para este equipo"), q)) return; }
    strncpy0(C.model, g->ruta, 128); cfg_save(); mode = 0; snprintf(msg, 300, "%s: %s. %s", tr("Modelo"), model_name(C.model), tr("Se cargará con la primera pregunta")); char l[200]; snprintf(l, 200, "[prueba] lumen modelo local %s", g->ruta); z_log(l); }
static void lo_borra(int i) { if (i < 0 || i >= nlg || wait_busy()) return; char q[300], t[24]; snprintf(q, 300, tr("¿Borrar %.120s del disco? Ocupa %s."), LG[i].ruta, gb(LG[i].p.archivo, t)); if (!ui_confirm(tr("Borrar modelo"), q)) return; if (!strcmp(lo_abierto, LG[i].ruta)) { mo_cierra(); lo_abierto[0] = 0; } char base[128]; strcpy(base, LG[i].ruta); int pz = pz_es(base); if (pz) base[strlen(base) - 4] = 0; int e = pz_borra(base, pz); z_sync(); if (!strcmp(C.model, LG[i].ruta)) { C.model[0] = 0; cfg_save(); } snprintf(msg, 300, "%s", e ? z_errstr(e) : tr("Modelo borrado")); lo_equipo(); lo_lista(); lo_juzga_todo(); }
typedef struct { msg_t *m; sb_t b; u64 t, pri; } ldi_t;
/* lo que va entre <think> y </think> es lo que piensa antes de contestar */
static void lo_separa(ldi_t *x) { const char *p = x->b.p, *e; while (*p == ' ' || *p == '\n') p++; msg_t *m = x->m; m->t.n = m->r.n = 0; m->t.p[0] = m->r.p[0] = 0; e = strstr(p, "</think>"); int abre = !strncmp(p, "<think>", 7); if (!abre && !e) { if (strncmp("<think>", p, strlen(p))) sb_s(&m->t, p); } else { if (abre) p += 7; while (*p == '\n' || *p == ' ') p++; long n = e ? MAX(0, e - p) : (long)strlen(p); while (n && (p[n - 1] == '\n' || p[n - 1] == ' ')) n--; sb_add(&m->r, p, n); if (e) { p = e + 8; while (*p == '\n' || *p == ' ') p++; sb_s(&m->t, p); } } m->dirty = 1; }
static int lo_di(void *ctx, int q, const char *b, long n) {
    ldi_t *x = ctx; if (q == 0) snprintf(msg, 300, "%s %ld %%  (%s)", tr("Cargando el modelo en la memoria..."), n, tr("Esc para detener")); else if (q == 1) snprintf(msg, 300, "%s %ld %%  (%s)", tr("Leyendo la conversación..."), n, tr("Esc para detener"));
    else if (q == 2 && n && x->m) { if (!x->pri) { x->pri = z_ms(); snprintf(msg, 300, "%s  (%s)", tr("Contestando..."), tr("Esc para detener")); } sb_add(&x->b, b, n); lo_separa(x); }
    u64 t = z_ms(); if (t - x->t > 40) { x->t = t; zevent e; while (z_event(&e, 0)) handle(&e); } if (z_ms() - last_draw > 120) draw(); return stop_req || quit; }
static void lo_pregunta(conv_t *c, msg_t *m, char *er) {
    ldi_t x = {0}; int e = 0; if (!C.model[0]) { strcpy(er, tr("Elige un modelo en Modelo")); return; }
    if (strcmp(lo_abierto, C.model) || !mo_abierto()) {
        mo_cierra(); lo_abierto[0] = 0; mo_pide p; char cl[24]; mo_juicio j; busy = 1; lo_equipo(); e = mo_mira(C.model, &p, cl, 24, 0); if (e) { snprintf(er, 300, "%s", lo_error(e)); return; } mo_juzga(&EQ, &p, &j); if (j.cabe == CABE_NO || j.cabe == CABE_CERRANDO) { lo_frase(&j, &p, er, 300); return; }
        u64 t = z_ms(); zsys s; z_sysinfo(&s); u64 l0 = s.mem_free; e = mo_abre(C.model, j.fichas, lo_di, &x); if (e == MO_PARADO) { m->stopped = 1; return; } if (e) { snprintf(er, 300, "%s", lo_error(e)); return; } strcpy(lo_abierto, C.model); z_sysinfo(&s); lo_uso = l0 > s.mem_free ? l0 - s.mem_free : 0; lo_tarda = z_ms() - t;
        char l[200]; snprintf(l, 200, "[prueba] lumen local abierto en %lu ms, %lu MB, recuerda %u", z_ms() - t, lo_uso >> 20, j.fichas); z_log(l); t_send = z_ms(); }
    int lastu = -1; for (int i = c->n - 1; i >= 0; i--) if (c->m[i]->role == 0) { lastu = i; break; } if (lastu >= 0 && c->m[lastu]->img && c->m[lastu]->img[0]) { strcpy(er, tr("Los modelos en este equipo no ven imágenes")); return; }
    const char **t = malloc((c->n + 1) * sizeof *t); int *q = malloc((c->n + 1) * sizeof *q), n = 0; const char *sys = c->sys && c->sys[0] ? c->sys : C.sys; if (sys[0]) { q[n] = 0; t[n++] = sys; } sb_t u = {0};
    for (int i = 0; i < c->n; i++) { msg_t *k = c->m[i]; if (k->role == 2 || k == m || !k->t.n) continue; q[n] = k->role ? 2 : 1; t[n] = k->t.p; if (i == lastu && RAGT.n) { sb_add(&u, RAGT.p, RAGT.n); sb_s(&u, "\n---\n"); sb_s(&u, k->t.p); t[n] = u.p; } n++; }
    x.m = m; sb_add(&x.b, "", 0); mo_cuentas o = {0}; e = mo_charla(q, t, n, C.piensa, C.maxtok, C.temp, lo_di, &x, &o); u64 f = z_ms(); m->ms = f - t_send; m->tin = o.de_pregunta; m->tout = o.de_respuesta; if (e == MO_PARADO) m->stopped = 1; else if (e) snprintf(er, 300, "%s", lo_error(e));
    u32 dv = x.pri && f > x.pri ? (u32)(o.de_respuesta * 10000ull / (f - x.pri)) : 0; u32 hu = 2166136261u; for (long i = 0; i < x.b.n; i++) hu = (hu ^ (u8)x.b.p[i]) * 16777619u;
    char l[200]; snprintf(l, 200, "[prueba] lumen local: %u leidos de %u en %lu ms, %u dichos a %u.%u por segundo, huella %08x", o.releidas, o.de_pregunta, x.pri ? x.pri - t_send : 0, o.de_respuesta, dv / 10, dv % 10, hu); z_log(l); free(t); free(q); free(u.p); free(x.b.p); }

/* ---------- pantalla ---------- */
static int lo_filas(void) { return MAX(1, (W->h - SBH - (TB + 160)) / 42); }
static int lo_n(void) { return lt == 0 ? nlg : hf_sel >= 0 ? nha : nhf; }
static void lo_fila(int y, int x0, int w, int k, int sel, const char *a, const char *b, const char *c, u32 col, int id) { g_round(W, x0, y, w, 39, 4, k == lo_cur ? UI_ACC2 : UI_WHITE); if (sel) g_rect(W, x0, y + 4, 4, 31, UI_ACC); int cw = g_textw(c); zw_clip(W, x0 + 12, y, w - 24, 40); g_textb(W, x0 + 12, y + 3, a, UI_TEXT); int bw_ = g_textw(b); g_text(W, x0 + 12, y + 20, b, UI_MUTED); if (12 + bw_ + 16 + cw < w - 12) g_text(W, x0 + w - cw - 12, y + 20, c, col); else g_text(W, x0 + w - cw - 12, y + 3, c, col); zw_noclip(W); hz(x0, y, w, 39, id); }
static void draw_local(void) {
    int x0 = 28, w = W->w - 56, y = TB + 14; char t[300], a[24], b[24]; g_rect(W, 0, TB, W->w, W->h - TB - SBH, UI_BG); g_text2(W, x0, y, "Modelo en este equipo", UI_TEXT, 2); btn(W->w - 28 - bw("Cerrar"), y, bw("Cerrar"), 28, "Cerrar", 0, B_CLOSE); y += 38;
    snprintf(t, 300, tr("Este equipo: %s de memoria (%s libres) y %d núcleos. Se usa solo el procesador, no la tarjeta gráfica."), gm(EQ.memoria, a), gm(EQ.libre, b), mo_nucleos()); g_text(W, x0, y, t, UI_MUTED); y += 24;
    snprintf(t, 300, "%s (%d)", tr("Guardados"), nlg); int x = x0, l = g_textw(t) + 24; btn(x, y, l, 28, t, lt == 0 ? 2 : 0, B_LTAB0); x += l + 8; btn(x, y, bw("Buscar en Hugging Face"), 28, "Buscar en Hugging Face", lt == 1 ? 2 : 0, B_LTAB1); x += bw("Buscar en Hugging Face") + 16;
    if (lt == 0) btn(x0 + w - bw("Elegir archivo..."), y, bw("Elegir archivo..."), 28, "Elegir archivo...", 0, B_LOTRO); else { int bb = bw("Buscar"); int iw = MAX(100, x0 + w - bb - 8 - x); ui_input(W, x, y + 1, iw, 26, md_q, qcur, 1); hz(x, y + 1, iw, 26, F_SEARCH); btn(x0 + w - bb, y, bb, 28, "Buscar", 2, B_LBUSCA); } y += 38;
    if (lt == 0) g_text(W, x0, y, nlg ? "Haz clic en uno para usarlo." : "Todavía no hay ninguno. Búscalo en Hugging Face, o copia un archivo .gguf en la carpeta MODELOS de un disco.", UI_MUTED);
    else { if (hf_sel >= 0) { btn(x0, y - 5, bw("Volver"), 24, "Volver", 0, B_LATRAS); snprintf(t, 300, "%s  \xC2\xB7  %s: %s", HF[hf_sel].id, tr("licencia"), HF[hf_sel].lic[0] ? HF[hf_sel].lic : "?"); g_text(W, x0 + bw("Volver") + 12, y, t, UI_TEXT); } else g_text(W, x0, y, hf_sug ? "Recomendados para empezar. Escribe un nombre arriba para buscar entre todos." : "Primero los que funcionan aquí; el tamaño es el del archivo normal (Q4_K_M).", UI_MUTED);
        if (lo_dir[0]) { snprintf(t, 300, "%s %s (%s %s)", tr("Guardar en"), lo_dir, gb(lo_libre, a), tr("libres")); int tw = g_textw(t) + 20; if (hf_sel < 0 || x0 + bw("Volver") + 24 + (int)strlen(HF[hf_sel].id) * 8 + 200 + tw < x0 + w) btn(x0 + w - tw, y - 5, tw, 24, t, 0, B_LDISCO); } } y += 24;
    int n = lo_n(), rows = lo_filas(); lo_cur = MAX(0, MIN(lo_cur, n - 1)); if (lo_cur < lo_top) lo_top = lo_cur; if (lo_cur >= lo_top + rows) lo_top = lo_cur - rows + 1; lo_top = MAX(0, MIN(lo_top, n - rows));
    for (int k = lo_top; k < n && k < lo_top + rows; k++, y += 42) { char v[200], p[120]; u32 col;
        if (lt == 0) { lg_t *g = &LG[k]; if (g->e) { snprintf(v, 200, "%.150s", lo_error(g->e)); col = 0xDC2626; } else col = lo_frase(&g->j, &g->p, v, 200); int d = bw("Borrar"), cp = !g->e && lo_dir[0] && !lo_aqui(g->ruta) ? bw("Copiar") + 6 : 0, rl = strlen(g->ruta) - (pz_es(g->ruta) ? 4 : 0); snprintf(p, 120, "%s  \xC2\xB7  %s  \xC2\xB7  %.*s", gb(g->p.archivo, a), g->clase[0] ? g->clase : "?", MIN(rl, 44), g->ruta); lo_fila(y, x0, w - d - cp - 10, k, !strcmp(g->ruta, C.model), model_name(g->ruta), p, v, col, B_LROW + k); btn(x0 + w - d, y + 6, d, 27, "Borrar", 0, B_LDEL + k); if (cp) btn(x0 + w - d - cp, y + 6, cp - 6, 27, "Copiar", 0, B_LCOPIA + k); }
        else if (hf_sel >= 0) { ha_t *h = &HA[k]; col = lo_frase(&h->j, &h->p, v, 200); const char *nom = strrchr(h->n, '/') ? strrchr(h->n, '/') + 1 : h->n; snprintf(p, 120, "%s%s", gb(h->p.archivo, a), strcasestr(h->n, "q4_k_m") ? tr("  ·  recomendado") : ""); lo_fila(y, x0, w, k, 0, nom, p, v, col, B_HFILE + k); }
        else { hf_t *h = &HF[k]; mo_pide pd = {hf_ocupa(h), h->par, 0, 0, h->ctx, 0, 0}; if (h->sabe) col = lo_frase(&h->j, &pd, v, 200); else { snprintf(v, 200, "%s (%s)", lo_error(MO_OTRO_TIPO), h->clase); col = UI_MUTED; } if (h->n[0]) snprintf(p, 120, "%s  \xC2\xB7  %s", gb(pd.archivo, a), tr(h->n)); else snprintf(p, 120, "%s  \xC2\xB7  %s %ld", gb(pd.archivo, a), tr("descargas:"), h->veces); lo_fila(y, x0, w, k, 0, h->id, p, v, col, B_HROW + k); } }
    if (!n && lt == 1) g_text(W, x0, y + 8, "Ningún modelo coincide con la búsqueda.", UI_MUTED); }
static int draw_set_local(int x0, int y, int w) {
    char t[200]; g_textb(W, x0, y, "Modelo en este equipo", UI_TEXT); y += 22; int b = bw("Elegir modelo"); btn(x0, y, b, 28, "Elegir modelo", 2, B_LELIGE); snprintf(t, 200, "%s", C.model[0] ? model_name(C.model) : tr("ninguno")); g_text(W, x0 + b + 12, y + 6, t, UI_TEXT); y += 38;
    y += para(x0, y, w, tr("El modelo se ejecuta en este equipo: funciona sin internet, no necesita clave y nada de lo que escribes sale de aquí. Va más despacio que los de internet y los modelos pequeños se equivocan más."), UI_MUTED) * 18 + 10;
    g_textb(W, x0, y, "Pensar antes de contestar", UI_TEXT); y += 22; btn(x0, y, 60, 26, "Sí", C.piensa ? 2 : 0, B_LPIENSA); btn(x0 + 64, y, 60, 26, "No", C.piensa ? 0 : 2, B_LPIENSA); g_text(W, x0 + 136, y + 5, "Solo en los modelos que saben. Contestan mejor, pero tardan bastante más.", UI_MUTED); return y + 40; }
static void lo_act(int id) {
    if (id >= B_HFILE) { if (!wait_busy()) { lo_cur = id - B_HFILE; hf_baja(id - B_HFILE); } } else if (id >= B_HROW) { if (!wait_busy()) { lo_cur = id - B_HROW; hf_abre(id - B_HROW); } } else if (id >= B_LCOPIA) { if (!wait_busy()) { lo_cur = id - B_LCOPIA; lo_copia(id - B_LCOPIA); } } else if (id >= B_LDEL) lo_borra(id - B_LDEL); else if (id >= B_LROW) { if (!wait_busy()) { lo_cur = id - B_LROW; lo_elige(id - B_LROW); } }
    else if (id == B_LTAB0 || id == B_LTAB1) { lt = id - B_LTAB0; lo_top = lo_cur = 0; md_q[0] = 0; qcur = 0; if (!hf_sug || hf_sel >= 0) hf_sugiere(); } else if (id == B_LBUSCA) { if (!wait_busy()) hf_busca(); } else if (id == B_LATRAS) { lo_cur = MAX(0, hf_sel); hf_sel = -1; nha = lo_top = 0; } else if (id == B_LDISCO) { if (!wait_busy()) { lo_otro_disco(); cfg_save(); lo_juzga_todo(); } } else if (id == B_LPIENSA) { C.piensa = !C.piensa; cfg_save(); } else if (id == B_LELIGE) { mode = 2; lo_panel(); }
    else if (id == B_LOTRO && !wait_busy()) { char p[200] = ""; if (z_pick_file(tr("Elegir modelo"), ".gguf", p, 200) && p[0]) { int n = nlg; lo_pon(p); if (strlen(p) > 126) strcpy(msg, tr("El nombre del archivo es demasiado largo")); else for (int i = 0; i < nlg; i++) if (!strcasecmp(LG[i].ruta, p)) { lo_cur = i; lo_elige(i); break; } (void)n; } } }
static void lo_tecla(zevent *e) { int n = lo_n(), rows = lo_filas(); if (e->key == K_DOWN) lo_cur++; else if (e->key == K_UP) lo_cur--; else if (e->key == K_PGDN) lo_cur += rows; else if (e->key == K_PGUP) lo_cur -= rows; else if (e->key == K_TAB) lo_act(lt ? B_LTAB0 : B_LTAB1); else if (lt == 1 && hf_sel >= 0 && (e->key == K_LEFT || e->key == K_BS)) lo_act(B_LATRAS);
    else if (e->ch == '\n') { static char ult[80]; if (busy) wait_busy(); else if (lt == 0) lo_elige(lo_cur); else if (hf_sel >= 0) hf_baja(lo_cur); else if (hf_sug ? md_q[0] : strcmp(ult, md_q)) { strcpy(ult, md_q); hf_busca(); } else if (n) hf_abre(lo_cur); } else if (lt == 1 && ui_input_key(md_q, 70, &qcur, e) && hf_sel >= 0) { hf_sel = -1; nha = 0; lo_top = lo_cur = 0; } lo_cur = MAX(0, MIN(lo_cur, lo_n() - 1)); }
/* si lleva diez minutos sin usarse (o diez veces lo que costo cargarlo, si es mas), devolver la memoria: se vuelve a cargar con la proxima pregunta */
static void lo_reposo(void) { static u64 desde; static int era; if (!mo_abierto() || busy) { era = 0; return; } if (!era) { era = 1; desde = z_ms(); } if (z_ms() - desde > MAX(600000UL, lo_tarda * 10)) { mo_cierra(); lo_abierto[0] = 0; era = 0; strcpy(msg, tr("El modelo ha dejado libre la memoria; se cargará otra vez cuando preguntes")); need = 1; } }
