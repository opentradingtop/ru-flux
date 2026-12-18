//! El documento: párrafos hechos de letras, cada una con su formato; estilos de párrafo, listas, tablas (párrafos marcados
//! con su celda), campos de formulario, imágenes, cabecera y pie. Lo que no es una letra (un campo, una imagen, el número de
//! página, el índice) va en el texto como un carácter de uso privado que apunta a la lista de objetos.
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
pub use ru_oficina::letras::Familia;

/// El formato de una letra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Formato {
    pub familia: Familia,
    /// Tamaño en puntos.
    pub tam: f32,
    pub negrita: bool,
    pub cursiva: bool,
    pub subrayado: bool,
    pub tachado: bool,
    /// 0xRRGGBB.
    pub color: u32,
    /// Resaltado detrás de la letra; `SIN` si no tiene.
    pub fondo: u32,
    /// 1 superíndice, -1 subíndice.
    pub alto: i8,
    /// Enlace (índice en `Documento::enlaces` más uno), o 0.
    pub enlace: u16,
}
pub const SIN: u32 = 0xFF00_0000;
impl Default for Formato {
    fn default() -> Self {
        Formato { familia: Familia::Sans, tam: 11.0, negrita: false, cursiva: false, subrayado: false, tachado: false, color: 0, fondo: SIN, alto: 0, enlace: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub c: char,
    pub f: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Estilo {
    #[default]
    Normal,
    Titulo,
    Subtitulo,
    T1,
    T2,
    T3,
    Cita,
    Codigo,
}
pub const ESTILOS: [Estilo; 8] = [Estilo::Normal, Estilo::Titulo, Estilo::Subtitulo, Estilo::T1, Estilo::T2, Estilo::T3, Estilo::Cita, Estilo::Codigo];
impl Estilo {
    pub fn nombre(self) -> &'static str {
        match self {
            Estilo::Normal => "Normal",
            Estilo::Titulo => "Título",
            Estilo::Subtitulo => "Subtítulo",
            Estilo::T1 => "Título 1",
            Estilo::T2 => "Título 2",
            Estilo::T3 => "Título 3",
            Estilo::Cita => "Cita",
            Estilo::Codigo => "Código",
        }
    }
    /// El formato de las letras con este estilo.
    pub fn formato(self) -> Formato {
        let f = Formato::default();
        match self {
            Estilo::Normal => f,
            Estilo::Titulo => Formato { tam: 26.0, ..f },
            Estilo::Subtitulo => Formato { tam: 15.0, color: 0x595959, ..f },
            Estilo::T1 => Formato { tam: 18.0, negrita: true, color: 0x1F3864, ..f },
            Estilo::T2 => Formato { tam: 14.0, negrita: true, color: 0x1F3864, ..f },
            Estilo::T3 => Formato { tam: 12.0, negrita: true, color: 0x2F5496, ..f },
            Estilo::Cita => Formato { familia: Familia::Serif, tam: 12.0, cursiva: true, color: 0x404040, ..f },
            Estilo::Codigo => Formato { familia: Familia::Mono, tam: 10.0, ..f },
        }
    }
    /// Espacio antes y después del párrafo, en puntos, y sangría a la izquierda.
    pub fn espacios(self) -> (f32, f32, f32) {
        match self {
            Estilo::Normal => (0.0, 8.0, 0.0),
            Estilo::Titulo => (0.0, 6.0, 0.0),
            Estilo::Subtitulo => (0.0, 14.0, 0.0),
            Estilo::T1 => (18.0, 8.0, 0.0),
            Estilo::T2 => (14.0, 6.0, 0.0),
            Estilo::T3 => (12.0, 4.0, 0.0),
            Estilo::Cita => (6.0, 10.0, 36.0),
            Estilo::Codigo => (0.0, 0.0, 0.0),
        }
    }
    /// El nivel en el índice y en los marcadores del PDF (0 si no es título).
    pub fn nivel(self) -> u8 {
        match self {
            Estilo::Titulo | Estilo::T1 => 1,
            Estilo::T2 => 2,
            Estilo::T3 => 3,
            _ => 0,
        }
    }
    pub fn de(i: u8) -> Estilo { ESTILOS.get(i as usize).copied().unwrap_or_default() }
    pub fn numero(self) -> u8 { ESTILOS.iter().position(|e| *e == self).unwrap_or(0) as u8 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Alin {
    #[default]
    Izq,
    Centro,
    Dcha,
    Just,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lista {
    #[default]
    Nada,
    Vinetas,
    Numeros,
}

/// En qué celda de qué tabla está el párrafo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Celda {
    pub tabla: u32,
    pub fila: u16,
    pub col: u16,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Parrafo {
    pub letras: Vec<Car>,
    pub estilo: Estilo,
    pub alin: Alin,
    pub lista: Lista,
    pub nivel: u8,
    /// Sangría añadida a la izquierda, en puntos.
    pub sangria: f32,
    /// Interlineado, en centésimas (100 sencillo, 115, 150, 200).
    pub interlineado: u16,
    /// Empieza en una página nueva.
    pub salto: bool,
    pub celda: Option<Celda>,
    /// El formato con que se escribe si está vacío.
    pub vacio: u16,
}
impl Parrafo {
    pub fn nuevo(estilo: Estilo) -> Parrafo { Parrafo { estilo, interlineado: 115, ..Default::default() } }
    pub fn texto(&self) -> String { self.letras.iter().map(|c| c.c).collect() }
    pub fn len(&self) -> usize { self.letras.len() }
    pub fn is_empty(&self) -> bool { self.letras.is_empty() }
    /// Mismas propiedades de párrafo (sin letras), para el párrafo que sigue a este al pulsar Intro.
    pub fn hermano(&self) -> Parrafo {
        Parrafo { letras: Vec::new(), salto: false, ..self.clone() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoCampo {
    Texto,
    Casilla,
    Opcion,
    Lista,
    Firma,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Campo {
    pub tipo: TipoCampo,
    /// El nombre (en las opciones, el del grupo).
    pub nombre: String,
    /// Ancho y alto en puntos.
    pub ancho: f32,
    pub alto: f32,
    /// En las listas, lo que se puede elegir; en las opciones, el valor de esta.
    pub opciones: Vec<String>,
    pub valor: String,
    pub marcada: bool,
    pub ayuda: String,
}
impl Campo {
    pub fn nuevo(tipo: TipoCampo, nombre: &str) -> Campo {
        let (ancho, alto) = match tipo {
            TipoCampo::Texto => (180.0, 16.0),
            TipoCampo::Casilla | TipoCampo::Opcion => (11.0, 11.0),
            TipoCampo::Lista => (140.0, 16.0),
            TipoCampo::Firma => (200.0, 48.0),
        };
        Campo { tipo, nombre: nombre.into(), ancho, alto, opciones: Vec::new(), valor: String::new(), marcada: false, ayuda: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Imagen {
    /// El archivo tal cual (PNG o JPEG): es lo que va al DOCX, al ODT y, si es JPEG, al PDF.
    pub datos: Rc<Vec<u8>>,
    /// Los puntos ya leídos (0xRRGGBB), si se han podido leer.
    pub px: Rc<Vec<u32>>,
    pub px_ancho: u32,
    pub px_alto: u32,
    /// Tamaño en la página, en puntos.
    pub ancho: f32,
    pub alto: f32,
}
impl Imagen {
    pub fn es_jpeg(&self) -> bool { self.datos.starts_with(&[0xFF, 0xD8]) }
    pub fn es_png(&self) -> bool { self.datos.starts_with(b"\x89PNG") }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Objeto {
    Campo(Campo),
    Imagen(Imagen),
    /// El número de la página (en la cabecera o el pie).
    Pagina,
    /// El número total de páginas.
    Paginas,
    /// El índice: se rellena con los títulos al hacer las páginas.
    Indice,
}

/// Los caracteres de uso privado del plano 15 apuntan a los objetos.
pub const OBJ0: u32 = 0xF0000;
pub fn objeto_de(c: char) -> Option<usize> {
    let c = c as u32;
    (OBJ0..OBJ0 + 0xFFFD).contains(&c).then(|| (c - OBJ0) as usize)
}
pub fn car_de_objeto(i: usize) -> char { char::from_u32(OBJ0 + i as u32).unwrap_or('\u{FFFD}') }
/// Salto de línea dentro del párrafo (Mayús+Intro).
pub const LINEA: char = '\u{2028}';

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hoja {
    pub ancho: f32,
    pub alto: f32,
    /// Arriba, derecha, abajo, izquierda.
    pub margenes: [f32; 4],
}
pub const A4: Hoja = Hoja { ancho: 595.28, alto: 841.89, margenes: [72.0, 72.0, 72.0, 72.0] };
pub const CARTA: Hoja = Hoja { ancho: 612.0, alto: 792.0, margenes: [72.0, 72.0, 72.0, 72.0] };

/// Dónde se escribe: el cuerpo, la cabecera o el pie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Parte {
    #[default]
    Cuerpo,
    Cabecera,
    Pie,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Documento {
    pub cuerpo: Vec<Parrafo>,
    pub cabecera: Vec<Parrafo>,
    pub pie: Vec<Parrafo>,
    pub formatos: Vec<Formato>,
    pub objetos: Vec<Objeto>,
    pub enlaces: Vec<String>,
    pub hoja: Hoja,
    pub titulo: String,
    pub autor: String,
}

impl Default for Documento {
    fn default() -> Self { Documento::nuevo() }
}

impl Documento {
    pub fn nuevo() -> Documento {
        let mut d = Documento {
            cuerpo: Vec::new(),
            cabecera: Vec::new(),
            pie: Vec::new(),
            formatos: Vec::new(),
            objetos: Vec::new(),
            enlaces: Vec::new(),
            hoja: A4,
            titulo: String::new(),
            autor: String::new(),
        };
        let p = d.parrafo(Estilo::Normal);
        d.cuerpo.push(p);
        d
    }
    /// Un párrafo vacío de ese estilo, con su formato de escritura.
    pub fn parrafo(&mut self, e: Estilo) -> Parrafo {
        let vacio = self.formato(e.formato());
        Parrafo { vacio, ..Parrafo::nuevo(e) }
    }
    /// El número del formato (lo añade si no estaba).
    pub fn formato(&mut self, f: Formato) -> u16 {
        if let Some(i) = self.formatos.iter().position(|x| *x == f) {
            return i as u16;
        }
        if self.formatos.len() >= u16::MAX as usize {
            return 0;
        }
        self.formatos.push(f);
        (self.formatos.len() - 1) as u16
    }
    pub fn fmt(&self, i: u16) -> Formato { self.formatos.get(i as usize).copied().unwrap_or_default() }
    pub fn parte(&self, p: Parte) -> &Vec<Parrafo> {
        match p {
            Parte::Cuerpo => &self.cuerpo,
            Parte::Cabecera => &self.cabecera,
            Parte::Pie => &self.pie,
        }
    }
    pub fn parte_mut(&mut self, p: Parte) -> &mut Vec<Parrafo> {
        match p {
            Parte::Cuerpo => &mut self.cuerpo,
            Parte::Cabecera => &mut self.cabecera,
            Parte::Pie => &mut self.pie,
        }
    }
    /// Añade un objeto y da el carácter que lo representa.
    pub fn objeto(&mut self, o: Objeto) -> char {
        self.objetos.push(o);
        car_de_objeto(self.objetos.len() - 1)
    }
    pub fn obj(&self, c: char) -> Option<&Objeto> { objeto_de(c).and_then(|i| self.objetos.get(i)) }
    pub fn campo_mut(&mut self, c: char) -> Option<&mut Campo> {
        match objeto_de(c).and_then(|i| self.objetos.get_mut(i)) {
            Some(Objeto::Campo(k)) => Some(k),
            _ => None,
        }
    }
    /// Un párrafo de texto con un formato (para importar y para las pruebas).
    pub fn escribe(&mut self, e: Estilo, t: &str) -> Parrafo {
        let mut p = self.parrafo(e);
        let f = p.vacio;
        p.letras = t.chars().map(|c| Car { c, f }).collect();
        p
    }
    /// Cuántas palabras tiene el cuerpo.
    pub fn palabras(&self) -> usize {
        let mut n = 0;
        for p in &self.cuerpo {
            let mut dentro = false;
            for c in &p.letras {
                let l = c.c.is_alphanumeric();
                if l && !dentro {
                    n += 1;
                }
                dentro = l;
            }
        }
        n
    }
    /// Un número de tabla que no se haya usado.
    pub fn tabla_nueva(&self) -> u32 {
        self.cuerpo.iter().filter_map(|p| p.celda.map(|c| c.tabla)).max().map_or(1, |t| t + 1)
    }
    /// Lo que no haga falta: formatos que ya no usa nadie (se renumeran).
    pub fn limpia(&mut self) {
        let mut usados = alloc::vec![false; self.formatos.len()];
        for p in self.cuerpo.iter().chain(&self.cabecera).chain(&self.pie) {
            if let Some(u) = usados.get_mut(p.vacio as usize) {
                *u = true;
            }
            for c in &p.letras {
                if let Some(u) = usados.get_mut(c.f as usize) {
                    *u = true;
                }
            }
        }
        if usados.iter().all(|u| *u) {
            return;
        }
        let mut nuevo = alloc::vec![0u16; self.formatos.len()];
        let mut lista = Vec::new();
        for (i, u) in usados.iter().enumerate() {
            if *u {
                nuevo[i] = lista.len() as u16;
                lista.push(self.formatos[i]);
            }
        }
        if lista.is_empty() {
            lista.push(Formato::default());
        }
        self.formatos = lista;
        for p in self.cuerpo.iter_mut().chain(self.cabecera.iter_mut()).chain(self.pie.iter_mut()) {
            p.vacio = nuevo.get(p.vacio as usize).copied().unwrap_or(0);
            for c in &mut p.letras {
                c.f = nuevo.get(c.f as usize).copied().unwrap_or(0);
            }
        }
    }
}
