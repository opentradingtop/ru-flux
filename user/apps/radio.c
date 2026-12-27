/* Radio: emisoras de todo el mundo por Internet. El catalogo es Radio Browser (radio-browser.info), abierto y sin
   cuentas: decenas de miles de emisoras con su pais, generos, formato y popularidad. Se piden solo las emisoras en MP3,
   el formato que decodifica ZunzunOS (zmp3d.c, propio).
   La emision llega por HTTP o HTTPS (z_http_ex, a trozos). Si la emisora manda metadatos ICY (titulo de lo que suena
   cada icy-metaint bytes) se separan del audio. El MP3 se guarda en un deposito, se decodifica y se pasa a los 48 kHz
   de la tarjeta. Mientras suena, la ventana sigue viva desde el "pump" de z_http_ex.
   Grabar guarda la emision tal cual llega (los mismos cuadros MP3 que se oyen, sin volver a comprimir) en
   Documentos/GRABACIONES; si la emisora se corta, se vuelve a conectar y la grabacion sigue en el mismo archivo.
   Favoritas y pais propio en /sys/ZUNZUN/RADIO.TXT. Para las pruebas, "servidor=" fija el catalogo (tools/fake_radio.py). */
#include "z.h"
#define CFG "/sys/ZUNZUN/RADIO.TXT"
#define TB 40
#define NARR (W->w < 760)          /* ventana estrecha: los botones del reproductor van en una segunda fila */
#define SB (NARR ? 100 : 64)
#define BX (NARR ? 12 : W->w - 414)
#define BY (W->h - (NARR ? 42 : 47))
#define RH 24
#define MAXS 500
typedef struct { char uuid[48], name[120], url[480], cc[4], tags[120]; int kbps; long clicks; } st_t;
typedef struct { char name[80], code[4]; long n; } cat_t;
static zwin *W; static char msg[300], fixed_srv[128], mycc[4], query[120]; static int qcur, qfoc, cc_mio;   /* cc_mio: el pais lo ha elegido el usuario */
static st_t *S, *FV; static int ns, nfv, top, sel = -1; static cat_t *C; static int nc;
static int view;   /* 0 Populares, 1 Mi pais, 2 Paises, 3 Generos, 4 Favoritas, 5 Busqueda, 6 un pais o genero elegido */
static char vtitle[120];
static int isalnum(int c) { return isalpha(c) || isdigit(c); }
static void enc(sb_t *b, const char *s) { static const char hx[] = "0123456789ABCDEF"; for (const u8 *p = (const u8 *)s; *p; p++) { if (isalnum(*p) || *p == '-' || *p == '_' || *p == '.' || *p == '~') sb_add(b, (const char *)p, 1); else { char t[3] = {'%', hx[*p >> 4], hx[*p & 15]}; sb_add(b, t, 3); } } }
static long jnum(const char *v, const char *e) { if (!v) return 0; while (v < e && (*v == ' ' || *v == '"')) v++; long n = 0; while (v < e && *v >= '0' && *v <= '9') n = n * 10 + *v++ - '0'; return n; }
static void jstr(const char *obj, const char *e, const char *k, char *o, int cap) { o[0] = 0; const char *v = zj_get(obj, e, k); if (v) zj_str(v, e, o, cap); for (char *p = o; *p; p++) if (*p == '\t' || *p == '\n' || *p == '\r') *p = ' '; }
void draw(void);
static u64 fl_until; static char fl_uuid[48];   /* aviso verde: lo acaba de hacer el usuario (favorita guardada, grabacion terminada) */
static void aviso(const char *uuid) { fl_until = z_ms() + 4500; strncpy0(fl_uuid, uuid ? uuid : "", 48); }
static int avisando(void) { return z_ms() < fl_until; }

/* ---------- favoritas y ajustes ---------- */
static void cfg_load(void) { nfv = 0; char *t = z_readfile(CFG, 0);
    for (char *p = t; p && *p; ) { char *e = strchr(p, '\n'); if (e) *e = 0;
        if (!strncmp(p, "servidor=", 9)) strncpy0(fixed_srv, p + 9, 128); else if (!strncmp(p, "pais=", 5)) strncpy0(mycc, p + 5, 4); else if (!strncmp(p, "pais_elegido=1", 14)) cc_mio = 1;
        else if (!strncmp(p, "fav=", 4) && nfv < MAXS) { char *f[6]; int k = 0; f[k++] = p + 4; for (char *q = p + 4; *q && k < 6; q++) if (*q == '\t') { *q = 0; f[k++] = q + 1; }
            if (k == 6) { st_t *s = &FV[nfv++]; memset(s, 0, sizeof *s); strncpy0(s->uuid, f[0], 48); strncpy0(s->name, f[1], 120); strncpy0(s->url, f[2], 480); strncpy0(s->cc, f[3], 4); s->kbps = atoi(f[4]); strncpy0(s->tags, f[5], 120); } }
        p = e ? e + 1 : 0; } free(t); }
static int cfg_save(void) { sb_t b = {0}; if (fixed_srv[0]) sb_f(&b, "servidor=%s\n", fixed_srv); if (cc_mio) sb_f(&b, "pais=%s\npais_elegido=1\n", mycc);
    for (int i = 0; i < nfv; i++) { st_t *s = &FV[i]; sb_f(&b, "fav=%s\t%s\t%s\t%s\t%d\t%s\n", s->uuid, s->name, s->url, s->cc, s->kbps, s->tags); }
    z_mkdir("/sys/ZUNZUN"); int e = z_writefile(CFG, b.p, b.n); free(b.p); z_sync(); return e < 0 ? e : 0; }
static int fav_idx(const char *uuid) { for (int i = 0; i < nfv; i++) if (!strcmp(FV[i].uuid, uuid)) return i; return -1; }

/* el nombre de un pais por su codigo, en el idioma del sistema */
#include "radio/paises.h"
static const char *pais(const char *cc, const char *si_no) { for (unsigned i = 0; i < sizeof PAIS / sizeof *PAIS; i++) if (!strcasecmp(PAIS[i].c, cc)) return PAIS[i].n[TH.lang == L_DE ? 2 : TH.lang == L_EN ? 1 : 0]; return si_no; }
/* sin pais elegido: el del idioma, afinado con la zona horaria */
static void pais_mio(void) {
    if (mycc[0] && (cc_mio || strcmp(mycc, "ES"))) { cc_mio = 1; return; } static const char *const Z[][3] = {{"de", "Europe/Vienna", "AT"}, {"de", "Europe/Zurich", "CH"}, {"en", "Europe/London", "GB"}}; char z[64]; z_zona(z, 64);
    strcpy(mycc, Z3("ES", "US", "DE")); for (int i = 0; i < 3; i++) if (!strcmp(Z[i][0], Z3("es", "en", "de")) && !strcmp(Z[i][1], z)) strcpy(mycc, Z[i][2]); }

/* ---------- catalogo (Radio Browser): varios servidores; si uno falla se prueba el siguiente ---------- */
static const char *SV[] = {"de1", "fi1", "de2", "nl1", "at1"}; static int sv0;
static int cat_get(const char *pq, char **out, long *n) {
    zhttp_opt o = {0, 0, 0, 0, 20000}; zhttp_info inf; int e = -1;
    for (int k = 0; k < (fixed_srv[0] ? 1 : 5); k++) { char u[600]; if (fixed_srv[0]) snprintf(u, 600, "%s%s", fixed_srv, pq); else snprintf(u, 600, "https://%s.api.radio-browser.info%s", SV[(sv0 + k) % 5], pq);
        e = z_http_ex("GET", u, 0, 0, 0, &o, out, n, &inf); if (!e && inf.status == 200) { sv0 = (sv0 + k) % 5; return 0; } free(*out); *out = 0; if (!e) e = -5; }
    snprintf(msg, 300, "%s: %s", tr("No se pudo leer el catálogo de emisoras"), z_http_err(e)); return e; }
static void load_stations(const char *filter, const char *title) {
    strncpy0(vtitle, title, 120); snprintf(msg, 300, "%s", tr("Buscando emisoras...")); draw();
    char pq[600]; snprintf(pq, 600, "/json/stations/search?codec=MP3&hidebroken=true&order=clickcount&reverse=true&limit=%d%s", MAXS, filter);
    char *b = 0; long n = 0; ns = 0; top = 0; sel = -1; if (cat_get(pq, &b, &n)) return; const char *e = b + n;
    for (int i = 0; ns < MAXS; i++) { const char *it = zj_item(b, e, i); if (!it) break; st_t *s = &S[ns]; memset(s, 0, sizeof *s);
        jstr(it, e, "stationuuid", s->uuid, 48); jstr(it, e, "name", s->name, 120); jstr(it, e, "url_resolved", s->url, 480); if (!s->url[0]) jstr(it, e, "url", s->url, 480);
        jstr(it, e, "countrycode", s->cc, 4); jstr(it, e, "tags", s->tags, 120); s->kbps = (int)jnum(zj_get(it, e, "bitrate"), e); s->clicks = jnum(zj_get(it, e, "clickcount"), e);
        char codec[16]; jstr(it, e, "codec", codec, 16); if (s->name[0] && s->url[0] && !strcasecmp(codec, "MP3")) ns++; }
    free(b); snprintf(msg, 300, tr("%d emisoras"), ns); char lg[200]; snprintf(lg, 200, "[prueba] radio emisoras %s: %d", title, ns); z_log(lg); }
static void load_cats(int countries) {
    snprintf(msg, 300, "%s", tr("Cargando...")); draw(); char *b = 0; long n = 0; nc = 0; top = 0; sel = -1;
    if (cat_get(countries ? "/json/countries?order=stationcount&reverse=true&hidebroken=true" : "/json/tags?order=stationcount&reverse=true&hidebroken=true&limit=200", &b, &n)) return;
    const char *e = b + n; for (int i = 0; nc < 300; i++) { const char *it = zj_item(b, e, i); if (!it) break; cat_t *c = &C[nc]; memset(c, 0, sizeof *c);
        jstr(it, e, "name", c->name, 80); jstr(it, e, "iso_3166_1", c->code, 4); if (countries && c->code[0]) { char nm[80]; strncpy0(nm, pais(c->code, c->name), 80); strcpy(c->name, nm); } c->n = jnum(zj_get(it, e, "stationcount"), e); if (c->name[0] && c->n > 0) nc++; }
    free(b); snprintf(msg, 300, countries ? tr("%d países") : tr("%d géneros"), nc); char lg[120]; snprintf(lg, 120, "[prueba] radio %s: %d", countries ? "paises" : "generos", nc); z_log(lg); }

/* ---------- reproduccion ---------- */
#define BCAP (3 << 20)
static u8 *B; static long bs, be;              /* deposito de MP3: datos validos en [bs, be) */
static zmp3d *dec; static short fb[2304]; static int fbn, fbi, rate, ch, fok, fcl, fcr; static long ffr, frames_dec;
static int playing, prebuf, has_card, vol = 80, stop_req, ended; static st_t cur, next_st; static int want_next, recon;
static char title[200];                         /* lo que suena, segun los metadatos ICY */
static long icy, icy_left, meta_left; static char meta[4100]; static int meta_n, meta_ready; static long bytes_in; static u64 t_start;
static void meta_parse(void) { meta[meta_n] = 0; char *p = strstr(meta, "StreamTitle='"); if (!p) return; p += 13; char *q = strstr(p, "';"); if (!q) q = strrchr(p, '\''); if (!q) return; *q = 0;
    if (strcmp(title, p)) { strncpy0(title, p, 200); char lg[300]; snprintf(lg, 300, "[prueba] radio titulo: %s", title); z_log(lg); } }
/* ---------- grabar ---------- */
static int rfd = -1, rec_want; static u8 *RB; static long rn, rtot, rsmp; static u64 rsync_t; static char rpath[260], rname[160];
#define RBC 49152
static int rec_flush(void) { if (rfd < 0 || !rn) return 0; long w = z_write(rfd, RB, rn); int ok = w == rn; rn = 0; if (z_ms() - rsync_t > 20000) { z_sync(); rsync_t = z_ms(); } return ok ? 0 : -1; }
static void rec_time(char *o, int cap) { long t = rate ? rsmp / rate : 0; if (t >= 3600) snprintf(o, cap, "%ld:%02ld:%02ld", t / 3600, t / 60 % 60, t % 60); else snprintf(o, cap, "%02ld:%02ld", t / 60, t % 60); }
static void rec_size(char *o, int cap) { long k = (rtot + rn) / 1024; if (k < 1024) snprintf(o, cap, "%ld KB", k); else snprintf(o, cap, "%ld%c%ld MB", k / 1024, COMA, k % 1024 * 10 / 1024); }
static void rec_stop(const char *why) { rec_want = 0; if (rfd < 0) return; int bad = rec_flush(); z_close(rfd); rfd = -1; z_sync(); char t[24], z[24]; rec_time(t, 24); rec_size(z, 24);
    if (!rsmp) { z_unlink(rpath); snprintf(msg, 300, "%s", tr("No se grabó nada.")); return; }
    if (why || bad) snprintf(msg, 300, "%s %s (%s)", why ? why : tr("No se pudo seguir grabando (¿disco lleno?)."), rname, t); else { snprintf(msg, 300, "%s (%s, %s): %s", tr("Grabación guardada"), t, z, rname); aviso(0); }
    char lg[400]; snprintf(lg, 400, "[prueba] radio grabacion guardada %s: %ld bytes, %ld muestras", rpath, rtot, rsmp); z_log(lg); }
static void rec_dir(char *d) { char b[120]; z_docdir(b); snprintf(d, 160, "%s/GRABACIONES", b); z_mkdir(d); }
/* una cadena en una etiqueta ID3v2.4, en UTF-8 */
static int id3(u8 *o, const char *id, const char *t) { int l = strlen(t) + 1; memcpy(o, id, 4); o[4] = 0; o[5] = l >> 14 & 127; o[6] = l >> 7 & 127; o[7] = l & 127; o[8] = o[9] = 0; o[10] = 3; memcpy(o + 11, t, l - 1); return 10 + l; }
static void rec_start(void) { rec_want = 0; if (rfd >= 0) return; if (!RB) RB = malloc(RBC + 4096); char d[160], nm[80]; rec_dir(d); u32 t[6]; z_time(t); int k = 0;
    for (const char *q = cur.name; *q && k < 56;) { u32 c = utf8_next(&q); if (c < 32 || c > 0xFFFF || strchr("/\\:*?\"<>|", (int)c) || (c == '.' && !k) || (c == ' ' && (!k || nm[k - 1] == ' '))) continue; k += utf8_put(c, nm + k); } while (k && (nm[k - 1] == ' ' || nm[k - 1] == '.')) k--; nm[k] = 0;
    for (int i = 0; i < 20; i++) { char x[8] = ""; if (i) snprintf(x, 8, " (%d)", i + 1); snprintf(rname, 160, "%s %04u-%02u-%02u %02u.%02u%s.mp3", k ? nm : "Radio", t[5], t[4], t[3], t[2], t[1], x); snprintf(rpath, 260, "%s/%s", d, rname); zdirent st; if (z_stat(rpath, &st)) break; }
    rfd = z_open(rpath, O_WRITE | O_CREATE | O_TRUNC); if (rfd < 0) { snprintf(msg, 300, "%s: %s", tr("No se pudo grabar"), z_errstr(rfd)); rfd = -1; return; }
    rn = 10; rtot = rsmp = 0; rsync_t = z_ms(); char a[200]; snprintf(a, 200, "%s - %04u-%02u-%02u %02u:%02u", cur.name, t[5], t[4], t[3], t[2], t[1]); rn += id3(RB + rn, "TIT2", a); rn += id3(RB + rn, "TPE1", cur.name); rn += id3(RB + rn, "TALB", "Radio"); snprintf(a, 200, "%04u-%02u-%02u", t[5], t[4], t[3]); rn += id3(RB + rn, "TDRC", a);
    long l = rn - 10; memcpy(RB, "ID3\4\0\0", 6); RB[6] = 0; RB[7] = l >> 14 & 127; RB[8] = l >> 7 & 127; RB[9] = l & 127; fl_until = 0; char lg[300]; snprintf(lg, 300, "[prueba] radio grabando %s", rpath); z_log(lg); }
static void rec_put(const u8 *d, long n, int smp) { if (rfd < 0 || n > 4096) return; memcpy(RB + rn, d, n); rn += n; rtot += n; rsmp += smp; if (rn >= RBC && rec_flush()) rec_stop(tr("No se pudo seguir grabando (¿disco lleno?).")); }
static void rec_toggle(void);
/* siguiente muestra a la frecuencia de la emisora; 0 si falta MP3 en el deposito */
static int next_smp(int *l, int *r) {
    while (fbi >= fbn) { long av = be - bs; if (av < 4096 && !ended) return 0; if (av <= 0) return 0;
        int used = 0, hz = 0, c = 0; fbn = mp3d_frame(dec, B + bs, av, fb, &used, &hz, &c); if (!used) { if (ended) bs = be; return 0; } if (fbn > 0) { if (rec_want) rec_start(); rec_put(B + bs, used, fbn); } bs += used; fbi = 0;
        if (fbn > 0) { if (!rate || hz != rate || c != ch) { if (!rate) { char lg[200]; snprintf(lg, 200, "[prueba] radio sonando %s: %d Hz, %d canales", cur.name, hz, c); z_log(lg); } rate = hz; ch = c; } frames_dec++; } }
    *l = fb[fbi * ch]; *r = ch == 2 ? fb[fbi * ch + 1] : *l; fbi++; return 1; }
/* pasa a la tarjeta lo que quepa (48 kHz, estereo, 16 bits). Sin tarjeta se decodifica igual, al ritmo del reloj */
static void feed(void) {
    if (!playing) return; if (prebuf) { if (be - bs < 48 * 1024 && !ended) return; prebuf = 0; }
    static short o[4096];
    for (int round = 0; round < 64; round++) { if (has_card && z_audio_space() < 8192) break;
        if (!has_card) { static u64 t; u64 now = z_ms(); if (!t) t = now; if ((long)(now - t) < 40) break; t = now; }
        int n = 0; long step = rate ? ((long)rate << 16) / 48000 : 65536; if (!fok) fok = next_smp(&fcl, &fcr); if (!fok) { if (!ended) prebuf = 1; break; }
        while (n < 2048 && fok) { o[n * 2] = fcl; o[n * 2 + 1] = fcr; n++; ffr += step; while (ffr >= 65536 && fok) { ffr -= 65536; fok = next_smp(&fcl, &fcr); } }
        if (n && has_card) z_audio(o, n * 4); if (!fok && !ended) { prebuf = 1; break; } } }
static int st_cb(const char *d, long n, void *c) {
    if (!bytes_in) { zhttp_info *inf = c; icy = inf->icy > 0 && inf->icy < 1000000 ? inf->icy : 0; icy_left = icy; if (icy) { char lg[80]; snprintf(lg, 80, "[prueba] radio metadatos cada %ld bytes", icy); z_log(lg); } }
    bytes_in += n;
    for (long i = 0; i < n; ) {
        if (meta_left > 0 || (icy && icy_left == 0)) {   /* metadatos ICY: un byte de longitud (x16) y el texto */
            if (meta_left == 0 && !meta_ready) { meta_left = (u8)d[i++] * 16; meta_n = 0; meta_ready = 1; if (!meta_left) { meta_ready = 0; icy_left = icy; } continue; }
            long k = MIN(meta_left, n - i); if (meta_n + k < (long)sizeof meta) { memcpy(meta + meta_n, d + i, k); meta_n += k; } i += k; meta_left -= k;
            if (!meta_left) { meta_parse(); meta_ready = 0; icy_left = icy; } continue; }
        long k = icy ? MIN(icy_left, n - i) : n - i;
        if (bs > BCAP / 2) { memmove(B, B + bs, be - bs); be -= bs; bs = 0; }
        if (be + k > BCAP) { bs = be = 0; prebuf = 1; }   /* desbordado (no deberia pasar): se empieza de nuevo */
        memcpy(B + be, d + i, k); be += k; i += k; if (icy) icy_left -= k; }
    feed(); return stop_req; }
static int handle(zevent *e);
static int pump(void *c) { zevent e; while (z_event(&e, 0)) handle(&e); feed(); static u64 t; if (z_ms() - t > (avisando() ? 180 : 500)) { t = z_ms(); draw(); } return stop_req; }
static void play(st_t *s) {
    long total = 0; rsmp = 0; cur = *s; playing = 1; stop_req = 0; ended = 0; title[0] = 0; bs = be = 0; prebuf = 1; rate = ch = 0; fbn = fbi = 0; ffr = 0; fok = 0; frames_dec = 0; bytes_in = 0; t_start = z_ms();
    free(dec); dec = mp3d_new(); snprintf(msg, 300, "%s %s...", tr("Conectando con"), cur.name); draw();
    { char pq[120], *b = 0; long n = 0; snprintf(pq, 120, "/json/url/%s", cur.uuid); if (cur.uuid[0] && !cat_get(pq, &b, &n)) free(b); msg[0] = 0; }   /* la cuenta de escuchas que pide Radio Browser */
    char url[1100]; int e = 0, fallos = 0; zhttp_info inf; long antes = 0;
    for (;;) {
        strncpy0(url, cur.url, 1100);
        for (int hop = 0; hop < 4; hop++) {
            icy = 0; icy_left = 0; meta_left = 0; meta_ready = 0; zhttp_opt o = {"Icy-MetaData: 1\r\n", st_cb, pump, &inf, 15000}; char *rest = 0; long rl = 0; bytes_in = 0;
            /* el cb lee icy de inf con el primer dato: z_http_ex rellena las cabeceras antes de llamar al cb */
            e = z_http_ex("GET", url, 0, 0, 0, &o, &rest, &rl, &inf); free(rest);
            if (!e && inf.status >= 300 && inf.status < 400 && inf.final[0] && strcmp(inf.final, url)) { strncpy0(url, inf.final, 1100); continue; }
            break; }
        total += bytes_in; if (stop_req || want_next || !frames_dec) break;
        /* ya sonaba: se ha cortado la red o la emisora. Se vuelve a conectar sin perder lo que queda en el deposito ni la grabacion */
        if (frames_dec - antes > 400) fallos = 0; antes = frames_dec; if (++fallos > 8) break; char lg[200]; snprintf(lg, 200, "[prueba] radio reconecta %d (%d)", fallos, e); z_log(lg);
        recon = 1; for (u64 t = z_ms(); z_ms() - t < (u64)(fallos - 1) * 1000 && !stop_req;) { zevent ev; if (z_event(&ev, 20)) handle(&ev); pump(0); } if (stop_req) break; }
    recon = 0; ended = 1; while (playing && !stop_req && be - bs > 0 && !e) { zevent ev; if (z_event(&ev, 20)) handle(&ev); feed(); if (fok == 0 && be - bs < 64) break; }
    char lg[300]; snprintf(lg, 300, "[prueba] radio parada %s: %ld bytes, %ld cuadros, %d", cur.name, total, frames_dec, e); z_log(lg); int grab = rfd >= 0; rec_stop(stop_req || want_next ? 0 : tr("La emisora se cortó. Grabado:"));
    if (!stop_req && !want_next && !grab) snprintf(msg, 300, "%s: %s", tr("La emisora dejó de emitir"), e ? z_http_err(e) : inf.status != 200 ? tr("no está disponible") : tr("fin de la emisión"));
    playing = 0; stop_req = 0; }

/* ---------- ventana ---------- */
static const char *TABS[] = {"Populares", "Mi país", "Países", "Géneros", "Favoritas"};
static int tw(int i) { return g_textw(tr(TABS[i])) + 16; }
static int tx(int i) { int x = 8; for (int k = 0; k < i; k++) x += tw(k) + 6; return x; }
static int qx(void) { return tx(5) + 10; }
static int list_y(void) { return TB + 30; }
static int gw(void) { return g_textw(tr("Ver grabaciones")) + 16; }
/* estrella de cinco puntas: llena (favorita) o solo el borde */
static void star(int x0, int y0, int s, u32 c, int fill, u32 bg) { static const short P[20] = {0,-100, 29,-35, 98,-28, 46,18, 62,88, 0,50, -62,88, -46,18, -98,-28, -29,-35};
    for (int j = 0; j < s; j++) for (int i = 0; i < s; i++) { int n = 0, m = 0; for (int q = 0; q < 16; q++) { int x = ((i * 4 + (q & 3)) * 200 + 100) / (4 * s) - 100, y = ((j * 4 + (q >> 2)) * 200 + 100) / (4 * s) - 94, a = 0, b = 0;
                for (int k = 0, l = 9; k < 10; l = k++) { int ax = P[k * 2], ay = P[k * 2 + 1], bx = P[l * 2], by = P[l * 2 + 1]; if ((ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax) a = !a; ax = ax * 6 / 10; ay = ay * 6 / 10; bx = bx * 6 / 10; by = by * 6 / 10; if ((ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax) b = !b; }
                n += a; m += a && (fill || !b); }
            (void)n; if (m) { u32 r = 0; for (int b = 0; b < 24; b += 8) r |= (((c >> b & 255) * m + (bg >> b & 255) * (16 - m)) / 16) << b; g_rect(W, x0 + i, y0 + j, 1, 1, r); } } }
/* color de la estrella de una emisora: dorada si es favorita; recien guardada parpadea en verde unos segundos */
static int fstar(const char *uuid, u32 *c) { int f = fav_idx(uuid) >= 0; *c = f ? 0xF59E0B : 0x9CA3AF; if (f && avisando() && !strcmp(uuid, fl_uuid)) *c = z_ms() / 220 & 1 ? 0x16A34A : 0x86EFAC; return f; }
static int nrows(void) { return view == 2 || view == 3 ? nc : view == 4 ? nfv : ns; }
static st_t *row_st(int i) { return view == 4 ? &FV[i] : &S[i]; }
void draw(void) { g_clear(W, UI_WHITE); g_rect(W, 0, 0, W->w, TB, UI_PANEL);
    for (int i = 0; i < 5; i++) ui_button(W, tx(i), 7, tw(i), 26, TABS[i], (view == i || (i == 2 && view == 6 && vtitle[0] == '#') ) ? 2 : 0);
    int qw = MAX(120, W->w - qx() - 90); ui_input(W, qx(), 7, qw, 26, query, qcur, qfoc); ui_button(W, qx() + qw + 6, 7, 70, 26, "Buscar", 0);
    int y = TB + 6; char h[200]; if (view == 2) strcpy(h, tr("Elige un país")); else if (view == 3) strcpy(h, tr("Elige un género")); else if (view == 4) strcpy(h, tr("Tus emisoras favoritas")); else snprintf(h, 200, "%s", vtitle[0] == '#' ? vtitle + 1 : vtitle);
    g_textb(W, 12, y, h, UI_TEXT); ui_button(W, W->w - gw() - 8, y - 2, gw(), 22, "Ver grabaciones", 0); y = list_y(); g_rect(W, 0, y - 2, W->w, 1, UI_LINE);
    int rows = (W->h - SB - y) / RH, n = nrows(); top = MAX(0, MIN(top, n - rows));
    for (int i = top; i < n && i < top + rows; i++) { int Y = y + (i - top) * RH; if (i == sel) g_rect(W, 0, Y, W->w, RH, UI_ACC2);
        if (view == 2 || view == 3) { cat_t *c = &C[i]; char t[40]; zw_clip(W, 12, Y, W->w - 140, RH); g_text(W, 12, Y + 4, c->name, UI_TEXT); zw_noclip(W); snprintf(t, 40, "%ld", c->n); g_text(W, W->w - 100, Y + 4, t, UI_MUTED); continue; }
        st_t *s = row_st(i); int on = playing && !strcmp(s->uuid, cur.uuid); if (on) g_circle(W, 18, Y + 12, 5, 0x16A34A, 1);
        { u32 c; int f = fstar(s->uuid, &c); if (!on || f) star(f && on ? 28 : 10, Y + 4, 15, f ? c : UI_LINE, f, i == sel ? UI_ACC2 : UI_WHITE); }
        zw_clip(W, 44, Y, W->w - 380, RH); g_text(W, 44, Y + 4, s->name, on ? UI_ACC : UI_TEXT); zw_noclip(W);
        zw_clip(W, W->w - 330, Y, 200, RH); g_text(W, W->w - 330, Y + 4, s->tags, UI_MUTED); zw_noclip(W);
        char t[40]; snprintf(t, 40, "%s  %d kbps", s->cc, s->kbps); g_text(W, W->w - 120, Y + 4, t, UI_MUTED); }
    if (!n && view != 2 && view != 3) g_text(W, 44, y + 6, tr(view == 4 ? "Aún no tienes favoritas: pulsa la estrella de una emisora." : "No hay emisoras."), UI_MUTED);
    /* barra del reproductor */
    int by = W->h - SB, tw1 = NARR ? W->w - 24 : BX - 20; g_grad(W, 0, by, W->w, SB, 0x1F2937, 0x111827); int gr = rfd >= 0 || (rec_want && playing), av = avisando();
    if (playing) { zw_clip(W, 12, by, tw1, SB); g_textb(W, 12, by + 8, cur.name, 0xFFFFFF); char t[400]; int x = 12; u32 c = 0x5EEAD4;
        if (gr) { char a[24], z[24], r[80]; rec_time(a, 24); rec_size(z, 24); if (z_ms() / 600 & 1) g_circle(W, 18, by + 38, 5, 0xEF4444, 1); snprintf(r, 80, "%s %s  %s   ", tr("Grabando"), a, z); g_text(W, 30, by + 30, r, 0xFCA5A5); x = 30 + g_textw(r); }
        if (av) { strncpy0(t, msg, 400); c = 0x4ADE80; } else if (recon) strcpy(t, tr("La emisora se cortó: conectando de nuevo...")); else if (title[0]) strncpy0(t, title, 400); else if (prebuf) { char a[16]; snprintf(a, 16, "%ld KB", (be - bs) / 1024); snprintf(t, 400, "%s %s", tr("Cargando..."), a); } else snprintf(t, 400, "%s · %d kbps", cur.cc, cur.kbps);
        g_text(W, x, by + 30, t, c); zw_noclip(W); }
    else { zw_clip(W, 12, by, tw1, SB); g_text(W, 12, by + 22, msg[0] ? msg : tr("Elige una emisora de la lista."), av ? 0x4ADE80 : 0x9CA3AF); zw_noclip(W); }
    int bx = BX, yb = BY; g_round(W, bx, yb, 96, 30, 5, gr ? 0xDC2626 : 0x374151); if (gr) g_rect(W, bx + 10, yb + 10, 10, 10, 0xFFFFFF); else g_circle(W, bx + 15, yb + 15, 5, 0xEF4444, 1); { const char *t = tr(gr ? "Terminar" : "Grabar"); g_text(W, bx + 26, yb + 7, t, 0xFFFFFF); }
    bx += 102; ui_button(W, bx, yb, 70, 30, "Parar", playing ? 2 : 0); ui_button(W, bx + 76, yb, 34, 30, "", 0); { const st_t *s = playing ? &cur : view != 2 && view != 3 && sel >= 0 && sel < nrows() ? row_st(sel) : 0; u32 c = 0x9CA3AF; int f = s ? fstar(s->uuid, &c) : 0; star(bx + 84, yb + 6, 18, c, f, UI_WHITE); }
    ui_button(W, bx + 116, yb, 34, 30, "-", 0); ui_button(W, bx + 156, yb, 34, 30, "+", 0);
    char v[16]; snprintf(v, 16, "%d%%", vol); g_text(W, bx + 198, yb + 7, v, 0xFFFFFF); if (!has_card) g_text(W, bx + 240, yb + 7, tr("sin sonido"), 0xF87171);
    zw_present(W); }
static void fav_st(const st_t *s0) { st_t s = *s0; int k = fav_idx(s.uuid), err; fl_until = 0;
    if (k >= 0) { memmove(&FV[k], &FV[k + 1], (nfv - k - 1) * sizeof *FV); nfv--; } else if (nfv < MAXS) FV[nfv++] = s; else return; err = cfg_save();
    if (err) snprintf(msg, 300, "%s: %s", tr("No se pudo guardar la favorita"), z_errstr(err)); else snprintf(msg, 300, "%s: %s", tr(k >= 0 ? "Quitada de favoritas" : "Guardada en favoritas"), s.name); if (!err) aviso(k < 0 ? s.uuid : 0);
    char lg[200]; snprintf(lg, 200, "[prueba] radio favoritas %d (%d)", nfv, err); z_log(lg); }
static void toggle_fav(void) { if (playing) fav_st(&cur); else if (view != 2 && view != 3 && sel >= 0 && sel < nrows()) fav_st(row_st(sel)); }
static void rec_toggle(void) { if (rfd >= 0 || rec_want) { rec_stop(0); return; } if (playing) { if (frames_dec) rec_start(); else rec_want = 1; return; }
    if (view != 2 && view != 3 && sel >= 0 && sel < nrows()) { next_st = *row_st(sel); want_next = 1; rec_want = 1; } else snprintf(msg, 300, "%s", tr("Elige primero una emisora de la lista.")); }
static void go_view(int v) { view = v; top = 0; sel = -1;
    if (v == 0) load_stations("", tr("Las más escuchadas del mundo"));
    else if (v == 1) { char f[40], t[80]; snprintf(f, 40, "&countrycode=%s", mycc); snprintf(t, 80, "%s: %s", tr("Mi país"), pais(mycc, mycc)); load_stations(f, t); }
    else if (v == 2) load_cats(1); else if (v == 3) load_cats(0); else if (v == 4) { snprintf(msg, 300, tr("%d favoritas"), nfv); } }
static void search(void) { if (!query[0]) return; sb_t f = {0}; sb_s(&f, "&name="); enc(&f, query); char t[160]; snprintf(t, 160, "%s: %s", tr("Buscar"), query); view = 5; load_stations(f.p, t); free(f.p); qfoc = 0; }
static void pick_cat(int i) { cat_t *c = &C[i]; sb_t f = {0}; char t[120];
    if (view == 2) { if (c->code[0]) { sb_s(&f, "&countrycode="); enc(&f, c->code); strncpy0(mycc, c->code, 4); cc_mio = 1; cfg_save(); } else { sb_s(&f, "&countryExact=true&country="); enc(&f, c->name); } snprintf(t, 120, "%s", c->name); }
    else { sb_s(&f, "&tagExact=true&tag="); enc(&f, c->name); snprintf(t, 120, "%s: %s", tr("Género"), c->name); }
    view = 6; load_stations(f.p, t); free(f.p); }
/* devuelve 1 si hay que cortar la emision en curso (otra emisora, Parar o cerrar) */
static int handle(zevent *e) {
    if (e->type == EV_REDRAW) { draw(); return 0; } if (e->win != (u32)W->id) return 0;
    if (e->type == EV_CLOSE) { if (playing) { stop_req = 1; } rec_stop(0); z_exit(0); }
    if (e->type == EV_RESIZE) { zw_resized(W, e->x, e->y); draw(); return 0; }
    if (e->type == EV_WHEEL) { top -= (int)e->key * 3; draw(); return 0; }
    if (e->type == EV_KEY) { if (qfoc) { if (e->ch == '\n') search(); else ui_input_key(query, 110, &qcur, e); } else if (e->ch == ' ' && playing) stop_req = 1; draw(); return 0; }
    if (e->type != EV_DOWN) return 0; int by = W->h - SB, bx = BX + 102;
    if (e->y < TB) { int qw = MAX(120, W->w - qx() - 90); if (e->x >= qx() && e->x < qx() + qw) { qfoc = 1; ui_input_click(W, e, query, &qcur); } else if (e->x >= qx() + qw + 6 && e->x < qx() + qw + 76) search();
        else for (int i = 4; i >= 0; i--) if (e->x >= tx(i)) { if (e->x < tx(i) + tw(i)) { qfoc = 0; go_view(i); } break; } draw(); return 0; }
    qfoc = 0;
    if (e->y >= TB && e->y < list_y() - 2 && e->x >= W->w - gw() - 8) { char d[160]; rec_dir(d); z_spawn("/rd/bin/files", d); return 0; }
    if (e->y >= BY && e->y < BY + 30) { if (e->x >= bx - 102 && e->x < bx - 6) rec_toggle(); else if (e->x >= bx && e->x < bx + 70) { if (playing) stop_req = 1; } else if (e->x >= bx + 76 && e->x < bx + 110) toggle_fav();
        else if (e->x >= bx + 116 && e->x < bx + 150) z_audio_vol(vol = MAX(0, vol - 10)); else if (e->x >= bx + 156 && e->x < bx + 190) z_audio_vol(vol = MIN(100, vol + 10)); draw(); return 0; }
    if (e->y >= list_y() && e->y < by) { int i = top + (e->y - list_y()) / RH; if (i < nrows()) { if (view != 2 && view != 3 && e->x < 44) { fav_st(row_st(i)); if (sel >= nrows()) sel = -1; draw(); return 0; } sel = i;
            if (view == 2 || view == 3) pick_cat(i); else { next_st = *row_st(i); want_next = 1; if (playing) stop_req = 1; } } draw(); }
    return 0; }
int main(const char *a) {
    zsys s; z_sysinfo(&s); W = zw_new("Radio", -1, 0, MIN(960, (int)s.scr_w - 40), MIN(640, (int)s.scr_h - 80), WF_DECOR | WF_RESIZE); if (!W) return 1;
    S = malloc(MAXS * sizeof *S); FV = malloc(MAXS * sizeof *FV); C = malloc(300 * sizeof *C); B = malloc(BCAP);
    char card[64]; has_card = z_audio_info(card, 64); vol = z_audio_vol(-1); cfg_load(); pais_mio(); if (!fixed_srv[0]) sv0 = (int)(z_ms() % 5);
    z_log("[prueba] radio abierta"); go_view(nfv ? 4 : 0); draw();
    { int sx, sy; zw_screen(W, 200, list_y() + RH / 2, &sx, &sy); int px, py; zw_screen(W, BX + 102 + 35, BY + 15, &px, &py); int fx, fy; zw_screen(W, BX + 102 + 93, BY + 15, &fx, &fy); int gx, gy; zw_screen(W, BX + 48, BY + 15, &gx, &gy); int t2x, t2y; zw_screen(W, tx(2) + tw(2) / 2, 20, &t2x, &t2y);
        char lg[300]; snprintf(lg, 300, "[prueba] radio lista (fila0 en %d,%d) (parar en %d,%d) (favorita en %d,%d) (paises en %d,%d) (grabar en %d,%d) (fila2 en %d,%d) (populares en %d,%d)", sx, sy, px, py, fx, fy, t2x, t2y, gx, gy, sx, sy + 2 * RH, t2x - tx(2) - tw(2) / 2 + tx(0) + tw(0) / 2, t2y); z_log(lg); }
    zevent e; int av = 0; for (;;) { if (av != avisando()) { av = !av; draw(); } if (want_next) { want_next = 0; play(&next_st); draw(); continue; } if (!z_event(&e, avisando() ? 180 : -1)) { draw(); continue; } handle(&e); }
}
