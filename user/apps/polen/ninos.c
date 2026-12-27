/* Firefox en el modo ninos. Quien no deja salir a otras webs es el nucleo; esto es para que se entienda y no haya por donde despistarse: la pagina de
   inicio con las webs de la lista, una pagina que lo explica cuando se intenta ir a otra, y sin complementos, ventanas privadas, cuentas ni ajustes
   avanzados. Son las normas que Firefox trae para colegios (policies.json). Entra por #include en user/apps/polen.c */
#define NIN_DIR "/usr/share/zunzun-ninos"
#define NIN_INI "file://" NIN_DIR "/inicio.html"
#define NIN_NO "file://" NIN_DIR "/no.html"
static void nin_cada(sb_t *b, const char *antes, const char *tras) {   /* cada dominio permitido, una vez */
    znino a; z_ninos_lee(&a); const zninoweb *w; int n = z_ninos_webs(&w), k = 0; static char ya[160][64]; int ny = 0;
    for (int i = 0; i < a.ns + n; i++) { char l[400]; if (i < a.ns) strncpy0(l, a.sitio[i], 400); else { const zninoweb *v = &w[i - a.ns]; if (v->edad > a.edad || z_ninos_quitada(&a, v->dominio)) continue; const char *d = v->dominio; if (!strncmp(d, "www.", 4)) d += 4; snprintf(l, 400, "%s,%s", d, v->otros); }
        for (char *p = l; p && *p;) { char *e = strchr(p, ','); if (e) *e++ = 0; int hay = !*p; for (int j = 0; j < ny; j++) hay |= !strcmp(ya[j], p); if (!hay && ny < 160) { strncpy0(ya[ny++], p, 64); sb_f(b, "%s%s%s%s", k++ ? "," : "", antes, p, tras); } p = e; } } }
static void ninos_js(sb_t *b) { znino a; z_ninos_lee(&a); sb_f(b, "{ todo: %s, inicio: \"%s\", no: \"%s\", webs: [", a.web == 2 ? "true" : "false", NIN_INI, NIN_NO); nin_cada(b, "\"", "\""); sb_s(b, "] }"); }
static void ninos_pon_(void) {
    znino a; z_ninos_lee(&a); L2(83, NIN_DIR, 0755); L2(83, "/usr/lib/firefox-esr/distribution", 0755); sb_t p = {0}, q = {0}, j = {0}; z_ninos_inicio(&p); z_ninos_no(&q, "", NIN_INI); pon(NIN_DIR "/inicio.html", p.p, p.n); pon(NIN_DIR "/no.html", q.p, q.n);
    sb_s(&j, "{\"policies\":{\"DisableAppUpdate\":true,\"DisableTelemetry\":true,\"DisableFirefoxStudies\":true,\"DisablePocket\":true,\"DisableFirefoxAccounts\":true,\"DisablePrivateBrowsing\":true,\"DisableDeveloperTools\":true,\"DisableProfileImport\":true,\"DisableSetDesktopBackground\":true,"
        "\"BlockAboutConfig\":true,\"BlockAboutAddons\":true,\"BlockAboutProfiles\":true,\"BlockAboutSupport\":true,\"DontCheckDefaultBrowser\":true,\"OfferToSaveLogins\":false,\"NoDefaultBookmarks\":true,\"NetworkPrediction\":false,\"CaptivePortal\":false,\"SearchSuggestEnabled\":false,"
        "\"OverrideFirstRunPage\":\"\",\"OverridePostUpdatePage\":\"\",\"DNSOverHTTPS\":{\"Enabled\":false,\"Locked\":true},\"Proxy\":{\"Mode\":\"none\",\"Locked\":true},\"InstallAddonsPermission\":{\"Default\":false},\"ExtensionSettings\":{\"*\":{\"installation_mode\":\"blocked\",\"allowed_types\":[\"locale\"]},\"langpack-es-ES@firefox.mozilla.org\":{\"installation_mode\":\"allowed\"},\"langpack-de@firefox.mozilla.org\":{\"installation_mode\":\"allowed\"}},"
        "\"Permissions\":{\"Camera\":{\"BlockNewRequests\":true,\"Locked\":true},\"Microphone\":{\"BlockNewRequests\":true,\"Locked\":true},\"Location\":{\"BlockNewRequests\":true,\"Locked\":true},\"Notifications\":{\"BlockNewRequests\":true,\"Locked\":true}},"
        "\"FirefoxHome\":{\"Search\":false,\"TopSites\":false,\"SponsoredTopSites\":false,\"Highlights\":false,\"Pocket\":false,\"SponsoredPocket\":false,\"Snippets\":false,\"Locked\":true},");
    sb_f(&j, "\"Homepage\":{\"URL\":\"%s\",\"Locked\":true,\"StartPage\":\"homepage\"},\"NewTabPage\":false", NIN_INI);
    if (a.web != 2) { sb_s(&j, ",\"WebsiteFilter\":{\"Block\":[\"<all_urls>\"],\"Exceptions\":[\"file:///usr/share/zunzun-ninos/*\",\"file:///zunzun/*\""); if (a.web) { sb_s(&j, ","); nin_cada(&j, "\"*://*.", "/*\""); } sb_s(&j, "]}"); }
    sb_s(&j, "}}\n"); pon("/usr/lib/firefox-esr/distribution/policies.json", j.p, j.n); plog("polen: ninos: %d anos, web %d, normas %ld bytes", a.edad, a.web, j.n); free(p.p); free(q.p); free(j.p); }
