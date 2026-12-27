/* Corola: Web Audio visto desde JavaScript (Z.son). El grafo es de Rust (rust/corola/sonido.rs); aqui se traducen las ordenes.
   El contexto que suena por los altavoces lo calcula un hilo aparte (pl_son); los demas (OfflineAudioContext), a mano. */
#include "motor.h"
#define NCS 16
static Cs *CS[NCS]; static u8 calla[NCS]; int son_vivo;
#define ARG(i) ((i) < argc ? a[i] : CB_UNDEF)
static double num(cbv v) { double d = cb_isnum(v) ? cb_d(v) : cb_to_num(JS, v); return d == d ? d : 0; }
/* todos los contextos en marcha, sumados */
void son_pinta(float *o, int nb) {
    static float t[8 * 256]; memset(o, 0, (size_t)nb * 256 * 4); pl_candado(1);
    for (int i = 0; i < NCS; i++) if (CS[i] && !calla[i]) for (int k = 0; k < nb; k += 8) { int m = nb - k > 8 ? 8 : nb - k; cs_pinta(CS[i], t, m); for (int j = 0; j < m * 256; j++) o[k * 256 + j] += t[j]; }
    pl_candado(0); }
static const float *mues(cbv v, u64 *n) { u8 *b = cb_bytes(v, n); if (!b || !cb_isobj(v) || cb_o(v)->cls != OC_TYPED || cb_o(v)->fk != 7) { *n = 0; return 0; } *n /= 4; return (float *)b; }
cbv son_js(cb_rt *R, int argc, cbv *a) {
    int op = (int)num(ARG(0)), c = (int)num(ARG(1)); cbv r = CB_UNDEF; u64 n; const float *f;
    if (op == 0) { /* contexto nuevo: hz, y si suena por los altavoces */ for (c = 0; c < NCS && CS[c]; c++) ; if (c == NCS) return cb_num(-1); Cs *s = cs_nuevo((float)num(ARG(1))); pl_candado(1); CS[c] = s; calla[c] = 1; pl_candado(0); return cb_num(c); }
    if (c < 0 || c >= NCS || !CS[c]) return CB_UNDEF; Cs *s = CS[c]; u32 i = (u32)num(ARG(2)); pl_candado(1);
    switch (op) {
    case 1: CS[c] = 0; calla[c] = 1; cs_fin(s); break;
    case 2: calla[c] = !cb_truthy(ARG(2)); son_vivo = 0; for (int k = 0; k < NCS; k++) son_vivo |= CS[k] && !calla[k]; break;
    case 3: r = cb_num(cs_ahora(s)); break;
    case 4: r = cb_num(cs_nodo(s, i, (float)num(ARG(3)))); break;
    case 5: cs_une(s, i, (int)num(ARG(3)), (u32)num(ARG(4)), (int)num(ARG(5)), (int)num(ARG(6))); break;
    case 6: cs_separa(s, i, (int)num(ARG(3)), (int)num(ARG(4))); break;
    case 7: f = mues(ARG(8), &n); cs_param(s, i, (u32)num(ARG(3)), (u32)num(ARG(4)), (float)num(ARG(5)), num(ARG(6)), (float)num(ARG(7)), f, n); break;
    case 8: r = cb_num(cs_valor(s, i, (u32)num(ARG(3)))); break;
    case 9: cs_ajusta(s, i, (u32)num(ARG(3)), num(ARG(4))); break;
    case 10: f = mues(ARG(4), &n); cs_datos(s, i, (u32)num(ARG(3)), f, n, (float)num(ARG(5))); break;
    case 11: cs_empieza(s, i, num(ARG(3)), num(ARG(4)), num(ARG(5))); break;
    case 12: cs_para(s, i, num(ARG(3))); break;
    case 13: cs_olvida(s, i); break;
    case 14: /* saca n muestras de dos canales a dos Float32Array: cuantas */ { u64 m1, m2; float *p = (float *)mues(ARG(3), &m1), *q = (float *)mues(ARG(4), &m2); if (!p || !q) break; u64 m = m1 < m2 ? m1 : m2; if (cs_pendiente(s, i) < m && cb_truthy(ARG(5))) { r = cb_num(0); break; } float *t = malloc(m * 8 + 8); m = cs_saca(s, i, t, m); for (u64 k = 0; k < m; k++) p[k] = t[2 * k], q[k] = t[2 * k + 1]; free(t); r = cb_num((double)m); break; }
    case 15: { u64 m1, m2; const float *p = mues(ARG(3), &m1), *q = mues(ARG(4), &m2); if (!p) break; if (!q) q = p; else if (m2 < m1) m1 = m2; float *t = malloc(m1 * 8 + 8); for (u64 k = 0; k < m1; k++) t[2 * k] = p[k], t[2 * k + 1] = q[k]; cs_mete(s, i, t, m1, 2); free(t); break; }
    case 16: r = cb_num((double)cs_pendiente(s, i)); break;
    case 17: { u8 *b = cb_bytes(ARG(4), &n); if (!b || cb_o(ARG(4))->cls != OC_TYPED) break; int que = (int)num(ARG(3)), by = cb_o(ARG(4))->fk != 7; if (!by) { cs_analiza(s, i, que, (float *)b, n / 4); break; } float *t = calloc(n + 1, 4); cs_analiza(s, i, que, t, n); double mi = num(ARG(5)), ma = num(ARG(6)); for (u64 k = 0; k < n; k++) { double v = que ? (t[k] - mi) / (ma - mi) * 255 : (1 + t[k]) * 128; b[k] = v < 0 ? 0 : v > 255 ? 255 : (u8)v; } free(t); break; }
    case 18: /* calcula n bloques de un tiron: canales entrelazados */ { int m = (int)num(ARG(2)); u8 *p; r = cb_bytes_new(R, 7, (u64)m * 256, &p); if (r != CB_EMPTY) cs_pinta(s, (float *)p, m); break; }
    case 19: r = cb_num(cs_acabado(s)); break;
    case 20: { float p[4], fa; for (int k = 0; k < 4; k++) p[k] = (float)num(ARG(3 + k)); double v = cs_respuesta(i, p, (float)num(ARG(7)), (float)num(ARG(8)), &fa); r = cb_num(cb_truthy(ARG(9)) ? fa : v); break; }
    }
    pl_candado(0); if (op == 2) pl_son(son_vivo); return r; }
/* un nodo cuyo objeto se va: ver H_SON en pega.c */
void son_olvida(u32 c, u32 i) { if (c < NCS && CS[c]) { pl_candado(1); cs_olvida(CS[c], i); pl_candado(0); } }
void son_cierra(void) { pl_son(0); pl_candado(1); for (int i = 0; i < NCS; i++) { if (CS[i]) cs_fin(CS[i]); CS[i] = 0; calla[i] = 1; } son_vivo = 0; pl_candado(0); }
