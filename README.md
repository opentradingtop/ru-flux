# Ru Flux

**English** · [Español](README.es.md) · [Deutsch](README.de.md)

**A 64-bit operating system with its own kernel, written from scratch and moving to Rust piece by piece.**

Version **0.9.26** · Created by **Tony Fluxá** · License **0BSD** · [Website](https://tonyfluxa.top/) · [Download](https://github.com/opentradingtop/ru-flux/releases/tag/v0.9.26) · Manual: [English](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Manual-EN.pdf), [Español](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Manual-ES.pdf), [Deutsch](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Handbuch-DE.pdf)

Ru Flux is not based on Linux, BSD or any other existing kernel. Boot loader, kernel, drivers, window manager,
network stack, cryptography and applications are original code. It is the big brother of
[ZunzúnOS](https://github.com/opentradingtop/zunzunos) 2.20, a from-scratch OS written in C: Ru Flux replaces its C
modules one by one with Rust modules that export the same symbols, so the system boots and works at every step of the
migration. Today the tree holds about 91,000 lines of Rust and 52,000 lines of C.

The user interface comes in three languages: Spanish, US English and German, switched with one click on the flag in the panel.

![Ru Flux start menu (QEMU, English UI)](docs/screenshots/qemu-start-menu.png)

## A 20-billion-parameter AI model on a laptop, with no Internet

On 2 January 2027, **LUMEN**, the AI program of Ru Flux, held a conversation with **GPT-OSS 20B**, a 12.1 GB mixture-of-experts
model, on a ThinkPad E560 with a dual-core Core i5-6200U and 16 GB of memory. It used only the processor and answered at
**about 2 tokens per second**. Nothing typed left the computer.

A mixture-of-experts model takes a lot of memory but reads only a part of it for each word, and that is what makes it
possible on such a computer. Loading it from a USB stick took 28 minutes; LUMEN can copy it to the internal disk.
LUMEN runs Llama, Qwen 2, 2.5 and 3, Qwen 3 MoE, Mixtral and GPT-OSS models in GGUF format, with its own engine. The manual explains it step by step.

![LUMEN (QEMU, English UI)](docs/screenshots/qemu-lumen.png)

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
- A USB **GPS receiver** (u-blox 7) in the GPS program, in Firefox (Web Serial) and in an installed web app.
- **Web apps** installed as programs from a single HTML file, used and uninstalled.

### Lenovo ThinkPad Edge (Core i3 U 380, 2 cores / 4 threads)

- Boots from a USB stick in BIOS mode.
- **WiFi**: Intel Centrino Wireless-N 1000, with the same driver.
- **Built-in webcam**: photos and video in the Camera program.
- **Two- and three-finger touchpad gestures**, and updating Firefox from inside the system.

### Lenovo ThinkPad E560 (Core i5-6200U, 2 cores / 4 threads, 16 GB)

- Boots from a USB stick in BIOS mode, with **screen brightness**, sound, battery and the special keys.
- **WiFi**: Intel Wireless-AC 3165 (2.4 GHz only), with Ru Flux's own driver. **Ethernet**: Intel I219-V.
- **Touchpad gestures** on its ALPS panel, and the TrackPoint.
- **LUMEN with GPT-OSS 20B**, at about 2 tokens per second.
- Not working: the built-in camera, Bluetooth and the card reader. The fingerprint reader reads, but cannot be used to sign in yet.
  Details, in Spanish, in [docs/THINKPAD-E560.md](docs/THINKPAD-E560.md).

### Apple MacBook Pro 15" (2009)

- Boots from a USB stick (hold Option) and from its internal disk.
- Built-in **keyboard, trackpad, lights, sound, webcam and wired network** (NVIDIA MCP79), with Ru Flux's own drivers.
- **WiFi**: Broadcom BCM4322, own driver, WPA2 on 2.4 GHz, with **Firefox** and video.
- How long it takes to start from USB depends on the stick: with a SanDisk Cruzer Blade, 0.9.26 reads the system (24 MB) in 1.1 seconds; with a PNY
  stick, 0.9.6 took 109. For slow sticks, 0.9.14 added a shortcut that has only been checked in QEMU so far.

### Samsung ML-1640 laser printer

- Printing over USB with Ru Flux's own Samsung SPL2 driver (600 dpi and 1200 × 600 dpi), from the system print dialog.

Everything is also tested in QEMU, with an automated regression suite that drives the GUI with keyboard and mouse.

## Features

| Area | What is there |
|---|---|
| Boot | BIOS (own MBR boot code) and UEFI (`BOOTX64.EFI`, also on Intel MacBooks) on the same USB stick. If the stick is unplugged by accident, the system waits for it and carries on when it is back |
| Kernel | x86-64, preemptive multitasking, threads, isolated processes in ring 3, demand paging, **multi-core (SMP)**. Memory, tasks, interrupts, PCI, input and the window manager are already in Rust |
| Desktop | Compositing window manager, **4 virtual desktops**, Alt+Tab, start menu, desktop icons, right-click menus, recycle bin, **touchpad gestures** (two-finger scrolling, three-finger zoom), daylight saving, time zone and Internet time handled automatically |
| USB | xHCI, EHCI, UHCI and OHCI, hubs, hot-plug, keyboards, mice, tablets, gamepads, storage, printers, serial adapters (CDC-ACM, FTDI, PL2303, CP210x, CH340), UVC cameras — the USB stack is written in Rust |
| WiFi | Own Rust driver for the Intel Centrino 6205, 1000, 6200 and 6300, the Intel 3165, and for the Broadcom BCM4322 (MacBooks from 2008 to 2010), own WPA2 (CCMP) implementation, saved networks |
| Network | Own TCP/IP stack (ARP, IPv4, ICMP, UDP, TCP, DHCP, DNS), Intel e1000/e1000e/8257x/I217/I218, Realtek RTL8139/8168/8169, NVIDIA MCP79/MCP89, virtio, USB Ethernet (CDC-ECM), Android (RNDIS) and iPhone USB tethering |
| Security | Own cryptography (SHA-2, AES-GCM, X25519, ECDH/ECDSA P-256/P-384, RSA) and TLS 1.3 / 1.2 client with Mozilla's root certificates; **network guard** (per-program firewall with a connection log); optional AES-256 encryption of user data; encrypted **password keychain** opened with the administrator's PIN |
| Web apps | An HTML file can be **installed as a program**, with its own icon, window, data and permissions. It runs on **Corola**, an own engine written in Rust (HTML, CSS, canvas, sound, network, camera, GPS, USB serial), without any browser. Uninstalling leaves nothing behind. A built-in converter turns code, or an AI's whole answer, into a working HTML app |
| Browser | **Flamboyán**, an own tabbed browser inspired by the way Firefox works, with no code from it: search-and-remember address bar, bookmarks, history, downloads, tracker blocking, per-site permissions, reader view and private tabs. Every page runs in its own process, confined by the kernel. Young, only checked in QEMU so far, and no WebGL, WebAssembly or MP4/WebM; see [docs/FLAMBOYAN.md](docs/FLAMBOYAN.md) |
| Linux programs | **Polen**, a Linux x86-64 system-call layer with its own Wayland server, runs an unmodified **Firefox ESR** (not included, built with a script). A built-in updater checks Alpine's signatures and downloads only what changed; if a new version does not open, the system goes back to the last one that worked. The complete **LibreOffice** suite can be installed from the Start menu (not included: each computer downloads it from Alpine Linux), and has been used on a real computer; see [docs/LIBREOFFICE.md](docs/LIBREOFFICE.md) |
| Windows programs | **Néctar** runs simple 32- and 64-bit `.exe` programs with its own PE loader and Win32 subset |
| Office | **Writer** (DOCX and ODT, export to PDF with form fields; rewritten in Rust), **PDF reader** with form filling, annotations and **finger signature** (Rust), Sheet, Present, Planner, Editor, Calculator, Contacts (vCard and CSV) |
| Printing | Print dialog with preview and "Save as PDF"; A5 booklets, with manual two-sided printing for one-sided printers; Samsung SPL2 (ML-1640, ML-2240), IPP Everywhere / AirPrint, PCL 5 and PostScript printers |
| Media | Camera program (photos, video with sound), music player with library, equalizer and own MP3 decoder, recorder with own MP3 encoder, internet radio |
| Children | **Children's mode**: a separate session limited to the chosen programs and websites, enforced by the kernel, and a **School** with maths, English, Spanish, geography, computing and learning games for ages 8 to 14 |
| Login | Administrator with a PIN or a guest session; optional **face login** with an own recognizer (no neural networks) |
| Files and rescue | FAT12/16/32 and exFAT read/write; NTFS, ext2/3/4 and ISO 9660 read-only; MBR and GPT; data rescue, undelete, disk imaging and cloning, Windows crash forensics |
| More | Own JavaScript engine (Colibrí), terminal with about 75 commands, file manager, system monitor with per-core and memory-bus graphs, GPS program, local network with shared folders and printers, remote desktop, **LUMEN**, an AI chat that runs **language models on the computer itself**, up to GPT-OSS 20B with 16 GB of memory, or uses a service of your choice, **ESCAQUE** (chess with a trainer and lessons), games |

## Screenshots

LibreOffice Writer in Ru Flux 0.9.26 (QEMU, English UI):

![LibreOffice Writer running on Ru Flux](docs/screenshots/qemu-libreoffice.png)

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

- **Few real computers tested.** Beyond QEMU, Ru Flux has only run on ThinkPad X220, ThinkPad Edge and ThinkPad E560 laptops and on one 2009 MacBook Pro. Other PCs may
  boot, but many devices will have no driver. Try it from a USB stick, and do not install it on a computer with data you need.
- **x86-64 PCs only.** No Apple Silicon Macs and no ARM. The 32-bit PC and Raspberry Pi 2 builds still in this tree
  are ZunzúnOS 2.20 (C), not Ru Flux.
- **The move to Rust is not finished.** Many kernel parts and most applications are still in C. Multi-core uses a
  single kernel lock: programs run in parallel on every core, but only one core is inside the kernel at a time.
- **WiFi works only with a few Intel cards and the Broadcom BCM4322**, and WPA2-Personal (AES/CCMP). The 6205, the 1000 and the 6300 have been used on
  real laptops; the 6200 is written but untested, and the 3165 (ThinkPad E560) works on 2.4 GHz only. The Realtek RTL8188CE is not supported.
  WPA3-only, WPA2-Enterprise and TKIP networks are not supported yet. The driver polls the card instead of using
  interrupts. The cards' firmware is **not included** (see below).
- **No graphics acceleration.** Everything is drawn by the CPU, so heavy web pages and maps in Firefox can be slow.
  No DRM-protected video.
- **No suspend or hibernation.**
- **Secure Boot must be disabled**: the UEFI loader is not signed.
- **Face login has only been verified with an emulated camera.** It is a convenience, not extra security: the camera has no infrared or depth sensor, and
  the PIN always works.
- **No web filter is infallible.** The children's mode does not replace an adult, and its school contents have not been
  reviewed by a teacher.
- **Installed web apps** have no 3D graphics (WebGL), WebAssembly, speech, MP4 video or video calls yet; the installer says so when an app needs them.
- **Firefox is not part of Ru Flux.** It has to be packaged with `tools/polen/firefox.sh`, which downloads Firefox ESR
  and the Alpine Linux libraries it needs, and it needs 2 GB of RAM.
- **LibreOffice is not part of Ru Flux** either: it is optional, downloads about 340 MB and needs 2 GB of RAM.
- No writing to NTFS or ext; no HFS+ or APFS. No I2C touchpads. No WiFi on MacBooks with other Broadcom cards.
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

The easiest way is to download the image from the [release page](https://github.com/opentradingtop/ru-flux/releases/tag/v0.9.26) and write it with
balenaEtcher to a stick of 4 GB or more. If you built it yourself, use the script.

**This erases the whole USB stick.** Without arguments the script lists the external disks; then pass the one to use:

```bash
tools/grabar-usb.sh
```

```bash
tools/grabar-usb.sh /dev/diskN
```

For WiFi, copy Intel's firmware for your card, `iwlwifi-6000g2a-6.ucode` (6205), `iwlwifi-1000-5.ucode` (1000),
`iwlwifi-6000-4.ucode` (6200 and 6300) or `iwlwifi-7265D-29.ucode` (3165), from the
[linux-firmware](https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git) project, and its license
file to the folder `ZUNZUN/FIRMWARE/` on the stick.

On a MacBook with the Broadcom BCM4322 there is nothing to copy: with a network cable or a phone (USB tethering) connected, click the network icon
and press **Add it**. Ru Flux downloads the driver Broadcom published, from the same places as OpenWrt and Debian, takes the card's
firmware out of it, checks it and turns the card on. That firmware may not be redistributed, so it is not part of Ru Flux.

To boot on a PC: open the boot menu (F12 on ThinkPads; F10, F9, F8 or Esc on others), pick the USB stick, and disable
Secure Boot if you boot in UEFI mode. On an Intel MacBook (2009 to 2015), hold Option when switching it on and pick the stick; if a 2009
MacBook Pro does not list it, run `MAC=1 tools/actualizar-usb.sh /dev/diskN` once, which gives the stick a layout that Macs accept without
erasing anything.

## License

Ru Flux is released under the **0BSD** license (see [LICENSE](LICENSE)): anyone may use, copy, modify and sell it
without asking permission. The exceptions are listed in [NOTICE](NOTICE): the SeaBIOS VGA font (LGPL 3.0), Mozilla's
root certificates (MPL 2.0), the Liberation font subsets (SIL OFL 1.1), the DejaVu Sans subset (Bitstream Vera and Arev
licenses), the Twemoji font (CC BY 4.0 and Apache 2.0), the radio tables of the Broadcom driver (ISC) and Rust's `core` library (MIT / Apache 2.0).

The face recognition weights (`rust/cara/modelo.bin`, `rust/cara/quien.bin`) contain no photos; they were learned from
two research collections that are not distributed here, the BioID Face Database and "The Database of Faces" by AT&T
Laboratories Cambridge. Please check their terms before any commercial use.

The WiFi, NVIDIA network and MacBook drivers are original code. Free drivers from OpenBSD, Linux and FreeBSD were consulted for register
numbers and bring-up order, but none of their code was copied; `NOTICE` lists them.

## Author

Ru Flux and ZunzúnOS are created by **Tony Fluxá**, who designs them, directs their development and tests them on real
hardware. They are developed with the help of AI.
