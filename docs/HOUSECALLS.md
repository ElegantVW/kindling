# House calls — Gleam's own gate

Gleam-only. Not Linux. Not POSIX. No foreign binaries.
Swift, purposeful, direct — no noise. Unknown refuses, never silently succeeds.

## Gate

- Vector `0xE0` (`int 0xE0`), DPL 3 (user may knock). Kernel `IDT 0xE0` → `vec_house`.
- Convention: `rax` = call number, `rdi/rsi/rdx` = args 0–2. Return in `rax`.
- Return: `0..i64::MAX` ok (bytes / ticks), negative `-errno` honest fail.
  Reuses Linux errno numbers for honesty, not compat: `38 ENOSYS` unknown,
  `1 EPERM` refused, `11 EAGAIN` not-ready-yet (`grant` still shut;
  eight programs already on the list, or a sealed book before the word).
- Clobbers `rcx/r11` (like `syscall`); preserves `rdi/rsi/rdx/r8/r9/r10`.
- Future: `syscall/sysret` for speed. `int 0xE0` first so the gate is simple
  and QEMU-provable. Same numbers survive the upgrade.
- A live spark (`int 0xE0` from ring 3 with a Light) may only hand Kindling
  an address inside its own image or its 64 KiB cup. Anything else returns
  `-EFAULT` (14) and is not copied. Pages given to a spark are wiped first,
  and wiped again when the spark is dropped. The paved spark still gets its
  own CR3, cup, and guard. A spark cannot `stow` `hands`, `twin`, or `hand`,
  and cannot `glean` `hands` or `twin` (`-EPERM`). `glean` of `hand` stays
  the greeting. Call 16 `unlock` opens a sealed book with a keeper's word.
  Until then `roll` returns `-EAGAIN` and `enlist` will not replace the seal.

## Calls

| # | Name | Args | Returns | Today |
|---|---|---|---|---|
| 0 | `yield` | — | `0` | done (the hearth switches to another program that is waiting, under that program's own name. A program on another core keeps that core when it yields. On one core, a program that never yields keeps that core until it exits) |
| 17 | `wait` | `rdi` = name | last word or `-errno` | done (if it is still queued, this core runs it and returns its word. If another core is already running it, this call stays until that core finishes, then returns the word. A missing name is `-ENOENT`. The hearth already receiving the word frees the chair) |
| 1 | `exit` | `rdi` = code | never | done: smoors into the Light (the Light's `spawn` receives this last word in `rax`); with no Light, serial **and glass** `kindling: gleam exit N` + `hlt` |
| 2 | `write` | `rdi` = fd, `rsi` = buf, `rdx` = len | bytes or `-errno` | done on fd 1/2 serial **and** the glass (VGA text / GOP blit); other fd → `-EPERM`; len capped 1 MiB; null buf → `-EPERM` |
| 3 | `sleep` | `rdi` = ms | `0` | done: TSC deadline after the well (HPET or polled PIT). BIOS may `hlt` on IRQ0. Dead clock returns at once (`no tick`) |
| 4 | `time` | — | ms | done: milliseconds from calibrated TSC when the clock is live; PIT ticks if TSC never armed; raw `rdtsc` only when both are dark |
| 5 | `spawn` | `rdi` = name | `0` or `-errno` | done (puts the program on the task list and returns. Eight programs, then `-EAGAIN`. A hand-place name is `-EPERM`. A kindled name, or a Grove name, onto private pages + own cup + own CR3; cairn first, then a live FAT volume's **root** by the same Gleam name). A finished program keeps its chair until `wait` collects the word, unless this core already handed that word back. Guest `#UD`/`#PF`/`#GP` smoors with `-EIO` (`the spark went out`); never resumes at the fault RIP. Serial keeps `kindling: trap N`; the glass names a critter (`hedgehog` / `bunny` / `fox`); a bunny also paints CR2 (`kindling: bunny 0x8`). null/empty/slashy/oversize → `-EPERM`; empty raw or bigger than 64 KiB → `-EPERM`; Gleam ELF bigger than 256 KiB or not `ET_EXEC` → `-EPERM`; a FAT file above 64 KiB is `-EPERM` before that ELF check; no cairn and no volume → `-ENODEV`; missing → `-ENOENT`; bad chain on `load_fat` → `-EIO`. Flat `nasm -f bin` (64 KiB, identity) and Gleam ELF64 `ET_EXEC` (256 KiB, own VA, not a Linux ABI). |
| 6 | `grant` | — | `-EAGAIN` | shut (needs capabilities) |
| 7 | `flush` | `rdi` = buf, `rsi` = len | bytes / `0` / `-errno` | done: the glass a TUI owns. `len == 0` presents (`0` if VGA or GOP is live, `-ENODEV` if dark). `len > 0` paints `buf` on the glass only (same glyphs as `write`: printable, newline, CR, backspace). A leading form-feed (`0x0C`) homes and clears the left text pane, then paints the rest — title and Grove/flame on the right stay. Serial stays the transcript. Cap 1 MiB; null buf with len > 0 → `-EPERM`. |
| 8 | `glean` | `rdi` = name, `rsi` = buf, `rdx` = len | bytes or `-errno` | done (the first spark and a child may only pass an address in their image or cup, else `-EFAULT`. Grove may be gleaned. A hand leaf only if this spark was handed it. A kindled program is `-EPERM`. `hands` and `twin` stay refused. Cairn leaves first; book names `hands`/`twin`/`hand` skip the cairn when a KINDLOG slice is named, then KINDLOG when live; a named slice that is not live is wax for those names (`-ENOENT`), never FAT. Other names, if missing from the cairn, the FAT volume's **root** by the same Gleam name, 1–64, no `/`. FAT is the medium for those — no 8.3 in the house call. LFN is exact case and wins (`leaf` is not the 8.3 `LEAF` page). 8.3-only aliases fold. Missing → `-ENOENT`; no cairn and no volume → `-ENODEV`; bad cairn xor → `-EIO`; a FAT chain that ends early returns the short count; bad args → `-EPERM`. Cap 1 MiB. Read only.) |
| 9 | `stow` | `rdi` = name, `rsi` = buf, `rdx` = len (= `datalen`) | bytes or `-errno` | done (a hand leaf only if this spark was handed it. A Grove name does not widen that. Grove and a kindled program, including a kind-1 name with a bad xor, are `-EPERM` before FAT. `hands`, `twin`, and `hand` stay refused. Cairn leaves first, exact measure, ATA re-read + LBA0; book names skip the cairn when a KINDLOG slice is named, then KINDLOG when live; a named slice that is not live paints `the log is dark` and returns `-ENODEV` for those names, never FAT. Other names, if missing from the cairn, the FAT volume's **root** — WRITE(10) each sector, wait, READ(10) compare, KINDLING `85C7-AA81` only. FAT32 creates a missing or empty root file of `len` (LFN + 8.3), and grows or shrinks a present file to `len`. FAT16 re-inks same measure only (`-EPERM` + glass `the leaf is the wrong measure` on a size change; `-ENOENT` if missing). Wrong volume → `-EPERM`; no cairn and no volume → `-ENODEV`; verify / no cluster / dir full / a short FAT chain on the write → `-EIO`. A cairn re-ink looks up kind 0. A spark cannot `stow` a kindled name, so that name is not created as a FAT file. Cap 1 MiB.) |
| 10 | `read` | `rdi` = fd, `rsi` = buf, `rdx` = len | bytes or `-errno` | done on fd 0 (PS/2 ASCII **or** USB HID boot keyboard); other fd → `-EPERM`; neither 8042 nor xHCI kbd → `-EAGAIN`; blocks until a byte when live. Polls the 8042 data port and the xHCI event ring; `hlt` only when the PIT is armed (EFI has no IRQ0, iron IRQ1 often dies after ExitBootServices). USB boot kbd live → 8042 scancodes are drained, not pushed (same laptop key must not land twice). A glyph is held until that key is up. Dark — the spark `write`s if the glyph should show (`keeper` echoes the name; the word echoes as `*`; glass `0x08` is backspace) |
| 11 | `roll` | `rdi` = buf, `rsi` = len (≥ 256) | count or `-errno` | done. Copies occupied keeper **names** (32-byte records, never verifiers) after unsealing `hands` and `twin` and comparing them. Empty / wax / a lone leaf → `0`. Two live seals that disagree → glass `the book is split`, `-EIO`. AES-NI or RDRAND miss → `the book stays shut`, `-ENODEV` |
| 12 | `enlist` | `rdi` = name, `rsi` = word, `rdx` = confirm (NUL-terminated) | `0` or `-errno` | done. Confirm mismatch / empty → `-EINVAL` (no glass; `keeper` compares first and writes `the second word is a stranger`). Duplicate → `that hand is taken`, `-EEXIST`. Full (8) → `the book is full`, `-EPERM`. Seals both leaves with fresh nonces, then tries `hand` (a miss there is quiet and does not fail the call). A stow miss of the seals paints `the ink will not hold` and waxes both leaves so the next `roll` is empty. KINDLING `85C7-AA81` on KINDLOG (fixed LBAs; FAT is the ESP). Spark then writes `the name is cut` / `the word sleeps in the twin` |
| 13 | `choose` | `rdi` = name, `rsi` = word | `0` or `-errno` | done. Verifier match returns 0 and tries to ink `hand` (a miss there is quiet and does not fail the call). Spark writes `this fire knows you`. Miss → `the word fails`, `-EPERM`. Split refuses |
| 14 | `dismiss` | `rdi` = name, `rsi` = word | `0` or `-errno` | done. Last live keeper → `the last hand stays`, `-EPERM`. Wrong word → `the word fails`. Clears the slot and reseals both leaves. Spark writes `that name is given back` |
| 15 | `cast` | — | never | done: glass `the fire is recast`, then 8042 pulse (`out 0x64, 0xFE`), PCI reset (`0xCF9`), then a triple fault. `ingle` knocks this on **`r`** at the greeting and after the fire is lit; `leaf` on **`r`**; `keeper` on **`r`** at the hall menu. **`q`** still smoors (`exit 0`). |

Anything else → `-ENOSYS`. Wrapping keys never leave the kernel. There is no generic cipher house call this sitting.

## Ring-3 init (first Gleam light)

`gleam_init` (in-kernel, CPL3): `write` → `yield` → `exit(0)` via `int 0xE0`.
Entry via `iretq` (`SS/RSP/RFLAGS/CS/RIP` = `0x23` / private 16 KiB stack /
`0x202` / `0x1B` / `gleam_init`). GDT carries UCODE `0x18` / UDATA `0x20` (DPL 3)
+ TSS `0x28` (RSP0 = kernel cup, IST1 = double-fault stack). Tale/init still
ride the shared all-U/S map; `spawn` clones CR3, strips U/S from kernel 2M
leaves, and grants user only the spark + its cup (guard not-present, APIC
supervisor). PIT IRQ0 ticks (100 Hz) via LAPIC virtual-wire
(EN + LINT0 ExtINT, programmed post-well where the window is mapped and
verified by readback — a dead timer fails the self-test instead of hanging);
#DF rides IST1. `init` proves the whole path: `write` → `yield` → `sleep 50`
→ `time` advanced → `init slept` → `exit(0)`. Two inline-asm laws
this gate paid for: entry addresses ride fixed regs (never `in(reg)`, which
may pick RSP), and symbol addresses load via `lea` (there is no push-imm64 —
`push {sym}` pushes the qword AT the symbol).

## Test

Feature `house-test` (like `trap6`): after the well+cup, the kernel knocks
from ring 0 — direct `dispatch()` + real `int 0xE0` — and prints
`kindling: house ok`. Null `spawn` must be `-EPERM`; a missing name is
`-ENODEV` or `-ENOENT`. Feature `spawn-test` then looses `ember` on a
private CR3: `kindling: spawn ok`, ember kindles `wick`, the second-leaf,
`stayed`, `gleam exit 0`. Packed with `splanc` instead, ember kindles that
`ud2`: `kindling: trap 6`, `the spark went out`, `gleam exit 1` — `stayed`
is a lie.
Feature `gleam-test` looses a rustc spark: `kindling: gleam ok`, `the rust is lit`, `the glass is ours`, `gleam exit 0`. House `flush` presents, then paints the glass line; a miss there is `gleam exit 1`. Grant stays `-EAGAIN`.
Feature `ingle-test` looses `ingle`: `kindling: ingle ok`, the spark writes
`ingle`, kindles `keeper` when that spark is present, greets an inked `hand`
after last word 0, `read` waits: Enter yields `the fire is lit`, `r` recasts,
`q` smoors. Then `ingle` kindles `gleam` once (flush proof; a miss is quiet;
a last word other than 0 fails), then `bud` once (grow proof; a miss is quiet;
a last word other than 0 fails), then `pane` once (tiny TUI; a miss is quiet;
a last word other than 0 fails), then `leaf` once (a miss is quiet). A last
word ≥ 0 from `leaf` writes `the light remains`. `read` until `q` (smoor) or
`r` (recast). A miss of `keeper` is quiet. A last word other than 0 does not
light the fire. `pane` writes `the pane is open`, flushes a form-feed frame
on the left glass, reads until `q` (`the pane is shut`, `exit 0`) or `r` (recast).
A guest trap after open is a miss (`-EIO`).
Feature `leaf-test` looses `leaf`: `kindling: leaf ok`, the spark gleans
`LEAF`, writes the page, `read` waits for `q` or `r`.
Feature `tale-test` on EFI (`efi-stow`) looses `tale` against a FAT slate:
`kindling: tale ok`, first boot `stowed` / `ink holds`, second boot of the
same usb-storage image `kept` / `ink holds` (never `stowed`). The volume
serial is KINDLING `85C7-AA81`. Cairn has `tale` + `first-leaf`; the slate
lives on the volume root.
Happy path (no `*-test` feature) lights `ingle` when the cairn has it
(`kindling: ingle ok`, then the spark). Missing cairn is a quiet halt.
The paved serial still prints `cerne-fw / cerne-ld / fae-kernel / still only a spark / well …` first.
