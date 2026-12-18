/* lo justo de kernel.h para compilar kmem.c en el Mac */
#pragma once
#include <stdlib.h>
#include <string.h>
typedef unsigned char u8; typedef unsigned u32; typedef unsigned long u64;
#define PAGE 4096UL
#define ALIGN(x, a) (((x) + (a) - 1) & ~((u64)(a) - 1))
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define P2V(p) ((void *)(p))
#define V2P(p) ((u64)(p))
#define irq_save() 0
#define irq_restore(f) ((void)(f))
#define panic(...) abort()
#define kmalloc zz_kmalloc
#define kzalloc zz_kzalloc
#define kfree zz_kfree
