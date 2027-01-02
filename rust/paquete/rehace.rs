//! El paquete nuevo: los archivos de los paquetes descargados y, copiado tal cual, lo del paquete viejo que sigue valiendo.
use crate::indice::{da, necesita, sin_revision, Pieza};
use crate::tar::{limpia, Clase, Entrada, Recibe, Tar};
use crate::zpk::{suma, Arbol, Escritor, Nodo, Paquete, ARCHIVO, CARPETA, ENLACE};
use crate::{apk, infla, Error, Escribe, Lee, Res};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// La lista de lo que lleva el paquete (se ve en «Acerca de» y la da `tools/polen/firefox/raiz.sh`) y de quién es cada archivo.
pub const LISTA: &str = "usr/share/licenses/PAQUETES.TXT";
const DUENOS: &str = "usr/share/licenses/PAQUETES.LST";
const CONF: &str = "etc/polen.txt";
/// Los programas de Linux que Ru Flux sabe poner y poner al día, y lo que hay que saber de cada uno.
pub struct Programa {
    pub nombre: &'static str,
    /// El paquete de Alpine que le da la versión.
    pub principal: &'static str,
    /// Su carpeta, y donde busca sus bibliotecas antes que en las del sistema.
    carpeta: &'static str,
    libs: &'static str,
    /// Lo que Ru Flux pone de su parte: no lo cambia ningún paquete.
    nuestro: &'static [&'static str],
    /// Lo que no necesita. Con `*` al final, todo lo que empiece así.
    sobra: &'static [&'static str],
    /// De las traducciones de GTK, las que se quedan.
    idiomas: &'static [&'static str],
    /// Lo que tiene que poder cargarse, además del programa; con `*`, todas las bibliotecas de esa carpeta.
    raices: &'static [&'static str],
}
/// Lo que pone `tools/polen/firefox.sh`; lo que sobra es lo mismo que `tools/polen/firefox/exclusiones.txt`.
pub static FIREFOX: Programa = Programa {
    nombre: "Firefox",
    principal: "firefox-esr",
    carpeta: "usr/lib/firefox-esr",
    libs: "usr/lib/firefox-esr",
    nuestro: &[
        CONF,
        "etc/asound.conf",
        "usr/bin/bwrap",
        "usr/lib/alsa-lib/libasound_module_pcm_zunzun.so",
        "usr/lib/firefox-esr/browser/defaults/preferences/zunzun.js",
        "usr/lib/firefox-esr/browser/extensions",
    ],
    sobra: &[
        "usr/lib/firefox-esr/crashreporter", "usr/lib/firefox-esr/crashhelper", "usr/lib/pulseaudio", "usr/share/hwdata",
        "usr/share/icons/Adwaita/cursors/wait", "usr/share/icons/Adwaita/cursors/progress", "usr/lib/libpulse*",
    ],
    idiomas: &["es"],
    raices: &["usr/lib/firefox-esr/libxul.so"],
};
/// Se instala desde cero: su semilla (`user/res/libreoffice.zpk`, la hace `tools/polen/libreoffice/semilla.sh`) solo trae la lista de
/// componentes y lo nuestro. Sobran las piezas para otros escritorios (Qt, KDE, GTK 4) y las que arrastran una tarjeta gráfica.
pub static LIBREOFFICE: Programa = Programa {
    nombre: "LibreOffice",
    principal: "libreoffice-common",
    carpeta: "usr/lib/libreoffice",
    libs: "usr/lib/libreoffice/program",
    nuestro: &[
        CONF, "etc/passwd", "etc/group", "usr/bin/bwrap", "usr/share/glib-2.0/schemas/gschemas.compiled", "usr/share/mime/mime.cache",
        "usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache", "usr/lib/gtk-3.0/3.0.0/immodules.cache", "usr/share/hyphen", "usr/share/mythes", "usr/share/hunspell/es_ES.aff",
        "usr/share/hunspell/es_ES.dic", "usr/share/fonts/caladea",
    ],
    sobra: &[
        "usr/lib/libreoffice/program/libvclplug_gtk4lo.so", "usr/lib/libreoffice/program/libvclplug_genlo.so", "usr/lib/libreoffice/program/libavmediagtk.so", "usr/lib/libreoffice/program/libavmediaqt6.so",
        "usr/lib/libreoffice/program/libofficebean.so", "usr/lib/libreoffice/program/gengal.bin", "usr/lib/libreoffice/program/libvclplug_qt*", "usr/lib/libreoffice/program/libvclplug_kf*",
        "usr/share/icons/Adwaita/cursors/wait", "usr/share/icons/Adwaita/cursors/progress", "usr/share/gir-1.0", "usr/share/gtk-doc", "usr/share/bash-completion", "usr/share/vala", "usr/include",
        "usr/lib/gstreamer-1.0/libgstopengl.so", "usr/lib/gstreamer-1.0/libgstximagesink.so", "usr/lib/gstreamer-1.0/libgstxvimagesink.so", "usr/lib/gstreamer-1.0/libgstcdparanoia.so", "usr/lib/libgstgl-1.0.so*",
    ],
    idiomas: &["es", "de"],
    raices: &["usr/lib/libreoffice/program/*"],
};
impl Programa {
    /// De qué programa es un paquete, por su `etc/polen.txt`.
    fn de(conf: &str) -> &'static Programa {
        if conf.lines().any(|l| l.strip_prefix("nombre=") == Some(LIBREOFFICE.nombre)) { &LIBREOFFICE } else { &FIREFOX }
    }
    fn nuestro(&self, r: &str) -> bool { self.nuestro.iter().any(|c| dentro(r, c)) }
    fn sobra(&self, r: &str) -> bool {
        let idioma = r.strip_prefix("usr/share/locale/").and_then(|x| x.split('/').next());
        let es = |c: &&str| c.strip_suffix('*').map_or_else(|| dentro(r, c), |c| r.starts_with(c));
        SOBRA.iter().chain(self.sobra).chain(&DEL_SISTEMA).any(es) || idioma.is_some_and(|i| !self.idiomas.contains(&i) && i != "locale.alias")
    }
}
/// De qué programa es este paquete.
pub fn programa<L: Lee>(p: &mut Paquete<L>) -> Res<&'static Programa> {
    Ok(Programa::de(core::str::from_utf8(&p.entero(CONF)?).map_err(|_| Error::Formato)?))
}
/// Los componentes que el paquete dice que no quiere aunque otros los pidan (`sin=`, en `etc/polen.txt`).
pub fn sin<L: Lee>(p: &mut Paquete<L>) -> Res<Vec<String>> {
    let t = String::from_utf8(p.entero(CONF)?).map_err(|_| Error::Formato)?;
    Ok(t.lines().filter_map(|l| l.strip_prefix("sin=")).flat_map(str::split_whitespace).map(String::from).collect())
}
/// Lo que no necesita ninguno.
const SOBRA: [&str; 13] = [
    "usr/share/man", "usr/share/doc", "usr/share/apk", "lib/apk", "usr/lib/apk", "sbin/apk", "usr/bin/apk", "etc/apk", "var/cache", "var/log", "media", "mnt", "srv",
];
/// Lo que ponen el núcleo y `polen.c` al abrir el paquete: lo mismo que deja fuera `tools/polen/firefox/raiz.sh`. La carpeta `/proc`
/// vacía de Alpine tapaba la del sistema, y sin ella Firefox no encuentra su propio programa.
const DEL_SISTEMA: [&str; 6] = ["dev", "proc", "sys", "etc/hosts", "etc/hostname", "etc/resolv.conf"];
fn dentro(r: &str, c: &str) -> bool { r.strip_prefix(c).is_some_and(|x| x.is_empty() || x.starts_with('/')) }

/// Lo que lleva un paquete: nombre, versión, licencia y página.
pub type Linea = [String; 4];
/// De la lista del paquete: la versión de Firefox y los componentes.
pub fn lista(t: &str) -> (String, Vec<Linea>) {
    let mut l = t.lines();
    let version = l.next().and_then(|x| x.split(' ').nth(1)).unwrap_or("").to_string();
    let v = l.filter_map(|x| {
        let mut c = x.splitn(4, "  ").map(String::from);
        Some([c.next()?, c.next()?, c.next().unwrap_or_default(), c.next().unwrap_or_default()])
    });
    (version, v.collect())
}

/// Un aviso de Firefox que hay que quitar en memoria (ver `sin_campo_vacio` en `user/apps/polen.c`): dónde está en esta versión.
const CAMPO: [u8; 14] = [0x48, 0xC7, 0x06, 0, 0, 0, 0, 0x41, 0xF6, 0x40, 0x10, 1, 0x0F, 0x85];
/// Busca `CAMPO` en lo que va pasando.
#[derive(Default)]
struct Busca { cola: Vec<u8>, pos: u64, donde: Vec<u64> }
impl Busca {
    fn mira(&mut self, b: &[u8]) {
        let k = self.cola.len();
        self.cola.extend_from_slice(b);
        let mut i = 0;
        while let Some(j) = self.cola[i..].windows(CAMPO.len()).position(|w| w[0] == CAMPO[0] && w[1..] == CAMPO[1..]) {
            self.donde.push(self.pos - k as u64 + (i + j) as u64);
            i += j + 1;
        }
        self.pos += b.len() as u64;
        let n = self.cola.len().saturating_sub(CAMPO.len() - 1);
        self.cola.drain(..n);
    }
}

/// Va poniendo en el paquete nuevo los archivos de un `.apk`.
struct Pone<'a, 'b> {
    pr: &'static Programa,
    e: &'a mut Escritor<'b>,
    viejo: &'a Arbol,
    nuevo: &'a mut Arbol,
    duenos: &'a mut String,
    /// Dónde se está escribiendo el archivo de ahora; nada, si no se guarda.
    ruta: Option<String>,
    busca: Option<Busca>,
    campo: &'a mut Option<u64>,
}
impl Pone<'_, '_> {
    /// La ruta de verdad, si alguna de sus carpetas es un enlace a otra.
    fn real(&self, r: &str) -> Res<String> {
        let mut r = r.to_string();
        'otra: for _ in 0..8 {
            for (i, _) in r.match_indices('/') {
                let a = &r[..i];
                if let Some(n) = self.nuevo.get(a).or(self.viejo.get(a)).filter(|n| n.es(ENLACE)) {
                    let base = if n.enlace.starts_with('/') { "" } else { a.rsplit_once('/').map_or("", |x| x.0) };
                    r = limpia(&format!("{base}/{}/{}", n.enlace, &r[i..]))?;
                    continue 'otra;
                }
            }
            return Ok(r);
        }
        Err(Error::Formato)
    }
}
impl Recibe for Pone<'_, '_> {
    fn entrada(&mut self, n: Entrada) -> Res<()> {
        self.ruta = None;
        if n.ruta.is_empty() || n.ruta.starts_with('.') || self.pr.sobra(&n.ruta) {
            return Ok(());
        }
        let r = self.real(&n.ruta)?;
        if self.pr.nuestro(&r) || self.pr.sobra(&r) {
            return Ok(());
        }
        let hay = self.nuevo.get(&r).or(self.viejo.get(&r));
        let modo = match n.clase {
            // donde ya hay una carpeta, o un enlace a ella, se queda
            Clase::Carpeta if hay.is_some_and(|h| h.es(ENLACE)) => return Ok(()),
            Clase::Carpeta => CARPETA | n.permisos,
            _ if hay.is_some_and(|h| h.es(CARPETA)) => return Ok(()),
            Clase::Enlace => ENLACE | 0o777,
            Clase::Archivo | Clase::Mismo => ARCHIVO | n.permisos,
        };
        if n.clase != Clase::Carpeta {
            self.duenos.push_str(&r);
            self.duenos.push('\n');
        }
        let nodo = match n.clase {
            Clase::Mismo => self.nuevo.get(&self.real(&n.enlace)?).ok_or(Error::Formato)?.clone(),
            Clase::Enlace => Nodo { modo, enlace: n.enlace, ..Nodo::default() },
            Clase::Carpeta => Nodo { modo, ..Nodo::default() },
            Clase::Archivo => {
                self.e.alinea()?;
                self.ruta = Some(r.clone());
                self.busca = r.ends_with("/libxul.so").then(Busca::default);
                Nodo { modo, tam: n.tam, sitio: if n.tam > 0 { self.e.aqui() } else { 0 }, enlace: String::new() }
            }
        };
        self.nuevo.insert(r, nodo);
        Ok(())
    }
    fn datos(&mut self, b: &[u8]) -> Res<()> {
        if self.ruta.is_none() {
            return Ok(());
        }
        if let Some(x) = &mut self.busca {
            x.mira(b);
        }
        self.e.pon(b)
    }
    fn fin(&mut self) -> Res<()> {
        if let (Some(_), Some(x)) = (self.ruta.take(), self.busca.take()) {
            // solo si está una vez se sabe cuál es
            *self.campo = if let [d] = x.donde[..] { Some(d) } else { None };
        }
        Ok(())
    }
}

/// Quita lo que tenían los paquetes que se cambian y ya no tienen: `fuera`, por la lista de dueños, si el paquete viejo la lleva.
/// Las bibliotecas viejas que se quedarían sin nadie que las use se buscan por el nombre.
fn limpieza(pr: &Programa, viejo: &mut Arbol, nuevo: &Arbol, mut fuera: BTreeSet<String>, cambian: &[&Pieza], quedan: &[&Pieza]) {
    if cambian.iter().any(|p| p.nombre == pr.principal) && pr.principal == FIREFOX.principal {
        fuera.extend(viejo.iter().filter(|(r, n)| dentro(r, pr.carpeta) && !n.es(CARPETA)).map(|x| x.0.clone()));
    }
    let usan: BTreeSet<&str> = quedan.iter().flat_map(|p| necesita(p)).chain(quedan.iter().flat_map(|p| da(p))).filter_map(|d| d.strip_prefix("so:")).collect();
    let tronco = |s: &str| s.split_once(".so.").map(|x| x.0.to_string());
    let renovadas: BTreeSet<String> = cambian.iter().flat_map(|p| da(p)).filter_map(|d| d.strip_prefix("so:")).filter_map(tronco).collect();
    for (r, n) in viejo.iter().filter(|(_, n)| n.es(ENLACE)) {
        let Some((c @ ("usr/lib" | "lib"), nombre)) = r.rsplit_once('/') else { continue };
        if !tronco(nombre).is_some_and(|t| renovadas.contains(&t)) {
            continue;
        }
        let destino = format!("{c}/{}", n.enlace);
        // el enlace es de otra versión que ya nadie pide, o apunta ahora a otro archivo: el de antes sobra
        let muerto = !nuevo.contains_key(r) && !usan.contains(nombre);
        if muerto {
            fuera.insert(r.clone());
        }
        if (muerto || nuevo.get(r).is_some_and(|x| x.enlace != n.enlace)) && viejo.get(&destino).is_some_and(|x| x.es(ARCHIVO)) {
            fuera.insert(destino);
        }
    }
    viejo.retain(|r, n| !DEL_SISTEMA.iter().any(|c| dentro(r, c)) && (n.es(CARPETA) || pr.nuestro(r) || !fuera.contains(r)));
}

/// El índice de un diccionario de sinónimos (MyThes): la primera línea es cómo está escrito; después, cada palabra va en una línea con
/// `|` y cuántas acepciones tiene, y las acepciones detrás. El índice son las palabras, en orden, con el sitio de cada una.
pub fn indice_sinonimos(b: &[u8]) -> Res<Vec<u8>> {
    let mut l = b.split_inclusive(|c| *c == b'\n');
    let cabeza = l.next().ok_or(Error::Formato)?;
    let (mut aqui, mut v) = (cabeza.len(), Vec::new());
    while let Some(x) = l.next() {
        let desde = aqui;
        aqui += x.len();
        let t = x.trim_ascii_end();
        let Some(i) = t.iter().rposition(|c| *c == b'|') else { if t.is_empty() { continue } else { return Err(Error::Formato) } };
        let n: usize = core::str::from_utf8(&t[i + 1..]).ok().and_then(|n| n.parse().ok()).ok_or(Error::Formato)?;
        for _ in 0..n {
            aqui += l.next().ok_or(Error::Formato)?.len();
        }
        v.push((&t[..i], desde));
    }
    v.sort();
    let mut o = cabeza.trim_ascii_end().to_vec();
    o.extend_from_slice(format!("\n{}\n", v.len()).as_bytes());
    for (p, d) in v {
        o.extend_from_slice(p);
        o.extend_from_slice(format!("|{d}\n").as_bytes());
    }
    Ok(o)
}

/// Con qué se hace el paquete nuevo.
pub struct Encargo<'a> {
    /// Los paquetes que cambian, en el orden en que los da `trae`, y todos los que quedan puestos según el índice.
    pub cambian: Vec<&'a Pieza<'a>>,
    pub quedan: Vec<&'a Pieza<'a>>,
    /// Archivos sueltos: el idioma español de Mozilla.
    pub sueltos: Vec<(String, Vec<u8>)>,
}
pub struct Hecho {
    pub total: u64,
    /// La suma de cada trozo, para `repasa`.
    pub sumas: Vec<u64>,
    pub version: String,
    /// Se sabe dónde está lo de `CAMPO`: sin eso, algún día el micrófono podría no salir en las páginas. Si Firefox no cambia, se sigue
    /// sabiendo: el paquete que viene con el sistema no lo apunta porque `polen.c` ya lo trae puesto.
    pub campo: bool,
}
pub fn rehace<L: Lee>(
    viejo: &mut Paquete<L>,
    sal: &mut dyn Escribe,
    x: &Encargo,
    trae: &mut dyn FnMut(usize) -> Res<Vec<u8>>,
    di: &mut dyn FnMut(u64, u64) -> bool,
) -> Res<Hecho> {
    let mut sigue = |a: u64, b: u64| if di(a, b) { Ok(()) } else { Err(Error::Parado) };
    let texto = |b: Vec<u8>| String::from_utf8(b).map_err(|_| Error::Formato);
    let (mut version, mut lineas) = lista(&texto(viejo.entero(LISTA)?)?);
    let mut duenos: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if viejo.arbol.contains_key(DUENOS) {
        let mut de = String::new();
        for l in texto(viejo.entero(DUENOS)?)?.lines() {
            match l.strip_prefix('*') {
                Some(n) => de = n.into(),
                None => duenos.entry(de.clone()).or_default().push(l.into()),
            }
        }
    }
    let mut conf = texto(viejo.entero(CONF)?)?;
    let pr = Programa::de(&conf);
    let mut e = Escritor::nuevo(sal)?;
    let (mut nuevo, mut arbol) = (Arbol::new(), core::mem::take(&mut viejo.arbol));
    let total = x.cambian.iter().map(|p| p.tam).sum::<u64>() + viejo.trozos() as u64 * 1024;
    let (mut hecho, mut campo) = (0, None);
    let mut tenian: BTreeSet<String> = BTreeSet::new();

    // ----- lo descargado -----
    for (i, p) in x.cambian.iter().enumerate() {
        let b = trae(i)?;
        let datos = apk::mira(&b, p)?;
        let mut suyos = String::new();
        let mut pone = Pone { pr, e: &mut e, viejo: &arbol, nuevo: &mut nuevo, duenos: &mut suyos, ruta: None, busca: None, campo: &mut campo };
        let (mut t, mut d) = (Tar::default(), &b[datos..]);
        while !d.is_empty() {
            let k = infla::gz(d, &mut |c| { sigue(hecho, total)?; t.come(c, &mut pone) })?;
            d = &d[k..];
        }
        t.cierra()?;
        hecho += p.tam;
        if let Some(v) = duenos.insert(p.nombre.into(), suyos.lines().map(String::from).collect()) {
            tenian.extend(v);
        }
        let l = [p.nombre.into(), p.version.into(), p.licencia.into(), p.pagina.into()];
        match lineas.iter_mut().find(|y| y[0] == p.nombre) {
            Some(y) => *y = l,
            None => lineas.push(l),
        }
        if p.nombre == pr.principal {
            version = sin_revision(p.version).into();
        }
        if p.nombre == FIREFOX.principal {
            if let Some(y) = lineas.iter_mut().find(|y| y[0] == "es-ES.xpi") {
                y[1] = version.clone();
            }
            conf = conf.lines().filter(|l| !l.starts_with("campo=")).map(|l| format!("{l}\n")).collect();
            conf.push_str(&format!("campo={}\n", campo.unwrap_or(0)));
        }
    }
    limpieza(pr, &mut arbol, &nuevo, tenian, &x.cambian, &x.quedan);
    // Alpine está juntando /lib, /bin y /sbin con los de /usr: lo que se mude queda enlazado desde donde estaba
    for c in ["lib", "bin", "sbin"] {
        let mudados: Vec<String> = arbol
            .range(format!("{c}/")..format!("{c}0"))
            .filter(|(r, n)| !n.es(CARPETA) && !nuevo.contains_key(*r))
            .map(|x| x.0.clone())
            .filter(|r| nuevo.get(&format!("usr/{r}")).is_some_and(|n| !n.es(CARPETA) && n.enlace != format!("/{r}") && n.enlace != format!("../../{r}")))
            .collect();
        for r in mudados {
            let enlace = format!("/usr/{r}");
            nuevo.insert(r, Nodo { modo: ENLACE | 0o777, enlace, ..Nodo::default() });
        }
    }

    // ----- lo que escribe Ru Flux -----
    lineas.sort();
    let mut t = format!("{} {version} para Ru Flux: componentes, version, licencia y pagina\n\n", pr.nombre);
    lineas.iter().for_each(|l| t.push_str(&format!("{}\n", l.join("  ").trim_end())));
    let d: String = duenos.iter().map(|(n, v)| format!("*{n}\n{}", v.iter().map(|r| format!("{r}\n")).collect::<String>())).collect();
    let propios = [(LISTA, t.as_bytes()), (DUENOS, d.as_bytes()), (CONF, conf.as_bytes())];
    for (r, b) in propios.into_iter().chain(x.sueltos.iter().map(|(r, b)| (&**r, &**b))) {
        e.alinea()?;
        nuevo.insert(r.into(), Nodo { modo: ARCHIVO | 0o644, tam: b.len() as u64, sitio: e.aqui(), enlace: String::new() });
        e.pon(b)?;
    }

    // ----- lo de antes: los trozos con algo que siga valiendo se copian sin tocarlos -----
    arbol.retain(|r, _| !nuevo.contains_key(r));
    let mut vivos = Vec::new();
    vivos.resize(viejo.trozos(), false);
    let bits = crate::zpk::TROZO.trailing_zeros();
    for n in arbol.values().filter(|n| n.tam > 0 && n.es(ARCHIVO)) {
        let (a, b) = ((n.sitio >> bits) as usize, ((n.sitio + n.tam - 1) >> bits) as usize);
        vivos.get_mut(a..=b).ok_or(Error::Formato)?.fill(true);
    }
    let (mut donde, mut b) = (Vec::new(), Vec::new());
    for (i, v) in vivos.iter().enumerate() {
        sigue(hecho + i as u64 * 1024, total)?;
        donde.push(if *v { let crudo = viejo.trozo(i, &mut b)?; e.copia(&b, crudo)? } else { 0 });
    }
    for (r, mut n) in arbol {
        if n.tam > 0 && n.es(ARCHIVO) {
            n.sitio = donde[(n.sitio >> bits) as usize] << bits | n.sitio & ((1 << bits) - 1);
        }
        nuevo.insert(r, n);
    }
    // que ninguna carpeta falte, ni se quede una vacía donde solo había algo que ya no está
    let rutas: Vec<String> = nuevo.keys().cloned().collect();
    for r in &rutas {
        for (i, _) in r.match_indices('/') {
            let c = nuevo.entry(r[..i].into()).or_insert(Nodo { modo: CARPETA | 0o755, ..Nodo::default() });
            if !c.es(CARPETA) {
                return Err(Error::Formato);
            }
        }
    }
    let (ocupa, sumas) = e.acaba(&nuevo)?;
    sigue(total, total)?;
    Ok(Hecho { total: ocupa, sumas, version, campo: !conf.lines().any(|l| l == "campo=0") })
}

fn le(b: &[u8], i: usize, n: usize) -> Option<u64> { Some(b.get(i..i + n)?.iter().rev().fold(0, |a, x| a << 8 | *x as u64)) }
/// Las bibliotecas que pide un programa (las `DT_NEEDED` de un ELF de 64 bits). Nada, si no es un programa.
fn pide<L: Lee>(p: &mut Paquete<L>, ruta: &str) -> Res<Vec<String>> {
    let c = p.parte(ruta, 0, 4096)?;
    let mut o = Vec::new();
    if !c.starts_with(b"\x7fELF\x02") {
        return Ok(o);
    }
    let mut hace = || -> Option<Res<()>> {
        let (tabla, uno, n) = (le(&c, 32, 8)? as usize, le(&c, 54, 2)? as usize, le(&c, 56, 2)? as usize);
        // de cada segmento: qué es, dónde está en el archivo, en qué dirección va y cuánto ocupa
        let seg: Option<Vec<[u64; 4]>> = (0..n).map(|i| tabla + i * uno).map(|s| Some([le(&c, s, 4)?, le(&c, s + 8, 8)?, le(&c, s + 16, 8)?, le(&c, s + 32, 8)?])).collect();
        let seg = seg?;
        let Some(d) = seg.iter().find(|s| s[0] == 2) else { return Some(Ok(())) };
        let d = match p.parte(ruta, d[1], d[3].min(1 << 16) as usize) { Ok(d) => d, Err(e) => return Some(Err(e)) };
        let v: Vec<(u64, u64)> = d.as_chunks::<16>().0.iter().map(|x| (le(x, 0, 8).unwrap_or(0), le(x, 8, 8).unwrap_or(0))).take_while(|x| x.0 != 0).collect();
        let de = |k| v.iter().find(|x| x.0 == k).map(|x| x.1);
        let (textos, largo) = (de(5)?, de(10)?);
        let s = seg.iter().find(|s| s[0] == 1 && (s[2]..s[2] + s[3]).contains(&textos))?;
        let t = match p.parte(ruta, textos - s[2] + s[1], largo.min(1 << 24) as usize) { Ok(t) => t, Err(e) => return Some(Err(e)) };
        for (_, k) in v.iter().filter(|x| x.0 == 1) {
            let t = t.get(*k as usize..)?;
            o.push(core::str::from_utf8(&t[..t.iter().position(|c| *c == 0)?]).ok()?.into());
        }
        Some(Ok(()))
    };
    hace().ok_or(Error::Formato)??;
    Ok(o)
}
/// ¿Se podría abrir? Que esté el programa, que nada tape lo que pone el sistema y que cada biblioteca que piden Firefox, y las que él
/// pide, estén en el paquete. No asegura que funcione, pero lo que aquí no pasa seguro que no se abre.
pub fn vale<L: Lee>(p: &mut Paquete<L>) -> Res<()> {
    if p.arbol.keys().any(|r| DEL_SISTEMA.iter().any(|c| dentro(r, c))) {
        return Err(Error::Formato);
    }
    let conf = String::from_utf8(p.entero(CONF)?).map_err(|_| Error::Formato)?;
    let pr = Programa::de(&conf);
    let sitios = [pr.libs, "usr/lib", "lib"];
    let mut falta = Vec::new();
    for r in pr.raices {
        match r.strip_suffix('*') {
            // todas: si a una le falta algo, lo que ella hace no iría, aunque el programa se abra
            Some(c) => falta.extend(p.arbol.iter().filter(|(r, n)| r.strip_prefix(c).is_some_and(|x| !x.contains('/') && x.ends_with(".so")) && n.es(ARCHIVO)).map(|x| x.0.clone())),
            None => falta.push(p.sigue(r).ok_or(Error::Falta)?),
        }
    }
    if falta.is_empty() {
        return Err(Error::Falta);
    }
    if let Some(o) = conf.lines().find_map(|l| l.strip_prefix("orden=")) {
        let programa = o.split(' ').next().unwrap_or("").trim_start_matches('/');
        falta.push(p.sigue(programa).ok_or(Error::Falta)?);
    }
    let mut vistas: BTreeSet<String> = falta.iter().cloned().collect();
    while let Some(r) = falta.pop() {
        for b in pide(p, &r)? {
            let Some(donde) = sitios.iter().map(|s| format!("{s}/{b}")).find(|x| p.sigue(x).is_some()) else { return Err(Error::Falta) };
            let real = p.sigue(&donde).ok_or(Error::Falta)?;
            if vistas.insert(real.clone()) {
                falta.push(real);
            }
        }
    }
    Ok(())
}
/// Vuelve a leer lo escrito y lo compara: hay memorias USB que dicen que han guardado lo que no han guardado.
pub fn repasa<L: Lee>(l: L, h: &Hecho, di: &mut dyn FnMut(u64, u64) -> bool) -> Res<()> {
    if l.largo() != h.total {
        return Err(Error::Escritura);
    }
    let mut p = Paquete::abre(l)?;
    let n = p.trozos();
    if n != h.sumas.len() {
        return Err(Error::Escritura);
    }
    let mut b = Vec::new();
    for (i, s) in h.sumas.iter().enumerate() {
        p.trozo(i, &mut b)?;
        if suma(&b) != *s {
            return Err(Error::Escritura);
        }
        if !di(i as u64, n as u64) {
            return Err(Error::Parado);
        }
    }
    vale(&mut p)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::indice;
    use crate::sumas::{hex, Sha1, Sha256};
    use crate::tar::pruebas::pieza;
    impl Lee for Vec<u8> {
        fn lee(&mut self, d: u64, b: &mut [u8]) -> bool { self.get(d as usize..d as usize + b.len()).map(|x| b.copy_from_slice(x)).is_some() }
        fn largo(&self) -> u64 { self.len() as u64 }
    }
    impl Escribe for Vec<u8> {
        fn pon(&mut self, b: &[u8]) -> bool { self.extend_from_slice(b); true }
        fn en(&mut self, d: u64, b: &[u8]) -> bool { self[d as usize..d as usize + b.len()].copy_from_slice(b); true }
    }
    fn gz(d: &[u8]) -> Vec<u8> {   // sin comprimir: aquí da igual
        let mut o = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
        let mut t = d.chunks(65535).peekable();
        while let Some(c) = t.next() {
            o.push(t.peek().is_none() as u8);
            o.extend_from_slice(&(c.len() as u16).to_le_bytes());
            o.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
            o.extend_from_slice(c);
        }
        o.extend_from_slice(&[0; 4]);
        o.extend_from_slice(&(d.len() as u32).to_le_bytes());
        o
    }
    type Cosa<'a> = (&'a str, u8, &'a str, &'a [u8]);
    fn hace_apk(nombre: &str, version: &str, v: &[Cosa]) -> (Vec<u8>, Vec<u8>) {
        let mut t = Vec::new();
        v.iter().for_each(|(r, k, e, d)| pieza(&mut t, r, *k, e, d));
        t.extend_from_slice(&[0; 1024]);
        let datos = gz(&t);
        let mut f = Vec::new();
        pieza(&mut f, ".PKGINFO", b'0', "", format!("# x\npkgname = {nombre}\npkgver = {version}\ndatahash = {}\n", hex(&Sha256::de(&datos))).as_bytes());
        let ficha = gz(&f);
        let suma = Sha1::de(&ficha).to_vec();
        let mut s = Vec::new();
        pieza(&mut s, ".SIGN.RSA.quien", b'0', "", &[1; 512]);
        ([gz(&s), ficha, datos].concat(), suma)
    }
    fn hace_zpk(v: &[Cosa]) -> Vec<u8> {
        let (mut o, mut a) = (Vec::new(), Arbol::new());
        let mut e = Escritor::nuevo(&mut o).unwrap();
        for (r, k, enlace, d) in v {
            for (i, _) in r.match_indices('/') {
                a.entry(r[..i].into()).or_insert(Nodo { modo: CARPETA | 0o755, ..Nodo::default() });
            }
            e.alinea().unwrap();
            let modo = match k { b'2' => ENLACE | 0o777, b'5' => CARPETA | 0o755, _ => ARCHIVO | 0o755 };
            a.insert((*r).into(), Nodo { modo, tam: d.len() as u64, sitio: e.aqui(), enlace: (*enlace).into() });
            e.pon(d).unwrap();
        }
        e.acaba(&a).unwrap();
        o
    }
    /// Un programa de Linux con lo justo: dónde está cada cosa y qué bibliotecas pide.
    fn elf(pide: &[&str]) -> Vec<u8> {
        let mut textos = vec![0u8];
        let mut d: Vec<[u64; 2]> = pide.iter().map(|p| { let k = textos.len() as u64; textos.extend_from_slice(p.as_bytes()); textos.push(0); [1, k] }).collect();
        let (aqui, sitio) = (5000u64, 5000 + (d.len() as u64 + 3) * 16);
        d.extend([[5, sitio + 0x10000], [10, textos.len() as u64], [0, 0]]);
        let mut o = vec![0u8; aqui as usize];
        o[..6].copy_from_slice(b"\x7fELF\x02\x01");
        o[32] = 64;
        (o[54], o[56]) = (56, 2);
        let mut seg = |i: usize, clase: u8, desde: u64, dir: u64, n: u64| {
            o[64 + i * 56] = clase;
            [(8, desde), (16, dir), (32, n)].iter().for_each(|(k, v)| o[64 + i * 56 + k..][..8].copy_from_slice(&v.to_le_bytes()));
        };
        seg(0, 1, 0, 0x10000, sitio + textos.len() as u64);
        seg(1, 2, aqui, aqui + 0x10000, d.len() as u64 * 16);
        d.iter().flatten().for_each(|x| o.extend_from_slice(&x.to_le_bytes()));
        o.extend_from_slice(&textos);
        o
    }
    #[test]
    fn solo_vale_si_esta_todo() {
        let (principal, xul, una) = (elf(&["libxul.so"]), elf(&["libuna.so.1", "libc.so"]), elf(&["libdos.so"]));
        let base: Vec<Cosa> = vec![
            (CONF, b'0', "", b"nombre=Firefox\norden=/usr/lib/firefox-esr/firefox-esr --no-remote\n"),
            ("usr/lib/firefox-esr/firefox-esr", b'0', "", &principal),
            ("usr/lib/firefox-esr/libxul.so", b'0', "", &xul),
            ("usr/lib/libuna.so.1", b'2', "../lib/libuna.so.1.0", b""),
            ("usr/lib/libuna.so.1.0", b'0', "", &una),
            ("usr/lib/libdos.so", b'0', "", b"esta no es un programa"),
            ("lib", b'2', "usr/bin/../lib", b""),
            ("usr/lib/libc.so", b'2', "/lib/ld.so", b""),
            ("usr/lib/ld.so", b'0', "", &principal[..0]),
        ];
        let prueba = |v: &[Cosa]| vale(&mut Paquete::abre(hace_zpk(v)).unwrap());
        assert_eq!(prueba(&base), Ok(()));
        // falta una biblioteca, a dónde lleva un enlace, o Firefox entero
        for quita in ["usr/lib/libdos.so", "usr/lib/libuna.so.1.0", "usr/lib/ld.so", "usr/lib/firefox-esr/libxul.so", "usr/lib/firefox-esr/firefox-esr"] {
            let v: Vec<Cosa> = base.iter().filter(|x| x.0 != quita).copied().collect();
            assert_eq!(prueba(&v), Err(Error::Falta), "{quita}");
        }
        for sobra in [("proc", b'5', "", &b""[..]), ("dev/null", b'0', "", b""), ("etc/hosts", b'0', "", b"x")] {
            assert_eq!(prueba(&[&base[..], &[sobra]].concat()), Err(Error::Formato), "{}", sobra.0);
        }
        // un programa cortado no hace que se cuelgue ni que valga
        let roto = &xul[..5060];
        let mut v = base.clone();
        v[2].3 = roto;
        assert!(prueba(&v).is_err());
        assert_eq!(prueba(&[(CONF, b'0', "", b""), ("etc/a", b'2', "a", b""), ("usr/lib/firefox-esr/libxul.so", b'0', "", &elf(&["a"])), ("usr/lib/a", b'2', "a", b"")]), Err(Error::Falta));
    }
    #[test]
    fn de_principio_a_fin() {
        let (grande, medio): (Vec<u8>, Vec<u8>) = ((0..400_000u32).map(|i| (i.wrapping_mul(i) >> 9) as u8).collect(), vec![9; 70_000]);
        let mut xul = grande.clone();
        xul[262_140..262_154].copy_from_slice(&CAMPO);   // a caballo entre dos trozos de lo que va saliendo
        let viejo = hace_zpk(&[
            (LISTA, b'0', "", b"Firefox 153.9.0 para ZunzunOS\n\nfirefox-esr  153.9.0-r0  MPL  u\nlibz  1-r0  Z  u\nxml  2-r0  M  u\nes-ES.xpi  153.9.0  MPL  u\n"),
            (CONF, b'0', "", b"nombre=Firefox\ncampo=77\n"),
            ("usr/lib/firefox-esr/libxul.so", b'0', "", &medio),
            ("usr/lib/firefox-esr/vieja.so", b'0', "", b"no debe quedar"),
            ("usr/lib/firefox-esr/browser/defaults/preferences/zunzun.js", b'0', "", b"ajustes"),
            ("usr/lib/firefox-esr/browser/extensions/es.xpi", b'0', "", b"idioma viejo"),
            ("usr/bin/bwrap", b'0', "", b"el nuestro"),
            ("usr/lib/libz.so.1", b'2', "libz.so.1.0", b""),
            ("usr/lib/libz.so.1.0", b'0', "", &grande),
            ("usr/lib/libxml.so.2", b'2', "libxml.so.2.1", b""),
            ("usr/lib/libxml.so.2.1", b'0', "", b"xml vieja"),
            ("lib/ld.so", b'0', "", b"ld viejo"),
            ("usr/share/cache.bin", b'0', "", &medio),
            ("usr/enlazada", b'2', "share", b""),
            // uno rehecho por la 0.8.7 ya las traía: se quitan
            ("proc", b'5', "", b""),
            ("dev/pts", b'5', "", b""),
        ]);
        let (a1, s1) = hace_apk("firefox-esr", "153.10.0-r1", &[
            ("usr/lib/firefox-esr/", b'5', "", b""),
            ("usr/lib/firefox-esr/libxul.so", b'0', "", &xul),
            ("usr/lib/firefox-esr/otra.so", b'1', "usr/lib/firefox-esr/libxul.so", b""),
            ("usr/lib/firefox-esr/crashreporter", b'0', "", b"sobra"),
            ("usr/share/locale/fr/x.mo", b'0', "", b"sobra"),
            ("usr/share/locale/es/x.mo", b'0', "", b"vale"),
            ("usr/enlazada/dentro", b'0', "", b"por un enlace"),
        ]);
        let (a2, s2) = hace_apk("xml", "3-r0", &[("usr/lib/libxml.so.16", b'2', "libxml.so.16.0", b""), ("usr/lib/libxml.so.16.0", b'0', "", b"xml nueva"),
            ("usr/bin/bwrap", b'0', "", b"otro"), ("usr/lib/ld.so", b'0', "", b"ld nuevo"),
            // lo que trae alpine-baselayout y es cosa del sistema
            ("proc/", b'5', "", b""), ("dev/shm/", b'5', "", b""), ("sys/", b'5', "", b""), ("etc/hosts", b'0', "", b"no"), ("etc/resolv.conf", b'0', "", b"no"), ("etc/issue", b'0', "", b"si")]);
        let p = |nombre, version, suma: &Vec<u8>, tam, da, necesita| Pieza { nombre, version, suma: suma.clone(), tam, da, necesita, ..Pieza::default() };
        let v = [p("firefox-esr", "153.10.0-r1", &s1, a1.len() as u64, "", "so:libz.so.1"), p("xml", "3-r0", &s2, a2.len() as u64, "so:libxml.so.16=16", ""),
            p("libz", "1-r0", &s1, 1, "so:libz.so.1=1", "")];
        let x = Encargo { cambian: vec![&v[0], &v[1]], quedan: v.iter().collect(), sueltos: vec![("usr/lib/firefox-esr/browser/extensions/es.xpi".into(), b"idioma nuevo".to_vec())] };
        let mut o = Vec::new();
        let mut vz = Paquete::abre(viejo).unwrap();
        let h = rehace(&mut vz, &mut o, &x, &mut |i| Ok([&a1, &a2][i].clone()), &mut |_, _| true).unwrap();
        assert_eq!((&*h.version, h.campo, h.total), ("153.10.0", true, o.len() as u64));
        repasa(o.clone(), &h, &mut |_, _| true).unwrap();
        let mut n = Paquete::abre(o.clone()).unwrap();
        let mut es = |r: &str, d: &[u8]| assert!(n.entero(r).unwrap() == d, "{r}");
        es("usr/lib/firefox-esr/libxul.so", &xul);
        es("usr/lib/firefox-esr/otra.so", &xul);
        es("usr/lib/firefox-esr/browser/defaults/preferences/zunzun.js", b"ajustes");
        es("usr/lib/firefox-esr/browser/extensions/es.xpi", b"idioma nuevo");
        es("usr/bin/bwrap", b"el nuestro");
        es("usr/lib/libz.so.1.0", &grande);
        es("usr/share/cache.bin", &medio);
        es("usr/share/dentro", b"por un enlace");
        es("usr/share/locale/es/x.mo", b"vale");
        es("etc/issue", b"si");
        es(CONF, b"nombre=Firefox\ncampo=262140\n");
        for r in ["usr/lib/firefox-esr/vieja.so", "usr/lib/firefox-esr/crashreporter", "usr/share/locale/fr/x.mo", "usr/lib/libxml.so.2", "usr/lib/libxml.so.2.1", "proc", "dev", "dev/pts", "dev/shm", "sys", "etc/hosts", "etc/resolv.conf"] {
            assert!(!n.arbol.contains_key(r), "{r}");
        }
        assert_eq!(n.arbol["lib/ld.so"].enlace, "/usr/lib/ld.so");
        let (ver, l) = lista(core::str::from_utf8(&n.entero(LISTA).unwrap()).unwrap());
        assert_eq!((&*ver, l.len(), &*l[1][1], &*l[0][1]), ("153.10.0", 4, "153.10.0-r1", "153.10.0"));

        // la segunda vez ya se sabe de quién es cada archivo
        let (a3, s3) = hace_apk("xml", "4-r0", &[("usr/lib/otra.so", b'0', "", b"nada mas")]);
        let v = [p("xml", "4-r0", &s3, a3.len() as u64, "", "")];
        let x = Encargo { cambian: vec![&v[0]], quedan: vec![&v[0]], sueltos: vec![] };
        let mut o2 = Vec::new();
        rehace(&mut n, &mut o2, &x, &mut |_| Ok(a3.clone()), &mut |_, _| true).unwrap();
        let mut n = Paquete::abre(o2).unwrap();
        assert!(!n.arbol.contains_key("usr/lib/libxml.so.16.0") && n.entero("usr/lib/firefox-esr/libxul.so").unwrap() == xul);
        assert!(n.entero(CONF).unwrap().ends_with(b"campo=262140\n"));

        // si no se toca Firefox no hay de qué avisar, aunque el paquete no lo apunte; si cambia y no se encuentra, sí
        let de_fabrica = || hace_zpk(&[(LISTA, b'0', "", b"Firefox 153.9.0 para ZunzunOS\n\nfirefox-esr  153.9.0-r0  MPL  u\nxml  2-r0  M  u\n"), (CONF, b'0', "", b"nombre=Firefox\n")]);
        let mut vz = Paquete::abre(de_fabrica()).unwrap();
        assert!(rehace(&mut vz, &mut Vec::new(), &x, &mut |_| Ok(a3.clone()), &mut |_, _| true).unwrap().campo);
        let (a4, s4) = hace_apk("firefox-esr", "153.10.0-r0", &[("usr/lib/firefox-esr/libxul.so", b'0', "", &medio)]);
        let v4 = [p("firefox-esr", "153.10.0-r0", &s4, a4.len() as u64, "", "")];
        let x4 = Encargo { cambian: vec![&v4[0]], quedan: vec![&v4[0]], sueltos: vec![] };
        let mut vz = Paquete::abre(de_fabrica()).unwrap();
        assert!(!rehace(&mut vz, &mut Vec::new(), &x4, &mut |_| Ok(a4.clone()), &mut |_, _| true).unwrap().campo);

        // una descarga estropeada, el disco lleno o decir que se pare
        let mut mala = a3.clone();
        let k = mala.len() - 1200;
        mala[k] ^= 1;
        let mut otra = Paquete::abre(o.clone()).unwrap();
        assert!(matches!(rehace(&mut otra, &mut Vec::new(), &x, &mut |_| Ok(mala.clone()), &mut |_, _| true), Err(Error::Suma)));
        let mut otra = Paquete::abre(o.clone()).unwrap();
        assert!(matches!(rehace(&mut otra, &mut Vec::new(), &x, &mut |_| Ok(a3.clone()), &mut |_, _| false), Err(Error::Parado)));
        let k = o.len() / 3;
        o[k] ^= 4;
        assert_eq!(repasa(o, &h, &mut |_, _| true), Err(Error::Escritura));
    }
    #[test]
    fn firma_del_indice() {
        let mut s = Vec::new();
        pieza(&mut s, ".SIGN.RSA256.la-clave.rsa.pub", b'0', "", &[3; 512]);
        let mut i = Vec::new();
        pieza(&mut i, "DESCRIPTION", b'0', "", b"v3");
        pieza(&mut i, "APKINDEX", b'0', "", b"P:uno\n");
        let b = [gz(&s), gz(&i)].concat();
        let f = indice::firma(&b).unwrap();
        assert_eq!((&*f.clave, f.de_sha256, f.firma.len(), f.desde), ("la-clave.rsa.pub", true, 512, gz(&s).len()));
        assert_eq!(indice::texto(&b, &f).unwrap(), "P:uno\n");
        assert!(matches!(indice::firma(&gz(&i)), Err(Error::Firma)));
    }
}
