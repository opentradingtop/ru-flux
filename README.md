# Ru Flux

**A 64-bit operating system with its own kernel, written from scratch and moving to Rust piece by piece.**

Version **0.8.9** · Created by **Tony Fluxá** · License **0BSD** · [Website](https://opentradingtop.github.io/ru-flux/) · [Download](https://github.com/opentradingtop/ru-flux/releases/tag/v0.8.9)

Ru Flux is not based on Linux, BSD or any other existing kernel. Boot loader, kernel, drivers, window manager,
network stack, cryptography and applications are original code. It is the big brother of
[ZunzúnOS](https://github.com/opentradingtop/zunzunos) 2.20, a from-scratch OS written in C: Ru Flux replaces its C
modules one by one with Rust modules that export the same symbols, so the system boots and works at every step of the
migration. Today the tree holds about 54,800 lines of Rust and 48,000 lines of C.

The user interface is bilingual (Spanish and US English, switched with one click on the flag in the panel).

![Ru Flux start menu (QEMU, English UI)](docs/screenshots/qemu-start-menu.png)

## Tested on real hardware

Ru Flux has run on these real devices:

### Lenovo ThinkPad X220 (Core i5-2520M, 2 cores / 4 threads)

- Boots from a USB stick in **BIOS and UEFI** mode, and has been installed on the internal disk.
- **All 4 hardware threads** in use; the built-in `estres` stress test finished with 0 errors.
- **WiFi**: Intel Centrino Advanced-N 6205 with Ru Flux's own driver, WPA2, connected from boot.
- **Ethernet** (Intel 82579), the ThinkPad **dock** (its USB hub and network come and go cleanly).
- **Firefox** browsing the web over WiFi, inside Ru Flux, stable in long sessions, and **updated from inside the system**.
- **Touchpad** used as a pen to **sign PDF documents with a finger**.
- USB keyboard and mice, USB sticks, battery level and charge limit, sound, internet radio.
- A USB **GPS receiver** (u-blox 7) in the GPS program and in Firefox (Web Serial).

### Lenovo ThinkPad Edge (Core i3 U 380, 2 cores / 4 threads)

- Boots from a USB stick in BIOS mode.
- **WiFi**: Intel Centrino Wireless-N 1000, with the same driver.
- **Built-in webcam**: photos and video in the Camera program.
- **Two- and three-finger touchpad gestures**, and updating Firefox from inside the system.

### Samsung ML-1640 laser printer

- Printing over USB with Ru Flux's own Samsung SPL2 driver (600 dpi and 1200 × 600 dpi), from the system print dialog.

Everything is also tested in QEMU, with an automated regression suite that drives the GUI with keyboard and mouse.

## Features

| Area | What is there |
|---|---|
| Boot | BIOS (own MBR boot code) and UEFI (`BOOTX64.EFI`) on the same USB stick |
| Kernel | x86-64, preemptive multitasking, threads, isolated processes in ring 3, demand paging, **multi-core (SMP)**. Memory, tasks, interrupts, PCI, input and the window manager are already in Rust |
| Desktop | Compositing window manager, **4 virtual desktops**, Alt+Tab, start menu, desktop icons, right-click menus, recycle bin, **touchpad gestures** (two-finger scrolling, three-finger zoom), daylight saving, time zone and Internet time handled automatically |
| USB | xHCI, EHCI and UHCI, hubs, hot-plug, keyboards, mice, tablets, gamepads, storage, printers, serial adapters (CDC-ACM, FTDI, PL2303, CP210x, CH340), UVC cameras — the USB stack is written in Rust |
| WiFi | Own Rust driver for the Intel Centrino 6205, 1000, 6200 and 6300, own WPA2 (CCMP) implementation, saved networks |
| Network | Own TCP/IP stack (ARP, IPv4, ICMP, UDP, TCP, DHCP, DNS), Intel e1000/e1000e/8257x/I217/I218, Realtek RTL8139/8168/8169, virtio, USB Ethernet (CDC-ECM), Android (RNDIS) and iPhone USB tethering |
| Security | Own cryptography (SHA-2, AES-GCM, X25519, ECDH/ECDSA P-256/P-384, RSA) and TLS 1.3 / 1.2 client with Mozilla's root certificates; **network guard** (per-program firewall with a connection log); optional AES-256 encryption of user data; encrypted **password keychain** opened with the administrator's PIN |
| Linux programs | **Polen**, a Linux x86-64 system-call layer with its own Wayland server, runs an unmodified **Firefox ESR** (not included, built with a script). A built-in updater checks Alpine's signatures and downloads only what changed; if a new version does not open, the system goes back to the last one that worked |
| Windows programs | **Néctar** runs simple 32- and 64-bit `.exe` programs with its own PE loader and Win32 subset |
| Office | **Writer** (DOCX and ODT, export to PDF with form fields; rewritten in Rust), **PDF reader** with form filling, annotations and **finger signature** (Rust), Sheet, Present, Planner, Editor, Calculator, Contacts (vCard and CSV) |
| Printing | Print dialog with preview and "Save as PDF"; Samsung SPL2 (ML-1640, ML-2240), IPP Everywhere / AirPrint, PCL 5 and PostScript printers |
| Media | Camera program (photos, video with sound), music player with library, equalizer and own MP3 decoder, recorder with own MP3 encoder, internet radio |
| Children | **Children's mode**: a separate session limited to the chosen programs and websites, enforced by the kernel, and a **School** with maths, English, Spanish, geography, computing and learning games for ages 8 to 14 |
| Login | Administrator with a PIN or a guest session; optional **face login** with an own recognizer (no neural networks) |
| Files and rescue | FAT12/16/32 and exFAT read/write; NTFS, ext2/3/4 and ISO 9660 read-only; MBR and GPT; data rescue, undelete, disk imaging and cloning, Windows crash forensics |
| More | Own JavaScript engine (Colibrí), terminal with about 75 commands, file manager, system monitor with per-core and memory-bus graphs, GPS program, local network with shared folders and printers, remote desktop, AI chat client that can also run small **local language models** on the CPU, **ESCAQUE** (chess with a trainer and lessons), games |

## Screenshots

English UI, Ru Flux 0.8.9 in QEMU:

| About | System monitor (4 cores) |
|---|---|
| ![About Ru Flux](docs/screenshots/qemu-about.png) | ![System monitor](docs/screenshots/qemu-system-monitor.png) |

| ESCAQUE, chess with a coach | School: geography |
|---|---|
| ![ESCAQUE](docs/screenshots/qemu-escaque.png) | ![School](docs/screenshots/qemu-school.png) |

| Terminal |
|---|
| ![Terminal](docs/screenshots/qemu-terminal.png) |

Real ThinkPad X220, earlier 0.x builds, Spanish UI:

| Desktop | Writer and the virtual desktop switcher |
|---|---|
| ![Desktop on the X220](docs/screenshots/x220-desktop.png) | ![Writer on the X220](docs/screenshots/x220-writer-virtual-desktops.png) |

| File manager | Settings |
|---|---|
| ![Files on the X220](docs/screenshots/x220-files.png) | ![Settings on the X220](docs/screenshots/x220-settings.png) |

## Current limitations

Ru Flux is an experimental, pre-1.0 system. Please read this before trying it.

- **Few real computers tested.** Beyond QEMU, Ru Flux has only run on ThinkPad X220 and ThinkPad Edge laptops. Other PCs may
  boot, but many devices will have no driver. Try it from a USB stick, and do not install it on a computer with data you need.
- **x86-64 PCs only.** No Apple Silicon Macs and no ARM. The 32-bit PC and Raspberry Pi 2 builds still in this tree
  are ZunzúnOS 2.20 (C), not Ru Flux.
- **The move to Rust is not finished.** Many kernel parts and most applications are still in C. Multi-core uses a
  single kernel lock: programs run in parallel on every core, but only one core is inside the kernel at a time.
- **WiFi works only with a few Intel Centrino cards** and WPA2-Personal (AES/CCMP). The 6205 and the 1000 have been used on
  real laptops; the 6200 and 6300 are written but untested. The Realtek RTL8188CE is not supported.
  WPA3-only, WPA2-Enterprise and TKIP networks are not supported yet. The driver polls the card instead of using
  interrupts. Intel's firmware is **not included**: it has to be copied to the USB stick separately (see below).
- **No graphics acceleration.** Everything is drawn by the CPU, so heavy web pages and maps in Firefox can be slow.
  No DRM-protected video.
- **No suspend or hibernation.**
- **Secure Boot must be disabled**: the UEFI loader is not signed.
- **Face login has only been verified with an emulated camera.** It is a convenience, not extra security: the camera has no infrared or depth sensor, and
  the PIN always works.
- **No web filter is infallible.** The children's mode does not replace an adult, and its school contents have not been
  reviewed by a teacher.
- **Firefox is not part of Ru Flux.** It has to be packaged with `tools/polen/firefox.sh`, which downloads Firefox ESR
  and the Alpine Linux libraries it needs, and it needs 2 GB of RAM.
- No writing to NTFS or ext; no HFS+ or APFS. No Intel I219 Ethernet, no I2C touchpads, no USB OHCI controllers.
- Writer slows down with documents of hundreds of pages.
- The build has only been used on macOS.
- The detailed documents in `docs/` and the code comments are in Spanish.

## Build and run

Requirements on macOS: the system `clang`, `brew install lld qemu`, and the Rust toolchain pinned by the build
(Ru Flux uses no third-party crates, only Rust's `core`, compiled from source):

```bash
rustup toolchain install 1.100.0 --component rust-src
```

Build the disk image:

```bash
make
```

Run it in QEMU (BIOS):

```bash
make run
```

Run it in QEMU (UEFI):

```bash
make run-uefi
```

Rust unit tests and the full GUI regression suite (it takes over an hour):

```bash
make rust-probar
```

```bash
tools/regresion.sh
```

## Put it on a USB stick

**This erases the whole USB stick.** Without arguments the script lists the external disks; then pass the one to use:

```bash
tools/grabar-usb.sh
```

```bash
tools/grabar-usb.sh /dev/diskN
```

For WiFi, copy Intel's firmware for your card, `iwlwifi-6000g2a-6.ucode` (6205), `iwlwifi-1000-5.ucode` (1000) or
`iwlwifi-6000-4.ucode` (6200 and 6300), from the
[linux-firmware](https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git) project, and its license
file to the folder `ZUNZUN/FIRMWARE/` on the stick.

To boot on a PC: open the boot menu (F12 on ThinkPads; F10, F9, F8 or Esc on others), pick the USB stick, and disable
Secure Boot if you boot in UEFI mode.

## License

Ru Flux is released under the **0BSD** license (see [LICENSE](LICENSE)): anyone may use, copy, modify and sell it
without asking permission. The exceptions are listed in [NOTICE](NOTICE): the SeaBIOS VGA font (LGPL 3.0), Mozilla's
root certificates (MPL 2.0), the Liberation font subsets (SIL OFL 1.1), the DejaVu Sans subset (Bitstream Vera and Arev
licenses) and Rust's `core` library (MIT / Apache 2.0).

The face recognition weights (`rust/cara/modelo.bin`, `rust/cara/quien.bin`) contain no photos; they were learned from
two research collections that are not distributed here, the BioID Face Database and "The Database of Faces" by AT&T
Laboratories Cambridge. Please check their terms before any commercial use.

The WiFi driver is original code; OpenBSD's `iwn` driver (ISC license) was consulted for the card's bring-up order and
data layout, but none of its code was copied.

## Author

Ru Flux and ZunzúnOS are created by **Tony Fluxá**, who designs them, directs their development and tests them on real
hardware. They are developed with the help of AI.
