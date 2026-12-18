# ===== Ru Flux: lo que ya esta en Rust. Cada pieza sustituye a su archivo en C en el sistema de 64 bits =====
# Sin dependencias de terceros: solo el compilador (version fijada) y su biblioteca core, compilada aqui mismo.
de_version = $(shell sed -n 's/^.define $(1) "\(.*\)"/\1/p' user/lib/version.h)
RU_VERSION := $(call de_version,RU_VERSION)
RU_FECHA := $(call de_version,RU_FECHA)
RU_BASE := $(call de_version,ZZ_VERSION)
RU_RUST := 1.100.0
RUSTUP ?= $(or $(shell command -v rustup),/opt/homebrew/opt/rustup/bin/rustup)
RC := $(RUSTUP) run $(RU_RUST) rustc
R := $(B)/rs
RFL := --edition 2024 -C opt-level=2 -C panic=abort -C overflow-checks=on -C relocation-model=static -C force-unwind-tables=no -C codegen-units=1 -D warnings -A dead_code --sysroot $(R)/base
KRFL := $(RFL) --target x86_64-unknown-none -C code-model=kernel -L $(R)/k
URFL := $(RFL) --target x86_64-unknown-linux-gnu -C code-model=small -L $(R)/u
KRPIEZAS := comun ventanas entrada memoria nucleos usb sonido red cara wifi
RUAPPS := $(patsubst rust/programas/%.rs,%,$(wildcard rust/programas/*.rs))

$(R)/base/listo: tools/rust_base.sh
	PATH="$(dir $(RUSTUP)):$$PATH" RU_RUST=$(RU_RUST) bash tools/rust_base.sh "$(CURDIR)/$(R)/base"
$(R)/k/libru_comun.rlib: rust/comun/lib.rs $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_comun --crate-type rlib --out-dir $(R)/k $<
$(R)/k/libru_ventanas.rlib: $(wildcard rust/ventanas/*.rs) kernel/font8x16.h $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_ventanas --crate-type rlib --out-dir $(R)/k rust/ventanas/lib.rs
$(R)/k/libru_entrada.rlib: rust/entrada/lib.rs $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_entrada --crate-type rlib --out-dir $(R)/k $<
$(R)/k/libru_memoria.rlib: rust/memoria/lib.rs $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_memoria --crate-type rlib --out-dir $(R)/k $<
$(R)/k/libru_nucleos.rlib: rust/nucleos/lib.rs $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_nucleos --crate-type rlib --out-dir $(R)/k $<
$(R)/k/libru_usb.rlib: $(wildcard rust/usb/*.rs) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_usb --crate-type rlib --out-dir $(R)/k rust/usb/lib.rs
$(R)/k/libru_sonido.rlib: rust/sonido/lib.rs rust/sonido/cambio.rs $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_sonido --crate-type rlib --out-dir $(R)/k $<
$(R)/k/libru_red.rlib: rust/red/lib.rs $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_red --crate-type rlib --out-dir $(R)/k $<
$(R)/k/libru_wifi.rlib: $(wildcard rust/wifi/*.rs) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_wifi --crate-type rlib --out-dir $(R)/k rust/wifi/lib.rs
$(R)/k/libru_cara.rlib: $(wildcard rust/cara/*.rs rust/cara/*.bin) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_cara --crate-type rlib --out-dir $(R)/k rust/cara/lib.rs
$(R)/u/libru_cara.rlib: $(wildcard rust/cara/*.rs rust/cara/*.bin) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_cara --crate-type rlib --out-dir $(R)/u rust/cara/lib.rs
$(R)/u/libru_comun.rlib: rust/comun/lib.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_comun --crate-type rlib --out-dir $(R)/u $<
$(R)/u/libru_gps.rlib: $(wildcard rust/gps/*.rs) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_gps --crate-type rlib --out-dir $(R)/u rust/gps/lib.rs
$(R)/u/libru_vision.rlib: rust/vision/lib.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_vision --crate-type rlib --out-dir $(R)/u $<
$(R)/u/libru_pdf.rlib: $(wildcard rust/pdf/*.rs) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_pdf --crate-type rlib --out-dir $(R)/u rust/pdf/lib.rs
$(R)/u/libru_sonido.rlib: rust/sonido/lib.rs rust/sonido/cambio.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_sonido --crate-type rlib --out-dir $(R)/u $<
UPIEZAS := comun gps vision sonido cara
$(R)/u/libru_programa.rlib: rust/programa/lib.rs $(addprefix rust/programa/,serie.rs camara.rs microfono.rs video.rs ojo.rs) $(foreach p,$(UPIEZAS),$(R)/u/libru_$(p).rlib)
	$(RC) $(URFL) --crate-name ru_programa --crate-type rlib $(foreach p,$(UPIEZAS),--extern ru_$(p)=$(R)/u/libru_$(p).rlib) --out-dir $(R)/u $<
# nucleo
$(R)/k/libru_nucleo.a: $(wildcard rust/nucleo/*.rs rust/nucleo/usb/*.rs) $(foreach p,$(KRPIEZAS),$(R)/k/libru_$(p).rlib)
	$(RC) $(KRFL) -C lto=fat --crate-name ru_nucleo --crate-type staticlib $(foreach p,$(KRPIEZAS),--extern ru_$(p)=$(R)/k/libru_$(p).rlib) --out-dir $(R)/k rust/nucleo/lib.rs
# la imagen de Ru Flux, y lo que el escritorio (que sigue en C) tiene ya en Rust
$(R)/u/libru_marca.rlib: rust/marca/lib.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_marca --crate-type rlib --out-dir $(R)/u $<
$(R)/u/libescritorio_c.a: $(wildcard rust/escritorio/*.rs) $(R)/u/libru_marca.rlib $(R)/u/libru_programa.rlib
	$(RC) $(URFL) -C lto=fat --crate-name escritorio_c --crate-type staticlib --extern ru_marca=$(R)/u/libru_marca.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ rust/escritorio/lib.rs
$(B)/rd/desktop: EXTRA := $(R)/u/libescritorio_c.a
$(B)/rd/desktop: $(R)/u/libescritorio_c.a
# Lector PDF: rellenar formularios, escribir, marcar y firmar (rust/lector, con rust/pdf)
$(R)/u/liblector_c.a: rust/lector/lib.rs $(R)/u/libru_pdf.rlib $(R)/u/libru_programa.rlib
	$(RC) $(URFL) -C lto=fat --crate-name lector_c --crate-type staticlib --extern ru_pdf=$(R)/u/libru_pdf.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ $<
$(B)/rd/pdf: EXTRA := $(R)/u/liblector_c.a
$(B)/rd/pdf: $(R)/u/liblector_c.a

# Escritor: procesador de textos (rust/oficina: letras, dibujo, ZIP y XML; rust/escritor: documento, paginas y formatos;
# la ventana sigue en user/apps/escritor.c)
$(R)/u/libru_oficina.rlib: $(wildcard rust/oficina/*.rs) $(R)/u/libru_pdf.rlib
	$(RC) $(URFL) --crate-name ru_oficina --crate-type rlib --extern ru_pdf=$(R)/u/libru_pdf.rlib --out-dir $(R)/u rust/oficina/lib.rs
$(R)/u/libru_escritor.rlib: $(filter-out rust/escritor/c.rs,$(wildcard rust/escritor/*.rs)) $(R)/u/libru_oficina.rlib
	$(RC) $(URFL) --crate-name ru_escritor --crate-type rlib --extern ru_oficina=$(R)/u/libru_oficina.rlib --extern ru_pdf=$(R)/u/libru_pdf.rlib --out-dir $(R)/u rust/escritor/lib.rs
$(R)/u/libescritor_c.a: rust/escritor/c.rs $(R)/u/libru_escritor.rlib $(R)/u/libru_programa.rlib
	$(RC) $(URFL) -C lto=fat --crate-name escritor_c --crate-type staticlib --extern ru_escritor=$(R)/u/libru_escritor.rlib --extern ru_oficina=$(R)/u/libru_oficina.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ $<
$(B)/rd/escritor: EXTRA := $(R)/u/libescritor_c.a
$(B)/rd/escritor: $(R)/u/libescritor_c.a
# Polen: el GPS para Firefox, y dos bibliotecas de Linux hechas aqui desde cero: la libudev con la que Firefox encuentra los puertos serie
# y el modulo de ALSA con el que suena y oye el microfono. Van dentro del programa y se dejan en el arbol del paquete al abrirlo
$(R)/u/liblugar_c.a: rust/programa/lugar_c.rs $(R)/u/libru_programa.rlib
	$(RC) $(URFL) -C lto=fat --crate-name lugar_c --crate-type staticlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ $<
PIC := $(subst relocation-model=static,relocation-model=pic,$(URFL)) -C lto=fat --crate-type staticlib
SOLIB := -shared --gc-sections -z noexecstack -z relro -s
$(R)/u/libudev.so.1: rust/polen/udev.rs rust/polen/base.rs rust/polen/udev.map $(R)/base/listo
	$(RC) $(PIC) --crate-name udev -o $(R)/u/libudev.a $<
	$(LD) $(SOLIB) -soname libudev.so.1 --version-script=rust/polen/udev.map -o $@ --whole-archive $(R)/u/libudev.a
# de la libasound solo hace falta el nombre: la de verdad la lleva el paquete
$(R)/u/alsa.so: rust/polen/alsa.rs rust/polen/base.rs rust/sonido/cambio.rs rust/polen/alsa.map $(R)/base/listo
	$(RC) $(PIC) --crate-name alsa -o $(R)/u/libalsa.a $<
	$(CC) --target=x86_64-unknown-linux-gnu -x c -c /dev/null -o $(R)/u/nombre.o
	$(LD) -shared -soname libasound.so.2 -o $(R)/u/nombre.so $(R)/u/nombre.o
	$(LD) $(SOLIB) --version-script=rust/polen/alsa.map -o $@ --whole-archive $(R)/u/libalsa.a --no-whole-archive --no-as-needed $(R)/u/nombre.so
$(B)/a/polen.o: $(R)/u/libudev.so.1 $(R)/u/alsa.so tools/polen/asound.conf
$(B)/rd/polen: EXTRA := $(R)/u/liblugar_c.a
$(B)/rd/polen: $(R)/u/liblugar_c.a
# programas
$(R)/u/%.a: rust/programas/%.rs $(R)/u/libru_programa.rlib $(R)/u/libru_marca.rlib rust.mk user/lib/version.h
	RU_VERSION="$(RU_VERSION)" RU_FECHA="$(RU_FECHA)" RU_BASE="$(RU_BASE)" $(RC) $(URFL) -C lto=fat --crate-name $* --crate-type staticlib --extern ru_programa=$(R)/u/libru_programa.rlib --extern ru_marca=$(R)/u/libru_marca.rlib -o $@ $<
$(patsubst %,$(B)/rd/%,$(RUAPPS)): $(B)/rd/%: $(R)/u/%.a $(LOBJ) user/lib/app.ld | $(B)/rd
	$(LD) -T user/lib/app.ld --gc-sections --oformat binary -z noexecstack -o $@ $(LOBJ) --whole-archive $< --no-whole-archive

# pruebas de las piezas puras, en el Mac. Las ventanas, ademas, contra las de C: misma imagen y mismos eventos
rust-probar:
	@mkdir -p $(R)/h && $(RC) --edition 2024 --test -D warnings -o $(R)/h/comun rust/comun/lib.rs && $(R)/h/comun
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/ventanas rust/ventanas/lib.rs && $(R)/h/ventanas
	@$(RC) --edition 2024 --test -D warnings -o $(R)/h/entrada rust/entrada/lib.rs && $(R)/h/entrada
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/marca rust/marca/lib.rs && $(R)/h/marca
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/memoria rust/memoria/lib.rs && $(R)/h/memoria
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/nucleos rust/nucleos/lib.rs && $(R)/h/nucleos
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/usb rust/usb/lib.rs && $(R)/h/usb
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/gps rust/gps/lib.rs && $(R)/h/gps
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/vision rust/vision/lib.rs && $(R)/h/vision
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/sonido rust/sonido/lib.rs && $(R)/h/sonido
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/red rust/red/lib.rs && $(R)/h/red
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/cara rust/cara/lib.rs && $(R)/h/cara
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/wifi rust/wifi/lib.rs && $(R)/h/wifi
	@tools/pruebas/pdf/prueba.sh $(R)/h/pdfk "$(RC)"
	@mkdir -p $(R)/h/of && $(RC) --edition 2024 -O --crate-type rlib --crate-name ru_pdf -o $(R)/h/of/libru_pdf.rlib rust/pdf/lib.rs
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings --extern ru_pdf=$(R)/h/of/libru_pdf.rlib -o $(R)/h/of/oficina rust/oficina/lib.rs && $(R)/h/of/oficina
	@$(RC) --edition 2024 -O --crate-type rlib --crate-name ru_oficina --extern ru_pdf=$(R)/h/of/libru_pdf.rlib -o $(R)/h/of/libru_oficina.rlib rust/oficina/lib.rs
	@$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -L $(R)/h/of --extern ru_oficina=$(R)/h/of/libru_oficina.rlib --extern ru_pdf=$(R)/h/of/libru_pdf.rlib -o $(R)/h/of/escritor rust/escritor/lib.rs && $(R)/h/of/escritor
	@tools/pruebas/usb/prueba.sh $(R)/h/u "$(RC)"
	@tools/pruebas/memoria/prueba.sh $(R)/h/m "$(RC)"
	@tools/pruebas/ventanas/prueba.sh $(R)/h/c "$(RC)"
	@tools/pruebas/entrada/prueba.sh $(R)/h/e "$(RC)"
.PHONY: rust-probar
