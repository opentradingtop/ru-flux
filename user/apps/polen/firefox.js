// Enlace entre Firefox y ZunzunOS (Polen). polen.c lo deja como zunzun.cfg y Firefox lo ejecuta al arrancar.
// Habla por /run/user/1000/zunzun, una orden por linea. Recibe: "abrir URL", "ventana [URL]", "imprimir URL", "lugar ..." (ver abajo), "revisar", "vuelta". Envia: "listo", "actualizar", "imprimir RUTA.pdf", "lugar si|no", "log TEXTO".
(function () {
  "use strict";
  const CASA = "/zunzun/rd/tmp/polen/", LENGUA = @LENGUA@, NINOS = @NINOS@;   // NINOS: null, o en el modo niños las webs permitidas y las páginas de inicio y de «esta no» (polen/ninos.c)
  const T = (es, en, de) => [es, en, de][LENGUA];   // el idioma del sistema
  const { setTimeout } = ChromeUtils.importESModule("resource://gre/modules/Timer.sys.mjs");
  const { NetUtil } = ChromeUtils.importESModule("resource://gre/modules/NetUtil.sys.mjs");
  const IOUtils = Cu.getGlobalForObject(Services).IOUtils, SISTEMA = Services.scriptSecurityManager.getSystemPrincipal();
  let sal = null, resto = "", listo = false;
  const di = t => { try { const b = unescape(encodeURIComponent(t + "\n")); sal.write(b, b.length); } catch (e) {} };
  const log = t => di("log " + String(t).replace(/\s+/g, " ").slice(0, 300));
  const espera = ms => new Promise(r => setTimeout(r, ms));
  const ventana = () => Services.wm.getMostRecentWindow("navigator:browser");

  // ----- abrir -----
  async function cargada(b, u) {   // espera a que esa pestana tenga cargada la pagina u (o cualquiera, sin u)
    for (let i = 0; i < 300; i++) { await espera(200); const s = b.currentURI ? b.currentURI.spec : ""; if (!b.webProgress.isLoadingDocument && (u ? s == u || s.startsWith(u + "#") : s && s != "about:blank")) return true; } return false; }
  // al registro, de las webs solo va el sitio: ni la direccion entera (puede llevar un telefono o una clave) ni el titulo
  const sitio = u => { try { const x = Services.io.newURI(u); return /^https?$/.test(x.scheme) ? x.host : u; } catch (e) { return "?"; } };
  const anota = (b, u) => cargada(b, u).then(si => log((si ? "abierta " : "sin abrir ") + (b.currentURI.schemeIs("https") ? sitio(b.currentURI.spec) : b.contentTitle))).catch(() => {});
  function abrir(u) {
    const w = ventana(); if (!w) return;
    // WhatsApp Web solo funciona en una pestana: si ya esta abierto, la conversacion que se pide (Contactos) va a esa
    if (/^https:\/\/web\.whatsapp\.com\//.test(u)) for (const v of Services.wm.getEnumerator("navigator:browser")) for (const t of v.gBrowser.tabs) if (/^https:\/\/web\.whatsapp\.com\//.test(t.linkedBrowser.currentURI.spec)) {
      v.gBrowser.selectedTab = t; t.linkedBrowser.fixupAndLoadURIString(u, { triggeringPrincipal: SISTEMA }); v.focus(); log("misma pestana " + sitio(u)); return; }
    w.switchToTabHavingURI(u, true, { triggeringPrincipal: SISTEMA }); w.focus(); anota(w.gBrowser.selectedBrowser, Services.io.newURI(u).spec);
  }
  function abrirVentana(u) {   // otra ventana, con la pagina u o con la de inicio
    const w = ventana(); if (!w) return;
    if (u) w.openTrustedLinkIn(u, "window"); else if (w.OpenBrowserWindow) w.OpenBrowserWindow(); else w.openTrustedLinkIn("about:home", "window");
    log("ventana nueva " + sitio(u));
  }
  async function abrirImprimir(u) {
    abrir(u); const w = ventana(), b = w.gBrowser.selectedBrowser;
    await cargada(b, Services.io.newURI(u).spec);
    await espera(500); w.PrintUtils.startPrintWindow(b.browsingContext);
  }
  function orden(l) {
    const i = l.indexOf(" "), o = i < 0 ? l : l.slice(0, i), a = i < 0 ? "" : l.slice(i + 1);
    if (o == "abrir") abrir(a); else if (o == "ventana") abrirVentana(a); else if (o == "imprimir") abrirImprimir(a).catch(e => log("imprimir: " + e)); else if (o == "lugar") lugar(a); else if (o == "revisar") recuerda(); else if (o == "vuelta") vuelta();
  }

  // ----- donde estamos: lo dice el GPS que haya enchufado. Firefox pregunta al usuario por cada pagina, como siempre; solo cambia de donde sale la respuesta -----
  // "lugar LAT LON ALTURA ERROR ERROR_ALTURA RUMBO VELOCIDAD" (enteros: las dos primeras por 1e7 y las demas por 100) o "lugar no" si no hay GPS:
  // entonces responde lo de siempre, que lo calcula por la red (se pide por su numero: por el nombre ya responde este)
  const GEO = "@mozilla.org/geolocation/provider;1", deRed = () => Components.manager.getClassObject(Components.ID("{77da64d3-7458-4920-9491-86cc9914f904}"), Ci.nsIFactory).createInstance(Ci.nsIGeolocationProvider); let escucha = null, red = null;
  const sinRed = () => { if (red) { const r = red; red = null; try { r.shutdown(); } catch (e) {} } };
  const num = (t, k) => { const v = +t; return v <= -999999999999 ? NaN : v / k; };
  function lugar(a) {
    if (!escucha) return;
    if (a == "no") { if (!red) try { red = deRed(); red.startup(); red.watch(escucha); } catch (e) { red = null; log("lugar: " + e); } return; }
    const [lat, lon, alt, err, errAlt, rumbo, vel] = a.split(" "); sinRed();
    const coords = { latitude: num(lat, 1e7), longitude: num(lon, 1e7), altitude: num(alt, 100), accuracy: num(err, 100), altitudeAccuracy: num(errAlt, 100), heading: num(rumbo, 100), speed: num(vel, 100), QueryInterface: ChromeUtils.generateQI(["nsIDOMGeoPositionCoords"]) };
    try { escucha.update({ coords, address: null, timestamp: Date.now(), QueryInterface: ChromeUtils.generateQI(["nsIDOMGeoPosition"]) }); } catch (e) { log("lugar: " + e); }
  }
  const proveedor = {
    QueryInterface: ChromeUtils.generateQI(["nsIGeolocationProvider"]),
    startup() {}, setHighAccuracy() {},
    watch(c) { escucha = c; di("lugar si"); },
    shutdown() { escucha = null; sinRed(); di("lugar no"); },
  };
  try { Components.manager.QueryInterface(Ci.nsIComponentRegistrar).registerFactory(Components.ID("{6d1b7e52-0c1f-4f0e-9a55-52555f464c58}"), "GPS de Ru Flux", GEO, { QueryInterface: ChromeUtils.generateQI(["nsIFactory"]), createInstance: iid => proveedor.QueryInterface(iid) }); } catch (e) { Cu.reportError(e); }   // si falla, que Firefox se abra igual

  // ----- imprimir: Firefox compone las paginas en un PDF y ZunzunOS pregunta la impresora, el papel y la calidad, y lo imprime -----
  const limpio = t => (t || "").replace(/\.pdf$/i, "").replace(/[\u0000-\u001f\\/:*?"<>|%]+/g, " ").replace(/^[\s.]+|\s+$/g, "").slice(0, 70).trim() || "Firefox";
  let cuantos = 0;
  async function ruta(t) { await IOUtils.makeDirectory(CASA, { ignoreExisting: true, createAncestors: true }); const r = CASA + limpio(t) + (cuantos++ ? " " + cuantos : "") + ".pdf"; await IOUtils.remove(r, { ignoreAbsent: true }); return r; }
  async function entrega(r) {   // el archivo se acaba de escribir en otro hilo: se espera a que este entero
    let n = -1; for (let i = 0; i < 600; i++) { let s = 0; try { s = (await IOUtils.stat(r)).size; } catch (e) {} if (s > 0 && s == n) { di("imprimir " + r); return; } n = s; await espera(100); } log("el PDF no llego a escribirse"); }
  const PDF = "Mozilla Save to PDF";
  function dialogo(win) {   // print.html
    const H = win.PrintEventHandler; if (!H || H.zunzun) return; H.zunzun = true; let r = null;
    win.pickFileName = async titulo => { try { return (r = await ruta(titulo)); } catch (e) { log("ruta: " + e); throw e; } };
    const P = H.print.bind(H), G = H.getPrintDestinations.bind(H);
    const D = H._doPrint.bind(H); H._doPrint = async (a, b) => { try { return await D(a, b); } catch (e) { r = null; log("al componer: " + e); throw e; } };
    H.print = async s => { const ok = await P(s); if (ok && r) entrega(r); return ok; };
    H.getPrintDestinations = async () => { const q = await G(), d = q.destinations.find(x => x.value == PDF); if (d) { delete d.nameId; d.name = T("Impresora o PDF", "Printer or PDF", "Drucker oder PDF"); q.destinations = [d]; q.selectedPrinter = d; } return q; };
    const E = win.document.getElementById("open-dialog-link"); if (E) E.style.display = "none";   // no hay otro dialogo del sistema que el nuestro
    // este panel solo compone las paginas: la impresora o el PDF se eligen despues, en nuestro dialogo. Se dice aqui y se quita una lista de una sola cosa
    const S = win.document.getElementById("destination"); if (S) { for (const x of [...S.children]) x.hidden = x.style.display = "none"; const n = S.appendChild(win.document.createElement("p")); n.style.margin = "0"; n.textContent = T("La impresora, o guardar como PDF, se elige en la ventana siguiente.", "You choose the printer, or save as PDF, in the next window.", "Den Drucker oder das Speichern als PDF wählst du im nächsten Fenster."); }
    const B = win.customElements.get("print-button"); if (B) B.prototype.update = function () { this.removeAttribute("data-l10n-id"); this.textContent = T("Imprimir…", "Print…", "Drucken…"); };
  }
  Services.obs.addObserver(win => { try { if (win.location.href == "chrome://global/content/print.html") win.addEventListener("DOMContentLoaded", () => { try { dialogo(win); } catch (e) { log("dialogo: " + e); } }, { capture: true, once: true }); } catch (e) {} }, "chrome-document-global-created");
  // un PDF abierto en Firefox se imprime tal cual, con los campos rellenos, y no la imagen de sus paginas
  function trae(url) { return new Promise((ok, mal) => { const c = NetUtil.newChannel({ uri: url, loadUsingSystemPrincipal: true }); c.loadFlags |= Ci.nsIRequest.LOAD_FROM_CACHE; NetUtil.asyncFetch(c, (s, st) => { if (!Components.isSuccessCode(st)) { mal(new Error("descarga " + st)); return; } try { const n = s.available(), b = Cc["@mozilla.org/binaryinputstream;1"].createInstance(Ci.nsIBinaryInputStream); b.setInputStream(s); ok(new Uint8Array(b.readByteArray(n))); } catch (e) { mal(e); } }); }); }
  async function original(bc) {
    const A = bc.currentWindowGlobal.getActor("Pdfjs"), titulo = bc.top.embedderElement.contentTitle;
    const d = await new Promise((ok, mal) => { A._saveURL = m => { delete A._saveURL; ok(m.data); }; A.sendAsyncMessage("PDFJS:Save"); setTimeout(() => { delete A._saveURL; mal(new Error("el visor no responde")); }, 15000); });
    const b = await trae(d.blobUrl); if (!String.fromCharCode(...b.subarray(0, 1024)).includes("%PDF")) throw new Error("no es un PDF");
    const r = await ruta(d.filename && d.filename != "document.pdf" ? d.filename : titulo); await IOUtils.write(r, b); di("imprimir " + r);
  }
  function navegador(w) {
    const U = w.PrintUtils; if (!U || U.zunzun) return; U.zunzun = true; try { vigila(w); } catch (e) { log("vigila: " + e); } const S = U.startPrintWindow;
    U.startPrintWindow = function (bc, o) {
      let pdf = false; try { pdf = !(o && o.windowDotPrintOpenWindowInfo) && bc.currentWindowGlobal.documentPrincipal.spec == "resource://pdf.js/web/viewer.html"; } catch (e) {}
      if (!pdf) return S.call(U, bc, o); original(bc).catch(e => { log("pdf: " + e); S.call(U, bc, o); }); return null;
    };
  }

  // ----- actualizar: este Firefox viene sin actualizador y lo que da Mozilla para Linux aqui no funciona. Lo hace Ru Flux (user/apps/renueva.c) -----
  function avisa(caja, id, texto, boton) {
    if (caja.getNotificationWithValue(id)) return;
    caja.appendNotification(id, { label: texto, priority: caja.PRIORITY_INFO_HIGH }, [{ label: boton || T("Buscar actualización", "Check for updates", "Nach Update suchen"), callback: () => { di("actualizar"); } }]).then(() => log("aviso " + id), e => log("aviso: " + e));
  }
  const MOZILLA = () => T("Lo que se descarga en esta página no funciona en Ru Flux: es para otros Linux. Firefox se actualiza desde aquí.", "What this page downloads does not work on Ru Flux: it is for other Linux systems. Firefox is updated from here.", "Was diese Seite herunterlädt, läuft nicht unter Ru Flux: Es ist für andere Linux-Systeme. Firefox wird von hier aus aktualisiert.");
  const recuerda = () => { const w = ventana(); if (w) avisa(w.gNotificationBox, "zunzun-revisar", T("Hace más de un mes que no se busca una versión nueva de Firefox. Las nuevas traen arreglos de seguridad.", "It has been over a month since Firefox was last checked for a new version. New versions bring security fixes.", "Seit über einem Monat wurde nicht mehr nach einer neuen Firefox-Version gesucht. Neue Versionen beheben Sicherheitslücken.")); };
  const vuelta = () => { const w = ventana(); if (w) w.gNotificationBox.appendNotification("zunzun-vuelta", { label: T("La versión de Firefox que se puso no llegó a abrirse, así que Ru Flux ha vuelto a la anterior, que sí funciona. Tus marcadores y contraseñas están como estaban.", "The version of Firefox that was put in place did not open, so Ru Flux has gone back to the previous one, which works. Your bookmarks and passwords are as they were.", "Die eingesetzte Firefox-Version ließ sich nicht öffnen, deshalb ist Ru Flux zur vorherigen zurückgekehrt, die funktioniert. Deine Lesezeichen und Passwörter sind unverändert."), priority: w.gNotificationBox.PRIORITY_INFO_HIGH }, []).then(() => log("aviso vuelta"), e => log("aviso: " + e)); };
  const daFirefox = u => { try { return /(^|\.)firefox\.com$/.test(u.host) || (/^(www\.)?mozilla\.org$/.test(u.host) && /\/firefox(\/|$)/.test(u.filePath)); } catch (e) { return false; } };
  // en el modo niños, si una pagina no se abre porque no esta en la lista, se explica con palabras en vez de con un error
  const fuera = u => { try { return /^https?$/.test(u.scheme) && !NINOS.todo && !NINOS.webs.some(d => u.host == d || u.host.endsWith("." + d)); } catch (e) { return false; } };
  function guarda(w) {
    const mal = (b, u) => { if (fuera(u)) setTimeout(() => { b.fixupAndLoadURIString(NINOS.no + "#" + encodeURIComponent(u.host), { triggeringPrincipal: SISTEMA }); log("fuera de la lista: " + u.host); }, 0); };
    w.gBrowser.addTabsProgressListener({
      onLocationChange(b, p, r, u, f) { if (p.isTopLevel && f & Ci.nsIWebProgressListener.LOCATION_CHANGE_ERROR_PAGE) mal(b, u); },
      onStateChange(b, p, r, f, s) { if (p.isTopLevel && f & Ci.nsIWebProgressListener.STATE_STOP && s == Cr.NS_ERROR_BLOCKED_BY_POLICY && r instanceof Ci.nsIChannel) mal(b, r.URI); } });
  }
  function vigila(w) {
    if (NINOS) { guarda(w); return; }
    w.gBrowser.addTabsProgressListener({ onLocationChange(b, p, r, u) { if (p.isTopLevel && daFirefox(u)) setTimeout(() => { try { if (daFirefox(b.currentURI)) avisa(w.gBrowser.getNotificationBox(b), "zunzun-mozilla", MOZILLA()); } catch (e) { log("aviso: " + e); } }, 500); } });
  }
  // en aleman y sin su idioma (el paquete solo trae espanol e ingles): se ofrece traerlo
  const sinAleman = () => { const w = ventana(); if (w && LENGUA == 2 && !NINOS && !Services.locale.availableLocales.includes("de")) avisa(w.gNotificationBox, "zunzun-aleman", "Firefox gibt es auch auf Deutsch: Ru Flux lädt die Sprache von Mozilla (ein halbes Megabyte).", "Deutsch laden"); };
  function acerca(win) {   // Acerca de Firefox: donde otros llevan el boton de actualizar
    const c = win.document.getElementById("updateBox"); if (!c || c.firstElementChild) return; const b = win.document.createXULElement("button"); b.id = "zunzunActualizar"; b.setAttribute("label", T("Buscar actualizaciones…", "Check for updates…", "Nach Updates suchen…"));
    b.addEventListener("command", () => { di("actualizar"); win.close(); }); c.append(b); log("acerca con boton");
  }
  Services.obs.addObserver(win => { try { if (win.location.href == "chrome://browser/content/aboutDialog.xhtml") win.addEventListener("load", () => { try { acerca(win); } catch (e) { log("acerca: " + e); } }, { once: true }); } catch (e) {} }, "chrome-document-global-created");

  // ----- conexion -----
  function conecta() {
    const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile); f.initWithPath("/run/user/1000/zunzun");
    const t = Cc["@mozilla.org/network/socket-transport-service;1"].getService(Ci.nsISocketTransportService).createUnixDomainTransport(f);
    sal = t.openOutputStream(0, 0, 0); const e = t.openInputStream(0, 0, 0).QueryInterface(Ci.nsIAsyncInputStream), hilo = Services.tm.mainThread;
    e.asyncWait({ onInputStreamReady(s) { let n; try { n = s.available(); } catch (x) { return; } if (n) { const b = Cc["@mozilla.org/binaryinputstream;1"].createInstance(Ci.nsIBinaryInputStream); b.setInputStream(s); resto += b.readBytes(n); } for (let i; (i = resto.indexOf("\n")) >= 0;) { const l = resto.slice(0, i); resto = resto.slice(i + 1); try { orden(l); } catch (x) { log(l + ": " + x); } } s.asyncWait(this, 0, 0, hilo); } }, 0, 0, hilo);
    di("listo"); if (LENGUA == 2) setTimeout(() => { try { log("idioma " + Services.locale.appLocaleAsBCP47); sinAleman(); } catch (e) { log("idioma: " + e); } }, 3000);
  }
  Services.obs.addObserver(w => { try { navegador(w); if (!listo) { listo = true; conecta(); anota(w.gBrowser.selectedBrowser); } } catch (e) { log(e); } }, "browser-delayed-startup-finished");
  // papel y opciones de partida: los fondos de color se imprimen y no se anade la direccion de la pagina al borde
  const K = "print.printer_Mozilla_Save_to_PDF.";
  defaultPref(K + "print_bgcolor", true); defaultPref(K + "print_bgimages", true); defaultPref(K + "print_paper_id", "@PAPEL@");
  for (const x of ["header", "footer"]) for (const y of ["left", "center", "right"]) defaultPref(K + "print_" + x + y, "");
  defaultPref("pdfjs.printResolution", 300);
  defaultPref("extensions.startupScanScopes", 4);   // que mire en cada arranque si hay un idioma nuevo: si no, solo lo hace al cambiar de version y el aleman recien traido no saldria
  defaultPref("browser.startup.couldRestoreSession.count", -1);   // sin la barra que propone recuperar pestanas
})();
