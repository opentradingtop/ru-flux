// Enlace entre Firefox y ZunzunOS (Polen). polen.c lo deja como zunzun.cfg y Firefox lo ejecuta al arrancar.
// Habla por /run/user/1000/zunzun, una orden por linea. Recibe: "abrir URL", "ventana [URL]", "imprimir URL", "lugar ..." (ver abajo). Envia: "listo", "imprimir RUTA.pdf", "lugar si|no", "log TEXTO".
(function () {
  "use strict";
  const CASA = "/zunzun/rd/tmp/polen/", ES = @ES@;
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
  const anota = (b, u) => cargada(b, u).then(si => log((si ? "abierta " : "sin abrir ") + b.contentTitle)).catch(() => {});
  function abrir(u) {
    const w = ventana(); if (!w) return;
    w.switchToTabHavingURI(u, true, { triggeringPrincipal: SISTEMA }); w.focus(); anota(w.gBrowser.selectedBrowser, Services.io.newURI(u).spec);
  }
  function abrirVentana(u) {   // otra ventana, con la pagina u o con la de inicio
    const w = ventana(); if (!w) return;
    if (u) w.openTrustedLinkIn(u, "window"); else if (w.OpenBrowserWindow) w.OpenBrowserWindow(); else w.openTrustedLinkIn("about:home", "window");
    log("ventana nueva " + u);
  }
  async function abrirImprimir(u) {
    abrir(u); const w = ventana(), b = w.gBrowser.selectedBrowser;
    await cargada(b, Services.io.newURI(u).spec);
    await espera(500); w.PrintUtils.startPrintWindow(b.browsingContext);
  }
  function orden(l) {
    const i = l.indexOf(" "), o = i < 0 ? l : l.slice(0, i), a = i < 0 ? "" : l.slice(i + 1);
    if (o == "abrir") abrir(a); else if (o == "ventana") abrirVentana(a); else if (o == "imprimir") abrirImprimir(a).catch(e => log("imprimir: " + e)); else if (o == "lugar") lugar(a);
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
    H.getPrintDestinations = async () => { const q = await G(), d = q.destinations.find(x => x.value == PDF); if (d) { delete d.nameId; d.name = ES ? "Impresora o PDF" : "Printer or PDF"; q.destinations = [d]; q.selectedPrinter = d; } return q; };
    const E = win.document.getElementById("open-dialog-link"); if (E) E.style.display = "none";   // no hay otro dialogo del sistema que el nuestro
    // este panel solo compone las paginas: la impresora o el PDF se eligen despues, en nuestro dialogo. Se dice aqui y se quita una lista de una sola cosa
    const S = win.document.getElementById("destination"); if (S) { for (const x of [...S.children]) x.hidden = x.style.display = "none"; const n = S.appendChild(win.document.createElement("p")); n.style.margin = "0"; n.textContent = ES ? "La impresora, o guardar como PDF, se elige en la ventana siguiente." : "You choose the printer, or save as PDF, in the next window."; }
    const B = win.customElements.get("print-button"); if (B) B.prototype.update = function () { this.removeAttribute("data-l10n-id"); this.textContent = ES ? "Imprimir…" : "Print…"; };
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
    const U = w.PrintUtils; if (!U || U.zunzun) return; U.zunzun = true; const S = U.startPrintWindow;
    U.startPrintWindow = function (bc, o) {
      let pdf = false; try { pdf = !(o && o.windowDotPrintOpenWindowInfo) && bc.currentWindowGlobal.documentPrincipal.spec == "resource://pdf.js/web/viewer.html"; } catch (e) {}
      if (!pdf) return S.call(U, bc, o); original(bc).catch(e => { log("pdf: " + e); S.call(U, bc, o); }); return null;
    };
  }

  // ----- conexion -----
  function conecta() {
    const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile); f.initWithPath("/run/user/1000/zunzun");
    const t = Cc["@mozilla.org/network/socket-transport-service;1"].getService(Ci.nsISocketTransportService).createUnixDomainTransport(f);
    sal = t.openOutputStream(0, 0, 0); const e = t.openInputStream(0, 0, 0).QueryInterface(Ci.nsIAsyncInputStream), hilo = Services.tm.mainThread;
    e.asyncWait({ onInputStreamReady(s) { let n; try { n = s.available(); } catch (x) { return; } if (n) { const b = Cc["@mozilla.org/binaryinputstream;1"].createInstance(Ci.nsIBinaryInputStream); b.setInputStream(s); resto += b.readBytes(n); } for (let i; (i = resto.indexOf("\n")) >= 0;) { const l = resto.slice(0, i); resto = resto.slice(i + 1); try { orden(l); } catch (x) { log(l + ": " + x); } } s.asyncWait(this, 0, 0, hilo); } }, 0, 0, hilo);
    di("listo");
  }
  Services.obs.addObserver(w => { try { navegador(w); if (!listo) { listo = true; conecta(); anota(w.gBrowser.selectedBrowser); } } catch (e) { log(e); } }, "browser-delayed-startup-finished");
  // papel y opciones de partida: los fondos de color se imprimen y no se anade la direccion de la pagina al borde
  const K = "print.printer_Mozilla_Save_to_PDF.";
  defaultPref(K + "print_bgcolor", true); defaultPref(K + "print_bgimages", true); defaultPref(K + "print_paper_id", "@PAPEL@");
  for (const x of ["header", "footer"]) for (const y of ["left", "center", "right"]) defaultPref(K + "print_" + x + y, "");
  defaultPref("pdfjs.printResolution", 300);
  defaultPref("browser.startup.couldRestoreSession.count", -1);   // sin la barra que propone recuperar pestanas
})();
