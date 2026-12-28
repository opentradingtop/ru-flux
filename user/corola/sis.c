/* Corola: lo que una app web le pide al sistema (Z.sis en JavaScript, pl_sis aqui): archivos, cuadros, red, camara, microfono, GPS,
   puerto serie, mandos, portapapeles, impresion, criptografia y grabaciones */
#include "prog.h"
#include "pagina.h"
#include "ztls.h"
#include "zcrypto.h"
#define cb_mkstrn cb_str_utf8
#define A(i) ((i) < argc ? a[i] : CB_UNDEF)
#define ES(x) !strcmp(q, x)
static char *tx[8]; static long tn[8];
static double num(cbv v) { double d = cb_isnum(v) ? cb_d(v) : cb_to_num(JS, v); return d == d ? d : 0; }
static cbv cad(const char *s) { return cb_mkstr(JS, s); } static cbv N(double d) { return d == d ? cb_num(d) : CB_UNDEF; }
static cbv bytes(const void *p, long n) { u8 *q; cbv v = cb_bytes_new(JS, -1, n, &q); if (v == CB_EMPTY) return CB_NULL; memcpy(q, p, n); return v; }
static cbv lista(int n, const cbv *v) { cb_obj *o = cb_new_array(JS, 0); for (int i = 0; i < n; i++) cb_arr_push(JS, o, v[i]); return cb_objv(o); }
static const char *txt(int i, int argc, cbv *a) { if (i >= argc || i >= 8) return ""; if (!tx[i]) { long n = 0; const char *s = cb_isundef(a[i]) || a[i] == CB_NULL ? "" : ap_txt(a[i], &n); if (!s) { s = ""; n = 0; } tx[i] = malloc(n + 1); memcpy(tx[i], s, n); tx[i][n] = 0; tn[i] = n; } return tx[i]; }
#define T(i) txt(i, argc, a)
/* ---------- los datos de la app ---------- */
static u64 sucio; int escribe_dato(const char *r, const void *b, long n) { int e = z_writefile(r, b, n); sucio = z_ms() + 1500; return e; }
void sis_sincro(int ya) { if (sucio && (ya || z_ms() >= sucio)) { sucio = 0; z_sync(); } }
/* un HTML suelto puede leer lo que tiene al lado (su letra, su imagen), pero nunca la carpeta del sistema: ahi estan los ajustes y las claves */
static int privado(const char *r) { for (const char *p = r; *p; p++) if (*p == '/') { static const char z[] = "zunzun"; int k = 0; while (k < 6 && (p[1 + k] | 32) == z[k]) k++; if ((k == 6 && (!p[7] || strchr("/. -", p[7]))) || p[1] == '.') return 1; } return 0; }
/* la carpeta de los datos, si falta. Si han desinstalado la app con ella abierta no se vuelve a crear. Lleva el nombre, para que Apps web sepa de quien es */
void crea_datos(void) { static int hecho; zdirent d; if (g_madre) { if (!hecho) z_mkdir(g_dat); hecho = 1; return; } if (hecho || (g_dir[0] && z_stat(g_dir, &d))) return; hecho = 1; z_wapp_datos(g_id, g_dat, 1); dato_pon("nombre", g_nom); }
static int ruta_dato(const char *n, char *o, int cap, int crea) { if (strstr(n, "..") || n[0] == '/') return -1; if (crea) { crea_datos(); const char *b = strchr(n, '/'); if (b) { snprintf(o, cap, "%s/%.*s", g_dat, (int)(b - n), n); z_mkdir(o); } } snprintf(o, cap, "%s/%s", g_dat, n); return 0; }
/* PERMISOS.TXT y VENTANA.TXT, en uno: APP.TXT de lineas clave=valor */
static char *dats; static void dats_lee(void) { if (dats) return; char p[128]; snprintf(p, 128, "%s/APP.TXT", g_dat); dats = z_readfile(p, 0); if (!dats) dats = calloc(1, 1); }
int dato_lee(const char *k, char *o, int cap) { dats_lee(); return z_wapp_val(dats, k, o, cap); }
void dato_pon(const char *k, const char *v) { dats_lee(); char va[64]; if (z_wapp_val(dats, k, va, 64) && !strcmp(va, v)) return; sb_t b = {0}; int l = strlen(k); for (char *p = dats; *p;) { char *e = strchr(p, '\n'); int m = e ? (int)(e - p) : (int)strlen(p); if (m && !(!strncmp(p, k, l) && p[l] == '=')) { sb_add(&b, p, m); sb_s(&b, "\n"); } p += m + (e != 0); } sb_f(&b, "%s=%s\n", k, v);
    free(dats); dats = b.p; zdirent d; if (!g_dir[0] && strcmp(k, "nombre") && z_stat(g_dat, &d)) return;   /* un HTML sin instalar no deja una carpeta solo por donde estaba su ventana */
    crea_datos(); char p[128]; snprintf(p, 128, "%s/APP.TXT", g_dat); escribe_dato(p, dats, strlen(dats)); }
/* lo que el sistema no pregunta por su cuenta (posicion, puerto serie, avisos): una vez, y se recuerda. Camara, microfono e Internet los
   vigila la guardia, que ya pregunta con el nombre de la app */
static int permiso(const char *n) {
    if (!strcmp(n, "camara") || !strcmp(n, "micro")) return 1; char k[40], v[8], m[300]; snprintf(k, 40, "permiso.%s", n); if (dato_lee(k, v, 8)) return v[0] == '1';
    snprintf(m, 300, _(!strcmp(n, "posicion") ? "«%s» quiere saber dónde estás (con el GPS enchufado)." : !strcmp(n, "serie") ? "«%s» quiere usar un aparato conectado por puerto serie (USB)." : "«%s» quiere enseñar avisos."), g_nom);
    int r = cuadro(m, "Permitir", "No permitir", 0, 0); dato_pon(k, r ? "1" : "0"); return r; }
/* ---------- archivos ---------- */
/* de accept (".json, image/..., application/pdf") a la lista de extensiones del selector */
static void extensiones(const char *s, char *o, int cap) {
    static const char *const M[][2] = {{"image/", "png,jpg,jpeg,gif,bmp,svg,ico"}, {"audio/", "mp3,wav,ogg,flac,m4a"}, {"video/", "mp4,avi,webm,mkv"}, {"text/plain", "txt,log,md"}, {"text/csv", "csv"}, {"text/html", "html,htm"}, {"text/", "txt,md,csv,html,css,js"}, {"application/json", "json"}, {"application/pdf", "pdf"}, {"application/zip", "zip"}, {"application/xml", "xml"},
        {"application/vnd.openxmlformats-officedocument.wordprocessingml", "docx"}, {"application/vnd.openxmlformats-officedocument.spreadsheetml", "xlsx"}, {"application/vnd.openxmlformats-officedocument.presentationml", "pptx"}, {"application/vnd.ms-excel", "xls,csv"}, {"application/msword", "doc"}, {"application/javascript", "js"}};
    int k = 0; o[0] = 0; while (*s) { while (*s == ' ' || *s == ',') s++; char t[100]; int n = 0; while (*s && *s != ',' && n < 99) t[n++] = (char)tolower(*s++); while (n && t[n - 1] == ' ') n--; t[n] = 0; if (!n) continue; const char *x = 0; if (t[0] == '.') x = t + 1; else if (!strcmp(t, "*/*")) { o[0] = 0; return; } else for (unsigned i = 0; i < sizeof M / sizeof *M; i++) if (!strncmp(t, M[i][0], strlen(M[i][0]))) { x = M[i][1]; break; }
        if (!x) { o[0] = 0; return; } if (k + (int)strlen(x) + 2 < cap) k += snprintf(o + k, cap - k, "%s%s", k ? "," : "", x); } }
static char ult[256];   /* la ultima carpeta usada */
static void recuerda(const char *r) { strncpy0(ult, r, 256); char *b = strrchr(ult, '/'); if (b) *b = 0; }
static void descargas(char *o, int cap) { char d[200]; z_docdir(d); snprintf(o, cap, "%s/Descargas", d); z_mkdir(o); }
/* el mismo archivo otra vez, sin cambios: no se hace otra copia */
static int igual(const char *r, const zdirent *e, const void *b, long m) { if (e->is_dir || (long)e->size != m) return 0; long n; u8 *x = z_readfile(r, &n); int si = x && n == m && !memcmp(x, b, m); free(x); return si; }
static int baja(const char *n, const void *b, long m, char *r, int cap) {
    char d[220], base[180], ext[24] = ""; descargas(d, 220); strncpy0(base, n[0] ? n : "descarga", 180); char *p = strrchr(base, '.'); if (p && p > base && strlen(p) < 20) { strcpy(ext, p); *p = 0; } zdirent e; snprintf(r, cap, "%s/%s%s", d, base, ext); for (int i = 2; i < 1000 && !z_stat(r, &e); i++) if (igual(r, &e, b, m)) return 0; else snprintf(r, cap, "%s/%s (%d)%s", d, base, i, ext); int x = z_writefile(r, b, m); z_sync(); return x; }
int quita(const char *r) { zdirent d, e; if (z_stat(r, &d)) return -1; if (d.is_dir) { char p[400]; while (!z_readdir(r, 0, &e)) { snprintf(p, 400, "%s/%s", r, e.name); if (quita(p)) return -1; } } return z_unlink(r); }
/* ---------- imagenes ---------- */
static u32 le(const u8 *p, int n, int gr) { u32 v = 0; for (int i = 0; i < n; i++) v |= (u32)p[gr ? n - 1 - i : i] << (8 * i); return v; }
/* como se hizo la foto (EXIF): de 1 a 8 */
int pl_codifica(const u32 *px, int w, int h, int jpeg, u8 **o, long *n) { if (jpeg) { long k = z_jpeg_encode(px, w, h, jpeg, o); *n = k; return k > 0 ? 0 : -1; } size_t m = 0; *o = co_png(px, w, h, &m, malloc); *n = (long)m; return *o ? 0 : -1; }
/* ---------- camara ---------- */
static long cam; static zmedida cam_m; static u8 *cam_b; static u32 *cam_px; static int cam_hay; static u64 cam_t; static int cam_mal;
static int dif(int a, int b) { return a > b ? a - b : b - a; }
static int cam_abre(int w, int h) {
    if (cam) return 1; static zcamara f[4]; long n = z_camara(0, 0, f, 4); if (n <= 0) { anuncio(_("No hay ninguna cámara conectada."), 0); return 0; } int hecho = 0;
    for (int i = 0; i < MIN(n, 4) && !hecho; i++) { zcamara_pide p; long mejor = -1; memset(&p, 0, sizeof p); memcpy(p.nombre, f[i].nombre, 16);
        for (u32 k = 0; k < MIN(f[i].n, 24u); k++) { zmedida *m = &f[i].medidas[k]; long d = (dif(m->ancho, w) + dif(m->alto, h)) * 4L + (m->formato ? 40 : 0) + (m->ritmo > 1000000 ? 2000 : 0); if (mejor < 0 || d < mejor) { mejor = d; p.m = *m; } }
        if (mejor < 0) continue; long r = z_camara(1, 0, &p, 0); if (r > 0) { cam = r; cam_m = p.m; hecho = 1; } else if (i == n - 1) { if (r == -13) cam_mal = 1; anuncio(_(r == -16 ? "La cámara la está usando otro programa." : r == -13 ? "Esta app no tiene permiso para usar la cámara (se cambia en Configuración)." : "La cámara no se deja encender."), 0); } }
    if (!cam) return 0; long k = (long)cam_m.ancho * cam_m.alto; free(cam_b); free(cam_px); cam_b = malloc(k * 2 + 65536); cam_px = calloc(k, 4); cam_hay = 0; cam_t = z_ms(); return cam_b && cam_px; }
static void cam_cierra(void) { if (cam) z_camara(3, cam, 0, 0); cam = 0; free(cam_b); free(cam_px); cam_b = 0; cam_px = 0; }
static int cl(int v) { return v < 0 ? 0 : v > 255 ? 255 : v; }
static void cam_mira(void) { if (!cam) return; long k = (long)cam_m.ancho * cam_m.alto, n = z_camara(2, cam, cam_b, k * 2 + 65536); if (n <= 0) return;
    if (cam_m.formato == 0) { if (n < k * 2) return; for (long i = 0; i + 1 < k; i += 2) { const u8 *p = cam_b + i * 2; int u = p[1] - 128, v = p[3] - 128, r = (409 * v + 128) >> 8, g = (-100 * u - 208 * v + 128) >> 8, b = (516 * u + 128) >> 8; for (int j = 0; j < 2; j++) { int y = (298 * (p[j * 2] - 16)) >> 8; cam_px[i + j] = cl(y + r) << 16 | cl(y + g) << 8 | cl(y + b); } } cam_hay = 1; }
    else { u32 *o = 0; int w, h; if (!z_jpeg_decode(cam_b, n, &o, &w, &h) && o) { if (w == cam_m.ancho && h == cam_m.alto) { memcpy(cam_px, o, k * 4); cam_hay = 1; } } free(o); } }
/* ---------- microfono ---------- */
static int mic; static cbv mic_lee(void) { if (!mic) return CB_NULL; static short b[9600]; static float f[48000]; int n = 0; while (n + 4800 <= 48000) { long r = z_rec_read(b, sizeof b); if (r < 4) break; for (int i = 0; i < r / 4; i++) f[n++] = (b[i * 2] + b[i * 2 + 1]) / 65536.0f; if (r < (long)sizeof b) break; } return bytes(f, n * 4L); }
/* ---------- puertos serie ---------- */
static struct { char n[16]; long h; } sp[4];
static int sp_de(const char *n) { for (int i = 0; i < 4; i++) if (sp[i].h > 0 && !strcmp(sp[i].n, n)) return i; return -1; }
/* ---------- grabar (MediaRecorder): el sonido en MP3; con imagen, un AVI ---------- */
#define GRF 15
static struct grab { int hay, w, h, hz; zmp3 *mp3; sb_t o; zavi_t avi; char r[64]; u64 t0; short *son; int nson; double fase; float uy, ux; } G[4];
static int g_abre(int w, int h, int hz, int kbps) { int i = 0; while (i < 4 && G[i].hay) i++; if (i == 4) return 0; struct grab *g = &G[i]; memset(g, 0, sizeof *g); g->w = w & ~1; g->h = h & ~1; g->hz = hz; g->son = malloc(1152 * 16 * 4); if (!g->son) return 0; g->t0 = z_ms();
    if (w) { snprintf(g->r, 64, "/rd/tmp/GRAB%d%d.AVI", (int)(z_ms() % 100000), i); if (zavi_open(&g->avi, g->r, g->w, g->h, GRF, hz ? 48000 : 0)) { free(g->son); return 0; } } else { kbps = kbps < 48 ? 48 : kbps > 320 ? 320 : kbps; static const int K[] = {48, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320}; int k = 128; for (int j = 0; j < 11; j++) if (K[j] <= kbps) k = K[j]; g->mp3 = mp3e_new(48000, 2, k); if (!g->mp3) { free(g->son); return 0; } }
    g->hay = 1; return i + 1; }
static void g_vacia(struct grab *g) { if (!g->nson) return; if (g->mp3) { static u8 ob[1 << 16]; long k = mp3e_put(g->mp3, g->son, g->nson, ob); if (k > 0) sb_add(&g->o, ob, k); } else { for (int i = 0; i < g->nson; i++) g->son[i] = (short)((g->son[i * 2] + g->son[i * 2 + 1]) / 2); zavi_audio(&g->avi, g->son, g->nson); } g->nson = 0; }
static void g_son(struct grab *g, const float *x, const float *y, long n) { double paso = g->hz / 48000.0; if (!g->hz) return; /* a 48 kHz, uniendo las muestras con rectas */
    for (long i = 0; i < n; i++) { float a = g->ux, b = g->uy; while (g->fase < 1) { float f = (float)g->fase, l = a + (x[i] - a) * f, r = b + (y[i] - b) * f; l = l < -1 ? -1 : l > 1 ? 1 : l; r = r < -1 ? -1 : r > 1 ? 1 : r; g->son[g->nson * 2] = (short)(l * 32767); g->son[g->nson * 2 + 1] = (short)(r * 32767); if (++g->nson == 1152 * 8) g_vacia(g); g->fase += paso; } g->fase -= 1; g->ux = x[i]; g->uy = y[i]; } }
static void g_cuadro(struct grab *g, u32 m) { int w, h; if (!g->w || co_mapa_mide(D, m, &w, &h) != 1 || !w || !h) return; long toca = (long)((z_ms() - g->t0) * GRF / 1000); if (g->avi.frames > toca) return;
    u32 *p = malloc((size_t)w * h * 4), *o = malloc((size_t)g->w * g->h * 4); if (p && o) { co_puntos(D, m, p); for (int y = 0; y < g->h; y++) for (int x = 0; x < g->w; x++) { u32 c = p[(long)(y * h / g->h) * w + x * w / g->w], a = c >> 24; o[(long)y * g->w + x] = a == 255 ? c & 0xFFFFFF : ((c >> 16 & 255) * a / 255) << 16 | ((c >> 8 & 255) * a / 255) << 8 | (c & 255) * a / 255; }
        u8 *j = 0; long n = z_jpeg_encode(o, g->w, g->h, 82, &j); if (n > 0) { while (g->avi.frames && g->avi.frames < toca) zavi_frame(&g->avi, 0, 0); zavi_frame(&g->avi, j, n); } free(j); } free(p); free(o); }
static cbv g_saca(struct grab *g, int fin) { cbv r; g_vacia(g); if (g->mp3) { if (fin) { static u8 ob[1 << 15]; long k = mp3e_end(g->mp3, ob); if (k > 0) sb_add(&g->o, ob, k); mp3e_free(g->mp3); } r = bytes(g->o.p ? g->o.p : "", g->o.n); g->o.n = 0; if (fin) { free(g->o.p); free(g->son); g->hay = 0; } return r; }
    if (!fin) return CB_NULL; zavi_close(&g->avi); long n; u8 *b = z_readfile(g->r, &n); r = b ? bytes(b, n) : CB_NULL; free(b); z_unlink(g->r); free(g->son); g->hay = 0; return r; }
/* ---------- leer sonido: WAV y MP3 ---------- */
static cbv sonido(const u8 *b, long n) {
    float *c[2] = {0, 0}; long k = 0, cap = 0; int hz = 0, nc = 0;
    if (n > 44 && !memcmp(b, "RIFF", 4) && !memcmp(b + 8, "WAVE", 4)) { int fmt = 0, bits = 0, al = 0; const u8 *d = 0; long dn = 0; for (long p = 12; p + 8 <= n;) { u32 l = le(b + p + 4, 4, 0); if (!memcmp(b + p, "fmt ", 4)) { fmt = le(b + p + 8, 2, 0); nc = le(b + p + 10, 2, 0); hz = le(b + p + 12, 4, 0); al = le(b + p + 20, 2, 0); bits = le(b + p + 22, 2, 0); if (fmt == 0xFFFE && l >= 26) fmt = le(b + p + 32, 2, 0); } else if (!memcmp(b + p, "data", 4)) { d = b + p + 8; dn = MIN((long)l, n - p - 8); break; } p += 8 + (long)l + (l & 1); }
        if (!d || !nc || !al || !hz || (fmt != 1 && fmt != 3)) return CB_NULL; k = dn / al; int m = MIN(nc, 2), by = bits / 8; for (int j = 0; j < m; j++) { c[j] = malloc(k * 4 + 4); for (long i = 0; i < k; i++) { const u8 *p = d + i * al + j * by; c[j][i] = fmt == 3 ? (by == 4 ? *(const float *)p : (float)*(const double *)p) : by == 1 ? (p[0] - 128) / 128.0f : by == 2 ? (short)le(p, 2, 0) / 32768.0f : by == 3 ? ((i32)(le(p, 3, 0) << 8) >> 8) / 8388608.0f : (i32)le(p, 4, 0) / 2147483648.0f; } } nc = m; }
    else { if (n > 4 && memcmp(b, "ID3", 3) && !(b[0] == 0xFF && (b[1] & 0xE0) == 0xE0)) return CB_NULL; zmp3d *d = mp3d_new(); short *t = malloc(1152 * 4 * 2); long p = 0; while (p < n) { int u = 0, z = 0, h = 0, s = mp3d_frame(d, b + p, n - p, t, &u, &z, &h); if (!u) break; p += u; if (s <= 0) continue; if (!hz) { hz = z; nc = h; } if (k + s > cap) { cap = MAX(cap * 2, 1L << 18); for (int j = 0; j < nc; j++) c[j] = realloc(c[j], cap * 4); } for (int i = 0; i < s; i++) for (int j = 0; j < nc; j++) c[j][k + i] = t[i * h + (j < h ? j : 0)] / 32768.0f; k += s; } free(d); free(t); if (!hz) return CB_NULL; }
    cb_obj *o = cb_new_array(JS, 0); cb_arr_push(JS, o, cb_num(hz)); for (int j = 0; j < nc; j++) { u8 *q; cbv v = cb_bytes_new(JS, 7, k, &q); if (v != CB_EMPTY) memcpy(q, c[j], k * 4); cb_arr_push(JS, o, v); free(c[j]); } return cb_objv(o); }
/* ---------- criptografia ---------- */
static int cual(const char *s) { while (*s && (*s < '0' || *s > '9')) s++; int v = atoi(s); return v == 1 || v == 256 || v == 384 || v == 512 ? v : 0; }
static int hlargo(int h) { return h == 1 ? 20 : h / 8; }
static void hash_(int h, const u8 *d, long n, u8 *o) { if (h == 1) red_sha1(d, n, o); else zc_hash(h, d, n, o); }
static void hmac_(int h, const u8 *k, int kl, const u8 *d, long n, u8 *o) { if (h != 1) { zc_hmac(h, k, kl, d, n, o); return; } u8 t[20], *m = malloc(MAX(n, 20) + 64), kk[20]; if (kl > 64) { red_sha1(k, kl, kk); k = kk; kl = 20; } for (int i = 0; i < 64; i++) m[i] = (i < kl ? k[i] : 0) ^ 0x36; memcpy(m + 64, d, n); red_sha1(m, 64 + n, t); for (int i = 0; i < 64; i++) m[i] = (i < kl ? k[i] : 0) ^ 0x5C; memcpy(m + 64, t, 20); red_sha1(m, 84, o); free(m); }
static u8 gf(u8 a, u8 b) { u8 r = 0; while (b) { if (b & 1) r ^= a; a = (u8)(a << 1 ^ (a >> 7) * 0x1B); b >>= 1; } return r; }
/* descifrar un bloque AES (solo para CBC): las vueltas al reves, con la caja inversa sacada de la de cifrar */
static void aes_atras(const u8 *k, int kl, const u8 *in, u8 *o) {
    static u8 S[256], I[256]; static int ok; if (!ok) { u8 p = 1, q = 1; do { p ^= (u8)(p << 1) ^ (p >> 7) * 0x1B; q ^= q << 1; q ^= q << 2; q ^= q << 4; q ^= (q >> 7) * 0x09; u8 x = q ^ (u8)(q << 1 | q >> 7) ^ (u8)(q << 2 | q >> 6) ^ (u8)(q << 3 | q >> 5) ^ (u8)(q << 4 | q >> 4); S[p] = x ^ 0x63; } while (p != 1); S[0] = 0x63; for (int i = 0; i < 256; i++) I[S[i]] = (u8)i; ok = 1; }
    int nk = kl / 4, nr = nk + 6; u8 w[240]; memcpy(w, k, kl); u8 rc = 1; for (int i = nk; i < 4 * (nr + 1); i++) { u8 t[4]; memcpy(t, w + i * 4 - 4, 4); if (i % nk == 0) { u8 z = t[0]; t[0] = S[t[1]] ^ rc; t[1] = S[t[2]]; t[2] = S[t[3]]; t[3] = S[z]; rc = gf(rc, 2); } else if (nk > 6 && i % nk == 4) for (int j = 0; j < 4; j++) t[j] = S[t[j]]; for (int j = 0; j < 4; j++) w[i * 4 + j] = w[(i - nk) * 4 + j] ^ t[j]; }
    u8 s[16], t[16]; for (int i = 0; i < 16; i++) s[i] = in[i] ^ w[nr * 16 + i]; for (int r = nr - 1; r >= 0; r--) { for (int c = 0; c < 4; c++) for (int j = 0; j < 4; j++) t[((c + j) & 3) * 4 + j] = I[s[c * 4 + j]]; for (int i = 0; i < 16; i++) t[i] ^= w[r * 16 + i]; if (r) for (int c = 0; c < 4; c++) { u8 *x = t + c * 4; for (int j = 0; j < 4; j++) s[c * 4 + j] = gf(x[j], 14) ^ gf(x[(j + 1) & 3], 11) ^ gf(x[(j + 2) & 3], 13) ^ gf(x[(j + 3) & 3], 9); } else memcpy(s, t, 16); } memcpy(o, s, 16); }
static cbv cripto(int argc, cbv *a) {
    const char *op = T(0), *al = T(1); u64 n = 0, m = 0, k = 0, x = 0; u8 *d, *p, *key, *ad, h[64];
    if (!strcmp(op, "resumen")) { int c = cual(al); d = cb_bytes(A(2), &n); if (!c || !d) return CB_NULL; hash_(c, d, n, h); return bytes(h, hlargo(c)); }
    if (!strcmp(op, "hmac")) { int c = cual(al); key = cb_bytes(A(2), &k); d = cb_bytes(A(3), &n); if (!c || !key || !d) return CB_NULL; hmac_(c, key, (int)k, d, n, h); return bytes(h, hlargo(c)); }
    if (!strcmp(op, "deriva")) { int c = cual(T(2)), hl = hlargo(c); key = cb_bytes(A(3), &k); d = cb_bytes(A(4), &n); int it = (int)num(A(5)), nb = (int)num(A(6)); ad = cb_bytes(A(7), &x); if (!c || !key || !d || nb < 1 || nb > 4096) return CB_NULL; u8 *o = malloc(nb + 64), *t = malloc(n + 8 + 64 + x);
        if (!strncasecmp(al, "PBKDF2", 6)) { for (int i = 0, b = 1; i < nb; i += hl, b++) { u8 u[64], f[64]; memcpy(t, d, n); t[n] = b >> 24; t[n + 1] = b >> 16; t[n + 2] = b >> 8; t[n + 3] = b; hmac_(c, key, (int)k, t, n + 4, u); memcpy(f, u, hl); for (int j = 1; j < it; j++) { hmac_(c, key, (int)k, u, hl, u); for (int z = 0; z < hl; z++) f[z] ^= u[z]; } memcpy(o + i, f, MIN(hl, nb - i)); } }
        else { u8 prk[64], u[64]; int ul = 0; hmac_(c, d, (int)n, key, k, prk); for (int i = 0, b = 1; i < nb; i += hl, b++) { memcpy(t, u, ul); if (ad) memcpy(t + ul, ad, x); t[ul + x] = b; hmac_(c, prk, hl, t, ul + x + 1, u); ul = hl; memcpy(o + i, u, MIN(hl, nb - i)); } }
        cbv r = bytes(o, nb); free(o); free(t); return r; }
    int ci = !strcmp(op, "cifra"); if (!ci && strcmp(op, "descifra")) return CB_NULL; key = cb_bytes(A(2), &k); u8 *iv = cb_bytes(A(3), &m); d = cb_bytes(A(4), &n); ad = cb_bytes(A(5), &x); if (!key || !iv || !d || (k != 16 && k != 24 && k != 32)) return CB_NULL; static zgcm g;
    if (!strcasecmp(al, "AES-GCM")) { if (m != 12) return CB_NULL; gcm_init(&g, key, (int)k); if (ci) { p = malloc(n + 16); gcm_seal(&g, iv, ad, (int)x, d, n, p, p + n); cbv r = bytes(p, n + 16); free(p); return r; } if (n < 16) return CB_NULL; p = malloc(n); cbv r = gcm_open(&g, iv, ad, (int)x, d, n - 16, p, d + n - 16) ? CB_NULL : bytes(p, n - 16); free(p); return r; }
    if (m != 16) return CB_NULL; zc_aes_key(&g, key, (int)k); if (!strcasecmp(al, "AES-CTR")) { u8 c[16], s[16]; memcpy(c, iv, 16); p = malloc(n + 1); for (u64 i = 0; i < n; i++) { if (!(i & 15)) { zc_aes_enc(&g, c, s); for (int j = 15; j >= 0 && !++c[j]; j--) ; } p[i] = d[i] ^ s[i & 15]; } cbv r = bytes(p, n); free(p); return r; }
    if (strcasecmp(al, "AES-CBC")) return CB_NULL; if (ci) { u64 t = (n / 16 + 1) * 16; p = malloc(t); u8 c[16]; memcpy(c, iv, 16); for (u64 i = 0; i < t; i += 16) { for (int j = 0; j < 16; j++) c[j] ^= i + j < n ? d[i + j] : (u8)(t - n); u8 o[16]; zc_aes_enc(&g, c, o); memcpy(c, o, 16); memcpy(p + i, o, 16); } cbv r = bytes(p, t); free(p); return r; }
    if (!n || n % 16) return CB_NULL; p = malloc(n); for (u64 i = 0; i < n; i += 16) { aes_atras(key, (int)k, d + i, p + i); for (int j = 0; j < 16; j++) p[i + j] ^= i ? d[i - 16 + j] : iv[j]; } u8 f = p[n - 1]; int mal = f < 1 || f > 16; for (int j = 0; !mal && j < f; j++) mal = p[n - 1 - j] != f; cbv r = mal ? CB_NULL : bytes(p, n - f); free(p); return r; }
/* ---------- imprimir ---------- */
static struct { Co *d; u32 **pg; int n; } IMP;
static void imp_suelta(void) { for (int i = 0; i < IMP.n; i++) free(IMP.pg[i]); free(IMP.pg); IMP.pg = 0; IMP.n = 0; }
/* donde cortar la hoja: la ultima fila lisa (o igual a la de encima) de su parte de abajo, para no partir una linea de texto */
static int corte(const u32 *p, int w, int h) { for (int y = h - 1; y > h - h / 6; y--) { const u32 *l = p + (long)y * w; int liso = 1; for (int x = 1; x < w && liso; x++) liso = l[x] == l[0]; if (liso) return y; } for (int y = h - 1; y > h - h / 6; y--) if (!memcmp(p + (long)y * w, p + (long)(y - 1) * w, w * 4)) return y; return h; }
static void imp_hace(zpdoc *d, const zpset *s, void *c) { (void)s; (void)c; imp_suelta(); double pw = zp_pw(d), ph = zp_ph(d), mg = 28; float w = (float)((pw - 2 * mg) * 96 / 72), h = (float)((ph - 2 * mg) * 96 / 72);
    float al = co_imprime(IMP.d, w, h, 1); int hojas = (int)(al / h) + 1; float e = hojas > 20 ? 1 : hojas > 6 ? 1.5f : 2; if (e > 1) al = co_imprime(IMP.d, w, h, e); int iw = (int)(w * e), ih = (int)(h * e); float y = 0;
    for (int k = 0; k < 200 && (k == 0 || y < al - 2); k++) { co_hoja_en(IMP.d, y); u32 *p = malloc((size_t)iw * ih * 4); if (!p) break; memcpy(p, co_px(IMP.d), (size_t)iw * ih * 4); int f = y + h >= al ? ih : corte(p, iw, ih); for (long i = 0; i < (long)iw * ih; i++) p[i] = i >= (long)f * iw ? 0xFFFFFF : p[i] & 0xFFFFFF; float an = y + f / e; if (y + h > al) { /* la ultima no baja del todo: el motor la deja pegada al final */ float sob = y + h - al; int q = (int)(sob * e + 0.5f); if (q > 0 && q < ih && al > h) { memmove(p, p + (long)q * iw, (size_t)(ih - q) * iw * 4); for (long i = (long)(ih - q) * iw; i < (long)iw * ih; i++) p[i] = 0xFFFFFF; } }
        IMP.pg = realloc(IMP.pg, (IMP.n + 1) * sizeof *IMP.pg); IMP.pg[IMP.n++] = p; zp_page(d); zp_image(d, mg, mg, pw - 2 * mg, ph - 2 * mg, p, iw, ih); y = an; }
    co_imprime(IMP.d, 0, 0, 1); }
static void imprime(Co *d) { IMP.d = d; zp_dialog(g_nom, imp_hace, 0); imp_suelta(); IMP.d = 0; revisa(); }
/* un documento que la app monta aparte para imprimirlo (window.open + document.write + print): sin guiones, con sus imagenes incrustadas */
void imprime_html(const char *s, long n) { Co *d = co_nuevo(800, 600); if (!d) return; letras_en(d); co_html(d, s, n); co_cuadro(d, 0); fotos_en(d); imprime(d); co_fin(d); }
/* ---------- la red, de vuelta ---------- */
void sis_red(void) { rmsg *m; int k = 0; while (k++ < 200 && (m = red_saca())) { if (m->id < 0) { pag_red(m); red_libera(m); continue; } cbv v[5] = { cb_num(m->id), cb_num(m->que), CB_UNDEF, CB_UNDEF, CB_UNDEF }; int q = m->que;
        if (q == 1) { v[2] = cb_num(m->st); v[3] = cad(m->b); v[4] = cad(m->c ? m->c : ""); } else if (q == 2) v[2] = bytes(m->b, m->n); else if (q == 6) v[2] = m->st ? cb_mkstrn(JS, m->b, m->n) : bytes(m->b, m->n); else if (q == 7) { v[2] = cb_num(m->st); v[3] = cad(m->b); } else if (q > 3) v[2] = cad(m->b);
        ap_llama("red", 5, v); red_libera(m); } }
static double gps_o[7]; static int gps_on, gps_hay; static u64 gps_t;
static void gps_mira(void) { if (!gps_on || z_ms() - gps_t < 100) return; gps_t = z_ms(); double o[6]; int r = co_lugar(z_ms(), o); if (r == 1) { memcpy(gps_o, o, sizeof o); u32 t[6]; z_time(t); gps_o[6] = z_utc_seg() * 1000.0; gps_hay = 1; } else if (r < 0) gps_hay = gps_hay ? 1 : -1; else if (gps_hay < 0) gps_hay = 0; }
void sis_cierra(void) { marcos_fin(); cam_cierra(); if (mic) { z_rec_stop(); mic = 0; } for (int i = 0; i < 4; i++) if (sp[i].h > 0) { z_serie(4, sp[i].h, 0, 0); sp[i].h = 0; } if (gps_on) { double o[6]; co_lugar(0, o); gps_on = 0; } for (int i = 0; i < 4; i++) if (G[i].hay) { if (G[i].w) { zavi_close(&G[i].avi); z_unlink(G[i].r); } G[i].hay = 0; } if (g_fijo) { zw_op(W->id, 6, 0, 0); g_fijo = 0; } g_despierto = 0; sis_sincro(1); }
static cbv archivo(const char *r) { long n; void *b = z_readfile(r, &n); if (!b) return CB_NULL; cbv v = bytes(b, n); free(b); return v; }
static cbv rutas(const char *s) { cb_obj *o = cb_new_array(JS, 0); while (*s) { const char *e = strchr(s, '\n'); int l = e ? (int)(e - s) : (int)strlen(s); if (l) cb_arr_push(JS, o, cb_mkstrn(JS, s, l)); s += l + (e != 0); } return cb_objv(o); }
static cbv hace(const char *q, int argc, cbv *a) {
    if (g_pagina) { cbv v; if (pag_sis(q, argc, a, &v)) return v; }   /* una pagina de Internet: lo que puede pedir esta en pagina.c */
    u64 m = 0; u8 *b; char r[420]; long n;
    /* lo que se pide muchas veces por segundo, primero */
    if (ES("mandos")) { z_joy_raw = 1; g_mandos = (u32)z_ms(); cb_obj *o = cb_new_array(JS, 0); for (int i = 0; i < 4 && g_mando[i].hay; i++) { struct mando *g = &g_mando[i]; cbv t[3], x[4], y[16]; x[0] = cb_num(g->x); x[1] = cb_num(g->y); x[2] = x[3] = cb_num(0); for (int j = 0; j < 12; j++) y[j] = cb_num(g->b >> j & 1); y[12] = cb_num(g->y < 0); y[13] = cb_num(g->y > 0); y[14] = cb_num(g->x < 0); y[15] = cb_num(g->x > 0); t[0] = cad("Mando USB"); t[1] = lista(4, x); t[2] = lista(16, y); cbv f = lista(3, t); cb_arr_push(JS, o, f); } return cb_objv(o); }
    if (ES("camaraPinta")) { cam_mira(); if (cam_hay) co_cuadro_video(D, (u32)num(A(0)), cam_m.ancho, cam_m.alto, cam_px); g_despierto |= 2; return cb_bool(cam_hay); }
    if (ES("marcoRaton")) { marco_raton((int)num(A(0)), (int)num(A(1)), (float)num(A(2)), (float)num(A(3)), (int)num(A(4))); return CB_TRUE; } if (ES("marcoMide")) { marco_mide((int)num(A(0)), (float)num(A(1)), (float)num(A(2)), (float)num(A(3)), (float)num(A(4))); return CB_TRUE; }
    if (ES("marcoAbre")) { b = cb_bytes(A(0), &m); return cb_num(b ? marco_abre((char *)b, (long)m, (float)num(A(1)), (float)num(A(2)), cb_truthy(A(3))) : 0); } if (ES("marcoMapa")) { marco_mapa((int)num(A(0)), (u32)num(A(1))); return CB_TRUE; } if (ES("marcoCierra")) { marco_cierra((int)num(A(0))); return CB_TRUE; }
    if (ES("marcoRueda")) { marco_rueda((int)num(A(0)), (float)num(A(1)), (float)num(A(2)), num(A(3)), num(A(4))); return CB_TRUE; } if (ES("marcoFoco")) { marco_foco((int)num(A(0))); return CB_TRUE; } if (ES("marcoDi")) { b = cb_bytes(A(1), &m); if (b) marco_di((int)num(A(0)), b, (long)m); return CB_TRUE; }
    if (ES("madre")) return cb_bool(g_madre); if (ES("sinGuiones")) return cb_bool(g_sin_guiones);
    if (ES("delSistema")) { if (!g_sis) return CB_NULL; cbv v[2] = { cb_bool(z_ff()), cb_num(TH.lang) }; return lista(2, v); }   /* si hay Firefox y el idioma del sistema (0 espanol, 1 ingles, 2 aleman) */
    if (ES("instala") || ES("abreFuera")) { if (!g_sis) return CB_FALSE; /* de paso por la memoria: no deja nada en el disco */ const char *s = T(0), *x = strrchr(s, '/'); z_mkdir("/rd/tmp/CONVERSOR"); snprintf(r, 420, "/rd/tmp/CONVERSOR/%s", x ? x + 1 : s); b = cb_bytes(A(1), &m); if (!b || !s[0]) return CB_FALSE; int e = z_writefile(r, b, m); if (e) { char t[200]; snprintf(t, 200, "%s: %s", _("No se ha podido guardar"), z_errstr(e)); anuncio(t, 0); return CB_FALSE; }
        return cb_bool(z_spawn(q[0] == 'i' ? "/rd/bin/apps" : "/rd/bin/polen", r) > 0); }
    if (ES("microLee")) return mic_lee();
    if (ES("serieLee")) { int i = sp_de(T(0)); if (i < 0) return CB_NULL; static u8 t[4096]; n = z_serie(2, sp[i].h, t, sizeof t); if (n < 0) { z_serie(4, sp[i].h, 0, 0); sp[i].h = 0; return CB_NULL; } return bytes(t, n); }
    if (ES("serieManda")) { int i = sp_de(T(0)); b = cb_bytes(A(1), &m); if (i < 0 || !b) return CB_FALSE; u64 o = 0, t0 = z_ms(); while (o < m && z_ms() - t0 < 2000) { n = z_serie(3, sp[i].h, b + o, m - o); if (n < 0) return CB_FALSE; o += n; if (!n) z_sleep(1); } return CB_TRUE; }
    if (ES("posicion")) { gps_mira(); if (gps_hay != 1) return CB_NULL; cbv v[7]; for (int i = 0; i < 7; i++) v[i] = N(gps_o[i]); return lista(7, v); }
    if (ES("grabaCuadro") || ES("grabaSon")) { int i = (int)num(A(0)) - 1; if (i < 0 || i > 3 || !G[i].hay) return CB_FALSE; if (q[5] == 'C') g_cuadro(&G[i], (u32)num(A(1))); else { u64 y; b = cb_bytes(A(1), &m); u8 *c = cb_bytes(A(2), &y); if (b) g_son(&G[i], (float *)b, c && y >= m ? (float *)c : (float *)b, m / 4); } return CB_TRUE; }
    if (ES("pide")) { const char *u = T(2); if (strncasecmp(u, "http", 4)) return CB_FALSE; b = cb_bytes(A(4), &m); return cb_bool(red_pide((int)num(A(0)), T(1), u, T(3), b, m)); }
    if (ES("corta")) { red_corta((int)num(A(0))); return CB_TRUE; } if (ES("wsAbre")) return cb_bool(red_ws((int)num(A(0)), T(1), T(2)));
    if (ES("wsManda")) { b = cb_bytes(A(1), &m); if (b) red_ws_manda((int)num(A(0)), b, m, cb_truthy(A(2))); return CB_TRUE; } if (ES("wsCierra")) { red_ws_cierra((int)num(A(0)), (int)num(A(1)), T(2)); return CB_TRUE; }
    if (ES("dato")) { if (ruta_dato(T(0), r, 420, 0)) return CB_NULL; return archivo(r); }
    if (ES("ponDato")) { if (ruta_dato(T(0), r, 420, 1)) return CB_FALSE; b = cb_bytes(A(1), &m); if (!b) { z_unlink(r); sucio = z_ms() + 1500; return CB_TRUE; } int e = escribe_dato(r, b, m); if (e) { static u64 t; if (z_ms() - t > 20000) { t = z_ms(); anuncio(_("No se han podido guardar los datos de la app."), 0); } } return cb_bool(!e); }
    if (ES("datoMalo")) { if (ruta_dato(T(0), r, 420, 0)) return CB_FALSE; char s[440]; snprintf(s, 440, "%s.MAL", r); z_unlink(s); z_rename(r, s); return CB_TRUE; }
    if (ES("incluido")) { if (!g_dir[0]) return CB_NULL; const char *s = T(0); if (strstr(s, "..")) return CB_NULL; snprintf(r, 420, "%s/LIB/%s", g_dir, s[0] ? s : "INDICE.JSON"); return archivo(r); }
    if (ES("vecino")) { const char *s = T(0); if (!g_junto[0] || strstr(s, "..")) return CB_NULL; snprintf(r, 420, "%s/%s", g_junto, s); return privado(r) ? CB_NULL : archivo(r); }
    if (ES("pantalla")) { zsys s; z_sysinfo(&s); cbv v[2] = { cb_num(s.scr_w), cb_num(s.scr_h) }; return lista(2, v); }
    if (ES("titulo") && g_madre) { marco_cargado(); return CB_TRUE; }
    if (ES("titulo")) { const char *s = T(0); char t[64]; int k = 0; for (s = s[0] ? s : g_nom; *s && k < 62; s++) { if ((u8)s[0] == 0xE2 && (u8)s[1] == 0x80 && (u8)s[2] >= 0x90 && (u8)s[2] <= 0x95) { t[k++] = '-'; s += 2; } else t[k++] = *s; } t[k] = 0;   /* las letras de los titulos no tienen rayas largas */ for (int l = strlen(t); l > 0 && (t[l - 1] & 0xC0) == 0x80 && l > 60; l--) t[l - 1] = 0; SC2(28, W->id, t); return CB_TRUE; }
    if (ES("avisa")) { cuadro(T(0), "Aceptar", 0, 0, 0); return CB_TRUE; } if (ES("confirma")) return cb_bool(cuadro(T(0), "Aceptar", "Cancelar", 0, 0));
    if (ES("pregunta")) { char *t = calloc(1, 4096); strncpy0(t, T(1), 4000); int e = cuadro(T(0), "Aceptar", "Cancelar", t, 4000); cbv v = e ? cad(t) : CB_NULL; free(t); return v; }
    if (ES("imprime")) { imprime(D); return CB_TRUE; } if (ES("imprimeHtml")) { T(0); imprime_html(tx[0], tn[0]); return CB_TRUE; }
    if (ES("cierra")) { if (!g_madre) g_fin = 1; return CB_TRUE; } if (ES("recarga")) { free(g_busca); g_busca = strdup(T(0)); g_recarga = 1; return CB_TRUE; } if (ES("reemplaza")) { free(g_nuevo); g_nuevo = strdup(T(0)); g_recarga = 1; return CB_TRUE; }
    if (ES("abre")) { const char *u = T(0); if (!strncasecmp(u, "http", 4)) z_spawn(z_ff() ? "/rd/bin/polen" : "/rd/bin/browser", u); else if (!strncasecmp(u, "mailto:", 7)) { char *c = strchr(tx[0], '?'); if (c) *c = 0; snprintf(r, 420, "--para %s", u + 7); z_spawn("/rd/bin/correo", r); } else { snprintf(r, 420, "%s", u); anuncio(r, 0); } return CB_TRUE; }
    if (ES("muestra")) { b = cb_bytes(A(0), &m); if (!b) return CB_FALSE; const char *t = T(1), *x = strstr(t, "html") ? "html" : strstr(t, "pdf") ? "pdf" : strstr(t, "svg") ? "svg" : strstr(t, "jpeg") ? "jpg" : strstr(t, "gif") ? "gif" : "png"; snprintf(r, 420, "/rd/tmp/VER%d.%s", (int)(z_ms() % 1000000), x); if (z_writefile(r, b, m)) return CB_FALSE; if (x[0] == 'h' || x[0] == 's') z_spawn("/rd/bin/corola", r); else z_open_path(r); return CB_TRUE; }
    if (ES("baja")) { b = cb_bytes(A(1), &m); if (!b) return CB_FALSE; int e = baja(T(0), b, m, r, 420); char s[300]; const char *f = strrchr(r, '/'); if (e) snprintf(s, 300, "%s: %s", _("No se ha podido guardar"), z_errstr(e)); else snprintf(s, 300, _("Guardado en Descargas: %s"), f ? f + 1 : r); anuncio(s, e ? 0 : r); return cb_bool(!e); }
    if (ES("copia")) { T(0); z_clip_set(tx[0] ? tx[0] : "", tx[0] ? (int)tn[0] : 0); return CB_TRUE; }
    if (ES("pega")) { n = z_clip_get(0, 0); if (n <= 0) return cad(""); char *t = malloc(n + 1); n = MAX(0, z_clip_get(t, n)); t[n] = 0; cbv v = (u8)t[0] >= 32 || t[0] == '\n' || t[0] == '\t' || t[0] == '\r' ? cb_mkstrn(JS, t, n) : cad(""); free(t); return v; }
    if (ES("copiaImagen")) { b = cb_bytes(A(0), &m); u32 *p = 0; int w, h; if (!b || pl_imagen(b, m, &p, &w, &h)) return CB_FALSE; z_clip_set_img(p, w, h); free(p); return CB_TRUE; }
    if (ES("pegaImagen")) { int w, h; u32 *p = z_clip_get_img(&w, &h); if (!p) return CB_NULL; for (long i = 0; i < (long)w * h; i++) p[i] |= 0xFF000000; u8 *o; long k; cbv v = pl_codifica(p, w, h, 0, &o, &k) ? CB_NULL : bytes(o, k); free(o); free(p); return v; }
    if (ES("mira")) { zdirent d; if (z_stat(T(0), &d) || d.is_dir) return CB_NULL; cbv v[2] = { cb_num((double)d.size), cb_num(d.mtime * 1000.0) }; return lista(2, v); }
    if (ES("lee")) return archivo(T(0)); if (ES("escribe")) { b = cb_bytes(A(1), &m); return cb_bool(!escribe_dato(T(0), b ? b : (u8 *)"", m)); } if (ES("borra")) return cb_bool(!quita(T(0))); if (ES("creaCarpeta")) { z_mkdir(T(0)); return CB_TRUE; }
    if (ES("lista")) { zdirent d; cb_obj *o = cb_new_array(JS, 0); for (int i = 0; i < 20000 && !z_readdir(T(0), i, &d); i++) { cbv v[2] = { cad(d.name), cb_bool(d.is_dir) }; cbv f = lista(2, v); cb_arr_push(JS, o, f); } return cb_objv(o); }
    if (ES("elige")) { char x[260]; extensiones(T(0), x, 260); int va = cb_truthy(A(1)); char *o = calloc(1, 32768); int e = va ? z_pick_files(_("Elegir archivos"), x[0] ? x : 0, o, 32768) : z_pick_file(_("Elegir un archivo"), x[0] ? x : 0, o, 400); revisa(); cbv v = CB_NULL; if (e) { recuerda(o); v = rutas(o); } free(o); return v; }
    if (ES("eligeGuardar")) { char x[260]; extensiones(T(1), x, 260); if (ult[0]) snprintf(r, 420, "%s/%s", ult, T(0)); else snprintf(r, 420, "%s", T(0)); int e = z_pick_save(_("Guardar"), x[0] ? x : 0, r, 400); revisa(); if (!e) return CB_NULL; recuerda(r); return cad(r); }
    if (ES("eligeCarpeta")) { int e = z_pick_dir(_("Elegir una carpeta"), r, 400); revisa(); return e ? cad(r) : CB_NULL; }
    if (ES("eligeUno")) { const char *it[24]; int k = 0; char *s[24]; cb_obj *l = cb_isobj(A(1)) ? cb_o(a[1]) : 0; u32 nn = l ? (u32)num(cb_getp(JS, a[1], "length")) : 0; for (u32 i = 0; i < nn && k < 24; i++) { char ix[12]; snprintf(ix, 12, "%u", i); long z; const char *t = ap_txt(cb_getp(JS, a[1], ix), &z); it[k] = s[k] = strdup(t ? t : ""); k++; } int sx, sy; zw_screen(W, g_x, g_y, &sx, &sy); int e = ui_menu(sx, sy, it, k); for (int i = 0; i < k; i++) free(s[i]); revisa(); return cb_num(e); }
    if (ES("carpetaApp")) { crea_datos(); snprintf(r, 420, "%s/%s", g_dat, T(0)); z_mkdir(r); return cad(r); }
    if (ES("comprime") || ES("descomprime")) { const char *t = T(0); int k = !strcmp(t, "gzip") ? 2 : !strcmp(t, "deflate") ? 1 : 0; b = cb_bytes(A(1), &m); size_t z = 0; u8 *o = b ? co_encoge(b, m, q[0] == 'c', k, &z, malloc) : 0; if (!o) return CB_NULL; cbv v = bytes(o, z); free(o); return v; }
    if (ES("cripto")) return cripto(argc, a); if (ES("permiso")) return cb_bool(permiso(T(0))); if (ES("permisoYa")) { char k[40], v[8]; snprintf(k, 40, "permiso.%s", T(0)); return cb_bool(dato_lee(k, v, 8) && v[0] == '1'); }
    if (ES("gps")) { if (num(A(0))) { gps_on = 1; gps_t = 0; gps_mira(); for (int i = 0; i < 15 && gps_hay < 0; i++) { z_sleep(20); gps_t = 0; gps_mira(); } if (gps_hay < 0) { gps_hay = 0; return CB_FALSE; } return CB_TRUE; } double o[6]; if (gps_on) co_lugar(0, o); gps_on = gps_hay = 0; return CB_TRUE; }
    if (ES("serieLista")) { zserie s[8]; n = z_serie(0, 0, s, 8); cb_obj *o = cb_new_array(JS, 0); for (int i = 0; i < n && i < 8; i++) { char t[120]; snprintf(t, 120, "%s (%s)", s[i].producto[0] ? s[i].producto : s[i].chip, s[i].nombre); cbv v[4] = { cad(s[i].nombre), cb_num(s[i].fabricante), cb_num(s[i].modelo), cad(t) }; cb_arr_push(JS, o, lista(4, v)); } return cb_objv(o); }
    if (ES("serieAbre")) { const char *s = T(0); if (gps_on) { double o[6]; co_lugar(0, o); gps_on = 0; } int i = 0; while (i < 4 && sp[i].h > 0) i++; if (i == 4 || sp_de(s) >= 0) return CB_FALSE; char t[16]; strncpy0(t, s, 16); long h = z_serie(1, 0, t, (long)num(A(1))); if (h <= 0) return CB_FALSE; strcpy(sp[i].n, t); sp[i].h = h; return CB_TRUE; }
    if (ES("serieCierra")) { int i = sp_de(T(0)); if (i >= 0) { z_serie(4, sp[i].h, 0, 0); sp[i].h = 0; } return CB_TRUE; } if (ES("serieSenal")) return CB_TRUE;
    if (ES("camaraAbre")) { if (!cam_abre((int)num(A(0)), (int)num(A(1)))) return CB_NULL; cbv v[2] = { cb_num(cam_m.ancho), cb_num(cam_m.alto) }; return lista(2, v); } if (ES("camaraCierra")) { cam_cierra(); return CB_TRUE; }
    if (ES("microAbre")) { if (!mic) { int e = z_rec_start(); if (e < 0) { anuncio(_(e == -13 ? "Esta app no tiene permiso para usar el micrófono (se cambia en Configuración)." : "No se puede usar el micrófono."), 0); return CB_FALSE; } mic = 1; } return CB_TRUE; } if (ES("microCierra")) { if (mic) z_rec_stop(); mic = 0; return CB_TRUE; }
    if (ES("aparatos")) { static zcamara f[4]; n = z_camara(0, 0, f, 4); cb_obj *o = cb_new_array(JS, 0); for (int i = 0; i < n && i < 4; i++) { cbv v[3] = { cad("videoinput"), cad(f[i].nombre), cad(f[i].producto) }; cb_arr_push(JS, o, lista(3, v)); } cbv v[3] = { cad("audioinput"), cad("micro"), cad(_("Micrófono")) }, w[3] = { cad("audiooutput"), cad("default"), cad(_("Altavoces")) }; cb_arr_push(JS, o, lista(3, v)); w[0] = cad("audiooutput"); w[1] = cad("default"); w[2] = cad(_("Altavoces")); cb_arr_push(JS, o, lista(3, w)); return cb_objv(o); }
    if (ES("aviso")) { snprintf(r, 420, "%s%s%s", T(0), T(1)[0] ? ": " : "", T(1)); anuncio(r, 0); return CB_TRUE; } if (ES("despierto")) { g_despierto = num(A(0)) ? g_despierto | 1 : g_despierto & ~1; return CB_TRUE; }
    if (ES("bateria")) { int o[5]; if (z_battery(o) || !o[0]) return CB_NULL; cbv v[2] = { cb_num(o[1] / 100.0), cb_bool(o[2] || o[3]) }; return lista(2, v); }
    if (ES("completa") && g_madre) return CB_FALSE; if (ES("completa")) { zw_op(W->id, 9, num(A(0)) != 0, 0); return CB_TRUE; } if (ES("ratonFijo")) { g_fijo = num(A(0)) != 0; zw_op(W->id, 6, g_fijo, 0); return CB_TRUE; }
    if (ES("idioma")) return cad(Z3("es-ES", "en-US", "de-DE")); if (ES("zona")) { z_zona(r, 100); return cad(r); } if (ES("nucleos")) { n = z_cores(2, 0, 0); return cb_num(n > 0 ? n : 1); } if (ES("enLinea")) { znet i; return cb_bool(!z_netinfo(&i) && i.up && i.ip); } if (ES("hz")) return cb_num(48000);
    if (ES("mide")) return CB_TRUE; if (ES("arrastre")) return CB_TRUE;
    if (ES("descifraAudio")) { b = cb_bytes(A(0), &m); return b ? sonido(b, m) : CB_NULL; } if (ES("grabaAbre")) return cb_num(g_abre((int)num(A(0)), (int)num(A(1)), (int)num(A(2)), (int)num(A(3)))); if (ES("grabaSaca")) { int i = (int)num(A(0)) - 1; return i < 0 || i > 3 || !G[i].hay ? CB_NULL : g_saca(&G[i], num(A(1)) != 0); }
    return CB_UNDEF; }
cbv pl_sis(cb_rt *R, const char *que, int argc, cbv *a) { (void)R; char q[40]; strncpy0(q, que, 40); cbv v = hace(q, argc, a); for (int i = 0; i < 8; i++) { free(tx[i]); tx[i] = 0; } return v; }
