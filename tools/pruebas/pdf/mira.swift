// Comprueba con PDFKit (el motor de Vista Previa) los PDF que guarda Ru Flux: que se abren, qué valor tiene cada campo,
// qué notas hay, y deja una imagen de la primera página. También hace un formulario con PDFKit, para probar al revés.
// Uso: swift mira.swift mira ARCHIVO.pdf [IMAGEN.png]   |   swift mira.swift crea ARCHIVO.pdf   |   swift mira.swift texto ARCHIVO.pdf
// ("texto": el texto de cada página y los títulos del índice lateral, para el Escritor)
import AppKit
import PDFKit

let a = CommandLine.arguments
guard a.count >= 3 else { print("uso: mira|crea archivo.pdf [imagen.png]"); exit(2) }

if a[1] == "crea" {
    let doc = PDFDocument()
    let pag = PDFPage()
    pag.setBounds(NSRect(x: 0, y: 0, width: 595, height: 842), for: .mediaBox)
    doc.insert(pag, at: 0)
    func campo(_ tipo: PDFAnnotationWidgetSubtype, _ nombre: String, _ r: NSRect) -> PDFAnnotation {
        let w = PDFAnnotation(bounds: r, forType: .widget, withProperties: nil)
        w.widgetFieldType = tipo
        w.fieldName = nombre
        pag.addAnnotation(w)
        return w
    }
    let t = campo(.text, "apellidos", NSRect(x: 100, y: 700, width: 300, height: 22))
    t.font = NSFont(name: "Helvetica", size: 12)
    let c = campo(.button, "conforme", NSRect(x: 100, y: 650, width: 16, height: 16))
    c.widgetControlType = .checkBoxControl
    for (i, v) in ["uno", "dos"].enumerated() {
        let r = campo(.button, "grupo", NSRect(x: 100 + Double(i) * 40, y: 600, width: 16, height: 16))
        r.widgetControlType = .radioButtonControl
        r.buttonWidgetStateString = v
    }
    let l = campo(.choice, "pais", NSRect(x: 100, y: 550, width: 150, height: 20))
    l.isListChoice = false
    l.choices = ["España", "Alemania", "Francia"]
    exit(doc.write(to: URL(fileURLWithPath: a[2])) ? 0 : 1)
}

guard let doc = PDFDocument(url: URL(fileURLWithPath: a[2])) else { print("NO SE ABRE"); exit(1) }
print("paginas \(doc.pageCount)")
if a[1] == "texto" {
    for i in 0..<doc.pageCount { print("pagina \(i + 1)"); print(doc.page(at: i)?.string ?? "") }
    func titulos(_ o: PDFOutline, _ n: Int) { for k in 0..<o.numberOfChildren { if let h = o.child(at: k) { print("titulo \(n) \(h.label ?? "")"); titulos(h, n + 1) } } }
    if let o = doc.outlineRoot { titulos(o, 1) }
}
for i in 0..<doc.pageCount {
    guard let p = doc.page(at: i) else { continue }
    for an in p.annotations {
        let tipo = an.type ?? "?"
        if tipo == "Widget" {
            let nombre = an.fieldName ?? "?"
            var valor = an.widgetStringValue ?? ""
            if an.widgetFieldType == .button { valor = an.buttonWidgetState == .onState ? "marcada" : "no" }
            print("campo \(nombre) = \(valor)")
        } else {
            print("nota \(tipo) \(an.contents ?? "")")
        }
    }
}
if a.count >= 4, let p = doc.page(at: 0) {
    let caja = p.bounds(for: .cropBox)
    let img = p.thumbnail(of: NSSize(width: caja.width * 1.5, height: caja.height * 1.5), for: .cropBox)
    if let t = img.tiffRepresentation, let r = NSBitmapImageRep(data: t), let png = r.representation(using: .png, properties: [:]) {
        try? png.write(to: URL(fileURLWithPath: a[3]))
    }
}
