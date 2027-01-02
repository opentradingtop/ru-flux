# ZunzunOS - requiere clang, ld.lld, lld-link, python3 y qemu
CC    := clang
LD    := ld.lld
B     := build
QEMU  := qemu-system-x86_64
OVMF  := /opt/homebrew/share/qemu/edk2-x86_64-code.fd
KCFLAGS := -target x86_64-unknown-none-elf -std=gnu11 -O2 -g0 -Wall -Wextra \
	-Wno-unused-parameter -Wno-sign-compare -Wno-missing-field-initializers \
	-ffreestanding -fno-builtin -nostdinc -fno-stack-protector -fno-pic -fno-pie \
	-mno-red-zone -mcmodel=kernel -mgeneral-regs-only \
	-fno-asynchronous-unwind-tables -fno-omit-frame-pointer
UCFLAGS := -target x86_64-unknown-none-elf -std=gnu11 -O2 -g0 -Wall -Wextra \
	-Wno-unused-parameter -Wno-sign-compare -Wno-missing-field-initializers \
	-ffreestanding -fno-builtin -nostdinc -fno-stack-protector -fno-pic -fno-pie \
	-mcmodel=small -msse2 -fno-asynchronous-unwind-tables -ffunction-sections -fdata-sections -Iuser/lib

# lo que ya esta en Rust no se compila en C para el sistema de 64 bits (rust.mk); los de 32 bits siguen usando el C
KRUST := kernel/pci.c kernel/wm.c kernel/input.c kernel/mm.c kernel/kmem.c kernel/cpu.c kernel/sched.c \
	kernel/ehci.c kernel/uhci.c kernel/xhci.c kernel/hid.c kernel/usbnet.c kernel/usbprn.c kernel/imux.c
KSRC := $(filter-out $(KRUST),$(wildcard kernel/*.c))
KRS := $(B)/rs/k/libru_nucleo.a
# Polen (kernel/polen): los programas de Linux; solo en x86-64
PKSRC := $(wildcard kernel/polen/*.c)
KOBJ := $(B)/k/start.o $(patsubst kernel/%.c,$(B)/k/%.o,$(KSRC)) $(patsubst kernel/polen/%.c,$(B)/k/polen_%.o,$(PKSRC))
LSRC := $(wildcard user/lib/*.c)
# lo que la biblioteca tiene ya en Rust; al enlazar va lo ultimo, para no repetir lo que ya traigan los programas en Rust
LIBRILLO := $(B)/rs/u/liblibrillo_c.a
LOBJ := $(B)/u/crt0.o $(patsubst user/lib/%.c,$(B)/u/%.o,$(LSRC))
# los que ya solo estan en Rust (gps) no tienen archivo en C
APPS := $(sort $(patsubst user/apps/%.c,$(B)/rd/%,$(wildcard user/apps/*.c)) $(patsubst rust/programas/%.rs,$(B)/rd/%,$(wildcard rust/programas/*.rs)))
RES  := $(wildcard user/res/*)

all: $(B)/zunzun.img

# los .o de los programas se guardan: si make los borra por ser intermedios, la compilacion en paralelo puede fallar
.SECONDARY: $(patsubst user/apps/%.c,$(B)/a/%.o,$(wildcard user/apps/*.c))

$(B)/k $(B)/u $(B)/a $(B)/rd:
	mkdir -p $@

$(B)/boot.bin: boot/bios.S | $(B)/k
	$(CC) -target i386-unknown-none-elf -c $< -o $(B)/k/bios.o
	$(LD) -m elf_i386 -Ttext 0x7C00 --image-base=0 --oformat binary -e _start -o $@ $(B)/k/bios.o
	@test $$(wc -c < $@) -le 12800 || (echo "cargador demasiado grande"; exit 1)

$(B)/BOOTX64.EFI: boot/uefi.c | $(B)/k
	$(CC) -target x86_64-unknown-windows -std=gnu11 -O2 -ffreestanding -fno-builtin \
	  -fshort-wchar -mno-red-zone -mno-stack-arg-probe -fno-stack-protector -c $< -o $(B)/k/uefi.obj
	lld-link /nologo /subsystem:efi_application /entry:efi_main /nodefaultlib \
	  /out:$@ $(B)/k/uefi.obj

$(B)/k/start.o: kernel/start.S | $(B)/k
	$(CC) -target x86_64-unknown-none-elf -c $< -o $@
$(B)/k/%.o: kernel/%.c kernel/kernel.h user/lib/version.h | $(B)/k
	$(CC) $(KCFLAGS) -c $< -o $@
$(B)/k/polen_%.o: kernel/polen/%.c kernel/polen/polen.h kernel/kernel.h | $(B)/k
	$(CC) $(KCFLAGS) -I$(B)/k -c $< -o $@
$(B)/k/vdso.so: kernel/polen/vdso/vdso.c kernel/polen/vdso/vdso.ld | $(B)/k
	$(CC) -target x86_64-unknown-none-elf -O2 -ffreestanding -fno-stack-protector -fno-asynchronous-unwind-tables -mgeneral-regs-only -fPIC -c $< -o $(B)/k/vdso.oo
	$(LD) -shared --hash-style=sysv --no-undefined -soname linux-vdso.so.1 -T kernel/polen/vdso/vdso.ld -o $@ $(B)/k/vdso.oo
$(B)/k/polen_proc.o: $(B)/k/vdso.so
# el mismo kernel con sus simbolos, para las pruebas (tools/salto.py)
$(B)/KERNEL.ELF: $(KOBJ) $(KRS) kernel/kernel.ld
	$(LD) -T kernel/kernel.ld -z noexecstack -o $@ $(KOBJ) $(KRS)
$(B)/KERNEL.BIN: $(KOBJ) $(KRS) kernel/kernel.ld
	$(LD) -T kernel/kernel.ld --oformat binary -z noexecstack -o $@ $(KOBJ) $(KRS)

$(B)/u/crt0.o: user/lib/crt0.S | $(B)/u
	$(CC) -target x86_64-unknown-none-elf -c $< -o $@
# los textos de cada idioma salen solos del .tsv: un archivo por idioma en /rd/res (y la tabla en C para el escritorio remoto de Linux)
TEXTOS := $(B)/textos/textos-de.bin
$(TEXTOS): tools/traducciones.tsv tools/mki18n.py
	python3 -I tools/mki18n.py $(B)/textos && python3 -I tools/mki18n.py --tabla user/lib/i18n_tab.h
$(B)/u/zprint.o $(B)/u/ztrama.o $(B)/u/zppdf.o: user/lib/zprint.h
$(B)/u/%.o: user/lib/%.c user/lib/z.h user/lib/version.h | $(B)/u
	$(CC) $(UCFLAGS) -c $< -o $@
$(B)/a/%.o: user/apps/%.c user/lib/z.h user/lib/version.h | $(B)/a
	$(CC) $(UCFLAGS) -c $< -o $@
WSRC := html calc text
WOBJ := $(patsubst %,$(B)/w/%.o,$(WSRC))
$(B)/w:
	mkdir -p $@
$(B)/w/%.o: user/web/%.c user/web/kernel.h user/lib/z.h | $(B)/w
	$(CC) $(UCFLAGS) -w -Iuser/web -c $< -o $@
# Colibri (user/colibri): el motor JavaScript propio de ZunzunOS; solo lo enlazan los programas que lo usan
CBSRC := $(wildcard user/colibri/cb_*.c) user/colibri/cbhost.c
CBOBJ := $(patsubst user/colibri/%.c,$(B)/cb/%.o,$(CBSRC))
$(B)/cb:
	mkdir -p $@
$(B)/cb/%.o: user/colibri/%.c user/colibri/cb.h user/colibri/cbi.h user/colibri/cbhost.h user/lib/z.h | $(B)/cb
	$(CC) $(UCFLAGS) -w -Iuser/colibri -c $< -o $@
# navegador con JavaScript: el mismo motor HTML compilado con el DOM (user/web/dom.c y dom.js)
$(B)/w/dom_js.h: user/web/dom.js tools/js2h.py | $(B)/w
	python3 -I tools/js2h.py $< $@ DOM_JS
$(B)/w/htmljs.o: user/web/html.c user/web/dom.c user/web/domjs.h user/web/kernel.h $(B)/w/dom_js.h user/colibri/cbhost.h user/lib/z.h | $(B)/w
	$(CC) $(UCFLAGS) -w -Iuser/web -I$(B)/w -Iuser/colibri -DWEB_JS -c $< -o $@
WJOBJ := $(B)/w/htmljs.o $(B)/w/calc.o $(B)/w/text.o
$(B)/rd/navjs: EXTRA := $(WJOBJ) $(CBOBJ)
$(B)/rd/navjs: $(WJOBJ) $(CBOBJ)
$(B)/a/navjs.o: user/apps/browser.c user/web/domjs.h
JSAPPS := jsconsola
$(patsubst %,$(B)/a/%.o,$(JSAPPS)): UCFLAGS += -Iuser/colibri
$(patsubst %,$(B)/rd/%,$(JSAPPS)): EXTRA := $(CBOBJ)
$(patsubst %,$(B)/rd/%,$(JSAPPS)): $(CBOBJ)
# Corola (apps web como programas del sistema): el motor es de Rust (rust/corola, en rust.mk), JavaScript lo pone Colibri y user/corola une
# los dos (pega.c, y js/*.js con todo lo que ve la app), con la red, el sonido y los servicios del sistema
COOBJ := $(patsubst %,$(B)/co/%.o,pega sonido red sis comun marco pagina)
$(B)/co:
	mkdir -p $@
$(B)/co/app_js.h: $(wildcard user/corola/js/*.js) tools/junta_js.py | $(B)/co
	python3 -I tools/junta_js.py user/corola/js $@ APP_JS
$(B)/co/pega.o: $(B)/co/app_js.h
$(B)/co/%.o: user/corola/%.c $(wildcard user/corola/*.h) user/colibri/cb.h user/colibri/cbi.h user/colibri/cbhost.h user/lib/z.h user/lib/version.h | $(B)/co
	$(CC) $(UCFLAGS) -Wno-unused-function -Iuser/corola -Iuser/colibri -I$(B)/co -c $< -o $@
$(B)/a/corola.o: UCFLAGS += -Iuser/corola -Iuser/colibri
$(B)/a/corola.o: $(wildcard user/corola/*.h)
# Alquimia: el motor esta en user/apps/alquimia/*.c y entra por #include en user/apps/alquimia.c
$(B)/a/alquimia.o: $(wildcard user/apps/alquimia/*.c) user/lib/zcrypto.h
# Configuracion: user/apps/config/*.c entra por #include en user/apps/config.c
$(B)/a/config.o: $(wildcard user/apps/config/*.c)
$(B)/a/radio.o: $(wildcard user/apps/radio/*.h)
$(B)/a/term.o: $(wildcard user/apps/term/*.c user/apps/term/*.h)
# Escritorio remoto: user/apps/remoto/*.c entra por #include en user/apps/remoto.c (lo mismo se compila para Linux)
$(B)/a/remoto.o: $(wildcard user/apps/remoto/*.c user/apps/remoto/*.h) user/lib/zcrypto.h
# Polen (programas de Linux): el servidor de ventanas entra por #include en user/apps/polen.c; la capa del kernel, en kernel/polen
$(B)/a/polen.o $(B)/a/libre.o: user/apps/polen.c user/apps/renueva/cambio.c $(wildcard user/apps/polen/*.c user/apps/polen/*.h user/apps/polen/*.js)
# Nectar (programas de Windows): el motor esta en user/apps/nectar/ y entra por #include en user/apps/nectar.c.
# Se carga en 0x7C000000 (cabecera ZUNAPP02) con su propio arranque y el puente entre 64 y 32 bits (puente.S).
NXLOBJ := $(filter-out $(B)/u/crt0.o,$(LOBJ))
$(B)/a/nectar.o: $(wildcard user/apps/nectar/*.c user/apps/nectar/*.h)
$(B)/a/puente.o: user/apps/nectar/puente.S | $(B)/a
	$(CC) -target x86_64-unknown-none-elf -c $< -o $@
$(B)/rd/nectar: $(B)/a/nectar.o $(B)/a/puente.o $(NXLOBJ) $(LIBRILLO) user/apps/nectar/nectar.ld | $(B)/rd
	$(LD) -T user/apps/nectar/nectar.ld --gc-sections --oformat binary -z noexecstack -o $@ $(B)/a/puente.o $(NXLOBJ) $(B)/a/nectar.o $(LIBRILLO)
$(B)/a/apps.o: UCFLAGS += -Iuser/colibri
$(B)/a/apps.o: user/apps/apps/instala.c $(wildcard user/corola/*.h)
$(B)/rd/browser: EXTRA := $(WOBJ)
$(B)/rd/browser: $(WOBJ)
# programas de prueba (tools/pruebas/nucleos, camara y panel): no van en el sistema
define de_prueba
$(B)/pru/%: tools/pruebas/$(1)/%.c $(LOBJ) $(LIBRILLO) user/lib/z.h user/lib/app.ld
	mkdir -p $(B)/pru && $(CC) $(UCFLAGS) -c $$< -o $$@.o && $(LD) -T user/lib/app.ld --gc-sections --oformat binary -z noexecstack -o $$@ $(LOBJ) $$@.o $(LIBRILLO)
endef
$(foreach d,nucleos camara panel,$(eval $(call de_prueba,$(d))))
$(B)/rd/%: $(B)/a/%.o $(LOBJ) $(LIBRILLO) user/lib/app.ld | $(B)/rd
	$(LD) -T user/lib/app.ld --gc-sections --oformat binary -z noexecstack -o $@ $(LOBJ) $< $(EXTRA) $(LIBRILLO)

$(B)/INITRD.BIN: $(APPS) $(RES) $(TEXTOS) tools/mkinitrd.py $(B)/boot.bin $(B)/BOOTX64.EFI $(B)/KERNEL.BIN
	mkdir -p $(B)/inst && cp $(B)/boot.bin $(B)/BOOTX64.EFI $(B)/KERNEL.BIN docs/LEEME.TXT $(B)/inst/
	python3 -I tools/mkinitrd.py $@ $(B)/rd user/res $(B)/inst $(B)/textos

$(B)/zunzun.img: $(B)/boot.bin $(B)/BOOTX64.EFI $(B)/KERNEL.BIN $(B)/INITRD.BIN tools/mkimage.py docs/LEEME.TXT
	python3 -I tools/mkimage.py $(B)/boot.bin $(B)/BOOTX64.EFI $(B)/KERNEL.BIN $(B)/INITRD.BIN docs/LEEME.TXT $@
	@truncate -s 256m $@

# Imagen para una memoria concreta:  make usb-img DISK_BYTES=4026531840 [LABEL="TYNI CORE"] [DOCS=carpeta]
LABEL ?= ZUNZUN
# (lleva tambien el sistema de 32 bits: ver i386.mk)
usb-img: $(B)/boot.bin $(B)/BOOTX64.EFI $(B)/KERNEL.BIN $(B)/INITRD.BIN
	python3 -I tools/mkimage.py $(B)/boot.bin $(B)/BOOTX64.EFI $(B)/KERNEL.BIN $(B)/INITRD.BIN docs/LEEME.TXT $(B)/usb.img --disk-bytes $(DISK_BYTES) --label "$(LABEL)" $(if $(DOCS),--docs "$(DOCS)") $(USB_I386)

BASE := -m 512 -rtc base=localtime -serial stdio -device VGA,vgamem_mb=32
run: $(B)/zunzun.img
	$(QEMU) $(BASE) -drive format=raw,file=$<
run-uefi: $(B)/zunzun.img
	$(QEMU) $(BASE) -drive if=pflash,format=raw,readonly=on,file=$(OVMF) -drive format=raw,file=$<

clean:
	rm -rf $(B)
.PHONY: all run run-uefi clean usb-img

include rust.mk
# ===== Raspberry Pi 2 (ARMv7, 32 bits): make pi -> build/pi/kernel7.img; make pi-sd -> build/pi/sd.img =====
include pi.mk
# ===== PC de 32 bits (i686, Asus Eee PC): make i386 -> build/i386/KERNEL32.BIN e INITRD32.BIN =====
include i386.mk
