# Ru Flux

[English](README.md) · [Español](README.es.md) · **Deutsch**

**Ein 64-Bit-Betriebssystem mit eigenem Kernel, von Grund auf neu geschrieben, das Stück für Stück nach Rust umzieht.**

Version **0.9.26** · Von **Tony Fluxá** · Lizenz **0BSD** · [Website](https://tonyfluxa.top/) · [Download](https://github.com/opentradingtop/ru-flux/releases/tag/v0.9.26) · Handbuch: [Deutsch](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Handbuch-DE.pdf), [English](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Manual-EN.pdf), [Español](https://github.com/opentradingtop/ru-flux/releases/download/v0.9.26/Ru-Flux-Manual-ES.pdf)

Ru Flux basiert weder auf Linux noch auf BSD oder einem anderen vorhandenen Kernel. Bootloader, Kernel, Treiber, Fensterverwaltung, Netzwerk,
Kryptografie und Programme sind eigener Code. Es ist der große Bruder von [ZunzúnOS](https://github.com/opentradingtop/zunzunos) 2.20, einem
von Grund auf in C geschriebenen System: Ru Flux ersetzt dessen C-Module eines nach dem anderen durch Rust-Module mit denselben Symbolen. So
startet und läuft das System bei jedem Schritt. Heute sind es rund 91.000 Zeilen Rust und 52.000 Zeilen C.

Das System spricht drei Sprachen: Spanisch, US-Englisch und Deutsch. Ein Klick auf die Flagge in der Leiste wechselt sie.

![Startmenü von Ru Flux (QEMU)](docs/screenshots/de/menu.png)

## Ein KI-Modell mit 20 Milliarden Parametern auf einem Laptop, ohne Internet

Am 2. Januar 2027 führte **LUMEN**, das KI-Programm von Ru Flux, ein Gespräch mit **GPT-OSS 20B**, einem 12,1 GB großen
Mixture-of-Experts-Modell, auf einem ThinkPad E560 mit einem Core i5-6200U mit zwei Kernen und 16 GB Speicher. Es nutzte nur den Prozessor und
antwortete mit **rund 2 Tokens pro Sekunde**. Nichts von dem, was eingegeben wurde, hat den Rechner verlassen.

Ein Mixture-of-Experts-Modell braucht viel Speicher, liest aber für jedes Wort nur einen Teil davon. Deshalb ist es auf so einem Rechner
möglich. Das Laden von einem USB-Stick dauerte 28 Minuten; LUMEN kann das Modell auf die interne Platte kopieren. LUMEN führt Modelle der
Familien Llama, Qwen 2, 2.5 und 3, Qwen 3 MoE, Mixtral und GPT-OSS im GGUF-Format aus, mit eigener Engine. Das Handbuch erklärt es Schritt für
Schritt.

![LUMEN (QEMU)](docs/screenshots/de/lumen.png)

## Auf echten Rechnern getestet

Ru Flux lief auf diesen Geräten:

### Lenovo ThinkPad X220 (Core i5-2520M, 2 Kerne / 4 Threads)

- Startet vom USB-Stick im **BIOS- und UEFI**-Modus und wurde auf der internen Platte installiert.
- **Alle 4 Threads** des Prozessors in Betrieb; der eingebaute Belastungstest `estres` endete mit 0 Fehlern.
- **WLAN**: Intel Centrino Advanced-N 6205 mit dem eigenen Treiber von Ru Flux, WPA2, ab dem Start verbunden.
- **Kabelnetz** (Intel 82579) und das **Dock** des ThinkPads (sein USB-Hub und sein Netz lassen sich sauber an- und abstecken).
- **Firefox** surft über WLAN in Ru Flux, stabil in langen Sitzungen und **aus dem System heraus aktualisiert**.
- Das **Touchpad** als Stift, um **PDF-Dokumente mit dem Finger zu unterschreiben**.
- USB-Tastatur und -Mäuse, USB-Sticks, Ladestand und Ladegrenze des Akkus, Ton und Internetradio.
- Ein USB-**GPS-Empfänger** (u-blox 7) im Programm GPS, in Firefox (Web Serial) und in einer installierten Web-App.
- **Web-Apps**, aus einer einzigen HTML-Datei als Programme installiert, benutzt und wieder entfernt.

### Lenovo ThinkPad Edge (Core i3 U 380, 2 Kerne / 4 Threads)

- Startet vom USB-Stick im BIOS-Modus.
- **WLAN**: Intel Centrino Wireless-N 1000, mit demselben Treiber.
- **Eingebaute Webcam**: Fotos und Videos im Programm Kamera.
- **Gesten mit zwei und drei Fingern** auf dem Touchpad, und Firefox aus dem System heraus aktualisiert.

### Lenovo ThinkPad E560 (Core i5-6200U, 2 Kerne / 4 Threads, 16 GB)

- Startet vom USB-Stick im BIOS-Modus, mit **Bildschirmhelligkeit**, Ton, Akku und Sondertasten.
- **WLAN**: Intel Wireless-AC 3165 (nur 2,4 GHz), mit dem eigenen Treiber von Ru Flux. **Kabelnetz**: Intel I219-V.
- **Touchpad-Gesten** auf dem ALPS-Panel, und der TrackPoint.
- **LUMEN mit GPT-OSS 20B**, mit rund 2 Tokens pro Sekunde.
- Nicht in Betrieb: die eingebaute Kamera, Bluetooth und der Kartenleser. Der Fingerabdruckleser liest, taugt aber noch nicht zur Anmeldung.
  Einzelheiten, auf Spanisch, in [docs/THINKPAD-E560.md](docs/THINKPAD-E560.md).

### Apple MacBook Pro 15" (2009)

- Startet vom USB-Stick (Wahltaste gedrückt halten) und von der internen Platte.
- **Tastatur, Trackpad, Beleuchtung, Ton, Webcam und Kabelnetz** (NVIDIA MCP79), mit eigenen Treibern von Ru Flux.
- **WLAN**: Broadcom BCM4322, eigener Treiber, WPA2 auf 2,4 GHz, mit **Firefox** und Video.
- Wie lange der Start vom USB-Stick dauert, hängt vom Stick ab: Mit einem SanDisk Cruzer Blade liest die 0.9.26 das System (24 MB) in
  1,1 Sekunden; mit einem Stick von PNY brauchte die 0.9.6 109 Sekunden. Für langsame Sticks brachte die 0.9.14 eine Abkürzung, die bisher nur
  in QEMU geprüft ist.

### Laserdrucker Samsung ML-1640

- Druckt über USB mit dem eigenen Samsung-SPL2-Treiber (600 dpi und 1200 × 600 dpi), aus dem Druckdialog des Systems.

Alles wird auch in QEMU getestet, mit einer automatischen Testreihe, die den Schreibtisch mit Tastatur und Maus bedient.

## Was es kann

| Bereich | Was es gibt |
|---|---|
| Start | BIOS (eigener MBR-Startcode) und UEFI (`BOOTX64.EFI`, auch auf MacBooks mit Intel) auf demselben USB-Stick. Wird der Stick versehentlich abgezogen, wartet das System und macht weiter, sobald er wieder da ist |
| Kernel | x86-64, präemptives Multitasking, Threads, abgeschottete Prozesse in Ring 3, Demand Paging und **mehrere Kerne (SMP)**. Speicher, Tasks, Interrupts, PCI, Eingabe und Fensterverwaltung sind schon in Rust |
| Schreibtisch | Fensterverwaltung mit Compositing, **4 virtuelle Schreibtische**, Alt+Tab, Startmenü, Symbole, Kontextmenüs, Papierkorb, **Touchpad-Gesten** (mit zwei Fingern scrollen, mit drei zoomen), dazu Sommerzeit, Zeitzone und Internetzeit automatisch |
| USB | xHCI, EHCI, UHCI und OHCI, Hubs, Anstecken im Betrieb, Tastaturen, Mäuse, Tablets, Gamepads, Speicher, Drucker, serielle Adapter (CDC-ACM, FTDI, PL2303, CP210x, CH340) und UVC-Kameras; der ganze USB-Teil ist in Rust geschrieben |
| WLAN | Eigener Rust-Treiber für Intel Centrino 6205, 1000, 6200 und 6300, Intel 3165 und Broadcom BCM4322 (MacBooks von 2008 bis 2010), mit eigenem WPA2 (CCMP) und gespeicherten Netzen |
| Netzwerk | Eigener TCP/IP-Stack (ARP, IPv4, ICMP, UDP, TCP, DHCP, DNS), Intel e1000/e1000e/8257x/I217/I218, Realtek RTL8139/8168/8169, NVIDIA MCP79/MCP89, virtio, USB-Ethernet (CDC-ECM) und Internet über das Kabel eines Android-Geräts (RNDIS) oder iPhones |
| Sicherheit | Eigene Kryptografie (SHA-2, AES-GCM, X25519, ECDH/ECDSA P-256/P-384, RSA) und TLS-Client 1.3 und 1.2 mit den Wurzelzertifikaten von Mozilla; **Netzwächter** (Firewall pro Programm mit Verbindungsprotokoll); auf Wunsch AES-256-Verschlüsselung deiner Daten; verschlüsselter **Schlüsselbund** für Passwörter, der mit der PIN des Verwalters aufgeht |
| Web-Apps | Eine HTML-Datei lässt sich **als Programm installieren**, mit eigenem Symbol, Fenster, Daten und Rechten. Sie läuft auf **Corola**, einer eigenen Engine in Rust (HTML, CSS, Canvas, Ton, Netz, Kamera, GPS, USB seriell), ganz ohne Browser. Beim Entfernen bleibt nichts zurück. Ein Umwandler macht aus Code, oder aus der ganzen Antwort einer KI, eine lauffähige HTML-App |
| Browser | **Flamboyán**, ein eigener Browser mit Tabs, der sich an der Arbeitsweise von Firefox orientiert, ohne dessen Code: Adressleiste, die sucht und sich erinnert, Lesezeichen, Verlauf, Downloads, Tracker-Blockierung, Rechte pro Seite, Leseansicht und private Tabs. Jede Seite läuft in einem eigenen Prozess, vom Kernel eingesperrt. Er ist jung, bisher nur in QEMU geprüft und kann kein WebGL, WebAssembly oder MP4/WebM; siehe [docs/FLAMBOYAN.md](docs/FLAMBOYAN.md) |
| Linux-Programme | **Polen**, eine Schicht für Linux-Systemaufrufe (x86-64) mit eigenem Wayland-Server, führt ein unverändertes **Firefox ESR** aus (nicht enthalten, wird mit einem Skript gebaut). Ein Aktualisierer prüft die Signaturen von Alpine und lädt nur, was sich geändert hat; öffnet sich eine neue Version nicht, kehrt das System zur letzten zurück, die lief. Das komplette **LibreOffice** lässt sich aus dem Startmenü installieren (nicht enthalten: jeder Rechner lädt es von Alpine Linux) und wurde auf einem echten Rechner benutzt; siehe [docs/LIBREOFFICE.md](docs/LIBREOFFICE.md) |
| Windows-Programme | **Néctar** führt einfache `.exe`-Programme mit 32 und 64 Bit aus, mit eigenem PE-Lader und einem Teil von Win32 |
| Büro | **Schreiber** (DOCX und ODT, Export als PDF mit Formularfeldern; neu in Rust geschrieben), **PDF-Leser** mit Formularen, Anmerkungen und **Unterschrift mit dem Finger** (Rust), Tabelle, Vorführen, Kalender, Editor, Rechner und Kontakte (vCard und CSV) |
| Drucken | Druckdialog mit Vorschau und „Als PDF speichern“; A5-Broschüren, mit beidseitigem Druck von Hand für einseitige Drucker; Drucker mit Samsung SPL2 (ML-1640, ML-2240), IPP Everywhere / AirPrint, PCL 5 und PostScript |
| Medien | Kamera (Fotos, Video mit Ton), Musikspieler mit Bibliothek, Equalizer und eigenem MP3-Decoder, Tonaufnahme mit eigenem MP3-Encoder und Internetradio |
| Kinder | **Kindermodus**: eine eigene Sitzung, beschränkt auf die ausgewählten Programme und Websites und vom Kernel überwacht, und eine **Schule** mit Mathematik, Englisch, Spanisch, Geografie, Computerkunde und Lernspielen für 8 bis 14 Jahre |
| Anmeldung | Verwalter mit PIN oder Gastsitzung; auf Wunsch **Gesichtsanmeldung** mit eigener Erkennung (ohne neuronale Netze) |
| Dateien und Rettung | FAT12/16/32 und exFAT zum Lesen und Schreiben; NTFS, ext2/3/4 und ISO 9660 nur zum Lesen; MBR und GPT; Datenrettung, Wiederherstellen gelöschter Dateien, Abbilder und Klonen von Platten, Analyse von Windows-Abstürzen |
| Mehr | Eigene JavaScript-Engine (Colibrí), Terminal mit rund 75 Befehlen, Dateiverwaltung, Systemmonitor mit Kurven pro Kern und für den Speicher, GPS-Programm, lokales Netz mit gemeinsamen Ordnern und Druckern, Fernzugriff, **LUMEN**, ein KI-Chat, der **Sprachmodelle auf dem eigenen Rechner** ausführt, bis zu GPT-OSS 20B mit 16 GB Speicher, oder einen Dienst deiner Wahl nutzt, **ESCAQUE** (Schach mit Trainer und Lektionen) und Spiele |

## Bildschirmfotos

LibreOffice Writer in Ru Flux 0.9.26 (QEMU):

![LibreOffice Writer in Ru Flux](docs/screenshots/de/libreoffice.png)

Weitere Programme, in QEMU:

| Über | Systemmonitor |
|---|---|
| ![Über Ru Flux](docs/screenshots/de/acerca.png) | ![Systemmonitor](docs/screenshots/de/monitor.png) |

| ESCAQUE, Schach mit Trainer | Schule: Geografie |
|---|---|
| ![ESCAQUE](docs/screenshots/de/escaque.png) | ![Schule](docs/screenshots/de/escuela.png) |

| Terminal |
|---|
| ![Terminal](docs/screenshots/de/terminal.png) |

Auf einem echten ThinkPad X220, mit früheren 0.x-Versionen und spanischer Oberfläche:

| Schreibtisch | Schreiber und der Wechsel der virtuellen Schreibtische |
|---|---|
| ![Schreibtisch auf dem X220](docs/screenshots/x220-desktop.png) | ![Schreiber auf dem X220](docs/screenshots/x220-writer-virtual-desktops.png) |

| Dateien | Optionen |
|---|---|
| ![Dateien auf dem X220](docs/screenshots/x220-files.png) | ![Optionen auf dem X220](docs/screenshots/x220-settings.png) |

## Was noch fehlt

Ru Flux ist ein experimentelles System vor der Version 1.0. Bitte lies das, bevor du es ausprobierst.

- **Auf wenigen Rechnern getestet.** Außer in QEMU lief Ru Flux nur auf den Laptops ThinkPad X220, ThinkPad Edge und ThinkPad E560 und auf einem
  MacBook Pro von 2009. Andere PCs starten vielleicht, aber für viele Geräte wird der Treiber fehlen. Probiere es vom USB-Stick aus und
  installiere es nicht auf einem Rechner mit Daten, die du brauchst.
- **Nur PCs mit x86-64.** Keine Macs mit Apple Silicon, kein ARM. Die Versionen für 32-Bit-PCs und den Raspberry Pi 2, die noch in diesem
  Repository liegen, sind ZunzúnOS 2.20 (C), nicht Ru Flux.
- **Der Umzug nach Rust ist nicht fertig.** Viele Teile des Kernels und die meisten Programme sind noch in C. Bei mehreren Kernen gibt es eine
  einzige Kernel-Sperre: Programme laufen auf allen Kernen gleichzeitig, aber im Kernel arbeitet immer nur einer.
- **WLAN geht nur mit wenigen Intel-Karten und der Broadcom BCM4322**, und nur mit WPA2-Personal (AES/CCMP). Die 6205, die 1000 und die 6300 wurden
  auf echten Laptops benutzt; die 6200 ist geschrieben, aber ungetestet, und die 3165 (ThinkPad E560) geht nur auf 2,4 GHz. Die Realtek
  RTL8188CE wird nicht unterstützt. Reine WPA3-Netze, WPA2-Enterprise und TKIP gehen noch nicht. Der Treiber fragt die Karte ab, statt
  Interrupts zu nutzen. Die Firmware der Karten ist **nicht enthalten** (siehe unten).
- **Keine Grafikbeschleunigung.** Alles zeichnet der Prozessor, daher können schwere Webseiten und Karten in Firefox langsam sein. Keine Videos
  mit DRM-Schutz.
- **Kein Standby und kein Ruhezustand.**
- **Secure Boot muss ausgeschaltet sein**: Der UEFI-Lader ist nicht signiert.
- **Die Gesichtsanmeldung ist nur mit einer simulierten Kamera geprüft.** Sie ist bequem, aber kein Plus an Sicherheit: Die Kamera hat weder
  Infrarot noch Tiefensensor, und die PIN geht immer.
- **Kein Webfilter ist unfehlbar.** Der Kindermodus ersetzt keinen Erwachsenen, und die Inhalte der Schule hat keine Lehrkraft geprüft.
- **Installierte Web-Apps** können noch keine 3D-Grafik (WebGL), kein WebAssembly, keine Sprache, kein MP4-Video und keine Videoanrufe; die
  Installation sagt Bescheid, wenn eine App das braucht.
- **Firefox gehört nicht zu Ru Flux.** Es wird mit `tools/polen/firefox.sh` gepackt, das Firefox ESR und die nötigen Bibliotheken von Alpine
  Linux lädt, und braucht 2 GB RAM.
- **LibreOffice gehört auch nicht zu Ru Flux**: Es ist optional, lädt rund 340 MB und braucht 2 GB RAM.
- Kein Schreiben auf NTFS oder ext; kein HFS+ oder APFS. Keine I2C-Touchpads. Kein WLAN auf MacBooks mit anderen Broadcom-Karten.
- Der Schreiber wird bei Dokumenten mit Hunderten von Seiten langsam.
- Gebaut wurde es bisher nur unter macOS.
- Die ausführlichen Dokumente in `docs/` und die Kommentare im Code sind auf Spanisch.

## Bauen und starten

Unter macOS brauchst du das `clang` des Systems, `brew install lld qemu` und die vom Projekt festgelegte Rust-Version (Ru Flux nutzt keine
fremden Bibliotheken, nur `core` von Rust, aus dem Quelltext gebaut):

```bash
rustup toolchain install 1.100.0 --component rust-src
```

Das Abbild bauen:

```bash
make
```

In QEMU starten (BIOS):

```bash
make run
```

In QEMU starten (UEFI):

```bash
make run-uefi
```

Die Rust-Tests und die ganze Testreihe des Schreibtischs (dauert über eine Stunde):

```bash
make rust-probar
```

```bash
tools/regresion.sh
```

## Auf einen USB-Stick schreiben

Am einfachsten lädst du das Abbild von der [Download-Seite](https://github.com/opentradingtop/ru-flux/releases/tag/v0.9.26) und schreibst es mit
balenaEtcher auf einen Stick mit 4 GB oder mehr. Wenn du es selbst gebaut hast, nimm das Skript.

**Das löscht den ganzen USB-Stick.** Ohne Angaben zeigt das Skript die externen Platten; danach nennst du ihm die richtige:

```bash
tools/grabar-usb.sh
```

```bash
tools/grabar-usb.sh /dev/diskN
```

Für WLAN kopierst du die Intel-Firmware deiner Karte in den Ordner `ZUNZUN/FIRMWARE/` des Sticks: `iwlwifi-6000g2a-6.ucode` (6205),
`iwlwifi-1000-5.ucode` (1000), `iwlwifi-6000-4.ucode` (6200 und 6300) oder `iwlwifi-7265D-29.ucode` (3165), aus dem Projekt
[linux-firmware](https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git), zusammen mit ihrer Lizenzdatei.

Auf einem MacBook mit der Broadcom BCM4322 gibt es nichts zu kopieren: Mit einem Netzwerkkabel oder einem Telefon (Internet über USB)
klickst du auf das Netzwerksymbol und dann auf **Einrichten**. Ru Flux lädt den Treiber, den Broadcom veröffentlicht hat, von denselben
Stellen wie OpenWrt und Debian, holt die Firmware der Karte heraus, prüft sie und schaltet die Karte ein. Diese Firmware darf nicht
weitergegeben werden, deshalb gehört sie nicht zu Ru Flux.

So startest du einen PC: Öffne das Bootmenü (F12 bei ThinkPads; F10, F9, F8 oder Esc bei anderen), wähle den USB-Stick und schalte Secure Boot
aus, wenn du im UEFI-Modus startest. Auf einem MacBook mit Intel (2009 bis 2015) hältst du beim Einschalten die Wahltaste gedrückt und wählst den
Stick. Zeigt ein MacBook Pro von 2009 ihn nicht an, führe einmal `MAC=1 tools/actualizar-usb.sh /dev/diskN` aus: Das gibt dem Stick eine
Aufteilung, die Macs annehmen, ohne etwas zu löschen.

## Lizenz

Ru Flux steht unter der Lizenz **0BSD** (siehe [LICENSE](LICENSE)): Jeder darf es ohne Erlaubnis benutzen, kopieren, ändern und verkaufen. Die
Ausnahmen stehen in [NOTICE](NOTICE): die VGA-Schrift von SeaBIOS (LGPL 3.0), die Wurzelzertifikate von Mozilla (MPL 2.0), die Teile der
Schriften Liberation (SIL OFL 1.1) und DejaVu Sans (Lizenzen von Bitstream Vera und Arev), die Schrift Twemoji (CC BY 4.0 und Apache 2.0), die
Funktabellen des Broadcom-Treibers (ISC) und die Bibliothek `core` von Rust (MIT / Apache 2.0).

Die Gewichte der Gesichtserkennung (`rust/cara/modelo.bin`, `rust/cara/quien.bin`) enthalten keine Fotos; sie wurden aus zwei
Forschungssammlungen gelernt, die hier nicht verteilt werden: der BioID Face Database und „The Database of Faces“ der AT&T Laboratories
Cambridge. Bitte prüfe deren Bedingungen vor jeder kommerziellen Nutzung.

Die Treiber für WLAN, NVIDIA-Netzwerk und MacBook sind eigener Code. Freie Treiber von OpenBSD, Linux und FreeBSD dienten zum Nachschlagen von
Registernummern und Einschaltreihenfolge, aber ihr Code wurde nicht kopiert; `NOTICE` nennt sie.

## Autor

Ru Flux und ZunzúnOS sind das Werk von **Tony Fluxá**: Entwurf, Leitung der Entwicklung und Tests auf echten Rechnern. Sie entstehen mit
Hilfe von KI.
