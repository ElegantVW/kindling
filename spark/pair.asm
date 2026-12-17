; pair — stays alive across yield. Spawns mate, then they take turns.
; mate yields once before exiting, so spawn returns 0 while mate lives.
; Flat binary, nasm -f bin.

        bits    64
        default abs

start:
        mov     rax, 5
        lea     rdi, [rel mate]
        int     0xE0
        test    rax, rax
        jnz     bad
        mov     rax, 0
        int     0xE0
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
bad:
        mov     rax, 1
        mov     rdi, 1
        int     0xE0
        ud2

mate:   db "mate", 0
line:   db "pair", 10
line_len equ $-line
        times 96 db 0
