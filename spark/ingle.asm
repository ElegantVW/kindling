; ingle — greeter spark, the desktop. Writes its name, kindles keeper
; when that spark is present, greets the hand after a last word 0, then
; reads: Enter lights the fire, r recasts, q smoors. After the fire is
; lit, kindles gleam once (flush proof; a miss is quiet; a last word
; other than 0 fails), then bud once (grow proof; a miss is quiet;
; a last word other than 0 fails), then pane once (tiny TUI; a miss is
; quiet; a last word other than 0 fails), then leaf once, writes the light
; remains when that spark smoors, reads until q (smoor) or r (recast).
; A miss of keeper is quiet (Enter still lights the fire). A last word
; other than 0 does not light the fire.
; Flat binary, nasm -f bin, entry 0.
; House calls: write 2, read 10, spawn 5, glean 8, exit 1, cast 15.

        bits    64
        default abs

start:
        mov     rax, 2                  ; write "ingle\n"
        mov     rdi, 1
        lea     rsi, [rel hello]
        mov     rdx, 6
        int     0xE0

        mov     rax, 5                  ; spawn "keeper"
        lea     rdi, [rel keepername]
        int     0xE0
        test    rax, rax
        js      .nokeeper               ; miss is quiet
        mov     rax, 17                 ; wait until keeper smoors
        lea     rdi, [rel keepername]
        int     0xE0
        test    rax, rax
        jnz     .fail                   ; last word != 0 — no fire
.nokeeper:
        mov     rax, 8                  ; glean "hand"
        lea     rdi, [rel handname]
        lea     rsi, [rel handbuf]
        mov     rdx, 32
        int     0xE0
        test    rax, rax
        js      .askenter
        cmp     byte [rel handbuf], 0
        je      .askenter
.sayname:
        lea     rsi, [rel handbuf]
        xor     edx, edx
.nlen:
        cmp     rdx, 32
        jae     .wname
        cmp     byte [rsi + rdx], 0
        je      .wname
        inc     rdx
        jmp     .nlen
.wname:
        test    rdx, rdx
        jz      .askenter
        mov     rax, 2                  ; write the name
        mov     rdi, 1
        int     0xE0
        mov     rax, 2                  ; newline
        mov     rdi, 1
        lea     rsi, [rel nl]
        mov     rdx, 1
        int     0xE0

.askenter:
        xor     ebx, ebx
.more:
        mov     rax, 10                 ; read fd 0, one byte
        xor     edi, edi
        lea     rsi, [rel buf]
        add     rsi, rbx
        mov     rdx, 1
        int     0xE0
        test    rax, rax
        jle     .fail
        mov     al, [rsi]
        cmp     al, 'r'
        je      .cast
        cmp     al, 'q'
        je      .smoor
        cmp     al, 10
        je      .got
        inc     rbx
        cmp     rbx, 255
        jb      .more
.got:
        mov     rax, 2                  ; write "the fire is lit\n"
        mov     rdi, 1
        lea     rsi, [rel lit]
        mov     rdx, 16
        int     0xE0

        mov     rax, 5                  ; spawn "gleam" — flush on the glass
        lea     rdi, [rel gleamname]
        int     0xE0
        test    rax, rax
        js      .nogleam                ; miss is quiet
        mov     rax, 17
        lea     rdi, [rel gleamname]
        int     0xE0
        test    rax, rax
        jnz     .fail                   ; last word != 0 — flush missed
.nogleam:
        mov     rax, 5                  ; spawn "bud" — grow a FAT page
        lea     rdi, [rel budname]
        int     0xE0
        test    rax, rax
        js      .nobud                  ; miss is quiet
        mov     rax, 17
        lea     rdi, [rel budname]
        int     0xE0
        test    rax, rax
        jnz     .fail                   ; last word != 0 — grow missed
.nobud:
        mov     rax, 5                  ; spawn "pane" — tiny TUI
        lea     rdi, [rel panename]
        int     0xE0
        test    rax, rax
        js      .nopane                 ; miss is quiet
        mov     rax, 17
        lea     rdi, [rel panename]
        int     0xE0
        test    rax, rax
        jnz     .fail                   ; last word != 0 — pane missed
.nopane:
        mov     rax, 5                  ; spawn "leaf"
        lea     rdi, [rel leafname]
        int     0xE0
        test    rax, rax
        js      .waitq
        mov     rax, 17
        lea     rdi, [rel leafname]
        int     0xE0
        test    rax, rax
        js      .waitq
        mov     rax, 2                  ; write "the light remains\n"
        mov     rdi, 1
        lea     rsi, [rel home]
        mov     rdx, 18
        int     0xE0
.waitq:
        mov     rax, 10                 ; read until q or r
        xor     edi, edi
        lea     rsi, [rel key]
        mov     rdx, 1
        int     0xE0
        test    rax, rax
        jle     .fail
        cmp     byte [rel key], 'r'
        je      .cast
        cmp     byte [rel key], 'q'
        jne     .waitq
.smoor:
        mov     rax, 1                  ; exit(0)
        xor     edi, edi
        int     0xE0
        ud2
.cast:
        mov     rax, 15                 ; cast
        xor     edi, edi
        int     0xE0
        ud2
.fail:
        mov     rax, 1                  ; exit(1)
        mov     rdi, 1
        int     0xE0
        ud2

hello:  db      "ingle", 10
nl:     db      10
lit:    db      "the fire is lit", 10
home:   db      "the light remains", 10
leafname: db    "leaf", 0
gleamname: db   "gleam", 0
budname: db     "bud", 0
panename: db    "pane", 0
handname: db    "hand", 0
keepername: db  "keeper", 0
key:    db      0
handbuf: times 32 db 0
buf:    times 256 db 0
