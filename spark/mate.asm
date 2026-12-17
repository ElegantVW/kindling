; mate — the other live spark. Speaks, yields, speaks, exits.
; Flat binary, nasm -f bin.

        bits    64
        default abs

start:
        mov     rax, 2
        mov     rdi, 1
        lea     rsi, [rel line]
        mov     rdx, line_len
        int     0xE0
        mov     rax, 0
        int     0xE0
        mov     rax, 2
        mov     rdi, 1
        lea     rsi, [rel line]
        mov     rdx, line_len
        int     0xE0
        mov     rax, 1
        xor     edi, edi
        int     0xE0
        ud2

line:   db "mate", 10
line_len equ $-line
        times 96 db 0
