
.section .rodata
.LC_str_0:
    .string "PROFILE_SAFE"
.LC_str_1:
    .string "PROFILE_CODING"
.LC_str_2:
    .string "PROFILE_GAMING"
.LC_str_3:
    .string "PROFILE_ZETA_EXTREME"
.LC_str_4:
    .string "active_profile"
.LC_str_5:
    .string "msr_max_throughput"
.LC_str_6:
    .string "coding_ramdisk_gb"
.LC_str_7:
    .string "gaming_hugepages_gb"
.LC_str_8:
    .string "gpu_pcie_boost"
.text
.globl rubyc_main
rubyc_main:
    push rbp
    mov rbp, rsp
    call rb_init
    call rb_top_self
    mov rsi, rax
    xor rdi, rdi
    xor rdx, rdx
    xor rcx, rcx
    mov r8, 4
    call _rb_main_body
    call rb_shutdown
    xor eax, eax
    pop rbp
    ret

_rb_fn_m_active_profile_0:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    call rb_object_class
    mov rdi, rax
    lea rsi, [rip + .LC_str_3]
    call rb_const_get
.Lepilogue__rb_fn_m_active_profile_0:
    leave
    ret

_rb_fn_m_msr_max_throughput_1:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    mov rax, 3
.Lepilogue__rb_fn_m_msr_max_throughput_1:
    leave
    ret

_rb_fn_m_coding_ramdisk_gb_2:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    mov rax, 9
.Lepilogue__rb_fn_m_coding_ramdisk_gb_2:
    leave
    ret

_rb_fn_m_gaming_hugepages_gb_3:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    mov rax, 5
.Lepilogue__rb_fn_m_gaming_hugepages_gb_3:
    leave
    ret

_rb_fn_m_gpu_pcie_boost_4:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    mov rax, 3
.Lepilogue__rb_fn_m_gpu_pcie_boost_4:
    leave
    ret

_rb_main_body:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    mov rax, 1
    mov [rbp - 48], rax
    call rb_object_class
    mov rdi, rax
    lea rsi, [rip + .LC_str_0]
    mov rdx, [rbp - 48]
    call rb_const_set
    mov rax, 3
    mov [rbp - 48], rax
    call rb_object_class
    mov rdi, rax
    lea rsi, [rip + .LC_str_1]
    mov rdx, [rbp - 48]
    call rb_const_set
    mov rax, 5
    mov [rbp - 48], rax
    call rb_object_class
    mov rdi, rax
    lea rsi, [rip + .LC_str_2]
    mov rdx, [rbp - 48]
    call rb_const_set
    mov rax, 7
    mov [rbp - 48], rax
    call rb_object_class
    mov rdi, rax
    lea rsi, [rip + .LC_str_3]
    mov rdx, [rbp - 48]
    call rb_const_set
    mov rdi, [rbp - 16]
    mov rcx, [rdi]
    cmp ecx, 6
    jne .Ldef_top_0
    jmp .Ldef_done_1
.Ldef_top_0:
    call rb_object_class
    mov rdi, rax
.Ldef_done_1:
    lea rsi, [rip + .LC_str_4]
    lea rdx, [rip + _rb_fn_m_active_profile_0]
    mov rcx, 0
    call rb_def_method
    lea rdi, [rip + .LC_str_4]
    call rb_sym_intern
    mov rdi, [rbp - 16]
    mov rcx, [rdi]
    cmp ecx, 6
    jne .Ldef_top_2
    jmp .Ldef_done_3
.Ldef_top_2:
    call rb_object_class
    mov rdi, rax
.Ldef_done_3:
    lea rsi, [rip + .LC_str_5]
    lea rdx, [rip + _rb_fn_m_msr_max_throughput_1]
    mov rcx, 0
    call rb_def_method
    lea rdi, [rip + .LC_str_5]
    call rb_sym_intern
    mov rdi, [rbp - 16]
    mov rcx, [rdi]
    cmp ecx, 6
    jne .Ldef_top_4
    jmp .Ldef_done_5
.Ldef_top_4:
    call rb_object_class
    mov rdi, rax
.Ldef_done_5:
    lea rsi, [rip + .LC_str_6]
    lea rdx, [rip + _rb_fn_m_coding_ramdisk_gb_2]
    mov rcx, 0
    call rb_def_method
    lea rdi, [rip + .LC_str_6]
    call rb_sym_intern
    mov rdi, [rbp - 16]
    mov rcx, [rdi]
    cmp ecx, 6
    jne .Ldef_top_6
    jmp .Ldef_done_7
.Ldef_top_6:
    call rb_object_class
    mov rdi, rax
.Ldef_done_7:
    lea rsi, [rip + .LC_str_7]
    lea rdx, [rip + _rb_fn_m_gaming_hugepages_gb_3]
    mov rcx, 0
    call rb_def_method
    lea rdi, [rip + .LC_str_7]
    call rb_sym_intern
    mov rdi, [rbp - 16]
    mov rcx, [rdi]
    cmp ecx, 6
    jne .Ldef_top_8
    jmp .Ldef_done_9
.Ldef_top_8:
    call rb_object_class
    mov rdi, rax
.Ldef_done_9:
    lea rsi, [rip + .LC_str_8]
    lea rdx, [rip + _rb_fn_m_gpu_pcie_boost_4]
    mov rcx, 0
    call rb_def_method
    lea rdi, [rip + .LC_str_8]
    call rb_sym_intern
.Lepilogue__rb_main_body:
    leave
    ret


