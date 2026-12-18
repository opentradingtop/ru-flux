/* paginas de un PDF dentro de un documento para imprimir: se dibujan a la resolucion de la impresora o se copian tal cual a otro PDF */
#include "zprint.h"
static const zpdfops OPS = {zpdf_draw, zpdf_copia, zpdf_text, zpdf_size};
void zp_pdfpage(zpdoc *d, zpdf *p, int pg) { zp_pdfops = &OPS; zp_page(d); if (d->n == d->cap) { d->cap = d->cap * 2 + 64; d->it = realloc(d->it, d->cap * sizeof(zpi)); } zpi *e = &d->it[d->n++]; memset(e, 0, sizeof *e); e->t = IT_PDF; e->pdf = p; e->iw = pg; }
/* imprime un PDF ya abierto, hoja horizontal si la primera pagina lo es; devuelve lo que zp_dialog */
typedef struct { zpdf *p; } one; static void todas(zpdoc *d, const zpset *s, void *c) { one *q = c; int n = zpdf_npages(q->p); for (int i = 0; i < n; i++) zp_pdfpage(d, q->p, i); }
int zp_print_pdf(const char *title, zpdf *p, int pg) { one q = {p}; double w, h; zpdf_size(p, 0, &w, &h); zp_default_land = w > h * 1.02; zp_default_page = pg; zp_con_ajuste = 1; return zp_dialog(title, todas, &q); }
