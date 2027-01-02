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
KRPIEZAS := comun mac ventanas entrada memoria nucleos usb sonido red cara wifi broadcom filtro huella
RUAPPS := $(patsubst rust/programas/%.rs,%,$(wildcard rust/programas/*.rs))

$(R)/base/listo: tools/rust_base.sh
	PATH="$(dir $(RUSTUP)):$$PATH" RU_RUST=$(RU_RUST) bash tools/rust_base.sh "$(CURDIR)/$(R)/base"
$(R)/k/libru_comun.rlib: rust/comun/lib.rs $(wildcard rust/comun/*.rs) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_comun --crate-type rlib --out-dir $(R)/k $<
$(R)/k/libru_ventanas.rlib: $(wildcard rust/ventanas/*.rs) kernel/font8x16.h $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_ventanas --crate-type rlib --out-dir $(R)/k rust/ventanas/lib.rs
$(R)/k/libru_entrada.rlib: rust/entrada/lib.rs $(wildcard rust/entrada/*.rs) $(R)/base/listo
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
$(R)/k/libru_mac.rlib: $(wildcard rust/mac/*.rs) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_mac --crate-type rlib --out-dir $(R)/k rust/mac/lib.rs
$(R)/k/libru_wifi.rlib: $(wildcard rust/wifi/*.rs) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_wifi --crate-type rlib --out-dir $(R)/k rust/wifi/lib.rs
# el WiFi Broadcom de los Mac: lo que se puede pensar sin tocar la tarjeta
$(R)/k/libru_broadcom.rlib: $(wildcard rust/broadcom/*.rs) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_broadcom --crate-type rlib --out-dir $(R)/k rust/broadcom/lib.rs
# el modo niños: a que sitios se puede ir (el nucleo) y la portada (el escritorio)
$(R)/k/libru_filtro.rlib: $(wildcard rust/filtro/*.rs) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_filtro --crate-type rlib --out-dir $(R)/k rust/filtro/lib.rs
$(R)/u/libru_filtro.rlib: $(wildcard rust/filtro/*.rs) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_filtro --crate-type rlib --out-dir $(R)/u rust/filtro/lib.rs
$(R)/k/libru_cara.rlib: $(wildcard rust/cara/*.rs rust/cara/*.bin) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_cara --crate-type rlib --out-dir $(R)/k rust/cara/lib.rs
$(R)/u/libru_cara.rlib: $(wildcard rust/cara/*.rs rust/cara/*.bin) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_cara --crate-type rlib --out-dir $(R)/u rust/cara/lib.rs
# el lector de huella de los ThinkPad
$(R)/k/libru_huella.rlib: $(wildcard rust/huella/*.rs) $(R)/base/listo
	mkdir -p $(R)/k && $(RC) $(KRFL) --crate-name ru_huella --crate-type rlib --out-dir $(R)/k rust/huella/lib.rs
$(R)/u/libru_huella.rlib: $(wildcard rust/huella/*.rs) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_huella --crate-type rlib --out-dir $(R)/u rust/huella/lib.rs
$(R)/u/libru_comun.rlib: rust/comun/lib.rs $(wildcard rust/comun/*.rs) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_comun --crate-type rlib --out-dir $(R)/u $<
$(R)/u/libru_gps.rlib: $(wildcard rust/gps/*.rs) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_gps --crate-type rlib --out-dir $(R)/u rust/gps/lib.rs
$(R)/u/libru_vision.rlib: rust/vision/lib.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_vision --crate-type rlib --out-dir $(R)/u $<
$(R)/u/libru_pdf.rlib: $(wildcard rust/pdf/*.rs) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_pdf --crate-type rlib --out-dir $(R)/u rust/pdf/lib.rs
$(R)/u/libru_sonido.rlib: rust/sonido/lib.rs rust/sonido/cambio.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_sonido --crate-type rlib --out-dir $(R)/u $<
UPIEZAS := comun gps vision sonido cara huella
$(R)/u/libru_programa.rlib: $(filter-out rust/programa/lugar_c.rs,$(wildcard rust/programa/*.rs)) $(foreach p,$(UPIEZAS),$(R)/u/libru_$(p).rlib)
	$(RC) $(URFL) --crate-name ru_programa --crate-type rlib $(foreach p,$(UPIEZAS),--extern ru_$(p)=$(R)/u/libru_$(p).rlib) --out-dir $(R)/u rust/programa/lib.rs
# nucleo
$(R)/k/libru_nucleo.a: $(wildcard rust/nucleo/*.rs rust/nucleo/usb/*.rs) $(foreach p,$(KRPIEZAS),$(R)/k/libru_$(p).rlib)
	$(RC) $(KRFL) -C lto=fat --crate-name ru_nucleo --crate-type staticlib $(foreach p,$(KRPIEZAS),--extern ru_$(p)=$(R)/k/libru_$(p).rlib) --out-dir $(R)/k rust/nucleo/lib.rs
# la imagen de Ru Flux, y lo que el escritorio (que sigue en C) tiene ya en Rust
$(R)/u/libru_marca.rlib: rust/marca/lib.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_marca --crate-type rlib --out-dir $(R)/u $<
$(R)/u/libescritorio_c.a: $(wildcard rust/escritorio/*.rs) $(R)/u/libru_marca.rlib $(R)/u/libru_llavero.rlib $(R)/u/libru_programa.rlib
	$(RC) $(URFL) -C lto=fat --crate-name escritorio_c --crate-type staticlib --extern ru_marca=$(R)/u/libru_marca.rlib --extern ru_llavero=$(R)/u/libru_llavero.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ rust/escritorio/lib.rs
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
# Corola: el motor de las apps web (rust/corola: HTML, CSS, colocar, pintar, lienzo y sonido; c.rs, lo que ve C). El pintado va mas optimizado
$(R)/u/libru_corola.rlib: $(filter-out rust/corola/c.rs,$(wildcard rust/corola/*.rs)) $(R)/u/libru_oficina.rlib
	$(RC) $(subst opt-level=2,opt-level=3,$(URFL)) --crate-name ru_corola --crate-type rlib --extern ru_oficina=$(R)/u/libru_oficina.rlib --out-dir $(R)/u rust/corola/lib.rs
$(R)/u/libcorola_c.a: rust/corola/c.rs $(R)/u/libru_corola.rlib $(R)/u/libru_programa.rlib
	$(RC) $(subst opt-level=2,opt-level=3,$(URFL)) -C lto=fat --check-cfg 'cfg(anfitrion)' --crate-name corola_c --crate-type staticlib --extern ru_corola=$(R)/u/libru_corola.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ $<
$(B)/rd/corola: EXTRA := $(COOBJ) $(CBOBJ) $(R)/u/libcorola_c.a
$(B)/rd/corola: $(COOBJ) $(CBOBJ) $(R)/u/libcorola_c.a
# el instalador usa el mismo motor, sin JavaScript: para mirar el HTML y pintar su icono
$(B)/rd/apps: EXTRA := $(B)/co/comun.o $(R)/u/libcorola_c.a
$(B)/rd/apps: $(B)/co/comun.o $(R)/u/libcorola_c.a
# el librillo del dialogo Imprimir (rust/librillo): va con la biblioteca, y lo lleva todo programa de 64 bits que imprima
$(R)/u/libru_librillo.rlib: rust/librillo/lib.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_librillo --crate-type rlib --out-dir $(R)/u $<
$(LIBRILLO): rust/librillo/c.rs $(R)/u/libru_librillo.rlib $(R)/u/libru_programa.rlib
	$(RC) $(URFL) -C lto=fat --crate-name librillo_c --crate-type staticlib --extern ru_librillo=$(R)/u/libru_librillo.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ $<
# LUMEN: modelos en el propio equipo (rust/modelo: el motor; user/apps/lumen/local.c: elegir, buscar y descargar). Las cuentas van mas optimizadas
$(R)/u/libru_modelo.rlib: $(filter-out rust/modelo/c.rs,$(wildcard rust/modelo/*.rs)) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(subst opt-level=2,opt-level=3,$(URFL)) --crate-name ru_modelo --crate-type rlib --out-dir $(R)/u rust/modelo/lib.rs
$(R)/u/libmodelo_c.a: rust/modelo/c.rs $(R)/u/libru_modelo.rlib $(R)/u/libru_programa.rlib
	$(RC) $(subst opt-level=2,opt-level=3,$(URFL)) -C lto=fat --crate-name modelo_c --crate-type staticlib --extern ru_modelo=$(R)/u/libru_modelo.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ $<
$(B)/a/lumen.o: user/apps/lumen/local.c user/apps/lumen/local.h
$(B)/rd/lumen: EXTRA := $(R)/u/libmodelo_c.a
$(B)/rd/lumen: $(R)/u/libmodelo_c.a
# Actualizar Firefox (rust/paquete: comprobar los paquetes de Alpine y rehacer el .zpk; user/apps/renueva.c: la ventana y las descargas)
$(R)/u/libru_paquete.rlib: $(filter-out rust/paquete/c.rs,$(wildcard rust/paquete/*.rs)) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(subst opt-level=2,opt-level=3,$(URFL)) --crate-name ru_paquete --crate-type rlib --out-dir $(R)/u rust/paquete/lib.rs
$(R)/u/libpaquete_c.a: rust/paquete/c.rs $(R)/u/libru_paquete.rlib $(R)/u/libru_programa.rlib
	$(RC) $(subst opt-level=2,opt-level=3,$(URFL)) -C lto=fat --crate-name paquete_c --crate-type staticlib --extern ru_paquete=$(R)/u/libru_paquete.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ $<
# librea es lo mismo para LibreOffice: instalarla y ponerla al dia
$(B)/a/renueva.o $(B)/a/librea.o: user/apps/renueva.c $(wildcard user/apps/renueva/*)
$(B)/rd/renueva $(B)/rd/librea: EXTRA := $(R)/u/libpaquete_c.a
$(B)/rd/renueva $(B)/rd/librea: $(R)/u/libpaquete_c.a
# El programa de la tarjeta Broadcom de los Mac (rust/sacafw: sacarlo del controlador para Linux; user/apps/brcm.c: la ventana y la descarga)
$(R)/u/libru_sacafw.rlib: $(filter-out rust/sacafw/c.rs,$(wildcard rust/sacafw/*.rs)) rust/broadcom/programa.rs rust/paquete/sumas.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(subst opt-level=2,opt-level=3,$(URFL)) --crate-name ru_sacafw --crate-type rlib --out-dir $(R)/u rust/sacafw/lib.rs
$(R)/u/libsacafw_c.a: rust/sacafw/c.rs $(R)/u/libru_sacafw.rlib $(R)/u/libru_programa.rlib
	$(RC) $(subst opt-level=2,opt-level=3,$(URFL)) -C lto=fat --crate-name sacafw_c --crate-type staticlib --extern ru_sacafw=$(R)/u/libru_sacafw.rlib --extern ru_programa=$(R)/u/libru_programa.rlib -o $@ $<
$(B)/rd/brcm: EXTRA := $(R)/u/libsacafw_c.a
$(B)/rd/brcm: $(R)/u/libsacafw_c.a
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
$(B)/a/polen.o: $(R)/u/libudev.so.1
$(B)/a/polen.o $(B)/a/libre.o: $(R)/u/alsa.so tools/polen/asound.conf
$(B)/rd/polen: EXTRA := $(R)/u/liblugar_c.a
$(B)/rd/polen: $(R)/u/liblugar_c.a
# ESCAQUE, el ajedrez con entrenador (rust/ajedrez: reglas, motor, lecciones y dibujo de las piezas)
$(R)/u/libru_ajedrez.rlib: $(wildcard rust/ajedrez/*.rs rust/ajedrez/*.txt) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(subst opt-level=2,opt-level=3,$(URFL)) --crate-name ru_ajedrez --crate-type rlib --out-dir $(R)/u rust/ajedrez/lib.rs
# el reproductor de música (rust/musica: formatos, etiquetas, ecualizador, biblioteca y lista) y el llavero (rust/llavero: cifrado, fichas y generador)
$(R)/u/libru_llavero.rlib: $(wildcard rust/llavero/*.rs) rust/paquete/sumas.rs rust/comun/llano.rs rust/comun/tabla.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(subst opt-level=2,opt-level=3,$(URFL)) --crate-name ru_llavero --crate-type rlib --out-dir $(R)/u rust/llavero/lib.rs
$(R)/u/libru_musica.rlib: $(wildcard rust/musica/*.rs) rust/comun/llano.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(subst opt-level=2,opt-level=3,$(URFL)) --crate-name ru_musica --crate-type rlib --out-dir $(R)/u rust/musica/lib.rs
# la libreta de contactos (rust/contactos: tarjetas vCard, teléfonos y tablas)
$(R)/u/libru_contactos.rlib: $(wildcard rust/contactos/*.rs) rust/comun/llano.rs rust/comun/tabla.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_contactos --crate-type rlib --out-dir $(R)/u rust/contactos/lib.rs
# el navegador Flamboyán (rust/navega: la barra, direcciones, historial, marcadores y pestañas)
$(R)/u/libru_navega.rlib: $(wildcard rust/navega/*.rs) rust/comun/llano.rs $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_navega --crate-type rlib --out-dir $(R)/u rust/navega/lib.rs
# la Escuela: lo que se pregunta y las reglas de los juegos (rust/escuela)
$(R)/u/libru_escuela.rlib: $(wildcard rust/escuela/*.rs rust/escuela/datos/*) $(R)/base/listo
	mkdir -p $(R)/u && $(RC) $(URFL) --crate-name ru_escuela --crate-type rlib --out-dir $(R)/u rust/escuela/lib.rs
$(R)/u/escuela.a: $(wildcard rust/programas/escuela/*.rs)
$(R)/u/flamboyan.a: $(wildcard rust/programas/flamboyan/*.rs)
$(R)/u/impresoras.a: $(wildcard rust/programas/impresoras/*.rs)
# programas
$(R)/u/%.a: rust/programas/%.rs $(R)/u/libru_programa.rlib $(R)/u/libru_marca.rlib $(R)/u/libru_ajedrez.rlib $(R)/u/libru_musica.rlib $(R)/u/libru_llavero.rlib $(R)/u/libru_contactos.rlib $(R)/u/libru_escuela.rlib $(R)/u/libru_navega.rlib rust.mk user/lib/version.h
	RU_VERSION="$(RU_VERSION)" RU_FECHA="$(RU_FECHA)" RU_BASE="$(RU_BASE)" $(RC) $(URFL) -C lto=fat --crate-name $* --crate-type staticlib --extern ru_programa=$(R)/u/libru_programa.rlib --extern ru_marca=$(R)/u/libru_marca.rlib --extern ru_ajedrez=$(R)/u/libru_ajedrez.rlib --extern ru_musica=$(R)/u/libru_musica.rlib --extern ru_llavero=$(R)/u/libru_llavero.rlib --extern ru_contactos=$(R)/u/libru_contactos.rlib --extern ru_escuela=$(R)/u/libru_escuela.rlib --extern ru_navega=$(R)/u/libru_navega.rlib -o $@ $<
$(patsubst %,$(B)/rd/%,$(RUAPPS)): $(B)/rd/%: $(R)/u/%.a $(LOBJ) $(LIBRILLO) user/lib/app.ld | $(B)/rd
	$(LD) -T user/lib/app.ld --gc-sections --oformat binary -z noexecstack -o $@ $(LOBJ) --whole-archive $< --no-whole-archive $(LIBRILLO)

# pruebas de las piezas puras, en el Mac. Las ventanas, ademas, contra las de C: misma imagen y mismos eventos
# cada pieza es independiente de las demas: se prueban varias a la vez, y lo que dice cada una sale entero al acabar
RP_PIEZAS := huella sacafw mac ventanas marca memoria nucleos usb gps vision sonido red cara wifi broadcom modelo paquete ajedrez musica llavero contactos filtro escuela navega librillo
RP_CONTRA_C := usb memoria ventanas entrada ajedrez
RP := rp-c-ventanas $(patsubst %,rp-%,comun entrada $(RP_PIEZAS) pdf oficina) $(patsubst %,rp-c-%,$(filter-out ventanas,$(RP_CONTRA_C)))
RP_DICE = >$(R)/h/$@.txt 2>&1; s=$$?; cat $(R)/h/$@.txt; exit $$s
rust-probar:
	@mkdir -p $(R)/h/of && $(MAKE) -s -k -j5 $(RP)
rp-comun rp-entrada: rp-%:
	@( $(RC) --edition 2024 --test -D warnings -o $(R)/h/$* rust/$*/lib.rs && $(R)/h/$* ) $(RP_DICE)
$(patsubst %,rp-%,$(RP_PIEZAS)): rp-%:
	@( $(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -o $(R)/h/$* rust/$*/lib.rs && $(R)/h/$* ) $(RP_DICE)
rp-pdf:
	@tools/pruebas/pdf/prueba.sh $(R)/h/pdfk "$(RC)" $(RP_DICE)
rp-oficina:
	@( $(RC) --edition 2024 -O --crate-type rlib --crate-name ru_pdf -o $(R)/h/of/libru_pdf.rlib rust/pdf/lib.rs && \
	$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings --extern ru_pdf=$(R)/h/of/libru_pdf.rlib -o $(R)/h/of/oficina rust/oficina/lib.rs && $(R)/h/of/oficina && \
	$(RC) --edition 2024 -O --crate-type rlib --crate-name ru_oficina --extern ru_pdf=$(R)/h/of/libru_pdf.rlib -o $(R)/h/of/libru_oficina.rlib rust/oficina/lib.rs && \
	$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -L $(R)/h/of --extern ru_oficina=$(R)/h/of/libru_oficina.rlib --extern ru_pdf=$(R)/h/of/libru_pdf.rlib -o $(R)/h/of/escritor rust/escritor/lib.rs && $(R)/h/of/escritor && \
	$(RC) --edition 2024 -O -C overflow-checks=on --test -D warnings -A dead_code -L $(R)/h/of --extern ru_oficina=$(R)/h/of/libru_oficina.rlib -o $(R)/h/of/corola rust/corola/lib.rs && $(R)/h/of/corola ) $(RP_DICE)
$(patsubst %,rp-c-%,$(RP_CONTRA_C)): rp-c-%:
	@tools/pruebas/$*/prueba.sh $(R)/h/c-$* "$(RC)" $(RP_DICE)
.PHONY: $(RP)
.PHONY: rust-probar
