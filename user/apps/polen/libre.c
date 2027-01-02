/* Lo que LibreOffice necesita de Ru Flux. Va incluido en user/apps/polen.c cuando se compila como "libre" (user/apps/libre.c).
   - Abrir un documento con LibreOffice ya abierta: se lanza otra vez su programa con el archivo; el ve que ya esta en marcha, le pasa el
     encargo y acaba.
   - Las ordenes sueltas (cat, mv, sed...) son todas busybox, y sus nombres los pone Alpine al instalar: aqui se ponen al abrir.
   - Ajustes de fabrica (zunzun.xcd): los documentos se guardan en DOCS, que es donde quedan en el disco; su casa esta en memoria. El usuario los
     puede cambiar en Opciones.
   - Enlaces e impresora: LibreOffice llama a /usr/bin/xdg-open con la direccion y a la orden de psprint.conf con el PDF. Las dos son
     guiones de tres lineas que dejan el encargo en SALE, y aqui se atiende */
#define SALE "/rd/tmp/.libre-sale"
enum { lg_on = 0 };
static char orden_[2048];   /* la orden, sin el archivo con el que se abrio */
static void pon_(const char *ruta, const char *t, int n, int modo) { int g = l_open(ruta, 0x241, modo); if (g < 0) { plog("polen: %s: %d", ruta, g); return; } l_write(g, t, n); l_close(g); }
static void pide(char *l) {
    char u[1200] = ""; if (l[0] && l[1] == ' ') { permite(l + 2); if (!url_de(l + 2, u, sizeof u)) { plog("polen: no se puede abrir %s", l + 2); return; } } else if (strcmp(l, "V")) return;
    if (ncola < 16 && strlen(orden_) + strlen(u) < 1290) snprintf(cola[ncola++], 1300, u[0] ? "%s \"%s\"" : "%s", orden_, u); plog("polen: abrir %s", u[0] ? l + 2 : "otra ventana"); }
static void sale(char *l) {
    char a[1100]; for (char *q = l + 6; l[0] == 'a' && strlen(l) > 6 && *q; q++) if ((u8)*q <= ' ' || *q == '"' || *q == '\'') { *q = 0; break; }   /* una direccion no lleva espacios ni comillas: que no pase por mas argumentos */
    if (!strncmp(l, "imprimir /zunzun/rd/tmp/polen/", 30) && !strstr(l, "..")) { snprintf(a, sizeof a, "--firefox %s", l + 16); z_spawn("/rd/bin/pdf", a); plog("polen: imprimir %s", l + 16); }   /* el Lector PDF imprime y lo borra */
    else if (!strncasecmp(l, "abrir http://", 13) || !strncasecmp(l, "abrir https://", 14)) { z_spawn(z_ff() ? "/rd/bin/polen" : "/rd/bin/browser", l + 6); plog("polen: enlace %s", tapa(l + 6)); }
    else if (!strncasecmp(l, "abrir mailto:", 13)) { char *q = strchr(l, '?'); if (q) *q = 0; snprintf(a, sizeof a, "--para %s", l + 13); z_spawn("/rd/bin/correo", a); plog("polen: correo"); }
    else plog("polen: no se abre %.60s", l); }
static void c_mira(void) { c_lee(PEDIDO, pide); c_lee(SALE, sale); if (everm) { for (int i = 0; i < ncola; i++) if (run(cola[i]) < 0) plog("polen: no se pudo pasar el encargo"); ncola = 0; } }
static void c_lugar(void) { }
extern const char alsaso[], alsaso_end[]; __asm__(".section .rodata\n.globl alsaso, alsaso_end\n.balign 16\nalsaso: .incbin \"build/rs/u/alsa.so\"\nalsaso_end: .byte 0\n.text\n");
extern const char alsacf[], alsacf_end[]; __asm__(".section .rodata\n.globl alsacf, alsacf_end\nalsacf: .incbin \"tools/polen/asound.conf\"\nalsacf_end: .byte 0\n.text\n");
#define ESPERA "#!/bin/sh\nd=/zunzun/rd/tmp; i=0; while [ -e $d/.libre-sale ] && [ $i -lt 40 ]; do usleep 50000; i=$((i+1)); done\n"
#define DEJA " > $d/.libre-sale.$$ && mv $d/.libre-sale.$$ $d/.libre-sale\n"
static void enlace(void) {
    static const char AB[] = ESPERA "printf 'abrir %s\\n' \"$1\"" DEJA, IM[] = ESPERA "f=polen/libreoffice-$$.pdf; cat > $d/$f && printf 'imprimir %s\\n' \"$d/$f\"" DEJA; char b[700]; strncpy0(orden_, cmd, sizeof orden_); z_unlink(SALE); z_mkdir("/rd/tmp/polen");
    static const char ORD[] = "[ awk basename cat chmod cp cut date dirname echo env expr false find grep head hostname id kill ln ls mkdir mktemp mv od printf ps pwd readlink realpath rm rmdir sed sleep sort stat tail tar tee test touch tr true uname uniq unzip usleep wc which xargs "; char o[32]; int k = 0;
    for (const char *p = ORD; *p; p++) if (*p != ' ') o[k++] = *p; else { char r[40]; o[k] = 0; k = 0; snprintf(r, 40, "/bin/%s", o); L2(88, "/bin/busybox", r); }
    pon_("/usr/bin/xdg-open", AB, sizeof AB - 1, 0755); pon_("/usr/bin/imprime", IM, sizeof IM - 1, 0755); L2(83, "/usr/lib/alsa-lib", 0755); pon_("/usr/lib/alsa-lib/libasound_module_pcm_zunzun.so", alsaso, alsaso_end - alsaso, 0755); pon_("/etc/asound.conf", alsacf, alsacf_end - alsacf, 0644);
    /* una sola impresora: la de Ru Flux. Al imprimir sale el dialogo del sistema, con las que haya y el papel de cada una */
    zprinter pr[12]; int np = zp_printers(pr, 12), carta = TH.lang == L_EN; for (int i = np - 1; i >= 0; i--) if (!i || pr[i].def) { carta = pr[i].paper == 1; if (pr[i].def) break; }
    pon_("/usr/bin/paperconf", carta ? "#!/bin/sh\necho letter\n" : "#!/bin/sh\necho a4\n", carta ? 22 : 18, 0755);   /* a quien pregunta LibreOffice por el papel de esta casa */
    int n = snprintf(b, sizeof b, "[__Global_Printer_Defaults__]\n\n[%s]\nPrinter=SGENPRT/%s\nDefaultPrinter=1\nLocation=\nComment=\nCommand=/usr/bin/imprime\nPDFDevice=1\nColorDevice=1\nColorDepth=24\nPageSize=%s\n", _("Impresora de Ru Flux"), _("Impresora de Ru Flux"), carta ? "Letter" : "A4");
    pon_("/usr/lib/libreoffice/share/psprint/psprint.conf", b, n, 0644);
    static const char XC[] = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<oor:data xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:oor=\"http://openoffice.org/2001/registry\"><dependency file=\"main\"/>"
        "<oor:component-data oor:package=\"org.openoffice.Office\" oor:name=\"Paths\"><node oor:name=\"Variables\"><prop oor:name=\"Work\"><value>%s</value></prop></node></oor:component-data>"
        "<oor:component-data oor:package=\"org.openoffice.Office\" oor:name=\"Recovery\"><node oor:name=\"AutoSave\"><prop oor:name=\"TimeIntervall\"><value>5</value></prop></node></oor:component-data>"
        "<oor:component-data oor:package=\"org.openoffice.Office\" oor:name=\"Common\"><node oor:name=\"Misc\"><prop oor:name=\"ShowTipOfTheDay\"><value>false</value></prop></node></oor:component-data></oor:data>\n";
    char dd[200], du[700], x[sizeof XC + 700]; z_docdir(dd); if (!url_de(dd, du, sizeof du)) strcpy(du, "file:///zunzun"); n = snprintf(x, sizeof x, XC, du); pon_("/usr/lib/libreoffice/share/registry/zunzun.xcd", x, n, 0644); }
