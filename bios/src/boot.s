.section .multiboot_header, "a"
.align 8
header_start:
    .long 0xe85250d6
    .long 0
    .long header_end - header_start
    .long -(0xe85250d6 + 0 + (header_end - header_start))

    /* Entry address tag */
    .align 8
    .short 3
    .short 0
    .long 12
    .long _start

    /* Console flags tag: EGA text supported */
    .align 8
    .short 4
    .short 0
    .long 12
    .long 2

    /* Module alignment tag */
    .align 8
    .short 6
    .short 0
    .long 8

    /* End tag */
    .align 8
    .short 0
    .short 0
    .long 8
header_end:

.section .text
.code32
.global _start
_start:
    cli
    lea esp, [stack_top]
    mov edi, ebx

    /* Initialize COM1 (0x3F8) at 115200 8N1 */
    mov dx, 0x3F9
    xor al, al
    out dx, al
    mov dx, 0x3FB
    mov al, 0x80
    out dx, al
    mov dx, 0x3F8
    mov al, 0x01
    out dx, al
    mov dx, 0x3F9
    xor al, al
    out dx, al
    mov dx, 0x3FB
    mov al, 0x03
    out dx, al
    mov dx, 0x3FA
    mov al, 0xC7
    out dx, al

    /* Enable FPU & SSE */
    mov eax, cr0
    and ax, 0xFFFB
    or ax, 0x2
    mov cr0, eax

    mov eax, cr4
    or eax, (1 << 9) | (1 << 10)
    mov cr4, eax

    /* Zero page tables: 18 * 4096 = 73728 bytes = 18432 dwords */
    mov ecx, 18432
    xor eax, eax
    lea edx, [p4_table]
1:
    mov [edx], eax
    add edx, 4
    dec ecx
    jnz 1b

    /* Link P4[0] -> P3 */
    lea eax, [p3_table]
    or eax, 0b11
    mov [p4_table], eax

    /* Link P3[0..15] -> 16 P2 tables (16 GiB identity map) */
    xor ecx, ecx
    lea ebx, [p2_table]
    lea edx, [p3_table]
2:
    mov eax, ebx
    or eax, 0b11
    mov [edx + ecx * 8], eax
    mov dword ptr [edx + ecx * 8 + 4], 0
    add ebx, 4096
    inc ecx
    cmp ecx, 16
    jne 2b

    /* Fill 8192 * 2 MiB huge pages (16 GiB) */
    xor ecx, ecx
    lea edx, [p2_table]
3:
    mov eax, ecx
    shl eax, 21
    or eax, 0b10000011
    mov [edx + ecx * 8], eax
    mov eax, ecx
    shr eax, 11
    mov [edx + ecx * 8 + 4], eax
    inc ecx
    cmp ecx, 8192
    jne 3b

    /* Load CR3, enable PAE, EFER.LME, CR0.PG */
    lea eax, [p4_table]
    mov cr3, eax

    mov eax, cr4
    or eax, 1 << 5
    mov cr4, eax

    mov ecx, 0xC0000080
    rdmsr
    or eax, 1 << 8
    wrmsr

    mov eax, cr0
    or eax, 1 << 31
    mov cr0, eax

    lgdt [gdt64_pointer]
    push 0x08
    lea eax, [rust_entry64]
    push eax
    retf

.code64
rust_entry64:
    mov ax, 0x18
    mov ss, ax
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax

    lea rsp, [stack_top]
    call kernel_main
4:
    hlt
    jmp 4b

.section .bss
.align 4096
p4_table: .skip 4096
p3_table: .skip 4096
p2_table: .skip 65536
stack_bottom: .skip 16384
stack_top:

.section .rodata
.align 16
gdt64:
    .quad 0                                           /* 0x00: Null */
    .quad (1<<43) | (1<<44) | (1<<47) | (1<<53)       /* 0x08: tskk 64-bit code */
    .quad 0x00AF9A000000FFFF                          /* 0x10: Linux __KERNEL_CS */
    .quad 0x00CF92000000FFFF                          /* 0x18: Linux __KERNEL_DS */
gdt64_pointer:
    .word . - gdt64 - 1
    .quad gdt64
