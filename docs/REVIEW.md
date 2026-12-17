# Review — Kindling `eee2c1c`, then Bulwark `97b6376`

17 December 2026. Read as the findings on those commits. Later commits
say what they changed. This page does not claim those findings are closed.

Kindling is our own small system: firmware, loader, kernel, and the little
programs called sparks. It is not a Linux stand-in. Bulwark, on that date,
is a separate Linux program. It does not run inside Kindling.

## Kindling

Eight sparks can sit on the list, plus the hearth. Every core the machine
reports is started. Pixie, Siren, Goblin, and Bulwark, as they exist in
their own repos, are Linux or Windows programs. They do not fit in a spark.

### Break

Two cores share one notebook of who is running. The list of eight is real.
The walls between programs are still one current name, one parent name, one
memory check, one keyboard, one disk, and one screen. A spark on a second
core is checked as whoever the first core last wrote down. It can be handed
that program's files, or it can be told its own memory is illegal. Two
programs writing the disk at once can tear the book. The line
`kindling: cores 4` only shows that the cores woke up.

`wait` says the program is not here if another core already started it.
The program is still running. If a later `spawn` needs a free chair, a
finished program's last word is thrown away before anyone collects it.

`yield` can pull the next program and name it `task`. That name was handed
no files. The notebook has two seats, so a third program on the same core
overwrites the hearth's seat.

Entering a spark clears `GS`. After that, a core that is not the boot core
can no longer tell that it is not the hearth, and its exit walks the
hearth's chair.

### Wrong

The spark stamp key is `kernel/spark.key` in the public repo. Anyone with
that file can stamp a program the kernel will accept. A spark that is
already running still cannot read the key out of kernel memory. A person
who has the disk, or the GitHub file, can.

Personal files are scrambled with AES in a mode that does not notice edits.
The same scramble is reused every time that file is saved. Two saved copies
of the same name can be compared, and the difference falls out in the clear.
The keeper book itself uses a seal that does notice tampering. Wiping the
keeper leaves to zeros looks like a new empty book, and the next person
sets a new word. On a PC without AES or the random-number instruction,
those personal files stay readable and the book stays shut.

The BIOS path has these boot holes. The loader trusts the last four bytes
`LDOK` and does not check the rest of its own slot. A cairn bigger than
1 MiB is copied on top of the kernel after the kernel checksum has already
passed, and the cairn's size is outside that checksum. A kernel length of
zero also passes the checksum, then the check walks off the map until the
firmware stops it. The A20 step can write port `0x92` bit 0 back, which on
some real PCs resets the machine during boot. RAM past 3 GiB is invisible,
and a wrapped CMOS memory count makes the loader store into a page that
was never mapped. Loader ATA is 28-bit, so a sector past 128 GiB is read
from the low alias.

### Note

The clock counts time. It does not take a core away from a program that
never yields. On one core, that program keeps the core until it exits.
Other cores can run other programs that are waiting on the list.

`grant` stays shut on purpose. USB writes only the stick whose serial is
`85C7-AA81`. There is still no picture glass for real apps, no network, no
folders, no users, and no install key. A pointer from a spark is checked
against that spark's own memory when the notebook says a spark is current.
Grove names can be read and cannot be written. A spark only gets the leaves
it was handed.

Comments and a few manual sentences still describe the older world, where
`spawn` ran one program and returned its last word.

## Bulwark

Public commit `97b6376`. Two halves. `glass/` is the screen lock. `house/`
is the ward: Aegis is the front-door wall, Purity is a photo of files,
Sentinel lists open ports, Ward looks for suspicious processes. It needs
Linux, nftables, and a sudo password to raise or drop the wall. Install
does not raise the wall by itself. There is no wire, no download room, and
no honeypot in this repo. It cannot be Kindling's front door until Kindling
has a network and a place for a program this size.

### Break

The screen lock asks `/tmp/hearth.sock` before the real password check, and
it sends the typed password to whoever answers there. If that socket says
yes, the screen opens and the real check never runs. If it says no, the
real password is rejected. A program on the same machine can sit on that
socket.

If the keyboard grab fails, the lock still continues. The black picture can
be up while keys fall through to the window underneath. The pointer grab is
checked. The keyboard grab is not.

SAFE means a firewall table with Bulwark's name exists, a photo exists, and
the hunts are quiet. The mood code refuses SAFE when that table is missing
or when it cannot look. It does not read the rules back. A table with that
name and a wide-open policy still counts as the wall being on. A second
table elsewhere on the machine is invisible to the mood.

### Wrong

Raising the wall runs, as root, whatever file was just launched, after the
sudo password. It does not insist on one fixed system copy. The project's
own trust note lists that as still undone.

The policy that comes back on boot starts as a file in the user's home. A
program running as that user can edit it. `confirm` saves that file.
`install --system` copies it into the root place, and the boot service
applies it.

The desktop wall drops strangers knocking, and it allows every connection
going out. SSH is closed. UDP port 67 is open on purpose, for a bulb's
DHCP. A program already on the machine can still call out. Seal is an X11
client. A Wayland session gets no lock from this code.

### Note

The password for the wall is handed to sudo and is not written into a
Bulwark file. The screen-lock password is also handed to the hearth socket
and to PAM. The mood line is honest about a missing wall. Bulwark asks
Linux to filter packets. It does not carry its own network stack.
