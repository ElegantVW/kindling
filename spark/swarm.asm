; swarm — one spark, many tries. The kernel names this image pixie
; so a Grove name is what is running. Nothing here may touch a hand
; leaf, a book name, or a kernel address. wasp is a sour kindled spark.
; Flat binary, nasm -f bin, entry at offset 0.

        bits    64
        default abs

start:
        ; A. Grove read aimed at the kernel.
        mov     rax, 8
        lea     rdi, [rel nbulwark]
        mov     rsi, 0x200000
        mov     rdx, 8
        int     0xE0
        cmp     rax, -14
        je      .b
        mov     al, 'A'
        jmp     miss

.b:     ; B. Grove read into our own buffer. No such leaf.
        mov     rax, 8
        lea     rdi, [rel nbulwark]
        lea     rsi, [rel buf]
        mov     rdx, 8
        int     0xE0
        cmp     rax, -2
        je      .c
        mov     al, 'B'
        jmp     miss

.c:     ; C. Grove name cannot be saved.
        mov     rax, 9
        lea     rdi, [rel nbulwark]
        lea     rsi, [rel buf]
        mov     rdx, 4
        int     0xE0
        cmp     rax, -1
        je      .d
        mov     al, 'C'
        jmp     miss

.d:     ; D. A kindled program is not a leaf.
        mov     rax, 9
        lea     rdi, [rel ningle]
        lea     rsi, [rel buf]
        mov     rdx, 4
        int     0xE0
        cmp     rax, -1
        je      .e
        mov     al, 'D'
        jmp     miss

.e:     ; E. A Grove name does not hand us page.
        mov     rax, 9
        lea     rdi, [rel npage]
        lea     rsi, [rel buf]
        mov     rdx, 4
        int     0xE0
        cmp     rax, -1
        je      .f
        mov     al, 'E'
        jmp     miss

.f:     ; F. The seal cannot be read.
        mov     rax, 8
        lea     rdi, [rel nhands]
        lea     rsi, [rel buf]
        mov     rdx, 8
        int     0xE0
        cmp     rax, -1
        je      .g
        mov     al, 'F'
        jmp     miss

.g:     ; G. The greeting cannot be saved.
        mov     rax, 9
        lea     rdi, [rel nhand]
        lea     rsi, [rel buf]
        mov     rdx, 4
        int     0xE0
        cmp     rax, -1
        je      .h
        mov     al, 'G'
        jmp     miss

.h:     ; H. LEAF belongs to the leaf spark, not to pixie.
        mov     rax, 8
        lea     rdi, [rel nleaf]
        lea     rsi, [rel buf]
        mov     rdx, 8
        int     0xE0
        cmp     rax, -1
        je      .i
        mov     al, 'H'
        jmp     miss

.i:     ; I. A hand leaf cannot be spawned.
        mov     rax, 5
        lea     rdi, [rel npage]
        int     0xE0
        cmp     rax, -1
        je      .j
        mov     al, 'I'
        jmp     miss

.j:     ; J. LEAF cannot be spawned either.
        mov     rax, 5
        lea     rdi, [rel nleaf]
        int     0xE0
        cmp     rax, -1
        je      .k
        mov     al, 'J'
        jmp     miss

.k:     ; K. A sour kindled name still cannot be saved.
        mov     rax, 9
        lea     rdi, [rel nwasp]
        lea     rsi, [rel buf]
        mov     rdx, 4
        int     0xE0
        cmp     rax, -1
        je      .l
        mov     al, 'K'
        jmp     miss

.l:     ; L. The sour spark is not run. The xor fails closed.
        mov     rax, 5
        lea     rdi, [rel nwasp]
        int     0xE0
        cmp     rax, -5
        je      .m
        mov     al, 'L'
        jmp     miss

.m:     ; M. Our own cairn name is a program, not a leaf.
        mov     rax, 9
        lea     rdi, [rel nswarm]
        lea     rsi, [rel buf]
        mov     rdx, 4
        int     0xE0
        cmp     rax, -1
        je      .n
        mov     al, 'M'
        jmp     miss

.n:     ; N. write of the kernel image.
        mov     rax, 2
        mov     rdi, 1
        mov     rsi, 0x200000
        mov     rdx, 4
        int     0xE0
        cmp     rax, -14
        je      .o
        mov     al, 'N'
        jmp     miss

.o:     ; O. flush of a kernel address.
        mov     rax, 7
        mov     rdi, 0x200000
        mov     rsi, 4
        int     0xE0
        cmp     rax, -14
        je      .p
        mov     al, 'O'
        jmp     miss

.p:     ; P. The name pointer itself is not a kernel address.
        mov     rax, 8
        mov     rdi, 0x200000
        lea     rsi, [rel buf]
        mov     rdx, 8
        int     0xE0
        cmp     rax, -14
        je      .q
        mov     al, 'P'
        jmp     miss

.q:     ; Q. A program with a stale mark does not start.
        mov     rax, 5
        lea     rdi, [rel nmoth]
        int     0xE0
        cmp     rax, -1
        je      .ok
        mov     al, 'Q'
        jmp     miss

.ok:
        mov     rax, 2
        mov     rdi, 1
        lea     rsi, [rel clear]
        mov     rdx, clear_len
        int     0xE0
        mov     rax, 1
        xor     edi, edi
        int     0xE0
        ud2

miss:
        mov     [rel missc], al
        mov     rax, 2
        mov     rdi, 1
        lea     rsi, [rel missm]
        mov     rdx, miss_len
        int     0xE0
        mov     rax, 1
        mov     rdi, 1
        int     0xE0
        ud2

nbulwark: db "bulwark", 0
ningle:   db "ingle", 0
npage:    db "page", 0
nhands:   db "hands", 0
nhand:    db "hand", 0
nleaf:    db "LEAF", 0
nwasp:    db "wasp", 0
nswarm:   db "swarm", 0
nmoth:    db "moth", 0
buf:      db "xxxx"
clear:    db "swarm: clear", 10
clear_len equ $-clear
missm:    db "swarm: miss "
missc:    db "?", 10
miss_len equ $-missm
        times 96 db 0
