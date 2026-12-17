; Real-mode trampoline for application processors. Linked at 0x7000.
; The kernel fills the dwords at the end before the SIPI.

        org     0x7000
        bits    16
        cli
        xor     ax, ax
        mov     ds, ax
        lgdt    [gdtr]
        mov     eax, cr0
        or      eax, 1
        mov     cr0, eax
        jmp     0x08:pm32

        bits    32
pm32:
        mov     ax, 0x10
        mov     ds, ax
        mov     es, ax
        mov     ss, ax
        mov     eax, cr4
        or      eax, 1 << 5
        mov     cr4, eax
        mov     eax, [pml4]
        mov     cr3, eax
        mov     ecx, 0xC0000080
        rdmsr
        or      eax, 1 << 8
        wrmsr
        mov     eax, cr0
        or      eax, 1 << 31
        mov     cr0, eax
        jmp     0x18:pm64

        bits    64
pm64:
        mov     rsp, [stack]
        mov     rdi, [cpuid]
        mov     rax, [entry]
        jmp     rax

        align   8
gdtr:   dw      gdt_end - gdt - 1
        dd      gdt
gdt:    dq      0
        dq      0x00CF9A000000FFFF
        dq      0x00CF92000000FFFF
        dq      0x00AF9A000000FFFF
gdt_end:

magic:  dq      0x41505452_4D503031
pml4:   dq      0
stack:  dq      0
cpuid:  dq      0
entry:  dq      0
