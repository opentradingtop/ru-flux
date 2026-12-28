/* Corola: une el documento (Rust) con JavaScript (Colibri). Aqui estan los objetos de los nodos, su estilo, sus clases y el lienzo 2D;
   lo demas (sucesos, formularios, archivos, red, sonido...) lo pone app.js encima de estas piezas.
   Cada nodo tiene como mucho un objeto en JavaScript (NW[i]). Los del documento no se sueltan; los de un arbol suelto se sueltan todos
   a la vez, cuando nadie usa ya ninguno (ver marca y limpia, que llama el recolector). */
#include "motor.h"
#include "app_js.h"
enum { H_NODO = 1, H_ESTILO, H_CALC, H_CLASES, H_CTX, H_DEGR, H_MED, H_MAPA, H_SON };
cbv son_js(cb_rt *R, int argc, cbv *a); void son_olvida(u32 c, u32 i); void son_cierra(void);
static void limpia_mapas(void);
Co *D; cb_rt *JS; int ap_errores;
static cb_obj **NW; static u32 nnw; static cbv ganchos, modulos, protos, protos_svg, hacer_proto, P_lista, P_estilo, P_calc, P_clases, P_ctx, P_degr, P_rect, P_med, tempo;
static int observa;
#define F(n) static cbv n(cb_rt *R, cbv t, int argc, cbv *a, cb_obj *fn)
#define ARG(i) ((i) < argc ? a[i] : CB_UNDEF)
#define YO nid yo = ap_id(t); if (!yo) return cb_throw(R, 1, "Illegal invocation")
#define TXT(v, s, n) long n; char *s = ap_txt(v, &n); if (!s) return CB_EMPTY

/* ---- textos ---- */
static struct { char *p; long cap; } anillo[16]; static u32 vuelta;
char *ap_txt(cbv v, long *n) {
    if (!cb_isstr(v)) { v = cb_to_str(JS, v); if (v == CB_EMPTY) return 0; }
    cb_str *s = cb_flat(cb_s(v)); long hace = (long)s->len * 3 + 1; int k = vuelta++ & 15;
    if (anillo[k].cap < hace || (anillo[k].cap > 1 << 20 && hace < 1 << 16)) { free(anillo[k].p); anillo[k].cap = hace < 256 ? 256 : hace; anillo[k].p = malloc(anillo[k].cap); if (!anillo[k].p) { anillo[k].cap = 0; *n = 0; return ""; } }
    char *o = anillo[k].p; long j = 0; u32 i = 0;
    for (; i < s->len; i++) { u32 c = s->c[i];
        if (c < 0x80) { o[j++] = (char)c; continue; }
        if (c >= 0xD800 && c < 0xDC00 && i + 1 < s->len && s->c[i + 1] >= 0xDC00 && s->c[i + 1] < 0xE000) { c = 0x10000 + ((c - 0xD800) << 10) + (s->c[++i] - 0xDC00); o[j++] = (char)(0xF0 | c >> 18); o[j++] = (char)(0x80 | (c >> 12 & 63)); o[j++] = (char)(0x80 | (c >> 6 & 63)); o[j++] = (char)(0x80 | (c & 63)); continue; }
        if (c >= 0xD800 && c < 0xE000) c = 0xFFFD;
        if (c < 0x800) { o[j++] = (char)(0xC0 | c >> 6); o[j++] = (char)(0x80 | (c & 63)); } else { o[j++] = (char)(0xE0 | c >> 12); o[j++] = (char)(0x80 | (c >> 6 & 63)); o[j++] = (char)(0x80 | (c & 63)); } }
    o[j] = 0; *n = j; return o; }
static cbv js(const char *p, size_t n) { return cb_str_utf8(JS, p, (long)n); }
static cbv dicho(void) { size_t n; const char *p = co_texto(D, &n); return js(p, n); }
static double num(cbv v) { return cb_isnum(v) ? cb_d(v) : cb_to_num(JS, v); }
static float fl(cbv v) { double d = num(v); return d != d || d > 1e9 || d < -1e9 ? 0 : (float)d; }
static int igual(cbv v, const char *s) { return cb_isstr(v) && cb_str_eqa(cb_s(v), s); }

/* ---- nodos ---- */
nid ap_id(cbv v) { if (!cb_isobj(v)) return 0; cb_obj *o = cb_o(v); return o->cls == OC_HOST && o->n1 == H_NODO ? (nid)(u64)o->p1 : 0; }
static cbv host(cbv proto, int cl, u64 p) { cbv v = cb_new_host(JS, cb_isobj(proto) ? cb_o(proto) : JS->ObjectP, (void *)p); cb_o(v)->n1 = (u32)cl; return v; }
cbv ap_nodo(nid i) {
    if (!i) return CB_NULL; if (i < nnw && NW[i]) return cb_objv(NW[i]);
    u32 k = co_clase_de(D, i); int tipo = co_tipo(D, i); cbv *tab = k >> 20 ? &protos_svg : &protos; u32 ix = tipo == 1 ? k & 0xFFFFF : tipo == 3 ? 0 : 1; cbv p = CB_UNDEF; cb_obj *T = cb_o(*tab);
    /* los atomos 0 y 1 no son etiquetas de nadie: ahi van los textos; lo demas (comentarios, documento, trozos) se pregunta siempre */
    if (tipo == 1 || tipo == 3) { if (ix < T->n1 && ix < T->n2) p = T->e[ix]; }
    if (!cb_isobj(p) && hacer_proto == CB_UNDEF) p = cb_objv(JS->ObjectP); /* el documento se pide antes de tener las clases */
    if (!cb_isobj(p)) { size_t n = 0; int svg = 0; const char *s = co_tag(D, i, &n, &svg); cbv q[3] = { js(s, n), cb_bool(svg), cb_num(tipo) }; p = cb_call_v(JS, hacer_proto, CB_UNDEF, 3, q); if (p == CB_EMPTY) { ap_error("proto"); p = CB_UNDEF; } if (tipo == 1 || tipo == 3) cb_arr_set(JS, T, ix, p); }
    cbv v = host(p, H_NODO, i);
    if (i >= nnw) { u32 m = i + 256 + nnw / 2; NW = realloc(NW, m * sizeof *NW); memset(NW + nnw, 0, (m - nnw) * sizeof *NW); nnw = m; }
    NW[i] = cb_o(v); co_con_js(D, i, 1); return v; }
/* el recolector: ver arriba */
static u32 *cimas; static u32 ncim, capcim; static u8 *arbol;
static int marca(cb_rt *R) {
    static int sigue; (void)R; if (!D) return 0;
    if (!sigue) { ncim = co_cuantos(D); if (ncim > capcim) { capcim = ncim + ncim / 2; free(cimas); free(arbol); cimas = malloc(capcim * 4); arbol = malloc(capcim); } co_cimas(D, cimas); memset(arbol, 0, ncim); arbol[co_doc(D)] = 1; }
    u32 lim = ncim < nnw ? ncim : nnw; int mas = 0;
    for (u32 i = 1; i < lim; i++) if (NW[i] && cimas[i] && !arbol[cimas[i]] && cb_marcado(NW[i])) arbol[cimas[i]] = 1;
    for (u32 i = 1; i < lim; i++) if (NW[i] && cimas[i] && arbol[cimas[i]] && !cb_marcado(NW[i])) { cb_marca(NW[i]); mas = 1; }
    return sigue = mas; }
static void limpia(cb_rt *R) {
    (void)R; if (!D) return; limpia_mapas(); u32 lim = ncim < nnw ? ncim : nnw;
    for (u32 i = 1; i < lim; i++) if (NW[i] && !cb_marcado(NW[i])) { NW[i] = 0; if (cimas[i]) { co_con_js(D, i, 0); arbol[cimas[i]] = 2; } }
    for (u32 i = 1; i < ncim; i++) if (arbol[i] == 2) co_libera(D, i); }
static cbv lista(int soloelem) { size_t n; const u32 *v = co_ids(D, &n); nid *q = malloc(n * 4 + 4); memcpy(q, v, n * 4); cb_obj *l = cb_new_array(JS, (u32)n); cbv lv = cb_objv(l); (void)soloelem;
    for (size_t i = 0; i < n; i++) cb_arr_set(JS, l, (u32)i, ap_nodo(q[i])); free(q); if (cb_isobj(P_lista)) l->proto = cb_o(P_lista); return lv; }
/* avisos para MutationObserver: tipo, nodo, detalle, valor de antes y nodos que entran y salen */
static void muta(const char *tipo, nid i, cbv nombre, cbv viejo, cbv entra, cbv sale) { cbv v[6] = { cb_mkstr(JS, tipo), ap_nodo(i), nombre, viejo, entra, sale }; ap_llama("muta", 6, v); }
static void carga(nid i, int guiones) {
    if (!co_que_cargar(D, i)) return; cbv l = lista(1); cb_obj *o = cb_o(l);
    for (u32 k = 0; k < o->n1; k++) { cbv v[2] = { o->e[k], cb_bool(guiones) }; ap_llama("carga", 2, v); } }
static int mete(nid p, nid i, nid r, int guiones) {
    int tipo = co_tipo(D, i);
    if (tipo == 11) { co_hijos(D, i, 0); size_t n; const u32 *v = co_ids(D, &n); if (!n) return 0; nid *q = malloc(n * 4 + 4); memcpy(q, v, n * 4); int e = 0; for (size_t k = 0; k < n && !e; k++) e = mete(p, q[k], r, guiones); free(q); return e; }
    if (co_dentro(D, p, i)) { cb_throw(JS, 0, "The new child element contains the parent."); return -1; }
    nid antes = co_ve(D, i, 0); if (antes && observa) { cb_obj *s = cb_new_array(JS, 0); cb_arr_push(JS, s, ap_nodo(i)); muta("childList", antes, CB_NULL, CB_NULL, CB_UNDEF, cb_objv(s)); }
    co_mete(D, p, i, r); if (observa) { cb_obj *s = cb_new_array(JS, 0); cb_arr_push(JS, s, ap_nodo(i)); muta("childList", p, CB_NULL, CB_NULL, cb_objv(s), CB_UNDEF); }
    if (tipo == 1) carga(i, guiones); return JS->has_exc ? -1 : 0; }
static void saca(nid i) { nid p = co_ve(D, i, 0); if (!p) return; if (observa) { cb_obj *s = cb_new_array(JS, 0); cb_arr_push(JS, s, ap_nodo(i)); muta("childList", p, CB_NULL, CB_NULL, CB_UNDEF, cb_objv(s)); } co_quita(D, i); }
F(n_ve) { YO; if (fn->n1 == 9) { nid p = co_ve(D, yo, 0); return p && co_tipo(D, p) == 1 ? ap_nodo(p) : CB_NULL; } return ap_nodo(co_ve(D, yo, (int)fn->n1)); }
F(n_tipo) { YO; return cb_num(co_tipo(D, yo)); }
F(n_nombre) { YO; int tp = co_tipo(D, yo); if (tp != 1) return fn->n1 ? CB_UNDEF : cb_mkstr(R, tp == 3 ? "#text" : tp == 8 ? "#comment" : tp == 9 ? "#document" : "#document-fragment");
    size_t n; int svg; const char *s = co_tag(D, yo, &n, &svg); if (svg || fn->n1 == 2) return js(s, n); char b[64]; if (n > 63) n = 63; for (size_t i = 0; i < n; i++) b[i] = s[i] >= 'a' && s[i] <= 'z' ? s[i] - 32 : s[i]; return js(b, n); }
F(n_hijos) { YO; co_hijos(D, yo, (int)fn->n1); return lista(1); }
F(n_cuantos) { YO; co_hijos(D, yo, 1); size_t n; co_ids(D, &n); return cb_num((double)n); }
F(n_texto) { YO; int tp = co_tipo(D, yo); if (fn->n1 && tp == 1) return CB_NULL; if (tp == 9) return CB_NULL; co_texto_de(D, yo); return dicho(); }
F(n_pon_texto) { YO; cbv v = ARG(0); if (cb_isnull(v)) v = cb_mkstr(R, ""); TXT(v, s, n); int tp = co_tipo(D, yo); if (fn->n1 && tp == 1) return CB_UNDEF; cbv sale = CB_UNDEF, viejo = CB_NULL;
    if (observa) { if (tp == 1) { co_hijos(D, yo, 0); sale = lista(0); } else { co_texto_de(D, yo); viejo = dicho(); } }
    co_pon_texto(D, yo, s, n); if (observa) { if (tp == 1) { co_hijos(D, yo, 0); muta("childList", yo, CB_NULL, CB_NULL, lista(0), sale); } else muta("characterData", yo, CB_NULL, viejo, CB_UNDEF, CB_UNDEF); } return CB_UNDEF; }
F(n_visible) { YO; co_visible(D, yo); return dicho(); }
F(n_html) { YO; co_html_de(D, yo, (int)fn->n1); return dicho(); }
F(n_pon_html) { YO; cbv v = ARG(0); if (cb_isnull(v)) v = cb_mkstr(R, ""); TXT(v, s, n); cbv sale = CB_UNDEF; if (observa) { co_hijos(D, yo, 0); sale = lista(0); }
    co_pon_html(D, yo, s, n); if (observa) { co_hijos(D, yo, 0); muta("childList", yo, CB_NULL, CB_NULL, lista(0), sale); } carga(yo, 0); return CB_UNDEF; }
F(n_anade) { YO; nid h = ap_id(ARG(0)); if (!h) return cb_throw(R, 1, "Failed to execute 'appendChild' on 'Node': parameter 1 is not of type 'Node'."); return mete(yo, h, 0, 1) ? CB_EMPTY : a[0]; }
F(n_antes_de) { YO; nid h = ap_id(ARG(0)), r = ap_id(ARG(1)); if (!h) return cb_throw(R, 1, "Failed to execute 'insertBefore' on 'Node': parameter 1 is not of type 'Node'.");
    if (r && co_ve(D, r, 0) != yo) return cb_throw(R, 0, "Failed to execute 'insertBefore' on 'Node': The node before which the new node is to be inserted is not a child of this node."); if (r == h) return a[0]; return mete(yo, h, r, 1) ? CB_EMPTY : a[0]; }
F(n_saca) { YO; nid h = ap_id(ARG(0)); if (!h || co_ve(D, h, 0) != yo) return cb_throw(R, 0, "Failed to execute 'removeChild' on 'Node': The node to be removed is not a child of this node."); saca(h); return a[0]; }
F(n_vete) { YO; saca(yo); return CB_UNDEF; }
/* append, prepend, before, after, replaceWith, replaceChildren: textos y nodos mezclados */
static int varios(nid p, nid r, int argc, cbv *a) { for (int i = 0; i < argc; i++) { nid h = ap_id(a[i]); if (!h) { long n; char *s = ap_txt(a[i], &n); if (!s) return -1; h = co_crea(D, 3, s, n); ap_nodo(h); } if (h == r) { r = co_ve(D, r, 3); } if (mete(p, h, r, 1)) return -1; } return 0; }
F(n_varios) { YO; nid p = co_ve(D, yo, 0), r = 0;
    switch (fn->n1) { case 0: p = yo; break; case 1: p = yo; r = co_ve(D, yo, 1); break; case 2: r = yo; break; case 3: r = co_ve(D, yo, 3); break;
        case 4: if (!p) return CB_UNDEF; r = co_ve(D, yo, 3); while (r) { int esta = 0; for (int i = 0; i < argc; i++) esta |= ap_id(a[i]) == r; if (!esta) break; r = co_ve(D, r, 3); } { int esta = 0; for (int i = 0; i < argc; i++) esta |= ap_id(a[i]) == yo; if (!esta) saca(yo); } break;
        default: { nid h; p = yo; while ((h = co_ve(D, yo, 1))) saca(h); } }
    if (!p) return CB_UNDEF; return varios(p, r, argc, a) ? CB_EMPTY : CB_UNDEF; }
F(n_contiene) { YO; nid h = ap_id(ARG(0)); return cb_bool(h && co_dentro(D, h, yo)); }
F(n_conectado) { YO; return cb_bool(co_en_doc(D, yo)); }
F(n_copia) { YO; nid c = co_copia(D, yo, cb_truthy(ARG(0))); cbv v = ap_nodo(c); cbv q[2] = { t, v }; if (co_tipo(D, c) == 1) ap_llama("copiado", 2, q); return v; }
F(n_compara) { YO; nid h = ap_id(ARG(0)); if (!h) return cb_num(1); if (h == yo) return cb_num(0); if (co_cima(D, h) != co_cima(D, yo)) return cb_num(1 | 32 | 2); if (co_dentro(D, h, yo)) return cb_num(16 | 4); if (co_dentro(D, yo, h)) return cb_num(8 | 2); return cb_num(co_antes(D, yo, h) ? 4 : 2); }
/* ---- atributos ---- */
static void cambia_attr(nid yo, const char *s, long n, const char *v, long m, int quita) {
    cbv viejo = CB_NULL; if (observa) viejo = co_atributo(D, yo, s, n) ? dicho() : CB_NULL; co_pon_atributo(D, yo, quita, s, n, v, m); if (observa) muta("attributes", yo, js(s, n), viejo, CB_UNDEF, CB_UNDEF);
    /* los que ademas ponen algo en marcha */
    if ((n == 3 && !strncmp(s, "src", 3)) || (n == 4 && !strncmp(s, "href", 4)) || (n == 5 && !strncmp(s, "width", 5)) || (n == 6 && (!strncmp(s, "height", 6) || !strncmp(s, "srcdoc", 6) || !strncmp(s, "srcset", 6))) || (n > 2 && s[0] == 'o' && s[1] == 'n')) { cbv q[3] = { ap_nodo(yo), js(s, n), quita ? CB_NULL : js(v, m) }; ap_llama("atributo", 3, q); } }
F(n_atributo) { YO; TXT(ARG(0), s, n); return co_atributo(D, yo, s, n) ? dicho() : CB_NULL; }
F(n_pon_atributo) { YO; TXT(ARG(0), s, n); if (!n) return cb_throw(R, 0, "Failed to execute 'setAttribute' on 'Element': '' is not a valid attribute name."); TXT(ARG(1), v, m); cambia_attr(yo, s, n, v, m, 0); return CB_UNDEF; }
F(n_quita_atributo) { YO; TXT(ARG(0), s, n); if (co_atributo(D, yo, s, n)) cambia_attr(yo, s, n, "", 0, 1); return CB_UNDEF; }
F(n_hay_atributo) { YO; TXT(ARG(0), s, n); return cb_bool(co_atributo(D, yo, s, n)); }
F(n_cambia_atributo) { YO; TXT(ARG(0), s, n); int hay = co_atributo(D, yo, s, n), pon = argc > 1 && !cb_isundef(a[1]) ? cb_truthy(a[1]) : !hay; if (pon != hay) cambia_attr(yo, s, n, "", 0, !pon); return cb_bool(pon); }
F(n_atributos) { YO; co_atributos(D, yo); size_t n; const char *s = co_texto(D, &n); cb_obj *l = cb_new_array(R, 0); size_t i = 0; while (i < n) { size_t j = i; while (j < n && s[j] != '\n') j++; cb_arr_push(R, l, js(s + i, j - i)); i = j + 1; } return cb_objv(l); }
/* propiedades que son un atributo: v3 el atributo, n2 0 texto, 1 si o no, 2 entero; v2 lo que vale si no esta */
F(n_refleja) { YO; TXT(fn->v3, s, n); int hay = co_atributo(D, yo, s, n); if (fn->n2 == 1) return cb_bool(hay); if (!hay) return fn->v2; if (fn->n2 == 0) return dicho(); double d = cb_to_num(R, dicho()); return d == d ? cb_num(__builtin_trunc(d)) : fn->v2; }
F(n_pon_refleja) { YO; TXT(fn->v3, s, n); if (fn->n2 == 1) { int hay = co_atributo(D, yo, s, n), si = cb_truthy(ARG(0)); if (hay != si) cambia_attr(yo, s, n, "", 0, !si); return CB_UNDEF; } if (ARG(0) == CB_NULL && !strcmp(s, "crossorigin")) { cambia_attr(yo, s, n, "", 0, 1); return CB_UNDEF; } TXT(ARG(0), v, m); cambia_attr(yo, s, n, v, m, 0); return CB_UNDEF; }
F(z_refleja) { /* prototipo, propiedad, atributo, clase, lo que vale si falta */
    TXT(ARG(1), p, pn); (void)pn; char nom[48]; strncpy0(nom, p, 48); cbv g = cb_new_native(R, nom, n_refleja, 0), s = cb_new_native(R, nom, n_pon_refleja, 1); cbv at = cb_intern(R, cb_s(ARG(2)));
    cb_o(g)->v3 = cb_o(s)->v3 = at; cb_o(g)->n2 = cb_o(s)->n2 = (u32)num(ARG(3)); cb_o(g)->v2 = ARG(4); extern void cb_define_acc(cb_rt *, cb_obj *, cbv, cbv, cbv, u32); cb_define_acc(R, cb_o(ARG(0)), cb_atom(R, nom), g, s, PF_E | PF_C); return CB_UNDEF; }
/* ---- buscar ---- */
static cbv mal_sel(const char *s) { return cb_throw(JS, 3, "'%.120s' is not a valid selector.", s); }
F(n_busca) { YO; TXT(ARG(0), s, n); int k = co_busca(D, yo, (int)fn->n1, s, n); if (k < 0) return mal_sel(s); if (!fn->n1) return lista(1); if (!k) return CB_NULL; size_t m; return ap_nodo(co_ids(D, &m)[0]); }
F(n_cumple) { YO; TXT(ARG(0), s, n); i64 k = co_cumple(D, yo, (int)fn->n1, s, n); if (k < 0) return mal_sel(s); return fn->n1 ? ap_nodo((nid)k) : cb_bool(k != 0); }
F(d_con_id) { TXT(ARG(0), s, n); return ap_nodo(co_con_id(D, s, n)); }
F(d_crea) { TXT(ARG(0), s, n); if (fn->n1 == 0) { if (!n || s[0] == '<') return cb_throw(R, 0, "Failed to execute 'createElement' on 'Document': The tag name provided ('%.40s') is not a valid name.", s); for (long i = 0; i < n; i++) if (s[i] >= 'A' && s[i] <= 'Z') s[i] += 32; } return ap_nodo(co_crea(D, (int)fn->n1, s, n)); }
F(d_trozo) { return ap_nodo(co_crea(D, 11, "", 0)); }
/* ---- medidas ---- */
static cbv rect(float x, float y, float w, float h) { cb_obj *o = cb_new_obj(JS, cb_isobj(P_rect) ? cb_o(P_rect) : JS->ObjectP); cbv v = cb_objv(o); cb_defp(JS, o, "x", cb_num(x), PF_WEC); cb_defp(JS, o, "y", cb_num(y), PF_WEC); cb_defp(JS, o, "width", cb_num(w), PF_WEC); cb_defp(JS, o, "height", cb_num(h), PF_WEC); return v; }
F(n_rect) { YO; float r[4]; co_rect(D, yo, r); return rect(r[0], r[1], r[2], r[3]); }
static cbv rects(void) { size_t n; const u32 *v = co_ids(D, &n); float *q = malloc(n * 4 + 4); memcpy(q, v, n * 4); cb_obj *l = cb_new_array(JS, 0); cbv lv = cb_objv(l); for (size_t i = 0; i + 3 < n; i += 4) cb_arr_push(JS, l, rect(q[i], q[i + 1], q[i + 2], q[i + 3])); free(q); return lv; }
F(n_rects) { YO; co_rects(D, yo); return rects(); }
F(n_rects_texto) { nid i = ap_id(ARG(0)); if (!i) return CB_UNDEF; co_rects_texto(D, i, (u32)num(ARG(1)), (u32)num(ARG(2))); return rects(); }
F(n_medida) { YO; float r[12]; co_medidas(D, yo, r); return cb_num(r[fn->n1]); }
static int es_raiz(nid i) { return co_ve(D, i, 0) == co_doc(D); }
F(n_pon_medida) { YO; float r[12]; co_medidas(D, yo, r); float v = fl(ARG(0)); nid q = es_raiz(yo) ? co_doc(D) : yo; co_desplaza(D, q, fn->n1 == 8 ? v : r[8], fn->n1 == 9 ? v : r[9], 0); return CB_UNDEF; }
F(n_padre_colocado) { YO; return ap_nodo(co_padre_colocado(D, yo)); }
/* ---- clases ---- */
F(n_clases) { YO; cb_obj *o = cb_o(t); if (!cb_isobj(o->v2)) { cbv v = host(P_clases, H_CLASES, yo); cb_o(v)->v1 = t; cb_o(t)->v2 = v; } return o->v2; }
#define CLA if (!cb_isobj(t) || cb_o(t)->cls != OC_HOST || cb_o(t)->n1 != H_CLASES) return cb_throw(R, 1, "Illegal invocation"); nid yo = (nid)(u64)cb_o(t)->p1
static int una_clase(nid yo, int op, const char *s, long n) { if (!observa || !op) return co_clase(D, yo, op, s, n); cbv v = co_atributo(D, yo, "class", 5) ? dicho() : CB_NULL; int hay = co_clase(D, yo, 0, s, n), r = co_clase(D, yo, op, s, n); if (r != hay) muta("attributes", yo, cb_mkstr(JS, "class"), v, CB_UNDEF, CB_UNDEF); return r; }
F(c_clase) { CLA; int op = (int)fn->n1; if (op == 3) { TXT(ARG(0), s, n); if (argc > 1 && !cb_isundef(a[1])) op = cb_truthy(a[1]) ? 1 : 2; return cb_bool(una_clase(yo, op, s, n)); }
    if (!op) { TXT(ARG(0), s, n); return cb_bool(una_clase(yo, 0, s, n)); }
    for (int i = 0; i < argc; i++) { TXT(a[i], s, n); if (!n) return cb_throw(R, 3, "The token provided must not be empty."); for (long k = 0; k < n; k++) if (s[k] == ' ') return cb_throw(R, 0, "The token provided ('%.60s') contains HTML space characters, which are not valid in tokens.", s); una_clase(yo, op, s, n); } return CB_UNDEF; }
F(c_cambia) { CLA; TXT(ARG(0), s, n); if (!co_clase(D, yo, 0, s, n)) return CB_FALSE; una_clase(yo, 2, s, n); TXT(ARG(1), v, m); una_clase(yo, 1, v, m); return CB_TRUE; }
F(c_lista) { CLA; cb_obj *l = cb_new_array(R, 0); cbv lv = cb_objv(l); if (co_atributo(D, yo, "class", 5)) { size_t n; const char *s = co_texto(D, &n); for (size_t i = 0; i < n;) { while (i < n && (u8)s[i] <= ' ') i++; size_t j = i; while (j < n && (u8)s[j] > ' ') j++; if (j > i) cb_arr_push(R, l, js(s + i, j - i)); i = j; } } return lv; }
/* ---- estilo ---- */
F(n_estilo) { YO; cb_obj *o = cb_o(t); if (!cb_isobj(o->v1)) { cbv v = host(P_estilo, H_ESTILO, yo); cb_o(v)->v1 = t; cb_o(t)->v1 = v; } return o->v1; }
static nid est_de(cbv t, u32 *cl) { if (!cb_isobj(t) || cb_o(t)->cls != OC_HOST || (cb_o(t)->n1 != H_ESTILO && cb_o(t)->n1 != H_CALC)) return 0; *cl = cb_o(t)->n1; return (nid)(u64)cb_o(t)->p1; }
#define EST u32 cl; nid yo = est_de(t, &cl); if (!yo) return cb_throw(R, 1, "Illegal invocation")
static cbv lee_estilo(cbv t, nid yo, u32 cl, const char *s, long n) { if (cl == H_CALC) { co_calculado(D, yo, (int)cb_o(t)->n2, s, n); return dicho(); } co_estilo(D, yo, s, n); return dicho(); }
static void pon_estilo(nid yo, const char *s, long n, const char *v, long m, int imp) { cbv viejo = CB_NULL; if (observa) viejo = co_atributo(D, yo, "style", 5) ? dicho() : CB_NULL; co_pon_estilo(D, yo, imp, s, n, v, m); if (observa) muta("attributes", yo, cb_mkstr(JS, "style"), viejo, CB_UNDEF, CB_UNDEF); }
F(e_prop) { EST; cb_str *s = cb_s(fn->v3); char b[64]; u32 n = s->len; for (u32 i = 0; i < n; i++) b[i] = (char)s->c[i]; return lee_estilo(t, yo, cl, b, n); }
F(e_pon_prop) { EST; if (cl == H_CALC) return CB_UNDEF; cb_str *s = cb_s(fn->v3); char b[64]; u32 n = s->len; for (u32 i = 0; i < n; i++) b[i] = (char)s->c[i]; cbv x = ARG(0); if (cb_isnull(x) || cb_isundef(x)) { if (cb_isundef(x)) return CB_UNDEF; x = cb_mkstr(R, ""); } TXT(x, v, m); pon_estilo(yo, b, n, v, m, 0); return CB_UNDEF; }
F(e_lee) { EST; TXT(ARG(0), s, n); return lee_estilo(t, yo, cl, s, n); }
F(e_pon) { EST; if (cl == H_CALC) return CB_UNDEF; TXT(ARG(0), s, n); cbv x = ARG(1); if (cb_isnullish(x)) x = cb_mkstr(R, ""); TXT(x, v, m); pon_estilo(yo, s, n, v, m, igual(ARG(2), "important")); return CB_UNDEF; }
F(e_quita) { EST; TXT(ARG(0), s, n); cbv v = lee_estilo(t, yo, cl, s, n); TXT(ARG(0), s2, n2); if (cl != H_CALC) pon_estilo(yo, s2, n2, "", 0, 0); return v; }
F(e_texto) { EST; if (cl == H_CALC) return cb_mkstr(R, ""); return co_atributo(D, yo, "style", 5) ? dicho() : cb_mkstr(R, ""); }
F(e_pon_texto) { EST; if (cl == H_CALC) return CB_UNDEF; TXT(ARG(0), v, m); cambia_attr(yo, "style", 5, v, m, 0); return CB_UNDEF; }
F(z_calculado) { nid i = ap_id(ARG(0)); if (!i) return cb_throw(R, 1, "Failed to execute 'getComputedStyle' on 'Window': parameter 1 is not of type 'Element'."); cbv v = host(P_calc, H_CALC, i); cb_o(v)->v1 = ARG(0); if (cb_isstr(ARG(1))) { TXT(ARG(1), s, n); (void)n; cb_o(v)->n2 = strstr(s, "before") ? 1 : strstr(s, "after") ? 2 : 0; } return v; }
static const char PROPS[] = "accent-color align-content align-items align-self all animation animation-delay animation-direction animation-duration animation-fill-mode animation-iteration-count animation-name animation-play-state animation-timing-function appearance aspect-ratio backdrop-filter backface-visibility background background-attachment background-blend-mode background-clip background-color background-image background-origin background-position background-position-x background-position-y background-repeat background-size border border-block border-block-end border-block-start border-bottom border-bottom-color border-bottom-left-radius border-bottom-right-radius border-bottom-style border-bottom-width border-collapse border-color border-image border-inline border-inline-end border-inline-start border-left border-left-color border-left-style border-left-width border-radius border-right border-right-color border-right-style border-right-width border-spacing border-style border-top border-top-color border-top-left-radius border-top-right-radius border-top-style border-top-width border-width bottom box-decoration-break box-shadow box-sizing break-after break-before break-inside caption-side caret-color clear clip clip-path color color-scheme column-count column-fill column-gap column-rule column-span column-width columns contain contain-intrinsic-size container container-name container-type content content-visibility counter-increment counter-reset counter-set cursor direction display empty-cells fill fill-opacity fill-rule filter flex flex-basis flex-direction flex-flow flex-grow flex-shrink flex-wrap float font font-family font-feature-settings font-kerning font-optical-sizing font-size font-size-adjust font-stretch font-style font-variant font-variant-caps font-variant-ligatures font-variant-numeric font-variation-settings font-weight gap grid grid-area grid-auto-columns grid-auto-flow grid-auto-rows grid-column grid-column-end grid-column-gap grid-column-start grid-gap grid-row grid-row-end grid-row-gap grid-row-start grid-template grid-template-areas grid-template-columns grid-template-rows height hyphens image-rendering inline-size block-size inset inset-block inset-inline isolation justify-content justify-items justify-self left letter-spacing line-break line-clamp line-height list-style list-style-image list-style-position list-style-type margin margin-block margin-bottom margin-inline margin-inline-end margin-inline-start margin-left margin-right margin-top mask mask-composite mask-image mask-position mask-repeat mask-size max-height max-width min-height min-width mix-blend-mode object-fit object-position offset-path offset-distance opacity order orphans outline outline-color outline-offset outline-style outline-width overflow overflow-anchor overflow-wrap overflow-x overflow-y overscroll-behavior overscroll-behavior-x overscroll-behavior-y padding padding-block padding-bottom padding-inline padding-inline-end padding-inline-start padding-left padding-right padding-top page-break-after page-break-before page-break-inside perspective perspective-origin place-content place-items place-self pointer-events position print-color-adjust quotes resize right rotate row-gap scale scroll-behavior scroll-margin scroll-margin-top scroll-padding scroll-padding-top scroll-snap-align scroll-snap-type scrollbar-color scrollbar-gutter scrollbar-width shape-outside stop-color stop-opacity stroke stroke-dasharray stroke-dashoffset stroke-linecap stroke-linejoin stroke-miterlimit stroke-opacity stroke-width tab-size table-layout text-align text-align-last text-anchor text-decoration text-decoration-color text-decoration-line text-decoration-style text-decoration-thickness text-indent text-overflow text-rendering text-shadow text-transform text-underline-offset text-wrap top touch-action transform transform-box transform-origin transform-style transition transition-behavior transition-delay transition-duration transition-property transition-timing-function translate unicode-bidi user-select vertical-align view-transition-name visibility white-space widows width will-change word-break word-spacing word-wrap writing-mode z-index zoom -webkit-appearance -webkit-backdrop-filter -webkit-background-clip -webkit-box-orient -webkit-box-shadow -webkit-font-smoothing -webkit-line-clamp -webkit-mask -webkit-mask-image -webkit-overflow-scrolling -webkit-print-color-adjust -webkit-tap-highlight-color -webkit-text-fill-color -webkit-text-stroke -webkit-text-stroke-color -webkit-text-stroke-width -webkit-touch-callout -webkit-transform -webkit-user-select -moz-user-select -ms-user-select -ms-overflow-style -moz-osx-font-smoothing";
void cb_define_acc(cb_rt *R, cb_obj *o, cbv key, cbv get, cbv set, u32 flags);
static void pon_props(cb_obj *P) {
    for (const char *p = PROPS; *p;) { char k[48], c[48]; int n = 0, m = 0; while (*p && *p != ' ') k[n++] = *p++; k[n] = 0; while (*p == ' ') p++;
        for (int i = 0; i < n; i++) if (k[i] == '-' && i + 1 < n) { i++; c[m++] = (i == 1 && !strncmp(k, "-ms", 3)) ? k[i] : (char)(k[i] - 32); } else c[m++] = k[i]; c[m] = 0;
        cbv g = cb_new_native(JS, c, e_prop, 0), s = cb_new_native(JS, c, e_pon_prop, 1); cb_o(g)->v3 = cb_o(s)->v3 = cb_atom(JS, k); cb_define_acc(JS, P, cb_atom(JS, c), g, s, PF_E | PF_C); if (strcmp(c, k)) cb_define_acc(JS, P, cb_atom(JS, k), g, s, PF_C);
        if (!strncmp(c, "Webkit", 6)) { c[0] = 'w'; cb_define_acc(JS, P, cb_atom(JS, c), g, s, PF_C); } }
    cbv g = cb_new_native(JS, "cssFloat", e_prop, 0), s = cb_new_native(JS, "cssFloat", e_pon_prop, 1); cb_o(g)->v3 = cb_o(s)->v3 = cb_atom(JS, "float"); cb_define_acc(JS, P, cb_atom(JS, "cssFloat"), g, s, PF_E | PF_C); }
/* ---- campos ---- */
F(n_valor) { YO; co_valor(D, yo); return dicho(); }
F(n_pon_valor) { YO; cbv x = ARG(0); if (cb_isnull(x)) x = cb_mkstr(R, ""); TXT(x, s, n); co_pon_valor(D, yo, s, n); return CB_UNDEF; }
F(n_est) { YO; return cb_bool(co_est(D, yo) & fn->n1); }
F(n_pon_est) { YO; co_pon_est(D, yo, fn->n1, cb_truthy(ARG(0))); return CB_UNDEF; }

/* ---- lienzo 2D ---- */
enum { V_REL, V_TRA, V_ALFA, V_MODO, V_ANCHO, V_PUNTA, V_JUNTA, V_PICO, V_RAYAS, V_DESF, V_SCOL, V_SBLUR, V_SX, V_SY, V_FONT, V_ALIN, V_BASE, V_SUAVE, V_FILTRO, V_SEP, V_DIR, V_CAL, NV };
#define CTX if (!cb_isobj(t) || cb_o(t)->cls != OC_HOST || cb_o(t)->n1 != H_CTX) return cb_throw(R, 1, "Illegal invocation"); cb_obj *o = cb_o(t); u32 cx = (u32)(u64)o->p1; (void)cx
static cbv *vals(cb_obj *o) { return cb_o(o->v3)->e + o->n2 * NV; }
static void ini_vals(cbv *v) { v[V_REL] = v[V_TRA] = v[V_SCOL] = cb_mkstr(JS, "#000000"); v[V_SCOL] = cb_mkstr(JS, "rgba(0, 0, 0, 0)"); v[V_ALFA] = v[V_ANCHO] = cb_num(1); v[V_MODO] = cb_mkstr(JS, "source-over"); v[V_PUNTA] = cb_mkstr(JS, "butt"); v[V_JUNTA] = cb_mkstr(JS, "miter"); v[V_PICO] = cb_num(10); v[V_RAYAS] = cb_objv(cb_new_array(JS, 0)); v[V_DESF] = v[V_SBLUR] = v[V_SX] = v[V_SY] = cb_num(0); v[V_FONT] = cb_mkstr(JS, "10px sans-serif"); v[V_ALIN] = cb_mkstr(JS, "start"); v[V_BASE] = cb_mkstr(JS, "alphabetic"); v[V_SUAVE] = CB_TRUE; v[V_FILTRO] = cb_mkstr(JS, "none"); v[V_SEP] = cb_mkstr(JS, "0px"); v[V_DIR] = cb_mkstr(JS, "ltr"); v[V_CAL] = cb_mkstr(JS, "low"); }
F(z_ctx) { u32 m = (u32)num(ARG(0)); cbv v = host(P_ctx, H_CTX, co_ctx(D, m)); cb_obj *l = cb_new_array(R, NV * 4); cb_o(v)->v3 = cb_objv(l); for (int i = 0; i < NV * 4; i++) cb_arr_set(R, l, i, CB_UNDEF); cb_o(v)->n2 = 0; ini_vals(l->e); cb_defp(R, cb_o(v), "canvas", ARG(1), PF_E); return v; }
F(x_reinicia) { CTX; double q[6] = { 1, 0, 0, 1, 0, 0 }; while (o->n2) { o->n2--; co_pinta(D, cx, 1, q, 0, "", 0); } ini_vals(vals(o)); return CB_UNDEF; }   /* al cambiar la medida del lienzo; el motor ya lo ha hecho por su lado */
F(x_num) { CTX; double q[9]; int k = (int)(fn->n1 >> 8); if (argc < k) k = argc; for (int i = 0; i < k; i++) { q[i] = cb_isnum(a[i]) ? cb_d(a[i]) : cb_isbool(a[i]) ? a[i] == CB_TRUE : cb_to_num(R, a[i]); if (R->has_exc) return CB_EMPTY; if (!(q[i] - q[i] == 0)) return CB_UNDEF; } if (k < (int)fn->n2) return cb_throw(R, 1, "Failed to execute on 'CanvasRenderingContext2D': %d arguments required, but only %d present.", (int)fn->n2, argc); co_pinta(D, cx, fn->n1 & 255, q, k, "", 0); return CB_UNDEF; }
F(x_guarda) { CTX; cb_obj *l = cb_o(o->v3); u32 h = (o->n2 + 1) * NV; for (int i = 0; i < NV; i++) { cbv q = vals(o)[i]; cb_arr_set(R, l, h + i, q); } o->n2++; co_pinta(D, cx, 0, 0, 0, "", 0); return CB_UNDEF; }
F(x_recupera) { CTX; if (o->n2) { o->n2--; co_pinta(D, cx, 1, 0, 0, "", 0); } return CB_UNDEF; }
/* degradados y tramas: n2 su tipo (0 lineal, 1 redondo, 2 de vuelta entera, 9 trama), v1 sus medidas y v2 sus paradas */
static cbv degr(int tipo, double *m) { cbv v = host(P_degr, H_DEGR, 0); cb_o(v)->n2 = (u32)tipo; cb_obj *l = cb_new_array(JS, 6); cb_o(v)->v1 = cb_objv(l); for (int i = 0; i < 6; i++) cb_arr_set(JS, l, i, cb_num(m[i])); cb_o(v)->v2 = cb_objv(cb_new_array(JS, 0)); return v; }
F(x_degr) { double m[6] = { 0 }; int k = fn->n1 == 0 ? 4 : fn->n1 == 1 ? 6 : 3; for (int i = 0; i < k; i++) { m[i] = num(ARG(i)); if (!(m[i] - m[i] == 0)) return cb_throw(R, 1, "Failed to create the gradient: The provided double value is non-finite."); } if (fn->n1 == 2) { double g = m[0]; m[0] = m[1]; m[1] = m[2]; m[2] = g; } return degr((int)fn->n1, m); }
F(g_parada) { if (!cb_isobj(t) || cb_o(t)->n1 != H_DEGR) return cb_throw(R, 1, "Illegal invocation"); double p = num(ARG(0)); if (!(p >= 0 && p <= 1)) return cb_throw(R, 2, "Failed to execute 'addColorStop' on 'CanvasGradient': The provided value (%f) is outside the range (0.0, 1.0).", p); TXT(ARG(1), s, n); i64 c = co_color(D, s, n); if (c < 0) return cb_throw(R, 3, "Failed to execute 'addColorStop' on 'CanvasGradient': The value provided ('%.60s') could not be parsed as a color.", s);
    cb_obj *l = cb_o(cb_o(t)->v2); cb_arr_push(R, l, cb_num(p)); cb_arr_push(R, l, cb_num((double)c)); return CB_UNDEF; }
static u32 mapa_de(cbv v) { nid i = ap_id(v); if (i) return co_mapa(D, i); if (!cb_isobj(v)) return 0; cbv m = cb_getp(JS, v, "_m"); return cb_isnum(m) ? (u32)cb_d(m) : 0; }
F(x_trama) { u32 m = mapa_de(ARG(0)); if (!m) return CB_NULL; double q[6] = { 1, 0, 0, 1, 0, 0 }; cbv v = degr(9, q); cb_obj *l = cb_o(cb_o(v)->v2); cb_arr_push(R, l, cb_num(m)); cbv r = ARG(1); cb_arr_push(R, l, cb_num(igual(r, "repeat-x") ? 1 : igual(r, "repeat-y") ? 2 : igual(r, "no-repeat") ? 3 : 0)); cb_o(v)->v3 = ARG(0); return v; }
F(g_mueve) { if (!cb_isobj(t) || cb_o(t)->n1 != H_DEGR || !cb_isobj(ARG(0))) return CB_UNDEF; static const char *K[] = { "a", "b", "c", "d", "e", "f" }; for (int i = 0; i < 6; i++) { cbv x = cb_getp(R, a[0], K[i]); cb_arr_set(R, cb_o(cb_o(t)->v1), i, cb_isnum(x) ? x : cb_num(i == 0 || i == 3)); } return CB_UNDEF; }
static void aplica_degr(u32 cx, cbv g, int trazo) { cb_obj *o = cb_o(g), *m = cb_o(o->v1), *p = cb_o(o->v2); double q[136]; int n = 0; if (o->n2 == 9) { q[n++] = cb_d(p->e[0]); q[n++] = cb_d(p->e[1]); for (int i = 0; i < 6; i++) q[n++] = cb_d(m->e[i]); co_pinta(D, cx, 72 + trazo, q, n, "", 0); return; } q[n++] = o->n2; for (int i = 0; i < 6; i++) q[n++] = cb_d(m->e[i]); for (u32 i = 0; i < p->n1 && n < 135; i++) q[n++] = cb_d(p->e[i]); co_pinta(D, cx, 52 + trazo, q, n, "", 0); }
static int es_degr(cbv v) { return cb_isobj(v) && cb_o(v)->cls == OC_HOST && cb_o(v)->n1 == H_DEGR; }
F(x_lee) { CTX; return vals(o)[fn->n1]; }
static cbv color_dicho(double c) { u32 k = (u32)c; char b[64]; if (k >> 24 == 255) snprintf(b, 64, "#%02x%02x%02x", k >> 16 & 255, k >> 8 & 255, k & 255); else { int al = (int)((k >> 24) * 1000 / 255.0 + 0.5); snprintf(b, 64, "rgba(%d, %d, %d, %s%d.%03d", k >> 16 & 255, k >> 8 & 255, k & 255, "", al / 1000, al % 1000); int n = (int)strlen(b); while (b[n - 1] == '0') n--; if (b[n - 1] == '.') n--; b[n] = ')'; b[n + 1] = 0; } return cb_mkstr(JS, b); }
F(x_pon) { CTX; int k = (int)fn->n1; cbv v = ARG(0), *L = vals(o); if (v == L[k] && !cb_isobj(v)) return CB_UNDEF; double q;
    switch (k) {
    case V_REL: case V_TRA: { int tr = k == V_TRA; if (es_degr(v)) { aplica_degr(cx, v, tr); vals(o)[k] = v; return CB_UNDEF; } if (cb_isobj(v) || !cb_isstr(v)) { v = cb_to_str(R, v); if (v == CB_EMPTY) return v; } TXT(v, s, n); q = co_pinta(D, cx, 50 + tr, 0, 0, s, n); if (q == q) vals(o)[k] = color_dicho(q); return CB_UNDEF; }
    case V_ALFA: q = num(v); if (q >= 0 && q <= 1) { co_pinta(D, cx, 54, &q, 1, "", 0); L[k] = cb_num(q); } return CB_UNDEF;
    case V_ANCHO: case V_PICO: q = num(v); if (q > 0 && q < 1e9) { co_pinta(D, cx, k == V_ANCHO ? 56 : 59, &q, 1, "", 0); vals(o)[k] = cb_num(q); } return CB_UNDEF;
    case V_DESF: case V_SBLUR: case V_SX: case V_SY: q = num(v); if (q - q == 0 && !(k == V_SBLUR && q < 0)) { co_pinta(D, cx, k == V_DESF ? 61 : k == V_SBLUR ? 63 : k == V_SX ? 64 : 65, &q, 1, "", 0); vals(o)[k] = cb_num(q); } return CB_UNDEF;
    case V_SUAVE: q = cb_truthy(v); co_pinta(D, cx, 69, &q, 1, "", 0); L[k] = cb_bool((int)q); return CB_UNDEF;
    case V_CAL: L[k] = v; return CB_UNDEF; }
    TXT(v, s, n); int op = 0; q = -1;
    switch (k) {
    case V_MODO: op = 55; break; case V_SCOL: { q = co_pinta(D, cx, 62, 0, 0, s, n); if (q == q) vals(o)[k] = color_dicho(q); return CB_UNDEF; }
    case V_PUNTA: q = !strcmp(s, "butt") ? 0 : !strcmp(s, "round") ? 1 : !strcmp(s, "square") ? 2 : -1; op = 57; if (q < 0) return CB_UNDEF; break;
    case V_JUNTA: q = !strcmp(s, "miter") ? 0 : !strcmp(s, "round") ? 1 : !strcmp(s, "bevel") ? 2 : -1; op = 58; if (q < 0) return CB_UNDEF; break;
    case V_FONT: op = 66; break; case V_FILTRO: op = 70; break; case V_SEP: op = 71; break;
    case V_ALIN: q = !strcmp(s, "left") || !strcmp(s, "start") ? 0 : !strcmp(s, "center") ? 1 : !strcmp(s, "right") || !strcmp(s, "end") ? 2 : -1; op = 67; if (q < 0) return CB_UNDEF; break;
    case V_BASE: { static const char *B[] = { "alphabetic", "top", "hanging", "middle", "ideographic", "bottom" }; for (int i = 0; i < 6; i++) if (!strcmp(s, B[i])) q = i; op = 68; if (q < 0) return CB_UNDEF; break; }
    default: vals(o)[k] = v; return CB_UNDEF; }
    double r = co_pinta(D, cx, op, &q, q >= 0, s, n); if (r == r) vals(o)[k] = cb_isstr(v) ? v : cb_mkstr(R, s); return CB_UNDEF; }
F(x_rayas) { CTX; if (!cb_isobj(ARG(0))) return CB_UNDEF; u32 n; cbv *e; if (cb_array_like(R, a[0], &n, &e) == CB_EMPTY) return CB_EMPTY; double q[64]; if (n > 32) n = 32; for (u32 i = 0; i < n; i++) { q[i] = num(e[i]); if (!(q[i] >= 0 && q[i] < 1e9)) return CB_UNDEF; } if (n & 1) { for (u32 i = 0; i < n; i++) q[n + i] = q[i]; n *= 2; } co_pinta(D, cx, 60, q, n, "", 0); cb_obj *l = cb_new_array(R, 0); vals(o)[V_RAYAS] = cb_objv(l); for (u32 i = 0; i < n; i++) cb_arr_push(R, l, cb_num(q[i])); return CB_UNDEF; }
/* un Path2D (app.js) lleva en _o sus ordenes: numero de orden, cuantos numeros y los numeros; las de texto, el texto */
static int repite(u32 cx, cbv p) { cbv l = cb_getp(JS, p, "_o"); if (!cb_isobj(l)) return 0; cb_obj *L = cb_o(l); for (u32 i = 0; i + 1 < L->n1;) { u32 op = (u32)cb_d(L->e[i]); if (cb_isstr(L->e[i + 1])) { long n; char *s = ap_txt(L->e[i + 1], &n); double m[6] = { 1, 0, 0, 1, 0, 0 }; if (i + 2 < L->n1 && cb_isobj(L->e[i + 2])) for (int k = 0; k < 6; k++) m[k] = cb_d(cb_o(L->e[i + 2])->e[k]); co_pinta(D, cx, op, m, 6, s, n); i += 3; continue; } u32 k = (u32)cb_d(L->e[i + 1]); double q[10]; for (u32 j = 0; j < k && j < 10; j++) q[j] = cb_d(L->e[i + 2 + j]); co_pinta(D, cx, op, q, k, "", 0); i += 2 + k; } return 1; }
F(x_camino) { CTX; int i = 0, con = cb_isobj(ARG(0)); if (con) { co_pinta(D, cx, 22, 0, 0, "", 0); co_pinta(D, cx, 10, 0, 0, "", 0); repite(cx, a[0]); i = 1; } double q[3]; int k = 0; if (fn->n1 >= 36) { q[0] = num(ARG(i)); q[1] = num(ARG(i + 1)); i += 2; k = 2; } if (fn->n1 != 31 && fn->n1 != 37) q[k++] = igual(ARG(i), "evenodd");
    if (fn->n1 == 30 && es_degr(vals(o)[V_REL])) aplica_degr(cx, vals(o)[V_REL], 0); if (fn->n1 == 31 && es_degr(vals(o)[V_TRA])) aplica_degr(cx, vals(o)[V_TRA], 1);
    double r = co_pinta(D, cx, fn->n1, q, k, "", 0); if (con) co_pinta(D, cx, 23, 0, 0, "", 0); return fn->n1 >= 36 ? cb_bool(r != 0) : CB_UNDEF; }
F(x_texto) { CTX; TXT(ARG(0), s, n); double q[3] = { num(ARG(1)), num(ARG(2)) }; int k = 2; if (argc > 3 && !cb_isundef(a[3])) q[k++] = num(a[3]); if (q[0] != q[0] || q[1] != q[1]) return CB_UNDEF; co_pinta(D, cx, fn->n1, q, k, s, n); return CB_UNDEF; }
F(x_mide) { CTX; TXT(ARG(0), s, n); double q = 0, w = co_pinta(D, cx, 82, &q, 1, s, n); cbv v = host(P_med, H_MED, cx); cb_o(v)->v1 = ARG(0); cb_o(v)->v2 = t; cb_defp(R, cb_o(v), "width", cb_num(w), PF_E | PF_C); return v; }
F(m_medida) { if (!cb_isobj(t) || cb_o(t)->n1 != H_MED) return CB_UNDEF; TXT(cb_o(t)->v1, s, n); double q = fn->n1; return cb_num(co_pinta(D, (u32)(u64)cb_o(t)->p1, 82, &q, 1, s, n)); }
F(x_imagen) { CTX; cbv im = ARG(0); if (!cb_isobj(im)) return cb_throw(R, 1, "Failed to execute 'drawImage' on 'CanvasRenderingContext2D': The provided value is not of type '(CanvasImageSource)'."); u32 m = mapa_de(im); int w, h; if (!m || co_mapa_mide(D, m, &w, &h) != 1 || !w || !h) return CB_UNDEF; double v[8], q[9]; int k = argc - 1; if (k > 8) k = 8; for (int i = 0; i < k; i++) { v[i] = num(a[i + 1]); if (!(v[i] - v[i] == 0)) return CB_UNDEF; }
    q[0] = m; if (k >= 8) for (int i = 0; i < 8; i++) q[i + 1] = v[i]; else { q[1] = q[2] = 0; q[3] = w; q[4] = h; q[5] = v[0]; q[6] = v[1]; double pw = w, ph = h; if (k < 4) { cbv nw = ap_id(im) ? cb_getp(R, im, "_dw") : CB_UNDEF; if (cb_isnum(nw)) { pw = cb_d(nw); ph = cb_d(cb_getp(R, im, "_dh")); } } q[7] = k >= 4 ? v[2] : pw; q[8] = k >= 4 ? v[3] : ph; if (k < 2) return cb_throw(R, 1, "Failed to execute 'drawImage' on 'CanvasRenderingContext2D': 3 arguments required."); } co_pinta(D, cx, 90, q, 9, "", 0); return CB_UNDEF; }
F(z_lee_puntos) { u32 m = (u32)num(ARG(0)); int x = (int)num(ARG(1)), y = (int)num(ARG(2)), w = (int)num(ARG(3)), h = (int)num(ARG(4)); if (w <= 0 || h <= 0 || (double)w * h > 1e8) return cb_throw(R, 2, "Failed to execute 'getImageData' on 'CanvasRenderingContext2D': The source width is 0."); u8 *p; cbv v = cb_bytes_new(R, 2, (u64)w * h * 4, &p); if (v != CB_EMPTY) co_lee_puntos(D, m, x, y, w, h, p); return v; }
F(z_pon_puntos) { u64 n; u8 *p = cb_bytes(ARG(1), &n); if (!p) return CB_UNDEF; int q[8]; for (int i = 0; i < 8; i++) q[i] = (int)num(ARG(i + 2)); if ((u64)q[2] * q[3] * 4 > n) return CB_UNDEF; int parte[4] = { q[4], q[5], q[6], q[7] }; co_pon_puntos(D, (u32)num(a[0]), q[0], q[1], q[2], q[3], parte, p, n); return CB_UNDEF; }
F(x_matriz) { CTX; double m[6]; co_matriz(D, cx, m); cb_obj *l = cb_new_array(R, 0); for (int i = 0; i < 6; i++) cb_arr_push(R, l, cb_num(m[i])); return cb_objv(l); }

/* ---- lo que app.js usa por dentro (objeto Z) ---- */
F(z_lienzo) { return cb_num(co_lienzo(D, (int)num(ARG(0)), (int)num(ARG(1)))); }
F(z_lienzo_mide) { co_lienzo_mide(D, (u32)num(ARG(0)), (int)num(ARG(1)), (int)num(ARG(2))); return CB_UNDEF; }
F(z_mapa) { nid i = ap_id(ARG(0)); if (!i) return cb_num(0); if (argc > 1) co_pon_mapa(D, i, (u32)num(a[1])); return cb_num(co_mapa(D, i)); }
F(z_mapa_mide) { int w = 0, h = 0; int e = co_mapa_mide(D, (u32)num(ARG(0)), &w, &h); cb_obj *l = cb_new_array(R, 0); cb_arr_push(R, l, cb_num(w)); cb_arr_push(R, l, cb_num(h)); cb_arr_push(R, l, cb_num(e)); return cb_objv(l); }
/* un lienzo que no es de ningun <canvas> (OffscreenCanvas, createImageBitmap): el objeto que da guarda() lo suelta cuando se va */
static cb_obj **GM; static u32 ngm, capgm;
F(z_guarda) { cbv v = host(CB_UNDEF, H_MAPA, (u64)num(ARG(0))); if (ngm == capgm) { capgm = capgm * 2 + 64; GM = realloc(GM, capgm * sizeof *GM); } GM[ngm++] = cb_o(v); return v; }
F(z_guarda_son) { cbv v = z_guarda(R, t, argc, a, fn); cb_o(v)->n1 = H_SON; cb_o(v)->n2 = (u32)num(ARG(1)); return v; }
F(z_son) { return son_js(R, argc, a); }
F(z_suelta_mapa) { cbv v = ARG(0); if (cb_isobj(v) && cb_o(v)->n1 == H_MAPA) { co_suelta_mapa(D, (u32)(u64)cb_o(v)->p1); cb_o(v)->p1 = 0; } return CB_UNDEF; }
static void limpia_mapas(void) { u32 k = 0; for (u32 i = 0; i < ngm; i++) if (cb_marcado(GM[i])) GM[k++] = GM[i]; else if (GM[i]->n1 == H_SON) son_olvida(GM[i]->n2, (u32)(u64)GM[i]->p1); else co_suelta_mapa(D, (u32)(u64)GM[i]->p1); ngm = k; }
F(z_imagen_de) { TXT(ARG(0), s, n); return cb_num(co_imagen_de(D, s, n)); }
F(z_pide_imagen) { u32 m = co_pide_imagen(D); if (!m) return CB_NULL; cb_obj *l = cb_new_array(R, 0); cb_arr_push(R, l, cb_num(m)); cb_arr_push(R, l, dicho()); return cb_objv(l); }
F(z_pide_letra) { return co_pide_letra(D) ? dicho() : CB_NULL; }
static int parece_svg(const u8 *b, u64 n) { u64 i = 0; if (n > 3 && b[0] == 0xEF) i = 3; while (i < n && b[i] <= ' ') i++; if (i + 5 > n || b[i] != '<') return 0; for (u64 k = i; k + 4 < n && k < i + 2000; k++) if (b[k] == '<' && b[k + 1] == 's' && b[k + 2] == 'v' && b[k + 3] == 'g') return 1; return 0; }
F(z_descifra) { /* mapa (0: uno nuevo) y los bytes de una imagen: el mapa, o 0 si no se entiende */
    u32 m = (u32)num(ARG(0)); u64 n; u8 *b = cb_bytes(ARG(1), &n); if (!m) m = co_lienzo(D, 0, 0);
    if (b && parece_svg(b, n)) { co_pon_dibujo(D, m, (const char *)b, n); return cb_num(m); }
    u32 *px = 0; int w = 0, h = 0; int e = b ? pl_imagen(b, (long)n, &px, &w, &h) : -1; if (e || !px) { free(px); co_pon_imagen(D, m, 0, 0, 0, 0); return cb_num(0); } co_pon_imagen(D, m, w, h, px, 0); free(px); return cb_num(m); }
F(z_codifica) { u32 m = (u32)num(ARG(0)); int w, h; if (co_mapa_mide(D, m, &w, &h) != 1 || !w || !h) return CB_NULL; u32 *px = malloc((u64)w * h * 4); co_puntos(D, m, px); int jpg = (int)num(ARG(1)); if (jpg) for (long i = 0; i < (long)w * h; i++) { u32 c = px[i], al = c >> 24; if (al != 255) px[i] = 0xFF000000 | ((c >> 16 & 255) * al / 255) << 16 | ((c >> 8 & 255) * al / 255) << 8 | (c & 255) * al / 255; } u8 *q = 0; long n = 0; int e = pl_codifica(px, w, h, jpg, &q, &n); free(px); if (e) { free(q); return CB_NULL; } u8 *p; cbv v = cb_bytes_new(R, -1, n, &p); if (v != CB_EMPTY) memcpy(p, q, n); free(q); return v; }
F(z_pon_letra) { TXT(ARG(0), s, n); u64 m; u8 *b = cb_bytes(ARG(3), &m); return cb_bool(b && co_letra(D, s, n, (int)num(ARG(1)), cb_truthy(ARG(2)), 1, b, m)); }
F(z_hoja) { TXT(ARG(1), s, n); co_hoja(D, ap_id(ARG(0)), s, n); return CB_UNDEF; }
F(z_en) { return ap_nodo(co_en(D, fl(ARG(0)), fl(ARG(1)))); }
F(z_doc) { return ap_nodo(fn->n1 ? co_cuerpo(D) : co_doc(D)); }
F(z_nodo) { nid i = ap_id(ARG(0)); float x = fl(ARG(1)), y = fl(ARG(2)); int k = argc > 1 ? (int)x : 0;
    switch (fn->n1) {
    case 0: co_encima(D, i); return CB_UNDEF; case 1: co_pulsado(D, i); return CB_UNDEF; case 2: co_foco(D, i, cb_truthy(ARG(1))); return CB_UNDEF;
    case 3: return cb_bool(i && co_enfocable(D, i)); case 4: return ap_nodo(co_sigue_foco(D, i, cb_truthy(ARG(1)))); case 5: return cb_num(co_cursor(D, i));
    case 6: return cb_bool(i && co_desactivado(D, i)); case 7: return cb_bool(i && co_editable(D, i)); case 8: return cb_bool(i && co_se_escribe(D, i)); case 9: return cb_bool(i && co_valido(D, i));
    case 10: co_campo_raton(D, i, x, y, (u32)num(ARG(3)), cb_truthy(ARG(4))); return CB_UNDEF;
    case 11: { TXT(ARG(2), s, n); return cb_num(co_campo_tecla(D, i, (u32)k, s, n)); } case 12: { TXT(ARG(1), s, n); return cb_bool(co_campo_mete(D, i, s, n)); }
    case 13: co_campo_elige(D, i, k, (int)y); return CB_UNDEF; case 14: { int b, q = co_campo_sitios(D, i, &b); cb_obj *l = cb_new_array(R, 0); cb_arr_push(R, l, cb_num(q)); cb_arr_push(R, l, cb_num(b)); return cb_objv(l); }
    case 15: co_campo_elegido(D, i); return dicho(); case 16: return cb_bool(co_barra(D, i, x)); case 17: return cb_bool(co_pasos(D, i, x));
    case 18: { int hoy[5]; for (int j = 0; j < 5; j++) hoy[j] = (int)num(ARG(j + 1)); return cb_bool(co_abre_flota(D, i, hoy)); }
    case 19: { nid e = co_opciones(D, i); cbv l = lista(1); cb_obj *o = cb_new_array(R, 0); cb_arr_push(R, o, ap_nodo(e)); cb_arr_push(R, o, l); return cb_objv(o); }
    case 20: co_elige(D, i, ap_id(ARG(1))); return CB_UNDEF; case 21: co_ensena(D, i, k, cb_truthy(ARG(2))); return CB_UNDEF; case 22: return cb_bool(co_rueda(D, i, x, y)); case 23: co_desplaza(D, i, x, y, cb_truthy(ARG(3))); return CB_UNDEF;
    case 24: return cb_num(co_est(D, i)); case 25: co_pon_est(D, i, (u32)num(ARG(1)), cb_truthy(ARG(2))); return CB_UNDEF; case 26: carga(i, cb_truthy(ARG(1))); return CB_UNDEF; case 27: return ap_nodo(co_cima(D, i));
    case 28: { float r[4]; co_bbox(D, i, r); return rect(r[0], r[1], r[2], r[3]); } case 29: return cb_num(co_largo(D, i)); case 30: { float r[2]; co_punto(D, i, x, r); cb_obj *o = cb_new_obj(R, R->ObjectP); cb_defp(R, o, "x", cb_num(r[0]), PF_WEC); cb_defp(R, o, "y", cb_num(r[1]), PF_WEC); return cb_objv(o); }
    case 31: { float r[6]; co_matriz_de(D, i, r); cb_obj *l = cb_new_array(R, 0); for (int j = 0; j < 6; j++) cb_arr_push(R, l, cb_num(r[j])); return cb_objv(l); }
    case 32: { TXT(ARG(1), s, n); co_pon_xml(D, i, s, n); return CB_UNDEF; } case 33: { TXT(ARG(1), s, n); co_pon_html(D, i, s, n); return CB_UNDEF; }
    case 34: { TXT(ARG(1), s, n); return ap_nodo(co_crea(D, 1, s, n)); } }
    return CB_UNDEF; }
F(z_flota) { switch (fn->n1) { case 0: return ap_nodo(co_flota(D)); case 1: co_cierra_flota(D); return CB_UNDEF; case 2: return cb_num(co_flota_raton(D, fl(ARG(0)), fl(ARG(1)), (u32)num(ARG(2)), fl(ARG(3)))); default: { TXT(ARG(0), s, n); return cb_num(co_flota_tecla(D, s, n)); } } }
F(z_elige_texto) { co_elige_texto(D, fl(ARG(0)), fl(ARG(1)), (u32)num(ARG(2))); return CB_UNDEF; }
F(z_elegido) { co_elegido(D); return dicho(); }
F(z_sitios) { u32 r[4]; if (!co_sitios(D, r)) return CB_NULL; cb_obj *l = cb_new_array(R, 0); for (int i = 0; i < 4; i++) cb_arr_push(R, l, i & 1 ? cb_num(r[i]) : ap_nodo(r[i])); return cb_objv(l); }
F(z_pon_sitios) { co_pon_sitios(D, ap_id(ARG(0)), (u32)num(ARG(1)), ap_id(ARG(2)), (u32)num(ARG(3))); return CB_UNDEF; }
F(z_medio) { TXT(ARG(0), s, n); return cb_bool(co_cumple_medio(D, s, n)); }
F(z_vale_css) { TXT(ARG(0), s, n); if (argc < 2) return cb_bool(co_vale_sel(D, s, n)); TXT(a[1], v, m); return cb_bool(co_vale_css(D, s, n, v, m)); }
F(z_ventana) { float w, h; co_ventana(D, &w, &h); return cb_num(fn->n1 ? h : w); }
F(z_observa) { observa = cb_truthy(ARG(0)); return CB_UNDEF; }
F(z_ahora) { return cb_num(pl_ahora()); }
F(z_corre) { TXT(ARG(0), s, n); char *c = malloc(n + 1); memcpy(c, s, n + 1); TXT(ARG(1), q, m); (void)m; char nom[2048]; strncpy0(nom, q, 2048); int e = ap_corre(c, n, nom, cb_truthy(ARG(2))); free(c); return cb_bool(!e); }
F(z_funcion) { /* el codigo de un atributo onclick="..." como funcion de event */ TXT(ARG(0), s, n); long m = n + 64; char *c = malloc(m); int k = snprintf(c, m, "(function(event){%s\n})", s); cbv v; int e = cb_eval(R, c, k, "atributo", &v, 0); free(c); if (e) { ap_error("atributo"); return CB_NULL; } return v; }
F(z_error) { R->exc = ARG(0); R->has_exc = 1; ap_error("suceso"); return CB_UNDEF; }
F(z_dice) { TXT(ARG(1), s, n); pl_dice((int)num(ARG(0)), s, n); return CB_UNDEF; }
F(z_muestra) { static char b[8192]; cbh_show(R, ARG(0), b, sizeof b); return cb_mkstr(R, b); }
F(z_sis) { TXT(ARG(0), s, n); (void)n; char q[40]; strncpy0(q, s, 40); return pl_sis(R, q, argc - 1, a + 1); }
/* texto y bytes */
F(z_a_utf8) { TXT(ARG(0), s, n); u8 *p; cbv v = cb_bytes_new(R, 1, n, &p); if (v != CB_EMPTY) memcpy(p, s, n); return v; }
F(z_de_utf8) { u64 n; u8 *b = cb_bytes(ARG(0), &n); if (!b) return cb_mkstr(R, ""); int modo = (int)num(ARG(1));   /* 0 UTF-8, 1 un byte por letra, 2 UTF-16 */
    if (modo == 0) return js((char *)b, n); cb_str *s = cb_str_new((u32)(modo == 2 ? n / 2 : n)); static const u16 W1252[32] = { 0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039, 0x152, 0x8D, 0x17D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x2DC, 0x2122, 0x161, 0x203A, 0x153, 0x9D, 0x17E, 0x178 }; for (u32 i = 0; i < s->len; i++) s->c[i] = modo == 2 ? (u16)(b[i * 2] | b[i * 2 + 1] << 8) : modo == 3 && b[i] >= 0x80 && b[i] < 0xA0 ? W1252[b[i] - 0x80] : b[i]; return cb_strv(s); }
static const char B64[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
F(z_a_b64) { u64 n; u8 *b = cb_bytes(ARG(0), &n); if (!b) return cb_mkstr(R, ""); cb_str *s = cb_str_new((u32)((n + 2) / 3 * 4)); u32 k = 0; for (u64 i = 0; i < n; i += 3) { u32 v = b[i] << 16 | (i + 1 < n ? b[i + 1] << 8 : 0) | (i + 2 < n ? b[i + 2] : 0); s->c[k++] = B64[v >> 18]; s->c[k++] = B64[v >> 12 & 63]; s->c[k++] = i + 1 < n ? B64[v >> 6 & 63] : '='; s->c[k++] = i + 2 < n ? B64[v & 63] : '='; } s->ascii = 1; return cb_strv(s); }
F(z_de_b64) { cbv q = ARG(0); if (!cb_isstr(q)) { q = cb_to_str(R, q); if (q == CB_EMPTY) return q; } cb_str *s = cb_flat(cb_s(q)); u32 ini = argc > 1 ? (u32)num(a[1]) : 0; u8 *p; u64 m = 0; cbv v = cb_bytes_new(R, 1, (u64)(s->len - ini) * 3 / 4 + 3, &p); if (v == CB_EMPTY) return v; u32 ac = 0, nb = 0;
    for (u32 i = ini; i < s->len; i++) { u32 c = s->c[i]; int d = c >= 'A' && c <= 'Z' ? (int)c - 'A' : c >= 'a' && c <= 'z' ? (int)c - 'a' + 26 : c >= '0' && c <= '9' ? (int)c - '0' + 52 : c == '+' || c == '-' ? 62 : c == '/' || c == '_' ? 63 : -1; if (d < 0) { if (c == '=' || c <= ' ') continue; if (argc > 2) return CB_NULL; continue; } ac = ac << 6 | (u32)d; nb += 6; if (nb >= 8) { nb -= 8; p[m++] = (u8)(ac >> nb); } } cb_o(v)->n2 = (u32)m; cb_o(cb_o(v)->v1)->n1 = (u32)m; return v; }
F(z_azar) { u64 n; u8 *b = cb_bytes(ARG(0), &n); if (!b) return cb_throw(R, 1, "Failed to execute 'getRandomValues' on 'Crypto': parameter 1 is not of type 'ArrayBufferView'.");
#ifdef CB_HOST
    for (u64 i = 0; i < n; i++) b[i] = (u8)(rand() >> 7);
#else
    for (u64 i = 0; i < n; i += 4096) sc5(131, (long)(b + i), (long)(n - i > 4096 ? 4096 : n - i), 0, 0, 0);
#endif
    return a[0]; }
/* ---- temporizadores: en una lista por orden de alta, cada uno [numero, cuando, cada cuanto, funcion, argumentos] ---- */
static int nt; static double prox = -1;
F(z_tempo) { cbv f = ARG(0); if (cb_isstr(f)) { TXT(f, s, n); char *c = malloc(n + 64); int k = snprintf(c, n + 64, "(function(){%s\n})", s); int e = cb_eval(R, c, k, "setTimeout", &f, 0); free(c); if (e) return CB_EMPTY; } if (!cb_isfunc(f)) return cb_num(++nt);
    double ms = argc > 1 ? num(a[1]) : 0; if (R->has_exc) return CB_EMPTY; if (!(ms > 0)) ms = 0; if (ms > 2147483647.0) ms = 0; double cada = fn->n1 ? (ms < 4 ? 4 : ms) : 0, cu = pl_ahora() + ms; cb_obj *T = cb_o(tempo), *r = 0; if (argc > 2) { r = cb_new_array(R, 0); for (int i = 2; i < argc; i++) cb_arr_push(R, r, a[i]); }
    cb_arr_push(R, T, cb_num(++nt)); cb_arr_push(R, T, cb_num(cu)); cb_arr_push(R, T, cb_num(cada)); cb_arr_push(R, T, f); cb_arr_push(R, T, r ? cb_objv(r) : CB_UNDEF); if (prox < 0 || cu < prox) prox = cu; return cb_num(nt); }
F(z_sin_tempo) { if (!argc || cb_isnullish(a[0])) return CB_UNDEF; double id = num(a[0]); cb_obj *T = cb_o(tempo); for (u32 i = 0; i + 4 < T->n1; i += 5) if (cb_d(T->e[i]) == id) { T->e[i] = cb_num(-1); T->e[i + 3] = T->e[i + 4] = CB_UNDEF; break; } return CB_UNDEF; }
cbv cb_unhandled_take(cb_rt *R);
static void promesas(void) {
    cb_run_jobs(JS); cbv u = cb_unhandled_take(JS); if (!cb_isobj(u)) return; cb_obj *L = cb_o(u);
    for (u32 i = 0; i < L->n1; i++) { cbv q[2] = { cb_o(L->e[i])->v1, L->e[i] }; cbv r = ap_llama("rechazo", 2, q); if (r != CB_TRUE) { JS->exc = q[0]; JS->has_exc = 1; ap_error("promesa"); } } }
double ap_paso(void) {
    cb_obj *T = cb_o(tempo); double ini = pl_ahora(), t = ini; promesas();
    if (prox >= 0 && prox <= t) {
        for (int v = 0; v < 400; v++) {
            long m = -1; for (u32 i = 0; i + 4 < T->n1; i += 5) if (cb_d(T->e[i]) > 0 && cb_d(T->e[i + 1]) <= ini && (m < 0 || cb_d(T->e[i + 1]) < cb_d(T->e[m + 1]))) m = i;
            if (m < 0 || (v && pl_ahora() - ini > 12)) break;
            cbv f = T->e[m + 3], r = T->e[m + 4]; if (cb_d(T->e[m + 2]) > 0) T->e[m + 1] = cb_num(pl_ahora() + cb_d(T->e[m + 2])); else { T->e[m] = cb_num(-1); T->e[m + 3] = T->e[m + 4] = CB_UNDEF; }
            if (cb_call_v(JS, f, cb_objv(JS->global), cb_isobj(r) ? (int)cb_o(r)->n1 : 0, cb_isobj(r) ? cb_o(r)->e : 0) == CB_EMPTY) ap_error("setTimeout"); promesas(); }
        u32 k = 0; for (u32 i = 0; i + 4 < T->n1; i += 5) if (cb_d(T->e[i]) > 0) { if (k != i) for (int j = 0; j < 5; j++) T->e[k + j] = T->e[i + j]; k += 5; } for (u32 i = k; i < T->n1; i++) T->e[i] = CB_UNDEF; T->n1 = k; }
    prox = -1; for (u32 i = 0; i + 4 < T->n1; i += 5) if (cb_d(T->e[i]) > 0 && (prox < 0 || cb_d(T->e[i + 1]) < prox)) prox = cb_d(T->e[i + 1]);
    if (prox < 0) return -1; t = prox - pl_ahora(); return t < 0 ? 0 : t; }

/* ---- arranque ---- */
void ap_error(const char *donde) {
    static char b[4096]; static int dentro; cbv e = JS->has_exc ? JS->exc : CB_UNDEF; JS->has_exc = 0; ap_errores++;
    if (!dentro && cb_isobj(ganchos)) { dentro = 1; cbv q[2] = { e, cb_mkstr(JS, donde) }; cbv f = cb_getp(JS, ganchos, "error"), r = cb_isfunc(f) ? cb_call_v(JS, f, CB_UNDEF, 2, q) : CB_UNDEF; dentro = 0; if (r == CB_TRUE) return; if (r == CB_EMPTY) JS->has_exc = 0; }
    JS->exc = e; JS->has_exc = 1; cbh_exc_text(JS, b, sizeof b); pl_dice(2, b, (long)strlen(b)); }
cbv ap_llama(const char *que, int argc, cbv *a) { if (!cb_isobj(ganchos)) return CB_UNDEF; cbv f = cb_getp(JS, ganchos, que); if (!cb_isfunc(f)) return CB_UNDEF; int habia = JS->has_exc; cbv ex = JS->exc; JS->has_exc = 0; cbv r = cb_call_v(JS, f, CB_UNDEF, argc, a); if (r == CB_EMPTY) { ap_error(que); r = CB_UNDEF; } if (habia) { JS->has_exc = 1; JS->exc = ex; } return r; }
int ap_corre(const char *src, long n, const char *nombre, int modulo) { cbv v; if (cb_eval(JS, src, n, nombre, &v, modulo)) { ap_error(nombre); promesas(); return -1; } promesas(); return 0; }
/* import: app.js busca el texto ([direccion, bytes]) y aqui se corre una sola vez */
static cbv importa(cb_rt *R, const char *spec, const char *base) {
    cbv f = cb_getp(R, ganchos, "modulo"), q[2] = { cb_mkstr(R, spec), cb_mkstr(R, base) }; if (!cb_isfunc(f)) return cb_throw(R, 1, "import no disponible"); cbv r = cb_call_v(R, f, CB_UNDEF, 2, q); if (r == CB_EMPTY) return r;
    if (cb_isobj(r) && cb_isfunc(cb_getp(R, r, "then"))) return r;   /* un import() de la red: ya se correra cuando llegue */
    cbv u = cb_get(R, r, cb_key(R, cb_num(0))), b = cb_get(R, r, cb_key(R, cb_num(1))); if (!cb_isobj(modulos)) modulos = cb_objv(cb_new_obj(R, 0)); cbv k = cb_key(R, u); if (cb_has(R, modulos, k)) { cbv v = cb_get(R, modulos, k), x; return cb_promise_state(R, v, &x) == 2 ? cb_throwv(R, x) : v; }
    u64 n; u8 *p = cb_bytes(b, &n); if (!p) return cb_throw(R, 1, "Failed to fetch dynamically imported module"); cbv ex = cb_objv(cb_new_obj(R, 0)); cb_set(R, modulos, k, ex);
    char *c = malloc(n + 1); memcpy(c, p, n); c[n] = 0; long m; char *nom = ap_txt(u, &m); cbv antes = R->exports, v; R->exports = ex; int e = cb_eval(R, c, (long)n, nom, &v, 1); R->exports = antes; free(c); if (e) return CB_EMPTY;
    cbv x; int st = cb_promise_state(R, v, &x); if (st == 2) { cb_set(R, modulos, k, v); return cb_throwv(R, x); } R->espera = st ? CB_UNDEF : v; return ex; }   /* uno que ha fallado falla igual cada vez que se le pide */
F(z_modulo) { TXT(ARG(0), s, n); (void)n; char *u = strdup(s); cbv v = importa(R, u, u); free(u); if (v == CB_EMPTY) return v; if (cb_isobj(R->espera)) { cbv q[2] = { R->espera, v }; R->espera = CB_UNDEF; v = cb_call_v(R, cb_getp(R, ganchos, "tras"), CB_UNDEF, 2, q); } if (v != CB_EMPTY) promesas(); return v; }
static cbv falta(cb_rt *R, cbv nombre) { (void)R; if (!cb_isstr(nombre) || !D) return CB_EMPTY; long n; char *s = ap_txt(nombre, &n); nid i = co_con_id(D, s, n); return i ? ap_nodo(i) : CB_EMPTY; }   /* window.algo, por el id de un elemento */
typedef struct { const char *n; cb_native f, g; int m, k; } tabla;   /* g != 0: propiedad (f leer, g poner; g == NADA: solo leer); m, el numero que la distingue; k, un segundo numero */
#define NADA ((cb_native)1)
static void pon(cbv proto, const tabla *T) { if (!cb_isobj(proto)) return; cb_obj *o = cb_o(proto); for (; T->n; T++) { cbv f = cb_new_native(JS, T->n, T->f, T->g ? 0 : 1); cb_o(f)->fk |= 64; cb_o(f)->n1 = (u32)T->m; cb_o(f)->n2 = (u32)T->k; if (!T->g) { cb_define(JS, o, cb_atom(JS, T->n), f, PF_W | PF_C); continue; } cbv s = CB_UNDEF; if (T->g != NADA) { s = cb_new_native(JS, T->n, T->g, 1); cb_o(s)->n1 = (u32)T->m; cb_o(s)->n2 = (u32)T->k; } cb_define_acc(JS, o, cb_atom(JS, T->n), f, s, PF_E | PF_C); } }
static const tabla NODO[] = { { "parentNode", n_ve, NADA, 0 }, { "firstChild", n_ve, NADA, 1 }, { "lastChild", n_ve, NADA, 2 }, { "nextSibling", n_ve, NADA, 3 }, { "previousSibling", n_ve, NADA, 4 }, { "parentElement", n_ve, NADA, 9 }, { "nodeType", n_tipo, NADA }, { "nodeName", n_nombre, NADA }, { "childNodes", n_hijos, NADA, 0 }, { "textContent", n_texto, n_pon_texto }, { "nodeValue", n_texto, n_pon_texto, 1 }, { "isConnected", n_conectado, NADA },
    { "appendChild", n_anade }, { "insertBefore", n_antes_de }, { "removeChild", n_saca }, { "contains", n_contiene }, { "cloneNode", n_copia }, { "compareDocumentPosition", n_compara }, { 0 } };
static const tabla PADRE[] = { { "children", n_hijos, NADA, 1 }, { "firstElementChild", n_ve, NADA, 5 }, { "lastElementChild", n_ve, NADA, 6 }, { "childElementCount", n_cuantos, NADA }, { "querySelector", n_busca, 0, 1 }, { "querySelectorAll", n_busca, 0, 0 }, { "append", n_varios, 0, 0 }, { "prepend", n_varios, 0, 1 }, { "replaceChildren", n_varios, 0, 5 }, { 0 } };
static const tabla HIJO[] = { { "remove", n_vete }, { "before", n_varios, 0, 2 }, { "after", n_varios, 0, 3 }, { "replaceWith", n_varios, 0, 4 }, { "nextElementSibling", n_ve, NADA, 7 }, { "previousElementSibling", n_ve, NADA, 8 }, { 0 } };
static const tabla ELEM[] = { { "tagName", n_nombre, NADA, 1 }, { "localName", n_nombre, NADA, 2 }, { "innerHTML", n_html, n_pon_html }, { "_fuera", n_html, NADA, 1 }, { "getAttribute", n_atributo }, { "setAttribute", n_pon_atributo }, { "removeAttribute", n_quita_atributo }, { "hasAttribute", n_hay_atributo }, { "toggleAttribute", n_cambia_atributo }, { "getAttributeNames", n_atributos }, { "matches", n_cumple, 0, 0 }, { "webkitMatchesSelector", n_cumple, 0, 0 }, { "closest", n_cumple, 0, 1 }, { "classList", n_clases, NADA }, { "getBoundingClientRect", n_rect }, { "getClientRects", n_rects },
    { "clientLeft", n_medida, NADA, 4 }, { "clientTop", n_medida, NADA, 5 }, { "clientWidth", n_medida, NADA, 6 }, { "clientHeight", n_medida, NADA, 7 }, { "scrollLeft", n_medida, n_pon_medida, 8 }, { "scrollTop", n_medida, n_pon_medida, 9 }, { "scrollWidth", n_medida, NADA, 10 }, { "scrollHeight", n_medida, NADA, 11 }, { "style", n_estilo, NADA }, { 0 } };
static const tabla HTMLE[] = { { "offsetLeft", n_medida, NADA, 0 }, { "offsetTop", n_medida, NADA, 1 }, { "offsetWidth", n_medida, NADA, 2 }, { "offsetHeight", n_medida, NADA, 3 }, { "offsetParent", n_padre_colocado, NADA }, { "innerText", n_visible, n_pon_texto }, { "outerText", n_visible, NADA }, { 0 } };
static const tabla CAMPO[] = { { "value", n_valor, n_pon_valor }, { 0 } };
static const tabla CASILLA[] = { { "checked", n_est, n_pon_est, 8 }, { "indeterminate", n_est, n_pon_est, 128 }, { 0 } };
static const tabla DOCU[] = { { "getElementById", d_con_id }, { "createElement", d_crea, 0, 0 }, { "createTextNode", d_crea, 0, 3 }, { "createComment", d_crea, 0, 8 }, { "createDocumentFragment", d_trozo }, { 0 } };
static const tabla CLASES[] = { { "contains", c_clase, 0, 0 }, { "add", c_clase, 0, 1 }, { "remove", c_clase, 0, 2 }, { "toggle", c_clase, 0, 3 }, { "replace", c_cambia }, { "_lista", c_lista }, { 0 } };
static const tabla ESTILO[] = { { "getPropertyValue", e_lee }, { "setProperty", e_pon }, { "removeProperty", e_quita }, { "cssText", e_texto, e_pon_texto }, { 0 } };
#define O(op, max) ((op) | (max) << 8)
static const tabla LIENZO[] = { { "save", x_guarda }, { "restore", x_recupera }, { "_reinicia", x_reinicia }, { "scale", x_num, 0, O(2, 2), 2 }, { "rotate", x_num, 0, O(3, 1), 1 }, { "translate", x_num, 0, O(4, 2), 2 }, { "transform", x_num, 0, O(5, 6), 6 }, { "_setTransform", x_num, 0, O(6, 6), 6 }, { "beginPath", x_num, 0, O(10, 0) }, { "closePath", x_num, 0, O(11, 0) }, { "moveTo", x_num, 0, O(12, 2), 2 }, { "lineTo", x_num, 0, O(13, 2), 2 }, { "quadraticCurveTo", x_num, 0, O(14, 4), 4 }, { "bezierCurveTo", x_num, 0, O(15, 6), 6 }, { "arcTo", x_num, 0, O(16, 5), 5 }, { "rect", x_num, 0, O(17, 4), 4 }, { "arc", x_num, 0, O(18, 6), 5 }, { "ellipse", x_num, 0, O(19, 8), 7 }, { "_roundRect", x_num, 0, O(20, 8), 4 },
    { "fill", x_camino, 0, 30 }, { "stroke", x_camino, 0, 31 }, { "clip", x_camino, 0, 32 }, { "isPointInPath", x_camino, 0, 36 }, { "isPointInStroke", x_camino, 0, 37 }, { "_fillRect", x_num, 0, O(33, 4), 4 }, { "_strokeRect", x_num, 0, O(34, 4), 4 }, { "clearRect", x_num, 0, O(35, 4), 4 }, { "fillText", x_texto, 0, 80 }, { "strokeText", x_texto, 0, 81 }, { "measureText", x_mide }, { "drawImage", x_imagen }, { "createLinearGradient", x_degr, 0, 0 }, { "createRadialGradient", x_degr, 0, 1 }, { "createConicGradient", x_degr, 0, 2 }, { "createPattern", x_trama }, { "setLineDash", x_rayas }, { "_rayas", x_lee, 0, V_RAYAS }, { "_matriz", x_matriz },
    { "fillStyle", x_lee, x_pon, V_REL }, { "strokeStyle", x_lee, x_pon, V_TRA }, { "globalAlpha", x_lee, x_pon, V_ALFA }, { "globalCompositeOperation", x_lee, x_pon, V_MODO }, { "lineWidth", x_lee, x_pon, V_ANCHO }, { "lineCap", x_lee, x_pon, V_PUNTA }, { "lineJoin", x_lee, x_pon, V_JUNTA }, { "miterLimit", x_lee, x_pon, V_PICO }, { "lineDashOffset", x_lee, x_pon, V_DESF }, { "shadowColor", x_lee, x_pon, V_SCOL }, { "shadowBlur", x_lee, x_pon, V_SBLUR }, { "shadowOffsetX", x_lee, x_pon, V_SX }, { "shadowOffsetY", x_lee, x_pon, V_SY }, { "font", x_lee, x_pon, V_FONT }, { "textAlign", x_lee, x_pon, V_ALIN }, { "textBaseline", x_lee, x_pon, V_BASE }, { "imageSmoothingEnabled", x_lee, x_pon, V_SUAVE }, { "imageSmoothingQuality", x_lee, x_pon, V_CAL }, { "filter", x_lee, x_pon, V_FILTRO }, { "letterSpacing", x_lee, x_pon, V_SEP }, { "direction", x_lee, x_pon, V_DIR }, { 0 } };
static const tabla DEGR[] = { { "addColorStop", g_parada }, { "setTransform", g_mueve }, { 0 } };
static const tabla MEDID[] = { { "actualBoundingBoxLeft", m_medida, NADA, 1 }, { "actualBoundingBoxRight", m_medida, NADA, 2 }, { "actualBoundingBoxAscent", m_medida, NADA, 3 }, { "actualBoundingBoxDescent", m_medida, NADA, 4 }, { "fontBoundingBoxAscent", m_medida, NADA, 5 }, { "fontBoundingBoxDescent", m_medida, NADA, 6 }, { 0 } };
static const tabla ZETA[] = { { "refleja", z_refleja }, { "calculado", z_calculado }, { "ctx", z_ctx }, { "lienzo", z_lienzo }, { "lienzoMide", z_lienzo_mide }, { "mapa", z_mapa }, { "mapaMide", z_mapa_mide }, { "sueltaMapa", z_suelta_mapa }, { "guarda", z_guarda }, { "guardaSon", z_guarda_son }, { "son", z_son }, { "imagenDe", z_imagen_de }, { "pideImagen", z_pide_imagen }, { "pideLetra", z_pide_letra }, { "descifra", z_descifra }, { "codifica", z_codifica }, { "letra", z_pon_letra }, { "hoja", z_hoja }, { "leePuntos", z_lee_puntos }, { "ponPuntos", z_pon_puntos }, { "en", z_en }, { "doc", z_doc, 0, 0 }, { "cuerpo", z_doc, 0, 1 },
    { "encima", z_nodo, 0, 0 }, { "pulsado", z_nodo, 0, 1 }, { "foco", z_nodo, 0, 2 }, { "enfocable", z_nodo, 0, 3 }, { "sigueFoco", z_nodo, 0, 4 }, { "cursor", z_nodo, 0, 5 }, { "desactivado", z_nodo, 0, 6 }, { "editable", z_nodo, 0, 7 }, { "seEscribe", z_nodo, 0, 8 }, { "valido", z_nodo, 0, 9 }, { "campoRaton", z_nodo, 0, 10 }, { "campoTecla", z_nodo, 0, 11 }, { "campoMete", z_nodo, 0, 12 }, { "campoElige", z_nodo, 0, 13 }, { "campoSitios", z_nodo, 0, 14 }, { "campoElegido", z_nodo, 0, 15 }, { "barra", z_nodo, 0, 16 }, { "pasos", z_nodo, 0, 17 }, { "abreFlota", z_nodo, 0, 18 }, { "opciones", z_nodo, 0, 19 }, { "elige", z_nodo, 0, 20 }, { "ensena", z_nodo, 0, 21 }, { "rueda", z_nodo, 0, 22 }, { "desplaza", z_nodo, 0, 23 }, { "est", z_nodo, 0, 24 }, { "ponEst", z_nodo, 0, 25 }, { "carga", z_nodo, 0, 26 }, { "cima", z_nodo, 0, 27 }, { "bbox", z_nodo, 0, 28 }, { "largo", z_nodo, 0, 29 }, { "punto", z_nodo, 0, 30 }, { "matrizDe", z_nodo, 0, 31 }, { "ponXml", z_nodo, 0, 32 }, { "ponHtml", z_nodo, 0, 33 }, { "creaSvg", z_nodo, 0, 34 },
    { "modulo", z_modulo }, { "flota", z_flota, 0, 0 }, { "cierraFlota", z_flota, 0, 1 }, { "flotaRaton", z_flota, 0, 2 }, { "flotaTecla", z_flota, 0, 3 }, { "eligeTexto", z_elige_texto }, { "elegido", z_elegido }, { "sitios", z_sitios }, { "ponSitios", z_pon_sitios }, { "rectsTexto", n_rects_texto }, { "medio", z_medio }, { "valeCss", z_vale_css }, { "ancho", z_ventana, 0, 0 }, { "alto", z_ventana, 0, 1 }, { "observa", z_observa }, { "ahora", z_ahora }, { "corre", z_corre }, { "funcion", z_funcion }, { "error", z_error }, { "dice", z_dice }, { "muestra", z_muestra }, { "sis", z_sis },
    { "aUtf8", z_a_utf8 }, { "deUtf8", z_de_utf8 }, { "aB64", z_a_b64 }, { "deB64", z_de_b64 }, { "azar", z_azar }, { 0 } };
/* app.js da sus prototipos por nombre y aqui se les ponen los metodos */
F(z_enlaza) { cbv o = ARG(0); struct { const char *n; const tabla *T; cbv *g; } L[] = { { "Node", NODO }, { "Element", ELEM }, { "Element", PADRE }, { "Element", HIJO }, { "CharacterData", HIJO }, { "Document", PADRE }, { "DocumentFragment", PADRE }, { "HTMLElement", HTMLE }, { "HTMLInputElement", CAMPO }, { "HTMLTextAreaElement", CAMPO }, { "HTMLSelectElement", CAMPO }, { "HTMLInputElement", CASILLA }, { "Document", DOCU }, { "DOMTokenList", CLASES, &P_clases }, { "CSSStyleDeclaration", ESTILO, &P_estilo }, { "CSSStyleDeclaration", 0, &P_calc }, { "CanvasRenderingContext2D", LIENZO, &P_ctx }, { "CanvasGradient", DEGR, &P_degr }, { "TextMetrics", MEDID, &P_med }, { "DOMRect", 0, &P_rect }, { "NodeList", 0, &P_lista } };
    for (u32 i = 0; i < sizeof L / sizeof *L; i++) { cbv c = cb_getp(R, o, L[i].n); if (!cb_isobj(c)) return cb_throw(R, 0, "falta %s", L[i].n); cbv p = cb_getp(R, c, "prototype"); if (L[i].T) pon(p, L[i].T); if (L[i].g) *L[i].g = p; } pon_props(cb_o(P_estilo)); hacer_proto = ARG(1); return CB_UNDEF; }
int ap_abre(int w, int h) {
    static cbv *raices[] = { &ganchos, &modulos, &protos, &protos_svg, &hacer_proto, &P_lista, &P_estilo, &P_calc, &P_clases, &P_ctx, &P_degr, &P_rect, &P_med, &tempo };
    D = co_nuevo(w, h); JS = cb_new(); if (!D || !JS) return -1; JS->falta = falta; JS->import_hook = importa; JS->gc_marca = marca; JS->gc_limpia = limpia; ganchos = CB_UNDEF; hacer_proto = CB_UNDEF; nt = 0; prox = -1; observa = 0; ap_errores = 0;
    for (u32 i = 0; i < sizeof raices / sizeof *raices; i++) { if (raices[i] != &ganchos) *raices[i] = CB_UNDEF; cb_root(raices[i]); }
    protos = cb_objv(cb_new_array(JS, 0)); protos_svg = cb_objv(cb_new_array(JS, 0)); tempo = cb_objv(cb_new_array(JS, 0));
    cbv G = cb_objv(JS->global), Z = cb_objv(cb_new_obj(JS, JS->ObjectP)); pon(Z, ZETA); cb_defn(JS, cb_o(Z), "enlaza", z_enlaza, 2);
    cbv s1 = cb_new_native(JS, "setTimeout", z_tempo, 2), s2 = cb_new_native(JS, "setInterval", z_tempo, 2); cb_o(s2)->n1 = 1; cb_setp(JS, G, "setTimeout", s1); cb_setp(JS, G, "setInterval", s2); cb_setp(JS, G, "clearTimeout", cb_new_native(JS, "clearTimeout", z_sin_tempo, 1)); cb_setp(JS, G, "clearInterval", cb_new_native(JS, "clearInterval", z_sin_tempo, 1));
    cbv f; if (cb_eval(JS, APP_JS, sizeof APP_JS - 1, "app.js", &f, 0)) { ap_error("app.js"); return -1; } cbv q[2] = { Z, G }; cbv r = cb_call_v(JS, f, CB_UNDEF, 2, q); if (r == CB_EMPTY) { ap_error("app.js"); return -1; } ganchos = r; return 0; }
void ap_cierra(void) { son_cierra(); ngm = 0; cb_free(JS); JS = 0; co_fin(D); D = 0; free(NW); NW = 0; nnw = 0; }
