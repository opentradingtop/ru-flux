.section .head, "ax"
    .ascii "ZUNKERN1"
    .quad _start
    .quad __ksize

.text
.globl _start
_start:
    cli
    mov $boot_stack_top, %rsp
    mov %rdi, %r12
    mov $__bss_start, %rdi
    mov $__kend, %rcx
    sub %rdi, %rcx
    xor %eax, %eax
    rep stosb
    mov %r12, %rdi
    xor %ebp, %ebp
    call kmain
1:  hlt
    jmp 1b

.globl isr_table
.p2align 4
isr_table:
.set i, 0
.rept 256
    .p2align 4
    .if (i == 8) || (i == 10) || (i == 11) || (i == 12) || (i == 13) || (i == 14) || (i == 17) || (i == 21)
    .else
    pushq $0
    .endif
    pushq $i
    jmp isr_common
    .set i, i + 1
.endr

isr_common:
    push %rax
    push %rbx
    push %rcx
    push %rdx
    push %rsi
    push %rdi
    push %rbp
    push %r8
    push %r9
    push %r10
    push %r11
    push %r12
    push %r13
    push %r14
    push %r15
    mov %rsp, %rdi
    cld
    xor %ebp, %ebp
    call isr_dispatch
.globl isr_return
isr_return:
    cli
    mov %rsp, %rdi
    call vuelta          # si se vuelve a un programa, se suelta el cerrojo del nucleo
    pop %r15
    pop %r14
    pop %r13
    pop %r12
    pop %r11
    pop %r10
    pop %r9
    pop %r8
    pop %rbp
    pop %rdi
    pop %rsi
    pop %rdx
    pop %rcx
    pop %rbx
    pop %rax
    add $16, %rsp
    iretq

# --- Polen: programas de Linux ---
# entrada de la instruccion "syscall": rcx = vuelta, r11 = banderas, interrupciones cortadas (SFMASK).
# Se arma en la pila del kernel el mismo marco que deja una interrupcion y se vuelve por isr_return.
.globl lx_entry
lx_entry:
    swapgs               # %gs: lo de este procesador (Cpu, en rust/nucleo/nucleos.rs)
    mov %rsp, %gs:8
    mov %gs:0, %rsp
    pushq $0x23
    pushq %gs:8
    swapgs
    push %r11
    pushq $0x2B
    push %rcx
    pushq $0
    pushq $0x80
    push %rax
    push %rbx
    push %rcx
    push %rdx
    push %rsi
    push %rdi
    push %rbp
    push %r8
    push %r9
    push %r10
    push %r11
    push %r12
    push %r13
    push %r14
    push %r15
    cld
    xor %ebp, %ebp
    call nucleo_entra
    mov %rsp, %rdi
    call lx_dispatch
    jmp isr_return
# primer arranque de un programa lanzado desde uno nativo: rsp apunta a su marco de registros
.globl lx_start
lx_start:
    mov %rsp, %rdi
    xor %ebp, %ebp
    call lx_first
    jmp isr_return
# int ucopy(void *d, const void *s, u64 n): copia con direcciones del programa; si una no vale, isr_dispatch salta a ucopy_err
# int ucas(u32 *u, u32 viejo, u32 nuevo): cambia *u de una vez, aunque otro nucleo lo este usando. 1 cambiado, 0 ya no valia `viejo`
.globl ucopy, ucas, ucopy_end, ucopy_err
ucopy:
    cmp $4, %rdx                # un numero de 4 bytes, entero: otro hilo puede estar escribiendolo
    jne 1f
    mov (%rsi), %eax
    mov %eax, (%rdi)
    xor %eax, %eax
    ret
ucas:
    mov %esi, %eax
    lock cmpxchg %edx, (%rdi)
    sete %al
    movzbl %al, %eax
    ret
1:
    mov %rdx, %rcx
    shr $3, %rcx
    rep movsq
    mov %edx, %ecx
    and $7, %ecx
    rep movsb
    xor %eax, %eax
ucopy_end:
    ret
ucopy_err:
    mov $-14, %eax
    ret

# void switch_context(u64 *old_rsp, u64 new_rsp)
.globl switch_context
switch_context:
    push %rbp
    push %rbx
    push %r12
    push %r13
    push %r14
    push %r15
    mov %rsp, (%rdi)
    mov %rsi, %rsp
    pop %r15
    pop %r14
    pop %r13
    pop %r12
    pop %rbx
    pop %rbp
    ret

.globl kthread_tramp
kthread_tramp:
    sti
    mov %r13, %rdi
    call *%r12
    call task_exit

.globl load_gdt
load_gdt:
    lgdt (%rdi)
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %ss
    xor %eax, %eax
    mov %ax, %fs
    mov %ax, %gs
    pushq $0x08
    lea 1f(%rip), %rax
    push %rax
    lretq
1:  mov $0x30, %ax
    ltr %ax
    ret

.section .rodata
# --- arranque de los demas procesadores (cpus_init, en rust/nucleo/nucleos.rs) ---
# Se copia en una pagina por debajo de 1 MB, que es donde empieza un procesador nuevo, en 16 bits. En la misma pagina estan:
# 0xE00 las cuatro entradas de la GDT, 0xE30 su puntero, 0xF00 la tabla de paginas, 0xF08 su pila y 0xF10 adonde tiene que ir.
.globl nucleo_ini, nucleo_fin
.p2align 4
nucleo_ini:
.code16
    cli
    cld
    xor %ebx, %ebx
    mov %cs, %bx
    mov %bx, %ds
    shl $4, %ebx
    lgdtl 0xE30
    mov %cr0, %eax
    or $1, %eax
    mov %eax, %cr0
    lea (nucleo_32 - nucleo_ini)(%ebx), %eax
    mov %eax, 0xE38
    movw $0x18, 0xE3C
    ljmpl *0xE38
.code32
nucleo_32:
    mov $0x10, %eax
    mov %eax, %ds
    mov %eax, %es
    mov %eax, %ss
    mov $0x20, %eax                 # PAE
    mov %eax, %cr4
    mov 0xF00(%ebx), %eax
    mov %eax, %cr3
    mov $0xC0000080, %ecx
    mov $0x900, %eax                # modo de 64 bits y bit de no ejecutar
    xor %edx, %edx
    cmpl $0, 0xF18(%ebx)
    jne 1f
    mov $0x100, %eax
1:  wrmsr
    mov $0x80010033, %eax           # paginas, proteccion de escritura y la cache encendida
    mov %eax, %cr0
    lea (nucleo_64 - nucleo_ini)(%ebx), %eax
    mov %eax, 0xE38(%ebx)
    movw $0x08, 0xE3C(%ebx)
    ljmpl *0xE38(%ebx)
.code64
nucleo_64:
    mov 0xF08(%rbx), %rsp
    xor %ebp, %ebp
    mov 0xF10(%rbx), %rax
    call *%rax
nucleo_fin:

.bss
# 32 KB utiles: la mitad de arriba. Es la pila de la tarea "kernel", y como todas empieza en un multiplo de 32 KB
.p2align 15
    .skip 65536
boot_stack_top:
