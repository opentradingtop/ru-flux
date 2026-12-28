/* Guardia: registro de cada conexion, y permiso por programa de Internet, la camara y el microfono.
   Todas las salidas de red de los programas pasan por aqui (TCP connect, UDP sendto, ping y DNS):
   - destinos de la red local (10/8, 172.16/12, 192.168/16, 169.254/16, difusion): permitidos y anotados;
   - destinos de Internet: segun la regla del programa: 1 permitir, 2 bloquear, 0 preguntar.
     Para preguntar se deja la peticion pendiente; el escritorio la muestra y contesta. Mientras, el programa espera
     (60 s como mucho; sin respuesta se bloquea).
   El registro es un anillo de 256 entradas; las salidas repetidas al mismo sitio en menos de un minuto se suman a
   la misma entrada (asi la Red local, que se anuncia cada 15 s, no llena el registro).
   La camara y el microfono se piden al encenderlos, con las mismas reglas: "cam:programa" y "mic:programa". Los de fabrica que son para
   eso ya lo tienen permitido, y se les puede quitar. */
#include "kernel.h"

typedef struct { char name[24]; u8 pol; } rule_t;
#define NR 256   /* cada app web instalada puede tener tres */
static rule_t rules[NR]; static int nrules;
#define NL 256
static gl_t led[NL]; static u32 lseq; static int lpos;
typedef struct { u32 id; int pid, state; char name[24], host[48]; u32 ip; u16 port; } ask_t;   /* state 0 libre, 1 esperando, 2 permitido, 3 bloqueado */
static ask_t asks[8]; static u32 ask_id;
static struct { int pid, si; char name[24]; } grants[16];   /* "solo esta vez": 1 permitido, 2 no, para ese proceso mientras viva */
static mutex_t gm;

static int is_local(u32 ip) { u8 a = ip & 255, b = ip >> 8 & 255; return a == 10 || a == 127 || (a == 172 && b >= 16 && b < 32) || (a == 192 && b == 168) || (a == 169 && b == 254) || ip == 0xFFFFFFFF || (a >= 224 && a < 240) || !ip; }
static int rule_of(const char *n) { for (int i = 0; i < nrules; i++) if (!strcmp(rules[i].name, n)) return rules[i].pol; return 0; }
static int de_app(const char *n) { if (!strncmp(n, "cam:", 4) || !strncmp(n, "mic:", 4)) n += 4; return !strncmp(n, "app.", 4); }
/* sin regla se pregunta, igual que con un 0: las de las apps web se quitan del todo, para que al desinstalarlas no quede su nombre */
static void rule_set(const char *n, int pol) { for (int i = 0; i < 16; i++) if (!strcmp(grants[i].name, n)) grants[i].pid = 0; for (int i = 0; i < nrules; i++) if (!strcmp(rules[i].name, n)) { if (pol || !de_app(n)) { rules[i].pol = pol; return; } for (nrules--; i < nrules; i++) rules[i] = rules[i + 1]; return; } if (!pol && de_app(n)) return; if (nrules < NR) { strncpy0(rules[nrules].name, n, 24); rules[nrules].pol = pol; nrules++; } }
static int granted(int pid, const char *n) { for (int i = 0; i < 16; i++) if (grants[i].pid == pid && !strcmp(grants[i].name, n)) return grants[i].si; return 0; }
static void grant(int pid, const char *n, int si) { static int k; int i = 0; while (i < 16 && !(grants[i].pid == pid && !strcmp(grants[i].name, n))) i++; if (i == 16) { i = k; k = (k + 1) % 16; } grants[i].pid = pid; grants[i].si = si; strncpy0(grants[i].name, n, 24); }
static const char *D[] = {"cam:camara", "mic:camara", "mic:grabadora", "mic:pantalla"};
static void de_fabrica(void) { nrules = 0; for (int i = 0; i < 4; i++) rule_set(D[i], 1); }

/* anota (o suma a una entrada reciente igual) y devuelve su numero de serie para contar bytes */
static u32 note(const char *app, u32 ip, int port, int proto, int verdict, const char *host) {
    u64 now = ticks * 1000 / HZ;
    for (int k = 0; k < NL; k++) { gl_t *g = &led[k]; if (g->seq && g->ip == ip && g->port == port && g->proto == proto && g->verdict == verdict && !strcmp(g->app, app) && now - g->t < 60000 && (!host || !host[0] || !strcmp(g->host, host))) { g->t = now; g->count++; return g->seq; } }
    gl_t *g = &led[lpos]; lpos = (lpos + 1) % NL; memset(g, 0, sizeof *g); g->seq = ++lseq; g->t = now; g->t0 = now; strncpy0(g->app, app, 24); g->ip = ip; g->port = port; g->proto = proto; g->verdict = verdict; g->count = 1; if (host) strncpy0(g->host, host, 48); return g->seq; }
void guard_bytes(u32 seq, u64 tx, u64 rx) { if (!seq) return; gl_t *g = 0; for (int k = 0; k < NL; k++) if (led[k].seq == seq) { g = &led[k]; break; } if (g) { g->tx += tx; g->rx += rx; } }

/* los programas de Linux (Polen) pueden ponerse el nombre que quieran: para ellos la regla es la del paquete, no la del proceso. Y uno que
   no viene con el sistema, sino de una memoria, lleva "~" delante: asi no vale de nada llamarse como uno de fabrica */
#ifdef __x86_64__
extern const char *lx_guard_name(proc_t *p);
#else
static const char *lx_guard_name(proc_t *p) { return 0; }
#endif
/* las apps web instaladas las abre todas el mismo programa (corola app:ID): para los permisos, cada una es la suya, "app.ID" */
static int app_web(const char *nom, const char *ar, char *o, int n) { if (strcmp(nom, "corola") || strncmp(ar, "app:", 4)) return 0; char id[15]; strncpy0(id, ar + 4, 15); snprintf(o, n, "app.%s", id); return 1; }
#ifdef __x86_64__
/* un marco de una app web es otro proceso (corola marco ...), pero para los permisos es ella: quien manda es el programa de la ventana de fuera.
   Igual las paginas de Flamboyan (corola pagina ...): la guardia pregunta por el navegador, no por cada una */
static int de_dentro(const char *ar) { return !strncmp(ar, "marco\t", 6) || !strncmp(ar, "pagina\t", 7); }
static int raiz(proc_t *p, char *nom, char *ar) { int pid = p->pid; extern int wm_madre(int), proc_quien(int, char *, char *); for (int i = 0; i < 4 && pid > 0; i++) { pid = wm_madre(pid); if (pid <= 0 || proc_quien(pid, nom, ar) != 1) return 0; if (strcmp(nom, "corola") || !de_dentro(ar)) return pid; } return 0; }
static int es_marco(proc_t *p) { return p->fabrica && !strcmp(p->name, "corola") && de_dentro(p->args); }
#endif
static int quien(proc_t *p) {   /* el proceso al que se le apunta lo que se contesta: el de la app, no el de su marco */
#ifdef __x86_64__
    char nom[32], ar[32]; if (es_marco(p)) { int r = raiz(p, nom, ar); if (r) return r; }
#endif
    return p->pid; }
static void nombre(proc_t *p, char *o, int n) {
#ifdef __x86_64__
    char nom[32], ar[32]; if (es_marco(p)) { if (!raiz(p, nom, ar)) snprintf(o, n, "corola"); else if (!app_web(nom, ar, o, n)) snprintf(o, n, "%s", nom); return; }
#endif
    if (p->fabrica && app_web(p->name, p->args, o, n)) return; const char *lx = lx_guard_name(p); snprintf(o, n, "%s%s", lx || p->fabrica ? "" : "~", lx ? lx : p->name); }
/* pregunta al usuario por medio del escritorio y espera. Con gm cogido; da 1 si, 0 no, -1 si no se pudo ni preguntar */
static int pregunta(proc_t *p, const char *app, u32 ip, int port, const char *host) {
    ask_t *a = 0; for (int i = 0; i < 8; i++) if (!asks[i].state) { a = &asks[i]; break; } if (!a) return -1;
    memset(a, 0, sizeof *a); a->id = ++ask_id; a->pid = p->pid; a->state = 1; strncpy0(a->name, app, 24); if (host) strncpy0(a->host, host, 48); a->ip = ip; a->port = port; u32 id = a->id; mutex_unlock(&gm);
    u64 end = ticks + 60 * HZ; int st = 1;
    for (;;) { msleep(50); mutex_lock(&gm); st = a->id == id ? a->state : 3; if (st != 1 || ticks > end || p->killed) { if (a->id == id) a->state = 0; break; } mutex_unlock(&gm); }
    return st == 2;   /* sin soltar gm: quien espera esta misma respuesta (guard_check) la encuentra ya apuntada */
}
/* antes de encender la camara ('C') o el microfono ('M'): 0 si el programa puede, E_ACCES si no. Lo que se diga una vez vale mientras siga abierto */
int guard_aparato(int que) {
    if (!cur || !cur->proc || cur->proc->pid == 1) return 0;   /* el escritorio es quien pregunta: se mira la cara para entrar */
    proc_t *p = cur->proc; char n[24]; memcpy(n, que == 'C' ? "cam:" : "mic:", 4); nombre(p, n + 4, 20);
    if (sess_ninos()) { int si = 0; for (int i = 0; i < 4; i++) si |= !strcmp(D[i], n); if (!si) kprintf("guardia: %s no puede usar %s con los ninos\n", n + 4, que == 'C' ? "la camara" : "el microfono"); return si ? 0 : E_ACCES; }   /* sin preguntar: quien contestaria es el nino */
    mutex_lock(&gm); if (!nrules) de_fabrica(); int pol = rule_of(n), pid = quien(p), v = granted(pid, n);
    if (pol) v = pol; else if (!v) { kprintf("guardia: %s pide %s\n", n + 4, que == 'C' ? "la camara" : "el microfono"); v = pregunta(p, n, 0, 0, 0) == 1 ? 1 : 2; if (rule_of(n)) v = rule_of(n); else grant(pid, n, v); }
    mutex_unlock(&gm); if (v != 1) kprintf("guardia: %s no puede usar %s\n", n + 4, que == 'C' ? "la camara" : "el microfono"); return v == 1 ? 0 : E_ACCES;
}
/* 0 si puede salir (y *seq para el registro), E_ACCES si no */
int guard_check(u32 ip, int port, int proto, const char *host, u32 *seq) {
    if (seq) *seq = 0; if (!cur || !cur->proc) return 0; proc_t *p = cur->proc; char app[24]; nombre(p, app, 24);
#ifdef __x86_64__
    /* con los ninos no se pregunta: solo a las direcciones que han salido de buscar un sitio permitido (net_dns y sock_sendto ya han mirado los
       nombres), y en la red de casa solo a las impresoras: la pagina del router tambien es una web */
    if (sess_ninos()) { int ok = !ip ? !host || ninos_nombre(host) : (ip & 255) == 127 ? 1 : is_local(ip) ? proto == 'T' && (port == 9100 || port == 631 || port == 515) : ninos_ip(ip);
        mutex_lock(&gm); u32 s = note(app, ip, port, proto, ok ? 1 : 2, host); mutex_unlock(&gm); if (ok && seq) *seq = s; if (!ok) kprintf("guardia: %s no puede ir a %s con los ninos\n", app, host ? host : "esa direccion"); return ok ? 0 : E_ACCES; }
#endif
    if (ip ? is_local(ip) : !host) { mutex_lock(&gm); u32 s = note(app, ip, port, proto, 3, 0); mutex_unlock(&gm); if (seq) *seq = s; return 0; }
    mutex_lock(&gm); int pol = rule_of(app), pid = quien(p); int ok = pol == 1 || granted(pid, app) == 1;
    if (!ok && pol == 2) { note(app, ip, port, proto, 2, host); static char lapp[24]; static u64 lt; int first = strcmp(lapp, app) || ticks - lt > 30 * HZ; if (first) { strncpy0(lapp, app, 24); lt = ticks; } mutex_unlock(&gm); if (first) kprintf("guardia: %s bloqueado (%s)\n", app, host ? host : "ip"); return E_ACCES; }
    if (!ok) {   /* preguntar al usuario por medio del escritorio */
        /* una app web pide veinte cosas a la vez, cada una en su hilo: se pregunta una sola vez, y el "no" vale mientras siga abierta */
        int web = p->fabrica && (!strcmp(p->name, "corola") || !strcmp(p->name, "conversor")), v = 0;
        if (web) { for (int i = 0; i < 8; i++) if (asks[i].state && asks[i].pid == p->pid && !strcmp(asks[i].name, app)) { mutex_unlock(&gm); if (p->killed) return E_ACCES; msleep(50); mutex_lock(&gm); i = -1; }
            v = rule_of(app); if (!v) v = granted(pid, app); }
        if (v) ok = v == 1; else { kprintf("guardia: %s pide salir a Internet (%s)\n", app, host ? host : "ip"); ok = pregunta(p, app, ip, port, host) == 1; if (ok || web) grant(pid, app, ok ? 1 : 2); } }
    u32 s = note(app, ip, port, proto, ok ? 1 : 2, host); mutex_unlock(&gm); if (seq) *seq = s;
    return ok ? 0 : E_ACCES; }

/* llamada 114: op 0 poner regla (a nombre, b regla), 1 leer reglas (a destino, b cuantas), 2 leer registro (a destino, b cuantas),
   3 siguiente pregunta pendiente (a destino zask_t), 4 contestar (a id, b 1 una vez, 2 siempre, 3 bloquear una vez, 4 bloquear siempre), 5 borrar registro */
long guard_syscall(int op, u64 a, u64 b) {
    mutex_lock(&gm); long r = 0;
    if (op == 0) { char n[24]; strncpy0(n, (const char *)a, 24); if (!strcmp(n, "*")) de_fabrica(); else rule_set(n, (int)b & 3); }   /* "*": borrar todas (cambio de sesion) */
    else if (op == 1) { zrule_t *o = (zrule_t *)a; if (!nrules) de_fabrica(); int n = MIN((int)b, nrules); for (int i = 0; i < n; i++) { strncpy0(o[i].name, rules[i].name, 24); o[i].pol = rules[i].pol; } r = n; }
    else if (op == 2) { gl_t *o = (gl_t *)a; int n = 0; for (int k = 0; k < NL && n < (int)b; k++) { int i = (lpos - 1 - k + 2 * NL) % NL; if (led[i].seq) o[n++] = led[i]; } r = n; }
    else if (op == 3) { zask_t *o = (zask_t *)a; r = 0; for (int i = 0; i < 8; i++) if (asks[i].state == 1) { o->id = asks[i].id; o->pid = asks[i].pid; strncpy0(o->name, asks[i].name, 24); strncpy0(o->host, asks[i].host, 48); o->ip = asks[i].ip; o->port = asks[i].port; r = 1; break; } }
    else if (op == 4) { for (int i = 0; i < 8; i++) if (asks[i].state == 1 && asks[i].id == (u32)a) { asks[i].state = b == 1 || b == 2 ? 2 : 3; if (b == 2) rule_set(asks[i].name, 1); if (b == 4) rule_set(asks[i].name, 2); } }
    else if (op == 5) { memset(led, 0, sizeof led); lpos = 0; }
    else r = E_INVAL;
    mutex_unlock(&gm); return r; }
/* puede cambiar las reglas: Configuracion en la sesion del administrador (el escritorio, proceso 1, siempre) */
int guard_admin(void) { return cur && cur->proc && cur->proc->fabrica && !strcmp(cur->proc->name, "config") && !sess_guest(); }
/* el instalador de apps web (y corola no: una app no se da permisos a si misma) solo toca las reglas de las apps */
int guard_instala(const char *n) { if (!cur || !cur->proc || !cur->proc->fabrica || strcmp(cur->proc->name, "apps") || sess_guest()) return 0; if (!strncmp(n, "cam:", 4) || !strncmp(n, "mic:", 4)) n += 4; return !strncmp(n, "app.", 4) && n[4]; }
