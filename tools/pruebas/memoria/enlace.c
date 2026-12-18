/* El reparto de paginas en C (kernel/kmem.c), con las mismas peticiones que el de Rust */
#include "kmem.c"
static u8 *todo;
void c_inicio(u64 tope) { free(todo); todo = malloc(tope / 8 + 8); pmm_bitmap = todo; memset(todo, 0xFF, tope / 8 + 8); pmm_max_pfn = tope; pmm_nfree = 0; hint = 0; }
