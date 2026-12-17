![Kindling hero](assets/hero/kindling.svg)

# Kindling 🔥

x86_64 kernel we write. The pink suite is userspace. Creature name: **Kindling** — you light kindling, not the log. Lighting tools *are* the build tools (`make help`: flint, steel, tinder, hearth, kindle).

Status: research kernel, boots QEMU BIOS/EFI and iron (IdeaPad). For: osdev readers. Not for: daily driver, Linux ABI, production.

Phase 1 (memory: kindle well + cup-stack) is green. House light (G15–G61) is on: CPL3 `write`/`exit`/`read`, tale, stow, spawn that returns (ember kindles wick; the light remains; a miss on the cairn gathers from the volume root), guest traps smoor (`the spark went out`), Grove on the right of the glass with log text on the left, `ingle` greeter on the paved BIOS and EFI boots (kindles `keeper`, greets an inked `hand` after a choose, kindles `gleam` after the fire is lit, then `bud` (grows FAT `page`), then `pane` (tiny TUI on the left glass), then `leaf`, writes `the light remains` when that spark smoors), USB HID boot keyboard into house `read` (root or one hub hop), one clock (`sleep`/`time` are ms on EFI too), USB MSC BOT enumerate (READ CAPACITY, glass `msc`) and READ(10) of a FAT boot sector (glass `fat`, MBR/GPT walk), `glean` of a named leaf from the volume root, `stow` of a named leaf onto that root (WRITE(10)+reread, KINDLING `85C7-AA81` only; FAT32 creates, grows, or shrinks a root leaf), spark `leaf` tells that page and waits for `q`, the book (`hands`/`twin`) keeps keepers behind AES-256-GCM twins, and the hall answers (`the name is cut`, `the word sleeps in the twin`, `this fire knows you`). No-Light `exit` paints `kindling: gleam exit N` on the glass. Gleam ELF (rustc `no_std`, house calls) is in; `flush` paints the glass a TUI owns (form-feed homes the left pane); Linux ELF stays later; `grant` stays shut.

## Look

![make kindle serial boot](assets/screenshots/kindle-serial.png)
![Kindling boot recording](assets/screenshots/kindle-boot.gif)
![Guest VGA via VNC — palette + cursor only](assets/screenshots/kindle-vga.png)

The VGA frame is honest: this QEMU has no GUI backend, so the shot comes
from its VNC server. Firmware loads an 8×16 into plane 2, then draws
`docs/identity/logo.txt` in lilac on night.

## What this is

The column: **firmware (asm) → loader (asm, off the disk) → kernel (Rust)**. Gleam speaks house calls (`docs/HOUSECALLS.md` — `int 0xE0`: `yield`/`exit`/`write`/`sleep`/`time`/`glean`/`stow`/`spawn`/`flush` + shut `grant`); the first light runs at CPL3, the first spark tells a leaf and inks the slate, a spark runs on its own cup and CR3, and `spawn` puts a program on the list and returns (`docs/CAIRN.md`). The Linux table (`docs/syscalls.md`) is reference only.

- `fw/cerne-fw.asm`: 64KiB ROM, reset vector, GDT/IDT, VGA mode-3 by registers, 8×16 plane-2 font, PIC, CMOS RAM probe, 4K low pages + 2M rest through 3 GiB, FMAP, ATA PIO — reads the loader from the boot disk (LBA 1..32) and hands over in long mode when the last four bytes are `'LDOK'`. Those bytes do not checksum LBA 1..31. Our BIOS: no `int 10h` / `int 15h`.
- `ld/cerne-ld.asm`: the loader, self-contained (own ATA PIO, own serial). Reads the KMAP (LBA 0), loads the kernel straight to `0x200000`, checks its XOR and `KNDL`, jumps `0x200004`. `scripts/mkimg.py` casts the disk (`make image`).
- `kernel/src/`: `no_std` crate — `start`, `mm` (own page tables, bump well + frame pool, cup-stack, realms with guard), `gdt` (UCODE/UDATA + TSS), `idt` (house vector `0xE0`, PIT `0x20`, IST1 #DF), `house` (Gleam gate + CPL3 `init`), `timer` (PIT 100 Hz, BIOS), `cpu` (FPU/SSE, PIC), `fw_main` (BIOS path), `efi_main` (our `BOOTX64.EFI`), Limine entry.
- Borrowed, attributed, not vendored: Limine bootloader (`v10.x-binary`, cloned at build) and OVMF/EDK2 (host QEMU firmware). The paved path (`make kindle`) uses neither.

See [docs/BOOT.md](docs/BOOT.md), [docs/FIRMWARE.md](docs/FIRMWARE.md), [docs/BELOW.md](docs/BELOW.md), [docs/REVIEW.md](docs/REVIEW.md), [docs/identity/IDENTITY.md](docs/identity/IDENTITY.md), [docs/lore/kindling.md](docs/lore/kindling.md), [docs/handoff.md](docs/handoff.md).

## Build

```text
GNU make, nasm, python3, qemu-system-x86_64, llvm-objcopy
edk2-ovmf — Ubuntu 26.04 ships /usr/share/OVMF/OVMF_CODE_4M.fd and
  OVMF_VARS_4M.fd; the makefile looks for
  /usr/share/edk2/x64/OVMF_CODE.4m.fd and OVMF_VARS.4m.fd
rustup nightly (x86_64-unknown-none + x86_64-unknown-uefi)
xorriso — only for the optional Limine ISO
```

```bash
cd ~/kindling
make help           # how one lights Kindling
make kindle         # OUR firmware + kernel. No Limine. No OVMF.
make serial-uefi    # OVMF → our BOOTX64.EFI
make serial         # Limine ISO (optional crutch)
make audit          # 256/8/4/1G/1025M/2G/none/wrong/lilac/q35
make below          # full below gate (audit+trap+fmap+fw-trap+efi+efi-ingle+efi-usb+efi-usb-hub+efi-msc+efi-leaf+efi-stow+efi-keeper+efi-sleep+efi-glass)
```

`limine/` is cloned at build time, not vendored. Build artifacts (`fw/cerne-fw.bin`, `kernel/*.bin`, `kernel/BOOTX64.EFI`, `esp/`, `ovmf_vars.fd`, `*.iso`, `target/`) never go in git.

## Still open

True on `fe1ab235`. `make audit` and `make below` do not build these shapes.

- A live spark may only hand Kindling an address in its own image or its cup. A kernel address returns `-EFAULT`. Spark pages are wiped on the way in and on the way out.
- The seal key is a random hall key. Each keeper's word hides it (PBKDF2-HMAC-SHA256, 256 rounds, XOR). The hall asks for a word before it lists names. A seal built from the old public recipe does not open and does not become a new keeper. 716 zero bytes, or a missing leaf, is still an empty book (that is also what a full wipe looks like). A spark still cannot `stow` `hands` / `twin` / `hand` or `glean` the seals. The GCM tag check is real.
- Three places, still flat names. The first spark and a spawned one may only pass an address in their own image or cup (`-EFAULT` otherwise). **Grove** (`grove`, `bulwark`, `seal`, `seal-login`, `seald`, `pixie`, `siren`, `goblin`, `knock`, `mourama`, `kur`, `magpie`, `fairy`, `fairy-lantern`, `spellbook`, `hearth`, `rift`, `scroll`) may be gleaned and refuses `stow`. A Grove name does not hand that spark the person's leaves. **Hand** leaves are only the ones a spark was handed (`ingle` and `keeper` get `hand`, `bud` gets `page`, `leaf` gets `LEAF`, `tale` gets `first-leaf` and `slate`, `wick` gets `second-leaf`). `spawn` of a hand leaf is `-EPERM`. **Kindled** is a program that is not Grove (the house sparks, and any cairn kind-1 name, even with a bad record xor): `glean` and `stow` are `-EPERM`. `spawn` kindles a good one whose mark matches, returns `-EIO` when the xor is wrong, and `-EPERM` when the mark is stale. The mark is HMAC-SHA256. The key is in the kernel, not in the name. Eight programs can be alive, plus the hearth, and every core the machine reports is started. `spawn` puts a program on the list and returns. `wait` collects its last word, and stays until a program another core already started has finished. `yield` on the hearth switches to the next program under that program's own name. A program on another core keeps that core when it yields. On one core, a program that never yields keeps that core until it exits. Each core keeps its own name and memory check. House calls take one turn at a time so two cores cannot tear the book. A personal leaf is scrambled with the hall key while the book is open (AES-256-CTR, same length). That key is not the spark mark. No keeper yet, and the leaf stays plain. The book shut, and `glean`/`stow` of a personal leaf return `-EAGAIN`. Book names stay refused.
- `'LDOK'` is the last four bytes of the loader slot.
- A 1 MiB leaf in `scripts/mkimg.py` sector-pads to 2049 sectors. The loader refuses a cairn past 2048 sectors, so that image does not boot, and it does not cover the kernel.
- A FAT next-cluster number is not clipped to the partition. An early end on `glean` returns a short count. `load_fat` and a FAT `stow` still fail closed.
- A spark's `stow` of a kindled name returns `-EPERM` before FAT. FAT still refuses a Gleam ELF above 64 KiB before spawn's 256 KiB check.
- GPT stores a KINDLOG sector count of 0, so the slice is never named and book names fall through to FAT. MBR (Databar and the QEMU gates) keeps the count.
- CMOS counts that overflow the 32-bit sum saturate `ram_end` at 3 GiB. Memory above 4 GiB is still unread. Loader ATA is 28-bit. Fast A20 clears port `0x92` bit 0 before the write, and skips the write when bit 1 is already on.

## Layout

| Path | Role |
|---|---|
| `fw/cerne-fw.asm` | firmware + fused loader (reset vector) |
| `kernel/src/` | `no_std` crate (`start`, `mm`, `gdt`, `idt`, `cpu`, `house`, `fw_main`, `efi_main`) |
| `kernel/linker-fw.ld` / `linker-x86_64.ld` | fw (`0x200000`) vs higher-half link |
| `scripts/` | `audit-kindle.sh`, `below.sh`, `romsum.py` (IBM BIOS checksum) |
| `docs/BOOT.md` | Limine vs UEFI vs our firmware, QEMU flags |
| `docs/FIRMWARE.md` | ROM contract (RAM map, GDT, FMAP, traps) |
| `docs/BELOW.md` | below gate + house light G15–G61 |
| `docs/HOUSECALLS.md` | Gleam-only house calls (`int 0xE0`, not Linux) |
| `docs/CAIRN.md` | the cairn (leaves + sparks on disk, `glean`) |
| `spark/` | Gleam sparks (`ingle`, `gleam`, `bud`, `pane`, `leaf`, `keeper`, `tale`, `ember`…) |
| `docs/syscalls.md` | Linux ABI table (reference only — Gleam speaks house calls) |
| `limine.conf` | optional Limine menu |

## Law

- We write the kernel. We do not copy Linux source. We do not ship an Arch ISO and call it ours.
- A missing syscall returns `ENOSYS`. Silent success is a lie.
- Offline. No telemetry.
- Not inside `~/faeOS` kit git.

## Phases

0 serial hello → **1 memory (kindle well + cup-stack)** → house light (G15–G61) → `grant` / Linux ELF → 3 fork/exec → … suite as guest.

## License

MIT — see [LICENSE](LICENSE). Limine (BSD-2-Clause) and OVMF/EDK2 (BSD-2-Clause-Patent) are borrowed at build time, not redistributed from this repo.
