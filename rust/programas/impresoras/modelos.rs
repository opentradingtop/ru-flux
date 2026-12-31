//! Qué impresoras valen: la lista orientativa de marcas y modelos, y la ventana que la enseña.
use crate::{t, tc};
use core::ffi::CStr;
use ru_programa::*;

/// Lo que se lee cuando no hay ninguna elegida; las líneas `TITULOS` van más oscuras.
pub const INFO: [&CStr; 11] = [
    c"Funcionan con Ru Flux (pulsa Compatibles para ver marcas y modelos):",
    c"- De red o Wi-Fi con AirPrint / IPP Everywhere: casi todas",
    c"  desde 2013 (HP, Brother, Canon, Epson, Kyocera, Ricoh...).",
    c"- Laser con PCL 5/6 o PostScript, por USB o por red (9100):",
    c"  HP LaserJet, Brother (PCL o BR-Script), Kyocera, Lexmark,",
    c"  Ricoh, Xerox, OKI.",
    c"- Impresoras de agujas o de tickets en modo texto.",
    c"- Samsung SPL2 por USB (ML-1640, ML-2240), hasta 1200 x 600.",
    c"No funcionan (lenguaje propio sin documentar, 'GDI'):",
    c"- HP LaserJet 1018/1020/P1102, Canon CAPT (LBP),",
    c"  Brother HL-1110, Samsung ML-2160 y Xpress.",
];
pub const TITULOS: [usize; 2] = [0, 8];

struct Modelo { marca: &'static CStr, modelo: &'static CStr, conexion: &'static CStr, lenguaje: &'static CStr, va: bool }
const fn m(marca: &'static CStr, modelo: &'static CStr, conexion: &'static CStr, lenguaje: &'static CStr, va: bool) -> Modelo { Modelo { marca, modelo, conexion, lenguaje, va } }
const MODELOS: [Modelo; 38] = [
    m(c"HP", c"LaserJet Pro M404dn / M404dw / M428fdw", c"USB y red", c"PCL 5 / PostScript / IPP", true),
    m(c"HP", c"LaserJet Pro M203dw / M227fdw", c"USB y red", c"PCL 5 / PostScript / IPP", true),
    m(c"HP", c"LaserJet P2035 / P2055dn / P3015", c"USB y red", c"PCL 5", true),
    m(c"HP", c"LaserJet 1320 / 2015 / 4250", c"USB y red", c"PCL 5 / PostScript", true),
    m(c"HP", c"Color LaserJet Pro M255dw / M454dw / M479fdw", c"Red / Wi-Fi", c"IPP Everywhere", true),
    m(c"HP", c"LaserJet Pro M15w / M28w", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"HP", c"DeskJet 2700 / 4100, ENVY 6000 / 6400", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"HP", c"OfficeJet Pro 8020 / 9010 / 9020", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"HP", c"LaserJet 1018 / 1020 / 1022, P1005 / P1006 / P1102, M1132", c"USB", c"ZjStream (propio)", false),
    m(c"Brother", c"HL-L2350DW / HL-L2370DW / HL-L2390DW", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"Brother", c"DCP-L2550DW, MFC-L2710DW / MFC-L2750DW", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"Brother", c"HL-L5100DN / HL-L6200DW / HL-5450DN / HL-5250DN", c"USB y red", c"PCL / BR-Script", true),
    m(c"Brother", c"HL-L3270CDW, MFC-L3750CDW", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"Brother", c"HL-1110 / HL-1210W / HL-L2300D, DCP-1510", c"USB", c"GDI (propio)", false),
    m(c"Canon", c"PIXMA TS5150 / TS5350 / TS6350 / TS8350", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"Canon", c"PIXMA G3570 / G4570, MAXIFY GX6050", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"Canon", c"i-SENSYS LBP233dw / LBP623Cdw / MF443dw", c"USB y red", c"PCL / IPP", true),
    m(c"Canon", c"LBP2900 / LBP3010 / LBP6000 / LBP6030", c"USB", c"CAPT (propio)", false),
    m(c"Epson", c"EcoTank ET-2720 / ET-2810 / ET-2850 / ET-4800", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"Epson", c"Expression Home XP-2200 / XP-3200, WorkForce WF-2930", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"Epson", c"LX-350 / FX-890 / LQ-590 (agujas)", c"USB", c"Texto", true),
    m(c"Epson", c"TM-T20 / TM-T88 (tickets)", c"USB y red", c"Texto", true),
    m(c"Epson", c"Inyección de tinta solo por USB", c"USB", c"ESC/P-R (propio)", false),
    m(c"Samsung", c"ML-2851ND / ML-3310ND / ML-3710ND", c"USB y red", c"PCL / PostScript", true),
    m(c"Samsung", c"ML-1640 / ML-2240", c"USB", c"SPL2 / QPDL", true),
    m(c"Samsung", c"ML-1660 / ML-1865 / ML-2160 / ML-2165", c"USB", c"SPL (propio)", false),
    m(c"Samsung", c"Xpress M2020 / M2070", c"USB", c"SPL (propio)", false),
    m(c"Kyocera", c"ECOSYS P2040dw / P2135d / P2235dn / M2540dn", c"USB y red", c"PCL / KPDL (PostScript)", true),
    m(c"Kyocera", c"ECOSYS P5026cdw, FS-1370DN", c"USB y red", c"PCL / KPDL (PostScript)", true),
    m(c"Lexmark", c"B2236dw / MB2236adw / MS310dn / MS421dn", c"USB y red", c"PCL / PostScript", true),
    m(c"Lexmark", c"C3224dw / CS421dn", c"USB y red", c"PCL / PostScript", true),
    m(c"Xerox", c"B210 / B230 / C230, Phaser 3260", c"USB y red", c"PCL / IPP", true),
    m(c"Xerox", c"Phaser 3020, WorkCentre 3025", c"USB", c"GDI (propio)", false),
    m(c"Ricoh", c"SP 230DNw / P 311 / SP C261DNw", c"USB y red", c"PCL / PostScript", true),
    m(c"Ricoh", c"SP 111 / SP 150", c"USB", c"GDI (propio)", false),
    m(c"OKI", c"B412dn / B432dn / C332dn", c"USB y red", c"PCL / PostScript", true),
    m(c"Pantum", c"P2502W", c"Red / Wi-Fi", c"AirPrint (IPP)", true),
    m(c"Pantum", c"P2500", c"USB", c"GDI (propio)", false),
];
const MARCAS: [&CStr; 12] = [c"Todas", c"HP", c"Brother", c"Canon", c"Epson", c"Samsung", c"Kyocera", c"Lexmark", c"Xerox", c"Ricoh", c"OKI", c"Pantum"];

fn dibuja(v: &mut Ventana, marca: usize, arriba: usize) {
    let (c, w, h) = (colores(), v.ancho(), v.alto());
    v.rect(0, 0, w, h, c.blanco);
    v.rect(0, 0, 120, h, c.panel);
    for (i, m) in MARCAS.iter().enumerate() {
        let y = 8 + i as i32 * 28;
        if i == marca { v.rect(4, y, 112, 26, c.acc); }
        v.texto(14, y + 5, tc(m), if i == marca { 0xFFFFFF } else { c.texto });
    }
    let x0 = 132;
    v.negrita(x0, 10, trad(c"Modelo"), c.texto);
    v.negrita(w - 400, 10, trad(c"Conexión"), c.texto);
    v.negrita(w - 270, 10, trad(c"Lenguaje"), c.texto);
    let mut y = 34;
    for m in MODELOS.iter().filter(|m| marca == 0 || m.marca == MARCAS[marca]).skip(arriba) {
        if y > h - 80 { break; }
        if !m.va { v.rect(x0 - 4, y - 2, w - x0, 22, 0xFEE2E2); }
        let color = if m.va { 0x16A34A } else { 0xDC2626 };
        v.cuadro((x0, y + 3, 12, 12), 3, color, color, None, (0, h));
        v.recorta(x0 + 18, y, w - 420 - x0 - 18, 22);
        v.escribe(x0 + 18, y + 2, &alloc::format!("{} {}", m.marca.to_str().unwrap_or(""), t(m.modelo)), c.texto);
        v.sin_recorte();
        v.texto(w - 400, y + 2, tc(m.conexion), c.apagado);
        v.texto(w - 270, y + 2, tc(m.lenguaje), if m.va { c.apagado } else { 0xB91C1C });
        y += 24;
    }
    v.rect(120, h - 64, w - 120, 64, fondo());
    v.texto(x0, h - 58, trad(c"Verde: debería funcionar. Rojo: no funciona (lenguaje propio sin documentar)."), c.texto);
    v.texto(x0, h - 38, trad(c"Regla general: funciona cualquier impresora con AirPrint, IPP Everywhere, PCL 5 o PostScript."), c.apagado);
    v.texto(x0, h - 20, trad(c"Las que solo dicen 'GDI', 'host-based' o 'solo Windows' no funcionan."), c.apagado);
    v.presenta();
}
/// Abre la lista y espera a que se cierre.
pub fn ensena() {
    let s = Sistema::lee();
    let Some(mut v) = Ventana::nueva(c"Impresoras compatibles", 980.min(s.ancho as i32 - 40), 600.min(s.alto as i32 - 80), CON_MARCO | REDIMENSIONABLE) else { return };
    let (mut marca, mut arriba) = (0, 0usize);
    loop {
        dibuja(&mut v, marca, arriba);
        let Some(e) = v.espera(-1) else { continue };
        match e.tipo {
            CERRAR => break,
            TECLA if e.letra == 27 => break,
            PULSA if e.x < 120 && e.y >= 8 => if let i @ 0..12 = (e.y as usize - 8) / 28 { (marca, arriba) = (i, 0); },
            RUEDA => arriba = (arriba as i32 - e.tecla as i32 * 3).clamp(0, MODELOS.len() as i32 - 1) as usize,
            _ => {}
        }
    }
    v.cierra();
    anota(c"[prueba] lista de compatibles cerrada");
}
