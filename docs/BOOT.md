# Boot — the column

```
firmware (cerne-fw.asm) → loader (cerne-ld, LBA 1..32 of the disk) → kernel (start)
someone else's UEFI     → our BOOTX64.EFI                          → start
```

Limine remains an optional hybrid ISO until you get bored of it.

## Our firmware (`make serial-fw`)

QEMU `-bios fw/cerne-fw.bin` (64KiB, reset at `0xFFFF0`) with the boot disk
(`kindling.img`, cast by `make image`). Serial:

```
cerne-fw
cerne-ld
fae-kernel
kindling: still only a spark
```

No Limine. No OVMF. No `-device loader` — nothing is cheated into RAM. The
chain earns every byte:

1. **firmware** reads LBA 1..32 of the disk to `0x9000` and checks the slot
   trailer `'LDOK'` that `scripts/mkimg.py` writes as the last four bytes.
   Those bytes do not checksum LBA 1..31. A finished read with the trailer
   still jumps.
2. **loader** (`ld/cerne-ld.asm`, self-contained: own ATA PIO, own serial)
   reads the KMAP (LBA 0), loads the kernel straight to `0x200000`, checks
   its XOR and `'KNDL'`, jumps `0x200004`.

Disk: `LBA 0` KMAP · `LBA 1..32` loader (16KiB slot) · `LBA 33..` kernel ·
cairn (ingle + leaf + `LEAF`, when packed). `make image` lays `--spark ingle`
`--spark leaf` `--leaf LEAF` and writes `spark/cairn.bin`. After the well, the
happy kernel lights `ingle` when the cairn has it; missing cairn is a quiet
halt. After the fire is lit, `ingle` kindles `leaf`. `r` recasts (`cast`) at
the hall, at the greeting, and after the fire is lit; `q` smoors.
Contracts in `docs/FIRMWARE.md`. RAM size is CMOS (this ROM *is* the BIOS —
there is no `int 0x15`). First glyph is Lilac (VGA 13 + serial `ESC[95m`).
`make hearth-see` opens a window.

The hand path is blessed: `nasm -f bin fw/cerne-fw.asm -o fw/cerne-fw.bin`,
`nasm -f bin ld/cerne-ld.asm -o ld/cerne-ld.bin`, `make steel`, then
`python3 scripts/mkimg.py` and QEMU `-bios … -drive if=ide,…` as in
`make kindle`. Same fire. `strings` on the ROM hides two murmurs (`kindling
remembers the reset`, `the jump is the vow`) — they do not print on serial.

On q35 there is no legacy IDE behind `0x1F0`; attach one (`-device
piix3-ide …`, see `scripts/audit-kindle.sh`) or the firmware honestly reports
`cerne-fw: no disk`. On pc the chipset already has the ports.

## Our EFI (`make serial-uefi`)

OVMF (other people's firmware, QEMU's copy of EDK2) loads **our** `BOOTX64.EFI`. Serial / ConOut:

```
cerne-efi
\  |  /
 \| |/ 
---+---
 / | \ 
/  |  \
Grove
image
cairn
gop
exit
fae-kernel
kindling: still only a spark
```

`make serial-uefi` copies `EFI/BOOT/CAIRN` next to `BOOTX64.EFI`. A missing
cairn skips the `cairn` line; Grove still paints, then the glass says
`kindling` (from `show`) and `no ingle`. After the well, `ingle` runs when
the cairn planted. The well maps the PE and GOP before `mov cr3` so a
high Insyde load does not freeze the pre-EBS picture. After the well,
xHCI is taken (USBLEGSUP, halt, reset, run); glass names the step:
`xhci`, then `usb kbd` when a HID boot keyboard is queued (root port
or one hub hop). Miss is `no xhci` (no PCI class `0x0C0330`) or
`xhci` then `no usb` (HC ran, no keyboard). After `tick`, `msc` when a
BOT mass-storage device answers READ CAPACITY (every root port and hub
child is scanned; HID does not stop the walk). After `msc`, `store` paints the table (`mbr` / `gpt` / `disk`), block size,
LBA count, and a word per partition (`fat` / `kindlog` / `empty` / `other`)
with type hex, start LBA, and sector count (`docs/STORE.md`). Then `fat` when a FAT arm
was claimed (`no fat` if none). After HCRST the ports
settle on the clock and are scanned twice so a late CCS (the boot stick)
is seen. Port waits are milliseconds. PED is write-1-to-clear: an ack
must not write 1 to it or the port disables. EP0 control TDs match
xHCI 1.0 (TRT IN=3, separate Setup/Data/Status TDs, first TRB held).
Miss names the step: `no ccs` (no connect), `no rst` (connect, reset failed),
`no addr` (reset, Address Device failed), `no desc` (addressed, no
GET_DESCRIPTOR), `no bot` (no BOT interface), `no cap` (READ CAPACITY
failed).

ConOut (the laptop panel) carries `cerne-efi`, the Grove sigil, `image` /
`cairn` / `gop` / `exit`. COM1 carries `fae-kernel` and the well line. OVMF
mirrors ConOut onto QEMU serial; IdeaPad does not.

## Limine ISO (`make serial`)

BIOS or UEFI firmware → Limine → ELF at higher-half. Crutch. Same `start()`.

## Host

`GNU make`, `python3`, `qemu-system-x86_64`, `nasm`, `llvm-objcopy`,
`edk2-ovmf`, `libisoburn` (for the Limine ISO). Nightly Rust with
`x86_64-unknown-none` and `x86_64-unknown-uefi`. Ubuntu 26.04 ships
`/usr/share/OVMF/OVMF_CODE_4M.fd` and `OVMF_VARS_4M.fd`. The makefile looks
for `/usr/share/edk2/x64/OVMF_CODE.4m.fd` and `OVMF_VARS.4m.fd`.
